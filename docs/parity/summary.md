# 1:1 Parity Gap — Human-Readable Brief (2026-12-19)

This page is a 3-minute summary; the full row-by-row cross-check, evidence paths and complete lists
are in `gap-report.md` alongside it. Baseline: our plugin `springeye.kotlin-toolchain` v0.1.4
(HEAD `ca64295`) vs the official JetBrains plugin 263.9005.22 and CLI v0.15.0.

## Bugs in the current code

1. **Wrong diagnostic ID for a missing `product`**: `official_id("missing-product")` returns `MissingProperties`, but that is not an official DiagnosticId (it is the `MissingPropertiesProblem` class); the official ID is `FrontendDiagnosticId.ProductNotDefined`. Fix: change the mapping in `src/diagnostics_check.rs:59-65,871`, plus the header comment repeating the wrong wording at line 12 and the tests.
2. **`kt-init` duplicates `--target-dir`, and `kt-new` accepts an Init-only option**: the command line gets `--target-dir` twice and `kt-new` accepts `--target-dir` although official `kotlin new` has no such option, because `SCAFFOLD_OPTIONS` (`src/cli.rs:105-123`) and `scaffold_command` (`src/lib.rs:1399-1423`) both carry it. Fix: split `INIT_OPTIONS` / `NEW_OPTIONS` and add regression tests.
3. **`kt-publish` lacks options**: it only wraps `publish <repository-id>` (`src/lib.rs:1300-1317`), while the official command also accepts `-m/--module` (repeatable) and `--transitive`/`--non-transitive`. Fix: add `PUBLISH_OPTIONS` and parse options after the repository token.
4. **Test configurations emit teamcity output with no consumer**: test configs still pass `--format=teamcity` with `framework: "plugin"` (`src/runconfigs.rs:129-148`), but since P10 removed the `test_results` provider (`src/lib.rs:1063-1077`) nothing consumes it. Fix: either restore our own test tree, or drop both flags and document plain output.
5. **Forwarded CLI diagnostics carry no official ID and trigger only manually**: all diagnostics from `show-problems` carry the generic code `cli-forward` (`src/lib.rs:126-162`) with no official DiagnosticId mapping, and there is no planned save-triggered debounce. Fix: add debounced save-triggered forwarding plus a text-to-official-ID mapping table with snapshot tests.
6. Two smaller issues: forwarded ranges are hard-coded to one column instead of the official key/value span (`src/lib.rs:144-149`); `plugin.yaml` is listed in `plugin.toml` fileIcons, but the provider gate `is_toolchain_yaml` only knows module/project/template (case-sensitive) and never serves `plugin.yaml` (`src/lib.rs:207-213`, `plugin.toml:438`).

## Official features we lack (highlights)

