//! Batch 7：`kotlin show dependencies` 图形化依赖树视图（HTML 页面）。
//!
//! 视图 id `kotlin-dependency-tree`（plugin.toml `[[contributes.views]]`），
//! 与模块视图 `kotlin-modules`、`kotlin-show` 共享
//! `group = "kotlin-toolchain"`，是同一个右侧工具窗里的 **Kotlin
//! Dependencies** 页签（宿主视图组把同 group 的视图合并为一个工具窗，
//! `reveal_view` 切换到对应页签）；命令因此不需要自建第二个工具窗或内容
//! 切换状态，返回模块视图就是点页签栏的 Kotlin Modules 页签。
//!
//! 按模块分组展示 CLI 的文本依赖树：模块 → 解析范围（source set / scope /
//! platforms）→ 依赖层级。CLI 0.15.0 的 `kotlin show dependencies` 没有
//! JSON/机器可读选项（`--help` 实测），只输出盒式连线文本树；本模块写健壮
//! 的文本树解析（Unicode 盒式连线 + ASCII 容错），解析不了的行原样保留，
//! 不丢弃。
//!
//! 页面形态：`Body::Html`（宿主沙盒 iframe，注入 `data-theme` 与
//! `--openidea-*` 主题变量）。页内标题栏含依赖图标、查询范围 badge（全部
//! 模块 / 单模块 id）、状态 pill（ok / error / cancelled + CLI 命令行）与
//! Refresh 图标按钮；模块卡片 → 解析范围彩色 badge（source set / scope /
//! platforms）→ 平铺树行（CSS 缩进 + scope 色连接线/图标、坐标等宽、版本
//! 灰色）。模块/范围折叠与树节点折叠用本地 JS 切换，fire-and-forget 消息
//! `{"type":"toggle","key":"...","expanded":true|false}` 写入现有
//! `collapsed_keys` storage（不整页重绘）；错误/取消/空输出显示状态卡片
//! 与 Retry 按钮（发 refresh 清缓存重跑）。
//!
//! 执行：复用现有 `kt-show-*` 家族的 `cli::KOTLIN_PROGRAM` /
//! `cli::SHOW_DEPENDENCIES_OPTIONS` 官方选项表与 `process:kotlin` 授权
//! （已 required，零新增权限）；在 `Views::render` 的一次性拉取里经
//! `Project::run_process` 运行，外面包 `host::begin_task(..., true)` 提供
//! 进度与取消。CLI 失败/超时弹错误通知 + 视图错误卡片（不留白屏）；取消
//! 弹提示通知 + 取消卡片。
//!
//! 入口：命令 `kt-show-dependency-tree`（无参 → 全项目 `--all-modules`；
//! Kotlin Modules 页面行内菜单传入 `module:<相对路径>` → 单模块 `-m <id>`），
//! 命令经 `reveal_view(VIEW_ID)` 切到依赖树页签并重拉；页内 Refresh 按钮 /
//! `{"type":"refresh"}` 消息清缓存并重拉；折叠态按工程根存 storage；每次
//! 渲染优先用 storage 快照缓存（同工程 + 同查询），配置文件变化时令缓存
//! 失效。查询与快照都按工程根分键，避免多工程窗口串数据。

use crate::cli;
use crate::model;
use crate::viewui::{self, html_escape, icon};
use openidea_plugin::views::{Body, View, ViewEvent};
use openidea_plugin::{Error, Invocation, NotificationLevel, Project, host};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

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

/// 缓存未命中时后台加载的一次性定时器 id（`Event::Timer` →
/// `depview::load_pending`，接线见 lib.rs handle_events；与 showview
/// `LOAD_TIMER_ID` 同款骨架屏后台加载模式）。
pub const DEP_LOAD_TIMER_ID: &str = "kt-dep-load";
/// 后台加载延迟（宿主 `events.schedule` 最小 250ms）。
const DEP_LOAD_DELAY_MS: u32 = 250;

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
    /// 快照完成时间（Unix 秒）。旧快照没有该字段（serde 缺省 → None），
    /// 页头来源行显示“未知”。
    #[serde(default)]
    pub completed_at: Option<u64>,
}

/// 当前 Unix 时间（秒）；系统时钟异常时返回 None。
fn now_unix() -> Option<u64> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// 双语相对时间：刚刚 / x 分钟前 / x 小时前 / x 天前；时间戳缺失显示未知。
fn refreshed_label(completed_at: Option<u64>, locale: &str) -> String {
    let unknown = viewui::text(locale, "unknown", "未知");
    let Some(secs) = completed_at else {
        return unknown.to_owned();
    };
    let Some(now) = now_unix() else {
        return unknown.to_owned();
    };
    let mins = now.saturating_sub(secs) / 60;
    if mins == 0 {
        return viewui::text(locale, "just now", "刚刚").to_owned();
    }
    if mins < 60 {
        return if viewui::is_zh(locale) {
            format!("{mins} 分钟前")
        } else if mins == 1 {
            "1 min ago".to_owned()
        } else {
            format!("{mins} min ago")
        };
    }
    let hours = mins / 60;
    if hours < 24 {
        return if viewui::is_zh(locale) {
            format!("{hours} 小时前")
        } else if hours == 1 {
            "1 hour ago".to_owned()
        } else {
            format!("{hours} hours ago")
        };
    }
    let days = hours / 24;
    if viewui::is_zh(locale) {
        format!("{days} 天前")
    } else if days == 1 {
        "1 day ago".to_owned()
    } else {
        format!("{days} days ago")
    }
}

/// 该（root, query）的 CLI 是否正在后台加载（loading 标记存在）。
fn is_loading(root: &str, query: &DepQuery) -> bool {
    loading()
        .lock()
        .expect("depview loading lock")
        .contains_key(&loading_fingerprint(root, query))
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

// ---- 骨架屏后台加载（与 showview LOAD_TIMER_ID 同模式） ----

/// 内存 loading 标记：指纹 → (root, query)。标记存在 = 该查询的 CLI 正在
/// 后台跑（单飞守卫 + 幂等骨架屏依据）；进程内即可，跨重启无意义。
type LoadingMap = HashMap<String, (String, DepQuery)>;

fn loading() -> &'static Mutex<LoadingMap> {
    static LOADING: OnceLock<Mutex<LoadingMap>> = OnceLock::new();
    LOADING.get_or_init(|| Mutex::new(HashMap::new()))
}

fn query_fingerprint(query: &DepQuery) -> String {
    match query {
        DepQuery::All => "all".to_string(),
        DepQuery::Module { id } => format!("module:{id}"),
    }
}

fn loading_fingerprint(root: &str, query: &DepQuery) -> String {
    format!(
        "{}/{}/{}",
        root_key(root),
        query_fingerprint(query),
        DEP_LOAD_TIMER_ID
    )
}

/// 清掉某工程根的全部 loading 标记（配置变化/手动刷新后允许重新调度）。
pub fn clear_loading_for_root(root: &str) {
    let prefix = format!("{}/", root_key(root));
    loading()
        .lock()
        .expect("depview loading lock")
        .retain(|fp, _| !fp.starts_with(&prefix));
}

#[cfg(test)]
pub(crate) fn reset_loading_for_tests() {
    loading().lock().expect("depview loading lock").clear();
}

#[cfg(test)]
pub(crate) fn loading_for_tests() -> &'static Mutex<LoadingMap> {
    loading()
}

/// 按 root 参数化的后台加载入口（warmup 预热 / 定时器共用）：缓存缺失才
/// 跑 CLI（begin_task 版 [`run_cli`]），返回是否实际加载。loading 标记是
/// 「该 (root,query) 的 CLI 在飞」的唯一事实：已在飞（render 定时器路径
/// 挂起中 / 另一路径正在跑）则直接返回 false，等那次加载写缓存，避免同
/// 一查询双跑 CLI。
pub fn load_for(project: &Project, root: &str) -> bool {
    let query = load_query(root);
    if load_cache(root, &query).is_some() {
        return false;
    }
    let fp = loading_fingerprint(root, &query);
    {
        let mut map = loading().lock().expect("depview loading lock");
        if map.contains_key(&fp) {
            return false;
        }
        map.insert(fp.clone(), (root.to_string(), query.clone()));
    }
    run_cli(project, root, &query);
    loading().lock().expect("depview loading lock").remove(&fp);
    true
}

/// 按归一化根查找已打开工程（多工程窗口互不串数据；warmup 预热的定时器
/// 回调没有 per-root 的 Invocation，只能按根反查）。
fn project_for_root(root: &str) -> Option<Project> {
    let wanted = root
        .replace(char::from(0x5C), "/")
        .trim_end_matches('/')
        .to_string();
    host::projects().unwrap_or_default().into_iter().find(|p| {
        p.root()
            .ok()
            .map(|r| {
                let n = r.replace(char::from(0x5C), "/");
                let mut n = n.as_str();
                while n.len() > 1 && n.ends_with('/') {
                    n = &n[..n.len() - 1];
                }
                n.to_string()
            })
            .as_deref()
            == Some(wanted.as_str())
    })
}

