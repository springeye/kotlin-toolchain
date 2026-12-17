//! rename-provider（Task 6 / P3④）：`$catalog.<key>` 的跨文件重命名。
//!
//! SDK trait 签名核实（sdk/rust/openidea-plugin/src/providers.rs:249，rev 07f28f1）：
//! ```text
//! pub trait RenameProvider {
//!     fn prepare_rename(&mut self, _doc: &Document, _at: Position) -> Option<PrepareRename> { None }
//!     fn rename(&mut self, _doc: &Document, _at: Position, _new_name: &str)
//!         -> Result<Vec<(String, Vec<TextEdit>)>, crate::Error>;
//! }
//! pub struct PrepareRename { pub range: Range, pub placeholder: Option<String> }
//! ```
//! `Document` 为 `providers::Document { path, language, version, text }`；
//! `Position`/`Range` 列为 0-based UTF-16 码元。
//!
//! 裁定（本任务，覆盖 brief 的 T5 表述）：引用收集不调用 Task 5 的
//! `catalog_key_refs`（并行实现中），而是抽象为 [`CatalogRefSource`] trait，
//! 本文件 [`CatalogRename`] 泛化于任何引用源；测试用假源钉住逻辑，
//! Task 7 集成时把真源（catalogrefs 索引 / `catalog_key_refs`）接上。
//!
//! 行为：
//! - `prepare_rename` 仅当光标落在 `$catalog.<key>` 的 key 段（含两端）才
//!   Some：range = key 段，placeholder = key 名。`$catalog.` 前缀本身
//!   不可改（改了就不是 catalog 引用）。
//! - `rename` 以光标处 key 查引用源，逐条产出替换 key 段的
//!   [`TextEdit`]，按文件分组；当前文档内光标所在引用显式并入（防索引滞后
//!   漏掉本文件），去重保序。

use openidea_plugin::providers::{Document, PrepareRename, RenameProvider};
use openidea_plugin::{Error, Position, Range, TextEdit};

/// catalog 引用源抽象：给定 key，返回全部引用位置。
///
/// 三元组为 `(绝对路径, 0-based 行, key 段起点的 UTF-16 列)`；
/// key 段长度由调用方以 key 名 UTF-16 长度推得。
/// Task 7 对接：实现体内部调用 catalogrefs 索引或 `catalog_key_refs`。
pub trait CatalogRefSource {
    fn refs(&self, key: &str) -> Vec<(String, u32, u32)>;
}

/// 通用 catalog rename provider，泛化于任何 [`CatalogRefSource`]。
pub struct CatalogRename<S: CatalogRefSource> {
    /// 引用源（Task 7 注入真源）。
    pub refs: S,
}

/// `$catalog.` 前缀（含末尾 `.`）。
const PREFIX: &str = "$catalog.";

/// key 名允许的字符：catalog 键可含点（如 `ktor.client`），与
/// catalogrefs::is_key_char 同义。P10-W2D：此前排除 `.` 导致含点键在
/// rename 时被截断（`ktor.client` 只认到 `ktor`），与引用扫描不一致——
/// 官方 AmperMapKeyRenameProcessor 按 key 整体处理，这里对齐。
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'
}

fn utf16_len(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}

/// 在一行文本中定位包含 UTF-16 列 `col` 的 `$catalog.<key>` 的 key 段。
/// 返回 `(key_start, key_end, key)`（半开 UTF-16 区间，含两端判定）。
/// 只认 key 段：`col` 落在 `$catalog.` 前缀内或 key 之外的 token 上均 None。
fn key_segment_at(line: &str, col: u32) -> Option<(u32, u32, String)> {
    let chars: Vec<(char, u32)> = line
        .chars()
        .scan(0u32, |off, c| {
            let start = *off;
            *off += c.len_utf16() as u32;
            Some((c, start))
        })
        .collect();
    let text: String = chars.iter().map(|(c, _)| c).collect();
    let mut search_from = 0usize;
    while let Some(byte_pos) = text[search_from..].find(PREFIX) {
        let start_byte = search_from + byte_pos;
        let start_char = text[..start_byte].chars().count();
        let key_start_char = start_char + PREFIX.chars().count();
        let mut key_end_char = key_start_char;
        while key_end_char < chars.len() && is_key_char(chars[key_end_char].0) {
            key_end_char += 1;
        }
        if key_end_char > key_start_char {
            let key_start = chars[key_start_char].1;
            // key 字符全为 ASCII（is_key_char），key_end = key_start + 长度。
            let key_len = (key_end_char - key_start_char) as u32;
            let key_end = key_start + key_len;
            let key: String = chars[key_start_char..key_end_char]
                .iter()
                .map(|(c, _)| c)
                .collect();
            let key_len = key_end - key_start;
            if col >= key_start && col <= key_start + key_len {
                return Some((key_start, key_end, key));
            }
        }
        search_from = start_byte + 1;
    }
    None
}

