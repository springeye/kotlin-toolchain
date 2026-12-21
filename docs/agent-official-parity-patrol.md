# Official Plugin Parity Patrol Runbook

Chinese version: [agent-official-parity-patrol.zh-CN.md](agent-official-parity-patrol.zh-CN.md)

Common rules: [AGENTS.md](../AGENTS.md) (AI patrol section and shared patrol
conventions) and the [triggers and schedule](agent-patrol-schedule.md).

## Detection sources and events

- **Watched paths**: the official JetBrains IDE plugin source lives on
  `JetBrains/kotlin-toolchain` under `sources/frontend`,
  `sources/frontend-api`, `sources/core-intellij`,
  `sources/amper-project-wizard`, and `sources/amper-project-templates`.
  The detector polls the commits API with one `path` parameter per
  directory (one request; GitHub matches the union) and tracks the latest
  commit sha across these paths.
- **State bucket**: `official_plugin` in
  `<git-common-dir>/agent-patrol/watch-state.json`.
- **Event**: `official_plugin_change` (with `"scope": "official_plugin"`,
  `"repo": "JetBrains/kotlin-toolchain"`, `kind: "source_commit"`, carrying
  `old_sha` / `new_sha`, a commit message preview, author, date, and URL).
  A daily fallback scan also covers anything missed while the session was
  offline.
- **Relation to the upstream CLI release patrol**: `upstream_release`
  (stable CLI releases) and `official_plugin_change` are two independent
  signal lines on the same repository. They do not duplicate each other and
  each triggers on its own.

## Coordination rule with the upstream CLI release patrol

When `official_plugin_change` and `upstream_release` fire at the same time
or in quick succession (within one patrol session), **merge them into one
diff audit and one report covering both signals**. Do not dispatch two
separate audits or implementations for the same window; the merged report
must state which findings come from the CLI release and which from the
official plugin sources.

## Patrol actions on an event

1. Pull the commit range since the previously seen sha (commits API filtered
   by the source paths above) and audit the functional surface diff: new /
   changed / removed completion data, templates, wizard flow, IDE
   integration points.
2. Compare against the existing conclusions in [docs/parity/](parity/) (in
   particular [gap-report.md](parity/gap-report.md)) and the
   `_ref_official-plugin` decompiled-baseline comparison flow described in
   the parity docs and AGENTS.md.
3. Implement 1:1 alignment under the same discipline as every patrol
   implementation: dedicated write worktree
   (`<git-common-dir>/agent-patrol/worktree` under `workspace-write.lock`),
   `cargo test` gate, `[agent]`-prefixed **branch + PR**, never directly on
   `main`. The comparison test `templates_match_official_sources` requires
   the `_ref_official-plugin/decompiled/amper/fileTemplates/internal/`
   checkout; when it is missing locally, state that in the report instead of
   guessing.
4. Features that **cannot be implemented because of missing host
   capabilities**: open a GitHub Issue on this repository
   (`springeye/kotlin-toolchain`) recording the follow-up, referencing the
   relevant gap-report entry. Language follows repository convention
   (English for docs/commits; the Issue may be English or Chinese — English
   preferred for consistency with the docs rule). Do not open Issues on the
   upstream JetBrains repository.
5. Anything ambiguous or risky goes into the Chinese report for a maintainer
   decision instead of an implementation dispatch.

## Authorization boundary

- **Allowed without confirmation**: reading, local analysis, the diff audit,
  the Chinese report, and the follow-up GitHub Issue on this repository
  described above.
- **Allowed per standing authorization**: implementation in a dedicated
  write worktree, `cargo test` verification, `[agent]` branch + PR.
  Merging, releases, tag pushes, closing Issues/PRs, and anything on the
  upstream JetBrains repository require explicit maintainer confirmation.
  Never modify the main worktree, never push to `main`, never touch
  production data.

## Reporting format (Chinese)

1. 事件：`official_plugin_change`，新旧 sha、提交信息预览、链接；如与
   `upstream_release` 合并审计，注明两个信号的覆盖范围。
2. 功能面 diff 审计摘要（新增/变化/移除，对照 parity 结论与 gap-report 条目）。
3. 已派发的对齐实现（worktree、分支、PR 链接、`cargo test` 结果）；因宿主
   能力无法实现的功能及已开的跟进 Issue 链接。
4. 待维护者决策的选项与风险。
