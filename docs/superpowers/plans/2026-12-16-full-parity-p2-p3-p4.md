# 计划二：P2 构建运行 + P3 语义导航 + P4 向导与生态

日期：2026-12-16 · 前置：计划一（P0+P1）已合并 master（8b92b43，147 测基线）
事实来源：recon-plan2 事实单（.superpowers/sdd/2026-12-16-full-parity-p0-p1/progress.md 附录）+ 本机 CLI 实测（2026-12-16，kotlin --help 全量）

## 全局约束（每个任务绑定）

- 参考目录（_ref_*）只读；官方反编译产物不复制进仓库。
- cargo test 147 基线只增不减；wasm32-wasip2 构建通过；长命令后台跑。
- 逐文件 git add（绝不 git add -A）；中文提交 `git commit -F <utf8文件>`。
- 显示层词污染：键名/授权名核对用字节级比对。读项目文件用 `Project::read_file`。
- 新增能力必须在 plugin.toml 声明并在 README 说明。
- 子代理只做指派任务；每任务 TDD（RED→GREEN）+ 独立审查 + 必要修复轮。

## 实测 CLI 事实（本机 kotlin CLI，2026-12-16）

- `kotlin run -m <mod> -p <platform> -d <device-id> -v (debug|release) --compose-hot-reload --port <int> --main-class <fqcn> --working-dir <path> -- [<args>]`（-p 支持 android/ios 等；-d 支持 Android/iOS 设备）
- `kotlin show <modules|deps|tasks|checks|commands>`（注意显示污染：真实子命令 deps/dependencies 以 `kotlin show --help` 输出为准）
- `kotlin init --from-template (jvm-cli|kotlin-multiplatform-library|ktor-server|spring-boot-kotlin) --target-platform ... --target-dir <path> --project-id ... --overwrite --no-git --no-ai --agent ...`；另有 `kotlin new`（新目录）
- `kotlin clean | clean-shared-caches | check | package | publish | do <custom>`
- `kotlin tool <jaeger|jdk|generate-keystore|klib|convert-project>`

## SDK 关键 API（recon 事实单，file:line 可查 progress.md 附录）

- `host::set_console_rules(&[ConsoleRule])`（样式）、`host::set_console_links(&[ConsoleLinkRule])`（点击→插件自有 command，需 `[[contributes.commands]]` 已声明）；`host::open_location(path, line, column)`（跳转）。
- `host::open_log_tab(key, title, &ProcessLog{program,args,toggles})`——宿主 spawn+跟随输出；插件无追加行 API；console rules 对 log-tab 是否生效未确认（dogfood 验证项）。
- `trait Details { detail(view,key,ctx)->Vec<Tab> }` + `Pane::Log|Text|Message`；`trait InlayHints { inlay_hints(doc,range)->Vec<InlayHint> }`；`trait RenameProvider{prepare_rename,rename->Vec<(String,Vec<TextEdit>)>}`（跨文件）；`trait SearchProvider{search(category,query,limit,ctx)}`（需 `[[contributes.searchCategories]]`）。
- LSP 消费：`host::lsp_definition/lsp_references/lsp_hover_info/...`，需能力 `code.semantics`；通用透传需 `lsp:<server>` 授权。
- `Project::search_text(&TextQuery, limit)`（授权 project.read）；`Project::run_process(program,args,stdin)`（process:<program>）。

## 任务分解与并行车道

**车道 A（串行，共享 lib.rs/plugin.toml）**：T1→T2→T3→T4→T7
**车道 B（并行，纯新文件，注册推迟给 T7 集成）**：T5、T6 与车道 A 并行
**T8 与任意车道并行**（quickfix.rs 内部，不动 lib.rs）

## Task 1: P2① console links + rules（车道A）console links + rules
- `src/console_view.rs`（新建）：`install()` 调 `set_console_rules`（ERROR 红/WARN 黄整行或片段）+ `set_console_links`（pattern 匹配 `file:line:col`，command=`kotlin-toolchain.open-location`，argument 捕获）。
- lib.rs：activate 调 `console_view::install()`；`run_command` 分发新内部命令 `open-location`：解析 `arg`（相对路径:line:col）→ `host::open_location`。
- plugin.toml：contributes.commands 增 `open-location`。
- TDD 钉测试：①links/rules 注册断言（mock host 状态）②`open-location` 命令解析 arg→open_location 参数断言（含相对路径接工程根、无行列默认 0）。
- Review Focus：正则限 Rust/JS 共享子集（无 lookaround/命名组）；pattern 长度≤512、条数≤100。

