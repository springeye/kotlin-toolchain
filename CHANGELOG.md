# Changelog

All notable changes to this project are documented in this file. The format
is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

The Chinese version of this file lives in
[CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md).

## [Unreleased]

## [0.1.18] - 2026-12-31

### Added

- **More hover documentation in config files.** Hovering a `//module` reference shows that module's name, type and description; enum values show their official descriptions; catalog references include the catalog definition line; and `plugin.yaml` keys get their own documentation.
- **Project tree icons for the project layout.** The project root, folders that contain modules, source and test folders (including `src@<platform>` / `test@<platform>` folders), and Android `res` folders now show matching icons.

### Fixed

- **Test results no longer vanish when the test output changes shape.** If a test run prints output the plugin cannot fully understand, the test tree keeps the tests it could recover and adds a clear warning node saying results may be incomplete, instead of showing an empty tree.

### Improved

- **More config-file problems are caught in the editor.** The editor now flags blank values, missing required settings, deprecated properties, credentials or keystore file problems, unusual module dependencies, module path patterns that match nothing or are malformed, Maven coordinates containing line breaks, and Gradle-style coordinates. Problems that need the resolved dependency graph or the plugin-only reference model are still reported by the CLI.

## [0.1.17] - 2026-12-30

### Added

- **The tool window prepares in the background.** When a project window opens or gains focus, the Kotlin Toolchain tool window gets its data ready behind the scenes, so a tab shows content the moment you click it. Two independent switches in the plugin's settings page — background preparation and refresh-after-save — are both on by default.
- **The Dependencies and Show tabs refresh after a save.** Saving a config file refreshes the already-open tabs on their own; a tab you have closed still waits until you open it again.
- **Filter boxes for the module and dependency trees** — typing at the top of the tree narrows it down as you go, and a single module's dependency view gets a **Back to all modules** button.
- **Quick actions for projects that are not Kotlin Toolchain projects** — the tool window's empty state offers buttons to create a new project, initialize one, or open the dashboard.

### Fixed

- **The Kotlin Dependencies tab no longer freezes the whole panel on first open** — it shows a loading skeleton and fills in when the data is ready.
- **The module tree remembers expanded modules per project** — several projects no longer overwrite each other's expanded state.

### Improved

- **Clearer refresh state** — the refresh button is disabled with a progress note while a refresh runs, and the page shows when the data was last refreshed and where it came from.
- **One consistent look for loading, empty and error states** across the three tabs, with text that follows the interface language (previously a mix of English and Chinese).

- **Wrapper and CLI version hints now appear as banners in the file.** When a project is missing the Kotlin wrapper scripts, or its CLI version differs from the schema this plugin models, the same hint that shows in the Problems panel now also appears at the top of `module.yaml` / `project.yaml`, with an "Add Kotlin wrapper scripts" button on the missing-wrapper banner.
- **Rename guard for supported files.** Renaming is now allowed exactly where the plugin can carry it out — `$catalog.` keys, plugin task names, and version-catalog library entries — and the rename dialog explains why other symbols in these files are refused, instead of failing halfway.

### Improved

- **Version-upgrade hints appear without scrolling or editing** — after a background dependency version check updates its cache, already-open files refresh their version hints on their own; you no longer need to scroll, edit or reopen the file to see them. Requires OpenIDEA 0.1.64 or newer (the plugin now uses API 1.27 for this).

- **Updated the bundled SDK baseline to API 1.27.** No visible behavior change yet — this prepares the plugin for features built on the new API in upcoming releases.

## [0.1.16] - 2026-12-29

### Fixed

- **Outdated MCP tool no longer leaks other projects' libraries** — each project's saved outdated results now contain only the libraries that project references, even after scanning another project first.

## [0.1.15] - 2026-12-29

### Fixed

- **Outdated MCP tool now per-project** — the `outdated` MCP tool no longer shows another project's saved check results; each project gets its own results and an empty state before its first check.

## [0.1.14] - 2026-12-28

### Added

- **Project dashboard** — the dashboard shows the project's health at a glance: modules, CLI and wrapper status, the Project Structure sync status, offline diagnostics, dependency version conflicts and outdated dependencies (problem and outdated rows open the matching file and line), with buttons to sync, check CLI updates, update the wrapper and open the module, dependency and Kotlin Show tool windows. Refreshing the page itself stays read-only and never touches the network, the CLI or your files.
- **Kotlin Show view** — the **Kotlin Show** tab shows all six `kotlin show` reports in a clean page that follows the IDE theme, with brand icons for modules and a **Run** button on every task that runs it in a log tab. Clicking a module opens its `module.yaml`; six "Show … (View)" commands open the matching report and the tab bar switches reports or reruns the CLI.
- **Full new-module flow** — **Kotlin Toolchain: New Module** now asks for a module directory relative to the project root (created automatically when missing) and also registers the module in `project.yaml` and fills in the minimal source skeleton (existing files are never overwritten; module types without a skeleton just get a notice).
- **Right-click shortcuts** — right-click a directory in the project view to create a new module (with the directory prefilled) or sync the project structure.
- **Find dependency version conflicts** — the new **Kotlin Toolchain: Find Dependency Conflicts** command checks your config files offline for Maven libraries declared with different versions and lists each version with its file and line. Dynamic versions and built-in catalog aliases are skipped.
- **More Kotlin syntax checks offline** — the plugin's built-in `.kt` syntax fallback now also flags unclosed string or character literals and unbalanced brackets as errors, in addition to unclosed block comments.
- **More MCP tools** — six new AI-agent tools: read-only `tasks`, `outdated`, `diagnostics`, `checks` and `commands` (list task names, saved outdated results without network, offline config validation, available checks and custom commands), plus `check`, which runs `kotlin check` with the same confirmation as `build`/`test`.
- **New look for the tool windows and dashboard** — the Kotlin Modules, Dependencies and Kotlin Show tool windows and the Project Dashboard now use a flat, compact layout with monochrome brand icons (Android, Apple, Kotlin, Java, Web) and subtle colour accents that follow the IDE theme. Module actions (open `module.yaml`, dependency tree, sync and the Show reports) are now in a row action menu in the module list.

