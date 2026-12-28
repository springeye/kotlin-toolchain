//! Offline dependency version conflict detection (plugin-only feature).
//!
//! The official plugin and the Kotlin Toolchain CLI resolve conflicts at
//! build time only. This module adds a purely static, fully offline scan that
//! groups every explicit version occurrence of a Maven module
//! (`group:artifact`) across the project's dependency config files and
//! reports modules declared with two or more *different* version strings:
//!
//! - literal `group:artifact:version` coordinates in the `module.yaml`
//!   dependency lists (same coverage as the outdated checks: `dependencies` /
//!   `test-dependencies` blocks, inline flow lists and platform variants);
//! - catalog references (`$libs.<key>` / `$catalog.<key>`) in `module.yaml`,
//!   resolved through the project's `libs.versions.toml`
//!   (`[libraries]` alias -> `version.ref` -> `[versions]` entry). Built-in
//!   aliases (`$compose.*`, `$kotlin.*`, ...) have no TOML catalog entry and
//!   are skipped silently;
//! - `[versions]` entries in `libs.versions.toml` that a `[libraries]` entry
//!   references, plus `[libraries]` entries with a literal `version` string.
//!
//! Comparison semantics (conservative, documented in README):
//! - only *concrete* version strings are compared: empty strings, dynamic or
//!   range versions (`1.+`, `[1,2)`, `latest.release`, `*`, `$`-leftovers)
//!   are skipped to avoid false positives;
//! - the same version declared in many places is NOT a conflict; a conflict
//!   needs >= 2 distinct concrete version strings for the same
//!   `group:artifact`;
//! - no transitive dependency resolution: only what the project files
//!   explicitly declare is compared;
//! - no network, no CLI spawn: every input comes from `Project::read_file`.

use crate::outdated::{
    ConfigKind, VersionRef, config_kind, module_catalog_refs, module_refs, toml_library_hover_refs,
    toml_refs,
};
use openidea_plugin::{Error, Invocation, NotificationLevel};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// Command palette id (must match `[[contributes.commands]]` in plugin.toml).
pub const COMMAND_ID: &str = "kt-find-dependency-conflicts";

/// Groups shown in the summary notification before the "and N more" tail.
const MAX_GROUPS_SHOWN: usize = 5;

/// Notification title, consistent with the other plugin notifications.
const NOTIFICATION_TITLE: &str = "Kotlin Toolchain";

// ------------------------------------------------------------- data types ---

/// One version occurrence of a Maven module inside a config file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    /// Concrete version string as written in the file.
    pub version: String,
    /// Path of the file the occurrence was found in (as passed to
    /// [`find_conflicts`]).
    pub file: String,
    /// 0-based line of the occurrence.
    pub line: u32,
    /// Human-readable provenance: the GAV coordinate (module.yaml literal),
    /// the reference token (`$libs.<key>`) or the catalog version key
    /// (`[versions]` entry / `[libraries]` alias).
    pub source: String,
}

/// One conflicted module: the same `group:artifact` declared with two or
/// more distinct concrete versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// `group:artifact` coordinate.
    pub module: String,
    /// All concrete-version occurrences, sorted by (file, line, source).
    pub occurrences: Vec<Occurrence>,
}

impl Conflict {
    /// Distinct version strings in this conflict, in first-occurrence order.
    pub fn distinct_versions(&self) -> Vec<&str> {
        let mut seen: Vec<&str> = Vec::new();
        for o in &self.occurrences {
            if !seen.contains(&o.version.as_str()) {
                seen.push(&o.version);
            }
        }
        seen
    }
}

// ------------------------------------------------------- version quality ---

/// True when `version` looks like a concrete, comparable version string.
/// Dynamic and range versions (`+`, `[1,2)`, `<2`, `latest.release`, `*`,
/// `$`-leftovers) are skipped: the resolver cannot know what they compile to,
/// so comparing them would invent conflicts.
pub(crate) fn is_concrete_version(version: &str) -> bool {
    let v = version.trim();
    if v.is_empty() {
        return false;
    }
    const RANGE_CHARS: [char; 10] = ['+', '[', ']', '(', ')', '<', '>', ',', '*', '$'];
    if v.chars().any(|c| RANGE_CHARS.contains(&c)) {
        return false;
    }
    !v.to_ascii_lowercase().starts_with("latest")
}

