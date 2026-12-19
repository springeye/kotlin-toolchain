//! document-indexer（Batch G / P2）：跨文件关联图（SDK 1.24 `indexing`
//! export，API 1.2 图谱 + API 1.3 Find Usages / Rename）。
//!
//! 官方对应（gap-report §3.6 / feasibility-verdict §3.2 Batch G/J 行）：
//! - `AmperCatalogUsagesSearcher` / `AmperEnumUsagesSearcher`（referencesSearch）：
//!   SDK 无 ReferencesProvider trait（report-w2d 裁定），feasibility-verdict
//!   改判 **可做**——document-indexer 的 `references` 边驱动宿主 Find Usages
//!   / Rename，无需 references export（verdict 证据 indexing.wit:49-58 +
//!   plugins/indexing.md:61-94）。纯函数核心（kotlinnav.rs）此前无接线通道，
//!   本模块即接线层：逐文档发布边，宿主建图后从图谱回答。
//! - `AmperPathReferenceContributor` / `AmperTemplateFileReferenceContributor`
//!   （**勉强可做**）：`//dir` 模块与 `*.module-template.yaml` 模板引用进图
//!   （Go to Declaration / Find Usages / 引用文本 Rename）；目录/文件本体
//!   的磁盘改名无 API（rename 边只编辑文本），偏离已文档化。
//! - Platform/…/ModuleDirectory reference contributors 的 P2 M 行（部分）：
//!   project.yaml `modules:` 裸目录名条目同 `//` 语义进图。
//!
//! 图谱 key 约定（宿主按原文精确比较，`#` 前缀做命名空间）：
//! - `catalog#<key>`——`$catalog.<key>` / `$libs.<key>` 引用 ↔ catalog.yaml /
//!   libs.versions.toml 声明（含 Gradle 折叠别名双发布）。
//! - `path#//<root-relative>`——`//path` 引用 ↔ 目标 module.yaml / 模板文件
//!   定义（空 range = 文件起点位置定义，Find Usages / Rename 跳过之）；
//!   project.yaml `modules:` 裸名发布为同键引用。
//! - `enum#type=<member>`——product.type 枚举成员值引用（块式 `type:`、
//!   行内简式 `product: <member>`、内联 map `{type: <member>}`）；枚举值
//!   声明在 schema 里、无文档内定义，故只发布引用边。
//!
//! 边界（对齐 plugins/indexing.md）：锚必须恰好覆盖名字本体（UTF-16 列）；
//! 上限 4096 definitions/references per document，超出截断（宿主对超限文档
//! 的处理是不索引，此处按上限产出即可）。

use openidea_plugin::indexing::{Anchor, Document, DocumentIndexer, Edges};
use openidea_plugin::{Position, Range};

/// product.type 合法成员（completion.rs PRODUCT_TYPES 同表；单一事实源在
/// schema，此处按既有 hover/references 语义对齐 `type` 键）。
const PRODUCT_TYPES: [&str; 3] = ["jvm/app", "jvm/lib", "kmp/lib"];

/// catalog 引用前缀（与 completion::REF_PREFIXES 同口径）。
const REF_PREFIXES: [&str; 2] = ["$catalog.", "$libs."];

/// catalog key 段允许字符（catalogrefs::is_key_char 同义）。
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'
}

/// `//path` 引用 token 允许字符（completion.rs path_at 同口径）。
fn is_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '@')
}

/// 行内字节偏移前的 UTF-16 列数。
fn utf16_col(line: &str, byte_idx: usize) -> u32 {
    line[..byte_idx].chars().map(|c| c.len_utf16() as u32).sum()
}

/// 位置 `col`（UTF-16）之前是否处于 `#` 注释内（catalogrefs::in_comment 同义）。
fn in_comment(line: &str, col: u32) -> bool {
    let mut off = 0u32;
    for ch in line.chars() {
        if off >= col {
            break;
        }
        if ch == '#' {
            return true;
        }
        off += ch.len_utf16() as u32;
    }
    false
}