### Fixed

- **Cleaner Kotlin Show reports** — CLI warnings printed by `kotlin show` no longer appear as fake rows in the reports.

## [0.1.13] - 2026-12-28

### Fixed

- **MCP `task` tool now only runs build/test tasks** — the tool used to accept any task name except `publish`/`deploy` ones, so an agent could start the app with `:app:runJvm` under a build approval. It now rejects every task name outside the known build/test set; publish with the **Kotlin Toolchain: Publish** command as before.

## [0.1.12] - 2026-12-27

### Added

- **Project dashboard** — run **Kotlin Toolchain: Project Dashboard** from the command palette to open a read-only editor tab with the project's modules, the CLI version pinned by the wrapper scripts, the cached latest CLI release, wrapper script status and the cached outdated dependency list. Refresh rebuilds the page from local files and saved results without network requests, running the CLI or changing files; clicking a module row opens its `module.yaml`, and no new permission is needed.
- **Kotlin syntax diagnostics** — while editing `.kt` files, an unclosed block comment shows an error and a repeated top-level declaration shows a warning. The check runs offline, needs no new permission, and is a plugin-only fallback since the official plugin leaves Kotlin syntax to Kotlin language support.
- **Project structure sync status bar item** — a plugin-only **Sync** status bar item shows the project's module count (`Sync 2`); click it to sync the Project Structure view again. A failed sync shows `⚠ Sync` with the reason in the tooltip, and projects that are not Kotlin Toolchain projects do not show it.

### Fixed

- **MCP `task` tool refuses publishing tasks** — Task names containing `publish` or `deploy` are now rejected. Use the **Kotlin Toolchain: Publish** command instead, which asks you to confirm the target repository.

## [0.1.11] - 2026-12-26

### Added

- **MCP tools for AI agents** — when the IDE's built-in MCP server is on, AI agents can use six Kotlin Toolchain tools: `structure`, `dependencies` and `versions` to inspect the project, and `build`, `test` and `task` to run the matching CLI commands. `build`, `test` and `task` ask for your confirmation first and only work in trusted projects; the read-only tools stay available in Restricted Mode, no tool changes your files, and no new permission is needed.
- **CLI release update reminders and one-click wrapper upgrade** — when you open a project, the plugin checks the official distribution mirror for a newer stable CLI release and, if one exists, shows a notification with **Open release** and **Update wrapper** (which asks for confirmation and rewrites `kotlin.bat` and `kotlin`). A **CLI** status bar item shows the current version and runs a fresh check when clicked; the feature uses two optional permissions, `net:cache-redirector.jetbrains.com` and its redirect target `net:artifacts-caching-proxy.aws.intellij.net`, and without them it is disabled and tells you where to grant them.
- **Dependency info on hover** — hover a dependency coordinate in `module.yaml` or a `[libraries]` / `[versions]` entry in `libs.versions.toml` to see a small info card with the newest stable version, its release date and an **Open on klibs.io** link. Hovering only reads saved results and never makes a network request.
- **Recent searches in the klibs.io picker** — the klibs.io search picker remembers your last 10 search terms and lists them when it opens, so you can run one again with a click. The list is kept in local storage and only updates after a successful search.
- **Graphical dependency tree view** — run **Kotlin Toolchain: Show Dependency Tree** from the command palette, or right-click a module in the **Kotlin Modules** tree to see just that module's dependencies. The result opens in the **Kotlin Dependencies** tab as a tree of `kotlin show dependencies` output, with a refresh button; failures show an error notification with the reason.
- **Check your project before committing** — the commit window's **Commit Options** now has a **Kotlin Toolchain: kotlin check** check, on by default, which runs `kotlin check` on commit and lists any errors in the commit panel. Errors stop the commit until you fix them or choose **Commit Anyway**; projects that do not use Kotlin Toolchain skip the check, and you can turn it off in **Commit Options**. It needs the new required `vcs.read` permission, so after updating from 0.1.10 the IDE asks you to review the plugin's permissions once.

## [0.1.10] - 2026-12-26

### Added

