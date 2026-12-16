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

1. 权威字段表 = 发行版 schema-jvm.jar 内 org.jetbrains.amper.frontend.types.generated.DeclarationOfModule；可用临时 Toolchain 工程 + URLClassLoader 反射打印其 SchemaObjectDeclaration.properties（name/type/documentation/default/deprecated）对照。
2. 同步本表与 src/completion.rs 的 ALL_TOP_KEYS、nested_subkeys、PRODUCT_PLATFORMS、DEP_LIST_KEYS、DEP_PLATFORM_VARIANTS 及内置 catalog 别名表。
3. 跑 cargo test，按 AGENTS.md 构建并在 dogfood 真机验证补全。