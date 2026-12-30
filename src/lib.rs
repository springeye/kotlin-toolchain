//! Kotlin Toolchain: an OpenIDEA plugin that understands Kotlin Toolchain projects.

// Used by later tasks (run/test/show delegation); exercised by unit tests.
#[allow(dead_code)]
mod cli;

// project.yaml / module.yaml model + parsing; consumed by Tasks 3-7.
#[allow(dead_code)]
mod model;

// YAML completion + $catalog/$libs navigation (Task 3).
#[allow(dead_code)]
mod completion;

// module.yaml / project.yaml structural diagnostics (Task 4).
mod diag_forward;
#[allow(dead_code)]
mod diagnostics_check;

// Per-module run/test execution configurations (Task 5).
#[allow(dead_code)]
mod runconfigs;

// kotlin test output -> test-tree events (Task 6, restored after P10).
mod testparse;

// Heuristic Kotlin main-class value completion (settings.jvm.mainClass).
mod mainclass;

// plugin.yaml completion depth (task action / task name / !tag providers).
mod plugincompletion;
// plugin.yaml schema model, offline diagnostics and action-tag folding (batch F).
mod pluginschema;

// SwiftPM dependency value completion helpers.
mod swiftpm;

// Shared 0.14.1 top-level key tables (completion + diagnostics single source).
#[allow(dead_code)]
mod schema_keys;

// Apache-2.0 KDoc 提取生成的 schema 键表（Task 4）；补全下钻（Task 5）与
// hover / quick-fix（Task 6+）查询的事实源。脚本 scripts/extract_schema_data.py
// 重跑幂等，勿手改。
#[allow(dead_code)]
mod schema_data;

// 内建目录别名生成表（catalog.kt BuiltInCatalog → scripts/extract_schema_data.py）。
#[allow(dead_code)]
mod catalog_data;

// 内建目录别名 → Maven 坐标手写副本（事实源官方 catalog.kt；$compose.* 等
// 内置引用 hover 的解析值数据。别名清单关联 catalog_data::BUILTIN_ALIASES）。
#[allow(dead_code)]
mod builtin_coords;

// `kotlin build` diagnostic output → editor diagnostics (Task 7).
#[allow(dead_code)]
mod problems;

// Kotlin 源码识别：索引边 / definition / 轻量诊断（Task 13）。
mod kotlinnav;

// storage 缓存 catalog keys（Task 3）；配置文件变化时由事件路径 invalidate。
mod cache;

// Task 6：module.yaml 键的 KDoc 悬浮提示（hover provider）。
mod hover;
// Task 7：quick-fix（unknown-key 最近键 rename + missing-product 插入）。
mod quickfix;

// 工程根 Kotlin wrapper（kotlin.bat / kotlin 自举脚本）检测：版本 pin
// 解析、缺失/版本诊断 + 一键补齐（file action）；run/test 配置始终导出
// 裸 `kotlin` 以匹配声明的 `process:kotlin` pin。
mod wrapper;

/// Batch H：runtime wrapper version fetch（官方 ConfigureAmperFix 链路）。
mod wrappernet;

// 编辑器文件横幅（宿主 API 1.27）：把 wrapper 缺失 / CLI 版本诊断以
// notice 呈现在 module.yaml / project.yaml 顶部（parity 候选 #6）。
mod notices;

// 插件自有增强：klibs.io Kotlin Multiplatform 库检索与依赖插入（官方插件/CLI 无此功能）。
mod klibs;

// 插件自有增强：依赖版本过期检测（行内提示 + 一键升级）与状态栏计数。
mod outdated;

// CLI release update check + one-click wrapper upgrade (plugin-only):
// auto check on project open (24 h TTL), manual forced check, status bar
// item, notification with Open release + Update wrapper buttons.
mod cliupdate;

// Offline dependency version conflict detection (plugin-only): static scan
// of module.yaml / libs.versions.toml, one command entry point.
mod conflicts;

// P2①（计划二 Task 1）：`kotlin build` 控制台输出着色 + file:line:col 可点击跳转。
mod console_view;

// Batch 8: before-commit check (`[[contributes.commitChecks]]`) running
// `kotlin check` for the whole project when the user commits.
mod commit_check;

// P3④⑤（计划二 Task 5/6）：`$catalog` 引用索引（definition 词表），
// rename provider / search provider 及编辑器 inlay hints（计划二 Task 7 接线）。
mod catalogrefs;
mod inlays;
mod lsinstall;
mod rename;
// Batch 3：Search Everywhere 自定义类目（模块 / catalog / 依赖 / 任务 / mainClass）。
mod search;

// Plugin settings inline code lenses（官方 AmperPluginSettingsCodeVisionProvider
// parity，gap-report §3.7 row 29）：module.yaml / 模板文件顶层 `plugins:` 每个
// 插件键上的「Go to plugin settings class」透镜，点击经 open-location 跳到
// pluginInfo.settingsClass 声明行。
mod codevision;

// P1：Kotlin Modules 工具窗（只读模块树，[[contributes.views]]）。
mod moduletree;

// Batch 7：`kotlin show dependencies` 图形化依赖树视图（HTML 页面，
// [[contributes.views]] + 命令面板 + Kotlin Modules 行内入口）。
mod depview;

// HTML 工具窗视图共享渲染辅助：转义、主题样式表、内联 SVG 图标。
mod viewui;

// 插件自有增强：项目健康 web 仪表盘（编辑器区 web tab，[[contributes.webTabs]]
// + kt-open-dashboard；只读 + Refresh，点模块行打开 module.yaml）。
mod dashboard;

// Batch G（P2）：document-indexer 跨文件关联图（$catalog/$libs、//path、
// product.type 枚举值、project.yaml modules）→ Go to Declaration / Find
// Usages / Rename（SDK 1.24 indexing export，API 1.3）。
mod indexer;

// 项目树图标（2026-12-17）：module.yaml 静态 logo + 模块目录平台图标
// （API 1.8 fileIcons 动态指派，映射同 runconfigs::config_type）。
mod fileicons;

// parity #4 项 7–8（上游 l0ng-ai/openidea#12098 路线）：module.yaml 模型 →
// wit project-structure Structure 的映射 + 自动同步（首次打开配置文件
// 应用一次 + 保存 2s 去抖）+ `kt-sync-structure` 手动命令。
mod projectstructure;

// 「新建 module.yaml 模板文件」（round3 #5，近似官方 fileTemplates 单文件
// 形态）：pick 选 7 个官方模板骨架 → input 输入模块目录（相对工程根，
// 自动创建）→ project.write。
mod newmodule;

// 右键模块目录生成可运行的最小源码骨架（项目视图右键
// kt-generate-module-skeleton）：正文取自 generators/kotlin-toolchain.toml，
// 已存在文件不覆盖，Ktor/Spring/Android 缺失 settings/依赖段文本级合并。
mod skeleton;
mod skeleton_templates;

// 编辑器页签标题（API 1.26，宿主 l0ng-ai/openidea#12449）：官方
// AmperEditorTabTitleProvider 对齐——仅 module.yaml 页签显示
// `module.yaml (<模块可读名>)`，见 src/tabtitle.rs。
mod tabtitle;

// Batch 9：内置 MCP 服务器工具（`[[contributes.mcpTools]]` + `mcp-provider` 导出，
// 宿主 API 1.4）——只读查询 + build/test/task 执行，见 src/mcp.rs。
mod mcp;

// Show 家族结构化视图（issue #8 P10 收尾项恢复）：`kotlin show
// modules/tasks/dependencies` 的原生树页签（kotlin-show，与模块树/依赖树
// 同组同工具窗）；命令用 `-view` 后缀 id（kt-show-modules-view 等），
// 与既有 `kt-show-*` 日志 tab 薄转发命令共存，见 src/showview.rs。
mod showview;

// 右侧工具窗后台预热（window-focused / editor-focused 触发，Settings 两
// 开关控制；Dependencies 页签骨架屏后台加载的定时器接线也在此分派）。
mod warmup;

// rename-policy provider（API 1.27）：rename-policy-provider 导出的
// veto/validate 判定（parity #6，宿主 #13628）。
#[allow(dead_code)]
mod rename_policy;

use openidea_plugin::{
    Context, Error, Event, EventKind, ExecutionConfigurations, Invocation, Location,
    NotificationLevel, Plugin, PluginExecutionConfiguration, PluginTestEvent, Position, Range,
    TestResults, TextEdit,
    diagnostics::DiagnosticsProvider,
    editor_tab_title::EditorTabPresentation,
    host,
    providers::RenamePolicyDecision,
    providers::RenamePolicyProvider,
    providers::{CodeAction, CompletionItem, Document, PrepareRename, Providers, RenameProvider},
    register_plugin,
    views::{self, View, ViewEvent, Viewport},
};
use std::collections::HashMap;

/// One instance lives as long as the plugin's Wasm instance.
#[derive(Default)]
pub struct Main {
    /// One incremental parser per test-run configuration id.
    parsers: std::cell::RefCell<HashMap<String, testparse::TestOutputParser>>,
    /// Config file waiting for the debounced automatic outdated-dependency check.
    pending_update_check: Option<String>,
    /// Modules already reminded by outdated-dependency notifications in this
    /// plugin process (automatic-check dedupe).
    outdated_notify: outdated::NotifyState,
    /// CLI update auto-check dedupe and notified versions (in-process).
    cli_update_notify: cliupdate::NotifyState,
}

/// Editor tab titles (API 1.26): the host asks only for files matching the
/// declared `[[contributes.editorTabTitles]]` patterns and caches the answer
/// until `refresh_tab_titles`. Reads go through `host::Project::read_file`
/// (the only in-project reader) via the invoking project.
impl openidea_plugin::editor_tab_title::EditorTabTitleProvider for Main {
    fn present_tab(&mut self, _project: &str, path: &str) -> Option<EditorTabPresentation> {
        // Find the project containing `path` for in-project reads; the host
        // passes the absolute project root, so try that root first.
        let read = |p: &str| {
            for project in host::projects().unwrap_or_default() {
                if let Ok(text) = project.read_file(p) {
                    return Some(text);
                }
            }
            None
        };
        tabtitle::present(path, &read)
    }
}

impl TestResults for Main {
    fn parse(&mut self, config: &str, chunk: &str) -> Vec<PluginTestEvent> {
        // Per-config buckets keep residual-line buffers and pending-failure
        // state apart when several test runs stream concurrently.
        self.parsers
            .borrow_mut()
            .entry(config.to_string())
            .or_default()
            .feed(chunk)
    }

    fn select_tests(&mut self, _config: &str, tests: &[Vec<String>]) -> Option<Vec<String>> {
        testparse::TestOutputParser::new().select_args(tests)
    }
}

/// storage 键（Task 3 复用）：值为 JSON 数组，记录上一轮 `show-problems`
/// 实际发布过诊断的绝对路径。构建通过后对其中已不在本轮清单的路径发布
/// 空集，清掉编辑器里的残留诊断。
pub fn published_paths_key() -> &'static str {
    "kotlin-toolchain/published-problems"
}

/// Per-project storage key of the module-ignore list (official
/// AmperCodeInsightSettings.ignoredModules; deviation: IDE stores it in the
/// project's amper-codeinsight.xml, we key host storage by the project root).
pub fn ignored_modules_key(root: &str) -> String {
    format!(
        "kotlin-toolchain/ignored-modules/{}",
        root.replace('\\', "/")
    )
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
    let project = ctx
        .project()
        .ok_or("show-problems needs an open project window")?;
    let root = project.root().ok().unwrap_or_default();
    let out = host::run_command(&cli::kotlin_host_command(&["build"]), Some(&project), None)?;
    let text = format!("{}{}", out.stdout, out.stderr);
    match publish_cli_output(&root, &text, true)? {
        Some(count) => Ok(Some(format!("published {count} diagnostics"))),
        None => Ok(None),
    }
}

/// Range for one forwarded diagnostic: use the CLI snippet-derived span
/// (`end_line`/`end_column`) when available (F7); otherwise fall back to
/// one character after the start (same as the old fixed 1-column range).
fn forwarded_range(d: &diag_forward::ForwardedDiagnostic) -> Range {
    match (d.line, d.column) {
        (Some(l), Some(c)) => {
            let (el, ec) = match (d.end_line, d.end_column) {
                (Some(el), Some(ec)) if (el, ec) > (l, c) => (el, ec),
                _ => (l, c + 1),
            };
            Range {
                start: Position::new(l, c),
                end: Position::new(el, ec),
            }
        }
        (Some(l), None) => Range {
            start: Position::new(l, 0),
            end: Position::new(l + 1, 0),
        },
        _ => Default::default(),
    }
}

/// Parse `kotlin build` output and publish per-file diagnostics, clearing the
/// previous round's stale paths (D4-1 CLI forwarding). Shared by the
/// show-problems command and the save-debounced forwarder. Returns the number
/// of published diagnostics, or `None` when the output format is unknown (the
/// caller may notify or stay silent).
fn publish_cli_output(
    root: &str,
    text: &str,
    notify_unrecognized: bool,
) -> Result<Option<usize>, Error> {
    let forwarded = diag_forward::forward_diagnostics(text);
    let per_file: Vec<(String, Vec<openidea_plugin::Diagnostic>)> = if !forwarded.is_empty() {
        let mut per_file: Vec<(String, Vec<openidea_plugin::Diagnostic>)> = Vec::new();
        for d in &forwarded {
            let path = match &d.file {
                Some(p) => p.clone(),
                // 无文件的全局行（"ERROR: Task ... failed" 汇总行等）不发布：
                // 内容与逐文件问题重复，挂到 project.yaml 反而制造噪声。
                None => continue,
            };
            let absolute = if path.starts_with('/')
                || path.as_bytes().get(1) == Some(&b':')
                || root.is_empty()
            {
                path
            } else {
                format!("{root}/{path}")
            };
            let range = forwarded_range(d);
            // F6: official DiagnosticId when the printed wording maps to one;
            // unmapped messages keep the plugin-local `cli-forward` code.
            let code = d.official_id.unwrap_or("cli-forward");
            let item =
                openidea_plugin::Diagnostic::new(range, d.severity.to_sdk(), d.message.clone())
                    .code(code);
            match per_file.iter_mut().find(|(p, _)| *p == absolute) {
                Some((_, items)) => items.push(item),
                None => per_file.push((absolute, vec![item])),
            }
        }
        per_file
    } else if problems::output_recognized(text) {
        problems::parse_problems_output(text)
            .into_iter()
            .map(|(path, diagnostic)| (path, vec![diagnostic]))
            .collect()
    } else {
        if notify_unrecognized {
            host::notify(
                NotificationLevel::Warning,
                "Kotlin Toolchain",
                "无法解析输出（kotlin build 输出格式未知，未发布诊断）",
            );
        }
        return Ok(None);
    };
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
    // P3: keep this round's forwarded diagnostics (path + official id + line
    // + message) in storage — the UpdateVersionToMatchResolvedLocally quick
    // fix parses the RESOLVED effective version out of the message there.
    // Rebuilt wholesale each round, so stale entries never linger.
    let stored: Vec<StoredForwardedDiag> = forwarded
        .iter()
        .filter_map(|d| {
            let path = d.file.as_ref()?;
            let absolute = if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
                path.clone()
            } else {
                format!("{root}/{path}")
            };
            Some(StoredForwardedDiag {
                path: absolute.replace('\\', "/"),
                code: d.official_id?.to_string(),
                line: d.line,
                message: d.message.clone(),
            })
        })
        .collect();
    let _ = host::storage::set(
        forwarded_diags_key(),
        &serde_json::to_string(&stored).unwrap_or_else(|_| "[]".into()),
    );
    Ok(Some(count))
}

/// One stored CLI-forwarded diagnostic for the quick-fix channel
/// (see publish_cli_output).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct StoredForwardedDiag {
    pub path: String,
    pub code: String,
    pub line: Option<u32>,
    pub message: String,
}

/// Storage key of [`StoredForwardedDiag`].
pub(crate) fn forwarded_diags_key() -> &'static str {
    "kt-cli-forwarded-diags"
}

/// Timer id for the save-debounced CLI diagnostic forwarder (F6).
pub const DIAG_FORWARD_TIMER_ID: &str = "kt-cli-diag-forward";
/// Configuration files whose save schedules a debounced `kotlin build`
/// diagnostic forward (same shape as the files-changed config subscription).
const DIAG_SAVE_GLOBS: [&str; 7] = [
    "**/module.yaml",
    "**/project.yaml",
    "**/plugin.yaml",
    "**/*.module-template.yaml",
    "**/catalog.yaml",
    "**/libs.versions.toml",
    "**/*.toml",
];
/// Debounce window: a burst of saves replaces the same timer id; the build
/// runs once 2 s after the last save.
const DIAG_DEBOUNCE_MS: u32 = 2000;

/// Project Structure auto-sync (parity #4 items 7–8): the config files whose
/// save re-applies the structure contribution (project.yaml/module.yaml only;
/// toml/catalog changes don't affect the structure model). Glob-subscribed
/// on `file-opened` too — wit events has no `project-opened` kind
/// (events.wit:18-27 variant list: file-opened, file-saved, editor-focused, …),
/// so the first config-file open in a project stands in for the open trigger.
/// A restored session fires no `file-opened` for re-opened tabs, so
/// `editor-focused` on a config file is the second open trigger:
/// `subscribe-paths` accepts only file-opened/file-saved/files-changed/
/// document-changed (events.wit:82-87, crates/ide-host/src/plugins/
/// event_paths.rs:35-39), so that event is subscribed unfiltered and filtered
/// in the handler by `touches_structure`.
const FILE_OPEN_GLOBS: [&str; 3] = ["**/module.yaml", "**/project.yaml", "**/libs.versions.toml"];
/// Timer id: save-debounced structure re-apply (re-armed per save burst).
pub const STRUCT_SAVE_TIMER_ID: &str = "kt-structure-save";
/// Timer id: one-time structure apply on the first config-file open/focus.
pub const STRUCT_OPEN_TIMER_ID: &str = "kt-structure-open";
/// Save debounce for the structure re-apply (maintainer decision Q1: 2 s).
const STRUCT_SAVE_DEBOUNCE_MS: u32 = 2000;
/// Open-time apply delay (wit schedule: 250 ms minimum).
const STRUCT_OPEN_DELAY_MS: u32 = 250;

/// Per-navigation `[kc-def]` debug logging for definition lookups.
/// Set to `true` (temporarily) to log every go-to-definition in the host
/// log; left `false` so normal builds stay silent.
const DEBUG_NAV_LOGS: bool = false;

/// True when `path` names a structure-relevant config file
/// (project.yaml / module.yaml, any directory).
fn touches_structure(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let file = normalized.rsplit('/').next().unwrap_or("");
    file == "module.yaml" || file == "project.yaml"
}

/// Arms the one-time open-time structure sync for the project containing the
/// config file `path` (project.yaml/module.yaml), unless that project already
/// synced this session. Shared by the `file-opened` and `editor-focused`
/// triggers; the 250 ms timer keeps the host call budget (wit events.schedule:
/// 250 ms minimum) and applies in the timer arm under a status-bar task
/// (60 s background budget).
fn arm_structure_open_sync(path: &str) {
    for project in host::projects().unwrap_or_default() {
        let Ok(root) = project.root() else {
            continue;
        };
        let in_root = {
            let path = path.replace('\\', "/");
            let root_cmp = root.replace('\\', "/");
            path.starts_with(&format!("{}/", root_cmp.trim_end_matches('/')))
        };
        if in_root
            && !projectstructure::open_synced(&root)
            && let Err(e) = host::schedule(STRUCT_OPEN_TIMER_ID, STRUCT_OPEN_DELAY_MS)
        {
            eprintln!("[kc-structure] schedule open sync failed: {e}");
        }
    }
}

/// Event-driven CLI diagnostic forwarder (F6): runs inside the timer event
/// with a status-bar task (60 s background budget) and publishes the same
/// official-ID, snippet-range diagnostics as show-problems. Silent on
/// unrecognized output or spawn failure (only logs to the plugin stderr).
fn run_debounced_cli_forward(ctx: &Invocation) {
    let Some(project) = ctx.project() else {
        return;
    };
    let root = project.root().ok().unwrap_or_default();
    let _task = host::begin_task("Kotlin Toolchain: checking diagnostics", false);
    match host::run_command(&cli::kotlin_host_command(&["build"]), Some(&project), None) {
        Ok(out) => {
            let text = format!("{}{}", out.stdout, out.stderr);
            if let Err(e) = publish_cli_output(&root, &text, false) {
                eprintln!("[kc-diag] publish failed: {e}");
            }
        }
        Err(e) => eprintln!("[kc-diag] kotlin build failed to start: {e}"),
    }
}

/// Official `FileUtilsKt.isAmperFile`: `module.yaml`, `project.yaml`,
/// `plugin.yaml`, and `*.module-template.yaml`, all matched
/// **case-insensitively** (`equalsIgnoreCase` / `endsWithIgnoreCase`).
/// Templates share the module.yaml schema (docs/src/user-guide/templates.md:13
/// "same structure as module.yaml"). `plugin.yaml` is gated in, but plugin
/// schema data is not available this batch: it only gets the generic
/// invalid-yaml diagnostic and no schema completion.
fn is_amper_file(doc: &Document) -> bool {
    if doc.language != "yaml" {
        return false;
    }
    let file = doc.path.rsplit(['/', '\\']).next().unwrap_or("");
    file.eq_ignore_ascii_case("module.yaml")
        || file.eq_ignore_ascii_case("project.yaml")
        || file.eq_ignore_ascii_case("plugin.yaml")
        || file.to_ascii_lowercase().ends_with(".module-template.yaml")
}

fn is_plugin_yaml(doc: &Document) -> bool {
    doc.language == "yaml"
        && doc
            .path
            .rsplit(['/', '\\'])
            .next()
            .is_some_and(|f| f.eq_ignore_ascii_case("plugin.yaml"))
}

/// Exactly `module.yaml` (case-insensitive): the gutter run/test markers only
/// apply to real module files, not to `*.module-template.yaml` templates
/// (a template has no concrete module to run).
fn is_module_yaml(doc: &Document) -> bool {
    doc.language == "yaml"
        && doc
            .path
            .rsplit(['/', '\\'])
            .next()
            .is_some_and(|f| f.eq_ignore_ascii_case("module.yaml"))
}

/// Host project root for `doc_path` (`host::project_of` + `Project::root()`,
/// a registry lookup with zero file reads), normalized. Used to bound the
/// upward root walks so they never probe above the open project.
fn host_project_root_of(doc_path: &str) -> Option<String> {
    openidea_plugin::host::project_of(doc_path)
        .and_then(|pj| pj.root().ok())
        .map(|r| norm_root(&r))
        .filter(|r| !r.is_empty())
}

/// True once `d` (normalized) is at or above `host_root`.
fn at_or_above_host_root(d: &str, host_root: &Option<String>) -> bool {
    let Some(root) = host_root else { return false };
    d == root || !d.starts_with(&format!("{root}/"))
}

