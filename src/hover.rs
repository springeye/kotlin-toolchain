//! Task 6: hover 提示（module.yaml 键的 KDoc 悬浮）。
//!
//! 光标落在配置键名上时沿 `completion::key_path_at` 求父路径，再用
//! `schema_data::find` 取 Entry，渲染为 Markdown：
//!
//! ```text
//! ### `键名`
//!
//! <KDoc 文档>
//!
//! Allowed values: `a`, `b`   ← 仅 Enum 键
//!
//! *since 0.15+*              ← 仅 Since::New 键
//! ```
//!
//! 光标不在键名上（值中间 / 空行 / 注释 / 列表项 / 未知键）返回 None，
//! 不弹空卡片（Review Focus 4）。

use crate::schema_data::{self, Kind, Since};
use openidea_plugin::hover::Hover;
use openidea_plugin::{Position, Range};

/// UTF-16 column of the `n`-th char boundary in `s` (clamped to the end).
fn utf16_col(s: &str, byte_idx: usize) -> u32 {
    let idx = s.floor_char_boundary(byte_idx.min(s.len()));
    s[..idx].encode_utf16().count() as u32
}

/// Byte offset on `line` of the UTF-16 column `character` (clamped).
fn byte_at(line: &str, character: u32) -> usize {
    let mut u16_off = 0u32;
    let mut byte_off = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    byte_off
}

/// The mapping key under the cursor on its own line, with the key's UTF-16
/// column span. A key is the trimmed token before the first `:`; the cursor
/// must sit inside (or at either edge of) the key token. Comments, list
/// items and value-only lines yield None — hovering must never pop an empty
/// card (Review Focus 4).
pub(crate) fn key_at(text: &str, at: Position) -> Option<(String, u32, u32)> {
    let line = text.lines().nth(at.line as usize)?;
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let colon = trimmed.find(':')?;
    let key = &trimmed[..colon];
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
    {
        return None;
    }
    let indent = line.len() - trimmed.len();
    let start_col = utf16_col(line, indent);
    let end_col = utf16_col(line, indent + key.len());
    let col = byte_at(line, at.character);
    let key_bytes = indent..indent + key.len();
    if !key_bytes.contains(&col) && col != indent + key.len() {
        return None;
    }
    Some((key.to_string(), start_col, end_col))
}

/// Render an Entry as the hover markdown (brief format: `### \`键名\`` +
/// KDoc + enum value list + `*since 0.15+*` for New keys).
pub(crate) fn hover_markdown(key: &str, entry: &schema_data::Entry) -> String {
    let mut out = format!("### `{key}`\n");
    if !entry.doc.is_empty() {
        out.push('\n');
        out.push_str(entry.doc);
        out.push('\n');
    }
    if let Kind::Enum(values) = &entry.kind {
        out.push_str("\nAllowed values: ");
        out.push_str(
            &values
                .iter()
                .map(|v| format!("`{v}`"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if matches!(entry.since, Since::New) {
        out.push_str("\n*since 0.15+*\n");
    }
    out
}

/// Hover lookup shared by the provider and tests: locate the key under the
/// cursor, walk its parent path (`key_path_at` excludes the cursor line), and
/// resolve it in the generated module schema. Unknown keys and keys with no
/// schema entry return None.
pub(crate) fn hover_at(text: &str, at: Position) -> Option<Hover> {
    let (key, start_col, end_col) = key_at(text, at)?;
    let parent = crate::completion::key_path_at(text, at.line as usize);
    let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
    let entry = schema_data::find(&refs, &key)?;
    let range = Range {
        start: Position {
            line: at.line,
            character: start_col,
        },
        end: Position {
            line: at.line,
            character: end_col,
        },
    };
    Some(Hover::new(hover_markdown(&key, &entry)).range(range))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "product:\n  type: lib\n\n# comment\n";

    #[test]
    fn hover_on_known_key_returns_kdoc_markdown() {
        // Top-level `product:` carries a non-empty KDoc in the schema.
        let hover = hover_at(DOC, Position::new(0, 3)).expect("product key must hover");
        assert!(
            hover.markdown.contains("### `product`"),
            "{}",
            hover.markdown
        );
        assert!(!extract_doc_paragraph(&hover.markdown).is_empty());
        // The hover names the key's own range on line 0 (cols 0..7).
        let range = hover.range.expect("range");
        assert_eq!(
            range.start,
            Position {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            range.end,
            Position {
                line: 0,
                character: 7
            }
        );
    }

    /// The doc body between the heading and any trailer lines.
    fn extract_doc_paragraph(markdown: &str) -> &str {
        markdown
            .strip_prefix("### `product`\n")
            .unwrap_or(markdown)
            .trim()
    }

    #[test]
    fn hover_off_key_returns_none() {
        // Cursor inside the value string.
        assert!(hover_at(DOC, Position::new(1, 9)).is_none(), "inside value");
        // Empty line.
        assert!(hover_at(DOC, Position::new(2, 0)).is_none(), "empty line");
        // Comment line.
        assert!(hover_at(DOC, Position::new(3, 4)).is_none(), "comment");
    }

    #[test]
    fn hover_on_enum_key_appends_allowed_values() {
        let text = "settings:\n  kotlin:\n    explicitApi: keep\n";
        let hover = hover_at(text, Position::new(2, 6)).expect("explicitApi key");
        assert!(
            hover.markdown.contains("### `explicitApi`"),
            "{}",
            hover.markdown
        );
        assert!(
            hover.markdown.contains("Allowed values:"),
            "enum key must list values: {}",
            hover.markdown
        );
        // Range covers the key token on line 2 (4 spaces indent + key len 10).
        let range = hover.range.expect("range");
        assert_eq!(range.start.character, 4);
        assert_eq!(range.end.character, 15);
    }

    #[test]
    fn hover_on_unknown_key_returns_none() {
        let text = "no_such_key: 1\n";
        assert!(hover_at(text, Position::new(0, 2)).is_none(), "unknown key");
    }

    #[test]
    fn hover_empty_doc_entry_still_shows_heading() {
        // `description` has an empty doc in the schema; the hover
        // must still name the key rather than popping an empty card.
        let text = "description: x\n";
        let hover = hover_at(text, Position::new(0, 3)).expect("description key");
        assert!(
            hover.markdown.starts_with("### `description`\n"),
            "{}",
            hover.markdown
        );
        assert!(
            !hover.markdown.contains("Allowed values"),
            "{}",
            hover.markdown
        );
    }
}
