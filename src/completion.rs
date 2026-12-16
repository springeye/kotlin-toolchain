//! YAML completion + `$catalog` / `$libs` navigation for Kotlin Toolchain
//! `module.yaml` / `project.yaml`.
//!
//! Key tables are anchored to CLI 0.14.1 (f53674b, 2026-11-20): verified on
//! this machine via `kotlin init --from-template=jvm-cli` output (top-level
//! `product`) and the project fixtures generated against the same template.

use crate::schema_data::{self, entries_at, find as schema_find, Kind, SchemaFile, Since};
use crate::schema_keys::all_top_keys;
use openidea_plugin::providers::{CompletionItem, CompletionKind};
use openidea_plugin::{host, Location, Position, Range};

/// Values accepted by `product.type` (0.14.1).
const PRODUCT_TYPES: [&str; 3] = ["jvm/app", "jvm/lib", "kmp/lib"];

/// Values accepted by `product.platforms` list items.
const PRODUCT_PLATFORMS: [&str; 3] = ["android", "ios", "jvm"];

/// Dependency-section top-level keys whose list items are catalog references.
pub const DEP_LIST_KEYS: [&str; 2] = ["dependencies", "test-dependencies"];

/// `dependencies@<platform>` variant suffixes.
const DEP_PLATFORM_VARIANTS: [&str; 3] = ["android", "ios", "jvm"];

/// The two reference prefixes understood inside dependency lists.
pub const REF_PREFIXES: [&str; 2] = ["$catalog.", "$libs."];

fn item(label: &str, kind: CompletionKind, detail: Option<&str>) -> CompletionItem {
    let mut it = CompletionItem::new(label, kind);
    it.detail = detail.map(str::to_string);
    it
}

/// The chain of ancestor mapping keys above `up_to_line` (0-based, exclusive):
/// lines `key:` with the smallest unclaimed indentation stack as parents.
/// List items, comments and lines at or after `up_to_line` are ignored.
pub fn key_path_at(text: &str, up_to_line: usize) -> Vec<String> {
    let mut stack: Vec<(usize, &str)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if i >= up_to_line {
            break;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let Some(colon) = trimmed.find(':') else { continue };
        let key = &trimmed[..colon];
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
        {
            continue;
        }
        let indent = line.len() - trimmed.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        stack.push((indent, key));
    }
    stack.into_iter().map(|(_, k)| k.to_string()).collect()
}

/// True when the CLI at `cli` (major.minor.patch) is 0.15 or newer and may
/// surface `Since::New` schema keys.
fn new_keys_allowed(cli: (u32, u32, u32)) -> bool {
    cli >= (0, 15, 0)
}

/// Sub-key completions for a nested position, queried from the generated
/// schema (`schema_data::entries_at`). Stable keys come first in schema
/// order; `Since::New` keys (CLI >= 0.15 only) are appended with a "0.15+"
/// detail marker so the main list stays Stable-only on 0.14.1.
fn schema_subkeys(path: &[String], cli: (u32, u32, u32)) -> Vec<CompletionItem> {
    let refs: Vec<&str> = path.iter().map(String::as_str).collect();
    let mut stable = Vec::new();
    let mut fresh = Vec::new();
    for entry in entries_at(&refs) {
        match entry.since {
            Since::Stable => stable.push(item(entry.name, CompletionKind::Field, None)),
            Since::New if new_keys_allowed(cli) => {
                fresh.push(item(entry.name, CompletionKind::Field, Some("0.15+")))
            }
            Since::New => {}
        }
    }
    stable.append(&mut fresh);
    stable
}

/// Value completions for a `key: ` position under `path`, dispatched by the
/// schema kind: enums give their values, bools give true/false. String and
/// other kinds suggest nothing (no guessed values).
fn value_completions(path: &[String], key: &str) -> Vec<CompletionItem> {
    let refs: Vec<&str> = path.iter().map(String::as_str).collect();
    let Some(entry) = schema_find(&refs, key) else {
        return Vec::new();
    };
    match entry.kind {
        Kind::Enum(values) => values
            .iter()
            .map(|v| item(v, CompletionKind::Value, Some("enum value")))
            .collect(),
        Kind::Bool => ["true", "false"]
            .iter()
            .map(|v| item(v, CompletionKind::Value, Some("bool")))
            .collect(),
        // Module schema currently has no Variant positions; the branch stays
        // for list-item label support once the schema grows one.
        Kind::Variant => Vec::new(),
        _ => Vec::new(),
    }
}

