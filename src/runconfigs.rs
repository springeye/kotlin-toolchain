//! Per-module run/test execution configurations (Task 5; P8 2026-12-17).
//!
//! Pure core over an injected `read` closure: every module gets a `kotlin
//! test -m <id>` configuration; app products additionally get `kotlin run`
//! configurations. Library products (`kmp/lib`, `jvm/lib`, `<x>/lib`) get no
//! run entry at all — 2026-12-17 user ruling: the CLI accepting a `run -m`
//! for a library does not mean the IDE should offer a run configuration for
//! it, and the official JetBrains producer excludes libraries from Run
//! (tests are kept — libraries are testable). Compose-enabled app modules
//! additionally get a hot-reload configuration. The list is capped at 900
//! entries (the host keeps at most 1000 / 4 MiB) with a log when truncated.
//!
//! The export callback path must only read files: no window host API
//! (pick/input/notify) is ever touched here.

use crate::model::{ProductKind, ToolchainModule, parse_module_yaml, read_project};
use openidea_plugin::{
    LogLevel, OutputMode, PluginExecutionConfiguration, PluginLaunchConfiguration,
    PluginRunConfiguration, host,
};

/// Host-side safety cap: configurations are limited to 1000 / 4 MiB.
pub const MAX_CONFIGS: usize = 900;

/// 运行配置类型前缀（P9 2026-12-17：平台图标 + 隐藏命令行表单）。与
/// plugin.toml `[[contributes.runConfigTypes]]` 的 `matchConfigPrefix`
/// 一一对应：宿主把插件导出的裸 id 拼成 `plugin:<pluginId>:<id>`
/// （ide-host run_detectors.rs `config_id`），前端 RunConfigForm 按该前缀
/// 把配置归属到声明类型，从而展示平台图标并换用自绘表单。前缀约束：
/// - 宿主 `validate_configurations` 对导出 id 逐条跑 `validate_item_id`
///   （execution.rs:535）：`[a-z0-9][a-z0-9._-]*` ≤64 → 冒号非法，
///   分隔一律用 `.`（Task 15 教训的推广）；
/// - 九个前缀两两互不为前缀，前端 `startsWith` 归属无歧义；
/// - `kt-kotlin` 为通用兜底：kmp/lib、jvm/lib、未知 product 的 test 配置
///   走此前缀（库模块现只产 test 不产 run——2026-12-17 裁定）；未知
///   app 型 product 的可运行平台由 CLI 判定，插件不臆断。
pub const RUN_CONFIG_TYPES: &[&str] = &[
    "kt-android",
    "kt-ios",
    "kt-jvm",
    "kt-macos",
    "kt-linux",
    "kt-windows",
    "kt-wasm-js",
    "kt-js",
    "kt-kotlin",
];

/// 模块的配置类型前缀：按 product 映射平台；映射面以 CLI `kotlin init`
/// 实测存在的 app product 为准（android/ios/macos/linux/windows/wasm-js/js
/// + jvm/app），与 [`crate::model`] 的解析结果对应。
pub fn config_type(m: &ToolchainModule) -> &'static str {
    match m.product.as_ref() {
        Some(ProductKind::JvmApp) => "kt-jvm",
        Some(ProductKind::JvmLib) | Some(ProductKind::Kmp) => "kt-kotlin",
        Some(ProductKind::Other(t)) => match t.as_str() {
            "android/app" => "kt-android",
            "ios/app" => "kt-ios",
            "macos/app" => "kt-macos",
            "linux/app" => "kt-linux",
            "windows/app" => "kt-windows",
            "wasm-js/app" => "kt-wasm-js",
            "js/app" => "kt-js",
            _ => "kt-kotlin",
        },
        None => "kt-kotlin",
    }
}

/// 库模块判定（2026-12-17 用户裁定：库模块不能运行，不出现在 run 配置
/// 中；test 配置保留）。覆盖官方 schema 的 lib product 集：`kmp/lib`
/// （[`ProductKind::Kmp`]）、`jvm/lib`（[`ProductKind::JvmLib`]）与任意
/// `<x>/lib`（[`ProductKind::Other`]）。`jvm/app`、平台 app 与无 product
/// 的模块不算库（可运行性由 CLI 判定，配置仍提供）。
pub(crate) fn is_library_product(m: &ToolchainModule) -> bool {
    match m.product.as_ref() {
        Some(ProductKind::JvmLib) | Some(ProductKind::Kmp) => true,
        Some(ProductKind::Other(t)) => t.ends_with("/lib"),
        Some(ProductKind::JvmApp) | None => false,
    }
}

/// Task 15：配置 id 合规化。宿主 `validate_item_id`（ide-extension/src/
/// manifest.rs:669-677）要求 `[a-z0-9][a-z0-9._-]*` 且 ≤64 字符。P9 起
/// 形态为 `<type>.<slug>.<kind>`（type 见 [`config_type`]），slug 为模块
/// id 小写、非 `[a-z0-9._-]` 字符替换为 `-`；首字符不是 `[a-z0-9]` 时补
/// `m-` 前缀；按 type+kind 预算截断保总长 ≤64。
pub fn config_id_typed(ty: &str, module: &str, kind: &str) -> String {
    let mut slug: String = module
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    if !slug.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        slug = format!("m-{slug}");
    }
    // ty + '.' + slug + '.' + kind ≤ 64。
    let budget = 64usize.saturating_sub(ty.len() + 2 + kind.len());
    slug.truncate(budget);
    format!("{ty}.{slug}.{kind}")
}

/// 一个模块的配置 id：`<config_type(m)>.<slug>.<kind>`。
pub fn config_id_for(m: &ToolchainModule, kind: &str) -> String {
    config_id_typed(config_type(m), &m.id, kind)
}

/// Durable config-id shape check used by Search Everywhere command targets:
/// `<type>.<slug>.<kind>` starts with one of [`RUN_CONFIG_TYPES`], carries no
/// path separator and is not a file name (`module.yaml`). Lets `run-kotlin` /
/// `test-kotlin` tell a config id apart from the gutter marker's file path.
pub fn looks_like_config_id(arg: &str) -> bool {
    let s = arg.trim();
    if s.is_empty() || s.contains('/') || s.contains('\\') || s.ends_with(".yaml") {
        return false;
    }
    RUN_CONFIG_TYPES
        .iter()
        .any(|ty| s.strip_prefix(ty).is_some_and(|rest| rest.starts_with('.')))
}

