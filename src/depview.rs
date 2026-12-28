//! Batch 7：`kotlin show dependencies` 图形化依赖树视图（原生树视图）。
//!
//! 视图 id `kotlin-dependency-tree`（plugin.toml `[[contributes.views]]`），
//! 与模块树 `kotlin-modules` 共享 `group = "kotlin-toolchain"`，是同一个
//! 右侧工具窗里的 **Kotlin Dependencies** 页签（宿主视图组把同 group 的
//! 视图合并为一个工具窗，`reveal_view` 切换到对应页签）；命令因此不需要
//! 自建第二个工具窗或内容切换状态，返回模块树就是点页签栏的 Kotlin
//! Modules 页签。
//!
//! 按模块分组展示 CLI 的文本依赖树：模块 → 解析范围（source set / scope /
//! platforms）→ 依赖层级。CLI 0.15.0 的 `kotlin show dependencies` 没有
//! JSON/机器可读选项（`--help` 实测），只输出盒式连线文本树；本模块写健壮
//! 的文本树解析（Unicode 盒式连线 + ASCII 容错），解析不了的行原样保留，
//! 不丢弃。
//!
//! 执行：复用现有 `kt-show-*` 家族的 `cli::KOTLIN_PROGRAM` /
//! `cli::SHOW_DEPENDENCIES_OPTIONS` 官方选项表与 `process:kotlin` 授权
//! （已 required，零新增权限）；在 `Views::render` 的一次性拉取里经
//! `Project::run_process` 运行，外面包 `host::begin_task(..., true)` 提供
//! 进度与取消。CLI 失败/超时弹错误通知 + 视图错误节点（不留白屏）；取消
//! 弹提示通知 + 取消节点。
//!
//! 入口：命令 `kt-show-dependency-tree`（无参 → 全项目 `--all-modules`；
//! Kotlin Modules 树右键传入 `module:<相对路径>` → 单模块 `-m <id>`），
//! 命令经 `reveal_view(VIEW_ID)` 切到依赖树页签并重拉；
//! 视图工具栏 refresh 按钮清缓存并重拉；展开/收起态按工程根存 storage；
//! 每次渲染优先用 storage 快照缓存（同工程 + 同查询），配置文件变化时
//! 令缓存失效。查询与快照都按工程根分键，避免多工程窗口串数据。

use crate::cli;
use crate::model;
use openidea_plugin::views::{Body, Button, TreeItem, View, ViewEvent};
use openidea_plugin::{Error, Invocation, NotificationLevel, Project, host};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// plugin.toml 声明的 view id。
pub const VIEW_ID: &str = "kotlin-dependency-tree";
/// plugin.toml 声明的命令 id（命令面板 + Kotlin Modules 树右键）。
pub const COMMAND_ID: &str = "kt-show-dependency-tree";
/// 工具栏刷新按钮 id（宿主的 refresh 机制）。
pub const REFRESH_BUTTON: &str = "refresh";
/// Kotlin Modules 树里模块节点的 key 前缀（`module:<相对路径>`）。
const MODULE_KEY_PREFIX: &str = "module:";

const QUERY_KEY_PREFIX: &str = "kotlin-toolchain/dependency-tree/query/";
const CACHE_KEY_PREFIX: &str = "kotlin-toolchain/dependency-tree/cache/";
const COLLAPSED_KEY_PREFIX: &str = "kotlin-toolchain/dependency-tree/collapsed/";

/// CLI 查询范围：全项目（`--all-modules`）或单个模块（`-m <id>`）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum DepQuery {
    All,
    Module { id: String },
}

impl DepQuery {
    /// 交给 `Project::run_process` 的完整 CLI 参数（固定 `show dependencies`
    /// + 官方选项表里的 `--all-modules` / `-m`）。
    pub fn cli_args(&self) -> Vec<String> {
        let mut args = vec!["show".to_string(), "dependencies".to_string()];
        match self {
            DepQuery::All => args.push("--all-modules".to_string()),
            DepQuery::Module { id } => {
                args.push("-m".to_string());
                args.push(id.clone());
            }
        }
        args
    }

    /// 视图状态栏里展示的命令行摘要。
    pub fn status_text(&self) -> String {
        match self {
            DepQuery::All => "kotlin show dependencies --all-modules".to_string(),
            DepQuery::Module { id } => format!("kotlin show dependencies -m {id}"),
        }
    }
}

fn root_key(root: &str) -> String {
    root.replace('\\', "/").trim_end_matches('/').to_string()
}

/// 每个工程根的查询存储键。
pub fn query_storage_key(root: &str) -> String {
    format!("{QUERY_KEY_PREFIX}{}", root_key(root))
}

/// 每个工程根的 CLI 输出快照存储键。
pub fn cache_storage_key(root: &str) -> String {
    format!("{CACHE_KEY_PREFIX}{}", root_key(root))
}

/// 每个工程根的收起节点集合存储键。
pub fn collapsed_storage_key(root: &str) -> String {
    format!("{COLLAPSED_KEY_PREFIX}{}", root_key(root))
}

/// 读取当前工程根的查询；无记录或坏 JSON 回退全项目。
pub fn load_query(root: &str) -> DepQuery {
    host::storage::get(&query_storage_key(root))
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or(DepQuery::All)
}

/// 保存当前工程根的查询。
pub fn save_query(root: &str, query: &DepQuery) {
    if let Ok(json) = serde_json::to_string(query) {
        let _ = host::storage::set(&query_storage_key(root), &json);
    }
}

/// 删除当前工程根的 CLI 输出快照（配置文件变化/手动刷新后重跑 CLI）。
pub fn invalidate_cache(root: &str) {
    let _ = host::storage::delete(&cache_storage_key(root));
}

/// 当前工程根被收起的节点 key 集合；坏 JSON 视为空集。
pub fn collapsed_keys(root: &str) -> HashSet<String> {
    host::storage::get(&collapsed_storage_key(root))
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
        .map(|v| v.into_iter().collect())
        .unwrap_or_default()
}

