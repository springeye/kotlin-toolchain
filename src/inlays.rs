//! inlay hints（Task 5 / P3②③）：`$catalog.<key>` 行内 GAV 提示 + product 平台展开。
//!
//! SDK trait 签名核实（sdk/rust/openidea-plugin/src/inlay_hints.rs:7/24/66）：
//! ```text
//! pub enum InlayKind { Type, Parameter, Other }   // 本模块一律 InlayKind::Other
//! pub struct InlayHint { position, label, kind, tooltip: Option<String>,
//!                        padding_left, padding_right }
//! pub trait InlayHints { fn inlay_hints(&mut self, doc: &Document, range: Range)
//!                        -> Vec<InlayHint>; }
//! ```
//! `Position`/`Range` 为 0-based 行 + 0-based UTF-16 列。
//!
//! GAV 来源（词表）：向上找到的 catalog 文件——YAML 版本目录 `key: <value>`
//! 声明（值去引号/注释），或 TOML 版本目录 `name = "<g:a:v>"` 内联字符串。
//! 读取走 Project 资源（host::project_of + Project::read_file）：
//! host::fs::read_file 只服务项目外文件，项目内用它静默返回空
//! （2026-12-16 补全失效真根因）。
//!
//! 行为：
//! - 每处 `$catalog.<key>` 引用在该引用末尾（key 之后）渲染一个 hint，
//!   label 为词表解析出的 GAV；键不在词表中时不产生 hint（悬空引用，
//!   诊断归 Task 4，不重复报）。
//! - `product: jvm/app` / `jvm/lib` 标量形态在该行末尾渲染隐含平台
//!   （`platforms: jvm`）；映射形态 `product: {type: ..., platforms: [...]}`
//!   渲染 `platforms: a, b`。无 product / 未知类型不渲染。

use openidea_plugin::inlay_hints::{InlayHint, InlayKind};
use openidea_plugin::providers::Document;
use openidea_plugin::{Position, host};

use std::collections::HashMap;

/// `$catalog.` 前缀（含末尾 `.`）。
const PREFIX: &str = "$catalog.";

/// 引用前缀全集：官方 AmperCatalogDependencyInlayHintsProvider 对
/// `$libs`/`$catalog` 两类引用都渲染行尾 GAV 提示。
const REF_PREFIXES: [&str; 2] = [PREFIX, "$libs."];

/// key 名允许的字符（catalog 键可含点，如 `ktor.client`）。
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'
}

/// 某一行内自 `prefix_start_u16`（前缀起始列）起的引用 → key 名。
fn ref_key_at_prefix(line: &str, prefix_start_u16: u32, prefix: &str) -> Option<String> {
    let mut u16_off = 0u32;
    for (byte_idx, ch) in line.char_indices() {
        if u16_off == prefix_start_u16 && line[byte_idx..].starts_with(prefix) {
            let key_start = byte_idx + prefix.len();
            let key: String = line[key_start..]
                .chars()
                .take_while(|c| is_key_char(*c))
                .collect();
            if key.is_empty() {
                return None;
            }
            return Some(key);
        }
        if u16_off > prefix_start_u16 {
            return None;
        }
        u16_off += ch.len_utf16() as u32;
    }
    None
}

/// 行内某 UTF-16 列之前的文本是否含 `#`（注释行过滤）。
fn in_comment(line: &str, col_u16: u32) -> bool {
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

/// 引用起始列 → 引用末尾（key 之后）的 UTF-16 列。
fn ref_end_col(line: &str, prefix_start_u16: u32, prefix: &str) -> Option<u32> {
    let key = ref_key_at_prefix(line, prefix_start_u16, prefix)?;
    Some(
        prefix_start_u16 + prefix.encode_utf16().count() as u32 + key.encode_utf16().count() as u32,
    )
}

/// UTF-16 列 → 字节偏移（越界返回 None）。
fn line_u16_to_byte(line: &str, col_u16: u32) -> Option<usize> {
    let mut u16_off = 0u32;
    for (byte_idx, ch) in line.char_indices() {
        if u16_off == col_u16 {
            return Some(byte_idx);
        }
        if u16_off > col_u16 {
            return None;
        }
        u16_off += ch.len_utf16() as u32;
    }
    (u16_off == col_u16).then_some(line.len())
}

/// YAML 值清洗：去行尾 `#` 注释、首尾空白与成对引号。
fn clean_yaml_value(raw: &str) -> String {
    let mut v = raw.trim().to_string();
    if let Some(pos) = v.find(" #") {
        v.truncate(pos);
    }
    let v = v.trim();
    if v.len() >= 2
        && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\'')))
    {
        v[1..v.len() - 1].to_string()
    } else {
        v.to_string()
    }
}

