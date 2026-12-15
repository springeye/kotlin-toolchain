# Kotlin Toolchain

An OpenIDEA plugin that recognizes Kotlin Toolchain projects: completion,
diagnostics and navigation for `module.yaml` / `project.yaml` / `catalog.yaml`,
automatic run/test configurations per module, and `kotlin test` output parsing.

```sh
cargo test                       # logic, against the SDK's mock host (native)
openidea-plugin build            # → dist/plugin.wasm, validated like an install
openidea-plugin check            # validate the manifest like an install
openidea-plugin link             # load this folder in the IDE (Settings › Plugins)
```

## 能力说明

`plugin.toml` 声明的 `[capabilities] required` 及每条理由：

| 能力 | 理由 |
| --- | --- |
| `project.read` | 读取 `project.yaml` / `module.yaml` / `catalog.yaml` 与项目文件，用于补全、导航与配置导出。 |
| `project.write` | 写入插件自身缓存/派生的项目辅助文件（一期实现需要时才会真正写）。 |
| `process:kotlin` | 运行 Toolchain CLI（`kotlin run/test/show`）：执行配置、诊断来源与测试输出解析。本机 CLI 是 `~/.local/bin/kotlin.bat` wrapper；`process:<program>` 授权按声明名 `kotlin` 在 PATH 上解析并固定（绝对路径 + 内容哈希），插件代码始终用声明名调用，Windows 上 `.bat` 由 PATH 解析机制处理。Task 1 已用 `openidea-plugin check .` 验证声明名 `kotlin` 被接受（见下方裁定）。 |
| `events` | 订阅生命周期事件（文件变更触发重新诊断、run 起止用于测试树）。 |

> 裁定：原计划列出的 `diagnostics.publish` 不是合法能力名——`openidea-plugin
> check .` 报 `unknown capability "diagnostics.publish"`；发布诊断（SDK
> `host::publish_diagnostics`）由 `project.read` 解锁（见 SDK capabilities
> 文档），故不再单独声明。

### wrapper 程序名裁定（Task 1）

- 结论：`plugin.toml` 与代码统一使用声明名 **`kotlin`**。
- 依据：`openidea-plugin check .` 只校验清单与贡献，`process:kotlin` 这种
  `process:<program>` 形式的授权按名字校验，不要求 `kotlin.exe` 存在；
  `.bat` wrapper 由授权时的 PATH 解析处理。若后续 IDE 实测运行 `kotlin`
  失败（wrapper 未被 pin），回退方案是在 Settings › Plugins 为该授权选择
  `kotlin.bat` 的绝对路径——无需改插件代码。

## Status

Phase 1 skeleton: manifest + capabilities declared, `Main` plugin skeleton with
empty `Providers` / `DiagnosticsProvider` / `ExecutionConfigurations` /
`TestResults` implementations, and a shared `kotlin_command` CLI entry point.
Features land task by task.
