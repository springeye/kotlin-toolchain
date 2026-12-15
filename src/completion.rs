//! YAML completion + `$catalog` / `$libs` navigation for Kotlin Toolchain
//! `module.yaml` / `project.yaml`.
//!
//! Key tables are anchored to CLI 0.14.1 (f53674b, 2026-11-20): verified on
//! this machine via `kotlin init --from-template=jvm-cli` output (top-level
//! `product`) and the project fixtures generated against the same template.

use openidea_plugin::providers::{CompletionItem, CompletionKind};
use openidea_plugin::{Location, Position, Range};

/// Top-level keys of module.yaml / project.yaml (0.14.1). A single table is
/// used for both files: unknown keys are simply never suggested.
const TOP_KEYS: [&str; 9] = [
    "product",
    "dependencies",     // dependencies section
    "settings",     // settings section
    "repositories",
    "aliases",
    "apply",
    "layout",
    "name",
    "modules",
];

/// Values accepted by `product.type` (0.14.1).
const PRODUCT_TYPES: [&str; 3] = ["jvm/app", "jvm/lib", "kmp/lib"];

/// Second-level keys under the `settings` section (0.14.1 fixture shape).
const SETTINGS_SUBKEYS: [&str; 4] = ["jvm", "android", "ios", "compose"];

/// Keys under `settings.compose` (0.14.1).
const COMPOSE_SUBKEYS: [&str; 1] = ["enabled"];

/// Second-level keys of a map-shaped `product` block.
const PRODUCT_SUBKEYS: [&str; 2] = ["type", "platforms"];

/// The two reference prefixes understood inside dependency lists.
pub const REF_PREFIXES: [&str; 2] = ["$catalog.", "$libs."];

fn item(label: &str, kind: CompletionKind, detail: Option<&str>) -> CompletionItem {
    let mut it = CompletionItem::new(label, kind);
    it.detail = detail.map(str::to_string);
    it
}

/// Completions for the current line of a module.yaml / project.yaml.
///
/// `line_prefix` is the text typed so far on the cursor line (from the line
/// start up to the caret); `at_line_start` is true when nothing but optional
/// indentation has been typed. The level is decided from the line prefix:
/// indentation only -> top-level keys; a `- ` list item -> `$catalog.` /
/// `$libs.` reference items; `type` -> product types; a parent key with a
/// colon -> its second-level keys.
pub fn module_yaml_completions(line_prefix: &str, at_line_start: bool) -> Vec<CompletionItem> {
    let t = line_prefix.trim_start();
    if at_line_start || t.is_empty() {
        return TOP_KEYS.iter().map(|k| item(k, CompletionKind::Property, None)).collect();
    }
    if t.starts_with('-') {
        return REF_PREFIXES
            .iter()
            .map(|p| item(p, CompletionKind::Constant, Some("catalog reference")))
            .collect();
    }
    if t.starts_with("type") {
        return PRODUCT_TYPES.iter().map(|k| item(k, CompletionKind::Value, Some("product type"))).collect();
    }
    let sett = "settings";
    if t.starts_with(sett) {
        let rest = t[sett.len()..].trim_start_matches(':').trim_start_matches('.');
        let subkeys: &[&str] = if rest.starts_with("compose") && rest != "compose" { &COMPOSE_SUBKEYS } else { &SETTINGS_SUBKEYS };
        return subkeys.iter().map(|k| item(k, CompletionKind::Field, None)).collect();
    }
    if t.starts_with("product") {
        let rest = t["product".len()..].trim_start_matches(':').trim_start_matches('{').trim_start();
        if rest.is_empty() {
            return PRODUCT_SUBKEYS.iter().map(|k| item(k, CompletionKind::Field, None)).collect();
        }
        if rest.starts_with("type") {
            return PRODUCT_TYPES.iter().map(|k| item(k, CompletionKind::Value, Some("product type"))).collect();
        }
        return Vec::new();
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

/// The catalog key referenced at `at` (if the cursor sits inside a
/// `$catalog.key` / `$libs.key` occurrence on its line).
fn key_at(text: &str, at: Position) -> Option<(String, u32, u32)> {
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
                return Some((key, col, end_col));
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

/// Locate the definition of the `$catalog.<key>` / `$libs.<key>` reference at
/// `at` in the document `text` (path `doc_path`): searches the catalog files
/// (resolved through `read`) above the document for a line declaring
/// `<key>:` and returns its location (0-based line, UTF-16 columns). Returns
/// `None` when the cursor is not on a reference, the catalog file is missing,
/// or the key is not declared.
pub fn catalog_definition(
    doc_path: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Location> {
    let (key, _start_col, _end_col) = key_at(text, at)?;
    for candidate in catalog_candidates(doc_path) {
        let Some(content) = read(&candidate) else { continue };
        // Prefer a declaration inside the top-level `catalog:` section over
        // same-named keys elsewhere (e.g. under `defaults:`).
        let catalog_section_at = content
            .lines()
            .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace));
        let mut fallback: Option<(usize, &str)> = None;
        for (i, line) in content.lines().enumerate() {
            let trimmed = line.trim_start();
            if let Some(rest) = trimmed.strip_prefix(&key) {
                if rest.starts_with(':') {
                    let in_catalog_section =
                        catalog_section_at.map(|s| i > s).unwrap_or(false);
                    if in_catalog_section {
                        let col = utf16_col(line, line.len() - trimmed.len());
                        return Some(Location {
                            path: candidate.clone(),
                            range: Range {
                                start: Position::new(i as u32, col),
                                end: Position::new(
                                    i as u32,
                                    col + key.encode_utf16().count() as u32,
                                ),
                            },
                        });
                    }
                    if fallback.is_none() {
                        fallback = Some((i, line));
                    }
                }
            }
        }
        if let Some((i, line)) = fallback {
            let col = utf16_col(line, line.len() - line.trim_start().len());
            return Some(Location {
                path: candidate,
                range: Range {
                    start: Position::new(i as u32, col),
                    end: Position::new(i as u32, col + key.encode_utf16().count() as u32),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(items: &[CompletionItem]) -> Vec<String> {
        items.iter().map(|i| i.label.clone()).collect()
    }

    #[test]
    fn top_level_indent_gives_full_key_table() {
        let items = module_yaml_completions("  ", true);
        let ls = labels(&items);
        for k in TOP_KEYS {
            assert!(ls.contains(&k.to_string()), "missing top key {k}");
        }
        assert_eq!(ls.len(), TOP_KEYS.len());
    }

    #[test]
    fn under_deps_gives_catalog_refs() {
        let items = module_yaml_completions("  - ", false);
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
        let items = module_yaml_completions("  type: ", false);
        assert_eq!(labels(&items), PRODUCT_TYPES.iter().map(|s| s.to_string()).collect::<Vec<_>>());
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
}
