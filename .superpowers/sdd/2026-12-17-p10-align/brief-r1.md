# P10-R1 brief：U1–U5+U6 移除边界勘定（只读调研）
- 目标：产出可直接执行的删除清单。U1 views_tree.rs（kotlin-structure 工具窗）；U2 showcmd.rs + kotlin-show 视图（plugin.toml）；U3 kotlinnav.rs check_kotlin 自研语法诊断；U4 tokens.rs 语义高亮/indexer/search category/file icons/status item（plugin.toml contributes）；U5 testing.rs/testparse.rs；U6 schema_keys.rs:26-28 name 键。
- 边界必答：①catalogrefs.rs/cache.rs/kotlinnav.rs 保留功能（catalog 补全搜索、rename、hover、inlays、goto）是否引用 indexer/search 段或 testing；②kt-test（test-kotlin 直通）命令与 runconfigs 不得受牵连；③lib.rs 各 contribute 注册臂哪些整段删、哪些只摘分支；④plugin.toml 摘除面清单；⑤受影响测试清单（文件:行）。
- 产出：.superpowers/sdd/2026-12-17-p10-align/brief-r1-result.md。不改 src/。
