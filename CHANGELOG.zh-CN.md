# 更新日志

本文件是 [CHANGELOG.md](CHANGELOG.md) 的中文主版。格式沿用
[Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)。

## [未发布]

## [0.1.11] - 2026-12-26

### 新增

- **面向 AI 代理的 MCP 工具**——打开 IDE 内置的 MCP 服务器后，AI 代理可以使用本插件添加的六个 Kotlin Toolchain 工具：`structure` 列出工程的模块（id、目录、产品类型和目标平台），`dependencies` 显示单个模块或整个工程的依赖树，`versions` 报告工程使用的 CLI 版本和最新稳定版，`build`、`test`、`task` 运行对应的 Kotlin Toolchain CLI 命令并返回退出码和最后 50 行输出。`build`、`test`、`task` 调用前会先向你确认（除非 IDE 设置为无需确认即可运行工具），只在受信任的工程里可用，并且可以取消；只读工具在受限模式下仍然可用，也不会改动你的文件。这些工具都不会写源文件、删除文件、发布或升级 wrapper 脚本。不需要新授权：它们复用插件本来就有的权限。这是本插件自己新增的功能。
- **CLI 新版本提醒与 wrapper 一键升级**——这是本插件自己的功能，官方插件不会提醒有新的 Kotlin Toolchain CLI 发布。打开工程时，插件会在后台查看官方发行镜像（结果缓存 24 小时；检查失败会提示简短原因，连续失败只在第一次提示，直到某次检查成功后再次失败才会再提醒）；如果渠道上有更新的稳定版，会弹出通知写明当前版本和最新版本，并带两个按钮：**Open release** 打开 GitHub 上的发布页，**Update wrapper** 先弹出确认框（列出旧版本 → 新版本以及 `kotlin.bat`、`kotlin` 两个文件），确认后把两个脚本重写为新版本 pin 及其 sha256 校验和；取消不会改动任何文件，改动也可以用 git 回滚。状态栏新增常驻项 **CLI**，平时显示当前 pin 的版本（例如 `CLI 0.15.0`），有新版时显示 `⚠ 0.16.0`；点击它会强制重新检查，命令面板里的 **Kotlin Toolchain: Check CLI Update** 也能强制检查。手动检查总会给出结果，失败时同样提示简短原因和重试方法；检查超时 10 秒并带重试。这项功能使用两项可选权限：`net:cache-redirector.jetbrains.com` 及其 307 重定向目标 `net:artifacts-caching-proxy.aws.intellij.net`（JetBrains 发行镜像与其重定向到的 AWS 制品缓存代理）。
- **悬停查看依赖信息**——在 `module.yaml` 的依赖坐标（字面 `group:artifact:version` 条目或 `$libs.…` / `$catalog.…` 引用）以及 `libs.versions.toml` 的 `[libraries]` / `[versions]` 条目上悬停，会显示一张小信息卡：已保存的依赖检查结果里的最新稳定版及其发布日期，以及 **Open on klibs.io** 链接。悬停只读取已保存的结果，绝不发起网络请求；还没有保存结果时，卡片只显示 klibs.io 链接。
- **klibs.io 选择器记住最近搜索**——klibs.io 搜索选择器现在会记住最近 10 个搜索词（最新的排在最前面），打开时就把它们列为 **Recent search: …** 条目。点选其中一条即可立即用该词重新搜索并看到结果；同一个词不会重复出现，刚用过的词会回到最前面。这份列表保存在插件本地存储里，只在搜索成功后更新。这是本插件自己新增的功能，不需要任何新权限。
- **图形化依赖树视图**——在命令面板运行 **Kotlin Toolchain: Show Dependency Tree**，或在 **Kotlin Modules** 工具窗里右键一个模块并选择 **Kotlin Toolchain: Show Dependency Tree**，只查看这个模块的依赖。结果在同一个 **Kotlin Modules** 工具窗的 **Kotlin Dependencies** 页签里打开，右侧只保留一个 Kotlin Toolchain 工具窗图标；点 **Kotlin Modules** 页签即可回到模块树。这个页签把 `kotlin show dependencies` 的结果显示成原生树：先按模块和解析范围（`main` / `test`、`COMPILE` / `RUNTIME`、平台）分组，再逐级列出每个依赖自己的依赖。点击视图里的刷新按钮可以重新运行 CLI；警告和其他输出保留在 **Messages** 分组里，不会丢行。CLI 在后台任务中运行，可以取消；失败或超时会弹出带原因的错误通知，视图里也会显示错误文字。命令面板默认查看全项目（`--all-modules`），从模块右键进入时只查看该模块（`-m <模块>`）。不需要新权限（沿用已有的 `process:kotlin` 和 `storage`）。
- **提交前运行 kotlin check**——提交窗口的 **Commit Options** 里新增一项检查 **Kotlin Toolchain: kotlin check**，默认勾选。在 Kotlin Toolchain 工程里提交时，它会在可取消的后台任务中对整个工程运行 `kotlin check`，并把检查出的错误列在提交面板里；带位置的错误会附上可点击的 `file:line:col` 链接，直接打开对应文件的对应位置。不使用 Kotlin Toolchain 的工程会自动跳过这项检查。检查失败、超时、被取消或无法启动时，提交面板都会写明原因。发现问题会挡住提交，直到你修复问题或选择 **Commit Anyway**，也可以在 **Commit Options** 里随时关掉这项检查。它需要新增的必需权限 `vcs.read`（IDE 要求任何提交前检查都声明该权限），所以从 0.1.10 升级后，IDE 会请你重新确认一次插件权限。