/// Gradle 语义别名折叠：`-`/`_`/`.` 在别名内都是段分隔符，引用侧统一点
/// 分拼写（如 TOML `androidx-activity-compose` 对引用
/// `$libs.androidx.activity.compose`）。与 completion.rs `catalog_name_matches`
/// 同语义（1c0811c 官方证据：simple-gradle-version-catalog.result.txt）。
fn alias_matches(name: &str, key: &str) -> bool {
    fn segs(s: &str) -> Vec<&str> {
        s.split(|c| c == '-' || c == '_' || c == '.')
            .filter(|s| !s.is_empty())
            .collect()
    }
    name == key || segs(name) == segs(key)
}

/// 从 YAML 版本目录文本解析 `key` 的 GAV：`key: <value>` 行的值，
/// 去引号与行尾注释；优先顶层 `catalog:` 节内的声明；别名按 Gradle
/// 语义折叠匹配。
fn gav_from_yaml(catalog_text: &str, key: &str) -> Option<String> {
    let mut fallback: Option<String> = None;
    let catalog_section_at = catalog_text
        .lines()
        .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace));
    for (i, line) in catalog_text.lines().enumerate() {
        let trimmed = line.trim_start();
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        let name = &trimmed[..colon];
        if name.is_empty() || !alias_matches(name, key) {
            continue;
        }
        let value = &trimmed[colon + 1..];
        if !value.trim().is_empty() {
            let gav = clean_yaml_value(value);
            if !gav.is_empty() {
                let in_section = catalog_section_at.map(|s| i > s).unwrap_or(false);
                if in_section {
                    return Some(gav);
                }
                if fallback.is_none() {
                    fallback = Some(gav);
                }
            }
        }
    }
    fallback
}

/// 从 TOML 版本目录文本解析 `key` 的 GAV：内联 `name = "<g:a:v>"` 形式
/// （别名按 Gradle 语义折叠匹配）。`{ module = ... }` 表形式不支持
/// （返回 None）。
fn gav_from_toml(catalog_text: &str, key: &str) -> Option<String> {
    for line in catalog_text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') || trimmed.starts_with('#') {
            continue;
        }
        let Some(eq) = trimmed.find('=') else {
            continue;
        };
        let name = trimmed[..eq].trim().trim_matches('"');
        if !alias_matches(name, key) {
            continue;
        }
        let value = clean_yaml_value(&trimmed[eq + 1..]);
        if value.starts_with('{') {
            return None;
        }
        if value.matches(':').count() >= 2 {
            return Some(value);
        }
    }
    None
}

/// 从 catalog 文本（按扩展名分派 YAML/TOML 解析）解析 `key` 的 GAV。
pub fn gav_from_catalog(catalog_text: &str, catalog_path: &str, key: &str) -> Option<String> {
    if catalog_path.ends_with(".toml") {
        gav_from_toml(catalog_text, key)
    } else {
        gav_from_yaml(catalog_text, key)
    }
}

/// Gradle 语义归一 key：`-`/`_`/`.` 都是段分隔符，折叠为点分形态
/// （与 alias_matches 同语义，1c0811c 官方证据）。
fn norm_key(s: &str) -> String {
    s.split(['-', '_', '.'])
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(".")
}

/// 三段数字版本键：`1.2.3` → (1,2,3)，`1.2` → (1,2,0)；`-suffix`/`+meta`
/// 截断后解析。已写段非数字（`1.x`、`RELEASE`）返回 None——不做升级
/// 提示，不发明语义。
fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = match parts.next() {
        Some(s) => s.parse::<u64>().ok()?,
        None => 0,
    };
    let patch = match parts.next() {
        Some(s) => s.parse::<u64>().ok()?,
        None => 0,
    };
    if parts.any(|s| s.parse::<u64>().is_err()) {
        return None;
    }
    Some((major, minor, patch))
}

