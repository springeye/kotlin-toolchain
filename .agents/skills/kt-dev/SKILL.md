---
name: Kotlin Toolchain Lead Dev
description: "推进开发/继续开发/lead dev: continue lead implementation of the parity batches (推进开发, 继续批次, 实施任务, implement next batch, 继续开发, lead dev) per repo workflow."
---

# Kotlin Toolchain Lead Dev

Thin entry for leading implementation work in this repository.

1. Read [AGENTS.md](../../../AGENTS.md), sections **Agent Patrol** and the lead
   implementation pointer (see [docs/agents/lead-dev-workflow.md](../../../docs/agents/lead-dev-workflow.md)
   — the authoritative workflow; added by the lead-dev-workflow PR). Follow the
   subagent-dispatch rule: the lead session never edits code directly.
2. Task sources, in order:
   - [docs/parity/feasibility-verdict.md](../../../docs/parity/feasibility-verdict.md),
     section 3 — priority-ordered feasible work. Batches: C done via #10, D done via
     #11, E in flight; next = F (plugin.yaml), G (navigation), H (wrapper — needs a
     maintainer network-capability decision before starting).
   - [docs/parity/gap-report.md](../../../docs/parity/gap-report.md), section 3 —
     ground-truth cross-check evidence for each item.
3. PR/Issue conventions: branch + PR titled `[agent] ...` with the `internal-agent`
   label; commits in English Conventional Commits (`git commit -F`, never long `-m`).
4. After opening any PR, start the event watcher
   (`scripts/watch-prs-issues.ps1 -Prs <opened>`) so review/CI events wake the session.
5. Merge grant rule: merges require explicit maintainer authorization — never merge,
   never push to `main` yourself.
6. Verification gates: run the repo's verification (cargo test baseline; gates as
   defined in the workflow doc) before claiming any batch done.
