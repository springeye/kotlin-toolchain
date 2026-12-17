//! Kotlin 源码识别（P10 移除面后保留面：definition / hover 的自研正则路线）。
//!
//! - `declarations`：扫描 `class/interface/object/fun Name` 声明（名字 + span）。
//! - `definition_at`：`at` 位置的词命中本文件已知声明 → 定义 location。
//! - LSP-first 包装（`definition_at_lsp` / `hover_at_lsp`）见下方。

use openidea_plugin::{Location, Position, Range};

/// 一个源码声明：名字及其在文件中的位置（名字 span）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decl {
    pub name: String,
    pub range: Range,
}

/// 把行内的 UTF-16 列号折算为字节偏移（与 LSP 语义一致）。
fn u16_to_byte(line: &str, character: u32) -> usize {
    let mut u16_off = 0u32;
    let mut end = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        end += ch.len_utf8();
    }
    end
}

/// 行内某位置是否为标识符字符（Kotlin：字母/数字/下划线；非 ASCII 字节
/// 视为词字符，使中文等 Unicode 标识符成词）。
fn is_word_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// `line` 上 UTF-16 列 `character` 处（或其左侧紧邻）的标识符及其 span。
/// 空白/标点处返回 `None`。
pub fn word_at(line: &str, character: u32) -> Option<(String, Range)> {
    let byte = u16_to_byte(line, character);
    let bytes = line.as_bytes();
    // 游标落在词尾或词中：向左回退到词首。
    if byte == 0 || byte > bytes.len() || !is_word_char(bytes[byte.saturating_sub(1)]) {
        return None;
    }
    let mut start = byte;
    while start > 0 && is_word_char(bytes[start - 1]) {
        start -= 1;
    }
    let mut end = byte;
    while end < bytes.len() && is_word_char(bytes[end]) {
        end += 1;
    }
    let text = &line[start..end];
    let start_col = line[..start].chars().map(|c| c.len_utf16() as u32).sum();
    let end_col = start_col + text.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
    Some((
        text.to_string(),
        Range::new(Position::new(0, start_col), Position::new(0, end_col)),
    ))
}

/// 行内的标识符序列（词文本 + 行内字节区间），用于 references 扫描。
fn words_on_line(line: &str) -> Vec<(String, usize, usize)> {
    let bytes = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if is_word_char(bytes[i]) && (i == 0 || !is_word_char(bytes[i - 1])) {
            let start = i;
            while i < bytes.len() && is_word_char(bytes[i]) {
                i += 1;
            }
            out.push((line[start..i].to_string(), start, i));
        } else {
            i += 1;
        }
    }
    out
}

/// 关键字后跟的名字：`class Foo` / `interface Foo` / `object Foo` /
/// `fun bar`。行内从 `from` 字节起找第一个整词关键字的下一位标识符。
fn decl_after_keyword(line: &str) -> Option<(String, usize, usize)> {
    const KEYWORDS: [&str; 4] = ["class", "interface", "object", "fun"];
    let words = words_on_line(line);
    for (idx, (word, _, _)) in words.iter().enumerate() {
        if !KEYWORDS.contains(&word.as_str()) {
            continue;
        }
        // 关键字必须整词出现（words_on_line 已保证）；取其后第一个非关键
        // 字的词为名字（`fun interface F` → F），泛型 `Name<T>` 取裸名。
        for (name, ns, ne) in words.iter().skip(idx + 1) {
            if KEYWORDS.contains(&name.as_str()) {
                continue;
            }
            return Some((name.clone(), *ns, *ne));
        }
        return None;
    }
    None
}

/// 扫描全文的 `class/interface/object/fun Name` 声明（含嵌套），返回名字
/// 与名字 span（按行、UTF-16 列）。
pub fn declarations(text: &str) -> Vec<Decl> {
    let mut out = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let line_no = line_no as u32;
        if let Some((name, start, end)) = decl_after_keyword(line) {
            let start_col = line[..start].chars().map(|c| c.len_utf16() as u32).sum();
            let end_col = start_col
                + line[start..end]
                    .chars()
                    .map(|c| c.len_utf16() as u32)
                    .sum::<u32>();
            out.push(Decl {
                name,
                range: Range::new(
                    Position::new(line_no, start_col),
                    Position::new(line_no, end_col),
                ),
            });
        }
    }
    out
}

