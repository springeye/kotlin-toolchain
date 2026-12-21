# 宿主能力更新巡检 Runbook

英文主版本：[agent-host-capability-patrol.md](agent-host-capability-patrol.md)（冲突以英文为准）。

通用规则：[AGENTS.md](../AGENTS.md)（AI 巡检节与共享巡检约定）与[触发与排程](agent-patrol-schedule.zh-CN.md)。

## 检测源与事件

- **权威信号**：SDK 的 wit 包版本——`l0ng-ai/openidea` 仓库
  `sdk/rust/openidea-plugin/wit/plugin.wit` 中的
  `package openidea:plugin@<版本>` 声明（SDK 与宿主同仓库）。侦测脚本通过
  GitHub contents API 读取该文件（不 clone），同时跟踪 blob sha，因此同一
  版本内的 wit 面编辑也算变更。次级信号：`l0ng-ai/openidea` 的稳定版
  release/tag（过滤 draft、prerelease 与 `-dev-` 构建）。
- **状态桶**（`<git-common-dir>/agent-patrol/watch-state.json`）：`host_sdk`
  （`wit` 版本/blob sha + 已见稳定 release）。
- **事件**（均带 `"scope": "host_sdk"` 与 `"repo": "l0ng-ai/openidea"`）：
  - `host_sdk_change`（`kind: "wit_version"`）——wit 版本或 blob sha 变化
    （`old_version`/`new_version`、`old_blob_sha`/`new_blob_sha`）。
  - `host_release`（`kind: "stable_release"`）——新的稳定版 release/tag
    （`tag`、`name`、`url`、`published_at`）。
- 每日兜底全量扫描同样覆盖会话离线期间遗漏的事件。

## 事件触发后的流程

1. 拉取真实变更：对比新旧版本或 release tag 之间的 wit 文件 / SDK 代码
   （contents API diff，或 [宿主巡检细则](agent-host-patrol.zh-CN.md)引用的
   宿主源码本地 checkout），审计变更内容：新增能力、移除能力、签名变化、
   破坏性变更。
2. 对照 `docs/parity/gap-report.md` 中 blocked-on-capability 的条目。
3. 两种走向：
   - **能明确解阻或需要对齐**：派发实现子代理——专用写入 worktree
     （`<git-common-dir>/agent-patrol/worktree`，`workspace-write.lock`
     独占），实现后过 `cargo test` 验证门禁，推送 `[agent]` 前缀的
     **分支 + PR**（绝不直接动 `main`）。分支/PR 纪律遵循 AGENTS.md 与
     [docs/agents/lead-dev-workflow.md](agents/lead-dev-workflow.md)。
   - **拿不准**：产出中文报告（影响、选项、风险、建议），先询问维护者，
     不做任何实现。
4. 能力 **breaking change** 的对齐同样走本 runbook：审计对本插件 manifest
   与运行时 API 用法的影响，之后要么走实现（worktree + PR 纪律），要么
   报告请维护者决策。

## 授权边界

- **无需确认即可**：读取、本地分析、diff 审计、中文报告。
- **凭本 runbook 的常设授权可做**：专用写入 worktree 中的实现、
  `cargo test` 验证、`[agent]` 前缀分支 + PR。合并、发布、打 tag、关闭
  Issue/PR 仍需维护者明确确认。绝不修改主工作区，绝不 push 到 `main`，
  绝不触碰生产数据。
- 侦测脚本只报告变化，不判定语义；所有判断须引用文件路径与版本号作证据。

## 汇报格式（中文）

1. 事件：类型（`host_sdk_change` / `host_release`）、新旧 wit 版本或 tag、链接。
2. 变更审计：wit/SDK 实际 diff 摘要（新增/移除/破坏性变更，引用文件路径）。
3. 对 gap-report 中 blocked-on-capability 条目的影响（解阻 / 仍受阻 / 新增受阻）。
4. 已派发的实现（worktree、分支、PR 链接、`cargo test` 结果）或待维护者决策的选项。
