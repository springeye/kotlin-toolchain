# P10-R1 结果：U1–U6 删除清单与边界勘定（只读调研，未改 src/）

## 全局事实
- lib.rs 注册臂（src/lib.rs:594-599）：`register_plugin!(Main, providers, diagnostics, execution_configurations, test_results, views, semantic_tokens, indexing, hover, inlay_hints, rename, search)`。
- 删除完成后剩余臂：`providers, diagnostics, execution_configurations, hover, inlay_hints, rename`。`views / semantic_tokens / indexing / test_results / search` 五臂整段删。
- 保留面（catalog 补全/搜索、rename、hover、inlays、goto）不引用 indexer/search.rs/testparse/testing：cache.rs 与 catalogrefs.rs 只用 `host search_text`（`Project::search_text`），不用 DocumentIndexer；runconfigs.rs 零依赖 testparse/testing（grep 证实）。

## U1 views_tree.rs（kotlin-structure 工具窗）— 整文件删
- 删 src/views_tree.rs（302 行，含 `impl Views for Main`，render/handle 同时路由 kotlin-structure 与 kotlin-show 两个视图）。
- 关键耦合：`impl Views` 是 kotlin-show（U2）的宿主渲染入口（views_tree.rs:134-135、155-163）。**两个视图都删，`views` 臂才可整段从 register_plugin 摘除**；若 U1/U2 分批删，先删的那个批次的 render 路由需在幸存的 impl 里摘分支。
- plugin.toml：删 `[[contributes.views]] id="kotlin-structure"`（54-57）。
- 连带：`refresh_file_icons`/`refresh_test_badges`/`set_file_icon`/`set_file_decoration` 只在此文件使用；fileIcons 贡献见 U4。
- 测试：本文件 6 个（views_tree.rs:205,213,226,248,254,290），随文件删除。

## U2 showcmd.rs + kotlin-show 视图 — 整文件删
- 删 src/showcmd.rs（含 11 个测试，行 288–415）。
- lib.rs 摘除：
  - `Main.show_tab` 字段（lib.rs:89-90）；
  - `run_command` 分发臂 `"kt-show-modules" | "kt-show-tasks" | "kt-show-deps"`（lib.rs:778-780）与 `show_view_command`（lib.rs:804-811）；
  - register_plugin `views` 臂（前提：U1 同批或已完成）。
- plugin.toml：删 `[[contributes.views]] id="kotlin-show"`（141-143）+ 三个命令 `kt-show-modules/kt-show-tasks/kt-show-deps`（145-158）。
- lib.rs 测试删 4 个：`plugin_toml_and_run_command_agree_on_show_commands`（1857）、`show_commands_reveal_and_refresh_the_view`（1876）、`show_view_renders_cli_tree_via_mock_process`（1889）、`show_view_error_node_when_cli_fails`（1915）。

## U3 kotlinnav check_kotlin 自研语法诊断 — 摘分支，不删文件
- kotlinnav.rs 删 `check_kotlin`（:223-297）及内部测试 4 个（kotlinnav.rs:379,388,393,400 附近 4 个 #[test] 引用 check_kotlin；:410-412 那个 `assert!(check_kotlin(SAMPLE).is_empty())` 若属其他测试则只摘该断言行）。保留：`index`（U4 另删）、`declarations`、`word_at`、`definition_at`、`definition_at_lsp`、`hover_at_lsp`（goto/hover 保留面）。
- lib.rs：diagnostics provider 摘 kotlin 分支（lib.rs:499-502 `if doc.language == "kotlin" { return kotlinnav::check_kotlin(...) }`），yaml 分支不动。
- plugin.toml：kotlin providers 块（50-52）改 kinds 为仅 `["definition"]`（原 `["definition","diagnostics"]`）。
- lib.rs 测试删：`kotlin_diagnostics_provider_reports_light_issues`（1504-1519）。