- **Search Everywhere category** — the IDE's Search Everywhere (double Shift) now has a **Kotlin Toolchain** tab that finds modules, catalog keys, dependency lines in `module.yaml`, run and test tasks (selecting one runs it), and `mainClass` candidates, and takes you straight to them.
- **Outdated dependency hints and one-click upgrades** — dependency versions in `module.yaml` (coordinates or catalog references) and in the `[versions]` section of `libs.versions.toml` that are older than the newest stable release show an inline `↑ x.y.z` hint. Press Alt+Enter and choose **Upgrade to x.y.z**, or run **Kotlin Toolchain: Upgrade Outdated Dependencies** to upgrade every outdated entry in the current file; the new **Dependencies** status bar item scans the whole project when clicked. This uses the existing optional `net:api.klibs.io` permission; without it the feature is disabled and tells you where to grant it.

### Fixed

- **Quick fixes in `module.yaml` now show up reliably** — Alt+Enter actions in `module.yaml` (adding a library from klibs.io, all quick fixes, and dependency upgrades) could silently fail to appear because the IDE drops answers that take too long; they now appear every time.

## [0.1.9] - 2026-12-25

### Added

- **Tab titles for module files** — when several `module.yaml` tabs are open, each tab now reads `module.yaml (<module>)` (for example `module.yaml (app)`) instead of a row of identical file names. The title follows the module's `pomSettings.name` when declared and falls back to the module folder name.
- **Add libraries from klibs.io** — search klibs.io from inside the IDE (default shortcut `Ctrl+Alt+G`, or `Meta+Alt+G` on macOS) and add a picked library, package and version to `module.yaml` or `libs.versions.toml` without leaving your file. This is a feature added by this plugin and needs the optional `net:api.klibs.io` permission; without it the feature is disabled and tells you where to grant it.
- **Generate a module skeleton from the project view** — right-click a module folder that already has a `module.yaml` and choose **Kotlin Toolchain: Generate Module Skeleton** to fill in the source files the module needs to run. Existing files are never overwritten, and a notification lists what was added or skipped.

### Improved

- **Updated plugin foundation** — the plugin now requires OpenIDEA 0.1.63 or newer (OpenIDEA 0.1.62 and older disables it). Existing features work the same.

## [0.1.8] - 2026-12-22

### Added

- **Automatic project structure sync** — the IDE's Project Structure view now shows the Kotlin Toolchain project model (source/test roots, module-to-module dependencies and, when the optional `build.read` permission is granted, module JDKs) without any action. It updates when you open, focus or save a config file, every sync that applies changes shows a notification, and **Kotlin Toolchain: Sync Project Structure** still works on demand. External libraries are not listed because their jar files only exist after a build.

### Fixed

- **Project structure sync after a restart without reopening a file** — when the IDE restores a `project.yaml` / `module.yaml` tab after a restart, the Project Structure view now fills in on its own, and background checks keep working without running a command first.
- **Structure sync handles dependency scope suffixes and reports failures on open** — module dependencies written with the official scope suffix (`: exported`, `: compile-only`, `: runtime-only`) now resolve to the right module folder instead of keeping a trailing colon. When the automatic sync that runs as a project opens fails, a warning notification now explains why and points at the **Kotlin Toolchain: Sync Project Structure** command.

## [0.1.7] - 2026-12-21

### Added

- **"Go to plugin settings class" code lenses** — in `module.yaml` and module
  templates, every key of the top-level `plugins:` block now shows an inline
  lens above the plugin name. Clicking it jumps straight to the settings
  interface declared by that plugin (its `pluginInfo.settingsClass`), so you
  can see which options a plugin accepts without leaving the module file.
- **Rename plugin tasks** — in `plugin.yaml`, renaming a task under `tasks:`
  now also updates the task-name references in the same file's `checks` and
  `commands` blocks (`performedBy` values, `name` values and list shorthand).
- **More plugin.yaml checks while you type** — a task without an
  `action:` specifier, or with an `action:` tag that doesn't match any
  `@TaskAction` function declared in the plugin's Kotlin sources, is now
  flagged with the official error wording (only once the plugin's task
  actions could actually be scanned, so a cold start never produces false
  errors).
- **More CLI commands in the log tab** — the remaining official Kotlin CLI
  commands now have thin wrapper commands that run the CLI and stream its
  output into a named log tab: **Data Collection Consent**
  (`give` / `revoke` / `show`), **IDE Integration** (Commonize Native
  Distribution / Generate Klibs / Manage Xcode / Prepare Compose Resources),
  **Update CLI**, the four **JDK tools** (jstack / jmap / jps / jcmd —
  arguments after `--` are forwarded), the **klib tool** (optional
  `--kotlin-version`, tool arguments after `--`), and **Xcode Integration**.
  Every option is validated against the official option table before it
  reaches the CLI.

- **Update a dependency version to the resolved one** — when the CLI reports
  that a dependency's declared version is overridden (BOM or transitive
  resolution), the quick fix "Set dependency version here to match resolved
  version …" rewrites the module dependency (and, when it comes from a
  version catalog entry, "Set dependency version in catalog …" updates the
  catalog entry as well). The resolved version is taken from the CLI output,
  never guessed.
- **Fix a JVM release mismatch between modules** — when your module's
  `settings.jvm.release` is lower than a local module dependency's, the
  diagnostics family now reports it offline and offers "Raise JVM release
  here to … (to match '…')" plus the paired "Lower JVM release in '…' to …"
  fix on the dependency's file.
