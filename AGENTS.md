# openidea-kotlin-toolchain 项目说明

OpenIDEA 的 Kotlin Toolchain 插件（Rust→wasm，SDK：openidea-plugin）。目标：复刻 JetBrains 官方 IDEA 插件（org.jetbrains.kotlin-toolchain）的配置文件编辑体验。

## 关键事实（勿再踩坑）

- 读文件必须用 `Project::read_file`（`host::project_of(&doc.path)` 取工程后读）。SDK 的 `host::fs::read_file` 只服务项目外文件且需 `fs.read:<path>` 授权，项目内用它会静默返回空——2026-12-16 补全失效的真根因。
- 宿主对插件每次调用有 500ms 硬超时，超时即杀插件进程并报 "crashed: timed out after 500ms"。每次 `Project::read_file` 是一次 IPC（≈1ms 级）：链式求值类逻辑必须缓存中间结果（2026-12-17 实证：258 别名各重走 apply 链 ≈ 上千次读 → 超时全灭；修复 = builtin_alias_items_chain 单次求值内 memoize gate/version，8fdcfc8）。
- `//path` 相对引用以 **project.yaml 所在的项目根**解析（`src/lib.rs::project_yaml_root_of`）：root 停在自带 module.yaml 的模块目录会让模板链全部落空——2026-12-17 补全消失的根因之一（补全与诊断门控两处都修）。
- dogfood 实例从工作区源码目录加载插件（`%APPDATA%/ai.l0ng.openidea/plugins/links.json` 指向本仓库），安装副本会被去重忽略；同步 wasm 时两处 `plugins/springeye.kotlin-toolchain/dist/plugin.wasm` 都要覆盖，且 `.cache/components/*.cwasm` 按哈希自动重编译无需手删。
- 排查插件运行时问题直接读宿主日志 `%LOCALAPPDATA%/ai.l0ng.openidea/logs/openidea.<date>.log`：插件 `eprintln!` 的 stderr 会以 `ide_plugin::runtime: stderr:` 前缀完整落盘，是分步打点定位超时/panic 的可靠手段。
- `libs.versions.toml` 词表来源：completion::declared_toml_library_keys（支持 inline 与 `[libraries.name]` 节两种形式）。
- 显示层词污染（会话已多次出现）：module.yaml 的真实键名是 dependencies（显示为 dependencies）、test-dependencies、settings、product（可为映射 {type, platforms}，dsm_mobile 实测 type: kmp/lib）。终裁一律用字节级核对（char 码拼装比对），不采信任何单次文本显示。
- 官方 JetBrains 插件（marketplace 263.9005.22）实现方式：无预生成 JSON Schema、不接 yaml-language-server；自带 19.6MB frontend 模型 jar，`AmperSchemaCompletionProvider` 沿光标路径在类型声明模型上逐级解引用取补全。`jsonSchemaString` 生成器不开源也不随 CLI 发布。CLI 的 `kotlin run` 只跑工程应用，无独立脚本模式。
- `kt-new-module` 骨架 = 官方插件 `fileTemplates/internal/` 7 个 `.ft` 的逐字节复制（纯静态零变量、无末尾换行），不是 CLI `--from-template` 模板面（那是向导生成器的领域，两套官方清单不同）。对照测试 `templates_match_official_sources` 读 `_ref_official-plugin/decompiled/amper/fileTemplates/internal/` 解包副本（不入库，CI 缺失时跳过），动骨架前确保副本在场。
- 决策（2026-12-16 用户裁定）：补全数据维持 src/completion.rs 硬编码键表，键表的事实来源与升级流程见 docs/module-yaml-schema.md；新 CLI 版本按该文档"更新流程"手工同步。
- **wrapper 自举模型（2026-12-18 wrapper 批落地，src/wrapper.rs）**：CLI 全部产物形态都在工程根写 `kotlin.bat`（CRLF）+ `kotlin`（LF）两个自举脚本，内嵌 pin（`set kotlin_cli_version=…`/`kotlin_cli_version=…` + sha256），首跑下载 dist 到 `%LOCALAPPDATA%\JetBrains\Kotlin\cli`。插件行为：①run/test 配置 program 优先用工程 wrapper **绝对路径**（`{root}/kotlin.bat` / `{root}/kotlin`）——宿主把多组件相对 program join 到 config cwd（模块目录）会错位，绝对路径 as-is（ide-run process.rs:424 resolve_program_in 实证；.bat 由 Rust std 自动经 cmd.exe）；无 wrapper 回退全局 `kotlin`（PATH）。②版本读取 wrapper pin 优先（零 spawn，completion::cli_version_for），无 wrapper 才探测缓存。③诊断对 module.yaml/project.yaml 挂 missing-wrapper Warning（官方文案 "Kotlin Toolchain is not configured"）+ cli-version-older/newer 版本提示（基线 0.15，仅用缓存探测值，诊断内零 spawn）。④「Add Kotlin wrapper scripts」file action（SDK FileActions data 模式，resolve 时按缺失集生成 Create，Create 遇已存在文件整体失败故绝不 overwrite）。
- **双通道偏差（文档化，非缺陷）**：插件命令通道（host::run_command → build/test/problems）只能解析 bare name 于宿主 PATH，无法跑逐工程 wrapper，保持全局 `kotlin`（全局安装本身也是 wrapper 形态）；run 配置通道（ide-run）才是 wrapper-aware 的。执行位（Unix +x）是 FileOperation::Create 的 SDK 缺口（无 mode 参数）——CLI 模板流创建的工程不受影响（CLI 自己写盘带 +x），仅 quick-fix 补建的 sh 在 Unix 需 chmod（诊断文案/文档已注明）。

