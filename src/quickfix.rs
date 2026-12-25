//! quick-fix provider（Task 7）：官方 ANALYSIS.md C 节裁定的最小可行子集。
//!
//! SDK trait 签名核实（providers.rs，openidea-plugin rev 07f28f1）：
//! ```text
//! fn code_actions(&mut self, _doc: &Document, _selection: Range) -> Vec<CodeAction>
//! ```
//! `CodeAction { title, kind: Option<String>, preferred: bool,
//! edits: Vec<(String /*absolute path*/, Vec<TextEdit>)>, data: Option<String> }`，
//! `TextEdit { range: Range, text: String }`（UTF-16 列）。编辑随动作直接给出，
//! 无需 `data`/resolve_code_action 延迟解析。
//!
//! quick-fix 集（P10-W2D 起 5 项，全部与既有诊断码配对）：
//! ① unknown-key → 编辑距离 ≤2 的最近 schema 键 rename（>2 不猜，不给动作）；
//! ② module.yaml 缺 product（诊断码 missing-product）→ 第 0 行前插入
//!    `product: jvm/lib`；
//! ③ 依赖列表里的原始 Maven 坐标反查 catalog 词表 → $catalog.<key> 替换
//!    （沿用既有 GAV→catalog 机制）；
//! ④ invalid-product-type（D6-1）→ 每个 schema 合法 product.type 一个
//!    "Change product type to '<v>'" 改写动作（枚举取自 schema_keys::
//!    product_types，派生自 schema_data 事实源）；
//! ⑤ bad-dependency（D6-1）→ 非法列表项与 catalog 词表键归一化全等时
//!    建议替换为 $catalog.<key>（只用全等命中，不做前缀猜测）。
//!
//! P10-W4I：官方 intentionAction（ground-truth-editor.md §1.4）文本变换子集：
//! ⑥ AmperExpandShorthandPropertyIntention → `product: <v>` 展开为
//!    `product:\n  type: <v>`；
//! ⑦ AmperCollapseToShorthandPropertyIntention → 单键 `product: {type}`
//!    块收缩为 `product: <v>`；
//! ⑧ AmperConvertCatalogDependencyIntention 反向 → `$catalog.<k>` /
//!    `$libs.<k>` 解析回 Maven 坐标（仅目录声明值可完整解析时）；
//! ⑨ AmperCreateCatalogIntention → GAV 无既有目录命中且工程已用版本目录
//!    时，建议新建条目并改用引用（libs.versions.toml → `$libs.` + artifact 别名，
//!    官方 after 基准；catalog.yaml → `$catalog.` + group.artifact 既有形态；
//!    两者皆无 → 无动作，SDK 无文件创建通道）；
//! ⑩ AmperInlineTemplateIntention → apply 列表项上模板可读且顶层键无冲突
//!    时，删项并整文内联。
//!
//! 批次2（2026-12-17 官方 intentionDescriptions/inspectionDescriptions
//! before/after 原文提取后补齐）：
//! ⑫ AmperMoveToTemplateIntention → 光标顶层段（非 product/apply）移入
//!    已 apply 的模板文件（模板已有同键 → 该模板不给动作）；
//! ⑬ AmperInlineTemplateIntention（模板文件形态）/AmperInlineTemplateElement
//!    Intention → 光标在模板文件段头/元素上：段/元素合并进**全部**引用模块
//!    （无键 → EOF 追加段；同键列表 → 段尾元素级追加；同键非列表 → 该模块
//!    不可合并，任一不可合并整体放弃），模板中删除该段/元素；
//! ⑭ Fix/RemoveTemplateReferenceFix（intention 形态，无诊断码配对）→
//!    dangling apply 引用：Remove 总是给；Fix 只给文件名编辑距离 ≤2 的
//!    最近似存在模板（>2 不猜）。
//! 模板文件（`*.module-template.yaml`）现共享 module.yaml 的服务面
//! （file_kind 放行），但 missing-product 修复仅限真 module.yaml。
//! 未实现（协议/语义限制，详见 report-w4i.md）：AmperCreateSourceFolder
//! （磁盘目录操作）、AmperSetMainMethodAsEntrypoint /
//! AmperSetConfigurableClassAsSettings（触发上下文在非 YAML 文件）、
//! RenameTemplateFileFix（SDK 无 rename 事件通道，引用侧 Fix 已覆盖改
//! 路径语义）、新建模板/目录文件（SDK 07f28f1 CodeAction 无文件创建
//! 通道，edits 只能指向已存在文件）。

//! P2 sweep (2026-12-20, official sources byte-verified, see family notes):
//! ExtractToNewTemplateAction (file-actions creates the root template +
//! relative apply ref; the existing-template branch is covered by ⑫),
//! AddComposeDependenciesFix (appends missing $compose.* entries, cursor-
//! triggered intention form), FixMainClassName (nearest-candidate rewrite
//! for settings.jvm.mainClass), GenerateKeystorePropertiesFileFixModCommand
//! feasible slice (official four-key scaffold), and the mainclass.rs Java
//! `public static void main` scan merged into main-class completion.
//!
/// Catalog file names (real bytes, single source of truth; keep literals here only).
pub(crate) const CATALOG_TOML_NAME: &str = "libs.versions.toml";
pub(crate) const CATALOG_YAML_NAME: &str = "catalog.yaml";

use crate::completion::{DEP_LIST_KEYS, declared_catalog_keys, declared_toml_library_keys};
use crate::model;
use crate::schema_data::{self, SchemaFile};
use crate::schema_keys::product_types;
use openidea_plugin::providers::CodeAction;
use openidea_plugin::{Position, Range, TextEdit};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// 官方 AddComposeDependenciesFix 依赖清单（类常量池字节级核实，见族注）：
/// common 两条、desktop（`@jvm`）一条。
const COMPOSE_COMMON_DEPS: [&str; 2] = ["$compose.foundation", "$compose.material3"];
const COMPOSE_DESKTOP_DEPS: [&str; 1] = ["$compose.desktop.currentOs"];

/// 编辑距离阈值：>2 的拼写差异不猜。
const MAX_EDIT_DISTANCE: usize = 2;

fn file_kind(path: &str) -> Option<SchemaFile> {
    // Official FileUtilsKt.isAmperFile matches file names case-insensitively.
    let file = path.rsplit(['/', '\\']).next().unwrap_or("");
    let file = file.to_ascii_lowercase();
    if file == "module.yaml" || file.ends_with(".module-template.yaml") {
        // `*.module-template.yaml` shares the module.yaml schema (P0 放行先例)，
        // so rename fixes etc. serve template files too.
        return Some(SchemaFile::Module);
    }
    if file == "project.yaml" {
        return Some(SchemaFile::Project);
    }
    None
}

/// `*.module-template.yaml`：模板文件（内容 schema 与 module.yaml 同构，
/// 但不强制 product/apply 全量结构）。
fn is_template_path(path: &str) -> bool {
    path.rsplit(['/', '\\'])
        .next()
        .is_some_and(|f| f.to_ascii_lowercase().ends_with(".module-template.yaml"))
}

/// Levenshtein 编辑距离（小键表、短键名，O(mn) 足够）。
pub(crate) fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 与 diagnostics_check::top_key 同语义：一个顶层 `key:` 行的键。
fn top_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    if line.starts_with(' ') || line.starts_with('\t') {
        return None; // indented: not top-level
    }
    let end = trimmed.find(':')?;
    let key = trimmed[..end].trim_end();
    if key.is_empty() { None } else { Some(key) }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

// ---- Task 8 ③：原始 Maven 坐标 → catalog key 替换 ----

/// A legal Maven coordinate (`group:artifact[:…]`), same shape as
/// `diagnostics_check::is_legal_coordinate`.
fn is_maven_coordinate(item: &str) -> bool {
    let segments: Vec<&str> = item.split(':').collect();
    segments.len() >= 3
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        })
}

/// Candidate catalog keys reverse-looked-up from a GAV: the full
/// `group.artifact` form (separators mapped to `.`) and the bare artifact.
fn gav_catalog_candidates(gav: &str) -> Vec<String> {
    let segments: Vec<&str> = gav.split(':').collect();
    if segments.len() < 2 {
        return Vec::new();
    }
    let (group, artifact) = (segments[0], segments[1]);
    let mut out = Vec::new();
    let full = format!("{group}.{artifact}");
    if !out.contains(&full) {
        out.push(full);
    }
    if !out.iter().any(|k| k == artifact) {
        out.push(artifact.to_string());
    }
    out
}

/// Catalog-key comparison normalizes the segment separators (`-` `_` `.` →
/// `/`) and is case-insensitive: `ktor.client`, `ktor-client-core` and
/// `Ktor_Client` all denote the same key shape.
fn norm_catalog_key(key: &str) -> String {
    key.chars()
        .map(|c| match c {
            '-' | '_' | '.' => '/',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Reverse lookup of one GAV against the catalog vocabulary. Exact
/// normalized equality wins; otherwise a key that is a prefix of the
/// candidate **at a segment boundary** matches — the convention by which
/// `ktor.client` (or `ktor.client.auth`) names `io.ktor:ktor-client-core`
/// / `io.ktor:ktor-client-auth`. No hit → `None`, never a guess.
fn best_catalog_hit(gav: &str, vocabulary: &[String]) -> Option<String> {
    let mut prefix_hit: Option<&String> = None;
    for cand in gav_catalog_candidates(gav) {
        let cn = norm_catalog_key(&cand);
        for key in vocabulary {
            let kn = norm_catalog_key(key);
            if kn == cn {
                return Some(key.clone());
            }
            if prefix_hit.is_none()
                && cn.starts_with(&kn)
                && cn.as_bytes().get(kn.len()) == Some(&b'/')
            {
                prefix_hit = Some(key);
            }
        }
    }
    prefix_hit.cloned()
}

/// Per-call memo for host project reads. The host runs plugin code actions
/// under a 50 ms soft budget and silently drops late answers (see
/// `ide_plugin::Limits::edit_soft`), while a single `code_actions` call walks
/// project templates/catalog/project files many times; without memoization
/// the same files are read dozens of times per call.
#[derive(Default)]
struct CallReadCache {
    /// Nesting depth; 0 = no active call scope (direct host reads).
    depth: usize,
    /// `path -> read_doc_text(path)`.
    files: BTreeMap<String, Option<String>>,
    /// `doc_path -> project_yaml_doc(doc_path)`.
    project_docs: BTreeMap<String, Option<(String, String, String)>>,
    /// `doc_path -> find_project_root(doc_path)`.
    roots: BTreeMap<String, String>,
    /// `path -> host_project_root(path)`.
    host_roots: BTreeMap<String, Option<String>>,
}

thread_local! {
    static CALL_READ_CACHE: RefCell<CallReadCache> = RefCell::new(CallReadCache::default());
}

/// Runs `f` under a per-call host read memo. Nested scopes share the outer
/// memo; the memo is dropped when the outermost scope exits, so it never
/// serves stale files across calls.
pub(crate) fn with_read_cache<T>(f: impl FnOnce() -> T) -> T {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            CALL_READ_CACHE.with(|c| {
                let mut c = c.borrow_mut();
                c.depth = c.depth.saturating_sub(1);
                if c.depth == 0 {
                    *c = CallReadCache::default();
                }
            });
        }
    }
    CALL_READ_CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.depth == 0 {
            *c = CallReadCache {
                depth: 1,
                ..Default::default()
            };
        } else {
            c.depth += 1;
        }
    });
    let guard = Guard;
    let out = f();
    drop(guard);
    out
}

#[cfg(test)]
thread_local! {
    static READ_DOC_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_read_doc_calls() -> usize {
    READ_DOC_CALLS.with(|c| c.replace(0))
}

fn direct_read_doc(path: &str) -> Option<String> {
    #[cfg(test)]
    READ_DOC_CALLS.with(|c| c.set(c.get() + 1));
    let project = openidea_plugin::host::project_of(path)?;
    project.read_file(path).ok().filter(|t| !t.is_empty())
}

/// Memoized form of the project read, for callers that hold the active
/// [`with_read_cache`] scope (code actions / file actions).
pub(crate) fn cached_host_read(path: &str) -> Option<String> {
    read_doc_text(path)
}

/// Read a document through the host only: `host::project_of` + `Project::read_file`.
/// Paths outside an open project yield `None` — quick-fix serves in-project
/// yaml only, so there is deliberately no `std::fs` fallback (outside the
/// project the SDK read silently fails and must not be papered over).
fn read_doc_text(path: &str) -> Option<String> {
    let active = CALL_READ_CACHE.with(|c| c.borrow().depth > 0);
    if !active {
        return direct_read_doc(path);
    }
    if let Some(hit) = CALL_READ_CACHE.with(|c| c.borrow().files.get(path).cloned()) {
        return hit;
    }
    let value = direct_read_doc(path);
    CALL_READ_CACHE.with(|c| c.borrow_mut().files.insert(path.to_string(), value.clone()));
    value
}

fn in_dep_list(current_top: Option<&str>) -> bool {
    current_top.is_some_and(|k| {
        DEP_LIST_KEYS.contains(&k)
            || k.starts_with("dependencies@")
            || k.starts_with("test-dependencies@")
    })
}

/// True when a dependency-list item (`- <item>`) inside `selection` passes
/// `pred`. Used to skip host walks when the cursor line has no relevant item.
fn selection_has_dep_item(
    text: &str,
    selection: Range,
    mut pred: impl FnMut(&str) -> bool,
) -> bool {
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !in_dep_list(current_top) {
            continue;
        }
        let Some(item) = line.trim_start().strip_prefix("- ").map(str::trim) else {
            continue;
        };
        if pred(item) {
            return true;
        }
    }
    false
}

/// Trim a slash-form absolute path (no trailing separator).
fn normalize_root_path(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// The host project root for `path` via `host::project_of` + `Project::root()`:
/// a registry lookup that costs zero file reads. Normalized to `/` form with
/// no trailing slash; cached per code-action call.
fn host_project_root(path: &str) -> Option<String> {
    let active = CALL_READ_CACHE.with(|c| c.borrow().depth > 0);
    if active && let Some(hit) = CALL_READ_CACHE.with(|c| c.borrow().host_roots.get(path).cloned())
    {
        return hit;
    }
    let root = openidea_plugin::host::project_of(path)
        .and_then(|pj| pj.root().ok())
        .map(|r| normalize_root_path(&r))
        .filter(|r| !r.is_empty());
    if active {
        CALL_READ_CACHE.with(|c| {
            c.borrow_mut()
                .host_roots
                .insert(path.to_string(), root.clone());
        });
    }
    root
}

/// True once `d` (normalized) is at or above the host project root, so the
/// upward walks never probe the filesystem above the open project.
fn reached_host_root(d: &str, host_root: &Option<String>) -> bool {
    let Some(root) = host_root else { return false };
    d == root || !d.starts_with(&format!("{root}/"))
}

/// Catalog vocabulary for the document at `doc_path`: the `$catalog.` /
/// `$libs.` keys referenced in the document itself plus the keys declared in
/// the project root's `catalog.yaml` / `libs.versions.toml` catalog files
/// (same aggregation the completion cache uses; here recomputed per call —
/// code actions are rare).
fn catalog_vocabulary(doc_path: &str, doc_text: &str) -> Vec<String> {
    let mut keys: Vec<String> = model::parse_catalog_keys(doc_text)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let root = normalize_root_path(&find_project_root(doc_path));
    for (name, extract) in [
        (
            "catalog.yaml",
            &declared_catalog_keys as &dyn Fn(&str) -> Vec<String>,
        ),
        ("libs.versions.toml", &declared_toml_library_keys),
    ] {
        let path = format!("{root}/{name}");
        if let Some(text) = read_doc_text(&path) {
            for k in extract(&text) {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
        }
    }
    keys
}

/// The `catalog replace` code action for dependency list items: a raw Maven
/// coordinate whose GAV reverse-resolves to a catalog key becomes
/// `Use catalog key '$catalog.<key>'` (whole item replaced). Unknown keys are
/// never guessed.
fn catalog_replace_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    if !selection_has_dep_item(doc_text, selection, |item| {
        !item.starts_with("$catalog.")
            && !item.starts_with("$libs.")
            && !item.starts_with("module:")
            && is_maven_coordinate(item)
    }) {
        return Vec::new();
    }
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    if vocabulary.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = item.trim();
        if item.starts_with("$catalog.")
            || item.starts_with("$libs.")
            || item.starts_with("module:")
        {
            continue;
        }
        if !is_maven_coordinate(item) {
            continue;
        }
        let Some(hit) = best_catalog_hit(item, &vocabulary) else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Use catalog key '$catalog.{hit}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: format!("$catalog.{hit}"),
                }],
            )],
            data: None,
        });
    }
    out
}

/// quick-fix 主入口（与 `Providers::code_actions` 一一对应）。
// ---- Official IgnoreAllModulesInFix (AmperModuleNotInProject) ----
//
// Official evidence (decompiled IgnoreAllModulesInFix / AmperCodeInsightSettings):
// the "module not in project" warning carries "Don't suggest adding modules
// in..." whose chooser lists every ancestor directory between the module dir
// and the project root ("Ignore modules in {path}"); picking one appends the
// relative path to AmperCodeInsightSettings.ignoredModules (sorted), and
// isPathIgnored suppresses the warning by plain prefix match.
// Deviation (documented): the official list lives in the IDE's project-level
// amper-codeinsight.xml; this plugin persists it in host storage keyed by the
// project root instead (`ignore-module:<rel>` data actions resolved in
// lib.rs — the SDK has no UI chooser, so each ancestor becomes one action).
/// Quick-fix actions offering to ignore the module's ancestor directories.
/// `ignored` is the current ignore list (already-covered prefixes are
/// skipped, mirroring official isPathIgnored prefix semantics).
pub fn ignore_module_actions(path: &str, ignored: &[String]) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let Some((root, _, _py_text)) = project_yaml_doc(path) else {
        return Vec::new();
    };
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| normalize_rel(&p.to_string_lossy().replace('\\', "/")))
        .unwrap_or_default();
    let root_n = normalize_rel(&root);
    let Some(rel) = dir
        .strip_prefix(&root_n)
        .map(|r| r.trim_matches('/').to_string())
    else {
        return Vec::new();
    };
    if rel.is_empty() {
        return Vec::new(); // root module: official skips the project root itself
    }
    // Every ancestor between the module dir and the root, deepest first.
    let mut ancestors: Vec<String> = Vec::new();
    let mut cur = rel.as_str();
    while !cur.is_empty() {
        ancestors.push(cur.to_string());
        cur = match cur.rsplit_once('/') {
            Some((parent, _)) => parent,
            None => "",
        };
    }
    let mut out = Vec::new();
    for a in ancestors {
        if ignored.iter().any(|p| a.starts_with(p.as_str())) {
            continue; // already covered by an ignored prefix
        }
        out.push(CodeAction {
            title: format!("Ignore modules in {a}"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![],
            data: Some(format!("ignore-module:{a}")),
        });
    }
    out
}

/// Official isPathIgnored semantics: a plain `relativePath.startsWith(prefix)`
/// over the ignore list (decompiled AmperCodeInsightSettings).
pub fn is_path_ignored(relative_path: &str, ignored: &[String]) -> bool {
    ignored
        .iter()
        .any(|p| relative_path.starts_with(p.as_str()))
}

/// Parse the persisted ignore list (JSON array); tolerant of drift.
pub fn parse_ignored_modules(raw: Option<&str>) -> Vec<String> {
    raw.and_then(|t| serde_json::from_str::<Vec<String>>(t).ok())
        .unwrap_or_default()
}

/// Official perform step: append one path and sort (ModCommand.updateOption
/// stores the sorted list). Pure helper over the current list.
pub fn with_ignored_module(mut list: Vec<String>, rel: &str) -> Vec<String> {
    if !list.iter().any(|p| p == rel) {
        list.push(rel.to_string());
        list.sort();
    }
    list
}

pub fn code_actions_for(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    with_read_cache(|| code_actions_for_inner(path, text, selection))
}

fn code_actions_for_inner(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let Some(file) = file_kind(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();

    // ① unknown-key → 最近 schema 键 rename（仅当选区覆盖该行）。
    let known: Vec<String> = schema_data::top_keys(file)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        let Some(key) = top_key(line) else { continue };
        if known.iter().any(|k| k == key) {
            continue;
        }
        let best = known
            .iter()
            .filter_map(|k| {
                let d = edit_distance(key, k);
                (d <= MAX_EDIT_DISTANCE).then_some((d, k))
            })
            .min_by_key(|(d, _)| *d);
        if let Some((_, target)) = best {
            out.push(CodeAction {
                title: format!("Rename to '{target}'"),
                kind: Some("quickfix".into()),
                preferred: true,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, 0),
                            end: Position::new(idx, utf16_len(key)),
                        },
                        text: target.clone(),
                    }],
                )],
                data: None,
            });
        }
    }

    // ② module.yaml 缺 product → 第 0 行前插入（missing-product 诊断的修复）。
    // 模板文件不强制 product（模板常是部分内容），不给该修复。
    if matches!(file, SchemaFile::Module)
        && !is_template_path(path)
        && !text.lines().any(|l| top_key(l) == Some("product"))
    {
        out.push(CodeAction {
            title: "Insert 'product: jvm/lib'".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(0, 0),
                        end: Position::new(0, 0),
                    },
                    text: "product: jvm/lib\n".into(),
                }],
            )],
            data: None,
        });
    }

    // ③ 依赖列表里的原始 Maven 坐标反查 catalog 词表 → $catalog.<key> 替换。
    out.extend(catalog_replace_actions(path, text, selection));
    // ④ invalid-product-type → 合法 product.type 改写（每个枚举值一个动作）。
    out.extend(product_type_actions(path, text, selection));
    // ⑤ bad-dependency → 非法依赖项的 catalog 全等替换建议。
    out.extend(bad_dependency_catalog_actions(path, text, selection));
    // ⑥⑦ 官方 Expand/Collapse shorthand intentions（product 标量 ↔ 块）。
    out.extend(expand_product_actions(path, text, selection));
    out.extend(collapse_product_actions(text, selection, |e| {
        vec![(path.to_string(), vec![e])]
    }));
    // ⑧ 官方 ConvertCatalogDependency 反向：$catalog/$libs → Maven 坐标。
    out.extend(catalog_to_gav_actions(path, text, selection));
    // ⑨ 官方 CreateCatalog：GAV → 新建目录条目并引用。
    out.extend(create_catalog_actions(path, text, selection));
    // 官方 ExtractToOtherVersionDependencyQuickFix：同 group:artifact 版本
    // 冲突时「Create new catalog entry with different version」。
    out.extend(extract_other_version_actions(path, text, selection));
    // ⑩ 官方 InlineTemplate：apply 项 → 模板全文内联。
    out.extend(inline_template_actions(path, text, selection));
    // ⑪ 官方 MavenCoordinatesRemove* 清理系列（Remove space/slash/trailing dots）。
    out.extend(maven_coordinate_cleanup_actions(path, text, selection));
    // ⑫ 官方 AmperMoveToTemplateIntention：光标段 → 已引用模板文件。
    out.extend(move_to_template_actions(path, text, selection));
    // ⑬ 官方 AmperInlineTemplateIntention（模板文件形态）/
    //    AmperInlineTemplateElementIntention：模板段/元素 → 全部引用模块。
    out.extend(inline_from_template_actions(path, text, selection));
    // ⑭ 官方 Fix/RemoveTemplateReferenceFix（dangling apply 引用的
    //    intention 形态；无对应诊断码，光标触发）。
    out.extend(template_reference_actions(path, text, selection));
    // ⑮ 官方 Compose 启用族：EnableComposeFix（intention）与
    //    AmperEnableComposeInModuleQuickFix（module-level quickfix）。
    out.extend(enable_compose_actions(path, text, selection));
    // ⑯ 官方平台补齐族：AddPlatformsToLibQuickFix（kmp/lib 缺 platforms）
    //    与 AddPlatformsToModuleFix（本地模块依赖缺平台）。
    out.extend(add_platforms_to_lib_actions(path, text, selection));
    out.extend(add_platforms_to_module_actions(path, text, selection));
    // ⑰ 官方 MissingValueQuickFixFactory.SetEmptyObjectFix（空值 → `{ }`）。
    out.extend(set_empty_object_actions(path, text, selection));
    // ②③④⑤⑥⑦⑧⑨⑩ Batch E: project.yaml list removal/sort, redundant
    //    setting removal, module path fix, dependency move, plugin enable,
    //    publishing dual fixes, module registration, inline-all-usages.
    out.extend(module_list_removal_actions(path, text, selection));
    out.extend(sort_project_modules_actions(path, text, selection));
    out.extend(fix_module_path_actions(path, text, selection));
    out.extend(move_dependency_actions(path, text, selection));
    out.extend(enable_plugin_actions(path, text, selection));
    out.extend(publishing_actions(path, text, selection));
    out.extend(register_module_actions(path, text));
    out.extend(inline_all_usages_actions(path, text));
    // P2 sweep: AddComposeDependenciesFix（$compose.* 缺失项补齐）与
    // FixMainClassName（mainClass 最近候选改写）。
    out.extend(add_compose_dependencies_actions(path, text, selection));
    out.extend(fix_main_class_actions(path, text, selection));
    // P3: UpdateVersionToMatchResolvedLocally(+InCatalog) 与
    // SetJvmRelease/SetJdkVersion（官方 JVM release 双向修复）。
    out.extend(update_resolved_version_actions(path, text, selection));
    out.extend(jvm_release_fix_actions(path, text, selection));

    out
}

// ---- ⑪ 官方 MavenCoordinatesRemove* 清理系列 ----
//
// 官方证据（字节常量级核实）：
// - 判定语义：_ref_kotlin_toolchain sources/frontend/schema/.../maven/
//   validateMavenCoordinates.kt——Space → LineBreak → Slash（`/` 或 `\`）→
//   TooFew/TooManyParts → ValidPath → PartEndingWithDot（逐条 return，
//   一次只报一个 problem）；
// - 类名与 bundle 标题（AmperBundle.properties 原文）：RemoveSpace=
//   "Remove spaces"、RemoveSlash="Remove slashes"、TrailingDots=
//   "Remove trailing dots"、LineBreak="Remove line breaks"；
// - 修法：各类 sanitizedCoordinates 对 coordinates 做 replace/trimEnd
//   （RemoveSlash 的 replace 目标字符未在常量池露明——按坐标语义取
//   `.`（Maven group 分隔符），报告标注）。
//
// 未实现（证据不足/形态不触发，不猜）：
// - RemoveMavenClassifierQuickFix / MavenClassifierAddMissingSpaceQuickFix：
//   绑定的 MavenClassifiersAreNotSupported 自 AMPER-774 起已 deprecated；
// - MavenCoordinatesRemoveLineBreakQuickFix：YAML 多行坐标在行级文本
//   模型下不产生该形态（text.lines() 已剥 \r\n）；
// - MavenCoordinatesRemoveBadSymbolsQuickFix：sanitizedCoordinates 的
//   构造方式未在 class 常量池核实。