// ------------------------------------------------------------- gathering ---

/// One version occurrence collected from a single config file.
struct RawOcc {
    module: String,
    occ: Occurrence,
}

fn refs_to_raw(path: &str, refs: &[VersionRef]) -> Vec<RawOcc> {
    refs.iter()
        .filter_map(|r| {
            let module = r.module.as_deref()?;
            if !is_concrete_version(&r.current) {
                return None;
            }
            Some(RawOcc {
                module: module.to_string(),
                occ: Occurrence {
                    version: r.current.clone(),
                    file: path.to_string(),
                    line: r.line,
                    source: r.label.clone(),
                },
            })
        })
        .collect()
}

/// Collects every concrete version occurrence of one config file. `read`
/// resolves the project's `libs.versions.toml` for catalog references.
fn occurrences_in_file(
    path: &str,
    text: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<RawOcc> {
    match config_kind(path) {
        Some(ConfigKind::ModuleYaml) => {
            let mut out = refs_to_raw(path, &module_refs(text));
            out.extend(refs_to_raw(path, &module_catalog_refs(path, text, read)));
            out
        }
        Some(ConfigKind::LibsToml) => {
            let mut out = refs_to_raw(path, &toml_refs(text));
            // Literal `version = "x.y"` entries live only in the library
            // hover view; they resolve to module + version like the refs do.
            out.extend(refs_to_raw(path, &toml_library_hover_refs(text)));
            out
        }
        None => Vec::new(),
    }
}

// -------------------------------------------------------------- analysis ---

/// Groups all occurrences of every `group:artifact` and returns the modules
/// declared with >= 2 distinct concrete versions, sorted by module name.
/// Exact duplicate occurrences (same module + version + line + source)
/// collapse to one.
pub fn find_conflicts(
    files: &[(String, String)],
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<Conflict> {
    let mut groups: BTreeMap<String, Vec<Occurrence>> = BTreeMap::new();
    for (path, text) in files {
        for raw in occurrences_in_file(path, text, read) {
            groups.entry(raw.module).or_default().push(raw.occ);
        }
    }
    let mut out = Vec::new();
    for (module, mut occs) in groups {
        // Collapse duplicates (e.g. a `group`/`name` library emits one token
        // per coordinate segment on the same line with the same version).
        let mut seen: BTreeSet<(String, u32, String)> = BTreeSet::new();
        occs.retain(|o| seen.insert((o.version.clone(), o.line, o.source.clone())));
        let mut versions: BTreeSet<&str> = BTreeSet::new();
        versions.extend(occs.iter().map(|o| o.version.as_str()));
        if versions.len() < 2 {
            continue;
        }
        occs.sort_by(|a, b| (&a.file, a.line, &a.source).cmp(&(&b.file, b.line, &b.source)));
        out.push(Conflict {
            module,
            occurrences: occs,
        });
    }
    out
}

/// Dependency config files of a Toolchain project, offline: the root
/// `module.yaml` (single-module project) or every module declared in
/// `project.yaml`, plus the root `libs.versions.toml` /
/// `gradle/libs.versions.toml` when present. Paths that cannot be read are
/// skipped; an empty result means "no Toolchain project here".
fn project_config_files(
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<(String, String)> {
    let root = root.trim_end_matches(['/', '\\']);
    let mut paths: Vec<String> = Vec::new();
    let project_yaml = format!("{root}/project.yaml");
    match read(&project_yaml) {
        Some(text) => {
            for module in crate::diagnostics_check::parse_project_modules(&text) {
                let rel = module.trim_start_matches("//").trim_end_matches('/');
                if rel.is_empty() {
                    continue;
                }
                paths.push(format!("{root}/{rel}/module.yaml"));
            }
        }
        None => {
            let root_module = format!("{root}/module.yaml");
            if read(&root_module).is_some() {
                paths.push(root_module);
            }
        }
    }
    for name in ["libs.versions.toml", "gradle/libs.versions.toml"] {
        let p = format!("{root}/{name}");
        if read(&p).is_some() {
            paths.push(p);
        }
    }
    paths.sort();
    paths.dedup();
    paths
        .into_iter()
        .filter_map(|p| read(&p).map(|text| (p, text)))
        .collect()
}

// -------------------------------------------------------------- reporting --

/// One `version (file:line)` display fragment, 1-based line, path shown
/// relative to the project root when possible.
fn occurrence_label(occ: &Occurrence, root: &str) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    let file = occ
        .file
        .strip_prefix(root)
        .map(|rest| rest.trim_start_matches('/'))
        .unwrap_or(&occ.file);
    format!("{} ({}:{})", occ.version, file, occ.line + 1)
}

/// Notification body for a conflict-free scan.
fn all_clear_message(files_scanned: usize) -> String {
    format!("No dependency version conflicts found ({files_scanned} dependency files scanned).")
}

/// Notification body for a scan with conflicts: up to [`MAX_GROUPS_SHOWN`]
/// groups, each listing its distinct versions with the first occurrence
/// location of every version.
fn conflict_message(conflicts: &[Conflict], root: &str, files_scanned: usize) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "Found {} dependency version conflict(s) in {files_scanned} dependency files:",
        conflicts.len()
    ));
    for conflict in conflicts.iter().take(MAX_GROUPS_SHOWN) {
        let parts: Vec<String> = conflict
            .distinct_versions()
            .iter()
            .map(|v| {
                let occ = conflict
                    .occurrences
                    .iter()
                    .find(|o| o.version == *v)
                    .expect("version came from occurrences");
                occurrence_label(occ, root)
            })
            .collect();
        lines.push(format!("{}: {}", conflict.module, parts.join(", ")));
    }
    if conflicts.len() > MAX_GROUPS_SHOWN {
        lines.push(format!(
            "...and {} more conflict group(s).",
            conflicts.len() - MAX_GROUPS_SHOWN
        ));
    }
    lines.join("\n")
}

