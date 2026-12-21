# 官方插件对齐巡检 Runbook

英文主版本：[agent-official-parity-patrol.md](agent-official-parity-patrol.md)（冲突以英文为准）。

通用规则：[AGENTS.md](../AGENTS.md)（AI 巡检节与共享巡检约定）与[触发与排程](agent-patrol-schedule.zh-CN.md)。

## 检测源与事件

- **监控路径**：官方 JetBrains IDE 插件源码位于
  `JetBrains/kotlin-toolchain` 仓库的 `sources/frontend`、
  `sources/frontend-api`、`sources/core-intellij`、
  `sources/amper-project-wizard`、`sources/amper-project-templates` 目录。
  侦测脚本调用 commits API 时按上述目录各带一个 `path` 参数（一次请求，
  GitHub 按路径并集匹配），跟踪这些路径的最新 commit sha。
- **状态桶**：`<git-common-dir>/agent-patrol/watch-state.json` 的
  `official_plugin`。
- **事件**：`official_plugin_change`（带 `"scope": "official_plugin"`、
  `"repo": "JetBrains/kotlin-toolchain"`、`kind: "source_commit"`，含
  `old_sha`/`new_sha`、提交信息预览、作者、日期与 URL）。每日兜底全量
  扫描同样覆盖会话离线期间遗漏的事件。
- **与上游 CLI 发布巡检的关系**：`upstream_release`（CLI 稳定版）与
  `official_plugin_change` 是同一仓库的两条独立信号线，互不重复，各自
  触发。

## 与上游 CLI 发布巡检的协调规则

`official_plugin_change` 与 `upstream_release` 同时或相继（同一巡检会话内）
触发时，**合并为一次 diff 审计、一份报告同时覆盖两个信号**；不得对同一
窗口重复派发审计或实现。合并报告须注明哪些结论来自 CLI 发布、哪些来自
官方插件源码。

## 事件触发后的流程

1. 拉取自上次已见 sha 以来的 commit 区间（按上述源码目录过滤的 commits
   API），审计功能面 diff：新增/变化/移除的补全数据、模板、向导流程、IDE
   集成点。
2. 对照 [docs/parity/](parity/) 现有结论（尤其是
   [gap-report.md](parity/gap-report.md)）以及 parity 文档与 AGENTS.md 中
   `_ref_official-plugin` 反编译基线的比对流程。
3. 按与所有巡检实现相同的纪律实施 1:1 对齐：专用写入 worktree
   （`<git-common-dir>/agent-patrol/worktree`，`workspace-write.lock`
   独占）、`cargo test` 门禁、`[agent]` 前缀**分支 + PR**，绝不直接在
   `main` 上。比对测试 `templates_match_official_sources` 依赖
   `_ref_official-plugin/decompiled/amper/fileTemplates/internal/` 的本地
   检出；缺失时在报告中说明，不得凭记忆猜测。
4. **因宿主能力无法实现的功能**：在本仓库 `springeye/kotlin-toolchain` 开
   GitHub Issue 记录跟进，关联对应 gap-report 条目。语言遵循仓库惯例
   （文档与提交用英文；Issue 可用英文或中文，为与文档规则一致优先英文）。
   不得在上游 JetBrains 仓库开 Issue。
5. 含糊或有风险的内容写入中文报告请维护者决策，不派发实现。

## 授权边界

- **无需确认即可**：读取、本地分析、diff 审计、中文报告，以及上文所述
  在本仓库开的跟进 Issue。
- **凭常设授权可做**：专用写入 worktree 中的实现、`cargo test` 验证、
  `[agent]` 分支 + PR。合并、发布、打 tag、关闭 Issue/PR，以及任何针对
  上游 JetBrains 仓库的动作，都需维护者明确确认。绝不修改主工作区，绝不
  push 到 `main`，绝不触碰生产数据。

## 汇报格式（中文）

1. 事件：`official_plugin_change`，新旧 sha、提交信息预览、链接；如与
   `upstream_release` 合并审计，注明两个信号的覆盖范围。
2. 功能面 diff 审计摘要（新增/变化/移除，对照 parity 结论与 gap-report 条目）。
3. 已派发的对齐实现（worktree、分支、PR 链接、`cargo test` 结果）；因宿主
   能力无法实现的功能及已开的跟进 Issue 链接。
4. 待维护者决策的选项与风险。
