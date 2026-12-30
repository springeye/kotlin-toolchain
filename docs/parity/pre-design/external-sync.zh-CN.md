# 预研设计：外部系统同步、工程模型与构建文件 link/unlink（issue #4）

状态：仅预研设计 —— 其余条目仍 **parity-blocked**，未排期实现。

- 配套预研（issue #3）：[Kotlin/Plugin PSI 与 UAST 编辑功能](psi-editing.zh-CN.md)
- 英文主版本：[external-sync.md](external-sync.md)
- 跟踪 issue：[#4 — Parity tracking: external-system sync, project model, and build-file link/unlink (blocked by host)](https://github.com/springeye/kotlin-toolchain/issues/4)

## 1. 范围与事实基线

本文覆盖 issue #4 的 11 个 P3 parity 项：外部系统同步、工程模型与构建文件
link/unlink。只记录逐项宿主依赖与插件侧设计草案，不包含实现。

本文于 2026-12-30 核对的事实：

- 本插件在 `Cargo.toml` 固定 `openidea-plugin` rev
  `99fed337097be4a73edf4b25b7280c8b8c3fc14c`（稳定版 OpenIDEA v0.1.64，
  WIT 包 `openidea:plugin@1.27.0`），`plugin.toml` 中
  `engines.openidea = "^1.27"`。
- 原始 parity 审计（issue #4）使用 SDK rev
  `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e`（WIT `openidea:plugin@1.24.0`）。
  1.25–1.27 面没有新增外部系统同步管线、构建文件 link/unlink API 或外部系统
  manager（相关新增是 rendered docs、editor tab titles、rename policy、
  call budget、detached tasks、`read-files`、JS/TS 的
  `project-structure.set-script-libraries`）。工程模型贡献 API
  （`project-structure.set`）在 1.24 已存在。
- **部分交付（PR #51，2026-12-22）**：issue #4 评论记录 `project-structure.set`
  路线（上游 `l0ng-ai/openidea#12098` 确认无需新 API）已在 PR #51 实现。当前
  代码 `src/projectstructure.rs` 把 `project.yaml`/`module.yaml` 映射到
  `project-structure.set`：
  - 源根（`<module>/src`、平台变体 `src@<platform>`）、测试根
    （`<module>/test`、`test@<platform>`）、从
    `Project::sdks(kind: "jdk")` 解析的模块 JDK（优先匹配/活跃 SDK，`invalid`
    时剥离 JDK 重试一次）、来自 `settings.jvm.jdk.version` 的 language level、
    模块间依赖（`kind = "module"`、scope/exported）。`libraries`、资源根与
    excluded 保持为空（libraries 按维护者决定 Q10：jar 路径只在构建后存在；
    README/CHANGELOG 已记录偏差）。
  - 自动触发：每个项目首次打开/聚焦配置文件时应用一次（不存在
    `project-opened` 事件，因此用 `file-opened` 配置 glob 与
    `editor-focused` 顶替打开/恢复标签页），以及 project.yaml/module.yaml
    保存后的 2 s 去抖；相同结构本地跳过；另有手动 `kt-sync-structure` 命令
    与 `kotlin-toolchain.sync` 状态栏项（成功/失败文案 + 点击同步）。
  - 这是 issue 评论所称 items 7-8 的**工程结构贡献切片**；完整外部系统同步
    管线、link/unlink、外部系统 manager、通用配置类型与 inspection widget
    按同一 issue 评论仍受宿主阻塞（"Keeping this issue open — link/unlink and
    the full external-system sync pipeline remain host-blocked"）。
- 上游 `l0ng-ai/openidea#12098` 回复（2026-12-22，记录于 issue #4）：工程结构
  路线无需新 API；`project-structure.set`（API 1.24）在内存中贡献内容根、
  模块类型/JDK 设置/库，实时生效，插件卸载时移除，需要 `project.structure`
  + 可信项目。该评论列出 link/unlink 与完整同步管线仍受宿主阻塞。

## 2. 当前 wit 面（1.27.0）提供什么

| 需求 | 1.27.0 证据 | 结论 |
|---|---|---|
| 打开项目文件夹 | `workspace.wit` 的 `open-project(path, new-window)`（含常规信任提示；无需能力） | **EXISTS** |
| 贡献工程结构 | `project-structure.wit` 的 `set`（API 1.24）：`source-roots`、`test-roots`、`resource-roots`、`test-resource-roots`、`excluded`、`libraries`（jar/class 路径、sources、javadocs、scope）、`modules`（`path`、`jdk`、`language-level`、`dependencies` 含 kind module/library、scope、exported）。内存态，需要 `project.structure` + 可信项目；每次调用整体替换；空结构清除；项目外目录、重复库、未知 scope/JDK/依赖会 `invalid`；实时应用到 roots/index/External Libraries/language servers。 | **EXISTS**，但仅工程模型贡献；无同步引擎/生命周期、无模块 product 类型、无平台 fragment 维度、libraries 需已有 jar 路径。 |
| 工程模型重建/同步 API | `workspace.wit`/`project-structure.wit` 除 `set` 外无接口；`build` 接口仅 Maven/Gradle（`dependencies`、`sdks`、`artifacts`、`maven-projects`、`maven-dependencies`、`reload-maven`、`run-maven`）；无 Amper 模型/同步。 | **MISSING** |
| 将构建文件 link/unlink 进现有项目 | 有 `workspace.open-project`（在新窗口打开文件夹）；有 `project.write`/文件编辑与 `project-structure.set`。没有把构建文件链接/解链到现有项目模型或改变项目成员关系/打开策略的 API（`linkToExistingProjectAsync` 无对应物）。 | **MISSING**（打开已覆盖） |
| 同步触发/生命周期事件 | `events.wit`：`file-opened`、`file-saved`、`editor-focused`、`files-changed`（批量 created/modified/removed，支持路径订阅+去抖）、`document-changed`、`project-closed`、`scheduled`、timer（`schedule`）、`window-focused`（API 1.26）、`extensions-changed` 等。没有 `project-opened` 事件类型，也没有同步生命周期钩子（`afterSyncActivity`、`postStartupActivity`、`syncContributor`、`autoSyncFileProvider`）。SDK `EventKind::BuildSynced`（`"build-synced"` JSON `{tool, ok}`）只文档化给 Maven/Gradle 构建同步（`sdk/rust/openidea-plugin/src/types.rs`、`plugins/README.md`），不是 Amper 同步引擎/钩子。 | **MISSING** 同步管线/钩子；事件/timer 只能近似 |
| 面向外部系统的运行配置 | `run.wit` + `exports.wit`：插件自有动态配置（`run-configurations`、`launch-configurations`、`execution-configurations`）、`contributes.runConfigTypes` web 表单、`run.upsert-configuration`、`run.refresh-configurations`。无外部系统通用配置类型。 | **部分**：插件自有配置存在；外部系统通用类型 **MISSING** |
| 外部系统 manager / dependency modifier / Gradle importer | 无外部系统 manager、依赖修改器或构建系统 importer 的接口或 manifest 贡献点；`build` 仅只读 Maven/Gradle。 | **MISSING** |
| 同步状态 UI | `host.wit` 状态项（`set-status-item`、`set-window-status-item`、API 1.14 菜单）与 `[[contributes.statusBar]]` 存在；插件已暴露 `kotlin-toolchain.sync`（`kt-sync-structure`）。无 inspection-widget action provider（`iw.actionProvider`）扩展点。 | **部分**：状态栏/通知存在；inspection widget **MISSING** |
| Kotlin 插件构建系统集成 | manifest 贡献清单（`plugins/README.md`）没有 Kotlin 构建系统集成扩展点（`AmperKotlinBuildSystem*`、`AmperKotlinProjectConfigurator` 等）；WIT 也无此接口。`[[extension-points]]`（API 1.5/1.27）只允许插件声明自己的点，不能挂接宿主外部系统引擎。 | **MISSING** |
| 其他相关 manifest 面 | `projectGenerators`（新建项目向导，API 1.24）、`views`、`menus`、`commands`、`runConfigTypes`、`languageServers`；没有同步 contributor/auto-sync/activity 贡献项。 | 现有点无法表达同步/link 钩子 |

## 3. 功能清单（11 项）、宿主能力依赖与插件侧设计草案

图例：**EXISTS** = 1.27.0 存在且可用于替代或局部实现；**MISSING** = 1.27.0
无此宿主 API。“设计草案”描述缺失能力具备后的插件侧做法，以及已交付的现有
替代。

| # | 官方项 | 宿主能力依赖（1.27.0） | 插件侧设计草案 |
|---|---|---|---|
| 1 | `Amper.SyncProject` —— 运行 Amper 工程同步管线的 IDE 动作 | **MISSING** 外部系统同步/工程模型重建 API（`AmperSyncManager.scheduleSyncWithModal` 无对应物）。EXISTS：`project-structure.set`、`kt-sync-structure` 命令、状态栏项、事件/timer、`process:kotlin`。 | 保留 `kt-sync-structure` 作为插件侧结构重建（YAML → `project-structure.set`，通知结果）。若宿主暴露同步管线/动作，"Sync Project" 命令/菜单调用之；否则插件命令可执行结构重建加可选后台 CLI 刷新/缓存失效。完整 parity（模型重建、索引刷新、同步状态）依赖宿主引擎。 |
| 2 | `Amper.AddFileAsAmperProject` —— 把现有 Amper 构建文件链接进当前项目 | **MISSING** 构建文件链接 API（`linkToExistingProjectAsync` 无对应物）。EXISTS：`workspace.open-project`（打开所在文件夹）、`ui.pick-file`、项目内文件编辑、`project-structure.set`。 | 首选（宿主门禁后）：调用宿主 link API，让 IDE 项目接纳构建文件/文件夹。1.27.0 回退：在选中的 Amper 构建文件或拾取文件上提供命令/菜单 —— 校验 `project.yaml`/`module.yaml`，属于当前项目则更新 `project.yaml modules`（文本编辑）或提示已在项目内，然后重跑 `project-structure.set`；若构建文件在当前项目外，只能对其所在文件夹用 `workspace.open-project`（code-action/编辑规则拒绝项目外路径，需要授权）。该回退不是真正的 IDE link。 |
| 3 | `Amper.RemoveFileAsAmperProject` —— 从项目解链 Amper 构建文件 | **MISSING** 构建文件解链/打开策略 API。EXISTS：`project.yaml` 文本编辑、`project-structure.set`（空结构清除，重跑移除模块）、命令。 | 宿主门禁后：调用 unlink/项目成员 API。1.27.0 回退：在 `project.yaml`/模块上下文提供命令，从 `project.yaml modules` 移除模块引用（或按实测官方语义标记 ignore），并重跑结构贡献；没有宿主 API 时插件无法改变 IDE 的打开策略/外部系统挂载。 |
| 4 | `Amper.ConvertProjectToAmperExperimental`（IDE 模型部分）—— 将现有 JPS/Gradle IDE 工程模型转换为 Amper | **MISSING** 工程模型转换 API（无替换/脱离 IDE 工程模型或读取完整 JPS/Gradle 模型用于转换的 API）。EXISTS：CLI 转换残差已封装为 `kt-convert`（`kotlin tool convert-project`，PR #35）；`build.dependencies`/`sdks`/`artifacts`/`maven-projects` 只读 Maven/Gradle 数据。 | 保留 CLI 转换封装（`kt-convert` log tab）。IDE 模型部分需要宿主转换/脱离钩子；插件侧向导可用现有只读构建数据做提示，但无法替换 IDE 模型。开放选项：若宿主不提供转换，维护者降级为仅保留 CLI 残差。 |
| 5 | `RunSyncQuickFix` —— 触发工程同步的 quick fix | **MISSING** 同步管线触发（且 `code-actions` 不能执行命令；`resolve-code-action` 只允许四类提示 API，其余仅 command/event 可用的 API 仍不可用）。EXISTS：code action/诊断 provider。 | 宿主同步管线具备后，quick fix 触发同步动作/管线（或提供修复打开相关配置并调度同步）。1.27.0 最近替代是带 "Sync again" 命令按钮的通知/状态栏项或 `kt-sync-structure` 命令；code action 本身无法执行同步命令。 |
| 6 | `AmperGenericConfigurationType` —— 通用外部系统运行配置类型 | **MISSING** `run.wit` 中的外部系统配置类型。EXISTS：插件自有动态配置（`run-configurations`/`launch-configurations`/`execution-configurations`）、`contributes.runConfigTypes` web 表单、`run.upsert-configuration`、`run.refresh-configurations`（插件当前导出 9 种类型及按模块配置）。 | 用插件自有运行配置类型/web 表单近似（后端 `kotlin run`/`kotlin task`；沿用现有 `kt-kotlin`/平台类型与命令表单模式）。精确的通用外部系统配置类型（供外部系统集成共享）需要宿主 `run.wit` 扩展。若宿主不提供，可作为维护者降级候选。 |
| 7 | 同步管线 —— 19 `amper.syncContributor`、8 `amper.autoSyncFileProvider`、`afterSyncActivity`、`postStartupActivity`、`AmperSyncProjectAction` | **MISSING** 外部系统同步/工程模型重建 API 与生命周期扩展点。EXISTS：`events`（`file-opened`、`file-saved`、带去抖的 `files-changed`、`editor-focused`、`window-focused`、`project-closed`、`scheduled`、timer）、`tasks`（`begin`/`begin-detached`）、`project-structure.set`。PR #51 部分：首次配置打开/聚焦应用 + 2 s 保存去抖 + `kt-sync-structure` + 状态项；无 `project-opened` 事件、无 contributor/auto-sync/activity 注册表、无权威 Amper 模型同步/`AmperIndex` 集成。 | 保留当前事件驱动替代与纯映射器（`map_structure_with_jdks`）作为模型构建核心。宿主新增同步引擎后，先把内部贡献者实现为 Rust trait（模型构建、状态/通知、Compose 资源、视图刷新），以便 1:1 映射宿主 `syncContributor`/`autoSyncFileProvider`/after-sync/post-startup 钩子；为配置 glob 注册 auto-sync provider；同步工作在 `tasks.begin`/`begin-detached` 下执行，支持取消与失败状态。 |
| 8 | 外部系统集成 —— `externalSystemManager`、`externalSystem.dependencyModifier`、Gradle importer | **MISSING** 外部系统 manager/依赖修改器/importer 扩展点。EXISTS：只读 Maven/Gradle `build` 数据；`project-structure.set` 模块依赖。 | 宿主门禁：宿主提供外部系统 manager API，插件注册 Amper 为外部系统，提供依赖修改器（把模块/库依赖注入 IDE 分析）与 importer 钩子。插件侧在同一个纯 YAML 模型映射器上实现；此前 `project-structure.set` 仍是唯一依赖/模型贡献渠道。这是宿主架构特性，有长期受阻或降级风险。 |
| 9 | Compose 资源同步 contributor | **MISSING** 同步管线/contributor API。EXISTS：`project-structure.set` 资源根（当前为空）、CLI 封装 `ide-integration prepare-compose-resources`（PR #35，经 log tab/process）、`process:kotlin`。 | 同步 API 具备后，实现 contributor：检测模块中的 Compose 资源配置，贡献资源根（宿主模型支持时贡献生成目录），并可在同步任务中可选调用 CLI prepare 步骤。1.27.0 可单独评估把静态资源根映射进 `project-structure.set` 作为已记录近似，但没有同步钩子或生成目录模型。 |
| 10 | Kotlin 模块构建系统集成 —— `AmperKotlinBuildSystemDependencyManager`、`AmperBuildSystemTypeDetector`、`AmperKotlinProjectConfigurator`、`AmperKotlinBuildSystemFacade`、`AmperKotlinApplicationSettings` | **MISSING** Kotlin 插件构建系统集成 API/扩展点。EXISTS：插件自有运行/测试配置与工程结构贡献；没有对接 Kotlin 插件的宿主接口。 | 需要宿主 SDK 扩展点（或 Kotlin 插件集成 API）支持构建系统类型检测、project configurator/facade、dependency manager 与应用设置；插件实现 Amper 适配器。当前用户可见替代（运行/测试配置、结构同步）不覆盖 Kotlin IDE 集成；若宿主不提供扩展点，可能保持 blocked/降级。 |
| 11 | 同步 inspection widget —— `iw.actionProvider` 同步状态/失败 widget | **MISSING** 同步管线 + 宿主 inspection-widget action provider 扩展点。EXISTS：`[[contributes.statusBar]]`、`ui.set-status-item`/`set-window-status-item`（含 API 1.14 菜单）、带命令按钮的通知；插件已显示 `kotlin-toolchain.sync`（状态/失败 + 点击 `kt-sync-structure`）。 | 保留状态栏/通知实现作为已记录替代：pending/synced/failed 文案 + 原因、点击/重试命令，不伪造同步进度。宿主新增 inspection-widget action provider 扩展点后，在同一同步状态模型上注册 widget；真实进度/失败状态仍依赖宿主同步管线。 |

## 4. 设计草案（插件侧）

### 4.1 已交付切片（PR #51）—— 作为模型核心保留

- `src/projectstructure.rs` 是 `project.yaml`/`module.yaml` 读取上的纯映射器
  （`map_structure_with_jdks`）+ 宿主应用包装（`apply_structure` →
  `Project::set_structure`），含本地幂等（`should_apply`/`last_applied`）、
  从 `Project::sdks("jdk")` 解析 JDK，以及主 set 因未知 JDK 被拒时剥离 JDK
  重试一次。
- 触发：`file-saved` 去抖（2 s，`host::schedule` 复用一个 timer id）、首次
  配置文件打开/聚焦（`file-opened` glob + `editor-focused`）、timer 扫描全部
  打开项目、手动 `kt-sync-structure`。
- 状态：`kotlin-toolchain.sync` 状态项与结果通知（自动路径仅失败通知；手动
  路径总是报告结果）。
- 代码/README/CHANGELOG 已记录的有意缺口：libraries 为空（Q10，jar 路径
  构建后才有）、资源/测试资源根与 excluded 为空、平台 fragment 依赖压平、
  无模块 product 类型/维度、无生成目录模型。

### 4.2 宿主同步 API 到位后的架构

1. **同步状态机**（`sync_state`）：按项目根维护 pending/running/succeeded/
   failed、进度/错误与最近一次 generation；由命令/事件驱动，经状态项与
   （未来）inspection widget 展示。同步工作用 `tasks.begin`（60 s 后台预算）
   或 `tasks.begin-detached`（API 1.26，适合长 CLI/同步步骤），并支持显式
   取消清理。
2. **贡献者注册表**：内部 Rust trait 对应官方扩展形态：
   - `sync_contributor`（模型 → 结构贡献/生成资源/视图缓存刷新），
   - `auto_sync_file_provider`（触发同步的项目相对 glob），
   - `after_sync_activity` 与 `post_startup_activity` 钩子。
   1.27.0 下它们接到 `file-saved`/`files-changed` 去抖与
   `editor-focused`/`file-opened` 顶替；宿主 API 门禁满足后改为通过宿主
   扩展点注册。
3. **工程结构贡献**仍是模型写入目标：每次同步成功重写；空贡献按宿主语义
   清除；因为宿主只保存在内存，启动时需重新应用。只有宿主模型真正支持的
   字段才扩展映射器（例如有解析后的 jar 路径/构建状态后可加 libraries；
   可静态推导时加资源根；配置可表达时加 excluded）。
4. **link/unlink**：宿主提供 project link/unlink 后，把
   `Amper.AddFileAsAmperProject`/`Amper.RemoveFileAsAmperProject` 命令
   （菜单/上下文、`ui.pick-file`/`confirm` 提示）接到该 API，然后重新同步
   结构。回退的配置文件编辑保持项目相对、原子，并明确标注为界面快捷方式
   而非宿主成员关系变更。
5. **运行配置**：Kotlin CLI 继续用插件自有 `runConfigTypes`/动态配置
   （`run-configs.rs`）；外部系统通用类型等待 `run.wit` 扩展。
6. **CLI 辅助**：现有 `ide-integration` 转发器（PR #35）只是薄 log-tab 命令；
   宿主同步管线存在后可在同步任务内经 `process:kotlin` 调用。CLI 步骤无需
   超出 `process:kotlin` 的新能力。

## 5. 门禁条件

### 5.1 主门禁（宿主同步/外部系统 API）

- **宿主稳定版**提供：
  - 外部系统同步/工程模型重建 API 与生命周期扩展点（同步 contributor、
    auto-sync file provider、after-sync/post-startup activity、同步项目动作/
    状态）；
  - 将构建文件 link/unlink 进现有项目的 API（成员关系/打开策略）；
  - 外部系统 manager / dependency modifier / importer 钩子；
  - `run.wit` 中的外部系统通用运行配置类型；
  - 同步 inspection widget action provider（或等价宿主扩展点）；
  - 最好还有 `project-opened` 生命周期事件或 post-startup activity，使打开
    触发不必靠 `file-opened` 顶替。
- `Cargo.toml` 中 **SDK pin 升级**到携带新 wit 包的稳定 rev；`plugin.toml`
  的 `engines.openidea` 下限提升到声明该 API 的级别；本地
  `openidea-plugin` CLI 升级且 `openidea-plugin check` 通过（沿用 1.27 升级的
  发布流程纪律）。
- 宿主能力巡检侦测 wit/release 变化并按
  [agent-host-capability-patrol.zh-CN.md](../../agent-host-capability-patrol.zh-CN.md)
  产出对齐计划，对每个 API 选 (a)/(b)/(c)。只有稳定版 + pin 升级门禁都满足
  才派发实现。
- `l0ng-ai/openidea#12098` 已用现有 API 关闭工程结构路线（issue #4 评论，
  2026-12-22）；这**不**解锁 link/unlink、完整同步管线、外部系统 manager、
  通用配置类型或 inspection widget。

### 5.2 按能力簇门禁

| 能力簇 | 项 | 门禁 |
|---|---|---|
| 工程结构重建 | 7（部分） | 已在 1.27.0 交付（PR #51）；剩余表达能力（libraries/jars、平台 fragment、资源根、生成目录）需要宿主模型扩展或单独设计。 |
| 同步管线/生命周期 | 1, 5, 7（其余）, 9, 11 | 宿主同步/工程模型重建 API + 生命周期扩展点；项 5 还需 quick fix 触发同步的途径；项 11 需 inspection widget provider。 |
| 构建文件 link/unlink | 2, 3 | 宿主 link/unlink/项目成员 API。 |
| 工程模型转换 | 4 | 宿主转换 API 或维护者降级为 CLI 残差。 |
| 外部系统 manager/运行配置 | 6, 8 | 宿主外部系统 manager/dependency modifier/importer + `run.wit` 外部系统配置类型；可能是较大宿主设计 → 可能降级。 |
| Kotlin 插件集成 | 10 | 宿主 Kotlin 构建系统集成扩展点（独立宿主/Kotlin 插件设计），否则保持阻塞。 |
| Compose 资源 contributor | 9 | 同步 contributor API；可单独决定是否做静态资源根近似。 |

## 6. 风险与开放问题

- **`project-structure.set` 不是同步引擎**：它是内存态整体替换贡献，不是项目
  成员关系；需要可信项目与 `project.structure`；插件禁用/卸载时移除（需重新
  应用）；任一字段非法（未知 JDK/scope/目录）整次调用被拒；没有同步错误/状态/
  进度模型。不得把 PR #51 切片说成 11 项全部 parity。
- **模型表达能力缺口**：libraries 需要构建后才存在的 jar/class 路径；平台
  fragment 依赖压平为一个模块依赖列表；无模块 product 类型、生成目录、资源根
  推导或 excluded 映射；manifest `libraries` 按 Q10 留空。扩展映射需要宿主
  模型字段或单独设计决定。
- **打开策略 vs 配置编辑**：官方 link/unlink 作用于 IDE 工程模型/打开处理器，
  不只是 `project.yaml` 文本。插件回退编辑不能改变 IDE 认定的项目范围，也不能
  静默编辑当前项目外文件（code action 拒绝项目外路径；命令需要授权/提示）。
  实现任何回退前必须实测官方行为。
- **触发覆盖**：没有 `project-opened` 事件；`file-opened` glob 加
  `editor-focused` 只在聚焦配置文件时覆盖恢复标签页。没有打开 YAML 配置的项目
  依赖 `window-focused`/状态项/命令或保存 timer；可考虑先提出小型聚焦上游请求
  （即使完整同步 API 暂时无望），申请 project-opened 生命周期事件。除事件触发
  外没有定时后台同步。
- **预算与长同步**：命令调用预算默认 5 s，`tasks.begin` 任务续期时可到 60 s；
  多调用工作可用 detached task（`tasks.begin-detached`，API 1.26）。完整项目
  同步可能很久（CLI/模型构建），必须可取消、显示进度，且不在编辑路径阻塞，
  也不在空闲事件中无限制启动进程。
- **事件类型注意**：SDK `EventKind::BuildSynced`（`"build-synced"`）文档化给
  Maven/Gradle 同步 JSON `{tool, ok}`；它不是 Amper 同步钩子，不能假设会为
  本插件的模型同步触发。
- **外部系统 manager / Kotlin 集成规模**：这些是宿主架构特性（Gradle
  importer、Kotlin 插件构建系统 facade、依赖修改器），而非小插件钩子；可能
  长期阻塞或被维护者降级。本预研继续跟踪但不承诺交付。
- **inspection widget**：宿主目前有状态栏项/通知（`kotlin-toolchain.sync` 已
  使用），但没有 inspection-widget action provider；状态栏替代是已记录偏差，
  没有同步管线也无法显示真实同步进度/失败。
- **quick fix 触发同步**：`code-actions` 只返回编辑/数据，惰性 resolve 只允许
  四类 UI 提示调用，没有从 quick fix 执行通用命令的通道。`RunSyncQuickFix`
  parity 需要宿主机制（动作触发或 resolve 期间可调用的同步 API）。
- **需维护者决定的开放问题**：是否先向上游请求 project-opened 事件/同步生命
  周期钩子作为较小的第一步；是否接受用插件自有运行配置类型降级
  `AmperGenericConfigurationType`；`AmperKotlin*` 集成项应无限期跟踪还是
  降级；同步 API 出现前是否值得做静态 Compose 资源根近似。
