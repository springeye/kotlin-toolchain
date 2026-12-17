//! Structural checks for `module.yaml` / `project.yaml` (Task 4).
//!
//! Schema anchor: CLI 0.14.1 (see `model.rs` header). Rules:
//! - unknown top-level key → Warning "unknown key"
//! - `product` missing (module.yaml only) → Error
//! - `product.type` illegal value → Error
//! - dependencies item that is neither a `$catalog.` reference, a `module:` reference
//!   nor a legal Maven coordinate → Warning
//!
//! Every diagnostic covers the whole line of the offending key/item (simplified
//! range, 0-based line + UTF-16 columns as required by LSP consumers).

use openidea_plugin::{Diagnostic, Position, Range, Severity};
use crate::schema_data::{self, SchemaFile};
use crate::schema_keys::product_types;

/// Legal `product.type` values, derived from the schema fact source
/// (`schema_data` product.type Enum, 13 values) — P8-T2：原手抄 4 值表
/// （model::kind_from 镜像）曾把 android/app 等合法类型误报为
/// invalid-product-type，改为 schema_keys::product_types 派生消除双源。
fn is_legal_product_type(value: &str) -> bool {
    product_types().contains(&value)
}

/// One diagnostic covering the whole `line` (0-based).
fn line_diagnostic(line_idx: usize, line: &str, severity: Severity, code: &str, message: String) -> Diagnostic {
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, line.encode_utf16().count() as u32),
        },
        severity,
        message,
    )
    .code(code)
}

/// A top-level `key:` line's key (text before the first `:`).
fn top_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    if line.starts_with(' ') || line.starts_with('\t') {
        return None; // indented: not top-level
    }
    let end = trimmed.find(':')?;
    let key = &trimmed[..end];
    let key = key.trim_end();
    if key.is_empty() {
        return None;
    }
    Some(key)
}

fn is_legal_coordinate(item: &str) -> bool {
    let segments: Vec<&str> = item.split(':').collect();
    segments.len() >= 3
        && segments
            .iter()
            .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c)))
}

/// A `dependencies` list item: `$catalog.` ref, `module:` ref, or Maven coordinate.
fn dependency_problem(item: &str) -> Option<String> {
    let item = item.trim();
    if item.is_empty() || item.starts_with('#') {
        return None;
    }
    if item.starts_with("$catalog.") || item.starts_with("module:") {
        return None;
    }
    if is_legal_coordinate(item) {
        return None;
    }
    Some(format!("dependencies item '{item}' is not a $catalog. reference, a module: reference or a Maven coordinate"))
}

struct LineWalk<'a> {
    lines: &'a [&'a str],
}

impl<'a> LineWalk<'a> {
    /// Yields `(index, line)` pairs.
    fn all(&self) -> impl Iterator<Item = (usize, &'a str)> + '_ {
        self.lines.iter().copied().enumerate()
    }
}

/// Structural check shared by module.yaml and project.yaml.
/// `top_keys` are the known top-level key names (Task 8: the single source is
/// `schema_data::top_keys`, all keys — Since filtering is a completion-side
/// concern; diagnostics deliberately cover every known key, Stable and New).
/// `require_product` only applies to module.yaml.
fn check(text: &str, top_keys: &[String], require_product: bool) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let walk = LineWalk { lines: &lines };

    let mut seen_product = false;
    let mut in_product_block = false;
    let mut in_dependencies = false;
    let mut product_type_found = false;

    for (i, line) in walk.all() {
        if let Some(key) = top_key(line) {
            in_product_block = key == "product" && line.trim_end() == "product:";
            in_dependencies = key == "dependencies" && line.trim_end() == "dependencies:";
            if key == "product" {
                seen_product = true;
                let value = line.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
                if !value.is_empty() && !is_legal_product_type(value) {
                    out.push(line_diagnostic(
                        i,
                        line,
                        Severity::Error,
                        "invalid-product-type",
                        format!("invalid product type '{value}'"),
                    ));
                }
                if !value.is_empty() {
                    product_type_found = true;
                }
                continue;
            }
            if !top_keys.iter().any(|k| k == key) {
                out.push(line_diagnostic(i, line, Severity::Warning, "unknown-key", format!("unknown key '{key}'")));
            }
            continue;
        }

        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if in_product_block
            && !product_type_found
            // `product:` mapping form: look for a `type:` sub-key.
            && let Some((k, v)) = trimmed.split_once(':')
            && k.trim() == "type"
        {
            product_type_found = true;
            let v = v.trim();
            if !v.is_empty() && !is_legal_product_type(v) {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity::Error,
                    "invalid-product-type",
                    format!("invalid product type '{v}'"),
                ));
            }
            continue;
        }

        if in_dependencies
            && let Some(item) = trimmed.strip_prefix("- ")
            && let Some(problem) = dependency_problem(item)
        {
            out.push(line_diagnostic(i, line, Severity::Warning, "bad-dependency", problem));
        }
    }

    if require_product && !seen_product {
        out.push(Diagnostic::new(
            Range::default(),
            Severity::Error,
            "missing product",
        )
        .code("missing-product"));
    }
    out
}

