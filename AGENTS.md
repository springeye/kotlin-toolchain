# openidea-kotlin-toolchain

OpenIDEA plugin for the Kotlin Toolchain (Rust→wasm, SDK: openidea-plugin). Goal: replicate the config-file editing experience of the official JetBrains IDEA plugin (org.jetbrains.kotlin-toolchain).

## Key Facts

- Always read project files via `Project::read_file` (`host::project_of(&doc.path)`). The SDK's `host::fs::read_file` is only for files outside the project and silently returns empty inside it.
- The host enforces a 500ms hard timeout per plugin call and kills the plugin process on overrun. Each `Project::read_file` is one IPC round-trip: chained-evaluation logic must memoize intermediate results.
- `//path` relative references resolve against the **project root containing project.yaml** (`src/lib.rs::project_yaml_root_of`). A root that stops at a module directory owning its own module.yaml breaks all template chains.
- The dogfood instance loads the plugin from this workspace via `%APPDATA%/ai.l0ng.openidea/plugins/links.json`; installed copies are deduplicated away. When syncing wasm, overwrite **both** `plugins/springeye.kotlin-toolchain/dist/plugin.wasm` copies; `.cache/components/*.cwasm` recompiles automatically by hash. For runtime issues, read host logs `%LOCALAPPDATA%/ai.l0ng.openidea/logs/openidea.<date>.log`: plugin `eprintln!` stderr appears with the `ide_plugin::runtime: stderr:` prefix.
- Completion data stays hardcoded in `src/completion.rs` (source of truth + upgrade flow in [docs/module-yaml-schema.md](docs/module-yaml-schema.md)); `libs.versions.toml` word list comes from `completion::declared_toml_library_keys` (inline and `[libraries.name]` sections).
- Display-level token pollution can corrupt any single text read. Final verdicts always require byte-level comparison (`od -c`/`xxd`), never a single text display. `edit`/`write` can also persist the pollution to disk (not only a display artifact); when high-risk words are involved, rewrite the whole file with python in one pass and verify by compile or byte-level comparison - verification is never skipped.
- Official JetBrains plugin (marketplace 263.9005.22): no pre-generated JSON Schema, no yaml-language-server; ships a 19.6MB frontend model jar, `AmperSchemaCompletionProvider` dereferences types along the cursor path. The `jsonSchemaString` generator is not open source nor shipped with the CLI; CLI `kotlin run` only runs the project app. `kt-new-module` skeleton = byte-for-byte copy of the official plugin's `fileTemplates/internal/` 7 `.ft` files (static, no trailing newline) — distinct from the CLI `--from-template` surface; comparison test `templates_match_official_sources` reads `_ref_official-plugin/decompiled/amper/fileTemplates/internal/` (not committed; skipped in CI when missing).

## Wrapper Bootstrap Model (`src/wrapper.rs`)

- The CLI writes `kotlin.bat` (CRLF) + `kotlin` (LF) bootstrap scripts at project root with an embedded pin (version + sha256); first run downloads dist to `%LOCALAPPDATA%\JetBrains\Kotlin\cli`.
- Host pin exact-match constraint: the host run detector only accepts a dynamic run/test configuration whose `program` string exactly equals a pinned `Capability::Process` string; unmatched dynamic configs are silently dropped. The manifest declares only static process caps (`process:kotlin`), runtime APIs only check existing pins, and `activate` cannot present UI, so pinboot-style auto-approval of the wrapper path is impossible. Run/test configs therefore always export bare `kotlin` (matching `process:kotlin`), never the wrapper absolute path. Wrapper detection remains for the version pin (completion gates), missing/outdated wrapper diagnostics, and the add-wrapper quick fix. Optional: a user can explicitly choose a project-scoped `process:kotlin` executable = project wrapper in Settings → Plugins; the host project pin then resolves bare `kotlin` to it.
- Version reading prefers the wrapper pin (zero spawn, `completion::cli_version_for`); cache probing only as fallback. Diagnostics flag missing wrapper on module.yaml/project.yaml ("Kotlin Toolchain is not configured") plus cli-version-older/newer hints (baseline 0.15, cache-probed only, zero spawn in diagnostics).
- "Add Kotlin wrapper scripts" file action creates files only when missing — never overwrites (SDK `Create` fails wholesale on existing files).
- Known dual-channel deviation (documented, not a bug): both the command channel (host::run_command → build/test/problems) and dynamic run-config `program` use bare/approved `kotlin` (host PATH or the host project pin; never the wrapper absolute path). Unix +x for quick-fix-created `sh` requires manual chmod (SDK `Create` has no mode param).
- Stable wrapper SHA pins come from the **Maven dist channel** (`cache-redirector…/kotlin-cli-<ver>-dist.tgz.sha256`), never GitHub raw (tag repo pins are the dev line). Template bodies must be based on CLI template-flow output (preserving UTF-8 chars like em-dash — installed-channel copies may have them transcoded to `?`). Plugin-side templates (`src/wrapper/kotlin.bat` / `kotlin.sh`, line endings pinned by .gitattributes) and the generator TOML wrapper macros are single-sourced.

