//! P2①（计划二 Task 1）：`kotlin build` 控制台输出的着色规则与
//! `file:line:col` 可点击链接。
//!
//! activate 时经 `install()` 注册一次：
//! - ERROR 行整行红、WARN(ING) 行整行黄（`host::set_console_rules`）；
//! - `路径:行:列` 文本变成链接，点击回调本插件声明的
//!   `kotlin-toolchain.open-location` 命令（`host::set_console_links`），
//!   由 lib.rs 的 `open_location_command` 解析参数并调 `host::open_location`。
//!
//! 正则子集合规（host.wit console-rule 文档）：pattern 只用 Rust/JS 共享
//! 子集——普通捕获组、字符类、`\d`/`\s`，无命名组、lookaround、反向引用、
//! 重复组、POSIX 类；长度远低于 512 字节上限，规则数远低于 100 上限。

use openidea_plugin::host;
use openidea_plugin::{ConsoleLinkRule, ConsoleRule, Error};

/// 链接点击回调的目标命令（plugin.toml `[[contributes.commands]]` 已声明）。
pub const OPEN_LOCATION_COMMAND: &str = "kotlin-toolchain.open-location";

/// 链接 pattern：`(\S+):(\d+):(\d+)` 捕获路径、行、列。允许纯路径
/// （无行列）通过解析器兜底而非 pattern——pattern 必须含数字组才能给参数模板。
pub const LINK_PATTERN: &str = r"(\S+):(\d+):(\d+)";

/// 参数模板：宿主把 `$1:$2:$3` 替换为捕获组后再传给 run_command。
/// （捕获替换语义为 recon 事实 + WIT「matches trigger one of the plugin's
/// declared commands with { text, line, argument }」推断；dogfood 验证项：
/// 若宿主不替换，open_location_command 会 notify「无法解析跳转参数」。）
pub const LINK_ARGUMENT: &str = "$1:$2:$3";

/// 着色规则：ERROR 整行红、WARN 整行黄。用 `WARN` 前缀同时覆盖 `WARN` 与
/// `WARNING`，避免 `(ING)?` 这类分组量词（宿主禁「重复组」的边界）。
pub fn rules() -> Vec<ConsoleRule> {
    vec![
        ConsoleRule::new("ERROR").foreground("red").whole_line(),
        ConsoleRule::new("WARN").foreground("yellow").whole_line(),
    ]
}

/// 链接规则：`path:line:col` → open-location 命令。
pub fn links() -> Vec<ConsoleLinkRule> {
    vec![
        ConsoleLinkRule::new(LINK_PATTERN, OPEN_LOCATION_COMMAND)
            .argument(LINK_ARGUMENT)
            .tooltip("在编辑器中打开"),
    ]
}

/// 注册着色与链接规则（activate 调用一次；best-effort 调用方忽略错误）。
pub fn install() -> Result<(), Error> {
    host::set_console_rules(&rules())?;
    host::set_console_links(&links())
}

/// 解析后的跳转目标。
#[derive(Debug, PartialEq, Eq)]
pub struct ParsedLocation {
    pub path: String,
    pub line: u32,
    pub column: u32,
}

/// 解析 `path[:line[:col]]` 形式的链接参数。
///
/// 从尾部剥数字段：两个数字段 → 行+列；一个 → 行（列 0）；没有 → 全为路径
/// （行列 0）。中间的 `:`（Windows 盘符 `C:`）重新拼回路径；反斜杠归一化为
/// `/`。空路径或未替换的 `$1:$2:$3` 模板返回 None。
pub fn parse_location_arg(arg: &str) -> Option<ParsedLocation> {
    let arg = arg.trim();
    if arg.is_empty() {
        return None;
    }
    let mut parts: Vec<&str> = arg.split(':').collect();
    let mut numeric_tail: Vec<u32> = Vec::new();
    while let Some(last) = parts.last() {
        match last.parse::<u32>() {
            Ok(n) => {
                numeric_tail.push(n);
                parts.pop();
            }
            Err(_) => break,
        }
    }
    // 两个数字段 → 列+行（尾部先是列）；一个 → 行（列 0）；没有 → 行列 0。
    let (line, column) = match numeric_tail.as_slice() {
        [col, line, ..] => (*line, *col),
        [line] => (*line, 0),
        _ => (0, 0),
    };
    let path = parts.join(":").replace('\\', "/");
    if path.is_empty() || path.contains('$') {
        return None;
    }
    Some(ParsedLocation { path, line, column })
}
