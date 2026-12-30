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
use crate::viewui;
use openidea_plugin::views::{Body, View, ViewEvent};
use openidea_plugin::{Error, Invocation, NotificationLevel, Project, host};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};
use std::sync::{Mutex, OnceLock};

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

/// 渲染时快照的来源标注：缓存命中（历史快照）或刚跑完 CLI（实时）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataSource {
    Cached,
    Live,
}

/// 当前 Unix 秒（失败回退 None，「上次刷新」不展示）。
fn now_secs() -> Option<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// 「上次刷新」相对时间（从简：刚刚 / n 分钟前 / n 小时前 / n 天前，双语）。
fn relative_time(now: u64, completed_at: u64, locale: &str) -> String {
    let diff = now.saturating_sub(completed_at);
    if diff < 90 {
        return viewui::text(locale, "just now", "刚刚").to_string();
    }
    if diff < 3600 {
        let m = diff / 60;
        return if viewui::is_zh(locale) {
            format!("{m} 分钟前")
        } else {
            format!("{m} min ago")
        };
    }
    if diff < 172_800 {
        let h = diff / 3600;
        return if viewui::is_zh(locale) {
            format!("{h} 小时前")
        } else {
            format!("{h} h ago")
        };
    }
    let d = diff / 86_400;
    if viewui::is_zh(locale) {
        format!("{d} 天前")
    } else {
        format!("{d} d ago")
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
    /// 快照生成完成时刻（Unix 秒；页面展示「上次刷新」；旧快照无此字段）。
    #[serde(default)]
    pub completed_at: Option<u64>,
}

fn load_cache(root: &str, query: ShowCommand) -> Option<ShowSnapshot> {
    let json = host::storage::get(&cache_storage_key(root, query))
        .ok()
        .flatten()?;
    let snap: ShowSnapshot = serde_json::from_str(&json).ok()?;
    (snap.query == query && snap.args == query.cli_args()).then_some(snap)
}

// ---- loading 标记（「该报表的 CLI 在飞」的唯一事实，同 depview 模式） ----

/// 内存 loading 标记：指纹 = root + 当前页签子命令。存在 = 该报表的 CLI
/// 在飞；render 定时器路径与 warmup 的 [`load_for`] 路径都以它做跨路径
/// 去重，避免窗口聚焦预热与用户点开面板的定时器同时到期时双跑 CLI。
fn loading() -> &'static Mutex<BTreeSet<String>> {
    static LOADING: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    LOADING.get_or_init(|| Mutex::new(BTreeSet::new()))
}

fn loading_fingerprint(root: &str, query: ShowCommand) -> String {
    format!(
        "{}/{}/{}",
        root_key(root),
        query.subcommand(),
        LOAD_TIMER_ID
    )
}

/// 该报表的 CLI 是否正在后台加载（读上面的 loading 标记集）：渲染刷新按钮
/// 的禁用 + spinner 态，Refresh 按钮/消息通道据此忽略重复刷新请求。
pub fn is_loading(root: &str, query: ShowCommand) -> bool {
    loading()
        .lock()
        .expect("showview loading lock")
        .contains(&loading_fingerprint(root, query))
}

#[cfg(test)]
pub(crate) fn reset_loading_for_tests() {
    loading().lock().expect("showview loading lock").clear();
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
        return View::message(viewui::text(
            &host::locale(),
            "Open a Kotlin Toolchain project to view show reports",
            "打开一个 Kotlin Toolchain 工程以查看 show 报表",
        ));
    };
    let root = project.root().ok().unwrap_or_default();
    let locale = host::locale();
    let query = load_tab(&root);
    let Some(snap) = load_cache(&root, query) else {
        // loading 标记已存在 = 加载在飞（定时器挂起或 load_for 正在跑）：
        // 只返回骨架屏，不重复调度。
        let fp = loading_fingerprint(&root, query);
        let first = loading()
            .lock()
            .expect("showview loading lock")
            .insert(fp.clone());
        let busy = is_loading(&root, query);
        if first && let Err(e) = host::schedule(LOAD_TIMER_ID, LOAD_DELAY_MS) {
            // 回退：宿主不支持调度就同步拉取（旧语义），不空白卡死。
            loading().lock().expect("showview loading lock").remove(&fp);
            eprintln!("[kc-show] schedule {LOAD_TIMER_ID} failed: {e}");
            let snap = run_cli(&project, &root, query);
            let collapsed = collapsed_keys(&root);
            return build_view(query, &snap, &collapsed, &locale, DataSource::Live, false);
        }
        return loading_view(query, &locale, busy);
    };
    let busy = is_loading(&root, query);
    let collapsed = collapsed_keys(&root);
    build_view(query, &snap, &collapsed, &locale, DataSource::Cached, busy)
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
    // 定时器路径接管 render 插入的标记：先摘除再跑（同 depview::load_pending
    // 的 drain 语义）。残余窗口（接受）：摘除到 CLI 写缓存之间，其他路径
    // （warmup 的 load_for）看到无标记会再跑一次——不做跨定时器互斥。
    loading()
        .lock()
        .expect("showview loading lock")
        .remove(&loading_fingerprint(&root, query));
    if load_for(&project, &root) {
        host::refresh_view(VIEW_ID);
    }
}

