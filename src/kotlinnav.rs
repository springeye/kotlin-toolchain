//! Kotlin 源码识别（Task 13，降级自研路线）。
//!
//! 宿主已通过 `[[contributes.documentIndexers]] extensions=["kt"]` 提供语法
//! 层符号（name/kind/container/range），本模块在其上补全索引边与编辑器
//! provider 数据，全部为轻量正则/逐行扫描，无外部依赖：
//!
//! - `index`：为 `class/interface/object/fun Name` 声明补 definitions 边
//!   （key 为 `kt:<Name>`），并把文件内对这些名字的其它标识符出现记为
//!   references 边（跨文件解析靠宿主索引图）。Kotlin 无 mapper 场景，
//!   aliases 恒为空；markers 亦不产出。
//! - `definition_at`：`at` 位置的词命中本文件已知声明 → 定义 location。
//! - `check_kotlin`：轻量语法级诊断——未闭合块注释、同名列级（无缩进）
//!   顶层声明重复。不确定的规则不做（宁缺勿滥）。

use openidea_plugin::{
    indexing::{Anchor, Document as IndexDocument, Edges},
    Diagnostic, Location, Position, Range, Severity,
};

/// 索引 key 前缀：`kt:<符号名>`，全项目唯一由名字决定（正则 FQN 路线）。
pub const KEY_PREFIX: &str = "kt:";

/// indexing.wit 限制：单文件 definitions+references 合计 ≤ 4096，超出视为
/// 未索引（返回空边，宿主按未索引处理）。
const MAX_EDGES: usize = 4096;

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
            let end_col = start_col + line[start..end].chars().map(|c| c.len_utf16() as u32).sum::<u32>();
            out.push(Decl {
                name,
                range: Range::new(Position::new(line_no, start_col), Position::new(line_no, end_col)),
            });
        }
    }
    out
}

fn symbol_key(name: &str) -> String {
    format!("{KEY_PREFIX}{name}")
}

/// 为一份 .kt 文档产出索引边：每个声明一条 definition（名字 span），
/// 文件内其余同名标识符出现记为 reference。声明与引用合计超
/// `MAX_EDGES` 时返回空边（宿主按未索引处理，与 indexing.wit 一致）。
pub fn index(doc: &IndexDocument) -> Edges {
    let decls = declarations(&doc.text);
    let mut edges = Edges::default();
    for d in &decls {
        edges.definitions.push(Anchor { key: symbol_key(&d.name), range: d.range });
    }
    let names: Vec<&str> = decls.iter().map(|d| d.name.as_str()).collect();
    for (line_no, line) in doc.text.lines().enumerate() {
        let line_no = line_no as u32;
        for (word, start, end) in words_on_line(line) {
            if !names.contains(&word.as_str()) {
                continue;
            }
            let start_col = line[..start].chars().map(|c| c.len_utf16() as u32).sum();
            let end_col = start_col + line[start..end].chars().map(|c| c.len_utf16() as u32).sum::<u32>();
            let range = Range::new(Position::new(line_no, start_col), Position::new(line_no, end_col));
            if decls.iter().any(|d| d.range == range) {
                continue; // 声明本身不是引用。
            }
            edges.references.push(Anchor { key: symbol_key(&word), range });
        }
    }
    if edges.definitions.len() + edges.references.len() > MAX_EDGES {
        return Edges::default();
    }
    edges
}

/// definition provider：`at` 位置的词命中本文件已知声明 → 返回该声明的
/// location（跨文件解析由宿主索引图完成，不在此重复）。
pub fn definition_at(path: &str, text: &str, at: Position) -> Option<Location> {
    let line = text.lines().nth(at.line as usize)?;
    let (word, _) = word_at(line, at.character)?;
    declarations(text)
        .into_iter()
        .find(|d| d.name == word)
        .map(|d| Location { path: path.to_string(), range: d.range })
}

/// LSP-first definition（计划二 Task 4）：宿主 language server（`code.semantics`
/// 授权，事件驱动 provider 内调用，50ms 预算语义）命中即用；空集 / Err
/// （授权缺失、无 server、无项目资源）落 `definition_at` 自研正则路线。
pub fn definition_at_lsp(project: Option<&openidea_plugin::host::Project>, path: &str, text: &str, at: Position) -> Option<Location> {
    if let Some(pj) = project {
        if let Ok(locs) = pj.lsp_definition(path, at) {
            if let Some(first) = locs.into_iter().next() {
                return Some(first);
            }
        }
    }
    definition_at(path, text, at)
}

