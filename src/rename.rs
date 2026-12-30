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
/// rename-policy（API 1.27）复用同一判定，保证 policy 与 provider 看到同一键段。
pub(crate) fn key_segment_at(line: &str, col: u32) -> Option<(u32, u32, String)> {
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

// ---- Task-name rename（官方 AmperTaskNameRenameHandler + AmperMapKeyInplaceRenamer）----
//
// 官方证据（byte-verified 反编译源）：
// - `AmperTaskNameRenameHandler.kt:13-15`：可用条件 = Amper 文件 &&
//   树路径匹配 `tasks.*`（即 `tasks:` 下的任务键），inplace 改键。
// - 引用侧：`AmperTaskNameReferenceContributor/Provider.kt` 给 TaskName
//   语义的 YAML 标量（`checks` / `commands` 的 `performedBy` / `name` 值与
//   `- name` 列表速记，仓库 plugincompletion.rs 同一判定）挂引用，官方
//   rename 走引用 usage 搜索一并改写。
// - 新名合法性：CLI `plugin.invalid.task.name.reference=Expected a task
//   name, got `{0}` instead. Registered task names are {1}.`
//   （SchemaBundle.properties:107）——TaskName 是标识符形态（无点、无空白）。
//
// 偏差（scope）：引用收集是**同文件文本级**（当前 plugin.yaml 的 checks /
// commands）；跨文件（apply 模板合入后的任务名引用）需要 CLI 树模型才能
// 可靠判定归属，超出文本级证据 → 明确降配，不跨文件收集。

/// Task 名合法字符：标识符形态（无 `.`，TaskName 语义）。
fn is_task_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

/// 在 `plugin.yaml` 文本中定位 `tasks:` 下的任务键。
/// 返回（任务键行号, key 段起止 UTF-16 列, 任务名）。
fn task_key_at(doc_text: &str, at_line: usize, at_col: u32) -> Option<(usize, u32, u32, String)> {
    // 找顶层 `tasks:` 行。
    let mut tasks_idx = None;
    for (i, line) in doc_text.lines().enumerate() {
        let t = line.trim_start();
        if line.starts_with("tasks:") && t["tasks:".len()..].trim().is_empty() {
            tasks_idx = Some(i);
            break;
        }
    }
    let tasks_idx = tasks_idx?;
    // 任务键缩进 = tasks 之后的第一个更深映射行（pluginschema 同一推导）。
    let task_indent = doc_text
        .lines()
        .skip(tasks_idx + 1)
        .filter_map(|l| {
            let t = l.trim_start();
            if t.is_empty() || t.starts_with('#') {
                return None;
            }
            let ind = l.len() - t.len();
            (ind > 0 && !t.starts_with('-')).then_some(ind)
        })
        .min()?;
    let mut found = None;
    for (i, line) in doc_text.lines().enumerate().skip(tasks_idx + 1) {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = line.len() - t.len();
        if indent == 0 {
            break; // 离开 tasks 块
        }
        if indent != task_indent || t.starts_with('-') {
            continue;
        }
        let raw_key = t.split(':').next().unwrap_or(t).trim();
        if raw_key.is_empty() {
            continue;
        }
        // 光标落在此键段上？
        if i == at_line {
            let start = (line.len() - t.len()) as u32;
            let end = start + raw_key.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
            if at_col >= start && at_col <= end {
                found = Some((i, start, end, raw_key.to_string()));
            }
        }
    }
    found
}

/// 收集同文件 `checks` / `commands` 段内对任务名的文本级引用：
/// 返回 `(行, 起 UTF-16 列)` 列表（段长 = 任务名的 UTF-16 长度）。
/// 判定与 plugincompletion.rs 的 TaskName 语义一致：`performedBy:` /
/// `name:` 值与 `- name` 列表速记。
pub fn task_name_reference_positions(doc_text: &str, task: &str) -> Vec<(usize, u32)> {
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    for (i, line) in doc_text.lines().enumerate() {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = line.len() - t.len();
        if indent == 0 {
            section = t.split(':').next().map(|k| k.trim().to_string());
            continue;
        }
        if !matches!(section.as_deref(), Some("checks") | Some("commands")) {
            continue;
        }
        // `- performedBy: name`（列表内映射）与纯映射两种形态都要覆盖。
        let body = t.strip_prefix("- ").unwrap_or(t);
        for key in ["performedBy", "name"] {
            if let Some(rest) = body.strip_prefix(&format!("{key}:")) {
                let v = rest.trim();
                let v = if v.len() >= 2
                    && ((v.starts_with('"') && v.ends_with('"'))
                        || (v.starts_with('\'') && v.ends_with('\'')))
                {
                    &v[1..v.len() - 1]
                } else {
                    v.split(" #").next().unwrap_or(v).trim()
                };
                if v == task {
                    // 值起点列：该行内 `{key}:` 之后第一个非空白字节。
                    let marker = format!("{key}:");
                    let col = line
                        .find(&marker)
                        .and_then(|pos| {
                            line[pos + marker.len()..]
                                .char_indices()
                                .find(|(_, c)| !c.is_whitespace())
                                .map(|(b, _)| pos + marker.len() + b)
                        })
                        .unwrap_or(0) as u32;
                    out.push((i, col));
                }
            }
        }
        // `- name` 列表速记（无冒号的纯标量）。
        if let Some(rest) = t.strip_prefix("- ") {
            let v = rest.trim();
            let v = if v.len() >= 2
                && ((v.starts_with('"') && v.ends_with('"'))
                    || (v.starts_with('\'') && v.ends_with('\'')))
            {
                &v[1..v.len() - 1]
            } else {
                v.split(" #").next().unwrap_or(v).trim()
            };
            if v == task && !v.contains(':') {
                let start = line.rfind(v).unwrap_or(0) as u32;
                out.push((i, start));
            }
        }
    }
    out
}

/// prepare_rename 入口：`at` 落在 `plugin.yaml` 的 `tasks.*` 任务键上时
/// 返回 `(行, 起, 止, 任务名)`（占位符 = 任务名），否则 None。
pub(crate) fn task_rename_prepare(
    doc_text: &str,
    at_line: usize,
    at_col: u32,
) -> Option<(usize, u32, u32, String)> {
    task_key_at(doc_text, at_line, at_col)
}

/// Task-name rename 入口（RenameProvider 接线，lib.rs）：
/// `at` 落在 `plugin.yaml` 的 `tasks.*` 任务键上时返回
/// `(任务名, 编辑列表)`；否则 None（catalog 路径继续接管）。
/// 编辑 = 任务键替换 + 同文件 checks/commands 引用替换。
/// 返回元组为 `(行, 起 UTF-16 列, 止 UTF-16 列, 替换文本)`——与
/// catalogrefs/location 元组风格一致，不引入公开类型别名。
#[allow(clippy::type_complexity)]
pub fn task_rename(
    doc_text: &str,
    at_line: usize,
    at_col: u32,
    new_name: &str,
) -> Option<(String, Vec<(usize, u32, u32, String)>)> {
    let (_line, start, _end, task) = task_key_at(doc_text, at_line, at_col)?;
    if new_name.is_empty() || !new_name.chars().all(is_task_name_char) {
        return None;
    }
    let key_len = task.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
    let mut edits = vec![(at_line, start, start + key_len, new_name.to_string())];
    for (line, col) in task_name_reference_positions(doc_text, &task) {
        let ref_len = task.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
        edits.push((line, col, col + ref_len, new_name.to_string()));
    }
    Some((task, edits))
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

    // ---- Task-name rename（官方 AmperTaskNameRenameHandler parity）----

    const PLUGIN_YAML: &str = "product: jvm/amper-plugin\ntasks:\n  build:\n    action: !com.example.BuildAction\n    taskOutputDir: out\n  clean:\n    action: !com.example.CleanAction\nchecks:\n  - name: build-check\n    performedBy: build\n  - clean\ncommands:\n  - performedBy: clean\n";

    fn plugin_doc() -> Document {
        doc("P:/proj/plugin.yaml", PLUGIN_YAML)
    }

    #[test]
    fn task_key_prepare_covers_the_whole_key() {
        let d = plugin_doc();
        // 光标落在 `  build:` 的 `build` 键上（行 2，列 2..7）。
        let got = task_rename_prepare(&d.text, 2, 4).expect("任务键上");
        assert_eq!(got.0, 2);
        assert_eq!((got.1, got.2), (2, 7));
        assert_eq!(got.3, "build");
        // 光标在 action 行（非任务键）→ None。
        assert!(task_rename_prepare(&d.text, 3, 6).is_none());
        // 光标在顶层键上 → None。
        assert!(task_rename_prepare(&d.text, 1, 1).is_none());
    }

    #[test]
    fn task_rename_edits_key_and_same_file_references() {
        let d = plugin_doc();
        let (_task, edits) = task_rename(&d.text, 2, 4, "package").expect("合法新名");
        // `- clean` 是 clean 任务的引用，与 build 无关；重命名 build 只改
        // 任务键 + performedBy: build 两处。
        let key_edit = edits.iter().find(|(l, _, _, _)| *l == 2).unwrap();
        assert_eq!((key_edit.1, key_edit.2), (2, 7));
        assert_eq!(key_edit.3, "package");
        let by_ref = edits
            .iter()
            .find(|(l, _, _, _)| *l == 9)
            .expect("performedBy: build 引用必须改写");
        assert_eq!(by_ref.1, 17); // `    performedBy: ` 值列
        assert_eq!(by_ref.3, "package");
        assert_eq!(edits.len(), 2);
    }

    #[test]
    fn task_rename_rejects_invalid_names_and_non_task_cursors() {
        let d = plugin_doc();
        // 含点/空白的新名非法（TaskName 语义，SchemaBundle:107）。
        assert!(task_rename(&d.text, 2, 4, "with.dot").is_none());
        assert!(task_rename(&d.text, 2, 4, "").is_none());
        assert!(task_rename(&d.text, 2, 4, "a b").is_none());
        // 非任务键光标。
        assert!(task_rename(&d.text, 3, 6, "ok").is_none());
    }

    #[test]
    fn task_reference_positions_require_task_name_semantics_sections() {
        // tasks 块内的同名键值不是引用（`tasks:` 不在 checks/commands）。
        let text = "tasks:\n  build:\n    action: !x\n    name: build\n";
        assert!(task_name_reference_positions(text, "build").is_empty());
        // performedBy 值必须精确等于任务名。
        let text2 = "checks:\n  - performedBy: other\n";
        assert!(task_name_reference_positions(text2, "build").is_empty());
    }
}
