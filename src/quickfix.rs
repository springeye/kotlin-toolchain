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
//! quick-fix 集（P10-W2D 起 5 项，全部与既有诊断码配对）：
//! ① unknown-key → 编辑距离 ≤2 的最近 schema 键 rename（>2 不猜，不给动作）；
//! ② module.yaml 缺 product（诊断码 missing-product）→ 第 0 行前插入
//!    `product: jvm/lib`；
//! ③ 依赖列表里的原始 Maven 坐标反查 catalog 词表 → $catalog.<key> 替换
//!    （沿用既有 GAV→catalog 机制）；
//! ④ invalid-product-type（D6-1）→ 每个 schema 合法 product.type 一个
//!    "Change product type to '<v>'" 改写动作（枚举取自 schema_keys::
//!    product_types，派生自 schema_data 事实源）；
//! ⑤ bad-dependency（D6-1）→ 非法列表项与 catalog 词表键归一化全等时
//!    建议替换为 $catalog.<key>（只用全等命中，不做前缀猜测）。
//!
//! P10-W4I：官方 intentionAction（ground-truth-editor.md §1.4）文本变换子集：
//! ⑥ AmperExpandShorthandPropertyIntention → `product: <v>` 展开为
//!    `product:\n  type: <v>`；
//! ⑦ AmperCollapseToShorthandPropertyIntention → 单键 `product: {type}`
//!    块收缩为 `product: <v>`；
//! ⑧ AmperConvertCatalogDependencyIntention 反向 → `$catalog.<k>` /
//!    `$libs.<k>` 解析回 Maven 坐标（仅目录声明值可完整解析时）；
//! ⑨ AmperCreateCatalogIntention → GAV 无既有目录命中且工程已用 catalog.yaml
//!    目录时，建议新建 `group.artifact` 条目并改用 $catalog 引用；
//! ⑩ AmperInlineTemplateIntention → apply 列表项上模板可读且顶层键无冲突
//!    时，删项并整文内联。
//! 未实现（协议/语义限制，详见 report-w4i.md）：AmperMoveToTemplate（需
//! 新建模板文件，CodeAction 只携带既有文件编辑）、AmperInlineTemplateElement
//! （需 YAML 语义级合并）、AmperCreateSourceFolder（磁盘目录操作）、
//! AmperSetMainMethodAsEntrypoint / AmperSetConfigurableClassAsSettings
//! （触发上下文在非 YAML 文件，code_actions_for 只服务 module/project.yaml）。

use crate::completion::{DEP_LIST_KEYS, declared_catalog_keys, declared_toml_library_keys};
use crate::model;
use crate::schema_data::{self, SchemaFile};
use crate::schema_keys::product_types;
use openidea_plugin::providers::CodeAction;
use openidea_plugin::{Position, Range, TextEdit};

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

// ---- Task 8 ③：原始 Maven 坐标 → catalog key 替换 ----

/// A legal Maven coordinate (`group:artifact[:…]`), same shape as
/// `diagnostics_check::is_legal_coordinate`.
fn is_maven_coordinate(item: &str) -> bool {
    let segments: Vec<&str> = item.split(':').collect();
    segments.len() >= 3
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        })
}

/// Candidate catalog keys reverse-looked-up from a GAV: the full
/// `group.artifact` form (separators mapped to `.`) and the bare artifact.
fn gav_catalog_candidates(gav: &str) -> Vec<String> {
    let segments: Vec<&str> = gav.split(':').collect();
    if segments.len() < 2 {
        return Vec::new();
    }
    let (group, artifact) = (segments[0], segments[1]);
    let mut out = Vec::new();
    let full = format!("{group}.{artifact}");
    if !out.contains(&full) {
        out.push(full);
    }
    if !out.iter().any(|k| k == artifact) {
        out.push(artifact.to_string());
    }
    out
}

/// Catalog-key comparison normalizes the segment separators (`-` `_` `.` →
/// `/`) and is case-insensitive: `ktor.client`, `ktor-client-core` and
/// `Ktor_Client` all denote the same key shape.
fn norm_catalog_key(key: &str) -> String {
    key.chars()
        .map(|c| match c {
            '-' | '_' | '.' => '/',
            c => c.to_ascii_lowercase(),
        })
        .collect()
}

/// Reverse lookup of one GAV against the catalog vocabulary. Exact
/// normalized equality wins; otherwise a key that is a prefix of the
/// candidate **at a segment boundary** matches — the convention by which
/// `ktor.client` (or `ktor.client.auth`) names `io.ktor:ktor-client-core`
/// / `io.ktor:ktor-client-auth`. No hit → `None`, never a guess.
fn best_catalog_hit(gav: &str, vocabulary: &[String]) -> Option<String> {
    let mut prefix_hit: Option<&String> = None;
    for cand in gav_catalog_candidates(gav) {
        let cn = norm_catalog_key(&cand);
        for key in vocabulary {
            let kn = norm_catalog_key(key);
            if kn == cn {
                return Some(key.clone());
            }
            if prefix_hit.is_none()
                && cn.starts_with(&kn)
                && cn.as_bytes().get(kn.len()) == Some(&b'/')
            {
                prefix_hit = Some(key);
            }
        }
    }
    prefix_hit.cloned()
}

/// Read a document through the host only: `host::project_of` + `Project::read_file`.
/// Paths outside an open project yield `None` — quick-fix serves in-project
/// yaml only, so there is deliberately no `std::fs` fallback (outside the
/// project the SDK read silently fails and must not be papered over).
fn read_doc_text(path: &str) -> Option<String> {
    let project = openidea_plugin::host::project_of(path)?;
    project.read_file(path).ok().filter(|t| !t.is_empty())
}

