# P10-W4I brief：官方 intentions 对齐（文件边界：quickfix.rs 及其测试；如 SDK quickfix 协议需 lib.rs 臂改动则只列清单不改）
- 真源：ground-truth-editor.md §1.4（10 个 intentionAction 清单与语义）+ drift-list.md D6-1。仓库 C:/Users/chenjin/Desktop/workspaces/openidea-kotlin-toolchain。
- 任务：按官方清单逐个评估并在 quickfix.rs 实现可行的 intentions（YAML 文本变换类，如 ExpandShorthand（kotlin-stdlib → 完整 GAV/catalog 引用）、CollapseToShorthand、ConvertCatalogDependency（GAV ↔ $catalog.xxx）、MoveToTemplate/InlineTemplate（apply 链操作，读 module.yaml 现有 apply 语义））。SDK quickfix 协议只支持「诊断伴随 fix」时，把 intention 语义实现为对应可复用函数+为现有诊断挂载（报告列出协议限制）。逐个注明官方对应名。做不了的列清单说原因，不猜。
- 禁 commit；不派子代理。验收 cargo test 全量+clippy。产出 report-w4i.md（逐个官方名→落地状态），回报 ≤6 行。
