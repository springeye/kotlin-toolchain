//! rename-policy provider（API 1.27，宿主 #13628，parity gap #6）：
//! `rename-policy-provider` 可选导出的 `check(doc, at, new-name)`。
//!
//! SDK 证据（sdk/rust/openidea-plugin，v0.1.64 tag 99fed337）：
//! - wit `rename-policy.wit`：world `plugin-rename-policy` / 接口
//!   `rename-policy-provider`，`decision = not-applicable | allowed | rejected(string)`。
//! - trait `RenamePolicyProvider`（providers.rs:287）：
//!   `rename_veto(doc, at)`（无新名）+ `validate_name(doc, at, name)`（有新名），
//!   默认 `check_rename` 先 veto 再 validate。
//! - 宿主强制接线（ide-host/src/ops/lsp.rs:2576/2608/2634）：prepare 与
//!   rename 前都跑 policy，`Rejected` 直接阻断（含插件自己的 rename
//!   provider 产出的编辑）；`contributes.providers kinds=["rename-policy"]`
//!   `needs_api 27`（ide-host/src/plugins/providers.rs:417）。
//!
//! 官方语义核实（byte-verified 反编译源，不发明）：
//! - `AmperRenameVetoer.kt`（plugin.xml:394 vetoRenameCondition）：仅当元素
//!   是 Amper 文件中的 YAMLKeyValue 时参与判定；key 以 `$` 开头 → 放行；
//!   父键为 `aliases` → 放行；父键以 `dependencies` 开头 → 放行；
//!   **其余一律否决**。task 键（`tasks.*`）由官方专用的
//!   `AmperTaskNameRenameHandler`（plugin.xml:324）承接，不经 veto。
//! - `AmperVersionCatalogRenameInputValidator.kt`（plugin.xml:167）：仅对
//!   Gradle catalog（`libs.versions.toml`）的 TomlKeySegment 生效，校验规则
//!   只有标识符正则 `[0-9_\-a-zA-Z]+`（ValidatorKt 私有 tomlIdentifierRegex）。
//!   **不查 declared 词表**——重命名不存在的 key 由引用解析报错兜底，官方
//!   validator 只把非法标识符挡在输入框。brief 中"用
//!   `completion::declared_toml_library_keys` 词表校验"的设想与官方实测
//!   不符，按红线以官方为准：不引入词表校验。
//!
//! 形态偏差（如实记录，见 PR body）：
//! 1. 官方 vetoer/validator 是 IDE 级 per-keystroke / 对话框输入校验；
//!    宿主的 rename-policy 是提交时一次性检查（prepare 与 rename 各调一次，
//!    无逐键回调）。语义等价映射：vetoer → `new-name = none` 的 check；
//!    validator → `new-name 有值` 的 check。
//! 2. 官方 vetoer 的"放行清单"依赖完整 PSI 树（YAMLKeyValue 父链）；本插件
//!    是文本级实现，按既有支持面保守判定：光标落在本插件 rename provider
//!    真正能改的符号上（`$catalog.<key>` key 段 / plugin.yaml `tasks.*`
//!    任务键 / `libs.versions.toml` 的 `[libraries]` 条目键）→ 放行，
//!    其余 → 拒绝（理由字符串说明）。`$` 开头放行 / `aliases` 放行 /
//!    `dependencies*` 放行三条官方规则中，`$` 前缀与 catalog 键段语义一致
//!    （key 段判定天然排除前缀）；`aliases` 与 `dependencies` 值元素本插件
//!    无 rename 处理器，落在保守拒绝面（宿主不装 LSP 时官方插件同样无
//!    rename 入口——vetoer 只否决，不提供改名能力，拒绝不损失官方能力）。
//! 3. libs.versions.toml 的 validator 语义映射到 `check(new-name 有值)`：
//!    仅当光标在 `[libraries]` 条目键上时校验正则；不在覆盖面上时返回
//!    not-applicable（官方 validator 的 getPattern 同样只钉 catalog 文件的
//!    key segment，其余元素不参与）。

use crate::rename;
use openidea_plugin::Position;
use openidea_plugin::providers::{Document, RenamePolicyDecision};

