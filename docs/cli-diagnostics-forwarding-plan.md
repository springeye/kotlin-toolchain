# CLI 诊断转发管线规划（拆批）

> 2026-12-17 · 官方对标 P0 工程的实施规划。事实来源：官方 frontend 源码字节级清单 + 本机 CLI 0.14.1 实测（证据见 §3）。
> 红线：判定权属 CLI 本身——诊断事实来源取自 CLI 实测输出，offline 规则仅作即时反馈且逐项与 CLI 对齐验收。

## 1. 官方诊断全集（字节级清单）

官方模型级诊断分两个枚举（`sources/frontend/schema/src/.../diagnostics/FrontendDiagnosticId.kt` 与 `.../tree/TreeDiagnosticId.kt`），合计 **121 项**（此前口径「56 项」偏小，以本清单为准）：

- **FrontendDiagnosticId**：68 项，其中 2 项 `@Deprecated(DeprecationLevel.ERROR)`（UselessSetting、VersionCannotBeEmpty）不实现，有效 **66 项**。
- **TreeDiagnosticId**：53 项（37 项树/引用/类型解析类 + 16 项 domain-specific）。

⚠️ ID 名单来自单次文本读取，显示层存在词污染风险；**实施每一批前须对该批涉及的 ID 常量做字节级复核**（char 码拼装比对源文件）。

完整名单见附录 A；官方消息文案在 `messages/` 资源与各诊断工厂 KDoc 中，实施时逐项提取。

## 2. SDK / 宿主能力边界（已核查）

| 能力 | 状态 | 依据 |
| --- | --- | --- |
| `publish_diagnostics(path, items)` | ✅ 已在用 | SDK runtime.rs:626 |
| 进程执行 + 输出捕获 | ✅ 已在用（`kotlin build` 输出解析进 problems.rs） | SDK `start_run`（runtime.rs:323）+ runconfigs.rs 基建 |
| 输出面板 | ✅ output_write/output_reveal | runtime.rs:543/545 |
| 专用「结构化诊断」op | ❌ 无 | CLI 无 JSON 输出格式，SDK 无诊断转发专用通道——转发即解析文本 |

宿主 500ms 调用预算红线：CLI 进程调用是秒级，**绝不能放进 diagnostics provider 同步路径**——必须走保存/防抖触发 + 异步任务 + 缓存，编辑器 provider 只出 offline 即时结果。

## 3. CLI 实测证据（0.14.1，坏工程构造法）

构造坏 module.yaml（缺 product + 未知顶层键 + 坏 Maven 坐标 + 坏 `//path` + `$libs` 未知别名）渐进实测：

1. **缺 product**：`kotlin build` / `kotlin show checks` 均 fail-fast，只报 1 错（ProductNotDefined）即停。
2. **model 过关后**：`kotlin build` **聚合报错**——一次报出 3 错（`Unknown property badTopKey` / `Cannot find module file in //nonexistent-dir` / `Expected ThirdPartyCompilerPlugin but got scalar`），位置精确 `file:line:col`（**1-based**）。
3. **依赖阶段**（model 全过后）：报 `Version of dependency com.example:lib is not specified` + 任务级 `Task ':m1:resolveDependenciesJvm' failed`。
4. **输出格式**：人类可读 box 格式，`╭─ ERROR: <message>` / `│ → <path>:<line>:<col>` / 源码片段；**无 `--output-format` JSON 选项**（build/check/show 均无）。
5. **`kotlin show checks`**：仅 `tests`（builtin）一项——checks 体系是验收测试通道，**不是配置诊断通道**（排除该路线）。

结论：转发 = 解析 box 格式文本；诊断呈**阶段性**（model 阶段 → 依赖/任务阶段），前置错误会屏蔽后置阶段的诊断，编辑器内拿到的集合永远是「当前阶段」的——这是转发路线的固有语义，需在 UI 侧接受（官方 IDEA 插件用进程内模型拿到全集，我们在宿主侧做不到，属已知边界）。

## 4. 三分类

**A 类：CLI 转发可得**（model 阶段 + 依赖阶段实测覆盖）
代表：ProductNotDefined、UnknownProperty、UnknownPropertyInUserControlledType、UnresolvedModuleDeclaration/UnresolvedModuleDependency（`//path`）、Tree 的 Expected-value/TypeMismatch/UnknownEnumValue/MissingValue/引用语法类（ReferenceIsEmpty/ReferenceMissesClosingBrace 等）、依赖解析类（DependencyResolutionProblem、版本缺失）、MavenCoordinatesHave* 系列（待实测确认报错形态）。
特征：CLI 秒级输出（model 阶段）；依赖阶段需 build 前段（数秒~数十秒）。

