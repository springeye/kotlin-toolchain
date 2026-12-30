# Kotlin Toolchain for OpenIDEA

[![CI](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml/badge.svg)](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml)

**English** | [简体中文](README.zh-CN.md)

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that mirrors the
editing experience of the official JetBrains **Kotlin Toolchain** plugin:
it recognizes Kotlin projects built with the Kotlin Toolchain (declarative
build, `project.yaml` / `module.yaml` / `libs.versions.toml`) and provides YAML
completion, navigation, diagnostics, hover documentation, inlay hints,
rename, per-module run/test configurations, and Kotlin Toolchain CLI command
integration.

The plugin is a **thin CLI wrapper**: compilation, test execution and build
diagnostics come from the Kotlin Toolchain CLI (`kotlin`) subprocess; the
plugin itself does no compiler integration (see
[ADR 0001](docs/adr/0001-thin-cli-wrapper.md)).

## Features

### Writing YAML

- **Completion** — schema-aware key completion for `module.yaml` / `project.yaml` (including `test-<key>` / `<key>@<platform>` modifier variants for top-level `dependencies` and `settings`), `//dir` module-directory completion in `project.yaml`'s `modules` list, `settings.jvm.mainClass` Kotlin file-facade completion (`fun main` scan of `src` / `src@jvm`), plus `$libs.*` / `$catalog.*` reference completion. Nested dot-joined property lookups (e.g. `settings.compose.resources`), `@Shorthand` scalar values and `@KnownIntValues` suggestions are included; nested items are sort-deprioritized below direct keys. `plugin.yaml` and mixed-case Amper file names are recognized by the shared Amper file gate: `plugin.yaml` completes plugin top-level keys, task templates from `@TaskAction` Kotlin declarations and declared `action: !<qualifiedName>` tags, task-name references in `checks` / `commands`, `!tag` action values, plugin manifest keys (`pluginInfo` / `product.type` / `generated`), `checks` / `commands` item keys (`name` / `performedBy`), and the chosen action's parameter keys; SwiftPM `swiftPackage` / `localSwiftPackage` keys and their `path` / `repository` values complete from a cached project scan.
- **Diagnostics & quick fixes** — YAML mistakes are caught as you type, with one-click fixes (Enable Compose support, Add platforms to library, Add platforms to a module dependency, Set empty object as value); and modules missing from `project.yaml`. `plugin.yaml` gets offline schema checks (unexpected product type, missing tasks, invalid task-name references, duplicate check/command names, unknown keys, deprecated `markOutputsAs`) and folds long `action: !<qualifiedName>` tags. For `.kt` files a plugin-only syntax fallback (the official plugin leaves Kotlin syntax to Kotlin support) flags an unclosed block comment, an unclosed string or character literal, and unbalanced `()[]{}` brackets as errors, and a duplicate top-level declaration as a warning; it works offline and needs no new permission.
- **Hover & inlay hints** — key documentation on hover for `module.yaml`, `project.yaml` and `plugin.yaml`; enum values show their official descriptions; `//module` references show the module's name, type and description; catalog references show their coordinates and the catalog definition line; resolved `group:artifact:version` and version-upgrade hints inline.
- **Navigation & rename** — jump from a reference to its catalog or template definition; Find Usages works across files for `$catalog.`/`$libs.` keys, `//module` and template paths, `project.yaml` module names, and `product.type` values; renaming a reference updates every occurrence across the project.

### Running & building

