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

### 已调查条目的逐条复查（tracked-issue recheck，2026-12-24 补）

**盲区背景**：事件侦测脚本对宿主的相关性扫描只看「最近更新 50 条」窗口，已调查条目一旦滑出窗口，其后续变化（closed、reopened、新评论）就再也触发不了事件。实际案例：宿主 Issue #12096（editor tab title provider）2026-12-22 调查后归档，宿主 PR #12449 于 2026-12-24 合并并关闭该 Issue——但 #12096 早已不在 50 条窗口内，两条巡检（host watcher 与 capability watcher 的 plugin.wit blob 比对）都漏掉了，宿主已实现的 API 面直到人工对账才发现。

**新逻辑**（`scripts/agent-patrol-watch.py::tracked_host_issue_events`，由 `run_tracked_issue_recheck` 在 host 相关性扫描的每一轮一并执行）：

- 读取 `host.json` 的 `investigated` 列表，对每个已调查编号单独调用 issues API（数量少，每条一轮两次调用：issue 本体 + 全量评论）。
- `state` 变化（closed/reopened）→ `host_issue_state_change` 事件；有 `comments` 计数增长 → 按 `last_checked_at`（缺省回退 `reply_at`/`created_at`）截取新评论发 `issue_comment` 事件（`source: tracked_recheck`）。
- 复查结果（state/comments/last_checked_at）原子写回 `host.json` 对应条目，避免同一变化重复触发。

**巡检会话收到 `tracked_recheck` 事件时**：按本细则正常调查产出报告；若事件表明宿主已实现某插件相关 API 面（如 #12449 实现 tab title provider 并关闭 #12096），报告必须包含对 parity Issue 对应行的状态更新建议，并按[宿主能力巡检](agent-host-capability-patrol.zh-CN.md)的「本插件对齐计划」节判定跟进路径（现有 SDK pin 可实现 → 派发对齐实现；需 SDK pin 升级 → 登记 parity Issue 注明门禁条件）。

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