**B 类：offline 文本规则可复刻**（官方判定本身是纯文本/schema 查询，且我们 schema_data 已有类型/值域/deprecated 标记）
代表：MavenCoordinatesHaveSpace/Slash/TrailingDot/TooFewParts/TooManyParts（纯文本校验）、MissingValue、TypeMismatch（schema 类型）、UnknownEnumValue（schema 值域）、DeprecatedProperty/DeprecatedEnumValue（schema 标记）、NoValueForRequiredProperty。
约束：每项上线前用 CLI 实测对齐文案与位置（红线），纳入 `--check` 同级幂等验收。
我们现有 4+2 项（missing-product/blank-value/product-platforms-missing/unknown-key + bad-dependency/invalid-product-type）属此类先头部队。

**C 类：宿主/索引依赖，编辑器内不可复刻**（~30 项）
- 版本矩阵/生态类：InvalidKotlinCompilerVersion、KotlinCompilerVersionTooLow、JdkVersionTooLow、KotlinVersionDoesNotSupportJvmTarget、Compose*/Ktor* 系列、ApplePlatform*ByKotlin
- 发布/凭据类：CredentialsFile*、Signing*、*ForMavenCentralPublication、Publishing*
- SwiftPM 类：LocalSwiftPackage*、TestOnlySwiftPMDependency、SwiftPMDependencyInNonApplePlatform
- Android 深检类：AndroidVersionShouldBeAtLeastMinSdk 等（部分可能随 CLI 依赖阶段报出，实施批次 2 时逐项实测归类）
处置：**不做编辑器实时诊断**；Show Problems 命令按需全量 build 时自然收获其中 CLI 可报的子集（A 类延伸），纯 C 类（CLI 也不报的）显式放弃并在 docs/module-yaml-schema.md 记录。

## 5. 拆批方案

### 批次 1（S/M）：model 阶段 CLI 转发 —— 第一批最小切片
- **范围**：box 解析器（`╭─ (ERROR|WARNING): msg` / `→ path:line:col` / 片段提取）+ 触发调度 + 三类映射落地。
- **实现要点**：复用 runconfigs.rs 进程基建；解析器放 problems.rs 同级新模块（建议 `src/cli_problems.rs`）；命令首选 `kotlin build --project-dir <root>`（model 错误即它报）——**备选** `kotlin show settings`（若实测同样聚合报 model 错且更快，用实测裁决）。触发：module.yaml/project.yaml 保存事件防抖（≥2s）+ 单飞缓存（同 hash 不重跑）；只解析指向本仓库文件的条目；`official_id` 映射表扩展（CLI 文案 → FrontendDiagnosticId/TreeDiagnosticId，映射不到的记 `cli-forward:unmapped` 原文案直显）。
- **验收（dogfood）**：badproj 三错（未知键/`//path`/类型错）在编辑器显示为诊断；修一处防抖重跑后错误消失；无 product 时 fail-fast 单错也正常显示；宿主日志 `[kc-diag]` 打点触发与耗时；500ms 预算无超时（进程异步化验证）。
- **工作量**：M。

### 批次 2（M）：依赖阶段转发
- **范围**：批次 1 解析器扩展任务级错误段（`Task '...' failed` 前的错误块）；DependencyResolutionProblem 与版本缺失类映射；Android 深检类逐项实测归类（A/C 之间挪位）。
- **触发**：仅显式 Show Problems 命令或保存后低频（build 前段数秒~数十秒，不做每次保存）。
- **验收**：badproj 坏坐标在编辑器显示； kt-fixture 正常工程零误报。
- **工作量**：M。

### 批次 3（M/L）：offline B 类补齐（与 CLI 对齐）
- **范围**：坐标格式系列、引用语法系列、Deprecated*、TypeMismatch/UnknownEnumValue（schema_data 驱动）；每项带「CLI 实测对照」用例（构造对应坏配置实跑比对文案/位置）。
- **验收**：逐项 CLI 对照记录入 docs；`cargo test` 用例含官方 ID 断言。
- **工作量**：L（项多但单项小，可再拆）。

### 批次 4（L，默认不做）：深阶段诊断
版本矩阵/发布/SwiftPM 类——全 build 分钟级，编辑器实时场景不实用；仅保留 Show Problems 全量路径自然覆盖 A 类延伸，纯 C 类放弃。除非用户明确要求，不排期。

### 依赖关系与顺序
批次 1 → 批次 2（同解析器）可连续实施；批次 3 独立于 1/2，可与任一批并行（不同文件区）；每批完成后 push 前跑 `--check` + 全量测试。

## 6. 风险与未验证项

1. CLI 版本升级可能改文案——映射表以「文案前缀 + official_id」双列，`--check` 式快照测试锁住。
2. `kotlin show settings` 是否比 build 更快报 model 错：**未实测**（批次 1 实施时裁决）。
3. MavenCoordinatesHave* 在 CLI 的实际报错形态（实测报的是「Version not specified」语义）——批次 3 实测时确认归 A 还是 B。
4. ID 名单的显示层污染风险——每批实施前字节级复核（§1 ⚠️）。
5. 位置语义：CLI 输出 1-based，SDK Diagnostic 0-based（与补全同口径）——解析器统一转换并加单测。

