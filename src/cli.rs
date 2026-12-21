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

// ---- Batch D（2026-12-19 parity audit §3.2 CLI wrappers）：剩余官方命令面。
// 每张表逐项对照官方 Command.kt 源（_ref_kotlin-toolchain tag v0.15.0）；
// 插件侧只按表透传，不新增/改写 CLI 语义。

/// 空选项表：`kotlin show tasks`（ShowTasksCommand 无任何选项）与
/// `kotlin task`（TaskCommand 只有位置参数 task names，无选项）共用。
pub const NO_OPTIONS: OptionSpec = OptionSpec {
    flags: &[],
    value_flags: &[],
};

/// `kotlin show modules`（官方 `ShowModulesCommand.kt:41-57`）：
/// `--format`（plain|table）、`--fields`（逗号分隔列名）。
pub const SHOW_MODULES_OPTIONS: OptionSpec = OptionSpec {
    flags: &["--format", "--fields"],
    value_flags: &["--format", "--fields"],
};

/// `kotlin show settings`（官方 `ShowSettingsCommand.kt:21-30` 经
/// `moduleFilter`）：`-m/--module`（可重复）、`-a/--all-modules`。
pub const SHOW_SETTINGS_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "-a", "--all-modules"],
    value_flags: &["-m", "--module"],
};

/// `kotlin show dependencies`（官方 `ShowDependenciesCommand.kt:43-91`，
/// 子命令名按字节级核对该源）：
/// `moduleFilter` 的 `-m/--module`（可重复）+ `-a/--all-modules`、
/// `-p/--platform-group`（可重复）、`--include-tests`/`--exclude-tests`
/// （互斥 flag）、`--filter groupId:artifactId`、`--scope compile|runtime`
/// （可重复）。
pub const SHOW_DEPENDENCIES_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "-m",
        "--module",
        "-a",
        "--all-modules",
        "-p",
        "--platform-group",
        "--include-tests",
        "--exclude-tests",
        "--filter",
        "--scope",
    ],
    value_flags: &[
        "-m",
        "--module",
        "-p",
        "--platform-group",
        "--filter",
        "--scope",
    ],
};

/// `kotlin show checks` / `kotlin show commands`（官方
/// `ShowChecksCommand.kt:31-52` / `ShowCustomCommandsCommand.kt:30-51`，
/// 两者选项集相同）：`-m/--module`（可重复）、`--plugin`、`--format`。
pub const SHOW_REPORT_OPTIONS: OptionSpec = OptionSpec {
    flags: &["-m", "--module", "--plugin", "--format"],
    value_flags: &["-m", "--module", "--plugin", "--format"],
};

/// `kotlin tool generate-keystore`（官方 `KeystoreToolCommand.kt:20-35`）：
/// 六个取值选项。`--properties-file` 与其余五个互斥（由 CLI 自身裁决）。
/// 密码选项（--keystore-password/--key-password）由用户随 arg 提供、原样
/// 传给 CLI 进程，插件不持久化、不读不设任何环境变量。
pub const GENERATE_KEYSTORE_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--properties-file",
        "--keystore-file",
        "--keystore-password",
        "--key-alias",
        "--key-password",
        "--dn",
    ],
    value_flags: &[
        "--properties-file",
        "--keystore-file",
        "--keystore-password",
        "--key-alias",
        "--key-password",
        "--dn",
    ],
};

/// `kotlin tool jaeger`（官方 `JaegerToolCommand.kt:58-74`）：
/// `--open-browser`（clikt boolean：请用 `--open-browser=true/false` 形式，
/// 本表按取值选项处理）、`--preload-existing-traces` /
/// `--no-preload-existing-traces`（互斥 flag）、`--jaeger-port`、
/// `--jaeger-version`。位置参数 jaeger_arguments（`--` 之后）不透传。
pub const JAEGER_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--open-browser",
        "--preload-existing-traces",
        "--no-preload-existing-traces",
        "--jaeger-port",
        "--jaeger-version",
    ],
    value_flags: &["--open-browser", "--jaeger-port", "--jaeger-version"],
};

/// `kotlin tool convert-project`（官方 `ConvertProjectCommand.kt:29-42`）：
/// `--pom`（取值）、`--overwrite-existing`、`--enable-compatibility-plugins`
/// （flag）。
pub const CONVERT_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--pom",
        "--overwrite-existing",
        "--enable-compatibility-plugins",
    ],
    value_flags: &["--pom"],
};

