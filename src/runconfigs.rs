//! Per-module run/test execution configurations (Task 5).
//!
//! Pure core over an injected `read` closure: every module gets a `kotlin test
//! -m <id>` configuration; modules whose product is `jvm/app` additionally get
//! a `kotlin run -m <id>` configuration. The list is capped at 900 entries
//! (the host keeps at most 1000 / 4 MiB) with a log when truncated.
//!
//! The export callback path must only read files: no window host API
//! (pick/input/notify) is ever touched here.

use crate::model::{parse_module_yaml, read_project, ProductKind, ToolchainModule};
use openidea_plugin::{host, LogLevel, OutputMode, PluginExecutionConfiguration, PluginLaunchConfiguration, PluginRunConfiguration};

/// Host-side safety cap: configurations are limited to 1000 / 4 MiB.
pub const MAX_CONFIGS: usize = 900;

/// Task 15：配置 id 合规化。宿主 `validate_item_id`（ide-extension/src/
/// manifest.rs:669-677）要求 `[a-z0-9][a-z0-9._-]*` 且 ≤64 字符，此前的
/// `kt:<module>:test` 含冒号与可能的大写会被整批拒绝。格式改为
/// `kt.<slug>.run|.test`：slug 为模块 id 小写、非 `[a-z0-9._-]` 字符替换
/// 为 `-`；首字符不是 `[a-z0-9]` 时补 `m-` 前缀；截断保总长 ≤64。
pub fn config_id(module: &str, test: bool) -> String {
    let kind = if test { "test" } else { "run" };
    let mut slug: String = module
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_') { c } else { '-' })
        .collect();
    if !slug.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        slug = format!("m-{slug}");
    }
    // "kt." + slug + "." + kind ≤ 64 → slug ≤ 64 - 4 - 5。
    slug.truncate(55);
    format!("kt.{slug}.{kind}")
}

/// 构造一条配置：`subcommand` 起头的 args + `extra` 透传（计划二 Task 2 的
/// `-p <platform>` / `--compose-hot-reload` 等）。`kind` 同时决定 id 后缀与
/// 展示名。
fn config_with(root: &str, m: &ToolchainModule, subcommand: &str, test: bool, kind: &str, extra: &[String]) -> PluginExecutionConfiguration {
    let mut args = vec![subcommand.into(), "-m".into(), m.id.clone()];
    args.extend(extra.iter().cloned());
    if test {
        args.push("--format=teamcity".into());
    }
    PluginExecutionConfiguration {
        launch: PluginLaunchConfiguration {
            config: PluginRunConfiguration {
                id: config_id_kind(&m.id, kind),
                name: format!("{} (Toolchain {})", m.id, kind.replace('.', " ")),
                program: crate::cli::KOTLIN_PROGRAM.into(),
                args,
                cwd: Some(cwd_for(root, m)),
                test,
                framework: Some("plugin".into()),
            },
            env: Vec::new(),
            debugger: None,
        },
        output_mode: OutputMode::Pipes,
    }
}

fn config(root: &str, m: &ToolchainModule, subcommand: &str, test: bool, label: &str) -> PluginExecutionConfiguration {
    let kind = if test { "test" } else { "run" };
    config_with(root, m, subcommand, test, kind, &[])
}

/// [`config_id`] 泛化到任意 kind（计划二 Task 2 的 per-platform run 与
/// hot-reload 配置）：`kt.<slug>.<kind>`，slug 截断保总长 ≤64。宿主
/// `validate_item_id` 允许 id 内出现 `.`，kind 可含平台段（如 `run.android`）。
pub fn config_id_kind(module: &str, kind: &str) -> String {
    let mut slug: String = module
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_') { c } else { '-' })
        .collect();
    if !slug.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        slug = format!("m-{slug}");
    }
    // "kt." + slug + "." + kind ≤ 64。
    let budget = 64usize.saturating_sub(3 + 1 + kind.len());
    slug.truncate(budget);
    format!("kt.{slug}.{kind}")
}