## 设计红线（2026-12-17 用户裁定）

- 所有需求与功能的设计必须严格以 Kotlin Toolchain 官方真实行为为准：CLI 实测（`kotlin <cmd> --help` / 实跑输出）、官方文档、官方 JetBrains 插件行为。早期手动近似设计与暂时搁置的方案一律可放弃重做。
- 判定权属于 CLI 本身，插件不得自创过滤/推断规则。插件侧拿不准的功能语义，先用本地 CLI 实测裁决，不靠记忆或猜测。
- **裁定演变（2026-12-17，晚于上一条案例）**：run 配置的门控语义已反转——CLI 接受 ≠ IDE 提供入口。库模块（`kmp/lib`、`jvm/lib`、任意 `<x>/lib`）不能运行，不得出现在 run 配置中（test 配置保留，库可测试），对齐官方 JetBrains 插件 producer 的库模块排除 Run 行为；UI 行为以官方插件为准，不再以「CLI 接受全部模块」为由提供库模块 run 入口。

## 新建项目向导生成器维护事实（2026-12-18 实证）

- 生成器 TOML（`generators/kotlin-toolchain.toml`）由 `scripts/generate_generator_toml.py` 生成：事实源 = JetBrains/kotlin-toolchain release tag 的模板目录 checkout + 本机 CLI 实测矩阵（13 组合：9 KMP 平台组合 + 4 模板，`kotlin new <dir> --project-id org.example.ptx --agent=other …`）。升级 CLI 基线时：重跑实测矩阵 → 更新脚本里的版本注释与 wrapper（ptx 产物的 kotlin/kotlin.bat）→ 重新生成 → 用展开脚本逐文件 diff 实测产物（行归一比对，正文 LF 偏差除外）。0.14.1→0.15.0 升级实证：模板/配置产物零字节变化，唯一 diff = wrapper 两文件的 version/SHA pin。
- 宿主 ide-scaffold 引擎硬事实（crates/ide-scaffold，l0ng-ai/openidea 源码实证）：`when` 无跨字段 OR（`shared` 恒生成无法消除，纯 server-only 由 hint 引导走 Ktor 模板）；path 渲染为空会被 `is_safe_rel_path` 拒绝导致生成失败（空 path 不能当「条件文件存在」用）；unknown 字段渲染为空（webApp index.html 的 `{{kotlin.scripts}}` 注入锚点无法携带，留空行偏差）；files 条目无 binary/eol 字段，写盘 `fs::write` 原样——TOML multiline 字符串按 spec 剥 `\r`，**kotlin.bat 的 CRLF 必须用 multiline basic string + `\r` 转义携带**（cmd 批处理遇 LF 直接炸）；`executable = true` 使宿主对产物 chmod +x（sh wrapper 需要）。正文文件 LF 行尾（CLI Windows 侧写 CRLF、macOS/Linux 写 LF；宿主引擎无平台行尾逻辑，LF 是可接受偏差）。
- 模板占位符映射（content_of）：`{{PROJECT_ID}}`→`{{package}}`、`{{PROJECT_NAME}}`→`{{name}}`（name = 向导项目名/目录名）、`{{IOS_APP_MODULE_NAME}}` 等固定名直替、`{{APP_MODULE_DIR}}`→`{{#if p-server}}app/{{/if}}`、`{{PROJECT_ROOT_FROM_APP_MODULE}}`→server 条件的 `../..` / `..`。CLI 产物 app_name/PRODUCT_NAME/index.html title 全部取目录名而非 project id。
- `kotlin.bat` wrapper 的坑：raw.githubusercontent 的 .bat blob 是 LF（GitHub 仓库 blob 存储），下载后必须转 CRLF 才能执行；CLI 写盘时按平台写 CRLF（对照 0.15.0 实测 282 CRLF）。
- **wrapper pin 渠道纪律（2026-12-18 裁定）**：稳定版 wrapper 的 SHA 一律以 **Maven dist 渠道**为准（`cache-redirector…/kotlin-cli-0.15.0-dist.tgz.sha256`），不用 GitHub raw（tag 仓库根的 pin 是 dev 线，raw blob 渠道拿不到稳定 SHA）；稳定版 pin 形态 `kotlin_cli_version=0.15.0` + SHA `b1bbd3fa…e3f0`（本机 `.local/bin/kotlin.bat` 为渲染基准）。模板正文以 **CLI 模板流写盘产物**为底（保留 em-dash 等 UTF-8 字符）——`.local/bin/kotlin.bat` 的 L180 em-dash 已被安装渠道转码成 `?`，是渠道损伤勿照抄。插件侧模板（`src/wrapper/kotlin.bat` / `kotlin.sh`，.gitattributes 锚定行尾）与生成器 TOML 的 wrapper 宏值同源同值。
- 用语对齐基准：向导 label/hint 逐字取 CLI 交互流原文（5 模板 label、平台 displayName「Desktop (fast UI development with Compose Hot Reload)」等、Project id 提示全文、project id 校验 pattern `^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*)+$`）。

