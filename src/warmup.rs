//! 右侧 Kotlin Toolchain 工具窗后台预热（window-focused / editor-focused 触发）。
//!
//! 工具窗三个页签里 kotlin-modules 的渲染是纯本地文件读取（毫秒级），无需
//! 预计算；真正的预热目标只有两个 CLI 缓存：
//! - Dependencies 页签：`kotlin show dependencies`（depview 记忆查询）；
//! - Show 页签：记忆的当前报表（showview 当前页签的 `kotlin show <子命令>`）。
//!
//! 触发事件（plugin.toml activation 声明 + activate 订阅）：
//! - `window-focused`（API 1.26）：窗口聚焦/打开/切工程时派发，订阅时宿主
//!   对当前窗口补发一次；到达插件时是 `Event::Other { kind: "window-focused" }`。
//! - `editor-focused`（已有全局订阅）：聚焦配置文件时同样触发预热。
//!
//! 并发与去重纪律：
//! - 每工程去抖：per-root 待办集合 + 单一 `WARMUP_TIMER_ID` 去抖定时器
//!   （`host::schedule` 同 id 重臂，与 lib.rs FileSaved 去抖同模式）；
//! - 单飞：某 (root, view) 已在跑（`INFLIGHT`）时新请求直接忽略；
//! - 开关：Settings 两个独立布尔（见仓库 settings.schema.json / plugin.toml
//!   `[contributes.settings]`），各自独立生效：预热请求携带来源
//!   （`Source::Warmup` 受开关①管、`Source::Rerun` 受开关②管），run 时
//!   按来源做 check-at-step：调度前（`request_view`）与跑 CLI 前（`run`
//!   每项）各查一次对应开关；`settings-changed` 事件（activate 已订阅）
//!   额外清空已调度未执行的待办（在飞的一次 CLI 无法中途取消，跑完即止）。
//!
//! 「已打开页签」代理（保存后自动重跑用）：宿主只在显示某页签时拉取
//! `render_view`，因此 lib.rs 渲染分派处记录 per (root, view) 的拉取事实
//! （`note_render`，内存即可）。「已打开」语义 = 本会话内该页签被渲染过
//! 至少一次；页签此后被关掉时宿主对 refresh_view 的重拉会忽略，代价只是
//! 多跑一次后台 CLI，可接受。

use std::collections::BTreeSet;
use std::sync::{Mutex, OnceLock};

use openidea_plugin::{Project, host};

use crate::{depview, showview};

/// 预热去抖定时器 id（`Event::Timer` 分派在 lib.rs handle_events）。
pub const WARMUP_TIMER_ID: &str = "kt-panel-warmup";
/// 配置保存后自动重跑的去抖定时器 id。
pub const RERUN_TIMER_ID: &str = "kt-panel-rerun";
/// 预热去抖延迟（宿主 `events.schedule` 最小 250ms）。
const WARMUP_DELAY_MS: u32 = 250;
/// 配置保存后自动重跑的去抖（与 STRUCT_SAVE_DEBOUNCE_MS 同为 2 秒）。
const RERUN_DEBOUNCE_MS: u32 = 2000;

/// Settings 键（plugin.toml `[contributes.settings]` / settings.schema.json；
/// 未存储时 `host::setting_bool` 返回 schema 默认值 true，mock 无默认时
/// `None` → 同样按开启处理）。
const SETTING_WARMUP: &str = "warmupOnProjectOpen";
const SETTING_RERUN: &str = "rerunAfterConfigSave";

