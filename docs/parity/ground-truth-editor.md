# Ground Truth: Official Editor Integration Names

Raw extraction only. No comparison with the local plugin was performed.

Sources:
- Official plugin zip `amper-plugin-263.9005.22.zip` (Marketplace plugin numeric id `31850`, XML id `org.jetbrains.kotlin-toolchain`, update id `1235255`), unpacked under `_ref_official-plugin/`.
- Plugin descriptors copied to `_ref_official-plugin/plugin-xml/` (`plugin.xml` + 16 module XML descriptors).
- Decompiled sources under `_ref_official-plugin/decompiled/` (Vineflower 1.12.0; `amper/` from `intellij.libraries.amper.jar`, all other module folders from their module jars).

## 1. Summary of measured counts

| Item | Measured |
|---|---|
| XML `<intentionAction>` registrations (unique, plugin.xml) | 10 |
| XML `<amper.valueCompletionProvider>` registrations (plugin.xml, both modules) | 10 (8 intellij.amper + 2 intellij.amper.kotlin) |
| XML `<localInspection>` registrations (plugin.xml) | 10 |
| XML `<runConfigurationProducer>` registrations (plugin.xml) | 13 |
| XML `<amper.quickFixContributor>` registrations (plugin.xml) | 5 |
| QuickFix/Intention action classes implementing action bases directly (top-level) | 56 |
| QuickFix/Intention action classes implementing action bases directly (nested) | 17 |
| Indirect QuickFix/Intention action subclasses | 11 |
| `AmperBuildProblemQuickFixFactory` implementations | 21 |
| `AmperQuickFixContributor` interface + implementations/bases | 7 (1 interface + 1 abstract base + 5 concrete registered) |
| `AmperValueCompletionProvider` implementations | 10 |
| `LocalInspectionTool` / inspection classes (including abstract bases) | 16 |
| RunConfigurationProducer classes (including 3 abstract bases) | 16 |
| DiagnosticId enum classes | 6 |

Note on expectations: raw measurement gives 10 valueCompletionProvider registrations (not 8 if counting all modules), 10 localInspection registrations (not 11), 191 top-level `DeclarationOf*.class` entries in `intellij.libraries.amper.jar` (108 base + 83 `*Kt` helper; 223 entries including nested `$` classes; not 192), and 84 action classes (56 top-level + 17 nested direct + 11 indirect) rather than ~45. Figures below are the unfiltered measured values.

## 2. XML-registered intentionAction classes

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml` lines 249-302 (9 yaml/UAST) and lines 638-643 (1 kotlin); standalone copies in `intellij.amper.xml:321-370` and `intellij.amper.kotlin.xml:102-107`.

| # | Class name | Language | Evidence |
|---|---|---|---|
| 1 | `com.intellij.amper.codeInsight.intention.AmperConvertCatalogDependencyIntention` | yaml | `plugin.xml:249` |
| 2 | `com.intellij.amper.codeInsight.intention.AmperCreateSourceFolderIntention` | yaml | `plugin.xml:255` |
| 3 | `com.intellij.amper.codeInsight.intention.templates.AmperMoveToTemplateIntention` | yaml | `plugin.xml:261` |
| 4 | `com.intellij.amper.codeInsight.intention.templates.AmperInlineTemplateIntention` | yaml | `plugin.xml:267` |
| 5 | `com.intellij.amper.codeInsight.intention.templates.AmperInlineTemplateElementIntention` | yaml | `plugin.xml:273` |
| 6 | `com.intellij.amper.codeInsight.intention.ExpandShorthandPropertyIntention` | yaml | `plugin.xml:279` |
| 7 | `com.intellij.amper.codeInsight.intention.CollapseToShorthandPropertyIntention` | yaml | `plugin.xml:285` |
| 8 | `com.intellij.amper.codeInsight.intention.AmperCreateCatalogIntention` | yaml | `plugin.xml:291` |
| 9 | `com.intellij.amper.codeInsight.intention.AmperSetMainMethodAsEntrypoint` | UAST | `plugin.xml:297` |
| 10 | `com.intellij.amper.kotlin.codeInsight.intention.AmperSetConfigurableClassAsSettings` | kotlin | `plugin.xml:638` |

## 3. ValueCompletionProvider implementations

### 3.1 XML registrations (`<amper.valueCompletionProvider>`)

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml` lines 171-178 (intellij.amper, 8 entries) and lines 632-633 (intellij.amper.kotlin, 2 entries); standalone copies `intellij.amper.xml:160-167` and `intellij.amper.kotlin.xml:94-95`.

| # | Implementation class | Module / evidence |
|---|---|---|
| 1 | `com.intellij.amper.codeInsight.completion.AmperCatalogDependencyCompletionProvider` | `plugin.xml:171` |
| 2 | `com.intellij.amper.codeInsight.completion.AmperJavaMainClassCompletionProvider` | `plugin.xml:172` |
| 3 | `com.intellij.amper.codeInsight.completion.AmperModuleDependencyCompletionProvider` | `plugin.xml:173` |
| 4 | `com.intellij.amper.codeInsight.completion.AmperModuleDirectoryCompletionProvider` | `plugin.xml:174` |
| 5 | `com.intellij.amper.codeInsight.completion.AmperPluginTaskCompletionProvider` | `plugin.xml:175` |
| 6 | `com.intellij.amper.codeInsight.completion.AmperSwiftPackageDependencyCompletionProvider` | `plugin.xml:176` |
| 7 | `com.intellij.amper.codeInsight.completion.AmperTemplateCompletionProvider` | `plugin.xml:177` |
| 8 | `com.intellij.amper.codeInsight.completion.AmperTaskNameCompletionProvider` | `plugin.xml:178` |
| 9 | `com.intellij.amper.kotlin.codeInsight.completion.AmperKotlinMainClassCompletionProvider` | `plugin.xml:632` |
| 10 | `com.intellij.amper.kotlin.codeInsight.completion.AmperPluginSettingsClassCompletionProvider` | `plugin.xml:633` |

### 3.2 Decompiled classes implementing `AmperValueCompletionProvider`

| # | Class | Source evidence | Supertypes (decompiled header) |
|---|---|---|---|
| 1 | `AmperKotlinMainClassCompletionProvider` | `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/completion/AmperKotlinMainClassCompletionProvider.kt:30` | `AmperValueCompletionProvider` |
| 2 | `AmperPluginSettingsClassCompletionProvider` | `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/completion/AmperPluginSettingsClassCompletionProvider.kt:31` | `AmperValueCompletionProvider` |
| 3 | `AmperCatalogDependencyCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperCatalogDependencyCompletionProvider.kt:33` | `AmperValueCompletionProvider, DumbAware` |
| 4 | `AmperJavaMainClassCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperJavaMainClassCompletionProvider.kt:21` | `AmperValueCompletionProvider` |
| 5 | `AmperModuleDependencyCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperModuleDependencyCompletionProvider.kt:47` | `AmperValueCompletionProvider, DumbAware` |
| 6 | `AmperModuleDirectoryCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperModuleDirectoryCompletionProvider.kt:25` | `AmperValueCompletionProvider` |
| 7 | `AmperPluginTaskCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperPluginTaskCompletionProvider.kt:37` | `AmperValueCompletionProvider` |
| 8 | `AmperSwiftPackageDependencyCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperSwiftPackageDependencyCompletionProvider.kt:38` | `AmperValueCompletionProvider, DumbAware` |
| 9 | `AmperTaskNameCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperTaskNameCompletionProvider.kt:27` | `AmperValueCompletionProvider` |
| 10 | `AmperTemplateCompletionProvider` | `intellij.amper/com/intellij/amper/codeInsight/completion/AmperTemplateCompletionProvider.kt:31` | `AmperValueCompletionProvider` |

