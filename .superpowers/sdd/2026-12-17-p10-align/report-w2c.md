# P10-W2C 执行报告

执行人：p10-w2c · 2026-12-17 · 基准：工作区当时 HEAD（未 commit，按 brief 约定）

## 落地内容

### D1-1 kt-publish（Major 漂移修复）
- `plugin.toml` 新增 `kt-publish` 命令；`src/lib.rs::publish_command`：repository-id 必填单 token，直接透传 `kotlin publish <repository-id>`（mavenCentral / mavenGoogle / testflight / 自定义 id 均交 CLI 裁决，插件不自创白名单——设计红线）。经 batch_command 走 log tab（key=kt-publish）。
- ASC 凭据不进插件：无任何环境变量/凭据读取；注释注明凭据走宿主 `KOTLIN_TOOLCHAIN_ASC_*` 或 CLI 交互向导。

### D1-2 clean / check / package 选项透传（Minor）
- `src/cli.rs` 新增 `OptionSpec { flags, value_flags }` 与 `parse_options(arg, &spec) -> Result<Vec<String>, String>`（支持 `--flag=v` 与 `-m v` 两形态；表外选项与缺值报 `Error::Invalid`），及官方选项表：
  - `CLEAN_OPTIONS`：--shared / --all / --old / --older-than-days / --dry-run
  - `CHECK_OPTIONS`：-m / -s
  - `PACKAGE_OPTIONS`：-m / -p / -v / -f / --ipa-export-options-plist-path
  - `SCAFFOLD_OPTIONS`：--project-id / --target-platform / --from-template / --target-dir / --overwrite / --no-git / --no-ai / --agent
- `lib.rs::clean_command`：空 arg → `clean`（既有行为）；`old` → `clean --old --dry-run`；其余按 CLEAN_OPTIONS 透传。
- `kt-check` / `kt-package` 改走 `passthrough_batch`（表内透传）。

### D1-3 kt-init 透传 + kt-new（Minor）
- `kt-init`：模板 id（jvm-cli / kotlin-multiplatform-library / ktor-server / spring-boot-kotlin）仍走既有模板流程；非模板 arg 按 SCAFFOLD_OPTIONS 透传官方脚手架选项；空 arg 报错且不 spawn。
- 非交互合规 `lib.rs::scaffold_command`：--no-git 恒补（既有行为）；用户未给 --agent / --no-ai 时补 --no-ai（CLI 0.15 实测：非交互必须二者之一）。结果语义复用 scaffold_result（P6 语义）。
- `plugin.toml` 新增 `kt-new`；`lib.rs::kt_new_command`：首 token=project-path，其余按 SCAFFOLD_OPTIONS 透传 `kotlin new <path> [选项…]`。

### 补全接线（lib.rs 旧调用替换）
- `lib.rs` completion 改调 `completion::module_yaml_completions_with_context`，注入 `doc_text`（已写键排除）与 `module_platforms_of(&doc.text)` 提取的 product.platforms（内联 map / 块式 / 列表项三形态）。

### D5-1 run/test 配置补选项 —— 未实现（能力边界，报告注明）
- `runconfigs.rs` 本批次零改动（未触及文件边界）。
- 不实现理由：`PluginRunConfiguration`（SDK types.rs）字段仅 id/name/program/args/cwd/test/framework，无 env/inputs 输入钩子；plugin.toml 的 `runConfigurations` 仅贡献 files。`--jvm-args` / `-d` / `-v` 无静态落点，属 SDK 能力缺口，非本插件文件可补。

## 验证
- `cargo test`：216 通过 / 0 失败（新增 8 测：kt-publish 透传与空/多 token 拒绝、clean old 快捷形态 + check/package 透传 + 表外拒绝不 spawn、kt-init 脚手架选项透传、kt-init/kt-new 空 arg 与非法选项拒绝、kt-new 路径透传、module_platforms_of 三形态、补全接线排除已写键）。
- `cargo clippy --all-targets -- -D warnings`：0 error，EXIT=0。

## 备注
- 本批次触及文件：`src/lib.rs`、`src/cli.rs`、`plugin.toml`（独占范围内）；`runconfigs.rs` 未改。
- 会话期间观察到并行 worker 在 hover.rs / kotlinnav.rs / quickfix.rs / rename.rs 上的在途改动（含一处中间态 rename 测试失败与 kotlinnav 未用变量 warning），最终全量验证时已消失（对方完成自修），与本任务边界无交集。
- 工具显示污染（路径搅乱、edit old_string 不匹配但磁盘内容实为另一版本）多次出现，关键改动均经字节级 pwsh 读取核实后落地。