/// 依赖列表项的行内 span（`- ` 后的 trimmed 坐标），UTF-16 列。
fn dep_item_span(line: &str) -> Option<(u32, u32, &str)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let item_raw = trimmed.strip_prefix("- ")?;
    let lead = item_raw.len() - item_raw.trim_start().len();
    let item = item_raw.trim();
    if item.is_empty() {
        return None;
    }
    let indent = line.len() - trimmed.len();
    // 起列 = 缩进 + "- " + 值前导空格；UTF-16 计算（坐标本身 ASCII）。
    let start: u32 = line[..indent + 2 + lead]
        .chars()
        .map(|c| c.len_utf16() as u32)
        .sum();
    let end = start + item.encode_utf16().count() as u32;
    Some((start, end, item))
}

/// Maven 坐标清理动作：光标行在依赖上下文的 `- ` 字面坐标项上且坐标含
/// 对应问题字符时给出。互斥链对齐官方 validate 顺序（Space → Slash →
/// TrailingDots，跳过 LineBreak）；修法 = 官方 replace/trimEnd 语义。
fn maven_coordinate_cleanup_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let Some((start_col, end_col, item)) = dep_item_span(line) else {
            continue;
        };
        // 引用/模块项不属坐标问题面（官方问题只针对字面坐标）。
        if item.starts_with("$catalog.")
            || item.starts_with("$libs.")
            || item.starts_with("$compose.")
            || item.starts_with("module:")
        {
            continue;
        }
        let push = |title: &str, sanitized: String, out: &mut Vec<CodeAction>| {
            out.push(CodeAction {
                title: title.to_string(),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, start_col),
                            end: Position::new(idx, end_col),
                        },
                        text: sanitized,
                    }],
                )],
                data: None,
            });
        };
        // 官方互斥链（validateMavenCoordinates.kt 逐条 return）。
        if item.contains(' ') {
            push("Remove spaces", item.replace(' ', ""), &mut out);
        } else if item.contains('/') || item.contains('\\') {
            push("Remove slashes", item.replace(['/', '\\'], "."), &mut out);
        } else if item.split(':').any(|p| p.ends_with('.')) {
            // 官方 trimEnd 细节未在常量池核实；按 problem 语义
            // （PartEndingWithDot：任一段以点结尾）实现按段去尾点。
            let sanitized = item
                .split(':')
                .map(|p| p.trim_end_matches('.'))
                .collect::<Vec<_>>()
                .join(":");
            push("Remove trailing dots", sanitized, &mut out);
        }
    }
    out
}

// ---- D6-1 ④：invalid-product-type → 合法值改写 ----

/// 依赖项是否为 bad-dependency 形态（与 `diagnostics_check::
/// dependencie_problem` 同语义）：非引用、非合法坐标/官方简写。
fn is_bad_dependency_item(
    item: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> bool {
    // Trailing comments are stripped by the official parser (CLI-verified
    // 2026-12-18, probe p08; mirrors diagnostics_check::dependencie_problem).
    let item = crate::diagnostics_check::strip_comment(item.trim()).trim();
    if item.is_empty() || item.starts_with('#') {
        return false;
    }
    // $catalog./$libs./module: 形态引用在形状层面合法（存在性由 CLI 在
    // catalog 解析阶段另行报错，本插件不建模）。
    if item.starts_with("$catalog.") || item.starts_with("$libs.") || item.starts_with("module:") {
        return false;
    }
    // 内建目录别名：存在 + 门控启用才合法（CLI-verified 2026-12-18，
    // 与 diagnostics_check::built_in_alias_problem 同一判定源）。
    if let Some(alias) = item.strip_prefix('$') {
        return crate::diagnostics_check::built_in_alias_problem(
            alias,
            feature_state,
            compose_version,
        )
        .is_some();
    }
    // `//<module>` 模块引用形态合法（CLI-verified 2026-12-17；与诊断侧
    // dependencie_problem 的跳过保持同镜像）。
    if item.starts_with("//") {
        return false;
    }
    // 尾冒号 / 单行 flow 的映射形 opener（`- GAV:` + 嵌套键、
    // `- GAV: {exported: true}`）是合法形态（CLI-verified 2026-12-18，
    // 探测 p07/p39，与诊断侧同裁决）。
    if let Some(base) = item.strip_suffix(':')
        && crate::diagnostics_check::is_legal_coordinate(base.trim_end())
    {
        return false;
    }
    if let Some((head, _)) = item.strip_suffix('}').and_then(|b| b.split_once(": {"))
        && crate::diagnostics_check::is_legal_coordinate(head.trim())
    {
        return false;
    }
    // 坐标判定与诊断侧同一判定源（2..=4 段，CLI-verified 2026-12-18
    // p18/p20/p28/p29）；原先本地的 ≥3 段启发式口径退役。
    !crate::diagnostics_check::is_legal_coordinate(item)
}

/// invalid-product-type 的值位置：`(行, 值起列 UTF-16, 值终列, 值)`。
/// 覆盖两种形态：顶层标量 `product: <v>` 与 product 块内 `type: <v>`
/// （与 diagnostics_check 的两路诊断一一对应）。只列非法值。
fn invalid_product_type_values(text: &str, selection: Range) -> Vec<(u32, u32, u32, String)> {
    let legal = product_types();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        if let Some(key) = top_key(line) {
            current_top = Some(key);
        }
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        // 形态一：顶层标量 `product: <v>`。
        // 形态二：product 块内的 `type: <v>`。
        let is_target = match top_key(line) {
            Some(k) => k == "product",
            None => {
                current_top == Some("product")
                    && trimmed
                        .split_once(':')
                        .is_some_and(|(k, _)| k.trim() == "type")
            }
        };
        if !is_target {
            continue;
        }
        let Some((colon, _)) = trimmed.find(':').map(|p| (p, ())) else {
            continue;
        };
        let after = colon + 1;
        let rest = &trimmed[after..];
        let lead = rest.len() - rest.trim_start().len();
        let value = crate::diagnostics_check::strip_comment(rest).trim();
        if value.is_empty() || legal.contains(&value) {
            continue;
        }
        // 单行 flow product（`product: {type: …}`，CLI-verified 2026-12-18
        // p05/p06）：type 在花括号内，整值替换会产生错误编辑，flow 形态
        // 不提供该 quick-fix（诊断侧仍正常报 invalid-product-type）。
        if value.starts_with('{') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let start = line[..indent + after + lead]
            .chars()
            .map(|c| c.len_utf16() as u32)
            .sum::<u32>();
        let end = start + value.encode_utf16().count() as u32;
        out.push((idx, start, end, value.to_string()));
    }
    out
}

/// 每个 schema 合法 product.type 一个改写动作（官方按枚举全集提供
/// "Replace with …" 类修复；这里逐值一动作，编辑只替换值段）。
fn product_type_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    for (line, start, end, _) in invalid_product_type_values(text, selection) {
        for legal in product_types() {
            out.push(CodeAction {
                title: format!("Change product type to '{legal}'"),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(line, start),
                            end: Position::new(line, end),
                        },
                        text: (*legal).to_string(),
                    }],
                )],
                data: None,
            });
        }
    }
    out
}

// ---- D6-1 ⑤：bad-dependency → catalog 全等替换 ----

/// 非法依赖项（bad-dependency 形态）与 catalog 词表键归一化全等时，
/// 建议替换为 `$catalog.<key>`。只做全等命中（非法项形状任意，前缀
/// 猜测噪声过大；GAV 形态的前缀匹配仍走 ③ 的既有机制）。
/// Zero-read prefilter for [`is_bad_dependency_item`]: identical shape rules
/// except built-in `$alias` items are assumed potentially bad (their verdict
/// needs the apply-chain alias gates, which cost host reads).
fn is_bad_dependency_candidate(item: &str) -> bool {
    let item = crate::diagnostics_check::strip_comment(item.trim()).trim();
    if item.is_empty() || item.starts_with('#') {
        return false;
    }
    if item.starts_with("$catalog.") || item.starts_with("$libs.") || item.starts_with("module:") {
        return false;
    }
    if item.starts_with('$') {
        return true;
    }
    if item.starts_with("//") {
        return false;
    }
    if let Some(base) = item.strip_suffix(':')
        && crate::diagnostics_check::is_legal_coordinate(base.trim_end())
    {
        return false;
    }
    if let Some((head, _)) = item.strip_suffix('}').and_then(|b| b.split_once(": {"))
        && crate::diagnostics_check::is_legal_coordinate(head.trim())
    {
        return false;
    }
    !crate::diagnostics_check::is_legal_coordinate(item)
}

fn bad_dependency_catalog_actions(
    doc_path: &str,
    doc_text: &str,
    selection: Range,
) -> Vec<CodeAction> {
    if !selection_has_dep_item(doc_text, selection, is_bad_dependency_candidate) {
        return Vec::new();
    }
    let (feature_state, compose_version) = doc_alias_gates(doc_path, doc_text);
    if !selection_has_dep_item(doc_text, selection, |item| {
        is_bad_dependency_item(item, &feature_state, &compose_version)
    }) {
        return Vec::new();
    }
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    if vocabulary.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = item.trim();
        // `@` 后缀（非法版本标注之类）不参与键匹配。
        let candidate = item.split('@').next().unwrap_or(item).trim();
        if !is_bad_dependency_item(item, &feature_state, &compose_version) {
            continue;
        }
        let Some(hit) = vocabulary
            .iter()
            .find(|k| norm_catalog_key(k) == norm_catalog_key(candidate))
        else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]);
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Use catalog key '$catalog.{hit}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: format!("$catalog.{hit}"),
                }],
            )],
            data: None,
        });
    }
    out
}

/// 文档的内建别名门控求值器（apply 链感知，快照判定——code actions 稀少）。
fn doc_alias_gates<'a>(
    doc_path: &str,
    doc_text: &'a str,
) -> (
    impl Fn(&str) -> Option<bool> + 'a,
    impl Fn() -> Option<String> + 'a,
) {
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let root = find_project_root(doc_path);
    crate::completion::chain_alias_gates(doc_text, root, dir, &read_doc_text)
}

/// 向上查找项目根（project.yaml / libs.versions.toml 所在目录）；找不到 → 文档目录。
/// Bounded by the host project root (via `host::project_of`), cached per call.
fn find_project_root(doc_path: &str) -> String {
    let active = CALL_READ_CACHE.with(|c| c.borrow().depth > 0);
    if active && let Some(hit) = CALL_READ_CACHE.with(|c| c.borrow().roots.get(doc_path).cloned()) {
        return hit;
    }
    let value = find_project_root_uncached(doc_path);
    if active {
        CALL_READ_CACHE.with(|c| {
            c.borrow_mut()
                .roots
                .insert(doc_path.to_string(), value.clone());
        });
    }
    value
}

fn find_project_root_uncached(doc_path: &str) -> String {
    if let Some((root, _, _)) = project_yaml_doc(doc_path) {
        return root;
    }
    let host_root = host_project_root(doc_path);
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        let d_str = d.to_string_lossy().replace('\\', "/");
        let p = d
            .join("libs.versions.toml")
            .to_string_lossy()
            .replace('\\', "/");
        if read_doc_text(&p).is_some() {
            return d_str;
        }
        if reached_host_root(&normalize_root_path(&d_str), &host_root) {
            break;
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

// ---- P10-W4I ⑥：AmperExpandShorthandPropertyIntention ----

/// product 标量行的值（首个 token；尾部注释忽略；空值是块形态不展开）。
fn product_scalar_value(line: &str) -> Option<&str> {
    if top_key(line) != Some("product") {
        return None;
    }
    let rest = line.split_once(':')?.1.trim();
    let token = rest.split_whitespace().next()?;
    Some(token).filter(|t| !t.is_empty())
}

/// `product: jvm/app` → `product:\n  type: jvm/app`（整行替换为两行）。
fn expand_product_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    for (i, line) in text
        .lines()
        .enumerate()
        .skip(selection.start.line as usize)
        .take((selection.end.line - selection.start.line + 1) as usize)
    {
        let Some(value) = product_scalar_value(line) else {
            continue;
        };
        let idx = i as u32;
        out.push(CodeAction {
            title: "Expand 'product' to full form".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, 0),
                        end: Position::new(idx, utf16_len(line)),
                    },
                    text: format!("product:\n  type: {value}"),
                }],
            )],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑦：AmperCollapseToShorthandPropertyIntention ----

/// `product:` 块且唯一子键为紧跟的 `type: <v>`、块随后结束 → 收缩为
/// `product: <v>`。多子键（platforms 等）绝不收缩（不猜合并语义）。
fn collapse_product_actions(
    text: &str,
    selection: Range,
    wrap: impl Fn(TextEdit) -> Vec<(String, Vec<TextEdit>)>,
) -> Vec<CodeAction> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let last = (lines.len() - 1) as u32;
    let lo = selection.start.line.min(last);
    let hi = selection.end.line.min(last);
    for i in lo..=hi {
        let line = lines[i as usize];
        if top_key(line) != Some("product") || !line.trim_end().ends_with(':') {
            continue; // 标量形态走 ⑥ 展开，不是块。
        }
        let Some(child) = lines.get(i as usize + 1) else {
            continue;
        };
        if top_key(child).is_some() || child.trim().is_empty() {
            continue;
        }
        let Some((ck, cv)) = child.trim().split_once(':') else {
            continue;
        };
        if ck.trim() != "type" {
            continue;
        }
        let value = cv.trim();
        if value.is_empty() || value.split_whitespace().count() != 1 {
            continue;
        }
        // 块必须在此结束：下一行为空、顶层键或文件结束。
        let ends = match lines.get(i as usize + 2) {
            None => true,
            Some(l) => l.trim().is_empty() || top_key(l).is_some(),
        };
        if !ends {
            continue;
        }
        let idx = i;
        out.push(CodeAction {
            title: format!("Collapse 'product' to shorthand 'product: {value}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: wrap(TextEdit {
                range: Range {
                    start: Position::new(idx, 0),
                    end: Position::new(idx + 1, utf16_len(child)),
                },
                text: format!("product: {value}"),
            }),
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑧：AmperConvertCatalogDependencyIntention（反向） ----

/// 目录声明键 → GAV 的可解析表：catalog.yaml 缩进行 `key: <gav>`（值须为合法
/// 坐标）；libs.versions.toml `[libraries]` 的内联 `{ module = …, version = … }` 与
/// `[libraries.name]` 节形态。version 缺失或 module 值非坐标 → 不收录
/// （不猜版本）。
fn catalog_gav_entries(doc_path: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let root = normalize_root_path(&find_project_root(doc_path));
    for (name, extract) in [
        (
            "catalog.yaml",
            &catalog_gav_yaml as &dyn Fn(&str) -> Vec<(String, String)>,
        ),
        ("libs.versions.toml", &catalog_gav_toml),
    ] {
        let path = format!("{root}/{name}");
        if let Some(text) = read_doc_text(&path) {
            for (k, g) in extract(&text) {
                if !out.iter().any(|(ek, _)| ek == &k) {
                    out.push((k, g));
                }
            }
        }
    }
    out
}

/// catalog.yaml 形态：缩进的 `key: <gav>` 行。
pub(crate) fn catalog_gav_yaml(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if !k.is_empty() && is_maven_coordinate(v) {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

/// 双引号字面量片段里 `key = "value"` 的值（逐键扫描，取首个精确键名）。
fn toml_quoted_value(section: &str, key: &str) -> Option<String> {
    let mut rest = section;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim().trim_start_matches(',').trim();
        let after = rest[eq + 1..].trim_start();
        let (value, tail) = match after.strip_prefix('"') {
            Some(v) => {
                let end = v.find('"')?;
                (&v[..end], &v[end + 1..])
            }
            None => {
                let comma = after.find(',').unwrap_or(after.len());
                (after[..comma].trim(), &after[comma..])
            }
        };
        if name == key {
            return Some(value.to_string());
        }
        rest = tail;
    }
    None
}

/// libs.versions.toml 形态：内联 `name = { module = …, version = … }` 与
/// `[libraries.name]` 节的 `module`/`version` 键。两者都齐才产 GAV。
pub(crate) fn catalog_gav_toml(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_libraries = false;
    let mut section: Option<String> = None;
    let mut module: Option<String> = None;
    let mut version: Option<String> = None;
    fn flush(
        section: &Option<String>,
        module: &Option<String>,
        version: &Option<String>,
        out: &mut Vec<(String, String)>,
    ) {
        if let (Some(name), Some(m), Some(v)) = (section, module, version) {
            let gav = format!("{m}:{v}");
            if is_maven_coordinate(&gav) && !out.iter().any(|(k, _)| k == name) {
                out.push((name.clone(), gav));
            }
        }
    }
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            flush(&section, &module, &version, &mut out);
            let inner = line.trim_start_matches('[').trim_end_matches(']');
            if inner == "libraries" {
                in_libraries = true;
                section = None;
            } else if let Some(name) = inner.strip_prefix("libraries.") {
                in_libraries = true;
                section = Some(name.trim().trim_matches('"').to_string());
            } else {
                in_libraries = false;
                section = None;
            }
            module = None;
            version = None;
            continue;
        }
        if !in_libraries || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        let name = line[..eq].trim().trim_matches('"').to_string();
        let rhs = line[eq + 1..].trim();
        if rhs.starts_with('{') && rhs.ends_with('}') {
            if let (Some(m), Some(v)) = (
                toml_quoted_value(&rhs[1..rhs.len() - 1], "module"),
                toml_quoted_value(&rhs[1..rhs.len() - 1], "version"),
            ) {
                flush(&Some(name), &Some(m), &Some(v), &mut out);
            }
        } else if rhs.starts_with('"') {
            let value = rhs.trim_matches('"').to_string();
            match name.as_str() {
                "module" => module = Some(value),
                "version" => version = Some(value),
                _ => {}
            }
        }
    }
    flush(&section, &module, &version, &mut out);
    out
}

/// `$catalog.<k>` / `$libs.<k>` 列表项 → 目录声明可完整解析的 Maven 坐标
/// （AmperConvertCatalogDependencyIntention 反向）。
fn catalog_to_gav_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    if !selection_has_dep_item(doc_text, selection, |item| {
        item.starts_with("$catalog.") || item.starts_with("$libs.")
    }) {
        return Vec::new();
    }
    let entries = catalog_gav_entries(doc_path);
    if entries.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(|s| s.trim()) else {
            continue;
        };
        let key = item
            .strip_prefix("$catalog.")
            .or_else(|| item.strip_prefix("$libs."))
            .map(|k| k.split('@').next().unwrap_or(k).trim());
        let Some(key) = key else { continue };
        let Some((_, gav)) = entries
            .iter()
            .find(|(k, _)| norm_catalog_key(k) == norm_catalog_key(key))
        else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Replace with Maven coordinates '{gav}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: gav.clone(),
                }],
            )],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑨：AmperCreateCatalogIntention ----

/// 文件末尾追加编辑（自动补齐换行边界）。
fn eof_append_edit(text: &str, addition: &str) -> TextEdit {
    let mut add = addition.to_string();
    if !add.ends_with('\n') {
        add.push('\n');
    }
    let prefix = if text.ends_with('\n') || text.is_empty() {
        ""
    } else {
        "\n"
    };
    let at = text.lines().count() as u32;
    TextEdit {
        range: Range {
            start: Position::new(at, 0),
            end: Position::new(at, 0),
        },
        text: format!("{prefix}{add}"),
    }
}

/// 项目根下的 catalog 文件（路径 + 文本）：libs.versions.toml 优先
/// （官方 AmperCreateCatalogIntention after-template 基准），catalog.yaml 兜底。
fn find_catalog_file(doc_path: &str) -> Option<(String, String, bool)> {
    let root = normalize_root_path(&find_project_root(doc_path));
    for (name, is_toml) in [("libs.versions.toml", true), ("catalog.yaml", false)] {
        let path = format!("{root}/{name}");
        if let Some(text) = read_doc_text(&path) {
            return Some((path, text, is_toml));
        }
    }
    None
}

/// GAV 无既有目录命中且工程已使用版本目录 → 一个动作同时改两个文件：
/// 目录文件追加条目 + module.yaml 列表项改为引用（libs.versions.toml → `$libs.`
/// 官方 after 基准；catalog.yaml → `$catalog.` 既有形态）。目标文件节
/// 尾判定不满足时放弃（纯文本追加会造出重复节，不做插入式合并）。
fn create_catalog_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    if !selection_has_dep_item(doc_text, selection, is_maven_coordinate) {
        return Vec::new();
    }
    let Some((catalog_path, catalog_text, is_toml)) = find_catalog_file(doc_path) else {
        return Vec::new();
    };
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(|s| s.trim()) else {
            continue;
        };
        if !is_maven_coordinate(item) || best_catalog_hit(item, &vocabulary).is_some() {
            continue;
        }
        let (catalog_addition, reference, key_label) = if is_toml {
            // TOML branch: alias = artifact segment verbatim (official
            // after-template baseline `kotlinx-coroutines-swing`), entry
            // `alias = "<GAV>"` inside `[libraries]` (must run to EOF; a
            // missing section is appended; other sections after it give up),
            // reference = `$libs.` + separator-folded dotted alias.
            let Some(alias) = item.split(':').nth(1).filter(|s| !s.is_empty()) else {
                continue;
            };
            let mut has_libs = false;
            let mut libs_to_eof = true;
            for cl in catalog_text.lines() {
                let t = cl.trim();
                if t.starts_with('[') {
                    let inner = t.trim_start_matches('[').trim_end_matches(']');
                    if inner == "libraries" {
                        has_libs = true;
                    } else if has_libs {
                        libs_to_eof = false;
                    }
                }
            }
            let addition = if has_libs {
                if !libs_to_eof {
                    continue;
                }
                format!("{alias} = \"{item}\"\n")
            } else {
                format!("\n[libraries]\n{alias} = \"{item}\"\n")
            };
            let reference = format!("$libs.{}", alias.replace('-', "."));
            (
                eof_append_edit(&catalog_text, &addition),
                reference,
                alias.to_string(),
            )
        } else {
            // YAML branch (catalog.yaml, repo extension — the official
            // create/convert flows are TOML-only via findGradleCatalog).
            // Alias naming follows the official derivation (byte-verified
            // AmperCreateCatalogIntention.kt:186-194 +
            // AmperCanExtractToCatalogVersionInspectionBase.kt:51-58 +
            // DependencyUtilsKt.addDependencyToCatalog:134-137): the
            // artifact segment with `-` mapped to `.` — NOT the
            // `group.artifact` full form (#32 review leftover). The entry
            // value stays the original GAV and the reference is
            // `$catalog.<alias>` (repo's `$catalog` vocabulary for the
            // catalog.yaml surface). The `catalog:` section must run to
            // EOF for a text append (no insertion merge guessing).
            let Some(artifact) = item.split(':').nth(1).filter(|s| !s.is_empty()) else {
                continue;
            };
            let key = artifact.replace('-', ".");
            let mut seen_catalog = false;
            let mut catalog_section_to_eof = false;
            for cl in catalog_text.lines() {
                if top_key(cl) == Some("catalog") {
                    seen_catalog = true;
                    catalog_section_to_eof = true;
                } else if seen_catalog && top_key(cl).is_some() {
                    catalog_section_to_eof = false;
                }
            }
            let addition = if seen_catalog {
                if !catalog_section_to_eof {
                    continue;
                }
                format!("  {key}: {item}\n")
            } else {
                format!("catalog:\n  {key}: {item}\n")
            };
            (
                eof_append_edit(&catalog_text, &addition),
                format!("$catalog.{key}"),
                key,
            )
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Create catalog entry '{key_label}' and use '{reference}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![
                (catalog_path.clone(), vec![catalog_addition]),
                (
                    doc_path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, start_col),
                            end: Position::new(idx, end_col),
                        },
                        text: reference,
                    }],
                ),
            ],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑩：AmperInlineTemplateIntention ----

/// `//path` 相对项目根解析；其余条目相对当前文件所在目录解析
/// （与 runconfigs::resolve_apply_path 同语义的本地副本）。
// ---- Official ExtractToOtherVersionDependencyQuickFix ----
//
// Official evidence (decompiled AmperCanConvertToCatalogVersionInspectionBase):
// when an inline GAV matches an existing catalog entry by group:artifact but
// the versions conflict, the inspection additionally offers "Create new
// catalog entry with different version": alias = artifact segment '-'->'.'
// plus ".v" + version stripped of '.' and '-' (e.g. kotlinx-coroutines-swing
// :1.10.2 -> kotlinx.coroutines.swing.v1102); the TOML key then folds '.'->'-'.
// Entry value = the original GAV, and the dependency is replaced by the
// reference (repo convention: yaml uses `$catalog.`, toml uses `$libs.`).
fn extract_other_version_actions(
    doc_path: &str,
    doc_text: &str,
    selection: Range,
) -> Vec<CodeAction> {
    if !selection_has_dep_item(doc_text, selection, |item| {
        is_maven_coordinate(item)
            && coordinate_parts_quickfix(item).is_some_and(|(_, _, v)| v.is_some())
    }) {
        return Vec::new();
    }
    let Some((catalog_path, catalog_text, is_toml)) = find_catalog_file(doc_path) else {
        return Vec::new();
    };
    // Only this catalog file's own entries decide the group:artifact conflict.
    let entries: Vec<(String, String)> = if is_toml {
        catalog_gav_toml(&catalog_text)
    } else {
        catalog_gav_yaml(&catalog_text)
    };
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(|s| s.trim()) else {
            continue;
        };
        if !is_maven_coordinate(item) {
            continue;
        }
        // Conflict check: an existing entry with the same group:artifact but
        // a different version.
        let Some((group, artifact, Some(version))) = coordinate_parts_quickfix(item) else {
            continue;
        };
        let conflict = entries
            .iter()
            .any(|(_, gav)| match coordinate_parts_quickfix(gav) {
                Some((g, a, v)) => g == group && a == artifact && v.as_deref() != Some(&version),
                None => false,
            });
        if !conflict {
            continue;
        }
        // Official alias scheme (decompiled inspection source).
        let module = artifact.replace('-', ".");
        let alias = format!("{module}.v{}", version.replace(['.', '-'], ""));
        let (catalog_addition, reference, key_label) = if is_toml {
            let key = alias.replace('.', "-");
            let mut has_libs = false;
            let mut libs_to_eof = true;
            for cl in catalog_text.lines() {
                let t = cl.trim();
                if t.starts_with('[') {
                    let inner = t.trim_start_matches('[').trim_end_matches(']');
                    if inner == "libraries" {
                        has_libs = true;
                    } else if has_libs {
                        libs_to_eof = false;
                    }
                }
            }
            let addition = if has_libs {
                if !libs_to_eof {
                    continue;
                }
                format!("{key} = \"{item}\"\n")
            } else {
                format!("\n[libraries]\n{key} = \"{item}\"\n")
            };
            (
                eof_append_edit(&catalog_text, &addition),
                format!("$libs.{alias}"),
                key,
            )
        } else {
            let mut seen_catalog = false;
            let mut catalog_section_to_eof = false;
            for cl in catalog_text.lines() {
                if top_key(cl) == Some("catalog") {
                    seen_catalog = true;
                    catalog_section_to_eof = true;
                } else if seen_catalog && top_key(cl).is_some() {
                    catalog_section_to_eof = false;
                }
            }
            let addition = if seen_catalog {
                if !catalog_section_to_eof {
                    continue;
                }
                format!("  {alias}: {item}\n")
            } else {
                format!("catalog:\n  {alias}: {item}\n")
            };
            (
                eof_append_edit(&catalog_text, &addition),
                format!("$catalog.{alias}"),
                alias,
            )
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Create new catalog entry with different version ('{key_label}')"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![
                (catalog_path.clone(), vec![catalog_addition]),
                (
                    doc_path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, start_col),
                            end: Position::new(idx, end_col),
                        },
                        text: reference,
                    }],
                ),
            ],
            data: None,
        });
    }
    out
}

