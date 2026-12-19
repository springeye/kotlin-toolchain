# OpenIDEA 宿主 Issue/PR 巡检细则

英文原版：[agent-host-patrol.md](agent-host-patrol.md)（冲突以英文原文为准）

通用规则：[AGENTS.md](../AGENTS.md)（「AI 巡检」节与共享巡检约定）及[触发与排程](agent-patrol-schedule.zh-CN.md)。

## 范围与相关性过滤

- **监控仓库**：`l0ng-ai/openidea`（OpenIDEA 宿主）。事件侦测脚本 `scripts/agent-patrol-watch.py` 轮询其 Issue 与 PR（状态桶 `host_issues` / `host_prs`，位于 `<git-common-dir>/agent-patrol/watch-state.json`）。
- **相关性过滤**——只有涉及维护者或本插件的条目才触发事件。Issue/PR 满足以下任一条件即为相关：
  - 作者 login 等于 origin owner（`springeye`），或任一被指派人等于 origin owner；或
  - 标题或正文（不区分大小写）包含 `springeye`（覆盖 `@springeye` 提及）或 `kotlin-toolchain`（覆盖 `springeye.kotlin-toolchain` 插件）。
- 条目一旦进入跟踪，即使后续不再匹配过滤条件也继续跟踪，避免漏掉后续评论。

## 触发事件

`new_issue`、`issue_comment`、`new_pr`、`pr_state_change`（打开/关闭/重开、转 Draft、合并）、`pr_comment`、`pr_review`。均带 `"scope": "host"` 与 `"repo": "l0ng-ai/openidea"`。每日兜底扫描覆盖会话离线期间遗漏的事件。

## 巡检动作

- 调查该 Issue/PR：阅读正文与评论/评审；涉及宿主行为时查阅宿主源码检出 `C:\Users\develop\scoop\apps\Rustup\current\.cargo\git\checkouts\openidea-7faf5f9c9e6a9886\2ecabf4`，判断对本插件的影响（运行时能力、manifest、打包、发布流程）。
- 产出中文报告：发生了什么、涉及谁、与本插件的关系、影响与风险、建议行动、引用证据（链接、原文、源码路径）。
- 在 `<git-common-dir>/agent-patrol/host.json`（原子写入、不入库）中登记已调查条目，避免重复调查。

## 授权边界

- **无需确认即可**：阅读、本地分析、在中文报告中提出行动建议。
- **需维护者明确确认**：一切 GitHub 写操作（评论、评审、提 PR、贴标签）与任何代码改动。报告通过或保持沉默均不构成授权。
- **禁止**：合并、发布、推 tag、关闭 Issue/PR、修改主工作区、触碰生产数据。

## 汇报格式（中文）

1. 事件：类型、仓库、编号、标题、作者、链接。
2. 内容摘要：正文与关键评论/评审。
3. 与本插件的关系与影响评估（引用宿主源码路径佐证）。
4. 建议行动（含是否需要维护者决策）。
