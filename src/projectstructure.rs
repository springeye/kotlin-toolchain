//! Project Structure sync (parity #4 items 7–8, upstream
//! l0ng-ai/openidea#12098 route): map the Kotlin Toolchain `module.yaml`
//! model onto the host's Project Structure API (`Project::set_structure`,
//! wit `openidea:plugin@1.24.0` project-structure interface) and apply it
//! automatically: once on the first config-file open in a project (there is
//! no `project-opened` event kind — wit events.wit:18-27 variant list, so the
//! first `file-opened` of a project.yaml/module.yaml stands in for it, and
//! `editor-focused` on a config file covers tabs the host restored without a
//! `file-opened` event), and save-debounced (2 s, `host::schedule` re-arming
//! one timer id) after each project.yaml/module.yaml save. The manual
//! `kt-sync-structure` command stays as an explicit escape hatch.
//!
//! The mapping is a pure function over the same injected-read model the rest
//! of the plugin uses (`model::read_project`), so it is unit-testable without
//! a host; the apply path wires `project.read_file` in and calls
//! `Project::set_structure`.
//!
//! Module JDKs: wit module-settings.jdk must be "the path of a JDK
//! `build.sdks(kind: "jdk")` lists, else `invalid`" — so JDK paths come from
//! `Project::sdks` (API 1.21, requires the `build.read` capability). We
//! match the module's `settings.jvm.jdk.version` against the listed JDK
//! versions (prefer the active SDK); when nothing matches, `jdk` stays
//! `None` and the language level keeps carrying the version. A rejected
//! `set` retries once with the JDKs stripped (wit `set`: an unknown scope or
//! JDK is `invalid` and changes nothing).
//!
//! Coverage (what wit Structure can express):
//! - modules: path, jdk (from `settings.jvm.jdk.version`), language-level
//!   (same value — the CLI models a single JDK version, so it doubles as the
//!   language level; `settings.jvm.release` is NOT a language level), module
//!   dependencies (kind=module, scope=compile, exported per `: exported`).
//! - roots: every module contributes `<module>/src` (source) and
//!   `<module>/test` (test) — the CLI's generated layout (generators/
//!   kotlin-toolchain.toml mirrors `kotlin init` output). Platform variant
//!   fragment folders (src@jvm, test@android …) are listed as extra roots.
//! - excluded: none (module.yaml has no exclude key).
//! - libraries: deliberately EMPTY (maintainer decision Q10): external
//!   dependencies (Maven coordinates, `$catalog.*`/`$libs.*` refs) are NOT
//!   mapped — a wit `library.classes` needs jar paths that only exist after
//!   a build, which this static, offline mapping must not assume. Documented
//!   as a known limitation in README and CHANGELOG; the gap analysis stays
//!   in `unmapped`. TODO: map built jars once a build-status surface exists.
//!
//! Known expressiveness gaps collected for the upstream feedback list (see
//! `MappingReport`): external Maven/catalog dependencies have no offline jar
//! path so they cannot become `library` entries; per-platform fragment
//! dependencies (`dependencies@jvm`) collapse to one flat module dependency
//! list with no platform scoping; source-set granularity inside a fragment
//! (jvm+android common code split) is not modeled — the wit Structure is a
//! flat roots+modules list with no fragment/platform dimension.

use crate::model::{ToolchainModule, read_project};
use openidea_plugin::{
    NotificationAction, NotificationLevel, Project, ProjectStructure, SdkInfo, StatusItem,
    StructureDependency, StructureLibrary, StructureModule, host,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// Everything the mapper learned while building one structure, for the
/// command's user-facing report and the PR's coverage analysis.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MappingReport {
    pub structure: ProjectStructure,
    /// `<module dir>/src` style source roots pushed into the structure.
    pub source_roots: Vec<String>,
    /// `<module dir>/test` style test roots.
    pub test_roots: Vec<String>,
    /// Module-to-module dependency edges mapped (kind "module").
    pub module_deps: usize,
    /// Modules whose `jdk` was filled with a `Project::sdks`-listed path.
    pub jdk_modules: usize,
    /// Dependency items left unmapped, with the reason (catalog/Maven, BOM,
    /// platform-scoped fragments …). Feeds the upstream expressiveness list.
    pub unmapped: Vec<String>,
    /// Human-readable notes shown by the command.
    pub notes: Vec<String>,
}

/// Settings.jvm jdk.version extraction: the minimal text probe of the
/// `settings:` block, matching the flat layout `settings: {jvm: {jdk: …}}`
/// or the indented block form. Returns the major version as a string.
fn jdk_version_of(module_text: &str) -> Option<String> {
    let mut in_settings = false;
    let mut in_jvm = false;
    let mut in_jdk = false;
    for line in module_text.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if trimmed.starts_with("settings:") {
            in_settings = true;
            // Flow form: `settings: {jvm: {jdk: {version: 21}}}` — the whole
            // mapping sits on one line, no nested lines follow.
            if let Some(pos) = trimmed.find("jdk:") {
                if let Some(v) = inline_version(&trimmed[pos + 4..]) {
                    return Some(v);
                }
            }
            continue;
        }
        if !in_settings {
            continue;
        }
        // A sibling top-level key ends the settings block.
        if indent == 0 && trimmed.contains(':') && !trimmed.starts_with("settings:") {
            in_settings = false;
            in_jvm = false;
            in_jdk = false;
            continue;
        }
        if trimmed.starts_with("jvm:") {
            in_jvm = true;
            continue;
        }
        if in_jvm {
            if trimmed.starts_with("jdk:") {
                in_jdk = true;
                // Inline form: `jdk: {version: 17}` or `jdk: 17`
                let rest = trimmed["jdk:".len()..].trim();
                if let Some(v) = inline_version(rest) {
                    return Some(v);
                }
                continue;
            }
            if indent == 0 {
                in_jvm = false;
            }
        }
        if in_jdk {
            if let Some(rest) = trimmed.strip_prefix("version:") {
                let v = rest.trim();
                if !v.is_empty() {
                    return Some(v.to_string());
                }
            }
            // Another key at jdk's level ends the jdk block.
            if trimmed.contains(':') && !trimmed.starts_with("version:") {
                in_jdk = false;
            }
        }
    }
    None
}

/// Inline `jdk: 17` / `jdk: {version: 17}` values.
fn inline_version(rest: &str) -> Option<String> {
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    if rest.starts_with('{') {
        let inner = rest.trim_end_matches('}');
        for part in inner.split(',') {
            let part = part.trim().trim_start_matches('{').trim_end_matches('}');
            if let Some(val) = part.strip_prefix("version:") {
                return Some(val.trim().to_string());
            }
        }
        return None;
    }
    Some(rest.trim_end_matches(',').to_string())
}

/// Dependency items of one module.yaml text: scalars under `dependencies:`
/// and `test-dependencies:`. Understands list-item (`- item`) and flow-list
/// (`[a, b]`) forms; platform variants (`dependencies@jvm:`) are folded in
/// with their scope noted in the item text (kept simple: same list).
fn dependency_items(module_text: &str) -> Vec<(String, bool)> {
    // bool = is test scope
    let mut items = Vec::new();
    let mut current: Option<bool> = None;
    for line in module_text.lines() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        if indent == 0 {
            if let Some(rest) = trimmed.strip_prefix("dependencies:") {
                let rest = rest.trim();
                current = Some(false);
                if rest.starts_with('[') {
                    for item in flow_items(rest) {
                        items.push((item, false));
                    }
                    current = None;
                }
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("test-dependencies:") {
                let rest = rest.trim();
                current = Some(true);
                if rest.starts_with('[') {
                    for item in flow_items(rest) {
                        items.push((item, true));
                    }
                    current = None;
                }
                continue;
            }
            if trimmed.contains(':') && !trimmed.starts_with('#') {
                current = None;
                continue;
            }
        }
        if let Some(test) = current {
            let Some(item) = trimmed.strip_prefix("- ") else {
                continue;
            };
            let item = item.trim().to_string();
            // Strip quotes
            let item = item
                .trim_start_matches('"')
                .trim_end_matches('"')
                .trim_start_matches('\'')
                .trim_end_matches('\'')
                .to_string();
            if !item.is_empty() {
                items.push((item, test));
            }
        }
    }
    items
}

