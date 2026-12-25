//! Editor tab titles for Kotlin Toolchain config files (API 1.26,
//! `[[contributes.editorTabTitles]]` + `editor_tab_title` export).
//!
//! Official parity (`AmperEditorTabTitleProvider`, decompiled
//! `_ref_official-plugin` source): the official plugin customizes the tab
//! title **only** for `module.yaml` files (exact name, case-insensitive) of
//! an Amper project, and formats it as `<file name> (<module readable
//! name>)`, e.g. `module.yaml (app)`. `project.yaml`, `plugin.yaml` and
//! `*.module-template.yaml` get no title; unparseable module.yaml yields the
//! normal tab. The official IDE API has no tooltip; the host 1.26 surface
//! adds an optional plain-text tooltip, which this plugin fills with a short
//! factual hint (no official wording exists to copy - noted in the PR).

use openidea_plugin::editor_tab_title::EditorTabPresentation;

#[cfg(test)]
/// Test-only mirror of the `[[contributes.editorTabTitles]]` patterns in
/// plugin.toml: the official matching scope is exactly `module.yaml`.
pub const TAB_TITLE_PATTERNS: [&str; 1] = ["module.yaml"];

/// Short tooltip shown on config-file tabs. Plain text, English (the host
/// renders it as-is); the official plugin has no tooltip counterpart.
pub const TAB_TOOLTIP: &str = "Kotlin Toolchain module configuration";

/// True when `path` names the exact file `name` (last path segment,
/// case-insensitive, both separators accepted) - the official
/// `StringUtil.equalsIgnoreCase(name)` filename matching.
fn file_name_is(path: &str, name: &str) -> bool {
    path.rsplit(['/', '\\'])
        .next()
        .is_some_and(|f| f.eq_ignore_ascii_case(name))
}

/// The module readable name for a `module.yaml` at absolute `path`, following
/// the official `AmperModule.getUserReadableName()` semantics as far as the
/// CLI schema exposes it: `pomSettings.name` when declared, otherwise the
/// module directory name (the Kotlin module name default). Returns `None` for
/// unreadable module.yaml (official: unparseable -> normal tab).
pub fn module_readable_name(path: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let text = read(path)?;
    // Cheap pomSettings.name extraction on the raw text: a plain or quoted
    // scalar directly under a top-level `pomSettings:` key. Anything else
    // (absent, nested oddities, anchors) falls back to the directory name.
    // Parsing the full module model here would re-walk apply-template chains
    // per tab render; the official provider relies on the IDE's already-built
    // AmperModule, which the host does not hand to plugins.
    let mut in_pom = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.is_empty() {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent == 0 {
            let key = trimmed.split(':').next().unwrap_or("").trim();
            in_pom = key.eq_ignore_ascii_case("pomSettings");
            continue;
        }
        if in_pom && let Some(rest) = trimmed.strip_prefix("name:") {
            let value = rest.trim().trim_matches(['"', '\'']).trim();
            if !value.is_empty() {
                return Some(value.to_owned());
            }
        }
    }
    // Fallback: the module directory name. Hand-rolled separator split (like
    // `tab_title`'s filename extraction) instead of `std::path::Path`, which
    // only honors the platform separator: on Linux a Windows-style path would
    // otherwise parse as a single component and yield no directory name.
    let segments: Vec<&str> = path.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let dir = if segments.len() >= 2 {
        Some(segments[segments.len() - 2])
    } else {
        None
    }?;
    if dir.is_empty() {
        None
    } else {
        Some(dir.to_owned())
    }
}

/// Title for a matching file: `<file name> (<readable name>)`, or `None` for
/// the normal tab. Only `module.yaml` gets a title (official matching scope).
pub fn tab_title(path: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    if !file_name_is(path, "module.yaml") {
        return None;
    }
    let name = module_readable_name(path, read)?;
    let file = path.rsplit(['/', '\\']).next().unwrap_or("module.yaml");
    Some(format!("{file} ({name})"))
}

/// Full presentation (title + tooltip) for the host provider callback.
pub fn present(path: &str, read: &dyn Fn(&str) -> Option<String>) -> Option<EditorTabPresentation> {
    let title = tab_title(path, read)?;
    Some(EditorTabPresentation {
        title: Some(title),
        tooltip: Some(TAB_TOOLTIP.to_owned()),
    })
}

#[cfg(test)]
/// Test-only: true when `path` matches any declared tab-title pattern,
/// double-checking the host-side matching scope.
pub fn matches_pattern(path: &str) -> bool {
    TAB_TITLE_PATTERNS.iter().any(|p| file_name_is(path, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn read_of(files: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = files
            .iter()
            .map(|p_c: &(&str, &str)| (p_c.0.replace('\\', "/"), p_c.1.to_owned()))
            .collect();
        move |path: &str| map.get(&path.replace('\\', "/")).cloned()
    }

    #[test]
    fn title_uses_pom_settings_name() {
        let read = read_of(&[("/r/app/module.yaml", "pomSettings:\n  name: My App\n")]);
        assert_eq!(
            tab_title("/r/app/module.yaml", &read),
            Some("module.yaml (My App)".to_owned())
        );
    }

    #[test]
    fn title_falls_back_to_directory_name() {
        let read = read_of(&[("/r/app/module.yaml", "product: jvm/app\n")]);
        assert_eq!(
            tab_title("/r/app/module.yaml", &read),
            Some("module.yaml (app)".to_owned())
        );
    }

    #[test]
    fn unreadable_module_yaml_has_no_title() {
        let read = read_of(&[]);
        assert_eq!(tab_title("/r/app/module.yaml", &read), None);
    }

    #[test]
    fn project_yaml_and_templates_get_no_title() {
        let read = read_of(&[("/r/project.yaml", "modules: [app]\n")]);
        assert_eq!(tab_title("/r/project.yaml", &read), None);
        assert_eq!(tab_title("/r/share/tpl.module-template.yaml", &read), None);
        assert_eq!(tab_title("/r/plugin.yaml", &read), None);
    }

    #[test]
    fn presentation_has_tooltip_and_pattern_matches() {
        let read = read_of(&[("/r/app/module.yaml", "product: jvm/app\n")]);
        let p = present("/r/app/module.yaml", &read).unwrap();
        assert_eq!(p.title.as_deref(), Some("module.yaml (app)"));
        assert_eq!(p.tooltip.as_deref(), Some(TAB_TOOLTIP));
        assert!(matches_pattern("/r/APP/module.yaml"));
        assert!(matches_pattern("/r/app/module.yaml"));
        assert!(!matches_pattern("/r/project.yaml"));
    }

    #[test]
    fn quoted_pom_name_is_trimmed() {
        let read = read_of(&[("/r/lib/module.yaml", "pomSettings:\n  name: \"Lib Name\"\n")]);
        assert_eq!(
            tab_title("/r/lib/module.yaml", &read),
            Some("module.yaml (Lib Name)".to_owned())
        );
    }

    #[test]
    fn windows_separators_match() {
        let read = read_of(&[("C:/r/app/module.yaml", "product: jvm/app\n")]);
        assert_eq!(
            tab_title("C:\\r\\app\\module.yaml", &read),
            Some("module.yaml (app)".to_owned())
        );
    }

    #[test]
    fn mixed_separators_directory_fallback() {
        let read = read_of(&[("C:/r/app/module.yaml", "product: jvm/app\n")]);
        assert_eq!(
            tab_title("C:\\r/app\\module.yaml", &read),
            Some("module.yaml (app)".to_owned())
        );
    }
}
