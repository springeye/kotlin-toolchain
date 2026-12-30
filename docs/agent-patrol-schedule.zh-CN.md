# Agent 巡检触发入口与排程

巡检规则全部维护在仓库文档中，不绑定具体 Agent 客户端或调度工具。任意支持触发会话的 Agent 客户端、automation 功能或 cron + CLI 均可使用同一状态目录执行巡检并无缝交接。

- **共享状态与隔离**：三类巡检共用 `git rev-parse --git-common-dir` 下的 `agent-patrol/` 状态目录（不入库），但各自使用独立状态与锁：Issue 巡检用 `issues.json` + `issues.lock`，PR 巡检用 `prs.json` + `prs.lock`，重构巡检用 `refactor.json` + `refactor.lock`。代码写入（Issue 巡检）使用独立写入 worktree `<git-common-dir>/agent-patrol/worktree`，由 `workspace-write.lock` 独占保护；PR 本地验证使用 `<git-common-dir>/agent-patrol/pr-verify-worktree`，随 `prs.lock` 独占，以分离头指针检出并在前后清理，不改作者代码。重构巡检只出报告：不写代码、不向 GitHub 写入；它在主工作区唯一允许的写入是 `.superpowers/sdd/refactor-patrol/` 下的未跟踪报告文件。所有巡检都禁止修改主工作区的跟踪文件。详见 [AGENTS.md](../AGENTS.md)、[Issue 巡检细则](agent-issue-patrol.zh-CN.md)、[PR 评审细则](agent-pr-review.zh-CN.md) 与 [重构巡检细则](agent-refactor-patrol.zh-CN.md)。
- **薄入口原则**：调度器中只填写下方极短的标准提示词。授权边界、标签、分支、worktree 与流程细节全部落在仓库文档中，调整规则时无需修改每个调度器。`AGENTS.md` 或对应细则缺失、无法读取时仅报告并停止，不凭记忆执行或写入规则。
- **执行主体**：收到触发的会话只做派发与汇报，不亲自执行巡检动作。所有巡检动作（含只读扫描、评审、评论、贴标签）一律由子代理执行。子代理模型选择遵守北京时间分时段规则：工作日 09:00–12:00、14:00–18:00（不含中国法定节假日）为高峰时段，只能使用 GLM 系模型；其余时段可使用 DeepSeek。派发时必须显式指定模型。GitHub 回复遵循对方语言（默认英文）；给维护者的巡检汇报用中文。

## 触发机制

1. **会话存活期间的会话内事件侦测**：后台轻量进程监控本仓库 Issue、PR、范围内注册表 PR、上游 JetBrains/kotlin-toolchain 的稳定版发布，以及宿主仓库 l0ng-ai/openidea 中与维护者或本插件相关的 Issue/PR（作者或被指派人为 origin owner `springeye`，或标题/正文包含 `springeye` 或 `kotlin-toolchain`）；只在真实事件发生时唤醒对应巡检：新 Issue、新评论、PR 状态变化（打开、关闭、重开、head 或 base 更新、提交评审、转 Draft）、CI 失败、上游新稳定版发布（prerelease、draft 与 `-dev-` 构建均被过滤），相关宿主
Issue/PR 事件，宿主 SDK 能力变更（wit 包版本或 blob sha，或 l0ng-ai/openidea
新的稳定版 release），以及 JetBrains/kotlin-toolchain 官方插件源码目录的
新提交。无变化时常规轮询不得唤醒整个会话，也不得以固定间隔全量巡检替代事件侦测。事件发生后由主会话按上述规则派发对应巡检子代理；利用巡检状态与上次已见基线避免重复唤醒。
2. **每日兜底全量扫描**：由 automation（或等价调度器）每天为两类巡检各触发一次全量扫描，覆盖会话离线期间遗漏的事件。建议放在低峰时段（例如北京时间夜间，具体时刻与承载工具由维护者配置）。同样使用下方薄入口提示词，并依靠共享状态与水位避免重复写入。
3. **每周重构巡检**：由 automation 每周触发一次只出报告的全仓库重构扫描（例如低峰周末时段，具体日期/时刻与承载工具由维护者配置）。它没有事件侦测，也不替代或重复每日 Issue/PR 巡检。报告写入 `.superpowers/sdd/refactor-patrol/`，巡检本身不改任何代码；任何发现的实现都需维护者确认，并走独立写 worktree + `agent/` 分支 + `[agent]` PR 流程。

事件侦测脚本为 `scripts/agent-patrol-watch.py`（状态文件 `<git-common-dir>/agent-patrol/watch-state.json`），单次检查与后台轮询用法：

```bash
python scripts/agent-patrol-watch.py --once
python scripts/agent-patrol-watch.py --watch --interval 300
```

## 标准入口提示词

### Issue 巡检与修复

```text
执行本仓库的 Issue 定时巡检。
读取仓库根目录 AGENTS.md 和 docs/agent-issue-patrol.zh-CN.md，严格按其中规则与默认授权边界执行。
```