## 附录 A：官方 121 项 ID 全集

**FrontendDiagnosticId（68，含 2 deprecated 不实现）**：AliasExpandsToNothing, AliasInSinglePlatformModule, AliasIntersectsWithNaturalHierarchy, AliasIsEmpty, AliasUsesNonLeafPlatform, AliasUsesUndeclaredPlatform, AndroidApplicationIdMissing, AndroidSettingCannotBeNull, AndroidVersionShouldBeAtLeastMinSdk, AndroidVersionTooOld, ApplePlatformDeprecatedInKotlin, ApplePlatformNotSupportedByKotlin, ComposeMaterial3UnknownVersionMapping, ComposeHotReloadVersionMismatch, ComposeVersionWithoutCompose, CredentialsFileDoesNotExist, CredentialsFileDoesNotHaveKey, DependencyResolutionProblem, DependencyVersionIsOverridden, IncorrectSettingsSection, InvalidKotlinCompilerVersion, InvalidXmlForPlexusConfiguration, JavaIncrementalCompilationRequiresJava16, JdkDistributionRequiresLicense, JdkVersionTooLow, JvmReleaseTooLowForDependency, KeystoreFileDoesNotExist, KeystorePropertiesDoesNotContainKey, NotifyKlibsIoRequiresMultiplatform, KotlinCompilerVersionTooLow, KotlinIncrementalCompilationMayBehaveIncorrectly, KotlinVersionDoesNotSupportJvmTarget, KotlinVersionDoesNotSupportKtorOpenApi, KtorOpenApiWithDisabledKtor, KtorVersionDoesNotSupportOpenApi, LocalSwiftPackageInRemotePublication, LocalSwiftPackageOutsideProject, MandatoryFieldInPropertiesFileMustBePresent, MavenCentralPublishingEnabledButPublishingDisabled, ModuleDependencyDoesntHaveNeededPlatforms, ModuleDependencyLoopProblem, ModuleDependencySelfProblem, NoCatalogValue, ObsoleteLibProductType, ProductNotDefined, ProductPlatformsShouldNotBeEmpty, ProductTypeDoesNotSupportPlatform, ProductTypeHasNoDefaultPlatforms, PublishingSettingsMissingInDependencies, RequiredPropertiesMissingForMavenCentralPublication, SerializationVersionWithoutSerialization, SigningEnabledWithoutPropertiesFile, SigningIsRequiredForMavenCentralPublication, SourcesJarIsRequiredForMavenCentralPublication, SwiftPMDependencyInNonApplePlatform, TemplateApplicationLoop, TemplateNameWithoutPostfix, TestOnlySwiftPMDependency, UnknownPluginId, UnknownProperty, UnknownPropertyInUserControlledType, UnknownQualifiers, UnresolvedModuleDeclaration, UnresolvedModuleDependency, UnresolvedTemplate, UnsupportedLayout（deprecated：UselessSetting, VersionCannotBeEmpty）

**TreeDiagnosticId（53）**：AliasesAreNotSupported, BlankValueNotAllowed, CompoundKeysAreNotSupported, ConflictingProperties, ExpectedKeyValue, ExpectedSingleKeyValuePair, DeprecatedEnumValue, DeprecatedProperty, InvalidPath, InvalidPathBackslash, InvalidProjectRootRelativePath, MappingKeyIsMissing, MappingShouldHaveSingleKeyValue, MissingValue, MultipleQualifiersAreNotSupported, MultipleYAMLDocumentsAreNotSupported, NestedReferencesAreNotSupported, NonReferenceableElement, NoValueForRequiredProperty, PropertyIsNotSettable, ReferenceCannotBeUsedInStringInterpolation, ReferenceIsEmpty, ReferenceHasUnexpectedType, ReferenceMissesClosingBrace, ReferenceResolutionRootNotFound, ReferenceResolutionLoop, ReferenceSegmentIsEmpty, ReferenceSegmentIsNotMapping, ReferencesAreNotSupported, ReferencesAreNotSupportedInKeys, TagsAreNotSupported, TypeMismatch, TypeDoesNotSupportInterpolation, UnexpectedNull, UnexpectedValue, UnknownEnumValue, UnresolvedReference, ReferenceMemberAccessOnNullable, CoordinatesInGradleFormat, InvalidTaskActionType, BomIsNotSupported, LocalDependenciesAreNotSupported, MavenClassifiersAreNotSupported, MavenCoordinatesHaveLineBreak, MavenCoordinatesHavePartEndingWithDot, MavenCoordinatesHaveSlash, MavenCoordinatesHaveSpace, MavenCoordinatesHaveTooFewParts, MavenCoordinatesHaveTooManyParts, MavenCoordinatesShouldBuildValidPath, MissingTaskActionType, WrongDependencyFormat, SwiftPMDependencyIsNotSupported