/// Local copy of `diagnostics_check::coordinate_parts` for this module's
/// dependency lookups (group, artifact, optional version).
fn coordinate_parts_quickfix(s: &str) -> Option<(String, String, Option<String>)> {
    let segs: Vec<&str> = s.split(':').collect();
    if segs.len() < 2 || segs.len() > 4 {
        return None;
    }
    let version = segs.get(2).map(|v| (*v).to_string());
    Some((segs[0].to_string(), segs[1].to_string(), version))
}

fn resolve_apply_path_local(root: &str, dir: &str, entry: &str) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if let Some(rest) = entry.strip_prefix("//") {
        if rest.is_empty() {
            return String::new();
        }
        format!("{root}/{rest}")
    } else if dir.is_empty() {
        entry.to_string()
    } else {
        format!("{}/{}", dir.trim_end_matches(['/', '\\']), entry)
    }
}

/// 选区在 `apply:` 列表项上且模板可读、模板顶层键与 module.yaml 顶层键
/// 无冲突 → 删除该 apply 项并把模板全文追加到 module.yaml 末尾。任何
/// 顶层键冲突（含双方都有 apply:/dependencies: 等）一律放弃，不做合并
/// 推断（AmperMoveToTemplate / AmperInlineTemplateElement 未实现，
/// 见模块注释）。
fn inline_template_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let mut root: Option<String> = None;
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let doc_keys: Vec<&str> = doc_text.lines().filter_map(top_key).collect();
    let lines: Vec<&str> = doc_text.lines().collect();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(entry) = trimmed
            .strip_prefix("- ")
            .map(|s| s.trim().trim_matches('"'))
        else {
            continue;
        };
        if entry.is_empty() {
            continue;
        }
        let root = root.get_or_insert_with(|| find_project_root(doc_path));
        let tpath = resolve_apply_path_local(root.as_str(), &dir, entry);
        if tpath.is_empty() {
            continue;
        }
        let Some(template) = read_doc_text(&tpath) else {
            continue;
        };
        let t_keys: Vec<&str> = template.lines().filter_map(top_key).collect();
        if t_keys.iter().any(|k| doc_keys.contains(k)) {
            continue;
        }
        // 删除整行（含换行）；末行则删到行尾。
        let del_end = if i + 1 < lines.len() {
            Position::new(idx + 1, 0)
        } else {
            Position::new(idx, utf16_len(line))
        };
        out.push(CodeAction {
            title: format!("Inline template '{entry}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![
                    TextEdit {
                        range: Range {
                            start: Position::new(idx, 0),
                            end: del_end,
                        },
                        text: String::new(),
                    },
                    eof_append_edit(doc_text, &template),
                ],
            )],
            data: None,
        });
    }
    out
}

// ---- 批次2 ⑫：AmperMoveToTemplateIntention ----
//
// 官方语义（intentionDescriptions/AmperMoveToTemplateIntention before/after，
// 官方标题 "Move to template"）：光标在 module.yaml 顶层段（"a dependency or
// a setting section"）→ 段文本移入该模块已 apply 的模板文件，module.yaml
// 仅留 apply 引用。官方 before 的模板已存在（空内容）——SDK 07f28f1
// CodeAction 无文件创建通道，本实现只写已存在的模板（新建模板不做）。

/// 顶层段 span：从 `line_idx`（须为顶层键行）到下个顶层键行/EOF（尾部
/// 空行剔除）。返回 `(start, end_exclusive)`。
fn top_section_span(lines: &[&str], line_idx: usize) -> Option<(usize, usize)> {
    let line = lines.get(line_idx)?;
    if top_key(line).is_none() {
        return None;
    }
    let mut end = line_idx + 1;
    while end < lines.len() && top_key(lines[end]).is_none() {
        end += 1;
    }
    let mut last = end;
    while last > line_idx + 1 && lines[last - 1].trim().is_empty() {
        last -= 1;
    }
    Some((line_idx, last))
}

/// 光标行所属的顶层段（光标可为段头行或段内任意行：向上找最近的顶层
/// 键行作为段头）。返回 `(start, end_exclusive)`。
fn section_containing(lines: &[&str], line_idx: usize) -> Option<(usize, usize)> {
    let mut start = line_idx.min(lines.len().saturating_sub(1));
    while top_key(lines[start]).is_none() {
        if start == 0 {
            return None;
        }
        start -= 1;
    }
    top_section_span(lines, start)
}

/// doc 的 apply 项 → 可读模板 `(entry, path, text)`（单趟遍历）。
fn applied_templates_of(doc_path: &str, doc_text: &str) -> Vec<(String, String, String)> {
    let root = find_project_root(doc_path);
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut current_top: Option<&str> = None;
    for line in doc_text.lines() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let Some(entry) = line
            .trim_start()
            .strip_prefix("- ")
            .map(|s| s.trim().trim_matches('"').to_string())
        else {
            continue;
        };
        if entry.is_empty() || !seen.insert(entry.clone()) {
            continue;
        }
        let tpath = resolve_apply_path_local(&root, &dir, &entry);
        if tpath.is_empty() {
            continue;
        }
        if let Some(text) = read_doc_text(&tpath) {
            out.push((entry, tpath, text));
        }
    }
    out
}

/// ⑫ 官方 AmperMoveToTemplateIntention：光标顶层段 → 已引用模板。
/// product（语义核心）与 apply（引用面）不移动；模板已有同顶层键时该
/// 模板不给动作（纯文本追加会造重复键，不猜合并）。
fn move_to_template_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    if is_template_path(doc_path) {
        return Vec::new(); // 官方语义只从 module.yaml 移出
    }
    let lines: Vec<&str> = doc_text.lines().collect();
    let has_movable_section =
        (selection.start.line..=selection.end.line.min((lines.len().max(1) - 1) as u32)).any(|i| {
            section_containing(&lines, i as usize)
                .and_then(|(start, _)| top_key(lines[start]))
                .is_some_and(|key| key != "product" && key != "apply")
        });
    if !has_movable_section {
        return Vec::new();
    }
    let templates = applied_templates_of(doc_path, doc_text);
    if templates.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in selection.start.line..=selection.end.line.min((lines.len().max(1) - 1) as u32) {
        let idx_us = i as usize;
        let Some((start, end)) = section_containing(&lines, idx_us) else {
            continue;
        };
        let Some(key) = top_key(lines[start]) else {
            continue;
        };
        if key == "product" || key == "apply" {
            continue;
        }
        let section = lines[start..end].join("\n");
        for (entry, tpath, template) in &templates {
            if template.lines().filter_map(top_key).any(|k| k == key) {
                continue;
            }
            // 块删除到 EOF 用文档终点（行数位置），多删不出文件。
            let del_end = if end < lines.len() {
                Position::new(end as u32, 0)
            } else {
                Position::new(lines.len() as u32, 0)
            };
            out.push(CodeAction {
                title: format!("Move to template '{entry}'"),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![
                    (tpath.clone(), vec![eof_append_edit(template, &section)]),
                    (
                        doc_path.to_string(),
                        vec![TextEdit {
                            range: Range {
                                start: Position::new(start as u32, 0),
                                end: del_end,
                            },
                            text: String::new(),
                        }],
                    ),
                ],
                data: None,
            });
        }
    }
    out
}

// ---- 批次2 ⑬：AmperInlineTemplateIntention（模板文件形态）/
//      AmperInlineTemplateElementIntention ----
//
// 官方语义（两 intention 的 before/after）：光标在模板文件的顶层段
// （InlineTemplate 模板文件形态）或段内单个元素（InlineTemplateElement）
// → 内容合并进**全部引用模块**，模板中删除该段/元素。合并语义：模块无
// 该顶层键 → 文件尾追加段；同键且双方列表 → 元素级追加（缩进对齐模块
// 段内首项）；同键非列表 → 该模块不可合并。任一引用模块不可合并 → 整体
// 不给动作（部分内联会让其余模块在模板删段后丢配置，语义不安全）。

/// 引用模板 `tpath` 的模块（module.yaml 路径 + 文本 + 模块目录）。单趟
/// 收集：`find_files` 一次枚举工程 module.yaml，逐个读一次并解析 apply 项
/// （IPC 数 = 1 + 模块数，与 682d1e0 单趟索引同型纪律）。
fn modules_referencing(tpath: &str) -> Vec<(String, String, String)> {
    let Some(project) = openidea_plugin::host::project_of(tpath) else {
        return Vec::new();
    };
    let Ok(module_paths) = project.find_files("**/module.yaml", 200) else {
        return Vec::new();
    };
    let root = find_project_root(tpath);
    let mut out = Vec::new();
    for path in module_paths {
        let Some(text) = read_doc_text(&path) else {
            continue;
        };
        let dir = std::path::Path::new(&path)
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if module_applies(&text, &root, &dir, tpath) {
            out.push((path, text, dir));
        }
    }
    out
}

/// 模块 doc 的 apply 项解析后是否含 `tpath`（//path 相对项目根、其余相对
/// 模块目录，与 `resolve_apply_path_local` 同语义）。
fn module_applies(doc_text: &str, root: &str, dir: &str, tpath: &str) -> bool {
    let mut current_top: Option<&str> = None;
    for line in doc_text.lines() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let Some(entry) = line
            .trim_start()
            .strip_prefix("- ")
            .map(|s| s.trim().trim_matches('"'))
        else {
            continue;
        };
        if entry.is_empty() {
            continue;
        }
        let resolved = resolve_apply_path_local(root, dir, entry);
        if !resolved.is_empty() && resolved.replace('\\', "/") == tpath.replace('\\', "/") {
            return true;
        }
    }
    false
}

/// 光标所指的单个列表元素块（`- ` 项及其嵌套续行，止于下一个同缩进项/
/// 空行/更浅缩进）。返回 `(start, end_exclusive, 行文本)`。
fn list_item_span(lines: &[&str], idx: usize) -> Option<(usize, usize, Vec<String>)> {
    let line = lines.get(idx)?;
    if !line.trim_start().starts_with("- ") {
        return None;
    }
    let indent = line.len() - line.trim_start().len();
    let mut end = idx + 1;
    while end < lines.len() {
        let l = lines[end];
        if l.trim().is_empty() {
            break;
        }
        let ind = l.len() - l.trim_start().len();
        if ind < indent || (ind == indent && l.trim_start().starts_with("- ")) {
            break;
        }
        end += 1;
    }
    Some((
        idx,
        end,
        lines[idx..end].iter().map(|s| s.to_string()).collect(),
    ))
}

/// 把元素行重缩进：按首个元素行原缩进 `from` 到目标缩进 `to` 的差值平移
/// 每行（嵌套续行同差值，不小于 0）。
fn reindent(items: &[String], from: usize, to: usize) -> String {
    let delta = to as isize - from as isize;
    let mut out = String::new();
    for (j, item) in items.iter().enumerate() {
        if j > 0 {
            out.push('\n');
        }
        let t = item.trim_start();
        let ind = item.len() - t.len();
        let new_ind = (ind as isize + delta).max(0) as usize;
        for _ in 0..new_ind {
            out.push(' ');
        }
        out.push_str(t);
    }
    out
}

/// 目标模块 text 的 `key` 段追加元素块：无段 → 文件尾追加 `key:` + 原样
/// 元素；同键列表段 → 段尾按首项缩进追加；同键非列表 → None（不猜）。
fn append_items_to_section(doc_text: &str, key: &str, items: &[String]) -> Option<TextEdit> {
    let lines: Vec<&str> = doc_text.lines().collect();
    let ki = lines.iter().position(|l| top_key(l) == Some(key))?;
    let Some((_, seg_end)) = top_section_span(&lines, ki) else {
        return None;
    };
    let first = lines[ki..seg_end]
        .iter()
        .find(|l| l.trim_start().starts_with("- "))?;
    let target_indent = first.len() - first.trim_start().len();
    let item_indent = items[0].len() - items[0].trim_start().len();
    let reindented = reindent(items, item_indent, target_indent);
    let last = seg_end - 1; // top_section_span 已剔尾部空行
    let at = Position::new(last as u32, utf16_len(lines[last]));
    Some(TextEdit {
        range: Range { start: at, end: at },
        text: format!("\n{reindented}"),
    })
}

/// 无段模块的文件尾整段追加（`key:` + 元素原样保留模板缩进）。
fn append_section_to_eof(doc_text: &str, key: &str, items: &[String]) -> TextEdit {
    let mut addition = format!("{key}:\n");
    for item in items {
        addition.push_str(item);
        addition.push('\n');
    }
    eof_append_edit(doc_text, &addition)
}

/// ⑬ 统一入口：光标在模板文件段头（段级）或 `- ` 元素行（元素级）。
/// 删除侧：段级删 `[start, end)`；元素级删元素块，段内再无内容时连段头
/// 一起删（官方 after 元素版模板整段消失）。
fn inline_from_template_actions(
    doc_path: &str,
    doc_text: &str,
    selection: Range,
) -> Vec<CodeAction> {
    if !is_template_path(doc_path) {
        return Vec::new();
    }
    let refs = modules_referencing(doc_path);
    if refs.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = doc_text.lines().collect();
    let last_line = lines.len().saturating_sub(1) as u32;
    let mut out = Vec::new();
    for i in selection.start.line..=selection.end.line.min(last_line) {
        let idx_us = i as usize;
        let Some(line) = lines.get(idx_us) else {
            continue;
        };
        let Some((si, ei)) = section_containing(&lines, idx_us) else {
            continue;
        };
        let Some(key) = top_key(lines[si]) else {
            continue;
        };
        let is_element = line.trim_start().starts_with("- ") && idx_us > si;
        let (del_start, del_end, payload): (usize, usize, Vec<String>) = if is_element {
            let Some((istart, iend, items)) = list_item_span(&lines, idx_us) else {
                continue;
            };
            // 元素块盖满段内内容 → 连段头删（官方 after 模板整段消失）。
            if istart == si + 1 && iend == ei {
                (si, ei, items)
            } else {
                (istart, iend, items)
            }
        } else {
            let section_lines: Vec<String> = lines[si..ei].iter().map(|s| s.to_string()).collect();
            (si, ei, section_lines)
        };
        // 元素级的合并载荷是元素块；段级是整段下除段头外的行。
        let merge_items: Vec<String> = if is_element {
            payload
        } else {
            lines[si + 1..ei]
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<String>>()
        };
        if merge_items.iter().all(|l| l.trim().is_empty()) {
            continue; // 空段无内容可内联
        }
        // 每个引用模块的合并编辑；任一不可合并 → 整体放弃。
        let mut ref_edits: Vec<(String, TextEdit)> = Vec::new();
        for (path, text, _) in &refs {
            let edit = if text.lines().any(|l| top_key(l) == Some(key)) {
                append_items_to_section(text, key, &merge_items)
            } else if is_element {
                Some(append_section_to_eof(text, key, &merge_items))
            } else {
                // 段级且模块无该键：追加 `key:` + 段内容（段头缩进原样）。
                let body: Vec<String> = lines[si + 1..ei].iter().map(|s| s.to_string()).collect();
                Some(append_section_to_eof(text, key, &body))
            };
            let Some(edit) = edit else {
                ref_edits.clear();
                break;
            };
            ref_edits.push((path.clone(), edit));
        }
        if ref_edits.is_empty() {
            continue;
        }
        // 模板删除侧（inline_from_template 的 doc 即模板）。
        let t_del_end = if del_end < lines.len() {
            Position::new(del_end as u32, 0)
        } else {
            Position::new(lines.len() as u32, 0)
        };
        let ref_count = ref_edits.len();
        let mut edits = vec![(
            doc_path.to_string(),
            vec![TextEdit {
                range: Range {
                    start: Position::new(del_start as u32, 0),
                    end: t_del_end,
                },
                text: String::new(),
            }],
        )];
        for (path, edit) in ref_edits {
            edits.push((path, vec![edit]));
        }
        out.push(CodeAction {
            title: if is_element {
                format!("Inline template element into {ref_count} module(s)")
            } else {
                format!("Inline template section '{key}' into {ref_count} module(s)")
            },
            kind: Some("quickfix".into()),
            preferred: false,
            edits,
            data: None,
        });
    }
    out
}

// ---- 批次2 ⑭：Fix/RemoveTemplateReferenceFix（dangling apply 引用）----
//
// 官方 quickFixes 三件套语义按类名（无 before/after 描述）：
// - RemoveTemplateReferenceFix：删除 dangling 引用项；
// - FixTemplateReferenceFix：引用改指向存在的最近似模板文件（文件名
//   编辑距离 ≤2，>2 不猜）；
// - RenameTemplateFileFix（"Rename template file"）：模板改名时同步引用
//   ——SDK 07f28f1 无 rename 事件通道，降级不做（引用侧 Fix 已覆盖改
//   路径语义，报告注明）。
// 无对应诊断码（官方配对 inspection 属未转发管线），以光标 intention
// 形态提供：光标在 apply 项上且解析不可读时触发。

fn template_reference_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let mut root: Option<String> = None;
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let lines_len = doc_text.lines().count();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let Some(entry) = line
            .trim_start()
            .strip_prefix("- ")
            .map(|s| s.trim().trim_matches('"'))
        else {
            continue;
        };
        if entry.is_empty() {
            continue;
        }
        let root = root.get_or_insert_with(|| find_project_root(doc_path));
        let tpath = resolve_apply_path_local(root.as_str(), &dir, entry);
        if tpath.is_empty() || read_doc_text(&tpath).is_some() {
            continue; // 干净引用不触发
        }
        // Remove：删整行。
        let del_end = if i + 1 < lines_len {
            Position::new(idx + 1, 0)
        } else {
            Position::new(idx, utf16_len(line))
        };
        out.push(CodeAction {
            title: format!("Remove template reference '{entry}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, 0),
                        end: del_end,
                    },
                    text: String::new(),
                }],
            )],
            data: None,
        });
        // Fix：工程内文件名编辑距离 ≤2 的最近似存在模板。
        let name = entry.rsplit('/').next().unwrap_or(entry);
        let candidates = openidea_plugin::host::project_of(doc_path)
            .and_then(|pj| pj.find_files("**/*.module-template.yaml", 200).ok())
            .unwrap_or_default();
        let best = candidates
            .iter()
            .filter_map(|c| {
                let cn = c.rsplit(['/', '\\']).next()?;
                let d = edit_distance(name, cn);
                (d <= MAX_EDIT_DISTANCE).then_some((d, c.clone()))
            })
            .min_by_key(|(d, _)| *d);
        if let Some((_, target)) = best {
            let root_n = root.trim_end_matches(['/', '\\']).replace('\\', "/");
            let target_n = target.replace('\\', "/");
            let rel = target_n
                .strip_prefix(&root_n)
                .map(|r| r.trim_start_matches('/').to_string())
                .unwrap_or_else(|| target_n.clone());
            let new_entry = format!("//{rel}");
            if let Some((start_col, end_col, _)) = dep_item_span(line) {
                out.push(CodeAction {
                    title: format!("Fix template reference to '{new_entry}'"),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        doc_path.to_string(),
                        vec![TextEdit {
                            range: Range {
                                start: Position::new(idx, start_col),
                                end: Position::new(idx, end_col),
                            },
                            text: new_entry,
                        }],
                    )],
                    data: None,
                });
            }
        }
    }
    out
}

// ---- ⑮ Compose enable fixes (EnableComposeFix / AmperEnableComposeInModuleQuickFix) ----
//
// Official evidence:
// - EnableComposeFix.kt: title `intentions.enable.compose.name` = "Enable
//   Compose support"; sets top-level `settings` -> `compose` -> `enabled:
//   true` (creating missing `settings:` / `compose:` levels), triggered by
//   ComposeVersionWithoutCompose and NoCatalogValue for `$compose...`.
// - AmperEnableComposeInModuleQuickFix.kt: title
//   `quickfix.enable.compose.in.module` = "Enable Compose in module"; calls
//   `setAmperSetting(["compose", "enabled"], "true", isTest())` on the
//   module's module.yaml (settings.compose.enabled = true).

/// `settings.compose.enabled = true` as a single text edit, or `None` when
/// compose is already enabled / the shape is unsupported.
fn compose_enable_edit(text: &str) -> Option<TextEdit> {
    if matches!(
        crate::completion::text_feature_state(text, "compose"),
        crate::completion::FeatureState::Enabled
    ) {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    let line_count = lines.len();
    let section = "settings";
    let settings_idx = lines.iter().position(|l| top_key(l) == Some(section));
    let Some(settings_idx) = settings_idx else {
        let block = format!("{section}:\n  compose:\n    enabled: true");
        return Some(eof_block_edit(text, &block));
    };
    let settings_line = lines[settings_idx];
    let settings_indent = settings_line.len() - settings_line.trim_start().len();
    let settings_colon = settings_line.find(':')?;
    let settings_rest = settings_line[settings_colon + 1..].trim();
    let child_indent = settings_indent + 2;
    if !settings_rest.is_empty() {
        // Inline form `settings: {}` / `settings: { ... }`: replace the
        // whole line with the block form, preserving the indentation.
        let indent = " ".repeat(settings_indent);
        let replacement = format!(
            "{indent}{section}:\n{}compose:\n{}  enabled: true",
            " ".repeat(child_indent),
            " ".repeat(child_indent)
        );
        return Some(TextEdit {
            range: Range {
                start: Position::new(settings_idx as u32, 0),
                end: Position::new(settings_idx as u32, utf16_len(settings_line)),
            },
            text: replacement,
        });
    }
    // Find the settings block end and a direct `compose:` child.
    let mut block_last = settings_idx;
    let mut compose_idx: Option<usize> = None;
    let mut i = settings_idx + 1;
    while i < line_count {
        let raw = lines[i];
        let trimmed = raw.trim_start();
        let indent = raw.len() - trimmed.len();
        if !trimmed.is_empty() && !trimmed.starts_with('#') && indent <= settings_indent {
            break;
        }
        if !trimmed.is_empty() && !trimmed.starts_with('#') {
            block_last = i;
            if indent > settings_indent
                && compose_idx.is_none()
                && trimmed
                    .split_once(':')
                    .is_some_and(|(k, _)| k.trim() == "compose")
            {
                compose_idx = Some(i);
            }
        }
        i += 1;
    }
    if let Some(ci) = compose_idx {
        let cline = lines[ci];
        let cindent = cline.len() - cline.trim_start().len();
        let trimmed = cline.trim_start();
        let rest = trimmed.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
        // `compose: enabled` is already enabled; scalar forms (`compose:
        // disabled`, `compose: {}`) are replaced with the explicit block.
        if !rest.is_empty() && !rest.starts_with("enabled") && !rest.starts_with("true") {
            let indent = " ".repeat(cindent);
            return Some(TextEdit {
                range: Range {
                    start: Position::new(ci as u32, 0),
                    end: Position::new(ci as u32, utf16_len(cline)),
                },
                text: format!("{indent}compose:\n{indent}  enabled: true"),
            });
        }
        if rest.starts_with("enabled") || rest.starts_with("true") {
            return None;
        }
        // Block form: locate a direct `enabled:` child or append one after
        // the compose block's last content line.
        let mut compose_last = ci;
        let mut enabled_idx: Option<usize> = None;
        let mut j = ci + 1;
        while j < line_count {
            let raw = lines[j];
            let trimmed = raw.trim_start();
            let indent = raw.len() - trimmed.len();
            if !trimmed.is_empty() && !trimmed.starts_with('#') && indent <= cindent {
                break;
            }
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                compose_last = j;
                if enabled_idx.is_none()
                    && trimmed
                        .split_once(':')
                        .is_some_and(|(k, _)| k.trim() == "enabled")
                {
                    enabled_idx = Some(j);
                }
            }
            j += 1;
        }
        if let Some(ei) = enabled_idx {
            let eline = lines[ei];
            let eindent = eline.len() - eline.trim_start().len();
            return Some(TextEdit {
                range: Range {
                    start: Position::new(ei as u32, 0),
                    end: Position::new(ei as u32, utf16_len(eline)),
                },
                text: format!("{}enabled: true", " ".repeat(eindent)),
            });
        }
        let addition = format!("{}enabled: true", " ".repeat(cindent + 2));
        return Some(insert_block_at_line(text, compose_last + 1, &addition));
    }
    let addition = format!(
        "{}compose:\n{}  enabled: true",
        " ".repeat(child_indent),
        " ".repeat(child_indent)
    );
    Some(insert_block_at_line(text, block_last + 1, &addition))
}

