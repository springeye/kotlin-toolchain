# 计划四：P6 收尾打磨（parked minors + clippy 基线）

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 收掉计划三终审 parked 的 5 项 minors 中可修的 2 项（kt-init stderr 语义、search 锚点缓存），补装 clippy 并建立 -D warnings 基线；不可修项（SDK mock 限制、schema 无行信息）记录裁定归档。

**Architecture:** 三个小任务 + 终审，全部在既有 crate 内；T1 是环境任务（clippy 组件安装 + 全绿基线），T2/T3 是行为微调，均不新增功能面。

**Tech Stack:** Rust→wasm（openidea-plugin SDK rev 07f28f1）、cargo test/clippy、wasm32-wasip2。

**Spec:** 计划三终审报告 `.superpowers/sdd/2026-12-16-full-parity-p5-cleanup/task-6-final-review.md`（parked minors 三态清单）。

## Global Constraints

- 生产代码读写项目内文件一律走 host::project_of + Project::read_file；std::fs 只允许 #[cfg(test)]。
- 每任务 TDD（RED→GREEN）；逐文件 add；提交说明（英文）UTF-8 文件 + git commit -F。
- commit 前全量 cargo test 绿；只增不减。
- Brief 门禁：先写 task-N-brief.md 再派发。
- 基线：master 34e2299（230 测全绿）。

## Review Focus

1. **stderr 语义翻转后的回归**——status!=0 必失败不变；status==0 且 stderr 有 warning 时不得把成功执行判失败，警告文案要可见（进 Error 文案或日志，钉测试锁定）。
2. **缓存的失效正确性**——文档变更后锚点缓存不得命中陈旧行号；缓存键含文件内容或依赖既有 cache 层失效机制（实现者查证后选定并记录）。
3. **clippy 新增 lint 引起的既有代码告警**——只修机械等价改写，不改行为；确需 `#[allow]` 的逐个注明理由。
4. **MockHost 拒授/无 server 不可分**——SDK mock 层限制，插件侧不可修：裁定为记录归档，不写代码。
5. **yaml 键 line 0**——schema 键表无行信息，不可修：裁定归档。

---

### Task 1: clippy 组件补装 + -D warnings 基线

**Files:**
- Modify: 既有 src/*.rs 仅机械 clippy 修复（若有告警）
- Create: 无

**Interfaces:**
- Consumes: rustup（本机缺 clippy 组件）。
- Produces: `cargo clippy --all-targets -- -D warnings` 全绿基线；安装命令记录进报告。

- [ ] **Step 1:** `rustup component add clippy`（需代理时按全局记忆设 HTTP(S)_PROXY=http://127.0.0.1:7897）。
- [ ] **Step 2:** 跑 `cargo clippy --all-targets -- -D warnings`，收集告警清单进报告。
- [ ] **Step 3:** 机械修复告警（不改行为；确需 allow 的注明理由）。
- [ ] **Step 4:** 全量 cargo test 绿 + clippy -D warnings 绿。
- [ ] **Step 5:** Commit（若零告警则记录「零告警」不提交，状态 DONE_NO_DIFF）。

### Task 2: kt-init stderr 语义微调

**Files:**
- Modify: `src/lib.rs`（kt-init arm 的失败判定）或 `src/cli.rs`（若判定逻辑在 helper）
- Test: src/lib.rs 测试模块

**Interfaces:**
- Consumes: 既有 `kt_init_*` 三钉测试（lib.rs:1579-1631 区域）。
- Produces: 判定改为「status!=0 必失败；status==0 且 stderr 非空 → 成功但 stderr 原文以警告前缀出现在返回文案/日志」；既有 stderr 透传钉测试适配（仍断言 warning 可见）。

- [ ] **Step 1:** RED：`kt_init_zero_status_stderr_is_warning_not_failure`——mock status=0 且 stderr 有内容 → 命令成功且文案含警告原文。
- [ ] **Step 2:** 实现 + 适配既有 `kt_init_surfaces_cli_failure`（非零路径不变）。
- [ ] **Step 3:** 全量绿 + wasm 构建。
- [ ] **Step 4:** Commit：「kt-init stderr 警告语义：非零必败，零码警告不判败」。

### Task 3: search 锚点缓存

**Files:**
- Modify: `src/search.rs`（catalog_anchor 每键一次 search_text 放大）或 `src/cache.rs`（若失效机制在 cache 层）
- Test: 对应测试模块

**Interfaces:**
- Consumes: `cache::catalog_keys` 的既有失效机制（实现者第一步查证：缓存键构成与失效时机）。
- Produces: 键→锚点缓存（同一文档会话内重复 search 不重复 search_text）；查证结论写进报告。

- [ ] **Step 1:** 查证 cache 层失效机制，裁定缓存挂点（复用 cache 层 vs search 内 per-doc memo），记录进报告。
- [ ] **Step 2:** RED：`search_anchor_cache_no_stale_after_doc_change`——文档变更后同键锚点反映新位置。
- [ ] **Step 3:** 实现 + 全量绿。
- [ ] **Step 4:** Commit：「search 锚点缓存：复用 <挂点> 失效机制」。

### Task 4: 裁定归档 + 终审

**Files:**
- Create: `.superpowers/sdd/2026-12-16-p6-polish/task-4-final-review.md`

**Interfaces:**
- Consumes: T1–T3 报告。
- Produces: 终审报告（含两项不可修裁定归档：MockHost 拒授不可分、yaml line 0；dogfood 清单增量）。

- [ ] **Step 1:** 全量核验（test/clippy -D warnings/wasm）。
- [ ] **Step 2:** 只增不减 diff 核（基线 34e2299..HEAD）。
- [ ] **Step 3:** 不可修项裁定归档 + dogfood 增量（stderr 警告真机形态、缓存失效真机核对）。
- [ ] **Step 4:** 输出报告 + 结论。

## Progress

- [ ] T1 clippy 基线
- [ ] T2 stderr 语义
- [ ] T3 锚点缓存
- [ ] T4 裁定归档 + 终审

## Self-Review 记录

- Parked 5 项映射：T2(stderr)/T3(缓存)/T1(clippy)/T4 裁定归档(MockHost+line 0)。✅
- T2/T3 均含失效/回归侧钉测试。✅
- 类型一致：T2 适配既有钉测试名明确；T3 缓存挂点留查证后裁定但 Step 1 固化动作。✅
