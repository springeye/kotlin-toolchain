//! Project health web dashboard (plugin-only feature): a read-only editor web
//! tab opened by `kt-open-dashboard` (`[[contributes.webTabs]]`, host API 1.23).
//!
//! The official plugin has no dashboard. The page (`web/dashboard/index.html`)
//! renders a JSON snapshot built by [`build_snapshot`] purely from local files
//! (`project.yaml` / `module.yaml` / `libs.versions.toml` / wrapper scripts)
//! and already-cached results (`outdated::load_cache`, fresh CLI-latest cache
//! from `wrappernet::cached_latest_version`). Building or refreshing never
//! fetches the network, never spawns a CLI process and never writes files.
//!
//! Page protocol (all strings, routed per tab key by the host):
//! - page → plugin: `{"type":"refresh"}` rebuilds the snapshot and replies with
//!   the snapshot JSON via `host::post_tab_message`; `{"type":"open","module":"<path>"}`
//!   opens `module.yaml` at the module's `product` line only when the path is
//!   in the current project model's module list (page input is never trusted
//!   as a filesystem path);
//! - plugin → page: the snapshot JSON (`version: 1`).
//!
//! Restore path: the tab is opened without `params`; a restored or freshly
//! loaded page sends `{"type":"refresh"}` on load. The host answers that
//! `ViewEvent::TabMessage` through `Views::handle` → `code_call`, which
//! activates an inactive plugin on demand, so no extra manifest activation is
//! needed.

use crate::{cliupdate, model, outdated, wrapper, wrappernet};
use openidea_plugin::views::WebTab;
use openidea_plugin::{Error, Invocation, Project, host};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// Declared `[[contributes.webTabs]]` id (also the view id the host passes to
/// `Views::handle` for this tab's events).
pub const TAB_ID: &str = "dashboard";
/// Stable per-window tab key: reopening the command focuses this tab.
pub const TAB_KEY: &str = "dashboard";
/// Tab title (matches the manifest declaration and the command title suffix).
pub const TAB_TITLE: &str = "Kotlin Toolchain Dashboard";
/// Command palette command id (declared in `plugin.toml`).
pub const COMMAND_ID: &str = "kt-open-dashboard";
/// Snapshot JSON schema version understood by the page.
pub const SNAPSHOT_VERSION: u32 = 1;

