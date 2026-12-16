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

/// Union of both tables plus `name`, offered as completion on a top-level
/// indent of either file. Unknown keys are simply never suggested.
pub const ALL_TOP_KEYS: [&str; 9] = ["product", "dependencies", "settings", "repositories", "aliases", "apply", "layout", "name", "modules"];