/// 一行内全部 `$catalog.<key>` / `$libs.<key>` 引用的 key 段锚（注释行剔除，
/// 前缀键按完整 key 段严格相等）。返回 `(key, key 段 span)`。
pub fn catalog_ref_anchors(text: &str) -> Vec<(String, Range)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        for prefix in REF_PREFIXES {
            let mut from = 0usize;
            while let Some(pos) = line[from..].find(prefix) {
                let start_byte = from + pos;
                let start_col = utf16_col(line, start_byte);
                let after = start_byte + prefix.len();
                let key: String = line[after..]
                    .chars()
                    .take_while(|c| is_key_char(*c))
                    .collect();
                if key.is_empty() {
                    from = start_byte + 1;
                    continue;
                }
                let key_col = start_col + prefix.chars().count() as u32;
                let end_col = key_col + key.encode_utf16().count() as u32;
                if !in_comment(line, start_col) {
                    out.push((
                        key.clone(),
                        Range::new(Position::new(idx, key_col), Position::new(idx, end_col)),
                    ));
                }
                from = after + key.len();
            }
        }
    }
    out
}

/// 一行内全部 `//project-root-relative` 路径引用 token（URL scheme 的
/// `https://…` 不算，`:` 紧邻 `//` 前剔除）。返回 `(token, token span)`。
pub fn path_ref_anchors(text: &str) -> Vec<(String, Range)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let mut from = 0usize;
        while let Some(rel) = line[from..].find("//") {
            let start_byte = from + rel;
            // URL guard（path_at 同口径）：`:` 直接贴在 `//` 前。
            if start_byte > 0 && line[..start_byte].ends_with(':') {
                from = start_byte + 2;
                continue;
            }
            let end_byte = line[start_byte..]
                .find(|c: char| !is_path_char(c))
                .map(|r| start_byte + r)
                .unwrap_or(line.len());
            let token_len = end_byte - start_byte;
            if token_len > 2 {
                let col = utf16_col(line, start_byte);
                let end_col = col + line[start_byte..end_byte].encode_utf16().count() as u32;
                out.push((
                    line[start_byte..end_byte].to_string(),
                    Range::new(Position::new(idx, col), Position::new(idx, end_col)),
                ));
            }
            from = end_byte.max(start_byte + 2);
        }
    }
    out
}

/// product.type 枚举成员值锚：三种实测形态——块式 `type: <member>`（任意
/// 缩进）、行内简式 `product: <member>`、内联 map `product: {type: <member>,
/// …}`。注释行剔除。返回 `(member, value span)`。
pub fn product_type_anchors(text: &str) -> Vec<(String, Range)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // `key: value`（块式 type / 简式 product）。
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let rest = v.trim();
            // 内联 map 形态：`product: {type: jvm/app, …}`（值止于 `,`/`}`）。
            let value = if key == "product" && rest.starts_with("{type:") {
                rest.trim_start_matches("{type:")
                    .split([',', '}'])
                    .next()
                    .unwrap_or("")
                    .trim()
            } else {
                rest
            };
            let wanted = (key == "type" && !value.contains(' ')) || key == "product";
            if wanted && PRODUCT_TYPES.contains(&value) {
                let after = line.find(':').unwrap() + 1;
                let tail = &line[after..];
                let lead = tail.len() - tail.trim_start().len();
                let base = utf16_col(line, after + lead);
                // 内联 map 里值前有 `{type:`，起点按值文本回找。
                let val_col = tail.find(value).map(|b| utf16_col(line, after + b));
                let start = val_col.unwrap_or(base);
                let end = start + value.encode_utf16().count() as u32;
                out.push((
                    value.to_string(),
                    Range::new(Position::new(idx, start), Position::new(idx, end)),
                ));
            }
        }
    }
    out
}