/// Catalog vocabulary for the document at `doc_path`: the `$catalog.` /
/// `$libs.` keys referenced in the document itself plus the keys declared in
/// the `catalog.yaml` / `libs.versions.toml` catalog files above it (same aggregation the
/// completion cache uses; here recomputed per call — code actions are rare).
fn catalog_vocabulary(doc_path: &str, doc_text: &str) -> Vec<String> {
    let mut keys: Vec<String> = model::parse_catalog_keys(doc_text)
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        for (name, extract) in [
            (
                "catalog.yaml",
                &declared_catalog_keys as &dyn Fn(&str) -> Vec<String>,
            ),
            ("libs.versions.toml", &declared_toml_library_keys),
        ] {
            let path = d.join(name).to_string_lossy().replace('\\', "/");
            if let Some(text) = read_doc_text(&path) {
                for k in extract(&text) {
                    if !keys.contains(&k) {
                        keys.push(k);
                    }
                }
            }
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    keys
}

/// The `catalog replace` code action for dependency list items: a raw Maven
/// coordinate whose GAV reverse-resolves to a catalog key becomes
/// `Use catalog key '$catalog.<key>'` (whole item replaced). Unknown keys are
/// never guessed.
fn catalog_replace_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    if vocabulary.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = item.trim();
        if item.starts_with("$catalog.")
            || item.starts_with("$libs.")
            || item.starts_with("module:")
        {
            continue;
        }
        if !is_maven_coordinate(item) {
            continue;
        }
        let Some(hit) = best_catalog_hit(item, &vocabulary) else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Use catalog key '$catalog.{hit}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: format!("$catalog.{hit}"),
                }],
            )],
            data: None,
        });
    }
    out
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

    // ③ 依赖列表里的原始 Maven 坐标反查 catalog 词表 → $catalog.<key> 替换。
    out.extend(catalog_replace_actions(path, text, selection));
    // ④ invalid-product-type → 合法 product.type 改写（每个枚举值一个动作）。
    out.extend(product_type_actions(path, text, selection));
    // ⑤ bad-dependency → 非法依赖项的 catalog 全等替换建议。
    out.extend(bad_dependency_catalog_actions(path, text, selection));
    // ⑥⑦ 官方 Expand/Collapse shorthand intentions（product 标量 ↔ 块）。
    out.extend(expand_product_actions(path, text, selection));
    out.extend(collapse_product_actions(text, selection, |e| {
        vec![(path.to_string(), vec![e])]
    }));
    // ⑧ 官方 ConvertCatalogDependency 反向：$catalog/$libs → Maven 坐标。
    out.extend(catalog_to_gav_actions(path, text, selection));
    // ⑨ 官方 CreateCatalog：GAV → 新建目录条目并引用。
    out.extend(create_catalog_actions(path, text, selection));
    // ⑩ 官方 InlineTemplate：apply 项 → 模板全文内联。
    out.extend(inline_template_actions(path, text, selection));
    // ⑪ 官方 MavenCoordinatesRemove* 清理系列（Remove space/slash/trailing dots）。
    out.extend(maven_coordinate_cleanup_actions(path, text, selection));

    out
}

// ---- ⑪ 官方 MavenCoordinatesRemove* 清理系列 ----
//
// 官方证据（字节常量级核实）：
// - 判定语义：_ref_kotlin_toolchain sources/frontend/schema/.../maven/
//   validateMavenCoordinates.kt——Space → LineBreak → Slash（`/` 或 `\`）→
//   TooFew/TooManyParts → ValidPath → PartEndingWithDot（逐条 return，
//   一次只报一个 problem）；
// - 类名与 bundle 标题（AmperBundle.properties 原文）：RemoveSpace=
//   "Remove spaces"、RemoveSlash="Remove slashes"、TrailingDots=
//   "Remove trailing dots"、LineBreak="Remove line breaks"；
// - 修法：各类 sanitizedCoordinates 对 coordinates 做 replace/trimEnd
//   （RemoveSlash 的 replace 目标字符未在常量池露明——按坐标语义取
//   `.`（Maven group 分隔符），报告标注）。
//
// 未实现（证据不足/形态不触发，不猜）：
// - RemoveMavenClassifierQuickFix / MavenClassifierAddMissingSpaceQuickFix：
//   绑定的 MavenClassifiersAreNotSupported 自 AMPER-774 起已 deprecated；
// - MavenCoordinatesRemoveLineBreakQuickFix：YAML 多行坐标在行级文本
//   模型下不产生该形态（text.lines() 已剥 \r\n）；
// - MavenCoordinatesRemoveBadSymbolsQuickFix：sanitizedCoordinates 的
//   构造方式未在 class 常量池核实。

/// 依赖列表项的行内 span（`- ` 后的 trimmed 坐标），UTF-16 列。
fn dep_item_span(line: &str) -> Option<(u32, u32, &str)> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let item_raw = trimmed.strip_prefix("- ")?;
    let lead = item_raw.len() - item_raw.trim_start().len();
    let item = item_raw.trim();
    if item.is_empty() {
        return None;
    }
    let indent = line.len() - trimmed.len();
    // 起列 = 缩进 + "- " + 值前导空格；UTF-16 计算（坐标本身 ASCII）。
    let start: u32 = line[..indent + 2 + lead]
        .chars()
        .map(|c| c.len_utf16() as u32)
        .sum();
    let end = start + item.encode_utf16().count() as u32;
    Some((start, end, item))
}

