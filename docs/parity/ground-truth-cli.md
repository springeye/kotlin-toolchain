# Ground Truth: Official CLI Commands and IDE Actions

Raw extraction only. No comparison with the local plugin was performed.

Sources:
- Upstream repository clone: `_ref_kotlin-toolchain/` (`https://github.com/JetBrains/kotlin-toolchain`, tag `v0.15.0`, commit `cfb9126615ffd3adedafb203fb58ed9edfd70a6f`).
- Official plugin descriptor: `_ref_official-plugin/plugin-xml/plugin.xml` (version `263.9005.22`, plugin numeric id `31850`, XML id `org.jetbrains.kotlin-toolchain`).

## 1. Kotlin CLI top-level commands

Evidence for registration order: `_ref_kotlin-toolchain/sources/amper-cli/src/org/jetbrains/amper/cli/commands/RootCommand.kt:95-117` (`subcommands(...)` call, lines 96-116).
Evidence for separate canonical name list: `_ref_kotlin-toolchain/sources/analytics/amper-fus-analytics/src/org/jetbrains/amper/fus/schema/KnownCommands.kt:8-28` (19 names, identical set).

| # | Command name | Declaring class and source evidence | Root registration | Notes |
|---|---|---|---|---|
| 1 | `build` | `BuildCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/BuildCommand.kt:17` | `RootCommand.kt:96` | visible |
| 2 | `check` | `CheckCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/CheckCommand.kt:21` | `RootCommand.kt:97` | visible |
| 3 | `clean` | `CleanCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/CleanCommand.kt:85` | `RootCommand.kt:98` | visible |
| 4 | `clean-shared-caches` | `CleanSharedCachesCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/CleanSharedCachesCommand.kt:12` | `RootCommand.kt:99` | `hiddenFromHelp = true` at line 16 |
| 5 | `compose-hot-reload-mcp-server` | `ComposeHotReloadMcpServerCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/ComposeHotReloadMcpServerCommand.kt:28` | `RootCommand.kt:100` | visible |
| 6 | `data-collection-consent` | `DataCollectionConsentCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/DataCollectionConsentCommand.kt:17` | `RootCommand.kt:101` | visible |
| 7 | `do` | `DoCustomCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/DoCustomCommand.kt:18` | `RootCommand.kt:102` | visible |
| 8 | `generate-completion` | Clikt built-in `SuspendingCompletionCommand` - `RootCommand.kt:103-105`; name listed in `KnownCommands.kt:16` | `RootCommand.kt:103` | visible (name comes from Clikt; no literal string in this repo) |
| 9 | `ide-integration` | `IdeIntegrationCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/ide/IdeIntegrationCommand.kt:17` | `RootCommand.kt:106` | `hiddenFromHelp = true` at line 27 |
| 10 | `init` | `InitCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/InitCommand.kt:13` | `RootCommand.kt:107` | visible |
| 11 | `new` | `NewCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/NewCommand.kt:22` | `RootCommand.kt:108` | visible |
| 12 | `package` | `PackageCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/PackageCommand.kt:27` | `RootCommand.kt:109` | visible |
| 13 | `publish` | `PublishCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/PublishCommand.kt:56` | `RootCommand.kt:110` | visible |
| 14 | `run` | `RunCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/RunCommand.kt:66` | `RootCommand.kt:111` | visible |
| 15 | `show` | `ShowCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/show/ShowCommand.kt:11` | `RootCommand.kt:112` | visible |
| 16 | `task` | `TaskCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/TaskCommand.kt:15` | `RootCommand.kt:113` | `hiddenFromHelp = true` at line 23 |
| 17 | `test` | `TestCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/TestCommand.kt:30` | `RootCommand.kt:114` | visible |
| 18 | `tool` | `ToolCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/tools/ToolCommand.kt:11` | `RootCommand.kt:115` | visible |
| 19 | `update` | `UpdateCommand` - `sources/amper-cli/src/org/jetbrains/amper/cli/commands/UpdateCommand.kt:81` | `RootCommand.kt:116` | visible |

Measured counts: **19 top-level command names** total; **16** without `hiddenFromHelp = true` (`clean-shared-caches`, `ide-integration`, `task` are hidden). The previously expected figure of 17 does not equal the raw measured 19 (or 16 visible); no filtering was invented to force a match.

### 1.1 Nested subcommands

