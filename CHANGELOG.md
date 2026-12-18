# Changelog

All notable changes to this project are documented in this file. The format
is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

> 中文对照段落在每个小节末尾（Chinese summaries follow each section）.

## [0.1.3] - 2026-12-18

### Added

- **New Project wizard generator (API 1.24)** — a "Kotlin (Toolchain)" entry
  in Welcome / File › New Project › Kotlin that scaffolds a project from any
  of the seven official kotlin-toolchain CLI template forms (JVM CLI, Compose
  Desktop, Compose Android, Ktor Server, Spring Boot, KMP App, KMP Library),
  with the official template contents (verified against the CLI's own
  templates.json resource lists), a JDK picker, and a package field for the
  KMP forms. Declared via the new host `[[contributes.projectGenerators]`
  extension point (OpenIDEA 0.1.61); the generator runs no program and
  derives no capabilities. v1 scope: the KMP App form generates the
  desktopApp + shared + core trio (the official androidApp/iosApp/webApp/
  server modules carry binary launchers, an Xcode project and web assets
  that a text-file generator cannot emit), and the Android forms ship the
  text res/ XMLs without the binary density PNG/WebP launchers.
  Every generated skeleton was verified with `kotlin build` (CLI 0.14.1);
  the official `Platform.wasmJs.kt` needed a one-line interface
  implementation fix that the CLI itself flagged.

### Changed

- **SDK updated to the v0.1.61 stable tag (API 1.24)** — rev
  `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e`, `engines.openidea = "^1.24"`
  (the 0.1.60 host is no longer supported). No 1.24-only wasm API is used;
  the floor is required by the projectGenerators host feature.
  `cargo test` 364 green on the new SDK; the package verifies with the
  v0.1.61 CLI (`pack` includes `generators/kotlin-toolchain.toml`, `check`
  passes without warnings — the Windows cargo-installed CLI 0.1.60 silently
  drops the contribution, use the release CLI or WSL for local packing).

> 中文对照：新增「新建项目向导生成器」（API 1.24）：Welcome / File › New
> Project › Kotlin 下的「Kotlin (Toolchain)」入口，按七种官方模板形态
> 创建工程骨架（内容对照官方 templates.json 资源清单逐字核验），附 JDK
> 选择与 KMP 包名字段；经宿主 0.1.61 新扩展点
> `[[contributes.projectGenerators]]` 声明，不运行程序、零能力授权。v1
> 范围：KMP App 形态生成 desktopApp + shared + core 三模块（官方完整
> 脚手架的 androidApp/iosApp/webApp/server 含二进制图标、Xcode 工程与
> web 资源，超出文本生成器能力）；Android 形态带文本 res XML、不带
> 二进制密度图标。全部骨架经 `kotlin build`（CLI 0.14.1）实测验证；
> 官方 `Platform.wasmJs.kt` 缺一行接口实现，由 CLI 实测抓出并按最小
> 修正修复。SDK 升级到 v0.1.61 stable tag（API 1.24）rev
> `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e`，`engines.openidea = "^1.24"`
> （不再支持 0.1.60 宿主）；wasm 未用任何 1.24-only API，下限由
> projectGenerators 宿主功能决定。新 SDK 上 `cargo test` 364 全绿；
> v0.1.61 CLI 打包核验 `generators/kotlin-toolchain.toml` 在包内且
> `check` 无警告（Windows 侧 cargo 安装的 0.1.60 CLI 会静默丢弃该
> 贡献段——本地打包请用 release CLI 或 WSL）。

## [0.1.2] - 2026-12-18

### Fixed

- **Marketplace compatibility: pin the SDK to the 1.23-era rev** — the
  0.1.1 package was built against SDK rev `07f28f1`, whose wit already
  declares `package openidea:plugin@1.24.0`; the built component was
  rejected by the stable IDE/CLI (v0.1.60, API 1.23) during the registry
  checks. The SDK is now pinned to `fe8cad305` (last commit with 1.23
  wit, 2026-12-14) — no 1.24-only API was in use, so this is a
  zero-behavior change; `cargo test` 364 green and `openidea-plugin
  check` (CLI 0.1.60) passes on the rebuilt component.

