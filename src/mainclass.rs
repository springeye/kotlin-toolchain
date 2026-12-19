//! Heuristic Kotlin main-class value completion for `settings.jvm.mainClass`
//! (`AmperKotlinMainClassCompletionProvider`, plugin.xml:632).
//!
//! The official provider queries the Kotlin function index for `fun main` and
//! derives the JVM entry point from the containing class/object or the file
//! facade (`JvmFileClassUtil.getJavaFileFacadeFqName`). This plugin has no
//! Kotlin PSI/index available, so this is a documented heuristic:
//!
//! - Scan the module's JVM source folders (`src/**` and `src@jvm/**`) for
//!   `.kt` files via `Project::find_files` / `Project::read_file`.
//! - Detect a top-level `fun main(` declaration with a small line scanner
//!   (comments stripped; `suspend fun main(...)` / `fun main() =` match too).
//! - Derive the JVM file-facade FQ name from the file name plus the file's
//!   `package` declaration: `main.kt` in package `com.example` ->
//!   `com.example.MainKt`; no package -> `MainKt`.
//!
//! Results are cached in `host::storage` as
//! `{source_files, fingerprint, classes}` keyed by the normalized module
//! directory (same invalidation model as `cache.rs`: the fingerprint hashes
//! the scanned paths and contents, so any edit/add/remove re-scans). The
//! read/scan work is memoized per call: every source file is read at most
//! once and only the scanned set is fingerprinted, keeping the provider
//! inside the host's 500 ms per-call budget for normal module sizes.
//! With no candidates (no JVM source files / no `fun main`) completion is
//! gracefully empty.

use crate::completion::normalize_schema_path;
use openidea_plugin::host;
use openidea_plugin::providers::{CompletionItem, CompletionKind};

/// storage prefix; the normalized module directory is appended.
pub const CACHE_KEY_PREFIX: &str = "kotlin-toolchain/main-classes/";

/// Hard cap on source files read per scan, protecting the 500 ms host budget.
pub const MAX_SOURCE_FILES: usize = 200;

/// Upper bound passed to `Project::find_files`.
const FIND_LIMIT: u32 = 500;