## Task 2: P2③+P4②③④ run 目标扩充 + 命令批（车道A）run 目标扩充 + 命令批
- runconfigs.rs：`configurations_for` 增发——①iOS/Android/WasmJs/Native/Desktop run 配置（模块 product/platform 匹配时 `run -m <id> -p <platform>`；有 device 概念的先不带 -d，参数透传后续）②HotReload 配置（compose 模块 `run -m <id> --compose-hot-reload`）③Ktor/Spring 模块 run 配置（run -m 通用）。id 规则沿用 `kt.{slug}.{kind}`，MAX_CONFIGS 语义不破坏（900 上限，test 优先）。
- cli.rs/lib.rs：命令 `kt-clean`/`kt-check`/`kt-package`/`kt-convert`（convert=`tool convert-project`）+ `kt-jaeger`（`tool jaeger`）——一律 `host::open_log_tab(ProcessLog)` 委托宿主 spawn；run 配置的 platform 参数拼装纯函数化便于测试。
- plugin.toml：commands 增补。
- TDD 钉测试：①各 product/platform 组合产出的配置集合（platform 参数正确、无平台不产配置）②id 冲突/上限不回归 ③命令→ProcessLog args 断言。
- Review Focus：MAX_CONFIGS 裁剪顺序；-p 值与 module.yaml platforms 的映射表来源（与 schema_data 口径一致）。

## Task 3: P2② show 家族视图（车道A）show 家族视图
- `src/showview.rs`（新建）：拉取 CLI 输出（`Project::run_process("kotlin", ["show","modules"|"tasks"|...])`）解析为 TreeItem 树（modules 平铺/分组；deps 依赖图层级；tasks 列表+依赖子节点）；缓存进 storage 或内存（一次性拉取，`refresh_view` 重拉）。
- lib.rs：views 贡献新视图（kotlin-show，Body::Tree），commands `kt-show-modules`/`kt-show-tasks`/`kt-show-deps` → `host::reveal_view` + 拉取。
- plugin.toml：[[contributes.views]] 增补 + commands。
- TDD 钉测试：①解析器对样例输出的树构造（嵌入样例字符串）②命令→reveal/拉取参数断言③CLI 失败时视图显示错误节点不 panic。
- Review Focus：`kotlin show` 是阻塞 run_process（首次秒级）——不得在 provider 热路径；解析对 0.14.1 输出格式稳健（无输出→错误节点）。

## Task 4: P3① LSP-first 语义（车道A）LSP-first 语义
- kotlinnav.rs：`definition_at`/新增 `references_at`/`hover_at` 改为「先 LSP 后自研」包装：`lsp_definition`/`lsp_references`/`lsp_hover_info` 空/Err → 落现有 Edges。
- lib.rs：definition/hover providers 走新包装。
- plugin.toml：capabilities 增 `code.semantics`；README 说明降级语义。
- TDD 钉测试：①LSP 可用（mock 返回值）时用 LSP 结果 ②LSP 空/Err 落 kotlinnav（对 fixtures kt 文件断言不回归）③yaml 路径不受影响。
- Review Focus：server 名/授权拼写以 mock+文档为准（`lsp:<server>` 透传本任务不用）；50ms 预算——LSP 调用仅事件驱动 provider 内。

## Task 5: P3②③ catalog 反查 + inlay-hints（车道B）catalog 引用反查 + inlay-hints
- `src/inlays.rs`（新建）：①`catalog_refs(doc) -> Vec<InlayHint>`（`$catalog.key` 行内 GAV 提示，GAV 来自词表解析）②product 平台展开提示（`product { platforms }` 行内）。`InlayKind::Other`。
- lib.rs 引用反查工具函数：`catalog_key_refs(key) -> Vec<Location>` 用 `Project::search_text`（include `**/module.yaml`）——供 T6 rename 复用，纯函数+mock 测试。
- 自测独立 rustc --test（数据/解析纯函数）；注册推迟 T7。
- TDD 钉测试：①$catalog.key 行内 hint 位置与 label ②非引用行零 hint ③search_text 查询参数构造断言。

