# 更新日志

本文件是 [CHANGELOG.md](CHANGELOG.md) 的中文主版。格式沿用
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [Unreleased]

### 新增

- **离线 P1 inspection**——可转换为 catalog 条目的依赖提示
  （`AmperCanConvertToCatalogVersion`）、空模块提示
  （`AmperEmptyModuleInspection`）与未登记进 `project.yaml` 的模块提示
  （`AmperModuleNotInProject`），沿用官方文案与 WARNING 级别。
- **快速修复**——Enable Compose support / Enable Compose in module、Add
  platforms to library、Add platforms [..] to a module dependency、Set
  empty object as value（空对象值补成 `{ }`）。
- **`kt-build` 命令**——在日志页签运行 `kotlin build`，透传官方
  `-m`/`--module`、`-p`/`--platform`、`-v`/`--variant` 选项表。
- **保存防抖 CLI 诊断**——保存配置文件后 2 秒防抖调度 `kotlin build`；
  盒式 CLI 诊断携带官方规则 ID 与片段的键值 span 发布（无法映射的消息
  保留 `cli-forward`）。
- **模块目录补全**——`project.yaml` `modules` 列表补全尚未登记的 `//dir`
  模块目录。
- **修饰符变体补全**——顶层 `dependencies` / `settings` 键补全同时给出
  官方 `@ModifierAware` 变体：`test-<key>`、`<key>@<platform>` 与
  `test-<key>@<platform>`（平台取自模块 platforms 与已知平台列表）。
- **Kotlin mainClass 补全**——`settings.jvm.mainClass` 通过缓存的启发式
  扫描（模块 `src` / `src@jvm` Kotlin 源码）补全 `fun main` 文件门面类名
  如 `com.example.MainKt`（仅 `jvm/app` 门控）。
- **`kt-publish` 选项**——repository id 之后支持 `-m`/`--module`（可重复）
  与 `--transitive` / `--non-transitive`。
- **Batch D 命令面** — 剩余 P2 可做的官方 CLI 命令，均为按官方
  选项表校验的日志 tab 薄封装（证据：官方 `Command.kt` 源码）：
  - `kt-show-modules` / `kt-show-settings` / `kt-show-dependencies` /
    `kt-show-tasks` / `kt-show-checks` / `kt-show-commands` — 六个
    `kotlin show` 报表，含官方选项（`--format`、`--fields`、
    `-m`/`--module`、`-a`/`--all-modules`、`-p`/`--platform-group`、
    `--include-tests`/`--exclude-tests`、`--filter`、`--scope`、`--plugin`）。
  - `kt-task` — 隐藏命令 `kotlin task`，task 名可重复。
  - `kt-generate-keystore` — `kotlin tool generate-keystore` 全部六个
    官方选项；密码直传 CLI 进程，插件不存储。
  - `kt-convert` / `kt-jaeger` 从裸封装升级为完整官方选项表
    （`--pom`、`--overwrite-existing`、`--enable-compatibility-plugins`；
    `--open-browser`、`--preload-existing-traces`、`--jaeger-port`、
    `--jaeger-version`）。
  - `kt-run` / `kt-test` — `kotlin run` / `kotlin test` 完整官方选项表
    （`-m`/`-p`/`-d`/`-v`、`--main-class`、`--jvm-args`、`--working-dir`、
    `--compose-hot-reload`、`--port`、`--include-test`、
    `--include-classes`/`--exclude-classes`、`--include-tag`/`--exclude-tag`、
    `--include-module`/`--exclude-module`、`--format`），与既有的每模块
    run/test 配置互补。
  - 降级不做（按可行性结论为 P3）：`clean-shared-caches`、
    `data-collection-consent`、`generate-completion`、`ide-integration`
    （隐藏内部步骤）、`update`、`tool jdk`、`tool klib`、
    `tool xcode-integration`（隐藏），以及
    `compose-hot-reload-mcp-server`（阻塞：SDK 1.24 无外部
    stdio/HTTP 服务监听 API）。
