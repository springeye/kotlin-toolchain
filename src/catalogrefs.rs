//! catalog 引用反查（Task 5 / P3③）：`$catalog.<key>` 的跨文件引用收集。
//!
//! 精确签名（Task 6 rename / Task 7 集成按此消费，钉死）：
//! ```text
//! pub fn catalog_key_query(key: &str) -> TextQuery
//! pub fn catalog_key_refs(root: &str, key: &str) -> Vec<Location>
//! ```
//! 反查走 SDK Find-in-Files：`Project::search_text(&TextQuery, limit)`
//! （sdk/rust/openidea-plugin/src/host.rs:1942 / types.rs:944/960），
//! `TextMatch`/`TextSearch` 行列为 0-based UTF-16 码元。授权来自
//! project.read（host::project_of 打开的工程资源内检索）。
//!
//! 检索策略：pattern 固定为 `$catalog.<key>` 原文（regex=false，
//! case_sensitive=true），include 限 `**/module.yaml` + `**/project.yaml`。
//! 原文匹配无法区分 `ktor` 与 `ktor2`（键段前缀关系），结果逐条用
//! `ref_matches_key` 复核：从匹配位置向后读出完整 key 段（可含点），要求与
//! 目标 key 严格相等；注释行（`#` 先于匹配）剔除。`$libs.<key>` 与
//! `$catalog.<key>` 前缀文本不同，不会互相误配。
//!
//! 路径换算：search_text 返回工程相对路径；Location 需要绝对路径，统一
//! 拼接 root（已是绝对路径的保持不变）。

use openidea_plugin::{host, Location, Position, Range, TextMatch, TextQuery};

/// 检索范围：只搜 Toolchain 配置文件（include 为工程相对 glob）。
pub const CATALOG_REF_INCLUDES: [&str; 2] = ["**/module.yaml", "**/project.yaml"];

/// search_text 结果上限（逐键反查路径）。
pub const SEARCH_LIMIT: u32 = 1000;

/// 锚点 compute 全量查询（`$catalog.` 前缀一次查全部引用）的结果上限
/// （P7 遗留 #3）：逐键反查只关心单键匹配，1000 足够；全量查询要覆盖
/// 整个词表的所有引用，沿用 1000 会在极端大词表下截断，靠后键落回
/// line-0 回退锚点。SDK search_text 无分页/offset 参数，无法分批续查，
/// 故单独放大该路径上限；超过此上限仍截断（极端词表精度退化，见
/// cache.rs 模块注释）。
pub const ANCHOR_SEARCH_LIMIT: u32 = 100_000;

/// `$catalog.` 前缀（含末尾 `.`）。
pub const PREFIX: &str = "$catalog.";

/// key 名允许的字符（catalog 键可含点，如 `ktor.client`）。
pub fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'
}

/// 构造反查 `$catalog.<key>` 的 TextQuery（TDD ③ 的断言对象）。
pub fn catalog_key_query(key: &str) -> TextQuery {
    TextQuery {
        pattern: format!("{PREFIX}{key}"),
        regex: false,
        case_sensitive: true,
        whole_word: false,
        include: CATALOG_REF_INCLUDES.iter().map(|s| s.to_string()).collect(),
        exclude: Vec::new(),
    }
}

/// 行内自 UTF-16 列 `col_u16` 起向后读出的 key 段（可含点；空段为 None）。
/// `col_u16` 处不必是 `$catalog.`——调用方传入匹配起点或其后第 10 列。
pub fn ref_key_at(line: &str, col_u16: u32) -> Option<String> {
    let mut u16_off = 0u32;
    for (byte_idx, ch) in line.char_indices() {
        if u16_off == col_u16 {
            let key: String = line[byte_idx..]
                .chars()
                .take_while(|c| is_key_char(*c))
                .collect();
            return if key.is_empty() { None } else { Some(key) };
        }
        if u16_off > col_u16 {
            return None;
        }
        u16_off += ch.len_utf16() as u32;
    }
    (u16_off == col_u16)
        .then(|| line.chars().take_while(|c| is_key_char(*c)).collect::<String>())
        .filter(|k| !k.is_empty())
}

/// 匹配行的 key 段是否严格等于目标 key（从 `$catalog.` 后读全段比较）。
/// `match_start_u16` 是 pattern（`$catalog.<key>`）的匹配起始列。
pub fn ref_matches_key(line: &str, match_start_u16: u32, key: &str) -> bool {
    let col = match_start_u16 + PREFIX.encode_utf16().count() as u32;
    match ref_key_at(line, col) {
        Some(found) => found == key,
        None => false,
    }
}

/// 匹配列之前是否处于 `#` 注释中（剔注释行里的假引用）。
pub fn in_comment(line: &str, col_u16: u32) -> bool {
    let mut u16_off = 0u32;
    for ch in line.chars() {
        if u16_off >= col_u16 {
            break;
        }
        if ch == '#' {
            return true;
        }
        u16_off += ch.len_utf16() as u32;
    }
    false
}

