# Feasibility Verdict — SDK-Grounded Re-Adjudication

Date: 2026-12-19. Inputs: `gap-report.md` (379 sized rows + 1 unsized P3 row across §3, plus 8 findings in §4) and `summary.md`.

**SDK ground truth (pinned, not from memory).** `Cargo.toml` pins `openidea-plugin` rev `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e` (stable tag for OpenIDEA v0.1.61, wit package `openidea:plugin@1.24.0`). The local checkout is at `C:/Users/develop/scoop/persist/Rustup/.cargo/git/checkouts/openidea-7faf5f9c9e6a9886/2ecabf4/`; all evidence below is from `<SDK>/rust/openidea-plugin/wit/*.wit`, `<SDK>/rust/openidea-plugin/src/lib.rs` (the `register_plugin!`/optional-export macros), `<SDK>/plugins/README.md`, `<SDK>/plugins/indexing.md`, and `<SDK>/languages/*.toml`. Paths are relative to that checkout unless prefixed with `sdk/`.

**Verdict vocabulary used here:**
- **可做 (Feasible)** — fully within SDK 1.24 with no host change.
- **勉强可做 (Feasible with workaround)** — possible with a documented deviation in UX or semantics (named in the evidence).
- **不可做 (Blocked / needs host feature)** — the host API or capability does not exist in SDK 1.24; grouped at the end with the exact missing API. No workaround reaches parity.
- **需宿主新增** — used inside the blocked groups to mark realistic host feature requests.

**Re-adjudication totals (380 priority rows: P1 14, P2 168, P3 198 including one P3 row without a size):**
- **可做 232** (P1 13, P2 144, P3 75)
- **勉强可做 87** (P1 1, P2 24, P3 62)
- **不可做 61** (all P3; zero P1/P2 rows are blocked)
- Findings F1–F8 are all 可做 (correctness fixes). The 45 non-priority rows (already replicated / architectural / pointer rows) were reviewed for context and are excluded from these totals.

