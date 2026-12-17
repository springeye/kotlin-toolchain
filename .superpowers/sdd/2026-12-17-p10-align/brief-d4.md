# P10-D4 brief：离线诊断兜底修正（文件边界：diagnostics_check.rs）
- 真源：ground-truth-cli.md / ground-truth-editor.md / drift-list.md §④（先读）。
- 任务：D4-2 severity 引入 WEAK_WARNING 三档（Error/Warning/WeakWarning 映射，供后续 CLI 转发复用）；D4-3 invalid-product-type 的 range 收窄到 value 列范围，missing-product 定位到文件尾合理行；D4-4 新增 product: 空值、type: 空值检查（对齐官方 BlankValueNotAllowed/MissingProperties 语义）；D4-5 product.type=kmp/lib 且 platforms 缺失 → Warning（对齐 ProductPlatformsShouldNotBeEmpty）；D4-7 bad-dependency 放行官方合法 shorthand（1-2 段 artifact 形态），保留完整 GAV 检查或降 hint。
- 红线：以上为「离线兜底」，语义必须逐条对齐真源档案注明的官方诊断名；不手抄 56 项；CLI 转发管线由后续批次实现，本任务只做 schema 离线层。
- 禁 commit，禁动其他文件。验收：cargo test 全绿。产出报告 report-d4.md（逐条+官方诊断名对照+测试证据）。
