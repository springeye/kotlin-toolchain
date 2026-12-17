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

// ---- P10-W2D D6-3：references 纯函数核心（Toolchain yaml 侧） ----
//
// 官方对应（ground-truth-editor.md）：`AmperCatalogUsagesSearcher` +
// `AmperEnumUsagesSearcher`。SDK rev 07f28f1 无 ReferencesProvider trait
// （providers.rs 只有 Providers / RenameProvider / HoverProvider …），
// `register_plugin!` 也无 references 臂——接线必须动 lib.rs（Wave 3），
// 这里只交付可独立测试的纯函数核心：
// - [`catalog_key_at`] / [`catalog_key_occurrences`]：$catalog.<key> 引用定位。
// - [`enum_member_usages`]：枚举成员值（如 product.type 的成员）在本文档
//   的全部使用位置。
// - [`references_at`]：光标位置 → 引用位置集（文内 + 调用方注入的跨文件
//   位置；跨文件收集可复用 catalogrefs::catalog_key_refs）。

/// `$catalog.` 前缀（含末尾 `.`）。
#[allow(dead_code)] // D6-3 纯函数先行落位，lib.rs 接线见 report-w2d.md
const CAT_PREFIX: &str = "$catalog.";

/// `$libs.` 前缀（含末尾 `.`）——hover/inlay 同样服务该类引用。
#[allow(dead_code)]
const LIBS_PREFIX: &str = "$libs.";

/// hover 定位的引用前缀全集：官方 AmperCatalogDocumentationTarget 对
/// `$catalog.` 与 `$libs.` 两类引用都给 resolvedCatalogValue。
#[allow(dead_code)]
const REF_PREFIXES: [&str; 2] = [CAT_PREFIX, LIBS_PREFIX];

/// 引用 key 段允许的字符（catalog 键可含点，与 catalogrefs::is_key_char 同义）。
#[allow(dead_code)]
fn is_ref_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'
}

/// 光标处 catalog 引用（`$catalog.<key>` / `$libs.<key>`）的 key 段：
/// `(key, 整段引用 span)`。光标落在前缀内也算命中——引用是整段语义
/// 单元。两种前缀都扫描，光标落在哪段上就返回哪段。
#[allow(dead_code)] // lib.rs references 接线待做（SDK 无 ReferencesProvider）
pub fn catalog_key_at(text: &str, at: Position) -> Option<(String, Range)> {
    let line = text.lines().nth(at.line as usize)?;
    let line_s = line.to_string();
    for prefix in REF_PREFIXES {
        let mut from = 0usize;
        while let Some(pos) = line_s[from..].find(prefix) {
            let start_byte = from + pos;
            let start_col = line_s[..start_byte].chars().count() as u32;
            let prefix_cols = prefix.chars().count() as u32;
            let key_col = start_col + prefix_cols;
            let Some(key) = crate::catalogrefs::ref_key_at(&line_s, key_col) else {
                from = start_byte + 1;
                continue;
            };
            let end_col = key_col + key.encode_utf16().count() as u32;
            if at.character >= start_col && at.character <= end_col {
                return Some((
                    key,
                    Range::new(
                        Position::new(at.line, start_col),
                        Position::new(at.line, end_col),
                    ),
                ));
            }
            from = start_byte + 1;
        }
    }
    None
}

/// 引用起始列处的前缀原文（`"$catalog."` / `"$libs."`）——hover 标题用；
/// 非引用起始列回落 `$catalog.`。
#[allow(dead_code)] // lib.rs hover 标题接线用
pub fn catalog_prefix_at(line: &str, start_col: u32) -> &'static str {
    let mut u16_off = 0u32;
    for (byte_idx, ch) in line.char_indices() {
        if u16_off == start_col {
            let rest = &line[byte_idx..];
            return if rest.starts_with(LIBS_PREFIX) {
                LIBS_PREFIX
            } else {
                CAT_PREFIX
            };
        }
        if u16_off > start_col {
            break;
        }
        u16_off += ch.len_utf16() as u32;
    }
    CAT_PREFIX
}

/// 内置目录引用前缀（官方 BuiltInCatalog 引用语法）。与文件型
/// `$libs.` / `$catalog.` 分列：内置别名无声明文件，definition/hover
/// 走独立路径（内置引用在 catalog 文件里查无此键）。
const BUILTIN_REF_PREFIXES: [&str; 4] = ["$compose.", "$kotlin.", "$ktor.", "$spring."];

