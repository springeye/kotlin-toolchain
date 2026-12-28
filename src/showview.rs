//! Show 家族结构化视图（issue #8 P10 收尾项，2026-12-28 恢复）：把
//! `kotlin show <sub>` 的 CLI 输出解析为右侧工具窗的原生树。
//!
//! 视图 id `kotlin-show`（plugin.toml `[[contributes.views]]`），与
//! `kotlin-modules` / `kotlin-dependency-tree` 共享 `group =
//! "kotlin-toolchain"`，是同一工具窗的第三个页签 **Kotlin Show**。
//!
//! 子命令覆盖：modules / tasks / dependencies / settings / checks /
//! commands（2026-12-28 补全，全部 6 个 `kotlin show` 子命令均可在视图内
//! 查看；既有 `kt-show-*` 日志 tab 薄转发命令保持不变，两类入口并存）。
//!
//! CLI 0.15.0 输出格式为 2026-12-28 本机 CLI 字节级实测
//! （`kotlin-cli-0.15.0`，临时工程 `kotlin init --from-template jvm-cli` 与
//! 双模块工程）：
//! - `show modules`：默认盒式表格 `│ Name │ Type │ Short description │`
//!   （`--format plain` 只输出名字；`--fields` 可选
//!   name/type/platforms/shortdesc/description——本视图用默认表）。
//! - `show tasks`：`task :module:name -> dep1, dep2` 行（无选项）。
//! - `show dependencies`：`Dependencies of module X:` + `Module` 块 + 盒式
//!   连线树——与 `src/depview.rs` 已有的 0.15.0 解析一致，直接复用其解析器。
//! - `show settings -a`（实测 `-m/--module` 不给时会进入交互选择，视图内
//!   固定 `-a/--all-modules`，选项在 `SHOW_SETTINGS_OPTIONS` 表内）：按模块
//!   分段 `Module: <name>` + 顶层 `<settings>@<platform>:` YAML 行文本。
//! - `show checks` / `show commands`（`-m/--module`、`--plugin`、
//!   `--format`，选项在 `SHOW_REPORT_OPTIONS` 表内，本视图均不传）：默认
//!   盒式表格（`│ Check name │ ID of the plugin … │`）；commands 无自定义
//!   命令时输出一行 `No custom commands found in the project.`（实测空态）。
//!
//! 节点交互：Modules 报表的模块行双击（`ViewEvent::Activate`，与模块树
//! `moduletree.rs` 同通道）打开对应 `module.yaml`；其余报表的 Activate
//! 忽略（无对应文件语义，宿主不支持的不硬造）。
//!
//! 命令 id 冲突处理：`kt-show-modules` / `kt-show-tasks` 等已被 Batch D 的
//! 日志 tab 薄转发命令占用，本视图的命令用 `-view` 后缀：
//! `kt-show-modules-view` / `kt-show-tasks-view` / `kt-show-deps-view` /
//! `kt-show-settings-view` / `kt-show-checks-view` / `kt-show-commands-view`。
//! 命令行为：记录页签状态（按工程根分键存 storage）→ `reveal_view` 切到
//! 本页签 → `refresh_view` 重拉。
//!
//! 执行：复用 `cli::KOTLIN_PROGRAM` 与 `process:kotlin` 授权（required 已含，
//! 零新增权限）；渲染时缓存未命中才跑 CLI（`host::begin_task` 进度 +
//! 取消），失败/取消/空输出都有明确节点；配置文件变化时由 lib.rs 失效
//! 缓存。缓存**按报表分 key**（`cache/<root>/<subcommand>`）：页签切换
//! 与 `-view` 命令不清缓存——已看过的报表即时切换，首次打开某报表才跑
//! 一次 CLI；Refresh 只重跑当前报表；配置文件变化失效全部 6 个报表。
//! 页签切换用工具栏按钮（Modules / Tasks / Dependencies / Settings /
//! Checks / Commands + Refresh；宿主 PluginView 对工具栏按钮逐个 map 渲染、
//! 无数量上限，SDK views.wit `toolbar: list<button>` 亦无上限，7 按钮直接
//! 平铺）。

use crate::cli;
use crate::depview;
use openidea_plugin::views::{Body, Button, TreeItem, View, ViewEvent};
use openidea_plugin::{Error, Invocation, NotificationLevel, Project, host};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// plugin.toml 声明的 view id。
pub const VIEW_ID: &str = "kotlin-show";
/// 工具栏刷新按钮 id。
pub const REFRESH_BUTTON: &str = "refresh";
/// 工具栏页签切换按钮 id。
pub const TAB_MODULES_BUTTON: &str = "tab-modules";
pub const TAB_TASKS_BUTTON: &str = "tab-tasks";
pub const TAB_DEPS_BUTTON: &str = "tab-deps";
pub const TAB_SETTINGS_BUTTON: &str = "tab-settings";
pub const TAB_CHECKS_BUTTON: &str = "tab-checks";
pub const TAB_COMMANDS_BUTTON: &str = "tab-commands";

/// Modules 报表模块行节点的 key 前缀（`module:<模块名>`；Activate 时解析
/// 模块名并打开其 module.yaml）。依赖页签的 `module:<序号>` 节点不会命中
/// （其余为纯数字，Activate 分支忽略）。
const MODULE_ROW_PREFIX: &str = "module:";

/// 缓存未命中时后台加载报表的一次性定时器 id（`Event::Timer` 回
/// `showview::load_current_tab`，接线见 lib.rs handle_events）。
pub const LOAD_TIMER_ID: &str = "kt-show-load";
/// 后台加载延迟（宿主 `events.schedule` 最小 250ms，见 lib.rs
/// STRUCT_OPEN_DELAY_MS 同源约束）。
const LOAD_DELAY_MS: u32 = 250;

const TAB_KEY_PREFIX: &str = "kotlin-toolchain/show/tab/";
const CACHE_KEY_PREFIX: &str = "kotlin-toolchain/show/cache/";
const COLLAPSED_KEY_PREFIX: &str = "kotlin-toolchain/show/collapsed/";

/// 视图覆盖的 `kotlin show` 子命令（真实 CLI 词）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowCommand {
    /// `kotlin show modules` — 模块清单表。
    Modules,
    /// `kotlin show tasks` — 任务列表与依赖。
    Tasks,
    /// `kotlin show dependencies` — 依赖图（复用 depview 解析器）。
    Dependencies,
    /// `kotlin show settings -a` — 每模块生效配置（YAML 文本）。
    Settings,
    /// `kotlin show checks` — 可用检查表。
    Checks,
    /// `kotlin show commands` — 自定义命令清单。
    CustomCommands,
}

impl ShowCommand {
    /// 交给 `Project::run_process` 的完整 CLI 参数（全部落在本子命令的
    /// 官方选项表 `cli::SHOW_MODULES_OPTIONS` / `NO_OPTIONS` /
    /// `SHOW_DEPENDENCIES_OPTIONS` / `SHOW_SETTINGS_OPTIONS` /
    /// `SHOW_REPORT_OPTIONS` 内；settings 固定 `-a`（否则 CLI 进入交互
    /// 选择）、dependencies 固定 `--all-modules`（0.15.0 实测：不给模块过滤
    /// 会报 "Please specify the module(s) to inspect…"，与 depview 一致
    /// 查看全模块）。
    pub fn cli_args(self) -> Vec<String> {
        let mut args = match self {
            ShowCommand::Modules => vec!["modules".to_string()],
            ShowCommand::Tasks => vec!["tasks".to_string()],
            ShowCommand::Dependencies => {
                vec!["dependencies".to_string(), "--all-modules".to_string()]
            }
            ShowCommand::Settings => vec!["settings".to_string(), "-a".to_string()],
            ShowCommand::Checks => vec!["checks".to_string()],
            ShowCommand::CustomCommands => vec!["commands".to_string()],
        };
        args.insert(0, "show".to_string());
        args
    }