## U4 tokens.rs 语义高亮 + indexer + search category + fileIcons + status item — 分面删
1. 语义高亮：删 src/tokens.rs（9 个测试）；lib.rs 删 `impl SemanticTokens`（659-666）、import（lib.rs:81）、register_plugin `semantic_tokens` 臂；plugin.toml 删 semantic-tokens providers 块（41-43）。
2. indexer：lib.rs 删 `impl DocumentIndexer`（608-615）、`is_kotlin_file`（604-606）、import（lib.rs:77）、register_plugin `indexing` 臂；plugin.toml 删 `[[contributes.documentIndexers]]`（47-48）。kotlinnav.rs 删 `index`（:146-174）。kotlinnav 内部测试中覆盖 index/declarations 边的用例（:310,321,329,344 等）按是否纯测 index 摘除。**goto（definition_at/definition_at_lsp）保留**。
3. search category：删 src/search.rs（含其内部测试）；lib.rs 删 `SearchSources`/`impl SearchProvider`/`SharedRead`（395-484）、register_plugin `search` 臂；plugin.toml 删 `[[contributes.searchCategories]]`（60-62）。
   - 边界核实：rename 保留面只用 `catalogrefs::catalog_key_refs`（lib.rs:362）与 `PREFIX`，不依赖 search.rs。**死代码风险：cache.rs 的锚点缓存 `catalog_anchor`/`compute_anchors`（cache.rs:157-287）在 search 删除后仅剩 cache.rs 自身测试在用**——catalog 补全词表 `cache::catalog_keys` 仍需保留（lib.rs:286），但锚点段是否随 U4 一并摘除需裁定（cache.rs 内部测试 467-574 大量围绕锚点缓存）。
4. fileIcons：plugin.toml 删两个 `[[contributes.fileIcons]]`（65-71）。icons/project.svg、icons/module.svg 资源随删。
5. **status item（brief U4 列入但需裁定）**：status item 不在 plugin.toml（无 contributes 面），是纯代码 Task 8（lib.rs:672 STATUS_ID、700-718 refresh_project_status、activate/handle_events/sync 全链路）。删它会连带删 lib.rs 约 10 个测试（activate_wires…、handle_events…、sync_* 全组、status_tooltip_hints_kotlin_lsp）并掏空 sync 命令的存在意义。**建议 lead 确认 status item 是否真属 U4 删除面**；若删，`refresh_project_status`、`is_toolchain_project` 仍被 sync/kotlin-structure（已删）引用，sync 命令的去留需一起裁定。
- lib.rs 测试删（确定项）：`indexer_indexes_kt_documents`（1454）、`indexer_ignores_non_kt_files`（1471）、`search_provider_wires_three_real_sources`（2063）、`anchor_search_not_truncated_by_single_query_limit`（1730，search 专属）。

## U5 testing.rs + testparse.rs — 删，但 kt-test/run-kotlin 不受牵连（已核实）
- **runconfigs/test-kotlin 独立性确认**：`run-kotlin`/`test-kotlin` 命令走 `runconfigs::config_id_for_file` + `host::start_run`（lib.rs:623-655），与 testparse 无关；runconfigs.rs 内无 testparse/testing 引用。kt.app.run/kt.app.test 配置导出（`execution_configurations` + plugin.toml runConfigurations）原样保留。
- 删 src/testparse.rs（8 个测试）；lib.rs 删 `Main.parsers` 字段（87-88）、`impl TestResults`（582-592）、register_plugin `test_results` 臂、import `PluginTestEvent/TestResults`（74）。
- 删 src/testing.rs（cfg(test) mock 助手，2 个自测）。**牵连面（最大测试冲击）**：
  - lib.rs:882 `use crate::testing::{mock_project, project_yaml, APP_MODULE_YAML, LIB_MODULE_YAML}` → lib.rs 内 18 处调用（行 901,1262,1283,1323,1379,1525,1695,1718,1733,1775,1790,1803,1814,1828,1843,2066 及 mock_toolchain_project helper）。受影响测试约 **14 个**（activate/handle_events/sync ×4、anchor、execution_configurations、run/test-kotlin ×4、mock_toolchain_project_yaml 钉测试、search 接线、providers 空返回组）。
  - src/quickfix.rs:389 测试用 `crate::testing::project_yaml`。
  - 规避建议：将 4 个 helper（APP_MODULE_YAML/LIB_MODULE_YAML/project_yaml/mock_project）迁入 lib.rs `#[cfg(test)] mod tests` 内（或 tests/common 模块），quickfix.rs 改用本地 helper——否则删除 U5 会炸掉大量与 U5 无关的保留面测试。
