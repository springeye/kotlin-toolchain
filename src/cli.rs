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
