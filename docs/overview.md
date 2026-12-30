# Kotlin Toolchain for OpenIDEA — Overview

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that mirrors the
editing experience of the official JetBrains **Kotlin Toolchain** plugin for
projects using the declarative build (`project.yaml` / `module.yaml` /
`libs.versions.toml`). A thin CLI wrapper: compilation, tests and build
diagnostics come from the Kotlin Toolchain CLI (`kotlin`) subprocess.

Requires an OpenIDEA host with plugin API `^1.27` (v0.1.64+); OpenIDEA
v0.1.62 and older disables the plugin. Plugin id: `springeye.kotlin-toolchain`.

## Highlights

- **Schema-aware YAML editing** — completion, hover docs, navigation and
  rename for `project.yaml` / `module.yaml` / `libs.versions.toml`.
- **Diagnostics & quick fixes** — structural validation plus official
  refactoring actions (catalog ↔ Maven, template refactoring).
- **Run & test** — per-module configurations with web form editors and
  Compose Hot-Reload for `jvm/app`.
- **New Project wizard** — the official `kotlin` CLI 0.15.0 templates inside
  OpenIDEA.
- **Full CLI surface** — every `kotlin` command available as an IDE entry
  point, from `Build` to `Generate Keystore`.
- **Add libraries from klibs.io** — a plugin-only feature (not in the official
  plugin or CLI): search klibs.io and add the chosen dependency to `module.yaml`
  or `libs.versions.toml`.
- **Outdated dependency hints and upgrades** — a plugin-only feature: inline
  `↑ x.y.z` hints, one-click **Upgrade to x.y.z** actions, a batch upgrade
  command, and a status bar item that scans the project and shows the count.
- **CLI release update check and wrapper upgrade** — a plugin-only feature:
  a background check on project open (24-hour cache), a notification with
  **Open release** and **Update wrapper** buttons that rewrite `kotlin.bat` /
  `kotlin` with the new version pin and sha256, and a **CLI** status bar item.
- **Dependency version conflict detection** — a plugin-only offline scan
  (**Kotlin Toolchain: Find Dependency Conflicts**) that warns when the same
  Maven library is declared with two or more different concrete versions
  across `module.yaml` / `libs.versions.toml`, with file:line locations.
- **Dependency info on hover** — a plugin-only info card on dependency
  coordinates in `module.yaml` and `libs.versions.toml` with the newest stable
  version, release date and a klibs.io link from the saved check results.
- **Project dashboard** — a plugin-only read-only editor tab with the project's
  health overview, modules, CLI and wrapper status, cached outdated dependency
  list, Project Structure sync status and offline diagnostic counts.
- **MCP tools for AI agents** — twelve tools in the IDE's built-in MCP
  server: read-only `structure`, `dependencies`, `tasks`, `checks`, `commands`,
  `outdated`, `diagnostics` and `versions`, plus confirmed execution tools
  `build`, `test`, `check` and `task`.
- **No telemetry** — network requests are read-only and run only when you
  explicitly trigger the wrapper version fetch, the klibs.io search, or a
  dependency update check, plus the CLI update check on project open (24-hour
  cache), manual checks and the MCP `versions` tool (which uses the same cache
  and only asks for missing or expired entries).

## Editing

### Completion

- **Schema completion** for `module.yaml` / `project.yaml` keys, driven by
  schema data generated from the upstream JetBrains schema sources: hidden
  keys, platform and product-type gating, `Since` version gating, and
  already-written-key exclusion.
- **Reference completion** for `$libs.*` / `$catalog.*` catalog references
  with Gradle alias normalization (`-`/`_`/`.` fold into segment separators).

### Hover & inlay hints

- **Hover documentation** — schema KDoc for keys in `module.yaml`,
  `project.yaml` and `plugin.yaml` (including the plugin-only `tasks` / `checks`
  / `commands` / `generated` keys and task registration keys), official
  descriptions for enum values, module name/type/description for `//module`
  references, parsed `group:artifact:version` plus the catalog definition line
  for catalog references, and a dependency info card on dependency coordinates
  (see below). The explicit Quick Documentation popup (F1) is a separate host
  surface that the plugin API does not expose; documentation stays on hover.
- **Inlay hints** — resolved `group:artifact:version` for catalog references
  and product platform expansion; `/* 1.0 → 1.1 */` version-upgrade arrows
  when the versions catalog declares a newer version of the same artifact;
  `↑ x.y.z` hints after outdated dependency versions (see below).

### Navigation & rename

- **Go-to-definition** for catalog references (`$libs.*`, `$catalog.*`),
  `//path` module references, and `apply` template files, from YAML files.
