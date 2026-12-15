//! Single source of truth for the 0.14.1 module.yaml / project.yaml top-level
//! key tables, shared by completion (Task 3) and diagnostics (Task 4) so the
//! tables cannot drift apart.
//!
//! Schema anchor: CLI 0.14.1 (see `model.rs` header).

/// Top-level keys of a 0.14.1 `module.yaml` (anchored against the local CLI).
pub const MODULE_TOP_KEYS: [&str; 7] = ["product", "dependencies", "settings", "repositories", "aliases", "apply", "layout"];

/// Top-level keys of a 0.14.1 `project.yaml`.
pub const PROJECT_TOP_KEYS: [&str; 5] = ["modules", "settings", "repositories", "aliases", "apply"];

/// Union of both tables plus `name`, offered as completion on a top-level
/// indent of either file. Unknown keys are simply never suggested.
pub const ALL_TOP_KEYS: [&str; 9] = ["product", "dependencies", "settings", "repositories", "aliases", "apply", "layout", "name", "modules"];
