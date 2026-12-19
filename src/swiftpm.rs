//! SwiftPM dependency value completion helpers.
//!
//! Official evidence: `AmperSwiftPackageDependencyCompletionProvider.kt:38-57`
//! suggests the two dependency variant keys `swiftPackage` /
//! `localSwiftPackage` (implemented in `completion.rs`). This module adds the
//! value-position refinements for the fields those objects expose
//! (`SwiftPMDependencySchema.kt`):
//!
//! - `localSwiftPackage.path` -> directories containing a `Package.swift`
//!   found via `Project::find_files("**/Package.swift")` (documented
//!   heuristic; the official plugin relies on its Path reference/PSI index).
//! - `swiftPackage.repository` -> repository URLs already declared in
//!   `swiftPackage:` blocks of the project's `module.yaml` files (documented
//!   heuristic "remote from declared sources"; no network access).
//!
//! Both lists are cached in `host::storage` keyed by the normalized project
//! root and the host project generation (`Project::generation`), so repeated
//! completion keystrokes in the same workspace generation do no file IO.
//! When the generation API is unavailable the cache is bypassed and the
//! bounded scan (`MAX_SWIFT_FILES` / `MAX_MODULE_FILES`) runs directly.

use openidea_plugin::host;
use openidea_plugin::providers::{CompletionItem, CompletionKind};

const PACKAGES_KEY_PREFIX: &str = "kotlin-toolchain/swiftpm-local-packages/";
const REPOS_KEY_PREFIX: &str = "kotlin-toolchain/swiftpm-remote-repos/";

const MAX_SWIFT_FILES: usize = 150;
const MAX_MODULE_FILES: usize = 100;
const FIND_LIMIT: u32 = 300;

#[derive(serde::Serialize, serde::Deserialize)]
struct GenCache {
    generation: Option<u64>,
    values: Vec<String>,
}

fn normalize(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut s = p.as_str();
    while s.len() > 1 && s.ends_with('/') {
        s = &s[..s.len() - 1];
    }
    s.to_string()
}

fn cache_get(prefix: &str, root: &str, generation: Option<u64>) -> Option<Vec<String>> {
    let generation = generation?;
    let key = format!("{prefix}{}", crate::norm_root(root));
    let raw = host::storage::get(&key).ok()??;
    let entry: GenCache = serde_json::from_str(&raw).ok()?;
    if entry.generation == Some(generation) {
        Some(entry.values)
    } else {
        None
    }
}

fn cache_set(prefix: &str, root: &str, generation: Option<u64>, values: &[String]) {
    let Some(generation) = generation else { return };
    let key = format!("{prefix}{}", crate::norm_root(root));
    let entry = GenCache {
        generation: Some(generation),
        values: values.to_vec(),
    };
    if let Ok(json) = serde_json::to_string(&entry) {
        let _ = host::storage::set(&key, &json);
    }
}