/// 在文档中定位光标处的 key 段：返回 `(行, (start, end), key)`。
fn locate(doc: &Document, at: Position) -> Option<(u32, (u32, u32), String)> {
    let line = doc.text.lines().nth(at.line as usize)?;
    let (start, end, key) = key_segment_at(line, at.character)?;
    Some((at.line, (start, end), key))
}

/// 校验当前文档在 `(line, col)` 处确实是 `$catalog.<key>` 的 key 段起点。
/// 按行重定位：`col` 必须恰为一个 `$catalog.<key>` 的 key 段起点且 key 名一致
/// （T6 Minor②：不依赖包含式扫描，索引列落前缀内 / key 不符 / 行越界均拒绝）。
fn doc_has_key_at(doc: &Document, line: u32, col: u32, key: &str) -> bool {
    let Some(l) = doc.text.lines().nth(line as usize) else {
        return false;
    };
    let chars: Vec<(char, u32)> = l
        .chars()
        .scan(0u32, |off, c| {
            let start = *off;
            *off += c.len_utf16() as u32;
            Some((c, start))
        })
        .collect();
    // col 必须对齐到某个字符起点。
    let Some(key_start_idx) = chars.iter().position(|(_, off)| *off == col) else {
        return false;
    };
    // 向前回看 `$catalog.` 前缀（前缀全 ASCII，占 9 个 UTF-16 码元）。
    if key_start_idx < PREFIX.chars().count() {
        return false;
    }
    let prefix_start_idx = key_start_idx - PREFIX.chars().count();
    let prefix: String = chars[prefix_start_idx..key_start_idx]
        .iter()
        .map(|(c, _)| c)
        .collect();
    if prefix != PREFIX {
        return false;
    }
    // 向后读 key 段并与目标 key 精确比对。
    let mut key_end_idx = key_start_idx;
    while key_end_idx < chars.len() && is_key_char(chars[key_end_idx].0) {
        key_end_idx += 1;
    }
    let got: String = chars[key_start_idx..key_end_idx]
        .iter()
        .map(|(c, _)| c)
        .collect();
    got == key
}

impl<S: CatalogRefSource> RenameProvider for CatalogRename<S> {
    fn prepare_rename(&mut self, doc: &Document, at: Position) -> Option<PrepareRename> {
        let (line, (start, end), key) = locate(doc, at)?;
        Some(PrepareRename {
            range: Range::new(Position::new(line, start), Position::new(line, end)),
            placeholder: Some(key),
        })
    }

