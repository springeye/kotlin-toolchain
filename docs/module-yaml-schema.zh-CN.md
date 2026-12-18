# module.yaml Schema（维护手册）

本文件是插件补全/跳转用键表的单一事实来源。数据依据：CLI 发行版 schema-jvm.jar 内 DeclarationOfModule 声明模型（属性含 documentation/default/deprecated 元数据），从上游 frontend-api 源码提取；参考仓库当前锚定 **v0.15.0** tag（此前基线为 0.14.1，2026-12-18 重提取跟随上游移除 `settings.ktor.openApi.*`、新增 hidden 键 `module.tasks`）。并与 dsm_mobile 实际工程（字节级核对过键名）交叉验证。CLI 升级时按文末"更新流程"更新本文，再同步 src/completion.rs 的硬编码表。

注意：本仓库会话中曾出现显示层词污染（dependencies/test-dependencies/settings 等假词），本文与代码中的键名一律以字节级核对结果为准。

## 顶层键

| 键 | 类型 | 说明 |
| --- | --- | --- |
| product | 映射或字符串 | 必填。映射形式：type + platforms（例：type: kmp/lib，platforms: [android, iosArm64, iosSimulatorArm64]）；字符串形式：jvm/app、jvm/lib、android/app、android/lib、ios/app、ios/lib 等 |
| apply | string 列表 | 引用模板：//<相对路径>.module-template.yaml（// 开头 = 工程根相对）。模板不能定义 product/apply；合并时 module.yaml 最后生效（标量覆盖、列表与映射追加） |
| dependencies | 依赖列表 | 见下节 |
| test-dependencies | 依赖列表 | 同 dependencies，作用于 test 源集 |
| settings | 映射 | 平台/工具链设置，见下节 |
| repositories | 列表 | Maven 仓库声明 |
| tasks | 映射 | 本地插件注册的任务 |

## dependencies 条目语法

- group:artifact:version — Maven 坐标
- //other-module — 工程内模块依赖（相对工程根）
- \.<alias> — 版本 catalog 别名（工程根或 gradle/ 下的 libs.versions.toml，标准 Gradle 格式）
- `$compose.*` / `$kotlin.*` / `$ktor.*` / `$springBoot.*` — 内置目录别名（版本由 settings 推导）。诊断按 CLI 方式解析（2026-12-18 对 0.15.0 CLI 实测验证）：别名须存在于 CLI 内建 catalog 且其功能门控已启用（`settings.compose`、`settings.ktor`、嵌套 `settings.kotlin.dataframe`/`kotlin.serialization`/`kotlin.rpc`、`settings.springBoot`）；未知 `$名字` 与别名上的 `@<平台>` 后缀 CLI 会拒绝，诊断同样警告。别名清单事实源见 `src/catalog_data.rs`（更新流程见下）。
- bom: group:artifact:version — BOM 导入
- 后缀修饰：: exported（透传给依赖方）、: compile-only、: runtime-only
- 平台变体：键名带 @<platform>（如 dependencies@android）

## settings 子键（实测于 dsm_mobile）

- jvm: mainClass（默认 src 内 main()）、jdk.version
- kotlin: version、languageVersion、compilerPlugins（列表，元素含 id/dependency）
- android: applicationId、namespace、minSdk、targetSdk、compileSdk、versionCode、versionName、signing
- compose: enabled；compose.resources: packageName、exposedAccessors
- 其余（java、publishing、ksp、serialization 等）随官方模型按需补充

## 补全对齐（P10-B，2026-12-17）

