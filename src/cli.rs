//! Unified entry point for spawning the Kotlin Toolchain CLI (`kotlin`).

use std::process::Command;

/// Builds the command that runs `kotlin <args…>` in the current directory.
///
/// The IDE resolves the `process:kotlin` capability to the user-approved
/// executable (on this machine, a `kotlin.bat` wrapper on `PATH`) and pins it;
/// plugin code always calls the declared name `kotlin`.
pub fn kotlin_command(args: &[&str]) -> Command {
    let mut cmd = Command::new("kotlin");
    cmd.args(args);
    cmd
}
