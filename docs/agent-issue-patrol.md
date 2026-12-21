# Issue Patrol Runbook

Chinese version: [agent-issue-patrol.zh-CN.md](agent-issue-patrol.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [PR review runbook](agent-pr-review.md).

## Execution, authorization, and scope

- **Execution subject**: the main session only schedules and reports. Every
  patrol action (including read-only scans, diagnosis, comments, and label
  changes) is dispatched to a subagent. Model selection follows the
  Beijing-time slot rule: on weekdays 09:00–12:00 and 14:00–18:00 (excluding
  Chinese public holidays) peak hours, use only the GLM family; at other
  times DeepSeek is allowed. Specify the model explicitly when dispatching.
  GitHub replies follow the other party's language (English by default);
  patrol reports to the maintainer are in Chinese.
- **Default authorization**: comment on Issues, maintain the patrol labels
  below, diagnose, and propose plans; for low-risk defects and implementations
  approved with `awaiting-implementation`, edit code in the dedicated write
  worktree, push a branch, and open a PR. A pushed branch plus PR is the only
  way patrol changes code; never push directly to `main`.
- **Explicit maintainer authorization required**: merging (including enabling
  auto-merge or merge queue), version releases, tag pushes (`v*`), and
  signing-related operations. The patrol never treats review completion,
  labels, or silence as authorization; releases, tag pushes, and signing are
  left to the maintainer to execute.
- **Forbidden**: modifying the main worktree, closing Issues or PRs,
  publishing versions, deploying, or operating production data. Do not use
  closing keywords such as `Closes #<n>` in patrol commits or PRs; use
  `Refs #<n>` and leave closing to the maintainer.
- **Scope**: Issues in this repository (`origin` = `springeye/kotlin-toolchain`).
  On the first run scan Issues updated in the last 24 hours; afterwards scan
  incrementally and re-examine unresolved follow-ups. Every round also lists
  all open Issues carrying `awaiting-implementation` or
  `awaiting-plan-confirmation`, and advances any that has an executable next
  step.
- **Hand-off to PR patrol**: if an open PR already covers an Issue (or all of
  its requested work), do not duplicate it; link the PR, record it in state,
  and leave PR tracking to [PR review](agent-pr-review.md). When an Issue with
  a patrol label is fully covered by open PRs, remove the patrol label with an
  explanation (and verify the remote label change); follow any remaining parts.

## Triage, labels, and gates

- Triage new or updated Issues using read-only inspection. Anything that
  requires a checkout, build, or test uses the write worktree under its lock.
- **Low-risk defects**: confirmed, localized, small, reversible, and
  verifiable with `cargo test`. Fix them in the same round through a branch PR
  without waiting for a gate label. If risk is uncertain, treat the change as
  high-risk and propose a plan instead.
- **High-risk defects and blocked feature plans**: high-risk changes include
  the release, signing, tag, or registry workflow (for example
  `.github/workflows/publish.yml`), secrets and signing, SDK/API compatibility
  or the `Cargo.toml` pin, schema or generator pipelines, broad behavior
  changes, security-sensitive changes, or changes that `cargo test` cannot
  adequately verify. Post the diagnosis, proposed plan, risks, and open
  questions, add `awaiting-plan-confirmation`, and wait. Remove the label after
  the maintainer confirms, defers, or rejects the plan. If automatic
  implementation is also authorized, the maintainer applies
  `awaiting-implementation` (see below).
- **Feature suggestions**: investigate and comment a concrete proposal, scope,
  and risks; do not implement automatically. Normal feature suggestions do not
  receive `awaiting-plan-confirmation`; only feature proposals blocked by
  unresolved high-risk design decisions get it. Once the maintainer applies
  `awaiting-implementation`, add the Issue to the automatic implementation
  queue.
- **`awaiting-implementation`**: indicates the maintainer approved automatic
  implementation. Implementation means a branch plus PR as described above,
  not a direct push. If an open PR already covers all the work, comment with
  the link and remove the label.
- **Blocked rollback**: while implementing an `awaiting-implementation` Issue,
  if information is insufficient, the plan is unresolved, a high-risk change
  is unconfirmed, or verification cannot be completed, stop writing code,
  restore the worktree to a clean state, comment the blocker and proposed
  plan, remove `awaiting-implementation`, and add
  `awaiting-plan-confirmation`. If both labels are present and the blocker is
  confirmed or resolved, remove `awaiting-plan-confirmation` first, then
  proceed. If blocked only by lock contention, a read-only worktree, or a
  transient environment issue, keep the label and record the reason. If the
  maintainer re-applies `awaiting-implementation` while the blocker is still
  unresolved, apply the same rollback.
- **Queue processing**: when multiple Issues carry `awaiting-implementation`,
  advance them sequentially in the same round, each in its own branch and PR,
  until the queue is empty or the context or time budget is nearly exhausted.
  Leave the remaining labels in place and report where processing stopped.

## Write worktree and branch PR workflow

- **Record ownership before editing**: before changing code, record in
  `issues.json` the Issue number, baseline `origin/main` SHA, planned branch
  and files, lock owner, and phase, so an interrupted run can be recognized
  and resumed.
- **Worktree**: the write worktree defaults to
  `<git-common-dir>/agent-patrol/worktree` (`.git/agent-patrol/worktree` in
  the primary checkout), guarded by `workspace-write.lock` in the state
  directory. Never use the main worktree or the PR verification worktree.
  Fetch and start from `origin/main` on a fresh branch (for example
  `agent/issue-<number>-<short-slug>`); do not commit to `main`. Clean prior
  build/test leftovers before use, and reset and clean the worktree after
  completion, blocking, or failure so it ends clean. If the worktree contains
  unattributed changes, the lock cannot be acquired, or a branch or push
  conflict cannot be resolved cleanly, fall back to read-only diagnosis and
  report the reason.
- **Commits and verification**: use English Conventional Commits headers
  (`fix:`, `feat:`, `docs:`, etc.). The minimum verification gate is
  `cargo test` (baseline: 389 tests green at the time of writing; report the
  actual result), plus applicable CI checks for the changed files:
  `cargo fmt --check`, `cargo clippy --all-targets`, schema idempotency
  `python scripts/extract_schema_data.py --check`, workflow lint
  (`actionlint` + `python scripts/lint_workflow_plumbing.py` when workflow
  files changed), and the wasm release build
  `cargo build --release --target wasm32-wasip2`. `dist/plugin.wasm` is
  installed locally via `scripts/sync-install.ps1`; patrol does not run that
  install sync unless explicitly authorized. Include `Refs #<n>` in the commit
  message and PR body (avoid closing keywords).
- **Publish the branch PR**: push only the new branch to `origin`
  (`springeye/kotlin-toolchain`) and open a PR against `main` via GitHub MCP
  or `gh`. Include a summary, changed files, `Refs #<n>`, verification
  commands and results, and risks or gaps. Verify the remote returned PR URL
  and head branch and that the body is non-empty and not a literal placeholder;
  then record the PR ID and head SHA.
- **Post-implementation**: comment on the Issue with the PR link, summary, and
  verification results, noting that maintainer review and merge remain;
  remove `awaiting-implementation` if present (and verify the remote label
  change); leave the Issue open. PR patrol takes over. Record everything in
  state. On interruption or timeout, record incomplete pushes, label changes,
  and replies; verify the worktree and remote before continuing next round.

## State, scanning, and GitHub write verification

- State lives in `<git-common-dir>/agent-patrol/` and is never committed.
  Issue patrol owns `issues.json` and the exclusive lock `issues.lock`; PR
  patrol uses its own `prs.lock` and `prs.json` (independent locks). The write
  worktree additionally requires `workspace-write.lock` while held.
- Write state atomically (temporary file in the same directory plus atomic
  replace) under the lock. `issues.json` records the scan watermark, write
  worktree ownership and unfinished progress, each Issue's last-read updated
  time and comment IDs, label state (last verified), classification and risk,
  linked PRs, branch/commit/PR IDs, verification results, sent comment IDs,
  and pending items or retries.
- Advance the scan watermark only after a successful full scan; keep failed
  items pending for retry. After a write timeout, check the remote result
  before retrying to avoid duplicates. If state is lost, recover from GitHub
  history and current remote state. When nothing materially changed, report
  only a brief current-status summary.
- Use GitHub MCP or `gh issue/pr ... --body-file -` for writes. When using
  `gh api` with a body read from stdin, pass `-F body=@-`; never use
  `-f body=@-`. After every comment, PR, or label change, verify the remote
  return: the body is non-empty and not `@-` or another literal placeholder,
  labels were actually applied or removed, and the PR exists on the expected
  branch and head. Record completion only after verification; if verification
  fails, report or retry instead of claiming success.