/// key 段的 UTF-16 半开区间（起点为匹配起始列，终点为 key 之后）。
pub fn key_span(line: &str, match_start_u16: u32) -> Option<(u32, u32)> {
    let col = match_start_u16 + PREFIX.encode_utf16().count() as u32;
    let key = ref_key_at(line, col)?;
    Some((match_start_u16, col + key.encode_utf16().count() as u32))
}

/// 工程相对路径 → 绝对路径（已绝对则原样返回）。
pub fn resolve_ref_path(root: &str, path: &str) -> String {
    if path.starts_with('/') || (path.len() >= 2 && path.as_bytes()[1] == b':') {
        path.to_string()
    } else {
        format!("{}/{}", root.trim_end_matches('/'), path)
    }
}

/// 纯函数核心：过滤一批 search_text 匹配，只留目标 key 的真实引用，
/// 并换算为绝对路径 Location（range 覆盖 `$catalog.<key>` 整段）。
pub fn filter_ref_matches(root: &str, key: &str, matches: &[TextMatch]) -> Vec<Location> {
    let mut out = Vec::new();
    for m in matches {
        let start = m.location.range.start;
        if in_comment(&m.line, start.character) {
            continue;
        }
        let Some((s, e)) = key_span(&m.line, start.character) else { continue };
        if !ref_matches_key(&m.line, start.character, key) {
            continue;
        }
        out.push(Location {
            path: resolve_ref_path(root, &m.location.path),
            range: Range {
                start: Position::new(start.line, s),
                end: Position::new(start.line, e),
            },
        });
    }
    out
}

/// 反查 `root` 工程内全部 `$catalog.<key>` 引用。宿主不可用或检索失败时
/// 返回空集（不报错——调用方在无工程上下文时也安全）。
pub fn catalog_key_refs(root: &str, key: &str) -> Vec<Location> {
    let Some(project) = host::project_of(root) else {
        return Vec::new();
    };
    let Ok(search) = project.search_text(&catalog_key_query(key), SEARCH_LIMIT) else {
        return Vec::new();
    };
    filter_ref_matches(root, key, &search.matches)
}

#[cfg(test)]
mod tests {
    use super::*;

    // TDD ③：search_text 查询参数构造断言。
    #[test]
    fn query_targets_config_files_with_literal_pattern() {
        let q = catalog_key_query("ktor");
        assert_eq!(q.pattern, "$catalog.ktor");
        assert!(!q.regex, "literal match only");
        assert!(q.case_sensitive);
        assert!(!q.whole_word);
        assert_eq!(q.include, vec!["**/module.yaml".to_string(), "**/project.yaml".to_string()]);
        assert!(q.exclude.is_empty());
    }

    #[test]
    fn key_segment_filter_rejects_prefix_keys_and_comments() {
        // 行：`  - $catalog.ktor`，pattern 起点 = `$` 列 4。
        let line = "  - $catalog.ktor";
        let col = 4u32;
        assert!(ref_matches_key(line, col, "ktor"));
        assert!(!ref_matches_key(line, col, "ktor2"));
        assert!(!ref_matches_key(line, col, "kt"));
        // 含点的键：整段读取后精确比较。
        let line2 = "  - $catalog.ktor.client";
        assert!(ref_matches_key(line2, 4, "ktor.client"));
        assert!(!ref_matches_key(line2, 4, "ktor"));
        // 注释剔除。
        let line3 = "# - $catalog.ktor";
        assert!(in_comment(line3, 4));
        let line4 = "  - $catalog.ktor # ok";
        assert!(!in_comment(line4, 4));
    }

    #[test]
    fn filter_maps_matches_to_absolute_locations() {
        let line = "  - $catalog.ktor".to_string();
        let m = TextMatch {
            location: Location {
                path: "app/module.yaml".to_string(),
                range: Range { start: Position::new(1, 4), end: Position::new(1, 8) },
            },
            line: line.clone(),
        };
        let locs = filter_ref_matches("/proj", "ktor", std::slice::from_ref(&m));
        assert_eq!(locs.len(), 1);
        let l = &locs[0];
        assert_eq!(l.path, "/proj/app/module.yaml");
        // range 覆盖整个 `$catalog.ktor`（列 4..17）。
        assert_eq!(l.range.start, Position::new(1, 4));
        assert_eq!(l.range.end, Position::new(1, 17));
        // 注释行被滤掉。
        let mut mc = m.clone();
        mc.line = "# - $catalog.ktor".to_string();
        assert!(filter_ref_matches("/proj", "ktor", &[mc]).is_empty());
        // 前缀键被滤掉。
        let mut mp = m;
        mp.line = "  - $catalog.ktor.client".to_string();
        assert!(filter_ref_matches("/proj", "ktor", &[mp]).is_empty());
    }

    #[test]
    fn resolve_ref_path_passthrough_absolute() {
        assert_eq!(resolve_ref_path("/proj", "app/module.yaml"), "/proj/app/module.yaml");
        assert_eq!(resolve_ref_path("/proj", "/other/module.yaml"), "/other/module.yaml");
        assert_eq!(resolve_ref_path("C:/proj", "C:/proj/app/module.yaml"), "C:/proj/app/module.yaml");
    }
}