/// 定时器回调（lib.rs `Event::Timer(DEP_LOAD_TIMER_ID)`）：跑所有还在
/// loading 标记里的查询（缓存被预热/其他路径补上时跳过），完成后一次性
/// refresh_view 换出骨架屏。标记即单飞：定时器已消费的项不会重复跑。
/// 残余窗口（接受）：drain 之后到 CLI 写缓存之前，其他路径（warmup 的
/// `load_for`）看到无标记会重新 insert + 跑/调度一次——即同查询在极端
/// 时序下可能多跑一次 CLI，不做跨定时器互斥。
pub fn load_pending(_ctx: &Invocation) {
    let items: Vec<(String, (String, DepQuery))> = loading()
        .lock()
        .expect("depview loading lock")
        .drain()
        .collect();
    let mut refreshed = false;
    for (_fp, (root, query)) in items {
        if load_cache(&root, &query).is_some() {
            continue;
        }
        let Some(project) = project_for_root(&root) else {
            // 工程已关闭：放弃本次加载（下次打开时渲染重新调度）。
            continue;
        };
        run_cli(&project, &root, &query);
        refreshed = true;
    }
    if refreshed {
        host::refresh_view(VIEW_ID);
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
                let locale = host::locale();
                let message = if viewui::is_zh(&locale) {
                    format!(
                        "kt-show-dependency-tree：无法把 {key:?} 解析为当前工程的模块（右键入口传入 module:<相对路径>）"
                    )
                } else {
                    format!(
                        "kt-show-dependency-tree: cannot resolve {key:?} to a module of the current project (the tree menu passes module:<relative path>)"
                    )
                };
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
    let locale = host::locale();
    Ok(Some(if viewui::is_zh(&locale) {
        format!("已打开依赖树（{}）", query.status_text())
    } else {
        format!("opened dependency tree ({})", query.status_text())
    }))
}

/// 视图渲染（宿主拉取式）：**永不跑 CLI**——缓存命中直接渲染；未命中则
/// 写 loading 标记并调度一次性定时器（`DEP_LOAD_TIMER_ID` →
/// `load_pending` 在后台跑 CLI），立即返回 Loading 骨架屏（同 showview 的
/// 加载页形态），切换永远不被 JVM 启动（数秒）挂住。调度失败（宿主不支
/// 持 `events.schedule`）时回退同步 `run_cli`，保证功能不空白。loading
/// 期间重复拉取幂等返回骨架屏；标记即单飞，不会重复调度出双跑。失败/
/// 取消的快照同样缓存，Refresh 才重试。
pub fn render_view(ctx: &Invocation) -> View {
    let Some(project) = ctx.project() else {
        return View::message(viewui::text(
            &host::locale(),
            "Open a Kotlin Toolchain project to see the dependency tree",
            "打开一个 Kotlin Toolchain 工程以查看依赖树",
        ));
    };
    let root = project.root().ok().unwrap_or_default();
    let query = load_query(&root);
    let Some(snap) = load_cache(&root, &query) else {
        let fp = loading_fingerprint(&root, &query);
        let first = {
            let mut map = loading().lock().expect("depview loading lock");
            map.insert(fp.clone(), (root.clone(), query.clone()))
                .is_none()
        };
        if first && let Err(e) = host::schedule(DEP_LOAD_TIMER_ID, DEP_LOAD_DELAY_MS) {
            // 回退：宿主不支持调度就同步拉取（旧语义），不空白卡死。
            loading().lock().expect("depview loading lock").remove(&fp);
            eprintln!("[kc-dep] schedule {DEP_LOAD_TIMER_ID} failed: {e}");
            let snap = run_cli(&project, &root, &query);
            let collapsed = collapsed_keys(&root);
            return View::new(Body::Html(build_page_ex(
                &query,
                &snap,
                &collapsed,
                &host::locale(),
                false,
                true,
            )));
        }
        return loading_view(&query, &host::locale());
    };
    let collapsed = collapsed_keys(&root);
    let loading = is_loading(&root, &query);
    View::new(Body::Html(build_page_ex(
        &query,
        &snap,
        &collapsed,
        &host::locale(),
        loading,
        false,
    )))
}

/// 在 begin_task 作用域里执行 CLI 并生成快照，同时负责失败/取消通知。
fn run_cli(project: &Project, root: &str, query: &DepQuery) -> DepSnapshot {
    let task = host::begin_task("Kotlin Toolchain: resolving dependencies", true);
    task.report(0, None, Some("Running kotlin show dependencies"));
    let args = query.cli_args();
    let outcome = project.run_process(cli::KOTLIN_PROGRAM, &args, None);
    let cancelled = task.is_cancelled() || matches!(outcome, Err(Error::Cancelled));
    let mut snap = if cancelled {
        DepSnapshot {
            query: query.clone(),
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
            completed_at: None,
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
                completed_at: None,
            },
            Err(e) => DepSnapshot {
                query: query.clone(),
                ok: false,
                stdout: String::new(),
                stderr: String::new(),
                error: Some(e.to_string()),
                cancelled: false,
                completed_at: None,
            },
        }
    };
    snap.completed_at = now_unix();
    let locale = host::locale();
    if snap.cancelled {
        host::notify(
            NotificationLevel::Info,
            "Kotlin Toolchain",
            viewui::text(
                &locale,
                "Dependency tree load cancelled. Click the view's Refresh button to retry.",
                "依赖树加载已取消，点击视图的刷新按钮重试",
            ),
        );
    } else if !snap.ok {
        let detail = failure_detail(&snap);
        host::notify(
            NotificationLevel::Error,
            "Kotlin Toolchain: dependency tree",
            &format!(
                "{}{detail}",
                viewui::text(
                    &locale,
                    "kotlin show dependencies failed or timed out: ",
                    "kotlin show dependencies 失败或超时：",
                )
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

/// HTML 页面消息（`ViewEvent::Message`，坏 JSON / 未知 type 静默忽略）：
/// `refresh` 清缓存并请宿主重拉；`toggle` 只写 storage（`expanded:false`
/// 等价于加入 collapsed 集合；缺省时翻转当前状态），本地 JS 已经切换可见性，
/// 不整页重绘。
pub fn handle_message(view: &str, text: &str, ctx: &Invocation) -> Result<(), Error> {
    let Ok(msg) = serde_json::from_str::<serde_json::Value>(text) else {
        return Ok(());
    };
    let Some(kind) = msg.get("type").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    match kind {
        "refresh" | "retry" => {
            invalidate_cache(&root);
            // 放弃在飞的骨架屏加载：清标记，下一次渲染重新调度（单发）。
            clear_loading_for_root(&root);
            host::refresh_view(view);
        }
        "back-all" => {
            // 返回全部模块：查询存回 DepQuery::All 并重拉（命令全项目路径的
            // 页内等价物；单模块查询才有这个按钮）。
            save_query(&root, &DepQuery::All);
            invalidate_cache(&root);
            clear_loading_for_root(&root);
            host::refresh_view(view);
        }
        "toggle" => {
            let Some(key) = msg
                .get("key")
                .and_then(|v| v.as_str())
                .filter(|k| !k.is_empty())
            else {
                return Ok(());
            };
            let expanded = match msg.get("expanded").and_then(|v| v.as_bool()) {
                Some(value) => value,
                None => collapsed_keys(&root).contains(key),
            };
            set_collapsed(&root, key, !expanded);
        }
        _ => {}
    }
    Ok(())
}

/// 视图事件：旧原生树事件保持兼容（refresh 清缓存重拉；展开/收起写 storage
/// 并重拉）；HTML 页面消息转交 [`handle_message`]。
pub fn handle(view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    match event {
        ViewEvent::Button(id) if id == REFRESH_BUTTON => {
            invalidate_cache(&root);
            clear_loading_for_root(&root);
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
        ViewEvent::Message(text) => handle_message(view, &text, ctx)?,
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

/// 解析范围元数据（`│ - main` / `scope = COMPILE` / `platforms = [jvm]`）。
#[derive(Debug, Default)]
struct BlockMeta {
    source: Option<String>,
    scope: Option<String>,
    platforms: Vec<String>,
    extra: Vec<String>,
}

fn parse_block_meta(metadata: &[String]) -> BlockMeta {
    let mut meta = BlockMeta::default();
    for item in metadata {
        let trimmed = item.trim();
        if let Some(value) = trimmed.strip_prefix("scope = ") {
            if meta.scope.is_none() {
                meta.scope = Some(value.trim().to_string());
                continue;
            }
        } else if let Some(value) = trimmed.strip_prefix("platforms = ") {
            let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
            for part in inner.split(|c: char| c == ',' || c.is_whitespace()) {
                let part = part.trim();
                if !part.is_empty() {
                    meta.platforms.push(part.to_string());
                }
            }
            continue;
        }
        if !trimmed.contains('=') && meta.source.is_none() {
            meta.source = Some(trimmed.to_string());
        } else {
            meta.extra.push(trimmed.to_string());
        }
    }
    meta
}

fn scope_tone(scope: &str) -> &'static str {
    let s = scope.to_ascii_lowercase();
    if s.contains("compile") {
        "blue"
    } else if s.contains("runtime") {
        "green"
    } else if s.contains("test") {
        "amber"
    } else if s.contains("annotation") {
        "purple"
    } else if s.contains("api") {
        "teal"
    } else {
        "indigo"
    }
}

fn source_tone(source: &str) -> &'static str {
    let s = source.to_ascii_lowercase();
    if s.contains("test") {
        "amber"
    } else if s.contains("android") {
        "green"
    } else if s.contains("ios") {
        "indigo"
    } else if s.contains("main") || s.contains("jvm") {
        "teal"
    } else {
        "cyan"
    }
}

fn platform_tone(platform: &str) -> &'static str {
    let p = platform.to_ascii_lowercase();
    if p.contains("android") {
        "green"
    } else if p.contains("ios") || p.contains("mac") {
        "indigo"
    } else if p.contains("jvm") || p.contains("java") {
        "blue"
    } else if p.contains("wasm") || p.contains("js") || p.contains("web") {
        "amber"
    } else if p.contains("linux")
        || p.contains("windows")
        || p.contains("mingw")
        || p.contains("native")
    {
        "teal"
    } else {
        "grey"
    }
}

fn count_nodes(nodes: &[DepNode]) -> usize {
    nodes
        .iter()
        .map(|n| 1 + count_nodes(&n.children))
        .sum::<usize>()
}

/// 拆分依赖坐标的版本后缀（最后一个后接数字的冒号起，整段显示为灰色）。
fn split_version_suffix(label: &str) -> Option<(&str, &str)> {
    let bytes = label.as_bytes();
    let mut found = None;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b':' && bytes.get(i + 1).is_some_and(|next| next.is_ascii_digit()) {
            found = Some(i);
        }
    }
    found.map(|i| (&label[..i], &label[i..]))
}

fn label_html(label: &str) -> String {
    if let Some(rest) = label.strip_prefix("Module ") {
        return format!(
            "<span class=\"mod-ref\"><span class=\"muted\">Module</span> <span class=\"mono strong\">{}</span></span>",
            html_escape(rest)
        );
    }
    if let Some((name, version)) = split_version_suffix(label) {
        format!(
            "<span class=\"lib-name mono\">{}</span><span class=\"ver mono\">{}</span>",
            html_escape(name),
            html_escape(version)
        )
    } else {
        format!(
            "<span class=\"lib-name mono\">{}</span>",
            html_escape(label)
        )
    }
}

const DEPS_CSS: &str = r##"
.scroll.deps{padding:8px 10px 14px}
.summary{display:flex;align-items:center;gap:4px;flex-wrap:wrap;margin:0 0 8px}
.dep-card{border:1px solid var(--v-border);border-radius:6px;background:var(--v-bg);margin:0 0 6px}
.dep-card:last-child{margin-bottom:0}
.mod-head{display:flex;align-items:center;gap:5px;padding:4px 8px 4px 4px;min-height:32px;flex-wrap:wrap;border-radius:6px 6px 0 0}
.mod-head:hover{background:var(--v-hover)}
.mod-ic{width:20px;height:20px;border-radius:4px;display:inline-flex;align-items:center;justify-content:center;flex:none;color:var(--v-muted);background:transparent}
.mod-ic .ic{width:14px;height:14px}
.mod-name{font-size:12.5px;font-weight:600;color:var(--v-strong);overflow-wrap:anywhere}
.mod-meta{margin-left:auto;color:var(--v-muted);font-size:10.5px;white-space:nowrap;padding-right:2px}
.mod-body{padding:2px 6px 6px 6px;display:flex;flex-direction:column;gap:4px}
.block{border:1px solid var(--v-border);border-left:2px solid var(--tone-color,var(--v-accent));border-radius:4px;background:var(--v-bg);min-width:0;--scope-tone:var(--tone-color,var(--v-accent))}
.block-head{display:flex;align-items:center;gap:4px;flex-wrap:wrap;padding:3px 6px 3px 2px;border-radius:4px 4px 0 0;min-height:28px}
.block-head:hover{background:var(--v-hover)}
.scope-dot{width:6px;height:6px;border-radius:3px;background:var(--scope-tone);flex:none;margin:0 3px 0 2px}
.block-badges{display:flex;align-items:center;gap:3px;flex-wrap:wrap;min-width:0}
.block-meta{margin-left:auto;color:var(--v-muted);font-size:10px;white-space:nowrap;padding-right:2px}
.block-body{padding:2px 2px 4px;border-top:1px solid var(--v-border);min-height:0}
.tree{padding:1px 0}
.trow{position:relative;display:flex;align-items:center;gap:3px;flex-wrap:wrap;min-height:23px;padding:1px 6px 1px 0;padding-left:var(--pad,6px);border-radius:3px;font-size:11.5px;min-width:0}
.trow:hover{background:var(--v-hover)}
.trow.is-hidden{display:none}
.trow.has-rail::before{content:"";position:absolute;top:0;bottom:0;left:var(--rail,0);width:1px;background:var(--v-border);pointer-events:none}
.trow.has-rail::after{content:"";position:absolute;left:var(--rail,0);top:50%;width:6px;height:1px;background:var(--v-border);pointer-events:none}
.node-ic{display:inline-flex;align-items:center;color:var(--v-muted);flex:none}
.node-ic .ic{width:13px;height:13px}
.lib-name{font-size:11.5px;font-weight:500;color:var(--v-fg);overflow-wrap:anywhere;min-width:0}
.ver{font-size:10.5px;color:var(--v-muted);overflow-wrap:anywhere}
.trow[data-collapsed="1"] .node-ic{opacity:.7}
.mod-ref{display:inline-flex;align-items:center;gap:4px;min-width:0}
.mod-ref .muted{font-size:10.5px}
.hint-row{display:flex;align-items:center;gap:5px;color:var(--v-muted);font-size:11px;padding:3px 5px}
.hint-row .ic{width:12px;height:12px}
.trow.raw{color:var(--v-muted)}
.trow.raw .node-ic{color:var(--v-warning)}
.raw-tag{font-size:9px;font-weight:600;letter-spacing:.03em;text-transform:uppercase;color:var(--v-warning);background:transparent;border:1px solid var(--v-border);padding:0 4px;border-radius:3px}
.msg-row{font-size:11px;color:var(--v-fg);padding:2px 5px;border-radius:3px;overflow-wrap:anywhere}
.msg-row:hover{background:var(--v-hover)}
.status-line{display:flex;align-items:center;gap:5px;flex-wrap:wrap;margin-top:0;min-width:0}
.status-pill{display:inline-flex;align-items:center;gap:4px;padding:0 5px;border-radius:3px;font-size:10px;font-weight:600;line-height:1.6;white-space:nowrap;border:1px solid var(--v-border);background:transparent;color:var(--v-muted)}
.status-dot{width:6px;height:6px;border-radius:3px;background:var(--v-muted);flex:none}
.status-pill.st-ok{color:var(--v-success)}
.status-pill.st-ok .status-dot{background:var(--v-success)}
.status-pill.st-error{color:var(--v-danger)}
.status-pill.st-error .status-dot{background:var(--v-danger)}
.status-pill.st-warn{color:var(--v-warning)}
.status-pill.st-warn .status-dot{background:var(--v-warning)}
.cmd{font-size:10px;color:var(--v-muted);overflow-wrap:anywhere}
.filter-row{display:flex;align-items:center;gap:4px;margin:0 0 8px}
.filter-row input{flex:1;min-width:0;height:26px;padding:0 8px;border:1px solid var(--v-border);border-radius:4px;background:var(--v-bg);color:var(--v-fg);font-size:11.5px}
.filter-row input:focus{outline:none;border-color:var(--v-accent)}
.filter-row .icon-btn{flex:none}
.is-filtered{display:none !important}
.filter-empty{display:flex;align-items:center;gap:5px;color:var(--v-muted);font-size:11.5px;padding:10px 5px}
.refreshed-line{white-space:nowrap}
.icon-btn[disabled]{opacity:.55;pointer-events:none}
.icon-btn.spinning .ic{animation:dep-spin 1s linear infinite}
@keyframes dep-spin{to{transform:rotate(360deg)}}
@media (prefers-reduced-motion: reduce){.icon-btn.spinning .ic{animation:none}}
"##;

const DEPS_JS: &str = r##"(function(){
const post=(m)=>{try{if(window.openidea&&typeof window.openidea.postMessage==='function')window.openidea.postMessage(JSON.stringify(m));}catch(e){}};
const input=document.querySelector('[data-filter-input]');
const empty=document.querySelector('[data-filter-empty]');
function applyFilter(){
  if(!input)return;
  const q=input.value.trim().toLowerCase();
  let anyCard=false;
  document.querySelectorAll('main .dep-card').forEach(function(card){
    let cardHit=false;
    card.querySelectorAll('.trow').forEach(function(r){
      const hit=!q||r.textContent.toLowerCase().indexOf(q)!==-1;
      r.classList.toggle('is-filtered',!hit);
      if(hit)cardHit=true;
    });
    card.querySelectorAll('.block').forEach(function(b){
      const any=b.querySelector('.trow:not(.is-filtered)');
      b.classList.toggle('is-filtered',!!q&&!any);
    });
    const nameEl=card.querySelector('.mod-name');
    const nameHit=!q||(nameEl&&nameEl.textContent.toLowerCase().indexOf(q)!==-1);
    const show=!q||cardHit||nameHit;
    card.classList.toggle('is-filtered',!show);
    if(show)anyCard=true;
  });
  if(empty)empty.hidden=!(q&&!anyCard);
}
if(input){
  input.addEventListener('input',applyFilter);
  const clearBtn=document.querySelector('[data-action="clear-filter"]');
  if(clearBtn)clearBtn.addEventListener('click',function(){input.value='';applyFilter();input.focus();});
}
function refreshTree(tree){
  if(!tree)return;
  const rows=Array.from(tree.querySelectorAll('.trow[data-parent]'));
  const map=new Map();
  rows.forEach((r)=>{if(r.dataset.key)map.set(r.dataset.key,r);});
  rows.forEach((r)=>{
    let hidden=false;
    let p=r.dataset.parent;
    while(p){
      const pr=map.get(p);
      if(!pr)break;
      if(pr.dataset.collapsed==='1'){hidden=true;break;}
      p=pr.dataset.parent;
    }
    r.classList.toggle('is-hidden',hidden);
  });
}
document.addEventListener('click',(e)=>{
  const t=e.target instanceof Element?e.target:null;
  if(!t)return;
  const btn=t.closest('[data-toggle]');
  if(btn){
    e.preventDefault();
    const key=btn.dataset.toggle||'';
    const card=btn.closest('[data-card]');
    const body=card&&card.querySelector('[data-card-body]');
    const open=btn.getAttribute('aria-expanded')!=='false';
    const next=!open;
    btn.setAttribute('aria-expanded',next?'true':'false');
    btn.classList.toggle('expanded',next);
    if(body)body.hidden=!next;
    post({type:'toggle',key:key,expanded:next});
    return;
  }
  const nbtn=t.closest('[data-node-toggle]');
  if(nbtn){
    e.preventDefault();
    const row=nbtn.closest('.trow');
    if(!row)return;
    const next=nbtn.getAttribute('aria-expanded')!=='true';
    nbtn.setAttribute('aria-expanded',next?'true':'false');
    row.classList.toggle('collapsed',!next);
    if(next)delete row.dataset.collapsed;else row.dataset.collapsed='1';
    refreshTree(row.closest('.tree'));
    post({type:'toggle',key:row.dataset.key||'',expanded:next});
    return;
  }
  const action=t.closest('[data-action]');
  if(action&&action.dataset.action==='back-all'){
    post({type:'back-all'});
    return;
  }
  if(action&&action.dataset.action==='clear-filter'){
    if(input){input.value='';applyFilter();}
    return;
  }
  if(action&&action.dataset.action==='refresh'){
    action.classList.add('spinning');
    action.disabled=true;
    post({type:'refresh'});
    setTimeout(()=>{action.classList.remove('spinning');action.disabled=false;},1200);
  }
});
})();"##;

fn retry_action(locale: &str) -> String {
    format!(
        "<button type=\"button\" class=\"btn primary\" data-action=\"refresh\">{} {}</button>",
        icon("refresh"),
        html_escape(viewui::text(locale, "Retry", "重试"))
    )
}

fn raw_row(key: &str, line: &str, locale: &str) -> String {
    format!(
        "<div class=\"trow raw\" data-key=\"{}\"><span class=\"twisty leaf\" aria-hidden=\"true\"></span><span class=\"node-ic\">{}</span><span class=\"lib-name mono\">{}</span><span class=\"raw-tag\">{}</span></div>\n",
        html_escape(key),
        icon("warning"),
        html_escape(line),
        html_escape(viewui::text(locale, "raw", "原样"))
    )
}

/// Shared state for the flat dependency-tree render (kept together so the
/// recursive walker stays readable).
struct ForestCtx<'a> {
    collapsed: &'a HashSet<String>,
    seq: &'a mut usize,
    locale: &'a str,
}

