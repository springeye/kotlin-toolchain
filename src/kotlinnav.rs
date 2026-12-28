//! Kotlin 源码识别（P10 移除面后保留面：definition / hover 的自研正则路线）。
//!
//! - `declarations`：扫描 `class/interface/object/fun Name` 声明（名字 + span）。
//! - `definition_at`：`at` 位置的词命中本文件已知声明 → 定义 location。
//! - `check_kotlin`：轻量语法级诊断（P10 移除后已于 2026-12-27 恢复，
//!   2026-12-28 扩充）：未闭合块注释 / 未闭合字符串（含跨行 raw 字符串）/
//!   未闭合字符字面量 / 括号不配对（均 Error）与无缩进顶层声明重复
//!   （Warning），纯词法/逐行扫描；字符串模板 `${...}` 内的表达式按代码
//!   配平，注释与字面量内容不参与判定。
//! - LSP-first 包装（`definition_at_lsp` / `hover_at_lsp`）见下方。

use openidea_plugin::{Diagnostic, Location, Position, Range, Severity};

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

/// 声明种类：`fun interface F` 属于类型声明（Type），普通 `fun` 属于函数
/// 声明（Fun，重载需比较参数列表）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeclKind {
    Fun,
    Type,
}

/// 关键字后跟的名字：`class Foo` / `interface Foo` / `object Foo` /
/// `fun bar`。行内从 `from` 字节起找第一个整词关键字的下一位标识符。
fn decl_after_keyword_kind(line: &str) -> Option<(String, usize, usize, DeclKind)> {
    const KEYWORDS: [&str; 4] = ["class", "interface", "object", "fun"];
    let words = words_on_line(line);
    for (idx, (word, _, _)) in words.iter().enumerate() {
        if !KEYWORDS.contains(&word.as_str()) {
            continue;
        }
        // 关键字必须整词出现（words_on_line 已保证）；取其后第一个非关键
        // 字的词为名字（`fun interface F` → F），泛型 `Name<T>` 取裸名。
        let kind = if word.as_str() == "fun"
            && words
                .get(idx + 1)
                .is_some_and(|(w, _, _)| w.as_str() == "interface")
        {
            DeclKind::Type
        } else if word.as_str() == "fun" {
            DeclKind::Fun
        } else {
            DeclKind::Type
        };
        for (name, ns, ne) in words.iter().skip(idx + 1) {
            if KEYWORDS.contains(&name.as_str()) {
                continue;
            }
            return Some((name.clone(), *ns, *ne, kind));
        }
        return None;
    }
    None
}

/// 关键字后跟的名字：`class Foo` / `interface Foo` / `object Foo` /
/// `fun bar`。行内从 `from` 字节起找第一个整词关键字的下一位标识符。
fn decl_after_keyword(line: &str) -> Option<(String, usize, usize)> {
    decl_after_keyword_kind(line).map(|(name, start, end, _)| (name, start, end))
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

/// 逐行切分（去掉行尾 `\r`），行号与 `str::lines()` 对常规文件一致。
fn source_lines(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

/// 词法扫描状态：块注释（可嵌套）与 raw 字符串可跨行；普通字符串/字符
/// 字面量与行注释在行内消费。
enum LexState {
    Normal,
    BlockComment {
        depth: u32,
        open_line: u32,
        open_col: u32,
    },
    /// raw 字符串可跨行；记录起始 `"""` 位置用于文件尾未闭合报告。
    RawString {
        open_line: u32,
        open_col: u32,
    },
}

/// 括号配平事件：开/闭括号（`()[]{}`）及其位置（行、UTF-16 列）。只在
/// 代码语境（含字符串模板 `${...}` 内的表达式）产生；注释与字面量内容
/// 不产生。
enum DelimEvent {
    Open(u8, u32, u32),
    Close(u8, u32, u32),
}

/// 一条待上报的词法诊断：定位（行、UTF-16 列）、range 宽度、code 与
/// 完整 message。
struct LexDiag {
    line: u32,
    col: u32,
    len: u32,
    code: &'static str,
    message: String,
}

/// 字节下标 → UTF-16 列（与行内其他定位口径一致）。
fn col_of(line: &str, byte_idx: usize) -> u32 {
    line[..byte_idx].chars().map(|c| c.len_utf16() as u32).sum()
}

/// 从 `start`（已越过开头的 `"""`）扫描行内 raw 字符串，返回闭合引号串
/// 之后的最开下标；行尾仍未闭合返回 `None`。连续引号串 ≥3 视为闭合
/// （Kotlin 语义：最后 3 个引号是分隔符、前 n-3 个是内容），避免
/// `"""a""""` 被误报。
fn scan_raw_oneline(bytes: &[u8], buf: &mut [u8], start: usize) -> Option<usize> {
    let mut i = start + 3;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut j = i;
            while j < bytes.len() && bytes[j] == b'"' {
                j += 1;
            }
            for b in &mut buf[i..j] {
                *b = b' ';
            }
            if j - i >= 3 {
                return Some(j);
            }
            i = j;
        } else {
            buf[i] = b' ';
            i += 1;
        }
    }
    None
}

