# P10-B 补全对齐 report（completion.rs / schema_data.rs / schema_keys.rs / docs）

销号清单（对应 drift-list.md）：

- **D2-1 mavenPlugins 合法键**：schema_data.rs N_Project 补 mavenPlugins Def（Str，since New，doc "Maven plugin mojos of the project"）。unknown-key 诊断不再误报。schema_data_tests::project_definition_includes_maven_plugins 锁定。
- **D2-2 layout: amper 弃用**：completion.rs DEPRECATED_ENUM_VALUES 增 ("layout","amper","deprecated: use `default` or `maven-like`")；值补全经 normalize_schema_path + deprecated_last（弃用值排列表末位），判定权属 CLI（值仍合法、诊断不报错）。
- **D2-3 product.type: lib 弃用**：同上 ("type","lib","deprecated: use `kmp/lib`")。
- **D2-5 / U6 name 隐式键删除**：schema_keys.rs all_top_keys() 移除人为补入的 name；测试改为 assert 不含。
- **D3-1 补全过滤链**：新入口 `module_yaml_completions_with_context(line_prefix, at_line_start, parent_path, cli, doc_text, module_platforms)`（lib.rs 侧由 P10 并行成员接线）；`written_keys_under` 收集光标前已写键并归一变体（排除已写键）；`subkey_allowed_by_platform` 按 product.platforms 过滤 settings 二级平台专属键（platforms 未知则不过滤，不自创规则）。
- **D3-2 mavenPlugins 两层补全排除**：顶层补全 filter 排除 mavenPlugins（0.14.1 的 New 补全循环同样跳过；0.15+ 层本就由 Kind::Str 不出子键）；测试 completion.rs::maven_plugins_hidden_from_completion_but_legal / new_keys_filtered 锁定。
- **D3-3 修饰/test- 变体解析**：`normalize_schema_path` 剥离段尾 `@<platform>`、首段 `test-`/`test_` 前缀解析到基键；value/path/补全入口统一走归一。
- **D3-4 detail 文档**：schema_subkeys 用 entry.doc 填充补全 detail（Since::New 保留 "0.15+" 标记优先）。

验证：`cargo test` 全量 192 passed / 0 failed（本线完成后运行；crate 另含并行成员的 U 系删除与 lib.rs 接线改动）。期间修复自查两处：written_keys_under 归一化改为逐键（test- 变体不在首位置时也生效）、top_level_indent 计数断言去掉对 mavenPlugins 的重复扣减。

未验证：wasm 构建与 dogfood（不属本线改动范围）。

遗留：无（本线 9 项全部销号）。
