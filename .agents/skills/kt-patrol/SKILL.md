---
name: Kotlin Toolchain Patrol
description: "启动巡检/巡检/issue & PR patrol: run the repo AI patrol session (启动巡检, monitor issues PRs, 盯 CI, review patrol, issue patrol, PR review tracking) per repo rules."
---

# Kotlin Toolchain Patrol

Thin entry for this repository's agent patrol. Do not improvise from memory — the rule
files are the authority.

1. Read [AGENTS.md](../../../AGENTS.md), section **Agent Patrol** — scope, authorization
   boundaries, labels, state layout, and execution rules.
2. Read the matching rule docs and follow them:
   - [docs/agent-issue-patrol.md](../../../docs/agent-issue-patrol.md) — issue patrol
   - [docs/agent-pr-review.md](../../../docs/agent-pr-review.md) — PR review tracking
     (including handling of `internal-agent` PRs)
   - [docs/agent-patrol-schedule.md](../../../docs/agent-patrol-schedule.md) — standard
     entry prompts: issue patrol / PR patrol / full-scan / upstream release / host patrol
3. Start the event watcher per the schedule doc: use `scripts/agent-patrol-watch.py` if
   present, otherwise `scripts/watch-prs-issues.ps1`. Only the daily full-scan fallback
   runs without it.
4. Subagent model rule: Beijing-time weekdays 9–12 / 14–18 (excl. CN holidays) are peak
   hours — GLM models only; other times allow DeepSeek. Always specify the model
   explicitly.
5. Stay inside the authorization boundaries: branch + PR for anything written, never
   push to `main`, never rerun/approve/cancel CI, report failures to the maintainer.
