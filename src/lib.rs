//! Kotlin Toolchain: an OpenIDEA plugin that understands Kotlin Toolchain projects.

// Used by later tasks (run/test/show delegation); exercised by unit tests.
#[allow(dead_code)]
mod cli;

// project.yaml / module.yaml model + parsing; consumed by Tasks 3-7.
#[allow(dead_code)]
mod model;
pub mod tokens;

// YAML completion + $catalog/$libs navigation (Task 3).
#[allow(dead_code)]
mod completion;

// module.yaml / project.yaml structural diagnostics (Task 4).
#[allow(dead_code)]
mod diagnostics_check;

// Per-module run/test execution configurations (Task 5).
#[allow(dead_code)]
mod runconfigs;

// kotlin test output → test-tree events (Task 6).
mod testparse;

// Shared 0.14.1 top-level key tables (completion + diagnostics single source).
#[allow(dead_code)]
mod schema_keys;

// Apache-2.0 KDoc 提取生成的 schema 键表（Task 4）；补全下钻（Task 5）与
// hover / quick-fix（Task 6+）查询的事实源。脚本 scripts/extract_schema_data.py
// 重跑幂等，勿手改。
#[allow(dead_code)]
mod schema_data;

// `kotlin build` diagnostic output → editor diagnostics (Task 7).
#[allow(dead_code)]
mod problems;

// Kotlin 源码识别：索引边 / definition / 轻量诊断（Task 13）。
mod kotlinnav;

// storage 缓存 catalog keys（Task 3）；配置文件变化时由事件路径 invalidate。
mod cache;

// "Kotlin Toolchain" tool-window tree view (Task 11).
mod views_tree;

// Task 6：module.yaml 键的 KDoc 悬浮提示（hover provider）。
mod hover;
// Task 7：quick-fix（unknown-key 最近键 rename + missing-product 插入）。
mod quickfix;

// P2①（计划二 Task 1）：`kotlin build` 控制台输出着色 + file:line:col 可点击跳转。
mod console_view;

// P2②（计划二 Task 3）：`kotlin show` 家族视图（工具窗口树）。
mod showcmd;

// P3④⑤（计划二 Task 5/6）：`$catalog` 引用索引（definition 词表），
// rename provider / search provider 及编辑器 inlay hints（计划二 Task 7 接线）。
mod catalogrefs;
mod inlays;
mod rename;
mod search;
#[cfg(test)]
pub(crate) mod testing;

use std::collections::HashMap;

use openidea_plugin::{
    Context, ContextValue, Error, Event, ExecutionConfigurations, Invocation, Location,
    NotificationLevel, Plugin, PluginExecutionConfiguration, PluginTestEvent, Position, Range, StatusItem, TestResults,
    diagnostics::DiagnosticsProvider,
    host,
    indexing::{Document as IndexDocument, DocumentIndexer, Edges},
    providers::{CodeAction, CompletionItem, Document, PrepareRename, Providers, RenameProvider},
    register_plugin,
    TextEdit,
    semantic_tokens::{SemanticToken, SemanticTokens},
};

/// One instance lives as long as the plugin's Wasm instance.
#[derive(Default)]
pub struct Main {
    /// One incremental parser per test-run configuration id (`kt:<m>:test`).
    parsers: std::cell::RefCell<HashMap<String, testparse::TestOutputParser>>,
    /// show 家族视图当前展示的子命令（`kt-show-*` 命令设置，渲染时使用）。
    show_tab: std::cell::Cell<Option<showcmd::ShowCommand>>,
}

/// storage 键（Task 3 复用）：值为 JSON 数组，记录上一轮 `show-problems`
/// 实际发布过诊断的绝对路径。构建通过后对其中已不在本轮清单的路径发布
/// 空集，清掉编辑器里的残留诊断。
pub fn published_paths_key() -> &'static str {
    "kotlin-toolchain/published-problems"
}

/// `Kotlin Toolchain: Show Problems`: runs `kotlin build` in the invoking
/// project and publishes one diagnostic per boxed problem to its file.
///
/// Deviation from the brief, anchored by real CLI 0.14.1 runs: the CLI has no
/// `kotlin show problems` subcommand ("Error: no such subcommand problems"),
/// so the diagnostics source is `kotlin build`'s boxed output (see
/// `problems.rs` header and `tests/fixtures/problems-output-0.14.1.txt`).
/// Publishing goes through `host::publish_diagnostics`, unlocked by
/// `project.read` — no `diagnostics.publish` capability is declared. When the
/// output is not a format we recognize (version drift), we notify instead of
/// publishing anything.
fn show_problems(ctx: &Invocation) -> Result<Option<String>, Error> {
    let project = ctx.project().ok_or("show-problems needs an open project window")?;
    let root = project.root().ok().unwrap_or_default();
    let out = host::run_command(&cli::kotlin_host_command(&["build"]), Some(&project), None)?;
    let text = format!("{}{}", out.stdout, out.stderr);
    if !problems::output_recognized(&text) {
        host::notify(
            NotificationLevel::Warning,
            "Kotlin Toolchain",
            "无法解析输出（kotlin build 输出格式未知，未发布诊断）",
        );
        return Ok(None);
    }
    // Group by file first: publish replaces a path's whole set, so a
    // per-diagnostic loop would keep only the last one per file.
    let mut per_file: Vec<(String, Vec<openidea_plugin::Diagnostic>)> = Vec::new();
    for (path, diagnostic) in problems::parse_problems_output(&text) {
        // The CLI prints paths relative to the project root (with `\` on
        // Windows, already normalized by the parser); make them absolute.
        let absolute = if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') || root.is_empty() {
            path
        } else {
            format!("{root}/{path}")
        };
        match per_file.iter_mut().find(|(p, _)| *p == absolute) {
            Some((_, items)) => items.push(diagnostic),
            None => per_file.push((absolute, vec![diagnostic])),
        }
    }
    // 上一轮发布过的路径（storage 未声明或读失败时按空表处理，功能静默降级）。
    let prev: Vec<String> = host::storage::get(published_paths_key())
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default();
    let mut count = 0usize;
    for (path, items) in &per_file {
        host::publish_diagnostics(path, items)?;
        count += items.len();
    }
    // 残留清零：上一轮有、本轮没有的路径发布空集（发布空集会清空该路径
    // 的诊断集合），然后把本轮路径写回 storage，供下一轮比较。
    for path in &prev {
        if !per_file.iter().any(|(p, _)| p == path) {
            host::publish_diagnostics(path, &[])?;
        }
    }
    let published: Vec<&str> = per_file.iter().map(|(p, _)| p.as_str()).collect();
    let _ = host::storage::set(
        published_paths_key(),
        &serde_json::to_string(&published).unwrap_or_else(|_| "[]".into()),
    );
    Ok(Some(format!("published {count} diagnostics")))
}

/// `Sync Kotlin Toolchain Project`: re-scans the invoking project, refreshes
/// the status item and the `kotlinToolchain.active` context key, and notifies
/// the user with a one-line summary. Non-Toolchain projects get an Info
/// notice; no window pick/input APIs are used.
fn sync_command(ctx: &Invocation) -> Result<Option<String>, Error> {
    let project = ctx.project().ok_or("sync needs an open project window")?;
    let root = project.root().ok().unwrap_or_default();
    let read = |path: &str| -> Option<String> { project.read_file(path).ok() };
    if !is_toolchain_project(&root, &read) {
        // Also clears a stale status item and mirrors `active=false`.
        refresh_project_status(&root, &read);
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "当前项目不是 Kotlin Toolchain 项目",
        );
        return Ok(None);
    }
    let parsed = model::read_project(&root, &read);
    let modules = parsed.modules.len();
    let errors = parsed.errors.len();
    refresh_project_status(&root, &read);
    let summary = if errors == 0 {
        format!("已同步：{modules} 个模块")
    } else {
        format!("已同步：{modules} 个模块（{errors} 个解析错误）")
    };
    host::notify(NotificationLevel::Info, "Kotlin Toolchain", &summary);
    Ok(Some(format!("synced {modules} modules, {errors} parse errors")))
}

/// True for the Toolchain YAML files this plugin serves completion/definition on.
fn is_toolchain_yaml(doc: &Document) -> bool {
        if doc.language != "yaml" {
        return false;
    }
    let file = doc.path.rsplit(['/', '\\']).next().unwrap_or("");
    file == "module.yaml" || file == "project.yaml"
}