- **Maven Central publication diagnostics** — with
  `settings.publishing.mavenCentral.enabled: true`, the plugin now reports
  offline: publishing/signing/sources-jar requirements that are not enabled,
  and the full list of POM properties still required for Maven Central
  (group, version, URL, licenses, developers, SCM) with the official
  messages.
- **Keystore properties validation** — for Android app modules with signing
  enabled, a blank `storeFile`/`keyAlias` in the signing properties file is
  flagged (official warning wording).
- **Open the Kotlin project this file belongs to** — editing a module file
  whose Kotlin Toolchain project root differs from the currently open folder
  now offers "Open Kotlin project '…'".

- **YAML structure diagnostics** — the plugin now flags legacy anchors and
  aliases (`&name` / `*name`), YAML type tags (`!!str`), multiple YAML
  documents in one file, compound keys (`a: b: c`) and missing mapping keys,
  several `@`-qualifiers on one key, `${...}` references in mapping keys and
  other places where references are unsupported, interpolation into
  boolean/integer values, and template names missing the
  `.module-template.yaml` postfix — with the official wording and error IDs.
- **SwiftPM packages are rejected in the test-only dependency block** — a
  `swiftPackage:` / `localSwiftPackage:` item in the module's test-only
  dependency block is now reported offline with the official error and the
  hint to move it to the main dependency block (verified against the CLI).
- **Fewer false warnings for special dependency notations** — BOM items
  (`bom: group:artifact:version`) no longer trigger a bogus coordinate
  warning, local module references (`./module`, `/module`) are recognized as
  legal, and SwiftPM package options (`products`, `repository`, `version`)
  are no longer reported as unknown keys.

- **Android resource folders get their own project-tree icon** — the `res/`
  folder of a module with an Android product/platform now shows a resource
  marker in the project view, mirroring the official Amper Android tree
  decoration.
- **Create a catalog entry with a different version** — when a dependency's
  inline version conflicts with an existing catalog entry, a new quick fix
  creates a versioned catalog entry (e.g. `ktor.client.core.v310`) and
  switches the dependency to it.
- **Stop suggesting modules for certain folders** — the "module not
  registered in the project" warning now offers "Ignore modules in …"
  actions per folder; ignored folders no longer warn, and the choice is
  remembered per project.

### Fixed

- The "Create catalog entry" quick fix for `catalog.yaml` now names the new
  entry after the artifact only (`ktor.client.core`), matching the official
  alias derivation, instead of the full `group.artifact` form.

## [0.1.6] - 2026-12-21

### Added

- **Extract a section into a new template** — with the cursor on a top-level
  section of `module.yaml`, the new "Create a new template" file action
  creates `template.module-template.yaml` (or `template1…`, picking the
  first free name) at the project root, moves the section into it, and adds
  the `apply` reference with the correct relative path.
- **Add Compose dependencies** — with the cursor on a `$compose.*` dependency,
  the plugin now offers to append the official Compose dependency set
  (`$compose.foundation`, `$compose.material3` and, for JVM/KMP modules,
  `$compose.desktop.currentOs`), only the entries that are still missing.
- **Fix an invalid main class** — when `settings.jvm.mainClass` does not
  match a scanned entry point but is close to one (typo distance ≤ 2), a
  "Set main class to …" quick fix replaces it with the nearest candidate.
- **Java entry points in main-class completion** — `settings.jvm.mainClass`
  completion now also scans `.java` sources for `public static void main`
  and offers the Java class alongside the Kotlin `MainKt` candidates.
- **Generate a keystore properties scaffold** — with the cursor in the
  Android `signing:` section, a "Generate keystore.properties" file action
  creates the official four-key scaffold (`storeFile`, `storePassword`,
  `keyAlias`, `keyPassword`, no real passwords) with a comment pointing to
  `kotlin tool generate-keystore` for creating the actual keystore.

- **Run Anything support (`Ctrl Ctrl`)** — typing `kotlin run -m <module>`
  (or picking a suggestion like `kotlin test -m app`) in the Run Anything
  dialog now lists and starts the project's Toolchain run/test
  configurations. This mirrors the official Amper plugin's Run Anything
  provider (help command `kotlin`).
- **Gutter run markers in `module.yaml`** — the `product:` line (and its
  `type:` element), plus `test-settings:` lines, now show a run marker in
  the editor gutter; clicking it runs or tests that module without leaving
  the file.


## [0.1.5] - 2026-12-20

### Added

- **Dozens of new live diagnostics in `module.yaml` and `project.yaml`** —
  the plugin now flags problems while you type, without running a build:
  invalid enum values, booleans other than `true`/`false`, non-integer
  numbers, `null` where a value is required, values of the wrong shape,
  unknown `@qualifier` names, alias problems (non-leaf or undeclared
  platforms, aliases that expand to nothing), deprecated declarations
  (product type `lib`, layout `amper`, `maven-like` layout outside JVM
  modules), Maven coordinates with spaces/slashes/wrong part count/trailing
  dots/invalid characters/unsupported classifiers, broken `${…}` references,
  missing or looping templates, a module depending on itself, Compose or
  kotlinx.serialization versions set while the feature is disabled, Android
  apps without `android.applicationId`, Android settings explicitly `null`,
  and `project.yaml` module lists that are unsorted or contain `**` globs,
  `.`/`..`/backslash paths, or directories without a `module.yaml`.