## Design Red Lines

- All designs must follow real Kotlin Toolchain behavior: measured CLI output (`kotlin <cmd> --help` / live runs), official docs, official JetBrains plugin. Judging authority belongs to the CLI; the plugin must not invent filtering/inference rules. Verify uncertain semantics with local CLI tests, not memory.
- Run-config gating (reversed ruling): CLI acceptance ≠ IDE entry point. Library modules (`kmp/lib`, `jvm/lib`, any `<x>/lib`) cannot run and must not appear in run configs (test configs keep them), matching the official plugin producer's library-module exclusion.

## Project Wizard Generator

- `generators/kotlin-toolchain.toml` is generated by `scripts/generate_generator_toml.py`; fact sources = JetBrains/kotlin-toolchain release tag template checkout + local CLI test matrix. On CLI baseline upgrade: rerun the matrix → update script version comments and wrapper pins → regenerate → diff expanded output against measured artifacts. Templates are expected to be byte-identical across CLI upgrades; only wrapper version/SHA pins should differ.
- ide-scaffold engine hard facts (`crates/ide-scaffold`): `when` has no cross-field OR; empty rendered path fails `is_safe_rel_path` (cannot mean "file exists"); unknown fields render empty; files entries have no binary/eol fields — `kotlin.bat` CRLF must be carried via multiline basic string + `\r` escapes (cmd breaks on LF); `executable = true` chmods +x. Body files are LF (acceptable deviation).
- Placeholder mapping (content_of): `{{PROJECT_ID}}`→`{{package}}`, `{{PROJECT_NAME}}`→`{{name}}`, fixed names direct, `{{APP_MODULE_DIR}}`→`{{#if p-server}}app/{{/if}}`, `{{PROJECT_ROOT_FROM_APP_MODULE}}`→server-conditional `../..` / `..`. CLI artifacts take app/title names from the directory name, not project id. Wizard labels/hints must be verbatim from the CLI interactive flow; project id validation pattern `^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*)+$`.

## Build & Verify

- `cargo test` (411 tests green). After building, sync wasm via `scripts/sync-install.ps1`; before dogfood verification, confirm the host process StartTime is newer than the wasm build time. CLI version upgrade alignment follows [docs/cli-upgrade-runbook.md](docs/cli-upgrade-runbook.md).
- `kotlin build` first-time dependency downloads ignore `HTTP_PROXY`/`HTTPS_PROXY` (silent hang). Inject JVM args instead: `$env:JAVA_TOOL_OPTIONS = "-Dhttp.proxyHost=127.0.0.1 -Dhttp.proxyPort=7897 -Dhttps.proxyHost=127.0.0.1 -Dhttps.proxyPort=7897"`.

## Release Process

