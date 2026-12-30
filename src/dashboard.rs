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
//!   as a filesystem path); `{"type":"open-file","file":"<rel>","line":<1-based>}`
//!   opens a whitelisted config file (project.yaml / a model module.yaml /
//!   `libs.versions.toml`, at the line an outdated entry or issue points to);
//!   `{"type":"sync"}` runs the existing `kt-sync-structure` body and posts the
//!   refreshed snapshot; `{"type":"check-update"}` runs the existing
//!   `kt-check-cli-update` body and `{"type":"update-wrapper"}` runs the
//!   existing `kt-update-wrapper` body (explicit user clicks: these are the
//!   only paths here that may touch the network or write the wrapper scripts,
//!   the latter after the command's own confirm dialog);
//!   `{"type":"open-view","view":"modules"|"dependencies"|"show"}` (legacy
//!   alias `"deps"` = `"dependencies"`) reveals the matching tool window tab
//!   and posts a status line back.
//! - plugin → page: the snapshot JSON (`version: 4`) or a small
//!   `{"kind":"status","ok":<bool>,"text":"..."}` action outcome.
//!
//! Restore path: the tab is opened without `params`; a restored or freshly
//! loaded page sends `{"type":"refresh"}` on load. The host answers that
//! `ViewEvent::TabMessage` through `Views::handle` → `code_call`, which
//! activates an inactive plugin on demand, so no extra manifest activation is
//! needed.

use crate::{
    cliupdate, completion, conflicts, depview, diagnostics_check, model, moduletree, outdated,
    projectstructure, quickfix, showview, wrapper, wrappernet,
};
use openidea_plugin::views::WebTab;
use openidea_plugin::{Error, Invocation, Project, Severity, host};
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
pub const SNAPSHOT_VERSION: u32 = 4;
/// Upper bound on `module.yaml` files checked by the offline diagnostics pass
/// (pure in-memory parsing over already-memoized texts; the cap keeps even a
/// huge project comfortably inside the host's 500 ms call budget).
const DIAGNOSTICS_MAX_FILES: usize = 32;
/// Upper bound on diagnostic entries listed in the snapshot (counts stay
/// complete; the list keeps the first ones for display).
const DIAGNOSTICS_MAX_ISSUES: usize = 10;
/// Upper bound on dependency conflict groups listed in the snapshot (the
/// `count` field stays complete; the list keeps the first groups).
const CONFLICTS_MAX_GROUPS: usize = 10;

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
    /// Project Structure sync status, read from the in-process status table
    /// only (no new sync, no file reads).
    pub sync: SyncSnapshot,
    /// Offline diagnostics counts for project.yaml + module.yaml files.
    pub diagnostics: DiagnosticsSnapshot,
    /// Offline dependency version conflicts (read-only static comparison;
    /// no network, no CLI).
    pub conflicts: ConflictsSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSnapshot {
    /// True when the in-process status table has a Toolchain record for this
    /// root; `false` means the project was never opened/focused/synced here.
    pub tracked: bool,
    /// `"pending"`, `"synced"` or `"failed"` when tracked.
    pub phase: Option<String>,
    /// Module count of the last mapping (synced / failed).
    pub modules: Option<usize>,
    /// Failure reason of the last sync attempt, clipped.
    pub reason: Option<String>,
}

impl SyncSnapshot {
    pub fn untracked() -> SyncSnapshot {
        SyncSnapshot {
            tracked: false,
            phase: None,
            modules: None,
            reason: None,
        }
    }

