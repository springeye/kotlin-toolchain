# Pre-design: External-system sync, project model and build-file link/unlink (issue #4)

Status: pre-design only — **parity-blocked** for the remaining rows; no
implementation scheduled.

- Companion pre-design (issue #3): [Kotlin/Plugin PSI and UAST editor features](psi-editing.md)
- Chinese twin: [external-sync.zh-CN.md](external-sync.zh-CN.md)
- Tracking issue: [#4 — Parity tracking: external-system sync, project model, and build-file link/unlink (blocked by host)](https://github.com/springeye/kotlin-toolchain/issues/4)

## 1. Scope and fact baseline

This note covers the 11 P3 parity items of issue #4: external-system sync,
project model and build-file link/unlink. It records item-level host
dependencies and plugin-side design drafts only; it adds no implementation.

Facts checked for this note on 2026-12-30:

- This plugin pins `openidea-plugin` rev
  `99fed337097be4a73edf4b25b7280c8b8c3fc14c` (stable OpenIDEA v0.1.64,
  WIT package `openidea:plugin@1.27.0`) in `Cargo.toml`, with
  `engines.openidea = "^1.27"` in `plugin.toml`.
- The original parity audit (issue #4) used SDK rev
  `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e` (WIT `openidea:plugin@1.24.0`).
  The 1.25–1.27 surface adds no external-system sync pipeline, no build-file
  link/unlink API and no external-system manager (the relevant additions are
  rendered docs, editor tab titles, rename policy, call budget, detached tasks,
  `read-files`, `project-structure.set-script-libraries` for JS/TS). The
  project-model contribution API (`project-structure.set`) already existed in
  1.24.
- **Partial delivery (PR #51, 2026-12-22)**: the issue #4 comment records that
  the `project-structure.set` route (upstream `l0ng-ai/openidea#12098`
  confirmed no new API was needed) is implemented in PR #51. Current code
  `src/projectstructure.rs` maps `project.yaml`/`module.yaml` onto
  `project-structure.set`:
  - source roots (`<module>/src`, platform variant `src@<platform>`),
    test roots (`<module>/test`, `test@<platform>`), module JDKs resolved from
    `Project::sdks(kind: "jdk")` with matching/active preference and a
    JDK-stripped retry on `invalid`, language level from
    `settings.jvm.jdk.version`, and module-to-module dependencies
    (`kind = "module"`, scope/exported). `libraries`, resource roots and
    excluded folders stay empty (libraries by maintainer decision Q10: jar
    paths only exist post-build; README/CHANGELOG document the deviation).
  - auto triggers: once on the first config-file open/focus per project (no
    `project-opened` event exists, so `file-opened` config globs and
    `editor-focused` stand in for open/restored tabs) and a 2 s save debounce
    after project.yaml/module.yaml saves; identical structures are skipped
    locally; manual `kt-sync-structure` command and a
    `kotlin-toolchain.sync` status bar item (success/failure text + click to
    sync) exist.
  - This is the **project-structure contribution slice** the issue comment
    calls items 7-8; the full external-system sync pipeline, link/unlink,
    external-system manager, generic configuration type and inspection widget
    remain host-blocked per the same issue comment ("Keeping this issue open —
    link/unlink and the full external-system sync pipeline remain
    host-blocked").
- Upstream `l0ng-ai/openidea#12098` reply (2026-12-22, recorded in issue #4):
  no new API was needed for the project-structure route; `project-structure.set`
  (API 1.24) contributes content roots, module types/JDK settings/libraries
  in memory, applied live, removed when the plugin is unloaded, requiring
  `project.structure` + trust. The comment listed link/unlink and full sync
  pipeline as still host-blocked.

## 2. What the current wit surface (1.27.0) provides

| Need | 1.27.0 evidence | Verdict |
|---|---|---|
| Open a project folder | `workspace.wit` `open-project(path, new-window)` (trust prompt included; no capability) | **EXISTS** |
| Contribute project structure | `project-structure.wit` `set` (API 1.24): `source-roots`, `test-roots`, `resource-roots`, `test-resource-roots`, `excluded`, `libraries` (jar/class paths, sources, javadocs, scope), `modules` (`path`, `jdk`, `language-level`, `dependencies` with kind module/library, scope, exported). In-memory, requires `project.structure` + trust; replaced wholly by each call; empty clears; invalid on outside-project folder, duplicate library, unknown scope/JDK/dependency; applied live to roots/index/External Libraries/language servers. | **EXISTS**, but only model contribution; no sync engine/lifecycle, no module product type, no per-platform fragments, libraries need existing jar paths. |
| Project-model rebuild/sync API | No interface in `workspace.wit`/`project-structure.wit` beyond `set`; `build` interface is Maven/Gradle only (`dependencies`, `sdks`, `artifacts`, `maven-projects`, `maven-dependencies`, `reload-maven`, `run-maven`); no Amper model/sync. | **MISSING** |
| Link/unlink a build file into an existing project | `workspace.open-project` opens a folder in a window; `project.write`/file edits and `project-structure.set` exist. No API to link/unlink a build file into an existing project model or change project membership/open policy (`linkToExistingProjectAsync` has no counterpart). | **MISSING** (open is covered) |
| Sync trigger/lifecycle events | `events.wit`: `file-opened`, `file-saved`, `editor-focused`, `files-changed` (batched created/modified/removed with path subscriptions + debounce), `document-changed`, `project-closed`, `scheduled`, timers (`schedule`), `window-focused` (API 1.26), `extensions-changed`, etc. No `project-opened` event kind, no sync lifecycle hooks (`afterSyncActivity`, `postStartupActivity`, `syncContributor`, `autoSyncFileProvider`). The SDK `EventKind::BuildSynced` (`"build-synced"` JSON `{tool, ok}`) documents Maven/Gradle build sync only (`sdk/rust/openidea-plugin/src/types.rs`, `plugins/README.md`), not an Amper sync engine/hook. | **MISSING** sync pipeline/hooks; events/timers cover substitutes only |
| Run configuration for external systems | `run.wit` + `exports.wit`: plugin-owned dynamic configs (`run-configurations`, `launch-configurations`, `execution-configurations`), `contributes.runConfigTypes` web forms, `run.upsert-configuration`, `run.refresh-configurations`. No external-system generic configuration type. | **PARTIAL**: plugin-owned configs exist; external-system generic type **MISSING** |
| External-system manager / dependency modifier / Gradle importer | No interface or manifest contribution point for an external-system manager, dependency modifier or build-system importer; `build` is read-only Maven/Gradle. | **MISSING** |
| Sync status UI | `host.wit` status items (`set-status-item`, `set-window-status-item`, menus API 1.14) and `[[contributes.statusBar]]` exist; plugin already exposes `kotlin-toolchain.sync` (`kt-sync-structure`). No inspection-widget action provider (`iw.actionProvider`) extension point. | **PARTIAL**: status bar/notifications exist; inspection widget **MISSING** |
| Kotlin plugin build-system integration | Manifest contributions list (`plugins/README.md`) has no Kotlin build-system integration extension points (`AmperKotlinBuildSystem*`, `AmperKotlinProjectConfigurator`, etc.); WIT has no such interface. `[[extension-points]]` (API 1.5/1.27) lets a plugin declare its own points, not hook the host external-system engine. | **MISSING** |
| Other relevant manifest surfaces | `projectGenerators` (New Project wizard, API 1.24), `views`, `menus`, `commands`, `runConfigTypes`, `languageServers`; no sync contributor/auto-sync/activity contributions. | Existing surfaces cannot express sync/link hooks |

## 3. Item inventory (11 items), host dependency and plugin-side design draft

Legend: **EXISTS** = present in 1.27.0 and useful for a substitute or part of
the row; **MISSING** = no host API in 1.27.0. "Design draft" describes what the
plugin side would do once the missing capability exists, plus the current
substitute where one is already shipped.

| # | Official item | Host capability dependency (1.27.0) | Plugin-side design draft |
|---|---|---|---|
| 1 | `Amper.SyncProject` — IDE action runs the Amper project sync pipeline | **MISSING** external-system sync/project-model rebuild API (`AmperSyncManager.scheduleSyncWithModal` counterpart). EXISTS: `project-structure.set`, `kt-sync-structure` command, status bar item, events/timers, `process:kotlin`. | Keep `kt-sync-structure` as the plugin-side structure rebuild (map YAML → `project-structure.set`, notify result). If the host exposes a sync pipeline/action, the "Sync Project" command/menu invokes it; otherwise a plugin command can run the structure rebuild plus optional background CLI refresh/invalidation. Exact parity (model rebuild, index refresh, sync state) needs the host engine. |
| 2 | `Amper.AddFileAsAmperProject` — links an existing Amper build file into the current project | **MISSING** build-file link API (`linkToExistingProjectAsync` counterpart). EXISTS: `workspace.open-project` (open containing folder), project pickers (`ui.pick-file`), file edits within project, `project-structure.set`. | Preferred (host gate): call the host link API so the IDE project adopts the build file/folder. Fallback with 1.27.0: command/menu on a selected Amper build file or picked file — validate `project.yaml`/`module.yaml`, if it belongs to the current project update `project.yaml modules` (text edit) or explain it is already part of the project, then re-apply `project-structure.set`; for a build file outside the current project only `workspace.open-project` on its folder is possible (editing outside-project paths is refused by code-action/edit rules and needs grants). The fallback is not a true IDE link. |
| 3 | `Amper.RemoveFileAsAmperProject` — unlinks an Amper build file from the project | **MISSING** build-file unlink/open-policy API. EXISTS: `project.yaml` text edits, `project-structure.set` (empty contribution clears, re-apply drops removed modules), command across project. | Host gate: call the unlink/project-membership API. Fallback with 1.27.0: command on `project.yaml`/module context removes the module reference from `project.yaml modules` (or marks it ignored per measured official semantics) and re-applies the structure contribution; the plugin cannot change the IDE's open-project policy/external-system attachment without the host API. |
| 4 | `Amper.ConvertProjectToAmperExperimental` (IDE model part) — converts an existing JPS/Gradle IDE project model to Amper | **MISSING** project-model conversion API (no API to replace/detach the IDE project model or query full JPS/Gradle models for conversion). EXISTS: CLI conversion residual already wrapped as `kt-convert` (`kotlin tool convert-project`, PR #35); `build.dependencies`/`sdks`/`artifacts`/`maven-projects` read-only Maven/Gradle data. | Keep the CLI conversion wrapper (`kt-convert` log tab). The IDE-model part needs a host conversion/detach hook; a plugin-side wizard can use available read-only build data as hints but cannot swap the IDE model. Open option: maintainer descope to the CLI residual if the host does not expose conversion. |
| 5 | `RunSyncQuickFix` — quick fix that triggers a project sync | **MISSING** sync pipeline trigger (and no command execution from `code-actions`; `resolve-code-action` allows only the four prompt APIs, other command/event-only APIs remain unavailable). EXISTS: code actions/diagnostics provider. | When the host sync pipeline exists, the quick fix triggers the sync action/pipeline (or offers a fix that opens the affected config and schedules sync). With 1.27.0 the nearest substitute is a notification/status item with a "Sync again" command button or the `kt-sync-structure` command; a code action cannot execute the sync command itself. |
| 6 | `AmperGenericConfigurationType` — generic external-system run configuration type | **MISSING** external-system configuration type in `run.wit`. EXISTS: plugin-owned dynamic configurations (`run-configurations`/`launch-configurations`/`execution-configurations`), `contributes.runConfigTypes` web forms, `run.upsert-configuration`, `run.refresh-configurations` (current plugin exports 9 types and per-module configs). | Approximate with a plugin-owned run configuration type/web form backed by `kotlin run`/`kotlin task` (existing `kt-kotlin`/platform types and command-form pattern). Exact generic external-system configuration type (shared by external-system integrations) requires the host `run.wit` extension. Candidate for maintainer descope if the host declines. |
| 7 | Sync pipeline — 19 `amper.syncContributor`, 8 `amper.autoSyncFileProvider`, `afterSyncActivity`, `postStartupActivity`, `AmperSyncProjectAction` | **MISSING** external-system sync/project-model rebuild API and lifecycle extension points. EXISTS: `events` (`file-opened`, `file-saved`, `files-changed` with debounce, `editor-focused`, `window-focused`, `project-closed`, `scheduled`, timers), `tasks` (`begin`/`begin-detached`), `project-structure.set`. PR #51 partial: first config open/focus apply + 2 s save debounce + `kt-sync-structure` + status item; no `project-opened` event, no contributor/auto-sync/activity registry, no authoritative Amper model sync/`AmperIndex` integration. | Keep the current event-driven substitute and its pure mapper (`map_structure_with_jdks`) as the model-building core. If the host adds a sync engine, implement internal contributors as Rust traits first (model builder, status/notifier, Compose resources, view refresh) so they map 1:1 onto host `syncContributor`/`autoSyncFileProvider`/after-sync/post-startup hooks; register auto-sync providers for config globs; run sync work under `tasks.begin`/`begin-detached` with cancellation and failure status. |
| 8 | External-system integration — `externalSystemManager`, `externalSystem.dependencyModifier`, Gradle importer | **MISSING** external-system manager/dependency-modifier/importer extension points. EXISTS: read-only Maven/Gradle `build` data; `project-structure.set` module dependencies. | Host gate: a host external-system manager API where the plugin registers Amper as an external system, provides a dependency modifier (e.g. inject module/library dependencies into IDE analysis) and importer hooks. Plugin side would implement that interface on top of the same pure YAML model mapper; until then `project-structure.set` remains the only dependency/model contribution. This is a host architecture feature; risk of remaining blocked or descoped. |
| 9 | Compose resources sync contributor | **MISSING** sync pipeline/contributor API. EXISTS: `project-structure.set` resource roots (currently left empty), CLI wrapper `ide-integration prepare-compose-resources` (PR #35) via log tab/process, `process:kotlin`. | When the sync API exists, implement a contributor that detects Compose resources configuration in modules, contributes resource roots (and generated dirs when the host model supports them) and optionally runs the CLI prepare step inside the sync task. With 1.27.0 a static resource-root mapping into `project-structure.set` could be evaluated separately as a documented approximation, but there is no sync hook or generated-directory model. |
| 10 | Kotlin module build-system integration — `AmperKotlinBuildSystemDependencyManager`, `AmperBuildSystemTypeDetector`, `AmperKotlinProjectConfigurator`, `AmperKotlinBuildSystemFacade`, `AmperKotlinApplicationSettings` | **MISSING** Kotlin plugin build-system integration APIs/extension points. EXISTS: plugin's own run/test configurations and project-structure contribution; no host interface for Kotlin plugin integration. | Requires host SDK extension points (or Kotlin plugin integration APIs) for build-system type detection, project configurator/facade, dependency manager and application settings; the plugin would implement an Amper adapter. Current user-visible substitutes (run/test configs, structure sync) do not cover Kotlin IDE integration; candidate to stay blocked/descoped unless the host adds an extension point. |
| 11 | Sync inspection widget — `iw.actionProvider` sync status/failure widget | **MISSING** sync pipeline + host inspection-widget action provider extension point. EXISTS: `[[contributes.statusBar]]`, `ui.set-status-item`/`set-window-status-item` (with menu API 1.14), notifications with command buttons; plugin already shows `kotlin-toolchain.sync` (status/failure + click to `kt-sync-structure`). | Keep the status bar/notification implementation as the documented substitute: pending/synced/failed text with reason, click/sync-again command, and no false sync progress. If the host adds an inspection-widget action provider extension point, register the widget over the same sync state model; real progress/failure states still depend on the host sync pipeline. |

## 4. Design draft (plugin side)

### 4.1 Current delivered slice (PR #51) — keep as the model core

- `src/projectstructure.rs` is a pure mapper over `project.yaml`/`module.yaml`
  reading (`map_structure_with_jdks`) plus a host apply wrapper
  (`apply_structure` → `Project::set_structure`) with local idempotence
  (`should_apply`/`last_applied`), JDK resolution from `Project::sdks("jdk")`,
  and one retry with JDKs stripped when `set` rejects an unknown JDK.
- Triggers: `file-saved` debounce (2 s, `host::schedule` re-arming one timer
  id), first config-file open/focus (`file-opened` glob + `editor-focused`),
  all open projects sweep on timer, and manual `kt-sync-structure`.
- Status: `kotlin-toolchain.sync` status item and result notifications (auto
  paths notify on failure only; manual path always reports).
- Known deliberate gaps already documented in code/README/CHANGELOG: libraries
  left empty (Q10, jar paths post-build), resource/test-resource roots and
  excluded empty, per-platform fragment dependencies flattened, no module
  product type/dimension, no generated-directory model.

### 4.2 Future architecture if the host sync APIs land

1. **Sync state machine** (`sync_state`): per project root, states
   pending/running/succeeded/failed with progress/error and last-run
   generation; driven by commands/events, surfaced by status item and (later)
   inspection widget. Sync work uses `tasks.begin` (60 s background budget) or
   `tasks.begin-detached` (API 1.26, for long CLI/sync steps) with explicit
   cancellation cleanup.
2. **Contributor registry**: internal Rust traits mirroring the official
   extension shapes:
   - `sync_contributor` (map model → structure contribution / generated
     resources / view cache refresh),
   - `auto_sync_file_provider` (project-relative globs that trigger sync),
   - `after_sync_activity` and `post_startup_activity` hooks.
   With 1.27.0 these are wired to `file-saved`/`files-changed` debounce and
   `editor-focused`/`file-opened` stand-ins; after the host API gate they
   register through the host extension points instead.
3. **Project structure contribution** stays the write target for the model:
   re-apply on every successful sync; empty contribution clears on unload/disable
   per host semantics; re-apply on startup because the host keeps it in memory
   only. Extend the mapper only for fields the host model actually supports
   (for example libraries once resolved jar paths/build status are available,
   resource roots if the plugin can derive them statically, excluded if config
   expresses it).
4. **Link/unlink**: when the host exposes project link/unlink, wire
   `Amper.AddFileAsAmperProject`/`Amper.RemoveFileAsAmperProject` commands
   (menus/context, `ui.pick-file`/`confirm` prompts) to that API and then
   re-sync the structure. Fallback config-file edits stay project-relative,
   atomic, and clearly labelled as UI shortcuts, not host membership changes.
5. **Run configurations**: keep plugin-owned `runConfigTypes`/dynamic configs
   for the Kotlin CLI (`run-configs.rs`); external-system generic type waits
   for a `run.wit` extension.
6. **CLI helpers**: existing `ide-integration` forwarders (PR #35) are thin
   log-tab commands; if a host sync pipeline exists they can be invoked via
   `process:kotlin` inside a sync task instead of only manually. No new
   capability beyond `process:kotlin` is required for CLI steps.

## 5. Gate conditions

### 5.1 Primary gate (host sync/external-system APIs)

- A **stable host release** exposes:
  - an external-system sync/project-model rebuild API with lifecycle
    extension points (sync contributors, auto-sync file providers, after-sync
    and post-startup activities, sync project action/state);
  - build-file link/unlink into an existing project (membership/open-policy);
  - external-system manager / dependency modifier / importer hooks;
  - an external-system generic run configuration type in `run.wit`;
  - sync inspection widget action provider (or an equivalent host extension
    point);
  - preferably a `project-opened` lifecycle event or post-startup activity so
    the open-time trigger is not a `file-opened` stand-in.
- The **SDK pin is bumped** in `Cargo.toml` to the stable rev carrying the new
  wit package; `plugin.toml` `engines.openidea` floor is raised to the declaring
  API level; local `openidea-plugin` CLI is upgraded and `openidea-plugin
  check` passes (same release-flow discipline as the 1.27 upgrade).
- The host capability patrol detects the wit/release change and produces an
  alignment plan per
  [agent-host-capability-patrol.md](../../agent-host-capability-patrol.md),
  choosing (a)/(b)/(c) per API. Only after the stable release + pin bump gates
  clear does implementation dispatch.
- `l0ng-ai/openidea#12098` already closed the project-structure route with
  the existing API (issue #4 comment, 2026-12-22); that does **not** unblock
  link/unlink, the full sync pipeline, external-system manager, generic
  configuration type or the inspection widget.

### 5.2 Per-cluster gates

| Cluster | Items | Gate |
|---|---|---|
| Project structure rebuild | 7 (partial) | Already delivered (PR #51) on 1.27.0; remaining expressiveness (libraries/jars, platform fragments, resource roots, generated dirs) needs host model extensions or separate design. |
| Sync pipeline / lifecycle | 1, 5, 7 (rest), 9, 11 | Host sync/project-model rebuild API + lifecycle extension points; item 5 also needs a way for a quick fix to trigger sync; item 11 needs inspection widget provider. |
| Build-file link/unlink | 2, 3 | Host link/unlink/project-membership API. |
| Project-model conversion | 4 | Host conversion API or maintainer descope to CLI residual. |
| External-system manager/run config | 6, 8 | Host external-system manager/dependency modifier/importer + `run.wit` external-system configuration type; likely large host design → may be descoped. |
| Kotlin plugin integration | 10 | Host Kotlin build-system integration extension points (separate host/Kotlin-plugin design), otherwise remains blocked. |
| Compose resources contributor | 9 | Sync contributor API; optional separate static resource-root approximation decision. |

## 6. Risks and open questions

- **`project-structure.set` is not a sync engine**: it is an in-memory
  replacement contribution, not project membership; requires trust and
  `project.structure`; is removed on plugin disable/unload (needs re-apply);
  an invalid field (unknown JDK/scope/folder) rejects the whole call; there is
  no sync error/status/progress model. Do not present the PR #51 slice as full
  parity for all 11 rows.
- **Model expressiveness gaps**: libraries need jar/class paths that exist only
  after a build; per-platform fragment dependencies collapse into one flat
  module dependency list; there is no module product type, generated
  directories, resource-root derivation or excluded-folder mapping; manifest
  `libraries` stay empty by Q10. Mapping more requires host model fields or a
  separate design decision.
- **Open-policy vs config edit**: official link/unlink actions operate on the
  IDE project model/open processor, not only `project.yaml` text. Plugin-side
  fallback edits cannot change what the IDE considers part of the project and
  cannot silently edit files outside the current project (code actions refuse
  outside paths; commands need grants/prompts). Exact official behavior must
  be measured before implementing any fallback.
- **Trigger coverage**: no `project-opened` event exists; `file-opened` globs
  plus `editor-focused` cover restored config tabs only if a config file is
  focused. Projects with no opened YAML config may rely on `window-focused`/
  status/command or the save timer; consider a small focused upstream request
  for a project-opened lifecycle event even if the full sync API stays out of
  reach. No scheduled background sync exists beyond event-triggered work.
- **Budget and long syncs**: command call budget is 5 s default and 60 s while
  a `tasks.begin` task is renewed; detached tasks (`tasks.begin-detached`,
  API 1.26) are available for multi-call work. Full project sync can be long
  (CLI/model build), so it must be cancellable, show progress, and not block
  the edit path or spawn processes from idle events without limits.
- **Event kind caveat**: SDK `EventKind::BuildSynced` (`"build-synced"`) is
  documented for Maven/Gradle sync JSON `{tool, ok}`; it is not an Amper sync
  hook and should not be assumed to fire for this plugin's model sync.
- **External-system manager / Kotlin integration scale**: these are host
  architecture features (Gradle importer, Kotlin plugin build-system facade,
  dependency modifier) rather than small plugin hooks; they may remain blocked
  indefinitely or be descoped by the maintainer. Pre-design keeps them tracked
  without promising delivery.
- **Inspection widget**: the host currently has status bar items/notifications
  (used by `kotlin-toolchain.sync`) but no inspection-widget action provider;
  the status bar substitute is a documented deviation and cannot show real sync
  progress/failures without the sync pipeline.
- **Quick fix triggering sync**: `code-actions` only return edits/data and lazy
  resolve permits only the four UI prompt calls; there is no general command
  execution channel from a quick fix. A host mechanism (action trigger or sync
  API callable during resolve) is needed for `RunSyncQuickFix` parity.
- **Open questions for the maintainer**: whether to request a project-opened
  event / sync lifecycle hooks upstream as a smaller first step; whether to
  accept plugin-owned run configuration types as a descope for
  `AmperGenericConfigurationType`; whether `AmperKotlin*` integration items
  should be tracked indefinitely or descoped; whether a static Compose
  resource-root approximation is worth doing before the sync API exists.