## [0.1.10] - 2026-12-26

### 新增

- **Search Everywhere 类目**——IDE 的 Search Everywhere（双击 Shift）里现在有独立的 **Kotlin Toolchain** 标签页，可以搜索五类内容并直达：模块（打开模块的 `module.yaml`）、catalog 引用名（跳到该键第一处真实引用）、`module.yaml` 里的依赖行、运行/测试任务（选中即运行，例如 id 为 `kt-jvm.app.run` 的运行配置）、`mainClass` 候选（跳到源文件里 `main` 声明所在行）。没有输入时先只列出模块（最多 50 个）；输入后立即按这五类的顺序做不区分大小写的子串过滤。
- **依赖版本过期提示与一键升级**——`module.yaml` 的依赖坐标或 catalog 引用（`$libs.…` / `$catalog.…`，经工程 `libs.versions.toml` 解析）以及 `libs.versions.toml` 的 `[versions]` 段里，比最新稳定版旧的版本现在会在版本或引用后显示行内提示 `↑ x.y.z`；同一 catalog key 被多行引用时每行都显示提示，解析不到带版本 TOML 库条目的引用静默跳过。把光标放在该行按 Alt+Enter 可选择 **Upgrade to x.y.z**（catalog 引用会更新 `libs.versions.toml` 中对应的 `[versions]` 条目），也可以从右键菜单或命令面板执行 **Kotlin Toolchain: Upgrade Outdated Dependencies**，一次升级当前文件的全部过期项。从 `module.yaml` 升级 catalog 引用前会先弹出确认框，列出要改的 version keys（`okio → 3.19.0`）并说明会影响所有引用该 key 的模块，取消则所有文件保持不变。状态栏与通知里的过期计数包含 `module.yaml` 中的 catalog 引用（通知里每个过期模块只列一次）。新增的状态栏常驻项 **Dependencies** 点击后会扫描全项目，并显示过期数量（`⚠ N`）或没有过期时的普通文字。点击状态栏或执行检查命令时还会弹出一条简短通知，列出过期总数和最多三个过期模块，全部为最新时给出确认；打开、聚焦或保存配置文件时，只有出现此前未提醒过的过期模块才会通知，重复打开同一文件保持安静。检查结果缓存 24 小时；打开、聚焦或保存配置文件时只检查缺失或过期的条目，逐条顺序请求，失败时保持安静。这是本插件自己新增的功能，沿用现有的可选权限 `net:api.klibs.io`。

### 修复

- **`module.yaml` 的 Alt+Enter 快速修复稳定显示**——在 `module.yaml` 里按 Alt+Enter 可用的操作（从 klibs.io 添加依赖库、各类快速修复和依赖升级）此前可能因为 IDE 丢弃超时的回答而完全不显示；现在插件生成这些操作时读取的文件大幅减少，能够稳定出现。

