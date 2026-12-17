# P10-W4C brief：命令面收尾 + hover 接线（文件边界：lib.rs、cli.rs、plugin.toml、hover.rs）
- 真源：ground-truth-cli.md / drift-list.md（D1-2 余项、D6-2）。
- 任务：
  1. kt-package 补 `-f/--format` 选项（官方选项表）；评估暴露 `do <command>`（依赖 show commands 输出，做可行性，能做则做：命令参数透传）。
  2. hover $catalog 展开接线：hover 臂传 doc path，宿主 project read catalog 文件，把 $catalog.xxx 引用展开为实际 GAV 文档（值级 hover 落地；kotlinnav/catalogrefs 已有解析函数可复用，先读）。
  3. 为 lib.rs 补全 context 提取（product.platforms 内联/块/列表三形态）补测试（现测试薄）。
- 禁 commit；不派子代理；不动 completion.rs/diagnostics_check.rs/schema_data.rs/quickfix.rs。验收 cargo test 全量+clippy。产出 report-w4c.md，回报 ≤6 行。