Measured: 10 implementations total (8 in `intellij.amper`, 2 in `intellij.amper.kotlin`).

## 4. Inspection classes

### 4.1 XML registrations (`<localInspection>`)

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml` lines 239-248; standalone copies `intellij.amper.xml:255-318`.

| # | shortName | Language | Level | Implementation class | Evidence |
|---|---|---|---|---|---|
| 1 | `AmperCanConvertToCatalogVersion` | yaml | WARNING | `com.intellij.amper.codeInsight.inspections.AmperCanConvertToCatalogVersionInspectionForYaml` | `plugin.xml:239` |
| 2 | `AmperCanExtractToCatalogVersion` | yaml | INFORMATION | `com.intellij.amper.codeInsight.inspections.AmperCanExtractToCatalogVersionInspectionForYaml` | `plugin.xml:240` |
| 3 | `AmperEmptyModuleInspection` | yaml | WARNING | `com.intellij.amper.codeInsight.inspections.AmperEmptyModuleInspectionForYaml` | `plugin.xml:241` |
| 4 | `AmperNoBuildSystemConfigured` | yaml | WARNING | `com.intellij.amper.codeInsight.inspections.AmperNoBuildSystemConfiguredInspectionForYaml` | `plugin.xml:242` |
| 5 | `AmperModuleNotInProject` | yaml | WARNING | `com.intellij.amper.codeInsight.inspections.AmperModuleNotInProjectInspectionForYaml` | `plugin.xml:243` |
| 6 | `AmperReplaceExplicitDependencyWithCatalogEntry` | TOML | WARNING | `com.intellij.amper.codeInsight.toml.AmperReplaceExplicitDependencyWithCatalogEntry` | `plugin.xml:244` |
| 7 | `AmperKeystoreFileDoesNotExist` | Properties |  | `com.intellij.amper.codeInsight.inspections.AmperKeystoreFileDoesNotExist` | `plugin.xml:245` |
| 8 | `AmperUnresolvedMainClassInspection` | yaml | ERROR | `com.intellij.amper.codeInsight.inspections.AmperUnresolvedMainClassInspection` | `plugin.xml:246` |
| 9 | `AmperAmbiguousMainClassInspection` | yaml | WARNING | `com.intellij.amper.codeInsight.inspections.AmperAmbiguousMainClassInspection` | `plugin.xml:247` |
| 10 | `AmperNotMainClassInspection` | yaml | ERROR | `com.intellij.amper.codeInsight.inspections.AmperNotMainClassInspection` | `plugin.xml:248` |

### 4.2 Decompiled inspection classes (including abstract bases)

| # | Class | Source evidence | Supertypes (decompiled header) |
|---|---|---|---|
| 1 | `AmperAmbiguousMainClassInspection` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperAmbiguousMainClassInspection.kt:16` | `AmperMainClassInspectionBase` |
| 2 | `AmperCanConvertToCatalogVersionInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionBase.kt:24` | `LocalInspectionTool` |
| 3 | `AmperCanConvertToCatalogVersionInspectionForYaml` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionForYaml.kt:13` | `AmperCanConvertToCatalogVersionInspectionBase` |
| 4 | `AmperCanExtractToCatalogVersionInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanExtractToCatalogVersionInspectionBase.kt:16` | `LocalInspectionTool` |
| 5 | `AmperCanExtractToCatalogVersionInspectionForYaml` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanExtractToCatalogVersionInspectionForYaml.kt:13` | `AmperCanExtractToCatalogVersionInspectionBase` |
| 6 | `AmperEmptyModuleInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperEmptyModuleInspectionBase.kt:32` | `LocalInspectionTool` |
| 7 | `AmperEmptyModuleInspectionForYaml` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperEmptyModuleInspectionForYaml.kt:19` | `AmperEmptyModuleInspectionBase` |
| 8 | `AmperKeystoreFileDoesNotExist` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperKeystoreFileDoesNotExist.kt:23` | `LocalInspectionTool` |
| 9 | `AmperMainClassInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperMainClassInspectionBase.kt:23` | `LocalInspectionTool` |
| 10 | `AmperModuleNotInProjectInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperModuleNotInProjectInspectionBase.kt:23` | `LocalInspectionTool, DumbAware` |
| 11 | `AmperModuleNotInProjectInspectionForYaml` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperModuleNotInProjectInspectionForYaml.kt:11` | `AmperModuleNotInProjectInspectionBase` |
| 12 | `AmperNoBuildSystemConfiguredInspectionBase` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperNoBuildSystemConfiguredInspectionBase.kt:26` | `LocalInspectionTool` |
| 13 | `AmperNoBuildSystemConfiguredInspectionForYaml` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperNoBuildSystemConfiguredInspectionForYaml.kt:14` | `AmperNoBuildSystemConfiguredInspectionBase, DumbAware` |
| 14 | `AmperNotMainClassInspection` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperNotMainClassInspection.kt:17` | `AmperMainClassInspectionBase` |
| 15 | `AmperUnresolvedMainClassInspection` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperUnresolvedMainClassInspection.kt:15` | `AmperMainClassInspectionBase` |
| 16 | `AmperReplaceExplicitDependencyWithCatalogEntry` | `intellij.amper/com/intellij/amper/codeInsight/toml/AmperReplaceExplicitDependencyWithCatalogEntry.kt:24` | `LocalInspectionTool` |

Measured: 10 registered inspections; 16 classes in the inspection hierarchy (including 6 abstract/base classes and helper fixes that live in the `inspections` package are separate).

## 5. RunConfigurationProducer names

### 5.1 XML registrations (`<runConfigurationProducer>`)

Evidence: `_ref_official-plugin/plugin-xml/plugin.xml` lines 342-344, 415, 476, 507, 614-617, 679, 710, 718.

| # | Implementation class | Evidence |
|---|---|---|
| 1 | `com.intellij.amper.execution.run.AmperModuleFileConfigurationProducer` | `plugin.xml:342` |
| 2 | `com.intellij.amper.java.execution.AmperJavaMainConfigurationProducer` | `plugin.xml:343` |
| 3 | `com.intellij.amper.java.execution.AmperJavaTestConfigurationProducer` | `plugin.xml:344` |
| 4 | `com.intellij.amper.android.AmperAndroidRunConfigurationProducer` | `plugin.xml:415` |
| 5 | `com.intellij.amper.hotReload.execution.AmperComposeHotReloadConfigurationProducer` | `plugin.xml:476` |
| 6 | `com.intellij.amper.ios.AmperIosRunConfigurationProducer` | `plugin.xml:507` |
| 7 | `com.intellij.amper.kotlin.execution.AmperKotlinJvmMainConfigurationProducer` | `plugin.xml:614` |
| 8 | `com.intellij.amper.kotlin.execution.AmperKotlinWasmJsMainConfigurationProducer` | `plugin.xml:615` |
| 9 | `com.intellij.amper.kotlin.execution.AmperKotlinTestConfigurationProducer` | `plugin.xml:616` |
| 10 | `com.intellij.amper.kotlin.execution.AmperKotlinJvmTestConfigurationProducer` | `plugin.xml:617` |
| 11 | `com.intellij.amper.kotlin.native.execution.run.AmperNativeMainConfigurationProducer` | `plugin.xml:679` |
| 12 | `com.intellij.amper.ktor.execution.AmperKtorMainConfigurationProducer` | `plugin.xml:710` |
| 13 | `com.intellij.amper.springBoot.run.AmperSpringBootApplicationRunConfigurationProducer` | `plugin.xml:718` |

### 5.2 Decompiled RunConfigurationProducer classes

| # | Class | Source evidence | Supertypes (decompiled header) |
|---|---|---|---|
| 1 | `AmperAndroidRunConfigurationProducer` | `intellij.amper.android/com/intellij/amper/android/AmperAndroidRunConfigurationProducer.kt:23` | `LazyRunConfigurationProducer<AndroidRunConfiguration>` |
| 2 | `AmperComposeHotReloadConfigurationProducer` | `intellij.amper.hotReload/com/intellij/amper/hotReload/execution/AmperComposeHotReloadConfigurationProducer.kt:26` | `AmperCommandConfigurationProducer` |
| 3 | `AmperIosRunConfigurationProducer` | `intellij.amper.ios/com/intellij/amper/ios/AmperIosRunConfigurationProducer.kt:24` | `LazyRunConfigurationProducer<AppCodeAppRunConfiguration>` |
| 4 | `AmperNativeMainConfigurationProducer` | `intellij.amper.kotlin.native/com/intellij/amper/kotlin/native/execution/run/AmperNativeMainConfigurationProducer.kt:16` | `AmperCommandConfigurationProducer` |
| 5 | `AmperKotlinJvmMainConfigurationProducer` | `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/AmperKotlinJvmMainConfigurationProducer.kt:15` | `BaseAmperJvmMainConfigurationProducer, DumbAware` |
| 6 | `AmperKotlinJvmTestConfigurationProducer` | `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/AmperKotlinJvmTestConfigurationProducer.kt:27` | `BaseAmperJvmTestConfigurationProducer, DumbAware` |
| 7 | `AmperKotlinTestConfigurationProducer` | `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/AmperKotlinTestConfigurationProducer.kt:30` | `AmperCommandConfigurationProducer` |
| 8 | `AmperKotlinWasmJsMainConfigurationProducer` | `intellij.amper.kotlin/com/intellij/amper/kotlin/execution/AmperKotlinWasmJsMainConfigurationProducer.kt:21` | `AmperCommandConfigurationProducer, DumbAware` |
| 9 | `AmperKtorMainConfigurationProducer` | `intellij.amper.ktor/com/intellij/amper/ktor/execution/AmperKtorMainConfigurationProducer.kt:6` | `AmperKotlinJvmMainConfigurationProducer` |
| 10 | `AmperSpringBootApplicationRunConfigurationProducer` | `intellij.amper.springBoot/com/intellij/amper/springBoot/run/AmperSpringBootApplicationRunConfigurationProducer.kt:41` | `LazyRunConfigurationProducer<SpringBootApplicationRunConfiguration>` |
| 11 | `AmperCommandConfigurationProducer` | `intellij.amper/com/intellij/amper/execution/AmperCommandConfigurationProducer.kt:9` | `LazyRunConfigurationProducer<AmperCommandConfiguration>` |
| 12 | `AmperModuleFileConfigurationProducer` | `intellij.amper/com/intellij/amper/execution/run/AmperModuleFileConfigurationProducer.kt:17` | `AmperCommandConfigurationProducer` |
| 13 | `BaseAmperJvmMainConfigurationProducer` | `intellij.amper/com/intellij/amper/execution/run/jvm/BaseAmperJvmMainConfigurationProducer.kt:18` | `AmperCommandConfigurationProducer` |
| 14 | `BaseAmperJvmTestConfigurationProducer` | `intellij.amper/com/intellij/amper/execution/test/jvm/BaseAmperJvmTestConfigurationProducer.kt:40` | `AmperCommandConfigurationProducer` |
| 15 | `AmperJavaMainConfigurationProducer` | `intellij.amper/com/intellij/amper/java/execution/AmperJavaMainConfigurationProducer.kt:13` | `BaseAmperJvmMainConfigurationProducer, DumbAware` |
| 16 | `AmperJavaTestConfigurationProducer` | `intellij.amper/com/intellij/amper/java/execution/AmperJavaTestConfigurationProducer.kt:20` | `BaseAmperJvmTestConfigurationProducer, DumbAware` |

Measured: 13 registered producers; 16 producer classes total (13 registered + 3 abstract bases `AmperCommandConfigurationProducer`, `BaseAmperJvmMainConfigurationProducer`, `BaseAmperJvmTestConfigurationProducer`).

## 6. QuickFix / intentionAction class names

Action bases counted as direct action implementations: `IntentionAction`, `LocalQuickFix`, `LocalQuickFixOnPsiElement`, `LocalQuickFixAndIntentionActionOnPsiElement`, `PsiUpdateModCommandAction`, `PsiBasedModCommandAction`, `ModCommandAction`, `ModCommandFix`, `ModCommandQuickFix`, `PsiUpdateModCommandQuickFix`, `BuildIssueQuickFix`, `CommonIntentionAction`.

### 6.1 Direct action classes - top-level (56)

| # | Class | Source evidence | Supertypes |
|---|---|---|---|
| 1 | `AcceptAndroidLicensesQuickFix` | `intellij.amper.android/com/intellij/amper/android/licenses/AcceptAndroidLicensesQuickFix.kt:14` | `BuildIssueQuickFix` |
| 2 | `AmperEnableComposeInModuleQuickFix` | `intellij.amper.compose.backend/com/intellij/amper/compose/backend/quickfix/AmperEnableComposeInModuleQuickFix.kt:17` | `PsiUpdateModCommandQuickFix` |
| 3 | `AmperSetConfigurableClassAsSettings` | `intellij.amper.kotlin/com/intellij/amper/kotlin/codeInsight/intention/AmperSetConfigurableClassAsSettings.kt:37` | `PsiBasedModCommandAction(KtClass::class.java)` |
| 4 | `AmperAddDependencyQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperAddDependencyQuickFix.kt:66` | `IntentionAction` |
| 5 | `AddParameterToTaskActionFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddParameterToTaskActionFix.kt:17` | `PsiUpdateModCommandAction( function as PsiElement )` |
| 6 | `AddPropertyToConfigurableInterfaceFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddPropertyToConfigurableInterfaceFix.kt:18` | `PsiUpdateModCommandAction( classOrObject as PsiElement )` |
| 7 | `AmperAddTaskActionToFileCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AmperAddTaskActionToFileCommand.kt:16` | `PsiUpdateModCommandAction(file as PsiElement)` |
| 8 | `AmperCreateFileForTaskActionCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AmperCreateFileForTaskActionCommand.kt:20` | `PsiUpdateModCommandAction(element)` |
| 9 | `CreateTaskActionQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/CreateTaskActionQuickFix.kt:31` | `PsiBasedModCommandAction(element)` |
| 10 | `SetTaskActionQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/SetTaskActionQuickFix.kt:17` | `PsiBasedModCommandAction(taskAction)` |
| 11 | `ConfigureAmperFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/ConfigureAmperFix.kt:29` | `LocalQuickFix, DumbAware` |
| 12 | `CreateProjectFileWithModule` | `intellij.amper/com/intellij/amper/codeInsight/inspections/CreateProjectFileWithModule.kt:16` | `ModCommandAction` |
| 13 | `IgnoreAllModulesInFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/IgnoreAllModulesInFix.kt:21` | `ModCommandQuickFix` |
| 14 | `OpenAmperProjectFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/OpenAmperProjectFix.kt:20` | `LocalQuickFix, DumbAware` |
| 15 | `RegisterModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/RegisterModuleFix.kt:10` | `PsiUpdateModCommandAction(projectFile as PsiElement)` |
| 16 | `AmperConvertCatalogDependencyIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperConvertCatalogDependencyIntention.kt:17` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 17 | `AmperCreateCatalogIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperCreateCatalogIntention.kt:30` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 18 | `AmperCreateSourceFolderIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperCreateSourceFolderIntention.kt:30` | `IntentionAction` |
| 19 | `AmperSetMainMethodAsEntrypoint` | `intellij.amper/com/intellij/amper/codeInsight/intention/AmperSetMainMethodAsEntrypoint.kt:34` | `PsiBasedModCommandAction(PsiElement::class.java), DumbAware` |
| 20 | `CollapseToShorthandPropertyIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/CollapseToShorthandPropertyIntention.kt:25` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 21 | `ExpandShorthandPropertyIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/ExpandShorthandPropertyIntention.kt:14` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 22 | `AmperInlineTemplateElementAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementAction.kt:23` | `PsiBasedModCommandAction(element)` |
| 23 | `AmperInlineTemplateElementIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementIntentionBase.kt:17` | `ModCommandAction` |
| 24 | `AmperInlineTemplateIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:16` | `PsiBasedModCommandAction<PsiElement>` |
| 25 | `AmperMoveToTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:36` | `PsiBasedModCommandAction(element)` |
| 26 | `AmperMoveToTemplateIntentionBase` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateIntentionBase.kt:17` | `ModCommandAction` |
| 27 | `AbstractRemoveListElementFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AbstractRemoveListElementFix.kt:14` | `PsiUpdateModCommandAction<PsiElement>` |
| 28 | `AddComposeDependenciesFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddComposeDependenciesFix.kt:14` | `PsiBasedModCommandAction(PsiElement::class.java)` |
| 29 | `AddPlatformsToLibQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddPlatformsToLibQuickFix.kt:25` | `LocalQuickFixAndIntentionActionOnPsiElement(element)` |
| 30 | `AddPlatformsToModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AddPlatformsToModuleFix.kt:15` | `PsiUpdateModCommandAction(topLevelValue)` |
| 31 | `AndroidVersionAtLeastMinSdkQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AndroidVersionAtLeastMinSdkQuickFix.kt:23` | `PsiUpdateModCommandAction(element)` |
| 32 | `CreateModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/CreateModuleFix.kt:42` | `PsiBasedModCommandAction(element)` |
| 33 | `CreatePluginYamlFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/CreatePluginYamlFix.kt:26` | `PsiBasedModCommandAction(element)` |
| 34 | `EnableComposeFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnableComposeFix.kt:33` | `PsiUpdateModCommandAction(element)` |
| 35 | `EnablePluginFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnablePluginFix.kt:11` | `PsiUpdateModCommandAction(pluginConfigurationBlock as PsiElement)` |
| 36 | `FixMainClassName` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixMainClassName.kt:10` | `PsiUpdateModCommandAction(element as PsiElement)` |
| 37 | `FixModulePath` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixModulePath.kt:12` | `PsiUpdateModCommandAction(element)` |
| 38 | `FixTemplateReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/FixTemplateReferenceFix.kt:30` | `PsiBasedModCommandAction(element)` |
| 39 | `GenerateKeystorePropertiesFileFixModCommand` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateKeystorePropertiesFileFixModCommand.kt:29` | `ModCommandAction` |
| 40 | `GenerateKeystoreQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateKeystoreQuickFix.kt:17` | `LocalQuickFixAndIntentionActionOnPsiElement(psiElement)` |
| 41 | `GenerateSourceFoldersFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateSourceFoldersFix.kt:11` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 42 | `GenerateSourceFoldersWithPlatformsFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/GenerateSourceFoldersWithPlatformsFix.kt:16` | `PsiUpdateModCommandAction(PsiElement::class.java)` |
| 43 | `MavenClassifierAddMissingSpaceQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenClassifierAddMissingSpaceQuickFix.kt:13` | `PsiUpdateModCommandAction(element)` |
| 44 | `MavenCoordinatesRemoveBadSymbolsQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveBadSymbolsQuickFix.kt:10` | `PsiUpdateModCommandAction<PsiElement>` |
| 45 | `MoveDependencyUnderContext` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MoveDependencyUnderContext.kt:22` | `PsiUpdateModCommandAction( anchor ), DumbAware` |
| 46 | `MoveDependencyUnderContextWithChoice` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MoveDependencyUnderContextWithChoice.kt:13` | `PsiBasedModCommandAction( anchor ), DumbAware` |
| 47 | `RemoveMavenClassifierQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveMavenClassifierQuickFix.kt:11` | `PsiUpdateModCommandAction(element)` |
| 48 | `RemoveRedundantSettingFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveRedundantSettingFix.kt:21` | `PsiUpdateModCommandAction(element)` |
| 49 | `RenameTemplateFileFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RenameTemplateFileFix.kt:28` | `ModCommandAction` |
| 50 | `RunSyncQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RunSyncQuickFix.kt:16` | `IntentionAction, Iconable` |
| 51 | `SortProjectModuleListFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/SortProjectModuleListFix.kt:25` | `PsiUpdateModCommandAction(element)` |
| 52 | `UnresolvedGradleMavenDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedGradleMavenDependencyQuickFix.kt:16` | `PsiUpdateModCommandAction( element )` |
| 53 | `UpdateVersionToMatchResolvedInCatalog` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UpdateVersionToMatchResolvedInCatalog.kt:26` | `PsiBasedModCommandAction( catalogElement )` |
| 54 | `UpdateVersionToMatchResolvedLocally` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UpdateVersionToMatchResolvedLocally.kt:18` | `PsiUpdateModCommandAction( element )` |
| 55 | `AmperShowDirectReferencesToDependency` | `intellij.amper/com/intellij/amper/codeInsight/toml/AmperShowDirectReferencesToDependency.kt:29` | `LocalQuickFixOnPsiElement(tomlDependency as PsiElement)` |
| 56 | `UpdateWithCatalogVersionFix` | `intellij.amper/com/intellij/amper/codeInsight/toml/UpdateWithCatalogVersionFix.kt:38` | `ModCommandAction` |

### 6.2 Direct action classes - nested (17)

| # | Class | Source evidence | Supertypes |
|---|---|---|---|
| 1 | `MakeConfigurablePublic` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableMustBePublicFixFactory.kt:41` | `PsiUpdateModCommandAction(element as PsiElement)` |
| 2 | `ConvertConfigurableToInterfaceFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableNotInterfaceFixFactory.kt:49` | `PsiUpdateModCommandAction(element as PsiElement)` |
| 3 | `SetTaskActionCommand` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/SetTaskActionQuickFix.kt:54` | `PsiUpdateModCommandAction(taskAction)` |
| 4 | `ConvertToExistingDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionBase.kt:87` | `PsiUpdateModCommandAction(e)` |
| 5 | `ExtractToOtherVersionDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanConvertToCatalogVersionInspectionBase.kt:108` | `PsiUpdateModCommandAction(e)` |
| 6 | `ConvertToNewDependencyQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/inspections/AmperCanExtractToCatalogVersionInspectionBase.kt:40` | `PsiUpdateModCommandAction(e)` |
| 7 | `IgnoreModulePath` | `intellij.amper/com/intellij/amper/codeInsight/inspections/IgnoreAllModulesInFix.kt:69` | `ModCommandAction` |
| 8 | `InlineAllUsagesAndKeepTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:52` | `ModCommandAction` |
| 9 | `InlineAllUsagesAndRemoveTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:85` | `ModCommandAction` |
| 10 | `InlineThisUsageAndKeepTemplate` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntentionBase.kt:121` | `ModCommandAction` |
| 11 | `ExtractToExistingTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:193` | `PsiUpdateModCommandAction( templateFile as PsiElement )` |
| 12 | `ExtractToNewTemplateAction` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateAction.kt:240` | `ModCommandAction` |
| 13 | `SetJdkVersion` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:153` | `PsiUpdateModCommandAction(file as PsiElement)` |
| 14 | `SetJvmRelease` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:173` | `PsiUpdateModCommandAction(file as PsiElement)` |
| 15 | `SetEmptyObjectFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MissingValueQuickFixFactory.kt:74` | `PsiUpdateModCommandAction(keyValue as PsiElement)` |
| 16 | `DisablePublishingInModuleFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:55` | `PsiUpdateModCommandAction(file as PsiElement)` |
| 17 | `EnablePublishingInDependencyFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:118` | `PsiUpdateModCommandAction(file as PsiElement)` |

### 6.3 Indirect action subclasses (11)

| # | Class | Source evidence | Supertypes |
|---|---|---|---|
| 1 | `AmperInlineTemplateElementIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateElementIntention.kt:3` | `AmperInlineTemplateElementIntentionBase` |
| 2 | `AmperInlineTemplateIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperInlineTemplateIntention.kt:3` | `AmperInlineTemplateIntentionBase` |
| 3 | `AmperMoveToTemplateIntention` | `intellij.amper/com/intellij/amper/codeInsight/intention/templates/AmperMoveToTemplateIntention.kt:3` | `AmperMoveToTemplateIntentionBase` |
| 4 | `MavenCoordinatesRemoveLineBreakQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveLineBreakQuickFix.kt:8` | `MavenCoordinatesRemoveBadSymbolsQuickFix( problem as MavenCoordinatesParsingProblem, element )` |
| 5 | `MavenCoordinatesRemoveSlashQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveSlashQuickFix.kt:8` | `MavenCoordinatesRemoveBadSymbolsQuickFix( problem as MavenCoordinatesParsingProblem, element )` |
| 6 | `MavenCoordinatesRemoveSpaceQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveSpaceQuickFix.kt:8` | `MavenCoordinatesRemoveBadSymbolsQuickFix( problem as MavenCoordinatesParsingProblem, element )` |
| 7 | `MavenCoordinatesRemoveTrailingDotsQuickFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenCoordinatesRemoveTrailingDotsQuickFix.kt:8` | `MavenCoordinatesRemoveBadSymbolsQuickFix( problem as MavenCoordinatesParsingProblem, element )` |
| 8 | `RemoveExplicitRootModuleReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveExplicitRootModuleReferenceFix.kt:6` | `AbstractRemoveListElementFix(element)` |
| 9 | `RemoveGlobFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveGlobFix.kt:6` | `AbstractRemoveListElementFix(element)` |
| 10 | `RemoveModuleReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveModuleReferenceFix.kt:6` | `AbstractRemoveListElementFix(element)` |
| 11 | `RemoveTemplateReferenceFix` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RemoveTemplateReferenceFix.kt:6` | `AbstractRemoveListElementFix(element)` |

