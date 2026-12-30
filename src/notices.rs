//! Editor notices (host API 1.27, `host::set_editor_notice` /
//! `clear_editor_notice`): surface the wrapper diagnostics — missing wrapper
//! scripts and an outdated CLI pin — as a file banner above module.yaml /
//! project.yaml editors, so they are visible without opening the Problems
//! panel (parity candidate #6, host l0ng-ai/openidea#13975).
//!
//! Trigger/clear model: the diagnostics provider computes the wrapper
//! diagnostics on every provider call; [`sync_wrapper_notices`] mirrors the
//! diagnostic codes into notices — a diagnostic present → set its notice,
//! absent → clear its id. Exactly one notice id per diagnostic code keeps us
//! far inside the host limits (≤16 ids/plugin, ≤3 notices/file).
//!
//! The wrapper-missing banner carries one action button running the declared
//! `kt-add-wrapper` command (CardAction commands must be declared under
//! `[[contributes.commands]]`), which performs the same add-wrapper
//! materialize as the existing quick fix.

use openidea_plugin::{CardAction, Diagnostic, EditorNotice, Error, Invocation, Severity, host};

/// Notice id for the missing-wrapper diagnostic (one of the ≤16 ids/plugin).
pub const WRAPPER_MISSING_ID: &str = "wrapper-missing";
/// Notice id for the cli-version-older/newer diagnostics.
pub const CLI_OUTDATED_ID: &str = "cli-outdated";

/// Declared command behind the wrapper-missing banner button (plugin.toml).
pub const ADD_WRAPPER_COMMAND: &str = "kt-add-wrapper";

/// The banner notice for one wrapper diagnostic. Level mirrors the
/// diagnostic severity; text is the diagnostic message (already the one-line
/// user-facing wording; the host enforces the 256-char cap).
fn notice_for(code: &str, severity: Severity, message: &str) -> EditorNotice {
    let level = match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Info | Severity::Hint => "info",
    };
    let actions = if code == "missing-wrapper" {
        vec![CardAction {
            icon: None,
            label: "Add Kotlin wrapper scripts".to_owned(),
            tooltip: Some("Create kotlin.bat/kotlin bootstrap scripts in the project root".into()),
            command: ADD_WRAPPER_COMMAND.into(),
            argument: None,
        }]
    } else {
        Vec::new()
    };
    EditorNotice {
        level: level.into(),
        text: message.into(),
        icon: None,
        actions,
    }
}

/// Mirror the wrapper diagnostics of one document into editor notices.
/// Diagnostic present → set (replace) the notice; absent → clear the id.
/// Silent on host errors: a notice is an extra surface, never a failure of
/// the diagnostics provider (which runs under the 500 ms budget).
pub fn sync_wrapper_notices(path: &str, diags: &[Diagnostic]) {
    let missing = diags
        .iter()
        .find(|d| d.code.as_deref() == Some("missing-wrapper"));
    let outdated = diags.iter().find(|d| {
        matches!(
            d.code.as_deref(),
            Some("cli-version-older") | Some("cli-version-newer")
        )
    });
    match missing {
        Some(d) => {
            let _ = host::set_editor_notice(
                path,
                WRAPPER_MISSING_ID,
                &notice_for("missing-wrapper", d.severity, &d.message),
            );
        }
        None => {
            let _ = host::clear_editor_notice(Some(path), WRAPPER_MISSING_ID);
        }
    }
    match outdated {
        Some(d) => {
            let _ = host::set_editor_notice(
                path,
                CLI_OUTDATED_ID,
                &notice_for(
                    d.code.as_deref().unwrap_or_default(),
                    d.severity,
                    &d.message,
                ),
            );
        }
        None => {
            let _ = host::clear_editor_notice(Some(path), CLI_OUTDATED_ID);
        }
    }
}

