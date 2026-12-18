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
   process watches GitHub state for this repository's Issues and PRs and the
   registry PRs in scope. It wakes the relevant patrol only on actual events:
   a new Issue, a new comment, a PR state change (opened, closed, reopened,
   head or base update, review submitted, Draft conversion), or a CI failure.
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

## Reference schedule

| Patrol | Primary trigger (session alive) | Daily fallback | Rule document |
| --- | --- | --- | --- |
| Issue patrol and fix | Background event detector on new Issue, new comment, or relevant state change | One full scan per day via automation | [Issue patrol runbook](agent-issue-patrol.md) |
| PR tracking and review | Background event detector on PR state change, new comment/review, or CI failure | One full scan per day via automation | [PR review runbook](agent-pr-review.md) |
| Refactor patrol (reserved, not enabled) | Reserved slot for a future periodic or event trigger | — | Deferred; no rule document yet |

Actual trigger times and hosting tools are configured by the maintainer in
the external scheduler.

## Reserved: refactor patrol

Refactor patrol is deferred. Its scheduling slot is reserved in the table
above, but no rule document or entry prompt exists yet. When enabled, add a
dedicated rule document, state/lock isolation, and prompt before dispatching;
do not start it without an explicit maintainer decision.
