//! Minimal Kotlin tokenizer for the `semantic-tokens` provider (Task 12).
//!
//! Regex-grade only: keywords, `fun`/`class`/`interface`/`object` names,
//! `@` annotations, strings, char literals, numbers and comments. String
//! templates (`${...}`) are deliberately not decomposed — the whole string
//! stays one `string` token. Everything is 0-based lines with UTF-16 code
//! unit columns (the host's LSP convention, same as `model::Span`).
//!
//! Budget: files over `MAX_LINES` lines are skipped (empty result) instead
//! of risking the 50 ms soft / 500 ms hard edit-path budget
//! (semantic.wit:28-30).

use openidea_plugin::semantic_tokens::{SemanticToken, TokenKind, TokenModifier};
use openidea_plugin::{Position, Range};

/// Files longer than this are left to the host's tree-sitter grammar.
pub const MAX_LINES: usize = 2000;

/// Hard keywords plus soft keywords commonly used as keywords in Kotlin
/// sources. `fun`/`class`/`interface`/`object` are also listed here (they get
/// their keyword token before their name is picked up).
const KEYWORDS: [&str; 55] = [
    "package", "import", "class", "interface", "fun", "object", "val", "var",
    "typealias", "constructor", "companion", "init", "if", "else", "when",
    "for", "while", "do", "return", "break", "continue", "throw", "try",
    "catch", "finally", "is", "!is", "in", "!in", "as", "as?", "this", "super",
    "null", "true", "false", "abstract", "actual", "annotation", "const",
    "crossinline", "data", "enum", "expect", "external", "final", "infix",
    "inline", "inner", "internal", "lateinit", "noinline", "open", "operator",
    "override",
];

