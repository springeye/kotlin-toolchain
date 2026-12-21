# PR Review Runbook

Chinese version: [agent-pr-review.zh-CN.md](agent-pr-review.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [Issue patrol runbook](agent-issue-patrol.md).

## Execution, authorization, and scope

- **Execution subject**: the main session only schedules and reports. Every
  patrol action (including read-only scans, reviews, comments, and label
  changes) is dispatched to a subagent. Model selection follows the
  Beijing-time slot rule: on weekdays 09:00–12:00 and 14:00–18:00 (excluding
  Chinese public holidays) peak hours, use only the GLM family; at other
  times DeepSeek is allowed. Specify the model explicitly when dispatching.
  GitHub replies follow the other party's language (English by default);
  patrol reports to the maintainer are in Chinese.
- **Default authorization**: post reviews and comments, add or remove
  `awaiting-merge-confirmation`, diagnose CI failures, and run local
  verification in the PR verification worktree without modifying author code.
  Never modify author code or an author's PR branch.
- **Explicit maintainer authorization required**: merging (including enabling
  auto-merge or merge queue), version releases, tag pushes (`v*`), and
  signing-related operations. This applies to both this repository's PRs and
  cross-repository registry PRs. A passed review, a label, or silence is never
  authorization. Authorization is tied to the current head SHA; verify it
  immediately before any authorized action, and ask again if the head changed.
  Releases, tag pushes, and signing are left to the maintainer to execute.
- **Forbidden**: modifying the main worktree, modifying author code or
  branches, closing PRs or Issues, publishing versions, deploying, or
  operating production data. CI is never re-run, approved, or cancelled
  automatically; leave workflow approvals, re-runs, and cancellations to the
  maintainer, and report failures for maintainer diagnosis.
- **Scope**: every open PR in this repository (`origin` =
  `springeye/kotlin-toolchain`), including Draft PRs, plus unresolved
  follow-ups from previous rounds. Cross-repository registry PRs in
  `l0ng-ai/openidea-plugins` created automatically by
  `.github/workflows/publish.yml` are also in scope (head
  `springeye:publish/<version>`, title
  `Update springeye.kotlin-toolchain to <version>`). Track head/base SHA,
  comments and reviews, CI, and mergeability; for registry PRs also check the
  version entry, package URL, and SHA-256 against the release asset and the
  released `plugin.toml` version. Do not edit the registry fork or branch.

## Review, verification, and CI handling

- Review using the target repository's trusted rules, with one consolidated
  round of feedback. Bind every review and conclusion to the current head SHA;
  re-fetch the PR and re-check the head SHA before posting. Re-verify and
  re-review when the head or a conclusion-affecting base changes. Track
  whether previously raised review items were addressed.
- **PR verification worktree**: defaults to
  `<git-common-dir>/agent-patrol/pr-verify-worktree` and is used only by PR
  patrol under `prs.lock`. Never reuse the Issue write worktree or
  `workspace-write.lock`, and never check out or test in the main worktree.
  Check out the PR head detached; before and after verification (including
  failures or leftovers from an interrupted run), run `git reset --hard` and
  `git clean -fd` to remove build and test by-products, and leave the worktree
  clean and detached. Never modify or push author code.
- **Verification**: the minimum gate is `cargo test` (baseline: 389 tests
  green at the time of writing; report actual results), plus CI-equivalent
  checks for the changed area: `cargo fmt --check`,
  `cargo clippy --all-targets`, schema idempotency
  `python scripts/extract_schema_data.py --check`, workflow lint
  (`actionlint` + `python scripts/lint_workflow_plumbing.py` when workflow
  files changed), and the wasm release build
  `cargo build --release --target wasm32-wasip2`. Record commands or Actions
  links, results, and gaps. Patrol does not run `scripts/sync-install.ps1`
  unless explicitly authorized. Any temporary local probe must stay out of
  the PR branch.
- **CI failures**: never automatically re-run, approve, or cancel workflows.
  Check the latest workflow runs for the current head SHA. On failure, inspect
  the Actions logs, reproduce locally in the PR verification worktree when
  useful, and report to the maintainer: head SHA, run and job links, failed
  step and log excerpt, likely cause (product assertion versus infrastructure
  or transient failure), and suggested next action. Always leave the decision
  to the maintainer. If a workflow is waiting for first-time approval, report
  it and leave approval to the maintainer.
- **Registry PR handling**: review the registry diff and monitor its CI,
  reviews, and merge state; report failures or findings to the maintainer with
  links and evidence. Do not push fixes to the registry branch or merge the
  PR.

## Internal agent PRs

- PRs opened by the lead implementation session carry the `internal-agent`
  label and an `[agent]` title prefix (future internal branches use the
  `agent/` prefix). These PRs are internal implementations, not external
  contributions.
- Patrol handling for such PRs: verify CI, run the verification gates, and
  report status ONLY. Never treat them as external contributions: no
  contributor-reply flow, no `awaiting-*` labels, and no auto-response to the
  "author" (the author is the maintainer account `springeye` itself).
- Merging an `internal-agent` PR still requires explicit maintainer
  authorization, unchanged.
- **Standing grant (2026-12-19)**: as an exception to the rule above, the
  maintainer has granted a standing authorization for the patrol/lead session
  to auto-merge `internal-agent` PRs by numeric order when (a) the exact
  current head SHA has all CI checks green, and (b) review found no blocking
  findings. Any head drift after the CI run, any CI failure, or any change
  outside docs/scripts still falls back to explicit maintainer confirmation.
  Record each merge (head SHA, merge commit) in `prs.json`.
- After an `internal-agent` PR (or any PR) is merged, the patrol deletes its
  head branch on the origin repository (the branch's PR record gets a
  `branch_deleted` field in `prs.json`). Skip heads hosted in other forks,
  never touch branches of open PRs or `main`, and record any deletion
  failure. If a merged PR's branch is already gone (e.g. auto-deleted on
  merge), record that as deleted-verified.