`show` (`ShowCommand.kt:10-17` registers):
- `modules` - `ShowModulesCommand.kt:39`
- `settings` - `ShowSettingsCommand.kt:21`
- `dependencies` - `ShowDependenciesCommand.kt:43`
- `tasks` - `ShowTasksCommand.kt:15`
- `checks` - `ShowChecksCommand.kt:31`
- `commands` - `ShowCustomCommandsCommand.kt:30`
(all under `sources/amper-cli/src/org/jetbrains/amper/cli/commands/show/`)

`tool` (`ToolCommand.kt:12-19` registers):
- `jaeger` - `tools/JaegerToolCommand.kt:56`
- `jdk` - `tools/JdkToolCommand.kt:22`
  - nested under `jdk`: `jstack`, `jmap`, `jps`, `jcmd` - `tools/JdkToolCommand.kt:24-29`
- `generate-keystore` - `tools/KeystoreToolCommand.kt:18` (note: `KnownSubcommands` at `KnownCommands.kt:42` says `keystore`, which differs from the actual class name literal `generate-keystore`)
- `klib` - `tools/KlibToolCommand.kt:32`
- `xcode-integration` - `tools/XCodeIntegrationCommand.kt:30`, `hiddenFromHelp` true at line 34
- `convert-project` - `tools/ConvertProjectCommand.kt:25`

`ide-integration` (`IdeIntegrationCommand.kt:19-24` registers; hidden):
- `commonize-native-distribution` - `ide/CommonizeNativeDistributionCommand.kt:17`
- `generate-klibs` - `ide/GenerateKlibsCommand.kt:25`
- `manage-xcode` - `ide/ManageXcodeCommand.kt:17`
- `prepare-compose-resources` - `ide/PrepareComposeResourcesCommand.kt:24`

`data-collection-consent` (`DataCollectionConsentCommand.kt:19-23` registers):
- `give` - line 32 (`GiveConsentCommand`)
- `revoke` - line 48 (`RevokeConsentCommand`)
- `show` - line 57 (`ShowConsentCommand`)

`KnownSubcommands` (`KnownCommands.kt:31-55`) lists 19 nested names: checks, commands, dependencies, modules, settings, tasks, jaeger, jdk, keystore, klib, xcode-integration, convert-project, commonize-native-distribution, generate-klibs, manage-xcode, prepare-compose-resources, give, revoke, show.

## 2. IDE action names (plugin XML)

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml:354-375` (`<actions resource-bundle="messages.AmperBundle">`). The same 8 action IDs appear in the standalone module descriptor `_ref_official-plugin/plugin-xml/intellij.amper.xml:449-493` (without `class` attributes in that copy).

| Action id | Implementation class | Evidence |
|---|---|---|
| `Amper.SyncProject` | `com.intellij.amper.project.sync.AmperSyncProjectAction` | `plugin.xml:355` |
| `Amper.RunCodeGeneration` | `com.intellij.amper.project.actions.AmperRunCodeGenerationAction` | `plugin.xml:356` |
| `Amper.AddFileAsAmperProject` | `com.intellij.amper.project.actions.AddFileAsAmperProjectAction` | `plugin.xml:357-360` |
| `Amper.RemoveFileAsAmperProject` | `com.intellij.amper.project.actions.RemoveFileAsAmperProjectAction` | `plugin.xml:361-364` |
| `AmperExtractTemplateAction` | `com.intellij.amper.codeInsight.refactoring.AmperExtractAction` | `plugin.xml:365-367` |
| `NewAmperFile` | `com.intellij.amper.codeInsight.yaml.AmperCreateFileFromTemplateAction` | `plugin.xml:368-370` |
| `Amper.ConvertProjectToAmperExperimental` | `com.intellij.amper.project.AmperConvertProjectExperimentalAction` | `plugin.xml:371` |
| `Amper.ShowTestMetadata` | `com.intellij.amper.execution.test.ShowTestMetadataAction` | `plugin.xml:372-374` |

Measured count: **8 IDE actions**.

## 3. Other top-level CLI options declared in RootCommand.kt

- `--version`, `-v` - `RootCommand.kt:82-86`
- hidden `-repl` / `-Xrepl` - `RootCommand.kt:91` (raises an error message)
- `--log-level` with choices debug/info/warn/error/off - `RootCommand.kt:127-138`
- `--shared-cache-dir` - `RootCommand.kt:140-147`
- `--profile`, `--profiler-snapshot-path`, `--coroutines-debug` - `RootCommand.kt:275-299`