/// Tokenize whole Kotlin text. An empty result for oversized files is the
/// documented degradation: the host falls back to its tree-sitter grammar.
pub fn tokenize(text: &str) -> Vec<SemanticToken> {
    if text.lines().count() > MAX_LINES {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut in_block_comment = false;
    for (line_idx, line) in text.lines().enumerate() {
        let tokens = tokenize_line(line, line_idx as u32, &mut in_block_comment);
        out.extend(tokens);
    }
    out
}

/// One identifier (or keyword) token: byte and UTF-16 span are tracked
/// together so non-ASCII neighbors cannot shift the reported columns.
struct Word {
    start_u16: u32,
    end_u16: u32,
    text: String,
}

/// Tokenize one line. `in_block_comment` carries `/* */` state to the next
/// line; a line comment runs to end of line.
fn tokenize_line(line: &str, line_idx: u32, in_block_comment: &mut bool) -> Vec<SemanticToken> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut i = 0usize;
    let u16_at = |i: usize| -> u32 {
        chars[..i].iter().map(|(_, c)| c.len_utf16() as u32).sum()
    };
    let push = |start_i: usize, end_i: usize, kind: TokenKind, mods: &[TokenModifier]| {
        let start = u16_at(start_i);
        let end = if end_i >= chars.len() {
            chars.iter().map(|(_, c)| c.len_utf16() as u32).sum::<u32>()
        } else {
            u16_at(end_i)
        };
        let mut t = SemanticToken::new(
            Range {
                start: Position::new(line_idx, start),
                end: Position::new(line_idx, end),
            },
            kind,
        );
        for m in mods {
            t = t.modifier(*m);
        }
        t
    };

    if *in_block_comment {
        // Scan for the closing `*/`; the whole line stays a comment until then.
        let close = line.find("*/");
        let end = close.map(|c| c + 2).unwrap_or(line.len());
        out.push(push(0, chars.len().min(byte_index(&chars, end)), TokenKind::Comment, &[]));
        *in_block_comment = close.is_none();
        if close.is_none() {
            return out;
        }
        i = byte_index(&chars, end);
    }

    while i < chars.len() {
        let (_byte, c) = chars[i];
        // Whitespace.
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Line comment: to end of line.
        if c == '/' && chars.get(i + 1).map(|(_, c2)| *c2) == Some('/') {
            out.push(push(i, chars.len(), TokenKind::Comment, &[]));
            return out;
        }
        // Block comment (may nest; track depth within the line only —
        // Kotlin allows nesting but a single flag over the file is enough
        // for the common non-nested case).
        if c == '/' && chars.get(i + 1).map(|(_, c2)| *c2) == Some('*') {
            let mut depth = 1usize;
            let mut j = i + 2;
            while j < chars.len() {
                let (_, c1) = chars[j];
                let (_, c2) = chars.get(j + 1).copied().unwrap_or((0, '\0'));
                if c1 == '/' && c2 == '*' {
                    depth += 1;
                    j += 2;
                } else if c1 == '*' && c2 == '/' {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            if depth > 0 {
                *in_block_comment = true;
            }
            out.push(push(i, chars.len().min(j), TokenKind::Comment, &[]));
            i = j;
            continue;
        }
        // String literal (single-line; triple quotes degrade to the same scan).
        if c == '"' {
            let mut j = i + 1;
            let mut closed = false;
            while j < chars.len() {
                let (_, cj) = chars[j];
                if cj == '\\' {
                    j += 2;
                    continue;
                }
                if cj == '"' {
                    closed = true;
                    break;
                }
                j += 1;
            }
            let end = if closed { j + 1 } else { chars.len() };
            out.push(push(i, end, TokenKind::String, &[]));
            i = end;
            continue;
        }
        // Char literal.
        if c == '\'' {
            let mut j = i + 1;
            let mut closed = false;
            while j < chars.len() {
                let (_, cj) = chars[j];
                if cj == '\\' {
                    j += 2;
                    continue;
                }
                if cj == '\'' {
                    closed = true;
                    break;
                }
                j += 1;
            }
            let end = if closed { j + 1 } else { chars.len() };
            out.push(push(i, end, TokenKind::String, &[]));
            i = end;
            continue;
        }
        // Annotation: `@Name` (and the `@Name:class` use-site variant keeps
        // just the `@Name` head).
        if c == '@' && chars.get(i + 1).map(|(_, c2)| c2.is_alphabetic() || *c2 == '_') == Some(true) {
            let mut j = i + 1;
            while j < chars.len() {
                let (_, cj) = chars[j];
                if cj.is_alphanumeric() || cj == '_' {
                    j += 1;
                } else {
                    break;
                }
            }
            out.push(push(i, j, TokenKind::Decorator, &[]));
            i = j;
            continue;
        }
        // Number.
        if c.is_ascii_digit() {
            let mut j = i + 1;
            while j < chars.len() {
                let (_, cj) = chars[j];
                if cj.is_alphanumeric() || cj == '.' || cj == '_' {
                    j += 1;
                } else {
                    break;
                }
            }
            out.push(push(i, j, TokenKind::Number, &[]));
            i = j;
            continue;
        }
        // Identifier / keyword.
        if c.is_alphabetic() || c == '_' || c == '`' {
            let backtick = c == '`';
            let mut j = if backtick { i + 1 } else { i };
            while j < chars.len() {
                let (_, cj) = chars[j];
                if backtick {
                    if cj == '`' {
                        break;
                    }
                } else if cj.is_alphanumeric() || cj == '_' {
                } else {
                    break;
                }
                j += 1;
            }
            let end_j = if backtick && j < chars.len() { j + 1 } else { j };
            let word = Word {
                start_u16: 0,
                end_u16: 0,
                text: chars[if backtick { i + 1 } else { i }..j.min(chars.len())]
                    .iter()
                    .map(|(_, c)| c)
                    .collect(),
            };
            let _ = (word.start_u16, word.end_u16);
            if KEYWORDS.contains(&word.text.as_str()) {
                out.push(push(i, end_j, TokenKind::Keyword, &[]));
                // `fun <name>` → function declaration name.
                if word.text == "fun"
                    && let Some(next) = next_word(&chars, end_j)
                {
                    out.push(push(next.0, next.1, TokenKind::Function, &[TokenModifier::Declaration]));
                    i = next.1;
                    continue;
                }
                // `class`/`interface`/`object`/`enum class <name>` → type name.
                if ["class", "interface", "object"].contains(&word.text.as_str())
                    && let Some(next) = next_word(&chars, end_j)
                {
                    let kind = if word.text == "interface" { TokenKind::Interface } else { TokenKind::Class };
                    out.push(push(next.0, next.1, kind, &[TokenModifier::Declaration]));
                    i = next.1;
                    continue;
                }
            }
            i = end_j;
            continue;
        }
        i += 1;
    }
    out
}

/// Byte offset inside `chars` that holds byte offset `byte` (or the closest
/// following char index).
fn byte_index(chars: &[(usize, char)], byte: usize) -> usize {
    chars.iter().position(|(b, _)| *b >= byte).unwrap_or(chars.len())
}

/// The next identifier-ish word after `from`, skipping whitespace, colon
/// (type annotation on properties) and backtick handling is left to the
/// caller; only plain identifiers matter for declaration names.
fn next_word(chars: &[(usize, char)], from: usize) -> Option<(usize, usize)> {
    let mut j = from;
    while j < chars.len() && chars[j].1.is_whitespace() {
        j += 1;
    }
    let start = j;
    if start >= chars.len() || !(chars[start].1.is_alphabetic() || chars[start].1 == '_') {
        return None;
    }
    while j < chars.len() && (chars[j].1.is_alphanumeric() || chars[j].1 == '_') {
        j += 1;
    }
    Some((start, j))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::Position;

    fn kinds(text: &str) -> Vec<(TokenKind, String)> {
        tokenize(text)
            .into_iter()
            .map(|t| {
                let s: String = text
                    .lines()
                    .nth(t.range.start.line as usize)
                    .unwrap()
                    .chars()
                    .skip(t.range.start.character as usize)
                    .take((t.range.end.character - t.range.start.character) as usize)
                    .collect();
                (t.kind, s)
            })
            .collect()
    }

    #[allow(dead_code)] // 测试辅助，当前用例未触达，保留供后续断言
    fn at(line: u32, start: u32, end: u32) -> (u32, u32, u32) {
        (line, start, end)
    }

    #[allow(dead_code)]
    fn spans(text: &str) -> Vec<(u32, u32, u32)> {
        tokenize(text).into_iter().map(|t| (t.range.start.line, t.range.start.character, t.range.end.character)).collect()
    }

    #[test]
    fn keywords_fun_and_class_names_are_tokenized() {
        let text = "fun main() {}\nclass Foo {}\n";
        let k = kinds(text);
        assert!(k.contains(&(TokenKind::Keyword, "fun".into())));
        assert!(k.contains(&(TokenKind::Function, "main".into())));
        assert!(k.contains(&(TokenKind::Keyword, "class".into())));
        assert!(k.contains(&(TokenKind::Class, "Foo".into())));
    }

    #[test]
    fn interface_and_object_names() {
        let k = kinds("interface Runner {}\nobject Cache\nval x = 1");
        assert!(k.contains(&(TokenKind::Interface, "Runner".into())));
        assert!(k.contains(&(TokenKind::Class, "Cache".into())));
        assert!(k.contains(&(TokenKind::Keyword, "val".into())));
    }

    #[test]
    fn annotations_strings_numbers_comments() {
        let k = kinds("@Test\nval s = \"hi @notdecor\"\nval n = 42 // note\n");
        assert!(k.contains(&(TokenKind::Decorator, "@Test".into())));
        assert!(k.contains(&(TokenKind::String, "\"hi @notdecor\"".into())));
        assert!(k.contains(&(TokenKind::Number, "42".into())));
        assert!(k.contains(&(TokenKind::Comment, "// note".into())));
        // The `@notdecor` inside the string must not be a decorator.
        assert!(!k.iter().any(|(kind, s)| *kind == TokenKind::Decorator && s.contains("notdecor")));
    }

    #[test]
    fn block_comment_spans_lines() {
        let t = tokenize("/* start\nstill comment\n*/ fun after()\n");
        assert!(t.iter().any(|t| t.kind == TokenKind::Comment && t.range.start.line == 0));
        assert!(t.iter().any(|t| t.kind == TokenKind::Comment && t.range.start.line == 1));
        // `fun` and `after` on the closing line are code again.
        assert!(t.iter().any(|t| t.kind == TokenKind::Keyword && t.range.start.line == 2));
        assert!(t.iter().any(|t| t.kind == TokenKind::Function && t.range.start.line == 2));
    }

    #[test]
    fn utf16_columns_with_non_ascii() {
        // CJK chars are 1 UTF-16 unit each; a surrogate-pair emoji is 2.
        let text = "// 注释\n🎉 val x = 1\n";
        let tokens = tokenize(text);
        // The comment: `// ` (3) + `注释` (2×1 UTF-16) → columns 0..5? No: `// ` is 3, 注=1, 释=1 → end 5.
        assert_eq!(tokens[0].kind, TokenKind::Comment);
        assert_eq!(tokens[0].range.start, Position::new(0, 0));
        assert_eq!(tokens[0].range.end, Position::new(0, 5));
        // Line 1: "🎉 " is 3 UTF-16 units (emoji=2 + space=1) → `val` at 3..6,
        // `x` at 7..8. `x` is not a keyword and gets no token; find val.
        let val = tokens.iter().find(|t| t.kind == TokenKind::Keyword && t.range.start.line == 1).unwrap();
        assert_eq!(val.range.start, Position::new(1, 3));
        assert_eq!(val.range.end, Position::new(1, 6));
    }

    #[test]
    fn declaration_positions_are_exact() {
        let text = "  fun  doIt() = 1\n";
        let tokens = tokenize(text);
        let f = tokens.iter().find(|t| t.kind == TokenKind::Function).unwrap();
        assert_eq!(f.range.start, Position::new(0, 7));
        assert_eq!(f.range.end, Position::new(0, 11));
    }

    #[test]
    fn empty_text_yields_no_tokens() {
        assert!(tokenize("").is_empty());
    }

    #[test]
    fn oversized_files_are_skipped() {
        let big = "val x = 1\n".repeat(MAX_LINES + 1);
        assert!(tokenize(&big).is_empty());
        let ok = "val x = 1\n".repeat(MAX_LINES);
        assert!(!tokenize(&ok).is_empty());
    }

    #[test]
    fn char_literals_and_escaped_quotes() {
        let k = kinds("val c = 'x'\nval s = \"a\\\"b\"\n");
        assert!(k.contains(&(TokenKind::String, "'x'".into())));
        assert!(k.contains(&(TokenKind::String, "\"a\\\"b\"".into())));
    }
}
