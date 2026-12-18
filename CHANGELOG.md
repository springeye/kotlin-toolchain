# Changelog

All notable changes to this project are documented in this file. The format
is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

The Chinese version of this file lives in
[CHANGELOG.zh-CN.md](CHANGELOG.zh-CN.md).

## [0.1.3] - 2026-12-18

### Added

- **New Project wizard** — Welcome / File › New Project › Kotlin now offers
  a "Kotlin (Toolchain)" entry that creates a ready-to-open project from any
  of the seven official Kotlin Toolchain templates: JVM CLI, Compose
  Desktop, Compose Android, Ktor Server, Spring Boot, Kotlin Multiplatform
  App (desktop app + shared + core modules) and Kotlin Multiplatform
  Library, with a JDK picker and a package name field for the KMP forms.
  The generator writes plain-text skeletons; binary artifacts of the full
  official scaffold (iOS Xcode projects, launcher icons) are not part of
  the generated output.

### Changed

- This release requires OpenIDEA 0.1.61 or newer; the 0.1.60 host is no
  longer supported.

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