fn flow_items(s: &str) -> Vec<String> {
    s.trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .map(|p| {
            p.trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// Map the module dependency item string to a wit module dependency target:
/// `module:<name>` and `//<name>` are in-project module refs; everything
/// else (Maven coords, `$catalog.*`, `$libs.*`, `bom:`, `.alias`) is external
/// and only counted as unmapped.
enum DepKind {
    Module(String),
    External(&'static str),
}

/// Module ref text after the `module:` / `//` prefix, with any official
/// scope/export suffix (`: exported`, `: compile-only`, `: runtime-only`,
/// with or without a following space) dropped: module names cannot contain
/// ':', so the target is the part before the first ':'.
fn dep_target(rest: &str) -> String {
    rest.split(':').next().unwrap_or(rest).trim().to_string()
}

fn classify_dep(item: &str) -> DepKind {
    let item = item.trim();
    if let Some(m) = item.strip_prefix("module:") {
        return DepKind::Module(dep_target(m));
    }
    if let Some(m) = item.strip_prefix("//") {
        return DepKind::Module(dep_target(m));
    }
    if item.starts_with("$catalog.") || item.starts_with("$libs.") {
        return DepKind::External("catalog reference");
    }
    if item.starts_with("bom:") {
        return DepKind::External("bom import");
    }
    if item.starts_with(".") && !item.starts_with("//") && item.len() > 1 && !item.starts_with("./")
    {
        return DepKind::External("version catalog alias");
    }
    if item.contains(':') && item.matches(':').count() >= 2 {
        return DepKind::External("Maven coordinates");
    }
    DepKind::External("Maven shorthand or unknown")
}

/// Resolve a module ref target (`lib`, `//shared`) to the target module's
/// project-relative path as the wit API expects (`target` = another module's
/// path). Returns the raw name when no module matches (kept verbatim; the
/// host rejects unknown paths at set time — the POC surfaces that in `notes`).
fn resolve_module_target<'a>(modules: &'a [ToolchainModule], name: &str) -> Option<&'a str> {
    modules
        .iter()
        .find(|m| m.id == name || m.path == name)
        .map(|m| m.path.as_str())
}

/// `: exported` / `: compile-only` / `: runtime-only` suffix mapping to the
/// wit scope vocabulary (`compile`/`test`/`runtime`/`provided`).
fn scope_and_exported(item: &str, test_scope: bool) -> (String, bool, String) {
    // Returns (scope, exported, reason-suffix)
    if item.ends_with(": exported") {
        return (
            if test_scope {
                "test".into()
            } else {
                "compile".into()
            },
            true,
            String::new(),
        );
    }
    if item.ends_with(": compile-only") {
        return ("provided".into(), false, String::new());
    }
    if item.ends_with(": runtime-only") {
        return ("runtime".into(), false, String::new());
    }
    (
        if test_scope {
            "test".into()
        } else {
            "compile".into()
        },
        false,
        String::new(),
    )
}

/// Build the Project Structure contribution for the Kotlin Toolchain project
/// at `root`. `read` is the injected file reader used everywhere else.
/// `jdk_of` resolves a module to its `Project::sdks`-listed JDK path (see
/// [`jdk_path_for`]); returning `None` leaves the wit `jdk` unset.
pub fn map_structure_with_jdks(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
    jdk_of: &dyn Fn(&ToolchainModule, Option<&str>) -> Option<String>,
) -> MappingReport {
    let root = root.trim_end_matches(['/', '\\']);
    let project = read_project(root, read);
    let mut report = MappingReport::default();

    let mut modules: Vec<StructureModule> = Vec::new();
    for m in &project.modules {
        let module_dir = if m.path.is_empty() {
            root.to_string()
        } else {
            format!("{root}/{}", m.path.replace('\\', "/"))
        };
        let Some(text) = read(&format!("{module_dir}/module.yaml")) else {
            report
                .notes
                .push(format!("module {}: module.yaml unreadable, skipped", m.id));
            continue;
        };

        // Roots: the CLI's generated layout. src@<platform> / test@<platform>
        // variant folders become extra roots of the matching kind.
        let rel = if m.path.is_empty() { "" } else { &m.path };
        report.source_roots.push(format!("{rel}/src"));
        report.test_roots.push(format!("{rel}/test"));
        for platform in m.platforms.clone().unwrap_or_default() {
            report.source_roots.push(format!("{rel}/src@{platform}"));
            report.test_roots.push(format!("{rel}/test@{platform}"));
        }
        // Scalar product types also carry conventional variant folders we
        // cannot know statically; only kmp `platforms` are enumerated.

        // Module record.
        let jdk_version = jdk_version_of(&text);
        let jdk_path = jdk_of(m, jdk_version.as_deref());
        if jdk_path.is_some() {
            report.jdk_modules += 1;
        }
        let mut deps: Vec<StructureDependency> = Vec::new();
        for (item, test_scope) in dependency_items(&text) {
            match classify_dep(&item) {
                DepKind::Module(name) => {
                    let (scope, exported, _) = scope_and_exported(&item, test_scope);
                    let target = resolve_module_target(&project.modules, &name)
                        .map(str::to_string)
                        .unwrap_or_else(|| name.clone());
                    if !project.modules.iter().any(|m| m.path == target) {
                        report.notes.push(format!(
                            "module {}: dependency '{item}' names no known module",
                            m.id
                        ));
                    }
                    deps.push(StructureDependency {
                        kind: "module".into(),
                        target,
                        scope,
                        exported,
                    });
                    report.module_deps += 1;
                }
                DepKind::External(reason) => {
                    report.unmapped.push(format!("{}: {item} ({reason})", m.id));
                }
            }
        }
        modules.push(StructureModule {
            path: if m.path.is_empty() {
                ".".into()
            } else {
                m.path.replace('\\', "/")
            },
            jdk: jdk_path,
            language_level: jdk_version,
            dependencies: deps,
        });
    }

    report.structure = ProjectStructure {
        source_roots: report.source_roots.clone(),
        test_roots: report.test_roots.clone(),
        resource_roots: Vec::new(),
        test_resource_roots: Vec::new(),
        excluded: Vec::new(),
        libraries: Vec::<StructureLibrary>::new(),
        modules,
    };
    report.notes.push(format!(
        "mapped {} modules, {} module dependencies, {} module JDK(s) resolved from Project::sdks; {} external dependency items unmapped (libraries stay empty: jars only exist post-build)",
        project.modules.len(),
        report.module_deps,
        report.jdk_modules,
        report.unmapped.len()
    ));
    report
}

/// The pure `map_structure` entry (no JDK resolution): used by tests and any
/// future caller that maps without a live project.
#[cfg_attr(not(test), allow(dead_code))] // tests + future offline callers
pub fn map_structure(root: &str, read: &dyn Fn(&str) -> Option<String>) -> MappingReport {
    map_structure_with_jdks(root, read, &|_, _| None)
}

// --- JDK resolution (wit project-structure.module-settings.jdk) ---

/// JDK SDKs visible to the host for `project` (wit workspace `build.sdks`
/// with `kind: "jdk"`, API 1.21; requires the `build.read` capability).
/// Empty on denial, untrusted projects or hosts older than 1.21: the module
/// `jdk` then stays unset (graceful degrade, language level still carries
/// the version).
pub fn jdk_sdks(project: &Project) -> Vec<SdkInfo> {
    project.sdks(Some("jdk")).unwrap_or_default()
}

/// Leading digit run of a version string ("17.0.10" → "17", "21" → "21";
/// "" when the string does not start with a digit).
fn major_of(version: &str) -> &str {
    let end = version
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .map(char::len_utf8)
        .sum();
    &version[..end]
}

/// The major version of an SdkInfo ("17.0.10" → "17"); `None` when absent or
/// not starting with digits.
fn sdk_major(sdk: &SdkInfo) -> Option<&str> {
    let v = sdk.version.as_deref()?;
    let m = major_of(v);
    (!m.is_empty()).then_some(m)
}

/// Pick the module JDK path for a `settings.jvm.jdk.version` value from the
/// `Project::sdks(kind: "jdk")` list. wit project-structure: `jdk` must be
/// "the path of a JDK `build.sdks(kind: "jdk")` lists, else `invalid`", so
/// we never invent a path. Preference: an active SDK with a matching major
/// version, any SDK with a matching major version, the active SDK, else a
/// sole listed SDK. The SDK `home` is preferred (a directory), falling back
/// to `path`.
pub fn jdk_path_for(sdks: &[SdkInfo], version: Option<&str>) -> Option<String> {
    if sdks.is_empty() {
        return None;
    }
    let home_of = |s: &SdkInfo| s.home.clone().unwrap_or_else(|| s.path.clone());
    if let Some(v) = version {
        // A declared version that no listed JDK provides stays unresolved:
        // claiming a different major JDK would mislead the host's model.
        let major = major_of(v);
        let matches = |s: &SdkInfo| sdk_major(s).is_some_and(|m| m == major);
        if let Some(s) = sdks.iter().find(|s| s.active && matches(s)) {
            return Some(home_of(s));
        }
        return sdks.iter().find(|s| matches(s)).map(home_of);
    }
    // No declared version: the active JDK, else a sole listed JDK.
    if let Some(s) = sdks.iter().find(|s| s.active) {
        return Some(home_of(s));
    }
    if sdks.len() == 1 {
        return Some(home_of(&sdks[0]));
    }
    None
}

// --- Idempotent auto-sync state ---

/// Last contribution applied per project root. wit `set` "replaces this
/// plugin's contribution and applies it" on every call — re-applying
/// identical data is wasted host work (roots/index rebuild), so identical
/// structures are skipped locally. `ProjectStructure` derives `PartialEq`.
fn last_applied() -> &'static Mutex<HashMap<String, ProjectStructure>> {
    static LAST: OnceLock<Mutex<HashMap<String, ProjectStructure>>> = OnceLock::new();
    LAST.get_or_init(|| Mutex::new(HashMap::new()))
}

/// True when `structure` is byte-equal to the last contribution applied for
/// `root` (or when both are the empty structure — nothing to do).
pub fn should_apply(root: &str, structure: &ProjectStructure) -> bool {
    let last = last_applied().lock().unwrap();
    match last.get(root) {
        Some(prev) => prev != structure,
        None => structure != &ProjectStructure::default(),
    }
}

/// Record `structure` as the applied contribution for `root`.
pub fn record_applied(root: &str, structure: &ProjectStructure) {
    last_applied()
        .lock()
        .unwrap()
        .insert(root.to_string(), structure.clone());
}

/// Roots whose open-time sync already ran this session (once per project).
fn open_synced_roots() -> &'static Mutex<HashSet<String>> {
    static SYNCED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SYNCED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// True when the open-time structure sync already ran for `root`.
pub fn open_synced(root: &str) -> bool {
    open_synced_roots().lock().unwrap().contains(root)
}

/// Mark the open-time structure sync as done for `root`.
pub fn mark_open_synced(root: &str) {
    open_synced_roots()
        .lock()
        .unwrap()
        .insert(root.trim_end_matches(['/', '\\']).to_string());
}

// --- Status bar item (plugin-only; the official plugin has no status item) ---

/// Status bar item id (must match `[[contributes.statusBar]]` in plugin.toml).
pub const SYNC_STATUS_ITEM_ID: &str = "kotlin-toolchain.sync";
/// Status bar click command: the existing manual Project Structure sync.
pub const SYNC_COMMAND_ID: &str = "kt-sync-structure";
/// Static manifest text / label before the first sync maps the project.
pub const STATUS_NEUTRAL_TEXT: &str = "Sync";
/// Failure text: short warning marker, reason lives in the tooltip.
const STATUS_FAILED_TEXT: &str = "⚠ Sync";
/// Cap on the failure reason length in the tooltip (host limit is 1 KiB).
const MAX_REASON_CHARS: usize = 240;

/// Sync state shown by the status bar item for one Toolchain project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SyncPhase {
    /// A Toolchain project was detected, but no sync ran in this session yet.
    Pending,
    /// The last sync succeeded (applied changes or confirmed the structure).
    Synced { modules: usize },
    /// The last sync failed; `reason` is the error text.
    Failed { modules: usize, reason: String },
}

