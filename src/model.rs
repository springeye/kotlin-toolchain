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
}

/// Whole project view assembled from project.yaml / module.yaml / catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolchainProject {
    /// Project root as given to `read_project`.
    pub root: String,
    pub modules: Vec<ToolchainModule>,
    /// Keys referenced via `$catalog.<key>` / `$libs.<key>` anywhere in the
    /// project.yaml / module.yaml / catalog.yaml texts, in first-seen order,
    /// deduplicated.
    pub catalog_keys: Vec<String>,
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
        RawProduct::Map { product_type } => product_type.clone(),
    };
    match ty.as_str() {
        "jvm/app" => ProductKind::JvmApp,
        "jvm/lib" => ProductKind::JvmLib,
        "kmp/lib" | "lib" => ProductKind::Kmp,
        _ => ProductKind::Other(ty),
    }
}

/// Parse one `module.yaml`. `path` is the module.yaml's path relative to the
/// project root (e.g. `app/module.yaml`); the module id is the containing
/// directory's basename (`app`). Bad YAML yields `Err`.
pub fn parse_module_yaml(text: &str, path: &str) -> Result<ToolchainModule, String> {
    let raw: RawModule = serde_yaml::from_str(text)
        .map_err(|e| format!("parsing {path}: {e}"))?;
    let dir = std::path::Path::new(path)
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "root".to_string());
    Ok(ToolchainModule {
        id: dir,
        path: path.trim_end_matches('/').trim_end_matches("module.yaml").trim_end_matches('/').to_string(),
        product: raw.product.as_ref().map(kind_from),
    })
}

/// Extract keys referenced as `$catalog.<key>` or `$libs.<key>` from any YAML
/// text (dependency lists, catalog files). Bare `$refs` (module paths like
/// `//other`) are ignored. Keys keep their dots (`$catalog.ktor.server.core`
/// yields `ktor.server.core`).
pub fn parse_catalog_keys(text: &str) -> Vec<String> {
    const PREFIXES: [&str; 2] = ["$catalog.", "$libs."];
    let mut keys: Vec<String> = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    'outer: while i < bytes.len() {
        for prefix in PREFIXES {
            if text[i..].starts_with(prefix) {
                let start = i + prefix.len();
                let mut end = start;
                while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'.' || bytes[end] == b'_' || bytes[end] == b'-') {
                    end += 1;
                }
                if end > start {
                    let key = text[start..end].to_string();
                    if !keys.contains(&key) {
                        keys.push(key);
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
/// for referenced keys. A root with neither file yields an empty project;
/// unreadable or broken module.yaml entries are skipped (they surface as
/// diagnostics in later tasks, not as hard failures here).
pub fn read_project(root: &str, read: &dyn Fn(&str) -> Option<String>) -> ToolchainProject {
    fn join(root: &str, rel: &str) -> String {
        format!("{}/{}", root.trim_end_matches(['/', '\\']), rel)
    }

    let mut modules = Vec::new();
    let mut texts = Vec::new();

    if let Some(project) = read(&join(root, "project.yaml")) {
        texts.push(project);
        if let Ok(raw) = serde_yaml::from_str::<RawProject>(&texts[0]) {
            for rel in raw.modules.unwrap_or_default() {
                let rel = rel.trim_start_matches("//").trim_end_matches('/').to_string();
                let module_path = format!("{rel}/module.yaml");
                if let Some(text) = read(&join(root, &module_path)) {
                    texts.push(text.clone());
                    if let Ok(m) = parse_module_yaml(&text, &module_path) {
                        modules.push(m);
                    }
                }
            }
        }
    } else if let Some(text) = read(&join(root, "module.yaml")) {
        texts.push(text.clone());
        // Single-module project at the root: id falls back to the root dir name.
        let id = std::path::Path::new(root)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "root".to_string());
        if let Ok(raw) = serde_yaml::from_str::<RawModule>(&text) {
            modules.push(ToolchainModule {
                id,
                path: String::new(),
                product: raw.product.as_ref().map(kind_from),
            });
        }
    }

    if let Some(catalog) = read(&join(root, "catalog.yaml")) {
        texts.push(catalog);
    }

    let mut catalog_keys = Vec::new();
    for text in &texts {
        for key in parse_catalog_keys(text) {
            if !catalog_keys.contains(&key) {
                catalog_keys.push(key);
            }
        }
    }

    ToolchainProject {
        root: root.to_string(),
        modules,
        catalog_keys,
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
        let text = APP_YAML.to_string();
        let m = parse_module_yaml(&text, "app/module.yaml").unwrap();
        assert_eq!(m.id, "app");
        assert_eq!(m.path, "app");
        assert_eq!(m.product, Some(ProductKind::JvmApp));
    }

    #[test]
    fn parses_kmp_lib_module_from_fixture() {
        let text = LIB_YAML.to_string();
        let m = parse_module_yaml(&text, "lib/module.yaml").unwrap();
        assert_eq!(m.id, "lib");
        assert_eq!(m.product, Some(ProductKind::Kmp));
    }

    #[test]
    fn missing_product_is_none() {
        let text = NOPROD_YAML.to_string();
        let m = parse_module_yaml(&text, "noprod/module.yaml").unwrap();
        assert_eq!(m.id, "noprod");
        assert_eq!(m.product, None);
    }

    #[test]
    fn unknown_product_maps_to_other() {
        let text = "product: web/app\n";
        let m = parse_module_yaml(text, "webapp/module.yaml").unwrap();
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
    fn extracts_catalog_and_libs_keys() {
        let text = APP_YAML.to_string() + &LIB_YAML.to_string();
        assert_eq!(parse_catalog_keys(&text), vec!["ktor".to_string(), "mylib".to_string()]);
    }

    #[test]
    fn dotted_keys_survive() {
        assert_eq!(parse_catalog_keys("- $catalog.ktor.server.core"), vec!["ktor.server.core".to_string()]);
        assert!(parse_catalog_keys("- //other-module\n- org.example:x:1.0").is_empty());
    }

    #[test]
    fn no_duplicate_keys() {
        let text = "- $catalog.a\n- $libs.a\n- $catalog.a\n";
        assert_eq!(parse_catalog_keys(text), vec!["a".to_string()]);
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
                ToolchainModule { id: "app".into(), path: "app".into(), product: Some(ProductKind::JvmApp) },
                ToolchainModule { id: "lib".into(), path: "lib".into(), product: Some(ProductKind::Kmp) },
                ToolchainModule { id: "noprod".into(), path: "noprod".into(), product: None },
            ]
        );
        assert_eq!(p.catalog_keys, vec!["ktor".to_string(), "mylib".to_string()]);
    }

    #[test]
    fn read_project_without_project_yaml_is_empty() {
        let read = |_path: &str| -> Option<String> { None };
        let p = read_project("/somewhere", &read);
        assert_eq!(p.modules.len(), 0);
        assert_eq!(p.catalog_keys.len(), 0);
    }
}
