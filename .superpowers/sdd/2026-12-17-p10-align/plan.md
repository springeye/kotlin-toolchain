# P10 计划：官方对齐总批次（26 漂移 + U1–U5 移除）

- 日期 2026-12-17。依据：drift-list.md（.superpowers/sdd/2026-12-17-p9-audit/）。
- 用户裁定（2026-12-17）：①Critical+Major+Minor 26 条全修；②诊断路线 = CLI 转发扩面 + 自创兜底按官方语义修正；③U1–U5 全部移除，严格对齐官方（U6 name 键一并删）。
- 基线：d3955ad（HEAD）。真源：ground-truth-cli.md / ground-truth-editor.md / drift-list.md。
- 约定：brief 先写后派发；子代理 magpie-anthropic/mrj/glm-5.3-flash；审查透镜 Spec 合规+Review Focus；每批 cargo test 全绿 + clippy 后入库。

## Batch R：移除 U1–U5 + U6（先行，缩小后续工作面）
1. R1 移除边界勘定（调研任务）：厘清 indexer/semantic tokens/search category（tokens.rs、cache.rs 相关段）、testing/testparse、views_tree/showcmd、kotlinnav check_kotlin 与保留功能（catalog 补全/搜索、rename、hover、inlays、run/test 命令）之间的调用边界，产出 src 内删除清单（文件/段级）+ 受影响测试清单。已知联动：U2 删 showcmd.rs → D7-1 失效；kt-test 命令面（plugin.toml test-kotlin 直通 CLI）须保留不受 testing.rs 解析删除影响；catalogrefs/cache 若依赖 indexer 段需拆边界。
2. R2 按 R1 清单执行移除，编译+测试全绿；plugin.toml 同步摘除 views/contributes 相应面；U6 删 schema_keys.rs:26-28 name 键（含对应测试改写）。

## Batch A：Critical 诊断与键表
1. A1 = D2-1：schema_data.rs N_Project 补 mavenPlugins 键（诊断不再误报 unknown-key；补全侧按 D3-2 排除）。
2. A2 = D4-1 主线：诊断 CLI 转发管线——kotlin build / show modules 输出的诊断行（含 WEAK WARNING 档）解析转发到编辑器诊断；现有 4 项自创检查保留为离线兜底并逐项修正（D4-7 放行 shorthand 1-2 段坐标、D4-2 三档 severity 映射、D4-3 invalid-product-type range 收窄到 value、D4-4 product:/type: 空值检查、D4-5 kmp/lib 无 platforms → Warning）。56 项不手抄。

## Batch B：补全对齐官方过滤链
1. B1 = D3-2：补全排除 mavenPlugins（module+project 两层），改写锁定错误行为的测试 completion.rs:793-812。
2. B2 = D3-1：按 platforms 过滤平台专属键 + 排除已写键（键表标注 product-applicable/modifier，docs/module-yaml-schema.md 同步流程跟进）。
3. B3 = D2-2 layout amper 标记 deprecated + D2-3 lib deprecated（补全删除线/降权，诊断弃用提示）。
4. B4 = D3-3 修饰变体/test- 前缀解析 + D3-4 detail 内嵌文档（复用 hover_markdown doc 字段）。

## Batch C：命令面
1. C1 = D1-1 补 kt-publish（repository-id 参数，凭据走环境变量不进插件）。
2. C2 = D1-2 clean --old --dry-run 等参数透传；check/package 按官方选项表透传。
3. C3 = D1-3 kt-init 选项透传（--target-platform 等）或补 kt-new。
4. C4 = D5-1 run/test 配置按需补 --jvm-args/-d/-v（plugin.toml 能力边界内）。

## Batch D：编辑器体验
1. D1 = D6-1 quickfix 与现有诊断配对（invalid-product-type 改写合法值、catalog 匹配替换）；intention 类按需登记不承诺全量。
2. D2 = D6-2 hover 值级文档（enum 成员、catalog 引用）。
3. D3 = D6-3 referencesSearch（catalog/enum usages）。
4. D4 = D4-6 unknown-key 嵌套层（settings.* 二级键）。

## 验收
- 每批：cargo test 全绿、clippy -D warnings、与真源档案逐条对照销号；wasm 构建 + sync-install + dogfood 冒烟在 Batch A/D 后各一次。
- 完成后 drift-list.md 逐条销号表更新（含 U1–U5 移除记录）。