- **识别 `plugin.yaml`**——共享 Amper 文件门控识别 `plugin.yaml` 与大小写
  混用的 Amper 文件名；`plugin.yaml` 目前仅提供通用 invalid-yaml 诊断
  （plugin schema 支持留待后续批次）。
- **插件任务补全**——`plugin.yaml` 补全顶层插件键（`tasks` / `checks` /
  `commands` / `generated`）、`tasks:` 下的任务模板（来自插件模块 Kotlin
  `@TaskAction` 声明与全项目 `plugin.yaml` 已声明的 `action: !<qualifiedName>`
  标签，按项目 generation 缓存）、任务子键，以及 `checks` / `commands` 列表
  与 `performedBy:` 值中的任务名引用。
- **任务 action `!tag` 补全**——`action: !` 值位补全已知的
  `!<qualifiedName>` 任务 action 标签。
- **SwiftPM 依赖补全**——`dependencies` 提供 `swiftPackage` /
  `localSwiftPackage` 键（CLI ≥ 0.15）；`path` 值补全经 `**/Package.swift`
  找到的本地包目录，`repository` 值补全项目 `module.yaml` 中已声明的仓库
  URL（均按 generation 缓存）。
- **Schema 补全深度**——顶层之下的点连接嵌套属性查找（如
  `settings.compose.resources`），按嵌套深度排序降级（SDK 无
  auto-completion-policy 字段，嵌套项排序在直接键之后）、对象 shorthand
  值补全（`@Shorthand` 标量值，如 `product.type` 枚举值与布尔 shorthand），
  以及 `@KnownIntValues` 建议（如 `settings.jvm.release`）。

### 修复

- **`missing-product` 官方 ID**——改为映射
  `FrontendDiagnosticId.ProductNotDefined`，不再使用不存在的
  `MissingProperties` ID。
- **`kt-init` / `kt-new` 选项表**——拆分为 `INIT_OPTIONS` / `NEW_OPTIONS`：
  `kt-init` 不再重复传 `--target-dir` 并尊重用户给出的值；`kt-new` 拒绝
  init 专属的 `--target-dir`。
- **测试结果树恢复**——测试配置重新传入 `--format=teamcity` 与
  `framework = "plugin"`，插件恢复导出 `test_results` provider
  （`parse` + `select_tests`）：测试运行重新发布测试树，选中测试映射为
  `--include-classes=<FQN>` 过滤（pretty 输出仍作解析回退）。

## [0.1.4] - 2026-12-19

### 修复

- **自动 run/test 配置重新可见**——宿主 run 检测器要求动态配置的
  `program` 与已 pin 的 `process:` 能力字符串精确匹配；0.1.3 导出了工程
  wrapper 的绝对路径，永远匹配不到 `process:kotlin`，导致所有导出的配置
  被宿主静默丢弃。现在配置重新导出已授权的 `kotlin` 程序（匹配
  `process:kotlin`），带 wrapper 脚本的工程恢复按模块生成 run/test 配置。
  wrapper 检测仍用于补全的 CLI 版本门控、wrapper 缺失/过旧诊断以及补齐
  wrapper 脚本的快速修复。

## [0.1.3] - 2026-12-18

### 新增

- **新建项目向导**——Welcome / File › New Project › Kotlin 下新增
  「Kotlin (Toolchain)」入口，复刻官方 `kotlin` CLI 0.15.0 交互流。提供
  五个入口形态：参数化 Kotlin Multiplatform application，以及四个 CLI
  模板（JVM console application、Kotlin Multiplatform library、Ktor
  server application、Spring Boot application）。生成的工程骨架与 CLI
  写出的文件内容、工程布局、README 用语逐字一致，wrapper 脚本固定为
  官方校验和的 CLI 0.15.0 版本。

