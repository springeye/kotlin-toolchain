//! Task 6: hover 提示（module.yaml 键的 KDoc 悬浮）。
//!
//! 光标落在配置键名上时沿 `completion::key_path_at` 求父路径，再用
//! `schema_data::find` 取 Entry，渲染为 Markdown：
//!
//! ```text
//! ### `键名`
//!
//! <KDoc 文档>
//!
//! Allowed values: `a`, `b`   ← 仅 Enum 键
//!
//! *since 0.15+*              ← 仅 Since::New 键
//! ```
//!
//! P10-W2D D6-2 值级 hover：光标落在 Enum 键的值 token 上（如
//! `type: lib` 的 `lib`，含顶层标量 `product: jvm/app` 的简写值）时，
//! 返回值级文档——键的 KDoc + 全枚举成员列表（当前值加粗标出）。
//!
//! 仍不在任何可 hover 位置（空行 / 注释 / 列表项 / 未知键）时返回 None，
//! 不弹空卡片（Review Focus 4）。

use crate::klibs::KLIBS_HOME_URL;
use crate::outdated::{self, UpdateInfo};
use crate::schema_data::{self, Kind, Since};
use openidea_plugin::hover::Hover;
use openidea_plugin::{Position, Range};

/// UTF-16 column of the `n`-th char boundary in `s` (clamped to the end).
fn utf16_col(s: &str, byte_idx: usize) -> u32 {
    let idx = s.floor_char_boundary(byte_idx.min(s.len()));
    s[..idx].encode_utf16().count() as u32
}

/// Byte offset on `line` of the UTF-16 column `character` (clamped).
fn byte_at(line: &str, character: u32) -> usize {
    let mut u16_off = 0u32;
    let mut byte_off = 0usize;
    for ch in line.chars() {
        if u16_off + ch.len_utf16() as u32 > character {
            break;
        }
        u16_off += ch.len_utf16() as u32;
        byte_off += ch.len_utf8();
    }
    byte_off
}

/// The mapping key under the cursor on its own line, with the key's UTF-16
/// column span. A key is the trimmed token before the first `:`; the cursor
/// must sit inside (or at either edge of) the key token. Comments, list
/// items and value-only lines yield None — hovering must never pop an empty
/// card (Review Focus 4).
pub(crate) fn key_at(text: &str, at: Position) -> Option<(String, u32, u32)> {
    let line = text.lines().nth(at.line as usize)?;
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    let colon = trimmed.find(':')?;
    let key = &trimmed[..colon];
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '@' || c == '.')
    {
        return None;
    }
    let indent = line.len() - trimmed.len();
    let start_col = utf16_col(line, indent);
    let end_col = utf16_col(line, indent + key.len());
    let col = byte_at(line, at.character);
    let key_bytes = indent..indent + key.len();
    if !key_bytes.contains(&col) && col != indent + key.len() {
        return None;
    }
    Some((key.to_string(), start_col, end_col))
}

/// Render an Entry as the hover markdown (brief format: `### \`键名\`` +
/// KDoc + enum value list + `*since 0.15+*` for New keys).
pub(crate) fn hover_markdown(key: &str, entry: &schema_data::Entry) -> String {
    let mut out = format!("### `{key}`\n");
    if !entry.doc.is_empty() {
        out.push('\n');
        out.push_str(entry.doc);
        out.push('\n');
    }
    if let Kind::Enum(values) = &entry.kind {
        out.push_str("\nAllowed values: ");
        out.push_str(
            &values
                .iter()
                .map(|v| format!("`{v}`"))
                .collect::<Vec<_>>()
                .join(", "),
        );
        out.push('\n');
    }
    if matches!(entry.since, Since::New) {
        out.push_str("\n*since 0.15+*\n");
    }
    out
}

/// Hover lookup shared by the provider and tests: locate the key under the
/// cursor, walk its parent path (`key_path_at` excludes the cursor line), and
/// resolve it in the generated module schema. Unknown keys and keys with no
/// schema entry return None.
pub(crate) fn hover_at(text: &str, at: Position) -> Option<Hover> {
    if let Some(h) = key_hover_at(text, at) {
        return Some(h);
    }
    value_hover_at(text, at)
}