/// 从 `start`（`'` 的位置）扫描字符字面量（`\\x` 转义跳过下一字节），
/// 返回闭引号之后的最开下标；行尾未闭合返回 `Err`（Kotlin 字符字面量
/// 不跨行）。
fn scan_char_literal(bytes: &[u8], buf: &mut [u8], start: usize) -> Result<usize, ()> {
    buf[start] = b' ';
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            buf[i] = b' ';
            i += 1;
            if i < bytes.len() {
                buf[i] = b' ';
                i += 1;
            }
            continue;
        }
        let closing = bytes[i] == b'\'';
        buf[i] = b' ';
        i += 1;
        if closing {
            return Ok(i);
        }
    }
    Err(())
}

/// 从 `start`（`"` 的位置）扫描普通字符串到行内闭合。返回闭合引号之后
/// 的最开下标；到行尾仍未闭合（含 `${` 模板未闭合）返回 `Err`——Kotlin
/// 普通字符串不跨行。`Err` 时把本次字符串期间入账的括号事件整体回退：
/// 未闭合字符串内部的括号不再重复报。
fn scan_normal_string(
    line: &str,
    bytes: &[u8],
    buf: &mut [u8],
    start: usize,
    line_no: u32,
    events: &mut Vec<DelimEvent>,
) -> Result<usize, ()> {
    let ev_base = events.len();
    buf[start] = b' ';
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                buf[i] = b' ';
                i += 1;
                if i < bytes.len() {
                    buf[i] = b' ';
                    i += 1;
                }
            }
            b'"' => {
                buf[i] = b' ';
                return Ok(i + 1);
            }
            b'$' if i + 1 < bytes.len() && bytes[i + 1] == b'{' => {
                buf[i] = b' ';
                buf[i + 1] = b' ';
                events.push(DelimEvent::Open(b'{', line_no, col_of(line, i + 1)));
                match scan_template_code(line, bytes, buf, i + 2, line_no, events) {
                    Ok(next) => i = next,
                    Err(()) => {
                        events.truncate(ev_base);
                        return Err(());
                    }
                }
            }
            _ => {
                buf[i] = b' ';
                i += 1;
            }
        }
    }
    events.truncate(ev_base);
    Err(())
}

