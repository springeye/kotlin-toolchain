# P10-W2C brief：命令面 + lib.rs 独占（文件边界：lib.rs、cli.rs、plugin.toml）
- 真源：ground-truth-cli.md / drift-list.md §①⑤。基线 f686090（P10 R/B/D4 已入库）。
- 任务：D1-1 补 kt-publish（repository-id 参数；mavenCentral/mavenGoogle/testflow 等 repository-id 直接透传，ASC 凭据走环境变量绝不进插件）；D1-2 clean 补 --old --dry-run、check/package 按官方选项表透传（-m/-p/-v/--format 等）；D1-3 kt-init 空 arg 时透传官方脚手架选项（--target-platform/--project-id/--agent），评估补 kt-new；D5-1 run/test 配置按 plugin.toml 能力补 --jvm-args/-d/-v（runconfigs.rs 若需小改可在报告注明后最小改动）；接线 p10-b 留下的补全新入口 module_yaml_completions_with_context（传 doc_text+platforms，替换旧入口调用点）。
- 禁 commit；不派子代理；不动 completion.rs/diagnostics_check.rs/quickfix.rs/hover.rs/rename.rs。验收 cargo test 全量 + clippy -D warnings。产出 report-w2c.md，回报 ≤6 行。
