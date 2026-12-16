# 全功能复刻 · 计划一（P0 正确性 + P1 编辑体验）Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 修复正确性缺陷（诊断残留、无过滤事件、无缓存），并把编辑体验升级到官方水准（schema 键表+Markdown 描述、深度补全下钻、hover、quick-fix）。

**Architecture:** 键表/描述作为静态数据从 Apache-2.0 的 `_ref_kotlin-toolchain` sources/frontend KDoc 提取生成 `src/schema_data.rs`（脚本 `scripts/extract_schema_data.py`，输出入库、脚本入库但参考目录不入库）。补全/hover/quick-fix 都沿 amperTreePath 在 schema_data 上查询。诊断残留用 storage 记录「上次发布清单」，构建通过时对旧路径发布空集。

**Tech Stack:** Rust → wasm（openidea-plugin SDK），serde_yaml，MockHost 单测，Python 提取脚本（仅生成期使用）。

**Spec:** `docs/superpowers/specs/2026-12-16-full-parity-design.md`（P0 节 + P1 节）

## Global Constraints

- 键表事实源 = `_ref_kotlin-toolchain` 开源源码 KDoc（Apache-2.0）；`_ref_official-plugin/` 反编译产物仅交叉对照，不复制其代码或文本进仓库。
- 版本锚：键表双切片，`pub enum Since { Stable, New }`——Stable = 0.14.1（本机 CLI 实测版本）已存在的键；New = 0.15+/0.16 新增。运行时偏差仅告警不阻断。
- OpenIDEA 0.1.60 / API 1.24.0；新用宿主能力须在 `plugin.toml` 的 capabilities 声明（本计划新增：`storage`）。
- providers 目标 ~50ms：schema_data 静态数据（预计 <1MB），查询为纯内存遍历。
- 验证命令：`cargo test`（当前 119 测全绿，只增不减）；改动 wasm 后经 `scripts/sync-install.ps1` 同步安装做 dogfood。
- 中文提交说明用 `git commit -F <utf8文件>`（本机控制台中文提交说明不可靠）。

## Review Focus

1. **诊断残留**（最可能咬人）：文件 A 上轮报错、本轮 build 通过 → A 的旧诊断必须消失。Task 1 的 `stale_paths_cleared` 测试钉住。
2. **非配置文件改动不唤醒插件**：改一个 `.kt` 不应触发状态刷新。Task 2 的 `subscription_globs_only_config` 测试钉住。
3. **0.14.1 上不出现 0.16-only 键的高置信补全**：CLI 0.14.1 时 `Since::New` 键不进补全主列表。Task 4 的 `new_keys_filtered_on_0_14` 测试钉住。
4. **悬停不在配置键上时返回 None**（不弹空卡片）。Task 6 的 `hover_off_key_returns_none` 测试钉住。
5. **键表提取脚本的幂等性**：重跑 `scripts/extract_schema_data.py` 对已提交的 `src/schema_data.rs` 产出零 diff。Task 4 步骤 5 验证。

---

### Task 1: 诊断残留清零（P0）

**Files:**
- Modify: `src/lib.rs`（`show_problems`）
- Test: `src/lib.rs` `mod tests`

**Interfaces:**
- Consumes: `host::storage_get(key) -> Result<Option<String>, Error>`、`host::storage_set(key, value)`（SDK `host.rs:310-314`）；现有 `problems::parse_problems_output(text) -> Vec<(String, Diagnostic)>`。
- Produces: `fn published_paths_key() -> &'static str { "kotlin-toolchain/published-problems" }`（storage 键，值为 JSON 数组：上次 `publish_diagnostics` 的绝对路径列表）。Task 3 复用该键名常量。