fn enable_compose_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let in_scoped_compose_context = |idx: usize| -> bool {
        let Some(line) = lines.get(idx) else {
            return false;
        };
        let trimmed = line.trim_start();
        if trimmed.contains("$compose") {
            return true;
        }
        let indent = line.len() - trimmed.len();
        if top_key(line) == Some("settings") || top_key(line) == Some("test-settings") {
            return true;
        }
        if trimmed.starts_with("compose:") {
            return true;
        }
        // Inside a `compose:` block under settings (e.g. version / enabled).
        let keys = crate::completion::key_path_at_indent(text, idx, indent);
        keys.iter().any(|k| k == "compose")
    };
    let lo = selection.start.line as usize;
    let hi = (selection.end.line as usize).min(lines.len().saturating_sub(1));
    if lo > hi || !(lo..=hi).any(in_scoped_compose_context) {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(edit) = compose_enable_edit(text) {
        out.push(CodeAction {
            title: "Enable Compose support".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(path.to_string(), vec![edit.clone()])],
            data: None,
        });
        // AmperEnableComposeInModuleQuickFix: module-level quickfix variant
        // (only on real module.yaml, not templates).
        if !is_template_path(path) {
            out.push(CodeAction {
                title: "Enable Compose in module".into(),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(path.to_string(), vec![edit])],
                data: None,
            });
        }
    }
    out
}

// ---- ⑯ Platform fixes (AddPlatformsToLibQuickFix / AddPlatformsToModuleFix) ----

/// Parsed shape of one module.yaml `product:` declaration.
#[derive(Default)]
struct ProductDoc {
    product_line: usize,
    /// Non-empty value written on the `product:` line (scalar shorthand or
    /// inline flow mapping).
    inline_value: Option<String>,
    /// Last non-empty content line of the product mapping (or product_line).
    block_last: usize,
    type_value: Option<String>,
    type_line: Option<usize>,
    platforms: Vec<String>,
    platforms_line: Option<usize>,
    platforms_has_key: bool,
    product_indent: usize,
}

fn parse_inline_platforms(s: &str) -> Vec<String> {
    let mut s = s.trim();
    if let Some(r) = s.strip_prefix('[') {
        s = r;
    }
    let s = s.split(']').next().unwrap_or(s);
    s.split(',')
        .map(|p| {
            p.trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

fn parse_product_doc(text: &str) -> Option<ProductDoc> {
    let lines: Vec<&str> = text.lines().collect();
    let pidx = lines.iter().position(|l| top_key(l) == Some("product"))?;
    let pline = lines[pidx];
    let pindent = pline.len() - pline.trim_start().len();
    let mut doc = ProductDoc {
        product_line: pidx,
        block_last: pidx,
        product_indent: pindent,
        ..Default::default()
    };
    let pval = pline.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
    let pval = crate::diagnostics_check::strip_comment(pval).trim();
    if !pval.is_empty() {
        doc.inline_value = Some(pval.to_string());
        if pval.starts_with('{') && pval.ends_with('}') {
            let inner = &pval[1..pval.len() - 1];
            for entry in inner.split(',') {
                if let Some((k, v)) = entry.split_once(':') {
                    let (k, v) = (k.trim(), v.trim());
                    if k == "type" {
                        doc.type_value = Some(v.trim_matches('"').trim_matches('\'').to_string());
                    } else if k == "platforms" {
                        doc.platforms_has_key = true;
                        doc.platforms = parse_inline_platforms(v);
                    }
                }
            }
        } else {
            doc.type_value = Some(pval.trim_matches('"').trim_matches('\'').to_string());
        }
        return Some(doc);
    }
    let mut i = pidx + 1;
    while i < lines.len() {
        let raw = lines[i];
        let trimmed = raw.trim_start();
        let indent = raw.len() - trimmed.len();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            i += 1;
            continue;
        }
        if indent <= pindent {
            break;
        }
        doc.block_last = i;
        let (key, value) = trimmed.split_once(':').unwrap_or((trimmed, ""));
        let key = key.trim();
        let value = crate::diagnostics_check::strip_comment(value).trim();
        if key == "type" && doc.type_line.is_none() {
            doc.type_line = Some(i);
            doc.type_value = Some(value.trim_matches('"').trim_matches('\'').to_string());
        } else if key == "platforms" && doc.platforms_line.is_none() {
            doc.platforms_line = Some(i);
            doc.platforms_has_key = true;
            if !value.is_empty() {
                doc.platforms = parse_inline_platforms(value);
            } else {
                // Block list items following `platforms:`.
                let mut j = i + 1;
                while j < lines.len() {
                    let r = lines[j];
                    let t = r.trim_start();
                    let ind = r.len() - t.len();
                    if t.is_empty() {
                        j += 1;
                        continue;
                    }
                    if ind <= indent || !t.starts_with('-') {
                        break;
                    }
                    let item = t.trim_start_matches('-').trim();
                    if !item.is_empty() {
                        doc.platforms
                            .push(item.trim_matches('"').trim_matches('\'').trim().to_string());
                    }
                    j += 1;
                }
            }
        }
        i += 1;
    }
    Some(doc)
}

fn is_kmp_lib_type(ty: &str) -> bool {
    ty == "kmp/lib" || ty == "lib"
}

/// `AddPlatformsToLibQuickFix`: title `quickfix.add.platforms.to.library` =
/// "Add platforms to library". Offered on the `kmp/lib` product declaration
/// when it has no non-empty `platforms` (paired with the
/// `product-platforms-missing` diagnostic). Official edit inserts/replaces
/// with the `platforms: [  ]` template.
fn add_platforms_to_lib_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) {
        return Vec::new();
    }
    let Some(doc) = parse_product_doc(text) else {
        return Vec::new();
    };
    let type_val = doc.type_value.as_deref().unwrap_or("");
    if !is_kmp_lib_type(type_val) || !doc.platforms.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let lo = selection.start.line as usize;
    let hi = selection.end.line as usize;
    let relevant = [Some(doc.product_line), doc.type_line, doc.platforms_line]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    if !relevant.iter().any(|l| *l >= lo && *l <= hi) {
        return Vec::new();
    }
    let indent = " ".repeat(doc.product_indent);
    let child_indent = " ".repeat(doc.product_indent + 2);
    let edit = if doc.inline_value.is_some() {
        let line = lines[doc.product_line];
        TextEdit {
            range: Range {
                start: Position::new(doc.product_line as u32, 0),
                end: Position::new(doc.product_line as u32, utf16_len(line)),
            },
            text: format!(
                "{indent}product:\n{child_indent}type: {type_val}\n{child_indent}platforms: [  ]"
            ),
        }
    } else if let Some(pl) = doc.platforms_line {
        // Replace an empty inline/platforms declaration (and any block list
        // items under it) with the template `platforms: [  ]`.
        let mut end = pl;
        let value = lines[pl]
            .split_once(':')
            .map(|(_, v)| crate::diagnostics_check::strip_comment(v).trim())
            .unwrap_or("");
        if value.is_empty() {
            let pl_indent = lines[pl].len() - lines[pl].trim_start().len();
            let mut j = pl + 1;
            while j < lines.len() {
                let t = lines[j].trim_start();
                let ind = lines[j].len() - t.len();
                if t.is_empty() {
                    j += 1;
                    continue;
                }
                if ind > pl_indent && t.starts_with('-') {
                    end = j;
                    j += 1;
                } else {
                    break;
                }
            }
        }
        let pl_indent = lines[pl].len() - lines[pl].trim_start().len();
        TextEdit {
            range: Range {
                start: Position::new(pl as u32, 0),
                end: Position::new(end as u32, utf16_len(lines[end])),
            },
            text: format!("{}platforms: [  ]", " ".repeat(pl_indent)),
        }
    } else {
        let addition = format!("{child_indent}platforms: [  ]");
        insert_block_at_line(text, doc.block_last + 1, &addition)
    };
    vec![CodeAction {
        title: "Add platforms to library".into(),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(path.to_string(), vec![edit])],
        data: None,
    }]
}

/// Platforms of the current module: explicit `product.platforms`, or the
/// platform prefix of a scalar product (`android/app` -> `android`).
fn product_platforms(doc: &ProductDoc) -> Vec<String> {
    if !doc.platforms.is_empty() {
        return doc.platforms.clone();
    }
    if let Some(v) = &doc.inline_value
        && !v.starts_with('{')
        && let Some((pfx, _)) = v.split_once('/')
        && pfx != "kmp"
    {
        return vec![pfx.to_string()];
    }
    Vec::new()
}

/// Resolve a local module reference (`//dir` project-relative or
/// `./`/`../` doc-relative) against `doc_path` to `<module-dir>/module.yaml`.
fn resolve_module_ref(doc_path: &str, root: &str, reference: &str) -> Option<(String, String)> {
    let doc_dir = std::path::Path::new(doc_path)
        .parent()?
        .to_string_lossy()
        .replace('\\', "/");
    let abs_dir = if let Some(rel) = reference.strip_prefix("//") {
        let rel = rel.trim_matches('/');
        if rel.is_empty() {
            root.trim_end_matches('/').to_string()
        } else {
            format!("{}/{}", root.trim_end_matches('/'), rel)
        }
    } else if reference.starts_with("./") || reference.starts_with("../") {
        let mut parts: Vec<&str> = doc_dir.split('/').filter(|s| !s.is_empty()).collect();
        for seg in reference.split('/') {
            match seg {
                "." | "" => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        let prefix = if doc_dir.starts_with('/') { "/" } else { "" };
        format!("{prefix}{}", parts.join("/"))
    } else {
        return None;
    };
    let name = abs_dir
        .rsplit('/')
        .find(|s| !s.is_empty())
        .unwrap_or("module")
        .to_string();
    Some((format!("{abs_dir}/module.yaml"), name))
}

/// `AddPlatformsToModuleFix`: title `quickfix.add.platforms.to.module` =
/// "Add platforms {0} to {1}" (set of unsupported platform pretty names,
/// target module name). Official ModuleDependencyPlatformsQuickFixFactory
/// offers it when the dependency module is `kmp/lib`; the edit adds the
/// missing platform values to that module's `product.platforms`.
fn add_platforms_to_module_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) {
        return Vec::new();
    }
    let mut root: Option<String> = None;
    let lines: Vec<&str> = text.lines().collect();
    let lo = selection.start.line as usize;
    let hi = (selection.end.line as usize).min(lines.len().saturating_sub(1));
    if lo > hi || lines.is_empty() {
        return Vec::new();
    }
    let current = parse_product_doc(text);
    let current_platforms = current.as_ref().map(product_platforms).unwrap_or_default();
    if current_platforms.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<String> = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key.to_string());
            continue;
        }
        if i < lo || i > hi {
            continue;
        }
        let in_deps = current_top.as_deref().is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        });
        if !in_deps {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(str::trim) else {
            continue;
        };
        let Some(reference) = item
            .split(|c: char| c.is_whitespace() || c == ':')
            .next()
            .filter(|r| r.starts_with("//") || r.starts_with("./") || r.starts_with("../"))
        else {
            continue;
        };
        let root = root.get_or_insert_with(|| find_project_root(path));
        let Some((dep_path, module_name)) = resolve_module_ref(path, root.as_str(), reference)
        else {
            continue;
        };
        let Some(dep_text) = read_doc_text(&dep_path) else {
            continue;
        };
        let Some(dep_doc) = parse_product_doc(&dep_text) else {
            continue;
        };
        if dep_doc.type_value.as_deref() != Some("kmp/lib") {
            continue;
        }
        let dep_platforms = dep_doc.platforms.clone();
        let mut missing: Vec<String> = Vec::new();
        for p in &current_platforms {
            if p.is_empty() || dep_platforms.contains(p) {
                continue;
            }
            // Official isAllowedJvmDependencyForAndroid: android depending on
            // a jvm-only module is allowed.
            if p == "android" && dep_platforms.iter().any(|d| d == "jvm") {
                continue;
            }
            if !missing.contains(p) {
                missing.push(p.clone());
            }
        }
        if missing.is_empty() {
            continue;
        }
        let Some(edit) = add_platforms_to_dep_edit(&dep_text, &dep_doc, &missing) else {
            continue;
        };
        out.push(CodeAction {
            title: format!("Add platforms [{}] to {}", missing.join(", "), module_name),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(dep_path, vec![edit])],
            data: None,
        });
    }
    out
}

fn add_platforms_to_dep_edit(
    dep_text: &str,
    doc: &ProductDoc,
    missing: &[String],
) -> Option<TextEdit> {
    let lines: Vec<&str> = dep_text.lines().collect();
    let indent = " ".repeat(doc.product_indent);
    let child_indent = " ".repeat(doc.product_indent + 2);
    if doc.inline_value.is_some() {
        let line = *lines.get(doc.product_line)?;
        return Some(TextEdit {
            range: Range {
                start: Position::new(doc.product_line as u32, 0),
                end: Position::new(doc.product_line as u32, utf16_len(line)),
            },
            text: format!(
                "{indent}product:\n{child_indent}type: kmp/lib\n{child_indent}platforms: [{}]",
                missing.join(", ")
            ),
        });
    }
    if let Some(pl) = doc.platforms_line {
        let line = *lines.get(pl)?;
        let pl_indent = line.len() - line.trim_start().len();
        let value = line
            .split_once(':')
            .map(|(_, v)| crate::diagnostics_check::strip_comment(v).trim())
            .unwrap_or("");
        if value.starts_with('[') || (value.is_empty() && doc.platforms.is_empty()) {
            // Inline list (or blank with no block items): replace with inline
            // list of existing + missing.
            let mut all = doc.platforms.clone();
            for m in missing {
                if !all.contains(m) {
                    all.push(m.clone());
                }
            }
            return Some(TextEdit {
                range: Range {
                    start: Position::new(pl as u32, 0),
                    end: Position::new(pl as u32, utf16_len(line)),
                },
                text: format!("{}platforms: [{}]", " ".repeat(pl_indent), all.join(", ")),
            });
        }
        // Block list form (`platforms:` + `- item` lines): append items after
        // the last list item.
        let mut last_item = pl;
        let mut k = pl + 1;
        while k < lines.len() {
            let t = lines[k].trim_start();
            let ind = lines[k].len() - t.len();
            if t.is_empty() {
                k += 1;
                continue;
            }
            if ind > pl_indent && t.starts_with('-') {
                last_item = k;
                k += 1;
            } else {
                break;
            }
        }
        let item_indent = " ".repeat(pl_indent + 2);
        let addition: Vec<String> = missing
            .iter()
            .map(|m| format!("{item_indent}- {m}"))
            .collect();
        return Some(insert_block_at_line(
            dep_text,
            last_item + 1,
            &addition.join("\n"),
        ));
    }
    let addition = format!("{child_indent}platforms: [{}]", missing.join(", "));
    Some(insert_block_at_line(
        dep_text,
        doc.block_last + 1,
        &addition,
    ))
}

/// ---- ⑰ SetEmptyObjectFix ----

/// Blank scalar value on `line` (after `key:`): returns the byte index of a
/// trailing comment's `#` when present. Only lines whose value is empty
/// (optionally a comment) qualify; quoted/quoted-empty (`key: ""`) does not.
fn blank_object_value_comment(line: &str) -> Option<Option<usize>> {
    let colon = line.find(':')?;
    let rest = &line[colon + 1..];
    let trimmed = rest.trim_start();
    if trimmed.is_empty() {
        return Some(None);
    }
    if let Some(h) = trimmed.find('#') {
        if trimmed[..h].trim().is_empty() {
            let byte = colon + 1 + (rest.len() - trimmed.len()) + h;
            return Some(Some(byte));
        }
    }
    None
}

fn is_schema_object_key(file: SchemaFile, text: &str, line_idx: usize, key: &str) -> bool {
    let indent = text
        .lines()
        .nth(line_idx)
        .map(|l| l.len() - l.trim_start().len())
        .unwrap_or(0);
    let parent = crate::completion::normalize_schema_path(&crate::completion::key_path_at_indent(
        text, line_idx, indent,
    ));
    let bare = key.split('@').next().unwrap_or(key);
    match file {
        SchemaFile::Module => {
            let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
            schema_data::entries_at(&refs)
                .into_iter()
                .find(|e| e.name == bare)
                .is_some_and(|e| matches!(e.kind, schema_data::Kind::Object))
        }
        SchemaFile::Project => {
            if !parent.is_empty() {
                return false;
            }
            schema_data::top_keys(SchemaFile::Project)
                .into_iter()
                .find(|e| e.name == bare)
                .is_some_and(|e| matches!(e.kind, schema_data::Kind::Object))
        }
    }
}

/// Official MissingValueQuickFixFactory.SetEmptyObjectFix: title
/// `quickfix.set.empty.object.name` = "Set empty object as value"; replaces
/// the blank value of a key expecting an object with `{ }`. Offered on blank
/// `key:` lines whose schema node is an ObjectType and that have no nested
/// block content.
fn set_empty_object_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let Some(file) = file_kind(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let lo = selection.start.line as usize;
    let hi = (selection.end.line as usize).min(lines.len().saturating_sub(1));
    if lo > hi || lines.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in lo..=hi {
        let line = lines[i];
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let key = trimmed[..colon].trim();
        if key.is_empty() {
            continue;
        }
        let Some(comment) = blank_object_value_comment(line) else {
            continue;
        };
        // Block content below (`key:` followed by indented lines) means the
        // value is a mapping, not missing.
        let indent = line.len() - trimmed.len();
        let mut has_block = false;
        for next in &lines[i + 1..] {
            let t = next.trim_start();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let ni = next.len() - t.len();
            if ni > indent {
                has_block = true;
            }
            break;
        }
        if has_block {
            continue;
        }
        if !is_schema_object_key(file, text, i, key) {
            continue;
        }
        let colon_byte = line.find(':').unwrap();
        let before = &line[..=colon_byte];
        let tail = match comment {
            Some(h) => &line[h..],
            None => "",
        };
        let replacement = if tail.is_empty() {
            format!("{before} {{ }}")
        } else {
            format!("{before} {{ }} {tail}")
        };
        out.push(CodeAction {
            title: "Set empty object as value".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(i as u32, 0),
                        end: Position::new(i as u32, utf16_len(line)),
                    },
                    text: replacement,
                }],
            )],
            data: None,
        });
    }
    out
}

/// Insert an (already indented) block at the start of `line_idx`, or append
/// it after EOF with newline normalization when `line_idx` is past the last
/// line.
fn insert_block_at_line(text: &str, line_idx: usize, block: &str) -> TextEdit {
    let line_count = text.lines().count();
    if line_idx >= line_count {
        return eof_block_edit(text, block);
    }
    TextEdit {
        range: Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, 0),
        },
        text: format!("{block}\n"),
    }
}

/// Append `block` at the end of the document, adding a separating newline if
/// the text does not already end with one.
fn eof_block_edit(text: &str, block: &str) -> TextEdit {
    if !text.is_empty() && !text.ends_with('\n') {
        let lines = text.lines().count();
        let last_line = text.lines().last().unwrap_or("");
        let pos = Position::new(lines.saturating_sub(1) as u32, utf16_len(last_line));
        TextEdit {
            range: Range {
                start: pos,
                end: pos,
            },
            text: format!("\n{block}\n"),
        }
    } else {
        let line = text.lines().count() as u32;
        let pos = Position::new(line, 0);
        TextEdit {
            range: Range {
                start: pos,
                end: pos,
            },
            text: format!("{block}\n"),
        }
    }
}

// ---- 批次 E（P2）quick fix 扩展 ----
//
// 官方证据（_ref_official-plugin/decompiled 反编译类 + AmperBundle.properties
// 原文标题，逐键核实）：
// - AbstractRemoveListElementFix 族：invoke = 删光标列表元素；唯一元素时
//   连 `modules` 键整段删。标题：RemoveExplicitRootModuleReferenceFix =
//   "Remove explicit root module reference"、RemoveGlobFix = "Remove glob
//   not matching any modules"、RemoveModuleReferenceFix = "Remove
//   unresolved module"。
// - SortProjectModuleListFix = "Sort project modules list"：modules 列表按
//   unquote 后元素文本排序（官方 block/flow 双形态；本插件只处理 block）。
// - RemoveRedundantSettingFix = "Remove redundant setting": NOT replicated.
//   The official fix binds to FrontendDiagnosticId.UselessSetting, emitted by
//   the frontend only; no verifiable local trigger exists (upstream frontend
//   source for that diagnostic is unavailable), so per the no-guess red line
//   the plugin offers no such action.
// - FixModulePath = "Fix module path"（UnresolvedModuleDependency 的
//   possibleCorrectPathString）：无解析模型 → project.yaml modules 词表 +
//   编辑距离（≤2）最近候选近似（终裁 §3.3.2 #37 同口径）。
// - MoveDependencyUnderContext(WithChoice) = "Move dependency to ''{0}''"：
//   依赖项移入 dependencies@alias / test-dependencies 段。无选择弹窗 API →
//   每个目标上下文各给一个 action（终裁 §2 表 #11 注明的「勉强可做」偏差；
//   DependencyIsNotMultiplatform / PlatformsAreNotSupported 两工厂的
//   可行切片同为 move-under-context，平台目标由既有 alias 段承载）。
// - EnablePluginFix = "Enable plugin ''{0}'' in the current module"：配置块
//   补 `enabled: true`（EnableConfiguredPluginFixFactory 与之配对）。
// - PublishingSettingsMissingInDependenciesQuickFixFactory：
//   DisablePublishingInModuleFix = "Disable publishing in the current
//   module"；EnablePublishingInDependencyFix = "Enable publishing for
//   module ''{0}''"（多文件编辑）。
// - RegisterModuleFix / CreateProjectFileWithModule 共用
//   inspections.module.not.in.project.add.fix = "Add Kotlin module to
//   project"：前者 code-actions 追加进既有 project.yaml；后者经
//   file-actions Create 新建（终裁 §2 表 #8）。
// - InlineAllUsagesAndKeepTemplate / …RemoveTemplate =
//   "Inline all usages ({0}) and keep/remove the template"：全部引用模块
//   整模板内联；remove 变体经 file-actions Delete 删模板文件（终裁
//   §2 表 #13）。偏差：官方语义是引用项原位替换为内容，文本模型下 =
//   删 apply 项 + 段内容按既有 ⑬ 合并规则追加；键冲突段沿用放弃规则。
// - RenameTemplateFileFix = "Rename template file"（adjustName 补
//   .module-template 后缀）：经 file-actions Rename 改名并同步本文件
//   apply 引用（终裁 §2 表 #12；其余引用模块的同步靠既有 ⑭
//   FixTemplateReferenceFix 兜底）。
// - CreateModuleFix = "Create module"：file-actions Create module.yaml
//   骨架 + 登记 project.yaml。偏差：官方 choosePlatformsForNewModule 弹
//   平台清单，listing 预算内不弹窗 → 骨架固定 `product: jvm/lib`；官方
//   另建空 src/ test/ 目录，SDK 无空目录操作（终裁 §2 表 #9）→ 不建。

use openidea_plugin::file_actions::{FileAction, FileOperation};

/// 自 doc 目录向上找最近的 `project.yaml`（路径 + 文本）。Walk is bounded
/// by the host project root (from `host::project_of`, zero reads), so it only
/// probes the module's own ancestors up to the open project.
fn project_yaml_doc(doc_path: &str) -> Option<(String, String, String)> {
    let active = CALL_READ_CACHE.with(|c| c.borrow().depth > 0);
    if active
        && let Some(hit) = CALL_READ_CACHE.with(|c| c.borrow().project_docs.get(doc_path).cloned())
    {
        return hit;
    }
    let host_root = host_project_root(doc_path);
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    let mut result = None;
    while let Some(d) = dir {
        let d_str = d.to_string_lossy().replace('\\', "/");
        let p = d.join("project.yaml").to_string_lossy().replace('\\', "/");
        if let Some(text) = read_doc_text(&p) {
            result = Some((d_str, p, text));
            break;
        }
        if reached_host_root(&normalize_root_path(&d_str), &host_root) {
            break;
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    if active {
        CALL_READ_CACHE.with(|c| {
            c.borrow_mut()
                .project_docs
                .insert(doc_path.to_string(), result.clone())
        });
    }
    result
}

/// project.yaml `modules` 列表条目（unquote、剥注释、保序）。
fn project_modules_entries(py_text: &str) -> Vec<String> {
    let mut current_top: Option<&str> = None;
    let mut out = Vec::new();
    for line in py_text.lines() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        if current_top != Some("modules") {
            continue;
        }
        let Some(entry) = line.trim_start().strip_prefix("- ").map(|s| {
            crate::diagnostics_check::strip_comment(s)
                .trim()
                .trim_matches('"')
        }) else {
            continue;
        };
        if !entry.is_empty() {
            out.push(entry.to_string());
        }
    }
    out
}

/// `a/b/../c` → `a/c`（纯词法规范化，不碰磁盘）。
fn normalize_rel(p: &str) -> String {
    let mut segs: Vec<&str> = Vec::new();
    for seg in p.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                segs.pop();
            }
            s => segs.push(s),
        }
    }
    segs.join("/")
}

/// 模块依赖引用项（`//x` / `../x`）→ 被引用模块的 `module.yaml` 绝对路径。
/// 坐标 / `$catalog` 引用返回 None。
fn module_dep_target_path(doc_path: &str, item: &str) -> Option<String> {
    let item = crate::diagnostics_check::strip_comment(item)
        .trim()
        .trim_matches('"');
    if item.is_empty() || item.starts_with('$') || item.contains(':') || item.contains('*') {
        return None;
    }
    if let Some(rel) = item.strip_prefix("//") {
        let rel = rel.trim_matches('/');
        if rel.is_empty() {
            return None;
        }
        let (root, _, _) = project_yaml_doc(doc_path)?;
        return Some(format!("{root}/{rel}/module.yaml"));
    }
    if item.starts_with('.') {
        let dir = std::path::Path::new(doc_path)
            .parent()?
            .to_string_lossy()
            .replace('\\', "/");
        let joined = normalize_rel(&format!("{dir}/{item}"));
        if joined.is_empty() {
            return None;
        }
        return Some(format!("{joined}/module.yaml"));
    }
    None
}

/// `publishing` 段状态（单趟扫描）。
enum PublishingState {
    /// 无段。
    Missing,
    /// 有段但无 `enabled` 键（段头行下标）。
    MissingEnabled(usize),
    /// 有 `enabled` 键（行下标，值）。
    Enabled(usize, bool),
}

fn publishing_state(text: &str) -> PublishingState {
    let lines: Vec<&str> = text.lines().collect();
    let Some(ki) = lines.iter().position(|l| top_key(l) == Some("publishing")) else {
        return PublishingState::Missing;
    };
    let Some((_, seg_end)) = top_section_span(&lines, ki) else {
        return PublishingState::MissingEnabled(ki);
    };
    for (j, line) in lines.iter().enumerate().skip(ki + 1).take(seg_end - ki - 1) {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("enabled:") {
            return PublishingState::Enabled(j, rest.trim() == "true");
        }
    }
    PublishingState::MissingEnabled(ki)
}

