//! Structural checks for `module.yaml` / `project.yaml` (Task 4, revised P10-D4).
//!
//! These are OFFLINE FALLBACK checks only (P10-D4 red line): every rule is
//! aligned with the official JetBrains plugin / CLI `FrontendDiagnosticId`
//! semantics recorded in `.superpowers/sdd/2026-12-17-p9-audit/`, but the full
//! 56-item official model is NOT re-implemented here — semantic checking is
//! planned to arrive through CLI forwarding in a later batch.
//!
//! Rules and official counterparts (see `official_id`):
//! - unknown top-level key → Warning (offline; official is model-level
//!   UnknownProperty / UnknownQualifiers — kept offline-simplified)
//! - `product` missing (module.yaml only) → Error (official: MissingProperties)
//! - `product.type` illegal value → Error (value-level range, D4-3)
//! - blank `product:` / `type:` value → Error (official: BlankValueNotAllowed)
//! - `product.type` kmp/lib (alias `lib`) without `platforms` → Warning
//!   (official: ProductPlatformsShouldNotBeEmpty /
//!   ProductTypeHasNoDefaultPlatforms)
//! - dependencies item that is neither a `$catalog.` reference, a `module:` ref,
//!   nor a legal Maven coordinate / official shorthand → Warning (offline;
//!   official has no syntax whitelist — see D4-7)
//!
//! Ranges: key-level diagnostics cover the whole line; value-level
//! diagnostics (product type, blank values) cover exactly the value columns
//! (0-based line + UTF-16 columns as required by LSP consumers).

use crate::schema_data::{self, SchemaFile};
use crate::schema_keys::product_types;
use openidea_plugin::{Diagnostic, Position, Range, Severity};

/// Official three-tier diagnostic severity (D4-2).
///
/// The official editor/CLI model uses ERROR / WARNING / WEAK_WARNING
/// (`ProblemHighlightType`); the SDK `Severity` enum only offers
/// Error/Warning/Info/Hint and has no weak-warning tier. Offline diagnostics
/// are expressed in this enum and lowered through [`Severity3::to_sdk`]; the
/// future CLI-forwarding pipeline reuses the same mapping so forwarded
/// official WEAK WARNINGs are never silently promoted or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity3 {
    Error,
    Warning,
    WeakWarning,
}

impl Severity3 {
    /// Lowering to the SDK tier: WEAK_WARNING maps to `Severity::Info`
    /// (weaker than Warning, still user-visible; matches LSP 3.x severity
    /// semantics where no dedicated weak tier exists).
    pub fn to_sdk(self) -> Severity {
        match self {
            Severity3::Error => Severity::Error,
            Severity3::Warning => Severity::Warning,
            Severity3::WeakWarning => Severity::Info,
        }
    }
}

/// Offline check code → official `FrontendDiagnosticId`, where the semantics
/// are genuinely aligned (P10-D4). `None` = offline-only rule without a
/// direct official counterpart (e.g. `unknown-key`, `bad-dependency`,
/// `invalid-product-type`).
pub fn official_id(code: &str) -> Option<&'static str> {
    match code {
        "missing-product" => Some("MissingProperties"),
        "blank-value" => Some("BlankValueNotAllowed"),
        "product-platforms-missing" => Some("ProductPlatformsShouldNotBeEmpty"),
        _ => None,
    }
}

/// Legal `product.type` values, derived from the schema fact source
/// (`schema_data` product.type Enum, 13 values) — P8-T2: the former 4-value
/// hand-copied table falsely flagged legal types like android/app.
fn is_legal_product_type(value: &str) -> bool {
    product_types().contains(&value)
}

/// `lib` is the deprecated alias of `kmp/lib` (productType.kt: lib
/// deprecated → kmp/lib); both have NO default platforms.
fn type_has_no_default_platforms(value: &str) -> bool {
    value == "kmp/lib" || value == "lib"
}

/// One diagnostic covering the whole `line` (0-based).
fn line_diagnostic(
    line_idx: usize,
    line: &str,
    severity: Severity3,
    code: &str,
    message: String,
) -> Diagnostic {
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, line.encode_utf16().count() as u32),
        },
        severity.to_sdk(),
        message,
    )
    .code(code)
}