- **project.yaml mavenPlugins（D2-1/D3-2）**：顶层 3 键 modules/plugins/mavenPlugins；mavenPlugins 官方 `@HiddenFromCompletion`——是合法键（诊断不报 unknown-key），但补全两层（module+project）永不建议。
- **HiddenFromCompletion / 废弃键入表建模（2026-12-17 漂移对齐轮；2026-12-18 随 0.15.0 重校验）**：生成器不再跳过 `@HiddenFromCompletion` 与 prop 级 `@DeprecatedSchema`/`@Deprecated`——键照常入表并带 `hidden: true`（Def/Entry 新字段）。合法键（诊断不报 unknown-key），补全侧统一过滤：`all_top_keys`（schema_keys.rs）与 `schema_subkeys`（completion.rs）排除 hidden，按名硬编码排除已退役。hidden 共 9 处（0.15.0 基线）：module/project 层 mavenPlugins（module 层经生成器 `HIDDEN_OVERRIDES` 显式登记——schema 源仅 project 层带注解）、settings internal、module tasks（0.15.0 新增，"Experimental and will be replaced"）、废弃键 kotlin.languageFeatures / android.maxSdk / publishing.name。0.14.1 时代的 ktor openApi debug/logDir 两键已随上游 0.15.0 移除整个 `settings.ktor.openApi` 节而不复存在。开放点：`@DeprecatedSchema(isError=false)` 键（serialization.format、publishing.name）官方插件语义疑为删除线降级展示而非排除，当前从简排除，待官方插件实测后细分。
- **注解收集器修复（同轮）**：旧实现遇首个单行 @ 注解即截断，漏采其上方堆叠注解——后果：147 个键的 @SchemaDoc 文档丢失、`@KnownStringValues` 值表丢失（LicenseInfo.name/url、serialization.format 等）、`@HiddenFromCompletion` 漏判。修复后注解块完整上采（堆叠注解 + 多行参数）。
- **生成器回灌纪律**：提交版 schema_data.rs 曾被手工润色（多行格式、allow 头、手补 project mavenPlugins）未回灌生成器，导致 `--check` MISMATCH。本轮全部回灌后 `--check` 恢复幂等；今后提交前必须 `python scripts/extract_schema_data.py --check` 通过。
- **deprecated 枚举值（D2-2/D2-3）**：`layout: amper` 已废弃（→default/maven-like）；`product.type: lib` 已废弃（→kmp/lib）。判定权属 CLI：值保持合法（诊断不报错），补全侧降级为"弃用提示 detail + 排到列表末尾"，对应官方删除线语义。
- **补全过滤链（D3-1）**：已实现两级——①按模块 `product.platforms` 过滤 settings 二级平台专属键（android 需 android 平台、native 需 ios；platforms 未知则不过滤）；②排除已写键（`written_keys_under`，变体形态归一后比对）。入口 `module_yaml_completions_with_context`（lib.rs 侧接线传 doc_text=光标前行 + platforms）。
- **修饰/test- 变体解析（D3-3）**：`normalize_schema_path`——段尾 `@<platform>` 剥离、首段 `test-`/`test_` 前缀解析到基键（官方 test- 变体是基键的修饰，schema 只建模基键）。
- **detail 文档（D3-4）**：非空 schema doc 填充补全 detail（与 hover 同源）。
- **name 隐式键（D2-5/U6）**：`schema_keys::all_top_keys` 已删除人为补入的 `name`。

## 更新流程（CLI 新版本发布时）

1. 更新参考仓库 `_ref_kotlin-toolchain/`（浅克隆即可）到目标版本。Windows 上先设 `core.longpaths true`：上游 `sources/test-integration/` 存在超出 MAX_PATH 限制的深路径，直接 checkout 会报 "Filename too long" 并留下大量 staged deletions 假状态（本仓 checkout 曾因此累积 5295 个）。
   更新 checkout 后必须同步把 `.github/workflows/ci.yml` 里 "Checkout upstream schema sources" 步骤的 `ref:` pin 改成同一 commit——pin 过期会让 CI 幂等检查（"Schema pipeline idempotency"）直接 MISMATCH 失败；生成器 `--check` 会前置校验 checkout/pin 一致，脱节时本地即报错，不再等 CI。
2. 运行 `python scripts/extract_schema_data.py` 重新生成 `src/schema_data.rs`（幂等；`--check` 只校验不写盘）。
3. 独立验证生成文件：`rustc --edition 2021 --test src/schema_data.rs -o schema_data_test.exe && ./schema_data_test.exe`（测试完删除 exe，勿提交）。生成器管线内嵌 rustfmt 归一（`rustfmt_normalize`）：写盘的 `schema_data.rs`/`catalog_data.rs` 即为 rustfmt 干净形态，`--check` 同时守护 fmt 一致性（CI 对两个生成文件强制 `rustfmt --check`）。
4. Since（Stable/New）与 hidden 判定：参考仓库 git 历史可用时以键/类型首次引入版本为准（0.14.1 及之前 = Stable）；历史不可用（浅克隆）时以 `src/schema_keys.rs`/本文档 0.14.1 锚点交叉比对，新增键在 `scripts/extract_schema_data.py` 的 `NEW_KEYS` 集合中显式登记；官方 `@HiddenFromCompletion` 注解自动产 hidden 标记，注解之外的补全隐藏判定（module 层 mavenPlugins，D3-2）登记在 `HIDDEN_OVERRIDES`。
5. 同步 src/completion.rs 的 ALL_TOP_KEYS、nested_subkeys、PRODUCT_PLATFORMS、DEP_LIST_KEYS、DEP_PLATFORM_VARIANTS（键名以字节级核对为准——控制台/显示层存在词污染）。内建目录别名的事实源是 catalog.kt `BuiltInCatalog`（`sources/frontend/schema/src/org/jetbrains/amper/frontend/catalogs/catalog.kt`；yaml 只是测试夹具），由生成器抽取为 src/catalog_data.rs（含按 settings feature 门控与 compose 版本门控），随生成管线升级；schema_data.rs 不再含别名表。
6. 跑 cargo test，按 AGENTS.md 构建并在 dogfood 真机验证补全。