/// 光标处内置目录引用：`(alias, prefix, 引用原文 key 段, 整段引用 span)`。
/// alias 为拼回组名的全名（坐标表键）；key 段为引用文本前缀后的原文
/// （hover 标题按引用原文回显）。光标落前缀内也算命中。仅识别
/// BUILTIN_REF_PREFIXES——文件型引用走 [`catalog_key_at`]。key 提取取
/// 前缀后的完整点分别名，与 [`catalog_key_occurrences`] 同口径。
pub fn builtin_ref_at(text: &str, at: Position) -> Option<(String, &'static str, String, Range)> {
    let line = text.lines().nth(at.line as usize)?;
    let line_s = line.to_string();
    for prefix in BUILTIN_REF_PREFIXES {
        let mut from = 0usize;
        while let Some(pos) = line_s[from..].find(prefix) {
            let start_byte = from + pos;
            let start_col = line_s[..start_byte].chars().count() as u32;
            if line_is_comment(&line_s, start_col) {
                from = start_byte + 1;
                continue;
            }
            let after = start_byte + prefix.len();
            let key_s: String = line_s[after..]
                .chars()
                .take_while(|c| is_ref_key_char(*c))
                .collect();
            if key_s.is_empty() {
                from = start_byte + 1;
                continue;
            }
            let end_col =
                start_col + prefix.chars().count() as u32 + key_s.encode_utf16().count() as u32;
            if at.character >= start_col && at.character <= end_col {
                // 引用文本的前缀不含组名（"$compose.uiTooling" 的别名是
                // "compose.uiTooling"）——前缀剥 `$`/`.` 与 key 段拼回全名。
                let base = &prefix[1..prefix.len() - 1];
                let alias = format!("{base}.{key_s}");
                return Some((
                    alias,
                    prefix,
                    key_s,
                    Range::new(
                        Position::new(at.line, start_col),
                        Position::new(at.line, end_col),
                    ),
                ));
            }
            from = start_byte + 1;
        }
    }
    None
}

/// 检查一行自 `col` 之前是否处于 `#` 注释中。引用行允许任意缩进与
/// `- ` 列表前缀；仅注释剔除。
#[allow(dead_code)]
fn line_is_comment(line: &str, col: u32) -> bool {
    let mut u16_off = 0u32;
    for ch in line.chars() {
        if u16_off >= col {
            break;
        }
        if ch == '#' {
            return true;
        }
        u16_off += ch.len_utf16() as u32;
    }
    false
}

/// 文档内全部 `$catalog.<key>` 引用（range 覆盖整段 `$catalog.<key>`，
/// 注释行剔除）。前缀键误配（`ktor` vs `ktor.client`）按完整 key 段
/// 严格相等过滤。
pub fn catalog_key_occurrences(text: &str, key: &str) -> Vec<Range> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let line_s: String = line.to_string();
        let mut from = 0usize;
        while let Some(pos) = line_s[from..].find(CAT_PREFIX) {
            let start_byte = from + pos;
            let start_col = line_s[..start_byte].chars().count() as u32;
            if line_is_comment(&line_s, start_col) {
                from = start_byte + 1;
                continue;
            }
            let after = start_byte + CAT_PREFIX.len();
            let key_s: String = line_s[after..]
                .chars()
                .take_while(|c| is_ref_key_char(*c))
                .collect();
            let key_len = key_s.encode_utf16().count() as u32;
            let end_col = start_col + CAT_PREFIX.chars().count() as u32 + key_len;
            if key_s == key {
                out.push(Range::new(
                    Position::new(idx, start_col),
                    Position::new(idx, end_col),
                ));
            }
            from = start_byte + 1;
        }
    }
    out
}

/// 枚举成员值在文档内的使用位置：行为 `<enum_key>: <member>`（任意缩进，
/// 值全等），range 覆盖值 token。注释行剔除。
#[allow(dead_code)]
pub fn enum_member_usages(text: &str, enum_key: &str, member: &str) -> Vec<Range> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((k, _v)) = trimmed.split_once(':') else {
            continue;
        };
        if k.trim() != enum_key {
            continue;
        }
        let after = trimmed.find(':').unwrap() + 1;
        let rest = &trimmed[after..];
        let lead = rest.len() - rest.trim_start().len();
        let value = rest.trim();
        if value != member {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let start: u32 = line[..indent + after + lead]
            .chars()
            .map(|c| c.len_utf16() as u32)
            .sum();
        let end = start + value.encode_utf16().count() as u32;
        out.push(Range::new(
            Position::new(idx, start),
            Position::new(idx, end),
        ));
    }
    out
}

