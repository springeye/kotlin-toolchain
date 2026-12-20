//! Data model + parsing for Kotlin Toolchain `project.yaml` / `module.yaml` / catalog.
//!
//! Schema anchors: CLI 0.14.1 (f53674b, 2026-11-20), verified against
//! `kotlin init` template output on this machine:
//! - scalar product: `product: jvm/app`
//! - map product:    `product: {type: kmp/lib, platforms: [jvm, android, ios]}`
//!
//! All parsers are pure functions over text so they are unit-testable without
//! a host: `read_project` takes an injected `read` closure (wasm callers pass
//! a host fs wrapper; tests pass an in-memory map).
//!
//! Positions ("span"): 0-based line numbers + 0-based UTF-16 code-unit column
//! of the referenced token's first character, as expected by LSP consumers.

/// A text position: 0-based line, 0-based UTF-16 column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}

/// What a module builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductKind {
    /// `product: jvm/app`
    JvmApp,
    /// `product: jvm/lib`
    JvmLib,
    /// `product: kmp/lib` (or bare `lib`): multiplatform library.
    Kmp,
    /// Anything else, with the raw `type` string preserved.
    Other(String),
}

/// One Toolchain module: `module.yaml` of a directory under the project root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainModule {
    /// Directory name holding the module.yaml (relative to project root).
    pub id: String,
    /// Module directory path as declared (relative to project root).
    pub path: String,
    /// Parsed product kind; `None` when the module declares no product.
    pub product: Option<ProductKind>,
    /// KMP target platforms from `product: {type: ..., platforms: [...]}`;
    /// `None` for scalar products or when `platforms` is absent.
    pub platforms: Option<Vec<String>>,
    /// Span of the `product` key (its first character) in the module.yaml,
    /// when the text declares one.
    pub product_span: Option<Span>,
}

/// Whole project view assembled from project.yaml / module.yaml / catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainProject {
    /// Project root as given to `read_project`.
    pub root: String,
    pub modules: Vec<ToolchainModule>,
    /// Keys referenced via `$catalog.<key>` / `$libs.<key>` in the project /
    /// module / catalog texts, in first-seen order, deduplicated by key.
    /// Use `parse_catalog_keys` directly when byte offsets are needed.
    pub catalog_keys: Vec<String>,
    /// YAML parse failures collected while walking the project (project.yaml,
    /// module.yaml), so structural diagnostics (Task 4) can surface them
    /// instead of them vanishing silently.
    pub errors: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
enum RawProduct {
    /// `product: jvm/app`
    Scalar(String),
    /// `product: {type: kmp/lib, platforms: [...]}`
    Map {
        #[serde(rename = "type")]
        product_type: String,
        platforms: Option<Vec<String>>,
    },
}

#[derive(Debug, serde::Deserialize)]
struct RawModule {
    product: Option<RawProduct>,
}

#[derive(Debug, serde::Deserialize)]
struct RawProject {
    modules: Option<Vec<String>>,
}

fn kind_from(raw: &RawProduct) -> ProductKind {
    let ty = match raw {
        RawProduct::Scalar(s) => s.clone(),
        RawProduct::Map { product_type, .. } => product_type.clone(),
    };
    match ty.as_str() {
        "jvm/app" => ProductKind::JvmApp,
        "jvm/lib" => ProductKind::JvmLib,
        "kmp/lib" | "lib" => ProductKind::Kmp,
        _ => ProductKind::Other(ty),
    }
}

fn platforms_from(raw: &RawProduct) -> Option<Vec<String>> {
    match raw {
        RawProduct::Map { platforms, .. } => platforms.clone(),
        _ => None,
    }
}

/// Locate the `product` key in the module.yaml text: returns the span of its
/// first character (0-based line, 0-based UTF-16 column). Matches the line
/// whose first non-blank token is exactly `product`, whatever the YAML shape
/// (scalar or mapping). Also used by the run gutter markers (P2 run entry
/// points).
pub(crate) fn product_span(text: &str) -> Option<Span> {
    for (line_idx, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(rest) = trimmed.strip_prefix("product") else {
            continue;
        };
        let first_non_space = rest.trim_start().chars().next();
        if first_non_space == Some(':') {
            let indent = &line[..line.len() - trimmed.len()];
            return Some(Span {
                line: line_idx as u32,
                col: indent.encode_utf16().count() as u32,
            });
        }
    }
    None
}

