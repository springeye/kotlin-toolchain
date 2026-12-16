# 计划四（P6 打磨）终审报告 — Task 5

日期：2026-12-16 · 审定 HEAD：`7c332cc`（计划四 BASE：`dfb84af`；计划三终点基线 230 测）

## 一、三验证实测

| 验证 | 命令 | 实测摘要 |
| --- | --- | --- |
| 全量测试 | `cargo test` | **234 passed; 0 failed**（0.29s）；doc-tests 1 ignored。230→234：T2 +1（`kt_init_zero_status_stderr_is_warning_not_failure`）、T3 +1（`search_anchor_cache_no_stale_after_doc_change`）、T4 +2（testing.rs helper 自测），漂移核清 |
| wasm 构建 | `cargo build --target wasm32-wasip2 --release` | exit 0，`Finished release profile [optimized]` |
| clippy | `cargo clippy --all-targets -- -D warnings` | exit 0，`Finished dev profile`，零警告 |

## 二、只增不减核（BASE dfb84af → HEAD 7c332cc 全 diff 类核）

diff 范围：5 文件，+340/−35。

- `src/cache.rs`（+193，纯新增）：T3 锚点缓存——`ANCHOR_KEY_PREFIX`、`AnchorEntry`、`compute_anchors`、`catalog_anchor(root, keys, read, search)`；`invalidate` 追加删除锚点键（增强，非行为回退）。
- `src/lib.rs`（+100/−35）：T2 `kt_init_command` 判定语义改为 spec 要求（非零必败、零码+stderr=成功带警告前缀）+1 新测；T4 测试代码 12 处硬编码 → `mock_project`/`project_yaml`/常量替换（删行均为等价改写，产物字符串逐字一致，有 helper 单测钉住）；T3 `SearchSources::catalog_keys` 走锚点缓存、缓存未覆盖键回退实时 `catalog_key_refs`（回退路径保留原逻辑）。**无功能性删除。**
- `src/testing.rs`（+76，新文件，`#[cfg(test)]`）：T4 helper + 2 自测。
- `src/quickfix.rs`（+1/−1）、`src/views_tree.rs`（+2/−2）：纯测试硬编码迁移，等价替换。

结论：全 diff 均为新增或等价改写，未发现夹带功能性删除或行为回退。T1（5dde2a9..dfb84af，169+/169− 机械修复）已经两轮全 hunk 审查通过，本轮引用裁定不重做。

## 三、四任务闭环表

| 任务 | 提交区间 | 审查裁定 | 闭环 |
| --- | --- | --- | --- |
| T1 机械修复（controller 续作） | 5dde2a9..dfb84af | review clean（中断续作经全 hunk 审查通过） | ✅ |
| T2 kt-init stderr 语义 | dfb84af..cd1acc7 | review clean | ✅ |
| T3 search 锚点缓存 | cd1acc7..cf61466 | review clean | ✅ |
| T4 mock 工程辅助 API | cf61466..7c332cc | review clean | ✅ |

## 四、遗留登记

**T4 低级（不阻断）**
1. `src/lib.rs` mock_toolchain_project read 闭包残留一处硬编码 `modules` 串（未迁 helper）。
2. 盘点表 ±1 行记账出入（17 处盘点 vs 实际迁移行数口径差 1）。

**T3 已知局限（与键表缓存同款、已接受）**
3. `SEARCH_LIMIT` 截断仅精度退化（截断时锚点回退实时反查）。
4. 零匹配文件离线新增引用：compute 时未命中的新文件不在来源指纹集，需待 invalidate 事件后才被发现。

**Dogfood 真机项**
5. kt-init 向导真机端到端验证（mock 层已全覆盖，真机走 `scripts/sync-install.ps1` 安装后验，注意进程 StartTime 晚于 wasm 构建时间）。

## 五、裁定

**计划四完成。** 三验证实测全绿、只增不减核通过、四任务全部闭环；遗留 5 条均为低级备忘或已登记的已知局限与真机项，不构成修复轮触发条件。