fn set_collapsed(root: &str, key: &str, collapsed: bool) {
    let mut keys = collapsed_keys(root);
    if collapsed {
        keys.insert(key.to_string());
    } else {
        keys.remove(key);
    }
    let list: Vec<&String> = keys.iter().collect();
    if let Ok(json) = serde_json::to_string(&list) {
        let _ = host::storage::set(&collapsed_storage_key(root), &json);
    }
}

/// 一次 CLI 调用的快照（存 storage；按工程根分键，查询范围不一致视为失效）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepSnapshot {
    pub query: DepQuery,
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    /// spawn 等进程层错误（不是 CLI 非零退出）。
    pub error: Option<String>,
    pub cancelled: bool,
}

fn load_cache(root: &str, query: &DepQuery) -> Option<DepSnapshot> {
    let json = host::storage::get(&cache_storage_key(root))
        .ok()
        .flatten()?;
    let snap: DepSnapshot = serde_json::from_str(&json).ok()?;
    (snap.query == *query).then_some(snap)
}

fn save_cache(root: &str, snap: &DepSnapshot) {
    if let Ok(json) = serde_json::to_string(snap) {
        let _ = host::storage::set(&cache_storage_key(root), &json);
    }
}

/// 从 Kotlin Modules 树节点 key（`module:<相对路径>`）解析模块 id：读项目
/// 模型，按模块相对路径匹配（`module:.` 对应根模块）；解析不到返回 None。
pub fn resolve_module_id(
    root: &str,
    key: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let rel = key.strip_prefix(MODULE_KEY_PREFIX)?;
    let project = model::read_project(root, read);
    project.modules.into_iter().find_map(|m| {
        let mrel = if m.path.is_empty() {
            "."
        } else {
            m.path.as_str()
        };
        (mrel == rel || m.id == rel).then_some(m.id)
    })
}

/// 命令入口：存查询、清缓存、reveal + refresh 依赖树页签（与模块树同属
/// 一个工具窗；宿主 reveal 负责切到本页签）。无参 → 全项目；arg 是
/// Kotlin Modules 模块节点 key → 该单模块。
pub fn command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let Some(project) = ctx.project() else {
        return Err(Error::Failed(
            "kt-show-dependency-tree needs an open project window".into(),
        ));
    };
    let root = project.root().ok().unwrap_or_default();
    let query = match arg.map(str::trim).filter(|s| !s.is_empty()) {
        None => DepQuery::All,
        Some(key) => {
            let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
            let Some(id) = resolve_module_id(&root, key, &read) else {
                let message = format!(
                    "kt-show-dependency-tree：无法把 {key:?} 解析为当前工程的模块（右键入口传入 module:<相对路径>）"
                );
                host::notify(NotificationLevel::Error, "Kotlin Toolchain", &message);
                return Err(Error::Invalid(message));
            };
            DepQuery::Module { id }
        }
    };
    save_query(&root, &query);
    invalidate_cache(&root);
    host::reveal_view(VIEW_ID)?;
    host::refresh_view(VIEW_ID);
    Ok(Some(format!(
        "opened dependency tree ({})",
        query.status_text()
    )))
}

/// 视图渲染（宿主拉取式）：缓存命中直接渲染，否则跑一次 CLI（begin_task
/// 进度 + 可取消）并写回缓存。失败/取消/空输出都有明确节点，不留白屏。
pub fn render_view(ctx: &Invocation) -> View {
    let Some(project) = ctx.project() else {
        return View::message("打开一个 Kotlin Toolchain 工程以查看依赖树");
    };
    let root = project.root().ok().unwrap_or_default();
    let query = load_query(&root);
    let snap = match load_cache(&root, &query) {
        Some(snap) => snap,
        None => run_cli(&project, &root, &query),
    };
    let collapsed = collapsed_keys(&root);
    build_view(&query, &snap, &collapsed)
}

/// 在 begin_task 作用域里执行 CLI 并生成快照，同时负责失败/取消通知。
fn run_cli(project: &Project, root: &str, query: &DepQuery) -> DepSnapshot {
    let task = host::begin_task("Kotlin Toolchain: resolving dependencies", true);
    task.report(0, None, Some("Running kotlin show dependencies"));
    let args = query.cli_args();
    let outcome = project.run_process(cli::KOTLIN_PROGRAM, &args, None);
    let cancelled = task.is_cancelled() || matches!(outcome, Err(Error::Cancelled));
    let snap = if cancelled {
        DepSnapshot {
            query: query.clone(),
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
        }
    } else {
        match outcome {
            Ok(out) => DepSnapshot {
                query: query.clone(),
                ok: out.status == Some(0),
                stdout: out.stdout,
                stderr: out.stderr,
                error: None,
                cancelled: false,
            },
            Err(e) => DepSnapshot {
                query: query.clone(),
                ok: false,
                stdout: String::new(),
                stderr: String::new(),
                error: Some(e.to_string()),
                cancelled: false,
            },
        }
    };
    if snap.cancelled {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "依赖树加载已取消，点击视图的刷新按钮重试",
        );
    } else if !snap.ok {
        let detail = failure_detail(&snap);
        host::notify(
            NotificationLevel::Error,
            "Kotlin Toolchain: dependency tree",
            &format!("kotlin show dependencies 失败或超时：{detail}"),
        );
    }
    task.report(
        1,
        Some(1),
        Some(if snap.ok {
            "done"
        } else if snap.cancelled {
            "cancelled"
        } else {
            "failed"
        }),
    );
    save_cache(root, &snap);
    snap
}

/// 视图树事件：refresh 清缓存重拉；展开/收起写 storage 并重拉（宿主按
/// 渲染结果里的 expanded 状态显示子节点）。
pub fn handle(view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    match event {
        ViewEvent::Button(id) if id == REFRESH_BUTTON => {
            invalidate_cache(&root);
            host::refresh_view(view);
        }
        ViewEvent::Collapse(key) => {
            set_collapsed(&root, &key, true);
            host::refresh_view(view);
        }
        ViewEvent::Expand(key) => {
            set_collapsed(&root, &key, false);
            host::refresh_view(view);
        }
        _ => {}
    }
    Ok(())
}

