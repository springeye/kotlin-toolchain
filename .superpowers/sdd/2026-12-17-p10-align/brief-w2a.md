# P10-W2A brief：CLI 诊断转发模块（文件边界：仅新文件 src/diag_forward.rs）
- 真源：ground-truth-cli.md（build/show modules 输出实测含诊断行格式）/ ground-truth-editor.md §3（FrontendDiagnosticId 56 项）/ drift-list.md D4-1。
- 任务：新建 src/diag_forward.rs——解析 `kotlin build` / `kotlin show modules` 输出中的官方诊断行（含 WEAK WARNING/WARNING/ERROR 三档，用 diagnostics_check.rs 已有的 Severity3），映射为插件 Diagnostic（severity/消息/range 按输出行映射，能定位到 yaml 文件的带文件路径）；处理 0.15.0 前置诊断行格式 + 版本容错（未知格式不崩溃、原样丢弃并计数）；提供入口签名 `pub fn forward_diagnostics(cli_output: &str) -> Vec<...>`（命名可按现库惯例调整）；不实际调用 CLI 进程（调用接线由 lib.rs 后续批次做），但提供「给定命令+输出→诊断」纯函数与 fixture 单测（从 ground-truth-cli.md 实测输出抄录 fixture）。
- 禁 commit；仅新建该文件；不动任何现有文件。验收：cargo test 该模块全绿 + 模块级 clippy 干净。产出 report-w2a.md（入口签名+fixture 覆盖），回报 ≤5 行。
