# 计划三：P5 清理收尾 + 向导补课（kt-init）

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 收掉计划二终审移交的 6 项遗留（quickfix 生产 fs 收紧、references_at_lsp 处置、open_permissions hover 提示、search 假锚点、kt-init 向导、README 全清单），并把 brief 缺失的派发流程漏洞固化为门禁。

**Architecture:** 全部在既有插件单 crate（src/*.rs + plugin.toml + README.md）内做增量：T1–T3 是收紧/勘误类小任务，T4 是唯一新功能（kt-init 命令薄封装 CLI `kotlin init`），T5 纯文档，T6 终审。基线：main 100191c（223 测全绿）。

**Tech Stack:** Rust→wasm（openidea-plugin SDK rev 07f28f1）、cargo test、wasm32-wasip2。

**Spec:** 计划二终审报告 `.superpowers/sdd/2026-12-16-full-parity-p2-p3-p4/task-9-final-review.md`（遗留三态清单与 dogfood 清单）+ 计划二 Task 7 节的向导设计裁定（`docs/superpowers/plans/2026-12-16-full-parity-p2-p3-p4.md:77-79`）。

## Global Constraints

- 生产代码读写项目内文件一律走 `host::project_of(&path)` + `Project::read_file`；`std::fs` 只允许出现在 `#[cfg(test)]`（AGENTS.md 红线：mock 外 fs 授权静默失败/不可用）。
- 子代理只做指派任务；每任务 TDD（RED→GREEN）+ 独立审查 + 必要修复轮。
- **Brief 门禁（本计划新增流程规则）**：派发每个任务前必须先写 `task-N-brief.md`（授权文件清单 + 验收口径），无 brief 不派发——修复计划二 task-3/4/7 brief 缺失的系统性漏洞。
- 每任务独立提交：逐文件 add，提交说明（英文）用 UTF-8 文件 + `git commit -F`（不用 -m）。
- commit 前全量 `cargo test` 绿；涉及 wasm 产物的任务构建 `cargo build --target wasm32-wasip2 --release`。
- 逐文件 add；不改既有公共行为（只增不减），completion.rs 的 Since 语义不动。

## Review Focus

1. **非项目内文件路径进 read**（kt-init 校验 target-dir、quickfix 跨文档定位）——期望：项目外路径走 `host::Command`/CLI 或明确授权，不静默空读。钉在 T1/T4 测试。
2. **非 ASCII 键名的 rename/搜索锚点**（UTF-16 列语义）——期望：列偏移一律 `encode_utf16().count()`，多字节前缀下区间不错位。钉在 T3（沿用 `utf16_columns_survive_multi_byte_line_prefix` 模式）。
3. **kt-init 在非空目录误用**——期望：CLI 报错透传给用户可见（不吞成静默失败）。钉在 T4。
4. **LSP Err/空结果的降级形态**——期望：Err 文案可读，不 panic、不静默 None。钉在 T2（若有挂点）。
5. **README 与 plugin.toml 漂移**——期望：每个新命令/授权/能力在两处同时出现。钉在 T5 核对表。

---

### Task 1: quickfix 生产 std::fs 回退收紧

**Files:**
- Modify: `src/quickfix.rs`（`std::fs::read_to_string` 回退，约 :139-161）
- Test: `src/quickfix.rs` 既有测试模块

**Interfaces:**
- Consumes: `host::project_of(&path)`、`Project::read_file`（T7 修复轮已验证的读法）；quickfix 现有 `file_kind` / 诊断→编辑流程不变。
- Produces: `read_doc_text(path: &str) -> Option<String>`（新私有 fn，只走 host 读路径）；调用点从 std::fs 回退改为该函数。

- [ ] **Step 1: 写 RED 测试** — `read_doc_text_falls_back_to_none_without_host_read`：cfg(test) 下 host mock 不提供文件 → 返回 None（不再有 std::fs 兜底读到真实磁盘的路径）；并保留既有 quickfix 行为测试全绿。
- [ ] **Step 2: 跑测试确认 RED** — `cargo test read_doc_text -v` → FAIL（函数不存在）。
- [ ] **Step 3: 实现** — 删除 `std::fs::read_to_string` 回退分支（quickfix.rs:161），统一 `host::project_of` + `read_file`；项目外路径返回 None（quickfix 只服务项目内 yaml，属预期）。
- [ ] **Step 4: 全量绿** — `cargo test` → 223+ 全绿。
- [ ] **Step 5: Commit** — `src/quickfix.rs`，提交说明「quickfix 生产读路径收紧为 Project::read_file」。

### Task 2: references_at_lsp 处置 + open_permissions hover 提示挂点

**Files:**
- Modify: `src/kotlinnav.rs`（:203、:504-513 references_at_lsp 及 dead_code 区）
- Modify: `src/diagnostics.rs` 或 hover 产出点（拒授 hover 处加 open_permissions 提示文案）
- Test: 对应测试模块

**Interfaces:**
- Consumes: `host::open_permissions`（SDK 文案查询，签名以 `_ref_openidea_core/sdk/rust/openidea-plugin/src/host.rs` 实测为准——实现者第一步必须先查证）。
- Produces: 裁定后的 kotlinnav 面貌（删除 dead code 或接通挂点）；拒授 hover 文案常量 `LSP_PERMISSION_HINT`。

- [ ] **Step 1: 查证 + 裁定记录** — 读 SDK host.rs 确认 `open_permissions` 签名与 references 挂点可行性；在 brief 追加一节记录裁定：**默认裁定 = 删除 references_at_lsp dead code（YAGNI），hover 权限提示落地**；若实现中发现低成本挂点（<30 行），可改接通并记录理由。
- [ ] **Step 2: RED** — `references_at_lsp_removed_no_callers`（编译期保证：删除后 grep 无引用）+ `denied_hover_mentions_open_permissions`：mock 拒授时 hover 文本含权限提示。
- [ ] **Step 3: 实现** — 删除或接通 dead code；hover 拒授分支追加 `open_permissions` 查询结果提示。
- [ ] **Step 4: 绿** — `cargo test` 全绿 + `cargo build --target wasm32-wasip2 --release`。
- [ ] **Step 5: Commit** — 涉及文件逐个 add，「references dead code 处置 + 拒授 hover 权限提示」。

### Task 3: search 真源精确锚点

**Files:**
- Modify: `src/search.rs`（`SearchSources::catalog_keys` / `yaml_keys` 的 `{root}/module.yaml` 硬编码假设）
- Modify: `src/catalogrefs.rs`（若需在枚举时携带来源文件路径）
- Test: `src/search.rs` 测试模块

**Interfaces:**
- Consumes: `catalogrefs::catalog_key_refs` 返回的来源信息；`cache::catalog_keys` 的目录覆盖语义。
- Produces: search 结果 `target` 为**真实来源文件**的绝对路径 + 实际行号（替换 line:0 占位）；`Source { path: String, line: u32 }` 或等价结构（实现者按现有 Location 结构最小改动定名，写进 brief 的 Interfaces）。

- [ ] **Step 1: RED** — `search_targets_point_at_declaring_file`：子模块 catalog 文件声明的键，search 跳转 target 指向该子模块文件而非 `{root}/module.yaml`；`search_line_is_real_not_zero`：行号为声明行。
- [ ] **Step 2: 跑 RED** — `cargo test search_targets -v` FAIL。
- [ ] **Step 3: 实现** — 枚举侧记录来源 path+line，随结果透出；UTF-16 列语义沿用既有约定。
- [ ] **Step 4: 绿** — `cargo test` 全绿；既有 `utf16_columns_survive_multi_byte_line_prefix` 不回归。
- [ ] **Step 5: Commit** — 「search 跳转锚点指向真实声明位置」。

### Task 4: kt-init 向导（CLI init 薄封装）

**Files:**
- Modify: `src/lib.rs`（`run_command` 匹配表追加 `"kt-init"` arm，参照 kt-convert 模式 :747）
- Modify: `src/cli.rs`（若需 `kotlin_init_command(args)` 拼装 helper，与既有 `kotlin_host_command` 同层）
- Modify: `plugin.toml`（`[[contributes.commands]] id="kt-init"` + `process:kotlin` 授权核对——既有授权已含 kotlin 则不加）
- Test: `src/lib.rs` 测试模块

**Interfaces:**
- Consumes: `host::Command::new("kotlin")` + `host::run_command(cmd, project, stdin)`（SDK host.rs:1658/2318）；计划二 Task 7 节设计裁定：arg=模板 id，四模板枚举校验；命令拼装 `kotlin init --from-template <t> --target-dir <dir> --no-git --no-ai`；默认 target-dir = 当前工程目录。
- Produces: 命令 `kt-init`（arg: 模板 id 字符串）；非法模板 id → `Error::Invalid` 文案枚举四个合法值；CLI 非零退出/非空 stderr 原样透传为 Error（不吞）。

- [ ] **Step 1: RED 三个钉测试** — ①`kt_init_rejects_unknown_template`（非法 id 拒绝且文案列出合法模板）②`kt_init_args_match_design`（mock run_command 捕获 argv 逐项断言 `init/--from-template/<t>/--target-dir/<dir>/--no-git/--no-ai`）③`kt_init_surfaces_cli_failure`（mock 返回非零 → Err 含 CLI stderr 原文）。
- [ ] **Step 2: 跑 RED** — `cargo test kt_init -v` FAIL。
- [ ] **Step 3: 实现** — `kt-init` arm + 模板枚举校验 + argv 拼装 + `run_command` 透传；四模板 id 以本机 `kotlin init --help` 实测清单为准，写进 brief 附录（实现者第一步实测并记录）。
- [ ] **Step 4: 绿 + 构建** — `cargo test` 全绿；wasm release 构建通过。
- [ ] **Step 5: Commit** — lib.rs/cli.rs/plugin.toml，「kt-init 向导命令：kotlin init 薄封装」。

### Task 5: README 新能力全清单更新

**Files:**
- Modify: `README.md`
- Modify: `plugin.toml`（仅当核对发现漂移需补声明时）

**Interfaces:**
- Consumes: 全部已落地能力面（T1–T4 产出 + 计划一/二全部命令与授权）。
- Produces: README「能力/命令/授权」三清单与 plugin.toml 逐项一致。

- [ ] **Step 1: 核对表** — 脚本化提取 plugin.toml 全部 `[[contributes.*]]` id 与授权段，与 README 现文逐项 diff，差异清单写进 brief。
- [ ] **Step 2: 补写** — README 补齐差异项（含 kt-init 用法、--no-ai 默认说明、search 三真源语义、四模板清单）。
- [ ] **Step 3: 验证** — `cargo test`（README 不影响测试，跑全量防意外）+ 人工核对差异清单清零。
- [ ] **Step 4: Commit** — 「README 能力清单对齐 plugin.toml」。

### Task 6: 终审收口

**Files:**
- Create: `.superpowers/sdd/2026-12-16-p5-cleanup/task-6-final-review.md`

**Interfaces:**
- Consumes: T1–T5 报告 + 计划二终审的 dogfood 9 条清单。
- Produces: 终审报告（核验/只增不减/遗留三态/下计划建议）。

- [ ] **Step 1: 全量核验** — `cargo test` 全绿计数 + wasm release 构建 + `cargo clippy -p <crate> --all-targets -- -D warnings`（commit 前一次性跑）。
- [ ] **Step 2: 只增不减** — diff 基线 100191c..HEAD，删除行逐类核。
- [ ] **Step 3: dogfood 清单合并** — 计划二 9 条 + 本计划新增（kt-init 四模板实测、README 核对）汇成可执行步骤。
- [ ] **Step 4: 输出报告 + 结论**。

## Progress

- [ ] T1 quickfix fs 收紧
- [ ] T2 references 处置 + hover 权限提示
- [ ] T3 search 真源锚点
- [ ] T4 kt-init 向导
- [ ] T5 README 全清单
- [ ] T6 终审 + 合并

## Self-Review 记录

- Spec 覆盖：终审 6 项移交逐一映射 T1(quickfix fs)/T2(references+open_permissions)/T3(search 假锚点)/T4+T5(向导+README)；brief 缺失流程漏洞 → Global Constraints 门禁。✅
- T2 裁定性任务（删 vs 挂点）已在 Step 1 固化默认裁定与升级条件，不留 TBD。✅
- 类型一致性：T4 argv 断言与设计裁定字符串一致；T3 Source 结构留给实现者按现有 Location 定名（brief 强制回填）。✅
- 比例：计划短于实现体量，无代码转写。✅
