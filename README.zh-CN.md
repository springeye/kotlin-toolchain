# Kotlin Toolchain for OpenIDEA

[![CI](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml/badge.svg)](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml)

[English](README.md) | **简体中文**

OpenIDEA 插件：复刻 JetBrains 官方 **Kotlin Toolchain** 插件的编辑体验——识别使用 Kotlin Toolchain（声明式构建，`project.yaml` / `module.yaml` / `libs.versions.toml`）的 Kotlin 项目，提供 YAML 补全、导航、诊断、hover 文档、inlay 提示、重命名、每模块 run/test 执行配置，以及 Kotlin Toolchain CLI 命令集成。

本插件是 **CLI 的薄壳包装**：编译、测试执行与构建诊断来自 Kotlin Toolchain CLI（`kotlin`）子进程，插件本身不做编译器集成（见 [ADR 0001](docs/adr/0001-thin-cli-wrapper.zh-CN.md)）。

## 功能

- **Schema 补全**——`module.yaml` / `project.yaml` 的键补全，schema 数据从上游 JetBrains schema 源生成（hidden 键、平台与产品类型门控、`Since` 版本门控、已写键排除），另有 `$libs.*` / `$catalog.*` 引用补全（含 Gradle 别名归一）。
- **导航**——catalog 引用（`$libs.*`、`$catalog.*`）、`//path` 模块引用、`apply` 模板文件的跳转定义；`.kt` 源码经宿主 LSP 跳转。
- **诊断**——YAML 结构校验（unknown-key、missing-product、invalid-product-type、bad-dependency 等），另有 `kotlin build` 输出解析为逐文件编辑器诊断。
- **Hover 文档**——键的 schema KDoc、catalog 引用解析出的 GAV。
- **Inlay 提示**——catalog 引用解析的 `group:artifact:version`、product 平台展开，以及 catalog 内同一构件声明了更高版本时的 `/* 1.0 → 1.1 */` 版本升级箭头。
- **重命名**——`libs.versions.toml` catalog 键的跨文件重命名。
- **Quick fix 与 intention**——最近键 rename、product 修复，以及官方重构面：catalog ↔ Maven 坐标互转（提取/内联）、模板重构（段移入模板、模板段/元素内联到全部引用模块）、悬空 `apply` 引用修复，对齐官方 Amper intentions。
- **新建项目向导生成器**（API 1.24，OpenIDEA 0.1.61+）——Welcome / File › New Project › Kotlin 下的「Kotlin (Toolchain)」入口，复刻官方 `kotlin` CLI 0.15.0 交互流：参数化 Kotlin Multiplatform application（按目标平台逐项勾选——Android、iOS、Desktop、Web、Server，与 CLI `--target-platform` 的五个平台一致），加四个 CLI 模板（JVM console application、Kotlin Multiplatform library、Ktor server application、Spring Boot application）。生成骨架与 CLI 产物逐文件一致，向导用语复用 CLI 原文。以 `[[contributes.projectGenerators]]` 声明（见 `generators/kotlin-toolchain.toml` 的 v1 范围注释）；不运行任何程序、不需要任何能力授权。
- **运行/测试配置**——从 `project.yaml` / `module.yaml` 导出每模块的 `kotlin run` / `kotlin test` 配置，app 型产品的平台专属运行目标，Compose Hot-Reload 配置。存在工程 wrapper 脚本时优先经其运行（见下），缺失时回退全局 PATH 上的 `kotlin`。
- **wrapper 支持**——CLI 会在每个工程根写出自举脚本 `kotlin.bat` / `kotlin`（内嵌精确的 CLI 版本 pin）；插件在运行/测试时驱动它们，补全门控优先读 pin 值（零进程派生），wrapper 缺失（官方 inspection 原文「Kotlin Toolchain is not configured」）与超出插件建模 0.15 schema 的 CLI 版本以诊断提示，并提供一键补齐缺失脚本的 quick fix。（quick fix 在 Unix 上补建的 sh 脚本仍需 `chmod +x`——CLI 创建的脚本对不受影响。）
- **项目树图标**——Amper 配置文件（`module.yaml`、`project.yaml`、`plugin.yaml`、`*.module-template.yaml`）显示 Kotlin Toolchain logo；每个模块目录显示其平台图标（Android、iOS、JVM 等），与运行配置类型映射一致；库模块/未知产品目录（如 KMP `shared`）与 Kotlin Modules 工具窗显示官方品牌三角渐变 logo。
- **Kotlin Modules 工具窗**——项目模块只读树（应用模块挂根、库模块独立分组），IDE 模块图标、工具栏 refresh 按钮、双击打开模块 `module.yaml` 并停靠 `product` 行、依赖引用（`$libs.*`/`$catalog.*`）懒加载展开并解析为 catalog 坐标。
- **CLI 命令**——`Build`、`Check`、`Clean`、`Package`、`Publish`、`Init From Template`、`New Project`、`New Module From Template`（`module.yaml` 骨架逐字节取自七个官方 New File 模板之一：JVM Application、Desktop、Android、KMP Library、JVM Library、iOS、Custom）、`Convert Project`、`Jaeger`、自定义 `kotlin do` 命令，以及 `Show Problems` 诊断入口。

## 截图

### 新建项目向导

![New Project 向导中选中 Kotlin (Toolchain) 生成器](assets/screenshots/01-wizard-entry.png)

「Kotlin (Toolchain)」生成器：Kotlin Multiplatform 模板与逐平台勾选（Android、iOS、Desktop、Web、Server）。

![生成的 Kotlin Multiplatform 工程](assets/screenshots/03-wizard-result.png)