/// UTF-16 column of the char at `byte_idx` within `line`.
fn utf16_col(line: &str, byte_idx: usize) -> u32 {
    line[..byte_idx].chars().map(|c| c.len_utf16() as u32).sum()
}

/// `(byte index of the trimmed value, trimmed value)` after the first `:`.
fn value_after_colon(line: &str) -> (usize, &str) {
    let after = line.find(':').map(|p| p + 1).unwrap_or(0);
    let rest = &line[after..];
    let lead = rest.len() - rest.trim_start().len();
    (after + lead, rest.trim())
}

/// One diagnostic covering exactly the value columns on `line` (D4-3).
fn value_diagnostic(
    line_idx: usize,
    line: &str,
    value_byte_start: usize,
    value: &str,
    severity: Severity3,
    code: &str,
    message: String,
) -> Diagnostic {
    let start = utf16_col(line, value_byte_start);
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, start),
            end: Position::new(line_idx as u32, start + value.encode_utf16().count() as u32),
        },
        severity.to_sdk(),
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
    // D4-7: the official model accepts dependencies shorthand forms — a bare
    // artifact ("kotlin-stdlib") or group:artifact (version from catalog/BOM)
    // — alongside the full GAV. Keep the segment char whitelist but allow
    // 1..=5 non-empty segments so legal shorthand is no longer false-flagged.
    segments.len() <= 5
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        })
}

/// A `dependencies` list item: `$catalog.` ref, `module:` ref, or Maven
/// coordinate / official shorthand.
fn dependencie_problem(item: &str) -> Option<String> {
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
    Some(format!(
        "dependencies item '{item}' is not a $catalog. reference, a module: reference or a Maven coordinate/shorthand"
    ))
}

/// `product` missing (D4-3): point at the last line of the document instead
/// of an empty default range.
fn missing_product_diagnostic(lines: &[&str]) -> Diagnostic {
    let line_idx = lines.len().saturating_sub(1);
    let len = lines
        .last()
        .map(|l| l.encode_utf16().count() as u32)
        .unwrap_or(0);
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, len),
        },
        Severity3::Error.to_sdk(),
        "missing product",
    )
    .code("missing-product")
}