/// Maven 坐标清理动作：光标行在依赖上下文的 `- ` 字面坐标项上且坐标含
/// 对应问题字符时给出。互斥链对齐官方 validate 顺序（Space → Slash →
/// TrailingDots，跳过 LineBreak）；修法 = 官方 replace/trimEnd 语义。
fn maven_coordinate_cleanup_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let Some((start_col, end_col, item)) = dep_item_span(line) else {
            continue;
        };
        // 引用/模块项不属坐标问题面（官方问题只针对字面坐标）。
        if item.starts_with("$catalog.")
            || item.starts_with("$libs.")
            || item.starts_with("$compose.")
            || item.starts_with("module:")
        {
            continue;
        }
        let push = |title: &str, sanitized: String, out: &mut Vec<CodeAction>| {
            out.push(CodeAction {
                title: title.to_string(),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, start_col),
                            end: Position::new(idx, end_col),
                        },
                        text: sanitized,
                    }],
                )],
                data: None,
            });
        };
        // 官方互斥链（validateMavenCoordinates.kt 逐条 return）。
        if item.contains(' ') {
            push("Remove spaces", item.replace(' ', ""), &mut out);
        } else if item.contains('/') || item.contains('\\') {
            push("Remove slashes", item.replace(['/', '\\'], "."), &mut out);
        } else if item.split(':').any(|p| p.ends_with('.')) {
            // 官方 trimEnd 细节未在常量池核实；按 problem 语义
            // （PartEndingWithDot：任一段以点结尾）实现按段去尾点。
            let sanitized = item
                .split(':')
                .map(|p| p.trim_end_matches('.'))
                .collect::<Vec<_>>()
                .join(":");
            push("Remove trailing dots", sanitized, &mut out);
        }
    }
    out
}

// ---- D6-1 ④：invalid-product-type → 合法值改写 ----

/// 依赖项是否为 bad-dependency 形态（与 `diagnostics_check::
/// dependencie_problem` 同语义）：非引用、非合法坐标/官方简写。
fn is_bad_dependency_item(item: &str, compose_enabled: bool) -> bool {
    if item.is_empty() || item.starts_with('#') {
        return false;
    }
    // $compose.* 仅在 compose 启用时放行（与诊断门控一致）。
    if item.starts_with("$compose.") && compose_enabled {
        return false;
    }
    if item.starts_with("$catalog.") || item.starts_with("$libs.") || item.starts_with("module:") {
        return false;
    }
    !is_maven_coordinate(item)
}

/// invalid-product-type 的值位置：`(行, 值起列 UTF-16, 值终列, 值)`。
/// 覆盖两种形态：顶层标量 `product: <v>` 与 product 块内 `type: <v>`
/// （与 diagnostics_check 的两路诊断一一对应）。只列非法值。
fn invalid_product_type_values(text: &str, selection: Range) -> Vec<(u32, u32, u32, String)> {
    let legal = product_types();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        if let Some(key) = top_key(line) {
            current_top = Some(key);
        }
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        // 形态一：顶层标量 `product: <v>`。
        // 形态二：product 块内的 `type: <v>`。
        let is_target = match top_key(line) {
            Some(k) => k == "product",
            None => {
                current_top == Some("product")
                    && trimmed
                        .split_once(':')
                        .is_some_and(|(k, _)| k.trim() == "type")
            }
        };
        if !is_target {
            continue;
        }
        let Some((colon, _)) = trimmed.find(':').map(|p| (p, ())) else {
            continue;
        };
        let after = colon + 1;
        let rest = &trimmed[after..];
        let lead = rest.len() - rest.trim_start().len();
        let value = rest.trim();
        if value.is_empty() || legal.contains(&value) {
            continue;
        }
        let indent = line.len() - trimmed.len();
        let start = line[..indent + after + lead]
            .chars()
            .map(|c| c.len_utf16() as u32)
            .sum::<u32>();
        let end = start + value.encode_utf16().count() as u32;
        out.push((idx, start, end, value.to_string()));
    }
    out
}

/// 每个 schema 合法 product.type 一个改写动作（官方按枚举全集提供
/// "Replace with …" 类修复；这里逐值一动作，编辑只替换值段）。
fn product_type_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    for (line, start, end, _) in invalid_product_type_values(text, selection) {
        for legal in product_types() {
            out.push(CodeAction {
                title: format!("Change product type to '{legal}'"),
                kind: Some("quickfix".into()),
                preferred: false,
                edits: vec![(
                    path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(line, start),
                            end: Position::new(line, end),
                        },
                        text: (*legal).to_string(),
                    }],
                )],
                data: None,
            });
        }
    }
    out
}

// ---- D6-1 ⑤：bad-dependency → catalog 全等替换 ----

/// 非法依赖项（bad-dependency 形态）与 catalog 词表键归一化全等时，
/// 建议替换为 `$catalog.<key>`。只做全等命中（非法项形状任意，前缀
/// 猜测噪声过大；GAV 形态的前缀匹配仍走 ③ 的既有机制）。
fn bad_dependency_catalog_actions(
    doc_path: &str,
    doc_text: &str,
    selection: Range,
) -> Vec<CodeAction> {
    let compose_enabled = doc_compose_enabled(doc_path, doc_text);
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    if vocabulary.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = item.trim();
        // `@` 后缀（非法版本标注之类）不参与键匹配。
        let candidate = item.split('@').next().unwrap_or(item).trim();
        if !is_bad_dependency_item(item, compose_enabled) {
            continue;
        }
        let Some(hit) = vocabulary
            .iter()
            .find(|k| norm_catalog_key(k) == norm_catalog_key(candidate))
        else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]);
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Use catalog key '$catalog.{hit}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: format!("$catalog.{hit}"),
                }],
            )],
            data: None,
        });
    }
    out
}