/// 扫描字符串模板 `${ ... }` 内的表达式（`start` 指向 `{` 之后）。表达式
/// 按"代码"处理：配平的花括号事件照常入账（含模板自身的一对），嵌套
/// 字符串/字符字面量/单行 raw 字符串/块注释（可嵌套）按各自规则消费。
/// 返回模板闭 `}` 之后的最开下标；行尾模板未闭合返回 `Err`，并把本模板
/// 期间入账的括号事件（含 `${` 自身）回退。
fn scan_template_code(
    line: &str,
    bytes: &[u8],
    buf: &mut [u8],
    start: usize,
    line_no: u32,
    events: &mut Vec<DelimEvent>,
) -> Result<usize, ()> {
    let ev_base = events.len() - 1; // `${` 的 Open 事件一并回退
    let mut depth = 1usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                buf[i] = b' ';
                events.push(DelimEvent::Open(b'{', line_no, col_of(line, i)));
                depth += 1;
                i += 1;
            }
            b'}' => {
                buf[i] = b' ';
                events.push(DelimEvent::Close(b'}', line_no, col_of(line, i)));
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Ok(i);
                }
            }
            b'"' if i + 2 < bytes.len() && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' => {
                // 模板内不能跨行，raw 字符串只按单行扫描。
                match scan_raw_oneline(bytes, buf, i) {
                    Some(next) => i = next,
                    None => {
                        events.truncate(ev_base);
                        return Err(());
                    }
                }
            }
            b'"' => match scan_normal_string(line, bytes, buf, i, line_no, events) {
                Ok(next) => i = next,
                Err(()) => {
                    events.truncate(ev_base);
                    return Err(());
                }
            },
            b'\'' => match scan_char_literal(bytes, buf, i) {
                Ok(next) => i = next,
                Err(()) => {
                    events.truncate(ev_base);
                    return Err(());
                }
            },
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                // 模板表达式内允许块注释（可嵌套）；未闭合按整串未闭合。
                let mut d = 1u32;
                buf[i] = b' ';
                buf[i + 1] = b' ';
                i += 2;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                        d += 1;
                        buf[i] = b' ';
                        buf[i + 1] = b' ';
                        i += 2;
                    } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                        d -= 1;
                        buf[i] = b' ';
                        buf[i + 1] = b' ';
                        i += 2;
                        if d == 0 {
                            closed = true;
                            break;
                        }
                    } else {
                        buf[i] = b' ';
                        i += 1;
                    }
                }
                if !closed {
                    events.truncate(ev_base);
                    return Err(());
                }
            }
            b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                // 行注释吞掉行尾：模板必然未闭合，整串按未闭合报。
                events.truncate(ev_base);
                return Err(());
            }
            _ => {
                buf[i] = b' ';
                i += 1;
            }
        }
    }
    events.truncate(ev_base);
    Err(())
}