/// `product.type` enum values from the schema, with the 0.14.1 hardcoded
/// triple as a fallback should the generated data ever lose the entry.
fn product_type_values() -> Vec<CompletionItem> {
    if let Some(entry) = schema_find(&["product"], "type") {
        if let Kind::Enum(values) = entry.kind {
            return values
                .iter()
                .map(|v| item(v, CompletionKind::Value, Some("product type")))
                .collect();
        }
    }
    PRODUCT_TYPES
        .iter()
        .map(|k| item(k, CompletionKind::Value, Some("product type")))
        .collect()
}

// ---- CLI version detection (Since::New gating) ----

thread_local! {
    /// Cached detected CLI version; `None` = not yet probed. Probe failures
    /// are cached as the 0.14.1 Stable anchor (conservative: hides New keys).
    static CLI_VERSION_CACHE: std::cell::Cell<Option<(u32, u32, u32)>> =
        const { std::cell::Cell::new(None) };
}

/// First `major.minor.patch` triple found in `text` (e.g. `kotlin version
/// 0.14.1`); `None` when the output carries none.
fn parse_cli_version(text: &str) -> Option<(u32, u32, u32)> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let (seg1, rest) = (start, i);
        if i < b.len() && b[i] == b'.' {
            let s2 = i + 1;
            let mut j = s2;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > s2 && j < b.len() && b[j] == b'.' {
                let s3 = j + 1;
                let mut k = s3;
                while k < b.len() && b[k].is_ascii_digit() {
                    k += 1;
                }
                if k > s3 {
                    let major = text[seg1..rest].parse().ok()?;
                    let minor = text[s2..j].parse().ok()?;
                    let patch = text[s3..k].parse().ok()?;
                    return Some((major, minor, patch));
                }
            }
        }
    }
    None
}

/// The CLI version used to gate `Since::New` keys: probed once via
/// `host::run_command(kotlin --version)` and cached; a failed probe falls
/// back to the 0.14.1 Stable anchor. Unit tests inject versions directly
/// through `module_yaml_completions_with_cli` instead.
pub fn cached_cli_version() -> (u32, u32, u32) {
    CLI_VERSION_CACHE.with(|cache| {
        if let Some(v) = cache.get() {
            return v;
        }
        let detected = host::run_command(&crate::cli::kotlin_host_command(&["--version"]), None, None)
            .ok()
            .and_then(|out| parse_cli_version(&format!("{}{}", out.stdout, out.stderr)))
            .unwrap_or((0, 14, 1));
        cache.set(Some(detected));
        detected
    })
}

/// Test hook: clears the cached CLI version so a fresh probe (or fallback)
/// runs on the next `cached_cli_version`.
pub fn reset_cli_version_cache() {
    CLI_VERSION_CACHE.with(|cache| cache.set(None));
}

/// Completions for the current line of a module.yaml / project.yaml.
///
/// `line_prefix` is the text typed so far on the cursor line (from the line
/// start up to the caret); `at_line_start` is true when nothing but optional
/// indentation has been typed. The level is decided from the line prefix:
/// indentation only -> the sub-keys of the ancestor key path (`parent_path`,
/// top-level keys when empty); a `- ` list item -> `$catalog.` / `$libs.`
/// reference items in dependency sections, platform values under
/// `product.platforms`; `type` -> product types; a parent key with a colon
/// -> its second-level keys.
pub fn module_yaml_completions(
    line_prefix: &str,
    at_line_start: bool,
    parent_path: &[String],
) -> Vec<CompletionItem> {
    module_yaml_completions_with_cli(line_prefix, at_line_start, parent_path, (0, 14, 1))
}