- **Run configurations refresh automatically** — after you add, remove, or
  change a module (`module.yaml` / `project.yaml`), the IDE's run
  configuration list updates on its own; a host restart is no longer needed
  to see the new module's run/test entries.
- **Up-to-date wrapper scripts** — the "Add Kotlin wrapper scripts" quick fix
  can now pin the newest stable Kotlin Toolchain CLI release straight from
  the JetBrains distribution mirror (the same channel the official plugin
  uses), instead of the version the plugin shipped with. This needs one
  optional permission (`net:cache-redirector.jetbrains.com`); without it,
  or when offline, the quick fix writes the built-in scripts as before, so
  it always works.
- **A smarter version hint** — when the project's CLI version is older than
  the one this plugin models, the hint now also tells you the newest stable
  release available on the distribution channel (from the same optional
  fetch, kept in a cache; the editor never talks to the network on its own).
- **Find Usages and project-wide navigation** — references now work across
  files: `$catalog.ktor` / `$libs.…` dependency references, `//module` and
  template-file paths, bare module names in `project.yaml`, and `product.type`
  values all resolve to their declaration (for example the key's line in
  `catalog.yaml` or the target `module.yaml`), and Find Usages lists every
  place they are used.
- **Rename via the navigation graph** — renaming a reference updates every
  occurrence across the project in one previewed step (the referenced file or
  directory itself must still be renamed separately, e.g. in the project tree).
- **Offline code checks** — the editor now warns you when a dependency can be
  converted to a version catalog, when a module directory is empty, and when a
  module is not registered in `project.yaml` (inspections
  `AmperCanConvertToCatalogVersion`, `AmperEmptyModuleInspection`,
  `AmperModuleNotInProject`), using the official wording and warning tier.
- **One-click quick fixes** — enable Compose support in a file or a module, add
  the missing platforms to a library or a module dependency, and turn a
  blank object value into `{ }`.
- **Build from the IDE** — a new `kt-build` command runs `kotlin build` in a log
  tab, supporting the official module / platform / variant options
  (`-m`/`--module`, `-p`/`--platform`, `-v`/`--variant`).
- **Automatic checks on save** — saving a config file schedules a `kotlin build`
  two seconds later, and its findings appear in the editor under the official
  rule IDs (messages the plugin cannot map keep the generic `cli-forward` ID).
- **Module path completion** — the `modules` list in `project.yaml` now
  completes module directories that exist on disk but are not yet listed.
- **Test and platform key variants** — key completion now also offers the
  official test- and platform-specific variants of a key, such as
  `test-<key>` and `<key>@<platform>` (the `@ModifierAware` forms).
- **Main class completion** — `settings.jvm.mainClass` suggests the classes that
  contain your `fun main` (for example `com.example.MainKt`), found by scanning
  the module's Kotlin sources (JVM application modules only).
- **More publish options** — `kt-publish` now accepts module selection
  (`-m`/`--module`, repeatable) and transitivity switches
  (`--transitive` / `--non-transitive`).
- **The full official command set** — every remaining official CLI command is
  now available in the IDE as a log-tab command:
  the six `kotlin show` reports (`kt-show-modules`, `kt-show-settings`,
  `kt-show-dependencies`, `kt-show-tasks`, `kt-show-checks`, `kt-show-commands`),
  running a single task (`kt-task`), generating a signing keystore
  (`kt-generate-keystore`; passwords go straight to the CLI and are never
  stored), project conversion and Jaeger tracing with their full options
  (`kt-convert` / `kt-jaeger`), and `kotlin run` / `kotlin test` with their full
  option tables (`kt-run` / `kt-test`: modules, platforms, main class, JVM
  args, working directory, test filters, and more), complementing the existing
  per-module run/test configurations. Hidden internal commands stay out of
  scope per the feasibility verdict (e.g. `clean-shared-caches`,
  `data-collection-consent`, `tool jdk`).
- **`plugin.yaml` is recognized** — the editor now treats `plugin.yaml` (and
  mixed-case Amper file names) as Amper files, with generic YAML error
  checking plus the plugin surface below.
- **Offline `plugin.yaml` checks** — plugin manifests are checked as you
  type: the product type must be `jvm/amper-plugin`, a plugin without
  tasks is flagged (it would have no effect), task-name references in
  `checks` / `commands` must point at declared tasks, duplicate
  check/command names are reported, unknown keys are marked, and the
  deprecated `markOutputsAs` task property suggests the top-level
  `generated:` block instead. Messages use the official wording and
  rule IDs (`UnexpectedPluginProductType`, `PluginDoesntRegisterAnyTasks`,
  `InvalidCheckerTaskName`, `ConflictingCheckNames`,
  `ConflictingCommandNames`).
- **`plugin.yaml` schema completion** — plugin manifest keys now complete:
  `product` / `description` / `pluginInfo` top-level keys, the
  `pluginInfo` sub-keys (`id`, deprecated `description`, `settingsClass`),
  the `product.type` values, the `generated` categories, `checks` /
  `commands` item keys (`name` / `performedBy`), and the parameter keys
  of the chosen task action.