fn norm_root(p: &str) -> String {
    let mut s = p.replace(char::from(0x5C), "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// Settings ①「打开工程时后台预热」。
fn warmup_enabled() -> bool {
    host::setting_bool(SETTING_WARMUP).unwrap_or(true)
}

/// Settings ②「配置保存后自动重跑」。
fn rerun_enabled() -> bool {
    host::setting_bool(SETTING_RERUN).unwrap_or(true)
}

/// 预热请求来源：Warmup 受开关①「打开工程时后台预热」管（window-focused /
/// editor-focused 触发）；Rerun 受开关②「配置保存后自动重跑」管。两个开关
/// 各自独立（settings.schema.json 的语义承诺），请求必须携带来源，run 时
/// 才能按对应开关做 check-at-step。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Source {
    Warmup,
    Rerun,
}

fn enabled_for(source: Source) -> bool {
    match source {
        Source::Warmup => warmup_enabled(),
        Source::Rerun => rerun_enabled(),
    }
}

/// 待预热集合：(root, view id, 来源)。view id 即预热种类（depview / showview）。
type PendingItem = (String, &'static str, Source);

fn pending() -> &'static Mutex<BTreeSet<PendingItem>> {
    static PENDING: OnceLock<Mutex<BTreeSet<PendingItem>>> = OnceLock::new();
    PENDING.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// 单飞守卫：正在跑 CLI 的 (root, view)。
fn inflight() -> &'static Mutex<BTreeSet<(String, &'static str)>> {
    static INFLIGHT: OnceLock<Mutex<BTreeSet<(String, &'static str)>>> = OnceLock::new();
    INFLIGHT.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// 「已打开页签」代理：(root, view id) 曾被宿主 render 拉取过（见模块注释）。
fn opened() -> &'static Mutex<BTreeSet<(String, String)>> {
    static OPENED: OnceLock<Mutex<BTreeSet<(String, String)>>> = OnceLock::new();
    OPENED.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// 待自动重跑的工程根（2 秒去抖窗口内累积）。
fn rerun_pending() -> &'static Mutex<BTreeSet<String>> {
    static RERUN: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    RERUN.get_or_init(|| Mutex::new(BTreeSet::new()))
}

/// lib.rs 渲染分派处调用：宿主拉取了某 (root, view) 的渲染 = 该页签已打开。
pub fn note_render(view_id: &str, root: &str) {
    opened()
        .lock()
        .expect("warmup opened lock")
        .insert((norm_root(root), view_id.to_owned()));
}

/// 预热请求：per-root 去抖（单一定时器重臂）+ 单飞去重。走开关①（预热
/// 来源），开关①关闭时零动作；自动重跑走 [`request_view`] 的 Rerun 来源。
pub fn request_roots(roots: &[String]) {
    for root in roots {
        for view in [depview::VIEW_ID, showview::VIEW_ID] {
            request_view(root, view, Source::Warmup);
        }
    }
}

/// 单 (root, view) 请求，按 `source` 受对应开关管（两个开关独立）。
pub fn request_view(root: &str, view: &'static str, source: Source) {
    if !enabled_for(source) {
        return;
    }
    let root = norm_root(root);
    let armed = {
        let mut pend = pending().lock().expect("warmup pending lock");
        let inflight = inflight().lock().expect("warmup inflight lock");
        let key = (root.clone(), view);
        // 待办按来源分条目（同 (root,view) 的 Warmup/Rerun 各自受各自开关
        // 管）；run 时 inflight 单飞保证同 (root,view) 只跑一次 CLI。
        !inflight.contains(&key) && pend.insert((root, view, source))
    };
    if !armed {
        return;
    }
    if let Err(e) = host::schedule(WARMUP_TIMER_ID, WARMUP_DELAY_MS) {
        pending().lock().expect("warmup pending lock").clear();
        eprintln!("[kc-warmup] schedule {WARMUP_TIMER_ID} failed: {e}");
    }
}

/// 事件里拿不到工程上下文时按路径反查所属工程根（editor-focused 用）。
pub fn request_for_path(path: &str) {
    let path = path.replace(char::from(0x5C), "/");
    for project in host::projects().unwrap_or_default() {
        let Ok(r) = project.root() else { continue };
        let root = norm_root(&r);
        if path.starts_with(&format!("{root}/")) {
            request_roots(std::slice::from_ref(&root));
            return;
        }
    }
}

/// `settings-changed` 事件分支：清空已调度未执行的**预热**待办（开关①
/// 管辖的项）。Rerun 待办不清——它由开关②管辖，用户改任意设置不应丢弃
/// 一次已去抖的自动重跑。在飞的一次 CLI 无法中途取消（check-at-step 只能
/// 挡住尚未开跑的项），跑完即止。
pub fn on_settings_changed() {
    pending()
        .lock()
        .expect("warmup pending lock")
        .retain(|(_, _, source)| *source != Source::Warmup);
}

/// 去抖定时器回调（lib.rs `Event::Timer(WARMUP_TIMER_ID)`）：跑全部待预热
/// 项。每项跑 CLI 前再查一次开关（check-at-step，见模块注释）；begin_task
/// 可取消，取消时剩余项留在队列外（本次放弃，下次触发重新预热）。
pub fn run() {
    let items: Vec<PendingItem> = {
        let mut pend = pending().lock().expect("warmup pending lock");
        let items: Vec<PendingItem> = pend.iter().cloned().collect();
        pend.clear();
        items
    };
    if items.is_empty() {
        return;
    }
    let task = host::begin_task("Kotlin Toolchain: warming up tool-window panels", true);
    for (root, view, source) in items {
        if task.is_cancelled() {
            break;
        }
        // check-at-step：按请求来源查对应开关（两个开关独立，见 Source）。
        if !enabled_for(source) {
            continue;
        }
        let key = (root.clone(), view);
        if !inflight()
            .lock()
            .expect("warmup inflight lock")
            .insert(key.clone())
        {
            continue;
        }
        let loaded = project_for_root(&root)
            .map(|project| match view {
                depview::VIEW_ID => depview::load_for(&project, &root),
                _ => showview::load_for(&project, &root),
            })
            .unwrap_or(false);
        inflight()
            .lock()
            .expect("warmup inflight lock")
            .remove(&key);
        if loaded {
            // 预热完成后重拉视图：页签已打开则立刻换出 Loading/旧内容；
            // 未打开时宿主忽略（无副作用）。
            host::refresh_view(view);
        }
    }
    task.report(1, Some(1), Some("done"));
}

/// 配置变化（FilesChanged 命中配置 / FileSaved 命中结构文件）后按开关②
/// 重臂 2 秒去抖；开关关闭时零动作（缓存失效仍由 lib.rs 原有逻辑完成）。
pub fn note_config_change(root: &str) {
    if !rerun_enabled() {
        return;
    }
    rerun_pending()
        .lock()
        .expect("warmup rerun lock")
        .insert(norm_root(root));
    if let Err(e) = host::schedule(RERUN_TIMER_ID, RERUN_DEBOUNCE_MS) {
        rerun_pending().lock().expect("warmup rerun lock").clear();
        eprintln!("[kc-warmup] schedule {RERUN_TIMER_ID} failed: {e}");
    }
}

/// 同 [`note_config_change`]，按事件路径反查所属工程根（FileSaved 用）。
pub fn note_config_change_for_path(path: &str) {
    let path = path.replace(char::from(0x5C), "/");
    for project in host::projects().unwrap_or_default() {
        let Ok(r) = project.root() else { continue };
        let root = norm_root(&r);
        if path.starts_with(&format!("{root}/")) {
            note_config_change(&root);
            return;
        }
    }
}

/// 去抖定时器回调（lib.rs `Event::Timer(RERUN_TIMER_ID)`）：开关②开启时，
/// 对每个待重跑工程根，仅对「已打开」（render 代理命中，见模块注释）的
/// Dependencies / Show 页签失效缓存并后台重跑（走预热同一管线）；未打开
/// 页签维持只失效缓存（lib.rs FilesChanged 原有逻辑）。modules 页签维持
/// 现状（纯本地读取，FilesChanged 已 refresh_view）。
pub fn rerun() {
    let roots: Vec<String> = {
        let mut pend = rerun_pending().lock().expect("warmup rerun lock");
        let roots: Vec<String> = pend.iter().cloned().collect();
        pend.clear();
        roots
    };
    if roots.is_empty() || !rerun_enabled() {
        return;
    }
    for root in &roots {
        let open = opened().lock().expect("warmup opened lock");
        let deps_open = open.contains(&(root.clone(), depview::VIEW_ID.to_string()));
        let show_open = open.contains(&(root.clone(), showview::VIEW_ID.to_string()));
        drop(open);
        if deps_open {
            depview::invalidate_cache(root);
            // 顺带清掉在飞的骨架屏加载标记，避免重跑被旧标记短路。
            depview::clear_loading_for_root(root);
            request_view(root, depview::VIEW_ID, Source::Rerun);
        }
        if show_open {
            showview::invalidate_cache(root);
            request_view(root, showview::VIEW_ID, Source::Rerun);
        }
    }
}

/// 按归一化根查找已打开工程（多工程窗口各查各的，不串数据）。
fn project_for_root(root: &str) -> Option<Project> {
    let wanted = norm_root(root);
    host::projects()
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.root().ok().as_deref().map(norm_root).as_deref() == Some(wanted.as_str()))
}

/// 测试串行锁（全局内存状态跨测试共享；与 projectstructure 同模式）。
#[cfg(test)]
pub(crate) fn test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// 测试辅助：清空全部内存状态（取锁后调用；生产路径不使用）。
#[cfg(test)]
pub(crate) fn reset_for_tests() {
    pending().lock().expect("warmup pending lock").clear();
    inflight().lock().expect("warmup inflight lock").clear();
    opened().lock().expect("warmup opened lock").clear();
    rerun_pending().lock().expect("warmup rerun lock").clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::{Event, FilesChanged, Plugin, ProcessOutput};

    fn warm_mock(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
        mock.set_project_root(Some(root));
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        mock.add_file(&format!("{root}/app/module.yaml"), "product: jvm/app\n");
        mock
    }

    fn focus_event() -> Event {
        Event::Other {
            kind: "window-focused".to_owned(),
            data: "{}".to_owned(),
        }
    }

    fn ok_process(mock: &openidea_plugin::mock::MockHost) {
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(ProcessOutput {
                status: Some(0),
                stdout: "ok".to_owned(),
                stderr: String::new(),
            })
        });
    }

    fn fire_timer(m: &mut crate::Main, mock: &openidea_plugin::mock::MockHost, id: &str) {
        m.handle_events(&[Event::Timer(id.to_owned())], &mock.invocation());
    }

    #[test]
    fn manifest_declares_settings_and_schema_keys() {
        let toml = include_str!("../plugin.toml");
        let block = toml
            .split("[contributes.settings]")
            .nth(1)
            .expect("plugin.toml declares [contributes.settings]");
        assert!(
            block.contains("schema = \"settings.schema.json\""),
            "{block}"
        );
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../settings.schema.json"))
                .expect("settings.schema.json parses");
        let props = schema.get("properties").expect("schema has properties");
        for key in [SETTING_WARMUP, SETTING_RERUN] {
            let prop = props.get(key).unwrap_or_else(|| panic!("schema key {key}"));
            assert_eq!(prop.get("type").and_then(|v| v.as_str()), Some("boolean"));
            assert_eq!(prop.get("default").and_then(|v| v.as_bool()), Some(true));
        }
        // 两个开关各自独立读取（键名与 warmup.rs 常量一致）。
        assert_ne!(SETTING_WARMUP, SETTING_RERUN);
    }

    #[test]
    fn warmup_setting_off_spawns_nothing() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/warmoff");
        mock.set_setting("warmupOnProjectOpen", "false");
        let mut m = crate::Main::default();
        m.handle_events(std::slice::from_ref(&focus_event()), &mock.invocation());
        assert!(
            mock.timers().is_empty(),
            "Settings ① off: no warmup timer at all"
        );
        assert!(mock.process_runs().is_empty());
    }

    #[test]
    fn window_focus_debounces_then_warms_both_panels_once() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/warm");
        ok_process(&mock);
        let mut m = crate::Main::default();

        // 去抖去重：连续三次 focus 只重臂同一个定时器，且在触发前零 CLI。
        m.handle_events(
            &[focus_event(), focus_event(), focus_event()],
            &mock.invocation(),
        );
        assert_eq!(mock.timers().get(WARMUP_TIMER_ID), Some(&WARMUP_DELAY_MS));
        assert!(
            mock.process_runs().is_empty(),
            "debounced until the timer fires"
        );

        // 定时器触发：Dependencies + 记忆 Show 页签各一次 CLI，完成后刷新两视图。
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 2, "deps + remembered show tab");
        assert!(
            runs.iter()
                .any(|r| r.args == ["show", "dependencies", "--all-modules"]),
            "{runs:?}"
        );
        assert!(
            runs.iter().any(|r| r.args == ["show", "modules"]),
            "{runs:?}"
        );
        assert!(
            mock.refreshed_views()
                .contains(&depview::VIEW_ID.to_string())
        );
        assert!(
            mock.refreshed_views()
                .contains(&showview::VIEW_ID.to_string())
        );

        // 再次聚焦：缓存全命中，去抖后触发也零新增 CLI（去重）。
        m.handle_events(std::slice::from_ref(&focus_event()), &mock.invocation());
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        assert_eq!(mock.process_runs().len(), 2, "warm panels hit the cache");
    }

    #[test]
    fn editor_focus_warms_the_owning_project() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/warmedit");
        ok_process(&mock);
        let mut m = crate::Main::default();
        let event = Event::EditorFocused(Some("/p/warmedit/module.yaml".to_owned()));
        m.handle_events(std::slice::from_ref(&event), &mock.invocation());
        assert_eq!(mock.timers().get(WARMUP_TIMER_ID), Some(&WARMUP_DELAY_MS));
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        assert_eq!(mock.process_runs().len(), 2);
    }

    #[test]
    fn settings_changed_cancels_scheduled_warmup() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/warmcancel");
        ok_process(&mock);
        let mut m = crate::Main::default();
        m.handle_events(std::slice::from_ref(&focus_event()), &mock.invocation());
        assert!(mock.timers().contains_key(WARMUP_TIMER_ID));
        let changed = Event::Other {
            kind: "settings-changed".to_owned(),
            data: "[]".to_owned(),
        };
        m.handle_events(std::slice::from_ref(&changed), &mock.invocation());
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        assert!(
            mock.process_runs().is_empty(),
            "settings-changed cancels the scheduled warmup"
        );
    }

    #[test]
    fn config_save_rerun_only_reloads_open_tabs() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/rerun");
        ok_process(&mock);
        let mut m = crate::Main::default();

        // 「已打开」代理：只有 Dependencies 页签被宿主渲染过（Show 未打开）。
        {
            use openidea_plugin::views::Views;
            let _ = m
                .render(depview::VIEW_ID, None, &mock.invocation())
                .unwrap();
        }

        let batch = FilesChanged {
            modified: vec!["/p/rerun/module.yaml".to_owned()],
            ..Default::default()
        };
        m.handle_events(&[Event::FilesChanged(batch)], &mock.invocation());
        assert_eq!(mock.timers().get(RERUN_TIMER_ID), Some(&RERUN_DEBOUNCE_MS));
        assert!(mock.process_runs().is_empty(), "rerun is debounced");

        fire_timer(&mut m, &mock, RERUN_TIMER_ID);
        // 只把已打开页签放进预热队列：fire 后仅 Dependencies 一次 CLI。
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1, "closed Show tab must not re-run its CLI");
        assert_eq!(runs[0].args, ["show", "dependencies", "--all-modules"]);
    }

    #[test]
    fn rerun_independent_of_warmup_switch() {
        // 开关①关 + 开关②开：focus 触发的预热零动作（见
        // warmup_setting_off_spawns_nothing），但保存配置后的自动重跑仍执行
        // ——两个开关各自独立，②不被①拦截。
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/reruniso");
        mock.set_setting("warmupOnProjectOpen", "false");
        ok_process(&mock);
        let mut m = crate::Main::default();
        {
            use openidea_plugin::views::Views;
            let _ = m
                .render(depview::VIEW_ID, None, &mock.invocation())
                .unwrap();
        }
        let batch = FilesChanged {
            modified: vec!["/p/reruniso/module.yaml".to_owned()],
            ..Default::default()
        };
        m.handle_events(&[Event::FilesChanged(batch)], &mock.invocation());
        assert_eq!(mock.timers().get(RERUN_TIMER_ID), Some(&RERUN_DEBOUNCE_MS));
        fire_timer(&mut m, &mock, RERUN_TIMER_ID);
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1, "rerun runs with switch 1 off");
        assert_eq!(runs[0].args, ["show", "dependencies", "--all-modules"]);

        // 反向：开关②关 + 开关①开 → focus 预热照常（既有测试覆盖正向，
        // 这里验证 rerun 开关只影响重跑路径，不拦截预热）。
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock2 = warm_mock("/p/reruniso2");
        mock2.set_setting("rerunAfterConfigSave", "false");
        ok_process(&mock2);
        let mut m2 = crate::Main::default();
        m2.handle_events(std::slice::from_ref(&focus_event()), &mock2.invocation());
        fire_timer(&mut m2, &mock2, WARMUP_TIMER_ID);
        assert_eq!(
            mock2.process_runs().len(),
            2,
            "warmup runs with switch 2 off"
        );
    }

    #[test]
    fn rerun_setting_off_keeps_cache_only() {
        let _guard = test_lock().lock().unwrap();
        reset_for_tests();
        crate::depview::reset_loading_for_tests();
        let mock = warm_mock("/p/rerunoff");
        mock.set_setting("rerunAfterConfigSave", "false");
        ok_process(&mock);
        let mut m = crate::Main::default();
        {
            use openidea_plugin::views::Views;
            let _ = m
                .render(depview::VIEW_ID, None, &mock.invocation())
                .unwrap();
        }
        let batch = FilesChanged {
            modified: vec!["/p/rerunoff/module.yaml".to_owned()],
            ..Default::default()
        };
        m.handle_events(&[Event::FilesChanged(batch)], &mock.invocation());
        assert!(
            !mock.timers().contains_key(RERUN_TIMER_ID),
            "Settings ② off: no rerun timer"
        );
        fire_timer(&mut m, &mock, RERUN_TIMER_ID);
        fire_timer(&mut m, &mock, WARMUP_TIMER_ID);
        assert!(mock.process_runs().is_empty());
    }
}
