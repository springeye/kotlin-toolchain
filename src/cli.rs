//! Unified entry point for spawning the Kotlin Toolchain CLI (`kotlin`).

use std::process::Command;

/// The declared name of the Kotlin Toolchain CLI executable. Single source
/// shared by `kotlin_command` and every runconfiguration's `program` field.
pub const KOTLIN_PROGRAM: &str = "kotlin";

/// Builds the command that runs `kotlin <args…>` in the current directory.
///
/// The IDE resolves the `process:kotlin` capability to the user-approved
/// executable (on this machine, a `kotlin.bat` wrapper on `PATH`) and pins it;
/// plugin code always calls the declared name `kotlin`.
pub fn kotlin_command(args: &[&str]) -> Command {
    let mut cmd = Command::new(KOTLIN_PROGRAM);
    cmd.args(args);
    cmd
}

/// [`kotlin_command`] for the host process API (`host::run_command`), which
/// takes the SDK's own `host::Command` (its `process:kotlin` resolution and
/// project cwd come from the host, not from this process).
pub fn kotlin_host_command(args: &[&str]) -> openidea_plugin::host::Command {
    openidea_plugin::host::Command::new(KOTLIN_PROGRAM).args(args.iter().copied())
}

/// `kotlin init --from-template <template> --target-dir <dir> --no-git --no-ai`
/// （Task 4）：模板 id 在 lib.rs 的 `kt-init` arm 校验后才传入。
/// 模板清单来自本机 `kotlin init --help` 实测（2026-12-16）：
/// jvm-cli | kotlin-multiplatform-library | ktor-server | spring-boot-kotlin。
pub fn kotlin_init_command(template: &str, target_dir: &str) -> openidea_plugin::host::Command {
    kotlin_host_command(&[
        "init",
        "--from-template",
        template,
        "--target-dir",
        target_dir,
        "--no-git",
        "--no-ai",
    ])
}

// ---- P10-W2C（D1-2/D1-3）：官方命令选项表 + 透传参数解析 ----
// 选项清单的真源是 ground-truth-cli.md（CLI 0.15.0 `--help` 实测）；
// 插件侧只做「按官方选项表透传」，不新增/改写任何 CLI 语义。

/// One command's official option table: every accepted flag and the subset
/// that takes a value (`--flag value` or `--flag=value`; short flags accept
/// `-m value` or `-m=value`).
pub struct OptionSpec {
    pub flags: &'static [&'static str],
    pub value_flags: &'static [&'static str],
}

/// `kotlin clean`（官方唯一带 dry 语义的清理命令）：
/// `--shared`/`--all`（互斥，由 CLI 自身裁决）、`--old` + `--older-than-days`
/// + `--dry-run`。
pub const CLEAN_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--shared",
        "--all",
        "--old",
        "--older-than-days",
        "--dry-run",
    ],
    value_flags: &["--older-than-days"],
};

/// `kotlin check`：`-m/--module`（可重复）、`-s/--skip`（可重复）。
pub const CHECK_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "-s", "--skip"],
    value_flags: &["-m", "--module", "-s", "--skip"],
};

/// `kotlin package`：`-m`、`-p/--platform`（可重复）、`-v/--variant`、
/// `-f/--format`（可重复）、`--ipa-export-options-plist-path`。
pub const PACKAGE_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "-m",
        "--module",
        "-p",
        "--platform",
        "-v",
        "--variant",
        "-f",
        "--format",
        "--ipa-export-options-plist-path",
    ],
    value_flags: &[
        "-m",
        "--module",
        "-p",
        "--platform",
        "-v",
        "--variant",
        "-f",
        "--format",
        "--ipa-export-options-plist-path",
    ],
};

/// `kotlin init` 官方脚手架选项（官方 `InitCommand.kt:15-18` 追加
/// `--target-dir`；`AbstractNewProjectCommand.kt` 为其余共享选项。非交互
/// 模式必须给 `--agent` 或 `--no-ai`——后者由调用方作为缺省补齐，不进本表
/// 判断）。
pub const INIT_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--project-id",
        "--target-platform",
        "--from-template",
        "--target-dir",
        "--agent",
        "--overwrite",
        "--no-git",
        "--no-ai",
    ],
    value_flags: &[
        "--project-id",
        "--target-platform",
        "--from-template",
        "--target-dir",
        "--agent",
    ],
};

/// `kotlin new` 官方脚手架选项：与 init 共享的 `AbstractNewProjectCommand`
/// 选项，**没有** `--target-dir`（目标目录由位置参数 `<project-path>` 给出，
/// 官方 `NewCommand.kt` 未声明该选项）。
pub const NEW_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--project-id",
        "--target-platform",
        "--from-template",
        "--agent",
        "--overwrite",
        "--no-git",
        "--no-ai",
    ],
    value_flags: &[
        "--project-id",
        "--target-platform",
        "--from-template",
        "--agent",
    ],
};

/// `kotlin build`（官方 `BuildCommand.kt:17-32`）：`-m/--module`（可重复，
/// `moduleOption`）、`-p/--platform`（可重复，`leafPlatformOption`）、
/// `-v/--variant`（可重复，`buildTypeOption`）。
pub const BUILD_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "-p", "--platform", "-v", "--variant"],
    value_flags: &["-m", "--module", "-p", "--platform", "-v", "--variant"],
};

/// `kotlin publish`（官方 `PublishCommand.kt:58-78`）：`-m/--module`（可重复，
/// repository-id 是与命令同级的参数，单独解析，不进本表）与
/// `--transitive` / `--non-transitive`（nullableFlag 互斥由 CLI 自身裁决）。
pub const PUBLISH_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "--transitive", "--non-transitive"],
    value_flags: &["-m", "--module"],
};

/// `kotlin do <command>`（P10-W4C，官方 `kotlin do --help` 实测
/// 2026-12-17）：`-m/--module`（可重复）、`--project-dir`、`--build-dir`。
/// 自定义命令名本身由调用方校验后透传，不进本表。
pub const DO_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "--project-dir", "--build-dir"],
    value_flags: &["-m", "--module", "--project-dir", "--build-dir"],
};

/// Parses a user-supplied option string against an official [`OptionSpec`].
/// Tokens are split on whitespace; `--flag=value` is one token, and a
/// value-taking flag may also carry its value as the next token
/// (`-m shared`). Unknown flags or a missing value are rejected — the
/// plugin never invents CLI semantics.
pub fn parse_options(arg: &str, spec: &OptionSpec) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut toks = arg.split_whitespace();
    while let Some(tok) = toks.next() {
        let base = tok.split('=').next().unwrap_or(tok);
        if !spec.flags.contains(&base) {
            return Err(format!("unsupported option {tok:?}（不在官方选项表内）"));
        }
        out.push(tok.to_string());
        if tok.contains('=') {
            continue;
        }
        if spec.value_flags.contains(&base) {
            match toks.next() {
                Some(v) => out.push(v.to_string()),
                None => return Err(format!("option {tok} needs a value")),
            }
        }
    }
    Ok(out)
}

/// `kotlin new <project-path> [官方脚手架选项…]`（P10-W2C/D1-3 评估落地：
/// `new` 在新目录创建、目录名推导项目名，与 `init` 语义几乎一致但形态
/// 不同）。选项经 [`parse_options`] 校验后透传。
pub fn kotlin_new_command(project_path: &str, extra: &[String]) -> openidea_plugin::host::Command {
    let mut args: Vec<String> = vec!["new".into(), project_path.into()];
    args.extend(extra.iter().cloned());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    kotlin_host_command(&refs)
}