/// `Kotlin Toolchain: Add Kotlin wrapper scripts` (banner button command):
/// materialize the wrapper scripts for the project owning `arg` (the config
/// file path), same detection + fetch/stamp chain as the quick fix resolve
/// path, but writing directly through `Project::write_file` because a command
/// has no FileAction operations channel.
pub fn add_wrapper_command(ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
    let project = ctx
        .project()
        .ok_or("kt-add-wrapper needs an open project window")?;
    let path = arg
        .map(str::to_owned)
        .or_else(|| project.root().ok().map(|r| format!("{r}/project.yaml")))
        .ok_or("kt-add-wrapper could not determine a config file path")?;
    let read = |p: &str| project.read_file(p).ok();
    let root = crate::project_yaml_root_of(&path, &read);
    let det = crate::wrapper::detect(&root, &read);
    let missing = det.scripts_to_create();
    if missing.is_empty() {
        return Ok(Some("Kotlin wrapper scripts already exist".into()));
    }
    let ops = crate::wrappernet::wrapper_operations(&missing, &crate::wrappernet::net_fetch);
    for op in &ops {
        if let openidea_plugin::file_actions::FileOperation::Create {
            path: rel, text, ..
        } = op
        {
            project.write_file(rel, text)?;
        }
    }
    Ok(Some(format!("Created {}", missing.join(", "))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(code: &str, severity: Severity) -> Diagnostic {
        Diagnostic::new(Default::default(), severity, "msg").code(code)
    }

    #[test]
    fn wrapper_missing_notice_carries_one_declared_action() {
        let n = notice_for("missing-wrapper", Severity::Warning, "msg");
        assert_eq!(n.level, "warning");
        assert_eq!(n.actions.len(), 1);
        assert_eq!(n.actions[0].command, ADD_WRAPPER_COMMAND);
        assert!(n.actions[0].label.contains("Add Kotlin wrapper"));
    }

    #[test]
    fn cli_outdated_notice_has_no_actions() {
        let n = notice_for("cli-version-older", Severity::Warning, "older msg");
        assert_eq!(n.level, "warning");
        assert_eq!(n.text, "older msg");
        assert!(n.actions.is_empty());
        let n = notice_for("cli-version-newer", Severity::Info, "newer msg");
        assert_eq!(n.level, "info");
        assert!(n.actions.is_empty());
    }

    #[test]
    fn sync_sets_and_clears_notice_ids_with_the_diagnostic_codes() {
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        // 横幅动作按钮的目标命令必须在 mock 的已声明命令集中（与 plugin.toml
        // 的 [[contributes.commands]] 对应）。
        mock.set_declared_commands(&[ADD_WRAPPER_COMMAND]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/module.yaml", "product:\n  type: lib\n");

        sync_wrapper_notices(
            "/proj/module.yaml",
            &[diag("missing-wrapper", Severity::Warning)],
        );
        let notices = mock.editor_notices();
        assert!(
            notices
                .keys()
                .any(|(id, p)| id == WRAPPER_MISSING_ID && p == "/proj/module.yaml"),
            "actual keys: {:?}",
            notices.keys().collect::<Vec<_>>()
        );
        assert!(notices.keys().all(|(id, _)| id != CLI_OUTDATED_ID));

        // Diagnostic gone → the id is cleared.
        sync_wrapper_notices("/proj/module.yaml", &[]);
        assert!(mock.editor_notices().is_empty());

        // Version diagnostic only → cli-outdated set, wrapper-missing absent.
        sync_wrapper_notices(
            "/proj/module.yaml",
            &[diag("cli-version-older", Severity::Warning)],
        );
        let notices = mock.editor_notices();
        assert!(
            notices
                .keys()
                .any(|(id, p)| id == CLI_OUTDATED_ID && p == "/proj/module.yaml")
        );
        assert!(notices.keys().all(|(id, _)| id != WRAPPER_MISSING_ID));
    }

    #[test]
    fn wrapper_missing_notice_action_targets_a_declared_command() {
        // The mock host validates CardAction commands against the declared
        // command set — register ours and set the notice through the same
        // public call the provider uses, proving the declaration matches.
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_declared_commands(&[ADD_WRAPPER_COMMAND]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/module.yaml", "product:\n  type: lib\n");
        let n = notice_for("missing-wrapper", Severity::Warning, "msg");
        host::set_editor_notice("/proj/module.yaml", WRAPPER_MISSING_ID, &n)
            .expect("declared command accepted");
    }

    #[test]
    fn provider_flow_mirrors_missing_wrapper_into_a_notice() {
        // End-to-end through the diagnostics provider: opening a module.yaml
        // of a wrapper-less project sets the wrapper-missing banner; adding
        // the wrapper scripts clears it on the next refresh.
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&["project.read"]);
        mock.set_declared_commands(&[ADD_WRAPPER_COMMAND]);
        mock.set_project_root(Some("/proj"));
        mock.open_editor("/proj/module.yaml", "yaml", "product:\n  type: lib\n", &[]);
        mock.refresh_diagnostics(&mut crate::Main::default());
        let notices = mock.editor_notices();
        assert!(
            notices
                .keys()
                .any(|(id, p)| id == WRAPPER_MISSING_ID && p == "/proj/module.yaml")
        );

        // Diagnostic resolved (wrapper now present) → notice cleared.
        mock.add_file(
            "/proj/kotlin.bat",
            "@echo off\r\nset kotlin_cli_version=0.15.0\r\n",
        );
        mock.refresh_diagnostics(&mut crate::Main::default());
        assert!(mock.editor_notices().is_empty());
    }

    #[test]
    fn add_wrapper_command_materializes_scripts_and_reports_already_present() {
        use crate::wrapper::{WRAPPER_BAT_PATH, WRAPPER_SH_PATH};
        use openidea_plugin::Plugin as _;
        let mock = openidea_plugin::mock::MockHost::install().with_capabilities(&[
            "project.read",
            "project.write",
            "storage",
        ]);
        mock.set_declared_commands(&[ADD_WRAPPER_COMMAND]);
        mock.set_project_root(Some("/proj"));
        mock.add_file("/proj/project.yaml", "modules:\n  - //app\n");
        mock.add_file("/proj/app/module.yaml", "product:\n  type: lib\n");
        crate::wrappernet::reset_session_cache();

        // Wrapper-less project → both scripts written through the command.
        let out = crate::Main::default()
            .run_command(
                ADD_WRAPPER_COMMAND,
                &mock.invocation(),
                Some("/proj/project.yaml"),
            )
            .expect("command succeeds");
        let text = out.unwrap_or_default();
        assert!(text.contains(WRAPPER_BAT_PATH), "{text}");
        assert!(text.contains(WRAPPER_SH_PATH), "{text}");
        let project = mock.invocation().project().expect("project");
        assert!(project.read_file("/proj/kotlin.bat").is_ok());
        assert!(project.read_file("/proj/kotlin").is_ok());

        // Second run → nothing missing, friendly no-op message.
        let out = crate::Main::default()
            .run_command(
                ADD_WRAPPER_COMMAND,
                &mock.invocation(),
                Some("/proj/project.yaml"),
            )
            .expect("command succeeds");
        assert_eq!(out.as_deref(), Some("Kotlin wrapper scripts already exist"));
        crate::wrappernet::reset_session_cache();
    }
}