/// Parse one `module.yaml`. `path` is the module.yaml's path relative to the
/// project root (e.g. `app/module.yaml`); the module id is the containing
/// directory's basename (`app`). Bad YAML yields `Err`.
pub fn parse_module_yaml(text: &str, path: &str) -> Result<ToolchainModule, String> {
    let raw: RawModule = serde_yaml::from_str(text).map_err(|e| format!("parsing {path}: {e}"))?;
    let dir = std::path::Path::new(path)
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "root".to_string());
    Ok(ToolchainModule {
        id: dir,
        path: path
            .trim_end_matches('/')
            .trim_end_matches("module.yaml")
            .trim_end_matches('/')
            .to_string(),
        product: raw.product.as_ref().map(kind_from),
        platforms: raw.product.as_ref().and_then(platforms_from),
        product_span: product_span(text),
    })
}

fn is_key_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-'
}

/// Extract keys referenced as `$catalog.<key>` or `$libs.<key>` from any YAML
/// text (dependency lists, catalog files), with the byte offset of each
/// `$` prefix in `text`. Bare `$refs` (module paths like `//other`) are
/// ignored. Keys keep their dots (`$catalog.ktor.server.core` yields
/// `ktor.server.core`). Operates on bytes, so non-ASCII input (e.g. Chinese
/// comments) never trips char-boundary panics.
pub fn parse_catalog_keys(text: &str) -> Vec<(String, usize)> {
    const PREFIXES: [&[u8]; 2] = [b"$catalog.", b"$libs."];
    let bytes = text.as_bytes();
    let mut keys: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    'outer: while i < bytes.len() {
        for prefix in PREFIXES {
            if bytes[i..].starts_with(prefix) {
                let start = i + prefix.len();
                let mut end = start;
                while end < bytes.len() && is_key_byte(bytes[end]) {
                    end += 1;
                }
                if end > start {
                    let key = String::from_utf8_lossy(&bytes[start..end]).into_owned();
                    if !keys.iter().any(|(k, _)| *k == key) {
                        keys.push((key, i));
                    }
                }
                i = end;
                continue 'outer;
            }
        }
        i += 1;
    }
    keys
}

