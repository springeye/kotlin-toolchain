# P10-B brief：schema/补全对齐批（文件边界：completion.rs、schema_data.rs、schema_keys.rs、docs/module-yaml-schema.md）
- 真源：.superpowers/sdd/2026-12-17-p9-audit/{ground-truth-cli.md,ground-truth-editor.md,drift-list.md}（先读）。
- 任务（drift-list 销号）：D2-1 N_Project 补 mavenPlugins（诊断不误报，仅诊断表层）；D2-2 layout 枚举 amper 标 deprecated（补全删除线/降权+诊断弃用提示如有机制）；D2-3 product.type lib 同上；D3-1 补全过滤链：按模块 platforms 过滤平台专属键+排除已写键；D3-2 补全排除 mavenPlugins（module+project 两层，改写锁定错误行为的测试 completion.rs:793-812）；D3-3 key_path_at 支持 settings@android / 修饰与 test- 前缀变体解析；D3-4 补全 detail 填充文档（复用 hover_markdown 的 doc 来源）；D2-5/U6 删 schema_keys.rs:26-28 name 键及对应测试。
- 红线：判定权属 CLI/官方模型，不自创过滤规则；deprecated 语义按官方 strikeout+提示，不删合法值。改动仅限上述 4 文件（+测试所在同文件）。禁 commit，禁动其他文件（lib.rs/diagnostics_check.rs 由并行成员负责，若需接口请只读并报告）。
- 验收：cargo test 全绿（可 cargo test completion/schema 过滤跑子集，最终全量）。产出报告 .superpowers/sdd/2026-12-17-p10-align/report-b.md：逐条销号+文件:行+测试证据。