- lib.rs 测试删（直接删）：`providers_return_empty` 中 `m.parse("kotlin test","x")` 断言行（1190）随 TestResults 摘除（该测试本身保留）。

## U6 schema_keys.rs:26-28 name 键 — 摘 3 行
- 删 schema_keys.rs:26-28 `if !keys.contains(&"name") { keys.push("name"); }`，同步改 :12-17 doc（"plus `name`" 表述）。
- 测试摘断言：schema_keys.rs:60 `assert!(keys.contains(&"name"), ...)`（all_top_keys_derives_from_schema_data 测试保留，仅删该断言）。
- 影响面：completion.rs:9 `use schema_keys::all_top_keys` 是唯一消费者；name 从补全词表消失属预期行为。

## plugin.toml 摘除面清单（汇总）
| 段 | 行 | 动作 |
|---|---|---|
| [[contributes.runConfigurations]] | 24-25 | **保留**（kt-test 红线） |
| providers kinds=[completion,definition,hover,code-actions,inlay-hints,rename] languages=yaml | 30-32 | 保留 |
| providers kinds=[diagnostics] languages=yaml | 35-37 | 保留 |
| semantic-tokens providers | 41-43 | 删 |
| [[contributes.documentIndexers]] | 47-48 | 删 |
| kotlin providers（definition+diagnostics） | 50-52 | 改 kinds=["definition"] |
| views kotlin-structure | 55-57 | 删 |
| searchCategories | 60-62 | 删 |
| fileIcons ×2 | 65-71 | 删 |
| commands show-problems/sync/run-kotlin/test-kotlin/open-location/kt-clean…kt-init | 74-137 | 保留（kt-clean 等为编辑器右键保留面） |
| views kotlin-show | 141-143 | 删 |
| commands kt-show-* ×3 | 145-158 | 删 |
| menus（editor/projectView context，run-kotlin/test-kotlin） | 161-178 | **保留**（kt-test 直通红线） |

## 边界风险点（给 lead 的裁定项）
1. **status item 是否真属 U4**：无 plugin.toml 面、与 sync 命令/activate/事件刷新强耦合，删它 ≈ 掏空 Task 8 整组功能与约 10 个测试。建议单独确认。
2. **testing.rs 删除的测试冲击**：14 个保留面测试依赖其 helper，必须同批迁移 helper，否则 cargo test 大面积红。
3. **cache.rs 锚点缓存死代码**：search 删除后 `catalog_anchor` 仅剩自测引用；摘或留需裁定（留则需 `#[allow(dead_code)]` 注记理由）。
4. **U1/U2 与 views 臂的批次顺序**：`impl Views` 同时承载两个视图，`views` 臂只能在两者都删后整段摘；分批执行时第一批要先摘幸存 impl 内的 render 分支。
5. register_plugin 宏参数：删 `views, semantic_tokens, indexing, test_results, search` 五词后为 `register_plugin!(Main, providers, diagnostics, execution_configurations, hover, inlay_hints, rename)`——宏是否要求 plugin.toml 与参数一一对应需编译验证（本调研未编译）。

## 受影响测试数（概要）
- 随文件整体删除：views_tree 6 + showcmd 11 + testparse 8 + testing 2 + tokens 9 + search.rs 内部测试（未逐条计数，随文件删）。
- lib.rs 内删除/摘改：约 12 个（show ×4、indexer ×2、kotlin 诊断 ×1、search ×2、TestResults 断言行 ×1、check_kotlin 相关 ×1、status item 组约 10 个待裁定）。
- 需迁移 helper 才能存活的保留面测试：lib.rs 约 14 个 + quickfix.rs 1 个。
- kotlinnav.rs：摘 check_kotlin 测试 4-5 个 + index 相关若干。
- 全量口径：直接删除约 36-40 个测试文件级用例，外加 lib.rs 内 15-25 个（status item 裁定后定数）。