刚生成的工程：各平台 app 模块、`core` 库、`server`，以及工程根的 wrapper 脚本（`kotlin` / `kotlin.bat`）。

### YAML 补全

![内建 catalog 别名补全](assets/screenshots/05-completion-builtin.png)

在依赖列表键入 `$` 即得内建 catalog 别名（`$ktor.*`、`$compose.*` 等），带图标与类型标注。

![catalog 引用补全](assets/screenshots/06-completion-catalog.png)

键入 `$libs.` 列出 `libs.versions.toml` 中声明的键（与内建别名并列），含 Gradle 别名归一（点/横线双形态）。

### Kotlin Modules 工具窗

![Kotlin Modules 工具窗](assets/screenshots/08-module-tree.png)

全部模块的只读树：平台标注、Libraries 分组、懒加载解析的 catalog 引用。

### 诊断与 quick fix

![bad-dependency 诊断](assets/screenshots/10-diagnostic.png)

依赖列表中的裸 Maven 坐标按 CLI 规则标红；已解析的 catalog 引用以 inlay 显示 GAV。

![catalog quick fix 与实时 diff 预览](assets/screenshots/11-quickfix.png)

quick fix 将裸坐标转换为 catalog 引用，带修改前后预览。

![wrapper 缺失诊断](assets/screenshots/12-wrapper-missing.png)

工程根缺少 wrapper 脚本时按官方原文提示「Kotlin Toolchain is not configured」。

![CLI 版本兼容提示](assets/screenshots/13-version-older-full.png)

wrapper pin 的 CLI 版本低于建模的 0.15 schema 时给出提示，修复入口在 Alt+Enter。

## 安装

构建或下载插件包后在 OpenIDEA 中加载（`Settings › Plugins`），开发期可 link 本仓库目录：

```sh
openidea-plugin link .
```

需要插件 API `^1.24` 的 OpenIDEA 宿主（0.1.61+）；新建项目向导生成器需要 1.24 宿主运行时。

## 从源码构建

```sh
cargo test                                # 单元测试（mock host）
python scripts/extract_schema_data.py --check   # schema 管线幂等校验
openidea-plugin build .                   # -> dist/plugin.wasm
openidea-plugin check .                   # 清单与贡献校验
pwsh -File scripts/sync-install.ps1 -Install    # 同步到 IDE 插件目录
```

## 权限

声明于 `plugin.toml`，安装时请求授权：

| 能力 | 用途 |
| --- | --- |
| `project.read`（必需） | 读取 `project.yaml` / `module.yaml` / `libs.versions.toml` 及项目文件：补全、导航、诊断、项目识别 |
| `project.write`（必需） | 在打开的项目内创建/修改文件 |
| `process:kotlin`（必需） | 运行 Kotlin Toolchain CLI 子进程（`run`、`test`、`build`、`check`、`package` 等） |
| `events`（必需） | 响应配置文件变动与项目生命周期 |
| `storage`（必需） | 跨运行持久化已发布诊断的状态 |
| `code.semantics`（可选） | `.kt` 文件 definition/hover 优先走宿主 language server；缺失时静默降级为内置单文件路线 |
| `process:powershell`（可选） | 半自动安装 JetBrains Kotlin LSP（`Kotlin Toolchain: Install Kotlin LSP` 命令）：由宿主 PowerShell 从 download.jetbrains.com 下载官方 Apache-2.0 发行包、SHA-256 校验后解压到插件私有目录——wasm 沙箱自身无法启动进程、也无法解压 368MB 级压缩包。未授权时该命令仅输出手动安装指引，其余功能不受影响 |

插件自身无网络访问（上述可选下载由宿主 PowerShell 代用户执行），无遥测。

新建项目向导生成器不派生任何能力：创建骨架只在 IDE 自身的 New Project 流程内写工程文件，不运行程序、不声明远程字段、无 `after` 步骤。

## Schema 数据来源

`src/schema_data.rs` 在构建时由 `scripts/extract_schema_data.py` 从上游 [JetBrains/kotlin-toolchain](https://github.com/JetBrains/kotlin-toolchain) 的 schema 定义源（Apache-2.0）生成，见 [NOTICE](NOTICE)。升级 CLI 版本需对新源重跑生成器——见 [docs/module-yaml-schema.md](docs/module-yaml-schema.zh-CN.md)。

## 许可

[Apache License 2.0](LICENSE)。来自 JetBrains kotlin-toolchain 仓库的衍生 schema 数据遵循其上游 Apache-2.0 许可。

## 致谢

- [JetBrains/kotlin-toolchain](https://github.com/JetBrains/kotlin-toolchain)——官方 Kotlin Toolchain CLI 与 schema，本插件复刻其行为，其 Apache-2.0 源为 schema 数据来源。
- [OpenIDEA](https://github.com/l0ng-ai/openidea)——宿主 IDE 与插件 SDK。

## 商标声明

本项目是**非官方社区插件**，与 JetBrains s.r.o. 无任何隶属、背书或关联关系。项目名中的「Kotlin Toolchain」是对 Kotlin Toolchain 技术（声明式构建体系及其 CLI，亦以同名 JetBrains 官方插件形式发布于
[plugins.jetbrains.com/plugin/31850](https://plugins.jetbrains.com/plugin/31850)）的描述性指代，用于说明本插件所支持的对象。JetBrains、IntelliJ IDEA、Kotlin 均为 JetBrains s.r.o. 的商标；Kotlin 商标的使用遵循 Kotlin Foundation 商标指南（[kotlinfoundation.org/guidelines](https://kotlinfoundation.org/guidelines/)）。插件图标与其他品牌图形按上游 Apache-2.0 许可使用并在 [NOTICE](NOTICE) 中归属声明，不构成任何背书。
