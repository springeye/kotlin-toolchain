# 1:1 Parity Gap Report — 2026-12-19

> 👉 Human-readable brief: see `summary.md` (this report is the row-by-row working cross-check).
> 👉 Final feasibility verdict: see `feasibility-verdict.md`.

Scope (audit baseline, 2026-12-19): plugin `springeye.kotlin-toolchain` v0.1.4 (repo HEAD
`ca64295`) versus official JetBrains plugin `org.jetbrains.kotlin-toolchain` 263.9005.22 and
Kotlin Toolchain CLI v0.15.0.
Status update (2026-12-22): the plugin is now at v0.1.7 (HEAD `4b0ba8f`); the feasible
P1/P2 surface and the P3 high-value/medium-value batches have landed (PRs #2, #9, #10, #25,
#26, #27, #31–#36). Individual §3 rows updated below with per-row DONE markers; the totals
and remaining scope statements describe the audit snapshot unless marked otherwise. See
`feasibility-verdict.md` for the implemented-state reconciliation.
Method: cross-check of every item in the freshly restored ground truth against the current
`src/` and `plugin.toml`; prior notes were reconciled against the new measurements and the new
measurements win. No tracked repo file was modified.

Ground-truth inputs (authoritative):
- `.superpowers/sdd/2026-12-19-reference-restore/ground-truth-cli.md` (19 CLI commands, 16 visible + 3 hidden; 8 IDE actions; nested subcommands; root options)
- `.superpowers/sdd/2026-12-19-reference-restore/ground-truth-editor.md` (10 intentions, 10 valueCompletionProviders, 10 localInspection, 13 runConfigurationProducer, 84 quickfix/action classes, 21 factories, 5 contributors, `AmperSchemaCompletionProvider` 15 methods, 6 DiagnosticId enums + non-enum diagnostics)
- `.superpowers/sdd/2026-12-19-reference-restore/report.md` (versions, hashes)
- Official evidence roots: `_ref_official-plugin/plugin-xml/plugin.xml` (+ 16 module descriptors), `_ref_official-plugin/decompiled/<module>/…` (Vineflower output; paths below are relative to this directory unless prefixed), `_ref_kotlin-toolchain/` (upstream tag `v0.15.0`, commit `cfb9126615ffd3adedafb203fb58ed9edfd70a6f`).

## 0. Headline summary

- The new measurements expose five surfaces that prior notes undercounted or never named:
  1. **19 CLI commands (16 visible + 3 hidden)** instead of the previously quoted "17"; the whole
     `tool` sub-tree (`jaeger`, `jdk` + 4 JDK tools, `generate-keystore`, `klib`, `xcode-integration`,
     `convert-project`), `show` (6 subcommands), `ide-integration` (4), `data-collection-consent` (3),
     `clean-shared-caches`, `compose-hot-reload-mcp-server`, `generate-completion`, `task`, `update`.
  2. **84 quickfix/intention action classes** (56 top-level + 17 nested + 11 indirect) plus
     21 `AmperBuildProblemQuickFixFactory` factories and 5 contributors — prior notes used "~45".
     We currently ship 14 action families (all YAML text edits); most Kotlin/plugin-UAST families
     and half the YAML families are missing.
  3. **10 valueCompletionProviders** (8 `intellij.amper` + 2 `intellij.amper.kotlin`) instead of 8;
     the two Kotlin-module providers (`AmperKotlinMainClassCompletionProvider`,
     `AmperPluginSettingsClassCompletionProvider`) and `AmperPluginTaskCompletionProvider`,
     `AmperTaskNameCompletionProvider`, `AmperModuleDirectoryCompletionProvider`,
     `AmperSwiftPackageDependencyCompletionProvider` were never previously tracked.
  4. **148 DiagnosticId enum entries across 6 enums** (`FrontendDiagnosticId` 65, `TreeDiagnosticId` 53,
     `PluginDiagnosticId` 17, `ProjectDiagnosticId` 11, `ProvisioningDiagnosticId` 1,
     `AndroidSdkProvisioningDiagnostic` 1) plus non-enum diagnostics (`KotlinSchemaBuildProblem` 36,
     `FailedToAcceptAndroidLicenseId`, 32 `DependencyResolutionDiagnostics` strings). Prior notes said
     "56" or "68 + 53 = 121"; the 68 figure contained three Ktor OpenAPI IDs that do not exist in
     v0.15.0, and four enums plus all non-enum diagnostics were previously unrecorded.
  5. **`plugin.yaml` is part of the official `isAmperFile` gate** (`FileUtilsKt.kt:isAmperFile` includes
     `plugin.yaml`, case-insensitive file names), with its own completion providers, inspections,
     folding, task actions and quickfix families. Our providers do not serve `plugin.yaml` at all
     (only `plugin.toml` fileIcons lists it).
- Additional headline findings (bugs/inconsistencies in current code, §4):
  `official_id("missing-product")` returns `MissingProperties`, which is not an official DiagnosticId
  (the official ID is `FrontendDiagnosticId.ProductNotDefined`); `SCAFFOLD_OPTIONS` makes `kt-init`
  duplicate `--target-dir` and lets `kt-new` pass an Init-only option; forwarded CLI diagnostics all
  carry the generic code `cli-forward` with no official-ID mapping; test configs request
  `--format=teamcity` while the test-results provider was removed in P10.
- P1 list (high user value, feasible inside the OpenIDEA SDK) — details in §3 and §6:
  - Fix `official_id` mapping and split the `init`/`new` option tables (S, correctness).
  - `kt-build` log-tab command + option table (S).
  - Save-triggered debounced CLI diagnostics forwarding (currently only manual Show Problems) (M).
  - Offline diagnostics: `AmperEmptyModuleInspection`, `AmperModuleNotInProject`, `UnresolvedTemplate`,
    `DeprecatedEnumValue`/`DeprecatedProperty`, generic `UnknownEnumValue`/`TypeMismatch`/`MissingValue`
    baseline, `ModuleListShouldBeSorted` (S–M each).
  - Completion: modifier-variant suggestions (`property@platform`, `test-property`), Kotlin/Java main-class
    value completion, `project.yaml modules` `//dir` completion, variant `!tag` completion (S–M each).
  - Paired quickfixes: add-platforms (`AddPlatformsToLibQuickFix`/`AddPlatformsToModuleFix`/
    `ModuleDependencyPlatformsQuickFixFactory`), `SetEmptyObjectFix`, `SortProjectModuleListFix`,
    module registration (`RegisterModuleFix`/`CreateProjectFileWithModule`), enable/disable compose,
    enable plugin (S each).
- Totals per priority are in §5 (computed from every row in §3).

## 1. Status, feasibility, effort and priority vocabulary

Status values used for every official item:
- **Replicated** — current plugin provides an equivalent user-facing behavior.
- **Partial** — some behavior exists; named residual differences remain.
- **Not replicated** — official behavior absent from current plugin.
- **Not feasible-SDK** — official behavior depends on a host/IDE mechanism the OpenIDEA SDK does not
  expose (the specific missing capability is named in the feasibility column).
- **Deliberately cut in P10** — own (non-official) feature removed by the 2026-12-17 P10 alignment;
  listed only in Appendix A with restore cost, never counted as a parity gap.

Feasibility ruling: the SDK channel/capability that would be needed, e.g. `providers code-actions`
(`CodeAction` edits, existing files only), `file_actions` (`FileOperation::Create`), `commands` +
`host::open_log_tab(ProcessLog)`, `host::run_command`, `Project::read_file/find_files/search_text`,
`diagnostics` provider, `inlay-hints`, `rename`, `code.semantics` LSP calls, `process:powershell`
(optional), or a host API that does not exist (stated explicitly).

Effort scale: **S** ≤ 1 h, **M** ≤ half day (nominal 4 h), **L** = 1–2 days (nominal 12 h),
**XL** > 2 days (nominal 24 h). Priority: **P1** high user value & feasible; **P2** feasible, lower
value or higher cost; **P3** infeasible under the SDK or not worth it. Totals in §5 use nominal hours
S=1, M=4, L=12, XL=24.

Evidence rule: every table row about official behavior cites the file path in
`_ref_official-plugin/` or `_ref_kotlin-toolchain/` taken from the ground truth.

## 2. Reconciliation with prior notes

| Surface | Prior note (source) | New authoritative measurement | Reconciliation / items previously unknown or undercounted |
|---|---|---|---|
| CLI commands | "官方 17 命令" (`.superpowers/sdd/2026-12-17-p9-audit/drift-list.md` heading) | 19 top-level names; 16 visible + 3 `hiddenFromHelp` (`clean-shared-caches`, `ide-integration`, `task`) (`ground-truth-cli.md` §1) | 17 was never enumerated. Previously unaddressed: `clean-shared-caches`, `compose-hot-reload-mcp-server`, `data-collection-consent`, `generate-completion`, `ide-integration`, `show`, `task`, `update`, and the `tool` sub-tree (`jdk` + `jstack/jmap/jps/jcmd`, `generate-keystore`, `klib`, `xcode-integration`). |
| IDE actions | Not enumerated; prior notes only referenced sync/profiler generically | 8 action IDs (`ground-truth-cli.md` §2, `plugin.xml:354-375`) | New list: `Amper.SyncProject`, `Amper.RunCodeGeneration`, `AddFileAsAmperProject`, `RemoveFileAsAmperProject`, `AmperExtractTemplateAction`, `NewAmperFile`, `ConvertProjectToAmperExperimental`, `Amper.ShowTestMetadata`. |
| Inspections | "11 inspection" (`docs/superpowers/specs/2026-12-16-full-parity-design.md:14`, ANALYSIS.md) | 10 `<localInspection>` registrations, 16 classes incl. 6 bases (`plugin.xml:239-248`) | Prior 11 was an overcount (likely base/helper counted); the registered set is 10. |
| Quickfix/intentions | "~45 quick-fix" (`docs/superpowers/plans/2026-12-16-full-parity-p2-p3-p4.md` appendix; ANALYSIS.md) | 84 action classes = 56 top-level + 17 nested direct + 11 indirect; 21 factories; 5 contributors; 10 XML intentions (`ground-truth-editor.md` §2, §6) | Undercounted: all 17 nested classes, 11 indirect subclasses, 21 factory-only actions, 4 of 10 XML intentions beyond our 6 implemented families; and the entire plugin-UAST family (tasks/configurables). |
| Diagnostic IDs | "56 项 FrontendDiagnosticId" (drift-list D4-1) and "Frontend 68 + Tree 53 = 121" (`docs/cli-diagnostics-forwarding-plan.md:8-11`, appendix A) | Frontend 65, Tree 53, Plugin 17, Project 11, Provisioning 1, AndroidSdkProvisioning 1 = 148; non-enum: `KotlinSchemaBuildProblem` 36, `FailedToAcceptAndroidLicenseId`, 32 `DependencyResolutionDiagnostics` strings (`ground-truth-editor.md` §8) | The old 68 list added `KotlinVersionDoesNotSupportKtorOpenApi`, `KtorOpenApiWithDisabledKtor`, `KtorVersionDoesNotSupportOpenApi`, none of which exist in v0.15.0 (`_ref_official-plugin/decompiled/amper/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt`, `_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt`: 65 entries incl. 2 deprecated). `ProjectDiagnosticId`, `PluginDiagnosticId`, provisioning enums, all non-enum diagnostics and the `MissingProperties` mis-mapping were previously unrecorded. |
| valueCompletionProviders | "8 个 valueCompletionProvider" (design doc §"官方功能全景") | 10 registrations (8 `intellij.amper` + 2 `intellij.amper.kotlin`), 10 implementing classes (`plugin.xml:171-178`, `:632-633`) | The 2 Kotlin ones (`AmperKotlinMainClassCompletionProvider`, `AmperPluginSettingsClassCompletionProvider`) and, beyond the 4 previously named (catalog, module dependency, main class, template), `AmperModuleDirectoryCompletionProvider`, `AmperPluginTaskCompletionProvider`, `AmperSwiftPackageDependencyCompletionProvider`, `AmperTaskNameCompletionProvider`. |
| runConfigurationProducers | "10 平台 run producer" (design doc:31), "12+" (drift-list D5-1) | 13 registered + 3 abstract bases = 16 classes (`ground-truth-editor.md` §5) | New vs prior 10: `AmperJavaMainConfigurationProducer`, `AmperJavaTestConfigurationProducer`, `AmperKotlinJvmTestConfigurationProducer`. |
| Schema completion implementation | Pseudocode summary only (`docs/superpowers/specs/2026-12-16-full-parity-design.md`) | `AmperSchemaCompletionProvider` 15 methods with filtering predicates (`ground-truth-editor.md` §7) | New detail: `fillKnownStringValues`, `fillKnownIntValues`, modifier variants (`addPropertyWithModifiers`), variant `!tag` gating, nested lookup path with weights/auto-completion policy, external-dependency omit set. |
| `DeclarationOf*` classes | 192 (design doc:38) | 191 top-level (108 base + 83 `Kt` helper), 223 entries incl. nested (`report.md` §3) | Informational only; not a feature count. |
| `plugin.yaml` | Prior notes treated `module.yaml`/`project.yaml`/`*.module-template.yaml` only | Official `isAmperFile` = module/project/template/**plugin** yaml, case-insensitive (`intellij.amper/com/intellij/amper/FileUtilsKt.kt`) | Newly discovered whole surface: plugin.yaml schema, task/settings completion, plugin inspections, plugin quickfixes and folding. |

## 3. Ground-truth list cross-check

### 3.1 CLI commands (19 top-level + nested)

Evidence: `_ref_kotlin-toolchain/sources/amper-cli/src/org/jetbrains/amper/cli/commands/RootCommand.kt:95-117` and `sources/analytics/amper-fus-analytics/src/org/jetbrains/amper/fus/schema/KnownCommands.kt:8-28`; per-command files listed below; IDE actions from `_ref_official-plugin/plugin-xml/plugin.xml:354-375`.

Our command inventory (`plugin.toml:293-390`, dispatch `src/lib.rs:1178-1204`): `show-problems`,
`kt-install-lsp` (own), `run-kotlin`, `test-kotlin`, `kotlin-toolchain.open-location` (own internal),
`kt-clean`, `kt-check`, `kt-package`, `kt-do`, `kt-publish`, `kt-convert`, `kt-jaeger`, `kt-init`,
`kt-new-module` (own), `kt-new`. Option tables: `src/cli.rs:58-131`, `parse_options` `src/cli.rs:138-158`.

| # | Command | Official evidence | Current implementation (ours) | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|---|
| 1 | `build` | `RootCommand.kt:96`, `BuildCommand.kt:17` | Done (PR #35): `kt-build` forwards via `open_log_tab(ProcessLog)` with the `build --help` option table (`src/lib.rs:1952`, `src/cli.rs` BUILD_OPTIONS); diagnostics remain on `show-problems` | — | S | P1 |
| 2 | `check` | `RootCommand.kt:97`, `CheckCommand.kt:21` | `kt-check` + `CHECK_OPTIONS` (`-m/--module`, `-s/--skip`) (`src/cli.rs:70-73`) | Replicated | — | — | — |
| 3 | `clean` | `RootCommand.kt:98`, `CleanCommand.kt:85` | `kt-clean` + `CLEAN_OPTIONS` (`--shared`, `--all`, `--old`, `--older-than-days`, `--dry-run`); `old` shortcut (`src/lib.rs:1231-1239`) | Replicated | — | — | — |
| 4 | `clean-shared-caches` (hidden) | `RootCommand.kt:99`, `CleanSharedCachesCommand.kt:12,16` ("Deprecated: use 'clean --shared' instead.") | Absent | Not replicated | Deprecated alias; `kt-clean --shared` already covers it. Optional S wrapper; otherwise skip | S | P3 |
| 5 | `compose-hot-reload-mcp-server` | `RootCommand.kt:100`, `ComposeHotReloadMcpServerCommand.kt:28` | Absent | Not replicated | Long-lived stdio MCP server for external AI agents; `open_log_tab` only renders process output and cannot serve as an MCP stdio endpoint | M | P3 |
| 6 | `data-collection-consent` | `RootCommand.kt:101`, `DataCollectionConsentCommand.kt:17` | Absent | Not replicated | Thin `batch_command` wrapper; low IDE value; nested `give`/`revoke`/`show` listed below | S | P3 |
| 7 | `do` | `RootCommand.kt:102`, `DoCustomCommand.kt:18` | `kt-do <command> [-m module…]` + `DO_OPTIONS` (`-m/--module`, `--project-dir`, `--build-dir`) (`src/lib.rs:1264-1293`) | Replicated | — | — | — |
| 8 | `generate-completion` | `RootCommand.kt:103-105` (Clikt built-in), `KnownCommands.kt:16` | Absent | Not replicated | Shell completion script generation is not meaningful inside the IDE; wrapper trivial but useless | S | P3 |
| 9 | `ide-integration` (hidden) | `RootCommand.kt:106`, `IdeIntegrationCommand.kt:17,27` | Absent; 4 nested subcommands listed below | Not replicated | Wrappers are trivial (`ProcessLog`), but these are internal steps of the official IDE sync pipeline; host has no sync, so low value | S | P3 |
| 10 | `init` | `RootCommand.kt:107`, `InitCommand.kt:13` | `kt-init` accepts 4 template ids or official scaffold options, forces `--target-dir <project root>`, auto-adds `--no-git`/`--no-ai` (`src/lib.rs:1326-1364`, `1399-1423`) | Replicated | Residual bug: shared `SCAFFOLD_OPTIONS` includes `--target-dir` (`src/cli.rs:110,120`) that `scaffold_command` also appends unconditionally (see §4 F2) | — | — |
| 11 | `new` | `RootCommand.kt:108`, `NewCommand.kt:22` | Done (PR #2): option tables split into `INIT_OPTIONS` / `NEW_OPTIONS` (`src/cli.rs:106,129`); `kt-new` parses with `NEW_OPTIONS` (`src/lib.rs:2373`) | — | S | P1 |
| 12 | `package` | `RootCommand.kt:109`, `PackageCommand.kt:27` | `kt-package` + `PACKAGE_OPTIONS` (`-m`, `-p/--platform`, `-v/--variant`, `-f/--format`, `--ipa-export-options-plist-path`) (`src/cli.rs:77-100`) | Replicated | — | — | — |
| 13 | `publish` | `RootCommand.kt:110`, `PublishCommand.kt:56-75` | Done (PR #2): `PUBLISH_OPTIONS` with `-m/--module` (repeatable) and `--transitive/--non-transitive` (`src/cli.rs:158`), parsed after the repository token (`src/lib.rs:2286`); credentials stay with the environment/CLI wizard | — | S | P2 |
| 14 | `run` | `RootCommand.kt:111`, `RunCommand.kt:66` | Per-module config `run -m <id>` (+ `--compose-hot-reload` for compose `jvm/app`), `run-kotlin` command starts it (`src/runconfigs.rs:310-394`, `src/lib.rs:1085-1121`) | Partial | No `-p/-d/-v/--main-class/--jvm-args/--port` passthrough: `PluginRunConfiguration` in the SDK exposes only id/name/program/args/cwd/test/framework (`report-w2c.md`, `src/runconfigs.rs:119-148`). Platforms/device selection needs SDK config-input API | M | P2 |
| 15 | `show` | `RootCommand.kt:112`, `ShowCommand.kt:10-17` | `kt-show-*` thin wrappers plus the restored structured view (2026-12-28, Appendix A): `kotlin-show` is the third tab of the Kotlin Modules tool window for `show modules/tasks/dependencies` (2026-12-28 measured 0.15.0 output) | Replicated (wrappers per subcommand via `ProcessLog`; modules/tasks/dependencies also as a tree view) | see nested table (6 subcommands) | — | — |
| 16 | `task` (hidden) | `RootCommand.kt:113`, `TaskCommand.kt:15-31` | Absent | Not replicated | Thin wrapper `kt-task <taskName…>` (names are positional, repeatable) via `ProcessLog` | S | P2 |
| 17 | `test` | `RootCommand.kt:114`, `TestCommand.kt:30` | Done (PR #9): the `test_results` provider is registered again (`src/lib.rs:1686`) with a teamcity/pretty parser (`src/testparse.rs`) and wiring test (`src/lib.rs:3415`); test-filter options still absent | — | M | P2 |
| 18 | `tool` | `RootCommand.kt:115`, `ToolCommand.kt:11-19` | Only `kt-jaeger` and `kt-convert` exist; see nested table | Partial | Per-subcommand wrappers; see nested table | — | — |
| 19 | `update` | `RootCommand.kt:116`, `UpdateCommand.kt:81` | Absent | Not replicated | Thin wrapper via `ProcessLog`; low value because wrapper scripts pin their own CLI version | S | P3 |

Root options (not exposed by any plugin command; evidence `ground-truth-cli.md` §3, `RootCommand.kt:82-147,275-299`): `--version/-v` (read internally from wrapper pin / cached probe for completion gating, `src/completion.rs:532-541`), `--log-level`, `--shared-cache-dir`, `--profile`, `--profiler-snapshot-path`, `--coroutines-debug`, hidden `-repl`. None are passed through by our wrappers.

| Nested command | Official evidence | Our status / note | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| `show modules` | `show/ShowModulesCommand.kt:39` | Absent | Not replicated | `ProcessLog` wrapper (`kotlin show modules …`) | S | P2 |
| `show settings` | `show/ShowSettingsCommand.kt:21` | Absent | Not replicated | `ProcessLog` wrapper | S | P2 |
| `show dependencies` | `show/ShowDependenciesCommand.kt:43` | Absent | Replicated | `ProcessLog` wrapper; also the Kotlin Show view tab (2026-12-28, reuses the `depview` parser) | S | P2 |
| `show tasks` | `show/ShowTasksCommand.kt:15` | Absent | Not replicated | `ProcessLog` wrapper | S | P2 |
| `show checks` | `show/ShowChecksCommand.kt:31` | Absent | Not replicated | `ProcessLog` wrapper | S | P2 |
| `show commands` | `show/ShowCustomCommandsCommand.kt:30` | Absent (custom-command list for `kt-do` is not surfaced; `kt-do` error message points to `kotlin show commands`) | Not replicated | `ProcessLog` wrapper | S | P2 |
| `tool jaeger` | `tools/JaegerToolCommand.kt:56` | Done (PR #35): `kt-jaeger` forwards with an option table matching `JaegerToolCommand.kt` (`src/cli.rs:256`) | — | S | P2 |
| `tool jdk` | `tools/JdkToolCommand.kt:22` | Absent | Not replicated | Wrapper (no subcommand args runs nothing); low value | S | P3 |
| `tool jdk jstack` | `tools/JdkToolCommand.kt:24-29` | Absent | Not replicated | Thin wrapper; arguments after `--` | S | P3 |
| `tool jdk jmap` | `tools/JdkToolCommand.kt:24-29` | Absent | Not replicated | Thin wrapper | S | P3 |
| `tool jdk jps` | `tools/JdkToolCommand.kt:24-29` | Absent | Not replicated | Thin wrapper | S | P3 |
| `tool jdk jcmd` | `tools/JdkToolCommand.kt:24-29` | Absent | Not replicated | Thin wrapper | S | P3 |
| `tool generate-keystore` | `tools/KeystoreToolCommand.kt:18` | Absent | Not replicated | Wrapper + option table (`--properties-file`, `--keystore-file`, `--keystore-password`, `--key-alias`, `--key-password`, `--dn`); usable for publishing setup | S | P2 |
| `tool klib` | `tools/KlibToolCommand.kt:32` | Absent | Not replicated | Wrapper (+ `--kotlin-version`) | S | P3 |
| `tool xcode-integration` (hidden) | `tools/XCodeIntegrationCommand.kt:30,34` | Absent | Not replicated | Wrapper; Xcode-only workflow | S | P3 |
| `tool convert-project` | `tools/ConvertProjectCommand.kt:25` | Done (PR #35): option table + passthrough for `--pom`, `--overwrite-existing`, `--enable-compatibility-plugins` (`src/cli.rs:272`) | — | S | P2 |
| `ide-integration commonize-native-distribution` | `ide/CommonizeNativeDistributionCommand.kt:17` | Absent | Not replicated | Wrapper; official-plugin sync internal, low value in host without sync | S | P3 |
| `ide-integration generate-klibs` | `ide/GenerateKlibsCommand.kt:25` | Absent | Not replicated | Wrapper | S | P3 |
| `ide-integration manage-xcode` | `ide/ManageXcodeCommand.kt:17` | Absent | Not replicated | Wrapper | S | P3 |
| `ide-integration prepare-compose-resources` | `ide/PrepareComposeResourcesCommand.kt:24` | Absent | Not replicated | Wrapper | S | P3 |
| `data-collection-consent give` | `DataCollectionConsentCommand.kt:32` | Absent | Not replicated | Wrapper | S | P3 |
| `data-collection-consent revoke` | `DataCollectionConsentCommand.kt:48` | Absent | Not replicated | Wrapper | S | P3 |
| `data-collection-consent show` (nested) | `DataCollectionConsentCommand.kt:57` | Absent (distinct from top-level `show`) | Not replicated | Wrapper | S | P3 |

### 3.2 IDE actions (8)

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml:354-375`, standalone copy `intellij.amper.xml:449-493`; decompiled classes under `intellij.amper/com/intellij/amper/…` (paths per row).

| # | Action id / implementation | Evidence | Our status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `Amper.SyncProject` → `project/sync/AmperSyncProjectAction.kt` | `plugin.xml:355` | Not replicated (no sync pipeline; file-changed events + cache invalidation only, `src/lib.rs:1151-1176`) | Not feasible-SDK: no external-system sync / project-model rebuild API; `AmperSyncManager.scheduleSyncWithModal` has no OpenIDEA counterpart | XL | P3 |
| 2 | `Amper.RunCodeGeneration` → `project/actions/AmperRunCodeGenerationAction.kt` | `plugin.xml:356` | Not replicated | Official action reads the in-process model task graph; only a generic `kotlin build`/`task` proxy is possible (no task-graph selection UI) | M | P3 |
| 3 | `Amper.AddFileAsAmperProject` → `project/actions/AddFileAsAmperProjectAction.kt` | `plugin.xml:357-360` | Not replicated | Not feasible-SDK: project link/open (`AmperOpenProjectProvider.linkToExistingProjectAsync`) has no host API | XL | P3 |
| 4 | `Amper.RemoveFileAsAmperProject` → `project/actions/RemoveFileAsAmperProjectAction.kt` | `plugin.xml:361-364` | Not replicated | Not feasible-SDK: project unlink/open-policy host API absent | XL | P3 |
| 5 | `AmperExtractTemplateAction` → `codeInsight/refactoring/AmperExtractAction.kt` | `plugin.xml:365-367` | Partial: same transformation shipped as quickfix `move_to_template_actions` (`src/quickfix.rs:1428-1494`); no Refactor→Extract menu entry | Transformation replicated via `code-actions`; dedicated refactoring-menu entry needs a host refactoring-action API that does not exist | S | P3 |
| 6 | `NewAmperFile` → `codeInsight/yaml/AmperCreateFileFromTemplateAction.kt` | `plugin.xml:368-370` | Replicated via `kt-new-module` command: pick 7 official templates → pick directory → write `module.yaml`, refuses existing (`src/newmodule.rs:77-113`; skeleton byte-identical test `templates_match_official_sources`) | — | — | — |
| 7 | `Amper.ConvertProjectToAmperExperimental` → `project/AmperConvertProjectExperimentalAction.kt` | `plugin.xml:371` | Partial: CLI conversion via `kt-convert` (`tool convert-project`); IDE JPS/project-model conversion absent | CLI residual tracked in §3.1 nested table; IDE model conversion not feasible-SDK | — | P3 |
| 8 | `Amper.ShowTestMetadata` → `execution/test/ShowTestMetadataAction.kt` | `plugin.xml:372-374` | Not replicated | Needs test-runner node metadata; OpenIDEA SDK has no test-metadata popup API (and our own test tree was cut in P10, Appendix A) | M | P3 |

### 3.3 Quickfix / intention action inventory

Official mechanism: quick fixes are dispatched by `AmperBuildProblemQuickFixFactory` implementations
through 5 registered `AmperQuickFixContributor`s (`plugin.xml:235-238`, `:635`); 10 intentions are
XML-registered (`plugin.xml:249-302`, `:638-643`). Our mechanism differs: a single syntactic
`quickfix::code_actions_for` (`src/quickfix.rs:308-408`) serves YAML files via the `code-actions`
provider; there is no build-problem registrar in the OpenIDEA SDK. Implemented families (14):
unknown-key rename (own), insert product (own), catalog GAV replacement, invalid-product-type
rewrite (own), bad-dependency catalog replacement (own), Expand/Collapse shorthand (product only),
ConvertCatalogDependency (reverse to GAV), CreateCatalog (existing catalog only), InlineTemplate
(apply + template doc), MoveToTemplate, Maven coordinate cleanup (space/slash/trailing dots),
template reference Fix/Remove.

#### 3.3.1 XML-registered intentions (10) — cross-reference

Evidence: `plugin.xml:249-302` and `:638-643`; implementation status is in §3.3.2 (rows marked "XML #n").

| # | Intention class (language) | Evidence | Status / row |
|---|---|---|---|
| 1 | `AmperConvertCatalogDependencyIntention` (yaml) | `plugin.xml:249` | Partial — §3.3.2 top #16 |
| 2 | `AmperCreateSourceFolderIntention` (yaml) | `plugin.xml:255` | Not replicated — top #18 |
| 3 | `AmperMoveToTemplateIntention` (yaml) | `plugin.xml:261` | Partial — indirect #3 |
| 4 | `AmperInlineTemplateIntention` (yaml) | `plugin.xml:267` | Partial — indirect #2 |
| 5 | `AmperInlineTemplateElementIntention` (yaml) | `plugin.xml:273` | Partial — indirect #1 |
| 6 | `ExpandShorthandPropertyIntention` (yaml) | `plugin.xml:279` | Partial — top #21 |
| 7 | `CollapseToShorthandPropertyIntention` (yaml) | `plugin.xml:285` | Partial — top #20 |
| 8 | `AmperCreateCatalogIntention` (yaml) | `plugin.xml:291` | Partial — top #17 |
| 9 | `AmperSetMainMethodAsEntrypoint` (UAST) | `plugin.xml:297` | Not replicated — top #19 |
| 10 | `AmperSetConfigurableClassAsSettings` (kotlin) | `plugin.xml:638` | Not replicated — top #3 |

#### 3.3.2 Direct action classes — top-level (56)

Source column paths are relative to `_ref_official-plugin/decompiled/` (from `ground-truth-editor.md` §6.1).

| # | Class | Source evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AcceptAndroidLicensesQuickFix` | `intellij.amper.android/com/intellij/amper/android/licenses/AcceptAndroidLicensesQuickFix.kt:14` | Not replicated | Not feasible-SDK: Android SDK license manager | XL | P3 |
| 2 | `AmperEnableComposeInModuleQuickFix` | `intellij.amper.compose.backend/com/intellij/amper/compose/backend/quickfix/AmperEnableComposeInModuleQuickFix.kt:17` | Not replicated | `code-actions` text edit enabling `settings.compose` in module.yaml | S | P1 |
| 3 | `AmperSetConfigurableClassAsSettings` (XML #10) | `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/intention/AmperSetConfigurableClassAsSettings.kt:37` | Not replicated | Not feasible-SDK: Kotlin PSI + settings registry editing `.kt` class | XL | P3 |
| 4 | `AmperAddDependencyQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperAddDependencyQuickFix.kt:66` | Not replicated | Not feasible-SDK: Kotlin symbol resolution/index | XL | P3 |
| 5 | `AddParameterToTaskActionFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddParameterToTaskActionFix.kt:17` | Not replicated | Not feasible-SDK: plugin UAST/PSI | XL | P3 |
| 6 | `AddPropertyToConfigurableInterfaceFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddPropertyToConfigurableInterfaceFix.kt:18` | Not replicated | Not feasible-SDK: plugin UAST/PSI | XL | P3 |
| 7 | `AmperAddTaskActionToFileCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AmperAddTaskActionToFileCommand.kt:16` | Not replicated | Not feasible-SDK: plugin UAST task model | XL | P3 |
| 8 | `AmperCreateFileForTaskActionCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AmperCreateFileForTaskActionCommand.kt:20` | Not replicated | Not feasible-SDK: plugin UAST task model | XL | P3 |
| 9 | `CreateTaskActionQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/CreateTaskActionQuickFix.kt:31` | Not replicated | Not feasible-SDK: plugin UAST task model | XL | P3 |
| 10 | `SetTaskActionQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/SetTaskActionQuickFix.kt:17` | Not replicated | Not feasible-SDK: plugin UAST task model | XL | P3 |
| 11 | `ConfigureAmperFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/ConfigureAmperFix.kt:29` | Partial | `file_actions` + optional `process:powershell` to fetch latest Maven metadata and wrapper templates like `fetchLatestVersion`; ours embeds pinned 0.15.0 templates (`src/wrapper.rs:156-185`) | M | P2 |
| 12 | `CreateProjectFileWithModule` | `intellij.amper/com/intellij/amper/codeInsight/inspections/CreateProjectFileWithModule.kt:16` | Not replicated | `file_actions` Create project.yaml listing the module dir | M | P2 |
| 13 | `IgnoreAllModulesInFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/IgnoreAllModulesInFix.kt:21` | Replicated | "Ignore modules in <dir>" data actions per ancestor directory (`src/quickfix.rs::ignore_module_actions`); deviation: the official list lives in the IDE's project-level `amper-codeinsight.xml`, ours persists in plugin `storage` keyed by the project root (resolved via `resolve-code-action`) | M | ✅ |
| 14 | `OpenAmperProjectFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/OpenAmperProjectFix.kt:20` | Replicated (P3 batch) | `workspace.open-project` on a differing Amper project root via the file-action resolve channel; outside-project documents skipped (no `fs.read` grants) | S | done |
| 15 | `RegisterModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/RegisterModuleFix.kt:10` | Not replicated | `code-actions` multi-file edit appending `//dir` to existing project.yaml `modules` | M | P2 |
| 16 | `AmperConvertCatalogDependencyIntention` (XML #1) | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperConvertCatalogDependencyIntention.kt:17` | Partial | ⑧ converts `$catalog`/`$libs` to plain GAV when catalog declaration has a version (`src/quickfix.rs:1024-1085`); official expands TOML inline notation after resolution | S | P2 |
| 17 | `AmperCreateCatalogIntention` (XML #8) | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperCreateCatalogIntention.kt:30` | Partial | ⑨ only when `catalog.yaml`/`libs.versions.toml` already exists (`src/quickfix.rs:1131-1253`); creating a new catalog file needs `file_actions` | M | P2 |
| 18 | `AmperCreateSourceFolderIntention` (XML #2) | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperCreateSourceFolderIntention.kt:30` | Not replicated | Needs directory creation; `file_actions` Create writes files only (no empty-directory op verified) | M | P2 |
| 19 | `AmperSetMainMethodAsEntrypoint` (XML #9) | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperSetMainMethodAsEntrypoint.kt:34` | Not replicated | Not feasible-SDK: UAST/Kotlin main-method detection | XL | P3 |
| 20 | `CollapseToShorthandPropertyIntention` (XML #7) | `intellij.amper/com/intellij/amper/codeInsight/intention/CollapseToShorthandPropertyIntention.kt:25` | Partial | ⑦ handles only `product` block with a single `type` child (`src/quickfix.rs:820-884`); official applies to any shorthand-capable property | S | P2 |
| 21 | `ExpandShorthandPropertyIntention` (XML #6) | `intellij.amper/com/intellij/amper/codeInsight/intention/ExpandShorthandPropertyIntention.kt:14` | Partial | ⑥ handles only `product: <scalar>` (`src/quickfix.rs:784-818`); official applies to any shorthand property | S | P2 |
| 22 | `AmperInlineTemplateElementAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementAction.kt:23` | Partial | ⑬ element inline via code action (`src/quickfix.rs:1633-1751`); no refactoring-action handler registration channel | S | P2 |
| 23 | `AmperInlineTemplateElementIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementIntentionBase.kt:17` | Partial | same ⑬ | S | P2 |
| 24 | `AmperInlineTemplateIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:16` | Partial | ⑩ apply inline + ⑬ template-doc inline (`src/quickfix.rs:1274-1355,1633-1751`); only top-level key conflict check | S | P2 |
| 25 | `AmperMoveToTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:36` | Partial | ⑫ section → applied template via code action (`src/quickfix.rs:1428-1494`); no Extract menu action | S | P2 |
| 26 | `AmperMoveToTemplateIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateIntentionBase.kt:17` | Partial | same ⑫ | S | P2 |
| 27 | `AbstractRemoveListElementFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AbstractRemoveListElementFix.kt:14` | Partial | base for 4 remove fixes; only `RemoveTemplateReferenceFix` shipped (`src/quickfix.rs:1789-1810`); the other 3 counted in §3.3.4 | S | P2 |
| 28 | `AddComposeDependenciesFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddComposeDependenciesFix.kt:14` | Not replicated | `code-actions` text edit adding compose dependencies to module.yaml | S | P2 |
| 29 | `AddPlatformsToLibQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddPlatformsToLibQuickFix.kt:25` | Not replicated | `code-actions` text edit adding `platforms` to `kmp/lib`; pairs with our `product-platforms-missing` diagnostic | S | P1 |
| 30 | `AddPlatformsToModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddPlatformsToModuleFix.kt:15` | Not replicated | `code-actions` text edit adding platform selector to a module dependency | S | P1 |
| 31 | `AndroidVersionAtLeastMinSdkQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AndroidVersionAtLeastMinSdkQuickFix.kt:23` | Not replicated | Needs Android SDK minSdk metadata (CLI dependency metadata) | M | P3 |
| 32 | `CreateModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/CreateModuleFix.kt:42` | Not replicated | `file_actions` Create module.yaml skeleton (reuse `src/newmodule.rs` templates) + edit project.yaml | M | P2 |
| 33 | `CreatePluginYamlFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/CreatePluginYamlFix.kt:26` | Not replicated | `file_actions` Create plugin.yaml skeleton; needs plugin.yaml surface | M | P2 |
| 34 | `EnableComposeFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnableComposeFix.kt:33` | Not replicated | `code-actions` text edit enabling `settings.compose` in module.yaml | S | P1 |
| 35 | `EnablePluginFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnablePluginFix.kt:11` | Not replicated | `code-actions` text edit enabling the configured plugin block | S | P2 |
| 36 | `FixMainClassName` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixMainClassName.kt:10` | Not replicated | Text edit with main-class candidates; pairs with main-class value completion | M | P2 |
| 37 | `FixModulePath` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixModulePath.kt:12` | Not replicated | `code-actions` nearest module dir via `Project::find_files` | S | P2 |
| 38 | `FixTemplateReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixTemplateReferenceFix.kt:30` | Replicated | ⑭ nearest existing template edit-distance ≤ 2 (`src/quickfix.rs:1811-1850`) | — | — |
| 39 | `GenerateKeystorePropertiesFileFixModCommand` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateKeystorePropertiesFileFixModCommand.kt:29` | Not replicated | `file_actions` Create keystore.properties + guide `kotlin tool generate-keystore` | M | P2 |
| 40 | `GenerateKeystoreQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateKeystoreQuickFix.kt:17` | Not replicated | Delegate to `kotlin tool generate-keystore` through command/ProcessLog; key generation cannot run inside wasm | M | P2 |
| 41 | `GenerateSourceFoldersFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateSourceFoldersFix.kt:11` | Not replicated | Directory/file creation via `file_actions` Create (no verify for empty dirs) | M | P2 |
| 42 | `GenerateSourceFoldersWithPlatformsFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateSourceFoldersWithPlatformsFix.kt:16` | Not replicated | same as #41 with platform source sets | M | P2 |
| 43 | `MavenClassifierAddMissingSpaceQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenClassifierAddMissingSpaceQuickFix.kt:13` | Not replicated | Tied to deprecated `MavenClassifiersAreNotSupported` (noted `src/quickfix.rs:425-426`); not worth adding | S | P3 |
| 44 | `MavenCoordinatesRemoveBadSymbolsQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveBadSymbolsQuickFix.kt:10` | Not replicated | Sanitization logic not recovered (constant pool); needs a CLI probe first | M | P3 |
| 45 | `MoveDependencyUnderContext` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MoveDependencyUnderContext.kt:22` | Not replicated | YAML text move into `dependencies@platform` / `test-dependencies` | S | P2 |
| 46 | `MoveDependencyUnderContextWithChoice` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MoveDependencyUnderContextWithChoice.kt:13` | Not replicated | Multiple code actions (one per target context) replace the choice popup | M | P2 |
| 47 | `RemoveMavenClassifierQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveMavenClassifierQuickFix.kt:11` | Not replicated | Deprecated classifier diagnostic; not worth adding | S | P3 |
| 48 | `RemoveRedundantSettingFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveRedundantSettingFix.kt:21` | Not replicated | `code-actions` delete redundant setting line | S | P2 |
| 49 | `RenameTemplateFileFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RenameTemplateFileFix.kt:28` | Not replicated | `CodeAction` edits only existing paths; `file_actions` has no verified rename op | M | P3 |
| 50 | `RunSyncQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RunSyncQuickFix.kt:16` | Not replicated | Not feasible-SDK: no sync pipeline | XL | P3 |
| 51 | `SortProjectModuleListFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/SortProjectModuleListFix.kt:25` | Not replicated | Sort project.yaml `modules` list text edit | S | P2 |
| 52 | `UnresolvedGradleMavenDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedGradleMavenDependencyQuickFix.kt:16` | Replicated | `catalog_replace_actions` GAV → `$catalog.<key>` on exact vocabulary hit (`src/quickfix.rs:245-305`) | — | — |
| 53 | `UpdateVersionToMatchResolvedInCatalog` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UpdateVersionToMatchResolvedInCatalog.kt:26` | Replicated (P3 batch) | paired catalog-entry variant of UpdateVersionToMatchResolvedLocally (effective version parsed from forwarded CLI message) | S | done |
| 54 | `UpdateVersionToMatchResolvedLocally` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UpdateVersionToMatchResolvedLocally.kt:18` | Replicated (P3 batch) | resolved version parsed from the CLI-forwarded DependencyVersionIsOverridden message (stored per round in plugin storage) | S | done |
| 55 | `AmperShowDirectReferencesToDependency` | `intellij.amper/com/intellij/amper/codeInsight/toml/AmperShowDirectReferencesToDependency.kt:29` | Not replicated | Needs TOML provider + references UI; SDK lacks ReferencesProvider (`report-w2d.md`) | M | P3 |
| 56 | `UpdateWithCatalogVersionFix` | `intellij.amper/com/intellij/amper/codeInsight/toml/UpdateWithCatalogVersionFix.kt:38` | Not replicated | Version update for TOML/pom inputs; text edit + TOML provider | M | P2 |

#### 3.3.3 Direct action classes — nested (17)

Source paths relative to `_ref_official-plugin/decompiled/` (`ground-truth-editor.md` §6.2).

| # | Class | Source evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `MakeConfigurablePublic` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableMustBePublicFixFactory.kt:41` | Not replicated | Not feasible-SDK: Kotlin PSI/UAST | XL | P3 |
| 2 | `ConvertConfigurableToInterfaceFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableNotInterfaceFixFactory.kt:49` | Not replicated | Not feasible-SDK: Kotlin PSI/UAST | XL | P3 |
| 3 | `SetTaskActionCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/SetTaskActionQuickFix.kt:54` | Not replicated | Not feasible-SDK: plugin UAST task model | XL | P3 |
| 4 | `ConvertToExistingDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionBase.kt:87` | Not replicated | Text transform GAV → existing catalog entry (reuse `catalog_replace_actions`); paired inspection also missing | S | P2 |
| 5 | `ExtractToOtherVersionDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionBase.kt:108` | Replicated | "Create new catalog entry with different version" on group:artifact version conflict, official alias scheme `artifact-'-'.':.v'+version-stripped` (`src/quickfix.rs::extract_other_version_actions`) | M | ✅ |
| 6 | `ConvertToNewDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanExtractToCatalogVersionInspectionBase.kt:40` | Partial | ⑨ `create_catalog_actions` only when catalog file exists (`src/quickfix.rs:1131-1253`) | M | P2 |
| 7 | `IgnoreModulePath` | `intellij.amper/com/intellij/amper/codeInsight/inspections/IgnoreAllModulesInFix.kt:69` | Replicated | Same infrastructure as #13: per-folder actions + prefix-match suppression of `module-not-in-project` (official plain `startsWith` semantics, `src/quickfix.rs::is_path_ignored`) | M | ✅ |
| 8 | `InlineAllUsagesAndKeepTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:52` | Partial | ⑬ inlines section/element into all referencing modules, keeps template file (`src/quickfix.rs:1633-1751`) | S | P2 |
| 9 | `InlineAllUsagesAndRemoveTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:85` | Partial | Same as #8 but template file deletion impossible via `CodeAction` edits; needs `file_actions` delete (not declared) | M | P2 |
| 10 | `InlineThisUsageAndKeepTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:121` | Not replicated | Single-usage inline selection: per-usage code actions can replace the popup choice | M | P3 |
| 11 | `ExtractToExistingTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:193` | Partial | ⑫ move to an already-applied template (`src/quickfix.rs:1428-1494`) | S | P2 |
| 12 | `ExtractToNewTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:240` | Not replicated | Needs new template file creation via `file_actions` | M | P2 |
| 13 | `SetJdkVersion` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:153` | Replicated (P3 batch) | jdk-variant of the raise fix when the module pins `jvm.jdk.version` without an explicit `jvm.release` | S | done |
| 14 | `SetJvmRelease` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:173` | Replicated (P3 batch) | raise/lower pair computed offline from explicit `settings.jvm.release` of both module files | S | done |
| 15 | `SetEmptyObjectFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MissingValueQuickFixFactory.kt:74` | Not replicated | `code-actions` insert `{}` for missing value; pairs with MissingValue/blank diagnostics | S | P1 |
| 16 | `DisablePublishingInModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:55` | Not replicated | `code-actions` text edit publishing settings | S | P2 |
| 17 | `EnablePublishingInDependencyFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:118` | Not replicated | Multi-file `code-actions` edit (dependency module publishing) | S | P2 |

#### 3.3.4 Indirect action subclasses (11)

Source paths relative to `_ref_official-plugin/decompiled/` (`ground-truth-editor.md` §6.3).

| # | Class | Source evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperInlineTemplateElementIntention` (XML #5) | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementIntention.kt:3` | Partial | ⑬ element inline | S | P2 |
| 2 | `AmperInlineTemplateIntention` (XML #4) | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntention.kt:3` | Partial | ⑩ + ⑬ | S | P2 |
| 3 | `AmperMoveToTemplateIntention` (XML #3) | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateIntention.kt:3` | Partial | ⑫ | S | P2 |
| 4 | `MavenCoordinatesRemoveLineBreakQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveLineBreakQuickFix.kt:8` | Not replicated | Line-based text model cannot observe a line break inside a scalar (documented `src/quickfix.rs:427-428`); not worth adding | S | P3 |
| 5 | `MavenCoordinatesRemoveSlashQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveSlashQuickFix.kt:8` | Replicated | "Remove slashes" (`src/quickfix.rs:510-512`) | — | — |
| 6 | `MavenCoordinatesRemoveSpaceQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveSpaceQuickFix.kt:8` | Replicated | "Remove spaces" (`src/quickfix.rs:509-511`) | — | — |
| 7 | `MavenCoordinatesRemoveTrailingDotsQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveTrailingDotsQuickFix.kt:8` | Replicated | "Remove trailing dots" (`src/quickfix.rs:513-524`) | — | — |
| 8 | `RemoveExplicitRootModuleReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveExplicitRootModuleReferenceFix.kt:6` | Not replicated | Delete root `//` entry from project.yaml `modules` | S | P2 |
| 9 | `RemoveGlobFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveGlobFix.kt:6` | Not replicated | Delete glob entry from project.yaml `modules` | S | P2 |
| 10 | `RemoveModuleReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveModuleReferenceFix.kt:6` | Not replicated | Delete module reference from project.yaml `modules` | S | P2 |
| 11 | `RemoveTemplateReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveTemplateReferenceFix.kt:6` | Replicated | ⑭ Remove template reference (`src/quickfix.rs:1789-1810`) | — | — |

#### 3.3.5 QuickFix factory implementations (21)

Source paths relative to `_ref_official-plugin/decompiled/` (`ground-truth-editor.md` §6.4). Rows whose
action classes are already counted in §3.3.2–3.3.4 use `—` to avoid double counting; factories that
introduce actions of their own are counted here.

| # | Factory | Source evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperAddConfigurableAnnotationQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperAddConfigurableAnnotationQuickFix.kt:19` | Not replicated | Not feasible-SDK: Kotlin PSI annotation insertion | XL | P3 |
| 2 | `AddInputOutputToParameterFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddInputOutputToParameterFixFactory.kt:19` | Not replicated | Not feasible-SDK: plugin UAST annotations | XL | P3 |
| 3 | `ConfigurableMustBePublicFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableMustBePublicFixFactory.kt:24` | Not replicated | Action class `MakeConfigurablePublic` counted in §3.3.3 #1 | — | — |
| 4 | `ConfigurableNotInterfaceFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableNotInterfaceFixFactory.kt:31` | Not replicated | Action class `ConvertConfigurableToInterfaceFix` counted in §3.3.3 #2 | — | — |
| 5 | `InvalidTaskActionTypeQuickFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/InvalidTaskActionTypeQuickFixFactory.kt:17` | Not replicated | Not feasible-SDK: plugin UAST task actions | XL | P3 |
| 6 | `RemoveInputOutputAnnotationFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveInputOutputAnnotationFixFactory.kt:19` | Not replicated | Not feasible-SDK: plugin UAST annotations | XL | P3 |
| 7 | `RemoveInputOutputAnnotationFromParameterFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveInputOutputAnnotationFromParameterFixFactory.kt:29` | Not replicated | Not feasible-SDK: plugin UAST annotations | XL | P3 |
| 8 | `RemoveRedundantNullFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveRedundantNullFixFactory.kt:18` | Not replicated | Not feasible-SDK: plugin schema Kotlin defaults model | XL | P3 |
| 9 | `UnknownPropertyInUserTypeFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/UnknownPropertyInUserTypeFactory.kt:17` | Not replicated | Not feasible-SDK: plugin user-type model | XL | P3 |
| 10 | `DependencyIsNotMultiplatformQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/DependencyIsNotMultiplatformQuickFixFactory.kt:16` | Not replicated | `code-actions` add platform modifier to dependency (schema has platform variants) | S | P2 |
| 11 | `EnableConfiguredPluginFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnableConfiguredPluginFixFactory.kt:13` | Not replicated | Paired with `EnablePluginFix` (§3.3.2 #35); counted there | — | — |
| 12 | `JvmReleaseTooLowForDependencyQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:22` | Not replicated | Actions `SetJdkVersion`/`SetJvmRelease` counted in §3.3.3 #13–14 | — | — |
| 13 | `MavenClassifiersQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenClassifiersQuickFixFactory.kt:11` | Not replicated | Actions `MavenClassifierAddMissingSpaceQuickFix`/`RemoveMavenClassifierQuickFix` counted in §3.3.2 #43/#47 | — | — |
| 14 | `MissingValueQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MissingValueQuickFixFactory.kt:28` | Not replicated | Action `SetEmptyObjectFix` counted in §3.3.3 #15 | — | — |
| 15 | `ModuleDependencyPlatformsQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/ModuleDependencyPlatformsQuickFixFactory.kt:22` | Not replicated | `code-actions` add `@platform` selector to module dependency | S | P2 |
| 16 | `ModuleDependencyWithOverriddenVersionQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/ModuleDependencyWithOverriddenVersionQuickFixFactory.kt:12` | Not replicated | `code-actions` remove overridden version from module dependency | S | P2 |
| 17 | `PlatformsAreNotSupportedQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PlatformsAreNotSupportedQuickFixFactory.kt:21` | Not replicated | `code-actions` remove unsupported platform selector from dependency | M | P2 |
| 18 | `PublishingSettingsMissingInDependenciesQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:29` | Not replicated | Actions `DisablePublishingInModuleFix`/`EnablePublishingInDependencyFix` counted in §3.3.3 #16–17 | — | — |
| 19 | `UnresolvedModuleDeclarationQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedModuleDeclarationQuickFixFactory.kt:9` | Not replicated | `code-actions` fix module declaration/path against project modules | M | P2 |
| 20 | `UnresolvedModuleDependencyQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedModuleDependencyQuickFixFactory.kt:11` | Not replicated | `code-actions` fix module dependency reference against project modules | M | P2 |
| 21 | `UnresolvedTemplateQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedTemplateQuickFixFactory.kt:11` | Done (PR #34): quickfixes replicated and the diagnostic is now emitted (`src/diagnostics_check.rs:210`, emission ~L2961) | `FixTemplateReferenceFix`/`RemoveTemplateReferenceFix` replicated (§3.3.2 #38, §3.3.4 #11); no diagnostic yet | — | — |

#### 3.3.6 QuickFix contributors (5 registered; 7 classes incl. interface + base)

Evidence: `plugin.xml:235-238`, `:635`; decompiled paths from `ground-truth-editor.md` §6.5.

| # | Contributor | Evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperFrontendQuickFixContributor` | `plugin.xml:235`; `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperFrontendQuickFixContributor.kt:11` | Partial | Mechanism (build-problem registrar) not available in SDK; outcomes delivered syntactically through `code_actions`; individual fixes scored in §3.3.2–3.3.5 | — | — |
| 2 | `AmperPluginQuickFixContributor` | `plugin.xml:236`; `intellij.amper/.../AmperPluginQuickFixContributor.kt:6` | Not replicated | Not feasible-SDK: plugin.yaml build problems / plugin UAST model | XL | P3 |
| 3 | `AmperProjectQuickFixContributor` | `plugin.xml:237`; `intellij.amper/.../AmperProjectQuickFixContributor.kt:8` | Partial | Project-level fixes only partially covered (unknown-key, template refs); action-level gaps scored in §3.3.4 #8–10 | — | — |
| 4 | `AmperTreeReaderQuickFixContributor` | `plugin.xml:238`; `intellij.amper/.../AmperTreeReaderQuickFixContributor.kt:8` | Partial | Coordinate cleanups 3 of 7 shipped (§3.3.4 #5–7) | — | — |
| 5 | `AmperKotlinQuickFixContributor` | `plugin.xml:635`; `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperKotlinQuickFixContributor.kt:26` | Not replicated | Not feasible-SDK: Kotlin compiler diagnostics + PSI | XL | P3 |

Interface/base rows (`AmperQuickFixContributor` interface, `RegistrarBasedQuickFixContributor` abstract base,
`AmperQuickFixContributor.kt:8`, `RegistrarBasedQuickFixContributor.kt:8`) are architecture, not user
features; no OpenIDEA equivalent and none required (our `code_actions` provider is the host port).

### 3.4 Inspections and diagnostics

Our offline rules (`src/diagnostics_check.rs`, `src/lib.rs:752-873`): `unknown-key` (top-level and
nested), `missing-product`, `invalid-product-type`, `bad-dependency`, `blank-value`,
`product-platforms-missing`, `invalid-yaml`, `missing-wrapper`, own `cli-version-older` /
`cli-version-newer`, and `cli-forward` from `show-problems`. CLI boxed output forwarding:
`src/diag_forward.rs` + `show_problems` (`src/lib.rs:116-201`), on demand only.

#### 3.4.1 XML-registered inspections (10) and class hierarchy (16)

Evidence: `plugin.xml:239-248`, classes under `_ref_official-plugin/decompiled/intellij.amper/com/intellij/amper/codeInsight/…` (paths per row).

| # | shortName / class | Evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperCanConvertToCatalogVersion` — `AmperCanConvertToCatalogVersionInspectionForYaml` (yaml, WARNING) | `plugin.xml:239`; `codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionForYaml.kt:13` | Done (PR #2): offline diagnostic emitted by comparing raw GAV dependencies with catalog entries (`src/diagnostics_check.rs:3956`; official-ID mapping at L105) alongside the existing `catalog_replace_actions` quickfix | — | S | P1 |
| 2 | `AmperCanExtractToCatalogVersion` — `AmperCanExtractToCatalogVersionInspectionForYaml` (yaml, INFORMATION) | `plugin.xml:240`; `…/AmperCanExtractToCatalogVersionInspectionForYaml.kt:13` | Partial | Quickfix `create_catalog_actions` exists; add INFORMATION diagnostic when catalog file exists and GAV not in catalog | S | P2 |
| 3 | `AmperEmptyModuleInspection` — `AmperEmptyModuleInspectionForYaml` (yaml, WARNING) | `plugin.xml:241`; `…/AmperEmptyModuleInspectionForYaml.kt:19`; base `AmperEmptyModuleInspectionBase.kt:32` | Not replicated | Offline: module with no source dirs/product content; `Project::find_files` available | S | P1 |
| 4 | `AmperNoBuildSystemConfigured` — `AmperNoBuildSystemConfiguredInspectionForYaml` (yaml, WARNING) | `plugin.xml:242`; `…/AmperNoBuildSystemConfiguredInspectionForYaml.kt:14`; base `…InspectionBase.kt:26` | Replicated | `missing-wrapper` diagnostic with official wording (`src/lib.rs:824-842`); fix residual under `ConfigureAmperFix` (§3.3.2 #11) | — | — |
| 5 | `AmperModuleNotInProject` — `AmperModuleNotInProjectInspectionForYaml` (yaml, WARNING) | `plugin.xml:243`; `…/AmperModuleNotInProjectInspectionForYaml.kt:11`; base `…InspectionBase.kt:23` | Not replicated | Offline: module.yaml directory absent from project.yaml modules; pairs with `RegisterModuleFix` | S | P1 |
| 6 | `AmperReplaceExplicitDependencyWithCatalogEntry` — `AmperReplaceExplicitDependencyWithCatalogEntry` (TOML, WARNING) | `plugin.xml:244`; `codeInsight/toml/AmperReplaceExplicitDependencyWithCatalogEntry.kt:24` | Not replicated | Needs TOML provider (`libs.versions.toml`) + catalog mapping; `providers languages=["toml"]` supported by host | M | P2 |
| 7 | `AmperKeystoreFileDoesNotExist` — `AmperKeystoreFileDoesNotExist` (Properties) | `plugin.xml:245`; `codeInsight/inspections/AmperKeystoreFileDoesNotExist.kt:23` | Not replicated | Needs Properties-language provider (host language id support unverified) + keystore path check | M | P3 |
| 8 | `AmperUnresolvedMainClassInspection` — `AmperUnresolvedMainClassInspection` (yaml, ERROR) | `plugin.xml:246`; `…/AmperUnresolvedMainClassInspection.kt:15`; base `AmperMainClassInspectionBase.kt:23` | Not replicated | Needs main-class index across Kotlin/Java sources; heuristic scan possible via `find_files` + regex | M | P3 |
| 9 | `AmperAmbiguousMainClassInspection` — `AmperAmbiguousMainClassInspection` (yaml, WARNING) | `plugin.xml:247`; `…/AmperAmbiguousMainClassInspection.kt:16` | Not replicated | Same main-class index dependency | M | P3 |
| 10 | `AmperNotMainClassInspection` — `AmperNotMainClassInspection` (yaml, ERROR) | `plugin.xml:248`; `…/AmperNotMainClassInspection.kt:17` | Not replicated | Same main-class index dependency | M | P3 |

Class hierarchy (16 classes, `ground-truth-editor.md` §4.2): the 6 bases (`AmperCanConvertToCatalogVersionInspectionBase`, `AmperCanExtractToCatalogVersionInspectionBase`, `AmperEmptyModuleInspectionBase`, `AmperMainClassInspectionBase`, `AmperModuleNotInProjectInspectionBase`, `AmperNoBuildSystemConfiguredInspectionBase`; paths under `intellij.amper/com/intellij/amper/codeInsight/inspections/`) add no separate user-facing inspection; each is mapped to its registered subclass above. `AmperNoBuildSystemConfiguredInspectionBase` holds the wrapper walk-up logic (see `docs/cli-upgrade-runbook.md` §3.4).

#### 3.4.2 Diagnostic ID enums (6 enums, 148 entries)

Evidence: `ground-truth-editor.md` §8; sources under `_ref_official-plugin/decompiled/amper/org/jetbrains/amper/frontend/{diagnostics,tree,project,aomBuilder/plugins}/` and `_ref_official-plugin/decompiled/intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/`. All non-replicated IDs are also potentially received through boxed CLI output on `show-problems` (`diag_forward` parses any severity box); per-ID CLI emission is not measured in the ground truth and text-to-ID mapping is absent (§4 F6). "Deprecated" IDs are `@Deprecated(level = DeprecationLevel.ERROR)` in the official enum and are not candidates.

**FrontendDiagnosticId (65)** — source `amper/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt:6`

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| AliasExpandsToNothing | Not replicated | Alias/platform resolution needs model; CLI-forward only | M | P3 |
| AliasInSinglePlatformModule | Not replicated | Model advice; low value | S | P3 |
| AliasIntersectsWithNaturalHierarchy | Not replicated | Model advice; low value | M | P3 |
| AliasIsEmpty | Not replicated | Offline `aliases` list check | S | P2 |
| AliasUsesNonLeafPlatform | Not replicated | Offline platform taxonomy table | S | P2 |
| AliasUsesUndeclaredPlatform | Not replicated | Offline vs `product.platforms` | S | P2 |
| AndroidApplicationIdMissing | Not replicated | Offline android settings check | S | P2 |
| AndroidSettingCannotBeNull | Not replicated | Offline android settings check | S | P2 |
| AndroidVersionShouldBeAtLeastMinSdk | Not replicated | Android SDK minSdk metadata | M | P3 |
| AndroidVersionTooOld | Not replicated | Android version metadata | M | P3 |
| ApplePlatformDeprecatedInKotlin | Not replicated | Kotlin/Apple version matrix | M | P3 |
| ApplePlatformNotSupportedByKotlin | Not replicated | Version matrix | M | P3 |
| ComposeMaterial3UnknownVersionMapping | Not replicated | Derivation exists in `src/builtin_coords.rs::material3_version_for_cmp`; diagnostic on unmapped version feasible | S | P2 |
| ComposeHotReloadVersionMismatch | Not replicated | Version matrix | S | P3 |
| ComposeVersionWithoutCompose | Not replicated | Offline: compose deps without `settings.compose` | S | P2 |
| CredentialsFileDoesNotExist | Replicated (B2 descope closure) | `credentials-file-does-not-exist` (own-document repositories; CLI 0.15 probe cred-missing; Error) | S | done |
| CredentialsFileDoesNotHaveKey | Replicated (B2 descope closure) | `credentials-file-does-not-have-key` (properties key membership + CLI available-keys list; probe cred-nokey; Error) | S | done |
| DependencyResolutionProblem | Partial | On-demand CLI build forwarding parses boxed resolution errors; no per-ID mapping | M | P2 |
| DependencyVersionIsOverridden | Descoped | Offline-unverifiable: needs the resolved dependency graph (transitive conflict resolution, BOM/catalog substitution, dynamic versions/Maven metadata). Unlock: CLI-forwarded show-problems/build diagnostics (diag_forward already parses the message) or embedded dependency-resolution engine | M | P2 |
| IncorrectSettingsSection | Not replicated | Offline settings shape check | S | P2 |
| InvalidKotlinCompilerVersion | Not replicated | Needs Kotlin version data | M | P3 |
| InvalidXmlForPlexusConfiguration | Not replicated | Needs Maven plugin XML parsing | M | P3 |
| JavaIncrementalCompilationRequiresJava16 | Replicated (B2 descope closure) | `java-incremental-compilation-requires-java16` (CLI 0.15 threshold JDK 21, probes java-inc-20/21; chain-aware jdk.version; default JDK 25 never triggers) | S | done |
| JdkDistributionRequiresLicense | Not replicated | Needs JDK license metadata | M | P3 |
| JdkVersionTooLow | Not replicated | Needs dependency/toolchain metadata | M | P3 |
| JvmReleaseTooLowForDependency | Replicated (P3 batch, explicit-vs-explicit offline comparison; defaults not guessed) | local files only | S | done |
| KeystoreFileDoesNotExist | Replicated (B2 descope closure) | `keystore-file-does-not-exist` (android/app + signing.enabled; properties storeFile path existence; Warning) | S | done |
| KeystorePropertiesDoesNotContainKey | Replicated (B2 descope closure) | `keystore-properties-does-not-contain-key` (all 4 KeystoreProperty keys; Warning) | S | done |
| NotifyKlibsIoRequiresMultiplatform | Not replicated | Offline publishing check | S | P2 |
| KotlinCompilerVersionTooLow | Not replicated | Version metadata | M | P3 |
| KotlinIncrementalCompilationMayBehaveIncorrectly | Not replicated | Version matrix | M | P3 |
| KotlinVersionDoesNotSupportJvmTarget | Not replicated | Version matrix | S | P3 |
| LocalSwiftPackageInRemotePublication | Descoped | CLI-verified 2026-12-21: never fires in reachable module.yaml contexts; needs the publication-repository model | M | P3 |
| LocalSwiftPackageOutsideProject | Descoped | CLI-verified 2026-12-21: never fires in reachable module.yaml contexts; needs project-root filesystem resolution | S | P3 |
| MandatoryFieldInPropertiesFileMustBePresent | Replicated (P3 batch) | offline properties check | S | done |
| MavenCentralPublishingEnabledButPublishingDisabled | Replicated (P3 batch) | offline publishing check | S | done |
| ModuleDependencyDoesntHaveNeededPlatforms | Replicated (B2 descope closure) | `module-dependency-doesnt-have-needed-platforms` (local module files + product.platforms/defaults; template/qualifier fragments not merged) | M | done |
| ModuleDependencyLoopProblem | Replicated (B2 descope closure) | `module-dependency-loop` (per-doc edge anchor; local module files; template dependencies not merged) | M | done |
| ModuleDependencySelfProblem | Not replicated | Offline self-dependency check | S | P2 |
| NoCatalogValue | Not replicated | Offline catalog key check | S | P2 |
| ObsoleteLibProductType | Not replicated | Offline warning for deprecated `lib` (completion already marks it deprecated, `src/completion.rs:86`) | S | P2 |
| ProductNotDefined | Done (PR #2) | `official_id` maps `missing-product` to `ProductNotDefined` (`src/diagnostics_check.rs:95`, test ~L4468) | S | P1 |
| ProductPlatformsShouldNotBeEmpty | Replicated | `product-platforms-missing` (`src/diagnostics_check.rs:629-639,770-784`) | — | — |
| ProductTypeDoesNotSupportPlatform | Not replicated | Needs productType→platforms table (schema data partial) | M | P2 |
| ProductTypeHasNoDefaultPlatforms | Replicated | Same rule as ProductPlatformsShouldNotBeEmpty | — | — |
| PublishingSettingsMissingInDependencies | Replicated (B2 descope closure) | `publishing-settings-missing-in-dependencies` (chain-aware publishing.enabled on target module) | M | done |
| RequiredPropertiesMissingForMavenCentralPublication | Replicated (P3 batch, chain-aware) | offline publishing check | M | done |
| SerializationVersionWithoutSerialization | Not replicated | Offline settings/dependency check | S | P2 |
| SigningEnabledWithoutPropertiesFile | Replicated (B2 descope closure) | `signing-enabled-without-properties-file` (chain-aware propertiesFile; Warning) | S | done |
| SigningIsRequiredForMavenCentralPublication | Replicated (P3 batch) | offline publishing check | S | done |
| SourcesJarIsRequiredForMavenCentralPublication | Replicated (P3 batch) | offline publishing check | S | done |
| SwiftPMDependencyInNonApplePlatform | Descoped | CLI-verified 2026-12-21: never fires (SwiftPM items are accepted in module.yaml platform-scoped contexts; only object-shape errors appear) | S | P3 |
| TemplateApplicationLoop | Not replicated | Apply-chain cycle guard exists in `runconfigs::feature_state_via_chain` but emits no diagnostic | S | P2 |
| TemplateNameWithoutPostfix | Replicated (P3 batch) | `template-name-without-postfix` | S | done |
| TestOnlySwiftPMDependency | Replicated (P3 dependency sweep) | `test-only-swiftpm-dependency` (CLI-verified 2026-12-21) | S | done |
| UnknownPluginId | Not replicated | Needs plugin registry model | M | P3 |
| UnknownProperty | Replicated | `unknown-key` top-level and nested (`src/diagnostics_check.rs:680-688,480-577`) | — | — |
| UnknownPropertyInUserControlledType | Not replicated | Needs plugin settings type model (plugin UAST) | M | P3 |
| UnknownQualifiers | Not replicated | Offline qualifier syntax check | S | P2 |
| UnresolvedModuleDeclaration | Not replicated | Offline `//path` module check | M | P2 |
| UnresolvedModuleDependency | Replicated (B2 descope closure) | `unresolved-module-dependency` (project-root `//` normalization + Did-you-mean hint; probes unresolved-dep/rel/hint) | M | done |
| UnresolvedTemplate | Done (PR #34) | Diagnostic emitted (`src/diagnostics_check.rs:210`, emission ~L2961, tests ~L5374); dangling-apply detection stays in quickfix | S | P2 |
| UnsupportedLayout | Not replicated | Offline layout enum check (completion marks `amper` deprecated) | S | P2 |
| UselessSetting | Not replicated | Deprecated official ID (DeprecationLevel.ERROR); do not implement | S | P3 |
| VersionCannotBeEmpty | Not replicated | Deprecated official ID; `BlankValueNotAllowed` supersedes blank versions | S | P3 |

**TreeDiagnosticId (53)** — source `amper/org/jetbrains/amper/frontend/tree/TreeDiagnosticId.kt:6`

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| AliasesAreNotSupported | Replicated (P3 batch) | `alias-not-supported` | S | done |
| BlankValueNotAllowed | Partial | `blank-value` covers `product`/`type` only (`src/diagnostics_check.rs:703-715,752-767`); generic `@NotBlank` properties missing | M | P2 |
| CompoundKeysAreNotSupported | Replicated (P3 batch) | `compound-key-not-supported` | S | done |
| ConflictingProperties | Not replicated | Model check | M | P3 |
| ExpectedKeyValue | Replicated (B2 descope closure) | `expected-key-value` (map-typed sequence block/flow form; literal `{0}` placeholder like CLI) | M | done |
| ExpectedSingleKeyValuePair | Replicated (B2 descope closure) | `expected-single-key-value-pair` | S | done |
| DeprecatedEnumValue | Not replicated | Schema deprecated enum values (currently hardcoded 2 in `src/completion.rs:80-87`) | S | P2 |
| DeprecatedProperty | Replicated (B2 descope closure) | `deprecated-property` (schema_data @DeprecatedSchema message/isError; probes deprecated-*) | M | done |
| InvalidPath | Descoped | Offline-unverifiable: java.nio InvalidPathException and its message text are host-OS/JVM-dependent (Windows illegal chars vs Unix NUL); wasm plugin cannot reproduce host JDK exception text. Unlock: host-provided path-validation API or CLI-forwarded diagnostics | S | P2 |
| InvalidPathBackslash | Not replicated | Offline path syntax check | S | P2 |
| InvalidProjectRootRelativePath | Not replicated | Offline path syntax check | S | P2 |
| MappingKeyIsMissing | Replicated (P3 batch) | `mapping-key-missing` | S | done |
| MappingShouldHaveSingleKeyValue | Descoped | Unreachable in module.yaml/project.yaml: only dependency variant leaves are from-key objects and parseVariant reports WrongDependencyFormat for multi-key mappings first (probe mapping-single-dep). Unlock: plugin.yaml/dynamic schema parsing without variant interception or CLI-forwarded diagnostics | S | P3 |
| MissingValue | Replicated (B2 descope closure) | `missing-value` (generated render_missing matches official type.render; product/type keep dedicated rules; inline flow-mapping values not inspected) | S | done |
| MultipleQualifiersAreNotSupported | Replicated (P3 batch) | `multiple-qualifiers-not-supported` | S | done |
| MultipleYAMLDocumentsAreNotSupported | Replicated (P3 batch) | `multiple-yaml-documents` | S | done |
| NestedReferencesAreNotSupported | Replicated (PR #31) | `reference-nested` | S | done |
| NonReferenceableElement | Descoped | module.yaml/project.yaml parse refs in IgnoreButWarn mode (only ReferencesAreNotSupported warning); resolution rules only fire in plugin.yaml (Parse mode) whose schema/task tree resolver is not offline-modeled. Unlock: CLI-forwarded plugin.yaml diagnostics or full plugin.yaml reference resolver | M | P3 |
| NoValueForRequiredProperty | Replicated (B2 descope closure) | `no-value-for-required-property` (generated required metadata; grouped per object trace names sorted; inline flow-mapping values not inspected) | M | done |
| PropertyIsNotSettable | Descoped | No @ReadOnly property exists in the pinned 0.15 module/project schema sources (all generated props are user-settable); only dynamic plugin/Maven schemas could trigger. Unlock: dynamic plugin schema model or CLI-forwarded diagnostics | M | P3 |
| ReferenceCannotBeUsedInStringInterpolation | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); only plugin.yaml Parse mode resolves refs and needs the plugin schema/task tree model. Unlock: CLI-forwarded plugin.yaml diagnostics or full plugin.yaml reference resolver | S | P3 |
| ReferenceIsEmpty | Not replicated | Reference syntax check | S | P2 |
| ReferenceHasUnexpectedType | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | M | P2 |
| ReferenceMissesClosingBrace | Not replicated | Reference syntax check | S | P2 |
| ReferenceResolutionRootNotFound | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | S | P2 |
| ReferenceResolutionLoop | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | S | P2 |
| ReferenceSegmentIsEmpty | Not replicated | Reference syntax check | S | P3 |
| ReferenceSegmentIsNotMapping | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | S | P3 |
| ReferencesAreNotSupported | Replicated (P3 batch) | `references-not-supported` | S | done |
| ReferencesAreNotSupportedInKeys | Replicated (P3 batch) | `references-not-supported-in-keys` | S | done |
| TagsAreNotSupported | Replicated (P3 batch) | `tag-not-supported` | S | done |
| TypeMismatch | Not replicated | Schema type check (types exist in `schema_data`) | M | P2 |
| TypeDoesNotSupportInterpolation | Replicated (P3 batch; B2 closure) | `type-does-not-support-interpolation` now covers all non-interpolatable types via render_bare (Enum/Object/List/Map/Variant, String with semantics); Path is interpolatable in 0.15 | S | done |
| UnexpectedNull | Not replicated | YAML null-vs-schema check | S | P2 |
| UnexpectedValue | Not replicated | Value check | S | P2 |
| UnknownEnumValue | Not replicated | Schema enum check (only `product.type` covered) | S | P2 |
| UnresolvedReference | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | M | P2 |
| ReferenceMemberAccessOnNullable | Descoped | module.yaml/project.yaml use IgnoreButWarn (refs not parsed); needs plugin.yaml Parse-mode reference resolution model. Unlock: CLI-forwarded plugin.yaml diagnostics or full reference resolver | M | P2 |
| CoordinatesInGradleFormat | Replicated (B2 descope closure) | `maven-coordinates-gradle-format` (GradleScope parse after too-few-parts/invalid-path; versioned docs URL from CLI version context) | S | done |
| InvalidTaskActionType | Partial | Text-level landed in PR #36 (`src/pluginschema.rs`: official wording + formatAvailableTasks list, gated on non-empty scanned @TaskAction set); PSI-level parameter validation descoped | S | P3 |
| BomIsNotSupported | Descoped | CLI-verified 2026-12-21: BOM items are accepted in every reachable module.yaml dependency context | S | P3 |
| LocalDependenciesAreNotSupported | Descoped | CLI-verified 2026-12-21: local-module items parse fine; failures are resolve-time only | S | P3 |
| MavenClassifiersAreNotSupported | Not replicated | Deprecated classifier check | S | P3 |
| MavenCoordinatesHaveLineBreak | Replicated (B2 descope closure) | `maven-coordinates-line-break` (double-quoted `\n`/`\r` escapes + block scalar items; probes coord-newline-*) | S | done |
| MavenCoordinatesHavePartEndingWithDot | Done (PR #2) | Forwarded CLI diagnostics map to the official ID (`src/diag_forward.rs:501`); quickfix stays ("Remove trailing dots") | S | P2 |
| MavenCoordinatesHaveSlash | Partial | Quickfix exists ("Remove slashes"); no diagnostic | S | P2 |
| MavenCoordinatesHaveSpace | Partial | Quickfix exists ("Remove spaces"); no diagnostic | S | P2 |
| MavenCoordinatesHaveTooFewParts | Not replicated | Coordinate check | S | P2 |
| MavenCoordinatesHaveTooManyParts | Not replicated | Coordinate check | S | P2 |
| MavenCoordinatesShouldBuildValidPath | Partial (B2 descope closure) | `maven-coordinates-valid-path` implemented with fixed char blacklist; exact java.nio InvalidPathException text is OS/JDK-dependent (descoped; unlock host path validation or CLI-forwarded diagnostics) | S | done |
| MissingTaskActionType | Partial | Text-level landed in PR #36 (`src/pluginschema.rs`: official wording + formatAvailableTasks list, gated on non-empty scanned @TaskAction set); PSI-level parameter validation descoped | S | P3 |
| WrongDependencyFormat | Partial | Own `bad-dependency` rule approximates format check; `official_id` returns `None` | S | P2 |
| SwiftPMDependencyIsNotSupported | Descoped | CLI-verified 2026-12-21: SwiftPM items are accepted in every reachable module.yaml dependency context (only SwiftPM-object shape errors appear) | S | P3 |

**PluginDiagnosticId (17)** — source `amper/org/jetbrains/amper/frontend/aomBuilder/plugins/PluginDiagnosticId.kt:6` (all require the plugin.yaml / plugin Kotlin model; none replicated)

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| ConflictingCheckNames | Not replicated | plugin.yaml text check | S | P3 |
| ConflictingCommandNames | Not replicated | plugin.yaml text check | S | P3 |
| ConflictingMarkedPluginPaths | Not replicated | plugin.yaml text check | S | P3 |
| ConflictingPluginTaskPaths | Not replicated | plugin.yaml text check | S | P3 |
| ConstInitPropertyIsNotFullyResolved | Not replicated | Needs Kotlin const evaluation | M | P3 |
| InvalidCheckerTaskName | Not replicated | plugin.yaml text check | S | P3 |
| PluginDoesntRegisterAnyTasks | Not replicated | plugin.yaml text check | S | P3 |
| PluginDuplicateId | Not replicated | project plugin registry check | S | P3 |
| PluginMissingSchemaClass | Not replicated | Needs Kotlin plugin model | M | P3 |
| PluginInvalidSchemaClass | Not replicated | Needs Kotlin plugin model | M | P3 |
| PluginNotEnabledButConfigured | Not replicated | Offline plugin enabled-flag check | S | P3 |
| PluginYamlMissing | Not replicated | Offline referenced-plugin file check | S | P3 |
| TaskDependencyLoop | Not replicated | Needs task graph model | M | P3 |
| TaskOutputProducedByMultipleTasks | Not replicated | Needs task graph model | M | P3 |
| UndeclaredGeneratedDirectoryOutput | Not replicated | Needs task graph model | M | P3 |
| UnexpectedPluginProductType | Not replicated | Offline product type check | S | P3 |
| UnproducedInputInBuildDirectory | Not replicated | Needs task graph model | M | P3 |

**ProjectDiagnosticId (11)** — source `amper/org/jetbrains/amper/frontend/project/ProjectDiagnosticId.kt:6`

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| DoubleStarNotSupportedInGlobs | Not replicated | Offline glob syntax check | S | P2 |
| GlobMatchesNothing | Replicated (B2 descope closure) | `glob-matches-nothing` (find_files + local java.nio-Glob-style matcher; preserves measured `//libs/*` raw-pattern quirk) | M | done |
| InvalidGlobPattern | Replicated (partial, B2 descope closure) | `invalid-glob-pattern` (unmatched `[`/`{` and trailing escape with measured PatternSyntaxException text/caret; exotic Java glob-regex errors unmodeled) | S | done |
| ProjectHasNoModules | Not replicated | Offline project.yaml modules check | S | P2 |
| ModuleDirectoryIsNotUnderRoot | Not replicated | Offline path check | S | P2 |
| ModuleDirectoryHasNoModuleFile | Not replicated | Offline path check | S | P2 |
| ModuleListShouldBeSorted | Not replicated | Offline sortedness check; pairs with `SortProjectModuleListFix`; CLI emits WEAK WARNING (ground-truth CLI) | S | P2 |
| ModuleReferenceIsNotDirectory | Not replicated | Offline path check | S | P2 |
| ModuleRootIsIncludedByDefault | Not replicated | Offline check of explicit `//` root entry | S | P2 |
| PluginDependencyNotFound | Not replicated | Needs plugin model | M | P3 |
| PluginDependencyNotIncludedAsModule | Not replicated | Needs plugin model | M | P3 |

**ProvisioningDiagnosticId (1)** — source `amper/org/jetbrains/amper/jdk/provisioning/ProvisioningDiagnosticId.kt:6`

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| InvalidJavaHome | Not replicated | Official JDK provisioning; offline could check `JAVA_HOME`/wrapper JDK path, not 1:1 | M | P3 |

**AndroidSdkProvisioningDiagnostic (1)** — source `intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/AndroidSdkProvisioningDiagnostic.kt:6`

| ID | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|
| LocalPackageWithoutManifest | Not replicated | Needs Android SDK package metadata | M | P3 |

**Non-enum DiagnosticId implementations and descriptor ids** (`ground-truth-editor.md` §8.7):

| Item | Evidence | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|---|
| `KotlinSchemaBuildProblem` (36 nested classes: `CyclicClassReference`, `DefaultsInvalid*` ×7, `Forbidden*` ×20, `MustBePublic`, `NotInterface`, `TaskAction*` ×6, `Type*` ×3) | `amper/org/jetbrains/amper/plugins/schema/model/diagnostics/KotlinSchemaBuildProblem.kt:19` | Not replicated | Not feasible-SDK: Kotlin compiler/plugin-schema analysis | XL | P3 |
| `FailedToAcceptAndroidLicenseId` | `intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/FailedToAcceptAndroidLicenseId.kt:5` | Not replicated | Not feasible-SDK: Android SDK license manager | XL | P3 |
| `DependencyResolutionDiagnostics` (32 string ids, e.g. `unable.to.resolve.checksums`, `no.matching.variant.for.platform`, `pom.was.not.found`) | `amper/org/jetbrains/amper/dependency/resolution/diagnostics/DependencyResolutionDiagnostics.kt` | Partial | On-demand CLI build forwarding parses boxed dependency-stage errors (`src/diag_forward.rs`); no per-id mapping or dedicated batch-2 flow | M | P2 |

### 3.5 Completion

Our completion implementation: `src/completion.rs` wired at `src/lib.rs:305-390`; provider declared for
`yaml` (`plugin.toml:278-280`) with kinds `completion`, `definition`, `hover`, `code-actions`,
`inlay-hints`, `rename`; file gate `is_toolchain_yaml` = `module.yaml`, `project.yaml`,
`*.module-template.yaml` (`src/lib.rs:207-213`; no `plugin.yaml`, case-sensitive).

#### 3.5.1 `amper.valueCompletionProvider` registrations (10)

Evidence: `plugin.xml:171-178` (8 in `intellij.amper`), `:632-633` (2 in `intellij.amper.kotlin`); decompiled classes under `_ref_official-plugin/decompiled/…` (paths per row).

| # | Provider | Evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperCatalogDependencyCompletionProvider` | `plugin.xml:171`; `intellij.amper/com/intellij/amper/codeInsight/completion/AmperCatalogDependencyCompletionProvider.kt:33` | Partial | `catalog_completions` + builtin aliases (`src/completion.rs:767-783,1409-1563`); official also filters entries already present in the file | S | P2 |
| 2 | `AmperJavaMainClassCompletionProvider` | `plugin.xml:172`; `…/AmperJavaMainClassCompletionProvider.kt:21` | Not replicated | `find_files`/`search_text` regex scan of `.java` files for `static void main` (no Java PSI; heuristic) | M | P2 |
| 3 | `AmperModuleDependencyCompletionProvider` | `plugin.xml:173`; `…/AmperModuleDependencyCompletionProvider.kt:47` | Partial | `path_value_draft` + `path_value_completions` give `//dir` for dependencies; missing project.yaml `plugins.[]` plugin-module filter, module-relative prefix form, and existing-entry exclusion | S | P2 |
| 4 | `AmperModuleDirectoryCompletionProvider` | `plugin.xml:174`; `…/AmperModuleDirectoryCompletionProvider.kt:25` | Not replicated | `project.yaml modules: []` `//dir` completion from `find_files("**/module.yaml")`; S | S | P1 |
| 5 | `AmperPluginTaskCompletionProvider` | `plugin.xml:175`; `…/AmperPluginTaskCompletionProvider.kt:37` | Not replicated | plugin.yaml task UAST index; 1:1 not feasible-SDK (plugin compiler model) | L | P3 |
| 6 | `AmperSwiftPackageDependencyCompletionProvider` | `plugin.xml:176`; `…/AmperSwiftPackageDependencyCompletionProvider.kt:38` | Not replicated | Suggests `swiftPackage`/`localSwiftPackage` object keys for SwiftPM deps; needs schema variant context | S | P3 |
| 7 | `AmperTemplateCompletionProvider` | `plugin.xml:177`; `…/AmperTemplateCompletionProvider.kt:31` | Partial | `path_value_completions` Mode Template (`src/completion.rs:1135-1180`); does not exclude already-applied templates | S | P2 |
| 8 | `AmperTaskNameCompletionProvider` | `plugin.xml:178`; `…/AmperTaskNameCompletionProvider.kt:27` | Not replicated | plugin task model (plugin.yaml) | M | P3 |
| 9 | `AmperKotlinMainClassCompletionProvider` | `plugin.xml:632`; `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/completion/AmperKotlinMainClassCompletionProvider.kt:30` | Not replicated | Scan `.kt` files via `find_files` + lightweight `fun main` detection (extends `kotlinnav::declarations`) | M | P1 |
| 10 | `AmperPluginSettingsClassCompletionProvider` | `plugin.xml:633`; `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/completion/AmperPluginSettingsClassCompletionProvider.kt:31` | Not replicated | Kotlin `@Configurable` interface index; heuristic text scan possible | M | P3 |

#### 3.5.2 `AmperSchemaCompletionProvider` methods and filter predicates (15)

Evidence: `_ref_official-plugin/decompiled/intellij.amper/com/intellij/amper/codeInsight/completion/AmperSchemaCompletionProvider.kt` lines per `ground-truth-editor.md` §7.

| # | Method / predicate | Official line | Status | Feasibility / note | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `addCompletions` | 66 | Partial | Gate `is_toolchain_yaml` lacks `plugin.yaml` and is case-sensitive (`FileUtilsKt.kt` uses `equalsIgnoreCase`); type dispatch covers Object/Enum/Bool only; `AmperValueCompletionProvider` extension loop has no generic host hook (we hand-wire 2 providers) | M | P2 |
| 2 | `AmperTreePath.getContextModifiers` | 149 | Not replicated | No ancestor-path modifier extraction (`@platform`, `test-`) for filtering; only typed path normalization (`src/completion.rs:112-131`) | M | P2 |
| 3 | `handleObjectTypeCompletion` | 187 | Done (PR #10) | Nested `{...}` object lookup via `nested_items_for_object` + `AmperNestedPropertyInsertHandler`-style nested snippets (`src/completion.rs:499-577`) | M | P2 |
| 4 | `fillObjectProperties` | 247 | Partial | Written-key exclusion, hidden `mavenPlugins`, platform filter, product-type gate implemented; missing `isUserSettable`, external-dependency omit set (`artifactId/groupId/classifier/version`), nested mapping recursion, full modifier compatibility | M | P2 |
| 5 | `isPropertyApplicableForProduct` | 382 | Partial | `entry_allowed_by_product_type` + `product_type_of` (`src/completion.rs:195-209`, `src/lib.rs:520-563`); unknown type skips filtering | S | P2 |
| 6 | `isPropertyCompatibleWithModifier` | 386 | Partial | `subkey_allowed_by_platform` only handles `settings.*` platform keys from `product.platforms`; no context-modifier union, template exception or leaf-platform expansion | M | P2 |
| 7 | `fillEnumValues` | 434 | Partial | Enum values offered, deprecated sorted last; missing `isIncludedIntoJsonSchema`/`isOutdated` exclusion and strikeout | S | P2 |
| 8 | `fillKnownStringValues` | 462 | Not replicated | `StringType` returns nothing (`src/completion.rs:426`) | M | P2 |
| 9 | `fillKnownIntValues` | 487 | Not replicated | `IntType` not modelled in completion | M | P2 |
| 10 | `fillBooleanValues` | 512 | Replicated | `true`/`false` for `Kind::Bool` (`src/completion.rs:419-422`) | — | — |
| 11 | `fillShorthandValues` | 517 | Partial | `product` scalar values offered; no custom insert handler (`kmp/lib`/`lib`) and no other shorthand properties | S | P2 |
| 12 | `handleVariantTypeCompletion` | 546 | Not replicated | `Kind::Variant => Vec::new()` (`src/completion.rs:423-425`); no `!<qualifiedName>` lookup after `:`/TAG | M | P2 |
| 13 | `addPropertyWithModifiers` | 566 | Not replicated | Does not suggest `$property@$modifier`, `test-$property@$modifier`, `test-$property` variants; only typed variants normalize | M | P1 |
| 14 | `propertyLookupElement` | 593 | Partial | Label + detail (D3-4) only; no nested-path `.` insertion, no depth weighting, no `NEVER_AUTOCOMPLETE`/`SETTINGS_DEPENDENT` distinction | M | P2 |
| 15 | `LookupElement.weighted` | 631 | Partial | `deprecated_last` ordering only (`src/completion.rs:102-110`) | S | P2 |

Other completion extension points (`plugin.xml:169-185`):
- `AmperSchemaCompletionContributor` (`plugin.xml:169`) — ported as our completion provider (no gap).
- `AmperReferenceCompletionContributor` (`plugin.xml:170`; `intellij.amper/com/intellij/amper/codeInsight/completion/AmperReferenceCompletionContributor.kt`) — Partial: `$catalog.`/`$libs.` + builtin aliases + bare `- ` list items (`src/lib.rs:372-388`); no generic reference completion — S P2.
- `AmperSchemaCompletionDocumentationProvider` (`plugin.xml:180`; `…/AmperSchemaCompletionDocumentationProvider.kt`) — Partial: completion detail doc (`report-b.md` D3-4); no lookup-element documentation popup API → S P3.
- `AmperCompletionFilter` (`plugin.xml:179`), `AmperDollarTypedHandler` (`:181`), `AmperReferenceStartTypedHandler` (`:182`), `AmperVariantTypedHandler` (`:183`), `AmperShorthandDependencyEnterHandler` (`:184`), `AmperDirectoryCompletionContributor` (`:303`) — Not replicated — SDK has no typed-handler / enter-handler / completion-filter / directory-completion contributor API; host front-end filters typed prefixes — Not feasible-SDK — S — P3 (grouped as one row; counted once).

### 3.6 Navigation, rename, references, documentation

Evidence: `plugin.xml:153-168`, `:201-209`, `:319-328`, `:340`, `:424`, `:626-637`, `:650`; classes under `_ref_official-plugin/decompiled/…` per row.

| Item | Official evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| `AmperPathReferenceContributor` | `plugin.xml:159`; `intellij.amper/com/intellij/amper/codeInsight/reference/AmperPathReferenceContributor.kt` | Partial | `//` path definition works (`src/completion.rs:1063-1086`, `src/lib.rs:418-424`); no reference/rename on paths | S | P2 |
| `AmperTemplateFileReferenceContributor` | `plugin.xml:160`; `…/AmperTemplateFileReferenceContributor.kt` | Partial | Same `//` path definition; no references/rename | S | P2 |
| `AmperTaskNameReferenceContributor` | `plugin.xml:161`; `…/AmperTaskNameReferenceContributor.kt` | Not replicated | plugin.yaml task references | M | P3 |
| `AmperPlatformReferenceContributor`, `AmperKeyValueReferenceContributor`, `AmperCatalogReferenceContributor`, `AmperJvmMainClassReferenceContributor`, `AmperModuleDependencyReferenceContributor`, `AmperModuleDirectoryReferenceContributor` | `plugin.xml:153-158`; classes under `com/intellij/amper/codeInsight/{yaml,reference}/` | Partial | Reference *resolution* exists only for `$catalog`/`$libs` (`catalog_definition`), `//` paths (`path_reference_definition`) and builtin aliases; platform/key-value/main-class/module-directory reference resolution not exposed | M | P2 |
| `AmperActionTagReferenceContributor`, `AmperEnumValueReferenceContributor`, `AmperInternalReferenceContributor`, `AmperPluginSettingsClassReferenceContributor`, `AmperSettingReferenceContributor` | `plugin.xml:626-630`; classes under `intellij.amper.kotlin/com/intellij/amper/kotlin/references/` | Not replicated | Kotlin-module yaml references (plugin actions/settings/enum values); depends on plugin/Kotlin model | M | P3 |
| `AmperGotoModuleFileDeclarationHandler` | `plugin.xml:208`; `…/navigation/AmperGotoModuleFileDeclarationHandler.kt` | Replicated | `//dir` resolves to `<dir>/module.yaml` (`src/completion.rs:1063-1086`) | — | — |
| `AmperCatalogUsagesSearcher` (`referencesSearch`) | `plugin.xml:165`; `…/search/AmperCatalogUsagesSearcher.kt` | Partial | Pure functions `catalog_key_occurrences`/`references_at` exist (`src/kotlinnav.rs:322-477`), unregistered: SDK has no `ReferencesProvider` trait/register arm (`report-w2d.md`) | S | P2 |
| `AmperEnumUsagesSearcher` (`referencesSearch`) | `plugin.xml:637`; `intellij.amper.kotlin/com/intellij/amper/kotlin/search/AmperEnumUsagesSearcher.kt` | Partial | `enum_member_usages` pure fn exists (`src/kotlinnav.rs:357-398`); same SDK gap | S | P2 |
| `AmperMapKeyRenameProcessor` | `plugin.xml:325`; `…/refactoring/AmperMapKeyRenameProcessor.kt` | Partial | Rename provider covers only `$catalog`/`$libs` key segments (`src/rename.rs`, `src/lib.rs:702-735`); no arbitrary map-key rename | M | P2 |
| `AmperTaskNameRenameHandler` | `plugin.xml:324`; `…/refactoring/AmperTaskNameRenameHandler.kt` | Partial | Task-key rename under `tasks.*` in plugin.yaml + same-file `performedBy`/`name`/list-shorthand task-name references (`src/rename.rs::task_rename`). Deviation: reference collection is same-file text-level (official resolves TaskName references via the CLI tree model); cross-file (template-applied) references are descoped. | S | ✔ P3 |
| `AmperEnumRenameHandler` | `plugin.xml:650`; `intellij.amper.kotlin/com/intellij/amper/kotlin/refactoring/rename/AmperEnumRenameHandler.kt` | Not replicated | YAML enum-value rename feasible through `rename` provider | M | P2 |
| `AmperRenameVetoer` | `plugin.xml:319`; `intellij.amper/com/intellij/amper/codeInsight/AmperRenameVetoer.kt` | Not replicated | Not feasible-SDK: no rename veto hook | S | P3 |
| `AmperVersionCatalogRenameInputValidator` | `plugin.xml:167`; `…/toml/AmperVersionCatalogRenameInputValidator.kt` | Not replicated | Not feasible-SDK: no per-keystroke validator hook (`report-w2d.md`) | S | P3 |
| `AmperVersionCatalogDescriptionProvider` | `plugin.xml:168`; `…/toml/AmperVersionCatalogDescriptionProvider.kt` | Not replicated | TOML element descriptions; low value | S | P3 |
| `AmperDocumentationTargetProvider` | `plugin.xml:202`; `…/documentation/AmperDocumentationTargetProvider.kt` | Partial (hover complete; F1 blocked) | Hover (2026-12-30 wrap-up) covers key KDoc for `module.yaml` / `project.yaml` / `plugin.yaml` including plugin-only keys, official enum-entry docs, `//module` module docs (name/type/description), catalog coordinates + catalog definition line, builtin aliases and dependency cards (`src/hover.rs`, `src/lib.rs`). Explicit F1 Quick Documentation popup stays blocked: no documentation-target / quick-documentation API in SDK 1.27 (`hover.wit`, `hover-append.wit`, `rendered-doc.wit` verified) | S | P3 |
| `AmperPsiDocumentationTargetProvider` | `plugin.xml:203`; `…/documentation/AmperPsiDocumentationTargetProvider.kt` | Partial (hover complete; F1 blocked) | Same as above | S | P3 |
| `AmperIconProvider` | `plugin.xml:201`; `…/codeInsight/AmperIconProvider.kt` | Replicated | `fileIcons` static patterns (`module.yaml`, `project.yaml`, `plugin.yaml`, `*.module-template.yaml`) + dynamic directory icons (`plugin.toml:436-475`, `src/fileicons.rs`) | — | — |
| `AmperEditorTabTitleProvider` | `plugin.xml:340`; `…/editor/AmperEditorTabTitleProvider.kt` | Not replicated | Not feasible-SDK: no editor tab title API | S | P3 |
| `AmperProjectViewNodeDecorator` (base) | `plugin.xml:322`; `…/project/AmperProjectViewNodeDecorator.kt` | Partial (icons done; text blocked) | All icon layers replicated via dynamic `fileIcons` (`src/fileicons.rs::icon_items`, 2026-12-30 wrap-up): module directory platform icon, project root `kt-module-group` (ModuleGroup), grouping folders containing modules `kt-folders` (Folders), source/test roots `kt-source-root` / `kt-test-root` (SourceRoot/TestRoot, including `src@<platform>` / `test@<platform>`). Host-blocked residual: bold/plain filename text and clearing the location string have no project-tree API; badge/note (`set-file` / `set-file-note`) are deliberately not used because the official decorator shows no badge/note | M | P3 |
| `AmperAndroidProjectViewNodeDecorator` | `plugin.xml:424`; `intellij.amper.android/…/AmperAndroidProjectViewNodeDecorator.kt` | Partial (icon done; text blocked) | The `res/` folder resource-root icon is replicated via the dynamic `kt-res` fileIcon (`src/fileicons.rs::icon_items`); bold/plain name text and clearing the location string remain host-blocked (same API gap as the base decorator) | M | P3 |
| `AmperKeyValuePresentationProvider` (`itemPresentationProvider` for `YAMLKeyValue`) | `plugin.xml:209`; `…/yaml/AmperKeyValuePresentationProvider.kt` | Not replicated | Not feasible-SDK: no item presentation API | S | P3 |
| `AmperTaskActionTypeFoldingBuilder` | `plugin.xml:200`; `…/yaml/AmperTaskActionTypeFoldingBuilder.kt` | Replicated (P3 promoted batch) | Task-action tag folding via `language-features.folding` (`src/lib.rs::TaskActionFolding`, `contributes.providers kinds = ["folding"]`); PRs #20/#26 | S | done |
| `AmperInlineTemplateActionHandler` (2 handlers) | `plugin.xml:327-328`; `…/refactoring/AmperInlineTemplateActionHandler.kt` | Partial | Transformation covered by quickfix ⑬; refactoring action handler channel absent | S | P3 |
| `annotator` entries (15 yaml + 1 kotlin) | `plugin.xml:186-199`, `:631` | Partial | Covered only where our offline diagnostics overlap (§3.4); annotator hooks have no SDK equivalent, `diagnostics` provider is the port | — | — |
| `colorSettingsPage`, `spellchecker.bundledDictionaryProvider`, `editorNotificationProvider` | `plugin.xml:185`, `:204`, `:346` | Not replicated | Cosmetic/UX only; no SDK channels (`colorSettingsPage`/dictionary) — low value | S | P3 |
| `statistics.projectUsagesCollector`, `fileTypeUsageSchemaDescriptor` ×2 | `plugin.xml:205-207` | Not replicated | Telemetry only; intentionally omitted | S | P3 |

### 3.7 Inlays, code vision and line markers

Evidence: `plugin.xml:329-332`, `:345`, `:472`, `:618`, `:680`, `:712`, `:720`; classes under `_ref_official-plugin/decompiled/…` per row. Our inlays: `catalog_ref_hints` (`$catalog`/`$libs` → GAV or upgrade arrow `cur → higher`) and `product_platform_hints` (product platform expansion) in `src/inlays.rs:427-562`; wired at `src/lib.rs:737-750`.

| Item | Official evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| `AmperCatalogDependencyInlayHintsProvider` (+ `CatalogDependencyInlayHintsCollector`) | `plugin.xml:332`; `intellij.amper/com/intellij/amper/codeInsight/inlay/AmperCatalogDependencyInlayHintsProvider.kt`, `…/CatalogDependencyInlayHintsCollector.kt` | Partial | Ours shows GAV/upgrade arrow; official shows catalog value with resolved-version transition at dependency line end (needs resolution data; ours uses catalog files) | S | P2 |
| `AmperPluginSettingsCodeVisionProvider` (+ group setting provider) | `plugin.xml:329-331`; `…/codeInsight/codeVision/AmperPluginSettingsCodeVisionProvider.kt`, `…/AmperPluginHintsCodeVisionGroupSettingProvider.kt` | Partial | `code-lenses` channel: "Go to plugin settings class" lens per key of the top-level `plugins:` mapping in module.yaml/templates; click opens the resolved `pluginInfo.settingsClass` declaration via the open-location command (`src/codevision.rs`). Deviations: no tooltip field in the SDK lens record; target resolution is text-level (`pluginInfo.id`/module-dir default + `interface` scan), unresolved targets emit no lens (official `continue`). The grouping/hints-settings UI (`AmperPluginHintsCodeVisionGroupSettingProvider`) remains descoped. | M | ✔ P3 |
| `AmperKtorAddPluginsInlayHintsProvider` | `plugin.xml:712`; `intellij.amper.ktor/com/intellij/amper/ktor/inlay/AmperKtorAddPluginsInlayHintsProvider.kt` | Not replicated | Extends Ktor plugin starter provider; needs Ktor plugin index/starters | M | P3 |
| `SpringBootStartersAmperInlayHintsProvider` | `plugin.xml:720`; `intellij.amper.springBoot/com/intellij/amper/springBoot/run/SpringBootStartersAmperInlayHintsProvider.kt` | Not replicated | Needs Spring Boot plugin starter index | M | P3 |
| `AmperRunLineMarkerContributor` (yaml) | `plugin.xml:345`; `intellij.amper/com/intellij/amper/execution/run/AmperRunLineMarkerContributor.kt` | Not replicated | Not feasible-SDK: no gutter run-line-marker API | S | P3 |
| `AmperComposeHotReloadRunLineMarkerContributor` (kotlin) | `plugin.xml:472`; `intellij.amper.hotReload/com/intellij/amper/hotReload/AmperComposeHotReloadRunLineMarkerContributor.kt` | Not replicated | Same SDK gap | S | P3 |
| `WasmRunLineMarkerContributor` (kotlin) | `plugin.xml:618`; `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/WasmRunLineMarkerContributor.kt` | Not replicated | Same SDK gap | S | P3 |
| `AmperNativeRunLineMarkerContributor` (kotlin) | `plugin.xml:680`; `intellij.amper.kotlin.native/com/intellij/amper/kotlin/native/execution/run/AmperNativeRunLineMarkerContributor.kt` | Not replicated | Same SDK gap | S | P3 |

Own additions (not official, not gaps): `product_platform_hints`, version-upgrade arrows in
`catalog_ref_hints` (`src/inlays.rs`).

### 3.8 Run configurations and execution

Our run surface: 9 `[[contributes.runConfigTypes]]` (`plugin.toml:156-273`: `kt-android`, `kt-ios`,
`kt-jvm`, `kt-macos`, `kt-linux`, `kt-windows`, `kt-wasm-js`, `kt-js`, `kt-kotlin`), dynamic configs
per module (`src/runconfigs.rs:345-394`): every module gets `kotlin test -m <id> --format=teamcity`;
non-library modules get `kotlin run -m <id>`; compose `jvm/app` additionally gets a `hot-reload` config
with `--compose-hot-reload`; commands `run-kotlin` / `test-kotlin` start them (`src/lib.rs:1085-1121`).
`PluginRunConfiguration` fields are fixed (id/name/program/args/cwd/test/framework), no env/inputs
(`report-w2c.md` D5-1).

#### 3.8.1 RunConfigurationProducer registrations (13) and bases (3)

Evidence: `plugin.xml:342-344`, `:415`, `:476`, `:507`, `:614-617`, `:679`, `:710`, `:718`; decompiled classes under `_ref_official-plugin/decompiled/…` per row (`ground-truth-editor.md` §5).

| # | Producer | Evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|---|
| 1 | `AmperModuleFileConfigurationProducer` | `plugin.xml:342`; `intellij.amper/com/intellij/amper/execution/run/AmperModuleFileConfigurationProducer.kt:17` | Done (PR #26) | Run Anything entries + module.yaml gutter run markers exported per module (`src/runconfigs.rs:450-545`: `GutterMarker`, Run Anything suggestions) | S | P2 |
| 2 | `AmperJavaMainConfigurationProducer` | `plugin.xml:343`; `…/java/execution/AmperJavaMainConfigurationProducer.kt:13` | Not replicated | Per-Java-main config; heuristic scan via `find_files` + regex main | M | P2 |
| 3 | `AmperJavaTestConfigurationProducer` | `plugin.xml:344`; `…/java/execution/AmperJavaTestConfigurationProducer.kt:20` | Not replicated | Per-Java-test config; heuristic scan | M | P2 |
| 4 | `AmperAndroidRunConfigurationProducer` | `plugin.xml:415`; `intellij.amper.android/com/intellij/amper/android/AmperAndroidRunConfigurationProducer.kt:23` | Partial | `kt-android` type + generic run config; no device selection/`-p` (SDK fields) | S | P3 |
| 5 | `AmperComposeHotReloadConfigurationProducer` | `plugin.xml:476`; `intellij.amper.hotReload/com/intellij/amper/hotReload/execution/AmperComposeHotReloadConfigurationProducer.kt:26` | Replicated | Hot-reload config for compose `jvm/app` (`src/runconfigs.rs:310-328`) | — | — |
| 6 | `AmperIosRunConfigurationProducer` | `plugin.xml:507`; `intellij.amper.ios/com/intellij/amper/ios/AmperIosRunConfigurationProducer.kt:24` | Partial | `kt-ios` type + generic run config; no device/`-p` (SDK fields) | S | P3 |
| 7 | `AmperKotlinJvmMainConfigurationProducer` | `plugin.xml:614`; `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/AmperKotlinJvmMainConfigurationProducer.kt:15` | Partial | `kt-jvm` run config at module level; no per-main-class config | S | P2 |
| 8 | `AmperKotlinWasmJsMainConfigurationProducer` | `plugin.xml:615`; `…/AmperKotlinWasmJsMainConfigurationProducer.kt:21` | Partial | `kt-wasm-js` run config; no `-p`/`--main-class` | S | P3 |
| 9 | `AmperKotlinTestConfigurationProducer` | `plugin.xml:616`; `…/AmperKotlinTestConfigurationProducer.kt:30` | Partial | Per-module test config; no test filters (SDK fields) | S | P2 |
| 10 | `AmperKotlinJvmTestConfigurationProducer` | `plugin.xml:617`; `…/AmperKotlinJvmTestConfigurationProducer.kt:27` | Partial | Generic test config; no per-test-method producer | S | P2 |
| 11 | `AmperNativeMainConfigurationProducer` | `plugin.xml:679`; `intellij.amper.kotlin.native/com/intellij/amper/kotlin/native/execution/run/AmperNativeMainConfigurationProducer.kt:16` | Partial | `macos/linux/windows/app` map to `kt-macos`/`kt-linux`/`kt-windows` run configs; library modules excluded from run by design; no native-main producer | S | P3 |
| 12 | `AmperKtorMainConfigurationProducer` | `plugin.xml:710`; `intellij.amper.ktor/com/intellij/amper/ktor/execution/AmperKtorMainConfigurationProducer.kt:6` | Partial | No Ktor-specific producer; generic module run applies when product is runnable | S | P2 |
| 13 | `AmperSpringBootApplicationRunConfigurationProducer` | `plugin.xml:718`; `intellij.amper.springBoot/com/intellij/amper/springBoot/run/AmperSpringBootApplicationRunConfigurationProducer.kt:41` | Not replicated | Needs Spring Boot plugin run-configuration integration | S | P3 |

Abstract bases (`ground-truth-editor.md` §5.2): `AmperCommandConfigurationProducer`
(`intellij.amper/com/intellij/amper/execution/AmperCommandConfigurationProducer.kt:9`),
`BaseAmperJvmMainConfigurationProducer` (`…/execution/run/jvm/BaseAmperJvmMainConfigurationProducer.kt:18`),
`BaseAmperJvmTestConfigurationProducer` (`…/execution/test/jvm/BaseAmperJvmTestConfigurationProducer.kt:40`) —
architecture classes, not separate user features (no row counted).

#### 3.8.2 Run infrastructure registrations

| Item | Official evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| `AmperRunConfigurationType` + `AmperCommandConfiguration` (unified "Kotlin CLI" config with editable command/logLevel/env) | `plugin.xml:306`; `intellij.amper/com/intellij/amper/execution/AmperRunConfigurationType.kt:10`, `…/AmperCommandConfiguration.kt` | Partial | Host configs carry fixed program/args; `PluginRunConfiguration` has no env/inputs hooks (SDK gap, `report-w2c.md`) | M | P3 |
| `AmperGenericConfigurationType` | `plugin.xml:305`; `intellij.amper/com/intellij/amper/externalSystem/AmperGenericConfigurationType.kt:3` | Not replicated | External-system generic run config; host has no external-system API → Not feasible-SDK | M | P3 |
| 8 `amper.commandRunExtension` registrations (`run`, `jvm`, `test`, `jvmTest`, `javaAdapter`, `composeHotReload`, native, ktor) | `plugin.xml:307-311`, `:474`, `:681`, `:711` | Partial | Outcomes partially hardcoded in `src/runconfigs.rs` (plain run/test/hot-reload); no extension point in host | M | P3 |
| 3 `programRunner` debug runners (`AmperJvmDebugRunner`, `AmperTaskDebugRunner`, `AmperJvmTestDebugRunner`) | `plugin.xml:312-314`; `intellij.amper/com/intellij/amper/execution/…/debug/*.kt` | Not replicated | Not feasible-SDK: no debugger-runner extension API | XL | P3 |
| `AmperRunAnythingProvider` | `plugin.xml:315`; `intellij.amper/com/intellij/amper/execution/AmperRunAnythingProvider.kt` | Not replicated | Not feasible-SDK: host has no Run Anything provider API | S | P3 |
| `AmperBuildProjectTaskRunner` (projectTaskRunner) | `plugin.xml:304`; `intellij.amper/com/intellij/amper/build/AmperBuildProjectTaskRunner.kt` | Not replicated | Not feasible-SDK: host has no project task-runner API; `kt-build` proposal (§3.1 #1) is the substitute | M | P3 |
| `AmperAndroidProjectTaskRunner` | `plugin.xml:422`; `intellij.amper.android/…/build/AmperAndroidProjectTaskRunner.kt` | Not replicated | Same + Android plugin integration → Not feasible-SDK | M | P3 |
| `AmperSpringProjectTaskRunner` | `plugin.xml:717`; `intellij.amper.springBoot/com/intellij/amper/springBoot/build/AmperSpringProjectTaskRunner.kt` | Not replicated | Needs Spring Boot plugin integration → Not feasible-SDK | M | P3 |

### 3.9 Templates and wizard

| Item | Official evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| 7 `internalFileTemplate` entries (`Kotlin Android`, `Kotlin Custom`, `Kotlin Desktop`, `Kotlin iOS`, `Kotlin JVM Application`, `Kotlin JVM Library`, `Kotlin KMP Library`) | `plugin.xml:333-339`; `_ref_official-plugin/decompiled/amper/fileTemplates/internal/` (hashes in `report.md` §4) | Replicated | `kt-new-module` command copies the 7 skeletons byte-for-byte (`src/newmodule.rs:30-73`, test `templates_match_official_sources` at `src/newmodule.rs:135+`); difference: command entry instead of New File dialog, existing-module guard in `write_new_module` | — | — |
| `NewAmperFile` action (`AmperCreateFileFromTemplateAction`) | `plugin.xml:368-370`; `intellij.amper/com/intellij/amper/codeInsight/yaml/AmperCreateFileFromTemplateAction.kt` | Replicated via command | See §3.2 #6 | — | — |
| `intellij.kmm.wizard.kotlinToolchain` projectImporter + `newProjectWizard.kotlin.buildSystem` | `intellij.kmm.wizard.kotlinToolchain.xml:12-14`; `intellij.amper.kotlin.xml:84`; `intellij.kmm.wizard.kotlinToolchain/com/intellij/kmm/wizard/kotlinToolchain/KotlinToolchainProjectImporter.kt`; `plugin.xml:625` | Replicated | Host-native `[[contributes.projectGenerators]]` (`plugin.toml:138-139`, `generators/kotlin-toolchain.toml`) mirrors the CLI 0.15.0 interactive flow (5 forms); host has no KMM wizard extension point | — | — |
| Generator artifact fidelity: binary launcher PNG/iOS `Assets.xcassets`, `.mcp.json`, server-only `shared/`, LF line endings, `git init` left to host checkbox | `docs/cli-upgrade-runbook.md` §6; `generators/kotlin-toolchain.toml:16-34`; host engine constraints (AGENTS.md → ide-scaffold facts) | Not feasible-SDK | Host scaffold engine has no binary/asset/eol/OR-condition features | M | P3 |
| CLI `--from-template` project scaffolding (jvm-cli, kotlin-multiplatform-library, ktor-server, spring-boot-kotlin + compose-android/compose-desktop) | `docs/cli-upgrade-runbook.md` §3.2; `kt-init`/`kt-new` (§3.1 #10–11), generator templates | Replicated | Generator + `kt-init`/`kt-new` wrappers; compose-android/desktop standalone forms are not offered by CLI wizard (covered by KMP platform checkboxes) | — | — |

Residual uncertainty (not an SDK gap): iOS targets are not build-verified on this Windows-only dev
machine (`docs/cli-upgrade-runbook.md` §6).

### 3.10 Wrapper and execution channel

Evidence: `docs/cli-upgrade-runbook.md` §3.1/§3.4/§6 (official `AmperWrapperData.kt:106-108`,
`UtilsKt.kt:35-52`, `AmperTaskManager.kt:36-52`, `ConfigureAmperFix.kt:29`); our `src/wrapper.rs`.

| Item | Official behavior / evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| Wrapper detection and pin parsing (bat/sh, zero spawn) | `runbook` §3.1 (`AmperWrapperData.kt:106-108`) | Replicated | `src/wrapper.rs:78-151`; pin also drives completion version gating | — | — |
| Wrapper templates (`kotlin.bat` CRLF / `kotlin` LF) with stable 0.15.0 pin + dist sha | `runbook` §3.1; `src/wrapper/kotlin.bat`, `kotlin.sh` | Replicated | Tests pin CRLF/LF and sha (`src/wrapper.rs:229-252`) | — | — |
| Missing wrapper diagnostic ("Kotlin Toolchain is not configured") | `runbook` §3.4 (`AmperNoBuildSystemConfiguredInspectionBase`) | Replicated | `src/lib.rs:824-842` | — | — |
| `ConfigureAmperFix` runtime fetch of latest wrapper (`fetchLatestVersion` + `downloadKotlinWrappersTo`) | `runbook` §3.4; `intellij.amper/com/intellij/amper/codeInsight/inspections/ConfigureAmperFix.kt:29` | Done (PR #22) | Runtime wrapper version fetch landed (`src/wrappernet.rs`: metadata GET + sha256 verification, memoized; `src/wrapper.rs:183` stamps runtime-fetched scripts) | — | — |
| Execution always uses the project wrapper (first token = wrapper path, cwd = project root, registry override) | `runbook` §3.1 (`UtilsKt.kt:35-52`, `AmperTaskManager.kt:36-52`) | Partial | Not feasible-SDK for 1:1: host pins program strings per capability; command channel runs bare `kotlin` from PATH, dynamic run configs must export bare `kotlin` (host exact-match pin rule; `runbook` §6; `src/wrapper.rs:17-30`); optional project-scoped `process:kotlin` pin in Settings maps bare `kotlin` to the wrapper | XL | P3 |
| Wrapper env family (`KOTLIN_CLI_DOWNLOAD_ROOT`, `KOTLIN_CLI_JRE_DOWNLOAD_ROOT`, `KOTLIN_CLI_BOOTSTRAP_CACHE_DIR`, `KOTLIN_CLI_JAVA_HOME`, `KOTLIN_CLI_JAVA_OPTIONS`, `KOTLIN_CLI_NO_WELCOME_BANNER`, `KOTLIN_CLI_WRAPPER_ALWAYS_USE_INTRINSIC_VERSION`) | `runbook` §3.1 | Replicated (inherited) | Host child processes inherit the user's environment; no plugin action needed | — | — |
| Own features (not official, not gaps): CLI-version compatibility notice, console rules/links | `runbook` §6; `docs/cli-upgrade-runbook.md` §2 principle 3 | — | Declared self-owned features in `src/console_view.rs`, `src/lib.rs:824-873` | — | — |

### 3.11 Other (sync, project model, profiler UI, module integrations)

| Item | Official evidence | Status | Feasibility / channel | Effort | Priority |
|---|---|---|---|---|---|
| Sync pipeline: 19 `amper.syncContributor`, 8 `amper.autoSyncFileProvider`, `afterSyncActivity`, `postStartupActivity`, `AmperSyncProjectAction` | `plugin.xml:211-230`, `:355`, `:418-420`, `:508`, `:619-623`, `:779`; `intellij.amper/com/intellij/amper/project/sync/…` | Not replicated | Not feasible-SDK: no external-system sync / project-model rebuild host API; file-changed subscription + cache invalidation + view refresh substitutes (`src/lib.rs:1124-1176`) | XL | P3 |
| Project open/link/unlink: `projectOpenProcessor`, `externalSystemUnlinkedProjectAware`, link/unlink actions | `plugin.xml:210`, `:323`; actions `plugin.xml:357-364`; `intellij.amper/com/intellij/amper/project/AmperOpenProjectProcessor.kt` | Not replicated | Not feasible-SDK: project open/model policy APIs absent | XL | P3 |
| External system integration: `externalSystemManager`, `externalSystem.dependencyModifier`, Gradle importer | `plugin.xml:316-317`, inside `org.jetbrains.plugins.gradle` extensions block (`plugin.xml:349+`); `intellij.amper/.../externalSystem/*.kt` | Not replicated | Not feasible-SDK: host has no external-system manager | XL | P3 |
| File-based index `AmperIndex` | `plugin.xml:318`; `intellij.amper/com/intellij/amper/codeInsight/index/AmperIndex.kt` | Not replicated | Not feasible-SDK: host has no fileBasedIndex extension; we use `Project::search_text`/`find_files` | M | P3 |
| JVM profiler UI + run configuration extensions (`intellij.amper.jvm.profiler`) | `plugin.xml:535-537`; `intellij.amper.jvm.profiler.xml`; `_ref_official-plugin/decompiled/intellij.amper.jvm.profiler/com/intellij/amper/jvm/profiler/execution/AmperJavaProfilerStarterExtension.kt`, `AsyncProfilerAmperExtension.kt`, `JFRProfilerAmperExtension.kt` | Not replicated | Not feasible-SDK: no profiler panel / runConfigurationExtension / JavaProfilerStarterExtension API; `kt-jaeger` CLI proxy only | XL | P3 |
| Android module integration (sync contributors, task runner, project view decorator, live-edit, licensing) | `plugin.xml:418-435`; `intellij.amper.android` module | Not replicated | Not feasible-SDK: Android SDK/plugin integration | XL | P3 |
| iOS/Xcode module integration | `plugin.xml:508-515`; `intellij.amper.ios` module | Not replicated | Not feasible-SDK: Xcode host integration | XL | P3 |
| Compose resources backend sync contributor | `plugin.xml:779` (module `intellij.amper.compose.resources.backend`) | Not replicated | Sync-dependent; Not feasible-SDK | M | P3 |
| Spring Boot microservices starter manager | `plugin.xml:719`; `intellij.amper.springBoot/.../SpringBootAmperStarterManager.kt` | Not replicated | Not feasible-SDK: needs Spring/microservices plugin integration | M | P3 |
| Kotlin module project integration (`AmperKotlinBuildSystemDependencyManager`, `AmperBuildSystemTypeDetector`, `AmperKotlinProjectConfigurator`, `AmperKotlinBuildSystemFacade`, `AmperKotlinApplicationSettings`) | `plugin.xml:644`, `:647-649`, `:656`; `intellij.amper.kotlin.xml:108-115` | Not replicated | Not feasible-SDK: Kotlin plugin build-system integration APIs | L | P3 |
| Sync inspection widget (`iw.actionProvider`) | `plugin.xml:323`; `…/project/sync/AmperSyncInspectionWidgetActionProvider.kt` | Not replicated | Sync-dependent; Not feasible-SDK | S | P3 |
| `AmperAndroidRunConfigurationContributor` sync wiring etc. | `plugin.xml:420` | Not replicated | Sync-dependent; counted in sync row | — | — |

## 4. Findings — current-code bugs and inconsistencies

| # | Finding | Evidence (ours / official) | Fix | Effort | Priority |
|---|---|---|---|---|---|
| F1 | `official_id("missing-product")` returns `MissingProperties`, which is not an official DiagnosticId enum entry (it is the `MissingPropertiesProblem` class). The official ID for a missing `product` is `FrontendDiagnosticId.ProductNotDefined`. | `src/diagnostics_check.rs:12,59-65,871`; `_ref_official-plugin/decompiled/amper/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt:48`; `_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/frontend/tree/completeTree.kt:149,159` | Map `missing-product` → `ProductNotDefined`; update header comment and tests | S | P1 |
| F2 | `SCAFFOLD_OPTIONS` contains `--target-dir`, but `scaffold_command` unconditionally appends `--target-dir <root>` in `kt-init` option mode → duplicate option; `kt-new` inherits `--target-dir` although official `kotlin new` has no such option. | `src/cli.rs:105-123`; `src/lib.rs:1399-1423`; `_ref_kotlin-toolchain/.../commands/InitCommand.kt:17-21` (`--target-dir`), `AbstractNewProjectCommand.kt:101-146` (no `--target-dir`) | Split `INIT_OPTIONS` / `NEW_OPTIONS` (and reject/override user `--target-dir` cleanly); add regression tests | S | P1 |
| F3 | `kt-publish` wraps only `publish <repository-id>`; official accepts `-m/--module` (repeatable) and `--transitive`/`--non-transitive`. | `src/lib.rs:1300-1317`; `_ref_kotlin-toolchain/.../PublishCommand.kt:59-75` | Add `PUBLISH_OPTIONS` + parse options after repository token | S | P2 |
| F4 | Test configurations still pass `--format=teamcity` with `framework: "plugin"`, but after P10 R2 `register_plugin!` has no `test_results` arm — the teamcity stream has no test-tree consumer. | `src/runconfigs.rs:129-148`; `src/lib.rs:1063-1077`; `.superpowers/sdd/2026-12-17-p10-align/report-r2.md` | Decide: restore own test tree (Appendix A) or drop `--format=teamcity`/framework plugin and document plain output | S | P2 |
| F5 | `plugin.toml` fileIcons lists `plugin.yaml`, and official `isAmperFile` includes `plugin.yaml`; our providers gate on `is_toolchain_yaml` (module/project/template only, case-sensitive) and never serve `plugin.yaml` or mixed-case names. | `plugin.toml:438`; `src/lib.rs:207-213`; `intellij.amper/com/intellij/amper/FileUtilsKt.kt` (`isAmperFile`, `equalsIgnoreCase`) | Extract a shared `is_amper_file` helper incl. `plugin.yaml` and case-insensitive file names; then build plugin.yaml surface (batch 6) | S | P2 |
| F6 | All CLI-forwarded diagnostics get code `cli-forward` with no official DiagnosticId mapping, and forwarding triggers only from the manual `show-problems` command (no save-triggered debounce as planned). | `src/lib.rs:126-162`; `docs/cli-diagnostics-forwarding-plan.md:60-65` | Add debounced save-triggered forwarding + text→official-ID mapping table (`--check`-style snapshot tests) | M | P1 |
| F7 | Forwarded diagnostics use a 1-column range (`start = column`, `end = column + 1`); official ranges are key/value spans. | `src/lib.rs:144-149`; `docs/cli-diagnostics-forwarding-plan.md:89` | Use CLI-reported range end when present, or at least token length | S | P2 |
| F8 | Header doc of `diagnostics_check.rs` repeats the wrong `MissingProperties` wording. | `src/diagnostics_check.rs:12` | Fix together with F1 | S | P1 |

## 5. Summary

| Priority | Gap rows | S | M | L | XL | Estimated effort (nominal h) |
|---|---|---|---|---|---|---|
| P1 | 14 | 12 | 2 | 0 | 0 | 20 |
| P2 | 168 | 114 | 54 | 0 | 0 | 330 |
| P3 | 197 | 88 | 70 | 2 | 37 | 1280 |
| **Total** | **379** | **214** | **126** | **2** | **37** | **1630** |

Notes on the totals:
- Rows are the individual official items in §3 (commands and nested subcommands, 8 actions, 84 action
  classes, 21 factories, 5 contributors, 10 inspections, 148 diagnostic enum entries + 3 non-enum
  diagnostics, 10 value providers, 15 schema-completion methods, 13 run producers, infrastructure,
  templates, wrapper, sync/profiler/module integrations). Replicated items and architecture-only rows
  are excluded; P3 is dominated by 37 XL not-feasible-SDK items (host model APIs, Kotlin/plugin UAST,
  sync, Android/iOS/profiler integrations) — 888 of the 1280 P3 hours are XL items alone.
- The 20 h P1 figure excludes the P1-flagged findings F1/F2/F6/F8 in §4 (they overlap with rows in §3:
  ProductNotDefined, `new`, and the CLI-forward rows); counting §4 separately would add ~14 h.
- The P3 figure is a ceiling for "if the SDK/ecosystem ever allowed it", not a recommended backlog;
  §6 Batch I tracks it without scheduling.

Counts are generated from every row across §3 that carries an Effort and Priority pair
(`Replicated` rows and architecture-only rows are excluded). Nominal hours: S=1, M=4, L=12, XL=24.

## 6. Suggested implementation batches (PR-sized)

- **Batch A — Correctness + cheap P1 wins (mostly S, one PR)**: F1/F8 official-ID fix; F2
  init/new option-table split; `kt-build` wrapper; `AmperModuleDirectoryCompletionProvider`
  (`project.yaml modules` `//dir`); paired quickfixes `AddPlatformsToLibQuickFix`,
  `AddPlatformsToModuleFix`, `ModuleDependencyPlatformsQuickFixFactory`, `SetEmptyObjectFix`,
  `EnableComposeFix` / `AmperEnableComposeInModuleQuickFix`; inspections
  `AmperCanConvertToCatalogVersion`, `AmperEmptyModuleInspection`, `AmperModuleNotInProject`.
- **Batch B — Diagnostics pipeline (M, one PR)**: F6/F7 save-triggered debounced CLI forwarding
  with official-ID mapping and dependency-stage handling; offline P1/P2 diagnostics from §3.4:
  `AmperCanExtractToCatalogVersion`, `UnresolvedTemplate` diagnostic, `DeprecatedEnumValue`/
  `DeprecatedProperty`, `UnknownEnumValue`, `TypeMismatch`/`MissingValue` baseline,
  `NoValueForRequiredProperty`, `ModuleListShouldBeSorted`, Maven coordinate diagnostics
  (space/slash/trailing dot/too few/too many/valid path), `TemplateApplicationLoop`,
  `ComposeVersionWithoutCompose`, `ObsoleteLibProductType`.
- **Batch C — Completion depth (M/L, one or two PRs)**: modifier-variant suggestions
  (`addPropertyWithModifiers`), context modifiers, variant `!tag` completion, known string/int
  values, external-dependency omit set, nested lookup path/weights, template already-applied
  exclusion, catalog existing-entry exclusion; value providers for Kotlin main class (P1),
  Java main class, module directory/module dependency refinements.
- **Batch D — Command surface (S/M, one PR)**: thin wrappers for `show` (6), `task`,
  `tool convert-project`/`jaeger` option tables, `tool generate-keystore`, `tool jdk` (+4),
  `update`; F3 `publish` options.
- **Batch E — Quickfix families (M, one or two PRs)**: project/module wiring fixes
  (`RegisterModuleFix`, `CreateProjectFileWithModule`, `CreateModuleFix`, `CreatePluginYamlFix`,
  `RemoveExplicitRootModuleReferenceFix`, `RemoveGlobFix`, `RemoveModuleReferenceFix`,
  `FixModulePath`, `UnresolvedModuleDeclarationQuickFixFactory`,
  `UnresolvedModuleDependencyQuickFixFactory`, `SortProjectModuleListFix`,
  `MoveDependencyUnderContext*`), dependency/publishing/platform factories
  (`DependencyIsNotMultiplatformQuickFixFactory`,
  `ModuleDependencyWithOverriddenVersionQuickFixFactory`,
  `PlatformsAreNotSupportedQuickFixFactory`, `Disable/EnablePublishing`,
  `UpdateWithCatalogVersionFix`, `UpdateVersionToMatchResolvedInCatalog`, `AddComposeDependenciesFix`,
  `EnablePluginFix`, `RemoveRedundantSettingFix`), keystore/source folder generation via CLI/`file_actions`.
- **Batch F — `plugin.yaml` surface (L, separate PRs)**: F5 shared file gate; plugin.yaml schema
  subset + completion/diagnostics/quickfix text families (PluginDiagnosticId 17, plugin task ids,
  plugin quickfix families that are text-only).
- **Batch G — Navigation/rename/references (M)**: wire ReferencesProvider when SDK adds it
  (pure functions already tested), enum-value rename, map-key rename coverage, path/template
  reference rename; TOML catalog inspection + rename validator only after SDK hooks exist.
- **Batch H — Wrapper runtime fetch (M)**: `ConfigureAmperFix` parity — fetch latest version from
  Maven metadata and download wrapper templates via optional `process:powershell`.
- **Batch I — Blocked on host SDK / out of reach (P3, track only)**: run-config fields and
  device/platform args, debug program runners, code vision, run line markers, profiler UI and
  extensions, external-system sync, project open/link APIs, typed handlers/enter handler,
  Kotlin/plugin UAST quickfixes and completions, Android/iOS/Ktor/SpringBoot plugin integrations,
  SwiftPM.

## Appendix A — Deliberately cut own features (P10, 2026-12-17)

These are NOT parity gaps (the official plugin has no equivalent); restore-cost annotations only.
Evidence: `.superpowers/sdd/2026-12-17-p10-align/report-r2.md`, `brief-r1-result.md`,
`drift-list-resolution.md`.

| Own feature removed in P10 | What was removed | Restore cost | Notes |
|---|---|---|---|
| Show family view | `src/showcmd.rs` (11 tests), `kotlin-show` view, `kt-show-modules/tasks/deps` commands (U2) | M–L | Restored (2026-12-28) as `src/showview.rs`: the `kotlin-show` view is the third tab of the Kotlin Modules tool window (group `kotlin-toolchain`), covering `show modules` (default box table), `show tasks` and `show dependencies` (reuses the `depview` parser); command ids are `kt-show-modules-view` / `kt-show-tasks-view` / `kt-show-deps-view` to avoid the §3.1 log-tab wrappers; parsers aligned with CLI 0.15.0 measured output (modules box table + `task :m:t -> deps` lines + `Dependencies of module` box tree); 15 tests |
| Kotlin syntax diagnostics | `kotlinnav::check_kotlin` (unclosed block comment/unclosed string or char literal/unbalanced brackets + duplicate top-level decl) (U3) | S–M | Restored (2026-12-27): `src/kotlinnav.rs` `check_kotlin` (unclosed block comment Error `unclosed-block-comment`, duplicate top-level declaration Warning `duplicate-declaration`) wired to the Kotlin `diagnostics` provider (`plugin.toml`, `src/lib.rs`), 10 tests in `kotlinnav.rs` + 2 wiring tests; hardened for nested block comments, strings/char literals/multi-line raw strings and overload-aware duplicate detection; official still delegates Kotlin syntax to Kotlin support. Expanded (2026-12-28): added Error diagnostics `unclosed-string-literal` (normal string open at EOL; `"""` raw string open at EOF, trailing-quote runs follow Kotlin semantics), `unclosed-char-literal`, and `unclosed-delimiter`/`unmatched-delimiter` for `()[]{}` balancing — string templates `${...}` balanced as code, literal/comment content ignored, +15 tests |
| Test tree | `src/testparse.rs` (8 tests), `src/testing.rs` mocks (2 tests), `impl TestResults`, `test_results` arm (U5) | L | F4: test configs still emit `--format=teamcity` + `framework: "plugin"` |
| Search provider | `src/search.rs`, `searchCategories` contribution, anchor cache in `cache.rs` (U4) | M | Restored and expanded (Batch 3, 2026-12-26): `kotlin-toolchain` category searches modules, catalog keys, `module.yaml` dependency lines, run/test tasks (Command targets that run on selection) and `mainClass` candidates; empty query shows module suggestions only |
| Status item (+ `sync` command) | `STATUS_ID` status item, `refresh_project_status`, `sync` command, ~10 tests (U4) | S–M | Official has no status item; sync command had no real sync backend. Restored as a Project Structure sync status item (2026-12-27): `kotlin-toolchain.sync` shows the module count (`Sync <N>`), a failure warning with the reason, and runs `kt-sync-structure` on click; the old generic status item and backend-less `sync` command were not revived |
| (U1 `kotlin-structure` view) | `src/views_tree.rs` removed in R2 | — | Superseded later by `src/moduletree.rs` (`kotlin-modules` view, `plugin.toml:415-419`), which exists in the current tree |

## Appendix B — Evidence index

- CLI: `_ref_kotlin-toolchain/sources/amper-cli/src/org/jetbrains/amper/cli/commands/RootCommand.kt:95-117`,
  `sources/analytics/amper-fus-analytics/src/org/jetbrains/amper/fus/schema/KnownCommands.kt:8-55`,
  per-command files under `commands/{show,tools,ide}/`, `BuildCommand.kt:17`, `CheckCommand.kt:21`,
  `CleanCommand.kt:85`, `CleanSharedCachesCommand.kt:12,16`, `ComposeHotReloadMcpServerCommand.kt:28`,
  `DataCollectionConsentCommand.kt:17,32,48,57`, `DoCustomCommand.kt:18`, `IdeIntegrationCommand.kt:17,27`,
  `InitCommand.kt:13-21`, `NewCommand.kt:22`, `AbstractNewProjectCommand.kt:101-146`,
  `PackageCommand.kt:27`, `PublishCommand.kt:56-75`, `RunCommand.kt:66`, `ShowCommand.kt:10-17`,
  `TaskCommand.kt:15-31`, `TestCommand.kt:30`, `ToolCommand.kt:11-19`, `UpdateCommand.kt:81`.
- Official plugin descriptors: `_ref_official-plugin/plugin-xml/plugin.xml` lines cited inline;
  `intellij.amper.xml:160-167,255-318,321-370,449-493`; `intellij.amper.kotlin.xml:84,94-95,102-115`;
  `intellij.kmm.wizard.kotlinToolchain.xml:12-14`; `intellij.amper.jvm.profiler.xml`.
- Decompiled official classes: `_ref_official-plugin/decompiled/<module>/…` paths cited inline
  (all names in `ground-truth-editor.md` §2–§8).
- Upstream frontend sources: `_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/frontend/`
  (`diagnostics/FrontendDiagnosticId.kt`, `tree/TreeDiagnosticId.kt`, `project/ProjectDiagnosticId.kt`,
  `tree/completeTree.kt:149,159`).
- Our code: `plugin.toml`, `src/lib.rs`, `src/completion.rs`, `src/quickfix.rs`,
  `src/diagnostics_check.rs`, `src/diag_forward.rs`, `src/runconfigs.rs`, `src/rename.rs`,
  `src/kotlinnav.rs`, `src/inlays.rs`, `src/hover.rs`, `src/wrapper.rs`, `src/cli.rs`,
  `src/newmodule.rs`, `src/moduletree.rs`, `src/catalogrefs.rs`, `src/schema_data.rs`,
  `generators/kotlin-toolchain.toml`.
- Prior notes reconciled: `.superpowers/sdd/2026-12-17-p9-audit/drift-list.md`,
  `.superpowers/sdd/2026-12-17-p10-align/{plan,drift-list-resolution,report-*,brief-*}.md`,
  `docs/cli-upgrade-runbook.md`, `docs/cli-diagnostics-forwarding-plan.md`,
  `docs/superpowers/specs/2026-12-16-full-parity-design.md`,
  `docs/superpowers/plans/2026-12-16-full-parity-p2-p3-p4.md`.







