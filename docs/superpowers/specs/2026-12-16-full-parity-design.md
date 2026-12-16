# Kotlin Toolchain 插件全量查漏补全（1:1 复刻）设计

日期：2026-12-16 · 状态：待用户批准

## 意图与动机

一期插件（16 Task，c5bc8f4）已跑通基础面。本轮对照 JetBrains 官方插件（marketplace 31850，
263.9005.22，已下载反编译）做系统性查漏补全，在 OpenIDEA 宿主能力范围内尽量 1:1 复刻
官方配置编辑与构建运行体验。用户裁定：五包全做。

## 调研事实来源（已完成，可回溯）

- `_ref_official-plugin/ANALYSIS.md`：官方插件反编译全分析（16 模块 plugin.xml 声明、
  补全机制伪代码、~40 quick-fix、11 inspection、10 平台 run producer、向导/模板、
  声明模型描述文本格式与提取方法）。
- `_ref_official-plugin/decompiled/`：反编译源码；`px/`：各 jar plugin.xml。
- `_ref_kotlin-toolchain/`：JetBrains 开源仓库（CLI 0.16.0，frontend 声明模型源码）。
- SDK 能力审计（2026-12-16 会话记录）：宿主 WIT 37 接口 vs 本插件使用矩阵。

## 目标 / 非目标 / 反目标

- **目标**：五包（P0~P4）落地后，打开 Kotlin Toolchain 项目的编辑/导航/运行体验
  达到官方插件在 OpenIDEA 能力范围内的等价水平；cargo test 全绿 + 真机验收。
- **非目标**：复刻 External System sync 链路（OpenIDEA 无对应宿主机制）；
  复刻 profiler UI（官方为 JVM profiler 面板，OpenIDEA 无面板宿主能力，仅提供 CLI 入口）；
  发布上架（后续单独走）。
- **反目标**：替换内置 Kotlin 语言支持；在插件内重实现完整类型系统（官方 19.7MB
  模型 jar 的完整类型推导不复制，取键表+描述文本+值域枚举的静态承载）。

## 官方功能全景（反编译实证）vs 本插件

官方无自定义 ToolWindow——本插件树视图是超集，保留。官方 run 配置为统一
「Kotlin CLI」类型（AmperCommandConfiguration：command/logLevel/env 等字段）+
10 个平台 producer（JvmMain/WasmJs/Test/Native/iOS/Android/Ktor/Spring/HotReload）。
键补全 modifier-aware（`test-x` / `x@platform`）、deprecated 删除线、嵌套深度降权；
值位置叠加 8 个 valueCompletionProvider（$catalog、模块依赖、main class、模板等）；
hover 文档 = KDoc Markdown，存于 `intellij.libraries.amper.jar` 的
`frontend/types/generated/DeclarationOf*`（192 个生成类），可直接提取。

## 分包与顺序（已按依赖排序）

### P0 正确性修复（先行，小时级）
1. show-problems 诊断残留：发布前对上次发布过的文件清单 publish 空集（已实证 bug）。
2. 事件精确化：`subscribe_paths("files-changed", ["**/module.yaml","**/project.yaml","**/*.toml"])`
   + debounce，替代无过滤 FilesChanged 全量唤醒。
3. storage 缓存解析结果（模块清单/词表）+ `workspace.project.generation` 增量失效。
   验收：改动非配置文件不再触发重扫；残留诊断清零；cargo test 全绿。

### P1 编辑体验（核心包）
1. **键表升级 + 描述文本**：事实源为 `_ref_kotlin-toolchain` 开源仓库
   （Apache-2.0，KDoc 就在 sources/frontend 源码里，无许可与版本漂移问题）；
   反编译产物（`DeclarationOf*`）仅作交叉对照。提取键名/类型/枚举值/Markdown 描述
   → `src/schema_data.rs`（或数据文件内嵌），替代 schema_keys.rs 现有 7+5 顶层键硬编码。
   **版本锚定为双切片**：本机实测 CLI 为 0.14.1（2026-12-16 复核），参考仓库为 0.16.0——
   键表按「0.14.1 稳定键 + 0.15+/0.16 新增键标记」组织，运行时 `kotlin --version`
   探测选择切片，偏差仅告警不阻断；`docs/module-yaml-schema.md` 更新升级流程。
2. **深度补全**：amperTreePath 分层下钻（Object→键、Enum/knownString→枚举、
   Variant→`!标签`）、modifier-aware 变体、deprecated 标记、值位置 8 个
   valueCompletionProvider 中可行的子集（$catalog 已有；模块依赖、main class、模板补做）。