- **Commands never exposed**: most of the `tool` sub-tree is missing (`tool jdk` + 4 JDK tools, `generate-keystore`, `klib`, `xcode-integration` all absent; `tool jaeger` / `tool convert-project` are wrapped without option pass-through); `show` (6 subcommands), `update`, `task`, `ide-integration` (4), `data-collection-consent` (3), `generate-completion`, `clean-shared-caches`, `compose-hot-reload-mcp-server` are all missing; there is no standalone `kt-build` log-tab command or option table either.
- **`plugin.yaml` support entirely missing**: official `isAmperFile` includes `plugin.yaml` and mixed-case file names; it has its own schema completion, inspections, folding, task actions, 17 PluginDiagnosticIds and quickfix families, none of which we serve.
- **Large quickfix / intention shortfall**: official ships 84 action classes + 21 factories + 5 contributors + 10 XML intentions; we have 14 YAML text-edit families. All Kotlin / plugin-UAST families are missing (mostly SDK-blocked, P3), and over half the YAML families are missing too (e.g. `RegisterModuleFix`, `CreateProjectFileWithModule`, `SortProjectModuleListFix`, enable compose/plugin — many are S).
- **Value completions missing**: of 10 official valueCompletionProviders we partially cover 4; missing are Kotlin/Java main-class values, `//dir` completion for `project.yaml modules` (`AmperModuleDirectoryCompletionProvider`), task name, Swift package, plugin settings/task; of the 15 schema-completion methods we also lack modifier-variant suggestions (`property@platform`, `test-property`, P1), Variant `!tag`, known string/int values, context modifiers, external-dependency omit set, etc.
- **Diagnostics missing**: only 1 of 10 official inspections is replicated (`AmperNoBuildSystemConfigured`); 3 feasible offline P1 gaps are `AmperEmptyModuleInspection`, `AmperModuleNotInProject`, `AmperCanConvertToCatalogVersion` (quickfix exists, diagnostic not emitted); the generic baseline `UnknownEnumValue` / `TypeMismatch` / `MissingValue` (plus `NoValueForRequiredProperty`, `ModuleListShouldBeSorted`) is missing; most of the 148 DiagnosticIds across 6 enums are uncovered, plus 36 `KotlinSchemaBuildProblem` and other non-enum diagnostics (mostly plugin/Kotlin model, P3).
- **No save-triggered diagnostic forwarding**: only the manual `show-problems` command runs the CLI and forwards boxed diagnostics; no open/save-time validation.
- **Other big gaps (mostly SDK-blocked, P3 track-only)**: sync pipeline, project open/link, code vision, run line markers, debug runners, profiler, Android/iOS/Ktor/SpringBoot integrations, SwiftPM, TOML catalog inspections, reference search.

## Suggested order of work

- **Batch A — correctness + cheap P1 wins** (mostly S, one PR): fix the `official_id` mapping, split init/new option tables, add the `kt-build` wrapper, `AmperModuleDirectoryCompletionProvider`, paired quickfixes, the two P1 inspections.
- **Batch B — diagnostics pipeline** (M, one PR): debounced save-triggered CLI forwarding + official-ID mapping + dependency-stage handling, and a set of offline P1/P2 diagnostics (`UnknownEnumValue`, `TypeMismatch`/`MissingValue` baseline, Maven coordinates, template loops, etc.).
- **Batch C — completion depth** (M/L, one or two PRs): modifier variants, Variant `!tag`, known string/int values, exclusion rules, nested lookup, plus Kotlin/Java main-class value providers.
- **Batch D — command surface** (S/M, one PR): thin wrappers for `show` (6), `task`, `tool convert-project`/`jaeger` option tables, `generate-keystore`, `tool jdk` (+4), `update`, and `publish` options.
- **Batch E — quickfix families** (M, one or two PRs): project/module wiring fixes, dependency/publishing/platform factories, keystore and source-folder generation.
- **Batch F — `plugin.yaml` surface** (L, separate PRs): shared file gate first, then plugin.yaml schema subset + completion/diagnostics/text quickfixes.
- **Batch G — navigation/rename/references** (M): wire references once the SDK adds ReferencesProvider, then enum-value/path/template renames.
- **Batch H — wrapper runtime fetch** (M): `ConfigureAmperFix` parity via optional `process:powershell` to fetch the latest version and templates.
- **Batch I — blocked on host SDK / out of reach** (P3, track only): run-config fields, debugging, code vision, sync, plugin UAST, platform integrations, etc.

## Totals

- **P1**: 14 rows, 20 nominal hours (12 S + 2 M).
- **P2**: 168 rows, 330 nominal hours (114 S + 54 M).
- **P3**: 197 rows, 1280 nominal hours (88 S + 70 M + 2 L + 37 XL).
- **Total**: 379 rows, S 214 / M 126 / L 2 / XL 37, 1630 nominal hours.
- Notes: S=1h, M=4h, L=12h, XL=24h; replicated items and P10 deliberately cut features excluded. P1's 20h excludes the bug findings F1/F2/F6/F8 that overlap §3 (about +14h if counted separately). P3 is dominated by 37 XL SDK-infeasible items (XL alone accounts for 888h); it is a ceiling, not a backlog.
- Full detail, evidence paths and fixes: `gap-report.md` (Chinese twin: `gap-report.zh-CN.md`).
