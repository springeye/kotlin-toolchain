# CLI 升级 Runbook

JetBrains/kotlin-toolchain 发布新版 CLI 时，本插件如何快速适配。动手前先通读本文；每次升级都应复核并更新本文档。

英文主版：[cli-upgrade-runbook.md](cli-upgrade-runbook.md)

## 1. 目的与范围

- **触发条件**：Kotlin Toolchain CLI 发布新的稳定版（或有显著变化的 dev 版）——GitHub releases，或官方插件 quick-fix 消费的 Maven metadata。巡检事件侦测脚本（`scripts/agent-patrol-watch.py`）会对新稳定版发出 `upstream_release` 事件：对应巡检先做 diff-audit 盘点并交付适配报告；实现动作待维护者确认后再进行。
- **目标**：让插件所有功能面跟随新 CLI 行为——schema 键面、内建 catalog 别名、向导生成器产物、命令选项表、诊断、run/test 解析、wrapper 机制——以最小、有实证依据的改动完成对齐。
- **维护约定**：每次升级都要重读并更新本 runbook；某一步被证伪或不完整时，在同一批次内连同修正一起更新文档。

## 2. 对齐原则

浓缩自 `AGENTS.md` 设计红线（冲突时以 AGENTS.md 为准）：

1. **CLI 是裁判**。插件绝不自创或覆盖 CLI 语义；一切行为问题用本地 CLI 实测裁决（`--help`、真实生成、真实构建），不靠记忆。
2. **UI 行为以官方 JetBrains 插件为准**（`org.jetbrains.kotlin-toolchain`，反编译树在 `_ref_official-plugin/decompiled/`）——与 CLI 原始行为不一致时以插件为准。
3. **自有功能必须声明**。官方插件没有的功能（如我们的 CLI 版本兼容提示）属显式声明的自有功能，不静默添加。
4. **偏差入台账**。与官方行为的每项已知偏差都记录在偏差表（§6），注明原因与复核点。

## 3. 官方机制速查

源码引用指向反编译插件树（`_ref_official-plugin/decompiled/…`）或上游源码。

### 3.1 wrapper 自举模型

- 工程根带**两个文本脚本**：`kotlin.bat`（Windows）与 `kotlin`（Unix）。脚本内 pin `kotlin_cli_version` + `kotlin_cli_sha256`，自举逻辑：首次运行（或版本变化，经 `.flag` 文件保存的 dist SHA 判定）下载
  `$KOTLIN_CLI_DOWNLOAD_ROOT/org/jetbrains/kotlin/kotlin-cli/$ver/kotlin-cli-$ver-dist.tgz`
  （默认 root `https://packages.jetbrains.team/maven/p/amper/amper`）与 JRE（zulu，cdn.azul.com），解压到系统缓存（Windows `%LOCALAPPDATA%\JetBrains\Kotlin\cli`；macOS `~/Library/Caches/…` / Linux `~/.cache/…`），互斥锁防并发自举。
- **环境变量全家桶**（均可选）：`KOTLIN_CLI_DOWNLOAD_ROOT`、`KOTLIN_CLI_JRE_DOWNLOAD_ROOT`、`KOTLIN_CLI_BOOTSTRAP_CACHE_DIR`、`KOTLIN_CLI_JAVA_HOME`、`KOTLIN_CLI_JAVA_OPTIONS`、`KOTLIN_CLI_NO_WELCOME_BANNER`、`KOTLIN_CLI_WRAPPER_ALWAYS_USE_INTRINSIC_VERSION`。
- **执行**：官方插件永远执行 wrapper（命令首 token = wrapper 路径，cwd = 工程根，registry 键 `amper.custom.wrapper.path` 可覆盖；`UtilsKt.kt:35-52`、`AmperTaskManager.kt:36-52`）。**无 PATH 回退**——wrapper 缺失 = inspection 报错，不会退到全局 PATH。
- **版本真源** = wrapper 脚本本身，正则解析（`AmperWrapperData.kt:106-108`）：bat 行 `^set kotlin_cli_version=(.*)$`、sh 行 `^kotlin_cli_version=(.*)$`（sha 同理）。零 spawn、零超时。
- wrapper **模板**在上游 `sources/amper-wrapper/resources/wrappers/wrapper.template.{sh,bat}`，宏为 `{{KOTLIN_TOOLCHAIN_VERSION}}` / `{{KOTLIN_TOOLCHAIN_DIST_TGZ_SHA256}}` 加 `{{include:...}}` 展开。模板本体跨 0.14.1 ↔ 0.15.0 逐字节稳定（变化的只有两个宏值）。
- 自举实测：首跑 ≈80.5 秒 / ≈688 MB（dist + JRE）；二次运行 ≈1.8 秒。banner 格式：
  `Kotlin Toolchain version $mavenVersion ($commitShortHash, $commitDate)`
  （`AmperVersion.kt`）。