- [ ] **Step 1: 写失败测试** `stale_paths_cleared`：MockHost 先 storage_set 两条旧路径 `["/proj/a.yaml","/proj/b.yaml"]`；`show_problems` 对一份只含 `a.yaml` 问题的 fixture 输出执行后，断言对 `/proj/b.yaml` 调用过 `publish_diagnostics(path, [])`（mock 需记录空发布——若 MockHost 不记录空集，在测试里直接断言 storage 键更新为 `["/proj/a.yaml"]` 且 mock 的 publish 调用列表含 `("/proj/b.yaml", 0)`；MockHost 缺口就在本任务补：给 mock 加 publish 调用记录）。
- [ ] **Step 2: 跑测试确认失败**：`cargo test stale_paths_cleared`，预期 FAIL（旧路径未清）。
- [ ] **Step 3: 实现**：`show_problems` 开头读 storage 键得 `prev: Vec<String>`；发布循环后计算 `stale = prev - 本轮 per_file 路径`，对每个 stale 调 `host::publish_diagnostics(path, &[])`；最后把本轮路径 JSON 序列化写回 storage 键。
- [ ] **Step 4: 跑测试确认通过** + `cargo test` 全量不回归。
- [ ] **Step 5: 提交**（`git commit -F`，说明「修复 show-problems 诊断残留：构建通过后清除旧路径诊断」）。

### Task 2: 精确路径订阅（P0）

**Files:**
- Modify: `src/lib.rs`（`Plugin::activate`）
- Test: `src/lib.rs` `mod tests`

**Interfaces:**
- Consumes: `host::subscribe_paths(kind: &str, globs: &[&str])`（SDK `host.rs:708`）。
- Produces: `pub const SUBSCRIBE_GLOBS: [&str; 3] = ["**/module.yaml", "**/project.yaml", "**/*.toml"]`。