/// 构造一条配置：`subcommand` 起头的 args + `extra` 透传（计划二 Task 2 的
/// `-p <platform>` / `--compose-hot-reload` 等）。`kind` 同时决定 id 后缀与
/// 展示名。program 固定为裸 `kotlin`（`process:kotlin` 声明名）：宿主 run
/// 检测器要求动态配置的 `program` 与已 pin 的 `Capability::Process` 字符串
/// 精确相等，绝对路径 wrapper 会被宿主静默丢弃。
fn config_with(
    root: &str,
    m: &ToolchainModule,
    subcommand: &str,
    test: bool,
    kind: &str,
    extra: &[String],
) -> PluginExecutionConfiguration {
    let mut args = vec![subcommand.into(), "-m".into(), m.id.clone()];
    // Test configurations stream machine-readable TeamCity events to the
    // plugin's `test_results` export (`TestResults::parse`, restored from
    // P10); `framework = "plugin"` opts into that provider. Pretty output
    // remains the parser fallback when the flag is absent.
    if test {
        args.push("--format=teamcity".into());
    }
    args.extend(extra.iter().cloned());
    PluginExecutionConfiguration {
        launch: PluginLaunchConfiguration {
            config: PluginRunConfiguration {
                id: config_id_for(m, kind),
                name: format!("{} (Toolchain {})", m.id, kind.replace('.', " ")),
                program: crate::cli::KOTLIN_PROGRAM.into(),
                args,
                cwd: Some(cwd_for(root, m)),
                test,
                framework: if test { Some("plugin".into()) } else { None },
            },
            env: Vec::new(),
            debugger: None,
        },
        output_mode: OutputMode::Pipes,
    }
}

fn config(
    root: &str,
    m: &ToolchainModule,
    subcommand: &str,
    test: bool,
    _label: &str,
) -> PluginExecutionConfiguration {
    let kind = if test { "test" } else { "run" };
    config_with(root, m, subcommand, test, kind, &[])
}

/// [`config_id_typed`] 的便捷入口已并入 [`config_id_for`]：P9 起平台前缀
/// 取自模块 product（[`config_type`]），不再有全局 `kt.` 前缀。

/// compose 启用的纯文本判定（module.yaml 本体或 apply 模板链上的任一文件）。
/// 两种官方习语：`compose: enabled`（`settings:` 下的单行式）与
/// `compose:` 块内紧跟 `enabled: true`（dsm_mobile templates/ 模板实测形）。
fn text_compose_enabled(text: &str) -> bool {
    matches!(
        crate::completion::text_feature_state(text, "compose"),
        crate::completion::FeatureState::Enabled
    )
}

/// 解析 `apply:` 引用清单（Amper 模板机制）：块式
/// `apply:\n  - //templates/x.module-template.yaml` 与内联
/// `apply: [//a, //b]` 两种形态。无 `apply:` → 空。
pub(crate) fn apply_entries(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_list = false;
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix("apply:") {
            if let (Some(open), Some(close)) = (rest.find('['), rest.rfind(']')) {
                // 内联列表形态。
                out.extend(
                    rest[open + 1..close]
                        .split(',')
                        .map(|s| s.trim().trim_matches('"').to_string())
                        .filter(|s| !s.is_empty()),
                );
            } else if rest.trim().is_empty() {
                in_list = true;
            }
            continue;
        }
        if in_list {
            if let Some(item) = t.strip_prefix("- ") {
                let item = item.trim().trim_matches('"').to_string();
                if !item.is_empty() {
                    out.push(item);
                }
            } else {
                // 列表结束（进入下一个键）。
                in_list = false;
            }
        }
    }
    out
}

/// `//path` 相对项目根解析；其余条目相对当前文件所在目录解析。
pub(crate) fn resolve_apply_path(root: &str, dir: &str, entry: &str) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if let Some(rest) = entry.strip_prefix("//") {
        if rest.is_empty() {
            return String::new();
        }
        format!("{root}/{rest}")
    } else if dir.is_empty() {
        entry.to_string()
    } else {
        let dir = dir.trim_end_matches(['/', '\\']);
        format!("{dir}/{entry}")
    }
}

fn compose_via_chain(
    root: &str,
    dir: &str,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
    visited: &mut std::collections::HashSet<String>,
) -> bool {
    matches!(
        feature_state_via_chain(root, dir, text, "compose", read, visited),
        Some(true)
    )
}

/// 泛化的 feature（点路径，如 "kotlin.dataframe"）启用状态 apply 链判定。
/// 返回：Some(true/false) = 判定成立；None = 链上出现「无法判定」
/// （解析异常），调用方应保守降级。本体与全链都未提及 → Some(false)。
pub(crate) fn feature_state_via_chain(
    root: &str,
    dir: &str,
    text: &str,
    feature: &str,
    read: &dyn Fn(&str) -> Option<String>,
    visited: &mut std::collections::HashSet<String>,
) -> Option<bool> {
    use crate::completion::FeatureState;
    match crate::completion::text_feature_state(text, feature) {
        FeatureState::Enabled => return Some(true),
        // 本体显式 enabled: false = 覆盖模板，直接否定；块内缺省走 Absent 续查。
        FeatureState::Disabled => return Some(false),
        FeatureState::Unknown => return None,
        FeatureState::Absent => {}
    }
    let mut unknown = false;
    for entry in apply_entries(text) {
        let path = resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue; // 防环：已访问过的模板不再展开。
        }
        if let Some(t) = read(&path) {
            let pdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            match feature_state_via_chain(root, &pdir, &t, feature, read, visited) {
                Some(true) => return Some(true),
                None => unknown = true,
                Some(false) => {}
            }
        }
    }
    if unknown { None } else { Some(false) }
}

/// P8：判定模块是否启用 Compose——先看 module.yaml 本体，再沿 `apply:`
/// 引用的模板链（`//path` 相对 root 解析）逐级查找 compose 标记。防环
/// （visited 集合）；模板读失败按非 compose 处理。
pub fn module_compose_enabled(
    root: &str,
    dir: &str,
    module_yaml: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let mut visited = std::collections::HashSet::new();
    compose_via_chain(root, dir, module_yaml, read, &mut visited)
}

/// One runnable configuration request: its id kind suffix and extra args.
struct RunSpec {
    kind: String,
    extra: Vec<String>,
}

/// 一模块的 run 配置请求集（不含 test）。
/// - **库模块返回空**（2026-12-17 用户裁定：`kmp/lib`/`jvm/lib`/`<x>/lib`
///   不能运行，不产任何 run 类配置——CLI 接受 ≠ IDE 提供入口，对齐官方
///   producer 库模块排除 Run；test 不受影响，库可测试）。
/// - 其余模块产纯 `run -m <id>`（可运行平台由 CLI 判定）。
/// - compose 启用时追加 hot-reload：`jvm/app` 无需 `-p`（product 即 jvm）。
/// - 不产 `run.<platform>` 平台专用条目（`-p` 仅多 main 时由 CLI 需要，
///   默认自动判定）。
fn run_specs_for(m: &ToolchainModule, compose: bool) -> Vec<RunSpec> {
    if is_library_product(m) {
        return Vec::new();
    }
    let mut specs = vec![RunSpec {
        kind: "run".into(),
        extra: Vec::new(),
    }];
    match m.product.as_ref() {
        Some(ProductKind::JvmApp) if compose => {
            specs.push(RunSpec {
                kind: "hot-reload".into(),
                extra: vec!["--compose-hot-reload".into()],
            });
        }
        _ => {}
    }
    specs
}

