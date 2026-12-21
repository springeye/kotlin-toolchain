//! CLI diagnostic forwarding (P10-A2 / D4-1 first slice): parse the official
//! diagnostic lines emitted by `kotlin build` / `kotlin show modules` and map
//! them toward editor diagnostics.
//!
//! Format truth source: CLI **0.15.0** rendering code
//! `_ref_kotlin_toolchain/sources/amper-cli/src/org/jetbrains/amper/cli/
//! RichTerminalProblemReporter.kt`, cross-checked against the real-run record
//! `.superpowers/sdd/2026-12-17-p9-audit/ground-truth-cli.md` (show modules
//! prepends a WEAK WARNING + a WARNING diagnostic; `show checks -m
//! nonexistent` prints a global `ERROR:` line). Three printed shapes exist:
//!
//! 1. File problem WITH source range (the boxed snippet form):
//! ```text
//!     ╭─ WARNING: <message>
//!     │ → androidApp\module.yaml:23:14 (<module>)
//!     │
//!  23 │ signing: ...
//!     │     ⌃⌃⌃
//!     ╰─
//! ```
//! 2. File problem WITHOUT a range (no snippet; `renderImpl` span == null):
//! ```text
//!     ╭─ WARNING: <message>
//!     │ → project.yaml
//! ```
//! 3. Global problem (`GlobalBuildProblemSource`, no file):
//! ```text
//! ERROR: Couldn't find module(s) named: nonexistent
//! ```
//!
//! Severity tokens are exactly `ERROR` / `WARNING` / `WEAK WARNING` + `": "`
//! (`severityPrefix`). Printed locations are **1-based** line:col and are
//! converted to 0-based LSP coordinates here. A message may wrap over several
//! `│ `-prefixed continuation lines (PrefixedWidget); they are joined back
//! into one message.
//!
//! Span ranges (F7): the boxed snippet carries the exact end of the official
//! `SourceRange` via the pointer line (`buildBottomPointer` in
//! RichTerminalProblemReporter.kt): single-line problems print spaces for
//! `span.start.column` followed by `⌃` repeated `end.column - start.column`
//! (at least 1); multi-line problems print a top pointer line of `⌄`
//! before the snippet and a bottom pointer of `⌃` repeated `end.column`
//! afterwards. When a box has no snippet/pointer (or the pointer line is
//! missing), the range falls back to one character at the start column.
//!
//! Official-ID mapping (F6): the CLI prints only the message text. The
//! wording is anchored to the official `SchemaBundle.properties` /
//! `AmperBundle.properties` messages, so a message-prefix table maps the
//! common frontend/tree/project/plugin diagnostics back to their official
//! `DiagnosticId` enum names. Messages not covered by the table keep the
//! plugin-local `cli-forward` code.
//!
//! Version tolerance (brief requirement): any line that does not match a
//! known shape is dropped and counted, never a crash; the command layer can
//! report the skipped count. This module does NOT spawn any CLI process — the
//! caller (lib.rs) runs the command and hands over stdout.

#![allow(dead_code)]

use crate::diagnostics_check::Severity3;

/// One forwarded CLI diagnostic, before (or without) binding to an open file.
///
/// `line`/`column` are 0-based LSP coordinates (already converted from the
/// CLI's 1-based printing); they are `None` when the CLI printed no range.
/// `end_line`/`end_column` are the exclusive range end derived from the
/// snippet pointer when available (fallback: one character after the start,
/// or `None` when there is no range at all).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForwardedDiagnostic {
    pub severity: Severity3,
    pub message: String,
    /// Path exactly as the CLI printed it, `\\` normalized to `/`.
    /// `None` for global problems.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub end_line: Option<u32>,
    pub end_column: Option<u32>,
    /// Official `DiagnosticId` enum name derived from the printed message
    /// wording, or `None` when the message is not in the mapping table
    /// (caller publishes under `cli-forward`).
    pub official_id: Option<&'static str>,
}

/// Parse every recognizable official diagnostic in the CLI output.
pub fn forward_diagnostics(cli_output: &str) -> Vec<ForwardedDiagnostic> {
    forward_diagnostics_with_skipped(cli_output).0
}