/// 文档的 compose 启用状态（apply 链感知，快照判定——code actions 稀少）。
fn doc_compose_enabled(doc_path: &str, doc_text: &str) -> bool {
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let root = find_project_root(doc_path);
    let mut visited = std::collections::HashSet::new();
    matches!(
        crate::runconfigs::feature_state_via_chain(
            &root,
            &dir,
            doc_text,
            "compose",
            &read_doc_text,
            &mut visited,
        ),
        Some(true)
    )
}

/// 向上查找项目根（project.yaml / libs.versions.toml 所在目录）；找不到 → 文档目录。
fn find_project_root(doc_path: &str) -> String {
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        for name in ["project.yaml", "libs.versions.toml"] {
            let p = d.join(name).to_string_lossy().replace('\\', "/");
            if read_doc_text(&p).is_some() {
                return d.to_string_lossy().replace('\\', "/");
            }
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default()
}

// ---- P10-W4I ⑥：AmperExpandShorthandPropertyIntention ----

/// product 标量行的值（首个 token；尾部注释忽略；空值是块形态不展开）。
fn product_scalar_value(line: &str) -> Option<&str> {
    if top_key(line) != Some("product") {
        return None;
    }
    let rest = line.split_once(':')?.1.trim();
    let token = rest.split_whitespace().next()?;
    Some(token).filter(|t| !t.is_empty())
}

/// `product: jvm/app` → `product:\n  type: jvm/app`（整行替换为两行）。
fn expand_product_actions(path: &str, text: &str, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    for (i, line) in text
        .lines()
        .enumerate()
        .skip(selection.start.line as usize)
        .take((selection.end.line - selection.start.line + 1) as usize)
    {
        let Some(value) = product_scalar_value(line) else {
            continue;
        };
        let idx = i as u32;
        out.push(CodeAction {
            title: "Expand 'product' to full form".into(),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, 0),
                        end: Position::new(idx, utf16_len(line)),
                    },
                    text: format!("product:\n  type: {value}"),
                }],
            )],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑦：AmperCollapseToShorthandPropertyIntention ----

/// `product:` 块且唯一子键为紧跟的 `type: <v>`、块随后结束 → 收缩为
/// `product: <v>`。多子键（platforms 等）绝不收缩（不猜合并语义）。
fn collapse_product_actions(
    text: &str,
    selection: Range,
    wrap: impl Fn(TextEdit) -> Vec<(String, Vec<TextEdit>)>,
) -> Vec<CodeAction> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let last = (lines.len() - 1) as u32;
    let lo = selection.start.line.min(last);
    let hi = selection.end.line.min(last);
    for i in lo..=hi {
        let line = lines[i as usize];
        if top_key(line) != Some("product") || !line.trim_end().ends_with(':') {
            continue; // 标量形态走 ⑥ 展开，不是块。
        }
        let Some(child) = lines.get(i as usize + 1) else {
            continue;
        };
        if top_key(child).is_some() || child.trim().is_empty() {
            continue;
        }
        let Some((ck, cv)) = child.trim().split_once(':') else {
            continue;
        };
        if ck.trim() != "type" {
            continue;
        }
        let value = cv.trim();
        if value.is_empty() || value.split_whitespace().count() != 1 {
            continue;
        }
        // 块必须在此结束：下一行为空、顶层键或文件结束。
        let ends = match lines.get(i as usize + 2) {
            None => true,
            Some(l) => l.trim().is_empty() || top_key(l).is_some(),
        };
        if !ends {
            continue;
        }
        let idx = i;
        out.push(CodeAction {
            title: format!("Collapse 'product' to shorthand 'product: {value}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: wrap(TextEdit {
                range: Range {
                    start: Position::new(idx, 0),
                    end: Position::new(idx + 1, utf16_len(child)),
                },
                text: format!("product: {value}"),
            }),
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑧：AmperConvertCatalogDependencyIntention（反向） ----

/// 目录声明键 → GAV 的可解析表：catalog.yaml 缩进行 `key: <gav>`（值须为合法
/// 坐标）；libs.versions.toml `[libraries]` 的内联 `{ module = …, version = … }` 与
/// `[libraries.name]` 节形态。version 缺失或 module 值非坐标 → 不收录
/// （不猜版本）。
fn catalog_gav_entries(doc_path: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        for (name, extract) in [
            (
                "catalog.yaml",
                &catalog_gav_yaml as &dyn Fn(&str) -> Vec<(String, String)>,
            ),
            ("libs.versions.toml", &catalog_gav_toml),
        ] {
            let path = d.join(name).to_string_lossy().replace('\\', "/");
            if let Some(text) = read_doc_text(&path) {
                for (k, g) in extract(&text) {
                    if !out.iter().any(|(ek, _)| ek == &k) {
                        out.push((k, g));
                    }
                }
            }
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    out
}

/// catalog.yaml 形态：缩进的 `key: <gav>` 行。
fn catalog_gav_yaml(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some((k, v)) = trimmed.split_once(':') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if !k.is_empty() && is_maven_coordinate(v) {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

/// 双引号字面量片段里 `key = "value"` 的值（逐键扫描，取首个精确键名）。
fn toml_quoted_value(section: &str, key: &str) -> Option<String> {
    let mut rest = section;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq].trim().trim_start_matches(',').trim();
        let after = rest[eq + 1..].trim_start();
        let (value, tail) = match after.strip_prefix('"') {
            Some(v) => {
                let end = v.find('"')?;
                (&v[..end], &v[end + 1..])
            }
            None => {
                let comma = after.find(',').unwrap_or(after.len());
                (after[..comma].trim(), &after[comma..])
            }
        };
        if name == key {
            return Some(value.to_string());
        }
        rest = tail;
    }
    None
}

/// libs.versions.toml 形态：内联 `name = { module = …, version = … }` 与
/// `[libraries.name]` 节的 `module`/`version` 键。两者都齐才产 GAV。
fn catalog_gav_toml(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut in_libraries = false;
    let mut section: Option<String> = None;
    let mut module: Option<String> = None;
    let mut version: Option<String> = None;
    fn flush(
        section: &Option<String>,
        module: &Option<String>,
        version: &Option<String>,
        out: &mut Vec<(String, String)>,
    ) {
        if let (Some(name), Some(m), Some(v)) = (section, module, version) {
            let gav = format!("{m}:{v}");
            if is_maven_coordinate(&gav) && !out.iter().any(|(k, _)| k == name) {
                out.push((name.clone(), gav));
            }
        }
    }
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            flush(&section, &module, &version, &mut out);
            let inner = line.trim_start_matches('[').trim_end_matches(']');
            if inner == "libraries" {
                in_libraries = true;
                section = None;
            } else if let Some(name) = inner.strip_prefix("libraries.") {
                in_libraries = true;
                section = Some(name.trim().trim_matches('"').to_string());
            } else {
                in_libraries = false;
                section = None;
            }
            module = None;
            version = None;
            continue;
        }
        if !in_libraries || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some(eq) = line.find('=') else { continue };
        let name = line[..eq].trim().trim_matches('"').to_string();
        let rhs = line[eq + 1..].trim();
        if rhs.starts_with('{') && rhs.ends_with('}') {
            if let (Some(m), Some(v)) = (
                toml_quoted_value(&rhs[1..rhs.len() - 1], "module"),
                toml_quoted_value(&rhs[1..rhs.len() - 1], "version"),
            ) {
                flush(&Some(name), &Some(m), &Some(v), &mut out);
            }
        } else if rhs.starts_with('"') {
            let value = rhs.trim_matches('"').to_string();
            match name.as_str() {
                "module" => module = Some(value),
                "version" => version = Some(value),
                _ => {}
            }
        }
    }
    flush(&section, &module, &version, &mut out);
    out
}

/// `$catalog.<k>` / `$libs.<k>` 列表项 → 目录声明可完整解析的 Maven 坐标
/// （AmperConvertCatalogDependencyIntention 反向）。
fn catalog_to_gav_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let entries = catalog_gav_entries(doc_path);
    if entries.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(|s| s.trim()) else {
            continue;
        };
        let key = item
            .strip_prefix("$catalog.")
            .or_else(|| item.strip_prefix("$libs."))
            .map(|k| k.split('@').next().unwrap_or(k).trim());
        let Some(key) = key else { continue };
        let Some((_, gav)) = entries
            .iter()
            .find(|(k, _)| norm_catalog_key(k) == norm_catalog_key(key))
        else {
            continue;
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Replace with Maven coordinates '{gav}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![TextEdit {
                    range: Range {
                        start: Position::new(idx, start_col),
                        end: Position::new(idx, end_col),
                    },
                    text: gav.clone(),
                }],
            )],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑨：AmperCreateCatalogIntention ----