## [0.1.9] - 2026-12-25

### 新增

- **模块文件页签标题**——同时打开多个 `module.yaml` 时，页签不再是一排相同
  的文件名，而是显示 `module.yaml (<模块名>)`（例如 `module.yaml (app)`），
  一眼区分各模块。标题优先取模块的 `pomSettings.name`，未声明时回退模块
  目录名；保存重命名几秒后页签随之更新。悬停页签会显示简短提示，说明这是
  Kotlin Toolchain 模块配置文件。
- **从 klibs.io 添加依赖库**——不离开当前文件就能搜索 klibs.io 上的 Kotlin Multiplatform 库。可以从默认快捷键 `Ctrl+Alt+G`（macOS 为 `Meta+Alt+G`，可在 Settings › Keymap 重新绑定）、`module.yaml` 或 `libs.versions.toml` 编辑器右键菜单、命令 **Kotlin Toolchain: Add Library from klibs.io** 打开搜索，也可以用 **Add library from klibs.io…** 快速操作（Alt+Enter），再点通知里的 **Search klibs.io** 按钮。打开的是一个可搜索选择器：输入即搜 klibs.io、结果实时刷新、按需分页加载更多、搜索失败可在选择器内重试、关闭时静默取消。依次选库、包和版本（最新稳定版排第一项）后自动写入：`module.yaml` 在光标所在的依赖列表（或第一个依赖列表）插入 `group:artifact:version`，`libs.versions.toml` 追加 catalog 条目，并提示在 `module.yaml` 里引用它所用的 `$libs.…` 写法。全程状态栏显示进度，搜索可随时取消。这是本插件自己新增的功能（官方插件和 CLI 没有），需要可选权限 `net:api.klibs.io`，可在插件权限设置里授予：未授权时功能禁用并提示去哪里授权；选定库之后的失败会弹出通知（附 **Open klibs.io** 按钮）。
- **从项目视图生成模块骨架**——右键已有 `module.yaml` 的模块目录，选择 **Kotlin Toolchain: Generate Module Skeleton**，即可补齐该模块运行所需的源码文件。支持 JVM 控制台应用、Ktor 服务、Spring Boot 应用、KMP 库、Android 应用、iOS 应用与 Wasm JS 应用，使用与新建项目向导相同的 CLI 0.15.0 模板文件。已有的文件不会被覆盖，完成后通知会列出新增与跳过的文件。Ktor、Spring Boot 与 Android 还会把缺失的 settings 和依赖条目补进 `module.yaml`，不改动你已经写好的内容。未声明平台的库模块会创建占位的源码与测试目录，暂不支持的模块类型会给出简短提示。

### 改进

- **插件基础更新**——插件内部使用的 SDK 基线更新到当前 IDE 版本（API 1.26），插件现在需要 OpenIDEA 0.1.63 或更高版本（0.1.62 及以下版本的宿主会禁用本插件）。插件现有功能没有任何变化；这次更新是为后续新功能做准备。

## [0.1.8] - 2026-12-22

### 新增

- **工程结构自动同步**——IDE 的 Project Structure 视图现在无需任何操作即可呈现 Kotlin Toolchain 工程模型（source/test 根目录、模块间依赖，以及授予可选构建信息权限 `build.read` 时的模块 JDK）：首次打开或聚焦配置文件时应用（包括 IDE 重启后恢复的配置文件页签），`project.yaml` / `module.yaml` 保存 2 秒后自动刷新。每次真正应用了变更的同步都会弹出带统计数字（模块数与 source 根目录数）的通知，无论是自动触发还是手动执行 `Kotlin Toolchain: Sync Project Structure` 命令，都能确认同步已经生效；自动刷新时若结构没有变化则保持静默。手动命令保留供随时使用，并且总会弹出可见的结果通知：成功带统计数字（附"再同步一次"按钮）、没有变化时提示"已是最新"、当前打开的不是 Kotlin Toolchain 工程时明确提示"未应用任何内容"、失败给出原因。已知限制：外部依赖库（Maven 坐标、`$catalog.*` 引用）不会出现在 Project Structure 中——它们的 jar 只有构建后才存在。

### 修复

