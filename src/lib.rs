//! Kotlin Toolchain: an OpenIDEA plugin that understands Kotlin Toolchain projects.

// Used by later tasks (run/test/show delegation); exercised by unit tests.
#[allow(dead_code)]
mod cli;

// project.yaml / module.yaml model + parsing; consumed by Tasks 3-7.
#[allow(dead_code)]
mod model;

// Per-module run/test execution configurations (Task 5).
#[allow(dead_code)]
mod runconfigs;

use openidea_plugin::{
    Error, ExecutionConfigurations, Invocation, Plugin, PluginExecutionConfiguration, TestResults,
    diagnostics::DiagnosticsProvider,
    host, providers::{Document, Providers},
    register_plugin,
};

/// One instance lives as long as the plugin's Wasm instance.
#[derive(Default)]
pub struct Main;

impl Plugin for Main {
    fn run_command(&mut self, id: &str, _ctx: &Invocation, _arg: Option<&str>) -> Result<Option<String>, Error> {
        match id {
            // Placeholder for the phase-1 "show problems" pipeline (Task 6/7).
            "show-problems" => Err("not implemented yet".into()),
            _ => Err(format!("unknown command {id}").into()),
        }
    }
}

impl Providers for Main {}

impl DiagnosticsProvider for Main {
    fn diagnostics(&mut self, _doc: &Document) -> Vec<openidea_plugin::Diagnostic> {
        Vec::new()
    }
}

impl ExecutionConfigurations for Main {
    fn execution_configurations(&mut self, project_root: &str) -> Vec<PluginExecutionConfiguration> {
        // The export callback only reads project files; window APIs are forbidden here.
        let projects = host::projects().unwrap_or_default();
        let project = projects
            .iter()
            .find(|p| p.root().ok().as_deref() == Some(project_root))
            .or_else(|| projects.first());
        let read = |path: &str| -> Option<String> { project?.read_file(path).ok() };
        runconfigs::configurations_for(project_root, &read)
    }
}

impl TestResults for Main {
    fn parse(&mut self, _config: &str, _chunk: &str) -> Vec<openidea_plugin::PluginTestEvent> {
        Vec::new()
    }
}

register_plugin!(Main, providers, diagnostics, execution_configurations, test_results);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_command_errors() {
        let host = openidea_plugin::mock::MockHost::install();
        let err = Main.run_command("nope", &host.invocation(), None).unwrap_err();
        assert_eq!(err.to_string(), "unknown command nope");
    }

    #[test]
    fn show_problems_is_a_placeholder() {
        let host = openidea_plugin::mock::MockHost::install();
        let err = Main.run_command("show-problems", &host.invocation(), None).unwrap_err();
        assert_eq!(err.to_string(), "not implemented yet");
    }

    #[test]
    fn providers_return_empty() {
        // execution_configurations now consults the host; a mock must be installed.
        let host = openidea_plugin::mock::MockHost::install();
        let doc = Document {
            path: "/p/project.yaml".into(),
            language: "yaml".into(),
            version: 1,
            text: String::new(),
        };
        let mut m = Main;
        assert!(m.completion(&doc, Default::default(), None).is_empty());
        assert!(m.definition(&doc, Default::default()).is_empty());
        assert!(m.diagnostics(&doc).is_empty());
        assert!(m.execution_configurations("/p").is_empty());
        // Export path must not touch window APIs (pick/input/message).
        assert!(host.message_calls().is_empty());
        assert!(host.pick_at_calls().is_empty());
        assert!(m.parse("kotlin test", "x").is_empty());
    }

    #[test]
    fn kotlin_command_builds_argv() {
        let cmd = cli::kotlin_command(&["test"]);
        assert_eq!(cmd.get_program().to_string_lossy(), "kotlin");
        let dbg = format!("{cmd:?}");
        assert!(dbg.contains(r#""test""#));
    }
}