/// definition provider：`at` 位置的词命中本文件已知声明 → 返回该声明的
/// location（跨文件解析由宿主索引图完成，不在此重复）。
pub fn definition_at(path: &str, text: &str, at: Position) -> Option<Location> {
    let line = text.lines().nth(at.line as usize)?;
    let (word, _) = word_at(line, at.character)?;
    declarations(text)
        .into_iter()
        .find(|d| d.name == word)
        .map(|d| Location {
            path: path.to_string(),
            range: d.range,
        })
}

/// LSP-first definition（计划二 Task 4）：宿主 language server（`code.semantics`
/// 授权，事件驱动 provider 内调用，50ms 预算语义）命中即用；空集 / Err
/// （授权缺失、无 server、无项目资源）落 `definition_at` 自研正则路线。
pub fn definition_at_lsp(
    project: Option<&openidea_plugin::host::Project>,
    path: &str,
    text: &str,
    at: Position,
) -> Option<Location> {
    if let Some(pj) = project
        && let Ok(locs) = pj.lsp_definition(path, at)
        && let Some(first) = locs.into_iter().next()
    {
        return Some(first);
    }
    definition_at(path, text, at)
}

/// 拒授 hover 降级文案：宿主语义服务 Err（`code.semantics` 未授予、无
/// server 等）时作为 hover 返回，引导用户去 设置 › 插件 › 权限 授予
/// （`host::open_permissions()` 打开的就是这一页）。
pub const LSP_PERMISSION_HINT: &str = "Kotlin 语义 hover 不可用：需要宿主授予 `code.semantics` 能力。请在 设置 › 插件 › 权限 中授予（open_permissions）。";