// --------------------------------------------------------------- command ---

/// `kt-find-dependency-conflicts`: scans the project's `module.yaml` /
/// `libs.versions.toml` files offline and reports modules declared with
/// different versions. Always answers visibly: a warning notification with
/// the conflicting groups, an info confirmation when everything agrees, or a
/// warning when no Toolchain project files exist here.
pub fn find_conflicts_command(ctx: &Invocation) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-find-dependency-conflicts needs an open project window")?;
    let root = project
        .root()
        .map_err(|e| format!("reading project root: {e}"))?
        .replace('\\', "/");

    // The scan is one burst of IPC reads over many files; the task budget
    // lift keeps multi-module projects under the per-call wall-clock ceiling.
    let _task =
        openidea_plugin::host::begin_task("Kotlin Toolchain: finding dependency conflicts", false);

    // Memoized reader: every file is read exactly once even when several
    // module.yaml catalog references resolve through the same TOML.
    let cache: RefCell<BTreeMap<String, Option<String>>> = RefCell::new(BTreeMap::new());
    let read = |p: &str| -> Option<String> {
        let key = p.replace('\\', "/");
        let mut map = cache.borrow_mut();
        if let Some(cached) = map.get(&key) {
            return cached.clone();
        }
        let text = project.read_file(&key).ok();
        map.insert(key.clone(), text.clone());
        text
    };

    let files = project_config_files(&root, &read);
    if files.is_empty() {
        let message = "No Kotlin Toolchain project files (project.yaml, module.yaml or \
                       libs.versions.toml) were found here - nothing to scan."
            .to_string();
        openidea_plugin::host::notify(NotificationLevel::Warning, NOTIFICATION_TITLE, &message);
        return Ok(Some(message));
    }

    let conflicts = find_conflicts(&files, &read);
    let files_scanned = files.len();
    let message = if conflicts.is_empty() {
        all_clear_message(files_scanned)
    } else {
        conflict_message(&conflicts, &root, files_scanned)
    };
    let level = if conflicts.is_empty() {
        NotificationLevel::Info
    } else {
        NotificationLevel::Warning
    };
    // Show it in the project window when possible (may have closed already).
    if let Err(e) = project.notify(level, NOTIFICATION_TITLE, &message, &[]) {
        eprintln!("[kc-conflicts] project.notify failed: {e}; falling back to host::notify");
        openidea_plugin::host::notify(level, NOTIFICATION_TITLE, &message);
    }
    eprintln!(
        "[kc-conflicts] scan files={files_scanned} conflicts={}",
        conflicts.len()
    );
    Ok(Some(message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const APP_YAML: &str =
        "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n  - $libs.shared\n  - $compose.runtime\n";
    const TOML: &str = "[versions]\nshared = \"3.0.0\"\n\n[libraries]\nshared = { module = \"g:b\", version.ref = \"shared\" }\nliteral = { module = \"g:c\", version = \"1.1.0\" }\n";

    fn mem_read() -> impl Fn(&str) -> Option<String> {
        let files: Vec<(String, String)> = vec![
            (
                "/proj/project.yaml".to_string(),
                "modules: [//app, //lib]\n".to_string(),
            ),
            ("/proj/app/module.yaml".to_string(), APP_YAML.to_string()),
            (
                "/proj/lib/module.yaml".to_string(),
                "product: jvm/lib\ndependencies:\n  - g:a:2.0.0\n  - g:only:1.5.0\n".to_string(),
            ),
            ("/proj/libs.versions.toml".to_string(), TOML.to_string()),
        ];
        move |path: &str| {
            let norm = path.replace('\\', "/");
            files
                .iter()
                .find(|(k, _)| norm.eq_ignore_ascii_case(k))
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn concrete_version_classification() {
        assert!(is_concrete_version("1.2.3"));
        assert!(is_concrete_version(" 2.0.0 "));
        assert!(is_concrete_version("1.0-SNAPSHOT"));
        assert!(!is_concrete_version(""));
        assert!(!is_concrete_version("   "));
        assert!(!is_concrete_version("1.+"));
        assert!(!is_concrete_version("[1,2)"));
        assert!(!is_concrete_version("latest.release"));
        assert!(!is_concrete_version("*"));
        assert!(!is_concrete_version("$libs.unresolved"));
    }

    #[test]
    fn project_config_files_walks_modules_and_toml() {
        let read = mem_read();
        let files = project_config_files("/proj", &read);
        let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            vec![
                "/proj/app/module.yaml",
                "/proj/lib/module.yaml",
                "/proj/libs.versions.toml",
            ]
        );
        // Single-module project: root module.yaml instead of project.yaml.
        let single = |p: &str| {
            (p == "/solo/module.yaml" || p == "/solo/libs.versions.toml")
                .then(|| "product: jvm/app\n".to_string())
        };
        let files = project_config_files("/solo", &single);
        assert_eq!(files.len(), 2);
        assert!(files.iter().any(|(p, _)| p == "/solo/module.yaml"));
    }

    #[test]
    fn detects_cross_module_conflict_with_locations() {
        let read = mem_read();
        let entries = vec![
            ("/proj/app/module.yaml".to_string(), APP_YAML.to_string()),
            (
                "/proj/lib/module.yaml".to_string(),
                "product: jvm/lib\ndependencies:\n  - g:a:2.0.0\n".to_string(),
            ),
        ];
        let conflicts = find_conflicts(&entries, &read);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        assert_eq!(conflicts[0].module, "g:a");
        assert_eq!(conflicts[0].distinct_versions(), vec!["1.0.0", "2.0.0"]);
        assert_eq!(conflicts[0].occurrences[0].file, "/proj/app/module.yaml");
        assert_eq!(conflicts[0].occurrences[0].line, 2);
        assert_eq!(conflicts[0].occurrences[1].file, "/proj/lib/module.yaml");
        // Same version in several places is not a conflict.
        let same = vec![
            (
                "/x/module.yaml".to_string(),
                "dependencies:\n  - g:z:1.0\n".to_string(),
            ),
            (
                "/y/module.yaml".to_string(),
                "dependencies:\n  - g:z:1.0\n".to_string(),
            ),
        ];
        assert!(find_conflicts(&same, &read).is_empty());
    }

    #[test]
    fn catalog_reference_conflicts_with_literal_coordinate() {
        // $libs.shared resolves to g:b:3.0.0 through [versions].
        let read = mem_read();
        let entries = vec![
            ("/proj/app/module.yaml".to_string(), APP_YAML.to_string()),
            ("/proj/libs.versions.toml".to_string(), TOML.to_string()),
            (
                "/proj/lib/module.yaml".to_string(),
                "product: jvm/lib\ndependencies:\n  - g:b:9.9.9\n".to_string(),
            ),
        ];
        let conflicts = find_conflicts(&entries, &read);
        let on_b = conflicts.iter().find(|c| c.module == "g:b").expect("g:b");
        assert_eq!(on_b.distinct_versions(), vec!["3.0.0", "9.9.9"]);
        // The catalog occurrence points at the module.yaml reference line.
        let from_catalog = on_b
            .occurrences
            .iter()
            .find(|o| o.source.contains("shared"))
            .expect("catalog occurrence");
        assert_eq!(from_catalog.file, "/proj/app/module.yaml");
        assert_eq!(from_catalog.line, 3);
    }

    #[test]
    fn builtin_aliases_and_dynamic_versions_are_ignored() {
        let read = mem_read();
        // $compose.runtime resolves to nothing offline; dynamic strings are
        // skipped even when the same module also has concrete versions.
        let entries = vec![(
            "/proj/lib/module.yaml".to_string(),
            "product: jvm/lib\ndependencies:\n  - g:dyn:1.+\n  - g:dyn:2.0\n  - g:lat:latest.release\n  - g:lat:1.0\n  - $compose.runtime\n".to_string(),
        )];
        let conflicts = find_conflicts(&entries, &read);
        assert!(conflicts.iter().all(|c| !c.module.starts_with("compose.")));
        assert!(!conflicts.iter().any(|c| c.module == "g:dyn"));
        assert!(!conflicts.iter().any(|c| c.module == "g:lat"));
    }

    #[test]
    fn test_dependency_lists_are_scanned() {
        let read = mem_read();
        let entries = vec![(
            "/proj/app/module.yaml".to_string(),
            "product: jvm/app\ndependencies:\n  - g:t:1.0\ntest-dependencies:\n  - g:t:2.0\n"
                .to_string(),
        )];
        let conflicts = find_conflicts(&entries, &read);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].module, "g:t");
        assert_eq!(conflicts[0].distinct_versions(), vec!["1.0", "2.0"]);
    }

    #[test]
    fn literal_toml_library_version_conflicts() {
        let read = mem_read();
        let toml = "[versions]\n\n[libraries]\nother = { module = \"g:c\", version = \"1.1.0\" }\n";
        let entries = vec![
            ("/proj/libs.versions.toml".to_string(), toml.to_string()),
            (
                "/proj/lib/module.yaml".to_string(),
                "product: jvm/lib\ndependencies:\n  - g:c:2.2.2\n".to_string(),
            ),
        ];
        let conflicts = find_conflicts(&entries, &read);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].module, "g:c");
        let mut got = conflicts[0].distinct_versions();
        got.sort_unstable();
        assert_eq!(got, vec!["1.1.0", "2.2.2"]);
        // The literal occurrence keeps its [libraries] line position.
        // Occurrences are sorted by (file, line): "lib/module.yaml" sorts
        // before "libs.versions.toml".
        let in_toml = conflicts[0]
            .occurrences
            .iter()
            .find(|o| o.file.ends_with("libs.versions.toml"))
            .expect("toml occurrence");
        assert_eq!(in_toml.line, 3);
        assert_eq!(in_toml.version, "1.1.0");
    }

    #[test]
    fn unresolved_versions_are_not_conflicts() {
        let read = mem_read();
        // $libs.missing cannot resolve offline; an unresolvable ref must not
        // collide with anything.
        let entries = vec![(
            "/proj/app/module.yaml".to_string(),
            "dependencies:\n  - $libs.missing\n  - $compose.runtime\n".to_string(),
        )];
        assert!(find_conflicts(&entries, &read).is_empty());
    }

    #[test]
    fn duplicate_occurrences_collapse() {
        // A group/name library emits one token per coordinate segment on the
        // same line; both carry the same version and must count once.
        let read = mem_read();
        let toml = "[versions]\n\n[libraries]\nquad = { group = \"g\", name = \"n\", version = \"1.0\" }\n";
        let entries = vec![("/t/libs.versions.toml".to_string(), toml.to_string())];
        assert!(find_conflicts(&entries, &read).is_empty());
    }

    #[test]
    fn command_warns_with_conflict_details() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj-cmd"));
        mock.add_file("/proj-cmd/project.yaml", "modules: [//app, //lib]\n");
        mock.add_file("/proj-cmd/app/module.yaml", APP_YAML);
        mock.add_file(
            "/proj-cmd/lib/module.yaml",
            "product: jvm/lib\ndependencies:\n  - g:a:2.0.0\n",
        );
        mock.add_file("/proj-cmd/libs.versions.toml", TOML);
        let summary = find_conflicts_command(&mock.invocation())
            .expect("ok")
            .expect("summary");
        assert!(
            summary.contains("1 dependency version conflict"),
            "{summary}"
        );
        assert!(summary.contains("g:a"), "{summary}");
        let notes = mock.project_notifications();
        assert_eq!(
            notes.len(),
            1,
            "project.notify reaches the mock project channel"
        );
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Warning);
        assert_eq!(notes[0].1.notification.title, "Kotlin Toolchain");
        let body = &notes[0].1.notification.body;
        assert!(body.contains("g:a"), "{body}");
        assert!(body.contains("1.0.0"));
        assert!(body.contains("2.0.0"));
        assert!(body.contains("app/module.yaml"));
    }

    #[test]
    fn command_confirms_when_no_conflicts() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj-ok"));
        mock.add_file("/proj-ok/project.yaml", "modules: [//app]\n");
        mock.add_file(
            "/proj-ok/app/module.yaml",
            "product: jvm/app\ndependencies:\n  - g:a:1.0.0\n",
        );
        mock.add_file("/proj-ok/libs.versions.toml", TOML);
        // g:a appears once, g:b / g:c once each: nothing conflicts.
        mock.add_file(
            "/proj-ok/lib/module.yaml",
            "product: jvm/lib\ndependencies:\n  - g:a:1.0.0\n  - g:b:3.0.0\n  - g:c:1.1.0\n",
        );
        let summary = find_conflicts_command(&mock.invocation())
            .expect("ok")
            .expect("summary");
        assert!(
            summary.contains("No dependency version conflicts"),
            "{summary}"
        );
        let notes = mock.project_notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].1.notification.level, NotificationLevel::Info);
    }

    #[test]
    fn command_reports_non_toolchain_project() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some("/proj-empty"));
        mock.add_file("/proj-empty/README.md", "hello\n");
        let summary = find_conflicts_command(&mock.invocation())
            .expect("ok")
            .expect("summary");
        assert!(
            summary.contains("No Kotlin Toolchain project files"),
            "{summary}"
        );
        // No project window to target: the plain host::notify channel fires.
        let notes = mock.notifications();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].level, NotificationLevel::Warning);
    }

    #[test]
    fn command_without_project_window_errors() {
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(None);
        let err = find_conflicts_command(&mock.invocation()).expect_err("needs project");
        assert!(err.to_string().contains("project window"), "{err}");
    }
}