/// 文件末尾追加编辑（自动补齐换行边界）。
fn eof_append_edit(text: &str, addition: &str) -> TextEdit {
    let mut add = addition.to_string();
    if !add.ends_with('\n') {
        add.push('\n');
    }
    let prefix = if text.ends_with('\n') || text.is_empty() {
        ""
    } else {
        "\n"
    };
    let at = text.lines().count() as u32;
    TextEdit {
        range: Range {
            start: Position::new(at, 0),
            end: Position::new(at, 0),
        },
        text: format!("{prefix}{add}"),
    }
}

/// 自文档目录向上找第一个 catalog.yaml（路径 + 文本）。
fn find_catalog_file(doc_path: &str) -> Option<(String, String)> {
    let mut dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_path_buf());
    while let Some(d) = dir {
        let path = d.join("catalog.yaml").to_string_lossy().replace('\\', "/");
        if let Some(text) = read_doc_text(&path) {
            return Some((path, text));
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    None
}

/// GAV 无既有目录命中且工程已使用 catalog.yaml 目录 → 一个动作同时改两个
/// 文件：catalog.yaml 追加 `group.artifact: <GAV>` 条目 + module.yaml 列表项
/// 改为 `$catalog.group.artifact`。目录里 `catalog:` 节存在但后面还有
/// 其他顶层节时放弃（纯文本追加会造出重复顶层键，不做插入式合并）。
fn create_catalog_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let Some((catalog_path, catalog_text)) = find_catalog_file(doc_path) else {
        return Vec::new();
    };
    let vocabulary = catalog_vocabulary(doc_path, doc_text);
    // catalog: 顶层节存在且一直延伸到文件末尾（后面没有别的顶层节）才可追加。
    let mut seen_catalog = false;
    let mut catalog_section_to_eof = false;
    for line in catalog_text.lines() {
        if top_key(line) == Some("catalog") {
            seen_catalog = true;
            catalog_section_to_eof = true;
        } else if seen_catalog && top_key(line).is_some() {
            catalog_section_to_eof = false;
        }
    }
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if !current_top.is_some_and(|k| {
            DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        }) {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item) = trimmed.strip_prefix("- ").map(|s| s.trim()) else {
            continue;
        };
        if !is_maven_coordinate(item) || best_catalog_hit(item, &vocabulary).is_some() {
            continue;
        }
        let key = gav_catalog_candidates(item)[0].clone(); // group.artifact 全形
        let addition = if seen_catalog {
            if !catalog_section_to_eof {
                continue;
            }
            format!("  {key}: {item}\n")
        } else {
            format!("catalog:\n  {key}: {item}\n")
        };
        let start_col = utf16_len(&line[..line.len() - line.trim_start().len() + 2]); // after "- "
        let end_col = utf16_len(line.trim_end());
        out.push(CodeAction {
            title: format!("Create catalog entry '{key}' and use '$catalog.{key}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![
                (
                    catalog_path.clone(),
                    vec![eof_append_edit(&catalog_text, &addition)],
                ),
                (
                    doc_path.to_string(),
                    vec![TextEdit {
                        range: Range {
                            start: Position::new(idx, start_col),
                            end: Position::new(idx, end_col),
                        },
                        text: format!("$catalog.{key}"),
                    }],
                ),
            ],
            data: None,
        });
    }
    out
}