/// project.yaml 顶层 `modules:` 列表项的裸目录名锚（`- app` → 名字 span）。
/// 列表终止于首个非更深层缩进行。
pub fn project_module_anchors(text: &str) -> Vec<(String, Range)> {
    let mut out = Vec::new();
    let mut in_list = false;
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let trimmed = line.trim_start();
        if !in_list {
            if trimmed == "modules:" && !line.starts_with(char::is_whitespace) {
                in_list = true;
            }
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            break; // 顶层下一键：modules 列表结束。
        }
        let Some(item) = trimmed.strip_prefix("- ") else {
            break; // 非列表项（缩进键等）：列表结束。
        };
        let name: String = item.trim().trim_matches(['"', '\'']).to_string();
        if name.is_empty() || name.starts_with("//") {
            continue; // `//` 形态由 path_ref_anchors 负责。
        }
        let byte_start = line.len() - item.len();
        let byte_name = byte_start + (item.len() - item.trim().len());
        let start = utf16_col(line, byte_name);
        let end = start + name.encode_utf16().count() as u32;
        out.push((
            name,
            Range::new(Position::new(idx, start), Position::new(idx, end)),
        ));
    }
    out
}

/// catalog.yaml 声明锚：优先顶层 `catalog:` 段内的 `<key>:` 名字行；无
/// `catalog:` 段时回落全部裸名字行（扁平形态项目）。返回 `(key, name span)`。
pub fn catalog_decl_anchors(text: &str) -> Vec<(String, Range)> {
    let section_at = text
        .lines()
        .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace));
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let name = &trimmed[..colon];
        if name.is_empty() || !name.chars().all(is_key_char) {
            continue;
        }
        if let Some(sec) = section_at {
            // 只收 catalog: 段内（其后且缩进更深）的名字行。
            if i <= sec || !line.starts_with(char::is_whitespace) {
                continue;
            }
        }
        let byte_start = line.len() - trimmed.len();
        let start = utf16_col(line, byte_start);
        let end = start + name.encode_utf16().count() as u32;
        out.push((
            name.to_string(),
            Range::new(Position::new(idx, start), Position::new(idx, end)),
        ));
    }
    out
}

/// libs.versions.toml 声明锚：`[libraries.<key>]` / `[versions.<key>]` 段头
/// 与 `[libraries]` 段内 `name = …` 行内赋值。返回 `(key, name span)`。
pub fn toml_decl_anchors(text: &str) -> Vec<(String, Range)> {
    let mut out = Vec::new();
    let mut inline_section = false;
    for (i, line) in text.lines().enumerate() {
        let idx = i as u32;
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inline_section = trimmed == "[libraries]" || trimmed == "[versions]";
            let Some(end) = trimmed.find(']') else {
                continue;
            };
            let inner = &trimmed[1..end];
            let segs: Vec<&str> = inner.splitn(2, '.').collect();
            if segs.len() == 2 && (segs[0] == "libraries" || segs[0] == "versions") {
                let key = segs[1];
                let line_col = line.len() - line.trim_start().len();
                let key_off = 1 + segs[0].len() + 1; // `[` + section + `.`
                let start = utf16_col(line, line_col + key_off);
                let end = start + key.encode_utf16().count() as u32;
                out.push((
                    key.to_string(),
                    Range::new(Position::new(idx, start), Position::new(idx, end)),
                ));
            }
            continue;
        }
        if trimmed.starts_with('#') || !inline_section {
            continue;
        }
        let Some(eq) = trimmed.find('=') else {
            continue;
        };
        let name = trimmed[..eq].trim().trim_matches('"');
        if !name.is_empty() && name.chars().all(is_key_char) {
            let byte_start = line.len() - line.trim_start().len();
            let start = utf16_col(line, byte_start);
            let end = start + name.encode_utf16().count() as u32;
            out.push((
                name.to_string(),
                Range::new(Position::new(idx, start), Position::new(idx, end)),
            ));
        }
    }
    out
}