**Implementation status update (2026-12-21).** The P1/P2 surface plus the promoted §3.3 rows, the P3 high-value batch (PR #31) and the P3 medium-value batch (PR #32) are implemented — see §3.3 for per-row DONE markers. Genuinely not yet done: 1 partial item (documentation targets; task-name rename and task-action tag validation were closed text-level in PR #36 with documented deviations — cross-file task references and PSI-level parameter validation stay descoped), 1 descope-recorded family (Ktor/Spring inlay hints — base classes absent from the decompile) and 2 unimplemented decoration items (project-view badge/note tree decorations — no official usage evidence). The former low-value YAML diagnostic backlog is closed by PR #34 (implemented families + 9 IDs DESCOPED with CLI-probe evidence) and the remaining CLI wrapper surface is closed by PR #35 (12 thin log-tab forwarder commands landed; `clean-shared-caches` (alias), `generate-completion` and bare `tool jdk` descoped). Feasible remaining work is therefore ≈ 1 partial item + descoped-only residual; the blocked count stays 61.

**Implementation status update (2026-12-30, parity wrap-up).** The two residual items are closed as far as the host API allows; the remaining gaps are host-blocked and recorded, not hidden workarounds:
- **Documentation targets (AmperDocumentationTargetProvider / AmperPsiDocumentationTargetProvider):** the hover channel now carries the complete Markdown projection of the official `amperElementDocumentation` targets — key KDoc for `module.yaml` / `project.yaml` / `plugin.yaml` (including plugin-only `PluginYamlRoot` / `Task` keys), official enum-entry descriptions (ProductType / AmperLayout / ExplicitApiMode / JdkSelectionMode / PublishingMode), `//module` module documentation (name, type, description with the official missing-description hint), and catalog coordinates + catalog definition line (plus the existing builtin-alias and dependency cards). The explicit Quick Documentation popup (F1) remains blocked: the SDK 1.27 world (`hover.wit`, `hover-append.wit`, `rendered-doc.wit` checked) still has no editor quick-documentation/documentation-target export; only hover Markdown and rendered doc-comment HTML exist. Recorded in §3.4.
- **Project-view decorations (AmperProjectViewNodeDecorator / AmperAndroidProjectViewNodeDecorator):** all icon layers are now replicated through dynamic `fileIcons`: module directory platform icon, project root `kt-module-group` (ModuleGroup), grouping folders containing modules `kt-folders` (Folders), source/test roots `kt-source-root` / `kt-test-root` (SourceRoot/TestRoot, including `src@<platform>` / `test@<platform>`), and Android `res` `kt-res` (ResourcesRoot). The official decorators also bold root/module/grouping-folder names, use plain text for source/`res` folders, and clear the location string; the host has no project-tree text-style or location-string API, and `decorations.set-file` / `set-file-note` (badge/note) would add UI the official plugin does not show, so they are deliberately not used. Blocks the two text layers only; recorded in the gap-report rows.

Feasible remaining work is therefore zero; the residual is host-blocked (F1 documentation-target popup, project-tree text style/location clearing) plus the descoped families and the 61 blocked P3 rows.

---

## 1. SDK capability inventory actually verified (SDK 1.24)

### 1.1 Provider kinds and optional exports

| Channel | What the SDK actually exposes | Evidence |
|---|---|---|
| Editor `providers` | kinds: `completion`, `inline-completion`, `code-actions`, `definition`, `line-markers` (+ `semantic-tokens`, `hover`, `inlay-hints`, `diagnostics` in other interfaces; `completion-list`, `completion-resolve`). Completion item carries `label/detail/kind/insert-text/snippet(= $1 placeholders)/replace/sort-text/filter-text/documentation/additional-edits`. `code-action` carries `edits: list<file-edit>` (multi-file) and optional `data` resolved lazily via `resolve-code-action` (command budget; `ui.pick`, `pick-many`, `input`, `confirm` allowed in the editor window). `line-marker` supports icon aliases incl. `run` and `target: option<location>`. | `sdk/wit/providers.wit:7-84`; `plugins/README.md:2009-2110,2035-2053,2082-2089`; `sdk/src/lib.rs:537-730` |
| `file-actions` export | Quick fixes/refactorings that change files: `create(path,text,overwrite)` (missing parent dirs created), `rename(path,new-path)`, `delete(path)`, plus `edits`, `open`, and `data` + `resolve` with the same four prompts. Applied atomically as one workspace edit; paths confined to project. Register `register_plugin!(T, providers, file_actions)`. | `sdk/wit/file-actions.wit:8-80`; `sdk/src/lib.rs:464-466,773-793`; `plugins/README.md:2089-2101` |
| `diagnostics-provider` + `diagnostics` host | Provider checks unsaved documents of declared languages (300 ms debounce; 50 ms soft / 500 ms hard budget; up to 5,000 diagnostics; cannot prompt). Host `diagnostics.publish(path,items)` replaces plugin's problems manually (needs `project.read`); `diagnostics.problems(path)` reads recorded problems. Provider results (`plugin-provider:<id>`) and manual results (`plugin:<id>`) are separate producers. | `sdk/wit/diagnostics.wit:7-22`; `sdk/wit/io.wit:4-44`; `plugins/README.md:2202-2248` |
| `language-features` export | `format`, `signature-help`, `document-highlights`, `document-links`, **`code-lenses`** (inline lens invokes this plugin's declared command with optional argument), `selection-ranges`, **`folding`**, `colors`/`color-presentations`, `document-symbols`, `implementation`, `type-definition`, **`gutter-actions`** (line button with icon/tooltip/command/argument; receives editor window and project context). Plus `hover-actions` export (left-edge hover buttons invoking own command). | `sdk/wit/language-features.wit:5-114`; `sdk/wit/hover-actions.wit:6-29`; `plugins/README.md:2382-2410` |
| `rename` provider | `prepare-rename` (editable range + placeholder) and cross-file `rename` returning `file-edit`s; edits confined to writable project roots; merges with language-server edits. | `sdk/wit/rename.wit:5-35`; `plugins/README.md:2477-2496` |
| `document-indexer` | Background cross-file graph: `definitions`, `references`, `aliases`, `markers`; host answers Go to Declaration, gutter markers, **Find Usages and Rename** from it (API 1.3). Requires `contributes.documentIndexers` (`extensions`/`filenames`) and `project.read`. | `sdk/wit/indexing.wit:9-63`; `plugins/indexing.md:1-105` (Find Usages/Rename at 61-94) |
| `hover`, `hover-append`, `inlay-hints`, `semantic-tokens`, `syntax-decorations` | Hover Markdown (64 KiB, under edit-path budget); deferred `hover-append` (API 1.24, needs `code.semantics`); inlay hints; semantic tokens; syntax foreground marks. | `sdk/wit/hover.wit`, `hover-append.wit`, `inlay.wit`, `semantic.wit`, `syntax-decorations.wit` |
| `project-view` provider | `modify-children` projection per `contributes.projectViewPanes`; can reorder native nodes and group into virtual folders (`ProjectionKind::VirtualFolder`); `refresh`, `select-in`. | `sdk/wit/project-view.wit:4-55`; `plugins/README.md:2680-2728` |
| `search` provider | Custom Search Everywhere tabs (`contributes.searchCategories`); returns `location` or own-command targets; 2 s background budget. | `sdk/wit/search.wit:4-34`; `plugins/README.md:4733-4781` |
| `run-anything-provider` | `contributes.runAnything` prefix, `suggest` (300 ms) and `run` (claims line; can call `host::start_run`, terminals). API 1.18. | `sdk/wit/exports.wit:79-99`; `sdk/wit/plugin.wit:225-227`; `sdk/src/lib.rs:442` |
| `run-configuration-completion` | Completes fields (today `arguments`) of this plugin's own run configurations in the Run/Debug dialog. API 1.18. | `sdk/wit/exports.wit:103-126` |
| Dynamic run configurations | `run-configurations` (`id,name,program,args,cwd,test,framework`); `launch-configurations` adds `env` (append-only, max 64) and `debugger` (`launch(language)`, `attach-child(kind=dotnet|node|python|go|native)`); `execution-configurations` adds `output-mode` (`pipes`/`pty`). SDK picks the strongest exported one. | `sdk/wit/run.wit:69-149`; `sdk/src/lib.rs:447-449` |
| `test-results` export | `framework = "plugin"` enables parser: `parse(config, chunk) -> list<test-event>` (suite/test started/passed/failed/skipped/output) and `select-tests(config, tests) -> option<list<string>>` (full replacement argv) enabling Rerun Failed Tests and test-tree Run/Debug. | `sdk/wit/run.wit:151-177`; `sdk/src/lib.rs:450`; `plugins/README.md:3781-3793,4816-4833` |
| Views / custom editors / log tabs / tabs | Declarative views (`tree/list/form/table/html`), custom editors, dialogs, web tabs (`open-web-tab`, badges), content tabs, terminal sessions, read-only log tab (`open-log-tab(key,title,process-log)`), `open-location`, `open-diff`/`open-file-diff`/review diff. | `sdk/wit/views.wit:10-358` |
| Other exports | `endpoints-provider`, `commit-checker`, `mcp-provider`, `detail-provider`, `syntax-provider`, `injections`, `run-target-validation`. | `sdk/wit/plugin.wit`, `exports.wit`, `io.wit`, `mcp.wit` |

### 1.2 Host imports

| Host API | Key functions (verified) | Evidence |
|---|---|---|
| `workspace` | `open-project(path, new-window)`; `project-of`; `invoking-project`; project resource: `root`, `search-text`, `read-file`, `read-bytes`, `write-file` (creates missing parent dirs), `exists`, `stat`, `find-files`, `symbols` (in-memory index, read-only), `generation`; `projects`. | `sdk/wit/workspace.wit:3-120` |
| `editor` | `open-editors`, `open`, `open-as-text`, `document-at`, `apply-edits-at`, `refresh-line-markers`; text-editor: `path/language/document/selections/visible-lines/apply-edits/set-selections/reveal`. | `sdk/wit/workspace.wit:122-192` |
| `run` | `start(config,args,debug)` (appends args; returns id); `start-with-options`; `stop`; `upsert-configuration` (draft: type-id, name, command, args, cwd, env, params, allow-parallel); `open-edit-configurations`; `refresh-configurations`. | `sdk/wit/run.wit:4-67` |
| `ui` | `show-notification`, `notify`/`notify-project` (up to 3 command buttons); status items + menus (window/global); context keys; clipboard; `open-url`; `pick`, `pick-at`, `pick-directory`, `pick-file`, `pick-many`, `input`, `input-multiline`, `confirm`, `message`; `locale`. | `sdk/wit/host.wit:10-224` |
| `storage` | Plugin-private key-value (`get/set/delete/keys`), 64 MiB, survives restarts/idle reclaim. **Not project settings**, not user-visible/shared. | `sdk/wit/host.wit:229-237` |
| `command-runner` | `execute(id, arg)`: own commands free; IDE actions need `ide.commands`. | `sdk/wit/host.wit:240-246` |
| `language-servers` | `request`/`notify` to declared running servers (`lsp:<server>`); `definition`, `type-definition`, `implementations`, `references`, `hover-info`, `document-symbols` under `code.semantics` + trusted project. | `sdk/wit/host.wit:249-291` |
| `output` | Per-plugin named read-only Output channels: `append`, `clear`, `reveal`. | `sdk/wit/host.wit:294-302` |
| `process` / `io` | `run`/`run-command` (env append-only, stdin, up to 128 MiB opts), `start` child (`poll/write/close-stdin/wait/kill`); `net.fetch`/`fetch-stream`/WebSocket; `secrets` (write-only via `secret-set`/placeholder); `ipc` client; `auth.begin-loopback`; `fs` grants outside project + `plugin_dir`. | `sdk/wit/io.wit:46-285`, `sdk/wit/fs.wit` |
| `events` + `tasks` | Subscribe `file-opened/saved`, `document-changed`, `files-changed` (debounce, `subscribe-paths-with-options`), `watch-paths` outside project, `editor-focused`, `vcs-changed`, `action-performed`, `scheduled`/`on-schedule`, `project-closed`, `project-tree-expanded`, `run-started/exited/output`; one-shot timers `schedule(id, after-ms)`/`cancel-schedule`; `tasks.begin` shows progress and extends call budget to 60 s while open. | `sdk/wit/events.wit:4-143` |
| `decorations` | Editor `set/set-markdown/set-styled/set-actionable` (hover-card actions); project-tree `set-file` (badge ≤2 chars, style, tooltip), `set-file-note` (≤200 chars + tooltip), `set-file-icon`, `set-file-icons`. | `sdk/wit/decorations.wit:1-83` |
| `vcs` / `build` / `settings` | Git status/log/blame/diff/remotes/roots/fetch; Maven/Gradle dependency graph, SDKs, artifacts, Maven runner — **no Amper build model**; own settings `get`/`open`/`open-permissions`. | `sdk/wit/workspace.wit:219-465`; `sdk/wit/views.wit:332-347` |

### 1.3 Manifest contributions and capabilities (verified)

- **Contributions:** `commands`, `menus` (`editor.context`, `projectView.context`, `editorTab.context`, `viewItem.context`, `tools`, `commit.message`, `editor.title`, `mainToolbar`, `problems.context`, `searchResults.context`, `services.context/toolbar`, `openIn`, git menus, `customEditor.toolbar`), `keymaps`, `statusBar`, `settings` (pages/schema), `views`, `projectViewPanes`, `customEditors`, `editorPanels`, `overlays`, `progressBar`, `dialogs`, `webTabs`, **`runConfigTypes`** (web form: `openidea.runConfig` `get/patch` incl. `params`, `command`, `args`, `cwd`, `env`, `debugAdapter`; `prepareCommand`), **`devices`** (API 1.21 device chooser: `command` lists JSON devices, `appliesTo` regex, `runArgs`/`env` with `${device.id}`, `prepare`), `runAnything`, `searchCategories`, `documentIndexers`, `fileTemplates` (`fileName`, `variables`), `snippets`, `projectGenerators`, `fileIcons`, `markerIcons`, `runConfigurations` (marker files), `runDetectors`, `languageServers`, `javaAgents`, `mcpTools`, `secrets`, `endpoints`, `cloneSources`, `commitChecks`, `serverCommands`, `depends`, `extension-points`. Evidence: `plugins/README.md:122-159,221-251,253-318,2680-2728,3530-3576,3841-3882,4678-4781,4911-4949`.
- **Capabilities:** `project.read`, `project.write`, `fs.read:<path>`, `fs.write:<path>`, `editor.read`, `editor.write`, `vcs.read`, `vcs.write`, `build.read`, `project.structure`, `build.run`, `storage`, `events`, `events.input`, `process:<program>`, `lsp:<server>`, `java.agent`, `net:<host>`, `net:ask`, `net.http:<host>`, `net:setting:<key>`, `ipc:<path>`, `secrets`, `clipboard`, `clipboard.read`, `agents`, `agents.limits`, `code.semantics`, `run.output`, `ide.commands`, `database.sources`. Evidence: `plugins/README.md:341-381`.
- **Built-in language ids confirmed:** `toml` (`languages/toml.toml`, `id = "toml"`) and `properties` (`languages/properties.toml`, `id = "properties"`), so TOML/Properties providers are supported (`languages = ["toml"]` / `["properties"]`).
- **Current plugin state:** `register_plugin!(Main, providers, diagnostics, execution_configurations, file_actions, hover, inlay_hints, rename, views)` (`src/lib.rs:1063-1077`) — `file_actions` and `execution_configurations` are **already wired**, so file create/rename/delete and env/debugger/output-mode configurations need no new SDK export. `plugin.toml:278-290` declares YAML `completion/definition/hover/code-actions/inlay-hints/rename` and `diagnostics`, plus Kotlin `definition` and `diagnostics` (plugin-only offline syntax fallback); capabilities are `project.read, project.write, process:kotlin, events, storage` with optional `code.semantics, process:powershell`.

### 1.4 Budgets and hard constraints that shape verdicts

- Editor provider calls: 50 ms soft / 500 ms hard (`sdk/wit/providers.wit:3-6`); completion, diagnostics, inlay, hover and language-features all share this. **Any file-scanning provider (main-class completion, inspections, heavy diagnostics) must answer from a cache warmed by events/timers**, not call `find_files` per keystroke. `tasks.begin` extends a command/event call budget to 60 s (`sdk/wit/events.wit:129-143`).
- Dynamic run config export: 2 s timeout, no window/prompt context (`plugins/README.md:3709-3715`). `start_run`/`refresh-configurations` cannot see freshly exported entries in the same call.
- Dynamic run configs must use an approved, exact-match `process:<program>` (`program` string is shown and pinned by the host). The wrapper absolute-path issue is therefore a real host constraint, not fixable plugin-side.
- `file-actions` has **no empty-directory operation**: `create-file` writes text and creates missing parents; there is no `mkdir`.
- `diagnostics.publish` needs `project.read`; provider diagnostics cannot prompt and run under the editor budget.
- No project-level settings store beyond the plugin's private `storage` (`host.wit:229-237`).
- Code actions / file actions can only write inside the project; cannot touch `.git`.
- `rename` provider edits are text edits; cannot move/rename directories on disk.
- `ui.input` is a plain text field (no masked password input); secret/password prompts need a web view/dialog form or the CLI's own prompt via terminal/log tab.
- **Absent from SDK 1.24 (exact gaps):** Kotlin/Java PSI/UAST/compiler diagnostics and symbol resolution; external-system sync/project-model rebuild and build-file link/unlink; debugger-runner extension (only `launch(language)` and `attach-child` for `dotnet|node|python|go|native`; no JVM attach or custom runner); Android SDK/license manager, Android/iOS/Spring/Ktor plugin integration APIs; custom Project Task Runner hook; editor tab title provider; item presentation provider; rename veto/input validator hooks; typed-handler / enter-handler / completion-filter / directory-completion contributors; code-vision grouping settings; editor notification provider; spellchecker dictionary; telemetry collectors; external MCP/stdio server listener; project-view class decorator (only file decorations + pane projection); empty-dir file op; project-settings API; `git`/IDE build-model data for Amper (only Maven/Gradle); `projectGenerators` binary/eol/OR engine features.

---

## 2. Verdict changes vs the gap report's feasibility column

The old report marked 59 rows as `SDK 不可行` and left ~60 rows with "needs X API / unverified" phrasing. Re-adjudication finds **24 rows whose old text said SDK-blocked / no-API / unverified that are now feasible or feasible-with-workaround**, plus a larger set of confirmations and corrections where the old text mis-stated a channel. Rows where the old verdict is unchanged (still blocked) are listed in §4 instead of here.

| # | Row (section, official name) | Old feasibility claim | New verdict | Evidence |
|---|---|---|---|---|
| 1 | §3.1 #14 `run` | No `-p/-d/-v/--main-class/--jvm-args/--port` passthrough; "platform/device selection needs SDK config input API" | **可做** | `args` is a free-form list (`run.wit:72-80`); `execution-configurations` adds `env`, `debugger`, `output-mode` (`run.wit:127-149`); `runConfigTypes` web forms edit `params/command/args/cwd/env` (`plugins/README.md:3530-3576`); `contributes.devices` chooser adds `runArgs`/`env` (`plugins/README.md:3841-3882`); `run.start` appends args (`run.wit:25`); `run.upsert-configuration` saves env/params (`run.wit:32-51`). Priority: P2→P2 (size M→S/M). |
| 2 | §3.1 #17 `test` | No test filter options; `--format=teamcity` consumed by nobody after P10 removed `test_results` | **可做** | `test-results` export exists: `parse` + `select-tests` (replacement argv) (`run.wit:151-177`); SDK macro arm `(test_results, …)` (`sdk/src/lib.rs:450`); `framework = "plugin"` enables it (`plugins/README.md:3781-3793,4816-4833`). Restore parser + register export. |
| 3 | §3.2 #2 `Amper.RunCodeGeneration` | At most a generic `kotlin build`/`task` proxy (no task-graph UI) | **勉强可做** | Confirmed workaround only: commands + custom web form/pick; no task-graph API. |
| 4 | §3.2 #3 `Amper.AddFileAsAmperProject` | "SDK 不可行: project link/open has no host API" | **不可做 (narrowed)** | `workspace.open-project(path, new-window)` DOES exist (`workspace.wit:9`), but linking a build file into an existing project has no API. |
| 5 | §3.2 #4 `Amper.RemoveFileAsAmperProject` | "Project unlink/open policy host API missing" | **不可做 (narrowed)** | Only link/unlink policy is missing; open is covered by `workspace.open-project`. |
| 6 | §3.3.2 #13 `IgnoreAllModulesInFix`, §3.3.3 #7 `IgnoreModulePath` | Needs project-level ignored-path setting; host has no project settings; plugin `storage` not equivalent | **勉强可做** | `host::storage` (`host.wit:229-237`) keyed by project root gives per-project behavior for this plugin's checks; deviation: private to the plugin, not IDE project settings. |
| 7 | §3.3.2 #14 `OpenAmperProjectFix` | "SDK 不可行: project open/link API" | **勉强可做** (XL→S) | `workspace.open-project` opens the containing project directory (`workspace.wit:9`); no build-file link. |
| 8 | §3.3.2 #17 `AmperCreateCatalogIntention`, #12 `CreateProjectFileWithModule`, #32 `CreateModuleFix`, #33 `CreatePluginYamlFix`, #39 `GenerateKeystorePropertiesFileFixModCommand`, §3.3.3 #12 `ExtractToNewTemplateAction` | "Needs `file_actions` Create" / unverified | **可做** | `file-operation::create(path,text,overwrite)` with missing parent dirs (`file-actions.wit:27-40`); `file_actions` already registered (`src/lib.rs:1072`). |
| 9 | §3.3.2 #18 `AmperCreateSourceFolderIntention`, #41 `GenerateSourceFoldersFix`, #42 `GenerateSourceFoldersWithPlatformsFix` | "file_actions Create only writes files (empty-dir op unverified)" | **勉强可做** | Confirmed: no empty-directory op in `file-actions.wit:27-51`; only `create-file` (writes a file). Deviation: placeholder file or `process:` helper. |
| 10 | §3.3.2 #22–#26 template actions/intention bases, §3.6 `AmperInlineTemplateActionHandler` | "No refactoring-action handler registration channel" | **勉强可做** | Transform delivered via `code-actions`/`file-actions` (`providers.wit:51-81`; `file-actions.wit:55-79`); no separate intention/refactor menu registration (only `kind: "quickfix"/"refactor"`). |
| 11 | §3.3.2 #46 `MoveDependencyUnderContextWithChoice`, §3.3.3 #10 `InlineThisUsageAndKeepTemplate` | One action per context / per usage replaces picker; no dialog API | **可做** | Lazy `code-action.data` + `resolve-code-action` may call `ui.pick`/`pick-many`/`input`/`confirm` in the editor window (`providers.wit:57-81`; `host.wit:177-215`; `plugins/README.md:2082-2089`); same for `file-actions.resolve` (`file-actions.wit:75-79`). |
| 12 | §3.3.2 #49 `RenameTemplateFileFix` | "`CodeAction` can only edit existing paths; `file_actions` has no verified rename op" | **可做** (M→S) | `file-operation::rename(path,new-path)` exists (`file-actions.wit:27-46`). |
| 13 | §3.3.3 #9 `InlineAllUsagesAndRemoveTemplate` | "Template file delete cannot be done via CodeAction; needs `file_actions` delete (undeclared)" | **可做** (M→S) | `file-operation::delete(path)` exists (`file-actions.wit:31-33,49-51`); `file_actions` is already in `register_plugin!` (`src/lib.rs:1072`). |
| 14 | §3.3.2 #54 `UpdateVersionToMatchResolvedLocally`, §3.3.3 #13 `SetJdkVersion`, #14 `SetJvmRelease` | Needs resolved versions / dependency JVM-target metadata | **勉强可做** | No Amper resolved-model API (`build` is Maven/Gradle only, `workspace.wit:281-465`); workaround = on-demand CLI oracle via `process:kotlin` (`run_command`) or embedded metadata tables. |
| 15 | §3.3.2 #55 `AmperShowDirectReferencesToDependency` | "SDK has no `ReferencesProvider` (`report-w2d.md`)" | **勉强可做** | `document-indexer` publishes `references` and powers Find Usages/Rename (`indexing.wit:49-58`; `plugins/indexing.md:61-94`); `toml` language id is built in. Deviation: activation needs command/find-usages UI, no arbitrary reference-provider callback. |
| 16 | §3.3.2 #43 `MavenClassifierAddMissingSpaceQuickFix`, #47 `RemoveMavenClassifierQuickFix` | "Deprecated; not worth implementing" | **可做** | Plain text edits; low value only because bound to deprecated diagnostics. |
| 17 | §3.3.4 #4 `MavenCoordinatesRemoveLineBreakQuickFix` | Our line-level model cannot see newlines in a scalar; not worth implementing | **可做** | `code-actions` receives full document text (`providers.wit:11-16,75`); multiline scalar parsing is a plugin-side parser extension. |
| 18 | §3.4.1 #6 `AmperReplaceExplicitDependencyWithCatalogEntry` (TOML) | "Needs TOML provider; host languages=[toml] support" | **可做** | `languages/toml.toml` `id = "toml"`; providers can declare `languages = ["toml"]` (`plugins/README.md:2014-2018`). |
| 19 | §3.4.1 #7 `AmperKeystoreFileDoesNotExist` (Properties) | "Properties language id support unverified" | **可做** | `languages/properties.toml` `id = "properties"`. |
| 20 | §3.4.1 #8–#10 `AmperUnresolvedMainClassInspection`, `AmperAmbiguousMainClassInspection`, `AmperNotMainClassInspection` | Needs cross-source main-class index; "find_files + regex heuristic feasible" | **勉强可做** | No Kotlin/Java PSI; heuristic scan via `read-file`/`find-files` (`workspace.wit:74,101`); 50/500 ms provider budget requires event-warmed cache. |
| 21 | §3.5.1 #2 `AmperJavaMainClassCompletionProvider`, #9 `AmperKotlinMainClassCompletionProvider`, #10 `AmperPluginSettingsClassCompletionProvider`, #5 `AmperPluginTaskCompletionProvider`, #8 `AmperTaskNameCompletionProvider` | "SDK 不可行 / UAST model needed" or heuristic listing | **勉强可做** | Completion items support `insert-text/replace/detail/documentation/filter-text` (`providers.wit:18-38`); heuristics + cache. Plugin task names from `plugin.yaml` text are partial; 1:1 still needs plugin UAST. |
| 22 | §3.5.2 #11 `fillShorthandValues`, #14 `propertyLookupElement`, #15 `LookupElement.weighted` | "No custom insert handler / depth weight / NEVER_AUTOCOMPLETE" | **勉强可做** | Insert handlers approximated by `insert-text` + `snippet` (`$1` placeholders) + `replace` + `additional-edits`; weights via `sort-text`; `filter-text` exists. No autocomplete-suppression flag (`providers.wit:18-38`). |
| 23 | §3.6 `AmperCatalogUsagesSearcher`, `AmperEnumUsagesSearcher` | "SDK has no `ReferencesProvider` trait/register arm (`report-w2d.md`)" | **可做** | `document-indexer` references + Find Usages/Rename API 1.3 (`indexing.wit:49-58`; `plugins/indexing.md:61-94`); no references export needed. |
| 24 | §3.6 `AmperPathReferenceContributor`, `AmperTemplateFileReferenceContributor` | Jump works; no references/rename | **勉强可做** | `rename` provider returns cross-file text edits (`rename.wit:28-34`) and document-indexer provides references; renaming actual directories on disk has no API. |
| 25 | §3.6 `AmperMapKeyRenameProcessor`, `AmperEnumRenameHandler`, `AmperVersionCatalogDescriptionProvider` | Partial / not replicated; no API cited | **可做** | `rename` provider accepts any anchor in a YAML document (`rename.wit:28-34`); description/documentation via hover + completion `documentation` providers for `toml` (`hover.wit`, `providers.wit:35`). |
| 26 | §3.6 `AmperDocumentationTargetProvider`, `AmperPsiDocumentationTargetProvider` | "No documentation-target API → 1:1 SDK 不可行" | **勉强可做** | Hover and deferred `hover-append` deliver Markdown (`hover.wit:7-29`, `hover-append.wit`); explicit Quick Documentation (F1) target hook does not exist. |
| 27 | §3.6 `AmperProjectViewNodeDecorator`, `AmperAndroidProjectViewNodeDecorator` | "SDK 不可行: no project-view decorator API" | **勉强可做** | `decorations.set-file` (badge/style/tooltip), `set-file-note`, `set-file-icon(s)` (`decorations.wit:71-82`) + `projectViewPanes` projection (`project-view.wit:31-55`). No class-level node decorator. |
| 28 | §3.6 `AmperTaskActionTypeFoldingBuilder` | "SDK 不可行: no folding builder API" | **可做** | `language-features.folding(doc) -> list<fold-range>` for any declared language (`language-features.wit:100-101`; `plugins/README.md:2396`). |
| 29 | §3.7 `AmperPluginSettingsCodeVisionProvider` | "SDK only exposes inlay-hints; no code-vision provider trait" | **勉强可做** | `language-features.code-lenses` renders inline lenses whose click runs this plugin's declared command (`language-features.wit:48-54,97`; `plugins/README.md:2394`). No code-vision grouping settings provider. **DONE (PR #36)**: lens per `plugins:` key, click opens the settingsClass declaration via open-location; deviations (no tooltip, text-level target resolution) recorded in gap-report §3.7. |
| 30 | §3.7 `AmperKtorAddPluginsInlayHintsProvider`, `SpringBootStartersAmperInlayHintsProvider` | Needs Ktor/Spring starter plugin index | **勉强可做** | No starter-plugin extension API; workaround = embedded starter tables + `inlay-hints` (`inlay.wit:7-38`). |
| 31 | §3.7 4 `AmperRunLineMarkerContributor` rows (yaml, compose hot reload, wasm, native) | "SDK 不可行: no gutter run-line-marker API" | **勉强可做** | `providers.line-markers` supports icon alias `run` + click `target: location` (`providers.wit:62-83`; `plugins/README.md:2035-2053`); `language-features.gutter-actions` adds per-line buttons that invoke the plugin's declared command with editor window/project context (`language-features.wit:79-87,113`; `plugins/README.md:2401`) → command calls `host::start_run`. Deviation: no native Run/Modify popup. |
| 32 | §3.8.1 #1 `AmperModuleFileConfigurationProducer` | No gutter/context run producer concept | **勉强可做** | `gutter-actions`/`hover-actions` invoke a command that calls `host::start_run`; dynamic configs via `run-configurations`/`execution-configurations` (`run.wit:4-149`). |
| 33 | §3.8.1 #2/#3 Java main & test producers, #7 `AmperKotlinJvmMainConfigurationProducer`, #9 `AmperKotlinTestConfigurationProducer`, #10 `AmperKotlinJvmTestConfigurationProducer` | "No per-main/test-method producer; SDK fields" | **勉强可做** (args/UI now capable) | `run-configurations.args` is free-form; `runConfigTypes` web form edits params/command/args/env; `run.upsert-configuration` saves configs; `test-results.select-tests` supports filtering/Rerun Failed (`run.wit:32-51,70-83,174-176`). Deviation: no native producer API; context detection via editor cursor + gutter action/command. |
| 34 | §3.8.1 #4 `AmperAndroidRunConfigurationProducer`, #6 `AmperIosRunConfigurationProducer` (and P3 #8 WasmJs, #11 Native) | "No device selection/`-p` (SDK fields)" | **勉强可做** | `[[contributes.devices]]` chooser adds `runArgs`/`env` (`${device.id}`) for configs matched by `appliesTo` regex (API 1.21; `plugins/README.md:3841-3882`); `-p` passes as args via form. Deviation: needs own device-listing program + `process:` grant; no built-in emulator metadata. |
| 35 | §3.8.1 #13 `AmperSpringBootApplicationRunConfigurationProducer` | Needs Spring Boot plugin run config integration | **不可做** | Confirm blocked: no Spring plugin/PSI/run-config integration API. |
| 36 | §3.8.2 #1 `AmperRunConfigurationType` + `AmperCommandConfiguration` (editable command/logLevel/env) | "Host config only has fixed program/args; `PluginRunConfiguration` has no env/inputs hook (SDK gap)" | **可做** (P3→P2) | `launch-configurations` adds `env` + `debugger`, `execution-configurations` adds `output_mode` (`run.wit:85-149`); `runConfigTypes` web form exposes `params/command/args/cwd/env` (`plugins/README.md:3530-3576`); `upsert-configuration` saves `env/params/allow-parallel` (`run.wit:32-51`); `run-configuration-completion` completes arguments (`exports.wit:103-126`). Repo already registers `execution_configurations` (`src/lib.rs:1069`). |
| 37 | §3.8.2 #8 `AmperRunAnythingProvider` | "SDK 不可行: host has no Run Anything provider API" | **可做** (P3→P2) | `[[contributes.runAnything]]` + `run-anything-provider` export (`exports.wit:79-99`; `plugin.wit:225-227`; `sdk/src/lib.rs:442`; `plugins/README.md:4911-4949`). |
| 38 | §3.8.2 #3 8 `amper.commandRunExtension` rows | Host has no extension point | **勉强可做** | Variants implemented natively in plugin code; no third-party extension point exists in the manifest (`plugins/README.md:122-159`). |
| 39 | §3.8.2 #6 `AmperBuildProjectTaskRunner` | "SDK 不可行: no project task-runner API" | **勉强可做** | No Project Task Runner hook; substitutes: `kt-build` command + `runAnything` prefix + `run.start` (`exports.wit:79-99`; `run.wit:4-27`). |
| 40 | §3.8.2 #4 three `programRunner` debug runners | "SDK 不可行: no debugger-runner extension API" | **不可做 (narrowed)** | `launch-configurations.debugger` supports `launch(language)` and `attach-child(kind = dotnet|node|python|go|native)` (`run.wit:87-123`); no custom runner extension and no JVM attach kind for the `kotlin` CLI wrapper → 需宿主新增. |
| 41 | §3.8.2 #2 `AmperGenericConfigurationType` | External-system generic run config; no external-system API | **不可做** | Confirmed blocked (`run.wit` has no external-system config type). |
| 42 | §3.9 generator fidelity (binary assets, CRLF/LF, OR conditions) | SDK 不可行: scaffold engine lacks binary/asset/eol/OR | **不可做** | Confirmed: `projectGenerators` uses the bounded TOML scaffold engine; no binary/eol/conditional-OR fields (`plugins/README.md:157,444-448`; AGENTS.md engine facts). |
| 43 | §3.10 wrapper execution pin | 1:1 SDK 不可行: host pins exact program string | **不可做** | Confirmed: run/test configurations use bare `kotlin` (`process:kotlin` exact match); Settings per-project executable pin is a manual workaround, not an automatic wrapper path (`plugins/README.md:348-381,3697-3715`). |
| 44 | §3.11 `AmperIndex` | "SDK 不可行: no fileBasedIndex extension" | **勉强可做** | `document-indexer` export (`indexing.wit:9-63`) covers cross-file definitions/references/aliases/markers; plugin-internal indexes in Rust remain possible via `Project::read_file/find_files/search_text/generation`. No generic index query API beyond that. |
| 45 | §3.11 project open/link/unlink | "SDK 不可行: project open/model policy API missing" | **勉强可做** | `workspace.open-project` + `[[contributes.projectGenerators]]` cover opening a folder; link/unlink inside an existing project still missing (`workspace.wit:9`). |
| 46 | §3.1 #5 `compose-hot-reload-mcp-server` | `open_log_tab` only renders output; cannot be an MCP stdio endpoint | **不可做** | `mcp-provider` only registers tools with OpenIDEA's built-in MCP server (`mcp.wit:4-16`, `plugin.wit:214-217`); no external stdio/HTTP server listener API. |
| 47 | §3.3.6 #1 `AmperFrontendQuickFixContributor` | Build-problem registrar unavailable; results via syntax-level `code_actions` | **勉强可做** | Confirmed: no build-problem quickfix registrar; `code-actions` + `file-actions` are the port (`providers.wit`, `file-actions.wit`). Individual fixes scored in §3.3. |
| 48 | §3.4.2 plugin-diagnostic rows: text checks (Conflicting*Names/Paths, InvalidCheckerTaskName, PluginDoesntRegisterAnyTasks, PluginDuplicateId, PluginNotEnabledButConfigured, PluginYamlMissing, UnexpectedPluginProductType, InvalidTaskActionType, MissingTaskActionType) | "Needs plugin.yaml / plugin model" | **可做** (task action ones 勉强可做) | Text-level YAML checks via diagnostics provider once `plugin.yaml` gate exists (`diagnostics.wit`); full task-action/type validation needs plugin UAST model (still absent). |
| 49 | §3.4.2 metadata/matrix rows (`AndroidVersionShouldBeAtLeastMinSdk`, `AndroidVersionTooOld`, `ApplePlatform*`, `ComposeHotReloadVersionMismatch`, `InvalidKotlinCompilerVersion`, `JdkDistributionRequiresLicense`, `JdkVersionTooLow`, `JvmReleaseTooLowForDependency`, `KotlinCompilerVersion*`, `KotlinIncrementalCompilation*`, `KotlinVersionDoesNotSupportJvmTarget`, `UnknownPluginId`, `LocalPackageWithoutManifest`, `InvalidJavaHome`) | "Needs version/dependency/Android/JDK metadata" | **勉强可做** | Workaround = embedded version/SDK tables + optional on-demand CLI oracle (`process:kotlin`); no Amper resolver/build-model API (`workspace.wit:281-465`). |
| 50 | §3.4.2 `DependencyResolutionProblem`, `DependencyResolutionDiagnostics` | Partial CLI forwarding; no ID mapping | **勉强可做** | CLI box-diagnostic forwarding via `run_command` + `diagnostics.publish` (`io.wit:41-43`); mapping CLI text to official IDs is plugin-side work. |

All other rows keep the verdict implied by the old feasibility text: feasible channels stay **可做**, listed workarounds stay **勉强可做**, and rows still marked blocked are enumerated in §4.

---

## 3. Actionable feasible work, priority-ordered

Size: S ≤ 1 h, M ≤ half a day, L 1–2 days (no feasible item needs L/XL). Batches follow the gap report's A–H, plus **Batch J = features newly shown feasible by SDK 1.24** (borderline ones note "promote").

### 3.0 Correctness and bug fixes first

| Item | What it does for users | Size | Batch |
|---|---|---|---|
| Fix `official_id("missing-product")` → `FrontendDiagnosticId.ProductNotDefined`; fix header comment (F1 + F8 + §3.4.2 `ProductNotDefined`) | CLI diagnostics and quick fixes carry the real official rule ID, so IDE suppression/ID mapping matches the official plugin. | S | A |
| Split `INIT_OPTIONS` / `NEW_OPTIONS`; stop duplicating `--target-dir`; reject it for `kt-new` (F2 + §3.1 #11 `new`) | `kotlin init/new` scaffolds work with exact official options and no duplicate-argument failures. | S | A |
| Restore `test-results` parser (`--format=teamcity`, `framework = "plugin"`) and register `test_results`; implement `select_tests` (F4 + §3.1 #17 `test`) | Test tree and Rerun Failed Tests work again; test filters become possible. | S/M | A/J |
| Shared `is_amper_file` gate: include `plugin.yaml`, case-insensitive names (F5 + §3.5.2 #1 `addCompletions`) | All providers start serving `plugin.yaml` and mixed-case files consistently. | S | F |
| Add `PUBLISH_OPTIONS` (`-m/--module`, `--transitive/--non-transitive`) after repository token (F3 + §3.1 #13 `publish`) | `kt-publish` reaches parity for module/transitive publishing. | S | D |
| Save-debounced CLI diagnostics forwarding: subscribe `file-saved`, schedule timer, `tasks.begin` + `run_command`, publish via `diagnostics.publish`; add text→official-ID map; use real ranges (F6 + F7 + §3.4.2 `DependencyResolutionProblem` / `DependencyResolutionDiagnostics`) | Squiggles for CLI build errors appear automatically after save under official rule IDs and correct spans. | M | B |
| `kt-build` log-tab command with official `build --help` option form (§3.1 #1 `build`) | Users can run `kotlin build` with all CLI options and follow output in a log tab. | S | A/D |

### 3.1 P1 — all 14 P1 rows (sorted by size; feasibility-first)

| Item (official name) | What it does for users | Size | Batch |
|---|---|---|---|
| §3.1 #1 `build` — log-tab command + options | Build from IDE with live output. | S | A/D |
| §3.1 #11 `new` — split option tables | Correct `kotlin new` UX. | S | A |
| §3.3.2 #2 `AmperEnableComposeInModuleQuickFix` | One-click enable Compose in `module.yaml`. | S | A/E |
| §3.3.2 #29 `AddPlatformsToLibQuickFix` | Fix “platforms missing” on `kmp/lib` with one quick fix. | S | A/E |
| §3.3.2 #30 `AddPlatformsToModuleFix` | Add platform selectors to module dependency. | S | A/E |
| §3.3.2 #34 `EnableComposeFix` | Enable Compose setting from the diagnostic. | S | A/E |
| §3.3.3 #15 `SetEmptyObjectFix` | Insert `{}` for missing required object value. | S | A/E |
| §3.4.1 #1 `AmperCanConvertToCatalogVersion` inspection | Warn when a raw GAV could use a catalog entry. | S | A/B |
| §3.4.1 #3 `AmperEmptyModuleInspection` | Warn on modules with no source/product content. | S | A/B |
| §3.4.1 #5 `AmperModuleNotInProjectInspection` | Warn when a `module.yaml` directory is missing from `project.yaml`. | S | A/B |
| §3.4.2 `ProductNotDefined` | Correct diagnostic ID + message when `product` is missing. | S | A |
| §3.5.1 #4 `AmperModuleDirectoryCompletionProvider` | `//dir` completion for `project.yaml modules`. | S | A/C |
| §3.5.2 #13 `addPropertyWithModifiers` | Suggest `property@platform`, `test-property@platform`, `test-property` variants. | M | C |
| §3.5.1 #9 `AmperKotlinMainClassCompletionProvider` | Complete Kotlin `main` classes (heuristic + cached scan; **勉强可做**). | M | C |

### 3.2 P2 — feasible work (sorted by size within topic; grouped official names)

**CLI wrappers & options (Batch D)**

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `show modules/settings/dependencies/tasks/checks/commands` | Exposes the six `kotlin show` reports in log tabs. | S | D |
| `task` | Run hidden `kotlin task <name...>` from IDE. | S | D |
| `tool jaeger` option table | Full Jaeger profiling CLI options. | S | D |
| `tool convert-project` options (`--pom`, `--overwrite-existing`, `--enable-compatibility-plugins`) | Convert Maven/Gradle projects with all official flags. | S | D |
| `tool generate-keystore` wrapper + options | Generate release keystores from IDE. | S | D |
| `run` options (`-p/-d/-v/--main-class/--jvm-args/--port`) + `test` filters | Pass platform/device/main-class/JVM args; filter tests and rerun failed via `select-tests`. | M | D/J |

**Diagnostics (Batch B)** — rules run through the `diagnostics` provider from an event-warmed cache; manual CLI forwarding uses `publish_diagnostics`.

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `AmperCanExtractToCatalogVersion` inspection | Suggest extracting a GAV into the catalog. | S | B |
| `UnresolvedTemplate` diagnostic | Marks dangling template references in squiggles. | S | B |
| `DeprecatedEnumValue` | Warn on deprecated schema enum values. | S | B |
| `DeprecatedProperty` | Warn on deprecated schema properties. | M | B |
| `UnknownEnumValue` (all enums, not just `product.type`) | Catch invalid enum values. | S | B |
| `TypeMismatch` (schema-driven) | Catch wrong value types across the schema. | M | B |
| `MissingValue` | Catch absent values required by schema. | S | B |
| `NoValueForRequiredProperty` (general) | Enforce required properties beyond `product`. | M | B |
| `BlankValueNotAllowed` (`@NotBlank` coverage) | Reject blank strings across all non-blank properties. | M | B |
| `ModuleListShouldBeSorted` | Warn unsorted `project.yaml modules` (pairs with Sort fix). | S | B |
| `TemplateApplicationLoop` | Detect cyclic template apply chains. | S | B |
| `ComposeVersionWithoutCompose` | Warn Compose deps without `settings.compose`. | S | B |
| `ComposeMaterial3UnknownVersionMapping` | Warn on unmapped Material3 Compose versions. | S | B |
| `ObsoleteLibProductType` | Warn on deprecated `lib` product type. | S | B |
| `UnsupportedLayout` | Warn on unsupported layout values. | S | B |
| `UnknownQualifiers` | Catch unrecognized qualifiers. | S | B |
| `UnexpectedNull` / `UnexpectedValue` | Catch null/value inconsistencies. | S | B |
| `ReferenceIsEmpty`, `ReferenceMissesClosingBrace`, `ReferenceResolutionRootNotFound`, `ReferenceResolutionLoop` | Reference syntax/loop diagnostics. | S | B |
| `ReferenceHasUnexpectedType`, `UnresolvedReference`, `ReferenceMemberAccessOnNullable` | Reference semantic diagnostics. | M | B |
| `InvalidPath`, `InvalidPathBackslash`, `InvalidProjectRootRelativePath` | Path syntax diagnostics. | S | B |
| `CoordinatesInGradleFormat`, `MavenCoordinatesHaveSpace`, `MavenCoordinatesHaveSlash`, `MavenCoordinatesHavePartEndingWithDot`, `MavenCoordinatesHaveLineBreak`, `MavenCoordinatesHaveTooFewParts`, `MavenCoordinatesHaveTooManyParts`, `MavenCoordinatesShouldBuildValidPath`, `WrongDependencyFormat` | Coordinate diagnostics paired with the existing quick fixes. | S | B |
| `DoubleStarNotSupportedInGlobs`, `InvalidGlobPattern`, `ProjectHasNoModules`, `ModuleDirectoryIsNotUnderRoot`, `ModuleDirectoryHasNoModuleFile`, `ModuleReferenceIsNotDirectory`, `ModuleRootIsIncludedByDefault` | Project/glob structure warnings. | S | B |
| `GlobMatchesNothing` | Warn a glob matches no files (`find_files`). | M | B |
| `AliasIsEmpty`, `AliasUsesNonLeafPlatform`, `AliasUsesUndeclaredPlatform` | Alias platform diagnostics. | S | B |
| `AndroidApplicationIdMissing`, `AndroidSettingCannotBeNull` | Android settings checks. | S | B |
| `CredentialsFileDoesNotExist`, `CredentialsFileDoesNotHaveKey`, `KeystoreFileDoesNotExist`, `KeystorePropertiesDoesNotContainKey`, `SigningEnabledWithoutPropertiesFile`, `SigningIsRequiredForMavenCentralPublication`, `MavenCentralPublishingEnabledButPublishingDisabled`, `NotifyKlibsIoRequiresMultiplatform` | Publishing credential/signing checks. | S | B |
| `DependencyVersionIsOverridden`, `IncorrectSettingsSection`, `JavaIncrementalCompilationRequiresJava16`, `NoCatalogValue`, `SerializationVersionWithoutSerialization`, `ModuleDependencySelfProblem`, `ProductTypeDoesNotSupportPlatform` | Settings/catalog/module sanity checks. | S/M | B |
| `ModuleDependencyDoesntHaveNeededPlatforms`, `ModuleDependencyLoopProblem`, `PublishingSettingsMissingInDependencies`, `UnresolvedModuleDeclaration`, `UnresolvedModuleDependency` | Module graph diagnostics. | M | B |
| `AmperReplaceExplicitDependencyWithCatalogEntry` (TOML) | Suggest replacing a raw TOML dependency with catalog entry (TOML providers now verified). | M | B/F |

**Quick fixes / file actions (Batch E)** — `code-actions` + `file-actions`; all multi-file edits atomic.

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `CreateProjectFileWithModule` | Create `project.yaml` listing the module from the wrapper warning. | M | E |
| `RegisterModuleFix` | Add a `module.yaml` directory to `project.yaml modules`. | M | E |
| `AmperCreateCatalogIntention` | Create catalog file from a `$catalog` reference. | M | E |
| `AmperCreateSourceFolderIntention` | Create missing source folder (**勉强可做**: no empty-dir op). | M | E |
| `AmperConvertCatalogDependencyIntention` | Convert `$catalog` ref to plain GAV / TOML inline. | S | E |
| `CollapseToShorthandPropertyIntention`, `ExpandShorthandPropertyIntention` | Collapse/expand shorthand for any supported property. | S | E |
| Template family: `AmperInlineTemplateElementAction`, `AmperInlineTemplateElementIntentionBase`, `AmperInlineTemplateIntentionBase`, `AmperMoveToTemplateAction`, `AmperMoveToTemplateIntentionBase`, `AmperInlineTemplateElementIntention`, `AmperInlineTemplateIntention`, `AmperMoveToTemplateIntention`, `ExtractToExistingTemplateAction`, `ExtractToNewTemplateAction` | Complete template inline/extract flows via code actions/file-actions (**勉强可做**: no Refactor menu entry). | S/M | E |
| `InlineAllUsagesAndKeepTemplate`, `InlineAllUsagesAndRemoveTemplate` | Inline into all modules, keep or delete template file (now feasible via `file-actions` delete). | S | E |
| `InlineThisUsageAndKeepTemplate` | Choose one usage with native picker during `resolve-code-action`. | S | E |
| `AbstractRemoveListElementFix` family: `RemoveExplicitRootModuleReferenceFix`, `RemoveGlobFix`, `RemoveModuleReferenceFix` | Remove various `project.yaml modules` entries. | S | E |
| `AddComposeDependenciesFix` | Append Compose dependencies to `module.yaml`. | S | E |
| `CreateModuleFix` | Create new `module.yaml` skeleton + register it. | M | E |
| `CreatePluginYamlFix` | Create `plugin.yaml` skeleton (pairs with `plugin.yaml` face). | M | E |
| `EnablePluginFix` | Enable configured plugin block. | S | E |
| `FixMainClassName` | Fix invalid main class using heuristic candidates (**勉强可做**). | M | E |
| `FixModulePath` | Fix wrong module path using nearest module dir. | S | E |
| `GenerateKeystorePropertiesFileFixModCommand`, `GenerateKeystoreQuickFix` | Generate `keystore.properties` and delegate keystore creation to CLI; passwords via web dialog, not plain `ui.input`. | M | E |
| `GenerateSourceFoldersFix`, `GenerateSourceFoldersWithPlatformsFix` | Create source folders/platform source sets (**勉强可做**: placeholder-file deviation). | M | E |
| `MoveDependencyUnderContext`, `MoveDependencyUnderContextWithChoice` | Move dependency under platform/test context, with native picker for choice variant. | S/M | E |
| `RemoveRedundantSettingFix` | Delete redundant setting lines. | S | E |
| `SortProjectModuleListFix` | Sort `project.yaml modules`. | S | E |
| `UpdateVersionToMatchResolvedInCatalog` | Update catalog version to resolved one. | S | E |
| `UpdateWithCatalogVersionFix` | Update TOML/pom version with catalog version. | M | E |
| `ConvertToExistingDependencyQuickFix`, `ConvertToNewDependencyQuickFix` | Convert GAV to existing catalog entry or create new entry. | S/M | E |
| `DisablePublishingInModuleFix`, `EnablePublishingInDependencyFix` | Fix publishing settings across module/dependency files. | S | E |
| `DependencyIsNotMultiplatformQuickFixFactory` | Add platform modifiers to non-multiplatform dependency. | S | E |
| `ModuleDependencyPlatformsQuickFixFactory` | Add `@platform` selectors to module dependency. | S | E |
| `ModuleDependencyWithOverriddenVersionQuickFixFactory` | Remove version override on module dependency. | S | E |
| `PlatformsAreNotSupportedQuickFixFactory` | Remove unsupported platform selectors. | M | E |
| `UnresolvedModuleDeclarationQuickFixFactory`, `UnresolvedModuleDependencyQuickFixFactory` | Fix unresolved module references/declarations. | M | E |

**Completion depth (Batch C)**

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `AmperCatalogDependencyCompletionProvider` (filter existing entries) | Avoid duplicate catalog suggestions. | S | C |
| `AmperJavaMainClassCompletionProvider` | Complete Java main classes (**勉强可做**: heuristic scan + cache). | M | C |
| `AmperModuleDependencyCompletionProvider` | Filter plugin modules, relative prefixes, exclude existing entries. | S | C |
| `AmperTemplateCompletionProvider` | Exclude already-applied templates. | S | C |
| `AmperSchemaCompletionProvider.addCompletions` | Serve `plugin.yaml`, case-insensitive gates, all schema types/providers. | M | C |
| `AmperTreePath.getContextModifiers` | Read `@platform`/`test-` context for filtering. | M | C |
| `handleObjectTypeCompletion` | Smarter object keys/values, `{...}`, general shorthand. | M | C |
| `fillObjectProperties` | Hide non-settable keys, external-dep omissions, nested recursion. | M | C |
| `isPropertyApplicableForProduct` | Tighter product-type filtering. | S | C |
| `isPropertyCompatibleWithModifier` | Context modifier union, template exceptions, leaf platform expansion. | M | C |
| `fillEnumValues` | Exclude non-JSON-schema/outdated enum values, strikethrough. | S | C |
| `fillKnownStringValues` | Known string values completion. | M | C |
| `fillKnownIntValues` | Known int values completion. | M | C |
| `fillShorthandValues` | Broader shorthand values (**勉强可做**: snippet instead of insert handler). | S | C |
| `handleVariantTypeCompletion` | Variant `!<qualifiedName>` lookup after `:`/TAG. | M | C |
| `propertyLookupElement` | Nested path `.` inserts, depth ordering, kind/detail (**勉强可做**: sort-text/filter-text approximations). | M | C |
| `LookupElement.weighted` | Richer ordering (**勉强可做**). | S | C |
| `AmperReferenceCompletionContributor` generic references | Complete platform/key/value/main-class/module references, not only `$catalog`/`//`. | S | C |

**Navigation / rename / inlay (Batch G/J)**

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `AmperPathReferenceContributor` | References + rename for `//dir` paths (**勉强可做**: edits refs; no dir move). | S | G |
| `AmperTemplateFileReferenceContributor` | References/rename for template file refs (**勉强可做**). | S | G |
| Platform/KeyValue/Catalog/JvmMainClass/ModuleDependency/ModuleDirectory reference contributors | Full reference resolution for YAML values (main-class heuristic). | M | G |
| `AmperCatalogUsagesSearcher`, `AmperEnumUsagesSearcher` | Find Usages works via `document-indexer` (API 1.3). | S | J |
| `AmperMapKeyRenameProcessor`, `AmperEnumRenameHandler` | Rename arbitrary YAML map keys/enum values across files. | M | G |
| `AmperCatalogDependencyInlayHintsProvider` | Show catalog value + resolved version leap (CLI oracle for resolved versions; **勉强可做**). | S | G |

**Runs (Batch J)**

| Item (official names) | What it does for users | Size | Batch |
|---|---|---|---|
| `AmperModuleFileConfigurationProducer` | Run a module from `module.yaml` via gutter action/command (**勉强可做**). | S | J |
| `AmperJavaMainConfigurationProducer`, `AmperJavaTestConfigurationProducer` | Run/debug Java main and test with chosen class/test args (**勉强可做**: heuristic, no producer API). | M | J |
| `AmperKotlinJvmMainConfigurationProducer` | Per-main-class JVM run via config args/form (**勉强可做**). | S | J |
| `AmperKotlinTestConfigurationProducer`, `AmperKotlinJvmTestConfigurationProducer` | Test-filtered configs + `select_tests` rerun failed (**勉强可做**). | S | J |
| `AmperKtorMainConfigurationProducer` | Generic runnable product config (no Ktor-specific producer needed). | S | J |

### 3.3 Newly feasible / promoted items (formerly P3 or blocked)

**Status (2026-12-21 reconciliation):** the promoted rows and the P3 high-value / medium-value batches below are implemented. Inline DONE markers name the landing PR.

| Item (official names) | What it does for users | Size | Batch | Priority note |
|---|---|---|---|---|
| `AmperRunConfigurationType` + `AmperCommandConfiguration` | Unified editable Kotlin CLI run config (command/logLevel/env) via `execution-configurations` + run-config web form + upsert. | M | J | **Promote P3→P2 — DONE (PR #20/#26)** |
| `AmperRunAnythingProvider` | Run Anything prefix (e.g. `kotlin <task>`) via `runAnything` + provider export. | S | J | **Promote P3→P2 — DONE (PR #20/#26)** |
| 4 run line marker contributors (`AmperRunLineMarkerContributor`, compose hot-reload, wasm, native) | Gutter run button per language via `line-markers` + `gutter-actions` invoking run command (**勉强可做**). | S each | J | **Promote P3→P2 — DONE (PR #20/#26)** |
| `AmperTaskActionTypeFoldingBuilder` | Fold task-action YAML ranges via `language-features.folding`. | S | J | **Promote P3→P2 — DONE (PR #20/#26)** |
| `AmperProjectViewNodeDecorator`, `AmperAndroidProjectViewNodeDecorator` | Tree badges/notes/icons + project-view pane projection (**勉强可做**). | M | J | **DONE (expressible layers, 2026-12-30 wrap-up)** — all official icon layers replicated via dynamic `fileIcons` (ModuleGroup root, Folders grouping folders, SourceRoot/TestRoot source/test roots, ResourcesRoot Android `res`, plus the existing platform module icons). Host-blocked residual: bold/plain filename text and clearing the location string have no host API; `set-file`/`set-file-note` badges/notes are not used because the official decorators do not show them. |
| `AmperPluginSettingsCodeVisionProvider` | Inline code lenses backed by a command (**勉强可做**). | M | J | Keep P3 |
| `AmperDocumentationTargetProvider`, `AmperPsiDocumentationTargetProvider` | Editor documentation UX is covered by hover (done); the F1 quick-documentation target surface is blocked (see §3.4 Host UI row). | S | G | **DONE (hover side, 2026-12-30 wrap-up)** — hover now covers key KDoc on `module.yaml`/`project.yaml`/`plugin.yaml` (plugin-only keys included), official enum-entry docs, `//module` module docs (name/type/description), and catalog coordinates + definition line. **Host-blocked**: F1 Quick Documentation popup/target hook — no documentation API in SDK 1.27 (§3.4 Host UI row). |
| `OpenAmperProjectFix` | Open containing project directory via `workspace.open-project` (**勉强可做**, XL→S). | S | J | P3→S — **DONE (PR #31)**; trigger narrowed to differing Amper project roots on outside-project documents. |
| `RenameTemplateFileFix`, `InlineAllUsagesAndRemoveTemplate` | File rename/delete via `file-actions` (already registered). | S | E | P3→S / P2 M→S — **DONE (PR #27)**. |
| `AmperIndex` | Cross-file associations via `document-indexer`; internal index with project reads (**勉强可做**). | M | G | Keep P3 — **DONE as analog** via `document-indexer` navigation graph (PR #20); no generic index-query API. |
| `AmperBuildProjectTaskRunner` | No task-runner hook; `kt-build` + Run Anything substitute (**勉强可做**). | M | J | Keep P3 — **documented substitute** (`kt-build` command + Run Anything prefix; PR #20/#26). |
| Project model rebuild via `project-structure.set` (parity #4 items 7-8, upstream openidea#12098 route): source/test roots, module JDKs, module dependencies from `project.yaml`/`module.yaml` | The IDE's Project Structure view shows the Kotlin Toolchain model without user action. | M | batch 4 | **DONE (PR #51)**: auto-applied on first config-file open (wit events has no `project-opened` kind - `file-opened` glob subscription stands in) + 2 s save debounce; JDKs resolved from `Project::sdks` (optional `build.read`, gracefully degrades to empty module JDKs when not granted); idempotent skip of identical contributions. **Restored-session follow-up (2026-12-22)**: a `file-opened` never fires for tabs the host restores at startup, so `editor-focused` on a config file plus manifest `on-event:` activation now covers the restart case without re-opening a file (`events.wit:19-27,29-32`). **Deviation**: `libraries` stay empty (jar paths only exist post-build, maintainer decision Q10). Manual `kt-sync-structure` kept, always shows a result notification. |
| 3.11 project open/link/unlink | Open project folder works; link/unlink still missing (**勉强可做**). | S | J | Keep P3 — partial (open done; link/unlink still host-blocked). |
| CLI wrappers: `clean-shared-caches`, `data-collection-consent` (+give/revoke/show), `generate-completion`, `ide-integration` ×4, `update`, `tool jdk` ×5, `tool klib`, `tool xcode-integration` | Thin `open-log-tab` commands for remaining official CLI surface (low value). | S each | D/K | P3 — **DONE (PR #35)**: 12 thin forwarder commands landed (consent give/revoke/show, ide-integration ×4 — commonize-native-distribution / generate-klibs / manage-xcode / prepare-compose-resources —, update, tool jdk jstack/jmap/jps/jcmd, tool klib, tool xcode-integration). Remaining descoped: `clean-shared-caches` (alias of `clean`), `generate-completion`, bare `tool jdk`. |
| P3 quick fixes: `MavenCoordinatesRemoveBadSymbolsQuickFix`, `MavenCoordinatesRemoveLineBreakQuickFix`, `MavenClassifierAddMissingSpaceQuickFix`, `RemoveMavenClassifierQuickFix`, `ExtractToOtherVersionDependencyQuickFix`, `ConvertToNewDependencyQuickFix` extras | Remaining coordinate/catalog text edits (deprecated ones optional). | S/M | E/K | P3 — **DONE (PR #32)** for `ExtractToOtherVersionDependencyQuickFix` + `ConvertToNewDependencyQuickFix` (alias-scheme deviation documented in gap-report); deprecated classifier fixes remain unimplemented by design. |
| P3 offline diagnostics (~60 IDs: `AliasesAreNotSupported`, `CompoundKeysAreNotSupported`, `ExpectedKeyValue`, `ExpectedSingleKeyValuePair`, `MappingKeyIsMissing`, `MappingShouldHaveSingleKeyValue`, `MultipleQualifiersAreNotSupported`, `MultipleYAMLDocumentsAreNotSupported`, `NestedReferencesAreNotSupported`, `ReferencesAreNotSupported*`, `TagsAreNotSupported`, `TypeDoesNotSupportInterpolation`, `BomIsNotSupported`, `LocalDependenciesAreNotSupported`, `MavenClassifiersAreNotSupported`, `SwiftPMDependencyIsNotSupported`, `SwiftPMDependencyInNonApplePlatform`, `TestOnlySwiftPMDependency`, `LocalSwiftPackageOutsideProject`, `LocalSwiftPackageInRemotePublication`, `MandatoryFieldInPropertiesFileMustBePresent`, `RequiredPropertiesMissingForMavenCentralPublication`, `SourcesJarIsRequiredForMavenCentralPublication`, `TemplateNameWithoutPostfix`, `Aliases*`, `InvalidJavaHome`, `PropertyIsNotSettable`, `NonReferenceableElement`, `ReferenceCannotBeUsedInStringInterpolation`, `ReferenceSegmentIsEmpty`, `ReferenceSegmentIsNotMapping`, `Plugin*` text checks, etc.) | Low-priority completeness warnings; implement in families. | S/M | B/K | P3 — **DONE (PR #31/#32)** for: `MavenClassifiersAreNotSupported`, `ReferenceSegmentIsEmpty`, `NestedReferencesAreNotSupported`, the `Plugin*` text-check family, and the publishing/signing diagnostics family (5 rules in `diagnostics_check.rs`; `InvalidJavaHome` excluded (descoped: capability gap)). 2026-12-21 update (PR #34): the YAML structure / template family is DONE for `AliasesAreNotSupported`, `TagsAreNotSupported`, `MultipleYAMLDocumentsAreNotSupported`, `CompoundKeysAreNotSupported`, `MappingKeyIsMissing`, `MultipleQualifiersAreNotSupported`, `ReferencesAreNotSupported(InKeys)`, `TypeDoesNotSupportInterpolation`, `TemplateNameWithoutPostfix`, and the dependency family is resolved with `TestOnlySwiftPMDependency` implemented; 9 low-value IDs — `BomIsNotSupported`, `SwiftPMDependencyIsNotSupported`, `LocalDependenciesAreNotSupported`, `SwiftPMDependencyInNonApplePlatform`, `LocalSwiftPackageOutsideProject`, `LocalSwiftPackageInRemotePublication` and `ExpectedKeyValue`/ `ExpectedSingleKeyValuePair`/ `MappingShouldHaveSingleKeyValue` — are DESCOPED with CLI-verified reasons (probes scripts/p3dep_probe*.py: the reachable module.yaml contexts accept BOM/SwiftPM/local-module items and surface WrongDependencyFormat or resolve-time errors instead; the local-package rules are filesystem/publication-model checks). |
| P3 heuristics/workarounds: Kotlin main-class & settings completion, task name completion/references/rename, plugin task providers, Ktor/Spring inlay starters, `SetJvmRelease`/`SetJdkVersion`/version-matrix diagnostics, `UpdateVersionToMatchResolvedLocally`, `IgnoreAllModulesInFix`/`IgnoreModulePath`, task-action YAML text diagnostics | Approximate remaining IDE features using heuristics/cache/plugin storage (documented deviation). | S/M | C/G/J/K | P3 — **DONE (PR #31/#32)** for: task-name completion, plugin task providers, Kotlin+Java main-class completion (`plugincompletion.rs`/`mainclass.rs`), `FixMainClassName` (`quickfix.rs`), `UpdateVersionToMatchResolvedLocally` (+InCatalog), `SetJvmRelease`/`SetJdkVersion` (explicit-vs-explicit scope note), `IgnoreAllModulesInFix`/`IgnoreModulePath` (host-storage deviation). **Descoped**: Ktor/Spring inlay starters (base classes absent from the decompile). **Partial remains → resolved in PR #36**: task-name rename (text-level; cross-file task references descoped — the CLI tree model is not exposed to the plugin) and task-action tag validation (`MissingTaskActionType`/`InvalidTaskActionType` official wording, gated on a non-empty scanned `@TaskAction` set — PSI-level parameter validation stays descoped). |

### 3.4 Blocked (不可做) — grouped by missing host API

62 rows, all P3. Nothing in P1/P2 is blocked. **These are the items a host upgrade would unlock.**

**Upstream requests (filed 2026-12-22):** the four highest-value host capability requests below were filed against l0ng-ai/openidea as issues #12095 (read-only Kotlin PSI slice), #12096 (editor tab title + key/value presentation), #12097 (rename vetoer + input validator) and #12098 (project link/unlink); the wrapper-path execution pin request already exists upstream as issue #11487.

| Missing API / capability (需宿主新增 unless noted) | Rows blocked | What a host upgrade enables |
|---|---|---|
| **Kotlin / Java PSI, UAST, compiler diagnostics and symbol resolution** (plugin Kotlin classes, task graph, settings types, `.kt` edits) | 30 rows: `AmperSetConfigurableClassAsSettings`, `AmperAddDependencyQuickFix`, `AddParameterToTaskActionFix`, `AddPropertyToConfigurableInterfaceFix`, `AmperAddTaskActionToFileCommand`, `AmperCreateFileForTaskActionCommand`, `CreateTaskActionQuickFix`, `SetTaskActionQuickFix`, `AmperSetMainMethodAsEntrypoint`, `MakeConfigurablePublic`, `ConvertConfigurableToInterfaceFix`, `SetTaskActionCommand`, `AmperAddConfigurableAnnotationQuickFix`, `AddInputOutputToParameterFixFactory`, `InvalidTaskActionTypeQuickFixFactory`, `RemoveInputOutputAnnotationFixFactory`, `RemoveInputOutputAnnotationFromParameterFixFactory`, `RemoveRedundantNullFixFactory`, `UnknownPropertyInUserTypeFactory`, `AmperPluginQuickFixContributor`, `AmperKotlinQuickFixContributor`, `UnknownPropertyInUserControlledType`, `ConstInitPropertyIsNotFullyResolved`, `PluginMissingSchemaClass`, `PluginInvalidSchemaClass`, `TaskDependencyLoop`, `TaskOutputProducedByMultipleTasks`, `UndeclaredGeneratedDirectoryOutput`, `UnproducedInputInBuildDirectory`, `KotlinSchemaBuildProblem` | All Kotlin/plugin-UAST quick fixes, inspections, plugin task model, compiler diagnostics. |
| **External-system sync / project model / build-file link-unlink** | 11 rows: `Amper.SyncProject`, `Amper.AddFileAsAmperProject`, `Amper.RemoveFileAsAmperProject`, `Amper.ConvertProjectToAmperExperimental` (IDE model part), `RunSyncQuickFix`, `AmperGenericConfigurationType`, Sync pipeline (19 contributors + 8 autoSync + activities), External system integration, Compose resources sync contributor, Kotlin module build-system integration, Sync inspection widget | Real Amper project sync, link/unlink, model rebuild, `AmperIndex` host integration. **Partial delivery (2026-12-22, PR #51)**: the project-model rebuild half is now served by the `project-structure.set` contribution (auto-sync on open/save; libraries-left-empty deviation) — see §3.3. Link/unlink, the full external-system sync pipeline and the remaining rows stay blocked on the host API. |
| **Android / iOS / Spring plugin integration and SDK managers** | 8 rows: `AcceptAndroidLicensesQuickFix`, `FailedToAcceptAndroidLicenseId`, `AmperSpringBootApplicationRunConfigurationProducer`, `AmperAndroidProjectTaskRunner`, `AmperSpringProjectTaskRunner`, Android module integration, iOS/Xcode module integration, Spring Boot microservices starter manager | License acceptance UI, Android/iOS device & project-view/live-edit integration, Spring run config, platform task runners. |
| **Host UI / lifecycle hooks & capabilities** | 11 rows: `compose-hot-reload-mcp-server` (external stdio/HTTP server listener), `Amper.ShowTestMetadata` (test node metadata popup), `AmperRenameVetoer`, `AmperVersionCatalogRenameInputValidator`, `AmperEditorTabTitleProvider`, `AmperKeyValuePresentationProvider`, `AmperDocumentationTargetProvider`/`AmperPsiDocumentationTargetProvider` (F1 quick-documentation target), `colorSettingsPage`/spellchecker/editorNotificationProvider, telemetry collectors, generator binary/eol/OR engine features, automatic wrapper-path execution pin | Editor tab titles, key/value presentation, F1 quick-documentation popup, rename hooks, notification provider, external MCP endpoint, test metadata dialog, richer project generator artifacts, wrapper-first process pinning. Blocking conditions verified 2026-12-30 against SDK 1.27: no documentation-target/quick-documentation export in `hover.wit` / `hover-append.wit` / `rendered-doc.wit` (only hover Markdown and rendered doc-comment HTML); `decorations.wit` project-tree API has only badge/note/icon sets and no text-style (bold/plain) or location-string clearing calls. |
| **Debugger / profiler extensions** | 2 rows: 3 `programRunner` debug runners (`AmperJvmDebugRunner`, `AmperTaskDebugRunner`, `AmperJvmTestDebugRunner`), JVM profiler UI + `runConfigurationExtension` | JVM debug for `kotlin run`/`test`, task debugging, profiler tool window/starter extensions. |

**Upstream requests filed for plugin-only features (host gaps found during outdated-dependency work):**

- **Inlay refresh API (l0ng-ai/openidea#13887, filed 2026-12-25).** Evidence: scrolling or switching editor tabs does not make the host re-query the `inlay-hints` provider; hints refresh only when the document is reopened. Temporary mitigation: outdated-dependency results are surfaced through the **Dependencies** status bar item and notifications; the plugin will connect to the refresh API once the host provides it.
- **Edit-path provider calls silently drop answers past the 50 ms soft budget (l0ng-ai/openidea#13903, filed 2026-12-26).** Evidence: `[kc-qa]` real-run timings show code-action answers taking 72–99 ms are dropped silently. Worked around on the plugin side: host reads in the `module.yaml` code-action path were compressed from 90+ to 6 (memoized per-call reads, lazy ancestor walks bounded by the host project root), so quick fixes now answer within the budget.
- **Search Everywhere custom category tab strip clipped at the default 700px popup width (l0ng-ai/openidea#14032, filed 2026-12-26).** Evidence: the horizontal tab strip overflows the default popup width with the scrollbar hidden and no overflow hint, leaving only about 35px of each tab visible. Temporary mitigation: `Shift+Tab` cycles the selection (which scrolls the active tab into view), or drag the popup narrower to 680px or less to trigger tab wrapping.

**Already feasible despite not being official parity gaps (context from SDK inventory):** custom Search Everywhere category (`searchCategories` + `search-provider`), project view pane projection, Run Anything prefix, `fileTemplates` with `fileName`/variables, dialogs/web tabs for rich forms, `code-lenses`/`gutter-actions`/`hover-actions`, and `net:ask` + `secrets` for runtime Maven metadata fetch in `ConfigureAmperFix`.
