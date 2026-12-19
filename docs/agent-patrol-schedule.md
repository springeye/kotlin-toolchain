# Agent Patrol Triggers and Scheduling

Patrol rules live in repository docs and are not bound to a specific agent
client or scheduling tool. Any agent client, automation feature, or cron + CLI
setup that can trigger a session can run patrols with the same state directory
and hand off seamlessly.

- **Shared state and isolation**: both patrols use the state directory under
  `git rev-parse --git-common-dir` in `agent-patrol/` (not committed). Issue
  patrol and PR patrol use independent state and locks: `issues.json` with
  `issues.lock`, and `prs.json` with `prs.lock`. Code-writing work (Issue
  patrol) uses the dedicated write worktree
  `<git-common-dir>/agent-patrol/worktree` guarded by `workspace-write.lock`;
  PR local verification uses its own
  `<git-common-dir>/agent-patrol/pr-verify-worktree` guarded by `prs.lock`
  (detached; cleaned before and after; never modifies author code). Neither
  patrol modifies the main worktree. See [AGENTS.md](../AGENTS.md),
  the [Issue patrol runbook](agent-issue-patrol.md), and the
  [PR review runbook](agent-pr-review.md).
- **Thin entry principle**: configure only the short standard prompts below
  in the scheduler. Authorization boundaries, labels, branches, worktrees,
  and workflow details stay in the repository docs so rule changes do not
  require editing every scheduler. If `AGENTS.md` or the referenced rule doc
  is missing or unreadable, report that and stop; do not act from memory or
  write rules.
- **Execution subject**: the session that receives a trigger only dispatches a
  subagent and reports. Every patrol action (including read-only scans,
  reviews, comments, and label changes) is executed by the subagent. Model
  selection follows the Beijing-time slot rule: on weekdays 09:00–12:00 and
  14:00–18:00 (excluding Chinese public holidays) peak hours, use only the
  GLM family; at other times DeepSeek is allowed. Specify the model
  explicitly when dispatching. GitHub replies follow the other party's
  language (English by default); patrol reports to the maintainer are in
  Chinese.

## Trigger model

1. **Event detector while a session is alive**: a lightweight background
   process watches GitHub state for this repository's Issues and PRs, the
   registry PRs in scope, the stable releases of the upstream
   JetBrains/kotlin-toolchain repository, and Issues/PRs on the host
   repository l0ng-ai/openidea that concern the maintainer or this plugin
   (author or assignee is the origin owner `springeye`, or the title/body
   mentions `springeye` or `kotlin-toolchain`). It wakes the relevant patrol
   only on actual events: a new Issue, a new comment, a PR state change
   (opened, closed, reopened, head or base update, review submitted, Draft
   conversion), a CI failure, a new stable upstream release (prerelease,
   draft, and `-dev-` builds are filtered out), or a relevant host Issue/PR
   event.
   Routine polls with no change must not wake the whole session; do not
   replace the event detector with a fixed-interval full patrol. On an event,
   the main session dispatches the corresponding patrol subagent under the
   rules above; use the patrol state and last-seen baseline to avoid duplicate
   wake-ups.
2. **Daily fallback full scan**: automation (or an equivalent scheduler)
   triggers each patrol for one full scan per day, covering downtime and
   missed events. Run at a low-traffic time (for example off-peak Beijing
   time; the exact time and tool are configured by the maintainer). The same
   thin prompts apply, and shared state/watermarks prevent duplicate writes.

The event detector script is `scripts/agent-patrol-watch.py` (state file at
`<git-common-dir>/agent-patrol/watch-state.json`). One-shot check and
background watch usage:

```bash
python scripts/agent-patrol-watch.py --once
python scripts/agent-patrol-watch.py --watch --interval 300
```

## Standard entry prompts

### Issue patrol and fix

```text
Run the scheduled Issue patrol for this repository.
Read AGENTS.md and docs/agent-issue-patrol.md at the repository root and follow their rules and default authorization boundaries strictly.
```

### PR tracking and review

```text
Run the scheduled PR patrol for this repository.
Read AGENTS.md and docs/agent-pr-review.md at the repository root and follow their rules and default authorization boundaries strictly.
```

### Upstream CLI release patrol (upgrade adaptation)

```text
A new stable Kotlin Toolchain CLI release was detected on JetBrains/kotlin-toolchain.
Read AGENTS.md and docs/cli-upgrade-runbook.md at the repository root and follow them strictly.
First perform a diff-audit inventory of the plugin against the new CLI release and produce a Chinese adaptation report with risk ratings.
Do not modify any code: implementation only happens after explicit maintainer confirmation of the report.
```

