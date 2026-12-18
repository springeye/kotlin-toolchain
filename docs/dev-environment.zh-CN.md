# 开发环境搭建

本文介绍如何在一台新机器上完成本插件的构建、调试与巡检环境搭建。所有命令均在 Windows 10 / PowerShell 7（`pwsh`）实测验证；未验证的步骤已标注。只需要搭 AI 巡检的无头机器，直接看[巡检引导](agent-patrol-schedule.zh-CN.md)即可。

## 环境要求

- Rust stable（rustup，本机经 scoop 安装），含 `wasm32-wasip2` target
- Python 3（schema 管线、巡检脚本）
- Windows 下 PowerShell 7（`pwsh`）（安装同步脚本、宿主集成）
- `openidea-plugin` CLI（来自 OpenIDEA SDK）
- GitHub 访问需要的代理（本文以 `http://127.0.0.1:7897` 为例）

## 逐项安装与验证

```sh
rustup target add wasm32-wasip2        # wasm target
cargo --version                        # rustup 工具链已在 PATH
python --version
pwsh --version
```

GitHub 访问需在当前 pwsh 会话设置代理：

```powershell
$env:HTTP_PROXY  = "http://127.0.0.1:7897"
$env:HTTPS_PROXY = "http://127.0.0.1:7897"
```

从 SDK 仓库安装 CLI（编译量大；需代理）：

```sh
cargo install --git https://github.com/l0ng-ai/openidea ide-host --bin openidea-plugin
openidea-plugin --version   # 验证；本机未验证——见下注
```

> **Windows 注意：** OpenIDEA 官方 release 没有 Windows 平台的 CLI 资产（Linux 有 `openidea-plugin-linux-x86_64.gz`），Windows 上必须如上用 `cargo install` 自行编译。另外旧版 CLI 打包时会拒绝 `contributes.projectGenerators`——若 `openidea-plugin check`/`pack` 报生成器贡献相关的错，说明 CLI 太旧，需从 SDK `main` 重新编译安装。（WSL 下 v0.1.61 CLI 已验证；Windows 自编译版本未验证。）

## 构建与测试

```sh
cargo test                                 # 单元测试（mock host）
openidea-plugin build .                    # -> dist/plugin.wasm
openidea-plugin check .                    # 清单与贡献校验
```

CLI 缺失时，等价命令为 `cargo build --release --target wasm32-wasip2`，产物在 `target/wasm32-wasip2/release/*.wasm`，需自行复制为 `dist/plugin.wasm`。

提交规范（英文 Conventional Commits、测试门禁、pathspec 纪律）见 [CONTRIBUTING.md](../CONTRIBUTING.md)。

## 本地调试（dogfood）

1. 组装可安装的包并校验：`pwsh -File scripts/sync-install.ps1`——不带 `-Install` 参数时只组装 `dist/plugin` 并执行 `check`；加 `-Install` 才同步到 IDE 插件目录。
2. 开发挂载：`openidea-plugin link dist/plugin`。（也可手写 `%APPDATA%/ai.l0ng.openidea/plugins/links.json`，格式 `{"paths": ["<包目录绝对路径>"]}`；包目录须含 `plugin.toml`、`dist/plugin.wasm`、`icon.svg`、`icons/`、`web/`、`generators/`、`README.md`。）
3. 首次加载宿主会弹出 5 项必需能力的授权确认（`project.read`、`project.write`、`process:kotlin`、`events`、`storage`）；授权台账记录在 `%APPDATA%/ai.l0ng.openidea/plugins/grants.json`，按主体记账——市场安装按插件 id、dev-link 按目录路径，重建不重复询问；同能力集更新静默接受。市场版卸载/重装会清空授权记录。
   **已知坑：** 手工把包放进 `plugins/<id>/`（Installed 形态）不会触发授权确认 UI，插件会卡在 `NeedsConsent` 死状态、贡献全部不注册——务必走 `link` 流程或市场安装。
4. 生效：在 `Settings › Plugins` 触发重读或重启宿主。宿主进程启动时间必须**晚于** wasm 构建时间，新 wasm 才会被加载。
5. run/test 配置程序：导出的配置一律使用裸 `kotlin`，匹配清单声明的 `process:kotlin`。wrapper 脚本只用于检测（版本 pin、诊断、快速修复）——不要把 wrapper 绝对路径用作动态 run 配置的 `program`：宿主只接受与已有 pin 字符串精确匹配的程序，不匹配的配置会被静默丢弃。若要改为运行工程 wrapper，可在 `Settings → Plugins` 将项目级 `process:kotlin` 程序覆盖为 wrapper。若 run/test 配置未出现，请检查 `Settings` 中该插件的授权/pin。

### 排障

- 宿主日志：`%LOCALAPPDATA%/ai.l0ng.openidea/logs/openidea.<日期>.log`；插件 `eprintln!` 输出带 `ide_plugin::runtime: stderr:` 前缀出现在其中。
- 插件单次调用有 500ms 硬超时，超时会杀掉插件进程；链式求值要缓存中间结果，避免走热路径。
- 改动不生效时，先核对宿主进程启动时间与 wasm 构建时间（见第 4 步）。

## Release 打包

```sh
openidea-plugin pack    # 从仓库根按 plugin.toml 打包
openidea-plugin check <pkg>
```

Windows 坑：cargo 安装的旧版 CLI（低于 0.1.61）拒绝 `contributes.projectGenerators`，会把 `generators/` 从包里静默丢掉。用 v0.1.61 Linux CLI（release 资产 `openidea-plugin-linux-x86_64.gz`，可在 WSL 下）验证打包：解包 `.oiplugin` 确认 `generators/` 条目齐全，再 `check` 无警告。发布流程见 [AGENTS.md](../AGENTS.md) 的发布节与 [cli-upgrade-runbook.md](cli-upgrade-runbook.zh-CN.md)。

## 自动化巡检

AI 巡检（Issue 巡检 + PR 评审跟踪）采用事件侦测 + 每日 automation 兜底。新机器上按 [agent-patrol-schedule.zh-CN.md](agent-patrol-schedule.zh-CN.md) 的「新环境引导（Bootstrap）」一条提示词即可全自动搭建：事件侦测常驻进程（`python scripts/agent-patrol-watch.py --watch --interval 300`）、每日兜底 automation（cron `30 9 * * *`，时区 `Asia/Shanghai`）以及分时段模型规则（北京时间工作日高峰只用 GLM 系模型；空闲时段可用 DeepSeek）。