### PR 跟踪评审

```text
执行本仓库的 PR 定时巡检。
读取仓库根目录 AGENTS.md 和 docs/agent-pr-review.zh-CN.md，严格按其中规则与默认授权边界执行。
```

### 上游 CLI 新版巡检（升级适配）

```text
侦测到 JetBrains/kotlin-toolchain 发布了新的稳定版。
读取仓库根目录 AGENTS.md 和 docs/cli-upgrade-runbook.zh-CN.md，严格按其中规则执行。
先做插件与新 CLI 版本的 diff-audit 盘点，产出带风险分级的中文适配报告。
不得改动任何代码：实现动作必须待维护者确认报告后再进行。
```

### OpenIDEA 宿主 Issue/PR 巡检

```text
侦测到宿主仓库 l0ng-ai/openidea 出现相关 Issue/PR 事件。
读取仓库根目录 AGENTS.md 和 docs/agent-host-patrol.zh-CN.md，严格按其中规则与授权边界执行。
调查该 Issue/PR（含其对本插件的影响），产出中文报告（含建议行动与证据引用）。
未经维护者明确确认，不得在 GitHub 评论、提 PR 或改动任何代码。
```

### 宿主能力巡检（SDK wit / release 变更）

```text
侦测到宿主 SDK 能力变更（openidea:plugin wit 包版本更新、wit 面编辑，或 l0ng-ai/openidea 新的稳定版 release）。
读取仓库根目录 AGENTS.md 和 docs/agent-host-capability-patrol.zh-CN.md，严格按其中规则与授权边界执行。
对照 docs/parity/gap-report.md 审计 wit/SDK diff；能明确解阻或需要对齐时派发实现子代理（专用 worktree、cargo test 门禁、[agent] 前缀分支 + PR），拿不准时产出中文报告请维护者决策。
绝不合并、绝不 push 到 main、绝不越出授权的 worktree/PR 流程。
```

### 官方插件对齐巡检

```text
侦测到官方 JetBrains 插件源码目录（JetBrains/kotlin-toolchain 的 sources/frontend、sources/frontend-api、sources/core-intellij、sources/amper-project-wizard、sources/amper-project-templates）出现新提交。
读取仓库根目录 AGENTS.md 和 docs/agent-official-parity-patrol.zh-CN.md，严格按其中规则与授权边界执行。
对照 docs/parity/ 现有结论做功能面 diff 审计；同一窗口内若 upstream_release 也触发，则合并为一次审计、一份报告覆盖两个信号。
按 worktree + cargo test + [agent] 分支/PR 纪律实施 1:1 对齐；因宿主能力无法实现的功能在 springeye/kotlin-toolchain 开跟进 Issue；绝不合并、绝不 push 到 main。
```

### 重构巡检（每周）

```text
执行本仓库的每周重构巡检。
读取仓库根目录 AGENTS.md 和 docs/agent-refactor-patrol.zh-CN.md，严格按其中规则与授权边界执行。
扫描全仓库代码坏味道，在 .superpowers/sdd/refactor-patrol/ 写入中文报告。只出报告：不改代码、不提交、不合并、不 push 到 main。
```

## 参考排程

| 巡检 | 主触发（会话存活期间） | 每日兜底 | 规则文档 |
| --- | --- | --- | --- |
| Issue 巡检与修复 | 后台事件侦测：新 Issue、新评论或相关状态变化 | automation 每日一次全量扫描 | [Issue 巡检细则](agent-issue-patrol.zh-CN.md) |
| PR 跟踪评审 | 后台事件侦测：PR 状态变化、新评论/评审或 CI 失败 | automation 每日一次全量扫描 | [PR 评审细则](agent-pr-review.zh-CN.md) |
| 上游 CLI 新版巡检 | 后台事件侦测：JetBrains/kotlin-toolchain 新稳定版发布（过滤 prerelease/`-dev-`） | automation 每日一次兜底扫描 | [CLI 升级 Runbook](cli-upgrade-runbook.zh-CN.md) |
| OpenIDEA 宿主 Issue/PR 巡检 | 后台事件侦测：l0ng-ai/openidea 相关 Issue/PR 事件（相关性过滤：作者/被指派人为 origin owner，或标题/正文含 `springeye`/`kotlin-toolchain`） | automation 每日一次兜底扫描 | [宿主巡检细则](agent-host-patrol.zh-CN.md) |
| 宿主能力巡检 | 后台事件侦测：SDK wit 版本/blob sha 变化（`host_sdk_change`）或 l0ng-ai/openidea 新稳定版 release（`host_release`） | automation 每日一次兜底扫描 | [宿主能力巡检 Runbook](agent-host-capability-patrol.zh-CN.md) |
| 官方插件对齐巡检 | 后台事件侦测：JetBrains/kotlin-toolchain 官方插件源码目录新提交（`official_plugin_change`） | automation 每日一次兜底扫描 | [官方插件对齐巡检 Runbook](agent-official-parity-patrol.zh-CN.md) |
| 重构巡检（每周） | 无事件触发；由每周 automation 定时触发 | automation 每周一次只出报告的全仓库扫描 | [重构巡检细则](agent-refactor-patrol.zh-CN.md) |