/// catalog 内的一条声明：原始 key + 完整 GAV（或 group:artifact 两段形态）。
struct CatalogEntry {
    key: String,
    gav: String,
}

/// 收集 catalog 文本中的全部 `key = "g:a[:v]"` 声明（内联字符串形态）。
/// `{ module = ... }` 表形式与无值行跳过；YAML 形态下 `catalog:` 节内
/// 条目带 in_section 标记（节内优先于节外 fallback）。
fn catalog_entries(catalog_text: &str, catalog_path: &str) -> Vec<(CatalogEntry, bool)> {
    let is_toml = catalog_path.ends_with(".toml");
    let catalog_section_at = if is_toml {
        None
    } else {
        catalog_text
            .lines()
            .position(|l| l.trim() == "catalog:" && !l.starts_with(char::is_whitespace))
    };
    let mut out = Vec::new();
    for (i, line) in catalog_text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        let eq_or_colon = if is_toml { '=' } else { ':' };
        let Some(sep) = trimmed.find(eq_or_colon) else {
            continue;
        };
        let name = if is_toml {
            trimmed[..sep].trim().trim_matches('"')
        } else {
            trimmed[..sep].trim()
        };
        if name.is_empty() || name.contains(' ') {
            continue;
        }
        let value = clean_yaml_value(&trimmed[sep + 1..]);
        if value.starts_with('{') || value.matches(':').count() < 2 {
            continue;
        }
        // TOML 顶层条目即正式声明；YAML 以 `catalog:` 节为正式声明，节外
        // 条目仅作 fallback（与 gav_from_yaml 的优先级语义一致）。
        let in_section = catalog_section_at.map(|s| i > s).unwrap_or(true);
        out.push((
            CatalogEntry {
                key: name.to_string(),
                gav: value,
            },
            in_section,
        ));
    }
    out
}

/// catalog 一次索引：全部 key → GAV + 同 Maven module 的版本组。
/// 一次调用读一遍 catalog 文本建全量索引（原先逐引用逐文件重读，
/// 258 别名级 catalog 是 IPC 放大——8fdcfc8 教训）。
#[derive(Default)]
pub struct CatalogIndex {
    /// 归一 key → GAV。
    gav_by_key: HashMap<String, String>,
    /// (group, artifact) → [(归一 key, 版本串)]；仅完整 GAV（≥3 段）入组。
    versions_by_module: HashMap<(String, String), Vec<(String, String)>>,
}

impl CatalogIndex {
    /// 合并一份 catalog 文本的条目；同 key 冲突时节内（YAML `catalog:` 节 /
    /// TOML 顶层条目）覆盖节外 fallback。
    pub fn build_from(&mut self, catalog_text: &str, catalog_path: &str) {
        let entries = catalog_entries(catalog_text, catalog_path);
        for (entry, in_section) in entries {
            let norm = norm_key(&entry.key);
            let segs: Vec<&str> = entry.gav.split(':').collect();
            if segs.len() >= 3 {
                let module = (segs[0].to_string(), segs[1].to_string());
                self.versions_by_module
                    .entry(module)
                    .or_default()
                    .push((norm.clone(), segs[2].to_string()));
            }
            match self.gav_by_key.get(&norm) {
                Some(_) if !in_section => {}
                _ => {
                    self.gav_by_key.insert(norm, entry.gav);
                }
            }
        }
    }

    /// 解析 `key` 的 GAV（归一匹配）。
    pub fn gav_of(&self, key: &str) -> Option<&str> {
        self.gav_by_key.get(&norm_key(key)).map(|s| s.as_str())
    }