/// Gradle 折叠别名：`my-lib` / `my_lib` 的段分隔与 `.` 等价，发布声明时
/// 同时发布点折叠形态（`$libs.my.lib` 引用键命中），span 相同。
fn folded_keys(name: &str) -> Vec<String> {
    let mut keys = vec![name.to_string()];
    if name.contains('-') || name.contains('_') {
        let folded: String = name
            .split(['-', '_', '.'])
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(".");
        if folded != name {
            keys.push(folded);
        }
    }
    keys
}

/// `path` 相对 `root` 的项目根相对路径（双方统一正斜杠后前缀剥离）；
/// 不在 root 下或恰为 root 时 None。
fn rel_under_root(root: &str, path: &str) -> Option<String> {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_string();
    let r = norm(root);
    let p = norm(path);
    if r.is_empty() || !p.starts_with(&r) || p.len() == r.len() {
        return None;
    }
    let rest = &p[r.len()..];
    rest.strip_prefix('/')
        .map(|s| s.to_string())
        .or(if rest.is_empty() {
            None
        } else {
            Some(rest.to_string())
        })
}

/// 单文档 → 图谱边（纯函数；`root` 为 project.yaml 项目根，与 `//path`
/// 解析语义一致）。仅配置/模板/目录文件发布边，其余文档空集。
pub fn index_doc(doc_path: &str, text: &str, root: &str) -> Edges {
    let norm = doc_path.replace('\\', "/");
    let file = norm.rsplit('/').next().unwrap_or("");
    let is_yaml_config = matches!(file, "project.yaml" | "module.yaml" | "catalog.yaml");
    let is_template = file.ends_with(".module-template.yaml");
    let is_toml = file == "libs.versions.toml";
    if !is_yaml_config && !is_template && !is_toml {
        return Edges::default();
    }
    let mut edges = Edges::default();
    // ---- references（Find Usages / Rename / Go to Declaration 的入口锚）。
    if !is_toml {
        for (key, r) in catalog_ref_anchors(text) {
            edges.references.push(Anchor {
                key: format!("catalog#{key}"),
                range: r,
            });
        }
        for (token, r) in path_ref_anchors(text) {
            edges.references.push(Anchor {
                key: format!("path#{token}"),
                range: r,
            });
        }
        for (member, r) in product_type_anchors(text) {
            edges.references.push(Anchor {
                key: format!("enum#type={member}"),
                range: r,
            });
        }
    }
    if file == "project.yaml" {
        for (name, r) in project_module_anchors(text) {
            edges.references.push(Anchor {
                key: format!("path#//{name}"),
                range: r,
            });
        }
    }
    // ---- definitions。
    match file {
        "catalog.yaml" => {
            for (key, r) in catalog_decl_anchors(text) {
                for k in folded_keys(&key) {
                    edges.definitions.push(Anchor {
                        key: format!("catalog#{k}"),
                        range: r,
                    });
                }
            }
        }
        "libs.versions.toml" => {
            for (key, r) in toml_decl_anchors(text) {
                for k in folded_keys(&key) {
                    edges.definitions.push(Anchor {
                        key: format!("catalog#{k}"),
                        range: r,
                    });
                }
            }
        }
        "module.yaml" => {
            // 定义锚为空 range（= 文件起点位置定义）：Go to Declaration 落
            // 文件头，Find Usages / Rename 按文档跳过位置锚。key 是模块目录
            // 相对根的路径（module.yaml 本身不含在 key 里）。
            if let Some(rel) = rel_under_root(root, &norm)
                && let Some(dir) = rel.strip_suffix("/module.yaml")
                && !dir.is_empty()
            {
                edges.definitions.push(Anchor {
                    key: format!("path#//{dir}"),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                });
            }
        }
        _ if is_template => {
            if let Some(rel) = rel_under_root(root, &norm)
                && !rel.is_empty()
            {
                edges.definitions.push(Anchor {
                    key: format!("path#//{rel}"),
                    range: Range::new(Position::new(0, 0), Position::new(0, 0)),
                });
            }
        }
        _ => {}
    }
    // 宿主上限：4096 definitions / references per document（超出文档不索引，
    // 此处截断保证不越限）。
    const CAP: usize = 4096;
    edges.definitions.truncate(CAP);
    edges.references.truncate(CAP);
    edges
}

