# P10-W2A report：CLI 诊断转发模块（diag_forward.rs）

- 日期 2026-12-17。改动：新建 `src/diag_forward.rs`；`src/lib.rs` 仅加一行 `mod diag_forward;`（紧随 diagnostics_check 之后）。禁 commit 遵守。

## 入口签名

- `pub struct ForwardedDiagnostic { severity: Severity3, message: String, file: Option<String>, line: Option<u32>, column: Option<u32> }`（line/column 已从 CLI 1-based 转为 0-based LSP 坐标；无 range 时为 None；`\\`→`/` 归一）
- `pub fn forward_diagnostics(cli_output: &str) -> Vec<ForwardedDiagnostic>`
- `pub fn forward_diagnostics_with_skipped(cli_output: &str) -> (Vec<ForwardedDiagnostic>, usize)` —— 版本容错计数：不识别的行丢弃并计数，绝不崩溃
- `pub fn forward_for_command(command: &str, cli_output: &str) -> Vec<ForwardedDiagnostic>` —— brief 要求的「命令+输出」入口；0.15.0 全命令共用同一 reporter，command 目前透传不参与解析
- severity 复用 `diagnostics_check::Severity3` 三档（ERROR/WARNING/WEAK WARNING，WEAK→Info 降档不丢弃）

## 官方格式真源（0.15.0 终裁）

`_ref_kotlin_toolchain/.../cli/RichTerminalProblemReporter.kt`（severityPrefix L195-198、boxed 渲染 L143-149、location 1-based L113），交叉核对 ground-truth-cli.md 实测记录。三种形态全支持：
1. 带 range 盒式（`╭─ SEV: msg` / `│ → path:line:col (module)` / 回显+指针+`╰─`），message 多行 `│ ` 续行并回拼；
2. 无 range 盒式（`│ → path` 无行号）；
3. 全局形态（行首 `ERROR: msg`，无文件）。

## fixture 覆盖（7 测全绿）

show modules 双诊断（WEAK WARNING project.yaml:2:3 多行 message / WARNING androidApp\module.yaml:23:14 带 module 后缀与 Windows 路径）、全局 ERROR（`Couldn't find module(s) named:`，show checks -m nonexistent 实测语义）、无 range 路径、未知格式 3 行全弃计数、噪声中夹真实诊断仍解析、forward_for_command 与命令无关一致性。

## 验证证据

- `cargo test --lib diag_forward`：**7 passed / 0 failed**。
- 全库 `cargo test`：214 passed / 1 failed；唯一失败 `tests::completion_wiring_excludes_already_written_keys`（src/lib.rs:1846）属并行任务的 Batch B 在途接线（两次运行间 2→1 失败数变化可证在途），与本模块无关。
- `cargo clippy --lib --tests -- -D warnings`：diag_forward.rs **0 findings**；现存告警全部位于 kotlinnav.rs / quickfix.rs / lib.rs（并行任务在途文件）。

## 剩余风险 / 待后续批次

- 编辑器 Diagnostic 投递（含文件匹配、Range end 列）与 CLI 进程调用接线留给 lib.rs 后续批次（本模块为纯函数，不 spawn 进程）。
- 全局 `ERROR: ` 行首形态理论上会吞掉非诊断的行首 ERROR 文本（如 build 失败 summary）；0.15.0 实测 summary 走 logger 非该 reporter，但极端输出下存在误收可能，接线批次可加输出上下文过滤。