/// Per-root status bar state; `NotToolchain` roots hide the item.
#[derive(Clone, Debug, PartialEq, Eq)]
enum RootSyncState {
    NotToolchain,
    Toolchain(SyncPhase),
}

/// Status state per normalized project root (process-global, like the other
/// sync caches). The host status bar item itself is global across windows
/// (`host::set_status_item` / `remove_status_item`), matching the existing
/// Dependencies and CLI items: the most recent open/focus/sync event wins.
fn sync_states() -> &'static Mutex<HashMap<String, RootSyncState>> {
    static STATES: OnceLock<Mutex<HashMap<String, RootSyncState>>> = OnceLock::new();
    STATES.get_or_init(|| Mutex::new(HashMap::new()))
}

fn normalize_root(root: &str) -> String {
    root.trim_end_matches(['/', '\\']).replace('\\', "/")
}

/// Clips a failure reason for the tooltip, keeping it on char boundaries.
fn short_reason(reason: &str) -> String {
    let trimmed = reason.trim();
    let text = if trimmed.is_empty() {
        "unknown error"
    } else {
        trimmed
    };
    if text.chars().count() <= MAX_REASON_CHARS {
        return text.to_string();
    }
    let mut out: String = text.chars().take(MAX_REASON_CHARS).collect();
    out.push('…');
    out
}

/// English module count phrase for tooltips: `1 module` vs `<N> modules`.
fn module_phrase(modules: usize) -> String {
    if modules == 1 {
        "1 module".to_string()
    } else {
        format!("{modules} modules")
    }
}

/// Computes the status bar item for one Toolchain project's sync phase.
/// `command` stays the manual `kt-sync-structure` command so clicking the item
/// runs the same sync and its notification.
fn status_item_for(phase: &SyncPhase) -> StatusItem {
    let (text, tooltip) = match phase {
        SyncPhase::Pending => (
            STATUS_NEUTRAL_TEXT.to_string(),
            "Kotlin Toolchain: project structure has not been synced yet \
             (click to sync the project structure)"
                .to_string(),
        ),
        SyncPhase::Synced { modules } => (
            format!("Sync {modules}"),
            format!(
                "Kotlin Toolchain: {} — project structure is in sync (click to sync)",
                module_phrase(*modules)
            ),
        ),
        SyncPhase::Failed { modules, reason } => (
            STATUS_FAILED_TEXT.to_string(),
            format!(
                "Kotlin Toolchain: {} — project structure sync failed: {} (click to retry)",
                module_phrase(*modules),
                short_reason(reason)
            ),
        ),
    };
    StatusItem {
        text,
        tooltip: Some(tooltip),
        command: Some(SYNC_COMMAND_ID.to_string()),
    }
}

/// Publishes one root's stored state to the global status bar item.
fn publish_root_state(state: &RootSyncState) {
    match state {
        RootSyncState::NotToolchain => host::remove_status_item(SYNC_STATUS_ITEM_ID),
        RootSyncState::Toolchain(phase) => {
            host::set_status_item(SYNC_STATUS_ITEM_ID, &status_item_for(phase));
        }
    }
}

