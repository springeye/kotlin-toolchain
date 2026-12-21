# PR 跟踪评审执行细则

英文主版：[agent-pr-review.md](agent-pr-review.md)

通用规则见 [AGENTS.md](../AGENTS.md)（AI 巡检一节与巡检共用约定）及 [Issue 巡检细则](agent-issue-patrol.zh-CN.md)。

## 执行主体、授权与范围

- **执行主体**：主会话只做调度与汇报。所有巡检动作（含只读扫描、评审、评论与贴标签）一律派发子代理执行。子代理模型选择遵守北京时间分时段规则：工作日 09:00–12:00、14:00–18:00（不含中国法定节假日）为高峰时段，只能使用 GLM 系模型；其余时段可使用 DeepSeek。派发时必须显式指定模型。GitHub 回复遵循对方语言（默认英文）；给维护者的巡检汇报用中文。
- **默认授权**：发表评审与评论、维护 `awaiting-merge-confirmation` 标签、诊断 CI 失败，以及在 PR 验证 worktree 内不改作者代码地做本地验证。不得修改作者代码或作者的 PR 分支。
- **须维护者明确授权**：合并（含开启 auto-merge 或 merge queue）、版本发布、tag 推送（`v*`）以及签名相关操作。本仓库 PR 与跨仓库注册表 PR 均适用。评审通过、标签或沉默都不构成授权；授权绑定当前 head SHA，执行任何获授权动作前必须立即复核，head 变化则重新请求授权。发版、tag 推送与签名留给维护者执行。
- **禁止操作**：修改主工作区、修改作者代码或分支、关闭 PR 或 Issue、发布版本、执行部署、操作生产数据。CI 不自动重跑、不自动批准、不自动取消；工作流审批、重跑与取消留给维护者，失败一律报告维护者诊断。
- **巡检范围**：本仓库（`origin` = `springeye/kotlin-toolchain`）所有打开的 PR（含 Draft），以及上轮未结项。跨仓库注册表 PR 也在范围内：位于 `l0ng-ai/openidea-plugins`、由 `.github/workflows/publish.yml` 自动创建（head 为 `springeye:publish/<version>`，标题为 `Update springeye.kotlin-toolchain to <version>`）。跟踪 head/base SHA、评论与评审、CI 与可合并状态；对注册表 PR 还要核对版本条目、包 URL、SHA-256 与 release 资产及已发布 `plugin.toml` 版本一致。不得修改注册表 fork 或分支。

## 评审、验证与 CI 处理

- 按目标仓库受信任版本的规则评审，每轮一次性反馈。评审与结论绑定当前 head SHA；发布前重新拉取 PR 并复核 head SHA。head 或影响结论的 base 变化后重新验证并复审；跟踪此前评审意见是否已解决。
- **PR 验证 worktree**：默认位于 `<git-common-dir>/agent-patrol/pr-verify-worktree`，仅由 PR 巡检随 `prs.lock` 独占使用。严禁复用 Issue 写入 worktree 或 `workspace-write.lock`，也不得在主工作区检出或测试。以分离头指针检出 PR head；验证前后（含失败或上次中断残留）执行 `git reset --hard` 与 `git clean -fd` 清理构建/测试副产物，结束时保持 worktree 干净且为分离头指针。不得修改或推送作者代码。
- **验证**：最低门禁为 `cargo test`（写作时基线 389 测全绿；报告实际结果），并按改动范围补跑 CI 等价检查：`cargo fmt --check`、`cargo clippy --all-targets`、schema 幂等 `python scripts/extract_schema_data.py --check`、工作流 lint（改动涉及 `.github/workflows/` 时：`actionlint` + `python scripts/lint_workflow_plumbing.py`）、wasm release 构建 `cargo build --release --target wasm32-wasip2`。记录命令或 Actions 链接、结果与缺口。除非明确授权，巡检不运行 `scripts/sync-install.ps1`。任何临时本地探针都不得进入 PR 分支。
- **CI 失败**：绝不自动重跑、批准或取消工作流。核对当前 head SHA 的最新工作流运行；失败时读取 Actions 日志，必要时在 PR 验证 worktree 本地复现，并向维护者报告：head SHA、run 与 job 链接、失败步骤与日志摘录、可能原因（产品断言失败还是基础设施/临时故障）及建议下一步。决定权始终留给维护者。若工作流等待首次审批，报告并留给维护者审批。
- **注册表 PR 处理**：评审注册表 diff 并监控其 CI、评审与合并状态；发现失败或问题时附链接与证据报告维护者。不得向注册表分支推送修复，也不得合并该 PR。

