# Host Capability Patrol Runbook

Chinese version: [agent-host-capability-patrol.zh-CN.md](agent-host-capability-patrol.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [triggers and schedule](agent-patrol-schedule.md).

## Detection sources and events

- **Authoritative signal**: the SDK's wit package version — the
  `package openidea:plugin@<ver>` declaration in
  `sdk/rust/openidea-plugin/wit/plugin.wit` on `l0ng-ai/openidea` (the SDK
  and the host live in the same repository). The detector reads the file via
  the GitHub contents API (no clone) and also tracks the blob sha so wit
  surface edits within one version still count as change. **Whole wit
  directory tree watch** (added 2026-12-24): the detector fingerprints the
  `sdk/rust/openidea-plugin/wit/` directory listing (sha256 over sorted
  name+blob_sha lines), so ANY file added/removed/modified under the
  directory triggers `host_sdk_change` with `kind: "wit_tree"` — fixing the
  first miss: host PR #12449 added a standalone `editor-tab-title.wit` while
  the plugin.wit blob stayed unchanged, which the old single-file blob check
  could not see. Old state files (`host_sdk` bucket without a `wit_tree`
  key) migrate to the tree fingerprint silently on the first run; no
  backfilled events for the currently visible state. Secondary signal:
  stable (non-draft, non-prerelease, no `-dev-`) releases/tags of
  `l0ng-ai/openidea`.
- **State buckets** (`<git-common-dir>/agent-patrol/watch-state.json`):
  `host_sdk` (`wit` version/blob sha, `wit_tree` directory fingerprint +
  seen stable releases).
- **Events** (all carry `"scope": "host_sdk"` and
  `"repo": "l0ng-ai/openidea"`):
  - `host_sdk_change` with `kind: "wit_tree"` — the wit directory tree
    changed (`added`/`removed`/`modified` file lists, old/new fingerprints).
  - `host_sdk_change` with `kind: "wit_version"` — wit version or blob sha
    changed (`old_version` / `new_version`, `old_blob_sha` / `new_blob_sha`).
  - `host_release` with `kind: "stable_release"` — a new stable host
    release/tag (`tag`, `name`, `url`, `published_at`).
- A daily fallback scan also covers anything missed while the session was
  offline.

## Patrol actions on an event

1. Pull the actual change: compare the wit files / SDK code between the
   previous and new version or release tag (contents API diff, or the local
   host source checkout cited in [agent-host-patrol.md](agent-host-patrol.md))
   and audit what changed: new capabilities, removed capabilities, changed
   signatures, breaking changes.
2. Cross-check `docs/parity/gap-report.md` entries that are blocked on host
   capabilities.
3. Two outcomes:
   - **Clearly unblocked, or alignment needed**: dispatch an implementation
     subagent — dedicated write worktree (`<git-common-dir>/agent-patrol/
     worktree` under `workspace-write.lock`), implement, pass the
     `cargo test` gate, push a `[agent]`-prefixed **branch + PR** (never
     directly to `main`). Branch/PR rules follow AGENTS.md and
     [docs/agents/lead-dev-workflow.md](agents/lead-dev-workflow.md).
   - **Uncertain**: produce a Chinese report (impact, options, risk,
     recommendation) and ask the maintainer before any implementation.
4. Capability **breaking changes** follow the same runbook: audit impact on
   this plugin's manifest and runtime API usage, then either dispatch the
   alignment implementation (worktree + PR discipline) or report for a
   maintainer decision.

## Plugin alignment plan (mandatory when the host ships a new API surface)

When the host has implemented an API surface this plugin is waiting on
(e.g. host PR #12449 implementing the editor tab title provider — new
standalone wit file `editor-tab-title.wit`, API 1.26, closing host Issue
#12096, which both patrols missed), the patrol output **must** include a
"plugin alignment plan" section with a per-API verdict, one of:

- **(a) Implementable on the current SDK pin**: dispatch the alignment
  implementation immediately — dedicated write worktree
  (`workspace-write.lock`), `cargo test` gate, `[agent]` branch + PR (same
  flow as step 3 above).
- **(b) Needs an SDK pin upgrade** (higher wit version or new wit files —
  #12449 is this case): register it in the corresponding parity Issue with
  the **gate conditions**: a stable host release containing the API + this
  plugin's `Cargo.toml` SDK pin bumped to a stable rev containing the wit.
  Once the gates clear, an event (the `host_release` stable event or the
  SDK pin upgrade task) or a maintainer instruction triggers the
  implementation dispatch.
- **(c) Not applicable to this plugin**: record the reason for skipping
  (e.g. the host's 2026-12-22 reply scoped key/value presentation providers
  out).

First case: #12449 tab title provider (host main-line, API 1.26) → verdict
(b): wait for a stable host release carrying API 1.26 + this plugin's SDK
pin upgrade (currently wit 1.24.0), then align-implement the
`AmperEditorTabTitleProvider` row.

Pre-design notes for the two parity-blocked capability groups:
[Kotlin/Plugin PSI and UAST editing](parity/pre-design/psi-editing.md) (issue
#3) and [external-system sync and build-file link/unlink](parity/pre-design/external-sync.md)
(issue #4). Chinese twins: [psi-editing.zh-CN.md](parity/pre-design/psi-editing.zh-CN.md)
and [external-sync.zh-CN.md](parity/pre-design/external-sync.zh-CN.md).
These notes contain item-level dependency maps, design drafts and gate
conditions only; they do not unblock either issue.

## Authorization boundary

- **Allowed without confirmation**: reading, local analysis, the diff audit,
  and the Chinese report.
- **Allowed per this runbook's standing authorization**: implementation in a
  dedicated write worktree, `cargo test` verification, and a branch + PR
  with the `[agent]` prefix. Merging, releases, tag pushes, and closing
  Issues/PRs still require explicit maintainer confirmation. Never modify
  the main worktree, never push to `main`, never touch production data.
- The detector only signals change; it never judges semantics. All judgments
  cite file paths and version numbers as evidence.

## Reporting format (Chinese)

1. 事件：类型（`host_sdk_change` / `host_release`）、新旧 wit 版本或 tag、链接。
2. 变更审计：wit/SDK 实际 diff 摘要（新增/移除/破坏性变更，引用文件路径）。
3. 对 gap-report 中 blocked-on-capability 条目的影响（解阻 / 仍受阻 / 新增受阻）。
4. 已派发的实现（worktree、分支、PR 链接、`cargo test` 结果）或待维护者决策的选项。