/// Structural diagnostics for one `module.yaml` text.
pub fn check_module_yaml(text: &str) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Module)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    check(text, &keys, true)
}

/// Structural diagnostics for one `project.yaml` text (no `product` rule).
pub fn check_project_yaml(text: &str) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Project)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    check(text, &keys, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(out: &[Diagnostic]) -> Vec<&str> {
        out.iter().map(|d| d.code.as_deref().unwrap_or("")).collect()
    }

    #[test]
    fn unknown_top_level_key_warns_on_its_line() {
        let text = "product: jvm/app\n\nbogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert_eq!(out[0].message, "unknown key 'bogus'");
    }

    #[test]
    fn missing_product_is_an_error() {
        let text = "dependencies:\n  - $catalog.ktor\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(out[0].severity, Severity::Error);
    }

    #[test]
    fn project_yaml_never_requires_product() {
        let text = "modules:\n  - //app\n";
        assert!(check_project_yaml(text).is_empty());
    }

    #[test]
    fn illegal_scalar_product_type_is_an_error() {
        let text = "product: web/app\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 0);
        assert!(out[0].message.contains("web/app"));
    }

    #[test]
    fn illegal_map_product_type_is_an_error() {
        let text = "product:\n  type: web/lib\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].range.start.line, 1);
    }

    #[test]
    fn legal_product_types_pass() {
        for ty in product_types() {
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(check_module_yaml("product:\n  type: kmp/lib\n  platforms: [jvm, ios]\n").is_empty());
    }

    #[test]
    fn bad_dependency_item_warns_on_its_line() {
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n  - just-a-word\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 5);
        assert!(out[0].message.contains("just-a-word"));
    }

    #[test]
    fn diagnostic_range_covers_whole_key_line() {
        let text = "product: jvm/app\nbogus-key: x\n";
        let out = check_module_yaml(text);
        assert_eq!(out[0].range, Range {
            start: Position::new(1, 0),
            end: Position::new(1, "bogus-key: x".encode_utf16().count() as u32),
        });
    }

    #[test]
    fn comments_and_blanks_are_ignored() {
        let text = "# a comment\n\nproduct: jvm/app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn empty_text_reports_missing_product() {
        let out = check_module_yaml("");
        assert_eq!(codes(&out), ["missing-product"]);
    }

    // ---- Task 8：双源键表统一（键表以 schema_data::top_keys 为准） ----

    #[test]
    fn renamed_description_key_is_not_unknown() {
        // schema_data Module 顶层含 description；旧 MODULE_TOP_KEYS 没有，
        // rename 成 description 后诊断曾误报 unknown-key。
        let text = "product: jvm/app\ndescription: hello\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn new_since_keys_are_diagnosed_as_known() {
        // 裁定：诊断不过滤 Since——全部已知键（含 0.15+ New 键）不报 unknown-key。
        let text = "product: jvm/app\nmavenPlugins:\n  x: y\npluginInfo: info\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn project_plugins_key_is_known() {
        let text = "modules:\n  - //app\nplugins:\n  my-plugin:\n";
        assert!(check_project_yaml(text).is_empty());
    }

    #[test]
    fn truly_unknown_key_still_warns() {
        let text = "product: jvm/app\nbogus: 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    // ---- P8-T2：product.type 合法性表对齐 schema（误报修复） ----

    #[test]
    fn schema_enum_product_types_do_not_false_positive() {
        // dsm_mobile 真机实证：product: android/app 曾被手抄 4 值表误报。
        for ty in ["android/app", "ios/app", "wasm-js/app", "js/app"] {
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(check_module_yaml("product:\n  type: android/app\n  platforms: [android]\n").is_empty());
    }

    #[test]
    fn illegal_product_type_outside_schema_still_errors() {
        let text = "product: foo/bar\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        let text_map = "product:\n  type: foo/bar\n";
        assert_eq!(codes(&check_module_yaml(text_map)), ["invalid-product-type"]);
    }
}
