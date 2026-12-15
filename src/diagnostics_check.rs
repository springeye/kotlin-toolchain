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

/// Top-level keys of a 0.14.1 `module.yaml` (anchored against the local CLI).
const MODULE_TOP_KEYS: [&str; 7] = ["product", "dependencies", "settings", "repositories", "aliases", "apply", "layout"];

/// Top-level keys of a 0.14.1 `project.yaml`.
const PROJECT_TOP_KEYS: [&str; 5] = ["modules", "settings", "repositories", "aliases", "apply"];

/// Legal `product.type` values, mirroring `model::kind_from`.
const PRODUCT_TYPES: [&str; 4] = ["jvm/app", "jvm/lib", "kmp/lib", "lib"];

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
/// `require_product` only applies to module.yaml.
fn check(text: &str, top_keys: &[&str], require_product: bool) -> Vec<Diagnostic> {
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
                if !value.is_empty() && !PRODUCT_TYPES.contains(&value) {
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
            if !top_keys.contains(&key) {
                out.push(line_diagnostic(i, line, Severity::Warning, "unknown-key", format!("unknown key '{key}'")));
            }
            continue;
        }

        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if in_product_block && !product_type_found {
            // `product:` mapping form: look for a `type:` sub-key.
            if let Some((k, v)) = trimmed.split_once(':') {
                if k.trim() == "type" {
                    product_type_found = true;
                    let v = v.trim();
                    if !v.is_empty() && !PRODUCT_TYPES.contains(&v) {
                        out.push(line_diagnostic(
                            i,
                            line,
                            Severity::Error,
                            "invalid-product-type",
                            format!("invalid product type '{v}'"),
                        ));
                    }
                }
            }
            continue;
        }

        if in_dependencies {
            if let Some(item) = trimmed.strip_prefix("- ") {
                if let Some(problem) = dependency_problem(item) {
                    out.push(line_diagnostic(i, line, Severity::Warning, "bad-dependency", problem));
                }
            }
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
    check(text, &MODULE_TOP_KEYS, true)
}

/// Structural diagnostics for one `project.yaml` text (no `product` rule).
pub fn check_project_yaml(text: &str) -> Vec<Diagnostic> {
    check(text, &PROJECT_TOP_KEYS, false)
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
        for ty in ["jvm/app", "jvm/lib", "kmp/lib", "lib"] {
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
}