/// Relative path from `from_dir` to `target_dir` (both absolute `/` paths).
fn relative_dir(from_dir: &str, target_dir: &str) -> String {
    let from: Vec<&str> = from_dir.split('/').filter(|s| !s.is_empty()).collect();
    let target: Vec<&str> = target_dir.split('/').filter(|s| !s.is_empty()).collect();
    let mut common = 0;
    while common < from.len() && common < target.len() && from[common] == target[common] {
        common += 1;
    }
    let mut parts: Vec<&str> = vec![".."; from.len() - common];
    for seg in &target[common..] {
        parts.push(seg);
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// Directories containing a `Package.swift`, relative to `module_dir`.
pub fn local_packages(
    _root: &str,
    module_dir: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
) -> Vec<String> {
    let module_dir = normalize(module_dir);
    let mut dirs: Vec<String> = Vec::new();
    for path in find("**/Package.swift", FIND_LIMIT) {
        let path = normalize(&path);
        if !path.ends_with("/Package.swift") && path != "Package.swift" {
            continue;
        }
        let dir = path
            .strip_suffix("/Package.swift")
            .or_else(|| path.strip_suffix("Package.swift"))
            .unwrap_or("")
            .trim_end_matches('/');
        if dir.is_empty() {
            continue;
        }
        let rel = relative_dir(&module_dir, dir);
        if rel == "." {
            continue;
        }
        if !dirs.contains(&rel) {
            dirs.push(rel);
        }
        if dirs.len() >= MAX_SWIFT_FILES {
            break;
        }
    }
    dirs.sort();
    dirs
}

/// Parse `swiftPackage:` blocks of a module.yaml and collect `repository:`
/// scalar values (quoted or bare). Documented heuristic: no YAML/PSI model
/// for cross-file remote package declarations in this batch.
pub fn remote_repos_from_module_yaml(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut swift_indent: Option<usize> = None;
    let mut repo_indent: Option<usize> = None;
    for raw in text.lines() {
        let trimmed = raw.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - trimmed.len();
        if let Some(ci) = swift_indent
            && indent <= ci
            && !trimmed.starts_with('-')
        {
            swift_indent = None;
            repo_indent = None;
        }
        if let Some(ri) = repo_indent
            && indent <= ri
        {
            repo_indent = None;
        }
        let content = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some((key, rest)) = content.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let rest = rest.trim();
        if key == "swiftPackage" && rest.is_empty() {
            swift_indent = Some(indent);
            continue;
        }
        if key == "swiftPackage" && rest.starts_with('{') {
            // Inline flow mapping form: `swiftPackage: { repository: "..." }`.
            if let Some(pos) = rest.find("repository") {
                let after = rest[pos + "repository".len()..].trim_start();
                if let Some(v) = after.strip_prefix(':') {
                    let v = v.trim_start();
                    let val = if let Some(inner) = v.strip_prefix('"') {
                        inner.split('"').next().unwrap_or("")
                    } else if let Some(inner) = v.strip_prefix('\'') {
                        inner.split('\'').next().unwrap_or("")
                    } else {
                        v.split([',', '}', ' ']).next().unwrap_or("")
                    };
                    if !val.is_empty() && !out.iter().any(|x| x == val) {
                        out.push(val.to_string());
                    }
                }
            }
            continue;
        }
        if key == "repository" && swift_indent.is_some() {
            if rest.is_empty() {
                repo_indent = Some(indent);
                continue;
            }
            let val = rest
                .split('#')
                .next()
                .unwrap_or(rest)
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            if !val.is_empty()
                && (val.starts_with("http://") || val.starts_with("https://") || val.contains('/'))
                && !out.iter().any(|x| x == val)
            {
                out.push(val.to_string());
            }
            continue;
        }
        if key == "value" && repo_indent.is_some() && rest.is_empty() {
            // `repository:\n  value:` handled on next line below.
            continue;
        }
        if repo_indent.is_some() && key == "value" && !rest.is_empty() {
            let val = rest
                .split('#')
                .next()
                .unwrap_or(rest)
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            if !val.is_empty() && !out.iter().any(|x| x == val) {
                out.push(val.to_string());
            }
        }
    }
    out
}

pub fn remote_repositories(
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for path in find("**/module.yaml", FIND_LIMIT)
        .into_iter()
        .take(MAX_MODULE_FILES)
    {
        if out.len() >= MAX_SWIFT_FILES {
            break;
        }
        for repo in remote_repos_from_module_yaml(read(&normalize(&path)).as_deref().unwrap_or(""))
        {
            if !out.contains(&repo) {
                out.push(repo);
            }
        }
    }
    out.sort();
    out
}

fn cached_local_packages(
    root: &str,
    module_dir: &str,
    generation: Option<u64>,
    find: &dyn Fn(&str, u32) -> Vec<String>,
) -> Vec<String> {
    let key_root = format!("{root}|{module_dir}");
    if let Some(hit) = cache_get(PACKAGES_KEY_PREFIX, &key_root, generation) {
        return hit;
    }
    let values = local_packages(root, module_dir, find);
    cache_set(PACKAGES_KEY_PREFIX, &key_root, generation, &values);
    values
}

fn cached_remote_repos(
    root: &str,
    generation: Option<u64>,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    if let Some(hit) = cache_get(REPOS_KEY_PREFIX, root, generation) {
        return hit;
    }
    let values = remote_repositories(find, read);
    cache_set(REPOS_KEY_PREFIX, root, generation, &values);
    values
}

/// Ancestor mapping-key stack (including `- key:` list-item mapping keys) for
/// `line_idx`: indentation-based, same shape as `key_path_at_indent` but list
/// mapping keys are included so `dependencies -> localSwiftPackage` and
/// `dependencies -> swiftPackage -> repository` resolve.
#[allow(clippy::too_many_arguments)]
fn ancestor_keys(doc_text: &str, line_idx: usize, cursor_indent: usize) -> Vec<String> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    for (i, line) in doc_text.lines().enumerate() {
        if i >= line_idx {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let content = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        let Some(colon) = content.find(':') else {
            continue;
        };
        let key = content[..colon].trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@')
        {
            continue;
        }
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        stack.push((indent, key.to_string()));
    }
    stack.retain(|(ind, _)| *ind < cursor_indent);
    stack.into_iter().map(|(_, k)| k).collect()
}

/// Value completion items for SwiftPM fields, or `None` when the cursor is
/// not on one of the SwiftPM value positions.
#[allow(clippy::too_many_arguments)]
pub fn value_completions(
    root: &str,
    doc_path: &str,
    doc_text: &str,
    line_idx: usize,
    line_prefix: &str,
    generation: Option<u64>,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Vec<CompletionItem>> {
    let trimmed = line_prefix.trim_start();
    let (key, rest) = trimmed.split_once(':')?;
    let key = key.trim();
    if !matches!(key, "path" | "repository" | "value") {
        return None;
    }
    let cursor_indent = line_prefix.len() - line_prefix.trim_start().len();
    let ancestors = ancestor_keys(doc_text, line_idx, cursor_indent);
    let draft = rest.split('#').next().unwrap_or(rest).trim();
    let is_local_path = key == "path"
        && ancestors.last().is_some_and(|k| k == "localSwiftPackage")
        && draft.is_empty();
    let is_remote_repo = draft.is_empty()
        && ((key == "repository" && ancestors.iter().any(|k| k == "swiftPackage"))
            || (key == "value"
                && ancestors.iter().any(|k| k == "swiftPackage")
                && ancestors.last().is_some_and(|k| k == "repository")));
    if is_local_path {
        let module_dir = doc_path
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        let dirs = cached_local_packages(root, &module_dir, generation, find);
        return Some(
            dirs.into_iter()
                .map(|p| {
                    let mut it = CompletionItem::new(&p, CompletionKind::Folder);
                    it.detail = Some("local Swift package".to_string());
                    it
                })
                .collect(),
        );
    }
    if is_remote_repo {
        let repos = cached_remote_repos(root, generation, find, read);
        return Some(
            repos
                .into_iter()
                .map(|r| {
                    let mut it = CompletionItem::new(&r, CompletionKind::Reference);
                    it.detail = Some("declared Swift package".to_string());
                    it
                })
                .collect(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn parses_remote_repositories_from_module_yaml() {
        let text = "dependencies:\n  - swiftPackage:\n      repository: \"https://github.com/firebase/firebase-ios-sdk.git\"\n      version: 12.17.0\n      products: [FirebaseAnalytics]\n  - swiftPackage:\n      repository: https://github.com/googlemaps/ios-maps-sdk.git\n      version:\n        value: 10.6.0\n        type: from\n";
        assert_eq!(
            remote_repos_from_module_yaml(text),
            vec![
                "https://github.com/firebase/firebase-ios-sdk.git".to_string(),
                "https://github.com/googlemaps/ios-maps-sdk.git".to_string()
            ]
        );
        // Inline flow form.
        assert_eq!(
            remote_repos_from_module_yaml(
                "dependencies:\n  - swiftPackage: { repository: \"https://x/y.git\", version: 1 }\n"
            ),
            vec!["https://x/y.git".to_string()]
        );
        // Local packages do not contribute remote URLs.
        assert!(
            remote_repos_from_module_yaml(
                "dependencies:\n  - localSwiftPackage:\n      path: pkg\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn local_packages_relative_to_module() {
        let root = "/proj";
        let find = |glob: &str, _limit: u32| -> Vec<String> {
            if glob == "**/Package.swift" {
                vec![
                    "/proj/shared/PkgA/Package.swift".to_string(),
                    "/proj/app/vendor/PkgB/Package.swift".to_string(),
                ]
            } else {
                Vec::new()
            }
        };
        let from_root = local_packages(root, "/proj/app", &find);
        assert_eq!(
            from_root,
            vec!["../shared/PkgA".to_string(), "vendor/PkgB".to_string()]
        );
    }

    #[test]
    fn value_completions_gate_swiftpm_fields_and_cache_by_generation() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        let root = "/ktc-swift";
        mock.set_project_root(Some(root));
        mock.add_file(&format!("{root}/app/module.yaml"), "product: ios/app\n");
        mock.add_file(
            &format!("{root}/shared/Pkg/Package.swift"),
            "// swift-tools-version:5.9\n",
        );
        mock.add_file(
            &format!("{root}/other/module.yaml"),
            "dependencies:\n  - swiftPackage:\n      repository: \"https://github.com/firebase/firebase-ios-sdk.git\"\n",
        );
        let doc_path = format!("{root}/app/module.yaml");
        let find = |glob: &str, limit: u32| {
            openidea_plugin::host::project_of(&doc_path)
                .and_then(|pj| pj.find_files(glob, limit).ok())
                .unwrap_or_default()
        };
        let read = |p: &str| {
            openidea_plugin::host::project_of(&doc_path).and_then(|pj| pj.read_file(p).ok())
        };
        let generation = Some(1u64);

        // localSwiftPackage.path value position.
        let text = "dependencies:\n  - localSwiftPackage:\n      path: \n";
        let items = value_completions(
            root,
            &doc_path,
            text,
            2,
            "      path: ",
            generation,
            &find,
            &read,
        )
        .expect("path value position");
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, vec!["../shared/Pkg".to_string()]);
        assert!(
            mock.storage()
                .keys()
                .any(|k| k.starts_with(PACKAGES_KEY_PREFIX)),
            "local package list cached in storage"
        );

        // swiftPackage.repository value position: remote repos from declared module.yaml.
        let text2 = "dependencies:\n  - swiftPackage:\n      repository: \n";
        let items2 = value_completions(
            root,
            &doc_path,
            text2,
            2,
            "      repository: ",
            generation,
            &find,
            &read,
        )
        .expect("repository value position");
        let labels2: Vec<String> = items2.iter().map(|i| i.label.clone()).collect();
        assert_eq!(
            labels2,
            vec!["https://github.com/firebase/firebase-ios-sdk.git".to_string()]
        );

        // Unrelated path key is not claimed.
        let unrelated = "dependencies:\n  - //lib\n    path: \n";
        assert!(
            value_completions(
                root,
                &doc_path,
                unrelated,
                2,
                "    path: ",
                generation,
                &find,
                &read
            )
            .is_none()
        );
    }
}