impl DocumentIndexer for crate::Main {
    fn index(&mut self, doc: &Document) -> Edges {
        // 项目根走 project.yaml 判定（与 `//path` 定义解析同一语义）；无
        // 项目资源时回退文档目录（rel 解析自然落空，仅引用边仍发布）。
        let handle = openidea_plugin::host::project_of(&doc.path);
        let read = |p: &str| handle.as_ref().and_then(|pj| pj.read_file(p).ok());
        let root = crate::project_yaml_root_of(&doc.path, &read);
        index_doc(&doc.path, &doc.text, &root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- catalog_ref_anchors ----

    #[test]
    fn catalog_refs_cover_both_prefixes_and_skip_comments() {
        let text = "dependencies:\n  - $catalog.ktor\n  - $libs.androidx.activity.compose\n  # - $catalog.ktor\n  - $catalog.ktor.client\n";
        let got = catalog_ref_anchors(text);
        assert_eq!(got.len(), 3, "注释行剔除: {got:?}");
        let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"ktor"));
        assert!(keys.contains(&"androidx.activity.compose"));
        assert!(keys.contains(&"ktor.client"));
        // 锚只覆盖 key 段（rename 替换目标）：$catalog.ktor → 列 13..17。
        let (k, r) = &got[0];
        assert_eq!(k, "ktor");
        assert_eq!(r.start, Position::new(1, 13));
        assert_eq!(r.end, Position::new(1, 17));
    }

