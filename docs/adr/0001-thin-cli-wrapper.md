# ADR 0001: Thin CLI Wrapper

## Context

JetBrains' Kotlin Toolchain plugin (31850) deeply integrates the IDE
platform's compiler, runner and debugger. The OpenIDEA plugin ecosystem has
no equivalent compiler-integration API; but the Toolchain official CLI
(`kotlin`, anchored at 0.14.1 in this project) already provides the full
semantic surface: `build` (compile + per-file error output), `run` / `test`
(per module, with `--format=teamcity` for a machine-readable event stream).
To replicate the 31850 user experience, the plugin must decide where its
semantic abilities come from.

## Decision

The plugin is a **thin CLI wrapper**: no compiler/toolchain integration of
its own — every piece of semantic information comes from the `kotlin`
subprocess output, which the plugin parses and maps onto the plugin API
(diagnostics, test tree, execution configurations). The plugin's own code
does four things only: YAML structure-level completion/diagnostics/navigation
(plain-text parsing, no semantics), exporting `project.yaml` / `module.yaml`
into run/test configurations, parsing CLI output into diagnostics and the
test tree, and project detection with status refresh.

Costs and mitigations:

- **Output-format drift risk**: a CLI upgrade that changes the boxed error
  output or the teamcity event format would silently break
  diagnostics/test-tree parsing. Mitigation: anchor 0.14.1 with fixtures
  captured from the real CLI (`docs/fixtures/kotlin-test/`, including a
  `--format=teamcity` sample); on CLI upgrades, regression against the
  fixtures; note this honestly in the known-limitations list.
- **Missing CLI subcommands** (e.g. 0.14.1 has no `show problems`) are not
  treated as plugin defects: use an available subcommand instead (parse
  `kotlin build` boxed output) and document it.

## Consequences

- Pros: zero compiler-integration cost; plugin behavior strictly matches the
  official CLI (whatever runs in the user's terminal runs in the plugin); a
  CLI upgrade only requires parser and fixture updates.
- Limits: no semantic LSP for `.kt` sources (YAML structure-level only);
  diagnostics/test-tree quality is bounded by the CLI output format (some
  shapes — multi-file boxed output, special characters in module names — not
  fully exercised); debugging only via manual attach (start with a run
  configuration, then IDE Attach to Process and pick `kotlin-debug-adapter`).

---

> The original Chinese version of this ADR is at
> [0001-thin-cli-wrapper.zh-CN.md](0001-thin-cli-wrapper.zh-CN.md).