> 中文对照：0.1.1 包基于的 SDK rev `07f28f1` 的 wit 已声明
> `package openidea:plugin@1.24.0`，构建出的组件被稳定版 IDE/CLI
> （v0.1.60，API 1.23）在注册表校验中拒绝。现固定 SDK 到
> `fe8cad305`（最后一个 1.23 wit 提交，2026-12-14）——未使用任何
> 1.24-only API，属零行为变化；`cargo test` 364 全绿，重建组件通过
> CLI 0.1.60 的 `openidea-plugin check`。

## [0.1.1] - 2026-12-17

### Added

- **Kotlin Modules tool window, phase two** — the tree now carries IDE node
  icons (`module` / `library`), a toolbar refresh button, double-click opens
  the module's `module.yaml` docked at its `product` line, and app/library
  modules expand lazily to list their `$libs.*` / `$catalog.*` references
  with the catalog-resolved Maven coordinate as the row detail. Expansion
  state persists across renders via host storage; catalog lookups use the
  official Gradle alias folding (`ktor-server-core` matches
  `$libs.ktor.server.core`). Node-level run entries and "select in project
  view" are not provided: the SDK has no per-node action/menu channel, and
  `select_in_project_view` requires a native project view pane the plugin
  does not declare.

> 中文对照：**Kotlin Modules 工具窗阶段二**——树节点带 IDE 图标
> （`module`/`library`），工具栏 refresh 按钮，双击打开模块 `module.yaml`
> 并停靠 `product` 行，应用/库模块可懒加载展开列出 `$libs.*`/`$catalog.*`
> 引用（行尾 detail 为 catalog 解析出的 Maven 坐标）。展开状态经宿主
> storage 跨渲染持久；catalog 查找用官方 Gradle 别名段折叠
> （`ktor-server-core` 匹配 `$libs.ktor.server.core`）。不提供节点级 run
> 入口与「在项目树中定位」：SDK 无节点级 action/菜单通道，
> `select_in_project_view` 需要插件未声明的原生 project view pane。

- **New module from template** — the new `Kotlin Toolchain: New Module From
  Template` command creates a `module.yaml` skeleton from one of the seven
  official template shapes (compose-android, compose-desktop, jvm-cli,
  Kotlin Multiplatform Compose module, Kotlin Multiplatform library,
  ktor-server, spring-boot-kotlin). Pick the shape, pick the target
  directory (starting at the project root), the file is written through the
  project API and opened in the editor. An existing `module.yaml` at the
  target is never overwritten. Skeletons are byte-identical to the upstream
  template files (the app-template variant drops the wizard placeholders
  and project-catalog references a single file cannot rely on).

> 中文对照：**从模板新建模块**——新增命令 `Kotlin Toolchain: New Module From
> Template`：从七个官方模板形态（compose-android、compose-desktop、jvm-cli、
> KMP Compose 模块、KMP library、ktor-server、spring-boot-kotlin）之一生成
> `module.yaml` 骨架。选形态、选目标目录（起始为项目根），文件经 project
> API 写入并在编辑器中打开。目标已有 `module.yaml` 时拒绝覆盖。骨架与上游
> 模板文件逐字节一致（app 模板形态剔除向导占位符与单文件无法依赖的工程
> catalog 引用）。

- **Template refactoring quick-fixes** — the cursor-driven intention set now
  covers the official Amper template refactoring surface: move a section from
  `module.yaml` into an applied template (`Move to template`), inline a
  template section or a single element into every referencing module
  (`Inline template section/element`), and repair dangling `apply` references
  (`Remove template reference`, plus `Fix template reference to …` for the
  nearest existing template within edit distance 2). `*.module-template.yaml`
  files now share the `module.yaml` fix surface (key rename and friends).
  Catalog extraction additionally prefers the Gradle versions catalog with
  the official artifact-alias form and `$libs.*` references, keeping the
  yaml catalog as the fallback.