/// Walk a project root using the injected `read` closure: reads
/// `<root>/project.yaml` (multi-module) or falls back to `<root>/module.yaml`
/// (single-module), then each module's `module.yaml`, plus `<root>/catalog.yaml`
/// for referenced keys. A root with neither file yields an empty project.
/// YAML parse failures are collected into `ToolchainProject::errors` instead
/// of being dropped (Task 4 turns them into diagnostics).
pub fn read_project(root: &str, read: &dyn Fn(&str) -> Option<String>) -> ToolchainProject {
    fn join(root: &str, rel: &str) -> String {
        format!("{}/{}", root.trim_end_matches(['/', '\\']), rel)
    }

    let mut modules = Vec::new();
    let mut texts = Vec::new();
    let mut errors = Vec::new();

    if let Some(project) = read(&join(root, "project.yaml")) {
        texts.push(project.clone());
        match serde_yaml::from_str::<RawProject>(&project) {
            Ok(raw) => {
                for rel in raw.modules.unwrap_or_default() {
                    let rel = rel
                        .trim_start_matches("//")
                        .trim_end_matches('/')
                        .to_string();
                    let module_path = format!("{rel}/module.yaml");
                    if let Some(text) = read(&join(root, &module_path)) {
                        texts.push(text.clone());
                        match parse_module_yaml(&text, &module_path) {
                            Ok(m) => modules.push(m),
                            Err(e) => errors.push(e),
                        }
                    }
                }
            }
            Err(e) => errors.push(format!("parsing {root}/project.yaml: {e}")),
        }
    } else if let Some(text) = read(&join(root, "module.yaml")) {
        texts.push(text.clone());
        // Single-module project at the root: id falls back to the root dir name.
        let id = std::path::Path::new(root)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".to_string());
        match serde_yaml::from_str::<RawModule>(&text) {
            Ok(raw) => modules.push(ToolchainModule {
                id,
                path: String::new(),
                product: raw.product.as_ref().map(kind_from),
                platforms: raw.product.as_ref().and_then(platforms_from),
                product_span: product_span(&text),
            }),
            Err(e) => errors.push(format!("parsing {root}/module.yaml: {e}")),
        }
    }

    if let Some(catalog) = read(&join(root, "catalog.yaml")) {
        texts.push(catalog);
    }

    let mut catalog_keys = Vec::new();
    for text in &texts {
        for (key, _) in parse_catalog_keys(text) {
            if !catalog_keys.contains(&key) {
                catalog_keys.push(key);
            }
        }
    }

    ToolchainProject {
        root: root.to_string(),
        modules,
        catalog_keys,
        errors,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_YAML: &str = include_str!("../tests/fixtures/ktapp/app/module.yaml");
    const LIB_YAML: &str = include_str!("../tests/fixtures/ktapp/lib/module.yaml");
    const NOPROD_YAML: &str = include_str!("../tests/fixtures/ktapp/noprod/module.yaml");
    const PROJECT_YAML: &str = include_str!("../tests/fixtures/ktapp/project.yaml");
    const CATALOG_YAML: &str = include_str!("../tests/fixtures/ktapp/catalog.yaml");

    #[test]
    fn parses_jvm_app_module_from_fixture() {
        let m = parse_module_yaml(APP_YAML, "app/module.yaml").unwrap();
        assert_eq!(m.id, "app");
        assert_eq!(m.path, "app");
        assert_eq!(m.product, Some(ProductKind::JvmApp));
        assert_eq!(m.platforms, None);
    }

    #[test]
    fn parses_kmp_lib_module_from_fixture() {
        let m = parse_module_yaml(LIB_YAML, "lib/module.yaml").unwrap();
        assert_eq!(m.id, "lib");
        assert_eq!(m.product, Some(ProductKind::Kmp));
        assert_eq!(
            m.platforms,
            Some(vec!["jvm".into(), "android".into(), "ios".into()])
        );
    }

    #[test]
    fn product_span_points_at_key() {
        // app/module.yaml line 1 is `product: jvm/app` (line 0 is a comment).
        let m = parse_module_yaml(APP_YAML, "app/module.yaml").unwrap();
        assert_eq!(m.product_span, Some(Span { line: 1, col: 0 }));
        // Indented product key: column counts UTF-16 units of the indent.
        let m2 = parse_module_yaml("dependencies:\n  product: jvm/lib\n", "x/module.yaml").unwrap();
        assert_eq!(m2.product_span, Some(Span { line: 1, col: 2 }));
    }

    #[test]
    fn missing_product_is_none() {
        let m = parse_module_yaml(NOPROD_YAML, "noprod/module.yaml").unwrap();
        assert_eq!(m.id, "noprod");
        assert_eq!(m.product, None);
        assert_eq!(m.product_span, None);
    }

    #[test]
    fn unknown_product_maps_to_other() {
        let m = parse_module_yaml("product: web/app\n", "webapp/module.yaml").unwrap();
        assert_eq!(m.product, Some(ProductKind::Other("web/app".into())));
    }

    #[test]
    fn broken_yaml_is_err() {
        let text = "product: [unclosed\n  bad indent :\n";
        let err = parse_module_yaml(text, "x/module.yaml");
        assert!(err.is_err());
        assert!(err.unwrap_err().contains("x/module.yaml"));
    }

    #[test]
    fn extracts_catalog_and_libs_keys_with_offsets() {
        let text = format!("{APP_YAML}{LIB_YAML}");
        let keys = parse_catalog_keys(&text);
        assert_eq!(
            keys,
            vec![
                ("ktor".to_string(), APP_YAML.find("$catalog.").unwrap()),
                (
                    "mylib".to_string(),
                    APP_YAML.len() + LIB_YAML.find("$libs.").unwrap()
                ),
            ]
        );
    }

    #[test]
    fn dotted_keys_survive() {
        assert_eq!(
            parse_catalog_keys("- $catalog.ktor.server.core"),
            vec![("ktor.server.core".to_string(), 2)]
        );
        assert!(parse_catalog_keys("- //other-module\n- org.example:x:1.0").is_empty());
    }

    #[test]
    fn non_ascii_input_does_not_panic() {
        // Chinese comment before the reference: byte-stepping must stay
        // char-boundary safe and the key must still be found with its offset.
        let text = "# \u{4e2d}\u{6587}\u{6ce8}\u{91ca}\n dependencies:\n  - $catalog.ktor\n";
        assert_eq!(
            parse_catalog_keys(text),
            vec![("ktor".to_string(), text.find("$catalog.").unwrap())]
        );
        // Full-width dollar lookalike must not match either prefix.
        assert!(parse_catalog_keys("\u{ff04}catalog.ktor").is_empty());
        // No panic on a reference split across a multi-byte char boundary.
        let utf8 = "\u{4e2d}\u{6587}$libs.a";
        assert_eq!(
            parse_catalog_keys(utf8),
            vec![("a".to_string(), utf8.find("$libs.").unwrap())]
        );
    }

    #[test]
    fn no_duplicate_keys() {
        let text = "- $catalog.a\n- $libs.a\n- $catalog.a\n";
        assert_eq!(parse_catalog_keys(text), vec![("a".to_string(), 2)]);
    }

    fn mem_project() -> impl Fn(&str) -> Option<String> {
        let files: Vec<(String, String)> = vec![
            ("ktapp/project.yaml".into(), PROJECT_YAML.to_string()),
            ("ktapp/catalog.yaml".into(), CATALOG_YAML.to_string()),
            ("ktapp/app/module.yaml".into(), APP_YAML.to_string()),
            ("ktapp/lib/module.yaml".into(), LIB_YAML.to_string()),
            ("ktapp/noprod/module.yaml".into(), NOPROD_YAML.to_string()),
        ];
        move |path: &str| {
            let norm = path.replace('\\', "/");
            files
                .iter()
                .find(|(k, _)| norm.ends_with(k))
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn read_project_walks_modules_and_catalog() {
        let read = mem_project();
        let p = read_project("ktapp", &read);
        assert_eq!(p.root, "ktapp");
        assert_eq!(
            p.modules,
            vec![
                ToolchainModule {
                    id: "app".into(),
                    path: "app".into(),
                    product: Some(ProductKind::JvmApp),
                    platforms: None,
                    product_span: Some(Span { line: 1, col: 0 }),
                },
                ToolchainModule {
                    id: "lib".into(),
                    path: "lib".into(),
                    product: Some(ProductKind::Kmp),
                    platforms: Some(vec!["jvm".into(), "android".into(), "ios".into()]),
                    product_span: Some(Span { line: 2, col: 0 }),
                },
                ToolchainModule {
                    id: "noprod".into(),
                    path: "noprod".into(),
                    product: None,
                    platforms: None,
                    product_span: None,
                },
            ]
        );
        assert_eq!(
            p.catalog_keys,
            vec!["ktor".to_string(), "mylib".to_string()]
        );
        assert!(p.errors.is_empty());
    }

    #[test]
    fn read_project_without_project_yaml_is_empty() {
        let read = |_path: &str| -> Option<String> { None };
        let p = read_project("/somewhere", &read);
        assert_eq!(p.modules.len(), 0);
        assert_eq!(p.catalog_keys.len(), 0);
        assert!(p.errors.is_empty());
    }

    #[test]
    fn read_project_collects_parse_errors() {
        let broken_project = "modules: [unclosed\n";
        let broken_module = "product: [unclosed\n";
        let read = |path: &str| {
            let norm = path.replace('\\', "/");
            if norm.ends_with("ktapp2/project.yaml") {
                Some(broken_project.to_string())
            } else if norm.ends_with("ktapp3/module.yaml") {
                Some(broken_module.to_string())
            } else {
                None
            }
        };
        let p = read_project("ktapp2", &read);
        assert!(p.modules.is_empty());
        assert_eq!(p.errors.len(), 1);
        assert!(p.errors[0].contains("project.yaml"));

        let p3 = read_project("ktapp3", &read);
        assert!(p3.modules.is_empty());
        assert_eq!(p3.errors.len(), 1);
        assert!(p3.errors[0].contains("module.yaml"));
    }
}