/// 键名 hover（原 `hover_at` 主体，语义不变）。
fn key_hover_at(text: &str, at: Position) -> Option<Hover> {
    let (key, start_col, end_col) = key_at(text, at)?;
    let parent = crate::completion::key_path_at(text, at.line as usize);
    let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
    let entry = schema_data::find(&refs, &key)?;
    let range = Range {
        start: Position {
            line: at.line,
            character: start_col,
        },
        end: Position {
            line: at.line,
            character: end_col,
        },
    };
    Some(Hover::new(hover_markdown(&key, &entry)).range(range))
}

/// 值 token 位置：`(值起列, 值终列, 值)`。值为 `key: <value>` 形态的
/// 冒号后 trimmed 标量；光标必须落在值内（含两端）。
fn value_token_at(line: &str, at_col: u32) -> Option<(u32, u32, &str)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("- ") {
        return None;
    }
    let colon = trimmed.find(':')?;
    let after = colon + 1;
    let rest = &trimmed[after..];
    if rest.is_empty() {
        return None;
    }
    let lead = rest.len() - rest.trim_start().len();
    let value = rest.trim();
    if value.is_empty() || value.contains(':') {
        return None;
    }
    let indent = line.len() - trimmed.len();
    let base: u32 = line[..indent + after + lead]
        .chars()
        .map(|c| c.len_utf16() as u32)
        .sum();
    let end = base + value.encode_utf16().count() as u32;
    if at_col < base || at_col > end {
        return None;
    }
    Some((base, end, value))
}

/// 行内的映射键（冒号前 trimmed token）；顶层与缩进行都接受。
fn line_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("- ") {
        return None;
    }
    let key = trimmed.split(':').next()?.trim();
    (!key.is_empty()).then_some(key)
}

/// Enum 值 hover：光标落在 Enum 键的值上 → 值级文档（键的 KDoc + 全
/// 枚举成员，当前值加粗）。顶层标量简写 `product: <v>` 的值按
/// `product.type` 的枚举解释（与 diagnostics_check 同一双路语义）。
fn value_hover_at(text: &str, at: Position) -> Option<Hover> {
    let line = text.lines().nth(at.line as usize)?;
    let (base, end, value) = value_token_at(line, at.character)?;
    let key = line_key(line)?;
    let parent = crate::completion::key_path_at(text, at.line as usize);
    let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
    let entry = if refs.is_empty() && key == "product" {
        schema_data::find(&["product"], "type")?
    } else {
        schema_data::find(&refs, key)?
    };
    let Kind::Enum(values) = &entry.kind else {
        return None;
    };
    let doc_key = if refs.is_empty() && key == "product" {
        "type"
    } else {
        key
    };
    let range = Range {
        start: Position {
            line: at.line,
            character: base,
        },
        end: Position {
            line: at.line,
            character: end,
        },
    };
    Some(Hover::new(value_hover_markdown(key, doc_key, value, values)).range(range))
}

/// 值级 hover 渲染：`### \`<值>\`` + 所属键说明 + KDoc + 全成员列表
/// （当前值加粗）。仅 Enum 键的值走到这里。Enum 条目自带官方文档
/// （`SchemaEnumDeclaration.EnumEntry.documentation`）时先展示。
fn value_hover_markdown(key: &str, doc_key: &str, value: &str, values: &[&str]) -> String {
    let mut out = format!("### `{value}`\n\n");
    if let Some(doc) = enum_value_doc(doc_key, value) {
        out.push_str(doc);
        out.push_str("\n\n");
    }
    out.push_str(&format!("Value of `{key}`"));
    if !values.contains(&value) {
        out.push_str(" (**invalid**)");
    }
    out.push_str(".\n\nAllowed values: ");
    out.push_str(
        &values
            .iter()
            .map(|v| {
                if *v == value {
                    format!("**`{v}`**")
                } else {
                    format!("`{v}`")
                }
            })
            .collect::<Vec<_>>()
            .join(", "),
    );
    out.push('\n');
    out
}

