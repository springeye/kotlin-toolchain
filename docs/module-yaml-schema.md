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

## 更新流程（CLI 新版本发布时）

1. 更新参考仓库 `_ref_kotlin-toolchain/`（浅克隆即可）到目标版本。
2. 运行 `python scripts/extract_schema_data.py` 重新生成 `src/schema_data.rs`（幂等；`--check` 只校验不写盘）。
3. 独立验证生成文件：`rustc --edition 2021 --test src/schema_data.rs -o schema_data_test.exe && ./schema_data_test.exe`（测试完删除 exe，勿提交）。
4. Since（Stable/New）判定：参考仓库 git 历史可用时以键/类型首次引入版本为准（0.14.1 及之前 = Stable）；历史不可用（浅克隆）时以 `src/schema_keys.rs`/本文档 0.14.1 锚点交叉比对，新增键在 `scripts/extract_schema_data.py` 的 `NEW_KEYS` 集合中显式登记。
5. 同步 src/completion.rs 的 ALL_TOP_KEYS、nested_subkeys、PRODUCT_PLATFORMS、DEP_LIST_KEYS、DEP_PLATFORM_VARIANTS 及内置 catalog 别名表（与 schema_data.rs 抽取结果对照，键名以字节级核对为准——控制台/显示层存在词污染）。
6. 跑 cargo test，按 AGENTS.md 构建并在 dogfood 真机验证补全。

> 抽取口径：事实源为 `_ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt` 的 KDoc（@SchemaDoc）与类型声明；sealed 依赖联合（dependencies 元素）合并各子类字段并合成 Maven 坐标字段；`@HiddenFromCompletion`/`@DeprecatedSchema` 属性不入表。