### 3.2 两套模板清单（不要混淆）

- **官方插件 UI `fileTemplates/internal/`**（7 个）：Kotlin JVM Application / Kotlin Desktop / Kotlin Android / Kotlin KMP Library / Kotlin JVM Library / Kotlin iOS / Kotlin Custom。这是我们 `kt-new-module` 命令的对齐目标（UI 行为以官方插件为准）。
- **CLI `--from-template`**（工程脚手架）：compose-android / compose-desktop / jvm-cli / kotlin-multiplatform-app / kotlin-multiplatform-library / ktor-server / spring-boot-kotlin。
- **交互式 `kotlin new` 向导**（0.15.0 实测）：只有 **5 个可见形态**——参数化 ComposeApp 流（我们的 `kmp-app`）加 4 个静态模板（jvm-cli、kotlin-multiplatform-library、ktor-server、spring-boot-kotlin）。compose-desktop / compose-android 独立形态**不在** CLI 向导里；我们的生成器镜像这 5 个，前两者的场景由 `kmp-app` 内的平台选择覆盖。

### 3.3 内建 catalog

- 硬编码在官方 frontend 库（`libraries-amper/.../frontend/catalogs/BuiltInCatalog.kt`）：别名清单 + GAV 坐标都是代码；**版本以构造参数传入**（kotlin / compose / ktor / serialization / rpc / dataframe / compose-hot-reload）——CLI 新版改默认版本时变化的就是这些值。
- `compose.desktop.currentOs` 的坐标经**宿主系统**解析（`desktop-jvm-${systemInfo.getFamilyArch()}` → 如 `desktop-jvm-windows-x64`）。
- material3 派生：`CatalogKt.composeMaterial3VersionForCMPVersion`（`CatalogKt.kt:50-114`）把 Compose 版本映射到 material3 版本（≥1.13.0-beta01 → aligned；1.12.x → 1.12.0-alpha03；1.11.x → 1.11.0-alpha07；≥1.10.0-beta02 → 1.10.0-alpha05；1.10.0-beta01 → 1.10.0-alpha04；1.9.x 映射表；1.8.2 → aligned）。我们的移植：`src/builtin_coords.rs` 的 `material3_version_for_cmp`。
- 我们的提取对应物：`src/catalog_data.rs`（别名；0.15.0 为 258 个）与 `src/schema_data.rs`（schema 键面）。

### 3.4 官方 quick-fix 链路

`AmperNoBuildSystemConfiguredInspectionBase` 从文件所在目录向上（tailrec）找 wrapper 文件名（随平台）；`projectLinked && wrapper 在工程根内` 才放行，否则 WARNING "Kotlin Toolchain is not configured" + `ConfigureAmperFix`——执行 `fetchLatestVersion()`（Maven `maven-metadata.xml`，过滤 `-dev-`，取 ComparableVersion 最大；失败回退 `latestKnownVersion`）与 `downloadKotlinWrappersTo(...)`（distribution repo 默认 `https://cache-redirector.jetbrains.com/maven/ultimate-public`，吃 `KOTLIN_CLI_DOWNLOAD_ROOT`）。

## 4. 逐版本差异核查清单

每个域：查什么 / 方法 / 要动的文件。

