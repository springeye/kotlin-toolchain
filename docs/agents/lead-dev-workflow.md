# Lead implementation workflow

Chinese version: [lead-dev-workflow.zh-CN.md](lead-dev-workflow.zh-CN.md)

Goal: a maintainer cloning this repo can restart BOTH sides of the AI collaboration
from repo files alone — the patrol session ([Agent Patrol](../agent-pr-review.md),
[Issue patrol](agent-issue-patrol.md), [schedule](agent-patrol-schedule.md)) and the
lead implementation session described here.

## Role split

| Session | Does | Never does |
|---|---|---|
| Patrol session | read-only scans, reviews, comments, labels, diagnosis (see `docs/agent-*.md`) | edits code |
| Lead implementation session | writes task briefs, dispatches implementation subagents, runs verification gates, maintains PRs | edits code itself — ALL code/doc/config changes go through subagents |

Both sessions share the `springeye` account, so identity separation is by markers,
not credentials: PR titles prefixed `[agent]`, the `internal-agent` label, and the
`agent/` branch prefix (see "Internal agent PRs" in
[agent-pr-review.md](../agent-pr-review.md)).

## Implementation flow

1. **Task brief** — the lead session writes a self-contained brief: goal, files,
   constraints, verification steps.
2. **Dedicated write worktree** — one per task, branched off `origin/main`.
   Naming: `agent/<slug>` or plain slugs. Never work in the main workspace.
3. **Implementation subagent(s)** execute the brief.
   Model policy (Beijing time): weekdays 09:00–12:00 / 14:00–18:00
   (excluding CN public holidays) are peak hours — GLM models only. All other
   times (off-peak, weekends, holidays) may use DeepSeek. Always specify the
   model explicitly when dispatching; if the chosen model is unavailable,
   fall back to GLM.

## Verification gates (every batch)

- `cargo fmt --check`
- `cargo check`
- `cargo test` — all green
- `cargo clippy` — no new warnings
- User-facing changes: update README / CHANGELOG in both languages
  (English master + `.zh-CN.md` twin); CHANGELOG wording must follow the
  jargon ban in AGENTS.md (plain human language only) and its concision rule
  (short bullets: bold short title + 1–2 plain sentences, no implementation
  detail)
- Commits: English Conventional Commits (`feat:`/`fix:`/`docs:`/…) via
  `git commit -F <file>` (never long `-m`); run `git status` after EVERY commit —
  a known anomaly can write pre-commit workspace content back after a commit;
  detect and restore immediately.

## PR convention and merges

- Title prefixed `[agent]`, labeled `internal-agent`, branch `agent/…`
  (use `gh pr edit <n> --add-label internal-agent`).
- **Standing grant (maintainer authorization recorded 2026-12-19)**: the lead
  session may auto-merge `internal-agent` PRs in numeric order once CI is green,
  resolving conflicts as needed. Merging anything else still requires explicit
  maintainer authorization (releases, tags, non-agent PRs).

## Event monitoring

After opening ANY PR or Issue, start the event watcher
[scripts/watch-prs-issues.ps1](../../scripts/watch-prs-issues.ps1) as a
background shell (no harness timeout cap). It polls `gh api` every 60s and
exits on any state/comment/CI change, waking the session. Never poll
interactively.

## Ground-truth / parity materials

- `_ref_official-plugin/` and `_ref_kotlin-toolchain/` (untracked): reference
  checkouts; restore procedure in [cli-upgrade-runbook.md](../cli-upgrade-runbook.md).
- `.superpowers/sdd/` (untracked scratch): parity audit reports.