/// Parse plus count the dropped (unrecognized) lines — the version-tolerance
/// metric. A dropped line never aborts parsing of the rest of the output.
pub fn forward_diagnostics_with_skipped(cli_output: &str) -> (Vec<ForwardedDiagnostic>, usize) {
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let mut lines = cli_output.lines().peekable();
    while let Some(line) = lines.next() {
        // Shape 1/2: a boxed problem starts with `╭─ SEVERITY: message`.
        if let Some(rest) = line.trim_start().strip_prefix("╭─ ") {
            match header(rest) {
                Some((severity, mut message)) => {
                    // Consume the whole box: continuation lines (`│ ...`)
                    // extend the message, `│ → ...` carries the location,
                    // every other line inside the box (gutters, echoed
                    // source, carets) is structural. The box ends at `╰─`
                    // (or at the next box header / end of output for
                    // truncated or shape-2 output).
                    let mut file = None;
                    let mut line_no = None;
                    let mut column = None;
                    let mut located = false;
                    let mut source_line_count = 0usize;
                    let mut bottom_pointer: Option<usize> = None;
                    while let Some(next) = lines.peek() {
                        let cont = next.trim_start();
                        if cont.starts_with("╰─") {
                            let _ = lines.next();
                            break;
                        }
                        if cont.starts_with("╭─") {
                            break;
                        }
                        let raw = lines.next().unwrap_or("");
                        let cont = raw.trim_start();
                        if let Some(loc) = cont.strip_prefix("│ → ") {
                            let (f, l, c) = parse_location(loc);
                            file = f;
                            line_no = l;
                            column = c;
                            located = true;
                        } else if let Some(text) = cont.strip_prefix("│ ") {
                            if !located {
                                // Lines before the location extend the
                                // message.
                                message.push(' ');
                                message.push_str(text.trim_end());
                            }
                        }
                        if located {
                            // Parse the snippet/caret structure independently of
                            // leading-indent trimming: split at the first `│`.
                            if let Some((left, right)) = raw.split_once('│') {
                                let gutter = left.trim();
                                if !gutter.is_empty() && gutter.chars().all(|c| c.is_ascii_digit())
                                {
                                    // `<lineNo> │ <source>` echoed source line.
                                    source_line_count += 1;
                                } else if gutter.is_empty() {
                                    // `│ <content>`: a pointer line is spaces
                                    // then `⌃`/`⌄` glyphs only (the `│ `
                                    // separator is the first char of `right`).
                                    let pointer = right.strip_prefix(' ').unwrap_or(right);
                                    let trimmed = pointer.trim();
                                    if !trimmed.is_empty()
                                        && trimmed.chars().all(|c| c == '⌃' || c == '⌄')
                                    {
                                        // Bottom pointer for single-line spans
                                        // repeats carets past spaces; for
                                        // multi-line spans it is carets only.
                                        if !trimmed.is_empty() {
                                            bottom_pointer = Some(trimmed.chars().count());
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let (end_line, end_column) = match (line_no, column) {
                        (Some(l), Some(c)) => {
                            if source_line_count > 1 {
                                (
                                    Some(l + (source_line_count as u32).saturating_sub(1)),
                                    Some(bottom_pointer.unwrap_or(1).max(1) as u32),
                                )
                            } else {
                                (Some(l), Some(c + bottom_pointer.unwrap_or(1).max(1) as u32))
                            }
                        }
                        (Some(l), None) => (Some(l), None),
                        _ => (None, None),
                    };
                    let official_id = official_id_for_message(&message);
                    out.push(ForwardedDiagnostic {
                        severity,
                        message,
                        file,
                        line: line_no,
                        column,
                        end_line,
                        end_column,
                        official_id,
                    });
                    continue;
                }
                None => {
                    skipped += 1;
                    continue;
                }
            }
        }
        // Shape 3: global problem, severity token directly at line start.
        // (`trim_start` would also swallow snippet lines; the official global
        // form is unprefixed, so match without trimming.)
        if let Some((severity, message)) = header(line) {
            let official_id = official_id_for_message(&message);
            out.push(ForwardedDiagnostic {
                severity,
                message,
                file: None,
                line: None,
                column: None,
                end_line: None,
                end_column: None,
                official_id,
            });
            continue;
        }
        skipped += 1;
    }
    (out, skipped)
}

/// "Given command + output → diagnostics" entry (brief wording). The command
/// is carried through unchanged: 0.15.0 renders diagnostics identically for
/// every command, so the parse is command-independent today.
pub fn forward_for_command(command: &str, cli_output: &str) -> Vec<ForwardedDiagnostic> {
    let _ = command;
    forward_diagnostics(cli_output)
}

/// `ERROR: msg` / `WARNING: msg` / `WEAK WARNING: msg` → (severity, message).
/// Longest tokens first so `WEAK WARNING` is not read as `WARNING`.
fn header(rest: &str) -> Option<(Severity3, String)> {
    let (severity, msg) = if let Some(m) = rest.strip_prefix("WEAK WARNING: ") {
        (Severity3::WeakWarning, m)
    } else if let Some(m) = rest.strip_prefix("WARNING: ") {
        (Severity3::Warning, m)
    } else {
        (Severity3::Error, rest.strip_prefix("ERROR: ")?)
    };
    Some((severity, msg.trim_end().to_string()))
}

/// `project.yaml:2:3 (shared)` or `project.yaml` (no range) →
/// (file, 0-based line, 0-based column). The optional ` (<module>)` suffix is
/// dropped. `\\` in paths is normalized to `/`.
fn parse_location(loc: &str) -> (Option<String>, Option<u32>, Option<u32>) {
    let body = loc.split(" (").next().unwrap_or(loc).trim_end();
    if body.is_empty() {
        return (None, None, None);
    }
    let path_part = match body.rsplit_once(':') {
        // `path:line:col` — but a path that itself contains a colon (absolute
        // Windows path) must survive: split from the right and require both
        // trailing numbers, otherwise treat the whole body as a bare path.
        Some((head, tail))
            if let Some((mid, line_str)) = head.rsplit_once(':')
                && let (Ok(line_no), Ok(col)) = (line_str.parse::<u32>(), tail.parse::<u32>()) =>
        {
            return (
                Some(mid.replace('\\', "/")),
                Some(line_no.saturating_sub(1)),
                Some(col.saturating_sub(1)),
            );
        }
        _ => body,
    };
    // Path without a range (FileBuildProblemSource without span).
    (Some(path_part.replace('\\', "/")), None, None)
}

/// Map a printed CLI message to the official diagnostic ID enum name.
///
/// Evidence: message wording is copied from the official bundle strings in
/// `_ref_official-plugin/decompiled/amper/messages/SchemaBundle.properties`
/// (and `FrontendDiagnosticId.kt` / `TreeDiagnosticId.kt` /
/// `ProjectDiagnosticId.kt` / `PluginDiagnosticId.kt` pairs), plus the
/// messageKey↔diagnosticId assignments in `_ref_kotlin-toolchain/sources/
/// frontend/schema/src` (e.g. `completeTree.kt` ProductNotDefined for
/// `product.not.defined.empty`, `parseVariant.kt` WrongDependencyFormat,
/// `StandaloneAmperProjectContext.kt` ProjectDiagnosticId entries,
/// `MissingPropertiesProblem.kt` NoValueForRequiredProperty).
///
/// The table is prefix/contains based on the message text because the CLI
/// renders only the message, never the diagnostic ID. Unmapped messages keep
/// the plugin-local `cli-forward` code.
pub fn official_id_for_message(message: &str) -> Option<&'static str> {
    let m = message.trim();
    let starts = |p: &str| m.starts_with(p);
    let contains = |p: &str| m.contains(p);

    // ---- FrontendDiagnosticId: product / project / schema checks ----
    if starts("Unknown property `") {
        return Some(if contains(" (inferred type ") {
            "UnknownPropertyInUserControlledType"
        } else {
            "UnknownProperty"
        });
    }
    if starts("Product type definition is missing") {
        return Some("ProductNotDefined");
    }
    if starts("Product platforms list should not be empty") {
        return Some("ProductPlatformsShouldNotBeEmpty");
    }
    if starts("Product type `") {
        if contains("should have its platforms declared explicitly") {
            return Some("ProductTypeHasNoDefaultPlatforms");
        }
        if contains("does not support platform") {
            return Some("ProductTypeDoesNotSupportPlatform");
        }
        if contains("was renamed to `kmp/lib`") {
            return Some("ObsoleteLibProductType");
        }
    }
    if starts("Unknown qualifier: ") {
        return Some("UnknownQualifiers");
    }
    if starts("Setting `") || starts("Settings ") {
        if contains("doesn't have any effect")
            || contains("cannot be applied to product type")
            || contains("can only be used without any @platform qualifier")
        {
            return Some("IncorrectSettingsSection");
        }
    }
    if starts("Compose version is specified, but Compose is disabled") {
        return Some("ComposeVersionWithoutCompose");
    }
    if starts("Compose hot reload version should be consistent") {
        return Some("ComposeHotReloadVersionMismatch");
    }
    if starts("A custom kotlinx.serialization version is specified") {
        return Some("SerializationVersionWithoutSerialization");
    }
    if starts("Unsupported Kotlin compiler version") {
        return Some("KotlinCompilerVersionTooLow");
    }
    if starts("Invalid Kotlin compiler version") {
        return Some("InvalidKotlinCompilerVersion");
    }
    if starts("Unsupported JDK version") {
        return Some("JdkVersionTooLow");
    }
    if starts("Kotlin compiler version `") && contains("supports JVM target up to") {
        return Some("KotlinVersionDoesNotSupportJvmTarget");
    }
    if starts("Android signing enabled, but `") || starts("Signing is enabled but the `") {
        return Some("SigningEnabledWithoutPropertiesFile");
    }
    if starts("Keystore file `") && contains("does not exist") {
        return Some("KeystoreFileDoesNotExist");
    }
    if starts("Properties file `") && contains("does not contain key") {
        return Some("KeystorePropertiesDoesNotContainKey");
    }
    if starts("Property value is mandatory for") {
        return Some("MandatoryFieldInPropertiesFileMustBePresent");
    }
    if starts("Credentials file `") {
        if contains("does not exist") {
            return Some("CredentialsFileDoesNotExist");
        }
        if contains("does not have the key") {
            return Some("CredentialsFileDoesNotHaveKey");
        }
    }
    if starts("Template names should have a `.module-template.yaml` suffix") {
        return Some("TemplateNameWithoutPostfix");
    }
    if starts("Template application loop detected") {
        return Some("TemplateApplicationLoop");
    }
    if starts("Module layout `maven-like` is only supported") {
        return Some("UnsupportedLayout");
    }
    if starts("Cannot find module file in `") {
        return Some("UnresolvedModuleDeclaration");
    }
    if starts("Cannot find template file `") {
        return Some("UnresolvedTemplate");
    }
    if starts("No catalog value for the key `") {
        return Some("NoCatalogValue");
    }
    if starts("Module `") && contains("does not support compiling to platforms") {
        return Some("ModuleDependencyDoesntHaveNeededPlatforms");
    }
    if starts("Module `") && contains("cannot depend on itself") {
        return Some("ModuleDependencySelfProblem");
    }
    if starts("Module `") && contains("uses JVM release") && contains("but depends on module") {
        return Some("JvmReleaseTooLowForDependency");
    }
    if starts("Module dependencies loop detected") {
        return Some("ModuleDependencyLoopProblem");
    }
    if starts("Module `") && contains("is configured for publishing but depends on module") {
        return Some("PublishingSettingsMissingInDependencies");
    }
    if starts("Version `") && contains("taken from BOM is overridden") {
        return Some("DependencyVersionIsOverridden");
    }
    if starts("Declared version `") && contains("is overridden") {
        return Some("DependencyVersionIsOverridden");
    }
    if starts("Maven Central publishing is enabled, but publishing itself is disabled") {
        return Some("MavenCentralPublishingEnabledButPublishingDisabled");
    }
    if starts("The following properties are unset, but required for Maven Central publication") {
        return Some("RequiredPropertiesMissingForMavenCentralPublication");
    }
    if starts("Maven Central requires publishing sources") {
        return Some("SourcesJarIsRequiredForMavenCentralPublication");
    }
    if starts("Maven Central requires artifact signatures") {
        return Some("SigningIsRequiredForMavenCentralPublication");
    }
    if starts("Unknown plugin ID `") {
        return Some("UnknownPluginId");
    }
    if starts("SwiftPM dependency ") && contains("in non-Apple platform") {
        return Some("SwiftPMDependencyInNonApplePlatform");
    }
    if starts("Local Swift package `") && contains("cannot be published") {
        return Some("LocalSwiftPackageInRemotePublication");
    }
    if starts("Local Swift package `") && contains("is located outside the project") {
        return Some("LocalSwiftPackageOutsideProject");
    }
    if starts("Test-only SwiftPM dependencies are not supported") {
        return Some("TestOnlySwiftPMDependency");
    }
    if starts("Version for `") && contains("should be at least `minSdk`") {
        return Some("AndroidVersionShouldBeAtLeastMinSdk");
    }
    if starts("Android version ") && contains("is too old") {
        return Some("AndroidVersionTooOld");
    }
    if starts("Android applications require setting `android.applicationId`") {
        return Some("AndroidApplicationIdMissing");
    }
    if starts("Android setting `") && contains("cannot be set to null") {
        return Some("AndroidSettingCannotBeNull");
    }
    if starts("Java incremental compilation requires JDK ") {
        return Some("JavaIncrementalCompilationRequiresJava16");
    }
    if starts("The `") && contains("JDK distribution requires a license") {
        return Some("JdkDistributionRequiresLicense");
    }
    if starts("Incremental compilation of Kotlin sources may behave incorrectly") {
        return Some("KotlinIncrementalCompilationMayBehaveIncorrectly");
    }
    if starts("This module is not Kotlin Multiplatform") {
        return Some("NotifyKlibsIoRequiresMultiplatform");
    }

    // ---- ProjectDiagnosticId ----
    if starts("It is recommended to sort the `modules` list") {
        return Some("ModuleListShouldBeSorted");
    }
    if starts("Glob pattern") && contains("doesn't match any Kotlin module directory") {
        return Some("GlobMatchesNothing");
    }
    if starts("Unsupported `**` in module glob pattern") {
        return Some("DoubleStarNotSupportedInGlobs");
    }
    if starts("Invalid glob pattern `") {
        return Some("InvalidGlobPattern");
    }
    if starts("Project has no modules") {
        return Some("ProjectHasNoModules");
    }
    if starts("Directory `") && contains("doesn't contain a Kotlin module file") {
        return Some("ModuleDirectoryHasNoModuleFile");
    }
    if starts("Directory `") && contains("is not under the project root") {
        return Some("ModuleDirectoryIsNotUnderRoot");
    }
    if starts("The root module is included by default") {
        return Some("ModuleRootIsIncludedByDefault");
    }
    if starts("`") && m.ends_with("is not a directory") {
        return Some("ModuleReferenceIsNotDirectory");
    }
    if starts("Plugin module `") && contains("is not found") {
        return Some("PluginDependencyNotFound");
    }
    if starts("Plugin module `") && contains("is not included in the project") {
        return Some("PluginDependencyNotIncludedAsModule");
    }

    // ---- TreeDiagnosticId ----
    if starts("Maven coordinates") {
        if contains("should not contain line breaks") {
            return Some("MavenCoordinatesHaveLineBreak");
        }
        if contains("parts ending with dots") {
            return Some("MavenCoordinatesHavePartEndingWithDot");
        }
        if contains("should not contain slashes") {
            return Some("MavenCoordinatesHaveSlash");
        }
        if contains("should not contain spaces") {
            return Some("MavenCoordinatesHaveSpace");
        }
        if contains("should contain at least two parts") {
            return Some("MavenCoordinatesHaveTooFewParts");
        }
        if contains("should contain at most four parts") {
            return Some("MavenCoordinatesHaveTooManyParts");
        }
        if contains("should be valid FS paths") {
            return Some("MavenCoordinatesShouldBuildValidPath");
        }
    }
    if starts("Maven classifiers are currently not supported") {
        return Some("MavenClassifiersAreNotSupported");
    }
    if starts("Unknown value `") && contains(". Expected one of:") {
        return Some("UnknownEnumValue");
    }
    if starts("Blank value is unexpected here") {
        return Some("BlankValueNotAllowed");
    }
    if starts("No value for required propert") {
        return Some("NoValueForRequiredProperty");
    }
    if starts("Expected a value: `") {
        return Some("MissingValue");
    }
    if starts("Expected: ") {
        return Some("UnexpectedValue");
    }
    if starts("Expected `") && contains("`, but got `") {
        return Some("TypeMismatch");
    }
    if starts("Expected a mapping key") {
        return Some("MappingKeyIsMissing");
    }
    if starts("Expected a key-value pair, but got") {
        return Some("ExpectedKeyValue");
    }
    if starts("Expected a single key-value pair") {
        return Some("ExpectedSingleKeyValuePair");
    }
    if starts("Wrong dependency syntax.") {
        return Some("WrongDependencyFormat");
    }
    if starts("BOM dependency is not supported here") {
        return Some("BomIsNotSupported");
    }
    if starts("Dependencies on local modules are not supported here") {
        return Some("LocalDependenciesAreNotSupported");
    }
    if starts("Dependency coordinates `") && contains("contain Gradle-specific functions") {
        return Some("CoordinatesInGradleFormat");
    }
    if starts("YAML anchors/aliases are not supported") {
        return Some("AliasesAreNotSupported");
    }
    if starts("Multiple YAML documents are not supported") {
        return Some("MultipleYAMLDocumentsAreNotSupported");
    }
    if starts("Secondary (`!!`) YAML type tags are not supported")
        || starts("Unexpected custom YAML type tag")
    {
        return Some("TagsAreNotSupported");
    }
    if starts("Unexpected compound key") {
        return Some("CompoundKeysAreNotSupported");
    }
    if starts("`null` value is unexpected here") {
        return Some("UnexpectedNull");
    }
    if starts("The value of type `") && contains("cannot be assigned to the type") {
        return Some("ReferenceHasUnexpectedType");
    }
    if starts("The value of type `") && contains("cannot be used in string interpolation") {
        return Some("ReferenceCannotBeUsedInStringInterpolation");
    }
    if starts("Value of type \"") && contains("doesn't support string interpolation") {
        return Some("TypeDoesNotSupportInterpolation");
    }
    if starts("References are not yet supported in the mapping keys") {
        return Some("ReferencesAreNotSupportedInKeys");
    }
    if starts("References are not yet supported in this file") {
        return Some("ReferencesAreNotSupported");
    }
    if starts("Test-only SwiftPM ") {
        return Some("TestOnlySwiftPMDependency");
    }
    if starts("Empty reference path element") {
        return Some("ReferenceSegmentIsEmpty");
    }
    if starts("Empty reference") {
        return Some("ReferenceIsEmpty");
    }
    if starts("Missing closing brace `}` for the reference") {
        return Some("ReferenceMissesClosingBrace");
    }
    if starts("Nesting references is not supported") {
        return Some("NestedReferencesAreNotSupported");
    }
    if starts("Reference loop(s) detected") {
        return Some("ReferenceResolutionLoop");
    }
    if starts("Referencing `") && contains("is not allowed") {
        return Some("NonReferenceableElement");
    }
    if starts("Unable to find reference's starting element") {
        return Some("ReferenceResolutionRootNotFound");
    }
    if starts("Unable to resolve `") {
        if contains("no such key/property") || contains("no such property") {
            return Some("UnresolvedReference");
        }
        if contains("on a non-mapping type") || contains("on a non-object type") {
            return Some("ReferenceSegmentIsNotMapping");
        }
    }
    if starts("Accessing properties/keys on the nullable type") {
        return Some("ReferenceMemberAccessOnNullable");
    }
    if starts("Multiple qualifiers are not supported yet") {
        return Some("MultipleQualifiersAreNotSupported");
    }
    if starts("Wrong scoped dependency syntax") {
        return Some("WrongDependencyFormat");
    }
    if starts("Expected a valid XML object for `PlexusConfiguration`") {
        return Some("InvalidXmlForPlexusConfiguration");
    }

    // ---- PluginDiagnosticId ----
    if starts("Multiple checks have the same name") {
        return Some("ConflictingCheckNames");
    }
    if starts("Multiple commands have the same name") {
        return Some("ConflictingCommandNames");
    }
    if starts("Plugin id must be unique") {
        return Some("PluginDuplicateId");
    }
    if starts("`plugin.yaml` file is missing in the plugin's module directory") {
        return Some("PluginYamlMissing");
    }
    if starts("Plugin doesn't register any tasks") {
        return Some("PluginDoesntRegisterAnyTasks");
    }
    if starts("Plugin `") && contains("is not enabled, but has some explicit configuration") {
        return Some("PluginNotEnabledButConfigured");
    }
    if starts("Unexpected product type for plugin") {
        return Some("UnexpectedPluginProductType");
    }
    if starts("Task dependency loop detected") {
        return Some("TaskDependencyLoop");
    }
    if starts("Output path `") && contains("is declared to be produced by multiple tasks") {
        return Some("TaskOutputProducedByMultipleTasks");
    }
    if starts("The `directory` path `") && contains("must be an `@Output`") {
        return Some("UndeclaredGeneratedDirectoryOutput");
    }
    if starts("Input path `") && contains("is located in the build directory but is not produced") {
        return Some("UnproducedInputInBuildDirectory");
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- fixtures copied from ground-truth-cli.md (0.15.0 real output on
    // dsm_mobile) + the exact renderer format of RichTerminalProblemReporter
    // (boxed shape, 1-based locations, `│` gutters) ----

    /// show modules on dsm_mobile: a WEAK WARNING pointing at project.yaml:2:3
    /// (message text = official, ProjectFileTest.kt:96).
    fn fixture_show_modules() -> String {
        [
            "    ╭─ WEAK WARNING: It is recommended to sort the `modules` list alphabetically.",
            "    │ This reduces the chance of Git conflicts and makes it easier to visually",
            "    │ locate a module in the list.",
            "    │ → project.yaml:2:3",
            "    │",
            "  2 │   - //androidApp",
            "    │    ⌄",
            "    ╰─",
            "    ╭─ WARNING: Signing is enabled but the `keystore.properties` file doesn't exist",
            "    │ → androidApp\\module.yaml:23:14 (androidApp)",
            "    │",
            " 23 │ signing:",
            "    │     ⌃",
            "    ╰─",
            "Name            Type         Short description",
            "androidApp      android/app  ",
            "shared          kmp/lib      ",
        ]
        .join("\n")
    }

    /// `kotlin show checks -m nonexistent` (exit 1): a global ERROR line.
    fn fixture_global_error() -> String {
        "ERROR: Couldn't find module(s) named: nonexistent\n".to_string()
    }

    #[test]
    fn parses_weak_warning_with_range_and_wrapped_message() {
        let (out, skipped) = forward_diagnostics_with_skipped(&fixture_show_modules());
        assert_eq!(out.len(), 2);
        let w = &out[0];
        assert_eq!(w.severity, Severity3::WeakWarning);
        assert_eq!(
            w.message,
            "It is recommended to sort the `modules` list alphabetically. This reduces the chance of Git conflicts and makes it easier to visually locate a module in the list."
        );
        assert_eq!(w.file.as_deref(), Some("project.yaml"));
        // CLI 1-based 2:3 → 0-based (1, 2).
        assert_eq!(w.line, Some(1));
        assert_eq!(w.column, Some(2));
        assert_eq!(w.official_id, Some("ModuleListShouldBeSorted"));
        // Table rows after the boxes are not diagnostics; box-internal
        // structural lines (echoed source, carets, gutters) are consumed
        // with their box and never counted.
        assert_eq!(skipped, 3, "the three trailing table rows");
    }

    #[test]
    fn parses_warning_with_module_suffix_and_windows_path() {
        let (out, _) = forward_diagnostics_with_skipped(&fixture_show_modules());
        let w = &out[1];
        assert_eq!(w.severity, Severity3::Warning);
        assert_eq!(w.file.as_deref(), Some("androidApp/module.yaml"));
        assert_eq!(w.line, Some(22));
        assert_eq!(w.column, Some(13));
        assert_eq!(w.official_id, Some("SigningEnabledWithoutPropertiesFile"));
    }

    #[test]
    fn parses_global_error_without_file() {
        let out = forward_diagnostics(&fixture_global_error());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].severity, Severity3::Error);
        assert_eq!(out[0].message, "Couldn't find module(s) named: nonexistent");
        assert_eq!(out[0].file, None);
        assert_eq!(out[0].line, None);
        assert_eq!(out[0].official_id, None);
    }

    #[test]
    fn file_problem_without_range_has_no_line() {
        let text = concat!(
            "    ╭─ WARNING: Glob pattern doesn't match any Kotlin module directory\n",
            "    │ → project.yaml\n",
        );
        let out = forward_diagnostics(text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].file.as_deref(), Some("project.yaml"));
        assert_eq!(out[0].line, None);
        assert_eq!(out[0].column, None);
        assert_eq!(out[0].end_line, None);
        assert_eq!(out[0].end_column, None);
        assert_eq!(out[0].official_id, Some("GlobMatchesNothing"));
    }

    /// F7: single-line pointer carets define the span width (end column).
    #[test]
    fn single_line_pointer_gives_value_span_end() {
        let text = [
            "    ╭─ WARNING: Unknown property `foo`",
            "    │ → module.yaml:3:9 (app)",
            "    │",
            "  3 │   foo: bar",
            "    │         ⌃⌃⌃⌃⌃",
            "    ╰─",
        ]
        .join("\n");
        let out = forward_diagnostics(&text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].line, Some(2));
        assert_eq!(out[0].column, Some(8));
        assert_eq!(out[0].end_line, Some(2));
        assert_eq!(out[0].end_column, Some(13));
        assert_eq!(out[0].official_id, Some("UnknownProperty"));
    }

    /// F7: multi-line snippet uses the top pointer + bottom pointer; the end
    /// line is the last snippet line and end column is the bottom caret count.
    #[test]
    fn multiline_pointer_gives_end_line_and_column() {
        let text = [
            "    ╭─ WEAK WARNING: It is recommended to sort the `modules` list alphabetically.",
            "    │ → project.yaml:2:3",
            "    │",
            "    │   ⌄⌄⌄⌄⌄⌄",
            "  1 │ modules:",
            "  2 │   - b",
            "    │ ⌃⌃⌃⌃",
            "    ╰─",
        ]
        .join("\n");
        let out = forward_diagnostics(&text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].line, Some(1));
        assert_eq!(out[0].column, Some(2));
        assert_eq!(out[0].end_line, Some(2));
        assert_eq!(out[0].end_column, Some(4));
        assert_eq!(out[0].official_id, Some("ModuleListShouldBeSorted"));
    }

    #[test]
    fn unknown_format_is_dropped_and_counted_not_crash() {
        let text = "just some random text\n[WARN] alien future format\nName Type\n";
        let (out, skipped) = forward_diagnostics_with_skipped(text);
        assert!(out.is_empty());
        assert_eq!(skipped, 3);
        assert!(forward_diagnostics("").is_empty());
    }

    #[test]
    fn recognized_diagnostic_amid_unknown_noise_still_parses() {
        let text = "┌ build output noise ┐\nERROR: Couldn't find module(s) named: x\nmore noise\n";
        let (out, skipped) = forward_diagnostics_with_skipped(text);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].message, "Couldn't find module(s) named: x");
        assert_eq!(skipped, 2);
    }

    #[test]
    fn forward_for_command_matches_command_independent_parse() {
        let f = fixture_global_error();
        assert_eq!(
            forward_for_command("show checks", &f),
            forward_diagnostics(&f)
        );
        assert_eq!(forward_for_command("build", &f).len(), 1);
    }

    /// Snapshot matrix: official message wording → official DiagnosticId.
    #[test]
    fn official_id_mapping_snapshot() {
        let cases: &[(&str, Option<&str>)] = &[
            ("Unknown property `foo`", Some("UnknownProperty")),
            (
                "Unknown property `foo` (inferred type `string`) in `Settings`",
                Some("UnknownPropertyInUserControlledType"),
            ),
            (
                "Product type definition is missing. Define a product using a `product:` declaration.",
                Some("ProductNotDefined"),
            ),
            (
                "Product platforms list should not be empty.",
                Some("ProductPlatformsShouldNotBeEmpty"),
            ),
            (
                "Product type `kmp/lib` should have its platforms declared explicitly like that:",
                Some("ProductTypeHasNoDefaultPlatforms"),
            ),
            (
                "Product type `android/app` does not support platform `jvm`.",
                Some("ProductTypeDoesNotSupportPlatform"),
            ),
            (
                "It is recommended to sort the `modules` list alphabetically. This reduces the chance of Git conflicts.",
                Some("ModuleListShouldBeSorted"),
            ),
            (
                "Glob pattern `glob-*` doesn't match any Kotlin module directory under the project root",
                Some("GlobMatchesNothing"),
            ),
            (
                "Directory `app` doesn't contain a Kotlin module file",
                Some("ModuleDirectoryHasNoModuleFile"),
            ),
            (
                "Cannot find module file in `//missing`",
                Some("UnresolvedModuleDeclaration"),
            ),
            (
                "Cannot find template file `//templates/x.module-template.yaml`",
                Some("UnresolvedTemplate"),
            ),
            ("No catalog value for the key `foo`", Some("NoCatalogValue")),
            (
                "Module `shared` does not support compiling to platforms [ios]",
                Some("ModuleDependencyDoesntHaveNeededPlatforms"),
            ),
            (
                "Module dependencies loop detected: `a` -> `b` -> `a`",
                Some("ModuleDependencyLoopProblem"),
            ),
            (
                "Maven coordinates `a` should contain at least two parts separated by `:`, but got `1`",
                Some("MavenCoordinatesHaveTooFewParts"),
            ),
            (
                "Maven coordinates `a:b:c:d:e` should contain at most four parts separated by `:`, but got `5`",
                Some("MavenCoordinatesHaveTooManyParts"),
            ),
            (
                "Maven coordinates should not contain spaces",
                Some("MavenCoordinatesHaveSpace"),
            ),
            (
                "Maven coordinates should not contain slashes",
                Some("MavenCoordinatesHaveSlash"),
            ),
            (
                "Maven coordinates should not contain parts ending with dots",
                Some("MavenCoordinatesHavePartEndingWithDot"),
            ),
            (
                "Unknown value `foo`. Expected one of: `a`, `b`",
                Some("UnknownEnumValue"),
            ),
            (
                "Blank value is unexpected here",
                Some("BlankValueNotAllowed"),
            ),
            (
                "No value for required property `url`.",
                Some("NoValueForRequiredProperty"),
            ),
            ("Expected a value: `ProductType`", Some("MissingValue")),
            ("Expected: integer", Some("UnexpectedValue")),
            (
                "Expected `string`, but got `mapping {}`",
                Some("TypeMismatch"),
            ),
            (
                "Wrong dependency syntax. Possible syntax includes: ...",
                Some("WrongDependencyFormat"),
            ),
            (
                "BOM dependency is not supported here",
                Some("BomIsNotSupported"),
            ),
            (
                "Dependencies on local modules are not supported here",
                Some("LocalDependenciesAreNotSupported"),
            ),
            (
                "Maven classifiers are currently not supported",
                Some("MavenClassifiersAreNotSupported"),
            ),
            (
                "Dependency coordinates `foo:bar:1.0` contain Gradle-specific functions.",
                Some("CoordinatesInGradleFormat"),
            ),
            ("Empty reference", Some("ReferenceIsEmpty")),
            (
                "Empty reference path element",
                Some("ReferenceSegmentIsEmpty"),
            ),
            (
                "Multiple qualifiers are not supported yet",
                Some("MultipleQualifiersAreNotSupported"),
            ),
            (
                "References are not yet supported in the mapping keys. The string is interpreted literally",
                Some("ReferencesAreNotSupportedInKeys"),
            ),
            (
                "References are not yet supported in this file. The string is interpreted literally",
                Some("ReferencesAreNotSupported"),
            ),
            (
                "Value of type \"integer\" doesn't support string interpolation",
                Some("TypeDoesNotSupportInterpolation"),
            ),
            (
                "Test-only SwiftPM dependencies are not supported yet. Please move SwiftPM dependency to `dependencies`.",
                Some("TestOnlySwiftPMDependency"),
            ),
            (
                "Unsupported Kotlin compiler version `1.0`. Should be at least `2.0`.",
                Some("KotlinCompilerVersionTooLow"),
            ),
            (
                "Kotlin compiler version `1.0` supports JVM target up to 8, but this module targets 21 (the default).",
                Some("KotlinVersionDoesNotSupportJvmTarget"),
            ),
            (
                "Android signing enabled, but `keystore.properties` does not exist",
                Some("SigningEnabledWithoutPropertiesFile"),
            ),
            (
                "Signing is enabled but the `keystore.properties` file doesn't exist",
                Some("SigningEnabledWithoutPropertiesFile"),
            ),
            (
                "Keystore file `a.jks` does not exist",
                Some("KeystoreFileDoesNotExist"),
            ),
            (
                "Plugin `foo` is not enabled, but has some explicit configuration.",
                Some("PluginNotEnabledButConfigured"),
            ),
            (
                "Plugin doesn't register any tasks, so it will have no effect when enabled",
                Some("PluginDoesntRegisterAnyTasks"),
            ),
            (
                "`plugin.yaml` file is missing in the plugin's module directory, so it will have no effect when enabled",
                Some("PluginYamlMissing"),
            ),
            ("Couldn't find module(s) named: nonexistent", None),
        ];
        for (message, expected) in cases {
            assert_eq!(
                official_id_for_message(message),
                *expected,
                "message: {message}"
            );
        }
    }
}
