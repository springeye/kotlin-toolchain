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
//! - `product` missing (module.yaml only) → Error (official: ProductNotDefined)
//! - `product.type` illegal value → Error (value-level range, D4-3)
//! - blank `product:` / `type:` value → Error (official: BlankValueNotAllowed)
//! - `product.type` kmp/lib (alias `lib`) without `platforms` → Warning
//!   (official: ProductPlatformsShouldNotBeEmpty /
//!   ProductTypeHasNoDefaultPlatforms)
//! - dependencies item that is neither a `$catalog.`/`$libs.` reference, a `module:` ref,
//!   nor a legal Maven coordinate / official shorthand → Warning (offline;
//!   official has no syntax whitelist — see D4-7)
//!
//! Ranges: key-level diagnostics cover the whole line; value-level
//! diagnostics (product type, blank values) cover exactly the value columns
//! (0-based line + UTF-16 columns as required by LSP consumers).

use crate::completion::normalize_schema_path;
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
        // Official completeTree.kt reports the missing top-level `product`
        // as FrontendDiagnosticId.ProductNotDefined with messageKey
        // "product.not.defined.empty" (not the MissingPropertiesProblem
        // class, which is not a DiagnosticId enum entry).
        "missing-product" => Some("ProductNotDefined"),
        "blank-value" => Some("BlankValueNotAllowed"),
        "product-platforms-missing" => Some("ProductPlatformsShouldNotBeEmpty"),
        // D4-6: unknown-key (top-level and nested) is aligned with the
        // official model-level UnknownProperty semantics.
        "unknown-key" => Some("UnknownProperty"),
        // These three rules mirror official LocalInspectionTools (official
        // inspection shortNames; they have no FrontendDiagnosticId enum entry):
        // AmperCanConvertToCatalogVersion / AmperEmptyModuleInspection /
        // AmperModuleNotInProject (plugin.xml:239,241,243; all WARNING).
        "can-convert-to-catalog-version" => Some("AmperCanConvertToCatalogVersion"),
        "empty-module" => Some("AmperEmptyModuleInspection"),
        "module-not-in-project" => Some("AmperModuleNotInProject"),
        // Batch F plugin.yaml rules (pluginschema::official_id): shared so a
        // future CLI-forwarded plugin diagnostic keeps its official ID.
        _ => crate::pluginschema::official_id(code),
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
pub(crate) fn line_diagnostic(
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
/// Trailing YAML comments (` # …`) are stripped: CLI-verified 2026-12-18
/// (probes p02/p03) the official parser treats them as absent.
fn value_after_colon(line: &str) -> (usize, &str) {
    let after = line.find(':').map(|p| p + 1).unwrap_or(0);
    let rest = strip_comment(&line[after..]);
    let lead = rest.len() - rest.trim_start().len();
    (after + lead, rest.trim())
}

/// Strip a trailing YAML comment: a `#` starts a comment only at value
/// start or when preceded by whitespace. CLI-verified 2026-12-18 (probes
/// p02/p03/p08/p26): comments after scalar values, dependency items and
/// top-level keys are ignored by the official parser.
pub(crate) fn strip_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'#' && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t') {
            return &value[..i];
        }
    }
    value
}

/// Strip one matching pair of surrounding quotes (`"` or `'`). CLI-verified
/// 2026-12-18 (probes p04/p35): quoted keys parse as their bare name, so
/// `"dependencies":` is the legal key, not an unknown one.
fn unquote(key: &str) -> &str {
    for q in ['"', '\''] {
        if key.starts_with(q) && key.ends_with(q) && key.len() >= 2 {
            return &key[1..key.len() - 1];
        }
    }
    key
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

/// Official `parsePropertyKeyContexts` semantics (parseObject.kt:300-332,
/// re-probed against CLI 0.15.0 on 2026-12-18): a top-level key may carry a
/// `@<qualifier>` suffix (platform context); schema lookup uses the bare
/// key. Exactly two `test-` fragment forms are legal and fold before
/// lookup — `test-settings` → `settings` (probe p24: nested unknown inside
/// is flagged, the key itself is not) and `test-dependencies` → `dependencies`
/// (probe p32: items are validated as dependencies). NOT legal (probes
/// p23/p40/p41): `test-deps`, `test-resources`, any other `test-` prefix —
/// the CLI reports "Unknown property" for them, so no generic test- fold
/// exists. Multiple `+` qualifiers are a separate official error
/// (MultipleQualifiers) and unknown qualifier values another
/// (UnknownQualifier); we don't model those yet, so `+` forms return `None`
/// to skip the unknown-key check instead of false-flagging.
fn normalize_top_key(key: &str) -> Option<&str> {
    let (bare, qualifier) = match key.split_once('@') {
        Some((bare, q)) => (bare, Some(q)),
        None => (key, None),
    };
    if qualifier.is_some_and(|q| q.contains('+')) {
        return None;
    }
    match bare {
        "test-settings" => Some("settings"),
        "test-dependencies" => Some("dependencies"),
        _ => Some(bare),
    }
}

pub(crate) fn is_legal_coordinate(item: &str) -> bool {
    let segments: Vec<&str> = item.split(':').collect();
    // D4-7 + 0.15.0 re-probe (2026-12-18): the official model accepts
    // group:artifact (version from catalog/BOM) alongside the full GAV, but
    // rejects a bare single-segment artifact ("should contain at least two
    // parts") and anything beyond four parts ("should contain at most four
    // parts", probes p18/p20/p28/p29). Keep the segment char whitelist
    // (underscore groups accepted, p30) and require 2..=4 non-empty segments.
    (2..=4).contains(&segments.len())
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        })
}

/// A `dependencies` list item that is mapping-form (`key: value` with a plain
/// identifier key, no nested colons) — e.g. `{exported: true, scope: ...}`.
/// Such items are legal dependency objects (official has no syntax
/// whitelist, D4-7), so the coordinate check must not run on them; the
/// nested unknown-key pass validates their keys instead.
fn is_mapping_form_item(item: &str) -> bool {
    let Some((key, value)) = item.split_once(':') else {
        return false;
    };
    let key = key.trim();
    let value = value.trim();
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    plain(key) && !value.is_empty() && !value.contains(':')
}

