# P10 drift-list 销号表（2026-12-17）

基线 d3955ad → HEAD（见 git log P10-* 提交）。216 测全绿，clippy -D warnings 干净，wasm 已构建并同步安装（MD5 核对一致，无旧实例）。

## 已销号

| 条目 | 级别 | 状态 | 落点 |
|------|------|------|------|
| D1-1 publish 缺失 | Major | ✅ 770e390 | kt-publish，repository-id 透传，凭据走环境变量 |
| D1-2 命令零透传 | Minor | ✅ 770e390 | cli.rs parse_options 选项表，clean --old --dry-run |
| D1-3 kt-init 不透传 | Minor | ✅ 770e390 | 非模板 arg 透传 + 新增 kt-new |
| D2-1 project.yaml 缺 mavenPlugins | Critical | ✅ 737471a | schema_data.rs N_Project |
| D2-2 layout amper | Major | ✅ 737471a | 弃用提示+末位 |
| D2-3 type lib 无标记 | Minor | ✅ 737471a | 弃用提示+末位 |
| D2-4 plugins/mavenPlugins 类型不准 | Minor | ✅ 737471a | schema_data.rs |
| D2-5/U6 name 自创键 | Minor | ✅ 737471a | 删除 |
| D3-1 无过滤链 | Major | ✅ 737471a+770e390 | platforms 过滤+排除已写键；context 接线（product.platforms 三形态提取） |
| D3-2 mavenPlugins 补全方向反 | Major | ✅ 737471a | 两层排除，锁错测试改写 |
| D3-3 无修饰变体 | Minor | ✅ 737471a | normalize_schema_path @修饰/test- 前缀 |
| D3-4 无内嵌文档 | Minor | ✅ 737471a | detail 填 schema doc |
| D4-1 56 项语义诊断缺 | Critical | ✅ 6d56518+HEAD | diag_forward 模块 + show_problems 接线（0.15 盒式优先，0.14 回退，全局汇总行不发布） |
| D4-2 severity 两档 | Major | ✅ a4b6a08 | Severity3 三档，WeakWarning→Info |
| D4-3 整行定位 | Major | ✅ a4b6a08 | value 列收窄；CLI 转发带行列（0-based 转换） |
| D4-4 缺失必填/空值 | Major | ✅ a4b6a08 | blank-value 检查 |
| D4-5 kmp/lib 缺 platforms | Major | ✅ a4b6a08 | Warning（映射+标量） |
| D4-6 unknown-key 平面 | Minor | 部分 | 顶层已查；嵌套层（settings.*）未做，属后续演进 |
| D4-7 bad-dependency 误报 | Minor | ✅ a4b6a08 | shorthand 1-2 段放行 |
| D5-1 run 选项不透传 | Minor | 边界外 | PluginRunConfiguration 无 env/inputs 钩子（SDK 能力边界，report-w2c.md） |
| D6-1 quickfix 面差距 | Major | ✅ 52ae53d | invalid-product-type 改写+catalog 匹配（intention 类未全量，按需增补） |
| D6-2 hover 窄 | Minor | ✅ 52ae53d | 值级文档（$catalog 宿主 read 接线留待 SDK 侧） |
| D6-3 导航/rename | Minor | ✅ 52ae53d | references 纯函数落地；ReferencesProvider 注册臂需 SDK 扩展（平台边界） |
| D6-4 inlay 差距 | Minor | ✅ 保持现状 | 按用户反馈增补 |
| D7-1 showcmd 0.15 回归 | Minor | N/A | U2 移除（showcmd.rs 已删），条目失效 |
| D7-2 缓存语义 | Minor | 记录差异 | 官方 sync 模型不同源，能力边界内 |

## U 系移除（935dd8f + f686090）

U1 views_tree / U2 showcmd / U3 check_kotlin / U4 语义高亮+indexer+search+icons+status item+sync / U5 testing+testparse / U6 name 键 —— 全部移除；kt-test/run-kotlin 走 runconfigs+start_run 零牵连；mock helper 迁 lib.rs tests。

## 剩余（下轮候选）

1. D4-6 嵌套层 unknown-key（settings.* 二级键）
2. D6-1 intention 类 quickfix 逐个增补（MoveToTemplate/ExpandShorthand 等）
3. SDK 边界三项：ReferencesProvider 注册臂、rename 逐键 hook、PluginRunConfiguration env/inputs（需上游 openidea-plugin 扩展）
4. 真机 dogfood 冒烟：官方 263.9005.22 插件对照验证（补全过滤/诊断三档/quickfix/publish）