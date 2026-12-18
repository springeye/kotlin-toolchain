# OpenIDEA Kotlin Toolchain 插件 一期实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 一个 OpenIDEA 0.1.60（插件 API 1.24.0）WASM 插件：识别 Kotlin Toolchain 项目，为 module.yaml/project.yaml/catalog 提供补全·诊断·导航，为每个模块自动出 run/test 配置，解析 `kotlin test` 输出成测试树。

**Architecture:** 薄壳包 Toolchain CLI。插件 Rust WASM 组件实现 `Providers`/`DiagnosticsProvider`/`ExecutionConfigurations`/`TestResults` 四个 trait；运行执行委托 `kotlin run/test/show`（`process:kotlin` 授权）；所有单元测试跑在 SDK 的 `MockHost` 上（native，`cargo test`）。

**Tech Stack:** Rust (edition 2024, wasm32-wasip2)、openidea-plugin SDK（git tag v0.1.60）、serde + serde_yaml、openidea-plugin CLI（build/check/link）。

**Spec:** `docs/specs/2026-12-15-kotlin-toolchain-plugin-design.md`

## Global Constraints

- 插件 id `springeye.kotlin-toolchain`；`engines.openidea = "^1.24"`；SDK 依赖 `git = "https://github.com/l0ng-ai/openidea", tag = "v0.1.60"`（脚手架已生成，勿改）。
- 目标 `wasm32-wasip2`；`crate-type = ["cdylib", "rlib"]`；`[workspace]` 独立。
- capabilities（plugin.toml `[capabilities] required`）：`project.read`、`project.write`、`process:kotlin`、`events`、`diagnostics.publish`（以 `openidea-plugin check` 实际报错为准增删；每条在 README 写理由）。
- 运行配置 `program` 必须是已声明且已授权的 `process:` 名。本机 CLI 是 `~/.local/bin/kotlin.bat` wrapper——授权名按 `openidea-plugin check`/IDE 实测裁定（Task 1 先验证 `kotlin` 能否被接受，不能就改用 wrapper 绝对路径或换名）。
- CLI 输出/schema 锚定 **0.14.1**（本机实测 `kotlin --version`）；解析函数全部是纯函数 + fixture 测试，fixture 头部注明来源版本。
- 布局：插件源码在仓库根（`plugin.toml`/`Cargo.toml`/`src/`/`schema/`/`tests/`）；`_ref_openidea*/`、`target/`、`dist/` 进 .gitignore。
- 提交说明（英文）一律写成 UTF-8 文件后 `git commit -F <file>`（控制台提交说明必乱码的既有纪律）。
- 每个任务结束跑 `cargo test --manifest-path Cargo.toml`（全绿才 commit）；任务内新测试先写先失败。

## Review Focus

1. **wrapper 程序名解析**：`process:kotlin` 在 Windows 上能否匹配 `kotlin.bat`？期望：配置里填 `kotlin` 能启动。→ Task 1 Step 4 实测钉死。
2. **CLI 输出版本漂移**：`kotlin show problems`/`test` 输出 0.14.1 与文档 0.15 可能不同。期望：解析器带版本探测，不认识就整批降级为普通输出、不产生错误诊断。→ Task 6/7 各有 unknown-format fixture 测试。
3. **export 回调无窗口上下文**：`execution_configurations(root)` 里禁止调任何窗口类 host API（pick/input/notify）；只允许 fs 读取。→ Task 5 测试断言导出路径不触窗口 API（mock 捕获）。
4. **超大项目**：配置列表被 host 限制 1000 条/4 MiB。期望：超过 900 条截断并记 log。→ Task 5 测试。
5. **catalog 变体**：`catalog.yaml` 可能不存在/多处。期望：`$catalog.key` 补全在无 catalog 时静默为空、不报诊断。→ Task 3 测试。

---

### Task 1: 仓库骨架 + wrapper 程序名裁定

**Files:**
- Create: `Cargo.toml`、`plugin.toml`、`src/lib.rs`、`src/main.rs`(无,删除)、`.gitignore`、`README.md`（从 `kt-toolchain-scaffold/` 移入根目录后改造）
- Delete: `kt-toolchain-scaffold/`（移走后删除）

**Interfaces:**
- Produces: `plugin.toml` 含 `[[contributes.runConfigurations]] files = ["project.yaml", "module.yaml"]`、`[[contributes.providers]] kinds = ["completion","definition"] languages = ["yaml"]`、`[[contributes.providers]] kinds = ["diagnostics"] languages = ["yaml"]`；`src/lib.rs` 的 `Main` 结构与 `register_plugin!(Main, providers, diagnostics, execution_configurations, test_results)` 骨架（trait 先用默认实现）。
- Produces: `src/cli.rs` 中 `pub fn kotlin_command(args: &[&str]) -> Command`（统一入口，后续任务共用）。

