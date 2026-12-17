# P10-W2D brief：编辑器体验（文件边界：quickfix.rs、hover.rs、rename.rs、kotlinnav.rs）
- 真源：ground-truth-editor.md（quickfix/intention/navigation 注册面）/ drift-list.md §⑥。
- 任务：D6-1 与现有诊断配对的 quickfix——invalid-product-type → 改写为合法值（枚举取自 schema_data）、bad-dependency → catalog 匹配替换（沿用既有 GAV→catalog 机制）；D6-2 hover 值级文档（enum 成员、$catalog 引用展开）；D6-3 referencesSearch/references（catalog 引用与 enum usages；若注册臂必须动 lib.rs 则**不要动 lib.rs**，在报告列出所需注册臂与签名，留 Wave 3 接线）；如 rename.rs 需要 vetoer 语义按官方对齐。
- 禁 commit；不动 lib.rs/plugin.toml/completion.rs/diagnostics_check.rs。验收 cargo test 全量 + clippy 干净。产出 report-w2d.md（含需 lib.rs 接线清单），回报 ≤6 行。