/// 计划二 Task 2：module.yaml 平台 token / product type → CLI `run -p` 值。
///
/// 事实源（本机 kotlin 0.14.1 实测，2026-12-16）：`-p` 只接受叶平台名，
/// family 名被拒——`invalid choice: ios. Did you mean one of iosSimulatorArm64,
/// iosArm64, iosX64?`；`invalid choice: desktop.`（无建议）。与 schema_data
/// `product.type` 枚举（android/app、ios/app、macos/app、linux/app、
/// windows/app、wasm-js/app、js/app）对齐，product type 直接给出该应用的
/// 典型宿主平台值。`jvm`/`jvm/app` 也映射（kmp 库的 compose hot-reload 用）。
pub fn cli_platform(token: &str) -> Option<&'static str> {
    match token {
        "android" | "android/app" => Some("android"),
        "jvm" | "jvm/app" => Some("jvm"),
        "iosArm64" | "iosSimulatorArm64" | "iosX64" | "ios/app" => Some("iosSimulatorArm64"),
        "wasmJs" | "wasm-js/app" => Some("wasmJs"),
        "js" | "js/app" => Some("js"),
        "macosArm64" | "macosX64" | "macos/app" => Some("macosArm64"),
        "linuxX64" | "linuxArm64" | "linux/app" => Some("linuxX64"),
        "mingwX64" | "windows/app" => Some("mingwX64"),
        _ => None,
    }
}

/// 官方文档习语：`settings:` 下 `compose: enabled` 行（整行去空白后精确
/// 等于）→ 该模块启用 Compose（compose hot-reload 的前提）。
pub fn module_compose_enabled(text: &str) -> bool {
    text.lines().any(|l| l.trim() == "compose: enabled")
}

/// One runnable configuration request: its id kind suffix and extra args.
struct RunSpec {
    kind: String,
    extra: Vec<String>,
}