/// ⑮ 官方 AbstractRemoveListElementFix 族：project.yaml `modules` 条目删除。
/// 条目形态决定标题（`//` 根引用 / glob / 未解析模块引用）；唯一元素时
/// 连 `modules` 键整段删（官方 AbstractRemoveListElementFix 语义）。
fn module_list_removal_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Project)) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(ki) = lines.iter().position(|l| top_key(l) == Some("modules")) else {
        return Vec::new();
    };
    let Some((_, seg_end)) = top_section_span(&lines, ki) else {
        return Vec::new();
    };
    // 段内元素块（首行下标、块行数）。
    let mut items: Vec<(usize, usize)> = Vec::new();
    let mut j = ki + 1;
    while j < seg_end {
        match list_item_span(&lines, j) {
            Some((istart, iend, _)) => {
                items.push((istart, iend));
                j = iend;
            }
            None => j += 1,
        }
    }
    let mut out = Vec::new();
    for (istart, iend) in &items {
        let idx = *istart as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        let entry = lines[*istart]
            .trim_start()
            .strip_prefix("- ")
            .map(|s| {
                crate::diagnostics_check::strip_comment(s)
                    .trim()
                    .trim_matches('"')
            })
            .unwrap_or("");
        if entry.is_empty() {
            continue;
        }
        let title = if entry.starts_with("//") {
            "Remove explicit root module reference"
        } else if entry.contains('*') || entry.contains('?') {
            "Remove glob not matching any modules"
        } else {
            "Remove unresolved module"
        };
        // 官方：唯一元素 → 连键整段删。
        let (del_start, del_end) = if items.len() == 1 {
            (ki, seg_end)
        } else {
            (*istart, *iend)
        };
        let end_pos = if del_end < lines.len() {
            Position::new(del_end as u32, 0)
        } else {
            Position::new(lines.len() as u32, 0)
        };
        out.push(CodeAction {
            title: title.to_string(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(del_start as u32, 0),
                        end: end_pos,
                    },
                    text: String::new(),
                }],
            )],
            data: None,
        });
    }
    out
}

/// ⑯ 官方 SortProjectModuleListFix：modules 块列表按 unquote 元素文本排序。
fn sort_project_modules_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Project)) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(ki) = lines.iter().position(|l| top_key(l) == Some("modules")) else {
        return Vec::new();
    };
    let Some((_, seg_end)) = top_section_span(&lines, ki) else {
        return Vec::new();
    };
    // 光标须落在 modules 段内（官方要求光标在序列上）。
    let sel_lo = selection.start.line as usize;
    let sel_hi = selection.end.line as usize;
    if (sel_lo < ki || sel_lo > seg_end.saturating_sub(1)) && (sel_hi < ki || sel_lo >= seg_end) {
        return Vec::new();
    }
    let mut items: Vec<(usize, usize, String)> = Vec::new();
    let mut j = ki + 1;
    while j < seg_end {
        match list_item_span(&lines, j) {
            Some((istart, iend, _)) => {
                let entry = lines[istart]
                    .trim_start()
                    .strip_prefix("- ")
                    .map(|s| {
                        crate::diagnostics_check::strip_comment(s)
                            .trim()
                            .trim_matches('"')
                    })
                    .unwrap_or("")
                    .to_string();
                items.push((istart, iend, entry));
                j = iend;
            }
            None => j += 1,
        }
    }
    if items.len() < 2 {
        return Vec::new();
    }
    let keys: Vec<&str> = items.iter().map(|(_, _, e)| e.as_str()).collect();
    let mut sorted_keys = keys.clone();
    sorted_keys.sort();
    if keys == sorted_keys {
        return Vec::new(); // 已排序：官方不动文本
    }
    let mut sorted = items.clone();
    sorted.sort_by(|a, b| a.2.cmp(&b.2));
    let first_indent = lines[items[0].0].len() - lines[items[0].0].trim_start().len();
    let mut body = String::new();
    for (k, (istart, iend, _)) in sorted.iter().enumerate() {
        let block: Vec<String> = lines[*istart..*iend]
            .iter()
            .map(|s| s.to_string())
            .collect();
        if k > 0 {
            body.push('\n');
        }
        body.push_str(&reindent(&block, first_indent, first_indent));
    }
    let end_pos = if seg_end < lines.len() {
        Position::new(seg_end as u32, 0)
    } else {
        Position::new(lines.len() as u32, 0)
    };
    vec![CodeAction {
        title: "Sort project modules list".into(),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(
            path.to_string(),
            vec![TextEdit {
                range: Range {
                    start: Position::new(items[0].0 as u32, 0),
                    end: end_pos,
                },
                text: body,
            }],
        )],
        data: None,
    }]
}

/// ⑱ 官方 FixModulePath：光标模块依赖引用 → project.yaml modules 词表中
/// 编辑距离最近的候选（≤2，等值不给）。
fn fix_module_path_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let norm = |s: &str| {
        s.trim()
            .trim_matches('"')
            .trim_start_matches("//")
            .trim_matches('/')
            .trim_start_matches(['.', '/'])
            .to_string()
    };
    if !selection_has_dep_item(text, selection, |item| {
        let n = norm(item);
        !n.is_empty() && !n.starts_with('$') && !n.contains(':')
    }) {
        return Vec::new();
    }
    let Some((root, _, py_text)) = project_yaml_doc(path) else {
        return Vec::new();
    };
    let cands = project_modules_entries(&py_text);
    if cands.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut current_top: Option<&str> = None;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let Some((start_col, end_col, item)) = dep_item_span(line) else {
            continue;
        };
        let inorm = norm(item);
        if inorm.is_empty() || inorm.starts_with('$') || inorm.contains(':') {
            continue; // $catalog/$libs 引用与坐标不是模块路径
        }
        // 最近候选：距离 > 0（等值说明没坏）且 ≤ 阈值。
        let best = cands
            .iter()
            .filter_map(|c| {
                let d = edit_distance(&norm(c), &inorm);
                (d > 0 && d <= MAX_EDIT_DISTANCE).then_some((d, c))
            })
            .min_by_key(|(d, _)| *d);
        let Some((_, cand)) = best else {
            continue;
        };
        let cnorm = norm(cand);
        let replacement = if item.trim().trim_matches('"').starts_with("//") {
            format!("//{cnorm}")
        } else {
            // 相对形态：doc 目录相对项目根的深度补 `../`。
            let dir = std::path::Path::new(path)
                .parent()
                .map(|p| normalize_rel(&p.to_string_lossy().replace('\\', "/")))
                .unwrap_or_default();
            let depth = if dir.is_empty() || dir == norm(&root) {
                0
            } else {
                dir.strip_prefix(&norm(&root))
                    .unwrap_or("")
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .count()
            };
            format!("{}{}", "../".repeat(depth), cnorm)
        };
        out.push(CodeAction {
            title: "Fix module path".into(),
            kind: Some("quickfix".into()),
            preferred: true,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: replacement,
                }],
            )],
            data: None,
        });
    }
    out
}

/// ⑲ 官方 MoveDependencyUnderContext(WithChoice)：依赖项移入其他
/// dependencies/test-dependencies(-@alias) 段；每目标一个 action（选择弹窗偏差）。
fn move_dependency_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    // 依赖段键表（保序去重）。
    let mut dep_keys: Vec<String> = Vec::new();
    for line in &lines {
        if let Some(k) = top_key(line)
            && (DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@"))
            && !dep_keys.iter().any(|x| x == k)
        {
            dep_keys.push(k.to_string());
        }
    }
    let mut out = Vec::new();
    for i in selection.start.line..=selection.end.line.min((lines.len().max(1) - 1) as u32) {
        let idx = i as usize;
        let Some((si, ei)) = section_containing(&lines, idx) else {
            continue;
        };
        let Some(cur_key) = top_key(lines[si]) else {
            continue;
        };
        if !(DEP_LIST_KEYS.contains(&cur_key)
            || cur_key.starts_with("dependencies@")
            || cur_key.starts_with("test-dependencies@"))
        {
            continue;
        }
        let Some((istart, iend, _items)) = list_item_span(&lines, idx) else {
            continue;
        };
        let iend = iend.min(ei);
        let plain_items: Vec<String> = lines[istart..iend].iter().map(|s| s.to_string()).collect();
        // 目标：其他既有依赖段（官方目标来自诊断给定的上下文/别名；无
        // 诊断通道时不凭空造 `test-dependencies` 段，避免每个依赖项常驻
        // 一条移动动作）。
        let mut targets = dep_keys.clone();
        targets.retain(|k| k != cur_key);
        for target in &targets {
            // 既有段 → append_items_to_section 一定可合并；None 保守放弃。
            let Some(append) = append_items_to_section(text, target, &plain_items) else {
                continue;
            };
            let del_end = if iend < lines.len() {
                Position::new(iend as u32, 0)
            } else {
                Position::new(lines.len() as u32, 0)
            };
            out.push(CodeAction {
                title: format!("Move dependency to '{target}'"),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    path.to_string(),
                    vec![
                        TextEdit {
                            range: Range {
                                start: Position::new(istart as u32, 0),
                                end: del_end,
                            },
                            text: String::new(),
                        },
                        append,
                    ],
                )],
                data: None,
            });
        }
    }
    out
}

/// ⑳ 官方 EnablePluginFix：plugins 段内已配置（映射形态）但缺 `enabled`
/// 键的插件块 → 补 `enabled: true`。
fn enable_plugin_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(ki) = lines.iter().position(|l| top_key(l) == Some("plugins")) else {
        return Vec::new();
    };
    let Some((_, seg_end)) = top_section_span(&lines, ki) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut j = ki + 1;
    while j < seg_end {
        let Some((istart, iend, _)) = list_item_span(&lines, j) else {
            j += 1;
            continue;
        };
        let iend = iend.min(seg_end);
        let first = lines[istart];
        let indent = first.len() - first.trim_start().len();
        let after_dash = first.trim_start().strip_prefix("- ").unwrap_or("").trim();
        let configured = iend > istart + 1 || after_dash.contains(':');
        let idx = istart as u32;
        let in_range = idx >= selection.start.line && idx <= selection.end.line;
        let id = lines[istart..iend]
            .iter()
            .enumerate()
            .filter_map(|(k, l)| {
                let mut t = l.trim_start();
                if k == 0 {
                    t = t.strip_prefix("- ").unwrap_or(t);
                }
                t.strip_prefix("id:").map(|v| {
                    crate::diagnostics_check::strip_comment(v)
                        .trim()
                        .trim_matches('"')
                        .to_string()
                })
            })
            .find(|s| !s.is_empty())
            .or_else(|| {
                (!after_dash.contains(':')).then(|| after_dash.trim_matches('"').to_string())
            });
        let Some(id) = id.filter(|s| !s.is_empty()) else {
            j = iend.max(j + 1);
            continue;
        };
        if in_range && configured {
            let has_enabled = lines[istart..iend]
                .iter()
                .any(|l| l.trim_start().starts_with("enabled:"));
            if !has_enabled {
                // 子键缩进：块内续行的缩进，退化取首项 + 2。
                let child_indent = lines
                    .get(istart + 1)
                    .map(|l| l.len() - l.trim_start().len())
                    .filter(|_| iend > istart + 1)
                    .unwrap_or(indent + 2);
                let at = Position::new(idx, utf16_len(first));
                out.push(CodeAction {
                    title: format!("Enable plugin '{id}' in the current module"),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        path.to_string(),
                        vec![TextEdit {
                            range: Range { start: at, end: at },
                            text: format!("\n{}enabled: true", " ".repeat(child_indent)),
                        }],
                    )],
                    data: None,
                });
            }
        }
        j = iend.max(j + 1);
    }
    out
}

/// ㉑ 官方 PublishingSettingsMissingInDependenciesQuickFixFactory 两修复：
/// 当前模块关发布 + 被依赖模块开发布（多文件编辑）。
fn publishing_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let mut out = Vec::new();
    // DisablePublishingInModuleFix。官方由 PublishingSettingsMissingInDependency
    // 诊断触发；无诊断通道 → 门控：文档已有 `publishing:` 段（改值/补键
    // 有意义），或光标在模块依赖项上（官方双修复的成对场景）。空文档上
    // 常驻会给每个 module.yaml 加一条无关动作，不给。
    let lines0: Vec<&str> = text.lines().collect();
    // 光标须在依赖段内的模块引用项上（官方双修复的成对场景；apply 段的
    // `//path` 模板引用不是依赖，排除）。
    let mut current_top0: Option<&str> = None;
    let mut sel_on_dep = false;
    for (l, ln) in lines0.iter().enumerate() {
        if let Some(k) = top_key(ln) {
            current_top0 = Some(k);
        }
        if (l as u32) < selection.start.line || (l as u32) > selection.end.line {
            continue;
        }
        if current_top0.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) && let Some((_, _, item)) = dep_item_span(ln)
        {
            let it = item.trim().trim_matches('"');
            if it.starts_with("//") || it.starts_with("..") {
                sel_on_dep = true;
            }
        }
    }
    let has_publishing = lines0.iter().any(|l| top_key(l) == Some("publishing"));
    if has_publishing || sel_on_dep {
        match publishing_state(text) {
            PublishingState::Enabled(j, true) => {
                let line = text.lines().nth(j).unwrap_or("");
                let indent = " ".repeat(line.len() - line.trim_start().len());
                out.push(CodeAction {
                    title: "Disable publishing in the current module".into(),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        path.to_string(),
                        vec![TextEdit {
                            range: Range {
                                start: Position::new(j as u32, 0),
                                end: Position::new(j as u32, utf16_len(line)),
                            },
                            text: format!("{indent}enabled: false"),
                        }],
                    )],
                    data: None,
                });
            }
            PublishingState::Enabled(_, false) => {}
            PublishingState::MissingEnabled(ki) => {
                let line = text.lines().nth(ki).unwrap_or("");
                let at = Position::new(ki as u32, utf16_len(line));
                out.push(CodeAction {
                    title: "Disable publishing in the current module".into(),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        path.to_string(),
                        vec![TextEdit {
                            range: Range { start: at, end: at },
                            text: "\n  enabled: false".into(),
                        }],
                    )],
                    data: None,
                });
            }
            PublishingState::Missing => {
                out.push(CodeAction {
                    title: "Disable publishing in the current module".into(),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        path.to_string(),
                        vec![eof_append_edit(text, "publishing:\n  enabled: false")],
                    )],
                    data: None,
                });
            }
        }
    }
    // EnablePublishingInDependencyFix：光标模块依赖引用 → 被引用模块
    // module.yaml 开发布（读得到才给）。
    let lines: Vec<&str> = text.lines().collect();
    for i in selection.start.line..=selection.end.line.min((lines.len().max(1) - 1) as u32) {
        let idx = i as usize;
        let Some((_, _, item)) = lines.get(idx).and_then(|l| dep_item_span(l)) else {
            continue;
        };
        let Some(tpath) = module_dep_target_path(path, item) else {
            continue;
        };
        let Some(ttext) = read_doc_text(&tpath) else {
            continue;
        };
        let name = tpath.rsplit(['/', '\\']).nth(1).unwrap_or(item).to_string();
        let edit = match publishing_state(&ttext) {
            PublishingState::Enabled(j, false) => {
                let line = ttext.lines().nth(j).unwrap_or("");
                let indent = " ".repeat(line.len() - line.trim_start().len());
                Some(TextEdit {
                    range: Range {
                        start: Position::new(j as u32, 0),
                        end: Position::new(j as u32, utf16_len(line)),
                    },
                    text: format!("{indent}enabled: true"),
                })
            }
            PublishingState::MissingEnabled(ki) => {
                let line = ttext.lines().nth(ki).unwrap_or("");
                let at = Position::new(ki as u32, utf16_len(line));
                Some(TextEdit {
                    range: Range { start: at, end: at },
                    text: "\n  enabled: true".into(),
                })
            }
            PublishingState::Missing => Some(append_section_to_eof(
                &ttext,
                "publishing",
                &["  enabled: true".to_string()],
            )),
            PublishingState::Enabled(_, true) => None,
        };
        let Some(edit) = edit else {
            continue;
        };
        out.push(CodeAction {
            title: format!("Enable publishing for module '{name}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(tpath, vec![edit])],
            data: None,
        });
    }
    out
}

/// ㉒ 官方 RegisterModuleFix：module.yaml 未登记进 project.yaml →
/// 追加 `//<rel>` 条目（"Add Kotlin module to project"）。
fn register_module_actions(path: &str, _text: &str) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let Some((root, _, py_text)) = project_yaml_doc(path) else {
        return Vec::new(); // 无 project.yaml → file-actions 的 CreateProjectFileWithModule
    };
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| normalize_rel(&p.to_string_lossy().replace('\\', "/")))
        .unwrap_or_default();
    let root_n = normalize_rel(&root);
    let Some(rel) = dir
        .strip_prefix(&root_n)
        .map(|r| r.trim_matches('/').to_string())
    else {
        return Vec::new();
    };
    if rel.is_empty() {
        return Vec::new(); // 模块就在项目根：官方登记条目同样过滤 "."
    }
    let entries = project_modules_entries(&py_text);
    let already = entries
        .iter()
        .any(|e| normalize_rel(e.trim_start_matches("//")) == rel);
    if already {
        return Vec::new();
    }
    let item = format!("  - //{rel}");
    let Some(edit) = append_items_to_section(&py_text, "modules", std::slice::from_ref(&item))
        .or_else(|| Some(append_section_to_eof(&py_text, "modules", &[item])))
    else {
        return Vec::new();
    };
    vec![CodeAction {
        title: "Add Kotlin module to project".into(),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(
            project_yaml_doc(path)
                .map(|(_, p, _)| p)
                .unwrap_or_default(),
            vec![edit],
        )],
        data: None,
    }]
}

/// 整模板全量内联：所有非空顶层段 → 全部引用模块（删 apply 项 + 内容合并）。
/// 任一模块不可合并 → None（沿用 ⑬ 的保守放弃规则）。
fn inline_all_template_edits(
    doc_path: &str,
    doc_text: &str,
) -> Option<(usize, Vec<(String, TextEdit)>)> {
    if !is_template_path(doc_path) {
        return None;
    }
    let refs = modules_referencing(doc_path);
    if refs.is_empty() {
        return None;
    }
    let lines: Vec<&str> = doc_text.lines().collect();
    let mut sections: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        if top_key(lines[i]).is_some() {
            let (si, ei) = top_section_span(&lines, i)?;
            if lines[si + 1..ei].iter().any(|l| !l.trim().is_empty()) {
                sections.push((si, ei));
            }
            i = ei;
        } else {
            i += 1;
        }
    }
    if sections.is_empty() {
        return None;
    }
    let root = find_project_root(doc_path);
    let target = doc_path.replace('\\', "/");
    let mut edits: Vec<(String, TextEdit)> = Vec::new();
    for (rpath, rtext, rdir) in &refs {
        // 1) 删 apply 引用项。
        let mut dels: Vec<usize> = Vec::new();
        let mut current_top: Option<&str> = None;
        for (j, line) in rtext.lines().enumerate() {
            if let Some(k) = top_key(line) {
                current_top = Some(k);
                continue;
            }
            if current_top != Some("apply") {
                continue;
            }
            let Some(entry) = line.trim_start().strip_prefix("- ").map(|s| {
                crate::diagnostics_check::strip_comment(s)
                    .trim()
                    .trim_matches('"')
            }) else {
                continue;
            };
            let resolved = resolve_apply_path_local(&root, rdir, entry);
            if !resolved.is_empty() && resolved.replace('\\', "/") == target {
                dels.push(j);
            }
        }
        if dels.is_empty() {
            return None;
        }
        for j in dels {
            edits.push((
                rpath.clone(),
                TextEdit {
                    range: Range {
                        start: Position::new(j as u32, 0),
                        end: Position::new(j as u32 + 1, 0),
                    },
                    text: String::new(),
                },
            ));
        }
        // 2) 段内容合并进引用模块。
        for (si, ei) in &sections {
            let key = top_key(lines[*si]).unwrap_or("");
            let body: Vec<String> = lines[si + 1..*ei].iter().map(|s| s.to_string()).collect();
            let edit = if rtext.lines().any(|l| top_key(l) == Some(key)) {
                append_items_to_section(rtext, key, &body)
            } else {
                Some(append_section_to_eof(rtext, key, &body))
            };
            edits.push((rpath.clone(), edit?));
        }
    }
    Some((refs.len(), edits))
}

fn group_edits(edits: Vec<(String, TextEdit)>) -> Vec<(String, Vec<TextEdit>)> {
    let mut out: Vec<(String, Vec<TextEdit>)> = Vec::new();
    for (path, edit) in edits {
        match out.last_mut() {
            Some((p, list)) if *p == path => list.push(edit),
            _ => out.push((path, vec![edit])),
        }
    }
    out
}

/// ㉓ 官方 InlineAllUsagesAndKeepTemplate（code action 形态：保留模板文件）。
fn inline_all_usages_actions(doc_path: &str, doc_text: &str) -> Vec<CodeAction> {
    let Some((n, edits)) = inline_all_template_edits(doc_path, doc_text) else {
        return Vec::new();
    };
    vec![CodeAction {
        title: format!("Inline all usages ({n}) and keep the template"),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: group_edits(edits),
        data: None,
    }]
}

// ---- P2 sweep ①/③/⑥/⑦：ExtractToNewTemplate / AddComposeDependencies /
//      FixMainClassName / GenerateKeystoreProperties ----
//
// 官方证据（_ref_official-plugin/decompiled，本仓库不入库）：
// - ExtractToNewTemplateAction（AmperMoveToTemplateAction 内嵌类）：新建模板
//   命名 `template.module-template.yaml`、`template1.module-template.yaml`…
//   （generateTemplateName：attempt==-1 无数字，>100 放弃），落在项目根；
//   段内容并入模板、源模块删除段、addTemplateToFile 以**模块目录相对路径**
//   追加 apply 项（CommonTemplateUtilsKt.addTemplateToFile：relativize）。
//   标题字面量（AmperBundle.properties:188）"Create a new template"。已有模板
//   分支（ExtractToExistingTemplateAction）由 ⑫ move_to_template_actions 覆盖
//   （同 apply 词表来源 + 同键冲突拒绝语义）。
// - AddComposeDependenciesFix：依赖清单字节级核实自类常量池
//   （AddComposeDependenciesFix.class：`$compose.foundation`、
//   `$compose.material3`、`$compose.desktop.currentOs`）；body 分支：
//   kmp/lib 且含 jvm → common 入主列表 + desktop 入 `@jvm`；
//   非 kmp/lib 且含 jvm → common+desktop 全入主列表；否则仅 common。
//   标题字面量（AmperBundle.properties:176）"Add Compose dependencies"。
//   偏差：官方类在本构建未挂接到任何 contributor（AmperFrontendQuickFix
//   Contributor.kt 全表核实无此键），触发上下文无证据 → 以光标在
//   `$compose.*` 依赖项上的 intention 形态提供，只补缺失项。
// - FixMainClassName：官方为 `inspections.unresolved.main.class.fix.name`
//   = "Set main class to {0}"（AmperBundle.properties:165），把错误值改写
//   为解析候选；候选来自 mainclass.rs 启发式扫描（无 PSI，偏差同前），
//   编辑距离 ≤2 取最近，零候选不给动作（不猜）。
// - GenerateKeystorePropertiesFileFixModCommand：属性键字节级核实
//   （KeystoreProperty 枚举：storeFile/storePassword/keyAlias/keyPassword）；
//   官方内容 `storeFile=<user.home>/.keystores/release.keystore`、
//   storePassword 空、keyAlias=keyAlias、keyPassword 空，文件落在 module.yaml
//   所在目录下的 propertiesFile 路径（相对），标题 "Generate {0}"
//   （AmperBundle.properties:471），官方注册于 SigningEnabledWithoutPropertiesFile
//   （AmperFrontendQuickFixContributor.kt:35）。偏差：本插件无法解析
//   user.home（SDK 无环境读取），storeFile 留空占位并加一行注释指向
//   `kotlin tool generate-keystore`（绝不生成/内嵌真实密码）。

/// 光标行是否位于 `$compose.*` 依赖项上下文（依赖列表键 + 项形状判定）。
fn compose_dep_context(text: &str, selection: Range) -> bool {
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        if (i as u32) < selection.start.line || (i as u32) > selection.end.line {
            continue;
        }
        let in_dep_list = current_top.is_some_and(|k| {
            crate::completion::DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        });
        if !in_dep_list {
            continue;
        }
        let item = crate::diagnostics_check::strip_comment(line.trim_start())
            .trim()
            .trim_start_matches('-')
            .trim();
        if item.starts_with("$compose.") {
            return true;
        }
    }
    false
}

/// AddComposeDependenciesFix：光标在 `$compose.*` 依赖项上时补齐缺失的
/// 官方 compose 依赖（清单字节级核实，见族注）。已存在的项不重复追加。
fn add_compose_dependencies_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    if !compose_dep_context(text, selection) {
        return Vec::new();
    }
    let Some(doc) = parse_product_doc(text) else {
        return Vec::new();
    };
    let ty = doc.type_value.as_deref().unwrap_or("");
    let kmp_lib = is_kmp_lib_type(ty);
    let has_jvm = ty == "jvm/app" || ty == "jvm/lib" || doc.platforms.iter().any(|p| p == "jvm");
    // 官方 body 分支（AddComposeDependenciesFix.kt perform）。
    let (common, desktop): (Vec<String>, Vec<String>) = if kmp_lib && has_jvm {
        (
            COMPOSE_COMMON_DEPS.iter().map(|s| s.to_string()).collect(),
            COMPOSE_DESKTOP_DEPS.iter().map(|s| s.to_string()).collect(),
        )
    } else if !kmp_lib && has_jvm {
        (
            COMPOSE_COMMON_DEPS
                .iter()
                .chain(COMPOSE_DESKTOP_DEPS.iter())
                .map(|s| s.to_string())
                .collect(),
            Vec::new(),
        )
    } else {
        (
            COMPOSE_COMMON_DEPS.iter().map(|s| s.to_string()).collect(),
            Vec::new(),
        )
    };
    // 已存在项集合：全文档依赖列表项（strip comment 后）。
    let existing: Vec<String> = text
        .lines()
        .filter_map(|l| {
            let t = crate::diagnostics_check::strip_comment(l.trim_start()).trim();
            t.strip_prefix("- ").map(|s| s.trim().to_string())
        })
        .collect();
    let missing_common: Vec<String> = common
        .into_iter()
        .filter(|d| !existing.iter().any(|e| e == d))
        .collect();
    let missing_desktop: Vec<String> = desktop
        .into_iter()
        .filter(|d| !existing.iter().any(|e| e == d))
        .collect();
    if missing_common.is_empty() && missing_desktop.is_empty() {
        return Vec::new();
    }
    let items =
        |deps: &[String]| -> Vec<String> { deps.iter().map(|d| format!("  - {d}")).collect() };
    let mut edits: Vec<TextEdit> = Vec::new();
    if !missing_common.is_empty() {
        let list = items(&missing_common);
        let edit = append_items_to_section(text, "dependencies", &list)
            .unwrap_or_else(|| append_section_to_eof(text, "dependencies", &list));
        edits.push(edit);
    }
    if !missing_desktop.is_empty() {
        let list = items(&missing_desktop);
        let edit = append_items_to_section(text, "dependencies@jvm", &list)
            .unwrap_or_else(|| append_section_to_eof(text, "dependencies@jvm", &list));
        edits.push(edit);
    }
    vec![CodeAction {
        title: "Add Compose dependencies".into(),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(path.to_string(), edits)],
        data: None,
    }]
}