/// LSP-first hover：宿主 hover Markdown（Kotlin server 的签名/文档）。
/// 命中返回原文；该位置无结果（Ok(None)）或无项目资源返回 None；
/// Err（拒授等）返回可读的 [`LSP_PERMISSION_HINT`]，不静默 None。
pub fn hover_at_lsp(
    project: Option<&openidea_plugin::host::Project>,
    path: &str,
    at: Position,
) -> Option<String> {
    if let Some(pj) = project {
        return match pj.lsp_hover_info(path, at) {
            Ok(Some(markdown)) => Some(markdown),
            Err(_) => Some(LSP_PERMISSION_HINT.to_string()),
            Ok(None) => None,
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const SAMPLE: &str = "class Greeter {\n    fun greet() {\n        println(greet)\n    }\n}\nfun main() {\n    val g = Greeter()\n    g.greet()\n}\n";

    #[test]
    fn declarations_finds_class_object_interface_fun() {
        let text = "class Foo\ninterface Bar\nobject Baz\nfun qux()\n    fun nested()\n";
        let decls = declarations(text);
        let names: Vec<&str> = decls.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, vec!["Foo", "Bar", "Baz", "qux", "nested"]);
        assert_eq!(decls[0].range.start, Position::new(0, 6));
        assert_eq!(decls[0].range.end, Position::new(0, 9));
        assert_eq!(decls[4].range.start.line, 4);
    }

    #[test]
    fn keywords_as_names_are_not_declarations() {
        // `fun interface` 是合法 Kotlin：关键字序列取下一个非关键字词。
        let decls = declarations("fun interface F\n");
        assert_eq!(decls.len(), 1);
        assert_eq!(decls[0].name, "F");
    }

    #[test]
    fn definition_at_hits_known_symbol() {
        let loc =
            definition_at("/proj/app/src/Main.kt", SAMPLE, Position::new(6, 13)).expect("hit");
        assert_eq!(loc.path, "/proj/app/src/Main.kt");
        assert_eq!(loc.range.start, Position::new(0, 6)); // `class Greeter` 的名字 span
    }

    #[test]
    fn definition_at_misses_unknown_word() {
        assert!(definition_at("/p/Main.kt", SAMPLE, Position::new(7, 4)).is_none()); // `g`
        assert!(definition_at("/p/Main.kt", SAMPLE, Position::new(1, 4)).is_none()); // 空白处
    }

    #[test]
    fn word_at_handles_u16_columns() {
        let line = "val 你好 = 1";
        // UTF-16 列 5 落在「好」上，「你好」是整词 → span [4, 6)。
        let (word, range) = word_at(line, 5).unwrap();
        assert_eq!(word, "你好");
        assert_eq!(range.start.character, 4);
        assert_eq!(range.end.character, 6);
    }

    // ---- 计划二 Task 4：LSP-first 语义（先 LSP 后自研） ----

    /// 在 mock 宿主上取 `host::project_of`（doc path 必须落在项目根内）。
    fn mock_project(mock: &MockHost, root: &str) {
        mock.set_project_root(Some(root));
    }

    #[test]
    fn lsp_first_definition_prefers_lsp_result() {
        let mock = MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock_project(&mock, "/ktc-lsp-proj");
        let path = "/ktc-lsp-proj/src/Main.kt";
        let at = Position::new(6, 13); // SAMPLE 里的 `greet` 调用
        let lsp_loc = Location {
            path: "/ktc-lsp-proj/lib/Greeter.kt".into(),
            range: Range::new(Position::new(3, 6), Position::new(3, 13)),
        };
        mock.set_lsp_definition("/ktc-lsp-proj", path, at, vec![lsp_loc.clone()]);
        let pj = openidea_plugin::host::project_of(path);
        let loc = definition_at_lsp(pj.as_ref(), path, SAMPLE, at).expect("LSP hit");
        // LSP 结果优先：不是自研正则路线的本文件位置。
        assert_eq!(loc, lsp_loc);
    }

    #[test]
    fn lsp_empty_or_unavailable_falls_back_to_self_research() {
        // 无 code.semantics 授权：mock lsp_definition 报 Denied → 落自研。
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock_project(&mock, "/ktc-fb-proj");
        let path = "/ktc-fb-proj/src/Main.kt";
        let at = Position::new(6, 13);
        let pj = openidea_plugin::host::project_of(path);
        let loc = definition_at_lsp(pj.as_ref(), path, SAMPLE, at).expect("fallback hit");
        assert_eq!(loc.path, path);
        assert_eq!(loc.range.start, Position::new(0, 6)); // `class Greeter` 名字 span

        // LSP 授权可用但该位置无结果（空集）→ 同样落自研。
        let mock2 = MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock_project(&mock2, "/ktc-fb-proj");
        let pj2 = openidea_plugin::host::project_of(path);
        let loc2 = definition_at_lsp(pj2.as_ref(), path, SAMPLE, at).expect("fallback hit 2");
        assert_eq!(loc2.range.start, Position::new(0, 6));

        // 完全无项目资源（project_of 失败）→ 不崩，落自研。
        let loc3 = definition_at_lsp(None, path, SAMPLE, at).expect("fallback hit 3");
        assert_eq!(loc3.range.start, Position::new(0, 6));
    }

    #[test]
    fn lsp_hover_first_and_fallback() {
        let mock = MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock_project(&mock, "/ktc-hover-proj");
        let path = "/ktc-hover-proj/src/Main.kt";
        let at = Position::new(6, 13);
        mock.set_lsp_hover("/ktc-hover-proj", path, at, "**fun** greet(): Unit");
        let pj = openidea_plugin::host::project_of(path);
        assert_eq!(
            hover_at_lsp(pj.as_ref(), path, at).as_deref(),
            Some("**fun** greet(): Unit")
        );

        // 该位置无 hover → None（Kotlin 文档无自研 hover 落点）。
        let other = Position::new(0, 0);
        assert!(hover_at_lsp(pj.as_ref(), path, other).is_none());
        // 无项目资源 → None，不崩。
        assert!(hover_at_lsp(None, path, at).is_none());
    }

    #[test]
    fn denied_hover_mentions_open_permissions() {
        // 缺 code.semantics（拒授）→ hover 降级为可读提示，不再静默 None：
        // 文案须引导用户去宿主 权限 设置页（open_permissions）授予。
        let mock = MockHost::install().with_capabilities(&["project.read"]);
        mock_project(&mock, "/ktc-hint-proj");
        let path = "/ktc-hint-proj/src/Main.kt";
        let at = Position::new(6, 13);
        let pj = openidea_plugin::host::project_of(path);
        let hover = hover_at_lsp(pj.as_ref(), path, at).expect("拒授应有可读降级文案");
        assert!(
            hover.contains("open_permissions"),
            "提示须提及 open_permissions: {hover}"
        );
        assert!(
            hover.contains("code.semantics"),
            "提示须点名缺失的能力: {hover}"
        );
    }

    #[test]
    fn lsp_references_wrapper_deleted_no_callers() {
        // 裁定（YAGNI）：该 LSP references 包装 dead code 删除后，源文件里
        // 不得再有任何引用（含定义与调用）。needle 动态拼装，避免测试自身命中。
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/kotlinnav.rs"),
        )
        .expect("read kotlinnav.rs");
        let needle = ["references", "_at", "_lsp"].concat();
        assert!(
            !src.contains(&needle),
            "LSP references 包装应已删除且无残留引用"
        );
    }
}