/// `libs.versions.toml` 中 `[libraries]` 条目键定位：光标落在条目键上时
/// 返回键名。行内形态 `name = { … }` 与表头形态 `[libraries.name]` 都认；
/// 与 completion::declared_toml_library_keys 同一套字符判定
/// （is_catalog_name 的宽松子集：这里只关心"是不是条目键"）。
fn toml_library_key_at(doc_text: &str, at_line: usize, at_col: u32) -> Option<String> {
    let line = doc_text.lines().nth(at_line)?;
    let t = line.trim_start();
    let indent = line.len() - t.len();
    // 表头形态：[libraries.name]，光标须落在 name 段。
    if t.starts_with('[') {
        let end = t.find(']')?;
        let inner = &t[1..end];
        let name = inner.strip_prefix("libraries.")?.trim().trim_matches('"');
        if name.is_empty() {
            return None;
        }
        // name 段在原文中的起止列（含引号时按引号内计）。
        let header_col = line.find(name)?;
        let name_len = name.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
        if at_col >= header_col as u32 && at_col <= header_col as u32 + name_len {
            return Some(name.to_string());
        }
        return None;
    }
    // 条目形态：name = { … }（`[libraries]` 表内才有效，父表头向上找）。
    let mut in_libraries = false;
    for l in doc_text.lines().take(at_line) {
        let lt = l.trim();
        if lt.starts_with('[') {
            in_libraries = lt.starts_with("[libraries]");
        }
    }
    if !in_libraries {
        return None;
    }
    let eq = line.find('=')?;
    let name = line[..eq].trim().trim_matches('"');
    if name.is_empty() {
        return None;
    }
    let name_len = name.chars().map(|c| c.len_utf16() as u32).sum::<u32>();
    if at_col >= indent as u32 && at_col <= indent as u32 + name_len {
        Some(name.to_string())
    } else {
        None
    }
}