- **Kotlin sources** — go-to-definition via the host language server when the
  optional `code.semantics` grant is present (built-in single-file fallback
  otherwise).
- **Rename** — cross-file rename of `libs.versions.toml` catalog keys.

### Add libraries from klibs.io (plugin-only)

This feature is added by this plugin: neither the official plugin nor the
Kotlin Toolchain CLI has a klibs.io search.

- **Code action**: **Add library from klibs.io…** in a dependency list of
  `module.yaml` (the list under the cursor is used, else the first dependency
  list; a missing list is created at the end of the file) and inside the
  `[libraries]` section of `libs.versions.toml` (a new
  `name = { module = "group:artifact", version = "x.y.z" }` entry is appended
  and the notification shows the `$libs.…` reference to use in `module.yaml`).
  Resolving the action shows a notification with a **Search klibs.io** button
  that starts the same search for that file.
- **Editor right-click menu**: in `module.yaml` or `libs.versions.toml`, choose
  **Kotlin Toolchain: Add Library from klibs.io** from the editor context menu
  to start the search directly from the command context and write to that file;
  no notification step is involved.
- **Command**: **Kotlin Toolchain: Add Library from klibs.io** asks for an
  optional platform filter and a keyword, writes to the focused `module.yaml`
  or `libs.versions.toml`, and otherwise lets you pick a module from the
  project. Its default shortcut is `Ctrl+Alt+G` (`Meta+Alt+G` on macOS); you
  can rebind it in Settings › Keymap.
- **Flow**: search projects (name, description, platforms, latest stable
  version, license, stars) → pick the library → pick a package when there is
  more than one → pick a version (the latest stable release is listed first) →
  insert the dependency. `module.yaml` scene searches use the module's
  `product.platforms` as the klibs.io platform filter; the command offers a
  platform picker. Before you type, the picker lists your recent searches (up
  to 10, newest first, labelled **Recent search: …**); choosing one searches
  that term again and shows its results right away. Recent searches are kept
  in plugin storage and updated after a successful search, with no extra
  permission. Line endings (CRLF/LF) and existing dependency indentation
  are preserved.
- **Permission and failures**: needs the optional `net:api.klibs.io` grant.
  Without it the feature stays disabled and the notification points at the
  plugin permissions settings; network errors, timeouts and empty results show
  a notification with an **Open klibs.io** button and never block the editor.
  Search requests are read-only and only run from these user-triggered entry
  points, never in completion, diagnostics or background paths.

### Outdated dependency hints and upgrades (plugin-only)

This feature is added by this plugin: neither the official plugin nor the
Kotlin Toolchain CLI checks for newer library releases.

- **Inline hints and quick fix**: `module.yaml` literal `group:artifact:version`
  dependency coordinates, `module.yaml` catalog references (`$libs.…` and
  `$catalog.…`, resolved through the project's `libs.versions.toml`
  `[libraries]` and `version.ref` entries) and `libs.versions.toml`
  `[versions]` entries that are older than the latest stable release show
  `↑ x.y.z` after the version or reference (every reference line of the same
  key gets its own hint). Put the cursor on that line and choose
  **Upgrade to x.y.z** from Alt+Enter; for a catalog reference this updates
  the matching `[versions]` entry in `libs.versions.toml`. References that do
  not resolve to a versioned TOML library (such as built-in `$compose.…`
  aliases) are skipped silently. Pre-release current versions, entries equal
  to the latest stable release and entries that are already newer show
  nothing. Problems stay out of the Problems view.
- **Batch upgrade**: right-click in `module.yaml` or `libs.versions.toml` and
  choose **Kotlin Toolchain: Upgrade Outdated Dependencies** (also a command)
  to upgrade every outdated entry in the current file. Catalog references in
  `module.yaml` edit the corresponding `libs.versions.toml` `[versions]`
  entries; because that affects every module referencing the key, a
  confirmation dialog lists the version keys (`key → x.y.z`) and notes the
  shared effect first, and cancelling leaves every file unchanged.
- **Status bar and manual check**: the **Dependencies** status bar item scans
  the whole project when clicked and then shows `⚠ N` or a neutral state.
  **Kotlin Toolchain: Check Outdated Dependencies** forces a refresh of the
  focused config file (or the whole project when no config file is focused).
  Both manual checks send a short notification with the total and up to three
  outdated modules, or an "all dependencies are up to date" confirmation when
  nothing is outdated. The count includes catalog references in `module.yaml`
  (deduplicated by module in the notification text).
