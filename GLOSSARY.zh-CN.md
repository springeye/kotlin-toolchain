# OpenIDEA Kotlin Toolchain 插件

为 OpenIDEA 提供 Kotlin Toolchain（JetBrains 统一构建工具，前身 Amper）项目支持的插件。

## Language

**Kotlin Toolchain 项目**:
根目录含 `project.yaml` 或任一 `module.yaml` 的项目，由 Kotlin Toolchain CLI 构建。
_Avoid_: Amper 项目、Gradle 项目

**Toolchain CLI**:
JetBrains 的 `kotlin` 命令行（wrapper 为 `kotlin.bat`/`kotlin`），提供 build/run/test/show 子命令。
_Avoid_: kotlin 编译器、kotlinc

**执行配置（Execution Configuration）**:
插件向 OpenIDEA 动态导出的可运行条目，映射一条 Toolchain CLI 调用（run 或 test）。
_Avoid_: run configuration（泛指时）、launch config

**Config 智能**:
对 `module.yaml`/`project.yaml`/catalog 的补全、诊断与导航，由静态 schema 提供。
_Avoid_: 语言服务（本项目无 LSP）

**项目识别（Root Marker）**:
OpenIDEA 判定项目类型所依据的标记文件（`project.yaml`/`module.yaml`）。
_Avoid_: project file
