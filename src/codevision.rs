//! Plugin settings code lenses (`AmperPluginSettingsCodeVisionProvider` parity,
//! gap-report §3.7 row 29, feasibility-verdict row 29 勉强可做).
//!
//! Official evidence (byte-verified decompile
//! `intellij.amper/com/intellij/amper/codeInsight/codeVision/AmperPluginSettingsCodeVisionProvider.kt`):
//! - File scope: `isAmperModuleLikeFile` = `module.yaml` **or**
//!   `*.module-template.yaml` (`FileUtilsKt.kt:100-102`; project.yaml and
//!   plugin.yaml are NOT included).
//! - Lenses are computed over the **top-level `plugins:` mapping**: one
//!   `ClickableTextCodeVisionEntry` per mapping key, anchored on the key's
//!   text range (`computeForEditor`, lines 102-168).
//! - Lens text: bundle `code.vision.plugin.settings.text` = "Go to plugin
//!   settings class"; tooltip = "Navigate to the settings class of the
//!   plugin '{0}'" (`AmperBundle.properties:15-16`).
//! - Click navigates to the plugin's settings class declaration
//!   (`getPluginSettingsPointer`: settings search result name → class in the
//!   plugin declarations → origin `SourceLocation`); when the plugin or the
//!   settings target cannot be resolved the lens is skipped (`continue`).
//!
//! SDK adaptation (`language_features::CodeLens`, wit language-features.wit:49-54,
//! 97): a lens is a `range + title + command + argument` whose click runs
//! **this plugin's declared command** — there is no tooltip field and no
//! direct PSI navigation. We therefore:
//! - keep the official lens text as the title (the tooltip's plugin name is
//!   folded into the command argument instead),
//! - resolve the settings target with text-level evidence: the plugin module
//!   is found by matching the applied plugin name against the project's
//!   `plugin.yaml` manifests (`pluginInfo.id`, default = module directory
//!   name — official `DeclarationOfPluginDeclarationSchema.kt:47-59` "Module
//!   name is used by default"), the settings class FQN comes from
//!   `pluginInfo.settingsClass`, and the declaration line is a text scan for
//!   `interface <SimpleName>` in the plugin module's `src` / `src@jvm` tree
//!   (same heuristic class as `mainclass.rs`). Unresolved targets emit no
//!   lens, matching the official `continue`s.

/// One resolved lens: the key range anchors the plugin key on its line; the
/// `target` is the `path[:line]` argument for the plugin's `open-location`
/// command.
pub struct PluginLens {
    pub line: u32,
    pub start: u32,
    pub end: u32,
    /// Applied plugin name (kept for the tooltip parity record and tests;
    /// the SDK lens channel has no tooltip field).
    #[allow(dead_code)]
    pub plugin: String,
    pub target: String,
}

fn utf16_len(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}

/// Official `FileUtilsKt.isAmperModuleLikeFile`: `module.yaml` or
/// `*.module-template.yaml`, case-insensitive.
pub fn is_module_like_file(path: &str) -> bool {
    let file = path.rsplit(['/', '\\']).next().unwrap_or("");
    file.eq_ignore_ascii_case("module.yaml")
        || file.to_ascii_lowercase().ends_with(".module-template.yaml")
}

/// Strips matching surrounding quotes (single or double) from a YAML scalar.
fn unquote(v: &str) -> &str {
    let t = v.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

/// Scalar value after `key:` on a line of exactly `indent` spaces, if the
/// line is a mapping entry of that key.
fn scalar_at<'a>(line: &'a str, key: &str, indent: usize) -> Option<&'a str> {
    let pad = " ".repeat(indent);
    let rest = line.strip_prefix(&pad)?;
    let rest = rest.strip_prefix(key)?.strip_prefix(':')?;
    let v = rest.trim();
    if v.is_empty() { None } else { Some(unquote(v)) }
}

/// A parsed plugin manifest: `(id, dir, settings FQN or None)`.
struct PluginManifest {
    id: String,
    dir: String,
    settings_class: Option<String>,
}

