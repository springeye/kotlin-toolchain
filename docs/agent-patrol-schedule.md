# Agent Patrol Triggers and Scheduling

Patrol rules live in repository docs and are not bound to a specific agent
client or scheduling tool. Any agent client, automation feature, or cron + CLI
setup that can trigger a session can run patrols with the same state directory
and hand off seamlessly.

- **Shared state and isolation**: all patrols use the state directory under
  `git rev-parse --git-common-dir` in `agent-patrol/` (not committed). Issue
  patrol, PR patrol, and refactor patrol use independent state and locks:
  `issues.json` with `issues.lock`, `prs.json` with `prs.lock`, and
  `refactor.json` with `refactor.lock`. Code-writing work (Issue patrol) uses
  the dedicated write worktree
  `<git-common-dir>/agent-patrol/worktree` guarded by `workspace-write.lock`;
  PR local verification uses its own
  `<git-common-dir>/agent-patrol/pr-verify-worktree` guarded by `prs.lock`
  (detached; cleaned before and after; never modifies author code). Refactor
  patrol is report-only: it writes no code and makes no GitHub writes; its only
  file write is the untracked report under `.superpowers/sdd/refactor-patrol/`.
  No patrol modifies tracked files in the main worktree. See
  [AGENTS.md](../AGENTS.md), the [Issue patrol runbook](agent-issue-patrol.md),
  the [PR review runbook](agent-pr-review.md), and the
  [refactor patrol runbook](agent-refactor-patrol.md).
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
   draft, and `-dev-` builds are filtered out), a relevant host Issue/PR
   event, a host SDK capability change (wit package version or blob sha, or
   a new stable l0ng-ai/openidea release), or a new commit touching the
   official JetBrains plugin source directories on
   JetBrains/kotlin-toolchain.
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
3. **Weekly refactor patrol**: automation triggers one report-only
   repository-wide refactor scan per week (for example a low-traffic weekend
   slot; the exact day/time and tool are configured by the maintainer). It has
   no event detector and does not replace or duplicate the daily Issue/PR
   patrols. The report goes to `.superpowers/sdd/refactor-patrol/` and the
   patrol never edits code; implementation of a finding requires maintainer
   confirmation and goes through a dedicated write worktree plus `agent/`
   branch and `[agent]` PR.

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

### Host capability patrol (SDK wit / release change)

```text
A host SDK capability change was detected (a new openidea:plugin wit package version, a wit surface edit, or a new stable l0ng-ai/openidea release).
Read AGENTS.md and docs/agent-host-capability-patrol.md at the repository root and follow their rules and authorization boundaries strictly.
Audit the wit/SDK diff against docs/parity/gap-report.md, then either dispatch the alignment implementation (dedicated worktree, cargo test gate, [agent] branch + PR) or produce a Chinese report for a maintainer decision when uncertain.
Never merge, push to main, or touch anything outside the authorized worktree/PR flow.
```

### Official plugin parity patrol

```text
A new commit was detected on the official JetBrains plugin sources (sources/frontend, sources/frontend-api, sources/core-intellij, sources/amper-project-wizard, sources/amper-project-templates on JetBrains/kotlin-toolchain).
Read AGENTS.md and docs/agent-official-parity-patrol.md at the repository root and follow their rules and authorization boundaries strictly.
Audit the functional-surface diff against docs/parity/ conclusions; if upstream_release fired in the same window, merge both signals into one audit and one report.
Implement 1:1 alignment under the worktree + cargo test + [agent] branch/PR discipline; open a follow-up Issue on springeye/kotlin-toolchain for features blocked by host capabilities; never merge or push to main.
```

### Refactor patrol (weekly)

```text
Run the scheduled weekly refactor patrol for this repository.
Read AGENTS.md and docs/agent-refactor-patrol.md at the repository root and follow their rules and authorization boundaries strictly.
Scan the whole repository for code smells and write a Chinese report under .superpowers/sdd/refactor-patrol/. Report only: do not modify code, commit, merge, or push to main.
```

## Reference schedule

