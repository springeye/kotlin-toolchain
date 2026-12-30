<!-- Archived internal working document. The user-facing README lives at the
repository root (README.md / README.zh-CN.md). This is the English rendering
of the original internal document; the original Chinese text is preserved in
[internals.zh-CN.md](internals.zh-CN.md). -->

> **Archived / historical:** this internal working document is kept for
> background only and does not reflect the current plugin (v0.1.4). Several
> features described below (document indexer, `sync` command, `kt-build`,
> test-tree parsing, status item) were removed or never shipped; see
> [README](../README.md) and [overview](overview.md) for current behavior.

# Kotlin Toolchain (internal working document, archived)

OpenIDEA plugin replicating the core experience of the JetBrains IntelliJ
**Kotlin Toolchain plugin (31850)** — recognizes Kotlin projects built with
the Kotlin Toolchain (declarative build, `project.yaml` / `module.yaml` /
`libs.versions.toml`), providing YAML completion and navigation, structural
diagnostics, per-module run/test execution configurations, and `kotlin test`
output parsing into a test tree.

The plugin is a **thin CLI wrapper**: all semantics (compile, test,
diagnose, run) come from the Toolchain CLI (`kotlin`, 0.14.1) subprocess
output; the plugin does no compiler integration (see
`docs/adr/0001-thin-cli-wrapper.md`).

## Capability rationale

`plugin.toml` `[capabilities] required`, one rationale per entry:

| Capability | Rationale |
| --- | --- |
| `project.read` | Read `project.yaml` / `module.yaml` / `libs.versions.toml` and project files: YAML completion and definition navigation, structural diagnostics (unknown-key / missing-product / invalid-product-type / bad-dependency), execution-config export, project detection. Publishing diagnostics is unlocked by this capability too (SDK `host.rs:2097-2099`; the name `diagnostics.publish` does not exist in plugin API 1.24 — verified via `openidea-plugin check` rejecting it as an unknown capability, so it is not declared). |
| `project.write` | Create/modify files inside the opened project (only written on demand; declared as the install-time authorization boundary). |
| `process:kotlin` | Run Toolchain CLI subprocesses: per-module `kotlin run` / `kotlin test` (execution configurations), `kotlin build` (boxed diagnostics source for the show-problems command), `kotlin test --format=teamcity` (test-tree main path). Code calls it uniformly by the declared name `kotlin` (the `KOTLIN_PROGRAM` constant at `src/cli.rs:7`); at grant time the host resolves it via PATH and pins it (absolute path + content hash); on Windows the `.bat` wrapper is handled by the PATH resolution mechanism (verified via `openidea-plugin check .` accepting the `process:kotlin` declaration name). |
| `events` | Subscribe to lifecycle events: refresh project-detection status items when configuration files under the project root change on `FilesChanged`; set the `kotlinToolchain.active` context key on project activate/deactivate. |
| `storage` | Plugin-scoped KV persistence: `show-problems` records the list of paths published in the previous round (`kotlin-toolchain/published-problems`) and publishes an empty set for stale paths after a passing build; later caches (catalog keys etc.) reuse the same storage. |

One optional capability is also declared:

| Capability | Rationale & degradation semantics |
| --- | --- |
| `code.semantics` (optional) | LSP-first semantic queries: definition / hover for `.kt` files prefer the host language server (`Project::lsp_definition` / `lsp_hover_info`, API 1.21, trusted projects and event-driven providers only). **Degradation**: when the grant is absent, the project is untrusted (LSP errors), or the LSP returns an empty set, definition silently falls back to the built-in regex route (`src/kotlinnav.rs::definition_at`, matching `class`/`fun`/`object` declarations in the file) and hover returns None — no dialogs, no behavior anomalies, identical to not declaring the capability. |

## Features

- **Config completion + navigation**: key completion for `module.yaml` /
  `project.yaml` (schema-key table, `$libs.*` / `$catalog.*` reference
  completion) and go-to-definition.
- **Structural diagnostics**: instant YAML validation — unknown-key,
  missing-product, invalid-product-type, bad-dependency.
- **Per-module execution configurations**: run and test configurations
  exported from `project.yaml` / `module.yaml` (`kotlin run -m <id>` /
  `kotlin test -m <id> --format=teamcity`); above 900 entries truncated
  run-first with a Warn log.