- **重启后无需重新打开文件即可同步工程结构**——IDE 重启并恢复 `project.yaml` / `module.yaml` 页签后，Project Structure 视图会自动填充，不再需要你重新打开或聚焦配置文件。插件在重启后也会直接响应配置文件事件，后台检查与结构刷新无需先执行一次命令。
- **结构同步正确处理依赖作用域后缀，并在打开时报告失败**——带有官方作用域后缀的模块依赖（`//dsm-sdk: exported`、`: compile-only`、`: runtime-only`，后缀前有无空格均可）现在会解析到正确的模块目录，不再残留冒号，Project Structure 视图能正常接受该工程。打开项目时自动执行的结构同步若失败，现在会弹出警告通知说明原因，并提示用 `Kotlin Toolchain: Sync Project Structure` 命令重试，而不是静默失败。

## [0.1.7] - 2026-12-21

### 新增

- **「Go to plugin settings class」行内透镜** —— 在 `module.yaml` 与模块模板里，
  顶层 `plugins:` 块的每个插件键上方都会显示一个行内透镜。点击即可直接跳到
  该插件声明的 settings 接口（`pluginInfo.settingsClass`），不必离开模块文件
  就能了解插件接受哪些配置。
- **重命名插件任务** —— 在 `plugin.yaml` 中重命名 `tasks:` 下的任务时，
  同文件 `checks` / `commands` 段里的任务名引用（`performedBy` 值、`name` 值
  与列表速记）会一并更新。
- **plugin.yaml 输入时更多检查** —— 任务缺少 `action:` 指定符，或
  `action:` 标签与插件 Kotlin 源码中声明的任何 `@TaskAction` 函数都不匹配时，
  按官方错误文案报出（仅在插件任务动作确实扫描到之后才检查，冷启动不会误报）。

- **更多 CLI 命令进入日志页签** —— 官方 Kotlin CLI 剩余命令现在都有了薄封装命令，
  运行 CLI 并把输出流式显示到命名日志页签：**数据收集同意**（give / revoke / show）、
  **IDE 集成**（Commonize Native Distribution / Generate Klibs / Manage Xcode /
  Prepare Compose Resources）、**更新 CLI**、四个 **JDK 工具**（jstack / jmap / jps /
  jcmd —— `--` 之后的参数原样转发）、**klib 工具**（可选 `--kotlin-version`，`--` 后
  为工具参数）以及 **Xcode 集成**。所有选项先按官方选项表校验，再传给 CLI。

- **依赖版本改为解析结果** —— 当 CLI 报告依赖的声明版本被覆盖（BOM 或传递解析）时，
  提供"Set dependency version here to match resolved version …"快速修复改写模块依赖；
  若版本来自版本目录条目，还提供"Set dependency version in catalog …"同步修改目录条目。
  解析版本取自 CLI 输出，绝不猜测。
- **修复模块间 JVM release 不匹配** —— 当前模块的 `settings.jvm.release` 低于本地模块依赖时，
  诊断族现可离线报告，并提供"Raise JVM release here to … (to match '…')"以及作用于依赖文件
  的"Lower JVM release in '…' to …"成对修复。
- **Maven Central 发布诊断** —— 当 `settings.publishing.mavenCentral.enabled: true` 时，
  离线报告：发布/签名/源码 jar 要求未开启，以及 Maven Central 仍缺少的 POM 属性清单
  （group、version、URL、licenses、developers、SCM），文案与官方一致。
- **keystore 属性校验** —— 启用签名的 Android app 模块中，签名属性文件里空白的
  `storeFile`/`keyAlias` 会被标记（官方警告文案）。
- **打开文件所属的 Kotlin 工程** —— 编辑的模块文件所属 Kotlin Toolchain 工程根与当前打开
  目录不同时，提供"Open Kotlin project '…'"动作。
- **YAML 结构诊断** —— 插件现在会标记旧式锚点与别名（`&name` / `*name`）、
  YAML 类型标签（`!!str`）、单文件多个 YAML 文档、复合键（`a: b: c`）与缺失的
  映射键、同一键上的多个 `@` 限定符、映射键中的 `${...}` 引用及其他不支持引用
  的位置、写入布尔/整数值的插值，以及缺少 `.module-template.yaml` 后缀的模板名
  —— 均使用官方措辞与错误 ID。