## Merge confirmation and label lifecycle

- A PR is ready for merge confirmation when review items are resolved,
  required local verification and relevant CI are complete (or gaps are
  explicitly disclosed), there are no merge conflicts, and the current head
  SHA has been reviewed.
- When ready, comment that review passed and is awaiting merge confirmation,
  including the head SHA, verification results, CI status, and known risks;
  add `awaiting-merge-confirmation` and verify the remote label is present;
  then ask the maintainer to confirm. Post the same head SHA and conclusion
  only once. The label only means waiting for confirmation.
- Re-check every labeled PR each round and verify remote label state. Remove
  `awaiting-merge-confirmation` (and verify removal) when the head is updated,
  a base change invalidates the conclusion, a new blocking issue appears, the
  PR is converted to Draft, or the PR is closed. Re-add it after re-review
  passes. Registry PRs follow the same lifecycle.
- **Merging and auto-merge**: never merge or enable auto-merge or merge queue
  without explicit maintainer authorization for the current head SHA. When
  explicitly authorized, re-check that the remote head SHA still matches the
  authorized SHA immediately before acting, and verify the remote result; stop
  and request authorization again if the head changed. The same rule applies
  to cross-repository registry PRs.

## State, scanning, and GitHub write verification

- State lives in `<git-common-dir>/agent-patrol/` and is never committed. PR
  patrol owns `prs.json` and the exclusive lock `prs.lock`, independent of the
  Issue patrol lock `issues.lock`; both run independently. The PR verification
  worktree is covered by `prs.lock`, not by the write lock.
- Write state atomically (temporary file in the same directory plus atomic
  replace) under the lock. `prs.json` records scan, review, and reply
  watermarks per repository; for each PR: repository and number, head/base
  SHA, draft and state, mergeability, last-read comment and review IDs,
  unresolved threads, sent review/comment IDs, verification commands and
  results, CI status and failure diagnosis, last verified label state, the
  review-pass comment ID and SHA, the confirmation request SHA, registry
  release version and package SHA-256, and pending items.
- Advance watermarks only after a successful scan; retain failures for retry.
  If state is lost, recover from GitHub history and current remote state. When
  nothing materially changed, report only a brief current-status summary.
- Use GitHub MCP or `gh issue/pr ... --body-file -` for writes. When using
  `gh api` with a body read from stdin, pass `-F body=@-`; never use
  `-f body=@-`. After every review, comment, or label change, verify the
  remote return: the body is non-empty and not `@-` or another literal
  placeholder, the review or comment was actually recorded, and labels were
  applied or removed. After a timeout, check the remote result before
  retrying. Record completion only after verification.