- **Task action tag folding** — long `action: !<qualifiedName>` tags in
  `plugin.yaml` fold to `!<lastSegment>`, like the official plugin.
- **Plugin task authoring support** — `plugin.yaml` now completes the top-level
  plugin keys, task templates under `tasks:` (collected from the plugin module's
  `@TaskAction` declarations), task sub-keys, and task-name references in
  `checks` / `commands` lists and `performedBy:` values.
- **Task action tag completion** — the `action: !` value completes the known
  task action tags (`!<qualifiedName>`).
- **SwiftPM dependencies** — completion for the new `swiftPackage` /
  `localSwiftPackage` dependency keys (CLI 0.15+), for local package directories
  (found via `Package.swift`), and for repository URLs declared in the
  project's `module.yaml` files.
- **Smarter nested completion** — completion now works deeper inside the config
  (for example `settings.compose.resources`), offers shorthand values such as
  enum options and boolean flags, and suggests known integer values.
- **Batch E quick fixes (official parity, P2)** — cursor intentions and
  file actions mirroring the official JetBrains plugin's quick-fix family:
  `modules` list entry removal (`Remove explicit root module reference` /
  `Remove glob not matching any modules` / `Remove unresolved module`),
  `Sort project modules list`, `Fix module path`
  (nearest project module by edit distance), `Move dependency to '<block>'`
  (one action per existing dependency block), `Enable plugin '<id>'`,
  `Disable publishing in the current module` /
  `Enable publishing for module '<name>'` (multi-file edit), and
  `Add Kotlin module to project` (register the module, or create
  `project.yaml` when none exists). File-action channel additions: create a
  module skeleton (`Create module`), `Rename template file` to the canonical
  `*.module-template.yaml` name with reference sync, and
  `Inline all usages (N) and remove the template` (atomic inline + delete).

### Fixed

- **Correct warning for a missing product** — the "product missing" diagnostic
  now uses the official rule ID (`FrontendDiagnosticId.ProductNotDefined`)
  instead of a non-existent one.
- **`kt-init` and `kt-new` accept the right options** — `kt-init` no longer
  passes `--target-dir` twice and honors a value you supply; `kt-new` no longer
  accepts the init-only `--target-dir`.
- **Test results tree works again** — test runs publish their results tree
  again, and selecting tests in it filters the run accordingly
  (`--format=teamcity` output parsing with a pretty-text fallback).

## [0.1.4] - 2026-12-19

### Fixed

- **Automatic run/test configurations are visible again** — the host's
  run detector requires a dynamic configuration's `program` to exactly match
  a pinned `process:` capability; 0.1.3 exported the project wrapper's
  absolute path, which never matched `process:kotlin`, so every exported
  configuration was silently dropped. Configurations now export the
  approved `kotlin` program again (matching `process:kotlin`), restoring the
  per-module run/test entries for projects with wrapper scripts. Wrapper
  detection remains for the completion version gates, missing/outdated
  wrapper diagnostics and the add-wrapper quick fix.

## [0.1.3] - 2026-12-18

### Added

- **New Project wizard** — Welcome / File › New Project › Kotlin now offers
  a "Kotlin (Toolchain)" entry that mirrors the official `kotlin` CLI 0.15.0
  interactive flow. Five entry forms are offered: the parameterized Kotlin
  Multiplatform application and the four CLI templates (JVM console
  application, Kotlin Multiplatform library, Ktor server application,
  Spring Boot application). The generated skeleton uses the same file
  contents, project layout, and README wording as the CLI writes, with the
  CLI 0.15.0 wrapper scripts pinned to the official checksum.

- **Platform picker for the KMP application** — the wizard shows a checkbox
  per target platform, the same five the CLI's `--target-platform` accepts:
  Android, iOS, Desktop (fast UI development with Compose Hot Reload),
  Web (Wasm), and Server (Ktor). The generated `project.yaml`, module
  layout (including the `app/` grouping and the `core` module when a server
  is selected), shared-module platform sets, and README all follow the
  selection exactly as the CLI produces them for the same combination. A
  server-only selection is better served by the Ktor template — the wizard
  hint says so, and the shared module is still emitted (unlike the CLI).
  Binary artifacts of the full official scaffold (launcher icon PNGs, iOS
  asset-catalog images) are not part of the generated output; every text
  file, including the iOS Xcode project, is.

- **CLI-aligned wording** — every wizard label, option, and hint reuses the
  CLI's exact phrasing ("Project id", the platform display names, the
  template labels), so the IDE flow reads like the command-line one.

- **Wrapper-driven runs & compatibility checks** — run/test configurations
  drive the project's own pinned `kotlin` wrapper scripts (`kotlin.bat` /
  `kotlin` at the project root, the self-bootstrapping pair every CLI
  product layout writes), falling back to a global `kotlin` on PATH when
  they are absent. The CLI version for the completion gates is read from
  the wrapper pin (no process spawned). Diagnostics report a missing
  wrapper ("Kotlin Toolchain is not configured", the official inspection
  wording) and flag CLI versions older or newer than the modeled 0.15
  schema; a quick fix adds the missing wrapper scripts.