- **Run-target expansion**: app-type products
  (android/ios/macos/linux/windows/wasm-js/js) emit
  `run -m <id> -p <platform>` configurations from a mapping table (`-p`
  accepts leaf platform names only, verified against 0.14.1; ios/app defaults
  to `iosSimulatorArm64`); modules with `compose: enabled` under
  `settings:` additionally get a Compose Hot-Reload configuration
  (`--compose-hot-reload`; a kmp library needs the jvm platform, `-p jvm`
  added automatically); Ktor/Spring template modules (product: jvm/app) are
  covered by the generic run configuration.
- **Init project from template**: the command "Kotlin Toolchain: Init From
  Template" (`kt-init`) is a thin wrapper over `kotlin init`. The argument is
  a template id; the four-template list was verified with local
  `kotlin init --help`: `jvm-cli` | `kotlin-multiplatform-library` |
  `ktor-server` | `spring-boot-kotlin`. The command always appends `--no-ai`
  (`src/cli.rs::kotlin_init_command` unconditionally; required for
  non-interactive use) plus `--no-git`; granted via `process:kotlin`
  (already in required).
- **Quick run/test commands**: `Run Kotlin (current module)` /
  `Test Kotlin (current module)` (`run-kotlin` / `test-kotlin`) start the
  current module's run/test configuration via `host::start_run`. Menus:
  editor context menu on `.kt` files, project-view context menu (selected
  item walks up to the nearest `module.yaml` to locate the module).
- **One-shot command batch**: `Kotlin Toolchain: Clean / Check / Package /
  Convert Project / Jaeger` (`kt-clean` / `kt-check` / `kt-package` /
  `kt-convert` / `kt-jaeger`), all delegating to the host spawn via
  `host::open_log_tab` with output following (`kotlin clean`, `kotlin check`,
  `kotlin package`, `kotlin tool convert-project`, `kotlin tool jaeger`).
- **Remaining CLI wrapper commands (P3 batch)**: thin log-tab forwarders
  completing the measured CLI surface — `kt-consent <give|revoke|show>`
  (`data-collection-consent`), the four `ide-integration` subcommands
  (`kt-ide-commonize` / `kt-ide-generate-klibs` / `kt-ide-manage-xcode` /
  `kt-ide-prepare-compose-resources`), `kt-update`, the four JDK tools
  (`kt-jdk-jstack` / `kt-jdk-jmap` / `kt-jdk-jps` / `kt-jdk-jcmd`, tool
  arguments forwarded after `--`), `kt-klib` (`--kotlin-version` +
  arguments after `--`), and `kt-xcode-integration`. Options pass through
  the official tables in `src/cli.rs` (all measured against local
  `--help`); descoped: `clean-shared-caches` (deprecated alias of
  `clean --shared`), `generate-completion` (shell completions, meaningless
  in an IDE log tab), bare `tool jdk` (runs nothing without a subcommand).
- **Test output parsing**: test configurations parse output into a test
  tree — main path is the `--format=teamcity` machine-readable event stream
  (`##teamcity[...]`, including `|0x....` Unicode escape decoding for
  Chinese), pretty text output as fallback; `select_tests` maps IDE-selected
  tests to `--include-classes=<FQN>` arguments.
- **Show Problems command**: the menu command "Kotlin Toolchain: Show
  Problems" runs `kotlin build` and parses boxed compile errors into
  per-file editor diagnostics.
- **Console location links**: `file:line:col` links in `kotlin` output are
  handled by the `Kotlin Toolchain: Open Location` command
  (`kotlin-toolchain.open-location`), jumping to the file's line/column (the
  host requires the target command to be declared under
  `[[contributes.commands]]`, hence the dedicated entry).
- **Manual sync command**: "Sync Kotlin Toolchain Project" (`sync`)
  re-reads `project.yaml` / `module.yaml` and refreshes status items and the
  `kotlinToolchain.active` context key (manual entry beyond automatic
  `FilesChanged` refresh).
- **Kotlin source indexing (self-built fallback)**: the plugin declares
  `[[contributes.documentIndexers]] extensions = ["kt"]` and provides
  definition / diagnostics providers for `.kt` — the host supplies syntactic
  symbols and the plugin adds definitions/references edges (cross-file
  navigation remains limited by known-limitation item 7).
