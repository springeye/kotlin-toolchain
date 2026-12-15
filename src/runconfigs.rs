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

fn cwd_for(root: &str, m: &ToolchainModule) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if m.path.is_empty() {
        // Single-module project: module.yaml sits at the repo root itself.
        root.to_string()
    } else {
        format!("{root}/{}", m.path.replace('\\', "/"))
    }
}

fn config(root: &str, m: &ToolchainModule, subcommand: &str, test: bool, label: &str) -> PluginExecutionConfiguration {
    // Test configurations stream machine-readable TeamCity events so
    // `TestResults::parse` gets structured data (Task 6); pretty output stays
    // the fallback for anything that drops the flag.
    let args = if test {
        vec![subcommand.into(), "-m".into(), m.id.clone(), "--format=teamcity".into()]
    } else {
        vec![subcommand.into(), "-m".into(), m.id.clone()]
    };
    PluginExecutionConfiguration {
        launch: PluginLaunchConfiguration {
            config: PluginRunConfiguration {
                id: format!("kt:{}:{}", m.id, if test { "test" } else { "run" }),
                name: format!("{} (Toolchain {})", m.id, label),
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
        if m.product == Some(ProductKind::JvmApp) {
            configs.push(config(root, m, "run", false, "run"));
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
/// `(module id, 配置 id)`。`test=true` → `kt:<id>:test`（任何模块都有）；
/// `test=false` → `kt:<id>:run`（仅 jvm/app 模块存在该配置，仍返回 id，
/// 由调用方在 start_run 失败时提示）。不在任何模块内 → `None`。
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
                    let kind = if test { "test" } else { "run" };
                    return Some((m.id.clone(), format!("kt:{}:{kind}", m.id)));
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
        assert_eq!(id, "kt:app:test");
    }

    #[test]
    fn yaml_selected_path_also_resolves_to_its_module() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //app\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/app/module.yaml", &read, true).unwrap();
        assert_eq!(module, "app");
        assert_eq!(id, "kt:app:test");
    }

    #[test]
    fn run_config_id_only_for_requested_kind() {
        let read = mem_files(&[
            ("project.yaml", "modules:\n  - //lib\n"),
            ("lib/module.yaml", "product: jvm/library\n"),
        ]);
        let (module, id) = config_id_for_file("/proj", "/proj/lib/src/L.kt", &read, false).unwrap();
        assert_eq!(module, "lib");
        assert_eq!(id, "kt:lib:run");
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
        assert_eq!(id, "kt:inner:test");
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
        assert_eq!(id, "kt:solo:test");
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
        assert_eq!(test_app.id, "kt:app:test");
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
        assert_eq!(run_app.id, "kt:app:run");
        assert_eq!(run_app.name, "app (Toolchain run)");
        assert_eq!(run_app.args, vec!["run".to_string(), "-m".to_string(), "app".to_string()]);
        assert!(!run_app.test, "run configuration must set test: false");
        assert_eq!(run_app.cwd.as_deref(), Some("proj/app"));

        // Non-app modules get test only.
        assert_eq!(configs[2].launch.config.id, "kt:lib:test");
        assert_eq!(configs[2].output_mode, OutputMode::Pipes);
        assert_eq!(configs[3].launch.config.id, "kt:noprod:test");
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
        assert_eq!(configs[0].launch.config.id, "kt:solo:test");
    }

    #[test]
    fn root_without_project_files_is_empty() {
        let read = |_path: &str| -> Option<String> { None };
        assert!(configurations_for("/nowhere", &read).is_empty());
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