- **KMP application 平台选择**——向导按目标平台逐项展示复选框，与 CLI
  `--target-platform` 接受的五个平台一致：Android、iOS、Desktop（快速
  UI 开发，支持 Compose Hot Reload）、Web (Wasm)、Server (Ktor)。生成的
  `project.yaml`、模块布局（含 `app/` 分组与选中 Server 时的 `core`
  模块）、shared 模块平台集、README 全部按所选组合产出，与 CLI 对同一
  组合的产物一致。纯 Server 需求更适合 Ktor 模板——向导提示会说明，
  此时 shared 模块仍会生成（与 CLI 不同）。官方完整脚手架中的二进制
  产物（启动图标 PNG、iOS 资源目录图片）不在生成范围内；其余全部文本
  文件（含 iOS Xcode 工程）都会生成。

- **用语与 CLI 对齐**——向导的每个标签、选项与提示均复用 CLI 的原文
  （「Project id」、平台显示名、模板标签），IDE 流程与命令行流程读感
  一致。

- **wrapper 驱动的运行与兼容检查**——run/test 配置优先经工程自身的
  `kotlin` wrapper 脚本运行（工程根的 `kotlin.bat` / `kotlin`，即所有
  CLI 产物形态都会写出的自举脚本对），缺失时回退全局 PATH 上的
  `kotlin`。补全的 CLI 版本门控优先读 wrapper pin（零进程派生）。诊断在
  wrapper 缺失时提示「Kotlin Toolchain is not configured」（官方
  inspection 原文），并对相对插件建模 0.15 schema 偏老/偏新的 CLI 版本
  给出提示；quick fix 可一键补齐缺失的 wrapper 脚本。

### 变更

- schema 面跟随官方 0.15.0 源码：上游已移除 `settings.ktor.openApi` 段，
  其键（`enabled`、`codeInference`、`onlyCommented`、`debug`、`logDir`）
  不再被 `module.yaml` 接受，补全也不再提供；同时识别新的隐藏键
  `module.tasks`。版本 catalog 别名无变化。

- `$compose.material3` 的版本提示改为按官方规则从 Compose Multiplatform
  版本派生（1.13.0 beta 起与 compose 版本对齐，1.9.0–1.12.x 窗口取官方
  固定版本），解析出的坐标与官方工具链构建时一致。

- 本版本需要 OpenIDEA 0.1.61 或更高；不再支持 0.1.60 宿主。

### 修复

- **内建目录别名不再误报**——在 `module.yaml` 中引用官方内建别名
  （如 `$ktor.server.netty`）会被错误地警告「not a $catalog. reference…」。
  诊断（及其 quick fix）现按 CLI 0.15.0 的真实语义解析每一条内建别名，
  并经真实 CLI 构建矩阵验证：别名恰好在「存在于 CLI 内建 catalog 且其
  功能门控已启用」（`settings.ktor`、`settings.compose`、嵌套的
  `settings.kotlin.dataframe`/`kotlin.serialization`/`kotlin.rpc`、
  `settings.springBoot`）时合法；未知的 `$名字` 与带 `@<平台>` 后缀的
  别名仍保持警告，与 CLI 的拒绝行为一致。

- **全部 YAML 诊断规则逐条对照 CLI 0.15.0 复验（39 例探测矩阵），清除
  一批误报并堵住两处漏报。** 不再误报：值、依赖项与顶层键后的行尾
  `# 注释`；引号键（`"dependencies":` 按真实键识别）；行内 flow 形式
  （`product: {type: jvm/app}` 与块形式同规则校验，其非法变体现在也能
  报出）；嵌套选项依赖项（`- group:artifact:1.0:` 与
  `- GAV:1.0: {exported: true}`）；坐标形列表项不再被额外多报一条
  unknown-key。按 CLI 新增捕获：超过四段的 Maven 坐标；flow 形式的
  `product: {}` 与空 `type:`。不再漏放：`test-deps` 现按 unknown
  property 报出（CLI 拒绝它；只有 `test-settings` 与 `test-dependencies`
  折叠），`test-dependencies:` 的依赖项按主依赖列表同规则检查。
  「product 缺失」提示改用官方 CLI 原文。每个探测用例均有单元测试锁定。