/// 官方 SchemaEnumDeclaration.EnumEntry.documentation（按 schema 键 + 值）。
/// 数据取自官方插件 decompiled 的 DeclarationOfEnum*.kt（ProductType /
/// AmperLayout / ExplicitApiMode / JdkSelectionMode / PublishingMode）。
pub(crate) fn enum_value_doc(key: &str, value: &str) -> Option<&'static str> {
    let doc = match (key, value) {
        ("type", "lib") => {
            "A reusable multiplatform library which could be used as dependency by other modules in the codebase"
        }
        ("type", "jvm/app") => "A JVM application (console, desktop, server...)",
        ("type", "jvm/lib") => {
            "A reusable JVM library, which can be used as dependency by other modules in the codebase (in their JVM sources)"
        }
        ("type", "kmp/lib") => {
            "A reusable Kotlin multiplatform library, which can be used as dependency by other modules in the codebase"
        }
        ("type", "jvm/amper-plugin") => "A Kotlin Toolchain plugin",
        ("type", "android/app") => "An Android application",
        ("type", "ios/app") => "An iOS application",
        ("type", "macos/app") => "A native macOS application",
        ("type", "linux/app") => "A native linux application",
        ("type", "windows/app") => "A native Windows application",
        ("type", "wasm-js/app") => "A WebAssembly application with browser APIs",
        ("type", "wasm-wasi/app") => "A WebAssembly application with WASI APIs",
        ("type", "js/app") => "A JavaScript application",
        ("layout", "default") | ("layout", "amper") => {
            "The [default Kotlin project file layout](https://kotlin-toolchain.org/dev/user-guide/basics/#project-layout) is used"
        }
        ("layout", "maven-like") => {
            "Maven like layout. [Read more](https://kotlin-toolchain.org/dev/user-guide/advanced/maven-like-layout)"
        }
        ("explicitApi", "strict") => {
            "Report an error when a public declaration lacks an explicit visibility modifier or return type."
        }
        ("explicitApi", "warning") => {
            "Report a warning when a public declaration lacks an explicit visibility modifier or return type."
        }
        ("explicitApi", "disable") => {
            "Don't check public declarations for explicit visibility modifiers and return types."
        }
        ("selectionMode", "auto") => {
            "This is the default. If the JAVA_HOME environment variable is set and points to a JDK that matches the criteria, the Kotlin Toolchain uses that JDK. In any other case, Kotlin Toolchain finds a suitable JDK matching the criteria via the Foojay Discovery API, and downloads it (or use a cached version if it's already in the Kotlin Toolchain cache)."
        }
        ("selectionMode", "alwaysProvision") => {
            "Always rely on the provisioning mechanism, and ignore the JAVA_HOME environment variable. In this mode, the Kotlin Toolchain finds a suitable JDK matching the criteria via the Foojay Discovery API, and downloads it (or use a cached version if it's already in the Kotlin Toolchain cache)."
        }
        ("selectionMode", "javaHome") => {
            "If the JAVA_HOME environment variable is set and points to a JDK that matches the criteria, the Kotlin Toolchain uses that JDK. Otherwise, the Kotlin Toolchain fails the build. This mode effectively disables JDK provisioning, while still ensuring that the criteria are respected."
        }
        ("publishingMode", "manual") => {
            "After validation of the uploaded deployment bundle (containing the artifacts), the publication process pauses and awaits a manual user trigger. The user then has to publish the deployment from the Central Portal UI, or via a separate API call."
        }
        ("publishingMode", "auto") => {
            "After validation of the uploaded deployment bundle (containing the artifacts), the publication process automatically continues and publishes the deployment to Maven Central without manual intervention."
        }
        _ => return None,
    };
    Some(doc)
}

// ------------------------------------------------ official documentation parity ---

/// plugin.yaml 专属顶层键文档（官方 PluginYamlRoot.kt 的 @SchemaDoc）。
const PLUGIN_TOP_DOCS: &[(&str, &str)] = &[
    (
        "tasks",
        "The tasks registered by this plugin. This is a map from task name to task registration data. Task names are simple identifiers which are local to the plugin and are not required to be globally unique. They are conventionally lowerCamelCase.",
    ),
    (
        "checks",
        "The checks registered by this plugin. Each check defines a custom checker that can be invoked via the 'amper check' command.",
    ),
    (
        "commands",
        "The commands registered by this plugin. Each command defines a custom command that can be invoked via the 'amper do' command.",
    ),
    (
        "generated",
        "Specifies generated entities to be contributed to the module's build.",
    ),
];

