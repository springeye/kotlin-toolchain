# ADR 0001: 薄壳包 CLI（Thin CLI Wrapper）

## Context

JetBrains 的 Kotlin Toolchain plugin（31850）深度集成 IDE 平台的编译器、运行器与调试器。OpenIDEA 插件生态没有等价的编译器集成 API；但 Toolchain 官方 CLI（`kotlin`，本项目锚定 0.14.1）已经提供完整的语义能力：`build`（编译 + 逐文件错误输出）、`run` / `test`（按模块执行，`--format=teamcity` 提供机器可读事件流）。插件要复刻 31850 的用户体验，必须决定语义能力的来源。

## Decision

插件做成 CLI 的**薄壳包装**：不做任何编译器/工具链集成，所有语义信息都来自 `kotlin` 子进程的输出，由插件解析后映射到插件 API（诊断、测试树、执行配置）。插件自身的代码只做四件事：YAML 结构级补全/诊断/导航（纯文本解析，无语义）、把 `project.yaml`/`module.yaml` 导出为 run/test 配置、解析 CLI 输出为诊断与测试树、项目识别与状态刷新。

代价与对策：
- **输出格式漂移风险**：CLI 升级改变 boxed 错误输出或 teamcity 事件格式会静默破坏诊断/测试树。对策：用真实采集的 fixture 锚定 0.14.1（`docs/fixtures/kotlin-test/`，含 `--format=teamcity` 采样），CLI 版本升级时以 fixture 对比回归；README 已知限制中如实注明。
- **CLI 子命令缺失**（如 0.14.1 无 `show problems`）不视为插件缺陷，改用可用子命令（解析 `kotlin build` boxed 输出）并在文档注明。

## Consequences

- 优点：零编译器集成成本；插件行为与官方 CLI 严格一致（用户终端里能跑的，插件也能跑）；CLI 升级只需更新解析与 fixture。
- 限制：`.kt` 源码无语义 LSP（只有 YAML 结构级）；诊断/测试树质量受 CLI 输出格式约束（多文件 boxed 输出、模块名特殊字符等形态未完全实测）；调试只能手动 attach（先 run 配置启动，再 IDE Attach to Process 选 `kotlin-debug-adapter`）。