/// Same as [`module_yaml_completions`] with the CLI version injected (the
/// unit-test and lib-wiring entry point): `(0, 14, 1)` keeps the historical
/// Stable-only behavior; `(0, 16, 0)` surfaces `Since::New` keys.
pub fn module_yaml_completions_with_cli(
    line_prefix: &str,
    at_line_start: bool,
    parent_path: &[String],
    cli: (u32, u32, u32),
) -> Vec<CompletionItem> {
    let t = line_prefix.trim_start();
    if at_line_start || t.is_empty() {
        return if parent_path.is_empty() {
            let mut items: Vec<CompletionItem> = all_top_keys()
                .iter()
                // Since::New 键（随 schema_data 派生进表，Module+Project）不进
                // 基础表：CLI >= 0.15 时 Module New 另行以 "0.15+" 标记追加。
                .filter(|k| {
                    !schema_data::top_keys(SchemaFile::Module)
                        .into_iter()
                        .chain(schema_data::top_keys(SchemaFile::Project))
                        .any(|e| matches!(e.since, Since::New) && e.name == **k)
                })
                .map(|k| item(k, CompletionKind::Property, None))
                .collect();
            // Since::New 顶层键（如 mavenPlugins）：CLI >= 0.15 才追加到尾部。
            if new_keys_allowed(cli) {
                for entry in schema_data::top_keys(SchemaFile::Module) {
                    if matches!(entry.since, Since::New)
                        && !items.iter().any(|i| i.label == entry.name)
                    {
                        items.push(item(entry.name, CompletionKind::Property, Some("0.15+")));
                    }
                }
            }
            items
        } else {
            schema_subkeys(parent_path, cli)
        };
    }
    if t.starts_with('-') {
        // Platform values under `product.platforms`; catalog references in
        // dependency sections; unknown sections fall back to references.
        if parent_path.last().is_some_and(|k| k == "platforms") && parent_path.iter().any(|k| k == "product") {
            return PRODUCT_PLATFORMS.iter().map(|k| item(k, CompletionKind::Value, Some("platform"))).collect();
        }
        return REF_PREFIXES
            .iter()
            .map(|p| item(p, CompletionKind::Constant, Some("catalog reference")))
            .collect();
    }
    // `dependencies@…` variant typing.
    if let Some(rest) = t.strip_prefix("dependencies@") {
        let rest = rest.trim_start_matches(':').trim_start();
        return DEP_PLATFORM_VARIANTS
            .iter()
            .filter(|p| p.starts_with(rest))
            .map(|p| item(&format!("dependencies@{p}"), CompletionKind::Property, Some("platform variant")))
            .collect();
    }
    if t.starts_with("type") {
        return product_type_values();
    }
    let sett = "settings";
    if t.starts_with(sett) {
        let rest = t[sett.len()..].trim_start_matches(':').trim_start_matches('.').trim();
        let mut path = vec![sett.to_string()];
        if !rest.is_empty() {
            path.push(rest.to_string());
        }
        return schema_subkeys(&path, cli);
    }
    if t.starts_with("product") {
        let rest = t["product".len()..].trim_start_matches(':').trim_start_matches('{').trim_start();
        if rest.is_empty() {
            return schema_subkeys(&["product".to_string()], cli);
        }
        if rest.starts_with("type") {
            return product_type_values();
        }
        return Vec::new();
    }
    // 值位置：`key: `（冒号后无内容）→ 按键类型给枚举/布尔值。
    if let Some(colon) = t.find(':') {
        let key = t[..colon].trim();
        if !key.is_empty()
            && t[colon + 1..].trim().is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
        {
            return value_completions(parent_path, key);
        }
    }
    Vec::new()
}

/// Completions for catalog references typed on the current line.
///
/// `typed` is the line prefix text; when it contains `$catalog.` or `$libs.`
/// the keys after it are filtered by prefix and returned as full reference
/// items (`$catalog.ktor`). No catalog keys (missing catalog.yaml) yields an
/// empty list silently.
pub fn catalog_completions(catalog_keys: &[String], typed: &str) -> Vec<CompletionItem> {
    for prefix in REF_PREFIXES {
        let Some(idx) = typed.find(prefix) else { continue };
        let rest = &typed[idx + prefix.len()..];
        return catalog_keys
            .iter()
            .filter(|k| k.starts_with(rest))
            .map(|k| {
                let label = format!("{prefix}{k}");
                item(&label, CompletionKind::Constant, Some("catalog key"))
            })
            .collect();
    }
    Vec::new()
}

/// UTF-16 column of the `n`-th char boundary in `s` (clamped to the end).
fn utf16_col(s: &str, byte_idx: usize) -> u32 {
    let idx = s.floor_char_boundary(byte_idx.min(s.len()));
    s[..idx].encode_utf16().count() as u32
}