- **Dependency info on hover**: hovering a dependency coordinate shows a
  small info card with the newest stable version and its release date from the
  saved check results, plus an **Open on klibs.io** link. It covers literal
  `group:artifact:version` entries and `$libs.…` / `$catalog.…` references in
  `module.yaml`, and `[libraries]` / `[versions]` entries in
  `libs.versions.toml`. Hovering only reads the saved cache and never makes a
  network request; when nothing is cached yet, the card shows just the
  klibs.io link.
- **Cache and network**: comparison results are cached in `storage` for 24
  hours. Opening, focusing or saving a config file checks only missing or
  expired entries, one request at a time, in a background task; it notifies
  only when a module not yet reminded appears, so reopening the same file
  stays quiet. Failures are silent and leave no state behind. Completion,
  diagnostics, inlay hints, hover cards and quick fixes only read the cache.
  Needs `net:api.klibs.io`.

### CLI release update check and wrapper upgrade (plugin-only)

This feature is added by this plugin: the official plugin does not notify
about newer CLI releases or rewrite existing wrapper scripts.

- **Automatic check**: when a project's config file opens (or a restored tab
  gains focus), the plugin compares the project's pinned CLI version with the
  newest stable version on the distribution channel behind the existing
  optional `net:cache-redirector.jetbrains.com` grant and its 307 redirect
  target `net:artifacts-caching-proxy.aws.intellij.net` (the request can be
  redirected to that JetBrains AWS artifact cache proxy; the host checks the
  redirect target domain separately). Results are cached in
  `storage` for 24 hours; a fresh cache makes no request. If a check fails, a
  warning shows a short reason once, and consecutive failures stay quiet until
  a later check succeeds. Only a strictly newer stable version notifies (once
  per version per plugin process); equal or older versions stay quiet.
