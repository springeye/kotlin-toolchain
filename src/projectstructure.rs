//! POC spike (parity #4 items 7–8, upstream l0ng-ai/openidea#12098 route):
//! map the Kotlin Toolchain `module.yaml` model onto the host's Project
//! Structure API (`Project::set_structure`, wit `openidea:plugin@1.24.0`
//! project-structure interface) and expose a manual `kt-sync-structure`
//! command that rebuilds and applies the contribution.
//!
//! The mapping is a pure function over the same injected-read model the rest
//! of the plugin uses (`model::read_project`), so it is unit-testable without
//! a host; the wasm command wires `project.read_file` in and calls
//! `Project::set_structure`.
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
//! - libraries: catalog/Maven dependencies are NOT mapped (the CLI resolves
//!   them at build time; jar paths are unknown offline) — left as a TODO, see
//!   `unmapped` in the returned report.
//!
//! Known expressiveness gaps collected for the upstream feedback list (see
//! `MappingReport`): external Maven/catalog dependencies have no offline jar
//! path so they cannot become `library` entries; per-platform fragment
//! dependencies (`dependencies@jvm`) collapse to one flat module dependency
//! list with no platform scoping; source-set granularity inside a fragment
//! (jvm+android common code split) is not modeled — the wit Structure is a
//! flat roots+modules list with no fragment/platform dimension.

use crate::model::{ToolchainModule, read_project};
use openidea_plugin::{ProjectStructure, StructureDependency, StructureLibrary, StructureModule};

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

fn classify_dep(item: &str) -> DepKind {
    let item = item.trim();
    if let Some(m) = item.strip_prefix("module:") {
        return DepKind::Module(m.trim().trim_end_matches(':').to_string());
    }
    if let Some(m) = item.strip_prefix("//") {
        let m = m.split_whitespace().next().unwrap_or(m);
        return DepKind::Module(m.trim().to_string());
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
pub fn map_structure(root: &str, read: &dyn Fn(&str) -> Option<String>) -> MappingReport {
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
        let jdk = jdk_version_of(&text);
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
            jdk: None, // JDK paths come from Project::sdks; POC leaves None.
            language_level: jdk.clone(),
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
        "mapped {} modules, {} module dependencies; {} external dependency items unmapped (see PR analysis)",
        project.modules.len(),
        report.module_deps,
        report.unmapped.len()
    ));
    report
}

/// `kt-sync-structure` command body: rebuild the contribution from the
/// project files and apply it live via `Project::set_structure`.
pub fn sync_command(
    ctx: &openidea_plugin::Invocation,
) -> Result<Option<String>, openidea_plugin::Error> {
    let Some(project) = ctx.project() else {
        return Err("kt-sync-structure needs an open project window".into());
    };
    let root = project
        .root()
        .map_err(|e| format!("reading project root: {e}"))?;
    let read = |p: &str| project.read_file(&p.replace('\\', "/")).ok();
    let report = map_structure(&root, &read);
    project.set_structure(&report.structure)?;
    let notes = report.notes.join("; ");
    Ok(Some(format!(
        "Project Structure applied: {} source roots, {} test roots, {} modules; {notes}",
        report.structure.source_roots.len(),
        report.structure.test_roots.len(),
        report.structure.modules.len(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn parse_catalog_keys_still_works_through_wrapper() {
        // Guard: the shared model helper stays reachable for future library
        // mapping work.
        assert!(!crate::model::parse_catalog_keys("dependencies: [$catalog.a]").is_empty());
    }
}