// ------------------------------------------------------------ snapshot types ---

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSnapshot {
    pub version: u32,
    pub locale: String,
    pub project_name: String,
    pub is_toolchain_project: bool,
    pub modules: Vec<ModuleEntry>,
    pub cli: CliSnapshot,
    pub wrapper: WrapperSnapshot,
    pub outdated: OutdatedSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleEntry {
    pub id: String,
    /// Module directory relative to the project root (`""` for a root
    /// single-module project).
    pub path: String,
    /// Declared product type (`jvm/app`, `kmp/lib`, …), `None` when absent.
    pub product: Option<String>,
    pub platforms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CliSnapshot {
    /// CLI version pinned by the wrapper scripts (`None` when no wrapper pin
    /// could be parsed). Never probed by spawning the CLI here.
    pub current: Option<String>,
    /// Latest stable CLI release from the fresh cached value only (`None`
    /// when no fresh cache exists).
    pub latest: Option<String>,
    pub update_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrapperSnapshot {
    pub bat: WrapperScript,
    pub sh: WrapperScript,
    /// Wrapper scripts missing for this root's OS shape.
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrapperScript {
    pub path: String,
    /// True when the file exists at the project root and is a wrapper script.
    pub present: bool,
    /// Pinned `major.minor.patch` parsed from this script, when present.
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedSnapshot {
    /// Whether the plugin's dependency update cache has any entry at all.
    pub has_cache: bool,
    /// Number of dependency config files (`module.yaml` /
    /// `libs.versions.toml`) found and scanned in this project.
    pub files_scanned: usize,
    pub entries: Vec<OutdatedEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutdatedEntry {
    /// Config file path relative to the project root.
    pub file: String,
    /// Owning module id for a `module.yaml` entry; `None` for catalog entries
    /// (and `module.yaml` files not registered in the project model).
    pub module: Option<String>,
    /// Version key or coordinate label from the outdated scanner.
    pub label: String,
    /// Resolved `group:artifact` coordinate, when known.
    pub coordinate: Option<String>,
    pub current: String,
    pub latest: String,
}

// --------------------------------------------------------------- building ---

fn normalize_root(root: &str) -> String {
    let mut s = root.replace('\\', "/");
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// Project display name: the root directory's basename.
pub fn project_name(root: &str) -> String {
    let root = normalize_root(root);
    let trimmed = root.trim_end_matches('/');
    let candidate = if trimmed.is_empty() { &root } else { trimmed };
    std::path::Path::new(candidate)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            if root.is_empty() {
                "Project".to_string()
            } else {
                root.clone()
            }
        })
}

fn product_type_str(product: &model::ProductKind) -> String {
    match product {
        model::ProductKind::JvmApp => "jvm/app".to_string(),
        model::ProductKind::JvmLib => "jvm/lib".to_string(),
        model::ProductKind::Kmp => "kmp/lib".to_string(),
        model::ProductKind::Other(raw) => raw.clone(),
    }
}

fn module_yaml_path(root: &str, module: &model::ToolchainModule) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if module.path.is_empty() {
        format!("{root}/module.yaml")
    } else {
        format!("{root}/{}/module.yaml", module.path)
    }
}

fn relative_to(root: &str, path: &str) -> String {
    let prefix = format!("{}/", root.trim_end_matches('/'));
    path.strip_prefix(&prefix).unwrap_or(path).to_string()
}

/// Extra `module.yaml` / `libs.versions.toml` paths found under the project
/// root (same discovery as the existing whole-project outdated scan).
fn collect_config_files(project: &Project, root: &str) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for glob in ["**/module.yaml", "**/libs.versions.toml"] {
        let Ok(found) = project.find_files(glob, 500) else {
            continue;
        };
        for path in found {
            let path = path.replace('\\', "/");
            if outdated::config_kind(&path).is_some() && !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    // The `**/` glob may skip root files; keep root candidates explicit (a
    // missing file is a single memoized read returning `None`).
    let root = root.trim_end_matches('/');
    for name in [
        "module.yaml",
        "libs.versions.toml",
        "gradle/libs.versions.toml",
    ] {
        let path = format!("{root}/{name}");
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    paths
}

/// Builds the dashboard snapshot from local files and cached results only.
///
/// `read` receives `/`-separated paths (project files via `Project::read_file`
/// in production); every path is read at most once. `extra_config_files`
/// lists config paths discovered under the root (`collect_config_files` for
/// production; tests may pass `&[]` and rely on the project model's modules
/// plus the root catalog candidates).
pub fn build_snapshot(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
    extra_config_files: &[String],
    locale: &str,
    latest_cli: Option<&str>,
    cache: &outdated::UpdateCache,
) -> DashboardSnapshot {
    let root = normalize_root(root);
    let memo: RefCell<BTreeMap<String, Option<String>>> = RefCell::new(BTreeMap::new());
    let read_memo = |path: &str| -> Option<String> {
        let key = path.replace('\\', "/");
        let hit = { memo.borrow().get(&key).cloned() };
        if let Some(value) = hit {
            return value;
        }
        let value = read(&key);
        memo.borrow_mut().insert(key, value.clone());
        value
    };
    let read_dyn: &dyn Fn(&str) -> Option<String> = &read_memo;

    let has_project_yaml = read_memo(&format!("{root}/project.yaml")).is_some();
    let has_root_module = read_memo(&format!("{root}/module.yaml")).is_some();
    let is_toolchain_project = has_project_yaml || has_root_module;
    let model = model::read_project(&root, read_dyn);

    let modules: Vec<ModuleEntry> = model
        .modules
        .iter()
        .map(|module| ModuleEntry {
            id: module.id.clone(),
            path: module.path.clone(),
            product: module.product.as_ref().map(product_type_str),
            platforms: module.platforms.clone().unwrap_or_default(),
        })
        .collect();

    let detection = wrapper::detect(&root, read_dyn);
    let bat_version = detection
        .bat
        .as_deref()
        .and_then(wrapper::wrapper_pin_version)
        .map(cliupdate::format_version);
    let sh_version = detection
        .sh
        .as_deref()
        .and_then(wrapper::wrapper_pin_version)
        .map(cliupdate::format_version);
    let current = detection.pinned_version().map(cliupdate::format_version);
    let wrapper_snapshot = WrapperSnapshot {
        bat: WrapperScript {
            path: wrapper::WRAPPER_BAT_PATH.to_string(),
            present: detection.bat.is_some(),
            version: bat_version,
        },
        sh: WrapperScript {
            path: wrapper::WRAPPER_SH_PATH.to_string(),
            present: detection.sh.is_some(),
            version: sh_version,
        },
        missing: detection
            .missing_scripts()
            .into_iter()
            .map(str::to_string)
            .collect(),
    };

    let latest = latest_cli
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let update_available = current
        .as_deref()
        .zip(latest.as_deref())
        .is_some_and(|(current, latest)| cliupdate::update_available(current, latest));
    let cli = CliSnapshot {
        current,
        latest,
        update_available,
    };

    let module_by_yaml: BTreeMap<String, String> = model
        .modules
        .iter()
        .map(|module| (module_yaml_path(&root, module), module.id.clone()))
        .collect();

    let mut config_files: Vec<String> = Vec::new();
    let mut push_file = |path: String| {
        if outdated::config_kind(&path).is_some() && !config_files.contains(&path) {
            config_files.push(path);
        }
    };
    for module in &model.modules {
        push_file(module_yaml_path(&root, module));
    }
    push_file(format!("{root}/module.yaml"));
    push_file(format!("{root}/libs.versions.toml"));
    push_file(format!("{root}/gradle/libs.versions.toml"));
    for path in extra_config_files {
        push_file(path.replace('\\', "/"));
    }
    config_files.sort();

    let mut files_scanned = 0usize;
    let mut entries: Vec<OutdatedEntry> = Vec::new();
    for path in &config_files {
        let Some(text) = read_memo(path) else {
            continue;
        };
        files_scanned += 1;
        let refs = outdated::extract_refs_for_path(path, &text, read_dyn);
        let found = outdated::outdated_refs(&refs, cache);
        if found.is_empty() {
            continue;
        }
        let file = relative_to(&root, path);
        let module_id = match outdated::config_kind(path) {
            Some(outdated::ConfigKind::ModuleYaml) => module_by_yaml.get(path).cloned(),
            _ => None,
        };
        for (reference, latest) in found {
            let entry = OutdatedEntry {
                file: file.clone(),
                module: module_id.clone(),
                label: reference.label.clone(),
                coordinate: reference.module.clone(),
                current: reference.current.clone(),
                latest,
            };
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
    }

    DashboardSnapshot {
        version: SNAPSHOT_VERSION,
        locale: locale.to_string(),
        project_name: project_name(&root),
        is_toolchain_project,
        modules,
        cli,
        wrapper: wrapper_snapshot,
        outdated: OutdatedSnapshot {
            has_cache: !cache.is_empty(),
            files_scanned,
            entries,
        },
    }
}

/// Production snapshot for an open project: injects the host locale and reads
/// only cached CLI/dependency results from storage (no network, no CLI).
pub fn current_snapshot(project: &Project, root: &str) -> DashboardSnapshot {
    let locale = host::locale();
    let latest = wrappernet::cached_latest_version();
    let cache = outdated::load_cache();
    let root = normalize_root(root);
    let extra = collect_config_files(project, &root);
    let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
    build_snapshot(&root, &read, &extra, &locale, latest.as_deref(), &cache)
}

fn no_project_snapshot(locale: &str) -> DashboardSnapshot {
    let empty = outdated::UpdateCache::new();
    let read = |_path: &str| -> Option<String> { None };
    build_snapshot("", &read, &[], locale, None, &empty)
}

// ---------------------------------------------------------------- events ---

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum TabRequest {
    #[serde(rename = "refresh")]
    Refresh,
    #[serde(rename = "open")]
    Open { module: String },
}

fn post_snapshot(key: &str, snapshot: &DashboardSnapshot) -> Result<(), Error> {
    let json = serde_json::to_string(snapshot)
        .map_err(|e| Error::Failed(format!("dashboard snapshot serialization failed: {e}")))?;
    host::post_tab_message(TAB_ID, key, &json)
}

/// Opens the web tab (no `params`: the page asks for a fresh snapshot on
/// load, so a restored tab and a freshly opened tab take the same path).
/// Re-running the command focuses the existing `(TAB_ID, TAB_KEY)` tab.
pub fn command(ctx: &Invocation) -> Result<Option<String>, Error> {
    if ctx.project().is_none() {
        return Err(Error::Failed(
            "kt-open-dashboard needs an open project window".into(),
        ));
    }
    let tab = WebTab::new(TAB_ID, TAB_KEY, TAB_TITLE);
    host::open_web_tab(&tab)?;
    Ok(Some("opened the project dashboard".into()))
}

/// Handles the dashboard web tab's events: `refresh` rebuilds the snapshot
/// from local files and cached results and posts it back; `open` opens the
/// matching module's `module.yaml` only when the module path is in the
/// current project model. Other events/messages are ignored.
pub fn handle(
    view: &str,
    event: openidea_plugin::views::ViewEvent,
    ctx: &Invocation,
) -> Result<(), Error> {
    if view != TAB_ID {
        return Ok(());
    }
    let Some(message) = event.tab_message() else {
        return Ok(());
    };
    let request: TabRequest = match serde_json::from_str(message.text.trim()) {
        Ok(request) => request,
        Err(_) => return Ok(()),
    };
    match request {
        TabRequest::Refresh => {
            let snapshot = match ctx.project() {
                Some(project) => {
                    let root = project.root().ok().unwrap_or_default();
                    current_snapshot(&project, &root)
                }
                None => no_project_snapshot(&host::locale()),
            };
            post_snapshot(&message.key, &snapshot)?;
        }
        TabRequest::Open { module } => {
            open_module(ctx, &module)?;
        }
    }
    Ok(())
}

/// Opens the module's `module.yaml` at its `product` line. `module` must equal
/// the `path` of a module in the freshly read project model — any other value
/// (including `..`, absolute paths or unknown names) is ignored.
fn open_module(ctx: &Invocation, module_path: &str) -> Result<(), Error> {
    let Some(project) = ctx.project() else {
        return Ok(());
    };
    let root = normalize_root(&project.root().ok().unwrap_or_default());
    let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
    let model = model::read_project(&root, &read);
    let Some(module) = model
        .modules
        .iter()
        .find(|module| module.path == module_path)
    else {
        return Ok(());
    };
    let yaml = module_yaml_path(&root, module);
    let line = module.product_span.map(|span| span.line).unwrap_or(0);
    host::open_location(&yaml, line, 0)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Plugin;
    use openidea_plugin::mock::MockHost;
    use openidea_plugin::views::{ViewEvent, Views};

    fn files(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: BTreeMap<String, String> = pairs
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        move |path: &str| map.get(path).cloned()
    }

    fn info(latest: &str) -> outdated::UpdateInfo {
        outdated::UpdateInfo {
            latest_stable: Some(latest.to_string()),
            released_at_millis: None,
            checked_at_ms: 1,
        }
    }

    fn project_files() -> Vec<(&'static str, &'static str)> {
        vec![
            ("/proj/project.yaml", "modules:\n  - //app\n  - //lib\n"),
            (
                "/proj/app/module.yaml",
                "product:\n  type: kmp/lib\n  platforms: [jvm, android]\ndependencies:\n  - io.ktor:ktor-client-core:1.0.0\n",
            ),
            (
                "/proj/lib/module.yaml",
                "product: jvm/lib\ndependencies:\n  - $libs.sample\n",
            ),
            (
                "/proj/libs.versions.toml",
                "[versions]\nsample = \"2.0.0\"\n[libraries]\nsample = { module = \"org.example:lib\", version.ref = \"sample\" }\n",
            ),
            (
                "/proj/kotlin.bat",
                "@echo off\r\nset kotlin_cli_version=0.15.0\r\n",
            ),
            ("/proj/kotlin", "#!/bin/sh\nkotlin_cli_version=0.15.0\n"),
        ]
    }

    #[test]
    fn build_snapshot_reports_modules_cli_wrapper_and_outdated_entries() {
        let mut cache = outdated::UpdateCache::new();
        cache.insert("io.ktor:ktor-client-core".into(), info("1.2.0"));
        cache.insert("org.example:lib".into(), info("2.5.0"));
        let pair_list = project_files();
        let read = files(&pair_list);
        let snapshot = build_snapshot("/proj", &read, &[], "zh-CN", Some("0.16.0"), &cache);
        assert_eq!(snapshot.version, SNAPSHOT_VERSION);
        assert_eq!(snapshot.locale, "zh-CN");
        assert_eq!(snapshot.project_name, "proj");
        assert!(snapshot.is_toolchain_project);
        assert_eq!(snapshot.modules.len(), 2);
        assert_eq!(
            snapshot.modules[0],
            ModuleEntry {
                id: "app".into(),
                path: "app".into(),
                product: Some("kmp/lib".into()),
                platforms: vec!["jvm".into(), "android".into()],
            }
        );
        assert_eq!(snapshot.modules[1].product.as_deref(), Some("jvm/lib"));
        assert!(snapshot.modules[1].platforms.is_empty());

        assert_eq!(snapshot.cli.current.as_deref(), Some("0.15.0"));
        assert_eq!(snapshot.cli.latest.as_deref(), Some("0.16.0"));
        assert!(snapshot.cli.update_available);

        assert!(snapshot.wrapper.bat.present);
        assert_eq!(snapshot.wrapper.bat.version.as_deref(), Some("0.15.0"));
        assert!(snapshot.wrapper.sh.present);
        assert_eq!(snapshot.wrapper.sh.version.as_deref(), Some("0.15.0"));
        assert!(snapshot.wrapper.missing.is_empty());

        assert!(snapshot.outdated.has_cache);
        assert_eq!(snapshot.outdated.files_scanned, 3);
        let ktor = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.coordinate.as_deref() == Some("io.ktor:ktor-client-core"))
            .expect("literal module dependency outdated entry");
        assert_eq!(ktor.module.as_deref(), Some("app"));
        assert_eq!(ktor.file, "app/module.yaml");
        assert_eq!(ktor.current, "1.0.0");
        assert_eq!(ktor.latest, "1.2.0");
        let catalog = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.module.is_none() && entry.file == "libs.versions.toml")
            .expect("catalog [versions] outdated entry");
        assert_eq!(catalog.label, "sample");
        assert_eq!(catalog.coordinate.as_deref(), Some("org.example:lib"));
        assert_eq!(catalog.current, "2.0.0");
        assert_eq!(catalog.latest, "2.5.0");
        let module_ref = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.module.as_deref() == Some("lib"))
            .expect("module catalog reference outdated entry");
        assert_eq!(module_ref.current, "2.0.0");
        assert_eq!(module_ref.latest, "2.5.0");

        let json = serde_json::to_string(&snapshot).unwrap();
        for field in [
            "\"version\":1",
            "\"projectName\":\"proj\"",
            "\"isToolchainProject\":true",
            "\"updateAvailable\":true",
            "\"filesScanned\":3",
            "\"hasCache\":true",
            "\"platforms\":[\"jvm\",\"android\"]",
        ] {
            assert!(
                json.contains(field),
                "snapshot JSON missing {field}: {json}"
            );
        }
        let round_trip: DashboardSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(round_trip, snapshot);
    }

    #[test]
    fn build_snapshot_without_cache_shows_not_checked_empty_outdated() {
        let read = files(&[("/proj/module.yaml", "product: jvm/app\n")]);
        let empty = outdated::UpdateCache::new();
        let snapshot = build_snapshot("/proj", &read, &[], "en", None, &empty);
        assert!(snapshot.is_toolchain_project);
        assert_eq!(snapshot.project_name, "proj");
        assert_eq!(snapshot.modules.len(), 1);
        assert_eq!(snapshot.modules[0].path, "");
        assert_eq!(snapshot.modules[0].id, "proj");
        assert_eq!(snapshot.cli.current, None);
        assert_eq!(snapshot.cli.latest, None);
        assert!(!snapshot.cli.update_available);
        assert!(!snapshot.outdated.has_cache);
        assert!(snapshot.outdated.entries.is_empty());
        assert_eq!(snapshot.outdated.files_scanned, 1);
        assert!(!snapshot.wrapper.bat.present);
        assert!(!snapshot.wrapper.sh.present);
        assert_eq!(snapshot.wrapper.missing, vec!["kotlin".to_string()]);
    }

    #[test]
    fn build_snapshot_handles_non_toolchain_directory_and_windows_wrapper_shape() {
        let none = |_path: &str| -> Option<String> { None };
        let empty = outdated::UpdateCache::new();
        let snapshot = build_snapshot("C:/plain", &none, &[], "en", Some("0.16.0"), &empty);
        assert!(!snapshot.is_toolchain_project);
        assert!(snapshot.modules.is_empty());
        assert_eq!(snapshot.project_name, "plain");
        assert_eq!(snapshot.wrapper.missing, vec!["kotlin.bat".to_string()]);
        assert_eq!(snapshot.cli.latest.as_deref(), Some("0.16.0"));
        assert!(!snapshot.cli.update_available);
        assert_eq!(snapshot.outdated.files_scanned, 0);
    }

    #[test]
    fn build_snapshot_reads_each_path_at_most_once() {
        let counter = std::cell::RefCell::new(BTreeMap::<String, usize>::new());
        let map: BTreeMap<String, String> = project_files()
            .iter()
            .map(|(path, text)| (path.to_string(), text.to_string()))
            .collect();
        let read = |path: &str| -> Option<String> {
            *counter.borrow_mut().entry(path.to_string()).or_insert(0) += 1;
            map.get(path).cloned()
        };
        let mut cache = outdated::UpdateCache::new();
        cache.insert("org.example:lib".into(), info("2.5.0"));
        let _ = build_snapshot(
            "/proj",
            &read,
            &["/proj/libs.versions.toml".into()],
            "en",
            None,
            &cache,
        );
        assert!(
            counter.borrow().values().all(|count| *count == 1),
            "each path must be read once: {:?}",
            counter.borrow()
        );
    }

    fn dashboard_mock() -> MockHost {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/app/module.yaml",
            "description: x\nproduct: jvm/app\n",
        );
        mock.add_file(
            "/proj/app/deps/module.yaml",
            "product: jvm/lib\ndependencies:\n  - io.ktor:ktor-client-core:1.0.0\n",
        );
        mock.add_file(
            "/proj/libs.versions.toml",
            "[versions]\nsample = \"2.0.0\"\n",
        );
        mock.add_file(
            "/proj/kotlin.bat",
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n",
        );
        mock
    }

    #[test]
    fn refresh_message_posts_cached_snapshot_and_makes_no_requests() {
        let mock = dashboard_mock();
        mock.set_locale("zh-CN");
        let cache_json = serde_json::to_string(&{
            let mut cache = outdated::UpdateCache::new();
            cache.insert("io.ktor:ktor-client-core".into(), info("1.2.0"));
            cache
        })
        .unwrap();
        openidea_plugin::host::storage::set(outdated::CACHE_KEY, &cache_json).unwrap();
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"refresh"}"#),
            &mock.invocation(),
        )
        .unwrap();
        let messages = mock.tab_messages();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].0, TAB_ID);
        assert_eq!(messages[0].1, TAB_KEY);
        let snapshot: DashboardSnapshot = serde_json::from_str(&messages[0].2).unwrap();
        assert_eq!(snapshot.locale, "zh-CN");
        assert_eq!(snapshot.project_name, "proj");
        assert_eq!(snapshot.cli.current.as_deref(), Some("0.15.0"));
        assert_eq!(snapshot.cli.latest, None);
        assert_eq!(snapshot.outdated.entries.len(), 1);
        assert_eq!(snapshot.outdated.entries[0].current, "1.0.0");
        assert_eq!(snapshot.outdated.entries[0].latest, "1.2.0");
        assert_eq!(mock.fetches(), 0);
        assert!(mock.opened_locations().is_empty());
    }

    #[test]
    fn open_message_opens_whitelisted_module_yaml_and_rejects_other_paths() {
        let mock = dashboard_mock();
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"open","module":"app"}"#),
            &mock.invocation(),
        )
        .unwrap();
        // product line is the second line (index 1).
        assert_eq!(
            mock.opened_locations(),
            vec![("/proj/app/module.yaml".to_string(), 1, 0)]
        );
        for bad in [
            r#"{"type":"open","module":"../outside"}"#,
            r#"{"type":"open","module":"/etc/passwd"}"#,
            r#"{"type":"open","module":"app/deps"}"#,
            r#"{"type":"open","module":""}"#,
        ] {
            m.handle(
                TAB_ID,
                ViewEvent::from_tab_message(TAB_KEY, bad),
                &mock.invocation(),
            )
            .unwrap();
        }
        assert_eq!(mock.opened_locations().len(), 1);
        assert!(mock.tab_messages().is_empty());
    }

    #[test]
    fn open_message_handles_root_single_module_project() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/single"));
        mock.add_file(
            "/single/module.yaml",
            "description: root\nproduct: jvm/app\n",
        );
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"open","module":""}"#),
            &mock.invocation(),
        )
        .unwrap();
        assert_eq!(
            mock.opened_locations(),
            vec![("/single/module.yaml".to_string(), 1, 0)]
        );
    }

    #[test]
    fn unknown_or_malformed_tab_messages_are_ignored() {
        let mock = dashboard_mock();
        let mut m = crate::Main::default();
        for text in ["", "not json", r#"{"type":"nope"}"#, r#"{"type":"open"}"#] {
            m.handle(
                TAB_ID,
                ViewEvent::from_tab_message(TAB_KEY, text),
                &mock.invocation(),
            )
            .unwrap();
        }
        assert!(mock.tab_messages().is_empty());
        assert!(mock.opened_locations().is_empty());
    }

    #[test]
    fn refresh_without_project_posts_empty_snapshot() {
        let mock = MockHost::install();
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"refresh"}"#),
            &mock.invocation(),
        )
        .unwrap();
        let messages = mock.tab_messages();
        assert_eq!(messages.len(), 1);
        let snapshot: DashboardSnapshot = serde_json::from_str(&messages[0].2).unwrap();
        assert!(!snapshot.is_toolchain_project);
        assert_eq!(snapshot.project_name, "Project");
        assert!(snapshot.modules.is_empty());
    }

    #[test]
    fn command_opens_dashboard_tab_without_params() {
        let mock = dashboard_mock();
        let mut m = crate::Main::default();
        let result = m.run_command(COMMAND_ID, &mock.invocation(), None).unwrap();
        assert!(result.is_some());
        let tabs = mock.web_tabs();
        assert_eq!(tabs.len(), 1);
        let tab = tabs
            .get(&(TAB_ID.to_string(), TAB_KEY.to_string()))
            .unwrap();
        assert_eq!(tab.title, TAB_TITLE);
        assert_eq!(tab.params, None);
        assert!(tab.focus);
        assert_eq!(tab.placement, openidea_plugin::views::TabPlacement::Active);
    }

    #[test]
    fn command_requires_open_project() {
        let mock = MockHost::install();
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        assert!(m.run_command(COMMAND_ID, &mock.invocation(), None).is_err());
        assert!(mock.web_tabs().is_empty());
    }

    #[test]
    fn plugin_toml_declares_dashboard_web_tab_and_command() {
        let toml = include_str!("../plugin.toml");
        assert!(toml.contains("[[contributes.webTabs]]"));
        assert!(toml.contains("id = \"dashboard\""));
        assert!(toml.contains("title = \"Kotlin Toolchain Dashboard\""));
        assert!(toml.contains("web = \"web/dashboard/index.html\""));
        assert!(toml.contains("keepAlive = true"));
        assert!(toml.contains("restorable = true"));
        assert!(toml.contains(&format!("id = \"{COMMAND_ID}\"")));
        assert!(toml.contains("title = \"Kotlin Toolchain: Project Dashboard\""));
        assert!(toml.contains("category = \"Kotlin Toolchain\""));
    }

    #[test]
    fn dashboard_page_is_self_contained_and_uses_the_tab_bridge() {
        let page = include_str!("../web/dashboard/index.html");
        assert!(
            !page.contains("http://"),
            "page must not load external URLs"
        );
        assert!(
            !page.contains("https://"),
            "page must not load external URLs"
        );
        assert!(
            !page.contains("<link"),
            "page must not load external styles"
        );
        assert!(page.contains("window.openidea.tab"));
        assert!(page.contains("window.openidea.onMessage"));
        assert!(page.contains("openidea.postMessage"));
        assert!(page.contains("\"refresh\""));
        assert!(page.contains("\"open\""));
        assert!(page.contains("dataset.theme"));
    }
}