/// Stores `state` for `root` and publishes it (no extra project reads).
fn record_status(root: &str, state: RootSyncState) {
    let root = normalize_root(root);
    sync_states().lock().unwrap().insert(root, state.clone());
    publish_root_state(&state);
}

/// Refreshes the status bar item for the project owning `path` on
/// open/focus events. Known roots republish their cached state without any
/// file read, so focusing back to a Toolchain project restores its `Sync <N>`
/// item; an unknown root is probed once and hidden when it is not a Toolchain
/// project. A newly seen Toolchain project starts in the neutral pending state
/// until the sync path publishes its module count (reused from the mapping
/// report).
pub fn refresh_status_for_path(path: &str) {
    let path = path.replace('\\', "/");
    let Some(project) = host::project_of(&path) else {
        return;
    };
    let Ok(root) = project.root() else {
        return;
    };
    let root = normalize_root(&root);
    let cached = sync_states().lock().unwrap().get(&root).cloned();
    match cached {
        Some(state) => publish_root_state(&state),
        None => {
            let state = if is_toolchain_project(&project) {
                RootSyncState::Toolchain(SyncPhase::Pending)
            } else {
                RootSyncState::NotToolchain
            };
            record_status(&root, state);
        }
    }
}

/// Records and publishes the outcome of a mapping/apply attempt. Reuses the
/// module count from the mapping report; non-Toolchain roots hide the item.
fn publish_sync_result(root: &str, is_toolchain: bool, phase: SyncPhase) {
    let state = if is_toolchain {
        RootSyncState::Toolchain(phase)
    } else {
        RootSyncState::NotToolchain
    };
    record_status(root, state);
}

/// Read-only sync status lookup for the Project Dashboard: returns the phase
/// stored in the in-process status table for an already normalized root,
/// without probing files, publishing anything or starting a new sync. `None`
/// means the root has no Toolchain record yet (never opened/focused/synced).
pub(crate) fn sync_status_for(root: &str) -> Option<SyncPhase> {
    let root = normalize_root(root);
    match sync_states().lock().unwrap().get(&root) {
        Some(RootSyncState::Toolchain(phase)) => Some(phase.clone()),
        _ => None,
    }
}

/// Test hook: clear all sync state (statics are process-global).
#[allow(dead_code)] // test-only; clippy sees lib tests in the same crate
pub fn reset_sync_state_for_tests() {
    last_applied().lock().unwrap().clear();
    open_synced_roots().lock().unwrap().clear();
    sync_states().lock().unwrap().clear();
}

/// Test-only: the state statics are process-global, so tests that exercise
/// them (here and in lib.rs) serialize on one lock.
#[cfg(test)]
pub(crate) fn sync_state_test_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

/// Apply `structure` for `root` through `set`, skipping the call when
/// identical data was already applied. On `invalid` — wit `set`: "an unknown
/// scope or JDK is `invalid` and changes nothing" — retries once with the
/// module JDKs stripped (an SDK list can go stale between probe and set).
/// Returns `true` when a contribution was actually pushed.
fn apply_with_degrade(
    root: &str,
    structure: &ProjectStructure,
    set: &dyn Fn(&ProjectStructure) -> Result<(), openidea_plugin::Error>,
) -> Result<bool, openidea_plugin::Error> {
    if !should_apply(root, structure) {
        return Ok(false);
    }
    match set(structure) {
        Ok(()) => {}
        Err(e) if structure.modules.iter().any(|m| m.jdk.is_some()) => {
            eprintln!("[kc-structure] set rejected ({e}); retrying with module JDKs stripped");
            let mut degraded = structure.clone();
            for m in &mut degraded.modules {
                m.jdk = None;
            }
            set(&degraded)?;
            record_applied(root, &degraded);
            return Ok(true);
        }
        Err(e) => return Err(e),
    }
    record_applied(root, structure);
    Ok(true)
}

/// Rebuild and apply the structure contribution for one open project.
/// Returns `(summary, applied)`; `applied == false` means the contribution
/// was identical to what is already in place (skipped).
pub fn apply_structure(project: &Project) -> Result<(String, bool), openidea_plugin::Error> {
    let root = project
        .root()
        .map_err(|e| format!("reading project root: {e}"))?
        .trim_end_matches(['/', '\\'])
        .to_string();
    let sdks = jdk_sdks(project);
    let read = |p: &str| project.read_file(&p.replace('\\', "/")).ok();
    let report = map_structure_with_jdks(&root, &read, &|_, v| jdk_path_for(&sdks, v));
    let module_count = report.structure.modules.len();
    // A non-empty mapped structure proves a Toolchain project (project.yaml /
    // root module.yaml parsed); only an empty one needs the root probe.
    let is_toolchain = module_count > 0 || is_toolchain_project(project);
    let set = |s: &ProjectStructure| project.set_structure(s);
    let applied = match apply_with_degrade(&root, &report.structure, &set) {
        Ok(applied) => applied,
        Err(e) => {
            publish_sync_result(
                &root,
                is_toolchain,
                SyncPhase::Failed {
                    modules: module_count,
                    reason: e.to_string(),
                },
            );
            return Err(e);
        }
    };
    publish_sync_result(
        &root,
        is_toolchain,
        SyncPhase::Synced {
            modules: module_count,
        },
    );
    let mut notes = report.notes.clone();
    if !applied {
        notes.push("structure unchanged, host contribution kept as is".into());
    }
    Ok((
        format!(
            "{} source roots, {} test roots, {} modules; {}",
            report.structure.source_roots.len(),
            report.structure.test_roots.len(),
            report.structure.modules.len(),
            notes.join("; ")
        ),
        applied,
    ))
}

/// Apply the structure contribution to every open project (timer handler
/// helper). Returns per-root summaries; failures are collected, not fatal —
/// one broken project must not stop the others — and surface as a Warning
/// balloon in the failing project's window. A contribution that actually
/// changed notifies Info with the same counts message as the manual command;
/// a skipped identical re-apply stays silent.
pub fn apply_all_projects() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for project in openidea_plugin::host::projects().unwrap_or_default() {
        let Ok(root) = project.root() else {
            continue;
        };
        match apply_structure(&project) {
            Ok((summary, applied)) => {
                if applied {
                    notify_auto_success(&project, &summary);
                }
                out.push((root, summary));
            }
            Err(e) => {
                eprintln!("[kc-structure] sync failed for {root}: {e}");
                notify_auto_failure(&project, &e);
            }
        }
    }
    out
}

/// Success balloon for the automatic sync paths (open-time +
/// save-debounced) when a contribution was actually applied. Uses the same
/// counts wording as the manual command's success toast, without the
/// "Sync again" button (auto sync runs on its own cadence).
pub fn notify_auto_success(project: &Project, summary: &str) {
    let body = success_body("Project structure synced", summary);
    notify_project_or_fallback(
        project,
        NotificationLevel::Info,
        "Kotlin Toolchain",
        &body,
        &[],
    );
}

/// Sends a balloon to `project` via `Project::notify` (`ui.notify-project`,
/// wit host.wit:114-119) and, when the host rejects it (for example the
/// project closed before the call, which is `not-found` per host.wit:117-119),
/// logs the rejection and retries once with the global `host::notify`
/// (`ui.show-notification`, wit host.wit:107-109). Action buttons cannot be
/// carried by `host::notify`; they are dropped on the fallback.
pub(crate) fn notify_project_or_fallback(
    project: &Project,
    level: NotificationLevel,
    title: &str,
    body: &str,
    actions: &[NotificationAction],
) {
    if let Err(e) = project.notify(level, title, body, actions) {
        eprintln!("[kc-notify] project.notify failed: {e}; falling back to host::notify");
        // `host::notify` maps to `ui.show-notification` (wit host.wit:107-109),
        // which returns no result — "A plain notification has nothing the host
        // could refuse" (crates/ide-plugin/src/wit_host.rs:752-755) — so there
        // is no per-call Err to report; the call itself is always sent.
        host::notify(level, title, body);
        eprintln!("[kc-notify] host::notify fallback ok (show-notification has no result)");
    }
}

