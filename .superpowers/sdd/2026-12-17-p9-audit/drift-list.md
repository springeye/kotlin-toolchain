# P9 全量漂移对照审计：drift-list.md

- 审计日期 2026-12-17。真源：`ground-truth-cli.md`（CLI 0.15.0 + frontend 源码）、`ground-truth-editor.md`（JetBrains 插件 263.9005.22 解包）。
- 我方仓库逐文件实读：lib.rs / completion.rs / diagnostics_check.rs / schema_data.rs / schema_keys.rs / runconfigs.rs / showcmd.rs / views_tree.rs / quickfix.rs / kotlinnav.rs / hover.rs / inlays.rs / cache.rs / rename.rs / cli.rs / plugin.toml。
- 每条：【级别】【我方现状（文件:行）】【官方真源】【建议方向】。

## ① 命令面（plugin.toml + lib.rs vs 官方 17 命令）

### D1-1【Major】缺 publish 命令（含 testflight / mavenCentral 流）
- 我方现状：plugin.toml 命令面仅 show-problems/sync/run-kotlin/test-kotlin/kt-clean/kt-check/kt-package/kt-convert/kt-jaeger/kt-init/kt-show-*；无 publish 入口（lib.rs:765-780 run_command 分发臂无 publish）。kt-package（plugin.toml，batch_command lib.rs:774）不带 `-f/--format`。
- 官方真源：ground-truth-cli.md「publish `<repository-id>`」：mavenCentral/mavenGoogle/testflight、ASC 三环境变量、`--transitive`。
- 建议：补 kt-publish 命令（repository-id 作 arg），ASC 凭据不进插件、留给环境变量/交互。

### D1-2【Minor】clean/check/package/do/build 命令零参数透传
- 我方现状：lib.rs:772-775 `batch_command(ctx, id, &["clean"/"check"/"package"/"tool convert-project"])`，无 `-m`/`-p`/`-v`/`--format`/`--skip`/`--shared/--all/--old/--dry-run`。
- 官方真源：ground-truth-cli.md clean/check/package 节（完整选项表）；do 依赖 `show commands`。
- 建议：至少 clean 补 `--old --dry-run`（唯一官方 dry 语义，风险最低收益高）；其余按需透传。

### D1-3【Minor】kt-init 固定参数不透传官方脚手架选项
- 我方现状：cli.rs:31-41 恒拼 `init --from-template <t> --target-dir <dir> --no-git --no-ai`；无 `--project-id`/`--target-platform`/`--agent`。
- 官方真源：ground-truth-cli.md init/new 节（非交互模式必须给 --agent 或 --no-ai——我方恒给 --no-ai 合法，但 Compose MPP 参数化流程 `--target-platform` 完全不可达；`new` 新目录形态也没有）。
- 建议：arg 为空时透传用户自选参数，或加 `kt-new`。

### D1-4【已对齐，标注】run 配置统一模块选择器
- 我方现状：runconfigs.rs:222-228 注释与实现（kmp/lib 也产纯 run，可运行性交 CLI 判定）；lib.rs:1806-1810 app 模块 run-kotlin 命中。
- 官方真源：ground-truth-cli.md「run 的真实接受规则」（RunCommand.kt:450-540）。
- 结论：P8 已修，无漂移。残余差异：run 配置 args 只有 `run -m <mod>`（runconfigs.rs），官方 run 的 `-p/-d/--jvm-args/--variant/--compose-hot-reload` 等不透传（hot-reload 配置是唯一例外）——记为 Minor。

## ② 配置文件覆盖（schema_data.rs 键表 vs 官方模型）

### D2-1【Critical】project.yaml 缺 `mavenPlugins` 键 → 用户写该键会被报 unknown-key
- 我方现状：schema_data.rs:502-507 `N_Project` 仅 modules/plugins 两键；diagnostics_check.rs:126-128 用该表报 unknown-key（Warning）。
- 官方真源：ground-truth-cli.md「project.yaml 键模型」：顶层 3 键 modules/plugins/`maven-plugins`（project.kt:12-34）；maven-plugins 虽 HiddenFromCompletion，但**是合法键，不许报 unknown**。
- 建议：N_Project 补 mavenPlugins 条目（诊断必补；补全侧按 HiddenFromCompletion 排除，见 D3-2）。

### D2-2【Major】`layout` 枚举仍含已废弃值 `amper`
- 我方现状：schema_data.rs:494 `Enum(["default","maven-like","amper"])`，补全会建议 amper。
- 官方真源：ground-truth-cli.md module 顶层键模型：layout=`default`/`maven-like`，「amper 已废」。
- 建议：枚举去 amper，或保留但按官方 deprecated 处理（补全 strikeout + 诊断弃用提示）。