    /// 状态栏里展示的命令行摘要。
    pub fn status_text(self) -> String {
        match self {
            ShowCommand::Modules => "kotlin show modules".into(),
            ShowCommand::Tasks => "kotlin show tasks".into(),
            ShowCommand::Dependencies => "kotlin show dependencies --all-modules".into(),
            ShowCommand::Settings => "kotlin show settings -a".into(),
            ShowCommand::Checks => "kotlin show checks".into(),
            ShowCommand::CustomCommands => "kotlin show commands".into(),
        }
    }

    /// 子命令词（错误节点文案用）。
    pub fn subcommand(self) -> &'static str {
        match self {
            ShowCommand::Modules => "modules",
            ShowCommand::Tasks => "tasks",
            ShowCommand::Dependencies => "dependencies",
            ShowCommand::Settings => "settings",
            ShowCommand::Checks => "checks",
            ShowCommand::CustomCommands => "commands",
        }
    }
}

/// Maps a `[[contributes.commands]]` id to the show subcommand it reveals.
pub fn command_for_id(id: &str) -> Option<ShowCommand> {
    match id {
        "kt-show-modules-view" => Some(ShowCommand::Modules),
        "kt-show-tasks-view" => Some(ShowCommand::Tasks),
        "kt-show-deps-view" => Some(ShowCommand::Dependencies),
        "kt-show-settings-view" => Some(ShowCommand::Settings),
        "kt-show-checks-view" => Some(ShowCommand::Checks),
        "kt-show-commands-view" => Some(ShowCommand::CustomCommands),
        _ => None,
    }
}

fn root_key(root: &str) -> String {
    root.replace('\\', "/").trim_end_matches('/').to_string()
}

fn tab_storage_key(root: &str) -> String {
    format!("{TAB_KEY_PREFIX}{}", root_key(root))
}

fn cache_storage_key(root: &str, query: ShowCommand) -> String {
    // 每个报表一份快照：切页签不再互相清缓存，切回已看过的报表即时渲染。
    format!(
        "{CACHE_KEY_PREFIX}{}/{}",
        root_key(root),
        query.subcommand()
    )
}

/// 旧版单 key 缓存（每根只存当前报表），无历史包袱：失效时顺手清理。
fn legacy_cache_storage_key(root: &str) -> String {
    format!("{CACHE_KEY_PREFIX}{}", root_key(root))
}

fn collapsed_storage_key(root: &str) -> String {
    format!("{COLLAPSED_KEY_PREFIX}{}", root_key(root))
}

/// 读取当前工程根的页签；无记录或坏 JSON 回退 Modules。
pub fn load_tab(root: &str) -> ShowCommand {
    host::storage::get(&tab_storage_key(root))
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<ShowCommand>(&json).ok())
        .unwrap_or(ShowCommand::Modules)
}

/// 保存当前工程根的页签。
pub fn save_tab(root: &str, cmd: ShowCommand) {
    if let Ok(json) = serde_json::to_string(&cmd) {
        let _ = host::storage::set(&tab_storage_key(root), &json);
    }
}

/// 删除当前工程根**全部 6 个报表**的 CLI 输出快照（配置文件变化时由
/// lib.rs 调用：语义不变——配置变了所有报表都要重跑）。旧版单 key 一并
/// 清理。页签切换与 Refresh **不走这里**（Refresh 只清当前报表）。
pub fn invalidate_cache(root: &str) {
    for query in [
        ShowCommand::Modules,
        ShowCommand::Tasks,
        ShowCommand::Dependencies,
        ShowCommand::Settings,
        ShowCommand::Checks,
        ShowCommand::CustomCommands,
    ] {
        let _ = host::storage::delete(&cache_storage_key(root, query));
    }
    let _ = host::storage::delete(&legacy_cache_storage_key(root));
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

/// 一次 CLI 调用的快照（按报表分 key 存 storage）。`args` 记录生成快照
/// 时的 CLI 参数：加载命中要求参数与当前 `query.cli_args()` 一致，插件
/// 升级改变参数（如 dependencies 补 `--all-modules`）后旧快照自动失效，不
/// 会在新版本里继续展示旧参数的错误结果。旧格式 JSON 无 `args` 字段 →
/// serde 默认空 Vec → 永不命中，下次加载自动重新生成。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowSnapshot {
    pub query: ShowCommand,
    #[serde(default)]
    pub args: Vec<String>,
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    /// spawn 等进程层错误（不是 CLI 非零退出）。
    pub error: Option<String>,
    pub cancelled: bool,
}

fn load_cache(root: &str, query: ShowCommand) -> Option<ShowSnapshot> {
    let json = host::storage::get(&cache_storage_key(root, query))
        .ok()
        .flatten()?;
    let snap: ShowSnapshot = serde_json::from_str(&json).ok()?;
    (snap.query == query && snap.args == query.cli_args()).then_some(snap)
}

fn save_cache(root: &str, snap: &ShowSnapshot) {
    if let Ok(json) = serde_json::to_string(snap) {
        let _ = host::storage::set(&cache_storage_key(root, snap.query), &json);
    }
}

/// 命令入口：记录页签、reveal + refresh 视图页签。**不清缓存**——目标
/// 报表已有快照（同会话看过/刷新过）则渲染直接命中，秒开；没有才在
/// render 时跑一次 CLI。配置文件变化由 lib.rs 的 invalidate_cache 统一
/// 失效，这里不做重复失效。
pub fn command(ctx: &Invocation, cmd: ShowCommand) -> Result<Option<String>, Error> {
    let Some(project) = ctx.project() else {
        return Err(Error::Failed(format!(
            "{} needs an open project window",
            command_id_of(cmd)
        )));
    };
    let root = project.root().ok().unwrap_or_default();
    save_tab(&root, cmd);
    host::reveal_view(VIEW_ID)?;
    host::refresh_view(VIEW_ID);
    Ok(Some(format!("opened Kotlin Show ({})", cmd.status_text())))
}

fn command_id_of(cmd: ShowCommand) -> &'static str {
    match cmd {
        ShowCommand::Modules => "kt-show-modules-view",
        ShowCommand::Tasks => "kt-show-tasks-view",
        ShowCommand::Dependencies => "kt-show-deps-view",
        ShowCommand::Settings => "kt-show-settings-view",
        ShowCommand::Checks => "kt-show-checks-view",
        ShowCommand::CustomCommands => "kt-show-commands-view",
    }
}

/// 视图渲染（宿主拉取式）：**永不跑 CLI**——缓存命中直接渲染；未命中
/// 则调度一次性定时器（`LOAD_TIMER_ID` → `load_current_tab` 在后台跑
/// CLI），立即返回 Loading 占位视图（同 7 按钮工具栏 + 加载节点 + 状态
/// 行），切换永远不被 JVM 启动（数秒）挂住。调度失败（宿主不支持
/// `events.schedule`）时回退同步 `run_cli`，保证功能不空白。失败/取消/
/// 空输出的快照同样缓存，Refresh 才重试。
pub fn render_view(ctx: &Invocation) -> View {
    let Some(project) = ctx.project() else {
        return View::message("打开一个 Kotlin Toolchain 工程以查看 show 报表");
    };
    let root = project.root().ok().unwrap_or_default();
    let query = load_tab(&root);
    let Some(snap) = load_cache(&root, query) else {
        if let Err(e) = host::schedule(LOAD_TIMER_ID, LOAD_DELAY_MS) {
            // 回退：宿主不支持调度就同步拉取（旧语义），不空白卡死。
            eprintln!("[kc-show] schedule {LOAD_TIMER_ID} failed: {e}");
            let snap = run_cli(&project, &root, query);
            let collapsed = collapsed_keys(&root);
            return build_view(query, &snap, &collapsed);
        }
        return loading_view(query);
    };
    let collapsed = collapsed_keys(&root);
    build_view(query, &snap, &collapsed)
}