- Official registry = github.com/l0ng-ai/openidea-plugins: `publishers/<publisher>.toml` (name/owners/Ed25519 keys) + `plugins/<id>.toml` (repository + `[[versions]]` version/package URL/sha256). Package `<id>-<ver>.oiplugin` = signed zip attached to this repo's GitHub release.
- Release: bump `plugin.toml` version → push tag `v*` → `.github/workflows/publish.yml` automates everything (build/sign/pack/check/release upload/registry `[[versions]]` append/auto PR). The registry PR is merged by the registry maintainer (l0ng-ai) — never by us; Marketplace surfaces within ~1 hour after that merge.
- SDK pin: Cargo.toml pins SDK rev `99fed337097be4a73edf4b25b7280c8b8c3fc14c` (v0.1.64 stable, wit `openidea:plugin@1.27.0`), engines ^1.27 (required by the 1.27-only `set-editor-notice` calls in `src/notices.rs`; host l0ng-ai/openidea#13975). Wizard integration uses the 1.24 extension point `[[contributes.projectGenerators]]`, zero new capabilities.
- Local pack/check gotcha (updated 2026-12-30, replaces the old WSL workaround): new manifest sections and events need a local CLI whose API level matches the declared level; upgrade the local Windows CLI together with the host (`cargo install --git https://github.com/l0ng-ai/openidea --tag v0.1.64 ide-host` - the `openidea-plugin.exe` binary comes from the `ide-host` package); openidea-plugin build/check then validates API-1.26 events and the [contributes.settings] section. When `plugin.toml` starts referencing a new manifest file (e.g. `settings.schema.json` under [contributes.settings]), `scripts/sync-install.ps1` must copy it too (it already parses schema keys inside the [contributes.settings] section).
- Secrets: Actions secret `SPRINGEYE_SIGNING_KEY` (signing private key) + `SPRINGEYE_GH_TOKEN` (cross-repo PR PAT). Key commands: `openidea-plugin keygen` / `pack` (packs directly from repo root per plugin.toml) / `check`. plugin.toml's required capabilities include `vcs.read` (the host requires it for the `commitChecks` declaration; added in 0.1.11) alongside `project.read`, `project.write`, `project.structure`, `process:kotlin`, `events` and `storage`; optional capabilities are `build.read`, `code.semantics`, `process:powershell`, `net:api.klibs.io`, `net:cache-redirector.jetbrains.com` and its 307 redirect target `net:artifacts-caching-proxy.aws.intellij.net`; keep README claims aligned with actual declared capabilities.

## Commits & Docs

- Commit messages: English with Conventional Commits prefixes (`feat:`/`fix:`/`docs:`/`ci:`/`chore:`/`refactor:`/`test:`/`perf:`). Multi-line messages go in a UTF-8 file with `git commit -F <file>`, never long `-m`. Run `git status` immediately after every commit.
- Human-facing docs (README, docs/, GLOSSARY) are bilingual: unsuffixed English master + `.zh-CN.md` Chinese twin (AGENTS.md and AI-session-internal files exempt). After every task, check whether the change makes docs diverge from reality; if so, update them (bilingual rule), otherwise state "docs need no update" in the completion report.
- CHANGELOG.md (+ `.zh-CN.md` twin) is written FOR HUMANS: plain, understandable language describing what users can now do — not internal class names or implementation detail (identifiers only as a secondary mention in parentheses), grouped by Added/Fixed/Improved with clean formatting (bold short title + at most 1–2 plain sentences per bullet). Applies to the English master and the Chinese twin alike. Keep entries concise: each bullet states what the user gets plus any key constraint (permission change, confirmation/blocking behaviour); one bullet = one user-perceivable result. Banned: implementation detail (cache TTL, dedup/retry counts, timeouts, internal mechanisms), per-component UI micro-behaviour enumerations, and boilerplate repeated across a release (e.g. "This is a feature added by this plugin" — if it really matters, say it once in passing). `plugin.toml`'s `change-notes` is a fixed pointer, not per-release text: one bilingual sentence plus clickable links to `CHANGELOG.md` / `CHANGELOG.zh-CN.md` on GitHub `main` and the host-requirement line; do not rewrite it each release — the host renders it as Markdown and opens the links externally, so it always shows live content. Each release's notes go only into CHANGELOG.md / CHANGELOG.zh-CN.md. Self-check: a draft bullet longer than two sentences must be cut or split. Why: on 2026-12-26 the maintainer flagged the v0.1.8–v0.1.11 entries for ballooning into 150–300 word paragraphs and had them retroactively trimmed. Industry jargon / buzzword metaphors are banned in both languages (e.g. Chinese 对齐/闭环/赋能/落地/打通/抓手/收口/拉通/颗粒度 and English equivalents like align/close the loop/empower/last mile). Well-defined technical terms (YAML, CLI, wasm, quick fix, diagnostic, catalog, inlay hint, ...) stay allowed. Litmus test: a normal user unfamiliar with tech-industry slang must understand every sentence.

## Agent Patrol

- Scope: Issue patrol + PR review tracking + weekly report-only refactor patrol. Details: [Issue patrol](docs/agent-issue-patrol.md), [PR review](docs/agent-pr-review.md), [refactor patrol](docs/agent-refactor-patrol.md), [triggers & schedule](docs/agent-patrol-schedule.md). If a rule file is missing or unreadable, report only — never execute from memory.
- Authorization: may comment, label, diagnose, propose. Implementations go in a dedicated write worktree, pushed as a **branch** + PR, never directly to `main`. Merges (incl. auto-merge/merge queue), releases, tag pushes, and signing require explicit maintainer authorization. Never touch the main workspace, close Issues/PRs, deploy, or touch production data. CI is never auto-rerun/approved/cancelled; failures are reported to the maintainer.
- Labels: `awaiting-implementation` = maintainer-approved auto-implementation (Issue); `awaiting-plan-confirmation` = blocked on maintainer for high-risk fix/feature plans (Issue); `awaiting-merge-confirmation` = review passed, awaiting merge confirmation (PR). Feature suggestions get proposals only until labeled.
- State lives under `$(git rev-parse --git-common-dir)/agent-patrol/` (`issues.json` / `prs.json` / `refactor.json`, untracked), atomic writes under locks. Separate locks: `issues.lock` / `prs.lock` / `refactor.lock`; write worktree `<git-common-dir>/agent-patrol/worktree` (`workspace-write.lock`), PR verify worktree `<git-common-dir>/agent-patrol/pr-verify-worktree` (under `prs.lock`). Write worktrees branch off `origin/main`; verify worktrees clean up before/after. Refactor patrol is report-only: it writes only the untracked report under `.superpowers/sdd/refactor-patrol/`; implementing findings still requires maintainer confirmation and goes through the write worktree + `[agent]` branch/PR flow.
- Repo facts: `origin` is fork `springeye/kotlin-toolchain`; registry auto-PRs are created by `.github/workflows/publish.yml` on `v*` tags (secret `SPRINGEYE_GH_TOKEN`). PR patrol covers all open PRs (incl. Drafts) + registry auto-PRs; verification baseline is `cargo test`; `scripts/sync-install.ps1` is not run by default. Patrol commits use English Conventional Commits and `Refs #<n>` (avoid auto-close keywords). Scan/write discipline: advance watermarks only on successful scans; recover lost state from GitHub history; verify remote results after writes (non-empty body, labels/PR actually applied). No substantive change → brief note only.
- Execution: all patrol actions (including read-only scans) run in subagents; the lead session only schedules and reports. Subagent model rule: Beijing-time weekdays 9–12/14–18 (excl. CN holidays) peak hours are GLM-only; other times allow DeepSeek; specify the model explicitly. GitHub replies follow the counterpart's language (default English); patrol reports are in Chinese.
- Internal agent PRs: PRs opened by the lead implementation session carry the `internal-agent` label and an `[agent]` title prefix (future internal branches use `agent/`). Patrol verifies CI + runs verification gates and reports status only; never treat them as external contributions (no contributor-reply flow, no `awaiting-*` labels, no auto-reply to the author — author is the maintainer account `springeye`). Merging still requires explicit maintainer authorization.
- Trigger: a background event watcher wakes patrol on new Issues/comments/PR state changes/CI failures; automation runs one daily full-scan fallback; refactor patrol runs once weekly via automation (report-only). Thin-entry prompt template: [docs/agent-patrol-schedule.md](docs/agent-patrol-schedule.md). Thin entry: project skill `.agents/skills/kt-patrol/SKILL.md` (patrol). Optional: create a local `.claude/skills` junction to `.agents/skills` for tool-specific discovery — git does not track junctions.
- Host capability patrol: wakes on host SDK capability change (wit package version/blob sha or any change in the wit directory tree) or a new stable l0ng-ai/openidea release; runbook [docs/agent-host-capability-patrol.md](docs/agent-host-capability-patrol.md). Capability patrol detects host-implemented plugin APIs → produces a plugin alignment plan (implement now via an [agent] PR if the current SDK pin suffices; otherwise register gate conditions — stable host release + SDK pin bump — in the parity issue and implement once the gates clear); e.g. l0ng-ai/openidea#12449 editor tab titles (API 1.26).
- Official plugin parity patrol: wakes on a new commit touching the official JetBrains plugin source dirs on JetBrains/kotlin-toolchain; runbook [docs/agent-official-parity-patrol.md](docs/agent-official-parity-patrol.md).

## Lead Implementation

- The lead implementation session (the other half of the collaboration, alongside the patrol above) dispatches all code changes to subagents, runs the verification gates, and maintains `[agent]`/`internal-agent` PRs; it may auto-merge `internal-agent` PRs (CI green, numeric order) per maintainer standing grant of 2026-12-19. Full workflow: [docs/agents/lead-dev-workflow.md](docs/agents/lead-dev-workflow.md). Event monitoring: [scripts/watch-prs-issues.ps1](scripts/watch-prs-issues.ps1).
- Thin entry: project skill `.agents/skills/kt-dev/SKILL.md` auto-triggers on 推进开发/继续批次.

## MCP Tool Development

- Registry review history for project-scoped data: #1187 (v0.1.14, results
  keyed per project) and #1202 (v0.1.15, the per-project `outdated` bucket
  copied the global cache and leaked project A's entries into project B
  after B's first successful scan).