/// `tasks.<name>` 下的任务注册键文档（官方 Task.kt 的 @SchemaDoc）。
const PLUGIN_TASK_KEY_DOCS: &[(&str, &str)] = &[
    (
        "action",
        "The task action definition. Requires a type specifier in the form of `!com.example.myTaskAction`, where `com.example.myTaskAction` is the fully-qualified name of a `@TaskAction`-annotated function defined in plugin sources. All the nested properties correspond to the chosen task action's parameters, and define the values of the arguments.",
    ),
    (
        "markOutputsAs",
        "The list of additional semantics specifiers for the task outputs. If a task's output (e.g. generated sources) should be contributed back to the build, add the corresponding entry to this list.",
    ),
    (
        "taskOutputDir",
        "Dedicated task directory under the build root",
    ),
];

fn doc_markdown(key: &str, doc: &str) -> String {
    let mut out = format!("### `{key}`\n");
    if !doc.is_empty() {
        out.push('\n');
        out.push_str(doc);
        out.push('\n');
    }
    out
}

/// plugin.yaml 的 hover：顶部与 module.yaml 共用的 schema 键走 schema_data，
/// 插件专属键（tasks/checks/commands/generated 与 tasks.<name>.*）用官方
/// PluginYamlRoot / Task 的文档；值级 hover 复用 Enum 值文档。
pub(crate) fn plugin_yaml_hover_at(text: &str, at: Position) -> Option<Hover> {
    if let Some(h) = plugin_key_hover_at(text, at) {
        return Some(h);
    }
    value_hover_at(text, at)
}

fn plugin_key_hover_at(text: &str, at: Position) -> Option<Hover> {
    let (key, start_col, end_col) = key_at(text, at)?;
    let indent = text
        .lines()
        .nth(at.line as usize)
        .map(|l| l.len() - l.trim_start().len())
        .unwrap_or(0);
    let parent = crate::completion::key_path_at_indent(text, at.line as usize, indent);
    let range = Range::new(
        Position::new(at.line, start_col),
        Position::new(at.line, end_col),
    );
    let md = match parent.as_slice() {
        [] => {
            if let Some((_, doc)) = PLUGIN_TOP_DOCS.iter().find(|(k, _)| *k == key) {
                doc_markdown(&key, doc)
            } else {
                let entry = schema_data::find(&[], &key)?;
                hover_markdown(&key, &entry)
            }
        }
        [tasks, _task_name] if tasks == "tasks" => {
            let (_, doc) = PLUGIN_TASK_KEY_DOCS.iter().find(|(k, _)| *k == key)?;
            doc_markdown(&key, doc)
        }
        _ => return None,
    };
    Some(Hover::new(md).range(range))
}