/// 计划二 Task 2（P2③）：一模块的 run 配置请求集（不含 test）。
/// - `jvm/app`：通用 `run -m <id>`（Ktor/Spring 模板模块同为 jvm/app，由此
///   覆盖）；compose 启用时追加 hot-reload 配置。
/// - 其余 app 型 product（android/ios/macos/linux/windows/wasm-js/js）：按
///   [`cli_platform`] 映射产一条 `-p <platform>` 配置；无映射不产配置。
/// - `kmp/lib` 等库：不产 run；compose + jvm 平台时产 hot-reload（CLI
///   --help：hot reload 适用 desktop 应用与有 JVM 平台的库）。
fn run_specs_for(m: &ToolchainModule, module_yaml: Option<&str>) -> Vec<RunSpec> {
    let compose = module_yaml.is_some_and(module_compose_enabled);
    let has_jvm = m.platforms.as_ref().is_some_and(|ps| ps.iter().any(|p| p == "jvm"));
    match m.product.as_ref() {
        Some(ProductKind::JvmApp) => {
            let mut specs = vec![RunSpec { kind: "run".into(), extra: Vec::new() }];
            if compose {
                specs.push(RunSpec { kind: "hot-reload".into(), extra: vec!["--compose-hot-reload".into()] });
            }
            specs
        }
        Some(ProductKind::Other(ty)) if m.platforms.is_none() => match cli_platform(ty) {
            Some(p) if p != "jvm" => vec![RunSpec { kind: format!("run.{p}"), extra: vec!["-p".into(), p.into()] }],
            _ => Vec::new(),
        },
        Some(ProductKind::Other(ty)) => {
            // 带 platforms 列表的 map 型 product：逐平台映射，无映射的平台跳过。
            m.platforms
                .as_ref()
                .map(|ps| {
                    ps.iter()
                        .filter_map(|p| cli_platform(p).map(|c| (p.clone(), c)))
                        .map(|(_, c)| RunSpec { kind: format!("run.{c}"), extra: vec!["-p".into(), c.into()] })
                        .collect()
                })
                .unwrap_or_else(|| {
                    cli_platform(ty)
                        .filter(|p| *p != "jvm")
                        .map(|p| vec![RunSpec { kind: format!("run.{p}"), extra: vec!["-p".into(), p.into()] }])
                        .unwrap_or_default()
                })
        }
        Some(ProductKind::Kmp) => {
            if compose && has_jvm {
                vec![RunSpec { kind: "hot-reload".into(), extra: vec!["-p".into(), "jvm".into(), "--compose-hot-reload".into()] }]
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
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
pub fn configurations_for(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<PluginExecutionConfiguration> {
    let project = read_project(root, read);
    let mut configs = Vec::new();
    for m in &project.modules {
        configs.push(config(root, m, "test", true, "test"));
        // 计划二 Task 2（P2③）：读模块 module.yaml 判断 compose（纯文本判定，
        // 读失败按非 compose 处理），再按 product/platform 发 run 配置。
        let dir = if m.path.is_empty() {
            root.trim_end_matches(['/', '\\']).to_string()
        } else {
            format!("{root}/{}", m.path.replace('\\', "/"))
        };
        let module_yaml = read(&format!("{dir}/module.yaml"));
        for spec in run_specs_for(m, module_yaml.as_deref()) {
            configs.push(config_with(root, m, "run", false, &spec.kind, &spec.extra));
        }
    }
    if configs.len() > MAX_CONFIGS {
        // Keep every `test` configuration first, then fill the remaining
        // budget with `run` configurations: truncation must never drop a
        // test entry in favour of a run entry.
        let mut kept: Vec<_> = configs.iter().filter(|c| c.launch.config.test).cloned().collect();
        kept.truncate(MAX_CONFIGS);
        let run_budget = MAX_CONFIGS - kept.len();
        kept.extend(configs.iter().filter(|c| !c.launch.config.test).cloned().take(run_budget));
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
/// `(module id, 配置 id)`。`test=true` → `kt.<slug>.test`（任何模块都有）；
/// `test=false` → `kt.<slug>.run`（仅 jvm/app 模块存在该配置，仍返回 id，
/// 由调用方在 start_run 失败时提示）。slug 规则见 `config_id`（Task 15）。
/// 不在任何模块内 → `None`。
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
    let root_prefix = if root.is_empty() { String::new() } else { format!("{root}/") };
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
                    return Some((m.id.clone(), config_id(&m.id, test)));
                }
                return None;
            }
            return None;
        }
        if dir == root || dir.is_empty() {
            return None;
        }
        match std::path::Path::new(&dir).parent() {
            Some(p) => dir = p.to_string_lossy().replace('\\', "/"),
            None => return None,
        }
    }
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
            files.iter().find(|(p, _)| norm.ends_with(p)).map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn kt_file_in_app_module_maps_to_test_config() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/app/src/Main.kt", &read, true).unwrap();
        assert_eq!(module, "app");
        assert_eq!(id, "kt.app.test");
    }

    #[test]
    fn yaml_selected_path_also_resolves_to_its_module() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/app/module.yaml", &read, true).unwrap();
        assert_eq!(module, "app");
        assert_eq!(id, "kt.app.test");
    }

    #[test]
    fn run_config_id_only_for_requested_kind() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //lib\n"),
            ("lib/module.yaml", "product: jvm/library\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/lib/src/L.kt", &read, false).unwrap();
        assert_eq!(module, "lib");
        assert_eq!(id, "kt.lib.run");
    }

    #[test]
    fn nearest_module_yaml_wins() {
        // app/src/inner/module.yaml 比 app/module.yaml 更近。
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
            ("app/src/inner/module.yaml", "product: jvm/library\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/app/src/inner/A.kt", &read, true).unwrap();
        assert_eq!(module, "inner");
        assert_eq!(id, "kt.inner.test");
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
        assert_eq!(id, "kt.solo.test");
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
        let (module, _) = config_id_for_file("C:\\proj", "C:\\proj\\app\\src\\Main.kt", &read, true).unwrap();
        assert_eq!(module, "app");
    }

    // ---- Task 15: 配置 id 合规（宿主 validate_item_id: [a-z0-9][a-z0-9._-]* ≤64）----

    #[test]
    fn config_ids_pass_host_item_id_rules() {
        let ok = |id: &str| {
            let mut cs = id.chars();
            cs.next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && cs.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.'))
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
        assert_eq!(config_id("My Module:1", true), "kt.my-module-1.test");
        assert_eq!(config_id("APP", false), "kt.app.run");
        assert_eq!(config_id("app", true), "kt.app.test");
        // 首字符非 [a-z0-9] 时补前缀保证合规。
        let fixed = config_id("_hidden", true);
        assert!(fixed.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()), "{fixed}");
        // 截断保 ≤64。
        let long = "m".repeat(80);
        assert!(config_id(&long, true).len() <= 64);
    }

    #[test]
    fn config_id_for_file_uses_same_compliant_ids() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //My App\n"),
            ("My App/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/My App/src/Main.kt", &read, true).unwrap();
        assert_eq!(module, "My App");
        assert_eq!(id, "kt.my-app.test");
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

    #[test]
    fn two_modules_yield_three_configs() {
        let read = mem_two_modules();
        let configs = configurations_for("proj", &read);
        assert_eq!(configs.len(), 4, "2 test + 1 run for jvm/app + 1 test for the other modules");
        let test_app = &configs[0].launch.config;
        assert_eq!(test_app.id, "kt.app.test");
        assert_eq!(test_app.name, "app (Toolchain test)");
        assert_eq!(test_app.program, "kotlin");
        assert_eq!(
            test_app.args,
            vec!["test".to_string(), "-m".to_string(), "app".to_string(), "--format=teamcity".to_string()]
        );
        assert!(test_app.test, "test configuration must set test: true");
        assert_eq!(test_app.framework.as_deref(), Some("plugin"));
        assert_eq!(test_app.cwd.as_deref(), Some("proj/app"));

        let run_app = &configs[1].launch.config;
        assert_eq!(run_app.id, "kt.app.run");
        assert_eq!(run_app.name, "app (Toolchain run)");
        assert_eq!(run_app.args, vec!["run".to_string(), "-m".to_string(), "app".to_string()]);
        assert!(!run_app.test, "run configuration must set test: false");
        assert_eq!(run_app.cwd.as_deref(), Some("proj/app"));

        // Non-app modules get test only.
        assert_eq!(configs[2].launch.config.id, "kt.lib.test");
        assert_eq!(configs[2].output_mode, OutputMode::Pipes);
        assert_eq!(configs[3].launch.config.id, "kt.noprod.test");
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
        assert_eq!(configs.len(), 2, "one test + one run for the jvm/app module");
        assert_eq!(configs[0].launch.config.cwd.as_deref(), Some("/repos/solo"));
        assert_eq!(configs[0].launch.config.id, "kt.solo.test");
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
    fn app_product_types_map_to_their_cli_platform() {
        // 实测 CLI（本机 0.14.1）：-p 只接受叶平台名（family 名如 ios/macos/
        // desktop 被拒：invalid choice）。映射表：product type → -p 值。
        let cases: [(&str, &str); 7] = [
            ("android/app", "android"),
            ("ios/app", "iosSimulatorArm64"),
            ("macos/app", "macosArm64"),
            ("linux/app", "linuxX64"),
            ("windows/app", "mingwX64"),
            ("wasm-js/app", "wasmJs"),
            ("js/app", "js"),
        ];
        for (ty, platform) in cases {
            let text = format!("product: {ty}\n");
            let read = mem_one_module("mob", &text);
            let runs = run_specs("proj", &read);
            assert_eq!(runs.len(), 1, "{ty} must emit exactly one run config");
            assert_eq!(runs[0].0, format!("kt.mob.run.{platform}"), "{ty} id must embed the platform");
            assert_eq!(runs[0].1, vec!["run", "-m", "mob", "-p", platform].iter().map(|s| s.to_string()).collect::<Vec<_>>(), "{ty} args");
        }
    }

    #[test]
    fn unknown_product_type_emits_no_run_config() {
        let read = mem_one_module("web", "product: web/app\n");
        assert!(run_specs("proj", &read).is_empty(), "no platform mapping → no run config");
    }

    #[test]
    fn kmp_library_without_jvm_app_gets_no_run_configs() {
        // 库模块不可 run：无 platforms、有 platforms 均不产 run 配置。
        let read = mem_one_module("lib", "product: {type: kmp/lib, platforms: [android, iosArm64]}\n");
        assert!(run_specs("proj", &read).is_empty());
    }

    #[test]
    fn compose_hot_reload_config_for_jvm_app() {
        // 官方文档习语：settings 下 `compose: enabled`。
        let read = mem_one_module("app", "product: jvm/app\nsettings:\n  compose: enabled\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 2, "plain run + hot-reload");
        assert_eq!(runs[0].0, "kt.app.run");
        assert_eq!(runs[1].0, "kt.app.hot-reload");
        assert_eq!(runs[1].1, vec!["run", "-m", "app", "--compose-hot-reload"]);
    }

    #[test]
    fn compose_kmp_library_hot_reload_targets_jvm() {
        // CLI --help：hot reload 适用 desktop 应用与有 JVM 平台的库。
        let read = mem_one_module("cmp", "product: {type: kmp/lib, platforms: [android, jvm]}\nsettings:\n  compose: enabled\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "kt.cmp.hot-reload");
        assert_eq!(runs[0].1, vec!["run", "-m", "cmp", "-p", "jvm", "--compose-hot-reload"]);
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
        let ids: Vec<_> = run_specs("proj", &read).into_iter().map(|(id, _)| id).collect();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(ids.len(), sorted.len(), "duplicate ids: {ids:?}");
    }

    #[test]
    fn ktor_spring_modules_are_served_by_the_generic_jvm_app_run() {
        // Ktor/Spring 模板模块声明 product: jvm/app → 通用 run 已覆盖（Task 2③）。
        let read = mem_one_module("server", "product: jvm/app\ndependencies:\n  - $catalog.ktor\n");
        let runs = run_specs("proj", &read);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].0, "kt.server.run");
        assert_eq!(runs[0].1, vec!["run", "-m", "server"]);
    }

    #[test]
    fn extended_config_ids_stay_under_host_limit() {
        // 长 slug + 最长 kind（hot-reload）仍 ≤64 且合规。
        let long = "m".repeat(80);
        let id = crate::runconfigs::config_id_kind(&long, "hot-reload");
        assert!(id.len() <= 64, "{id}");
        assert!(id.starts_with("kt.m"));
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
            files.push((format!("big/m{i}/module.yaml"), "product: jvm/app\n".to_string()));
        }
        let files = std::rc::Rc::new(files);
        let read = move |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("big/project.yaml") {
                return Some(project.clone());
            }
            files.iter().find(|(p, _)| norm.ends_with(p)).map(|(_, v)| v.clone())
        };
        let configs = configurations_for("big", &read);
        assert_eq!(configs.len(), MAX_CONFIGS, "must truncate to 900, not panic");
        // 901 jvm/app modules × (test+run) = 1802: all 900 slots go to the
        // test configurations, so no run entry survives truncation.
        let run_configs = configs.iter().filter(|c| !c.launch.config.test).count();
        assert_eq!(run_configs, 0, "truncation must keep tests before runs");
        assert!(
            configs.iter().all(|c| c.launch.config.test),
            "every kept entry must be a test configuration"
        );
        assert!(
            host.logs().iter().any(|(level, msg)| *level == LogLevel::Warn && msg.contains("truncating")),
            "truncation must be logged"
        );
    }
}