fn cwd_for(root: &str, m: &ToolchainModule) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if m.path.is_empty() {
        // Single-module project: module.yaml sits at the repo root itself.
        root.to_string()
    } else {
        format!("{root}/{}", m.path.replace('\\', "/"))
    }
}

/// Builds the run/test configurations of a Kotlin Toolchain project.
///
/// `read` is an injected file reader (`None` = file missing/unreadable) so
/// this stays a pure function: wasm callers pass a host fs wrapper, tests an
/// in-memory map. A root without project.yaml/module.yaml yields an empty list.
pub fn configurations_for(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<PluginExecutionConfiguration> {
    let project = read_project(root, read);
    let mut configs = Vec::new();
    for m in &project.modules {
        configs.push(config(root, m, "test", true, "test"));
        // P8：compose 判定跟随 apply 模板链（读失败按非 compose），再发
        // 全模块 plain run +（compose 时）hot-reload。
        let dir = if m.path.is_empty() {
            root.trim_end_matches(['/', '\\']).to_string()
        } else {
            format!("{root}/{}", m.path.replace('\\', "/"))
        };
        let compose = read(&format!("{dir}/module.yaml"))
            .map(|yaml| module_compose_enabled(root, &dir, &yaml, read))
            .unwrap_or(false);
        for spec in run_specs_for(m, compose) {
            configs.push(config_with(root, m, "run", false, &spec.kind, &spec.extra));
        }
    }
    if configs.len() > MAX_CONFIGS {
        // Keep every `test` configuration first, then fill the remaining
        // budget with `run` configurations: truncation must never drop a
        // test entry in favour of a run entry.
        let mut kept: Vec<_> = configs
            .iter()
            .filter(|c| c.launch.config.test)
            .cloned()
            .collect();
        kept.truncate(MAX_CONFIGS);
        let run_budget = MAX_CONFIGS - kept.len();
        kept.extend(
            configs
                .iter()
                .filter(|c| !c.launch.config.test)
                .take(run_budget)
                .cloned(),
        );
        let message = format!(
            "kotlin-toolchain: {} run/test configurations exceeds the {} limit; truncating (tests kept first)",
            configs.len(),
            MAX_CONFIGS
        );
        host::log(LogLevel::Warn, &message);
        configs = kept;
    }
    configs
}

/// Task 14：从 `path`（文件）向上找最近的 `module.yaml`，返回
/// `(module id, 配置 id)`。`test=true` → `<type>.<slug>.test`；`test=false`
/// → `<type>.<slug>.run`（type 见 [`config_type`]）。P8：每个模块都有
/// plain run 配置，两种 kind 均直接返回 id（start_run 失败由调用方提示）。
/// slug/前缀规则见 [`config_id_typed`]。不在任何模块内 → `None`。
///
/// 向上搜索不会越过项目根（`root` 之外不认），路径分隔符 `/`、`\` 均可。
pub fn config_id_for_file(
    root: &str,
    path: &str,
    read: &dyn Fn(&str) -> Option<String>,
    test: bool,
) -> Option<(String, String)> {
    let norm = |p: &str| p.replace('\\', "/");
    let root = norm(root).trim_end_matches('/').to_string();
    let path = norm(path);
    let root_prefix = if root.is_empty() {
        String::new()
    } else {
        format!("{root}/")
    };
    if !root_prefix.is_empty() && !path.starts_with(&root_prefix) {
        return None;
    }
    let mut dir = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    loop {
        if let Some(text) = read(&format!("{dir}/module.yaml")) {
            // 模块必须仍在项目根内（单模块项目 dir == root 也算）。
            if root_prefix.is_empty() || dir == root || dir.starts_with(&root_prefix) {
                if let Ok(m) = parse_module_yaml(&text, &format!("{dir}/module.yaml")) {
                    let kind = if test { "test" } else { "run" };
                    return Some((m.id.clone(), config_id_for(&m, kind)));
                }
                return None;
            }
            return None;
        }
        if dir == root || dir.is_empty() {
            return None;
        }
        dir = std::path::Path::new(&dir)
            .parent()?
            .to_string_lossy()
            .replace('\\', "/");
    }
}

// ---- P2 run entry points: Run Anything + module.yaml gutter markers ----

/// One Run Anything entry (P2 run entry points). `label`/`detail`/`line`
/// mirror [`openidea_plugin::RunAnythingItem`]; the plain triple keeps this
/// function pure and directly testable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunAnythingEntry {
    pub label: String,
    pub detail: Option<String>,
    pub line: String,
}

/// The Run Anything line prefix (official `AmperRunAnythingProvider`
/// help command `kotlin`, aliases `./kotlin` / `./kotlin.bat` /
/// `kotlin.bat` — the OpenIDEA host takes a single prefix, so `kotlin`
/// it is; declared in plugin.toml `[[contributes.runAnything]]`).
pub const RUN_ANYTHING_PREFIX: &str = "kotlin";

/// Host cap: Run Anything keeps the first 100 entries.
const RUN_ANYTHING_MAX: usize = 100;

/// Run Anything suggestions for a project: every exported run/test
/// configuration as a `kotlin <args>` command line (`--format=teamcity`
/// hidden — a provider detail, not user intent). `text` is the field text,
/// which starts with [`RUN_ANYTHING_PREFIX`] or is the start of it; entries
/// whose line or label does not extend the typed text are filtered out.
/// Pure over the injected `read` so tests run on in-memory files.
pub fn run_anything_items(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
    text: &str,
) -> Vec<RunAnythingEntry> {
    let typed = text.trim();
    // The host sends `text` starting with the prefix — or the start of it
    // (mid-word typing, e.g. `kot`): everything matches until the typed text
    // extends past the full prefix.
    let extends_prefix =
        typed.len() >= RUN_ANYTHING_PREFIX.len() && typed.starts_with(RUN_ANYTHING_PREFIX);
    let rest = if extends_prefix {
        typed[RUN_ANYTHING_PREFIX.len()..].trim()
    } else {
        ""
    };
    configurations_for(root, read)
        .into_iter()
        .filter_map(|c| {
            let cfg = &c.launch.config;
            let args: Vec<&str> = cfg
                .args
                .iter()
                .map(String::as_str)
                .filter(|a| *a != "--format=teamcity")
                .collect();
            if args.is_empty() {
                return None;
            }
            let label = args.join(" ");
            let line = format!("{RUN_ANYTHING_PREFIX} {label}");
            (rest.is_empty() || typed.starts_with(&line) || label.starts_with(rest)).then(|| {
                RunAnythingEntry {
                    label,
                    detail: Some(cfg.name.clone()),
                    line,
                }
            })
        })
        .take(RUN_ANYTHING_MAX)
        .collect()
}