> 抽取口径：事实源为 `_ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt` 的 KDoc（@SchemaDoc）与类型声明；sealed 依赖联合（dependencies 元素）合并各子类字段并合成 Maven 坐标字段；`@HiddenFromCompletion`/`@DeprecatedSchema` 属性不入表。

## docs 键面交叉校验（2026-12-17）

工具：`scripts/check_docs_coverage.py`（生成器新增只读 `--dump-paths` 导出两树全部可达键路径）。口径：官方文档标题级键路径（`##`/`###`/`####` 反引号内容；组合标题拆多键；`test-`/`@<platform>` 按 `normalize_schema_path` 同口径归一）↔ schema 可达路径。已知口径限制：文档在小节表格内详述的叶子键（如 product.type、repositories.url）不计入文档覆盖面。

结论（module.md 40 键面 vs schema 218 路径；project.md 2 vs 4）：

- **① 文档有而 schema 不可达：0 条**——标题粒度键面无抽取遗漏，无需改 schema 数据。
- **② schema 有而文档标题未覆盖**：visible 171 条属预期（叶子键写在表格非标题）；hidden 8 条属预期（2026-12-18 随 0.15.0 重校验；hidden 键官方不进文档：kotlin.languageFeatures、kotlin.serialization.format、android.maxSdk、publishing.name、module.tasks、settings.internal 及其子键；0.14.1 时代的 ktor.openApi.debug/logDir 已随上游 0.15.0 移除）。
- **③ 文档有但 schema hidden：1 条**——module 层 mavenPlugins（文档标注 prototype、仅指向 project.yaml，印证 HIDDEN_OVERRIDES/D3-2 判定）。
- **④ 空 doc 回填候选：1 条**——module.pluginInfo（Since::New，文档有完整属性表而 schema doc 为空，属增强非缺陷）；其余 12 条空 doc 键文档亦无标题覆盖（dependencies.bom/swiftPackage/localSwiftPackage、settings.jvm.release 等）。

**④ 已回填（2026-12-17 用户裁定）**：pluginInfo 子树整体自 .kt 主源补齐——根因是 `PluginDeclarationSchema`（源在 `frontend/plugins/`，schema/ 目录之外）被生成器当标量叶子（`Kind::Str, child: None`，doc 空）。生成器改动：纳入该文件解析、类级 `@SchemaDoc` 回填（prop 无自身 doc 且挂接 schema 类时取类文档）、`@SchemaDoc` 参数提取改字符串感知括号平衡（修 34 条 doc 在文案内首个 `)` 截断，如 `(Only for [native targets]...)`）、NEW_KEYS 登记 pluginInfo 三子键。生成后 pluginInfo = `Kind::Object` + 类 doc "Current plugin manifest information" + 子键 id/description/settingsClass（description 因 @DeprecatedSchema 隐藏=true）。测试 `plugininfo_subtree_enriched` 锁定契约；wasm 已同步。

**产品类型门控已建模（2026-12-17 用户裁定）**：官方 `@ProductTypeSpecific` 注解（`annotations.kt`，vararg OR 列表；官方生成器转 `specificToProducts` 集合）已入生成管线。全仓 9 个使用点全部覆盖：pluginInfo→jvm/amper-plugin、settings.jvm.mainClass→jvm/app、settings.native→macos/linux/windows/app（OR）、settings.android 六键（applicationId/signing/versionCode/versionName/resourcePackaging/abiFilters）→android/app。实现：生成器解析 `productType.kt` 枚举名→value 字符串映射（≥13 项断言防漂移）、Def/Entry 新增 `ptypes` 字段、`--dump-paths` 增 `product_types`；completion 侧 `entry_allowed_by_product_type` 过滤（unknown type = None 不过滤，与平台过滤同原则），`product_type_of` 从 module.yaml 提取 type（inline 映射/块式/标量 shorthand 三形态与 `module_platforms_of` 同构）。键合法语义不变（诊断不报 unknown-key），仅补全建议侧对齐官方。测试：`product_type_specific_contract`（schema 契约）+ `product_type_gates_plugininfo_and_specific_keys`（补全行为，含 typed 分支门控）+ `product_type_extracts_inline_block_and_shorthand`（解析）。