### D2-3【Minor】`product.type` 含 deprecated 别名 `lib` 无任何标记
- 我方现状：schema_data.rs:481 枚举 13 值含 `lib`；补全/诊断均无 deprecated 语义。
- 官方真源：ground-truth-cli.md productType.kt:29-137：`lib` deprecated→kmp/lib；官方补全对 deprecated 属性 strikeout 展示（ground-truth-editor.md §2）。
- 建议：标记 deprecated，补全降权/删除线，建议改写 kmp/lib。

### D2-4【Minor】module.yaml 键集与官方模型清单一致（核对通过）
- 我方现状：schema_data.rs:486-500 N_Module = dependencies/settings/apply/repositories/plugins/mavenPlugins/layout/product/description/aliases/pluginInfo —— 与 ground-truth-cli.md「Module 直属+Base+FragmentBase」清单逐键吻合；settings 子树（compose/jvm/kotlin/android/java/junit/ktor/lombok/publishing/native/springBoot）与 `show settings` 实测键面一致。
- 结论：无缺键漂移。唯一残留差异：schema_data.rs:492/493 plugins/mavenPlugins 标为 `Kind::Str`，官方是映射（可配 `{id:{enabled}}`），影响嵌套补全与文档——Minor 级类型不准。

### D2-5【Minor】补全顶层多了隐式键 `name`
- 我方现状：schema_keys.rs:26-28 `all_top_keys()` 人为补入 `name`（"schema 数据未收录，在此补入"）。
- 官方真源：ground-truth-cli.md Module/Project 键模型均无 `name`。
- 建议：删除（自创键，会引导用户写出非法键——诊断侧不认 name 会随即报 unknown-key，自相矛盾）。

## ③ 补全行为（completion.rs vs 官方过滤链）

### D3-1【Major】无官方四级过滤链：不按 product type / 平台修饰 / user-settable 过滤
- 我方现状：completion.rs:75-93 `schema_subkeys` 仅按 Since（CLI 版本探测）过滤，全部键无差别给出；android.* 在纯 jvm 模块照常建议。
- 官方真源：ground-truth-editor.md §2：`isPropertyApplicableForProduct` / `isPropertyCompatibleWithModifier` / `isHiddenFromCompletion` / `isUserSettable` 四级链 + 排除已写属性 + `getContextModifiers`。
- 建议：键表内补 product-applicable / modifier 标注（升级 docs/module-yaml-schema.md 同步流程），至少实现「按模块 platforms 过滤平台专属键」与「排除已写键」。

### D3-2【Major】`mavenPlugins` 官方 HiddenFromCompletion，我方反而在补全中展示
- 我方现状：completion.rs:247-260 Since::New 键（含 mavenPlugins、pluginInfo）在 CLI≥0.15 时追加进补全并带 "0.15+" 标记（测试 completion.rs:793-812 锁定该行为）。
- 官方真源：ground-truth-cli.md（maven-plugins `@HiddenFromCompletion`）+ ground-truth-editor.md §2 过滤链第三级。
- 建议：补全排除 mavenPlugins（module 与 project 两层）；pluginInfo 官方未标 Hidden，可保留。

### D3-3【Minor】无平台修饰变体 / test- 前缀变体补全
- 我方现状：key_path_at（completion.rs:37）不解析 `settings@android` / `dependencies@test` 修饰语法。
- 官方真源：ground-truth-editor.md §2（modifier 派生变体、`test-` 前缀由 modifier 派生）+ typedHandler×3。
- 建议：作为键表升级项排入 docs/module-yaml-schema.md。

### D3-4【Minor】补全无内嵌文档、无 shorthand 反向展开、无 AutoCompletionPolicy 区分
- 我方现状：item()（completion.rs:28）detail 恒 None；无 fillShorthandValues 等价物。
- 官方真源：ground-truth-editor.md §2（弹窗模型文档、fillShorthandValues、NEVER_AUTOCOMPLETE/SETTINGS_DEPENDENT）。
- 建议：detail 复用 hover.rs:76 hover_markdown 的 doc 字段即可低成本补齐。

## ④ 诊断（diagnostics_check.rs vs 官方 BuildProblem 模型）