/// Walks up from the document's directory to the nearest directory that
/// holds a project.yaml / module.yaml / catalog.yaml (the project root);
/// falls back to the document's own directory.
fn project_root_of(doc_path: &str, read: &dyn Fn(&str) -> Option<String>) -> String {
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    while !dir.as_os_str().is_empty() {
        let d = dir.to_string_lossy().replace('\\', "/");
        for name in ["project.yaml", "module.yaml", "catalog.yaml"] {
            if read(&format!("{d}/{name}")).is_some() {
                return d;
            }
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

/// The text of the cursor line from its start up to the UTF-16 column.
fn line_prefix_u16(line: &str, character: u32) -> String {
    let mut u16_off = 0u32;
    let mut end = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        end += ch.len_utf8();
    }
    line[..end].to_string()
}

/// Walks up from `start_dir` (inclusive) to the filesystem root and returns
/// the text of the first existing `name` file. Reads outside the open project
/// fail in the host sandbox, so this cannot leak beyond the project.
fn find_upward(start_dir: &str, name: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut dir = std::path::PathBuf::from(start_dir);
    loop {
        let d = dir.to_string_lossy().replace('\\', "/");
        let p = format!("{d}/{name}");
        if let Some(text) = read(&p) {
            return Some(text);
        }
        dir = dir.parent()?.to_path_buf();
    }
}

impl Providers for Main {
    // Task 7：quick-fix——unknown-key 最近键 rename + missing-product 插入。
    fn code_actions(&mut self, doc: &Document, selection: Range) -> Vec<CodeAction> {
        if !is_toolchain_yaml(doc) {
            return Vec::new();
        }
        quickfix::code_actions_for(&doc.path, &doc.text, selection)
    }

    fn completion(&mut self, doc: &Document, at: Position, _trigger: Option<&str>) -> Vec<CompletionItem> {
        if !is_toolchain_yaml(doc) {
            return Vec::new();
        }
        // Reads go through the project resource: host::fs::read_file only
        // serves files outside the open projects (fs.read:<path> grants).
        let handle = host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        let root = project_root_of(&doc.path, &read);
        let line = doc.text.lines().nth(at.line as usize).unwrap_or("");
        let prefix = line_prefix_u16(line, at.character);
        let at_line_start = prefix.trim().is_empty();
        // Catalog keys（referenced ∪ declared）经 storage 缓存取数（Task 3）：
        // cache::catalog_keys 内部聚合 read_project 引用键与向上找到的
        // catalog.yaml / libs.versions.toml 声明键；配置文件变化时 handle_events 调
        // cache::invalidate 清缓存，下次取数直读刷新。
        let keys = cache::catalog_keys(&root, &read);
        let parent_path = completion::key_path_at(&doc.text, at.line as usize);
        // CLI 版本（探测结果缓存）注入补全：0.14.1 只给 Stable 键，0.15+ 追加
        // Since::New 键（Task 5 深度下钻 + Review Focus 3）。
        let mut items = completion::module_yaml_completions_with_cli(
            &prefix,
            at_line_start,
            &parent_path,
            completion::cached_cli_version(),
        );
        items.extend(completion::catalog_completions(&keys, &prefix));
        // On a bare `- ` list-item line in a dependency section the refs are
        // already suggested; additionally offer every catalog key as a full
        // `$catalog.key` item.
        let t = prefix.trim_start();
        let in_dep_section = parent_path
            .last()
            .is_some_and(|k| completion::DEP_LIST_KEYS.contains(&k.as_str()));
        if t.starts_with('-') && in_dep_section && !completion::REF_PREFIXES.iter().any(|p| prefix.contains(p)) {
            items.extend(completion::catalog_completions(&keys, &format!("{prefix}$catalog.")));
        }
        items
    }

    fn definition(&mut self, doc: &Document, at: Position) -> Vec<Location> {
        if doc.language == "kotlin" {
            // Task 13 + 计划二 Task 4：LSP-first——宿主 language server 命中即
            // 用；空集/不可用（无 code.semantics、无 server）落自研正则路线。
            let handle = host::project_of(&doc.path);
            return kotlinnav::definition_at_lsp(handle.as_ref(), &doc.path, &doc.text, at)
                .into_iter()
                .collect();
        }
        if !is_toolchain_yaml(doc) {
            return Vec::new();
        }
        // Project-resource reads (see completion): catalog files live inside
        // the open project, host::fs::read_file would refuse them.
        let handle = host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        completion::catalog_definition(&doc.path, &doc.text, at, &read).into_iter().collect()
    }
}

impl openidea_plugin::hover::HoverProvider for Main {
    fn hover(
        &mut self,
        doc: &Document,
        at: Position,
    ) -> Option<openidea_plugin::hover::Hover> {
        if doc.language == "kotlin" {
            // 计划二 Task 4：LSP-first hover——Kotlin server 的签名/文档；
            // 空集/不可用 → None（Kotlin 文档无自研 hover 落点）。
            let handle = host::project_of(&doc.path);
            return kotlinnav::hover_at_lsp(handle.as_ref(), &doc.path, at)
                .map(openidea_plugin::hover::Hover::new);
        }
        if !is_toolchain_yaml(doc) {
            return None;
        }
    hover::hover_at(&doc.text, at)
    }
}

// ---- 计划二 Task 7（P3④⑤ + inlays）：rename / search / inlay-hints 接线 ----

/// rename 的 catalog 引用真源：catalogrefs 反查（SDK Find-in-Files）。
/// `catalog_key_refs` 的 range 覆盖 `$catalog.<key>` 整段（start.character
/// 是 `$` 列）；rename 只替换 key 段 → 起点加前缀长（`"$catalog.".len()`
/// = 9，T5 Important-1 移交公式；移交文字写 +10 系笔误，以 len() 为准）。
struct CatalogRefs {
    root: String,
}

impl rename::CatalogRefSource for CatalogRefs {
    fn refs(&self, key: &str) -> Vec<(String, u32, u32)> {
        catalogrefs::catalog_key_refs(&self.root, key)
            .into_iter()
            .map(|l| {
                let start = l.range.start.character + catalogrefs::PREFIX.encode_utf16().count() as u32;
                (l.path, l.range.start.line, start)
            })
            .collect()
    }
}

impl RenameProvider for Main {
    fn prepare_rename(&mut self, doc: &Document, at: Position) -> Option<PrepareRename> {
        if !is_toolchain_yaml(doc) {
            return None;
        }
        let root = host::project_of(&doc.path).and_then(|p| p.root().ok()).unwrap_or_default();
        rename::CatalogRename { refs: CatalogRefs { root } }.prepare_rename(doc, at)
    }

    fn rename(
        &mut self,
        doc: &Document,
        at: Position,
        new_name: &str,
    ) -> Result<Vec<(String, Vec<TextEdit>)>, Error> {
        if !is_toolchain_yaml(doc) {
            return Err(Error::Invalid("rename 只支持 module.yaml / project.yaml".into()));
        }
        let root = host::project_of(&doc.path).and_then(|p| p.root().ok()).unwrap_or_default();
        rename::CatalogRename { refs: CatalogRefs { root } }.rename(doc, at, new_name)
    }
}

/// search 的三类真源：模块名（model::read_project）、catalog 键
/// （cache::catalog_keys）、yaml 顶层键（schema_data::top_keys）。
/// 共享读取回调（避免重复书写复杂类型）。
type SharedRead = std::rc::Rc<dyn Fn(&str) -> Option<String>>;

struct SearchSources {
    root: String,
    read: SharedRead,
}

impl search::SearchDataSource for SearchSources {
    fn modules(&self) -> Vec<search::SourceHit> {
        model::read_project(&self.root, &*self.read)
            .modules
            .into_iter()
            .map(|m| search::SourceHit { name: m.id, path: m.path, line: 0 })
            .collect()
    }

    fn catalog_keys(&self) -> Vec<search::SourceHit> {
        // 计划三 Task 3：词表仍来自 cache::catalog_keys（find_upward 覆盖
        // 子目录），锚点取 catalogrefs 反查到的第一条真实引用位置（真实
        // 文件 + 实际行）；无引用（仅声明未引用）回退 {root}/module.yaml。
        // P6 Task 3：锚点走 cache::catalog_anchor 缓存——compute 一次
        // search_text("$catalog.") 取全部引用，命中缓存后零次 search_text
        // （原先每键一次检索的 N 倍放大消除）；缓存未覆盖的键回退实时
        // catalog_key_refs（storage 未授权 / 词表键不在锚点表内时）。
        let root = self.root.clone();
        let keys = cache::catalog_keys(&root, &*self.read);
        let search = |q: &openidea_plugin::TextQuery| -> Vec<openidea_plugin::TextMatch> {
            host::project_of(&root)
                .and_then(|p| p.search_text(q, catalogrefs::ANCHOR_SEARCH_LIMIT).ok())
                .map(|s| s.matches)
                .unwrap_or_default()
        };
        let anchors = cache::catalog_anchor(&root, &keys, &*self.read, &search);
        keys.into_iter()
            .map(|k| match anchors.get(&k) {
                Some((path, line)) => {
                    search::SourceHit { name: k, path: path.clone(), line: *line }
                }
                None => {
                    let refs = catalogrefs::catalog_key_refs(&root, &k);
                    search::catalog_anchor(&root, &k, &refs)
                }
            })
            .collect()
    }

    fn yaml_keys(&self) -> Vec<search::SourceHit> {
        // 计划三 Task 3 验收：Project 键 target 指向 project.yaml，module
        // 键指向 module.yaml（schema 键表无行信息，行保持 0 占位）；重名
        // 键（罕见）按先见归属。
        let module_path = format!("{}/module.yaml", self.root.trim_end_matches('/'));
        let project_path = format!("{}/project.yaml", self.root.trim_end_matches('/'));
        let candidates = schema_data::top_keys(schema_data::SchemaFile::Module)
            .into_iter()
            .map(|e| (e.name.to_string(), module_path.clone()))
            .chain(
                schema_data::top_keys(schema_data::SchemaFile::Project)
                    .into_iter()
                    .map(|e| (e.name.to_string(), project_path.clone())),
            );
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for (name, path) in candidates {
            if seen.insert(name.clone()) {
                out.push(search::SourceHit { name, path, line: 0 });
            }
        }
        out
    }
}

impl openidea_plugin::search::SearchProvider for Main {
    fn search(
        &mut self,
        category: &str,
        query: &str,
        limit: u32,
        ctx: &Invocation,
    ) -> Result<openidea_plugin::search::SearchPage, Error> {
        let root = ctx.project().and_then(|p| p.root().ok()).unwrap_or_default();
        let handle = ctx.project();
        let read = std::rc::Rc::new(move |p: &str| {
            handle.as_ref().and_then(|pj| pj.read_file(p).ok())
        });
        search::CatalogSearch { source: SearchSources { root, read } }.search(category, query, limit, ctx)
    }
}

impl openidea_plugin::inlay_hints::InlayHints for Main {
    fn inlay_hints(&mut self, doc: &Document, _range: Range) -> Vec<openidea_plugin::inlay_hints::InlayHint> {
        if !is_toolchain_yaml(doc) {
            return Vec::new();
        }
        let handle = host::project_of(&doc.path);
        let read = move |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        inlays::hints_for(doc, Box::new(read))
    }
}

impl DiagnosticsProvider for Main {
    fn diagnostics(&mut self, doc: &Document) -> Vec<openidea_plugin::Diagnostic> {
        if doc.language == "kotlin" {
            // Task 13：轻量语法级诊断（未闭合块注释 / 顶层声明重复）。
            return kotlinnav::check_kotlin(&doc.text);
        }
        if doc.language != "yaml" {
            return Vec::new();
        }
        // Exact file-name match (any separator), not `ends_with`: a path like
        // `my-module.yaml` must not be treated as `module.yaml`.
        let file = doc.path.rsplit(['/', '\\']).next().unwrap_or("");
        if file == "module.yaml" {
            let mut out = diagnostics_check::check_module_yaml(&doc.text);
            // Surface YAML parse failures (Task 2 `parse_module_yaml`) as one
            // whole-document error instead of dropping them silently.
            if model::parse_module_yaml(&doc.text, &doc.path).is_err() {
                out.insert(
                    0,
                    openidea_plugin::Diagnostic::new(
                        Default::default(),
                        openidea_plugin::Severity::Error,
                        "invalid YAML",
                    )
                    .code("invalid-yaml"),
                );
            }
            out
        } else if file == "project.yaml" {
            let mut out = diagnostics_check::check_project_yaml(&doc.text);
            if serde_yaml::from_str::<serde_yaml::Value>(&doc.text).is_err() {
                out.insert(
                    0,
                    openidea_plugin::Diagnostic::new(
                        Default::default(),
                        openidea_plugin::Severity::Error,
                        "invalid YAML",
                    )
                    .code("invalid-yaml"),
                );
            }
            out
        } else {
            Vec::new()
        }
    }
}

/// Task 15：项目根归一化。宿主传 `workspace_root.to_string_lossy()`
/// （Windows 原生反斜杠、可能带尾分隔符），SDK `Project::root()` 返回
/// IPC 形式（wit_host.rs:1141：paths reach plugins in IPC form `/` on
/// Windows）——精确比较永不相等，必须先归一化再比。
fn norm_root(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

impl ExecutionConfigurations for Main {
    fn execution_configurations(&mut self, project_root: &str) -> Vec<PluginExecutionConfiguration> {
        // The export callback only reads project files; window APIs are forbidden here.
        let projects = host::projects().unwrap_or_default();
        // Only the project matching `project_root`（归一化后比较）; never fall
        // back to another project's files (a mismatched root yields an empty list).
        let wanted = norm_root(project_root);
        let project = match projects
            .iter()
            .find(|p| p.root().ok().as_ref().map(|r| norm_root(r)).as_deref() == Some(wanted.as_str()))
        {
            Some(p) => p,
            None => return Vec::new(),
        };
        // 用 IPC 形式的根构造文件路径（cwd/路径拼接同形），read_file 入参也
        // 归一化为 `/` 分隔：真实宿主按 PathBuf 解析无所谓，mock 按文本匹配。
        let root = match project.root() {
            Ok(r) => norm_root(&r),
            Err(_) => norm_root(project_root),
        };
        let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
        runconfigs::configurations_for(&root, &read)
    }
}

impl TestResults for Main {
    fn parse(&mut self, config: &str, chunk: &str) -> Vec<PluginTestEvent> {
        // Per-config buckets keep residual-line buffers and pending-failure
        // state apart when several test runs stream concurrently.
        self.parsers.borrow_mut().entry(config.to_string()).or_default().feed(chunk)
    }

    fn select_tests(&mut self, _config: &str, tests: &[Vec<String>]) -> Option<Vec<String>> {
        testparse::TestOutputParser::new().select_args(tests)
    }
}

register_plugin!(
    // code_actions 随 providers arm 导出（__providers_exports 内含 code_actions fn），
    // 宏无独立 code_actions 分支（Task 7 trait 签名核实结论）。
    Main, providers, diagnostics, execution_configurations, test_results, views, semantic_tokens, indexing, hover,
    inlay_hints, rename, search
);

// ---- Task 13: document-indexer export for .kt files ----

/// .kt 文件交给自研索引；其余文件（理论上不会被宿主分发，保险起见）返回空边。
fn is_kotlin_file(path: &str) -> bool {
    path.rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase().ends_with(".kt")
}

impl DocumentIndexer for Main {
    fn index(&mut self, doc: &IndexDocument) -> Edges {
        if !is_kotlin_file(&doc.path) {
            return Edges::default();
        }
        kotlinnav::index(doc)
    }
}

// ---- Task 14: Run/Test Kotlin (current module) ----

/// 「Run/Test Kotlin (current module)」：从命令目标文件（projectView 选中
/// 的路径优先，退化为当前编辑器文件）向上找最近 `module.yaml` 定模块，
/// 再用 `host::start_run` 启动本插件导出的对应 run/test 配置。找不到模块
/// 或配置不存在时 notify Info，不报错打断。
fn run_kotlin(ctx: &Invocation, test: bool) -> Result<Option<String>, Error> {
    let project = ctx.project().ok_or("run/test needs an open project window")?;
    let root = project.root().ok().unwrap_or_default();
    let path = ctx
        .selected_paths()
        .first()
        .cloned()
        .or_else(|| ctx.editor().map(|e| e.path()))
        .unwrap_or_default();
    let read = |p: &str| project.read_file(p).ok();
    let kind = if test { "test" } else { "run" };
    match runconfigs::config_id_for_file(&root, &path, &read, test) {
        Some((module, config_id)) => match host::start_run(&config_id, &[], false) {
            Ok(run_id) => Ok(Some(format!("started {config_id} ({run_id})"))),
            Err(_) => {
                host::notify(
                    NotificationLevel::Info,
                    "Kotlin Toolchain",
                    &format!("模块 {module} 没有可用的 {kind} 配置（run 仅支持 product: jvm/app 模块）"),
                );
                Ok(None)
            }
        },
        None => {
            host::notify(
                NotificationLevel::Info,
                "Kotlin Toolchain",
                "未找到 Kotlin Toolchain 模块（向上未找到 module.yaml）",
            );
            Ok(None)
        }
    }
}

// ---- Task 12: semantic-tokens provider wiring ----

impl SemanticTokens for Main {
    fn semantic_tokens(&mut self, doc: &Document) -> Vec<SemanticToken> {
        if doc.language != "kotlin" {
            return Vec::new();
        }
        tokens::tokenize(&doc.text)
    }
}


// ---- Task 8: project detection, status item and event-driven refresh ----

/// The status bar item this plugin owns.
const STATUS_ID: &str = "kotlin-toolchain";

/// 只订阅配置文件：非配置文件改动不应唤醒插件刷新状态。
pub const SUBSCRIBE_GLOBS: [&str; 3] = ["**/module.yaml", "**/project.yaml", "**/*.toml"];
/// The `when`-clause context key reflecting whether the project is ours.
const CONTEXT_KEY: &str = "kotlinToolchain.active";
/// The configuration files whose changes trigger a status refresh.
const CONFIG_FILES: [&str; 3] = ["project.yaml", "module.yaml", "catalog.yaml"];

/// True when `root` is a Kotlin Toolchain project: it holds a `project.yaml`
/// (multi-module) or a root `module.yaml` (single-module), the root markers of
/// the 0.14.1 layout. A Gradle-only directory (`build.gradle.kts` etc.) is not
/// one, and neither is a bare `catalog.yaml`.
pub fn is_toolchain_project(root: &str, read: &dyn Fn(&str) -> Option<String>) -> bool {
    ["project.yaml", "module.yaml"].iter().any(|name| read(&format!("{root}/{name}")).is_some())
}

/// True when `path` is one of the configuration files and lies inside `root`
/// (`\` and `/` are both accepted as separators).
fn touches_config(path: &str, root: &str) -> bool {
    let path = path.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let file = path.rsplit('/').next().unwrap_or("");
    CONFIG_FILES.contains(&file) && (root.is_empty() || path.starts_with(&format!("{root}/")))
}

/// Recomputes toolchain-ness for `root` and mirrors it into the context key
/// and the status bar item (tooltip lists the module count).
fn refresh_project_status(root: &str, read: &dyn Fn(&str) -> Option<String>) {
    let active = is_toolchain_project(root, read);
    let _ = host::set_context(CONTEXT_KEY, ContextValue::Flag(active));
    if active {
        let modules = model::read_project(root, read).modules.len();
        host::set_status_item(
            STATUS_ID,
            &StatusItem {
                text: "Kotlin Toolchain".into(),
                tooltip: Some(format!(
                    "{modules} modules · 安装 kotlin-lsp 可获得完整源码导航（宿主已内置配置）"
                )),
                command: None,
            },
        );
    } else {
        host::remove_status_item(STATUS_ID);
    }
}

impl Main {
    fn refresh_all_projects(&mut self) {
        for project in host::projects().unwrap_or_default() {
            let root = project.root().unwrap_or_default();
            let read = |path: &str| -> Option<String> { project.read_file(path).ok() };
            refresh_project_status(&root, &read);
        }
    }
}

impl Plugin for Main {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        // File-change events drive the status refresh; requires `events`.
        // 精确 glob 订阅：宿主只派发匹配配置文件的改动，非配置文件不唤醒插件。
        let _ = host::subscribe_paths("files-changed", &SUBSCRIBE_GLOBS);
        // P2①：控制台 ERROR/WARN 着色 + file:line:col 链接规则。best-effort：
        // 规则被拒绝（如宿主不支持）不应阻断 activate 其余初始化。
        let _ = console_view::install();
        self.refresh_all_projects();
        Ok(())
    }

    fn handle_events(&mut self, events: &[Event], _ctx: &Invocation) {
        for event in events {
            if let Event::FilesChanged(batch) = event {
                for project in host::projects().unwrap_or_default() {
                    let root = project.root().unwrap_or_default();
                    let changed = batch
                        .created
                        .iter()
                        .chain(&batch.modified)
                        .chain(&batch.removed)
                        .any(|path| touches_config(path, &root));
                    if changed {
                        // Task 3：配置文件变化 → 该项目的 catalog 键表缓存失效，
                        // 下次补全直读新内容。
                        cache::invalidate(&root);
                        let read = |path: &str| -> Option<String> { project.read_file(path).ok() };
                        refresh_project_status(&root, &read);
                    }
                }
            }
        }
    }

        fn run_command(&mut self, id: &str, ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
        match id {
            "show-problems" => show_problems(ctx),
            "sync" => sync_command(ctx),
            "run-kotlin" => run_kotlin(ctx, false),
            "test-kotlin" => run_kotlin(ctx, true),
            console_view::OPEN_LOCATION_COMMAND => open_location_command(ctx, arg),
            "kt-clean" => batch_command(ctx, "kt-clean", &["clean"]),
            "kt-check" => batch_command(ctx, "kt-check", &["check"]),
            "kt-package" => batch_command(ctx, "kt-package", &["package"]),
            "kt-convert" => batch_command(ctx, "kt-convert", &["tool", "convert-project"]),
            "kt-jaeger" => batch_command(ctx, "kt-jaeger", &["tool", "jaeger"]),
            "kt-init" => kt_init_command(ctx, arg),
            "kt-show-modules" | "kt-show-tasks" | "kt-show-deps" => {
                show_view_command(self, ctx, id)
            }
            _ => Err(format!("unknown command {id}").into()),
        }
    }
}

// ---- 计划二 Task 2（P4②③④）：一次性命令批 ----

/// `kt-clean` / `kt-check` / `kt-package` / `kt-convert`（=`tool
/// convert-project`）/ `kt-jaeger`（=`tool jaeger`）：全部经
/// `host::open_log_tab(ProcessLog)` 委托宿主 spawn 并跟随输出（SDK
/// host.rs:1525）。插件不自行 run_command 读完整输出——这类一次性命令
/// 没有结构化产物，跟随式日志即可。`key` 用命令 id（宿主按 key 复用
/// tab），`title` 用人类可读的子命令名。
fn batch_command(ctx: &Invocation, id: &str, args: &[&str]) -> Result<Option<String>, Error> {
    ctx.project().ok_or(format!("{id} needs an open project window"))?;
    let title = format!("kotlin {}", args.join(" "));
    host::open_log_tab(id, &title, &openidea_plugin::details::ProcessLog::new(cli::KOTLIN_PROGRAM, args))?;
    Ok(Some(format!("opened {title}")))
}

/// `kt-show-modules` / `kt-show-tasks` / `kt-show-deps`：记录要展示的
/// 子命令，把已声明的 `kotlin-show` 视图带前（`host::reveal_view`），再
/// `host::refresh_view` 触发一次重渲染（渲染时按 `show_tab` 拉取 CLI）。
fn show_view_command(main: &mut Main, ctx: &Invocation, id: &str) -> Result<Option<String>, Error> {
    let cmd = showcmd::command_for_id(id).ok_or_else(|| format!("unknown command {id}"))?;
    ctx.project().ok_or(format!("{id} needs an open project window"))?;
    main.show_tab.set(Some(cmd));
    host::reveal_view(showcmd::SHOW_VIEW_ID)?;
    host::refresh_view(showcmd::SHOW_VIEW_ID);
    Ok(Some(format!("revealed {} (kotlin show {})", showcmd::SHOW_VIEW_ID, cmd.subcommand())))
}

/// Task 4（P5）：`kt-init` —— `kotlin init` 薄封装。arg=模板 id（四模板
/// 枚举校验，清单来自本机 `kotlin init --help` 实测），拼装
/// `init --from-template <t> --target-dir <工程根> --no-git --no-ai` 后经
/// `host::run_command` 执行（SDK host.rs:1658；cwd 由宿主按 project 决定，
/// 故显式传 ctx.project()）。Task 2（P6）判定语义：非零退出必失败（stderr
/// 原样透传）；零退出且 stderr 非空视为成功，stderr 原文带警告前缀并入返回文案。
fn kt_init_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    const TEMPLATES: [&str; 4] =
        ["jvm-cli", "kotlin-multiplatform-library", "ktor-server", "spring-boot-kotlin"];
    let template = arg.ok_or("kt-init needs a template id argument")?;
    if !TEMPLATES.contains(&template) {
        return Err(Error::Invalid(format!(
            "kt-init：非法模板 id {template:?}，合法值：{}",
            TEMPLATES.join(" | ")
        )));
    }
    let project = ctx.project().ok_or("kt-init needs an open project window")?;
    let root = project.root().unwrap_or_default();
    if root.is_empty() {
        return Err(Error::Invalid("kt-init：无法确定工程目录".into()));
    }
    let cmd = cli::kotlin_init_command(template, &root);
    let out = host::run_command(&cmd, Some(&project), None)?;
    if out.status.unwrap_or(1) != 0 {
        return Err(Error::Invalid(format!(
            "kotlin init 失败（status {:?}）：\n{}",
            out.status, out.stderr
        )));
    }
    if out.stderr.is_empty() {
        Ok(Some(format!("kotlin init {template} → {root} done")))
    } else {
        Ok(Some(format!(
            "kotlin init {template} → {root} done（警告）：\n{}",
            out.stderr
        )))
    }
}

/// P2①：控制台链接点击回调——解析 `path[:line[:col]]`，相对路径接工程根，
/// 缺行/列默认 0，调 `host::open_location` 跳转。解析失败 notify 后静默返回。
fn open_location_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let arg = arg.ok_or("open-location needs a path[:line[:col]] argument")?;
    let parsed = match console_view::parse_location_arg(arg) {
        Some(p) => p,
        None => {
            host::notify(
                NotificationLevel::Warning,
                "Kotlin Toolchain",
                &format!("无法解析跳转参数：{arg}"),
            );
            return Ok(None);
        }
    };
    // 相对路径接工程根（绝对路径 / 盘符路径原样）；IPC 形式的根用 `/` 分隔。
    let root = ctx.project().and_then(|p| p.root().ok()).unwrap_or_default();
    let path = parsed.path.replace('\\', "/");
    let absolute = if !path.starts_with('/') && path.as_bytes().get(1) != Some(&b':') && !root.is_empty() {
        format!("{root}/{path}")
    } else {
        path
    };
    host::open_location(&absolute, parsed.line, parsed.column)?;
    Ok(Some(format!("opened {absolute}:{}:{}", parsed.line, parsed.column)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{mock_project, project_yaml, APP_MODULE_YAML, LIB_MODULE_YAML};
    use openidea_plugin::views::Views;

    #[test]
    fn unknown_command_errors() {
        let host = openidea_plugin::mock::MockHost::install();
        let err = Main::default().run_command("nope", &host.invocation(), None).unwrap_err();
        assert_eq!(err.to_string(), "unknown command nope");
    }

    // ---- P2① (计划二 Task 1): console links + rules ----

    #[test]
    fn activate_registers_console_rules_and_links() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "events"]);
        // mock 的 set_console_links 拒绝未声明的命令：先登记自有命令。
        mock.on_own_command(console_view::OPEN_LOCATION_COMMAND, |_| Ok(None));
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain")).unwrap();

        // 着色规则：ERROR 红、WARN 黄，整行；条数 ≤100、pattern ≤512 字节。
        let rules = mock.console_rules();
        assert!(rules.len() <= 100);
        let err_rule = rules.iter().find(|r| r.pattern == "ERROR").expect("ERROR rule");
        assert_eq!(err_rule.foreground.as_deref(), Some("red"));
        assert!(err_rule.whole_line);
        let warn_rule = rules.iter().find(|r| r.pattern == "WARN").expect("WARN rule");
        assert_eq!(warn_rule.foreground.as_deref(), Some("yellow"));
        assert!(warn_rule.whole_line);

        // 链接规则：file:line:col → open-location 命令，参数模板捕获三组。
        let links = mock.console_links();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].command, console_view::OPEN_LOCATION_COMMAND);
        assert_eq!(links[0].argument.as_deref(), Some(console_view::LINK_ARGUMENT));
        assert!(links[0].pattern.len() <= 512);
        // 共享子集合规：无命名组（`(?P<` / `(?<`）、无 lookaround（`(?=`/`(?!`）、
        // 无反向引用（`\1`）、无 POSIX 类（`[[:`）。
        let p = &links[0].pattern;
        assert!(!p.contains("(?P<") && !p.contains("(?<") && !p.contains("(?=") && !p.contains("(?!"));
        assert!(!p.contains("\\1") && !p.contains("[[:"));
    }

    #[test]
    fn parse_location_args() {
        // 相对路径 + 行 + 列。
        let p = console_view::parse_location_arg("src/main.kt:12:5").unwrap();
        assert_eq!((p.path.as_str(), p.line, p.column), ("src/main.kt", 12, 5));
        // Windows 盘符绝对路径不被拆坏。
        let p = console_view::parse_location_arg("C:/proj/src/Main.kt:3:1").unwrap();
        assert_eq!(p.path, "C:/proj/src/Main.kt");
        assert_eq!((p.line, p.column), (3, 1));
        // 只有行 → 列默认 0。
        let p = console_view::parse_location_arg("src/main.kt:12").unwrap();
        assert_eq!((p.path.as_str(), p.line, p.column), ("src/main.kt", 12, 0));
        // 纯路径 → 行列默认 0。
        let p = console_view::parse_location_arg("src/main.kt").unwrap();
        assert_eq!((p.path.as_str(), p.line, p.column), ("src/main.kt", 0, 0));
        // 反斜杠归一化为 `/`。
        let p = console_view::parse_location_arg("src\\main.kt:1:2").unwrap();
        assert_eq!(p.path, "src/main.kt");
        // 空参数 / 纯数字（无路径）拒绝。
        assert!(console_view::parse_location_arg("").is_none());
        assert!(console_view::parse_location_arg("   ").is_none());
        assert!(console_view::parse_location_arg(":12:5").is_none());
        // 未替换的参数模板（捕获替换未生效时）不产出文件名。
        assert!(console_view::parse_location_arg(console_view::LINK_ARGUMENT).is_none());
    }

    #[test]
    fn open_location_command_joins_project_root() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let out = m
            .run_command(
                console_view::OPEN_LOCATION_COMMAND,
                &mock.invocation(),
                Some("src/main.kt:12:5"),
            )
            .unwrap();
        assert_eq!(out.as_deref(), Some("opened /proj/src/main.kt:12:5"));
        let locs = mock.opened_locations();
        assert_eq!(locs.len(), 1);
        assert_eq!(&locs[0], &("/proj/src/main.kt".to_string(), 12u32, 5u32));
    }

    #[test]
    fn open_location_command_keeps_absolute_paths() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            console_view::OPEN_LOCATION_COMMAND,
            &mock.invocation(),
            Some("C:/other/src/Main.kt:3:1"),
        )
        .unwrap();
        let locs = mock.opened_locations();
        assert_eq!(&locs[0], &("C:/other/src/Main.kt".to_string(), 3u32, 1u32));
    }

    #[test]
    fn open_location_command_unparseable_notifies_without_jump() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let out = m
            .run_command(console_view::OPEN_LOCATION_COMMAND, &mock.invocation(), Some(":12:5"))
            .unwrap();
        assert!(out.is_none());
        assert!(mock.opened_locations().is_empty());
        assert!(mock.notifications().iter().any(|n| n.body.contains("无法解析跳转参数")));
    }

    #[test]
    fn open_location_command_without_arg_errors() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        let mut m = Main::default();
        let err = m
            .run_command(console_view::OPEN_LOCATION_COMMAND, &mock.invocation(), None)
            .unwrap_err();
        assert!(err.to_string().contains("argument"));
    }

    #[test]
    fn show_problems_publishes_diagnostics() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let fixture = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/problems-output-0.14.1.txt"
        ))
        .unwrap();
        mock.on_process("kotlin", move |args, _stdin| {
            assert_eq!(args, &["build".to_string()]);
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: fixture.clone(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let result = m.run_command("show-problems", &mock.invocation(), None).unwrap();
        assert_eq!(result.as_deref(), Some("published 3 diagnostics"));
        let diags = mock.diagnostics();
        let file = diags.get("/proj/src/main.kt").expect("diagnostics published");
        assert_eq!(file.len(), 3);
        assert!(file.iter().any(|d| d.severity == Severity::Error && d.range.start.line == 1));
        assert!(file.iter().any(|d| d.severity == Severity::Warning && d.range.start.line == 4));
        // The command really ran `kotlin build` inside the project.
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
    }

    #[test]
    fn stale_paths_cleared() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin", "storage"]);
        mock.set_project_root(Some("/proj"));
        // 上一轮对 a.yaml 与 b.yaml 都发布过诊断（storage 记录在案）。
        host::storage::set(published_paths_key(), r#"["/proj/a.yaml","/proj/b.yaml"]"#).unwrap();
        host::publish_diagnostics(
            "/proj/b.yaml",
            &[openidea_plugin::Diagnostic::new(
                Default::default(),
                Severity::Error,
                "old",
            )],
        )
        .unwrap();
        // 本轮只报 a.yaml：b.yaml 的旧诊断必须被清零。
        let fixture = "    ╭─ ERROR: boom\n    │ → a.yaml:1:1 (probe)\n    │\n  1 │ val x = y\n    │         ⌃\n    ╰─\nERROR: Task ':probe:compileJvm' failed: Kotlin compilation failed with 1 errors (see above)\n".to_string();
        mock.on_process("kotlin", move |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: fixture.clone(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let result = m.run_command("show-problems", &mock.invocation(), None).unwrap();
        assert_eq!(result.as_deref(), Some("published 1 diagnostics"));
        let diags = mock.diagnostics();
        assert!(diags.contains_key("/proj/a.yaml"), "{:?}", diags.keys());
        // MockHost 不记录空集发布，但空集发布会从 map 里移除该路径——
        // 即 publish_diagnostics("/proj/b.yaml", []) 的可观测效果。
        assert!(!diags.contains_key("/proj/b.yaml"), "stale path must be cleared");
        // storage 键更新为本轮实际发布的路径列表。
        let stored = host::storage::get(published_paths_key()).unwrap().unwrap();
        assert_eq!(stored, r#"["/proj/a.yaml"]"#);
    }

    #[test]
    fn show_problems_unknown_format_notifies_and_publishes_nothing() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "some unrecognized tool output\n".into(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let result = m.run_command("show-problems", &mock.invocation(), None).unwrap();
        assert!(result.is_none());
        assert!(mock.provider_diagnostics().is_empty());
        let notes = mock.notifications();
        assert!(notes.iter().any(|n| n.body.contains("无法解析输出")));
    }

    #[test]
    fn non_yaml_documents_are_ignored() {
        // LSP-first 后 definition 会走 host::project_of——mock 宿主必须装好。
        let _mock = openidea_plugin::mock::MockHost::install();
        let doc = Document {
            path: "/p/main.kt".into(),
            language: "kotlin".into(),
            version: 1,
            text: String::new(),
        };
        let mut m = Main::default();
        assert!(m.completion(&doc, Default::default(), None).is_empty());
        assert!(m.definition(&doc, Default::default()).is_empty());
    }

    #[test]
    fn code_actions_wiring_via_mock_host() {
        // Task 7：unknown-key 选区行给出 rename quick-fix；合法文件无动作。
        // quickfix 读路径已收紧为 host::project_of——测试须装 mock 宿主。
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        _mock.set_project_root(Some("/p"));
        let doc = Document {
            path: "/p/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "productt:\n  type: jvm/app\n".into(),
        };
        let mut m = Main::default();
        let sel = Range { start: Position::new(0, 0), end: Position::new(0, 5) };
        let actions = m.code_actions(&doc, sel);
        // rename 修复 + missing-product 插入修复（该文本也缺 product）。
        assert_eq!(actions.len(), 2);
        assert!(actions.iter().any(|a| a.title == "Rename to 'product'"));

        let ok = Document { text: "product: jvm/lib\n".into(), ..doc };
        assert!(m.code_actions(&ok, sel).is_empty());
    }

    #[test]
    fn mock_editor_completion_and_definition_nonempty() {
        let host = openidea_plugin::mock::MockHost::install();
        // Completion reads go through the project resource (`Project::read_file`),
        // served by the mock's `add_file` map; `project_of` resolves the doc path.
        let root_path = "/ktc-mock-proj";
        host.set_project_root(Some(root_path));
        host.add_file(&format!("{root_path}/catalog.yaml"), "catalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n");
        let text = "dependencies:\n  - $catalog.ktor\n";
        host.add_file(&format!("{root_path}/module.yaml"), text);
        host.open_editor(&format!("{root_path}/module.yaml"), "yaml", text, &[]);
        let doc = Document {
            path: format!("{root_path}/module.yaml"),
            language: "yaml".into(),
            version: 1,
            text: text.to_string(),
        };
        let mut m = Main::default();
        // Completion on the `- ` line: catalog refs and keys.
        let items = m.completion(&doc, Position::new(1, 4), None);
        let ls: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert!(ls.contains(&"$catalog.".to_string()), "refs missing: {ls:?}");
        assert!(ls.contains(&"$catalog.ktor".to_string()), "keys missing: {ls:?}");
        // Definition jumps into catalog.yaml at the `ktor:` line.
        let locs = m.definition(&doc, Position::new(1, 14));
        assert_eq!(locs.len(), 1);
        assert!(locs[0].path.replace('\\', "/").ends_with("/catalog.yaml"));
        assert_eq!(locs[0].range.start.line, 1);
        // Top-level indent still gives the key table.
        let top = m.completion(&doc, Position::new(0, 0), None);
        assert!(top.iter().any(|i| i.label == "product"));
    }

    #[test]
    fn providers_return_empty() {
        // execution_configurations now consults the host; a mock must be installed.
        let host = openidea_plugin::mock::MockHost::install();
        let doc = Document {
            path: "/p/project.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: String::new(),
        };
        let mut m = Main::default();
        assert!(m.diagnostics(&doc).is_empty());
        assert!(m.execution_configurations("/p").is_empty());
        // Export path must not touch window APIs (pick/input/message).
        assert!(host.message_calls().is_empty());
        assert!(host.pick_at_calls().is_empty());
        assert!(m.parse("kotlin test", "x").is_empty());
    }

    #[test]
    fn diagnostics_wiring_via_mock_host() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install();
        // A module.yaml with an unknown key surfaces through refresh_diagnostics.
        mock.open_editor("/proj/app/module.yaml", "yaml", "dependencies:\n  - just-a-word\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/app/module.yaml"].clone();
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("bad-dependency")));
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("missing-product") && d.severity == Severity::Error));

        // A clean module.yaml yields nothing (and clears stale entries).
        mock.open_editor("/proj/app/module.yaml", "yaml", "product: jvm/app\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/app/module.yaml"));

        // Non-yaml paths and other yaml files are not checked.
        mock.open_editor("/proj/app/main.rs", "rust", "bogus: 1\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/app/main.rs"));
        mock.open_editor("/proj/other.yaml", "yaml", "bogus: 1\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/other.yaml"));

        // project.yaml goes through the project rule set (no product required).
        mock.open_editor("/proj/project.yaml", "yaml", "modules:\n  - //app\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/project.yaml"));

        // Broken YAML surfaces as an invalid-yaml error.
        mock.open_editor("/proj/project.yaml", "yaml", "modules: [unclosed\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/project.yaml"].clone();
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("invalid-yaml")));
    }

    #[test]
    fn kotlin_command_builds_argv() {
        let cmd = cli::kotlin_command(&["test"]);
        assert_eq!(cmd.get_program().to_string_lossy(), "kotlin");
        let dbg = format!("{cmd:?}");
        assert!(dbg.contains(r#""test""#));
    }

    // ---- Task 8: project detection, status item, event refresh ----

    #[test]
    fn is_toolchain_project_recognizes_project_yaml() {
        let read = |p: &str| (p.ends_with("/project.yaml")).then(|| "modules:\n  - //app\n".to_string());
        assert!(is_toolchain_project("/proj", &read));
    }

    #[test]
    fn is_toolchain_project_recognizes_root_module_yaml() {
        let read = |p: &str| (p.ends_with("/module.yaml")).then(|| "product: jvm/app\n".to_string());
        assert!(is_toolchain_project("/proj", &read));
    }

    #[test]
    fn is_toolchain_project_rejects_gradle_only() {
        let read = |p: &str| (p.ends_with("/build.gradle.kts")).then(|| "plugins {}\n".to_string());
        assert!(!is_toolchain_project("/proj", &read));
        assert!(!is_toolchain_project("/proj", &|_| None));
    }

    #[test]
    fn activate_wires_context_subscription_and_status_item() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain")).unwrap();
        assert_eq!(
            mock.context_keys().get("kotlinToolchain.active"),
            Some(&openidea_plugin::ContextValue::Flag(true))
        );
        assert!(mock.path_subscriptions().get("files-changed").is_some_and(|g| {
            SUBSCRIBE_GLOBS.iter().all(|glob| g.contains(&glob.to_string()))
        }));
        let items = mock.status_items();
        let item = items.get("kotlin-toolchain").expect("status item set");
        assert_eq!(item.text, "Kotlin Toolchain");
        let tooltip = item.tooltip.as_deref().expect("tooltip");
        assert!(tooltip.contains('1'), "tooltip should list 1 module: {tooltip}");
    }

    #[test]
    fn subscription_globs_only_config() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain")).unwrap();
        let path_subscriptions = mock.path_subscriptions();
        let globs: Vec<&str> = path_subscriptions
            .get("files-changed")
            .expect("activate should subscribe files-changed via globs")
            .iter()
            .map(String::as_str)
            .collect();
        // Mock 语义：subscribe_paths("files-changed") 会同时把 EventKind::FilesChanged
        // 记入 subscriptions（表示可接收该类事件），过滤范围只体现在 path_subscriptions。
        // 因此「不再有无过滤订阅」以 glob 集合精确等于三配置项来钉住：
        // 改回无过滤 host::subscribe(EventKind::FilesChanged) 会使 path_subscriptions
        // 失去 "files-changed" 条目，本测试失败。
        // 已知盲区：若实现者在 subscribe_paths 之外**叠加**一条无过滤
        // host::subscribe(EventKind::FilesChanged)，MockHost 无法区分——path_subscriptions
        // 只记录 glob 过滤订阅、subscriptions() 的 FilesChanged 本就因 subscribe_paths
        // 而存在，叠加订阅在 mock 状态上不可见，本测试对叠加无过滤订阅不设防。
        assert_eq!(globs, SUBSCRIBE_GLOBS, "files-changed globs must be exactly SUBSCRIBE_GLOBS");
    }

    #[test]
    fn activate_without_toolchain_project_marks_inactive() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/gradle-proj"));
        mock.add_file("/gradle-proj/build.gradle.kts", "plugins {}\n");
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain")).unwrap();
        assert_eq!(
            mock.context_keys().get("kotlinToolchain.active"),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );
        assert!(!mock.status_items().contains_key("kotlin-toolchain"));
    }

    #[test]
    fn handle_events_files_changed_refreshes_status() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain")).unwrap();

        // A project.yaml edit that adds a second module updates the tooltip.
        mock.add_file("/proj/project.yaml", &project_yaml(&["//app", "//lib"]));
        mock.add_file("/proj/lib/module.yaml", LIB_MODULE_YAML);
        m.handle_events(
            &[openidea_plugin::Event::FilesChanged(openidea_plugin::FilesChanged {
                project: Some("/proj".into()),
                modified: vec!["/proj/project.yaml".into()],
                ..Default::default()
            })],
            &mock.invocation(),
        );
        let items = mock.status_items();
        let item = items.get("kotlin-toolchain").expect("status item kept");
        assert!(item.tooltip.as_deref().expect("tooltip").contains('2'), "tooltip: {:?}", item.tooltip);

        // Unrelated files do not touch the status item.
        mock.add_file("/proj/project.yaml", &project_yaml(&["//app"]));
        m.handle_events(
            &[openidea_plugin::Event::FilesChanged(openidea_plugin::FilesChanged {
                project: Some("/proj".into()),
                modified: vec!["/proj/src/main.kt".into()],
                ..Default::default()
            })],
            &mock.invocation(),
        );
        let items = mock.status_items();
        let item = items.get("kotlin-toolchain").expect("status item kept");
        assert!(item.tooltip.as_deref().expect("tooltip").contains('2'), "unrelated change must not refresh");

        // An event on the `removed` list (here: a stray module.yaml) also
        // triggers a refresh; the project stays active on its project.yaml.
        m.handle_events(
            &[openidea_plugin::Event::FilesChanged(openidea_plugin::FilesChanged {
                project: Some("/proj".into()),
                removed: vec!["/proj/app/module.yaml".into()],
                ..Default::default()
            })],
            &mock.invocation(),
        );
        assert_eq!(
            mock.context_keys().get("kotlinToolchain.active"),
            Some(&openidea_plugin::ContextValue::Flag(true))
        );
        assert!(mock.status_items().contains_key("kotlin-toolchain"));
    }

    // ---- Task 10: sync command ----

    #[test]
    fn sync_refreshes_status_and_notifies_module_count() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML), ("lib", LIB_MODULE_YAML)]);
        let mut m = Main::default();
        let result = m.run_command("sync", &mock.invocation(), None).unwrap();
        assert_eq!(result.as_deref(), Some("synced 2 modules, 0 parse errors"));
        // Status item refreshed with the new module count.
        let items = mock.status_items();
        let item = items.get("kotlin-toolchain").expect("status item set");
        let tooltip = item.tooltip.as_deref().expect("tooltip");
        assert!(tooltip.contains('2'), "tooltip should list 2 modules: {tooltip}");
        // Context key set true.
        assert_eq!(
            mock.context_keys().get("kotlinToolchain.active"),
            Some(&openidea_plugin::ContextValue::Flag(true))
        );
        // Summary notification sent.
        let notes = mock.notifications();
        assert!(notes.iter().any(|n| n.body.contains("已同步") && n.body.contains("2 个模块")), "{notes:?}");
    }

    #[test]
    fn sync_notifies_parse_errors_in_summary() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        // project.yaml present (project recognized) but an unreadable module.
        mock.add_file("/proj/project.yaml", &project_yaml(&["//broken"]));
        // The referenced module.yaml exists but is invalid YAML → parse error.
        mock.add_file("/proj/broken/module.yaml", "product: [unclosed\n");
        let mut m = Main::default();
        let result = m.run_command("sync", &mock.invocation(), None).unwrap();
        assert_eq!(result.as_deref(), Some("synced 0 modules, 1 parse errors"));
        let notes = mock.notifications();
        assert!(
            notes.iter().any(|n| n.body.contains("1 个解析错误")),
            "{notes:?}"
        );
    }

    #[test]
    fn sync_on_non_toolchain_project_notifies_and_leaves_status_alone() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/gradle-proj"));
        mock.add_file("/gradle-proj/build.gradle.kts", "plugins {}\n");
        let mut m = Main::default();
        let result = m.run_command("sync", &mock.invocation(), None).unwrap();
        assert!(result.is_none());
        let notes = mock.notifications();
        assert!(notes.iter().any(|n| n.body.contains("不是 Kotlin Toolchain 项目")), "{notes:?}");
        assert!(!mock.status_items().contains_key("kotlin-toolchain"));
        assert_eq!(
            mock.context_keys().get("kotlinToolchain.active"),
            Some(&openidea_plugin::ContextValue::Flag(false))
        );
    }

    #[test]
    fn sync_without_project_context_errors_gracefully() {
        let host = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        // No project root configured: the mock's invocation has no project,
        // so the command must return an error instead of panicking.
        host.set_project_root(None);
        let mut m = Main::default();
        let result = m.run_command("sync", &host.invocation(), None);
        match result {
            Err(e) => assert!(e.to_string().contains("sync needs an open project window")),
            // The mock may still supply a default project; then sync degrades
            // to the non-Toolchain notice — also graceful, no panic.
            Ok(_) => assert!(host.notifications().iter().any(|n| n.body.contains("不是 Kotlin Toolchain 项目"))),
        }
    }

    // ---- Task 13: Kotlin 源码识别 ----

    const KT_SAMPLE: &str = "class Greeter {\n    fun greet() {}\n}\nfun main() {\n    Greeter().greet()\n}\n";

    #[test]
    fn indexer_indexes_kt_documents() {
        let mut m = Main::default();
        let doc = IndexDocument {
            path: "/proj/app/src/Main.kt".into(),
            text: KT_SAMPLE.into(),
            symbols: Vec::new(),
        };
        let edges = m.index(&doc);
        let defs: Vec<&str> = edges.definitions.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(defs, vec!["kt:Greeter", "kt:greet", "kt:main"]);
        assert!(edges.references.iter().any(|a| a.key == "kt:Greeter" && a.range.start.line == 4));
        assert!(!edges.aliases.is_empty() || true, "aliases stay empty for kotlin");
        assert!(edges.aliases.is_empty());
        assert!(edges.markers.is_empty());
    }

    #[test]
    fn indexer_ignores_non_kt_files() {
        let mut m = Main::default();
        let doc = IndexDocument {
            path: "/proj/app/src/Main.rs".into(),
            text: "class Greeter {}\n".into(),
            symbols: Vec::new(),
        };
        let edges = m.index(&doc);
        assert!(edges.definitions.is_empty());
    }

    #[test]
    fn kotlin_definition_provider_hits_and_misses() {
        // LSP-first 后 definition 会走 host::project_of——mock 宿主必须装好；
        // 无 code.semantics 授权 → LSP 报错 → 落自研正则路线（既有断言不变）。
        let _mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        let mut m = Main::default();
        let doc = Document {
            path: "/proj/app/src/Main.kt".into(),
            language: "kotlin".into(),
            version: 1,
            text: KT_SAMPLE.into(),
        };
        // `Greeter().greet()` 第 4 行的 Greeter → 跳到第 0 行声明。
        let locs = m.definition(&doc, Position::new(4, 5));
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].path, "/proj/app/src/Main.kt");
        assert_eq!(locs[0].range.start, Position::new(0, 6));
        // 未知词不命中。
        assert!(m.definition(&doc, Position::new(4, 12)).is_empty());
    }

    #[test]
    fn kotlin_diagnostics_provider_reports_light_issues() {
        let mock = openidea_plugin::mock::MockHost::install();
        mock.open_editor("/proj/app/src/Bad.kt", "kotlin", "/* open\nfun dup() {}\nfun dup() {}\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/app/src/Bad.kt"].clone();
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("unclosed-block-comment")));
        assert!(diags.iter().any(|d| d.code.as_deref() == Some("duplicate-declaration")));

        // 干净文件清除旧诊断；非 kotlin 不检查。
        mock.open_editor("/proj/app/src/Ok.kt", "kotlin", "fun main() {}\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/app/src/Ok.kt"));
        mock.open_editor("/proj/app/src/x.py", "python", "/* open\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/app/src/x.py"));
    }

    #[test]
    fn status_tooltip_hints_kotlin_lsp() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.run_command("sync", &mock.invocation(), None).unwrap();
        let items = mock.status_items();
        let item = items.get("kotlin-toolchain").expect("status item");
        let tooltip = item.tooltip.as_deref().expect("tooltip");
        assert!(tooltip.contains("安装 kotlin-lsp 可获得完整源码导航"), "{tooltip}");
        assert!(!tooltip.contains('\u{fffd}'), "tooltip must be valid text");
        assert!(mock.notifications().iter().all(|n| !n.body.contains("kotlin-lsp")), "no popup for the hint");
    }

    // ---- Task 14: Run/Test Kotlin (current module) ----

    // ---- 计划二 Task 2（P4②③④）：一次性命令批（open_log_tab 委托宿主） ----

    #[test]
    fn batch_commands_open_log_tab_with_expected_args() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let cases: [(&str, Vec<&str>); 5] = [
            ("kt-clean", vec!["clean"]),
            ("kt-check", vec!["check"]),
            ("kt-package", vec!["package"]),
            ("kt-convert", vec!["tool", "convert-project"]),
            ("kt-jaeger", vec!["tool", "jaeger"]),
        ];
        let mut m = Main::default();
        for (id, _) in &cases {
            m.run_command(id, &mock.invocation(), None).unwrap().expect("each batch opens a tab");
        }
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 5, "one log tab per command");
        for (tab, (id, args)) in tabs.iter().zip(&cases) {
            assert_eq!(tab.key, *id);
            assert_eq!(tab.log.program, "kotlin");
            let expected: Vec<String> = args.iter().map(|s| s.to_string()).collect();
            assert_eq!(tab.log.args, expected, "{id} args");
        }
    }

    #[test]
    fn batch_command_without_project_errors() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["process:kotlin"]);
        mock.set_project_root(None);
        let mut m = Main::default();
        match m.run_command("kt-clean", &mock.invocation(), None) {
            Err(e) => assert!(e.to_string().contains("project window")),
            // mock 仍给默认项目时允许成功开 tab（与 sync 同样的降级口径）。
            Ok(_) => assert!(!mock.log_tabs().is_empty()),
        }
    }

    #[test]
    fn batch_commands_reuse_the_log_tab_key() {
        // 同一 key 重复触发应替换旧 tab（宿主 mock 按 key retain），不报错。
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-clean", &mock.invocation(), None).unwrap();
        m.run_command("kt-clean", &mock.invocation(), None).unwrap();
        assert_eq!(mock.log_tabs().len(), 1);
    }

    // ---- Task 4（P5）：kt-init 向导（kotlin init 薄封装） ----

    /// 非法模板 id 拒绝，且文案枚举四个合法值（与本机 `kotlin init --help` 实测一致）。
    #[test]
    fn kt_init_rejects_unknown_template() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let err = m
            .run_command("kt-init", &mock.invocation(), Some("no-such-template"))
            .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("no-such-template"), "{msg}");
        for legal in ["jvm-cli", "kotlin-multiplatform-library", "ktor-server", "spring-boot-kotlin"] {
            assert!(msg.contains(legal), "error must list {legal}: {msg}");
        }
        assert!(mock.process_runs().is_empty(), "invalid template must not spawn");
    }

    /// argv 逐项断言：init --from-template <t> --target-dir <dir> --no-git --no-ai。
    #[test]
    fn kt_init_args_match_design() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput { status: Some(0), stdout: "done".into(), stderr: String::new() })
        });
        let mut m = Main::default();
        let out = m
            .run_command("kt-init", &mock.invocation(), Some("jvm-cli"))
            .unwrap()
            .expect("success reports a summary");
        assert!(out.contains("jvm-cli"), "{out}");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(
            runs[0].args,
            vec![
                "init",
                "--from-template",
                "jvm-cli",
                "--target-dir",
                "/proj",
                "--no-git",
                "--no-ai",
            ]
        );
    }

    /// Task 2（P6）：零退出码但 stderr 非空 → 成功且文案带警告前缀 + stderr 原文，
    /// 不判 Err（kotlin init 成功路径会向 stderr 打印警告，如 JVM 参数告警）。
    #[test]
    fn kt_init_zero_status_stderr_is_warning_not_failure() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput { status: Some(0), stdout: "done".into(), stderr: "warning: Picked up JAVA_TOOL_OPTIONS".into() })
        });
        let mut m = Main::default();
        let out = m
            .run_command("kt-init", &mock.invocation(), Some("jvm-cli"))
            .unwrap()
            .expect("zero status with stderr is a success, not an Err");
        assert!(out.contains("警告"), "{out}");
        assert!(out.contains("warning: Picked up JAVA_TOOL_OPTIONS"), "{out}");
    }

    /// CLI 非零退出 / 非空 stderr 原样透传：Error 文案含 stderr 原文，不吞。
    #[test]
    fn kt_init_surfaces_cli_failure() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput { status: Some(1), stdout: String::new(), stderr: "error: target dir not empty".into() })
        });
        let mut m = Main::default();
        let err = m.run_command("kt-init", &mock.invocation(), Some("ktor-server")).unwrap_err();
        assert!(err.to_string().contains("error: target dir not empty"), "{err}");
    }

    #[test]
    fn find_upward_reaches_project_root_above_module_dir() {
        // The resolved root can be the module dir (it holds module.yaml);
        // catalog files live above it, at the project root.
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => Some("[libraries]\nktor = { module = \"io.ktor:ktor-core\" }\n".into()),
                _ => None,
            }
        };
        let text = find_upward("/proj/app", "libs.versions.toml", &read).expect("found at project root");
        let keys = completion::declared_toml_library_keys(&text);
        assert_eq!(keys, vec!["ktor".to_string()]);
        assert!(find_upward("/proj/app", "catalog.yaml", &read).is_none());
    }

    fn mock_toolchain_project() -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML), ("lib", LIB_MODULE_YAML)]);
        // 注册插件导出的执行配置（与 execution_configurations 导出同构）。
        let read = |p: &str| -> Option<String> {
            let norm = p.replace('\\', "/");
            match norm.as_str() {
                "/proj/project.yaml" => Some(project_yaml(&["//app", "//lib"])),
                "/proj/app/module.yaml" => Some("product: jvm/app\n".into()),
                "/proj/lib/module.yaml" => Some("product: jvm/library\n".into()),
                _ => None,
            }
        };
        let app_configs: Vec<_> = runconfigs::configurations_for("/proj", &read)
            .into_iter()
            .filter(|c| c.launch.config.id.starts_with("kt.app."))
            .collect();
        mock.set_execution_configurations(app_configs);
        mock
    }

    /// P7 遗留 #1 钉测试：mock_toolchain_project 的 project.yaml 内容必须
    /// 来自 testing::project_yaml helper（不得回退硬编码字符串）。
    #[test]
    fn mock_toolchain_project_yaml_comes_from_helper() {
        let _mock = mock_toolchain_project();
        let pj = openidea_plugin::host::project_of("/proj/app/module.yaml").expect("落根内");
        assert_eq!(
            pj.read_file("/proj/project.yaml").ok().as_deref(),
            Some(project_yaml(&["//app", "//lib"]).as_str())
        );
    }

    /// P7 遗留 #3 钉测试：锚点 compute 的 `$catalog.` 全量查询不得被
    /// SEARCH_LIMIT 截断——1500 条匹配中被截掉的靠后键必须仍拿到真实
    /// 锚点（而非 line-0 回退）。
    #[test]
    fn anchor_search_not_truncated_by_single_query_limit() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-lim"));
        mock_project(&mock, "/ktc-lim", &[("app", APP_MODULE_YAML)]);
        mock.add_file("/ktc-lim/catalog.yaml", "catalog:\n  ktor: x\n  late: y\n");
        mock.on_search(|q, limit| {
            assert_eq!(q.pattern, "$catalog.", "锚点 compute 走全量前缀查询");
            let mut matches = Vec::new();
            for i in 0..1500u32 {
                let (key, line) = if i == 1400 { ("late", 9u32) } else { ("filler", 1u32) };
                let end = 4 + 9 + key.encode_utf16().count() as u32;
                matches.push(openidea_plugin::TextMatch {
                    location: Location {
                        path: "/ktc-lim/app/module.yaml".into(),
                        range: Range::new(Position::new(line, 4), Position::new(line, end)),
                    },
                    line: format!("  - $catalog.{key}"),
                });
            }
            let n = (limit as usize).min(matches.len());
            let limit_hit = matches.len() > n;
            Ok(openidea_plugin::TextSearch { matches: matches.drain(..n).collect(), limit_hit })
        });
        let mut m = Main::default();
        use openidea_plugin::search::SearchProvider as _;
        let page = m.search("kotlin-toolchain", "late", 100, &mock.invocation()).expect("search ok");
        let item = page.items.iter().find(|i| i.title == "late").expect("late 键在结果中");
        let loc = match &item.target {
            openidea_plugin::search::SearchTarget::Location(l) => l,
            _ => panic!("锚点条目 target 必须是 Location"),
        };
        assert!(
            loc.path.ends_with("/app/module.yaml"),
            "靠后键必须拿到真实引用锚点，不得落 line-0 回退：{loc:?}"
        );
        assert_eq!(loc.range.start.line, 9, "锚点行号 = 引用真实行：{loc:?}");
    }

    #[test]
    fn execution_configurations_matches_native_and_ipc_roots() {
        // Task 15：宿主传 workspace_root.to_string_lossy()（Windows 原生反斜杠），
        // SDK Project::root() 返回 IPC 形式（wit_host.rs:1141 注释：paths reach
        // plugins in IPC form `/` on Windows）→ 必须归一化后比较。
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("C:/proj"));
        mock_project(&mock, "C:/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        // IPC 正斜杠形式。
        assert!(!m.execution_configurations("C:/proj").is_empty());
        // 原生反斜杠形式（修复前静默空返回）。
        assert!(!m.execution_configurations("C:\\proj").is_empty());
        // 带尾部斜杠也归一化命中。
        assert!(!m.execution_configurations("C:/proj/").is_empty());
        // 其他项目根仍为空（不得回落到别的项目的文件）。
        assert!(m.execution_configurations("C:/other").is_empty());
        assert!(m.execution_configurations("C:\\proj\\sub").is_empty());
    }

    #[test]
    fn test_kotlin_on_app_module_starts_test_config() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/proj/app/src/Main.kt"]);
        let mut m = Main::default();
        let out = m.run_command("test-kotlin", &mock.invocation(), None).unwrap();
        assert_eq!(out.as_deref(), Some("started kt.app.test (mock-run-0)"));
        let runs = mock.configuration_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1, "kt.app.test");
        assert!(!runs[0].3, "must not be a debug launch");
    }

    #[test]
    fn run_kotlin_on_app_module_starts_run_config() {
        let mock = mock_toolchain_project();
        // 无选中路径：退化为当前编辑器文件。
        mock.open_editor("/proj/app/src/Main.kt", "kotlin", "fun main() {}\n", &[]);
        let mut m = Main::default();
        let out = m.run_command("run-kotlin", &mock.invocation(), None).unwrap();
        assert_eq!(out.as_deref(), Some("started kt.app.run (mock-run-0)"));
        assert_eq!(mock.configuration_runs()[0].1, "kt.app.run");
    }

    #[test]
    fn run_kotlin_on_lib_module_notifies_no_run_config() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/proj/lib/src/L.kt"]);
        let mut m = Main::default();
        let out = m.run_command("run-kotlin", &mock.invocation(), None).unwrap();
        assert!(out.is_none());
        assert!(
            mock.notifications().iter().any(|n| n.body.contains("没有可用的 run 配置")),
            "{:?}",
            mock.notifications()
        );
    }

    #[test]
    fn run_kotlin_outside_any_module_notifies() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/proj/README.md"]);
        let mut m = Main::default();
        let out = m.run_command("run-kotlin", &mock.invocation(), None).unwrap();
        assert!(out.is_none());
        assert!(
            mock.notifications().iter().any(|n| n.body.contains("未找到 Kotlin Toolchain 模块")),
            "{:?}",
            mock.notifications()
        );
        assert!(mock.configuration_runs().is_empty());
    }

    #[test]
    fn test_kotlin_outside_project_notifies() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/elsewhere/src/Main.kt"]);
        let mut m = Main::default();
        let out = m.run_command("test-kotlin", &mock.invocation(), None).unwrap();
        assert!(out.is_none());
        assert!(mock.notifications().iter().any(|n| n.body.contains("未找到 Kotlin Toolchain 模块")));
        assert!(mock.configuration_runs().is_empty());
    }

    // ---- 计划二 Task 3（P2②）：show 家族视图 wiring ----

    /// plugin.toml ↔ lib.rs 一一对应：三个 kt-show-* 命令已声明、
    /// kotlin-show 视图已声明、run_command 认得每一个声明的命令 id。
    #[test]
    fn plugin_toml_and_run_command_agree_on_show_commands() {
        let manifest = std::fs::read_to_string("plugin.toml").expect("plugin.toml");
        for id in ["kt-show-modules", "kt-show-tasks", "kt-show-deps"] {
            assert!(manifest.contains(&format!("id = \"{id}\"")), "{id} not declared");
            let host = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
            let mut m = Main::default();
            // 未知命令才报错：已声明且已接线（分发臂存在）即可通过。
            let result = m.run_command(id, &host.invocation(), None);
            let err = match result {
                Err(e) => e.to_string(),
                Ok(_) => continue,
            };
            assert_ne!(err, format!("unknown command {id}"), "{id} missing dispatch arm");
        }
        assert!(manifest.contains("id = \"kotlin-show\""), "kotlin-show view not declared");
        assert!(manifest.contains("[[contributes.views]]"));
    }

    #[test]
    fn show_commands_reveal_and_refresh_the_view() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-show-modules", &mock.invocation(), None).unwrap().expect("reveals");
        assert_eq!(mock.revealed_views(), [showcmd::SHOW_VIEW_ID.to_string()]);
        m.run_command("kt-show-deps", &mock.invocation(), None).unwrap().unwrap();
        m.run_command("kt-show-tasks", &mock.invocation(), None).unwrap().unwrap();
        assert_eq!(mock.revealed_views().len(), 3);
    }

    #[test]
    fn show_view_renders_cli_tree_via_mock_process() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |args, _stdin| {
            assert_eq!(args, ["show", "modules"]);
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "╭──────┬─────────╮\n│ Name │ Type    │\n├──────┼─────────┤\n│ app  │ jvm/app │\n╰──────┴─────────╯\n".into(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        m.run_command("kt-show-modules", &mock.invocation(), None).unwrap();
        let view = m.render(showcmd::SHOW_VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            openidea_plugin::views::Body::Tree(items) => {
                assert_eq!(items[0].label, "app");
            }
            other => panic!("expected tree, got {other:?}"),
        }
        assert_eq!(view.toolbar.len(), 1, "refresh button present");
        assert_eq!(view.toolbar[0].id, showcmd::REFRESH_BUTTON);
    }

    #[test]
    fn show_view_error_node_when_cli_fails() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: "ERROR: No Kotlin project found.".into(),
            })
        });
        let mut m = Main::default();
        m.run_command("kt-show-deps", &mock.invocation(), None).unwrap();
        let view = m.render(showcmd::SHOW_VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            openidea_plugin::views::Body::Tree(items) => {
                assert_eq!(items.len(), 1);
                assert!(items[0].label.contains("失败"), "{}", items[0].label);
            }
            other => panic!("expected tree, got {other:?}"),
        }
    }

    // ---- 计划二 Task 4：LSP-first 语义（definition/hover provider 走新包装） ----

    const KT_LSP_SAMPLE: &str = "class Greeter {\n    fun greet() {\n        println(greet)\n    }\n}\nfun main() {\n    val g = Greeter()\n    g.greet()\n}\n";

    fn kt_lsp_doc(path: &str) -> Document {
        Document { path: path.into(), language: "kotlin".into(), version: 1, text: KT_LSP_SAMPLE.into() }
    }

    #[test]
    fn kotlin_definition_provider_prefers_lsp() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock.set_project_root(Some("/ktc-lsp2"));
        let path = "/ktc-lsp2/src/Main.kt";
        let at = Position::new(6, 13);
        mock.set_lsp_definition(
            "/ktc-lsp2",
            path,
            at,
            vec![Location {
                path: "/ktc-lsp2/lib/Greeter.kt".into(),
                range: Range::new(Position::new(3, 6), Position::new(3, 13)),
            }],
        );
        let mut m = Main::default();
        let locs = m.definition(&kt_lsp_doc(path), at);
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].path, "/ktc-lsp2/lib/Greeter.kt");
    }

    #[test]
    fn kotlin_definition_provider_falls_back_without_semantics_grant() {
        // 无 code.semantics：LSP 不可用 → 落自研正则路线（本文件命中）。
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-fb2"));
        let path = "/ktc-fb2/src/Main.kt";
        let mut m = Main::default();
        let locs = m.definition(&kt_lsp_doc(path), Position::new(6, 13));
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].path, path);
        assert_eq!(locs[0].range.start, Position::new(0, 6));
    }

    #[test]
    fn kotlin_hover_provider_uses_lsp_markdown() {
        use openidea_plugin::hover::HoverProvider as _;
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock.set_project_root(Some("/ktc-hv"));
        let path = "/ktc-hv/src/Main.kt";
        let at = Position::new(6, 13);
        mock.set_lsp_hover("/ktc-hv", path, at, "**fun** greet(): Unit");
        let mut m = Main::default();
        let h = m.hover(&kt_lsp_doc(path), at).expect("lsp hover");
        assert_eq!(h.markdown, "**fun** greet(): Unit");
        // 无 LSP 结果的位置 → None。
        assert!(m.hover(&kt_lsp_doc(path), Position::new(0, 0)).is_none());
    }

    #[test]
    fn yaml_definition_path_untouched_by_lsp_first() {
        // yaml 的 $catalog definition 不走 LSP 包装（授权存在也不改变行为）。
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock.set_project_root(Some("/ktc-yaml"));
        mock.add_file("/ktc-yaml/catalog.yaml", "catalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n");
        let text = "dependencies:\n  - $catalog.ktor\n";
        mock.add_file("/ktc-yaml/module.yaml", text);
        let doc = Document {
            path: "/ktc-yaml/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        let locs = m.definition(&doc, Position::new(1, 14));
        assert_eq!(locs.len(), 1);
        assert!(locs[0].path.replace('\\', "/").ends_with("/catalog.yaml"));
    }

    // ---- 计划二 Task 7：rename / search / inlay-hints 真源接线 ----

    /// rename 接线钉测试：CatalogRefsSource 消费 catalogrefs 的
    /// `$` 起点 Location，key 段起点列必须加 "$catalog.".len()（= 9；
    /// T5 Important-1 公式）。索引引用落在另一文件行 3 列 4
    /// （`  - $catalog.ktor` 的 `$`）；产出的跨文件编辑必须把 key 段
    /// （列 13..17）替换为新名。
    #[test]
    fn rename_provider_wires_catalogrefs_with_key_column_offset() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-rn"));
        let text = "dependencies:\n  - $catalog.ktor\n";
        mock.add_file("/ktc-rn/module.yaml", text);
        mock.on_search(|q, _limit| {
            assert_eq!(q.pattern, "$catalog.ktor", "query built from catalogrefs");
            Ok(openidea_plugin::TextSearch {
                matches: vec![openidea_plugin::TextMatch {
                    location: Location {
                        path: "/ktc-rn/lib/module.yaml".into(),
                        range: Range::new(Position::new(3, 4), Position::new(3, 17)),
                    },
                    line: "  - $catalog.ktor".into(),
                }],
                limit_hit: false,
            })
        });
        let doc = Document {
            path: "/ktc-rn/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::RenameProvider as _;
        // 光标落在 key 段内（`$` 在列 4，前缀 "$catalog." 长 9，key 段 13..17，
        // 取列 15）。
        let files = m.rename(&doc, Position::new(1, 15), "ktor2").expect("rename ok");
        let lib = files.iter().find(|(p, _)| p == "/ktc-rn/lib/module.yaml").expect("索引引用入编辑");
        assert_eq!(lib.1.len(), 1);
        // 接线钉：起点列 = `$` 列 4 + "$catalog.".len() = 13；若误用 `$` 起点列
        // 本身（4），此断言必炸。
        assert_eq!(lib.1[0].range, Range::new(Position::new(3, 13), Position::new(3, 17)));
        assert_eq!(lib.1[0].text, "ktor2");
    }

    /// search 接线：三类真源（模块 / catalog 键 / yaml 键）经 mock 工程
    /// 汇出；类目一致 `kotlin-toolchain`。
    #[test]
    fn search_provider_wires_three_real_sources() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-se"));
        mock_project(&mock, "/ktc-se", &[("app", APP_MODULE_YAML)]);
        mock.add_file("/ktc-se/catalog.yaml", "catalog:\n  ktor: io.ktor:ktor:1\n");
        mock.on_search(|_q, _limit| Ok(openidea_plugin::TextSearch::default()));
        let mut m = Main::default();
        use openidea_plugin::search::SearchProvider as _;
        let page = m.search("kotlin-toolchain", "", 100, &mock.invocation()).expect("search ok");
        let titles: Vec<&str> = page.items.iter().map(|i| i.title.as_str()).collect();
        assert!(titles.contains(&"app"), "模块名真源：{titles:?}");
        assert!(titles.contains(&"ktor"), "catalog 键真源：{titles:?}");
        assert!(titles.contains(&"product"), "yaml 键真源：{titles:?}");
        assert!(m.search("other-category", "", 10, &mock.invocation()).is_err());
    }

    /// inlay-hints 接线：is_toolchain_yaml 门 + GAV / product 平台提示。
    #[test]
    fn inlay_hints_wires_gav_and_product_hints_on_yaml_docs() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-ih"));
        mock.add_file("/ktc-ih/catalog.yaml", "catalog:\n  ktor: io.ktor:ktor-core:1.0\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n";
        mock.add_file("/ktc-ih/module.yaml", text);
        let doc = Document {
            path: "/ktc-ih/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::inlay_hints::InlayHints as _;
        let hints = m.inlay_hints(&doc, Range::new(Position::new(0, 0), Position::new(3, 0)));
        assert!(hints.iter().any(|h| h.label == "io.ktor:ktor-core:1.0"), "GAV hint：{hints:?}");
        assert!(hints.iter().any(|h| h.label == "platforms: jvm"), "product hint：{hints:?}");
        // 非 toolchain yaml：零 hint。
        let other = Document {
            path: "/ktc-ih/other.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/app\n".into(),
        };
        assert!(m.inlay_hints(&other, Range::new(Position::new(0, 0), Position::new(1, 0))).is_empty());
    }
}