- [ ] **Step 1: 移动脚手架到仓库根**（`Move-Item kt-toolchain-scaffold/* .`，删空目录），`.gitignore` 加 `_ref_openidea/`、`_ref_openidea_core/`、`target/`、`dist/`、`.scratch/`。
- [ ] **Step 2: plugin.toml 写入 contributes/capabilities**（上面 Interfaces 列的确切键；`engines.openidea = "^1.24"`，description 概括一期功能）。
- [ ] **Step 3: src/lib.rs 骨架**：`Main` 实现 `Plugin`（`run_command` 暂只处理 `show-problems` 占位返回 Err），四个 trait 空实现 + `register_plugin!(Main, providers, diagnostics, execution_configurations, test_results)`；`src/cli.rs`：
  ```rust
  pub fn kotlin_command(args: &[&str]) -> Command
  ```
- [ ] **Step 4: 验证构建与 wrapper 名**：`openidea-plugin build .`；`openidea-plugin check .` 通过（若 `process:kotlin` 因 wrapper 被拒，改为实测接受的名字并把裁定写进 README「能力说明」与 AGENTS.md 备忘）。
- [ ] **Step 5: `cargo test`（默认测试通过）+ commit**「Task 1: 插件骨架与能力声明」。

### Task 2: project.yaml/module.yaml 数据模型与解析

**Files:**
- Create: `src/model.rs`、`tests/fixtures/ktapp/module.yaml`、`tests/fixtures/ktapp/project.yaml`、`tests/fixtures/ktapp/catalog.yaml`（手工造的最小 Toolchain 项目，锚 0.14.1 字段）
- Test: `src/model.rs` 内 `#[cfg(test)]`（MockHost 不需要，纯解析）

**Interfaces:**
- Produces:
  ```rust
  pub struct ToolchainModule { pub id: String, pub path: String, pub product: Option<ProductKind> }
  pub enum ProductKind { JvmApp, JvmLib, Kmp, Other(String) }
  pub struct ToolchainProject { pub root: String, pub modules: Vec<ToolchainModule>, pub catalog_keys: Vec<String> }
  pub fn parse_module_yaml(text: &str, path: &str) -> Result<ToolchainModule, String>
  pub fn parse_catalog_keys(text: &str) -> Vec<String>
  pub fn read_project(root: &str, read: &dyn Fn(&str) -> Option<String>) -> ToolchainProject
  ```
  `read_project` 以注入的 `read` 闭包读文件（wasm 下传 `host` 读文件封装，测试传内存 map），使解析可单测。

- [ ] **Step 1: 写失败测试**：parse_module_yaml 解析 fixture（断言 module id 来自路径、product kind 正确）；`$catalog.ktor` 式依赖抽 key；缺 product 的模块 `product: None`；坏 YAML 返回 Err。
- [ ] **Step 2: 跑测试确认失败**（`cargo test parse` → 编译错/FAIL）。
- [ ] **Step 3: 实现** serde 结构体 + `serde_yaml` 反序列化（模块 id = module.yaml 相对 root 的目录名；product kind 由 `product.type`/`platforms` 映射，未知归 `Other`）。
- [ ] **Step 4: 测试通过** + commit「Task 2: Toolchain 配置数据模型」。

### Task 3: yaml 补全与 $catalog 导航

**Files:**
- Modify: `src/lib.rs`（providers 接线）、Create: `src/completion.rs`
- Test: `src/completion.rs` 内测试

**Interfaces:**
- Consumes: Task 2 的 `parse_catalog_keys`、`read_project`。
- Produces:
  ```rust
  pub fn module_yaml_completions(line_prefix: &str, at_line_start: bool) -> Vec<CompletionItem>
  pub fn catalog_completions(catalog_keys: &[String], typed: &str) -> Vec<CompletionItem>
  pub fn catalog_definition(doc_path: &str, text: &str, at: Position) -> Option<Location>
  ```
  补全键集按行首缩进分层：顶层（`product`/`dependencies`/`settings`/`repositories`/`aliases`/`apply`/`layout`…）、二级（`product.type` 取值、`settings.compose.enabled` 等常用键）——键表写死在 `src/completion.rs` 常量，注释注明锚 0.14.1。