/// 官方 AmperModuleDocumentationTarget 的 Markdown 投影：`//module` 引用
/// 指向含 module.yaml 的模块目录时，展示模块名、类型与描述。
pub(crate) fn path_hover_at(
    text: &str,
    at: Position,
    root: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Hover> {
    let (path, start, end) = crate::completion::path_at(text, at)?;
    if let Some(line) = text.lines().nth(at.line as usize)
        && crate::catalogrefs::in_comment(line, start)
    {
        return None;
    }
    // 模板/普通文件引用：官方 psi 文档目标在 PsiFile 上没有文档（isAmperElement
    // 只接受 YAML 元素），仅模块目录提供模块文档。
    if path.ends_with(".yaml") {
        return None;
    }
    let rel = path.trim_start_matches('/');
    let base = root.trim_end_matches('/');
    let dir = format!("{base}/{rel}");
    let module_text = read(&format!("{dir}/module.yaml"))?;
    let fallback = dir.rsplit('/').next().unwrap_or(rel);
    let (name, ty, description) = module_doc_parts(&module_text, fallback);
    let mut md = format!("### Module `{name}`\n");
    if !ty.is_empty() {
        md.push_str(&format!("\nType: `{ty}`\n"));
    }
    md.push('\n');
    match description {
        Some(desc) => {
            md.push_str(desc.trim());
            md.push('\n');
        }
        None => md.push_str(
            "*Consider adding the `description` property to the `module.yaml` file to display it here.*\n",
        ),
    }
    let range = Range::new(Position::new(at.line, start), Position::new(at.line, end));
    Some(Hover::new(md).range(range))
}

fn module_doc_parts(text: &str, fallback_name: &str) -> (String, String, Option<String>) {
    let value: Option<serde_yaml::Value> = serde_yaml::from_str(text).ok();
    let str_of = |key: &str| {
        value
            .as_ref()
            .and_then(|v| v.get(key))
            .and_then(|x| x.as_str())
            .map(str::to_string)
    };
    let name = str_of("name")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    let ty = match value.as_ref().and_then(|v| v.get("product")) {
        Some(serde_yaml::Value::String(s)) => s.clone(),
        Some(serde_yaml::Value::Mapping(m)) => m
            .get(serde_yaml::Value::String("type".into()))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        _ => String::new(),
    };
    let description = str_of("description").filter(|s| !s.trim().is_empty());
    (name, ty, description)
}

/// 官方 AmperCatalogDocumentationTarget 的 "Catalog definition" 段：catalog
/// 引用声明行的原文代码块。
pub(crate) fn catalog_definition_section(
    path: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let loc = crate::completion::catalog_definition(path, text, at, read)?;
    let content = read(&loc.path)?;
    let line = content.lines().nth(loc.range.start.line as usize)?;
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    Some(format!("\nCatalog definition:\n\n```\n{line}\n```\n"))
}

// ------------------------------------------- dependency info card (Batch 5) ---

/// Format Unix milliseconds as a UTC date (`YYYY-MM-DD`).
pub(crate) fn format_release_date(millis: i64) -> String {
    let days = millis.div_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 to (year, month, day), UTC (Howard Hinnant's
/// `civil_from_days`).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day)
}

/// Details of a dependency hover card: latest stable version and release date
/// from the saved update cache, plus the klibs.io link. A missing cache entry
/// (or one without a stable release) leaves only the link — hover never makes
/// a network request.
pub(crate) fn dep_details_markdown(info: Option<&UpdateInfo>) -> String {
    let mut out = String::new();
    if let Some(info) = info
        && let Some(latest) = info.latest_stable.as_deref()
    {
        out.push_str(&format!("Latest stable: **{latest}**"));
        if let Some(ms) = info.released_at_millis {
            out.push_str(&format!(" (released {})", format_release_date(ms)));
        }
        out.push_str("\n\n");
    }
    out.push_str(&format!("[Open on klibs.io]({KLIBS_HOME_URL})\n"));
    out
}

/// Standalone dependency hover card: the coordinate heading plus the cached
/// details (or just the klibs.io link when nothing is cached).
pub(crate) fn dep_card_markdown(title: &str, info: Option<&UpdateInfo>) -> String {
    format!("### `{title}`\n\n{}", dep_details_markdown(info))
}

/// `group:artifact` part of a `group:artifact[:version]` coordinate.
pub(crate) fn module_of_gav(gav: &str) -> Option<String> {
    let mut segs = gav.split(':');
    let group = segs.next()?.trim();
    let artifact = segs.next()?.trim();
    if group.is_empty() || artifact.is_empty() {
        return None;
    }
    Some(format!("{group}:{artifact}"))
}

/// UTF-16 column slice of `line` (clamped to char boundaries).
fn utf16_slice(line: &str, start: u32, end: u32) -> Option<&str> {
    let start = byte_at(line, start);
    let end = byte_at(line, end);
    line.get(start..end)
}

/// `module.yaml` dependency hover: literal `group:artifact:version` entries
/// (pure text, no project reads) and `$libs.` / `$catalog.` references
/// resolved through the project's `libs.versions.toml`. Reads only the saved
/// update cache; returns `None` when the cursor is not on a dependency token.
pub(crate) fn dep_hover_yaml_at(
    path: &str,
    text: &str,
    at: Position,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<Hover> {
    if let Some((r, start, end)) = literal_gav_at(text, at) {
        let cache = outdated::load_cache();
        let info = r.module.as_deref().and_then(|m| cache.get(m));
        let range = Range::new(Position::new(r.line, start), Position::new(r.line, end));
        return Some(Hover::new(dep_card_markdown(&r.label, info)).range(range));
    }
    // Catalog references need the project catalog: only look them up when
    // the cursor is actually on a `$libs.` / `$catalog.` token.
    crate::kotlinnav::catalog_key_at(text, at)?;
    let refs = outdated::module_catalog_refs(path, text, read);
    for r in &refs {
        let (start, end) = (r.version_start, r.version_end);
        if r.line != at.line || at.character < start || at.character > end {
            continue;
        }
        let Some(module) = r.module.as_deref() else {
            continue;
        };
        let line = text.lines().nth(at.line as usize)?;
        let ref_text = utf16_slice(line, start, end)?;
        let cache = outdated::load_cache();
        let info = cache.get(module);
        let mut md = format!(
            "### `{ref_text}`\n\nCatalog entry: `{module}:{}`\n\n{}",
            r.current,
            dep_details_markdown(info)
        );
        if let Some(section) = catalog_definition_section(path, text, at, read) {
            md.push_str(&section);
        }
        let range = Range::new(Position::new(r.line, start), Position::new(r.line, end));
        return Some(Hover::new(md).range(range));
    }
    None
}

/// Literal `group:artifact:version` dependency token under the cursor, with
/// the UTF-16 span of the whole coordinate (inside quotes when quoted).
fn literal_gav_at(text: &str, at: Position) -> Option<(outdated::VersionRef, u32, u32)> {
    for r in outdated::module_refs(text) {
        let Some(module) = r.module.as_deref() else {
            continue;
        };
        let prefix_cols = format!("{module}:").encode_utf16().count() as u32;
        let Some(start) = r.version_start.checked_sub(prefix_cols) else {
            continue;
        };
        let end = r.version_end;
        if r.line == at.line && at.character >= start && at.character <= end {
            return Some((r, start, end));
        }
    }
    None
}

/// `libs.versions.toml` dependency hover: `[versions]` entries and
/// `[libraries]` module coordinate tokens. Reads only the saved update cache;
/// returns `None` when the cursor is not on a dependency token.
pub(crate) fn dep_hover_toml_at(text: &str, at: Position) -> Option<Hover> {
    let mut refs = outdated::toml_refs(text);
    refs.extend(outdated::toml_library_hover_refs(text));
    let r = refs.iter().find(|r| {
        r.line == at.line
            && at.character >= r.version_start
            && at.character <= r.version_end
            && r.module.is_some()
    })?;
    let module = r.module.as_deref()?;
    let cache = outdated::load_cache();
    let info = cache.get(module);
    let title = if r.current.is_empty() {
        module.to_string()
    } else {
        format!("{module}:{}", r.current)
    };
    let range = Range::new(
        Position::new(r.line, r.version_start),
        Position::new(r.line, r.version_end),
    );
    Some(Hover::new(dep_card_markdown(&title, info)).range(range))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "product:\n  type: lib\n\n# comment\n";

    #[test]
    fn hover_on_known_key_returns_kdoc_markdown() {
        // Top-level `product:` carries a non-empty KDoc in the schema.
        let hover = hover_at(DOC, Position::new(0, 3)).expect("product key must hover");
        assert!(
            hover.markdown.contains("### `product`"),
            "{}",
            hover.markdown
        );
        assert!(!extract_doc_paragraph(&hover.markdown).is_empty());
        // The hover names the key's own range on line 0 (cols 0..7).
        let range = hover.range.expect("range");
        assert_eq!(
            range.start,
            Position {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            range.end,
            Position {
                line: 0,
                character: 7
            }
        );
    }

    /// The doc body between the heading and any trailer lines.
    fn extract_doc_paragraph(markdown: &str) -> &str {
        markdown
            .strip_prefix("### `product`\n")
            .unwrap_or(markdown)
            .trim()
    }

    #[test]
    fn hover_off_key_returns_none() {
        // D6-2：值位置不再返回 None，而是值级 hover（下方单独测）。
        // Empty line.
        assert!(hover_at(DOC, Position::new(2, 0)).is_none(), "empty line");
        // Comment line.
        assert!(hover_at(DOC, Position::new(3, 4)).is_none(), "comment");
    }

    #[test]
    fn hover_on_enum_value_shows_value_doc() {
        // `product:\n  type: lib`：lib 是 product.type 枚举成员 → 值级文档。
        let hover = hover_at(DOC, Position::new(1, 9)).expect("enum value must hover");
        assert!(hover.markdown.contains("### `lib`"), "{}", hover.markdown);
        assert!(
            hover.markdown.contains("Value of `type`"),
            "{}",
            hover.markdown
        );
        // Range covers the value token on line 1 (cols 8..11).
        let range = hover.range.expect("range");
        assert_eq!(range.start.character, 8);
        assert_eq!(range.end.character, 11);
    }

    #[test]
    fn hover_on_scalar_product_shorthand_value_uses_product_type_enum() {
        let text = "product: jvm/app\n";
        let hover = hover_at(text, Position::new(0, 10)).expect("scalar shorthand value");
        assert!(
            hover.markdown.contains("### `jvm/app`"),
            "{}",
            hover.markdown
        );
    }

    #[test]
    fn hover_on_non_enum_value_returns_none() {
        // `description: x` 的键无 Enum kind → 值不 hover。
        let text = "description: x\n";
        assert!(hover_at(text, Position::new(0, 14)).is_none());
    }

    #[test]
    fn hover_on_enum_key_appends_allowed_values() {
        let text = "settings:\n  kotlin:\n    explicitApi: keep\n";
        let hover = hover_at(text, Position::new(2, 6)).expect("explicitApi key");
        assert!(
            hover.markdown.contains("### `explicitApi`"),
            "{}",
            hover.markdown
        );
        assert!(
            hover.markdown.contains("Allowed values:"),
            "enum key must list values: {}",
            hover.markdown
        );
        // Range covers the key token on line 2 (4 spaces indent + key len 10).
        let range = hover.range.expect("range");
        assert_eq!(range.start.character, 4);
        assert_eq!(range.end.character, 15);
    }

    #[test]
    fn hover_on_unknown_key_returns_none() {
        let text = "no_such_key: 1\n";
        assert!(hover_at(text, Position::new(0, 2)).is_none(), "unknown key");
    }

    #[test]
    fn hover_empty_doc_entry_still_shows_heading() {
        // `description` has an empty doc in the schema; the hover
        // must still name the key rather than popping an empty card.
        let text = "description: x\n";
        let hover = hover_at(text, Position::new(0, 3)).expect("description key");
        assert!(
            hover.markdown.starts_with("### `description`\n"),
            "{}",
            hover.markdown
        );
        assert!(
            !hover.markdown.contains("Allowed values"),
            "{}",
            hover.markdown
        );
    }

    #[test]
    fn release_date_formats_unix_millis_as_utc_date() {
        assert_eq!(format_release_date(0), "1970-01-01");
        assert_eq!(format_release_date(1_797_724_800_000), "2026-12-20");
        assert_eq!(format_release_date(1_741_305_600_000), "2025-03-07");
    }

    #[test]
    fn dep_details_use_cache_and_fall_back_to_link_only() {
        let info = UpdateInfo {
            latest_stable: Some("3.19.0".into()),
            released_at_millis: Some(1_797_724_800_000),
            checked_at_ms: 1,
        };
        let md = dep_details_markdown(Some(&info));
        assert!(md.contains("Latest stable: **3.19.0**"), "{md}");
        assert!(md.contains("(released 2026-12-20)"), "{md}");
        assert!(
            md.contains(&format!("[Open on klibs.io]({KLIBS_HOME_URL})")),
            "{md}"
        );
        // Missing cache entry: only the static link stays.
        let fallback = dep_details_markdown(None);
        assert!(!fallback.contains("Latest stable"), "{fallback}");
        assert!(
            fallback.contains(&format!("[Open on klibs.io]({KLIBS_HOME_URL})")),
            "{fallback}"
        );
        // Cache entry without a stable release: same link-only fallback.
        let no_stable = UpdateInfo {
            latest_stable: None,
            released_at_millis: None,
            checked_at_ms: 1,
        };
        assert_eq!(dep_details_markdown(Some(&no_stable)), fallback);
        assert!(dep_card_markdown("g:a:1.0", Some(&info)).starts_with("### `g:a:1.0`\n\n"));
    }

    #[test]
    fn module_of_gav_keeps_group_and_artifact() {
        assert_eq!(
            module_of_gav("io.ktor:ktor-client-core:3.2.5").as_deref(),
            Some("io.ktor:ktor-client-core")
        );
        assert_eq!(module_of_gav("g:a").as_deref(), Some("g:a"));
        assert_eq!(module_of_gav("only-one"), None);
    }

    #[test]
    fn enum_value_hover_shows_official_entry_documentation() {
        let hover = hover_at("product: jvm/app\n", Position::new(0, 10)).expect("value hover");
        assert!(
            hover
                .markdown
                .contains("A JVM application (console, desktop, server...)"),
            "{}",
            hover.markdown
        );
        let text = "product: jvm/app\nsettings:\n  kotlin:\n    explicitApi: strict\n";
        let hover = hover_at(text, Position::new(3, 20)).expect("explicitApi value hover");
        assert!(
            hover
                .markdown
                .contains("Report an error when a public declaration lacks"),
            "{}",
            hover.markdown
        );
        // Selection-mode "auto" gets the JDK-selection doc, not publishing's.
        let text = "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      selectionMode: auto\n";
        let hover = hover_at(text, Position::new(4, 24)).expect("selectionMode value hover");
        assert!(
            hover.markdown.contains("Foojay Discovery API"),
            "{}",
            hover.markdown
        );
        // Unknown enum values still render without a doc paragraph.
        let hover = hover_at("product: jvm/gone\n", Position::new(0, 10)).unwrap();
        assert!(hover.markdown.contains("(**invalid**)"));
    }

    #[test]
    fn plugin_yaml_hover_documents_plugin_only_keys() {
        let text = "tasks:\n  build:\n    action: lib.Foo\n    taskOutputDir: out\n";
        let hover = plugin_yaml_hover_at(text, Position::new(0, 2)).expect("tasks key");
        assert!(
            hover
                .markdown
                .contains("The tasks registered by this plugin"),
            "{}",
            hover.markdown
        );
        let hover = plugin_yaml_hover_at(text, Position::new(2, 5)).expect("action key");
        assert!(
            hover.markdown.contains("!com.example.myTaskAction"),
            "{}",
            hover.markdown
        );
        let hover = plugin_yaml_hover_at(text, Position::new(3, 6)).expect("taskOutputDir key");
        assert!(
            hover.markdown.contains("Dedicated task directory"),
            "{}",
            hover.markdown
        );
        // Shared module schema keys still resolve in plugin.yaml.
        let hover = plugin_yaml_hover_at("product: jvm/amper-plugin\n", Position::new(0, 3))
            .expect("product key");
        assert!(
            hover.markdown.contains("### `product`"),
            "{}",
            hover.markdown
        );
    }

    #[test]
    fn path_hover_shows_module_documentation() {
        let text = "modules:\n  - //app\n";
        let read = |p: &str| {
            if p == "/proj/app/module.yaml" {
                Some("name: My App\nproduct: jvm/app\ndescription: A demo app\n".to_string())
            } else {
                None
            }
        };
        let hover = path_hover_at(text, Position::new(1, 6), "/proj", &read).expect("module hover");
        assert!(
            hover.markdown.contains("### Module `My App`"),
            "{}",
            hover.markdown
        );
        assert!(
            hover.markdown.contains("Type: `jvm/app`"),
            "{}",
            hover.markdown
        );
        assert!(hover.markdown.contains("A demo app"), "{}", hover.markdown);
        // Missing description falls back to the official suggestion.
        let read = |p: &str| {
            if p == "/proj/app/module.yaml" {
                Some("product: jvm/app\n".to_string())
            } else {
                None
            }
        };
        let hover = path_hover_at(text, Position::new(1, 6), "/proj", &read).expect("module hover");
        assert!(
            hover.markdown.contains("### Module `app`"),
            "{}",
            hover.markdown
        );
        assert!(
            hover
                .markdown
                .contains("Consider adding the `description` property"),
            "{}",
            hover.markdown
        );
        // Template file references have no psi documentation target.
        let template_text = "apply:\n  - //templates/base.module-template.yaml\n";
        assert!(path_hover_at(template_text, Position::new(1, 12), "/proj", &read).is_none());
        // Comment lines never hover.
        let comment_text = "# //app\n";
        assert!(path_hover_at(comment_text, Position::new(0, 5), "/proj", &read).is_none());
    }

    #[test]
    fn catalog_definition_section_extracts_declaration_line() {
        let read = |p: &str| {
            if p == "/proj/catalog.yaml" {
                Some("catalog:\n  ktor: io.ktor:ktor-core:1.0\n".to_string())
            } else {
                None
            }
        };
        let text = "dependencies:\n  - $catalog.ktor\n";
        let section =
            catalog_definition_section("/proj/module.yaml", text, Position::new(1, 8), &read)
                .expect("definition section");
        assert!(section.contains("Catalog definition:"), "{section}");
        assert!(section.contains("ktor: io.ktor:ktor-core:1.0"), "{section}");
    }
}