| Patrol | Primary trigger (session alive) | Daily fallback | Rule document |
| --- | --- | --- | --- |
| Issue patrol and fix | Background event detector on new Issue, new comment, or relevant state change | One full scan per day via automation | [Issue patrol runbook](agent-issue-patrol.md) |
| PR tracking and review | Background event detector on PR state change, new comment/review, or CI failure | One full scan per day via automation | [PR review runbook](agent-pr-review.md) |
| Upstream CLI release patrol | Background event detector on a new stable JetBrains/kotlin-toolchain release (prerelease/`-dev-` filtered) | One fallback scan per day via automation | [CLI upgrade runbook](cli-upgrade-runbook.md) |
| OpenIDEA host issue/PR patrol | Background event detector on a relevant l0ng-ai/openidea Issue/PR event (relevance filter: author/assignee is the origin owner, or title/body mentions `springeye`/`kotlin-toolchain`) | One fallback scan per day via automation | [Host patrol runbook](agent-host-patrol.md) |
| Host capability patrol | Background event detector on an SDK wit version/blob-sha change (`host_sdk_change`) or a new stable l0ng-ai/openidea release (`host_release`) | One fallback scan per day via automation | [Host capability patrol runbook](agent-host-capability-patrol.md) |
| Official plugin parity patrol | Background event detector on a new commit touching the official plugin source dirs on JetBrains/kotlin-toolchain (`official_plugin_change`) | One fallback scan per day via automation | [Official parity patrol runbook](agent-official-parity-patrol.md) |
| Refactor patrol (weekly) | No event trigger; scheduled weekly automation | One report-only full-repository scan per week via automation | [Refactor patrol runbook](agent-refactor-patrol.md) |

Actual trigger times and hosting tools are configured by the maintainer in
the external scheduler.

## Weekly refactor patrol

Refactor patrol is enabled once per week by maintainer decision, report-only.
Its scope is a repository-wide code-smell scan (duplication, merge/split
candidates, dead code), its rule document is the
[refactor patrol runbook](agent-refactor-patrol.md), its state is
`refactor.json` with `refactor.lock`, and its output is a report under
`.superpowers/sdd/refactor-patrol/`. It never changes code. Implementing any
finding still requires maintainer confirmation and follows the standard patrol
implementation flow (dedicated write worktree, `cargo test` gate, `agent/`
branch + `[agent]` PR; never merge or push to `main`). It runs independently of
the daily Issue and PR patrols.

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
4. 在后台 shell 启动事件侦测常驻进程：`python scripts/agent-patrol-watch.py --watch --interval 300`（需要代理时先设置 HTTP_PROXY/HTTPS_PROXY），并确认进程正常启动。事件侦测范围包含 JetBrains/kotlin-toolchain 的新稳定版发布（upstream_release 事件）、宿主仓库 l0ng-ai/openidea 中与维护者或本插件相关的 Issue/PR 事件（scope=host，见 docs/agent-host-patrol.zh-CN.md）、宿主 SDK 能力更新（host_sdk_change / host_release，见 docs/agent-host-capability-patrol.zh-CN.md），以及官方插件源码目录的新提交（official_plugin_change，见 docs/agent-official-parity-patrol.zh-CN.md）。
5. 创建每日兜底 automation：cron 表达式 "30 9 * * *"，时区 Asia/Shanghai；prompt 使用本文档的标准薄入口提示词（Issue 巡检 + PR 巡检合并的全量扫描，读取仓库根目录 AGENTS.md、docs/agent-issue-patrol.zh-CN.md 与 docs/agent-pr-review.zh-CN.md 并严格按其中规则与默认授权边界执行），由主会话派发 general 子代理执行；模型按分时段规则选择（09:30 属工作日高峰时段，只用 GLM 系模型，如 magpie/mrj/glm-5.3-flash；周末及法定节假日等空闲时段可用 DeepSeek）。宿主能力巡检（docs/agent-host-capability-patrol.zh-CN.md）与官方插件对齐巡检（docs/agent-official-parity-patrol.zh-CN.md）各建一个每日兜底 automation，同样使用对应的标准薄入口提示词与分时段模型规则。每周重构巡检另建一个每周 automation：cron 表达式 "0 10 * * 0"，时区 Asia/Shanghai，prompt 使用本文档「Refactor patrol (weekly)」标准薄入口提示词，同样遵守分时段模型规则，只出报告不改代码。
6. 全部完成后用中文汇报：每一步的执行结果、实际命令输出，以及未能验证或需要我确认的事项。

若本环境不是全新仓库（已有巡检会话/监控进程/automation），执行前先盘点存量：①列出已存在的 automation 与正在运行的 agent-patrol-watch 监控进程，重复的跳过，只补建缺失的兜底任务；②重启监控进程前必须先按 CommandLine 匹配杀掉全部旧 agent-patrol-watch 实例（Get-CimInstance Win32_Process 过滤），再启动新的 --watch 进程，禁止新旧双开（避免并发写同一 watch-state.json 造成假事件）。
```
