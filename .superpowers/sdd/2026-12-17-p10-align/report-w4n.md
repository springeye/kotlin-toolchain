# P10-W4N 报告：嵌套 unknown-key + 过滤链残余（D4-6 / D3-1 residual）

## D4-6 嵌套 unknown-key — 已实现

- `schema_data.rs`：新增根参数化查找 `resolves_in` / `known_in` / `branch_in`（project.yaml 与 module.yaml 根不同，`entries_at` 只走 module 根）。生成文件按既定约定手工追加纯查找函数，未改任何键表数据。
- `diagnostics_check.rs`：新增 `nested_unknown_keys(text, file)`，沿 YAML 缩进路径逐级在 schema 模型上解引用，对解析到的节点报未知键（line 级 Warning，code `unknown-key`；`official_id("unknown-key")` 映射 `UnknownProperty`，D4-6 官方语义）。检查范围：
  - `settings.*` 全部二级及更深键（jvm/jdk/test、kotlin/ksp/…、android、compose…）；
  - `product.*`（type/platforms）二级键；
  - `dependencies`/`repositories`/`compilerPlugins`/`processors` 等映射形态列表项键（`- exported: true` 形态）。
- 刻意跳过：顶层键（主循环已查）、`plugins`/`mavenPlugins` 下的用户自控 id 层（官方 UnknownPropertyInUserControlledType 语义不标插件 id）、非纯标识符键（`$catalog.`、`module:`、GAV/shorthand、流式/带引号）。
- 路径归一化复用 completion 的 `normalize_schema_path`（`@修饰`/`test-` 前缀）。
- 连带修复：`- exported: true` 映射形态依赖项此前被 bad-dependency 误报为非法坐标（`is_mapping_form_item` 放行；官方无语法白名单，D4-7 方向一致）；嵌套检查承担其键校验。
- 新增 10 测：settings 二级/深层未知键、product 二级、依赖映射项、标量形态不误报、插件 id 层不标、repositories 项键、修饰变体归一、`a::b` 不双报。原 `deprecated_lib_alias` 测试的 `description: x` 填充行（product 下非法键）按新语义移除。

## D3-1 残余：isUserSettable / getContextModifiers — 无数据支撑，留 TODO

- schema_data 中 plugins/mavenPlugins 为 `Kind::Str, child: None`，无 `{id: {enabled}}` 映射形态子节点；无 user-settable / context-modifier 元数据导出。按红线不猜测语义，已在 `completion.rs` `schema_subkeys` 上方留 TODO 注释，待 `scripts/extract_schema_data.py` 导出这些标志后再实现。

## 验证

- 过滤子集全绿（lead 指定口径）：diagnostics_check 37、schema_data 7、completion 26，0 失败。
- clippy `-D warnings`：我的三文件 0 告警（全量输出存 `clippy-w4n.txt`）；仅剩 1 个错误在 `quickfix.rs:696`（w4i 在途代码，超出本 brief 文件边界，未动）。
- 全量 cargo test 未由本工位执行（w4i 在途期间 lib 编译被 quickfix.rs:938 挡过，lead 指示由其收敛后统一全量验证）。

## 边界遵守

- 未 commit、未派子代理；仅改 diagnostics_check.rs / schema_data.rs / completion.rs + 本目录报告与验证辅助文件。