### D4-1【Critical】官方 56 项 FrontendDiagnosticId 语义检查我方基本全缺，现有 4 项检查全为自创
- 我方现状：diagnostics_check.rs:95-172 全部规则 = unknown-key / missing-product / invalid-product-type / bad-dependency（自创平面比对）；lib.rs:513-537 invalid-yaml；另有 `show problems`（lib.rs:104-118）转 `kotlin build` 兜底。56 项（AndroidVersionShouldBeAtLeastMinSdk、SigningEnabledWithoutPropertiesFile、TemplateApplicationLoop、ModuleDependencyLoopProblem 等）一项都未实现。
- 官方真源：ground-truth-editor.md §3（FrontendDiagnosticId.kt 56 项 enum，IDE 与 CLI 同源、插件零自创检查）。
- 建议：自创 4 项保留为「离线兜底」但明示非官方；语义检查走 CLI 转发路线扩面（build/show modules 输出已带 WEAK WARNING 诊断，见 ground-truth-cli.md show modules 实测），不要逐项手抄 56 项。

### D4-2【Major】severity 仅两档，官方三档（含 WEAK_WARNING）
- 我方现状：全库 Severity 只有 Error/Warning（diagnostics_check.rs:116/127/161）。
- 官方真源：ground-truth-editor.md 差异线索 4：官方 ERROR/WARNING/WEAK_WARNING（ProblemHighlightType 三档）。CLI 实测已现 WEAK WARNING（modules 排序建议，ground-truth-cli.md）。
- 建议：转发 CLI 输出时按原文档位映射，不自降档位。

### D4-3【Major】定位粒度整行，官方键值级 SourceRange
- 我方现状：diagnostics_check.rs:26-36 `line_diagnostic` 覆盖整行；missing-product 用 Range::default()（:166-171）。
- 官方真源：ground-truth-editor.md 差异线索 5（BuildProblemSource→SourceRange→PSI，键值级）。
- 建议：至少把 invalid-product-type 的 range 收窄到 value 列范围；missing-product 指到文件尾或首个可用行。

### D4-4【Major】缺失必填 / 空值检查缺（官方 MissingProperties / BlankValueNotAllowed）
- 我方现状：仅 missing-product 一项（diagnostics_check.rs:165-172），且 product 存在但空映射、`type:` 空值不报。
- 官方真源：ground-truth-editor.md 差异线索 2（@NotBlank 注解驱动）。
- 建议：随 D4-1 的 CLI 转发路线覆盖；离线兜底可加「product: 空值」「type: 空值」两项。

### D4-5【Major】kmp/lib 无默认平台必须显式 platforms——我方无任何检查或提示
- 我方现状：schema_data.rs:482 platforms 为普通 List(Str)；runconfigs.rs:230 仅查 `platforms` 有无 jvm，无「kmp/lib 缺 platforms」提示。
- 官方真源：ground-truth-cli.md：kmp/lib 缺省无默认平台（ProductType.defaultPlatforms），对应官方诊断 ProductPlatformsShouldNotBeEmpty / ProductTypeHasNoDefaultPlatforms。
- 建议：diagnostics 加离线项（product.type=kmp/lib 且无 platforms → Warning）。

### D4-6【Minor】unknown-key 平面键表 vs 官方模型级细分
- 我方现状：diagnostics_check.rs:126-128 平面比对 top_keys。
- 官方真源：ground-truth-editor.md 差异线索 1：官方细分 UnknownProperty / UnknownPropertyInUserControlledType / UnknownQualifiers（模型级，沿路径解引用）。
- 建议：长期随 schema 模型级校验演进；短期可先做嵌套层（settings.* 二级键）的 unknown-key，当前只查顶层。

### D4-7【Minor】bad-dependency 自创格式检查非官方语义
- 我方现状：diagnostics_check.rs:56-77 自创 Maven 坐标正则（`≥3 段` + 字符白名单）。
- 官方真源：官方依赖诊断是 DependencyResolutionProblem（解析后）+ AmperDependencyAnnotator，无语法白名单检查；官方还接受 shorthand（`kotlin-stdlib` 仅 artifact 等形式，ground-truth-editor.md §2 GAV/shorthand）——我方检查会把合法 shorthand 误报。
- 建议：至少放行 shorthand 形态（1-2 段），或整项降为 hint。

## ⑤ run 配置（已对齐项）

- runconfigs.rs:222-233：统一选择器 / kmp/lib 纯 run / compose hot reload `-p jvm`——与 CLI 终裁一致（P8 裁定落地），无漂移。
- D5-1【Minor】run/test 配置不含 CLI 其余选项（`--jvm-args`/`-v release`/`-d device-id`）；官方 runConfigurationProducer 12+ 按语言细分（JavaMain/KotlinTest/Android/Ios…），我方单一泛型配置。按 plugin.toml 能力边界可接受，列此备查。

## ⑥ 编辑器体验（vs 官方注册面）