/// LSP-first references：宿主 references 查询；不可用时返回空集。注意本插件
/// 的跨文件 references 由宿主索引图（indexing 边）承载，SDK 无 references
/// provider 挂点——此包装保留给后续接线，当前不被 provider 调用。
#[allow(dead_code)]
pub fn references_at_lsp(project: Option<&openidea_plugin::host::Project>, path: &str, at: Position, limit: u32) -> Vec<Location> {
    if let Some(pj) = project {
        if let Ok(mut locs) = pj.lsp_references(path, at, limit) {
            locs.truncate(limit as usize);
            return locs;
        }
    }
    Vec::new()
}

/// LSP-first hover：宿主 hover Markdown（Kotlin server 的签名/文档）；空集
/// / Err 返回 None。Kotlin 文档无自研 hover 落点（hover.rs 只覆盖 yaml 键）。
pub fn hover_at_lsp(project: Option<&openidea_plugin::host::Project>, path: &str, at: Position) -> Option<String> {
    if let Some(pj) = project {
        if let Ok(Some(markdown)) = pj.lsp_hover_info(path, at) {
            return Some(markdown);
        }
    }
    None
}

/// 轻量语法级诊断（宁缺勿滥，只做确定性规则）：
/// 1. `unclosed-block-comment`：`/*` 未闭合（带字符串字面量感知，避免
///    字符串内的 `/*` 误报）。
/// 2. `duplicate-declaration`：同一名字的无缩进顶层声明出现多次（第 2 次
///    起报 Warning；嵌套声明有缩进，不会误伤）。
pub fn check_kotlin(text: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();

    // 块注释配平：感知行注释与字符串字面量。
    let mut block_open: Option<(u32, u32)> = None; // (line, col) of the outermost /*
    let mut in_string = false;
    for (line_no, line) in text.lines().enumerate() {
        let line_no = line_no as u32;
        let bytes = line.as_bytes();
        let mut i = 0usize;
        let mut escaped = false;
        while i < bytes.len() {
            if escaped {
                escaped = false;
                i += 1;
                continue;
            }
            match bytes[i] {
                b'\\' if in_string => escaped = true,
                b'"' => in_string = !in_string,
                b'/' if !in_string && i + 1 < bytes.len() && bytes[i + 1] == b'/' => break, // 行注释
                b'/' if !in_string && i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                    if block_open.is_none() {
                        block_open = Some((line_no, line[..i].chars().map(|c| c.len_utf16() as u32).sum()));
                    }
                    i += 1;
                }
                b'*' if !in_string && i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                    block_open = None;
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        // 未闭合到行尾：字符串跨行时下一行仍视作字符串内。
        if in_string && !line.ends_with('\\') {
            in_string = false;
        }
    }
    if let Some((line, col)) = block_open {
        out.push(
            Diagnostic::new(
                Range::new(Position::new(line, col), Position::new(line, col + 2)),
                Severity::Error,
                "块注释未闭合",
            )
            .code("unclosed-block-comment"),
        );
    }

    // 无缩进顶层声明的同名重复。
    let mut seen: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.starts_with([' ', '\t']) {
            continue;
        }
        if let Some((name, _, _)) = decl_after_keyword(line) {
            let count = seen.entry(name.clone()).or_insert(0);
            *count += 1;
            if *count > 1 {
                out.push(
                    Diagnostic::new(
                        Range::new(Position::new(line_no as u32, 0), Position::new(line_no as u32, 1)),
                        Severity::Warning,
                        format!("顶层声明 `{name}` 重复"),
                    )
                    .code("duplicate-declaration"),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::indexing::Document as IndexDocument;
    use openidea_plugin::mock::MockHost;

    const SAMPLE: &str = "class Greeter {\n    fun greet() {\n        println(greet)\n    }\n}\nfun main() {\n    val g = Greeter()\n    g.greet()\n}\n";

    fn doc(text: &str) -> IndexDocument {
        IndexDocument { path: "/proj/app/src/Main.kt".into(), text: text.into(), symbols: Vec::new() }
    }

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
    fn index_produces_definitions_and_references() {
        let edges = index(&doc(SAMPLE));
        let def_keys: Vec<&str> = edges.definitions.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(def_keys, vec!["kt:Greeter", "kt:greet", "kt:main"]);
        // 引用：`println(greet)` 里的 greet、`Greeter()` 与 `g.greet()` 调用。
        assert!(edges.references.iter().any(|a| a.key == "kt:greet" && a.range.start.line == 2));
        assert!(edges.references.iter().any(|a| a.key == "kt:Greeter" && a.range.start.line == 6));
        assert!(edges.references.iter().any(|a| a.key == "kt:greet" && a.range.start.line == 7));
        // 声明行本身不算引用。
        assert!(!edges.references.iter().any(|a| a.range == edges.definitions[0].range));
        assert!(edges.aliases.is_empty());
        assert!(edges.markers.is_empty());
    }

    #[test]
    fn index_over_limit_yields_empty_edges() {
        // 4097 个声明超出上限 → 整份文档按未索引处理（空边）。
        let mut text = String::new();
        for i in 0..4097 {
            text.push_str(&format!("class C{i}\n"));
        }
        let edges = index(&doc(&text));
        assert!(edges.definitions.is_empty());
        assert!(edges.references.is_empty());
    }

    #[test]
    fn definition_at_hits_known_symbol() {
        let loc = definition_at("/proj/app/src/Main.kt", SAMPLE, Position::new(6, 13)).expect("hit");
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

    #[test]
    fn unclosed_block_comment_is_reported_once() {
        let diags = check_kotlin("/* unterminated\nfun main() {}\n");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-block-comment"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(0, 0));
    }

    #[test]
    fn closed_block_comments_are_clean() {
        assert!(check_kotlin("/* ok */\nfun main() {}\n/* multi\nline */\n").is_empty());
    }

    #[test]
    fn comment_markers_inside_strings_do_not_confuse_the_scan() {
        // 字符串里的 `/*` 不开启注释；行注释里的 `*/` 不关闭。
        let text = "val s = \"/* not a comment\"\n// */\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty());
    }

    #[test]
    fn duplicate_top_level_declarations_warn() {
        let text = "fun dup() {}\nclass Dup {}\nfun dup() {}\n    fun dup() {}\n";
        let diags = check_kotlin(text);
        assert_eq!(diags.len(), 1, "nested (indented) decl must not count: {diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("duplicate-declaration"));
        assert_eq!(diags[0].severity, Severity::Warning);
        assert_eq!(diags[0].range.start.line, 2);
    }

    #[test]
    fn clean_kotlin_has_no_diagnostics() {
        assert!(check_kotlin(SAMPLE).is_empty());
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
        assert_eq!(hover_at_lsp(pj.as_ref(), path, at).as_deref(), Some("**fun** greet(): Unit"));

        // 该位置无 hover → None（Kotlin 文档无自研 hover 落点）。
        let other = Position::new(0, 0);
        assert!(hover_at_lsp(pj.as_ref(), path, other).is_none());
        // 无项目资源 → None，不崩。
        assert!(hover_at_lsp(None, path, at).is_none());
    }

    #[test]
    fn lsp_references_unavailable_yields_empty() {
        // references_at 是 LSP-only 包装（宿主索引图负责 references 边）：
        // 授权可用返回注入结果；不可用/无资源返回空集不崩。
        let mock = MockHost::install().with_capabilities(&["project.read", "code.semantics"]);
        mock_project(&mock, "/ktc-ref-proj");
        let path = "/ktc-ref-proj/src/Main.kt";
        let at = Position::new(6, 13);
        mock.set_lsp_references(
            "/ktc-ref-proj",
            path,
            at,
            vec![Location {
                path: "/ktc-ref-proj/src/Other.kt".into(),
                range: Range::new(Position::new(1, 4), Position::new(1, 9)),
            }],
        );
        let pj = openidea_plugin::host::project_of(path);
        let refs = references_at_lsp(pj.as_ref(), path, at, 50);
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].path, "/ktc-ref-proj/src/Other.kt");
        // 无授权 → 空。
        let mock2 = MockHost::install().with_capabilities(&["project.read"]);
        mock_project(&mock2, "/ktc-ref-proj");
        let pj2 = openidea_plugin::host::project_of(path);
        assert!(references_at_lsp(pj2.as_ref(), path, at, 50).is_empty());
        // 上限裁剪。
        assert!(references_at_lsp(pj.as_ref(), path, at, 0).is_empty());
    }
}