- **仅测试依赖块不再支持 SwiftPM 包** —— 模块仅测试依赖块中的
  `swiftPackage:` / `localSwiftPackage:` 条目现在会离线报出官方错误，并提示
  把它移动到主依赖块（已用 CLI 实测验证）。
- **特殊依赖写法的误报更少** —— BOM 条目（`bom: group:artifact:version`）
  不再触发错误的坐标告警，本地模块引用（`./module`、`/module`）被识别为合法，
  SwiftPM 包的选项（`products`、`repository`、`version`）不再被报为未知键。
- **Android 资源目录获得独立的项目树图标** —— 声明了 Android
  product/平台的模块，其 `res/` 目录在项目视图中显示资源标记，与官方
  Amper 的 Android 项目树装饰一致。
- **用不同版本新建 catalog 条目** —— 当依赖的内联版本与既有 catalog
  条目冲突时，新增快速修复可创建带版本后缀的 catalog 条目（如
  `ktor.client.core.v310`）并把依赖切换到该引用。
- **不再为某些目录建议登记模块** —— "模块未登记进项目文件"警告现在按
  目录提供 "Ignore modules in …" 操作；已忽略的目录不再告警，选择按工程
  记忆保存。

### 修复

- `catalog.yaml` 的「Create catalog entry」快速修复现在只按 artifact 命名
  新条目（如 `ktor.client.core`），与官方别名派生一致，不再使用完整的
  `group.artifact` 形式。

## [0.1.6] - 2026-12-21

### 新增

- **抽取顶层段为新模板**——光标放在 `module.yaml` 的顶层段上，新增的
  "Create a new template" 文件动作会在项目根创建
  `template.module-template.yaml`（已存在则依次尝试 `template1…`，取首个
  空闲名字），把该段移入模板，并按正确的相对路径补上 `apply` 引用。
- **补齐 Compose 依赖**——光标放在 `$compose.*` 依赖项上时，插件现在会
  提供按官方清单补齐的动作（`$compose.foundation`、`$compose.material3`，
  JVM/KMP 模块再加 `$compose.desktop.currentOs`），只补缺失的条目。
- **修正错误的主类**——当 `settings.jvm.mainClass` 与扫描到的入口类
  不一致但足够接近（拼写距离 ≤ 2）时，提供 "Set main class to …" 快速
  修复，改写为最近候选。
- **主类补全支持 Java 入口**——`settings.jvm.mainClass` 补全现在也会
  扫描 `.java` 源码中的 `public static void main`，Java 类与 Kotlin
  `MainKt` 候选一起给出。
- **生成 keystore.properties 脚手架**——光标在 Android `signing:` 配置
  内时，"Generate keystore.properties" 文件动作会按官方四键（`storeFile`、
  `storePassword`、`keyAlias`、`keyPassword`，不含任何真实密码）创建
  脚手架，并附注释指向 `kotlin tool generate-keystore` 用于生成真正的
  keystore。

- **Run Anything（`Ctrl Ctrl`）支持**——在 Run Anything 对话框输入
  `kotlin run -m <模块>`（或选择 `kotlin test -m app` 之类的候选项），
  即可列出并启动本工程的 Toolchain run/test 配置。与官方 Amper 插件
  的 Run Anything provider 一致（help 命令 `kotlin`）。
- **`module.yaml` 行号槽运行图标**——`product:` 行（及其 `type:` 子项）
  与 `test-settings:` 行现在会在编辑器行号槽显示运行图标；点击即可运行
  或测试该模块，无需离开当前文件。


## [0.1.5] - 2026-12-20

### 新增