/// Loading 占位视图：与正式视图同 7 按钮工具栏（切换/刷新随时可用），
/// 状态行与树节点标明正在加载的报表。
fn loading_view(query: ShowCommand) -> View {
    let status = format!("loading {}…", query.status_text());
    View::new(Body::Tree(vec![
        TreeItem::new("loading", &format!("加载中：{}…", query.status_text()))
            .detail("the CLI runs in the background; the view refreshes when done"),
    ]))
    .button(Button::new(TAB_MODULES_BUTTON, "Modules"))
    .button(Button::new(TAB_TASKS_BUTTON, "Tasks"))
    .button(Button::new(TAB_DEPS_BUTTON, "Dependencies"))
    .button(Button::new(TAB_SETTINGS_BUTTON, "Settings"))
    .button(Button::new(TAB_CHECKS_BUTTON, "Checks"))
    .button(Button::new(TAB_COMMANDS_BUTTON, "Commands"))
    .button(Button::new(REFRESH_BUTTON, "Refresh").icon("refresh"))
    .status(&status)
}

/// 定时器回调（lib.rs `Event::Timer(LOAD_TIMER_ID)`）：当前页签报表缓存
/// 仍缺失才跑 CLI（begin_task 进度 + 可取消 + 失败/取消通知 + 写缓存），
/// 然后 `refresh_view` 让视图换成本报表的树。触发时缓存已存在（如用户
/// 已切到别的报表且那份已缓存）则不动、不刷新。重入安全：CLI 只在缓存
/// 缺失时运行。
pub fn load_current_tab(ctx: &Invocation) {
    let Some(project) = ctx.project() else {
        return;
    };
    let root = project.root().ok().unwrap_or_default();
    let query = load_tab(&root);
    if load_cache(&root, query).is_some() {
        return;
    }
    run_cli(&project, &root, query);
    host::refresh_view(VIEW_ID);
}

