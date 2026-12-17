# report-w2d — P10 官方行为对齐（quickfix / hover / rename / kotlinnav）

2026-12-17 · 执行 brief：`.superpowers/sdd/2026-12-17-p10-align/brief-w2d.md`
文件边界：仅改 `src/quickfix.rs`、`src/hover.rs`、`src/rename.rs`、`src/kotlinnav.rs`（未动 lib.rs / plugin.toml）。未 commit。

## 验证结果

- `cargo test --lib`：**215 passed / 1 failed**。唯一失败 `tests::completion_wiring_excludes_already_written_keys`（lib.rs:1846 "unwritten keys stay"）——git stash 验证**不带本次改动同样失败，属预存失败**（疑似 CLI 版本探测在当前环境判旧导致 `plugins` 被过滤，或他人未提交改动引入；工作区存在他人改动 lib.rs / cli.rs / plugin.toml / 未跟踪 src/diag_forward.rs，按边界未触碰）。
- `cargo clippy --all-targets`：本四文件 **0 warning**（D6-3 未接线纯函数按现状加 `#[allow(dead_code)]` 并注明原因；`v`→`_v`、`iter().any`→`contains` 已顺手修）。

## quickfix.rs（brief ④⑤）

- `product_type_actions(path, text, selection)`：`invalid_product_type_values` 收选区内两种形态（顶层 `product: <非法值>` / product 块内 `type: <非法值>`）值 span；合法值全集 `schema_keys::product_types()`；每合法值产 CodeAction `Change product type to '<v>'`（preferred:false，edit 仅替换值段）。
- `bad_dependency_catalog_actions(doc_path, doc_text, selection)`：`is_bad_dependency_item` 与 diagnostics_check::dependencie_problem 同语义（非 `$catalog./$libs./module:` 且非 maven 坐标）；候选仅取 item `@` 前段且 norm 后全等命中词表；产 `Use catalog key '$catalog.<key>'` 整项替换。
- 二者均已挂入 `code_actions_for`。新增测试 4 个。

## hover.rs（brief D6-2）

- `hover_at` = key 级（原逻辑）→ 失败落新 `value_hover_at`。`value_token_at`（冒号后 trimmed 标量，值含 `:`/空拒）、`line_key`、枚举 entry 解析（refs 空 && key=="product" → product.type，否则 find(refs,key)；非 Enum kind → None）。
- `value_hover_markdown`：`### \`<value>\`` + "Value of `<key>`"（非法值标 **(invalid)**）+ Allowed values 列表（当前值 bold）。
- 新增/改动测试 4 个。

## kotlinnav.rs（brief D6-3，纯函数先行）

- `CAT_PREFIX`、`is_ref_key_char`（含 `.`）、`catalog_key_at(text, at) -> Option<(String, Range)>`（复用 catalogrefs::ref_key_at，前缀内也命中）、`line_is_comment(line, col)`、`catalog_key_occurrences(text, key)`（严格全等过滤 ktor.client 类前缀键 + 注释剔除）、`enum_member_usages(text, enum_key, member) -> Vec<Range>`、`references_at(doc_path, text, at, enum_key, cross_file: &[Location]) -> Vec<Location>`（catalog 引用 → 文内+跨文件+光标去重；enum 值 → 同值使用集；否则空）。
- 新增测试 6 个；保留守卫测试 `lsp_references_wrapper_deleted_no_callers`（源码禁含 `references_at_lsp`）。
- **SDK 事实（rev 07f28f1）**：无 ReferencesProvider trait；`register_plugin!` 无 references 臂；`plugin.toml` contributes 无 references 类目可声明。纯函数已全量落位并测试覆盖。

## rename.rs（vetoer/官方对齐）

- `is_key_char` 加入 `.`（与 catalogrefs::is_key_char 对齐）：含点键 `ktor.client` 不再截断为 `ktor`；新名校验同口径。官方 AmperMapKeyRenameProcessor 按 key 整体处理，此改对齐。新增测试 `dotted_key_segment_is_treated_as_whole`。

## 需 lib.rs 接线清单（本 wave 未做，禁动 lib.rs）

1. **references**：SDK 无 ReferencesProvider——需先扩 SDK（trait + register_plugin! 臂 + plugin.toml contributes），lib.rs 侧实现：光标 `catalog_key_at` 命中 → `references_at(path, text, at, "type", &catalogrefs::catalog_key_refs(...))` 注册为 search/references 命令（含 `open_location` 跳转复用现有 OpenLocationCommand 模式）。
2. **hover $catalog 展开值**：lib.rs hover 臂目前只传 `text`，无 doc path/宿主 read——需传 doc 上下文后接 catalogrefs 展开结果做值级 hover。
3. **rename 逐键校验**：SDK 无 per-keystroke validator hook（官方支持实时非法提示），如需对齐需 SDK 扩展；当前仅 prepare/rename 一次性校验。
4. 既有预存失败 `completion_wiring_excludes_already_written_keys` 需另案排查（非本 wave 引入）。