    #[test]
    fn catalog_refs_distinguish_prefix_keys_on_same_line() {
        let text = "deps: [$catalog.ktor, $catalog.ktor.client]\n";
        let got = catalog_ref_anchors(text);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "ktor");
        assert_eq!(got[1].0, "ktor.client");
    }

    // ---- path_ref_anchors ----

    #[test]
    fn path_refs_find_templates_and_modules_not_urls() {
        let text = "apply:\n  - //templates/compose.module-template.yaml\ndepends:\n  - //shared\nurl: https://example.com/a\n";
        let got = path_ref_anchors(text);
        assert_eq!(got.len(), 2, "URL 的 // 不算: {got:?}");
        assert_eq!(got[0].0, "//templates/compose.module-template.yaml");
        assert_eq!(got[1].0, "//shared");
        assert_eq!(got[1].1.start, Position::new(3, 4));
    }

    // ---- product_type_anchors ----

    #[test]
    fn product_type_hits_block_shorthand_and_inline_map_forms() {
        let text = "product: jvm/app\nproduct:\n  type: kmp/lib\nproduct: {type: jvm/lib, platforms: [jvm]}\nproduct: lib\n";
        let got = product_type_anchors(text);
        let members: Vec<&str> = got.iter().map(|(m, _)| m.as_str()).collect();
        assert_eq!(members, vec!["jvm/app", "kmp/lib", "jvm/lib"]);
        // 简式锚覆盖值 token（`product: jvm/app` → 列 9..16）。
        assert_eq!(got[0].1.start, Position::new(0, 9));
        assert_eq!(got[0].1.end, Position::new(0, 16));
        // 非法枚举值不发布。
        assert!(!members.contains(&"lib"));
    }

    // ---- project_module_anchors ----

    #[test]
    fn project_modules_bare_names_are_anchored_until_list_ends() {
        let text = "modules:\n  - app\n  - lib\n\nother: 1\n";
        let got = project_module_anchors(text);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "app");
        assert_eq!(got[0].1.start, Position::new(1, 4));
        assert_eq!(got[1].0, "lib");
        // 空行不断列表（`- lib` 在空行之后仍收集）。
        let text2 = "modules:\n  - app\n\n  - lib\n";
        assert_eq!(project_module_anchors(text2).len(), 2);
    }

    // ---- catalog_decl_anchors / toml_decl_anchors ----

    #[test]
    fn catalog_decls_prefer_catalog_section() {
        let text = "defaults:\n  jvm:\n    ktor: io.ktor:x\n\ncatalog:\n  ktor: io.ktor:x\n  mylib: com.example:mylib:1.0\n";
        let got = catalog_decl_anchors(text);
        let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(
            keys,
            vec!["ktor", "mylib"],
            "defaults 段嵌套键不发布: {got:?}"
        );
        assert_eq!(got[0].1.start.line, 5);
    }

    #[test]
    fn catalog_decls_fall_back_to_flat_form_without_section() {
        let text = "ktor: io.ktor:x\nmylib: com.example:mylib:1.0\n";
        let got = catalog_decl_anchors(text);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "ktor");
    }

    #[test]
    fn toml_decls_cover_section_headers_and_inline_assignments() {
        let text = "[versions]\nktor = \"3.2.0\"\n\n[libraries]\nandroidx-activity-compose = { module = \"x\" }\n";
        let got = toml_decl_anchors(text);
        let keys: Vec<&str> = got.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["ktor", "androidx-activity-compose"]);
    }

    // ---- folded_keys ----

    #[test]
    fn folded_keys_publish_dot_form_for_dashed_names() {
        assert_eq!(folded_keys("ktor"), vec!["ktor"]);
        assert_eq!(
            folded_keys("androidx-activity-compose"),
            vec!["androidx-activity-compose", "androidx.activity.compose"]
        );
    }

    // ---- rel_under_root ----

    #[test]
    fn rel_under_root_strips_prefix_and_normalizes_separators() {
        assert_eq!(
            rel_under_root("/proj", "/proj/app/module.yaml"),
            Some("app/module.yaml".to_string())
        );
        assert_eq!(rel_under_root("/proj", "/proj"), None);
        assert_eq!(rel_under_root("/proj", "/other/module.yaml"), None);
        assert_eq!(
            rel_under_root("C:/proj", "C:\\proj\\app\\module.yaml"),
            Some("app/module.yaml".to_string())
        );
    }

    // ---- index_doc 集成 ----

    const ROOT: &str = "/proj";

    #[test]
    fn index_doc_module_yaml_publishes_refs_and_path_definition() {
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\napply:\n  - //templates/compose.module-template.yaml\n";
        let edges = index_doc("/proj/app/module.yaml", text, ROOT);
        assert_eq!(edges.definitions.len(), 1);
        assert_eq!(edges.definitions[0].key, "path#//app");
        assert_eq!(
            edges.definitions[0].range,
            Range::new(Position::new(0, 0), Position::new(0, 0)),
            "位置定义锚"
        );
        let keys: Vec<&str> = edges.references.iter().map(|a| a.key.as_str()).collect();
        assert!(keys.contains(&"catalog#ktor"));
        assert!(keys.contains(&"path#//templates/compose.module-template.yaml"));
        assert!(keys.contains(&"enum#type=jvm/app"));
    }

    #[test]
    fn index_doc_reference_key_matches_template_definition_key() {
        // 引用与定义的 key 必须逐字相等（宿主按原文比较）。
        let module = index_doc(
            "/proj/app/module.yaml",
            "apply:\n  - //templates/compose.module-template.yaml\n",
            ROOT,
        );
        let template = index_doc(
            "/proj/templates/compose.module-template.yaml",
            "product: jvm/lib\n",
            ROOT,
        );
        let ref_key = &module.references[0].key;
        assert_eq!(ref_key, "path#//templates/compose.module-template.yaml");
        assert_eq!(&template.definitions[0].key, ref_key);
    }

    #[test]
    fn index_doc_project_yaml_publishes_module_name_refs() {
        let edges = index_doc("/proj/project.yaml", "modules:\n  - app\n  - lib\n", ROOT);
        let keys: Vec<&str> = edges.references.iter().map(|a| a.key.as_str()).collect();
        assert_eq!(keys, vec!["path#//app", "path#//lib"]);
        // project.yaml 里 app 名字与 app/module.yaml 定义同键闭环。
        let module = index_doc("/proj/app/module.yaml", "product: jvm/app\n", ROOT);
        assert_eq!(module.definitions[0].key, "path#//app");
    }

    #[test]
    fn index_doc_catalog_yaml_publishes_folded_definitions() {
        let text = "catalog:\n  ktor: io.ktor:x\n  androidx-activity-compose: a:b:c\n";
        let edges = index_doc("/proj/catalog.yaml", text, ROOT);
        let keys: Vec<&str> = edges.definitions.iter().map(|a| a.key.as_str()).collect();
        assert!(keys.contains(&"catalog#ktor"));
        assert!(keys.contains(&"catalog#androidx-activity-compose"));
        assert!(keys.contains(&"catalog#androidx.activity.compose"));
        // 引用键命中折叠定义。
        let module = index_doc(
            "/proj/app/module.yaml",
            "dependencies:\n  - $libs.androidx.activity.compose\n",
            ROOT,
        );
        assert!(keys.contains(&module.references[0].key.as_str()));
    }

    #[test]
    fn index_doc_toml_catalog_publishes_folded_definitions() {
        let text = "[versions]\nktor = \"3.2.0\"\n[libraries]\nandroidx-activity-compose = { module = \"x\" }\n";
        let edges = index_doc("/proj/gradle/libs.versions.toml", text, ROOT);
        let keys: Vec<&str> = edges.definitions.iter().map(|a| a.key.as_str()).collect();
        assert!(keys.contains(&"catalog#ktor"));
        assert!(keys.contains(&"catalog#androidx.activity.compose"));
        assert!(edges.references.is_empty(), "toml 不发布引用边");
    }

    #[test]
    fn index_doc_ignores_unrelated_files() {
        assert!(
            index_doc("/proj/src/Main.kt", "class A\n", ROOT)
                .definitions
                .is_empty()
        );
        let random = index_doc("/proj/random.yaml", "foo:\n  - $catalog.ktor\n", ROOT);
        assert!(random.references.is_empty());
        assert!(random.definitions.is_empty());
    }

    #[test]
    fn index_doc_without_root_still_publishes_reference_edges() {
        let edges = index_doc(
            "/elsewhere/module.yaml",
            "dependencies:\n  - $catalog.ktor\n",
            "/proj",
        );
        assert!(edges.definitions.is_empty(), "模块不在项目根下：无路径定义");
        let keys: Vec<&str> = edges.references.iter().map(|a| a.key.as_str()).collect();
        assert!(keys.contains(&"catalog#ktor"));
    }

    // ---- Main 接线（mock 宿主） ----

    #[test]
    fn main_indexer_delegates_with_project_root() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_project_root(Some(ROOT));
        // project_yaml_root_of 需要读到 project.yaml（mock add_file 内存 FS）。
        mock.add_file(&format!("{ROOT}/project.yaml"), "modules:\n  - app\n");
        let mut main = crate::Main::default();
        let doc = Document {
            path: format!("{ROOT}/app/module.yaml"),
            text: "dependencies:\n  - $catalog.ktor\n".to_string(),
            symbols: Vec::new(),
        };
        let edges = openidea_plugin::indexing::DocumentIndexer::index(&mut main, &doc);
        assert_eq!(edges.definitions.len(), 1);
        assert_eq!(edges.definitions[0].key, "path#//app");
        assert!(
            edges.references.iter().any(|a| a.key == "catalog#ktor"),
            "引用边也要发布: {:?}",
            edges.references
        );
    }
}