fn push_forest_html(
    nodes: &[DepNode],
    parent_key: &str,
    depth: usize,
    ancestor_collapsed: bool,
    ctx: &mut ForestCtx<'_>,
    out: &mut String,
) {
    let locale = ctx.locale;
    for node in nodes {
        let key = format!("dep:{}", *ctx.seq);
        *ctx.seq += 1;
        let has_children = !node.children.is_empty();
        let self_collapsed = has_children && ctx.collapsed.contains(&key);
        let hidden_class = if ancestor_collapsed { " is-hidden" } else { "" };
        let rail_class = if depth > 0 { " has-rail" } else { "" };
        let pad = 6 + depth * 12;
        let style = if depth > 0 {
            format!(" style=\"--pad:{pad}px;--rail:{}px\"", pad - 6)
        } else {
            format!(" style=\"--pad:{pad}px\"")
        };
        let twisty = if has_children {
            let aria = if self_collapsed { "false" } else { "true" };
            let cls = if self_collapsed {
                "twisty"
            } else {
                "twisty expanded"
            };
            let label = html_escape(viewui::text(locale, "Toggle children", "展开或收起子项"));
            format!(
                "<button type=\"button\" class=\"{cls}\" data-node-toggle aria-expanded=\"{aria}\" aria-label=\"{label}\" title=\"{label}\">{}</button>",
                icon("chevron")
            )
        } else {
            "<span class=\"twisty leaf\" aria-hidden=\"true\"></span>".to_string()
        };
        let node_icon = if icon_for_label(&node.label) == "module" {
            icon("module")
        } else {
            icon("library")
        };
        let _ = write!(
            out,
            "<div class=\"trow{rail_class}{hidden_class}\" data-key=\"{}\" data-parent=\"{}\" data-depth=\"{}\"",
            html_escape(&key),
            html_escape(parent_key),
            depth
        );
        if self_collapsed {
            out.push_str(" data-collapsed=\"1\"");
        }
        let _ = writeln!(
            out,
            "{style}>{twisty}<span class=\"node-ic\">{node_icon}</span>{}</div>",
            label_html(&node.label)
        );
        if has_children {
            push_forest_html(
                &node.children,
                &key,
                depth + 1,
                ancestor_collapsed || self_collapsed,
                ctx,
                out,
            );
        }
    }
}

