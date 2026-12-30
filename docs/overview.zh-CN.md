# Kotlin Toolchain for OpenIDEA — 功能总览

[OpenIDEA](https://github.com/l0ng-ai/openidea) 插件：复刻 JetBrains 官方 **Kotlin Toolchain** 插件对声明式构建工程（`project.yaml` / `module.yaml` / `libs.versions.toml`）的编辑体验。CLI 薄壳包装：编译、测试与构建诊断来自 Kotlin Toolchain CLI（`kotlin`）子进程。

需要插件 API `^1.27` 的 OpenIDEA 宿主（v0.1.64+）；v0.1.62 及以下版本的宿主会禁用本插件。插件 id 为 `springeye.kotlin-toolchain`。

## 亮点

- **Schema 感知的 YAML 编辑**：`project.yaml` / `module.yaml` / `libs.versions.toml` 的补全、hover 文档、导航与 rename。
- **诊断与 quick fix**：结构校验，附官方重构动作（catalog ↔ Maven 坐标、模板重构）。
- **运行与测试**：逐模块配置、web 表单编辑页，`jvm/app` 另有 Compose Hot-Reload。
- **新建项目向导**：官方 `kotlin` CLI 0.15.0 模板搬进 OpenIDEA。
- **完整 CLI 面**：从 `Build` 到 `Generate Keystore`，每个 `kotlin` 命令都有 IDE 入口。
- **从 klibs.io 添加依赖库**：插件自有功能（官方插件和 CLI 没有），在 klibs.io 上检索并把选中的依赖写进 `module.yaml` 或 `libs.versions.toml`。
- **依赖版本过期提示与一键升级**：插件自有功能，提供行内提示 `↑ x.y.z`、**Upgrade to x.y.z** 快速修复、批量升级命令，以及点击即可扫描全项目并显示过期计数的状态栏常驻项。
- **CLI 新版本提醒与 wrapper 一键升级**：插件自有功能，打开工程时后台检查（24 小时缓存），发现新版弹出带 **Open release** 与 **Update wrapper** 按钮的通知，确认后把 `kotlin.bat` / `kotlin` 重写为新版本 pin 与 sha256；状态栏 **CLI** 项显示当前版本或可用更新。
- **依赖版本冲突检测**：插件自有的完全离线静态扫描（**Kotlin Toolchain: Find Dependency Conflicts**），同一 Maven 库在 `module.yaml` / `libs.versions.toml` 中被声明为两个及以上不同具体版本时给出告警，并附文件：行号位置。
- **悬停查看依赖信息**：插件自有功能，在 `module.yaml` 与 `libs.versions.toml` 的依赖坐标上显示信息卡，内容来自已保存的检查结果：最新稳定版、发布日期和 klibs.io 链接。
- **项目健康仪表盘**：插件自有的只读编辑器页签，展示工程模块、CLI 与 wrapper 状态，以及已缓存的过期依赖清单。
- **面向 AI 代理的 MCP 工具**：IDE 内置 MCP 服务器里的十二个工具——只读的 `structure`、`dependencies`、`tasks`、`checks`、`commands`、`outdated`、`diagnostics`、`versions`，以及确认后才执行的 `build`、`test`、`check`、`task`。
- **无遥测**：网络请求均为只读，且只在你主动触发 wrapper 版本获取、klibs.io 检索或依赖版本检查时才会发生，另外打开工程时的 CLI 新版本检查（24 小时缓存）、手动强制刷新以及 MCP 的 `versions` 工具（读取同一份缓存，只请求缺失或过期条目）也属于只读请求。

## 编辑

### 补全

- **Schema 补全**：`module.yaml` / `project.yaml` 键补全，schema 数据从上游 JetBrains schema 源生成——hidden 键、平台与产品类型门控、`Since` 版本门控、已写键排除。
- **引用补全**：`$libs.*` / `$catalog.*` catalog 引用补全，含 Gradle 别名归一（`-`/`_`/`.` 折叠为段分隔符）。

### Hover 与 inlay 提示

- **Hover 文档**：`module.yaml`、`project.yaml` 与 `plugin.yaml` 的键显示 schema KDoc（含插件专属的 `tasks` / `checks` / `commands` / `generated` 键与任务注册键）；枚举值显示官方说明；`//模块` 引用显示模块名称、类型与描述；catalog 引用显示解析出的 `group:artifact:version` 与 catalog 定义行；依赖坐标上还有信息卡（见下文）。显式的 Quick Documentation 弹窗（F1）是宿主单独提供的界面，插件 API 无法接入，因此文档仍显示在悬停提示中。
- **Inlay 提示**：catalog 引用解析的 `group:artifact:version`、product 平台展开；版本目录内同一构件声明了更高版本时的 `/* 1.0 → 1.1 */` 版本升级箭头；过期依赖版本后的 `↑ x.y.z` 提示（见下文）。

### 导航与重命名

- **跳转定义**：YAML 文件内 catalog 引用（`$libs.*`、`$catalog.*`）、`//path` 模块引用、`apply` 模板文件。
- **Kotlin 源码**：可选 `code.semantics` 授权时优先走宿主 language server，否则内置单文件降级。
- **重命名**：`libs.versions.toml` catalog 键的跨文件重命名。

### 从 klibs.io 添加依赖库（插件自有功能）

这项功能由本插件提供，官方插件与 Kotlin Toolchain CLI 都没有 klibs.io 检索。

- **Code action**：在 `module.yaml` 的依赖列表中（使用光标所在的依赖列表，否则取第一个依赖列表；文件中没有依赖列表时在末尾新建）以及 `libs.versions.toml` 的 `[libraries]` 段内提供 **Add library from klibs.io…**（追加 `name = { module = "group:artifact", version = "x.y.z" }` 条目，通知里给出在 `module.yaml` 中引用所需的 `$libs.…` 写法）。执行该操作会弹出带 **Search klibs.io** 按钮的通知，点击后为同一文件启动检索。
- **编辑器右键菜单**：在 `module.yaml` 或 `libs.versions.toml` 内右键选择 **Kotlin Toolchain: Add Library from klibs.io**，直接从命令上下文启动检索并写入该文件，不经过通知中转。
- **命令**：**Kotlin Toolchain: Add Library from klibs.io** 先选择可选的平台筛选、输入关键词，写入当前焦点的 `module.yaml` 或 `libs.versions.toml`；没有焦点文件时从项目模型里选择模块。默认快捷键为 `Ctrl+Alt+G`（macOS 为 `Meta+Alt+G`），可在 Settings › Keymap 重新绑定。
- **流程**：搜索项目（展示名称、描述、平台、最新稳定版、许可证、star 数）→ 选库 → 包不唯一时选包 → 选版本（最新稳定版排在第一项）→ 插入依赖。module.yaml 场景自动使用模块的 `product.platforms` 作为 klibs.io 平台筛选；命令里可以选择平台筛选。输入前选择器会先列出最近搜索过的词（最多 10 条，最新的在前，标记为 **Recent search: …**），点选一条会立即用该词重新搜索并显示结果；最近搜索保存在插件本地存储中，搜索成功后更新，不需要额外权限。写入时保持文件换行风格（CRLF/LF）与现有依赖缩进。
- **权限与失败处理**：需要可选权限 `net:api.klibs.io`。未授权时功能禁用，并提示去插件权限设置中授权；网络错误、超时或空结果会弹出通知（附 **Open klibs.io** 按钮），绝不阻塞编辑器。检索请求均为只读，且只在用户主动触发的这些入口中发起，绝不在补全、诊断或后台路径调用。

### 依赖版本过期提示与一键升级（插件自有功能）

这项功能由本插件提供，官方插件与 Kotlin Toolchain CLI 都不检查依赖库是否有新版本。

- **行内提示与快速修复**：`module.yaml` 字面 `group:artifact:version` 依赖坐标、`module.yaml` 里的 catalog 引用（`$libs.…` 与 `$catalog.…`，经工程的 `libs.versions.toml` `[libraries]` 与 `version.ref` 解析）以及 `libs.versions.toml` `[versions]` 条目若低于最新稳定版，会在版本或引用后显示 `↑ x.y.z`（同一 version key 被多行引用时每行都显示提示）。把光标放在该行，按 Alt+Enter 选择 **Upgrade to x.y.z**；对 catalog 引用会改为更新 `libs.versions.toml` 中对应的 `[versions]` 条目。解析不到带版本 TOML 库条目的引用（如内置 `$compose.…` 别名）静默跳过。当前版本本身是预发布版、等于最新稳定版或已经更新时不显示任何提示；不会往 Problems 面板添加诊断。
- **批量升级**：在 `module.yaml` 或 `libs.versions.toml` 内右键选择 **Kotlin Toolchain: Upgrade Outdated Dependencies**（也可从命令面板执行），一次升级当前文件的全部过期项。`module.yaml` 中的 catalog 引用会改到 `libs.versions.toml` 的 `[versions]` 条目；因为这会影响所有引用该 key 的模块，执行前会弹出确认框列出本次要改的 version keys（`key → x.y.z`）并说明影响范围，取消则所有文件都保持不变。
- **状态栏与手动检查**：点击状态栏常驻项 **Dependencies** 会扫描全项目，随后显示 `⚠ N` 或中性状态。**Kotlin Toolchain: Check Outdated Dependencies** 会强制刷新当前聚焦的配置文件（没有聚焦配置文件时扫描全项目）。两种手动检查都会弹出简短通知，列出过期总数和最多三个过期模块，全部为最新时显示确认；计数包含 `module.yaml` 中的 catalog 引用（通知文字按模块去重）。
- **悬停查看依赖信息**：在依赖坐标上悬停会显示一张小信息卡，内容来自已保存的检查结果：最新稳定版及其发布日期，以及 **Open on klibs.io** 链接。覆盖 `module.yaml` 的字面 `group:artifact:version` 条目和 `$libs.…` / `$catalog.…` 引用，以及 `libs.versions.toml` 的 `[libraries]` / `[versions]` 条目。悬停只读取已保存的缓存，绝不发起网络请求；还没有缓存结果时，卡片只显示 klibs.io 链接。
- **缓存与网络**：比对结果在 `storage` 中缓存 24 小时。打开、聚焦或保存配置文件时只检查缺失或过期条目，在后台任务中逐条顺序请求；仅在出现此前未提醒过的过期模块时通知，重复打开同一文件保持安静；失败保持安静且不留下状态。补全、诊断、inlay 提示、hover 信息卡与 quick fix 只读缓存。需要 `net:api.klibs.io`。

### CLI 新版本提醒与 wrapper 一键升级（插件自有功能）

这项功能由本插件提供：官方插件不会提醒新的 CLI 版本，也不会改写已有的 wrapper 脚本。

- **自动检查**：打开工程配置文件（或恢复的页签获得焦点）时，插件通过现有可选权限 `net:cache-redirector.jetbrains.com` 及其 307 重定向目标 `net:artifacts-caching-proxy.aws.intellij.net`（镜像可能把请求重定向到该 JetBrains AWS 制品缓存代理，宿主会单独检查重定向目标域的能力）把工程 pin 的 CLI 版本与发行渠道的最新稳定版比较。结果在 `storage` 中缓存 24 小时，缓存新鲜时不发请求；检查失败时会弹出提示说明简短原因，连续失败只在第一次提示，某次检查成功后再失败才会再次提示；只有严格更新的稳定版才会通知（同一版本每个插件进程只提醒一次），相等或更旧时不提醒。
- **通知与一键升级**：通知写明当前版本与最新版本，并带 **Open release**（打开 <https://github.com/JetBrains/kotlin-toolchain/releases>）与 **Update wrapper** 按钮。**Update wrapper** 会从同一 Maven 渠道获取新版 dist sha256，先弹出确认框列出旧版本 → 新版本及两个文件（`kotlin.bat`、`kotlin`），确认后按插件模板重写两个脚本（`.bat` 保持 CRLF，`kotlin` 保持 LF），写入新的版本 pin 与 sha256。取消则不改任何文件，改动可用 git 回滚；同名但不是 Kotlin Toolchain wrapper 的文件绝不会被覆盖。
- **状态栏与手动检查**：状态栏常驻项 **CLI** 显示当前 pin 版本（`CLI 0.15.0`）或可用更新（`⚠ 0.16.0`），点击即强制刷新。**Kotlin Toolchain: Check CLI Update** 也会强制刷新（绕过 24 小时缓存）并总会给出结果，失败时同样提示原因；**Kotlin Toolchain: Update Wrapper Scripts** 直接执行升级。未授予 `net:cache-redirector.jetbrains.com`（或其重定向目标 `net:artifacts-caching-proxy.aws.intellij.net`）时检查会提示失败原因，升级会提示无法获取发行版本。

### Project Structure 同步

- **自动应用**：IDE 的 Project Structure 视图会自动呈现 Kotlin Toolchain 工程模型（source/test 根目录、模块间依赖，以及授予可选 `build.read` 权限时的模块 JDK）。打开或聚焦配置文件（包括 IDE 重启后恢复的配置文件页签）时应用，`project.yaml` / `module.yaml` 保存 2 秒后刷新。外部依赖库不会列出，因为它们的 jar 只有构建后才存在。
- **通知与手动同步**：每次真正应用了变更的同步都会弹出带模块数与 source 根目录数的通知；自动刷新发现结构没有变化时保持静默。**Kotlin Toolchain: Sync Project Structure** 总会给出结果：成功带统计和 **Sync again** 按钮、没有变化时提示「已是最新」、非 Kotlin Toolchain 工程明确提示「未应用任何内容」，失败时给出原因。手动命令也可以通过 **Kotlin Modules** 视图顶部的同步按钮或模块操作菜单、或在项目视图里右键单个目录发起。
- **状态栏（插件自有）**：**Sync** 状态栏项显示 `Sync <N>`（N 为模块数），悬停提示说明同步状态；点击它运行 **Kotlin Toolchain: Sync Project Structure**。同步失败时该项变为 `⚠ Sync`，悬停提示写明原因；根目录没有 `project.yaml` 或 `module.yaml` 的工程隐藏该项。

## 诊断与 quick fix

- **YAML 结构校验**：unknown-key、missing-product、invalid-product-type、bad-dependency 等检查，附 quick fix。
- **Kotlin 语法诊断**（插件自有的离线兜底；官方插件把 Kotlin 语法交给 Kotlin 语言支持）：`.kt` 文件中未闭合的 `/* ... */` 块注释、未闭合的字符串字面量（普通字符串到行尾未闭合，或 `"""` raw 字符串到文件尾未闭合）、未闭合的 `'...'` 字符字面量，以及 `()[]{}` 括号不配对报错误；重复的无缩进顶层 `class` / `interface` / `object` / `fun` 声明报警告。块注释支持嵌套；行注释、字符串、字符字面量与跨行 raw 字符串里的标记和括号会被忽略，字符串模板 `${...}` 内的表达式按代码配平；参数列表不同的函数重载不会误报。这项检查只做词法/逐行扫描，不含完整编译语义分析；不联网，也不需要新权限。
- **`kotlin build` 诊断**：输出经 `Show Problems` 命令解析为逐文件编辑器诊断；控制台 `file:line:col` 链接点击跳转。
- **Quick fix**：最近键 rename、product 修复、bad-dependency 修复。
- **官方重构面**：catalog ↔ Maven 坐标互转（提取/内联）、模板重构（段移入已 apply 的模板；模板段/元素内联到全部引用模块）、悬空 `apply` 引用修复。

## 提交前检查

- **入口**：提交窗口的 **Commit Options**（提交按钮旁的齿轮）里列出 **Kotlin Toolchain: kotlin check**，默认勾选。
- **运行内容**：在 Kotlin Toolchain 工程（根目录有 `project.yaml` 或 `module.yaml`）里提交时，插件在可取消的后台任务中对整个工程运行 `kotlin check` 并流式读取输出；在其他工程里检查直接通过，不启动 CLI。
- **结果展示**：检查通过时不显示任何内容。检查失败时，提交面板列出 CLI 的错误；盒式诊断与 `path:line:col` 行会变成带位置的条目，附上能打开对应文件与行号的链接；无法识别位置的输出则回退为退出码加上末尾几行输出。检查被取消或运行超过 10 分钟会写明原因；无法启动或无法读取输出时显示「The check could not run」并说明原因。
- **提交行为**：检查发现问题会挡住提交，直到你修改或选择 **Commit Anyway**（IDE 对插件提交前检查的统一规则）。宿主没有只警告不拦截的模式，也没有按文件过滤的触发条件；不需要时可在 **Commit Options** 里关掉这项检查。Kotlin Toolchain 工程里每次提交都会检查整个工程。
- **权限**：需要必需权限 `vcs.read`（IDE 要求声明该权限才能提供并运行 `commitChecks` 检查）；从 0.1.10 升级后，IDE 会请你重新确认一次插件权限。

## 运行与测试

- **逐模块配置**：从 `project.yaml` / `module.yaml` 导出 `kotlin run` / `kotlin test` 配置（库模块不出 run 配置，对齐官方插件行为）。run 配置执行 `kotlin run -m <module>`，test 配置执行 `kotlin test -m <module>`。
- **按平台分型**：Android、iOS、JVM、macOS、Linux、Windows、Wasm JS、JS，以及通用 `Kotlin Module` 类型，带对应平台图标，命令行由插件托管；启用 Compose 的 `jvm/app` 模块额外获得一条 Compose Hot-Reload 配置。
- **表单编辑**：每种配置类型带 web 表单编辑页。

## MCP 工具（面向 AI 代理）

打开 IDE 内置的 MCP 服务器后，本插件会添加十二个工具（显示为
`springeye_kotlin_toolchain__<工具名>`）：

- `structure`（只读）——列出工程的模块：id、目录、产品类型和目标平台。
- `dependencies`（只读）——返回指定模块（传入 `module`）的依赖树文本，不传时返回全部模块；底层运行 `kotlin show dependencies -m <模块>` 或 `--all-modules`。
- `tasks`（只读）——运行 `kotlin show tasks` 列出工程任务图的任务名（无选项、无参数）；`task` 工具接受的任务名就来自这份列表。
- `checks`（只读）——运行 `kotlin show checks` 列出工程（或传入 `module` 时的单个模块）可用的检查；只报告有哪些检查，绝不执行任何检查。
- `commands`（只读）——运行 `kotlin show commands` 列出工程（或单个模块）定义的自定义命令；只列出定义，绝不执行任何命令。
- `outdated`（只读）——按当前项目从插件本地存储读取最近一次过期依赖检查的保存结果（每个项目只保存它自己引用的库的结果，一个项目看不到另一个项目的结果）；不联网，当前项目还没有保存结果时提示先运行 IDE 命令 **Kotlin Toolchain: Check Outdated Dependencies**。
- `diagnostics`（只读）——离线校验 `project.yaml` 和所有 `module.yaml`（与编辑器诊断同一套离线规则），按文件、行号、严重级别列出问题；不运行 CLI、不联网。
- `build`——运行 `kotlin build`（整个工程，或传入 `module` 只构建该模块），等它结束后返回退出码以及 stdout、stderr 的最后 50 行。
- `test`——同上，对应 `kotlin test`。
- `task`——用 `kotlin task <任务名…>` 运行一个或多个构建或测试任务（任务名来自 `kotlin show tasks`，例如 `:app:compileJvm`），返回退出码和最后 50 行输出。只放行已知的构建/测试任务名；其余一律拒绝——包括启动应用（`runJvm`）和发布、部署类任务。需要发布时请使用 IDE 的 **Kotlin Toolchain: Publish** 命令，它会先让你确认目标仓库。
- `check`——运行 `kotlin check`（整个工程，或传入 `module` 只检查该模块），返回退出码和最后 50 行输出；确认、受信任工程与取消行为与 `build`/`test` 相同。
- `versions`（只读）——报告工程使用的 CLI 版本（取 wrapper 里的版本 pin，没有时回退到 CLI 版本探测）和渠道上最新的稳定版。24 小时缓存仍新鲜时不发起请求；缓存缺失或过期时复用 CLI 新版本检查的有界查询，失败时给出原因。

调用怎么执行：沿用插件本来就有的权限，MCP 服务器不会追加任何权限，
插件也没有声明新权限。`build`、`test`、`check`、`task` 声明为会写入的工具
（`readOnly = false`）并需要确认（`destructive = true`）：在受限模式下隐藏并
拒绝调用，需要受信任的工程，运行前会在工程窗口里向你确认（IDE 设置为无需
确认即可运行工具时跳过对话框；没有可询问的窗口时调用失败）。
`structure`、`dependencies`、`tasks`、`outdated`、`diagnostics`、`versions` 为
只读工具，在受限模式下仍可用。
参数按每个工具的 JSON Schema 校验；输入不合法时错误信息会指出期望的值。
`build`、`test`、`check`、`task` 在可取消的后台任务里运行，持续报告进度，
超过 30 分钟自动停止，MCP 客户端取消调用时会停掉 CLI 进程。输出为纯文本；出错时写明原因
（不是 Kotlin Toolchain 工程、未知模块并列出可用模块 id、缺少 CLI 权限、CLI
退出码与其输出末尾、读不到最新稳定版）。没有任何工具会写源文件或配置文件、
删除文件、发布或升级 wrapper。

## Search Everywhere

- **入口**：打开 Search Everywhere（双击 Shift），切换到 **Kotlin Toolchain** 标签页（类目 id `kotlin-toolchain`）。
- **五类结果**：按以下顺序、不区分大小写的子串匹配，每项都直达目标位置：
  - **模块**——模块的 `module.yaml`（有 `product:` 行时定位到该行）。
  - **catalog 键**——该键第一处被引用的位置；尚无引用时回退到根 `module.yaml`。
  - **依赖行**——`module.yaml` 里的依赖行。
  - **运行/测试任务**——全部导出的 run/test 配置；选中即运行（例如运行配置 `kt-jvm.app.run`）。查询阶段只读文件，不启动任何进程。
  - **mainClass 候选**——源文件里 `fun main` / `public static void main` 声明所在行。
- **空查询**：先只给模块建议（最多 50 个）；输入后立即过滤全部五类。

## 项目向导与项目视图

### 新建项目向导（OpenIDEA 0.1.61+）

- **「Kotlin (Toolchain)」**入口：Welcome / File › New Project › Kotlin 下，复刻官方 `kotlin` CLI 0.15.0 交互流——参数化 Kotlin Multiplatform application（按目标平台逐项勾选——Android、iOS、Desktop、Web、Server，与 CLI `--target-platform` 的五个平台一致，模块布局、`app/` 分组与 `core` 模块按 CLI 同组合产物生成），加四个 CLI 模板：JVM console application、Kotlin Multiplatform library、Ktor server application、Spring Boot application。
- **官方模板原文**：13 个生成组合逐文件对照 CLI 0.15.0 实测产物核验；附 JDK 选择字段与带 CLI 校验规则的 Project id 字段。经 `[[contributes.projectGenerators]]` 声明；不运行程序、零能力授权。
- **文本产物齐全**：全部文本文件（含 iOS Xcode 工程）都会生成；唯一省略是启动图标 PNG 与 iOS 资源目录图片。

### 生成模块骨架

- **右键模块目录**（已有 `module.yaml`），选择 **Kotlin Toolchain: Generate Module Skeleton**。命令从选中路径向上找到项目根内最近的 `module.yaml`，按模块类型补齐可运行所需的最小源码集：JVM 控制台应用、Ktor 服务（`settings.ktor`）、Spring Boot（`settings.springBoot`）、KMP 库（按声明的 `platforms`）、Android 应用、iOS 应用、Wasm JS 应用。
- **与 CLI 模板同一份正文**：生成的文件内容取自新建项目向导所用的 CLI 0.15.0 模板正文。已存在的文件不会被覆盖；结果通知会列出新增文件、跳过文件以及 `module.yaml` 补了哪些段。
- **`module.yaml` 自动补齐**：Ktor、Spring Boot 与 Android 模块会将模板中缺失的 `settings` 条目与 `dependencies` / `test-dependencies` 项以文本方式补进现有 `module.yaml`，保留用户已写的值、注释和顺序。没有对应模板 actual 正文的 KMP 平台会在通知中提示；`jvm/lib` 与未声明平台的 `kmp/lib` 模块会创建占位的 `src/`、`test/` 目录；其余产品类型提示暂不支持。

### Kotlin Modules 工具窗

工具窗里每个视图一个页签——**Kotlin Modules**（默认页签）、**Kotlin Dependencies** 与 **Kotlin Show**——因此右侧只显示一个 Kotlin Toolchain 工具窗图标。所有视图共享同一个视图组，页签栏替换工具窗标题；切回模块视图只需点一下 **Kotlin Modules** 页签。

- **模块页面**：顶部显示模块数量、**Sync Project Structure** 按钮和刷新图标；应用程序与库模块分组列出按产品类型着色的模块卡片（产品徽标与平台小标签）。空工程显示状态卡片而不是空白页。
- **打开与操作**：点击模块卡片打开对应 `module.yaml` 并停靠 `product` 行；模块操作菜单提供 **Show Dependency Tree**、**Sync Project Structure**、**Show Modules (View)** 与 **Show Tasks (View)**。
- **依赖**（`$libs.*` / `$catalog.*`）：每个模块就地展开（不整页重绘），显示 catalog 引用及解析出的 Maven 坐标；展开状态会持久保存。

### 依赖树视图

- **从命令面板或模块打开**：**Kotlin Toolchain: Show Dependency Tree** 切到 **Kotlin Modules** 工具窗的 **Kotlin Dependencies** 页签，显示全项目的依赖（`kotlin show dependencies --all-modules`）；顶部徽标显示查询范围，状态标签显示 CLI 命令行。在 **Kotlin Modules** 视图里使用模块的 **Show Dependency Tree** 操作，则只显示这个模块的依赖（`kotlin show dependencies -m <模块>`）。点 **Kotlin Modules** 页签即可回到模块视图。
- **布局**：先列模块卡片，再列每个解析范围（`main` / `test`、`COMPILE` / `RUNTIME` 以及 `[jvm]` 这样的平台列表，带彩色徽标），每个范围下面把 CLI 输出的依赖层级显示为平铺树行，带彩色连接线和库图标；版本以等宽灰色显示。依赖树之外的警告和其他行保留在可折叠的 **Messages** 卡片里；解析范围里无法识别的行也会原样显示为原始行，不会丢弃。模块、解析范围和树节点都可就地折叠并记住折叠状态。
- **刷新、取消与报错**：顶部刷新按钮会重新运行 `kotlin show dependencies`；运行期间会显示可取消的进度项；退出码非零、超时或找不到程序时，会弹出带原因的错误通知，视图里同时显示错误卡片、CLI 输出和 Retry 按钮。执行命令会清掉旧结果并重新运行 CLI；再次打开视图会复用上次结果，点刷新按钮也会重新运行。保存 `project.yaml` 或 `module.yaml` 会清掉缓存。不需要新权限（沿用已有的 `process:kotlin` 和 `storage`）。

### Kotlin Show 视图

**Kotlin Show** 页签把 `kotlin show` 的结构化输出显示为树，与打印原始 CLI 输出的日志页签命令（**Kotlin Toolchain: Show Modules** 等）互为补充。不需要新权限。

- **打开**：在命令面板运行 **Kotlin Toolchain: Show Modules (View)**、**Show Tasks (View)**、**Show Dependencies (View)**、**Show Settings (View)**、**Show Checks (View)** 或 **Show Custom Commands (View)**，命令会切到 Kotlin Show 页签并显示对应报表。modules 和 tasks 两个视图也可以在 **Kotlin Modules** 视图的模块操作菜单里直接打开。
- **六类报表**：模块清单（每个模块的名称、类型与简短描述；双击模块行打开对应 `module.yaml`）、任务列表（每个任务下面挂它的依赖任务；每个任务行有 **Run** 按钮，点击后在日志页签运行 `kotlin task <任务名>`）、依赖图（按模块和解析范围分组，布局与依赖树视图一致）、每模块生效 settings、可用检查清单和自定义命令清单（没有自定义命令时显示提示节点）。
- **切换与刷新**：工具栏的 **Modules** / **Tasks** / **Dependencies** / **Settings** / **Checks** / **Commands** 按钮就地切换报表；**Refresh** 只重新运行当前报表的 CLI。每个报表分别缓存：切换页签即时显示；首次打开某报表或点 Refresh 时先显示加载中提示，CLI 在后台运行、完成后视图自动刷新，切换不会被卡住；保存 `project.yaml` / `module.yaml` 会让全部报表重新加载。CLI 失败或无输出时显示错误节点，不会白屏。

### 项目健康仪表盘（插件自有功能）

此功能由本插件新增：官方插件没有项目仪表盘。

- **打开**：在命令面板运行 **Kotlin Toolchain: Project Dashboard**，打开 `Kotlin Toolchain Dashboard` 编辑器页签；再次运行该命令会聚焦已有页签。
- **展示内容**：概览卡显示模块数、wrapper 脚本（`kotlin` / `kotlin.bat`）固定的 CLI 版本与已缓存 CLI 更新结果中的最新稳定版（没有缓存时显示「未检查」）、wrapper 脚本状态，以及已缓存依赖检查结果中的过期依赖数量；模块表列出模块 id、目录、产品类型和平台；过期依赖清单列出所属模块或 catalog 条目、当前版本 → 最新稳定版（点击行打开可编辑的版本条目：catalog 引用打开 `libs.versions.toml` 的 `[versions]` 条目，直连依赖打开 `module.yaml` 的依赖行）；还有本工程的 Project Structure 同步状态（待同步 / 已同步及模块数 / 失败及原因，本 IDE 会话从未同步过的工程显示「暂无同步记录」），以及 `project.yaml` 与全部 `module.yaml` 的离线诊断计数（按错误 / 警告分列，并列出前几条问题——点击问题行会打开对应文件的对应行）；还有离线依赖版本冲突计数（每个冲突的 `group:artifact` 及其版本与文件：行号位置——点击行会打开冲突位置）。点击模块行会打开对应 `module.yaml` 并定位到 `product` 行。
- **操作按钮**：每个按钮只在点击时执行对应的既有命令——**同步 Project Structure**（即 `kt-sync-structure` 同步，照常弹出结果通知）、**检查 CLI 更新**（强制 `kt-check-cli-update` 检查，可能访问网络）、**更新 Wrapper 脚本**（缓存检查显示有更新版本时可用；执行 `kt-update-wrapper`，先弹确认框再重写 `kotlin` / `kotlin.bat`，取消则不改文件）、**打开模块树**、**打开依赖树**和**打开 Kotlin Show**（把工具窗切到对应页签）。操作完成后页面会自动刷新，同步状态与 CLI 缓存随之更新；操作失败或取消都有明确提示，不会静默。
- **只读与刷新**：点 **Refresh** 只基于本地工程文件和已保存的结果重算页面，不会访问网络、运行 CLI 或修改任何文件。页面跟随 IDE 主题，并按 IDE 语言显示英文或中文。不需要新权限。

### 项目树图标

- **Amper 配置文件**（`module.yaml`、`project.yaml`、`plugin.yaml`、`*.module-template.yaml`）显示 Kotlin Toolchain logo；模块目录显示平台图标；库模块/未知产品目录与 Kotlin Modules 工具窗（两个页签）显示官方品牌三角渐变 logo。
- **工程结构图标**：工程根目录、包含模块的分组文件夹、模块的源码与测试根目录（`src`、`test`、`src@<平台>`、`test@<平台>`）以及 Android 的 `res` 文件夹显示对应图标。官方插件还会加粗模块/根/分组文件夹名称并清除位置字符串；插件 API 没有项目树文字样式或位置字符串接口，也没有使用 badge/尾注，因为那会添出官方插件不显示的文本。

## CLI 命令

| 命令 | 作用 |
| --- | --- |
| Build | 构建工程，含官方 `-m`/`-p`/`-v` 选项表。 |
| Check | 运行构建检查。 |
| Clean | 清理构建产物。 |
| Package | 打包工程。 |
| Publish | 发布工程。 |
| Init From Template | 从模板初始化工程。 |
| New Project | 新建工程。 |
| New Module | 新建模块：选七个官方 New File 模板之一（JVM Application、Desktop、Android、KMP Library、JVM Library、iOS、Custom），输入相对工程根的模块目录（不存在会自动创建；在项目视图右键单个目录会预填该目录），插件写入 `module.yaml`（已有绝不覆盖），工程根有 `project.yaml` 时把模块以 `//dir` 条目登记进 `modules` 列表，并为支持的模块类型生成最小源码骨架（不支持的类型会提示，登记步骤照常完成）。 |
| Generate Module Skeleton | 项目视图右键模块目录：按模块类型补齐 CLI 模板的最小源码文件（不覆盖已有文件），并为 Ktor / Spring Boot / Android 合并缺失的 settings 与依赖段进 `module.yaml`。 |
| Add Library from klibs.io（插件自有） | 在 klibs.io 上检索库并写入当前焦点的 `module.yaml` 或 `libs.versions.toml`（没有焦点文件时选模块）。需要 `net:api.klibs.io`。 |
| Check Outdated Dependencies（插件自有） | 强制刷新当前焦点的 `module.yaml` / `libs.versions.toml`（没有焦点文件时扫描全项目）并报告过期依赖版本。需要 `net:api.klibs.io`。 |
| Check Outdated Dependencies (Whole Project)（插件自有） | 状态栏点击入口：扫描全项目并更新状态栏计数。需要 `net:api.klibs.io`。 |
| Find Dependency Conflicts（插件自有） | 离线静态扫描 `module.yaml` / `libs.versions.toml`：同一 Maven 库被声明为两个及以上不同具体版本时告警（catalog 引用经 `[versions]` 解析；动态/范围版本与内置别名跳过；不解析传递依赖）。不联网、不调 CLI。 |
| Upgrade Outdated Dependencies（插件自有） | 按缓存的最新稳定版升级当前 `module.yaml` / `libs.versions.toml` 的全部过期项。 |
| Check CLI Update（插件自有） | 强制刷新发行渠道上的最新 CLI 版本（绕过 24 小时缓存），报告工程 wrapper 是否已是最新。状态栏 **CLI** 项即运行此命令。 |
| Update Wrapper Scripts（插件自有） | 确认后用最新稳定 CLI 版本 pin 与 dist sha256 重写工程的 `kotlin.bat` / `kotlin`。 |
| Project Dashboard（插件自有） | 打开只读的项目健康仪表盘编辑器页签（模块、CLI 与 wrapper 状态、已缓存的过期依赖、Project Structure 同步状态、离线诊断计数）；刷新只读取本地文件和已缓存结果，按钮在点击时执行对应命令，过期依赖行可点击打开对应条目。 |
| Sync Project Structure | 重新映射并应用 Kotlin Toolchain 工程模型到 IDE 的 Project Structure 视图；状态栏 **Sync** 项运行此命令。 |
| Convert Project | 工程转换，含官方 `--pom`/`--overwrite-existing`/`--enable-compatibility-plugins` 选项。 |
| Jaeger | Jaeger 追踪，含官方 `--open-browser`/`--preload-existing-traces`/`--jaeger-port`/`--jaeger-version` 选项表。 |
| Generate Keystore | `kotlin tool generate-keystore` 全部六个官方选项；密码直传 CLI 进程，插件不存储。 |
| Run Task | 隐藏命令 `kotlin task`，task 名可重复。 |
| Run / Test | 运行或测试，带完整官方选项表（`-m`/`-p`/`-d`/`-v`、`--main-class`、`--jvm-args`、`--port`、`--include-classes`/`--exclude-classes`、`--include-tag`/`--exclude-tag`、`--format` 等）。 |
| Show Modules / Settings / Dependencies / Tasks / Checks / Custom Commands | 六个 `kotlin show` 报表，各自按官方选项表打开日志 tab。 |
| Show Dependency Tree | 打开 Kotlin Modules 工具窗里的图形化 **Kotlin Dependencies** 页签，查看全项目或从 Kotlin Modules 视图行内操作选中的单个模块（见上文「依赖树视图」）；运行 `kotlin show dependencies`。 |
| Show Modules (View) / Show Tasks (View) / Show Dependencies (View) / Show Settings (View) / Show Checks (View) / Show Custom Commands (View) | 打开 Kotlin Modules 工具窗的 **Kotlin Show** 页签，以树状显示对应的 `kotlin show` 报表（六个报表全覆盖，见上文「Kotlin Show 视图」）。 |
| 自定义命令 | 运行自定义 `kotlin do` 命令。 |
| Install Kotlin LSP | 半自动安装 JetBrains Kotlin LSP。 |
| 快速运行/测试（编辑器与项目视图菜单） | 从右键菜单直接运行/测试当前模块。 |
| Show Problems | 诊断入口，把 `kotlin build` 输出解析为编辑器诊断（见上文）。 |

## 权限

必需：`project.read`、`project.write`、`project.structure`、`process:kotlin`、`events`、`storage`、`vcs.read`（提交前检查）。可选：`build.read`（Project Structure 中的模块 JDK）、`code.semantics`（Kotlin 源码走宿主 language server）、`process:powershell`（由宿主代用户执行 Kotlin LSP 下载）、`net:cache-redirector.jetbrains.com`（wrapper 版本获取、带 24 小时缓存的 CLI 新版本检查与手动刷新、wrapper 升级）、`net:artifacts-caching-proxy.aws.intellij.net`（同一批请求的 JetBrains 发行镜像 307 重定向目标）与 `net:api.klibs.io`（klibs.io 库检索与依赖版本过期检查，包含配置文件打开/聚焦/保存时的后台检查）。网络请求均为只读；无遥测。MCP 工具复用上述权限，不声明新权限；`versions` 工具读取同一份 24 小时 CLI 新版本缓存，缓存缺失或过期时走同一条自动 metadata GET。新建项目生成器不派生任何能力。

## 截图与演示

截图（新建项目向导、YAML 补全、Kotlin Modules 工具窗、诊断与 quick fix）见仓库 README：<https://github.com/springeye/kotlin-toolchain#screenshots>

## 商标声明

本项目是非官方社区插件，与 JetBrains s.r.o. 无任何隶属、背书或关联关系。JetBrains、IntelliJ IDEA、Kotlin 均为 JetBrains s.r.o. 的商标。品牌图形按上游 Apache-2.0 许可使用并归属声明，见仓库 [NOTICE](https://github.com/springeye/kotlin-toolchain/blob/main/NOTICE)。