### OpenIDEA host issue/PR patrol

```text
A relevant Issue/PR event was detected on the host repository l0ng-ai/openidea.
Read AGENTS.md and docs/agent-host-patrol.md at the repository root and follow their rules and authorization boundaries strictly.
Investigate the Issue/PR (including any impact on this plugin) and produce a Chinese report with recommended actions and evidence.
Do not comment on GitHub, open PRs, or modify any code without explicit maintainer confirmation.
```

## Reference schedule

| Patrol | Primary trigger (session alive) | Daily fallback | Rule document |
| --- | --- | --- | --- |
| Issue patrol and fix | Background event detector on new Issue, new comment, or relevant state change | One full scan per day via automation | [Issue patrol runbook](agent-issue-patrol.md) |
| PR tracking and review | Background event detector on PR state change, new comment/review, or CI failure | One full scan per day via automation | [PR review runbook](agent-pr-review.md) |
| Upstream CLI release patrol | Background event detector on a new stable JetBrains/kotlin-toolchain release (prerelease/`-dev-` filtered) | One fallback scan per day via automation | [CLI upgrade runbook](cli-upgrade-runbook.md) |
| OpenIDEA host issue/PR patrol | Background event detector on a relevant l0ng-ai/openidea Issue/PR event (relevance filter: author/assignee is the origin owner, or title/body mentions `springeye`/`kotlin-toolchain`) | One fallback scan per day via automation | [Host patrol runbook](agent-host-patrol.md) |
| Refactor patrol (reserved, not enabled) | Reserved slot for a future periodic or event trigger | — | Deferred; no rule document yet |

Actual trigger times and hosting tools are configured by the maintainer in
the external scheduler.

## Reserved: refactor patrol

Refactor patrol is deferred. Its scheduling slot is reserved in the table
above, but no rule document or entry prompt exists yet. When enabled, add a
dedicated rule document, state/lock isolation, and prompt before dispatching;
do not start it without an explicit maintainer decision.

## New Environment Bootstrap

On a new machine, clone the repository, start an opencode session at the
repository root, and paste the entire code block below to the AI to set up
patrol monitoring automatically. The prompt is kept in its Chinese original
(AI executing it may reply in Chinese).

```text
这是一个全新的仓库环境。请为本仓库完整搭建 AI 巡检监控（事件侦测 + 每日兜底），按以下步骤自动完成：

1. 读取仓库根目录 AGENTS.md 的「AI 巡检」节与 docs/agent-patrol-schedule.zh-CN.md，严格遵循其中的规则、授权边界、薄入口原则与分时段模型规则。
2. 检查 GitHub CLI：运行 `gh auth status`。如果 gh 不可用或未登录，提示我安装并登录 gh，或退回脚本的匿名模式（未认证 api.github.com 请求）；无论哪种方式都确认代理是否可用（常用 http://127.0.0.1:7897），需要时设置 HTTP_PROXY/HTTPS_PROXY。
3. 校验脚本并建立基线：先运行 `python -m py_compile scripts/agent-patrol-watch.py` 确认脚本可运行，再运行 `python scripts/agent-patrol-watch.py --once` 建立巡检基线（需要代理时先设置 HTTP_PROXY/HTTPS_PROXY；首次运行只记录基线，预期无事件）。
4. 在后台 shell 启动事件侦测常驻进程：`python scripts/agent-patrol-watch.py --watch --interval 300`（需要代理时先设置 HTTP_PROXY/HTTPS_PROXY），并确认进程正常启动。事件侦测范围包含 JetBrains/kotlin-toolchain 的新稳定版发布（upstream_release 事件），以及宿主仓库 l0ng-ai/openidea 中与维护者或本插件相关的 Issue/PR 事件（scope=host，见 docs/agent-host-patrol.zh-CN.md）。
5. 创建每日兜底 automation：cron 表达式 "30 9 * * *"，时区 Asia/Shanghai；prompt 使用本文档的标准薄入口提示词（Issue 巡检 + PR 巡检合并的全量扫描，读取仓库根目录 AGENTS.md、docs/agent-issue-patrol.zh-CN.md 与 docs/agent-pr-review.zh-CN.md 并严格按其中规则与默认授权边界执行），由主会话派发 general 子代理执行；模型按分时段规则选择（09:30 属工作日高峰时段，只用 GLM 系模型，如 magpie/mrj/glm-5.3-flash；周末及法定节假日等空闲时段可用 DeepSeek）。
6. 全部完成后用中文汇报：每一步的执行结果、实际命令输出，以及未能验证或需要我确认的事项。
```