fn block_html(
    mi: usize,
    bi: usize,
    block: &DependencyBlock,
    collapsed: &HashSet<String>,
    seq: &mut usize,
    locale: &str,
) -> String {
    let zh = viewui::is_zh(locale);
    let block_key = format!("scope:{mi}:{bi}");
    let block_key_attr = html_escape(&block_key);
    let meta = parse_block_meta(&block.metadata);
    let scope_tone = meta.scope.as_deref().map(scope_tone).unwrap_or("blue");
    let mut badges = String::new();
    if let Some(source) = &meta.source {
        let _ = write!(
            badges,
            "<span class=\"badge tone-{}\">{}</span>",
            source_tone(source),
            html_escape(source)
        );
    }
    if let Some(scope) = &meta.scope {
        let _ = write!(
            badges,
            "<span class=\"badge tone-{}\">{}</span>",
            scope_tone,
            html_escape(scope)
        );
    }
    for platform in &meta.platforms {
        let platform_icon = viewui::platform_icon(platform)
            .map(icon)
            .unwrap_or_default();
        let _ = write!(
            badges,
            "<span class=\"chip tone-{}\">{}{}</span>",
            platform_tone(platform),
            platform_icon,
            html_escape(platform)
        );
    }
    for extra in &meta.extra {
        let _ = write!(
            badges,
            "<span class=\"badge tone-grey\">{}</span>",
            html_escape(extra)
        );
    }
    if badges.is_empty() {
        let _ = write!(
            badges,
            "<span class=\"badge tone-grey\">{}</span>",
            html_escape(viewui::text(locale, "dependencies", "依赖"))
        );
    }

    let has_children = !block.roots.is_empty() || !block.loose_lines.is_empty();
    let is_collapsed = has_children && collapsed.contains(&block_key);
    let expanded_attr = if is_collapsed { "false" } else { "true" };
    let twisty = if has_children {
        let cls = if is_collapsed {
            "twisty"
        } else {
            "twisty expanded"
        };
        let label = html_escape(viewui::text(locale, "Toggle scope", "展开或收起解析范围"));
        format!(
            "<button type=\"button\" class=\"{cls}\" data-toggle=\"{block_key_attr}\" aria-expanded=\"{expanded_attr}\" aria-label=\"{label}\" title=\"{label}\">{}</button>",
            icon("chevron")
        )
    } else {
        "<span class=\"twisty leaf\" aria-hidden=\"true\"></span>".to_string()
    };
    let dep_count = count_nodes(&block.roots);
    let meta_label = if zh {
        format!("{dep_count} 个依赖")
    } else if dep_count == 1 {
        "1 dependency".to_string()
    } else {
        format!("{dep_count} dependencies")
    };

    let mut out = String::new();
    let label_attr = html_escape(&block_label(&block.metadata));
    let _ = writeln!(
        out,
        "<section class=\"block tone-{scope_tone}\" data-card=\"{block_key_attr}\" data-key=\"{block_key_attr}\" data-label=\"{label_attr}\">"
    );
    let _ = writeln!(
        out,
        "<div class=\"block-head\">{twisty}<span class=\"scope-dot\"></span><div class=\"block-badges\">{badges}</div><span class=\"block-meta\">{meta_label}</span></div>"
    );
    let hidden_attr = if is_collapsed { " hidden" } else { "" };
    let _ = writeln!(
        out,
        "<div class=\"block-body\" data-card-body{hidden_attr}>"
    );
    if !has_children {
        let _ = writeln!(
            out,
            "<div class=\"hint-row\" data-key=\"scope:{mi}:{bi}:none\">{} {}</div>",
            icon("info"),
            html_escape(viewui::text(locale, "No dependencies", "没有依赖"))
        );
    } else {
        out.push_str("<div class=\"tree\">\n");
        let mut ctx = ForestCtx {
            collapsed,
            seq,
            locale,
        };
        push_forest_html(&block.roots, &block_key, 0, false, &mut ctx, &mut out);
        out.push_str("</div>\n");
        for (k, line) in block.loose_lines.iter().enumerate() {
            out.push_str(&raw_row(&format!("raw:{mi}:{bi}:{k}"), line, locale));
        }
    }
    out.push_str("</div>\n</section>\n");
    out
}

fn module_html(
    mi: usize,
    section: &ModuleSection,
    collapsed: &HashSet<String>,
    seq: &mut usize,
    locale: &str,
) -> String {
    let zh = viewui::is_zh(locale);
    let module_key = format!("module:{mi}");
    let module_key_attr = html_escape(&module_key);
    let has_children = !section.blocks.is_empty() || !section.loose_lines.is_empty();
    let is_collapsed = has_children && collapsed.contains(&module_key);
    let expanded_attr = if is_collapsed { "false" } else { "true" };
    let twisty = if has_children {
        let cls = if is_collapsed {
            "twisty"
        } else {
            "twisty expanded"
        };
        let label = html_escape(viewui::text(locale, "Toggle module", "展开或收起模块"));
        format!(
            "<button type=\"button\" class=\"{cls}\" data-toggle=\"{module_key_attr}\" aria-expanded=\"{expanded_attr}\" aria-label=\"{label}\" title=\"{label}\">{}</button>",
            icon("chevron")
        )
    } else {
        "<span class=\"twisty leaf\" aria-hidden=\"true\"></span>".to_string()
    };
    let dep_count: usize = section.blocks.iter().map(|b| count_nodes(&b.roots)).sum();
    let dep_word = if dep_count == 1 { "dep" } else { "deps" };
    let meta_label = if zh {
        format!("{} 个解析范围 · {} 个依赖", section.blocks.len(), dep_count)
    } else if section.blocks.len() == 1 {
        format!("1 scope · {dep_count} {dep_word}")
    } else {
        format!("{} scopes · {dep_count} {dep_word}", section.blocks.len())
    };

    let mut body = String::new();
    if !has_children {
        let _ = writeln!(
            body,
            "<div class=\"hint-row\" data-key=\"module:{mi}:none\">{} {}</div>",
            icon("info"),
            html_escape(viewui::text(locale, "No dependencies", "没有依赖"))
        );
    } else {
        for (bi, block) in section.blocks.iter().enumerate() {
            body.push_str(&block_html(mi, bi, block, collapsed, seq, locale));
        }
        for (k, line) in section.loose_lines.iter().enumerate() {
            body.push_str(&raw_row(&format!("raw:{mi}:section:{k}"), line, locale));
        }
    }

    let hidden_attr = if is_collapsed { " hidden" } else { "" };
    format!(
        "<article class=\"dep-card\" data-card=\"{module_key_attr}\" data-key=\"{module_key_attr}\">\n<div class=\"mod-head\">{twisty}<span class=\"mod-ic tone-blue\">{module_icon}</span><span class=\"mod-name mono\">{name}</span><span class=\"mod-meta\">{meta_label}</span></div>\n<div class=\"mod-body\" data-card-body{hidden_attr}>\n{body}</div>\n</article>\n",
        module_icon = icon("module"),
        name = html_escape(&section.name)
    )
}

fn messages_html(messages: &[String], collapsed: &HashSet<String>, locale: &str) -> String {
    let key = "messages";
    let is_collapsed = collapsed.contains(key);
    let expanded_attr = if is_collapsed { "false" } else { "true" };
    let cls = if is_collapsed {
        "twisty"
    } else {
        "twisty expanded"
    };
    let label = html_escape(viewui::text(locale, "Toggle messages", "展开或收起消息"));
    let meta_label = if viewui::is_zh(locale) {
        format!("{} 条", messages.len())
    } else if messages.len() == 1 {
        "1 message".to_string()
    } else {
        format!("{} messages", messages.len())
    };
    let mut body = String::new();
    for (i, line) in messages.iter().enumerate() {
        let _ = writeln!(
            body,
            "<div class=\"msg-row mono\" data-key=\"message:{i}\">{}</div>",
            html_escape(line)
        );
    }
    let hidden_attr = if is_collapsed { " hidden" } else { "" };
    format!(
        "<article class=\"dep-card\" data-card=\"messages\" data-key=\"messages\">\n<div class=\"mod-head\"><button type=\"button\" class=\"{cls}\" data-toggle=\"messages\" aria-expanded=\"{expanded_attr}\" aria-label=\"{label}\" title=\"{label}\">{chevron}</button><span class=\"mod-ic tone-amber\">{warn}</span><span class=\"mod-name\">{msg_title}</span><span class=\"mod-meta\">{meta_label}</span></div>\n<div class=\"mod-body\" data-card-body{hidden_attr}>\n{body}</div>\n</article>\n",
        chevron = icon("chevron"),
        warn = icon("warning"),
        msg_title = html_escape(viewui::text(locale, "Messages", "消息")),
    )
}