## 内部代理 PR

- 由主实现会话发起的 PR 带 `internal-agent` 标签，标题带 `[agent]` 前缀（今后内部分支使用 `agent/` 前缀）。这类 PR 是内部实现，不是外部贡献。
- 对此类 PR 的巡检处理：只做 CI 核查、执行验证门禁并汇报状态。绝不按外部贡献处理：不走贡献者回复流程、不加 `awaiting-*` 标签、不向"作者"自动回复（作者即维护者账号 `springeye` 本身）。
- 合并 `internal-agent` PR 仍须维护者明确授权，此规则不变。
- **常设授权（2026-12-19）**：作为上述规则的例外，维护者已常设授权巡检/主实现会话按编号顺序自动合并满足以下条件的 `internal-agent` PR：(a) 精确当前 head SHA 的 CI 检查全部通过；(b) 评审无阻塞性发现。CI 运行后 head 漂移、CI 失败、或任何非 docs/scripts 改动，仍回退为须维护者明确确认。每次合并需将 head SHA 与 merge commit 记入 `prs.json`。
- `internal-agent` PR（或任何 PR）合并后，巡检删除其在 origin 仓库的 head 分支（该 PR 在 `prs.json` 的记录增加 `branch_deleted` 字段）。跨 fork 托管的 head 跳过；open PR 的分支与 `main` 绝不动；删除失败须记录。若已合并 PR 的分支本就不存在（如合并时已自动删除），记为已删除并核实。

## 合并确认与标签流转

- 达到可合并标准：评审意见已解决、所需本地验证与相关 CI 完成（或已明确披露缺口）、无合并冲突，且当前 head SHA 已评审。
- 达到标准时，评论说明评审通过、等待合并确认，附 head SHA、验证结果、CI 状态与已知风险；添加 `awaiting-merge-confirmation` 并核对远端标签已生效，再请维护者确认。同一 head SHA 与同一结论只发一次。标签仅表示等待确认。
- 每轮复核所有带标签的 PR 并核对远端标签状态。出现 head 更新、base 变动使原结论失效、新的阻塞问题、转为 Draft 或 PR 关闭时，移除 `awaiting-merge-confirmation`（并核对移除）。复审通过后可重新添加。注册表 PR 遵循同样流转。
- **合并与 auto-merge**：没有维护者对当前 head SHA 的明确授权，绝不合并或开启 auto-merge、merge queue。获明确授权后，执行前立即复核远端 head SHA 仍等于获授权 SHA，并核对远端结果；head 变化则停止并重新请求授权。跨仓库注册表 PR 适用同一规则。

## 状态、扫描与 GitHub 写入校验

- 状态位于 `<git-common-dir>/agent-patrol/`，不入库。PR 巡检独占 `prs.json` 与 `prs.lock`，独立于 Issue 巡检的 `issues.lock`，两者各自独立运行。PR 验证 worktree 随 `prs.lock` 独占，不由写入锁保护。
- 在锁内用原子写入保存状态（同目录临时文件 + 原子替换）。`prs.json` 按仓库记录扫描、评审与回复水位；每个 PR 记录：仓库与编号、head/base SHA、Draft 与状态、可合并性、已读评论与评审 ID、未解决讨论串、已发评审/评论 ID、验证命令与结果、CI 状态与失败诊断、已核实标签状态、评审通过评论 ID 与 SHA、确认请求对应 SHA、注册表发布版本与包 SHA-256，以及待办项。
- 扫描成功才推进水位；失败保留待重试。状态丢失时从 GitHub 历史与远端现状恢复。无实质变化时只简报当前状态。
- GitHub 写入优先用 GitHub MCP 或 `gh issue/pr ... --body-file -`；若用 `gh api` 从 stdin 读正文必须用 `-F body=@-`，禁止 `-f body=@-`。每次评审、评论或标签变更后都须核对远端返回：正文非空且非 `@-` 等字面占位符、评审或评论确已记录、标签确已添加或移除。写入超时先查远端结果再重试。核对通过后才记为完成。
