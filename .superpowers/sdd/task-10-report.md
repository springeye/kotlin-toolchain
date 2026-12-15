# Task 10 报告：sync 命令与项目重扫

## 状态：完成

- 分支：feat/task10-sync-action（基线 74dcb2c）
- 测试：64 通过 / 0 失败（原 60 + 新增 4）
- `openidea-plugin build` 与 `openidea-plugin check` 均通过（check 输出 `contributes 2 × commands`）

## 改动

### plugin.toml
- 新增 `[[contributes.commands]] id = "sync"`，title「Sync Kotlin Toolchain Project」，category「Kotlin Toolchain」（同时给 show-problems 补了同 category；字段以宿主仓库 docs/en/plugins/guides/commands.mdx 实证支持的 id/title/category/when/icon 为准，未编造字段）。

### src/lib.rs
- 新增 `fn sync_command(ctx: &Invocation)`：
  - `ctx.project()` 取项目（对照 SDK 07f28f1：`Invocation::project() -> Result<ProjectRes>`，`.root()` / `.read_file()` 与 show-problems 同范式）；无 project 上下文返回 `Err("sync needs an open project window")`，不 panic。
  - `is_toolchain_project`（复用 Task 8）识别；非 Toolchain 项目 → `refresh_project_status`（清状态项 + `kotlinToolchain.active=false`）并 notify Info「当前项目不是 Kotlin Toolchain 项目」，返回 Ok(None)。
  - Toolchain 项目 → `model::read_project` 重扫，`refresh_project_status` 刷新状态项（tooltip 模块数）与 context key，notify「已同步：N 个模块」（有解析错误时追加「（M 个解析错误）」），返回 `Some("synced N modules, M parse errors")`。
  - 未调用任何窗口 pick/input API。
- `run_command` 增加 `"sync" => sync_command(ctx)` 分支。

### 测试（MockHost，TDD）
1. `sync_refreshes_status_and_notifies_module_count`：2 模块项目 → 状态项 tooltip 含 2、context flag=true、通知含「已同步」「2 个模块」。
2. `sync_notifies_parse_errors_in_summary`：损坏 module.yaml → 摘要含「1 个解析错误」。
3. `sync_on_non_toolchain_project_notifies_and_leaves_status_alone`：Gradle 项目 → 「不是 Kotlin Toolchain 项目」通知、无状态项、flag=false。
4. `sync_without_project_context_errors_gracefully`：无 project 上下文 → Err（MockHost 可能仍给默认项目，则降级为非 Toolchain 通知），均不 panic。

## 关注点
- 非 Toolchain 分支额外调用 `refresh_project_status`：语义是「sync 也负责纠正过期的 active=false/残留状态项」，与 Task 8 行为一致，未改 provider/解析落库语义。
- MockHost 在未设 project root 时仍可能提供默认 project（实测 `set_project_root(None)` 后 `invocation().project()` 仍成功），故无上下文测试用 match 同时接受 Err 与降级 Ok 路径；真实宿主无项目时走 Err 分支。
- 解析错误计数直接用 `ToolchainProject::errors.len()`（project.yaml 或 module.yaml 的 YAML 解析失败），缺文件不计为错误（与 read_project 现有语义一致）。
