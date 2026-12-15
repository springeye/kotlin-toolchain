# OpenIDEA Kotlin Toolchain 插件设计

日期：2026-12-15 · 状态：待用户批准

## 意图与动机

为 OpenIDEA 生态补上 Kotlin Toolchain（JetBrains 前身 Amper 的统一构建工具）的项目支持，
复刻 IntelliJ 官方插件（id 31850）在 OpenIDEA 能力范围内的全部功能，最终发布到
openidea-plugins 社区市场。先本地跑通，发布走后续 PR。

## 目标 / 非目标 / 反目标

- **目标**：OpenIDEA 0.1.60（插件 API 1.24.0）下，打开真实 Kotlin Toolchain 项目即端到端可用：
  识别项目 → module.yaml/project.yaml/目录补全与诊断 → 每模块自动出 run/test 配置且能跑通。
- **非目标（一期）**：KMP native 调试、profiler 面板、项目创建向导、发布上架。
- **反目标**：替换 OpenIDEA 内置 Kotlin 语言支持（LSP/debug adapter 面向 Gradle/Maven，
  本插件只做分层叠加）；重写解析器或复刻 IntelliJ 插件的同等深度智能。

## 约束

- OpenIDEA 插件是沙箱化 WASM 组件（wasmtime，component model），SDK 仅 Rust，
  目标 `wasm32-wasip2`；构建用 `openidea-plugin build/pack/check`。
- 插件沙箱内无文件系统/网络/进程直连，一切经 WIT 接口，高危能力须在 plugin.toml 声明并在 README 说明理由（市场审查要求）。
  能力名以 API 1.24.0 实际为准：`project.read`/`project.write`/`fs.read:<path>`/`events`；
  `process:kotlin` 单程序精确名（启动时按绝对路径+内容哈希 pin 校验，无通配符；
  bat wrapper 解析出的实际程序名以构建期实测为准）。
- Kotlin Toolchain CLI 无 LSP、无机器可读输出承诺；智能只能静态 schema + CLI 内省。
- 本机事实：OpenIDEA 0.1.60（scoop extras）、Rust 1.100.1、Node 26、pnpm 12、
  `~/.local/bin/kotlin.bat`（Toolchain wrapper 已装）、代理 `http://127.0.0.1:7897`。

## 方案取舍（已选）

1. **薄壳包 Kotlin Toolchain CLI（选定）**：run/test/内省全部委托 CLI
   （`kotlin build/run/test/show`），插件层只做 IDE 集成。成本最低，行为与官方一致。
2. 在插件里重实现智能（否决）：无 LSP 可用，等于从零写语义层，工作量失控。
3. 只做语法层语言支持（否决）：放弃 run/test 与生态发布动机不符。

### config 智能实现（已选）

- **静态 schema 补全 + 结构校验**：在插件 `providers`（WASM，~50ms 预算）按官方 schema
  （module.yaml：product/dependencies/settings/repositories/layout/aliases/apply…；
  project.yaml；catalog 引用 `$catalog.key`）做补全、诊断、导航。
  schema/解析器锚定：以本机 wrapper 实测 CLI 版本为准（当前实测 **0.14.1**，f53674b），
  schema 快照存 `schema/`，并在构建期用真实项目（dsm_mobile）比对 0.14.1 与文档
  release/0.15 的差异后再定是否需要兼容双版本。
- **深度检查映射**：`kotlin show problems` / `kotlin show checks` 的输出映射为编辑器诊断
  （经 `process:` 能力调用 CLI，解析人类可读输出——无机器可读格式，解析器按输出版本锚定）。

### run/test 接入（已选）

- 用 `execution-configurations`（API 1.18 最高级形态）动态导出配置：
  export 回调无 window/prompt context（README 3544），一期以静态读 module.yaml
  （`fs.read`）为主生成每模块配置：解析 project.yaml/module.yaml 得模块清单，
  run 配置为静态 program+args（`kotlin run -m <module>`），
  test 配置为 `kotlin test -m <module>`（支持 `--include-classes` 过滤 →
  `test-results` 导出解析测试树）。`kotlin show modules` 动态导出为备选，构建期实测可行性后定。
- JVM 调试：OpenIDEA 0.1.60 的 attach-child 枚举只有 dotnet/node/python/go/native，
  无声明式挂接 JVM 子进程的入口。一期实验手动路径：用户 `kotlin run` 后经 IDE
  Attach to Process 挂 kotlin-debug-adapter；实测不通则调试移二期。
- 项目识别：插件内判定 root-marker（`project.yaml`/`module.yaml`）+ set_context
  when-key + run-configurations marker files（插件不能替换内置语言定义）。
  已知限制：内置 Kotlin LSP 的 root-markers 只认 Gradle/Maven，纯 Toolchain 项目
  中 .kt 智能降级为 tree-sitter；并行向 openidea 本体提小 PR
  （languages/kotlin.toml root-markers 增加 project.yaml/module.yaml）恢复 LSP。

### 后续里程碑（二期起）

- 项目创建向导（`kotlin new` + OpenIDEA fileTemplates / 命令面板流程）。
- Compose Hot Reload 触发入口（CLI 能力 `settings.compose.experimental.hotReload`）。
- profiler：`kotlin tool jaeger` 包装。
- KMP native 调试（若一期手动 attach 不通，声明式调试整体移二期）；发布：
  openidea-plugins PR（publisher `springeye`，keygen/签名/审查）。

## 命名与结构

- 插件 id：`springeye.kotlin-toolchain`；仓库：本目录
  `openidea-kotlin-toolchain`（git 已 init，暂不 push）。
- 顶层结构：`plugin.toml`（capabilities：`process: kotlin`、`project.read`、
  `project.write`、`fs.read:<project>`、`events`，逐条写明理由）、`src/`（Rust，WASM 组件，SDK mock host 单元测试）、
  `schema/`（module.yaml/project.yaml schema 快照，锚定本机实测 CLI 0.14.1）、
  `tests/`、`README.md`（能力说明，市场审查需要）。

## 交付物

一期：能 `openidea-plugin check` 通过、安装进 OpenIDEA 0.1.60、
在真实项目（如 dsm_mobile）完成验收目标的插件包 + 设计/术语文档。

## 留给构建者

- providers 输出延迟、`kotlin show problems` 输出格式解析、
  run-configurations 缓存与刷新时机（文件变更事件 `events`）等实现细节由构建者定。