/// 由查询与快照构造依赖页 HTML（纯函数，便于测试；`locale` 决定中英文）。
pub fn build_page(
    query: &DepQuery,
    snap: &DepSnapshot,
    collapsed: &HashSet<String>,
    locale: &str,
) -> String {
    build_page_ex(query, snap, collapsed, locale, false, false)
}

/// 完整版页面构造：`loading` = 该查询后台加载中（Refresh 按钮禁用 +
/// spinner）；`live` = 快照刚由本次渲染同步拉取（来源标 live，否则
/// cached）。纯函数，便于测试。
pub fn build_page_ex(
    query: &DepQuery,
    snap: &DepSnapshot,
    collapsed: &HashSet<String>,
    locale: &str,
    loading: bool,
    live: bool,
) -> String {
    let zh = viewui::is_zh(locale);
    let status_text = if snap.cancelled {
        "kotlin show dependencies cancelled".to_string()
    } else if !snap.ok || snap.error.is_some() {
        "kotlin show dependencies failed".to_string()
    } else {
        query.status_text()
    };
    let (state_class, state_attr) = if snap.cancelled {
        ("st-warn", "cancelled")
    } else if !snap.ok || snap.error.is_some() {
        ("st-error", "error")
    } else {
        ("st-ok", "ok")
    };
    let state_label = if snap.cancelled {
        viewui::text(locale, "Cancelled", "已取消")
    } else if !snap.ok || snap.error.is_some() {
        viewui::text(locale, "Failed", "失败")
    } else {
        viewui::text(locale, "OK", "正常")
    };
    let scope_badge = match query {
        DepQuery::All => viewui::text(locale, "All modules", "全部模块").to_string(),
        DepQuery::Module { id } => format!("module: {id}"),
    };
    let scope_attr = match query {
        DepQuery::All => "all".to_string(),
        DepQuery::Module { id } => format!("module:{id}"),
    };
    let refresh_title = html_escape(viewui::text(locale, "Refresh", "刷新"));

    let all_label = viewui::text(locale, "All modules", "全部模块");
    let back_title = viewui::text(locale, "Back to all modules", "返回全部模块");
    let back_btn = match query {
        DepQuery::Module { .. } => format!(
            "<button type=\"button\" class=\"btn\" data-action=\"back-all\" title=\"{t}\" aria-label=\"{t}\">&#8592; {l}</button>",
            t = html_escape(back_title),
            l = html_escape(all_label),
        ),
        DepQuery::All => String::new(),
    };
    let spin_cls = if loading { " spinning" } else { "" };
    let disabled_attr = if loading { " disabled" } else { "" };
    let source_attr = if live { "live" } else { "cached" };
    let source_label = if live {
        viewui::text(locale, "live", "实时")
    } else {
        viewui::text(locale, "cached", "缓存")
    };
    let refreshed_prefix = viewui::text(locale, "Last refreshed: ", "上次刷新：");
    let refreshed_text = refreshed_label(snap.completed_at, locale);
    let placeholder = viewui::text(locale, "Filter dependencies…", "过滤依赖…");
    let clear_title = viewui::text(locale, "Clear filter", "清空过滤");
    let no_match = viewui::text(
        locale,
        "No dependencies match the filter.",
        "没有匹配过滤条件的依赖。",
    );
    let filter_bar = format!(
        "<div class=\"filter-row\"><input id=\"dep-filter\" type=\"search\" data-filter-input placeholder=\"{p}\" aria-label=\"{p}\"><button type=\"button\" class=\"icon-btn\" data-action=\"clear-filter\" title=\"{t}\" aria-label=\"{t}\">&#215;</button></div><div class=\"filter-empty\" data-filter-empty hidden><span class=\"mod-ic\">{info}</span>{n}</div>",
        p = html_escape(placeholder),
        t = html_escape(clear_title),
        info = icon("info"),
        n = html_escape(no_match),
    );

    let mut content = String::new();
    if snap.cancelled {
        content.push_str(&viewui::state_card(
            "tone-warn",
            "cancel",
            viewui::text(locale, "Dependency tree load cancelled", "依赖树加载已取消"),
            viewui::text(
                locale,
                "Click Retry or Refresh to run kotlin show dependencies again.",
                "点击重试或刷新重新运行 kotlin show dependencies。",
            ),
            &retry_action(locale),
        ));
    } else if !snap.ok || snap.error.is_some() {
        let detail = failure_detail(snap);
        let mut body_html = format!(
            "<div class=\"state-detail mono\">{}</div>",
            html_escape(&detail)
        );
        let lines: Vec<&str> = snap
            .stderr
            .lines()
            .map(str::trim_end)
            .filter(|l| !l.trim().is_empty())
            .collect();
        if !lines.is_empty() {
            let mut pre = String::from("<pre class=\"stderr mono\">");
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    pre.push('\n');
                }
                pre.push_str(&html_escape(line));
            }
            pre.push_str("</pre>");
            body_html.push_str(&pre);
        }
        content.push_str(&viewui::state_card_html(
            "tone-error",
            "error",
            viewui::text(
                locale,
                "kotlin show dependencies failed or timed out",
                "kotlin show dependencies 失败或超时",
            ),
            &body_html,
            &retry_action(locale),
        ));
    } else {
        let report = parse_dependencies(&snap.stdout);
        if report.modules.is_empty() && report.messages.is_empty() {
            content.push_str(&viewui::state_card(
                "tone-muted",
                "empty",
                viewui::text(locale, "No dependency output", "没有依赖输出"),
                viewui::text(
                    locale,
                    "kotlin show dependencies returned nothing.",
                    "kotlin show dependencies 没有返回任何内容。",
                ),
                &retry_action(locale),
            ));
        } else {
            let scope_count: usize = report.modules.iter().map(|m| m.blocks.len()).sum();
            let dep_count: usize = report
                .modules
                .iter()
                .flat_map(|m| m.blocks.iter())
                .map(|b| count_nodes(&b.roots))
                .sum();
            let mut seq = 0usize;
            let mut cards = String::new();
            for (mi, section) in report.modules.iter().enumerate() {
                cards.push_str(&module_html(mi, section, collapsed, &mut seq, locale));
            }
            if !report.messages.is_empty() {
                cards.push_str(&messages_html(&report.messages, collapsed, locale));
            }
            let mut summary = String::new();
            let (modules, scopes, deps) = (report.modules.len(), scope_count, dep_count);
            let module_label = if zh {
                format!("{modules} 个模块")
            } else if modules == 1 {
                "1 module".to_string()
            } else {
                format!("{modules} modules")
            };
            let scope_label = if zh {
                format!("{scopes} 个解析范围")
            } else if scopes == 1 {
                "1 scope".to_string()
            } else {
                format!("{scopes} scopes")
            };
            let dep_label = if zh {
                format!("{deps} 个依赖")
            } else if deps == 1 {
                "1 dependency".to_string()
            } else {
                format!("{deps} dependencies")
            };
            let _ = writeln!(
                summary,
                "<div class=\"summary\"><span class=\"badge tone-indigo\">{}</span><span class=\"badge tone-blue\">{}</span><span class=\"badge tone-cyan\">{}</span></div>",
                html_escape(&module_label),
                html_escape(&scope_label),
                html_escape(&dep_label)
            );
            content.push_str(&summary);
            content.push_str(&cards);
        }
    }

    format!(
        "<style>{}{}</style>{}\n<div class=\"app\">\n<header class=\"app-header\"><div class=\"brand\"><span class=\"app-icon tone-indigo\">{title_icon}</span><div class=\"title-block\"><div class=\"title-line\"><h1>{page_title}</h1><span class=\"badge tone-indigo\" data-scope=\"{scope_attr}\">{scope_badge}</span></div><div class=\"status-line\"><span class=\"status-pill {state_class}\" data-state=\"{state_attr}\"><span class=\"status-dot\"></span>{state_label}</span><span class=\"cmd mono\">{status_text}</span><span class=\"cmd mono refreshed-line\" data-refreshed data-source=\"{source_attr}\">{refreshed_prefix}{refreshed_text} &#183; {source_label}</span></div></div></div><div class=\"header-actions\">{back_btn}<button type=\"button\" class=\"icon-btn{spin_cls}\" data-action=\"refresh\"{disabled_attr} title=\"{refresh_title}\" aria-label=\"{refresh_title}\">{refresh_icon}</button></div></header>\n<main class=\"scroll deps\">{filter_bar}{content}</main>\n</div>\n<script>{script}</script>",
        viewui::BASE_CSS,
        DEPS_CSS,
        viewui::sprite(),
        title_icon = icon("tree"),
        scope_attr = html_escape(&scope_attr),
        scope_badge = html_escape(&scope_badge),
        state_class = state_class,
        state_attr = state_attr,
        state_label = html_escape(state_label),
        status_text = html_escape(&status_text),
        refresh_title = refresh_title,
        refresh_icon = icon("refresh"),
        back_btn = back_btn,
        spin_cls = spin_cls,
        disabled_attr = disabled_attr,
        source_attr = source_attr,
        source_label = html_escape(source_label),
        refreshed_prefix = html_escape(refreshed_prefix),
        refreshed_text = html_escape(&refreshed_text),
        filter_bar = filter_bar,
        script = DEPS_JS,
        page_title = html_escape(viewui::text(locale, "Kotlin Dependencies", "Kotlin 依赖")),
    )
}

fn build_view_with_locale(
    query: &DepQuery,
    snap: &DepSnapshot,
    collapsed: &HashSet<String>,
    locale: &str,
) -> View {
    View::new(Body::Html(build_page(query, snap, collapsed, locale)))
}

/// Loading 骨架屏附加样式（正文用；页头复用 `BASE_CSS` + `DEPS_CSS` 的
/// 类名，形态与 showview 的 loading 页一致）。
const LOADING_CSS: &str = r##"
.loading-panel{display:flex;flex-direction:column;align-items:center;gap:8px;padding:22px 14px}
.loading-title{font-weight:600;color:var(--v-strong)}
.loading-panel .muted{color:var(--v-muted);font-size:11.5px}
.spinner{width:18px;height:18px;border-radius:50%;border:2px solid var(--v-border);border-top-color:var(--v-accent);animation:dep-spin 1s linear infinite}
@keyframes dep-spin{to{transform:rotate(360deg)}}
.skeleton{display:flex;flex-direction:column;gap:6px;width:100%;max-width:420px;margin-top:6px}
.sk-row{height:10px;border-radius:4px;background:var(--v-hover)}
.sk-row.short{width:60%}
.status-pill.st-load{color:var(--v-accent)}
.status-pill.st-load .status-dot{background:var(--v-accent)}
@media (prefers-reduced-motion: reduce){.spinner{animation:none}}
"##;