### 6.4 QuickFix factory implementations (`AmperBuildProblemQuickFixFactory`, 21)

| # | Class | Source evidence |
|---|---|---|
| 1 | `AmperAddConfigurableAnnotationQuickFix` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperAddConfigurableAnnotationQuickFix.kt:19` |
| 2 | `AddInputOutputToParameterFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/AddInputOutputToParameterFixFactory.kt:19` |
| 3 | `ConfigurableMustBePublicFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableMustBePublicFixFactory.kt:24` |
| 4 | `ConfigurableNotInterfaceFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/ConfigurableNotInterfaceFixFactory.kt:31` |
| 5 | `InvalidTaskActionTypeQuickFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/InvalidTaskActionTypeQuickFixFactory.kt:17` |
| 6 | `RemoveInputOutputAnnotationFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveInputOutputAnnotationFixFactory.kt:19` |
| 7 | `RemoveInputOutputAnnotationFromParameterFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveInputOutputAnnotationFromParameterFixFactory.kt:29` |
| 8 | `RemoveRedundantNullFixFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/RemoveRedundantNullFixFactory.kt:18` |
| 9 | `UnknownPropertyInUserTypeFactory` | `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/plugins/UnknownPropertyInUserTypeFactory.kt:17` |
| 10 | `DependencyIsNotMultiplatformQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/DependencyIsNotMultiplatformQuickFixFactory.kt:16` |
| 11 | `EnableConfiguredPluginFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/EnableConfiguredPluginFixFactory.kt:13` |
| 12 | `JvmReleaseTooLowForDependencyQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/JvmReleaseTooLowForDependencyQuickFixFactory.kt:22` |
| 13 | `MavenClassifiersQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MavenClassifiersQuickFixFactory.kt:11` |
| 14 | `MissingValueQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/MissingValueQuickFixFactory.kt:28` |
| 15 | `ModuleDependencyPlatformsQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/ModuleDependencyPlatformsQuickFixFactory.kt:22` |
| 16 | `ModuleDependencyWithOverriddenVersionQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/ModuleDependencyWithOverriddenVersionQuickFixFactory.kt:12` |
| 17 | `PlatformsAreNotSupportedQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PlatformsAreNotSupportedQuickFixFactory.kt:21` |
| 18 | `PublishingSettingsMissingInDependenciesQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/PublishingSettingsMissingInDependenciesQuickFixFactory.kt:29` |
| 19 | `UnresolvedModuleDeclarationQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedModuleDeclarationQuickFixFactory.kt:9` |
| 20 | `UnresolvedModuleDependencyQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedModuleDependencyQuickFixFactory.kt:11` |
| 21 | `UnresolvedTemplateQuickFixFactory` | `intellij.amper/com/intellij/amper/codeInsight/quickFixes/UnresolvedTemplateQuickFixFactory.kt:11` |

### 6.5 QuickFix contributor registrations

XML `<amper.quickFixContributor>` entries in `plugin.xml`:

| # | Implementation class | Evidence |
|---|---|---|
| 1 | `com.intellij.amper.codeInsight.quickFixes.AmperFrontendQuickFixContributor` | `plugin.xml:235` |
| 2 | `com.intellij.amper.codeInsight.quickFixes.AmperPluginQuickFixContributor` | `plugin.xml:236` |
| 3 | `com.intellij.amper.codeInsight.quickFixes.AmperProjectQuickFixContributor` | `plugin.xml:237` |
| 4 | `com.intellij.amper.codeInsight.quickFixes.AmperTreeReaderQuickFixContributor` | `plugin.xml:238` |
| 5 | `com.intellij.amper.kotlin.quickFixes.AmperKotlinQuickFixContributor` | `plugin.xml:635` |

Decompiled contributor interface/classes (7 total):

- `AmperKotlinQuickFixContributor` - `intellij.amper.kotlin/com/intellij/amper/kotlin/quickFixes/AmperKotlinQuickFixContributor.kt:26` (supertypes: `AmperQuickFixContributor`)
- `AmperFrontendQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperFrontendQuickFixContributor.kt:11` (supertypes: `RegistrarBasedQuickFixContributor`)
- `AmperPluginQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperPluginQuickFixContributor.kt:6` (supertypes: `RegistrarBasedQuickFixContributor`)
- `AmperProjectQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperProjectQuickFixContributor.kt:8` (supertypes: `RegistrarBasedQuickFixContributor`)
- `AmperQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperQuickFixContributor.kt:8` (supertypes: ``)
- `AmperTreeReaderQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/AmperTreeReaderQuickFixContributor.kt:8` (supertypes: `RegistrarBasedQuickFixContributor`)
- `RegistrarBasedQuickFixContributor` - `intellij.amper/com/intellij/amper/codeInsight/quickFixes/RegistrarBasedQuickFixContributor.kt:8` (supertypes: `AmperQuickFixContributor`)

## 7. AmperSchemaCompletionProvider methods and filter chain

Source: `_ref_official-plugin/decompiled/intellij.amper/com/intellij/amper/codeInsight/completion/AmperSchemaCompletionProvider.kt` (636 lines; class declaration line 62).

### 7.1 Method list (15)

| # | Line | Method | Declaration line (decompiled) |
|---|---|---|---|
| 1 | 66 | `addCompletions` | `protected open fun addCompletions(parameters: CompletionParameters, context: ProcessingContext, result: CompletionResultSet) {` |
| 2 | 149 | `AmperTreePath.getContextModifiers` | `private fun AmperTreePath.getContextModifiers(): Set<String> {` |
| 3 | 187 | `handleObjectTypeCompletion` | `private fun handleObjectTypeCompletion(` |
| 4 | 247 | `fillObjectProperties` | `private fun fillObjectProperties(` |
| 5 | 382 | `isPropertyApplicableForProduct` | `private fun isPropertyApplicableForProduct(property: Property, productType: ProductType?): Boolean {` |
| 6 | 386 | `isPropertyCompatibleWithModifier` | `private fun isPropertyCompatibleWithModifier(property: Property, contextModifiers: Set<String>, isTemplate: Boolean, product: AmperProduct?): Boolean {` |
| 7 | 434 | `fillEnumValues` | `private fun fillEnumValues(` |
| 8 | 462 | `fillKnownStringValues` | `private fun fillKnownStringValues(type: StringType, result: CompletionResultSet, isPropertyDeprecated: Boolean = false) {` |
| 9 | 487 | `fillKnownIntValues` | `private fun fillKnownIntValues(type: IntType, result: CompletionResultSet, isPropertyDeprecated: Boolean = false) {` |
| 10 | 512 | `fillBooleanValues` | `private fun fillBooleanValues(result: CompletionResultSet) {` |
| 11 | 517 | `fillShorthandValues` | `private fun fillShorthandValues(property: Property, elementPath: AmperTreePath?, result: CompletionResultSet, project: Project) {` |
| 12 | 546 | `handleVariantTypeCompletion` | `private fun handleVariantTypeCompletion(element: PsiElement?, variantType: VariantType, result: CompletionResultSet) {` |
| 13 | 566 | `addPropertyWithModifiers` | `private fun addPropertyWithModifiers(` |
| 14 | 593 | `propertyLookupElement` | `private fun propertyLookupElement(` |
| 15 | 631 | `LookupElement.weighted` | `private fun LookupElement.weighted(weight: Double): LookupElement {` |

### 7.2 Filtering predicates and data sources (verbatim line references)

- Line 63-64: `propertiesToOmitFromExternalDependencyConstructedFromKey = setOf("artifactId", "groupId", "classifier", "version")`.
- `addCompletions` (line 66): gated on `FileUtilsKt.isAmperFile(...)` (line 68) and `AmperSchemaProvider.Companion.getInstance(...).getRootSchema(...) != null` (lines 70-71); dispatches by schema type at lines 111-145 (`ObjectType`, `ListType`, `EnumType`, `StringType`, `BooleanType`, `IntType`, `VariantType`, `MapType`, `PathType`, `UndefinedType`); passes `isAmperTemplateFile(...)` into object completion; runs all `AmperValueCompletionProvider` extensions via `lazyDumbAwareExtensions(AmperValueCompletionProvider.Companion.EP_NAME, project)` at lines 141-143.
- `getContextModifiers` (line 149): folds `AmperPathEntry.KeyValue` steps, maps `PlatformCtx` to value and `TestCtx` to `"test"` (lines 156-166).
- `handleObjectTypeCompletion` (line 187): branches on `YamlJsonPsiWalker.INSTANCE.isName(elementToCheck)` (`ThreeState.NO/YES`) at lines 200-226; adds `{...}` lookup when not a name; fills shorthand values for properties with `hasShorthand()` and non-error deprecation at lines 209-243.
- `fillObjectProperties` (line 247):
  - Lines 298-323: detects `schema.getDeclaration().isExternalDependencyNotation()` + `AmperTreeSupportKt.isConstructedFromKey(...)` -> `var29`.
  - Lines 326-329: keeps property only if `!isFromKeyAndTheRestNested() && !isHiddenFromCompletion() && isUserSettable() && (!var29 || !propertiesToOmitFromExternalDependencyConstructedFromKey.contains(name))`.
  - Lines 330-333: keeps property only if `(deprecated == null || !deprecated.isError()) && (isTemplate || isPropertyApplicableForProduct(property, productType)) && isPropertyCompatibleWithModifier(property, contextModifiers, isTemplate, product)`.
  - Line 335: skips already present key (`!existingProperties.contains(name)`); line 339: modifier-aware properties call `addPropertyWithModifiers`.
  - Lines 345-372: recurses into nested `ObjectType` when it is already present in parent mapping or constructs a new nested path.
- `isPropertyApplicableForProduct` (line 382): `property.getSpecificToProducts().isEmpty() || contains(specificToProducts, productType)`.
- `isPropertyCompatibleWithModifier` (line 386):
  - Line 387: `platformModifiers = contextModifiers - "test"`.
  - Lines 389-390: platform-agnostic property requires `platformModifiers.isEmpty()`.
  - Lines 391-426: platform-specific property expands `property.getSpecificToPlatforms()` to `Platform.getLeaves()`, computes acceptable leaf platforms (`leafPlatforms` when template with no platform modifiers; `leafPlatformsForModifiers(product, platformModifiers)` when not template; otherwise union of `Platform.get(name).getLeaves()`), and requires non-empty intersection.
  - Line 428: otherwise `true`.
- `fillEnumValues` (line 434): includes enum entry only if `enumValue.isIncludedIntoJsonSchema() && !enumValue.isOutdated()` (line 449); strikeout if property deprecated or `enumValue.getDeprecated() != null` (line 454).
- `fillKnownStringValues` (line 462) and `fillKnownIntValues` (line 487): iterate `type.getKnownValues()`; skip none; weighted by negative index; strikeout by property deprecation.
- `fillBooleanValues` (line 512): adds `"true"` and `"false"` (lines 513-514).
- `fillShorthandValues` (line 517): custom insert handler only when element path matches `"product"` and property name is `"type"` and enum value is `"kmp/lib"`/`"lib"` (lines 518-528); dispatches by `EnumType`/`StringType`/`IntType`/`BooleanType` (lines 531-543).
- `handleVariantTypeCompletion` (line 546): only when element type is `YAMLTokenTypes.TAG` or previous non-space leaf is `YAMLTokenTypes.COLON` (lines 548-550); adds `!<qualifiedName>` lookup elements.
- `addPropertyWithModifiers` (line 566): for each `modifier` in `allModifiers`, adds `$propertyName@$modifier` and `test-$propertyName@$modifier` if not existing; also adds `test-$propertyName` if not existing (lines 569-588).
- `propertyLookupElement` (line 593): chooses insert handler from `ObjectType`/`MapType`/`ListType`/fallback (lines 606-614); lookup string joins nested path names with `.` (lines 621-634); weight `-nestedPath.size() - additionalWeight`; auto-completion policy `NEVER_AUTOCOMPLETE` for nested path, else `SETTINGS_DEPENDENT`.
- `weighted` (line 631): wraps with `PrioritizedLookupElement.withPriority`.

## 8. Diagnostic ID enums and implementations in decompiled sources

Interface `DiagnosticId`: `_ref_official-plugin/decompiled/amper/org/jetbrains/amper/problems/reporting/DiagnosticId.kt:3` (`public interface DiagnosticId`).

| # | Enum | Entry count | Source evidence |
|---|---|---|---|
| 1 | `PluginDiagnosticId` | 17 | `amper/org/jetbrains/amper/frontend/aomBuilder/plugins/PluginDiagnosticId.kt:6` |
| 2 | `FrontendDiagnosticId` | 65 | `amper/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt:6` |
| 3 | `ProjectDiagnosticId` | 11 | `amper/org/jetbrains/amper/frontend/project/ProjectDiagnosticId.kt:6` |
| 4 | `TreeDiagnosticId` | 53 | `amper/org/jetbrains/amper/frontend/tree/TreeDiagnosticId.kt:6` |
| 5 | `ProvisioningDiagnosticId` | 1 | `amper/org/jetbrains/amper/jdk/provisioning/ProvisioningDiagnosticId.kt:6` |
| 6 | `AndroidSdkProvisioningDiagnostic` | 1 | `intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/AndroidSdkProvisioningDiagnostic.kt:6` |

### 8.1 PluginDiagnosticId (17)

Source: `amper/org/jetbrains/amper/frontend/aomBuilder/plugins/PluginDiagnosticId.kt`

`ConflictingCheckNames`, `ConflictingCommandNames`, `ConflictingMarkedPluginPaths`, `ConflictingPluginTaskPaths`, `ConstInitPropertyIsNotFullyResolved`, `InvalidCheckerTaskName`, `PluginDoesntRegisterAnyTasks`, `PluginDuplicateId`, `PluginMissingSchemaClass`, `PluginInvalidSchemaClass`, `PluginNotEnabledButConfigured`, `PluginYamlMissing`, `TaskDependencyLoop`, `TaskOutputProducedByMultipleTasks`, `UndeclaredGeneratedDirectoryOutput`, `UnexpectedPluginProductType`, `UnproducedInputInBuildDirectory`

### 8.2 FrontendDiagnosticId (65)

Source: `amper/org/jetbrains/amper/frontend/diagnostics/FrontendDiagnosticId.kt`

`AliasExpandsToNothing`, `AliasInSinglePlatformModule`, `AliasIntersectsWithNaturalHierarchy`, `AliasIsEmpty`, `AliasUsesNonLeafPlatform`, `AliasUsesUndeclaredPlatform`, `AndroidApplicationIdMissing`, `AndroidSettingCannotBeNull`, `AndroidVersionShouldBeAtLeastMinSdk`, `AndroidVersionTooOld`, `ApplePlatformDeprecatedInKotlin`, `ApplePlatformNotSupportedByKotlin`, `ComposeMaterial3UnknownVersionMapping`, `ComposeHotReloadVersionMismatch`, `ComposeVersionWithoutCompose`, `CredentialsFileDoesNotExist`, `CredentialsFileDoesNotHaveKey`, `DependencyResolutionProblem`, `DependencyVersionIsOverridden`, `IncorrectSettingsSection`, `InvalidKotlinCompilerVersion`, `InvalidXmlForPlexusConfiguration`, `JavaIncrementalCompilationRequiresJava16`, `JdkDistributionRequiresLicense`, `JdkVersionTooLow`, `JvmReleaseTooLowForDependency`, `KeystoreFileDoesNotExist`, `KeystorePropertiesDoesNotContainKey`, `NotifyKlibsIoRequiresMultiplatform`, `KotlinCompilerVersionTooLow`, `KotlinIncrementalCompilationMayBehaveIncorrectly`, `KotlinVersionDoesNotSupportJvmTarget`, `LocalSwiftPackageInRemotePublication`, `LocalSwiftPackageOutsideProject`, `MandatoryFieldInPropertiesFileMustBePresent`, `MavenCentralPublishingEnabledButPublishingDisabled`, `ModuleDependencyDoesntHaveNeededPlatforms`, `ModuleDependencyLoopProblem`, `ModuleDependencySelfProblem`, `NoCatalogValue`, `ObsoleteLibProductType`, `ProductNotDefined`, `ProductPlatformsShouldNotBeEmpty`, `ProductTypeDoesNotSupportPlatform`, `ProductTypeHasNoDefaultPlatforms`, `PublishingSettingsMissingInDependencies`, `RequiredPropertiesMissingForMavenCentralPublication`, `SerializationVersionWithoutSerialization`, `SigningEnabledWithoutPropertiesFile`, `SigningIsRequiredForMavenCentralPublication`, `SourcesJarIsRequiredForMavenCentralPublication`, `SwiftPMDependencyInNonApplePlatform`, `TemplateApplicationLoop`, `TemplateNameWithoutPostfix`, `TestOnlySwiftPMDependency`, `UnknownPluginId`, `UnknownProperty`, `UnknownPropertyInUserControlledType`, `UnknownQualifiers`, `UnresolvedModuleDeclaration`, `UnresolvedModuleDependency`, `UnresolvedTemplate`, `UnsupportedLayout`, `UselessSetting`, `VersionCannotBeEmpty`

### 8.3 ProjectDiagnosticId (11)

Source: `amper/org/jetbrains/amper/frontend/project/ProjectDiagnosticId.kt`

`DoubleStarNotSupportedInGlobs`, `GlobMatchesNothing`, `InvalidGlobPattern`, `ProjectHasNoModules`, `ModuleDirectoryIsNotUnderRoot`, `ModuleDirectoryHasNoModuleFile`, `ModuleListShouldBeSorted`, `ModuleReferenceIsNotDirectory`, `ModuleRootIsIncludedByDefault`, `PluginDependencyNotFound`, `PluginDependencyNotIncludedAsModule`

### 8.4 TreeDiagnosticId (53)

Source: `amper/org/jetbrains/amper/frontend/tree/TreeDiagnosticId.kt`

`AliasesAreNotSupported`, `BlankValueNotAllowed`, `CompoundKeysAreNotSupported`, `ConflictingProperties`, `ExpectedKeyValue`, `ExpectedSingleKeyValuePair`, `DeprecatedEnumValue`, `DeprecatedProperty`, `InvalidPath`, `InvalidPathBackslash`, `InvalidProjectRootRelativePath`, `MappingKeyIsMissing`, `MappingShouldHaveSingleKeyValue`, `MissingValue`, `MultipleQualifiersAreNotSupported`, `MultipleYAMLDocumentsAreNotSupported`, `NestedReferencesAreNotSupported`, `NonReferenceableElement`, `NoValueForRequiredProperty`, `PropertyIsNotSettable`, `ReferenceCannotBeUsedInStringInterpolation`, `ReferenceIsEmpty`, `ReferenceHasUnexpectedType`, `ReferenceMissesClosingBrace`, `ReferenceResolutionRootNotFound`, `ReferenceResolutionLoop`, `ReferenceSegmentIsEmpty`, `ReferenceSegmentIsNotMapping`, `ReferencesAreNotSupported`, `ReferencesAreNotSupportedInKeys`, `TagsAreNotSupported`, `TypeMismatch`, `TypeDoesNotSupportInterpolation`, `UnexpectedNull`, `UnexpectedValue`, `UnknownEnumValue`, `UnresolvedReference`, `ReferenceMemberAccessOnNullable`, `CoordinatesInGradleFormat`, `InvalidTaskActionType`, `BomIsNotSupported`, `LocalDependenciesAreNotSupported`, `MavenClassifiersAreNotSupported`, `MavenCoordinatesHaveLineBreak`, `MavenCoordinatesHavePartEndingWithDot`, `MavenCoordinatesHaveSlash`, `MavenCoordinatesHaveSpace`, `MavenCoordinatesHaveTooFewParts`, `MavenCoordinatesHaveTooManyParts`, `MavenCoordinatesShouldBuildValidPath`, `MissingTaskActionType`, `WrongDependencyFormat`, `SwiftPMDependencyIsNotSupported`

### 8.5 ProvisioningDiagnosticId (1)

Source: `amper/org/jetbrains/amper/jdk/provisioning/ProvisioningDiagnosticId.kt`

`InvalidJavaHome`

### 8.6 AndroidSdkProvisioningDiagnostic (1)

Source: `intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/AndroidSdkProvisioningDiagnostic.kt`

`LocalPackageWithoutManifest`

### 8.7 Other DiagnosticId implementations (non-enum)

- `KotlinSchemaBuildProblem` sealed class implements `BuildProblem, DiagnosticId`: `amper/org/jetbrains/amper/plugins/schema/model/diagnostics/KotlinSchemaBuildProblem.kt:19`. Nested diagnostic classes/open classes found in that file: `CyclicClassReference`, `DefaultsInvalidConstant`, `DefaultsInvalidEnum`, `DefaultsInvalidGetterBlock`, `DefaultsInvalidList`, `DefaultsInvalidMap`, `DefaultsInvalidObject`, `DefaultsInvalidPath`, `DefaultsRedundantNull`, `ForbiddenContextReceivers`, `ForbiddenFunction`, `ForbiddenGenerics`, `ForbiddenLocal`, `ForbiddenMixins`, `ForbiddenPropertyEnabled`, `ForbiddenPropertyExtension`, `ForbiddenPropertyMutable`, `ForbiddenPropertyOverride`, `ForbiddenSealed`, `ForbiddenTaskActionContextParameters`, `ForbiddenTaskActionExtension`, `ForbiddenTaskActionGeneric`, `ForbiddenTaskActionInline`, `ForbiddenTaskActionOverloads`, `ForbiddenTaskActionReturn`, `ForbiddenTaskActionSuspend`, `MustBePublic`, `NotInterface`, `TaskActionMustBePublic`, `TaskActionNotToplevel`, `TaskActionParameterNotPath`, `TaskActionParameterPathConflicting`, `TaskActionParameterPathUnmarked`, `TypeForbiddenProjection`, `TypeMapKeyUnexpected`, `TypeUnexpected`.
- `FailedToAcceptAndroidLicenseId` data object implements `DiagnosticId`: `intellij.libraries.amper.android/org/jetbrains/amper/android/sdk/provisioning/FailedToAcceptAndroidLicenseId.kt:5`.
- `DependencyResolutionDiagnostics` descriptors (`SimpleDiagnosticDescriptor` string ids) in `amper/org/jetbrains/amper/dependency/resolution/diagnostics/DependencyResolutionDiagnostics.kt`: `content.length.mismatch`, `dependency.is.not.multiplatform`, `failed.repackaging.kmp.library`, `hashes.mismatch`, `incomplete.kotlin.archive`, `invalid.kotlin.archive`, `kotlin.metadata.hash.not.resolved`, `kotlin.metadata.missing`, `kotlin.metadata.not.resolved`, `kotlin.project.structure.metadata.missing`, `module.file.not.downloaded`, `more.than.one.variant`, `no.matching.variant.for.platform`, `no.variant.for.platform`, `pom.was.found.but.metadata.is.missing`, `pom.was.not.found`, `project.has.more.than.ten.ancestors`, `several.kotlin.archives`, `successful.download`, `successful.local.resolution`, `unable.to.determine.dependency.version`, `unable.to.determine.dependency.version.for.kotlin.library`, `unable.to.parse.metadata`, `unable.to.parse.pom`, `unable.to.reach.url`, `unable.to.resolve.checksums`, `unable.to.save.downloaded.file`, `unresolved.maven.dependency.packaging.type`, `unexpected.error.on.download`, `unexpected.dependency.format`, `unspecified.dependency.version`, `unsupported.capabilities`.