    fn rename(
        &mut self,
        doc: &Document,
        at: Position,
        new_name: &str,
    ) -> Result<Vec<(String, Vec<TextEdit>)>, Error> {
        let (cur_line, (cur_start, _), key) = locate(doc, at).ok_or_else(|| {
            Error::Invalid("光标不在 $catalog.<key> 的 key 段，无法重命名".into())
        })?;
        if new_name.is_empty() || !new_name.chars().all(is_key_char) {
            return Err(Error::Invalid(format!("非法 catalog key 名：{new_name:?}")));
        }
        // 引用源给全部位置。当前文档内的索引条目用文档文本校验（文档是
        // 事实：索引滞后的失效位置剔除），光标处引用显式并入，去重保序。
        let mut all: Vec<(String, u32, u32)> = self
            .refs
            .refs(&key)
            .into_iter()
            .filter(|(p, l, c)| p != &doc.path || doc_has_key_at(doc, *l, *c, &key))
            .collect();
        let here = (doc.path.clone(), cur_line, cur_start);
        if !all
            .iter()
            .any(|(p, l, c)| p == &here.0 && l == &here.1 && c == &here.2)
        {
            all.push(here);
        }
        // 去重保序（T6 Minor①）：同一位置只保留一条编辑。
        let mut uniq: Vec<(String, u32, u32)> = Vec::new();
        for e in all {
            if !uniq.contains(&e) {
                uniq.push(e);
            }
        }
        let all = uniq;
        let key_len = utf16_len(&key);
        let mut out: Vec<(String, Vec<TextEdit>)> = Vec::new();
        for (path, line, col) in all {
            let edit = TextEdit {
                range: Range::new(Position::new(line, col), Position::new(line, col + key_len)),
                text: new_name.to_string(),
            };
            match out.iter_mut().find(|(p, _)| *p == path) {
                Some((_, edits)) => edits.push(edit),
                None => out.push((path, vec![edit])),
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::providers::Document;

    /// 假引用源：两个文件、共三处对 `compose` 的引用（Task 7 换真源）。
    struct FakeRefs;
    impl CatalogRefSource for FakeRefs {
        fn refs(&self, key: &str) -> Vec<(String, u32, u32)> {
            if key != "compose" {
                return Vec::new();
            }
            vec![
                ("P:/proj/app/module.yaml".into(), 4, 6), // $catalog.compose
                ("P:/proj/lib/src/main.kt".into(), 10, 20), // implementation(libs.catalog.compose)
                ("P:/proj/app/src/other.kt".into(), 2, 0), // $catalog.compose 起行
            ]
        }
    }

    fn doc(path: &str, text: &str) -> Document {
        Document {
            path: path.into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        }
    }

    fn provider() -> CatalogRename<FakeRefs> {
        CatalogRename { refs: FakeRefs }
    }

    const YAML: &str = "dependencies:\n  - catalog: $catalog.compose\n";

    #[test]
    fn prepare_on_key_segment_returns_range_and_placeholder() {
        // 行1：`  - catalog: $catalog.compose`（13 字符前文），`$` 在列 13，
        // key 段 = 列 22..29。
        let d = doc("P:/proj/app/module.yaml", YAML);
        // 光标在 key 中间（"comp|ose"）：取列 25。
        let got = provider()
            .prepare_rename(&d, Position::new(1, 25))
            .expect("key 段内应可 rename");
        assert_eq!(got.range.start, Position::new(1, 22));
        assert_eq!(got.range.end, Position::new(1, 29));
        assert_eq!(got.placeholder.as_deref(), Some("compose"));
    }

    #[test]
    fn prepare_on_prefix_or_other_token_is_none() {
        let d = doc("P:/proj/app/module.yaml", YAML);
        // 行1 列 13 = `$`（前缀起点）：前缀不可改。
        assert!(
            provider()
                .prepare_rename(&d, Position::new(1, 13))
                .is_none()
        );
        // 行1 列 21 = `.`：仍在前缀内。
        assert!(
            provider()
                .prepare_rename(&d, Position::new(1, 21))
                .is_none()
        );
        // 行0 无 catalog 引用。
        assert!(provider().prepare_rename(&d, Position::new(0, 0)).is_none());
        // key 终点之外（列 30）。
        assert!(
            provider()
                .prepare_rename(&d, Position::new(1, 30))
                .is_none()
        );
    }

    #[test]
    fn rename_produces_cross_file_edits_grouped_by_file() {
        let d = doc("P:/proj/app/module.yaml", YAML);
        let files = provider()
            .rename(&d, Position::new(1, 25), "compose2")
            .expect("rename ok");
        assert_eq!(files.len(), 3, "三处引用分布在三个文件");
        let app = files
            .iter()
            .find(|(p, _)| p == "P:/proj/app/module.yaml")
            .expect("当前文档");
        assert_eq!(
            app.1.len(),
            1,
            "索引行4 不在文档文本中（滞后失效），仅光标处 1 条"
        );
        assert_eq!(
            app.1[0].range,
            Range::new(Position::new(1, 22), Position::new(1, 29))
        );
        assert_eq!(app.1[0].text, "compose2");
        let lib = files
            .iter()
            .find(|(p, _)| p == "P:/proj/lib/src/main.kt")
            .expect("lib");
        assert_eq!(lib.1[0].range.start, Position::new(10, 20));
        assert!(files.iter().any(|(p, _)| p == "P:/proj/app/src/other.kt"));
    }

    #[test]
    fn rename_merges_current_doc_occurrence_even_if_index_misses_it() {
        struct StaleRefs;
        impl CatalogRefSource for StaleRefs {
            fn refs(&self, key: &str) -> Vec<(String, u32, u32)> {
                if key == "compose" {
                    vec![("P:/proj/lib/src/main.kt".into(), 10, 20)]
                } else {
                    Vec::new()
                }
            }
        }
        let mut p = CatalogRename { refs: StaleRefs };
        let d = doc("P:/proj/app/module.yaml", YAML);
        let files = p.rename(&d, Position::new(1, 25), "k2").expect("rename ok");
        let app = files
            .iter()
            .find(|(p, _)| p == "P:/proj/app/module.yaml")
            .expect("当前文档必须并入");
        assert_eq!(app.1.len(), 1);
        assert_eq!(app.1[0].range.start, Position::new(1, 22));
    }

    #[test]
    fn rename_rejects_invalid_new_name_and_non_key_cursor() {
        let d = doc("P:/proj/app/module.yaml", YAML);
        let mut p = provider();
        assert!(matches!(
            p.rename(&d, Position::new(1, 25), ""),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            p.rename(&d, Position::new(1, 25), "a b"),
            Err(Error::Invalid(_))
        ));
        // 非 key 段（前缀上）。
        assert!(matches!(
            p.rename(&d, Position::new(1, 14), "x"),
            Err(Error::Invalid(_))
        ));
    }

    // T6 Minor① 移交：索引重复条目去重且保序（同一位置只出一条编辑）。
    #[test]
    fn rename_dedups_stale_duplicate_index_entries_in_order() {
        struct DupRefs;
        impl CatalogRefSource for DupRefs {
            fn refs(&self, key: &str) -> Vec<(String, u32, u32)> {
                if key == "compose" {
                    vec![
                        ("P:/proj/lib/src/main.kt".into(), 10, 20),
                        ("P:/proj/lib/src/main.kt".into(), 10, 20), // 重复
                        ("P:/proj/app/src/other.kt".into(), 2, 0),
                    ]
                } else {
                    Vec::new()
                }
            }
        }
        let mut p = CatalogRename { refs: DupRefs };
        let d = doc("P:/proj/app/src/other.kt", "x = $catalog.compose\n");
        let files = p.rename(&d, Position::new(0, 13), "k2").expect("rename ok");
        let lib = files
            .iter()
            .find(|(p, _)| p == "P:/proj/lib/src/main.kt")
            .expect("lib");
        assert_eq!(lib.1.len(), 1, "重复索引条目只出一条编辑");
    }

    // T6 Minor② 移交：doc_has_key_at 按行重定位——索引列落在前缀内 /
    // key 名不符 / 行越界时一律拒绝，列恰为另一 key 段起点时拒绝错 key。
    #[test]
    fn rename_rejects_index_entries_that_do_not_relocate_exactly() {
        struct MisplacedRefs;
        impl CatalogRefSource for MisplacedRefs {
            fn refs(&self, key: &str) -> Vec<(String, u32, u32)> {
                if key == "compose" {
                    vec![
                        ("P:/proj/app/module.yaml".into(), 1, 13), // `$` 前缀起点，非 key
                        ("P:/proj/app/module.yaml".into(), 1, 22), // ktor 段起点，key 不符
                        ("P:/proj/app/module.yaml".into(), 9, 22), // 行越界
                    ]
                } else {
                    Vec::new()
                }
            }
        }
        let mut p = CatalogRename {
            refs: MisplacedRefs,
        };
        let d = doc(
            "P:/proj/app/module.yaml",
            "dependencies:\n  - catalog: $catalog.compose\n",
        );
        let files = p.rename(&d, Position::new(1, 25), "k2").expect("rename ok");
        let app = files
            .iter()
            .find(|(p, _)| p == "P:/proj/app/module.yaml")
            .expect("当前文档");
        assert_eq!(app.1.len(), 1, "三条滞后索引全部剔除，仅光标处 1 条");
    }

    #[test]
    fn utf16_columns_survive_multi_byte_line_prefix() {
        // 中文注释占多码元：key 列必须按 UTF-16 计。
        let text = "# 注释宽度测试宽宽宽\nx = $catalog.compose\n";
        let d = doc("P:/proj/app/m.yaml", text);
        let got = provider()
            .prepare_rename(&d, Position::new(1, 15))
            .expect("key 段内");
        // `x = ` 4 列 + `$catalog.` 9 列 = 13。
        assert_eq!(got.range.start, Position::new(1, 13));
        assert_eq!(got.range.end, Position::new(1, 20));
    }

    // P10-W2D：含点 key 段整体处理（与 catalogrefs::is_key_char 对齐）——
    // `ktor.client` 不再被截断为 `ktor`；新名允许点分。
    #[test]
    fn dotted_key_segment_is_treated_as_whole() {
        let text = "dependencies:\n  - $catalog.ktor.client\n";
        let d = doc("P:/proj/app/module.yaml", text);
        let got = provider()
            .prepare_rename(&d, Position::new(1, 20))
            .expect("含点 key 段内");
        assert_eq!(got.placeholder.as_deref(), Some("ktor.client"));
        assert_eq!(got.range.start, Position::new(1, 13));
        assert_eq!(got.range.end, Position::new(1, 24));
        let files = provider()
            .rename(&d, Position::new(1, 20), "ktor.client.core")
            .expect("点分新名合法");
        let app = files
            .iter()
            .find(|(p, _)| p == "P:/proj/app/module.yaml")
            .expect("当前文档");
        assert_eq!(app.1[0].text, "ktor.client.core");
    }
}
