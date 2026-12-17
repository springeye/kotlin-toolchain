# P10-W4N brief：嵌套 unknown-key + 过滤链补全（文件边界：diagnostics_check.rs、schema_data.rs、completion.rs）
- 真源：ground-truth-cli.md / ground-truth-editor.md / drift-list.md（D4-6、D3-1）。
- 任务：
  1. D4-6：unknown-key 检查从顶层扩展到嵌套层——沿 YAML 路径在 schema_data 模型上逐级解引用报未知二级键（至少覆盖 settings.* 二级键、product.*、dependencies 内形态；以 schema_data 已有键表为准，不新增硬编码）；按官方 UnknownProperty/UnknownQualifiers 语义命名 code（可 official_id() 映射）。
  2. D3-1 残余：评估 isUserSettable/getContextModifiers 两级在现键表上的可行实现——能做则做（如 plugins/mavenPlugins 的 {id:{enabled}} 映射形态键），确实无数据支撑的在报告说明并留 TODO 注释，不猜测语义。
- 禁 commit；不派子代理；不动 lib.rs/cli.rs/quickfix.rs/hover.rs/plugin.toml。验收 cargo test 全量+clippy。产出 report-w4n.md，回报 ≤6 行。
