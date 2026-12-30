# 预研设计：Kotlin/Plugin PSI 与 UAST 编辑功能（issue #3）

状态：仅预研设计 —— **parity-blocked**，未排期实现。

- 配套预研（issue #4）：[外部系统同步与构建文件 link/unlink](external-sync.zh-CN.md)
- 英文主版本：[psi-editing.md](psi-editing.md)
- 跟踪 issue：[#3 — Parity tracking: Kotlin/Plugin PSI/UAST-dependent editor features (blocked by host)](https://github.com/springeye/kotlin-toolchain/issues/3)

## 1. 范围与事实基线

本文覆盖 issue #3 中的 30 个 P3 parity 项（Kotlin/Plugin PSI、UAST、编译器
诊断与符号解析）。本文只记录逐项宿主依赖与插件侧设计草案，不包含实现。

本文于 2026-12-30 核对的事实：

- 本插件在 `Cargo.toml` 固定 `openidea-plugin` rev
  `99fed337097be4a73edf4b25b7280c8b8c3fc14c`（稳定版 OpenIDEA v0.1.64，
  WIT 包 `openidea:plugin@1.27.0`），`plugin.toml` 中
  `engines.openidea = "^1.27"`。
- 下文 WIT 证据来自对应 SDK 树的 `sdk/rust/openidea-plugin/wit/*.wit`
  （`l0ng-ai/openidea`）。原始 parity 审计（issue #3）使用 SDK rev
  `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e`（WIT `openidea:plugin@1.24.0`）；
  1.25–1.27 的新增内容（rendered docs、editor tab titles、rename policy、
  editor syntax context、call budget、detached tasks、`read-files`、
  `project-structure.set-script-libraries` 等）**没有**新增 Kotlin
  PSI/UAST、编译器诊断或插件 schema 模型 API。30 项在 1.27.0 上仍全部受阻。
- issue #3 2026-12-22 评论记录的宿主裁定：宿主维护者明确拒绝通用类 PSI API
  （不愿再做一套 Kotlin 前端；kotlin-lsp 是独立路线）。登记的替代路线
  **P4**（插件内 tree-sitter Kotlin 离线解析 + `documentIndexers`）仅作评估，
  未排期。后续如有必要，可把针对单点的 LSP 查询作为小型、聚焦的上游请求提出。
- issue #3 进度评论同样记录 0/30 项已完成；此前已实现的 P1/P2/P3 批次未触及
  这些行。

## 2. 当前 wit 面（1.27.0）提供什么

当前 WIT 有**文本编辑、诊断与索引通道**，但没有 Kotlin 前端模型。以下通道
今天可用，并决定了每个设计的边界：

| 通道 | 1.27.0 实际能力 | **不提供**什么 |
|---|---|---|
| `providers.wit`（`[[contributes.providers]]`） | 按声明语言提供文档全文+版本、`completion`、`code-actions`（文本 `file-edit`、惰性 `data` + `resolve-code-action`，解析时允许 `ui.pick`/`pick-many`/`input`/`confirm`）、`definition`、`hover`、`inlay-hints`、`rename`、`line-markers` 等。编辑路径预算约 50 ms 软超时 / 500 ms 硬超时。 | 无 AST/PSI/UAST 模型、无类型或符号解析、无编译器诊断、无 quickfix contributor 注册机制、无意向菜单注册通道（只有自由字符串 `kind` 如 `quickfix`/`refactor`）。 |
| `file-actions.wit` + `file_actions` world（`src/lib.rs` 已注册） | 原子 quick fix/refactor：`create`（自动补父目录）、`rename`、`delete` + 文本 `edits`；惰性 `resolve` 支持同样的四类提示；路径必须位于项目内。 | 无 PSI 重写器，无语义校验。 |
| `diagnostics.wit` | `diagnostics-provider.diagnostics(doc)` 检查已声明语言的未保存文档文本（编辑路径预算、不能提示、最多 5,000 条）；`diagnostics.publish` 发布手工诊断。Kotlin 诊断已在 `plugin.toml` 声明，由语法级 `src/kotlinnav.rs::check_kotlin` 提供。 | 无 Kotlin 编译器诊断流、无插件 schema 构建问题流；provider 调用期间无法做跨文件类型解析。 |
| `host.wit` `language-servers`（API 1.9 / 1.21） | 在 `code.semantics` + 可信项目下，对**正在运行**的 IDE language server 做只读语义查询：`definition`、`type-definition`、`implementations`、`references`、`hover-info`、`document-symbols`。`request`/`notify` 代理已声明 server 自己的方法。 | 仅点查询；无编译器诊断、无类型成员/注解/参数模型、无 quick fix、无插件 Kotlin 模型；不会为本次调用启动 server；受限或未信任项目被拒绝。 |
| `workspace.wit` `project.symbols` | 基于宿主当前内存索引的只读模糊符号搜索（`project.read`）；索引未完成时可能不完整；range 基于已索引文本，未必反映未保存编辑；排除外部内容根。 | 仅符号搜索；无注解/参数/类型定义、无任务图、无插件设置/任务模型。 |
| `indexing.wit` `document-indexer` | 宿主维护跨文件图（`definitions`、`references`、`aliases`、`markers`），驱动 Go to Declaration、Find Usages 与 Rename；宿主在后台批次调用 `index`。本插件已为 YAML/TOML 声明（`src/indexer.rs`）。 | 仅语法级符号/range 数据；无语义模型或修复。 |
| `language-features.wit` | 为已声明语言提供 `document-symbols`、`folding`、`code-lenses`、`gutter-actions`、`document-links`、`implementation`、`type-definition` 等。 | 无 AST/类型/编译器模型。 |
| `syntax-decorations.wit` | 宿主只把编辑器已有语法树的有限切片（节点名、range、父子）发给插件用于前景色标记；文档明确节点名跨解析器不稳定。 | 不是查询/编辑 API，不能解析类型或跳转声明。 |
| `exports.wit` `syntax-provider` | 插件自定义语言的高亮/大纲/折叠（`world plugin-syntax`）。 | Kotlin 是宿主语言，这不是 Kotlin 前端。 |

可供 P4/文本级回退或未来模型适配器复用的现有插件资产（目前都是文本启发式，
非权威模型）：

- `src/kotlinnav.rs`：Kotlin 词法、语法诊断（`check_kotlin`）、启发式声明、
  引用与 hover。
- `src/plugincompletion.rs`：`@TaskAction` 函数/参数、声明任务名、action tag
  与 plugin.yaml 补全的文本扫描器。
- `src/pluginschema.rs`：文本级 `plugin.yaml` 检查、task-action tag 校验
  （`MissingTaskActionType`/`InvalidTaskActionType` 文案）、折叠。
- `src/mainclass.rs`：带缓存的启发式 Kotlin/Java main 类索引。
- `src/indexer.rs`：现有 document-indexer 导出。

1.27.0 缺少的能力（精确阻塞项分组）：

- **K-PSI**：Kotlin PSI/UAST 模型（类、接口、函数、参数、注解、import、
  可见性修饰符、const 属性）+ 安全的 PSI 注解/修饰符/类重写。
- **P-UAST**：Kotlin/plugin.yaml 插件 schema 模型（设置类型、task action、
  command、注解、默认值、用户类型）。
- **K-COMP**：Kotlin 编译器诊断与符号解析（未解析引用 → 依赖坐标；const
  求值；插件 schema 的 Kotlin 构建问题）。
- **T-GRAPH**：插件任务依赖图、任务输入/输出/生成目录。
- **SETTINGS-REG**：设置类型注册表编辑与 entrypoint 模型。

## 3. 功能清单（30 项）、宿主能力依赖与插件侧设计草案

依赖列图例：**EXISTS** = 1.27.0 已有通道承载该部分；**MISSING** = 1.27.0
无此 API。插件侧列描述能力具备后的目标实现（或明确标注的有限文本级近似）。
所有编辑仍通过现有 `providers.code-actions` / `file-actions` 文本编辑通道
（除非未来宿主 API 另有提供），插件侧编辑无需新的编辑 API。宿主没有独立的
意向菜单注册通道，因此所有 intention 以 code action 形式出现。

| # | 官方项 | 宿主能力依赖（1.27.0） | 插件侧设计草案 |
|---|---|---|---|
| 1 | `AmperSetConfigurableClassAsSettings` | **MISSING** K-PSI + SETTINGS-REG。EXISTS：声明 Kotlin `code-actions` provider kind 后可用文本编辑。需 PSI 识别类/设置结构，需设置注册表模型决定注册修改。 | 在 `.kt` 类声明上的 code action：通过 PSI 适配器校验 Kotlin 类/接口形态与已有注解，按实测官方行为计算注册修改（注解和/或注册配置），作为一个动作应用文本编辑。无 PSI 时 P4 只能做明确标注的文本启发式。 |
| 2 | `AmperAddDependencyQuickFix` | **MISSING** K-COMP（未解析符号诊断 + 符号解析）。EXISTS：插件侧 catalog/module 知识与 `module.yaml` 多文件编辑。 | 在未解析引用编译器诊断上，经宿主符号模型把符号解析为 FQN/坐标；映射到 catalog/module/内置坐标；生成惰性 code action，向所属模块 `module.yaml` 添加依赖（复用 catalog 替换辅助逻辑）。不靠源码文本猜测。 |
| 3 | `AddParameterToTaskActionFix` | **MISSING** P-UAST（+ Kotlin PSI）。EXISTS：`src/plugincompletion.rs` 的 `@TaskAction` 参数文本扫描；Kotlin/YAML 文本编辑。 | 以插件 schema 诊断锚定的 quick fix：通过插件/Kotlin 模型定位 task action 函数与缺失参数；在 Kotlin 声明插入参数（含必要 `@Input`/`@Output` 注解与 import），需要时同步修改 `params`；单个惰性动作完成。 |
| 4 | `AddPropertyToConfigurableInterfaceFix` | **MISSING** K-PSI + 插件设置类型模型。EXISTS：文本编辑。 | 未知属性诊断上的 quick fix：经 PSI 找到 `@Configurable` 接口声明，在正确声明 range 插入缺失属性（类型/注解/import）；类型不明确时用惰性动作让用户选择。 |
| 5 | `AmperAddTaskActionToFileCommand` | **MISSING** P-UAST 任务模型。EXISTS：plugin.yaml 文本编辑与启发式 action 扫描器。 | 在 plugin.yaml 文件 command/task 上的 action：用插件模型推导合法 task-action 函数/tag，编辑 `plugin.yaml` 引用之，并在需要时经 `file-actions` 创建或更新 Kotlin 声明。 |
| 6 | `AmperCreateFileForTaskActionCommand` | **MISSING** P-UAST。EXISTS：`file_actions` create + code-action 编辑。 | 惰性 file action：解析阶段用 `ui.pick`/`input` 选包/模块/类，以 `FileOperation::Create` 创建 Kotlin 文件，并在同一 workspace edit 中加 plugin.yaml 引用；签名来自插件任务模型而非文本猜测。 |
| 7 | `CreateTaskActionQuickFix` | **MISSING** P-UAST。EXISTS：`file-actions`、YAML/Kotlin 文本编辑。 | 从缺失 task action 诊断出发，提供模型推导的候选，或创建新的 `@TaskAction` 函数/文件；通过惰性 `file-actions` resolve 让用户先选目标再写文件。 |
| 8 | `SetTaskActionQuickFix` | **MISSING** P-UAST task-action 模型（候选校验/参数）。EXISTS：`tasks.<name>.action` 的 YAML tag 文本编辑（同现有 task-action 诊断/折叠做法）。 | 从插件模型列出合法 task-action qname 作为 code action，经 YAML 文本编辑替换 `!qname` tag/action 值。需要插件模型校验 action 签名与参数兼容性。 |
| 9 | `AmperSetMainMethodAsEntrypoint` | **MISSING** K-PSI/UAST + entrypoint 模型。EXISTS：`src/mainclass.rs` 启发式 main 检测与 code-action 编辑；无意向菜单。 | Kotlin `fun main`（或 Java main）上的 code action：PSI 确认规范 main 签名；按项目模型计算 entrypoint 修改（具体目标需在实现前对官方插件/CLI 实测），经 code-actions 应用。启发式索引只保留给补全使用。 |
| 10 | `MakeConfigurablePublic` | **MISSING** K-PSI。EXISTS：文本编辑。 | 可配置类上的修饰符 quick fix：PSI 定位声明/修饰符列表，按官方规则插入或替换可见性修饰符（`public`/去掉 `private`/`internal`），一次文本编辑完成。 |
| 11 | `ConvertConfigurableToInterfaceFix` | **MISSING** K-PSI（class→interface 重写）。EXISTS：文本编辑。 | 经 PSI 将声明从 class 重写为 interface：按官方转换替换类头、转换成员/属性、保留 import/格式；以带预览的惰性 refactor code action 暴露。需要真正的 Kotlin 重写器，而非正则补丁。 |
| 12 | `SetTaskActionCommand` | **MISSING** P-UAST。EXISTS：YAML 文本编辑。 | plugin.yaml task action 上的嵌套 quick fix：用模型校验后的 action 数据写入或修改 command/task-action 名称，应用为 YAML 文本编辑。 |
| 13 | `AmperAddConfigurableAnnotationQuickFix` | **MISSING** K-PSI（注解插入 + import）。EXISTS：同文件多编辑 code action。 | 在被用作设置类型的 Kotlin 类上的 code action：在类头插入 configurable 注解并在同一个 `file-edit` 中添加 import；PSI 定位注解目标/import 区并避免重复。 |
| 14 | `AddInputOutputToParameterFixFactory` | **MISSING** P-UAST 注解。EXISTS：Kotlin 文本编辑。 | 插件 schema 诊断上的 quick fix：为匹配的 task-action 参数添加 `@Input`/`@Output`（及 import）；由模型决定需要哪个注解及哪个参数缺失。 |
| 15 | `InvalidTaskActionTypeQuickFixFactory` | **MISSING** P-UAST（权威 action type 模型）。EXISTS：`src/pluginschema.rs` 文本级 `invalid-task-action-type` 诊断与启发式 `@TaskAction` 扫描。 | quick fix 用模型中的合法 task-action qname 替换无效 tag，或通过 `file-actions` 提供创建缺失实现；应用为 YAML tag 编辑。 |
| 16 | `RemoveInputOutputAnnotationFixFactory` | **MISSING** P-UAST 注解 + Kotlin PSI。EXISTS：文本编辑。 | quick fix 从匹配的 task-action 函数/参数移除 `@Input`/`@Output`；PSI 确认注解属于诊断对应声明，import 不再使用时一并移除。 |
| 17 | `RemoveInputOutputAnnotationFromParameterFixFactory` | **MISSING** P-UAST + Kotlin PSI。EXISTS：文本编辑。 | 同 #16，但限定于诊断/模型识别的单个参数，参数位置来自 PSI。 |
| 18 | `RemoveRedundantNullFixFactory` | **MISSING** P-UAST 插件 schema Kotlin 默认值模型。EXISTS：Kotlin 文本编辑。 | schema Kotlin 声明上冗余 null 诊断的 quick fix：模型确认默认值冗余后移除 `= null`（并清理未用 import）。 |
| 19 | `UnknownPropertyInUserTypeFactory` | **MISSING** P-UAST 用户类型模型 + Kotlin PSI。EXISTS：YAML/Kotlin 文本编辑。 | 未知属性诊断上的 quick fix：删除/重命名 YAML key，或向用户类型接口添加缺失属性（PSI 插入）；两者都合法时通过惰性 resolve 同时提供。需要用户类型成员查询。 |
| 20 | `AmperPluginQuickFixContributor` | **MISSING** P-UAST 模型 + 插件构建问题源。EXISTS：`code-actions`/`file-actions` 是 quick fix 的宿主端口（无构建问题注册器）；`src/pluginschema.rs` 已有离线 plugin.yaml 诊断。 | 把 plugin.yaml 构建问题路由进我们的 `code-actions` provider：把官方问题 ID 映射到 action builder，离线检查覆盖不到的问题通过 `diagnostics.publish` 发布。contributor 本身等价于我们的 provider 分发；权威问题仍需插件模型。 |
| 21 | `AmperKotlinQuickFixContributor` | **MISSING** K-COMP（编译器诊断 + PSI）。EXISTS：Kotlin 诊断 provider 接收文本（`check_kotlin`），code-actions 通道存在。 | 宿主暴露编译器诊断后，将 Kotlin 编译器诊断映射为 code action；无 PSI/编译器 quick-fix 数据时未知修复无法提供。P4 只能做语法级修复（明确标注近似）。 |
| 22 | `UnknownPropertyInUserControlledType` | **MISSING** P-UAST 设置类型模型。EXISTS：YAML 文档上的 diagnostics provider；缓存/事件基础设施。 | diagnostics provider 用后台任务构建的 Kotlin 设置类型成员缓存索引检查 YAML 属性；忽略已声明 schema key 与已知 shorthand；发出官方 ID/文案。需要跨文件类型查询。 |
| 23 | `ConstInitPropertyIsNotFullyResolved` | **MISSING** K-COMP（const 求值）。EXISTS：文本诊断/分析。 | 对 plugin/command 引用的无法完全解析的 `const` 初始化器发诊断；经 Kotlin 模型/编译器分析求值。纯文本分析难以可靠区分常量；可选 CLI oracle 只是有限回退，不是 parity。 |
| 24 | `PluginMissingSchemaClass` | **MISSING** P-UAST Kotlin 插件模型。EXISTS：plugin.yaml 诊断 provider 与文本检查。 | 在插件模型构建时解析 `schemaClass`/plugin-info 类引用（包 + 类索引）；类缺失时发出官方诊断。 |
| 25 | `PluginInvalidSchemaClass` | **MISSING** P-UAST Kotlin 插件模型。EXISTS：plugin.yaml 诊断 provider。 | 按官方规则校验已解析 schema 类的形态（kind/可见性/注解/成员）；用实测文案/range 发出官方诊断。 |
| 26 | `TaskDependencyLoop` | **MISSING** T-GRAPH。EXISTS：diagnostics provider、`kotlin show tasks` CLI 输出适配（仅名称）。 | 从插件/任务模型构建任务依赖图；DFS/SCC 检测环；在任务位置发出带环路径的诊断。CLI `show tasks` 列表不是完整图模型。 |
| 27 | `TaskOutputProducedByMultipleTasks` | **MISSING** T-GRAPH。EXISTS：diagnostics provider。 | 从任务模型聚合声明输出/生成目录；在任务声明上报告重复生产者。 |
| 28 | `UndeclaredGeneratedDirectoryOutput` | **MISSING** T-GRAPH。EXISTS：diagnostics provider。 | 将生成目录声明与模型中的任务输出比较；在声明处发出官方诊断。 |
| 29 | `UnproducedInputInBuildDirectory` | **MISSING** T-GRAPH。EXISTS：diagnostics provider。 | 用模型中的任务生产者检查构建目录输入；报告无任务生产的输入。 |
| 30 | `KotlinSchemaBuildProblem` | **MISSING** K-COMP + 插件 schema Kotlin 分析（36 个嵌套诊断：`CyclicClassReference`、`DefaultsInvalid*` ×7、`Forbidden*` ×20、`MustBePublic`、`NotInterface`、`TaskAction*` ×6、`Type*` ×3）。 | 将宿主/编译器的插件 schema 分析结果以官方 ID 与实测文案经 diagnostics provider 发出。P4 文本扫描也许能覆盖少数简单检查，但不得声称 parity；真正的分析器属于 Kotlin 前端，不应塞进 wasm 插件。 |

## 4. 设计草案（插件侧）

### 4.1 通道方案

**编辑机制**不需要新的宿主能力：

- 在 `plugin.toml` 现有 Kotlin provider 声明（`languages = ["kotlin"]`）中
  增加 `code-actions`（与 `definition`/`diagnostics` 并列）；复用已注册的
  `file_actions` world 做创建/重命名/删除。
- 检查/诊断走现有 Kotlin `diagnostics` provider；非 provider 结果在合适场景
  用 `diagnostics.publish` 发布。只编辑项目内文件；VCS/控制文件由宿主拒绝。
- 多文件修复保持原子性；选择与预览用 `code-action.data` +
  `resolve-code-action`（或 `file-actions.resolve`）。提示仅限文档化的四类
  （`ui.pick`、`ui.pick-many`、`ui.input`、`ui.confirm`），且只在 resolve 阶段。
- 宿主没有独立的意向菜单注册通道；所有 UAST intention 以 code action 出现
  （与早期 parity 批次同样的已记录偏差）。

### 4.2 分层架构

建议的模块划分（本预研不写代码）：

1. **模型接口**（`kotlin_model`）：只读 trait，暴露 Kotlin 声明（包、import、
   类/接口、修饰符、注解、函数、参数、属性、const 初始化器）与插件声明
   （设置类型、task action、command、任务图）。适配器：
   - *宿主 PSI/UAST 适配器* —— 主路线，仅当宿主 API 门禁满足后可用。
   - *LSP 点查询适配器* —— 可选证据来源：Kotlin LSP 正在运行、
     `code.semantics` 已授权、项目可信时，用
     `language-servers.definition/references/hover-info/document-symbols`。
     点查询可补充导航，但无法提供类型成员、编译器诊断或任务图。
   - *P4 回退* —— 插件内 tree-sitter Kotlin 解析（或现有文本扫描器）+
     `document-indexer`/`workspace.symbols` 数据。明确是近似方案，绝不冒充
     权威 PSI。
2. **模型缓存**：在后台工作（`tasks.begin` / `tasks.begin-detached`）构建
   插件模型，按项目根 + `Project::generation` + 文件版本建键；在
   `file-opened`/`file-saved`/`files-changed`/`editor-focused` 时失效。
   编辑路径 provider（50 ms 软超时）只读缓存，不做文件扫描或启动进程。
3. **规则层**：按能力簇（K-PSI 编辑、P-UAST 插件模型、K-COMP/编译器、
   T-GRAPH）组织的诊断与 quick fix builder。每条规则把模型事实映射为官方
   诊断 ID/文案/range，返回现有 `Diagnostic`、`code-action` 或 `file-action`
   数据。实现前必须实测官方插件/CLI 的文案与 ID。
4. **验证设施**：基于固定 Kotlin/plugin.yaml 夹具的纯模型/规则测试；mock
   host 接线测试覆盖 provider 分发、惰性 resolve、提示路径与编辑应用；单元
   测试不依赖真实宿主。

### 4.3 P4 评估路线（未排期）

如果维护者安排 P4 评估，保持为有限 spike：

- 测量把 tree-sitter Kotlin 语法加入 wasm32-wasip2 构建的成本（二进制大小、
  编译成本、运行时性能），并与 `src/kotlinnav.rs` /
  `src/plugincompletion.rs` 现有手写词法/解析对比。
- 只原型化语法级置信度高、编辑小且可逆的规则（例如 task-action tag 的候选
  校验、由解析器节点确认的注解/属性插入），并明确标注“近似”。
- 跨文件导航优先用 `document-indexer` 与宿主 `workspace.project.symbols`，
  不要重复造项目索引。
- spike 中不尝试类型解析、编译器诊断、const 求值或完整任务图 parity；记录
  剩余缺口。

## 5. 门禁条件

### 5.1 主门禁（权威模型）

- **宿主稳定版**发布插件可访问的 Kotlin/插件模型 API。建议形态（1.27.0 中
  不存在，命名由宿主决定）：
  - 只读 Kotlin PSI/UAST 查询（类/接口/函数/参数/注解/import/const 初始化
    器）以及插件 schema/task/settings 模型查询；
  - Kotlin 符号解析或编译器诊断及插件 schema 构建问题流；
  - 任务图/任务输入输出模型；
  - PSI 安全重写的编辑方案（若宿主校验/定位文本编辑，文本编辑即可接受）。
- `Cargo.toml` 中的 **SDK pin 升级**到携带新 wit 包的稳定 rev；
  `plugin.toml` 的 `engines.openidea` 下限提升到声明该 API 的 API 级别；
  本地 `openidea-plugin` CLI 同步升级且 `openidea-plugin check` 通过。
- 宿主能力巡检侦测到 wit/release 变化，并按
  [agent-host-capability-patrol.zh-CN.md](../../agent-host-capability-patrol.zh-CN.md)
  产出逐 API 判定（(a) 当前 pin 可做 / (b) 需升级 SDK pin / (c) 不适用）的
  对齐计划。只有稳定版 + pin 升级门禁都满足才派发实现。
- 上游状态提示：通用类 PSI API 请求已于 2026-12-22 被拒（issue #3 评论）。
  在新上游决定或聚焦请求被接受前，此门禁预计保持关闭。

### 5.2 按能力簇门禁

| 能力簇 | 项 | 门禁 |
|---|---|---|
| K-PSI 编辑 | 1, 3, 4, 9, 10, 11, 13, 14–17（配合 P-UAST）, 18 | Kotlin PSI/UAST 读模型 + 安全重写/注解 import 支持（3/14–17 还需 P-UAST 注解）。 |
| P-UAST 插件模型 | 3, 5–8, 12, 14–20, 22, 24, 25 | 宿主提供插件 schema/task/settings/用户类型模型（或官方支持的插件前端）。 |
| K-COMP / 编译器 | 2, 21, 23, 30 | Kotlin 编译器诊断/符号解析/const 求值与插件 schema Kotlin 分析流。 |
| T-GRAPH | 26–29 | 含任务、依赖、输入、输出与生成目录的任务图模型。 |
| SETTINGS-REG / entrypoint | 1, 9 | 设置注册表编辑模型与项目 entrypoint 模型。 |

### 5.3 P4 门禁

- 维护者明确决定排期 issue #3 中的评估 spike（目前仅评估、未排期）。
- 实现前约定验收标准：wasm 大小/延迟预算、误报上限、明确近似标注，以及
  语法级解析无法覆盖项的书面清单。

## 6. 风险与开放问题

- **上游可得性**：宿主维护者拒绝通用 PSI API；权威模型门禁可能长期关闭。
  P4 无法提供类型解析、编译器诊断或任务图，P4 产出只能定位为近似而非 parity。
- **编辑安全**：基于正则/启发式 Kotlin 解析的文本编辑可能破坏用户代码
  （可见性修改、class→interface 重写、import、注解匹配）。规则必须要求无歧义
  匹配，优先惰性 resolve/预览，证据不足时绝不做破坏性重写。
- **编辑路径预算**：所有 `providers` 调用约 50 ms 软 / 500 ms 硬超时，
  `diagnostics-provider` 使用同一编辑器预算。跨文件插件模型必须缓存并由事件
  失效；编辑路径不得编译或启动进程。`tasks.begin` 只帮助 command/event，不
  帮助编辑器 provider。
- **LSP 点查询**：`language-servers` 需要正在运行的已声明 server、
  `code.semantics`、项目可信，且只支持固定点查询；它不是 Kotlin 编译器或
  插件 UAST 模型，受限项目不可用。
- **Wasm/tree-sitter 成本**：P4 会在 wasm32-wasip2 中加入语法依赖与解析开销；
  tree-sitter 节点名与宿主 `syntax-decorations` 节点都不是跨解析器稳定契约；
  需要实测性能与体积。
- **实现前需实测的语义**：每个官方 action/intention 具体修改的文件/range
  （尤其 #1 设置注册、#5/#6/#12 任务命令、#9 entrypoint 目标）、36 个
  `KotlinSchemaBuildProblem` 的官方文案/ID，以及何时添加/移除 import。
  仓库规则要求实测 CLI/官方插件，不凭记忆猜测。
- **模型新鲜度**：插件声明横跨 `plugin.yaml`、Kotlin 文件与模块配置；缓存
  失效需处理未保存编辑器缓冲（`providers`/`diagnostics` 收到未保存文本，但
  后台模型构建经 `Project::read_file` 读盘，其中未保存内容是否生效取决于调用
  路径——需逐路径核实）。
- **开放问题**：是否再次提交聚焦上游请求（如按位置解析符号的定向 LSP 查询
  或只读 Kotlin PSI 切片），需维护者决定；本预研除记录 2026-12-22 裁定外不
  预设立场。
- **开放问题**：`documentIndexers` 对 P4 子集是否有用（文件名匹配支持任意
  glob/名称，宿主提供语法符号），或索引符号对插件注解/参数是否过粗。
