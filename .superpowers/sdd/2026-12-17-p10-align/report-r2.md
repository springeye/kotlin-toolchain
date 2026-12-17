# P10 Batch R · report-r2（p10-r2）

## 删除了什么
- 整文件：`src/views_tree.rs`、`src/showcmd.rs`、`src/tokens.rs`、`src/search.rs`、`src/testparse.rs`、`src/testing.rs`（git rm）、`icons/project.svg`、`icons/module.svg`（fileIcons 贡献随之摘除）。
- `src/lib.rs`：mod 声明五臂 + `Main` 两个状态字段（parsers/show_tab）→ 空单元结构体；`SearchSources`/`SearchProvider`、`TestResults`、`DocumentIndexer`（含 is_kotlin_file）、`SemanticTokens` 四个 impl 整段摘；register_plugin 只留 `providers, diagnostics, execution_configurations, hover, inlay_hints, rename`；U4：status item 全套（STATUS_ID/CONTEXT_KEY/is_toolchain_project/refresh_project_status/refresh_all_projects）+ sync_command + run_command 的 sync 臂 + plugin.toml sync 命令整段摘；views 臂（show_view_command + run_command kt-show-* 臂 + plugin.toml 两处 [[contributes.views]] + kt-show-* 三命令）整段摘。
- `src/kotlinnav.rs`：`index()`/`check_kotlin()`/KEY_PREFIX/MAX_EDGES/symbol_key 摘除；kotlinnav.rs:37 处 `ANCHOR_SEARCH_LIMIT`（catalogrefs.rs）随之摘除（外部调用点为 search.rs，已删）。goto/hover（definition_at[_lsp]/hover_at_lsp）保留。
- `src/cache.rs`：锚点缓存整段（ANCHOR_KEY_PREFIX/AnchorEntry/compute_anchors/candidate_files/catalog_anchor/AnchorMap/SearchFn）摘除，invalidate 回归单键删除——无外部调用点残留（唯一调用方 search.rs 已删）。
- 测试删除 19 个（indexer×2、kotlin 轻量诊断×6、status item×3、sync×4、show 视图×4、search/anchor×2）+ providers_return_empty 的 parse 断言 + kotlinnav 6 个 index/check_kotlin 测试 + cache.rs 2 个锚点测试。

## 迁移了什么
- mock helper（APP_MODULE_YAML/LIB_MODULE_YAML/project_yaml/mock_project）从 src/testing.rs 原样迁入 lib.rs `#[cfg(test)] mod tests` 内联（含 testing.rs 自测 project_yaml_lists_entries_one_per_line 一并保留）。
- quickfix.rs:389 唯一外部引用点改为内联字面量 `"modules:\n  - //app\n"`（等价于 project_yaml(&["//app"])），其余 territory 文件未动。
- U6 schema_keys.rs:26-28 name 键：**p10-b 已完成**（P10-B/D2-5，测试已断言不含 name），本臂未再触碰。

## 测试数量
- 前：244 passed / 0 failed（基线）。删面自身净减 27 个测试。
- 后：192 passed / 0 failed / 1 ignored，全绿。中途两次被并行线阻塞：① p10-d4 diagnostics_check.rs 两处 E0308（已由 p10-d4 自修）；② lib.rs:980 fixture "just-a-word" 按 d4 官方 shorthand 语义不再非法 → 改 "a::b"（最小行改动，lib.rs 本就是我的领域）。

## 验证
- `cargo fmt --check` 干净（rustfmt 组件原本缺失，已 `rustup component add rustfmt` 后执行；fmt 顺带规范化了全仓库缩进，git status 里 console_view/hover/model 等纯格式化改动属此）。
- `cargo test`：192/0 全绿（终验时点）。
- `cargo clippy --all-targets -D warnings`：**本臂触及的全部文件 0 warning**；剩余 6 条 warning 全部位于 `src/completion.rs`（76 折叠 if、123 contains、1250-1271 clone×4）——p10-b 领地在飞改动，未代改。

## 遗留
- completion.rs 的 6 条 clippy warning 归 p10-b 收尾（其文件持续在改，行号随时漂移）。
- 未 commit（遵令）。