    /// 版本升级对（round3 #4 官方形态 `$libs.old.lib /* 1.0 → 1.1 */`）：
    /// 同一 Maven module 在 catalog 内被多个 key 声明且版本不同时，
    /// 低版本 key 返回 `(当前版本, 更高版本, 更高版本所在 key)`。
    /// 版本任一不可解析为数字段时不提示（不发明语义）。
    pub fn upgrade_of(&self, key: &str) -> Option<(String, String, String)> {
        let gav = self.gav_of(key)?;
        let segs: Vec<&str> = gav.split(':').collect();
        if segs.len() < 3 {
            return None;
        }
        let cur = version_key(segs[2])?;
        let module = (segs[0], segs[1]);
        let group = module.0.to_string();
        let artifact = module.1.to_string();
        let mut best: Option<((u64, u64, u64), &str, String)> = None;
        for (other_key, other_ver) in self
            .versions_by_module
            .get(&(group, artifact))
            .into_iter()
            .flatten()
        {
            if other_key == &norm_key(key) {
                continue;
            }
            let Some(vk) = version_key(other_ver) else {
                continue;
            };
            let better = match &best {
                None => vk > cur,
                Some((bvk, _, _)) => vk > *bvk,
            };
            if better {
                best = Some((vk, other_ver, other_key.clone()));
            }
        }
        let (_, higher_ver, higher_key) = best?;
        Some((segs[2].to_string(), higher_ver.to_string(), higher_key))
    }
}

/// catalog 词表查找器：向上找 catalog 文件并按 key 解析 GAV。
/// `read` 注入（wasm 侧传 Project::read_file 包装；测试传内存表）。
/// 项目内文件读取回调（共享形态，避免重复书写复杂类型）。
pub type ReadFn = Box<dyn Fn(&str) -> Option<String>>;

pub struct GavLookup {
    /// 文档所在目录（用于向上搜索）。
    pub start_dir: String,
    /// 项目内文件读取。
    pub read: ReadFn,
}

impl GavLookup {
    /// 候选 catalog 文件：起点目录及其每个祖先目录，先 YAML 后 TOML。
    /// （Task 7 接线修正：原实现从 start_dir 的 parent 开始，漏掉文档
    /// 所在目录本身——根级 module.yaml 旁的 catalog 因此查不到。）
    fn candidates(&self) -> Vec<String> {
        catalog_candidates(&self.start_dir)
    }

    /// 解析 `key` 的 GAV；找不到 catalog 文件或键未声明时 None。
    pub fn gav_of(&self, key: &str) -> Option<String> {
        for path in self.candidates() {
            if let Some(text) = (self.read)(&path)
                && let Some(gav) = gav_from_catalog(&text, &path, key)
            {
                return Some(gav);
            }
        }
        None
    }
}

/// 候选 catalog 文件路径：`start_dir` 及其每个祖先目录，先 YAML 后 TOML。
fn catalog_candidates(start_dir: &str) -> Vec<String> {
    let mut dirs = Vec::new();
    let mut dir: Option<std::path::PathBuf> = Some(std::path::PathBuf::from(start_dir));
    while let Some(d) = dir {
        dirs.push(d.to_string_lossy().replace('\\', "/"));
        dir = d.parent().map(|p| p.to_path_buf());
    }
    let mut out = Vec::new();
    for d in &dirs {
        out.push(format!("{d}/catalog.yaml"));
    }
    for d in &dirs {
        out.push(format!("{d}/libs.versions.toml"));
    }
    out
}

