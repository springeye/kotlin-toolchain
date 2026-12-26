# 主控实现会话工作流

英文原版：[lead-dev-workflow.md](lead-dev-workflow.md)（冲突以英文为准）

目标：维护者克隆本仓库后，仅凭仓库文件即可同时重启 AI 协作的两端——
巡检会话（[Agent Patrol](../agent-pr-review.md)、[Issue 巡检](agent-issue-patrol.zh-CN.md)、
[触发与调度](agent-patrol-schedule.zh-CN.md)）和本文描述的主控实现会话。

## 角色分工

| 会话 | 职责 | 禁止事项 |
|---|---|---|
| 巡检会话 | 只读扫描、评审、评论、打标签、诊断（见 `docs/agent-*.md`） | 修改代码 |
| 主控实现会话 | 撰写任务书、派发实现子代理、执行验证门禁、维护 PR | 自行修改代码——所有代码/文档/配置改动一律派发子代理 |

两个会话共用 `springeye` 账号，身份隔离靠标记而非凭证：PR 标题加 `[agent]`
前缀、`internal-agent` 标签、`agent/` 分支前缀（见
[agent-pr-review.md](../agent-pr-review.md) 的内部代理 PR 约定）。

## 实现流程

1. **任务书**——主控会话撰写自包含任务书：目标、文件、约束、验证步骤。
2. **专用写 worktree**——每任务一个，基于 `origin/main` 建。
   命名：`agent/<slug>` 或普通 slug。绝不在主工作区改动。
3. **实现子代理**执行任务书。
   模型策略（北京时间）：工作日 09:00–12:00 / 14:00–18:00（不含中国法定节假日）
   为高峰时段——只能用 GLM 系模型。其余时段（含周末、节假日）可用 DeepSeek。
   派发时必须显式指定模型；所选模型不可用时回退 GLM。

## 验证门禁（每批次）

- `cargo fmt --check`
- `cargo check`
- `cargo test`——全绿
- `cargo clippy`——无新增警告
- 面向用户的改动：双语更新 README / CHANGELOG（英文主版 + `.zh-CN.md` 译版）；
  CHANGELOG 措辞须遵守 AGENTS.md 的行业黑话禁令（只写平实人话）与精简规则
  （短句 bullet：粗体短标题 + 1–2 句大白话，不写实现细节）
- 提交：英文 Conventional Commits（`feat:`/`fix:`/`docs:`/…），用
  `git commit -F <file>`（禁止长 `-m`）；每次提交后立即 `git status`——
  已知异常会在提交后把提交前的工作区内容回写，需立即发现并恢复。

## PR 约定与合并

- 标题加 `[agent]` 前缀，打 `internal-agent` 标签，分支 `agent/…`
  （用 `gh pr edit <n> --add-label internal-agent`）。
- **长期授权（维护者授权，记录于 2026-12-19）**：主控会话可按编号顺序
  自动合并 CI 全绿的 `internal-agent` PR，冲突自行处理。合并其他任何内容
  （发布、tag、非代理 PR）仍需维护者明确授权。

## 事件监控

打开任何 PR 或 Issue 后，立即以后台 shell（不受 harness timeout 上限约束）
启动事件监控脚本 [scripts/watch-prs-issues.ps1](../../scripts/watch-prs-issues.ps1)。
脚本每 60 秒轮询 `gh api`，任何状态/评论/CI 变化即退出并唤醒会话。
严禁交互式轮询。

## 基准与对照材料

- `_ref_official-plugin/`、`_ref_kotlin-toolchain/`（未跟踪）：参考检出；
  恢复步骤见 [cli-upgrade-runbook.md](../cli-upgrade-runbook.zh-CN.md)。
- `.superpowers/sdd/`（未跟踪草稿区）：对照审计报告。