// ---- 文本树解析 ----

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepNode {
    pub label: String,
    pub children: Vec<DepNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependencyBlock {
    /// `│ - main` / `│ - scope = COMPILE` / `│ - platforms = [jvm]` 等元数据。
    pub metadata: Vec<String>,
    pub roots: Vec<DepNode>,
    /// 块内解析不了的行（原样保留）。
    pub loose_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModuleSection {
    pub name: String,
    pub blocks: Vec<DependencyBlock>,
    pub loose_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DependencyReport {
    pub modules: Vec<ModuleSection>,
    /// 模块段之外的原始行（CLI 诊断、警告、过滤无匹配提示等）。
    pub messages: Vec<String>,
}

#[derive(Default)]
struct PendingBlock {
    metadata: Vec<String>,
    rows: Vec<(usize, String)>,
    loose: Vec<String>,
}

#[derive(Default)]
struct PendingSection {
    name: String,
    blocks: Vec<PendingBlock>,
    loose: Vec<String>,
}

/// 解析 `kotlin show dependencies` 的文本输出。
///
/// 结构：`Dependencies of module <name>:` 段头 → 若干 `Module <name>` 块
/// （每个解析范围一块，元数据 `│ - ...`）→ 树行（盒式连线 `├───`/`╰───`/
/// `└───` 或 ASCII 容错 `+---`/`` `-- ``，缩进列决定父子）。解析不了的
/// 行按所在位置挂到块/模块/全局消息，原样保留。
pub fn parse_dependencies(stdout: &str) -> DependencyReport {
    let mut sections: Vec<PendingSection> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut si: Option<usize> = None;
    let mut bi: Option<usize> = None;

    for raw_line in stdout.lines() {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(name) = parse_section_header(line) {
            let idx = match sections.iter().position(|s| s.name == name) {
                Some(i) => i,
                None => {
                    sections.push(PendingSection {
                        name: name.to_string(),
                        ..PendingSection::default()
                    });
                    sections.len() - 1
                }
            };
            si = Some(idx);
            bi = None;
            continue;
        }
        if let Some(name) = parse_module_header(line) {
            let sec_idx = match si {
                Some(i) => i,
                None => {
                    sections.push(PendingSection {
                        name: name.to_string(),
                        ..PendingSection::default()
                    });
                    let i = sections.len() - 1;
                    si = Some(i);
                    i
                }
            };
            let sec = &mut sections[sec_idx];
            sec.blocks.push(PendingBlock::default());
            bi = Some(sec.blocks.len() - 1);
            continue;
        }
        if let Some(meta) = parse_metadata_line(line) {
            if let (Some(s), Some(b)) = (si, bi) {
                sections[s].blocks[b].metadata.push(meta);
            } else {
                push_loose(&mut sections, si, bi, &mut messages, line);
            }
            continue;
        }
        if let Some((indent, label)) = parse_tree_row(line) {
            if let (Some(s), Some(b)) = (si, bi) {
                sections[s].blocks[b].rows.push((indent, label));
            } else {
                push_loose(&mut sections, si, bi, &mut messages, line);
            }
            continue;
        }
        push_loose(&mut sections, si, bi, &mut messages, line);
    }

    let mut report = DependencyReport {
        modules: Vec::new(),
        messages,
    };
    for pending in sections {
        let mut section = ModuleSection {
            name: pending.name,
            blocks: Vec::new(),
            loose_lines: pending.loose,
        };
        for block in pending.blocks {
            section.blocks.push(DependencyBlock {
                metadata: block.metadata,
                roots: build_forest(&block.rows),
                loose_lines: block.loose,
            });
        }
        report.modules.push(section);
    }
    report
}

fn push_loose(
    sections: &mut [PendingSection],
    si: Option<usize>,
    bi: Option<usize>,
    messages: &mut Vec<String>,
    line: &str,
) {
    if let (Some(s), Some(b)) = (si, bi) {
        sections[s].blocks[b].loose.push(line.to_string());
    } else if let Some(s) = si {
        sections[s].loose.push(line.to_string());
    } else {
        messages.push(line.to_string());
    }
}

fn parse_section_header(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("Dependencies of module ")?;
    let name = rest.trim_end_matches(':').trim();
    (!name.is_empty()).then_some(name)
}

fn parse_module_header(line: &str) -> Option<&str> {
    if line.starts_with(' ') {
        return None;
    }
    let rest = line.strip_prefix("Module ")?.trim();
    if rest.is_empty() || rest.contains(':') || rest.chars().any(char::is_whitespace) {
        return None;
    }
    Some(rest)
}

fn parse_metadata_line(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if !matches!(first, '│' | '|' | '┃') {
        return None;
    }
    let rest = chars.as_str().trim_start();
    let rest = rest
        .strip_prefix("- ")
        .or_else(|| rest.strip_prefix("• "))?
        .trim();
    (!rest.is_empty()).then(|| rest.to_string())
}

/// 文本树行 → `(缩进列, 标签)`。缩进列取连接符前的可见前缀宽度（空白、
/// 竖向延续线均计入，tab 计 4 列），父子关系由缩进列比较决定，不依赖
/// 固定每级宽度。支持 Unicode 盒式连接符与 ASCII 容错。
pub fn parse_tree_row(line: &str) -> Option<(usize, String)> {
    let chars: Vec<char> = line.chars().collect();
    let mut idx = 0usize;
    let mut indent = 0usize;
    while idx < chars.len() {
        match chars[idx] {
            ' ' => {
                idx += 1;
                indent += 1;
            }
            '\t' => {
                idx += 1;
                indent += 4;
            }
            '│' | '|' | '┃' => {
                idx += 1;
                indent += 1;
            }
            _ => break,
        }
    }
    if idx >= chars.len() {
        return None;
    }
    let connector = chars[idx];
    let box_connector = matches!(
        connector,
        '├' | '╰' | '└' | '╠' | '╚' | '╟' | '┣' | '┗' | '┝' | '┞' | '┖'
    );
    let ascii_connector = matches!(connector, '`' | '+' | '\\' | 'L');
    if !box_connector && !ascii_connector {
        return None;
    }
    let mut i = idx + 1;
    let mut saw_rule = false;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, '─' | '-' | '═' | '=' | '━' | '┄' | '┈') {
            saw_rule = true;
            i += 1;
        } else {
            break;
        }
    }
    if !saw_rule {
        return None;
    }
    while i < chars.len() && chars[i] == ' ' {
        i += 1;
    }
    if i >= chars.len() {
        return None;
    }
    let label: String = chars[i..].iter().collect();
    let label = label.trim_end().to_string();
    (!label.is_empty()).then_some((indent, label))
}

fn build_forest(rows: &[(usize, String)]) -> Vec<DepNode> {
    fn level(
        rows: &[(usize, String)],
        idx: &mut usize,
        parent_indent: Option<usize>,
    ) -> Vec<DepNode> {
        let mut out = Vec::new();
        while *idx < rows.len() {
            let (indent, label) = &rows[*idx];
            if parent_indent.is_some_and(|parent| *indent <= parent) {
                break;
            }
            let node_indent = *indent;
            *idx += 1;
            let children = level(rows, idx, Some(node_indent));
            out.push(DepNode {
                label: label.clone(),
                children,
            });
        }
        out
    }
    let mut idx = 0;
    level(rows, &mut idx, None)
}

/// 解析范围节点的标签：`<source set> · <scope> · <platforms>`（缺项忽略）。
pub fn block_label(metadata: &[String]) -> String {
    if metadata.is_empty() {
        return "dependencies".to_string();
    }
    let source = metadata.iter().find(|m| !m.contains('=')).cloned();
    let scope = metadata
        .iter()
        .find_map(|m| m.strip_prefix("scope = ").map(str::to_string));
    let platforms = metadata
        .iter()
        .find_map(|m| m.strip_prefix("platforms = ").map(str::to_string));
    let mut parts = Vec::new();
    if let Some(s) = source {
        parts.push(s);
    }
    if let Some(s) = scope {
        parts.push(s);
    }
    if let Some(p) = platforms {
        parts.push(p);
    }
    if parts.is_empty() {
        metadata.join(" · ")
    } else {
        parts.join(" · ")
    }
}

// ---- 视图 body 构造 ----

fn first_nonempty_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|l| !l.is_empty())
}