/// 括号事件配平，返回不配对的诊断（未排序）。栈中剩余的开括号报
/// `unclosed-delimiter`；找不到可配对开括号的闭括号报
/// `unmatched-delimiter`；交叉嵌套（如 `{ ( }`）按最近可配对者结算，
/// 其上的悬空开括号逐个报。
fn resolve_delimiters(events: &[DelimEvent]) -> Vec<LexDiag> {
    let mut stack: Vec<(u8, u32, u32)> = Vec::new();
    let mut out = Vec::new();
    for ev in events {
        match *ev {
            DelimEvent::Open(c, l, col) => stack.push((c, l, col)),
            DelimEvent::Close(c, l, col) => {
                let want = match c {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                match stack.iter().rposition(|(oc, _, _)| *oc == want) {
                    Some(pos) => {
                        for (oc, ol, ocol) in stack.drain(pos + 1..) {
                            out.push(LexDiag {
                                line: ol,
                                col: ocol,
                                len: 1,
                                code: "unclosed-delimiter",
                                message: format!("Unclosed delimiter `{}`", oc as char),
                            });
                        }
                        stack.pop();
                    }
                    None => out.push(LexDiag {
                        line: l,
                        col,
                        len: 1,
                        code: "unmatched-delimiter",
                        message: format!("Unmatched closing `{}`", c as char),
                    }),
                }
            }
        }
    }
    for (oc, ol, ocol) in stack {
        out.push(LexDiag {
            line: ol,
            col: ocol,
            len: 1,
            code: "unclosed-delimiter",
            message: format!("Unclosed delimiter `{}`", oc as char),
        });
    }
    out
}

/// 一次词法扫描的产出：两类跨行状态的文件尾残留位置、行内未闭合
/// 字面量与括号不配对诊断、以及每行净化文本（供声明扫描使用）。
struct LexScan {
    unclosed_block: Option<(u32, u32)>,
    unclosed_raw_string: Option<(u32, u32)>,
    diags: Vec<LexDiag>,
    cleaned: Vec<Option<String>>,
}

/// 扫描整份 Kotlin 源码，返回：
/// - 最外层未闭合块注释的起始 `(line, utf16_col)`（已闭合或无则 `None`）；
/// - 文件尾仍未闭合的 raw 字符串起始 `"""` 位置（无则 `None`）；
/// - 字面量未闭合（普通字符串/字符字面量在行尾未闭合）与括号不配对
///   诊断（未排序）；
/// - 每行的"净化"文本：行注释、块注释、字符串/字符字面量与 raw 字符串
///   内容替换为空格（字节长度不变，名字/列号仍可定位）。**行首已处于
///   块注释或 raw 字符串内部的行**返回 `None`（该行不参与声明扫描）。
fn lex_kotlin(text: &str) -> LexScan {
    let mut state = LexState::Normal;
    let mut diags: Vec<LexDiag> = Vec::new();
    let mut events: Vec<DelimEvent> = Vec::new();
    let mut out = Vec::new();
    for (line_no, line) in source_lines(text).into_iter().enumerate() {
        let line_no = line_no as u32;
        let hidden_line = !matches!(state, LexState::Normal);
        let bytes = line.as_bytes();
        let mut buf = bytes.to_vec();
        let mut i = 0usize;
        while i < bytes.len() {
            match state {
                LexState::BlockComment { ref mut depth, .. } => {
                    if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                        *depth += 1;
                        buf[i] = b' ';
                        buf[i + 1] = b' ';
                        i += 2;
                    } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                        *depth -= 1;
                        buf[i] = b' ';
                        buf[i + 1] = b' ';
                        i += 2;
                        if *depth == 0 {
                            state = LexState::Normal;
                        }
                    } else {
                        buf[i] = b' ';
                        i += 1;
                    }
                }
                LexState::RawString { .. } => {
                    if bytes[i] == b'"' {
                        // 连续引号串 ≥3 视为闭合（Kotlin 语义：最后 3 个
                        // 是分隔符、前面的引号是内容）；内容全部空格化。
                        let mut j = i;
                        while j < bytes.len() && bytes[j] == b'"' {
                            j += 1;
                        }
                        for b in &mut buf[i..j] {
                            *b = b' ';
                        }
                        if j - i >= 3 {
                            state = LexState::Normal;
                        }
                        i = j;
                    } else {
                        buf[i] = b' ';
                        i += 1;
                    }
                }
                LexState::Normal => match bytes[i] {
                    b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'/' => {
                        for b in &mut buf[i..] {
                            *b = b' ';
                        }
                        i = bytes.len();
                    }
                    b'/' if i + 1 < bytes.len() && bytes[i + 1] == b'*' => {
                        let col = line[..i].chars().map(|c| c.len_utf16() as u32).sum::<u32>();
                        buf[i] = b' ';
                        buf[i + 1] = b' ';
                        i += 2;
                        state = LexState::BlockComment {
                            depth: 1,
                            open_line: line_no,
                            open_col: col,
                        };
                    }
                    b'"' => {
                        if i + 2 < bytes.len() && bytes[i + 1] == b'"' && bytes[i + 2] == b'"' {
                            // raw 字符串可跨行，内部不处理转义。
                            let col = col_of(line, i);
                            buf[i] = b' ';
                            buf[i + 1] = b' ';
                            buf[i + 2] = b' ';
                            i += 3;
                            state = LexState::RawString {
                                open_line: line_no,
                                open_col: col,
                            };
                        } else {
                            // 普通字符串不跨行；`\\` 转义跳过下一字节，
                            // `${` 模板按代码扫描（见 scan_normal_string）。
                            let col = col_of(line, i);
                            match scan_normal_string(line, bytes, &mut buf, i, line_no, &mut events)
                            {
                                Ok(next) => i = next,
                                Err(()) => {
                                    diags.push(LexDiag {
                                        line: line_no,
                                        col,
                                        len: 1,
                                        code: "unclosed-string-literal",
                                        message: String::from("Unclosed string literal"),
                                    });
                                    i = bytes.len();
                                }
                            }
                        }
                    }
                    b'\'' => {
                        // 字符字面量不跨行；未闭合（含行尾悬空 `'`）报错。
                        let col = col_of(line, i);
                        match scan_char_literal(bytes, &mut buf, i) {
                            Ok(next) => i = next,
                            Err(()) => {
                                diags.push(LexDiag {
                                    line: line_no,
                                    col,
                                    len: 1,
                                    code: "unclosed-char-literal",
                                    message: String::from("Unclosed character literal"),
                                });
                                i = bytes.len();
                            }
                        }
                    }
                    b'(' | b'[' | b'{' => {
                        events.push(DelimEvent::Open(bytes[i], line_no, col_of(line, i)));
                        i += 1;
                    }
                    b')' | b']' | b'}' => {
                        events.push(DelimEvent::Close(bytes[i], line_no, col_of(line, i)));
                        i += 1;
                    }
                    _ => i += 1,
                },
            }
        }
        if hidden_line {
            out.push(None);
        } else {
            // 注释/字符串被替换为空格（ASCII 字节），其余字节保持原 UTF-8。
            out.push(Some(
                String::from_utf8(buf).unwrap_or_else(|_| String::new()),
            ));
        }
    }
    let unclosed_block = if let LexState::BlockComment {
        open_line,
        open_col,
        ..
    } = state
    {
        Some((open_line, open_col))
    } else {
        None
    };
    let unclosed_raw_string = if let LexState::RawString {
        open_line,
        open_col,
    } = state
    {
        Some((open_line, open_col))
    } else {
        None
    };
    diags.extend(resolve_delimiters(&events));
    LexScan {
        unclosed_block,
        unclosed_raw_string,
        diags,
        cleaned: out,
    }
}