/// A `dependencies` list item: `$catalog.` ref, `module:` ref, built-in
/// catalogue alias, or Maven coordinate / official shorthand.
fn dependencie_problem(
    item: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Option<String> {
    // Trailing comments are stripped by the official parser (CLI-verified
    // 2026-12-18, probe p08: `- GAV:1.0 # core` builds).
    let item = strip_comment(item.trim()).trim();
    if item.is_empty() || item.starts_with('#') {
        return None;
    }
    // `$libs.` / `$catalog.` form refs stay legal at the shape level: the CLI
    // resolves them against the version catalog and only reports missing keys
    // at that stage (2026-12-18 probe: `$libs.nonexistent.key` fails with "No
    // catalog value for the key" — a catalog-content error this plugin does
    // not model). Same for `module:` refs.
    if item.starts_with("$catalog.") || item.starts_with("$libs.") || item.starts_with("module:") {
        return None;
    }
    // Built-in catalogue aliases (`$kotlin.test`, `$ktor.server.netty`,
    // `$compose.preview`, …): legal only when the alias exists and its
    // feature gate is enabled — CLI-verified 2026-12-18 (v0.15.0 probe
    // matrix). Supersedes the former `$compose.`-prefix special case: that
    // prefix rule also accepted unknown `$compose.…` names the CLI rejects.
    if let Some(alias) = item.strip_prefix('$') {
        return built_in_alias_problem(alias, feature_state, compose_version);
    }
    // `//<module>: <scope>` module references — a `//`-prefixed mapping key.
    // Official parseObject accepts the form; a self-dependency is a separate
    // semantic check (CLI-verified 2026-12-17), so the form itself is legal.
    if item.starts_with("//") {
        return None;
    }
    // A trailing `:` opens the item's nested-options mapping form
    // (`- GAV:` + indented keys) — CLI-verified 2026-12-18 (probe p07): the
    // model accepts the form and validates the nested keys against the
    // schema (covered here by the nested-unknown-key pass).
    if let Some(base) = item.strip_suffix(':')
        && is_legal_coordinate(base.trim_end())
    {
        return None;
    }
    // Same form written inline (`- GAV: {exported: true}`) — CLI-verified
    // 2026-12-18 (probe p39).
    if let Some((head, _)) = item.strip_suffix('}').and_then(|b| b.split_once(": {"))
        && is_legal_coordinate(head.trim())
    {
        return None;
    }
    if is_legal_coordinate(item) {
        return None;
    }
    if is_mapping_form_item(item) {
        return None;
    }
    Some(format!(
        "dependencies item '{item}' is not a $catalog. reference, a module: reference or a Maven coordinate/shorthand"
    ))
}

/// Built-in catalogue alias legality, shared with the quick-fix mirror
/// (`quickfix::is_bad_dependency_item`). CLI-verified 2026-12-18 (v0.15.0
/// probe matrix): an alias resolves only when it exists in the built-in
/// catalog AND its feature gate is enabled — `$ktor.server.netty` without
/// `settings.ktor` fails with "No catalog value for the key", with
/// `ktor.enabled: true` it builds. An unknown `$name` fails the same way;
/// a `@platform` suffix is not folded (`$ktor.server.netty@android` fails
/// verbatim), so the whole suffix-bearing name is looked up. The compose
/// version rule (materialIcons < 1.8.0) mirrors the completion-side gate.
/// `feature_state` returns Some(true)=enabled / Some(false)=off-or-absent /
/// None=unknown; anything but enabled keeps the item flagged, symmetric
/// with the completion side's conservative degradation and the former
/// compose gating precedent.
pub(crate) fn built_in_alias_problem(
    alias: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Option<String> {
    let Some(entry) = crate::catalog_data::BUILTIN_ALIASES
        .iter()
        .find(|a| a.name == alias)
    else {
        return Some(format!(
            "unknown built-in catalogue alias '${alias}' (official: No catalog value for the key)"
        ));
    };
    if let Some(gate) = entry.gate {
        if feature_state(gate) != Some(true) {
            return Some(format!(
                "built-in alias '${alias}' requires settings.{gate}.enabled = true (official: catalogue gated by {gate})"
            ));
        }
    }
    if let Some((_, _, bound)) = entry.version_rule {
        let allowed =
            compose_version().and_then(|v| crate::completion::version_lt(&v, bound)) == Some(true);
        if !allowed {
            return Some(format!(
                "built-in alias '${alias}' requires compose version < {bound} (official: materialIcons removed in compose 1.8.0)"
            ));
        }
    }
    None
}

/// Inline flow-mapping product (`product: {type: …}`): CLI-verified
/// 2026-12-18 (p05/p06/p33/p34/p36/p37) the official model desugars it to
/// the block mapping — the type enum, the kmp/lib platforms rule, a blank
/// `type` ("Expected a value: ProductType") and an empty mapping ("No value
/// for required property `type`") all error. The diagnostic covers the
/// whole flow value.
fn flow_product_problem(
    line_idx: usize,
    line: &str,
    byte_start: usize,
    value: &str,
    out: &mut Vec<Diagnostic>,
) {
    let inner = &value[1..value.len() - 1];
    let mut flow_type: Option<&str> = None;
    let mut saw_type = false;
    let mut platforms_present = false;
    for entry in inner.split(',') {
        let entry = entry.trim();
        if let Some((k, v)) = entry.split_once(':') {
            let k = k.trim();
            let v = v.trim();
            if k == "type" {
                saw_type = true;
                if !v.is_empty() {
                    flow_type = Some(v);
                }
            } else if k == "platforms" && !v.is_empty() {
                platforms_present = true;
            }
        }
    }
    if !saw_type {
        // `{}` — official (p36): "No value for required property `type`".
        out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            "blank-value",
            "product must not be blank (official: BlankValueNotAllowed)".to_string(),
        ));
        return;
    }
    match flow_type {
        None => out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            "blank-value",
            "product.type must not be blank (official: BlankValueNotAllowed)".to_string(),
        )),
        Some(t) if is_legal_product_type(t) => {
            if type_has_no_default_platforms(t) && !platforms_present {
                out.push(value_diagnostic(
                    line_idx,
                    line,
                    byte_start,
                    value,
                    Severity3::Warning,
                    "product-platforms-missing",
                    format!("product type '{t}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
                ));
            }
        }
        Some(t) => out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            "invalid-product-type",
            format!("invalid product type '{t}'"),
        )),
    }
}

/// `product` missing (D4-3): point at the last line of the document instead
/// of an empty default range. Message text = official CLI render
/// (CLI-verified 2026-12-18, probe p09).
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
        "Product type definition is missing. Define a product using a `product:` declaration",
    )
    .code("missing-product")
}