| 域 | 查什么 | 方法 | 文件 |
|---|---|---|---|
| schema 键面 | 新增/移除/hidden 键、`Since` 值、文档措辞 | `_ref_kotlin-toolchain` checkout 新 tag，重跑 `scripts/extract_schema_data.py`（+ `--check` 幂等；`hidden_keys_contract` 测试由脚本回灌） | `src/schema_data.rs`（仅当 `catalog.kt` 变化才动 `catalog_data.rs`）、`scripts/extract_schema_data.py` 内测试 |
| 内建 catalog 别名 | `catalog.kt` 两版 diff | 逐字节比对（0.14.1→0.15.0 为零 diff 案例） | `src/catalog_data.rs` |
| material3 派生 | `CatalogKt` 逻辑变化 | 读官方源码，if-else 逐字移植，补边界测试 | `src/builtin_coords.rs` |
| 模板资源 | `sources/amper-project-templates/resources/templates/` diff；wrapper 模板 blob SHA | GitHub 跨 tag compare | `src/newmodule.rs`（fileTemplates 骨架）、`generators/kotlin-toolchain.toml`（脚手架产物） |
| 命令选项面 | 全部子命令 `--help` 对照我方选项表 | 新旧 CLI 逐条 `kotlin <cmd> --help` 后 diff | `src/lib.rs` 校验表、`kt-convert`（`tool convert-project`）、`kt-jaeger`（`tool jaeger`）、`kt-do` |
| 自研诊断 | 代表例行为是否一致 | 跑探测矩阵（`scripts/diagnostics_probe.py --kotlin <cli>`，42 例——2026-12-18 基线）并逐例核对裁决 | `src/diagnostics*` |
| build 输出 / teamcity 解析 | `✓ Compilation successful …` / `Build successful` / `╭─ ERROR` 卡片；teamcity 消息集 | 构建 + 测试一个探针工程，diff 输出形态 | `src/diag_forward.rs`、测试树解析器 |
| 版本串与 Since 门控 | `kotlin --version` 格式；新 `Since` 值 | 跑 `--version`；grep schema diff 的 `Since` | `src/completion.rs`（回退基线）、schema 数据 |
| 生成器默认版本 | `DefaultVersions.kt` 升值（0.15.0：kotlin 2.5.0、compose 1.13.0、ktor 3.6.2、serialization 1.13.0、ksp 2.3.14、dataframe rc02、compose-hot-reload 1.3.0、androidCompileApiLevel 拆 Major+Minor） | 读上游源码；重新生成产物 | `generators/kotlin-toolchain.toml` |
| wrapper 宏值 | version + dist sha256 对（模板本体通常逐字节稳定） | 用新宏值渲染模板，或从真实 CLI 生成工程提取 | `generators/kotlin-toolchain.toml` |
| 官方 fileTemplates | `fileTemplates/internal/` 清单与内容 | 列反编译树 | `src/newmodule.rs` |

## 5. 升级流程

按序执行；每个编号步骤落为独立逻辑提交。

1. **升级本机 CLI**（只用稳定渠道）：
   - 用与官方插件相同的方式获取稳定版 wrapper（§3.4）或 GitHub release 资产；**以版本行区分 dev 与稳定**（`0.15.0` vs `0.15.0-dev-…`）。
   - 远程 blob 若为 LF，安装前**转 CRLF**（cmd 批处理遇 LF 直接坏——见 §7）。
   - 备份旧 wrapper（如 `kotlin.bat.bak-<旧版本>`，放仓库外），安装，`kotlin --version` 确认稳定版，再用最小 jvm-cli 工程 `kotlin build` 冒烟。
2. **差异核查批**——按 §4 清单对新 tag 逐域核查，产出带风险级的适配清单。
3. **schema 重提取**——新 tag 进 `_ref_kotlin-toolchain`，重跑提取器，审查 diff（预期：被移除的节消失、hidden 键进白名单），`cargo test` 全绿。
4. **生成器矩阵重测**——重新生成全部组合并与真实 CLI 产物逐字节比对。基线矩阵（13 组）：9 个 KMP 平台组合（k-android / k-ios / k-desktop / k-web / k-server / k-default3 / k-all / k-ad / k-ws）+ 4 个模板形态（jvm-cli / kmp-library / ktor-server / spring-boot-kotlin）。`scripts/generate_generator_toml.py` 必须保持 byte-identical（幂等校验）。
5. **newmodule / fileTemplates 对齐**——7 个 UI 模板骨架与官方 `.ft` 模板逐字节一致（§3.2）。
6. **版本基线更新**——`completion.rs` 回退基线、版本兼容提示基线（自有功能）、以及任何 `Since` 门控的补全行为。
7. **本地验证与收尾**——`cargo test` 全绿 → `sync-install.ps1 -Install`（两处 dist/ 副本由脚本覆盖）→ **用 release CLI pack + check**（v0.1.61 era Linux CLI 跑在 WSL；见 §7 坑）→ CHANGELOG（双语、用户向文风，参照 CHANGELOG.md/CHANGELOG.zh-CN.md；`plugin.toml` 的 change-notes 保持固定 GitHub 指针，仅当宿主要求版本变化时更新对应行）→ README/docs 微调。
8. **复核本 runbook**并记录修正。

## 6. 已知偏差台账