/// Failure balloon for the automatic sync paths (open-time +
/// save-debounced). wit host.wit:114-119 `notify-project` (API 1.5): shows in
/// the target project's window, with or without action buttons. The failure
/// message names the manual command as the retry.
pub fn notify_auto_failure(project: &Project, e: &openidea_plugin::Error) {
    notify_project_or_fallback(
        project,
        NotificationLevel::Warning,
        "Kotlin Toolchain",
        &format!(
            "Automatic project structure sync failed: {e}. \
             Run the 'Kotlin Toolchain: Sync Project Structure' command to retry."
        ),
        &[],
    );
}

/// True when `project` looks like a Kotlin Toolchain project: a root
/// `project.yaml`, or a root `module.yaml` (single-module layout), is
/// readable. Anything else has no structure to map — the command says so
/// instead of silently applying an empty contribution.
pub(crate) fn is_toolchain_project(project: &Project) -> bool {
    let Ok(root) = project.root() else {
        return false;
    };
    let read = |p: &str| project.read_file(&p.replace('\\', "/")).ok();
    read(&format!("{root}/project.yaml")).is_some()
        || read(&format!("{root}/module.yaml")).is_some()
}

/// `kt-sync-structure` command body: rebuild the contribution from the
/// project files and apply it live via `Project::set_structure` (also marks
/// the project's open-time sync as done). Always shows a visible result
/// balloon via `Project::notify` — wit host.wit:110-113 `notify` carries up
/// to three command buttons; host.wit:114-119 `notify-project` (used here)
/// targets the project's window and fails with `not-found` once it closed.
pub fn sync_command(
    ctx: &openidea_plugin::Invocation,
) -> Result<Option<String>, openidea_plugin::Error> {
    let Some(project) = ctx.project() else {
        return Err("kt-sync-structure needs an open project window".into());
    };
    let root = project
        .root()
        .map_err(|e| format!("reading project root: {e}"))?;
    mark_open_synced(&root);
    if !is_toolchain_project(&project) {
        record_status(&root, RootSyncState::NotToolchain);
        let message = "No Kotlin Toolchain project structure was found here \
                       (no project.yaml and no root module.yaml) — nothing was applied.";
        notify_project_or_fallback(
            &project,
            NotificationLevel::Warning,
            "Kotlin Toolchain",
            message,
            &[],
        );
        return Ok(Some(message.to_string()));
    }
    match apply_structure(&project) {
        Ok((summary, applied)) => {
            let state = if applied {
                "Project structure synced"
            } else {
                "Project structure already up to date"
            };
            if applied {
                eprintln!("[kc-structure] manual sync applied: {summary}");
            } else {
                eprintln!(
                    "[kc-structure] manual sync skipped \
                     (structure unchanged, host contribution kept as is): {summary}"
                );
            }
            let body = success_body(state, &summary);
            notify_project_or_fallback(
                &project,
                NotificationLevel::Info,
                "Kotlin Toolchain",
                &body,
                &[NotificationAction::new("Sync again", "kt-sync-structure")],
            );
            Ok(Some(format!("{state}: {summary}")))
        }
        Err(e) => {
            let body = format!("Project structure sync failed: {e}");
            notify_project_or_fallback(
                &project,
                NotificationLevel::Error,
                "Kotlin Toolchain",
                &body,
                &[],
            );
            Err(e)
        }
    }
}

/// Shared success toast body for every sync path (manual + automatic):
/// "<state>: N modules, M source roots (libraries are not included — they
/// need built jars)."
fn success_body(state: &str, summary: &str) -> String {
    let unknown_refs = summary.matches("names no known module").count();
    let unknown_clause = if unknown_refs > 0 {
        format!(", {unknown_refs} unknown module ref(s)")
    } else {
        String::new()
    };
    format!(
        "{state}: {} modules, {} source roots{unknown_clause} (libraries are not included — \
         they need built jars).",
        module_count_of(summary),
        root_count_of(summary, "source")
    )
}

/// `N modules` count from an apply summary ("…, 2 modules; …").
fn module_count_of(summary: &str) -> &str {
    summary
        .split(", ")
        .find(|part| part.ends_with(" modules"))
        .and_then(|part| part.split(' ').next())
        .unwrap_or("?")
}