/// 函数声明的参数列表（空白归一化：去掉全部空白）。找不到成对括号（例如参数
/// 列表跨行）返回 `None`——不确定的写法宁可不报重复。
fn normalized_fun_params(line: &str, name_end: usize) -> Option<String> {
    let rest = line.get(name_end..)?;
    let open_rel = rest.find('(')?;
    let open = name_end + open_rel;
    let bytes = line.as_bytes();
    let mut depth = 0u32;
    let mut close = None;
    for (j, b) in bytes.iter().enumerate().skip(open) {
        match *b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(j);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let params: String = line[open + 1..close]
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    Some(params)
}

/// 轻量语法级诊断（插件自有离线兜底，宁缺勿滥，只做确定性高的规则）：
/// 1. `unclosed-block-comment`（Error）：`/* ... */` 到文件结束仍未闭合，在
///    最外层 `/*` 起始处报一条（range 覆盖 `/*` 两列）。注释可嵌套；行注释、
///    普通字符串、字符字面量、raw 字符串（可跨行）内的标记忽略。
/// 2. `unclosed-string-literal`（Error）：普通字符串到行尾未闭合（起始 `"`
///    处报）；raw 字符串 `"""` 到文件结束未闭合（起始 `"""` 处报，range 覆盖
///    三列）。结尾引号连串按 Kotlin 语义（最后 3 个引号闭合，如
///    `"""a""""` 的内容是 `a"`），避免多余引号误报。
/// 3. `unclosed-char-literal`（Error）：`'...'` 到行尾未闭合（起始 `'` 处报）。
/// 4. `unclosed-delimiter` / `unmatched-delimiter`（Error）：`()[]{}` 嵌套
///    不配对——到文件结束仍开着的开括号在起始处报；无处配对的多余闭括号
///    在该闭括号处报；交叉嵌套按最近可配对者结算其上的悬空开括号。只统计
///    代码 token：注释与字面量内容不计；字符串模板 `${...}` 内的表达式按
///    代码配平（嵌套字符串/字符/raw 字符串正确处理）。未闭合字符串内部的
///    括号不重复报（同一根因只报未闭合字符串）。
/// 5. `duplicate-declaration`（Warning）：无缩进的顶层声明重名，从第 2 次起
///    报。类型声明（class/interface/object，含 `fun interface`）同名即重复；
///    `fun` 仅当名字与空白归一化后的参数列表都相同才重复（合法重载不报）。
///    块注释或 raw 字符串内部的行、行注释与字符串里的假声明不参与判定。
pub fn check_kotlin(text: &str) -> Vec<Diagnostic> {
    let scan = lex_kotlin(text);
    let mut lex: Vec<LexDiag> = Vec::new();
    if let Some((line, col)) = scan.unclosed_block {
        lex.push(LexDiag {
            line,
            col,
            len: 2,
            code: "unclosed-block-comment",
            message: String::from("Unclosed block comment"),
        });
    }
    if let Some((line, col)) = scan.unclosed_raw_string {
        lex.push(LexDiag {
            line,
            col,
            len: 3,
            code: "unclosed-string-literal",
            message: String::from("Unclosed string literal"),
        });
    }
    lex.extend(scan.diags);
    lex.sort_by_key(|d| (d.line, d.col));
    let mut out: Vec<Diagnostic> = lex
        .into_iter()
        .map(|d| {
            Diagnostic::new(
                Range::new(
                    Position::new(d.line, d.col),
                    Position::new(d.line, d.col + d.len),
                ),
                Severity::Error,
                d.message,
            )
            .code(d.code)
        })
        .collect();

    let originals = source_lines(text);
    let mut seen_types: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut seen_funs: std::collections::HashSet<(String, String)> =
        std::collections::HashSet::new();
    for (idx, original) in originals.iter().enumerate() {
        if original.starts_with([' ', '\t']) {
            continue;
        }
        let Some(Some(cleaned_line)) = scan.cleaned.get(idx) else {
            continue; // 行内处于块注释/raw 字符串，默认不扫描
        };
        let Some((name, _start, end, kind)) = decl_after_keyword_kind(cleaned_line) else {
            continue;
        };
        let duplicate = match kind {
            DeclKind::Type => !seen_types.insert(name.clone()),
            DeclKind::Fun => {
                let Some(params) = normalized_fun_params(cleaned_line, end) else {
                    continue;
                };
                !seen_funs.insert((name.clone(), params))
            }
        };
        if duplicate {
            let line_no = idx as u32;
            out.push(
                Diagnostic::new(
                    Range::new(Position::new(line_no, 0), Position::new(line_no, 1)),
                    Severity::Warning,
                    format!("Duplicate top-level declaration `{name}`"),
                )
                .code("duplicate-declaration"),
            );
        }
    }
    out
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

    // ---- Kotlin 语法诊断（2026-12-27 恢复并加固） ----

    #[test]
    fn unclosed_block_comment_is_reported_once() {
        let diags = check_kotlin("/* unterminated\nfun main() {}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-block-comment"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(0, 0));
        assert_eq!(diags[0].range.end, Position::new(0, 2));
        assert_eq!(diags[0].message, "Unclosed block comment");
    }

    #[test]
    fn unclosed_nested_block_comment_reports_outermost_start() {
        // 两个 `/*` 只报最外层一条；位置为最外层 `/*` 的两列。
        let diags = check_kotlin("val a = 1\n    /* outer /* inner */\nval b = 2\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-block-comment"));
        assert_eq!(diags[0].range.start, Position::new(1, 4));
        assert_eq!(diags[0].range.end, Position::new(1, 6));
    }

    #[test]
    fn closed_block_comments_are_clean() {
        assert!(check_kotlin("/* ok */\nfun main() {}\n/* multi\nline */\n").is_empty());
        // 嵌套块注释：`/* a /* b */ c */` 已闭合，不得把内层 `*/` 当归零。
        assert!(check_kotlin("/* a /* b */ c */\nfun main() {}\n").is_empty());
        // 注释符出现在行注释里被忽略。
        assert!(check_kotlin("// /* not open\n// */ not close\nfun main() {}\n").is_empty());
        // 字符字面量与普通字符串（含转义）里的标记不影响配平。
        let text =
            "val a = '/'\nval b = '*'\nval c = '\\''\nval s = \"a \\\" /* b\"\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn comment_markers_inside_strings_do_not_confuse_the_scan() {
        // 字符串里的 `/*` 不开启注释；行注释里的 `*/` 不关闭。
        let text = "val s = \"/* not a comment\"\n// */\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty());
        // raw 字符串可跨行：内部 `/*` `//` `*/` 与单个 `"` 均为内容。
        let raw = "val s = \"\"\"\n/* not a comment\n// still string \" quote\n*/\n\"\"\"\nfun main() {}\n";
        assert!(check_kotlin(raw).is_empty(), "{:?}", check_kotlin(raw));
        // `""` 空串后跟正常字符，与 `"""` raw 字符串正确区分。
        let empty = "val a = \"\"\nval b = \"\" + \"/*\"\nval c = \"\"\"ok\"\"\"\nfun main() {}\n";
        assert!(check_kotlin(empty).is_empty(), "{:?}", check_kotlin(empty));
    }

    #[test]
    fn duplicate_top_level_declarations_warn() {
        let text = "fun dup() {}\nclass Dup {}\nfun dup() {}\n    fun dup() {}\n";
        let diags = check_kotlin(text);
        assert_eq!(
            diags.len(),
            1,
            "nested (indented) decl must not count: {diags:?}"
        );
        assert_eq!(diags[0].code.as_deref(), Some("duplicate-declaration"));
        assert_eq!(diags[0].severity, Severity::Warning);
        assert_eq!(diags[0].range.start, Position::new(2, 0));
        assert_eq!(diags[0].range.end, Position::new(2, 1));
        assert_eq!(diags[0].message, "Duplicate top-level declaration `dup`");
    }

    #[test]
    fn duplicate_reports_each_repeat_from_second() {
        let text =
            "sealed class Foo\nenum class Foo\ndata class Foo\nfun interface F\nfun interface F\n";
        let diags = check_kotlin(text);
        assert_eq!(diags.len(), 3, "{diags:?}");
        let lines: Vec<u32> = diags.iter().map(|d| d.range.start.line).collect();
        assert_eq!(lines, vec![1, 2, 4]);
        assert!(
            diags
                .iter()
                .all(|d| d.code.as_deref() == Some("duplicate-declaration"))
        );
        assert!(diags[0].message.contains("`Foo`"), "{}", diags[0].message);
        assert!(diags[2].message.contains("`F`"), "{}", diags[2].message);
        // 前导块注释后的真实声明仍参与判定（列位置不受空格化影响）。
        let commented = "/* note */ class Bar {}\n/* again */ class Bar {}\n";
        let diags = check_kotlin(commented);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].range.start.line, 1);
    }

    #[test]
    fn overloads_with_different_parameters_are_not_duplicates() {
        let text = "fun foo(a: Int) {}\nfun foo(a: String) {}\nprivate fun foo() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn duplicate_fun_requires_same_normalized_parameter_list() {
        let text = "fun foo(a: Int) {}\nfun foo( a:  Int ) {}\nfun foo(a: String) {}\n";
        let diags = check_kotlin(text);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("duplicate-declaration"));
        assert_eq!(diags[0].range.start.line, 1);
        assert!(diags[0].message.contains("`foo`"), "{}", diags[0].message);
    }

    #[test]
    fn comment_and_raw_string_fake_declarations_are_ignored() {
        let text = "/*\nclass Foo\n*/\nval s = \"\"\"\nclass Foo\n\"\"\"\n// class Foo\nval t = \"class Foo\"\nclass Foo {}\nclass Foo {}\n";
        let diags = check_kotlin(text);
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].range.start.line, 9);
        assert_eq!(diags[0].code.as_deref(), Some("duplicate-declaration"));
    }

    #[test]
    fn clean_kotlin_has_no_diagnostics() {
        assert!(check_kotlin(SAMPLE).is_empty());
        let chinese = "class 问候 {\n    fun 你好(名字: String) {\n        println(\"你好，$名字\")\n    }\n}\nfun 主函数() {}\n";
        assert!(
            check_kotlin(chinese).is_empty(),
            "{:?}",
            check_kotlin(chinese)
        );
        let diags = check_kotlin("class 问候\nclass 问候\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert!(diags[0].message.contains("`问候`"), "{}", diags[0].message);
    }

    // ---- 离线词法诊断扩充（2026-12-28）：未闭合字符串/字符/括号配平 ----

    #[test]
    fn unclosed_normal_string_is_reported_at_opening_quote() {
        let diags = check_kotlin("val s = \"abc\nfun main() {}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-string-literal"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(0, 8));
        assert_eq!(diags[0].range.end, Position::new(0, 9));
    }

    #[test]
    fn closed_and_escaped_strings_are_clean() {
        let text = "val a = \"it's ok\"\nval b = \"a \\\" b\"\nval c = \"\\\\\"\nval d = \"${'$'}\"\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn unclosed_raw_string_is_reported_at_opening_triple() {
        let diags = check_kotlin("val s = \"\"\"\nmulti\nline\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-string-literal"));
        assert_eq!(diags[0].range.start, Position::new(0, 8));
        assert_eq!(diags[0].range.end, Position::new(0, 11));
    }

    #[test]
    fn raw_string_trailing_quotes_follow_kotlin_rule() {
        // `"""x"""`、`"""y""""`（内容 y"）、`"""z"""""`（内容 z""）均合法。
        let text = "val a = \"\"\"x\"\"\"\nval b = \"\"\"y\"\"\"\"\nval c = \"\"\"z\"\"\"\"\"\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn unclosed_char_literal_is_reported() {
        let diags = check_kotlin("val c = 'a\nfun main() {}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-char-literal"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(0, 8));
        // 行尾悬空 `'` 也只报一条。
        let diags2 = check_kotlin("val f = 1 '\n");
        assert_eq!(diags2.len(), 1, "{diags2:?}");
        assert_eq!(diags2[0].code.as_deref(), Some("unclosed-char-literal"));
    }

    #[test]
    fn char_literal_forms_are_clean() {
        let text = "val a = 'x'\nval b = '\\n'\nval c = '\\u1234'\nval d = '\\''\nval e = '\\\\'\nval f = '\"'\nval g = ' '\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn unclosed_delimiter_reports_at_opening() {
        let diags = check_kotlin("fun main() {\n    f(1, 2\n}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-delimiter"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(1, 5));
        // 多层未闭合逐个报。
        let diags2 = check_kotlin("val x = f(g(\n");
        let codes: Vec<&str> = diags2.iter().map(|d| d.code.as_deref().unwrap()).collect();
        assert_eq!(
            codes,
            vec!["unclosed-delimiter", "unclosed-delimiter"],
            "{diags2:?}"
        );
    }

    #[test]
    fn unmatched_closing_delimiter_reports_at_closer() {
        let diags = check_kotlin("fun main() {}\n}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unmatched-delimiter"));
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].range.start, Position::new(1, 0));
        assert_eq!(diags[0].message, "Unmatched closing `}`");
    }

    #[test]
    fn cross_nested_delimiters_report_hanging_opens() {
        // `{ ( } )`：`}` 配到 `{`，其上的 `(` 报 unclosed；随后的 `)` 报 unmatched。
        let diags = check_kotlin("{ ( } )\n");
        assert_eq!(diags.len(), 2, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-delimiter"));
        assert_eq!(diags[0].range.start, Position::new(0, 2));
        assert_eq!(diags[1].code.as_deref(), Some("unmatched-delimiter"));
        assert_eq!(diags[1].range.start, Position::new(0, 6));
    }

    #[test]
    fn delimiters_inside_literals_and_comments_are_ignored() {
        let text = "/* ) ( } */\n// }\nval s = \"})\"\nval c = '}'\nval r = \"\"\"\n} ( )\n\"\"\"\nfun main() {}\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
    }

    #[test]
    fn string_templates_balance_as_code() {
        let text = "val a = \"x ${f(\"y\")} z\"\nval b = \"${list.map { it }}\"\nval c = \"${ \"}\" }\"\nfun main() { println(\"${g(1)}\") }\n";
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
        // 模板表达式里的假声明（`Foo::class`）不进 duplicate-declaration。
        let diags = check_kotlin(
            "val d = \"${Foo::class.simpleName}\"\nval e = \"${Bar::class.simpleName}\"\n",
        );
        assert!(diags.is_empty(), "{diags:?}");
    }

    #[test]
    fn unclosed_string_suppresses_inner_delimiter_cascade() {
        // `${` 开到行尾：只报未闭合字符串，模板内的 `{`/`(` 不再单独报。
        let diags = check_kotlin("val s = \"${f(1\nfun main() {}\n");
        assert_eq!(diags.len(), 1, "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-string-literal"));
    }

    #[test]
    fn mixed_error_lines_are_sorted_by_position() {
        let diags = check_kotlin("val c = 'a\nval s = \"b\n");
        let lines: Vec<u32> = diags.iter().map(|d| d.range.start.line).collect();
        assert_eq!(lines, vec![0, 1], "{diags:?}");
        assert_eq!(diags[0].code.as_deref(), Some("unclosed-char-literal"));
        assert_eq!(diags[1].code.as_deref(), Some("unclosed-string-literal"));
    }

    #[test]
    fn legitimate_kotlin_sample_has_no_new_diagnostics() {
        let text = concat!(
            "@file:Suppress(\"unused\")\n",
            "package demo\n",
            "\n",
            "import kotlin.math.abs\n",
            "\n",
            "/** 文档注释：/* 嵌套 */ 正常 */\n",
            "class Greeter<T>(private val prefix: String) {\n",
            "    fun greet(name: String): String {\n",
            "        val raw = \"\"\"\n",
            "        |hello (name) { [x] }\n",
            "        |\"quote\" and 'apos'\n",
            "        \"\"\".trimMargin()\n",
            "        return \"$prefix, ${name.uppercase()} (${abs(-1)})\"\n",
            "    }\n",
            "}\n",
            "\n",
            "fun main() {\n",
            "    val g = Greeter<String>(\"Hi\")\n",
            "    val items = listOf(1, 2, 3).map { it * 2 }\n",
            "    println(g.greet(\"${items.joinToString()}\"))\n",
            "    if ('{' in g.greet(\"x\")) { println(\"contains brace: }\") }\n",
            "}\n",
        );
        assert!(check_kotlin(text).is_empty(), "{:?}", check_kotlin(text));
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
