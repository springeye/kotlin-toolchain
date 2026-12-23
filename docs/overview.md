# Kotlin Toolchain for OpenIDEA — Overview

An [OpenIDEA](https://github.com/l0ng-ai/openidea) plugin that mirrors the
editing experience of the official JetBrains **Kotlin Toolchain** plugin for
projects using the declarative build (`project.yaml` / `module.yaml` /
`libs.versions.toml`). A thin CLI wrapper: compilation, tests and build
diagnostics come from the Kotlin Toolchain CLI (`kotlin`) subprocess.

Requires an OpenIDEA host with plugin API `^1.24` (v0.1.61+). Plugin id:
`springeye.kotlin-toolchain`.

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
- **Local only** — no network access from the plugin, no telemetry.

## Editing

### Completion

- **Schema completion** for `module.yaml` / `project.yaml` keys, driven by
  schema data generated from the upstream JetBrains schema sources: hidden
  keys, platform and product-type gating, `Since` version gating, and
  already-written-key exclusion.
- **Reference completion** for `$libs.*` / `$catalog.*` catalog references
  with Gradle alias normalization (`-`/`_`/`.` fold into segment separators).

### Hover & inlay hints

- **Hover documentation** — schema KDoc for keys, parsed
  `group:artifact:version` for catalog references.
- **Inlay hints** — resolved `group:artifact:version` for catalog references
  and product platform expansion; `/* 1.0 → 1.1 */` version-upgrade arrows
  when the versions catalog declares a newer version of the same artifact.

### Navigation & rename

- **Go-to-definition** for catalog references (`$libs.*`, `$catalog.*`),
  `//path` module references, and `apply` template files, from YAML files.
- **Kotlin sources** — go-to-definition via the host language server when the
  optional `code.semantics` grant is present (built-in single-file fallback
  otherwise).
- **Rename** — cross-file rename of `libs.versions.toml` catalog keys.

## Diagnostics & quick fixes

- **Structural YAML validation**: unknown-key, missing-product,
  invalid-product-type, bad-dependency and related checks, with quick-fixes.
- **`kotlin build` diagnostics**: output parsed into per-file editor
  diagnostics via the `Show Problems` command; console `file:line:col` links
  open the location.
- **Quick fixes**: nearest-key rename, product fixes, and bad-dependency
  repairs.
- **Official refactoring surface**: catalog ↔ Maven coordinate conversion
  (extract / inline), template refactoring (move a section into an applied
  template; inline a template section or element into every referencing
  module), and dangling `apply` reference repairs.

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

- **Read-only module tree**: app modules under the project root, libraries
  grouped separately, IDE module icons, a refresh button.
- **Open on click**: double-click opens the module's `module.yaml` docked at
  its `product` line.
- **Dependencies** (`$libs.*` / `$catalog.*`) expand lazily and resolve to
  their catalog Maven coordinates.

### Project tree icons

- **Amper config files** (`module.yaml`, `project.yaml`, `plugin.yaml`,
  `*.module-template.yaml`) carry the Kotlin Toolchain logo; module
  directories show their platform icon; library/unknown-product directories
  and the Kotlin Modules tool window carry the official brand triangle logo.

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
| New Module From Template | Insert a `module.yaml` skeleton copied byte-for-byte from one of the seven official New File templates: JVM Application, Desktop, Android, KMP Library, JVM Library, iOS, Custom. |
| Generate Module Skeleton | Project-view right-click on a module directory: fill in the minimal CLI-template source files for its module type without overwriting existing files, and merge missing settings/dependencies into `module.yaml` (Ktor / Spring Boot / Android). |
| Convert Project | Convert a project, with the official `--pom` / `--overwrite-existing` / `--enable-compatibility-plugins` options. |
| Jaeger | Jaeger tracing, with the official `--open-browser` / `--preload-existing-traces` / `--jaeger-port` / `--jaeger-version` option table. |
| Generate Keystore | `kotlin tool generate-keystore` with all six official options; passwords are passed straight to the CLI process and never stored by the plugin. |
| Run Task | The hidden `kotlin task` command with repeatable task names. |
| Run / Test | Run or test with the full official option tables (`-m`/`-p`/`-d`/`-v`, `--main-class`, `--jvm-args`, `--port`, `--include-classes`/`--exclude-classes`, `--include-tag`/`--exclude-tag`, `--format`, ...). |
| Show Modules / Settings / Dependencies / Tasks / Checks / Custom Commands | The six `kotlin show` reports, each opening a log tab with its official option table. |
| Custom commands | Run custom `kotlin do` commands. |
| Install Kotlin LSP | Semi-automatic JetBrains Kotlin LSP installation. |
| Quick run/test (editor & project-view menus) | Run or test the current module straight from the right-click menu. |
| Show Problems | Diagnostic entry point that parses `kotlin build` output into editor diagnostics (see above). |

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
