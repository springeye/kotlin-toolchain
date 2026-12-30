# Kotlin Toolchain for OpenIDEA

[![CI](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml/badge.svg)](https://github.com/springeye/kotlin-toolchain/actions/workflows/ci.yml)

[English](README.md) | **简体中文**

OpenIDEA 插件：复刻 JetBrains 官方 **Kotlin Toolchain** 插件的编辑体验——识别使用 Kotlin Toolchain（声明式构建，`project.yaml` / `module.yaml` / `libs.versions.toml`）的 Kotlin 项目，提供 YAML 补全、导航、诊断、hover 文档、inlay 提示、重命名、每模块 run/test 执行配置，以及 Kotlin Toolchain CLI 命令集成。

本插件是 **CLI 的薄壳包装**：编译、测试执行与构建诊断来自 Kotlin Toolchain CLI（`kotlin`）子进程，插件本身不做编译器集成（见 [ADR 0001](docs/adr/0001-thin-cli-wrapper.zh-CN.md)）。

## 功能

### 编写 YAML

- **补全**——`module.yaml` / `project.yaml` 的 schema 键补全（顶层 `dependencies` / `settings` 同时提供 `test-<key>` / `<key>@<platform>` 修饰符变体），`project.yaml` 的 `modules` 列表 `//dir` 模块目录补全，`settings.jvm.mainClass` 的 Kotlin 文件门面类补全（扫描 `src` / `src@jvm` 的 `fun main`），以及 `$libs.*` / `$catalog.*` 引用补全。含点连接嵌套属性查找（如 `settings.compose.resources`）、`@Shorthand` 标量值与 `@KnownIntValues` 建议；嵌套项排序在直接键之后。`plugin.yaml` 与大小写混用的 Amper 文件名由共享 Amper 文件门控识别：`plugin.yaml` 补全插件顶层键、来自 Kotlin `@TaskAction` 声明与已声明 `action: !<qualifiedName>` 标签的任务模板、`checks` / `commands` 中的任务名引用以及 `!tag` action 值；SwiftPM `swiftPackage` / `localSwiftPackage` 键及其 `path` / `repository` 值经缓存的项目扫描补全。
- **诊断与快速修复**——YAML 错误边写边报，一键修复（Enable Compose support、Add platforms to library、Add platforms to a module dependency、Set empty object as value）；离线 inspection 提示可转换为 catalog 条目的依赖、空模块、以及未登记进 `project.yaml` 的模块。`plugin.yaml` 新增离线 schema 检查（产品类型不符、缺少 tasks、无效任务名引用、重复的 check/command 名、未知键、已废弃的 `markOutputsAs`），并折叠过长的 `action: !<qualifiedName>` 标签。对 `.kt` 文件提供插件自有的语法诊断兜底（官方插件把 Kotlin 语法交给 Kotlin 语言支持）：未闭合的块注释、未闭合的字符串或字符字面量、括号不配对报错误，重复的顶层声明报警告；完全离线，不需要新权限。
- **Hover 文档与 Inlay 提示**——`module.yaml` / `project.yaml` / `plugin.yaml` 的键悬停显示文档；枚举值显示官方说明；`//模块` 引用显示模块名称、类型与描述；catalog 引用附带解析坐标与 catalog 定义行；行内解析出 `group:artifact:version` 与版本升级提示。
- **导航与重命名**——从引用跳转到 catalog / 模板定义；`$catalog.`/`$libs.` 键、`//模块` 与模板路径、`project.yaml` 模块名、`product.type` 值均支持跨文件 Find Usages；对引用重命名会一次更新项目内全部出现位置。

### 运行与构建

- **运行/测试配置**——按模块生成，源自你的 YAML；测试运行把 TeamCity 事件流解析进 IDE 测试树，选中测试过滤映射为 `--include-classes`。
- **构建诊断**——`kotlin build` 的错误按文件落进编辑器：可经 `Show Problems` 按需触发，也会在配置文件保存后经 2 秒防抖自动重跑；诊断携带官方规则 ID 与盒式片段的键值 span（无法映射的消息保留 `cli-forward`）。
- **提交前检查**——提交窗口的 **Commit Options**（提交按钮旁的齿轮）里列出 **Kotlin Toolchain: kotlin check**，默认勾选。在 Kotlin Toolchain 工程里提交时，它会在可取消的后台任务中对整个工程运行 `kotlin check`，并把错误列在提交面板里；带位置的错误会附上能直接打开对应文件与行号的链接。检查失败、超时、被取消或无法启动时都会写明原因，提交会等待你修复问题或选择 **Commit Anyway**；随时可以在 **Commit Options** 里关掉这项检查。它需要必需权限 `vcs.read`（IDE 要求插件声明该权限才能提供提交前检查）。
- **wrapper 支持**——识别工程根的 wrapper 脚本（`kotlin` / `kotlin.bat`），用于 CLI 版本提示、wrapper 缺失/过旧诊断与快速修复；授予可选网络权限后，快速修复会从 JetBrains 发行镜像获取渠道上最新的稳定 CLI 版本并写入脚本 pin（回退到内嵌模板）。打开工程时插件会在后台检查渠道上是否有更新的稳定 CLI 版本（结果缓存 24 小时；检查失败会提示简短原因，连续失败只在第一次提示，直到某次检查成功后再次失败才会再提醒）。发现新版会弹出通知，显示当前版本与最新版本，并带 **Open release**（打开发布页）和 **Update wrapper** 按钮；点 **Update wrapper** 会先确认，确认后把 `kotlin.bat` 与 `kotlin` 重写为新版本 pin 及其 Maven 发行包 sha256（取消则不改任何文件，改动可用 git 回滚）。状态栏的 **CLI** 项常态显示当前版本（`CLI 0.15.0`），有新版时显示 `⚠ 0.16.0`，点击即强制刷新检查；命令面板的 **Kotlin Toolchain: Check CLI Update** 也可强制刷新，并总会给出结果，失败时同样提示简短原因。run/test 配置执行已授权的 `kotlin` 程序（可在 `Settings → Plugins` 把 `process:kotlin` 指向工程 wrapper）。

### 面向 AI 代理的 MCP 工具

打开 IDE 内置的 MCP 服务器后，AI 代理可以通过本插件添加的十二个工具操作
Kotlin Toolchain 工程。它们在服务器的工具列表里显示为
`springeye_kotlin_toolchain__<工具名>`：

- `structure`（只读）——列出工程的模块，给出每个模块的 id、目录、产品类型和目标平台。
- `dependencies`（只读）——显示指定模块（传入 `module`）的依赖树，不传时显示全部模块。
- `tasks`（只读）——运行 `kotlin show tasks` 列出工程任务图的任务名，用于挑选 `task` 工具接受的任务名。
- `checks`（只读）——运行 `kotlin show checks` 列出工程（或传入 `module` 时的单个模块）可用的检查；只报告有哪些检查，绝不执行任何检查。
- `commands`（只读）——运行 `kotlin show commands` 列出工程（或单个模块）定义的自定义命令；只列出定义，绝不执行任何命令。
- `outdated`（只读）——按当前项目从插件本地存储读取最近一次过期依赖检查的保存结果（每个依赖及其最新稳定版；每个项目只保存它自己引用的库的结果，一个项目看不到另一个项目的结果）。它不会联网；当前项目还没有保存结果时会提示先在 IDE 里运行 **Kotlin Toolchain: Check Outdated Dependencies**。
- `diagnostics`（只读）——离线校验 `project.yaml` 和所有 `module.yaml`（与编辑器诊断同一套规则），按文件、行号、严重级别列出问题；不运行 CLI。
- `build`——对整个工程或指定模块运行 `kotlin build`，返回退出码和最后 50 行输出。
- `test`——对整个工程或指定模块运行 `kotlin test`，返回退出码和最后 50 行输出。
- `task`——运行工程任务图里的一个或多个构建或测试任务（`kotlin task <任务名…>`，例如 `:app:compileJvm`），返回退出码和最后 50 行输出。只放行已知的构建/测试任务名；其余一律拒绝——包括启动应用（`runJvm`）和发布、部署类任务。需要发布时请在命令面板运行 **Kotlin Toolchain: Publish**，它会先让你确认目标仓库。
- `check`——对整个工程或指定模块运行 `kotlin check`，返回退出码和最后 50 行输出。
- `versions`（只读）——报告工程使用的 CLI 版本和渠道上最新的稳定版；读不到最新版时说明原因。

`build`、`test`、`check`、`task` 会写构建产物并运行工程代码，因此只在受
信任的工程里可用，调用前会先向你确认（除非 IDE 设置为无需确认即可运行工
具），并且可以取消。只读工具不会改动文件。提供给代理的工具里没有删除文件或升级
wrapper 脚本的操作；`task` 工具还只放行已知的构建/测试任务名（启动应用与
发布类任务会被拒绝）——需要发布时请改用 IDE 的 **Kotlin Toolchain:
Publish** 命令，它会先让你确认目标仓库。这些工具
复用插件本来就有的权限，不需要新授权。`versions` 在 24 小时缓存仍新鲜时不发起网络请求；缓存缺失或过期
时会带超时地查询官方发行镜像，失败时给出简短原因。

### 管理工程

- **从 klibs.io 添加依赖库**——这是本插件自己新增的功能（官方插件和 CLI 没有）。把光标放在 `module.yaml` 的依赖列表或 `libs.versions.toml` 的 `[libraries]` 段里，选择 **Add library from klibs.io…**，会弹出带 **Search klibs.io** 按钮的通知，点击后为同一文件启动检索。也可以运行 **Kotlin Toolchain: Add Library from klibs.io** 命令（默认快捷键 `Ctrl+Alt+G`，macOS 为 `Meta+Alt+G`，可在 Settings › Keymap 重新绑定），或在 `module.yaml` / `libs.versions.toml` 编辑器内右键选择 **Kotlin Toolchain: Add Library from klibs.io**，直接为当前文件启动检索。会打开一个可搜索的选择器：输入至少两个字符即可实时搜索 klibs.io，条目会显示描述、平台、最新稳定版、许可证和 star 数，还可以继续加载后面的结果页。输入前会先列出最近搜索过的词（最多 10 条，最新的在最前，标记为 **Recent search: …**），点选一条即可立即用该词重新搜索；这份列表保存在插件本地存储中，搜索成功后才会更新。依次选择库、包（只有一个包时自动选中）和版本（最新稳定版排在第一项）。`module.yaml` 会在光标所在的依赖列表（或第一个依赖列表）末尾追加选中的 `group:artifact:version` 行；`libs.versions.toml` 会在 `[libraries]` 段追加一条 `name = { module = "group:artifact", version = "x.y.z" }`，并在通知里提示在 `module.yaml` 里引用它所用的 `$libs.…` 写法。module.yaml 场景会自动按当前模块的平台过滤；命令里也可以选择平台筛选或沿用模块平台。该功能需要可选权限 `net:api.klibs.io`：搜索失败会留在选择器里提示，方便修改关键词重试（未授权时提示去插件权限设置中授权）；选定库之后的失败会弹出通知（附 **Open klibs.io** 按钮），不会阻塞编辑器。
- **依赖版本过期提示与一键升级**——插件自有功能：`module.yaml` 的依赖坐标或 catalog 引用（`$libs.…` / `$catalog.…`，经工程 `libs.versions.toml` 解析）以及 `libs.versions.toml` 的 `[versions]` 段里过期的版本会显示行内提示 `↑ x.y.z`，给出最新稳定版。把光标放在该行选择 **Upgrade to x.y.z**（Alt+Enter；catalog 引用会编辑 `libs.versions.toml` 中对应的 `[versions]` 条目），或在文件内右键选择 **Kotlin Toolchain: Upgrade Outdated Dependencies**（也可从命令面板执行），一次升级当前文件的全部过期项。从 `module.yaml` 升级 catalog 引用前会先弹出确认框，列出要改的 version keys 并说明会影响所有引用该 key 的模块，取消则不做任何修改。点击状态栏常驻项 **Dependencies** 会扫描全项目，随后显示过期数量（例如 `⚠ 3`，包含 `module.yaml` 中的 catalog 引用），没有过期时显示中性状态；**Kotlin Toolchain: Check Outdated Dependencies** 会强制刷新当前聚焦的配置文件（没有聚焦配置文件时扫描全项目）。两种手动检查都会弹出简短通知，列出过期总数和最多三个过期模块，全部为最新时显示确认；检查结果缓存 24 小时；打开、聚焦或保存配置文件时只检查缺失或过期的条目，逐条顺序请求，仅在出现新的过期模块时通知（重复打开同一文件保持安静），失败时保持安静。需要可选权限 `net:api.klibs.io`。
- **依赖版本冲突检测**——插件自有功能：运行 **Kotlin Toolchain: Find Dependency Conflicts**，静态比较同一个 Maven 库（`group:artifact`）在工程各 `module.yaml` 依赖列表和 `libs.versions.toml` 中显式声明的全部版本（字面坐标、经 `[libraries]`/`[versions]` 解析的 catalog 引用、`[libraries]` 内联字面版本）。同一坐标出现两个及以上不同具体版本时弹 warning 通知，列出最多 5 组冲突及各版本的文件：行号；全部一致时弹 info 确认。完全离线（不联网、不调 CLI）：动态/范围版本（`1.+`、`[1,2)`、`latest.…`）和内置别名（`$compose.…`）无法确定唯一版本，保守跳过；不解析传递依赖。不需要新权限。
- **悬停查看依赖信息**——在 `module.yaml` 的依赖坐标（字面 `group:artifact:version` 条目或 `$libs.…` / `$catalog.…` 引用）以及 `libs.versions.toml` 的 `[libraries]` / `[versions]` 条目上悬停，会显示已保存的依赖检查结果中的最新稳定版和发布日期，以及 **Open on klibs.io** 链接。悬停只读取已保存的结果，绝不发起网络请求；还没有保存结果时，卡片只显示 klibs.io 链接。
- **项目健康仪表盘**——插件自有功能：在命令面板运行 **Kotlin Toolchain: Project Dashboard**，打开只读的编辑器页签，概览卡展示模块数、wrapper 脚本固定的 CLI 版本与已缓存的最新稳定版、wrapper 脚本状态、过期依赖数，以及 Project Structure 同步状态和 `project.yaml` / `module.yaml` 的离线诊断计数，下方是模块表和过期依赖清单。点击模块行会打开对应的 `module.yaml`，点击过期依赖行会打开可编辑的版本条目；点 **Refresh** 只根据本地文件和已保存的结果重新计算页面，不访问网络、不运行 CLI、也不改动文件；页面上的操作按钮（同步 Project Structure、检查 CLI 更新、确认后更新 Wrapper 脚本、打开模块树/依赖树/Kotlin Show）只在点击时执行对应命令。还显示依赖版本冲突计数（每个冲突的 `group:artifact` 及其版本与文件：行号位置，点击行可打开冲突位置）。不需要新权限。
- **Kotlin Modules 工具窗**——以带颜色的卡片一览工程的模块，并提供打开模块、查看依赖树、同步 Project Structure 和打开 Kotlin Show 视图的行内操作。同一个工具窗里还有 **Kotlin Dependencies** 页签显示图形化依赖树、**Kotlin Show** 页签显示 `kotlin show` 结构化报表，右侧只显示一个 Kotlin Toolchain 工具窗图标；默认页签仍是模块视图。 打开或聚焦工程窗口时，工具窗会在后台提前准备数据，页签即点即有内容；该行为与保存后自动刷新各有一个开关（在插件设置页，默认都开启）。
- **依赖树视图**——在命令面板运行 **Kotlin Toolchain: Show Dependency Tree**，或在 **Kotlin Modules** 视图里使用模块的 **Show Dependency Tree** 操作，切到 **Kotlin Modules** 工具窗的 **Kotlin Dependencies** 页签：按模块和解析范围分组显示 `kotlin show dependencies` 的依赖树，带刷新按钮，运行进度可取消，CLI 失败或超时会弹出错误通知。命令面板默认查看全项目，模块行内操作只查看该模块；点 **Kotlin Modules** 页签即可回到模块视图。 模块视图与依赖树顶部都有过滤框，输入即筛选；单模块依赖视图提供「返回全部模块」按钮。
- **Kotlin Show 视图**——在命令面板运行 **Kotlin Toolchain: Show Modules (View)**、**Show Tasks (View)**、**Show Dependencies (View)**、**Show Settings (View)**、**Show Checks (View)** 或 **Show Custom Commands (View)**，打开 **Kotlin Show** 页签：以树状显示对应的 `kotlin show` 报表——六个报表全部覆盖：模块清单（双击模块行打开对应 `module.yaml`）、任务及其依赖（每个任务行有 **Run** 按钮，点击后在日志页签运行 `kotlin task <任务名>`）、依赖图、每模块生效 settings、可用检查和自定义命令——工具栏按钮可在各报表间切换，另有刷新按钮重跑 CLI。每个报表分别缓存：切换页签即时显示；首次打开某报表或点 Refresh（只重跑当前报表）时先显示加载中提示，CLI 在后台运行、完成后视图自动刷新，不会卡住切换。与 `Kotlin Toolchain: Show Modules` 这类日志命令不同，这些命令打开的是结构化视图而不是原始输出。 modules 和 tasks 两个视图也可以在 **Kotlin Modules** 视图的模块操作菜单里直接打开。
- **模块文件页签标题**——同时打开多个 `module.yaml` 时，每个页签显示
  `module.yaml (<模块名>)`（例如 `module.yaml (app)`），一眼区分各模块；
  标题优先取模块的 `pomSettings.name`，未声明时回退模块目录名，保存重命名
  后自动更新。悬停页签会提示这是 Kotlin Toolchain 模块配置文件。需要
  OpenIDEA 0.1.63 或更高版本。
- **Project Structure 同步**——IDE 的 Project Structure 视图自动呈现 Kotlin Toolchain 工程模型：首次打开或聚焦配置文件时即应用 source/test 根目录、模块间依赖，以及授予可选 `build.read` 权限时的模块 JDK（包括 IDE 重启后恢复的配置文件页签），`project.yaml` / `module.yaml` 保存 2 秒后自动刷新。每次真正应用了变更的同步都会弹出带同样统计数字（模块数与 source 根目录数）的结果通知，无论是自动触发还是手动执行 `Kotlin Toolchain: Sync Project Structure` 命令；自动刷新时若结构没有变化则保持静默。手动命令保留供随时使用，并且总会弹出结果通知：成功带统计（附"再同步一次"按钮）、没有变化时提示"已是最新"、非 Kotlin Toolchain 工程会明确提示"未应用任何内容"、失败给出原因。已知限制：外部依赖库（Maven 坐标、`$catalog.*` 引用）不会出现在 Project Structure——它们的 jar 只有构建后才存在，离线映射无法假定。授予可选 `build.read` 权限后才会填入模块 JDK：从 IDE 已知的 JDK 列表解析；未授权或没有匹配项时保持为空，模块声明的 JDK 版本仍会以语言级别的形式呈现。插件自有的 **Sync** 状态栏项常驻显示模块数（如 `Sync 2`），悬停可查看同步状态，同步失败时变为 `⚠ Sync` 并在悬停提示中写明原因；点击该项即运行同一次同步，根目录没有 `project.yaml` 或 `module.yaml` 的工程不显示该项。手动命令也可以通过 **Kotlin Modules** 视图顶部的同步按钮或模块操作菜单、或在项目视图里右键单个目录发起。
- **项目树图标**——模块目录按平台显示图标，配置文件带 toolchain 标志；工程根目录、包含模块的分组文件夹、源码/测试根目录（含平台变体目录）与 Android 的 `res` 文件夹也显示对应图标。
- **CLI 命令**——Build（含官方 `-m`/`-p`/`-v` 选项表）、Check、Clean、Package、Publish（含 `-m` 与 `--transitive`/`--non-transitive`）、Convert Project、Jaeger、Generate Keystore、隐藏命令 `kotlin task`、带完整官方选项表的 Run 与 Test、六个 `kotlin show` 报表等整套 `kotlin` CLI 命令都能从 IDE 里调。

### Search Everywhere

- **Kotlin Toolchain 标签页**——打开 Search Everywhere（双击 Shift）并切换到 **Kotlin Toolchain** 标签页，可以搜索五类内容并直达：模块（打开模块的 `module.yaml`）、catalog 引用名（跳到该键第一处引用）、`module.yaml` 里的依赖行、运行/测试任务（选中即运行，例如运行配置 `kt-jvm.app.run`）、`mainClass` 候选（跳到源文件里 `main` 声明所在行）。没有输入时先只列出模块（最多 50 个）；输入后立即按这五类的顺序做不区分大小写的子串过滤。

### 新建工程

- **新建项目向导**——官方 CLI 的 5 个模板（Kotlin Multiplatform application、JVM console application、KMP library、Ktor server application、Spring Boot application），生成产物与 CLI 逐文件一致。
- **新建模块**——运行 **Kotlin Toolchain: New Module**：选七个官方 New File 模板之一（JVM Application、Desktop、Android、KMP Library、JVM Library、iOS、Custom），再输入相对工程根的模块目录（如 `feature` 或 `libs/shared`，目录不存在会自动创建）。也可以在项目视图里右键单个目录选择同一命令，目录输入框会预填选中的目录。插件写入模块的 `module.yaml`（已有的绝不覆盖），工程根有 `project.yaml` 时把模块以 `//dir` 条目登记进 `modules` 列表，并为支持的模块类型补齐最小源码骨架（规则同下面的生成模块骨架：已有文件保留，不支持的类型只提示）。
- **生成模块骨架**——如果模块已经写好 `module.yaml` 但缺少源码，在项目视图里右键模块目录，选择 **Kotlin Toolchain: Generate Module Skeleton**，即可按模块类型补齐可运行所需的最小文件集（JVM 控制台应用、Ktor 服务、Spring Boot、KMP 库、Android、iOS、Wasm JS），文件内容取自 CLI 0.15.0 模板。已有的文件不会被覆盖，完成后通知会列出新增和跳过的文件。Ktor、Spring Boot 和 Android 还会把缺失的 settings 与依赖条目补进 `module.yaml`，保留你已经写好的值和顺序。没有声明平台的库模块会创建占位的源码与测试目录；其余产品类型目前会提示暂不支持。

每项功能的细节见 [docs/overview.zh-CN.md](docs/overview.zh-CN.md)（[英文版](docs/overview.md)）。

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

以带颜色的卡片展示全部模块（应用程序与库模块分组、产品与平台徽标），行内操作可打开模块、查看依赖树、同步 Project Structure 和打开 Kotlin Show 视图；模块的 catalog 引用可就地展开。同一个工具窗里还有 **Kotlin Dependencies** 页签与 **Kotlin Modules** 页签并列。

### 诊断与 quick fix

![bad-dependency 诊断](assets/screenshots/10-diagnostic.png)

依赖列表中的裸 Maven 坐标按 CLI 规则标红；已解析的 catalog 引用以 inlay 显示 GAV。

![catalog quick fix 与实时 diff 预览](assets/screenshots/11-quickfix.png)

quick fix 将裸坐标转换为 catalog 引用，带修改前后预览。

![wrapper 缺失诊断](assets/screenshots/12-wrapper-missing.png)

工程根缺少 wrapper 脚本时按官方原文提示「Kotlin Toolchain is not configured」。这些提示同时以文件顶部横幅呈现，缺 wrapper 的横幅上有「Add Kotlin wrapper scripts」按钮。

![CLI 版本兼容提示](assets/screenshots/13-version-older-full.png)

wrapper pin 的 CLI 版本低于建模的 0.15 schema 时给出提示，修复入口在 Alt+Enter。

在上述诊断配对修复之外，光标 intention 覆盖官方项目级修复族：删除/排序
`project.yaml` 的 `modules` 条目、删除冗余设置、按项目模块表修正未解析
模块路径、在依赖块之间移动依赖、启用已配置插件、当前模块或被依赖模块
的 publishing 开关、把当前模块登记进 `project.yaml`。文件级操作（新建
`project.yaml` / 模块骨架、把模板文件改名成规范的 `*.module-template.yaml`、
内联模板全部用法并删除模板文件）以一次原子应用、一次撤销的方式提供。

## 安装

构建或下载插件包后在 OpenIDEA 中加载（`Settings › Plugins`），开发期可 link 本仓库目录：

```sh
openidea-plugin link .
```

需要插件 API `^1.27` 的 OpenIDEA 宿主（0.1.64+）；0.1.63 及以下版本的宿主会禁用本插件。新建项目向导生成器需要 1.24 宿主运行时。

## 从源码构建

```sh
cargo test                                # 单元测试（mock host）
python scripts/extract_schema_data.py --check   # schema 管线幂等校验
openidea-plugin build .                   # -> dist/plugin.wasm
openidea-plugin check .                   # 清单与贡献校验
pwsh -File scripts/sync-install.ps1 -Install    # 同步到 IDE 插件目录
```

完整环境搭建指引（CLI 安装、代理、本地调试、release 打包）见 [docs/dev-environment.zh-CN.md](docs/dev-environment.zh-CN.md)。

## 权限

声明于 `plugin.toml`，安装时请求授权：

| 能力 | 用途 |
| --- | --- |
| `project.read`（必需） | 读取 `project.yaml` / `module.yaml` / `libs.versions.toml` 及项目文件：补全、导航、诊断、项目识别 |
| `project.write`（必需） | 在打开的项目内创建/修改文件 |
| `project.structure`（必需） | 把 Kotlin Toolchain 工程模型（source/test 根目录、模块、模块间依赖，以及授予 `build.read` 时的模块 JDK）贡献到 IDE 的 Project Structure；贡献只存内存，插件停用或卸载后随之消失 |
| `process:kotlin`（必需） | 运行 Kotlin Toolchain CLI 子进程（`run`、`test`、`build`、`check`、`package` 等） |
| `vcs.read`（必需） | 提交前检查（`Kotlin Toolchain: kotlin check`）：IDE 要求声明该权限才能提供并运行插件的 `commitChecks` 检查；检查通过它在提交窗口读取待提交内容 |
| `events`（必需） | 响应配置文件变动与项目生命周期 |
| `storage`（必需） | 跨运行持久化已发布诊断的状态、24 小时依赖版本更新缓存、最近的 klibs.io 搜索词与依赖树视图的查询范围、上次输出和收起节点 |
| `build.read`（可选） | 只读探测 IDE 已知的 JDK 列表：授权后 Project Structure 视图中每个模块的 JDK 行会填入宿主真实列出的 JDK；未授权时这些行保持为空（模块声明的 JDK 版本仍会以语言级别的形式呈现），其余功能照常可用 |
| `code.semantics`（可选） | `.kt` 文件 definition/hover 优先走宿主 language server；缺失时静默降级为内置单文件路线 |
| `process:powershell`（可选） | 半自动安装 JetBrains Kotlin LSP（`Kotlin Toolchain: Install Kotlin LSP` 命令）：由宿主 PowerShell 从 download.jetbrains.com 下载官方 Apache-2.0 发行包、SHA-256 校验后解压到插件私有目录——wasm 沙箱自身无法启动进程、也无法解压 368MB 级压缩包。未授权时该命令仅输出手动安装指引，其余功能不受影响 |
| `net:cache-redirector.jetbrains.com`（可选） | 运行时 wrapper 版本获取（官方 `ConfigureAmperFix` 链路）：从 JetBrains 发行镜像读取 `org.jetbrains.kotlin:kotlin-cli` 的 `maven-metadata.xml` 与 dist `.sha256` 旁车文件，让「Add Kotlin wrapper scripts」快速修复能钉住渠道上最新的稳定 CLI 版本（而非插件自带版本），也用于 CLI 新版本检查（比较工程 pin 与渠道最新稳定版，并在确认后重写 wrapper）。仅两个只读 GET，结果记忆化：wrapper 快速修复单次超时 2 秒（两个 GET 在其 5 秒命令预算内），CLI 新版本检查单次超时 10 秒并立即重试（自动检查只取 metadata，最多 3 次尝试；手动刷新与 wrapper 升级每个请求最多 2 次尝试，在 60 秒任务预算内）；在点击该快速修复、打开/聚焦工程配置文件（仅当 24 小时 storage 缓存缺失或过期；失败时会提示一次简短原因）、执行 **Kotlin Toolchain: Check CLI Update** 或点击状态栏 **CLI** 项（强制刷新）以及确认 **Update wrapper** 时执行，绝不在补全、诊断等热提供方里发起。未授权时快速修复回退到内嵌逐字节一致的模板，新版本检查会提示失败原因，其余功能不受影响。MCP 的 `versions` 工具读取同一份 24 小时缓存，缓存缺失或过期时走同一条自动 metadata GET |
| `net:artifacts-caching-proxy.aws.intellij.net`（可选） | JetBrains 发行镜像的重定向目标：对 `cache-redirector.jetbrains.com` 的 wrapper 版本获取与 CLI 新版本检查请求可能返回 307 重定向到这个 JetBrains AWS 制品缓存代理（内容相同）。宿主会单独检查重定向目标域的能力，因此该最窄可选授权与镜像授权并列声明；实际仍是同样的只读 GET，并沿用同样的 24 小时缓存 / 手动刷新入口。未授权时快速修复回退到内嵌模板，新版本检查会提示权限失败原因 |
| `net:api.klibs.io`（可选） | klibs.io 库检索与依赖版本过期检测（插件自有功能）：只读 JSON 请求（`POST /search/projects`、`GET /project/{owner}/{name}/packages`、`GET /package/{group}/{artifact}/versions`，单请求 10 秒超时，逐条顺序请求）。检索只在你触发 **Add library from klibs.io…** code action 或 **Kotlin Toolchain: Add Library from klibs.io** 命令时执行；版本检查在你打开、聚焦或保存 `module.yaml` / `libs.versions.toml` 时（仅缺失或过期条目，结果在 `storage` 中缓存 24 小时）、执行 **Kotlin Toolchain: Check Outdated Dependencies** 时或点击状态栏 **Dependencies** 项时执行。补全、诊断、inlay 提示、hover 信息卡与 quick fix 只读缓存，绝不发起请求。未授权时两项功能均禁用，并提示去插件权限设置中授权 |

无遥测。插件侧网络流量仅限于上表的两个只读 GET（可能经 307 重定向到
JetBrains AWS 制品缓存代理 `net:artifacts-caching-proxy.aws.intellij.net`；
授权后在你触发 wrapper 快速修复、CLI 新版本检查或确认更新 wrapper 时发生；
打开/聚焦配置文件时的自动检查受 24 小时缓存约束，手动检查会强制刷新）以及
只读的 klibs.io 请求
（库检索在授权 `net:api.klibs.io` 后由你触发 klibs.io code action 或命令时
发生；依赖版本检查在授权后由配置文件打开/聚焦/保存、手动检查命令或点击
状态栏项触发，结果缓存 24 小时）。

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