/// Walks up from the document's directory to the nearest directory that
/// holds a project.yaml / module.yaml / catalog.yaml (the project root);
/// falls back to the document's own directory. Bounded by the host root.
fn project_root_of(doc_path: &str, read: &dyn Fn(&str) -> Option<String>) -> String {
    let host_root = host_project_root_of(doc_path);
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
        if at_or_above_host_root(&norm_root(&d), &host_root) {
            break;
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

/// 项目根：从文档目录向上找最近的 `project.yaml`。模块目录自带
/// module.yaml 时不能停（2026-12-17 真机实证：root 停在 androidApp/
/// 导致 `//templates/...` 解析到模块目录下、apply 链全灭）——
/// `//path` 相对引用与目录聚合键都以项目根为准。Walk is bounded by the
/// host project root.
fn project_yaml_root_of(doc_path: &str, read: &dyn Fn(&str) -> Option<String>) -> String {
    let host_root = host_project_root_of(doc_path);
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    while !dir.as_os_str().is_empty() {
        let d = dir.to_string_lossy().replace('\\', "/");
        if read(&format!("{d}/project.yaml")).is_some() {
            return d;
        }
        if at_or_above_host_root(&norm_root(&d), &host_root) {
            break;
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    project_root_of(doc_path, read)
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
fn find_upward(
    start_dir: &str,
    name: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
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
        let started = std::time::Instant::now();
        let (sel_lo, sel_hi) = if selection.start.line <= selection.end.line {
            (selection.start.line, selection.end.line)
        } else {
            (selection.end.line, selection.start.line)
        };
        if klibs::is_libs_versions_toml(&doc.path) {
            let klibs_actions = klibs::code_actions_for_toml(&doc.path, &doc.text, selection);
            let n_klibs = klibs_actions.len();
            let outdated_actions = outdated::code_actions_for_toml(&doc.path, &doc.text, selection);
            let n_outdated = outdated_actions.len();
            let mut out = klibs_actions;
            out.extend(outdated_actions);
            eprintln!(
                "[kc-qa] path={} sel={sel_lo}..{sel_hi} kind=toml klibs={n_klibs} quickfix=0 outdated={n_outdated} total={} elapsed_us={}",
                doc.path,
                out.len(),
                started.elapsed().as_micros()
            );
            return out;
        }
        if !is_amper_file(doc) {
            eprintln!(
                "[kc-qa] path={} sel={sel_lo}..{sel_hi} kind=skip lang={} elapsed_us={}",
                doc.path,
                doc.language,
                started.elapsed().as_micros()
            );
            return Vec::new();
        }
        // Everything below runs inside one host read memo: the host drops
        // code-action answers slower than 50 ms (`Limits::edit_soft`) without
        // logging, so repeated project reads must not be paid more than once.
        quickfix::with_read_cache(|| {
            let qf_started = std::time::Instant::now();
            let quickfix_actions = quickfix::code_actions_for(&doc.path, &doc.text, selection);
            let qf_us = qf_started.elapsed().as_micros();
            let n_quickfix = quickfix_actions.len();
            let kl_started = std::time::Instant::now();
            // 插件自有增强：module.yaml 依赖列表内的 "Add library from klibs.io…"。
            let klibs_actions = klibs::code_actions_for_module(&doc.path, &doc.text, selection);
            let kl_us = kl_started.elapsed().as_micros();
            let n_klibs = klibs_actions.len();
            let od_started = std::time::Instant::now();
            let outdated_actions = if is_module_yaml(doc) {
                let read = |p: &str| quickfix::cached_host_read(p);
                outdated::code_actions_for_module(&doc.path, &doc.text, selection, &read)
            } else {
                Vec::new()
            };
            let od_us = od_started.elapsed().as_micros();
            let n_outdated = outdated_actions.len();
            let mut out = quickfix_actions;
            out.extend(klibs_actions);
            out.extend(outdated_actions);
            // Official IgnoreAllModulesInFix: "Ignore modules in <dir>" actions on
            // module.yaml, persisted per project in host storage (see
            // resolve_code_action). Pure text plumbing stays in quickfix.rs.
            let file = doc.path.rsplit(['/', '\\']).next().unwrap_or("");
            let n_ignore = if file.eq_ignore_ascii_case("module.yaml") {
                let read = |p: &str| quickfix::cached_host_read(p);
                let root = project_yaml_root_of(&doc.path, &read);
                let ignored = quickfix::parse_ignored_modules(
                    host::storage::get(&ignored_modules_key(&root))
                        .ok()
                        .flatten()
                        .as_deref(),
                );
                let ignore = quickfix::ignore_module_actions(&doc.path, &ignored);
                let n = ignore.len();
                out.extend(ignore);
                n
            } else {
                0
            };
            eprintln!(
                "[kc-qa] path={} sel={sel_lo}..{sel_hi} kind=yaml quickfix={n_quickfix}({qf_us}us) klibs={n_klibs}({kl_us}us) outdated={n_outdated}({od_us}us) ignore={n_ignore} total={} elapsed_us={}",
                doc.path,
                out.len(),
                started.elapsed().as_micros()
            );
            out
        })
    }

    // Official IgnoreAllModulesInFix perform step: `ignore-module:<rel>` data
    // actions append the relative path to the per-project ignore list in host
    // storage and stay no-op edits (the warning stops via is_path_ignored).
    fn resolve_code_action(
        &mut self,
        doc: &Document,
        action: CodeAction,
    ) -> Result<CodeAction, Error> {
        if klibs::is_klibs_action(&action) {
            return klibs::resolve_klibs_action(doc, action);
        }
        if let Some(rel) = action
            .data
            .as_deref()
            .and_then(|d| d.strip_prefix("ignore-module:"))
        {
            if rel.is_empty() || rel.contains("..") || rel.starts_with('/') {
                return Err("invalid ignore-module path".into());
            }
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            let key = ignored_modules_key(&root);
            let current =
                quickfix::parse_ignored_modules(host::storage::get(&key).ok().flatten().as_deref());
            let next = quickfix::with_ignored_module(current, rel);
            // Best-effort persistence (mirrors fileicons error discipline).
            let _ = host::storage::set(&key, &serde_json::to_string(&next).unwrap_or_default());
        }
        Ok(action)
    }

    fn completion(
        &mut self,
        doc: &Document,
        at: Position,
        _trigger: Option<&str>,
    ) -> Vec<CompletionItem> {
        if !is_amper_file(doc) {
            return Vec::new();
        }
        // Reads go through the project resource: host::fs::read_file only
        // serves files outside the open projects (fs.read:<path> grants).
        let handle = host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        let root = project_yaml_root_of(&doc.path, &read);
        let line = doc.text.lines().nth(at.line as usize).unwrap_or("");
        let prefix = line_prefix_u16(line, at.character);
        if is_plugin_yaml(doc) {
            // plugin.yaml completion (batches C+F): task action templates
            // (AmperPluginTaskCompletionProvider), task-name references
            // (AmperTaskNameCompletionProvider), `!tag` variant tags
            // (handleVariantTypeCompletion), plus the plugin.yaml schema
            // keys (pluginInfo / product.type / generated / checks /
            // commands item keys).
            let find = |glob: &str, limit: u32| {
                handle
                    .as_ref()
                    .and_then(|pj| pj.find_files(glob, limit).ok())
                    .unwrap_or_default()
            };
            let generation = handle.as_ref().and_then(|pj| pj.generation().ok());
            let cli = completion::cli_version_for(&root, &read);
            return plugincompletion::completions(
                doc.path.as_str(),
                doc.text.as_str(),
                at.line as usize,
                &prefix,
                &root,
                cli,
                generation,
                &find,
                &read,
            );
        }
        let at_line_start = prefix.trim().is_empty();
        let generation = handle.as_ref().and_then(|pj| pj.generation().ok());
        let find = |glob: &str, limit: u32| {
            handle
                .as_ref()
                .and_then(|pj| pj.find_files(glob, limit).ok())
                .unwrap_or_default()
        };
        // Catalog keys（referenced ∪ declared）经 storage 缓存取数（Task 3）：
        // cache::catalog_keys 内部聚合 read_project 引用键与向上找到的
        // catalog.yaml / libs.versions.toml 声明键；配置文件变化时 handle_events 调
        // cache::invalidate 清缓存，下次取数直读刷新。
        let keys = cache::catalog_keys(&root, &read);
        // 光标行自身缩进约束祖先栈：indent N 处输入的键只嵌套于严格更浅的
        // 祖先（同缩进=兄弟）。文件尾缩进 0 输入顶层键时，旧实现把上方最深
        // 块链当上下文，顶层前缀补全落空（2026-12-17 dogfood 实测）。
        // `- ` 列表行按 `-` 前的空白计；空行（无缩进信息）按 0 = 顶层。
        let cursor_indent = prefix.len() - prefix.trim_start().len();
        let parent_path =
            completion::key_path_at_indent(&doc.text, at.line as usize, cursor_indent);
        // `//path` 值位补全（官方 Template/ModuleDirectory Completion）：
        // apply 段列模板文件、依赖段列模块目录。`Project::find_files` 是
        // project.read 授权内的项目文件 glob（`host::fs::read_dir` 需
        // `fs.read` 授权，项目内不可用）。命中即返回——与键补全/catalog
        // 引用互斥（值位输入态的 `//` token 与键名/`$` 引用不重叠）。
        if let Some(draft) = completion::path_value_draft(&prefix) {
            return completion::path_value_completions(
                &parent_path,
                &draft,
                &root,
                doc.path.as_str(),
                doc.text.as_str(),
                &find,
            );
        }
        // CLI 版本（wrapper pin 优先，无 wrapper 才探测缓存）注入补全：
        // 0.14.x 只给 Stable 键，0.15+ 追加 Since::New 键（Task 5 深度下钻 +
        // Review Focus 3）。P10-B/D3-1 补全上下文接线：doc_text 驱动「排除已
        // 写键」，product.platforms 驱动「平台适用过滤」（p10-b 留下的
        // with_context 新入口正式接管）。
        // product.type 驱动官方 @ProductTypeSpecific 门控（pluginInfo 等）。
        let module_platforms = module_platforms_of(&doc.text);
        let product_type = product_type_of(&doc.text);
        // `settings.jvm.mainClass` value completion (heuristic Kotlin scan):
        // gated to jvm/app via mainclass::value_position; returns early only
        // on that exact value position so other values keep normal behavior.
        if let Some(typed) =
            mainclass::value_position(&prefix, &parent_path, product_type.as_deref())
        {
            return mainclass::completions(&root, doc.path.as_str(), &typed, &find, &read);
        }
        // SwiftPM value completion (documented heuristics): local package
        // paths from `**/Package.swift` and remote repository URLs from
        // declared `swiftPackage:` blocks across project module.yaml files.
        if let Some(items) = swiftpm::value_completions(
            &root,
            doc.path.as_str(),
            &doc.text,
            at.line as usize,
            &prefix,
            generation,
            &find,
            &read,
        ) {
            return items;
        }
        let mut items = completion::module_yaml_completions_with_context(
            &prefix,
            at_line_start,
            &parent_path,
            completion::cli_version_for(&root, &read),
            Some(&doc.text),
            &module_platforms,
            product_type.as_deref(),
            Some((root.as_str(), doc.path.as_str(), &read)),
        );
        items.extend(completion::catalog_completions(&keys, &prefix));
        // On a bare `- ` list-item line in a dependency section the refs are
        // already suggested; additionally offer every catalog key as a full
        // `$catalog.key` item.
        let t = prefix.trim_start();
        let in_dep_section = parent_path
            .last()
            .is_some_and(|k| completion::DEP_LIST_KEYS.contains(&k.as_str()));
        if t.starts_with('-')
            && in_dep_section
            && !completion::REF_PREFIXES.iter().any(|p| prefix.contains(p))
        {
            items.extend(completion::catalog_completions(
                &keys,
                &format!("{prefix}$catalog."),
            ));
        }
        items
    }

    fn definition(&mut self, doc: &Document, at: Position) -> Vec<Location> {
        if doc.language == "kotlin" {
            // Task 13 + 计划二 Task 4：LSP-first——宿主 language server 命中即
            // 用；空集/不可用（无 code.semantics、无 server）落自研正则路线。
            let handle = host::project_of(&doc.path);
            let locs = kotlinnav::definition_at_lsp(handle.as_ref(), &doc.path, &doc.text, at);
            if DEBUG_NAV_LOGS {
                eprintln!(
                    "[kc-def] path={} at={}:{} kotlin hit={}",
                    doc.path,
                    at.line,
                    at.character,
                    locs.is_some()
                );
            }
            return locs.into_iter().collect();
        }
        if !is_amper_file(doc) {
            return Vec::new();
        }
        // Project-resource reads (see completion): catalog files live inside
        // the open project, host::fs::read_file would refuse them.
        let handle = host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        let cat = completion::catalog_definition(&doc.path, &doc.text, at, &read);
        let locs = match cat {
            Some(loc) => vec![loc],
            None => {
                // Not a `$catalog.`/`$libs.` reference — try a `//project-root`
                // path reference (`apply` templates, `//module` dependency dirs).
                let root = project_yaml_root_of(&doc.path, &read);
                completion::path_reference_definition(&root, &doc.text, at, &read)
                    .into_iter()
                    .collect()
            }
        };
        if DEBUG_NAV_LOGS {
            eprintln!(
                "[kc-def] path={} at={}:{} yaml locs={} first={}",
                doc.path,
                at.line,
                at.character,
                locs.len(),
                locs.first().map(|l| l.path.as_str()).unwrap_or("-")
            );
        }
        locs
    }
}

/// Extracts the module's `product.platforms` values from a module.yaml text
/// for the completion platform filter (P10-B/D3-1 wiring). Handles the
/// inline-map form (`product: {type: kmp/lib, platforms: [android, jvm]}`)
/// and the block form (`product:` followed by an indented
/// `platforms: [..]` / list items). Empty when absent or unparseable —
/// unknown platforms keep all keys (completion.rs filter semantics).
pub(crate) fn module_platforms_of(doc_text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_block = false;
    let mut collect_items = false;
    for line in doc_text.lines() {
        let t = line.trim();
        if in_block {
            // Block form: stay only while lines keep deeper indentation.
            let indented = line.starts_with(' ') || line.starts_with('\t');
            if !indented {
                break;
            }
            if let Some(rest) = t.strip_prefix("platforms:") {
                let list = split_platform_list(rest);
                if list.is_empty() {
                    // `platforms:` with the values on following `- ` items.
                    collect_items = true;
                    continue;
                }
                out.extend(list);
                break;
            }
            if collect_items {
                if let Some(item) = t.strip_prefix("- ") {
                    // 去引号与空白（`"android"` / `'jvm'` / 裸值）。
                    let mut p = item.trim();
                    for q in ['"', '\''] {
                        p = p.trim_matches(q).trim();
                    }
                    if !p.is_empty() {
                        out.push(p.to_string());
                    }
                } else {
                    // Next key inside the block: the platforms list ended.
                    break;
                }
                continue;
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("product:") {
            let rest = rest.trim();
            if rest.contains('[') && rest.contains("platforms") {
                // Inline map: take the list after `platforms`.
                if let Some(pos) = rest.find("platforms") {
                    out.extend(split_platform_list(&rest[pos + "platforms".len()..]));
                }
                break;
            }
            if rest.is_empty() {
                in_block = true;
                continue;
            }
            // Shorthand scalar (`product: jvm/app` / `android/library`): the
            // platform is the segment before `/`; `kmp` has no single
            // platform and stays ungated.
            if let Some((pfx, _)) = rest.split_once('/')
                && pfx != "kmp"
                && !pfx.is_empty()
            {
                out.push(pfx.to_string());
            }
            break;
        }
    }
    out
}

/// Extracts the module's `product.type` value for the official
/// `@ProductTypeSpecific` completion gate (2026-12-17). Handles the same
/// three `product:` forms as [`module_platforms_of`]: the inline map
/// (`product: {type: kmp/lib, platforms: [android, jvm]}`), the block form
/// (`product:` followed by an indented `type: ...`) and the shorthand
/// scalar (`product: jvm/app` — the whole value is the type). `None` when
/// absent or unparseable — an unknown type keeps all keys ungated, mirroring
/// the platform filter's "unknown platforms keep all keys" semantics.
fn product_type_of(doc_text: &str) -> Option<String> {
    let unquote = |v: &str| -> String {
        v.trim()
            .trim_matches(|c| c == '"' || c == '\'')
            .trim()
            .to_string()
    };
    let mut in_block = false;
    for line in doc_text.lines() {
        let t = line.trim();
        if in_block {
            let indented = line.starts_with(' ') || line.starts_with('\t');
            if !indented {
                // The `product:` block ended without a `type` key.
                return None;
            }
            if let Some(rest) = t.strip_prefix("type:") {
                let v = unquote(rest);
                return if v.is_empty() { None } else { Some(v) };
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix("product:") {
            let rest = rest.trim();
            if rest.starts_with('{') {
                // Inline map: the value after the first `type` key, up to the
                // next `,` / closing `}`.
                let pos = rest.find("type")?;
                let after = rest[pos + "type".len()..].trim_start();
                let after = after.strip_prefix(':').unwrap_or(after);
                let v = unquote(after.split([',', '}']).next().unwrap_or(""));
                return if v.is_empty() { None } else { Some(v) };
            }
            if rest.is_empty() {
                in_block = true;
                continue;
            }
            // Shorthand scalar: the whole rest is the type value.
            let v = unquote(rest);
            return if v.is_empty() { None } else { Some(v) };
        }
    }
    None
}

/// Splits `[a, b]` / `a, b` / bare value into platform names.
fn split_platform_list(s: &str) -> Vec<String> {
    let mut s = s.trim();
    // `platforms` 后剩余的键值分隔冒号（内联形态 `…platforms: [a, b]`）。
    if let Some(r) = s.strip_prefix(':') {
        s = r.trim();
    }
    let s = s.strip_prefix('[').unwrap_or(s);
    let s = s.split(']').next().unwrap_or(s);
    s.split(',')
        .map(|p| {
            // 去引号与空白：`"android"` / `'jvm'` / 裸值均归一为平台名。
            let mut p = p.trim();
            for q in ['"', '\''] {
                p = p.trim_matches(q).trim();
            }
            p.to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

impl openidea_plugin::hover::HoverProvider for Main {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<openidea_plugin::hover::Hover> {
        if doc.language == "kotlin" {
            // 计划二 Task 4：LSP-first hover——Kotlin server 的签名/文档；
            // 空集/不可用 → None（Kotlin 文档无自研 hover 落点）。
            let handle = host::project_of(&doc.path);
            return kotlinnav::hover_at_lsp(handle.as_ref(), &doc.path, at)
                .map(openidea_plugin::hover::Hover::new);
        }
        // libs.versions.toml：依赖坐标信息卡（Batch 5，仅读更新缓存，零网络）。
        if outdated::config_kind(&doc.path) == Some(outdated::ConfigKind::LibsToml) {
            return hover::dep_hover_toml_at(&doc.text, at);
        }
        if !is_amper_file(doc) {
            return None;
        }
        if is_plugin_yaml(doc) {
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            if completion::path_at(&doc.text, at).is_some() {
                let root = project_yaml_root_of(&doc.path, &read);
                if let Some(h) = hover::path_hover_at(&doc.text, at, &root, &read) {
                    return Some(h);
                }
            }
            return hover::plugin_yaml_hover_at(&doc.text, at);
        }
        // P10-W4C/D6-2：$catalog.<key> / $libs.<key> 引用 hover——宿主
        // project read 向上找 catalog 文件（复用 inlays::GavLookup 词表
        // 查找，别名按 Gradle 语义折叠），把引用展开为实际 GAV 文档
        // （值级 hover 落地；引用定位复用 kotlinnav::catalog_key_at，
        // 注释行剔除与 references 同语义）。
        // $compose.* 等内置目录引用 hover：官方插件跳 IDE 内存虚拟文件
        // （AmperCatalogResolver$BuiltInFileHolder / LightVirtualFile），
        // SDK Location 仅支持磁盘 path——降级为解析值 hover（坐标 + 版本，
        // 数据源 builtin_coords 手写表，事实源官方 catalog.kt）。门控语义
        // 与补全一致：gate 未启用 / 无法判定 → 不显示。
        if let Some((alias, prefix, raw_key, range)) = kotlinnav::builtin_ref_at(&doc.text, at)
            && let Some(line) = doc.text.lines().nth(at.line as usize)
            && !catalogrefs::in_comment(line, range.start.character)
        {
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            let dir = match doc.path.rfind(['/', '\\']) {
                Some(i) => doc.path[..i].to_string(),
                None => String::new(),
            };
            let alias_entry = crate::catalog_data::BUILTIN_ALIASES
                .iter()
                .find(|a| a.name == alias);
            let gate_ok = match alias_entry.and_then(|a| a.gate) {
                None => true,
                Some(g) => {
                    let mut visited = std::collections::HashSet::new();
                    matches!(
                        runconfigs::feature_state_via_chain(
                            &root,
                            &dir,
                            &doc.text,
                            g,
                            &read,
                            &mut visited,
                        ),
                        Some(true)
                    )
                }
            };
            if gate_ok {
                let gav = crate::builtin_coords::builtin_gav(&alias, &|f: &str| {
                    completion::feature_version_via_chain(&doc.text, f, &root, &dir, &read)
                });
                if let Some(gav) = gav {
                    // 标题按用户引用原文回显（prefix + key 段）；alias 是
                    // 拼回组名的全名，仅供坐标表查键。
                    let md = format!(
                        "### `{prefix}{raw_key}`\n\nBuilt-in catalog entry: `{gav}`\n\nDeclared by the Toolchain CLI's BuiltInCatalog — no project catalog file.\n"
                    );
                    return Some(openidea_plugin::hover::Hover::new(md).range(range));
                }
            }
        }
        // Batch 5：依赖坐标信息卡——module.yaml 字面 GAV 与 $libs./$catalog.
        // 引用（经工程 libs.versions.toml 解析）；仅读更新缓存，零网络。
        {
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            if let Some(h) = hover::dep_hover_yaml_at(&doc.path, &doc.text, at, &read) {
                return Some(h);
            }
        }
        if let Some((key, range)) = kotlinnav::catalog_key_at(&doc.text, at)
            && let Some(line) = doc.text.lines().nth(at.line as usize)
            && !catalogrefs::in_comment(line, range.start.character)
        {
            let handle = host::project_of(&doc.path);
            let read = move |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let start_dir = match doc.path.rfind(['/', '\\']) {
                Some(i) => doc.path[..i].to_string(),
                None => String::new(),
            };
            let lookup = inlays::GavLookup {
                start_dir,
                read: Box::new(read),
            };
            if let Some(gav) = lookup.gav_of(&key) {
                // 前缀按引用实际形态回显（$catalog. / $libs. 都服务解析值 hover）。
                let prefix = kotlinnav::catalog_prefix_at(line, range.start.character);
                let cache = outdated::load_cache();
                let info = hover::module_of_gav(&gav).and_then(|m| cache.get(&m).cloned());
                let mut md = format!(
                    "### `{prefix}{key}`\n\nCatalog entry: `{gav}`\n\n{}",
                    hover::dep_details_markdown(info.as_ref())
                );
                let handle = host::project_of(&doc.path);
                let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
                if let Some(section) =
                    hover::catalog_definition_section(&doc.path, &doc.text, at, &read)
                {
                    md.push_str(&section);
                }
                return Some(openidea_plugin::hover::Hover::new(md).range(range));
            }
        }
        if completion::path_at(&doc.text, at).is_some() {
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            if let Some(h) = hover::path_hover_at(&doc.text, at, &root, &read) {
                return Some(h);
            }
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
                let start =
                    l.range.start.character + catalogrefs::PREFIX.encode_utf16().count() as u32;
                (l.path, l.range.start.line, start)
            })
            .collect()
    }
}

impl RenameProvider for Main {
    fn prepare_rename(&mut self, doc: &Document, at: Position) -> Option<PrepareRename> {
        if !is_amper_file(doc) {
            return None;
        }
        // plugin.yaml 任务键（官方 AmperTaskNameRenameHandler：`tasks.*`
        // 树路径 + inplace 改键 + TaskName 引用一并改写）。
        if is_plugin_yaml(doc) {
            if let Some((line, start, end, name)) =
                rename::task_rename_prepare(&doc.text, at.line as usize, at.character)
            {
                return Some(PrepareRename {
                    range: Range::new(
                        Position::new(line as u32, start),
                        Position::new(line as u32, end),
                    ),
                    placeholder: Some(name),
                });
            }
            return None;
        }
        let root = host::project_of(&doc.path)
            .and_then(|p| p.root().ok())
            .unwrap_or_default();
        rename::CatalogRename {
            refs: CatalogRefs { root },
        }
        .prepare_rename(doc, at)
    }

    fn rename(
        &mut self,
        doc: &Document,
        at: Position,
        new_name: &str,
    ) -> Result<Vec<(String, Vec<TextEdit>)>, Error> {
        if !is_amper_file(doc) {
            return Err(Error::Invalid(
                "rename 只支持 module.yaml / project.yaml".into(),
            ));
        }
        // plugin.yaml 任务重命名：任务键 + 同文件 checks/commands 引用
        // （跨文件引用需 CLI 树模型，明确降配——见 rename.rs 证据注释）。
        if is_plugin_yaml(doc) {
            return match rename::task_rename(&doc.text, at.line as usize, at.character, new_name) {
                Some((_task, edits)) => {
                    let mapped: Vec<TextEdit> = edits
                        .into_iter()
                        .map(|(line, start, end, text)| TextEdit {
                            range: Range::new(
                                Position::new(line as u32, start),
                                Position::new(line as u32, end),
                            ),
                            text,
                        })
                        .collect();
                    Ok(vec![(doc.path.clone(), mapped)])
                }
                None => Err(Error::Invalid(
                    "光标不在 plugin.yaml 的 tasks.<name> 任务键上，或新名非法".into(),
                )),
            };
        }
        let root = host::project_of(&doc.path)
            .and_then(|p| p.root().ok())
            .unwrap_or_default();
        rename::CatalogRename {
            refs: CatalogRefs { root },
        }
        .rename(doc, at, new_name)
    }
}

/// rename-policy（API 1.27，宿主 #13628）：`rename-policy-provider` 导出。
/// 判定逻辑在 [`rename_policy::check`]（纯函数，单测钉死各分支）。
impl RenamePolicyProvider for Main {
    fn rename_veto(&mut self, doc: &Document, at: Position) -> RenamePolicyDecision {
        rename_policy::check(doc, at, None)
    }

    fn validate_name(&mut self, doc: &Document, at: Position, new_name: &str) -> Option<String> {
        match rename_policy::check(doc, at, Some(new_name)) {
            RenamePolicyDecision::Rejected(reason) => Some(reason),
            _ => None,
        }
    }
}

impl openidea_plugin::inlay_hints::InlayHints for Main {
    fn inlay_hints(
        &mut self,
        doc: &Document,
        _range: Range,
    ) -> Vec<openidea_plugin::inlay_hints::InlayHint> {
        if outdated::config_kind(&doc.path) == Some(outdated::ConfigKind::LibsToml) {
            return outdated::cached_hints_for(
                &doc.path,
                outdated::ConfigKind::LibsToml,
                &doc.text,
                &|_| None,
            );
        }
        if !is_amper_file(doc) || is_plugin_yaml(doc) {
            return Vec::new();
        }
        let mut hints = {
            let handle = host::project_of(&doc.path);
            let read = move |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            inlays::hints_for(doc, Box::new(read))
        };
        if is_module_yaml(doc) {
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            hints.extend(outdated::cached_hints_for(
                &doc.path,
                outdated::ConfigKind::ModuleYaml,
                &doc.text,
                &read,
            ));
        }
        hints
    }
}

/// Search Everywhere 自定义类目接线（API 1.13 `searchCategories`）：全部读取
/// 走本工程 `Project::read_file` / `Project::find_files` 与 catalogrefs 的
/// `search_text`；查询阶段只读文件，绝不启动任务/进程（Command 目标只在
/// 用户选中后由宿主执行）。
impl openidea_plugin::search::SearchProvider for Main {
    fn search(
        &mut self,
        category: &str,
        query: &str,
        limit: u32,
        ctx: &Invocation,
    ) -> Result<openidea_plugin::search::SearchPage, Error> {
        let project = ctx.project();
        let root = project
            .as_ref()
            .and_then(|p| p.root().ok())
            .map(|r| norm_root(&r))
            .unwrap_or_default();
        let read_project = project;
        let read: search::ReadFn = std::rc::Rc::new(move |p: &str| {
            let p = p.replace('\\', "/");
            read_project.as_ref().and_then(|pj| pj.read_file(&p).ok())
        });
        let find_project = ctx.project();
        let find: search::FindFn = std::rc::Rc::new(move |glob: &str, cap: u32| {
            find_project
                .as_ref()
                .and_then(|pj| pj.find_files(glob, cap).ok())
                .unwrap_or_default()
        });
        let source = search::ProjectSearchSources::new(root, read, find);
        let result = openidea_plugin::search::SearchProvider::search(
            &mut search::CatalogSearch { source },
            category,
            query,
            limit,
            ctx,
        );
        match &result {
            Ok(page) => eprintln!(
                "[kc-search] category={category} query={query:?} items={} has_more={}",
                page.items.len(),
                page.has_more
            ),
            Err(e) => eprintln!("[kc-search] category={category} query={query:?} failed: {e:?}"),
        }
        result
    }
}

/// Task-action type folding for `plugin.yaml`
/// (`AmperTaskActionTypeFoldingBuilder` parity, verdict §2 row 28 可做):
/// `action: !<qualified.Name>` tag lines fold; the host renders the
/// placeholder. Declared under `contributes.providers kinds = ["folding"]`.
impl openidea_plugin::language_features::LanguageFeatures for Main {
    fn folding(&mut self, doc: &Document) -> Vec<openidea_plugin::language_features::FoldRange> {
        if doc.language != "yaml" || !is_plugin_yaml(doc) {
            return Vec::new();
        }
        pluginschema::fold_ranges(&doc.text)
            .into_iter()
            .map(
                |(start_line, end_line, kind)| openidea_plugin::language_features::FoldRange {
                    start_line,
                    end_line,
                    kind: kind.to_string(),
                },
            )
            .collect()
    }

    /// P2 run entry points: gutter run/test markers on `module.yaml` (official
    /// AmperJvmMain/Test line-marker producer parity, module-level: a marker
    /// on the `product:` / `product.type` / `test-settings` lines starts the
    /// module's exported run/test configuration via the declared
    /// `run-kotlin` / `test-kotlin` commands, which resolve the config from
    /// the marker's file path). Per-class producers need Kotlin PSI and are
    /// descoped (feasibility-verdict run-entry rows). Declared under
    /// `contributes.providers kinds += ["gutter-actions"]`. The icon is the
    /// line-marker `run` alias — the API has no separate test alias (wit
    /// providers.wit: navigate/implemented/implementing/run only); the
    /// tooltip and command disambiguate.
    fn gutter_actions(
        &mut self,
        doc: &Document,
    ) -> Vec<openidea_plugin::language_features::GutterAction> {
        use openidea_plugin::language_features::GutterAction;
        if doc.language != "yaml" || !is_module_yaml(doc) {
            return Vec::new();
        }
        let Ok(m) = model::parse_module_yaml(&doc.text, &doc.path) else {
            return Vec::new();
        };
        runconfigs::gutter_markers(&m, &doc.text)
            .into_iter()
            .map(|g| GutterAction {
                line: g.line,
                icon: Some("run".into()),
                tooltip: format!(
                    "{} Kotlin Toolchain module '{}'",
                    if g.test { "Test" } else { "Run" },
                    m.id
                ),
                command: if g.test { "test-kotlin" } else { "run-kotlin" }.into(),
                argument: Some(doc.path.clone()),
            })
            .collect()
    }

    /// Plugin settings inline code lenses (`AmperPluginSettingsCodeVisionProvider`
    /// parity): one "Go to plugin settings class" lens per key of the
    /// top-level `plugins:` mapping in module.yaml / templates; the click
    /// runs the declared `kotlin-toolchain.open-location` command with the
    /// resolved `pluginInfo.settingsClass` declaration as `path:line`
    /// (SDK `code-lenses` channel has no tooltip and no direct PSI
    /// navigation — the tooltip deviation is documented in codevision.rs).
    /// Declared under `contributes.providers kinds += ["code-lenses"]`.
    fn code_lenses(&mut self, doc: &Document) -> Vec<openidea_plugin::language_features::CodeLens> {
        use openidea_plugin::language_features::CodeLens;
        if doc.language != "yaml" || !codevision::is_module_like_file(&doc.path) {
            return Vec::new();
        }
        let handle = host::project_of(&doc.path);
        let root = handle
            .as_ref()
            .and_then(|pj| pj.root().ok())
            .unwrap_or_default();
        let find = |glob: &str, limit: u32| {
            handle
                .as_ref()
                .and_then(|pj| pj.find_files(glob, limit).ok())
                .unwrap_or_default()
        };
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        codevision::plugin_settings_lenses(
            &root,
            doc.path.as_str(),
            doc.text.as_str(),
            &find,
            &read,
        )
        .into_iter()
        .map(|l| CodeLens {
            range: Range::new(Position::new(l.line, l.start), Position::new(l.line, l.end)),
            title: "Go to plugin settings class".into(),
            command: console_view::OPEN_LOCATION_COMMAND.into(),
            argument: Some(l.target),
        })
        .collect()
    }
}

impl DiagnosticsProvider for Main {
    fn diagnostics(&mut self, doc: &Document) -> Vec<openidea_plugin::Diagnostic> {
        if doc.language == "kotlin" {
            // Plugin-side offline syntax fallback for .kt documents.
            return kotlinnav::check_kotlin(&doc.text);
        }
        if doc.language != "yaml" {
            return Vec::new();
        }
        // Exact file-name match (any separator), case-insensitive per official
        // FileUtilsKt.isAmperFile — a path like `my-module.yaml` must not be
        // treated as `module.yaml`.
        let file = doc.path.rsplit(['/', '\\']).next().unwrap_or("");
        let file = file.to_ascii_lowercase();
        if file == "module.yaml" {
            // 内建别名门控沿 apply 链求值（与 CLI 判定权一致）；求值器内聚
            // memoize——逐别名重复 IPC 读会撞宿主 500ms 硬超时（8fdcfc8 教训）。
            let dir = std::path::Path::new(&doc.path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            let (feature_state, compose_version) =
                completion::chain_alias_gates(&doc.text, root.clone(), dir.clone(), &read);
            // Host context for the three offline P1 inspections: catalog
            // entries, project.yaml modules list, and source-folder presence.
            let project_text = read(&format!("{}/project.yaml", root.trim_end_matches('/')));
            let project_modules = project_text
                .as_ref()
                .map(|t| diagnostics_check::parse_project_modules(t));
            let module_dir_rel = if project_text.is_some() {
                let d = dir.trim_end_matches('/');
                let r = root.trim_end_matches('/');
                if d == r {
                    Some(String::new())
                } else {
                    d.strip_prefix(&format!("{r}/")).map(str::to_string)
                }
            } else {
                None
            };
            let mut catalog_entries: Vec<(String, String)> = Vec::new();
            for (name, extract) in [
                (
                    "catalog.yaml",
                    &quickfix::catalog_gav_yaml as &dyn Fn(&str) -> Vec<(String, String)>,
                ),
                ("libs.versions.toml", &quickfix::catalog_gav_toml),
            ] {
                let p = format!("{}/{}", root.trim_end_matches('/'), name);
                if let Some(text) = read(&p) {
                    for (k, g) in extract(&text) {
                        if !catalog_entries.iter().any(|(ek, _)| *ek == k) {
                            catalog_entries.push((k, g));
                        }
                    }
                }
            }
            let source_dir = dir.trim_end_matches('/').to_string();
            let check_source = |names: &[String]| -> bool {
                let Some(pj) = handle.as_ref() else {
                    // No project handle: cannot verify -> do not false-report.
                    return true;
                };
                names
                    .iter()
                    .any(|n| pj.exists(&format!("{source_dir}/{n}")).unwrap_or(false))
            };
            let stat = |p: &str| {
                handle
                    .as_ref()
                    .and_then(|pj| pj.stat(p).ok().map(|s| s.kind))
            };
            let find_files = |glob: &str, limit: u32| {
                handle
                    .as_ref()
                    .and_then(|pj| pj.find_files(glob, limit).ok())
                    .unwrap_or_default()
            };
            let cli_ver = completion::cli_version_for(&root, &read);
            let cli_major_minor = format!("{}.{}", cli_ver.0, cli_ver.1);
            let ctx = diagnostics_check::ModuleContext {
                catalog_entries: &catalog_entries,
                project_modules: project_modules.as_deref(),
                module_dir_rel: module_dir_rel.as_deref(),
                has_source_folder: Some(&check_source),
                project_root: Some(root.as_str()),
                module_dir: Some(dir.as_str()),
                read_file: Some(&read),
                stat: Some(&stat),
                cli_version: Some(cli_major_minor.as_str()),
                find_files: Some(&find_files),
            };
            let mut out = diagnostics_check::check_module_yaml_with_context(
                &doc.text,
                &feature_state,
                &compose_version,
                Some(&ctx),
            );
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
            out.extend(wrapper_diagnostics(
                &root,
                &read,
                wrappernet::cached_latest_version().as_deref(),
            ));
            // 宿主 API 1.27：诊断镜像为文件横幅（缺失→set，消除→clear）。
            notices::sync_wrapper_notices(&doc.path, &out);
            // Official isPathIgnored: suppress "module not in project" for
            // ignored prefixes (per-project list in host storage).
            if let Some(rel) = module_dir_rel.as_deref() {
                let ignored = quickfix::parse_ignored_modules(
                    host::storage::get(&ignored_modules_key(&root))
                        .ok()
                        .flatten()
                        .as_deref(),
                );
                if quickfix::is_path_ignored(rel, &ignored) {
                    out.retain(|d| d.code.as_deref() != Some("module-not-in-project"));
                }
            }
            out
        } else if file == "project.yaml" {
            // Batch B2 project rules: fs-backed module-path resolution via
            // Project::stat (skipped when the host project is unavailable).
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            let root_dir = std::path::Path::new(&doc.path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            type StatBox<'a> = Box<dyn Fn(&str) -> Option<openidea_plugin::FileKind> + 'a>;
            let stat: Option<StatBox<'_>> = handle.as_ref().map(|pj| {
                let f = move |p: &str| pj.stat(p).ok().map(|s| s.kind);
                Box::new(f) as StatBox<'_>
            });
            let stat_ref = stat
                .as_deref()
                .map(|f| f as &dyn Fn(&str) -> Option<openidea_plugin::FileKind>);
            type FindBox<'a> = Box<dyn Fn(&str, u32) -> Vec<String> + 'a>;
            let find_files: Option<FindBox<'_>> = handle.as_ref().map(|pj| {
                let f = move |glob: &str, limit: u32| {
                    pj.find_files(glob, limit).ok().unwrap_or_default()
                };
                Box::new(f) as FindBox<'_>
            });
            let find_ref = find_files
                .as_deref()
                .map(|f| f as &dyn Fn(&str, u32) -> Vec<String>);
            let mut out = diagnostics_check::check_project_yaml_with_context(
                &doc.text,
                Some(root_dir.as_str()),
                stat_ref,
                find_ref,
            );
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
            out.extend(wrapper_diagnostics(
                &root,
                &read,
                wrappernet::cached_latest_version().as_deref(),
            ));
            // 宿主 API 1.27：诊断镜像为文件横幅（缺失→set，消除→clear）。
            notices::sync_wrapper_notices(&doc.path, &out);
            out
        } else if file == "plugin.yaml" {
            // plugin.yaml is recognized as an Amper file (official
            // isAmperFile). Batch F adds the offline schema diagnostics
            // (pluginschema::check_plugin_yaml) on top of the generic
            // invalid-yaml error.
            let mut out = Vec::new();
            let handle = host::project_of(&doc.path);
            let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
            let root = project_yaml_root_of(&doc.path, &read);
            let parsed = serde_yaml::from_str::<serde_yaml::Value>(&doc.text).is_ok();
            if !parsed {
                out.push(
                    openidea_plugin::Diagnostic::new(
                        Default::default(),
                        openidea_plugin::Severity::Error,
                        "invalid YAML",
                    )
                    .code("invalid-yaml"),
                );
            }
            // Schema checks only make sense on a parseable document; the
            // generic invalid-yaml error above covers the broken case.
            if parsed {
                out.extend(pluginschema::check_plugin_yaml(&doc.text));
                // Task-action tag validation (MissingTaskActionType /
                // InvalidTaskActionType text-level residual): the available
                // set comes from the plugin module's @TaskAction Kotlin
                // declarations (same scanner as the completion provider,
                // cached). Gated on a non-empty set — a scan miss must not
                // produce false errors (see pluginschema deviation note).
                if let Some(pj) = handle.as_ref() {
                    let find = |glob: &str, limit: u32| {
                        pj.find_files(glob, limit).ok().unwrap_or_default()
                    };
                    let generation = pj.generation().ok();
                    let plugin_dir = doc.path.replace('\\', "/");
                    let plugin_dir = plugin_dir
                        .rsplit_once('/')
                        .map(|(d, _)| d.to_string())
                        .unwrap_or_default();
                    let actions = plugincompletion::cached_actions(
                        &root,
                        &plugin_dir,
                        generation,
                        &find,
                        &read,
                    );
                    out.extend(pluginschema::check_plugin_yaml_actions(&doc.text, &actions));
                }
            }
            out
        } else {
            Vec::new()
        }
    }
}

/// Wrapper diagnostics for module.yaml / project.yaml (official JetBrains
/// inspection parity): a project root without wrapper scripts reports
/// "Kotlin Toolchain is not configured" (the official wording). On top of
/// that, our own compatibility check (2026-12-18 user ruling) compares the
/// project's CLI version — the wrapper pin, or the cached global probe —
/// against the 0.15.x schema this plugin models. The cached-probe-only rule
/// keeps diagnostics spawn-free: no `kotlin --version` process is ever
/// started from here.
fn wrapper_diagnostics(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
    latest_cached: Option<&str>,
) -> Vec<openidea_plugin::Diagnostic> {
    let det = wrapper::detect(root, read);
    let mut out = Vec::new();
    if det.bat.is_none() && det.sh.is_none() {
        out.push(
            openidea_plugin::Diagnostic::new(
                Default::default(),
                openidea_plugin::Severity::Warning,
                "Kotlin Toolchain is not configured: no kotlin.bat/kotlin wrapper scripts in \
                 the project root. Use the 'Add Kotlin wrapper scripts' quick fix, or create \
                 the project with `kotlin init`.",
            )
            .code("missing-wrapper"),
        );
        return out;
    }
    let Some((major, minor, _)) = det
        .pinned_version()
        .or_else(completion::cached_cli_version_cached_only)
    else {
        return out;
    };
    const SCHEMA: (u32, u32) = (0, 15);
    // Batch H：storage 缓存里若有在线取到的最新稳定版（带 TTL），把"渠道
    // 上最新的稳定版是多少"附进提示文案。缓存只读——诊断提供方绝不发
    // 起 fetch（50/500ms 预算红线）；host 存取在提供方边界完成（见调用
    // 点），保持本函数可离线单测。
    let latest_note = latest_cached
        .map(|v| format!(" The latest stable release on the distribution channel is {v}."))
        .unwrap_or_default();
    let (sev, code, message) = match (major, minor) {
        SCHEMA => return out,
        (m, n) if (m, n) < SCHEMA => (
            openidea_plugin::Severity::Warning,
            "cli-version-older",
            format!(
                "This project's Kotlin Toolchain is {m}.{n}, but this plugin models the 0.15 \
                 schema: completion may offer keys your CLI rejects. Update the wrapper \
                 scripts (or the global CLI) to 0.15.x.{latest_note}"
            ),
        ),
        (m, n) => (
            openidea_plugin::Severity::Info,
            "cli-version-newer",
            format!(
                "Kotlin Toolchain {m}.{n} is newer than the 0.15 schema this plugin models: \
                 the newest keys may be missing from completion. A matching plugin release \
                 may be available on the Marketplace."
            ),
        ),
    };
    out.push(openidea_plugin::Diagnostic::new(Default::default(), sev, message).code(code));
    out
}

impl openidea_plugin::file_actions::FileActions for Main {
    /// The 'Add Kotlin wrapper scripts' quick fix on module.yaml /
    /// project.yaml documents of a wrapper-less project. Data mode: the
    /// listing carries only title+data (kept cheap — this runs inside the
    /// 50 ms provider budget); [`Self::resolve_file_action`] re-detects the
    /// missing set under the command budget and materializes the Creates.
    fn file_actions(
        &mut self,
        doc: &Document,
        _selection: openidea_plugin::Range,
    ) -> Vec<openidea_plugin::file_actions::FileAction> {
        if !is_amper_file(doc) || is_plugin_yaml(doc) {
            return Vec::new();
        }
        quickfix::with_read_cache(|| {
            let read = |p: &str| quickfix::cached_host_read(p);
            let root = project_yaml_root_of(&doc.path, &read);
            let det = wrapper::detect(&root, &read);
            let mut out = Vec::new();
            if !det.scripts_to_create().is_empty() {
                out.push(wrapper::add_wrapper_action());
            }
            // Batch E：Create/Rename/Delete 形态的官方 quick fix
            // （CreateModuleFix / CreateProjectFileWithModule / RenameTemplateFileFix /
            // InlineAllUsagesAndRemoveTemplate），同通道原子应用。
            out.extend(quickfix::batch_e_file_actions(
                &doc.path, &doc.text, _selection,
            ));
            out
        })
    }

    fn resolve_file_action(
        &mut self,
        doc: &Document,
        action: openidea_plugin::file_actions::FileAction,
    ) -> Result<openidea_plugin::file_actions::FileAction, Error> {
        // P3: OpenAmperProjectFix — data-carried open-project (the resolve
        // pass runs under the command budget; `workspace.open-project` needs
        // no capability per workspace.wit).
        if let Some(root) = action
            .data
            .as_deref()
            .and_then(|d| d.strip_prefix(quickfix::OPEN_PROJECT_DATA_PREFIX))
        {
            let root = root.trim_end_matches('/');
            host::open_project(root, false)?;
            return Ok(action);
        }
        if !wrapper::is_add_wrapper_action(action.data.as_deref()) {
            return Ok(action);
        }
        let handle = host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        let root = project_yaml_root_of(&doc.path, &read);
        let det = wrapper::detect(&root, &read);
        let missing = det.scripts_to_create();
        // Batch H：先尝试在线取最新稳定版并盖章模板（官方 ConfigureAmperFix
        // 链路），任一环节失败即回退内嵌稳定模板——绝不给用户空结果。两段
        // GET 各 2s 超时，处于 resolve 的 5s command budget 内；结果经会话
        // + storage 缓存记忆化。
        Ok(openidea_plugin::file_actions::FileAction {
            operations: wrappernet::wrapper_operations(&missing, &wrappernet::net_fetch),
            ..action
        })
    }
}

/// Task 15：项目根归一化。宿主传 `workspace_root.to_string_lossy()`
/// （Windows 原生反斜杠、可能带尾分隔符），SDK `Project::root()` 返回
/// IPC 形式（wit_host.rs:1141：paths reach plugins in IPC form `/` on
/// Windows）——精确比较永不相等，必须先归一化再比。
pub(crate) fn norm_root(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

impl ExecutionConfigurations for Main {
    fn execution_configurations(
        &mut self,
        project_root: &str,
    ) -> Vec<PluginExecutionConfiguration> {
        // The export callback only reads project files; window APIs are forbidden here.
        let projects = host::projects().unwrap_or_default();
        // Only the project matching `project_root`（归一化后比较）; never fall
        // back to another project's files (a mismatched root yields an empty list).
        let wanted = norm_root(project_root);
        let project = match projects.iter().find(|p| {
            p.root().ok().as_ref().map(|r| norm_root(r)).as_deref() == Some(wanted.as_str())
        }) {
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

impl views::Views for Main {
    /// 宿主拉取式渲染：打开/刷新视图时才执行（无后台轮询）。两个视图 id
    /// （kotlin-modules / kotlin-dependency-tree）在 plugin.toml 里共享同一个
    /// view group，是右侧同一个工具窗的两个页签。单次 ≈ 一次
    /// read_project 的 IPC 读；有展开的模块节点时附加：catalog 两文件各
    /// 一次读 + 每展开模块一次 module.yaml 读（单趟，毫秒级，守 500ms 预算）。
    fn render(
        &mut self,
        view: &str,
        _viewport: Option<Viewport>,
        ctx: &Invocation,
    ) -> Result<View, Error> {
        if view == depview::VIEW_ID {
            // 「已打开页签」代理：宿主只在显示该页签时拉取渲染，记录
            // (root, view) 供配置保存后的自动重跑判定（warmup 模块注释）。
            if let Some(project) = ctx.project()
                && let Ok(root) = project.root()
            {
                warmup::note_render(view, &root);
            }
            return Ok(depview::render_view(ctx));
        }
        if view == showview::VIEW_ID {
            if let Some(project) = ctx.project()
                && let Ok(root) = project.root()
            {
                warmup::note_render(view, &root);
            }
            return Ok(showview::render_view(ctx));
        }
        if view != moduletree::VIEW_ID {
            return Ok(View::message(&format!("unknown view: {view}")));
        }
        Ok(moduletree::render_view(ctx))
    }

    /// 模块视图事件：HTML 页面消息（open-module / show-deps / sync /
    /// show-view / toggle / refresh）转交 [`moduletree::handle_message`]；
    /// 旧树事件保持兼容：双击模块节点 → 打开 module.yaml 并停靠 product 行
    /// （0-based 行号，宿主实测生效）；展开/收起 → storage 更新 + refresh
    /// 重拉；refresh 按钮 → 重拉。Select 联动与节点级 run 经核实 SDK 无通道
    /// （moduletree.rs 头注释），不做。
    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if view == dashboard::TAB_ID {
            return dashboard::handle(view, event, ctx, &mut self.cli_update_notify);
        }
        if view == depview::VIEW_ID {
            return depview::handle(view, event, ctx);
        }
        if view == showview::VIEW_ID {
            return showview::handle(view, event, ctx);
        }
        if view != moduletree::VIEW_ID {
            return Ok(());
        }
        match event {
            ViewEvent::Activate(key) => {
                let Some(project) = ctx.project() else {
                    return Ok(());
                };
                let root = project.root().ok().unwrap_or_default();
                if let Some(yaml) = moduletree::module_yaml_of(&key, &root) {
                    let line = project
                        .read_file(&yaml.replace('\\', "/"))
                        .ok()
                        .and_then(|text| model::parse_module_yaml(&text, "module.yaml").ok())
                        .and_then(|m| m.product_span.map(|s| s.line));
                    let _ = host::open_location(&yaml, line.unwrap_or(0), 0);
                }
            }
            ViewEvent::Expand(key) => {
                let root = ctx
                    .project()
                    .and_then(|p| p.root().ok())
                    .unwrap_or_default();
                moduletree::set_expanded_for(&root, &key, true);
                host::refresh_view(view);
            }
            ViewEvent::Collapse(key) => {
                let root = ctx
                    .project()
                    .and_then(|p| p.root().ok())
                    .unwrap_or_default();
                moduletree::set_expanded_for(&root, &key, false);
                host::refresh_view(view);
            }
            ViewEvent::Button(id) if id == "refresh" => host::refresh_view(view),
            ViewEvent::Message(text) => moduletree::handle_message(view, &text, ctx)?,
            _ => {}
        }
        Ok(())
    }
}

register_plugin!(
    // code_actions 随 providers arm 导出（__providers_exports 内含 code_actions fn），
    // 宏无独立 code_actions 分支（Task 7 trait 签名核实结论）。
    Main,
    providers,
    diagnostics,
    execution_configurations,
    // Test tree + Rerun Failed Tests: consumes the teamcity/pretty output of
    // module test configurations (`framework = "plugin"`).
    test_results,
    // 文件级 quick-fix（创建/重命名/删除）：wrapper 缺失一键补齐。宿主按
    // contributes.providers 的 code-actions kind 列出（与 code_actions 同列）。
    file_actions,
    hover,
    inlay_hints,
    rename,
    // rename-policy（API 1.27）：rename-policy-provider 导出（veto + 提交时
    // 名称校验，宿主在 prepare/rename 前强制调用）。
    rename_policy,
    // plugin.yaml task-action tag folding + module.yaml gutter run markers
    // (declared under contributes.providers kinds = ["folding", "gutter-actions"]).
    language_features,
    // P2 run entry points: Run Anything `kotlin ...` lines (official
    // AmperRunAnythingProvider parity, help command `kotlin`).
    run_anything,
    // Batch G：跨文件关联图（Find Usages / Rename 由图谱驱动，无需
    // references export——feasibility-verdict §2 #15/#23 裁定）。
    indexing,
    // 编辑器页签标题（API 1.26）：module.yaml 页签 `module.yaml (<模块名>)`。
    editor_tab_title,
    views,
    // Batch 3：Search Everywhere 自定义类目（`searchCategories`）。
    search,
    // Batch 8：提交前检查（`[[contributes.commitChecks]]`）导出 `commit-checker`。
    commit_checks,
    // Batch 9：内置 MCP 服务器工具（`[[contributes.mcpTools]]`）导出 `mcp-provider`。
    mcp
);

// ---- Task 14: Run/Test Kotlin (current module) ----

/// 「Run/Test Kotlin (current module)」：从命令目标文件（gutter 参数优先，
/// projectView 选中的路径次之，退化为当前编辑器文件）向上找最近
/// `module.yaml` 定模块，再用 `host::start_run` 启动本插件导出的对应
/// run/test 配置。找不到模块或配置不存在时 notify Info，不报错打断。
fn run_kotlin(ctx: &Invocation, test: bool, arg: Option<&str>) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("run/test needs an open project window")?;
    let root = project.root().ok().unwrap_or_default();
    let read = |p: &str| project.read_file(p).ok();
    // Search Everywhere task items pass the exported configuration id as `arg`
    // (host executes the declared command with its arg after selection).
    // Gutter markers pass the marker's own module.yaml path instead, which
    // still resolves through the current-module path below.
    if let Some(arg) = arg
        .map(str::trim)
        .filter(|s| runconfigs::looks_like_config_id(s))
    {
        let configs = runconfigs::configurations_for(&root, &read);
        let found = configs
            .into_iter()
            .find(|c| c.launch.config.id == arg)
            .map(|c| c.launch.config);
        match found {
            Some(cfg) if cfg.test == test => match host::start_run(&cfg.id, &[], false) {
                Ok(run_id) => return Ok(Some(format!("started {} ({run_id})", cfg.id))),
                Err(e) => {
                    host::notify(
                        NotificationLevel::Info,
                        "Kotlin Toolchain",
                        &format!("Failed to start {}: {e}", cfg.id),
                    );
                    return Ok(None);
                }
            },
            Some(_) => {
                host::notify(
                    NotificationLevel::Info,
                    "Kotlin Toolchain",
                    &format!(
                        "Configuration '{arg}' is a {} configuration; use the matching run/test command",
                        if test { "run" } else { "test" }
                    ),
                );
                return Ok(None);
            }
            None => {
                host::notify(
                    NotificationLevel::Info,
                    "Kotlin Toolchain",
                    &format!("No Kotlin Toolchain configuration '{arg}' in this project"),
                );
                return Ok(None);
            }
        }
    }
    // Gutter markers pass the marker's own module.yaml path as the argument;
    // it pins the module independently of the current selection.
    let path = arg
        .map(str::to_string)
        .or_else(|| ctx.selected_paths().first().cloned())
        .or_else(|| ctx.editor().map(|e| e.path()))
        .unwrap_or_default();
    match runconfigs::config_id_for_file(&root, &path, &read, test) {
        Some((_, config_id)) => match host::start_run(&config_id, &[], false) {
            Ok(run_id) => Ok(Some(format!("started {config_id} ({run_id})"))),
            // 展示真实错误：此分支是 start_run 本身失败（程序缺失/被拒等），
            // 旧文案「没有可用的 {kind} 配置」与事实相反——配置存在才会走到
            // start_run（2026-12-18 wrapper 批修正）。
            Err(e) => {
                host::notify(
                    NotificationLevel::Info,
                    "Kotlin Toolchain",
                    &format!("Failed to start {config_id}: {e}"),
                );
                Ok(None)
            }
        },
        None => {
            host::notify(
                NotificationLevel::Info,
                "Kotlin Toolchain",
                "No Kotlin Toolchain module found (no module.yaml upward from the selection)",
            );
            Ok(None)
        }
    }
}

/// Project read access for the Run Anything export: the host passes the
/// project root (same string as `Project::root()`); resolve it to a project
/// handle and memoize every `read_file` — `configurations_for` re-reads each
/// module.yaml (compose chain) and the Run Anything budget is 300 ms.
fn run_anything_read(project: &str) -> Option<(String, impl Fn(&str) -> Option<String>)> {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
    let want = norm(project);
    let handle = host::project_of(project).or_else(|| {
        host::projects()
            .unwrap_or_default()
            .into_iter()
            .find(|p| norm(&p.root().unwrap_or_default()) == want)
    })?;
    let cache: std::cell::RefCell<HashMap<String, Option<String>>> =
        std::cell::RefCell::new(HashMap::new());
    Some((want.clone(), move |p: &str| {
        cache
            .borrow_mut()
            .entry(p.to_string())
            .or_insert_with(|| handle.read_file(p).ok())
            .clone()
    }))
}

/// Normalized (IPC-form, no trailing separator) project root.
fn root_normalized(project: &str) -> String {
    project.replace('\\', "/").trim_end_matches('/').to_string()
}

/// P2 run entry points: Run Anything (Ctrl Ctrl) provider for the declared
/// `kotlin` prefix (plugin.toml `[[contributes.runAnything]]`). Suggestions
/// are the project's exported run/test configurations as `kotlin <args>`
/// command lines ([`runconfigs::run_anything_items`]); running parses the
/// line back ([`runconfigs::parse_run_anything_line`]) and starts the
/// matching configuration via `host::start_run` — the same path as the
/// Run/Test Kotlin commands. Official parity: `AmperRunAnythingProvider`
/// (help command `kotlin`, aliases `./kotlin` / `kotlin.bat` — the host
/// takes a single prefix, so plain `kotlin`).
impl openidea_plugin::RunAnything for Main {
    fn suggest(
        &mut self,
        project: &str,
        _prefix: &str,
        text: &str,
    ) -> Vec<openidea_plugin::RunAnythingItem> {
        let Some((_root, read)) = run_anything_read(project) else {
            return Vec::new();
        };
        runconfigs::run_anything_items(&root_normalized(project), &read, text)
            .into_iter()
            .map(|e| openidea_plugin::RunAnythingItem {
                label: e.label,
                detail: e.detail,
                line: Some(e.line),
            })
            .collect()
    }

    fn run(&mut self, project: &str, _prefix: &str, line: &str) -> bool {
        let Some((module, kind)) = runconfigs::parse_run_anything_line(line) else {
            // Not a line this plugin understands: leave it to the IDE's other
            // entries and finally the shell.
            return false;
        };
        let Some((root, read)) = run_anything_read(project) else {
            return false;
        };
        let project = crate::model::read_project(&root, &read);
        let Some(m) = project.modules.iter().find(|m| m.id == module) else {
            host::notify(
                NotificationLevel::Info,
                "Kotlin Toolchain",
                &format!("No Kotlin Toolchain module '{module}' in this project"),
            );
            return false;
        };
        let config_id = runconfigs::config_id_for(m, kind);
        match host::start_run(&config_id, &[], false) {
            Ok(_) => true,
            // A failed call still claims the line so it never falls through to
            // the shell (wit run-anything-provider contract).
            Err(e) => {
                host::notify(
                    NotificationLevel::Info,
                    "Kotlin Toolchain",
                    &format!("Failed to start {config_id}: {e}"),
                );
                true
            }
        }
    }
}

/// 只订阅配置文件：非配置文件改动不应唤醒插件刷新状态。
pub const SUBSCRIBE_GLOBS: [&str; 3] = ["**/module.yaml", "**/project.yaml", "**/*.toml"];
/// The configuration files whose changes trigger a status refresh.
const CONFIG_FILES: [&str; 3] = ["project.yaml", "module.yaml", "catalog.yaml"];

/// True when `path` is one of the configuration files and lies inside `root`
/// (`\` and `/` are both accepted as separators).
fn touches_config(path: &str, root: &str) -> bool {
    let path = path.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let file = path.rsplit('/').next().unwrap_or("");
    CONFIG_FILES.contains(&file) && (root.is_empty() || path.starts_with(&format!("{root}/")))
}

/// True when `path` is a file whose change can alter the plugin's dynamic run
/// configuration set: `module.yaml` (module added/removed/changed) or
/// `project.yaml`. Catalog (`catalog.yaml`) and version-catalog `*.toml`
/// changes only affect completion keys, not run configurations.
fn touches_run_config(path: &str, root: &str) -> bool {
    let path = path.replace('\\', "/");
    let root = root.trim_end_matches('/');
    let file = path.rsplit('/').next().unwrap_or("");
    (file == "module.yaml" || file == "project.yaml")
        && (root.is_empty() || path.starts_with(&format!("{root}/")))
}

impl Main {
    /// Schedules the debounced automatic outdated-dependency check for `path`
    /// when the file actually declares dependency versions (keeps unrelated
    /// config-file events timer-free).
    fn arm_outdated_check(&mut self, path: &str) {
        let path = path.replace('\\', "/");
        if outdated::config_kind(&path).is_none() {
            return;
        }
        let Some(project) = host::project_of(&path) else {
            return;
        };
        let Ok(text) = project.read_file(&path) else {
            return;
        };
        let read = |p: &str| project.read_file(p).ok();
        if outdated::extract_refs_for_path(&path, &text, &read).is_empty() {
            return;
        }
        self.pending_update_check = Some(path);
        if let Err(e) = host::schedule(outdated::OUTDATED_TIMER_ID, outdated::OUTDATED_DEBOUNCE_MS)
        {
            eprintln!("[kc-outdated] schedule failed: {e}");
        }
    }

    /// Arms the one-time CLI update auto-check for the project containing a
    /// config file open / restored-tab focus. Projects already checked in this
    /// process are skipped; the 250 ms timer keeps the host call budget.
    fn arm_cli_update_check(&mut self, path: &str) {
        let path = path.replace('\\', "/");
        let file = path.rsplit('/').next().unwrap_or("");
        if !matches!(file, "project.yaml" | "module.yaml" | "libs.versions.toml") {
            return;
        }
        for project in host::projects().unwrap_or_default() {
            let Ok(root) = project.root() else {
                continue;
            };
            let root = norm_root(&root);
            if !path.starts_with(&format!("{root}/"))
                || self.cli_update_notify.is_project_checked(&root)
            {
                continue;
            }
            if let Err(e) =
                host::schedule(cliupdate::CLI_UPDATE_TIMER_ID, cliupdate::CLI_OPEN_DELAY_MS)
            {
                eprintln!("[kc-cliupdate] schedule failed: {e}");
            }
            break;
        }
    }
}

impl Plugin for Main {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        // File-change events drive the status refresh; requires `events`.
        // 精确 glob 订阅：宿主只派发匹配配置文件的改动，非配置文件不唤醒插件。
        let _ = host::subscribe_paths("files-changed", &SUBSCRIBE_GLOBS);
        // F6: save-debounced CLI diagnostic forwarding listens to config
        // file saves (debounced via host::schedule in handle_events).
        let _ = host::subscribe_paths("file-saved", &DIAG_SAVE_GLOBS);
        // Project Structure auto-sync: the first config-file open per project
        // applies the contribution once (wit events has no project-opened
        // kind; file-opened supports path globs, wit events.subscribe-paths).
        // libs.versions.toml is included for the outdated-dependency check.
        let _ = host::subscribe_paths("file-opened", &FILE_OPEN_GLOBS);
        // Restored-session open trigger: the host restores tabs without firing
        // `file-opened`, but the workbench reports the active editor path at
        // startup and on every active-editor change (frontend trackActiveFile,
        // src/features/plugins/bridge.ts:53-65) -> plugin_set_active_file
        // (crates/ide-host/src/plugins/commands.rs:270-281) ->
        // WorkbenchEvent::EditorFocused (crates/ide-host/src/plugins/mod.rs:
        // 2462-2466). subscribe-paths rejects editor-focused (event_paths.rs:
        // 35-39), so subscribe unfiltered; handle_events filters config files.
        // plugin.toml declares `on-event:editor-focused` so the event reaches
        // the plugin before first activation after a restart (events.wit:29-31).
        let _ = host::subscribe(EventKind::EditorFocused);
        // 右侧工具窗后台预热：window-focused（窗口聚焦/打开/切工程，订阅
        // 时宿主对当前窗口补发一次，API 1.26）触发 per-root 去抖预热；
        // editor-focused（上方已有订阅）在 handle_events 里走同一条预热
        // 管线。settings-changed（API 1.4）用于取消已调度未执行的预热。
        let _ = host::subscribe(EventKind::WindowFocused);
        let _ = host::subscribe(EventKind::SettingsChanged);
        // P2①：控制台 ERROR/WARN 着色 + file:line:col 链接规则。best-effort：
        // 规则被拒绝（如宿主不支持）不应阻断 activate 其余初始化。
        let _ = console_view::install();
        // 项目树图标：聚合全部打开工程整集推送（best-effort，宿主 <1.8 拒绝
        // 时 eprintln 诊断不影响其余功能）。
        fileicons::refresh_all();
        Ok(())
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        for event in events {
            match event {
                Event::FilesChanged(batch) => {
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
                            // Batch 7：依赖树视图的 CLI 输出快照失效，下次打开/
                            // 刷新时重跑 `kotlin show dependencies`。
                            depview::invalidate_cache(&root);
                            // Show 视图：CLI 输出快照失效，下次打开/刷新时重跑。
                            showview::invalidate_cache(&root);
                            // Kotlin Modules 工具窗：树数据随配置文件变化刷新
                            // （best-effort，视图未打开时宿主忽略）。
                            host::refresh_view(moduletree::VIEW_ID);
                            // 项目树图标：module.yaml 增删/产品变化 → 目录图标整集
                            // 重推（内置 memo，内容未变时零宿主调用）。
                            fileicons::refresh_all();
                            // run.refresh-configurations：module.yaml/project.yaml
                            // 增删改会改变动态运行配置集合，通知宿主异步重列，
                            // 无需重启宿主。宿主侧对同一项目的快速重复调用自动
                            // 合并（coalesced），突发批量事件无需插件侧去抖。
                            // catalog.yaml / *.toml 只影响补全键表，不影响配置集合。
                            if batch
                                .created
                                .iter()
                                .chain(&batch.modified)
                                .chain(&batch.removed)
                                .any(|path| touches_run_config(path, &root))
                                && let Err(e) = host::refresh_run_configurations(Some(&project))
                            {
                                eprintln!("[kc-run] refresh run configurations failed: {e}");
                            }
                            // 配置保存后自动重跑（Settings ②，warmup::rerun
                            // 2 秒去抖后只对已打开页签后台重跑 CLI）。
                            warmup::note_config_change(&root);
                        }
                    }
                }
                Event::FileSaved(path) if touches_structure(path) => {
                    // Project Structure auto-sync (Q1): coalesce save bursts
                    // by re-arming the same timer id, 2 s after the last
                    // config-file save.
                    if let Err(e) = host::schedule(STRUCT_SAVE_TIMER_ID, STRUCT_SAVE_DEBOUNCE_MS) {
                        eprintln!("[kc-structure] schedule debounce failed: {e}");
                    }
                    // 配置保存后自动重跑（Settings ②）：与 FilesChanged 同一
                    // 去抖管线（file-saved 与 files-changed 可能都触发，同一
                    // root 在待办集合里去重）。
                    warmup::note_config_change_for_path(path);
                    // F6: coalesce save bursts by re-arming the same timer id.
                    if let Err(e) = host::schedule(DIAG_FORWARD_TIMER_ID, DIAG_DEBOUNCE_MS) {
                        eprintln!("[kc-diag] schedule debounce failed: {e}");
                    }
                    self.arm_outdated_check(path);
                }
                Event::FileSaved(path) => {
                    // F6: coalesce save bursts by re-arming the same timer id.
                    if let Err(e) = host::schedule(DIAG_FORWARD_TIMER_ID, DIAG_DEBOUNCE_MS) {
                        eprintln!("[kc-diag] schedule debounce failed: {e}");
                    }
                    self.arm_outdated_check(path);
                }
                Event::FileOpened(path) => {
                    // Sync status bar item: republish the opened project's
                    // cached state, or hide it when the project is not a
                    // Toolchain project (one probe per root, then cached).
                    projectstructure::refresh_status_for_path(path);
                    // Open-time apply (Q1): once per project session, armed by
                    // the first project.yaml/module.yaml open. wit events has
                    // no project-opened kind, so config-file opens stand in
                    // for it.
                    if touches_structure(path) {
                        arm_structure_open_sync(path);
                    }
                    self.arm_outdated_check(path);
                    self.arm_cli_update_check(path);
                    // 后台预热（Settings ①）：聚焦的文件所属工程根进入去抖
                    // 预热队列（window-focused 已覆盖窗口切换；这里补编辑器
                    // 内切文件的路径反查入口）。
                    warmup::request_for_path(path);
                }
                Event::EditorFocused(Some(path)) => {
                    // Sync status bar item: same open/focus refresh as
                    // file-opened, covering restored tabs and non-Toolchain
                    // projects (whose files never match the config globs).
                    projectstructure::refresh_status_for_path(path);
                    // Restored-session open trigger: the host restores tabs
                    // without firing `file-opened`; focusing a restored
                    // project.yaml/module.yaml (active editor at startup)
                    // still delivers `editor-focused` with that path.
                    if touches_structure(path) {
                        arm_structure_open_sync(path);
                    }
                    self.arm_outdated_check(path);
                    self.arm_cli_update_check(path);
                    // 后台预热（Settings ①）：与 file-opened 同一入口。
                    warmup::request_for_path(path);
                }
                Event::Timer(id) if id == cliupdate::CLI_UPDATE_TIMER_ID => {
                    for project in host::projects().unwrap_or_default() {
                        let Ok(root) = project.root() else {
                            continue;
                        };
                        let root = norm_root(&root);
                        if self.cli_update_notify.take_auto_check_project(&root) {
                            cliupdate::auto_check_project(&project, &mut self.cli_update_notify);
                        }
                    }
                }
                Event::Timer(id) if id == outdated::OUTDATED_TIMER_ID => {
                    if let Some(path) = self.pending_update_check.take()
                        && let Some(project) = host::project_of(&path)
                    {
                        outdated::auto_check_file(&project, &path, &mut self.outdated_notify);
                    }
                }
                Event::Timer(id) if id == showview::LOAD_TIMER_ID => {
                    // Kotlin Show 视图后台加载：render 缓存未命中时调度，
                    // 这里跑当前报表的 CLI 并刷新视图（渲染永不阻塞）。
                    showview::load_current_tab(ctx);
                }
                Event::Timer(id) if id == depview::DEP_LOAD_TIMER_ID => {
                    // Kotlin Dependencies 视图后台加载：render 缓存未命中
                    // 时调度（骨架屏），这里跑记忆查询的 CLI 并刷新视图。
                    depview::load_pending(ctx);
                }
                Event::Timer(id) if id == warmup::WARMUP_TIMER_ID => {
                    // 工具窗后台预热：跑去抖窗口内累积的全部 (root, view)
                    // 待办（Settings ① 开关，见 warmup 模块注释）。
                    warmup::run();
                }
                Event::Timer(id) if id == warmup::RERUN_TIMER_ID => {
                    // 配置保存后自动重跑（Settings ②）：只对已打开页签
                    // （render 代理）失效缓存并后台重跑。
                    warmup::rerun();
                }
                Event::Other { kind, .. } if kind == "window-focused" => {
                    // 窗口聚焦/打开/切工程（订阅时宿主补发当前窗口）：该
                    // 窗口工程根的工具窗预热请求（去抖去重后等效单次）。
                    let roots: Vec<String> = ctx
                        .project()
                        .and_then(|p| p.root().ok())
                        .map(|r| vec![r])
                        .unwrap_or_else(|| {
                            host::projects()
                                .unwrap_or_default()
                                .iter()
                                .filter_map(|p| p.root().ok())
                                .collect()
                        });
                    warmup::request_roots(&roots);
                }
                Event::Other { kind, .. } if kind == "settings-changed" => {
                    // Settings 变更：取消已调度未执行的预热（check-at-step
                    // 双保险，见 warmup 模块注释）；自动重跑的待办不清（其
                    // 开关在 rerun 执行时再查）。
                    warmup::on_settings_changed();
                }
                Event::Timer(id) if id == STRUCT_OPEN_TIMER_ID => {
                    // One-time apply per project (roots not yet synced).
                    let _task =
                        host::begin_task("Kotlin Toolchain: syncing project structure", false);
                    for project in host::projects().unwrap_or_default() {
                        let Ok(root) = project.root() else {
                            continue;
                        };
                        if projectstructure::open_synced(&root) {
                            continue;
                        }
                        projectstructure::mark_open_synced(&root);
                        match projectstructure::apply_structure(&project) {
                            Ok((summary, applied)) => {
                                if applied {
                                    projectstructure::notify_auto_success(&project, &summary);
                                }
                                eprintln!(
                                    "[kc-structure] open-time sync {}: {summary}",
                                    if applied { "applied" } else { "skipped" }
                                );
                            }
                            Err(e) => {
                                eprintln!("[kc-structure] open-time sync failed for {root}: {e}");
                                projectstructure::notify_auto_failure(&project, &e);
                            }
                        }
                    }
                }
                Event::Timer(id) if id == STRUCT_SAVE_TIMER_ID => {
                    // Save-debounced re-apply: identical structures are
                    // skipped locally (wit set re-applies on every call).
                    let _task =
                        host::begin_task("Kotlin Toolchain: syncing project structure", false);
                    // Tab titles cache module readable names (pomSettings.name
                    // / directory name); a saved module.yaml may have renamed
                    // the module, so drop the host's cached titles for all
                    // matching open tabs (API 1.26 refresh, host re-asks).
                    for project in host::projects().unwrap_or_default() {
                        if let Err(e) = project.refresh_tab_titles(None) {
                            eprintln!("[kc-tabtitle] refresh failed: {e}");
                        }
                    }
                    for (root, summary) in projectstructure::apply_all_projects() {
                        eprintln!("[kc-structure] save-debounced sync {root}: {summary}");
                    }
                }
                Event::Timer(id) if id == DIAG_FORWARD_TIMER_ID => {
                    run_debounced_cli_forward(ctx);
                }
                _ => {}
            }
        }
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "show-problems" => show_problems(ctx),
            notices::ADD_WRAPPER_COMMAND => notices::add_wrapper_command(ctx, arg),
            "run-kotlin" => run_kotlin(ctx, false, arg),
            "test-kotlin" => run_kotlin(ctx, true, arg),
            console_view::OPEN_LOCATION_COMMAND => open_location_command(ctx, arg),
            "kt-clean" => clean_command(ctx, arg),
            "kt-build" => passthrough_batch(ctx, "kt-build", &["build"], arg, &cli::BUILD_OPTIONS),
            "kt-check" => passthrough_batch(ctx, "kt-check", &["check"], arg, &cli::CHECK_OPTIONS),
            "kt-package" => {
                passthrough_batch(ctx, "kt-package", &["package"], arg, &cli::PACKAGE_OPTIONS)
            }
            "kt-do" => kt_do_command(ctx, arg),
            "kt-publish" => publish_command(ctx, arg),
            "kt-convert" => passthrough_batch(
                ctx,
                "kt-convert",
                &["tool", "convert-project"],
                arg,
                &cli::CONVERT_OPTIONS,
            ),
            "kt-jaeger" => passthrough_batch(
                ctx,
                "kt-jaeger",
                &["tool", "jaeger"],
                arg,
                &cli::JAEGER_OPTIONS,
            ),
            "kt-generate-keystore" => passthrough_batch(
                ctx,
                "kt-generate-keystore",
                &["tool", "generate-keystore"],
                arg,
                &cli::GENERATE_KEYSTORE_OPTIONS,
            ),
            "kt-task" => kt_task_command(ctx, arg),
            "kt-run" => passthrough_batch(ctx, "kt-run", &["run"], arg, &cli::RUN_OPTIONS),
            "kt-test" => passthrough_batch(ctx, "kt-test", &["test"], arg, &cli::TEST_OPTIONS),
            "kt-show-modules" => passthrough_batch(
                ctx,
                "kt-show-modules",
                &["show", "modules"],
                arg,
                &cli::SHOW_MODULES_OPTIONS,
            ),
            depview::COMMAND_ID => depview::command(ctx, arg),
            id if showview::command_for_id(id).is_some() => {
                showview::command(ctx, showview::command_for_id(id).unwrap())
            }
            dashboard::COMMAND_ID => dashboard::command(ctx),
            "kt-show-settings" => passthrough_batch(
                ctx,
                "kt-show-settings",
                &["show", "settings"],
                arg,
                &cli::SHOW_SETTINGS_OPTIONS,
            ),
            "kt-show-dependencies" => passthrough_batch(
                ctx,
                "kt-show-dependencies",
                &["show", "dependencies"],
                arg,
                &cli::SHOW_DEPENDENCIES_OPTIONS,
            ),
            "kt-show-tasks" => passthrough_batch(
                ctx,
                "kt-show-tasks",
                &["show", "tasks"],
                arg,
                &cli::NO_OPTIONS,
            ),
            "kt-show-checks" => passthrough_batch(
                ctx,
                "kt-show-checks",
                &["show", "checks"],
                arg,
                &cli::SHOW_REPORT_OPTIONS,
            ),
            "kt-show-commands" => passthrough_batch(
                ctx,
                "kt-show-commands",
                &["show", "commands"],
                arg,
                &cli::SHOW_REPORT_OPTIONS,
            ),
            "kt-init" => kt_init_command(ctx, arg),
            "kt-new" => kt_new_command(ctx, arg),
            // P3 薄封装批（2026-12-21）：剩余官方命令面，全部经
            // batch_command/passthrough_batch 开 ProcessLog 日志页签。
            "kt-consent" => kt_consent_command(ctx, arg),
            "kt-ide-commonize" => passthrough_batch(
                ctx,
                "kt-ide-commonize",
                &["ide-integration", "commonize-native-distribution"],
                arg,
                &cli::PROJECT_LAYOUT_OPTIONS,
            ),
            "kt-ide-generate-klibs" => passthrough_batch(
                ctx,
                "kt-ide-generate-klibs",
                &["ide-integration", "generate-klibs"],
                arg,
                &cli::IDE_GENERATE_KLIBS_OPTIONS,
            ),
            "kt-ide-manage-xcode" => passthrough_batch(
                ctx,
                "kt-ide-manage-xcode",
                &["ide-integration", "manage-xcode"],
                arg,
                &cli::PROJECT_LAYOUT_OPTIONS,
            ),
            "kt-ide-prepare-compose-resources" => passthrough_batch(
                ctx,
                "kt-ide-prepare-compose-resources",
                &["ide-integration", "prepare-compose-resources"],
                arg,
                &cli::PROJECT_LAYOUT_OPTIONS,
            ),
            "kt-update" => {
                passthrough_batch(ctx, "kt-update", &["update"], arg, &cli::UPDATE_OPTIONS)
            }
            "kt-jdk-jstack" => jdk_tool_command(ctx, "kt-jdk-jstack", "jstack", arg),
            "kt-jdk-jmap" => jdk_tool_command(ctx, "kt-jdk-jmap", "jmap", arg),
            "kt-jdk-jps" => jdk_tool_command(ctx, "kt-jdk-jps", "jps", arg),
            "kt-jdk-jcmd" => jdk_tool_command(ctx, "kt-jdk-jcmd", "jcmd", arg),
            "kt-klib" => kt_klib_command(ctx, arg),
            "kt-xcode-integration" => passthrough_batch(
                ctx,
                "kt-xcode-integration",
                &["tool", "xcode-integration"],
                arg,
                &cli::PROJECT_LAYOUT_OPTIONS,
            ),
            "kt-install-lsp" => lsinstall::install_command(),
            "kt-new-module" => newmodule::new_module_command(ctx),
            "kt-generate-module-skeleton" => skeleton::generate_skeleton_command(ctx, arg),
            "kt-sync-structure" => projectstructure::sync_command(ctx),
            klibs::COMMAND_ID => klibs::klibs_search_command(ctx, arg),
            outdated::COMMAND_CHECK_ID => {
                outdated::check_updates_command(ctx, arg, false, false, &mut self.outdated_notify)
            }
            outdated::COMMAND_CHECK_ALL_ID => {
                outdated::check_updates_command(ctx, arg, true, true, &mut self.outdated_notify)
            }
            outdated::COMMAND_UPGRADE_ID => outdated::upgrade_command(ctx, arg),
            conflicts::COMMAND_ID => conflicts::find_conflicts_command(ctx),
            cliupdate::COMMAND_CHECK_ID => {
                cliupdate::check_command(ctx, arg, &mut self.cli_update_notify)
            }
            cliupdate::COMMAND_UPDATE_WRAPPER_ID => cliupdate::update_wrapper_command(ctx, arg),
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
    ctx.project()
        .ok_or(format!("{id} needs an open project window"))?;
    let title = format!("kotlin {}", args.join(" "));
    host::open_log_tab(
        id,
        &title,
        &openidea_plugin::details::ProcessLog::new(cli::KOTLIN_PROGRAM, args),
    )?;
    Ok(Some(format!("opened {title}")))
}

/// P10-W2C/D1-2：`kt-clean` 补官方 clean 选项。arg 约定：空 → `clean`；
/// `old` → `clean --old --dry-run`（官方唯一 dry 语义、风险最低组合）；
/// 其余按 [`cli::CLEAN_OPTIONS`] 官方选项表透传（--shared/--all/
/// --older-than-days 等互斥与取值由 CLI 自身裁决）。
fn clean_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    match arg.map(str::trim).filter(|s| !s.is_empty()) {
        None => batch_command(ctx, "kt-clean", &["clean"]),
        Some("old") => batch_command(ctx, "kt-clean", &["clean", "--old", "--dry-run"]),
        Some(opts) => {
            passthrough_batch(ctx, "kt-clean", &["clean"], Some(opts), &cli::CLEAN_OPTIONS)
        }
    }
}

/// P10-W2C/D1-2：`kt-check` / `kt-package` 等一次性命令批的官方选项透传。
/// arg 为空保持原有零参数形态；非空经官方 [`cli::OptionSpec`] 校验后按序
/// 追加在 base 子命令之后（`-m app -p jvm --format=jar` 均合法）。
fn passthrough_batch(
    ctx: &Invocation,
    id: &str,
    base: &[&str],
    arg: Option<&str>,
    spec: &cli::OptionSpec,
) -> Result<Option<String>, Error> {
    let mut args: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    if let Some(opts) = arg.map(str::trim).filter(|s| !s.is_empty()) {
        args.extend(cli::parse_options(opts, spec).map_err(Error::Invalid)?);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, id, &refs)
}

/// P10-W4C：`kt-do <command> [官方选项…]` —— `kotlin do <command>`（Run a
/// custom command）薄封装。首个 token 是自定义命令的（qualified）名称：
/// 单 token、不以 `-` 开头（清单由官方 `kotlin show commands` 给出，存在性
/// 由 CLI 自身裁决，插件不维护命令表）；其余 token 按 [`cli::DO_OPTIONS`]
/// 官方选项表透传（-m/--module 可重复，--project-dir/--build-dir）。
fn kt_do_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Invalid(
                "kt-do needs an argument: <command> [-m module] (command list: `kotlin show \
             commands`)"
                    .into(),
            )
        })?;
    let (name, opts) = match arg.split_once(char::is_whitespace) {
        Some((n, rest)) => (n, Some(rest.trim())),
        None => (arg, None),
    };
    if name.starts_with('-') {
        return Err(Error::Invalid(format!(
            "kt-do：{name:?} 必须是自定义命令名（不带 - 前缀；清单见 `kotlin show commands`）"
        )));
    }
    let extra = match opts {
        None | Some("") => Vec::new(),
        Some(o) => cli::parse_options(o, &cli::DO_OPTIONS)
            .map_err(|e| Error::Invalid(format!("kt-do：{e}")))?,
    };
    let mut args: Vec<String> = vec!["do".into(), name.into()];
    args.extend(extra);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, "kt-do", &refs)
}

/// Batch D：`kt-task <name> [name…]` —— `kotlin task`（TaskCommand，
/// `hiddenFromHelp = true`）薄封装。task names 是可重复的必需位置参数：
/// 每个 token 校验为单 token、不以 `-` 开头（与 `kt-do` 同一口径；任务
/// 清单见官方 `kotlin show tasks`，存在性由 CLI 自身裁决）。TaskCommand
/// 没有选项，`NO_OPTIONS` 空表保证拒绝任何 `-` 开头 token。
fn kt_task_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| Error::Invalid("kt-task needs at least one <task-name> argument".into()))?;
    for name in arg.split_whitespace() {
        if name.starts_with('-') {
            return Err(Error::Invalid(format!(
                "kt-task：{name:?} 必须是 task 名（不带 - 前缀；清单见 `kotlin show tasks`）"
            )));
        }
    }
    let mut args: Vec<String> = vec!["task".into()];
    args.extend(arg.split_whitespace().map(String::from));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, "kt-task", &refs)
}