/// Loading 骨架屏页（缓存未命中、CLI 后台加载时返回）：正式页的页头形态
/// 加 Refresh 按钮（走同一条 `DEPS_JS` refresh 消息通道，随时可点打断），
/// 正文为旋转图标加骨架动画（`prefers-reduced-motion` 降级）。
fn loading_view(query: &DepQuery, locale: &str) -> View {
    let (scope_badge, scope_attr) = match query {
        DepQuery::All => (
            viewui::text(locale, "All modules", "全部模块").to_owned(),
            "all".to_owned(),
        ),
        DepQuery::Module { id } => (format!("module: {id}"), format!("module:{id}")),
    };
    let refresh_title = html_escape(viewui::text(locale, "Refresh", "刷新"));
    let state_label = html_escape(viewui::text(locale, "Loading", "加载中"));
    let loading_title = html_escape(viewui::text(
        locale,
        "Loading dependency tree",
        "正在加载依赖树",
    ));
    let loading_hint = html_escape(viewui::text(
        locale,
        "kotlin show dependencies is running in the background; the view refreshes when done.",
        "kotlin show dependencies 正在后台运行，完成后自动刷新。",
    ));
    let scope = html_escape(&scope_badge);
    let cmd = html_escape(&query.status_text());
    let html = format!(
        "<style>{}{}{}</style>{}\n<div class=\"app\">\n<header class=\"app-header\"><div class=\"brand\"><span class=\"app-icon tone-indigo\">{title_icon}</span><div class=\"title-block\"><div class=\"title-line\"><h1>{page_title}</h1><span class=\"badge tone-indigo\" data-scope=\"{scope_attr}\">{scope}</span></div><div class=\"status-line\"><span class=\"status-pill st-load\" data-state=\"loading\"><span class=\"status-dot\"></span>{state_label}</span><span class=\"cmd mono\">{cmd}</span></div></div></div><div class=\"header-actions\"><button type=\"button\" class=\"icon-btn\" data-action=\"refresh\" title=\"{refresh_title}\" aria-label=\"{refresh_title}\">{refresh_icon}</button></div></header>\n<main class=\"scroll deps\"><div class=\"loading-panel\"><div class=\"spinner\" aria-hidden=\"true\"></div><div class=\"loading-title\">{loading_title}</div><div class=\"muted\">{loading_hint}</div><div class=\"skeleton\" aria-hidden=\"true\"><div class=\"sk-row\"></div><div class=\"sk-row short\"></div><div class=\"sk-row\"></div><div class=\"sk-row short\"></div></div></div></main>\n</div>\n<script>{script}</script>",
        viewui::BASE_CSS,
        DEPS_CSS,
        LOADING_CSS,
        viewui::sprite(),
        title_icon = icon("tree"),
        refresh_icon = icon("refresh"),
        script = DEPS_JS,
        page_title = html_escape(viewui::text(locale, "Kotlin Dependencies", "Kotlin 依赖")),
    );
    View::new(Body::Html(html))
}