| 偏差 | 原因 | 升级时复核点 |
|---|---|---|
| 插件**命令**通道（kt-build/check/package/…）走全局 PATH `kotlin`，不用逐工程 wrapper | 宿主 capability pin `(plugin_id, "process:<program>")` 在安装时绑定 program 字符串，逐工程路径进不了 pin（宿主 `ledger.rs:458-484`、`plugins/mod.rs:584-590`） | 关注宿主 API 后续是否解耦 capability/program；run 配置通道同样导出裸 `kotlin`（宿主精确匹配 pin 约束；可在 `Settings → Plugins` 做项目级 `process:kotlin` 覆盖） |
| `kmp-app` **仅选 server** 时仍生成 `shared/`（CLI 不生成） | 宿主 `when` 无跨字段 OR；以字段 hint（"至少选一个 UI 平台；纯服务器用 Ktor 模板"）与头部偏差声明缓解 | 宿主 scaffold 引擎支持 OR/NOT 条件后修正生成逻辑 |
| 生成器文件正文用 **LF** 行尾（CLI Windows 产物为 CRLF） | 宿主 scaffold 引擎无平台行尾逻辑；`kotlin.bat` 是例外（经 `\r` 转义保留 CRLF） | 引擎增加行尾策略后切换 |
| 缺失 wrapper 的 quick-fix 用**内嵌模板**（官方运行时从 Maven 拉取） | batch H（2026-12-20）起：quick-fix 镜像 `fetchLatestVersion` 语义——经可选授权 `net:cache-redirector.jetbrains.com` 及其 307 重定向目标 `net:artifacts-caching-proxy.aws.intellij.net`（metadata + dist `.sha256` 旁车两个只读 GET，过滤 `-dev-` 取最大版本，失败回退内嵌稳定模板），把获取到的版本盖进逐字节一致的模板。官方明文 wrapper 脚本 URL 在反编译字节码中丢失且渠道该路径无此文件（已实测 404）；盖章替换正是 CLI 自身的生成方式（`sources/amper-wrapper`），终态一致。官方 `KOTLIN_CLI_DOWNLOAD_ROOT` 覆盖对插件取数不生效（沙箱无法读宿主环境变量）；该变量仍由生成的 wrapper 脚本本体在 CLI 自举时读取 | CLI 升级时复核 metadata URL / 旁车文件形态（§5 步骤 1）；环境变量说明 |
| **CLI 版本兼容提示**（自有功能；官方没有） | 用户裁定的新增：工程 wrapper pin 早于/晚于插件基线（0.15.0）时提醒 | 每次升级更新基线；保持只提示不阻断 |
| 离线诊断的**呈现层**（severity 分级与文案）为本插件自有 | severity 沿官方 frontend 检查分层（missing/blank/type = Error；unknown-key/bad-dependency/platforms = Warning），而 CLI 一律以终端 ERROR 渲染；文案除 `missing-product`（官方原文）外为自有精简版。规则集与锚点经 2026-12-18 探测矩阵（39 例，单元测试锁定）验证 | 升级时按规则重跑探测矩阵；仅当 CLI 规则语义（而非 severity）变化时才调整 |
| 不生成二进制产物：launcher PNG / `Assets.xcassets` / `.mcp.json`；`{{kotlin.scripts}}` 锚点不携带 | 文本生成器能力边界；宿主把 unknown 字段渲染为空 | 宿主引擎支持二进制/资源输出后重审 |
| iOS targets 未做构建验证 | 开发机仅 Windows | 有 macOS 可用性时补测 |
| `git init` 留给宿主向导自带 checkbox | 宿主已有该功能 | — |

## 7. 坑（项目级、与升级相关）

- **`.bat` 必须 CRLF**。远程 blob（GitHub raw）是 LF；cmd 遇 LF 直接坏。安装前转换。生成器 TOML 内 `kotlin.bat` 内容用 basic multiline string + 显式 `\r` 转义（block scalar 会剥 `\r`）——重新生成时保持该表示。
- **Windows longpaths**：`_ref_kotlin-toolchain` checkout 曾出现约 5295 个假 deletions；开启 git longpaths 解决。干净重克隆后再查一次。
- **会 spawn JVM 的 CLI 命令需经 `JAVA_TOOL_OPTIONS` 注入代理**——CLI 的依赖下载不认单独的 `HTTP_PROXY`。
- **dev 与稳定版 wrapper 辨别**：看 pin 的版本行（`0.15.0-dev-4679` vs `0.15.0`）。只有稳定版可作对齐基线。
- **打包**：本地 cargo 安装的 `openidea-plugin` CLI（0.1.60 era）会**静默丢弃** `[[contributes.projectGenerators]]`（"not supported by this version of the IDE; skipped"）。pack/check 一律用 release CLI（v0.1.61 Linux 二进制跑 WSL，存放在 job tmp；见 AGENTS.md）。
- **显示层词污染**：键名/路径的单次文本读取可能显示损坏的 8 字母假词；以字节级输出（`od -c`、文件哈希）或实跑为准，不采信单次文本显示。