/// P3 薄封装批：`kt-consent <give|revoke|show>` —— `kotlin
/// data-collection-consent` 的三个官方子命令（2026-12-21 `--help`
/// 实测，give/revoke/show 均无选项）。subcommand 必填且逐一枚举校验，
/// 其余一律拒绝。
fn kt_consent_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let sub = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Invalid("kt-consent needs an argument: give | revoke | show".into())
        })?;
    match sub {
        "give" | "revoke" | "show" => {
            batch_command(ctx, "kt-consent", &["data-collection-consent", sub])
        }
        other => Err(Error::Invalid(format!(
            "kt-consent：{other:?} 不是官方子命令（give | revoke | show）"
        ))),
    }
}

/// P3 薄封装批：`kt-jdk-<tool> [tool_arguments…]` —— `kotlin tool jdk
/// jstack|jmap|jps|jcmd` 薄封装（2026-12-21 `--help` 实测：除 help 外
/// 无选项，tool_arguments 经 `--` 分隔符透传）。arg 为空保持零参数形态
/// （CLI 自行打印 usage）。
fn jdk_tool_command(
    ctx: &Invocation,
    id: &str,
    tool: &str,
    arg: Option<&str>,
) -> Result<Option<String>, Error> {
    let mut args: Vec<String> = vec!["tool".into(), "jdk".into(), tool.into()];
    if let Some(rest) = arg.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--".into());
        args.extend(rest.split_whitespace().map(String::from));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, id, &refs)
}

