# P10-W4C report（2026-12-17）

边界：plugin.toml / src/cli.rs / src/lib.rs / src/hover.rs（hover.rs 仅消费，未改）。禁 commit 遵守；未派子代理；未动 completion.rs / diagnostics_check.rs / schema_data.rs / quickfix.rs。

## Task 1：kt-package `-f/--format` + `do <command>` 可行性

- `-f/--format`：核查发现已在 cli.rs `PACKAGE_OPTIONS`（:85-98）落地并有透传测试（lib.rs `clean_check_package_pass_official_options` 断言 `-f maven-central-bundle`）→ 无需改动，本任务确认收口。
- `kotlin do`：CLI 实测（`kotlin --help` / `kotlin do --help`，2026-12-17）确认官方存在：`kotlin do [<options>] <command>`，选项 `-m/--module`（可重复）、`--project-dir`、`--build-dir`；命令清单来自 `kotlin show commands`（本目录非 Kotlin 工程故无法实跑清单，存在性裁决留 CLI）。可行 → 落地 `kt-do <command> [-m module…]`（plugin.toml 命令注册 + lib.rs `kt_do_command` + cli.rs `DO_OPTIONS` 官方选项表透传；命令名单 token、非 `-` 前缀，表外选项拒绝且不 spawn）。

## Task 2：hover `$catalog` 展开接线（D6-2 值级 hover 落地）

- lib.rs hover 臂：先 `kotlinnav::catalog_key_at` 定位光标处 `$catalog.<key>`（复用，含 span），`catalogrefs::in_comment` 剔注释行；命中后经宿主 project read（`Project::read_file`，非 host::fs）以 `inlays::GavLookup` 向上找 catalog 文件解出实际 GAV，渲染 `### `$catalog.<key>`` + `Catalog entry: <GAV>`，range 覆盖整段引用；无 GAV（键未声明/无 catalog 文件）回落普通键值 hover。
- 测试：`hover_expands_catalog_reference_to_gav_document`（GAV 展开+range 4..17、注释行不弹卡、未声明键回落 None）。

## Task 3：product.platforms 三形态 context 提取补测

- 新增 `module_platforms_handles_list_items_and_block_termination`：列表项引号（`"android"`/`'jvm'`，顺带把 `module_platforms_of` 列表项分支与 `split_platform_list` 的去引号从仅 `"` 扩为 `"`+`'`）、空列表不过滤、块内列表被同层兄弟键截断、无缩进行截断块、tab 缩进块形态。

## 验证

- `cargo test --lib` 全量 **240 passed / 0 failed**；`cargo clippy --all-targets -- -D warnings` **干净**（终轮同树验证）。
- 过程说明：会话期间兄弟 worker 在途编辑 quickfix.rs/diagnostics_check.rs 曾短暂令共享树编译红/4 测试失败/1 lint（quickfix.rs:696），与本次改动无关，随其收敛后全绿。
- 格式：lib.rs / cli.rs `cargo fmt --check` 干净（diagnostics_check.rs/quickfix.rs 的格式漂移属兄弟在途文件，未触碰）。

## 未做/剩余

- `kt-do` 未实跑真机冒烟（需真实 Kotlin 工程的自定义命令）；插件不做命令存在性裁决（CLI `show commands` 为真源），符合设计红线。
- wasm 未重建未同步安装（brief 未要求；dogfood 前需 `openidea-plugin build` + scripts/sync-install.ps1）。
