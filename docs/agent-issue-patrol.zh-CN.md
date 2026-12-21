# Issue 巡检执行细则

英文主版：[agent-issue-patrol.md](agent-issue-patrol.md)

通用规则见 [AGENTS.md](../AGENTS.md)（AI 巡检一节与巡检共用约定）及 [PR 评审细则](agent-pr-review.zh-CN.md)。

## 执行主体、授权与范围

- **执行主体**：主会话只做调度与汇报。所有巡检动作（含只读扫描、诊断、评论与贴标签）一律派发子代理执行。子代理模型选择遵守北京时间分时段规则：工作日 09:00–12:00、14:00–18:00（不含中国法定节假日）为高峰时段，只能使用 GLM 系模型；其余时段可使用 DeepSeek。派发时必须显式指定模型。GitHub 回复遵循对方语言（默认英文）；给维护者的巡检汇报用中文。
- **默认授权**：评论 Issue、维护下方巡检标签、诊断、发方案；对低风险缺陷与获 `awaiting-implementation` 批准的实现，在专用写入 worktree 改码、推分支并开 PR。推分支 + PR 是巡检改动代码的唯一方式；绝不直推 `main`。
- **须维护者明确授权**：合并（含开启 auto-merge 或 merge queue）、版本发布、tag 推送（`v*`）以及签名相关操作。巡检不得把评审通过、标签状态或沉默当作授权；发版、tag 推送与签名留给维护者执行。
- **禁止操作**：修改主工作区、关闭 Issue 或 PR、发布版本、执行部署、操作生产数据。巡检提交或 PR 不得使用 `Closes #<n>` 等自动关闭关键词，统一写 `Refs #<n>`，关闭交由维护者处理。
- **巡检范围**：本仓库的 Issue（`origin` = `springeye/kotlin-toolchain`）。首次扫描最近 24 小时更新的 Issue；之后增量续扫并复查未结项。每轮还要列出所有打开且带 `awaiting-implementation` 或 `awaiting-plan-confirmation` 的 Issue，并推进有可执行下一步的项。
- **移交 PR 巡检**：已有打开 PR 覆盖某 Issue（或其全部诉求）时，不重复造轮子；链接 PR、记入状态，PR 跟踪交由 [PR 评审](agent-pr-review.zh-CN.md)。带巡检标签的 Issue 若全部诉求已被打开 PR 覆盖，附说明移除该巡检标签（并核对远端标签变更）；其余未覆盖部分继续跟进。

## 分类、标签与门控

- 以只读方式分诊新增或更新的 Issue；需要检出、构建或测试的操作一律在写入 worktree 并持锁进行。
- **低风险缺陷**：已确认、改动局部且小、可回退，并能用 `cargo test` 验证。当轮直接经分支 PR 修复，无需等待门控标签。风险拿不准时按高风险处理，先给方案。
- **高风险缺陷与阻塞的功能方案**：高风险改动包括发布、签名、tag 或注册表流程（例如 `.github/workflows/publish.yml`）、密钥与签名、SDK/API 兼容性或 `Cargo.toml` pin、schema 或生成器管线、大范围行为变化、安全敏感改动，以及无法用 `cargo test` 充分验证的改动。给出诊断、拟议方案、风险与待确认问题，贴 `awaiting-plan-confirmation` 并等待。维护者确认、暂缓或拒绝后移除该标签；若同时批准自动实现，由维护者贴 `awaiting-implementation`（见下）。
- **功能建议**：调研并评论具体方案、范围与风险，不自动实现。普通功能建议不贴 `awaiting-plan-confirmation`；仅因高风险设计未决而阻塞的功能方案才贴。维护者贴 `awaiting-implementation` 后，纳入自动实现队列。
- **`awaiting-implementation`**：表示维护者已批准自动实现。实现方式为上节所述的分支 + PR，不是直接推送。若已有打开 PR 覆盖全部工作，评论链接并移除该标签。
- **阻塞回退**：实现 `awaiting-implementation` 期间，若信息不足、方案未决、高风险改动未获确认或无法完成验证，停止写代码、把 worktree 恢复干净、评论阻塞点与建议方案、移除 `awaiting-implementation` 并贴 `awaiting-plan-confirmation`。若同时带两个标签且阻塞已获确认或解决，先移除 `awaiting-plan-confirmation` 再继续。仅因锁竞争、worktree 只读或临时环境问题受阻时，保留标签并记录原因。若阻塞未解维护者又重贴 `awaiting-implementation`，同样执行回退。
- **队列连续推进**：多个 Issue 带 `awaiting-implementation` 时，当轮按顺序逐个推进，各自使用独立分支与 PR，直到队列清空或上下文、时间预算将尽。剩余的保留标签，并在汇报中说明停在哪里。