/// P3 薄封装批：`kt-klib [--kotlin-version <v>] -- [klib_arguments…]` ——
/// `kotlin tool klib` 薄封装（2026-12-21 `--help` 实测）。`--` 前的选项
/// 按 [`cli::KLIB_OPTIONS`] 校验透传，`--` 后的 klib 位置参数原样透传。
fn kt_klib_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    // token 级切分：第一个裸 `--` token 之前按 KLIB_OPTIONS 校验，
    // 之后全部是 klib 位置参数（避免 `--target-dir` 内部的 `--` 被误切）。
    let toks: Vec<&str> = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.split_whitespace().collect())
        .unwrap_or_default();
    let sep = toks.iter().position(|t| *t == "--");
    let (opt_toks, tool_toks) = match sep {
        Some(i) => (&toks[..i], &toks[i + 1..]),
        None => (toks.as_slice(), [].as_slice()),
    };
    let mut args: Vec<String> = vec!["tool".into(), "klib".into()];
    if !opt_toks.is_empty() {
        args.extend(cli::parse_options(&opt_toks.join(" "), &cli::KLIB_OPTIONS)?);
    }
    if !tool_toks.is_empty() {
        args.push("--".into());
        args.extend(tool_toks.iter().map(|s| s.to_string()));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, "kt-klib", &refs)
}

/// P10-W2C/D1-1 + F3：`kt-publish <repository-id> [官方 publish 选项…]` —
/// 官方 publish 薄封装。repository-id 取首个 token 直接透传（内置
/// `mavenCentral` / `mavenGoogle`、iOS 特殊 id `testflight`、以及模块
/// `repositories` 自定义 id 一律由 CLI 接受）；其后的选项按官方
/// [`cli::PUBLISH_OPTIONS`]（`-m/--module` 可重复、`--transitive` /
/// `--non-transitive`）校验透传。App Store Connect 凭据（ASC 三环境变量 /
/// 交互向导）完全不进插件：本命令不读不设任何环境变量，凭据留宿主进程环境
/// 与 CLI 交互。
fn publish_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Invalid(
                "kt-publish needs a repository-id argument (mavenCentral | mavenGoogle | \
                 testflight | custom repository id from module repositories)"
                    .into(),
            )
        })?;
    let (repo, opts) = match arg.split_once(char::is_whitespace) {
        Some((r, rest)) => (r, Some(rest.trim())),
        None => (arg, None),
    };
    let mut args: Vec<String> = vec!["publish".into(), repo.into()];
    if let Some(opts) = opts.filter(|o| !o.is_empty()) {
        args.extend(
            cli::parse_options(opts, &cli::PUBLISH_OPTIONS)
                .map_err(|e| Error::Invalid(format!("kt-publish：{e}")))?,
        );
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    batch_command(ctx, "kt-publish", &refs)
}

/// Task 4（P5）+ P10-W2C/D1-3：`kt-init` —— `kotlin init` 薄封装。arg
/// 二选一：①模板 id（四模板枚举校验，清单来自本机 `kotlin init --help`
/// 实测）→ `init --from-template <t> --target-dir <工程根> --no-git
/// --no-ai`；②官方脚手架选项（--target-platform / --project-id / --agent
/// 等，经 [`cli::INIT_OPTIONS`] 校验透传），使 Compose MPP 参数化流程
/// 可达。非交互合规在 [`scaffold_command`] 收口。退出码/stderr 语义见
/// [`scaffold_result`]（Task 2/P6 判定：非零必失败、stderr 原样透传）。
fn kt_init_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    const TEMPLATES: [&str; 4] = [
        "jvm-cli",
        "kotlin-multiplatform-library",
        "ktor-server",
        "spring-boot-kotlin",
    ];
    let arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Invalid(
                "kt-init needs an argument: a template id (jvm-cli | kotlin-multiplatform-library \
             | ktor-server | spring-boot-kotlin) or official scaffold options \
             (--target-platform android --project-id org.example.x --agent claude)"
                    .into(),
            )
        })?;
    let project = ctx
        .project()
        .ok_or("kt-init needs an open project window")?;
    let root = project.root().unwrap_or_default();
    if root.is_empty() {
        return Err(Error::Invalid("kt-init：无法确定工程目录".into()));
    }
    let cmd = if TEMPLATES.contains(&arg) {
        cli::kotlin_init_command(arg, &root)
    } else {
        let extra = cli::parse_options(arg, &cli::INIT_OPTIONS).map_err(|e| {
            Error::Invalid(format!(
                "kt-init：{arg:?} 既不是合法模板 id（{}）也不是官方脚手架选项（{e}）",
                TEMPLATES.join(" | ")
            ))
        })?;
        // 用户显式给了 --target-dir 时以用户值为准，不再重复追加插件注入
        // 的工程根（官方 InitCommand 的 --target-dir 语义）。
        let user_target_dir = extra
            .iter()
            .any(|a| a == "--target-dir" || a.starts_with("--target-dir="));
        let target_dir = if user_target_dir {
            None
        } else {
            Some(root.as_str())
        };
        scaffold_command(&["init"], target_dir, &extra)
    };
    let out = host::run_command(&cmd, Some(&project), None)?;
    scaffold_result("init", arg, &root, out)
}

/// P10-W2C/D1-3：`kt-new <project-path> [官方脚手架选项…]` —— 官方
/// `kotlin new`（在新目录创建、目录名推导项目名）薄封装；首个 token 是
/// project-path，其余按 [`cli::NEW_OPTIONS`] 校验透传（无 `--target-dir`）。与 kt-init 共用
/// 非交互合规与结果语义。
fn kt_new_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let arg = arg
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            Error::Invalid(
                "kt-new needs an argument: <project-path> [official scaffold options, e.g. \
             --target-platform android --agent claude]"
                    .into(),
            )
        })?;
    let project = ctx.project().ok_or("kt-new needs an open project window")?;
    let (path, opts) = match arg.split_once(char::is_whitespace) {
        Some((p, rest)) => (p, Some(rest.trim())),
        None => (arg, None),
    };
    let extra = match opts {
        None | Some("") => Vec::new(),
        Some(opts) => cli::parse_options(opts, &cli::NEW_OPTIONS)
            .map_err(|e| Error::Invalid(format!("kt-new：{e}")))?,
    };
    let cmd = scaffold_command(&["new", path], None, &extra);
    let out = host::run_command(&cmd, Some(&project), None)?;
    scaffold_result("new", path, path, out)
}