    /// Builds the dashboard view of a stored sync phase (read-only table
    /// lookup; the reason is clipped like the status bar tooltip).
    pub fn from_phase(phase: &projectstructure::SyncPhase) -> SyncSnapshot {
        let (name, modules, reason) = match phase {
            projectstructure::SyncPhase::Pending => ("pending", None, None),
            projectstructure::SyncPhase::Synced { modules } => ("synced", Some(*modules), None),
            projectstructure::SyncPhase::Failed { modules, reason } => {
                ("failed", Some(*modules), Some(reason.clone()))
            }
        };
        SyncSnapshot {
            tracked: true,
            phase: Some(name.to_string()),
            modules,
            reason,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsSnapshot {
    /// `project.yaml` / `module.yaml` files checked (memoized reads only).
    pub files_checked: usize,
    pub errors: usize,
    /// Warnings and weaker severities.
    pub warnings: usize,
    /// First issues for display (`file` relative to the project root, `line`
    /// 1-based; the counts above stay complete).
    pub issues: Vec<DiagnosticEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticEntry {
    pub file: String,
    pub line: u32,
    /// `"error"`, `"warning"` or `"info"`.
    pub severity: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictsSnapshot {
    /// Number of conflicting modules found (complete, unlike `items`).
    pub count: usize,
    /// Number of dependency config files the comparison ran over
    /// (memoized reads only).
    pub files_scanned: usize,
    /// First conflict groups for display (capped at `CONFLICTS_MAX_GROUPS`).
    pub items: Vec<ConflictEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictEntry {
    /// `group:artifact` coordinate declared with two or more versions.
    pub artifact: String,
    /// One entry per distinct version, in first-occurrence order.
    pub versions: Vec<ConflictVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictVersion {
    pub version: String,
    /// File the occurrence was found in, relative to the project root.
    pub file: String,
    /// 1-based line of the occurrence (for the page and `open-file`).
    pub line: u32,
    /// Provenance label: the GAV coordinate, the `$libs.<key>` reference or
    /// the catalog version key.
    pub source: String,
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
    /// File the editable version lives in (relative to the project root):
    /// the `libs.versions.toml` `[versions]` entry for a module.yaml catalog
    /// reference, otherwise `file` itself.
    pub target_file: String,
    /// 1-based line of the editable version in `target_file` (0 = unknown).
    pub line: u32,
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
    sync: SyncSnapshot,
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
            // The click target is the editable version text: the catalog
            // `[versions]` entry for a module.yaml catalog reference, else
            // this file's own occurrence (both 0-based → 1-based).
            let (target_file, line) = match &reference.catalog {
                Some(target) => (relative_to(&root, &target.path), target.line + 1),
                None => (file.clone(), reference.line + 1),
            };
            let entry = OutdatedEntry {
                file: file.clone(),
                module: module_id.clone(),
                label: reference.label.clone(),
                coordinate: reference.module.clone(),
                current: reference.current.clone(),
                latest,
                target_file,
                line,
            };
            if !entries.contains(&entry) {
                entries.push(entry);
            }
        }
    }

    let conflicts = collect_conflicts(&config_files, read_dyn, &root, files_scanned);
    let diagnostics = collect_diagnostics(&root, &read_memo, &config_files);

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
        sync,
        diagnostics,
        conflicts,
    }
}

/// Dependency version conflicts over the already-memoized config texts: a
/// pure in-memory call into [`crate::conflicts::find_conflicts`] (no extra
/// file reads, no network, no CLI; the catalog resolution goes through the
/// same memoized reader). Mirrors the outdated scan's file set, so
/// `files_scanned` matches that pass.
fn collect_conflicts(
    config_files: &[String],
    read_dyn: &dyn Fn(&str) -> Option<String>,
    root: &str,
    files_scanned: usize,
) -> ConflictsSnapshot {
    let texts: Vec<(String, String)> = config_files
        .iter()
        .filter_map(|path| read_dyn(path).map(|text| (path.clone(), text)))
        .collect();
    let found = conflicts::find_conflicts(&texts, read_dyn);
    let count = found.len();
    let items = found
        .iter()
        .take(CONFLICTS_MAX_GROUPS)
        .map(|conflict| ConflictEntry {
            artifact: conflict.module.clone(),
            versions: conflict
                .distinct_versions()
                .iter()
                .map(|version| {
                    let occurrence = conflict
                        .occurrences
                        .iter()
                        .find(|occ| occ.version == *version)
                        .expect("version came from occurrences");
                    ConflictVersion {
                        version: occurrence.version.clone(),
                        file: relative_to(root, &occurrence.file),
                        line: occurrence.line + 1,
                        source: occurrence.source.clone(),
                    }
                })
                .collect(),
        })
        .collect();
    ConflictsSnapshot {
        count,
        files_scanned,
        items,
    }
}

/// Offline diagnostics counts over the already-memoized `project.yaml` /
/// `module.yaml` texts (pure in-memory parsing: no extra file reads, no
/// network, no CLI). Mirrors the editor diagnostics provider's offline family
/// with two deliberate deviations to bound the host's 500 ms call budget:
/// - alias gates are evaluated from the document text only
///   (`completion::text_gate_bool` / `text_feature_version`, same as
///   `check_module_yaml`), not along the apply chain (per-alias IPC reads);
/// - source-folder and directory-stat rules are skipped (`has_source_folder`
///   / `stat` context `None` — each would add per-module `Project::exists`
///   IPC round-trips).
fn collect_diagnostics(
    root: &str,
    read_memo: &dyn Fn(&str) -> Option<String>,
    config_files: &[String],
) -> DiagnosticsSnapshot {
    let mut out = DiagnosticsSnapshot {
        files_checked: 0,
        errors: 0,
        warnings: 0,
        issues: Vec::new(),
    };
    let project_yaml = format!("{}/project.yaml", root.trim_end_matches('/'));
    let project_text = read_memo(&project_yaml);
    let project_modules = project_text
        .as_ref()
        .map(|text| diagnostics_check::parse_project_modules(text));

    // Catalog entries for the module context (root catalog.yaml /
    // libs.versions.toml, memoized — the toml text is already read for the
    // outdated scan).
    let mut catalog_entries: Vec<(String, String)> = Vec::new();
    for (name, extract) in [
        (
            "catalog.yaml",
            &quickfix::catalog_gav_yaml as &dyn Fn(&str) -> Vec<(String, String)>,
        ),
        ("libs.versions.toml", &quickfix::catalog_gav_toml),
    ] {
        let path = format!("{}/{}", root.trim_end_matches('/'), name);
        if let Some(text) = read_memo(&path) {
            for (key, gav) in extract(&text) {
                if !catalog_entries.iter().any(|(existing, _)| *existing == key) {
                    catalog_entries.push((key, gav));
                }
            }
        }
    }

    let mut push = |file: &str, diagnostic: &openidea_plugin::Diagnostic| {
        match diagnostic.severity {
            Severity::Error => out.errors += 1,
            _ => out.warnings += 1,
        }
        if out.issues.len() < DIAGNOSTICS_MAX_ISSUES {
            let severity = match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                _ => "info",
            };
            out.issues.push(DiagnosticEntry {
                file: relative_to(root, file),
                line: diagnostic.range.start.line.saturating_add(1),
                severity: severity.to_string(),
                message: diagnostic.message.chars().take(200).collect(),
            });
        }
    };

    if let Some(text) = project_text.as_deref() {
        out.files_checked += 1;
        for diagnostic in
            diagnostics_check::check_project_yaml_with_context(text, Some(root), None, None)
        {
            push(&project_yaml, &diagnostic);
        }
    }

    for path in config_files {
        if out.files_checked >= DIAGNOSTICS_MAX_FILES {
            break;
        }
        if outdated::config_kind(path) != Some(outdated::ConfigKind::ModuleYaml) {
            continue;
        }
        let Some(text) = read_memo(path) else {
            continue;
        };
        out.files_checked += 1;
        // Module dir relative to the root ("" for the root module).
        let rel = relative_to(root, path);
        let module_dir_rel = rel
            .strip_suffix("/module.yaml")
            .map(str::to_string)
            .unwrap_or_default();
        let dir_abs = if module_dir_rel.is_empty() {
            root.trim_end_matches('/').to_string()
        } else {
            format!("{}/{}", root.trim_end_matches('/'), module_dir_rel)
        };
        let feature_state = |feature: &str| completion::text_gate_bool(&text, feature);
        let compose_version = || completion::text_feature_version(&text, "compose");
        let ctx = diagnostics_check::ModuleContext {
            catalog_entries: &catalog_entries,
            project_modules: project_modules.as_deref(),
            module_dir_rel: Some(&module_dir_rel),
            has_source_folder: None,
            project_root: None,
            module_dir: Some(dir_abs.as_str()),
            read_file: None,
            stat: None,
            cli_version: None,
            find_files: None,
        };
        for diagnostic in diagnostics_check::check_module_yaml_with_context(
            &text,
            &feature_state,
            &compose_version,
            Some(&ctx),
        ) {
            push(path, &diagnostic);
        }
    }
    out
}

/// Production snapshot for an open project: injects the host locale and reads
/// only cached CLI/dependency results from storage (no network, no CLI).
pub fn current_snapshot(project: &Project, root: &str) -> DashboardSnapshot {
    let locale = host::locale();
    let latest = wrappernet::cached_latest_version();
    let cache = outdated::load_cache();
    let root = normalize_root(root);
    let extra = collect_config_files(project, &root);
    let sync = sync_snapshot_for_root(&root);
    let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
    build_snapshot(
        &root,
        &read,
        &extra,
        &locale,
        latest.as_deref(),
        &cache,
        sync,
    )
}

/// Sync section of the snapshot: an in-process table lookup only (`None`
/// record stays untracked; a `NotToolchain` record also reports untracked).
fn sync_snapshot_for_root(root: &str) -> SyncSnapshot {
    match projectstructure::sync_status_for(root) {
        Some(phase) => SyncSnapshot::from_phase(&phase),
        None => SyncSnapshot::untracked(),
    }
}

fn no_project_snapshot(locale: &str) -> DashboardSnapshot {
    let empty = outdated::UpdateCache::new();
    let read = |_path: &str| -> Option<String> { None };
    build_snapshot(
        "",
        &read,
        &[],
        locale,
        None,
        &empty,
        SyncSnapshot::untracked(),
    )
}

// ---------------------------------------------------------------- events ---

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum TabRequest {
    #[serde(rename = "refresh")]
    Refresh,
    #[serde(rename = "open")]
    Open { module: String },
    #[serde(rename = "open-file")]
    OpenFile { file: String, line: u32 },
    #[serde(rename = "sync")]
    Sync,
    #[serde(rename = "check-update")]
    CheckUpdate,
    #[serde(rename = "open-view")]
    OpenView { view: String },
    #[serde(rename = "update-wrapper")]
    UpdateWrapper,
}

fn post_snapshot(key: &str, snapshot: &DashboardSnapshot) -> Result<(), Error> {
    let json = serde_json::to_string(snapshot)
        .map_err(|e| Error::Failed(format!("dashboard snapshot serialization failed: {e}")))?;
    host::post_tab_message(TAB_ID, key, &json)
}

/// Posts a small action-outcome message to the page (`kind: "status"`), so a
/// button click that could not refresh the snapshot never fails silently.
fn post_status(key: &str, ok: bool, text: &str) -> Result<(), Error> {
    let json = serde_json::json!({ "kind": "status", "ok": ok, "text": text }).to_string();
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
/// current project model; `open-file` opens a whitelisted config path at a
/// line; `sync` / `check-update` run the existing command bodies (explicit
/// user click) and post the refreshed snapshot; `open-view` reveals a tool
/// window tab. Other events/messages are ignored.
pub fn handle(
    view: &str,
    event: openidea_plugin::views::ViewEvent,
    ctx: &Invocation,
    cli_notify: &mut cliupdate::NotifyState,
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
        TabRequest::OpenFile { file, line } => {
            open_config_file(ctx, &file, line)?;
        }
        TabRequest::Sync => {
            run_sync(ctx, &message.key)?;
        }
        TabRequest::CheckUpdate => {
            run_check_update(ctx, &message.key, cli_notify)?;
        }
        TabRequest::OpenView { view } => {
            reveal_tool_view(ctx, &view, &message.key)?;
        }
        TabRequest::UpdateWrapper => {
            run_update_wrapper(ctx, &message.key)?;
        }
    }
    Ok(())
}

/// `{"type":"sync"}`: runs the existing `kt-sync-structure` body (it shows
/// its own result notification), then posts the refreshed snapshot so the
/// page's sync status follows. The post happens on both outcomes; a failed
/// sync is visible both as the command's error notification and as the
/// `failed` phase (with reason) in the refreshed snapshot.
fn run_sync(ctx: &Invocation, key: &str) -> Result<(), Error> {
    if ctx.project().is_none() {
        post_status(key, false, "kt-sync-structure needs an open project window")?;
        return Ok(());
    }
    let result = projectstructure::sync_command(ctx);
    if let Err(error) = &result {
        eprintln!("[kc-dashboard] sync action failed: {error}");
    }
    post_refreshed_snapshot(ctx, key)?;
    Ok(())
}

/// `{"type":"check-update"}`: runs the existing `kt-check-cli-update` body
/// (forced check, own result notification including failures), then posts the
/// refreshed snapshot (fresh CLI-latest cache) plus a status line.
fn run_check_update(
    ctx: &Invocation,
    key: &str,
    cli_notify: &mut cliupdate::NotifyState,
) -> Result<(), Error> {
    if ctx.project().is_none() {
        post_status(
            key,
            false,
            "kt-check-cli-update needs an open project window",
        )?;
        return Ok(());
    }
    let result = cliupdate::check_command(ctx, None, cli_notify);
    match &result {
        Ok(summary) => post_status(key, true, summary.as_deref().unwrap_or("done"))?,
        Err(error) => {
            eprintln!("[kc-dashboard] check-update action failed: {error}");
            post_status(key, false, &error.to_string())?;
        }
    }
    post_refreshed_snapshot(ctx, key)?;
    Ok(())
}

/// `{"type":"update-wrapper"}`: runs the existing `kt-update-wrapper` body on
/// the explicit user click — it fetches the latest stable pin, shows its own
/// confirm dialog (cancel leaves both scripts untouched), rewrites the
/// wrapper scripts and notifies the outcome. Afterwards the refreshed
/// snapshot (updated wrapper pins) plus a status line are posted, so a
/// cancelled or failed update is never silent on the page.
fn run_update_wrapper(ctx: &Invocation, key: &str) -> Result<(), Error> {
    if ctx.project().is_none() {
        post_status(key, false, "kt-update-wrapper needs an open project window")?;
        return Ok(());
    }
    let result = cliupdate::update_wrapper_command(ctx, None);
    match &result {
        // `Some` = performed (updated or already up to date, notified);
        // `None` = not performed (cancelled confirm, refused file, failed
        // fetch — all already notified/warned by the command body).
        Ok(Some(summary)) => post_status(key, true, summary)?,
        Ok(None) => post_status(key, false, "wrapper scripts were not updated")?,
        Err(error) => {
            eprintln!("[kc-dashboard] update-wrapper action failed: {error}");
            post_status(key, false, &error.to_string())?;
        }
    }
    post_refreshed_snapshot(ctx, key)?;
    Ok(())
}

/// Rebuilds and posts the snapshot for the invocation's project (used after
/// button actions; falls back to the empty snapshot without a project).
fn post_refreshed_snapshot(ctx: &Invocation, key: &str) -> Result<(), Error> {
    let snapshot = match ctx.project() {
        Some(project) => {
            let root = project.root().ok().unwrap_or_default();
            current_snapshot(&project, &root)
        }
        None => no_project_snapshot(&host::locale()),
    };
    post_snapshot(key, &snapshot)
}

/// `{"type":"open-view"}`: brings the declared tool window tab to the front
/// and asks the host to re-render it (same channel the `kt-show-modules` /
/// `kt-show-dependency-tree` commands use). `"dependencies"` and the legacy
/// `"deps"` alias both target the Kotlin Dependencies tab. Unknown view names
/// are ignored; every handled request posts a status line back to the page so
/// a reveal failure (or a missing project) is never silent.
fn reveal_tool_view(ctx: &Invocation, view: &str, key: &str) -> Result<(), Error> {
    let (target, label) = match view {
        "modules" => (moduletree::VIEW_ID, "Kotlin Modules"),
        "dependencies" | "deps" => (depview::VIEW_ID, "Kotlin Dependencies"),
        "show" => (showview::VIEW_ID, "Kotlin Show"),
        _ => return Ok(()),
    };
    if ctx.project().is_none() {
        post_status(key, false, "open-view needs an open project window")?;
        return Ok(());
    }
    match host::reveal_view(target) {
        Ok(()) => {
            host::refresh_view(target);
            post_status(key, true, &format!("opened {label}"))?;
        }
        Err(error) => {
            eprintln!("[kc-dashboard] open-view action failed: {error}");
            post_status(key, false, &error.to_string())?;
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

/// Opens a whitelisted config file (`project.yaml`, a model module's
/// `module.yaml`, or an existing `libs.versions.toml` under the root) at a
/// 1-based line from the page. Any other value — `..`, absolute paths,
/// unknown files — is ignored, like [`open_module`].
fn open_config_file(ctx: &Invocation, file: &str, line: u32) -> Result<(), Error> {
    if line == 0 {
        return Ok(());
    }
    let Some(project) = ctx.project() else {
        return Ok(());
    };
    let root = normalize_root(&project.root().ok().unwrap_or_default());
    let rel = file.replace('\\', "/");
    // No absolute paths and no `..` components: the page never picks the
    // file's location, the snapshot's whitelist does.
    if rel.starts_with('/') || rel.split('/').any(|part| part == "..") {
        return Ok(());
    }
    let wanted = format!("{}/{}", root.trim_end_matches('/'), rel);
    let mut allowed: Vec<String> = vec![format!("{}/project.yaml", root.trim_end_matches('/'))];
    let read = |path: &str| project.read_file(&path.replace('\\', "/")).ok();
    let model = model::read_project(&root, &read);
    for module in &model.modules {
        allowed.push(module_yaml_path(&root, module));
    }
    let is_catalog =
        rel.rsplit('/').next() == Some("libs.versions.toml") && read(&wanted).is_some();
    if !allowed.contains(&wanted) && !is_catalog {
        return Ok(());
    }
    host::open_location(&wanted, line - 1, 0)?;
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
        let snapshot = build_snapshot(
            "/proj",
            &read,
            &[],
            "zh-CN",
            Some("0.16.0"),
            &cache,
            SyncSnapshot::untracked(),
        );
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
        // No conflicts in the fixture: ktor and org.example:lib each appear
        // with a single concrete version.
        assert_eq!(snapshot.conflicts.count, 0);
        assert_eq!(snapshot.conflicts.files_scanned, 3);
        assert!(snapshot.conflicts.items.is_empty());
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
            "\"version\":4",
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
        let snapshot = build_snapshot(
            "/proj",
            &read,
            &[],
            "en",
            None,
            &empty,
            SyncSnapshot::untracked(),
        );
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
        let snapshot = build_snapshot(
            "C:/plain",
            &none,
            &[],
            "en",
            Some("0.16.0"),
            &empty,
            SyncSnapshot::untracked(),
        );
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
            SyncSnapshot::untracked(),
        );
        assert!(
            counter.borrow().values().all(|count| *count == 1),
            "each path must be read once: {:?}",
            counter.borrow()
        );
    }

    #[test]
    fn build_snapshot_lists_dependency_conflicts_with_locations() {
        let read = files(&[
            ("/proj/project.yaml", "modules: [//app, //lib]\n"),
            (
                "/proj/app/module.yaml",
                "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n  - $libs.shared\n  - $compose.runtime\n",
            ),
            (
                "/proj/lib/module.yaml",
                "product: jvm/lib\ndependencies:\n  - g:a:2.0.0\n  - g:b:9.9.9\n  - g:dyn:1.+\n",
            ),
            (
                "/proj/libs.versions.toml",
                "[versions]\nshared = \"3.0.0\"\n\n[libraries]\nshared = { module = \"g:b\", version.ref = \"shared\" }\n",
            ),
        ]);
        let snapshot = build_snapshot(
            "/proj",
            &read,
            &[],
            "en",
            None,
            &outdated::UpdateCache::new(),
            SyncSnapshot::untracked(),
        );
        // g:a (literal 1.0.0 vs 2.0.0) and g:b (catalog 3.0.0 vs literal
        // 9.9.9) conflict; g:dyn (range) and $compose.runtime are skipped.
        assert_eq!(snapshot.conflicts.count, 2);
        assert_eq!(snapshot.conflicts.files_scanned, 3);
        assert_eq!(snapshot.conflicts.items.len(), 2);

        let on_a = &snapshot.conflicts.items[0];
        assert_eq!(on_a.artifact, "g:a");
        let a_versions: Vec<(&str, &str, u32)> = on_a
            .versions
            .iter()
            .map(|v| (v.version.as_str(), v.file.as_str(), v.line))
            .collect();
        assert_eq!(
            a_versions,
            vec![
                ("1.0.0", "app/module.yaml", 3),
                ("2.0.0", "lib/module.yaml", 3)
            ]
        );

        let on_b = &snapshot.conflicts.items[1];
        assert_eq!(on_b.artifact, "g:b");
        assert_eq!(on_b.versions.len(), 2);
        assert_eq!(on_b.versions[0].version, "3.0.0");
        // The catalog occurrence points at the module.yaml reference line;
        // the source label is the resolved [versions] key.
        assert_eq!(on_b.versions[0].file, "app/module.yaml");
        assert_eq!(on_b.versions[0].line, 4);
        assert_eq!(on_b.versions[0].source, "shared");
        assert_eq!(on_b.versions[1].version, "9.9.9");
        assert_eq!(on_b.versions[1].file, "lib/module.yaml");

        let json = serde_json::to_string(&snapshot).unwrap();
        for field in [
            "\"conflicts\":{\"count\":2",
            "\"artifact\":\"g:a\"",
            "\"source\":\"shared\"",
        ] {
            assert!(
                json.contains(field),
                "snapshot JSON missing {field}: {json}"
            );
        }
        let round_trip: DashboardSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(round_trip, snapshot);
    }

    fn dashboard_mock() -> MockHost {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "storage",
            "net:cache-redirector.jetbrains.com",
            "net:artifacts-caching-proxy.aws.intellij.net",
        ]);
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
    fn sync_snapshot_from_phase_variants_serialize() {
        let untracked = SyncSnapshot::untracked();
        assert!(!untracked.tracked);
        assert_eq!(untracked.phase, None);

        let pending = SyncSnapshot::from_phase(&projectstructure::SyncPhase::Pending);
        assert!(pending.tracked);
        assert_eq!(pending.phase.as_deref(), Some("pending"));
        assert_eq!(pending.modules, None);
        assert_eq!(pending.reason, None);

        let synced = SyncSnapshot::from_phase(&projectstructure::SyncPhase::Synced { modules: 3 });
        assert_eq!(synced.phase.as_deref(), Some("synced"));
        assert_eq!(synced.modules, Some(3));

        let failed = SyncSnapshot::from_phase(&projectstructure::SyncPhase::Failed {
            modules: 2,
            reason: "boom".into(),
        });
        assert_eq!(failed.phase.as_deref(), Some("failed"));
        assert_eq!(failed.modules, Some(2));
        assert_eq!(failed.reason.as_deref(), Some("boom"));

        let json = serde_json::to_string(&failed).unwrap();
        assert!(json.contains("\"tracked\":true"));
        assert!(json.contains("\"phase\":\"failed\""));
        assert!(json.contains("\"reason\":\"boom\""));
    }

    #[test]
    fn build_snapshot_counts_offline_diagnostics_and_carries_sync_status() {
        let read = files(&[
            ("/proj/project.yaml", "modules:\n  - //app\n  - //lib\n"),
            ("/proj/app/module.yaml", "product: web/app\nbogus: 1\n"),
            ("/proj/lib/module.yaml", "product: jvm/lib\n"),
        ]);
        let sync = SyncSnapshot::from_phase(&projectstructure::SyncPhase::Synced { modules: 2 });
        let snapshot = build_snapshot(
            "/proj",
            &read,
            &[],
            "en",
            None,
            &outdated::UpdateCache::new(),
            sync,
        );
        assert_eq!(snapshot.sync.phase.as_deref(), Some("synced"));
        assert_eq!(snapshot.sync.modules, Some(2));
        assert!(snapshot.sync.tracked);

        let diag = &snapshot.diagnostics;
        assert!(
            diag.errors >= 1,
            "expected the illegal product type error: {diag:?}"
        );
        assert!(diag.files_checked >= 2);
        let first = diag
            .issues
            .iter()
            .find(|issue| issue.severity == "error")
            .expect("illegal product type listed as an error issue");
        assert_eq!(first.file, "app/module.yaml");
        assert_eq!(first.line, 1);
        assert!(first.message.contains("web/app"));
        // The unknown key on the same file shows up as a warning entry.
        assert!(
            diag.warnings >= 1,
            "expected the unknown-key warning: {diag:?}"
        );

        let json = serde_json::to_string(&snapshot).unwrap();
        for field in ["\"diagnostics\"", "\"filesChecked\"", "\"sync\":{"] {
            assert!(
                json.contains(field),
                "snapshot JSON missing {field}: {json}"
            );
        }
    }

    #[test]
    fn build_snapshot_diagnostics_reads_no_extra_paths() {
        // Diagnostics must reuse the snapshot's memoized reads: run the
        // counting-reader test scenario again and confirm every path is still
        // read exactly once.
        let counter = std::cell::RefCell::new(BTreeMap::<String, usize>::new());
        let read = |path: &str| -> Option<String> {
            *counter.borrow_mut().entry(path.to_string()).or_insert(0) += 1;
            Some("product: jvm/app\n".to_string())
        };
        let sync = SyncSnapshot::from_phase(&projectstructure::SyncPhase::Pending);
        let _ = build_snapshot(
            "/proj",
            &read,
            &[
                "/proj/module.yaml".into(),
                "/proj/libs.versions.toml".into(),
            ],
            "en",
            None,
            &outdated::UpdateCache::new(),
            sync,
        );
        assert!(
            counter.borrow().values().all(|count| *count == 1),
            "diagnostics must not re-read paths: {:?}",
            counter.borrow()
        );
    }

    #[test]
    fn sync_message_runs_the_sync_body_and_posts_the_updated_snapshot() {
        let _guard = projectstructure::sync_state_test_lock().lock();
        projectstructure::reset_sync_state_for_tests();
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "storage",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"sync"}"#),
            &mock.invocation(),
        )
        .unwrap();
        // The sync body ran: the structure contribution was applied and the
        // status bar shows the synced phase.
        assert!(mock.project_structure().is_some());
        assert!(
            mock.status_items()
                .values()
                .any(|item| item.text == "Sync 1")
        );
        // The page got the refreshed snapshot with the synced phase.
        let messages = mock.tab_messages();
        let snapshot = messages
            .iter()
            .filter_map(|(_, _, text)| serde_json::from_str::<DashboardSnapshot>(text).ok())
            .next_back()
            .expect("sync posts the refreshed snapshot");
        assert_eq!(snapshot.sync.phase.as_deref(), Some("synced"));
        assert_eq!(snapshot.sync.modules, Some(1));
        assert_eq!(mock.fetches(), 0);
        projectstructure::reset_sync_state_for_tests();
    }

    #[test]
    fn sync_message_without_project_posts_failure_status() {
        let _guard = projectstructure::sync_state_test_lock().lock();
        projectstructure::reset_sync_state_for_tests();
        let mock = MockHost::install();
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"sync"}"#),
            &mock.invocation(),
        )
        .unwrap();
        let messages = mock.tab_messages();
        assert_eq!(messages.len(), 1);
        let status: serde_json::Value = serde_json::from_str(&messages[0].2).unwrap();
        assert_eq!(status["kind"], "status");
        assert_eq!(status["ok"], false);
        projectstructure::reset_sync_state_for_tests();
    }

    #[test]
    fn check_update_message_runs_the_forced_check_and_posts_snapshot() {
        let mock = dashboard_mock();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let counter = calls.clone();
        mock.on_fetch(move |_req| {
            counter.set(counter.get() + 1);
            Err(openidea_plugin::Error::Failed("offline".into()))
        });
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"check-update"}"#),
            &mock.invocation(),
        )
        .unwrap();
        // The forced check reached the network once; the mock fetch fails, so
        // the existing command body shows its failure notification.
        assert!(calls.get() >= 1, "check-update must trigger the CLI fetch");
        assert!(!mock.project_notifications().is_empty());
        let messages = mock.tab_messages();
        assert!(
            messages
                .iter()
                .any(|(_, _, text)| serde_json::from_str::<DashboardSnapshot>(text).is_ok())
        );
    }

    #[test]
    fn open_view_message_reveals_tool_views_and_ignores_unknown_names() {
        let mock = dashboard_mock();
        let mut m = crate::Main::default();
        let cases = [
            (
                r#"{"type":"open-view","view":"modules"}"#,
                "opened Kotlin Modules",
            ),
            (
                r#"{"type":"open-view","view":"dependencies"}"#,
                "opened Kotlin Dependencies",
            ),
            // Legacy page payload (old cached page sending "deps") still works.
            (
                r#"{"type":"open-view","view":"deps"}"#,
                "opened Kotlin Dependencies",
            ),
            (
                r#"{"type":"open-view","view":"show"}"#,
                "opened Kotlin Show",
            ),
        ];
        for (text, expected_status) in cases {
            m.handle(
                TAB_ID,
                ViewEvent::from_tab_message(TAB_KEY, text),
                &mock.invocation(),
            )
            .unwrap();
            let messages = mock.tab_messages();
            let last: serde_json::Value =
                serde_json::from_str(&messages.last().expect("status posted").2).unwrap();
            assert_eq!(last["kind"], "status", "{text}");
            assert_eq!(last["ok"], true, "{text}");
            assert_eq!(last["text"], expected_status, "{text}");
        }
        assert_eq!(
            mock.revealed_views(),
            vec![
                moduletree::VIEW_ID,
                depview::VIEW_ID,
                depview::VIEW_ID,
                showview::VIEW_ID,
            ]
        );
        assert_eq!(
            mock.refreshed_views(),
            vec![
                moduletree::VIEW_ID,
                depview::VIEW_ID,
                depview::VIEW_ID,
                showview::VIEW_ID,
            ]
        );
        // Unknown / malformed names are still ignored without any feedback.
        let before = mock.tab_messages().len();
        for text in [
            r#"{"type":"open-view","view":"../editor"}"#,
            r#"{"type":"open-view","view":""}"#,
            r#"{"type":"open-view","view":"nope"}"#,
        ] {
            m.handle(
                TAB_ID,
                ViewEvent::from_tab_message(TAB_KEY, text),
                &mock.invocation(),
            )
            .unwrap();
        }
        assert_eq!(mock.tab_messages().len(), before);
        assert!(mock.fetches() == 0);
    }

    #[test]
    fn open_view_message_without_project_posts_failure_status() {
        let mock = MockHost::install();
        mock.set_project_root(None);
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"open-view","view":"modules"}"#),
            &mock.invocation(),
        )
        .unwrap();
        let messages = mock.tab_messages();
        assert_eq!(messages.len(), 1);
        let status: serde_json::Value = serde_json::from_str(&messages[0].2).unwrap();
        assert_eq!(status["kind"], "status");
        assert_eq!(status["ok"], false);
        assert!(mock.revealed_views().is_empty());
    }

    #[test]
    fn open_file_message_opens_whitelisted_config_paths_only() {
        let mock = dashboard_mock();
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(
                TAB_KEY,
                r#"{"type":"open-file","file":"project.yaml","line":2}"#,
            ),
            &mock.invocation(),
        )
        .unwrap();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(
                TAB_KEY,
                r#"{"type":"open-file","file":"app/module.yaml","line":3}"#,
            ),
            &mock.invocation(),
        )
        .unwrap();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(
                TAB_KEY,
                r#"{"type":"open-file","file":"libs.versions.toml","line":2}"#,
            ),
            &mock.invocation(),
        )
        .unwrap();
        for bad in [
            r#"{"type":"open-file","file":"../outside.yaml","line":1}"#,
            r#"{"type":"open-file","file":"../libs.versions.toml","line":1}"#,
            r#"{"type":"open-file","file":"/proj/libs.versions.toml","line":1}"#,
            r#"{"type":"open-file","file":"sub/libs.versions.toml","line":1}"#,
            r#"{"type":"open-file","file":"unknown.yaml","line":1}"#,
            r#"{"type":"open-file","file":"project.yaml","line":0}"#,
            r#"{"type":"open-file","file":"","line":1}"#,
        ] {
            m.handle(
                TAB_ID,
                ViewEvent::from_tab_message(TAB_KEY, bad),
                &mock.invocation(),
            )
            .unwrap();
        }
        assert_eq!(
            mock.opened_locations(),
            vec![
                ("/proj/project.yaml".to_string(), 1, 0),
                ("/proj/app/module.yaml".to_string(), 2, 0),
                ("/proj/libs.versions.toml".to_string(), 1, 0),
            ]
        );
    }

    #[test]
    fn build_snapshot_outdated_entries_carry_clickable_source_locations() {
        let mut cache = outdated::UpdateCache::new();
        cache.insert("io.ktor:ktor-client-core".into(), info("1.2.0"));
        cache.insert("org.example:lib".into(), info("2.5.0"));
        let read = files(&[
            ("/proj/project.yaml", "modules:\n  - //app\n"),
            (
                "/proj/app/module.yaml",
                "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:1.0.0\n  - $libs.sample\n",
            ),
            (
                "/proj/libs.versions.toml",
                "[versions]\nsample = \"2.0.0\"\n[libraries]\nsample = { module = \"org.example:lib\", version.ref = \"sample\" }\n",
            ),
        ]);
        let snapshot = build_snapshot(
            "/proj",
            &read,
            &[],
            "en",
            None,
            &cache,
            SyncSnapshot::untracked(),
        );
        // Literal module.yaml dependency: the entry points at its own line.
        let ktor = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.coordinate.as_deref() == Some("io.ktor:ktor-client-core"))
            .expect("literal dependency entry");
        assert_eq!(ktor.file, "app/module.yaml");
        assert_eq!(ktor.target_file, "app/module.yaml");
        assert_eq!(ktor.line, 3, "1-based line of the dependency entry");
        // Catalog reference: the entry points at the `[versions]` entry in
        // libs.versions.toml, not at the module.yaml reference token.
        let catalog_ref = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.module.as_deref() == Some("app") && entry.label == "sample")
            .expect("module.yaml catalog reference entry");
        assert_eq!(catalog_ref.target_file, "libs.versions.toml");
        assert_eq!(catalog_ref.line, 2, "1-based line of the [versions] entry");
        // The catalog's own scan of libs.versions.toml resolves to the same
        // location.
        let toml_entry = snapshot
            .outdated
            .entries
            .iter()
            .find(|entry| entry.file == "libs.versions.toml")
            .expect("toml entry");
        assert_eq!(toml_entry.target_file, "libs.versions.toml");
        assert_eq!(toml_entry.line, 2);
        let json = serde_json::to_string(&snapshot).unwrap();
        assert!(
            json.contains("\"targetFile\":\"libs.versions.toml\""),
            "{json}"
        );
        assert!(json.contains("\"line\":3"), "{json}");
    }

    fn wrapper_update_mock(latest: &str, sha: &str) -> MockHost {
        use openidea_plugin::HttpResponse;
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product: jvm/app\n");
        mock.add_file(
            "/proj/kotlin.bat",
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n",
        );
        mock.add_file("/proj/kotlin", "#!/bin/sh\nkotlin_cli_version=0.15.0\n");
        let repo = wrappernet::distribution_repo_url();
        let meta_url = wrappernet::metadata_url(repo);
        let sha_url = wrappernet::sha_url(repo, latest);
        let meta = format!(
            "<versions><version>0.15.0</version><version>{latest}-dev-1</version><version>{latest}</version></versions>"
        );
        let sha_body = format!("{sha}\n");
        mock.on_fetch(move |req: &openidea_plugin::HttpRequest| {
            if req.url == meta_url {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: meta.clone().into_bytes(),
                })
            } else if req.url == sha_url {
                Ok(HttpResponse {
                    status: 200,
                    headers: Vec::new(),
                    body: sha_body.clone().into_bytes(),
                })
            } else {
                Err(openidea_plugin::Error::Denied("net".into()))
            }
        });
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        mock
    }

    fn wrapper_test_sha() -> String {
        "abcdef0123456789".repeat(4)
    }

    #[test]
    fn update_wrapper_message_confirms_writes_scripts_and_posts_snapshot() {
        let sha = wrapper_test_sha();
        let mock = wrapper_update_mock("0.16.0", &sha);
        mock.answer_next_prompt(Some(&["ok"]));
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"update-wrapper"}"#),
            &mock.invocation(),
        )
        .unwrap();
        // The wrapper scripts were rewritten with the new pin.
        let project = mock.invocation().project().expect("project");
        let bat = project.read_file("/proj/kotlin.bat").expect("bat");
        let sh = project.read_file("/proj/kotlin").expect("sh");
        assert!(bat.contains("set kotlin_cli_version=0.16.0"), "{bat}");
        assert!(sh.contains("kotlin_cli_version=0.16.0"), "{sh}");
        assert!(!mock.project_notifications().is_empty());
        // The page got a status line and the refreshed snapshot with the new
        // wrapper pin.
        let messages = mock.tab_messages();
        assert!(messages.iter().any(|(_, _, text)| {
            serde_json::from_str::<serde_json::Value>(text)
                .ok()
                .is_some_and(|v| v["kind"] == "status" && v["ok"] == true)
        }));
        let snapshot = messages
            .iter()
            .filter_map(|(_, _, text)| serde_json::from_str::<DashboardSnapshot>(text).ok())
            .next_back()
            .expect("update-wrapper posts the refreshed snapshot");
        assert_eq!(snapshot.wrapper.bat.version.as_deref(), Some("0.16.0"));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
    }

    #[test]
    fn update_wrapper_message_cancel_keeps_files_and_posts_status() {
        let sha = wrapper_test_sha();
        let mock = wrapper_update_mock("0.16.0", &sha);
        // Unscripted prompt -> confirm dismissed (false).
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"update-wrapper"}"#),
            &mock.invocation(),
        )
        .unwrap();
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/kotlin.bat").expect("bat"),
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n"
        );
        assert_eq!(
            project.read_file("/proj/kotlin").expect("sh"),
            "#!/bin/sh\nkotlin_cli_version=0.15.0\n"
        );
        // Not silent: a "not updated" status line still reaches the page.
        let messages = mock.tab_messages();
        assert!(messages.iter().any(|(_, _, text)| {
            serde_json::from_str::<serde_json::Value>(text)
                .ok()
                .is_some_and(|v| v["kind"] == "status" && v["ok"] == false)
        }));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
    }

    #[test]
    fn update_wrapper_message_network_failure_reports_and_writes_nothing() {
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
            "net:cache-redirector.jetbrains.com",
        ]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/kotlin.bat",
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n",
        );
        mock.on_fetch(|_req| Err(openidea_plugin::Error::Failed("offline".into())));
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
        let mut m = crate::Main::default();
        m.handle(
            TAB_ID,
            ViewEvent::from_tab_message(TAB_KEY, r#"{"type":"update-wrapper"}"#),
            &mock.invocation(),
        )
        .unwrap();
        assert!(
            mock.project_notifications()
                .iter()
                .any(|(_, n)| n.notification.body.contains("CLI update check failed"))
        );
        let messages = mock.tab_messages();
        assert!(messages.iter().any(|(_, _, text)| {
            serde_json::from_str::<serde_json::Value>(text)
                .ok()
                .is_some_and(|v| v["kind"] == "status" && v["ok"] == false)
        }));
        let project = mock.invocation().project().expect("project");
        assert_eq!(
            project.read_file("/proj/kotlin.bat").expect("bat"),
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n"
        );
        wrappernet::reset_session_cache();
        completion::reset_cli_version_cache();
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
        assert!(page.contains("\"open-file\""));
        assert!(page.contains("\"sync\""));
        assert!(page.contains("\"check-update\""));
        assert!(page.contains("\"update-wrapper\""));
        assert!(page.contains("\"open-view\""));
        assert!(page.contains("\"dependencies\""));
        // The dependency-tree button sends the canonical "dependencies" view
        // name directly (no legacy "deps" remap needed on the page).
        assert!(page.contains("runAction(\"open-view\", \"dependencies\")"));
        assert!(!page.contains("runAction(\"open-view\", \"deps\")"));
        assert!(page.contains("\"show\""));
        assert!(page.contains("actUpdateWrapper"));
        assert!(page.contains("actShow"));
        assert!(page.contains("outdatedHint"));
        assert!(page.contains("targetFile"));
        // Dependency conflicts card + section, bilingual and clickable.
        assert!(page.contains("conflictsTitle"));
        assert!(page.contains("conflictsSection"));
        assert!(page.contains("conflictsHint"));
        assert!(page.contains("conflictsOk"));
        assert!(page.contains("noConflictsBody"));
        assert!(page.contains("snap.conflicts"));
        assert!(page.contains("value.version === 4"));
        assert!(page.contains("renderConflicts"));
        assert!(page.contains("dataset.theme"));
    }
}