> 中文对照：**模板重构 quick-fix**——光标动作集补齐官方 Amper 模板重构面：
> 段移入已 apply 的模板（`Move to template`）、模板段/单元素内联到全部引用
> 模块（`Inline template section/element`）、悬空 `apply` 引用修复
> （`Remove template reference`，以及文件名编辑距离 ≤2 的最近似存在模板的
> `Fix template reference to …`）。`*.module-template.yaml` 现共享
> `module.yaml` 的修复面（键 rename 等）。catalog 提取优先写 Gradle 版本
> 目录（官方 artifact 别名形态 + `$libs.*` 引用），yaml catalog 保留为
> 回退形态。

- **Version-upgrade inlay arrows** — when the versions catalog declares the
  same Maven artifact under several keys with different versions, references
  to the outdated key now show an official-shaped `/* 1.0 → 1.1 */` arrow
  instead of the plain GAV (tooltip carries the full coordinate and the key
  holding the newer version). Catalog hints now also build the catalog index
  in a single pass per call instead of re-reading catalog files per
  reference. References inside the `plugins` block keep their GAV hints
  (pinned by a dedicated test).

> 中文对照：**版本升级 inlay 箭头**——版本目录内同一 Maven 构件被多个 key
> 以不同版本声明时，旧版本 key 的引用改显官方形态的 `/* 1.0 → 1.1 */` 箭头
> （tooltip 携带完整坐标与持有新版本的 key 名）。catalog 提示改为每次调用
> 单趟构建索引，不再逐引用重读 catalog 文件。`plugins` 块内引用的 GAV 提示
> 由专门测试钉住。

- **Project tree icons** — `module.yaml` and `*.module-template.yaml` files
  show the upstream Kotlin Toolchain logo (JetBrains, Apache-2.0), and every
  module directory shows the platform icon of its run configuration type
  (Android / iOS / JVM / …; library and unknown products keep the generic
  Kotlin icon). Pushed through the host's API 1.8 file-icon decorations on
  activation and on configuration-file changes.

> 中文对照：**项目树图标**——`module.yaml` 与 `*.module-template.yaml` 文件
> 显示上游 Kotlin Toolchain logo（JetBrains，Apache-2.0）；每个模块目录显示
> 其运行配置类型对应的平台图标（Android / iOS / JVM / …，库模块与未知
> product 保持通用 Kotlin 图标）。激活与配置文件变化时经宿主 API 1.8
> file-icon decorations 整集推送。

### Fixed

- Library modules (`kmp/lib`, `jvm/lib`, any `<x>/lib` product) no longer
  get run configurations: they cannot be run, so they must not appear in
  the run configurations list. Test configurations are kept (libraries
  remain testable). UI entry points now follow the official JetBrains
  plugin producer behavior instead of raw CLI acceptance.

> 中文对照：库模块（`kmp/lib`、`jvm/lib`、任意 `<x>/lib` product）不再生成
> run 配置——库模块不能运行，不得出现在运行配置列表中；test 配置保留（库
> 可测试）。UI 入口对齐官方 JetBrains 插件 producer 行为，不再以「CLI 接受」
> 为由提供库模块 run 入口。

- A bare single-segment artifact in `dependencies` (e.g. `kotlin-stdlib`) is now
  flagged as `bad-dependency`: the CLI rejects it with "should contain at
  least two parts" (verified against CLI v0.14.1), but the diagnostics
  accepted 1..=5 segments as official shorthand. `group:artifact` shorthand
  and full GAVs remain accepted.

> 中文对照：`dependencies` 内的裸单段 artifact（如 `kotlin-stdlib`）现在按
> `bad-dependency` 报警——CLI 实测以 "should contain at least two parts"
> 拒绝该形态（CLI v0.14.1 终裁），而此前诊断把 1..=5 段一律当作官方
> shorthand 放行。`group:artifact` 两段简写与完整 GAV 仍然放行。

- The brand file icon now also covers `project.yaml` and `plugin.yaml`:
  the upstream `AmperIconProvider` marks exactly four file-name shapes
  with the Kotlin Toolchain logo (`module.yaml`, `project.yaml`,
  `plugin.yaml`, `*.module-template.yaml` — `FileUtilsKt.isAmperFile`),
  but the static declaration listed only two of them, so `project.yaml`
  opened with the generic YAML icon.