/// `kotlin init/new` 参数收口（P10-W2C/D1-3 非交互合规）：base + --target-dir + 透传选项。
/// 收口规则：插件恒补 no-git 抑制 git 初始化；用户未给 agent 类或 no-ai 类选项
/// 时补 --no-ai（官方非交互模式必须给二者之一）。
fn scaffold_command(
    base: &[&str],
    target_dir: Option<&str>,
    extra: &[String],
) -> openidea_plugin::host::Command {
    let mut args: Vec<String> = base.iter().map(|s| s.to_string()).collect();
    if let Some(d) = target_dir {
        args.push("--target-dir".into());
        args.push(d.into());
    }
    let has_agent = extra
        .iter()
        .any(|a| a == "--agent" || a.starts_with("--agent="));
    let has_no_ai = extra.iter().any(|a| a == "--no-ai");
    let has_no_git = extra.iter().any(|a| a == "--no-git");
    args.extend(extra.iter().cloned());
    if !has_no_git {
        args.push("--no-git".into());
    }
    if !has_agent && !has_no_ai {
        args.push("--no-ai".into());
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    cli::kotlin_host_command(&refs)
}

/// Task 2（P6）结果判定语义，init/new 共用：非零退出必失败（stderr 原样
/// 透传）；零退出且 stderr 非空视为成功，stderr 原文带警告前缀并入文案。
fn scaffold_result(
    sub: &str,
    subject: &str,
    target: &str,
    out: openidea_plugin::ProcessOutput,
) -> Result<Option<String>, Error> {
    if out.status.unwrap_or(1) != 0 {
        return Err(Error::Invalid(format!(
            "kotlin {sub} 失败（status {:?}）：\n{}",
            out.status, out.stderr
        )));
    }
    if out.stderr.is_empty() {
        Ok(Some(format!("kotlin {sub} {subject} → {target} done")))
    } else {
        Ok(Some(format!(
            "kotlin {sub} {subject} → {target} done（警告）：\n{}",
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
    let root = ctx
        .project()
        .and_then(|p| p.root().ok())
        .unwrap_or_default();
    let path = parsed.path.replace('\\', "/");
    let absolute =
        if !path.starts_with('/') && path.as_bytes().get(1) != Some(&b':') && !root.is_empty() {
            format!("{root}/{path}")
        } else {
            path
        };
    host::open_location(&absolute, parsed.line, parsed.column)?;
    Ok(Some(format!(
        "opened {absolute}:{}:{}",
        parsed.line, parsed.column
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    // P10 R2：原 src/testing.rs helper 内联（testing.rs 随 P10 移除面删除）。
    /// 多数测试 app 模块的标准 module.yaml 内容。
    const APP_MODULE_YAML: &str = "product: jvm/app\n";
    /// 多数测试 lib 模块的标准 module.yaml 内容。
    const LIB_MODULE_YAML: &str = "product: jvm/library\n";

    /// project.yaml 内容：`modules:` 列表，每条 `  - {entry}`。
    /// entry 为模块声明原文（多模块形如 `//app`；个别用例为 `app`）。
    fn project_yaml(entries: &[&str]) -> String {
        let mut out = String::from("modules:\n");
        for entry in entries {
            out.push_str("  - ");
            out.push_str(entry);
            out.push('\n');
        }
        out
    }

    /// 在 mock 宿主上构造标准多模块 mock 工程：`{root}/project.yaml` 以
    /// `//{dir}` 形式列出模块，并为每个模块写 `{root}/{dir}/module.yaml`。
    fn mock_project(
        mock: &openidea_plugin::mock::MockHost,
        root: &str,
        modules: &[(&str, &str)],
    ) -> (String, String) {
        let entries: Vec<String> = modules.iter().map(|(dir, _)| format!("//{dir}")).collect();
        let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
        mock.add_file(&format!("{root}/project.yaml"), &project_yaml(&refs));
        for (dir, yaml) in modules {
            mock.add_file(&format!("{root}/{dir}/module.yaml"), yaml);
        }
        let first = modules.first().map_or(String::new(), |(dir, _)| {
            format!("{root}/{dir}/module.yaml")
        });
        (root.to_string(), first)
    }

    #[test]
    fn project_yaml_lists_entries_one_per_line() {
        assert_eq!(project_yaml(&["//app"]), "modules:\n  - //app\n");
        assert_eq!(
            project_yaml(&["//app", "//lib"]),
            "modules:\n  - //app\n  - //lib\n"
        );
        assert_eq!(project_yaml(&["app"]), "modules:\n  - app\n");
    }

    // ---- wrapper 诊断（2026-12-18 wrapper 批）----

    const STABLE_WRAPPER_BAT: &str = "@echo off\r\nset kotlin_cli_version=0.15.0\r\n";
    const OLD_WRAPPER_SH: &str = "#!/bin/sh\nkotlin_cli_version=0.14.1\n";
    const NEW_WRAPPER_SH: &str = "#!/bin/sh\nkotlin_cli_version=0.16.0\n";

    fn diag_codes(ds: &[openidea_plugin::Diagnostic]) -> Vec<&str> {
        ds.iter().map(|d| d.code.as_deref().unwrap_or("")).collect()
    }

    #[test]
    fn diagnostics_report_missing_wrapper_scripts() {
        let read = |_p: &str| -> Option<String> { None };
        let ds = wrapper_diagnostics("/proj", &read, None);
        assert_eq!(diag_codes(&ds), vec!["missing-wrapper"]);
        assert_eq!(ds[0].severity, openidea_plugin::Severity::Warning);
    }

    #[test]
    fn wrapper_diagnostics_gate_version_hints_on_the_schema_anchor() {
        // Stable pin (0.15) → no version hint: it matches the modeled schema.
        let read = |p: &str| {
            let n = p.replace('\\', "/");
            if n.ends_with("kotlin.bat") {
                Some(STABLE_WRAPPER_BAT.into())
            } else {
                None
            }
        };
        assert!(wrapper_diagnostics("/proj", &read, None).is_empty());
        // Older pin (0.14) → Warning (completion may offer keys the CLI rejects).
        let read = |p: &str| {
            let n = p.replace('\\', "/");
            if n.ends_with("/kotlin") {
                Some(OLD_WRAPPER_SH.into())
            } else {
                None
            }
        };
        let ds = wrapper_diagnostics("/proj", &read, None);
        assert_eq!(diag_codes(&ds), vec!["cli-version-older"]);
        // Newer pin (0.16) → Info (newest keys may be missing from completion).
        let read = |p: &str| {
            let n = p.replace('\\', "/");
            if n.ends_with("/kotlin") {
                Some(NEW_WRAPPER_SH.into())
            } else {
                None
            }
        };
        let ds = wrapper_diagnostics("/proj", &read, None);
        assert_eq!(ds.len(), 1);
        assert_eq!(ds[0].severity, openidea_plugin::Severity::Info);
    }

    #[test]
    fn wrapper_diagnostics_append_cached_latest_version_note() {
        // Batch H: the storage-cached (never fetched here) latest stable
        // version enriches the older-version hint text.
        let read = |p: &str| {
            let n = p.replace('\\', "/");
            if n.ends_with("/kotlin") {
                Some(OLD_WRAPPER_SH.into())
            } else {
                None
            }
        };
        let ds = wrapper_diagnostics("/proj", &read, Some("0.16.0"));
        assert_eq!(diag_codes(&ds), vec!["cli-version-older"]);
        assert!(
            ds[0].message.contains("0.16.0"),
            "the note must carry the cached version: {}",
            ds[0].message
        );
        // No cache → no note, message unchanged.
        let ds = wrapper_diagnostics("/proj", &read, None);
        assert!(!ds[0].message.contains("latest stable"));
    }

    // ---- Batch H：runtime wrapper fetch（官方 ConfigureAmperFix 链路）----

    const H_META: &str = r#"<metadata><versioning><versions>
      <version>0.15.0</version><version>0.16.0-dev-4721</version>
    </versions></versioning></metadata>"#;
    const H_SHA: &str = "b1bbd3fa495771d4c0f1f35ad45d2457efbde68b0b4dadaa98cf8790db45e3f0\n";
    const H_META_URL: &str = "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/maven-metadata.xml";
    const H_SHA_URL: &str = "https://cache-redirector.jetbrains.com/maven/ultimate-public/org/jetbrains/kotlin/kotlin-cli/0.15.0/kotlin-cli-0.15.0-dist.tgz.sha256";

    fn h_document(path: &str) -> openidea_plugin::providers::Document {
        openidea_plugin::providers::Document {
            path: path.into(),
            language: "yaml".into(),
            version: 1,
            text: "product: {}\n".into(),
        }
    }

    fn h_resolve_with(
        mock: &openidea_plugin::mock::MockHost,
    ) -> Vec<openidea_plugin::file_actions::FileOperation> {
        let _ = mock;
        let mut m = Main::default();
        let doc = h_document("/proj/module.yaml");
        use openidea_plugin::file_actions::FileActions as _;
        let resolved = m
            .resolve_file_action(&doc, wrapper::add_wrapper_action())
            .expect("resolves");
        resolved.operations
    }

    #[test]
    fn add_wrapper_resolve_fetches_and_stamps_the_latest_stable_version() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product:\n  type: lib\n");
        mock.on_fetch(move |req: &openidea_plugin::HttpRequest| {
            if req.url == H_META_URL {
                Ok(openidea_plugin::HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: H_META.as_bytes().to_vec(),
                })
            } else if req.url == H_SHA_URL {
                Ok(openidea_plugin::HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: H_SHA.as_bytes().to_vec(),
                })
            } else {
                Err(openidea_plugin::Error::Denied("net".into()))
            }
        });
        wrappernet::reset_session_cache();
        let ops = h_resolve_with(&mock);
        assert_eq!(ops.len(), 2, "both scripts for a wrapper-less project");
        for op in &ops {
            if let openidea_plugin::file_actions::FileOperation::Create { text, .. } = op {
                assert!(
                    text.contains("kotlin_cli_version=0.15.0"),
                    "stamped with the fetched stable version"
                );
            }
        }
        wrappernet::reset_session_cache();
    }

    #[test]
    fn add_wrapper_resolve_falls_back_to_the_embedded_templates() {
        // Net capability absent (user did not grant it) → the fetch is
        // denied and the embedded byte-identical stable templates ship —
        // the quick fix never leaves the user without an action.
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product:\n  type: lib\n");
        wrappernet::reset_session_cache();
        let ops = h_resolve_with(&mock);
        assert_eq!(ops.len(), 2);
        for op in &ops {
            if let openidea_plugin::file_actions::FileOperation::Create { text, .. } = op {
                assert!(
                    text.contains(
                        "b1bbd3fa495771d4c0f1f35ad45d2457efbde68b0b4dadaa98cf8790db45e3f0"
                    ),
                    "embedded stable pin kept"
                );
            }
        }
        wrappernet::reset_session_cache();
    }

    #[test]
    fn unknown_command_errors() {
        let host = openidea_plugin::mock::MockHost::install();
        let err = Main::default()
            .run_command("nope", &host.invocation(), None)
            .unwrap_err();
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
        m.activate(&mock.context("springeye.kotlin-toolchain"))
            .unwrap();

        // 着色规则：ERROR 红、WARN 黄，整行；条数 ≤100、pattern ≤512 字节。
        let rules = mock.console_rules();
        assert!(rules.len() <= 100);
        let err_rule = rules
            .iter()
            .find(|r| r.pattern == "ERROR")
            .expect("ERROR rule");
        assert_eq!(err_rule.foreground.as_deref(), Some("red"));
        assert!(err_rule.whole_line);
        let warn_rule = rules
            .iter()
            .find(|r| r.pattern == "WARN")
            .expect("WARN rule");
        assert_eq!(warn_rule.foreground.as_deref(), Some("yellow"));
        assert!(warn_rule.whole_line);

        // 链接规则：file:line:col → open-location 命令，参数模板捕获三组。
        let links = mock.console_links();
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].command, console_view::OPEN_LOCATION_COMMAND);
        assert_eq!(
            links[0].argument.as_deref(),
            Some(console_view::LINK_ARGUMENT)
        );
        assert!(links[0].pattern.len() <= 512);
        // 共享子集合规：无命名组（`(?P<` / `(?<`）、无 lookaround（`(?=`/`(?!`）、
        // 无反向引用（`\1`）、无 POSIX 类（`[[:`）。
        let p = &links[0].pattern;
        assert!(
            !p.contains("(?P<") && !p.contains("(?<") && !p.contains("(?=") && !p.contains("(?!")
        );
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
            .run_command(
                console_view::OPEN_LOCATION_COMMAND,
                &mock.invocation(),
                Some(":12:5"),
            )
            .unwrap();
        assert!(out.is_none());
        assert!(mock.opened_locations().is_empty());
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("无法解析跳转参数"))
        );
    }

    #[test]
    fn open_location_command_without_arg_errors() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        let mut m = Main::default();
        let err = m
            .run_command(
                console_view::OPEN_LOCATION_COMMAND,
                &mock.invocation(),
                None,
            )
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
        let result = m
            .run_command("show-problems", &mock.invocation(), None)
            .unwrap();
        assert_eq!(result.as_deref(), Some("published 3 diagnostics"));
        let diags = mock.diagnostics();
        let file = diags
            .get("/proj/src/main.kt")
            .expect("diagnostics published");
        assert_eq!(file.len(), 3);
        assert!(
            file.iter()
                .any(|d| d.severity == Severity::Error && d.range.start.line == 1)
        );
        assert!(
            file.iter()
                .any(|d| d.severity == Severity::Warning && d.range.start.line == 4)
        );
        // The command really ran `kotlin build` inside the project.
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
    }

    /// kt-install-lsp：未装 + 授权齐 → 写脚本并 open_log_tab 委托宿主执行。
    /// F6/F7: forwarded CLI diagnostics carry the official DiagnosticId when
    /// the printed wording maps, the snippet pointer span as the range end,
    /// and fall back to `cli-forward` only for unmapped messages.
    #[test]
    fn show_problems_uses_official_id_and_snippet_span() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
        mock.set_project_root(Some("/proj"));
        let fixture = [
            "    ╭─ WARNING: Unknown property `foo`",
            "    │ → app/module.yaml:3:3 (app)",
            "    │",
            "  3 │ foo: bar",
            "    │   ⌃⌃⌃",
            "    ╰─",
            "    ╭─ ERROR: something completely unmapped",
            "    │ → app/module.yaml:5:1 (app)",
            "    │",
            "  5 │ x",
            "    │ ⌃",
            "    ╰─",
        ]
        .join("\n");
        mock.on_process("kotlin", move |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: fixture.clone(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let result = m
            .run_command("show-problems", &mock.invocation(), None)
            .unwrap();
        assert_eq!(result.as_deref(), Some("published 2 diagnostics"));
        let diags = mock.diagnostics();
        let file = &diags["/proj/app/module.yaml"];
        let mapped = file
            .iter()
            .find(|d| d.message.contains("Unknown property"))
            .unwrap();
        assert_eq!(mapped.severity, Severity::Warning);
        assert_eq!(mapped.code.as_deref(), Some("UnknownProperty"));
        assert_eq!(mapped.range.start, Position::new(2, 2));
        assert_eq!(mapped.range.end, Position::new(2, 5));
        let unmapped = file
            .iter()
            .find(|d| d.message.contains("unmapped"))
            .unwrap();
        assert_eq!(unmapped.code.as_deref(), Some("cli-forward"));
        assert_eq!(unmapped.range.start, Position::new(4, 0));
        assert_eq!(unmapped.range.end, Position::new(4, 1));
    }

    /// A `module.yaml` change burst (created + modified in one batch) triggers
    /// exactly one `refresh_run_configurations` call per project; a toml-only
    /// batch does not refresh (host re-lists dynamic run configurations).
    #[test]
    fn module_change_refreshes_run_configurations_once_per_burst() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "events",
        ]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let batch = Event::FilesChanged(openidea_plugin::FilesChanged {
            project: None,
            generation: None,
            created: vec!["/proj/app/module.yaml".into()],
            modified: vec![
                "/proj/app/module.yaml".into(),
                "/proj/app/module.yaml".into(),
            ],
            removed: vec![],
        });
        m.handle_events(std::slice::from_ref(&batch), &mock.invocation());
        assert_eq!(
            mock.refreshed_run_configurations(),
            vec![Some("/proj".to_string())]
        );
        // A catalog/toml-only change does not alter run configurations.
        let toml = Event::FilesChanged(openidea_plugin::FilesChanged {
            project: None,
            generation: None,
            created: vec![],
            modified: vec!["/proj/gradle/libs.versions.toml".into()],
            removed: vec![],
        });
        m.handle_events(&[toml], &mock.invocation());
        assert_eq!(mock.refreshed_run_configurations().len(), 1);
    }

    /// Tab titles: the save-debounced structure sync drops the host's cached
    /// titles (`refresh_tab_titles(None)`) so renamed modules re-render.
    #[test]
    fn save_debounce_refreshes_tab_titles() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let save = Event::FileSaved("/proj/app/module.yaml".into());
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        m.handle_events(
            &[Event::Timer(STRUCT_SAVE_TIMER_ID.into())],
            &mock.invocation(),
        );
        assert_eq!(mock.tab_title_refreshes(), vec![("/proj".to_owned(), None)]);
    }

    /// The provider trait returns the official title shape through the mock
    /// host's project file reader: `module.yaml (<readable name>)` plus the
    /// tooltip; non-matching files get `None`.
    #[test]
    fn present_tab_serves_title_and_tooltip_via_mock_project() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        use openidea_plugin::editor_tab_title::EditorTabTitleProvider as _;
        let hit = m.present_tab("/proj", "/proj/app/module.yaml");
        assert_eq!(hit.unwrap().title.as_deref(), Some("module.yaml (app)"));
        assert_eq!(
            m.present_tab("/proj", "/proj/project.yaml"),
            None,
            "project.yaml keeps the normal tab (official scope)"
        );
    }

    /// F6: saving a config file arms a 2 s debounce timer; a second save
    /// replaces the same timer; when the timer fires the plugin runs
    /// `kotlin build` inside a task and publishes official-ID diagnostics.
    #[test]
    fn save_debounced_cli_forwarding_publishes_on_timer() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
            "events",
        ]);
        mock.set_project_root(Some("/proj"));
        let fixture = [
            "    ╭─ ERROR: Unknown property `bogus`",
            "    │ → module.yaml:1:1 (app)",
            "    │",
            "  1 │ bogus: 1",
            "    │ ⌃⌃⌃⌃⌃",
            "    ╰─",
        ]
        .join("\n");
        mock.on_process("kotlin", move |args, _stdin| {
            assert_eq!(args, &["build".to_string()]);
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: fixture.clone(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let save = Event::FileSaved("/proj/module.yaml".into());
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        assert_eq!(
            mock.timers().get(DIAG_FORWARD_TIMER_ID),
            Some(&DIAG_DEBOUNCE_MS)
        );
        // Second save before the timer fires re-arms the same timer ids
        // (diag + structure auto-sync + panel rerun), nothing new is scheduled.
        m.handle_events(&[save], &mock.invocation());
        assert_eq!(mock.timers().len(), 3);
        assert!(
            mock.process_runs().is_empty(),
            "debounced until timer fires"
        );
        let ev = mock.fire_timer(DIAG_FORWARD_TIMER_ID).unwrap();
        m.handle_events(&[ev], &mock.invocation());
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].program, "kotlin");
        assert_eq!(runs[0].cwd.as_deref(), Some("/proj"));
        let diags = mock.diagnostics();
        let items = &diags["/proj/module.yaml"];
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].code.as_deref(), Some("UnknownProperty"));
        assert_eq!(items[0].range.start, Position::new(0, 0));
        assert_eq!(items[0].range.end, Position::new(0, 5));
        assert_eq!(mock.tasks().len(), 1);
        assert!(mock.tasks()[0].ended, "task guard must end with the call");
    }

    #[test]
    fn lsp_installer_opens_log_tab() {
        let mock =
            openidea_plugin::mock::MockHost::install().with_capabilities(&["process:powershell"]);
        let mut m = Main::default();
        let result = m
            .run_command("kt-install-lsp", &mock.invocation(), None)
            .unwrap();
        let text = result.expect("hint text");
        assert!(text.contains("369 MB archive"), "start hint: {text}");
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].key, "kt-install-lsp");
        assert_eq!(tabs[0].log.program, "powershell");
        assert!(
            tabs[0]
                .log
                .args
                .iter()
                .any(|a| a.ends_with("install-kotlin-lsp.ps1"))
        );
    }

    /// kt-install-lsp：已有当前版本标记 → 回显已装路径与注册配置，不重复下载。
    #[test]
    fn lsp_installer_is_idempotent() {
        let mock =
            openidea_plugin::mock::MockHost::install().with_capabilities(&["process:powershell"]);
        let dir = openidea_plugin::host::fs::plugin_dir().unwrap();
        let marker = format!("{dir}/.installed-kotlin-lsp-{}", lsinstall::LSP_VERSION);
        openidea_plugin::host::fs::write_file(&marker, "C:\\lsp\\bin\\intellij-server.exe")
            .unwrap();
        let mut m = Main::default();
        let result = m
            .run_command("kt-install-lsp", &mock.invocation(), None)
            .unwrap();
        let text = result.expect("echo text");
        assert!(text.contains("already installed"), "{text}");
        assert!(text.contains("C:\\lsp\\bin\\intellij-server.exe"));
        assert!(text.contains("project.yaml, module.yaml"));
        assert!(mock.log_tabs().is_empty(), "must not re-download");
    }

    /// kt-install-lsp：无 process:powershell 授权 → 输出手动指引（URL + SHA）。
    #[test]
    fn lsp_installer_falls_back_to_manual_hint() {
        let mock = openidea_plugin::mock::MockHost::install();
        let mut m = Main::default();
        let result = m
            .run_command("kt-install-lsp", &mock.invocation(), None)
            .unwrap();
        let text = result.expect("manual hint");
        assert!(text.contains("Manual install"), "{text}");
        assert!(text.contains(lsinstall::ZIP_URL));
        assert!(text.contains(lsinstall::EXPECTED_SHA256));
        assert!(mock.log_tabs().is_empty());
    }

    #[test]
    fn stale_paths_cleared() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "process:kotlin",
            "storage",
        ]);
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
        let result = m
            .run_command("show-problems", &mock.invocation(), None)
            .unwrap();
        assert_eq!(result.as_deref(), Some("published 1 diagnostics"));
        let diags = mock.diagnostics();
        assert!(diags.contains_key("/proj/a.yaml"), "{:?}", diags.keys());
        // MockHost 不记录空集发布，但空集发布会从 map 里移除该路径——
        // 即 publish_diagnostics("/proj/b.yaml", []) 的可观测效果。
        assert!(
            !diags.contains_key("/proj/b.yaml"),
            "stale path must be cleared"
        );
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
        let result = m
            .run_command("show-problems", &mock.invocation(), None)
            .unwrap();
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
        let sel = Range {
            start: Position::new(0, 0),
            end: Position::new(0, 5),
        };
        let actions = m.code_actions(&doc, sel);
        // rename 修复 + missing-product 插入修复（该文本也缺 product）。
        assert_eq!(actions.len(), 2);
        assert!(actions.iter().any(|a| a.title == "Rename to 'product'"));

        let ok = Document {
            text: "product: jvm/lib\n".into(),
            ..doc
        };
        // 官方 AmperExpandShorthandPropertyIntention：标量 product 上 Expand 动作。
        let ok_actions = m.code_actions(&ok, sel);
        let expand = ok_actions
            .iter()
            .find(|a| a.title == "Expand 'product' to full form");
        let edit = &expand
            .expect("scalar product must offer official ExpandShorthand")
            .edits[0]
            .1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.range.end, Position::new(0, 16));
        assert_eq!(edit.text, "product:\n  type: jvm/lib");
    }

    #[test]
    fn mock_editor_completion_and_definition_nonempty() {
        let host = openidea_plugin::mock::MockHost::install();
        // Completion reads go through the project resource (`Project::read_file`),
        // served by the mock's `add_file` map; `project_of` resolves the doc path.
        let root_path = "/ktc-mock-proj";
        host.set_project_root(Some(root_path));
        host.add_file(
            &format!("{root_path}/catalog.yaml"),
            "catalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n",
        );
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
        assert!(
            ls.contains(&"$catalog.".to_string()),
            "refs missing: {ls:?}"
        );
        assert!(
            ls.contains(&"$catalog.ktor".to_string()),
            "keys missing: {ls:?}"
        );
        // Definition jumps into catalog.yaml at the `ktor:` line.
        let locs = m.definition(&doc, Position::new(1, 14));
        assert_eq!(locs.len(), 1);
        assert!(locs[0].path.replace('\\', "/").ends_with("/catalog.yaml"));
        assert_eq!(locs[0].range.start.line, 1);
        // Top-level indent still gives the key table.
        let top = m.completion(&doc, Position::new(0, 0), None);
        assert!(top.iter().any(|i| i.label == "product"));
    }

    /// 模板文件得到补全服务（is_amper_file 放行）+ `//path` 值位补全：
    /// apply 行列模板文件、依赖行列模块目录（find_files 走 mock 的
    /// project_find，project.read 授权内）。
    #[test]
    fn completion_serves_template_files_and_path_values() {
        let host = openidea_plugin::mock::MockHost::install();
        let root_path = "/ktc-tpl-proj";
        host.set_project_root(Some(root_path));
        host.add_file(&format!("{root_path}/project.yaml"), "language: kotlin\n");
        let dep_key = completion::DEP_LIST_KEYS[0];
        let module_text = format!(
            "apply:\n  - //templates/common.module-template.yaml\n\n{}:\n  - //shared\n",
            dep_key
        );
        host.add_file(&format!("{root_path}/module.yaml"), &module_text);
        host.add_file(
            &format!("{root_path}/templates/common.module-template.yaml"),
            "settings:\n  kotlin:\n    version: 2.4.10\n",
        );
        host.add_file(
            &format!("{root_path}/shared/module.yaml"),
            "product: kmp/lib\n",
        );
        let mut m = Main::default();

        // 1. 模板文件本身得到补全服务（顶层键表）。
        let tpl_text = "settings:\n  kotlin:\n    version: 2.4.10\n";
        let tpl_doc = Document {
            path: format!("{root_path}/templates/common.module-template.yaml"),
            language: "yaml".into(),
            version: 1,
            text: tpl_text.to_string(),
        };
        let items = m.completion(&tpl_doc, Position::new(0, 0), None);
        let ls: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        // 顶层键表照常服务（模板自身已写入的键按设计排除，不重复建议）。
        assert!(
            ls.iter().any(|l| l == "product"),
            "template must be served: {ls:?}"
        );

        // 2. apply 行 `- //` → 模板文件候选（完整表：排除被编辑文档——
        // 此处编辑 module.yaml，无排除；// 前缀起算）。
        let doc = Document {
            path: format!("{root_path}/module.yaml"),
            language: "yaml".into(),
            version: 1,
            text: module_text.clone(),
        };
        let items2 = m.completion(&doc, Position::new(1, 6), None);
        let ls2: Vec<String> = items2.iter().map(|i| i.label.clone()).collect();
        assert!(
            ls2.iter()
                .any(|l| l == "//templates/common.module-template.yaml"),
            "apply // candidates: {ls2:?}"
        );

        // 3. 依赖行 `- //` → 模块目录候选。
        let dep_line = module_text
            .lines()
            .position(|l| l.starts_with(&format!("{dep_key}:")))
            .unwrap();
        let items3 = m.completion(&doc, Position::new(dep_line as u32 + 1, 6), None);
        let ls3: Vec<String> = items3.iter().map(|i| i.label.clone()).collect();
        assert!(ls3.iter().any(|l| l == "//shared"), "module dirs: {ls3:?}");

        // 4. project.yaml modules list: `//dir` candidates for module
        // directories not yet listed (AmperModuleDirectoryCompletionProvider).
        let proj_text = "modules:\n  - //shared\n  - //\n";
        let proj_doc = Document {
            path: format!("{root_path}/project.yaml"),
            language: "yaml".into(),
            version: 1,
            text: proj_text.to_string(),
        };
        let items4 = m.completion(&proj_doc, Position::new(2, 5), None);
        let ls4: Vec<String> = items4.iter().map(|i| i.label.clone()).collect();
        assert!(
            !ls4.contains(&"//shared".to_string()),
            "already listed module excluded: {ls4:?}"
        );
        assert!(
            !ls4.contains(&"//".to_string()),
            "root module not suggested: {ls4:?}"
        );
    }

    #[test]
    fn completion_wires_main_class_heuristic_for_jvm_app_only() {
        let mock = openidea_plugin::mock::MockHost::install();
        let root = "/ktc-main-wire";
        mock.set_project_root(Some(root));
        mock.add_file(&format!("{root}/project.yaml"), "modules:\n  - //app\n");
        mock.add_file(&format!("{root}/app/module.yaml"), "product: jvm/app\n");
        mock.add_file(
            &format!("{root}/app/src/main.kt"),
            "package com.example\n\nfun main() {\n}\n",
        );
        mock.add_file(
            &format!("{root}/app/src@jvm/Entry.kt"),
            "package com.example.jvm\nsuspend fun main() {}\n",
        );
        // Java candidates (AmperJavaMainClassCompletionProvider heuristic)
        // merge into the same list.
        mock.add_file(
            &format!("{root}/app/src/JavaApp.java"),
            "package com.example;\n\npublic class JavaApp {\n    public static void main(String[] args) {\n    }\n}\n",
        );
        let text = "product: jvm/app\nsettings:\n  jvm:\n    mainClass: ";
        let doc = Document {
            path: format!("{root}/app/module.yaml"),
            language: "yaml".into(),
            version: 1,
            text: text.to_string(),
        };
        let mut m = Main::default();
        let items = m.completion(&doc, Position::new(3, 15), None);
        let ls: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert!(
            ls.contains(&"com.example.MainKt".to_string()),
            "mainClass completion must offer MainKt: {ls:?}"
        );
        assert!(
            ls.contains(&"com.example.jvm.EntryKt".to_string()),
            "src@jvm main class must be offered: {ls:?}"
        );
        assert!(
            ls.contains(&"com.example.JavaApp".to_string()),
            "Java main class must be offered: {ls:?}"
        );
        // Non-jvm/app modules are gated out (settings.jvm.mainClass hidden).
        let lib_doc = Document {
            path: format!("{root}/app/module.yaml"),
            language: "yaml".into(),
            version: 1,
            text: "product: kmp/lib\nsettings:\n  jvm:\n    mainClass: ".to_string(),
        };
        assert!(
            m.completion(&lib_doc, Position::new(3, 15), None)
                .is_empty()
        );
    }

    #[test]
    fn main_wires_test_results_parse_and_select_tests() {
        let mut m = Main::default();
        let chunk = "##teamcity[testSuiteStarted name='A' displayName='A']\n\
                     ##teamcity[testStarted name='A: t()' locationHint='java:test://A/t']\n\
                     ##teamcity[testFinished name='A: t()' duration='7']\n";
        let events = m.parse("kt-jvm.app.test", chunk);
        assert!(matches!(
            events.as_slice(),
            [
                PluginTestEvent::SuiteStarted(_),
                PluginTestEvent::TestStarted(_),
                PluginTestEvent::Passed(_)
            ]
        ));
        assert_eq!(
            m.select_tests(
                "kt-jvm.app.test",
                &[vec!["com.example.A".into(), "t()".into()]]
            ),
            Some(vec![
                "test".to_string(),
                "--include-classes=com.example.A".to_string()
            ])
        );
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
        // 空文本 project.yaml 仍走 wrapper 检查（2026-12-18 wrapper 批）：
        // mock 工程无 wrapper → 仅 missing-wrapper 提示。
        assert!(
            m.diagnostics(&doc)
                .iter()
                .all(|d| d.code.as_deref() == Some("missing-wrapper"))
        );
        assert!(m.execution_configurations("/p").is_empty());
        // Export path must not touch window APIs (pick/input/message).
        assert!(host.message_calls().is_empty());
        assert!(host.pick_at_calls().is_empty());
    }

    #[test]
    fn diagnostics_wiring_via_mock_host() {
        use openidea_plugin::Severity;
        let mock = openidea_plugin::mock::MockHost::install();
        // A module.yaml with an unknown key surfaces through refresh_diagnostics.
        // （P10-d4：官方 shorthand 1-2 段 artifact 合法，fixture 改用真非法形态。）
        mock.open_editor(
            "/proj/app/module.yaml",
            "yaml",
            "dependencies:\n  - a::b\n",
            &[],
        );
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/app/module.yaml"].clone();
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("bad-dependency"))
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("missing-product")
                    && d.severity == Severity::Error)
        );

        // A clean module.yaml carries only the wrapper hint (2026-12-18
        // wrapper batch: the mock project root has no wrapper scripts) and
        // clears stale entries.
        mock.open_editor("/proj/app/module.yaml", "yaml", "product: jvm/app\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let clean = mock
            .provider_diagnostics()
            .get("/proj/app/module.yaml")
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            clean.iter().map(|d| d.code.as_deref()).collect::<Vec<_>>(),
            vec![Some("missing-wrapper")]
        );

        // Non-yaml paths and other yaml files are not checked.
        mock.open_editor("/proj/app/main.rs", "rust", "bogus: 1\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(
            !mock
                .provider_diagnostics()
                .contains_key("/proj/app/main.rs")
        );
        mock.open_editor("/proj/other.yaml", "yaml", "bogus: 1\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(!mock.provider_diagnostics().contains_key("/proj/other.yaml"));

        // project.yaml goes through the project rule set (no product required);
        // the wrapper hint applies here too (2026-12-18 wrapper batch).
        mock.open_editor("/proj/project.yaml", "yaml", "modules:\n  - //app\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let proj_diags = mock.provider_diagnostics()["/proj/project.yaml"].clone();
        assert_eq!(
            proj_diags
                .iter()
                .map(|d| d.code.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("missing-wrapper")]
        );

        // Broken YAML surfaces as an invalid-yaml error.
        mock.open_editor("/proj/project.yaml", "yaml", "modules: [unclosed\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/project.yaml"].clone();
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("invalid-yaml"))
        );
    }

    #[test]
    fn kotlin_syntax_diagnostics_wired_through_provider() {
        let mut m = Main::default();
        let doc = |path: &str, language: &str, text: &str| Document {
            path: path.into(),
            language: language.into(),
            version: 1,
            text: text.into(),
        };
        let unclosed = m.diagnostics(&doc(
            "/proj/src/Main.kt",
            "kotlin",
            "/* oops\nfun main() {}\n",
        ));
        assert_eq!(unclosed.len(), 1, "{unclosed:?}");
        assert_eq!(unclosed[0].code.as_deref(), Some("unclosed-block-comment"));
        assert_eq!(unclosed[0].severity, openidea_plugin::Severity::Error);
        assert_eq!(unclosed[0].range.start, Position::new(0, 0));

        let dup = m.diagnostics(&doc(
            "/proj/src/Main.kt",
            "kotlin",
            "fun foo(a: Int) {}\nfun foo(a: Int) {}\n",
        ));
        assert_eq!(dup.len(), 1, "{dup:?}");
        assert_eq!(dup[0].code.as_deref(), Some("duplicate-declaration"));
        assert_eq!(dup[0].severity, openidea_plugin::Severity::Warning);
        assert_eq!(dup[0].range.start.line, 1);

        // Clean Kotlin is empty; non-yaml/non-kotlin languages stay empty.
        assert!(
            m.diagnostics(&doc("/proj/src/Main.kt", "kotlin", "fun main() {}\n"))
                .is_empty()
        );
        assert!(
            m.diagnostics(&doc("/proj/src/lib.rs", "rust", "/* oops\n"))
                .is_empty()
        );
        assert!(
            m.diagnostics(&doc(
                "/proj/src/Main.java",
                "java",
                "class A {}\nclass A {}\n"
            ))
            .is_empty()
        );
    }

    #[test]
    fn amper_file_gate_is_case_insensitive_and_recognizes_plugin_yaml() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        // Uppercase MODULE.YAML gets module schema completion.
        let upper = Document {
            path: "/proj/app/MODULE.YAML".into(),
            language: "yaml".into(),
            version: 1,
            text: String::new(),
        };
        let items = m.completion(&upper, Position::new(0, 0), None);
        assert!(items.iter().any(|i| i.label == "product"), "{items:?}");
        // plugin.yaml is gated in and serves its targeted completion depth
        // (top-level plugin schema keys, task action templates, task names).
        let plugin = Document {
            path: "/proj/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "tasks:\n  build: {}\n".into(),
        };
        let plugin_items = m.completion(&plugin, Position::new(0, 0), None);
        let plugin_labels: Vec<&str> = plugin_items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            plugin_labels.contains(&"tasks") && plugin_labels.contains(&"checks"),
            "plugin.yaml top-level keys: {plugin_labels:?}"
        );
        // Valid plugin.yaml: only generic diagnostics (nothing for valid YAML).
        mock.open_editor("/proj/plugin.yaml", "yaml", "tasks:\n  build: {}\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        assert!(
            mock.provider_diagnostics()
                .get("/proj/plugin.yaml")
                .is_none_or(|d| d.is_empty())
        );
        // Invalid plugin.yaml: generic invalid-yaml diagnostic.
        mock.open_editor("/proj/plugin.yaml", "yaml", "tasks: [unclosed\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/plugin.yaml"].clone();
        assert_eq!(
            diags.iter().map(|d| d.code.as_deref()).collect::<Vec<_>>(),
            vec![Some("invalid-yaml")]
        );
        // Mixed-case module file is diagnosed as a module.
        mock.open_editor("/proj/app/Module.YAML", "yaml", "dependencies: []\n", &[]);
        mock.refresh_diagnostics(&mut Main::default());
        let diags = mock.provider_diagnostics()["/proj/app/Module.YAML"].clone();
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("missing-product"))
        );
    }

    /// Task-action tag validation wiring（MissingTaskActionType /
    /// InvalidTaskActionType 文本级残留）：可用集来自插件模块的
    /// `@TaskAction` Kotlin 声明（缓存扫描）；空扫描不出诊断（偏差门）。
    #[test]
    fn plugin_yaml_action_tag_diagnostics_use_scanned_task_actions() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-act"));
        // 插件模块在子目录：mock 的 find_files glob 匹配根相对路径。
        mock.add_file(
            "/ktc-act/myplug/src/my.kt",
            "package com.example\n\n@TaskAction\nfun buildTask() {}\n",
        );
        let mut m = Main::default();
        // 无 action 键：MissingTaskActionType（可用集非空才出诊断）。
        let no_action = Document {
            path: "/ktc-act/myplug/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/amper-plugin\ntasks:\n  build:\n    taskOutputDir: out\n".into(),
        };
        let diags = m.diagnostics(&no_action);
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("missing-task-action-type")),
            "{diags:?}"
        );
        // 未知的 !tag：InvalidTaskActionType（官方文案 + 可用集）。
        let bad_tag = Document {
            path: "/ktc-act/myplug/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/amper-plugin\ntasks:\n  build:\n    action: !com.example.Nope\n"
                .into(),
        };
        let diags = m.diagnostics(&bad_tag);
        let d = diags
            .iter()
            .find(|d| d.code.as_deref() == Some("invalid-task-action-type"))
            .expect("invalid tag must be diagnosed");
        assert_eq!(d.severity, openidea_plugin::Severity::Error);
        assert!(
            d.message
                .contains("The task action function specifier `com.example.Nope`")
        );
        assert!(
            d.message
                .contains("Available task action functions: `com.example.buildTask`")
        );
        // 合法 tag：无诊断。
        let ok = Document {
            path: "/ktc-act/myplug/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text:
                "product: jvm/amper-plugin\ntasks:\n  build:\n    action: !com.example.buildTask\n"
                    .into(),
        };
        let diags = m.diagnostics(&ok);
        assert!(!diags.iter().any(|d| {
            matches!(
                d.code.as_deref(),
                Some("invalid-task-action-type") | Some("missing-task-action-type")
            )
        }));
        // 无 Kotlin 来源（扫描空）：不出 action 诊断（偏差门）。
        let mock2 = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock2.set_project_root(Some("/ktc-act2"));
        let mut m2 = Main::default();
        let doc2 = Document {
            path: "/ktc-act2/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/amper-plugin\ntasks:\n  build:\n    taskOutputDir: out\n".into(),
        };
        assert!(!m2.diagnostics(&doc2).iter().any(|d| {
            d.code
                .as_deref()
                .is_some_and(|c| c.contains("task-action-type"))
        }));
    }

    #[test]
    fn diagnostics_provider_runs_p1_offline_inspections() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - app\n");
        mock.add_file(
            "/proj/catalog.yaml",
            "versions:\n  ktor: io.ktor:ktor-client-core:3.2.0\n",
        );
        mock.open_editor(
            "/proj/shared/module.yaml",
            "yaml",
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n",
            &[],
        );
        mock.refresh_diagnostics(&mut Main::default());
        let codes: Vec<String> = mock.provider_diagnostics()["/proj/shared/module.yaml"]
            .iter()
            .map(|d| d.code.clone().unwrap_or_default())
            .collect();
        assert!(
            codes.contains(&"can-convert-to-catalog-version".to_string()),
            "{codes:?}"
        );
        assert!(codes.contains(&"empty-module".to_string()), "{codes:?}");
        assert!(
            codes.contains(&"module-not-in-project".to_string()),
            "{codes:?}"
        );
        // Registered module with a source folder and a catalog ref: clean.
        let mock2 = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock2.set_project_root(Some("/proj"));
        mock2.add_file("/proj/project.yaml", "modules:\n  - shared\n");
        mock2.add_dir("/proj/shared/src");
        mock2.open_editor(
            "/proj/shared/module.yaml",
            "yaml",
            "product: jvm/app\ndependencies:\n  - $catalog.ktor\n",
            &[],
        );
        mock2.refresh_diagnostics(&mut Main::default());
        let codes2: Vec<String> = mock2.provider_diagnostics()["/proj/shared/module.yaml"]
            .iter()
            .map(|d| d.code.clone().unwrap_or_default())
            .collect();
        assert_eq!(codes2, vec!["missing-wrapper".to_string()]);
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
    fn subscription_globs_only_config() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "events"]);
        mock.set_project_root(Some("/proj"));
        mock_project(&mock, "/proj", &[("app", APP_MODULE_YAML)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain"))
            .unwrap();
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
        assert_eq!(
            globs, SUBSCRIBE_GLOBS,
            "files-changed globs must be exactly SUBSCRIBE_GLOBS"
        );
    }

    // ---- Task 13: Kotlin 源码识别 ----

    const KT_SAMPLE: &str =
        "class Greeter {\n    fun greet() {}\n}\nfun main() {\n    Greeter().greet()\n}\n";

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
            m.run_command(id, &mock.invocation(), None)
                .unwrap()
                .expect("each batch opens a tab");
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
        let mock =
            openidea_plugin::mock::MockHost::install().with_capabilities(&["process:kotlin"]);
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
        for legal in [
            "jvm-cli",
            "kotlin-multiplatform-library",
            "ktor-server",
            "spring-boot-kotlin",
        ] {
            assert!(msg.contains(legal), "error must list {legal}: {msg}");
        }
        assert!(
            mock.process_runs().is_empty(),
            "invalid template must not spawn"
        );
    }

    /// argv 逐项断言：init --from-template <t> --target-dir <dir> --no-git --no-ai。
    #[test]
    fn kt_init_args_match_design() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "done".into(),
                stderr: String::new(),
            })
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
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "done".into(),
                stderr: "warning: Picked up JAVA_TOOL_OPTIONS".into(),
            })
        });
        let mut m = Main::default();
        let out = m
            .run_command("kt-init", &mock.invocation(), Some("jvm-cli"))
            .unwrap()
            .expect("zero status with stderr is a success, not an Err");
        assert!(out.contains("警告"), "{out}");
        assert!(
            out.contains("warning: Picked up JAVA_TOOL_OPTIONS"),
            "{out}"
        );
    }

    /// CLI 非零退出 / 非空 stderr 原样透传：Error 文案含 stderr 原文，不吞。
    #[test]
    fn kt_init_surfaces_cli_failure() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(1),
                stdout: String::new(),
                stderr: "error: target dir not empty".into(),
            })
        });
        let mut m = Main::default();
        let err = m
            .run_command("kt-init", &mock.invocation(), Some("ktor-server"))
            .unwrap_err();
        assert!(
            err.to_string().contains("error: target dir not empty"),
            "{err}"
        );
    }

    /// P10-W2C/D1-3：非模板 arg 按官方脚手架选项表透传（Compose MPP
    /// 参数化流程可达），并做非交互合规收口（--agent 已给则不再补 --no-ai）。
    #[test]
    fn kt_init_passes_through_official_scaffold_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "done".into(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        m.run_command(
            "kt-init",
            &mock.invocation(),
            Some("--target-platform android --project-id org.example.x --agent claude"),
        )
        .unwrap()
        .expect("scaffold passthrough succeeds");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].args,
            vec![
                "init",
                "--target-dir",
                "/proj",
                "--target-platform",
                "android",
                "--project-id",
                "org.example.x",
                "--agent",
                "claude",
                "--no-git",
            ]
        );
    }

    /// 空 arg / 非法选项与非法模板统一拒绝且不 spawn。
    #[test]
    fn kt_init_and_new_reject_empty_or_illegal_args() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        for (id, arg) in [("kt-init", None), ("kt-new", None)] {
            let err = m.run_command(id, &mock.invocation(), arg).unwrap_err();
            assert!(err.to_string().contains("needs an argument"), "{id}: {err}");
        }
        let err = m
            .run_command("kt-init", &mock.invocation(), Some("--no-such-flag x"))
            .unwrap_err();
        assert!(err.to_string().contains("--no-such-flag"), "{err}");
        // kt-new shares the scaffold table minus the init-only --target-dir.
        let err = m
            .run_command(
                "kt-new",
                &mock.invocation(),
                Some("/tmp/p --target-dir /tmp/q"),
            )
            .unwrap_err();
        assert!(err.to_string().contains("--target-dir"), "{err}");
        assert!(
            mock.process_runs().is_empty(),
            "illegal args must not spawn"
        );
    }

    /// P10-W2C/D1-3 评估落地：`kt-new <project-path> [选项…]` 经官方 new
    /// 透传（路径收首参，选项校验后追加，非交互合规补 --no-git --no-ai）。
    #[test]
    fn kt_new_passes_path_and_scaffold_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "done".into(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        let out = m
            .run_command(
                "kt-new",
                &mock.invocation(),
                Some("/tmp/newproj --target-platform android"),
            )
            .unwrap()
            .expect("kt-new succeeds");
        assert!(out.contains("new"), "{out}");
        let runs = mock.process_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(
            runs[0].args,
            vec![
                "new",
                "/tmp/newproj",
                "--target-platform",
                "android",
                "--no-git",
                "--no-ai",
            ]
        );
    }

    /// F2 regression: `kt-init` 选项模式不再重复 `--target-dir`；用户显式给出
    /// `--target-dir` 时以用户值为准（不覆盖、不重复）。
    #[test]
    fn kt_init_option_mode_never_duplicates_target_dir() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock.on_process("kotlin", |_args, _stdin| {
            Ok(openidea_plugin::ProcessOutput {
                status: Some(0),
                stdout: "done".into(),
                stderr: String::new(),
            })
        });
        let mut m = Main::default();
        // Default injected target-dir: exactly one occurrence.
        m.run_command(
            "kt-init",
            &mock.invocation(),
            Some("--target-platform android"),
        )
        .unwrap();
        let args = mock.process_runs()[0].args.clone();
        assert_eq!(
            args.iter().filter(|a| *a == "--target-dir").count(),
            1,
            "injected target-dir must appear once: {args:?}"
        );
        assert_eq!(
            args[args.iter().position(|a| a == "--target-dir").unwrap() + 1],
            "/proj"
        );
        // User supplied target-dir: kept verbatim, no second occurrence.
        m.run_command(
            "kt-init",
            &mock.invocation(),
            Some("--target-dir /tmp/custom --no-ai"),
        )
        .unwrap();
        let args = mock.process_runs()[1].args.clone();
        assert_eq!(
            args.iter().filter(|a| *a == "--target-dir").count(),
            1,
            "user target-dir must not be duplicated: {args:?}"
        );
        assert!(args.contains(&"/tmp/custom".to_string()), "{args:?}");
        assert!(!args.contains(&"/proj".to_string()), "{args:?}");
    }

    /// F2 regression: `kotlin new` has no `--target-dir`; `kt-new` must reject it.
    #[test]
    fn kt_new_rejects_init_only_target_dir() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let err = m
            .run_command(
                "kt-new",
                &mock.invocation(),
                Some("/tmp/newproj --target-dir /tmp/elsewhere"),
            )
            .unwrap_err();
        assert!(err.to_string().contains("--target-dir"), "{err}");
        assert!(
            mock.process_runs().is_empty(),
            "rejected option must not spawn"
        );
    }

    /// P10-W2C/D1-1：kt-publish 透传 repository-id（内置与自定义 id 均交
    /// CLI 裁决），空/多 token 拒绝；ASC 凭据绝不进插件（无环境变量写入）。
    #[test]
    fn kt_publish_passes_repository_id_through() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        for repo in ["mavenCentral", "testflight", "my-custom-repo"] {
            m.run_command("kt-publish", &mock.invocation(), Some(repo))
                .unwrap()
                .expect("opens the publish log tab");
            let tabs = mock.log_tabs();
            assert_eq!(
                tabs.last().unwrap().log.args,
                vec!["publish", repo],
                "repository-id 逐次透传"
            );
        }
        // 同 key 命令复用同一 tab（3 次调用不新增 tab）。
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        // 空 arg 拒绝。
        let err = m
            .run_command("kt-publish", &mock.invocation(), None)
            .unwrap_err();
        assert!(err.to_string().contains("repository-id"), "{err}");
        // F3: 官方 publish 选项在 repository-id 之后透传（-m 可重复，
        // --transitive/--non-transitive 互斥语义交 CLI 裁决）。
        m.run_command(
            "kt-publish",
            &mock.invocation(),
            Some("mavenCentral -m shared -m core --transitive"),
        )
        .unwrap()
        .expect("publish with official options");
        assert_eq!(
            mock.log_tabs().last().unwrap().log.args,
            vec![
                "publish",
                "mavenCentral",
                "-m",
                "shared",
                "-m",
                "core",
                "--transitive"
            ]
        );
        m.run_command(
            "kt-publish",
            &mock.invocation(),
            Some("mavenCentral --module shared --non-transitive"),
        )
        .unwrap()
        .expect("publish with long module + non-transitive");
        assert_eq!(
            mock.log_tabs().last().unwrap().log.args,
            vec![
                "publish",
                "mavenCentral",
                "--module",
                "shared",
                "--non-transitive"
            ]
        );
        // 表外选项拒绝（不再把多余 token 当作多 repository 参数）。
        let err = m
            .run_command("kt-publish", &mock.invocation(), Some("a b"))
            .unwrap_err();
        assert!(err.to_string().contains("unsupported option"), "{err}");
    }

    /// §3.1 #1 `kt-build`：复用 batch_command 开 ProcessLog 日志页签，按官方
    /// BuildCommand 选项表（-m/--module、-p/--platform、-v/--variant）透传；
    /// 表外选项拒绝且不开新 tab。诊断仍由 show-problems 负责。
    #[test]
    fn kt_build_opens_log_tab_with_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            "kt-build",
            &mock.invocation(),
            Some("-m app -p jvm -p android -v debug"),
        )
        .unwrap()
        .expect("kt-build opens a log tab");
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].key, "kt-build");
        assert_eq!(tabs[0].log.program, "kotlin");
        assert_eq!(
            tabs[0].log.args,
            vec![
                "build", "-m", "app", "-p", "jvm", "-p", "android", "-v", "debug"
            ]
        );
        // No-arg form is plain `kotlin build`.
        m.run_command("kt-build", &mock.invocation(), None).unwrap();
        assert_eq!(
            mock.log_tabs().last().unwrap().log.args,
            vec!["build".to_string()]
        );
        // Unknown option rejected without replacing the tab.
        let err = m
            .run_command("kt-build", &mock.invocation(), Some("--nope"))
            .unwrap_err();
        assert!(err.to_string().contains("--nope"), "{err}");
        assert_eq!(mock.log_tabs().len(), 1);
    }

    /// P10-W2C/D1-2：clean 的 `old` 快捷形态与官方选项表透传；check/package
    /// 官方选项透传；表外选项拒绝且不 spawn。
    #[test]
    fn clean_check_package_pass_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-clean", &mock.invocation(), Some("old"))
            .unwrap();
        m.run_command("kt-check", &mock.invocation(), Some("-m app --skip lint"))
            .unwrap();
        m.run_command(
            "kt-package",
            &mock.invocation(),
            Some("-p jvm -f maven-central-bundle"),
        )
        .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 3);
        assert_eq!(tabs[0].log.args, vec!["clean", "--old", "--dry-run"]);
        assert_eq!(
            tabs[1].log.args,
            vec!["check", "-m", "app", "--skip", "lint"]
        );
        assert_eq!(
            tabs[2].log.args,
            vec!["package", "-p", "jvm", "-f", "maven-central-bundle"]
        );
        // 表外选项拒绝且不开新 tab。
        let err = m
            .run_command("kt-check", &mock.invocation(), Some("--nope"))
            .unwrap_err();
        assert!(err.to_string().contains("--nope"), "{err}");
        assert_eq!(mock.log_tabs().len(), 3, "rejected option opens no tab");
    }

    // ---- P10-W2C：product.platforms 提取（补全上下文接线） ----

    #[test]
    fn module_platforms_extracts_inline_and_block_forms() {
        assert_eq!(
            module_platforms_of("product: {type: kmp/lib, platforms: [android, jvm]}\n"),
            vec!["android".to_string(), "jvm".to_string()]
        );
        assert_eq!(
            module_platforms_of(
                "product:\n  type: kmp/lib\n  platforms:\n    - android\n    - jvm\n"
            ),
            vec!["android".to_string(), "jvm".to_string()]
        );
        assert_eq!(
            module_platforms_of("product:\n  type: jvm/app\n  platforms: [jvm]\n"),
            vec!["jvm".to_string()]
        );
        // 标量 product / 无 product / 解析不出 → 空不过滤。
        assert_eq!(module_platforms_of("product: jvm/app\n"), vec!["jvm"]);
        assert!(module_platforms_of("description: x\n").is_empty());
    }

    /// @ProductTypeSpecific 门控的 product.type 提取（2026-12-17）：三形态
    /// 与 module_platforms_of 同构——inline 映射、块式、标量 shorthand；
    /// 缺失/无 type/解析不出 → None（未知类型不过滤）。
    #[test]
    fn product_type_extracts_inline_block_and_shorthand() {
        const KMP_LIB: &str = "kmp/lib";
        const JVM_PLUGIN: &str = "jvm/amper-plugin";
        // inline 映射形态。
        assert_eq!(
            product_type_of("product: {type: kmp/lib, platforms: [android, jvm]}\n").as_deref(),
            Some(KMP_LIB)
        );
        // 块式形态（type 在 platforms 之前/之后都要能取到）。
        assert_eq!(
            product_type_of("product:\n  type: kmp/lib\n  platforms: [jvm]\n").as_deref(),
            Some(KMP_LIB)
        );
        assert_eq!(
            product_type_of("product:\n  platforms: [jvm]\n  type: jvm/amper-plugin\n").as_deref(),
            Some(JVM_PLUGIN)
        );
        // 标量 shorthand：整体即 type。
        assert_eq!(
            product_type_of("product: jvm/amper-plugin\n").as_deref(),
            Some(JVM_PLUGIN)
        );
        assert_eq!(
            product_type_of("product: kmp/lib\n").as_deref(),
            Some(KMP_LIB)
        );
        // 带引号的值同样去引号。
        assert_eq!(
            product_type_of("product:\n  type: \"kmp/lib\"\n").as_deref(),
            Some(KMP_LIB)
        );
        // 无 product / 块式缺 type / inline 缺 type / product 无值 → None。
        assert!(product_type_of("description: x\n").is_none());
        assert!(product_type_of("product:\n  platforms: [jvm]\n").is_none());
        assert!(product_type_of("product: {platforms: [android]}\n").is_none());
        assert!(product_type_of("product:\n").is_none());
        assert!(product_type_of("product:\n  type:\n  platforms: [jvm]\n").is_none());
        // `product:` 块在无缩进行处结束（type 未声明 → None）。
        assert!(product_type_of("product:\ndependencies:\n").is_none());
    }

    /// P10-W4C：三形态补测——列表项去引号、块形态被同层兄弟键截断、
    /// 空列表不过滤、tab 缩进块形态。
    #[test]
    fn module_platforms_handles_list_items_and_block_termination() {
        // 块形态 + `- ` 列表项（带引号）。
        assert_eq!(
            module_platforms_of(
                "product:\n  type: kmp/lib\n  platforms:\n    - \"android\"\n    - 'jvm'\n"
            ),
            vec!["android".to_string(), "jvm".to_string()]
        );
        // 空列表（`platforms: []`）→ 不给平台过滤词。
        assert!(module_platforms_of("product:\n  type: kmp/lib\n  platforms: []\n").is_empty());
        // 块内 `platforms:` 列表被同层兄弟键截断（只收前面的列表项）。
        assert_eq!(
            module_platforms_of(
                "product:\n  type: kmp/lib\n  platforms:\n    - jvm\n  apply: true\n"
            ),
            vec!["jvm".to_string()]
        );
        // `product:` 块在无缩进行处结束（platforms 未声明 → 空）。
        assert!(module_platforms_of("product:\n  type: lib\ndependencies:\n").is_empty());
        // tab 缩进的块形态同样识别。
        assert_eq!(
            module_platforms_of("product:\n\ttype: kmp/lib\n\tplatforms: [jvm]\n"),
            vec!["jvm".to_string()]
        );
    }

    /// P10-W4C：`kt-do` 薄封装——命令名 + 官方选项透传；表外选项、
    /// `-` 前缀命令名、缺参拒绝且不 spawn。
    #[test]
    fn kt_do_passes_command_name_and_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            "kt-do",
            &mock.invocation(),
            Some("myCustomCommand -m app --module lib"),
        )
        .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(
            tabs[0].log.args,
            vec!["do", "myCustomCommand", "-m", "app", "--module", "lib"]
        );
        // 表外选项拒绝。
        let err = m
            .run_command("kt-do", &mock.invocation(), Some("cmd --bogus"))
            .unwrap_err();
        assert!(err.to_string().contains("--bogus"), "{err}");
        // `-` 前缀不算命令名。
        let err = m
            .run_command("kt-do", &mock.invocation(), Some("-m"))
            .unwrap_err();
        assert!(err.to_string().contains("命令名"), "{err}");
        // 缺参拒绝。
        assert!(m.run_command("kt-do", &mock.invocation(), None).is_err());
        assert_eq!(mock.log_tabs().len(), 1, "rejected kt-do opens no tab");
    }

    // ---- Batch D（2026-12-19 parity audit §3.2 CLI wrappers）：剩余官方命令面 ----

    /// 六个 `kotlin show` 子命令薄封装：base args 与官方选项透传（含
    /// `--flag=value` 形态）；表外选项拒绝且不开 tab；`show tasks` 用空表。
    #[test]
    fn batch_d_show_wrappers_pass_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        // (id, arg, expected base+options)
        let cases = [
            (
                "kt-show-modules",
                Some("--format plain"),
                vec!["show", "modules", "--format", "plain"],
            ),
            (
                "kt-show-modules",
                Some("--format=table --fields name,platforms"),
                vec![
                    "show",
                    "modules",
                    "--format=table",
                    "--fields",
                    "name,platforms",
                ],
            ),
            (
                "kt-show-settings",
                Some("-m app -a"),
                vec!["show", "settings", "-m", "app", "-a"],
            ),
            (
                "kt-show-dependencies",
                Some("--include-tests --filter io.ktor:ktor-core --scope runtime"),
                vec![
                    "show",
                    "dependencies",
                    "--include-tests",
                    "--filter",
                    "io.ktor:ktor-core",
                    "--scope",
                    "runtime",
                ],
            ),
            ("kt-show-tasks", None, vec!["show", "tasks"]),
            (
                "kt-show-checks",
                Some("--plugin compose --format plain"),
                vec!["show", "checks", "--plugin", "compose", "--format", "plain"],
            ),
            (
                "kt-show-commands",
                Some("-m app"),
                vec!["show", "commands", "-m", "app"],
            ),
        ];
        for (id, arg, expected) in &cases {
            let expected: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
            m.run_command(id, &mock.invocation(), *arg)
                .unwrap_or_else(|e| panic!("{id} should open a tab: {e}"));
        }
        // 宿主按 key 复用 tab：kt-show-modules 触发两次只保留最后一次形态。
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 6, "one tab per show command (same id reuses)");
        let by_key = |key: &str| {
            tabs.iter()
                .find(|t| t.key == key)
                .unwrap_or_else(|| panic!("missing tab {key}"))
        };
        let vec_of = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            by_key("kt-show-modules").log.args,
            vec_of(&[
                "show",
                "modules",
                "--format=table",
                "--fields",
                "name,platforms"
            ]),
            "last invocation wins"
        );
        assert_eq!(
            by_key("kt-show-settings").log.args,
            vec_of(&["show", "settings", "-m", "app", "-a"])
        );
        assert_eq!(
            by_key("kt-show-dependencies").log.args,
            vec_of(&[
                "show",
                "dependencies",
                "--include-tests",
                "--filter",
                "io.ktor:ktor-core",
                "--scope",
                "runtime"
            ])
        );
        assert_eq!(by_key("kt-show-tasks").log.args, vec_of(&["show", "tasks"]));
        assert_eq!(
            by_key("kt-show-checks").log.args,
            vec_of(&["show", "checks", "--plugin", "compose", "--format", "plain"])
        );
        assert_eq!(
            by_key("kt-show-commands").log.args,
            vec_of(&["show", "commands", "-m", "app"])
        );
        // 表外选项拒绝：show tasks 的空表拒绝一切选项。
        let err = m
            .run_command("kt-show-tasks", &mock.invocation(), Some("--format plain"))
            .unwrap_err();
        assert!(err.to_string().contains("--format"), "{err}");
        // 未在 checks 表里的选项拒绝。
        let err = m
            .run_command("kt-show-checks", &mock.invocation(), Some("--fields x"))
            .unwrap_err();
        assert!(err.to_string().contains("--fields"), "{err}");
    }

    /// `kt-task`：task 名逐 token 透传（可重复）；`-` 前缀与缺参拒绝。
    #[test]
    fn kt_task_passes_task_names_and_rejects_flags() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-task", &mock.invocation(), Some("buildClasses assemble"))
            .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].log.args, vec!["task", "buildClasses", "assemble"]);
        // `-` 前缀不是 task 名（TaskCommand 无选项，一律拒绝）。
        let err = m
            .run_command("kt-task", &mock.invocation(), Some("build --dry-run"))
            .unwrap_err();
        assert!(err.to_string().contains("--dry-run"), "{err}");
        // 缺参拒绝。
        assert!(m.run_command("kt-task", &mock.invocation(), None).is_err());
        assert_eq!(mock.log_tabs().len(), 1, "rejected kt-task opens no tab");
    }

    /// P3 薄封装批：`kt-consent` 三个官方子命令逐枚举透传；缺参与
    /// 非法子命令拒绝且不开 tab。
    #[test]
    fn p3_consent_wraps_official_subcommands_only() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        for sub in ["give", "revoke", "show"] {
            m.run_command("kt-consent", &mock.invocation(), Some(sub))
                .unwrap_or_else(|e| panic!("kt-consent {sub} should open a tab: {e}"));
        }
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1, "same key reuses the tab");
        assert_eq!(
            tabs[0].log.args,
            vec!["data-collection-consent", "show"],
            "last invocation wins"
        );
        assert_eq!(tabs[0].log.program, "kotlin");
        // 非官方子命令与缺参拒绝。
        let err = m
            .run_command("kt-consent", &mock.invocation(), Some("opt-in"))
            .unwrap_err();
        assert!(err.to_string().contains("give | revoke | show"), "{err}");
        assert!(
            m.run_command("kt-consent", &mock.invocation(), None)
                .is_err()
        );
        assert_eq!(mock.log_tabs().len(), 1, "rejected kt-consent opens no tab");
    }

    /// P3 薄封装批：`kt-jdk-*` 四个工具的 `--` 透传与零参数形态；
    /// 同 id 复用 tab。
    #[test]
    fn p3_jdk_tools_forward_arguments_after_separator() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-jdk-jstack", &mock.invocation(), None)
            .unwrap();
        m.run_command("kt-jdk-jmap", &mock.invocation(), Some("-histo:live"))
            .unwrap();
        m.run_command("kt-jdk-jps", &mock.invocation(), Some("-l -v"))
            .unwrap();
        m.run_command("kt-jdk-jcmd", &mock.invocation(), Some("VM.flags"))
            .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 4, "one tab per jdk tool");
        let by_key = |key: &str| tabs.iter().find(|t| t.key == key).unwrap();
        assert_eq!(
            by_key("kt-jdk-jstack").log.args,
            vec!["tool", "jdk", "jstack"]
        );
        assert_eq!(
            by_key("kt-jdk-jmap").log.args,
            vec!["tool", "jdk", "jmap", "--", "-histo:live"]
        );
        assert_eq!(
            by_key("kt-jdk-jps").log.args,
            vec!["tool", "jdk", "jps", "--", "-l", "-v"]
        );
        assert_eq!(
            by_key("kt-jdk-jcmd").log.args,
            vec!["tool", "jdk", "jcmd", "--", "VM.flags"]
        );
    }

    /// P3 薄封装批：`kt-klib` 的 `--kotlin-version` 校验透传与 `--` 后
    /// 位置参数原样透传；表外选项拒绝。
    #[test]
    fn p3_klib_validates_options_and_forwards_tool_arguments() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command("kt-klib", &mock.invocation(), None).unwrap();
        m.run_command(
            "kt-klib",
            &mock.invocation(),
            Some("--kotlin-version 2.1.0 -- list org.example:lib"),
        )
        .unwrap();
        m.run_command("kt-klib", &mock.invocation(), Some("-- -version"))
            .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 1, "same key reuses the tab");
        assert_eq!(
            tabs[0].log.args,
            vec!["tool", "klib", "--", "-version"],
            "last invocation wins"
        );
        // 表外选项拒绝（`--` 前的部分走 KLIB_OPTIONS 表）。
        let err = m
            .run_command("kt-klib", &mock.invocation(), Some("--target-dir x"))
            .unwrap_err();
        assert!(err.to_string().contains("--target-dir"), "{err}");
    }

    /// P3 薄封装批：`kt-ide-*` / `kt-xcode-integration` 项目布局选项
    /// 透传；`kt-update` 完整官方选项表透传；表外选项拒绝。
    #[test]
    fn p3_ide_update_xcode_wrappers_pass_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            "kt-ide-commonize",
            &mock.invocation(),
            Some("--project-dir /proj --build-dir /proj/build"),
        )
        .unwrap();
        m.run_command(
            "kt-ide-generate-klibs",
            &mock.invocation(),
            Some("--with-plugins"),
        )
        .unwrap();
        m.run_command("kt-ide-manage-xcode", &mock.invocation(), None)
            .unwrap();
        m.run_command("kt-ide-prepare-compose-resources", &mock.invocation(), None)
            .unwrap();
        m.run_command(
            "kt-update",
            &mock.invocation(),
            Some("--self --target-version 0.15.1 -r https://maven.example --dev -c"),
        )
        .unwrap();
        m.run_command(
            "kt-xcode-integration",
            &mock.invocation(),
            Some("--project-dir=/proj"),
        )
        .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 6);
        let by_key = |key: &str| {
            tabs.iter()
                .find(|t| t.key == key)
                .unwrap_or_else(|| panic!("missing tab {key}"))
        };
        let vec_of = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
        assert_eq!(
            by_key("kt-ide-commonize").log.args,
            vec_of(&[
                "ide-integration",
                "commonize-native-distribution",
                "--project-dir",
                "/proj",
                "--build-dir",
                "/proj/build"
            ])
        );
        assert_eq!(
            by_key("kt-ide-generate-klibs").log.args,
            vec_of(&["ide-integration", "generate-klibs", "--with-plugins"])
        );
        assert_eq!(
            by_key("kt-ide-manage-xcode").log.args,
            vec_of(&["ide-integration", "manage-xcode"])
        );
        assert_eq!(
            by_key("kt-ide-prepare-compose-resources").log.args,
            vec_of(&["ide-integration", "prepare-compose-resources"])
        );
        assert_eq!(
            by_key("kt-update").log.args,
            vec_of(&[
                "update",
                "--self",
                "--target-version",
                "0.15.1",
                "-r",
                "https://maven.example",
                "--dev",
                "-c"
            ])
        );
        assert_eq!(
            by_key("kt-xcode-integration").log.args,
            vec_of(&["tool", "xcode-integration", "--project-dir=/proj"])
        );
        // 表外选项拒绝：ide 命令不收 --with-plugins 以外的布尔（manage-xcode），
        // update 不收 --target-dir 表外的取值选项。
        let err = m
            .run_command(
                "kt-ide-manage-xcode",
                &mock.invocation(),
                Some("--with-plugins"),
            )
            .unwrap_err();
        assert!(err.to_string().contains("--with-plugins"), "{err}");
        let err = m
            .run_command("kt-update", &mock.invocation(), Some("--kotlin-version 2"))
            .unwrap_err();
        assert!(err.to_string().contains("--kotlin-version"), "{err}");
    }

    /// `kt-run` / `kt-test`：官方选项透传（`--flag=value`、可重复取值）；
    /// 表外选项拒绝且不开 tab。
    #[test]
    fn batch_d_run_test_wrappers_pass_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            "kt-run",
            &mock.invocation(),
            Some("-m app -p jvm --main-class com.example.Main --jvm-args=-Xmx2g --port=9090"),
        )
        .unwrap();
        m.run_command(
            "kt-test",
            &mock.invocation(),
            Some("-m app --include-classes com.example.*Test --exclude-tag slow --format=pretty"),
        )
        .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 2);
        assert_eq!(
            tabs[0].log.args,
            vec![
                "run",
                "-m",
                "app",
                "-p",
                "jvm",
                "--main-class",
                "com.example.Main",
                "--jvm-args=-Xmx2g",
                "--port=9090"
            ]
        );
        assert_eq!(
            tabs[1].log.args,
            vec![
                "test",
                "-m",
                "app",
                "--include-classes",
                "com.example.*Test",
                "--exclude-tag",
                "slow",
                "--format=pretty"
            ]
        );
        // 表外选项拒绝（run 无 --include-classes；test 无 --port）。
        for (id, opts, bad) in [
            ("kt-run", "--include-classes X", "--include-classes"),
            ("kt-test", "--port 8080", "--port"),
        ] {
            let err = m
                .run_command(id, &mock.invocation(), Some(opts))
                .unwrap_err();
            assert!(err.to_string().contains(bad), "{id}: {err}");
        }
        assert_eq!(tabs.len(), 2, "rejected options open no tab");
    }

    /// `kt-generate-keystore` / `kt-convert` / `kt-jaeger` 选项透传；
    /// 空 arg 保持原有零参数形态。
    #[test]
    fn batch_d_tool_wrappers_pass_official_options() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        m.run_command(
            "kt-generate-keystore",
            &mock.invocation(),
            Some("--keystore-file release.keystore --key-alias android"),
        )
        .unwrap();
        m.run_command(
            "kt-convert",
            &mock.invocation(),
            Some("--pom build/pom.xml --overwrite-existing --enable-compatibility-plugins"),
        )
        .unwrap();
        m.run_command(
            "kt-jaeger",
            &mock.invocation(),
            Some("--preload-existing-traces --jaeger-port 16687 --open-browser=false"),
        )
        .unwrap();
        // 空 arg：零参数形态（向后兼容；同 key 复用，最后一次形态保留）。
        m.run_command("kt-convert", &mock.invocation(), None)
            .unwrap();
        let tabs = mock.log_tabs();
        assert_eq!(tabs.len(), 3, "kt-convert reuses its tab key");
        assert_eq!(
            tabs[0].log.args,
            vec![
                "tool",
                "generate-keystore",
                "--keystore-file",
                "release.keystore",
                "--key-alias",
                "android"
            ]
        );
        assert_eq!(
            tabs[1].log.args,
            vec![
                "tool",
                "jaeger",
                "--preload-existing-traces",
                "--jaeger-port",
                "16687",
                "--open-browser=false"
            ]
        );
        assert_eq!(tabs[2].log.args, vec!["tool", "convert-project"]);
        // 表外选项拒绝。
        let err = m
            .run_command("kt-jaeger", &mock.invocation(), Some("--pom x"))
            .unwrap_err();
        assert!(err.to_string().contains("--pom"), "{err}");
        let err = m
            .run_command(
                "kt-generate-keystore",
                &mock.invocation(),
                Some("--overwrite"),
            )
            .unwrap_err();
        assert!(err.to_string().contains("--overwrite"), "{err}");
    }

    /// Batch D 选项表内容锁定：与官方源逐一对应（防回归漂移）。
    #[test]
    fn batch_d_option_specs_match_official_tables() {
        // show modules（ShowModulesCommand.kt:41-57）。
        assert_eq!(cli::SHOW_MODULES_OPTIONS.flags, &["--format", "--fields"]);
        assert_eq!(
            cli::SHOW_MODULES_OPTIONS.value_flags,
            cli::SHOW_MODULES_OPTIONS.flags
        );
        // show settings（moduleFilter：-m/--module + -a/--all-modules flag）。
        assert_eq!(
            cli::SHOW_SETTINGS_OPTIONS.flags,
            &["-m", "--module", "-a", "--all-modules"]
        );
        assert_eq!(cli::SHOW_SETTINGS_OPTIONS.value_flags, &["-m", "--module"]);
        // show dependencies（ShowDependenciesCommand.kt:43-91）。
        assert_eq!(
            cli::SHOW_DEPENDENCIES_OPTIONS.flags,
            &[
                "-m",
                "--module",
                "-a",
                "--all-modules",
                "-p",
                "--platform-group",
                "--include-tests",
                "--exclude-tests",
                "--filter",
                "--scope"
            ]
        );
        assert_eq!(
            cli::SHOW_DEPENDENCIES_OPTIONS.value_flags,
            &[
                "-m",
                "--module",
                "-p",
                "--platform-group",
                "--filter",
                "--scope"
            ]
        );
        // show checks/commands（--plugin/--format + moduleOption）。
        assert_eq!(
            cli::SHOW_REPORT_OPTIONS.flags,
            &["-m", "--module", "--plugin", "--format"]
        );
        assert_eq!(
            cli::SHOW_REPORT_OPTIONS.value_flags,
            cli::SHOW_REPORT_OPTIONS.flags
        );
        // generate-keystore（KeystoreToolCommand.kt:20-35，全取值）。
        assert_eq!(
            cli::GENERATE_KEYSTORE_OPTIONS.flags,
            &[
                "--properties-file",
                "--keystore-file",
                "--keystore-password",
                "--key-alias",
                "--key-password",
                "--dn"
            ]
        );
        assert_eq!(
            cli::GENERATE_KEYSTORE_OPTIONS.value_flags,
            cli::GENERATE_KEYSTORE_OPTIONS.flags
        );
        // jaeger（JaegerToolCommand.kt:58-74；boolean 的 --open-browser 按取值）。
        assert_eq!(
            cli::JAEGER_OPTIONS.flags,
            &[
                "--open-browser",
                "--preload-existing-traces",
                "--no-preload-existing-traces",
                "--jaeger-port",
                "--jaeger-version"
            ]
        );
        assert_eq!(
            cli::JAEGER_OPTIONS.value_flags,
            &["--open-browser", "--jaeger-port", "--jaeger-version"]
        );
        // convert-project（ConvertProjectCommand.kt:29-42）。
        assert_eq!(
            cli::CONVERT_OPTIONS.flags,
            &[
                "--pom",
                "--overwrite-existing",
                "--enable-compatibility-plugins"
            ]
        );
        assert_eq!(cli::CONVERT_OPTIONS.value_flags, &["--pom"]);
        // run（RunCommand.kt:66-173）。
        assert_eq!(
            cli::RUN_OPTIONS.flags,
            &[
                "-m",
                "--module",
                "-p",
                "--platform",
                "-d",
                "--device-id",
                "--wait-for-debugger",
                "-v",
                "--variant",
                "--jvm-args",
                "--main-class",
                "--working-dir",
                "--compose-hot-reload",
                "--no-compose-hot-reload",
                "--port",
                "--open-browser",
                "--no-open-browser"
            ]
        );
        assert_eq!(
            cli::RUN_OPTIONS.value_flags,
            &[
                "-m",
                "--module",
                "-p",
                "--platform",
                "-d",
                "--device-id",
                "-v",
                "--variant",
                "--jvm-args",
                "--main-class",
                "--working-dir",
                "--port"
            ]
        );
        // test（TestCommand.kt:30-170；无裸 --module，只有 --include-module）。
        assert_eq!(
            cli::TEST_OPTIONS.flags,
            &[
                "-p",
                "--platform",
                "--include-test",
                "--include-classes",
                "--exclude-classes",
                "--include-tag",
                "--exclude-tag",
                "--jvm-args",
                "-m",
                "--include-module",
                "--exclude-module",
                "--format",
                "-v",
                "--variant"
            ]
        );
        assert_eq!(cli::TEST_OPTIONS.value_flags, cli::TEST_OPTIONS.flags);
        // 空表：拒绝一切 token。
        let err = cli::parse_options("--anything", &cli::NO_OPTIONS).unwrap_err();
        assert!(err.contains("--anything"), "{err}");
        assert!(cli::parse_options("", &cli::NO_OPTIONS).unwrap().is_empty());
    }

    /// P10-W4C/D6-2：hover 接线——$catalog.<key> 引用展开为实际 GAV 文档；
    /// 注释行引用不弹卡片；catalog 未声明该键回落到普通 hover（None）。
    #[test]
    fn hover_expands_catalog_reference_to_gav_document() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-hv2"));
        mock.add_file(
            "/ktc-hv2/catalog.yaml",
            "catalog:\n  ktor: io.ktor:ktor-core:1.0\n",
        );
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n#  - $catalog.ktor\n  - $catalog.gone\n";
        mock.add_file("/ktc-hv2/module.yaml", text);
        let doc = Document {
            path: "/ktc-hv2/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        // 光标落在引用上（行 2，列 6）：markdown 带实际 GAV，range 覆盖整段引用。
        let h = m
            .hover(&doc, Position::new(2, 6))
            .expect("catalog ref hover");
        assert!(h.markdown.contains("### `$catalog.ktor`"), "{}", h.markdown);
        assert!(
            h.markdown.contains("io.ktor:ktor-core:1.0"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("Catalog definition:")
                && h.markdown.contains("ktor: io.ktor:ktor-core:1.0"),
            "{}",
            h.markdown
        );
        let range = h.range.expect("range");
        assert_eq!(range.start, Position::new(2, 4));
        assert_eq!(range.end, Position::new(2, 17));
        // 注释行引用：不弹卡片。
        assert!(m.hover(&doc, Position::new(3, 8)).is_none(), "comment ref");
        // 未声明的键：无 GAV，回落普通 hover（该位置为 None）。
        assert!(
            m.hover(&doc, Position::new(4, 8)).is_none(),
            "undeclared key"
        );
    }

    #[test]
    fn hover_on_module_path_reference_shows_module_documentation() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-pv"));
        let project_text = "modules:\n  - //app\n";
        mock.add_file("/ktc-pv/project.yaml", project_text);
        mock.add_file(
            "/ktc-pv/app/module.yaml",
            "name: Demo App\nproduct: jvm/app\ndescription: Hover docs for the module\n",
        );
        let doc = Document {
            path: "/ktc-pv/project.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: project_text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m
            .hover(&doc, Position::new(1, 6))
            .expect("module path hover");
        assert!(
            h.markdown.contains("### Module `Demo App`"),
            "{}",
            h.markdown
        );
        assert!(h.markdown.contains("Type: `jvm/app`"), "{}", h.markdown);
        assert!(
            h.markdown.contains("Hover docs for the module"),
            "{}",
            h.markdown
        );
    }

    #[test]
    fn hover_on_plugin_yaml_uses_plugin_schema_documentation() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-plg"));
        let text = "tasks:\n  build:\n    action: lib.Foo\n";
        mock.add_file("/ktc-plg/plugin.yaml", text);
        let doc = Document {
            path: "/ktc-plg/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m.hover(&doc, Position::new(0, 2)).expect("tasks hover");
        assert!(
            h.markdown.contains("The tasks registered by this plugin"),
            "{}",
            h.markdown
        );
        let h = m.hover(&doc, Position::new(2, 5)).expect("action hover");
        assert!(
            h.markdown.contains("!com.example.myTaskAction"),
            "{}",
            h.markdown
        );
    }

    /// 内置目录引用 hover：$compose.uiTooling 展开为 BuiltInCatalog 解析值
    /// （官方跳 LightVirtualFile，SDK 无虚拟文档 → hover 降级）；compose
    /// 门控未启用 → None；注释行 → None。
    #[test]
    fn hover_expands_builtin_compose_reference() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-bc1"));
        let text = "product: jvm/app\nsettings:\n  compose:\n    enabled: true\n    version: 1.7.0\ndependencies:\n  - $compose.uiTooling\n#  - $compose.uiTooling\n  - $compose.goneAlias\n";
        mock.add_file("/ktc-bc1/module.yaml", text);
        let doc = Document {
            path: "/ktc-bc1/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m
            .hover(&doc, Position::new(6, 15))
            .expect("builtin ref hover");
        assert!(
            h.markdown.contains("### `$compose.uiTooling`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown
                .contains("org.jetbrains.compose.ui:ui-tooling:1.7.0"),
            "{}",
            h.markdown
        );
        let range = h.range.expect("range");
        assert_eq!(range.start, Position::new(6, 4));
        assert_eq!(range.end, Position::new(6, 22));
        // 注释行：不弹卡片。
        assert!(
            m.hover(&doc, Position::new(7, 15)).is_none(),
            "comment builtin ref"
        );
        // 未知内置别名（表无坐标）→ 无内置 hover。
        assert!(
            m.hover(&doc, Position::new(8, 15)).is_none(),
            "unknown alias"
        );
        // compose 未启用：门控不显示。
        let off_text = "product: jvm/app\nsettings:\n  compose:\n    enabled: false\ndependencies:\n  - $compose.uiTooling\n";
        let off_doc = Document {
            path: "/ktc-bc1/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: off_text.into(),
        };
        assert!(
            m.hover(&off_doc, Position::new(5, 15)).is_none(),
            "compose disabled"
        );
    }

    fn save_dep_cache(module: &str, latest: &str, released_at_millis: i64) {
        let mut cache = outdated::UpdateCache::new();
        cache.insert(
            module.to_string(),
            outdated::UpdateInfo {
                latest_stable: Some(latest.to_string()),
                released_at_millis: Some(released_at_millis),
                checked_at_ms: 1,
            },
        );
        assert!(outdated::save_cache(&cache));
    }

    /// Batch 5：module.yaml 字面 GAV 依赖信息卡——缓存有答案时显示最新稳定版、
    /// 发布日期与 klibs.io 链接；非依赖位置不出卡；零网络请求。
    #[test]
    fn hover_dependency_card_for_module_yaml_literal_gav() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-lit"));
        save_dep_cache("io.ktor:ktor-client-core", "3.3.0", 1_797_724_800_000);
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.5\n#  - io.ktor:ktor-client-core:3.2.5\n\n";
        mock.add_file("/ktc-hover-lit/module.yaml", text);
        let doc = Document {
            path: "/ktc-hover-lit/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        // Cursor inside the group part of the coordinate still hits the card.
        let h = m
            .hover(&doc, Position::new(2, 8))
            .expect("literal GAV hover card");
        assert!(
            h.markdown.contains("### `io.ktor:ktor-client-core:3.2.5`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("Latest stable: **3.3.0**"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("(released 2026-12-20)"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        let range = h.range.expect("range");
        assert_eq!(range.start, Position::new(2, 4));
        assert_eq!(range.end, Position::new(2, 34));
        // Comment line and blank line: no card.
        assert!(m.hover(&doc, Position::new(3, 8)).is_none(), "comment line");
        assert!(m.hover(&doc, Position::new(4, 0)).is_none(), "blank line");
        // Hovering the `dependencies` key never shows the dependency card.
        if let Some(key_hover) = m.hover(&doc, Position::new(1, 4)) {
            assert!(!key_hover.markdown.contains("Open on klibs.io"));
        }
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// Batch 5：缓存缺失时字面 GAV 卡只保留 klibs.io 链接（零网络）。
    #[test]
    fn hover_dependency_card_without_cache_falls_back_to_link() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-lit2"));
        let text = "dependencies:\n  - io.ktor:ktor-client-core:3.2.5\n";
        let doc = Document {
            path: "/ktc-hover-lit2/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m.hover(&doc, Position::new(1, 8)).expect("fallback card");
        assert!(
            h.markdown.contains("### `io.ktor:ktor-client-core:3.2.5`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        assert!(!h.markdown.contains("Latest stable"), "{}", h.markdown);
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// Batch 5：module.yaml `$libs.` / `$catalog.` 引用信息卡，经工程
    /// libs.versions.toml 解析；注释行不出卡；零网络请求。
    #[test]
    fn hover_dependency_card_for_module_yaml_catalog_reference() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-cat"));
        let catalog = "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n";
        mock.add_file("/ktc-hover-cat/project.yaml", "modules: [app]\n");
        mock.add_file("/ktc-hover-cat/libs.versions.toml", catalog);
        save_dep_cache("com.squareup.okio:okio", "3.19.0", 1_797_724_800_000);
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n  - $catalog.okio\n#  - $libs.okio\n\n";
        mock.add_file("/ktc-hover-cat/module.yaml", text);
        let doc = Document {
            path: "/ktc-hover-cat/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        for (line, heading, start, end) in [
            (2u32, "### `$libs.okio`", 4u32, 14u32),
            (3u32, "### `$catalog.okio`", 4u32, 17u32),
        ] {
            let h = m
                .hover(&doc, Position::new(line, 8))
                .expect("catalog ref hover card");
            assert!(h.markdown.contains(heading), "{}", h.markdown);
            assert!(
                h.markdown
                    .contains("Catalog entry: `com.squareup.okio:okio:3.9.0`"),
                "{}",
                h.markdown
            );
            assert!(
                h.markdown.contains("Latest stable: **3.19.0**"),
                "{}",
                h.markdown
            );
            assert!(
                h.markdown.contains("(released 2026-12-20)"),
                "{}",
                h.markdown
            );
            assert!(
                h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
                "{}",
                h.markdown
            );
            let range = h.range.expect("range");
            assert_eq!(range.start, Position::new(line, start));
            assert_eq!(range.end, Position::new(line, end));
        }
        // Comment line and blank line: no card.
        assert!(m.hover(&doc, Position::new(4, 8)).is_none(), "comment line");
        assert!(m.hover(&doc, Position::new(5, 0)).is_none(), "blank line");
        // A key hover stays a schema hover, not the card.
        let key_hover = m
            .hover(&doc, Position::new(0, 3))
            .expect("schema key hover");
        assert!(!key_hover.markdown.contains("Open on klibs.io"));
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// Batch 5：module.yaml catalog 引用缓存缺失时只保留 klibs.io 链接。
    #[test]
    fn hover_dependency_card_catalog_ref_without_cache_falls_back_to_link() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-cat2"));
        let catalog = "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n";
        mock.add_file("/ktc-hover-cat2/project.yaml", "modules: [app]\n");
        mock.add_file("/ktc-hover-cat2/libs.versions.toml", catalog);
        let text = "product: jvm/app\ndependencies:\n  - $libs.okio\n";
        let doc = Document {
            path: "/ktc-hover-cat2/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m.hover(&doc, Position::new(2, 8)).expect("fallback card");
        assert!(h.markdown.contains("### `$libs.okio`"), "{}", h.markdown);
        assert!(
            h.markdown
                .contains("Catalog entry: `com.squareup.okio:okio:3.9.0`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        assert!(!h.markdown.contains("Latest stable"), "{}", h.markdown);
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// Batch 5：libs.versions.toml 的 `[versions]` 与 `[libraries]` 条目信息卡；
    /// 光标不在依赖坐标上不出卡；零网络请求。
    #[test]
    fn hover_dependency_card_for_libs_versions_toml() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-toml"));
        save_dep_cache("com.squareup.okio:okio", "3.19.0", 1_797_724_800_000);
        let text = "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n";
        mock.add_file("/ktc-hover-toml/libs.versions.toml", text);
        let doc = Document {
            path: "/ktc-hover-toml/libs.versions.toml".into(),
            language: "toml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        // `[versions]` entry: hover on the version text inside the quotes.
        let h = m
            .hover(&doc, Position::new(1, 10))
            .expect("[versions] hover card");
        assert!(
            h.markdown.contains("### `com.squareup.okio:okio:3.9.0`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("Latest stable: **3.19.0**"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("(released 2026-12-20)"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        let range = h.range.expect("range");
        assert_eq!(range.start, Position::new(1, 8));
        assert_eq!(range.end, Position::new(1, 13));
        // `[libraries]` entry: hover on the module coordinate inside the quotes.
        let lib_line = text.lines().nth(4).unwrap();
        let module = "com.squareup.okio:okio";
        let byte = lib_line.find(module).unwrap();
        let start = lib_line[..byte].encode_utf16().count() as u32;
        let end = start + module.len() as u32;
        let h = m
            .hover(&doc, Position::new(4, start + 2))
            .expect("[libraries] hover card");
        assert!(
            h.markdown.contains("### `com.squareup.okio:okio:3.9.0`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("Latest stable: **3.19.0**"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("(released 2026-12-20)"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        let range = h.range.expect("range");
        assert_eq!(range.start, Position::new(4, start));
        assert_eq!(range.end, Position::new(4, end));
        // Not on a dependency token: header, alias keys, blank line -> no card.
        assert!(
            m.hover(&doc, Position::new(0, 2)).is_none(),
            "section header"
        );
        assert!(m.hover(&doc, Position::new(1, 2)).is_none(), "version key");
        assert!(m.hover(&doc, Position::new(2, 0)).is_none(), "blank line");
        assert!(
            m.hover(&doc, Position::new(4, 2)).is_none(),
            "library alias"
        );
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// Batch 5：libs.versions.toml 缓存缺失时只显示 klibs.io 链接。
    #[test]
    fn hover_dependency_card_toml_without_cache_falls_back_to_link() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ktc-hover-toml2"));
        let text = "[versions]\nokio = \"3.9.0\"\n\n[libraries]\nokio = { module = \"com.squareup.okio:okio\", version.ref = \"okio\" }\n";
        let doc = Document {
            path: "/ktc-hover-toml2/libs.versions.toml".into(),
            language: "toml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::hover::HoverProvider as _;
        let h = m.hover(&doc, Position::new(1, 10)).expect("fallback card");
        assert!(
            h.markdown.contains("### `com.squareup.okio:okio:3.9.0`"),
            "{}",
            h.markdown
        );
        assert!(
            h.markdown.contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            h.markdown
        );
        assert!(!h.markdown.contains("Latest stable"), "{}", h.markdown);
        // `[libraries]` module token falls back the same way.
        let lib_line = text.lines().nth(4).unwrap();
        let module = "com.squareup.okio:okio";
        let start = lib_line[..lib_line.find(module).unwrap()]
            .encode_utf16()
            .count() as u32;
        let lib_hover = m
            .hover(&doc, Position::new(4, start + 2))
            .expect("libraries fallback card");
        assert!(
            lib_hover
                .markdown
                .contains("### `com.squareup.okio:okio:3.9.0`"),
            "{}",
            lib_hover.markdown
        );
        assert!(
            lib_hover
                .markdown
                .contains("[Open on klibs.io](https://klibs.io/)"),
            "{}",
            lib_hover.markdown
        );
        assert!(
            !lib_hover.markdown.contains("Latest stable"),
            "{}",
            lib_hover.markdown
        );
        assert!(mock.requests().is_empty(), "hover must never fetch");
    }

    /// lib.rs 补全接线冒烟：doc_text 进入 with_context 后「已写键不再建议」
    /// （`dependencies` 块内 version 已写，子级补全不再给 version，仍给其余子键）。
    #[test]
    fn completion_wiring_excludes_already_written_keys() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        let mut m = Main::default();
        let doc = Document {
            path: "/proj/app/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "dependencies:\n  \n  version: 17\n".into(),
        };
        let items = m.completion(&doc, Position::new(1, 2), None);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            !labels.contains(&"version"),
            "written key must be excluded: {labels:?}"
        );
        assert!(
            labels.contains(&"scope"),
            "unwritten subkeys stay: {labels:?}"
        );
    }

    #[test]
    fn find_upward_reaches_project_root_above_module_dir() {
        // The resolved root can be the module dir (it holds module.yaml);
        // catalog files live above it, at the project root.
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/libs.versions.toml" => {
                    Some("[libraries]\nktor = { module = \"io.ktor:ktor-core\" }\n".into())
                }
                _ => None,
            }
        };
        let text =
            find_upward("/proj/app", "libs.versions.toml", &read).expect("found at project root");
        let keys = completion::declared_toml_library_keys(&text);
        assert_eq!(keys, vec!["ktor".to_string()]);
        assert!(find_upward("/proj/app", "catalog.yaml", &read).is_none());
    }

    #[test]
    fn project_yaml_root_of_skips_module_dir() {
        // The root walk is bounded by the host project root (`host::project_of`),
        // so a mock host must be installed.
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        // dsm_mobile 实测形态：模块目录自带 module.yaml，project.yaml 在上级。
        // root 必须落在项目根，`//templates/...` 才能解析到根下模板。
        let read = |p: &str| -> Option<String> {
            match p.replace('\\', "/").as_str() {
                "/proj/project.yaml" => Some("modules:\n  - //app\n".into()),
                "/proj/app/module.yaml" => Some("product: jvm/app\n".into()),
                _ => None,
            }
        };
        assert_eq!(
            project_yaml_root_of("/proj/app/module.yaml", &read),
            "/proj".to_string()
        );
        // 单模块项目：module.yaml 直接在根（无 project.yaml）→ 回落旧语义。
        assert_eq!(
            project_yaml_root_of("/solo/module.yaml", &read),
            "/solo".to_string()
        );
    }

    fn mock_toolchain_project() -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "process:kotlin"]);
        mock.set_project_root(Some("/proj"));
        mock_project(
            &mock,
            "/proj",
            &[("app", APP_MODULE_YAML), ("lib", LIB_MODULE_YAML)],
        );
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
            .filter(|c| c.launch.config.id.starts_with("kt-jvm.app."))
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
        let out = m
            .run_command("test-kotlin", &mock.invocation(), None)
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.test (mock-run-0)"));
        let runs = mock.configuration_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1, "kt-jvm.app.test");
        assert!(!runs[0].3, "must not be a debug launch");
    }

    #[test]
    fn run_kotlin_on_app_module_starts_run_config() {
        let mock = mock_toolchain_project();
        // 无选中路径：退化为当前编辑器文件。
        mock.open_editor("/proj/app/src/Main.kt", "kotlin", "fun main() {}\n", &[]);
        let mut m = Main::default();
        let out = m
            .run_command("run-kotlin", &mock.invocation(), None)
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.run (mock-run-0)"));
        assert_eq!(mock.configuration_runs()[0].1, "kt-jvm.app.run");
    }

    #[test]
    fn run_kotlin_on_lib_module_notifies_no_run_config() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/proj/lib/src/L.kt"]);
        let mut m = Main::default();
        let out = m
            .run_command("run-kotlin", &mock.invocation(), None)
            .unwrap();
        assert!(out.is_none());
        // 库模块的 id 可解析但配置表不导出库 run 条目（2026-12-17 裁定）：
        // start_run 失败 → 真实错误文案（2026-12-18 wrapper 批）。
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("Failed to start kt-kotlin.lib.run")),
            "{:?}",
            mock.notifications()
        );
    }

    #[test]
    fn run_kotlin_outside_any_module_notifies() {
        let mock = mock_toolchain_project();
        mock.select_paths(&["/proj/README.md"]);
        let mut m = Main::default();
        let out = m
            .run_command("run-kotlin", &mock.invocation(), None)
            .unwrap();
        assert!(out.is_none());
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("No Kotlin Toolchain module found")),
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
        let out = m
            .run_command("test-kotlin", &mock.invocation(), None)
            .unwrap();
        assert!(out.is_none());
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("No Kotlin Toolchain module found"))
        );
        assert!(mock.configuration_runs().is_empty());
    }

    // ---- P2 run entry points: gutter markers + Run Anything ----

    fn module_yaml_doc(path: &str, text: &str) -> Document {
        Document {
            path: path.into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        }
    }

    #[test]
    fn gutter_actions_on_product_line_start_the_run_config() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        let doc = module_yaml_doc("/proj/app/module.yaml", "product: jvm/app\n");
        let actions =
            openidea_plugin::language_features::LanguageFeatures::gutter_actions(&mut m, &doc);
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].line, 0);
        assert_eq!(actions[0].command, "run-kotlin");
        assert_eq!(
            actions[0].argument.as_deref(),
            Some("/proj/app/module.yaml")
        );
        // Clicking the marker runs the module's run configuration (argument
        // pins the module file, selection-independent).
        let out = m
            .run_command(
                "run-kotlin",
                &mock.invocation(),
                actions[0].argument.as_deref(),
            )
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.run (mock-run-0)"));
    }

    #[test]
    fn gutter_actions_on_test_settings_line_start_the_test_config() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        let text = "product: jvm/app\ntest-settings:\n  jvm: {}\n";
        let doc = module_yaml_doc("/proj/app/module.yaml", text);
        let actions =
            openidea_plugin::language_features::LanguageFeatures::gutter_actions(&mut m, &doc);
        let test_marker = actions.iter().find(|a| a.command == "test-kotlin").unwrap();
        assert_eq!(test_marker.line, 1);
        let out = m
            .run_command(
                "test-kotlin",
                &mock.invocation(),
                test_marker.argument.as_deref(),
            )
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.test (mock-run-0)"));
    }

    #[test]
    fn gutter_actions_are_module_yaml_only() {
        let mut m = Main::default();
        // Templates and other YAML files get no markers (no concrete module).
        assert!(
            openidea_plugin::language_features::LanguageFeatures::gutter_actions(
                &mut m,
                &module_yaml_doc("/proj/app/app.module-template.yaml", "product: jvm/app\n")
            )
            .is_empty()
        );
        assert!(
            openidea_plugin::language_features::LanguageFeatures::gutter_actions(
                &mut m,
                &module_yaml_doc("/proj/project.yaml", "product: jvm/app\n")
            )
            .is_empty()
        );
        // Invalid YAML: empty, never a panic.
        assert!(
            openidea_plugin::language_features::LanguageFeatures::gutter_actions(
                &mut m,
                &module_yaml_doc("/proj/app/module.yaml", "product: [unclosed\n")
            )
            .is_empty()
        );
    }

    // ---- Plugin settings code lenses（AmperPluginSettingsCodeVisionProvider）----

    #[test]
    fn code_lenses_over_plugins_keys_open_the_settings_class() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/app/module.yaml",
            "product: jvm/app\n\nplugins:\n  demo:\n    enabled: true\n",
        );
        mock.add_file(
            "/proj/demo/plugin.yaml",
            "product: jvm/amper-plugin\npluginInfo:\n  id: demo\n  settingsClass: com.example.DemoSettings\n",
        );
        mock.add_file(
            "/proj/demo/src/main/kotlin/com/example/Demo.kt",
            "package com.example\n\ninterface DemoSettings {\n  val verbose: Boolean\n}\n",
        );
        let mut m = Main::default();
        let doc = module_yaml_doc(
            "/proj/app/module.yaml",
            "product: jvm/app\n\nplugins:\n  demo:\n    enabled: true\n",
        );
        let lenses =
            openidea_plugin::language_features::LanguageFeatures::code_lenses(&mut m, &doc);
        assert_eq!(lenses.len(), 1);
        let l = &lenses[0];
        assert_eq!(l.range.start, Position::new(3, 2));
        assert_eq!(l.range.end, Position::new(3, 6));
        assert_eq!(l.title, "Go to plugin settings class");
        assert_eq!(l.command, console_view::OPEN_LOCATION_COMMAND);
        assert_eq!(
            l.argument.as_deref(),
            Some("/proj/demo/src/main/kotlin/com/example/Demo.kt:2")
        );
    }

    #[test]
    fn code_lenses_are_module_like_only_and_skip_unresolved_plugins() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file(
            "/proj/app/module.yaml",
            "product: jvm/app\n\nplugins:\n  demo:\n",
        );
        mock.add_file("/proj/demo/plugin.yaml", "product: jvm/amper-plugin\n");
        let mut m = Main::default();
        // project.yaml / plugin.yaml are outside isAmperModuleLikeFile.
        for path in ["/proj/project.yaml", "/proj/demo/plugin.yaml"] {
            let doc = module_yaml_doc(path, "product: jvm/app\n\nplugins:\n  demo:\n");
            assert!(
                openidea_plugin::language_features::LanguageFeatures::code_lenses(&mut m, &doc)
                    .is_empty(),
                "{path} must not produce lenses"
            );
        }
        // plugin name without manifest / without settingsClass / without a
        // Kotlin declaration: no lens (official `continue`s).
        let doc = module_yaml_doc(
            "/proj/app/module.yaml",
            "product: jvm/app\n\nplugins:\n  demo:\n",
        );
        assert!(
            openidea_plugin::language_features::LanguageFeatures::code_lenses(&mut m, &doc)
                .is_empty()
        );
    }

    #[test]
    fn run_anything_suggests_and_runs_project_configs() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        // Suggestions: the project's exported configurations as kotlin lines.
        let items = openidea_plugin::RunAnything::suggest(&mut m, "/proj", "kotlin", "kotlin");
        assert_eq!(
            items.len(),
            4,
            "{:?}",
            items.iter().map(|i| &i.line).collect::<Vec<_>>()
        );
        assert_eq!(items[0].line.as_deref(), Some("kotlin test -m app"));
        // Filter while typing.
        let runs = openidea_plugin::RunAnything::suggest(&mut m, "/proj", "kotlin", "kotlin run");
        // Both runnable modules match (app + the jvm/library module, which the
        // config table also serves a plain run entry — `jvm/library` is not a
        // `/lib` product).
        assert_eq!(
            runs.len(),
            2,
            "{:?}",
            runs.iter().map(|i| &i.line).collect::<Vec<_>>()
        );
        assert_eq!(runs[0].line.as_deref(), Some("kotlin run -m app"));
        // Unknown project root: no suggestions, no host calls.
        assert!(
            openidea_plugin::RunAnything::suggest(&mut m, "/other", "kotlin", "kotlin").is_empty()
        );
        // Running a suggested line claims it and starts the configuration.
        assert!(openidea_plugin::RunAnything::run(
            &mut m,
            "/proj",
            "kotlin",
            "kotlin run -m app"
        ));
        assert_eq!(mock.configuration_runs()[0].1, "kt-jvm.app.run");
        // start_run failure still claims the line (wit contract) — the fixture
        // app module.yaml has no compose flag, so the hot-reload configuration
        // is not exported and the start fails with a real-error notification.
        assert!(openidea_plugin::RunAnything::run(
            &mut m,
            "/proj",
            "kotlin",
            "kotlin run -m app --compose-hot-reload"
        ));
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("Failed to start kt-jvm.app.hot-reload"))
        );
    }

    #[test]
    fn run_anything_foreign_lines_are_refused() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        // Not our subcommands / not our program: the line falls through to the
        // shell (wit contract: `false` leaves it to the IDE's other entries).
        assert!(!openidea_plugin::RunAnything::run(
            &mut m,
            "/proj",
            "kotlin",
            "kotlin build"
        ));
        assert!(!openidea_plugin::RunAnything::run(
            &mut m,
            "/proj",
            "kotlin",
            "make run -m app"
        ));
        assert!(mock.configuration_runs().is_empty());
        // Unknown module: refused with an info notification.
        assert!(!openidea_plugin::RunAnything::run(
            &mut m,
            "/proj",
            "kotlin",
            "kotlin run -m ghost"
        ));
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("No Kotlin Toolchain module 'ghost'"))
        );
    }

    #[test]
    fn run_kotlin_argument_pins_the_module_file() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        // No selection / editor: the gutter argument alone resolves the module.
        let out = m
            .run_command(
                "run-kotlin",
                &mock.invocation(),
                Some("/proj/lib/module.yaml"),
            )
            .unwrap();
        assert!(out.is_none(), "lib module: no run config, notify instead");
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("Failed to start kt-kotlin.lib.run"))
        );
    }

    // ---- 计划二 Task 4：LSP-first 语义（definition/hover provider 走新包装） ----

    const KT_LSP_SAMPLE: &str = "class Greeter {\n    fun greet() {\n        println(greet)\n    }\n}\nfun main() {\n    val g = Greeter()\n    g.greet()\n}\n";

    fn kt_lsp_doc(path: &str) -> Document {
        Document {
            path: path.into(),
            language: "kotlin".into(),
            version: 1,
            text: KT_LSP_SAMPLE.into(),
        }
    }

    #[test]
    fn kotlin_definition_provider_prefers_lsp() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "code.semantics"]);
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
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "code.semantics"]);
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
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "code.semantics"]);
        mock.set_project_root(Some("/ktc-yaml"));
        mock.add_file(
            "/ktc-yaml/catalog.yaml",
            "catalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n",
        );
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
        let files = m
            .rename(&doc, Position::new(1, 15), "ktor2")
            .expect("rename ok");
        let lib = files
            .iter()
            .find(|(p, _)| p == "/ktc-rn/lib/module.yaml")
            .expect("索引引用入编辑");
        assert_eq!(lib.1.len(), 1);
        // 接线钉：起点列 = `$` 列 4 + "$catalog.".len() = 13；若误用 `$` 起点列
        // 本身（4），此断言必炸。
        assert_eq!(
            lib.1[0].range,
            Range::new(Position::new(3, 13), Position::new(3, 17))
        );
        assert_eq!(lib.1[0].text, "ktor2");
    }

    /// plugin.yaml 任务重命名接线：`tasks.*` 任务键 + 同文件 checks/commands
    /// 引用一并改写（官方 AmperTaskNameRenameHandler parity）。
    #[test]
    fn rename_provider_renames_plugin_yaml_task_names_with_references() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-task"));
        let text = "product: jvm/amper-plugin\ntasks:\n  build:\n    action: !com.example.BuildAction\nchecks:\n  - performedBy: build\n  - build\n";
        mock.add_file("/ktc-task/plugin.yaml", text);
        let doc = Document {
            path: "/ktc-task/plugin.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let mut m = Main::default();
        use openidea_plugin::RenameProvider as _;
        let prep = m
            .prepare_rename(&doc, Position::new(2, 4))
            .expect("任务键上");
        assert_eq!(prep.placeholder.as_deref(), Some("build"));
        assert_eq!(
            prep.range,
            Range::new(Position::new(2, 2), Position::new(2, 7))
        );
        let files = m
            .rename(&doc, Position::new(2, 4), "package")
            .expect("rename ok");
        assert_eq!(files.len(), 1, "同文件引用（不跨文件收集）");
        let edits = &files[0].1;
        assert_eq!(edits.len(), 3, "任务键 + performedBy + 列表速记");
        assert_eq!(
            edits[0].range,
            Range::new(Position::new(2, 2), Position::new(2, 7))
        );
        assert!(
            edits
                .iter()
                .any(|e| e.range.start == Position::new(5, 17) && e.text == "package")
        );
        assert!(
            edits
                .iter()
                .any(|e| e.range.start == Position::new(6, 4) && e.text == "package")
        );
        // 非任务键光标（action 行）→ 明确报错。
        assert!(m.rename(&doc, Position::new(3, 10), "x").is_err());
    }

    /// inlay-hints 接线：is_amper_file 门 + GAV / product 平台提示。
    #[test]
    fn inlay_hints_wires_gav_and_product_hints_on_yaml_docs() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-ih"));
        mock.add_file(
            "/ktc-ih/catalog.yaml",
            "catalog:\n  ktor: io.ktor:ktor-core:1.0\n",
        );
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
        assert!(
            hints.iter().any(|h| h.label == "io.ktor:ktor-core:1.0"),
            "GAV hint：{hints:?}"
        );
        assert!(
            hints.iter().any(|h| h.label == "platforms: jvm"),
            "product hint：{hints:?}"
        );
        // 非 toolchain yaml：零 hint。
        let other = Document {
            path: "/ktc-ih/other.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/app\n".into(),
        };
        assert!(
            m.inlay_hints(&other, Range::new(Position::new(0, 0), Position::new(1, 0)))
                .is_empty()
        );
    }

    /// Batch 3 search 接线：五类实体真源（模块 / catalog / 依赖 / 任务 /
    /// mainClass）经 mock 工程汇出，Location 锚点与 Command arg 编码符合契约。
    #[test]
    fn search_provider_wires_five_real_sources() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/ktc-se"));
        mock.add_file("/ktc-se/project.yaml", "modules:\n  - //app\n  - //lib\n");
        mock.add_file(
            "/ktc-se/app/module.yaml",
            "product: jvm/app\ndependencies:\n  - $catalog.ktor\nsettings:\n  jvm:\n    mainClass: com.example.MainKt\n",
        );
        mock.add_file("/ktc-se/lib/module.yaml", "product: kmp/lib\n");
        mock.add_file(
            "/ktc-se/catalog.yaml",
            "catalog:\n  ktor: io.ktor:ktor-core:1.0\n  orphan: x:y:1.0\n",
        );
        // Old fallback target for an unreferenced catalog key.
        mock.add_file("/ktc-se/module.yaml", "product: jvm/app\n");
        mock.add_file(
            "/ktc-se/app/src/main.kt",
            "package com.example\nfun main() {}\n",
        );
        mock.on_search(|q, _limit| {
            if q.pattern == "$catalog.ktor" {
                Ok(openidea_plugin::TextSearch {
                    matches: vec![openidea_plugin::TextMatch {
                        location: Location {
                            path: "app/module.yaml".into(),
                            range: Range::new(Position::new(2, 4), Position::new(2, 17)),
                        },
                        line: "  - $catalog.ktor".into(),
                    }],
                    limit_hit: false,
                })
            } else {
                Ok(openidea_plugin::TextSearch::default())
            }
        });
        let mut m = Main::default();
        use openidea_plugin::search::{SearchProvider as _, SearchTarget as ST};
        let ctx = mock.invocation();

        // 模块 + 任务：模块锚在 product 行；任务 Command 用已声明命令与配置 id。
        let page = m
            .search(search::CATEGORY, "app", 100, &ctx)
            .expect("search ok");
        let module_item = page
            .items
            .iter()
            .find(|i| i.id == "module:app@/ktc-se/app/module.yaml")
            .expect("module item");
        match &module_item.target {
            ST::Location(loc) => {
                assert_eq!(loc.path, "/ktc-se/app/module.yaml");
                assert_eq!(loc.range.start, Position::new(0, 0));
            }
            other => panic!("module target should be Location: {other:?}"),
        }
        let task_items: Vec<_> = page
            .items
            .iter()
            .filter(|i| i.id.starts_with("task:"))
            .collect();
        assert_eq!(
            task_items.len(),
            2,
            "app test + run configs: {:?}",
            page.items
        );
        let run_cfg = task_items
            .iter()
            .find(|i| i.id == "task:kt-jvm.app.run@/ktc-se/app/module.yaml")
            .expect("run task item");
        match &run_cfg.target {
            ST::Command { id, arg } => {
                assert_eq!(id, search::RUN_COMMAND);
                assert_eq!(arg.as_deref(), Some("kt-jvm.app.run"));
            }
            other => panic!("task target should be Command: {other:?}"),
        }
        assert_eq!(
            run_cfg.description.as_deref(),
            Some("kotlin run -m app"),
            "teamcity flag hidden from the description"
        );
        let test_cfg = task_items
            .iter()
            .find(|i| i.id == "task:kt-jvm.app.test@/ktc-se/app/module.yaml")
            .expect("test task item");
        match &test_cfg.target {
            ST::Command { id, arg } => {
                assert_eq!(id, search::TEST_COMMAND);
                assert_eq!(arg.as_deref(), Some("kt-jvm.app.test"));
            }
            other => panic!("task target should be Command: {other:?}"),
        }
        assert_eq!(test_cfg.description.as_deref(), Some("kotlin test -m app"));

        // catalog key + 依赖：都跳真实引用行（catalog 在第一引用，依赖在依赖行）。
        let page = m
            .search(search::CATEGORY, "ktor", 100, &ctx)
            .expect("search ok");
        let catalog_item = page
            .items
            .iter()
            .find(|i| i.id == "catalog:ktor@/ktc-se/app/module.yaml")
            .expect("catalog item");
        match &catalog_item.target {
            ST::Location(loc) => {
                assert_eq!(loc.path, "/ktc-se/app/module.yaml");
                assert_eq!(loc.range.start.line, 2);
            }
            other => panic!("catalog target should be Location: {other:?}"),
        }
        let dep_item = page
            .items
            .iter()
            .find(|i| i.id.starts_with("dependency:"))
            .expect("dependency item");
        assert_eq!(
            dep_item.id,
            "dependency:$catalog.ktor@/ktc-se/app/module.yaml"
        );
        match &dep_item.target {
            ST::Location(loc) => {
                assert_eq!(loc.path, "/ktc-se/app/module.yaml");
                assert_eq!(loc.range.start.line, 2);
            }
            other => panic!("dependency target should be Location: {other:?}"),
        }

        // 无引用 catalog 键回退旧版 {root}/module.yaml line 0。
        let page = m
            .search(search::CATEGORY, "orphan", 100, &ctx)
            .expect("search ok");
        let orphan = page
            .items
            .iter()
            .find(|i| i.id == "catalog:orphan@/ktc-se/module.yaml")
            .expect("orphan catalog item");
        match &orphan.target {
            ST::Location(loc) => {
                assert_eq!(loc.path, "/ktc-se/module.yaml");
                assert_eq!(loc.range.start.line, 0);
            }
            other => panic!("orphan target should be Location: {other:?}"),
        }

        // mainClass 候选：跳源文件 fun main 行（0-based line 1）。
        let page = m
            .search(search::CATEGORY, "MainKt", 100, &ctx)
            .expect("search ok");
        let main_item = page
            .items
            .iter()
            .find(|i| i.id == "mainclass:com.example.MainKt@/ktc-se/app/src/main.kt")
            .expect("mainClass item");
        match &main_item.target {
            ST::Location(loc) => {
                assert_eq!(loc.path, "/ktc-se/app/src/main.kt");
                assert_eq!(loc.range.start.line, 1);
            }
            other => panic!("mainClass target should be Location: {other:?}"),
        }

        // 未知类目由 provider 拒绝。
        assert!(m.search("other-category", "", 10, &ctx).is_err());
    }

    /// Command 目标 arg 链：search 的配置 id 经 run-kotlin / test-kotlin 的
    /// arg 直接启动对应已导出配置（不当作文件路径解析）。
    #[test]
    fn run_commands_accept_search_config_id_argument() {
        let mock = mock_toolchain_project();
        let mut m = Main::default();
        let out = m
            .run_command("run-kotlin", &mock.invocation(), Some("kt-jvm.app.run"))
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.run (mock-run-0)"));
        let out = m
            .run_command("test-kotlin", &mock.invocation(), Some("kt-jvm.app.test"))
            .unwrap();
        assert_eq!(out.as_deref(), Some("started kt-jvm.app.test (mock-run-1)"));
        // 命令与配置类型不匹配时拒绝，不启动第二个同名配置。
        let out = m
            .run_command("run-kotlin", &mock.invocation(), Some("kt-jvm.app.test"))
            .unwrap();
        assert!(out.is_none());
        assert_eq!(mock.configuration_runs().len(), 2);
        assert!(
            mock.notifications()
                .iter()
                .any(|n| n.body.contains("is a test configuration")),
            "{:?}",
            mock.notifications()
        );
    }
}