/// mainClass 值位置（`settings.jvm.mainClass` 路径，jvm/app 门控）：
/// `(行, 值起列 UTF-16, 值终列, 值)`。
fn main_class_value_at(text: &str, selection: Range) -> Option<(usize, u32, u32, String)> {
    let ty = parse_product_doc(text)
        .and_then(|d| d.type_value)
        .unwrap_or_default();
    if ty != "jvm/app" {
        return None;
    }
    let lines: Vec<&str> = text.lines().collect();
    let lo = selection.start.line as usize;
    let hi = (selection.end.line as usize).min(lines.len().saturating_sub(1));
    for (i, line) in lines
        .iter()
        .enumerate()
        .skip(lo)
        .take(hi.saturating_sub(lo) + 1)
    {
        let line = *line;
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let Some((k, rest)) = trimmed.split_once(':') else {
            continue;
        };
        if k.trim() != "mainClass" {
            continue;
        }
        let path = crate::completion::key_path_at_indent(text, i, indent);
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        if refs != ["settings", "jvm"] {
            continue;
        }
        let value = crate::diagnostics_check::strip_comment(rest)
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .trim();
        if value.is_empty() {
            continue;
        }
        let lead = rest.len() - rest.trim_start().len();
        let start = line[..indent + k.len() + 1 + lead]
            .chars()
            .map(|c| c.len_utf16() as u32)
            .sum::<u32>();
        let end = start + value.encode_utf16().count() as u32;
        return Some((i, start, end, value.to_string()));
    }
    None
}

/// FixMainClassName：mainClass 值不在候选中且存在编辑距离 ≤2 的最近候选 →
/// "Set main class to '<cand>'" 改写；零候选不给动作（不猜）。
fn fix_main_class_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let Some((line, start, end, value)) = main_class_value_at(text, selection) else {
        return Vec::new();
    };
    let find = |glob: &str, limit: u32| {
        openidea_plugin::host::project_of(path)
            .and_then(|pj| pj.find_files(glob, limit).ok())
            .unwrap_or_default()
    };
    let read =
        |p: &str| openidea_plugin::host::project_of(path).and_then(|pj| pj.read_file(p).ok());
    let candidates =
        crate::mainclass::cached_candidates(&find_project_root(path), path, &find, &read);
    if candidates.is_empty() {
        return Vec::new();
    }
    if candidates.iter().any(|c| c == &value) {
        return Vec::new();
    }
    let Some(target) = crate::mainclass::nearest_candidate(&candidates, &value, MAX_EDIT_DISTANCE)
    else {
        return Vec::new();
    };
    vec![CodeAction {
        title: format!("Set main class to '{target}'"),
        kind: Some("quickfix".into()),
        preferred: false,
        edits: vec![(
            path.to_string(),
            vec![TextEdit {
                range: Range {
                    start: Position::new(line as u32, start),
                    end: Position::new(line as u32, end),
                },
                text: target,
            }],
        )],
        data: None,
    }]
}

/// 模块目录 → 项目根模板的 apply 项相对路径（官方 addTemplateToFile 的
/// relativize 语义）：模板落在项目根，模块在根下 `a/b` → `../../<name>`。
fn apply_entry_for_root_template(doc_dir: &str, root: &str, name: &str) -> String {
    let d = doc_dir.replace('\\', "/");
    let d = d.trim_end_matches('/');
    let r = root.replace('\\', "/");
    let r = r.trim_end_matches('/');
    if d == r {
        return name.to_string();
    }
    let sub = d.strip_prefix(&format!("{r}/")).unwrap_or(d);
    let depth = if sub.is_empty() {
        0
    } else {
        sub.matches('/').count() + 1
    };
    format!("{}{}", "../".repeat(depth), name)
}

/// ExtractToNewTemplateAction：光标顶层段（product/apply 除外，与 ⑫ 同门）
/// 抽到项目根新建 `template[N].module-template.yaml`，源模块删段并追加
/// apply 项（官方命名/落点/相对路径语义，见族注）。
fn fa_extract_to_new_template(path: &str, text: &str, selection: Range) -> Vec<FileAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let root = find_project_root(path);
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let last_line = lines.len().saturating_sub(1) as u32;
    let mut section: Option<(usize, usize, String)> = None;
    for i in selection.start.line..=selection.end.line.min(last_line) {
        let idx_us = i as usize;
        let Some((si, ei)) = section_containing(&lines, idx_us) else {
            continue;
        };
        let Some(key) = top_key(lines[si]) else {
            continue;
        };
        if key == "product" || key == "apply" {
            continue;
        }
        let body = lines[si + 1..ei].iter().any(|l| !l.trim().is_empty());
        if !body {
            continue;
        }
        let section_text = lines[si..ei].join("\n");
        section = Some((si, ei, section_text));
        break;
    }
    let Some((si, ei, section_text)) = section else {
        return Vec::new();
    };
    // 官方 generateTemplateName：`template`、`template1`、`template2`…（首个
    // 不存在的名字；>100 放弃不给动作）。
    let mut tname: Option<String> = None;
    for attempt in -1..=100i32 {
        let candidate = if attempt == -1 {
            "template.module-template.yaml".to_string()
        } else {
            format!("template{}.module-template.yaml", attempt + 1)
        };
        if read_doc_text(&format!("{root}/{candidate}")).is_none() {
            tname = Some(candidate);
            break;
        }
    }
    let Some(tname) = tname else {
        return Vec::new();
    };
    let rel = apply_entry_for_root_template(&dir, &root, &tname);
    let entry = format!("  - {rel}");
    let apply_edit = append_items_to_section(text, "apply", &[entry.clone()])
        .unwrap_or_else(|| append_section_to_eof(text, "apply", &[entry]));
    let del_end = if ei < lines.len() {
        Position::new(ei as u32, 0)
    } else {
        Position::new(lines.len() as u32, 0)
    };
    vec![file_action(
        "Create a new template".into(),
        vec![FileOperation::Create {
            path: tname.clone(),
            text: format!("{section_text}\n"),
            overwrite: false,
        }],
        vec![(
            path.to_string(),
            vec![
                apply_edit,
                TextEdit {
                    range: Range {
                        start: Position::new(si as u32, 0),
                        end: del_end,
                    },
                    text: String::new(),
                },
            ],
        )],
        Some(tname),
    )]
}

/// `settings.android.signing` 块定位：`(signing 行, 块尾行 exclusive)`。
fn signing_block_span(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let Some((k, _)) = trimmed.split_once(':') else {
            continue;
        };
        if k.trim() != "signing" {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let path = crate::completion::key_path_at_indent(text, i, indent);
        let refs: Vec<&str> = path.iter().map(String::as_str).collect();
        if refs != ["settings", "android"] {
            continue;
        }
        let mut end = i + 1;
        while end < lines.len() {
            let t = lines[end].trim_start();
            if t.is_empty() {
                end += 1;
                continue;
            }
            let ind = lines[end].len() - t.len();
            if ind <= indent {
                break;
            }
            end += 1;
        }
        return Some((i, end));
    }
    None
}

/// GenerateKeystorePropertiesFileFixModCommand（可行切片）：signing 块内
/// 光标触发，目标 properties 文件不存在 → 以官方四键脚手架创建（键名与
/// keyAlias 默认值字节级核实，storeFile/storePassword/keyPassword 留空占位，
/// 顶部注释指向 `kotlin tool generate-keystore`；绝不生成真实密码）。
fn fa_generate_keystore_properties(path: &str, text: &str, selection: Range) -> Vec<FileAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let Some((si, ei)) = signing_block_span(text) else {
        return Vec::new();
    };
    if selection.end.line < si as u32 || selection.start.line > ei as u32 {
        return Vec::new();
    }
    // 官方 getFamilyName 兜底字面量：配置不可得时文件名固定
    // "keystore.properties"（AmperBundle.properties 路径核实）。
    let mut filename = "keystore.properties".to_string();
    for line in text.lines().skip(si).take(ei - si) {
        let trimmed = line.trim_start();
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        if k.trim() == "propertiesFile" {
            let val = crate::diagnostics_check::strip_comment(v)
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim();
            if !val.is_empty() {
                filename = val.to_string();
            }
            break;
        }
    }
    if filename.contains("..") || filename.starts_with('/') {
        return Vec::new(); // 非常规路径不在本切片（不做根外/上级写入）。
    }
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let abs = if dir.is_empty() {
        format!("/{filename}")
    } else {
        format!("{dir}/{filename}")
    };
    if read_doc_text(&abs).is_some() {
        return Vec::new(); // 官方语义：已存在即 nop（不覆盖）。
    }
    let root = find_project_root(path);
    let root = root.trim_end_matches('/');
    let create_path = abs
        .strip_prefix(&format!("{root}/"))
        .map(str::to_string)
        .unwrap_or_else(|| normalize_rel(&filename));
    let content = "# Generate the actual keystore with: kotlin tool generate-keystore\n\
                   storeFile=\nstorePassword=\nkeyAlias=keyAlias\nkeyPassword=\n";
    vec![file_action(
        format!("Generate {filename}"),
        vec![FileOperation::Create {
            path: create_path,
            text: content.into(),
            overwrite: false,
        }],
        Vec::new(),
        Some(filename),
    )]
}

// ---- 批次 E file-actions 通道 ----
// 官方需 create/rename/delete 的修复经 `file_actions` 导出交付（多文件
// 编辑 + 文件操作一次原子应用、一次撤销；终裁 §1.1 已验证通道）。

/// 批次 E file-actions 入口（lib.rs `file_actions` 调用）。
pub(crate) fn batch_e_file_actions(
    doc_path: &str,
    doc_text: &str,
    selection: Range,
) -> Vec<FileAction> {
    let Some(file) = file_kind(doc_path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    match file {
        SchemaFile::Project => out.extend(fa_create_module(doc_path, doc_text, selection)),
        SchemaFile::Module => {
            if is_template_path(doc_path) {
                out.extend(fa_inline_all_remove_template(doc_path, doc_text));
            } else {
                out.extend(fa_create_project_file(doc_path));
                out.extend(fa_rename_template(doc_path, doc_text, selection));
                // P2 sweep：ExtractToNewTemplateAction / GenerateKeystoreProperties
                // （都走 file-actions Create 通道）。
                out.extend(fa_extract_to_new_template(doc_path, doc_text, selection));
                out.extend(fa_generate_keystore_properties(
                    doc_path, doc_text, selection,
                ));
                // P3: OpenAmperProjectFix（外部 Amper 工程根 → open-project）。
                out.extend(fa_open_amper_project(doc_path));
            }
        }
    }
    out
}

fn file_action(
    title: String,
    operations: Vec<FileOperation>,
    edits: Vec<(String, Vec<TextEdit>)>,
    open: Option<String>,
) -> FileAction {
    FileAction {
        title,
        kind: Some("quickfix".into()),
        preferred: false,
        operations,
        edits,
        open,
        data: None,
    }
}

/// 官方 CreateModuleFix：project.yaml `modules` 条目目录缺 module.yaml →
/// 创建骨架并登记（骨架固定 `product: jvm/lib`；无平台弹窗/空目录，见族注）。
fn fa_create_module(path: &str, text: &str, selection: Range) -> Vec<FileAction> {
    let lines: Vec<&str> = text.lines().collect();
    let mut current_top: Option<&str> = None;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if current_top != Some("modules") {
            continue;
        }
        let Some(entry) = line.trim_start().strip_prefix("- ").map(|s| {
            crate::diagnostics_check::strip_comment(s)
                .trim()
                .trim_matches('"')
        }) else {
            continue;
        };
        let rel = entry.trim_start_matches("//").trim_matches('/');
        if rel.is_empty() || rel.contains('*') {
            continue;
        }
        let root = find_project_root(path);
        let abs = format!("{root}/{rel}/module.yaml");
        if read_doc_text(&abs).is_some() {
            continue;
        }
        let edits = match append_items_to_section(text, "modules", &[format!("  - //{rel}")]) {
            Some(e) => vec![(path.to_string(), vec![e])],
            None => vec![],
        };
        out.push(file_action(
            "Create module".into(),
            vec![FileOperation::Create {
                path: format!("{rel}/module.yaml"),
                text: "product: jvm/lib\n".into(),
                overwrite: false,
            }],
            edits,
            Some(format!("{rel}/module.yaml")),
        ));
    }
    out
}

/// 官方 CreateProjectFileWithModule：整树无 project.yaml → 在项目根新建
/// 列出本模块的 project.yaml。
fn fa_create_project_file(path: &str) -> Vec<FileAction> {
    if project_yaml_doc(path).is_some() {
        return Vec::new();
    }
    let Some(handle) = openidea_plugin::host::project_of(path) else {
        return Vec::new();
    };
    let Ok(root) = handle.root() else {
        return Vec::new();
    };
    let root = root.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let rel = dir
        .strip_prefix(root)
        .map(|r| r.trim_start_matches('/'))
        .unwrap_or("");
    if rel.is_empty() {
        return Vec::new(); // 模块就在根目录：登记条目无效（官方过滤 "."）
    }
    vec![file_action(
        "Add Kotlin module to project".into(),
        vec![FileOperation::Create {
            path: "project.yaml".into(),
            text: format!("modules:\n  - //{}\n", normalize_rel(rel)),
            overwrite: false,
        }],
        Vec::new(),
        Some("project.yaml".into()),
    )]
}

/// 官方 RenameTemplateFileFix（adjustName 补 .module-template.yaml 后缀）：
/// apply 段引用的可读文件缺模板后缀 → Rename + 本文件引用同步。
fn fa_rename_template(path: &str, text: &str, selection: Range) -> Vec<FileAction> {
    let root = find_project_root(path);
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let mut current_top: Option<&str> = None;
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(k) = top_key(line) {
            current_top = Some(k);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let Some((start_col, end_col, raw)) = dep_item_span(line) else {
            continue;
        };
        let entry = crate::diagnostics_check::strip_comment(raw)
            .trim()
            .trim_matches('"');
        if entry.is_empty() || entry.ends_with(".module-template.yaml") {
            continue;
        }
        let tpath = resolve_apply_path_local(&root, &dir, entry);
        if tpath.is_empty() || read_doc_text(&tpath).is_none() {
            continue;
        }
        let file = tpath.rsplit(['/', '\\']).next().unwrap_or("");
        let new_name = if file.ends_with(".yaml") {
            file.replacen(".yaml", ".module-template.yaml", 1)
        } else {
            format!("{file}.module-template.yaml")
        };
        let to = match tpath.rfind(['/', '\\']) {
            Some(pos) => format!("{}/{}", &tpath[..pos], new_name),
            None => new_name.clone(),
        };
        out.push(file_action(
            "Rename template file".into(),
            vec![FileOperation::Rename {
                from: tpath.clone(),
                to: to.clone(),
            }],
            vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: new_name.clone(),
                }],
            )],
            Some(to),
        ));
    }
    out
}

/// 官方 InlineAllUsagesAndRemoveTemplate：全量内联 + file-actions 删模板。
fn fa_inline_all_remove_template(doc_path: &str, doc_text: &str) -> Vec<FileAction> {
    let Some((n, edits)) = inline_all_template_edits(doc_path, doc_text) else {
        return Vec::new();
    };
    vec![file_action(
        format!("Inline all usages ({n}) and remove the template"),
        vec![FileOperation::Delete {
            path: doc_path.to_string(),
        }],
        group_edits(edits),
        None,
    )]
}
// ---- P3 quick fixes ----

/// `//x` / `../x` module dependency item → dependency `module.yaml` absolute
/// path, anchored on the containing module directory (the diagnostics_check
/// JVM-release family shares this via its own `dir`-anchored context).
pub(crate) fn module_dep_target_path_from(dir: &str, item: &str) -> Option<String> {
    let item = crate::diagnostics_check::strip_comment(item)
        .trim()
        .trim_matches('"');
    if item.is_empty() || item.starts_with('$') || item.contains(':') || item.contains('*') {
        return None;
    }
    if let Some(rel) = item.strip_prefix("//") {
        let rel = rel.trim_matches('/');
        if rel.is_empty() {
            return None;
        }
        let mut d = std::path::PathBuf::from(dir);
        loop {
            let p = d.join("project.yaml").to_string_lossy().replace('\\', "/");
            if read_doc_text(&p).is_some() {
                let root = d.to_string_lossy().replace('\\', "/");
                return Some(format!("{root}/{rel}/module.yaml"));
            }
            d = d.parent()?.to_path_buf();
        }
    }
    if item.starts_with('.') {
        let joined = format!("{dir}/{item}");
        let absolute = joined.starts_with('/');
        let mut segs: Vec<&str> = Vec::new();
        for seg in joined.split(['/', '\\']) {
            match seg {
                "" | "." => {}
                ".." => {
                    segs.pop();
                }
                s => segs.push(s),
            }
        }
        let joined = segs.join("/");
        if joined.is_empty() {
            return None;
        }
        return Some(format!(
            "{}/module.yaml",
            if absolute {
                format!("/{joined}")
            } else {
                joined
            }
        ));
    }
    None
}

/// Official SetJvmRelease / SetJdkVersion (JvmReleaseTooLowForDependencyQuick
/// FixFactory): raise this module's `settings.jvm.release` to the dependency's
/// release, or lower the dependency's to ours. The jdk variant applies when
/// this document pins `jvm.jdk.version` without an explicit `jvm.release`
/// (the official fix targets `jvm.jdk.version` when the release originates
/// from the JDK setting). Titles are the official bundle strings
/// (quickfix.raise/lower.*.in[.current].module.name).
fn jvm_release_fix_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let dir = std::path::Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let root = find_project_root(path);
    let mismatches =
        crate::diagnostics_check::jvm_release_mismatches(text, &root, &dir, &read_doc_text);
    if mismatches.is_empty() {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    // Release / jdk-version lines of this document.
    let find_kv = |t: &str, prop: &str| -> Option<(usize, String)> {
        crate::diagnostics_check::settings_kv_triples(t)
            .into_iter()
            .find(|(p, _, _)| p == prop)
            .map(|(_, l, v)| (l, v))
    };
    let release_kv = find_kv(text, "jvm.release");
    let jdk_kv = find_kv(text, "jvm.jdk.version");
    let mut out = Vec::new();
    for m in mismatches {
        let idx = m.dep_line_idx as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        // Raise here: jdk variant when the release originates from jdk.version
        // (official originatesFromJdkVersion), plain release otherwise.
        if let Some(replace_at) = match (&release_kv, &jdk_kv) {
            (Some((l, _)), _) | (None, Some((l, _))) => Some(*l),
            (None, None) => None,
        } {
            let is_jdk = release_kv.is_none() && jdk_kv.is_some();
            if let Some(line) = lines.get(replace_at) {
                let (byte_start, value) = value_at_colon(line);
                if value.parse::<u32>().is_ok() {
                    let start = Position::new(replace_at as u32, utf16_len(&line[..byte_start]));
                    let end = Position::new(
                        replace_at as u32,
                        utf16_len(&line[..byte_start]) + utf16_len(value),
                    );
                    let (title, new_value) = if is_jdk {
                        (
                            format!(
                                "Raise JDK version here to {} (to match '{}')",
                                m.dep_release, m.dep_name
                            ),
                            m.dep_release.to_string(),
                        )
                    } else {
                        (
                            format!(
                                "Raise JVM release here to {} (to match '{}')",
                                m.dep_release, m.dep_name
                            ),
                            m.dep_release.to_string(),
                        )
                    };
                    out.push(CodeAction {
                        title,
                        kind: Some("quickfix".into()),
                        preferred: true,
                        edits: vec![(
                            path.to_string(),
                            vec![TextEdit {
                                range: Range { start, end },
                                text: new_value,
                            }],
                        )],
                        data: None,
                    });
                }
            }
        }
        // Lower in the dependency module (cross-file edit, official paired fix).
        if let Some(dep_text) = read_doc_text(&m.dep_module_yaml) {
            let dep_lines: Vec<&str> = dep_text.lines().collect();
            if let Some((dl, dv)) = find_kv(&dep_text, "jvm.release")
                && dv == m.dep_release.to_string()
                && let Some(line) = dep_lines.get(dl)
            {
                let (byte_start, _) = value_at_colon(line);
                let start = Position::new(dl as u32, utf16_len(&line[..byte_start]));
                let end = Position::new(
                    dl as u32,
                    utf16_len(&line[..byte_start]) + utf16_len(&dv.to_string()),
                );
                out.push(CodeAction {
                    title: format!("Lower JVM release in '{}' to {}", m.dep_name, m.own_release),
                    kind: Some("quickfix".into()),
                    preferred: false,
                    edits: vec![(
                        m.dep_module_yaml.clone(),
                        vec![TextEdit {
                            range: Range { start, end },
                            text: m.own_release.to_string(),
                        }],
                    )],
                    data: None,
                });
            }
        }
        // (no further per-mismatch tail)
    }
    out
}

/// `(byte start of the value, trimmed value)` after the first `:` on a line.
fn value_at_colon(line: &str) -> (usize, &str) {
    let after = line.find(':').map(|p| p + 1).unwrap_or(0);
    let rest = crate::diagnostics_check::strip_comment(&line[after..]);
    let lead = rest.len() - rest.trim_start().len();
    (after + lead, rest.trim())
}

/// UpdateVersionToMatchResolvedLocally (+ UpdateVersionToMatchResolvedInCatalog,
/// ModuleDependencyWithOverriddenVersionQuickFixFactory): the trigger is the
/// CLI-forwarded DependencyVersionIsOverridden diagnostic, whose printed
/// message carries both the declared and the RESOLVED effective version
/// (FrontendDrBundle `dependency[.version.from.bom].is.overridden`: two
/// backticked versions around the coordinates). The resolved version is
/// stored by lib.rs when forwarding CLI output; without that store the fix is
/// not offered (never guessed).
fn parse_overridden_message(message: &str) -> Option<(String, String, String)> {
    let spans: Vec<&str> = message
        .split('`')
        .enumerate()
        .filter(|(i, _)| i % 2 == 1)
        .map(|(_, s)| s)
        .collect();
    if spans.len() < 3 {
        return None;
    }
    if !message.contains("is overridden") || !message.contains("actual version") {
        return None;
    }
    let gav = spans[1].to_string();
    if gav.matches(':').count() != 1 {
        return None;
    }
    Some((gav, spans[0].to_string(), spans[2].to_string()))
}

/// The edit target rewriting the overridden version: inline `{gav}:{declared}`
/// → `{gav}:{effective}`, or the `version:` sub-key of a map-form item below
/// it → `effective`. Returns `(line_idx, start, end, replacement)`.
fn overridden_version_edit_target(
    lines: &[&str],
    gav: &str,
    declared: &str,
    effective: &str,
) -> Option<(usize, u32, u32, String)> {
    let needle = format!("{gav}:{declared}");
    for (i, line) in lines.iter().enumerate() {
        if let Some(col) = line.find(needle.as_str()) {
            let start = utf16_len(&line[..col]);
            return Some((
                i,
                start,
                start + utf16_len(&needle),
                format!("{gav}:{effective}"),
            ));
        }
    }
    // Map form: `- group:artifact` item block, `version: declared` below.
    for (i, line) in lines.iter().enumerate() {
        if !line.contains(gav) {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        for (j, next) in lines.iter().enumerate().skip(i + 1).take(8) {
            let nt = next.trim_start();
            if nt.is_empty() || nt.starts_with('#') {
                continue;
            }
            let nindent = next.len() - nt.len();
            if nindent <= indent {
                break;
            }
            if let Some(v) = nt.strip_prefix("version:") {
                let v = crate::diagnostics_check::strip_comment(v).trim();
                if v == declared {
                    let val_start = next.rfind(declared).unwrap_or(0);
                    let start = utf16_len(&next[..val_start]);
                    return Some((j, start, start + utf16_len(declared), effective.to_string()));
                }
            }
        }
    }
    None
}

/// Catalog-file variant: when the overridden coordinates equal a catalog
/// entry's GAV, offer updating the catalog version instead (official
/// UpdateVersionToMatchResolvedInCatalog). Returns `(path, line, range, new)`.
fn catalog_version_edit(
    doc_path: &str,
    gav: &str,
    declared: &str,
    effective: &str,
) -> Option<(String, usize, u32, u32, String)> {
    let (cat_path, cat_text, is_toml) = find_catalog_file(doc_path)?;
    let entries = catalog_gav_entries(doc_path);
    let full = format!("{gav}:{declared}");
    if !entries.iter().any(|(_, g)| *g == full) {
        return None;
    }
    let cat_lines: Vec<&str> = cat_text.lines().collect();
    if is_toml {
        // Inline table or section form: the declared version in quotes on a
        // line belonging to the matching library entry.
        let module = gav; // `group:artifact`
        for (i, line) in cat_lines.iter().enumerate() {
            if !line.contains(&format!("version = \"{declared}\"")) {
                continue;
            }
            let module_match = line.contains(&format!("module = \"{module}\""))
                || cat_lines[..i]
                    .iter()
                    .rev()
                    .take(6)
                    .any(|l| l.contains(&format!("module = \"{module}\"")));
            if module_match {
                let needle = format!("\"{declared}\"");
                let col = line.find(&needle)?;
                let start = utf16_len(&line[..col]);
                return Some((
                    cat_path,
                    i,
                    start,
                    start + utf16_len(&needle),
                    format!("\"{effective}\""),
                ));
            }
        }
        None
    } else {
        let needle = &full;
        for (i, line) in cat_lines.iter().enumerate() {
            if let Some(col) = line.find(needle.as_str()) {
                let start = utf16_len(&line[..col]);
                return Some((
                    cat_path,
                    i,
                    start,
                    start + utf16_len(needle),
                    format!("{gav}:{effective}"),
                ));
            }
        }
        None
    }
}

fn update_resolved_version_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let stored = openidea_plugin::host::storage::get(crate::forwarded_diags_key())
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str::<Vec<crate::StoredForwardedDiag>>(&v).ok())
        .unwrap_or_default();
    let doc_path = path.replace('\\', "/");
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for d in &stored {
        if d.code != "DependencyVersionIsOverridden" || d.path != doc_path {
            continue;
        }
        let Some(line) = d.line else { continue };
        if line < selection.start.line || line > selection.end.line {
            continue;
        }
        let Some((gav, declared, effective)) = parse_overridden_message(&d.message) else {
            continue;
        };
        if declared == effective {
            continue;
        }
        let Some((li, start, end, replacement)) =
            overridden_version_edit_target(&lines, &gav, &declared, &effective)
        else {
            continue;
        };
        out.push(CodeAction {
            title: format!("Set dependency version here to match resolved version {effective}"),
            kind: Some("quickfix".into()),
            preferred: true,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(li as u32, start),
                        end: Position::new(li as u32, end),
                    },
                    text: replacement,
                }],
            )],
            data: None,
        });
        if let Some((cat_path, ci, cstart, cend, ctext)) =
            catalog_version_edit(path, &gav, &declared, &effective)
        {
            out.push(CodeAction {
                title: format!(
                    "Set dependency version in catalog to match resolved version {effective}"
                ),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    cat_path,
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(ci as u32, cstart),
                            end: Position::new(ci as u32, cend),
                        },
                        text: ctext,
                    }],
                )],
                data: None,
            });
        }
    }
    out
}