3. **hover-provider**：键/枚举悬停渲染提取的 Markdown；`$catalog.ktor` 悬停显示解析 GAV。
4. **quick-fix**：复刻官方 ~40 个中 OpenIDEA code-actions 可承载的子集
   （unknown-key→最近键、missing-product→插入 product、bad-dependency→catalog key 替换等）。
   官方清单按 ANALYSIS.md C 节逐个裁定可行/不可行，记录在案。
   验收：在 fixtures 项目上，官方核心 quick-fix 场景逐一演示通过。

### P2 构建运行体验
1. `ui.set-console-rules/links`：`kotlin build` 输出 `file:line:col` 可点击跳转。
2. show 家族信息面板：`show modules/dependencies/tasks/settings`（--format table/plain）
   经 views log-tab / 树视图深化（依赖节点、任务节点）呈现。
3. 命令入口：package/clean/check/convert 委托 CLI；Compose Hot Reload run 目标
   （`settings.compose.experimental.hotReload` + run-targets）。
   验收：build 错误行点击即跳转；依赖树/任务树可见；hotReload 配置可跑。

### P3 语义导航
1. `language-servers`（需 `code.semantics` 能力）：definition/references/hover_info
   升级为 LSP 优先、自研 kotlinnav 兜底。
2. Find Usages：`workspace.project.search-text` 反查 `$catalog.key` 引用。
3. inlay-hints：catalog 引用行内联 GAV；product 平台展开提示。
4. rename-provider：catalog key 跨文件重命名（声明处+引用处）。
5. search-provider：Go to Anything 搜模块名/catalog key 直达 yaml 行。
   验收：LSP 已装时跨文件跳转/引用/hover 全通；未装时降级路径不回归。

### P4 向导与生态
1. 项目向导（生成路径已实测定死）：`kotlin init --from-template` 真实存在
   （2026-12-16 本机 `--help` 实证：jvm-cli / kotlin-multiplatform-library /
   ktor-server / spring-boot-kotlin 四模板 + --target-platform/--overwrite/--no-git/
   --no-ai/--agent），取**薄封装**路线：命令面板/向导 UI 收集参数后委托 CLI，
   不在插件内实现模板引擎；7 套文件模板接入 OpenIDEA fileTemplates。
2. Ktor/Spring 命令入口（官方为独立模块，此处以 run 目标 + 模板形式承载）。
3. iOS/Android run 目标：语义为 **CLI 委托包装**——以 run 配置形式启动 `kotlin`
   CLI 平台命令、输出进控制台（OpenIDEA 无宿主级 iOS/Android 部署链，
   不复刻官方 XCode 同步/Android 部署；builder-check 已裁定）。
4. profiler：`kotlin tool jaeger` 命令入口（不做 UI 面板，见非目标）。
   验收：向导能从模板建出可编译项目；各入口命令真实可跑。

## 方案取舍（已选）

1. **静态声明模型提取 + 宿主能力最大化**（选定）：键表/描述/枚举从反编译生成类提取为
   静态数据，语义导航优先走宿主 language-servers/search-text，CLI 行为全部委托。
2. 复刻官方完整 frontend 类型系统（否决）：19.7MB 模型 jar 的类型推导在 wasm
   50ms 预算内不可行，收益低。
3. 全部自研不依赖宿主（否决）：LSP/search/storage 宿主已提供，重复造轮子。

## 约束

- OpenIDEA 0.1.60（API 1.24.0）；新增能力须在 plugin.toml 声明并在 README 说明
  （code.semantics、storage、inlay-hints、rename、search-provider 等）。
- providers ~50ms 预算：schema_data 静态数据需控制体积（预计 <1MB，可接受）。
- CLI 版本锚：键表双切片（0.14.1 本机稳定键 + 0.15+/0.16 标记键），运行时
  `kotlin --version` 探测选片，偏差仅告警不阻断。
- Kotlin LSP 事实：OpenIDEA 自带 `tools/kmp-lsp`（2026-12-16 本机实证存在），
  P3「LSP 优先」为主路径成立，kotlinnav 仅兜底 LSP 空窗。
- 官方插件二进制与反编译产物仅作交叉对照，不复制其代码进本仓库；
  键表/描述文本一律取自 Apache-2.0 的 `_ref_kotlin-toolchain` 开源源码（许可隔离）。

## 留给构建者

schema_data 提取脚本形态、quick-fix 逐个裁定表、views log-tab vs 树视图的具体呈现、
storage 键设计、P3 各能力的能力声明与降级顺序、每包的 Task 拆分粒度。