- **`module.yaml` 与 `project.yaml` 新增数十项实时诊断**——无需执行构建，
  插件在编辑时即可标记问题：非法枚举值、布尔值写成 `true`/`false` 以外的
  内容、非整数数字、需要值的位置写了 `null`、值形态不匹配、未知的
  `@限定符`、别名问题（非叶子/未声明平台、别名展开为空）、已弃用声明
  （产品类型 `lib`、布局 `amper`、JVM 模块外使用 `maven-like`）、Maven
  坐标含空格/斜杠/段数错误/以点结尾/非法字符/不支持的 classifier、
  `${…}` 引用语法错误、模板缺失或循环应用、模块依赖自身、Compose 或
  kotlinx.serialization 配置版本但功能未启用、Android 应用缺少
  `android.applicationId`、Android 设置显式 `null`，以及 `project.yaml`
  的 `modules` 列表未排序或含 `**` 通配符、`.`/`..`/反斜杠路径、目录中
  无 `module.yaml` 等问题。
- **运行配置自动刷新**——新增、删除或修改模块（`module.yaml` /
  `project.yaml`）后，IDE 的运行配置列表会自动更新，无需再重启宿主才能看到
  新模块的运行/测试入口。
- **wrapper 脚本保持最新**——「Add Kotlin wrapper scripts」快速修复现在可以
  直接从 JetBrains 发行镜像（与官方插件同一渠道）钉住渠道上最新的稳定版
  Kotlin Toolchain CLI，而不是插件自带的版本。这需要一项可选权限
  （`net:cache-redirector.jetbrains.com`）；未授权或离线时，快速修复照旧
  写入内置脚本——它永远可用。
- **更聪明的版本提示**——当工程 CLI 版本比插件建模的版本旧时，提示文案现在
  会一并告诉你渠道上最新的稳定版是多少（来自同一可选获取的缓存；编辑器
  自身绝不主动联网）。
- **Find Usages 与跨文件导航**——引用现在跨文件生效：`$catalog.ktor` /
  `$libs.…` 依赖引用、`//模块` 与模板文件路径、`project.yaml` 里的裸模块名、
  `product.type` 枚举值都能跳到声明处（例如 `catalog.yaml` 里键所在行，或
  目标 `module.yaml`），Find Usages 能列出全部使用位置。
- **基于导航图的重命名**——对引用执行重命名会在一次预览中更新项目内全部
  出现位置（被引用的文件或目录本身仍需单独改名，如在项目树中操作）。
- **离线代码检查**——编辑器现在会提示：依赖可转换为版本 catalog、模块目录为空、
  模块未登记进 `project.yaml`（inspection
  `AmperCanConvertToCatalogVersion`、`AmperEmptyModuleInspection`、
  `AmperModuleNotInProject`），沿用官方文案与 WARNING 级别。
- **一键快速修复**——在文件或模块中启用 Compose 支持、为 library 或模块依赖补齐
  缺失的 platform、把空对象值补成 `{ }`。
- **IDE 里构建**——新增 `kt-build` 命令，在日志页签运行 `kotlin build`，
  支持官方的模块 / platform / variant 选项
  （`-m`/`--module`、`-p`/`--platform`、`-v`/`--variant`）。
- **保存时自动检查**——保存配置文件后 2 秒自动调度一次 `kotlin build`，
  检查结果按官方规则 ID 显示在编辑器里（无法映射的消息保留通用
  `cli-forward` ID）。
- **模块路径补全**——`project.yaml` 的 `modules` 列表现在能补全磁盘上存在
  但尚未登记的模块目录。
- **测试与 platform 键变体**——键补全现在同时给出官方的测试、platform
  变体，如 `test-<key>`、`<key>@<platform>`（`@ModifierAware` 形式）。
- **mainClass 补全**——`settings.jvm.mainClass` 会建议包含 `fun main` 的类
  （如 `com.example.MainKt`），来自对模块 Kotlin 源码的扫描（仅 JVM 应用模块）。
- **更多 publish 选项**——`kt-publish` 支持选择模块（`-m`/`--module`，可重复）
  与传递性开关（`--transitive` / `--non-transitive`）。
- **完整的官方命令集**——其余全部官方 CLI 命令现在都可在 IDE 中以日志页签命令使用：
  六个 `kotlin show` 报表（`kt-show-modules`、`kt-show-settings`、
  `kt-show-dependencies`、`kt-show-tasks`、`kt-show-checks`、`kt-show-commands`）、
  运行单个 task（`kt-task`）、生成签名 keystore（`kt-generate-keystore`；
  密码直传 CLI，插件不存储）、带完整选项的工程转换与 Jaeger 追踪
  （`kt-convert` / `kt-jaeger`），以及选项齐全的 `kotlin run` / `kotlin test`
  （`kt-run` / `kt-test`：模块、platform、主类、JVM 参数、工作目录、测试过滤等），
  与既有的每模块 run/test 配置互补。隐藏的内部命令按可行性结论不提供
  （如 `clean-shared-caches`、`data-collection-consent`、`tool jdk`）。
