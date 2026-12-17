//! Completion-side top-level key table for 0.14.1 module.yaml / project.yaml.
//!
//! Task 8（双源键表统一裁定）：diagnostics 的键表已迁
//! `schema_data::top_keys`（不过滤 Since——诊断覆盖全部已知键，Stable 与
//! New 一律不报 unknown-key；Since 过滤是补全侧口径）。本模块不再维护
//! diagnostics 键表（原 MODULE_TOP_KEYS / PROJECT_TOP_KEYS 已删除，两个
//! 来源此前正是「rename 后诊断仍误报」的漂移根源），只保留顶层补全用的
//! 合并表。
//!
//! Schema anchor: CLI 0.14.1 (see `model.rs` header).

/// Union of both schema tables, offered as completion on a top-level indent
/// of either file. Unknown keys are simply never suggested.
///
/// T8 Minor：派生自 `schema_data::top_keys`（Module + Project 并集去重）
/// 消除双源。P10-B/D2-5：移除人为补入的隐式键 `name`——官方 Module/Project
/// 键模型均无 `name`（自创键会引导用户写出非法键，诊断侧随即报 unknown-key，
/// 自相矛盾）。防回归测试锁定派生生效（schema_data 新增键自动进入本表）。
///
/// hidden 键（官方 @HiddenFromCompletion / HIDDEN_OVERRIDES，见
/// extract_schema_data.py）不进本表：合法键（诊断不报 unknown-key）但补全
/// 永不建议（D3-2）。
pub fn all_top_keys() -> Vec<&'static str> {
    use crate::schema_data::{SchemaFile, top_keys};
    let mut keys: Vec<&'static str> = Vec::new();
    for e in top_keys(SchemaFile::Module)
        .into_iter()
        .chain(top_keys(SchemaFile::Project))
    {
        if e.hidden {
            continue;
        }
        if !keys.contains(&e.name) {
            keys.push(e.name);
        }
    }
    keys
}

/// Legal `product.type` values, derived from the schema fact source
/// (`schema_data` `product.type` Enum). P8-T2：替换 diagnostics_check 里
/// 手抄的 4 值 PRODUCT_TYPES（android/app 等曾因此误报 invalid-product-type），
/// schema 升级后本表随 schema_data 自动更新。
pub fn product_types() -> Vec<&'static str> {
    use crate::schema_data::{Kind, find};
    match find(&["product"], "type") {
        Some(e) => match e.kind {
            Kind::Enum(values) => values.to_vec(),
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::{all_top_keys, product_types};

    /// 防回归：表必须派生自 schema_data——Module 独有（product / settings…）
    /// 与 Project 独有（modules）、以及 New since 的 plugins 都要在表里，
    /// 且无重复。若退回硬编码旧 const（缺 plugins / modules），此测试必炸。
    #[test]
    fn all_top_keys_derives_from_schema_data() {
        let keys = all_top_keys();
        assert!(keys.contains(&"modules"), "Project 独有键入表：{keys:?}");
        assert!(
            keys.contains(&"plugins"),
            "schema_data New 键入表（派生生效）：{keys:?}"
        );
        assert!(keys.contains(&"product"));
        assert!(
            !keys.contains(&"name"),
            "P10-B/D2-5：隐式键 name 已删除，不得回流：{keys:?}"
        );
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "无重复：{keys:?}");
    }

    /// P8-T2 防漂移：派生表必须与 schema 事实源 product.type 枚举一致
    /// （13 值全集，含 dsm_mobile 实证的 android/app）。
    #[test]
    fn product_types_derives_from_schema_enum() {
        use crate::schema_data::Kind;
        let derived = product_types();
        let expected = match crate::schema_data::find(&["product"], "type") {
            Some(e) => match e.kind {
                Kind::Enum(v) => v.to_vec(),
                _ => panic!("product.type 必须是 Enum"),
            },
            None => panic!("product.type 条目缺失"),
        };
        assert_eq!(derived, expected, "product_types 必须逐值等于 schema 枚举");
        assert_eq!(derived.len(), 13, "全集 13 值：{derived:?}");
        assert!(
            derived.contains(&"android/app"),
            "dsm_mobile 实证值：{derived:?}"
        );
    }
}