/// `M source roots` count from an apply summary ("2 source roots, …").
fn root_count_of<'a>(summary: &'a str, kind: &str) -> &'a str {
    let suffix = format!(" {kind} roots");
    summary
        .split(", ")
        .find(|part| part.ends_with(&suffix))
        .and_then(|part| part.split(' ').next())
        .unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static FILES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    }

    fn set_files(files: &[(&str, &str)]) {
        FILES.with(|f| {
            *f.borrow_mut() = files
                .iter()
                .map(|(p, t)| (p.to_string(), t.to_string()))
                .collect()
        });
    }

    fn read(p: &str) -> Option<String> {
        FILES.with(|f| f.borrow().get(p).cloned())
    }

    fn report_for(files: &[(&str, &str)]) -> MappingReport {
        set_files(files);
        map_structure("/proj", &abs_read)
    }

    /// `read_project` joins the root with each relative path; the injected
    /// reader sees absolute-style paths (`/proj/app/module.yaml`).
    fn abs_read(p: &str) -> Option<String> {
        let p = p.replace('\\', "/");
        let p = p.strip_prefix("/proj/").unwrap_or(&p);
        FILES.with(|f| f.borrow().get(p).cloned())
    }

    #[test]
    fn jdk_version_probe_flat_and_inline() {
        assert_eq!(
            jdk_version_of("settings:\n  jvm:\n    jdk:\n      version: 17\n"),
            Some("17".into())
        );
        assert_eq!(
            jdk_version_of("settings: {jvm: {jdk: {version: 21}}}\n"),
            Some("21".into())
        );
        assert_eq!(
            jdk_version_of("settings:\n  jvm:\n    jdk: 11\n"),
            Some("11".into())
        );
        assert_eq!(jdk_version_of("product: jvm/app\n"), None);
    }

    #[test]
    fn dependency_items_list_and_flow() {
        let items = dependency_items(
            "product: jvm/app\ndependencies:\n  - module:lib\n  - $catalog.ktor\ntest-dependencies:\n  - junit\n",
        );
        assert_eq!(
            items,
            vec![
                ("module:lib".into(), false),
                ("$catalog.ktor".into(), false),
                ("junit".into(), true)
            ]
        );
        let flow = dependency_items("dependencies: [module:a, $catalog.ktor]\n");
        assert_eq!(
            flow,
            vec![("module:a".into(), false), ("$catalog.ktor".into(), false)]
        );
    }

    #[test]
    fn multi_module_mapping_end_to_end() {
        let r = report_for(&[
            ("project.yaml", "modules: [//app, //lib]\n"),
            (
                "app/module.yaml",
                "product: jvm/app\ndependencies:\n  - module:lib\n  - $catalog.ktor\nsettings:\n  jvm:\n    jdk:\n      version: 17\n",
            ),
            (
                "lib/module.yaml",
                "product: {type: kmp/lib, platforms: [jvm, android]}\n",
            ),
        ]);
        assert_eq!(r.structure.modules.len(), 2);
        let app = &r.structure.modules[0];
        assert_eq!(app.path, "app");
        assert_eq!(app.language_level.as_deref(), Some("17"));
        assert_eq!(app.dependencies.len(), 1);
        assert_eq!(app.dependencies[0].kind, "module");
        assert_eq!(app.dependencies[0].target, "lib");
        assert_eq!(app.dependencies[0].scope, "compile");
        assert!(!app.dependencies[0].exported);
        let lib = &r.structure.modules[1];
        assert_eq!(lib.path, "lib");
        assert!(lib.dependencies.is_empty());
        assert_eq!(lib.language_level, None);
        // Roots
        assert!(r.structure.source_roots.contains(&"app/src".to_string()));
        assert!(r.structure.source_roots.contains(&"lib/src".to_string()));
        assert!(
            r.structure
                .source_roots
                .contains(&"lib/src@jvm".to_string())
        );
        assert!(r.structure.test_roots.contains(&"app/test".to_string()));
        assert!(
            r.structure
                .test_roots
                .contains(&"lib/test@android".to_string())
        );
        // External dep surfaced as unmapped
        assert!(r.unmapped.iter().any(|u| u.contains("$catalog.ktor")));
    }

    #[test]
    fn root_module_maps_to_dot_and_single_module_layout() {
        let r = report_for(&[(
            "module.yaml",
            "product: jvm/app\ndependencies: [module:other]\n",
        )]);
        let m = &r.structure.modules[0];
        assert_eq!(m.path, ".");
        assert!(r.source_roots.contains(&"/src".to_string()));
        assert!(r.test_roots.contains(&"/test".to_string()));
        // module:other names no registered module: note + raw target kept.
        assert!(r.notes.iter().any(|n| n.contains("module:other")));
        assert_eq!(m.dependencies[0].target, "other");
    }

    #[test]
    fn missing_module_yaml_degrades_without_panic() {
        // project.yaml lists a module whose module.yaml is absent:
        // read_project drops it before mapping, so no module, no panic.
        let r = report_for(&[
            ("project.yaml", "modules: [//ghost]\n"),
            ("app/module.yaml", "product: jvm/app\n"),
        ]);
        assert!(r.structure.modules.is_empty());
        assert!(r.source_roots.iter().all(|s| !s.contains("ghost")));
    }

    #[test]
    fn empty_project_yields_empty_structure() {
        let r = report_for(&[("nothing.yaml", "x: 1\n")]);
        assert_eq!(r.structure, ProjectStructure::default());
    }

    #[test]
    fn scope_suffixes_map() {
        set_files(&[(
            "/proj/app/module.yaml",
            "product: jvm/app\ndependencies:\n  - module:lib: exported\n",
        )]);
        let (scope, exported, _) = scope_and_exported("module:lib: exported", false);
        assert_eq!(scope, "compile");
        assert!(exported);
        let (scope, _, _) = scope_and_exported("module:lib: compile-only", false);
        assert_eq!(scope, "provided");
        let (scope, _, _) = scope_and_exported("module:lib: runtime-only", false);
        assert_eq!(scope, "runtime");
        let (scope, _, _) = scope_and_exported("module:lib", true);
        assert_eq!(scope, "test");
    }

    /// Dogfood regression (2026-12-22): official scope/export suffixes
    /// (`//dsm-sdk: exported`) and no-space forms (`module:shared:exported`)
    /// must yield the bare module name, never a trailing ':'.
    #[test]
    fn dependency_targets_strip_scope_suffixes() {
        let cases = [
            ("//dsm-sdk: exported", "dsm-sdk"),
            ("//dsm-sdk: compile-only", "dsm-sdk"),
            ("//dsm-sdk: runtime-only", "dsm-sdk"),
            ("//dsm-sdk", "dsm-sdk"),
            ("module:shared:exported", "shared"),
            ("module:shared: exported", "shared"),
            ("module:shared", "shared"),
        ];
        for (item, want) in cases {
            match classify_dep(item) {
                DepKind::Module(name) => assert_eq!(name, want, "{item}"),
                DepKind::External(reason) => panic!("{item} classified external: {reason}"),
            }
        }
        // End to end: targets resolve to the module folders, not "dsm-sdk:".
        let r = report_for(&[
            ("project.yaml", "modules: [//app, //shared, //dsm-sdk]\n"),
            (
                "app/module.yaml",
                "product: jvm/app\ndependencies:\n  - //shared: exported\n  - //dsm-sdk: exported\n",
            ),
            (
                "shared/module.yaml",
                "product: kmp/lib\ndependencies:\n  - module:dsm-sdk:exported\n",
            ),
            ("dsm-sdk/module.yaml", "product: jvm/lib\n"),
        ]);
        let app = &r.structure.modules[0];
        assert_eq!(app.dependencies[0].target, "shared");
        assert_eq!(app.dependencies[0].scope, "compile");
        assert!(app.dependencies[0].exported);
        assert_eq!(app.dependencies[1].target, "dsm-sdk");
        assert!(app.dependencies[1].exported);
        let shared = &r.structure.modules[1];
        assert_eq!(shared.dependencies[0].target, "dsm-sdk");
        assert!(
            !r.notes.iter().any(|n| n.contains("names no known module")),
            "{:?}",
            r.notes
        );
    }

    #[test]
    fn success_body_appends_unknown_module_ref_count() {
        let summary = "1 source roots, 0 test roots, 2 modules; \
            module app: dependency '//missing: exported' names no known module; \
            module lib: dependency '//other' names no known module; \
            mapped 2 modules, 2 module dependencies, 0 module JDK(s) resolved";
        let body = success_body("Project structure synced", summary);
        assert!(
            body.contains("2 modules, 1 source roots, 2 unknown module ref(s) ("),
            "{body}"
        );
        let clean = success_body(
            "Project structure synced",
            "1 source roots, 0 test roots, 1 modules; mapped 1 modules",
        );
        assert!(clean.contains("1 modules, 1 source roots ("), "{clean}");
        assert!(!clean.contains("unknown module ref"), "{clean}");
    }

    #[test]
    fn parse_catalog_keys_still_works_through_wrapper() {
        // Guard: the shared model helper stays reachable for future library
        // mapping work.
        assert!(!crate::model::parse_catalog_keys("dependencies: [$catalog.a]").is_empty());
    }

    fn sdk(name: &str, version: Option<&str>, home: Option<&str>, active: bool) -> SdkInfo {
        SdkInfo {
            kind: "jdk".into(),
            name: name.into(),
            path: format!("/jdks/{name}/bin/java"),
            version: version.map(str::to_string),
            source: "user".into(),
            home: home.map(str::to_string),
            active,
        }
    }

    #[test]
    fn jdk_path_matches_version_prefers_active_uses_home() {
        let sdks = [
            sdk("tem-11", Some("11.0.21"), Some("/jdks/11"), false),
            sdk("graal-21", Some("21.0.3"), Some("/jdks/21"), true),
        ];
        // Major-version match wins; home (directory) preferred over path.
        assert!(
            jdk_path_for(&sdks, Some("17")).is_none(),
            "17 does not match 11/21"
        );
        assert_eq!(jdk_path_for(&sdks, Some("21")), Some("/jdks/21".into()));
        // A matching inactive SDK is still used when no active one matches.
        let only11 = [sdk("tem-11", Some("11.0.21"), None, false)];
        assert_eq!(
            jdk_path_for(&only11, Some("11")),
            Some("/jdks/tem-11/bin/java".into())
        );
        // No version given: the active JDK, else a sole SDK, else none.
        assert_eq!(jdk_path_for(&sdks, None), Some("/jdks/21".into()));
        let two_inactive = [
            sdk("a", Some("11"), None, false),
            sdk("b", Some("17"), None, false),
        ];
        assert_eq!(jdk_path_for(&two_inactive, None), None);
        assert_eq!(jdk_path_for(&[], Some("17")), None);
    }

    #[test]
    fn identical_structure_reapply_is_skipped() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        let st = ProjectStructure {
            modules: vec![StructureModule {
                path: "app".into(),
                jdk: None,
                language_level: Some("17".into()),
                dependencies: Vec::new(),
            }],
            ..Default::default()
        };
        // Never applied: non-empty structure must be applied once.
        assert!(should_apply("/proj", &st));
        let calls = std::cell::RefCell::new(0u32);
        let set = |_s: &ProjectStructure| {
            *calls.borrow_mut() += 1;
            Ok(())
        };
        assert!(apply_with_degrade("/proj", &st, &set).unwrap());
        assert_eq!(*calls.borrow(), 1);
        // Identical re-apply is skipped locally (the host re-applies and
        // rebuilds roots/index on every set, so identical data is not pushed).
        assert!(!apply_with_degrade("/proj", &st, &set).unwrap());
        assert_eq!(*calls.borrow(), 1);
        // A change re-applies.
        let mut changed = st.clone();
        changed.modules[0].language_level = Some("21".into());
        assert!(apply_with_degrade("/proj", &changed, &set).unwrap());
        assert_eq!(*calls.borrow(), 2);
        reset_sync_state_for_tests();
    }

    #[test]
    fn rejected_set_with_jdk_retries_stripped() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        let st = ProjectStructure {
            modules: vec![StructureModule {
                path: ".".into(),
                jdk: Some("/stale/jdk".into()),
                language_level: Some("17".into()),
                dependencies: Vec::new(),
            }],
            ..Default::default()
        };
        let seen: std::sync::Mutex<Vec<ProjectStructure>> = std::sync::Mutex::new(Vec::new());
        let set = |s: &ProjectStructure| {
            let mut all = seen.lock().unwrap();
            if s.modules.iter().any(|m| m.jdk.is_some()) {
                // wit set: an unknown JDK is `invalid` and changes nothing.
                return Err("invalid: /stale/jdk".into());
            }
            all.push(s.clone());
            Ok(())
        };
        assert!(apply_with_degrade("/proj", &st, &set).unwrap());
        let applied = seen.into_inner().unwrap();
        assert_eq!(applied.len(), 1, "only the stripped retry landed");
        assert_eq!(applied[0].modules[0].jdk, None);
        assert_eq!(applied[0].modules[0].language_level.as_deref(), Some("17"));
        reset_sync_state_for_tests();
    }

    #[test]
    fn empty_structure_is_never_pushed_and_clears_only_after_apply() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        assert!(!should_apply("/none", &ProjectStructure::default()));
        let calls = std::cell::RefCell::new(0u32);
        let set = |_s: &ProjectStructure| {
            *calls.borrow_mut() += 1;
            Ok(())
        };
        assert!(!apply_with_degrade("/none", &ProjectStructure::default(), &set).unwrap());
        assert_eq!(*calls.borrow(), 0);
        // After a real contribution, reverting the config to empty must push
        // the empty structure once (wit set: an empty structure clears it).
        record_applied(
            "/gone",
            &ProjectStructure {
                modules: vec![StructureModule {
                    path: ".".into(),
                    jdk: None,
                    language_level: None,
                    dependencies: Vec::new(),
                }],
                ..Default::default()
            },
        );
        assert!(apply_with_degrade("/gone", &ProjectStructure::default(), &set).unwrap());
        assert_eq!(*calls.borrow(), 1);
        reset_sync_state_for_tests();
    }

    #[test]
    fn map_structure_fills_jdk_via_resolver() {
        set_files(&[
            ("project.yaml", "modules: [//app]\n"),
            (
                "app/module.yaml",
                "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      version: 17\n",
            ),
        ]);
        let sdks = [sdk("tem-17", Some("17.0.10"), Some("/jdks/17"), true)];
        let read_fn = abs_read as fn(&str) -> Option<String>;
        let report = map_structure_with_jdks("/proj", &read_fn, &|_m, v| jdk_path_for(&sdks, v));
        assert_eq!(report.jdk_modules, 1);
        assert_eq!(report.structure.modules[0].jdk.as_deref(), Some("/jdks/17"));
        assert_eq!(
            report.structure.modules[0].language_level.as_deref(),
            Some("17")
        );
        // Without resolvable JDKs the module jdk stays unset (degrade).
        let report = map_structure_with_jdks("/proj", &read_fn, &|_m, v| jdk_path_for(&[], v));
        assert_eq!(report.jdk_modules, 0);
        assert_eq!(report.structure.modules[0].jdk, None);
        assert_eq!(
            report.structure.modules[0].language_level.as_deref(),
            Some("17")
        );
    }

    // ---- Status bar item (plugin-only) ----

    /// 右键入口声明一致性：Kotlin Modules 树的模块节点与项目视图的单个选中
    /// 目录都能发起 `kt-sync-structure`。命令只作用于当前工程、忽略菜单传入
    /// 的参数（sync_command 只读 project root），节点 key / 选中路径不会被
    /// 误用；项目视图条目限定单个选中目录，普通文件右键不显示。
    #[test]
    fn sync_context_menu_entries_are_declared() {
        let toml = include_str!("../plugin.toml");
        let id = SYNC_COMMAND_ID;
        let blocks: Vec<String> = toml
            .split("[[contributes.menus]]")
            .skip(1)
            .map(|block| block[..block.find("[[").unwrap_or(block.len())].to_string())
            .collect();
        let find = |menu: &str| {
            blocks
                .iter()
                .find(|b| {
                    b.contains(&format!("menu = \"{menu}\""))
                        && b.contains(&format!("command = \"{id}\""))
                })
                .unwrap_or_else(|| panic!("plugin.toml declares a {menu} menu for {id}"))
        };
        let tree = find("viewItem.context");
        assert!(tree.contains("view = \"kotlin-modules\""), "{tree}");
        assert!(tree.contains("when = \"viewItemKind == module\""), "{tree}");
        let project_view = find("projectView.context");
        assert!(
            project_view.contains("when = \"resourceIsDir && resourceSelectionCount == 1\""),
            "{project_view}"
        );
    }

    #[test]
    fn status_item_for_phases_text_tooltip_and_command() {
        let synced = status_item_for(&SyncPhase::Synced { modules: 3 });
        assert_eq!(synced.text, "Sync 3");
        let tooltip = synced.tooltip.expect("tooltip");
        assert!(tooltip.contains("3 modules"), "{tooltip}");
        assert!(tooltip.contains("in sync"), "{tooltip}");
        assert!(tooltip.contains("click to sync"), "{tooltip}");
        assert_eq!(synced.command.as_deref(), Some("kt-sync-structure"));

        // Singular module count uses "1 module", not "1 modules".
        let single = status_item_for(&SyncPhase::Synced { modules: 1 });
        assert_eq!(single.text, "Sync 1");
        let tooltip = single.tooltip.expect("tooltip");
        assert_eq!(
            tooltip,
            "Kotlin Toolchain: 1 module — project structure is in sync (click to sync)"
        );
        assert!(tooltip.contains("1 module"), "{tooltip}");
        assert!(!tooltip.contains("1 modules"), "{tooltip}");

        let pending = status_item_for(&SyncPhase::Pending);
        assert_eq!(pending.text, "Sync");
        let tooltip = pending.tooltip.expect("tooltip");
        assert!(
            tooltip.contains("click to sync the project structure"),
            "{tooltip}"
        );
        assert_eq!(pending.command.as_deref(), Some("kt-sync-structure"));

        let failed = status_item_for(&SyncPhase::Failed {
            modules: 2,
            reason: "boom happened".into(),
        });
        assert_eq!(failed.text, "⚠ Sync");
        let tooltip = failed.tooltip.expect("tooltip");
        assert!(tooltip.contains("2 modules"), "{tooltip}");
        assert!(tooltip.contains("sync failed"), "{tooltip}");
        assert!(tooltip.contains("boom happened"), "{tooltip}");
        assert!(tooltip.contains("click to retry"), "{tooltip}");
        assert_eq!(failed.command.as_deref(), Some("kt-sync-structure"));

        let single_failed = status_item_for(&SyncPhase::Failed {
            modules: 1,
            reason: "boom".into(),
        });
        let tooltip = single_failed.tooltip.expect("tooltip");
        assert_eq!(
            tooltip,
            "Kotlin Toolchain: 1 module — project structure sync failed: boom (click to retry)"
        );
        assert!(tooltip.contains("1 module"), "{tooltip}");
        assert!(!tooltip.contains("1 modules"), "{tooltip}");

        // Long error reasons are clipped in the tooltip.
        let long = status_item_for(&SyncPhase::Failed {
            modules: 1,
            reason: "x".repeat(500),
        });
        let tooltip = long.tooltip.expect("tooltip");
        assert!(tooltip.chars().count() < 500, "{}", tooltip.len());
        assert!(tooltip.contains('…'), "{tooltip}");
    }

    #[test]
    fn toolchain_apply_publishes_sync_status_with_module_count() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-sync"));
        mock.add_file("/p-sync/project.yaml", "modules: [//app, //lib]\n");
        mock.add_file("/p-sync/app/module.yaml", "product: jvm/app\n");
        mock.add_file("/p-sync/lib/module.yaml", "product: jvm/lib\n");
        let project = mock.invocation().project().expect("project");
        assert!(apply_structure(&project).is_ok());
        let item = mock
            .status_items()
            .get(SYNC_STATUS_ITEM_ID)
            .expect("sync status item")
            .clone();
        assert_eq!(item.text, "Sync 2");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(
            tooltip.contains("2 modules — project structure is in sync"),
            "{tooltip}"
        );
        assert!(tooltip.contains("click to sync"), "{tooltip}");
        assert_eq!(item.command.as_deref(), Some("kt-sync-structure"));
        reset_sync_state_for_tests();
    }

    #[test]
    fn failed_apply_shows_warning_and_later_success_restores() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        // No project.structure grant: set_structure is denied.
        let failing = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "events",
            "storage",
        ]);
        failing.set_project_root(Some("/p-sync-fail"));
        failing.add_file("/p-sync-fail/project.yaml", "modules: [//app, //lib]\n");
        failing.add_file("/p-sync-fail/app/module.yaml", "product: jvm/app\n");
        failing.add_file("/p-sync-fail/lib/module.yaml", "product: jvm/lib\n");
        let project = failing.invocation().project().expect("project");
        let err = apply_structure(&project).expect_err("denied set_structure");
        assert!(err.to_string().contains("project.structure"), "{err}");
        let item = failing
            .status_items()
            .get(SYNC_STATUS_ITEM_ID)
            .expect("warning item")
            .clone();
        assert_eq!(item.text, "⚠ Sync");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(tooltip.contains("2 modules"), "{tooltip}");
        assert!(tooltip.contains("sync failed"), "{tooltip}");
        assert!(tooltip.contains("project.structure"), "{tooltip}");
        assert!(tooltip.contains("click to retry"), "{tooltip}");
        assert_eq!(item.command.as_deref(), Some("kt-sync-structure"));

        // Same root with the grant: the cached failure is replaced by success.
        let working = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "events",
            "storage",
        ]);
        working.set_project_root(Some("/p-sync-fail"));
        working.add_file("/p-sync-fail/project.yaml", "modules: [//app, //lib]\n");
        working.add_file("/p-sync-fail/app/module.yaml", "product: jvm/app\n");
        working.add_file("/p-sync-fail/lib/module.yaml", "product: jvm/lib\n");
        let project = working.invocation().project().expect("project");
        assert!(apply_structure(&project).is_ok());
        let item = working
            .status_items()
            .get(SYNC_STATUS_ITEM_ID)
            .expect("recovered item")
            .clone();
        assert_eq!(item.text, "Sync 2");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(tooltip.contains("in sync"), "{tooltip}");
        assert!(!tooltip.contains("failed"), "{tooltip}");
        reset_sync_state_for_tests();
    }

    #[test]
    fn non_toolchain_project_hides_sync_status_item() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-plain"));
        mock.add_file("/p-plain/README.md", "not a toolchain project\n");
        let previous = StatusItem {
            text: "Sync 2".into(),
            tooltip: None,
            command: Some(SYNC_COMMAND_ID.into()),
        };
        // Simulate an item left over from a Toolchain project.
        host::set_status_item(SYNC_STATUS_ITEM_ID, &previous);
        assert!(mock.status_items().contains_key(SYNC_STATUS_ITEM_ID));
        refresh_status_for_path("/p-plain/README.md");
        assert!(!mock.status_items().contains_key(SYNC_STATUS_ITEM_ID));
        // Cached NotToolchain state republishes the hidden state without reads.
        host::set_status_item(SYNC_STATUS_ITEM_ID, &previous);
        refresh_status_for_path("/p-plain/README.md");
        assert!(!mock.status_items().contains_key(SYNC_STATUS_ITEM_ID));
        // The automatic apply path on the non-Toolchain project hides it too.
        host::set_status_item(SYNC_STATUS_ITEM_ID, &previous);
        let project = mock.invocation().project().expect("project");
        assert!(apply_structure(&project).is_ok());
        assert!(!mock.status_items().contains_key(SYNC_STATUS_ITEM_ID));
        reset_sync_state_for_tests();
    }

    #[test]
    fn focus_refresh_publishes_pending_then_apply_reports_count() {
        let _guard = sync_state_test_lock().lock().unwrap();
        reset_sync_state_for_tests();
        let mock = MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "project.structure",
            "events",
            "storage",
        ]);
        mock.set_project_root(Some("/p-pending"));
        mock.add_file("/p-pending/project.yaml", "modules: [//app]\n");
        mock.add_file("/p-pending/app/module.yaml", "product: jvm/app\n");
        refresh_status_for_path("/p-pending/app/module.yaml");
        let item = mock
            .status_items()
            .get(SYNC_STATUS_ITEM_ID)
            .expect("pending item")
            .clone();
        assert_eq!(item.text, "Sync");
        let tooltip = item.tooltip.expect("tooltip");
        assert!(tooltip.contains("not been synced yet"), "{tooltip}");
        assert!(tooltip.contains("click to sync"), "{tooltip}");
        assert_eq!(item.command.as_deref(), Some("kt-sync-structure"));

        let project = mock.invocation().project().expect("project");
        assert!(apply_structure(&project).is_ok());
        let item = mock
            .status_items()
            .get(SYNC_STATUS_ITEM_ID)
            .expect("synced item")
            .clone();
        assert_eq!(item.text, "Sync 1");
        reset_sync_state_for_tests();
    }

    #[test]
    fn manifest_declares_sync_status_bar_item_and_keeps_capabilities() {
        let manifest = include_str!("../plugin.toml");
        let block = manifest
            .split("[[contributes.statusBar]]")
            .skip(1)
            .map(|b| b.split("\n[[").next().unwrap_or(b))
            .find(|b| b.contains("id = \"kotlin-toolchain.sync\""))
            .expect("sync status bar item declared");
        assert!(block.contains("text = \"Sync\""), "{block}");
        assert!(block.contains("command = \"kt-sync-structure\""), "{block}");
        assert!(
            block.contains(
                "when = \"workspaceContains:project.yaml || workspaceContains:module.yaml\""
            ),
            "{block}"
        );
        assert!(
            manifest.contains(
                "tooltip = \"Kotlin Toolchain: project structure has not been synced yet \
                 (click to sync the project structure)\""
            ),
            "declared tooltip present"
        );
        // No capability changes: both lists stay exactly as before.
        let required = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("required = ["))
            .expect("required capabilities")
            .trim();
        assert_eq!(
            required,
            "required = [\"project.read\", \"project.write\", \"project.structure\", \
             \"process:kotlin\", \"events\", \"storage\", \"vcs.read\"]"
        );
        let optional = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("optional = ["))
            .expect("optional capabilities")
            .trim();
        assert_eq!(
            optional,
            "optional = [\"build.read\", \"code.semantics\", \"process:powershell\", \
             \"net:cache-redirector.jetbrains.com\", \
             \"net:artifacts-caching-proxy.aws.intellij.net\", \"net:api.klibs.io\"]"
        );
    }
}