/// 由查询与快照构造完整视图（HTML 页面；默认英文）。`render_view` 传入宿主
/// locale；此入口保留给测试与纯函数调用方。
#[allow(dead_code)]
pub fn build_view(query: &DepQuery, snap: &DepSnapshot, collapsed: &HashSet<String>) -> View {
    build_view_with_locale(query, snap, collapsed, "en")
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
            completed_at: None,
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

    fn row_of<'a>(html: &'a str, key: &str) -> &'a str {
        let marker = format!("data-key=\"{key}\"");
        html.lines()
            .find(|line| line.contains(&marker))
            .unwrap_or_else(|| panic!("missing row/line for {key}"))
    }

    fn line_containing<'a>(html: &'a str, needle: &str) -> &'a str {
        html.lines()
            .find(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("missing line containing {needle}"))
    }

    #[test]
    fn build_page_renders_module_scope_tree_and_keeps_raw_lines() {
        let snap = sample_snapshot();
        let html = build_page(&DepQuery::All, &snap, &HashSet::new(), "en");
        assert!(html.contains("Kotlin Dependencies"));
        assert!(html.contains("data-scope=\"all\""));
        assert!(html.contains("All modules"));
        assert!(html.contains("status-pill st-ok"));
        assert!(html.contains("kotlin show dependencies --all-modules"));
        assert!(html.contains("data-action=\"refresh\""));

        let module = row_of(&html, "module:0");
        assert!(module.contains("data-card=\"module:0\""));
        assert!(html.contains("class=\"mod-name mono\">app</span>"));
        assert!(
            line_containing(&html, "data-toggle=\"module:0\"").contains("aria-expanded=\"true\"")
        );
        assert!(html.contains("1 module"));
        assert!(html.contains("2 scopes"));

        let scope = row_of(&html, "scope:0:0");
        assert!(scope.contains("data-card=\"scope:0:0\""));
        assert!(scope.contains("data-label=\"main · COMPILE · [jvm]\""));
        assert!(scope.contains("block tone-blue"));
        assert!(html.contains("badge tone-teal\">main</span>"));
        assert!(html.contains("badge tone-blue\">COMPILE</span>"));
        assert!(
            html.contains(&format!(
                "<span class=\"chip tone-blue\">{}jvm</span>",
                icon("java")
            )),
            "jvm chip carries the java glyph"
        );
        assert!(
            line_containing(&html, "data-toggle=\"scope:0:0\"").contains("aria-expanded=\"true\"")
        );
        let scope2 = row_of(&html, "scope:0:1");
        assert!(scope2.contains("block tone-green"));
        assert!(html.contains("badge tone-green\">RUNTIME</span>"));

        // Flat tree rows: keys keep the old pre-order dep:<seq> sequence.
        let local = row_of(&html, "dep:0");
        assert!(local.contains("data-parent=\"scope:0:0\""));
        assert!(local.contains("data-depth=\"0\""));
        assert!(local.contains("mod-ref"));
        assert!(local.contains("Module") && local.contains("lib"));
        assert!(local.contains("i-module"));
        assert!(local.contains("twisty leaf"));

        let core = row_of(&html, "dep:1");
        assert!(core.contains("data-parent=\"scope:0:0\""));
        assert!(core.contains("data-depth=\"0\""));
        assert!(core.contains("data-node-toggle"));
        assert!(core.contains("i-library"));
        let middle = row_of(&html, "dep:2");
        assert!(middle.contains("data-parent=\"dep:1\""));
        assert!(middle.contains("data-depth=\"1\""));
        assert!(middle.contains("has-rail"));
        assert!(middle.contains("data-node-toggle"));
        let annotations = row_of(&html, "dep:3");
        assert!(annotations.contains("data-parent=\"dep:2\""));
        assert!(annotations.contains("data-depth=\"2\""));
        assert!(annotations.contains("i-library"));
        assert!(annotations.contains("org.jetbrains:annotations"));
        assert!(annotations.contains("<span class=\"ver mono\">:23.0.0</span>"));
        assert!(annotations.contains("twisty leaf"), "leaf has no toggle");

        // Raw lines inside blocks/sections stay visible as raw rows.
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
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &raw_snap, &HashSet::new(), "en");
        let raw = row_of(&html, "raw:0:0:0");
        assert!(raw.contains("trow raw"));
        assert!(raw.contains("unparsed inside block"));
        assert!(raw.contains("raw-tag"));
    }

    #[test]
    fn build_page_shows_empty_cancelled_and_error_states() {
        let empty = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "Dependencies of module app:\n\nModule app\n│ - main\n│ - scope = COMPILE\n"
                .to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &empty, &HashSet::new(), "en");
        assert!(html.contains("scope:0:0:none"));
        assert!(html.contains("No dependencies"));
        assert!(
            !html.contains("data-toggle=\"scope:0:0\""),
            "empty scope has no twisty"
        );

        let no_output = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "   \n".to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &no_output, &HashSet::new(), "en");
        assert!(html.contains("No dependency output"));
        assert!(html.contains("status-pill st-ok"));
        assert!(html.contains("data-action=\"refresh\""));
        assert!(html.contains("Retry"));

        let failed = DepSnapshot {
            query: DepQuery::All,
            ok: false,
            stdout: String::new(),
            stderr: "ERROR: Couldn't find module(s) named: nope\nAvailable modules: - app\n"
                .to_string(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &failed, &HashSet::new(), "en");
        assert!(html.contains("status-pill st-error"));
        assert!(html.contains("data-state=\"error\""));
        assert!(html.contains("kotlin show dependencies failed or timed out"));
        assert!(html.contains("kotlin show dependencies failed"));
        assert!(html.contains("ERROR: Couldn&#39;t find module(s) named: nope"));
        assert!(html.contains("Available modules: - app"));
        assert!(html.contains("<pre class=\"stderr mono\">"));
        assert!(html.contains("Retry"));
        // Chinese locale twin.
        let zh = build_page(&DepQuery::All, &failed, &HashSet::new(), "zh-CN");
        assert!(zh.contains("kotlin show dependencies 失败或超时"));
        assert!(zh.contains("失败"));
        assert!(zh.contains("重试"));

        let cancelled = DepSnapshot {
            query: DepQuery::All,
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            error: None,
            cancelled: true,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &cancelled, &HashSet::new(), "en");
        assert!(html.contains("status-pill st-warn"));
        assert!(html.contains("data-state=\"cancelled\""));
        assert!(html.contains("Dependency tree load cancelled"));
        assert!(html.contains("Retry"));
    }

    #[test]
    fn collapsed_keys_hide_scope_and_node_children_but_keep_dom() {
        let snap = sample_snapshot();
        let mut collapsed = HashSet::new();
        collapsed.insert("scope:0:0".to_string());
        let html = build_page(&DepQuery::All, &snap, &collapsed, "en");
        let scope_btn = line_containing(&html, "data-toggle=\"scope:0:0\"");
        assert!(scope_btn.contains("aria-expanded=\"false\""), "{scope_btn}");
        assert!(html.contains("<div class=\"block-body\" data-card-body hidden>"));
        assert!(row_of(&html, "dep:1").contains("data-parent=\"scope:0:0\""));
        // Expanding the sibling scope is unaffected.
        assert!(
            line_containing(&html, "data-toggle=\"scope:0:1\"").contains("aria-expanded=\"true\"")
        );

        // A collapsed dependency node hides its descendants.
        let mut collapsed = HashSet::new();
        collapsed.insert("dep:1".to_string());
        let html = build_page(&DepQuery::All, &snap, &collapsed, "en");
        let core = row_of(&html, "dep:1");
        assert!(core.contains("data-collapsed=\"1\""), "{core}");
        assert!(core.contains("aria-expanded=\"false\""));
        assert!(row_of(&html, "dep:2").contains("is-hidden"), "child hidden");
        assert!(
            row_of(&html, "dep:3").contains("is-hidden"),
            "grandchild hidden"
        );
        assert!(
            !row_of(&html, "dep:0").contains("is-hidden"),
            "unrelated root stays visible"
        );
        assert!(
            row_of(&html, "dep:2").contains("data-parent=\"dep:1\""),
            "flat rows keep parent links for JS visibility"
        );
    }

    #[test]
    fn flat_style_has_no_pills_gradients_pink_or_oversized_radii() {
        assert_eq!(platform_tone("ios"), "indigo");
        assert_eq!(platform_tone("macosX64"), "indigo");
        let html = build_page(&DepQuery::All, &sample_snapshot(), &HashSet::new(), "en");
        assert!(!html.contains("linear-gradient"), "gradients are banned");
        assert!(!html.contains("999px"), "pill radii are banned");
        assert!(
            !html.contains("border-radius:50%"),
            "percent radii are banned"
        );
        assert!(!html.contains("tone-pink"), "pink is banned");
        assert!(!html.contains("var(--tone-soft"), "no tinted soft blocks");
        assert!(!html.contains("var(--tone-ink"), "no tinted soft ink");
        assert!(!html.contains("inset"), "no inset highlight shadows");
        assert!(
            !html.contains("box-shadow:") || html.contains("box-shadow:0 1px 2px rgba(0,0,0,.10)")
        );
        for (i, _) in html.match_indices("border-radius:") {
            let rest = &html[i + "border-radius:".len()..];
            let value = rest.split([';', '}', ' ']).next().unwrap_or("");
            let px = value
                .strip_suffix("px")
                .unwrap_or_else(|| panic!("non-px radius {value}"));
            let n: u32 = px.parse().unwrap_or_else(|_| panic!("bad radius {value}"));
            assert!(n <= 6, "radius {value} is too round");
        }
        // Error/cancel states keep semantic coloring on the left rule/icon.
        assert!(
            html.contains(".state-card.tone-error{border-left-color:var(--v-danger)}")
                || html.contains("border-left-color:var(--v-danger)")
        );
    }

    #[test]
    fn build_view_renders_html_page_without_native_toolbar() {
        let snap = sample_snapshot();
        let view = build_view(&DepQuery::All, &snap, &HashSet::new());
        assert!(view.toolbar.is_empty(), "refresh lives inside the page");
        assert!(view.status.is_none(), "status pill lives inside the page");
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Dependencies"));
        assert!(html.contains("data-action=\"refresh\""));
        assert!(html.contains("data-scope=\"all\""));
        assert!(html.contains("kotlin show dependencies --all-modules"));
        assert!(html.contains("status-pill st-ok"));

        let failed = DepSnapshot {
            query: DepQuery::Module { id: "app".into() },
            ok: false,
            stdout: String::new(),
            stderr: "boom".into(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let view = build_view(
            &DepQuery::Module { id: "app".into() },
            &failed,
            &HashSet::new(),
        );
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("data-scope=\"module:app\""));
        assert!(html.contains("module: app"));
        assert!(html.contains("kotlin show dependencies failed"));
        assert!(html.contains("st-error"));
    }

    #[test]
    fn html_escapes_malicious_cli_output_and_modules() {
        let evil = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "\
Dependencies of module <script>alert(\"x\")</script>&:

Module <script>alert(\"x\")</script>&
│ - main
│ - scope = COMPILE
│ - platforms = [jvm]
╰─── <b>dep&\"</b>
"
            .to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &evil, &HashSet::new(), "en");
        assert!(!html.contains("<script>alert"), "module name leaked raw");
        assert!(!html.contains("<b>dep"), "dependency label leaked raw");
        assert!(
            html.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;&amp;"),
            "module name not escaped"
        );
        assert!(
            html.contains("&lt;b&gt;dep&amp;&quot;&lt;/b&gt;"),
            "dependency label not escaped"
        );

        let bad_error = DepSnapshot {
            query: DepQuery::All,
            ok: false,
            stdout: String::new(),
            stderr: "<script>bad&</script> \"quoted\"\nsecond <line>&".to_string(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &bad_error, &HashSet::new(), "en");
        assert!(!html.contains("<script>bad"), "stderr leaked raw");
        assert!(html.contains("&lt;script&gt;bad&amp;&lt;/script&gt; &quot;quoted&quot;"));
        assert!(html.contains("second &lt;line&gt;&amp;"));
        // Raw unparsed lines inside a block are escaped too.
        let evil_raw = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "Dependencies of module app:\n\nModule app\n│ - main\n<script>raw&</script>\n"
                .to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &evil_raw, &HashSet::new(), "en");
        assert!(!html.contains("<script>raw"), "raw line leaked");
        assert!(html.contains("&lt;script&gt;raw&amp;&lt;/script&gt;"));
        // Unparsed preamble messages are escaped as well.
        let evil_msg = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout: "warning <svg onload=1> & stuff\n".to_string(),
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &evil_msg, &HashSet::new(), "en");
        assert!(!html.contains("<svg onload=1>"));
        assert!(html.contains("warning &lt;svg onload=1&gt; &amp; stuff"));
    }

    #[test]
    fn large_dependency_output_renders_flat_html_in_reasonable_size() {
        use std::fmt::Write as _;
        // ~1 MB CLI output, thousands of nodes across several modules.
        let modules = 8usize;
        let rows_per_module = 1400usize;
        let mut stdout = String::new();
        for m in 0..modules {
            let _ = writeln!(
                stdout,
                "Dependencies of module module-{m}:\n\nModule module-{m}\n│ - main\n│ - scope = COMPILE\n│ - platforms = [jvm]"
            );
            for i in 0..rows_per_module {
                let _ = writeln!(
                    stdout,
                    "├─── app:main:org.example.very-long-group-name:library-artifact-{i:04}:1.2.{i}"
                );
            }
        }
        assert!(stdout.len() > 800_000, "sample size: {}", stdout.len());
        let snap = DepSnapshot {
            query: DepQuery::All,
            ok: true,
            stdout,
            stderr: String::new(),
            error: None,
            cancelled: false,
            completed_at: None,
        };
        let html = build_page(&DepQuery::All, &snap, &HashSet::new(), "en");
        let total = modules * rows_per_module;
        assert!(html.contains(&format!("{total} dependencies")));
        let last = total - 1;
        assert!(
            html.contains(&format!("data-key=\"dep:{last}\"")),
            "last node rendered"
        );
        assert!(html.contains("data-depth=\"0\""));
        assert!(
            html.len() > 1_000_000 && html.len() < 30_000_000,
            "html length {} out of reasonable bounds",
            html.len()
        );
        // Every tree row is a flat single-line div; no per-node <details>.
        assert!(!html.contains("<details"));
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

    /// 模拟宿主定时器触发：走 lib.rs `handle_events` 接线（与真机
    /// `Event::Timer` 分发同路径）。
    fn fire_dep_load_timer(m: &mut crate::Main, mock: &openidea_plugin::mock::MockHost) {
        m.handle_events(
            &[openidea_plugin::Event::Timer(DEP_LOAD_TIMER_ID.to_string())],
            &mock.invocation(),
        );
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
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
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
        // 缓存未命中：**不跑 CLI**，返回 Loading 骨架屏并调度定时器。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("st-load"));
        assert!(html.contains("spinner"));
        assert!(html.contains("data-action=\"refresh\""));
        assert_eq!(calls.borrow().clone(), 0);
        assert_eq!(
            mock.timers().get(DEP_LOAD_TIMER_ID),
            Some(&DEP_LOAD_DELAY_MS)
        );
        // loading 期间重复拉取幂等返回骨架屏（不重复调度、不跑 CLI）。
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(calls.borrow().clone(), 0);
        // 定时器触发（lib.rs Event::Timer 接线）：后台跑 CLI、写缓存、
        // refresh_view；之后渲染返回真实树。
        fire_dep_load_timer(&mut m, &mock);
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Dependencies"));
        assert!(html.contains("class=\"mod-name mono\">app</span>"));
        assert!(html.contains("Module") && html.contains(">lib</span>"));
        assert!(html.contains("data-action=\"refresh\""));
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
        fire_dep_load_timer(&mut m, &mock);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(calls.borrow().clone(), 2);

        // Page message refresh does the same (clears cache + asks host to re-render).
        m.handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"type":"refresh"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_dep_load_timer(&mut m, &mock);
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(calls.borrow().clone(), 3);
    }

    #[test]
    fn render_single_module_query_passes_minus_m_module_id() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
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
        fire_dep_load_timer(&mut m, &mock);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].args, vec!["show", "dependencies", "-m", "lib"]);
    }

    #[test]
    fn warmup_load_for_does_not_double_run_while_timer_pending() {
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        reset_loading_for_tests();
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/doublefire");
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
        save_query("/p/doublefire", &DepQuery::All);
        // render：骨架屏 + loading 标记 + 定时器（零 CLI）。
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        assert_eq!(*calls.borrow(), 0);
        // warmup 路径（定时器未触发的窗口内）：标记在飞 → 跳过，不产生
        // 第二次 CLI。
        let project = mock.invocation().project().expect("project");
        assert!(
            !load_for(&project, "/p/doublefire"),
            "in-flight marker must skip the warmup run"
        );
        assert_eq!(*calls.borrow(), 0);
        // 定时器触发：整个窗口内恰好一次 CLI。
        fire_dep_load_timer(&mut m, &mock);
        assert_eq!(*calls.borrow(), 1);
    }

    #[test]
    fn load_for_runs_cli_then_render_hits_cache() {
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        reset_loading_for_tests();
        use openidea_plugin::views::Views;
        let mock = view_mock("/p/directload");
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
        // warmup 路径直接加载：跑一次 CLI、写缓存、清标记。
        let project = mock.invocation().project().expect("project");
        assert!(load_for(&project, "/p/directload"));
        assert_eq!(*calls.borrow(), 1);
        // 之后渲染命中缓存：完整页面、零新增 CLI、零调度。
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Dependencies"));
        assert!(!html.contains("st-load"));
        assert_eq!(*calls.borrow(), 1);
        assert!(!mock.timers().contains_key(DEP_LOAD_TIMER_ID));
    }

    #[test]
    fn render_failure_and_cancel_are_visible_with_notifications() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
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
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(
            html.contains("st-load"),
            "cache miss renders the skeleton first"
        );
        fire_dep_load_timer(&mut m, &mock);
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("status-pill st-error"));
        assert!(html.contains("kotlin show dependencies failed or timed out"));
        assert!(html.contains("Available modules: - app"));
        assert!(html.contains("Retry"));
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Error);
        assert!(
            notes[0].body.contains("failed or timed out") || notes[0].body.contains("失败或超时"),
            "{}",
            notes[0].body
        );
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
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(
            html.contains("st-load"),
            "cache miss renders the skeleton first"
        );
        fire_dep_load_timer(&mut m2, &cancel_mock);
        let view = m2.render(VIEW_ID, None, &cancel_mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(html.contains("status-pill st-warn"));
        assert!(html.contains("Dependency tree load cancelled"));
        assert!(html.contains("Retry"));
        let notes = cancel_mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Info);
        assert!(
            notes[0].body.contains("cancelled") || notes[0].body.contains("取消"),
            "{}",
            notes[0].body
        );
    }

    #[test]
    fn collapse_expand_roundtrip_through_storage_and_refresh() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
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
        fire_dep_load_timer(&mut m, &mock);
        m.handle(
            VIEW_ID,
            ViewEvent::Collapse("scope:0:0".to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(collapsed_keys("/p/collapse").contains("scope:0:0"));
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(
            line_containing(&html, "data-toggle=\"scope:0:0\"").contains("aria-expanded=\"false\"")
        );
        assert!(html.contains("<div class=\"block-body\" data-card-body hidden>"));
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
    fn message_toggle_persists_collapsed_state_without_refresh_and_ignores_bad_json() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        let mock = view_mock("/p/msgtoggle");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();
        let _ = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        fire_dep_load_timer(&mut m, &mock);
        m.handle(
            VIEW_ID,
            ViewEvent::Message(
                r#"{"type":"toggle","key":"scope:0:0","expanded":false}"#.to_string(),
            ),
            &mock.invocation(),
        )
        .unwrap();
        assert!(collapsed_keys("/p/msgtoggle").contains("scope:0:0"));
        let refreshed_before = mock.refreshed_views().len();
        assert!(refreshed_before > 0, "background load refreshed once");
        assert!(
            mock.refreshed_views().len() == refreshed_before,
            "page toggle must not trigger a full redraw"
        );
        let view = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match view.body {
            Body::Html(html) => html,
            other => panic!("expected html, got {other:?}"),
        };
        assert!(
            line_containing(&html, "data-toggle=\"scope:0:0\"").contains("aria-expanded=\"false\"")
        );
        // Missing expanded flag flips the stored state.
        m.handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"type":"toggle","key":"scope:0:0"}"#.to_string()),
            &mock.invocation(),
        )
        .unwrap();
        assert!(!collapsed_keys("/p/msgtoggle").contains("scope:0:0"));
        for bad in [
            "not json",
            "{}",
            r#"{"type":"unknown"}"#,
            r#"{"type":"toggle","key":42}"#,
        ] {
            m.handle(
                VIEW_ID,
                ViewEvent::Message(bad.to_string()),
                &mock.invocation(),
            )
            .unwrap();
        }
    }

    #[test]
    fn both_tabs_render_in_one_grouped_window_and_reveal_switches_tabs() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        let mock = view_mock("/p/tabs");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_string(),
                stderr: String::new(),
            })
        });
        let mut m = crate::Main::default();

        // Default tab: the module page, without running the CLI.
        let modules = m
            .render(crate::moduletree::VIEW_ID, None, &mock.invocation())
            .unwrap();
        let html = match modules.body {
            Body::Html(html) => html,
            other => panic!("expected module html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Modules"));
        assert!(html.contains("data-key=\"module:app\""));
        assert!(html.contains("data-key=\"module:lib\""));
        assert!(mock.process_runs().is_empty());

        // The command reveals the dependency-tree tab of the same tool window.
        m.run_command(COMMAND_ID, &mock.invocation(), Some("module:app"))
            .unwrap();
        assert_eq!(mock.revealed_views(), vec![VIEW_ID.to_string()]);
        let deps = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match deps.body {
            Body::Html(html) => html,
            other => panic!("expected dependency html, got {other:?}"),
        };
        assert!(
            html.contains("st-load"),
            "cache miss renders the skeleton first"
        );
        fire_dep_load_timer(&mut m, &mock);
        let deps = m.render(VIEW_ID, None, &mock.invocation()).unwrap();
        let html = match deps.body {
            Body::Html(html) => html,
            other => panic!("expected dependency html, got {other:?}"),
        };
        assert!(html.contains("Kotlin Dependencies"));
        assert!(html.contains("class=\"mod-name mono\">app</span>"));
        assert!(html.contains("Module") && html.contains(">lib</span>"));
        assert!(html.contains("data-scope=\"module:app\""));

        // Switching back to the Kotlin Modules tab still renders the module
        // page (both view ids stay live in the one grouped tool window).
        let modules_again = m
            .render(crate::moduletree::VIEW_ID, None, &mock.invocation())
            .unwrap();
        match modules_again.body {
            Body::Html(html) => {
                assert!(html.contains("Kotlin Modules"));
                assert!(html.contains("data-key=\"module:app\""));
            }
            other => panic!("expected module html, got {other:?}"),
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
    #[test]
    fn old_snapshot_without_completed_at_deserializes() {
        let json = "{\"query\":{\"mode\":\"all\"},\"ok\":true,\"stdout\":\"\",\"stderr\":\"\",\"error\":null,\"cancelled\":false}";
        let snap: DepSnapshot = serde_json::from_str(json).expect("legacy snapshot loads");
        assert_eq!(snap.completed_at, None);
        let mut fresh = sample_snapshot();
        fresh.completed_at = Some(1_700_000_000);
        let json = serde_json::to_string(&fresh).unwrap();
        assert!(json.contains("completed_at"));
    }

    #[test]
    fn filter_box_and_empty_state_render_with_js_hooks() {
        let html = build_page(&DepQuery::All, &sample_snapshot(), &HashSet::new(), "en");
        assert!(html.contains("data-filter-input"));
        assert!(html.contains("id=\"dep-filter\""));
        assert!(html.contains("data-filter-empty hidden"));
        assert!(html.contains("data-action=\"clear-filter\""));
        assert!(html.contains("applyFilter"));
        assert!(html.contains("is-filtered"));
        let zh = build_page(&DepQuery::All, &sample_snapshot(), &HashSet::new(), "zh-CN");
        assert!(zh.contains("过滤依赖"));
        assert!(zh.contains("没有匹配过滤条件的依赖。"));
        assert!(zh.contains("清空过滤"));
    }

    #[test]
    fn refresh_renders_disabled_with_spinner_only_while_loading() {
        let snap = sample_snapshot();
        let idle = build_page_ex(&DepQuery::All, &snap, &HashSet::new(), "en", false, false);
        let busy = build_page_ex(&DepQuery::All, &snap, &HashSet::new(), "en", true, false);
        assert!(
            busy.contains("data-action=\"refresh\" disabled"),
            "loading disables the refresh button"
        );
        assert!(busy.contains("icon-btn spinning"));
        assert!(
            !idle.contains("data-action=\"refresh\" disabled"),
            "idle refresh button is enabled"
        );
    }

    #[test]
    fn refreshed_line_shows_timestamp_and_source() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let mut snap = sample_snapshot();
        snap.completed_at = Some(now - 90);
        let html = build_page_ex(&DepQuery::All, &snap, &HashSet::new(), "en", false, false);
        assert!(html.contains("data-source=\"cached\""));
        assert!(html.contains("min ago"), "relative time in en: {html}");
        let zh = build_page_ex(
            &DepQuery::All,
            &snap,
            &HashSet::new(),
            "zh-CN",
            false,
            false,
        );
        assert!(zh.contains("分钟前"), "relative time in zh");
        assert!(zh.contains("缓存"));

        let live = build_page_ex(&DepQuery::All, &snap, &HashSet::new(), "en", false, true);
        assert!(live.contains("data-source=\"live\""));

        // 旧快照（无时间戳）显示未知，来源仍标注。
        let mut legacy = sample_snapshot();
        legacy.completed_at = None;
        let html = build_page_ex(&DepQuery::All, &legacy, &HashSet::new(), "en", false, false);
        assert!(html.contains("unknown"));
        assert!(html.contains("data-source=\"cached\""));
    }

    #[test]
    fn back_to_all_modules_button_only_for_module_query() {
        let snap = sample_snapshot();
        let module = build_page_ex(
            &DepQuery::Module { id: "app".into() },
            &snap,
            &HashSet::new(),
            "en",
            false,
            false,
        );
        assert!(module.contains("data-action=\"back-all\""));
        assert!(module.contains("All modules"));
        let all = build_page_ex(&DepQuery::All, &snap, &HashSet::new(), "en", false, false);
        assert!(!all.contains("data-action=\"back-all\""));
    }

    #[test]
    fn page_titles_are_localized() {
        let mut snap = sample_snapshot();
        snap.stdout = "stray warning line\n".to_owned();
        let zh = build_page(&DepQuery::All, &snap, &HashSet::new(), "zh-CN");
        assert!(zh.contains("Kotlin 依赖"));
        assert!(zh.contains("消息"));
        let en = build_page(&DepQuery::All, &snap, &HashSet::new(), "en");
        assert!(en.contains("Kotlin Dependencies"));
        assert!(en.contains("Messages"));
    }

    #[test]
    fn back_all_message_resets_query_and_reruns() {
        use openidea_plugin::views::Views;
        let _loading_guard = crate::warmup::test_lock().lock().unwrap();
        let mock = view_mock("/p/backall");
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: SAMPLE_OUTPUT.to_owned(),
                stderr: String::new(),
            })
        });
        save_query("/p/backall", &DepQuery::Module { id: "lib".into() });
        let mut m = crate::Main::default();
        m.handle(
            VIEW_ID,
            ViewEvent::Message(r#"{"type":"back-all"}"#.to_owned()),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(load_query("/p/backall"), DepQuery::All);
        assert!(mock.refreshed_views().contains(&VIEW_ID.to_owned()));
    }
}