- Project-scoped MCP data must be built from the calling project's own
  references (including relevant cache hits), never by copying a shared or
  global cache wholesale into a per-project view. Regression tests must
  exercise the real scan/write/read path across two projects, not just a
  preloaded bucket read.
- Every MCP-related review finding or pitfall (including the ones above)
  must be recorded in this section so future MCP features do not repeat the
  same mistake (maintainer request, 2026-12-29).

- Registry reviews are static and adversarial: the registry maintainer audits
  each `[[contributes.mcpTools]]` declaration against actual CLI behavior
  (#1128 rejected `task` because publish tasks could be selected; #1145
  rejected the blacklist because `:app:runJvm` still passed; #1147 approved
  after the measured build/test allowlist). Never let a tool do more than its
  static `description` promises.
- The host confirmation dialog shows only the tool's static manifest
  `description` (`call.confirm(&metadata.description, None)`); plugin MCP
  handlers cannot open a dynamic per-call confirmation. Execution tools must
  validate/reject unsafe parameters before starting the CLI. The `task`
  allowlist (`compile*`/`test*`/`jar*`/`classes*`/`resolveDependencies*`/
  `sourcesJar*`/`javadocJar*`/`provide*`/`install*`) may only change with
  `kotlin show tasks` measurement evidence plus regression tests covering the
  rejected names alone and in mixed lists.
- Prefer read-only tools (`readOnly = true`, `destructive = false`: no
  confirmation, callable in Restricted Mode). Any tool that executes commands
  or writes must be `readOnly = false, destructive = true` (hidden in
  Restricted Mode, host confirmation on every call, requires a trusted
  project).
- MCP clients get no extra permissions: tools run in the plugin's actor with
  its own grants and a 5 s command budget raised to 60 s by `host::begin_task`
  (50 ms cancellation grace); results are capped at 4 MiB. Tool names match
  `[a-z0-9_]{1,40}` and `springeye_kotlin_toolchain__<name>` must fit 64
  bytes; the schema must describe an object, at most 256 KiB, with no
  network/filesystem `$ref`. MCP calls are not user commands/events, so
  command/event-only APIs are unavailable.
- Keep `plugin.toml` `[[contributes.mcpTools]]`, `mcp/*.schema.json`,
  `src/mcp.rs` (`TOOL_NAMES`, dispatch, manifest/schema unit tests) and the
  bilingual README in sync. Verify real CLI success paths, not only argument
  validation.
