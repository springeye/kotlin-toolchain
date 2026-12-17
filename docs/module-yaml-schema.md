# module.yaml Schema（维护手册）

本文件是插件补全/跳转用键表的单一事实来源。数据依据：CLI 0.14.1 发行版 schema-jvm.jar 内 DeclarationOfModule 声明模型（属性含 documentation/default/deprecated 元数据），并与 dsm_mobile 实际工程（字节级核对过键名）交叉验证。CLI 升级时按文末"更新流程"更新本文，再同步 src/completion.rs 的硬编码表。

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
- \.* / \.* — 内置 catalog（版本由 settings 推导）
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
- **deprecated 枚举值（D2-2/D2-3）**：`layout: amper` 已废弃（→default/maven-like）；`product.type: lib` 已废弃（→kmp/lib）。判定权属 CLI：值保持合法（诊断不报错），补全侧降级为"弃用提示 detail + 排到列表末尾"，对应官方删除线语义。
- **补全过滤链（D3-1）**：已实现两级——①按模块 `product.platforms` 过滤 settings 二级平台专属键（android 需 android 平台、native 需 ios；platforms 未知则不过滤）；②排除已写键（`written_keys_under`，变体形态归一后比对）。入口 `module_yaml_completions_with_context`（lib.rs 侧接线传 doc_text=光标前行 + platforms）。
- **修饰/test- 变体解析（D3-3）**：`normalize_schema_path`——段尾 `@<platform>` 剥离、首段 `test-`/`test_` 前缀解析到基键（官方 test- 变体是基键的修饰，schema 只建模基键）。
- **detail 文档（D3-4）**：非空 schema doc 填充补全 detail（与 hover 同源）。
- **name 隐式键（D2-5/U6）**：`schema_keys::all_top_keys` 已删除人为补入的 `name`。

## 更新流程（CLI 新版本发布时）

1. 更新参考仓库 `_ref_kotlin-toolchain/`（浅克隆即可）到目标版本。
2. 运行 `python scripts/extract_schema_data.py` 重新生成 `src/schema_data.rs`（幂等；`--check` 只校验不写盘）。
3. 独立验证生成文件：`rustc --edition 2021 --test src/schema_data.rs -o schema_data_test.exe && ./schema_data_test.exe`（测试完删除 exe，勿提交）。
4. Since（Stable/New）判定：参考仓库 git 历史可用时以键/类型首次引入版本为准（0.14.1 及之前 = Stable）；历史不可用（浅克隆）时以 `src/schema_keys.rs`/本文档 0.14.1 锚点交叉比对，新增键在 `scripts/extract_schema_data.py` 的 `NEW_KEYS` 集合中显式登记。
5. 同步 src/completion.rs 的 ALL_TOP_KEYS、nested_subkeys、PRODUCT_PLATFORMS、DEP_LIST_KEYS、DEP_PLATFORM_VARIANTS 及内置 catalog 别名表（与 schema_data.rs 抽取结果对照，键名以字节级核对为准——控制台/显示层存在词污染）。内建目录别名（`$compose.*` 等）由生成器从参考仓库 `sources/frontend/schema/testResources/catalogs/built-in-catalogue.yaml` 抽取为 schema_data.rs 的 BUILTIN_CATALOG_ALIASES；注意：当前提交版 schema_data.rs 含手工维护条目（bom/exported/scope/catalogKey 等），重生成前须先 diff 合并，不可整文件覆盖。
6. 跑 cargo test，按 AGENTS.md 构建并在 dogfood 真机验证补全。

> 抽取口径：事实源为 `_ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt` 的 KDoc（@SchemaDoc）与类型声明；sealed 依赖联合（dependencies 元素）合并各子类字段并合成 Maven 坐标字段；`@HiddenFromCompletion`/`@DeprecatedSchema` 属性不入表。