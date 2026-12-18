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

- **Schema completion** — key completion for `module.yaml` / `project.yaml`
  driven by schema data generated from the upstream JetBrains schema sources
  (hidden keys, platform and product-type gating, `Since` version gating,
  already-written-key exclusion), plus `$libs.*` / `$catalog.*` reference
  completion with Gradle alias normalization.
- **Navigation** — go-to-definition for catalog references (`$libs.*`,
  `$catalog.*`), `//path` module references, and `apply` template files, both
  from YAML and (with host LSP) Kotlin sources.
- **Diagnostics** — structural YAML validation (unknown-key,
  missing-product, invalid-product-type, bad-dependency, …) plus
  `kotlin build` output parsed into per-file editor diagnostics.
- **Hover documentation** — schema KDoc for keys, parsed GAV for catalog
  references.
- **Inlay hints** — resolved `group:artifact:version` for catalog references
  and product platform expansion, plus `/* 1.0 → 1.1 */` version-upgrade
  arrows when the catalog declares a newer version of the same artifact.
- **Rename** — cross-file rename of `libs.versions.toml` catalog keys.
- **Quick fixes & intentions** — nearest-key rename, product fixes, and the
  official refactoring surface: catalog ↔ Maven coordinate conversion
  (extract / inline), template refactoring (move a section to a template,
  inline a template section or element into all referencing modules), and
  dangling `apply` reference fixes, mirroring the official Amper intentions.
- **New Project wizard generator** (API 1.24, OpenIDEA 0.1.61+) — a
  "Kotlin (Toolchain)" entry in Welcome / File › New Project › Kotlin that
  mirrors the official `kotlin` CLI 0.15.0 flow: the parameterized Kotlin
  Multiplatform application (with a checkbox per target platform — Android,
  iOS, Desktop, Web, Server — the same five `--target-platform` accepts)
  plus the four CLI templates (JVM console application, Kotlin Multiplatform
  library, Ktor server application, Spring Boot application). Generated
  skeletons match the CLI output file-for-file, and the wizard reuses the
  CLI's exact wording. Declared as `[[contributes.projectGenerators]]` (see
  `generators/kotlin-toolchain.toml` for the v1 scope notes); it runs no
  program and needs no capabilities.
- **Run/test configurations** — per-module `kotlin run` / `kotlin test`
  configurations exported from `project.yaml` / `module.yaml`, with
  platform-specific run targets for app products and Compose Hot-Reload
  entries. They drive the project's own pinned wrapper scripts when present
  (see below), falling back to a global `kotlin` on PATH otherwise.
- **Wrapper support** — the CLI writes self-bootstrapping `kotlin.bat` /
  `kotlin` scripts pinning the exact CLI version to every project root;
  the plugin drives them for runs/tests, reads the pinned version for the
  completion gates (zero process spawns), reports a missing wrapper
  ("Kotlin Toolchain is not configured", the official inspection wording)
  and CLI versions outside the modeled 0.15 schema as diagnostics, and
  offers a quick fix that adds the missing scripts. (A quick-fix-created
  sh script still needs `chmod +x` on Unix — the CLI-created pair is
  unaffected.)
- **Project tree icons** — Amper config files (`module.yaml`, `project.yaml`,
  `plugin.yaml`, `*.module-template.yaml`) carry the Kotlin Toolchain logo;
  each module directory shows its platform icon (Android, iOS, JVM, …),
  mirroring the run configuration type mapping, and library/unknown-product
  directories (e.g. KMP `shared`) carry the official brand triangle logo, as
  does the Kotlin Modules tool window.
- **Kotlin Modules tool window** — a read-only tree of the project's modules
  (app modules under the root, libraries grouped separately) with IDE module
  icons, a refresh button, double-click to open the module's `module.yaml`
  at its `product` line, and lazily expanded dependency references
  (`$libs.*` / `$catalog.*`) resolved to their catalog coordinates.
- **CLI commands** — `Build`, `Check`, `Clean`, `Package`, `Publish`,
  `Init From Template`, `New Project`, `New Module From Template` (a
  `module.yaml` skeleton copied byte-for-byte from one of the seven official
  New File templates: JVM Application, Desktop, Android, KMP Library,
  JVM Library, iOS, Custom),
  `Convert Project`, `Jaeger`, custom `kotlin do` commands, and a
  `Show Problems` diagnostic entry point.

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

A read-only tree of every module with its platform annotation, a Libraries
group, and lazily resolved catalog references.

### Diagnostics & quick fixes

![A bad-dependency diagnostic](assets/screenshots/10-diagnostic.png)

A bare Maven coordinate in a dependency list is flagged against the CLI's
rules; resolved catalog references show their GAV inlays.

![The catalog quick fix with a live diff preview](assets/screenshots/11-quickfix.png)

The quick fix converts a bare coordinate into a catalog reference, with a
before/after preview.

![Missing wrapper diagnostic](assets/screenshots/12-wrapper-missing.png)

Without wrapper scripts at the project root the plugin reports the official
wording, "Kotlin Toolchain is not configured".

![CLI version compatibility hint](assets/screenshots/13-version-older-full.png)

A wrapper pinned to an older CLI is reported against the modeled 0.15 schema,
with the fix surfaced via Alt+Enter.

## Installation

Build or download the plugin package and load it in OpenIDEA
(`Settings › Plugins`), or link this repository directory for development:

```sh
openidea-plugin link .
```

The plugin requires an OpenIDEA host with plugin API `^1.24` (0.1.61+); the
New Project wizard generator additionally needs the 1.24 host runtime.

## Building from source

```sh
cargo test                                # unit tests (mock host)
python scripts/extract_schema_data.py --check   # schema pipeline idempotency
openidea-plugin build .                   # -> dist/plugin.wasm
openidea-plugin check .                   # validate manifest & contributions
pwsh -File scripts/sync-install.ps1 -Install    # sync to the IDE plugin dir
```

## Permissions

Declared in `plugin.toml`, requested at install time:

| Capability | Used for |
| --- | --- |
| `project.read` (required) | Reading `project.yaml` / `module.yaml` / `libs.versions.toml` and project files for completion, navigation, diagnostics, project detection |
| `project.write` (required) | Creating/modifying files inside the opened project |
| `process:kotlin` (required) | Running the Kotlin Toolchain CLI subprocess (`run`, `test`, `build`, `check`, `package`, …) |
| `events` (required) | Reacting to configuration-file changes and project lifecycle |
| `storage` (required) | Persisting published-diagnostics state between runs |
| `code.semantics` (optional) | LSP-first definition/hover for `.kt` files via the host language server; silently degrades to a built-in single-file fallback when absent |
| `process:powershell` (optional) | Semi-automatic install of the JetBrains Kotlin LSP (`Kotlin Toolchain: Install Kotlin LSP` command): the host's PowerShell downloads the official Apache-2.0 distribution from download.jetbrains.com, verifies its SHA-256 and extracts it into the plugin's private directory — the wasm sandbox cannot spawn processes or unzip 368MB-class archives itself. Without the grant the command prints manual install instructions and nothing else is affected |

No network access from the plugin itself (the optional download above is
performed by the host's PowerShell on the user's behalf). No telemetry.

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
