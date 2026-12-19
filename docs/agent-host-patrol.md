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