### Changed

- The schema surface follows the official 0.15.0 sources: the
  `settings.ktor.openApi` section was removed upstream, so its keys
  (`enabled`, `codeInference`, `onlyCommented`, `debug`, `logDir`) are no
  longer accepted in `module.yaml` and completion no longer offers them; a
  hidden `module.tasks` key is now recognized. The version-catalog aliases
  are unchanged.

- Version hints for `$compose.material3` now follow the official
  derivation from the Compose Multiplatform version (aligned from 1.13.0
  beta onward, fixed official versions for the 1.9.0–1.12.x window), so
  the resolved coordinates match what the official toolchain builds with.

- This release requires OpenIDEA 0.1.61 or newer; the 0.1.60 host is no
  longer supported.

### Fixed

- **Built-in catalogue aliases are no longer falsely flagged** — depending
  on an official alias such as `$ktor.server.netty` reported a wrong
  "not a $catalog. reference…" warning. Diagnostics (and their quick fixes)
  now resolve every built-in catalogue alias the way CLI 0.15.0 does,
  verified with a real CLI build matrix: an alias is legal exactly when it
  exists in the CLI's built-in catalog and its feature gate is enabled
  (`settings.ktor`, `settings.compose`, the nested
  `settings.kotlin.dataframe`/`kotlin.serialization`/`kotlin.rpc`,
  `settings.springBoot`). Unknown `$names` and `@<platform>`-suffixed
  aliases keep the warning, matching the CLI's rejection.

- **Every YAML diagnostic rule was re-verified rule-by-rule against CLI
  0.15.0 (39-case probe matrix), removing a batch of false positives and
  closing two false acceptances.** No longer flagged wrongly: trailing
  `# comments` after values, dependency items, and top-level keys; quoted
  keys (`"dependencies":` parses as the real key); the inline flow forms
  (`product: {type: jvm/app}` is now validated exactly like the block
  form, and its broken variants are now caught too); nested-options
  dependency items (`- group:artifact:1.0:` and `- GAV:1.0: {exported:
  true}`); a coordinate-looking item is no longer additionally reported
  as an unknown key. Newly caught, as the CLI does: a Maven coordinate
  with more than four parts; `product: {}` and a blank `type:` inside the
  flow form. No longer accepted wrongly: `test-deps` is reported as an
  unknown property (the CLI rejects it; only `test-settings` and
  `test-dependencies` fold), and `test-dependencies:` items are checked like the
  main dependency list. The "product missing" message now uses the
  official CLI wording. Every probe case is locked by a unit test.

## [0.1.2] - 2026-12-18

### Fixed

- **Marketplace compatibility: pin the SDK to the 1.23-era rev** — the
  0.1.1 package was built against SDK rev `07f28f1`, whose wit already
  declares `package openidea:plugin@1.24.0`; the built component was
  rejected by the stable IDE/CLI (v0.1.60, API 1.23) during the registry
  checks. The SDK is now pinned to `fe8cad305` (last commit with 1.23
  wit, 2026-12-14) — no 1.24-only API was in use, so this is a
  zero-behavior change; `cargo test` 364 green and `openidea-plugin
  check` (CLI 0.1.60) passes on the rebuilt component.

## [0.1.1] - 2026-12-17

### Added

- **Kotlin Modules tool window, phase two** — the tree now carries IDE node
  icons (`module` / `library`), a toolbar refresh button, double-click opens
  the module's `module.yaml` docked at its `product` line, and app/library
  modules expand lazily to list their `$libs.*` / `$catalog.*` references
  with the catalog-resolved Maven coordinate as the row detail. Expansion
  state persists across renders via host storage; catalog lookups use the
  official Gradle alias folding (`ktor-server-core` matches
  `$libs.ktor.server.core`). Node-level run entries and "select in project
  view" are not provided: the SDK has no per-node action/menu channel, and
  `select_in_project_view` requires a native project view pane the plugin
  does not declare.

- **New module from template** — the new `Kotlin Toolchain: New Module From
  Template` command creates a `module.yaml` skeleton from one of the seven
  official template shapes (compose-android, compose-desktop, jvm-cli,
  Kotlin Multiplatform Compose module, Kotlin Multiplatform library,
  ktor-server, spring-boot-kotlin). Pick the shape, pick the target
  directory (starting at the project root), the file is written through the
  project API and opened in the editor. An existing `module.yaml` at the
  target is never overwritten. Skeletons are byte-identical to the upstream
  template files (the app-template variant drops the wizard placeholders
  and project-catalog references a single file cannot rely on).

- **Template refactoring quick-fixes** — the cursor-driven intention set now
  covers the official Amper template refactoring surface: move a section from
  `module.yaml` into an applied template (`Move to template`), inline a
  template section or a single element into every referencing module
  (`Inline template section/element`), and repair dangling `apply` references
  (`Remove template reference`, plus `Fix template reference to …` for the
  nearest existing template within edit distance 2). `*.module-template.yaml`
  files now share the `module.yaml` fix surface (key rename and friends).
  Catalog extraction additionally prefers the Gradle versions catalog with
  the official artifact-alias form and `$libs.*` references, keeping the
  yaml catalog as the fallback.