/// OpenAmperProjectFix (AmperNoBuildSystemConfiguredInspectionBase): the
/// module file belongs to an Amper project root that is NOT the open host
/// project → offer opening that root via the file-action resolve channel
/// (`workspace.open-project`; data-carried, executed under the command
/// budget in lib.rs). Outside-project documents are skipped: detecting their
/// project.yaml needs `fs.read` grants the manifest does not declare.
pub(crate) const OPEN_PROJECT_DATA_PREFIX: &str = "kt-open-project:";

fn fa_open_amper_project(path: &str) -> Vec<FileAction> {
    if !matches!(file_kind(path), Some(SchemaFile::Module)) || is_template_path(path) {
        return Vec::new();
    }
    let Some(handle) = openidea_plugin::host::project_of(path) else {
        return Vec::new();
    };
    let Ok(open_root) = handle.root() else {
        return Vec::new();
    };
    let open_root = open_root.replace('\\', "/");
    let open_root = open_root.trim_end_matches('/');
    let Some((amper_root, _, _)) = project_yaml_doc(path) else {
        return Vec::new();
    };
    let amper_root = amper_root.trim_end_matches('/');
    if amper_root == open_root {
        return Vec::new();
    }
    let name = std::path::Path::new(amper_root)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    vec![FileAction {
        title: format!("Open Kotlin project \"{name}\""),
        kind: Some("quickfix".into()),
        preferred: false,
        operations: Vec::new(),
        edits: Vec::new(),
        open: None,
        data: Some(format!("{OPEN_PROJECT_DATA_PREFIX}{amper_root}")),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(line: u32) -> Range {
        Range {
            start: Position::new(line, 0),
            end: Position::new(line, 10),
        }
    }

    const PATH: &str = "/p/module.yaml";

    fn mock_host(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some(root));
        mock
    }

    #[test]
    fn read_doc_text_falls_back_to_none_without_host_read() {
        // 装好 mock 宿主但不提供文件：read_doc_text 只走 host 读路径，
        // mock 不命中即 None，不再有 std::fs 兜底读真实磁盘。
        let _mock = mock_host("/none");
        assert_eq!(read_doc_text("/none/app/module.yaml"), None);
    }

    // ---- P2 sweep 测试 ----

    #[test]
    fn p3_parse_overridden_message_shapes() {
        let m1 = "Declared version `1.2.0` of dependency `com.example:lib` is overridden, the actual version is `1.3.0`.";
        assert_eq!(
            parse_overridden_message(m1),
            Some(("com.example:lib".into(), "1.2.0".into(), "1.3.0".into()))
        );
        let m2 = "Version `2.0` of dependency `org.a:b` taken from BOM is overridden, the actual version is `2.1`.";
        assert_eq!(
            parse_overridden_message(m2),
            Some(("org.a:b".into(), "2.0".into(), "2.1".into()))
        );
        // Implicit-reason suffix variant keeps the same three spans.
        let m3 = "Declared version `1.2.0` of dependency `com.example:lib` is overridden, the actual version is `1.3.0`.\nThe reason for the dependency declaration: added by default.";
        assert_eq!(
            parse_overridden_message(m3),
            Some(("com.example:lib".into(), "1.2.0".into(), "1.3.0".into()))
        );
        assert_eq!(parse_overridden_message("unrelated message"), None);
    }

    #[test]
    fn p3_overridden_version_edit_inline_and_map() {
        let inline = "dependencies:\n  - com.example:lib:1.2.0\n";
        let lines: Vec<&str> = inline.lines().collect();
        let (li, s, e, text) =
            overridden_version_edit_target(&lines, "com.example:lib", "1.2.0", "1.3.0")
                .expect("inline target");
        assert_eq!(li, 1);
        let line = lines[1];
        let byte = line.find("com.example:lib:1.2.0").unwrap();
        let u16col: usize = line[..byte].chars().map(char::len_utf16).sum();
        assert_eq!(s as usize, u16col);
        assert_eq!(e - s, "com.example:lib:1.2.0".encode_utf16().count() as u32);
        assert_eq!(text, "com.example:lib:1.3.0");
        let map = "dependencies:\n  - com.example:lib\n    version: 1.2.0\n";
        let lines: Vec<&str> = map.lines().collect();
        let (li, s, e, text) =
            overridden_version_edit_target(&lines, "com.example:lib", "1.2.0", "1.3.0")
                .expect("map target");
        assert_eq!(li, 2);
        assert_eq!(e - s, "1.2.0".encode_utf16().count() as u32);
        assert_eq!(text, "1.3.0");
    }

    #[test]
    fn p3_update_resolved_version_via_mock_host() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/p"));
        mock.add_file(
            "/p/catalog.yaml",
            "dependencies:\n  foo: com.example:lib:1.2.0\n",
        );
        let text = "dependencies:\n  - com.example:lib:1.2.0\n";
        let stored = vec![crate::StoredForwardedDiag {
            path: "/p/module.yaml".into(),
            code: "DependencyVersionIsOverridden".into(),
            line: Some(1),
            message:
                "Declared version `1.2.0` of dependency `com.example:lib` is overridden, the actual version is `1.3.0`."
                    .into(),
        }];
        openidea_plugin::host::storage::set(
            crate::forwarded_diags_key(),
            &serde_json::to_string(&stored).unwrap(),
        )
        .unwrap();
        let actions = update_resolved_version_actions(PATH, text, sel(1));
        let fix = actions
            .iter()
            .find(|a| a.title == "Set dependency version here to match resolved version 1.3.0")
            .expect("local fix");
        assert_eq!(fix.edits[0].0, PATH);
        assert_eq!(fix.edits[0].1[0].text, "com.example:lib:1.3.0");
        let cat = actions
            .iter()
            .find(|a| {
                a.title == "Set dependency version in catalog to match resolved version 1.3.0"
            })
            .expect("catalog fix");
        assert_eq!(cat.edits[0].0, "/p/catalog.yaml");
        assert_eq!(cat.edits[0].1[0].text, "com.example:lib:1.3.0");
    }

    #[test]
    fn p3_jvm_release_fix_via_mock_host() {
        let mock = mock_host("/p");
        mock.add_file("/p/lib/module.yaml", "settings:\n  jvm:\n    release: 21\n");
        let text = "dependencies:\n  - ../lib\nsettings:\n  jvm:\n    release: 17\n";
        let actions = jvm_release_fix_actions("/p/app/module.yaml", text, sel(1));
        let raise = actions
            .iter()
            .find(|a| a.title == "Raise JVM release here to 21 (to match 'lib')")
            .expect("raise fix");
        assert_eq!(raise.edits[0].0, "/p/app/module.yaml");
        assert_eq!(raise.edits[0].1[0].text, "21");
        let lower = actions
            .iter()
            .find(|a| a.title == "Lower JVM release in 'lib' to 17")
            .expect("lower fix");
        assert_eq!(lower.edits[0].0, "/p/lib/module.yaml");
        assert_eq!(lower.edits[0].1[0].text, "17");
    }

    #[test]
    fn p3_open_project_file_action_and_resolve() {
        // Amper project root (/p/sub) differs from the open host project (/p):
        // OpenAmperProjectFix offers opening /p/sub via the resolve channel.
        // (The project.yaml must stay inside the open project: reads outside
        // the root are rejected by the host sandbox.)
        let mock = mock_host("/p");
        mock.add_file("/p/sub/project.yaml", "dependencies:\n  - app\n");
        let actions = batch_e_file_actions("/p/sub/app/module.yaml", "product: jvm/app\n", sel(0));
        let fa = actions
            .iter()
            .find(|a| a.title == "Open Kotlin project \"sub\"")
            .expect("open-project action");
        assert!(fa.edits.is_empty() && fa.operations.is_empty());
        assert_eq!(
            fa.data.as_deref(),
            Some("kt-open-project:/p/sub"),
            "data prefix"
        );
        // Same root (doc directly under the open root) → no action.
        let actions = batch_e_file_actions("/p/app/module.yaml", "product: jvm/app\n", sel(0));
        assert!(
            actions
                .iter()
                .all(|a| a.title != "Open Kotlin project \"p\"")
        );
    }

    #[test]
    fn extract_to_new_template_names_and_apply_ref() {
        let root = "/p2sweep-ext";
        let mock = mock_host(root);
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        let path = format!("{root}/app/module.yaml");
        let text = "product: jvm/app\ndependencies:\n  - com.example:lib:1.0\n";
        let actions = fa_extract_to_new_template(&path, text, sel(1));
        assert_eq!(actions.len(), 1);
        // Create 落点：项目根 `template.module-template.yaml`，段内容为模板体。
        assert!(matches!(
            &actions[0].operations[0],
            FileOperation::Create { path, .. } if path == "template.module-template.yaml"
        ));
        if let FileOperation::Create { text: tpl, .. } = &actions[0].operations[0] {
            assert_eq!(tpl, "dependencies:\n  - com.example:lib:1.0\n");
        }
        // open 指向新模板；apply 项为模块目录相对路径 `../…`。
        assert_eq!(
            actions[0].open.as_deref(),
            Some("template.module-template.yaml")
        );
        let edits = &actions[0].edits[0].1;
        assert!(
            edits
                .iter()
                .any(|e| e.text.contains("- ../template.module-template.yaml")),
            "apply entry must use the module-dir-relative path: {edits:?}"
        );
        // product/apply 段与模板文件本身不给该动作。
        assert!(fa_extract_to_new_template(&path, text, sel(0)).is_empty());
        let tpath = format!("{root}/tpl.module-template.yaml");
        mock.add_file(&tpath, "settings:\n  compose:\n    enabled: true\n");
        assert!(fa_extract_to_new_template(&tpath, text, sel(1)).is_empty());
    }

    #[test]
    fn extract_to_new_template_picks_first_free_name() {
        let root = "/p2sweep-ext2";
        let mock = mock_host(root);
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        mock.add_file(
            &format!("{root}/template.module-template.yaml"),
            "settings: {}\n",
        );
        let path = format!("{root}/app/module.yaml");
        let text = "product: jvm/app\nsettings:\n  compose:\n    enabled: true\n";
        let actions = fa_extract_to_new_template(&path, text, sel(1));
        assert_eq!(actions.len(), 1);
        assert!(matches!(
            &actions[0].operations[0],
            FileOperation::Create { path, .. } if path == "template1.module-template.yaml"
        ));
    }

    #[test]
    fn add_compose_dependencies_branches_official_lists() {
        let root = "/p2sweep-compose";
        let mock = mock_host(root);
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        let path = format!("{root}/app/module.yaml");
        // kmp/lib + jvm：common 入主列表、desktop 入 @jvm。
        let kmp = "product:\n  type: kmp/lib\n  platforms:\n    - jvm\ndependencies:\n  - $compose.runtime\n";
        let actions = add_compose_dependencies_actions(&path, kmp, sel(5));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Add Compose dependencies");
        let joined = actions[0]
            .edits
            .iter()
            .flat_map(|(_, es)| es.iter().map(|e| e.text.clone()))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("- $compose.foundation"));
        assert!(joined.contains("- $compose.material3"));
        assert!(joined.contains("dependencies@jvm:\n  - $compose.desktop.currentOs"));
        // 非 kmp/lib 且含 jvm：三条全入主列表。
        let jvm_app = "product: jvm/app\ndependencies:\n  - $compose.runtime\n";
        let actions = add_compose_dependencies_actions(&path, jvm_app, sel(2));
        let joined = actions[0]
            .edits
            .iter()
            .flat_map(|(_, es)| es.iter().map(|e| e.text.clone()))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(joined.contains("- $compose.desktop.currentOs"));
        assert!(!joined.contains("@jvm"));
        // 全部已存在 → 无动作；光标不在 $compose 项上 → 无动作。
        let full = "product: jvm/app\ndependencies:\n  - $compose.runtime\n  - $compose.foundation\n  - $compose.material3\n  - $compose.desktop.currentOs\n";
        assert!(add_compose_dependencies_actions(&path, full, sel(3)).is_empty());
        assert!(add_compose_dependencies_actions(&path, jvm_app, sel(0)).is_empty());
    }

    #[test]
    fn fix_main_class_suggests_nearest_candidate() {
        let root = "/p2sweep-main";
        let mock = mock_host(root);
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        mock.add_file(
            &format!("{root}/app/src/main.kt"),
            "package com.example\nfun main() {}\n",
        );
        let path = format!("{root}/app/module.yaml");
        let text = "product: jvm/app\nsettings:\n  jvm:\n    mainClass: com.example.MainKTt\n";
        let actions = fix_main_class_actions(&path, text, sel(3));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Set main class to 'com.example.MainKt'");
        assert_eq!(actions[0].edits[0].1[0].text, "com.example.MainKt");
        // 精确候选 → 无动作；非 jvm/app → 无动作。
        let exact = "product: jvm/app\nsettings:\n  jvm:\n    mainClass: com.example.MainKt\n";
        assert!(fix_main_class_actions(&path, exact, sel(3)).is_empty());
        let lib = "product: kmp/lib\nsettings:\n  jvm:\n    mainClass: com.example.MainKTt\n";
        assert!(fix_main_class_actions(&path, lib, sel(3)).is_empty());
        // 零候选（无源文件）→ 无动作。
        let empty_root = "/p2sweep-main-empty";
        let _mock2 = mock_host(empty_root);
        let empty_path = format!("{empty_root}/app/module.yaml");
        let empty_text =
            "product: jvm/app\nsettings:\n  jvm:\n    mainClass: com.example.MainKTt\n";
        assert!(fix_main_class_actions(&empty_path, empty_text, sel(3)).is_empty());
    }
    #[test]
    fn generate_keystore_properties_scaffold() {
        let root = "/p2sweep-ks";
        let mock = mock_host(root);
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        let path = format!("{root}/app/module.yaml");
        let text = "product: jvm/app\nsettings:\n  android:\n    signing:\n      enabled: true\n      propertiesFile: keystore.properties\n";
        let actions = fa_generate_keystore_properties(&path, text, sel(3));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Generate keystore.properties");
        assert!(matches!(
            &actions[0].operations[0],
            FileOperation::Create { path, .. } if path == "app/keystore.properties"
        ));
        if let FileOperation::Create { text: content, .. } = &actions[0].operations[0] {
            assert!(content.contains("storeFile="));
            assert!(content.contains("storePassword="));
            assert!(content.contains("keyAlias=keyAlias"));
            assert!(content.contains("keyPassword="));
            assert!(content.contains("kotlin tool generate-keystore"));
            // 绝不内嵌任何真实密码值。
            assert!(!content.contains("storePassword=1") && !content.contains("keyPassword=x"));
        }
        // 文件已存在 → 无动作（官方 nop 语义）；无 signing 块 → 无动作。
        mock.add_file(&format!("{root}/app/keystore.properties"), "storeFile=\n");
        assert!(fa_generate_keystore_properties(&path, text, sel(3)).is_empty());
        let no_signing =
            "product: jvm/app\nsettings:\n  android:\n    applicationId: com.example\n";
        assert!(fa_generate_keystore_properties(&path, no_signing, sel(3)).is_empty());
    }

    #[test]
    fn bad_dependency_item_mirrors_builtin_alias_gate() {
        // 与 diagnostics_check::built_in_alias_problem 同源判定
        // （CLI-verified 2026-12-18 probe matrix）。
        let ktor_on = |f: &str| if f == "ktor" { Some(true) } else { Some(false) };
        let all_off = |_: &str| Some(false);
        let ver = || Some("2.0.0".to_string());
        // 门控启用 → 合法；未启用/未知名 → bad。
        assert!(!is_bad_dependency_item(
            "$ktor.server.netty",
            &ktor_on,
            &ver
        ));
        assert!(is_bad_dependency_item("$ktor.server.netty", &all_off, &ver));
        assert!(is_bad_dependency_item("$notabuiltin", &ktor_on, &ver));
        // 形态引用始终合法；坐标判定与诊断侧同一判定源
        // （is_legal_coordinate 2..=4 段，CLI-verified 2026-12-18 probe
        // matrix p18/p20/p28/p29；注释剥离 p08）。
        assert!(!is_bad_dependency_item("$libs.x.y", &all_off, &ver));
        assert!(!is_bad_dependency_item(
            "ch.qos.logback:logback-classic:1.5.38",
            &all_off,
            &ver
        ));
        assert!(!is_bad_dependency_item(
            "ch.qos.logback:logback-classic:1.5.38 # core",
            &all_off,
            &ver
        ));
        assert!(!is_bad_dependency_item("org.example:lib", &all_off, &ver));
        assert!(!is_bad_dependency_item(
            "com.example:fake-lib:1.0:",
            &all_off,
            &ver
        ));
        assert!(is_bad_dependency_item("kotlin-stdlib", &all_off, &ver));
        assert!(is_bad_dependency_item("a:b:c:d:e", &all_off, &ver));
    }

    #[test]
    fn unknown_key_suggests_nearest_key() {
        let _mock = mock_host("/p");
        let text = "productt:\n  type: jvm/app\n";
        let actions = code_actions_for(PATH, text, sel(0));
        // rename 修复 + missing-product 插入修复（该文本也缺 product）。
        assert_eq!(actions.len(), 2);
        let rename = actions
            .iter()
            .find(|a| a.title == "Rename to 'product'")
            .unwrap();
        let edits = &rename.edits[0].1;
        assert_eq!(edits.len(), 1);
        assert_eq!(
            edits[0].range,
            Range {
                start: Position::new(0, 0),
                end: Position::new(0, 8)
            }
        );
        assert_eq!(edits[0].text, "product");
        assert_eq!(actions[0].edits[0].0, PATH);
    }

    #[test]
    fn edit_distance_over_two_gives_no_guess() {
        let _mock = mock_host("/p");
        let text = "zzzzzzzzz:\n  x: 1\nproduct: jvm/lib\n";
        assert!(code_actions_for(PATH, text, sel(0)).is_empty());
    }

    #[test]
    fn missing_product_inserts_fix_with_exact_range() {
        let _mock = mock_host("/p");
        let text = "dependencies:\n  - $catalog.stdlib\n";
        let actions = code_actions_for(PATH, text, sel(0));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Insert 'product: jvm/lib'");
        let edit = &actions[0].edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.range.end, Position::new(0, 0));
        assert_eq!(edit.text, "product: jvm/lib\n");
    }

    #[test]
    fn valid_module_yaml_has_no_actions_on_non_intention_line() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n";
        // 选区移到无 intention 触发点的行（第 0 行有官方 ExpandShorthand）。
        assert!(code_actions_for(PATH, text, sel(2)).is_empty());
    }

    // ---- ⑪ Maven 坐标清理系列 ----

    #[test]
    fn cleanup_removes_spaces_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor :ktor-core:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove spaces")
            .expect("space fix");
        let edit = &fix.edits[0].1[0];
        // item span：缩进 2 + "- " 2 → 起列 4，item `io.ktor :ktor-core:1.0` 长 22。
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.range.end, Position::new(2, 26));
        assert_eq!(edit.text, "io.ktor:ktor-core:1.0");
    }

    #[test]
    fn cleanup_removes_slashes_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor/ktor:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove slashes")
            .expect("slash fix");
        assert_eq!(&fix.edits[0].1[0].text, "io.ktor.ktor:1.0");
        // 反斜杠同面。
        let text2 = "product: jvm/lib\ndependencies:\n  - g\\a:1.0\n";
        let fix2 = code_actions_for(PATH, text2, sel(2))
            .into_iter()
            .find(|a| a.title == "Remove slashes")
            .expect("backslash fix");
        assert_eq!(&fix2.edits[0].1[0].text, "g.a:1.0");
    }

    #[test]
    fn cleanup_removes_trailing_dots_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor.:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove trailing dots")
            .expect("trailing dots fix");
        assert_eq!(&fix.edits[0].1[0].text, "io.ktor:1.0");
    }

    #[test]
    fn cleanup_chain_is_mutually_exclusive_like_official_validate() {
        // 官方 validate 逐条 return：含空格优先报 Space，不给 Slash/Dots。
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor /ktor .:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
        assert!(titles.contains(&"Remove spaces"), "{titles:?}");
        assert!(!titles.contains(&"Remove slashes"), "{titles:?}");
        assert!(!titles.contains(&"Remove trailing dots"), "{titles:?}");
    }

    #[test]
    fn cleanup_skips_refs_and_clean_items_and_non_dep_lines() {
        let _mock = mock_host("/p");
        // 引用项与干净坐标不触发；description 值含空格非依赖列表不触发。
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n  - io.ktor:ktor:1.0\ndescription: has space\n";
        for line in 2..5u32 {
            let actions = code_actions_for(PATH, text, sel(line));
            assert!(
                !actions.iter().any(|a| a.title.starts_with("Remove spaces")
                    || a.title.starts_with("Remove slashes")
                    || a.title.starts_with("Remove trailing dots")),
                "line {line}: {:?}",
                actions.iter().map(|a| &a.title).collect::<Vec<_>>()
            );
        }
    }

    // ---- P10-W4I：官方 intentions 文本变换子集 ----

    #[test]
    fn expand_product_shorthand_offered() {
        let _mock = mock_host("/p");
        let text = "product: jvm/app\ndependencies:\n  - x:y:z\n";
        let actions = code_actions_for(PATH, text, sel(0));
        let fix = actions
            .iter()
            .find(|a| a.title == "Expand 'product' to full form")
            .expect("scalar product must offer official ExpandShorthand");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.text, "product:\n  type: jvm/app");
    }

    #[test]
    fn collapse_product_block_to_shorthand_offered() {
        let _mock = mock_host("/p");
        let text = "product:\n  type: jvm/app\ndependencies:\n  - x:y:z\n";
        let selection = Range {
            start: Position::new(0, 0),
            end: Position::new(1, 10),
        };
        let actions = code_actions_for(PATH, text, selection);
        let fix = actions
            .iter()
            .find(|a| a.title == "Collapse 'product' to shorthand 'product: jvm/app'")
            .expect("single-key type block must offer official CollapseToShorthand");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.range.end, Position::new(1, 15));
        assert_eq!(edit.text, "product: jvm/app");
    }

    #[test]
    fn collapse_rejected_when_block_has_more_keys() {
        let _mock = mock_host("/p");
        let text = "product:\n  type: jvm/app\n  platforms: [jvm]\n";
        let selection = Range {
            start: Position::new(0, 0),
            end: Position::new(1, 10),
        };
        assert!(code_actions_for(PATH, text, selection).is_empty());
    }
    // temporary probe: which batch-E action fires on the collapse-rejection input
    #[test]
    fn probe_actions_on_multikey_product_block() {
        let _mock = mock_host("/p");
        let text = "product:\n  type: jvm/app\n  platforms: [jvm]\n";
        let selection = Range {
            start: Position::new(0, 0),
            end: Position::new(1, 10),
        };
        for a in code_actions_for(PATH, text, selection) {
            println!("PROBE title: {:?}", a.title);
        }
    }

    #[test]
    fn catalog_reference_resolves_back_to_maven_coordinates() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor.client\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Replace with Maven coordinates 'io.ktor:ktor-client-core:3.2.0'")
            .expect("resolvable catalog ref must offer official ConvertCatalogDependency");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.text, "io.ktor:ktor-client-core:3.2.0");
    }

    #[test]
    fn toml_lib_reference_resolves_back_to_maven_coordinates() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let toml =
            "[libraries]\nktor = { module = \"io.ktor:ktor-client-core\", version = \"3.2.0\" }\n";
        mock.add_file("/proj/libs.versions.toml", toml);
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - $libs.ktor\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            actions
                .iter()
                .any(|a| a.title
                    == "Replace with Maven coordinates 'io.ktor:ktor-client-core:3.2.0'"),
            "toml-resolvable $libs ref must offer the action: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn toml_ref_without_version_gives_no_guess() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/libs.versions.toml",
            "[libraries.ktor]\nmodule = \"io.ktor:ktor-client-core\"\n",
        );
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - $libs.ktor\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn unresolvable_gav_offers_create_catalog_entry() {
        let (_mock, path) = catalog_project("catalog:\n  other: y\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        // Official alias derivation (AmperCreateCatalogIntention /
        // addDependencyToCatalog byte-verified): artifact segment `-`→`.`,
        // not the `group.artifact` full form (#32 review leftover).
        let fix = actions
            .iter()
            .find(|a| {
                a.title
                    == "Create catalog entry 'ktor.client.core' and use '$catalog.ktor.client.core'"
            })
            .expect("unhit GAV with a catalog file must offer official CreateCatalog");
        // 双文件编辑：catalog.yaml 追加条目 + module.yaml 列表项替换。
        assert_eq!(fix.edits.len(), 2);
        assert_eq!(fix.edits[0].0, "/proj/catalog.yaml");
        // catalog: 节已存在 → 条目追加进节内，不带 "catalog:" 前缀。
        assert_eq!(
            fix.edits[0].1[0].text,
            "  ktor.client.core: io.ktor:ktor-client-core:3.2.0\n"
        );
        assert_eq!(fix.edits[1].1[0].text, "$catalog.ktor.client.core");
    }

    #[test]
    fn create_catalog_skipped_when_gav_already_resolves() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Create catalog entry")),
            "existing hit goes through the ③ replace action, not CreateCatalog"
        );
    }

    /// 建 mock 工程：`app/module.yaml` + 模板 `templates/t.module-template.yaml`。
    fn template_project(template: &str) -> (openidea_plugin::mock::MockHost, String) {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/templates/t.module-template.yaml", template);
        (mock, "/proj/app/module.yaml".to_string())
    }

    #[test]
    fn inline_template_offered_without_key_conflicts() {
        let (_mock, path) = template_project("test-dependencies:\n  - $catalog.ktor\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\ndependencies:\n  - x:y:z\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Inline template '//templates/t.module-template.yaml'")
            .expect("conflict-free template must offer official InlineTemplate");
        let edits = &fix.edits[0].1;
        assert_eq!(edits.len(), 2);
        // 编辑一：整行删除 apply 项。
        assert_eq!(edits[0].range.start, Position::new(2, 0));
        assert_eq!(edits[0].range.end, Position::new(3, 0));
        assert_eq!(edits[0].text, "");
        // 编辑二：模板全文追加到文件末尾。
        assert_eq!(edits[1].range.start, Position::new(5, 0));
        assert_eq!(edits[1].text, "test-dependencies:\n  - $catalog.ktor\n");
    }

    #[test]
    fn inline_template_skipped_on_top_key_conflict() {
        let (_mock, path) = template_project("product:\n  type: jvm/lib\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn unreadable_template_gets_reference_fixes_not_inline() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\napply:\n  - //templates/missing.yaml\n";
        let actions = code_actions_for(&path, text, sel(2));
        // InlineTemplate 仍不给（模板不可读），但 dangling 引用触发官方
        // Fix/RemoveTemplateReferenceFix 的 intention 形态（批次2 ⑭）。
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Inline template")),
            "unreadable template must not offer inline: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Remove template reference '//templates/missing.yaml'"),
            "dangling reference must offer Remove: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn non_config_file_has_no_actions() {
        let _mock = mock_host("/p");
        assert!(code_actions_for("/p/Main.kt", "productt:\n", sel(0)).is_empty());
    }

    // ---- Task 8 ③：bad-dependency / 原始 GAV → catalog key 替换 ----

    /// 建 mock 工程：`app/module.yaml` + 根目录 `catalog.yaml`，返回 (mock 句柄, doc 路径)。
    /// mock 是线程本地的，句柄必须由测试持有否则宿主被卸载。
    fn catalog_project(catalog: &str) -> (openidea_plugin::mock::MockHost, String) {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/catalog.yaml", catalog);
        (mock, "/proj/app/module.yaml".to_string())
    }

    // ---- Official ExtractToOtherVersionDependencyQuickFix ----

    #[test]
    fn version_conflict_offers_new_versioned_catalog_entry() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.1.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| {
                a.title
                    == "Create new catalog entry with different version ('ktor.client.core.v310')"
            })
            .expect("version conflict must offer the official extract fix");
        assert_eq!(fix.edits.len(), 2);
        // catalog.yaml appends the versioned alias; the dep becomes $catalog ref.
        assert_eq!(
            fix.edits[0].1[0].text,
            "  ktor.client.core.v310: io.ktor:ktor-client-core:3.1.0\n"
        );
        assert_eq!(fix.edits[1].1[0].text, "$catalog.ktor.client.core.v310");
    }

    #[test]
    fn no_version_conflict_no_extract_fix() {
        // Same version as the entry: no conflict (and no extract fix).
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            !actions.iter().any(|a| a
                .title
                .starts_with("Create new catalog entry with different version")),
            "matching version must not offer the extract fix"
        );
        // Unrelated group:artifact: no conflict either.
        let (_mock, path) = catalog_project("catalog:\n  other: y\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.1.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(!actions.iter().any(|a| {
            a.title
                .starts_with("Create new catalog entry with different version")
        }));
    }

    // ---- Official IgnoreAllModulesInFix ----

    #[test]
    fn ignore_actions_list_module_dir_ancestors() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let path = "/proj/app/module.yaml";
        let actions = ignore_module_actions(path, &[]);
        assert_eq!(
            actions,
            vec![CodeAction {
                title: "Ignore modules in app".into(),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![],
                data: Some("ignore-module:app".into()),
            }]
        );
        // Nested module: one action per ancestor, deepest first.
        mock.add_file("/proj/app/sub/module.yaml", "product: jvm/lib\n");
        let nested = ignore_module_actions("/proj/app/sub/module.yaml", &[]);
        assert_eq!(
            nested.iter().map(|a| a.title.as_str()).collect::<Vec<_>>(),
            vec!["Ignore modules in app/sub", "Ignore modules in app"]
        );
    }

    #[test]
    fn ignore_actions_skip_covered_prefixes_and_root() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/sub/module.yaml", "product: jvm/lib\n");
        // An ignored parent covers the child (official prefix semantics).
        let actions = ignore_module_actions("/proj/app/sub/module.yaml", &["app".to_string()]);
        assert!(actions.is_empty());
        // Root-level module: official skips the project root itself.
        mock.add_file("/proj/module.yaml", "product: jvm/lib\n");
        assert!(ignore_module_actions("/proj/module.yaml", &[]).is_empty());
    }

    #[test]
    fn ignore_helpers_follow_official_semantics() {
        assert!(is_path_ignored("app/sub", &["app".to_string()]));
        assert!(!is_path_ignored("other", &["app".to_string()]));
        assert!(is_path_ignored("appx", &["app".to_string()])); // plain startsWith, as decompiled
        let list = with_ignored_module(with_ignored_module(vec![], "b"), "a");
        assert_eq!(list, vec!["a".to_string(), "b".to_string()]);
        let list = with_ignored_module(list, "a");
        assert_eq!(list, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(
            parse_ignored_modules(Some(r#"["a"]"#)),
            vec!["a".to_string()]
        );
        assert!(parse_ignored_modules(None).is_empty());
        assert!(parse_ignored_modules(Some("not json")).is_empty());
    }

    #[test]
    fn raw_gav_reverse_lookup_suggests_catalog_key() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Use catalog key '$catalog.ktor.client'")
            .expect("GAV must reverse to the declared catalog key");
        let edit = &fix.edits[0].1[0];
        // 整个 item 文本被替换为 $catalog.<key>。
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.text, "$catalog.ktor.client");
    }

    #[test]
    fn artifact_only_catalog_key_also_suggested() {
        let (_mock, path) = catalog_project("catalog:\n  ktor-client-core: x\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:1.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Use catalog key '$catalog.ktor-client-core'"),
            "artifact-segment match must hit: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn gav_without_catalog_hit_gives_no_guess() {
        let (_mock, path) = catalog_project("catalog:\n  unrelated: y\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        // 无命中 → 不做猜测性 key 建议；但官方 CreateCatalog 会建新条目（见 ⑨）。
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Use catalog key")),
            "no wrong-key guess: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn catalog_reference_and_module_ref_get_no_replace_fix() {
        let (_mock, path) = catalog_project("catalog:\n  ktor: y\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn referenced_catalog_keys_in_doc_count_as_vocabulary() {
        // 词表 = 声明键 ∪ 文档内已引用键：文档里已用过的 $catalog.ktor 也可建议。
        let (_mock, path) = catalog_project("catalog:\n  other: y\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - io.ktor:ktor:1\n";
        let actions = code_actions_for(&path, text, sel(3));
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Use catalog key '$catalog.ktor'")
        );
    }

    // ---- 批次2 ⑫：AmperMoveToTemplateIntention ----

    #[test]
    fn move_to_template_offered_and_edits_both_files() {
        let (_mock, path) = template_project("settings:\n  - x:y:1\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\ndependencies:\n  - a:b:1\n";
        let actions = code_actions_for(&path, text, sel(3));
        let fix = actions
            .iter()
            .find(|a| a.title == "Move to template '//templates/t.module-template.yaml'")
            .expect("cursor on a section with an applied template must offer MoveToTemplate");
        // 编辑一：模板 EOF 追加段。
        assert_eq!(fix.edits[0].0, "/proj/templates/t.module-template.yaml");
        assert_eq!(fix.edits[0].1[0].text, "dependencies:\n  - a:b:1\n");
        // 编辑二：module.yaml 删段（段尾 = EOF → 删到文档终点）。
        assert_eq!(fix.edits[1].1[0].range.start, Position::new(3, 0));
        assert_eq!(fix.edits[1].1[0].range.end, Position::new(5, 0));
    }

    #[test]
    fn move_to_template_skipped_when_template_has_key() {
        let (_mock, path) = template_project("dependencies:\n  - c:d:2\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\ndependencies:\n  - a:b:1\n";
        assert!(
            !code_actions_for(&path, text, sel(3))
                .iter()
                .any(|a| a.title.starts_with("Move to template")),
            "template with the same top key must not be offered"
        );
    }

    #[test]
    fn move_to_template_skipped_on_product_and_apply_lines() {
        let (_mock, path) = template_project("settings:\n  - x:y:1\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\ndependencies:\n  - a:b:1\n";
        for line in 0..2u32 {
            assert!(
                !code_actions_for(&path, text, sel(line))
                    .iter()
                    .any(|a| a.title.starts_with("Move to template")),
                "line {line}: product/apply sections must not move"
            );
        }
    }

    // ---- 批次2 ⑬：模板段/元素内联到引用模块 ----

    /// 两模块工程，两个模块都 apply 同一模板。
    fn two_module_template_project(
        template: &str,
        app_yaml: &str,
        web_yaml: &str,
    ) -> openidea_plugin::mock::MockHost {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n  - //web\n");
        mock.add_file("/proj/app/module.yaml", app_yaml);
        mock.add_file("/proj/web/module.yaml", web_yaml);
        mock.add_file("/proj/templates/common.module-template.yaml", template);
        mock
    }

    #[test]
    fn inline_section_goes_into_all_referencing_modules() {
        let _mock = two_module_template_project(
            "dependencies:\n  - io.ktor:ktor-core:1.0\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\n",
        );
        let path = "/proj/templates/common.module-template.yaml".to_string();
        let text = "dependencies:\n  - io.ktor:ktor-core:1.0\n";
        let actions = code_actions_for(&path, text, sel(0));
        let fix = actions
            .iter()
            .find(|a| a.title == "Inline template section 'dependencies' into 2 module(s)")
            .expect("template section must inline into both referencing modules");
        assert_eq!(fix.edits.len(), 3); // 模板删段 + 两个模块
        // 模板删段 [0,2)。
        assert_eq!(fix.edits[0].0, path);
        assert_eq!(fix.edits[0].1[0].range.start, Position::new(0, 0));
        assert_eq!(fix.edits[0].1[0].range.end, Position::new(2, 0));
        // 每个模块：无键 → EOF 追加整段。
        for e in &fix.edits[1..] {
            assert_eq!(e.1[0].text, "dependencies:\n  - io.ktor:ktor-core:1.0\n");
        }
    }

    #[test]
    fn inline_section_skipped_when_a_module_conflicts() {
        // web 的 dependencies 是标量段 → 该模块不可合并 → 整体不给。
        let _mock = two_module_template_project(
            "dependencies:\n  - io.ktor:ktor-core:1.0\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\ndependencies: some-scalar\n",
        );
        let path = "/proj/templates/common.module-template.yaml".to_string();
        let text = "dependencies:\n  - io.ktor:ktor-core:1.0\n";
        assert!(code_actions_for(&path, text, sel(0)).is_empty());
    }

    #[test]
    fn inline_element_appends_to_module_lists_and_keeps_section_head() {
        let _mock = two_module_template_project(
            "dependencies:\n  - io.ktor:ktor-core:1.0\n  - c:d:2\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\ndependencies:\n  - a:b:1\n",
            "product: jvm/app\napply:\n  - //templates/common.module-template.yaml\n",
        );
        let path = "/proj/templates/common.module-template.yaml".to_string();
        let text = "dependencies:\n  - io.ktor:ktor-core:1.0\n  - c:d:2\n";
        // 光标在首个元素（行 1）：段内还有另一元素 → 只删元素、段头保留。
        let actions = code_actions_for(&path, text, sel(1));
        let fix = actions
            .iter()
            .find(|a| a.title == "Inline template element into 2 module(s)")
            .expect("cursor on a list element must offer InlineTemplateElement");
        assert_eq!(fix.edits.len(), 3);
        // 模板只删元素行 [1,2)。
        assert_eq!(fix.edits[0].1[0].range.start, Position::new(1, 0));
        assert_eq!(fix.edits[0].1[0].range.end, Position::new(2, 0));
        // app 模块（已有列表）→ 段尾追加，缩进对齐首项。
        let app_edit = fix
            .edits
            .iter()
            .find(|e| e.0 == "/proj/app/module.yaml")
            .expect("app edit");
        assert_eq!(app_edit.1[0].range.start, Position::new(4, 9));
        assert_eq!(app_edit.1[0].text, "\n  - io.ktor:ktor-core:1.0");
        // web 模块（无键）→ EOF 追加整段。
        let web_edit = fix
            .edits
            .iter()
            .find(|e| e.0 == "/proj/web/module.yaml")
            .expect("web edit");
        assert_eq!(
            web_edit.1[0].text,
            "dependencies:\n  - io.ktor:ktor-core:1.0\n"
        );
    }

    #[test]
    fn inline_from_template_not_offered_on_module_yaml() {
        // ⑬ 只在模板文件上触发；module.yaml 的 apply 项走 ⑩ 全文内联。
        let (_mock, path) = template_project("settings:\n  - x:y:1\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\n";
        assert!(
            !code_actions_for(&path, text, sel(2))
                .iter()
                .any(|a| a.title.contains("Inline template section")),
            "module.yaml must not offer the template-file inline form"
        );
    }

    // ---- 批次2 ⑭：dangling apply 引用修复 ----

    #[test]
    fn template_reference_fix_to_nearest_sibling() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        // 引用差一个字符（编辑距离 1）：dangling。
        mock.add_file(
            "/proj/app/module.yaml",
            "product: jvm/app\napply:\n  - //templates/t.module-template.yam\n",
        );
        mock.add_file(
            "/proj/templates/t.module-template.yaml",
            "settings:\n  - x:y:1\n",
        );
        let path = "/proj/app/module.yaml".to_string();
        let actions = code_actions_for(
            &path,
            "product: jvm/app\napply:\n  - //templates/t.module-template.yam\n",
            sel(2),
        );
        let fix = actions
            .iter()
            .find(|a| a.title == "Fix template reference to '//templates/t.module-template.yaml'")
            .expect("nearest sibling within edit distance 2 must be offered");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.text, "//templates/t.module-template.yaml");
        assert!(
            actions
                .iter()
                .any(|a| a.title.starts_with("Remove template reference"))
        );
        let _ = mock;
    }

    #[test]
    fn dangling_reference_far_from_any_template_gives_no_fix() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/app/module.yaml",
            "product: jvm/app\napply:\n  - //templates/zzzzzz.module-template.yaml\n",
        );
        mock.add_file(
            "/proj/templates/t.module-template.yaml",
            "settings:\n  - x:y:1\n",
        );
        let path = "/proj/app/module.yaml".to_string();
        let actions = code_actions_for(
            &path,
            "product: jvm/app\napply:\n  - //templates/zzzzzz.module-template.yaml\n",
            sel(2),
        );
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Fix template reference")),
            "edit distance > 2 must not guess: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
        assert!(
            actions
                .iter()
                .any(|a| a.title.starts_with("Remove template reference")),
            "Remove is always offered for a dangling reference"
        );
        let _ = mock;
    }

    // ---- 批次2 ⑫⑬⑭：模板文件服务面 ----

    #[test]
    fn missing_product_not_offered_in_template_file() {
        let _mock = mock_host("/p");
        let actions = code_actions_for(
            "/p/t.module-template.yaml",
            "dependencies:\n  - a:b:1\n",
            sel(0),
        );
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Insert 'product")),
            "templates are partial files: no missing-product fix"
        );
    }

    #[test]
    fn template_file_gets_unknown_key_rename() {
        let _mock = mock_host("/p");
        let actions = code_actions_for(
            "/p/t.module-template.yaml",
            "dependenciesa:\n  - a:b:1\n",
            sel(0),
        );
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Rename to 'dependencies'"),
            "template files share the module.yaml schema: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    // ---- 批次2 ⑨ 增强：libs.versions.toml 形态 ----

    #[test]
    fn create_catalog_uses_gradle_versions_catalog_when_present() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/libs.versions.toml",
            "[libraries]\nother = \"y:y:1\"\n",
        );
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| {
                a.title
                    == "Create catalog entry 'ktor-client-core' and use '$libs.ktor.client.core'"
            })
            .expect("libs.versions.toml project must get the official toml-form CreateCatalog");
        // 别名取 artifact 段原形，条目追加进已存在且到 EOF 的 [libraries] 节。
        assert_eq!(fix.edits[0].0, "/proj/libs.versions.toml");
        assert_eq!(
            fix.edits[0].1[0].text,
            "ktor-client-core = \"io.ktor:ktor-client-core:3.2.0\"\n"
        );
        assert_eq!(fix.edits[1].1[0].text, "$libs.ktor.client.core");
        let _ = mock;
    }

    #[test]
    fn create_catalog_skipped_without_any_catalog_file() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Create catalog entry")),
            "SDK 07f28f1 has no file-creation channel: no catalog file, no action"
        );
        let _ = mock;
    }

    // ---- P1 quickfix batch: compose enable, platforms, empty object ----

    fn apply_edit(text: &str, edit: &TextEdit) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let offset = |pos: Position| -> usize {
            let mut off = 0usize;
            for line in lines.iter().take(pos.line as usize) {
                off += line.len() + 1;
            }
            let line = lines.get(pos.line as usize).copied().unwrap_or("");
            off + line
                .char_indices()
                .scan(0usize, |u16off, (b, c)| {
                    let cur = *u16off;
                    *u16off += c.len_utf16();
                    Some((cur, b))
                })
                .find(|(u, _)| *u == pos.character as usize)
                .map(|(_, b)| b)
                .unwrap_or(line.len())
        };
        let s = offset(edit.range.start);
        let e = offset(edit.range.end);
        format!("{}{}{}", &text[..s], edit.text, &text[e..])
    }

    #[test]
    fn enable_compose_actions_edit_settings_compose_enabled() {
        let _mock = mock_host("/p");
        // 1. No settings block: append settings.compose.enabled.
        let text = "product: jvm/app\ndependencies:\n  - $compose.preview\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let support = actions
            .iter()
            .find(|a| a.title == "Enable Compose support")
            .expect("EnableComposeFix");
        let in_module = actions
            .iter()
            .find(|a| a.title == "Enable Compose in module")
            .expect("AmperEnableComposeInModuleQuickFix");
        assert_eq!(support.edits, in_module.edits);
        let updated = apply_edit(text, &support.edits[0].1[0]);
        assert_eq!(
            updated,
            "product: jvm/app\ndependencies:\n  - $compose.preview\nsettings:\n  compose:\n    enabled: true\n"
        );
        // 2. Existing settings block without compose: append under settings.
        let text2 = "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n";
        let actions2 = code_actions_for(PATH, text2, sel(1));
        let fix2 = actions2
            .iter()
            .find(|a| a.title == "Enable Compose support")
            .unwrap();
        let updated2 = apply_edit(text2, &fix2.edits[0].1[0]);
        assert_eq!(
            updated2,
            "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n  compose:\n    enabled: true\n"
        );
        // 3. compose block with version but no enabled: insert enabled child.
        let text3 = "product: jvm/app\nsettings:\n  compose:\n    version: 1.7.5\n";
        let actions3 = code_actions_for(PATH, text3, sel(2));
        let fix3 = actions3
            .iter()
            .find(|a| a.title == "Enable Compose support")
            .unwrap();
        let updated3 = apply_edit(text3, &fix3.edits[0].1[0]);
        assert_eq!(
            updated3,
            "product: jvm/app\nsettings:\n  compose:\n    version: 1.7.5\n    enabled: true\n"
        );
        // 4. compose: disabled scalar: replaced with block.
        let text4 = "product: jvm/app\nsettings:\n  compose: disabled\n";
        let actions4 = code_actions_for(PATH, text4, sel(2));
        let fix4 = actions4
            .iter()
            .find(|a| a.title == "Enable Compose support")
            .unwrap();
        assert_eq!(
            apply_edit(text4, &fix4.edits[0].1[0]),
            "product: jvm/app\nsettings:\n  compose:\n    enabled: true\n"
        );
        // 5. Already enabled: no compose action.
        let text5 = "product: jvm/app\nsettings:\n  compose:\n    enabled: true\n";
        assert!(
            code_actions_for(PATH, text5, sel(0))
                .iter()
                .all(|a| !a.title.contains("Compose"))
        );
    }

    #[test]
    fn add_platforms_to_lib_edits_kmp_lib_product() {
        let _mock = mock_host("/p");
        // Scalar shorthand -> expand to block with platforms template.
        let text = "product: kmp/lib\n";
        let actions = code_actions_for(PATH, text, sel(0));
        let fix = actions
            .iter()
            .find(|a| a.title == "Add platforms to library")
            .expect("AddPlatformsToLibQuickFix");
        assert_eq!(
            apply_edit(text, &fix.edits[0].1[0]),
            "product:\n  type: kmp/lib\n  platforms: [  ]\n"
        );
        // Block form missing platforms -> append after block.
        let text2 = "product:\n  type: kmp/lib\ndescription: x\n";
        let actions2 = code_actions_for(PATH, text2, sel(1));
        let fix2 = actions2
            .iter()
            .find(|a| a.title == "Add platforms to library")
            .unwrap();
        assert_eq!(
            apply_edit(text2, &fix2.edits[0].1[0]),
            "product:\n  type: kmp/lib\n  platforms: [  ]\ndescription: x\n"
        );
        // Empty platforms list -> replaced with template.
        let text3 = "product:\n  type: kmp/lib\n  platforms: []\n";
        let actions3 = code_actions_for(PATH, text3, sel(2));
        let fix3 = actions3
            .iter()
            .find(|a| a.title == "Add platforms to library")
            .unwrap();
        assert_eq!(
            apply_edit(text3, &fix3.edits[0].1[0]),
            "product:\n  type: kmp/lib\n  platforms: [  ]\n"
        );
        // Already has platforms -> no action.
        assert!(
            code_actions_for(
                PATH,
                "product:\n  type: kmp/lib\n  platforms: [jvm]\n",
                sel(1)
            )
            .iter()
            .all(|a| a.title != "Add platforms to library")
        );
    }

    #[test]
    fn add_platforms_to_module_edits_dependency_module() {
        let mock = mock_host("/p");
        mock.add_file("/p/project.yaml", "modules:\n  - app\n  - shared\n");
        mock.add_file(
            "/p/app/module.yaml",
            "product:\n  type: kmp/lib\n  platforms: [jvm, android, ios]\ndependencies:\n  - //shared\n",
        );
        mock.add_file(
            "/p/shared/module.yaml",
            "product:\n  type: kmp/lib\n  platforms: [jvm]\n",
        );
        let text = "product:\n  type: kmp/lib\n  platforms: [jvm, android, ios]\ndependencies:\n  - //shared\n";
        let actions = code_actions_for("/p/app/module.yaml", text, sel(4));
        // android is allowed against a jvm-only dependency (official
        // isAllowedJvmDependencyForAndroid), so only ios is missing.
        let fix = actions
            .iter()
            .find(|a| a.title == "Add platforms [ios] to shared")
            .expect("AddPlatformsToModuleFix");
        assert_eq!(fix.edits[0].0, "/p/shared/module.yaml");
        let dep_text = "product:\n  type: kmp/lib\n  platforms: [jvm]\n";
        assert_eq!(
            apply_edit(dep_text, &fix.edits[0].1[0]),
            "product:\n  type: kmp/lib\n  platforms: [jvm, ios]\n"
        );
        // No missing platforms (android allowed via jvm) -> no action.
        let text2 =
            "product:\n  type: kmp/lib\n  platforms: [jvm, android]\ndependencies:\n  - //shared\n";
        assert!(
            code_actions_for("/p/app/module.yaml", text2, sel(4))
                .iter()
                .all(|a| !a.title.starts_with("Add platforms ["))
        );
    }

    #[test]
    fn set_empty_object_fix_replaces_blank_object_value() {
        let _mock = mock_host("/p");
        // Blank top-level object key (with block consumed? none here) -> `{ }`.
        let text = "product:\n";
        let actions = code_actions_for(PATH, text, sel(0));
        let fix = actions
            .iter()
            .find(|a| a.title == "Set empty object as value")
            .expect("SetEmptyObjectFix");
        assert_eq!(apply_edit(text, &fix.edits[0].1[0]), "product: { }\n");
        // settings: blank with no children -> object.
        let text2 = "description: x\nsettings:\nproduct: jvm/app\n";
        let actions2 = code_actions_for(PATH, text2, sel(1));
        let fix2 = actions2
            .iter()
            .find(|a| a.title == "Set empty object as value")
            .unwrap();
        assert_eq!(
            apply_edit(text2, &fix2.edits[0].1[0]),
            "description: x\nsettings: { }\nproduct: jvm/app\n"
        );
        // Comment is preserved.
        let text3 = "settings: # note\n";
        let actions3 = code_actions_for(PATH, text3, sel(0));
        let fix3 = actions3
            .iter()
            .find(|a| a.title == "Set empty object as value")
            .unwrap();
        assert_eq!(
            apply_edit(text3, &fix3.edits[0].1[0]),
            "settings: { } # note\n"
        );
        // Non-object blank (string) and blank with nested block: no fix.
        assert!(
            code_actions_for(PATH, "description:\n", sel(0))
                .iter()
                .all(|a| a.title != "Set empty object as value")
        );
        assert!(
            code_actions_for(PATH, "product:\n  type: jvm/app\n", sel(0))
                .iter()
                .all(|a| a.title != "Set empty object as value")
        );
        // Nested object key (settings.compose blank, no children).
        let text4 = "product: jvm/app\nsettings:\n  compose:\n    version: 1.0\ndescription: x\n";
        let actions4 = code_actions_for(PATH, text4, sel(2));
        assert!(
            actions4
                .iter()
                .all(|a| a.title != "Set empty object as value"),
            "compose has nested child block, not a missing value"
        );
        let text5 = "product: jvm/app\nsettings:\n  compose:\ndescription: x\n";
        let actions5 = code_actions_for(PATH, text5, sel(2));
        let fix5 = actions5
            .iter()
            .find(|a| a.title == "Set empty object as value")
            .expect("nested object key");
        assert_eq!(
            apply_edit(text5, &fix5.edits[0].1[0]),
            "product: jvm/app\nsettings:\n  compose: { }\ndescription: x\n"
        );
    }
}