// ---- P10-W4I ⑩：AmperInlineTemplateIntention ----

/// `//path` 相对项目根解析；其余条目相对当前文件所在目录解析
/// （与 runconfigs::resolve_apply_path 同语义的本地副本）。
fn resolve_apply_path_local(root: &str, dir: &str, entry: &str) -> String {
    let root = root.trim_end_matches(['/', '\\']);
    if let Some(rest) = entry.strip_prefix("//") {
        if rest.is_empty() {
            return String::new();
        }
        format!("{root}/{rest}")
    } else if dir.is_empty() {
        entry.to_string()
    } else {
        format!("{}/{}", dir.trim_end_matches(['/', '\\']), entry)
    }
}

/// 选区在 `apply:` 列表项上且模板可读、模板顶层键与 module.yaml 顶层键
/// 无冲突 → 删除该 apply 项并把模板全文追加到 module.yaml 末尾。任何
/// 顶层键冲突（含双方都有 apply:/dependencies: 等）一律放弃，不做合并
/// 推断（AmperMoveToTemplate / AmperInlineTemplateElement 未实现，
/// 见模块注释）。
fn inline_template_actions(doc_path: &str, doc_text: &str, selection: Range) -> Vec<CodeAction> {
    let read = |p: &str| read_doc_text(p);
    let root = crate::project_root_of(doc_path, &read);
    let dir = std::path::Path::new(doc_path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let doc_keys: Vec<&str> = doc_text.lines().filter_map(top_key).collect();
    let lines: Vec<&str> = doc_text.lines().collect();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in doc_text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let idx = i as u32;
        if idx < selection.start.line || idx > selection.end.line {
            continue;
        }
        if current_top != Some("apply") {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(entry) = trimmed
            .strip_prefix("- ")
            .map(|s| s.trim().trim_matches('"'))
        else {
            continue;
        };
        if entry.is_empty() {
            continue;
        }
        let tpath = resolve_apply_path_local(&root, &dir, entry);
        if tpath.is_empty() {
            continue;
        }
        let Some(template) = read_doc_text(&tpath) else {
            continue;
        };
        let t_keys: Vec<&str> = template.lines().filter_map(top_key).collect();
        if t_keys.iter().any(|k| doc_keys.contains(k)) {
            continue;
        }
        // 删除整行（含换行）；末行则删到行尾。
        let del_end = if i + 1 < lines.len() {
            Position::new(idx + 1, 0)
        } else {
            Position::new(idx, utf16_len(line))
        };
        out.push(CodeAction {
            title: format!("Inline template '{entry}'"),
            kind: Some("quickfix".into()),
            preferred: false,
            edits: vec![(
                doc_path.to_string(),
                vec![
                    TextEdit {
                        range: Range {
                            start: Position::new(idx, 0),
                            end: del_end,
                        },
                        text: String::new(),
                    },
                    eof_append_edit(doc_text, &template),
                ],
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
        Range {
            start: Position::new(line, 0),
            end: Position::new(line, 10),
        }
    }

    const PATH: &str = "/p/module.yaml";

    fn mock_host(root: &str) -> openidea_plugin::mock::MockHost {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some(root));
        mock
    }

    #[test]
    fn read_doc_text_falls_back_to_none_without_host_read() {
        // 装好 mock 宿主但不提供文件：read_doc_text 只走 host 读路径，
        // mock 不命中即 None，不再有 std::fs 兜底读真实磁盘。
        let _mock = mock_host("/none");
        assert_eq!(read_doc_text("/none/app/module.yaml"), None);
    }

    #[test]
    fn unknown_key_suggests_nearest_key() {
        let _mock = mock_host("/p");
        let text = "productt:\n  type: jvm/app\n";
        let actions = code_actions_for(PATH, text, sel(0));
        // rename 修复 + missing-product 插入修复（该文本也缺 product）。
        assert_eq!(actions.len(), 2);
        let rename = actions
            .iter()
            .find(|a| a.title == "Rename to 'product'")
            .unwrap();
        let edits = &rename.edits[0].1;
        assert_eq!(edits.len(), 1);
        assert_eq!(
            edits[0].range,
            Range {
                start: Position::new(0, 0),
                end: Position::new(0, 8)
            }
        );
        assert_eq!(edits[0].text, "product");
        assert_eq!(actions[0].edits[0].0, PATH);
    }

    #[test]
    fn edit_distance_over_two_gives_no_guess() {
        let _mock = mock_host("/p");
        let text = "zzzzzzzzz:\n  x: 1\nproduct: jvm/lib\n";
        assert!(code_actions_for(PATH, text, sel(0)).is_empty());
    }

    #[test]
    fn missing_product_inserts_fix_with_exact_range() {
        let _mock = mock_host("/p");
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
    fn valid_module_yaml_has_no_actions_on_non_intention_line() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n";
        // 选区移到无 intention 触发点的行（第 0 行有官方 ExpandShorthand）。
        assert!(code_actions_for(PATH, text, sel(2)).is_empty());
    }

    // ---- ⑪ Maven 坐标清理系列 ----

    #[test]
    fn cleanup_removes_spaces_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor :ktor-core:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove spaces")
            .expect("space fix");
        let edit = &fix.edits[0].1[0];
        // item span：缩进 2 + "- " 2 → 起列 4，item `io.ktor :ktor-core:1.0` 长 22。
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.range.end, Position::new(2, 26));
        assert_eq!(edit.text, "io.ktor:ktor-core:1.0");
    }

    #[test]
    fn cleanup_removes_slashes_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor/ktor:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove slashes")
            .expect("slash fix");
        assert_eq!(&fix.edits[0].1[0].text, "io.ktor.ktor:1.0");
        // 反斜杠同面。
        let text2 = "product: jvm/lib\ndependencies:\n  - g\\a:1.0\n";
        let fix2 = code_actions_for(PATH, text2, sel(2))
            .into_iter()
            .find(|a| a.title == "Remove slashes")
            .expect("backslash fix");
        assert_eq!(&fix2.edits[0].1[0].text, "g.a:1.0");
    }

    #[test]
    fn cleanup_removes_trailing_dots_in_dependency_item() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor.:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Remove trailing dots")
            .expect("trailing dots fix");
        assert_eq!(&fix.edits[0].1[0].text, "io.ktor:1.0");
    }

    #[test]
    fn cleanup_chain_is_mutually_exclusive_like_official_validate() {
        // 官方 validate 逐条 return：含空格优先报 Space，不给 Slash/Dots。
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - io.ktor /ktor .:1.0\n";
        let actions = code_actions_for(PATH, text, sel(2));
        let titles: Vec<&str> = actions.iter().map(|a| a.title.as_str()).collect();
        assert!(titles.contains(&"Remove spaces"), "{titles:?}");
        assert!(!titles.contains(&"Remove slashes"), "{titles:?}");
        assert!(!titles.contains(&"Remove trailing dots"), "{titles:?}");
    }

    #[test]
    fn cleanup_skips_refs_and_clean_items_and_non_dep_lines() {
        let _mock = mock_host("/p");
        // 引用项与干净坐标不触发；description 值含空格非依赖列表不触发。
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n  - io.ktor:ktor:1.0\ndescription: has space\n";
        for line in 2..5u32 {
            let actions = code_actions_for(PATH, text, sel(line));
            assert!(
                !actions
                    .iter()
                    .any(|a| a.title.starts_with("Remove spaces")
                        || a.title.starts_with("Remove slashes")
                        || a.title.starts_with("Remove trailing dots")),
                "line {line}: {:?}",
                actions.iter().map(|a| &a.title).collect::<Vec<_>>()
            );
        }
    }

    // ---- P10-W4I：官方 intentions 文本变换子集 ----

    #[test]
    fn expand_product_shorthand_offered() {
        let _mock = mock_host("/p");
        let text = "product: jvm/app\ndependencies:\n  - x:y:z\n";
        let actions = code_actions_for(PATH, text, sel(0));
        let fix = actions
            .iter()
            .find(|a| a.title == "Expand 'product' to full form")
            .expect("scalar product must offer official ExpandShorthand");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.text, "product:\n  type: jvm/app");
    }

    #[test]
    fn collapse_product_block_to_shorthand_offered() {
        let _mock = mock_host("/p");
        let text = "product:\n  type: jvm/app\ndependencies:\n  - x:y:z\n";
        let selection = Range {
            start: Position::new(0, 0),
            end: Position::new(1, 10),
        };
        let actions = code_actions_for(PATH, text, selection);
        let fix = actions
            .iter()
            .find(|a| a.title == "Collapse 'product' to shorthand 'product: jvm/app'")
            .expect("single-key type block must offer official CollapseToShorthand");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(0, 0));
        assert_eq!(edit.range.end, Position::new(1, 15));
        assert_eq!(edit.text, "product: jvm/app");
    }

    #[test]
    fn collapse_rejected_when_block_has_more_keys() {
        let _mock = mock_host("/p");
        let text = "product:\n  type: jvm/app\n  platforms: [jvm]\n";
        let selection = Range {
            start: Position::new(0, 0),
            end: Position::new(1, 10),
        };
        assert!(code_actions_for(PATH, text, selection).is_empty());
    }

    #[test]
    fn catalog_reference_resolves_back_to_maven_coordinates() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor.client\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Replace with Maven coordinates 'io.ktor:ktor-client-core:3.2.0'")
            .expect("resolvable catalog ref must offer official ConvertCatalogDependency");
        let edit = &fix.edits[0].1[0];
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.text, "io.ktor:ktor-client-core:3.2.0");
    }

    #[test]
    fn toml_lib_reference_resolves_back_to_maven_coordinates() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let toml =
            "[libraries]\nktor = { module = \"io.ktor:ktor-client-core\", version = \"3.2.0\" }\n";
        mock.add_file("/proj/libs.versions.toml", toml);
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - $libs.ktor\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            actions
                .iter()
                .any(|a| a.title
                    == "Replace with Maven coordinates 'io.ktor:ktor-client-core:3.2.0'"),
            "toml-resolvable $libs ref must offer the action: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn toml_ref_without_version_gives_no_guess() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file(
            "/proj/libs.versions.toml",
            "[libraries.ktor]\nmodule = \"io.ktor:ktor-client-core\"\n",
        );
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\ndependencies:\n  - $libs.ktor\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn unresolvable_gav_offers_create_catalog_entry() {
        let (_mock, path) = catalog_project("catalog:\n  other: y\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| {
                a.title
                    == "Create catalog entry 'io.ktor.ktor-client-core' and use '$catalog.io.ktor.ktor-client-core'"
            })
            .expect("unhit GAV with a catalog file must offer official CreateCatalog");
        // 双文件编辑：catalog.yaml 追加条目 + module.yaml 列表项替换。
        assert_eq!(fix.edits.len(), 2);
        assert_eq!(fix.edits[0].0, "/proj/catalog.yaml");
        // catalog: 节已存在 → 条目追加进节内，不带 "catalog:" 前缀。
        assert_eq!(
            fix.edits[0].1[0].text,
            "  io.ktor.ktor-client-core: io.ktor:ktor-client-core:3.2.0\n"
        );
        assert_eq!(fix.edits[1].1[0].text, "$catalog.io.ktor.ktor-client-core");
    }

    #[test]
    fn create_catalog_skipped_when_gav_already_resolves() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Create catalog entry")),
            "existing hit goes through the ③ replace action, not CreateCatalog"
        );
    }

    /// 建 mock 工程：`app/module.yaml` + 模板 `templates/t.module-template.yaml`。
    fn template_project(template: &str) -> (openidea_plugin::mock::MockHost, String) {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/templates/t.module-template.yaml", template);
        (mock, "/proj/app/module.yaml".to_string())
    }

    #[test]
    fn inline_template_offered_without_key_conflicts() {
        let (_mock, path) = template_project("test-dependencies:\n  - $catalog.ktor\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\ndependencies:\n  - x:y:z\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Inline template '//templates/t.module-template.yaml'")
            .expect("conflict-free template must offer official InlineTemplate");
        let edits = &fix.edits[0].1;
        assert_eq!(edits.len(), 2);
        // 编辑一：整行删除 apply 项。
        assert_eq!(edits[0].range.start, Position::new(2, 0));
        assert_eq!(edits[0].range.end, Position::new(3, 0));
        assert_eq!(edits[0].text, "");
        // 编辑二：模板全文追加到文件末尾。
        assert_eq!(edits[1].range.start, Position::new(5, 0));
        assert_eq!(edits[1].text, "test-dependencies:\n  - $catalog.ktor\n");
    }

    #[test]
    fn inline_template_skipped_on_top_key_conflict() {
        let (_mock, path) = template_project("product:\n  type: jvm/lib\n");
        let text = "product: jvm/app\napply:\n  - //templates/t.module-template.yaml\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn inline_template_skipped_when_template_unreadable() {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        let path = "/proj/app/module.yaml".to_string();
        let text = "product: jvm/app\napply:\n  - //templates/missing.yaml\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn non_config_file_has_no_actions() {
        let _mock = mock_host("/p");
        assert!(code_actions_for("/p/Main.kt", "productt:\n", sel(0)).is_empty());
    }

    // ---- Task 8 ③：bad-dependency / 原始 GAV → catalog key 替换 ----

    /// 建 mock 工程：`app/module.yaml` + 根目录 `catalog.yaml`，返回 (mock 句柄, doc 路径)。
    /// mock 是线程本地的，句柄必须由测试持有否则宿主被卸载。
    fn catalog_project(catalog: &str) -> (openidea_plugin::mock::MockHost, String) {
        let mock = mock_host("/proj");
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/catalog.yaml", catalog);
        (mock, "/proj/app/module.yaml".to_string())
    }

    #[test]
    fn raw_gav_reverse_lookup_suggests_catalog_key() {
        let (_mock, path) =
            catalog_project("catalog:\n  ktor.client: io.ktor:ktor-client-core:3.2.0\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        let fix = actions
            .iter()
            .find(|a| a.title == "Use catalog key '$catalog.ktor.client'")
            .expect("GAV must reverse to the declared catalog key");
        let edit = &fix.edits[0].1[0];
        // 整个 item 文本被替换为 $catalog.<key>。
        assert_eq!(edit.range.start, Position::new(2, 4));
        assert_eq!(edit.text, "$catalog.ktor.client");
    }

    #[test]
    fn artifact_only_catalog_key_also_suggested() {
        let (_mock, path) = catalog_project("catalog:\n  ktor-client-core: x\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:1.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Use catalog key '$catalog.ktor-client-core'"),
            "artifact-segment match must hit: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn gav_without_catalog_hit_gives_no_guess() {
        let (_mock, path) = catalog_project("catalog:\n  unrelated: y\n");
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let actions = code_actions_for(&path, text, sel(2));
        // 无命中 → 不做猜测性 key 建议；但官方 CreateCatalog 会建新条目（见 ⑨）。
        assert!(
            !actions
                .iter()
                .any(|a| a.title.starts_with("Use catalog key")),
            "no wrong-key guess: {:?}",
            actions.iter().map(|a| &a.title).collect::<Vec<_>>()
        );
    }

    #[test]
    fn catalog_reference_and_module_ref_get_no_replace_fix() {
        let (_mock, path) = catalog_project("catalog:\n  ktor: y\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n";
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
    }

    #[test]
    fn referenced_catalog_keys_in_doc_count_as_vocabulary() {
        // 词表 = 声明键 ∪ 文档内已引用键：文档里已用过的 $catalog.ktor 也可建议。
        let (_mock, path) = catalog_project("catalog:\n  other: y\n");
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - io.ktor:ktor:1\n";
        let actions = code_actions_for(&path, text, sel(3));
        assert!(
            actions
                .iter()
                .any(|a| a.title == "Use catalog key '$catalog.ktor'")
        );
    }
}
