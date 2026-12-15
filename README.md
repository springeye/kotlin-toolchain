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

## 功能

- **配置补全 + 导航**：`module.yaml` / `project.yaml` 的键补全（单源键表 `schema_keys.rs`，`$libs.*` / `$catalog.*` 引用补全）与 definition 跳转。
- **结构诊断**：YAML 编辑即时校验——unknown-key（未知键）、missing-product（product 引用不存在）、invalid-product-type（product 类型非法）、bad-dependency（依赖引用坏）。
- **每模块执行配置**：从 `project.yaml` / `module.yaml` 自动导出每个模块的 run 与 test 配置（`kotlin run -m <id>` / `kotlin test -m <id> --format=teamcity`）；超过 900 条按 run 优先截断并记 Warn 日志。
- **测试输出解析**：test 配置运行时把输出解析为测试树——主路 `--format=teamcity` 机器可读事件流（`##teamcity[...]`，含中文 `|0x....` Unicode 转义解码），pretty 文本输出作回退；`select_tests` 把 IDE 内选中测试映射为 `--include-classes=<FQN>` 参数。
- **Show Problems 命令**：菜单命令「Kotlin Toolchain: Show Problems」运行 `kotlin build`，把 boxed 编译错误输出解析为逐文件编辑器诊断。
- **项目识别 + 状态项 + 刷新**：打开项目时检测根下 `project.yaml` 识别 Toolchain 项目，设置状态项（id `kotlin-toolchain`，tooltip 列模块数）与 `kotlinToolchain.active` 上下文键；`FilesChanged` 事件下配置文件变动时自动刷新状态项（run 配置为导出型，宿主自动重读）。

## 已知限制（如实）

1. **`.kt` LSP 降级**：本插件不提供 Kotlin 源码的语义 LSP（无跨文件类型解析），只有上述 YAML 结构级补全/诊断/导航。语义能力完全依赖 CLI 子进程。
2. **调试为手动 attach**：插件不自动创建调试会话。步骤：先用插件的 run 配置启动程序，再在 IDE 中 **Attach to Process** 选择 `kotlin-debug-adapter` 进程。⚠️ 一期尚未在真机验证 attach 是否成功（lead 冒烟结果后续补记；若失败，调试移二期）。
3. **CLI 0.14.1 锚定**：
   - `kotlin show problems` 子命令在 0.14.1 **不存在**（实测 no such subcommand），诊断源改为解析 `kotlin build` 的 boxed 输出（Task 7 裁定）。
   - `select_tests` 生成的 `['test','--include-classes=<FQN>']` **不含 `-m`**，依赖配置 cwd 定位模块——集成期未实跑验证（移交 lead 冒烟）。
4. **多项目 set_context 全局键**：`kotlinToolchain.active` 是全局 context key，多项目窗口焦点切换时最后刷新者为准（Toolchain + Gradle 双项目场景未实测）。
5. **测试树 parser 对 CLI 未来版本 teamcity 格式漂移敏感**：解析器按 0.14.1（commit f53674b）真实采集的 fixture（`docs/fixtures/kotlin-test/sample-fail-teamcity.txt`）锚定；CLI 升级若改 teamcity 事件格式需同步 parser。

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