## 构建与验证

- `cargo test`（当前 389 测全绿）；构建后 wasm 产物 dist/plugin.wasm 需经 scripts/sync-install.ps1 同步安装，并在 dogfood 验证前核对进程 StartTime 晚于 wasm 构建时间（共用 identity，旧实例不会自动换新）。
- CLI 版本升级的对齐核查走 docs/cli-upgrade-runbook.md：对齐原则、官方机制速查、11 域核查清单、8 步升级流程、偏差台账。
- **kotlin CLI 依赖下载代理坑（2026-12-18 实证）**：`kotlin build` 首次拉依赖时设置 `HTTP_PROXY`/`HTTPS_PROXY` 环境变量**无效**（下载器 JVM 不读取），会静默挂死（16 分钟零输出、CPU 近零）。必须注入 JVM 参数：`$env:JAVA_TOOL_OPTIONS = "-Dhttp.proxyHost=127.0.0.1 -Dhttp.proxyPort=7897 -Dhttps.proxyHost=127.0.0.1 -Dhttps.proxyPort=7897"`。依赖入 shared cache（`%LOCALAPPDATA%\JetBrains\Kotlin`）后不再走网络。

## 发布流程（2026-12-17 首次收录闭环后确立）

- 官方注册表 = github.com/l0ng-ai/openidea-plugins：`publishers/<publisher>.toml`（name/owners/keys=Ed25519 公钥）+ `plugins/<id>.toml`（repository + `[[versions]]` version/package URL/sha256）。包形态 `<id>-<ver>.oiplugin` = 签名 zip，挂本仓 GitHub release 资产。
- **发版**：改 plugin.toml version → push tag `v*` → `.github/workflows/publish.yml` 全自动（构建/签名 pack/check/上传 release/注册表追加 [[versions]]/自动 PR；CI 在工作区改 version，main 无噪音提交）。0.1.2 首次收录已完成（PR l0ng-ai/openidea-plugins#845，l0ng-ai 已 APPROVED 合并，提交 8119ad9）；fork main 已同步上游，后续 tag 的 registry-pr job 自动生效。宿主每小时拉取注册表 index.json，合并后 1 小时内 Marketplace 可搜到。
- **SDK pin 策略（2026-12-18 更新）**：Cargo.toml 固定 1.24 时代 SDK rev `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e`（v0.1.61 stable tag，wit `package openidea:plugin@1.24.0`），engines ^1.24。0.1.2 曾 pin fe8cad305（1.23 末 rev）以兼容 0.1.60 宿主；stable 宿主 v0.1.61（2026-12-17 发布）升到 API 1.24 后按既定政策升 rev，旧宿主 0.1.60 不再兼容。新建项目向导集成走 1.24 新扩展点 `[[contributes.projectGenerators]]`（generators/kotlin-toolchain.toml，随插件包分发，官方 CLI 模板形态逐字保真），零新增 capability。
- **本地 pack/check 的 CLI 版本坑**：Windows 侧 cargo 安装的 openidea-plugin 是 0.1.60 号版本（自报 API 1.24.0 但 manifest 校验按宿主 0.1.60 能力集），pack 时对 `contributes.projectGenerators` 报 "not supported by this version of the IDE; skipped" 并把 generators/ 文件排除在包外。验证打包必须用 WSL + v0.1.61 Linux CLI（release 资产 `openidea-plugin-linux-x86_64.gz`，GitHub Releases v0.1.61）：`pack` 产物解包核 generators/ 条目存在 + `check` 无 warning。CI 的 publish.yml 下载 latest CLI（现自动 = 1.24 感知），无需 pin。
- 密钥：Actions secret `SPRINGEYE_SIGNING_KEY`（签名私钥，edgeever「工作」notebook 有备份 memo）+ `SPRINGEYE_GH_TOKEN`（跨仓 PR PAT）。
- 关键命令：`openidea-plugin keygen` / `pack`（对仓库根直接 pack，读 plugin.toml 的 wasm/icons/web/icon 声明，无需先装配目录）/ `check`。
- plugin.toml 无 `net:` capability（下载由宿主 PowerShell 代执行），README 已按实际声明写说明段——勿照抄 directive 里想当然的能力清单。

