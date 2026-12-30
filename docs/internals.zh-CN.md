<!-- 归档的内部工作文档；面向用户的 README 在仓库根目录（README.md / README.zh-CN.md）。 -->

> **归档 / 历史文档：** 本内部工作文档仅作背景存档，不代表当前插件（v0.1.4）的实际功能。下文提到的若干特性（文档索引器、`sync` 命令、`kt-build`、测试树解析、状态栏项）已被移除或从未发布；当前行为请以 [README](../README.zh-CN.md) 与 [overview](overview.zh-CN.md) 为准。

# Kotlin Toolchain

OpenIDEA 插件：复刻 JetBrains IntelliJ 平台 **Kotlin Toolchain plugin（31850）** 的核心体验——识别使用 Kotlin Toolchain（declarative build，`project.yaml` / `module.yaml` / `catalog.yaml`）的 Kotlin 项目，提供 YAML 补全与导航、结构诊断、每模块 run/test 执行配置，以及 `kotlin test` 输出解析为测试树。

本插件是 **CLI 的薄壳包装**：所有语义（编译、测试、诊断、运行）都来自 Toolchain CLI（`kotlin`，0.14.1）子进程的输出，插件本身不做编译器集成（见 `docs/adr/0001-thin-cli-wrapper.md`）。

## 能力说明

`plugin.toml` 声明的 `[capabilities] required`，每条理由：

| 能力 | 理由 |
| --- | --- |
| `project.read` | 读取 `project.yaml` / `module.yaml` / `catalog.yaml` 及项目文件：YAML 补全与 definition 导航、结构诊断（unknown-key / missing-product / invalid-product-type / bad-dependency）、执行配置导出、项目识别。**发布诊断也由本能力解锁**（SDK `host.rs:2097-2099`；`diagnostics.publish` 这个名字在插件 API 1.24 并不存在，`openidea-plugin check` 实证报 unknown capability，故不声明）。 |
| `project.write` | 在打开的项目内创建/修改文件（一期实现按需才会真正写入；声明为安装授权边界）。 |
| `process:kotlin` | 运行 Toolchain CLI 子进程：每模块 `kotlin run` / `kotlin test`（执行配置）、`kotlin build`（show-problems 命令的 boxed 诊断来源）、`kotlin test --format=teamcity`（测试树主路）。代码统一用声明名 `kotlin`（`src/cli.rs:7` 的 `KOTLIN_PROGRAM` 常量）调用，授权时由宿主按 PATH 解析并固定（绝对路径 + 内容哈希）；Windows 上 `.bat` wrapper 由 PATH 解析机制处理（Task 1 已用 `openidea-plugin check .` 实证 `process:kotlin` 声明名被接受）。 |
| `events` | 订阅生命周期事件：`FilesChanged` 时在项目根下配置文件变动后刷新项目识别状态项；项目 activate/deactivate 时设置 `kotlinToolchain.active` 上下文键。 |
| `storage` | 插件级 KV 持久化：`show-problems` 记录上一轮发布过诊断的路径清单（`kotlin-toolchain/published-problems`），构建通过后对旧路径发布空集清掉残留诊断；后续缓存（catalog keys 等）复用同一存储。 |

`plugin.toml` 另声明一条 `[capabilities] optional`：

| 能力 | 理由与降级语义 |
| --- | --- |
| `code.semantics`（可选） | LSP-first 语义查询（计划二 Task 4）：`.kt` 文件的 definition / hover 优先走宿主 language server（`Project::lsp_definition` / `lsp_hover_info`，API 1.21，仅可信工程且事件驱动 provider 内调用）。**降级语义**：工程未授此能力或不可信（LSP 报错）、LSP 返回空集时，definition 静默落自研正则路线（`src/kotlinnav.rs::definition_at`，本文件 `class/fun/object` 声明命中），hover 返回 None——无任何弹窗或行为异常，与未声明该能力时完全一致。 |

## 功能