- [ ] **Step 1: 写失败测试** `subscription_globs_only_config`：MockHost.activate 后断言 mock 记录的路径订阅含全部三个 glob、且不再有无过滤 `FilesChanged` 订阅（MockHost 需暴露订阅记录，缺口在本任务补）。
- [ ] **Step 2: 跑测试确认失败**：`cargo test subscription_globs_only_config`，FAIL（当前只有 `host::subscribe(EventKind::FilesChanged)`）。
- [ ] **Step 3: 实现**：`activate` 里把 `host::subscribe(EventKind::FilesChanged)` 替换为 `host::subscribe_paths("files-changed", &SUBSCRIBE_GLOBS)`；`handle_events` 的 `Event::FilesChanged` 分支保持不变（宿主已只派发匹配文件）。注意保留原 subscribe 作为 SDK <0.1.60 降级？不需要——API 1.24.0 已有 subscribe_paths（wit_host.rs:2071 实证），直接替换。
- [ ] **Step 4: 跑测试通过 + 全量**。
- [ ] **Step 5: 提交**「事件订阅改为精确 glob（module.yaml/project.yaml/*.toml）」。

### Task 3: storage 缓存模块清单（P0）

**Files:**
- Create: `src/cache.rs`
- Modify: `src/lib.rs`（声明 mod、`completion.rs::catalog_candidates` 供数路径）
- Test: `src/cache.rs` `mod tests`

**Interfaces:**
- Consumes: `host::storage_get/storage_set`；`model::parse_catalog_keys(text) -> Vec<(String, usize)>`。
- Produces:
  - `pub fn catalog_keys(root: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String>`——优先读 storage 缓存 `kotlin-toolchain/catalog-keys/{norm_root}`（值为 JSON 数组），未命中或 `project.yaml` mtime 不可用时回退直读。
  - `pub fn invalidate(root: &str)`——删除该 root 的缓存键（供 Task 2 事件路径在 config 文件变化时调用）。

- [ ] **Step 1: 写失败测试**（cache.rs `mod tests`，用 MockHost）：①首次调用回退直读并写缓存；②第二次调用改 read 返回不同内容仍返回缓存值；③`invalidate` 后返回新值。
- [ ] **Step 2: `cargo test -p` 对应模块确认失败**（`cargo test catalog_keys`）。
- [ ] **Step 3: 实现 cache.rs**；`lib.rs` 声明 `mod cache;`，`completion.rs::catalog_candidates` 改经 `cache::catalog_keys` 取数。
- [ ] **Step 4: 全量 `cargo test` 通过**。
- [ ] **Step 5: 提交**「storage 缓存 catalog keys + invalidate」。

### Task 4: schema_data 提取（P1 核心）

**Files:**
- Create: `scripts/extract_schema_data.py`
- Create: `src/schema_data.rs`（生成物，入库）
- Modify: `src/lib.rs`（`mod schema_data;`，替换/保留 schema_keys.rs 为薄别名）
- Modify: `docs/module-yaml-schema.md`（升级流程改指脚本）
- Test: `src/schema_data.rs` `mod tests`

**Interfaces:**
- Produces（schema_data.rs 公开 API，后续任务全部依赖）：
  ```rust
  pub enum Since { Stable, New }
  pub enum Kind { Object, Str, Bool, Int, Enum(&'static [&'static str]), List(&'static str), Variant }
  pub struct Entry { pub name: &'static str, pub kind: Kind, pub doc: &'static str, pub since: Since }
  pub fn entries_at(path: &[&str]) -> Vec<Entry>;          // path 为 amperTreePath 段，如 ["product","jvm/app"]
  pub fn find(path: &[&str], name: &str) -> Option<Entry>;
  pub fn top_keys(file: SchemaFile) -> Vec<Entry>;          // SchemaFile::{Module, Project}
  pub enum SchemaFile { Module, Project }
  ```

- [ ] **Step 1: 写失败测试**（先定契约）：①`find(&["product"], "type")` 返回 Some 且 doc 非空；②`entries_at(&["dependencies"])`（真实键名以字节核对为准）含 `version` 且 `Kind` 为 Str；③`top_keys(Module)` 是 0.14.1 7 键的超集；④`entries_at` 对未知路径返回空 Vec 不 panic；⑤`Since::New` 键存在（至少 1 个 0.16 新键，名称从参考仓库 git 历史定）。
- [ ] **Step 2: 跑测试确认失败**（schema_data.rs 不存在）。
- [ ] **Step 3: 写 `scripts/extract_schema_data.py`**：输入 `_ref_kotlin-toolchain/sources/frontend/`，按 `DeclarationOf*`/`amper-frontend-api` 的 KDoc 结构提取 键名/Kind/Markdown 描述/所在版本；Kind 判定规则：嵌套 data class→Object、enum class→Enum(值列表)、String→Str、Boolean→Bool、List<*>→List；`since` 由参考仓库 git log 首次提交版本判定（0.14.1 tag 前为 Stable）。输出 Rust 源文件到 `src/schema_data.rs`。反编译产物 `_ref_official-plugin/decompiled/` 仅用于人工抽查 Kind 判定正确性（抽查 ≥10 个类型），不进生成输入。
- [ ] **Step 4: 跑脚本生成 + `cargo test` schema_data 全过**；`schema_keys.rs` 的三个常量改为从 `schema_data::top_keys` 推导或保留并加注释指向新源（现有 119 测不许回归）。
- [ ] **Step 5: 幂等验证**：重跑脚本 `python scripts/extract_schema_data.py`，`git diff --stat` 对 `src/schema_data.rs` 零变化。
- [ ] **Step 6: 更新 `docs/module-yaml-schema.md` 升级流程**（改为「更新参考仓库 → 跑脚本 → cargo test → diff 提交」）+ 提交。

### Task 5: 深度补全下钻（P1）

**Files:**
- Modify: `src/completion.rs`
- Test: `src/completion.rs` `mod tests`

**Interfaces:**
- Consumes: Task 4 的 `schema_data::entries_at / find / top_keys`；现有 `key_path_at(text, up_to_line) -> Vec<String>`、`module_yaml_completions(...)`。
- Produces: `module_yaml_completions` 行为升级（签名不变）：Object 位置给出 `entries_at` 子键；Enum 位置给枚举值；`Variant` 位置给 `!标签`；`Since::New` 键追加到列表尾部且 detail 带 "0.15+" 标记（主列表只含 Stable——Review Focus 3）。

- [ ] **Step 1: 写失败测试**：①二级键 `dependencies:` 下换行触发补全含 `version`、`languageFeatures` 等 schema 子键（不再只有硬编码 2 个）；②枚举位置（如 product type 值）给出 `jvm/app` 等；③settings.compose 下布尔键给 true/false；④CLI=0.14.1 场景下 0.16 新键不在主列表（用参数或 Main 字段注入版本，取 `host::run_command` 探测结果缓存——测试用 mock 值 0.14.1 与 0.16.0 各跑一遍）。
- [ ] **Step 2: 确认失败**（`cargo test module_yaml_completions` 新用例）。
- [ ] **Step 3: 实现**：`nested_subkeys` 硬编码表改为 `schema_data::entries_at(&path)` 查询；枚举/Variant/Bool 分支按 Kind 分派；`nested_subkeys` 仅保留 schema 覆盖不到的少数本地特例（如 `$catalog` 提示）。
- [ ] **Step 4: 全量测试通过**（旧补全测试若断言硬编码子键列表，按新行为更新并在提交说明列出）。
- [ ] **Step 5: 提交**「补全下钻接入 schema_data（Object/Enum/Variant/Bool + 版本切片）」。

### Task 6: hover-provider（P1）

**Files:**
- Create: `src/hover_provider.rs`（或并入 lib.rs，二选一由实现者按 lib.rs 现有 provider 组织方式定，plan 默认单文件）
- Modify: `src/lib.rs`（`register_plugin!` 加 `hover`）、`plugin.toml`（capabilities 加 hover，如 SDK 要求声明）
- Test: `src/hover_provider.rs` `mod tests`

**Interfaces:**
- Consumes: SDK `hover::HoverProvider { fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> }`、`Hover::new(markdown).range(range)`（`hover.rs:6-24` 实证）；Task 4 `schema_data::find`；现有 `completion::key_at(text, at)`（改为 `pub(crate)`）。
- Produces: `impl HoverProvider for Main`——配置键上返回 `Hover { markdown: "### `键名`\n\n<KDoc Markdown>\n\n*since 0.15+*（仅 New 键）" , range: 键名 Range }`。

- [ ] **Step 1: 写失败测试**：①`hover` 在 module.yaml 的 `dependencies` 键上返回 markdown 含键名与非空描述；②`hover_off_key_returns_none`：光标在值字符串中间/空行返回 None（Review Focus 4）；③Enum 键 hover 追加枚举值列表。
- [ ] **Step 2: 确认失败**。
- [ ] **Step 3: 实现**：复用 `completion::key_at` 定位键名与路径，`schema_data::find` 取 doc；range 用键名 span。
- [ ] **Step 4: `cargo test` hover 用例 + 全量**。
- [ ] **Step 5: 提交**「hover-provider：schema 键悬停渲染 KDoc Markdown」。

### Task 7: quick-fix 子集（P1）

**Files:**
- Create: `src/quickfix.rs`
- Modify: `src/lib.rs`（`register_plugin!` 加 `code_actions`）、`plugin.toml`
- Test: `src/quickfix.rs` `mod tests`

**Interfaces:**
- Consumes: SDK `code_actions` provider（签名以 `sdk/rust/openidea-plugin/src/` 中 trait 实际定义为准，实现者第一步先读该 trait 并在此文件顶部注释记录签名）；`diagnostics_check` 现有 `unknown-key` 诊断 code；`schema_data::top_keys/entries_at`（最近键候选）。
- Produces: 两个 quick-fix（官方 ANALYSIS.md C 节裁定可行的最小子集）：①`unknown-key → 最近 schema 键`（编辑距离 ≤2 时提供 rename suggestion，否则提示无建议）；②`missing-product → 插入 product: jvm/lib`。
- 开放裁定（实现者完成后在 PR/提交说明记录）：官方 ~40 个 quick-fix 的完整可行/不可行裁定表追加到 `_ref_official-plugin/ANALYSIS.md` 末尾。

- [ ] **Step 1: 读 SDK code_actions trait，写失败测试**：①非法顶层键 `productt` 触发 quick-fix 候选 `product`；②合法文件无 code-action；③`missing-product` 场景给出插入修复且编辑范围正确。
- [ ] **Step 2: 确认失败**。
- [ ] **Step 3: 实现** `src/quickfix.rs`。
- [ ] **Step 4: `cargo test` + 全量 + dogfood 冒烟**（`scripts/sync-install.ps1` 同步后核对进程 StartTime 晚于 wasm 构建时间，在 OpenIDEA 里人工触发一次 unknown-key quick-fix）。
- [ ] **Step 5: 提交**「quick-fix：unknown-key 最近键 + missing-product 插入」。

---

## Self-Review 记录

- 覆盖检查：spec P0 三项=Task 1/2/3；P1 四项=Task 4/5/6/7。无缺口。
- 类型一致：`Entry/Kind/Since/entries_at` 在 Task 4 定义、Task 5/6/7 消费，名称一致。
- 留给实现者的：hover 代码位置、code_actions trait 签名确认、quick-fix 裁定表——均已在任务内写明核实动作。