- [ ] **Step 1: 失败测试**：顶层缩进给全键表；`dependencies:` 下一级给 `$catalog.` 前缀项；输入 `$catalog.k` 过滤出 fixture catalog 的 key；catalog_definition 定位 `catalog.yaml` 对应行（找不到返回 None）。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现** 常量键表 + 前缀过滤（UTF-16 语义无需处理，yaml 补全按 label startsWith）。
- [ ] **Step 4: 测试通过。**
- [ ] **Step 5: lib.rs 接线**：`impl Providers` 里 language=="yaml" 且 path 以 `module.yaml`/`project.yaml` 结尾时调上面函数（catalog keys 来自 `read_project`）；`definition` 调 `catalog_definition`。MockHost 测试：`mock.open_editor("/proj/module.yaml","yaml","dependencies:\n  - $catalog.k\n",&[])` 断言补全/定义非空。commit「Task 3: yaml 补全与 catalog 导航」。

### Task 4: module.yaml 结构诊断

**Files:**
- Modify: `src/lib.rs`（diagnostics 接线）、Create: `src/diagnostics_check.rs`
- Test: `src/diagnostics_check.rs` 内测试

**Interfaces:**
- Consumes: Task 2 解析。
- Produces:
  ```rust
  pub fn check_module_yaml(text: &str) -> Vec<Diagnostic>
  ```
  规则（锚 0.14.1）：未知顶层键 → Warning「unknown key」；`product` 缺失 → Error；`product.type` 非法值 → Error；`dependencies` 项既非 `$catalog.` 前缀又非 `module:`/合法坐标 → Warning。Range 覆盖该键名行（简化：整行）。

- [ ] **Step 1: 失败测试**（每条规则一个 fixture 字符串断言 severity/message/line）。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现**（逐行扫描 + 键表查重，复用 Task 3 键表常量）。
- [ ] **Step 4: 通过。**
- [ ] **Step 5: lib.rs 接线** `impl DiagnosticsProvider`（yaml 且 module.yaml/project.yaml 路径才检查）+ MockHost `refresh_diagnostics` 测试。commit「Task 4: module.yaml 结构诊断」。

### Task 5: 每模块 run/test 执行配置

**Files:**
- Modify: `src/lib.rs`（execution_configurations 接线）、Create: `src/runconfigs.rs`
- Modify: `plugin.toml`（确认 `[[contributes.runConfigurations]] files` 已在 Task 1）
- Test: `src/runconfigs.rs` 内测试

**Interfaces:**
- Consumes: Task 2 `read_project`（wasm 接线用 `Project::read_file`，签名 `pub fn read_file(&self, path: &str) -> Result<String, Error>`）；`kotlin_command`。
- Produces:
  ```rust
  pub fn configurations_for(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<PluginExecutionConfiguration>
  ```
  规则：每个模块出一条 test 配置（`kotlin test -m <id>`，`test: true`，`framework: Some("plugin")`）；有 `JvmApp` product 的模块另出一条 run 配置（`kotlin run -m <id>`）。id 形如 `kt:<module>:run` / `kt:<module>:test`；name 形如 `<module> (Toolchain run)`。>900 条截断 + `host::log`。`output_mode: OutputMode::Pipes`。**导出回调内只做 fs 读取，禁止窗口 API。**

- [ ] **Step 1: 失败测试**：两模块一 app 一 lib 的内存项目 → 3 条配置（2 test + 1 run），断言 program=="kotlin"、args、test 标志、framework；900+ 模块 → 截断 900 且不 panic；无 kotlin 授权场景不在此测（host 侧职责）。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现。**
- [ ] **Step 4: 通过。**
- [ ] **Step 5: lib.rs 接线** `impl ExecutionConfigurations`（root 无 project.yaml/module.yaml 时返回空）+ MockHost 写入 fixture 文件后导出测试。commit「Task 5: 每模块 run/test 配置」。

### Task 6: kotlin test 输出解析为测试树

**Files:**
- Create: `src/testparse.rs`、`tests/fixtures/kotlin-test-output-0.14.1.txt`（真实跑一次 `kotlin test -m <m>` 的输出拷贝，头注版本）
- Modify: `src/lib.rs`（test_results 接线）

**Interfaces:**
- Produces:
  ```rust
  pub struct TestOutputParser { buf: String }
  impl TestOutputParser {
      pub fn new() -> Self
      pub fn feed(&mut self, chunk: &str) -> Vec<PluginTestEvent>   // 保留残行
      pub fn select_args(&self, tests: &[Vec<String>]) -> Option<Vec<String>>  // --include-classes argv
  }
  ```
  解析锚 0.14.1 输出（先真实跑 fixture 项目采样）；**无法识别的格式：返回空、绝不产出错误事件**（host 会回退内置解析器）。