/// 官方 validator 的标识符正则（AmperVersionCatalogRenameInputValidatorKt）：
/// `[0-9_\-a-zA-Z]+`，整串匹配。
fn toml_identifier_valid(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// 判定入口（纯函数，测试钉死；trait 实现转调）。
/// `new_name = None` → vetoer 形态；`Some(name)` → validator 形态。
pub(crate) fn check(doc: &Document, at: Position, new_name: Option<&str>) -> RenamePolicyDecision {
    let is_yaml = doc.language == "yaml";
    let file = doc
        .path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_libs_toml = doc.language == "toml" && file == "libs.versions.toml";

    // ---- vetoer 形态（AmperRenameVetoer 语义，按支持面保守判定）----
    let Some(name) = new_name else {
        if is_yaml {
            // plugin.yaml 任务键：官方走专用 handler，policy 放行（否则
            // 宿主的强制 policy 检查会阻断本插件自己的 task rename）。
            if file == "plugin.yaml" {
                return if rename::task_rename_prepare(&doc.text, at.line as usize, at.character)
                    .is_some()
                {
                    RenamePolicyDecision::Allowed
                } else {
                    RenamePolicyDecision::Rejected(
                        "only task keys under `tasks:` can be renamed in plugin.yaml".into(),
                    )
                };
            }
            // `$catalog.<key>` key 段：本插件 rename provider 的覆盖面。
            // （官方 `$` 前缀放行规则的对齐：key 段判定天然不含 `$catalog.`
            // 前缀本身；`aliases` / `dependencies` 值不在支持面，见模块注释。）
            if matches!(file.as_str(), "module.yaml" | "project.yaml")
                || file.ends_with(".module-template.yaml")
            {
                return if rename::key_segment_at(
                    doc.text.lines().nth(at.line as usize).unwrap_or(""),
                    at.character,
                )
                .is_some()
                {
                    RenamePolicyDecision::Allowed
                } else {
                    RenamePolicyDecision::Rejected(
                        "only `$catalog.<key>` key segments can be renamed in this file".into(),
                    )
                };
            }
            // 其余 Amper yaml（模板/未知）：不在 rename 覆盖面。
            return RenamePolicyDecision::Rejected(
                "renaming is only supported in module.yaml / project.yaml / plugin.yaml templates"
                    .into(),
            );
        }
        if is_libs_toml {
            return if toml_library_key_at(&doc.text, at.line as usize, at.character).is_some() {
                RenamePolicyDecision::Allowed
            } else {
                RenamePolicyDecision::Rejected(
                    "only `[libraries]` entry keys can be renamed in libs.versions.toml".into(),
                )
            };
        }
        return RenamePolicyDecision::NotApplicable;
    };

    // ---- validator 形态（AmperVersionCatalogRenameInputValidator 语义）----
    if is_libs_toml {
        // 官方只校验标识符正则，不查词表（模块注释里的红线裁定）。
        return if toml_library_key_at(&doc.text, at.line as usize, at.character).is_some() {
            if toml_identifier_valid(name) {
                RenamePolicyDecision::Allowed
            } else {
                RenamePolicyDecision::Rejected(format!(
                    "`{name}` is not a valid catalog name: expected [0-9_-a-zA-Z]+"
                ))
            }
        } else {
            RenamePolicyDecision::NotApplicable
        };
    }
    if is_yaml {
        // catalog key 段 / 任务键的新名合法性由 rename provider 自己校验
        // （rename.rs 的 is_key_char / is_task_name_char），policy 侧按官方
        // vetoer 的窄语义不再加码：官方对 Amper yaml 无输入 validator。
        return RenamePolicyDecision::Allowed;
    }
    RenamePolicyDecision::NotApplicable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(path: &str, language: &str, text: &str) -> Document {
        Document {
            path: path.into(),
            language: language.into(),
            version: 1,
            text: text.into(),
        }
    }

    // ---- vetoer 形态 ----

    #[test]
    fn veto_allows_catalog_key_segment_in_module_yaml() {
        let d = doc(
            "P:/proj/app/module.yaml",
            "yaml",
            "dependencies:\n  - catalog: $catalog.compose\n",
        );
        // key 段 = 列 22..29，取中间列 25。
        assert_eq!(
            check(&d, Position::new(1, 25), None),
            RenamePolicyDecision::Allowed
        );
    }

    #[test]
    fn veto_rejects_non_key_positions_in_module_yaml() {
        let d = doc(
            "P:/proj/app/module.yaml",
            "yaml",
            "dependencies:\n  - catalog: $catalog.compose\n",
        );
        // `$catalog.` 前缀本身不可改（官方 `$` 开头放行 = key 值可改，
        // 前缀是语法不是符号）。
        assert!(matches!(
            check(&d, Position::new(1, 13), None),
            RenamePolicyDecision::Rejected(_)
        ));
        // 顶层键 `dependencies` 上（官方放行清单之一，但本插件无 rename
        // 处理器——保守拒绝，不损失官方能力，见模块注释偏差 2）。
        assert!(matches!(
            check(&d, Position::new(0, 2), None),
            RenamePolicyDecision::Rejected(_)
        ));
    }

    #[test]
    fn veto_allows_task_key_in_plugin_yaml_and_rejects_other_keys() {
        let text = "product: jvm/amper-plugin\ntasks:\n  build:\n    action: !x\n";
        let d = doc("P:/proj/plugin.yaml", "yaml", text);
        // 任务键 `build`（行 2 列 2..7）：官方专用 handler 承接 → 放行。
        assert_eq!(
            check(&d, Position::new(2, 4), None),
            RenamePolicyDecision::Allowed
        );
        // 顶层键 / 非 tasks 键：拒绝。
        assert!(matches!(
            check(&d, Position::new(0, 2), None),
            RenamePolicyDecision::Rejected(_)
        ));
        assert!(matches!(
            check(&d, Position::new(3, 6), None),
            RenamePolicyDecision::Rejected(_)
        ));
    }

    #[test]
    fn veto_allows_toml_library_entry_key_and_rejects_other_lines() {
        let text = "[versions]\nktor = \"1.0\"\n\n[libraries]\nktor-client = { module = \"io.ktor:ktor-client\" }\n";
        let d = doc("P:/proj/gradle/libs.versions.toml", "toml", text);
        // `[libraries]` 条目键 `ktor-client`（行 4，列 0..11）。
        assert_eq!(
            check(&d, Position::new(4, 5), None),
            RenamePolicyDecision::Allowed
        );
        // `[versions]` 条目：不在 catalog rename 面。
        assert!(matches!(
            check(&d, Position::new(1, 2), None),
            RenamePolicyDecision::Rejected(_)
        ));
        // 值区域。
        assert!(matches!(
            check(&d, Position::new(4, 20), None),
            RenamePolicyDecision::Rejected(_)
        ));
    }

    #[test]
    fn veto_is_not_applicable_outside_supported_files() {
        let d = doc("P:/proj/src/main.kt", "kotlin", "fun a() {}\n");
        assert_eq!(
            check(&d, Position::new(0, 5), None),
            RenamePolicyDecision::NotApplicable
        );
        let t = doc("P:/proj/other.toml", "toml", "[x]\na = 1\n");
        assert_eq!(
            check(&t, Position::new(1, 1), None),
            RenamePolicyDecision::NotApplicable
        );
    }

    // ---- validator 形态（官方正则 [0-9_\-a-zA-Z]+）----

    #[test]
    fn validator_applies_toml_identifier_regex_on_library_keys() {
        let text = "[libraries]\nktor-client = { module = \"io.ktor:ktor-client\" }\n";
        let d = doc("P:/proj/gradle/libs.versions.toml", "toml", text);
        assert_eq!(
            check(&d, Position::new(1, 5), Some("ktor_client2")),
            RenamePolicyDecision::Allowed
        );
        assert!(matches!(
            check(&d, Position::new(1, 5), Some("bad name")),
            RenamePolicyDecision::Rejected(_)
        ));
        assert!(matches!(
            check(&d, Position::new(1, 5), Some("with.dot")),
            RenamePolicyDecision::Rejected(_)
        ));
        assert!(matches!(
            check(&d, Position::new(1, 5), Some("")),
            RenamePolicyDecision::Rejected(_)
        ));
    }

    #[test]
    fn validator_is_not_applicable_off_library_keys() {
        let text = "[versions]\nktor = \"1.0\"\n";
        let d = doc("P:/proj/gradle/libs.versions.toml", "toml", text);
        // versions 条目上：官方 validator pattern 不钉 → not-applicable。
        assert_eq!(
            check(&d, Position::new(1, 2), Some("bad name")),
            RenamePolicyDecision::NotApplicable
        );
    }

    #[test]
    fn validator_lets_rename_provider_own_yaml_name_rules() {
        // 官方对 Amper yaml 无输入 validator；policy 不加码。
        let d = doc(
            "P:/proj/app/module.yaml",
            "yaml",
            "dependencies:\n  - catalog: $catalog.compose\n",
        );
        assert_eq!(
            check(&d, Position::new(1, 25), Some("ktor.client.core")),
            RenamePolicyDecision::Allowed
        );
        // 非 yaml 支持面文件（行越界）：vetoer 形态返回 not-applicable。
        let k = doc("P:/proj/src/main.kt", "kotlin", "fun a() {}\n");
        assert_eq!(
            check(&k, Position::new(0, 5), Some("b")),
            RenamePolicyDecision::NotApplicable
        );
    }

    #[test]
    fn toml_key_at_handles_section_form_and_quotes() {
        let text = "[libraries.junit]\nmodule = \"junit:junit\"\n";
        let d = doc("P:/proj/gradle/libs.versions.toml", "toml", text);
        // 表头形态：`junit` 在列 11..16。
        assert_eq!(
            check(&d, Position::new(0, 13), None),
            RenamePolicyDecision::Allowed
        );
        // module 键不是条目键。
        assert!(matches!(
            check(&d, Position::new(1, 2), None),
            RenamePolicyDecision::Rejected(_)
        ));
        // 带引号的条目键。
        let text2 = "[libraries]\n\"ktor client\" = { module = \"x\" }\n";
        let d2 = doc("P:/proj/gradle/libs.versions.toml", "toml", text2);
        assert_eq!(
            check(&d2, Position::new(1, 2), None),
            RenamePolicyDecision::Allowed
        );
    }
}