#[cfg(test)]
mod shorthand_product_platform_tests {
    use super::*;

    #[test]
    fn shorthand_android_app_gives_android_platform() {
        assert_eq!(
            module_platforms_of("product: android/app\nsettings:\n  android:\n"),
            vec!["android"]
        );
    }

    #[test]
    fn shorthand_jvm_lib_gives_jvm() {
        assert_eq!(module_platforms_of("product: jvm/lib\n"), vec!["jvm"]);
    }

    #[test]
    fn shorthand_kmp_stays_ungated() {
        assert!(module_platforms_of("product: kmp/lib\n").is_empty());
    }

    #[test]
    fn inline_and_block_forms_still_parse() {
        assert_eq!(
            module_platforms_of("product: { platforms: [android, ios] }\n"),
            vec!["android", "ios"]
        );
        assert_eq!(
            module_platforms_of("product:\n  type: lib\n  platforms:\n    - android\n"),
            vec!["android"]
        );
    }
}

// ---- Official IgnoreAllModulesInFix wiring ----

#[cfg(test)]
mod ignore_module_tests {
    use super::*;

    #[test]
    fn ignored_modules_key_is_per_project_and_forward_slashed() {
        assert_eq!(
            ignored_modules_key("C:/p"),
            "kotlin-toolchain/ignored-modules/C:/p"
        );
        assert_eq!(
            ignored_modules_key("C:\\p"),
            "kotlin-toolchain/ignored-modules/C:/p"
        );
    }