- **Version-upgrade inlay arrows** — when the versions catalog declares the
  same Maven artifact under several keys with different versions, references
  to the outdated key now show an official-shaped `/* 1.0 → 1.1 */` arrow
  instead of the plain GAV (tooltip carries the full coordinate and the key
  holding the newer version). Catalog hints now also build the catalog index
  in a single pass per call instead of re-reading catalog files per
  reference. References inside the `plugins` block keep their GAV hints
  (pinned by a dedicated test).

- **Project tree icons** — `module.yaml` and `*.module-template.yaml` files
  show the upstream Kotlin Toolchain logo (JetBrains, Apache-2.0), and every
  module directory shows the platform icon of its run configuration type
  (Android / iOS / JVM / …; library and unknown products keep the generic
  Kotlin icon). Pushed through the host's API 1.8 file-icon decorations on
  activation and on configuration-file changes.

### Fixed

- Library modules (`kmp/lib`, `jvm/lib`, any `<x>/lib` product) no longer
  get run configurations: they cannot be run, so they must not appear in
  the run configurations list. Test configurations are kept (libraries
  remain testable). UI entry points now follow the official JetBrains
  plugin producer behavior instead of raw CLI acceptance.

- A bare single-segment artifact in `dependencies` (e.g. `kotlin-stdlib`) is now
  flagged as `bad-dependency`: the CLI rejects it with "should contain at
  least two parts" (verified against CLI v0.14.1), but the diagnostics
  accepted 1..=5 segments as official shorthand. `group:artifact` shorthand
  and full GAVs remain accepted.

- The brand file icon now also covers `project.yaml` and `plugin.yaml`:
  the upstream `AmperIconProvider` marks exactly four file-name shapes
  with the Kotlin Toolchain logo (`module.yaml`, `project.yaml`,
  `plugin.yaml`, `*.module-template.yaml` — `FileUtilsKt.isAmperFile`),
  but the static declaration listed only two of them, so `project.yaml`
  opened with the generic YAML icon.

- Library/unknown-product module directories and the Kotlin Modules tool
  window now use the official Kotlin Toolchain brand triangle logo
  (`icons/brand-file.svg` / `icons/brand-cutout.svg`, taken verbatim from
  the upstream `icons/fileType.svg` / `icons/cutoutLogo.svg`, Apache-2.0)
  instead of the hand-drawn purple square that reused the run-config
  `kotlin.svg` asset. The run-configuration type icon is unchanged.

## [0.1.0] - 2026-12-17

First complete release of the plugin (version `0.1.0`, plugin id
`springeye.kotlin-toolchain`).

### Added

- **Config intelligence for Toolchain YAML** — schema-driven completion,
  structural diagnostics (unknown-key, missing-product, invalid-product-type,
  bad-dependency), hover documentation, go-to-definition for catalog
  (`$libs.*` / `$catalog.*`) and `//path` references, inlay hints (resolved
  GAV, product platforms), and cross-file catalog key rename.
- **Schema data pipeline** — `scripts/extract_schema_data.py` generates
  `src/schema_data.rs` / `src/catalog_data.rs` from the upstream
  JetBrains/kotlin-toolchain schema sources (hidden keys, deprecated enums,
  `Since` gating, `@ProductTypeSpecific` product-type gating, built-in
  catalog aliases), with an idempotent `--check` and a documentation
  cross-check tool (`scripts/check_docs_coverage.py`).
- **Run/test configurations** — per-module `kotlin run` / `kotlin test`
  configurations exported from `project.yaml` / `module.yaml`, platform run
  targets for app products, Compose Hot-Reload entries, and quick
  run/test commands from editor and project-view menus.
- **Kotlin Toolchain CLI integration** — `Build` / `Check` / `Clean` /
  `Package` / `Publish` / `Convert Project` / `Jaeger` / `Init From
  Template` / `New Project` / custom `kotlin do` commands, streamed into the
  IDE output; `kotlin build` output parsed into per-file editor diagnostics
  (Show Problems); `file:line:col` console links open the location.
- **Test tree** — `kotlin test --format=teamcity` output parsed into a test
  tree (pretty-text fallback), with selected-test filtering via
  `--include-classes`.
- **Kotlin source support** — `.kt` definition/hover via the host language
  server when available (optional `code.semantics` grant), with a built-in
  single-file fallback; document indexer contributing navigation edges.
- **Open-source foundation** — Apache-2.0 license with JetBrains schema-data
  attribution (NOTICE), bilingual documentation (English primary +
  `.zh-CN.md`), community files (contributing, security, code of conduct,
  templates), and GitHub Actions CI.

### Fixed

- Completion context resolution is cursor-indent aware (a new key at
  indentation N belongs to the nearest ancestor shallower than N).
- Empty/prefix completion requests return the full candidate list per the
  frontend filtering contract.
- Catalog alias matching follows Gradle normalization semantics
  (`-`/`_`/`.` fold into segment separators), fixing `$libs` navigation
  against real-world catalogs.
- The schema generator: annotation collection (stacked annotations),
  `@SchemaDoc` extraction with string-aware parenthesis balancing,
  pluginInfo subtree from its actual source file.