/// 在 begin_task 作用域里执行 CLI 并生成快照，同时负责失败/取消通知。
fn run_cli(project: &Project, root: &str, query: ShowCommand) -> ShowSnapshot {
    let task = host::begin_task("Kotlin Toolchain: running kotlin show", true);
    task.report(0, None, Some(&query.status_text()));
    let args = query.cli_args();
    let outcome = project.run_process(cli::KOTLIN_PROGRAM, &args, None);
    let cancelled = task.is_cancelled() || matches!(outcome, Err(Error::Cancelled));
    let snap = if cancelled {
        ShowSnapshot {
            query,
            args,
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
        }
    } else {
        match outcome {
            Ok(out) => ShowSnapshot {
                query,
                args,
                ok: out.status == Some(0),
                stdout: out.stdout,
                stderr: out.stderr,
                error: None,
                cancelled: false,
            },
            Err(e) => ShowSnapshot {
                query,
                args,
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
            "show 报表加载已取消，点击视图的刷新按钮重试",
        );
    } else if !snap.ok {
        host::notify(
            NotificationLevel::Error,
            "Kotlin Toolchain: show",
            &format!(
                "{} 失败或超时：{}",
                query.status_text(),
                failure_detail(&snap)
            ),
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

/// 视图树事件：页签按钮切换子命令（**不清缓存**——已有快照的报表即时
/// 切换，未缓存的报表 render 时才跑 CLI）；refresh 只清**当前页签**报表
/// 的缓存并重跑（其他报表缓存保留，切回去仍即时）；展开/收起写 storage。
pub fn handle(view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    match event {
        ViewEvent::Button(id) if id == REFRESH_BUTTON => {
            // 只失效当前页签报表的快照，其它报表切回时仍然即时。
            let _ = host::storage::delete(&cache_storage_key(&root, load_tab(&root)));
            host::refresh_view(view);
        }
        ViewEvent::Button(id) => {
            let cmd = match id.as_str() {
                TAB_MODULES_BUTTON => Some(ShowCommand::Modules),
                TAB_TASKS_BUTTON => Some(ShowCommand::Tasks),
                TAB_DEPS_BUTTON => Some(ShowCommand::Dependencies),
                TAB_SETTINGS_BUTTON => Some(ShowCommand::Settings),
                TAB_CHECKS_BUTTON => Some(ShowCommand::Checks),
                TAB_COMMANDS_BUTTON => Some(ShowCommand::CustomCommands),
                _ => None,
            };
            if let Some(cmd) = cmd {
                save_tab(&root, cmd);
                host::refresh_view(view);
            }
        }
        ViewEvent::Activate(key) => {
            // Modules 报表的模块行双击 → 打开该模块的 module.yaml（与模块
            // 树 moduletree.rs 同通道）。依赖页签的 `module:<序号>` 节点为
            // 纯数字，不命中；无模块文件语义的其余报表直接忽略。
            let name = match key.strip_prefix(MODULE_ROW_PREFIX) {
                Some(name)
                    if load_tab(&root) == ShowCommand::Modules
                        && !name.chars().all(|c| c.is_ascii_digit()) =>
                {
                    Some(name)
                }
                _ => None,
            };
            let Some(name) = name else {
                return Ok(());
            };
            if let Some(project) = ctx.project() {
                let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
                let project_model = crate::model::read_project(&root, &read);
                if let Some(m) = project_model.modules.iter().find(|m| m.id == name) {
                    let yaml = if m.path.is_empty() {
                        format!("{root}/module.yaml")
                    } else {
                        format!("{root}/{}/module.yaml", m.path)
                    };
                    let _ = host::open_location(&yaml, 0, 0);
                }
            }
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

// ---- 输出解析（0.15.0 实测格式）----

/// 盒式表格（`│ Name │ Type │ …` / `│ Check name │ ID of the plugin … │`
/// 行）的数据行：跳过边框行与表头。表头按字样识别（首行含 Name/Type 列，
/// 或 checks 表的 "Check name"/"ID of the plugin…" 列——均为 0.15.0 实测
/// 表头词），识别不到不跳行。
pub fn parse_box_table(stdout: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in stdout.lines() {
        if !line.contains('│') {
            continue;
        }
        let cells: Vec<String> = line
            .split('│')
            .map(|c| c.trim().to_string())
            .filter(|c| !c.is_empty())
            .collect();
        if cells.is_empty() {
            continue;
        }
        rows.push(cells);
    }
    let has_header = rows.first().is_some_and(|r| {
        r.iter()
            .any(|c| c == "Name" || c == "Type" || c == "Check name" || c.starts_with("ID of"))
    });
    if has_header {
        rows.remove(0);
    }
    rows
}

/// settings 输出的一段：`(模块名, [(配置组名, 组内行)])`。
type SettingsSection = (String, Vec<(String, Vec<String>)>);

/// `show settings` 输出（0.15.0 实测）：按模块分段——`Module: <name>` 行
/// 开启一段，段内顶层 `<settings>@<platform>:` 行开启一个配置组，其余行
/// （保留原始缩进语义，标签取 trim 后文本）挂到当前组下。无 `Module:`
/// 头的行（旧格式/诊断行）归入 messages。返回 (分段, 组外行)。
pub fn parse_settings(stdout: &str) -> (Vec<SettingsSection>, Vec<String>) {
    let mut sections: Vec<SettingsSection> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut cur_group: Option<(String, Vec<String>)> = None;
    for raw in stdout.lines() {
        let line = raw.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix("Module: ") {
            if let Some(group) = cur_group.take() {
                push_group(&mut sections, group);
            }
            sections.push((name.trim().to_string(), Vec::new()));
            continue;
        }
        let indentless = !line.starts_with(' ') && !line.starts_with('\t');
        if indentless && line.contains('@') && line.trim_end().ends_with(':') {
            if let Some(group) = cur_group.take() {
                push_group(&mut sections, group);
            }
            cur_group = Some((
                line.trim_end().trim_end_matches(':').to_string(),
                Vec::new(),
            ));
            continue;
        }
        match cur_group.as_mut() {
            Some((_, lines)) => lines.push(line.trim().to_string()),
            None => messages.push(line.to_string()),
        }
    }
    if let Some(group) = cur_group.take() {
        push_group(&mut sections, group);
    }
    (sections, messages)
}

fn push_group(sections: &mut Vec<SettingsSection>, group: (String, Vec<String>)) {
    match sections.last_mut() {
        Some(section) => section.1.push(group),
        None => {
            sections.push(("settings".to_string(), vec![group]));
        }
    }
}

/// `task :app:name -> dep1, dep2` 行 → (任务，依赖)。无依赖行 deps 为空。
pub fn parse_tasks(stdout: &str) -> Vec<(String, Vec<String>)> {
    stdout
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("task ")?;
            let (name, deps) = match rest.split_once(" -> ") {
                Some((n, d)) => (n.trim(), d),
                None => (rest.trim(), ""),
            };
            let deps = deps
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            Some((name.to_string(), deps))
        })
        .collect()
}

// ---- 视图 body 构造 ----

fn first_nonempty_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|l| !l.is_empty())
}

fn failure_detail(snap: &ShowSnapshot) -> String {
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

fn push_dep_forest(
    items: &mut Vec<TreeItem>,
    parent_key: &str,
    nodes: &[depview::DepNode],
    collapsed: &HashSet<String>,
    seq: &mut usize,
) {
    for node in nodes {
        let key = format!("dep:{}", *seq);
        *seq += 1;
        let mut item = TreeItem::new(&key, &node.label).parent(parent_key);
        if !node.children.is_empty() {
            item = item.expandable(!collapsed.contains(&key));
        }
        items.push(item);
        if !node.children.is_empty() {
            push_dep_forest(items, &key, &node.children, collapsed, seq);
        }
    }
}

/// 依赖页签的树：模块 → 解析范围块 → 依赖层级（复用 depview 解析结果）。
pub fn dependency_items(stdout: &str, collapsed: &HashSet<String>) -> (Vec<TreeItem>, Vec<String>) {
    let report = depview::parse_dependencies(stdout);
    let mut items: Vec<TreeItem> = Vec::new();
    let mut seq = 0usize;
    for (mi, section) in report.modules.iter().enumerate() {
        let module_key = format!("module:{mi}");
        let mut module_item = TreeItem::new(&module_key, &section.name);
        if !section.blocks.is_empty() || !section.loose_lines.is_empty() {
            module_item = module_item.expandable(!collapsed.contains(&module_key));
        }
        items.push(module_item);
        for (bi, block) in section.blocks.iter().enumerate() {
            let block_key = format!("scope:{mi}:{bi}");
            let mut block_item = TreeItem::new(&block_key, &depview::block_label(&block.metadata))
                .parent(&module_key)
                .detail(&block.metadata.join(" · "));
            if !block.roots.is_empty() || !block.loose_lines.is_empty() {
                block_item = block_item.expandable(!collapsed.contains(&block_key));
            }
            items.push(block_item);
            push_dep_forest(&mut items, &block_key, &block.roots, collapsed, &mut seq);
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
    (items, report.messages)
}

/// 由 CLI 输出构造视图树。`ok=false` 或输出为空 → 错误节点树（不 panic）。
pub fn build_items(snap: &ShowSnapshot, collapsed: &HashSet<String>) -> Vec<TreeItem> {
    if snap.cancelled {
        return vec![TreeItem::new("cancelled", "show 报表加载已取消").detail("点击刷新重试")];
    }
    if !snap.ok || snap.error.is_some() || snap.stdout.trim().is_empty() {
        let detail = failure_detail(snap);
        let mut error = TreeItem::new(
            "error",
            &format!("kotlin show {} 失败或无输出", snap.query.subcommand()),
        )
        .detail(&detail);
        let lines: Vec<&str> = snap
            .stderr
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        if lines.len() > 1 {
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
    let items = match snap.query {
        ShowCommand::Modules => parse_box_table(&snap.stdout)
            .iter()
            .map(|cells| {
                let label = cells.first().cloned().unwrap_or_default();
                let detail = cells
                    .get(1..)
                    .map(|rest| rest.join(" · "))
                    .unwrap_or_default();
                // key 带模块名：Activate 时据此打开对应 module.yaml。
                TreeItem::new(&format!("{MODULE_ROW_PREFIX}{label}"), &label)
                    .detail(&detail)
                    .icon("module")
            })
            .collect(),
        ShowCommand::Tasks => parse_tasks(&snap.stdout)
            .iter()
            .enumerate()
            .flat_map(|(i, (task, deps))| {
                let key = format!("task:{i}");
                let mut item = TreeItem::new(&key, task);
                if !deps.is_empty() {
                    item = item.expandable(true);
                }
                let mut items = vec![item];
                for (j, dep) in deps.iter().enumerate() {
                    items.push(TreeItem::new(&format!("task:{i}:{j}"), dep).parent(&key));
                }
                items
            })
            .collect(),
        ShowCommand::Dependencies => dependency_items(&snap.stdout, collapsed).0,
        ShowCommand::Settings => {
            let (sections, messages) = parse_settings(&snap.stdout);
            settings_items(&sections, &messages, collapsed)
        }
        ShowCommand::Checks => parse_box_table(&snap.stdout)
            .iter()
            .enumerate()
            .map(|(i, cells)| {
                let label = cells.first().cloned().unwrap_or_default();
                let detail = cells
                    .get(1..)
                    .map(|rest| rest.join(" · "))
                    .unwrap_or_default();
                TreeItem::new(&format!("check:{i}"), &label)
                    .detail(&detail)
                    .icon("library")
            })
            .collect(),
        ShowCommand::CustomCommands => {
            // 0.15.0 空态实测：整段输出只有一行 "No custom commands found
            // in the project."。有自定义命令时按盒式表格解析（与 checks 同
            // 一 `--format` 家族）；解析不出表格的行原样保留。
            if snap.stdout.contains("No custom commands found") {
                vec![
                    TreeItem::new("none", "无自定义命令")
                        .detail("kotlin show commands returned no entries"),
                ]
            } else {
                let rows = parse_box_table(&snap.stdout);
                if rows.is_empty() {
                    snap.stdout
                        .lines()
                        .map(|l| l.trim_end())
                        .filter(|l| !l.trim().is_empty())
                        .enumerate()
                        .map(|(i, line)| TreeItem::new(&format!("cmd:{i}"), line))
                        .collect()
                } else {
                    rows.iter()
                        .enumerate()
                        .map(|(i, cells)| {
                            let label = cells.first().cloned().unwrap_or_default();
                            let detail = cells
                                .get(1..)
                                .map(|rest| rest.join(" · "))
                                .unwrap_or_default();
                            TreeItem::new(&format!("cmd:{i}"), &label).detail(&detail)
                        })
                        .collect()
                }
            }
        }
    };
    if items.is_empty() {
        return vec![TreeItem::new("empty", "没有输出").detail("kotlin show returned no rows")];
    }
    items
}

/// settings 页签的树：模块分段 → 配置组 → YAML 行。messages（组外行）
/// 放在尾部 Messages 分组，原样保留。
fn settings_items(
    sections: &[SettingsSection],
    messages: &[String],
    collapsed: &HashSet<String>,
) -> Vec<TreeItem> {
    let mut items: Vec<TreeItem> = Vec::new();
    for (si, (name, groups)) in sections.iter().enumerate() {
        let module_key = format!("settings:{si}");
        let mut module_item = TreeItem::new(&module_key, name);
        if !groups.is_empty() {
            module_item = module_item.expandable(!collapsed.contains(&module_key));
        }
        items.push(module_item);
        for (gi, (group, lines)) in groups.iter().enumerate() {
            let group_key = format!("settings:{si}:{gi}");
            let mut group_item = TreeItem::new(&group_key, group).parent(&module_key);
            if !lines.is_empty() {
                group_item = group_item.expandable(!collapsed.contains(&group_key));
            }
            items.push(group_item);
            for (li, line) in lines.iter().enumerate() {
                items.push(
                    TreeItem::new(&format!("settings:{si}:{gi}:{li}"), line).parent(&group_key),
                );
            }
        }
    }
    if !messages.is_empty() {
        let messages_key = "settings-messages";
        items.push(
            TreeItem::new(messages_key, "Messages")
                .detail("lines outside any module section")
                .expandable(!collapsed.contains(messages_key)),
        );
        for (i, line) in messages.iter().enumerate() {
            items.push(TreeItem::new(&format!("settings-msg:{i}"), line).parent(messages_key));
        }
    }
    items
}

/// 由查询与快照构造完整视图（工具栏页签切换 + refresh 按钮 + 状态行）。
pub fn build_view(query: ShowCommand, snap: &ShowSnapshot, collapsed: &HashSet<String>) -> View {
    let status = if snap.cancelled {
        format!("{} cancelled", query.status_text())
    } else if !snap.ok || snap.error.is_some() {
        format!("{} failed", query.status_text())
    } else {
        query.status_text()
    };
    View::new(Body::Tree(build_items(snap, collapsed)))
        .button(Button::new(TAB_MODULES_BUTTON, "Modules"))
        .button(Button::new(TAB_TASKS_BUTTON, "Tasks"))
        .button(Button::new(TAB_DEPS_BUTTON, "Dependencies"))
        .button(Button::new(TAB_SETTINGS_BUTTON, "Settings"))
        .button(Button::new(TAB_CHECKS_BUTTON, "Checks"))
        .button(Button::new(TAB_COMMANDS_BUTTON, "Commands"))
        .button(Button::new(REFRESH_BUTTON, "Refresh").icon("refresh"))
        .status(&status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Plugin;

    // CLI 0.15.0 实测样本（2026-12-28，临时工程 `kotlin init --from-template
    // jvm-cli` 生成；字节级取自原始输出，仅截去 JVM 启动 WARNING 头）。
    const SAMPLE_MODULES: &str = "\
╭────────┬─────────┬───────────────────╮
│ Name   │ Type    │ Short description │
├────────┼─────────┼───────────────────┤
│ ktinit │ jvm/app │                   │
╰────────┴─────────┴───────────────────╯
";
    const SAMPLE_TASKS: &str = "\
task :ktinit:classesJvm -> :ktinit:compileJvm
task :ktinit:compileJvm -> provideKotlinToolchains2.5.0, :ktinit:downloadCompilerPluginsMain, provideJdk25-auto-distributions-any, :ktinit:resolveDependenciesJvm
task :ktinit:downloadCompilerPluginsMain
task :ktinit:testJvm -> :ktinit:compileJvmTest, :ktinit:runtimeClasspathJvmTest, provideJdk25-auto-distributions-any
";
    const SAMPLE_DEPS: &str = "\
Dependencies of module ktinit:

Module ktinit
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
╰─── ktinit:main:org.jetbrains.kotlin:kotlin-stdlib:2.5.0, implicit
     ╰─── org.jetbrains.kotlin:kotlin-stdlib:2.5.0
          ╰─── org.jetbrains:annotations:13.0
";
    // CLI 0.15.0 实测（2026-12-28，双模块工程 `show settings -a`，仅截取
    // 结构性行；行内缩进/注释原样）。
    const SAMPLE_SETTINGS: &str = "\
Module: app

settings@jvm:
  kotlin:
    version: 2.5.0  # default
    explicitApi: disable  # default
  jvm:
    release: 25  # default, from ${jdk.version}

Module: lib

settings@jvm:
  junit: junit-5  # default
";
    // CLI 0.15.0 实测（2026-12-28）。
    const SAMPLE_CHECKS: &str = "\
╭────────────┬──────────────────────────────────────╮
│ Check name │ ID of the plugin providing the check │
├────────────┼──────────────────────────────────────┤
│ tests      │ (builtin)                            │
╰────────────┴──────────────────────────────────────╯
";
    // CLI 0.15.0 空态实测（2026-12-28，无自定义命令的工程）。
    const SAMPLE_COMMANDS_EMPTY: &str = "No custom commands found in the project.\n";

    fn snapshot(query: ShowCommand, stdout: &str) -> ShowSnapshot {
        ShowSnapshot {
            query,
            args: query.cli_args(),
            ok: true,
            stdout: stdout.to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        }
    }

    #[test]
    fn cli_args_matrix_matches_measured_subcommands() {
        assert_eq!(
            ShowCommand::Modules.cli_args(),
            vec!["show".to_string(), "modules".to_string()]
        );
        assert_eq!(
            ShowCommand::Tasks.cli_args(),
            vec!["show".to_string(), "tasks".to_string()]
        );
        assert_eq!(
            ShowCommand::Dependencies.cli_args(),
            vec![
                "show".to_string(),
                "dependencies".to_string(),
                "--all-modules".to_string()
            ]
        );
        assert_eq!(
            ShowCommand::Dependencies.status_text(),
            "kotlin show dependencies --all-modules"
        );
        // settings 固定 -a（不给模块过滤时 CLI 进入交互选择，实测 --help）。
        assert_eq!(
            ShowCommand::Settings.cli_args(),
            vec!["show".to_string(), "settings".to_string(), "-a".to_string()]
        );
        assert_eq!(
            ShowCommand::Checks.cli_args(),
            vec!["show".to_string(), "checks".to_string()]
        );
        assert_eq!(
            ShowCommand::CustomCommands.cli_args(),
            vec!["show".to_string(), "commands".to_string()]
        );
        for args in [
            ShowCommand::Modules.cli_args(),
            ShowCommand::Tasks.cli_args(),
            ShowCommand::Dependencies.cli_args(),
            ShowCommand::Settings.cli_args(),
            ShowCommand::Checks.cli_args(),
            ShowCommand::CustomCommands.cli_args(),
        ] {
            assert_eq!(args[0], "show");
        }
        // 非默认参数必须落在官方选项表内。
        assert!(
            cli::SHOW_SETTINGS_OPTIONS.flags.contains(&"-a"),
            "-a must be in SHOW_SETTINGS_OPTIONS"
        );
        assert!(
            cli::SHOW_DEPENDENCIES_OPTIONS
                .flags
                .contains(&"--all-modules"),
            "--all-modules must be in SHOW_DEPENDENCIES_OPTIONS"
        );
        // 每报表缓存的 storage key 按子命令分。
        assert_ne!(
            cache_storage_key("/r", ShowCommand::Modules),
            cache_storage_key("/r", ShowCommand::Tasks)
        );
        assert_ne!(
            cache_storage_key("/r", ShowCommand::Modules),
            cache_storage_key("/r2", ShowCommand::Modules)
        );
    }

    #[test]
    fn command_ids_map_to_subcommands() {
        assert_eq!(
            command_for_id("kt-show-modules-view"),
            Some(ShowCommand::Modules)
        );
        assert_eq!(
            command_for_id("kt-show-tasks-view"),
            Some(ShowCommand::Tasks)
        );
        assert_eq!(
            command_for_id("kt-show-deps-view"),
            Some(ShowCommand::Dependencies)
        );
        assert_eq!(
            command_for_id("kt-show-settings-view"),
            Some(ShowCommand::Settings)
        );
        assert_eq!(
            command_for_id("kt-show-checks-view"),
            Some(ShowCommand::Checks)
        );
        assert_eq!(
            command_for_id("kt-show-commands-view"),
            Some(ShowCommand::CustomCommands)
        );
        // 已被日志 tab 薄转发占用的旧 id 不得映射到视图命令。
        assert_eq!(command_for_id("kt-show-modules"), None);
        assert_eq!(command_for_id("kt-show-tasks"), None);
        assert_eq!(command_for_id("kt-show-dependencies"), None);
        assert_eq!(command_for_id("kt-show-settings"), None);
        assert_eq!(command_for_id("kt-show-checks"), None);
        assert_eq!(command_for_id("kt-show-commands"), None);
        assert_eq!(command_for_id("kt-show-nope"), None);
    }

    #[test]
    fn parse_box_table_parses_measured_0_15_table() {
        let rows = parse_box_table(SAMPLE_MODULES);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], vec!["ktinit".to_string(), "jvm/app".to_string()]);
        // 无表头的盒表不吞数据行。
        let rows = parse_box_table("╭──┬──╮\n│ a │ b │\n╰──┴──╯\n");
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn parse_tasks_extracts_task_and_deps() {
        let tasks = parse_tasks(SAMPLE_TASKS);
        assert_eq!(tasks.len(), 4);
        assert_eq!(tasks[0].0, ":ktinit:classesJvm");
        assert_eq!(tasks[0].1, vec![":ktinit:compileJvm".to_string()]);
        assert_eq!(tasks[1].1.len(), 4);
        assert!(tasks[2].1.is_empty(), "no-deps task has empty list");
        assert_eq!(tasks[3].1.len(), 3);
    }

    #[test]
    fn build_items_modules_tree_with_type_detail() {
        let items = build_items(
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
            &HashSet::new(),
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "ktinit");
        assert_eq!(items[0].detail.as_deref(), Some("jvm/app"));
    }

    #[test]
    fn build_items_tasks_expandable_with_dep_children() {
        let items = build_items(&snapshot(ShowCommand::Tasks, SAMPLE_TASKS), &HashSet::new());
        assert_eq!(items.len(), 12, "4 tasks + 1+4+0+3 dep children");
        assert!(items[0].expandable && items[0].expanded);
        assert_eq!(items[1].parent.as_deref(), Some("task:0"));
        // 无依赖任务不可展开。
        let no_deps = items.iter().find(|i| i.key == "task:2").unwrap();
        assert!(!no_deps.expandable);
    }

    #[test]
    fn build_items_dependencies_nested_tree_reuses_depview_parser() {
        let items = build_items(
            &snapshot(ShowCommand::Dependencies, SAMPLE_DEPS),
            &HashSet::new(),
        );
        let module = items.iter().find(|i| i.key == "module:0").unwrap();
        assert_eq!(module.label, "ktinit");
        let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
        assert_eq!(scope.label, "main · COMPILE · [jvm]");
        let leaf = items
            .iter()
            .find(|i| i.label == "org.jetbrains:annotations:13.0")
            .unwrap();
        let stdlib = items
            .iter()
            .find(|i| i.label == "org.jetbrains.kotlin:kotlin-stdlib:2.5.0")
            .unwrap();
        assert_eq!(leaf.parent.as_deref(), Some(stdlib.key.as_str()));
        let root_dep = items
            .iter()
            .find(|i| i.label.starts_with("ktinit:main:"))
            .unwrap();
        assert_eq!(stdlib.parent.as_deref(), Some(root_dep.key.as_str()));
    }

    #[test]
    fn build_items_error_node_on_failure_empty_and_cancel() {
        // CLI 失败 → 错误节点 + stderr 明细子节点，不 panic。
        let failed = ShowSnapshot {
            query: ShowCommand::Tasks,
            args: ShowCommand::Tasks.cli_args(),
            ok: false,
            stdout: String::new(),
            stderr: "ERROR: No Kotlin project found.\n".into(),
            error: None,
            cancelled: false,
        };
        let items = build_items(&failed, &HashSet::new());
        assert_eq!(items[0].key, "error");
        assert!(items[0].label.contains("tasks"));
        assert_eq!(
            items[0].detail.as_deref(),
            Some("ERROR: No Kotlin project found.")
        );
        // 成功但无输出 → 同样错误节点。
        let empty = snapshot(ShowCommand::Modules, "   \n");
        assert_eq!(build_items(&empty, &HashSet::new())[0].key, "error");
        // spawn 层取消 → 取消节点。
        let cancelled = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: ShowCommand::Dependencies.cli_args(),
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
    fn build_view_has_tab_buttons_refresh_and_status() {
        let view = build_view(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
            &HashSet::new(),
        );
        let ids: Vec<&str> = view.toolbar.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                TAB_MODULES_BUTTON,
                TAB_TASKS_BUTTON,
                TAB_DEPS_BUTTON,
                TAB_SETTINGS_BUTTON,
                TAB_CHECKS_BUTTON,
                TAB_COMMANDS_BUTTON,
                REFRESH_BUTTON
            ]
        );
        assert_eq!(view.status.as_deref(), Some("kotlin show modules"));
        let failed = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: ShowCommand::Dependencies.cli_args(),
            ok: false,
            stdout: String::new(),
            stderr: "boom".into(),
            error: None,
            cancelled: false,
        };
        let view = build_view(ShowCommand::Dependencies, &failed, &HashSet::new());
        assert_eq!(
            view.status.as_deref(),
            Some("kotlin show dependencies --all-modules failed")
        );
    }

    // ---- plugin.toml / lib.rs 接线一致性 ----

    #[test]
    fn plugin_toml_declares_view_and_view_commands() {
        let toml = include_str!("../plugin.toml");
        let views = crate::moduletree::view_declarations();
        assert_eq!(
            views.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            vec![crate::moduletree::VIEW_ID, crate::depview::VIEW_ID, VIEW_ID,],
            "one grouped tool window holds the three tree views as tabs"
        );
        let show = &views[2];
        assert_eq!(show.title, "Kotlin Show");
        assert_eq!(show.location, "right");
        assert_eq!(
            show.group, views[0].group,
            "show view must share the module tree's group"
        );
        for (id, title) in [
            (
                "kt-show-modules-view",
                "Kotlin Toolchain: Show Modules (View)",
            ),
            ("kt-show-tasks-view", "Kotlin Toolchain: Show Tasks (View)"),
            (
                "kt-show-deps-view",
                "Kotlin Toolchain: Show Dependencies (View)",
            ),
            (
                "kt-show-settings-view",
                "Kotlin Toolchain: Show Settings (View)",
            ),
            (
                "kt-show-checks-view",
                "Kotlin Toolchain: Show Checks (View)",
            ),
            (
                "kt-show-commands-view",
                "Kotlin Toolchain: Show Custom Commands (View)",
            ),
        ] {
            let block = toml
                .split("[[contributes.commands]]")
                .skip(1)
                .find(|block| block.contains(&format!("id = \"{id}\"")))
                .unwrap_or_else(|| panic!("plugin.toml declares {id}"));
            assert!(block.contains(&format!("title = \"{title}\"")), "{block}");
        }
    }

    #[test]
    fn lib_rs_dispatches_view_commands() {
        // run_command 分发与 command_for_id 一致：plugin.toml 里声明的六个
        // 视图命令都能进入 showview::command。
        for id in [
            "kt-show-modules-view",
            "kt-show-tasks-view",
            "kt-show-deps-view",
            "kt-show-settings-view",
            "kt-show-checks-view",
            "kt-show-commands-view",
        ] {
            assert!(
                command_for_id(id).is_some(),
                "{id} must map to a show subcommand"
            );
        }
        assert_eq!(VIEW_ID, "kotlin-show");
    }

    /// Kotlin Modules 树的模块节点右键提供 Show 页签入口（modules/tasks）：
    /// view/when 齐全；deps 不加（kt-show-dependency-tree 已覆盖且带单模块
    /// 过滤）。命令忽略节点参数（lib.rs 分发只传 ctx），不会误用 arg。
    #[test]
    fn module_tree_context_menu_offers_show_view_tabs() {
        let toml = include_str!("../plugin.toml");
        for id in ["kt-show-modules-view", "kt-show-tasks-view"] {
            let menu = toml
                .split("[[contributes.menus]]")
                .skip(1)
                .find(|block| {
                    let head = &block[..block.find("[[").unwrap_or(block.len())];
                    head.contains("menu = \"viewItem.context\"")
                        && head.contains(&format!("command = \"{id}\""))
                })
                .unwrap_or_else(|| panic!("plugin.toml declares a viewItem.context menu for {id}"));
            assert!(menu.contains("view = \"kotlin-modules\""), "{menu}");
            assert!(menu.contains("when = \"viewItemKind == module\""), "{menu}");
        }
    }

    // ---- host integration (mock) ----

    fn show_mock(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
        mock.set_project_root(Some(root));
        mock.add_file(&format!("{root}/module.yaml"), "product: jvm/app\n");
        mock
    }

    #[test]
    fn command_sets_tab_reveals_and_refreshes() {
        let mock = show_mock("/p/showcmd");
        let mut m = crate::Main::default();
        let out = m
            .run_command("kt-show-tasks-view", &mock.invocation(), None)
            .unwrap();
        assert!(out.unwrap_or_default().contains("opened Kotlin Show"));
        assert_eq!(load_tab("/p/showcmd"), ShowCommand::Tasks);
        assert_eq!(mock.revealed_views(), vec![VIEW_ID.to_string()]);
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
        assert!(
            mock.process_runs().is_empty(),
            "CLI runs on view render, not command"
        );
    }

    /// 模拟宿主定时器触发：走 lib.rs 的 `handle_events` 接线（与真机
    /// `Event::Timer` 分发同路径）。
    fn fire_load_timer(m: &mut crate::Main, mock: &openidea_plugin::mock::MockHost) {
        m.handle_events(
            &[openidea_plugin::Event::Timer(LOAD_TIMER_ID.into())],
            &mock.invocation(),
        );
    }

    #[test]
    fn render_cache_miss_shows_loading_and_timer_loads_in_background() {
        use openidea_plugin::views::Views;
        let mock = show_mock("/p/showrender");
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let calls_for_handler = calls.clone();
        mock.on_process("kotlin", move |args, _stdin| {
            *calls_for_handler.borrow_mut() += 1;
            let stdout = if args == ["show", "modules"] {
                SAMPLE_MODULES
            } else if args == ["show", "tasks"] {
                SAMPLE_TASKS
            } else {
                SAMPLE_DEPS
            };
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: stdout.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        save_tab("/p/showrender", ShowCommand::Modules);

        // 缓存未命中：**不跑 CLI**、无任务，返回 Loading 占位 + 调度定时器。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 0, "render never runs the CLI");
        assert!(mock.process_runs().is_empty());
        assert!(mock.tasks().is_empty());
        assert_eq!(mock.timers().get(LOAD_TIMER_ID), Some(&LOAD_DELAY_MS));
        assert_eq!(view.status.as_deref(), Some("loading kotlin show modules…"));
        match view.body {
            Body::Tree(items) => {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].key, "loading");
                assert!(items[0].label.contains("kotlin show modules"));
            }
            other => panic!("expected loading tree, got {other:?}"),
        }
        // Loading 视图保留完整工具栏（切换/刷新随时可用）。
        assert_eq!(view.toolbar.len(), 7);

        // 定时器触发（lib.rs Event::Timer 接线）：跑 1 次 CLI → 写缓存 →
        // refresh_view → 之后渲染返回真实树。
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].args,
            vec!["show".to_string(), "modules".to_string()]
        );
        let tasks = mock.tasks();
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].ended);
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_string()));
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);
        match view.body {
            Body::Tree(items) => assert_eq!(items[0].label, "ktinit"),
            other => panic!("expected tree, got {other:?}"),
        }
        assert_eq!(view.status.as_deref(), Some("kotlin show modules"));

        // 已缓存报表渲染：直接树、不再调度、不再跑 CLI。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(view.status.as_deref(), Some("kotlin show modules"));
    }

    #[test]
    fn tab_switches_show_loading_then_cache_makes_switches_instant() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = show_mock("/p/showswitch");
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let calls_for_handler = calls.clone();
        mock.on_process("kotlin", move |args, _stdin| {
            *calls_for_handler.borrow_mut() += 1;
            let stdout = if args == ["show", "modules"] {
                SAMPLE_MODULES
            } else if args == ["show", "tasks"] {
                SAMPLE_TASKS
            } else {
                SAMPLE_DEPS
            };
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: stdout.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        save_tab("/p/showswitch", ShowCommand::Modules);

        // Modules：Loading → timer 加载（1 次 CLI）。
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);

        // 切到 Tasks：立即 Loading（不跑 CLI）→ timer 加载（共 2）。
        m.handle(
            VIEW_ID,
            ViewEvent::Button(TAB_TASKS_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1, "switch must not block on the CLI");
        assert_eq!(view.status.as_deref(), Some("loading kotlin show tasks…"));
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 2);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();

        // 切回 Modules：**即时**——直接树、不跑 CLI、不调度。
        m.handle(
            VIEW_ID,
            ViewEvent::Button(TAB_MODULES_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 2);
        assert_eq!(view.status.as_deref(), Some("kotlin show modules"));
        match view.body {
            Body::Tree(items) => assert_eq!(items[0].label, "ktinit"),
            other => panic!("expected tree, got {other:?}"),
        }

        // Refresh 只重跑**当前页签**（Modules）：render → Loading + 定时器
        // → timer 重跑（共 3）；Tasks 缓存仍在（切回去不跑）。
        m.handle(
            VIEW_ID,
            ViewEvent::Button(REFRESH_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(view.status.as_deref(), Some("loading kotlin show modules…"));
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 3);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();

        m.handle(
            VIEW_ID,
            ViewEvent::Button(TAB_TASKS_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 3, "Tasks cache survived Modules refresh");
        assert_eq!(view.status.as_deref(), Some("kotlin show tasks"));
    }

    #[test]
    fn commands_do_not_invalidate_cached_reports() {
        use openidea_plugin::views::Views;
        let mock = show_mock("/p/showcmdcache");
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let calls_for_handler = calls.clone();
        mock.on_process("kotlin", move |args, _stdin| {
            *calls_for_handler.borrow_mut() += 1;
            let stdout = if args == ["show", "modules"] {
                SAMPLE_MODULES
            } else {
                SAMPLE_TASKS
            };
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: stdout.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();

        // kt-show-modules-view → Loading → timer 跑 1 次。
        m.run_command("kt-show-modules-view", &mock.invocation(), None)
            .unwrap();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);

        // 同一命令再执行（已缓存）→ 直接树，不跑 CLI。
        m.run_command("kt-show-modules-view", &mock.invocation(), None)
            .unwrap();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);

        // 切到 Tasks 命令 → Loading → timer 跑 1 次（共 2）；再切回
        // Modules 命令 → 缓存命中，不跑。
        m.run_command("kt-show-tasks-view", &mock.invocation(), None)
            .unwrap();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 2);
        m.run_command("kt-show-modules-view", &mock.invocation(), None)
            .unwrap();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn invalidate_cache_clears_all_reports_and_isolates_roots() {
        use openidea_plugin::views::Views;
        let mock = show_mock("/p/showinv");
        let calls = std::rc::Rc::new(std::cell::RefCell::new(0usize));
        let calls_for_handler = calls.clone();
        mock.on_process("kotlin", move |_args, _stdin| {
            *calls_for_handler.borrow_mut() += 1;
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_MODULES.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        save_tab("/p/showinv", ShowCommand::Modules);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);

        // 配置文件变化语义：invalidate 清全部 6 个报表（含旧 key）→
        // 下一渲染是 Loading 并重跑 CLI。
        invalidate_cache("/p/showinv");
        for query in [
            ShowCommand::Modules,
            ShowCommand::Tasks,
            ShowCommand::Dependencies,
            ShowCommand::Settings,
            ShowCommand::Checks,
            ShowCommand::CustomCommands,
        ] {
            assert!(
                load_cache("/p/showinv", query).is_none(),
                "{:?} cache must be gone",
                query
            );
        }
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);
        assert_eq!(view.status.as_deref(), Some("loading kotlin show modules…"));
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 2);

        // 存储按工程根分键：另一 root 的缓存不受影响、互不串。
        save_tab("/p/showinv2", ShowCommand::Tasks);
        assert_eq!(load_tab("/p/showinv2"), ShowCommand::Tasks);
        assert_eq!(load_tab("/p/showinv"), ShowCommand::Modules);
        invalidate_cache("/p/showinv2");
        assert!(load_cache("/p/showinv", ShowCommand::Modules).is_some());
    }

    #[test]
    fn render_failure_shows_loading_then_error_node_after_timer() {
        use openidea_plugin::views::Views;
        let mock = show_mock("/p/showfail");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: "ERROR: No Kotlin project found.\n".to_string(),
            })
        });
        let mut m = crate::Main::default();
        // 第一步：Loading 占位（无 CLI）。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(view.status.as_deref(), Some("loading kotlin show modules…"));
        // 第二步：timer 里跑 CLI → 失败快照缓存 + 错误通知 + refresh；
        // 之后渲染显示错误节点。
        fire_load_timer(&mut m, &mock);
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        match view.body {
            Body::Tree(items) => {
                assert_eq!(items[0].key, "error");
                assert_eq!(
                    items[0].detail.as_deref(),
                    Some("ERROR: No Kotlin project found.")
                );
            }
            other => panic!("expected tree, got {other:?}"),
        }
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Error);
        // 失败也缓存：再渲染仍是错误节点、不重跑（Refresh 才重试）。
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert!(mock.notifications().len() == 1);
    }

    #[test]
    fn collapse_state_is_persisted_and_applied() {
        let mut collapsed = HashSet::new();
        collapsed.insert("scope:0:0".to_string());
        let items = build_items(
            &snapshot(ShowCommand::Dependencies, SAMPLE_DEPS),
            &collapsed,
        );
        let scope = items.iter().find(|i| i.key == "scope:0:0").unwrap();
        assert!(scope.expandable);
        assert!(!scope.expanded);
        // 子节点仍保留以便重新展开。
        assert!(
            items
                .iter()
                .any(|i| i.parent.as_deref() == Some("scope:0:0"))
        );
    }
    // ---- 补全三类报表（settings / checks / commands，0.15.0 实测格式）----

    #[test]
    fn parse_settings_splits_module_sections_and_groups() {
        let (sections, messages) = parse_settings(SAMPLE_SETTINGS);
        assert!(messages.is_empty(), "{messages:?}");
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[0].0, "app");
        assert_eq!(sections[1].0, "lib");
        // 每段一个顶层配置组（settings@jvm 样式），组名保留 @ 与平台词。
        assert_eq!(sections[0].1.len(), 1);
        let (group, lines) = &sections[0].1[0];
        assert!(group.contains('@'), "{group}");
        assert!(group.ends_with("jvm"), "{group}");
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0], "kotlin:");
        assert_eq!(lines[4], "release: 25  # default, from ${jdk.version}");
        assert_eq!(sections[1].1[0].1, vec!["junit: junit-5  # default"]);
    }

    #[test]
    fn parse_settings_keeps_lines_outside_sections_as_messages() {
        let (sections, messages) = parse_settings("stray warning line\n");
        assert!(sections.is_empty());
        assert_eq!(messages, vec!["stray warning line"]);
    }

    #[test]
    fn build_items_settings_module_group_tree() {
        let items = build_items(
            &snapshot(ShowCommand::Settings, SAMPLE_SETTINGS),
            &HashSet::new(),
        );
        let app = items.iter().find(|i| i.key == "settings:0").unwrap();
        assert_eq!(app.label, "app");
        assert!(app.expandable && app.expanded);
        let group = items.iter().find(|i| i.key == "settings:0:0").unwrap();
        assert_eq!(group.parent.as_deref(), Some("settings:0"));
        assert!(group.label.ends_with("jvm"), "{}", group.label);
        let line = items.iter().find(|i| i.key == "settings:0:0:0").unwrap();
        assert_eq!(line.label, "kotlin:");
        assert_eq!(line.parent.as_deref(), Some("settings:0:0"));
        let lib = items.iter().find(|i| i.key == "settings:1").unwrap();
        assert_eq!(lib.label, "lib");
    }

    #[test]
    fn build_items_checks_parses_measured_table() {
        let items = build_items(
            &snapshot(ShowCommand::Checks, SAMPLE_CHECKS),
            &HashSet::new(),
        );
        assert_eq!(items.len(), 1, "header row skipped, one data row");
        assert_eq!(items[0].label, "tests");
        assert_eq!(items[0].detail.as_deref(), Some("(builtin)"));
    }

    #[test]
    fn build_items_commands_empty_and_table_and_loose_lines() {
        // 实测空态：固定节点，不报错。
        let items = build_items(
            &snapshot(ShowCommand::CustomCommands, SAMPLE_COMMANDS_EMPTY),
            &HashSet::new(),
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "无自定义命令");
        // 有自定义命令时（同一 --format 家族的盒式表格）按表解析。
        let table2 = "╭────────┬────────────────╮
│ Name   │ Invoked task   │
├────────┼────────────────┤
│ hello  │ :app:sayHello  │
╰────────┴────────────────╯
";
        let items = build_items(
            &snapshot(ShowCommand::CustomCommands, table2),
            &HashSet::new(),
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "hello");
        assert_eq!(items[0].detail.as_deref(), Some(":app:sayHello"));
        // 解析不出表格的行原样保留。
        let items = build_items(
            &snapshot(ShowCommand::CustomCommands, "hello -> :app:sayHello\n"),
            &HashSet::new(),
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "hello -> :app:sayHello");
    }

    #[test]
    fn modules_rows_carry_module_name_keys_for_activation() {
        let items = build_items(
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
            &HashSet::new(),
        );
        assert_eq!(items[0].key, format!("{MODULE_ROW_PREFIX}ktinit"));
    }

    #[test]
    fn activate_on_modules_tab_opens_module_yaml_and_ignores_other_tabs() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = show_mock("/p/showactivate");
        mock.add_file("/p/showactivate/lib/module.yaml", "product: jvm/lib\n");
        mock.add_file(
            "/p/showactivate/project.yaml",
            "modules:\n  - //app\n  - //lib\n",
        );
        mock.add_file("/p/showactivate/app/module.yaml", "product: jvm/app\n");
        let mut m = crate::Main::default();
        save_tab("/p/showactivate", ShowCommand::Modules);
        m.handle(
            VIEW_ID,
            ViewEvent::Activate("module:app".into()),
            &mock.invocation(),
        )
        .unwrap();
        let opened = mock.opened_locations();
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0].0, "/p/showactivate/app/module.yaml");

        // 库模块同样命中。
        m.handle(
            VIEW_ID,
            ViewEvent::Activate("module:lib".into()),
            &mock.invocation(),
        )
        .unwrap();
        let opened = mock.opened_locations();
        assert_eq!(opened[1].0, "/p/showactivate/lib/module.yaml");

        // 未知模块名不打开任何文件。
        m.handle(
            VIEW_ID,
            ViewEvent::Activate("module:nope".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.opened_locations().len(), 2);

        // 依赖页签的数字序号节点（module:0）不命中。
        save_tab("/p/showactivate", ShowCommand::Dependencies);
        m.handle(
            VIEW_ID,
            ViewEvent::Activate("module:0".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.opened_locations().len(), 2);
    }
    #[test]
    fn load_cache_requires_matching_cli_args_and_fails_on_legacy_snapshots() {
        let _mock = show_mock("/p/argcache");
        // 旧版本生成的失败快照：query 仍是 dependencies，但 args 是旧参数
        // （无 --all-modules）——不得命中，必须重新生成。
        let stale = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: vec!["show".into(), "dependencies".into()],
            ok: false,
            stdout: String::new(),
            stderr: "ERROR: Please specify the module(s) to inspect".into(),
            error: None,
            cancelled: false,
        };
        save_cache("/p/argcache", &stale);
        assert!(load_cache("/p/argcache", ShowCommand::Dependencies).is_none());

        // 参数一致（含 --all-modules）→ 命中。
        let fresh = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: ShowCommand::Dependencies.cli_args(),
            ok: true,
            stdout: SAMPLE_DEPS.into(),
            stderr: String::new(),
            error: None,
            cancelled: false,
        };
        save_cache("/p/argcache", &fresh);
        assert_eq!(
            load_cache("/p/argcache", ShowCommand::Dependencies),
            Some(fresh)
        );

        // 旧格式 JSON 无 args 字段：serde 默认空 Vec → 永不命中，加载会
        // 自动重新生成新快照，无需手动清存储。
        let legacy = "{\"query\":\"dependencies\",\"ok\":false,\"stdout\":\"\",\"stderr\":\"ERROR\",\"error\":null,\"cancelled\":false}".to_string();
        let _ = host::storage::set(
            &cache_storage_key("/p/argcache", ShowCommand::Dependencies),
            &legacy,
        );
        let parsed: Option<ShowSnapshot> = serde_json::from_str(&legacy).ok();
        assert!(parsed.is_some(), "legacy JSON must still deserialize");
        assert!(parsed.unwrap().args.is_empty());
        assert!(load_cache("/p/argcache", ShowCommand::Dependencies).is_none());
    }
}