/// 纯函数核心：扫描 `text` 全部 `$catalog.<key>` / `$libs.<key>` 引用，
/// 逐处产出行内 hint（position = 引用末尾，padding_left）：
/// - 键有 GAV 且 catalog 内存在同 module 更高版本 → 升级箭头形态
///   `/* cur → higher */`（官方 inlayProviders/amper.catalog.dependency
///   preview 实证形态），tooltip 带完整 GAV 与更高版本所在 key；
/// - 无升级对 → label = GAV（tooltip = 引用原文）。
/// 键无 GAV 时跳过；注释行跳过；引用内的子串不重复匹配。
pub fn catalog_ref_hints(
    text: &str,
    gav_of: &dyn Fn(&str) -> Option<String>,
    upgrade_of: &dyn Fn(&str) -> Option<(String, String, String)>,
) -> Vec<InlayHint> {
    let mut hints = Vec::new();
    for (i, line) in text.lines().enumerate() {
        for prefix in REF_PREFIXES {
            let mut skip_u16 = 0u32;
            loop {
                let rest = &line[line_u16_to_byte(line, skip_u16).unwrap_or(line.len())..];
                let Some(off) = rest.find(prefix) else { break };
                let col = skip_u16 + rest[..off].encode_utf16().count() as u32;
                let (Some(key), Some(end)) = (
                    ref_key_at_prefix(line, col, prefix),
                    ref_end_col(line, col, prefix),
                ) else {
                    skip_u16 = col + 1;
                    continue;
                };
                let referenced = !in_comment(line, col);
                let gav = if referenced { gav_of(&key) } else { None };
                if let Some(gav) = gav {
                    let (label, tooltip) =
                        if referenced && let Some((cur, higher, other_key)) = upgrade_of(&key) {
                            (
                                format!("/* {cur} → {higher} */"),
                                format!("{prefix}{key} — {gav} · {other_key} has {higher}"),
                            )
                        } else {
                            (gav.clone(), format!("{prefix}{key}"))
                        };
                    hints.push(
                        InlayHint::new(Position::new(i as u32, end), label)
                            .kind(InlayKind::Other)
                            .tooltip(tooltip)
                            .padding_left(),
                    );
                }
                skip_u16 = end;
            }
        }
    }
    hints
}

/// 标量 product 的隐含平台。
fn implied_platforms(scalar: &str) -> Option<&'static str> {
    match scalar {
        "jvm/app" | "jvm/lib" => Some("jvm"),
        _ => None,
    }
}

/// 纯函数核心：product 平台展开提示（每条 product 声明行至多一个 hint，
/// position = 该行 UTF-16 末尾）。
pub fn product_platform_hints(text: &str) -> Vec<InlayHint> {
    let mut hints = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let Some(trim_idx) = line.find("product") else {
            continue;
        };
        // T5 Important-2：注释行（`#` 在 product 之前）不产出 hint。
        if in_comment(line, trim_idx as u32) {
            continue;
        }
        let trimmed = &line[trim_idx..];
        if !trimmed.starts_with("product") {
            continue;
        }
        let after = match trimmed
            .strip_prefix("product")
            .and_then(|r| r.trim_start().strip_prefix(':'))
        {
            Some(v) => v.trim(),
            None => continue,
        };
        let label = if let Some(list) = after.strip_prefix('{') {
            // 映射形态：提取 platforms: [...]。
            let Some(pidx) = list.find("platforms") else {
                continue;
            };
            let after_p = &list[pidx + "platforms".len()..];
            let Some(bracket) = after_p.find('[') else {
                continue;
            };
            let inner = after_p[bracket + 1..].split(']').next().unwrap_or("");
            let plats: Vec<&str> = inner
                .split(',')
                .map(|p| p.trim())
                .filter(|p| !p.is_empty())
                .collect();
            if plats.is_empty() {
                continue;
            }
            format!("platforms: {}", plats.join(", "))
        } else {
            let scalar = after.split_whitespace().next().unwrap_or("");
            match implied_platforms(scalar) {
                Some(p) => format!("platforms: {p}"),
                None => continue,
            }
        };
        let end = line.encode_utf16().count() as u32;
        hints.push(
            InlayHint::new(Position::new(i as u32, end), label)
                .kind(InlayKind::Other)
                .tooltip("product platforms")
                .padding_left(),
        );
    }
    hints
}

/// Task 7 入口：provider 侧纯集合（catalog 引用 GAV/升级提示 + product 平台提示）。
/// 本文件不注册进 lib.rs；Task 7 在 Main 上实现 SDK `InlayHints` 并委托这里。
///
/// catalog 读取一次建 `CatalogIndex`（全部候选文件各读一遍，逐引用查表），
/// 不再逐引用逐文件重读——258 别名级 catalog 的 IPC 放大是 8fdcfc8 教训。
pub fn hints_for(doc: &Document, read: ReadFn) -> Vec<InlayHint> {
    let start_dir = std::path::Path::new(&doc.path)
        .parent()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    let mut index = CatalogIndex::default();
    for path in catalog_candidates(&start_dir) {
        if let Some(text) = (read)(&path) {
            index.build_from(&text, &path);
        }
    }
    let gav_of = |k: &str| index.gav_of(k).map(|s| s.to_string());
    let upgrade_of = |k: &str| index.upgrade_of(k);
    let mut hints = catalog_ref_hints(&doc.text, &gav_of, &upgrade_of);
    hints.extend(product_platform_hints(&doc.text));
    hints
}