- **Notification and one-click upgrade**: the notification names the current
  and latest version and carries **Open release** (opens
  <https://github.com/JetBrains/kotlin-toolchain/releases>) and **Update
  wrapper** buttons. **Update wrapper** fetches the new release's dist sha256
  from the same Maven channel, asks for confirmation listing old → new and the
  two files (`kotlin.bat`, `kotlin`), and then rewrites both scripts from the
  plugin-side templates (`.bat` stays CRLF, `kotlin` stays LF) with the new
  version pin and sha256. Cancelling changes nothing; the files can be reverted
  with git. Files named `kotlin.bat` / `kotlin` that are not Kotlin Toolchain
  wrappers are never overwritten.
- **Status bar and manual check**: the **CLI** status bar item shows the
  current pinned version (`CLI 0.15.0`) or the available update (`⚠ 0.16.0`)
  and runs a forced refresh when clicked. **Kotlin Toolchain: Check CLI
  Update** also forces a refresh (bypassing the 24-hour cache) and always shows
  a result, including a failure with a short reason; **Kotlin Toolchain:
  Update Wrapper Scripts** runs the upgrade directly. Without the
  `net:cache-redirector.jetbrains.com` grant (or its redirect target
  `net:artifacts-caching-proxy.aws.intellij.net`) the check reports the
  failure reason and the upgrade reports that it could not fetch the release.

### Project Structure sync

- **Automatic apply**: the IDE's Project Structure view shows the Kotlin
  Toolchain model (source/test roots, module-to-module dependencies and, when
  the optional `build.read` grant is given, module JDKs). It is applied when a
  config file opens or gains focus (including a config tab the IDE restored
  after a restart) and refreshed 2 seconds after each `project.yaml` /
  `module.yaml` save. External libraries are not listed because their jar files
  only exist after a build.
- **Notifications and manual sync**: every sync that applies changes shows a
  notification with the module and source-root counts; an automatic refresh
  that finds nothing changed stays silent. **Kotlin Toolchain: Sync Project
  Structure** always shows a result: success counts with **Sync again**,
  "already up to date", a clear "nothing was applied" message outside Kotlin
  Toolchain projects, or the failure reason. The command is also offered by
  the header sync button and module action menu in the **Kotlin Modules**
  view, or by right-clicking a single directory in the project view.
- **Status bar (plugin-only)**: a **Sync** status bar item shows `Sync <N>`
  (N = number of modules) with the sync state in its tooltip; clicking it runs
  **Kotlin Toolchain: Sync Project Structure**. A failed sync changes the item
  to `⚠ Sync` and puts the reason in the tooltip; projects without a root
  `project.yaml` or `module.yaml` hide the item.

## Diagnostics & quick fixes

- **Structural YAML validation**: unknown-key, missing-product,
  invalid-product-type, bad-dependency and related checks, with quick-fixes.
- **Kotlin syntax diagnostics** (plugin-only offline fallback; the official
  plugin leaves Kotlin syntax to Kotlin support): for `.kt` files an unclosed
  `/* ... */` block comment, an unclosed string literal (a normal string left
  open at end of line, or a `"""` raw string left open at end of file), an
  unclosed `'...'` character literal, and unbalanced `()[]{}` brackets are
  reported as Errors, and a repeated unindented top-level `class` /
  `interface` / `object` / `fun` declaration as a Warning.
  Block comments may nest; markers and brackets inside line comments, strings,
  char literals and multi-line raw strings are ignored, string templates
  `${...}` are balanced as code, and function overloads with different
  parameter lists are not reported. The check is purely lexical and line-level,
  so it is not a full compiler semantic analysis; no network access or extra
  permission is needed.
- **`kotlin build` diagnostics**: output parsed into per-file editor
  diagnostics via the `Show Problems` command; console `file:line:col` links
  open the location.
- **Quick fixes**: nearest-key rename, product fixes, and bad-dependency
  repairs.
- **Official refactoring surface**: catalog ↔ Maven coordinate conversion
  (extract / inline), template refactoring (move a section into an applied
  template; inline a template section or element into every referencing
  module), and dangling `apply` reference repairs.

## Before-commit check

- **Where**: the commit window's **Commit Options** (the gear next to Commit)
  lists **Kotlin Toolchain: kotlin check**, on by default.
- **What runs**: when you commit in a Kotlin Toolchain project (a root
  `project.yaml` or `module.yaml`), the plugin runs `kotlin check` for the
  whole project in a cancellable background task and streams its output. In
  other projects the check passes without starting the CLI.
- **What you see**: a passing check adds nothing. A failing check lists the
  CLI's errors in the commit panel; boxed diagnostics and `path:line:col`
  lines become problems with a link that opens the file at the reported line,
  and output without recognizable locations falls back to the exit code plus
  the end of the output. A cancelled check or one that runs longer than 10
  minutes says so; a check that cannot start or whose output cannot be read
  shows "The check could not run" with the reason.
- **Commit behavior**: problems stop the commit until you change it or choose
  **Commit Anyway** (the IDE's rule for plugin before-commit checks). The host
  has no warning-only mode and no per-file trigger filter for plugin checks;
  turn the check off in **Commit Options** when you do not want it. The whole
  project is checked on every commit in a Kotlin Toolchain project.
- **Permission**: needs the required `vcs.read` permission, which the IDE
  requires for a `commitChecks` declaration and when running it. Updating
  from 0.1.10 asks you to review the plugin's permissions once.

## Run and test

- **Per-module configurations** `kotlin run` / `kotlin test` exported from
  `project.yaml` / `module.yaml` (library modules are excluded from run, per
  the official plugin behavior). Run configurations invoke
  `kotlin run -m <module>`; test configurations invoke
  `kotlin test -m <module>`.
- **Typed by platform**: Android, iOS, JVM, macOS, Linux, Windows, Wasm JS,
  JS, plus a generic `Kotlin Module` type — with a per-platform icon and a
  plugin-managed command line. Compose-enabled `jvm/app` modules additionally
  get a Compose Hot-Reload entry.
- **Form editors**: a web-based form editor for each configuration type.

## MCP tools (AI agents)

When the IDE's built-in MCP server is on, the plugin adds twelve tools to it
(shown as `springeye_kotlin_toolchain__<name>`):

- `structure` (read-only) — lists the project's modules: id, folder, product type and target platforms.
- `dependencies` (read-only) — returns the dependency tree text of one module (`module` argument) or of every module when it is omitted; runs `kotlin show dependencies -m <module>` or `--all-modules`.
- `tasks` (read-only) — lists the task names of the project's task graph by running `kotlin show tasks` (no options, no arguments); the names the `task` tool accepts come from this list.
- `checks` (read-only) — lists the checks available in the project (or one module with `module`) by running `kotlin show checks`; it reports which checks exist and never runs any check.
- `commands` (read-only) — lists the custom commands defined in the project (or one module with `module`) by running `kotlin show commands`; it only lists the definitions and never runs any command.
- `outdated` (read-only) — reports the saved results of the latest outdated-dependency check for the current project, from local plugin storage (each project saves results only for the libraries it references, so one project never sees another project's results); it never accesses the network and, when the current project has not been checked yet, points at the IDE command **Kotlin Toolchain: Check Outdated Dependencies**.
- `diagnostics` (read-only) — validates `project.yaml` and every `module.yaml` offline (the same offline rules the editor diagnostics use) and reports each problem with file, line and severity; no CLI run, no network.
- `build` — runs `kotlin build` (the whole project, or one module with `module`), waits for completion, and returns the exit code plus the last 50 lines of stdout and stderr.
- `test` — the same for `kotlin test` (the whole project, or one module with `module`).
- `task` — runs one or more build or test task names with `kotlin task <names...>` (task names come from `kotlin show tasks`, for example `:app:compileJvm`) and returns the exit code plus the last 50 lines of output. Only the known build/test task names are allowed; anything else — including launching the app (`runJvm`) and publishing or deployment tasks — is rejected; to publish, use the IDE's **Kotlin Toolchain: Publish** command, which asks you to confirm the target repository.
- `check` — runs `kotlin check` (the whole project, or one module with `module`) and returns the exit code plus the last 50 lines of output, with the same confirmation, trusted-project and cancellation behavior as `build`/`test`.
- `versions` (read-only) — reports the CLI version the project uses (the wrapper pin, or the CLI probe fallback) and the newest stable release. A fresh 24-hour cache makes no request; when the cache is missing or expired it uses the same bounded metadata check as the CLI update check and reports the reason if it fails.

How calls run: the plugin's existing permissions apply; the MCP server grants
no extra permissions and no new plugin permission is declared. `build`, `test`,
`check` and `task` are writing tools (`readOnly = false`) with confirmation
(`destructive = true`): they are hidden and refused in Restricted Mode, need a
trusted project, and ask for confirmation in the project window before running
(the IDE setting to run tools without confirmation skips the dialog; a call
with no window to ask fails). `structure`, `dependencies`, `tasks`, `outdated`,
`diagnostics` and `versions` are read-only and stay available in Restricted
Mode. Arguments are checked against
per-tool JSON schemas; invalid input gets a message naming the expected value.
`build`, `test`, `check` and `task` run in a cancellable background task,
stream progress, stop after 30 minutes, and stop the CLI process when the MCP
client cancels the call. Output is plain text; errors explain the cause (not a Kotlin
Toolchain project, unknown module with the list of module ids, missing CLI
permission, CLI exit code and the end of its output, unavailable latest
version). No tool writes source or configuration files, deletes, publishes, or
upgrades wrappers.

## Search Everywhere

- **Entry**: open Search Everywhere (double Shift) and switch to the
  **Kotlin Toolchain** tab (category id `kotlin-toolchain`).
- **Five result kinds**, searched in this order with case-insensitive
  substring matching, each jumping straight to its target:
  - **Modules** — the module's `module.yaml` (at the `product:` line when present).
  - **Catalog keys** — the first place the key is referenced; when nothing
    references it yet, falls back to the root `module.yaml`.
  - **Dependency lines** — the dependency line in `module.yaml`.
  - **Run / test tasks** — every exported run and test configuration;
    selecting one runs it (for example the run configuration `kt-jvm.app.run`).
    The query phase only reads files and starts no process.
  - **mainClass candidates** — the `fun main` / `public static void main`
    declaration line in the source file.
- **Empty query** — shows module suggestions only first (up to 50); typing
  filters all five kinds as you type.

## Project wizard and project views

### New Project wizard (OpenIDEA 0.1.61+)

- **"Kotlin (Toolchain)"** entry in Welcome / File › New Project › Kotlin,
  mirroring the official `kotlin` CLI 0.15.0 flow: the parameterized Kotlin
  Multiplatform application (a checkbox per target platform — Android, iOS,
  Desktop, Web, Server — the same five `--target-platform` accepts, driving
  the module layout, the `app/` grouping and the `core` module exactly as
  the CLI writes them) plus the four CLI templates: JVM console application,
  Kotlin Multiplatform library, Ktor server application, and Spring Boot
  application.
- **Official template contents** (verified file-for-file against CLI 0.15.0
  output across 13 generation combinations), a JDK picker, and a Project id
  field with the CLI's validation pattern. Declared via
  `[[contributes.projectGenerators]]`; runs no program and needs no
  capabilities.
- **Full text output**: every generated text file, including the iOS Xcode
  project, is produced; launcher icon PNGs and the iOS asset-catalog images
  are the only omissions.

### Generate module skeleton

- **Right-click a module directory** in the project view (with an existing
  `module.yaml`) and choose **Kotlin Toolchain: Generate Module Skeleton**.
  The command walks up from the selected path to the nearest `module.yaml`
  inside the project and fills in the minimal runnable source set for that
  module type: JVM console application, Ktor server (`settings.ktor`),
  Spring Boot (`settings.springBoot`), KMP library (per declared
  `platforms`), Android app, iOS app, and Wasm JS app.
- **Same template text as the CLI** — every generated file comes from the
  CLI 0.15.0 template bodies used by the New Project wizard. Existing files
  are never overwritten; the result notification lists added files, skipped
  files, and what was merged into `module.yaml`.
- **module.yaml completion** — for Ktor, Spring Boot and Android modules the
  missing `settings` entries and `dependencies` / `test-dependencies` items
  are inserted into the existing `module.yaml` textually, keeping the user's
  existing values, comments and order. KMP platforms without a template
  actual file are reported in the notification; `jvm/lib` and platform-less
  `kmp/lib` modules get placeholder `src/` and `test/` folders; product
  types without a template show a "not supported yet" notice.

### Kotlin Modules tool window

The tool window has one tab per view — **Kotlin Modules** (the default tab),
**Kotlin Dependencies** and **Kotlin Show** — so the right sidebar shows a
single Kotlin Toolchain icon. All views share one view group, so the tab bar
replaces the tool window title and switching between them takes one click on
a tab.

- **Module page**: the header shows the module count, a **Sync Project
  Structure** button and a refresh icon; Applications and Libraries groups
  list module cards colored by product type (product badge and platform
  chips). An empty project shows a state card instead of a blank page.
- **Open and actions**: click a module card to open its `module.yaml` docked
  at its `product` line; the per-module action menu offers **Show Dependency
  Tree**, **Sync Project Structure**, **Show Modules (View)** and **Show Tasks
  (View)**.
- **Dependencies** (`$libs.*` / `$catalog.*`): each module expands in place
  without a full page redraw and shows its catalog references with resolved
  Maven coordinates; the expanded state is persisted.

### Dependency tree view

- **Open from the command palette or a module**: **Kotlin Toolchain: Show
  Dependency Tree** switches to the **Kotlin Dependencies** tab of the
  **Kotlin Modules** tool window for the whole project (`kotlin show
  dependencies --all-modules`); the header badge shows the query scope and
  the status pill shows the CLI command. Use the **Show Dependency Tree**
  action on a module in the **Kotlin Modules** view to show only that module
  (`kotlin show dependencies -m <module>`). Click the **Kotlin Modules** tab
  to return to the module view.
- **Layout**: module cards come first, then one block per resolution scope
  with colored badges (`main` / `test`, `COMPILE` / `RUNTIME`, platforms such
  as `[jvm]`), and under each scope the dependency levels as printed by the
  CLI in flat rows with colored guide lines and library icons; versions are
  shown muted in monospace. Warnings and other lines outside the dependency
  tree stay visible in a collapsible **Messages** card, and lines inside a
  scope that cannot be parsed are kept as raw rows instead of being dropped.
  Modules, scopes and tree nodes collapse locally and remember their state.
- **Refresh, cancellation and errors**: the header refresh button runs
  `kotlin show dependencies` again; the CLI run shows a progress item you can
  cancel; a non-zero exit, timeout or missing program shows an error
  notification with the reason and an error card with the CLI output plus a
  Retry button. Running the command clears the old result and runs the CLI
  again; reopening the view reuses the last result, and the refresh button
  reruns it. Saving `project.yaml` or `module.yaml` clears the cached result.
  No new permission is needed (`process:kotlin` and `storage` already exist).

### Kotlin Show view

The **Kotlin Show** tab shows the structured output of `kotlin show` as a
tree, next to the log-tab wrappers (`Kotlin Toolchain: Show Modules` etc.)
that print the raw CLI output. No new permission is needed.

- **Open**: run **Kotlin Toolchain: Show Modules (View)**, **Show Tasks
  (View)**, **Show Dependencies (View)**, **Show Settings (View)**,
  **Show Checks (View)** or **Show Custom Commands (View)** from the
  command palette; the command switches to the Kotlin Show tab with that
  report. The modules and tasks views are also offered by the module
  action menu in the **Kotlin Modules** view.
- **Six reports**: modules (name, type and short description per module;
  double-click a module row to open its `module.yaml`), tasks (each task
  with its dependencies as children; each row has a **Run** button that
  runs `kotlin task <task>` in a log tab), the dependency graph (grouped by module
  and resolution scope, same layout as the dependency tree view), the
  effective settings of every module, the available checks and the custom
  commands (a "no custom commands" note when there are none).
- **Switch and refresh**: the toolbar **Modules** / **Tasks** /
  **Dependencies** / **Settings** / **Checks** / **Commands** buttons
  switch the report in place; **Refresh** runs the CLI again for the
  current report only. Each report is cached on its own, so switching
  tabs shows it instantly. Opening a report for the first time (or
  Refresh) shows a loading note while the CLI runs in the background,
  and the view fills in automatically when it finishes — switching is
  never blocked. Saving `project.yaml` / `module.yaml` invalidates all
  reports. A failed or empty CLI run shows an error node instead of a
  blank view.

### Project dashboard (plugin-only)

This feature is added by this plugin: the official plugin has no project
dashboard.

- **Open**: run **Kotlin Toolchain: Project Dashboard** from the command
  palette to open a `Kotlin Toolchain Dashboard` editor tab; running the
  command again focuses the existing tab.
- **What it shows**: an overview with the number of modules, the CLI version
  pinned by the wrapper scripts (`kotlin` / `kotlin.bat`) and the latest
  stable release from the saved CLI update cache (or "not checked"), the
  wrapper script status and the number of outdated dependencies from the saved
  dependency check results; a module table (module id, folder, product type,
  platforms); the outdated dependency list (module or catalog entry, current
  version → latest stable version — clicking a row opens the editable
  version entry, the `libs.versions.toml` `[versions]` entry for a catalog
  reference or the `module.yaml` dependency line); the Project Structure sync
  status of this project (pending / synced with its module count / failed
  with the reason, or "no sync record yet" for a project never synced in this
  IDE session); offline diagnostic counts for `project.yaml` and every
  `module.yaml` (error / warning split, with the first issues listed —
  clicking an issue opens the file at that line); and the offline dependency
  version conflict count (each conflicting `group:artifact` with its versions
  and file:line locations — clicking a row opens the conflict location).
  Clicking a module row opens its `module.yaml` at the `product` line.
- **Actions**: the buttons run the matching existing commands only when you
  click them — **Sync Project Structure** (the `kt-sync-structure` sync, with
  its usual result notification), **Check CLI Update** (the forced
  `kt-check-cli-update` check, which may access the network), **Update
  Wrapper Scripts** (enabled when the cached check shows a newer stable CLI;
  runs the `kt-update-wrapper` rewrite of `kotlin` / `kotlin.bat` after its
  confirm dialog — cancelling leaves the files untouched), **Open Module
  Tree**, **Open Dependency Tree** and **Open Kotlin Show** (bring the tool
  window tabs to the front). After an action the page refreshes so the sync
  status and the CLI cache follow; a failed or cancelled action is reported,
  never silent.
- **Read-only and refresh**: **Refresh** rebuilds the page from local project
  files and saved results; it never accesses the network, runs the CLI or
  changes files. The page follows the IDE theme and speaks English or Chinese
  according to the IDE language. No new permission is needed.

### Project tree icons

- **Amper config files** (`module.yaml`, `project.yaml`, `plugin.yaml`,
  `*.module-template.yaml`) carry the Kotlin Toolchain logo; module
  directories show their platform icon; library/unknown-product directories
  and the Kotlin Modules tool window (both of its tabs) carry the official
  brand triangle logo.
- **Project structure icons** — the project root, folders that contain
  modules, module source and test roots (`src`, `test`, `src@<platform>`,
  `test@<platform>`) and Android `res` folders show matching icons. The
  official plugin also bolds module, root and grouping folder names and clears
  the location string; the plugin API has no project-tree text-style or
  location API, and badges/notes are not used because they would add text the
  official plugin does not show.

## CLI commands

| Command | What it does |
| --- | --- |
| Build | Build the project, with the official `-m`/`-p`/`-v` option table. |
| Check | Run build checks. |
| Clean | Remove build outputs. |
| Package | Package the project. |
| Publish | Publish the project. |
| Init From Template | Initialize a project from a template. |
| New Project | Create a new project. |
| New Module | Create a module: pick one of the seven official New File templates (JVM Application, Desktop, Android, KMP Library, JVM Library, iOS, Custom), enter the module directory relative to the project root (created automatically when missing; right-clicking a single directory in the project view prefills it), then the plugin writes `module.yaml` (never overwriting an existing one), registers the module as a `//dir` entry in `project.yaml` when one exists, and generates the minimal source skeleton for supported module types (unsupported types are announced and the manifest steps still complete). |
| Generate Module Skeleton | Project-view right-click on a module directory: fill in the minimal CLI-template source files for its module type without overwriting existing files, and merge missing settings/dependencies into `module.yaml` (Ktor / Spring Boot / Android). |
| Add Library from klibs.io (plugin-only) | Search klibs.io and add the chosen library to the focused `module.yaml` or `libs.versions.toml` (or a picked module). Needs `net:api.klibs.io`. |
| Check Outdated Dependencies (plugin-only) | Force-refresh the focused `module.yaml` / `libs.versions.toml` (or the whole project when none is focused) and report outdated dependency versions. Needs `net:api.klibs.io`. |
| Check Outdated Dependencies (Whole Project, plugin-only) | Status bar click entry: scan the whole project and update the status bar count. Needs `net:api.klibs.io`. |
| Find Dependency Conflicts (plugin-only) | Offline static scan of `module.yaml` / `libs.versions.toml`: warns when the same Maven library is declared with two or more different concrete versions (catalog references resolved through `[versions]`; dynamic/range versions and built-in aliases skipped; no transitive resolution). No network, no CLI. |
| Upgrade Outdated Dependencies (plugin-only) | Upgrade every outdated entry in the current `module.yaml` / `libs.versions.toml` from the cached latest stable versions. |
| Check CLI Update (plugin-only) | Force-refresh the latest CLI release from the distribution channel (bypasses the 24-hour cache) and report whether the project's wrapper is current. The status bar **CLI** item runs this command. |
| Update Wrapper Scripts (plugin-only) | Rewrite the project's `kotlin.bat` and `kotlin` with the latest stable CLI version pin and dist sha256 after confirmation. |
| Project Dashboard (plugin-only) | Open the read-only project health dashboard editor tab (modules, CLI and wrapper status, cached outdated dependencies, Project Structure sync status, offline diagnostic counts); Refresh reads local files and cached results only, the buttons run the matching commands on click. |
| Sync Project Structure | Rebuild and apply the Kotlin Toolchain model to the IDE's Project Structure view; the **Sync** status bar item runs this command. |
| Convert Project | Convert a project, with the official `--pom` / `--overwrite-existing` / `--enable-compatibility-plugins` options. |
| Jaeger | Jaeger tracing, with the official `--open-browser` / `--preload-existing-traces` / `--jaeger-port` / `--jaeger-version` option table. |
| Generate Keystore | `kotlin tool generate-keystore` with all six official options; passwords are passed straight to the CLI process and never stored by the plugin. |
| Run Task | The hidden `kotlin task` command with repeatable task names. |
| Run / Test | Run or test with the full official option tables (`-m`/`-p`/`-d`/`-v`, `--main-class`, `--jvm-args`, `--port`, `--include-classes`/`--exclude-classes`, `--include-tag`/`--exclude-tag`, `--format`, ...). |
| Show Modules / Settings / Dependencies / Tasks / Checks / Custom Commands | The six `kotlin show` reports, each opening a log tab with its official option table. |
| Show Dependency Tree | Open the graphical **Kotlin Dependencies** tab of the Kotlin Modules tool window for the whole project or one module picked from the Kotlin Modules view (see the dependency tree view section above); runs `kotlin show dependencies`. |
| Show Modules (View) / Show Tasks (View) / Show Dependencies (View) / Show Settings (View) / Show Checks (View) / Show Custom Commands (View) | Open the **Kotlin Show** tab of the Kotlin Modules tool window with the matching `kotlin show` report as a tree (all six reports; see the Kotlin Show view section above). |
| Custom commands | Run custom `kotlin do` commands. |
| Install Kotlin LSP | Semi-automatic JetBrains Kotlin LSP installation. |
| Quick run/test (editor & project-view menus) | Run or test the current module straight from the right-click menu. |
| Show Problems | Diagnostic entry point that parses `kotlin build` output into editor diagnostics (see above). |

## Permissions

Required: `project.read`, `project.write`, `project.structure`,
`process:kotlin`, `events`, `storage`, `vcs.read` (before-commit check).
Optional: `build.read` (module JDKs in
Project Structure), `code.semantics` (host language server for Kotlin
sources), `process:powershell` (semi-automatic Kotlin LSP download performed
by the host on the user's behalf), `net:cache-redirector.jetbrains.com`
(wrapper version fetch, CLI update checks with a 24-hour cache and manual
refresh, wrapper upgrade), `net:artifacts-caching-proxy.aws.intellij.net`
(307 redirect target of the JetBrains distribution mirror for the same
requests) and `net:api.klibs.io` (klibs.io library search and
outdated dependency checks, including the background check when config files
open, focus or save). Network requests are read-only; there is no telemetry.
The MCP tools reuse these permissions and declare none of their own; the
`versions` tool reads the same 24-hour CLI update cache and, when it is
missing or expired, uses the same automatic metadata GET. The New Project
generator derives no capabilities.

## Screenshots & demo

Screenshots (New Project wizard, YAML completion, the Kotlin Modules tool
window, diagnostics and quick fixes) live in the repository README:
<https://github.com/springeye/kotlin-toolchain#screenshots>

## Trademarks

This is an unofficial community plugin, not affiliated with, endorsed by, or
connected to JetBrains s.r.o. in any way. JetBrains, IntelliJ IDEA, and
Kotlin are trademarks of JetBrains s.r.o. Brand graphics are used under the
upstream Apache-2.0 license with attribution; see the repository
[NOTICE](https://github.com/springeye/kotlin-toolchain/blob/main/NOTICE).