实际触发时间与承载工具由维护者在外部调度器中配置。

## 每周重构巡检

经维护者决定，重构巡检改为每周启用一次，只出报告。范围为全仓库代码坏味道扫描（重复代码、该合并或该拆分的代码、死代码），规则文档见 [重构巡检细则](agent-refactor-patrol.zh-CN.md)，状态为 `refactor.json` + `refactor.lock`，产出报告写入 `.superpowers/sdd/refactor-patrol/`。它绝不改代码；任何发现的实现仍需维护者确认，并按标准巡检实现流程执行（独立写 worktree、`cargo test` 门禁、`agent/` 分支 + `[agent]` PR；绝不合并或 push 到 `main`）。它与每日 Issue 与 PR 巡检相互独立。

## 新环境引导（Bootstrap）

在新机器上克隆仓库后，在仓库根目录启动 opencode 会话，将下方代码块整段粘贴给 AI 即可全自动搭建巡检监控。

```text
这是一个全新的仓库环境。请为本仓库完整搭建 AI 巡检监控（事件侦测 + 每日兜底），按以下步骤自动完成：

1. 读取仓库根目录 AGENTS.md 的「AI 巡检」节与 docs/agent-patrol-schedule.zh-CN.md，严格遵循其中的规则、授权边界、薄入口原则与分时段模型规则。
2. 检查 GitHub CLI：运行 `gh auth status`。如果 gh 不可用或未登录，提示我安装并登录 gh，或退回脚本的匿名模式（未认证 api.github.com 请求）；无论哪种方式都确认代理是否可用（常用 http://127.0.0.1:7897），需要时设置 HTTP_PROXY/HTTPS_PROXY。
3. 校验脚本并建立基线：先运行 `python -m py_compile scripts/agent-patrol-watch.py` 确认脚本可运行，再运行 `python scripts/agent-patrol-watch.py --once` 建立巡检基线（需要代理时先设置 HTTP_PROXY/HTTPS_PROXY；首次运行只记录基线，预期无事件）。
4. 在后台 shell 启动事件侦测常驻进程：`python scripts/agent-patrol-watch.py --watch --interval 300`（需要代理时先设置 HTTP_PROXY/HTTPS_PROXY），并确认进程正常启动。事件侦测范围包含 JetBrains/kotlin-toolchain 的新稳定版发布（upstream_release 事件），以及宿主仓库 l0ng-ai/openidea 中与维护者或本插件相关的 Issue/PR 事件（scope=host，见 docs/agent-host-patrol.zh-CN.md）、宿主 SDK 能力更新（host_sdk_change / host_release，见 docs/agent-host-capability-patrol.zh-CN.md），以及官方插件源码目录的新提交（official_plugin_change，见 docs/agent-official-parity-patrol.zh-CN.md）。
5. 创建每日兜底 automation：cron 表达式 "30 9 * * *"，时区 Asia/Shanghai；prompt 使用本文档的标准薄入口提示词（Issue 巡检 + PR 巡检合并的全量扫描，读取仓库根目录 AGENTS.md、docs/agent-issue-patrol.zh-CN.md 与 docs/agent-pr-review.zh-CN.md 并严格按其中规则与默认授权边界执行），由主会话派发 general 子代理执行；模型按分时段规则选择（09:30 属工作日高峰时段，只用 GLM 系模型，如 magpie/mrj/glm-5.3-flash；周末及法定节假日等空闲时段可用 DeepSeek）。宿主能力巡检（docs/agent-host-capability-patrol.zh-CN.md）与官方插件对齐巡检（docs/agent-official-parity-patrol.zh-CN.md）各建一个每日兜底 automation，同样使用对应的标准薄入口提示词与分时段模型规则。每周重构巡检另建一个每周 automation：cron 表达式 "0 10 * * 0"，时区 Asia/Shanghai，prompt 使用本文档「重构巡检（每周）」标准薄入口提示词，同样遵守分时段模型规则，只出报告不改代码。
6. 全部完成后用中文汇报：每一步的执行结果、实际命令输出，以及未能验证或需要我确认的事项。

若本环境不是全新仓库（已有巡检会话/监控进程/automation），执行前先盘点存量：①列出已存在的 automation 与正在运行的 agent-patrol-watch 监控进程，重复的跳过，只补建缺失的兜底任务；②重启监控进程前必须先按 CommandLine 匹配杀掉全部旧 agent-patrol-watch 实例（Get-CimInstance Win32_Process 过滤），再启动新的 --watch 进程，禁止新旧双开（避免并发写同一 watch-state.json 造成假事件）。
```