- **Run / test configurations** — one per module, generated from your YAML. Test runs stream TeamCity events into the IDE test tree, with selected-test filtering mapped to `--include-classes`.
- **Build diagnostics** — `kotlin build` errors land in the editor, per file: on demand via `Show Problems` and automatically after a 2-second debounced save of config files, carrying official rule IDs and the boxed snippet's value span (unmapped messages keep `cli-forward`).
- **Check before committing** — the commit window's **Commit Options** (the gear next to Commit) lists **Kotlin Toolchain: kotlin check**, on by default. When you commit in a Kotlin Toolchain project it runs `kotlin check` for the whole project in a background task you can cancel, and lists the errors in the commit panel; errors with a location come with a link that opens the file at the reported line. A failed, cancelled, timed-out or unstartable check says why, and the commit waits until you fix the problem or choose **Commit Anyway**. Turn the check off in **Commit Options** at any time. It needs the required `vcs.read` permission (the IDE requires it for plugin before-commit checks).
- **Wrapper support** — wrapper scripts (`kotlin` / `kotlin.bat`) are recognized for pinned-CLI version hints, missing/outdated wrapper diagnostics, and a quick fix; when the optional network grant is given, the quick fix fetches the newest stable CLI release from the JetBrains distribution mirror and stamps the scripts with that version (embedded templates as fallback). When a project opens, the plugin checks the distribution channel for a newer stable CLI release in the background (results cached for 24 hours; if a check fails, a warning shows a short reason once, and consecutive failures stay quiet until a check succeeds). A newer release shows a notification with the current and latest version plus **Open release** (opens the GitHub releases page) and **Update wrapper** buttons; **Update wrapper** asks for confirmation, then rewrites `kotlin.bat` and `kotlin` with the new version pin and its Maven dist sha256 (cancelling changes nothing; git can revert the files). The **CLI** status bar item shows the current version (`CLI 0.15.0`) or the available update (`⚠ 0.16.0`) and runs a forced check when clicked; **Kotlin Toolchain: Check CLI Update** forces a refresh from the command palette and always reports the result, including failures with a short reason. Run/test configurations execute the approved `kotlin` program (you can optionally override `process:kotlin` to the project wrapper in Settings → Plugins).

### MCP tools for AI agents

When the IDE's built-in MCP server is on, AI agents can drive a Kotlin
Toolchain project through twelve tools added by this plugin. They appear in the
server's tool list as `springeye_kotlin_toolchain__<tool>`:

- `structure` (read-only) — lists the project's modules with each module's id, folder, product type and target platforms.
- `dependencies` (read-only) — shows the resolved dependency tree for one module (pass `module`), or for every module when you leave it out.
- `tasks` (read-only) — lists the task names of the project's task graph by running `kotlin show tasks`; use it to pick the task names the `task` tool accepts.
- `checks` (read-only) — lists the checks available in the project (or one module, pass `module`) by running `kotlin show checks`; it only reports which checks exist and never runs any check.
- `commands` (read-only) — lists the custom commands defined in the project (or one module, pass `module`) by running `kotlin show commands`; it only lists the defined commands and never runs any of them.
- `outdated` (read-only) — reports the saved results of the latest outdated-dependency check (each library and its newest stable release) for the current project, from local plugin storage (each project saves results only for the libraries it references, so one project never sees another project's results). It never accesses the network; when the project has not been checked yet it tells you to run **Kotlin Toolchain: Check Outdated Dependencies** in the IDE first.
- `diagnostics` (read-only) — validates `project.yaml` and every `module.yaml` offline (the same rules the editor diagnostics use) and reports each problem with its file, line and severity; it does not run the CLI.
- `build` — runs `kotlin build` for the whole project or one module and returns the exit code plus the last 50 lines of output.
- `test` — runs `kotlin test` for the whole project or one module and returns the exit code plus the last 50 lines of output.
- `task` — runs one or more build or test tasks from the project's task graph (`kotlin task <names...>`), such as `:app:compileJvm`, and returns the exit code plus the last 50 lines of output. Only the known build/test task names are allowed; anything else — including launching the app (`runJvm`) and publishing or deployment tasks — is rejected; to publish, run **Kotlin Toolchain: Publish** from the command palette, which asks you to confirm the target repository.
- `check` — runs `kotlin check` for the whole project or one module and returns the exit code plus the last 50 lines of output.
- `versions` (read-only) — reports the CLI version the project uses and the newest stable release, giving the reason when the newest release cannot be read.

`build`, `test`, `check` and `task` write build outputs and run project code,
so they only work in trusted projects and ask for your confirmation first
(unless the IDE is set to run tools without confirmation); they can be
cancelled.
Read-only tools never modify files. No tool offered to agents deletes files
or upgrades the wrapper scripts; the `task` tool additionally only runs the
known build/test task names (launching the app or publishing is rejected) —
use the IDE's **Kotlin Toolchain: Publish** command instead, which confirms
the target repository. The tools
use the permissions the plugin already requests: no new permission is needed. `versions` makes no
request while the 24-hour cache is fresh; when the cache is missing or expired
it checks the official distribution mirror with a timeout and reports failures
with a short reason.

### Managing the project

- **Add libraries from klibs.io** — a plugin-only addition (the official plugin and CLI do not have this feature). Put the cursor in a dependency list in `module.yaml` or in the `[libraries]` section of `libs.versions.toml` and choose **Add library from klibs.io…** to get a notification with a **Search klibs.io** button that starts the search for that file. You can also run **Kotlin Toolchain: Add Library from klibs.io** (default shortcut `Ctrl+Alt+G`, `Meta+Alt+G` on macOS; you can rebind it in Settings › Keymap) or right-click in a `module.yaml` or `libs.versions.toml` editor and choose **Kotlin Toolchain: Add Library from klibs.io** to start the search directly for that file. An integrated searchable picker opens: type at least two characters to search klibs.io live, see each library's description, platforms, latest stable version, license and stars, and load further pages when needed. Before you type, the picker lists your recent searches (up to 10, newest first, labelled **Recent search: …**); pick one to search that term again right away — the list is kept in local plugin storage and updates after a successful search. Pick a library, a package (picked automatically when the library has only one) and a version (the latest stable release is listed first). In `module.yaml` the chosen `group:artifact:version` line is added to the dependency list under the cursor (or the first dependency list); in `libs.versions.toml` a new entry `name = { module = "group:artifact", version = "x.y.z" }` is appended to `[libraries]` and the notification tells you the `$libs.…` reference to use in `module.yaml`. The module's platforms are used as the search filter; the command lets you pick a platform filter or use the module's platforms. Needs the optional `net:api.klibs.io` permission: search errors stay inside the picker so you can edit the query and try again (a missing permission message tells you where to grant it); failures after a library is chosen show a notification with an **Open klibs.io** button and never block the editor.
- **Outdated dependency hints and upgrades** — a plugin-only addition: out-of-date versions in `module.yaml` dependency coordinates or catalog references (`$libs.…` / `$catalog.…` resolved through the project's `libs.versions.toml`) and in the `[versions]` section of `libs.versions.toml` show an inline `↑ x.y.z` hint with the newest stable release. Put the cursor on that line and choose **Upgrade to x.y.z** (Alt+Enter; for a catalog reference this edits the matching `[versions]` entry in `libs.versions.toml`), or right-click the file and choose **Kotlin Toolchain: Upgrade Outdated Dependencies** (also a command) to upgrade every outdated entry in the current file. Upgrading catalog references from `module.yaml` asks for confirmation first, listing the version keys and warning that every module referencing a key is affected; cancelling changes nothing. The **Dependencies** status bar item scans the whole project when clicked and then shows the number of outdated entries (for example `⚠ 3`, including `module.yaml` catalog references) or a neutral state when nothing is outdated; **Kotlin Toolchain: Check Outdated Dependencies** refreshes the focused config file (or the whole project when no config file is focused). Both manual checks show a short notification with the total and up to three outdated modules, or an "all dependencies are up to date" confirmation when nothing is outdated. Results are cached for 24 hours; opening, focusing or saving a config file checks only missing or expired entries, one request at a time, and only notifies when a newly outdated module appears (reopening the same file stays quiet); failures stay quiet. Needs the optional `net:api.klibs.io` permission.
- **Dependency version conflict detection** — a plugin-only addition: run **Kotlin Toolchain: Find Dependency Conflicts** to statically compare every explicit version of the same Maven library (`group:artifact`) across the project's `module.yaml` dependency lists and `libs.versions.toml` (literal coordinates, catalog references resolved through `[libraries]`/`[versions]`, and literal `[libraries]` versions). Modules declared with two or more different concrete versions produce a warning notification listing up to five groups with each version and its file:line location; when everything agrees an info notification confirms it. Fully offline (no network, no CLI): dynamic or range versions (`1.+`, `[1,2)`, `latest.…`) and built-in aliases (`$compose.…`) cannot resolve to a single version and are skipped, and transitive dependencies are not resolved. No new permission is needed.
- **Dependency info on hover** — hover a dependency coordinate in `module.yaml` (a literal `group:artifact:version` entry or a `$libs.…` / `$catalog.…` reference) or a `[libraries]` / `[versions]` entry in `libs.versions.toml` to see the newest stable version and release date from the saved dependency check results, plus an **Open on klibs.io** link. Hovering only reads the saved results and never makes a network request; when nothing is saved yet, the card shows just the klibs.io link.
- **Project dashboard** — a plugin-only addition: run **Kotlin Toolchain: Project Dashboard** from the command palette to open a read-only editor tab with an overview (modules, the CLI version pinned by the wrapper scripts and the cached latest release, wrapper script status, outdated dependency count, the Project Structure sync status, offline diagnostic counts for `project.yaml` / `module.yaml` and the dependency version conflict count (each conflicting `group:artifact` with its versions and file:line locations; clicking a row opens the conflict location)), a module table and the cached outdated dependency list. Clicking a module row opens its `module.yaml`; clicking an outdated dependency row opens the editable version entry; **Refresh** rebuilds the page from local files and saved results without accessing the network, running the CLI or changing files; the action buttons (Sync Project Structure, Check CLI Update, Update Wrapper Scripts after confirmation, Open Module Tree / Dependency Tree / Kotlin Show) run the matching commands only when clicked. No new permission is needed.
- **Kotlin Modules tool window** — the project's modules as color-coded cards at a glance, with inline actions for opening a module, showing its dependency tree, syncing Project Structure and opening the Kotlin Show views. The same tool window has a second **Kotlin Dependencies** tab for the graphical dependency tree and a third **Kotlin Show** tab for the structured `kotlin show` reports, so the right sidebar shows a single Kotlin Toolchain icon; the module view is the default tab. When a project window opens or gains focus, the tool window prepares its data in the background, so tabs show content right away; this and refresh-after-save each have a switch in the plugin's settings page and are on by default.
- **Dependency tree view** — run **Kotlin Toolchain: Show Dependency Tree** from the command palette, or use the **Show Dependency Tree** action on a module in the **Kotlin Modules** view, to switch to the **Kotlin Dependencies** tab of the **Kotlin Modules** tool window. It shows `kotlin show dependencies` as a tree grouped by module and resolution scope, with a refresh button, cancellable progress, and an error notification when the CLI fails or times out. The command palette opens the whole project; a module's action opens just that module. Click the **Kotlin Modules** tab to return to the module view. The module view and the dependency tree both have a filter box at the top — typing narrows the tree as you go — and a single module's dependency view has a **Back to all modules** button.
- **Kotlin Show view** — run **Kotlin Toolchain: Show Modules (View)**, **Show Tasks (View)**, **Show Dependencies (View)**, **Show Settings (View)**, **Show Checks (View)** or **Show Custom Commands (View)** to open the **Kotlin Show** tab, which shows the matching `kotlin show` report as a tree — all six reports: module list (double-click a module row to open its `module.yaml`), tasks with their dependencies (each task row has a **Run** button that runs `kotlin task <task>` in a log tab), the dependency graph, effective settings per module, available checks and custom commands — with toolbar buttons to switch between the reports and a refresh button. Each report is cached on its own, so switching tabs shows it instantly; the first time a report is opened (or on Refresh, which reruns only the current report) a loading note appears while the CLI runs in the background, and the view fills in automatically when it finishes. Unlike the `Kotlin Toolchain: Show Modules`-style log commands, these open a structured view instead of raw output. The modules and tasks views are also offered by the module action menu in the **Kotlin Modules** view.
- **Tab titles for module files** — when several `module.yaml` tabs are open, each tab reads `module.yaml (<module>)` (for example `module.yaml (app)`) so you can tell modules apart at a glance; the title follows the module's `pomSettings.name` when declared, falls back to the module folder name, and updates after you save a rename. Hovering the tab explains that this is a Kotlin Toolchain module configuration. Requires OpenIDEA 0.1.63 or newer.
- **Project Structure sync** — the IDE's Project Structure view shows the Kotlin Toolchain model without any action: source/test roots, module-to-module dependencies and — when the optional `build.read` grant is given — module JDKs are applied when you first open or focus a config file — including a config file tab the IDE restored after a restart — and refreshed 2 seconds after each `project.yaml` / `module.yaml` save. Every sync that applies changes shows a result notification with the same counts (modules and source roots), whether it ran automatically or from the `Kotlin Toolchain: Sync Project Structure` command; an automatic refresh that finds nothing changed stays silent. The command stays for on-demand use and always shows a result notification: success with counts (and a "Sync again" button), "already up to date" when nothing changed, a clear "nothing was applied" message when the open project is not a Kotlin Toolchain project, or the failure reason. Known limitation: external libraries (Maven coordinates, `$catalog.*` references) are not listed in Project Structure — their jar files only exist after a build, which the offline mapping cannot assume. Module JDKs appear when the optional `build.read` grant is given: the module JDK is resolved from the JDKs the IDE knows about, and when the grant is missing or no listed JDK matches, it stays unset while the module's declared JDK version still shows as the language level. A plugin-only **Sync** status bar item shows the module count (`Sync 2`), explains the sync state in its tooltip, switches to `⚠ Sync` with the failure reason when a sync fails, and runs the same sync when clicked; projects without a root `project.yaml` or `module.yaml` hide it. The command is also offered by the header sync button and module action menu in the **Kotlin Modules** view, or by right-clicking a single directory in the project view.
- **Project icons** — platform icons per module directory, toolchain logos on config files, plus icons for the project root, grouping folders that contain modules, source/test roots (including platform variant folders) and Android `res` folders.
- **CLI commands** — Build (with the official `-m`/`-p`/`-v` option table), Check, Clean, Package, Publish (with `-m` and `--transitive`/`--non-transitive`), Convert Project, Jaeger, Generate Keystore, the hidden `kotlin task`, Run and Test with the full official option tables, the six `kotlin show` reports, and the rest of the `kotlin` CLI, callable from the IDE.

### Search Everywhere

- **Kotlin Toolchain tab** — open Search Everywhere (double Shift) and switch to the **Kotlin Toolchain** tab to find five kinds of items and go straight to them: modules (opens the module's `module.yaml`), catalog keys (jumps to the first reference of the key), dependency lines in `module.yaml`, run and test tasks (selecting one runs it — for example the run configuration `kt-jvm.app.run`), and `mainClass` candidates (jumps to the `main` declaration line in the source file). With an empty query the tab first lists modules only (up to 50); typing filters all five kinds case-insensitively in that order.

### Creating a project

- **New Project wizard** — the official CLI's five templates (Kotlin Multiplatform application, JVM console application, KMP library, Ktor server application, Spring Boot application), generated file-for-file identically.
- **New module** — run **Kotlin Toolchain: New Module** to create a module: pick one of the seven official New File templates (JVM Application, Desktop, Android, KMP Library, JVM Library, iOS, Custom), then enter the module directory relative to the project root (e.g. `feature` or `libs/shared`; it is created automatically when it does not exist yet). The command is also offered by right-clicking a single directory in the project view, which prefills the directory field. The plugin writes the module's `module.yaml` (never overwriting an existing one), registers it as a `//dir` entry in `project.yaml` when the project root has one, and fills in the minimal source skeleton for supported module types (same rule as Generate module skeleton below: existing files are kept, unsupported types just get a notice).
- **Generate module skeleton** — for a module whose `module.yaml` is already written but whose source files are missing, right-click the module directory in the project view and choose **Kotlin Toolchain: Generate Module Skeleton**. It fills in the smallest set of source files that the module type needs (JVM console app, Ktor server, Spring Boot, KMP library, Android, iOS, Wasm JS), using the CLI 0.15.0 template text. Existing files are never overwritten; a notification lists what was added or skipped. For Ktor, Spring Boot and Android it also adds the missing settings and dependency entries to `module.yaml` while keeping your existing values and order. Library modules without platforms get placeholder source and test folders; other product types currently show a "not supported yet" notice.

Every feature is covered in detail in [docs/overview.md](docs/overview.md).

## Screenshots

### New Project wizard

![New Project wizard with the Kotlin (Toolchain) generator selected](assets/screenshots/01-wizard-entry.png)

The "Kotlin (Toolchain)" generator with the Kotlin Multiplatform template and
per-platform checkboxes (Android, iOS, Desktop, Web, Server).

![A generated Kotlin Multiplatform project](assets/screenshots/03-wizard-result.png)

A freshly generated project: platform-specific app modules, `core` library,
`server`, and the pinned wrapper scripts (`kotlin` / `kotlin.bat`) at the root.

### YAML completion

![Built-in catalogue alias completion](assets/screenshots/05-completion-builtin.png)

Typing `$` in a dependency list offers the built-in catalogue aliases
(`$ktor.*`, `$compose.*`, …) with their icons and type annotations.

![Catalog reference completion](assets/screenshots/06-completion-catalog.png)

Typing `$libs.` offers the keys declared in `libs.versions.toml` alongside the
built-in aliases, with Gradle-alias normalization (dots and dashes).

### Kotlin Modules tool window

![Kotlin Modules tool window](assets/screenshots/08-module-tree.png)

A color-coded page of every module (Applications and Libraries groups,
product and platform badges), with inline actions to open a module, show
its dependency tree, sync Project Structure and open the Kotlin Show views;
module catalog references expand in place. The same tool window carries
the **Kotlin Dependencies** tab next to **Kotlin Modules**.

### Diagnostics & quick fixes

![A bad-dependency diagnostic](assets/screenshots/10-diagnostic.png)

A bare Maven coordinate in a dependency list is flagged against the CLI's
rules; resolved catalog references show their GAV inlays.

![The catalog quick fix with a live diff preview](assets/screenshots/11-quickfix.png)

The quick fix converts a bare coordinate into a catalog reference, with a
before/after preview.

![Missing wrapper diagnostic](assets/screenshots/12-wrapper-missing.png)

Without wrapper scripts at the project root the plugin reports the official
wording, "Kotlin Toolchain is not configured" — both in the Problems panel and
as a banner at the top of the file, with an "Add Kotlin wrapper scripts"
button on the banner.

![CLI version compatibility hint](assets/screenshots/13-version-older-full.png)

A wrapper pinned to an older CLI is reported against the modeled 0.15 schema,
with the fix surfaced via Alt+Enter.

Beyond the diagnostic-paired fixes above, cursor intentions cover the
official project-level fix family: removing or sorting `project.yaml`
`modules` entries, removing a redundant setting, fixing an unresolved module
path against the project module list, moving a dependency between
dependency blocks, enabling a configured plugin, publishing toggles for the
current module or a dependency, and registering the current module in
`project.yaml`. File-level operations (create `project.yaml` / a module
skeleton, rename a template file to the canonical
`*.module-template.yaml` name, inline all template usages and delete the
template) are offered atomically with one undo.

## Installation

Build or download the plugin package and load it in OpenIDEA
(`Settings › Plugins`), or link this repository directory for development:

```sh
openidea-plugin link .
```

The plugin requires an OpenIDEA host with plugin API `^1.27` (0.1.64+);
OpenIDEA 0.1.63 and older disables the plugin. The New Project wizard
generator needs the 1.24 host runtime.

## Building from source

```sh
cargo test                                # unit tests (mock host)
python scripts/extract_schema_data.py --check   # schema pipeline idempotency
openidea-plugin build .                   # -> dist/plugin.wasm
openidea-plugin check .                   # validate manifest & contributions
pwsh -File scripts/sync-install.ps1 -Install    # sync to the IDE plugin dir
```

For a full environment setup walkthrough (CLI install, proxy, local
debugging, release packaging), see
[docs/dev-environment.md](docs/dev-environment.md).

## Permissions

Declared in `plugin.toml`, requested at install time:

| Capability | Used for |
| --- | --- |
| `project.read` (required) | Reading `project.yaml` / `module.yaml` / `libs.versions.toml` and project files for completion, navigation, diagnostics, project detection |
| `project.write` (required) | Creating/modifying files inside the opened project |
| `project.structure` (required) | Contributing the Kotlin Toolchain project model (source/test roots, modules, module dependencies, and module JDKs when `build.read` is granted) to the IDE's Project Structure; the contribution lives in memory only and disappears when the plugin is disabled or uninstalled |
| `process:kotlin` (required) | Running the Kotlin Toolchain CLI subprocess (`run`, `test`, `build`, `check`, `package`, …) |
| `vcs.read` (required) | The before-commit check (`Kotlin Toolchain: kotlin check`): the IDE requires this permission to declare a plugin `commitChecks` check and to run it; the check reads the pending commit in the commit panel |
| `events` (required) | Reacting to configuration-file changes and project lifecycle |
| `storage` (required) | Persisting published-diagnostics state, the 24-hour dependency update cache, the recent klibs.io search terms and the dependency tree view's query, last output and collapsed nodes between runs |
| `build.read` (optional) | Read-only probe of the JDKs the IDE knows about: when granted, each module's JDK line in the Project Structure view is filled with a real, IDE-listed JDK. Without the grant those lines stay empty (the module's declared JDK version still shows as the language level) and everything else works the same |
| `code.semantics` (optional) | LSP-first definition/hover for `.kt` files via the host language server; silently degrades to a built-in single-file fallback when absent |
| `process:powershell` (optional) | Semi-automatic install of the JetBrains Kotlin LSP (`Kotlin Toolchain: Install Kotlin LSP` command): the host's PowerShell downloads the official Apache-2.0 distribution from download.jetbrains.com, verifies its SHA-256 and extracts it into the plugin's private directory — the wasm sandbox cannot spawn processes or unzip 368MB-class archives itself. Without the grant the command prints manual install instructions and nothing else is affected |
| `net:cache-redirector.jetbrains.com` (optional) | Runtime wrapper version fetch (the official plugin's `ConfigureAmperFix` chain): reads `maven-metadata.xml` and the dist `.sha256` sidecar for `org.jetbrains.kotlin:kotlin-cli` from the JetBrains distribution mirror, so "Add Kotlin wrapper scripts" can pin the newest stable CLI release instead of the version this plugin shipped with, and so the CLI update check can compare the project's pinned version with the channel and rewrite the wrappers on request. GETs are read-only and memoized: the wrapper quick fix bounds each GET to 2 s (two GETs fit its 5 s command budget), while the CLI update check uses a 10 s bound with immediate retries (automatic check: metadata only, up to 3 attempts; manual refresh and wrapper upgrade: up to 2 attempts per request, inside the 60 s task budget). They run when you pick the quick fix, when a project's config file opens or gains focus (only when the 24-hour storage cache is missing or expired; a failure notifies once with a short reason), when you run **Kotlin Toolchain: Check CLI Update** or click the **CLI** status bar item (forced refresh), and when you confirm **Update wrapper**. Never in completion, diagnostics or other hot providers. Without the grant the quick fix falls back to the embedded byte-identical templates, the update check reports the failure with a short reason, and nothing else changes. The MCP `versions` tool reads the same 24-hour cache and, when it is missing or expired, uses the same automatic metadata GET |
| `net:artifacts-caching-proxy.aws.intellij.net` (optional) | Redirect target of the JetBrains distribution mirror: requests to `cache-redirector.jetbrains.com` for the wrapper version fetch and CLI update check can answer with a 307 redirect to this JetBrains AWS artifact cache proxy (same content). The host checks the redirect target domain separately, so this narrow optional grant is declared alongside the mirror grant; the same read-only GETs and the same 24-hour cache / manual refresh entry points apply. Without it the quick fix falls back to the embedded templates and the update check reports the permission failure with a short reason |
| `net:api.klibs.io` (optional) | klibs.io library search and outdated dependency checks (plugin-only features): read-only JSON requests (`POST /search/projects`, `GET /project/{owner}/{name}/packages`, `GET /package/{group}/{artifact}/versions`, 10 s timeout per request, one request at a time). Search runs only when you trigger the **Add library from klibs.io…** code action or the **Kotlin Toolchain: Add Library from klibs.io** command. Version checks run when you open, focus or save `module.yaml` / `libs.versions.toml` (only missing or expired cache entries; results are cached in `storage` for 24 hours), from **Kotlin Toolchain: Check Outdated Dependencies**, or when you click the **Dependencies** status bar item. Completion, diagnostics, inlay hints, hover cards and quick fixes only read the cache and never make requests. Without the grant both features are disabled and tell you where to grant it |

No telemetry. Plugin-side network traffic is limited to the two read-only
GETs above (which may follow a 307 redirect to the JetBrains AWS artifact
cache proxy `net:artifacts-caching-proxy.aws.intellij.net`; when you trigger
the wrapper quick fix or the CLI update check / wrapper update with the
capability granted; automatic CLI update checks on
config-file open/focus use the 24-hour cache, and manual checks force a
refresh) and the read-only klibs.io requests (library search when you trigger
the klibs.io code action or command, and dependency update checks when config
files open, focus or save, when you run the check command, or when you click
the status bar item, with `net:api.klibs.io` granted; update answers are
cached for 24 hours).

The New Project wizard generator derives no capabilities: creating the
skeleton only writes project files (under the IDE's own New Project flow) and
runs no program, declares no remote fields, and needs no `after` steps.

## Schema data provenance

`src/schema_data.rs` is generated at build time from the upstream
[JetBrains/kotlin-toolchain](https://github.com/JetBrains/kotlin-toolchain)
schema definition sources (Apache-2.0) by `scripts/extract_schema_data.py`;
see [NOTICE](NOTICE). Upgrading the CLI version means re-running the
generator against the new sources — see
[docs/module-yaml-schema.md](docs/module-yaml-schema.md).

## License

[Apache License 2.0](LICENSE). Derived schema data from the JetBrains
kotlin-toolchain repository is covered by its upstream Apache-2.0 license.

## Acknowledgments

- [JetBrains/kotlin-toolchain](https://github.com/JetBrains/kotlin-toolchain)
  — the official Kotlin Toolchain CLI and schema, whose behavior this plugin
  mirrors and whose Apache-2.0 sources feed the schema data.
- [OpenIDEA](https://github.com/l0ng-ai/openidea) — the host IDE and plugin
  SDK.

## Trademarks

This is an **unofficial community plugin**, not affiliated with, endorsed by,
or connected to JetBrains s.r.o. in any way. "Kotlin Toolchain" in this
project's name refers to the Kotlin Toolchain technology (the declarative
build system and its CLI, also shipped as the official JetBrains plugin of
the same name at
[plugins.jetbrains.com/plugin/31850](https://plugins.jetbrains.com/plugin/31850)),
used descriptively to identify what this plugin supports. JetBrains,
IntelliJ IDEA, and Kotlin are trademarks of JetBrains s.r.o.; the Kotlin
trademark is used per the Kotlin Foundation trademark guidelines
([kotlinfoundation.org/guidelines](https://kotlinfoundation.org/guidelines/)).
The plugin icon and other brand graphics are used under the upstream
Apache-2.0 license with attribution in [NOTICE](NOTICE); they are not used
as an endorsement.