### D6-1【Major】quickfix 面差距：我方 3 项 vs 官方「每诊断配对修复 + 10 intentions」
- 我方现状：quickfix.rs:238-305 仅 unknown-key 改名建议 / insert product / GAV→catalog 替换。
- 官方真源：ground-truth-editor.md §1.4：5 个 quickFixContributor（按 BuildProblem 分发）+ unresolvedReference addDependency + 10 个 intentionAction（MoveToTemplate/InlineTemplate/ExpandShorthand/CollapseToShorthand/ConvertCatalogDependency…）。
- 建议：优先补与我方现有诊断配对的 fix（invalid-product-type→改写合法值、bad-dependency→catalog 匹配）；intention 类按需逐个补。

### D6-2【Minor】hover 覆盖面窄
- 我方现状：hover.rs:104-113 仅 schema 键 KDoc（键级）；官方另有 documentationTargets/lookupElement 内嵌文档/枚举值文档。已含 enum Allowed values（hover.rs:153-161），基础可用。
- 建议：值级（enum 成员、catalog 引用）hover 后补。

### D6-3【Minor】导航/rename 局部对齐
- 我方现状：catalog/模块定义（lib.rs:310-330）、$catalog rename（rename.rs，lib.rs:2023 测试）、search 三来源；官方另有 goto module.yaml 文件引用、referencesSearch（catalog/enum usages）、rename vetoer、task name rename。
- 建议：`module:` 引用 → module.yaml 的 goto 已接近官方 GotoModuleFile；referencesSearch 缺失是主要差距。

### D6-4【Minor】inlay 面差距
- 我方现状：inlays.rs:223/260（$catalog GAV + product 平台展开）；官方另 PluginSettingsCodeVision、Ktor/SpringBoot inlay。
- 建议：保持现状，按用户反馈增补。

## ⑦ 其他（views_tree / 缓存 / show 输出解析）

### D7-1【Minor】showcmd 输出解析按 0.14.1 格式写死，0.15 未回归实测
- 我方现状：showcmd.rs:82「对 0.14.1 实测格式稳健」；box 表（:85）、`task ->`（:112）、`╰───`/`│ -` 5 列缩进（:133-160）均为版本敏感解析。
- 官方真源：ground-truth-cli.md 全篇为 0.15.0 实测（show modules 输出前置 WEAK WARNING/WARNING 诊断行——非表行，parse_box_table 会跳过但 modules 视图将丢失官方诊断提示）。
- 建议：对 0.15.0 输出做一次实测回归；考虑把前置诊断行渲染为视图警示节点。

### D7-2【Minor】缓存失效语义与官方 sync 模型不同源
- 我方现状：cache.rs:6-22 事件失效 + 指纹兜底，承认「离线新增来源要等下次 invalidate」的已接受局限。
- 官方真源：ground-truth-editor.md §1.1 `syncContributor`/`afterSyncActivity`/`autoSyncFileProvider`（AmperProjectManager 全量 context 重建）。
- 建议：属能力边界内可接受；不视为行为冲突，仅记录差异。

## 我方独有（官方没有，供用户裁定去留）

| # | 功能 | 位置 | 备注 |
|---|------|------|------|
| U1 | `kotlin-structure` 工具窗口树 | views_tree.rs:3、plugin.toml views | 官方 plugin.xml **无任何 toolWindow 注册**（ground-truth-editor.md §1.8） |
| U2 | `kotlin-show` show 家族视图 | showcmd.rs:18、plugin.toml | 同上；且官方构建输出走 Run/Build 通用视图 |
| U3 | Kotlin 源码自研语法诊断（未闭合块注释/顶层重复声明） | kotlinnav.rs:223 check_kotlin、lib.rs:499-502 | 官方不自创语法检查（交 Kotlin 语言支持）；属自研兜底 |
| U4 | Kotlin semantic tokens / indexer / search category / file icons / status item+sync 命令 | plugin.toml 各 contribute | 官方对应面为 iconProvider/editorTabTitle 等不同实现；不冲突 |
| U5 | 测试输出解析（testparse/testing） | testing.rs/testparse.rs | 官方 runConfigurationProducer/TestFramework 体系不同源；独立增值 |
| U6 | `name` 隐式顶层键（见 D2-5） | schema_keys.rs:26-28 | 建议直接删除，不算增值 |

## 统计

- Critical：2（D2-1、D4-1）
- Major：9（D1-1、D2-2、D3-1、D3-2、D4-2、D4-3、D4-4、D4-5、D6-1；D2-2 可视裁定降 Minor）
- Minor：15（D1-2、D1-3、D5-1、D2-3、D2-4、D2-5、D3-3、D3-4、D4-6、D4-7、D6-2、D6-3、D6-4、D7-1、D7-2）
- 已对齐：run 配置统一选择器（D1-4）、module.yaml 键集（D2-4）
- 我方独有：6（U1–U6，其中 U6 建议删除）