/// `settings.jvm.mainClass` value position, gated to `jvm/app` (the official
/// schema entry carries `@ProductTypeSpecific(JVM_APP)` and the value provider
/// is gated on `StringType.Semantics.JvmMainClass`). Returns the value draft
/// typed after the colon (possibly empty) when the caret is on that value.
pub fn value_position(
    line_prefix: &str,
    parent_path: &[String],
    product_type: Option<&str>,
) -> Option<String> {
    if product_type != Some("jvm/app") {
        return None;
    }
    let trimmed = line_prefix.trim_start();
    let (key, rest) = trimmed.split_once(':')?;
    if key.trim() != "mainClass" {
        return None;
    }
    let normalized = normalize_schema_path(parent_path);
    let refs: Vec<&str> = normalized.iter().map(String::as_str).collect();
    if refs != ["settings", "jvm"] {
        return None;
    }
    let draft = rest.split('#').next().unwrap_or(rest).trim();
    let draft = draft.trim_matches('"').trim_matches('\'').trim();
    Some(draft.to_string())
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// True when `code` contains `fun main(...)` (whitespace allowed between the
/// tokens, word boundaries around `fun`/`main`). `suspend fun main(...)` and
/// expression bodies (`fun main() = ...`) both match.
fn contains_fun_main(code: &str) -> bool {
    let bytes = code.as_bytes();
    let mut from = 0;
    while let Some(rel) = code[from..].find("fun") {
        let pos = from + rel;
        let before_ok = pos == 0 || !is_ident_byte(bytes[pos - 1]);
        let mut j = pos + 3;
        let after_fun = j < bytes.len() && bytes[j].is_ascii_whitespace();
        if before_ok && after_fun {
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if code[j..].starts_with("main") {
                let end = j + "main".len();
                let after_main_ok = end >= bytes.len() || !is_ident_byte(bytes[end]);
                if after_main_ok {
                    let mut k = end;
                    while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    if k < bytes.len() && bytes[k] == b'(' {
                        return true;
                    }
                }
            }
        }
        from = pos + 3;
    }
    false
}

/// Heuristic `fun main(` detection: strips `//` line comments, `*` doc
/// comment lines and `/* ... */` block comments; brackets/strings are not
/// parsed (acceptable heuristic, anchored to the Kotlin source fixtures).
pub fn has_kotlin_main(text: &str) -> bool {
    let mut in_block_comment = false;
    for raw in text.lines() {
        let mut line = raw.trim();
        loop {
            if in_block_comment {
                if let Some(pos) = line.find("*/") {
                    in_block_comment = false;
                    line = line[pos + 2..].trim();
                    continue;
                }
                line = "";
                break;
            }
            if let Some(rest) = line.strip_prefix("/*") {
                if let Some(pos) = rest.find("*/") {
                    line = rest[pos + 2..].trim();
                    continue;
                }
                in_block_comment = true;
                line = "";
                break;
            }
            break;
        }
        if line.is_empty() || line.starts_with("//") || line.starts_with('*') {
            continue;
        }
        let code = line.split("//").next().unwrap_or(line);
        if contains_fun_main(code) {
            return true;
        }
    }
    false
}

/// The `package` declaration of a Kotlin file (leading comments ignored).
pub(crate) fn package_of(text: &str) -> Option<String> {
    let mut in_block_comment = false;
    for raw in text.lines() {
        let mut line = raw.trim();
        if in_block_comment {
            if let Some(pos) = line.find("*/") {
                in_block_comment = false;
                line = line[pos + 2..].trim();
            } else {
                continue;
            }
        }
        if line.starts_with("/*") {
            if let Some(pos) = line.find("*/") {
                line = line[pos + 2..].trim();
            } else {
                in_block_comment = true;
                continue;
            }
        }
        if line.is_empty() || line.starts_with("//") || line.starts_with('*') {
            continue;
        }
        let rest = line.strip_prefix("package")?;
        if !rest.starts_with(char::is_whitespace) {
            return None;
        }
        let name = rest
            .trim()
            .split(|c: char| c.is_whitespace() || c == ';' || c == '/')
            .next()
            .unwrap_or("");
        if name.is_empty()
            || !name.split('.').all(|seg| {
                !seg.is_empty()
                    && seg
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
            })
        {
            return None;
        }
        return Some(name.to_string());
    }
    None
}

/// Kotlin JVM file-facade class name from a `.kt` path: `main.kt` ->
/// `MainKt` (official `JvmFileClassUtil.getJavaFileFacadeFqName` shape).
fn facade_class_name(path: &str) -> Option<String> {
    let file = path.rsplit(['/', '\\']).next()?;
    let stem = file.strip_suffix(".kt")?;
    if stem.is_empty() {
        return None;
    }
    let mut chars = stem.chars();
    let first = chars.next()?;
    let mut out = String::new();
    for c in first.to_uppercase() {
        out.push(c);
    }
    out.push_str(chars.as_str());
    out.push_str("Kt");
    Some(out)
}

/// Derives sorted unique main-class FQ names from `(path, content)` pairs.
pub fn candidates_from_sources(sources: &[(String, String)]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (path, text) in sources {
        if !has_kotlin_main(text) {
            continue;
        }
        let Some(class) = facade_class_name(path) else {
            continue;
        };
        let fq = match package_of(text) {
            Some(pkg) => format!("{pkg}.{class}"),
            None => class,
        };
        if !out.contains(&fq) {
            out.push(fq);
        }
    }
    out.sort();
    out
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn fingerprint(contents: &[(String, String)]) -> String {
    contents
        .iter()
        .map(|(p, c)| format!("{p}:{}:{:016x}", c.len(), fnv1a(c.as_bytes())))
        .collect::<Vec<_>>()
        .join("|")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct CacheEntry {
    source_files: Vec<String>,
    fingerprint: String,
    classes: Vec<String>,
}

fn cache_key(module_dir: &str) -> String {
    format!("{CACHE_KEY_PREFIX}{module_dir}")
}

fn normalize_path(p: &str) -> String {
    let p = p.replace('\\', "/");
    let mut s = p.as_str();
    while s.len() > 1 && s.ends_with('/') {
        s = &s[..s.len() - 1];
    }
    s.to_string()
}

/// Relative module directory from `root`, or `None` when outside the root.
fn module_rel(root: &str, module_dir: &str) -> Option<String> {
    let root = normalize_path(root);
    let module_dir = normalize_path(module_dir);
    if module_dir == root {
        return Some(String::new());
    }
    if root.is_empty() {
        return Some(module_dir.trim_start_matches('/').to_string());
    }
    module_dir
        .strip_prefix(&format!("{root}/"))
        .map(str::to_string)
}

fn source_glob(rel: &str, folder: &str) -> String {
    if rel.is_empty() {
        format!("{folder}/**/*.kt")
    } else {
        format!("{rel}/{folder}/**/*.kt")
    }
}

/// Source files under the module's JVM source folders (`src` and `src@jvm`),
/// filtered defensively to that prefix regardless of the glob backend.
fn find_source_files(
    root: &str,
    module_dir: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
) -> Vec<String> {
    let rel = match module_rel(root, module_dir) {
        Some(r) => r,
        None => return Vec::new(),
    };
    let mut out: Vec<String> = Vec::new();
    for folder in ["src", "src@jvm"] {
        let glob = source_glob(&rel, folder);
        for path in find(&glob, FIND_LIMIT) {
            let path = normalize_path(&path);
            if !path.ends_with(".kt") {
                continue;
            }
            let in_module = path
                .strip_prefix(&format!("{module_dir}/"))
                .map(str::to_string)
                .or_else(|| {
                    if module_dir == "/" {
                        Some(path.trim_start_matches('/').to_string())
                    } else {
                        None
                    }
                });
            let Some(sub) = in_module else { continue };
            if !(sub.starts_with("src/") || sub.starts_with("src@jvm/")) {
                continue;
            }
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    out.truncate(MAX_SOURCE_FILES);
    out
}

/// Cached main-class candidates for the module owning `doc_path`.
pub fn cached_candidates(
    root: &str,
    doc_path: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<String> {
    let doc_path = normalize_path(doc_path);
    let module_dir = match doc_path.rsplit_once('/') {
        Some((dir, _)) => dir.to_string(),
        None => return Vec::new(),
    };
    let files = find_source_files(root, &module_dir, find);
    if files.is_empty() {
        return Vec::new();
    }
    let mut contents: Vec<(String, String)> = Vec::with_capacity(files.len());
    for path in &files {
        if let Some(text) = read(path) {
            contents.push((path.clone(), text));
        }
    }
    if contents.is_empty() {
        return Vec::new();
    }
    let fp = fingerprint(&contents);
    let key = cache_key(&module_dir);
    if let Ok(Some(value)) = host::storage::get(&key)
        && let Ok(entry) = serde_json::from_str::<CacheEntry>(&value)
        && entry.fingerprint == fp
    {
        return entry.classes;
    }
    let classes = candidates_from_sources(&contents);
    let entry = CacheEntry {
        source_files: contents.iter().map(|(p, _)| p.clone()).collect(),
        fingerprint: fp,
        classes: classes.clone(),
    };
    if let Ok(json) = serde_json::to_string(&entry) {
        let _ = host::storage::set(&key, &json);
    }
    classes
}

/// Completion items for `settings.jvm.mainClass` values. `typed` is the
/// value draft after `mainClass:`; candidates are narrowed by prefix when
/// non-empty (the front end also filters).
pub fn completions(
    root: &str,
    doc_path: &str,
    typed: &str,
    find: &dyn Fn(&str, u32) -> Vec<String>,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<CompletionItem> {
    cached_candidates(root, doc_path, find, read)
        .into_iter()
        .filter(|fq| typed.is_empty() || fq.starts_with(typed))
        .map(|fq| {
            let mut it = CompletionItem::new(&fq, CompletionKind::Value);
            it.detail = Some("Kotlin main class".to_string());
            it
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn detects_top_level_main_forms() {
        assert!(has_kotlin_main("fun main() {}\n"));
        assert!(has_kotlin_main(
            "package x\n\nfun main(args: Array<String>) {\n}\n"
        ));
        assert!(has_kotlin_main("suspend fun main() = run()\n"));
        assert!(has_kotlin_main("@JvmStatic\nfun  main ( ) {}\n"));
        assert!(!has_kotlin_main("fun mainHelper() {}\n"));
        assert!(!has_kotlin_main("// fun main() {}\n"));
        assert!(!has_kotlin_main("/*\nfun main() {}\n*/\n"));
        assert!(!has_kotlin_main("class A { fun foo() = 1 }\n"));
    }

    #[test]
    fn derives_file_facade_fq_names() {
        let sources = vec![
            (
                "/p/app/src/main.kt".to_string(),
                "package com.example\n\nfun main() {}\n".to_string(),
            ),
            (
                "/p/app/src/kotlin/Foo.kt".to_string(),
                "package com.acme.util\nsuspend fun main(args: Array<String>) {}\n".to_string(),
            ),
            (
                "/p/app/src@jvm/Root.kt".to_string(),
                "fun main() {}\n".to_string(),
            ),
            (
                "/p/app/src/NoMain.kt".to_string(),
                "package com.example\nfun helper() {}\n".to_string(),
            ),
        ];
        assert_eq!(
            candidates_from_sources(&sources),
            vec![
                "RootKt".to_string(),
                "com.acme.util.FooKt".to_string(),
                "com.example.MainKt".to_string(),
            ]
        );
    }

    #[test]
    fn package_declaration_is_read_past_comments() {
        assert_eq!(
            package_of("// header\n/* block */\npackage com.example.app\nfun main() {}\n"),
            Some("com.example.app".to_string())
        );
        assert_eq!(package_of("fun main() {}\n"), None);
    }

    #[test]
    fn value_position_gates_jvm_app_and_path() {
        let path = vec!["settings".to_string(), "jvm".to_string()];
        assert_eq!(
            value_position("    mainClass: com.ex", &path, Some("jvm/app")),
            Some("com.ex".to_string())
        );
        assert_eq!(
            value_position("    mainClass:", &path, Some("jvm/app")),
            Some(String::new())
        );
        assert_eq!(
            value_position("    mainClass: x", &path, Some("kmp/lib")),
            None
        );
        assert_eq!(value_position("    mainClass: x", &path, None), None);
        let other = vec!["settings".to_string(), "kotlin".to_string()];
        assert_eq!(
            value_position("    mainClass: x", &other, Some("jvm/app")),
            None
        );
        assert_eq!(
            value_position("    release: 21", &path, Some("jvm/app")),
            None
        );
    }

    #[test]
    fn scans_module_sources_and_caches_by_fingerprint() {
        let mock = MockHost::install().with_capabilities(&["project.read", "storage"]);
        let root = "/ktc-main-proj";
        mock.set_project_root(Some(root));
        mock.add_file(&format!("{root}/app/module.yaml"), "product: jvm/app\n");
        mock.add_file(
            &format!("{root}/app/src/main.kt"),
            "package com.example\nfun main() {}\n",
        );
        mock.add_file(
            &format!("{root}/app/src@jvm/Jvm.kt"),
            "package com.example.jvm\nfun main() {}\n",
        );
        mock.add_file(
            &format!("{root}/app/test/Main.kt"),
            "package com.example\nfun main() {}\n",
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
        let first = cached_candidates(root, &doc_path, &find, &read);
        assert_eq!(
            first,
            vec![
                "com.example.MainKt".to_string(),
                "com.example.jvm.JvmKt".to_string()
            ]
        );
        assert!(
            mock.storage()
                .keys()
                .any(|k| k.starts_with(CACHE_KEY_PREFIX)),
            "fingerprint cache must be written to storage"
        );
        // Content edit invalidates the fingerprint and re-derives (file list
        // unchanged, so this proves the fingerprint covers file contents).
        mock.add_file(
            &format!("{root}/app/src/main.kt"),
            "package com.example\nfun helper() {}\n",
        );
        let second = cached_candidates(root, &doc_path, &find, &read);
        assert_eq!(second, vec!["com.example.jvm.JvmKt".to_string()]);
        // Completion items carry the FQ label and prefix filtering.
        let items = completions(root, &doc_path, "com.example.", &find, &read);
        let labels: Vec<String> = items.iter().map(|i| i.label.clone()).collect();
        assert_eq!(labels, vec!["com.example.jvm.JvmKt".to_string()]);
    }

    #[test]
    fn empty_when_no_candidates() {
        let root = "/ktc-main-empty";
        let find = |_glob: &str, _limit: u32| Vec::new();
        let read = |_p: &str| None;
        assert!(completions(root, &format!("{root}/app/module.yaml"), "", &find, &read).is_empty());
    }
}