## 写入 worktree 与分支 PR 流程

- **改码前登记归属**：修改代码前在 `issues.json` 登记 Issue 编号、基线 `origin/main` SHA、计划分支与文件、锁持有者与阶段，供中断恢复识别。
- **worktree**：写入 worktree 默认位于 `<git-common-dir>/agent-patrol/worktree`（主检出即 `.git/agent-patrol/worktree`），由状态目录中的 `workspace-write.lock` 独占保护。严禁使用主工作区或 PR 验证 worktree。按需 fetch 后基于 `origin/main` 新建分支（例如 `agent/issue-<number>-<short-slug>`）；不得提交到 `main`。使用前清理遗留的构建/测试产物，完成、阻塞或失败后 reset 并 clean，保持 worktree 干净。若 worktree 有归属不明的改动、拿不到锁，或分支/推送冲突无法干净解决，退回只读诊断并报告原因。
- **提交与验证**：提交说明用英文 Conventional Commits 前缀（`fix:`、`feat:`、`docs:` 等）。最低验证门禁为 `cargo test`（写作时基线 389 测全绿；报告实际运行结果），并按改动范围补跑相关 CI 等价检查：`cargo fmt --check`、`cargo clippy --all-targets`、schema 幂等 `python scripts/extract_schema_data.py --check`、工作流 lint（改动涉及 `.github/workflows/` 时：`actionlint` + `python scripts/lint_workflow_plumbing.py`）、wasm release 构建 `cargo build --release --target wasm32-wasip2`。`dist/plugin.wasm` 由 `scripts/sync-install.ps1` 同步到本机安装副本；除非明确授权，巡检不执行该安装同步。提交说明和 PR 正文写 `Refs #<n>`（避开自动关闭关键词）。
- **推送分支发 PR**：只把新分支推到 `origin`（`springeye/kotlin-toolchain`），经 GitHub MCP 或 `gh` 向 `main` 开 PR；正文含改动摘要、修改文件、`Refs #<n>`、验证命令与结果、风险或缺口。核对远端返回的 PR URL、head 分支，以及正文非空且不是字面占位符；再记录 PR ID 与 head SHA。
- **实现后收尾**：在 Issue 评论 PR 链接、摘要与验证结果，说明仍需维护者评审与合并；若有 `awaiting-implementation` 则移除（核对远端标签变更），Issue 保持打开。后续由 PR 巡检接手。所有动作记入状态。中断或超时时记录未完成的推送、标签或回复，下轮先核对 worktree 与远端再续做。

## 状态、扫描与 GitHub 写入校验

- 状态位于 `<git-common-dir>/agent-patrol/`，不入库。Issue 巡检独占 `issues.json` 与 `issues.lock`；PR 巡检使用独立的 `prs.lock` 与 `prs.json`（两流程各自独立加锁）。写入 worktree 持有时还需 `workspace-write.lock`。
- 在锁内用原子写入保存状态（同目录临时文件 + 原子替换）。`issues.json` 记录扫描水位、写入 worktree 归属与未完成进度、每个 Issue 的已读更新时间与评论 ID、已核实的标签状态、分类与风险、关联 PR、分支/提交/PR ID、验证结果、已发评论 ID，以及待办与待重试项。
- 扫描成功才推进水位；失败项保留待重试。写入超时先查远端结果再重试，避免重复写入。状态丢失时从 GitHub 历史与远端现状恢复。无实质变化时只简报当前状态。
- GitHub 写入优先用 GitHub MCP 或 `gh issue/pr ... --body-file -`；若用 `gh api` 从 stdin 读正文必须用 `-F body=@-`，禁止 `-f body=@-`。每次评论、开 PR 或标签变更后都须核对远端返回：正文非空且非 `@-` 等字面占位符、标签确已添加或移除、PR 确在预期分支与 head 上。核对通过后才记为完成；核对失败需报告或重试，不得谎报成功。