/// D4-6: nested unknown-key check — walk every mapping key along its YAML
/// indentation path and dereference each level on the `schema_data` model,
/// reporting keys absent from the resolved node (official semantics:
/// UnknownProperty, via `official_id("unknown-key")`).
///
/// Skipped on purpose:
/// - top-level keys (already covered by the main `check` loop);
/// - levels under user-controlled identifier mappings (`plugins` /
///   `mavenPlugins`): official UnknownPropertyInUserControlledType does not
///   flag plugin ids;
/// - anything that is not a plain-identifier mapping key: scalar list items
///   (catalog refs, `module:` refs, Maven coordinates/shorthands — these
///   contain `.` or `:` and are never schema keys), `key::`-malformed
///   values, and quoted/flow-style content.
///
/// List items that ARE mapping-form entries (`dependencies:`/`repositories:`
/// `{exported, scope, path, ...}` objects) are checked against their schema
/// node. Path normalization reuses the completion-side variant handling
/// (`@<modifier>` suffixes, `test-` prefixes).
fn nested_unknown_keys(text: &str, file: SchemaFile) -> Vec<Diagnostic> {
    fn plain_ident(s: &str) -> bool {
        !s.is_empty()
            && s.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }
    let mut out = Vec::new();
    let mut stack: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let is_item = trimmed.starts_with('-');
        // `-` 或单字节列表行硬切 [2..] 会越界 panic（真机实证 2026-12-17）。
        let content = if is_item {
            let rest = trimmed.strip_prefix('-').unwrap_or("").trim_start();
            if rest.is_empty() {
                continue;
            }
            rest
        } else {
            trimmed
        };
        // `module:lib` items are module-reference scalars, not mappings.
        if is_item && content.starts_with("module:") {
            continue;
        }
        // Coordinate-like items (`- a:b:c:d:e`) are scalar list entries, not
        // mapping openers: a plain mapping key cannot contain `:` (CLI probe
        // p28 reports only the coordinate error, never an unknown property).
        if is_item && content.matches(':').count() >= 2 {
            continue;
        }
        let Some(colon) = content.find(':') else {
            continue;
        };
        // `- a::b` and friends: a malformed coordinate, never a mapping key.
        if content[colon + 1..].trim_start().starts_with(':') {
            continue;
        }
        let key = content[..colon].trim();
        // Quoted nested keys parse as their bare name (CLI-verified
        // 2026-12-18, probe p35: `"bogus": 1` under product is flagged).
        let key = unquote(key);
        if !plain_ident(key) {
            continue;
        }
        // Effective indent: byte offset of the mapping key within the line
        // (list-item mapping keys sit deeper than their parent list key).
        let off = line.len() - content.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= off) {
            stack.pop();
        }
        let parent: Vec<String> = stack.last().map(|(_, p)| p.clone()).unwrap_or_default();
        let norm = normalize_schema_path(&[key.to_string()])
            .into_iter()
            .next()
            .unwrap_or_else(|| key.to_string());
        if parent.is_empty() {
            // Top level is checked by the main loop; only descend.
        } else {
            let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
            let user_controlled = parent
                .last()
                .is_some_and(|p| p == "plugins" || p == "mavenPlugins");
            if !user_controlled
                && schema_data::resolves_in(file, &refs)
                && !schema_data::known_in(file, &refs, &norm)
            {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Warning,
                    "unknown-key",
                    format!("unknown key '{}' under '{}'", norm, parent.join(".")),
                ));
            }
        }
        if schema_data::branch_in(
            file,
            &parent.iter().map(String::as_str).collect::<Vec<_>>(),
            &norm,
        ) {
            let mut path = parent;
            path.push(norm);
            stack.push((off, path));
        }
    }
    out
}