/// The catalog key referenced at `at`, together with the matched prefix
/// (`$catalog.` / `$libs.`) and the reference's UTF-16 column span, when the
/// cursor sits inside a `$catalog.key` / `$libs.key` occurrence on its line.
fn key_at(text: &str, at: Position) -> Option<(String, String, u32, u32)> {
    let line = text.lines().nth(at.line as usize)?;
    let mut u16_off = 0u32;
    let mut byte_off = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > at.character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    for prefix in REF_PREFIXES {
        // Scan occurrences of the prefix in the line (byte-wise).
        let mut from = 0;
        while let Some(rel) = line[from..].find(prefix) {
            let start = from + rel;
            let key_start = start + prefix.len();
            let key_end = line[key_start..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'))
                .map(|r| key_start + r)
                .unwrap_or(line.len());
            if key_end > key_start && byte_off >= start && byte_off <= key_end {
                // The whole reference (`$catalog.xxx`) counts as the
                // clickable span: a cursor anywhere inside it resolves.
                let col = utf16_col(line, start);
                let key = line[key_start..key_end].to_string();
                let end_col = col + (prefix.len() + key.len()) as u32;
                return Some((prefix.to_string(), key, col, end_col));
            }
            from = key_end.max(key_start + 1);
        }
    }
    None
}

/// Candidate catalog files for the module.yaml at `doc_path`: `catalog.yaml`
/// or `libs.versions.toml` in the document's directory or any ancestor.
fn catalog_candidates(doc_path: &str) -> Vec<String> {
    let mut dirs: Vec<String> = Vec::new();
    let mut dir: Option<std::path::PathBuf> =
        std::path::Path::new(doc_path).parent().map(|p| p.to_path_buf());
    while let Some(d) = dir {
        dirs.push(d.to_string_lossy().replace('\\', "/"));
        dir = d.parent().map(|p| p.to_path_buf());
    }
    let mut out = Vec::new();
    for d in &dirs {
        out.push(format!("{d}/catalog.yaml"));
    }
    for d in &dirs {
        out.push(format!("{d}/libs.versions.toml"));
    }
    out
}

/// Candidates ordered by the reference prefix: a `$catalog.` reference looks
/// at `catalog.yaml` files first, a `$libs.` reference at `libs.versions.toml`
/// files first (the other file kind remains a fallback in both cases).
fn ordered_candidates(doc_path: &str, prefix: &str) -> Vec<String> {
    let mut out = catalog_candidates(doc_path);
    if prefix == "$libs." {
        // catalog_candidates returns [yaml…, toml…]; rotate for $libs.
        let split = out.iter().position(|p| p.ends_with(".toml")).unwrap_or(out.len());
        let tomls: Vec<String> = out.drain(split..).collect();
        let mut rotated = tomls;
        rotated.append(&mut out);
        out = rotated;
    }
    out
}

/// Location (0-based line, UTF-16 columns) of a YAML declaration of `key`:
/// any indented `key:` line, preferring one inside the top-level `catalog:`
/// section over same-named keys elsewhere (e.g. under `defaults:`).
fn yaml_declaration(content: &str, key: &str) -> Option<(usize, u32, u32)> {
    let catalog_section_at = content
        .lines()
        .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace));
    let mut fallback: Option<(usize, &str)> = None;
    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix(key) {
            if rest.starts_with(':') {
                let in_catalog_section = catalog_section_at.map(|s| i > s).unwrap_or(false);
                if in_catalog_section {
                    let col = utf16_col(line, line.len() - trimmed.len());
                    return Some((i, col, col + key.encode_utf16().count() as u32));
                }
                if fallback.is_none() {
                    fallback = Some((i, line));
                }
            }
        }
    }
    fallback.map(|(i, line)| {
        let col = utf16_col(line, line.len() - line.trim_start().len());
        (i, col, col + key.encode_utf16().count() as u32)
    })
}

/// Whether `name` looks like a version-catalog entry name (alnum plus the
/// catalog punctuation `.`, `-`, `_`; rejects comments or prose).
fn is_catalog_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')
}

/// Location of a TOML declaration of `key` in a `libs.versions.toml`:
/// either an inline assignment `name = …` (the `[versions]` table style) or
/// a section header `[libraries.<key>]` / `[versions.<key>]`. Scanned
/// linearly; the first match wins.
fn toml_declaration(content: &str, key: &str) -> Option<(usize, u32, u32)> {
    for (i, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            // Section header: [libraries.<key>] or [versions.<key>].
            if let Some(end) = trimmed.find(']') {
                let inner = &trimmed[1..end];
                let segs: Vec<&str> = inner.split('.').collect();
                if segs.len() >= 2
                    && (segs[0] == "libraries" || segs[0] == "versions")
                    && segs[1..].join(".") == key
                {
                    let col = utf16_col(line, line.len() - line.trim_start().len());
                    let span = trimmed[..=end].encode_utf16().count() as u32;
                    return Some((i, col, col + span));
                }
            }
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        // Inline assignment: `name = …` (value may be a string or a table).
        if let Some(eq) = trimmed.find('=') {
            let name = trimmed[..eq].trim().trim_matches('"');
            if name == key && is_catalog_name(name) {
                let col = utf16_col(line, line.len() - line.trim_start().len());
                return Some((i, col, col + name.encode_utf16().count() as u32));
            }
        }
    }
    None
}