> 中文对照：品牌文件图标现在同样覆盖 `project.yaml` 与 `plugin.yaml`：
> 上游 `AmperIconProvider` 恰好给四类文件名挂 Kotlin Toolchain logo
> （`module.yaml`、`project.yaml`、`plugin.yaml`、`*.module-template.yaml`
> ——见 `FileUtilsKt.isAmperFile`），而此前静态声明只列了其中两类，
> 打开 `project.yaml` 时显示的是通用 YAML 图标。

- Library/unknown-product module directories and the Kotlin Modules tool
  window now use the official Kotlin Toolchain brand triangle logo
  (`icons/brand-file.svg` / `icons/brand-cutout.svg`, taken verbatim from
  the upstream `icons/fileType.svg` / `icons/cutoutLogo.svg`, Apache-2.0)
  instead of the hand-drawn purple square that reused the run-config
  `kotlin.svg` asset. The run-configuration type icon is unchanged.

> 中文对照：库模块/未知产品目录与 Kotlin Modules 工具窗现在使用官方
> Kotlin Toolchain 品牌三角渐变 logo（`icons/brand-file.svg` /
> `icons/brand-cutout.svg`，原样取自上游 `icons/fileType.svg` /
> `icons/cutoutLogo.svg`，Apache-2.0），替换此前复用 run-config
> `kotlin.svg` 资产的自绘紫方块。运行配置类型图标不变。

## [0.1.0] - 2026-12-17

First complete release of the plugin (version `0.1.0`, plugin id
`springeye.kotlin-toolchain`).

### Added

- **Config intelligence for Toolchain YAML** — schema-driven completion,
  structural diagnostics (unknown-key, missing-product, invalid-product-type,
  bad-dependency), hover documentation, go-to-definition for catalog
  (`$libs.*` / `$catalog.*`) and `//path` references, inlay hints (resolved
  GAV, product platforms), and cross-file catalog key rename.
- **Schema data pipeline** — `scripts/extract_schema_data.py` generates
  `src/schema_data.rs` / `src/catalog_data.rs` from the upstream
  JetBrains/kotlin-toolchain schema sources (hidden keys, deprecated enums,
  `Since` gating, `@ProductTypeSpecific` product-type gating, built-in
  catalog aliases), with an idempotent `--check` and a documentation
  cross-check tool (`scripts/check_docs_coverage.py`).
- **Run/test configurations** — per-module `kotlin run` / `kotlin test`
  configurations exported from `project.yaml` / `module.yaml`, platform run
  targets for app products, Compose Hot-Reload entries, and quick
  run/test commands from editor and project-view menus.
- **Kotlin Toolchain CLI integration** — `Build` / `Check` / `Clean` /
  `Package` / `Publish` / `Convert Project` / `Jaeger` / `Init From
  Template` / `New Project` / custom `kotlin do` commands, streamed into the
  IDE output; `kotlin build` output parsed into per-file editor diagnostics
  (Show Problems); `file:line:col` console links open the location.
- **Test tree** — `kotlin test --format=teamcity` output parsed into a test
  tree (pretty-text fallback), with selected-test filtering via
  `--include-classes`.
- **Kotlin source support** — `.kt` definition/hover via the host language
  server when available (optional `code.semantics` grant), with a built-in
  single-file fallback; document indexer contributing navigation edges.
- **Open-source foundation** — Apache-2.0 license with JetBrains schema-data
  attribution (NOTICE), bilingual documentation (English primary +
  `.zh-CN.md`), community files (contributing, security, code of conduct,
  templates), and GitHub Actions CI.

### Fixed

- Completion context resolution is cursor-indent aware (a new key at
  indentation N belongs to the nearest ancestor shallower than N).
- Empty/prefix completion requests return the full candidate list per the
  frontend filtering contract.
- Catalog alias matching follows Gradle normalization semantics
  (`-`/`_`/`.` fold into segment separators), fixing `$libs` navigation
  against real-world catalogs.
- The schema generator: annotation collection (stacked annotations),
  `@SchemaDoc` extraction with string-aware parenthesis balancing,
  pluginInfo subtree from its actual source file.

---

## [0.1.0] - 2026-12-17（中文对照）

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