/// references 主入口：光标处是 `$catalog.<key>` 引用 → 文内全部引用 +
/// `cross_file` 注入位置；光标处是 `product.type` 类枚举成员值 → 文内
/// 全部同值使用 + 注入位置。其余位置返回空集。
///
/// `enum_key`：值 hover 侧判定的枚举键名（本插件当前只用 product.type，
/// 传 "type"）。`cross_file` 由调用方提供（如 catalogrefs::catalog_key_refs
/// 的结果，Wave 3 接线时在 lib.rs 组装）。
#[allow(dead_code)] // lib.rs references 接线待做（SDK 无 ReferencesProvider）
pub fn references_at(
    doc_path: &str,
    text: &str,
    at: Position,
    enum_key: &str,
    cross_file: &[Location],
) -> Vec<Location> {
    let mut ranges: Vec<Range> = Vec::new();
    let mut cursor_range: Option<Range> = None;
    if let Some((key, span)) = catalog_key_at(text, at) {
        cursor_range = Some(span);
        ranges = catalog_key_occurrences(text, &key);
    } else {
        // 枚举成员：光标须落在 `key: member` 的值 token 上且成员合法
        //（合法与否的判定在 hover/调用方；此处按"值全等即用"收集）。
        if let Some(line) = text.lines().nth(at.line as usize) {
            let trimmed = line.trim_start();
            if let Some((k, _v)) = trimmed.split_once(':') {
                let after = trimmed.find(':').unwrap() + 1;
                let rest = &trimmed[after..];
                let lead = rest.len() - rest.trim_start().len();
                let value = rest.trim();
                let indent = line.len() - trimmed.len();
                let base: u32 = line[..indent + after + lead]
                    .chars()
                    .map(|c| c.len_utf16() as u32)
                    .sum();
                let end = base + value.encode_utf16().count() as u32;
                if !value.is_empty()
                    && at.character >= base
                    && at.character <= end
                    && k.trim() == enum_key
                {
                    cursor_range = Some(Range::new(
                        Position::new(at.line, base),
                        Position::new(at.line, end),
                    ));
                    ranges = enum_member_usages(text, enum_key, value);
                }
            }
        }
    }
    let Some(cursor) = cursor_range else {
        return Vec::new();
    };
    let mut out: Vec<Location> = ranges
        .into_iter()
        .map(|r| Location {
            path: doc_path.to_string(),
            range: r,
        })
        .collect();
    for loc in cross_file {
        if !out
            .iter()
            .any(|l| l.path == loc.path && l.range == loc.range)
        {
            out.push(loc.clone());
        }
    }
    // 光标处引用显式并入（防文内扫描遗漏，如行内多引用的边界情况）。
    let here = Location {
        path: doc_path.to_string(),
        range: cursor,
    };
    if !out.contains(&here) {
        out.push(here);
    }
    out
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

    // ---- P10-W2D D6-3：references 纯函数 ----

    const REF_DOC: &str = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - $catalog.ktor.client\n  - module:lib\n  # - $catalog.ktor\n";

    #[test]
    fn catalog_key_at_finds_key_segment_and_prefix() {
        // 行 2：`  - $catalog.ktor`（$ 在列 4，key 段 13..17）。
        let (key, span) = catalog_key_at(REF_DOC, Position::new(2, 15)).expect("key 段内");
        assert_eq!(key, "ktor");
        assert_eq!(span.start, Position::new(2, 4));
        assert_eq!(span.end, Position::new(2, 17));
        // 前缀内（列 5 = `c`）也算命中——整段语义单元。
        let (key2, _) = catalog_key_at(REF_DOC, Position::new(2, 5)).expect("前缀内");
        assert_eq!(key2, "ktor");
        // 非 $catalog 行。
        assert!(catalog_key_at(REF_DOC, Position::new(0, 3)).is_none());
    }

    // $libs. 引用同服务（hover 标题与解析值；AmperCatalogDocumentationTarget
    // 对两类引用都给 resolvedCatalogValue）。
    #[test]
    fn catalog_key_at_covers_libs_prefix() {
        let text = "dependencies:\n  - $libs.androidx.activity.compose\n  - $catalog.ktor\n";
        // 光标在 $libs 键段内（列 10）。
        let (key, span) = catalog_key_at(text, Position::new(1, 10)).expect("$libs key");
        assert_eq!(key, "androidx.activity.compose");
        assert_eq!(span.start, Position::new(1, 4));
        assert_eq!(span.end, Position::new(1, 35));
        // $libs 前缀内（列 6）也算命中。
        let (key2, _) = catalog_key_at(text, Position::new(1, 6)).expect("$libs 前缀内");
        assert_eq!(key2, "androidx.activity.compose");
        // 同行两处引用互不误配：$libs 行的光标返回 $libs 键。
        assert!(catalog_key_at(text, Position::new(1, 10)).is_some());
        // $catalog 行照旧。
        let (key3, _) = catalog_key_at(text, Position::new(2, 10)).expect("$catalog key");
        assert_eq!(key3, "ktor");
    }

    // 引用起始列的前缀原文判定（hover 标题回显）。
    #[test]
    fn catalog_prefix_at_reads_prefix_form() {
        let libs_line = "  - $libs.foo";
        assert_eq!(catalog_prefix_at(libs_line, 4), "$libs.");
        let cat_line = "  - $catalog.bar";
        assert_eq!(catalog_prefix_at(cat_line, 4), "$catalog.");
        // 非引用起始列回落 $catalog.。
        assert_eq!(catalog_prefix_at(libs_line, 0), "$catalog.");
        assert_eq!(catalog_prefix_at(libs_line, 6), "$catalog.");
    }

    #[test]
    fn catalog_key_occurrences_filters_prefix_keys_and_comments() {
        let got = catalog_key_occurrences(REF_DOC, "ktor");
        assert_eq!(got.len(), 1, "ktor.client 与注释行不得混入: {got:?}");
        assert_eq!(got[0].start.line, 2);
        let dotted = catalog_key_occurrences(REF_DOC, "ktor.client");
        assert_eq!(dotted.len(), 1);
        assert_eq!(dotted[0].start.line, 3);
    }

    #[test]
    fn builtin_ref_at_hits_compose_alias_and_prefix() {
        let text =
            "settings:\n  compose:\n    enabled: true\ndependencies:\n  - $compose.uiTooling\n";
        let (alias, prefix, raw_key, span) =
            builtin_ref_at(text, Position::new(4, 15)).expect("key 段内命中");
        assert_eq!(alias, "compose.uiTooling");
        assert_eq!(prefix, "$compose.");
        assert_eq!(raw_key, "uiTooling");
        assert_eq!(span.start, Position::new(4, 4));
        assert_eq!(span.end, Position::new(4, 22));
        // 前缀内也命中。
        assert!(builtin_ref_at(text, Position::new(4, 5)).is_some());
        // 文件型前缀不落入内置识别。
        let libs = "dependencies:\n  - $libs.androidx.activity.compose\n";
        assert!(builtin_ref_at(libs, Position::new(1, 8)).is_none());
        let cat = "dependencies:\n  - $catalog.ktor\n";
        assert!(builtin_ref_at(cat, Position::new(1, 8)).is_none());
        // 普通词不命中。
        assert!(builtin_ref_at("product: jvm/app\n", Position::new(0, 3)).is_none());
    }

    #[test]
    fn builtin_ref_at_reads_kotlin_and_spring_prefixes() {
        let text = "dependencies:\n  - $kotlin.test\n  - $spring.boot.starter.web\n";
        let (alias, prefix, _, _) =
            builtin_ref_at(text, Position::new(1, 8)).expect("$kotlin.test 命中");
        assert_eq!(alias, "kotlin.test");
        assert_eq!(prefix, "$kotlin.");
        let (alias2, prefix2, _, _) =
            builtin_ref_at(text, Position::new(2, 10)).expect("$spring.boot 命中");
        assert_eq!(alias2, "spring.boot.starter.web");
        assert_eq!(prefix2, "$spring.");
    }

    #[test]
    fn enum_member_usages_finds_value_positions() {
        let text = "product:\n  type: jvm/app\nproduct2:\n  type: jvm/app\ntype: jvm/app\n";
        let got = enum_member_usages(text, "type", "jvm/app");
        assert_eq!(got.len(), 3, "三处 type: jvm/app 全收集: {got:?}");
        assert_eq!(got[0].start, Position::new(1, 8));
        assert_eq!(got[2].start.line, 4);
        assert!(enum_member_usages(text, "type", "lib").is_empty());
    }

    #[test]
    fn references_at_catalog_merges_cross_file_and_cursor() {
        let cross = vec![Location {
            path: "/proj/lib/module.yaml".into(),
            range: Range::new(Position::new(5, 4), Position::new(5, 17)),
        }];
        let got = references_at(
            "/proj/app/module.yaml",
            REF_DOC,
            Position::new(2, 15),
            "type",
            &cross,
        );
        // 文内 1 处 + 跨文件 1 处（同位置去重后仍 2）。
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got.iter().any(|l| l.path == "/proj/app/module.yaml"));
        assert!(got.iter().any(|l| l.path == "/proj/lib/module.yaml"));
    }

    #[test]
    fn references_at_enum_value_collects_usages() {
        let text = "product:\n  type: jvm/app\n";
        let got = references_at("/p/module.yaml", text, Position::new(1, 9), "type", &[]);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].range.start, Position::new(1, 8));
        assert_eq!(got[0].range.end, Position::new(1, 15));
    }

    #[test]
    fn references_at_off_target_is_empty() {
        assert!(
            references_at("/p/module.yaml", REF_DOC, Position::new(0, 3), "type", &[]).is_empty()
        );
    }

    #[test]
    fn lsp_references_wrapper_deleted_no_callers() {
        // 裁定（YAGNI，保留防回归）：该 LSP references 包装 dead code 删除后，
        // 源文件里不得再有任何引用（含定义与调用）。needle 动态拼装，避免
        // 测试自身命中；D6-3 的纯函数 references_at / catalog_key_at 均不含
        // `_lsp` 后缀，不与本守卫冲突。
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