## [0.1.2] - 2026-12-18

### 修复

- **市场兼容性：SDK 固定到 1.23 时代 rev**——0.1.1 包基于的 SDK rev
  `07f28f1` 的 wit 已声明 `package openidea:plugin@1.24.0`，构建出的组件
  被稳定版 IDE/CLI（v0.1.60，API 1.23）在注册表校验中拒绝。现固定 SDK 到
  `fe8cad305`（最后一个 1.23 wit 提交，2026-12-14）——未使用任何
  1.24-only API，属零行为变化；`cargo test` 364 全绿，重建组件通过
  CLI 0.1.60 的 `openidea-plugin check`。

## [0.1.1] - 2026-12-17

### 新增

- **Kotlin Modules 工具窗阶段二**——树节点带 IDE 图标
  （`module`/`library`），工具栏 refresh 按钮，双击打开模块 `module.yaml`
  并停靠 `product` 行，应用/库模块可懒加载展开列出 `$libs.*`/`$catalog.*`
  引用（行尾 detail 为 catalog 解析出的 Maven 坐标）。展开状态经宿主
  storage 跨渲染持久；catalog 查找用官方 Gradle 别名段折叠
  （`ktor-server-core` 匹配 `$libs.ktor.server.core`）。不提供节点级 run
  入口与「在项目树中定位」：SDK 无节点级 action/菜单通道，
  `select_in_project_view` 需要插件未声明的原生 project view pane。

- **从模板新建模块**——新增命令 `Kotlin Toolchain: New Module From
  Template`：从七个官方模板形态（compose-android、compose-desktop、
  jvm-cli、KMP Compose 模块、KMP library、ktor-server、
  spring-boot-kotlin）之一生成 `module.yaml` 骨架。选形态、选目标目录
  （起始为项目根），文件经 project API 写入并在编辑器中打开。目标已有
  `module.yaml` 时拒绝覆盖。骨架与上游模板文件逐字节一致（app 模板形态
  剔除向导占位符与单文件无法依赖的工程 catalog 引用）。

- **模板重构 quick-fix**——光标动作集补齐官方 Amper 模板重构面：段移入
  已 apply 的模板（`Move to template`）、模板段/单元素内联到全部引用
  模块（`Inline template section/element`）、悬空 `apply` 引用修复
  （`Remove template reference`，以及文件名编辑距离 ≤2 的最近似存在模板
  的 `Fix template reference to …`）。`*.module-template.yaml` 现共享
  `module.yaml` 的修复面（键 rename 等）。catalog 提取优先写 Gradle 版本
  目录（官方 artifact 别名形态 + `$libs.*` 引用），yaml catalog 保留为
  回退形态。

- **版本升级 inlay 箭头**——版本目录内同一 Maven 构件被多个 key 以不同
  版本声明时，旧版本 key 的引用改显官方形态的 `/* 1.0 → 1.1 */` 箭头
  （tooltip 携带完整坐标与持有新版本的 key 名）。catalog 提示改为每次
  调用单趟构建索引，不再逐引用重读 catalog 文件。`plugins` 块内引用的
  GAV 提示由专门测试钉住。

- **项目树图标**——`module.yaml` 与 `*.module-template.yaml` 文件显示
  上游 Kotlin Toolchain logo（JetBrains，Apache-2.0）；每个模块目录显示
  其运行配置类型对应的平台图标（Android / iOS / JVM / …，库模块与未知
  product 保持通用 Kotlin 图标）。激活与配置文件变化时经宿主 API 1.8
  file-icon decorations 整集推送。

### 修复

- 库模块（`kmp/lib`、`jvm/lib`、任意 `<x>/lib` product）不再生成 run
  配置——库模块不能运行，不得出现在运行配置列表中；test 配置保留（库
  可测试）。UI 入口对齐官方 JetBrains 插件 producer 行为，不再以
  「CLI 接受」为由提供库模块 run 入口。