    #[test]
    fn module_not_in_project_suppressed_by_ignored_prefix() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ig1"));
        mock.add_file("/ig1/project.yaml", "modules:\n  - //other\n");
        mock.add_file("/ig1/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        mock.open_editor("/ig1/app/module.yaml", "yaml", "product: jvm/app\n", &[]);
        mock.refresh_diagnostics(&mut m);
        let diags = mock.provider_diagnostics()["/ig1/app/module.yaml"].clone();
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("module-not-in-project")),
            "unregistered module must warn before ignoring: {diags:?}"
        );
        // Ignore app/: the same input no longer reports it (official
        // isPathIgnored short-circuit in AmperModuleNotInProjectInspection).
        host::storage::set(&ignored_modules_key("/ig1"), r#"["app"]"#).unwrap();
        mock.refresh_diagnostics(&mut m);
        let diags = mock.provider_diagnostics()["/ig1/app/module.yaml"].clone();
        assert!(
            !diags
                .iter()
                .any(|d| d.code.as_deref() == Some("module-not-in-project")),
            "ignored prefix must suppress the warning: {diags:?}"
        );
    }

    #[test]
    fn ignore_data_action_resolves_into_sorted_storage() {
        let mock = openidea_plugin::mock::MockHost::install()
            .with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/ig2"));
        mock.add_file("/ig2/project.yaml", "modules:\n  - //other\n");
        mock.add_file("/ig2/app/sub/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        let doc = Document {
            path: "/ig2/app/sub/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: "product: jvm/app\n".into(),
        };
        let actions = m.code_actions(&doc, Range::new(Position::new(0, 0), Position::new(1, 0)));
        let titles: Vec<String> = actions
            .iter()
            .filter(|a| {
                a.data
                    .as_deref()
                    .is_some_and(|d| d.starts_with("ignore-module:"))
            })
            .map(|a| a.title.clone())
            .collect();
        assert_eq!(
            titles,
            vec!["Ignore modules in app/sub", "Ignore modules in app"]
        );
        let chosen = actions
            .iter()
            .find(|a| a.data.as_deref() == Some("ignore-module:app/sub"))
            .unwrap()
            .clone();
        let out = m.resolve_code_action(&doc, chosen).expect("resolve ok");
        assert!(out.edits.is_empty(), "data actions carry no edits");
        let stored = host::storage::get(&ignored_modules_key("/ig2"))
            .unwrap()
            .unwrap();
        assert_eq!(stored, r#"["app/sub"]"#);
    }

    // ---- Project Structure 自动同步（parity #4 项 7–8 批④）----

    /// These tests span several host calls on the global mock host; a lock
    /// keeps the three of them from interleaving with each other (they still
    /// tolerate unrelated tests touching unrelated state).
    fn structure_mock() -> openidea_plugin::mock::MockHost {
        projectstructure::reset_sync_state_for_tests();
        openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "build.read",
            "events",
            "storage",
        ])
    }

    fn jdk(
        name: &str,
        version: Option<&str>,
        home: Option<&str>,
        active: bool,
    ) -> openidea_plugin::SdkInfo {
        openidea_plugin::SdkInfo {
            kind: "jdk".into(),
            name: name.into(),
            path: format!("/jdks/{name}"),
            version: version.map(str::to_string),
            source: "user".into(),
            home: home.map(str::to_string),
            active,
        }
    }

    /// wit events 无 project-opened 事件：项目内首次打开配置文件 →
    /// 250 ms 定时器 → 应用一次结构贡献；同一工程第二次打开不再触发。
    #[test]
    fn structure_syncs_once_on_first_config_open() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-open"));
        mock.add_file("/p-open/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/p-open/app/module.yaml",
            "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      version: 17\n",
        );
        mock.set_sdks(vec![jdk("tem-17", Some("17.0.10"), Some("/jdks/17"), true)]);
        let mut m = Main::default();
        let open = Event::FileOpened("/p-open/app/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert_eq!(
            mock.timers().get(STRUCT_OPEN_TIMER_ID),
            Some(&STRUCT_OPEN_DELAY_MS),
            "first config-file open arms the open-sync timer"
        );
        let ev = mock.fire_timer(STRUCT_OPEN_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let st = mock.project_structure().expect("structure applied");
        assert_eq!(st.modules.len(), 1);
        assert_eq!(st.modules[0].path, "app");
        assert_eq!(st.modules[0].jdk.as_deref(), Some("/jdks/17"));
        assert_eq!(st.source_roots, vec!["app/src".to_string()]);
        // Maintainer dogfood feedback (2026-12-22): the first automatic apply
        // notifies success with the same counts wording as the manual command.
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "open-time success notifies");
        assert_eq!(
            notes[0].1.notification.level,
            openidea_plugin::NotificationLevel::Info
        );
        let body = &notes[0].1.notification.body;
        assert!(body.contains("Project structure synced"), "{body}");
        assert!(body.contains("1 modules, 1 source roots"), "{body}");
        // Second open in the same project: no re-arm, no redundant apply.
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert!(!mock.timers().contains_key(STRUCT_OPEN_TIMER_ID));
        assert_eq!(mock.project_notifications().len(), 1);
    }

    /// 可选 build.read 未授权时 Project::sdks 返回 denied（SDK
    /// crates/ide-plugin/src/wit_host.rs 的 require(Capability::BuildRead)），
    /// jdk_sdks 必须降级为空列表：结构贡献照常应用，模块 jdk 留空，
    /// 语言级别仍携带 module.yaml 声明的 JDK 版本。
    #[test]
    fn structure_sync_degrades_when_build_read_not_granted() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        projectstructure::reset_sync_state_for_tests();
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-nobuildread"));
        mock.add_file("/p-nobuildread/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/p-nobuildread/app/module.yaml",
            "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      version: 17\n",
        );
        // A listed JDK would be picked if Project::sdks succeeded; without
        // the grant it must be denied and treated as an empty SDK list.
        mock.set_sdks(vec![jdk("tem-17", Some("17.0.10"), Some("/jdks/17"), true)]);
        let proj = mock.invocation().project().unwrap();
        assert!(matches!(
            proj.sdks(Some("jdk")),
            Err(openidea_plugin::Error::Denied(_))
        ));
        let (_, applied) = projectstructure::apply_structure(&proj).unwrap();
        assert!(applied, "structure still applies without build.read");
        let st = mock.project_structure().expect("structure applied");
        assert_eq!(st.modules.len(), 1);
        assert_eq!(st.modules[0].path, "app");
        assert_eq!(st.modules[0].jdk, None, "module JDK degrades to unset");
        assert_eq!(st.modules[0].language_level.as_deref(), Some("17"));
        assert_eq!(st.source_roots, vec!["app/src".to_string()]);
        projectstructure::reset_sync_state_for_tests();
    }

    /// 宿主重启后恢复配置页签：不会触发 file-opened，但前端在启动/活动编辑器
    /// 变化时上报 editor-focused（bridge.ts:53-65 → plugin_set_active_file →
    /// WorkbenchEvent::EditorFocused）。activate 订阅该事件，聚焦恢复的
    /// 配置文件即武装一次性同步；同一工程再次聚焦不再触发（已同步缓存）。
    #[test]
    fn structure_restored_session_focus_syncs_without_file_opened() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-restore"));
        mock.add_file("/p-restore/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-restore/app/module.yaml", "product: jvm/app\n");
        mock.set_sdks(vec![jdk("tem-17", Some("17.0.10"), Some("/jdks/17"), true)]);
        let mut m = Main::default();
        m.activate(&mock.context("springeye.kotlin-toolchain"))
            .unwrap();
        assert!(
            mock.subscriptions().contains(&EventKind::EditorFocused),
            "activate subscribes editor-focused for the restored-session trigger"
        );
        // Restore scenario: project open + focused config editor, NO FileOpened.
        let focus = Event::EditorFocused(Some("/p-restore/app/module.yaml".into()));
        m.handle_events(std::slice::from_ref(&focus), &mock.invocation());
        assert_eq!(
            mock.timers().get(STRUCT_OPEN_TIMER_ID),
            Some(&STRUCT_OPEN_DELAY_MS),
            "editor-focused on a restored config file arms the open-sync timer"
        );
        let ev = mock.fire_timer(STRUCT_OPEN_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let st = mock
            .project_structure()
            .expect("structure applied on restore");
        assert_eq!(st.modules.len(), 1);
        assert_eq!(st.modules[0].path, "app");
        assert_eq!(st.modules[0].jdk.as_deref(), Some("/jdks/17"));
        assert_eq!(st.source_roots, vec!["app/src".to_string()]);
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "restored-session apply notifies success");
        assert_eq!(
            notes[0].1.notification.level,
            openidea_plugin::NotificationLevel::Info
        );
        assert!(
            notes[0]
                .1
                .notification
                .body
                .contains("Project structure synced"),
            "{}",
            notes[0].1.notification.body
        );
        // Already synced this session: another config focus neither re-arms
        // nor re-applies (per-project once cache).
        let focus_root = Event::EditorFocused(Some("/p-restore/project.yaml".into()));
        m.handle_events(std::slice::from_ref(&focus_root), &mock.invocation());
        assert!(!mock.timers().contains_key(STRUCT_OPEN_TIMER_ID));
        assert_eq!(mock.project_notifications().len(), 1);
    }

    /// editor-focused 仅在路径属于本工程的 project.yaml/module.yaml 时武装
    /// 同步；非配置文件、无聚焦（None）、其他工程的路径都忽略。
    #[test]
    fn structure_editor_focus_ignores_non_config_and_foreign_paths() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-focus-ignore"));
        mock.add_file("/p-focus-ignore/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-focus-ignore/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        for event in [
            Event::EditorFocused(Some("/p-focus-ignore/app/src/Main.kt".into())),
            Event::EditorFocused(Some("/p-focus-ignore/README.md".into())),
            Event::EditorFocused(None),
            Event::EditorFocused(Some("/elsewhere/app/module.yaml".into())),
        ] {
            m.handle_events(std::slice::from_ref(&event), &mock.invocation());
        }
        assert!(
            !mock.timers().contains_key(STRUCT_OPEN_TIMER_ID),
            "no open-sync timer for non-config or foreign focus"
        );
        assert!(mock.project_structure().is_none());
    }

    /// plugin.toml 必须声明 on-event 激活（events.wit:29-31）：宿主重启后
    /// 运行期订阅清空，未声明的 kind 不会唤醒插件，恢复页签的
    /// editor-focused 就收不到，首次结构同步仍会落空。
    #[test]
    fn plugin_toml_declares_event_activation_for_restored_session() {
        let toml = include_str!("../plugin.toml");
        let line = toml
            .lines()
            .find(|l| l.trim_start().starts_with("activation = ["))
            .expect("plugin.toml declares activation");
        for kind in [
            "on-event:editor-focused",
            "on-event:file-opened",
            "on-event:file-saved",
            "on-event:files-changed",
        ] {
            assert!(
                line.contains(kind),
                "activation line must contain {kind}: {line}"
            );
        }
    }

    /// Kotlin provider 同时声明 definition 与插件自有语法诊断（不新增权限）。
    #[test]
    fn plugin_toml_declares_kotlin_diagnostics_provider() {
        let toml = include_str!("../plugin.toml");
        let idx = toml
            .find("languages = [\"kotlin\"]")
            .expect("kotlin provider declared");
        let block = &toml[idx.saturating_sub(300)..idx];
        assert!(
            block.contains("kinds = [\"definition\", \"diagnostics\"]"),
            "kotlin provider must declare definition + diagnostics: {block}"
        );
    }

    /// 保存 2 秒去抖：多次保存共砭同一 timer id，触发后应用一次。
    #[test]
    fn structure_save_debounce_coalesces_and_applies_once() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-save"));
        mock.add_file("/p-save/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-save/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        let save = Event::FileSaved("/p-save/module.yaml".into());
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        assert_eq!(
            mock.timers().get(STRUCT_SAVE_TIMER_ID),
            Some(&STRUCT_SAVE_DEBOUNCE_MS)
        );
        // A burst of saves re-arms the same single timer id (coalescing);
        // the panel-rerun timer (Settings ②) rides along with its own id.
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        assert_eq!(
            mock.timers().len(),
            3,
            "structure timer + diag timer + panel rerun timer"
        );
        // Fire it: applied once. No sdks registered → module jdk unset.
        let ev = mock.fire_timer(STRUCT_SAVE_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let st = mock.project_structure().expect("structure applied");
        assert_eq!(st.modules.len(), 1);
        assert_eq!(st.modules[0].jdk, None);
        assert!(!mock.timers().contains_key(STRUCT_SAVE_TIMER_ID));
        // Save-debounced success also notifies, same counts wording.
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "save-debounced success notifies");
        assert_eq!(
            notes[0].1.notification.level,
            openidea_plugin::NotificationLevel::Info
        );
        let body = &notes[0].1.notification.body;
        assert!(body.contains("Project structure synced"), "{body}");
        assert!(body.contains("1 modules, 1 source roots"), "{body}");
        // A later identical save round pushes nothing new (idempotent apply)
        // and a skipped re-apply is not a sync: it stays silent.
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        let ev = mock.fire_timer(STRUCT_SAVE_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        assert_eq!(mock.project_structure(), Some(st));
        assert_eq!(
            mock.project_notifications().len(),
            1,
            "skipped identical re-apply stays silent"
        );
    }

    /// kt-sync-structure 手动命令保留：重建并应用，重复执行报告
    /// already up to date 且不再重复 set。
    #[test]
    fn manual_sync_command_reports_unchanged_on_second_run() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-cmd"));
        mock.add_file("/p-cmd/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-cmd/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        let first = m
            .run_command("kt-sync-structure", &mock.invocation(), None)
            .unwrap();
        let first = first.expect("some report");
        assert!(first.contains("synced"), "first run: {first}");
        // UX (2026-12-22 dogfood feedback): the command always shows a visible
        // result balloon — success carries a "Sync again" button.
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].1.notification.body.contains("synced"));
        assert!(
            notes[0]
                .1
                .notification
                .body
                .contains("1 modules, 1 source roots"),
            "{}",
            notes[0].1.notification.body
        );
        assert!(
            notes[0]
                .1
                .actions
                .iter()
                .any(|a| a.command == "kt-sync-structure")
        );
        let second = m
            .run_command("kt-sync-structure", &mock.invocation(), None)
            .unwrap();
        let second = second.expect("some report");
        assert!(
            second.contains("already up to date"),
            "second run: {second}"
        );
        assert_eq!(mock.project_notifications().len(), 2);
    }

    /// A non-Toolchain project (no project.yaml / root module.yaml) gets an
    /// explicit "nothing was applied" message instead of a silent no-op.
    #[test]
    fn manual_sync_on_non_toolchain_project_explains_itself() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-other"));
        mock.add_file("/p-other/README.md", "not a toolchain project\n");
        let mut m = Main::default();
        let out = m
            .run_command("kt-sync-structure", &mock.invocation(), None)
            .unwrap();
        let out = out.expect("some report");
        assert!(
            out.contains("No Kotlin Toolchain project structure"),
            "{out}"
        );
        assert!(mock.project_structure().is_none(), "nothing applied");
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(
            notes[0].1.notification.level,
            openidea_plugin::NotificationLevel::Warning
        );
        assert!(notes[0].1.notification.body.contains("nothing was applied"));
    }

    /// Status bar item (plugin-only): a manual `kt-sync-structure` updates the
    /// item to `Sync <N>` with the module count reused from the mapping and
    /// keeps the click command; a non-Toolchain manual sync hides it.
    #[test]
    fn manual_sync_updates_sync_status_bar_item() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-status-cmd"));
        mock.add_file("/p-status-cmd/project.yaml", "modules: [//app, //lib]\n");
        mock.add_file("/p-status-cmd/app/module.yaml", "product: jvm/app\n");
        mock.add_file("/p-status-cmd/lib/module.yaml", "product: jvm/lib\n");
        let mut m = Main::default();
        m.run_command("kt-sync-structure", &mock.invocation(), None)
            .unwrap();
        let item = mock
            .status_items()
            .get(projectstructure::SYNC_STATUS_ITEM_ID)
            .expect("status item after manual sync")
            .clone();
        assert_eq!(item.text, "Sync 2");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(
            tooltip.contains("2 modules — project structure is in sync (click to sync)"),
            "{tooltip}"
        );
        assert_eq!(item.command.as_deref(), Some("kt-sync-structure"));

        // A non-Toolchain project hides a previously published item.
        let mock = structure_mock();
        mock.set_project_root(Some("/p-status-plain"));
        mock.add_file("/p-status-plain/README.md", "plain\n");
        host::set_status_item(
            projectstructure::SYNC_STATUS_ITEM_ID,
            &openidea_plugin::StatusItem {
                text: "Sync 2".into(),
                tooltip: None,
                command: Some("kt-sync-structure".into()),
            },
        );
        m.run_command("kt-sync-structure", &mock.invocation(), None)
            .unwrap();
        assert!(
            !mock
                .status_items()
                .contains_key(projectstructure::SYNC_STATUS_ITEM_ID),
            "non-Toolchain project hides the item"
        );
    }

    /// Open/focus events keep the sync status item current: focusing a
    /// non-config file in a Toolchain project publishes the pending state, and
    /// the config-open + timer auto-sync publishes the module count.
    #[test]
    fn open_and_focus_events_update_sync_status_bar_item() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-status-focus"));
        mock.add_file("/p-status-focus/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-status-focus/app/module.yaml", "product: jvm/app\n");
        mock.add_file("/p-status-focus/app/src/Main.kt", "fun main() {}\n");
        mock.set_sdks(vec![jdk("tem-17", Some("17.0.10"), Some("/jdks/17"), true)]);
        let mut m = Main::default();
        let focus = Event::EditorFocused(Some("/p-status-focus/app/src/Main.kt".into()));
        m.handle_events(std::slice::from_ref(&focus), &mock.invocation());
        let item = mock
            .status_items()
            .get(projectstructure::SYNC_STATUS_ITEM_ID)
            .expect("pending status item")
            .clone();
        assert_eq!(item.text, "Sync");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(
            tooltip.contains("project structure has not been synced yet"),
            "{tooltip}"
        );
        assert!(
            tooltip.contains("click to sync the project structure"),
            "{tooltip}"
        );
        assert_eq!(item.command.as_deref(), Some("kt-sync-structure"));

        let open = Event::FileOpened("/p-status-focus/app/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        let ev = mock.fire_timer(STRUCT_OPEN_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let item = mock
            .status_items()
            .get(projectstructure::SYNC_STATUS_ITEM_ID)
            .expect("synced status item")
            .clone();
        assert_eq!(item.text, "Sync 1");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(
            tooltip.contains("1 module — project structure is in sync"),
            "{tooltip}"
        );
        assert!(!tooltip.contains("1 modules"), "{tooltip}");
    }

    /// Focusing a file in a non-Toolchain project hides the sync status item
    /// (and still arms no open-sync timer for non-config files).
    #[test]
    fn non_toolchain_focus_hides_sync_status_bar_item() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-status-non"));
        mock.add_file("/p-status-non/README.md", "plain\n");
        host::set_status_item(
            projectstructure::SYNC_STATUS_ITEM_ID,
            &openidea_plugin::StatusItem {
                text: "Sync 2".into(),
                tooltip: None,
                command: Some("kt-sync-structure".into()),
            },
        );
        let mut m = Main::default();
        let focus = Event::EditorFocused(Some("/p-status-non/README.md".into()));
        m.handle_events(std::slice::from_ref(&focus), &mock.invocation());
        assert!(
            !mock
                .status_items()
                .contains_key(projectstructure::SYNC_STATUS_ITEM_ID),
            "non-Toolchain focus hides the sync status item"
        );
        assert!(!mock.timers().contains_key(STRUCT_OPEN_TIMER_ID));
    }

    /// Auto-sync failure (here: project.structure capability denied) tells the
    /// user why and points at the manual command; no success toast replaces it.
    #[test]
    fn auto_sync_failure_notifies_with_manual_hint() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        projectstructure::reset_sync_state_for_tests();
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-fail"));
        mock.add_file("/p-fail/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-fail/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        let save = Event::FileSaved("/p-fail/module.yaml".into());
        m.handle_events(std::slice::from_ref(&save), &mock.invocation());
        let ev = mock.fire_timer(STRUCT_SAVE_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "only the failure notification");
        assert!(notes[0].1.notification.body.contains("failed"));
        assert!(
            notes[0]
                .1
                .notification
                .body
                .contains("Sync Project Structure")
        );
    }

    /// Open-time auto-sync failure notifies too (dogfood 2026-12-22): the
    /// first-open apply previously only logged to stderr, leaving the user
    /// with no visible reason why Project Structure stayed empty.
    #[test]
    fn open_time_sync_failure_notifies_with_manual_hint() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        projectstructure::reset_sync_state_for_tests();
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-open-fail"));
        mock.add_file("/p-open-fail/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/p-open-fail/app/module.yaml", "product: jvm/app\n");
        let mut m = Main::default();
        let open = Event::FileOpened("/p-open-fail/app/module.yaml".into());
        m.handle_events(std::slice::from_ref(&open), &mock.invocation());
        assert_eq!(
            mock.timers().get(STRUCT_OPEN_TIMER_ID),
            Some(&STRUCT_OPEN_DELAY_MS)
        );
        let ev = mock.fire_timer(STRUCT_OPEN_TIMER_ID).unwrap();
        m.handle_events(std::slice::from_ref(&ev), &mock.invocation());
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1, "only the failure notification");
        let note = &notes[0].1.notification;
        assert_eq!(note.level, openidea_plugin::NotificationLevel::Warning);
        assert!(
            note.body
                .contains("Automatic project structure sync failed"),
            "{}",
            note.body
        );
        assert!(
            note.body.contains("Sync Project Structure"),
            "{}",
            note.body
        );
    }

    /// A closed project makes `Project::notify` fail with `NotFound`
    /// (widget host.wit:117-119); the sync success path must retry once with
    /// `host::notify` so the balloon is still visible instead of swallowed.
    #[test]
    fn auto_sync_success_falls_back_to_global_notify_when_project_closed() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-notify-ok"));
        let project = host::projects().unwrap().remove(0);
        // Closing the project after the handle was obtained makes
        // project.notify return Err(NotFound) in the mock host.
        mock.set_project_root(None);
        projectstructure::notify_auto_success(&project, "1 source roots, 0 test roots, 1 modules");
        assert!(mock.project_notifications().is_empty());
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1, "fallback global notification is recorded");
        assert_eq!(notes[0].level, NotificationLevel::Info);
        assert_eq!(notes[0].title, "Kotlin Toolchain");
        assert!(
            notes[0].body.contains("Project structure synced"),
            "{}",
            notes[0].body
        );
        assert!(
            notes[0].body.contains("1 modules, 1 source roots"),
            "{}",
            notes[0].body
        );
    }

    /// The automatic failure path falls back the same way and keeps its
    /// Warning level and manual-retry hint.
    #[test]
    fn auto_sync_failure_falls_back_to_global_notify_when_project_closed() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-notify-fail"));
        let project = host::projects().unwrap().remove(0);
        mock.set_project_root(None);
        let err = openidea_plugin::Error::Failed("boom".into());
        projectstructure::notify_auto_failure(&project, &err);
        assert!(mock.project_notifications().is_empty());
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Warning);
        assert!(
            notes[0]
                .body
                .contains("Automatic project structure sync failed"),
            "{}",
            notes[0].body
        );
        assert!(
            notes[0].body.contains("Sync Project Structure"),
            "{}",
            notes[0].body
        );
    }

    /// On fallback the action buttons are dropped because `host::notify`
    /// (`ui.show-notification`) takes no actions (wit host.wit:107-109).
    #[test]
    fn notify_fallback_drops_action_buttons() {
        let _guard = projectstructure::sync_state_test_lock().lock().unwrap();
        let mock = structure_mock();
        mock.set_project_root(Some("/p-notify-actions"));
        let project = host::projects().unwrap().remove(0);
        mock.set_project_root(None);
        projectstructure::notify_project_or_fallback(
            &project,
            NotificationLevel::Info,
            "Kotlin Toolchain",
            "Project structure synced",
            &[openidea_plugin::NotificationAction::new(
                "Sync again",
                "kt-sync-structure",
            )],
        );
        assert!(mock.project_notifications().is_empty());
        assert_eq!(mock.notifications().len(), 1);
        assert!(
            mock.notifications_with_actions().is_empty(),
            "fallback has no action buttons"
        );
    }
}