/// Locate the definition of the `$catalog.<key>` / `$libs.<key>` reference at
/// `at` in the document `text` (path `doc_path`): searches the catalog files
/// (resolved through `read`) above the document — `catalog.yaml` with YAML
/// `key:` declarations, `libs.versions.toml` with TOML `name = …` / section
/// declarations — and returns the declaring line's location (0-based line,
/// UTF-16 columns). Returns `None` when the cursor is not on a reference, no
/// catalog file exists, or the key is not declared.
pub fn catalog_definition(
    doc_path: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Location> {
    let (prefix, key, _start_col, _end_col) = key_at(text, at)?;
    for candidate in ordered_candidates(doc_path, &prefix) {
        let Some(content) = read(&candidate) else { continue };
        let found = if candidate.ends_with(".toml") {
            toml_declaration(&content, &key)
        } else {
            yaml_declaration(&content, &key)
        };
        if let Some((i, col, end)) = found {
            return Some(Location {
                path: candidate,
                range: Range {
                    start: Position::new(i as u32, col),
                    end: Position::new(i as u32, end),
                },
            });
        }
    }
    None
}

/// Keys *declared* in a catalog file (`catalog.yaml`): any `key:` line with
/// indentation, excluding the top-level section names themselves. These are
/// merged with the referenced keys for completion.
pub fn declared_catalog_keys(catalog_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    for line in catalog_text.lines() {
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else { continue };
        let key = &trimmed[..colon];
        if !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
            && !keys.iter().any(|k: &String| k == key)
        {
            keys.push(key.to_string());
        }
    }
    keys
}

/// Keys *declared* in a `libs.versions.toml` (Gradle-style version catalog):
/// the entry names of the `[libraries]` table, both the inline form
/// (`name = { module = … }`) and the section form (`[libraries.name]`).
/// These feed `$libs.` completion the same way `declared_catalog_keys`
/// feeds `$catalog.`.
pub fn declared_toml_library_keys(toml_text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut in_libraries = false;
    for line in toml_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_libraries = trimmed.starts_with("[libraries]");
            // `[libraries.name]` itself declares an entry.
            if let Some(name) = trimmed
                .trim_start_matches('[')
                .trim_end_matches(']')
                .strip_prefix("libraries.")
            {
                let name = name.trim().trim_matches('"');
                if is_catalog_name(name) && !keys.iter().any(|k: &String| k == name) {
                    keys.push(name.to_string());
                }
            }
            continue;
        }
        if !in_libraries || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(eq) = trimmed.find('=') {
            let name = trimmed[..eq].trim().trim_matches('"');
            if is_catalog_name(name) && !keys.iter().any(|k: &String| k == name) {
                keys.push(name.to_string());
            }
        }
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &[CompletionItem]) -> Vec<String> {
        items.iter().map(|i| i.label.clone()).collect()
    }

    #[test]
    fn key_path_walks_ancestor_indentation() {
        let text = "product:\n  type: kmp/lib\nsettings:\n  compose:\n    resources:\n      packageName: x\n";
        // Above the `packageName` line: settings -> compose -> resources.
        assert_eq!(key_path_at(text, 5), vec!["settings", "compose", "resources"]);
        // Above `compose:`: just settings.
        assert_eq!(key_path_at(text, 3), vec!["settings"]);
        // `dependencies@android:` is a valid key; list items are skipped.
        let deps = "dependencies:\n  - //app: exported\ndependencies@android:\n  - $libs.ktor\n";
        assert_eq!(key_path_at(deps, 3), vec!["dependencies@android"]);
    }

    #[test]
    fn nested_indent_gives_subkeys_by_path() {
        let items = module_yaml_completions("    ", true, &["settings".to_string(), "compose".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"enabled".to_string()));
        assert!(ls.contains(&"resources".to_string()));
        let items = module_yaml_completions(
            "      ",
            true,
            &["settings".to_string(), "compose".to_string(), "resources".to_string()],
        );
        let ls = labels(&items);
        assert!(ls.contains(&"packageName".to_string()));
        assert!(ls.contains(&"exposedAccessors".to_string()));
    }

    #[test]
    fn platforms_list_gives_platform_values() {
        let items = module_yaml_completions(
            "    - ",
            false,
            &["product".to_string(), "platforms".to_string()],
        );
        let ls = labels(&items);
        assert!(ls.contains(&"android".to_string()));
        assert!(ls.contains(&"ios".to_string()));
    }

    #[test]
    fn dependencies_variant_typing_suggests_platforms() {
        let items = module_yaml_completions("  dependencies@a", false, &[]);
        let ls = labels(&items);
        assert_eq!(ls, vec!["dependencies@android".to_string()]);
    }

    #[test]
    fn toml_library_keys_inline_and_section() {
        let toml = "[versions]\nktor = \"3.2.0\"\n\n[libraries]\nktor-client-mock = { module = \"io.ktor:ktor-client-mock\", version.ref = \"ktor\" }\nmy-lib = { module = \"y\" }\n\n[libraries.coil.compose]\nmodule = \"z\"\n";
        let keys = declared_toml_library_keys(toml);
        assert!(keys.contains(&"ktor-client-mock".to_string()));
        assert!(keys.contains(&"my-lib".to_string()));
        assert!(keys.contains(&"coil.compose".to_string()));
        // `[versions]` entries are not libraries.
        assert!(!keys.contains(&"ktor".to_string()));
        // Commented / non-name lines are ignored.
        assert_eq!(keys.len(), 3);
    }

    #[test]
    fn top_level_indent_gives_full_key_table() {
        // 0.14.1 默认口径：Stable 键全量给出（New 键按 Since 过滤，见
        // new_keys_filtered_on_0_14_and_shown_on_0_16）。
        let items = module_yaml_completions("  ", true, &[]);
        let ls = labels(&items);
        for k in all_top_keys() {
            if !schema_data::top_keys(SchemaFile::Module)
                .into_iter()
                .chain(schema_data::top_keys(SchemaFile::Project))
                .any(|e| matches!(e.since, Since::New) && e.name == k)
            {
                assert!(ls.contains(&k.to_string()), "missing top key {k}");
            }
        }
        let new_cnt = all_top_keys()
            .into_iter()
            .filter(|k| {
                schema_data::top_keys(SchemaFile::Module)
                    .into_iter()
                    .chain(schema_data::top_keys(SchemaFile::Project))
                    .any(|e| matches!(e.since, Since::New) && e.name == *k)
            })
            .count();
        assert_eq!(ls.len(), all_top_keys().len() - new_cnt);
    }

    #[test]
    fn under_deps_gives_catalog_refs() {
        let items = module_yaml_completions("  - ", false, &["dependencies".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"$catalog.".to_string()));
        assert!(ls.contains(&"$libs.".to_string()));
    }

    #[test]
    fn typed_catalog_prefix_filters_fixture_keys() {
        let keys = vec!["ktor".to_string(), "mylib".to_string()];
        let items = catalog_completions(&keys, "  - $catalog.k");
        assert_eq!(labels(&items), vec!["$catalog.ktor".to_string()]);
        let items = catalog_completions(&keys, "  - $libs.my");
        assert_eq!(labels(&items), vec!["$libs.mylib".to_string()]);
        // No match -> empty; empty catalog -> silently empty.
        assert!(catalog_completions(&keys, "  - $catalog.zzz").is_empty());
        assert!(catalog_completions(&[], "  - $catalog.k").is_empty());
    }

    #[test]
    fn product_type_values() {
        let items = module_yaml_completions("  type: ", false, &[]);
        // schema 为事实源：13 个 product 类型（含旧硬编码 3 个）。
        let ls = labels(&items);
        assert_eq!(ls.len(), 13, "schema product types: {ls:?}");
        for v in PRODUCT_TYPES {
            assert!(ls.contains(&v.to_string()), "missing {v}");
        }
        assert!(ls.contains(&"android/app".to_string()));
    }

    // ---- Task 5: 深度补全下钻（schema_data 查询） ----

    #[test]
    fn nested_under_deps_gives_schema_subkeys() {
        // `dependencies:` 下换行：schema 子键（version、languageFeatures…），
        // 不再只有硬编码的少数键。
        let items = module_yaml_completions("  ", true, &["dependencies".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"version".to_string()), "deps subkeys: {ls:?}");
        assert!(ls.contains(&"scope".to_string()), "deps subkeys: {ls:?}");
        assert!(ls.contains(&"groupId".to_string()), "deps subkeys: {ls:?}");
        assert!(ls.len() > 2, "schema subkeys must exceed the old hardcoded list: {ls:?}");
        // brief 原例的 languageFeatures 实际在 settings.kotlin 下（schema 口径）。
        let kotlin = module_yaml_completions("    ", true, &["settings".to_string(), "kotlin".to_string()]);
        assert!(
            labels(&kotlin).contains(&"languageFeatures".to_string()),
            "kotlin settings subkeys: {:?}",
            labels(&kotlin)
        );
    }

    #[test]
    fn enum_position_gives_schema_values() {
        // `type: ` 枚举位置：schema 的 13 个 product 类型（超出旧硬编码 3 个）。
        let items = module_yaml_completions("  type: ", false, &["product".to_string()]);
        let ls = labels(&items);
        assert!(ls.contains(&"jvm/app".to_string()));
        assert!(ls.contains(&"android/app".to_string()), "schema enum values: {ls:?}");
        assert!(ls.len() > 3, "schema product types exceed the old 3: {ls:?}");
    }

    #[test]
    fn bool_position_gives_true_false() {
        // 布尔键值位置给 true/false（schema Kind::Bool：settings.compose.enabled，
        // brief 原例；settings.kotlin.debug 同理）。
        let items = module_yaml_completions(
            "  debug: ",
            false,
            &["settings".to_string(), "kotlin".to_string()],
        );
        assert_eq!(labels(&items), vec!["true".to_string(), "false".to_string()]);
        let items = module_yaml_completions(
            "  enabled: ",
            false,
            &["settings".to_string(), "compose".to_string()],
        );
        assert_eq!(labels(&items), vec!["true".to_string(), "false".to_string()]);
        // 非布尔/非枚举键的值位置为空（普通字符串键不猜值）。
        let items = module_yaml_completions(
            "  version: ",
            false,
            &["settings".to_string(), "kotlin".to_string()],
        );
        assert!(items.is_empty());
    }

    #[test]
    fn new_keys_filtered_on_0_14_and_shown_on_0_16() {
        // CLI=0.14.1：0.15+ 新键不进补全列表（deps 下 swiftPackage 等）。
        let stable = module_yaml_completions_with_cli("  ", true, &["dependencies".to_string()], (0, 14, 1));
        let ls = labels(&stable);
        assert!(!ls.contains(&"swiftPackage".to_string()), "0.14.1 must hide New keys: {ls:?}");
        assert!(!ls.contains(&"localSwiftPackage".to_string()), "0.14.1 must hide New keys: {ls:?}");
        // CLI=0.16.0：新键追加到列表尾部且 detail 带 "0.15+" 标记。
        let fresh = module_yaml_completions_with_cli("  ", true, &["dependencies".to_string()], (0, 16, 0));
        let ls = labels(&fresh);
        let stable_pos = ls.iter().position(|k| k == "version").expect("stable key present");
        let new_pos = ls.iter().position(|k| k == "swiftPackage").expect("0.16 shows New keys");
        assert!(new_pos > stable_pos, "New keys append after stable ones: {ls:?}");
        assert!(
            fresh.iter().any(|i| i.label == "swiftPackage" && i.detail.as_deref() == Some("0.15+")),
            "New keys carry the 0.15+ marker"
        );
        // 顶层：mavenPlugins（Since::New）在 0.14.1 不出现，0.16 出现在尾部带标记。
        // all_top_keys 派生自 schema_data（含 New 键），0.14.1 过滤后剩 Stable 数。
        let new_top: Vec<&str> = schema_data::top_keys(SchemaFile::Module)
            .into_iter()
            .filter(|e| matches!(e.since, Since::New))
            .map(|e| e.name)
            .collect();
        // all_top_keys 派生自 schema_data，含全部 New 键（Module+Project）；
        // 补全基础表恒剔除 New，0.16 另行追加 Module New 带标记版本。
        let new_in_all = all_top_keys()
            .into_iter()
            .filter(|k| {
                schema_data::top_keys(SchemaFile::Module)
                    .into_iter()
                    .chain(schema_data::top_keys(SchemaFile::Project))
                    .any(|e| matches!(e.since, Since::New) && e.name == *k)
            })
            .count();
        let top = module_yaml_completions_with_cli("  ", true, &[], (0, 14, 1));
        assert!(!top.iter().any(|i| i.label == "mavenPlugins"), "0.14.1 top list must hide New keys");
        assert_eq!(labels(&top).len(), all_top_keys().len() - new_in_all, "0.14.1 main list unchanged");
        let top16 = module_yaml_completions_with_cli("  ", true, &[], (0, 16, 0));
        // 每个 schema Since::New 顶层键（mavenPlugins、pluginInfo）都以
        // "0.15+" 标记追加，Stable 集不变。
        assert!(!new_top.is_empty(), "schema must define New top keys");
        for name in &new_top {
            assert!(
                top16
                    .iter()
                    .any(|i| i.label == *name && i.detail.as_deref() == Some("0.15+")),
                "0.16 top list must append {name} with marker"
            );
        }
        assert_eq!(labels(&top16).len(), all_top_keys().len() - new_in_all + new_top.len());
    }

    #[test]
    fn definition_finds_catalog_line() {
        let dir = std::env::temp_dir().join(format!("ktc-def-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let catalog = format!("defaults:\n  jvm:\n    ktor: x\ncatalog:\n  ktor: io.ktor:ktor-server-core-jvm:3.2.0\n  mylib: y\n");
        std::fs::write(dir.join("catalog.yaml"), &catalog).unwrap();
        let doc_path = dir.join("app/module.yaml").to_string_lossy().replace('\\', "/");
        let text = "dependencies:\n  - $catalog.ktor\n";
        // Cursor on the key: line 1, somewhere inside `$catalog.ktor`.
        let at = Position::new(1, 10);
        let read = |p: &str| std::fs::read_to_string(p).ok();
        let loc = catalog_definition(&doc_path, text, at, &read).expect("definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/catalog.yaml"));
        assert_eq!(loc.range.start.line, 4);
        assert_eq!(loc.range.start.character, 2);
        assert_eq!(loc.range.end.character, 6);
        // Cursor not on a reference -> None.
        assert!(catalog_definition(&doc_path, "product: jvm/app\n", Position::new(0, 3), &read).is_none());
        // Key absent from catalog -> None.
        let text2 = "dependencies:\n  - $catalog.nope\n";
        assert!(catalog_definition(&doc_path, text2, Position::new(1, 10), &read).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn definition_without_catalog_file_is_none() {
        let read = |_p: &str| -> Option<String> { None };
        let text = "dependencies:\n  - $catalog.ktor\n";
        assert!(catalog_definition("/nowhere/app/module.yaml", text, Position::new(1, 10), &read).is_none());
    }

    #[test]
    fn definition_in_libs_versions_toml_inline_and_section() {
        let dir = std::env::temp_dir().join(format!("ktc-def-toml-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let toml = "[versions]\nktor = \"3.2.0\"\n\n[libraries.ktor]\nmodule = \"io.ktor:ktor-server-core-jvm\"\n\n[libraries.mylib]\nmodule = \"y\"\n";
        std::fs::write(dir.join("libs.versions.toml"), &toml).unwrap();
        let doc_path = dir.join("app/module.yaml").to_string_lossy().replace('\\', "/");
        let read = |p: &str| std::fs::read_to_string(p).ok();
        // Inline form: `$libs.ktor` resolves to the `[versions]` entry.
        let text = "dependencies:\n  - $libs.ktor\n";
        let loc = catalog_definition(&doc_path, text, Position::new(1, 12), &read).expect("inline definition found");
        assert!(loc.path.replace('\\', "/").ends_with("/libs.versions.toml"));
        assert_eq!(loc.range.start.line, 1);
        assert_eq!(loc.range.start.character, 0, "toml entries are unindented");
        assert_eq!(loc.range.end.character, 4, "span covers `ktor`");
        // Section form: `$libs.mylib` resolves to the `[libraries.mylib]` header.
        let text2 = "dependencies:\n  - $libs.mylib\n";
        let loc = catalog_definition(&doc_path, text2, Position::new(1, 14), &read).expect("section definition found");
        assert_eq!(loc.range.start.line, 6);
        assert_eq!(loc.range.start.character, 0);
        assert_eq!(loc.range.end.character, 17, "span covers `[libraries.mylib]`");
        // Key absent from the catalog -> None.
        let text3 = "dependencies:\n  - $libs.nope\n";
        assert!(catalog_definition(&doc_path, text3, Position::new(1, 12), &read).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
