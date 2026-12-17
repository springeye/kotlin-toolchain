# Report W4I — 官方 intentions 文本变换子集对齐

任务：brief-w4i.md（官方 10 项 intentionAction 的文本变换能力对齐）。
边界：仅改 src/quickfix.rs（唯一例外：src/lib.rs 测试 `code_actions_wiring_via_mock_host` 的断言更新，见下）。真源：`.superpowers/sdd/2026-12-17-p9-audit/ground-truth-editor.md` §1.4。

## 逐项落地状态（官方名 → 状态）

| 官方 intentionAction | 状态 | 说明 |
| --- | --- | --- |
| AmperExpandShorthandPropertyIntention | ✅ 已实现 | `product: <scalar>` → `product:\n  type: <scalar>`；expand_product_actions |
| AmperCollapseToShorthandPropertyIntention | ✅ 已实现 | 单键 `type` 块收缩为标量；含其他子键（如 platforms）时拒绝；collapse_product_actions |
| AmperConvertCatalogDependencyIntention | ✅ 已实现（反向） | `$catalog.x`/`$libs.x` → 可完整解析的 Maven 坐标（yaml `catalog.yaml` + toml `libs.versions.toml` 内联与 `[libraries.name]` 节形态；version 缺失不收录不猜测）；catalog_gav_entries / catalog_to_gav_actions |
| AmperCreateCatalogIntention | ✅ 已实现 | 无既有目录命中的 GAV → 双文件编辑（`catalog.yaml` 追加条目 + module.yaml 列表项替换）；已有 `catalog:` 节则节内追加；catalog_gav_entries 查无命中且工程已用 catalog.yaml 才给 |
| AmperInlineTemplateIntention | ✅ 已实现（保守） | `apply` 项模板全文追加到文件末尾 + apply 行删除；仅当模板顶层键与文档顶层键无冲突时提供；inline_template_actions |
| AmperCreateSourceFolderIntention | ❌ 未实现 | 需在磁盘创建目录，超出文本编辑（code_actions 返回 TextEdit）协议 |
| AmperMoveToTemplateIntention | ❌ 未实现 | 需新建文件 + 原文件多处重写，新文件路径/内容由用户意图决定，无安全默认变换 |
| AmperInlineTemplateElementIntention | ❌ 未实现 | 需单元素级 YAML 语义合并（map 深合并 + 列表去重语义），保守跳过（InlineTemplate 已覆盖整文件形态） |
| AmperSetMainMethodAsEntrypointIntention | ❌ 未实现 | 触发上下文在 .kt 文件，quickfix 当前仅服务 module.yaml |
| AmperSetConfigurableClassAsSettingsIntention | ❌ 未实现 | 同上，触发上下文在 .kt 文件 |

SDK 协议注意：quickfix 的 CodeAction 直接携带编辑（非「仅诊断伴随 fix」），故 intention 类动作可经 code_actions 通道给出（已与 SDK 注释一致）。

## 修复与测试

- 新增测试 11 个（quickfix.rs tests）：expand/collapse（含多子键拒绝）、catalog→GAV（catalog.yaml、libs.versions.toml 内联、无 version 不猜）、CreateCatalog（含已命中跳过）、InlineTemplate（无冲突/键冲突/模板缺失）；`valid_module_yaml_has_no_actions` 更名 `_on_non_intention_line`（product 标量行现在合法产 Expand 动作）。
- lib.rs 测试断言更新：`code_actions_wiring_via_mock_host` 原断言「合法文件无动作」因 Expand 动作引入而过时，改为断言 Expand 动作存在且编辑范围正确（行为变化即测试期望更新，lib.rs 生产代码未动）。
- 过程 bug 修复：toml_quoted_value 多键扫描时键名带前导逗号（`", version"` ≠ `"version"`）导致内联形态 version 永远解析失败——`trim_start_matches(',')` 修正。
- 验证：`cargo test` 240/240 全绿；`cargo clippy --all-targets` 0 警告（match→`?` 修复）。

## 剩余风险 / 未验证

- InlineTemplate 的冲突判定只比顶层键，子键级冲突（如模板改嵌套 dict 值）未覆盖——保守方向安全（少给动作，不产错编辑）。
- ConvertCatalogDependency / CreateCatalog 的官方可用上下文细节（如官方是否在注释行/多列表下给出）未逐条对照反编译实现，仅按 ground-truth 描述与 CLI 语义对齐。