- `dependencies` 内的裸单段 artifact（如 `kotlin-stdlib`）现在按
  `bad-dependency` 报警——CLI 实测以 "should contain at least two parts"
  拒绝该形态（CLI v0.14.1 终裁），而此前诊断把 1..=5 段一律当作官方
  shorthand 放行。`group:artifact` 两段简写与完整 GAV 仍然放行。

- 品牌文件图标现在同样覆盖 `project.yaml` 与 `plugin.yaml`：上游
  `AmperIconProvider` 恰好给四类文件名挂 Kotlin Toolchain logo
  （`module.yaml`、`project.yaml`、`plugin.yaml`、
  `*.module-template.yaml`——见 `FileUtilsKt.isAmperFile`），而此前静态
  声明只列了其中两类，打开 `project.yaml` 时显示的是通用 YAML 图标。

- 库模块/未知产品目录与 Kotlin Modules 工具窗现在使用官方 Kotlin
  Toolchain 品牌三角渐变 logo（`icons/brand-file.svg` /
  `icons/brand-cutout.svg`，原样取自上游 `icons/fileType.svg` /
  `icons/cutoutLogo.svg`，Apache-2.0），替换此前复用 run-config
  `kotlin.svg` 资产的自绘紫方块。运行配置类型图标不变。

## [0.1.0] - 2026-12-17

插件首个完整版本（版本 `0.1.0`，插件 id `springeye.kotlin-toolchain`）。

### 新增

- **Toolchain YAML 配置智能**——schema 驱动的补全、结构诊断（unknown-key、missing-product、invalid-product-type、bad-dependency）、hover 文档、catalog（`$libs.*` / `$catalog.*`）与 `//path` 引用跳转、inlay 提示（解析 GAV、product 平台）、catalog 键跨文件重命名。
- **Schema 数据管线**——`scripts/extract_schema_data.py` 从上游 JetBrains/kotlin-toolchain schema 源生成 `src/schema_data.rs` / `src/catalog_data.rs`（hidden 键、废弃枚举、`Since` 门控、`@ProductTypeSpecific` 产品类型门控、内建 catalog 别名），幂等 `--check` 与文档交叉校验工具（`scripts/check_docs_coverage.py`）。
- **运行/测试配置**——从 `project.yaml` / `module.yaml` 导出每模块 `kotlin run` / `kotlin test` 配置，app 产品平台运行目标、Compose Hot-Reload 配置，编辑器与项目视图菜单的快速运行/测试命令。
- **Kotlin Toolchain CLI 集成**——`Build` / `Check` / `Clean` / `Package` / `Publish` / `Convert Project` / `Jaeger` / `Init From Template` / `New Project` / 自定义 `kotlin do` 命令，输出流式写入 IDE；`kotlin build` 输出解析为逐文件编辑器诊断（Show Problems）；控制台 `file:line:col` 链接点击跳转。
- **测试树**——`kotlin test --format=teamcity` 输出解析为测试树（pretty 文本回退），`--include-classes` 选中测试过滤。
- **Kotlin 源码支持**——`.kt` definition/hover 优先走宿主 language server（可选 `code.semantics` 授权），缺失时内置单文件降级；documentIndexer 提供导航边。
- **开源基础**——Apache-2.0 授权与 JetBrains schema 数据披露（NOTICE）、双语文档（英文主版 + `.zh-CN.md`）、社区文件（贡献指南、安全策略、行为准则、模板）与 GitHub Actions CI。

### 修复

- 补全上下文解析感知光标行缩进（缩进 N 处的新键属于比 N 浅的最近祖先）。
- 空/前缀补全请求按前端过滤契约返回完整候选表。
- catalog 别名匹配遵循 Gradle 归一语义（`-`/`_`/`.` 折叠为段分隔符），修复真实工程下 `$libs` 跳转全灭。
- schema 生成器：注解收集（堆叠注解）、`@SchemaDoc` 提取字符串感知括号平衡、pluginInfo 子树按其实际源文件补齐。
