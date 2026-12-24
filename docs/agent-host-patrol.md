# OpenIDEA Host Issue/PR Patrol Runbook

Chinese version: [agent-host-patrol.zh-CN.md](agent-host-patrol.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [triggers and schedule](agent-patrol-schedule.md).

## Scope and relevance filter

- **Watched repository**: `l0ng-ai/openidea` (the OpenIDEA host). The event
  detector `scripts/agent-patrol-watch.py` polls its Issues and PRs (state
  buckets `host_issues` / `host_prs` in
  `<git-common-dir>/agent-patrol/watch-state.json`).
- **Relevance filter** — only entries concerning the maintainer or this
  plugin produce events. An Issue/PR is relevant when:
  - its author login equals the origin owner (`springeye`), or any assignee
    equals the origin owner; or
  - its title or body (case-insensitive) contains `springeye` (covers
    `@springeye` mentions) or `kotlin-toolchain` (covers the
    `springeye.kotlin-toolchain` plugin).
- Once an entry is tracked, it stays tracked even if it later stops matching
  the filter, so follow-up comments are not missed.

## Trigger events

`new_issue`, `issue_comment`, `new_pr`, `pr_state_change` (open/close/reopen,
Draft conversion, merge), `pr_comment`, `pr_review`. All carry
`"scope": "host"` and `"repo": "l0ng-ai/openidea"`. A daily fallback scan
also covers anything missed while the session was offline.

### Tracked-issue recheck (added 2026-12-24)

**Blind-spot background**: the detector's relevance scan only sees the
"latest 50 by updated_at" window; once an investigated issue slides out of
that window, its later changes (closed, reopened, new comments) can never
fire an event again. Actual case: host Issue #12096 (editor tab title
provider) was investigated on 2026-12-22 and archived; host PR #12449 merged
on 2026-12-24 and closed it — but #12096 was long out of the window, so both
patrols (the host watcher and the capability watcher's plugin.wit blob
comparison) missed the newly implemented host API until a manual
reconciliation found it.

**New logic**
(`scripts/agent-patrol-watch.py::tracked_host_issue_events`, run by
`run_tracked_issue_recheck` alongside every host relevance scan round):

- Reads the `investigated` list from `host.json` and queries each tracked
  number individually (cheap: two calls per number — the issue + all
  comments).
- A `state` change (closed/reopened) emits `host_issue_state_change`; a
  comment-count increase emits `issue_comment` events for comments after
  `last_checked_at` (falling back to `reply_at`/`created_at`), each with
  `source: tracked_recheck`.
- Recheck results (state/comments/last_checked_at) are written back into
  the matching `host.json` entries atomically, so a change never fires
  twice.

**When a patrol session receives a `tracked_recheck` event**: investigate
and report as usual under this runbook; if the event shows the host has
implemented a plugin-relevant API surface (like #12449 implementing the tab
title provider and closing #12096), the report must include a suggested
status update for the matching parity Issue row and follow the "plugin
alignment plan" section of
[agent-host-capability-patrol](agent-host-capability-patrol.md) to pick the
follow-up path (current SDK pin suffices → dispatch the alignment
implementation; needs an SDK pin upgrade → register gate conditions in the
parity Issue).

## Patrol actions

- Investigate the Issue/PR: read it and its comments/reviews; when host
  behavior matters, consult the host source checkout at
  `C:\Users\develop\scoop\apps\Rustup\current\.cargo\git\checkouts\openidea-7faf5f9c9e6a9886\2ecabf4`
  to judge the impact on this plugin (runtime capabilities, manifest,
  packaging, release flow).
- Produce a Chinese report: what happened, who is involved, the relation to
  this plugin, the impact and risk, recommended actions, and cited evidence
  (links, quotes, source file paths).
- Mark investigated entries in
  `<git-common-dir>/agent-patrol/host.json` (atomic writes, untracked) to
  avoid duplicate investigation across wake-ups.

## Authorization boundary

- **Allowed without confirmation**: reading, local analysis, and proposing
  actions inside the Chinese report.
- **Requires explicit maintainer confirmation**: any GitHub write (comment,
  review, PR, label) and any code change. A passed report or silence is
  never authorization.
- **Forbidden**: merging, releasing, tag pushes, closing Issues/PRs,
  modifying the main worktree, and touching production data.

## Reporting format (Chinese)

1. 事件：类型、仓库、编号、标题、作者、链接。
2. 内容摘要：正文与关键评论/评审。
3. 与本插件的关系与影响评估（引用宿主源码路径佐证）。
4. 建议行动（含是否需要维护者决策）。
