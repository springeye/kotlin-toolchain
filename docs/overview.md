# Kotlin Toolchain for OpenIDEA — Overview

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that mirrors the
editing experience of the official JetBrains **Kotlin Toolchain** plugin for
projects using the declarative build (`project.yaml` / `module.yaml` /
`libs.versions.toml`). A thin CLI wrapper: compilation, tests and build
diagnostics come from the Kotlin Toolchain CLI (`kotlin`) subprocess.

Requires an OpenIDEA host with plugin API `^1.24` (v0.1.61+). The plugin id
is `springeye.kotlin-toolchain`.

## YAML editing support

- **Schema completion** for `module.yaml` / `project.yaml` keys, driven by
  schema data generated from the upstream JetBrains schema sources: hidden
  keys, platform and product-type gating, `Since` version gating, and
  already-written-key exclusion.
- **Reference completion** for `$libs.*` / `$catalog.*` catalog references
  with Gradle alias normalization (`-`/`_`/`.` fold into segment separators).
- **Hover documentation** — schema KDoc for keys, parsed
  `group:artifact:version` for catalog references.
- **Rename** — cross-file rename of `libs.versions.toml` catalog keys.

## Navigation

- Go-to-definition for catalog references (`$libs.*`, `$catalog.*`),
  `//path` module references, and `apply` template files, from YAML files.
- Go-to-definition for Kotlin sources via the host language server when the
  optional `code.semantics` grant is present (built-in single-file fallback
  otherwise).

## Diagnostics

- Structural YAML validation: unknown-key, missing-product,
  invalid-product-type, bad-dependency and related checks, with quick-fixes.
- `kotlin build` output parsed into per-file editor diagnostics via the
  `Show Problems` command; console `file:line:col` links open the location.

## Quick fixes and intentions

- Nearest-key rename, product fixes, and bad-dependency repairs.
- The official refactoring surface: catalog ↔ Maven coordinate conversion
  (extract / inline), template refactoring (move a section into an applied
  template; inline a template section or element into every referencing
  module), and dangling `apply` reference repairs.

## Inlay hints

- Resolved `group:artifact:version` for catalog references and product
  platform expansion.
- `/* 1.0 → 1.1 */` version-upgrade arrows when the versions catalog
  declares a newer version of the same artifact.

## Kotlin Modules tool window

- A read-only tree of the project's modules: app modules under the project
  root, libraries grouped separately, IDE module icons, a refresh button.
- Double-click opens the module's `module.yaml` docked at its `product`
  line.
- Dependencies (`$libs.*` / `$catalog.*`) expand lazily and resolve to their
  catalog Maven coordinates.

## Run and test configurations

- Per-module `kotlin run` / `kotlin test` configurations exported from
  `project.yaml` / `module.yaml` (library modules are excluded from run, per
  the official plugin behavior). Run configurations invoke
  `kotlin run -m <module>`; test configurations invoke
  `kotlin test -m <module>`.
- Configurations are typed by the module's platform (Android, iOS, JVM,
  macOS, Linux, Windows, Wasm JS, JS, plus a generic `Kotlin Module` type)
  with a per-platform icon and a plugin-managed command line; compose-enabled
  `jvm/app` modules additionally get a Compose Hot-Reload entry.
- A web-based form editor for each configuration type.

## New Project wizard generator (OpenIDEA 0.1.61+)

- A "Kotlin (Toolchain)" entry in Welcome / File › New Project › Kotlin that
  mirrors the official `kotlin` CLI 0.15.0 flow: the parameterized Kotlin
  Multiplatform application (a checkbox per target platform — Android, iOS,
  Desktop, Web, Server — the same five `--target-platform` accepts, driving
  the module layout, the `app/` grouping and the `core` module exactly as
  the CLI writes them) plus the four CLI templates: JVM console application,
  Kotlin Multiplatform library, Ktor server application, and Spring Boot
  application.
- Official template contents (verified file-for-file against CLI 0.15.0
  output across 13 generation combinations), a JDK picker, and a Project id
  field with the CLI's validation pattern. Declared via
  `[[contributes.projectGenerators]]`; runs no program and needs no
  capabilities.
- Every generated text file, including the iOS Xcode project, is produced;
  launcher icon PNGs and the iOS asset-catalog images are the only omissions.

## Project tree icons

- Amper config files (`module.yaml`, `project.yaml`, `plugin.yaml`,
  `*.module-template.yaml`) carry the Kotlin Toolchain logo; module
  directories show their platform icon; library/unknown-product directories
  and the Kotlin Modules tool window carry the official brand triangle logo.

## CLI commands

`Build` (with the official `-m`/`-p`/`-v` option table), `Check`, `Clean`,
`Package`, `Publish`, `Init From Template`,
`New Project`, `New Module From Template` (a `module.yaml` skeleton copied
byte-for-byte from one of the seven official New File templates: JVM
Application, Desktop, Android, KMP Library, JVM Library, iOS, Custom),
`Convert Project` (with the official `--pom` /
`--overwrite-existing` / `--enable-compatibility-plugins` options), `Jaeger`
(with the official `--open-browser` / `--preload-existing-traces` /
`--jaeger-port` / `--jaeger-version` option table), `Generate Keystore`
(`kotlin tool generate-keystore` with all six official options; passwords are
passed straight to the CLI process and never stored by the plugin), `Run Task`
(the hidden `kotlin task` command with repeatable task names), `Run` and
`Test` with the full official option tables (`-m`/`-p`/`-d`/`-v`,
`--main-class`, `--jvm-args`, `--port`, `--include-classes`/`--exclude-classes`,
`--include-tag`/`--exclude-tag`, `--format`, ...), the six
`kotlin show` reports (`Show Modules` / `Show Settings` /
`Show Dependencies` / `Show Tasks` / `Show Checks` /
`Show Custom Commands`, each opening a log tab with its official option
table), custom
`kotlin do` commands, semi-automatic JetBrains Kotlin LSP installation
(`Install Kotlin LSP`), quick run/test from editor and project-view menus,
and a `Show Problems` diagnostic entry point.

## Permissions

Required: `project.read`, `project.write`, `process:kotlin`, `events`,
`storage`. Optional: `code.semantics` (host language server for Kotlin
sources), `process:powershell` (semi-automatic Kotlin LSP download performed
by the host on the user's behalf). No network access from the plugin itself;
no telemetry. The New Project generator derives no capabilities.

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