/// Project 资源读取包装（wasm 侧专用形态；Task 7 复用）。
#[allow(dead_code)] // wasm 侧接线预留形态，当前 Main provider 走内联读取
pub fn project_read(doc_path: &str) -> Option<impl Fn(&str) -> Option<String> + '_> {
    host::project_of(doc_path).map(|pj| move |p: &str| pj.read_file(p).ok())
}

/// Task 7 集成对照（不产生行为）：
/// ```ignore
/// impl InlayHints for Main {
///     fn inlay_hints(&mut self, doc: &Document, _range: Range) -> Vec<InlayHint> {
///         if !super::is_toolchain_yaml(doc) { return Vec::new(); }
///         inlays::hints_for(doc, Box::new(
///             inlays::project_read(&doc.path).unwrap_or(|_| None)))
///     }
/// }
/// ```
#[allow(dead_code)]
fn registration_sketch() {}

#[cfg(test)]
mod tests {
    use super::*;

    // TDD ①：$catalog.key 行内 hint 的位置与 label。
    #[test]
    fn catalog_ref_hint_position_and_label() {
        // 行 1：`  - $catalog.ktor`，`$` 在列 4，`$catalog.ktor` 长 13 → 末尾列 17。
        let text = "dependencies:\n  - $catalog.ktor\n";
        let gav = |k: &str| {
            if k == "ktor" {
                Some("io.ktor:ktor-core:3.2.0".to_string())
            } else {
                None
            }
        };
        let hints = catalog_ref_hints(text, &gav, &|_| None);
        assert_eq!(hints.len(), 1, "{hints:?}");
        let h = &hints[0];
        assert_eq!(
            h.position,
            Position::new(1, 17),
            "hint must sit after the key"
        );
        assert_eq!(h.label, "io.ktor:ktor-core:3.2.0");
        assert_eq!(h.kind, InlayKind::Other);
        assert!(h.padding_left && !h.padding_right);
        assert_eq!(h.tooltip.as_deref(), Some("$catalog.ktor"));
        // UTF-16 越界安全：中文注释行后的引用按码元定位。
        let text2 = "# \u{4e2d}\u{6587}\n  - $catalog.ktor\n";
        let hints2 = catalog_ref_hints(text2, &gav, &|_| None);
        assert_eq!(hints2[0].position, Position::new(1, 17));
    }

