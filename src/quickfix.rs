//! quick-fix provider（Task 7）：官方 ANALYSIS.md C 节裁定的最小可行子集。
//!
//! SDK trait 签名核实（providers.rs，openidea-plugin rev 07f28f1）：
//! ```text
//! fn code_actions(&mut self, _doc: &Document, _selection: Range) -> Vec<CodeAction>
//! ```
//! `CodeAction { title, kind: Option<String>, preferred: bool,
//! edits: Vec<(String /*absolute path*/, Vec<TextEdit>)>, data: Option<String> }`，
//! `TextEdit { range: Range, text: String }`（UTF-16 列）。编辑随动作直接给出，
//! 无需 `data`/resolve_code_action 延迟解析。
//!
//! 两个 quick-fix：
//! ① unknown-key → 编辑距离 ≤2 的最近 schema 键 rename（>2 不猜，不给动作）；
//! ② module.yaml 缺 product（诊断码 missing-product）→ 第 0 行前插入
//!    `product: jvm/lib`。

use openidea_plugin::providers::CodeAction;
use openidea_plugin::{Position, Range, TextEdit};
use crate::schema_data::{self, SchemaFile};

/// 编辑距离阈值：>2 的拼写差异不猜。
const MAX_EDIT_DISTANCE: usize = 2;

fn file_kind(path: &str) -> Option<SchemaFile> {
    let file = path.rsplit(['/', '\\']).next().unwrap_or("");
    match file {
        "module.yaml" => Some(SchemaFile::Module),
        "project.yaml" => Some(SchemaFile::Project),
        _ => None,
    }
}

/// Levenshtein 编辑距离（小键表、短键名，O(mn) 足够）。
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

/// 与 diagnostics_check::top_key 同语义：一个顶层 `key:` 行的键。
fn top_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    if line.starts_with(' ') || line.starts_with('\t') {
        return None; // indented: not top-level
    }
    let end = trimmed.find(':')?;
    let key = trimmed[..end].trim_end();
    if key.is_empty() { None } else { Some(key) }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// quick-fix 主入口（与 `Providers::code_actions` 一一对应）。
pub fn code_actions_for(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let Some(file) = file_kind(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();

    // ① unknown-key → 最近 schema 键 rename（仅当选区覆盖该行）。
    let known: Vec<String> = schema_data::top_keys(file)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        let Some(key) = top_key(line) else { continue };
        if known.iter().any(|k| k == key) {
            continue;
        }
        let best = known
            .iter()
            .filter_map(|k| {
                let d = edit_distance(key, k);
                (d <= MAX_EDIT_DISTANCE).then_some((d, k))
            })
            .min_by_key(|(d, _)| *d);
        if let Some((_, target)) = best {
            out.push(CodeAction {
                title: format!("Rename to '{target}'"),
                kind: Some("quickfix".into()),
                preferred: true,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, 0),
                            end: Position::new(idx, utf16_len(key)),
                        },
                        text: target.clone(),
                    }],
                )],
                data: None,
            });
        }
    }

    // ② module.yaml 缺 product → 第 0 行前插入（missing-product 诊断的修复）。
    if matches!(file, SchemaFile::Module) && !text.lines().any(|l| top_key(l) == Some("product")) {
        out.push(CodeAction {
            title: "Insert 'product: jvm/lib'".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(0, 0),
                        end: Position::new(0, 0),
                    },
                    text: "product: jvm/lib\n".into(),
                }],
            )],
            data: None,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sel(line: u32) -> Range {
        Range { start: Position::new(line, 0), end: Position::new(line, 10) }
    }

    const PATH: &str = "/p/module.yaml";

    #[test]
    fn unknown_key_suggests_nearest_key() {
        let text = "productt:\n  type: jvm/app\n";
        let actions = code_actions_for(PATH, text, sel(0));
        // rename 修复 + missing-product 插入修复（该文本也缺 product）。
        assert_eq!(actions.len(), 2);
        let rename = actions.iter().find(|a| a.title == "Rename to 'product'").unwrap();
        let edits = &rename.edits[0].1;
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].range, Range { start: Position::new(0, 0), end: Position::new(0, 8) });
        assert_eq!(edits[0].text, "product");
        assert_eq!(actions[0].edits[0].0, PATH);
    }

    #[test]
    fn edit_distance_over_two_gives_no_guess() {
        let text = "zzzzzzzzz:\n  x: 1\nproduct: jvm/lib\n";
        assert!(code_actions_for(PATH, text, sel(0)).is_empty());
    }

    #[test]
    fn missing_product_inserts_fix_with_exact_range() {
        let text = "dependencies:\n  - $catalog.stdlib\n";
        let actions = code_actions_for(PATH, text, sel(0));
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].title, "Insert 'product: jvm/lib'");
        let edit = &actions[0].edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.range.end, Position::new(0, 0));
        assert_eq!(edit.text, "product: jvm/lib\n");
    }

    #[test]
    fn valid_module_yaml_has_no_actions() {
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n";
        assert!(code_actions_for(PATH, text, sel(0)).is_empty());
    }

    #[test]
    fn non_config_file_has_no_actions() {
        assert!(code_actions_for("/p/Main.kt", "productt:\n", sel(0)).is_empty());
    }
}
