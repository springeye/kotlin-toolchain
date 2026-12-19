# Kotlin Toolchain for OpenIDEA — 功能总览

[OpenIDEA](https://github.com/l0ng-ai/openidea) 插件：复刻 JetBrains 官方 **Kotlin Toolchain** 插件对声明式构建工程（`project.yaml` / `module.yaml` / `libs.versions.toml`）的编辑体验。CLI 薄壳包装：编译、测试与构建诊断来自 Kotlin Toolchain CLI（`kotlin`）子进程。

需要插件 API `^1.24` 的 OpenIDEA 宿主（v0.1.61+）。插件 id 为 `springeye.kotlin-toolchain`。

## YAML 编辑支持

- **Schema 补全**：`module.yaml` / `project.yaml` 键补全，schema 数据从上游 JetBrains schema 源生成——hidden 键、平台与产品类型门控、`Since` 版本门控、已写键排除。
- **引用补全**：`$libs.*` / `$catalog.*` catalog 引用补全，含 Gradle 别名归一（`-`/`_`/`.` 折叠为段分隔符）。
- **Hover 文档**：键的 schema KDoc、catalog 引用解析出的 `group:artifact:version`。
- **重命名**：`libs.versions.toml` catalog 键的跨文件重命名。

## 导航

- YAML 文件内跳转定义：catalog 引用（`$libs.*`、`$catalog.*`）、`//path` 模块引用、`apply` 模板文件。
- Kotlin 源码跳转：可选 `code.semantics` 授权时优先走宿主 language server，否则内置单文件降级。

## 诊断

- YAML 结构校验：unknown-key、missing-product、invalid-product-type、bad-dependency 等检查，附 quick fix。
- `kotlin build` 输出经 `Show Problems` 命令解析为逐文件编辑器诊断；控制台 `file:line:col` 链接点击跳转。

## Quick fix 与 intention

- 最近键 rename、product 修复、bad-dependency 修复。
- 官方重构面：catalog ↔ Maven 坐标互转（提取/内联）、模板重构（段移入已 apply 的模板；模板段/元素内联到全部引用模块）、悬空 `apply` 引用修复。

## Inlay 提示

- catalog 引用解析的 `group:artifact:version`、product 平台展开。
- 版本目录内同一构件声明了更高版本时的 `/* 1.0 → 1.1 */` 版本升级箭头。

## Kotlin Modules 工具窗

- 项目模块只读树：应用模块挂工程根、库模块独立分组、IDE 模块图标、工具栏 refresh 按钮。
- 双击打开模块 `module.yaml` 并停靠 `product` 行。
- 依赖（`$libs.*` / `$catalog.*`）懒加载展开并解析为 catalog Maven 坐标。

## 运行与测试配置

- 从 `project.yaml` / `module.yaml` 导出每模块 `kotlin run` / `kotlin test` 配置（库模块不出 run 配置，对齐官方插件行为）。run 配置执行 `kotlin run -m <module>`，test 配置执行 `kotlin test -m <module>`。
- 配置按模块平台分型（Android、iOS、JVM、macOS、Linux、Windows、Wasm JS、JS，以及通用 `Kotlin Module` 类型），带对应平台图标，命令行由插件托管；启用 Compose 的 `jvm/app` 模块额外获得一条 Compose Hot-Reload 配置。
- 每种配置类型带 web 表单编辑页。

## 新建项目向导生成器（OpenIDEA 0.1.61+）

- Welcome / File › New Project › Kotlin 下的「Kotlin (Toolchain)」入口，复刻官方 `kotlin` CLI 0.15.0 交互流：参数化 Kotlin Multiplatform application（按目标平台逐项勾选——Android、iOS、Desktop、Web、Server，与 CLI `--target-platform` 的五个平台一致，模块布局、`app/` 分组与 `core` 模块按 CLI 同组合产物生成），加四个 CLI 模板：JVM console application、Kotlin Multiplatform library、Ktor server application、Spring Boot application。
- 内容取官方模板原文（13 个生成组合逐文件对照 CLI 0.15.0 实测产物核验），附 JDK 选择字段与带 CLI 校验规则的 Project id 字段。经 `[[contributes.projectGenerators]]` 声明；不运行程序、零能力授权。
- 全部文本文件（含 iOS Xcode 工程）都会生成；唯一省略是启动图标 PNG 与 iOS 资源目录图片。

## 项目树图标

- Amper 配置文件（`module.yaml`、`project.yaml`、`plugin.yaml`、`*.module-template.yaml`）显示 Kotlin Toolchain logo；模块目录显示平台图标；库模块/未知产品目录与 Kotlin Modules 工具窗显示官方品牌三角渐变 logo。

## CLI 命令

`Build`（含官方 `-m`/`-p`/`-v` 选项表）、`Check`、`Clean`、`Package`、`Publish`、`Init From Template`、`New Project`、`New Module From Template`（`module.yaml` 骨架逐字节取自七个官方 New File 模板之一：JVM Application、Desktop、Android、KMP Library、JVM Library、iOS、Custom）、`Convert Project`（官方 `--pom`/`--overwrite-existing`/`--enable-compatibility-plugins` 选项）、`Jaeger`（官方 `--open-browser`/`--preload-existing-traces`/`--jaeger-port`/`--jaeger-version` 选项表）、`Generate Keystore`（`kotlin tool generate-keystore` 全部六个官方选项；密码直传 CLI 进程，插件不存储）、`Run Task`（隐藏命令 `kotlin task`，task 名可重复）、带完整官方选项表的 `Run`/`Test`（`-m`/`-p`/`-d`/`-v`、`--main-class`、`--jvm-args`、`--port`、`--include-classes`/`--exclude-classes`、`--include-tag`/`--exclude-tag`、`--format` 等）以及六个 `kotlin show` 报表（`Show Modules`/`Show Settings`/`Show Dependencies`/`Show Tasks`/`Show Checks`/`Show Custom Commands`，各自按官方选项表打开日志 tab）、自定义 `kotlin do` 命令、半自动安装 JetBrains Kotlin LSP（`Install Kotlin LSP`）、编辑器与项目视图菜单的快速运行/测试，以及 `Show Problems` 诊断入口。

## 权限

必需：`project.read`、`project.write`、`process:kotlin`、`events`、`storage`。可选：`code.semantics`（Kotlin 源码走宿主 language server）、`process:powershell`（由宿主代用户执行 Kotlin LSP 下载）。插件自身无网络访问，无遥测。新建项目生成器不派生任何能力。

## 截图与演示

截图（新建项目向导、YAML 补全、Kotlin Modules 工具窗、诊断与 quick fix）见仓库 README：<https://github.com/springeye/kotlin-toolchain#screenshots>

## 商标声明

本项目是非官方社区插件，与 JetBrains s.r.o. 无任何隶属、背书或关联关系。JetBrains、IntelliJ IDEA、Kotlin 均为 JetBrains s.r.o. 的商标。品牌图形按上游 Apache-2.0 许可使用并归属声明，见仓库 [NOTICE](https://github.com/springeye/kotlin-toolchain/blob/main/NOTICE)。