/// Parses a Run Anything line (`kotlin run -m app`) into
/// `(module id, config kind)`. Only lines this plugin can claim: the first
/// word is [`RUN_ANYTHING_PREFIX`] and the subcommand maps to an exported
/// configuration kind (`test`, `run`, `run --compose-hot-reload` →
/// `hot-reload`). Anything else → `None` (the caller leaves the line to the
/// IDE's other entries and finally the shell).
pub fn parse_run_anything_line(line: &str) -> Option<(String, &'static str)> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.first() != Some(&RUN_ANYTHING_PREFIX) {
        return None;
    }
    let kind = match tokens.get(1).copied() {
        Some("test") => "test",
        Some("run") if tokens.contains(&"--compose-hot-reload") => "hot-reload",
        Some("run") => "run",
        _ => return None,
    };
    let i = tokens.iter().position(|t| *t == "-m")?;
    let module = tokens.get(i + 1)?;
    Some((module.to_string(), kind))
}

/// One gutter run entry: the 0-based line and whether it starts the module's
/// test configuration (as opposed to its run configuration).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GutterMarker {
    pub line: u32,
    pub test: bool,
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Gutter run/test entry lines of a parsed `module.yaml`:
/// - the `product:` key line and (mapping form) its nested `type:` line get
///   the module's **run** entry — only when the module is runnable
///   ([`is_library_product`] is false; 2026-12-17 ruling, libraries are not
///   runnable);
/// - every top-level `test-settings:` line, including per-target forms
///   like `test-settings@jvm:`, gets the module's **test** entry.
///
/// Computed from the already-in-memory document text: zero host reads, so
/// the language-features 500 ms budget is spent on parsing only.
pub fn gutter_markers(m: &ToolchainModule, text: &str) -> Vec<GutterMarker> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<GutterMarker> = Vec::new();
    if let Some(span) = m.product_span {
        let pl = span.line as usize;
        if !is_library_product(m) {
            out.push(GutterMarker {
                line: pl as u32,
                test: false,
            });
        }
        // Mapping form: the `type:` element line inside the product block
        // (deeper indent, before the block closes).
        let prod_indent = indent_of(lines.get(pl).copied().unwrap_or(""));
        for (i, l) in lines.iter().enumerate().skip(pl + 1) {
            if l.trim().is_empty() || l.trim_start().starts_with('#') {
                continue;
            }
            let ind = indent_of(l);
            if ind <= prod_indent {
                break;
            }
            if l.trim_start().starts_with("type:") {
                out.push(GutterMarker {
                    line: i as u32,
                    test: false,
                });
                break;
            }
        }
    }
    for (i, l) in lines.iter().enumerate() {
        let t = l.trim_start();
        let Some(rest) = t.strip_prefix("test-settings") else {
            continue;
        };
        // `test-settings:` or `test-settings@jvm:`; not a longer key
        // that merely starts with the same letters.
        if rest.starts_with(':') || (rest.starts_with('@') && rest.contains(':')) {
            out.push(GutterMarker {
                line: i as u32,
                test: true,
            });
        }
    }
    out.sort_by_key(|g| g.line);
    out.dedup_by_key(|g| g.line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    // ---- Task 14: config_id_for_file ----

    fn mem_files(files: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let files: Vec<(String, String)> = files
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect();
        move |path: &str| {
            let norm = path.replace('\\', "/");
            files
                .iter()
                .find(|(p, _)| norm.ends_with(p))
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn kt_file_in_app_module_maps_to_test_config() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) =
            config_id_for_file("/proj", "/proj/app/src/Main.kt", &read, true).unwrap();
        assert_eq!(module, "app");
        assert_eq!(id, "kt-jvm.app.test");
    }

    #[test]
    fn yaml_selected_path_also_resolves_to_its_module() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) =
            config_id_for_file("/proj", "/proj/app/module.yaml", &read, true).unwrap();
        assert_eq!(module, "app");
        assert_eq!(id, "kt-jvm.app.test");
    }

    #[test]
    fn run_config_id_only_for_requested_kind() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //lib\n"),
            ("lib/module.yaml", "product: jvm/library\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/lib/src/L.kt", &read, false).unwrap();
        assert_eq!(module, "lib");
        assert_eq!(id, "kt-kotlin.lib.run");
    }

    #[test]
    fn nearest_module_yaml_wins() {
        // app/src/inner/module.yaml 比 app/module.yaml 更近。
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
            ("app/src/inner/module.yaml", "product: jvm/library\n"),
        ]);
        let (module, id) =
            config_id_for_file("/proj", "/proj/app/src/inner/A.kt", &read, true).unwrap();
        assert_eq!(module, "inner");
        assert_eq!(id, "kt-kotlin.inner.test");
    }

    #[test]
    fn file_outside_project_root_is_none() {
        let read = mem_files(&[("project.yaml", "modules:\n  - //app\n")]);
        assert!(config_id_for_file("/proj", "/other/src/Main.kt", &read, true).is_none());
    }

    #[test]
    fn file_in_root_without_any_module_yaml_is_none() {
        let read = mem_files(&[("project.yaml", "modules:\n  - //app\n")]);
        assert!(config_id_for_file("/proj", "/proj/README.md", &read, true).is_none());
        // 根目录自身的 module.yaml（单模块项目）能命中。
        let read = mem_files(&[("solo/module.yaml", "product: jvm/app\n")]);
        let (module, id) = config_id_for_file("/solo", "/solo/src/Main.kt", &read, true).unwrap();
        assert_eq!(module, "solo");
        assert_eq!(id, "kt-jvm.solo.test");
    }

    #[test]
    fn invalid_module_yaml_is_none_not_panic() {
        let read = mem_files(&[("solo/module.yaml", "product: [unclosed\n")]);
        assert!(config_id_for_file("/solo", "/solo/src/Main.kt", &read, true).is_none());
    }

    #[test]
    fn windows_separators_are_accepted() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, _) =
            config_id_for_file("C:\\proj", "C:\\proj\\app\\src\\Main.kt", &read, true).unwrap();
        assert_eq!(module, "app");
    }

    // ---- Task 15: 配置 id 合规（宿主 validate_item_id: [a-z0-9][a-z0-9._-]* ≤64）----

    #[test]
    fn config_ids_pass_host_item_id_rules() {
        let ok = |id: &str| {
            let mut cs = id.chars();
            cs.next()
                .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && cs.all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.')
                })
                && id.len() <= 64
        };
        let read = mem_two_modules();
        for c in configurations_for("proj", &read) {
            let id = c.launch.config.id;
            assert!(ok(&id), "id {id} 违反宿主 validate_item_id 规则");
        }
    }

    #[test]
    fn illegal_module_names_are_slugified() {
        assert_eq!(
            config_id_typed("kt-jvm", "My Module:1", "test"),
            "kt-jvm.my-module-1.test"
        );
        assert_eq!(config_id_typed("kt-jvm", "APP", "run"), "kt-jvm.app.run");
        assert_eq!(config_id_typed("kt-jvm", "app", "test"), "kt-jvm.app.test");
        // 首字符非 [a-z0-9] 时补前缀保证合规。
        let fixed = config_id_typed("kt-jvm", "_hidden", "test");
        assert!(
            fixed.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()),
            "{fixed}"
        );
        // 截断保 ≤64。
        let long = "m".repeat(80);
        assert!(config_id_typed("kt-jvm", &long, "test").len() <= 64);
    }

    #[test]
    fn config_id_for_file_uses_same_compliant_ids() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //My App\n"),
            ("My App/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) =
            config_id_for_file("/proj", "/proj/My App/src/Main.kt", &read, true).unwrap();
        assert_eq!(module, "My App");
        assert_eq!(id, "kt-jvm.my-app.test");
    }

    /// Two modules (one jvm/app, one lib) + a no-product module.
    fn mem_two_modules() -> impl Fn(&str) -> Option<String> {
        let project = "modules: [app, lib, noprod]\n";
        let app = "product: jvm/app\n";
        let lib = "product: {type: kmp/lib, platforms: [jvm]}\n";
        let noprod = "product: jvm/lib\n";
        move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("proj/project.yaml") {
                Some(project.to_string())
            } else if norm.ends_with("proj/app/module.yaml") {
                Some(app.to_string())
            } else if norm.ends_with("proj/lib/module.yaml") {
                Some(lib.to_string())
            } else if norm.ends_with("proj/noprod/module.yaml") {
                Some(noprod.to_string())
            } else {
                None
            }
        }
    }

    /// mem_two_modules + project-root wrapper scripts (stable 0.15.0 pins).
    fn mem_two_modules_with_wrapper() -> impl Fn(&str) -> Option<String> {
        let inner = mem_two_modules();
        move |p: &str| {
            let norm = p.replace('\\', "/");
            if norm.ends_with("kotlin.bat") {
                return Some("@echo off\r\nset kotlin_cli_version=0.15.0\r\n".to_string());
            }
            if norm.ends_with("/kotlin") {
                return Some("#!/bin/sh\nkotlin_cli_version=0.15.0\n".to_string());
            }
            inner(p)
        }
    }

    #[test]
    fn wrapper_scripts_keep_the_bare_kotlin_run_program() {
        // Host exact-match pin constraint: the run detector only accepts a
        // dynamic configuration whose `program` string exactly equals a
        // pinned `Capability::Process`; the manifest declares only
        // `process:kotlin`, so a wrapper absolute path is silently dropped.
        // Even with wrapper scripts present at the project root, POSIX and
        // Windows roots both keep the bare `kotlin` program (0.1.2 behavior).
        let read = mem_two_modules_with_wrapper();
        for root in ["proj", "C:/proj"] {
            let configs = configurations_for(root, &read);
            assert!(!configs.is_empty(), "{root}: expected exported configs");
            assert!(
                configs.iter().all(|c| c.launch.config.program == "kotlin"),
                "{root}: every run/test config must export bare kotlin"
            );
        }
        // Without wrapper scripts the program is still bare `kotlin`.
        let read = mem_two_modules();
        let configs = configurations_for("proj", &read);
        assert_eq!(configs[0].launch.config.program, "kotlin");
    }

    #[test]
    fn libraries_get_tests_but_no_run_config() {
        // 2026-12-17 用户裁定：库模块（kmp/lib、jvm/lib）不能运行，不出现在
        // run conf 中（CLI 接受 ≠ IDE 提供入口，对齐官方 producer）；test
        // 保留——库可测试。
        let read = mem_two_modules();
        let configs = configurations_for("proj", &read);
        assert_eq!(
            configs.len(),
            4,
            "app: test+run；lib(kmp/lib) 与 noprod(jvm/lib)：仅 test"
        );
        let test_app = &configs[0].launch.config;
        assert_eq!(test_app.id, "kt-jvm.app.test");
        assert_eq!(test_app.name, "app (Toolchain test)");
        assert_eq!(test_app.program, "kotlin");
        assert_eq!(
            test_app.args,
            vec![
                "test".to_string(),
                "-m".to_string(),
                "app".to_string(),
                "--format=teamcity".to_string()
            ]
        );
        assert!(test_app.test, "test configuration must set test: true");
        // The restored `test_results` export consumes teamcity output.
        assert_eq!(test_app.framework.as_deref(), Some("plugin"));
        assert_eq!(test_app.cwd.as_deref(), Some("proj/app"));

        let run_app = &configs[1].launch.config;
        assert_eq!(run_app.id, "kt-jvm.app.run");
        assert_eq!(run_app.name, "app (Toolchain run)");
        assert_eq!(
            run_app.args,
            vec!["run".to_string(), "-m".to_string(), "app".to_string()]
        );
        assert!(!run_app.test, "run configuration must set test: false");
        assert_eq!(run_app.cwd.as_deref(), Some("proj/app"));

        // 两个库模块只各得一条 test，且全表无任何指向它们的 run。
        assert_eq!(configs[2].launch.config.id, "kt-kotlin.lib.test");
        assert_eq!(configs[2].output_mode, OutputMode::Pipes);
        assert!(configs[2].launch.config.test);
        assert_eq!(configs[3].launch.config.id, "kt-kotlin.noprod.test");
        assert!(configs[3].launch.config.test);
        assert!(
            !configs
                .iter()
                .any(|c| c.launch.config.id.ends_with(".lib.run")),
            "library modules must never get a run config"
        );
    }

    #[test]
    fn single_module_project_uses_repo_root_cwd() {
        // Known deferred minor: model reports an empty path for a single-module
        // project; the configuration's cwd falls back to the repository root.
        let module = "product: jvm/app\n";
        let read = move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("solo/module.yaml") {
                Some(module.to_string())
            } else {
                None
            }
        };
        let configs = configurations_for("/repos/solo", &read);
        assert_eq!(
            configs.len(),
            2,
            "one test + one run for the jvm/app module"
        );
        assert_eq!(configs[0].launch.config.cwd.as_deref(), Some("/repos/solo"));
        assert_eq!(configs[0].launch.config.id, "kt-jvm.solo.test");
    }

    #[test]
    fn root_without_project_files_is_empty() {
        let read = |_path: &str| -> Option<String> { None };
        assert!(configurations_for("/nowhere", &read).is_empty());
    }

    // ---- 计划二 Task 2（P2③+P4②③④）：run 目标扩充 ----

    /// One module with the given module.yaml text at `proj/<id>/`.
    fn mem_one_module(id: &str, text: &str) -> impl Fn(&str) -> Option<String> {
        let id = id.to_string();
        let text = text.to_string();
        move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("proj/project.yaml") {
                Some(format!("modules: [{id}]\n", id = id))
            } else if norm.ends_with(&format!("proj/{id}/module.yaml")) {
                Some(text.clone())
            } else {
                None
            }
        }
    }

    /// All non-test configuration ids of a project, in emission order.
    fn run_specs(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<(String, Vec<String>)> {
        configurations_for(root, read)
            .into_iter()
            .filter(|c| !c.launch.config.test)
            .map(|c| (c.launch.config.id, c.launch.config.args))
            .collect()
    }

    #[test]
    fn app_product_types_emit_plain_run_with_platform_type_prefix() {
        // P8 裁定（2026-12-17）：非库模块一律产纯 `run -m <id>`，不再产 `-p`
        // 平台条目（库模块已被 run_specs_for 整体排除，见库模块专项测试）。
        // P9：id 前缀按 product 映射到平台类型（图标与表单归属）。
        let cases: [(&str, &str); 7] = [
            ("android/app", "kt-android"),
            ("ios/app", "kt-ios"),
            ("macos/app", "kt-macos"),
            ("linux/app", "kt-linux"),
            ("windows/app", "kt-windows"),
            ("wasm-js/app", "kt-wasm-js"),
            ("js/app", "kt-js"),
        ];
        for (ty, prefix) in cases {
            let text = format!("product: {ty}\n");
            let read = mem_one_module("mob", &text);
            let runs = run_specs("proj", &read);
            assert_eq!(runs.len(), 1, "{ty} must emit exactly one run config");
            assert_eq!(
                runs[0].0,
                format!("{prefix}.mob.run"),
                "{ty} id must carry its platform type"
            );
            assert_eq!(
                runs[0].1,
                vec!["run", "-m", "mob"],
                "{ty} args must not embed -p"
            );
        }
    }

    #[test]
    fn unknown_product_type_still_gets_plain_run() {
        let read = mem_one_module("web", "product: web/app\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 1, "non-library module gets a plain run config");
        assert_eq!(runs[0].0, "kt-kotlin.web.run");
        assert_eq!(runs[0].1, vec!["run", "-m", "web"]);
    }

    #[test]
    fn kmp_library_gets_tests_but_no_run_config() {
        // 2026-12-17 裁定：kmp/lib 是库模块，不能运行 → 不产任何 run 类配置
        // （含 hot-reload）；test 保留。
        let read = mem_one_module(
            "lib",
            "product: {type: kmp/lib, platforms: [android, iosArm64]}\n",
        );
        let configs = configurations_for("proj", &read);
        assert_eq!(configs.len(), 1, "test only — no run for kmp/lib");
        assert!(configs[0].launch.config.test);
        assert_eq!(configs[0].launch.config.id, "kt-kotlin.lib.test");
        assert!(!configs.iter().any(|c| !c.launch.config.test));
    }

    #[test]
    fn jvm_and_unknown_lib_products_get_no_run_config() {
        // `jvm/lib`（JvmLib）与任意 `<x>/lib`（Other，如 web/lib）同为库模块。
        for ty in ["jvm/lib", "web/lib"] {
            let text = format!("product: {ty}\n");
            let read = mem_one_module("dep", &text);
            let configs = configurations_for("proj", &read);
            assert_eq!(configs.len(), 1, "{ty}: test only");
            assert!(configs[0].launch.config.test, "{ty}");
            assert_eq!(configs[0].launch.config.id, "kt-kotlin.dep.test", "{ty}");
        }
    }

    #[test]
    fn compose_hot_reload_config_for_jvm_app() {
        // 官方文档习语：settings 下 `compose: enabled`。
        let read = mem_one_module("app", "product: jvm/app\nsettings:\n  compose: enabled\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 2, "plain run + hot-reload");
        assert_eq!(runs[0].0, "kt-jvm.app.run");
        assert_eq!(runs[1].0, "kt-jvm.app.hot-reload");
        assert_eq!(runs[1].1, vec!["run", "-m", "app", "--compose-hot-reload"]);
    }

    #[test]
    fn compose_kmp_library_excluded_from_run_and_hot_reload() {
        // CLI --help：hot reload 技术上适用有 JVM 平台的库，但 IDE 入口按
        // 官方 producer 排除库模块（2026-12-17 裁定：CLI 接受 ≠ IDE 提供
        // 入口）——kmp/lib + jvm + compose 只产 test。
        let read = mem_one_module(
            "cmp",
            "product: {type: kmp/lib, platforms: [android, jvm]}\nsettings:\n  compose: enabled\n",
        );
        let configs = configurations_for("proj", &read);
        assert_eq!(configs.len(), 1, "test only — library excluded from run");
        assert!(configs[0].launch.config.test);
        assert_eq!(configs[0].launch.config.id, "kt-kotlin.cmp.test");
    }

    #[test]
    fn non_compose_modules_get_no_hot_reload_config() {
        let read = mem_one_module("app", "product: jvm/app\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 1, "plain run only");
        assert!(!runs.iter().any(|(id, _)| id.ends_with("hot-reload")));
    }

    #[test]
    fn run_config_ids_stay_unique_within_a_module() {
        // compose jvm/app 产 run + hot-reload；id 不得冲突。
        let read = mem_one_module("app", "product: jvm/app\nsettings:\n  compose: enabled\n");
        let ids: Vec<_> = run_specs("proj", &read)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len(), "duplicate ids: {ids:?}");
    }

    #[test]
    fn ktor_spring_modules_are_served_by_the_generic_jvm_app_run() {
        // Ktor/Spring 模板模块声明 product: jvm/app → 通用 run 已覆盖（Task 2③）。
        let read = mem_one_module(
            "server",
            "product: jvm/app\ndependencies:\n  - $catalog.ktor\n",
        );
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "kt-jvm.server.run");
        assert_eq!(runs[0].1, vec!["run", "-m", "server"]);
    }

    // ---- P8：compose 判定跟随 apply 模板链 ----

    /// A project where `app/module.yaml` pulls in the given template files.
    fn mem_module_with_templates(
        module_text: &str,
        templates: &[(&str, &str)],
    ) -> impl Fn(&str) -> Option<String> {
        let module_text = module_text.to_string();
        let templates: Vec<(String, String)> = templates
            .iter()
            .map(|(p, t)| (p.to_string(), t.to_string()))
            .collect();
        move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("proj/project.yaml") {
                Some("modules: [app]\n".to_string())
            } else if norm.ends_with("proj/app/module.yaml") {
                Some(module_text.clone())
            } else {
                templates
                    .iter()
                    .find(|(p, _)| norm.ends_with(p))
                    .map(|(_, t)| t.clone())
            }
        }
    }

    #[test]
    fn compose_dep_only_in_apply_template_yields_hot_reload() {
        // 模板经 `apply:` 引入（`//path` 相对 root 解析），compose enabled
        // 只出现在模板内容里：jvm/app 模块仍须发 hot-reload。
        let read = mem_module_with_templates(
            "product: jvm/app\napply:\n  - //templates/compose.module-template.yaml\n",
            &[(
                "proj/templates/compose.module-template.yaml",
                "settings:\n  compose:\n    enabled: true\n",
            )],
        );
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 2, "plain run + hot-reload");
        assert_eq!(runs[0].0, "kt-jvm.app.run");
        assert_eq!(runs[1].0, "kt-jvm.app.hot-reload");
        assert_eq!(runs[1].1, vec!["run", "-m", "app", "--compose-hot-reload"]);
    }

    #[test]
    fn compose_kmp_library_via_template_excluded_from_run() {
        // dsm_mobile shared 形态：kmp/lib + jvm 平台，compose 依赖经 apply
        // 模板引入 → 库模块整体排除 run/hot-reload（compose 判定链路仍被
        // 执行，只是结果不产出 run 类配置），仅 test。
        let read = mem_module_with_templates(
            "product: {type: kmp/lib, platforms: [android, jvm]}\napply:\n  - //templates/compose.module-template.yaml\n",
            &[(
                "proj/templates/compose.module-template.yaml",
                "settings:\n  compose:\n    enabled: true\n",
            )],
        );
        let configs = configurations_for("proj", &read);
        assert_eq!(configs.len(), 1, "test only — library excluded from run");
        assert!(configs[0].launch.config.test);
        assert_eq!(configs[0].launch.config.id, "kt-kotlin.app.test");
    }

    #[test]
    fn apply_chain_is_followed_through_nested_templates() {
        // 模板自身再 apply 下一级模板：compose 标记在最深层也能命中。
        let read = mem_module_with_templates(
            "product: jvm/app\napply:\n  - //templates/a.module-template.yaml\n",
            &[
                (
                    "proj/templates/a.module-template.yaml",
                    "apply:\n  - //templates/b.module-template.yaml\n",
                ),
                (
                    "proj/templates/b.module-template.yaml",
                    "settings:\n  compose:\n    enabled: true\n",
                ),
            ],
        );
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 2, "compose found through nested apply chain");
        assert_eq!(runs[1].0, "kt-jvm.app.hot-reload");
    }

    #[test]
    fn apply_cycle_and_missing_template_are_non_compose() {
        // 环（a→b→a）与读失败的模板都不得 panic 或死循环：按非 compose。
        let read = mem_module_with_templates(
            "product: jvm/app\napply:\n  - //templates/a.module-template.yaml\n  - //templates/missing.yaml\n",
            &[
                (
                    "proj/templates/a.module-template.yaml",
                    "apply:\n  - //templates/b.module-template.yaml\n",
                ),
                (
                    "proj/templates/b.module-template.yaml",
                    "apply:\n  - //templates/a.module-template.yaml\n",
                ),
            ],
        );
        let runs = run_specs("proj", &read);
        assert_eq!(
            runs.len(),
            1,
            "cycle + unreadable template → plain run only"
        );
        assert_eq!(runs[0].0, "kt-jvm.app.run");
    }

    #[test]
    fn extended_config_ids_stay_under_host_limit() {
        // 最长类型前缀 + 长 slug + 最长 kind（hot-reload）仍 ≤64 且合规。
        let long = "m".repeat(80);
        let id = crate::runconfigs::config_id_typed("kt-windows", &long, "hot-reload");
        assert!(id.len() <= 64, "{id}");
        assert!(id.starts_with("kt-windows.m"));
        assert!(id.ends_with(".hot-reload"));
    }

    #[test]
    fn over_900_configs_are_truncated_with_a_log() {
        let host = MockHost::install();
        // 901 jvm/app modules would produce 1802 configurations.
        let mut project = "modules:\n".to_string();
        let mut files: Vec<(String, String)> = Vec::new();
        for i in 0..901 {
            project.push_str(&format!("  - m{i}\n"));
            files.push((
                format!("big/m{i}/module.yaml"),
                "product: jvm/app\n".to_string(),
            ));
        }
        let files = std::rc::Rc::new(files);
        let read = move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("big/project.yaml") {
                return Some(project.clone());
            }
            files
                .iter()
                .find(|(p, _)| norm.ends_with(p))
                .map(|(_, v)| v.clone())
        };
        let configs = configurations_for("big", &read);
        assert_eq!(
            configs.len(),
            MAX_CONFIGS,
            "must truncate to 900, not panic"
        );
        // 901 jvm/app modules × (test+run) = 1802: all 900 slots go to the
        // test configurations, so no run entry survives truncation.
        let run_configs = configs.iter().filter(|c| !c.launch.config.test).count();
        assert_eq!(run_configs, 0, "truncation must keep tests before runs");
        assert!(
            configs.iter().all(|c| c.launch.config.test),
            "every kept entry must be a test configuration"
        );
        assert!(
            host.logs()
                .iter()
                .any(|(level, msg)| *level == LogLevel::Warn && msg.contains("truncating")),
            "truncation must be logged"
        );
    }

    // ---- P9：平台类型映射 + plugin.toml runConfigTypes 一致性 ----

    #[test]
    fn product_types_map_to_run_config_type_prefixes() {
        let cases: [(&str, &str); 11] = [
            ("product: jvm/app\n", "kt-jvm"),
            ("product: android/app\n", "kt-android"),
            ("product: ios/app\n", "kt-ios"),
            ("product: macos/app\n", "kt-macos"),
            ("product: linux/app\n", "kt-linux"),
            ("product: windows/app\n", "kt-windows"),
            ("product: wasm-js/app\n", "kt-wasm-js"),
            ("product: js/app\n", "kt-js"),
            ("product: jvm/lib\n", "kt-kotlin"),
            ("product: kmp/lib\n", "kt-kotlin"),
            ("product: web/app\n", "kt-kotlin"),
        ];
        for (text, ty) in cases {
            let m = crate::model::parse_module_yaml(text, "m/module.yaml")
                .expect("module.yaml must parse");
            assert_eq!(config_type(&m), ty, "{text:?}");
        }
        // 无 product 的模块：通用类型（可运行平台交由 CLI 判定）。
        let bare = ToolchainModule {
            id: "m".into(),
            path: String::new(),
            product: None,
            platforms: None,
            product_span: None,
        };
        assert_eq!(config_type(&bare), "kt-kotlin");
    }

    /// P9：plugin.toml 的 `[[contributes.runConfigTypes]]` 声明必须与本模块
    /// 的类型前缀一一对应：id == matchConfigPrefix（宿主把导出 id 拼到
    /// `plugin:<pluginId>:` 之后，前端按该前缀归属类型）、数量一致、前缀
    /// 两两互不为前缀、id 过宿主 validate_item_id。字节级来源：
    /// include_str! 直读仓库根 plugin.toml。
    #[test]
    fn plugin_toml_run_config_types_match_runconfigs_prefixes() {
        let toml = include_str!("../plugin.toml");
        let mut decls: Vec<(String, Option<String>)> = Vec::new();
        let mut in_block = false;
        let mut id = String::new();
        let mut prefix: Option<String> = None;
        for line in toml.lines() {
            if line.starts_with("[[contributes.runConfigTypes]]") {
                if in_block {
                    decls.push((std::mem::take(&mut id), prefix.take()));
                }
                in_block = true;
                continue;
            }
            if !in_block {
                continue;
            }
            if line.starts_with("[[") {
                decls.push((std::mem::take(&mut id), prefix.take()));
                in_block = false;
                continue;
            }
            let t = line.trim_start();
            if let Some(v) = t.strip_prefix("id = \"") {
                id = v.trim_end_matches('"').to_string();
            } else if let Some(v) = t.strip_prefix("matchConfigPrefix = \"") {
                prefix = Some(v.trim_end_matches('"').to_string());
            }
        }
        if in_block {
            decls.push((std::mem::take(&mut id), prefix.take()));
        }
        let mut ids: Vec<&str> = decls.iter().map(|(i, _)| i.as_str()).collect();
        ids.sort_unstable();
        let mut expected: Vec<&str> = RUN_CONFIG_TYPES.to_vec();
        expected.sort_unstable();
        assert_eq!(
            ids, expected,
            "plugin.toml runConfigTypes must mirror RUN_CONFIG_TYPES"
        );
        for (id, prefix) in &decls {
            assert_eq!(
                Some(id.as_str()),
                prefix.as_deref(),
                "decl {id}: matchConfigPrefix must equal id"
            );
        }
        for a in RUN_CONFIG_TYPES {
            for b in RUN_CONFIG_TYPES {
                if a != b {
                    assert!(!b.starts_with(a), "prefix {a} is a prefix of {b}");
                }
            }
        }
        for id in RUN_CONFIG_TYPES {
            let mut cs = id.chars();
            assert!(
                cs.next()
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                    && cs.all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || matches!(c, '-' | '_' | '.'))
                    && id.len() <= 64,
                "decl id {id} violates validate_item_id"
            );
        }
    }

    // ---- P2 run entry points: Run Anything + gutter markers ----

    #[test]
    fn run_anything_lists_all_configs_as_kotlin_lines() {
        let read = mem_two_modules();
        let items = run_anything_items("proj", &read, "kotlin");
        // app: test + run; lib + noprod: test only → 4 entries.
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].label, "test -m app");
        assert_eq!(items[0].line, "kotlin test -m app");
        assert_eq!(items[0].detail.as_deref(), Some("app (Toolchain test)"));
        assert_eq!(items[1].label, "run -m app");
        // `--format=teamcity` is a provider detail and stays out of the line.
        assert!(!items.iter().any(|i| i.line.contains("teamcity")));
        assert_eq!(items[2].label, "test -m lib");
        assert_eq!(items[3].label, "test -m noprod");
    }

    #[test]
    fn run_anything_filters_by_typed_text() {
        let read = mem_two_modules();
        // Mid-word typing ("kot"): host guarantees the text starts with (or is
        // the start of) the prefix — everything still matches.
        assert_eq!(run_anything_items("proj", &read, "kot").len(), 4);
        // Extending past the prefix narrows to matching lines.
        let items = run_anything_items("proj", &read, "kotlin run");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].line, "kotlin run -m app");
        // No match → empty (never invent entries).
        assert!(run_anything_items("proj", &read, "kotlin build").is_empty());
    }

    #[test]
    fn run_anything_entries_are_capped_at_100() {
        let host = MockHost::install();
        let mut project = "modules:\n".to_string();
        let mut files: Vec<(String, String)> = Vec::new();
        for i in 0..80 {
            project.push_str(&format!("  - m{i}\n"));
            files.push((
                format!("big/m{i}/module.yaml"),
                "product: jvm/app\n".to_string(),
            ));
        }
        let files = std::rc::Rc::new(files);
        let read = move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("big/project.yaml") {
                return Some(project.clone());
            }
            files
                .iter()
                .find(|(p, _)| norm.ends_with(p))
                .map(|(_, v)| v.clone())
        };
        // 80 modules × (test + run) = 160 > 100: the host keeps the first 100.
        let _ = host;
        assert_eq!(run_anything_items("big", &read, "kotlin").len(), 100);
    }

    #[test]
    fn run_anything_lines_parse_back_to_config_kinds() {
        assert_eq!(
            parse_run_anything_line("kotlin run -m app"),
            Some(("app".into(), "run"))
        );
        assert_eq!(
            parse_run_anything_line("kotlin test -m lib"),
            Some(("lib".into(), "test"))
        );
        assert_eq!(
            parse_run_anything_line("kotlin run -m app --compose-hot-reload"),
            Some(("app".into(), "hot-reload"))
        );
        // Not ours: other subcommands, missing -m, wrong program.
        assert!(parse_run_anything_line("kotlin build").is_none());
        assert!(parse_run_anything_line("kotlin run").is_none());
        assert!(parse_run_anything_line("make run -m app").is_none());
    }

    #[test]
    fn gutter_markers_cover_product_and_type_lines() {
        let text = "product:\n  type: jvm/app\n";
        let m = crate::model::parse_module_yaml(text, "app/module.yaml").unwrap();
        assert_eq!(
            gutter_markers(&m, text),
            vec![
                GutterMarker {
                    line: 0,
                    test: false
                },
                GutterMarker {
                    line: 1,
                    test: false
                },
            ]
        );
    }

    #[test]
    fn gutter_markers_scalar_product_line_only() {
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n";
        let m = crate::model::parse_module_yaml(text, "app/module.yaml").unwrap();
        assert_eq!(
            gutter_markers(&m, text),
            vec![GutterMarker {
                line: 0,
                test: false
            }]
        );
    }

    #[test]
    fn gutter_markers_test_settings_lines_are_test_entries() {
        let text = "product: jvm/app\ntest-settings:\n  jvm: {}\ntest-settings@android:\n";
        let m = crate::model::parse_module_yaml(text, "app/module.yaml").unwrap();
        assert_eq!(
            gutter_markers(&m, text),
            vec![
                GutterMarker {
                    line: 0,
                    test: false
                },
                GutterMarker {
                    line: 1,
                    test: true
                },
                GutterMarker {
                    line: 3,
                    test: true
                },
            ]
        );
    }

    #[test]
    fn gutter_markers_libraries_get_test_entries_only() {
        // 2026-12-17 ruling: libraries are not runnable → no run marker on the
        // product line; the test-settings entry stays.
        let text = "product: jvm/lib\ntest-settings:\n  jvm: {}\n";
        let m = crate::model::parse_module_yaml(text, "lib/module.yaml").unwrap();
        assert_eq!(
            gutter_markers(&m, text),
            vec![GutterMarker {
                line: 1,
                test: true
            }]
        );
    }

    #[test]
    fn gutter_markers_without_product_are_empty() {
        let text = "dependencies:\n  - //lib\n";
        let m = crate::model::parse_module_yaml(text, "m/module.yaml").unwrap();
        assert_eq!(gutter_markers(&m, text), vec![]);
    }

    #[test]
    fn plugin_toml_run_anything_prefix_matches_runconfigs() {
        let toml = include_str!("../plugin.toml");
        assert!(
            toml.contains("prefix = \"kotlin\""),
            "plugin.toml must declare the Run Anything prefix `kotlin`"
        );
        assert_eq!(RUN_ANYTHING_PREFIX, "kotlin");
    }
}