/// Extracts `pluginInfo.id` / `pluginInfo.settingsClass` from a plugin.yaml
/// or module.yaml text (both carry the same plugin declaration surface; the
/// plugin.yaml replaces module.yaml for plugin modules).
fn manifest_info(text: &str) -> (Option<String>, Option<String>) {
    let mut in_info = false;
    let mut id = None;
    let mut class = None;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent == 0 {
            in_info = trimmed.starts_with("pluginInfo:")
                && trimmed["pluginInfo:".len()..].trim().is_empty();
            continue;
        }
        if !in_info || indent != 2 {
            continue;
        }
        if let Some(v) = scalar_at(line, "id", 2) {
            id = Some(v.to_string());
        }
        if let Some(v) = scalar_at(line, "settingsClass", 2) {
            class = Some(v.to_string());
        }
    }
    (id, class)
}

/// Reads one project-wide plugin.yaml (optionally its sibling module.yaml)
/// into a [`PluginManifest`]; the plugin id defaults to the module directory
/// name when `pluginInfo.id` is absent.
fn read_manifest(
    plugin_yaml_path: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<PluginManifest> {
    let text = read(plugin_yaml_path)?;
    let dir = plugin_yaml_path
        .replace('\\', "/")
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap_or_default();
    let (id, class) = manifest_info(&text);
    let (id, class) = if id.is_some() || class.is_some() {
        (id, class)
    } else {
        // Fall back to the sibling module.yaml (same plugin declaration
        // surface; ReadPluginsKt.kt reads moduleCtxModule.pluginInfo).
        let module_yaml = format!("{dir}/module.yaml");
        match read(&module_yaml) {
            Some(t) => manifest_info(&t),
            None => (None, None),
        }
    };
    let dir_name = dir.rsplit('/').next().unwrap_or("").to_string();
    Some(PluginManifest {
        id: id.unwrap_or(dir_name),
        dir,
        settings_class: class,
    })
}

/// True when `rest` starts an interface declaration named `name`: the
/// leading identifier run equals the name and the next char starts a
/// declaration body/inheritance clause (`:` `{` `<`) or the line ends.
fn decl_name_is(rest: &str, name: &str) -> bool {
    let rest = rest.trim_start();
    let run: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    if run != name {
        return false;
    }
    let after = rest[run.len()..].trim_start();
    after.is_empty() || after.starts_with(':') || after.starts_with('{') || after.starts_with('<')
}

/// Locates the `interface <SimpleName>` declaration line (0-based) of a
/// fully-qualified settings class inside the plugin module's source tree.
/// Text-level scan of `src` / `src@jvm` Kotlin files (same heuristic class
/// as `mainclass.rs`).
fn find_settings_declaration(
    root: &str,
    dir: &str,
    fqn: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<(String, u32)> {
    let simple = fqn.rsplit('.').next().unwrap_or(fqn);
    // The host glob is project-relative (SDK Project::find_files matches
    // root-relative paths); keep both forms so IPC-absolute manifest paths
    // still resolve.
    let dir_rel = dir
        .strip_prefix(root.trim_end_matches('/'))
        .map(|r| r.trim_start_matches('/'))
        .unwrap_or(dir);
    for d in [dir, dir_rel] {
        for folder in ["src", "src@jvm"] {
            let glob = format!("{d}/{folder}/**/*.kt");
            for path in find(&glob, 200) {
                let Some(text) = read(&path) else { continue };
                for (i, line) in text.lines().enumerate() {
                    let t = line.trim_start();
                    let rest = if let Some(r) = t.strip_prefix("interface ") {
                        r
                    } else if let Some(idx) = t.rfind(" interface ") {
                        // Inline modifiers before `interface` (e.g. `public interface X`).
                        &t[idx + " interface ".len()..]
                    } else {
                        continue;
                    };
                    if decl_name_is(rest, simple) {
                        return Some((path, i as u32));
                    }
                }
            }
        }
    }
    None
}

/// Computes the plugin settings lenses for one module-like document.
/// `find` is the host project file glob (`Project::find_files`); `read` must
/// be the project-resource reader (`Project::read_file`).
pub fn plugin_settings_lenses(
    root: &str,
    doc_path: &str,
    doc_text: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<PluginLens> {
    if !is_module_like_file(doc_path) {
        return Vec::new();
    }
    // Project-wide plugin manifests (the official AmperPluginDataProvider
    // extension list equivalent).
    let manifests: Vec<PluginManifest> = find("**/plugin.yaml", 100)
        .iter()
        .filter_map(|p| read_manifest(p, read))
        .collect();
    if manifests.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut in_plugins = false;
    for (i, line) in doc_text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        if indent == 0 {
            in_plugins =
                trimmed.starts_with("plugins:") && trimmed["plugins:".len()..].trim().is_empty();
            continue;
        }
        if !in_plugins || indent != 2 || trimmed.starts_with('-') {
            continue;
        }
        // Mapping key (optionally quoted); the lens anchors the key token,
        // mirroring the official `keyValue.key.textRange`.
        let raw_key: String = trimmed
            .split(':')
            .next()
            .unwrap_or(trimmed)
            .trim()
            .to_string();
        let key = unquote(&raw_key).to_string();
        if key.is_empty() {
            continue;
        }
        // Resolve the plugin by id; official behavior is `continue` when the
        // plugin data or the settings pointer cannot be resolved.
        let Some(m) = manifests.iter().find(|m| m.id == key) else {
            continue;
        };
        let Some(fqn) = &m.settings_class else {
            continue;
        };
        let Some((target_path, target_line)) =
            find_settings_declaration(root, &m.dir, fqn, find, read)
        else {
            continue;
        };
        let start = utf16_len(&line[..line.len() - line.trim_start().len()]);
        let end = start + utf16_len(&raw_key);
        out.push(PluginLens {
            line: i as u32,
            start,
            end,
            plugin: key,
            target: format!("{target_path}:{target_line}"),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture: app module applying plugin `demo`, a plugin module whose
    /// plugin.yaml carries `pluginInfo` (id + settingsClass) and a Kotlin
    /// settings interface in its source tree.
    struct Fixture {
        files: Vec<(String, String)>,
    }

    impl Fixture {
        fn standard() -> Self {
            Self {
                files: vec![
                    (
                        "/proj/app/module.yaml".into(),
                        "product: jvm/app\n\nplugins:\n  demo:\n    enabled: true\n".into(),
                    ),
                    (
                        "/proj/demo/plugin.yaml".into(),
                        "product: jvm/amper-plugin\npluginInfo:\n  id: demo\n  settingsClass: com.example.DemoSettings\n".into(),
                    ),
                    (
                        "/proj/demo/src/main/kotlin/com/example/Demo.kt".into(),
                        "package com.example\n\ninterface DemoSettings {\n  val verbose: Boolean\n}\n".into(),
                    ),
                ],
            }
        }

        fn module_text(&self) -> String {
            self.files[0].1.clone()
        }

        fn find(&self, _glob: &str, _limit: u32) -> Vec<String> {
            self.files.iter().map(|(p, _)| p.clone()).collect()
        }

        fn read(&self, p: &str) -> Option<String> {
            let p = p.replace('\\', "/");
            self.files
                .iter()
                .find(|(fp, _)| *fp == p)
                .map(|(_, t)| t.clone())
        }
    }

    #[test]
    fn lens_per_plugins_key_targets_the_settings_interface() {
        let f = Fixture::standard();
        let text = f.module_text();
        let out = plugin_settings_lenses(
            "/proj",
            "/proj/app/module.yaml",
            &text,
            &|g, l| f.find(g, l),
            &|p| f.read(p),
        );
        assert_eq!(out.len(), 1, "one lens per resolvable plugin key");
        let l = &out[0];
        assert_eq!(l.line, 3);
        assert_eq!(l.plugin, "demo");
        // Key range covers `demo` (UTF-16 cols 2..6).
        assert_eq!((l.start, l.end), (2, 6));
        // Click target = the Kotlin interface declaration line (0-based).
        assert_eq!(l.target, "/proj/demo/src/main/kotlin/com/example/Demo.kt:2");
    }

    #[test]
    fn module_templates_are_in_scope_but_project_and_plugin_yaml_are_not() {
        let f = Fixture::standard();
        let text = f.module_text();
        // Templates share the module.yaml surface (isAmperModuleLikeFile).
        assert!(
            !plugin_settings_lenses(
                "/proj",
                "/proj/app/t.module-template.yaml",
                &text,
                &|g, l| f.find(g, l),
                &|p| f.read(p)
            )
            .is_empty()
        );
        // FileUtilsKt.kt:100-102: project.yaml and plugin.yaml are excluded.
        assert!(
            plugin_settings_lenses(
                "/proj",
                "/proj/project.yaml",
                &text,
                &|g, l| f.find(g, l),
                &|p| f.read(p)
            )
            .is_empty()
        );
        assert!(
            plugin_settings_lenses(
                "/proj",
                "/proj/plugin.yaml",
                &text,
                &|g, l| f.find(g, l),
                &|p| f.read(p)
            )
            .is_empty()
        );
    }

    #[test]
    fn unresolvable_targets_emit_no_lens() {
        let f = Fixture::standard();
        let text = f.module_text();
        // Plugin name with no matching manifest: skipped (official `continue`).
        let other = "product: jvm/app\n\nplugins:\n  nope:\n";
        assert!(
            plugin_settings_lenses(
                "/proj",
                "/proj/app/module.yaml",
                other,
                &|g, l| f.find(g, l),
                &|p| f.read(p)
            )
            .is_empty()
        );
        // Manifest without settingsClass: skipped too.
        let mut f2 = Fixture::standard();
        f2.files[1].1 = "product: jvm/amper-plugin\npluginInfo:\n  id: demo\n".into();
        assert!(
            plugin_settings_lenses(
                "/proj",
                "/proj/app/module.yaml",
                &text,
                &|g, l| f2.find(g, l),
                &|p| f2.read(p)
            )
            .is_empty()
        );
        // settingsClass declared but no Kotlin source declares the interface.
        let mut f3 = Fixture::standard();
        f3.files.pop();
        assert!(
            plugin_settings_lenses(
                "/proj",
                "/proj/app/module.yaml",
                &text,
                &|g, l| f3.find(g, l),
                &|p| f3.read(p)
            )
            .is_empty()
        );
    }

    #[test]
    fn plugin_id_defaults_to_module_directory_name() {
        let mut f = Fixture::standard();
        f.files[1].1 =
            "product: jvm/amper-plugin\npluginInfo:\n  settingsClass: com.example.DemoSettings\n"
                .into();
        f.files[2].1 = "interface DemoSettings {}\n".into();
        let text = f.module_text();
        let out = plugin_settings_lenses(
            "/proj",
            "/proj/app/module.yaml",
            &text,
            &|g, l| f.find(g, l),
            &|p| f.read(p),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].plugin, "demo");
        assert_eq!(
            out[0].target,
            "/proj/demo/src/main/kotlin/com/example/Demo.kt:0"
        );
    }

    #[test]
    fn sibling_module_yaml_plugin_info_is_used_when_plugin_yaml_has_none() {
        let mut f = Fixture::standard();
        f.files[1].1 = "product: jvm/amper-plugin\n".into();
        f.files.push((
            "/proj/demo/module.yaml".into(),
            "product: jvm/amper-plugin\npluginInfo:\n  id: demo\n  settingsClass: com.example.DemoSettings\n".into(),
        ));
        let text = f.module_text();
        let out = plugin_settings_lenses(
            "/proj",
            "/proj/app/module.yaml",
            &text,
            &|g, l| f.find(g, l),
            &|p| f.read(p),
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].plugin, "demo");
    }

    #[test]
    fn decl_name_is_requires_a_real_declaration_boundary() {
        assert!(decl_name_is("DemoSettings {", "DemoSettings"));
        assert!(decl_name_is("DemoSettings: Base", "DemoSettings"));
        assert!(decl_name_is("DemoSettings<T>", "DemoSettings"));
        assert!(decl_name_is("DemoSettings", "DemoSettings"));
        assert!(!decl_name_is("DemoSettingsEx {}", "DemoSettings"));
        assert!(!decl_name_is("DemoSettings2 {}", "DemoSettings"));
    }
}
