# Refactor Patrol Runbook

Chinese version: [agent-refactor-patrol.zh-CN.md](agent-refactor-patrol.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [triggers and schedule](agent-patrol-schedule.md).

## Trigger and cadence

- **Weekly automation trigger**: refactor patrol runs once per week from the
  external scheduler (exact day/time configured by the maintainer; a
  low-traffic weekend slot is recommended). It has no event detector and does
  not depend on the GitHub event watcher.
- **Execution subject**: the triggered session only dispatches a subagent and
  reports. Model selection follows the Beijing-time slot rule; specify the
  model explicitly when dispatching. The patrol report to the maintainer is in
  Chinese.
- **State and isolation**: state lives in
  `<git-common-dir>/agent-patrol/refactor.json` with the exclusive lock
  `refactor.lock` (never committed), independent of `issues.lock` and
  `prs.lock`. Write state atomically and record the last scanned commit SHA and
  report path so a duplicate weekly run can be skipped when nothing changed.
- **Relation to daily patrols**: refactor patrol is independent of the daily
  Issue/PR patrols. It neither replaces their full scans nor duplicates their
  issue triage, PR review, or event handling.

## Scope and scan checklist

Scan the whole repository read-only at the current `origin/main` (or the
checked-out baseline recorded in the report): Rust sources under `src/` and
`crates/`, plus scripts, workflow files, and generators. Checklist:

1. **Duplication**: repeated logic, constants, templates, schemas, or test
   fixtures across modules that should be shared or merged.
2. **Merge or split candidates**: oversized modules, functions, or impl blocks
   that should be split; scattered small types or helpers that belong
   together; overly generic abstractions with a single caller.
3. **Dead code**: unused functions, imports, constants, files, stale feature
   flags, obsolete compatibility shims, and unreachable branches.
4. **Structure and consistency**: naming, error-handling patterns, module
   boundaries, and test coverage gaps that block safe refactoring.

Cite concrete `path:line` evidence for every finding. Do not claim behavior
changes or compiler facts without reading the actual code; verify suspicious
content at byte level when needed.

## Report format

Write the report as Markdown to
`.superpowers/sdd/refactor-patrol/<YYYY-MM-DD>.md` in the main workspace
(untracked scratch; create the directory if missing). This report file is the
only allowed write in the main worktree; never modify tracked files. Sections:

1. **Metadata**: date, scanned commit SHA, scope, and subagent model.
2. **Summary**: the top findings and overall code-health assessment.
3. **Findings table**: ID, location (`path:line`), category (duplication /
   merge / split / dead code / consistency), priority (P1–P3), description,
   suggested refactor, and risk.
4. **Recommended order**: which findings are worth doing first and why.
5. **No-code-change statement**: confirm that no code or tracked file was
   modified.

Reply to the maintainer with a concise Chinese summary and the report path.

## Forbidden actions and implementation boundary

- **Do not modify code**: no edits, commits, or pushes from refactor patrol,
  and no writes to tracked files in the main worktree. Only the untracked
  report file above may be created.
- **Do not merge or publish**: never merge or enable auto-merge, never push to
  `main`, never close Issues/PRs, and never perform releases, tag pushes, or
  signing. No GitHub writes are performed by this patrol.
- **Implementation of findings**: any finding needs explicit maintainer
  confirmation before implementation. Approved implementation follows the
  standard patrol flow: dedicated write worktree
  (`<git-common-dir>/agent-patrol/worktree` under `workspace-write.lock`),
  `cargo test` gate, English Conventional Commits, `agent/` branch +
  `[agent]` PR; never directly on `main`. Refactor patrol itself does not
  implement.
- **Rule files missing or unreadable**: report that and stop; do not act from
  memory.