/// Structural check shared by module.yaml and project.yaml.
/// `top_keys` are the known top-level key names (Task 8: the single source is
/// `schema_data::top_keys`, all keys — Since filtering is a completion-side
/// concern; diagnostics deliberately cover every known key, Stable and New).
/// `require_product` only applies to module.yaml.
fn check(text: &str, top_keys: &[String], require_product: bool) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();

    let mut seen_product = false;
    let mut in_product_block = false;
    let mut in_dependencies = false;
    // (line idx, byte start, value) of the mapping-form `type:` entry.
    let mut map_type: Option<(usize, usize, String)> = None;
    let mut map_platforms_present = false;
    let mut product_block_has_content = false;
    // line idx of a blank scalar `product:` (resolved after the loop).
    let mut blank_scalar_product_line: Option<usize> = None;

    for (i, line) in lines.iter().copied().enumerate() {
        if let Some(key) = top_key(line) {
            in_product_block = key == "product" && line.trim_end() == "product:";
            in_dependencies = key == "dependencies" && line.trim_end() == "dependencies:";
            if key == "product" {
                seen_product = true;
                let (byte_start, value) = value_after_colon(line);
                if !value.is_empty() {
                    product_block_has_content = true;
                    if is_legal_product_type(value) {
                        // Scalar shorthand cannot carry `platforms`; kmp/lib
                        // (and deprecated alias `lib`) have no default
                        // platforms (D4-5).
                        if type_has_no_default_platforms(value) {
                            out.push(value_diagnostic(
                                i,
                                line,
                                byte_start,
                                value,
                                Severity3::Warning,
                                "product-platforms-missing",
                                format!("product type '{value}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
                            ));
                        }
                    } else {
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            value,
                            Severity3::Error,
                            "invalid-product-type",
                            format!("invalid product type '{value}'"),
                        ));
                    }
                } else {
                    // blank scalar `product:` — a mapping may follow; resolved
                    // after the loop (D4-4, official BlankValueNotAllowed).
                    blank_scalar_product_line = Some(i);
                }
                continue;
            }
            if !top_keys.iter().any(|k| k == key) {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Warning,
                    "unknown-key",
                    format!("unknown key '{key}'"),
                ));
            }
            continue;
        }

        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if in_product_block {
            product_block_has_content = true;
            if let Some((k, v)) = trimmed.split_once(':') {
                let k = k.trim();
                if k == "type" {
                    let (byte_start, v) = value_after_colon(line);
                    let v = v.trim();
                    if v.is_empty() {
                        // D4-4: blank `type:` value (official
                        // BlankValueNotAllowed, @NotBlank-driven).
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            "",
                            Severity3::Error,
                            "blank-value",
                            "product.type must not be blank (official: BlankValueNotAllowed)"
                                .to_string(),
                        ));
                    } else if !is_legal_product_type(v) {
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            v,
                            Severity3::Error,
                            "invalid-product-type",
                            format!("invalid product type '{v}'"),
                        ));
                    } else {
                        map_type = Some((i, byte_start, v.to_string()));
                    }
                    continue;
                }
                if k == "platforms" && !v.trim().is_empty() {
                    map_platforms_present = true;
                    continue;
                }
            }
        }

        if in_dependencies
            && let Some(item) = trimmed.strip_prefix("- ")
            && let Some(problem) = dependencie_problem(item)
        {
            out.push(line_diagnostic(
                i,
                line,
                Severity3::Warning,
                "bad-dependency",
                problem,
            ));
        }
    }

    // D4-4: `product:` with neither a scalar value nor any mapping content.
    if let Some(line_idx) = blank_scalar_product_line
        && !product_block_has_content
    {
        let line = lines[line_idx];
        let (byte_start, _) = value_after_colon(line);
        out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            "",
            Severity3::Error,
            "blank-value",
            "product must not be blank (official: BlankValueNotAllowed)".to_string(),
        ));
    }

    // D4-5: mapping-form kmp/lib (or deprecated `lib`) without `platforms`.
    if let Some((tline, tbyte, tval)) = map_type
        && type_has_no_default_platforms(&tval)
        && !map_platforms_present
    {
        let line = lines[tline];
        out.push(value_diagnostic(
            tline,
            line,
            tbyte,
            &tval,
            Severity3::Warning,
            "product-platforms-missing",
            format!("product type '{tval}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
        ));
    }

    if require_product && !seen_product {
        out.push(missing_product_diagnostic(&lines));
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
        out.iter()
            .map(|d| d.code.as_deref().unwrap_or(""))
            .collect()
    }

    // ---- D4-2: three-tier severity ----

    #[test]
    fn severity3_maps_to_three_sdk_tiers() {
        assert_eq!(Severity3::Error.to_sdk(), Severity::Error);
        assert_eq!(Severity3::Warning.to_sdk(), Severity::Warning);
        // WEAK_WARNING lowers to Info, never dropped or promoted.
        assert_eq!(Severity3::WeakWarning.to_sdk(), Severity::Info);
    }

    #[test]
    fn official_id_maps_aligned_codes() {
        assert_eq!(official_id("missing-product"), Some("MissingProperties"));
        assert_eq!(official_id("blank-value"), Some("BlankValueNotAllowed"));
        assert_eq!(
            official_id("product-platforms-missing"),
            Some("ProductPlatformsShouldNotBeEmpty")
        );
        assert_eq!(official_id("unknown-key"), None);
        assert_eq!(official_id("bad-dependency"), None);
        assert_eq!(official_id("invalid-product-type"), None);
    }

    // ---- base structural checks ----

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
    fn missing_product_is_an_error_at_file_tail() {
        let text = "dependencies:\n  - $catalog.ktor\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(out[0].severity, Severity::Error);
        // D4-3: positioned on the last document line, not an empty range.
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].range.end.line, 1);
        assert!(out[0].range.end.character > 0);
    }

    #[test]
    fn project_yaml_never_requires_product() {
        let text = "modules:\n  - //app\n";
        assert!(check_project_yaml(text).is_empty());
    }

    #[test]
    fn illegal_scalar_product_type_error_covers_value_columns_only() {
        let text = "product: web/app\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 0);
        assert!(out[0].message.contains("web/app"));
        // D4-3: exactly the value, not the whole line.
        let prefix = "product: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            out[0].range.end.character,
            (prefix.len() + "web/app".len()) as u32
        );
    }

    #[test]
    fn illegal_map_product_type_error_covers_value_columns_only() {
        let text = "product:\n  type: web/lib\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].range.start.line, 1);
        let prefix = "  type: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            out[0].range.end.character,
            (prefix.len() + "web/lib".len()) as u32
        );
    }

    #[test]
    fn legal_product_types_pass() {
        for ty in product_types() {
            if type_has_no_default_platforms(ty) {
                continue; // covered by the dedicated platforms tests (D4-5)
            }
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(
            check_module_yaml("product:\n  type: kmp/lib\n  platforms: [jvm, ios]\n").is_empty()
        );
    }

    // ---- D4-7: official dependencies shorthand is accepted ----

    #[test]
    fn shorthand_dependencies_are_accepted() {
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n  - kotlin-stdlib\n  - ch.qos.logback:logback-classic\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn malformed_dependencie_still_warns_on_its_line() {
        let text = "product: jvm/app\ndependencies:\n  - a::b\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert!(out[0].message.contains("a::b"));
    }

    // ---- D4-3: whole-line range kept for key-level rules ----

    #[test]
    fn diagnostic_range_covers_whole_key_line() {
        let text = "product: jvm/app\nbogus-key: x\n";
        let out = check_module_yaml(text);
        assert_eq!(
            out[0].range,
            Range {
                start: Position::new(1, 0),
                end: Position::new(1, "bogus-key: x".encode_utf16().count() as u32),
            }
        );
    }

    #[test]
    fn comments_and_blanks_are_ignored() {
        let text = "# a comment\n\nproduct: jvm/app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn empty_text_reports_missing_product_at_first_line() {
        let out = check_module_yaml("");
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(out[0].range.start.line, 0);
    }

    // ---- D4-4: blank value checks (official BlankValueNotAllowed) ----

    #[test]
    fn blank_scalar_product_is_an_error() {
        let text = "description: x\nproduct:\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(official_id("blank-value"), Some("BlankValueNotAllowed"));
    }

    #[test]
    fn blank_scalar_product_with_mapping_content_is_not_blank() {
        let text = "product:\n  type: jvm/app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn blank_type_value_is_an_error() {
        let text = "product:\n  type:\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
    }

    #[test]
    fn blank_product_comment_only_block_is_blank() {
        let text = "product:\n  # TODO\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
    }

    // ---- D4-5: kmp/lib requires explicit platforms ----

    #[test]
    fn kmp_lib_without_platforms_warns_on_type_value() {
        let text = "product:\n  type: kmp/lib\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["product-platforms-missing"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 1);
        let prefix = "  type: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            official_id("product-platforms-missing"),
            Some("ProductPlatformsShouldNotBeEmpty")
        );
    }

    #[test]
    fn deprecated_lib_alias_without_platforms_warns() {
        let text = "product:\n  type: lib\n  description: x\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["product-platforms-missing"]);
        assert_eq!(out[0].range.start.line, 1);
    }

    #[test]
    fn scalar_kmp_lib_warns_no_default_platforms() {
        let out = check_module_yaml("product: kmp/lib\n");
        assert_eq!(codes(&out), ["product-platforms-missing"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 0);
    }

    #[test]
    fn kmp_lib_with_platforms_passes() {
        assert!(check_module_yaml("product:\n  type: kmp/lib\n  platforms: [jvm]\n").is_empty());
    }

    // ---- Task 8: single-source key table ----

    #[test]
    fn renamed_description_key_is_not_unknown() {
        // schema_data Module top level contains description; the old
        // hand-copied table missed it and false-flagged unknown-key.
        let text = "product: jvm/app\ndescription: hello\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn new_since_keys_are_diagnosed_as_known() {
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

    // ---- P8-T2: product.type legality derived from schema ----

    #[test]
    fn schema_enum_product_types_do_not_false_positive() {
        // dsm_mobile real-world case: product: android/app was once
        // false-flagged by a hand-copied 4-value table.
        for ty in ["android/app", "ios/app", "wasm-js/app", "js/app"] {
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(
            check_module_yaml("product:\n  type: android/app\n  platforms: [android]\n").is_empty()
        );
    }

    #[test]
    fn illegal_product_type_outside_schema_still_errors() {
        let text = "product: foo/bar\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["invalid-product-type"]);
        assert_eq!(out[0].severity, Severity::Error);
        let text_map = "product:\n  type: foo/bar\n";
        assert_eq!(
            codes(&check_module_yaml(text_map)),
            ["invalid-product-type"]
        );
    }
}