- **Editor hints and rename**: inlay hints in YAML (resolved
  `group:artifact:version` for `$catalog` references / product platform
  expansion) and a rename provider (`libs.versions.toml` catalog keys, cross-file).
- **Project detection + status item + refresh**: opening a project detects
  `project.yaml` at the root to identify a Toolchain project, sets a status
  item (id `kotlin-toolchain`, tooltip lists module count) and the
  `kotlinToolchain.active` context key; `FilesChanged` auto-refreshes status
  items when configuration files change (run configurations are export-type,
  re-read by the host automatically).

## Known limitations (as-is)

1. **`.kt` LSP degradation**: the plugin does not provide semantic LSP for
   Kotlin sources (no cross-file type resolution), only the YAML
   structure-level completion/diagnostics/navigation above. Semantic ability
   relies entirely on the CLI subprocess and (for definition) the host
   language server.
2. **Debugging is manual attach**: the plugin does not create debug
   sessions automatically. Steps: start the program with the plugin's run
   configuration, then in the IDE choose **Attach to Process** and select
   the `kotlin-debug-adapter` process. (Phase-1 verification of attach
   success was pending at archival time.)
3. **CLI 0.14.1 anchoring**:
   - The `kotlin show problems` subcommand does not exist in 0.14.1
     (verified: no such subcommand); the diagnostics source parses `kotlin
     build` boxed output instead.
   - `select_tests` emits `['test','--include-classes=<FQN>']` **without
     `-m`**, relying on the configuration cwd to locate the module.
4. **Multi-project set_context global key**: `kotlinToolchain.active` is a
   global context key; with multiple project windows the last refresher
   wins (Toolchain + Gradle dual-project scenario untested).
5. **The test-tree parser can still miss tests if future CLI versions change
   the teamcity format**: the primary contract is anchored to fixtures
   captured from 0.14.1 (commit f53674b) at `docs/fixtures/kotlin-test/`.
   Malformed or drifted lines and orphaned events are tolerated: recoverable
   tests are kept and a warning node (`Test output parsing warning - results
   may be incomplete`) lists what could not be parsed, but new output shapes
   still need a parser update for full accuracy.
6. **The test tree depends on `kotlin.bat` via cmd; when the host process
   PATH is too long the wrapper fails to detect the distribution**: cmd's
   command-line limit is 8191 characters; a host PATH beyond that makes the
   `kotlin.bat` wrapper fail with `failed to detect the distribution
   version` (observed on a real machine: a 14595-character PATH triggered
   it). Not a plugin defect; the host needs a shorter PATH.
7. **`.kt` semantic navigation is single-file fallback**: definition only
   resolves within the currently open `.kt` file; cross-file navigation
   requires kotlin-lsp, which this plugin does not provide.

## Verification

- `cargo test`: unit tests against the SDK mock host.
- `openidea-plugin build .`: passes → `dist/plugin.wasm`
  (wasm32-wasip2 release, plugin API 1.24).
- `openidea-plugin check .`: passes (`ok`).
- Screenshots: TODO (to be added after real-machine smoke testing; no
  screenshot files committed).

## Build & install

```sh
cargo test                # logic tests (mock host)
openidea-plugin build .   # -> dist/plugin.wasm
openidea-plugin check .   # validate manifest & contributions like an install
openidea-plugin link .    # load this directory in the IDE (Settings › Plugins)
```

`build` only produces `dist/plugin.wasm`; a full install package also needs
`plugin.toml` and `icons/`. `scripts/sync-install.ps1` assembles the three
into the full package directory `dist/plugin/` and validates with
`openidea-plugin check`:

```sh
pwsh -File scripts/sync-install.ps1            # assemble + validate dist/plugin/
pwsh -File scripts/sync-install.ps1 -Install   # also sync to the IDE plugin dir
pwsh -File scripts/sync-install.ps1 -To <dir>  # also sync to a given directory
```

Note: the `openidea-plugin` CLI itself has no install subcommand (verified
via `--help`); the dev machine currently uses `link .` (links.json points at
this repository root where plugin.toml + icons/ + dist/plugin.wasm are all
present). `-Install` syncs a full package following the installed-package
convention (a directory named after the plugin id inside the plugins
directory, manifest at its root) for the formal non-link install path.