/// 共享的「项目布局」选项组（P3 薄封装批，2026-12-21 本机
/// `--help` 实测）：`kotlin ide-integration commonize-native-distribution`
/// / `manage-xcode` / `prepare-compose-resources` 与 `kotlin tool
/// xcode-integration` 均只暴露 `--project-dir`、`--build-dir` 两个取值
/// 选项（官方 ide/CommonizeNativeDistributionCommand.kt 等）。
pub const PROJECT_LAYOUT_OPTIONS: OptionSpec = OptionSpec {
    flags: &["--project-dir", "--build-dir"],
    value_flags: &["--project-dir", "--build-dir"],
};

/// `kotlin ide-integration generate-klibs`（2026-12-21 `--help` 实测）：
/// 项目布局两选项 + `--with-plugins`（flag）。
pub const IDE_GENERATE_KLIBS_OPTIONS: OptionSpec = OptionSpec {
    flags: &["--project-dir", "--build-dir", "--with-plugins"],
    value_flags: &["--project-dir", "--build-dir"],
};

/// `kotlin update`（2026-12-21 `--help` 实测）：`--self`、`--target-dir`、
/// `-r/--repository`、`--dev`、`--target-version`、`-c/--create`。
pub const UPDATE_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "--self",
        "--target-dir",
        "-r",
        "--repository",
        "--dev",
        "--target-version",
        "-c",
        "--create",
    ],
    value_flags: &["--target-dir", "-r", "--repository", "--target-version"],
};

/// `kotlin tool klib`（2026-12-21 `--help` 实测）：唯一选项
/// `--kotlin-version`（取值）。位置参数 klib_arguments 由
/// `kt-klib` 命令在 `--` 分隔符之后透传，不进本表。
pub const KLIB_OPTIONS: OptionSpec = OptionSpec {
    flags: &["--kotlin-version"],
    value_flags: &["--kotlin-version"],
};

/// `kotlin run`（官方 `RunCommand.kt:66-173`；`-m/-p/-v` 来自共享 option
/// 助手 modulesOption/platformOptions/buildTypeOption）：`-m/--module`、
/// `-p/--platform`、`-d/--device-id`、`--wait-for-debugger`（flag）、
/// `-v/--variant`、`--jvm-args`（可重复取值）、`--main-class`、
/// `--working-dir`、`--compose-hot-reload`/`--no-compose-hot-reload`（互斥
/// flag）、`--port`、`--open-browser`/`--no-open-browser`（互斥 flag）。
/// 位置参数 app_arguments 不透传。
pub const RUN_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "-m",
        "--module",
        "-p",
        "--platform",
        "-d",
        "--device-id",
        "--wait-for-debugger",
        "-v",
        "--variant",
        "--jvm-args",
        "--main-class",
        "--working-dir",
        "--compose-hot-reload",
        "--no-compose-hot-reload",
        "--port",
        "--open-browser",
        "--no-open-browser",
    ],
    value_flags: &[
        "-m",
        "--module",
        "-p",
        "--platform",
        "-d",
        "--device-id",
        "-v",
        "--variant",
        "--jvm-args",
        "--main-class",
        "--working-dir",
        "--port",
    ],
};

/// `kotlin test`（官方 `TestCommand.kt:30-170`）：`-p/--platform`（可重复）、
/// `--include-test` / `--include-classes` / `--exclude-classes` /
/// `--include-tag` / `--exclude-tag`（均可重复取值）、`--jvm-args`、
/// `-m/--include-module` / `--exclude-module`（可重复取值；注意 test 没有
/// 裸 `-m/--module`）、`--format`（pretty|teamcity）、`-v/--variant`。
pub const TEST_OPTIONS: OptionSpec = OptionSpec {
    flags: &[
        "-p",
        "--platform",
        "--include-test",
        "--include-classes",
        "--exclude-classes",
        "--include-tag",
        "--exclude-tag",
        "--jvm-args",
        "-m",
        "--include-module",
        "--exclude-module",
        "--format",
        "-v",
        "--variant",
    ],
    value_flags: &[
        "-p",
        "--platform",
        "--include-test",
        "--include-classes",
        "--exclude-classes",
        "--include-tag",
        "--exclude-tag",
        "--jvm-args",
        "-m",
        "--include-module",
        "--exclude-module",
        "--format",
        "-v",
        "--variant",
    ],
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