/// Structural check shared by module.yaml and project.yaml.
/// `top_keys` are the known top-level key names (Task 8: the single source is
/// `schema_data::top_keys`, all keys — Since filtering is a completion-side
/// concern; diagnostics deliberately cover every known key, Stable and New).
/// `require_product` only applies to module.yaml.
fn check(
    text: &str,
    file: SchemaFile,
    top_keys: &[String],
    require_product: bool,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Vec<Diagnostic> {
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
            // Quoted keys parse as their bare name (CLI-verified 2026-12-18,
            // probes p04/p35).
            let bare = unquote(key);
            let norm = normalize_top_key(bare);
            // `key:  # note` is a blank value too (comment stripped first;
            // CLI-verified 2026-12-18, probe p26).
            let t = strip_comment(line.trim_end()).trim_end();
            let blank_value = t.len() == key.len() + 1 && t.starts_with(key) && t.ends_with(':');
            in_product_block = norm == Some("product") && blank_value;
            in_dependencies = norm == Some("dependencies") && blank_value;
            if norm == Some("product") {
                seen_product = true;
                let (byte_start, value) = value_after_colon(line);
                if !value.is_empty() {
                    product_block_has_content = true;
                    if value.starts_with('{') && value.ends_with('}') {
                        // Inline flow-mapping form (`product: {type: …}`) —
                        // CLI-verified 2026-12-18 (probes p05/p06/p33/p34/
                        // p36/p37): desugared to the block mapping; the type
                        // enum and the kmp/lib platforms rules apply
                        // identically.
                        flow_product_problem(i, line, byte_start, value, &mut out);
                    } else if is_legal_product_type(value) {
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
            if norm == Some("dependencies") {
                // Inline flow list (`dependencies: [GAV]`) — CLI-verified
                // 2026-12-18 (probes p27/p38): entries are the same
                // dependency model and bad ones are rejected; check each.
                let value = value_after_colon(line).1.trim();
                if value.starts_with('[') && value.ends_with(']') {
                    for item in value[1..value.len() - 1].split(',') {
                        if let Some(problem) =
                            dependencie_problem(item.trim(), feature_state, compose_version)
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
                    continue;
                }
            }
            if norm.is_some_and(|n| !top_keys.iter().any(|k| k == n)) {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Warning,
                    "unknown-key",
                    format!("unknown key '{bare}'"),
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
            && let Some(problem) = dependencie_problem(item, feature_state, compose_version)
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
    out.extend(nested_unknown_keys(text, file));
    out
}

/// Extra host-derived context for the offline inspections that need files
/// outside the current document text (all optional: `None` means the input is
/// unavailable, so the rule is skipped instead of guessing).
#[derive(Default)]
pub struct ModuleContext<'a> {
    /// Declared catalog entries `(key, group:artifact[:version])` from
    /// `catalog.yaml` / `libs.versions.toml` (for AmperCanConvertToCatalogVersion).
    pub catalog_entries: &'a [(String, String)],
    /// `project.yaml` `modules:` entries, when a project file exists above the
    /// module (for AmperModuleNotInProject).
    pub project_modules: Option<&'a [String]>,
    /// Module directory path relative to the project root (`""` for the root
    /// module).
    pub module_dir_rel: Option<&'a str>,
    /// True when the module directory has a source folder (official
    /// AmperEmptyModuleInspection checks `src`, `test`, `src@<platform>`,
    /// `test@<platform>`).
    pub has_source_folder: Option<&'a dyn Fn(&[String]) -> bool>,
}

/// Structural diagnostics for one `module.yaml` text.
pub fn check_module_yaml(text: &str) -> Vec<Diagnostic> {
    module_yaml_diagnostics(
        text,
        &|f| crate::completion::text_gate_bool(text, f),
        &|| crate::completion::text_feature_version(text, "compose"),
        None,
    )
}

/// apply 链感知入口（lib.rs 接线）：门控求值器由调用方沿 apply 链构造
/// （`completion::chain_alias_gates`，memoize 缓存内聚于求值器）。
pub fn check_module_yaml_with_gates(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Vec<Diagnostic> {
    module_yaml_diagnostics(text, feature_state, compose_version, None)
}

/// Full entry used by the diagnostics provider: gates + host context for the
/// three offline inspections (catalog conversion, empty module, module not in
/// project).
pub fn check_module_yaml_with_context(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    ctx: Option<&ModuleContext>,
) -> Vec<Diagnostic> {
    module_yaml_diagnostics(text, feature_state, compose_version, ctx)
}

fn module_yaml_diagnostics(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    ctx: Option<&ModuleContext>,
) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Module)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    let mut out = check(
        text,
        SchemaFile::Module,
        &keys,
        true,
        feature_state,
        compose_version,
    );
    if let Some(ctx) = ctx {
        out.extend(can_convert_to_catalog_version_diagnostics(text, ctx));
        out.extend(empty_module_diagnostics(text, ctx));
        out.extend(module_not_in_project_diagnostics(text, ctx));
    }
    out
}

// ---- Offline P1 inspections (AmperCanConvertToCatalogVersion,
//      AmperEmptyModuleInspection, AmperModuleNotInProject) ----
//
// Wording/severity evidence:
// - AmperBundle.properties: inspections.can.convert.to.catalog.version.*,
//   inspections.empty.module=Empty module without sources,
//   inspections.module.not.in.project=Kotlin module is not registered in the
//   project file; all three registered as level="WARNING" (plugin.xml:239-243).
// - AmperCanConvertToCatalogVersionInspectionBase.kt: message selection by
//   present/absent dependency/catalog version; processDependency skips text
//   starting with `$` or `.`; matches group:artifact against the catalog.
// - AmperEmptyModuleInspectionBase.kt / ForYaml.kt: visits top-level `product`
//   type element; possible source folders = src/test + src@/test@ for every
//   platform and its ancestors; reports on the type element.
// - AmperModuleNotInProjectInspectionBase.kt / ForYaml.kt: module.yaml whose
//   directory is not in project.yaml modules (root module included by
//   default); reports on the file.

/// Extract `(group, artifact, version)` from a Maven coordinate-like string.
/// `version` is `None` when only two segments are present.
fn coordinate_parts(s: &str) -> Option<(String, String, Option<String>)> {
    let segs: Vec<&str> = s.split(':').collect();
    if segs.len() < 2 || segs.len() > 4 {
        return None;
    }
    if !segs.iter().all(|x| {
        !x.is_empty()
            && x.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
    }) {
        return None;
    }
    let version = segs.get(2).map(|v| (*v).to_string());
    Some((segs[0].to_string(), segs[1].to_string(), version))
}

/// AmperCanConvertToCatalogVersion: a raw GAV dependency matching an already
/// declared catalog entry (same group:artifact) can be replaced by the catalog
/// reference. Message variants follow the official bundle strings.
fn can_convert_to_catalog_version_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    if ctx.catalog_entries.is_empty() {
        return Vec::new();
    }
    let catalog: Vec<(String, String, Option<String>)> = ctx
        .catalog_entries
        .iter()
        .filter_map(|(_, gav)| coordinate_parts(gav))
        .collect();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let in_deps = current_top.is_some_and(|k| {
            crate::completion::DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        });
        if !in_deps {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item_raw) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = strip_comment(item_raw.trim()).trim();
        if item.is_empty()
            || item.starts_with('$')
            || item.starts_with('.')
            || item.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((group, artifact, dep_ver)) = coordinate_parts(item) else {
            continue;
        };
        let Some((_, _, cat_ver)) = catalog
            .iter()
            .find(|(g, a, _)| *g == group && *a == artifact)
        else {
            continue;
        };
        let message = match (&dep_ver, cat_ver) {
            (None, None) => "Can be converted to catalog version".to_string(),
            (Some(d), Some(c)) if d == c => "Can be converted to catalog version".to_string(),
            (_, None) => {
                "Can be converted to catalog version (with no version instead)".to_string()
            }
            (_, Some(c)) => {
                format!("Can be converted to catalog version (with version {c} instead)")
            }
        };
        let byte_start = line.len() - trimmed.len() + 2;
        out.push(value_diagnostic(
            i,
            line,
            byte_start,
            item,
            Severity3::Warning,
            "can-convert-to-catalog-version",
            message,
        ));
    }
    out
}

/// Parent chain of official platform pretty names (platform.kt natural
/// hierarchy, COMMON excluded). Used only to derive source folder names
/// (`src@<pretty>`, `test@<pretty>`) for the empty-module inspection.
pub(crate) fn platform_ancestors(platform: &str) -> &'static [&'static str] {
    match platform {
        "jvm" => &["jvm"],
        "android" => &["android"],
        "js" => &["js", "web"],
        "wasmJs" => &["wasmJs", "web"],
        "wasmWasi" => &["wasmWasi", "web"],
        "linuxX64" => &["linuxX64", "linux", "native"],
        "linuxArm64" => &["linuxArm64", "linux", "native"],
        "macosX64" => &["macosX64", "macos", "apple", "native"],
        "macosArm64" => &["macosArm64", "macos", "apple", "native"],
        "tvosArm64" => &["tvosArm64", "tvos", "apple", "native"],
        "tvosX64" => &["tvosX64", "tvos", "apple", "native"],
        "tvosSimulatorArm64" => &["tvosSimulatorArm64", "tvos", "apple", "native"],
        "iosArm64" => &["iosArm64", "ios", "apple", "native"],
        "iosSimulatorArm64" => &["iosSimulatorArm64", "ios", "apple", "native"],
        "iosX64" => &["iosX64", "ios", "apple", "native"],
        "watchosArm64" => &["watchosArm64", "watchos", "apple", "native"],
        "watchosArm32" => &["watchosArm32", "watchos", "apple", "native"],
        "watchosDeviceArm64" => &["watchosDeviceArm64", "watchos", "apple", "native"],
        "watchosSimulatorArm64" => &["watchosSimulatorArm64", "watchos", "apple", "native"],
        "mingwX64" => &["mingwX64", "mingw", "native"],
        "androidNativeArm32" => &["androidNativeArm32", "androidNative", "native"],
        "androidNativeArm64" => &["androidNativeArm64", "androidNative", "native"],
        "androidNativeX64" => &["androidNativeX64", "androidNative", "native"],
        "androidNativeX86" => &["androidNativeX86", "androidNative", "native"],
        "web" => &["web"],
        "native" => &["native"],
        "apple" => &["apple", "native"],
        "linux" => &["linux", "native"],
        "macos" => &["macos", "apple", "native"],
        "tvos" => &["tvos", "apple", "native"],
        "ios" => &["ios", "apple", "native"],
        "watchos" => &["watchos", "apple", "native"],
        "mingw" => &["mingw", "native"],
        "androidNative" => &["androidNative", "native"],
        _ => &[],
    }
}

/// Product type value span + platforms for the empty module inspection.
/// Supports scalar shorthand, block mapping and inline flow mapping.
struct ProductTypeInfo<'a> {
    platforms: Vec<String>,
    line_idx: usize,
    byte_start: usize,
    line: &'a str,
    value: &'a str,
}