## Task 6: P3④⑤ rename + search（车道B）rename-provider + search-provider
- `src/rename.rs`（新建）：`RenameProvider` 实现——`prepare_rename`（光标在 `$catalog.<key>` key 段才可改）；`rename` 用 T5 的 `catalog_key_refs` 收集跨文件位置→逐文件 TextEdit（替换 key 段）。跨文件编辑由返回 `Vec<(String, Vec<TextEdit>)>` 承载。
- `src/search.rs`（新建）：`SearchProvider` 实现——category `kotlin-toolchain`：query 匹配模块名（内存模块清单）+ catalog key（词表）+ yaml 键名（schema_data top_keys），`SearchTarget::Location` 直达行。
- 注册（register arm/plugin.toml searchCategories）推迟 T7。
- TDD 钉测试：①key 段 prepare_rename range/placeholder ②rename 产出跨文件 edits（mock 双文件）③search 三类来源命中与 Location 正确 ④非 key 位置 prepare=None。

## Task 7: P4① 向导 + 全量注册（车道A）向导薄封装 + 全量注册
- lib.rs/plugin.toml：注册 T5/T6 产物（inlay_hints/rename/search arms + `[[contributes.searchCategories]]` + capabilities）。
- 向导 commands：`kt-init`（arg=模板 id，四模板枚举校验）→ 在**当前工程外目录**？——设计裁定：命令在目标目录运行 `kotlin init --from-template <t> --target-dir <dir> --no-git`（--no-ai/--agent 处理：非交互模式必需，默认 `--no-ai`；报告记录）+ 完成后 `open_project` 提示或 reveal view。命令参数收集受限（无 wizard 宿主 API）：v1 用命令枚举 + 当前工程目录为 target-dir 缺省，README 记录用法。
- README：新增能力/命令/授权全清单更新。
- TDD 钉测试：①模板 id 校验（非法拒绝）②args 拼装断言 ③inlay/rename/search 注册后 mock 端到端往返。
- Review Focus：`--no-ai` 默认是否符合设计（设计未提，lead 裁定：默认 --no-ai，报告记录）；init 在工程内误用的防护（target-dir 非空且无 --overwrite → CLI 报错透传）。

## Task 8: quick-fix 扩充 + 双源键表统一（并行）quick-fix 扩充 + 双源键表统一
- quickfix.rs：新增 bad-dependency→catalog key 替换 fix（GAV 反查词表命中→rename 为 `$catalog.key`）；按 recon C19 清单对其余项逐条裁定可行/不可行，裁定表写入 docs/superpowers/plans/2026-12-16-full-parity-p0-p2.md 附录（只读参考，不写 _ref）。
- **双源键表统一**（终审升级项）：diagnostics_check.rs 键表迁 `schema_data::top_keys`（按 CLI 版本 Stable 过滤，与 completion 同口径），消除「rename 后诊断仍报」错位；schema_keys.rs 保留作兼容层或删除（测试同步改）。
- TDD 钉测试：①GAV→catalog key 建议与编辑 ②双源统一后 description/New 键不再被诊断误报 ③既有 quick-fix 不回归。

## Task 9: 终审（lead）
- 跨任务集成审查 + cargo test 实跑 + Review Focus 全核对 + dogfood 验证项清单（console links 对 log-tab 是否生效、lsp server 名实测、init 真跑）交给用户一次性验收。

## 状态

- [ ] T1 console links/rules
- [ ] T2 run 目标扩充 + 命令批
- [ ] T3 show 家族视图
- [ ] T4 LSP-first 语义
- [ ] T5 catalog 反查 + inlay-hints
- [ ] T6 rename + search
- [ ] T7 向导 + 集成注册
- [ ] T8 quickfix 扩充 + 双源统一
- [ ] T9 终审 + 合并

## Self-Review 记录

（执行中填写）