- **配置补全 + 导航**：`module.yaml` / `project.yaml` 的键补全（单源键表 `schema_keys.rs`，`$libs.*` / `$catalog.*` 引用补全）与 definition 跳转。
- **结构诊断**：YAML 编辑即时校验——unknown-key（未知键）、missing-product（product 引用不存在）、invalid-product-type（product 类型非法）、bad-dependency（依赖引用坏）。
- **每模块执行配置**：从 `project.yaml` / `module.yaml` 自动导出每个模块的 run 与 test 配置（`kotlin run -m <id>` / `kotlin test -m <id> --format=teamcity`）；超过 900 条按 run 优先截断并记 Warn 日志。
- **run 目标扩充（计划二 Task 2）**：app 型 product（android/ios/macos/linux/windows/wasm-js/js）按映射表发 `run -m <id> -p <platform>` 配置（`-p` 只接受叶平台名，0.14.1 实测；ios/app 默认 `iosSimulatorArm64`）；`settings:` 下 `compose: enabled` 的模块追加 Compose Hot-Reload 配置（`--compose-hot-reload`，kmp 库需含 jvm 平台，自动加 `-p jvm`）；Ktor/Spring 模板模块（product: jvm/app）由通用 run 配置覆盖。
- **从模板初始化项目（计划三 Task 4）**：命令「Kotlin Toolchain: Init From Template」（id `kt-init`）是 `kotlin init` 的薄封装。arg 传模板 id，四模板清单（本机 `kotlin init --help` 实测）：`jvm-cli` | `kotlin-multiplatform-library` | `ktor-server` | `spring-boot-kotlin`。命令始终追加 `--no-ai`（`src/cli.rs::kotlin_init_command` 无条件带上，非交互必需），另带 `--no-git`；经 `process:kotlin` 授权（required 已含）。
- **快速运行 / 测试命令（Task 14）**：`Run Kotlin (current module)` / `Test Kotlin (current module)`（id `run-kotlin` / `test-kotlin`）把当前模块的 run/test 配置经 `host::start_run` 启动。挂载菜单：`.kt` 文件的编辑器右键、项目视图右键（选中项向上找最近 `module.yaml` 定位模块）。
- **一次性命令批（计划二 Task 2）**：`Kotlin Toolchain: Clean / Check / Package / Convert Project / Jaeger` 五个命令（id `kt-clean` / `kt-check` / `kt-package` / `kt-convert` / `kt-jaeger`），全部经 `host::open_log_tab` 委托宿主 spawn 并跟随输出（`kotlin clean`、`kotlin check`、`kotlin package`、`kotlin tool convert-project`、`kotlin tool jaeger`）。
- **剩余 CLI 薄封装命令（P3 批）**：补齐实测 CLI 命令面的日志 tab 转发——`kt-consent <give|revoke|show>`（`data-collection-consent`）、`ide-integration` 四个子命令（`kt-ide-commonize` / `kt-ide-generate-klibs` / `kt-ide-manage-xcode` / `kt-ide-prepare-compose-resources`）、`kt-update`、四个 JDK 工具（`kt-jdk-jstack` / `kt-jdk-jmap` / `kt-jdk-jps` / `kt-jdk-jcmd`，工具参数经 `--` 透传）、`kt-klib`（`--kotlin-version` + `--` 后位置参数）与 `kt-xcode-integration`。选项一律按 `src/cli.rs` 官方选项表透传（均经本机 `--help` 实测）；descope：`clean-shared-caches`（`clean --shared` 的废弃别名）、`generate-completion`（交互 shell 补全脚本，IDE 日志 tab 无意义）、裸 `tool jdk`（无子命令时什么都不跑）。
- **show 家族视图（计划二 Task 3）**：工具窗口「Kotlin Show」（视图 id `kotlin-show`）展示 `kotlin show` 的结构化输出；命令 `Show Modules / Show Tasks / Show Dependencies` 分别 reveal 视图并拉取 `kotlin show modules / tasks / dependencies`。CLI 失败或无输出时视图显示错误节点（不 panic）；工具栏刷新按钮重拉（每次渲染即重新拉取，不在 provider 热路径）。子命令名以 0.14.1 `kotlin show --help` 字节级实测为准。
- **测试输出解析**：test 配置运行时把输出解析为测试树——主路 `--format=teamcity` 机器可读事件流（`##teamcity[...]`，含中文 `|0x....` Unicode 转义解码），pretty 文本输出作回退；`select_tests` 把 IDE 内选中测试映射为 `--include-classes=<FQN>` 参数。
- **Show Problems 命令**：菜单命令「Kotlin Toolchain: Show Problems」运行 `kotlin build`，把 boxed 编译错误输出解析为逐文件编辑器诊断。
- **控制台位置链接（P2①）**：`kotlin` 输出中的 `file:line:col` 链接点击回调由命令 `Kotlin Toolchain: Open Location`（id `kotlin-toolchain.open-location`）处理，跳转到对应文件的行列位置（宿主要求目标命令在 `[[contributes.commands]]` 中声明，故单列）。
- **手动同步命令**：「Sync Kotlin Toolchain Project」（id `sync`）手动重读 `project.yaml` / `module.yaml`，刷新状态项与 `kotlinToolchain.active` 上下文键（FilesChanged 自动刷新之外的手动入口）。
- **Kotlin 源码索引（Task 13，降级自研）**：插件声明 `[[contributes.documentIndexers]] extensions = ["kt"]` 并提供 `.kt` 的 definition / diagnostics provider——宿主提供语法符号，插件补 definitions/references 边（跨文件跳转仍受已知限制第 7 条约束）。
- **编辑器提示与重命名（计划二 Task 7）**：YAML 内 inlay-hints（`$catalog` GAV 内联提示 / product 平台提示）与 rename provider（`$catalog.<key>` 跨文件重命名）；`.kt` 内 semantic-tokens 高亮（Task 12）。
- **Search Everywhere 类目（计划二 Task 7）**：自定义类目「Kotlin Toolchain」（id `kotlin-toolchain`），可搜模块名 / catalog 键 / yaml 键三类符号；catalog 键的定位语义为锚到**真实声明位置**（`[libraries.<key>]` 节或 inline 声明处），三类真源分别在 `module.yaml` 模块声明、`module.yaml` libraries 段、yaml 键本身。
- **结构视图（Task 11）**：工具窗口「Kotlin Toolchain」（视图 id `kotlin-structure`）树形展示 project → modules → product；`project.yaml` / `module.yaml` 按路径应用文件图标（`icons/project.svg` / `icons/module.svg`）。
- **项目识别 + 状态项 + 刷新**：打开项目时检测根下 `project.yaml` 识别 Toolchain 项目，设置状态项（id `kotlin-toolchain`，tooltip 列模块数）与 `kotlinToolchain.active` 上下文键；`FilesChanged` 事件下配置文件变动时自动刷新状态项（run 配置为导出型，宿主自动重读）。