fn product_type_info(text: &str) -> Option<ProductTypeInfo<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if top_key(line) != Some("product") {
            continue;
        }
        let (byte_start, value) = value_after_colon(line);
        if !value.is_empty() {
            let ty = if value.starts_with('{') && value.ends_with('}') {
                let inner = &value[1..value.len() - 1];
                let mut ty = None;
                let mut platforms = Vec::new();
                let mut saw_platforms = false;
                for entry in inner.split(',') {
                    if let Some((k, v)) = entry.split_once(':') {
                        let (k, v) = (k.trim(), v.trim());
                        if k == "type" {
                            ty = Some(v.trim_matches('"').trim_matches('\'').to_string());
                        } else if k == "platforms" {
                            saw_platforms = true;
                            platforms = split_inline_platforms(v);
                        }
                    }
                }
                let ty = ty?;
                if !saw_platforms {
                    platforms = default_platforms_for(&ty);
                }
                return Some(ProductTypeInfo {
                    platforms,
                    line_idx: i,
                    byte_start,
                    line,
                    value,
                });
            } else {
                value.trim_matches('"').trim_matches('\'').to_string()
            };
            let platforms = default_platforms_for(&ty);
            return Some(ProductTypeInfo {
                platforms,
                line_idx: i,
                byte_start,
                line,
                value,
            });
        }
        // Block mapping: collect type + platforms.
        let pindent = line.len() - line.trim_start().len();
        let mut ty: Option<String> = None;
        let mut type_span: Option<(usize, usize)> = None;
        let mut platforms = Vec::new();
        let mut platforms_seen = false;
        let mut j = i + 1;
        while j < lines.len() {
            let raw = lines[j];
            let t = raw.trim_start();
            let indent = raw.len() - t.len();
            if !t.is_empty() && !t.starts_with('#') && indent <= pindent {
                break;
            }
            if t.is_empty() || t.starts_with('#') {
                j += 1;
                continue;
            }
            let (k, v) = t.split_once(':').unwrap_or((t, ""));
            let k = k.trim();
            let v = strip_comment(v).trim();
            if k == "type" && ty.is_none() {
                ty = Some(v.trim_matches('"').trim_matches('\'').to_string());
                let colon = raw.find(':')?;
                let rest = &raw[colon + 1..];
                type_span = Some((j, colon + 1 + (rest.len() - rest.trim_start().len())));
            } else if k == "platforms" {
                platforms_seen = true;
                if !v.is_empty() {
                    platforms = split_inline_platforms(v);
                } else {
                    let mut k2 = j + 1;
                    while k2 < lines.len() {
                        let r = lines[k2];
                        let t2 = r.trim_start();
                        let ind2 = r.len() - t2.len();
                        if t2.is_empty() {
                            k2 += 1;
                            continue;
                        }
                        if ind2 <= indent || !t2.starts_with('-') {
                            break;
                        }
                        let item = t2.trim_start_matches('-').trim();
                        if !item.is_empty() {
                            platforms
                                .push(item.trim_matches('"').trim_matches('\'').trim().to_string());
                        }
                        k2 += 1;
                    }
                }
            }
            j += 1;
        }
        let ty = ty?;
        if ty.is_empty() {
            return None;
        }
        if !platforms_seen {
            platforms = default_platforms_for(&ty);
        }
        let (tl, tstart) = type_span?;
        let tline = lines[tl];
        let value = strip_comment(&tline[tstart..]).trim();
        if value.is_empty() {
            return None;
        }
        return Some(ProductTypeInfo {
            platforms,
            line_idx: tl,
            byte_start: tstart,
            line: tline,
            value,
        });
    }
    None
}

fn split_inline_platforms(s: &str) -> Vec<String> {
    let s = s.trim();
    let s = s.strip_prefix('[').unwrap_or(s);
    let s = s.split(']').next().unwrap_or(s);
    s.split(',')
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

/// Default platform implied by a product type when `product.platforms` is
/// omitted (`jvm/app` -> jvm, `ios/app` -> ios; `kmp` types have none).
fn default_platforms_for(ty: &str) -> Vec<String> {
    if let Some((pfx, _)) = ty.split_once('/')
        && pfx != "kmp"
        && !pfx.is_empty()
    {
        return vec![pfx.to_string()];
    }
    Vec::new()
}

/// AmperEmptyModuleInspection: module with a valid product type but no source
/// folder (`src`, `test`, `src@<platform>`, `test@<platform>` for the
/// product's platforms and their ancestors). Reports on the type element.
fn empty_module_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    let Some(has_source) = ctx.has_source_folder else {
        return Vec::new();
    };
    let Some(info) = product_type_info(text) else {
        return Vec::new();
    };
    let mut names: Vec<String> = vec!["src".into(), "test".into()];
    let mut all_platforms: Vec<&'static str> = Vec::new();
    for p in &info.platforms {
        for anc in platform_ancestors(p) {
            if !all_platforms.contains(anc) {
                all_platforms.push(anc);
            }
        }
    }
    for p in all_platforms {
        if p == "common" || p.is_empty() {
            continue;
        }
        names.push(format!("src@{p}"));
        names.push(format!("test@{p}"));
    }
    if has_source(&names) {
        return Vec::new();
    }
    vec![value_diagnostic(
        info.line_idx,
        info.line,
        info.byte_start,
        info.value,
        Severity3::Warning,
        "empty-module",
        "Empty module without sources".to_string(),
    )]
}

/// Simple path glob matcher for `project.yaml` `modules:` entries (`*` and `?`
/// within a segment; official `**` is reported separately and not supported in
/// matching).
fn module_glob_matches(pattern: &str, rel: &str) -> bool {
    let psegs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let rsegs: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if psegs.len() != rsegs.len() {
        return false;
    }
    psegs.iter().zip(rsegs.iter()).all(|(p, r)| {
        let pc: Vec<char> = p.chars().collect();
        let rc: Vec<char> = r.chars().collect();
        fn match_seg(p: &[char], r: &[char]) -> bool {
            match (p.first(), r.first()) {
                (None, None) => true,
                (Some('*'), _) => match_seg(&p[1..], r) || (!r.is_empty() && match_seg(p, &r[1..])),
                (Some('?'), _) => !r.is_empty() && match_seg(&p[1..], &r[1..]),
                (Some(pc), Some(rc)) if pc == rc => match_seg(&p[1..], &r[1..]),
                _ => false,
            }
        }
        match_seg(&pc, &rc)
    })
}

fn normalize_module_entry(entry: &str) -> String {
    let e = entry.trim().trim_matches('"').trim_matches('\'');
    let e = e.strip_prefix("//").unwrap_or(e);
    let e = e.strip_prefix("./").unwrap_or(e);
    e.trim_end_matches('/').to_string()
}

/// AmperModuleNotInProject: module.yaml directory not listed in the project
/// file's `modules:` list (root module is included by default).
fn module_not_in_project_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    let (Some(modules), Some(rel)) = (ctx.project_modules, ctx.module_dir_rel) else {
        return Vec::new();
    };
    // Root module is included by default (ProjectDiagnosticId
    // ModuleRootIsIncludedByDefault).
    if rel.is_empty() {
        return Vec::new();
    }
    let rel = normalize_module_entry(rel);
    let listed = modules.iter().any(|m| {
        let entry = normalize_module_entry(m);
        if entry.is_empty() {
            return false;
        }
        if entry.contains('*') || entry.contains('?') {
            module_glob_matches(&entry, &rel)
        } else {
            entry == rel
        }
    });
    if listed {
        return Vec::new();
    }
    // Official registerProblem(file, ...) highlights the whole module file.
    let lines: Vec<&str> = text.lines().collect();
    let last_line = lines.len().saturating_sub(1) as u32;
    let last_len = lines
        .last()
        .map(|l| l.encode_utf16().count() as u32)
        .unwrap_or(0);
    vec![
        Diagnostic::new(
            Range {
                start: Position::new(0, 0),
                end: Position::new(last_line, last_len),
            },
            Severity3::Warning.to_sdk(),
            "Kotlin module is not registered in the project file",
        )
        .code("module-not-in-project"),
    ]
}