/// 按 root 参数化的后台加载入口（warmup 预热共用）：记忆的当前页签缓存
/// 缺失才跑 CLI（不 refresh，调用方决定），返回是否实际加载。loading 标记
/// 是「该报表的 CLI 在飞」的唯一事实：已在飞（render 定时器挂起中 / 另一
/// 路径正在跑）则直接返回 false，等那次加载写缓存，避免同一报表双跑 CLI。
pub fn load_for(project: &Project, root: &str) -> bool {
    let query = load_tab(root);
    if load_cache(root, query).is_some() {
        return false;
    }
    let fp = loading_fingerprint(root, query);
    {
        let mut set = loading().lock().expect("showview loading lock");
        if !set.insert(fp.clone()) {
            return false;
        }
    }
    run_cli(project, root, query);
    loading().lock().expect("showview loading lock").remove(&fp);
    true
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
            completed_at: now_secs(),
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
                completed_at: now_secs(),
            },
            Err(e) => ShowSnapshot {
                query,
                args,
                ok: false,
                stdout: String::new(),
                stderr: String::new(),
                error: Some(e.to_string()),
                cancelled: false,
                completed_at: now_secs(),
            },
        }
    };
    let locale = host::locale();
    if snap.cancelled {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            viewui::text(
                &locale,
                "Show report loading was cancelled; use Refresh in the view to retry",
                "show 报表加载已取消，点击视图的刷新按钮重试",
            ),
        );
    } else if !snap.ok {
        let message = if viewui::is_zh(&locale) {
            format!(
                "{} 失败或超时：{}",
                query.status_text(),
                failure_detail(&snap)
            )
        } else {
            format!(
                "{} failed or timed out: {}",
                query.status_text(),
                failure_detail(&snap)
            )
        };
        host::notify(NotificationLevel::Error, "Kotlin Toolchain: show", &message);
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
            // CLI 运行中忽略重复刷新（按钮此时已是禁用态，这是兜底）。
            if is_loading(&root, load_tab(&root)) {
                return Ok(());
            }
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
            // 旧 Tree 通道兼容：Modules 报表的模块行双击
            // （`module:<name>`）→ 打开该模块的 module.yaml。依赖页签的数字
            // 序号节点不命中；无模块文件语义的其余报表直接忽略。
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
            open_module(ctx, &root, name);
        }
        ViewEvent::Message(text) => {
            // HTML 页面脚本 openidea.postMessage(JSON.stringify({...})) →
            // 宿主回 Message。坏 JSON / 未知 type 静默忽略。
            let Ok(msg) = serde_json::from_str::<serde_json::Value>(&text) else {
                return Ok(());
            };
            let Some(kind) = msg.get("type").and_then(|v| v.as_str()) else {
                return Ok(());
            };
            match kind {
                "tab" => {
                    if let Some(cmd) = msg
                        .get("tab")
                        .and_then(|v| v.as_str())
                        .and_then(tab_from_key)
                    {
                        save_tab(&root, cmd);
                        host::refresh_view(view);
                    }
                }
                "refresh" => {
                    // CLI 运行中忽略重复刷新（与按钮通道同口径）。
                    if is_loading(&root, load_tab(&root)) {
                        return Ok(());
                    }
                    // 只失效当前页签报表的快照，其它报表切回时仍然即时。
                    let _ = host::storage::delete(&cache_storage_key(&root, load_tab(&root)));
                    host::refresh_view(view);
                }
                "open-module" => {
                    if load_tab(&root) == ShowCommand::Modules
                        && let Some(name) = msg.get("name").and_then(|v| v.as_str())
                    {
                        open_module(ctx, &root, name);
                    }
                }
                "run-task" => {
                    // Tasks 报表每行的 Run 按钮：仅 Tasks 页签生效，任务名
                    // 校验与 `kt-task` 命令口径一致（单 token、不以 - 开头）。
                    if load_tab(&root) == ShowCommand::Tasks
                        && let Some(task) = msg.get("task").and_then(|v| v.as_str())
                        && valid_task_name(task)
                    {
                        run_task(ctx, task);
                    }
                }
                _ => {}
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

/// Tasks 报表 Run 按钮的任务名校验：非空、≤256 字节、不含空白/控制字符、
/// 不以 `-` 开头（与 `lib.rs::kt_task_command` 的 CLI 选项口径一致）。
pub fn valid_task_name(task: &str) -> bool {
    !task.is_empty()
        && task.len() <= 256
        && !task.starts_with('-')
        && !task.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// 在日志页签运行 `kotlin task <task>`（与命令面板 `kt-task` 同款
/// `open_log_tab(ProcessLog)`、固定 key `kt-task`：重复点击复用同一日志
/// 页签并刷新输出）。失败打印诊断并弹错误通知，不静默。
fn run_task(ctx: &Invocation, task: &str) {
    if ctx.project().is_none() {
        return;
    }
    let title = format!("kotlin task {task}");
    let args = ["task", task];
    if let Err(e) = host::open_log_tab(
        "kt-task",
        &title,
        &openidea_plugin::details::ProcessLog::new(cli::KOTLIN_PROGRAM, &args),
    ) {
        eprintln!("[kc-show] run task {task} failed: {e}");
        host::notify(
            NotificationLevel::Error,
            "Kotlin Toolchain: task",
            &format!("could not run {task}: {e}"),
        );
    }
}

/// 打开指定模块 id 对应的 module.yaml（HTML 模块行 / 旧 Activate 共用）；
/// 未知模块名静默忽略。
fn open_module(ctx: &Invocation, root: &str, name: &str) {
    if let Some(project) = ctx.project() {
        let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
        let project_model = crate::model::read_project(root, &read);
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

// ---- 输出解析（0.15.0 实测格式）----

/// 剥掉 CLI 在标准输出前/中夹带的诊断盒框（`WEAK WARNING:` / `WARNING:` /
/// `ERROR:` / `INFO:` 等，盒顶 `╭─ <级别>…` 到盒底 `╰─`）。真实表格的
/// 顶/底边是 `╭────┬…` / `╰────┴…`（`╭─` 后无空格、长度大），不会误伤。
/// 幂等；CRLF 行按 `\r` 剥离；多个连续/分散警告框逐个跳过；无警告文本
/// 原样返回（仅按 `\n` 重新连接）。未闭合的盒框吞到结尾（CLI 不会产出
/// 这种，防御式处理）。
pub fn strip_cli_diagnostics(stdout: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    let mut skipping = false;
    for raw in stdout.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim_start();
        if skipping {
            let end = trimmed.trim_end();
            if end.starts_with("╰─") && end.chars().count() <= 3 {
                skipping = false;
            }
            continue;
        }
        if trimmed.starts_with("╭─ ") {
            skipping = true;
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

/// 盒式表格（`│ Name │ Type │ …` / `│ Check name │ ID of the plugin … │`
/// 行）的数据行：跳过边框行与表头。表头按字样识别（首行含 Name/Type 列，
/// 或 checks 表的 "Check name"/"ID of the plugin…" 列——均为 0.15.0 实测
/// 表头词），识别不到不跳行。先剥 CLI 诊断盒框再解析。
pub fn parse_box_table(stdout: &str) -> Vec<Vec<String>> {
    let cleaned = strip_cli_diagnostics(stdout);
    let mut rows = Vec::new();
    for line in cleaned.lines() {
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
    let cleaned = strip_cli_diagnostics(stdout);
    let mut sections: Vec<SettingsSection> = Vec::new();
    let mut messages: Vec<String> = Vec::new();
    let mut cur_group: Option<(String, Vec<String>)> = None;
    for raw in cleaned.lines() {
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
    let cleaned = strip_cli_diagnostics(stdout);
    cleaned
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

// ---- 视图 body 构造（HTML 富页面：Body::Html）----
//
// 原生 Tree 改成自包含 HTML 页面（宿主在沙盒 iframe 里渲染 Body::Html，
// CSP 允许内联样式/脚本与 data: 图片，自动注入 data-theme 与
// --openidea-* CSS 变量）。页面内所有来自 CLI 的文本先经 escape_html；
// 页签/刷新/打开模块经 `openidea.postMessage` → 宿主回 `ViewEvent::Message`
// （见 handle）。旧的 Tree 事件（Button/Activate）仍保留兼容。

/// 六个报表（页签顺序）。
const ALL_COMMANDS: [ShowCommand; 6] = [
    ShowCommand::Modules,
    ShowCommand::Tasks,
    ShowCommand::Dependencies,
    ShowCommand::Settings,
    ShowCommand::Checks,
    ShowCommand::CustomCommands,
];

/// HTML 文本/属性转义（`& < > " '`）。
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 页签 key（消息协议 `{"type":"tab","tab":"<key>"}` 与按钮 id 共用词）。
pub fn tab_key(cmd: ShowCommand) -> &'static str {
    match cmd {
        ShowCommand::Modules => "modules",
        ShowCommand::Tasks => "tasks",
        ShowCommand::Dependencies => "dependencies",
        ShowCommand::Settings => "settings",
        ShowCommand::Checks => "checks",
        ShowCommand::CustomCommands => "commands",
    }
}

/// 页签 key → 报表子命令；未知词返回 None。
pub fn tab_from_key(key: &str) -> Option<ShowCommand> {
    ALL_COMMANDS
        .iter()
        .copied()
        .find(|cmd| tab_key(*cmd) == key)
}

fn tab_label(cmd: ShowCommand, locale: &str) -> String {
    let zh = viewui::is_zh(locale);
    let en = match cmd {
        ShowCommand::Modules => "Modules",
        ShowCommand::Tasks => "Tasks",
        ShowCommand::Dependencies => "Dependencies",
        ShowCommand::Settings => "Settings",
        ShowCommand::Checks => "Checks",
        ShowCommand::CustomCommands => "Commands",
    };
    if !zh {
        return en.to_string();
    }
    match cmd {
        ShowCommand::Modules => "模块",
        ShowCommand::Tasks => "任务",
        ShowCommand::Dependencies => "依赖",
        ShowCommand::Settings => "生效配置",
        ShowCommand::Checks => "检查",
        ShowCommand::CustomCommands => "命令",
    }
    .to_string()
}

/// 按 CLI `show modules` 的 product 列（如 `jvm/app`、`android/app`、
/// `kmp/lib`、`ios/app`、`wasm-js/app`）归类产品类型。
pub fn product_kind(product: &str) -> &'static str {
    let p = product.to_lowercase();
    if p.contains("android") {
        "android"
    } else if p.contains("ios") || p.contains("apple") || p.contains("macos") {
        "apple"
    } else if p.contains("kmp") || p.contains("kotlin") || p.contains("multiplatform") {
        "kotlin"
    } else if p.contains("jvm") || p.contains("java") {
        "java"
    } else if p.contains("wasm") || p.contains("js") || p.contains("web") {
        "web"
    } else if p.contains("lib") {
        "library"
    } else {
        "cube"
    }
}

fn product_color(kind: &str) -> &'static str {
    match kind {
        "android" => "green",
        "apple" => "cyan",
        "kotlin" => "purple",
        "java" => "blue",
        "web" => "amber",
        "library" => "purple",
        _ => "rose",
    }
}

fn product_icon_svg(kind: &str) -> &'static str {
    match kind {
        "android" => IC_ANDROID,
        "apple" => IC_APPLE,
        "kotlin" => IC_KOTLIN,
        "java" => IC_JAVA,
        "web" => IC_WEB,
        "library" => IC_LIBRARY,
        _ => IC_CUBE,
    }
}

const IC_CUBE: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.5 3.5 7v10L12 21.5 20.5 17V7L12 2.5Z"/><path d="M3.5 7 12 11.5 20.5 7"/><path d="M12 11.5V21.5"/></svg>"#;
const IC_BOLT: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M13 2 4 14h7l-1 8 9-12h-7l1-8Z"/></svg>"#;
const IC_TREE: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="12" r="2.2"/><path d="M6 7.2v9.6M8.2 5h3.3a3 3 0 0 1 3 3v1.8M8.2 19h3.3a3 3 0 0 0 3-3v-1.8"/></svg>"#;
const IC_SLIDERS: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="18" cy="18" r="2"/></svg>"#;
const IC_SHIELD: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 2.5 4 5.5v6c0 5 3.4 8.6 8 10 4.6-1.4 8-5 8-10v-6l-8-3Z"/><path d="m8.5 12 2.5 2.5 4.5-5"/></svg>"#;
const IC_TERMINAL: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="4" width="19" height="16" rx="2.5"/><path d="m6.5 9 3.5 3-3.5 3M13 15h4.5"/></svg>"#;
const IC_BRAND: &str = r#"<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3 3 8l9 5 9-5-9-5Z"/><path d="m3 13 9 5 9-5"/></svg>"#;
const IC_REFRESH: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11a8 8 0 0 0-14.3-4.9L4 8"/><path d="M4 4v4h4"/><path d="M4 13a8 8 0 0 0 14.3 4.9L20 16"/><path d="M20 20v-4h-4"/></svg>"#;
const IC_WARN: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3 2.5 20h19L12 3Z"/><path d="M12 9.5v5M12 17.2v.3"/></svg>"#;
const IC_CANCEL: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M9 9l6 6M15 9l-6 6"/></svg>"#;
const IC_PLAY: &str = r#"<svg viewBox="0 0 24 24" width="11" height="11" fill="currentColor" stroke="none" aria-hidden="true"><path d="M7 4.5v15l12.5-7.5L7 4.5Z"/></svg>"#;
const IC_EMPTY: &str = r#"<svg viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="11" cy="11" r="6.5"/><path d="m16 16 5 5"/></svg>"#;

const IC_ANDROID: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 13h16v5.5a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5V13Z"/><path d="M4 13a8 8 0 0 1 16 0"/><path d="m6.5 5.5 1.4 2M17.5 5.5l-1.4 2"/><circle cx="9" cy="10.5" r=".7"/><circle cx="15" cy="10.5" r=".7"/></svg>"#;
const IC_APPLE: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M16.2 12.6c0-2.2 1.8-3.3 1.9-3.4-1-1.5-2.6-1.7-3.2-1.7-1.4-.1-2.7.8-3.4.8-.7 0-1.8-.8-3-.8-1.5 0-2.9.9-3.7 2.3-1.6 2.7-.4 6.8 1.1 9 .8 1.1 1.6 2.3 2.8 2.2 1.1 0 1.5-.7 2.9-.7s1.7.7 2.9.7 2-1.1 2.7-2.2c.8-1.2 1.2-2.4 1.2-2.5-.1 0-2.2-.9-2.2-3.7Z"/><path d="M13.8 5.3c.6-.7 1-1.8.9-2.8-.9.1-2 .6-2.7 1.4-.6.6-1.1 1.7-.9 2.7 1 .1 2-.5 2.7-1.3Z"/></svg>"#;
const IC_KOTLIN: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="4" y="4" width="16" height="16" rx="2"/><path d="M8 8v8M16 8l-6 4 6 4"/></svg>"#;
const IC_JAVA: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 10h11v5.5a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4V10Z"/><path d="M16 11h2.2a2 2 0 0 1 0 4H16"/><path d="M8 3.5c0 1 1 1.5 1 2.5M12 3c0 1 1 1.5 1 2.5"/></svg>"#;
const IC_WEB: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17"/><path d="M12 3.5c2.4 2.4 3.7 5.3 3.7 8.5s-1.3 6.1-3.7 8.5c-2.4-2.4-3.7-5.3-3.7-8.5s1.3-6.1 3.7-8.5Z"/></svg>"#;
const IC_LIBRARY: &str = r#"<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 4h3.5v16H5zM10.5 4h3.5v16h-3.5z"/><path d="m16.5 5 3.4 14.3"/></svg>"#;

fn tab_icon_svg(cmd: ShowCommand) -> &'static str {
    match cmd {
        ShowCommand::Modules => IC_CUBE,
        ShowCommand::Tasks => IC_BOLT,
        ShowCommand::Dependencies => IC_TREE,
        ShowCommand::Settings => IC_SLIDERS,
        ShowCommand::Checks => IC_SHIELD,
        ShowCommand::CustomCommands => IC_TERMINAL,
    }
}

const SHOW_CSS: &str = r#"
:root{
  --semantic-green:#16a34a; --semantic-amber:#d97706; --semantic-red:#dc2626;
  --dot-blue:#2563eb; --dot-purple:#7c3aed; --dot-cyan:#0891b2; --dot-amber:#d97706; --dot-green:#16a34a; --dot-rose:#e11d48;
  --hairline:rgba(127,127,127,.24); --hairline-soft:rgba(127,127,127,.14);
  --tint-1:rgba(127,127,127,.055); --tint-2:rgba(127,127,127,.10);
}
[data-theme="dark"]{
  --semantic-green:#4ade80; --semantic-amber:#fbbf24; --semantic-red:#f87171;
  --dot-blue:#60a5fa; --dot-purple:#a78bfa; --dot-cyan:#22d3ee; --dot-amber:#fbbf24; --dot-green:#4ade80; --dot-rose:#fb7185;
  --hairline:rgba(255,255,255,.16); --hairline-soft:rgba(255,255,255,.09);
  --tint-1:rgba(255,255,255,.04); --tint-2:rgba(255,255,255,.075);
}
*{box-sizing:border-box}
html,body{height:100%;margin:0}
body{
  background:var(--openidea-bg,#ffffff);
  color:var(--openidea-fg,#1f2328);
  font-family:var(--openidea-font-ui,system-ui,-apple-system,"Segoe UI",Roboto,sans-serif);
  font-size:12.5px;
  line-height:1.45;
  font-variant-numeric:tabular-nums;
}
.mono{font-family:var(--openidea-font-mono,ui-monospace,SFMono-Regular,Consolas,monospace)}
.muted{color:var(--openidea-fg-muted,#6b7280)}
.app{display:flex;flex-direction:column;height:100%;min-height:0}
/* ---- header: 40px, neutral ── */
.head{
  display:flex;align-items:center;gap:8px;height:40px;padding:0 12px;flex:none;
  border-bottom:1px solid var(--openidea-border,var(--hairline));background:transparent;
}
.brand{display:flex;align-items:center;gap:8px;min-width:0;flex:1}
.logo{
  display:inline-flex;align-items:center;justify-content:center;width:22px;height:22px;border-radius:5px;
  color:var(--openidea-accent,var(--dot-blue));background:var(--tint-2);
}
.logo svg{width:14px;height:14px}
.titles{min-width:0;display:flex;align-items:baseline;gap:8px}
.title{font-size:13.5px;font-weight:650;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328))}
.subtitle{font-size:11.5px;color:var(--openidea-fg-muted,#6b7280);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-family:var(--openidea-font-mono,ui-monospace,monospace)}
.head-actions{display:flex;align-items:center;gap:6px;flex:none}
.pill{
  display:inline-flex;align-items:center;gap:5px;height:20px;padding:0 7px;border-radius:4px;font-size:11px;font-weight:600;
  border:1px solid var(--openidea-border,var(--hairline));background:transparent;color:var(--openidea-fg-muted,#6b7280);white-space:nowrap;
}
.pill::before{content:"";width:6px;height:6px;border-radius:50%;background:currentColor;flex:none}
.pill-ready{color:var(--semantic-green)}
.pill-loading{color:var(--openidea-accent,var(--dot-blue))}
.pill-failed{color:var(--semantic-red)}
.pill-cancelled{color:var(--semantic-amber)}
.icon-btn{
  display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;border-radius:5px;
  border:1px solid var(--openidea-border,var(--hairline));background:transparent;color:var(--openidea-fg-muted,#6b7280);
  cursor:pointer;transition:background .12s ease,color .12s ease;
}
.icon-btn svg{width:14px;height:14px}
.icon-btn:hover{background:var(--openidea-bg-hover,var(--tint-2));color:var(--openidea-fg,#1f2328)}
.icon-btn:focus-visible,.tab:focus-visible,.btn:focus-visible,.module-row:focus-visible{
  outline:2px solid var(--openidea-focus-ring,var(--openidea-accent,var(--dot-blue)));outline-offset:-2px;
}
/* ---- flat editor-style tab strip: single accent underline, monochrome icons ---- */
.tabs{
  display:flex;flex-wrap:nowrap;gap:2px;padding:0 10px;height:33px;flex:none;
  overflow-x:auto;scrollbar-width:none;scroll-snap-type:x proximity;
  background:transparent;border:0;border-bottom:1px solid var(--openidea-border,var(--hairline));border-radius:0;box-shadow:none;
}
.tabs::-webkit-scrollbar{display:none}
.tab{
  flex:0 0 auto;scroll-snap-align:start;
  display:inline-flex;align-items:center;gap:6px;height:32px;padding:0 10px;
  border:0;border-radius:4px 4px 0 0;background:transparent;
  color:var(--openidea-fg-muted,#6b7280);font:inherit;font-size:12.5px;font-weight:500;cursor:pointer;white-space:nowrap;
  transition:background .12s ease,color .12s ease;
}
.tab .tab-ic{display:inline-flex;align-items:center;justify-content:center;width:16px;height:16px;background:transparent;color:inherit;opacity:.9}
.tab .tab-ic svg{width:15px;height:15px;stroke-width:1.5}
.tab:hover{background:var(--openidea-bg-hover,var(--tint-1));color:var(--openidea-fg,#1f2328)}
.tab.active{
  background:transparent;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328));font-weight:600;
  box-shadow:inset 0 -2px 0 var(--openidea-accent,var(--dot-blue));
}
.tab.active .tab-ic{opacity:1;color:var(--openidea-accent,var(--dot-blue))}
.tab[data-tab="modules"],.tab[data-tab="tasks"],.tab[data-tab="dependencies"],
.tab[data-tab="settings"],.tab[data-tab="checks"],.tab[data-tab="commands"]{--tab-color:var(--openidea-accent,var(--dot-blue))}
/* ---- content ---- */
.content{flex:1;min-height:0;overflow:auto;padding:10px 12px 14px}
.content::-webkit-scrollbar{width:10px;height:10px}
.content::-webkit-scrollbar-thumb{background:var(--openidea-border,var(--hairline));border-radius:4px;border:2px solid transparent;background-clip:content-box}
.card{
  background:var(--openidea-bg-elevated,var(--openidea-bg,#ffffff));
  border:1px solid var(--openidea-border,var(--hairline));border-radius:6px;box-shadow:none;
}
.list{display:flex;flex-direction:column;gap:4px}
.row{display:flex;align-items:center;gap:8px;min-height:30px;padding:5px 8px;min-width:0}
.row:hover{background:var(--openidea-bg-hover,var(--tint-1))}
.module-row{cursor:pointer;border-radius:6px}
/* monochrome line icons (inherit muted text color; no colored bubbles) */
.ic{display:inline-flex;align-items:center;justify-content:center;width:22px;height:22px;border-radius:5px;flex:none;color:var(--openidea-fg-muted,#6b7280);background:transparent}
.ic svg{width:16px;height:16px;stroke-width:1.5}
.module-row:hover .ic,.check-row .ic,.cmd-row .ic{color:var(--openidea-fg,#1f2328)}
.ic-blue,.ic-purple,.ic-cyan,.ic-amber,.ic-green,.ic-rose{color:var(--openidea-fg-muted,#6b7280);background:transparent}
.name{font-weight:600;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328));word-break:break-word}
/* neutral tags with a 6px semantic dot (no candy-colored badges) */
.badge{
  display:inline-flex;align-items:center;gap:5px;height:18px;padding:0 6px;border-radius:4px;font-size:11px;font-weight:550;
  white-space:nowrap;letter-spacing:.01em;color:var(--openidea-fg-muted,#6b7280);
  background:var(--tint-1);border:1px solid var(--openidea-border,var(--hairline-soft));
}
.badge::before{content:"";width:6px;height:6px;border-radius:50%;background:var(--dot,var(--openidea-fg-muted));flex:none}
.badge-blue{--dot:var(--dot-blue)}
.badge-purple{--dot:var(--dot-purple)}
.badge-cyan{--dot:var(--dot-cyan)}
.badge-amber{--dot:var(--dot-amber)}
.badge-green{--dot:var(--dot-green)}
.badge-rose{--dot:var(--dot-rose)}
.desc{flex:1;min-width:0;font-size:11.5px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--openidea-fg-muted,#6b7280)}
.open-btn{
  margin-left:auto;flex:none;font-size:11px;font-weight:600;color:var(--openidea-fg-muted,#6b7280);
  padding:2px 6px;border-radius:4px;border:1px solid var(--openidea-border,var(--hairline));background:transparent;
}
.module-row:hover .open-btn{color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328));border-color:var(--openidea-fg-muted,#6b7280)}
.dot{width:6px;height:6px;border-radius:50%;flex:none;background:var(--openidea-fg-muted,#6b7280)}
.dot-amber{background:var(--openidea-fg-muted,#6b7280)}
.chips{display:flex;flex-wrap:wrap;gap:4px;justify-content:flex-start;min-width:0}
.chip{
  padding:1px 6px;border-radius:4px;font-size:11px;color:var(--openidea-fg-muted,#6b7280);
  background:var(--tint-1);border:1px solid var(--openidea-border,var(--hairline-soft));
  max-width:100%;overflow-wrap:anywhere;word-break:break-word;
}
.chip-amber{color:var(--openidea-fg-muted,#6b7280);background:var(--tint-1)}
.task-row{display:block;padding:7px 9px;border-radius:6px}
.task-head{display:flex;align-items:flex-start;gap:8px;min-width:0}
.task-name{flex:1;min-width:0;font-weight:600;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328));overflow-wrap:anywhere;word-break:break-word}
.task-deps{display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:flex-start;margin-top:5px;padding-left:14px;min-width:0}
.task-none{font-size:11.5px}
.run-btn{
  flex:none;display:inline-flex;align-items:center;gap:4px;height:23px;padding:0 7px;border-radius:4px;
  border:1px solid var(--openidea-border,var(--hairline));background:transparent;color:var(--openidea-fg-muted,#6b7280);
  font:inherit;font-size:11px;font-weight:600;cursor:pointer;white-space:nowrap;
  transition:background .12s ease,color .12s ease,border-color .12s ease;
}
.run-btn svg{width:10px;height:10px;flex:none}
.run-btn:hover{background:var(--openidea-bg-hover,var(--tint-2));color:var(--openidea-accent,var(--dot-blue));border-color:var(--openidea-accent,var(--dot-blue))}
.run-btn:focus-visible{outline:2px solid var(--openidea-focus-ring,var(--openidea-accent,var(--dot-blue)));outline-offset:-2px}
/* ---- empty / error / loading ---- */
.empty,.panel{display:flex;align-items:flex-start;gap:10px;padding:12px;border-radius:6px}
.empty{flex-direction:column;align-items:center;text-align:center;gap:6px;padding:22px 14px;border:1px dashed var(--openidea-border,var(--hairline))}
.empty-title{font-weight:600;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328))}
.panel{flex-direction:row;border:1px solid var(--openidea-border,var(--hairline));box-shadow:none;background:var(--tint-1)}
.panel-error{background:color-mix(in srgb,var(--semantic-red) 7%,transparent);border-color:var(--hairline);border-left:2px solid var(--semantic-red)}
.panel-error .panel-ic{color:var(--semantic-red)}
.panel-cancel{background:color-mix(in srgb,var(--semantic-amber) 7%,transparent);border-color:var(--hairline);border-left:2px solid var(--semantic-amber)}
.panel-cancel .panel-ic{color:var(--semantic-amber)}
.panel-ic{display:inline-flex;flex:none;padding-top:1px}
.panel-ic svg{width:16px;height:16px}
.panel-body{flex:1;min-width:0;display:flex;flex-direction:column;gap:5px}
.panel-title{font-weight:600;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328))}
.panel-detail{font-size:11.5px;word-break:break-word}
.panel-lines{margin:0;padding:6px 8px;border-radius:4px;background:var(--tint-1);border:1px solid var(--openidea-border,var(--hairline-soft));font-size:11.5px;white-space:pre-wrap;word-break:break-word;max-height:200px;overflow:auto}
.panel-actions{display:flex;gap:6px;margin-top:2px}
.btn{
  display:inline-flex;align-items:center;gap:5px;height:26px;padding:0 10px;border-radius:5px;
  border:1px solid var(--openidea-border,var(--hairline));background:transparent;color:var(--openidea-fg,#1f2328);
  font:inherit;font-size:11.5px;font-weight:600;cursor:pointer;
}
.btn-primary{background:var(--openidea-accent,var(--dot-blue));border-color:var(--openidea-accent,var(--dot-blue));color:#fff}
.btn:hover{filter:brightness(1.06)}
.loading-panel{display:flex;flex-direction:column;align-items:center;gap:8px;padding:22px 14px}
.loading-title{font-weight:600;color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328))}
.spinner{
  width:18px;height:18px;border-radius:50%;border:2px solid var(--tint-2);border-top-color:var(--openidea-accent,var(--dot-blue));
  animation:spin .9s linear infinite;
}
@keyframes spin{to{transform:rotate(360deg)}}
.skeleton{width:min(380px,80%);display:flex;flex-direction:column;gap:6px;margin-top:4px}
.sk-row{height:9px;border-radius:4px;background:var(--tint-2);animation:pulse 1.3s ease-in-out infinite}
.sk-row.short{width:62%}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:.45}}
@media (prefers-reduced-motion: reduce){
  .spinner,.sk-row{animation:none}
  .tab,.icon-btn{transition:none}
}
/* ---- details / dependencies / settings ---- */
details.dep-module,details.settings-module,details.messages{padding:0;overflow:hidden;margin-bottom:6px}
details>summary{
  list-style:none;cursor:pointer;display:flex;align-items:center;gap:7px;min-height:30px;padding:5px 9px;
}
details>summary::-webkit-details-marker{display:none}
details>summary:hover{background:var(--openidea-bg-hover,var(--tint-1))}
details>summary::after{content:"▾";margin-left:auto;color:var(--openidea-fg-muted,#6b7280);font-size:10px;transition:transform .12s ease}
details:not([open])>summary::after{transform:rotate(-90deg)}
.dep-block{padding:3px 9px 8px;border-top:1px solid var(--openidea-border,var(--hairline-soft))}
.block-head{display:flex;flex-wrap:wrap;gap:4px;padding:5px 0}
.empty-inline{font-size:11.5px;padding:2px 0 3px}
.dep-tree{list-style:none;margin:0;padding-left:12px;border-left:1px solid var(--openidea-border,var(--hairline-soft))}
ul.dep-tree ul{list-style:none;margin:0;padding-left:12px;border-left:1px solid var(--openidea-border,var(--hairline-soft))}
.dep-tree li{padding:1px 0}
.dep-node{display:inline-block;padding:0 3px;border-radius:4px;font-size:11.5px;word-break:break-all;color:var(--openidea-fg,#1f2328)}
.dep-node:hover{background:var(--openidea-bg-hover,var(--tint-1))}
.dep-module-ref{color:var(--openidea-fg-strong,var(--openidea-fg,#1f2328));font-weight:600}
.raw-line{font-size:11.5px;color:var(--openidea-fg-muted,#6b7280);padding:1px 0;word-break:break-word}
.settings-group{padding:2px 9px 8px;border-top:1px solid var(--openidea-border,var(--hairline-soft))}
.group-title{font-size:11px;font-weight:600;letter-spacing:.04em;text-transform:uppercase;color:var(--openidea-fg-muted,#6b7280);padding:6px 0 4px}
pre.yaml{
  margin:0;padding:6px 8px;border-radius:4px;background:var(--tint-1);border:1px solid var(--openidea-border,var(--hairline-soft));
  font-size:11.5px;line-height:1.5;overflow:auto;max-height:320px;white-space:pre;
}
.y-key{color:var(--openidea-accent,var(--dot-blue))}
.y-val{color:var(--openidea-fg,#1f2328)}
.y-comment{color:var(--openidea-fg-muted,#6b7280)}
"#;

/// 运行态刷新按钮（禁用 + spinner）与过滤框（Show 页局部，叠加在
/// SHOW_CSS 之后；`[data-filter-item][hidden]` 兜底覆盖 display 规则）。
const SHOW_EXTRA_CSS: &str = r#"
.show-filter{height:24px;width:150px;padding:0 7px;border-radius:5px;border:1px solid var(--openidea-border,var(--hairline));background:transparent;color:var(--openidea-fg,#1f2328);font:inherit;font-size:11.5px}
.show-filter::placeholder{color:var(--openidea-fg-muted,#6b7280)}
.show-filter:focus-visible{outline:2px solid var(--openidea-focus-ring,var(--openidea-accent,var(--dot-blue)));outline-offset:-1px}
.icon-btn[disabled]{opacity:.55;cursor:default;pointer-events:none}
.icon-btn.spinning svg{animation:spin .9s linear infinite}
.filter-empty{color:var(--openidea-fg-muted,#6b7280);font-size:11.5px;padding:8px 2px}
[data-filter-item][hidden]{display:none !important}
"#;

const SHOW_JS: &str = r#"
(function(){
  function post(msg){
    try {
      if (window.openidea && typeof window.openidea.postMessage === 'function') {
        window.openidea.postMessage(JSON.stringify(msg));
      }
    } catch (e) {}
  }
  function target(ev){
    var el = ev.target;
    if (!el || typeof el.closest !== 'function') return null;
    return el.closest('[data-tab],[data-refresh],[data-open-module],[data-run-task]');
  }
  function activate(el){
    if (el.hasAttribute('data-tab')) { post({type:'tab', tab: el.getAttribute('data-tab')}); }
    else if (el.hasAttribute('data-refresh')) { post({type:'refresh'}); }
    else if (el.hasAttribute('data-open-module')) { post({type:'open-module', name: el.getAttribute('data-open-module')}); }
    else if (el.hasAttribute('data-run-task')) { post({type:'run-task', task: el.getAttribute('data-run-task')}); }
  }
  document.addEventListener('click', function(ev){
    var el = target(ev);
    if (!el) return;
    if (el.hasAttribute('data-run-task')) { ev.preventDefault(); ev.stopPropagation(); activate(el); return; }
    if (el.hasAttribute('data-open-module') && ev.detail > 1) return;
    activate(el);
  });
  document.addEventListener('dblclick', function(ev){
    var el = target(ev);
    if (el && el.hasAttribute('data-open-module')) activate(el);
  });
  document.addEventListener('keydown', function(ev){
    if (ev.key !== 'Enter' && ev.key !== ' ') return;
    var el = target(ev);
    if (!el) return;
    ev.preventDefault();
    activate(el);
  });
})();
"#;

fn page_html(
    query: ShowCommand,
    status_kind: &str,
    status_label: &str,
    subtitle: &str,
    body: &str,
    busy: bool,
    locale: &str,
) -> String {
    let mut s = String::with_capacity(4096 + body.len());
    s.push_str("<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\"><style>");
    s.push_str(SHOW_CSS);
    s.push_str(SHOW_EXTRA_CSS);
    s.push_str("</style></head><body><div class=\"app\">");
    // 页头：图标块 + 标题 + 当前状态 pill + Refresh。
    s.push_str("<header class=\"head\"><div class=\"brand\"><span class=\"logo\">");
    s.push_str(IC_BRAND);
    s.push_str("</span><div class=\"titles\"><div class=\"title\">Kotlin Show</div><div class=\"subtitle\">");
    s.push_str(&escape_html(subtitle));
    s.push_str("</div></div></div><div class=\"head-actions\"><span class=\"pill pill-");
    s.push_str(status_kind);
    s.push_str("\">");
    s.push_str(status_label);
    // 头部右侧：过滤框（纯前端过滤）+ 刷新按钮（CLI 运行中禁用 + spinner）。
    let refresh_title = escape_html(viewui::text(locale, "Refresh", "刷新"));
    let filter_placeholder = escape_html(viewui::text(locale, "Filter", "过滤"));
    s.push_str(
        "</span><input type=\"search\" class=\"show-filter\" data-filter-input placeholder=\"",
    );
    s.push_str(&filter_placeholder);
    s.push_str("\" aria-label=\"");
    s.push_str(&filter_placeholder);
    s.push_str("\" autocomplete=\"off\">");
    if busy {
        s.push_str("<button type=\"button\" class=\"icon-btn refresh-btn spinning\" data-refresh disabled title=\"");
    } else {
        s.push_str("<button type=\"button\" class=\"icon-btn refresh-btn\" data-refresh title=\"");
    }
    s.push_str(&refresh_title);
    s.push_str("\" aria-label=\"");
    s.push_str(&refresh_title);
    s.push_str("\">");
    s.push_str(IC_REFRESH);
    s.push_str("</button></div></header>");

    // 六个彩色 pill 页签。
    s.push_str("<nav class=\"tabs\" role=\"tablist\">");
    for cmd in ALL_COMMANDS {
        let active = cmd == query;
        s.push_str("<button type=\"button\" class=\"tab");
        if active {
            s.push_str(" active");
        }
        s.push_str("\" role=\"tab\" data-tab=\"");
        s.push_str(tab_key(cmd));
        s.push_str("\" aria-selected=\"");
        s.push_str(if active { "true" } else { "false" });
        s.push_str("\"><span class=\"tab-ic\">");
        s.push_str(tab_icon_svg(cmd));
        s.push_str("</span><span>");
        s.push_str(&tab_label(cmd, locale));
        s.push_str("</span></button>");
    }
    s.push_str("</nav><main class=\"content\">");
    s.push_str("<div class=\"filter-empty\" data-filter-empty hidden>");
    s.push_str(&escape_html(viewui::text(
        locale,
        "No matching entries",
        "没有匹配的条目",
    )));
    s.push_str("</div>");
    s.push_str(body);
    s.push_str("</main></div><script>");
    s.push_str(SHOW_JS);
    s.push_str(viewui::FILTER_JS);
    s.push_str("</script></body></html>");
    s
}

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

fn empty_state_html(title: &str, detail: &str) -> String {
    format!(
        "<div class=\"empty\"><span class=\"ic ic-cyan\">{IC_EMPTY}</span><div class=\"empty-title\">{}</div><div class=\"muted\">{}</div></div>",
        escape_html(title),
        escape_html(detail)
    )
}

fn error_panel_html(title: &str, detail: &str, lines: &[String], locale: &str) -> String {
    let retry = escape_html(viewui::text(locale, "Retry", "重试"));
    let mut s = String::new();
    s.push_str("<div class=\"panel panel-error\"><span class=\"panel-ic\">");
    s.push_str(IC_WARN);
    s.push_str("</span><div class=\"panel-body\"><div class=\"panel-title\">");
    s.push_str(&escape_html(title));
    s.push_str("</div><div class=\"panel-detail mono\">");
    s.push_str(&escape_html(detail));
    s.push_str("</div>");
    if !lines.is_empty() {
        s.push_str("<pre class=\"panel-lines mono\">");
        for line in lines {
            s.push_str(&escape_html(line));
            s.push('\n');
        }
        s.push_str("</pre>");
    }
    s.push_str("<div class=\"panel-actions\"><button type=\"button\" class=\"btn btn-primary\" data-refresh>");
    s.push_str(&retry);
    s.push_str("</button></div>");
    s.push_str("</div></div>");
    s
}

fn cancelled_panel_html(locale: &str) -> String {
    let title = viewui::text(
        locale,
        "Show report load was cancelled",
        "show 报表加载已取消",
    );
    let detail = viewui::text(locale, "Press Refresh to retry", "点击刷新按钮重试");
    let retry = viewui::text(locale, "Retry", "重试");
    format!(
        "<div class=\"panel panel-cancel\"><span class=\"panel-ic\">{IC_CANCEL}</span><div class=\"panel-body\"><div class=\"panel-title\">{}</div><div class=\"muted\">{}</div><div class=\"panel-actions\"><button type=\"button\" class=\"btn btn-primary\" data-refresh>{}</button></div></div></div>",
        escape_html(title),
        escape_html(detail),
        escape_html(retry)
    )
}

fn loading_body_html(query: ShowCommand, locale: &str) -> String {
    let title = if viewui::is_zh(locale) {
        format!("加载中：{}…", query.status_text())
    } else {
        format!("Loading: {}…", query.status_text())
    };
    let detail = viewui::text(
        locale,
        "kotlin show is running in the background; the page refreshes when it finishes",
        "kotlin show 在后台运行，完成后自动刷新",
    );
    format!(
        "<div class=\"loading-panel\"><div class=\"spinner\" aria-hidden=\"true\"></div><div class=\"loading-title\">{}</div><div class=\"muted\">{}</div><div class=\"skeleton\" aria-hidden=\"true\"><div class=\"sk-row\"></div><div class=\"sk-row short\"></div><div class=\"sk-row\"></div><div class=\"sk-row short\"></div></div></div>",
        escape_html(&title),
        escape_html(detail)
    )
}

fn modules_html(stdout: &str, locale: &str) -> String {
    let rows = parse_box_table(stdout);
    if rows.is_empty() {
        return empty_state_html(
            viewui::text(locale, "No module output", "没有模块输出"),
            "kotlin show modules returned no rows",
        );
    }
    let mut s = String::from("<div class=\"list\">");
    for cells in &rows {
        let name = cells.first().cloned().unwrap_or_default();
        let rest: Vec<String> = cells.get(1..).map(|r| r.to_vec()).unwrap_or_default();
        let product = rest.first().cloned().unwrap_or_default();
        let desc = rest.get(1..).map(|r| r.join(" · ")).unwrap_or_default();
        let esc_name = escape_html(&name);
        let esc_product = escape_html(&product);
        let kind = product_kind(&product);
        let color = product_color(kind);
        let icon = product_icon_svg(kind);
        s.push_str(&format!(
            "<div class=\"row card module-row\" data-filter-item data-open-module=\"{esc_name}\" role=\"button\" tabindex=\"0\" title=\"Open module.yaml\"><span class=\"ic ic-{color} ic-product-{kind}\" data-icon=\"{kind}\">{icon}</span><span class=\"name mono\">{esc_name}</span>"
        ));
        if !product.is_empty() {
            s.push_str(&format!(
                "<span class=\"badge badge-{color}\">{esc_product}</span>"
            ));
        }
        if !desc.is_empty() {
            s.push_str(&format!(
                "<span class=\"muted desc\">{}</span>",
                escape_html(&desc)
            ));
        }
        let open_label = viewui::text(locale, "Open", "打开");
        s.push_str(&format!(
            "<span class=\"open-btn\">{}</span></div>",
            open_label
        ));
    }
    s.push_str("</div>");
    s
}

fn tasks_html(stdout: &str, locale: &str) -> String {
    let tasks = parse_tasks(stdout);
    if tasks.is_empty() {
        return empty_state_html(
            viewui::text(locale, "No task output", "没有任务输出"),
            "kotlin show tasks returned no rows",
        );
    }
    let mut s = String::from("<div class=\"list\">");
    for (task, deps) in &tasks {
        // 两行卡片布局：第一行琥珀圆点 + 任务名（占满宽度、可优雅断行），
        // 第二行依赖 chips 左对齐、可换行、单个 chip 内部可折行。
        let zh = viewui::is_zh(locale);
        let run_title = viewui::text(locale, "Run task", "运行任务");
        let run_label = viewui::text(locale, "Run", "运行");
        let esc_task = escape_html(task);
        s.push_str("<div class=\"card task-row\" data-filter-item><div class=\"task-head\"><span class=\"dot dot-amber\"></span><span class=\"name mono task-name\">");
        s.push_str(&esc_task);
        s.push_str(&format!(
            "</span><button type=\"button\" class=\"run-btn\" data-run-task=\"{esc_task}\" title=\"{run_title}\" aria-label=\"{run_title}\">{IC_PLAY}<span>{run_label}</span></button></div>"
        ));
        if deps.is_empty() {
            let none_label = if zh { "无依赖" } else { "no dependencies" };
            s.push_str(&format!(
                "<div class=\"task-deps\"><span class=\"muted task-none\">{}</span></div>",
                none_label
            ));
        } else {
            s.push_str("<div class=\"task-deps\">");
            for dep in deps {
                s.push_str(&format!(
                    "<span class=\"chip chip-amber mono\">{}</span>",
                    escape_html(dep)
                ));
            }
            s.push_str("</div>");
        }
        s.push_str("</div>");
    }
    s.push_str("</div>");
    s
}

fn push_dep_html(out: &mut String, nodes: &[depview::DepNode]) {
    for node in nodes {
        let cls = if node.label.starts_with("Module ") {
            "dep-node dep-module-ref mono"
        } else {
            "dep-node mono"
        };
        out.push_str(&format!(
            "<li><span class=\"{cls}\">{}</span>",
            escape_html(&node.label)
        ));
        if !node.children.is_empty() {
            out.push_str("<ul>");
            push_dep_html(out, &node.children);
            out.push_str("</ul>");
        }
        out.push_str("</li>");
    }
}

fn dependencies_html(stdout: &str, locale: &str) -> String {
    let zh = viewui::is_zh(locale);
    let cleaned = strip_cli_diagnostics(stdout);
    let report = depview::parse_dependencies(&cleaned);
    let mut out = String::new();
    for sec in &report.modules {
        out.push_str("<details class=\"card dep-module\" data-filter-item open><summary>");
        out.push_str(&format!(
            "<span class=\"ic ic-purple\">{IC_TREE}</span><span class=\"name mono\">{}</span><span class=\"badge badge-purple\">{}</span></summary>",
            escape_html(&sec.name),
            if zh {
                format!("{} 个作用域", sec.blocks.len())
            } else {
                format!("{} scopes", sec.blocks.len())
            }
        ));
        for block in &sec.blocks {
            out.push_str("<div class=\"dep-block\"><div class=\"block-head\">");
            for meta in &block.metadata {
                let (cls, text) = if let Some(v) = meta.strip_prefix("scope = ") {
                    ("badge-amber", format!("scope {v}"))
                } else if let Some(v) = meta.strip_prefix("platforms = ") {
                    ("badge-cyan", v.to_string())
                } else {
                    ("badge-blue", meta.clone())
                };
                out.push_str(&format!(
                    "<span class=\"badge {cls}\">{}</span>",
                    escape_html(&text)
                ));
            }
            out.push_str("</div>");
            if block.roots.is_empty() && block.loose_lines.is_empty() {
                let none_label = if zh {
                    String::from("没有依赖")
                } else {
                    "No dependencies".to_string()
                };
                out.push_str(&format!(
                    "<div class=\"muted empty-inline\">{}</div>",
                    none_label
                ));
            }
            if !block.roots.is_empty() {
                out.push_str("<ul class=\"dep-tree\">");
                push_dep_html(&mut out, &block.roots);
                out.push_str("</ul>");
            }
            for line in &block.loose_lines {
                out.push_str(&format!(
                    "<div class=\"raw-line mono\">{}</div>",
                    escape_html(line)
                ));
            }
            out.push_str("</div>");
        }
        for line in &sec.loose_lines {
            out.push_str(&format!(
                "<div class=\"raw-line mono\">{}</div>",
                escape_html(line)
            ));
        }
        out.push_str("</details>");
    }
    if !report.messages.is_empty() {
        out.push_str("<details class=\"card messages\" data-filter-item open><summary><span class=\"ic ic-amber\">");
        out.push_str(IC_WARN);
        out.push_str(&format!(
            "</span><span class=\"name\">{}</span></summary><div class=\"dep-block\">",
            viewui::text(locale, "Messages", "消息")
        ));
        for line in &report.messages {
            out.push_str(&format!(
                "<div class=\"raw-line mono\">{}</div>",
                escape_html(line)
            ));
        }
        out.push_str("</div></details>");
    }
    if out.is_empty() {
        return empty_state_html(
            viewui::text(
                locale,
                &format!("No {} output", "dependency"),
                "没有依赖输出",
            ),
            "kotlin show dependencies returned nothing",
        );
    }
    out
}

/// settings 的单行轻量着色：先按原文切分 key / value / 注释，再逐段转义。
fn settings_line_html(line: &str) -> String {
    let (code, comment) = match line.find(" # ") {
        Some(i) => (&line[..i], Some(&line[i..])),
        None => (line, None),
    };
    let code_html = match code.find(':') {
        Some(i) if !code.starts_with('-') => {
            let (k, v) = (&code[..i], &code[i..]);
            format!(
                "<span class=\"y-key\">{}</span><span class=\"y-val\">{}</span>",
                escape_html(k),
                escape_html(v)
            )
        }
        _ => format!("<span class=\"y-val\">{}</span>", escape_html(code)),
    };
    match comment {
        Some(c) => format!(
            "{code_html}<span class=\"y-comment\">{}</span>",
            escape_html(c)
        ),
        None => code_html,
    }
}

fn settings_html(stdout: &str, locale: &str) -> String {
    let (sections, messages) = parse_settings(stdout);
    let mut out = String::new();
    for (name, groups) in &sections {
        out.push_str("<details class=\"card settings-module\" data-filter-item open><summary>");
        out.push_str(&format!(
            "<span class=\"ic ic-cyan\">{IC_SLIDERS}</span><span class=\"name mono\">{}</span></summary>",
            escape_html(name)
        ));
        for (group, lines) in groups {
            out.push_str(&format!(
                "<div class=\"settings-group\"><div class=\"group-title mono\">{}</div><pre class=\"yaml mono\">",
                escape_html(group)
            ));
            for line in lines {
                out.push_str(&settings_line_html(line));
                out.push('\n');
            }
            out.push_str("</pre></div>");
        }
        out.push_str("</details>");
    }
    if !messages.is_empty() {
        out.push_str("<details class=\"card messages\" data-filter-item open><summary><span class=\"ic ic-amber\">");
        out.push_str(IC_WARN);
        out.push_str(&format!(
            "</span><span class=\"name\">{}</span></summary><pre class=\"yaml mono\">",
            viewui::text(locale, "Messages", "消息")
        ));
        for line in &messages {
            out.push_str(&escape_html(line));
            out.push('\n');
        }
        out.push_str("</pre></details>");
    }
    if out.is_empty() {
        return empty_state_html(
            viewui::text(
                locale,
                &format!("No {} output", "settings"),
                "没有生效配置输出",
            ),
            "kotlin show settings returned nothing",
        );
    }
    out
}

fn checks_html(stdout: &str, locale: &str) -> String {
    let rows = parse_box_table(stdout);
    if rows.is_empty() {
        return empty_state_html(
            viewui::text(locale, "No checks available", "没有可用检查"),
            "kotlin show checks returned no rows",
        );
    }
    let mut s = String::from("<div class=\"list\">");
    for cells in &rows {
        let name = cells.first().cloned().unwrap_or_default();
        let provider = cells.get(1..).map(|r| r.join(" · ")).unwrap_or_default();
        s.push_str(&format!(
            "<div class=\"row card check-row\" data-filter-item><span class=\"ic ic-green\">{IC_SHIELD}</span><span class=\"name mono\">{}</span>",
            escape_html(&name)
        ));
        if !provider.is_empty() {
            s.push_str(&format!(
                "<span class=\"badge badge-green\">{}</span>",
                escape_html(&provider)
            ));
        }
        s.push_str("</div>");
    }
    s.push_str("</div>");
    s
}

fn commands_html(stdout: &str, locale: &str) -> String {
    let cleaned = strip_cli_diagnostics(stdout);
    if cleaned.contains("No custom commands found") {
        let title = viewui::text(
            locale,
            "No custom commands found in the project.",
            "项目中没有自定义命令",
        );
        let detail = viewui::text(
            locale,
            "kotlin show commands returned no entries",
            "kotlin show commands 没有输出条目",
        );
        return format!(
            "<div class=\"empty\"><span class=\"ic ic-rose\">{IC_TERMINAL}</span><div class=\"empty-title\">{}</div><div class=\"muted\">{}</div></div>",
            title, detail
        );
    }
    let rows = parse_box_table(&cleaned);
    let mut s = String::from("<div class=\"list\">");
    if rows.is_empty() {
        for line in cleaned
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
        {
            s.push_str(&format!(
                "<div class=\"row card cmd-row\" data-filter-item><span class=\"ic ic-rose\">{IC_TERMINAL}</span><span class=\"name mono\">{}</span></div>",
                escape_html(line)
            ));
        }
    } else {
        for cells in &rows {
            let name = cells.first().cloned().unwrap_or_default();
            let detail = cells.get(1..).map(|r| r.join(" · ")).unwrap_or_default();
            s.push_str(&format!(
                "<div class=\"row card cmd-row\" data-filter-item><span class=\"ic ic-rose\">{IC_TERMINAL}</span><span class=\"name mono\">{}</span>",
                escape_html(&name)
            ));
            if !detail.is_empty() {
                s.push_str(&format!(
                    "<span class=\"muted desc mono\">{}</span>",
                    escape_html(&detail)
                ));
            }
            s.push_str("</div>");
        }
    }
    s.push_str("</div>");
    if rows.is_empty() && !cleaned.lines().any(|l| !l.trim().is_empty()) {
        return empty_state_html(
            viewui::text(locale, "No custom command output", "没有自定义命令输出"),
            "kotlin show commands returned nothing",
        );
    }
    s
}

/// 由查询与快照构造完整 HTML 视图。状态 pill 与副标题双语：副标题格式
/// `{命令行} · {缓存|实时} · {上次刷新相对时间}`；`busy`（CLI 运行中）时
/// pill 显示「刷新中…」且刷新按钮禁用 + spinner。
pub fn build_view(
    query: ShowCommand,
    snap: &ShowSnapshot,
    _collapsed: &HashSet<String>,
    locale: &str,
    source: DataSource,
    busy: bool,
) -> View {
    let zh = viewui::is_zh(locale);
    let mut subtitle = query.status_text();
    subtitle.push_str(" · ");
    subtitle.push_str(match source {
        DataSource::Cached => viewui::text(locale, "cached", "缓存"),
        DataSource::Live => viewui::text(locale, "live", "实时"),
    });
    if let (Some(ts), Some(now)) = (snap.completed_at, now_secs()) {
        subtitle.push_str(" · ");
        subtitle.push_str(&relative_time(now, ts, locale));
    }
    let (status_kind, status_label) = if busy {
        ("loading", viewui::text(locale, "Refreshing…", "刷新中…"))
    } else if snap.cancelled {
        ("cancelled", viewui::text(locale, "Cancelled", "已取消"))
    } else if !snap.ok || snap.error.is_some() || snap.stdout.trim().is_empty() {
        ("failed", viewui::text(locale, "Failed", "失败"))
    } else {
        ("ready", viewui::text(locale, "Ready", "就绪"))
    };
    if snap.cancelled {
        subtitle = format!(
            "{} {}",
            query.status_text(),
            viewui::text(locale, "cancelled", "已取消")
        );
    } else if !snap.ok || snap.error.is_some() || snap.stdout.trim().is_empty() {
        subtitle = format!(
            "{} {}",
            query.status_text(),
            viewui::text(locale, "failed", "失败")
        );
    }
    let body = if snap.cancelled {
        cancelled_panel_html(locale)
    } else if !snap.ok || snap.error.is_some() || snap.stdout.trim().is_empty() {
        let detail = failure_detail(snap);
        let lines: Vec<String> = snap
            .stderr
            .lines()
            .map(|l| l.trim_end().to_owned())
            .filter(|l| !l.trim().is_empty())
            .collect();
        let title = if zh {
            format!("kotlin show {} 失败或无输出", snap.query.subcommand())
        } else {
            format!(
                "kotlin show {} failed or produced no output",
                snap.query.subcommand()
            )
        };
        error_panel_html(&title, &detail, &lines, locale)
    } else {
        match query {
            ShowCommand::Modules => modules_html(&snap.stdout, locale),
            ShowCommand::Tasks => tasks_html(&snap.stdout, locale),
            ShowCommand::Dependencies => dependencies_html(&snap.stdout, locale),
            ShowCommand::Settings => settings_html(&snap.stdout, locale),
            ShowCommand::Checks => checks_html(&snap.stdout, locale),
            ShowCommand::CustomCommands => commands_html(&snap.stdout, locale),
        }
    };
    View::new(Body::Html(page_html(
        query,
        status_kind,
        status_label,
        &subtitle,
        &body,
        busy,
        locale,
    )))
}

/// Loading 占位页面：页头 + 6 个双语页签 + Refresh + 旋转图标/骨架动画
/// （`prefers-reduced-motion` 降级）；页签/刷新随时可点。
fn loading_view(query: ShowCommand, locale: &str, busy: bool) -> View {
    let label = if busy {
        viewui::text(locale, "Refreshing…", "刷新中…")
    } else {
        viewui::text(locale, "Loading", "加载中")
    };
    let subtitle = if viewui::is_zh(locale) {
        format!("正在加载 {}…", query.status_text())
    } else {
        format!("loading {}…", query.status_text())
    };
    View::new(Body::Html(page_html(
        query,
        "loading",
        label,
        &subtitle,
        &loading_body_html(query, locale),
        busy,
        locale,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Plugin;

    /// 取 View 的 HTML body（断言页面内容用）。
    fn html_of(view: View) -> String {
        match view.body {
            Body::Html(html) => html,
            other => panic!("expected Html body, got {other:?}"),
        }
    }

    /// 用 build_view 渲染快照的 HTML。
    fn render_html(query: ShowCommand, snap: &ShowSnapshot) -> String {
        html_of(build_view(
            query,
            snap,
            &HashSet::new(),
            "en",
            DataSource::Cached,
            false,
        ))
    }

    fn render_html_zh(query: ShowCommand, snap: &ShowSnapshot) -> String {
        html_of(build_view(
            query,
            snap,
            &HashSet::new(),
            "zh-CN",
            DataSource::Cached,
            false,
        ))
    }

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
            completed_at: None,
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
    fn modules_report_renders_cards_with_badge_and_open_action() {
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
        );
        assert!(html.starts_with("<!doctype html>"), "full html document");
        assert!(html.contains("Kotlin Show"));
        assert!(html.contains("ktinit"));
        assert!(html.contains("jvm/app"));
        assert!(html.contains("data-open-module=\"ktinit\""));
        assert!(html.contains("badge-blue"));
        assert!(html.contains("module-row"));
        assert!(html.contains("\"type\":\"tab\"") || html.contains("type:'tab'"));
    }

    #[test]
    fn tasks_report_renders_task_rows_and_dependency_chips() {
        let html = render_html(
            ShowCommand::Tasks,
            &snapshot(ShowCommand::Tasks, SAMPLE_TASKS),
        );
        assert!(html.contains(":ktinit:classesJvm"));
        assert!(html.contains("chip chip-amber mono"));
        assert!(html.contains(":ktinit:compileJvm"));
        assert!(html.contains("no dependencies"));
        assert!(html.contains("dot-amber"));
        // 两行卡片布局：task-head（圆点+任务名）与左对齐可换行的
        // task-deps；chips 不再右浮（防回归：无 margin-left:auto）。
        assert!(html.contains("class=\"card task-row\""));
        assert!(html.contains("task-head"));
        assert!(html.contains("name mono task-name"));
        assert!(html.contains("task-deps"));
        assert!(html.contains(".task-deps{display:flex;flex-wrap:wrap;gap:4px;align-items:center;justify-content:flex-start"));
        assert!(!html.contains(".chips{display:flex;flex-wrap:wrap;gap:5px;margin-left:auto"));
        // 长内容不溢出：任务名与单个 chip 允许内部折行。
        assert!(html.contains("overflow-wrap:anywhere"));
        // 超长任务名/依赖 chip 仍被完整渲染。
        let long_name = format!(":{}:{}", "a".repeat(120), "b".repeat(120));
        let long_dep = format!("provideJdk{}-auto-distributions-any", "x".repeat(160));
        let stdout = format!("task {long_name} -> {long_dep}\n");
        let html = render_html(ShowCommand::Tasks, &snapshot(ShowCommand::Tasks, &stdout));
        assert!(html.contains(&long_name));
        assert!(html.contains(&long_dep));
        assert!(html.contains("task-name"));
        assert!(html.contains("chip chip-amber mono"));
    }

    #[test]
    fn dependencies_report_renders_module_cards_badges_and_nested_tree() {
        let html = render_html(
            ShowCommand::Dependencies,
            &snapshot(ShowCommand::Dependencies, SAMPLE_DEPS),
        );
        assert!(html.contains("dep-module"));
        assert!(html.contains("ktinit"));
        assert!(html.contains("scope COMPILE"));
        assert!(html.contains("[jvm]"));
        assert!(html.contains("badge-amber"));
        assert!(html.contains("badge-blue"));
        assert!(html.contains("org.jetbrains:annotations:13.0"));
        assert!(html.contains("org.jetbrains.kotlin:kotlin-stdlib:2.5.0"));
        // 嵌套层级：最内层依赖在嵌套的 <ul> 里（至少两层 ul）。
        let inner = html.find("org.jetbrains:annotations:13.0").unwrap();
        let before = &html[..inner];
        assert!(
            before.matches("<ul>").count() >= 2,
            "nested <ul> levels around inner dependency"
        );
    }

    #[test]
    fn failure_empty_and_cancel_render_panels_not_panics() {
        // CLI 失败 → 错误面板（状态色 + 标题含子命令 + 明细 + stderr 行 + Retry）。
        let failed = ShowSnapshot {
            query: ShowCommand::Tasks,
            args: ShowCommand::Tasks.cli_args(),
            ok: false,
            stdout: String::new(),
            stderr: "ERROR: No Kotlin project found.\n".into(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = render_html(ShowCommand::Tasks, &failed);
        assert!(html.contains("panel-error"));
        assert!(html.contains("pill-failed"));
        assert!(html.contains("kotlin show tasks failed or produced no output"));
        assert!(html.contains("ERROR: No Kotlin project found."));
        assert!(html.contains("data-refresh"));
        assert!(html.contains("Retry"));
        // 成功但无输出 → 同样错误面板。
        let empty = snapshot(ShowCommand::Modules, "   \n");
        let html = render_html(ShowCommand::Modules, &empty);
        assert!(html.contains("panel-error"));
        assert!(html.contains("kotlin show modules failed or produced no output"));
        // spawn 层取消 → 取消面板（琥珀状态色 + Retry）。
        let cancelled = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: ShowCommand::Dependencies.cli_args(),
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
            completed_at: None,
        };
        let html = render_html(ShowCommand::Dependencies, &cancelled);
        assert!(html.contains("panel-cancel"));
        assert!(html.contains("pill-cancelled"));
        assert!(html.contains("Cancelled"));
        assert!(html.contains("kotlin show dependencies --all-modules cancelled"));
        assert!(html.contains("data-refresh"));
    }

    #[test]
    fn build_view_html_has_header_six_tabs_refresh_and_status_pills() {
        let view = build_view(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
            &HashSet::new(),
            "en",
            DataSource::Cached,
            false,
        );
        assert!(
            view.toolbar.is_empty(),
            "HTML page owns its controls; no native toolbar"
        );
        let html = html_of(view);
        for key in [
            "modules",
            "tasks",
            "dependencies",
            "settings",
            "checks",
            "commands",
        ] {
            assert!(html.contains(&format!("data-tab=\"{key}\"")), "{key}");
        }
        assert!(html.contains("data-refresh"));
        assert!(html.contains("class=\"tab active\" role=\"tab\" data-tab=\"modules\""));
        assert!(html.contains("pill-ready"));
        assert!(html.contains("kotlin show modules"));
        assert!(html.contains("data-theme=\"dark\""));
        assert!(html.contains("prefers-reduced-motion"));
        // 扁平编辑器式标签条：单行不换行、无底轨卡片、激活态单一主强调色
        // 2px 下划线、图标单色（继承文字色，无彩色图标块）。
        assert!(!html.contains("tabs-wrap"));
        assert!(html.contains(".tabs{"));
        assert!(html.contains("flex-wrap:nowrap"));
        assert!(html.contains("border-bottom:1px solid var(--openidea-border,var(--hairline))"));
        assert!(html.contains("box-shadow:inset 0 -2px 0 var(--openidea-accent,var(--dot-blue))"));
        assert!(html.contains(".tab .tab-ic{display:inline-flex;align-items:center;justify-content:center;width:16px;height:16px;background:transparent;color:inherit"));
        for color in ["blue", "amber", "purple", "cyan", "green", "rose"] {
            assert!(!html.contains(&format!("tab-ic ic-{color}")), "{color}");
        }
        let failed = ShowSnapshot {
            query: ShowCommand::Dependencies,
            args: ShowCommand::Dependencies.cli_args(),
            ok: false,
            stdout: String::new(),
            stderr: "boom".into(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = render_html(ShowCommand::Dependencies, &failed);
        assert!(html.contains("kotlin show dependencies --all-modules failed"));
        assert!(html.contains("pill-failed"));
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
    fn warmup_load_for_does_not_double_run_while_timer_pending() {
        // loading 标记跨路径去重：render 挂起的定时器窗口内，warmup 的
        // `load_for` 必须跳过；整个窗口恰好一次 CLI。残余窗口（跨定时器
        // 互斥不做）：定时器摘除标记到 CLI 写缓存之间，其他路径可能再跑
        // 一次——见 load_current_tab / load_for 注释，单测无法插入执行中
        // 断点，按可观测路径各断言一次。
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        reset_loading_for_tests();
        use openidea_plugin::views::Views;
        let mock = show_mock("/p/showdouble");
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
        save_tab("/p/showdouble", ShowCommand::Modules);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 0);
        let project = mock.invocation().project().expect("project");
        assert!(
            !load_for(&project, "/p/showdouble"),
            "in-flight marker must skip the warmup run"
        );
        assert_eq!(*calls.borrow(), 0);
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);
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
        let html = html_of(view);
        assert!(html.contains("pill-loading"));
        assert!(html.contains("loading kotlin show modules…"));
        assert!(html.contains("spinner"));
        // Loading 页面保留完整页签与刷新入口（切换/刷新随时可用）。
        for key in [
            "modules",
            "tasks",
            "dependencies",
            "settings",
            "checks",
            "commands",
        ] {
            assert!(html.contains(&format!("data-tab=\"{key}\"")), "{key}");
        }
        assert!(html.contains("data-refresh"));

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
        let html = html_of(view);
        assert!(html.contains("pill-ready"));
        assert!(html.contains("data-open-module=\"ktinit\""));
        assert!(html.contains("Kotlin Show"));

        // 已缓存报表渲染：直接完整页面、不再调度、不再跑 CLI。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);
        let html = html_of(view);
        assert!(html.contains("pill-ready"));
        assert!(html.contains("data-open-module=\"ktinit\""));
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
        let html = html_of(view);
        assert!(html.contains("loading kotlin show tasks…"));
        assert!(html.contains("pill-loading"));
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
        let html = html_of(view);
        assert!(html.contains("pill-ready"));
        assert!(html.contains("data-open-module=\"ktinit\""));

        // Refresh 只重跑**当前页签**（Modules）：render → Loading + 定时器
        // → timer 重跑（共 3）；Tasks 缓存仍在（切回去不跑）。
        m.handle(
            VIEW_ID,
            ViewEvent::Button(REFRESH_BUTTON.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert!(html_of(view).contains("loading kotlin show modules…"));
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
        let html = html_of(view);
        assert!(html.contains("pill-ready"));
        assert!(html.contains(":ktinit:classesJvm"));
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
        assert!(html_of(view).contains("loading kotlin show modules…"));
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
        // 第一步：Loading 页面（无 CLI）。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert!(html_of(view).contains("loading kotlin show modules…"));
        // 第二步：timer 里跑 CLI → 失败快照缓存 + 错误通知 + refresh；
        // 之后渲染显示错误面板。
        fire_load_timer(&mut m, &mock);
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = html_of(view);
        assert!(html.contains("panel-error"));
        assert!(html.contains("pill-failed"));
        assert!(html.contains("kotlin show modules failed or produced no output"));
        assert!(html.contains("ERROR: No Kotlin project found."));
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Error);
        // 失败也缓存：再渲染仍是错误节点、不重跑（Refresh 才重试）。
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert!(mock.notifications().len() == 1);
    }

    #[test]
    fn dependencies_html_keeps_all_levels_without_collapse_state() {
        // HTML 页面的折叠由原生 <details> 处理；渲染始终包含完整层级。
        let html = render_html(
            ShowCommand::Dependencies,
            &snapshot(ShowCommand::Dependencies, SAMPLE_DEPS),
        );
        assert!(html.contains("main"));
        assert!(html.contains("ktinit:main:org.jetbrains.kotlin:kotlin-stdlib:2.5.0"));
        assert!(html.contains("org.jetbrains.kotlin:kotlin-stdlib:2.5.0"));
        assert!(html.contains("org.jetbrains:annotations:13.0"));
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
    fn settings_report_renders_module_cards_groups_and_colored_yaml() {
        let html = render_html(
            ShowCommand::Settings,
            &snapshot(ShowCommand::Settings, SAMPLE_SETTINGS),
        );
        assert!(html.contains("settings-module"));
        assert!(html.contains(">app<"));
        assert!(html.contains(">lib<"));
        assert!(html.contains("settings@jvm"));
        assert!(html.contains("<pre class=\"yaml mono\">"));
        // YAML 轻量着色：key / value / 注释 span。
        assert!(html.contains("<span class=\"y-key\">kotlin</span>"));
        assert!(html.contains("<span class=\"y-key\">version</span>"));
        assert!(html.contains("<span class=\"y-val\">: 2.5.0"));
        assert!(html.contains("<span class=\"y-key\">junit</span>"));
        assert!(html.contains(": junit-5"));
        assert!(html.contains("<span class=\"y-comment\">"));
    }

    #[test]
    fn checks_report_renders_rows_with_provider_badge() {
        let html = render_html(
            ShowCommand::Checks,
            &snapshot(ShowCommand::Checks, SAMPLE_CHECKS),
        );
        assert!(html.contains("check-row"));
        assert!(html.contains("tests"));
        assert!(html.contains("(builtin)"));
        assert!(html.contains("badge-green"));
        assert!(html.contains("ic-green"));
        assert!(!html.contains("Check name"), "header row skipped");
    }

    #[test]
    fn commands_report_renders_empty_state_table_and_loose_lines() {
        // 实测空态：友好空状态，保留原文本（可搜索）。
        let html = render_html(
            ShowCommand::CustomCommands,
            &snapshot(ShowCommand::CustomCommands, SAMPLE_COMMANDS_EMPTY),
        );
        assert!(html.contains("No custom commands found in the project."));
        assert!(html.contains("ic-rose"));
        assert!(html.contains("class=\"empty\""));
        // 有自定义命令时（同一 --format 家族的盒式表格）按表解析。
        let table2 = "╭────────┬────────────────╮
│ Name   │ Invoked task   │
├────────┼────────────────┤
│ hello  │ :app:sayHello  │
╰────────┴────────────────╯
";
        let html = render_html(
            ShowCommand::CustomCommands,
            &snapshot(ShowCommand::CustomCommands, table2),
        );
        assert!(html.contains("cmd-row"));
        assert!(html.contains("hello"));
        assert!(html.contains(":app:sayHello"));
        // 解析不出表格的行原样保留。
        let html = render_html(
            ShowCommand::CustomCommands,
            &snapshot(ShowCommand::CustomCommands, "hello -> :app:sayHello\n"),
        );
        assert!(html.contains("hello -&gt; :app:sayHello"));
    }

    #[test]
    fn modules_rows_carry_module_name_data_attributes_for_open_action() {
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
        );
        assert!(html.contains("data-open-module=\"ktinit\""));
        assert!(html.contains("role=\"button\""));
        assert!(html.contains("tabindex=\"0\""));
    }

    #[test]
    fn html_escapes_cli_text_everywhere() {
        let evil = "<script>alert(\"x&'y\")</script>";
        // modules：模块名/产品/描述全转义（含属性上下文）。
        let modules =
            format!("│ Name │ Type │ Short description │\n│ {evil} │ {evil} │ {evil} │\n");
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, &modules),
        );
        assert!(
            !html.contains("<script>alert"),
            "raw script tag must not appear"
        );
        assert!(html.contains("&lt;script&gt;alert(&quot;x&amp;&#39;y&quot;)&lt;/script&gt;"));
        assert!(html.contains(
            "data-open-module=\"&lt;script&gt;alert(&quot;x&amp;&#39;y&quot;)&lt;/script&gt;\""
        ));
        // tasks：任务名与依赖转义。
        let tasks = format!("task {evil} -> {evil}\n");
        let html = render_html(ShowCommand::Tasks, &snapshot(ShowCommand::Tasks, &tasks));
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;"));
        // dependencies：坐标与消息转义。
        let deps =
            format!("Dependencies of module {evil}:\n\nModule {evil}\n│ - main\n╰─── {evil}\n");
        let html = render_html(
            ShowCommand::Dependencies,
            &snapshot(ShowCommand::Dependencies, &deps),
        );
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;"));
        // settings：YAML 行（含注释）转义。
        let settings = format!("Module: app\n\nsettings@jvm:\n  key: {evil}  # {evil}\n");
        let html = render_html(
            ShowCommand::Settings,
            &snapshot(ShowCommand::Settings, &settings),
        );
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;"));
        // checks / commands：行文本转义。
        let checks = format!("│ Check name │ ID │\n│ {evil} │ {evil} │\n");
        let html = render_html(ShowCommand::Checks, &snapshot(ShowCommand::Checks, &checks));
        assert!(!html.contains("<script>alert"));
        let html = render_html(
            ShowCommand::CustomCommands,
            &snapshot(ShowCommand::CustomCommands, &format!("{evil}\n")),
        );
        assert!(!html.contains("<script>alert"));
        assert!(html.contains("&lt;script&gt;"));
    }

    #[test]
    fn loading_page_has_header_tabs_refresh_skeleton_and_status() {
        let html = html_of(loading_view(ShowCommand::Tasks, "en", false));
        assert!(html.contains("Kotlin Show"));
        assert!(html.contains("pill-loading"));
        assert!(html.contains("loading kotlin show tasks…"));
        for key in [
            "modules",
            "tasks",
            "dependencies",
            "settings",
            "checks",
            "commands",
        ] {
            assert!(html.contains(&format!("data-tab=\"{key}\"")), "{key}");
        }
        assert!(html.contains("class=\"tab active\" role=\"tab\" data-tab=\"tasks\""));
        assert!(html.contains("data-refresh"));
        assert!(html.contains("spinner"));
        assert!(html.contains("sk-row"));
        assert!(html.contains("prefers-reduced-motion"));
        // 刷新/页签经 openidea.postMessage 发 JSON 消息。
        assert!(html.contains("window.openidea"));
        assert!(html.contains("postMessage"));
        assert!(html.contains("data-tab"));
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
            completed_at: None,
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
            completed_at: None,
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
    #[test]
    fn message_protocol_tab_refresh_open_module_and_bad_payloads() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = show_mock("/p/showmsg");
        mock.add_file("/p/showmsg/lib/module.yaml", "product: jvm/lib\n");
        mock.add_file(
            "/p/showmsg/project.yaml",
            "modules:\n  - //app\n  - //lib\n",
        );
        mock.add_file("/p/showmsg/app/module.yaml", "product: jvm/app\n");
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
        save_tab("/p/showmsg", ShowCommand::Modules);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);

        // {"type":"tab"} → save_tab + refresh_view（不清缓存）。
        let refreshed_before = mock.refreshed_views().len();
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"tab\",\"tab\":\"tasks\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(load_tab("/p/showmsg"), ShowCommand::Tasks);
        assert_eq!(
            mock.refreshed_views().len(),
            refreshed_before + 1,
            "tab message refreshes the view once"
        );
        assert_eq!(*calls.borrow(), 1, "tab message itself never runs the CLI");

        // 切回已缓存 Modules：渲染即时出完整页面、不跑 CLI。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"tab\",\"tab\":\"modules\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 1);
        let html = html_of(view);
        assert!(html.contains("pill-ready"));
        assert!(html.contains("data-open-module=\"ktinit\""));

        // {"type":"refresh"} → 只清当前报表缓存 + refresh_view；再渲染是
        // Loading，timer 触发后重跑 1 次。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"refresh\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(load_cache("/p/showmsg", ShowCommand::Modules).is_none());
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert!(html_of(view).contains("loading kotlin show modules…"));
        fire_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 2);

        // {"type":"open-module"}（Modules 页签）→ 打开对应 module.yaml。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"open-module\",\"name\":\"lib\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        let opened = mock.opened_locations();
        assert_eq!(opened.len(), 1);
        assert_eq!(opened[0].0, "/p/showmsg/lib/module.yaml");

        // 未知模块名静默忽略。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"open-module\",\"name\":\"nope\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.opened_locations().len(), 1);

        // 坏 JSON / 未知 type / 未知 tab 词全部静默忽略（不报错、不刷新）。
        let refreshed_before = mock.refreshed_views().len();
        for bad in [
            "not json",
            "{}",
            "{\"type\":\"nope\"}",
            "{\"type\":\"tab\",\"tab\":\"whatever\"}",
            "{\"type\":\"open-module\"}",
        ] {
            m.handle(VIEW_ID, ViewEvent::Message(bad.into()), &mock.invocation())
                .unwrap();
        }
        assert_eq!(mock.refreshed_views().len(), refreshed_before);
        assert_eq!(load_tab("/p/showmsg"), ShowCommand::Modules);

        // 非 Modules 页签时 open-module 忽略（保留旧 Activate 的页签守卫）。
        save_tab("/p/showmsg", ShowCommand::Tasks);
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"open-module\",\"name\":\"app\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.opened_locations().len(), 1);
    }
    #[test]
    fn modules_report_picks_product_icon_per_kind() {
        // 0.15.0 盒表列：Name / Type（product）/ Short description。
        let stdout = "\
│ Name   │ Type            │ Short description │
│ app    │ jvm/app         │ java app          │
│ shared │ kmp/lib         │ kmp lib           │
│ and    │ android/app     │ android app       │
│ ios    │ ios/app         │ apple app         │
│ web    │ wasm-js/app     │ web app           │
│ util   │ something/lib   │ plain lib         │
│ misc   │ mystery/product │ unknown product   │
";
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, stdout),
        );
        for (kind, product) in [
            ("java", "jvm/app"),
            ("kotlin", "kmp/lib"),
            ("android", "android/app"),
            ("apple", "ios/app"),
            ("web", "wasm-js/app"),
            ("library", "something/lib"),
            ("cube", "mystery/product"),
        ] {
            assert!(
                html.contains(&format!("ic-product-{kind}\" data-icon=\"{kind}\"")),
                "{product} should use {kind}"
            );
            assert!(html.contains(product), "product badge text kept");
        }
        // 各品牌图标是不同的单色线稿 SVG。
        assert!(html.contains("M4 13h16"));
        assert!(html.contains("stroke-width=\"1.5\""));
        // product 徽章仍是中性细边小标签 + 6px 语义小色点（无彩色底块）。
        assert!(
            html.contains(".badge::before{content:\"\";width:6px;height:6px;border-radius:50%")
        );
        assert!(html.contains(".badge-blue{--dot:var(--dot-blue)}"));
    }

    #[test]
    fn flat_restrained_style_has_no_candy_radius_gradient_or_shadow() {
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
        );
        let css = &html[html.find("<style>").unwrap()..html.find("</style>").unwrap()];
        // 无胶囊、无渐变、无浮起阴影、无大圆角。
        assert!(!css.contains("border-radius:999px"));
        assert!(!css.contains("linear-gradient"));
        assert!(!css.contains("radial-gradient"));
        assert!(!css.contains("box-shadow:0 "));
        assert!(css.contains("box-shadow:none"));
        // 所有圆角 ≤ 6px（50% 只用于 6px 小圆点/加载 spinner）。
        let mut rest = css;
        while let Some(i) = rest.find("border-radius:") {
            let after = &rest[i + "border-radius:".len()..];
            let val: String = after
                .chars()
                .take_while(|c| {
                    c.is_ascii_digit() || *c == '.' || *c == 'p' || *c == 'x' || *c == '%'
                })
                .collect();
            if val.ends_with("px") {
                let n: f32 = val[..val.len() - 2].parse().unwrap();
                assert!(n <= 6.0, "border-radius {val} must be <= 6px");
            } else {
                assert!(
                    val == "0" || val == "50%",
                    "only 0/50% dots/spinner allowed, got {val}"
                );
            }
            rest = &after[val.len()..];
        }
        // 单一主强调色：激活下划线/加载 spinner/主按钮/聚焦环只走 accent 变量。
        assert!(css.contains("--openidea-accent,var(--dot-blue)"));
        // 语义色只用于状态 pill 与错误/取消面板。
        assert!(css.contains(".pill-ready{color:var(--semantic-green)}"));
        assert!(css.contains(".pill-failed{color:var(--semantic-red)}"));
        assert!(css.contains(".panel-error{background:color-mix(in srgb,var(--semantic-red) 7%,transparent);border-color:var(--hairline);border-left:2px solid var(--semantic-red)}"));
        assert!(css.contains(".ic{display:inline-flex;align-items:center;justify-content:center;width:22px;height:22px;border-radius:5px;flex:none;color:var(--openidea-fg-muted,#6b7280);background:transparent}"));
        // 图标颜色不再各自上色（ic-blue 等一律中性）。
        assert!(css.contains(".ic-blue,.ic-purple,.ic-cyan,.ic-amber,.ic-green,.ic-rose{color:var(--openidea-fg-muted,#6b7280);background:transparent}"));
        // tabs 单行横向滚动、无 track/pill 圆角胶囊。
        assert!(css.contains(".tabs{"));
        assert!(!css.contains("scrollbar-width:thin") || css.contains("scrollbar-width:none"));
        assert!(css.contains("scrollbar-width:none"));
    }
    // ---- CLI 诊断盒框剥离（dsm_mobile 实测形态）----
    const DIAG_WARNINGS: &str = "\
    ╭─ WEAK WARNING: It is recommended to sort the `modules` list alphabetically...
    │ → C:\\demo\\project.yaml:2:3
    │
    │   ⌄⌄⌄⌄⌄⌄⌄⌄⌄⌄⌄⌄
  2 │   - androidApp
    │ ⌃⌃⌃⌃⌃⌃⌃⌃⌃⌃⌃⌃⌃⌃
    ╰─
    ╭─ WARNING: Android signing enabled, but no signing config found...
    │ → androidApp\\module.yaml:24:14
    ╰─
";
    const DIAG_MODULES_TABLE: &str = "\
╭────────────┬─────────────┬───────────────────╮
│ Name       │ Type        │ Short description │
├────────────┼─────────────┼───────────────────┤
│ androidApp │ android/app │ Android app       │
│ dsm-sdk    │ jvm/lib     │ SDK               │
│ iosApp     │ ios/app     │ iOS app           │
│ shared     │ kmp/lib     │ Shared            │
│ test-web   │ wasm-js/app │ Web               │
╰────────────┴─────────────┴───────────────────╯
";

    #[test]
    fn strip_cli_diagnostics_removes_boxes_and_keeps_tables_intact() {
        // 多个连续警告框 + 真表格：只剩表格（逐行核对）。
        let cleaned = strip_cli_diagnostics(&format!("{DIAG_WARNINGS}{DIAG_MODULES_TABLE}"));
        assert!(cleaned.starts_with("╭────────────┬"));
        assert!(!cleaned.contains("WEAK WARNING"));
        assert!(!cleaned.contains('⌃'));
        assert!(!cleaned.contains('⌄'));
        assert!(
            !cleaned.lines().any(|l| {
                let s = l.trim();
                s.starts_with("╰─") && s.chars().count() <= 3
            }),
            "no warning box bottom line survives"
        );
        // 幂等：剥过的文本再剥不变；无警告文本原样语义。
        assert_eq!(
            strip_cli_diagnostics(&cleaned),
            cleaned.trim_end().to_string()
        );
        let plain = "task :app:a -> :app:b\n";
        assert_eq!(strip_cli_diagnostics(plain), plain.trim_end());
        // CRLF 行同样处理。
        let crlf = format!("{DIAG_WARNINGS}{DIAG_MODULES_TABLE}").replace('\n', "\r\n");
        let cleaned_crlf = strip_cli_diagnostics(&crlf);
        assert!(!cleaned_crlf.contains("WARNING"));
        assert!(cleaned_crlf.starts_with("╭────────────┬"));
        // 分散在正文之间的警告框也只丢盒框，正文都保留。
        let mixed = "line-before\n    ╭─ INFO: note\n    │ detail\n    ╰─\nline-after\n";
        let kept = strip_cli_diagnostics(mixed);
        assert_eq!(kept, "line-before\nline-after");
    }

    #[test]
    fn parse_box_table_drops_diagnostic_rows_and_returns_five_modules() {
        let rows = parse_box_table(&format!("{DIAG_WARNINGS}{DIAG_MODULES_TABLE}"));
        let names: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(
            names,
            vec!["androidApp", "dsm-sdk", "iosApp", "shared", "test-web"]
        );
        for row in &rows {
            for cell in row {
                assert!(!cell.contains('⌃') && !cell.contains('⌄'), "{cell}");
                assert!(!cell.contains('→'), "{cell}");
                assert!(!cell.contains("WARNING"), "{cell}");
                assert_ne!(cell, "- androidApp");
                assert_ne!(cell, "v");
            }
        }
    }

    #[test]
    fn diagnostics_never_render_as_rows_in_any_report() {
        // Modules：5 个模块，无 ⌃/⌄/→/警告文本。
        let html = render_html(
            ShowCommand::Modules,
            &snapshot(
                ShowCommand::Modules,
                &format!("{DIAG_WARNINGS}{DIAG_MODULES_TABLE}"),
            ),
        );
        for name in ["androidApp", "dsm-sdk", "iosApp", "shared", "test-web"] {
            assert!(html.contains(&format!(">{name}<")), "{name}");
        }
        assert!(!html.contains('⌃'));
        assert!(!html.contains('⌄'));
        assert!(!html.contains('→'));
        assert!(!html.contains("WEAK WARNING"));
        // Settings：诊断前缀不产生 Messages 垃圾。
        let settings =
            format!("{DIAG_WARNINGS}Module: app\n\nsettings@jvm:\n  junit: junit-5  # default\n");
        let (sections, messages) = parse_settings(&settings);
        assert!(messages.is_empty(), "{messages:?}");
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].0, "app");
        let html = render_html(
            ShowCommand::Settings,
            &snapshot(ShowCommand::Settings, &settings),
        );
        assert!(!html.contains("WEAK WARNING"));
        assert!(!html.contains("Messages"));
        assert!(html.contains(">app<"));
        assert!(html.contains("junit"));
        // Commands：诊断前缀 + 空态文案仍是空态。
        let commands = format!("{DIAG_WARNINGS}No custom commands found in the project.\n");
        let html = render_html(
            ShowCommand::CustomCommands,
            &snapshot(ShowCommand::CustomCommands, &commands),
        );
        assert!(html.contains("No custom commands found in the project."));
        assert!(html.contains("class=\"empty\""));
        assert!(!html.contains("class=\"row card cmd-row\""));
        assert!(!html.contains("WARNING"));
        // Checks：诊断前缀不产生假行。
        let checks = format!(
            "{DIAG_WARNINGS}╭────────────┬──────────╮\n│ Check name │ ID of the plugin providing the check │\n├────────────┼──────────┤\n│ tests      │ (builtin) │\n╰────────────┴──────────╯\n"
        );
        let rows = parse_box_table(&checks);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], "tests");
        // Dependencies：诊断前缀在交给 depview 解析前剥掉，不进树/消息。
        let deps = format!("{DIAG_WARNINGS}{SAMPLE_DEPS}");
        let html = render_html(
            ShowCommand::Dependencies,
            &snapshot(ShowCommand::Dependencies, &deps),
        );
        assert!(!html.contains("WEAK WARNING"));
        assert!(!html.contains("╭─"));
        assert!(!html.contains("│ →"));
        assert!(html.contains("ktinit"));
        assert!(html.contains("kotlin-stdlib:2.5.0"));
        let report = depview::parse_dependencies(&strip_cli_diagnostics(&deps));
        assert!(report.messages.is_empty(), "{:?}", report.messages);
        // Tasks：诊断前缀不影响解析。
        let tasks = format!("{DIAG_WARNINGS}task :app:build\n");
        let parsed = parse_tasks(&tasks);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, ":app:build");
    }

    // ---- Tasks Run 按钮 + run-task 消息 ----

    #[test]
    fn tasks_report_renders_run_buttons_and_js_wiring() {
        let html = render_html(
            ShowCommand::Tasks,
            &snapshot(ShowCommand::Tasks, SAMPLE_TASKS),
        );
        assert!(html.contains(
            "class=\"run-btn\" data-run-task=\":ktinit:classesJvm\" title=\"Run task\" aria-label=\"Run task\""
        ));
        assert!(html.contains(">Run<"));
        assert!(html.contains("M7 4.5v15l12.5-7.5L7 4.5Z"), "play icon svg");
        assert!(html.contains(".run-btn{"));
        // JS：选择器含 data-run-task，点击发 run-task 并阻止冒泡，Enter/Space 可激活。
        assert!(html.contains("[data-open-module],[data-run-task]"));
        assert!(html.contains("type:'run-task'"));
        assert!(html.contains("ev.preventDefault(); ev.stopPropagation()"));
        // 任务名含引号/尖括号时在属性中正确转义。
        let evil = ":app:a\"b'<c>&";
        let html = render_html(
            ShowCommand::Tasks,
            &snapshot(ShowCommand::Tasks, &format!("task {evil} -> :app:dep\n")),
        );
        assert!(html.contains("data-run-task=\":app:a&quot;b&#39;&lt;c&gt;&amp;\""));
    }

    #[test]
    fn run_task_message_opens_kt_task_log_tab_and_rejects_invalid() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = show_mock("/p/showrun");
        let mut m = crate::Main::default();
        save_tab("/p/showrun", ShowCommand::Tasks);

        // 合法任务名 → 打开固定的 kt-task 日志页签（同 kt-task 命令）。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"run-task\",\"task\":\":ktinit:classesJvm\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].key, "kt-task");
        assert_eq!(tabs[0].title, "kotlin task :ktinit:classesJvm");
        assert_eq!(tabs[0].log.program, "kotlin");
        assert_eq!(
            tabs[0].log.args,
            vec!["task".to_string(), ":ktinit:classesJvm".to_string()]
        );
        assert!(mock.process_runs().is_empty(), "runs via log tab, not sync");

        // 重复点击复用同一 key 的日志页签（mock 按 key 替换）。
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"run-task\",\"task\":\":ktinit:classesJvm\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.log_tabs().len(), 1);

        // 非法任务名全部静默忽略：空、含空白、- 开头、超长、含控制字符。
        let long_name = format!(":{}", "a".repeat(300));
        let invalids = [
            "".to_string(),
            "has space".to_string(),
            "-flag".to_string(),
            long_name,
            "bad\tname".to_string(),
        ];
        for bad in &invalids {
            let payload = serde_json::json!({"type": "run-task", "task": bad}).to_string();
            m.handle(VIEW_ID, ViewEvent::Message(payload), &mock.invocation())
                .unwrap();
        }
        // 坏 JSON / 缺 task 字段同样忽略。
        for raw in ["not json", "{\"type\":\"run-task\"}"] {
            m.handle(VIEW_ID, ViewEvent::Message(raw.into()), &mock.invocation())
                .unwrap();
        }
        assert_eq!(
            mock.log_tabs()[0].title,
            "kotlin task :ktinit:classesJvm",
            "invalid payloads must not open or replace log tabs"
        );

        // 非 Tasks 页签忽略 run-task。
        save_tab("/p/showrun", ShowCommand::Modules);
        m.handle(
            VIEW_ID,
            ViewEvent::Message("{\"type\":\"run-task\",\"task\":\":app:other\"}".into()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(mock.log_tabs()[0].title, "kotlin task :ktinit:classesJvm");
        // 校验函数口径直接断言。
        assert!(valid_task_name(":ktinit:classesJvm"));
        assert!(!valid_task_name(""));
        assert!(!valid_task_name("-x"));
        assert!(!valid_task_name("a b"));
        assert!(!valid_task_name("a\nb"));
        assert!(!valid_task_name(&"x".repeat(257)));
        assert!(valid_task_name(&"x".repeat(256)));
    }

    // ---- 本批 UI 细节：双语 / 过滤框 / 运行态刷新 / 上次刷新时间 ----

    #[test]
    fn zh_locale_localizes_show_page() {
        let html = render_html_zh(
            ShowCommand::Modules,
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
        );
        assert!(html.contains("就绪"));
        assert!(html.contains("缓存"));
        assert!(html.contains("刷新"));
        assert!(html.contains("过滤"));
        assert!(html.contains(">模块<"));
        assert!(html.contains(">打开<"));
        // 无匹配提示行与过滤输入框同样出现在 zh 页面。
        assert!(html.contains("没有匹配的条目"));
    }

    #[test]
    fn filter_box_present_and_marks_report_items() {
        let html = render_html(
            ShowCommand::Tasks,
            &snapshot(ShowCommand::Tasks, SAMPLE_TASKS),
        );
        assert!(html.contains("data-filter-input"));
        assert!(html.contains("data-filter-item"));
        assert!(html.contains("data-filter-empty"));
        assert!(html.contains("No matching entries"));
        assert!(html.contains("class=\"card task-row\" data-filter-item"));
    }

    #[test]
    fn refresh_button_disabled_while_cli_is_running() {
        let snap = snapshot(ShowCommand::Modules, SAMPLE_MODULES);
        let html = html_of(build_view(
            ShowCommand::Modules,
            &snap,
            &HashSet::new(),
            "en",
            DataSource::Cached,
            true,
        ));
        assert!(html.contains("refresh-btn spinning"));
        assert!(html.contains("data-refresh disabled"));
        assert!(html.contains("Refreshing…"));
        let html = html_of(build_view(
            ShowCommand::Modules,
            &snap,
            &HashSet::new(),
            "en",
            DataSource::Cached,
            false,
        ));
        assert!(!html.contains("data-refresh disabled"));
    }

    #[test]
    fn loading_flag_roundtrip_and_refresh_guard() {
        use openidea_plugin::views::{ViewEvent, Views};
        let mock = show_mock("/p/showbusy");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_MODULES.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        save_tab("/p/showbusy", ShowCommand::Modules);
        assert!(!is_loading("/p/showbusy", ShowCommand::Modules));
        save_cache(
            "/p/showbusy",
            &snapshot(ShowCommand::Modules, SAMPLE_MODULES),
        );
        {
            // 直接登记 loading 标记（同 load_for / render 定时器路径），
            // 模拟该报表的 CLI 在飞。
            let fp = loading_fingerprint("/p/showbusy", ShowCommand::Modules);
            loading()
                .lock()
                .expect("showview loading lock")
                .insert(fp);
            assert!(is_loading("/p/showbusy", ShowCommand::Modules));
            // 运行中的报表 Refresh 消息被忽略（缓存不清、不重跑）。
            m.handle(
                VIEW_ID,
                ViewEvent::Message("{\"type\":\"refresh\"}".to_string()),
                &mock.invocation(),
            )
            .unwrap();
            assert!(load_cache("/p/showbusy", ShowCommand::Modules).is_some());
            loading()
                .lock()
                .expect("showview loading lock")
                .remove(&fp);
        }
        assert!(!is_loading("/p/showbusy", ShowCommand::Modules));
    }

    #[test]
    fn snapshot_completed_at_renders_relative_time() {
        let mut snap = snapshot(ShowCommand::Modules, SAMPLE_MODULES);
        snap.completed_at = now_secs().map(|t| t - 120);
        let html = render_html(ShowCommand::Modules, &snap);
        assert!(html.contains("cached"));
        assert!(html.contains("2 min ago"));
        snap.completed_at = None;
        let html = render_html(ShowCommand::Modules, &snap);
        assert!(!html.contains("min ago"));
    }

    #[test]
    fn relative_time_localizes_units() {
        assert_eq!(relative_time(1000, 1000, "en"), "just now");
        assert_eq!(relative_time(1000, 1000, "zh-CN"), "刚刚");
        assert_eq!(relative_time(600, 0, "en"), "10 min ago");
        assert_eq!(relative_time(600, 0, "zh-CN"), "10 分钟前");
    }
}