    // TDD ②：非引用行零 hint（含注释行、$libs.、悬空键）。
    #[test]
    fn non_reference_lines_have_no_hints() {
        let text = "dependencies:\n  - module:lib\n  - io.ktor:ktor:1\n  - $libs.other\n# - $catalog.ktor\n  - $catalog.gone\nproduct: jvm/app\n";
        let gav = |k: &str| {
            if k == "ktor" {
                Some("g:a:1".to_string())
            } else {
                None
            }
        };
        let hints = catalog_ref_hints(text, &gav, &|_| None);
        assert!(hints.is_empty(), "{hints:?}");
        // product hint 独立工作：行 6 的 product: jvm/app（行长 16）。
        let p = product_platform_hints(text);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].label, "platforms: jvm");
        assert_eq!(
            p[0].position,
            Position::new(6, 16),
            "end of the product line"
        );
    }

    // $libs 引用同渲染 hint（官方 AmperCatalogDependencyInlayHintsProvider
    // 覆盖两类引用），tooltip 用实际前缀。
    #[test]
    fn libs_ref_hint_renders_with_its_prefix() {
        let text = "dependencies:\n  - $libs.ktor\n";
        let gav = |k: &str| {
            if k == "ktor" {
                Some("io.ktor:ktor-core:3.2.0".to_string())
            } else {
                None
            }
        };
        let hints = catalog_ref_hints(text, &gav, &|_| None);
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0].position, Position::new(1, 14));
        assert_eq!(hints[0].label, "io.ktor:ktor-core:3.2.0");
        assert_eq!(hints[0].tooltip.as_deref(), Some("$libs.ktor"));
    }

    #[test]
    fn product_map_form_hint_lists_platforms() {
        let text = "product: {type: kmp/lib, platforms: [jvm, android, ios]}\n";
        let hints = product_platform_hints(text);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].label, "platforms: jvm, android, ios");
        assert_eq!(hints[0].position, Position::new(0, 56));
        // 未知标量类型不渲染。
        assert!(product_platform_hints("product: weird/target\n").is_empty());
    }

    // T5 Important-2 移交：注释行里的 product 字样不得产出 hint。
    #[test]
    fn product_in_comment_line_has_no_hint() {
        let text = "# product: jvm/app\n  # product: jvm/lib\nproduct: jvm/app\n";
        let hints = product_platform_hints(text);
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0].position, Position::new(2, 16));
    }

    #[test]
    fn gav_parsing_yaml_and_toml() {
        let yaml = "defaults:\n  jvm:\n    ktor: x\ncatalog:\n  ktor: io.ktor:ktor-core:3.2.0\n  q: \"a:b:c\" # note\n";
        assert_eq!(
            gav_from_catalog(yaml, "x.yaml", "ktor").as_deref(),
            Some("io.ktor:ktor-core:3.2.0")
        );
        assert_eq!(
            gav_from_catalog(yaml, "x.yaml", "q").as_deref(),
            Some("a:b:c")
        );
        assert_eq!(gav_from_catalog(yaml, "x.yaml", "nope"), None);
        let toml = "[libraries]\nktor = \"io.ktor:ktor-core:3.2.0\"\n";
        assert_eq!(
            gav_from_catalog(toml, "x.toml", "ktor").as_deref(),
            Some("io.ktor:ktor-core:3.2.0")
        );
        assert_eq!(gav_from_catalog(toml, "x.toml", "other"), None);
    }

    // Gradle 语义别名折叠：TOML `androidx-activity-compose` 对引用
    // `$libs.androidx.activity.compose` 命中（1c0811c 官方证据语义）。
    #[test]
    fn gav_lookup_folds_gradle_alias_segments() {
        let toml = "[versions]\nkotlin = \"2.1.0\"\n\n[libraries]\nandroidx-activity-compose = \"androidx.activity:activity-compose:1.9.0\"\nmy_lib_with_underscores = \"g:a:1\"\n";
        assert_eq!(
            gav_from_catalog(toml, "x.toml", "androidx.activity.compose").as_deref(),
            Some("androidx.activity:activity-compose:1.9.0")
        );
        assert_eq!(
            gav_from_catalog(toml, "x.toml", "my.lib.with.underscores").as_deref(),
            Some("g:a:1")
        );
        // 折叠不跨段数：两段引用不命中三段别名。
        assert_eq!(gav_from_catalog(toml, "x.toml", "androidx.compose"), None);
        let yaml = "catalog:\n  ktor-client-core: io.ktor:ktor-client-core:3.2.0\n";
        assert_eq!(
            gav_from_catalog(yaml, "x.yaml", "ktor.client.core").as_deref(),
            Some("io.ktor:ktor-client-core:3.2.0")
        );
    }

    // round3 #4 官方形态 `$libs.old.lib /* 1.0 → 1.1 */`：catalog 内同一
    // Maven module 被多个 key 声明且版本不同 → 低版本引用给升级箭头，
    // tooltip 带完整 GAV 与更高版本所在 key；高版本引用保持 GAV。
    #[test]
    fn upgrade_arrow_when_catalog_has_newer_version_of_same_module() {
        let toml = "[libraries]\nold.lib = \"g:a:1.0\"\nnew.lib = \"g:a:1.2\"\n";
        let mut index = CatalogIndex::default();
        index.build_from(toml, "x.toml");
        let gav_of = |k: &str| index.gav_of(k).map(|s| s.to_string());
        let upgrade_of = |k: &str| index.upgrade_of(k);
        let text = "dependencies:\n  - $libs.old.lib\n  - $libs.new.lib\n";
        let hints = catalog_ref_hints(text, &gav_of, &upgrade_of);
        assert_eq!(hints.len(), 2, "{hints:?}");
        let old = &hints[0];
        assert_eq!(old.label, "/* 1.0 → 1.2 */");
        assert_eq!(
            old.tooltip.as_deref(),
            Some("$libs.old.lib — g:a:1.0 · new.lib has 1.2")
        );
        assert_eq!(old.position, Position::new(1, 17));
        // 高版本引用无箭头，保持 GAV。
        assert_eq!(hints[1].label, "g:a:1.2");
        assert_eq!(hints[1].tooltip.as_deref(), Some("$libs.new.lib"));
    }

    // 版本任一不可解析为数字段（RELEASE / 纯文字）→ 不提示升级，
    // GAV 照旧（不发明语义）。
    #[test]
    fn no_upgrade_arrow_for_non_numeric_versions() {
        let toml = "[libraries]\nold.lib = \"g:a:RELEASE\"\nnew.lib = \"g:a:1.2\"\n";
        let mut index = CatalogIndex::default();
        index.build_from(toml, "x.toml");
        let gav_of = |k: &str| index.gav_of(k).map(|s| s.to_string());
        let upgrade_of = |k: &str| index.upgrade_of(k);
        let hints = catalog_ref_hints("dependencies:\n  - $libs.old.lib\n", &gav_of, &upgrade_of);
        assert_eq!(hints.len(), 1, "{hints:?}");
        assert_eq!(hints[0].label, "g:a:RELEASE");
        assert_eq!(hints[0].tooltip.as_deref(), Some("$libs.old.lib"));
    }

    // round3 #4 覆盖核查：plugins 块内的 `$libs.*` 引用同样得到 GAV hint
    // （官方 preview: `libToUse: $libs.lib` 行尾 GAV）。
    #[test]
    fn plugins_block_refs_get_gav_hints() {
        let catalog = "[libraries]\nktor = \"io.ktor:ktor-core:3.2.0\"\n";
        let text = "product: jvm/app\nplugins:\n  libToUse: $libs.ktor\n";
        let doc = Document {
            path: "/ktc-ih/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let read = |p: &str| {
            if p == "/ktc-ih/libs.versions.toml" {
                Some(catalog.to_string())
            } else {
                None
            }
        };
        let hints = hints_for(&doc, Box::new(read));
        let gav = hints.iter().find(|h| h.label == "io.ktor:ktor-core:3.2.0");
        assert!(gav.is_some(), "plugins 块 hint：{hints:?}");
        assert_eq!(gav.unwrap().tooltip.as_deref(), Some("$libs.ktor"));
    }

    // IPC 预算钉：多引用时每个 catalog 候选文件只读一次（8fdcfc8 教训——
    // 原实现逐引用逐文件重读）。
    #[test]
    fn hints_for_reads_each_catalog_once() {
        let catalog = "[libraries]\nk1 = \"g:a:1\"\nk2 = \"g:a:2\"\nk3 = \"g:a:3\"\n";
        let text = "dependencies:\n  - $libs.k1\n  - $libs.k2\n  - $libs.k3\n";
        let doc = Document {
            path: "/ktc-ih/module.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: text.into(),
        };
        let reads = std::rc::Rc::new(std::cell::RefCell::new(0u32));
        let counter = std::rc::Rc::clone(&reads);
        let read = move |p: &str| {
            if p == "/ktc-ih/libs.versions.toml" {
                *counter.borrow_mut() += 1;
                return Some(catalog.to_string());
            }
            None
        };
        let hints = hints_for(&doc, Box::new(read));
        assert_eq!(hints.len(), 3, "{hints:?}");
        assert_eq!(*reads.borrow(), 1, "catalog must be read once");
    }

    // version_key / norm_key 单元行为。
    #[test]
    fn version_key_parses_numeric_segments_only() {
        assert_eq!(version_key("1.0"), Some((1, 0, 0)));
        assert_eq!(version_key("2.1.3"), Some((2, 1, 3)));
        assert_eq!(version_key("1.2.3-beta01"), Some((1, 2, 3)));
        assert_eq!(version_key("RELEASE"), None);
        assert_eq!(version_key("1.x"), None);
        assert_eq!(
            norm_key("androidx-activity-compose"),
            "androidx.activity.compose"
        );
        assert_eq!(norm_key("my_lib"), "my.lib");
    }
}