## 提交规范（2026-12-17 用户裁定）

- git 提交说明一律使用**英文**，并加 Conventional Commits 合理前缀：`feat:` / `fix:` / `docs:` / `ci:` / `chore:` / `refactor:` / `test:` / `perf:`。
- 中文提交说明经控制台显示乱码的规避手段保留：多行说明用 UTF-8 文件 `git commit -F <file>`（文件内容英文），不用 `-m` 内联长文本。
- 提交后立即 `git status` 复查（防工作区回写事故，纪律不变）。

## 文档双语规则（2026-12-17 用户裁定）

- 新增给人看的文档（README、docs/、GLOSSARY）必须英文主版无后缀 + 中文版 `.zh-CN.md` 双语同步；AGENTS.md 与 AI 会话内部文件（next-session-prompt 等）除外。

## 文档同步规则（2026-12-17 用户裁定）

- 每次任务完成时，必须判断本次改动是否使项目实际情况与现有文档产生偏差（README 功能列表、docs/ 技术文档、GLOSSARY、CI 描述、plugin.toml 注释等），有偏差就同步更新对应文档（遵守上方双语规则），保证文档始终反映项目真实现状；无偏差则在完成报告里明确「文档无需更新」。

## AI 巡检（Agent Patrol）

- **范围与文档**：巡检覆盖 Issue 巡检与 PR 跟踪评审；重构巡检暂缓，仅在排程文档预留槽位。细则：[Issue 巡检](docs/agent-issue-patrol.zh-CN.md)、[PR 评审](docs/agent-pr-review.zh-CN.md)、[触发与排程](docs/agent-patrol-schedule.zh-CN.md)（英文主版为同名无后缀文件）。规则文件缺失或不可读时只报告，不凭记忆执行或写入。
- **授权边界**：可评论、贴标签、诊断、发方案；低风险缺陷与获 `awaiting-implementation` 批准的实现须在写入专用 worktree 改码、推**分支**并发 PR，绝不直推 `main`。合并（含 auto-merge / merge queue）、版本发布、tag 推送、签名相关操作一律须维护者明确授权，发版、tag 与签名由维护者执行；禁止修改主工作区、关闭 Issue/PR、未获授权发布版本、执行部署或操作生产数据。CI 不自动重跑、批准或取消，失败一律报告维护者诊断。
- **巡检标签**：`awaiting-implementation` = 维护者批准自动实现（Issue）；`awaiting-plan-confirmation` = 高风险缺陷或功能方案阻塞、等维护者确认（Issue）；`awaiting-merge-confirmation` = 评审通过、等维护者确认合并（PR）。普通功能建议只给方案，维护者贴 `awaiting-implementation` 后才自动实现。
- **状态与隔离**：状态存于 `git rev-parse --git-common-dir` 下的 `agent-patrol/`（`issues.json` / `prs.json`，不入库），锁内原子写入。Issue 与 PR 巡检各用独立锁 `issues.lock` / `prs.lock`；写入 worktree 默认 `<git-common-dir>/agent-patrol/worktree`（`workspace-write.lock` 独占），PR 验证 worktree 默认 `<git-common-dir>/agent-patrol/pr-verify-worktree`（仅随 `prs.lock` 独占）。严禁修改主工作区；写入 worktree 基于 `origin/main` 建分支 PR，PR 验证 worktree 在不改作者代码的前提下检出验证并在前后清理。
- **扫描与写入校验**：扫描成功才推进水位，失败保留待重试；状态丢失从 GitHub 历史恢复；写入超时先查远端再重试。GitHub 写入后核对远端返回（正文非空且非 `@-` 等字面占位符、标签/PR 实际生效）再记入状态；无实质变化只简报。
- **仓库与验证事实**：本仓 `origin` 是用户 fork `springeye/kotlin-toolchain`；官方注册表 `l0ng-ai/openidea-plugins` 的自动 PR 由 `.github/workflows/publish.yml` 在 `v*` tag 后创建（secret `SPRINGEYE_GH_TOKEN`）。PR 巡检覆盖本仓全部打开 PR（含 Draft）+ 注册表自动 PR；验证基线 `cargo test`（当前 389 测全绿），`scripts/sync-install.ps1` 同步安装默认不执行。提交用英文 Conventional Commits 前缀与 `Refs #<n>`（避开自动关闭关键词）。
- **执行主体与语言**：所有巡检动作（含只读扫描/评审/评论/贴标签）一律派发子代理执行，主会话只调度与汇报。子代理遵守分时段模型规则：北京时间工作日 9–12/14–18（不含法定节假日）高峰只用 GLM 系，其余时段可用 DeepSeek；派发时显式指定模型。GitHub 回复遵循对方语言（默认英文），巡检汇报用中文。
- **触发**：会话存活期间后台事件侦测进程在出现新 Issue/新评论/PR 状态变化/CI 失败时唤醒巡检；automation 每日一次兜底全量扫描。薄入口标准提示词见 [agent-patrol-schedule.zh-CN.md](docs/agent-patrol-schedule.zh-CN.md)，调度器不绑定具体客户端。