/// Parse the `modules:` list of a `project.yaml` text (block `- item` list or
/// inline `[a, b]` flow list; comments stripped).
pub fn parse_project_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_modules = false;
    let mut modules_indent = 0usize;
    for raw in text.lines() {
        let t = raw.trim_start();
        let indent = raw.len() - t.len();
        if !in_modules {
            if top_key(raw) == Some("modules") {
                let value = raw
                    .split_once(':')
                    .map(|(_, v)| strip_comment(v).trim())
                    .unwrap_or("");
                if value.starts_with('[') {
                    out.extend(split_module_inline(value));
                    break;
                }
                in_modules = true;
                modules_indent = indent;
            }
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if indent <= modules_indent {
            break;
        }
        if let Some(item) = t.strip_prefix('-') {
            let item = strip_comment(item.trim()).trim();
            let item = item.trim_matches('"').trim_matches('\'');
            if !item.is_empty() {
                out.push(item.to_string());
            }
        }
    }
    out
}

fn split_module_inline(value: &str) -> Vec<String> {
    let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|s| {
            strip_comment(s.trim())
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Structural diagnostics for one `project.yaml` text (no `product` rule).
pub fn check_project_yaml(text: &str) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Project)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    // project.yaml 无 settings，feature 门控不适用：别名保守放行（gate 恒
    // 启用、version 取 0.0.0 使版本规则恒满足），不在 project 层引入新警告。
    check(
        text,
        SchemaFile::Project,
        &keys,
        false,
        &|_| Some(true),
        &|| Some("0.0.0".to_string()),
    )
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
        assert_eq!(official_id("missing-product"), Some("ProductNotDefined"));
        assert_eq!(official_id("blank-value"), Some("BlankValueNotAllowed"));
        assert_eq!(
            official_id("product-platforms-missing"),
            Some("ProductPlatformsShouldNotBeEmpty")
        );
        // D4-6: unknown-key now maps to the official model-level id.
        assert_eq!(official_id("unknown-key"), Some("UnknownProperty"));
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
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n  - ch.qos.logback:logback-classic\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn bare_artifact_dependency_is_flagged() {
        // CLI v0.14.1 rejects a single-segment artifact ("kotlin-stdlib") with
        // "should contain at least two parts" — 2026-12-17 verdict, previously
        // accepted here as shorthand (false negative).
        let text = "product: jvm/app\ndependencies:\n  - kotlin-stdlib\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert!(out[0].message.contains("kotlin-stdlib"));
    }

    #[test]
    fn libs_refs_are_accepted() {
        // Official Toolchain accepts `$libs.<key>` catalog references
        // (dsm_mobile's real module.yaml uses `$libs.androidx.activity.compose`).
        let text = "product: jvm/app\ndependencies:\n  - $libs.androidx.activity.compose\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn bare_dash_line_does_not_panic() {
        // 裸 `-` 行（长度 1）曾使 `trimmed[2..]` 越界 panic（真机实证 2026-12-17）。
        let text = "product: jvm/app\ndependencies:\n  -\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn compose_builtins_are_accepted() {
        // Compose-enabled modules provide the `$compose.preview` / `$compose.uiTooling`
        // built-in aliases; `kotlin check` passes on a real project using them.
        let text = "settings:\n  compose: enabled\nproduct: jvm/app\ndependencies:\n  - $compose.preview\n  - $compose.uiTooling\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn compose_builtins_warn_when_compose_disabled() {
        // compose 未启用 → `$compose.*` 与 CLI 一致不再放行，落 bad-dependency 警告。
        let text = "product: jvm/app\ndependencies:\n  - $compose.preview\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        // 显式关闭同样警告。
        let off = "settings:\n  compose:\n    enabled: false\nproduct: jvm/app\ndependencies:\n  - $compose.ui\n";
        assert_eq!(codes(&check_module_yaml(off)), ["bad-dependency"]);
    }

    // ---- 内建目录别名门控（CLI-verified 2026-12-18, v0.15.0 probe matrix：
    //      alias 存在 + gate 启用才接受；A=正值/门控负值，C=未知名，D=@平台后缀）----

    #[test]
    fn unconditional_builtin_aliases_accepted_without_settings() {
        // A1: `$kotlin.test` 族无门控——无 settings 直接接受。
        let text = "product: jvm/app\ndependencies:\n  - $kotlin.test\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn ktor_builtin_alias_requires_gate() {
        // A2/B1: `$ktor.server.netty` 无 settings.ktor → CLI "No catalog value
        // for the key"；启用后接受。dogfood 误报即此组（2026-12-18）。
        let off = "product: jvm/app\ndependencies:\n  - $ktor.server.netty\n";
        let out = check_module_yaml(off);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert!(out[0].message.contains("settings.ktor.enabled"));
        let on = "settings:\n  ktor:\n    enabled: true\nproduct: jvm/app\ndependencies:\n  - $ktor.server.netty\n  - $ktor.server.core\n";
        assert!(check_module_yaml(on).is_empty());
    }

    #[test]
    fn dataframe_builtin_alias_requires_gate() {
        // A3: `$kotlin.dataframe.json` 同门控（嵌套 settings.kotlin.dataframe）。
        let off = "product: jvm/app\ndependencies:\n  - $kotlin.dataframe.json\n";
        assert_eq!(codes(&check_module_yaml(off)), ["bad-dependency"]);
        let on = "settings:\n  kotlin:\n    dataframe:\n      enabled: true\nproduct: jvm/app\ndependencies:\n  - $kotlin.dataframe.json\n";
        assert!(check_module_yaml(on).is_empty());
    }

    #[test]
    fn unknown_builtin_alias_flagged() {
        // C2: 不在清单的 `$name` → CLI "No catalog value for the key"。
        let text = "product: jvm/app\ndependencies:\n  - $notabuiltin\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert!(out[0].message.contains("notabuiltin"));
    }

    #[test]
    fn builtin_alias_platform_suffix_flagged() {
        // D1: `@<platform>` 后缀在内建别名上不合法——CLI 把整体当 key 查失败。
        let text = "settings:\n  ktor:\n    enabled: true\nproduct: jvm/app\ndependencies:\n  - $ktor.server.netty@android\n";
        assert_eq!(codes(&check_module_yaml(text)), ["bad-dependency"]);
    }

    #[test]
    fn materialicons_alias_version_gated() {
        // version_rule：materialIcons 仅 compose < 1.8.0；版本可判 ≥ 边界 →
        // 警告；边界内放行。
        let old = "settings:\n  compose:\n    enabled: true\n    version: 1.7.5\nproduct: jvm/app\ndependencies:\n  - $compose.materialIconsCore\n";
        assert!(check_module_yaml(old).is_empty());
        let new_ = "settings:\n  compose:\n    enabled: true\n    version: 1.8.0\nproduct: jvm/app\ndependencies:\n  - $compose.materialIconsCore\n";
        assert_eq!(codes(&check_module_yaml(new_)), ["bad-dependency"]);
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
        let text = "product:\n  type: lib\n";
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

    // ---- D4-6: nested unknown-key (model-level path dereferencing) ----

    #[test]
    fn unknown_second_level_settings_key_warns() {
        let text = "product: jvm/app\nsettings:\n  bogusJvm: x\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert_eq!(out[0].message, "unknown key 'bogusJvm' under 'settings'");
    }

    #[test]
    fn known_settings_subtree_keys_pass() {
        let text =
            "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n    jdk:\n      version: 21\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn unknown_deep_settings_key_warns_at_its_line() {
        let text = "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      bogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 4);
        assert!(out[0].message.contains("settings.jvm.jdk"));
    }

    #[test]
    fn unknown_product_second_level_key_warns() {
        let text = "product:\n  bogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].message, "unknown key 'bogus' under 'product'");
    }

    #[test]
    fn mapping_form_dependency_item_keys_are_checked() {
        let known =
            "product: jvm/app\ndependencies:\n  - exported: true\n  - scope: runtime-only\n";
        assert!(check_module_yaml(known).is_empty());
        let text = "product: jvm/app\ndependencies:\n  - bogusOpt: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 2);
        assert!(out[0].message.contains("dependencies"));
    }

    #[test]
    fn scalar_dependency_forms_are_never_mapped_keys() {
        // catalog refs, module refs, GAV and group:artifact shorthand stay
        // clean; a bare artifact is flagged (see bare_artifact_dependency_is_flagged).
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn plugin_id_levels_are_user_controlled_and_not_flagged() {
        let text = "modules:\n  - //app\nplugins:\n  my-plugin:\n";
        assert!(check_project_yaml(text).is_empty());
        let text_m = "product: jvm/app\nmavenPlugins:\n  some.id: {}\n";
        assert!(check_module_yaml(text_m).is_empty());
    }

    #[test]
    fn repositories_item_keys_are_checked() {
        let text = "product: jvm/app\nrepositories:\n  - url: https://maven.example\n    bogusRepoKey: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 3);
        assert!(out[0].message.contains("repositories"));
    }

    #[test]
    fn modifier_variants_resolve_to_base_path() {
        // `settings@test` style variants normalize to the base schema path,
        // so known subkeys under them are not false-flagged (D3-3/D4-6).
        let text = "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn malformed_coordinate_item_is_not_double_reported() {
        let text = "product: jvm/app\ndependencies:\n  - a::b\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
    }

    // ---- @qualifier keys & test- aliases (official parsePropertyKeyContexts,
    // CLI-verified 2026-12-17) ----

    #[test]
    fn platform_qualified_deps_key_is_not_unknown() {
        let text = "product:\n  type: kmp/lib\n  platforms: [android]\ndependencies@android:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    #[test]
    fn test_deps_alias_is_rejected_like_cli() {
        // p23 (0.15.0, 2026-12-18): the CLI reports "Unknown property
        // `test-deps`" — the former fold was wrong. Only `test-settings`
        // and `test-dependencies` fold (p24/p32).
        let text = "product: jvm/app\ntest-deps:\n  - kotlin-test:kotlin-test\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
    }

    #[test]
    fn test_settings_alias_is_not_unknown() {
        let text = "product: jvm/app\ntest-settings:\n  jvm:\n    release: 21\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    #[test]
    fn test_bogus_prefix_is_still_unknown() {
        // Official folding is exact (`test-settings`, `test-dependencies`);
        // arbitrary test- prefixes do NOT fold (probes p40/p41: even
        // `test-resources` is an unknown property).
        let text = "product: jvm/app\ntest-bogus-prefix:\n  - x\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
    }

    #[test]
    fn multiple_qualifiers_skip_unknown_key() {
        // Official reports MultipleQualifiers (not modeled here); the check
        // must not false-flag unknown-key.
        let text = "product: jvm/app\ndependencies@android+jvm:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    #[test]
    fn module_reference_mapping_form_is_accepted() {
        // `//<module>: <scope>` — official accepts the form; a
        // self-dependency is a separate semantic check we don't model.
        let text = "product: jvm/app\ndependencies:\n  - //dsm-sdk: exported\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    // ---- 2026-12-18 CLI 0.15.0 probe matrix (39 probes) alignment ----

    #[test]
    fn scalar_product_trailing_comment_is_stripped() {
        // p02: `product: jvm/app # jvm app` builds.
        let text = "product: jvm/app # jvm app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn product_comment_only_value_is_blank() {
        // p03: `product: # todo` errors ("Expected a value") — the comment
        // is absent, leaving a blank product.
        let text = "product: # todo\n";
        assert_eq!(codes(&check_module_yaml(text)), ["blank-value"]);
    }

    #[test]
    fn dependency_item_trailing_comment_is_stripped() {
        // p08: `- GAV:1.0 # core` builds.
        let text =
            "product: jvm/app\ndependencies:\n  - ch.qos.logback:logback-classic:1.5.38 # core\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn comment_after_deps_key_still_checks_items() {
        // p26: `dependencies: # deps` parses as a deps block — items are checked.
        let text = "product: jvm/app\ndependencies: # deps\n  - kotlin-stdlib\n";
        assert_eq!(codes(&check_module_yaml(text)), ["bad-dependency"]);
    }

    #[test]
    fn quoted_legal_top_key_is_accepted() {
        // p04: `"dependencies":` parses as the deps key.
        let text =
            "product: jvm/app\n\"dependencies\":\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn quoted_unknown_key_is_flagged_by_bare_name() {
        let text = "product: jvm/app\n\"bogus\": 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].message, "unknown key 'bogus'");
    }

    #[test]
    fn quoted_nested_unknown_key_is_flagged() {
        // p35: `"bogus": 1` inside product is "Unknown property `bogus`".
        let text = "product:\n  type: jvm/app\n  \"bogus\": 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    #[test]
    fn mapping_form_gav_item_is_accepted() {
        // p07: `- GAV:1.0:` + nested options is accepted at model level
        // (nested keys stay schema-checked by the nested pass).
        let text = "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0:\n      exported: true\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn mapping_form_gav_item_nested_unknown_is_flagged() {
        let text =
            "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0:\n      bogusOpt: 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    #[test]
    fn inline_flow_gav_item_is_accepted() {
        // p39: `- GAV:1.0: {exported: true}` is accepted.
        let text =
            "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0: {exported: true}\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn coordinate_five_parts_is_flagged() {
        // p28: "should contain at most four parts …, but got `5`".
        let text = "product: jvm/app\ndependencies:\n  - a:b:c:d:e\n";
        assert_eq!(codes(&check_module_yaml(text)), ["bad-dependency"]);
    }

    #[test]
    fn coordinate_four_parts_are_accepted() {
        // p29: the four-part form builds.
        let text =
            "product: jvm/app\ndependencies:\n  - ch.qos.logback:logback-classic:1.5.38:tests\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn flow_product_forms_match_cli() {
        // p05 clean / p06 bad type / p33 kmp/lib without platforms /
        // p34 with platforms / p36 empty mapping / p37 blank type.
        assert!(check_module_yaml("product: {type: jvm/app}\n").is_empty());
        assert_eq!(
            codes(&check_module_yaml("product: {type: jvm/appp}\n")),
            ["invalid-product-type"]
        );
        assert_eq!(
            codes(&check_module_yaml("product: {type: kmp/lib}\n")),
            ["product-platforms-missing"]
        );
        assert!(check_module_yaml("product: {type: kmp/lib, platforms: [jvm]}\n").is_empty());
        assert_eq!(codes(&check_module_yaml("product: {}\n")), ["blank-value"]);
        assert_eq!(
            codes(&check_module_yaml("product: {type: }\n")),
            ["blank-value"]
        );
    }

    #[test]
    fn flow_dependency_list_items_are_checked() {
        // p27 legal flow list builds; p38 a bad flow item is rejected.
        assert!(
            check_module_yaml(
                "product: jvm/app\ndependencies: [ch.qos.logback:logback-classic:1.5.38]\n"
            )
            .is_empty()
        );
        assert_eq!(
            codes(&check_module_yaml(
                "product: jvm/app\ndependencies: [kotlin-stdlib]\n"
            )),
            ["bad-dependency"]
        );
    }

    #[test]
    fn test_dependencies_fragment_items_are_checked() {
        // p32: `test-dependencies:` items are validated as dependencies.
        let text = "product: jvm/app\ntest-dependencies:\n  - kotlin-stdlib\n";
        assert_eq!(codes(&check_module_yaml(text)), ["bad-dependency"]);
        let legal =
            "product: jvm/app\ntest-dependencies:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(legal).is_empty());
    }

    #[test]
    fn missing_product_message_matches_official() {
        // p09: official CLI text.
        let out = check_module_yaml("dependencies:\n  - ch.qos.logback:logback-classic:1.5.38\n");
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(
            out[0].message,
            "Product type definition is missing. Define a product using a `product:` declaration"
        );
    }

    // ---- Offline P1 inspections: catalog conversion, empty module,
    //      module not in project ----

    fn run_with_ctx(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
        module_yaml_diagnostics(
            text,
            &|f| crate::completion::text_gate_bool(text, f),
            &|| crate::completion::text_feature_version(text, "compose"),
            Some(ctx),
        )
    }

    #[test]
    fn official_id_maps_p1_inspection_codes() {
        assert_eq!(
            official_id("can-convert-to-catalog-version"),
            Some("AmperCanConvertToCatalogVersion")
        );
        assert_eq!(
            official_id("empty-module"),
            Some("AmperEmptyModuleInspection")
        );
        assert_eq!(
            official_id("module-not-in-project"),
            Some("AmperModuleNotInProject")
        );
    }

    #[test]
    fn can_convert_to_catalog_version_wording_and_span() {
        let entries = vec![(
            "ktor".to_string(),
            "io.ktor:ktor-client-core:3.2.0".to_string(),
        )];
        let base_ctx = ModuleContext {
            catalog_entries: &entries,
            ..Default::default()
        };
        // No conflict: same version.
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let out = run_with_ctx(text, &base_ctx);
        assert_eq!(codes(&out), ["can-convert-to-catalog-version"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].message, "Can be converted to catalog version");
        assert_eq!(out[0].range.start, Position::new(2, 4));
        assert_eq!(out[0].range.end, Position::new(2, 34));
        // Conflict: different version.
        let text2 = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:9.9.9\n";
        let out2 = run_with_ctx(text2, &base_ctx);
        assert_eq!(codes(&out2), ["can-convert-to-catalog-version"]);
        assert_eq!(
            out2[0].message,
            "Can be converted to catalog version (with version 3.2.0 instead)"
        );
        // Dependency without version.
        let text3 = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core\n";
        let out3 = run_with_ctx(text3, &base_ctx);
        assert_eq!(
            out3[0].message,
            "Can be converted to catalog version (with version 3.2.0 instead)"
        );
        // No catalog match / `$` ref: no diagnostic.
        let text4 =
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-other:1.0\n  - $catalog.ktor\n";
        assert!(
            !codes(&run_with_ctx(text4, &base_ctx)).contains(&"can-convert-to-catalog-version")
        );
    }

    #[test]
    fn empty_module_inspection_uses_platform_source_folders() {
        let seen = std::cell::RefCell::new(Vec::<String>::new());
        let no_source = |names: &[String]| -> bool {
            *seen.borrow_mut() = names.to_vec();
            false
        };
        let ctx = ModuleContext {
            has_source_folder: Some(&no_source),
            ..Default::default()
        };
        let text = "product:\n  type: kmp/lib\n  platforms: [iosArm64]\n";
        let out = run_with_ctx(text, &ctx);
        assert_eq!(codes(&out), ["empty-module"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].message, "Empty module without sources");
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].range.start.character, 8);
        assert_eq!(out[0].range.end.character, 15);
        let names = seen.borrow().clone();
        assert!(names.contains(&"src".to_string()));
        assert!(names.contains(&"test".to_string()));
        assert!(names.contains(&"src@iosArm64".to_string()));
        assert!(names.contains(&"src@ios".to_string()));
        assert!(names.contains(&"src@apple".to_string()));
        assert!(names.contains(&"src@native".to_string()));
        // Source folder present: no diagnostic.
        let has_source = |_names: &[String]| -> bool { true };
        let ctx_ok = ModuleContext {
            has_source_folder: Some(&has_source),
            ..Default::default()
        };
        assert!(!codes(&run_with_ctx(text, &ctx_ok)).contains(&"empty-module"));
        // Scalar shorthand reports the product value span.
        let out2 = run_with_ctx("product: jvm/app\n", &ctx);
        assert_eq!(codes(&out2), ["empty-module"]);
        assert_eq!(out2[0].range.start.character, 9);
        assert_eq!(out2[0].range.end.character, 16);
        // Missing product: no empty-module (ProductNotDefined reports instead).
        assert!(!codes(&run_with_ctx("dependencies: []\n", &ctx)).contains(&"empty-module"));
    }

    #[test]
    fn module_not_in_project_inspection_checks_modules_list() {
        let modules = vec!["app".to_string(), "libs/*".to_string()];
        let ctx = ModuleContext {
            project_modules: Some(&modules),
            module_dir_rel: Some("shared"),
            ..Default::default()
        };
        let out = run_with_ctx("product: jvm/app\n", &ctx);
        assert_eq!(codes(&out), ["module-not-in-project"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(
            out[0].message,
            "Kotlin module is not registered in the project file"
        );
        assert_eq!(out[0].range.start, Position::new(0, 0));
        // Listed directly.
        let ctx_listed = ModuleContext {
            module_dir_rel: Some("app"),
            ..Default::default()
        };
        assert_eq!(
            codes(&run_with_ctx("product: jvm/app\n", &ctx_listed)),
            Vec::<&str>::new()
        );
        // Glob match.
        let ctx_glob = ModuleContext {
            module_dir_rel: Some("libs/common"),
            ..Default::default()
        };
        assert!(codes(&run_with_ctx("product: jvm/app\n", &ctx_glob)).is_empty());
        // Root module included by default.
        let ctx_root = ModuleContext {
            module_dir_rel: Some(""),
            ..Default::default()
        };
        assert!(codes(&run_with_ctx("product: jvm/app\n", &ctx_root)).is_empty());
        // Without project.yaml context: inspection skipped.
        assert!(
            !codes(&run_with_ctx(
                "product: jvm/app\n",
                &ModuleContext::default()
            ))
            .contains(&"module-not-in-project")
        );
    }

    #[test]
    fn parse_project_modules_supports_block_and_inline_forms() {
        assert_eq!(
            parse_project_modules("modules:\n  - app\n  - //shared # note\n"),
            vec!["app", "//shared"]
        );
        assert_eq!(
            parse_project_modules("modules: [app, \"libs\"]\n"),
            vec!["app", "libs"]
        );
        assert_eq!(
            parse_project_modules("modules:\n  - app\ndescription: x\n"),
            vec!["app"]
        );
    }
}