fn failure_detail(snap: &DepSnapshot) -> String {
    if let Some(line) = first_nonempty_line(&snap.stderr) {
        return line.to_string();
    }
    if let Some(err) = snap
        .error
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return err.to_string();
    }
    if let Some(line) = first_nonempty_line(&snap.stdout) {
        return line.to_string();
    }
    "无输出".to_string()
}

fn icon_for_label(label: &str) -> &'static str {
    if label.starts_with("Module ") {
        "module"
    } else {
        "library"
    }
}

/// 由快照构造视图 body：失败 → 错误节点（含 stderr 明细行）；取消 → 取消
/// 节点；成功 → 解析后的依赖树节点；空输出 → 提示节点。`collapsed` 里的
/// 节点以收起态输出（子节点仍保留）。
pub fn build_items(snap: &DepSnapshot, collapsed: &HashSet<String>) -> Vec<TreeItem> {
    if snap.cancelled {
        return vec![TreeItem::new("cancelled", "依赖树加载已取消").detail("点击刷新重试")];
    }
    if !snap.ok || snap.error.is_some() {
        let mut error = TreeItem::new("error", "kotlin show dependencies 失败或超时")
            .detail(&failure_detail(snap));
        let lines: Vec<&str> = snap
            .stderr
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        if !lines.is_empty() {
            error = error.expandable(true);
        }
        let mut items = vec![error];
        for (i, line) in lines.iter().enumerate() {
            items.push(
                TreeItem::new(&format!("error:{i}"), line)
                    .parent("error")
                    .icon("error"),
            );
        }
        return items;
    }

    let report = parse_dependencies(&snap.stdout);
    if report.modules.is_empty() && report.messages.is_empty() {
        return vec![
            TreeItem::new("empty", "没有依赖输出")
                .detail("kotlin show dependencies returned nothing"),
        ];
    }

    let mut items: Vec<TreeItem> = Vec::new();
    let mut seq = 0usize;

    for (mi, section) in report.modules.iter().enumerate() {
        let module_key = format!("module:{mi}");
        let has_children = !section.blocks.is_empty() || !section.loose_lines.is_empty();
        let mut module_item = TreeItem::new(&module_key, &section.name).icon("module");
        if has_children {
            module_item = module_item.expandable(!collapsed.contains(&module_key));
        } else {
            module_item = module_item.expandable(true);
        }
        items.push(module_item);
        if !has_children {
            items.push(
                TreeItem::new(&format!("module:{mi}:none"), "没有依赖")
                    .parent(&module_key)
                    .detail("no resolved dependencies"),
            );
            continue;
        }
        for (bi, block) in section.blocks.iter().enumerate() {
            let block_key = format!("scope:{mi}:{bi}");
            let has_block_children = !block.roots.is_empty() || !block.loose_lines.is_empty();
            let mut block_item = TreeItem::new(&block_key, &block_label(&block.metadata))
                .parent(&module_key)
                .detail(&block.metadata.join(" · "));
            if has_block_children {
                block_item = block_item.expandable(!collapsed.contains(&block_key));
            } else {
                block_item = block_item.expandable(true);
            }
            items.push(block_item);
            if !has_block_children {
                items.push(
                    TreeItem::new(&format!("scope:{mi}:{bi}:none"), "没有依赖")
                        .parent(&block_key)
                        .detail("empty dependency graph"),
                );
            }
            push_forest(&mut items, &block_key, &block.roots, collapsed, &mut seq);
            for (k, line) in block.loose_lines.iter().enumerate() {
                items.push(
                    TreeItem::new(&format!("raw:{mi}:{bi}:{k}"), line)
                        .parent(&block_key)
                        .detail("unparsed output"),
                );
            }
        }
        for (k, line) in section.loose_lines.iter().enumerate() {
            items.push(
                TreeItem::new(&format!("raw:{mi}:section:{k}"), line)
                    .parent(&module_key)
                    .detail("unparsed output"),
            );
        }
    }

    if !report.messages.is_empty() {
        let messages_key = "messages";
        items.push(
            TreeItem::new(messages_key, "Messages")
                .detail("warnings and other kotlin show output")
                .expandable(!collapsed.contains(messages_key)),
        );
        for (i, line) in report.messages.iter().enumerate() {
            items.push(TreeItem::new(&format!("message:{i}"), line).parent(messages_key));
        }
    }
    items
}

