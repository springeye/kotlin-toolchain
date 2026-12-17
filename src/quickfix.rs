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

    out
}

// ---- D6-1 ④：invalid-product-type → 合法值改写 ----

/// 依赖项是否为 bad-dependency 形态（与 `diagnostics_check::
/// dependencie_problem` 同语义）：非引用、非合法坐标/官方简写。
fn is_bad_dependency_item(item: &str) -> bool {
    if item.is_empty() || item.starts_with('#') {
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
        if !is_bad_dependency_item(item) {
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
    fn valid_module_yaml_has_no_actions() {
        let _mock = mock_host("/p");
        let text = "product: jvm/lib\ndependencies:\n  - $catalog.stdlib\n";
        assert!(code_actions_for(PATH, text, sel(0)).is_empty());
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
        assert!(code_actions_for(&path, text, sel(2)).is_empty());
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
