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

/// Union of both schema tables plus `name`, offered as completion on a
/// top-level indent of either file. Unknown keys are simply never suggested.
///
/// T8 Minor：派生自 `schema_data::top_keys`（Module + Project 并集去重）
/// 消除双源；`name` 是两种文件通用的隐式顶层键，schema 数据未收录，
/// 在此补入。防回归测试锁定派生生效（schema_data 新增键自动进入本表）。
pub fn all_top_keys() -> Vec<&'static str> {
    use crate::schema_data::{SchemaFile, top_keys};
    let mut keys: Vec<&'static str> = Vec::new();
    for e in top_keys(SchemaFile::Module).into_iter().chain(top_keys(SchemaFile::Project)) {
        if !keys.contains(&e.name) {
            keys.push(e.name);
        }
    }
    if !keys.contains(&"name") {
        keys.push("name");
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::all_top_keys;

    /// 防回归：表必须派生自 schema_data——Module 独有（product / settings…）
    /// 与 Project 独有（modules）、以及 New since 的 plugins 都要在表里，
    /// 且无重复。若退回硬编码旧 const（缺 plugins / modules），此测试必炸。
    #[test]
    fn all_top_keys_derives_from_schema_data() {
        let keys = all_top_keys();
        assert!(keys.contains(&"modules"), "Project 独有键入表：{keys:?}");
        assert!(keys.contains(&"plugins"), "schema_data New 键入表（派生生效）：{keys:?}");
        assert!(keys.contains(&"product"));
        assert!(keys.contains(&"name"), "隐式通用键补入");
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "无重复：{keys:?}");
    }
}