fn push_forest(
    items: &mut Vec<TreeItem>,
    parent_key: &str,
    nodes: &[DepNode],
    collapsed: &HashSet<String>,
    seq: &mut usize,
) {
    for node in nodes {
        let key = format!("dep:{}", *seq);
        *seq += 1;
        let mut item = TreeItem::new(&key, &node.label)
            .parent(parent_key)
            .icon(icon_for_label(&node.label));
        if !node.children.is_empty() {
            item = item.expandable(!collapsed.contains(&key));
        }
        items.push(item);
        if !node.children.is_empty() {
            push_forest(items, &key, &node.children, collapsed, seq);
        }
    }
}

/// 由查询与快照构造完整视图（工具栏 refresh 按钮 + 状态行）。
pub fn build_view(query: &DepQuery, snap: &DepSnapshot, collapsed: &HashSet<String>) -> View {
    let status = if snap.cancelled {
        "kotlin show dependencies cancelled".to_string()
    } else if !snap.ok || snap.error.is_some() {
        "kotlin show dependencies failed".to_string()
    } else {
        query.status_text()
    };
    View::new(Body::Tree(build_items(snap, collapsed)))
        .button(Button::new(REFRESH_BUTTON, "Refresh").icon("refresh"))
        .status(&status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Plugin;

    const SAMPLE_OUTPUT: &str = "\
Dependencies of module app:

Module app
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
├─── Module lib
├─── app:main:org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2
│    ╰─── org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2
│         ├─── org.jetbrains:annotations:23.0.0
│         ╰─── org.jetbrains.kotlin:kotlin-stdlib:2.1.0 -> 2.5.0
╰─── app:main:org.jetbrains.kotlin:kotlin-stdlib:2.5.0, implicit
     ╰─── org.jetbrains.kotlin:kotlin-stdlib:2.5.0 (*)

Module app
│ - main
│ - scope = RUNTIME
│ - platforms = [jvm]
╰─── app:main:org.jetbrains.kotlin:kotlin-stdlib:2.5.0, implicit
     ╰─── org.jetbrains.kotlin:kotlin-stdlib:2.5.0 (*)
";

    fn sample_snapshot() -> DepSnapshot {
        DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: SAMPLE_OUTPUT.to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        }
    }

    #[test]
    fn query_cli_args_follow_official_option_table() {
        let all = DepQuery::All.cli_args();
        assert_eq!(all, vec!["show", "dependencies", "--all-modules"]);
        let module = DepQuery::Module { id: "app".into() }.cli_args();
        assert_eq!(module, vec!["show", "dependencies", "-m", "app"]);
        for args in [&all, &module] {
            assert_eq!(args[0], "show");
            assert_eq!(args[1], "dependencies");
            for flag in args.iter().skip(2).filter(|a| a.starts_with('-')) {
                let base = flag.split('=').next().unwrap_or(flag);
                assert!(
                    cli::SHOW_DEPENDENCIES_OPTIONS.flags.contains(&base),
                    "flag {flag} must be in SHOW_DEPENDENCIES_OPTIONS"
                );
            }
        }
        assert_eq!(
            DepQuery::All.status_text(),
            "kotlin show dependencies --all-modules"
        );
        assert_eq!(
            DepQuery::Module { id: "lib".into() }.status_text(),
            "kotlin show dependencies -m lib"
        );
    }

    #[test]
    fn parses_standard_tree_into_blocks_and_nested_nodes() {
        let report = parse_dependencies(SAMPLE_OUTPUT);
        assert!(report.messages.is_empty(), "{:?}", report.messages);
        assert_eq!(report.modules.len(), 1);
        let section = &report.modules[0];
        assert_eq!(section.name, "app");
        assert_eq!(section.blocks.len(), 2);
        let compile = &section.blocks[0];
        assert_eq!(
            compile.metadata,
            vec!["main", "scope = COMPILE", "platforms = [jvm]"]
        );
        assert_eq!(block_label(&compile.metadata), "main · COMPILE · [jvm]");
        assert_eq!(compile.roots.len(), 3);
        assert_eq!(compile.roots[0].label, "Module lib");
        assert!(compile.roots[0].children.is_empty());
        let coroutines = &compile.roots[1];
        assert_eq!(
            coroutines.label,
            "app:main:org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2"
        );
        assert_eq!(coroutines.children.len(), 1);
        let core = &coroutines.children[0];
        assert_eq!(
            core.label,
            "org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2"
        );
        assert_eq!(core.children.len(), 2);
        assert_eq!(core.children[0].label, "org.jetbrains:annotations:23.0.0");
        assert_eq!(
            core.children[1].label,
            "org.jetbrains.kotlin:kotlin-stdlib:2.1.0 -> 2.5.0"
        );
        let implicit = &compile.roots[2];
        assert_eq!(
            implicit.label,
            "app:main:org.jetbrains.kotlin:kotlin-stdlib:2.5.0, implicit"
        );
        assert_eq!(implicit.children.len(), 1);
        assert_eq!(
            implicit.children[0].label,
            "org.jetbrains.kotlin:kotlin-stdlib:2.5.0 (*)"
        );
        assert_eq!(
            block_label(&section.blocks[1].metadata),
            "main · RUNTIME · [jvm]"
        );
    }

    #[test]
    fn parser_tolerates_ascii_and_alternate_box_connectors() {
        let text = "\
Dependencies of module demo:

Module demo
│ - main
│ - scope = COMPILE
+--- root-a
|    `--- child-a
+--- root-b
     \\--- child-b
└─── root-c
";
        let report = parse_dependencies(text);
        let block = &report.modules[0].blocks[0];
        assert_eq!(block.roots.len(), 3);
        assert_eq!(block.roots[0].label, "root-a");
        assert_eq!(block.roots[0].children[0].label, "child-a");
        assert_eq!(block.roots[1].label, "root-b");
        assert_eq!(block.roots[1].children[0].label, "child-b");
        assert_eq!(block.roots[2].label, "root-c");
        assert!(block.loose_lines.is_empty());
    }

    #[test]
    fn parser_handles_very_deep_trees_without_losing_levels() {
        let mut text = String::from("Dependencies of module deep:\n\nModule deep\n│ - main\n");
        for depth in 0..60 {
            text.push_str(&" ".repeat(depth * 5));
            if depth == 0 {
                text.push_str("╰─── level-0\n");
            } else {
                text.push_str("╰─── level-");
                text.push_str(&depth.to_string());
                text.push('\n');
            }
        }
        let report = parse_dependencies(&text);
        let mut node = &report.modules[0].blocks[0].roots[0];
        assert_eq!(node.label, "level-0");
        for depth in 1..60 {
            assert_eq!(node.children.len(), 1, "depth {depth}");
            node = &node.children[0];
            assert_eq!(node.label, format!("level-{depth}"));
        }
        assert!(node.children.is_empty());
    }

    #[test]
    fn parser_keeps_unparsed_lines_messages_and_empty_blocks() {
        let stdout = "\
    ╭─ WEAK WARNING: keep me
    │ → /p/project.yaml:2:3
    ╰─
Dependencies of module app:

Module app
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
╰─── app:main:dep:1.0
     ╰─── dep:1.0
weird unparsed line

Dependencies of module empty:

Module empty
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
";
        let report = parse_dependencies(stdout);
        // Preamble warning lines kept in messages.
        assert!(report.messages.iter().any(|l| l.contains("WEAK WARNING")));
        // A filter that matches nothing prints only this line (no module
        // section): it must not be mistaken for a `Module <name>` block header.
        let filtered = parse_dependencies("Module doesn't depend on no.such:artifact\n");
        assert!(filtered.modules.is_empty());
        assert_eq!(
            filtered.messages,
            vec!["Module doesn't depend on no.such:artifact"]
        );
        assert_eq!(report.modules.len(), 2);
        let app = &report.modules[0];
        assert_eq!(app.blocks[0].loose_lines, vec!["weird unparsed line"]);
        assert_eq!(app.blocks[0].roots.len(), 1);
        let empty = &report.modules[1];
        assert_eq!(empty.name, "empty");
        assert!(empty.blocks[0].roots.is_empty(), "empty dependency graph");
    }

    #[test]
    fn build_items_renders_module_scope_tree_and_keeps_raw_lines() {
        let snap = sample_snapshot();
        let items = build_items(&snap, &HashSet::new());
        let module = items.iter().find(|i| i.key == "module:0").unwrap();
        assert_eq!(module.label, "app");
        assert!(module.expanded);
        let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
        assert_eq!(scope.label, "main · COMPILE · [jvm]");
        assert_eq!(scope.parent.as_deref(), Some("module:0"));
        assert!(scope.expanded);
        let scope2 = items.iter().find(|i| i.key == "scope:0:1").unwrap();
        assert_eq!(scope2.label, "main · RUNTIME · [jvm]");
        let annotations = items
            .iter()
            .find(|i| i.label == "org.jetbrains:annotations:23.0.0")
            .unwrap();
        let core = items
            .iter()
            .find(|i| i.label == "app:main:org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
            .unwrap();
        let middle = items
            .iter()
            .find(|i| i.label == "org.jetbrains.kotlinx:kotlinx-coroutines-core:1.10.2")
            .unwrap();
        assert_eq!(annotations.parent.as_deref(), Some(middle.key.as_str()));
        assert_eq!(middle.parent.as_deref(), Some(core.key.as_str()));
        // Leaf icons and expandable flags.
        assert_eq!(annotations.icon.as_deref(), Some("library"));
        assert!(!annotations.expandable);
        assert!(core.expandable);
        let local = items.iter().find(|i| i.label == "Module lib").unwrap();
        assert_eq!(local.icon.as_deref(), Some("module"));

        // Raw lines inside blocks/sections stay visible as child leaves.
        let raw_snap = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "\
Dependencies of module app:

Module app
│ - main
╰─── app:main:dep:1.0
unparsed inside block
"
            .to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        };
        let items = build_items(&raw_snap, &HashSet::new());
        let raw = items
            .iter()
            .find(|i| i.label == "unparsed inside block")
            .unwrap();
        assert_eq!(raw.parent.as_deref(), Some("scope:0:0"));
    }

    #[test]
    fn build_items_shows_empty_cancelled_and_error_nodes() {
        let empty = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "Dependencies of module app:\n\nModule app\n│ - main\n│ - scope = COMPILE\n"
                .to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        };
        let items = build_items(&empty, &HashSet::new());
        let none = items.iter().find(|i| i.label == "没有依赖").unwrap();
        assert_eq!(none.parent.as_deref(), Some("scope:0:0"));
        let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
        assert!(
            scope.expandable && scope.expanded,
            "empty scope shows its hint"
        );

        let no_output = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "   \n".to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        };
        assert_eq!(
            build_items(&no_output, &HashSet::new())[0].label,
            "没有依赖输出"
        );

        let failed = DepSnapshot {
            query: DepQuery::All,
            ok: false,
            stdout: String::new(),
            stderr: "ERROR: Couldn't find module(s) named: nope\nAvailable modules: - app\n"
                .to_string(),
            error: None,
            cancelled: false,
        };
        let items = build_items(&failed, &HashSet::new());
        assert_eq!(items[0].key, "error");
        assert!(items[0].label.contains("失败或超时"));
        assert_eq!(
            items[0].detail.as_deref(),
            Some("ERROR: Couldn't find module(s) named: nope")
        );
        assert!(items.iter().any(|i| i.parent.as_deref() == Some("error")));

        let cancelled = DepSnapshot {
            query: DepQuery::All,
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
        };
        let items = build_items(&cancelled, &HashSet::new());
        assert_eq!(items[0].key, "cancelled");
        assert!(items[0].label.contains("取消"));
    }

    #[test]
    fn collapsed_keys_hide_expanded_state_but_keep_children() {
        let snap = sample_snapshot();
        let mut collapsed = HashSet::new();
        collapsed.insert("scope:0:0".to_string());
        let items = build_items(&snap, &collapsed);
        let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
        assert!(scope.expandable);
        assert!(!scope.expanded);
        assert!(
            items
                .iter()
                .any(|i| i.parent.as_deref() == Some("scope:0:0")),
            "children still present for re-expand"
        );
    }

    #[test]
    fn build_view_has_refresh_toolbar_and_status() {
        let snap = sample_snapshot();
        let view = build_view(&DepQuery::All, &snap, &HashSet::new());
        assert_eq!(view.toolbar.len(), 1);
        assert_eq!(view.toolbar[0].id, REFRESH_BUTTON);
        assert_eq!(view.toolbar[0].icon.as_deref(), Some("refresh"));
        assert_eq!(
            view.status.as_deref(),
            Some("kotlin show dependencies --all-modules")
        );
        let failed = DepSnapshot {
            query: DepQuery::Module { id: "app".into() },
            ok: false,
            stdout: String::new(),
            stderr: "boom".into(),
            error: None,
            cancelled: false,
        };
        let view = build_view(
            &DepQuery::Module { id: "app".into() },
            &failed,
            &HashSet::new(),
        );
        assert_eq!(
            view.status.as_deref(),
            Some("kotlin show dependencies failed")
        );
    }

    #[test]
    fn resolve_module_id_maps_moduletree_keys() {
        let root = "/p/demo";
        let files = [
            (
                "/p/demo/project.yaml",
                "modules:\n  - //app\n  - //nested/lib\n",
            ),
            ("/p/demo/app/module.yaml", "product: jvm/app\n"),
            ("/p/demo/nested/lib/module.yaml", "product: jvm/lib\n"),
        ];
        let read = |path: &str| {
            files
                .iter()
                .find(|(f, _)| *f == path)
                .map(|(_, text)| (*text).to_string())
        };
        assert_eq!(
            resolve_module_id(root, "module:app", &read).as_deref(),
            Some("app")
        );
        assert_eq!(
            resolve_module_id(root, "module:nested/lib", &read).as_deref(),
            Some("lib")
        );
        assert_eq!(resolve_module_id(root, "root", &read), None);
        assert_eq!(resolve_module_id(root, "module:missing", &read), None);
    }

    #[test]
    fn plugin_toml_declares_shared_group_view_command_and_view_item_menu() {
        let toml = include_str!("../plugin.toml");
        // Both trees are tabs of one grouped tool window (contributes.views.group):
        // the dependency tree is a tab, not a second tool window.
        let views = crate::moduletree::view_declarations();
        assert_eq!(
            views.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            vec![
                crate::moduletree::VIEW_ID,
                VIEW_ID,
                crate::showview::VIEW_ID
            ],
            "one grouped tool window holds the three tree views as tabs"
        );
        let viewer = &views[1];
        assert_eq!(viewer.title, "Kotlin Dependencies");
        assert_eq!(viewer.location, "right");
        assert!(
            viewer.group.is_some(),
            "dependency tree view must declare a group"
        );
        assert_eq!(
            viewer.group, views[0].group,
            "dependency tree tab must share the module tree's group"
        );
        // Command declaration.
        let commands = toml
            .split("[[contributes.commands]]")
            .skip(1)
            .find(|block| block.contains("id = \"kt-show-dependency-tree\""))
            .expect("plugin.toml declares kt-show-dependency-tree command");
        assert!(
            commands.contains("title = \"Kotlin Toolchain: Show Dependency Tree\""),
            "{commands}"
        );
        // viewItem.context menu bound to the Kotlin Modules view and module items only.
        let menu = toml
            .split("[[contributes.menus]]")
            .skip(1)
            .find(|block| {
                block.contains("menu = \"viewItem.context\"")
                    && block.contains("command = \"kt-show-dependency-tree\"")
            })
            .expect("plugin.toml declares viewItem.context menu for kt-show-dependency-tree");
        assert!(menu.contains("view = \"kotlin-modules\""), "{menu}");
        assert!(menu.contains("when = \"viewItemKind == module\""), "{menu}");
    }

    // ---- host integration (mock) ----

    fn view_mock(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
        mock.set_project_root(Some(root));
        mock.add_file(
            &format!("{root}/project.yaml"),
            "modules:\n  - //app\n  - //lib\n",
        );
        mock.add_file(&format!("{root}/app/module.yaml"), "product: jvm/app\n");
        mock.add_file(&format!("{root}/lib/module.yaml"), "product: jvm/lib\n");
        mock
    }

    #[test]
    fn command_selects_module_query_and_reveals_view() {
        let mock = view_mock("/p/cmd");
        let mut m = crate::Main::default();
        let out = m
            .run_command(COMMAND_ID, &mock.invocation(), Some("module:app"))
            .unwrap();
        assert!(out.unwrap_or_default().contains("opened dependency tree"));
        assert_eq!(load_query("/p/cmd"), DepQuery::Module { id: "app".into() });
        assert_eq!(mock.revealed_views(), vec![VIEW_ID.to_string()]);
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
        assert!(
            mock.process_runs().is_empty(),
            "CLI runs on view render, not command"
        );

        // No argument → all modules.
        m.run_command(COMMAND_ID, &mock.invocation(), None).unwrap();
        assert_eq!(load_query("/p/cmd"), DepQuery::All);

        // Unknown/foreign keys are rejected without revealing the view.
        let before = mock.revealed_views().len();
        let err = m
            .run_command(COMMAND_ID, &mock.invocation(), Some("module:missing"))
            .unwrap_err();
        assert!(err.to_string().contains("module:missing"), "{err}");
        assert_eq!(mock.revealed_views().len(), before);
    }

    #[test]
    fn render_runs_cli_caches_and_refresh_button_reruns() {
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/render");
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let calls_for_handler = calls.clone();
        mock.on_process("kotlin", move |_args, _stdin| {
            *calls_for_handler.borrow_mut() += 1;
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        save_query("/p/render", &DepQuery::All);
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Tree(items) => {
                assert!(items.iter().any(|i| i.label == "app"));
                assert!(items.iter().any(|i| i.label == "Module lib"));
            }
            other => panic!("expected tree, got {other:?}"),
        }
        assert_eq!(calls.borrow().clone(), 1);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(runs[0].args, vec!["show", "dependencies", "--all-modules"]);
        // begin_task progress/cancel scope was used and ended.
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert!(
            tasks[0].title.contains("dependencies"),
            "{}",
            tasks[0].title
        );
        assert!(tasks[0].ended);
        assert_eq!(tasks[0].reports.last().map(|r| r.0), Some(1));

        // Second render hits the storage cache (no new CLI run).
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(calls.borrow().clone(), 1);

        // Refresh button invalidates the cache and asks the host to re-render.
        m.handle(
            VIEW_ID,
            ViewEvent::Button(REFRESH_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(calls.borrow().clone(), 2);
    }

    #[test]
    fn render_single_module_query_passes_minus_m_module_id() {
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/single");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        save_query("/p/single", &DepQuery::Module { id: "lib".into() });
        let mut m = crate::Main::default();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].args, vec!["show", "dependencies", "-m", "lib"]);
    }

    #[test]
    fn render_failure_and_cancel_are_visible_with_notifications() {
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/fail");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: "ERROR: Couldn't find module(s) named: nope\nAvailable modules: - app\n"
                    .to_string(),
            })
        });
        let mut m = crate::Main::default();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Tree(items) => {
                assert_eq!(items[0].key, "error");
                assert!(items[0].label.contains("失败或超时"));
                assert!(items.iter().any(|i| i.label == "Available modules: - app"
                    && i.parent.as_deref() == Some("error")));
            }
            other => panic!("expected tree, got {other:?}"),
        }
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Error);
        assert!(notes[0].body.contains("失败或超时"), "{}", notes[0].body);
        assert!(
            notes[0]
                .body
                .contains("ERROR: Couldn't find module(s) named: nope")
        );

        // Spawn-level cancellation → cancelled node + info notification.
        invalidate_cache("/p/fail");
        let cancel_mock = view_mock("/p/cancel");
        cancel_mock.on_process("kotlin", |_args, _stdin| Err(Error::Cancelled));
        let mut m2 = crate::Main::default();
        let view = m2.render(VIEW_ID, None, &cancel_mock.invocation()).unwrap();
        match view.body {
            Body::Tree(items) => assert_eq!(items[0].key, "cancelled"),
            other => panic!("expected tree, got {other:?}"),
        }
        let notes = cancel_mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Info);
        assert!(notes[0].body.contains("取消"), "{}", notes[0].body);
    }

    #[test]
    fn collapse_expand_roundtrip_through_storage_and_refresh() {
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/collapse");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        m.handle(
            VIEW_ID,
            ViewEvent::Collapse("scope:0:0".to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(collapsed_keys("/p/collapse").contains("scope:0:0"));
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Tree(items) => {
                let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
                assert!(scope.expandable && !scope.expanded);
            }
            other => panic!("expected tree, got {other:?}"),
        }
        m.handle(
            VIEW_ID,
            ViewEvent::Expand("scope:0:0".to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(!collapsed_keys("/p/collapse").contains("scope:0:0"));
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
    }

    #[test]
    fn both_tabs_render_in_one_grouped_window_and_reveal_switches_tabs() {
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/tabs");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();

        // Default tab: the module tree, without running the CLI.
        let modules = m
            .render(crate::moduletree::VIEW_ID, None, &mock.invocation())
            .unwrap();
        match modules.body {
            Body::Tree(items) => {
                assert!(items.iter().any(|i| i.label == "app"));
                assert!(items.iter().any(|i| i.label == "lib"));
            }
            other => panic!("expected module tree, got {other:?}"),
        }
        assert!(mock.process_runs().is_empty());

        // The command reveals the dependency-tree tab of the same tool window.
        m.run_command(COMMAND_ID, &mock.invocation(), Some("module:app"))
            .unwrap();
        assert_eq!(mock.revealed_views(), vec![VIEW_ID.to_string()]);
        let deps = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match deps.body {
            Body::Tree(items) => {
                assert!(items.iter().any(|i| i.label == "app"));
                assert!(items.iter().any(|i| i.label == "Module lib"));
            }
            other => panic!("expected dependency tree, got {other:?}"),
        }

        // Switching back to the Kotlin Modules tab still renders the module
        // tree (both view ids stay live in the one grouped tool window).
        let modules_again = m
            .render(crate::moduletree::VIEW_ID, None, &mock.invocation())
            .unwrap();
        match modules_again.body {
            Body::Tree(items) => assert!(items.iter().any(|i| i.label == "app")),
            other => panic!("expected module tree, got {other:?}"),
        }
    }

    #[test]
    fn no_project_renders_message_instead_of_blank() {
        use openidea_plugin::views::Views;
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Message(msg) => assert!(msg.contains("Kotlin Toolchain")),
            other => panic!("expected message, got {other:?}"),
        }
        assert!(mock.process_runs().is_empty());
    }
}