## 已知限制（如实）

1. **`.kt` LSP 降级**：本插件不提供 Kotlin 源码的语义 LSP（无跨文件类型解析），只有上述 YAML 结构级补全/诊断/导航。语义能力完全依赖 CLI 子进程。
2. **调试为手动 attach**：插件不自动创建调试会话。步骤：先用插件的 run 配置启动程序，再在 IDE 中 **Attach to Process** 选择 `kotlin-debug-adapter` 进程。⚠️ 一期尚未在真机验证 attach 是否成功（lead 冒烟结果后续补记；若失败，调试移二期）。
3. **CLI 0.14.1 锚定**：
   - `kotlin show problems` 子命令在 0.14.1 **不存在**（实测 no such subcommand），诊断源改为解析 `kotlin build` 的 boxed 输出（Task 7 裁定）。
   - `select_tests` 生成的 `['test','--include-classes=<FQN>']` **不含 `-m`**，依赖配置 cwd 定位模块——集成期未实跑验证（移交 lead 冒烟）。
4. **多项目 set_context 全局键**：`kotlinToolchain.active` 是全局 context key，多项目窗口焦点切换时最后刷新者为准（Toolchain + Gradle 双项目场景未实测）。
5. **CLI 未来版本若改动 teamcity 格式，测试树仍可能漏掉部分用例**：主契约按 0.14.1（commit f53674b）真实采集的 fixture（`docs/fixtures/kotlin-test/sample-fail-teamcity.txt`）锚定。解析器现在能容错畸变或漂移的行与孤立事件：可恢复的用例会保留，并在测试树中显示一个警告节点（`Test output parsing warning - results may be incomplete`）列出无法解析的内容；但新输出格式仍需更新解析器才能完整识别。
6. **测试树依赖 `kotlin.bat` 经 cmd 调用，宿主进程 PATH 过长时 wrapper 检测发行版失败**：cmd 的命令行长度上限为 8191 字符，宿主进程 PATH 超过该长度时 `kotlin.bat` wrapper 检测发行版失败，报 `failed to detect the distribution version`（真机 dsm_mobile 实证：PATH 14595 字符触发）。非插件缺陷，宿主需缩短 PATH（如从 PATH 中移除冗余条目）。
7. **`.kt` 语义跳转为单文件降级**：definition 只在当前打开的 `.kt` 文件内解析（Task 13 自研索引边），跨文件跳转需安装 kotlin-lsp，本插件不提供。

## 验证

- `cargo test`：**60 passed; 0 failed**（对 SDK mock host 的原生逻辑测试）。
- `openidea-plugin build .`：通过 → `dist/plugin.wasm`（485.4 KiB，plugin API 1.24，wasm32-wasip2 release）。
- `openidea-plugin check .`：通过（`ok`）。
- 截图：TODO（真机冒烟截图路径待 lead 冒烟后补记，不 commit 截图文件）。

## 构建与安装

```sh
cargo test                # 逻辑测试（mock host）
openidea-plugin build .   # → dist/plugin.wasm
openidea-plugin check .   # 像安装一样校验清单与贡献
openidea-plugin link .    # 在 IDE 中加载本目录（Settings › Plugins）
```

`build` 只产出 `dist/plugin.wasm`；完整安装包还需要 `plugin.toml` 与 `icons/`。`scripts/sync-install.ps1` 把三者组装成完整包目录 `dist/plugin/` 并用 `openidea-plugin check` 校验：

```sh
pwsh -File scripts/sync-install.ps1            # 组装 + 校验 dist/plugin/
pwsh -File scripts/sync-install.ps1 -Install   # 另同步到 IDE 插件目录（OPENIDEA_PLUGINS_DIR 或 %APPDATA%\ai.l0ng.openidea\plugins）下的 <id>/
pwsh -File scripts/sync-install.ps1 -To <dir>  # 另同步到指定目录
```

说明：`openidea-plugin` CLI 本身没有 install 子命令（`--help` 实证）；当前开发机用 `link .`（links.json 指向本仓库根目录，根下 plugin.toml + icons/ + dist/plugin.wasm 齐备，无需额外同步）。`-Install` 按已安装包约定（插件目录下按 plugin id 命名的目录，manifest 在根）同步完整包，用于非 link 的正式安装路径。