- [ ] **Step 0: 采样**：对 `tests/fixtures/ktapp` 真实执行 `kotlin test`，输出存 fixture（若 Toolchain CLI 未安装则用文档示例造 fixture，头注「来源：文档非实测」）。
- [ ] **Step 1: 失败测试**：suite started/test passed/failed（含 message 与 location）→ 对应事件；跨 chunk 残行合并；unknown 格式 fixture → 空。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现** 逐行状态机（残行缓冲）。
- [ ] **Step 4: 通过。**
- [ ] **Step 5: lib.rs 接线** `impl TestResults`（`parse` 委托 parser，按 config id 分桶存 `Main` 内 `HashMap`；`select_tests` 返回 `Some(select_args)`）。commit「Task 6: 测试输出解析」。

### Task 7: `kotlin show problems` → 编辑器诊断

**Files:**
- Create: `src/problems.rs`、`tests/fixtures/problems-output-0.14.1.txt`
- Modify: `src/lib.rs`（命令 `show-problems` 实装）

**Interfaces:**
- Consumes: `kotlin_command`、`host::run_command(&Command, Some(&project), None) -> Result<ProcessOutput, Error>`（`ProcessOutput.stdout/stderr`）。
- Produces:
  ```rust
  pub fn parse_problems_output(text: &str) -> Vec<(String, Diagnostic)>  // (绝对路径, 诊断)
  ```
  命令 `show-problems`：invoking_project → `kotlin show problems` → parse → 逐文件 `host::publish_diagnostics`（需 `diagnostics.publish` 授权；版本探测失败则通知「无法解析输出」且不发布）。命令在 plugin.toml 贡献 `Kotlin Toolchain: Show Problems`。

- [ ] **Step 1: 失败测试**（fixture 含 ≥1 错误 ≥1 警告行 → 路径/severity/行列正确；unknown 格式 → 空）。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现** 解析器 + 命令体。
- [ ] **Step 4: 通过。**
- [ ] **Step 5: commit「Task 7: show problems 诊断映射」。**

### Task 8: 项目识别、状态项与事件刷新

**Files:**
- Modify: `src/lib.rs`（activate / handle_events）
- Test: `src/lib.rs` 内新增测试

**Interfaces:**
- Produces: `pub fn is_toolchain_project(root: &str, read: &dyn Fn(&str) -> Option<String>) -> bool`；`activate` 里 `host::subscribe(EventKind::FilesChanged)`、`host::set_context("kotlinToolchain.active", true/false)`、状态项 id `"kotlin-toolchain"`（text `Kotlin Toolchain`，tooltip 列模块数）；`handle_events` 收到 FilesChanged 且根下配置文件变动时：更新状态项 + `host::upsert_run_configuration` 无需（导出型自动刷新）。

- [ ] **Step 1: 失败测试**：内存项目有 project.yaml → true；只有 build.gradle.kts → false；MockHost activate 后 context 已置（mock 断言）。
- [ ] **Step 2: 确认失败。**
- [ ] **Step 3: 实现。**
- [ ] **Step 4: 通过 + 全量 `cargo test`。**
- [ ] **Step 5: commit「Task 8: 项目识别与状态刷新」。**

### Task 9: 手动 attach 调试实验 + README + 打包验收

**Files:**
- Modify: `README.md`（能力说明：每条 capability 理由、已知限制——.kt LSP 降级、调试手动 attach 步骤）、Create: `docs/adr/0001-thin-cli-wrapper.md`（惰性：3 段记录薄壳决策）
- Modify: `plugin.toml`（如需补 `diagnostics.publish` 等 check 报的能力）

**Interfaces:** 无代码接口；产出验证记录写入 README「验证」节。

- [ ] **Step 1: `openidea-plugin build .` + `openidea-plugin check .` 通过**。
- [ ] **Step 2: 真机冒烟**：`openidea-plugin link .` → OpenIDEA 打开 `tests/fixtures/ktapp`（或 dsm_mobile）：①项目识别状态项出现；②打开 module.yaml 有补全/诊断；③ Run 面板出现每模块配置且 test 配置跑通、测试树渲染；④`kotlin run` 配置启动成功；⑤手动 attach 实验：先 Run 再 IDE Attach to Process 选 kotlin-debug-adapter——记录成败，失败则 README 注明调试移二期。全程截图贴 README（不 commit 截图，README 留路径）。
- [ ] **Step 3: README 能力理由表 + 已知限制；ADR。**
- [ ] **Step 4: `cargo test` 全量 + commit「Task 9: 打包验收与文档」。**

## 执行注记

- 需要 GLM 系子代理时显式指定 provider/model；审查/实现子代理模型按全局规则选 GLM。
- 所有长命令（build/test/kotlin）后台跑，不占前台 timeout。
- Task 9 Step 2 需要 GUI 验证时优先 Tauri MCP（`pnpm dev:status` 查端口），不可用再用 Computer Use。