- **识别 `plugin.yaml`**——编辑器现在把 `plugin.yaml`（以及大小写混用的 Amper
  文件名）当作 Amper 文件，提供通用 YAML 错误检查以及下述插件面支持。
- **`plugin.yaml` 离线检查**——插件清单随手输入即被检查：产品类型必须是
  `jvm/amper-plugin`；没有 tasks 的插件会被提示（启用后不会有任何效果）；
  `checks` / `commands` 中的任务名引用必须指向已声明的任务；重复的
  check/command 名称会被报告；未知键会被标记；已废弃的 `markOutputsAs`
  任务属性会建议改用顶层 `generated:` 块。消息采用官方措辞与规则 ID
  （`UnexpectedPluginProductType`、`PluginDoesntRegisterAnyTasks`、
  `InvalidCheckerTaskName`、`ConflictingCheckNames`、
  `ConflictingCommandNames`）。
- **`plugin.yaml` schema 补全**——插件清单键现在可补全：顶层
  `product` / `description` / `pluginInfo` 键、`pluginInfo` 子键（`id`、
  已废弃的 `description`、`settingsClass`）、`product.type` 的取值、
  `generated` 分类、`checks` / `commands` 条目键（`name` /
  `performedBy`），以及所选任务 action 的参数键。
- **任务 action 标签折叠**——`plugin.yaml` 中过长的
  `action: !<qualifiedName>` 标签折叠为 `!<lastSegment>`，与官方插件一致。
- **插件任务编写支持**——`plugin.yaml` 现在补全顶层插件键、`tasks:` 下的任务
  模板（来自插件模块的 `@TaskAction` 声明）、任务子键，以及 `checks` /
  `commands` 列表与 `performedBy:` 值中的任务名引用。
- **任务 action 标签补全**——`action: !` 的值可补全已知的任务 action 标签
  （`!<qualifiedName>`）。
- **SwiftPM 依赖**——补全新增的 `swiftPackage` / `localSwiftPackage` 依赖键
  （CLI 0.15+）、本地包目录（经 `Package.swift` 找到），以及项目 `module.yaml`
  中声明的仓库 URL。
- **更深的补全**——补全现在能深入配置内部（如 `settings.compose.resources`），
  提供 shorthand 值（枚举选项、布尔开关），并建议已知整数值。

- **批次 E quick fix（官方对齐，P2）** — 光标 intention 与文件操作镜像
  官方 JetBrains 插件的 quick fix 家族：`modules` 列表条目删除
  （`Remove explicit root module reference` / `Remove glob not matching any
  modules` / `Remove unresolved module`）、`Sort project modules list`、
  `Fix module path`（按编辑距离取最近项目
  模块）、`Move dependency to '<block>'`（每个既有依赖块各一条动作）、
  `Enable plugin '<id>'`、`Disable publishing in the current module` /
  `Enable publishing for module '<name>'`（多文件编辑）、`Add Kotlin module
  to project`（登记模块，无 `project.yaml` 时新建）。file-actions 通道新增：
  创建模块骨架（`Create module`）、`Rename template file` 改名为规范的
  `*.module-template.yaml` 并同步引用、`Inline all usages (N) and remove the
  template`（内联 + 删除原子应用）。

### 修复

- **product 缺失提示纠正**——「product 缺失」诊断改用官方规则 ID
  （`FrontendDiagnosticId.ProductNotDefined`），不再使用不存在的 ID。
- **`kt-init` / `kt-new` 接受正确的选项**——`kt-init` 不再重复传
  `--target-dir`，并尊重用户给出的值；`kt-new` 不再接受 init 专属的
  `--target-dir`。
- **测试结果树恢复**——测试运行重新显示结果树，在树中选中测试可据此过滤运行
  （解析 `--format=teamcity` 输出，pretty 文本作回退）。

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
