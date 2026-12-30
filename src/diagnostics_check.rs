//! Structural checks for `module.yaml` / `project.yaml` (Task 4, revised P10-D4;
//! batch B2 offline diagnostics family, 2026-12-20).
//!
//! These are OFFLINE rules aligned with the official JetBrains plugin / CLI
//! diagnostics. Every rule's trigger condition and message wording is
//! evidence-backed: CLI sources (frontend/schema + frontend-api tree readers)
//! and the decompiled official plugin (`SchemaBundle.properties`), per-rule
//! comments name the source. Rules whose official trigger is not verifiable
//! offline are NOT implemented — see the DESCOPE notes block.
//!
//! Batch B2 families: schema-driven scalar validation (UnknownEnumValue /
//! UnexpectedValue / TypeMismatch / UnexpectedNull), UnknownQualifiers,
//! reference `${}` syntax, deprecated/obsolete declarations
//! (ObsoleteLibProductType, DeprecatedEnumValue for layout), UnsupportedLayout,
//! Compose/Serialization version-without-feature, Android applicationId
//! checks, the official Maven coordinate classification, template apply-chain
//! rules (UnresolvedTemplate / TemplateApplicationLoop), module self-dependency,
//! the alias family, and the project.yaml module-list family
//! (ModuleListShouldBeSorted / glob + path syntax / fs-backed module-dir
//! checks).
//!
//! Rules and official counterparts (see `official_id`):
//! - unknown top-level key → Warning (offline; official is model-level
//!   UnknownProperty / UnknownQualifiers — kept offline-simplified)
//! - `product` missing (module.yaml only) → Error (official: ProductNotDefined)
//! - `product.type` illegal value → Error (value-level range, D4-3)
//! - blank `product:` / `type:` value → Error (official: BlankValueNotAllowed)
//! - `product.type` kmp/lib (alias `lib`) without `platforms` → Warning
//!   (official: ProductPlatformsShouldNotBeEmpty /
//!   ProductTypeHasNoDefaultPlatforms)
//! - dependencies item that is neither a `$catalog.`/`$libs.` reference, a `module:` ref,
//!   nor a legal Maven coordinate / official shorthand → Warning (offline;
//!   official has no syntax whitelist — see D4-7)
//!
//! Ranges: key-level diagnostics cover the whole line; value-level
//! diagnostics (product type, blank values) cover exactly the value columns
//! (0-based line + UTF-16 columns as required by LSP consumers).

use crate::completion::normalize_schema_path;
use crate::schema_data::{self, Kind, SchemaFile};
use crate::schema_keys::product_types;
use openidea_plugin::{Diagnostic, Position, Range, Severity};

/// Host file reader used by the chain-aware rules (absolute `/` paths).
pub type ReadFileFn<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Host path-kind probe (`Project::stat`), `None` = unavailable.
pub type StatFn<'a> = &'a dyn Fn(&str) -> Option<openidea_plugin::FileKind>;

/// Source-folder presence probe for AmperEmptyModuleInspection.
pub type SourceFolderFn<'a> = &'a dyn Fn(&[String]) -> bool;

/// Host project file glob (`Project::find_files`), project-relative paths.
pub type FindFilesFn<'a> = &'a dyn Fn(&str, u32) -> Vec<String>;

/// Official coordinate validation result: fatal problems + the non-fatal
/// classifier warning.
pub type CoordinateProblems = (Vec<(&'static str, String)>, Option<(&'static str, String)>);

/// Official three-tier diagnostic severity (D4-2).
///
/// The official editor/CLI model uses ERROR / WARNING / WEAK_WARNING
/// (`ProblemHighlightType`); the SDK `Severity` enum only offers
/// Error/Warning/Info/Hint and has no weak-warning tier. Offline diagnostics
/// are expressed in this enum and lowered through [`Severity3::to_sdk`]; the
/// future CLI-forwarding pipeline reuses the same mapping so forwarded
/// official WEAK WARNINGs are never silently promoted or dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity3 {
    Error,
    Warning,
    WeakWarning,
}

impl Severity3 {
    /// Lowering to the SDK tier: WEAK_WARNING maps to `Severity::Info`
    /// (weaker than Warning, still user-visible; matches LSP 3.x severity
    /// semantics where no dedicated weak tier exists).
    pub fn to_sdk(self) -> Severity {
        match self {
            Severity3::Error => Severity::Error,
            Severity3::Warning => Severity::Warning,
            Severity3::WeakWarning => Severity::Info,
        }
    }
}

/// Offline check code → official `FrontendDiagnosticId`, where the semantics
/// are genuinely aligned (P10-D4). `None` = offline-only rule without a
/// direct official counterpart (e.g. `unknown-key`, `bad-dependency`,
/// `invalid-product-type`).
pub fn official_id(code: &str) -> Option<&'static str> {
    match code {
        // Official completeTree.kt reports the missing top-level `product`
        // as FrontendDiagnosticId.ProductNotDefined with messageKey
        // "product.not.defined.empty" (not the MissingPropertiesProblem
        // class, which is not a DiagnosticId enum entry).
        "missing-product" => Some("ProductNotDefined"),
        "blank-value" => Some("BlankValueNotAllowed"),
        "product-platforms-missing" => Some("ProductPlatformsShouldNotBeEmpty"),
        // D4-6: unknown-key (top-level and nested) is aligned with the
        // official model-level UnknownProperty semantics.
        "unknown-key" => Some("UnknownProperty"),
        // These three rules mirror official LocalInspectionTools (official
        // inspection shortNames; they have no FrontendDiagnosticId enum entry):
        // AmperCanConvertToCatalogVersion / AmperEmptyModuleInspection /
        // AmperModuleNotInProject (plugin.xml:239,241,243; all WARNING).
        "can-convert-to-catalog-version" => Some("AmperCanConvertToCatalogVersion"),
        "empty-module" => Some("AmperEmptyModuleInspection"),
        "module-not-in-project" => Some("AmperModuleNotInProject"),
        // Batch B2 offline diagnostics family.
        code if b2_official_id(code).is_some() => b2_official_id(code),
        // Batch F plugin.yaml rules (pluginschema::official_id): shared so a
        // future CLI-forwarded plugin diagnostic keeps its official ID.
        _ => crate::pluginschema::official_id(code),
    }
}

// ---- Batch B2: official ID mappings for the offline diagnostics family ----
//
// Every code below is aligned 1:1 with an official DiagnosticId enum entry,
// with trigger semantics verified against the CLI sources
// (C:/Users/develop/Desktop/workspaces/amper/sources — frontend/schema +
// frontend-api) and the decompiled official plugin
// (`_ref_official-plugin/decompiled/amper/...`, SchemaBundle.properties
// wording). Rules whose official trigger is NOT verifiable offline are NOT
// implemented (see the per-rule comments below and the PR description).

/// Official DiagnosticId aligned batch-B2 codes.
///
/// Legend: the evidence note names the source that pins both the trigger
/// and the message wording (messages are rendered from the bundle strings,
/// not free-handed).
const B2_OFFICIAL_IDS: &[(&str, &str)] = &[
    // TreeDiagnosticId: schema-driven scalar validation
    // (parseScalars.kt parseEnum/parseScalar, parseNode.kt null handling).
    ("unknown-enum-value", "UnknownEnumValue"),
    ("unexpected-value", "UnexpectedValue"),
    ("type-mismatch", "TypeMismatch"),
    ("unexpected-null", "UnexpectedNull"),
    // FrontendDiagnosticId.UnknownQualifiers: UnknownQualifiers.kt —
    // qualifier must be a Platform schemaValue or a declared alias.
    ("unknown-qualifier", "UnknownQualifiers"),
    // FrontendDiagnosticId: ObsoleteLibProductTypeDiagnosticsFactory —
    // fires on product.type == "lib" (decompiled productType.kt marks LIB
    // @Deprecated("Renamed to KMP_LIB (kmp/lib)"), Warning level).
    ("obsolete-lib-product-type", "ObsoleteLibProductType"),
    // TreeDiagnosticId.DeprecatedEnumValue: DeprecatedEnumValueProblem —
    // @DeprecatedSchema enum entries (AmperLayout.AMPER, isError=true).
    ("deprecated-enum-value", "DeprecatedEnumValue"),
    // FrontendDiagnosticId.UnsupportedLayout: UnsupportedLayoutDiagnosticFactory
    // — settings.layout == maven-like with product.type not in {jvm/app,
    // jvm/lib}, Error level.
    ("unsupported-layout", "UnsupportedLayout"),
    // ComposeVersionWithDisabledCompose factory: settings.compose.version
    // explicitly set while compose is disabled (Warning).
    (
        "compose-version-without-compose",
        "ComposeVersionWithoutCompose",
    ),
    // SerializationVersionWithDisabledSerialization factory (Warning).
    (
        "serialization-version-without-serialization",
        "SerializationVersionWithoutSerialization",
    ),
    // AndroidApplicationIdMissingFactory: android/app without
    // settings.android.applicationId (Error).
    (
        "android-application-id-missing",
        "AndroidApplicationIdMissing",
    ),
    // AndroidSettingsCannotBeNullFactory: android.namespace/applicationId
    // explicitly null (Error).
    (
        "android-setting-cannot-be-null",
        "AndroidSettingCannotBeNull",
    ),
    // TreeDiagnosticId: validateMavenCoordinates.kt official order
    // space → line break → slash → part count → valid path → trailing dot
    // (+ classifier warning, Warning level, non-fatal).
    ("maven-coordinates-space", "MavenCoordinatesHaveSpace"),
    (
        "maven-coordinates-line-break",
        "MavenCoordinatesHaveLineBreak",
    ),
    (
        "maven-coordinates-gradle-format",
        "CoordinatesInGradleFormat",
    ),
    ("maven-coordinates-slash", "MavenCoordinatesHaveSlash"),
    (
        "maven-coordinates-too-few-parts",
        "MavenCoordinatesHaveTooFewParts",
    ),
    (
        "maven-coordinates-too-many-parts",
        "MavenCoordinatesHaveTooManyParts",
    ),
    (
        "maven-coordinates-valid-path",
        "MavenCoordinatesShouldBuildValidPath",
    ),
    (
        "maven-coordinates-part-dot",
        "MavenCoordinatesHavePartEndingWithDot",
    ),
    (
        "maven-classifiers-not-supported",
        "MavenClassifiersAreNotSupported",
    ),
    // TreeDiagnosticId: parseReference.kt `${...}` syntax checks.
    ("reference-empty", "ReferenceIsEmpty"),
    (
        "reference-missing-closing-brace",
        "ReferenceMissesClosingBrace",
    ),
    ("reference-nested", "NestedReferencesAreNotSupported"),
    ("reference-segment-empty", "ReferenceSegmentIsEmpty"),
    // FrontendDiagnosticId: UnresolvedTemplate (buildContext.kt template
    // resolution, Error) / TemplateApplicationLoop (apply-graph cycle, Error).
    ("unresolved-template", "UnresolvedTemplate"),
    ("template-application-loop", "TemplateApplicationLoop"),
    // FrontendDiagnosticId.ModuleDependencySelfProblem: ModuleDependencyLoopFactory
    // — a local module dependency referring to the module itself (Error).
    ("module-dependency-self", "ModuleDependencySelfProblem"),
    // FrontendDiagnosticId alias family: AliasesKt.mapAliasesToLeaves
    // (all Error).
    ("alias-is-empty", "AliasIsEmpty"),
    ("alias-uses-non-leaf-platform", "AliasUsesNonLeafPlatform"),
    (
        "alias-uses-undeclared-platform",
        "AliasUsesUndeclaredPlatform",
    ),
    // ProjectDiagnosticId: StandaloneAmperProjectContext.kt module-path /
    // glob / sortedness checks (levels per official reportBundleError calls).
    ("module-list-should-be-sorted", "ModuleListShouldBeSorted"),
    ("double-star-in-globs", "DoubleStarNotSupportedInGlobs"),
    (
        "module-root-included-by-default",
        "ModuleRootIsIncludedByDefault",
    ),
    (
        "invalid-project-root-relative-path",
        "InvalidProjectRootRelativePath",
    ),
    ("invalid-path-backslash", "InvalidPathBackslash"),
    (
        "module-reference-not-directory",
        "ModuleReferenceIsNotDirectory",
    ),
    (
        "module-directory-no-module-file",
        "ModuleDirectoryHasNoModuleFile",
    ),
    (
        "module-directory-not-under-root",
        "ModuleDirectoryIsNotUnderRoot",
    ),
    (
        "unresolved-module-declaration",
        "UnresolvedModuleDeclaration",
    ),
    ("project-has-no-modules", "ProjectHasNoModules"),
    ("glob-matches-nothing", "GlobMatchesNothing"),
    ("invalid-glob-pattern", "InvalidGlobPattern"),
    // B2 descope closure: CLI-verified / metadata-backed offline rules.
    ("missing-value", "MissingValue"),
    (
        "no-value-for-required-property",
        "NoValueForRequiredProperty",
    ),
    ("deprecated-property", "DeprecatedProperty"),
    ("expected-key-value", "ExpectedKeyValue"),
    (
        "expected-single-key-value-pair",
        "ExpectedSingleKeyValuePair",
    ),
    ("unresolved-module-dependency", "UnresolvedModuleDependency"),
    ("module-dependency-loop", "ModuleDependencyLoopProblem"),
    (
        "module-dependency-doesnt-have-needed-platforms",
        "ModuleDependencyDoesntHaveNeededPlatforms",
    ),
    (
        "publishing-settings-missing-in-dependencies",
        "PublishingSettingsMissingInDependencies",
    ),
    (
        "java-incremental-compilation-requires-java16",
        "JavaIncrementalCompilationRequiresJava16",
    ),
    (
        "credentials-file-does-not-exist",
        "CredentialsFileDoesNotExist",
    ),
    (
        "credentials-file-does-not-have-key",
        "CredentialsFileDoesNotHaveKey",
    ),
    (
        "signing-enabled-without-properties-file",
        "SigningEnabledWithoutPropertiesFile",
    ),
    (
        "keystore-properties-does-not-contain-key",
        "KeystorePropertiesDoesNotContainKey",
    ),
    ("keystore-file-does-not-exist", "KeystoreFileDoesNotExist"),
    // P3 batch: offline-detectable families (see the P3 section below for the
    // per-rule evidence pointers).
    ("jvm-release-too-low", "JvmReleaseTooLowForDependency"),
    (
        "mandatory-keystore-property",
        "MandatoryFieldInPropertiesFileMustBePresent",
    ),
    (
        "required-maven-central-properties",
        "RequiredPropertiesMissingForMavenCentralPublication",
    ),
    (
        "sources-jar-required-for-maven-central",
        "SourcesJarIsRequiredForMavenCentralPublication",
    ),
    (
        "signing-required-for-maven-central",
        "SigningIsRequiredForMavenCentralPublication",
    ),
    (
        "maven-central-publishing-enabled-but-disabled",
        "MavenCentralPublishingEnabledButPublishingDisabled",
    ),
    // P3 diagnostics family: YAML structure / references / interpolation /
    // template naming (see the P3 section below for the per-rule evidence).
    ("alias-not-supported", "AliasesAreNotSupported"),
    ("tag-not-supported", "TagsAreNotSupported"),
    (
        "multiple-yaml-documents",
        "MultipleYAMLDocumentsAreNotSupported",
    ),
    ("compound-key-not-supported", "CompoundKeysAreNotSupported"),
    ("mapping-key-missing", "MappingKeyIsMissing"),
    (
        "multiple-qualifiers-not-supported",
        "MultipleQualifiersAreNotSupported",
    ),
    (
        "references-not-supported-in-keys",
        "ReferencesAreNotSupportedInKeys",
    ),
    ("references-not-supported", "ReferencesAreNotSupported"),
    (
        "type-does-not-support-interpolation",
        "TypeDoesNotSupportInterpolation",
    ),
    (
        "template-name-without-postfix",
        "TemplateNameWithoutPostfix",
    ),
    // P3 dependency family: only TestOnlySwiftPMDependency is implemented.
    // CLI-verified 2026-12-21 (v0.15.0 probe matrices, scripts/p3dep_probe*.py):
    // BomIsNotSupported / SwiftPMDependencyIsNotSupported /
    // LocalDependenciesAreNotSupported / SwiftPMDependencyInNonApplePlatform do
    // NOT fire in any reachable module.yaml context (top-level `dependencies`,
    // `test-dependencies` and `dependencies@jvm` accept BOM, SwiftPM and local-module
    // items; only resolve-time or SwiftPM-object type errors appear).
    // LocalSwiftPackageOutsideProject / LocalSwiftPackageInRemotePublication
    // are model/filesystem checks (project-root path resolution, publication
    // repository configuration) beyond single-file diagnostics. Descoped, not
    // registered. ExpectedKeyValue / ExpectedSingleKeyValuePair /
    // MappingShouldHaveSingleKeyValue: the CLI surfaces
    // WrongDependencyFormat ("Wrong scoped dependency syntax") in the
    // dependency context instead; no other offline-traceable trigger found.
    // NonReferenceableElement / ReferenceCannotBeUsedInStringInterpolation /
    // ReferenceSegmentIsNotMapping: need the resolved reference-type model
    // (see the reference-family descope note below).
    ("test-only-swiftpm-dependency", "TestOnlySwiftPMDependency"),
];

/// Real module.yaml top-level dependency key. Written byte-exact from the
/// existing source by scripts/edit-p3dep.py (display-layer token pollution
/// discipline, same as the probe scripts' char-code tables).
pub(crate) const DEPS_KEY: &str = "dependencies";
/// `test-dependencies`: the test-only dependency block key.
pub(crate) const TEST_DEPS_KEY: &str = "test-dependencies";

pub fn b2_official_id(code: &str) -> Option<&'static str> {
    B2_OFFICIAL_IDS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, id)| *id)
}

/// Legal `product.type` values, derived from the schema fact source
/// (`schema_data` product.type Enum, 13 values) — P8-T2: the former 4-value
/// hand-copied table falsely flagged legal types like android/app.
fn is_legal_product_type(value: &str) -> bool {
    product_types().contains(&value)
}

/// `lib` is the deprecated alias of `kmp/lib` (productType.kt: lib
/// deprecated → kmp/lib); both have NO default platforms.
fn type_has_no_default_platforms(value: &str) -> bool {
    value == "kmp/lib" || value == "lib"
}

/// One diagnostic covering the whole `line` (0-based).
pub(crate) fn line_diagnostic(
    line_idx: usize,
    line: &str,
    severity: Severity3,
    code: &str,
    message: String,
) -> Diagnostic {
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, line.encode_utf16().count() as u32),
        },
        severity.to_sdk(),
        message,
    )
    .code(code)
}

/// UTF-16 column of the char at `byte_idx` within `line`.
fn utf16_col(line: &str, byte_idx: usize) -> u32 {
    line[..byte_idx].chars().map(|c| c.len_utf16() as u32).sum()
}

/// `(byte index of the trimmed value, trimmed value)` after the first `:`.
/// Trailing YAML comments (` # …`) are stripped: CLI-verified 2026-12-18
/// (probes p02/p03) the official parser treats them as absent.
fn value_after_colon(line: &str) -> (usize, &str) {
    let after = line.find(':').map(|p| p + 1).unwrap_or(0);
    let rest = strip_comment(&line[after..]);
    let lead = rest.len() - rest.trim_start().len();
    (after + lead, rest.trim())
}

/// Strip a trailing YAML comment: a `#` starts a comment only at value
/// start or when preceded by whitespace. CLI-verified 2026-12-18 (probes
/// p02/p03/p08/p26): comments after scalar values, dependency items and
/// top-level keys are ignored by the official parser.
pub(crate) fn strip_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'#' && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t') {
            return &value[..i];
        }
    }
    value
}

/// Strip one matching pair of surrounding quotes (`"` or `'`). CLI-verified
/// 2026-12-18 (probes p04/p35): quoted keys parse as their bare name, so
/// `"dependencies":` is the legal key, not an unknown one.
fn unquote(key: &str) -> &str {
    for q in ['"', '\''] {
        if key.starts_with(q) && key.ends_with(q) && key.len() >= 2 {
            return &key[1..key.len() - 1];
        }
    }
    key
}

/// One diagnostic covering exactly the value columns on `line` (D4-3).
fn value_diagnostic(
    line_idx: usize,
    line: &str,
    value_byte_start: usize,
    value: &str,
    severity: Severity3,
    code: &str,
    message: String,
) -> Diagnostic {
    let start = utf16_col(line, value_byte_start);
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, start),
            end: Position::new(line_idx as u32, start + value.encode_utf16().count() as u32),
        },
        severity.to_sdk(),
        message,
    )
    .code(code)
}

/// A top-level `key:` line's key (text before the first `:`).
fn top_key(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
        return None;
    }
    if line.starts_with(' ') || line.starts_with('\t') {
        return None; // indented: not top-level
    }
    let end = trimmed.find(':')?;
    let key = &trimmed[..end];
    let key = key.trim_end();
    if key.is_empty() {
        return None;
    }
    Some(key)
}

/// Official `parsePropertyKeyContexts` semantics (parseObject.kt:300-332,
/// re-probed against CLI 0.15.0 on 2026-12-18): a top-level key may carry a
/// `@<qualifier>` suffix (platform context); schema lookup uses the bare
/// key. Exactly two `test-` fragment forms are legal and fold before
/// lookup — `test-settings` → `settings` (probe p24: nested unknown inside
/// is flagged, the key itself is not) and `test-dependencies` → `dependencies`
/// (probe p32: items are validated as dependencies). NOT legal (probes
/// p23/p40/p41): `test-deps`, `test-resources`, any other `test-` prefix —
/// the CLI reports "Unknown property" for them, so no generic test- fold
/// exists. Multiple `+` qualifiers are a separate official error
/// (MultipleQualifiers) and unknown qualifier values another
/// (UnknownQualifier); we don't model those yet, so `+` forms return `None`
/// to skip the unknown-key check instead of false-flagging.
fn normalize_top_key(key: &str) -> Option<&str> {
    let (bare, qualifier) = match key.split_once('@') {
        Some((bare, q)) => (bare, Some(q)),
        None => (key, None),
    };
    if qualifier.is_some_and(|q| q.contains('+')) {
        return None;
    }
    match bare {
        "test-settings" => Some("settings"),
        "test-dependencies" => Some("dependencies"),
        _ => Some(bare),
    }
}

pub(crate) fn is_legal_coordinate(item: &str) -> bool {
    let segments: Vec<&str> = item.split(':').collect();
    // D4-7 + 0.15.0 re-probe (2026-12-18): the official model accepts
    // group:artifact (version from catalog/BOM) alongside the full GAV, but
    // rejects a bare single-segment artifact ("should contain at least two
    // parts") and anything beyond four parts ("should contain at most four
    // parts", probes p18/p20/p28/p29). Keep the segment char whitelist
    // (underscore groups accepted, p30) and require 2..=4 non-empty segments.
    (2..=4).contains(&segments.len())
        && segments.iter().all(|s| {
            !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        })
}

/// A `dependencies` list item that is mapping-form (`key: value` with a plain
/// identifier key, no nested colons) — e.g. `{exported: true, scope: ...}`.
/// Such items are legal dependency objects (official has no syntax
/// whitelist, D4-7), so the coordinate check must not run on them; the
/// nested unknown-key pass validates their keys instead.
fn is_mapping_form_item(item: &str) -> bool {
    let Some((key, rest)) = item.split_once(':') else {
        return false;
    };
    let key = key.trim();
    let value = rest.trim();
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    // A YAML mapping separator is `: ` (whitespace after the colon): with it
    // the value may contain further colons (e.g. `swiftPackage:
    // https://…`), while coordinate-shaped scalars have no whitespace there.
    let mapping_sep = rest.starts_with(' ') || rest.starts_with('\t');
    plain(key) && !value.is_empty() && (mapping_sep || !value.contains(':'))
}

/// A `dependencies` list item: `$catalog.` ref, `module:` ref, built-in
/// catalogue alias, or Maven coordinate / official shorthand.
///
/// Returns the legacy generic `bad-dependency` message for reference-form
/// problems (unknown/gated aliases); coordinate-shaped items are classified
/// by [`dependency_item_problems`] with official TreeDiagnosticId codes.
fn dependencie_problem(
    item: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Option<String> {
    // Trailing comments are stripped by the official parser (CLI-verified
    // 2026-12-18, probe p08: `- GAV:1.0 # core` builds).
    let item = strip_comment(item.trim()).trim();
    if item.is_empty() || item.starts_with('#') {
        return None;
    }
    // `$libs.` / `$catalog.` form refs stay legal at the shape level: the CLI
    // resolves them against the version catalog and only reports missing keys
    // at that stage (2026-12-18 probe: `$libs.nonexistent.key` fails with "No
    // catalog value for the key" — a catalog-content error this plugin does
    // not model). Same for `module:` refs.
    if item.starts_with("$catalog.") || item.starts_with("$libs.") || item.starts_with("module:") {
        return None;
    }
    // Built-in catalogue aliases (`$kotlin.test`, `$ktor.server.netty`,
    // `$compose.preview`, …): legal only when the alias exists and its
    // feature gate is enabled — CLI-verified 2026-12-18 (v0.15.0 probe
    // matrix). Supersedes the former `$compose.`-prefix special case: that
    // prefix rule also accepted unknown `$compose.…` names the CLI rejects.
    if let Some(alias) = item.strip_prefix('$') {
        return built_in_alias_problem(alias, feature_state, compose_version);
    }
    // `//<module>: <scope>` module references — a `//`-prefixed mapping key.
    // Official parseObject accepts the form; a self-dependency is a separate
    // semantic check (CLI-verified 2026-12-17), so the form itself is legal.
    if item.starts_with("//") {
        return None;
    }
    // Local module dependencies: official `inferDependencyTypeFromStringKey`
    // maps a leading `.` or `/` to `Local` (legal in `dependencies` /
    // `test-dependencies`; the scoped rejections are the dedicated
    // `local-dependencies-not-supported` rule).
    if item.starts_with('.') || item.starts_with('/') {
        return None;
    }
    // A trailing `:` opens the item's nested-options mapping form
    // (`- GAV:` + indented keys) — CLI-verified 2026-12-18 (probe p07): the
    // model accepts the form and validates the nested keys against the
    // schema (covered here by the nested-unknown-key pass).
    if let Some(base) = item.strip_suffix(':')
        && is_legal_coordinate(base.trim_end())
    {
        return None;
    }
    // Same form written inline (`- GAV: {exported: true}`) — CLI-verified
    // 2026-12-18 (probe p39).
    if let Some((head, _)) = item.strip_suffix('}').and_then(|b| b.split_once(": {"))
        && is_legal_coordinate(head.trim())
    {
        return None;
    }
    if is_legal_coordinate(item) {
        return None;
    }
    if is_mapping_form_item(item) {
        return None;
    }
    Some(format!(
        "dependencies item '{item}' is not a $catalog. reference, a module: reference or a Maven coordinate/shorthand"
    ))
}

/// Official coordinate validation, transcribed from
/// `validateMavenCoordinates.kt` (frontend/schema/.../tree/reading/maven):
/// space → line break → slash → part count → `Path(part)` validity per part →
/// part ending with dot → classifier warning. Order matters (official
/// short-circuits on the first failure).
///
/// Line-break is decoded for quoted escapes / block scalars; the OS-specific
/// `Path` exception text cannot be reproduced offline (JVM-locale dependent) — the valid-path check uses a fixed character
/// blacklist instead and says so. Gradle-scope (`implementation("...")`) items
/// fall through to the valid-path rule exactly like the official flow (the
/// quote makes the first part an invalid FS path); CoordinatesInGradleFormat
/// is appended after too-few-parts / invalid-path when the CLI version is
/// available for the official versioned documentation URL.
///
/// Returns `(fatal problems, classifier warning)`; a non-empty classifier
/// warning accompanies LEGAL coordinates (official `reportMessage` + return
/// true — MavenClassifiersAreNotSupported, Warning level).
fn coordinate_problems(item: &str) -> CoordinateProblems {
    let mut fatal = Vec::new();
    if item.contains(' ') {
        // maven.coordinates.have.space
        fatal.push((
            "maven-coordinates-space",
            "Maven coordinates should not contain spaces".to_string(),
        ));
        return (fatal, None);
    }
    if item.contains('\n') || item.contains('\r') {
        // maven.coordinates.have.line.break
        fatal.push((
            "maven-coordinates-line-break",
            "Maven coordinates should not contain line breaks".to_string(),
        ));
        return (fatal, None);
    }
    if item.contains('/') || item.contains('\\') {
        // maven.coordinates.have.slash
        fatal.push((
            "maven-coordinates-slash",
            "Maven coordinates should not contain slashes".to_string(),
        ));
        return (fatal, None);
    }
    let parts: Vec<&str> = item.trim().split(':').collect();
    if parts.len() < 2 {
        // maven.coordinates.have.too.few.parts
        fatal.push((
            "maven-coordinates-too-few-parts",
            format!(
                "Maven coordinates `{item}` should contain at least two parts separated by `:`, but got {}",
                parts.len()
            ),
        ));
        return (fatal, None);
    }
    if parts.len() > 4 {
        // maven.coordinates.have.too.many.parts
        fatal.push((
            "maven-coordinates-too-many-parts",
            format!(
                "Maven coordinates `{item}` should contain at most four parts separated by `:`, but got {}",
                parts.len()
            ),
        ));
        return (fatal, None);
    }
    for part in &parts {
        if part.is_empty() {
            // Empty segments (`a::b`) fall through to the legacy generic rule
            // (officially they parse as legal Path("") parts and only fail at
            // dependency resolution — not modelable offline).
            return (fatal, None);
        }
        // maven.coordinates.should.build.valid.path: java Path rejects
        // `<>:"|?*` and control characters on Windows. `:` never reaches this
        // point (already split), `\` is caught by the slash rule above.
        if let Some(ch) = part
            .chars()
            .find(|c| (*c as u32) < 32 || "<>|?*\"".contains(*c))
        {
            fatal.push((
                "maven-coordinates-valid-path",
                format!(
                    "Maven coordinates parts should be valid FS paths, but `{item}` has bad part `{part}`. Error message: invalid character `{ch}`"
                ),
            ));
            return (fatal, None);
        }
    }
    if parts.iter().any(|p| p.ends_with('.')) {
        // maven.coordinates.have.part.ending.with.dot
        fatal.push((
            "maven-coordinates-part-dot",
            "Maven coordinates should not contain parts ending with dots".to_string(),
        ));
        return (fatal, None);
    }
    let classifier = if parts.len() > 3 { parts[3].trim() } else { "" };
    if !classifier.is_empty() {
        // MavenClassifiersAreNotSupported (Warning, non-fatal: official
        // validateAndReportMavenCoordinates reports and still returns true).
        return (
            fatal,
            Some((
                "maven-classifiers-not-supported",
                format!(
                    "Maven classifiers are currently not supported. Dependency `{item}` has classifier `{classifier}`, which will be ignored."
                ),
            )),
        );
    }
    (fatal, None)
}

/// Official TestOnlySwiftPMDependency (DiagnoseTestOnlySwiftPMDependenciesKt:
/// a SwiftPM dependency mapping node visited under a TestCtx — CLI-verified
/// 2026-12-21, probe `testdeps-swift` in scripts/p3dep_probe.py): the
/// `swiftPackage:` / `localSwiftPackage:` item key inside the `test-dependencies` block.
fn test_only_swiftpm_problem(item: &str) -> Option<String> {
    let t = strip_comment(item.trim()).trim();
    let (key, _) = t.split_once(':')?;
    let key = unquote(key.trim());
    if key == "swiftPackage" || key == "localSwiftPackage" {
        Some(format!(
            "Test-only SwiftPM {DEPS_KEY} are not supported yet. Please move SwiftPM dependency to `{DEPS_KEY}`."
        ))
    } else {
        None
    }
}

/// Full problem classification for one `dependencies` list item: official
/// coordinate codes for coordinate-shaped items (empty = legal), the legacy
/// generic `bad-dependency` for reference-form problems. Also yields the
/// non-fatal classifier warning for 4-part GAVs.
/// Official GradleScope.parseGradleScope: `scope("coordinates")` or
/// `scope('coordinates')` for the fixed Gradle scope enum names.
fn parse_gradle_scope(item: &str) -> Option<(&'static str, String)> {
    const SCOPES: &[&str] = &[
        "api",
        "implementation",
        "compile",
        "testImplementation",
        "testCompile",
        "compileOnly",
        "compileOnlyApi",
        "testCompileOnly",
        "runtimeOnly",
        "runtime",
        "testRuntimeOnly",
        "testRuntime",
    ];
    for scope in SCOPES {
        let prefix = format!("{scope}(");
        if let Some(rest) = item.strip_prefix(&prefix) {
            for (open, close) in [("\"", "\")"), ("'", "')")] {
                if let Some(after_open) = rest.strip_prefix(open)
                    && let Some(inner) = after_open.strip_suffix(close)
                {
                    return Some((scope, inner.to_string()));
                }
            }
        }
    }
    None
}

pub(crate) fn dependency_item_problems(
    item: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    cli_version: Option<&str>,
) -> Vec<(&'static str, String)> {
    let stripped = strip_comment(item.trim()).trim();
    if stripped.is_empty() || stripped.starts_with('#') {
        return Vec::new();
    }
    // YAML scalar unquoting: the official parser sees the decoded scalar, not
    // the surrounding quotes. A double-quoted escape `\n` / `\r` decodes to a
    // real line break and trips MavenCoordinatesHaveLineBreak (CLI-verified
    // 0.15.0 probe coord-newline-quoted).
    let unquoted;
    let trimmed = if stripped.len() >= 2
        && ((stripped.starts_with('"') && stripped.ends_with('"'))
            || (stripped.starts_with('\'') && stripped.ends_with('\'')))
    {
        let inner = &stripped[1..stripped.len() - 1];
        if stripped.starts_with('"')
            && (inner.contains("\\n") || inner.contains("\\r"))
            && inner.contains(':')
        {
            return vec![(
                "maven-coordinates-line-break",
                "Maven coordinates should not contain line breaks".to_string(),
            )];
        }
        unquoted = inner.to_string();
        unquoted.trim()
    } else {
        stripped
    };
    // Built-in aliases (`$name`) keep the legacy gate check.
    if trimmed.starts_with('$')
        && !trimmed.starts_with("$catalog.")
        && !trimmed.starts_with("$libs.")
    {
        if let Some(msg) = dependencie_problem(trimmed, feature_state, compose_version) {
            return vec![("bad-dependency", msg)];
        }
        return Vec::new();
    }
    // Mapping-form items and refs are not coordinates.
    if trimmed.starts_with("$catalog.")
        || trimmed.starts_with("$libs.")
        || trimmed.starts_with("module:")
        || trimmed.starts_with("//")
        || trimmed.starts_with('.')
        || trimmed.starts_with('/')
        || is_mapping_form_item(trimmed)
    {
        if let Some(msg) = dependencie_problem(trimmed, feature_state, compose_version) {
            return vec![("bad-dependency", msg)];
        }
        return Vec::new();
    }
    // Nested-options forms validate the coordinate head.
    let coordinate = if let Some(base) = trimmed.strip_suffix(':') {
        Some(base.trim_end())
    } else if let Some((head, _)) = trimmed.strip_suffix('}').and_then(|b| b.split_once(": {")) {
        Some(head.trim())
    } else {
        Some(trimmed)
    };
    let Some(coordinate) = coordinate else {
        return Vec::new();
    };
    // Coordinate-shaped item with empty segments (`a::b`) — the official
    // parse accepts empty Path("") parts and only fails at dependency
    // resolution; keep the legacy generic rule for these (CLI-verified
    // 2026-12-17 probe behavior, lib.rs mock test).
    if coordinate.split(':').any(|s| s.is_empty()) {
        if let Some(msg) = dependencie_problem(trimmed, feature_state, compose_version) {
            return vec![("bad-dependency", msg)];
        }
        return Vec::new();
    }
    let (mut fatal, classifier) = coordinate_problems(coordinate);
    if !fatal.is_empty() {
        // reportIfCoordinatesAreGradleLike runs after too-few-parts and
        // invalid-path failures only (official validateMavenCoordinates.kt).
        let report_gradle = fatal.iter().any(|(c, _)| {
            *c == "maven-coordinates-too-few-parts" || *c == "maven-coordinates-valid-path"
        });
        if report_gradle
            && let Some((_, trimmed_coords)) = parse_gradle_scope(coordinate)
            && let Some(version) = cli_version
        {
            let _ = trimmed_coords;
            fatal.push((
                "maven-coordinates-gradle-format",
                format!(
                    "Dependency coordinates `{coordinate}` contain Gradle-specific functions. Scope and transitivity can be configured via the `scope` and `exported` properties instead. More information can be found in the documentation: https://kotlin-toolchain.org/{version}/user-guide/dependencies/#transitivity-and-scope."
                ),
            ));
        }
        return fatal;
    }
    if let Some(w) = classifier {
        fatal.push(w);
    }
    fatal
}

/// Built-in catalogue alias legality, shared with the quick-fix mirror
/// (`quickfix::is_bad_dependency_item`). CLI-verified 2026-12-18 (v0.15.0
/// probe matrix): an alias resolves only when it exists in the built-in
/// catalog AND its feature gate is enabled — `$ktor.server.netty` without
/// `settings.ktor` fails with "No catalog value for the key", with
/// `ktor.enabled: true` it builds. An unknown `$name` fails the same way;
/// a `@platform` suffix is not folded (`$ktor.server.netty@android` fails
/// verbatim), so the whole suffix-bearing name is looked up. The compose
/// version rule (materialIcons < 1.8.0) mirrors the completion-side gate.
/// `feature_state` returns Some(true)=enabled / Some(false)=off-or-absent /
/// None=unknown; anything but enabled keeps the item flagged, symmetric
/// with the completion side's conservative degradation and the former
/// compose gating precedent.
pub(crate) fn built_in_alias_problem(
    alias: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Option<String> {
    let Some(entry) = crate::catalog_data::BUILTIN_ALIASES
        .iter()
        .find(|a| a.name == alias)
    else {
        return Some(format!(
            "unknown built-in catalogue alias '${alias}' (official: No catalog value for the key)"
        ));
    };
    if let Some(gate) = entry.gate {
        if feature_state(gate) != Some(true) {
            return Some(format!(
                "built-in alias '${alias}' requires settings.{gate}.enabled = true (official: catalogue gated by {gate})"
            ));
        }
    }
    if let Some((_, _, bound)) = entry.version_rule {
        let allowed =
            compose_version().and_then(|v| crate::completion::version_lt(&v, bound)) == Some(true);
        if !allowed {
            return Some(format!(
                "built-in alias '${alias}' requires compose version < {bound} (official: materialIcons removed in compose 1.8.0)"
            ));
        }
    }
    None
}

/// Inline flow-mapping product (`product: {type: …}`): CLI-verified
/// 2026-12-18 (p05/p06/p33/p34/p36/p37) the official model desugars it to
/// the block mapping — the type enum, the kmp/lib platforms rule, a blank
/// `type` ("Expected a value: ProductType") and an empty mapping ("No value
/// for required property `type`") all error. The diagnostic covers the
/// whole flow value.
fn flow_product_problem(
    line_idx: usize,
    line: &str,
    byte_start: usize,
    value: &str,
    out: &mut Vec<Diagnostic>,
) {
    let inner = &value[1..value.len() - 1];
    let mut flow_type: Option<&str> = None;
    let mut saw_type = false;
    let mut platforms_present = false;
    for entry in inner.split(',') {
        let entry = entry.trim();
        if let Some((k, v)) = entry.split_once(':') {
            let k = k.trim();
            let v = v.trim();
            if k == "type" {
                saw_type = true;
                if !v.is_empty() {
                    flow_type = Some(v);
                }
            } else if k == "platforms" && !v.is_empty() {
                platforms_present = true;
            }
        }
    }
    if !saw_type {
        // `{}` — official (p36): "No value for required property `type`".
        out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            "blank-value",
            "product must not be blank (official: BlankValueNotAllowed)".to_string(),
        ));
        return;
    }
    match flow_type {
        None => out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            "blank-value",
            "product.type must not be blank (official: BlankValueNotAllowed)".to_string(),
        )),
        Some(t) if is_legal_product_type(t) => {
            if type_has_no_default_platforms(t) && !platforms_present {
                out.push(value_diagnostic(
                    line_idx,
                    line,
                    byte_start,
                    value,
                    Severity3::Warning,
                    "product-platforms-missing",
                    format!("product type '{t}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
                ));
            }
        }
        Some(t) => out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            value,
            Severity3::Error,
            // Official parseEnum wording (SchemaBundle
            // validation.types.unknown.enum.value; parseScalars.kt:78-84).
            "unknown-enum-value",
            format!(
                "Unknown value `{t}`. Expected one of: {}",
                product_types().join(", ")
            ),
        )),
    }
}

/// `product` missing (D4-3): point at the last line of the document instead
/// of an empty default range. Message text = official CLI render
/// (CLI-verified 2026-12-18, probe p09).
fn missing_product_diagnostic(lines: &[&str]) -> Diagnostic {
    let line_idx = lines.len().saturating_sub(1);
    let len = lines
        .last()
        .map(|l| l.encode_utf16().count() as u32)
        .unwrap_or(0);
    Diagnostic::new(
        Range {
            start: Position::new(line_idx as u32, 0),
            end: Position::new(line_idx as u32, len),
        },
        Severity3::Error.to_sdk(),
        "Product type definition is missing. Define a product using a `product:` declaration",
    )
    .code("missing-product")
}

/// D4-6: nested unknown-key check — walk every mapping key along its YAML
/// indentation path and dereference each level on the `schema_data` model,
/// reporting keys absent from the resolved node (official semantics:
/// UnknownProperty, via `official_id("unknown-key")`).
///
/// Skipped on purpose:
/// - top-level keys (already covered by the main `check` loop);
/// - levels under user-controlled identifier mappings (`plugins` /
///   `mavenPlugins`): official UnknownPropertyInUserControlledType does not
///   flag plugin ids;
/// - anything that is not a plain-identifier mapping key: scalar list items
///   (catalog refs, `module:` refs, Maven coordinates/shorthands — these
///   contain `.` or `:` and are never schema keys), `key::`-malformed
///   values, and quoted/flow-style content.
///
/// List items that ARE mapping-form entries (`dependencies:`/`repositories:`
/// `{exported, scope, path, ...}` objects) are checked against their schema
/// node. Path normalization reuses the completion-side variant handling
/// (`@<modifier>` suffixes, `test-` prefixes).
fn nested_unknown_keys(text: &str, file: SchemaFile) -> Vec<Diagnostic> {
    fn plain_ident(s: &str) -> bool {
        !s.is_empty()
            && s.chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }
    let mut out = Vec::new();
    let mut stack: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let is_item = trimmed.starts_with('-');
        // `-` 或单字节列表行硬切 [2..] 会越界 panic（真机实证 2026-12-17）。
        let content = if is_item {
            let rest = trimmed.strip_prefix('-').unwrap_or("").trim_start();
            if rest.is_empty() {
                continue;
            }
            rest
        } else {
            trimmed
        };
        // `module:lib` items are module-reference scalars, not mappings.
        if is_item && content.starts_with("module:") {
            continue;
        }
        // Coordinate-like items (`- a:b:c:d:e`) are scalar list entries, not
        // mapping openers: a plain mapping key cannot contain `:` (CLI probe
        // p28 reports only the coordinate error, never an unknown property).
        if is_item && content.matches(':').count() >= 2 {
            continue;
        }
        let Some(colon) = content.find(':') else {
            continue;
        };
        // `- a::b` and friends: a malformed coordinate, never a mapping key.
        if content[colon + 1..].trim_start().starts_with(':') {
            continue;
        }
        let key = content[..colon].trim();
        // Quoted nested keys parse as their bare name (CLI-verified
        // 2026-12-18, probe p35: `"bogus": 1` under product is flagged).
        let key = unquote(key);
        if !plain_ident(key) {
            continue;
        }
        // Effective indent: byte offset of the mapping key within the line
        // (list-item mapping keys sit deeper than their parent list key).
        let off = line.len() - content.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= off) {
            stack.pop();
        }
        let parent: Vec<String> = stack.last().map(|(_, p)| p.clone()).unwrap_or_default();
        let norm = normalize_schema_path(&[key.to_string()])
            .into_iter()
            .next()
            .unwrap_or_else(|| key.to_string());
        let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
        // SwiftPM dependency items (`- swiftPackage:` / `- localSwiftPackage:`):
        // object children (products, repository, version, traits,
        // packageName) are validated by the official SwiftPM object
        // schema, which the generated `schema_data` model flattens to a
        // `Str` scalar. Force-descend into the item path and suppress
        // unknown-key reporting for the item's subtree (CLI-verified
        // 2026-12-21, scripts/p3dep_probe.py: `products` under
        // `- swiftPackage:` is accepted, never reported as unknown).
        let swiftpm_item_path = matches!(file, SchemaFile::Module)
            && refs.len() == 1
            && refs[0] == DEPS_KEY
            && (norm == "swiftPackage" || norm == "localSwiftPackage");
        let swiftpm_child = matches!(file, SchemaFile::Module)
            && refs.len() == 2
            && refs[0] == DEPS_KEY
            && (refs[1] == "swiftPackage" || refs[1] == "localSwiftPackage");
        if parent.is_empty() {
            // Top level is checked by the main loop; only descend.
        } else {
            let user_controlled = parent
                .last()
                .is_some_and(|p| p == "plugins" || p == "mavenPlugins");
            if !swiftpm_child
                && !user_controlled
                && schema_data::resolves_in(file, &refs)
                && !schema_data::known_in(file, &refs, &norm)
            {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Warning,
                    "unknown-key",
                    format!("unknown key '{}' under '{}'", norm, parent.join(".")),
                ));
            }
        }
        if swiftpm_item_path || schema_data::branch_in(file, &refs, &norm) {
            let mut path = parent;
            path.push(norm);
            stack.push((off, path));
        }
    }
    out
}

/// Structural check shared by module.yaml and project.yaml.
/// `top_keys` are the known top-level key names (Task 8: the single source is
/// `schema_data::top_keys`, all keys — Since filtering is a completion-side
/// concern; diagnostics deliberately cover every known key, Stable and New).
/// `require_product` only applies to module.yaml.
#[allow(clippy::too_many_arguments)]
fn check(
    text: &str,
    file: SchemaFile,
    top_keys: &[String],
    require_product: bool,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    module_dir_rel: Option<&str>,
    cli_version: Option<&str>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();

    let mut seen_product = false;
    let mut in_product_block = false;
    let mut in_dependencies = false;
    let mut in_test_deps_block = false;
    // (line idx, byte start, value) of the mapping-form `type:` entry.
    let mut map_type: Option<(usize, usize, String)> = None;
    let mut map_platforms_present = false;
    let mut product_block_has_content = false;
    // line idx of a blank scalar `product:` (resolved after the loop).
    let mut blank_scalar_product_line: Option<usize> = None;

    for (i, line) in lines.iter().copied().enumerate() {
        if let Some(key) = top_key(line) {
            // Quoted keys parse as their bare name (CLI-verified 2026-12-18,
            // probes p04/p35).
            let bare = unquote(key);
            let norm = normalize_top_key(bare);
            // `key:  # note` is a blank value too (comment stripped first;
            // CLI-verified 2026-12-18, probe p26).
            let t = strip_comment(line.trim_end()).trim_end();
            let blank_value = t.len() == key.len() + 1 && t.starts_with(key) && t.ends_with(':');
            in_product_block = norm == Some("product") && blank_value;
            in_dependencies = norm == Some("dependencies") && blank_value;
            // The `test-dependencies` top-level key folds to the same normalized
            // path; record it for TestOnlySwiftPMDependency (its SwiftPM items
            // get a dedicated rejection).
            in_test_deps_block = norm == Some("dependencies") && blank_value && bare != DEPS_KEY;
            if norm == Some("product") {
                seen_product = true;
                let (byte_start, value) = value_after_colon(line);
                if !value.is_empty() {
                    product_block_has_content = true;
                    if value.starts_with('{') && value.ends_with('}') {
                        // Inline flow-mapping form (`product: {type: …}`) —
                        // CLI-verified 2026-12-18 (probes p05/p06/p33/p34/
                        // p36/p37): desugared to the block mapping; the type
                        // enum and the kmp/lib platforms rules apply
                        // identically.
                        flow_product_problem(i, line, byte_start, value, &mut out);
                    } else if is_legal_product_type(value) {
                        // Scalar shorthand cannot carry `platforms`; kmp/lib
                        // (and deprecated alias `lib`) have no default
                        // platforms (D4-5).
                        if type_has_no_default_platforms(value) {
                            out.push(value_diagnostic(
                                i,
                                line,
                                byte_start,
                                value,
                                Severity3::Warning,
                                "product-platforms-missing",
                                format!("product type '{value}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
                            ));
                        }
                    } else {
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            value,
                            Severity3::Error,
                            // Official parseEnum wording (SchemaBundle
                            // validation.types.unknown.enum.value).
                            "unknown-enum-value",
                            format!(
                                "Unknown value `{value}`. Expected one of: {}",
                                product_types().join(", ")
                            ),
                        ));
                    }
                } else {
                    // blank scalar `product:` — a mapping may follow; resolved
                    // after the loop (D4-4, official BlankValueNotAllowed).
                    blank_scalar_product_line = Some(i);
                }
                continue;
            }
            if norm == Some("dependencies") {
                // Inline flow list (`dependencies: [GAV]`) — CLI-verified
                // 2026-12-18 (probes p27/p38): entries are the same
                // dependency model and bad ones are rejected; check each.
                let value = value_after_colon(line).1.trim();
                if value.starts_with('[') && value.ends_with(']') {
                    for item in value[1..value.len() - 1].split(',') {
                        for (code, problem) in dependency_item_problems(
                            item.trim(),
                            feature_state,
                            compose_version,
                            cli_version,
                        ) {
                            out.push(line_diagnostic(i, line, Severity3::Warning, code, problem));
                        }
                        if in_test_deps_block
                            && let Some(problem) = test_only_swiftpm_problem(item.trim())
                        {
                            out.push(line_diagnostic(
                                i,
                                line,
                                Severity3::Error,
                                "test-only-swiftpm-dependency",
                                problem,
                            ));
                        }
                    }
                    continue;
                }
            }
            if norm.is_some_and(|n| !top_keys.iter().any(|k| k == n)) {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Warning,
                    "unknown-key",
                    format!("unknown key '{bare}'"),
                ));
            }
            continue;
        }

        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if in_product_block {
            product_block_has_content = true;
            if let Some((k, v)) = trimmed.split_once(':') {
                let k = k.trim();
                if k == "type" {
                    let (byte_start, v) = value_after_colon(line);
                    let v = v.trim();
                    if v.is_empty() {
                        // D4-4: blank `type:` value (official
                        // BlankValueNotAllowed, @NotBlank-driven).
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            "",
                            Severity3::Error,
                            "blank-value",
                            "product.type must not be blank (official: BlankValueNotAllowed)"
                                .to_string(),
                        ));
                    } else if !is_legal_product_type(v) {
                        out.push(value_diagnostic(
                            i,
                            line,
                            byte_start,
                            v,
                            Severity3::Error,
                            // Official parseEnum wording (SchemaBundle
                            // validation.types.unknown.enum.value).
                            "unknown-enum-value",
                            format!(
                                "Unknown value `{v}`. Expected one of: {}",
                                product_types().join(", ")
                            ),
                        ));
                    } else {
                        map_type = Some((i, byte_start, v.to_string()));
                    }
                    continue;
                }
                if k == "platforms" && !v.trim().is_empty() {
                    map_platforms_present = true;
                    continue;
                }
            }
        }

        if in_dependencies && let Some(item) = trimmed.strip_prefix("- ") {
            // Block scalar dependencies item (`- |-`, `- |`, `- >`): the
            // coordinate spans following indented lines; official YAML
            // decodes them into one scalar and validateMavenCoordinates
            // reports MavenCoordinatesHaveLineBreak (CLI-verified 0.15.0
            // probe coord-newline-block).
            let item_code = strip_comment(item.trim()).trim();
            let is_block_scalar = (item_code.starts_with('|') || item_code.starts_with('>'))
                && item_code[1..]
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-'));
            if is_block_scalar {
                let base_indent = line.len() - line.trim_start().len();
                let folded = item_code.starts_with('>');
                let mut parts: Vec<String> = Vec::new();
                let mut j = i + 1;
                while j < lines.len() {
                    let raw = lines[j];
                    let t = raw.trim_start();
                    if !t.is_empty() && !t.starts_with('#') {
                        let ind = raw.len() - t.len();
                        if ind <= base_indent {
                            break;
                        }
                        parts.push(t.to_string());
                    }
                    j += 1;
                }
                let joined = parts.join(if folded { " " } else { "\n" });
                for (code, problem) in
                    dependency_item_problems(&joined, feature_state, compose_version, cli_version)
                {
                    out.push(line_diagnostic(i, line, Severity3::Warning, code, problem));
                }
                continue;
            }
            for (code, problem) in
                dependency_item_problems(item, feature_state, compose_version, cli_version)
            {
                out.push(line_diagnostic(i, line, Severity3::Warning, code, problem));
            }
            // SwiftPM item in the test-only block: official
            // TestOnlySwiftPMDependency (Error) — CLI-verified 2026-12-21.
            if in_test_deps_block && let Some(problem) = test_only_swiftpm_problem(item) {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Error,
                    "test-only-swiftpm-dependency",
                    problem,
                ));
            }
            // Self-dependency: official ModuleDependencyLoopFactory
            // (ModuleDependencySelfProblem, Error): a `//<rel>` item
            // referring to the module's own directory.
            if let Some(rel) = module_dir_rel
                && let Some(dep) = trimmed.strip_prefix("- //")
            {
                let dep = dep.trim();
                let dep = dep.strip_suffix(':').unwrap_or(dep);
                if dep == rel && !rel.is_empty() {
                    out.push(line_diagnostic(
                        i,
                        line,
                        Severity3::Error,
                        "module-dependency-self",
                        format!("Module `{rel}` cannot depend on itself"),
                    ));
                }
            }
        }
    }

    // D4-4: `product:` with neither a scalar value nor any mapping content.
    if let Some(line_idx) = blank_scalar_product_line
        && !product_block_has_content
    {
        let line = lines[line_idx];
        let (byte_start, _) = value_after_colon(line);
        out.push(value_diagnostic(
            line_idx,
            line,
            byte_start,
            "",
            Severity3::Error,
            "blank-value",
            "product must not be blank (official: BlankValueNotAllowed)".to_string(),
        ));
    }

    // D4-5: mapping-form kmp/lib (or deprecated `lib`) without `platforms`.
    if let Some((tline, tbyte, tval)) = map_type
        && type_has_no_default_platforms(&tval)
        && !map_platforms_present
    {
        let line = lines[tline];
        out.push(value_diagnostic(
            tline,
            line,
            tbyte,
            &tval,
            Severity3::Warning,
            "product-platforms-missing",
            format!("product type '{tval}' has no default platforms; declare explicit `platforms` (official: ProductPlatformsShouldNotBeEmpty/ProductTypeHasNoDefaultPlatforms)"),
        ));
    }

    if require_product && !seen_product {
        out.push(missing_product_diagnostic(&lines));
    }
    out.extend(nested_unknown_keys(text, file));
    out.extend(yaml_structure_diagnostics(text));
    out
}

// ---- P3: YAML structure diagnostics (TreeDiagnosticId parsing family) ----
//
// Trigger semantics verified against the official tree readers:
// - AliasesAreNotSupported / TagsAreNotSupported: parseNode.kt (anchor /
//   alias children; `!!` standard tag vs custom tag), parseCollections.kt
//   parseScalarKey (key-position tags), parseObject.kt; messages from
//   SchemaBundle `validation.structure.unsupported.{alias,standard.tag,tag}`.
// - MultipleYAMLDocumentsAreNotSupported: readTree.kt parseFile (second
//   YAML document; message `validation.structure.unsupported.multiple.documents`).
// - CompoundKeysAreNotSupported / MappingKeyIsMissing: parseCollections.kt
//   parseScalarKey (`key !is Scalar` / `YamlValue.Missing`; messages
//   `validation.types.unexpected.compound.key` / `validation.structure.missing.key`).
// - ReferencesAreNotSupportedInKeys: parseCollections.kt parseScalarKey
//   `containsReferenceSyntax` (Warning; `validation.types.unsupported.reference.key`).
//
// The line-based detectors are deliberately conservative: quoted strings and
// comments are ignored, and tokens are only recognized at YAML node starts
// (value after `:`, sequence item after `- `, flow delimiters, key start for
// tags).

/// Byte mask: `true` for characters inside single/double-quoted strings or in
/// a trailing YAML comment (`#` at line start or preceded by whitespace).
fn yaml_ignored_mask(line: &str) -> Vec<bool> {
    let bytes = line.as_bytes();
    let mut mask = vec![false; bytes.len()];
    let mut quote: Option<u8> = None;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            mask[i] = true;
            if q == b'"' && b == b'\\' && i + 1 < bytes.len() {
                mask[i + 1] = true;
                i += 2;
                continue;
            }
            if b == q {
                if q == b'\'' && i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                    mask[i + 1] = true;
                    i += 2;
                    continue;
                }
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            quote = Some(b);
            mask[i] = true;
        } else if b == b'#' && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t') {
            for m in &mut mask[i..] {
                *m = true;
            }
            break;
        }
        i += 1;
    }
    mask
}

/// Scan YAML node properties (`!tag`, `&anchor`, `*alias`) starting at `start`.
/// `allow_alias` is false at key-start positions (tags only there).
fn scan_yaml_properties(
    line_idx: usize,
    line: &str,
    mask: &[bool],
    start: usize,
    allow_alias: bool,
    out: &mut Vec<Diagnostic>,
) {
    let bytes = line.as_bytes();
    let ignored = |i: usize| mask.get(i).copied().unwrap_or(false);
    let is_delim = |b: u8| matches!(b, b' ' | b'\t' | b',' | b'[' | b']' | b'{' | b'}');
    let mut pos = start;
    while pos < bytes.len() {
        while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t') {
            pos += 1;
        }
        if pos >= bytes.len() || ignored(pos) {
            break;
        }
        let b = bytes[pos];
        if b == b'!' {
            let mut end = pos + 1;
            while end < bytes.len() && !ignored(end) && !is_delim(bytes[end]) {
                end += 1;
            }
            let token = &line[pos..end];
            let message = if token.starts_with("!!") {
                // validation.structure.unsupported.standard.tag
                "Secondary (`!!`) YAML type tags are not supported in Kotlin project files"
            } else {
                // validation.structure.unsupported.tag
                "Unexpected custom YAML type tag"
            };
            out.push(value_diagnostic(
                line_idx,
                line,
                pos,
                token,
                Severity3::Error,
                "tag-not-supported",
                message.to_string(),
            ));
            pos = end;
            // A tag may be followed by an anchor/alias property.
            continue;
        }
        if (b == b'&' || b == b'*') && allow_alias {
            let next = bytes.get(pos + 1).copied();
            let ident = next.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
            if !ident {
                break;
            }
            let mut end = pos + 1;
            while end < bytes.len() && !ignored(end) && !is_delim(bytes[end]) {
                end += 1;
            }
            let token = &line[pos..end];
            out.push(value_diagnostic(
                line_idx,
                line,
                pos,
                token,
                Severity3::Error,
                "alias-not-supported",
                "YAML anchors/aliases are not supported in Kotlin project files".to_string(),
            ));
            pos = end;
            if b == b'*' {
                break;
            }
            continue;
        }
        break;
    }
}

/// Alias/tag diagnostics for one line.
fn yaml_alias_tag_line(line_idx: usize, line: &str, out: &mut Vec<Diagnostic>) {
    let bytes = line.as_bytes();
    let mask = yaml_ignored_mask(line);
    let ignored = |i: usize| mask.get(i).copied().unwrap_or(false);
    let trimmed = line.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return;
    }
    let base = line.len() - trimmed.len();
    if base >= bytes.len() || ignored(base) {
        return;
    }
    let mut value_starts: Vec<usize> = Vec::new();
    // Key position: first non-space byte (tags only).
    let key_start = base;
    // Sequence markers `- ` (including nested `- - `).
    let mut pos = base;
    loop {
        if bytes.get(pos) != Some(&b'-') {
            break;
        }
        let mut j = pos + 1;
        while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
            j += 1;
        }
        if j > pos + 1 {
            value_starts.push(j);
            pos = j;
            continue;
        }
        break;
    }
    // Mapping colons followed by whitespace/end: value node start.
    for i in 0..bytes.len() {
        if bytes[i] == b':' && !ignored(i) {
            let next = bytes.get(i + 1).copied();
            if next.is_none() || matches!(next, Some(b' ' | b'\t')) {
                let mut j = i + 1;
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                    j += 1;
                }
                value_starts.push(j);
            }
        }
    }
    // Flow collection delimiters: next node start.
    for i in 0..bytes.len() {
        if !ignored(i) && matches!(bytes[i], b'[' | b'{' | b',') {
            let mut j = i + 1;
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                j += 1;
            }
            value_starts.push(j);
        }
    }
    value_starts.sort_unstable();
    value_starts.dedup();
    scan_yaml_properties(line_idx, line, &mask, key_start, false, out);
    for start in value_starts {
        scan_yaml_properties(line_idx, line, &mask, start, true, out);
    }
}

/// Shared YAML structure diagnostics (module.yaml + project.yaml).
fn yaml_structure_diagnostics(text: &str) -> Vec<Diagnostic> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().copied().enumerate() {
        yaml_alias_tag_line(i, line, &mut out);
    }
    let mut seen_content = false;
    let mut reported_multiple = false;
    for (i, line) in lines.iter().copied().enumerate() {
        let raw_trimmed = line.trim_start();
        let is_comment = raw_trimmed.starts_with('#');
        let is_content = !raw_trimmed.is_empty() && !is_comment;
        // MultipleYAMLDocumentsAreNotSupported: second document marker
        // (`---` at column 0) after at least one content line. A leading
        // `---` at the start of the file is not a diagnostic.
        if !reported_multiple
            && line.starts_with("---")
            && seen_content
            && (line.len() == 3 || matches!(line.as_bytes()[3], b' ' | b'\t' | b'#'))
        {
            out.push(line_diagnostic(
                i,
                line,
                Severity3::Error,
                "multiple-yaml-documents",
                "Multiple YAML documents are not supported".to_string(),
            ));
            reported_multiple = true;
        }
        if is_content {
            seen_content = true;
        }
        if !is_content {
            continue;
        }
        let code_line = strip_comment(line).trim_end();
        let trimmed = code_line.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let indent = code_line.len() - trimmed.len();
        let mut content = trimmed;
        let mut content_offset = indent;
        if let Some(rest) = trimmed.strip_prefix('-')
            && (rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t'))
        {
            let lead = rest.len() - rest.trim_start().len();
            content = rest.trim_start();
            content_offset = indent + 1 + lead;
        }
        // MappingKeyIsMissing: `: value`, `:` or `- : value` (colon followed
        // by whitespace/end; `:foo` and `http://` stay clean).
        if content == ":" || content.starts_with(": ") || content.starts_with(":\t") {
            out.push(line_diagnostic(
                i,
                line,
                Severity3::Error,
                "mapping-key-missing",
                "Expected a mapping key".to_string(),
            ));
            continue;
        }
        // CompoundKeysAreNotSupported: explicit key indicator `? ...`.
        if content == "?" || content.starts_with("? ") || content.starts_with("?\t") {
            out.push(line_diagnostic(
                i,
                line,
                Severity3::Error,
                "compound-key-not-supported",
                "Unexpected compound key. Only string keys are supported".to_string(),
            ));
            continue;
        }
        if let Some(colon) = content.find(':') {
            let next = content.as_bytes().get(colon + 1).copied();
            let is_mapping = next.is_none() || matches!(next, Some(b' ' | b'\t'));
            if !is_mapping {
                continue;
            }
            let key = content[..colon].trim_end();
            if key.is_empty() {
                continue;
            }
            // CompoundKeysAreNotSupported: mapping key that is a flow
            // collection (`[a, b]: value` / `{a: b}: value`).
            if key.starts_with('[') || key.starts_with('{') {
                out.push(line_diagnostic(
                    i,
                    line,
                    Severity3::Error,
                    "compound-key-not-supported",
                    "Unexpected compound key. Only string keys are supported".to_string(),
                ));
            }
            // ReferencesAreNotSupportedInKeys: any mapping key containing
            // `${` (official containsReferenceSyntax on the key scalar).
            if key.contains("${") {
                out.push(value_diagnostic(
                    i,
                    line,
                    content_offset,
                    key,
                    Severity3::Warning,
                    "references-not-supported-in-keys",
                    "References are not yet supported in the mapping keys. The string is interpreted literally"
                        .to_string(),
                ));
            }
        }
    }
    out
}

/// Extra host-derived context for the offline inspections that need files
/// outside the current document text (all optional: `None` means the input is
/// unavailable, so the rule is skipped instead of guessing).
#[derive(Default)]
pub struct ModuleContext<'a> {
    /// Declared catalog entries `(key, group:artifact[:version])` from
    /// `catalog.yaml` / `libs.versions.toml` (for AmperCanConvertToCatalogVersion).
    pub catalog_entries: &'a [(String, String)],
    /// `project.yaml` `modules:` entries, when a project file exists above the
    /// module (for AmperModuleNotInProject).
    pub project_modules: Option<&'a [String]>,
    /// Module directory path relative to the project root (`""` for the root
    /// module).
    pub module_dir_rel: Option<&'a str>,
    /// True when the module directory has a source folder (official
    /// AmperEmptyModuleInspection checks `src`, `test`, `src@<platform>`,
    /// `test@<platform>`).
    pub has_source_folder: Option<SourceFolderFn<'a>>,
    /// Project root directory (absolute, `/` separators) — enables the
    /// apply-chain rules (unresolved templates, loop detection, chain-aware
    /// alias qualifiers). `None` skips those rules.
    pub project_root: Option<&'a str>,
    /// Module directory (absolute, `/` separators) — the base for
    /// module-relative apply entries.
    pub module_dir: Option<&'a str>,
    /// Host file reader relative to the project root (memoized by the caller).
    pub read_file: Option<ReadFileFn<'a>>,
    /// Host path-kind probe (used for credential / keystore / module-dir
    /// existence checks).
    pub stat: Option<StatFn<'a>>,
    /// CLI `major.minor`, used to build the official versioned documentation
    /// link in CoordinatesInGradleFormat.
    pub cli_version: Option<&'a str>,
    /// Host project file glob, used to expand `project.yaml` module globs.
    pub find_files: Option<FindFilesFn<'a>>,
}

/// Structural diagnostics for one `module.yaml` text.
pub fn check_module_yaml(text: &str) -> Vec<Diagnostic> {
    module_yaml_diagnostics(
        text,
        &|f| crate::completion::text_gate_bool(text, f),
        &|| crate::completion::text_feature_version(text, "compose"),
        None,
    )
}

/// apply 链感知入口（lib.rs 接线）：门控求值器由调用方沿 apply 链构造
/// （`completion::chain_alias_gates`，memoize 缓存内聚于求值器）。
pub fn check_module_yaml_with_gates(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
) -> Vec<Diagnostic> {
    module_yaml_diagnostics(text, feature_state, compose_version, None)
}

/// Full entry used by the diagnostics provider: gates + host context for the
/// three offline inspections (catalog conversion, empty module, module not in
/// project).
pub fn check_module_yaml_with_context(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    ctx: Option<&ModuleContext>,
) -> Vec<Diagnostic> {
    module_yaml_diagnostics(text, feature_state, compose_version, ctx)
}

fn module_yaml_diagnostics(
    text: &str,
    feature_state: &dyn Fn(&str) -> Option<bool>,
    compose_version: &dyn Fn() -> Option<String>,
    ctx: Option<&ModuleContext>,
) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Module)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    let module_dir_rel = ctx.and_then(|c| c.module_dir_rel);
    let mut out = check(
        text,
        SchemaFile::Module,
        &keys,
        true,
        feature_state,
        compose_version,
        module_dir_rel,
        ctx.and_then(|c| c.cli_version),
    );
    // Batch B2 rules (schema-driven + settings + product), all offline.
    let known_qual = |q: &str| -> bool {
        PLATFORM_NAMES.contains(&q)
            || chain_alias_names(
                text,
                ctx.and_then(|c| c.project_root),
                ctx.and_then(|c| c.module_dir),
                ctx.and_then(|c| c.read_file),
            )
            .iter()
            .any(|a| a == q)
    };
    out.extend(schema_scalar_diagnostics(
        text,
        SchemaFile::Module,
        &known_qual,
    ));
    let (root, dir, read) = match ctx {
        Some(c) => (c.project_root, c.module_dir, c.read_file),
        None => (None, None, None),
    };
    out.extend(feature_version_without_feature_diagnostics(
        text, "compose", root, dir, read,
    ));
    out.extend(feature_version_without_feature_diagnostics(
        text,
        "kotlin.serialization",
        root,
        dir,
        read,
    ));
    out.extend(layout_diagnostics(text));
    out.extend(obsolete_lib_product_type(text));
    out.extend(android_diagnostics(text, root, dir, read));
    out.extend(alias_diagnostics(text));
    out.extend(apply_chain_diagnostics(text, root, dir, read));
    if let Some(ctx) = ctx {
        out.extend(can_convert_to_catalog_version_diagnostics(text, ctx));
        out.extend(empty_module_diagnostics(text, ctx));
        out.extend(module_not_in_project_diagnostics(text, ctx));
        // P3 families: all need the apply chain (template values suppress or
        // satisfy the official triggers), so they run host-context only.
        let (root, dir, read) = (ctx.project_root, ctx.module_dir, ctx.read_file);
        out.extend(publishing_diagnostics(text, root, dir, read));
        out.extend(android_signing_diagnostics(
            text,
            root,
            dir,
            read,
            ctx.stat,
            ctx.project_root,
        ));
        out.extend(jvm_release_too_low_diagnostics(text, root, dir, read));
        out.extend(credentials_file_diagnostics(
            text, root, dir, read, ctx.stat,
        ));
        out.extend(java_incremental_diagnostics(text, root, dir, read));
        out.extend(module_dependency_diagnostics(text, ctx));
    }
    out
}

// ---- Batch B2: offline diagnostics family ----
//
// Trigger semantics for every rule below were verified against the CLI
// sources (`C:/Users/develop/Desktop/workspaces/amper/sources`:
// `frontend/schema/src/org/jetbrains/amper/frontend/tree/reading/*`,
// `frontend-api/src/org/jetbrains/amper/frontend/{types,schema}/*`) and the
// decompiled official plugin (`_ref_official-plugin/decompiled/amper/...`).
// Message wording is the official bundle text
// (`SchemaBundle.properties`), quoted verbatim. Rules whose official trigger
// is NOT verifiable offline are deliberately NOT implemented — see the
// DESCOPE notes at the bottom of this section.

/// Official `Platform` schema values (= pretty names, `Platform.kt` of
/// frontend-api: `schemaValue = pretty`). Includes `common` (COMMON is a
/// Platform value and therefore passes the official UnknownQualifiers filter).
const PLATFORM_NAMES: &[&str] = &[
    "common",
    "jvm",
    "android",
    "web",
    "js",
    "wasmJs",
    "wasmWasi",
    "native",
    "linux",
    "linuxX64",
    "linuxArm64",
    "apple",
    "tvos",
    "tvosArm64",
    "tvosX64",
    "tvosSimulatorArm64",
    "macos",
    "macosX64",
    "macosArm64",
    "ios",
    "iosArm64",
    "iosSimulatorArm64",
    "iosX64",
    "watchos",
    "watchosArm64",
    "watchosArm32",
    "watchosDeviceArm64",
    "watchosSimulatorArm64",
    "mingw",
    "mingwX64",
    "androidNative",
    "androidNativeArm32",
    "androidNativeArm64",
    "androidNativeX64",
    "androidNativeX86",
];

/// Official leaf platforms (`Platform.isLeaf = true`, Platform.kt:26-70).
const PLATFORM_LEAVES: &[&str] = &[
    "jvm",
    "android",
    "js",
    "wasmJs",
    "wasmWasi",
    "linuxX64",
    "linuxArm64",
    "tvosArm64",
    "tvosX64",
    "tvosSimulatorArm64",
    "macosX64",
    "macosArm64",
    "iosArm64",
    "iosSimulatorArm64",
    "iosX64",
    "watchosArm64",
    "watchosArm32",
    "watchosDeviceArm64",
    "watchosSimulatorArm64",
    "mingwX64",
    "androidNativeArm32",
    "androidNativeArm64",
    "androidNativeX64",
    "androidNativeX86",
];

/// Official `leaves` of a platform: itself when leaf, otherwise every
/// leaf whose ancestor chain (platform_ancestors) contains it.
fn platform_leaves_of(p: &str) -> Vec<&'static str> {
    if PLATFORM_LEAVES.contains(&p) {
        return vec![];
    }
    PLATFORM_LEAVES
        .iter()
        .copied()
        .filter(|l| platform_ancestors(l).contains(&p))
        .collect()
}

/// Schema-driven scalar diagnostics (module.yaml / project.yaml): enum
/// membership, boolean/integer parse, null literals, value-shape mismatches,
/// `${}`-reference syntax and unknown qualifiers.
///
/// Evidence:
/// - UnknownEnumValue: parseScalars.kt parseEnum — value not in the enum
///   declaration (`isIncludedIntoJsonSchema && !isOutdated` only affects the
///   suggestion list, membership decides), Error.
/// - UnexpectedValue: parseScalars.kt BooleanType/IntType
///   `toBooleanStrictOrNull`/`toIntOrNull` failure → `Expected: {render}`,
///   Error. render(): boolean gets the ` ( "true" | "false" )` syntax suffix,
///   integer renders plain ("integer").
/// - TypeMismatch: parseNode.kt reportUnexpectedValue when the value shape
///   does not match the schema type → `Expected \`{render}\`, but got
///   \`{mapping {}|sequence []|scalar}\``; implemented for Bool/Int targets
///   only (their render is stable; string/enum renders depend on semantics
///   metadata this generated schema model does not carry).
/// - UnexpectedNull: parseNode.kt — unquoted `null` scalar on a non-nullable
///   property; stringlike (String/Enum/Path) targets get the "Use quotes…"
///   variant, Error.
/// - Reference syntax: parseReference.kt — `${` without `}` →
///   ReferenceMissesClosingBrace; blank reference → ReferenceIsEmpty;
///   `$`/`{` inside → NestedReferencesAreNotSupported; empty path element →
///   ReferenceSegmentIsEmpty (all Error).
/// - UnknownQualifiers: UnknownQualifiers.kt — a `@qualifier` on any key must
///   be a Platform schemaValue or a declared alias (chain-aware), Error.
///
/// `product.type` is skipped here (already covered by the dedicated
/// product checks with the same official wording above).
fn schema_scalar_diagnostics(
    text: &str,
    file: SchemaFile,
    known_qualifiers: &dyn Fn(&str) -> bool,
) -> Vec<Diagnostic> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut stack: Vec<(usize, Vec<String>)> = Vec::new();
    for (i, line) in lines.iter().copied().enumerate() {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('-') {
            continue;
        }
        let indent = line.len() - trimmed.len();
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        let Some(colon) = trimmed.find(':') else {
            continue;
        };
        // Skip lines that look like coordinates (`key` containing ':').
        if trimmed[colon + 1..].trim_start().starts_with(':') {
            continue;
        }
        let raw_key = trimmed[..colon].trim();
        let key = unquote(raw_key);
        let (byte_start, value) = value_after_colon(line);
        // Qualifier check runs on the RAW key (official PlatformCtx traces
        // the qualifier on the key element).
        if let Some((bare, qual)) = raw_key.split_once('@')
            && plain_ident_key(unquote(bare))
        {
            if qual.contains('+') {
                // P3 MultipleQualifiersAreNotSupported (parseObject.kt
                // parsePropertyKeyContexts, supportContexts true): the context
                // part after the first `@` contains `+`; do not also emit
                // unknown-qualifier for the same key.
                let key_start = line.find(raw_key).unwrap_or(indent);
                out.push(value_diagnostic(
                    i,
                    line,
                    key_start,
                    raw_key,
                    Severity3::Error,
                    "multiple-qualifiers-not-supported",
                    "Multiple qualifiers are not supported yet".to_string(),
                ));
            } else if !known_qualifiers(qual) {
                // product.unknown.qualifier = "Unknown qualifier: `{0}`"
                let qual_start = line.find('@').unwrap_or(0);
                let qual_end = qual_start + 1 + qual.len();
                let s = utf16_col(line, qual_start);
                out.push(
                    Diagnostic::new(
                        Range {
                            start: Position::new(i as u32, s),
                            end: Position::new(
                                i as u32,
                                s + line[qual_start..qual_end].encode_utf16().count() as u32,
                            ),
                        },
                        Severity3::Error.to_sdk(),
                        format!("Unknown qualifier: `{qual}`"),
                    )
                    .code("unknown-qualifier"),
                );
            }
        }
        let norm = normalize_schema_path(&[key.to_string()])
            .into_iter()
            .next()
            .unwrap_or_else(|| key.to_string());
        let parent: Vec<String> = stack.last().map(|(_, p)| p.clone()).unwrap_or_default();
        let refs: Vec<&str> = parent.iter().map(String::as_str).collect();
        // product.type / product scalar handled by the dedicated rules.
        if !(parent.is_empty() && norm == "product")
            && !(parent.len() == 1 && parent[0] == "product" && norm == "type")
            && schema_data::known_in(file, &refs, &norm)
            && let Some(entry) = schema_data::find_in(file, &refs, &norm)
        {
            if !entry.deprecated.is_empty() {
                // DiagnoseDeprecatedDeclarations: deprecated properties report
                // their @DeprecatedSchema message at the key trace.
                let key_start = line.find(raw_key).unwrap_or(indent);
                out.push(value_diagnostic(
                    i,
                    line,
                    key_start,
                    raw_key,
                    if entry.deprecated_error {
                        Severity3::Error
                    } else {
                        Severity3::Warning
                    },
                    "deprecated-property",
                    entry.deprecated.to_string(),
                ));
            }
            let v = value.trim();
            if !v.is_empty() {
                // The first deeper content line decides the block-child
                // shape (official parseNode.kt value-shape mismatch).
                let next = lines[i + 1..].iter().copied().find(|l| {
                    let t = l.trim_start();
                    !t.is_empty() && !t.starts_with('#')
                });
                check_scalar_entry(i, line, byte_start, v, &entry, next, &mut out);
            }
            // `key:` with nothing after it is handled by
            // schema_metadata_diagnostics (MissingValue, using render_missing).
        }
        if schema_data::branch_in(file, &refs, &norm) {
            let mut path = parent;
            path.push(norm);
            stack.push((indent, path));
        }
    }
    out.extend(schema_metadata_diagnostics(text, file));
    out
}

#[derive(Clone, Copy, PartialEq)]
enum MetaScopeKind {
    Root,
    Object,
    List,
    Map,
}

struct MetaScope {
    kind: MetaScopeKind,
    path: Vec<String>,
    /// Scope stays open while a line's raw indent is strictly greater.
    bound: Option<usize>,
    present: Vec<String>,
    anchor_line: usize,
    skip_required: bool,
}

fn meta_path_skip_required(path: &[String]) -> bool {
    path.first().is_some_and(|p| {
        matches!(
            p.as_str(),
            "product" | "dependencies" | "plugins" | "mavenPlugins" | "tasks"
        )
    })
}

fn emit_missing_required(
    file: SchemaFile,
    scope: &MetaScope,
    lines: &[&str],
    out: &mut Vec<Diagnostic>,
) {
    if scope.kind != MetaScopeKind::Object || scope.skip_required || scope.path.is_empty() {
        return;
    }
    let refs: Vec<&str> = scope.path.iter().map(String::as_str).collect();
    let entries = schema_data::entries_in(file, &refs);
    let mut missing: Vec<&str> = entries
        .iter()
        .filter(|e| e.required && e.name != "product" && !scope.present.iter().any(|p| p == e.name))
        .map(|e| e.name)
        .collect();
    if missing.is_empty() {
        return;
    }
    missing.sort_unstable();
    missing.dedup();
    let line_idx = scope.anchor_line.min(lines.len().saturating_sub(1));
    let msg = if missing.len() == 1 {
        format!("No value for required property `{}`.", missing[0])
    } else {
        let list = missing
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("No value for required properties: {list}.")
    };
    out.push(line_diagnostic(
        line_idx,
        lines.get(line_idx).copied().unwrap_or(""),
        Severity3::Error,
        "no-value-for-required-property",
        msg,
    ));
}

/// Schema-metadata-driven tree diagnostics using the generated metadata:
/// - MissingValue: `key:` with no value and no deeper block (`Expected a
///   value: \`{type.render(onlyNested=true)}\``, exact render from generated
///   `render_missing`).
/// - NoValueForRequiredProperty: object missing required (no-default)
///   properties, grouped per object trace (`No value for required property
///   \`x\`.` / `No value for required properties: \`a\`, \`b\`.`).
/// - ExpectedKeyValue / ExpectedSingleKeyValuePair: map-typed property parsed
///   from a sequence (YAML mapping-list form), item must be a single key-value
///   mapping (`Expected a key-value pair, but got \`{0}\`` — the CLI prints
///   the literal placeholder; CLI-verified probe alias-badshape).
fn schema_metadata_diagnostics(text: &str, file: SchemaFile) -> Vec<Diagnostic> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut stack: Vec<MetaScope> = vec![MetaScope {
        kind: MetaScopeKind::Root,
        path: Vec::new(),
        bound: None,
        present: Vec::new(),
        anchor_line: lines.len().saturating_sub(1),
        skip_required: false,
    }];
    let next_content_line = |from: usize| -> Option<usize> {
        (from + 1..lines.len()).find(|&j| {
            let t = lines[j].trim_start();
            !t.is_empty() && !t.starts_with('#')
        })
    };
    for (i, line) in lines.iter().copied().enumerate() {
        let t = line.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let raw_indent = line.len() - t.len();
        let is_item = t == "-" || t.starts_with("- ");
        let (content, content_indent) = if is_item {
            let rest = &t[1..];
            let lead = rest.len() - rest.trim_start().len();
            (rest.trim_start(), raw_indent + 1 + lead)
        } else {
            (t, raw_indent)
        };
        // Close scopes whose container has ended.
        while let Some(top) = stack.last() {
            let stays = match top.bound {
                None => true,
                Some(b) => raw_indent > b,
            };
            if stays {
                break;
            }
            let popped = stack.pop().unwrap();
            emit_missing_required(file, &popped, &lines, &mut out);
        }
        let top_kind = stack.last().map(|s| s.kind).unwrap_or(MetaScopeKind::Root);
        if is_item && top_kind == MetaScopeKind::List {
            let list_path = stack.last().unwrap().path.clone();
            let parent_skip = stack.last().unwrap().skip_required;
            let skip =
                parent_skip || meta_path_skip_required(&list_path) || content.starts_with('{');
            let refs: Vec<&str> = list_path.iter().map(String::as_str).collect();
            let entries = schema_data::entries_in(file, &refs);
            let mut present = Vec::new();
            let is_flow = content.starts_with('{');
            let content_key = content
                .split_once(':')
                .map(|(k, _)| unquote(k.trim()).to_string());
            if !is_flow && content_key.is_none() {
                // Scalar shorthand sets the object's shorthand property.
                for e in entries.iter().filter(|e| e.shorthand) {
                    present.push(e.name.to_string());
                }
            }
            let mut item_scope = MetaScope {
                kind: MetaScopeKind::Object,
                path: list_path,
                bound: Some(raw_indent),
                present,
                anchor_line: i,
                skip_required: skip,
            };
            let mut process_key = if !is_flow {
                content_key.map(|_| (content.to_string(), content_indent))
            } else {
                None
            };
            // Handle the first key of the item mapping inline.
            if let Some((key_content, key_indent)) = process_key.take() {
                let mut tmp_stack = vec![item_scope];
                process_metadata_key(
                    file,
                    &lines,
                    i,
                    line,
                    &key_content,
                    key_indent,
                    &mut tmp_stack,
                    &mut out,
                    &next_content_line,
                );
                item_scope = tmp_stack.pop().unwrap();
                stack.push(item_scope);
            } else {
                stack.push(item_scope);
            }
            continue;
        }
        if is_item && top_kind == MetaScopeKind::Map {
            let line_content_start = line.len() - content.len();
            if content.is_empty() || (!content.contains(':') && !content.starts_with('{')) {
                out.push(value_diagnostic(
                    i,
                    line,
                    line_content_start,
                    content,
                    Severity3::Error,
                    "expected-key-value",
                    "Expected a key-value pair, but got `{0}`".to_string(),
                ));
            } else if content.starts_with('{') && content.ends_with('}') {
                let inner = &content[1..content.len() - 1];
                let mut depth = 0i32;
                let mut commas = 0usize;
                for ch in inner.chars() {
                    match ch {
                        '{' | '[' => depth += 1,
                        '}' | ']' => depth -= 1,
                        ',' if depth == 0 => commas += 1,
                        _ => {}
                    }
                }
                if commas > 0 {
                    out.push(line_diagnostic(
                        i,
                        line,
                        Severity3::Error,
                        "expected-single-key-value-pair",
                        "Expected a single key-value pair".to_string(),
                    ));
                }
            } else {
                let first_has_colon = content.contains(':');
                let mut keys = usize::from(first_has_colon);
                for next in lines[i + 1..].iter() {
                    let nt = next.trim_start();
                    if nt.is_empty() || nt.starts_with('#') {
                        continue;
                    }
                    let nindent = next.len() - nt.len();
                    if nindent <= raw_indent {
                        break;
                    }
                    if nindent == content_indent && nt.contains(':') && !nt.starts_with('-') {
                        keys += 1;
                    }
                }
                if keys > 1 {
                    out.push(line_diagnostic(
                        i,
                        line,
                        Severity3::Error,
                        "expected-single-key-value-pair",
                        "Expected a single key-value pair".to_string(),
                    ));
                }
            }
            let map_path = stack.last().unwrap().path.clone();
            stack.push(MetaScope {
                kind: MetaScopeKind::Object,
                path: map_path,
                bound: Some(raw_indent),
                present: Vec::new(),
                anchor_line: i,
                skip_required: true,
            });
            continue;
        }
        if is_item {
            // A list item under an object/list scope that was not a mapping
            // list item (e.g. scalar list values) — nothing to check.
            continue;
        }
        process_metadata_key(
            file,
            &lines,
            i,
            line,
            content,
            content_indent,
            &mut stack,
            &mut out,
            &next_content_line,
        );
    }
    while let Some(popped) = stack.pop() {
        emit_missing_required(file, &popped, &lines, &mut out);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn process_metadata_key(
    file: SchemaFile,
    lines: &[&str],
    i: usize,
    line: &str,
    content: &str,
    content_indent: usize,
    stack: &mut Vec<MetaScope>,
    out: &mut Vec<Diagnostic>,
    next_content_line: &dyn Fn(usize) -> Option<usize>,
) {
    let Some(top) = stack.last_mut() else {
        return;
    };
    if !matches!(top.kind, MetaScopeKind::Object | MetaScopeKind::Root) {
        return;
    }
    if content.starts_with('{') || content.starts_with('[') {
        return;
    }
    let Some(colon) = content.find(':') else {
        return;
    };
    let raw_key = content[..colon].trim();
    let key = unquote(raw_key);
    if key.is_empty()
        || !key
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return;
    }
    let parent_path = top.path.clone();
    let refs: Vec<&str> = parent_path.iter().map(String::as_str).collect();
    let norm = normalize_schema_path(&[key.to_string()])
        .into_iter()
        .next()
        .unwrap_or_else(|| key.to_string());
    let known = schema_data::known_in(file, &refs, &norm);
    let entry = known
        .then(|| schema_data::find_in(file, &refs, &norm))
        .flatten();
    if known && !top.present.contains(&norm) {
        top.present.push(norm.clone());
    }
    let parent_skip = top.skip_required;
    let in_product = parent_path.first().is_some_and(|p| p == "product")
        || (parent_path.is_empty() && norm == "product");
    let value = strip_comment(&content[colon + 1..]).trim();
    let next_idx = next_content_line(i);
    let deeper = next_idx.is_some_and(|j| {
        let nt = lines[j].trim_start();
        lines[j].len() - nt.len() > content_indent
    });
    if let Some(entry) = entry {
        if entry.map && value.starts_with('[') && value.ends_with(']') {
            // Inline flow sequence for a map-typed property: same
            // parseMapFromSequence item rules as the block form.
            let inner = &value[1..value.len() - 1];
            let mut depth = 0i32;
            let mut start = 0usize;
            let mut items = Vec::new();
            for (idx, ch) in inner.char_indices() {
                match ch {
                    '{' | '[' => depth += 1,
                    '}' | ']' => depth -= 1,
                    ',' if depth == 0 => {
                        items.push(inner[start..idx].trim());
                        start = idx + 1;
                    }
                    _ => {}
                }
            }
            if !inner.trim().is_empty() {
                items.push(inner[start..].trim());
            }
            for item in items {
                if item.starts_with('{') && item.ends_with('}') {
                    let mut d = 0i32;
                    let mut commas = 0usize;
                    for ch in item[1..item.len() - 1].chars() {
                        match ch {
                            '{' | '[' => d += 1,
                            '}' | ']' => d -= 1,
                            ',' if d == 0 => commas += 1,
                            _ => {}
                        }
                    }
                    if commas > 0 {
                        out.push(line_diagnostic(
                            i,
                            line,
                            Severity3::Error,
                            "expected-single-key-value-pair",
                            "Expected a single key-value pair".to_string(),
                        ));
                    }
                } else if !item.is_empty() {
                    out.push(line_diagnostic(
                        i,
                        line,
                        Severity3::Error,
                        "expected-key-value",
                        "Expected a key-value pair, but got `{0}`".to_string(),
                    ));
                }
            }
        } else if value.is_empty() && !deeper && !in_product {
            let (byte_start, _) = value_after_colon(line);
            let byte_start = if line.contains(content) {
                let off = line.rfind(content).unwrap_or(0);
                off + colon
                    + 1
                    + (content[colon + 1..].len() - content[colon + 1..].trim_start().len())
            } else {
                byte_start
            };
            out.push(value_diagnostic(
                i,
                line,
                byte_start.min(line.len()),
                "",
                Severity3::Error,
                "missing-value",
                format!("Expected a value: `{}`", entry.render_missing),
            ));
        } else if deeper && !in_product {
            let child_path = {
                let mut p = parent_path.clone();
                p.push(norm.clone());
                p
            };
            let child_exists = entry.map
                || matches!(entry.kind, Kind::List(_))
                || schema_data::branch_in(file, &refs, &norm);
            if child_exists {
                let kind = if entry.map {
                    MetaScopeKind::Map
                } else if matches!(entry.kind, Kind::List(_)) {
                    MetaScopeKind::List
                } else {
                    MetaScopeKind::Object
                };
                let skip = parent_skip || meta_path_skip_required(&child_path);
                let anchor = next_idx.unwrap_or(i);
                stack.push(MetaScope {
                    kind,
                    path: child_path,
                    bound: Some(content_indent),
                    present: Vec::new(),
                    anchor_line: anchor,
                    skip_required: skip,
                });
            }
        }
    }
}

fn plain_ident_key(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Shape of the first deeper content line after a key: 1 = mapping child,
/// 2 = sequence child, 0 = none.
fn block_child_shape(line_indent: usize, next: Option<&str>) -> u8 {
    let Some(next) = next else {
        return 0;
    };
    let t = next.trim_start();
    let indent = next.len() - t.len();
    if indent <= line_indent {
        return 0;
    }
    if t.starts_with('-') {
        2
    } else if t.contains(':') {
        1
    } else {
        0
    }
}

fn check_scalar_entry(
    i: usize,
    line: &str,
    byte_start: usize,
    value: &str,
    entry: &schema_data::Entry,
    next: Option<&str>,
    out: &mut Vec<Diagnostic>,
) {
    let kind = &entry.kind;
    // `${}` reference syntax is checked before type parsing (official
    // parseNode.kt parses references first for every scalar).
    if value.contains("${") {
        let syntax_problems = reference_syntax_problems(value);
        if !syntax_problems.is_empty() {
            for (code, msg) in syntax_problems {
                out.push(value_diagnostic(
                    i,
                    line,
                    byte_start,
                    value,
                    Severity3::Error,
                    code,
                    msg,
                ));
            }
            return;
        }
        // Parse-mode vs CLI-mode reconciliation (readTree.kt:47): the CLI
        // default is `ReferencesParsingMode.IgnoreButWarn`, which reports
        // `ReferencesAreNotSupported` (Warning) for any well-formed reference
        // syntax; this plugin's Parse-mode `${...}` syntax checks above fire
        // first for malformed syntax, so the Warning is emitted only when
        // those checks found nothing.
        let ref_text = unquote(value);
        if !entry.interpolatable && interpolation_parts_count(ref_text) > 1 {
            // parseReference.kt TypeDoesNotSupportInterpolation: parsed
            // `parts.size() > 1` (2+ references or text outside `${...}`) on
            // a type that is not StringInterpolatableType. Generated
            // render_bare supplies the official type.render(includeSyntax=false)
            // name for every kind (Bool/Int/Enum/Path/Object/List/Map/...).
            out.push(value_diagnostic(
                i,
                line,
                byte_start,
                value,
                Severity3::Error,
                "type-does-not-support-interpolation",
                format!(
                    "Value of type \"{}\" doesn't support string interpolation",
                    entry.render_bare
                ),
            ));
            return;
        }
        out.push(value_diagnostic(
            i,
            line,
            byte_start,
            value,
            Severity3::Warning,
            "references-not-supported",
            "References are not yet supported in this file. The string is interpreted literally"
                .to_string(),
        ));
        return;
    }
    // YAML null literal (parseNode.kt: unquoted `null`/`~`).
    let unquoted = value.trim_matches('"').trim_matches('\'');
    let quoted = value != unquoted;
    if !quoted && (value == "null" || value == "~") {
        let stringlike = matches!(kind, Kind::Str | Kind::Enum(_));
        let msg = if stringlike {
            "`null` value is unexpected here. Use quotes to treat it like a regular literal"
        } else {
            "`null` value is unexpected here"
        };
        out.push(value_diagnostic(
            i,
            line,
            byte_start,
            value,
            Severity3::Error,
            "unexpected-null",
            msg.to_string(),
        ));
        return;
    }
    let shape = block_child_shape(line.len() - line.trim_start().len(), next);
    match kind {
        Kind::Bool => {
            if value.starts_with('{') || value.starts_with('[') || shape != 0 {
                out.push(type_mismatch(
                    i,
                    line,
                    byte_start,
                    value,
                    "boolean ( \"true\" | \"false\" )",
                    shape,
                ));
                return;
            }
            let v = unquoted;
            if v != "true" && v != "false" {
                out.push(value_diagnostic(
                    i,
                    line,
                    byte_start,
                    value,
                    Severity3::Error,
                    "unexpected-value",
                    "Expected: boolean ( \"true\" | \"false\" )".to_string(),
                ));
            }
        }
        Kind::Int => {
            if value.starts_with('{') || value.starts_with('[') || shape != 0 {
                out.push(type_mismatch(i, line, byte_start, value, "integer", shape));
                return;
            }
            // Official IntType uses Kotlin Int (32-bit) via toIntOrNull.
            if unquoted.parse::<i32>().is_err() {
                out.push(value_diagnostic(
                    i,
                    line,
                    byte_start,
                    value,
                    Severity3::Error,
                    "unexpected-value",
                    "Expected: integer".to_string(),
                ));
            }
        }
        Kind::Str | Kind::Enum(_) | Kind::Variant => {
            if value.starts_with('{')
                || value.starts_with('[')
                || (matches!(kind, Kind::Str) && shape != 0)
            {
                out.push(type_mismatch(
                    i,
                    line,
                    byte_start,
                    value,
                    if matches!(kind, Kind::Str) {
                        "string"
                    } else {
                        "enum"
                    },
                    shape,
                ));
                return;
            }
            // UnknownEnumValue (parseScalars.kt parseEnum): membership in the
            // enum declaration decides; the official suggestion list filters
            // `isIncludedIntoJsonSchema && !isOutdated` entries, which this
            // generated model cannot distinguish (full list rendered).
            if let Kind::Enum(values) = kind
                && !values.contains(&unquoted)
            {
                out.push(value_diagnostic(
                    i,
                    line,
                    byte_start,
                    value,
                    Severity3::Error,
                    "unknown-enum-value",
                    format!(
                        "Unknown value `{unquoted}`. Expected one of: {}",
                        values.join(", ")
                    ),
                ));
            }
        }
        Kind::Object | Kind::List(_) => {
            // A plain scalar where an object/list is expected — TypeMismatch
            // render for complex shapes is not modeled here.
        }
    }
}

/// Number of `StringInterpolationNode.Part` pieces parseReference.kt builds
/// for a syntactically valid scalar: non-empty text runs plus one part per
/// `${...}` reference. `> 1` means string interpolation.
fn interpolation_parts_count(text: &str) -> usize {
    let mut parts = 0usize;
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        if start > 0 {
            parts += 1;
        }
        let after = &rest[start + 2..];
        let Some(close) = after.find('}') else {
            break;
        };
        parts += 1;
        rest = &after[close + 1..];
    }
    if !rest.is_empty() {
        parts += 1;
    }
    parts
}

fn type_mismatch(
    i: usize,
    line: &str,
    byte_start: usize,
    value: &str,
    expected: &str,
    shape: u8,
) -> Diagnostic {
    let got = if value.starts_with('{') || shape == 1 {
        "mapping {}"
    } else if value.starts_with('[') || shape == 2 {
        "sequence []"
    } else {
        "scalar"
    };
    value_diagnostic(
        i,
        line,
        byte_start,
        value,
        Severity3::Error,
        "type-mismatch",
        format!("Expected `{expected}`, but got `{got}`"),
    )
}

/// Reference syntax problems (parseReference.kt ReferenceSyntax regex
/// `\$\{(?<reference>[^}\n]*)(?<closingBrace>})?`), reported in the official
/// order per match.
fn reference_syntax_problems(value: &str) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    let mut rest = value;
    while let Some(start) = rest.find("${") {
        let after = &rest[start + 2..];
        let Some(close) = after.find('}') else {
            out.push((
                "reference-missing-closing-brace",
                "Missing closing brace `}` for the reference.".to_string(),
            ));
            break;
        };
        let reference = &after[..close];
        if reference.trim().is_empty() {
            // validation.reference.empty
            out.push(("reference-empty", "Empty reference".to_string()));
        } else if reference.contains('$') || reference.contains('{') {
            // validation.reference.nested
            out.push((
                "reference-nested",
                "Nesting references is not supported".to_string(),
            ));
        } else if reference.split('.').any(|s| s.is_empty()) {
            // validation.reference.empty.element
            out.push((
                "reference-segment-empty",
                "Empty reference path element".to_string(),
            ));
        }
        rest = &after[close + 1..];
    }
    out
}

// ---- settings fragment scanning (compose / serialization rules) ----

/// One `key: value` line inside a `settings` / `test-settings` block, with
/// its indented path (keys kept raw — qualifiers like `settings@jvm` stay
/// part of the path so fragments stay distinguishable).
struct UeKv {
    indent: usize,
    path: Vec<String>,
    value: String,
    line_idx: usize,
}

/// Scan the `settings`/`test-settings` top-level blocks of `text`.
/// Mirrors completion::settings_kv_lines but keeps both block kinds and
/// records line indices.
fn settings_kvs(text: &str) -> Vec<UeKv> {
    let mut out = Vec::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut active: bool = false; // inside a settings block
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        let Some((key, value)) = t.split_once(':') else {
            continue;
        };
        let (key, value) = (unquote(key.trim()), strip_comment(value).trim());
        if indent == 0 {
            let bare = normalize_top_key(key).unwrap_or(key);
            if (bare == "settings") && value.is_empty() {
                active = true;
                // The block header is part of the path: [settings(@frag), ...]
                stack = vec![(0, key.to_string())];
            } else {
                active = false;
                stack.clear();
            }
            continue;
        }
        if !active {
            continue;
        }
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        let mut path: Vec<String> = stack.iter().map(|(_, k)| k.clone()).collect();
        path.push(key.to_string());
        out.push(UeKv {
            indent,
            path,
            value: value.to_string(),
            line_idx: i,
        });
        if value.is_empty() {
            stack.push((indent, key.to_string()));
        }
    }
    out
}

/// The fragment selector of a settings path: `settings@jvm.compose.version`
/// → `@jvm`; plain `settings.compose.version` → `""`. `test-settings` blocks
/// fold onto test fragments (`test-settings.compose.version` → `@test`).
fn fragment_of(path: &[String]) -> String {
    let first = path.first().map(String::as_str).unwrap_or("");
    if first == "test-settings" {
        return "@test".to_string();
    }
    match first.split_once('@') {
        Some(("settings", q)) => format!("@{q}"),
        _ => String::new(),
    }
}

/// Whether a `<feature>` (`compose`, `kotlin.serialization`) is enabled for
/// fragment `frag`, resolved in ONE document (chain continuation is done by
/// the caller mirroring completion::feature_state_via_chain). Returns
/// Some(true/false) on an explicit `enabled` line or `feature: enabled|true`
/// / `feature: false` shorthand, None when absent.
fn feature_enabled_in_doc(kvs: &[UeKv], frag: &str, feature: &str) -> Option<bool> {
    for kv in kvs {
        if fragment_of(&kv.path) != frag {
            continue;
        }
        let joined = kv.path[1..].join(".");
        if joined == feature {
            match kv.value.as_str() {
                "enabled" | "true" => return Some(true),
                "false" => return Some(false),
                _ => continue,
            }
        }
        if joined == format!("{feature}.enabled") {
            return match kv.value.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => continue,
            };
        }
    }
    None
}

/// The `<feature>.version` value + location for fragment `frag`.
fn feature_version_in_doc(kvs: &[UeKv], frag: &str, feature: &str) -> Option<(usize, String)> {
    kvs.iter()
        .find(|kv| {
            fragment_of(&kv.path) == frag
                && kv.path[1..].join(".") == format!("{feature}.version")
                && !kv.value.is_empty()
        })
        .map(|kv| (kv.line_idx, kv.value.clone()))
}

/// ComposeVersionWithoutCompose / SerializationVersionWithoutSerialization
/// (compose.kt ComposeVersionWithDisabledCompose +
/// SerializationVersionWithDisabledSerialization factories, both Warning):
/// the feature's `version` is explicitly set while the feature's `enabled`
/// is not true FOR THE SAME fragment (both features default to
/// `enabled = false`, so an absent `enabled` means disabled).
///
/// Chain-aware: an `enabled` value on the apply chain counts (dsm_mobile
/// deep-merge semantics, same as the alias gates). A `version` set only in a
/// template does NOT trigger (official `isExplicitlySet && !isSetInTemplate`
/// — the version must be explicitly set in the module file itself).
fn feature_version_without_feature_diagnostics(
    text: &str,
    feature: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    let kvs = settings_kvs(text);
    let lines: Vec<&str> = text.lines().collect();
    // Fragments mentioned in this document.
    let mut frags: Vec<String> = Vec::new();
    for kv in &kvs {
        let f = fragment_of(&kv.path);
        if !f.is_empty() || kv.path.len() > 1 {
            let f = if f.is_empty() {
                // plain settings block
                String::new()
            } else {
                f
            };
            if !frags.contains(&f) {
                frags.push(f);
            }
        }
    }
    let mut out = Vec::new();
    for frag in &frags {
        let Some((line_idx, _version)) = feature_version_in_doc(&kvs, frag, feature) else {
            continue;
        };
        match feature_enabled_in_doc(&kvs, frag, feature) {
            Some(true) => continue,
            Some(false) => {}
            None => {
                // Absent in this doc: check the apply chain.
                if chain_feature_enabled(root, dir, text, frag, feature, read) == Some(true) {
                    continue;
                }
            }
        }
        let (code, message) = if feature == "compose" {
            // compose.version.without.compose
            (
                "compose-version-without-compose",
                "Compose version is specified, but Compose is disabled",
            )
        } else {
            // kotlin.serialization.is.disabled is a different message (catalog
            // dependency unavailability); the version diagnostic is
            // serialization.version.without.serialization.
            (
                "serialization-version-without-serialization",
                "A custom kotlinx.serialization version is specified, but the serialization plugin is disabled",
            )
        };
        out.push(line_diagnostic(
            line_idx,
            lines.get(line_idx).copied().unwrap_or(""),
            Severity3::Warning,
            code,
            message.to_string(),
        ));
    }
    out
}

/// Chain-aware feature-enabled resolution for one fragment: mirrors
/// completion::feature_state_via_chain (own doc first, then apply templates,
/// cycle-guarded by a visited set).
fn chain_feature_enabled(
    root: &str,
    dir: &str,
    text: &str,
    frag: &str,
    feature: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<bool> {
    let kvs = settings_kvs(text);
    if let Some(v) = feature_enabled_in_doc(&kvs, frag, feature) {
        return Some(v);
    }
    let mut visited = std::collections::HashSet::new();
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue;
        }
        if let Some(t) = read(&path) {
            let tdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if let Some(v) = chain_feature_enabled(root, &tdir, &t, frag, feature, read) {
                return Some(v);
            }
        }
    }
    None
}

// ---- product / layout / android checks ----

/// ObsoleteLibProductType (Warning): `product.type` `lib` is officially
/// deprecated (`obsolete.product.type.lib`); dedicated factory verified on
/// the decompiled ProductType.kt / ObsoleteLibProductTypeDiagnosticsFactory.
fn obsolete_lib_product_type(text: &str) -> Vec<Diagnostic> {
    let Some(info) = product_type_info(text) else {
        return Vec::new();
    };
    if info.value == "lib" {
        vec![value_diagnostic(
            info.line_idx,
            info.line,
            info.byte_start,
            info.value,
            Severity3::Warning,
            "obsolete-lib-product-type",
            "Product type `lib` was renamed to `kmp/lib`".to_string(),
        )]
    } else {
        Vec::new()
    }
}

/// UnsupportedLayout (Error): top-level `layout: maven-like` with
/// product.type not in {jvm/app, jvm/lib}
/// (UnsupportedLayoutDiagnosticFactory). `layout: amper` is officially
/// deprecated via @DeprecatedSchema(isError = true) on AmperLayout.AMPER →
/// DeprecatedEnumValue (message from `obsolete.module.layout.amper`).
/// Layout is a top-level module property (root.kt:51-52), default `amper`.
fn layout_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let ptype = product_type_info(text).map(|i| i.value.to_string());
    for (i, raw) in text.lines().enumerate() {
        if top_key(raw) != Some("layout") {
            continue;
        }
        let value = raw
            .split_once(':')
            .map(|(_, v)| strip_comment(v).trim().trim_matches('"').trim_matches('\''))
            .unwrap_or("");
        if value == "amper" {
            out.push(line_diagnostic(
                i,
                raw,
                Severity3::Error,
                "deprecated-enum-value",
                "Module layout `amper` was renamed to `default`".to_string(),
            ));
        } else if value == "maven-like" {
            let supported = ptype
                .as_deref()
                .map(|t| t == "jvm/app" || t == "jvm/lib")
                .unwrap_or(false);
            if !supported {
                out.push(line_diagnostic(
                    i,
                    raw,
                    Severity3::Error,
                    "unsupported-layout",
                    "Module layout `maven-like` is only supported in JVM modules (`jvm/app` or `jvm/lib`)".to_string(),
                ));
            }
        }
    }
    out
}

/// Android settings checks (module.yaml):
/// - AndroidApplicationIdMissing (Error): android/app product without
///   settings.android.applicationId anywhere in the apply chain
///   (AndroidApplicationIdMissingFactory: `applicationId == null` after
///   chain merge).
/// - AndroidSettingCannotBeNull (Error): explicit `null` for
///   applicationId/namespace (AndroidSettingsCannotBeNullFactory).
fn android_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let mut out = Vec::new(); // Explicit null settings (current document only: an explicit null here
    // overrides any chain value by official deep-merge semantics).
    let kvs = settings_kvs(text);
    let lines: Vec<&str> = text.lines().collect();
    for kv in &kvs {
        let joined = kv.path[1..].join(".");
        let name = if let Some(rest) = joined.strip_prefix("android.") {
            rest
        } else {
            continue;
        };
        if name != "applicationId" && name != "namespace" {
            continue;
        }
        if kv.value == "null" || kv.value == "~" {
            let line = lines.get(kv.line_idx).copied().unwrap_or("");
            out.push(line_diagnostic(
                kv.line_idx,
                line,
                Severity3::Error,
                "android-setting-cannot-be-null",
                format!("Android setting `{name}` cannot be set to null"),
            ));
        }
    }
    // Missing applicationId for android/app (chain-aware; skipped without
    // host context — without the apply chain the official rule cannot be
    // evaluated and a plain text check would false-positive on
    // template-provided applicationId).
    if root.is_none() || dir.is_none() || read.is_none() {
        return out;
    }
    let Some(info) = product_type_info(text) else {
        return out;
    };
    if info.value != "android/app" {
        return out;
    }
    let has_app_id = |doc: &str| -> bool {
        settings_kvs(doc)
            .iter()
            .any(|kv| kv.path[1..].join(".") == "android.applicationId" && !kv.value.is_empty())
    };
    let mut found = has_app_id(text);
    if !found && let (Some(root), Some(dir), Some(read)) = (root, dir, read) {
        let mut visited = std::collections::HashSet::new();
        for entry in crate::runconfigs::apply_entries(text) {
            let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
            if path.is_empty() || !visited.insert(path.clone()) {
                continue;
            }
            if let Some(t) = read(&path)
                && has_app_id(&t)
            {
                found = true;
                break;
            }
        }
    }
    if !found {
        out.push(value_diagnostic(
            info.line_idx,
            info.line,
            info.byte_start,
            info.value,
            Severity3::Error,
            "android-application-id-missing",
            "Android applications require setting `android.applicationId`".to_string(),
        ));
    }
    out
}

// ---- alias checks (settings.aliases) ----

/// Alias names declared in one document (top-level `aliases:` map keys,
/// root.kt: `val aliases by nullableValue<Map<TraceableString,
/// List<TraceableEnum<Platform>>>>`), used chain-aware as known qualifiers
/// for UnknownQualifiers.
fn alias_names_in_doc(text: &str) -> Vec<String> {
    parse_aliases_block(text)
        .iter()
        .map(|a| a.name.clone())
        .collect()
}

/// One parsed `aliases:` entry: name line + platform items with lines.
struct AliasEntry {
    name: String,
    name_line: usize,
    items: Vec<(String, usize)>,
}

/// Parse the top-level `aliases:` block (name → [platform, ...],
/// block or inline list; comments stripped).
fn parse_aliases_block(text: &str) -> Vec<AliasEntry> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<AliasEntry> = Vec::new();
    let mut in_aliases = false;
    let mut aliases_indent = 0usize;
    let mut current: Option<AliasEntry> = None;
    for (i, raw) in lines.iter().copied().enumerate() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        if indent == 0 {
            if let Some(a) = current.take() {
                out.push(a);
            }
            in_aliases = top_key(raw) == Some("aliases");
            if in_aliases {
                aliases_indent = 0;
            }
            continue;
        }
        if !in_aliases {
            continue;
        }
        if indent <= aliases_indent {
            if let Some(a) = current.take() {
                out.push(a);
            }
            in_aliases = false;
            continue;
        }
        if let Some(item) = t.strip_prefix("- ") {
            let item = strip_comment(item.trim()).trim();
            let item = item.trim_matches('"').trim_matches('\'');
            if !item.is_empty()
                && let Some(a) = current.as_mut()
            {
                a.items.push((item.to_string(), i));
            }
            continue;
        }
        let Some((key, value)) = t.split_once(':') else {
            continue;
        };
        let (key, value) = (unquote(key.trim()), strip_comment(value).trim());
        if let Some(a) = current.take() {
            out.push(a);
        }
        current = Some(AliasEntry {
            name: key.to_string(),
            name_line: i,
            items: Vec::new(),
        });
        let v = value.trim();
        if v.starts_with('[') && v.ends_with(']') {
            for item in v[1..v.len() - 1].split(',') {
                let item = item.trim().trim_matches('"').trim_matches('\'');
                if !item.is_empty()
                    && let Some(a) = current.as_mut()
                {
                    a.items.push((item.to_string(), i));
                }
            }
        }
    }
    if let Some(a) = current.take() {
        out.push(a);
    }
    out
}

/// Chain-aware alias-name set: this document plus every template on the
/// apply chain (cycle-guarded). Empty (no read/root) → local names only.
fn chain_alias_names(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<String> {
    let mut out = alias_names_in_doc(text);
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return out;
    };
    let mut visited = std::collections::HashSet::new();
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue;
        }
        if let Some(t) = read(&path) {
            for n in alias_names_in_doc(&t) {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    out
}

/// Alias family diagnostics (AliasesKt.mapAliasesToLeaves, all Error):
/// AliasUsesNonLeafPlatform, AliasUsesUndeclaredPlatform, AliasIsEmpty —
/// evaluated against the product's declared leaf platforms.
fn alias_diagnostics(text: &str) -> Vec<Diagnostic> {
    let lines: Vec<&str> = text.lines().collect();
    let aliases = parse_aliases_block(text);
    if aliases.is_empty() {
        return Vec::new();
    }
    // Product leaf set (official productLeafPlatforms = leaves of every
    // declared product platform, AliasesKt).
    let Some(info) = product_type_info(text) else {
        return Vec::new();
    };
    let product_platforms: Vec<String> = info.platforms.clone();
    let mut product_leaves: Vec<&'static str> = Vec::new();
    for p in &product_platforms {
        let p = p.as_str();
        if let Some(l) = PLATFORM_LEAVES.iter().find(|l| **l == p) {
            if !product_leaves.contains(l) {
                product_leaves.push(l);
            }
        } else {
            for l in platform_leaves_of(p) {
                if !product_leaves.contains(&l) {
                    product_leaves.push(l);
                }
            }
        }
    }
    let mut out = Vec::new();
    for a in aliases {
        // Non-leaf platforms in the alias list.
        for (p, li) in &a.items {
            let p = p.as_str();
            if !PLATFORM_LEAVES.contains(&p) && PLATFORM_NAMES.contains(&p) {
                out.push(line_diagnostic(
                    *li,
                    lines.get(*li).copied().unwrap_or(""),
                    Severity3::Error,
                    "alias-uses-non-leaf-platform",
                    format!(
                        "Alias `{}` uses non-leaf platform `{p}`, which is not supported at the moment",
                        a.name
                    ),
                ));
            }
        }
        // Leaf platforms not declared in the product.
        for (p, li) in &a.items {
            let p = p.as_str();
            if PLATFORM_LEAVES.contains(&p) && !product_leaves.contains(&p) {
                out.push(line_diagnostic(
                    *li,
                    lines.get(*li).copied().unwrap_or(""),
                    Severity3::Error,
                    "alias-uses-undeclared-platform",
                    format!(
                        "Alias `{}` uses platform `{p}`, that is undeclared in the current product",
                        a.name
                    ),
                ));
            }
        }
        // Expansion ∩ product leaves empty.
        let mut expanded: Vec<&'static str> = Vec::new();
        for (p, _) in &a.items {
            let p = p.as_str();
            if PLATFORM_LEAVES.contains(&p) {
                if let Some(l) = PLATFORM_LEAVES.iter().find(|l| **l == p)
                    && !expanded.contains(l)
                {
                    expanded.push(l);
                }
            } else {
                for l in platform_leaves_of(p) {
                    if !expanded.contains(&l) {
                        expanded.push(l);
                    }
                }
            }
        }
        if !expanded.iter().any(|l| product_leaves.contains(l)) {
            out.push(line_diagnostic(
                a.name_line,
                lines.get(a.name_line).copied().unwrap_or(""),
                Severity3::Error,
                "alias-is-empty",
                format!(
                    "Alias `{}` should have at least one platform present in the current product",
                    a.name
                ),
            ));
        }
    }
    out
}

// ---- apply-chain: unresolved templates / template application loops ----

/// UnresolvedTemplate (Error, buildContext.kt) and TemplateApplicationLoop
/// (Error): walk the apply chain from this module; an entry whose file cannot
/// be read is an unresolved template, an entry that re-enters a visited
/// template is a loop.
fn apply_chain_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    fn walk(
        root: &str,
        dir: &str,
        doc: &str,
        read: &dyn Fn(&str) -> Option<String>,
        visited: &mut Vec<String>,
        lines: &[&str],
        out: &mut Vec<Diagnostic>,
    ) {
        for entry in crate::runconfigs::apply_entries(doc) {
            let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
            if path.is_empty() {
                continue;
            }
            // Loop: this template was already applied on the chain.
            if visited.contains(&path) {
                let mut chain = visited.clone();
                chain.push(path.clone());
                let line_idx = apply_entry_line(doc, &entry);
                out.push(line_diagnostic(
                    line_idx,
                    lines.get(line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "template-application-loop",
                    format!("Template application loop detected: {}", chain.join(" -> ")),
                ));
                continue;
            }
            let Some(t) = read(&path) else {
                // unresolved.template = "Cannot find template file `{0}`"
                let line_idx = apply_entry_line(doc, &entry);
                out.push(line_diagnostic(
                    line_idx,
                    lines.get(line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "unresolved-template",
                    format!("Cannot find template file `{entry}`"),
                ));
                continue;
            };
            let tdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            visited.push(path);
            walk(root, &tdir, &t, read, visited, lines, out);
            visited.pop();
        }
    }
    let mut visited: Vec<String> = Vec::new();
    walk(root, dir, text, read, &mut visited, &lines, &mut out);
    // P3 TemplateNameWithoutPostfix (templates.kt): current-document apply
    // entries only (template-internal entries do not map to this document's
    // lines). Fires only when the resolved template file exists, its
    // extension is not `amper`, and the path does not end with
    // `.module-template.yaml`; missing files are handled by
    // UnresolvedTemplate above.
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || read(&path).is_none() {
            continue;
        }
        let file_name = path.rsplit(['/', '\\']).next().unwrap_or(path.as_str());
        let extension = file_name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
        if extension != "amper" && !path.ends_with(".module-template.yaml") {
            let line_idx = apply_entry_line(text, &entry);
            out.push(line_diagnostic(
                line_idx,
                lines.get(line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "template-name-without-postfix",
                "Template names should have a `.module-template.yaml` suffix. Skipping the suffix might result in incorrect functioning of the Kotlin Toolchain."
                    .to_string(),
            ));
        }
    }
    out
}

/// Line index of an apply entry within `doc` (first `apply:`-section line
/// containing the entry text).
fn apply_entry_line(doc: &str, entry: &str) -> usize {
    let mut in_apply = false;
    for (i, raw) in doc.lines().enumerate() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if let Some(rest) = t.strip_prefix("apply:") {
            in_apply = rest.trim().is_empty() || rest.trim().starts_with('[');
            if rest.contains(entry) {
                return i;
            }
            continue;
        }
        if in_apply && t.contains(entry) {
            return i;
        }
        if in_apply && raw.len() - t.len() == 0 && !t.starts_with('-') {
            in_apply = false;
        }
    }
    0
}

// ---- project.yaml modules checks ----

/// One parsed `modules:` entry with its line.
struct ModuleEntry {
    text: String,
    line_idx: usize,
}

fn project_module_entries(text: &str) -> Vec<ModuleEntry> {
    let mut out = Vec::new();
    let mut in_modules = false;
    let mut modules_indent = 0usize;
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim_start();
        let indent = raw.len() - t.len();
        if !in_modules {
            if top_key(raw) == Some("modules") {
                let value = raw
                    .split_once(':')
                    .map(|(_, v)| strip_comment(v).trim())
                    .unwrap_or("");
                if value.starts_with('[') && value.ends_with(']') {
                    for item in value[1..value.len() - 1].split(',') {
                        let item = strip_comment(item.trim())
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'');
                        if !item.is_empty() {
                            out.push(ModuleEntry {
                                text: item.to_string(),
                                line_idx: i,
                            });
                        }
                    }
                    break;
                }
                in_modules = true;
                modules_indent = indent;
            }
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if indent <= modules_indent {
            break;
        }
        if let Some(item) = t.strip_prefix('-') {
            let item = strip_comment(item.trim()).trim();
            let item = item.trim_matches('"').trim_matches('\'');
            if !item.is_empty() {
                out.push(ModuleEntry {
                    text: item.to_string(),
                    line_idx: i,
                });
            }
        }
    }
    out
}

/// ProjectDiagnosticId family over `project.yaml` `modules:` entries
/// (StandaloneAmperProjectContext.kt, levels per official calls):
/// - ModuleListShouldBeSorted (WeakWarning): entries not sorted by their
///   trimmed text (the official SortProjectModuleListFix sorts by
///   `extractSortKey` = trimmed item text, natural string order).
/// - DoubleStarNotSupportedInGlobs (Error): `**` in an entry.
/// - InvalidPathBackslash (Error) / InvalidProjectRootRelativePath (Error):
///   the entries are path-typed values (DiagnosePathsKt.diagnoseRawPath /
///   diagnoseProjectRootRelativePath in the decompiled ParseScalars).
/// - ModuleRootIsIncludedByDefault (WeakWarning): an entry resolving to the
///   project root itself.
/// - ModuleDirectoryIsNotUnderRoot (Error): a path escaping the project root.
/// - ModuleReferenceIsNotDirectory (Error) /
///   ModuleDirectoryHasNoModuleFile (Error) /
///   UnresolvedModuleDeclaration (Error): fs-backed, skipped when `stat` is
///   unavailable.
/// - ProjectHasNoModules (Warning): no root module file and no resolvable
///   module entries.
///
/// Java `Glob` syntax validation for the common errors the CLI surfaces
/// through `PatternSyntaxException`: unmatched `[` / `{` (message text and
/// caret line match the measured CLI 0.15.0 output, e.g. `//[abc` ->
/// "Missing '] near index 5\\n//[abc\\n     ^").
fn validate_java_glob(pattern: &str) -> Result<(), String> {
    let chars: Vec<char> = pattern.chars().collect();
    let len = chars.len();
    let format_err = |close: char| -> String {
        let idx = len.saturating_sub(1);
        format!(
            "Missing '{close} near index {idx}\n{pattern}\n{}^",
            " ".repeat(idx)
        )
    };
    let mut i = 0;
    while i < len {
        match chars[i] {
            '\\' => {
                if i + 1 >= len {
                    let idx = len.saturating_sub(1);
                    return Err(format!(
                        "Trailing '\\' near index {idx}\n{pattern}\n{}^",
                        " ".repeat(idx)
                    ));
                }
                i += 2;
                continue;
            }
            '[' => {
                let mut j = i + 1;
                if j < len && (chars[j] == b'!' as char || chars[j] == b'^' as char) {
                    j += 1;
                }
                if j < len && chars[j] == ']' {
                    j += 1;
                }
                let mut closed = false;
                while j < len {
                    if chars[j] == '\\' {
                        j += 2;
                        continue;
                    }
                    if chars[j] == ']' {
                        closed = true;
                        break;
                    }
                    j += 1;
                }
                if !closed {
                    return Err(format_err(']'));
                }
                i = j + 1;
                continue;
            }
            '{' => {
                let mut depth = 1usize;
                let mut j = i + 1;
                while j < len && depth > 0 {
                    if chars[j] == '\\' {
                        j += 2;
                        continue;
                    }
                    if chars[j] == '{' {
                        depth += 1;
                    } else if chars[j] == '}' {
                        depth -= 1;
                    }
                    j += 1;
                }
                if depth > 0 {
                    return Err(format_err('}'));
                }
                i = j;
                continue;
            }
            _ => i += 1,
        }
    }
    Ok(())
}

fn expand_braces(pattern: &str) -> Vec<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut depth = 0usize;
    let mut open = None;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 2;
                continue;
            }
            '{' => {
                if depth == 0 {
                    open = Some(i);
                }
                depth += 1;
            }
            '}' if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    let start = open.expect("open brace");
                    let prefix: String = chars[..start].iter().collect();
                    let suffix: String = chars[i + 1..].iter().collect();
                    let inner: String = chars[start + 1..i].iter().collect();
                    let mut alts = Vec::new();
                    let mut cur = String::new();
                    let mut d = 0usize;
                    let inner_chars: Vec<char> = inner.chars().collect();
                    let mut k = 0;
                    while k < inner_chars.len() {
                        let c = inner_chars[k];
                        if c == '\\' && k + 1 < inner_chars.len() {
                            cur.push(c);
                            cur.push(inner_chars[k + 1]);
                            k += 2;
                            continue;
                        }
                        if c == '{' {
                            d += 1;
                        } else if c == '}' {
                            d = d.saturating_sub(1);
                        }
                        if c == ',' && d == 0 {
                            alts.push(cur.clone());
                            cur.clear();
                        } else {
                            cur.push(c);
                        }
                        k += 1;
                    }
                    alts.push(cur);
                    let mut out = Vec::new();
                    for alt in alts {
                        let combined = format!("{prefix}{alt}{suffix}");
                        for p in expand_braces(&combined) {
                            if out.len() < 256 {
                                out.push(p);
                            }
                        }
                    }
                    return out;
                }
            }
            _ => {}
        }
        i += 1;
    }
    vec![pattern.to_string()]
}

fn glob_char_class_match(class: &[char], ch: char) -> bool {
    let mut idx = 0;
    let mut negate = false;
    if class.first().is_some_and(|c| *c == '!' || *c == '^') {
        negate = true;
        idx = 1;
    }
    let mut matched = false;
    while idx < class.len() {
        let c = class[idx];
        if c == '\\' && idx + 1 < class.len() {
            if class[idx + 1] == ch {
                matched = true;
            }
            idx += 2;
            continue;
        }
        if idx + 2 < class.len() && class[idx + 1] == '-' && class[idx + 2] != ']' {
            let lo = c;
            let hi = class[idx + 2];
            if lo <= ch && ch <= hi {
                matched = true;
            }
            idx += 3;
            continue;
        }
        if c == ch {
            matched = true;
        }
        idx += 1;
    }
    matched != negate
}

fn glob_segment_match(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star: Option<(usize, usize)> = None;
    while ti < t.len() {
        if pi < p.len() {
            match p[pi] {
                '*' => {
                    star = Some((pi, ti));
                    pi += 1;
                    continue;
                }
                '?' => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                '\\' if pi + 1 < p.len() => {
                    if p[pi + 1] == t[ti] {
                        pi += 2;
                        ti += 1;
                        continue;
                    }
                }
                '[' => {
                    let mut end = pi + 1;
                    if end < p.len() && (p[end] == '!' || p[end] == '^') {
                        end += 1;
                    }
                    if end < p.len() && p[end] == ']' {
                        end += 1;
                    }
                    while end < p.len() && p[end] != ']' {
                        if p[end] == '\\' {
                            end += 1;
                        }
                        end += 1;
                    }
                    if end < p.len() && glob_char_class_match(&p[pi + 1..end], t[ti]) {
                        pi = end + 1;
                        ti += 1;
                        continue;
                    }
                }
                c if c == t[ti] => {
                    pi += 1;
                    ti += 1;
                    continue;
                }
                _ => {}
            }
        }
        if let Some((sp, st)) = star {
            pi = sp + 1;
            ti = st + 1;
            star = Some((sp, st + 1));
            continue;
        }
        return false;
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

/// Java `java.nio.file.Glob` match over a relative path (`/`-separated).
fn java_glob_match(pattern: &str, path: &str) -> bool {
    let path_segs: Vec<&str> = path.split('/').collect();
    for alt in expand_braces(pattern) {
        let pat_segs: Vec<&str> = alt.split('/').collect();
        if pat_segs.len() == path_segs.len()
            && pat_segs
                .iter()
                .zip(path_segs.iter())
                .all(|(p, t)| glob_segment_match(p, t))
        {
            return true;
        }
    }
    false
}

/// `stat` is `Some(|path| -> Option<FileKind>)`; `None` skips the fs-backed
/// rules instead of guessing.
pub fn project_modules_diagnostics(
    text: &str,
    root: Option<&str>,
    stat: Option<StatFn<'_>>,
    find_files: Option<FindFilesFn<'_>>,
) -> Vec<Diagnostic> {
    let entries = project_module_entries(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    // ModuleListShouldBeSorted — compare consecutive trimmed texts.
    for w in entries.windows(2) {
        if w[0].text.as_str() > w[1].text.as_str() {
            out.push(line_diagnostic(
                w[0].line_idx,
                lines.get(w[0].line_idx).copied().unwrap_or(""),
                Severity3::WeakWarning,
                "module-list-should-be-sorted",
                "It is recommended to sort the `modules` list alphabetically. This reduces the chance of Git conflicts and makes it easier to visually locate a module in the list."
                    .to_string(),
            ));
            break;
        }
    }
    let mut resolved_any = false;
    for e in &entries {
        let entry = e.text.trim();
        if entry.is_empty() {
            continue;
        }
        // DoubleStarNotSupportedInGlobs.
        if entry.contains("**") {
            out.push(line_diagnostic(
                e.line_idx,
                lines.get(e.line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "double-star-in-globs",
                format!(
                    "Unsupported `**` in module glob pattern `{entry}`. Use multiple single-level `*` segments instead to specify the depth exactly."
                ),
            ));
            continue;
        }
        // Glob entries: official resolveModuleFilesRecursively builds
        // `"{entry}/{module.yaml,module.amper}"` with java.nio Glob, then
        // walks descendants. `hasGlobCharacters` includes * ? [ ] { }.
        let is_glob = entry.contains(['*', '?', '[', ']', '{', '}']);
        if is_glob {
            if let Err(msg) = validate_java_glob(entry) {
                out.push(line_diagnostic(
                    e.line_idx,
                    lines.get(e.line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "invalid-glob-pattern",
                    format!("Invalid glob pattern `{entry}`: {msg}"),
                ));
                continue;
            }
            let (Some(find), Some(_)) = (find_files, root) else {
                continue;
            };
            let module_file_glob = format!("{entry}/{{module.yaml,module.amper}}");
            let mut files = find("**/module.yaml", 500);
            files.extend(find("**/module.amper", 500));
            if !files.iter().any(|p| java_glob_match(&module_file_glob, p)) {
                out.push(line_diagnostic(
                    e.line_idx,
                    lines.get(e.line_idx).copied().unwrap_or(""),
                    Severity3::WeakWarning,
                    "glob-matches-nothing",
                    format!(
                        "Glob pattern `{entry}` doesn't match any Kotlin module directory under the project root"
                    ),
                ));
            }
            continue;
        }
        // InvalidPathBackslash / InvalidProjectRootRelativePath
        // (DiagnosePathsKt: every `\` occurrence; every `.`/`..` segment).
        if entry.contains('\\') {
            out.push(line_diagnostic(
                e.line_idx,
                lines.get(e.line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "invalid-path-backslash",
                "Backslash `\\` is not permitted in the path value, use forward slashes `/` instead"
                    .to_string(),
            ));
            continue;
        }
        let segs: Vec<&str> = entry.split('/').filter(|s| !s.is_empty()).collect();
        // InvalidProjectRootRelativePath does not stop the resolution pass
        // (officially parse-time and resolution-time checks both report).
        if segs.iter().any(|s| *s == "." || *s == "..") {
            out.push(line_diagnostic(
                e.line_idx,
                lines.get(e.line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "invalid-project-root-relative-path",
                "`'.'` and `'..'` are not permitted in `//`-paths".to_string(),
            ));
        }
        // ModuleRootIsIncludedByDefault: entry resolves to the project root.
        if segs.is_empty() || entry == "." || entry == "./" {
            out.push(line_diagnostic(
                e.line_idx,
                lines.get(e.line_idx).copied().unwrap_or(""),
                Severity3::WeakWarning,
                "module-root-included-by-default",
                "The root module is included by default".to_string(),
            ));
            continue;
        }
        // Escaping the root: too many `..` segments.
        let mut depth = 0i32;
        let mut escapes = false;
        for s in &segs {
            if *s == ".." {
                depth -= 1;
                if depth < 0 {
                    escapes = true;
                    break;
                }
            } else {
                depth += 1;
            }
        }
        if escapes {
            out.push(line_diagnostic(
                e.line_idx,
                lines.get(e.line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "module-directory-not-under-root",
                format!("Directory `{entry}` is not under the project root"),
            ));
            continue;
        }
        // fs-backed resolution (official resolveModuleFileOrNull order).
        let Some(stat) = stat else {
            continue;
        };
        let Some(root) = root else {
            continue;
        };
        let dir_path = format!("{root}/{}", segs.join("/"));
        match stat(&dir_path) {
            Some(openidea_plugin::FileKind::Directory) => {
                let has_module_file = ["module.yaml", "module.amper"]
                    .iter()
                    .any(|f| stat(&format!("{dir_path}/{f}")).is_some());
                if has_module_file {
                    resolved_any = true;
                } else {
                    out.push(line_diagnostic(
                        e.line_idx,
                        lines.get(e.line_idx).copied().unwrap_or(""),
                        Severity3::Error,
                        "module-directory-no-module-file",
                        format!("Directory `{entry}` doesn't contain a Kotlin module file"),
                    ));
                }
            }
            Some(openidea_plugin::FileKind::File) => {
                out.push(line_diagnostic(
                    e.line_idx,
                    lines.get(e.line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "module-reference-not-directory",
                    format!("`{entry}` is not a directory"),
                ));
            }
            // Symlinks/others: the host kind is ambiguous (a symlink to a
            // module directory is legal) — conservative skip.
            Some(_) => {
                resolved_any = true;
            }
            None => {
                out.push(line_diagnostic(
                    e.line_idx,
                    lines.get(e.line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "unresolved-module-declaration",
                    format!("Cannot find module file in `{entry}`"),
                ));
            }
        }
    }
    // ProjectHasNoModules: no resolvable entries (an empty/absent modules
    // list resolves to none) AND no root module file.
    if !resolved_any
        && let Some(stat) = stat
        && let Some(root) = root
        && !["module.yaml", "module.amper"]
            .iter()
            .any(|f| stat(&format!("{root}/{f}")).is_some())
    {
        let line_idx = lines.len().saturating_sub(1);
        out.push(line_diagnostic(
            line_idx,
            lines.last().copied().unwrap_or(""),
            Severity3::Warning,
            "project-has-no-modules",
            "Project has no modules: no root module file and no modules listed in the project file"
                .to_string(),
        ));
    }
    out
}

// ---- P3: publishing / signing / JVM-release offline diagnostics ----
//
// Trigger semantics verified on the decompiled official sources:
// - MavenCentralRequirementsCheckingFactory (+ the four problem classes it
//   reports) — `_ref_official-plugin/decompiled/amper/.../diagnostics/`.
// - MandatoryFieldInPropertiesFileMustBePresentFactory + SigningConfiguration
//   Incorrect (android/app, signing.enabled, keys storeFile/keyAlias).
// - JvmReleaseTooLowForDependency + SchemaBundle
//   `module.dependency.with.incompatible.jvm.release` wording.
// All rules are chain-aware: a value provided by an applied template satisfies
// "is set", mirroring the official isSetInTemplate semantics. Without host
// context (`root`/`dir`/`read` all `Some` required) nothing is reported — a
// plain single-document check would false-positive on template-based
// publishing configurations (the schema docs explicitly recommend configuring
// the pom metadata in a common template).

/// A setting value resolved along the apply chain: own doc first, then
/// applied templates (cycle-guarded). Returns the value when found, `None`
/// when the chain provides nothing.
fn chain_setting(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
) -> Option<String> {
    let mut visited = std::collections::HashSet::new();
    chain_setting_inner(text, root, dir, read, prop, &mut visited)
}

fn chain_setting_inner(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
    visited: &mut std::collections::HashSet<String>,
) -> Option<String> {
    for kv in settings_kvs(text) {
        let joined = kv.path[1..].join(".");
        if joined == prop && !kv.value.is_empty() {
            return Some(kv.value);
        }
    }
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue;
        }
        if let Some(t) = read(&path) {
            let tdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if let Some(v) = chain_setting_inner(&t, root, &tdir, read, prop, visited) {
                return Some(v);
            }
        }
    }
    None
}

/// Whether a list-typed setting (`publishing.pom.licenses` /
/// `publishing.pom.developers`) has at least one entry along the apply chain:
/// a `licenses:`/`developers:` block header followed by a deeper `- item`
/// line before the block ends.
fn chain_list_has_entries(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
) -> bool {
    let mut visited = std::collections::HashSet::new();
    chain_list_has_entries_inner(text, root, dir, read, prop, &mut visited)
}

fn chain_list_has_entries_inner(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
    visited: &mut std::collections::HashSet<String>,
) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let mut in_settings = false;
    for (i, raw) in lines.iter().enumerate() {
        if let Some(k) = top_key(raw) {
            in_settings = normalize_top_key(k).is_some();
            continue;
        }
        if !in_settings {
            continue;
        }
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        let mut stack: Vec<(usize, String)> = Vec::new();
        for prev in lines[..i].iter() {
            let pt = prev.trim_start();
            if pt.is_empty() || pt.starts_with('#') || pt.starts_with('-') {
                continue;
            }
            let pindent = prev.len() - pt.len();
            if pindent >= indent {
                continue;
            }
            while stack.last().is_some_and(|(ind, _)| *ind >= pindent) {
                stack.pop();
            }
            if let Some((k, _)) = pt.split_once(':') {
                stack.push((pindent, unquote(k.trim()).to_string()));
            }
        }
        if let Some((k, v)) = t.split_once(':')
            && v.trim().is_empty()
        {
            stack.push((indent, unquote(k.trim()).to_string()));
        }
        let joined: Vec<String> = stack.iter().map(|(_, k)| k.clone()).collect();
        let joined = joined.join(".");
        if !joined.ends_with(prop) {
            continue;
        }
        if !t.ends_with(':') {
            continue;
        }
        for next in lines[i + 1..].iter() {
            let nt = next.trim_start();
            if nt.is_empty() || nt.starts_with('#') {
                continue;
            }
            let nindent = next.len() - nt.len();
            if nindent <= indent {
                break;
            }
            if nt.starts_with('-') {
                return true;
            }
        }
    }
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue;
        }
        if let Some(t) = read(&path) {
            let tdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            if chain_list_has_entries_inner(&t, root, &tdir, read, prop, visited) {
                return true;
            }
        }
    }
    false
}

/// `publishing.enabled`-style state along the chain, distinguishing "absent"
/// (chain provides nothing) from "explicitly false in this document" (fires)
/// and "false from a template" (official isSetInTemplate — does not fire).
fn chain_bool_state(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
) -> Option<bool> {
    let mut visited = std::collections::HashSet::new();
    chain_bool_state_inner(text, root, dir, read, prop, &mut visited)
}

fn chain_bool_state_inner(
    text: &str,
    root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
    prop: &str,
    visited: &mut std::collections::HashSet<String>,
) -> Option<bool> {
    for kv in settings_kvs(text) {
        if kv.path[1..].join(".") == prop {
            return match kv.value.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            };
        }
    }
    // Absent here: a template value counts as "set in template".
    for entry in crate::runconfigs::apply_entries(text) {
        let path = crate::runconfigs::resolve_apply_path(root, dir, &entry);
        if path.is_empty() || !visited.insert(path.clone()) {
            continue;
        }
        if let Some(t) = read(&path) {
            let tdir = std::path::Path::new(&path)
                .parent()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            for kv in settings_kvs(&t) {
                if kv.path[1..].join(".") == prop && !kv.value.is_empty() {
                    return Some(kv.value == "true");
                }
            }
            if let Some(v) = chain_bool_state_inner(&t, root, &tdir, read, prop, visited) {
                return Some(v);
            }
        }
    }
    None
}

/// The `settings.publishing.mavenCentral.enabled: true` line in the current
/// document (whole family anchors on the official mavenCentralEnabledTrace).
fn maven_central_enabled_line(text: &str) -> Option<usize> {
    settings_kvs(text)
        .into_iter()
        .find(|kv| {
            kv.path[1..].join(".") == "publishing.mavenCentral.enabled" && kv.value == "true"
        })
        .map(|kv| kv.line_idx)
}

/// Maven Central publication family (MavenCentralRequirementsCheckingFactory;
/// all rules fire only when `settings.publishing.mavenCentral.enabled` is
/// `true` in the current document):
/// - MavenCentralPublishingEnabledButPublishingDisabled (Warning):
///   `publishing.enabled` not true and not set by a template.
/// - SigningIsRequiredForMavenCentralPublication (Error): `signArtifacts`
///   not true and not set by a template.
/// - SourcesJarIsRequiredForMavenCentralPublication (Error): `publishSources`
///   not true and not set by a template.
/// - RequiredPropertiesMissingForMavenCentralPublication (Error): the
///   official missing-property matrix, sorted by the official path labels.
fn publishing_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    let Some(mc_line) = maven_central_enabled_line(text) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let anchor = lines.get(mc_line).copied().unwrap_or("");
    let mut out = Vec::new();
    let firing = |prop: &str| -> bool {
        // Official: fires when the value is not true AND was not set by a
        // template (isSetInTemplate). Absent anywhere or explicitly false in
        // this document both fire.
        match chain_bool_state(text, root, dir, read, prop) {
            None => true,
            Some(false) => settings_kvs(text)
                .iter()
                .any(|kv| kv.path[1..].join(".") == prop && kv.value == "false"),
            Some(true) => false,
        }
    };
    if firing("publishing.enabled") {
        out.push(line_diagnostic(
            mc_line,
            anchor,
            Severity3::Warning,
            "maven-central-publishing-enabled-but-disabled",
            "Maven Central publishing is enabled, but publishing itself is disabled".to_string(),
        ));
    }
    if firing("publishing.signArtifacts") {
        out.push(line_diagnostic(
            mc_line,
            anchor,
            Severity3::Error,
            "signing-required-for-maven-central",
            "Maven Central requires artifact signatures, but signing is disabled. Enable it using `settings.publishing.signArtifacts`."
                .to_string(),
        ));
    }
    if firing("publishing.publishSources") {
        out.push(line_diagnostic(
            mc_line,
            anchor,
            Severity3::Error,
            "sources-jar-required-for-maven-central",
            "Maven Central requires publishing sources, enable it using `settings.publishing.publishSources`."
                .to_string(),
        ));
    }
    // Required-property matrix (factory order): description only when both
    // module.description and pom.description are unset; scm connection pair
    // only when scm.url is set.
    let mut missing: Vec<&str> = Vec::new();
    let module_description_set = text
        .lines()
        .any(|l| top_key(l) == Some("description") && !value_after_colon(l).1.is_empty())
        || chain_setting(text, root, dir, read, "description").is_some();
    let pom_description = chain_setting(text, root, dir, read, "publishing.pom.description");
    if !module_description_set && pom_description.is_none() {
        missing.push("description");
    }
    for (prop, label) in [
        ("publishing.group", "publishing.group"),
        ("publishing.version", "publishing.version"),
        ("publishing.pom.url", "publishing.pom.url"),
    ] {
        if chain_setting(text, root, dir, read, prop).is_none() {
            missing.push(label);
        }
    }
    if !chain_list_has_entries(text, root, dir, read, "publishing.pom.licenses") {
        missing.push("publishing.pom.licenses");
    }
    if !chain_list_has_entries(text, root, dir, read, "publishing.pom.developers") {
        missing.push("publishing.pom.developers");
    }
    let scm_url = chain_setting(text, root, dir, read, "publishing.pom.scm.url");
    if scm_url.is_none() {
        missing.push("publishing.pom.scm.url");
    }
    if scm_url.is_some() {
        if chain_setting(text, root, dir, read, "publishing.pom.scm.connection").is_none() {
            missing.push("publishing.pom.scm.connection");
        }
        if chain_setting(
            text,
            root,
            dir,
            read,
            "publishing.pom.scm.developerConnection",
        )
        .is_none()
        {
            missing.push("publishing.pom.scm.developerConnection");
        }
    }
    if !missing.is_empty() {
        missing.sort_unstable();
        let list = missing
            .iter()
            .map(|p| format!(" - `{p}`"))
            .collect::<Vec<_>>()
            .join("\n");
        out.push(line_diagnostic(
            mc_line,
            anchor,
            Severity3::Error,
            "required-maven-central-properties",
            format!(
                "The following properties are unset, but required for Maven Central publication:\n{list}"
            ),
        ));
    }
    out
}

/// MandatoryFieldInPropertiesFileMustBePresent (Warning;
/// MandatoryFieldInPropertiesFileMustBePresentFactory via
/// SigningConfigurationIncorrect): android/app with
/// `settings.android.signing.enabled: true` and an existing
/// `android.signing.propertiesFile` (default `keystore.properties`) whose
/// `storeFile`/`keyAlias` values are missing or blank.
fn android_signing_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
    stat: Option<StatFn<'_>>,
    project_root: Option<&str>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    // Official guard: module.type == android/app only.
    match product_type_info(text) {
        Some(info) if info.value == "android/app" => {}
        _ => return Vec::new(),
    }
    // signing.enabled: true anywhere on the chain (non-test android fragment;
    // chain_bool_state scans this document first, then applied templates).
    let enabled_line = settings_kvs(text)
        .iter()
        .find(|kv| kv.path[1..].join(".") == "android.signing.enabled" && kv.value == "true")
        .map(|kv| kv.line_idx);
    if chain_bool_state(text, root, dir, read, "android.signing.enabled") != Some(true) {
        return Vec::new();
    }
    let props_file = chain_setting(text, root, dir, read, "android.signing.propertiesFile")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "keystore.properties".to_string());
    let props_path = format!("{dir}/{props_file}");
    let lines: Vec<&str> = text.lines().collect();
    // Official source: the propertiesFile delegate when explicitly set, else
    // the signing delegate — approximated by the deepest current-document
    // line mentioning the signing block.
    let anchor_line = settings_kvs(text)
        .iter()
        .rev()
        .find(|kv| {
            let j = kv.path[1..].join(".");
            j == "android.signing.propertiesFile" || j == "android.signing.enabled"
        })
        .map(|kv| kv.line_idx)
        .or(enabled_line)
        .unwrap_or(0);
    let anchor = lines.get(anchor_line).copied().unwrap_or("");
    let mut out = Vec::new();
    let props_exists = stat
        .map(|f| f(&props_path).is_some())
        .unwrap_or_else(|| read(&props_path).is_some());
    if !props_exists {
        // SigningEnabledWithoutPropertiesFileFactory (Warning): enabled but
        // the configured properties file does not exist.
        out.push(line_diagnostic(
            anchor_line,
            anchor,
            Severity3::Warning,
            "signing-enabled-without-properties-file",
            format!("Android signing enabled, but `{props_path}` does not exist"),
        ));
        return out;
    }
    let props_text = read(&props_path).unwrap_or_default();
    let props_entries = parse_properties_entries(&props_text);
    let keys: Vec<&str> = props_entries.iter().map(|(k, _)| k.as_str()).collect();
    let value_of = |key: &str| -> Option<String> {
        props_entries
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    // KeystorePropertiesDoesNotContainKeyFactory: all KeystoreProperty
    // entries must be present as keys (even when the value is empty).
    for key in ["storeFile", "storePassword", "keyAlias", "keyPassword"] {
        if !keys.contains(&key) {
            out.push(line_diagnostic(
                anchor_line,
                anchor,
                Severity3::Warning,
                "keystore-properties-does-not-contain-key",
                format!("Properties file `{props_path}` does not contain key `{key}`"),
            ));
        }
    }
    for key in ["storeFile", "keyAlias"] {
        if value_of(key).is_none_or(|v| v.is_empty()) {
            out.push(line_diagnostic(
                anchor_line,
                anchor,
                Severity3::Warning,
                "mandatory-keystore-property",
                format!(
                    "Property value is mandatory for `{key}` in properties file `{props_path}`"
                ),
            ));
        }
    }
    // KeystoreMustExistFactory: storeFile resolves relative to the module dir.
    if let Some(store_file) = value_of("storeFile").filter(|v| !v.trim().is_empty()) {
        let raw = store_file.trim().trim_matches('"').trim_matches('\'');
        let resolved = if let Some(rest) = raw.strip_prefix("//") {
            format!(
                "{}/{}",
                project_root.unwrap_or(root).trim_end_matches('/'),
                rest
            )
        } else {
            format!("{dir}/{raw}")
        };
        if stat.is_some_and(|f| f(&resolved).is_none()) {
            out.push(line_diagnostic(
                anchor_line,
                anchor,
                Severity3::Warning,
                "keystore-file-does-not-exist",
                format!("Keystore file `{raw}` does not exist"),
            ));
        }
    }
    out
}

/// Java `.properties` key/value pairs in file order (comments and blank lines
/// skipped; `=` / `:` / whitespace separators supported).
fn parse_properties_entries(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        let mut sep = None;
        for (i, ch) in line.char_indices() {
            if ch == '=' || ch == ':' {
                sep = Some((i, i + 1));
                break;
            }
            if ch.is_whitespace() {
                sep = Some((i, i + 1));
                break;
            }
        }
        let (k, v) = match sep {
            Some((i, next)) => (
                line[..i].trim(),
                line[next..]
                    .trim_start_matches([' ', '\t', '=', ':'])
                    .trim(),
            ),
            None => (line, ""),
        };
        if !k.is_empty() {
            out.push((k.to_string(), v.to_string()));
        }
    }
    out
}

/// CredentialsFileDoesNotExist / CredentialsFileDoesNotHaveKey (convertParts.kt
/// repository credentials chain: properties value -> file existence -> key
/// membership). Own-document repositories only; applied-template repositories
/// are not merged into the module document's repository list here.
fn credentials_file_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
    stat: Option<StatFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    #[derive(Default)]
    struct CredBlock {
        file: Option<(usize, usize, String)>,
        username_key: Option<(usize, usize, String)>,
        password_key: Option<(usize, usize, String)>,
    }
    let mut blocks: Vec<CredBlock> = Vec::new();
    let mut repos_indent = 0usize;
    let mut repos_active = false;
    let mut cred_indent = 0usize;
    let mut cred_active = false;
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let indent = raw.len() - t.len();
        if let Some(key) = top_key(raw) {
            let bare = unquote(key);
            repos_active = normalize_top_key(bare) == Some("repositories");
            repos_indent = indent;
            cred_active = false;
            continue;
        }
        if !repos_active {
            continue;
        }
        if indent <= repos_indent {
            repos_active = false;
            cred_active = false;
            continue;
        }
        let content = if let Some(rest) = t.strip_prefix("- ") {
            let off = indent + 2;
            if cred_active {
                cred_active = false;
            }
            blocks.push(CredBlock::default());
            (off, rest.trim_start())
        } else {
            (indent, t)
        };
        let (_, content) = content;
        let Some((k, v)) = content.split_once(':') else {
            continue;
        };
        let key = unquote(k.trim());
        let value = strip_comment(v).trim();
        let byte_start = raw
            .find(v.trim_start())
            .unwrap_or_else(|| raw.find(':').map(|p| p + 1).unwrap_or(indent));
        if key == "credentials" && value.is_empty() {
            cred_active = true;
            cred_indent = indent;
            continue;
        }
        if cred_active && indent <= cred_indent {
            cred_active = false;
        }
        if cred_active {
            let Some(block) = blocks.last_mut() else {
                continue;
            };
            let entry = if value.is_empty() {
                None
            } else {
                Some((i, byte_start, unquote(value).to_string()))
            };
            match key {
                "file" => block.file = entry,
                "usernameKey" => block.username_key = entry,
                "passwordKey" => block.password_key = entry,
                _ => {}
            }
        }
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for block in blocks {
        let Some((file_line, file_start, file_value)) = block.file else {
            continue;
        };
        let resolved = if let Some(rest) = file_value.strip_prefix("//") {
            format!("{}/{}", root.trim_end_matches('/'), rest)
        } else if file_value.starts_with('/') {
            file_value.clone()
        } else {
            format!("{dir}/{file_value}")
        };
        let exists = stat
            .map(|f| f(&resolved).is_some())
            .unwrap_or_else(|| read(&resolved).is_some());
        if !exists {
            let line = lines.get(file_line).copied().unwrap_or("");
            out.push(value_diagnostic(
                file_line,
                line,
                file_start,
                &file_value,
                Severity3::Error,
                "credentials-file-does-not-exist",
                format!("Credentials file `{resolved}` does not exist."),
            ));
            continue;
        }
        let Some(props_text) = read(&resolved) else {
            continue;
        };
        let props_entries = parse_properties_entries(&props_text);
        let keys: Vec<&str> = props_entries.iter().map(|(k, _)| k.as_str()).collect();
        for entry in [block.username_key, block.password_key]
            .into_iter()
            .flatten()
        {
            let (line_idx, byte_start, key_value) = entry;
            if !keys.contains(&key_value.as_str()) {
                let available = keys
                    .iter()
                    .map(|k| format!("`{k}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let line = lines.get(line_idx).copied().unwrap_or("");
                out.push(value_diagnostic(
                    line_idx,
                    line,
                    byte_start,
                    &key_value,
                    Severity3::Error,
                    "credentials-file-does-not-have-key",
                    format!(
                        "Credentials file `{resolved}` does not have the key `{key_value}`. Available keys are: [{available}]"
                    ),
                ));
            }
        }
    }
    out
}

/// JavaIncrementalCompilationRequiresJava16Factory (0.15.0 CLI baseline:
/// threshold is JDK 21; message "requires JDK 21 or higher" — measured with
/// probes java-inc-20 / java-inc-21). Only explicit/resolved jdk.version is
/// compared; the default (25) never triggers the rule.
fn java_incremental_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    if chain_bool_state(text, root, dir, read, "java.compileIncrementally") != Some(true) {
        return Vec::new();
    }
    let Some(ver_text) = chain_setting(text, root, dir, read, "jvm.jdk.version") else {
        return Vec::new();
    };
    let Ok(ver) = ver_text.trim().parse::<u32>() else {
        return Vec::new();
    };
    if ver >= 21 {
        return Vec::new();
    }
    let anchor_line = settings_kvs(text)
        .iter()
        .find(|kv| {
            let j = kv.path[1..].join(".");
            (j == "java.compileIncrementally" && kv.value == "true")
                || (j == "jvm.jdk.version" && kv.value.trim() == ver.to_string())
        })
        .map(|kv| kv.line_idx)
        .unwrap_or(0);
    let lines: Vec<&str> = text.lines().collect();
    vec![line_diagnostic(
        anchor_line,
        lines.get(anchor_line).copied().unwrap_or(""),
        Severity3::Error,
        "java-incremental-compilation-requires-java16",
        format!(
            "Java incremental compilation requires JDK 21 or higher, but this module uses JDK {ver}."
        ),
    )]
}

/// One local module dependency with a strictly higher explicit JVM release
/// than this module (JvmReleaseTooLowForDependency trigger material, computed
/// offline from the local files). Shared with the quick-fix family in
/// quickfix.rs.
#[derive(Debug)]
pub struct JvmReleaseMismatch {
    /// Line index of the dependency item in the current document.
    pub dep_line_idx: usize,
    /// Dependency module name (its directory base name, the official
    /// userReadableName shape for path-named modules).
    pub dep_name: String,
    /// Absolute path of the dependency's module.yaml.
    pub dep_module_yaml: String,
    /// This module's explicit `settings.jvm.release`.
    pub own_release: u32,
    /// The dependency's explicit `settings.jvm.release`.
    pub dep_release: u32,
}

/// Local module dependency items (`- //x` / `- ../x` / inline `[...]`) with
/// their lines, top-level `dependencies` section only.
fn local_module_dep_items(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for (i, raw) in text.lines().enumerate() {
        if let Some(k) = top_key(raw) {
            in_deps = normalize_top_key(k) == Some("dependencies");
            continue;
        }
        if !in_deps {
            continue;
        }
        let t = raw.trim_start();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let item = t
            .strip_prefix("- ")
            .map(|s| strip_comment(s).trim().trim_matches('"').to_string());
        if let Some(item) = item {
            out.push((i, item));
        }
    }
    // Inline list form: `dependencies: [//a, ../b]`.
    for (i, raw) in text.lines().enumerate() {
        if top_key(raw) != Some("dependencies") {
            continue;
        }
        let value = raw
            .split_once(':')
            .map(|(_, v)| strip_comment(v).trim())
            .unwrap_or("");
        if value.starts_with('[') && value.ends_with(']') {
            for item in value[1..value.len() - 1].split(',') {
                let item = strip_comment(item.trim())
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                if !item.is_empty() {
                    out.push((i, item));
                }
            }
        }
    }
    out
}

/// Explicit `settings.jvm.release` integer of one module document.
fn explicit_jvm_release(text: &str) -> Option<u32> {
    settings_kvs(text)
        .into_iter()
        .find(|kv| kv.path[1..].join(".") == "jvm.release")
        .and_then(|kv| kv.value.trim().parse::<u32>().ok())
}

/// `(dotted settings path, line, value)` triples of one module document —
/// the fix side (quickfix.rs) looks its replacement lines up here.
pub(crate) fn settings_kv_triples(text: &str) -> Vec<(String, usize, String)> {
    settings_kvs(text)
        .into_iter()
        .map(|kv| (kv.path[1..].join("."), kv.line_idx, kv.value))
        .collect()
}

/// JvmReleaseTooLowForDependency material: compares this module's explicit
/// `settings.jvm.release` with each local module dependency's explicit value.
/// Defaults are deliberately not compared: the official warning also fires on
/// default releases, but the default value is not part of the local file
/// model and guessing it would produce false warnings.
pub fn jvm_release_mismatches(
    text: &str,
    _root: &str,
    dir: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<JvmReleaseMismatch> {
    let Some(own) = explicit_jvm_release(text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (line_idx, item) in local_module_dep_items(text) {
        let Some(dep_yaml) = crate::quickfix::module_dep_target_path_from(dir, &item) else {
            continue;
        };
        let Some(dep_text) = read(&dep_yaml) else {
            continue;
        };
        let Some(dep_rel) = explicit_jvm_release(&dep_text) else {
            continue;
        };
        if dep_rel > own {
            let dep_name = std::path::Path::new(&dep_yaml)
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            out.push(JvmReleaseMismatch {
                dep_line_idx: line_idx,
                dep_name,
                dep_module_yaml: dep_yaml,
                own_release: own,
                dep_release: dep_rel,
            });
        }
    }
    out
}

/// JvmReleaseTooLowForDependency (Warning): exact official wording
/// (`module.dependency.with.incompatible.jvm.release`), anchored on the
/// dependency item (the official MultipleLocationsBuildProblemSource lists
/// the dependency first).
fn jvm_release_too_low_diagnostics(
    text: &str,
    root: Option<&str>,
    dir: Option<&str>,
    read: Option<ReadFileFn<'_>>,
) -> Vec<Diagnostic> {
    let (Some(root), Some(dir), Some(read)) = (root, dir, read) else {
        return Vec::new();
    };
    let own_name = std::path::Path::new(dir)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    jvm_release_mismatches(text, root, dir, read)
        .into_iter()
        .map(|m| {
            line_diagnostic(
                m.dep_line_idx,
                lines.get(m.dep_line_idx).copied().unwrap_or(""),
                Severity3::Warning,
                "jvm-release-too-low",
                format!(
                    "Module `{own_name}` uses JVM release {} but depends on module `{}` with a higher JVM release {}",
                    m.own_release, m.dep_name, m.dep_release
                ),
            )
        })
        .collect()
}

// ---- Module dependency graph family (local module files) ----
//
// Trigger semantics verified against CLI 0.15.0 probes:
// - UnresolvedModuleDependency: message "Cannot find module file in `//path`"
//   (hint variant ". Did you mean `//candidate`?"); path normalized to the
//   project-root `//` form (probe unresolved-rel: `./../missing` -> `//missing`).
// - ModuleDependencyLoopProblem: Error, "Module dependencies loop detected: `a -> b -> a`".
// - ModuleDependencyDoesntHaveNeededPlatforms: Error, "Module `b` does not
//   support compiling to platforms [`jvm`]" (probe dep-platforms2).
// - PublishingSettingsMissingInDependencies: Error, "Module `a` is configured
//   for publishing but depends on module `b` which is not" (probe pub-missing).

fn local_dep_path(item: &str) -> Option<String> {
    let t = strip_comment(item.trim()).trim();
    let path_part = t.split_once(": {").map(|(p, _)| p.trim()).unwrap_or(t);
    let path_part = path_part
        .strip_suffix(':')
        .map(str::trim)
        .unwrap_or(path_part);
    if path_part.starts_with("//") || path_part.starts_with('/') || path_part.starts_with('.') {
        Some(path_part.to_string())
    } else {
        None
    }
}

fn normalize_project_rel(base: &str, path: &str) -> Option<String> {
    let mut segs: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    let rest = path.strip_prefix("//").unwrap_or(path);
    for part in rest.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                segs.pop()?;
            }
            p => segs.push(p),
        }
    }
    Some(segs.join("/"))
}

fn resolve_local_dep_rel(item: &str, module_dir_rel: &str) -> Option<String> {
    let path = local_dep_path(item)?;
    if let Some(rest) = path.strip_prefix("//") {
        return normalize_project_rel("", rest);
    }
    if path.starts_with('/') {
        return None;
    }
    normalize_project_rel(module_dir_rel, &path)
}

fn module_dir_in_list(rel: &str, project_modules: &[String]) -> bool {
    project_modules.iter().any(|m| {
        let entry = normalize_module_entry(m);
        if entry.is_empty() {
            return false;
        }
        if entry.contains(['*', '?', '[', ']', '{', '}']) {
            module_glob_matches(&entry, rel)
        } else {
            entry == rel
        }
    })
}

fn module_dir_abs(root: &str, rel: &str) -> String {
    if rel.is_empty() {
        root.trim_end_matches('/').to_string()
    } else {
        format!("{}/{}", root.trim_end_matches('/'), rel)
    }
}

fn read_module_text(
    root: &str,
    rel: &str,
    read: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let dir = module_dir_abs(root, rel);
    read(&format!("{dir}/module.yaml")).or_else(|| read(&format!("{dir}/module.amper")))
}

fn rel_basename(rel: &str) -> String {
    rel.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(rel)
        .to_string()
}

fn platform_leaf_names(platforms: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for p in platforms {
        if PLATFORM_LEAVES.contains(&p.as_str()) {
            if !out.contains(p) {
                out.push(p.clone());
            }
        } else {
            for leaf in platform_leaves_of(p) {
                if !out.contains(&leaf.to_string()) {
                    out.push(leaf.to_string());
                }
            }
        }
    }
    out
}

fn module_dependency_diagnostics(text: &str, ctx: &ModuleContext<'_>) -> Vec<Diagnostic> {
    let (Some(root), Some(read), Some(module_dir_rel)) =
        (ctx.project_root, ctx.read_file, ctx.module_dir_rel)
    else {
        return Vec::new();
    };
    let Some(project_modules) = ctx.project_modules else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let deps = local_module_dep_items(text);
    let mut out = Vec::new();

    // UnresolvedModuleDependency.
    for (line_idx, item) in &deps {
        let Some(rel) = resolve_local_dep_rel(item, module_dir_rel) else {
            continue;
        };
        if module_dir_in_list(&rel, project_modules) {
            continue;
        }
        let display = format!("//{rel}");
        let hint = project_modules
            .iter()
            .map(|m| normalize_module_entry(m))
            .find(|m| {
                !m.is_empty()
                    && !m.contains(['*', '?', '[', ']', '{', '}'])
                    && rel_basename(m) == rel_basename(&rel)
            });
        let msg = match hint {
            Some(correct) => {
                format!("Cannot find module file in `{display}`. Did you mean `//{correct}`?")
            }
            None => format!("Cannot find module file in `{display}`"),
        };
        out.push(line_diagnostic(
            *line_idx,
            lines.get(*line_idx).copied().unwrap_or(""),
            Severity3::Error,
            "unresolved-module-dependency",
            msg,
        ));
    }

    // ModuleDependencyDoesntHaveNeededPlatforms.
    if let Some(own_info) = product_type_info(text) {
        let own_leaves = platform_leaf_names(&own_info.platforms);
        if !own_leaves.is_empty() {
            for (line_idx, item) in &deps {
                let Some(rel) = resolve_local_dep_rel(item, module_dir_rel) else {
                    continue;
                };
                if !module_dir_in_list(&rel, project_modules) {
                    continue;
                }
                let Some(target_text) = read_module_text(root, &rel, read) else {
                    continue;
                };
                let Some(target_info) = product_type_info(&target_text) else {
                    continue;
                };
                let target_leaves = platform_leaf_names(&target_info.platforms);
                if target_leaves.is_empty() {
                    continue;
                }
                let unsupported: Vec<&str> = own_leaves
                    .iter()
                    .filter(|p| !target_leaves.contains(p))
                    .map(String::as_str)
                    .collect();
                if !unsupported.is_empty() {
                    let list = unsupported
                        .iter()
                        .map(|p| format!("`{p}`"))
                        .collect::<Vec<_>>()
                        .join(", ");
                    out.push(line_diagnostic(
                        *line_idx,
                        lines.get(*line_idx).copied().unwrap_or(""),
                        Severity3::Error,
                        "module-dependency-doesnt-have-needed-platforms",
                        format!(
                            "Module `{}` does not support compiling to platforms [{list}]",
                            rel_basename(&rel)
                        ),
                    ));
                }
            }
        }
    }

    // PublishingSettingsMissingInDependencies.
    if chain_bool_state(
        text,
        root,
        ctx.module_dir.unwrap_or(root),
        read,
        "publishing.enabled",
    ) == Some(true)
    {
        let own_name = ctx
            .module_dir
            .and_then(|d| d.rsplit('/').next())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| rel_basename(module_dir_rel));
        for (line_idx, item) in &deps {
            let Some(rel) = resolve_local_dep_rel(item, module_dir_rel) else {
                continue;
            };
            if !module_dir_in_list(&rel, project_modules) {
                continue;
            }
            let Some(target_text) = read_module_text(root, &rel, read) else {
                continue;
            };
            let target_dir = module_dir_abs(root, &rel);
            let enabled =
                chain_bool_state(&target_text, root, &target_dir, read, "publishing.enabled");
            if enabled != Some(true) {
                out.push(line_diagnostic(
                    *line_idx,
                    lines.get(*line_idx).copied().unwrap_or(""),
                    Severity3::Error,
                    "publishing-settings-missing-in-dependencies",
                    format!(
                        "Module `{own_name}` is configured for publishing but depends on module `{}` which is not",
                        rel_basename(&rel)
                    ),
                ));
            }
        }
    }

    // ModuleDependencyLoopProblem: per-doc edge anchor, DFS through local
    // module files back to the current module.
    #[allow(clippy::too_many_arguments)]
    fn dfs_path_to_goal(
        root: &str,
        from_rel: &str,
        goal_rel: &str,
        read: &dyn Fn(&str) -> Option<String>,
        project_modules: &[String],
        visited: &mut std::collections::HashSet<String>,
        path: &mut Vec<String>,
        depth: usize,
    ) -> bool {
        if depth > 32 {
            return false;
        }
        let Some(text) = read_module_text(root, from_rel, read) else {
            return false;
        };
        for (_, item) in local_module_dep_items(&text) {
            let Some(next) = resolve_local_dep_rel(&item, from_rel) else {
                continue;
            };
            if next == from_rel || !module_dir_in_list(&next, project_modules) {
                continue;
            }
            if next == goal_rel {
                path.push(goal_rel.to_string());
                return true;
            }
            if !visited.insert(next.clone()) {
                continue;
            }
            path.push(next.clone());
            if dfs_path_to_goal(
                root,
                &next,
                goal_rel,
                read,
                project_modules,
                visited,
                path,
                depth + 1,
            ) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut seen_loops: Vec<Vec<String>> = Vec::new();
    for (line_idx, item) in &deps {
        let Some(first) = resolve_local_dep_rel(item, module_dir_rel) else {
            continue;
        };
        if first == module_dir_rel || !module_dir_in_list(&first, project_modules) {
            continue;
        }
        let mut visited = std::collections::HashSet::new();
        visited.insert(first.clone());
        visited.insert(module_dir_rel.to_string());
        let mut path = vec![first.clone()];
        if dfs_path_to_goal(
            root,
            &first,
            module_dir_rel,
            read,
            project_modules,
            &mut visited,
            &mut path,
            0,
        ) {
            // path = [first, ..., goal=current]; close the cycle at current.
            let mut rel_cycle = vec![module_dir_rel.to_string()];
            rel_cycle.extend(path);
            let names: Vec<String> = rel_cycle.iter().map(|r| rel_basename(r)).collect();
            if seen_loops.contains(&names) {
                continue;
            }
            seen_loops.push(names.clone());
            out.push(line_diagnostic(
                *line_idx,
                lines.get(*line_idx).copied().unwrap_or(""),
                Severity3::Error,
                "module-dependency-loop",
                format!(
                    "Module dependencies loop detected: `{}`",
                    names.join(" -> ")
                ),
            ));
        }
    }
    out
}

// ---- B2 DESCOPE notes (offline verifiability ledger) ----
//
// 2026-12-30 B2 descope evaluation (CLI baseline 0.15.0):
// Every rule in this block was measured against the local CLI (`kotlin show
// modules` / `kotlin build` probe matrices) and the pinned CLI sources
// (JetBrains/kotlin-toolchain cfb91266) + decompiled official plugin bundle.
// `schema_data` now carries the extraction metadata these rules need
// (`required`, `map`, `from_key`, `deprecated`, `deprecated_error`,
// `render_missing`, `render_bare`, `interpolatable`), generated by
// `scripts/extract_schema_data.py` from the pinned schema checkout.
//
// Rules CLOSED from the former descope list (implemented + regression
// tested in `diagnostics_check.rs`):
// - MavenCoordinatesHaveLineBreak -> `maven-coordinates-line-break`:
//   double-quoted `\n`/`\r` escapes and block scalar (`|-`/`|`/`>`) items are
//   decoded and validated after the space check (CLI probes
//   coord-newline-quoted / coord-newline-block).
// - CoordinatesInGradleFormat -> `maven-coordinates-gradle-format`:
//   GradleScope.parseGradleScope prefixes after too-few-parts / invalid-path
//   failures; the documentation URL is built from the active CLI
//   `major.minor` context (`https://kotlin-toolchain.org/<ver>/user-guide/
//   dependencies/#transitivity-and-scope`, CLI probe coord-gradle-call).
// - MissingValue -> `missing-value`: generated `render_missing` matches the
//   official `type.render(onlyNested=true)` for scalar/enum/object/list/map
//   types (CLI probes missing-value-{desc,release,layout,aliases,settings,
//   deps,repos,list}); `product`/`product.type` keep their dedicated rules.
//   Deviation: values inside flow mappings (`{k: }`) are not checked.
// - NoValueForRequiredProperty -> `no-value-for-required-property`:
//   generated `required` = `value` delegate without default (nullableValue /
//   nested / referenceValue all carry defaults), grouped per object trace and
//   sorted by name (CLI probe required-multi: "No value for required
//   properties: `passwordKey`, `usernameKey`."). Deviation: required
//   properties inside inline flow mappings are not checked.
// - DeprecatedProperty -> `deprecated-property`: generated @DeprecatedSchema
//   message text + isError severity (publishing.name Warning,
//   serialization.format Warning, android.maxSdk Error, kotlin.languageFeatures
//   Error; CLI probes deprecated-*).
// - ExpectedKeyValue / ExpectedSingleKeyValuePair -> `expected-key-value` /
//   `expected-single-key-value-pair`: map-typed properties parsed from a
//   sequence (block list and inline flow list); the CLI prints the literal
//   placeholder `{0}` in ExpectedKeyValue (CLI probes alias-badshape /
//   alias-multi-item).
// - CredentialsFileDoesNotExist / CredentialsFileDoesNotHaveKey ->
//   `credentials-file-does-not-exist` / `credentials-file-does-not-have-key`
//   (CLI probes cred-missing / cred-nokey: absolute path resolution, Java
//   properties key order in "Available keys are: [`a`, `b`]"; Error level).
//   Deviation: repositories from applied templates are not merged into the
//   current document's repository scan.
// - SigningEnabledWithoutPropertiesFile / KeystorePropertiesDoesNotContainKey
//   / KeystoreFileDoesNotExist -> `signing-enabled-without-properties-file` /
//   `keystore-properties-does-not-contain-key` / `keystore-file-does-not-exist`
//   (android/app + signing.enabled guard, chain-aware propertiesFile;
//   CLI probes sign-noprops / sign-nokeys / sign-nokeystore; all Warning).
// - JavaIncrementalCompilationRequiresJava16 ->
//   `java-incremental-compilation-requires-java16`: CLI 0.15.0 threshold is
//   JDK 21 ("requires JDK 21 or higher, but this module uses JDK N"), measured
//   with probes java-inc-20 / java-inc-21 / java-inc / java-inc-release
//   (release-only does not trigger; default JDK 25 never triggers). The
//   official diagnostic ID name keeps "Java16" for enum compatibility.
// - ModuleDependencyLoopProblem / ModuleDependencyDoesntHaveNeededPlatforms /
//   PublishingSettingsMissingInDependencies / UnresolvedModuleDependency ->
//   `module-dependency-loop` / `module-dependency-doesnt-have-needed-platforms`
//   / `publishing-settings-missing-in-dependencies` / `unresolved-module-dependency`
//   (CLI probes dep-loop / dep-platforms2 / pub-missing / unresolved-dep /
//   unresolved-rel / unresolved-hint: project-root `//` normalization and
//   "Did you mean `//candidate`?" hint). Deviations: graph is built from
//   local module.yaml/module.amper files in the project.yaml modules list;
//   dependencies contributed by templates and platform-qualified fragments
//   are not merged; product.platforms for the platforms rule comes from the
//   module documents (no template merging).
// - TypeDoesNotSupportInterpolation for non-Bool/Int types ->
//   `type-does-not-support-interpolation` now uses generated `render_bare`
//   (`type.render(includeSyntax=false)`) for every non-interpolatable type,
//   including Enum/Object/List/Map/Variant and String with non-null semantics
//   (e.g. "non-blank jvm-main-class | null"). Note: pinned 0.15.0
//   SchemaType.PathType IS StringInterpolatableType, so Path is allowed.
// - GlobMatchesNothing / InvalidGlobPattern -> `glob-matches-nothing` /
//   `invalid-glob-pattern`: module globs expanded via Project::find_files and
//   matched with a local java.nio-Glob-style matcher (preserves the measured
//   CLI quirk that raw `//libs/*` does not match relative file paths while
//   `libs/*` does). InvalidGlobPattern covers unmatched `[` / `{` and trailing
//   escape with the measured PatternSyntaxException text/caret; exotic Java
//   glob-regex syntax errors remain unmodeled.
//
// Rules that REMAIN DESCOPED (not offline-verifiable / not reachable offline):
// - ReferenceResolutionLoop / UnresolvedReference /
//   ReferenceResolutionRootNotFound / ReferenceHasUnexpectedType /
//   ReferenceMemberAccessOnNullable / NonReferenceableElement /
//   ReferenceCannotBeUsedInStringInterpolation / ReferenceSegmentIsNotMapping:
//   module.yaml/project.yaml use readTree's default
//   `ReferencesParsingMode.IgnoreButWarn` (pinned readTree.kt:50), so
//   references are never parsed into ReferenceNode trees there — only the
//   ReferencesAreNotSupported warning fires (CLI probe refs-warning-only).
//   These resolution rules only run in plugin.yaml (PluginTreeReader uses
//   ReferencesParsingMode.Parse), whose plugin schema/task tree model is not
//   implemented in this offline checker. Unlock condition: CLI-forwarded
//   plugin.yaml diagnostics (show-problems/build boxed output) or a full
//   plugin.yaml schema-tree + reference resolver.
// - PropertyIsNotSettable: no @ReadOnly property exists anywhere in the
//   pinned 0.15.0 module/project schema sources (generated declarations are
//   all isUserSettable=true), so the rule is unreachable for module.yaml /
//   project.yaml. Unlock condition: dynamic plugin/Maven schema model (or
//   CLI-forwarded diagnostics) once such a read-only property is reachable.
// - MappingShouldHaveSingleKeyValue: the only @FromKeyAndTheRestIsNested
//   objects in the pinned schema are dependency variant leaves; parseVariant
//   infers the concrete dependency type first and reports
//   WrongDependencyFormat for multi-key mappings before parseObject can reach
//   the single-key assertion (CLI probe mapping-single-dep ->
//   WrongDependencyFormat only). Unreachable in module.yaml/project.yaml.
//   Unlock condition: plugin.yaml / dynamic plugin schema parsing where no
//   variant inference intercepts from-key objects, or CLI-forwarded
//   diagnostics.
// - InvalidPath (and the exact java.nio InvalidPathException text inside
//   MavenCoordinatesShouldBuildValidPath): OS/JVM-dependent (Windows rejects
//   `<>"|?*`/control chars with JDK exception text containing class/index;
//   Unix only NUL). The plugin is OS-agnostic wasm and cannot reproduce the
//   host JDK exception string; the coordinate valid-path rule keeps a
//   conservative char blacklist with fixed wording. Unlock condition: a
//   host-provided path-validation API or CLI-forwarded diagnostics.
// - DependencyVersionIsOverridden: needs the resolved dependency graph
//   (transitive resolution, conflict resolution, BOM/catalog substitution,
//   dynamic versions/Maven metadata), not a local config-file check. Unlock
//   condition: CLI-forwarded show-problems/build diagnostics (diag_forward
//   already parses this message for UpdateVersionToMatchResolvedLocally) or
//   embedding the dependency-resolution engine.

// ---- Offline P1 inspections (AmperCanConvertToCatalogVersion,
//      AmperEmptyModuleInspection, AmperModuleNotInProject) ----
//
// Wording/severity evidence:
// - AmperBundle.properties: inspections.can.convert.to.catalog.version.*,
//   inspections.empty.module=Empty module without sources,
//   inspections.module.not.in.project=Kotlin module is not registered in the
//   project file; all three registered as level="WARNING" (plugin.xml:239-243).
// - AmperCanConvertToCatalogVersionInspectionBase.kt: message selection by
//   present/absent dependency/catalog version; processDependency skips text
//   starting with `$` or `.`; matches group:artifact against the catalog.
// - AmperEmptyModuleInspectionBase.kt / ForYaml.kt: visits top-level `product`
//   type element; possible source folders = src/test + src@/test@ for every
//   platform and its ancestors; reports on the type element.
// - AmperModuleNotInProjectInspectionBase.kt / ForYaml.kt: module.yaml whose
//   directory is not in project.yaml modules (root module included by
//   default); reports on the file.

/// Extract `(group, artifact, version)` from a Maven coordinate-like string.
/// `version` is `None` when only two segments are present.
fn coordinate_parts(s: &str) -> Option<(String, String, Option<String>)> {
    let segs: Vec<&str> = s.split(':').collect();
    if segs.len() < 2 || segs.len() > 4 {
        return None;
    }
    if !segs.iter().all(|x| {
        !x.is_empty()
            && x.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
    }) {
        return None;
    }
    let version = segs.get(2).map(|v| (*v).to_string());
    Some((segs[0].to_string(), segs[1].to_string(), version))
}

/// AmperCanConvertToCatalogVersion: a raw GAV dependency matching an already
/// declared catalog entry (same group:artifact) can be replaced by the catalog
/// reference. Message variants follow the official bundle strings.
fn can_convert_to_catalog_version_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    if ctx.catalog_entries.is_empty() {
        return Vec::new();
    }
    let catalog: Vec<(String, String, Option<String>)> = ctx
        .catalog_entries
        .iter()
        .filter_map(|(_, gav)| coordinate_parts(gav))
        .collect();
    let mut out = Vec::new();
    let mut current_top: Option<&str> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(key) = top_key(line) {
            current_top = Some(key);
            continue;
        }
        let in_deps = current_top.is_some_and(|k| {
            crate::completion::DEP_LIST_KEYS.contains(&k)
                || k.starts_with("dependencies@")
                || k.starts_with("test-dependencies@")
        });
        if !in_deps {
            continue;
        }
        let trimmed = line.trim_start();
        let Some(item_raw) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let item = strip_comment(item_raw.trim()).trim();
        if item.is_empty()
            || item.starts_with('$')
            || item.starts_with('.')
            || item.contains(char::is_whitespace)
        {
            continue;
        }
        let Some((group, artifact, dep_ver)) = coordinate_parts(item) else {
            continue;
        };
        let Some((_, _, cat_ver)) = catalog
            .iter()
            .find(|(g, a, _)| *g == group && *a == artifact)
        else {
            continue;
        };
        let message = match (&dep_ver, cat_ver) {
            (None, None) => "Can be converted to catalog version".to_string(),
            (Some(d), Some(c)) if d == c => "Can be converted to catalog version".to_string(),
            (_, None) => {
                "Can be converted to catalog version (with no version instead)".to_string()
            }
            (_, Some(c)) => {
                format!("Can be converted to catalog version (with version {c} instead)")
            }
        };
        let byte_start = line.len() - trimmed.len() + 2;
        out.push(value_diagnostic(
            i,
            line,
            byte_start,
            item,
            Severity3::Warning,
            "can-convert-to-catalog-version",
            message,
        ));
    }
    out
}

/// Parent chain of official platform pretty names (platform.kt natural
/// hierarchy, COMMON excluded). Used only to derive source folder names
/// (`src@<pretty>`, `test@<pretty>`) for the empty-module inspection.
pub(crate) fn platform_ancestors(platform: &str) -> &'static [&'static str] {
    match platform {
        "jvm" => &["jvm"],
        "android" => &["android"],
        "js" => &["js", "web"],
        "wasmJs" => &["wasmJs", "web"],
        "wasmWasi" => &["wasmWasi", "web"],
        "linuxX64" => &["linuxX64", "linux", "native"],
        "linuxArm64" => &["linuxArm64", "linux", "native"],
        "macosX64" => &["macosX64", "macos", "apple", "native"],
        "macosArm64" => &["macosArm64", "macos", "apple", "native"],
        "tvosArm64" => &["tvosArm64", "tvos", "apple", "native"],
        "tvosX64" => &["tvosX64", "tvos", "apple", "native"],
        "tvosSimulatorArm64" => &["tvosSimulatorArm64", "tvos", "apple", "native"],
        "iosArm64" => &["iosArm64", "ios", "apple", "native"],
        "iosSimulatorArm64" => &["iosSimulatorArm64", "ios", "apple", "native"],
        "iosX64" => &["iosX64", "ios", "apple", "native"],
        "watchosArm64" => &["watchosArm64", "watchos", "apple", "native"],
        "watchosArm32" => &["watchosArm32", "watchos", "apple", "native"],
        "watchosDeviceArm64" => &["watchosDeviceArm64", "watchos", "apple", "native"],
        "watchosSimulatorArm64" => &["watchosSimulatorArm64", "watchos", "apple", "native"],
        "mingwX64" => &["mingwX64", "mingw", "native"],
        "androidNativeArm32" => &["androidNativeArm32", "androidNative", "native"],
        "androidNativeArm64" => &["androidNativeArm64", "androidNative", "native"],
        "androidNativeX64" => &["androidNativeX64", "androidNative", "native"],
        "androidNativeX86" => &["androidNativeX86", "androidNative", "native"],
        "web" => &["web"],
        "native" => &["native"],
        "apple" => &["apple", "native"],
        "linux" => &["linux", "native"],
        "macos" => &["macos", "apple", "native"],
        "tvos" => &["tvos", "apple", "native"],
        "ios" => &["ios", "apple", "native"],
        "watchos" => &["watchos", "apple", "native"],
        "mingw" => &["mingw", "native"],
        "androidNative" => &["androidNative", "native"],
        _ => &[],
    }
}

/// Product type value span + platforms for the empty module inspection.
/// Supports scalar shorthand, block mapping and inline flow mapping.
struct ProductTypeInfo<'a> {
    platforms: Vec<String>,
    line_idx: usize,
    byte_start: usize,
    line: &'a str,
    value: &'a str,
}

fn product_type_info(text: &str) -> Option<ProductTypeInfo<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if top_key(line) != Some("product") {
            continue;
        }
        let (byte_start, value) = value_after_colon(line);
        if !value.is_empty() {
            let ty = if value.starts_with('{') && value.ends_with('}') {
                let inner = &value[1..value.len() - 1];
                let mut ty = None;
                let mut platforms = Vec::new();
                let mut saw_platforms = false;
                for entry in inner.split(',') {
                    if let Some((k, v)) = entry.split_once(':') {
                        let (k, v) = (k.trim(), v.trim());
                        if k == "type" {
                            ty = Some(v.trim_matches('"').trim_matches('\'').to_string());
                        } else if k == "platforms" {
                            saw_platforms = true;
                            platforms = split_inline_platforms(v);
                        }
                    }
                }
                let ty = ty?;
                if !saw_platforms {
                    platforms = default_platforms_for(&ty);
                }
                return Some(ProductTypeInfo {
                    platforms,
                    line_idx: i,
                    byte_start,
                    line,
                    value,
                });
            } else {
                value.trim_matches('"').trim_matches('\'').to_string()
            };
            let platforms = default_platforms_for(&ty);
            return Some(ProductTypeInfo {
                platforms,
                line_idx: i,
                byte_start,
                line,
                value,
            });
        }
        // Block mapping: collect type + platforms.
        let pindent = line.len() - line.trim_start().len();
        let mut ty: Option<String> = None;
        let mut type_span: Option<(usize, usize)> = None;
        let mut platforms = Vec::new();
        let mut platforms_seen = false;
        let mut j = i + 1;
        while j < lines.len() {
            let raw = lines[j];
            let t = raw.trim_start();
            let indent = raw.len() - t.len();
            if !t.is_empty() && !t.starts_with('#') && indent <= pindent {
                break;
            }
            if t.is_empty() || t.starts_with('#') {
                j += 1;
                continue;
            }
            let (k, v) = t.split_once(':').unwrap_or((t, ""));
            let k = k.trim();
            let v = strip_comment(v).trim();
            if k == "type" && ty.is_none() {
                ty = Some(v.trim_matches('"').trim_matches('\'').to_string());
                let colon = raw.find(':')?;
                let rest = &raw[colon + 1..];
                type_span = Some((j, colon + 1 + (rest.len() - rest.trim_start().len())));
            } else if k == "platforms" {
                platforms_seen = true;
                if !v.is_empty() {
                    platforms = split_inline_platforms(v);
                } else {
                    let mut k2 = j + 1;
                    while k2 < lines.len() {
                        let r = lines[k2];
                        let t2 = r.trim_start();
                        let ind2 = r.len() - t2.len();
                        if t2.is_empty() {
                            k2 += 1;
                            continue;
                        }
                        if ind2 <= indent || !t2.starts_with('-') {
                            break;
                        }
                        let item = t2.trim_start_matches('-').trim();
                        if !item.is_empty() {
                            platforms
                                .push(item.trim_matches('"').trim_matches('\'').trim().to_string());
                        }
                        k2 += 1;
                    }
                }
            }
            j += 1;
        }
        let ty = ty?;
        if ty.is_empty() {
            return None;
        }
        if !platforms_seen {
            platforms = default_platforms_for(&ty);
        }
        let (tl, tstart) = type_span?;
        let tline = lines[tl];
        let value = strip_comment(&tline[tstart..]).trim();
        if value.is_empty() {
            return None;
        }
        return Some(ProductTypeInfo {
            platforms,
            line_idx: tl,
            byte_start: tstart,
            line: tline,
            value,
        });
    }
    None
}

fn split_inline_platforms(s: &str) -> Vec<String> {
    let s = s.trim();
    let s = s.strip_prefix('[').unwrap_or(s);
    let s = s.split(']').next().unwrap_or(s);
    s.split(',')
        .map(|p| {
            p.trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string()
        })
        .filter(|p| !p.is_empty())
        .collect()
}

/// Default platform implied by a product type when `product.platforms` is
/// omitted (`jvm/app` -> jvm, `ios/app` -> ios; `kmp` types have none).
fn default_platforms_for(ty: &str) -> Vec<String> {
    if let Some((pfx, _)) = ty.split_once('/')
        && pfx != "kmp"
        && !pfx.is_empty()
    {
        return vec![pfx.to_string()];
    }
    Vec::new()
}

/// AmperEmptyModuleInspection: module with a valid product type but no source
/// folder (`src`, `test`, `src@<platform>`, `test@<platform>` for the
/// product's platforms and their ancestors). Reports on the type element.
fn empty_module_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    let Some(has_source) = ctx.has_source_folder else {
        return Vec::new();
    };
    let Some(info) = product_type_info(text) else {
        return Vec::new();
    };
    let mut names: Vec<String> = vec!["src".into(), "test".into()];
    let mut all_platforms: Vec<&'static str> = Vec::new();
    for p in &info.platforms {
        for anc in platform_ancestors(p) {
            if !all_platforms.contains(anc) {
                all_platforms.push(anc);
            }
        }
    }
    for p in all_platforms {
        if p == "common" || p.is_empty() {
            continue;
        }
        names.push(format!("src@{p}"));
        names.push(format!("test@{p}"));
    }
    if has_source(&names) {
        return Vec::new();
    }
    vec![value_diagnostic(
        info.line_idx,
        info.line,
        info.byte_start,
        info.value,
        Severity3::Warning,
        "empty-module",
        "Empty module without sources".to_string(),
    )]
}

/// Simple path glob matcher for `project.yaml` `modules:` entries (`*` and `?`
/// within a segment; official `**` is reported separately and not supported in
/// matching).
fn module_glob_matches(pattern: &str, rel: &str) -> bool {
    let psegs: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let rsegs: Vec<&str> = rel.split('/').filter(|s| !s.is_empty()).collect();
    if psegs.len() != rsegs.len() {
        return false;
    }
    psegs.iter().zip(rsegs.iter()).all(|(p, r)| {
        let pc: Vec<char> = p.chars().collect();
        let rc: Vec<char> = r.chars().collect();
        fn match_seg(p: &[char], r: &[char]) -> bool {
            match (p.first(), r.first()) {
                (None, None) => true,
                (Some('*'), _) => match_seg(&p[1..], r) || (!r.is_empty() && match_seg(p, &r[1..])),
                (Some('?'), _) => !r.is_empty() && match_seg(&p[1..], &r[1..]),
                (Some(pc), Some(rc)) if pc == rc => match_seg(&p[1..], &r[1..]),
                _ => false,
            }
        }
        match_seg(&pc, &rc)
    })
}

fn normalize_module_entry(entry: &str) -> String {
    let e = entry.trim().trim_matches('"').trim_matches('\'');
    let e = e.strip_prefix("//").unwrap_or(e);
    let e = e.strip_prefix("./").unwrap_or(e);
    e.trim_end_matches('/').to_string()
}

/// AmperModuleNotInProject: module.yaml directory not listed in the project
/// file's `modules:` list (root module is included by default).
fn module_not_in_project_diagnostics(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
    let (Some(modules), Some(rel)) = (ctx.project_modules, ctx.module_dir_rel) else {
        return Vec::new();
    };
    // Root module is included by default (ProjectDiagnosticId
    // ModuleRootIsIncludedByDefault).
    if rel.is_empty() {
        return Vec::new();
    }
    let rel = normalize_module_entry(rel);
    let listed = modules.iter().any(|m| {
        let entry = normalize_module_entry(m);
        if entry.is_empty() {
            return false;
        }
        if entry.contains('*') || entry.contains('?') {
            module_glob_matches(&entry, &rel)
        } else {
            entry == rel
        }
    });
    if listed {
        return Vec::new();
    }
    // Official registerProblem(file, ...) highlights the whole module file.
    let lines: Vec<&str> = text.lines().collect();
    let last_line = lines.len().saturating_sub(1) as u32;
    let last_len = lines
        .last()
        .map(|l| l.encode_utf16().count() as u32)
        .unwrap_or(0);
    vec![
        Diagnostic::new(
            Range {
                start: Position::new(0, 0),
                end: Position::new(last_line, last_len),
            },
            Severity3::Warning.to_sdk(),
            "Kotlin module is not registered in the project file",
        )
        .code("module-not-in-project"),
    ]
}

/// Parse the `modules:` list of a `project.yaml` text (block `- item` list or
/// inline `[a, b]` flow list; comments stripped).
pub fn parse_project_modules(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_modules = false;
    let mut modules_indent = 0usize;
    for raw in text.lines() {
        let t = raw.trim_start();
        let indent = raw.len() - t.len();
        if !in_modules {
            if top_key(raw) == Some("modules") {
                let value = raw
                    .split_once(':')
                    .map(|(_, v)| strip_comment(v).trim())
                    .unwrap_or("");
                if value.starts_with('[') {
                    out.extend(split_module_inline(value));
                    break;
                }
                in_modules = true;
                modules_indent = indent;
            }
            continue;
        }
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        if indent <= modules_indent {
            break;
        }
        if let Some(item) = t.strip_prefix('-') {
            let item = strip_comment(item.trim()).trim();
            let item = item.trim_matches('"').trim_matches('\'');
            if !item.is_empty() {
                out.push(item.to_string());
            }
        }
    }
    out
}

fn split_module_inline(value: &str) -> Vec<String> {
    let inner = value.trim().trim_start_matches('[').trim_end_matches(']');
    inner
        .split(',')
        .map(|s| {
            strip_comment(s.trim())
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Structural diagnostics for one `project.yaml` text (no `product` rule).
pub fn check_project_yaml(text: &str) -> Vec<Diagnostic> {
    let keys: Vec<String> = schema_data::top_keys(SchemaFile::Project)
        .into_iter()
        .map(|e| e.name.to_string())
        .collect();
    // project.yaml 无 settings，feature 门控不适用：别名保守放行（gate 恒
    // 启用、version 取 0.0.0 使版本规则恒满足），不在 project 层引入新警告。
    check(
        text,
        SchemaFile::Project,
        &keys,
        false,
        &|_| Some(true),
        &|| Some("0.0.0".to_string()),
        None,
        None,
    )
}

/// Full entry used by the diagnostics provider for `project.yaml`: the
/// structural checks above plus the Batch B2 module-list family.
///
/// `stat` is a host-backed path-kind probe (`None` = unavailable: fs-backed
/// rules are skipped, text-only rules still run). `root` is the project root
/// directory (absolute, `/` separators).
pub fn check_project_yaml_with_context(
    text: &str,
    root: Option<&str>,
    stat: Option<StatFn<'_>>,
    find_files: Option<FindFilesFn<'_>>,
) -> Vec<Diagnostic> {
    let mut out = check_project_yaml(text);
    out.extend(schema_scalar_diagnostics(text, SchemaFile::Project, &|q| {
        PLATFORM_NAMES.contains(&q)
    }));
    out.extend(project_modules_diagnostics(text, root, stat, find_files));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(out: &[Diagnostic]) -> Vec<&str> {
        out.iter()
            .map(|d| d.code.as_deref().unwrap_or(""))
            .collect()
    }

    // ---- D4-2: three-tier severity ----

    #[test]
    fn severity3_maps_to_three_sdk_tiers() {
        assert_eq!(Severity3::Error.to_sdk(), Severity::Error);
        assert_eq!(Severity3::Warning.to_sdk(), Severity::Warning);
        // WEAK_WARNING lowers to Info, never dropped or promoted.
        assert_eq!(Severity3::WeakWarning.to_sdk(), Severity::Info);
    }

    #[test]
    fn official_id_maps_aligned_codes() {
        assert_eq!(official_id("missing-product"), Some("ProductNotDefined"));
        assert_eq!(official_id("blank-value"), Some("BlankValueNotAllowed"));
        assert_eq!(
            official_id("product-platforms-missing"),
            Some("ProductPlatformsShouldNotBeEmpty")
        );
        // D4-6: unknown-key now maps to the official model-level id.
        assert_eq!(official_id("unknown-key"), Some("UnknownProperty"));
        // Batch B2 family mappings (spot checks).
        assert_eq!(official_id("unknown-enum-value"), Some("UnknownEnumValue"));
        assert_eq!(
            official_id("compose-version-without-compose"),
            Some("ComposeVersionWithoutCompose")
        );
        assert_eq!(
            official_id("module-list-should-be-sorted"),
            Some("ModuleListShouldBeSorted")
        );
        assert_eq!(official_id("alias-is-empty"), Some("AliasIsEmpty"));
        // bad-dependency stays the generic offline rule without a direct
        // official counterpart (refs/gated aliases).
        assert_eq!(official_id("bad-dependency"), None);
    }

    // ---- base structural checks ----

    #[test]
    fn unknown_top_level_key_warns_on_its_line() {
        let text = "product: jvm/app\n\nbogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert_eq!(out[0].message, "unknown key 'bogus'");
    }

    #[test]
    fn missing_product_is_an_error_at_file_tail() {
        let text = "dependencies:\n  - $catalog.ktor\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(out[0].severity, Severity::Error);
        // D4-3: positioned on the last document line, not an empty range.
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].range.end.line, 1);
        assert!(out[0].range.end.character > 0);
    }

    #[test]
    fn project_yaml_never_requires_product() {
        let text = "modules:\n  - //app\n";
        assert!(check_project_yaml(text).is_empty());
    }

    #[test]
    fn illegal_scalar_product_type_error_covers_value_columns_only() {
        let text = "product: web/app\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-enum-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 0);
        assert!(out[0].message.contains("web/app"));
        // D4-3: exactly the value, not the whole line.
        let prefix = "product: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            out[0].range.end.character,
            (prefix.len() + "web/app".len()) as u32
        );
    }

    #[test]
    fn illegal_map_product_type_error_covers_value_columns_only() {
        let text = "product:\n  type: web/lib\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-enum-value"]);
        assert_eq!(out[0].range.start.line, 1);
        let prefix = "  type: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            out[0].range.end.character,
            (prefix.len() + "web/lib".len()) as u32
        );
    }

    #[test]
    fn legal_product_types_pass() {
        for ty in product_types() {
            if type_has_no_default_platforms(ty) {
                continue; // covered by the dedicated platforms tests (D4-5)
            }
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(
            check_module_yaml("product:\n  type: kmp/lib\n  platforms: [jvm, ios]\n").is_empty()
        );
    }

    // ---- D4-7: official dependencies shorthand is accepted ----

    #[test]
    fn shorthand_dependencies_are_accepted() {
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n  - ch.qos.logback:logback-classic\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn bare_artifact_dependency_is_flagged() {
        // CLI v0.14.1 rejects a single-segment artifact ("kotlin-stdlib") with
        // "should contain at least two parts" — 2026-12-17 verdict, previously
        // accepted here as shorthand (false negative).
        let text = "product: jvm/app\ndependencies:\n  - kotlin-stdlib\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["maven-coordinates-too-few-parts"]);
        assert!(out[0].message.contains("kotlin-stdlib"));
    }

    #[test]
    fn libs_refs_are_accepted() {
        // Official Toolchain accepts `$libs.<key>` catalog references
        // (dsm_mobile's real module.yaml uses `$libs.androidx.activity.compose`).
        let text = "product: jvm/app\ndependencies:\n  - $libs.androidx.activity.compose\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn bare_dash_line_does_not_panic() {
        // 裸 `-` 行（长度 1）曾使 `trimmed[2..]` 越界 panic（真机实证 2026-12-17）。
        let text = "product: jvm/app\ndependencies:\n  -\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn compose_builtins_are_accepted() {
        // Compose-enabled modules provide the `$compose.preview` / `$compose.uiTooling`
        // built-in aliases; `kotlin check` passes on a real project using them.
        let text = "settings:\n  compose: enabled\nproduct: jvm/app\ndependencies:\n  - $compose.preview\n  - $compose.uiTooling\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn compose_builtins_warn_when_compose_disabled() {
        // compose 未启用 → `$compose.*` 与 CLI 一致不再放行，落 bad-dependency 警告。
        let text = "product: jvm/app\ndependencies:\n  - $compose.preview\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        // 显式关闭同样警告。
        let off = "settings:\n  compose:\n    enabled: false\nproduct: jvm/app\ndependencies:\n  - $compose.ui\n";
        assert_eq!(codes(&check_module_yaml(off)), ["bad-dependency"]);
    }

    // ---- 内建目录别名门控（CLI-verified 2026-12-18, v0.15.0 probe matrix：
    //      alias 存在 + gate 启用才接受；A=正值/门控负值，C=未知名，D=@平台后缀）----

    #[test]
    fn unconditional_builtin_aliases_accepted_without_settings() {
        // A1: `$kotlin.test` 族无门控——无 settings 直接接受。
        let text = "product: jvm/app\ndependencies:\n  - $kotlin.test\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn ktor_builtin_alias_requires_gate() {
        // A2/B1: `$ktor.server.netty` 无 settings.ktor → CLI "No catalog value
        // for the key"；启用后接受。dogfood 误报即此组（2026-12-18）。
        let off = "product: jvm/app\ndependencies:\n  - $ktor.server.netty\n";
        let out = check_module_yaml(off);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert!(out[0].message.contains("settings.ktor.enabled"));
        let on = "settings:\n  ktor:\n    enabled: true\nproduct: jvm/app\ndependencies:\n  - $ktor.server.netty\n  - $ktor.server.core\n";
        assert!(check_module_yaml(on).is_empty());
    }

    #[test]
    fn dataframe_builtin_alias_requires_gate() {
        // A3: `$kotlin.dataframe.json` 同门控（嵌套 settings.kotlin.dataframe）。
        let off = "product: jvm/app\ndependencies:\n  - $kotlin.dataframe.json\n";
        assert_eq!(codes(&check_module_yaml(off)), ["bad-dependency"]);
        let on = "settings:\n  kotlin:\n    dataframe:\n      enabled: true\nproduct: jvm/app\ndependencies:\n  - $kotlin.dataframe.json\n";
        assert!(check_module_yaml(on).is_empty());
    }

    #[test]
    fn unknown_builtin_alias_flagged() {
        // C2: 不在清单的 `$name` → CLI "No catalog value for the key"。
        let text = "product: jvm/app\ndependencies:\n  - $notabuiltin\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert!(out[0].message.contains("notabuiltin"));
    }

    #[test]
    fn builtin_alias_platform_suffix_flagged() {
        // D1: `@<platform>` 后缀在内建别名上不合法——CLI 把整体当 key 查失败。
        let text = "settings:\n  ktor:\n    enabled: true\nproduct: jvm/app\ndependencies:\n  - $ktor.server.netty@android\n";
        assert_eq!(codes(&check_module_yaml(text)), ["bad-dependency"]);
    }

    #[test]
    fn materialicons_alias_version_gated() {
        // version_rule：materialIcons 仅 compose < 1.8.0；版本可判 ≥ 边界 →
        // 警告；边界内放行。
        let old = "settings:\n  compose:\n    enabled: true\n    version: 1.7.5\nproduct: jvm/app\ndependencies:\n  - $compose.materialIconsCore\n";
        assert!(check_module_yaml(old).is_empty());
        let new_ = "settings:\n  compose:\n    enabled: true\n    version: 1.8.0\nproduct: jvm/app\ndependencies:\n  - $compose.materialIconsCore\n";
        assert_eq!(codes(&check_module_yaml(new_)), ["bad-dependency"]);
    }

    #[test]
    fn malformed_dependencie_still_warns_on_its_line() {
        let text = "product: jvm/app\ndependencies:\n  - a::b\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert!(out[0].message.contains("a::b"));
    }

    // ---- D4-3: whole-line range kept for key-level rules ----

    #[test]
    fn diagnostic_range_covers_whole_key_line() {
        let text = "product: jvm/app\nbogus-key: x\n";
        let out = check_module_yaml(text);
        assert_eq!(
            out[0].range,
            Range {
                start: Position::new(1, 0),
                end: Position::new(1, "bogus-key: x".encode_utf16().count() as u32),
            }
        );
    }

    #[test]
    fn comments_and_blanks_are_ignored() {
        let text = "# a comment\n\nproduct: jvm/app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn empty_text_reports_missing_product_at_first_line() {
        let out = check_module_yaml("");
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(out[0].range.start.line, 0);
    }

    // ---- D4-4: blank value checks (official BlankValueNotAllowed) ----

    #[test]
    fn blank_scalar_product_is_an_error() {
        let text = "description: x\nproduct:\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(official_id("blank-value"), Some("BlankValueNotAllowed"));
    }

    #[test]
    fn blank_scalar_product_with_mapping_content_is_not_blank() {
        let text = "product:\n  type: jvm/app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn blank_type_value_is_an_error() {
        let text = "product:\n  type:\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(out[0].range.start.line, 1);
    }

    #[test]
    fn blank_product_comment_only_block_is_blank() {
        let text = "product:\n  # TODO\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["blank-value"]);
    }

    // ---- D4-5: kmp/lib requires explicit platforms ----

    #[test]
    fn kmp_lib_without_platforms_warns_on_type_value() {
        let text = "product:\n  type: kmp/lib\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["product-platforms-missing"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 1);
        let prefix = "  type: ";
        assert_eq!(
            out[0].range.start.character,
            prefix.encode_utf16().count() as u32
        );
        assert_eq!(
            official_id("product-platforms-missing"),
            Some("ProductPlatformsShouldNotBeEmpty")
        );
    }

    #[test]
    fn deprecated_lib_alias_without_platforms_warns() {
        let text = "product:\n  type: lib\n";
        let out = check_module_yaml(text);
        // lib also carries the official ObsoleteLibProductType warning.
        assert!(codes(&out).contains(&"product-platforms-missing"));
        assert!(codes(&out).contains(&"obsolete-lib-product-type"));
        let platforms = out
            .iter()
            .find(|d| d.code.as_deref() == Some("product-platforms-missing"))
            .unwrap();
        assert_eq!(platforms.range.start.line, 1);
    }

    #[test]
    fn scalar_kmp_lib_warns_no_default_platforms() {
        let out = check_module_yaml("product: kmp/lib\n");
        assert_eq!(codes(&out), ["product-platforms-missing"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 0);
    }

    #[test]
    fn kmp_lib_with_platforms_passes() {
        assert!(check_module_yaml("product:\n  type: kmp/lib\n  platforms: [jvm]\n").is_empty());
    }

    // ---- Task 8: single-source key table ----

    #[test]
    fn renamed_description_key_is_not_unknown() {
        // schema_data Module top level contains description; the old
        // hand-copied table missed it and false-flagged unknown-key.
        let text = "product: jvm/app\ndescription: hello\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn new_since_keys_are_diagnosed_as_known() {
        let text = "product: jvm/app\nmavenPlugins:\n  x: y\npluginInfo: info\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn project_plugins_key_is_known() {
        let text = "modules:\n  - //app\nplugins:\n  my-plugin:\n";
        assert!(check_project_yaml(text).is_empty());
    }

    #[test]
    fn truly_unknown_key_still_warns() {
        let text = "product: jvm/app\nbogus: 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    // ---- P8-T2: product.type legality derived from schema ----

    #[test]
    fn schema_enum_product_types_do_not_false_positive() {
        // dsm_mobile real-world case: product: android/app was once
        // false-flagged by a hand-copied 4-value table.
        for ty in ["android/app", "ios/app", "wasm-js/app", "js/app"] {
            let text = format!("product: {ty}\n");
            assert!(check_module_yaml(&text).is_empty(), "type {ty} must pass");
        }
        assert!(
            check_module_yaml("product:\n  type: android/app\n  platforms: [android]\n").is_empty()
        );
    }

    #[test]
    fn illegal_product_type_outside_schema_still_errors() {
        let text = "product: foo/bar\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-enum-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        let text_map = "product:\n  type: foo/bar\n";
        assert_eq!(codes(&check_module_yaml(text_map)), ["unknown-enum-value"]);
    }

    // ---- D4-6: nested unknown-key (model-level path dereferencing) ----

    #[test]
    fn unknown_second_level_settings_key_warns() {
        let text = "product: jvm/app\nsettings:\n  bogusJvm: x\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].range.start.line, 2);
        assert_eq!(out[0].message, "unknown key 'bogusJvm' under 'settings'");
    }

    #[test]
    fn known_settings_subtree_keys_pass() {
        let text =
            "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n    jdk:\n      version: 21\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn unknown_deep_settings_key_warns_at_its_line() {
        let text = "product: jvm/app\nsettings:\n  jvm:\n    jdk:\n      bogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 4);
        assert!(out[0].message.contains("settings.jvm.jdk"));
    }

    #[test]
    fn unknown_product_second_level_key_warns() {
        let text = "product:\n  bogus: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].message, "unknown key 'bogus' under 'product'");
    }

    #[test]
    fn mapping_form_dependency_item_keys_are_checked() {
        let known =
            "product: jvm/app\ndependencies:\n  - exported: true\n  - scope: runtime-only\n";
        assert!(check_module_yaml(known).is_empty());
        let text = "product: jvm/app\ndependencies:\n  - bogusOpt: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 2);
        assert!(out[0].message.contains("dependencies"));
    }

    #[test]
    fn scalar_dependency_forms_are_never_mapped_keys() {
        // catalog refs, module refs, GAV and group:artifact shorthand stay
        // clean; a bare artifact is flagged (see bare_artifact_dependency_is_flagged).
        let text = "product: jvm/app\ndependencies:\n  - $catalog.ktor\n  - module:lib\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn plugin_id_levels_are_user_controlled_and_not_flagged() {
        let text = "modules:\n  - //app\nplugins:\n  my-plugin:\n";
        assert!(check_project_yaml(text).is_empty());
        let text_m = "product: jvm/app\nmavenPlugins:\n  some.id: {}\n";
        assert!(check_module_yaml(text_m).is_empty());
    }

    #[test]
    fn repositories_item_keys_are_checked() {
        let text = "product: jvm/app\nrepositories:\n  - url: https://maven.example\n    bogusRepoKey: 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].range.start.line, 3);
        assert!(out[0].message.contains("repositories"));
    }

    #[test]
    fn modifier_variants_resolve_to_base_path() {
        // `settings@test` style variants normalize to the base schema path,
        // so known subkeys under them are not false-flagged (D3-3/D4-6).
        let text = "product: jvm/app\nsettings:\n  jvm:\n    release: 21\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn malformed_coordinate_item_is_not_double_reported() {
        let text = "product: jvm/app\ndependencies:\n  - a::b\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["bad-dependency"]);
    }

    // ---- @qualifier keys & test- aliases (official parsePropertyKeyContexts,
    // CLI-verified 2026-12-17) ----

    #[test]
    fn platform_qualified_deps_key_is_not_unknown() {
        let text = "product:\n  type: kmp/lib\n  platforms: [android]\ndependencies@android:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    #[test]
    fn test_deps_alias_is_rejected_like_cli() {
        // p23 (0.15.0, 2026-12-18): the CLI reports "Unknown property
        // `test-deps`" — the former fold was wrong. Only `test-settings`
        // and `test-dependencies` fold (p24/p32).
        let text = "product: jvm/app\ntest-deps:\n  - kotlin-test:kotlin-test\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
    }

    #[test]
    fn test_settings_alias_is_not_unknown() {
        let text = "product: jvm/app\ntest-settings:\n  jvm:\n    release: 21\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    #[test]
    fn test_bogus_prefix_is_still_unknown() {
        // Official folding is exact (`test-settings`, `test-dependencies`);
        // arbitrary test- prefixes do NOT fold (probes p40/p41: even
        // `test-resources` is an unknown property).
        let text = "product: jvm/app\ntest-bogus-prefix:\n  - x\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
    }

    #[test]
    fn multiple_qualifiers_skip_unknown_key() {
        // P3: official reports MultipleQualifiers (parseObject.kt
        // parsePropertyKeyContexts); the check must not also false-flag
        // unknown-key.
        let text = "product: jvm/app\ndependencies@android+jvm:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["multiple-qualifiers-not-supported"]);
    }

    #[test]
    fn module_reference_mapping_form_is_accepted() {
        // `//<module>: <scope>` — official accepts the form; a
        // self-dependency is a separate semantic check we don't model.
        let text = "product: jvm/app\ndependencies:\n  - //dsm-sdk: exported\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).is_empty(), "{:?}", codes(&out));
    }

    // ---- 2026-12-18 CLI 0.15.0 probe matrix (39 probes) alignment ----

    #[test]
    fn scalar_product_trailing_comment_is_stripped() {
        // p02: `product: jvm/app # jvm app` builds.
        let text = "product: jvm/app # jvm app\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn product_comment_only_value_is_blank() {
        // p03: `product: # todo` errors ("Expected a value") — the comment
        // is absent, leaving a blank product.
        let text = "product: # todo\n";
        assert_eq!(codes(&check_module_yaml(text)), ["blank-value"]);
    }

    #[test]
    fn dependency_item_trailing_comment_is_stripped() {
        // p08: `- GAV:1.0 # core` builds.
        let text =
            "product: jvm/app\ndependencies:\n  - ch.qos.logback:logback-classic:1.5.38 # core\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn comment_after_deps_key_still_checks_items() {
        // p26: `dependencies: # deps` parses as a deps block — items are checked.
        let text = "product: jvm/app\ndependencies: # deps\n  - kotlin-stdlib\n";
        assert_eq!(
            codes(&check_module_yaml(text)),
            ["maven-coordinates-too-few-parts"]
        );
    }

    #[test]
    fn quoted_legal_top_key_is_accepted() {
        // p04: `"dependencies":` parses as the deps key.
        let text =
            "product: jvm/app\n\"dependencies\":\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn quoted_unknown_key_is_flagged_by_bare_name() {
        let text = "product: jvm/app\n\"bogus\": 1\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-key"]);
        assert_eq!(out[0].message, "unknown key 'bogus'");
    }

    #[test]
    fn quoted_nested_unknown_key_is_flagged() {
        // p35: `"bogus": 1` inside product is "Unknown property `bogus`".
        let text = "product:\n  type: jvm/app\n  \"bogus\": 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    #[test]
    fn mapping_form_gav_item_is_accepted() {
        // p07: `- GAV:1.0:` + nested options is accepted at model level
        // (nested keys stay schema-checked by the nested pass).
        let text = "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0:\n      exported: true\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn mapping_form_gav_item_nested_unknown_is_flagged() {
        let text =
            "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0:\n      bogusOpt: 1\n";
        assert_eq!(codes(&check_module_yaml(text)), ["unknown-key"]);
    }

    #[test]
    fn inline_flow_gav_item_is_accepted() {
        // p39: `- GAV:1.0: {exported: true}` is accepted.
        let text =
            "product: jvm/app\ndependencies:\n  - com.example:fake-lib:1.0: {exported: true}\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn coordinate_five_parts_is_flagged() {
        // p28: "should contain at most four parts …, but got `5`".
        let text = "product: jvm/app\ndependencies:\n  - a:b:c:d:e\n";
        assert_eq!(
            codes(&check_module_yaml(text)),
            ["maven-coordinates-too-many-parts"]
        );
    }

    #[test]
    fn coordinate_four_parts_are_accepted_with_classifier_warning() {
        // p29: the four-part form builds (officially legal), but the
        // classifier part is reported (MavenClassifiersAreNotSupported,
        // Warning, non-fatal).
        let text =
            "product: jvm/app\ndependencies:\n  - ch.qos.logback:logback-classic:1.5.38:tests\n";
        assert_eq!(
            codes(&check_module_yaml(text)),
            ["maven-classifiers-not-supported"]
        );
    }

    #[test]
    fn flow_product_forms_match_cli() {
        // p05 clean / p06 bad type / p33 kmp/lib without platforms /
        // p34 with platforms / p36 empty mapping / p37 blank type.
        assert!(check_module_yaml("product: {type: jvm/app}\n").is_empty());
        assert_eq!(
            codes(&check_module_yaml("product: {type: jvm/appp}\n")),
            ["unknown-enum-value"]
        );
        assert_eq!(
            codes(&check_module_yaml("product: {type: kmp/lib}\n")),
            ["product-platforms-missing"]
        );
        assert!(check_module_yaml("product: {type: kmp/lib, platforms: [jvm]}\n").is_empty());
        assert_eq!(codes(&check_module_yaml("product: {}\n")), ["blank-value"]);
        assert_eq!(
            codes(&check_module_yaml("product: {type: }\n")),
            ["blank-value"]
        );
    }

    #[test]
    fn flow_dependency_list_items_are_checked() {
        // p27 legal flow list builds; p38 a bad flow item is rejected.
        assert!(
            check_module_yaml(
                "product: jvm/app\ndependencies: [ch.qos.logback:logback-classic:1.5.38]\n"
            )
            .is_empty()
        );
        assert_eq!(
            codes(&check_module_yaml(
                "product: jvm/app\ndependencies: [kotlin-stdlib]\n"
            )),
            ["maven-coordinates-too-few-parts"]
        );
    }

    #[test]
    fn test_dependencies_fragment_items_are_checked() {
        // p32: `test-dependencies:` items are validated as dependencies.
        let text = "product: jvm/app\ntest-dependencies:\n  - kotlin-stdlib\n";
        assert_eq!(
            codes(&check_module_yaml(text)),
            ["maven-coordinates-too-few-parts"]
        );
        let legal =
            "product: jvm/app\ntest-dependencies:\n  - ch.qos.logback:logback-classic:1.5.38\n";
        assert!(check_module_yaml(legal).is_empty());
    }

    #[test]
    fn missing_product_message_matches_official() {
        // p09: official CLI text.
        let out = check_module_yaml("dependencies:\n  - ch.qos.logback:logback-classic:1.5.38\n");
        assert_eq!(codes(&out), ["missing-product"]);
        assert_eq!(
            out[0].message,
            "Product type definition is missing. Define a product using a `product:` declaration"
        );
    }

    // ---- Batch B2: offline diagnostics family ----

    #[test]
    fn b2_unknown_enum_value_names_the_suggestions() {
        // parseScalars.kt parseEnum: membership in the enum declaration; the
        // message lists the schema values (validation.types.unknown.enum.value).
        let text = "product: jvm/app\nsettings:\n  junit: bogus-runner\n";
        let out = check_module_yaml(text);
        assert_eq!(codes(&out), ["unknown-enum-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        assert_eq!(
            out[0].message,
            "Unknown value `bogus-runner`. Expected one of: junit-4, junit-5, none"
        );
        // Known values stay legal.
        assert!(check_module_yaml("product: jvm/app\nsettings:\n  junit: junit-5\n").is_empty());
    }

    #[test]
    fn b2_bool_and_int_parse_failures_are_unexpected_value() {
        // parseScalars.kt: BooleanType/IntType parse failures report
        // `Expected: {render}` (UnexpectedValue), Error.
        let out = check_module_yaml("product: jvm/app\nsettings:\n  compose:\n    enabled: yes\n");
        assert_eq!(codes(&out), ["unexpected-value"]);
        assert_eq!(out[0].message, "Expected: boolean ( \"true\" | \"false\" )");
        let out = check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    release: abc\n");
        assert_eq!(codes(&out), ["unexpected-value"]);
        assert_eq!(out[0].message, "Expected: integer");
        assert!(
            check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    release: 17\n").is_empty()
        );
    }

    #[test]
    fn b2_shape_mismatch_is_type_mismatch() {
        // parseNode.kt reportUnexpectedValue: a mapping where a boolean is
        // expected → `Expected \`…\`, but got \`mapping {}\`` (TypeMismatch).
        let out =
            check_module_yaml("product: jvm/app\nsettings:\n  compose:\n    enabled: {bogus: 1}\n");
        assert_eq!(codes(&out), ["type-mismatch"]);
        assert_eq!(
            out[0].message,
            "Expected `boolean ( \"true\" | \"false\" )`, but got `mapping {}`"
        );
        // `key:` with nothing after it and a mapping child is not a missing
        // value; only the bogus child key is flagged here.
        let out = check_module_yaml(
            "product: jvm/app\nsettings:\n  compose:\n    enabled:\n      bogus: 1\n",
        );
        assert_eq!(codes(&out), ["unknown-key"]);
    }

    #[test]
    fn b2_null_literal_is_unexpected_null() {
        // parseNode.kt: unquoted `null` on a non-nullable property
        // (UnexpectedNull, Error; stringlike variant for String/Enum).
        let out = check_module_yaml("product: jvm/app\nsettings:\n  compose:\n    enabled: null\n");
        assert_eq!(codes(&out), ["unexpected-null"]);
        assert_eq!(out[0].message, "`null` value is unexpected here");
        let out = check_module_yaml("product: jvm/app\nsettings:\n  junit: null\n");
        assert_eq!(codes(&out), ["unexpected-null"]);
        assert!(
            out[0]
                .message
                .contains("Use quotes to treat it like a regular literal")
        );
    }

    #[test]
    fn b2_unknown_qualifier_is_flagged_and_known_ones_pass() {
        // UnknownQualifiers.kt: qualifier must be a Platform schemaValue or a
        // declared alias (Error).
        let out = check_module_yaml("product: jvm/app\ndependencies@bogus:\n  - a:b:1\n");
        assert_eq!(codes(&out), ["unknown-qualifier"]);
        assert_eq!(out[0].message, "Unknown qualifier: `bogus`");
        assert!(check_module_yaml("product: jvm/app\ndependencies@jvm:\n  - a:b:1\n").is_empty());
        // Declared aliases (top-level `aliases:` block, root.kt) are known
        // qualifiers.
        let text = "product:\n  type: kmp/lib\n  platforms: [jvm]\naliases:\n  mine: [jvm]\ndependencies@mine:\n  - a:b:1\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn b2_obsolete_lib_product_type_warns() {
        // ObsoleteLibProductTypeDiagnosticsFactory: product.type `lib` →
        // Warning "Product type `lib` was renamed to `kmp/lib`".
        let text = "product:\n  type: lib\n  platforms: [jvm]\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).contains(&"obsolete-lib-product-type"));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("obsolete-lib-product-type"))
            .unwrap();
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.message, "Product type `lib` was renamed to `kmp/lib`");
    }

    #[test]
    fn b2_layout_rules() {
        // @DeprecatedSchema(isError = true) on AmperLayout.AMPER →
        // DeprecatedEnumValue, Error.
        let out = check_module_yaml("product: jvm/app\nlayout: amper\n");
        assert_eq!(codes(&out), ["deprecated-enum-value"]);
        assert_eq!(out[0].severity, Severity::Error);
        // UnsupportedLayoutDiagnosticFactory: maven-like outside JVM modules
        // → Error.
        let out = check_module_yaml("product: android/app\nlayout: maven-like\n");
        assert!(codes(&out).contains(&"unsupported-layout"));
        // JVM modules accept maven-like.
        assert!(
            check_module_yaml("product: jvm/app\nlayout: maven-like\n")
                .iter()
                .all(|d| d.code.as_deref() != Some("unsupported-layout"))
        );
    }

    #[test]
    fn b2_compose_version_without_compose() {
        // ComposeVersionWithDisabledCompose: version set + enabled not true
        // for the same fragment (compose defaults to disabled) → Warning.
        let read = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text = "product: jvm/app\nsettings:\n  compose:\n    version: 1.7.0\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert_eq!(codes(&out), ["compose-version-without-compose"]);
        assert_eq!(out[0].severity, Severity::Warning);
        // Explicitly enabled → no diagnostic.
        let text =
            "product: jvm/app\nsettings:\n  compose:\n    enabled: true\n    version: 1.7.0\n";
        assert!(
            check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx))
                .iter()
                .all(|d| d.code.as_deref() != Some("compose-version-without-compose"))
        );
    }

    #[test]
    fn b2_serialization_version_without_serialization() {
        // SerializationVersionWithDisabledSerialization: custom
        // kotlinx.serialization version while the plugin is disabled.
        let read = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text =
            "product: jvm/app\nsettings:\n  kotlin:\n    serialization:\n      version: 1.7.3\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).contains(&"serialization-version-without-serialization"));
    }

    #[test]
    fn b2_maven_coordinate_rules() {
        // validateMavenCoordinates.kt order: space → slash → count → path → dot.
        let cases = [
            ("com.example:fake lib:1.0", "maven-coordinates-space"),
            ("com.example/fake:1.0", "maven-coordinates-slash"),
            ("kotlin-stdlib", "maven-coordinates-too-few-parts"),
            ("a:b:c:d:e", "maven-coordinates-too-many-parts"),
            ("com.example.:fake:1.0", "maven-coordinates-part-dot"),
        ];
        for (item, code) in cases {
            let text = format!("product: jvm/app\ndependencies:\n  - {item}\n");
            let out = check_module_yaml(&text);
            assert_eq!(codes(&out), [code], "item {item}");
        }
        // Invalid FS-path character in a part.
        let out = check_module_yaml("product: jvm/app\ndependencies:\n  - com.exam*ple:fake:1.0\n");
        assert_eq!(codes(&out), ["maven-coordinates-valid-path"]);
    }

    #[test]
    fn b2_reference_syntax_checks() {
        // parseReference.kt ReferenceSyntax checks on typed scalar values.
        let cases = [
            ("description: ${config", "reference-missing-closing-brace"),
            ("description: ${}", "reference-empty"),
            ("description: ${a$b}", "reference-nested"),
            ("description: ${a..b}", "reference-segment-empty"),
        ];
        for (line, code) in cases {
            let text = format!("product: jvm/app\n{line}\n");
            let out = check_module_yaml(&text);
            assert_eq!(codes(&out), [code], "line {line}");
        }
        assert!(check_module_yaml("product: jvm/app\ndescription: plain\n").is_empty());
    }

    #[test]
    fn b2_apply_chain_template_rules() {
        // UnresolvedTemplate: apply entry whose file cannot be read.
        let text = "product: jvm/app\napply:\n  - //templates/missing.module-template.yaml\n";
        let read = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).contains(&"unresolved-template"));
        // TemplateApplicationLoop: a template applying itself.
        let read = |p: &str| -> Option<String> {
            if p == "/p/t.yaml" {
                Some("apply:\n  - //t.yaml\n".to_string())
            } else {
                None
            }
        };
        let text = "product: jvm/app\napply:\n  - //t.yaml\n";
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).contains(&"template-application-loop"));
    }

    #[test]
    fn b2_module_self_dependency_is_an_error() {
        // ModuleDependencyLoopFactory: a `//<self>` dependency →
        // ModuleDependencySelfProblem, Error.
        let text = "product: jvm/app\ndependencies:\n  - //app\n";
        let ctx = ModuleContext {
            module_dir_rel: Some("app"),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).contains(&"module-dependency-self"));
        // A different module is fine.
        let ctx = ModuleContext {
            module_dir_rel: Some("app"),
            ..Default::default()
        };
        let text = "product: jvm/app\ndependencies:\n  - //lib\n";
        assert!(
            check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx))
                .iter()
                .all(|d| d.code.as_deref() != Some("module-dependency-self"))
        );
    }

    #[test]
    fn b2_android_application_id_missing() {
        // AndroidApplicationIdMissingFactory: android/app without
        // settings.android.applicationId (chain-aware; Error).
        let text = "product: android/app\n";
        let read = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).contains(&"android-application-id-missing"));
        // With applicationId set → no diagnostic.
        let text = "product: android/app\nsettings:\n  android:\n    applicationId: com.example\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).is_empty());
    }

    #[test]
    fn b2_android_setting_cannot_be_null() {
        // AndroidSettingsCannotBeNullFactory: explicit null (Error).
        let text = "product: android/app\nsettings:\n  android:\n    namespace: null\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).contains(&"android-setting-cannot-be-null"));
        assert!(
            out.iter()
                .find(|d| d.code.as_deref() == Some("android-setting-cannot-be-null"))
                .unwrap()
                .message
                .contains("Android setting `namespace` cannot be set to null")
        );
    }

    #[test]
    fn b2_alias_family_checks() {
        // AliasesKt.mapAliasesToLeaves: non-leaf / undeclared / empty alias
        // expansions (all Error).
        let text = "product:\n  type: kmp/lib\n  platforms: [jvm, ios]\naliases:\n  watchOnly:\n    - watchos\n    - tvos\n";
        let out = check_module_yaml(text);
        assert!(codes(&out).contains(&"alias-uses-non-leaf-platform"));
        assert!(codes(&out).contains(&"alias-is-empty"));
        // Alias with declared leaves is fine.
        let text =
            "product:\n  type: kmp/lib\n  platforms: [jvm, ios]\naliases:\n  jvmOnly: [jvm]\n";
        assert!(check_module_yaml(text).is_empty());
    }

    #[test]
    fn b2_project_module_list_rules() {
        // The module-list family runs through the context entry.
        let bare = |t: &str| check_project_yaml_with_context(t, None, None, None);
        // ModuleListShouldBeSorted (WeakWarning).
        let out = bare("modules:\n  - //zoo\n  - //app\n");
        assert!(codes(&out).contains(&"module-list-should-be-sorted"));
        assert!(
            bare("modules:\n  - //app\n  - //zoo\n")
                .iter()
                .all(|d| d.code.as_deref() != Some("module-list-should-be-sorted"))
        );
        // DoubleStarNotSupportedInGlobs (Error).
        let out = bare("modules:\n  - //**/apps\n");
        assert!(codes(&out).contains(&"double-star-in-globs"));
        // ModuleRootIsIncludedByDefault (WeakWarning).
        let out = bare("modules:\n  - .\n");
        assert!(codes(&out).contains(&"module-root-included-by-default"));
        // InvalidProjectRootRelativePath (Error): `..` segment.
        let out = bare("modules:\n  - //../lib\n");
        assert!(codes(&out).contains(&"invalid-project-root-relative-path"));
        // InvalidPathBackslash (Error).
        let out = bare("modules:\n  - //app\\sub\n");
        assert!(codes(&out).contains(&"invalid-path-backslash"));
    }

    // ---- Offline P1 inspections: catalog conversion, empty module,
    //      module not in project ----

    fn run_with_ctx(text: &str, ctx: &ModuleContext) -> Vec<Diagnostic> {
        module_yaml_diagnostics(
            text,
            &|f| crate::completion::text_gate_bool(text, f),
            &|| crate::completion::text_feature_version(text, "compose"),
            Some(ctx),
        )
    }

    #[test]
    fn official_id_maps_p1_inspection_codes() {
        assert_eq!(
            official_id("can-convert-to-catalog-version"),
            Some("AmperCanConvertToCatalogVersion")
        );
        assert_eq!(
            official_id("empty-module"),
            Some("AmperEmptyModuleInspection")
        );
        assert_eq!(
            official_id("module-not-in-project"),
            Some("AmperModuleNotInProject")
        );
    }

    #[test]
    fn can_convert_to_catalog_version_wording_and_span() {
        let entries = vec![(
            "ktor".to_string(),
            "io.ktor:ktor-client-core:3.2.0".to_string(),
        )];
        let base_ctx = ModuleContext {
            catalog_entries: &entries,
            ..Default::default()
        };
        // No conflict: same version.
        let text = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:3.2.0\n";
        let out = run_with_ctx(text, &base_ctx);
        assert_eq!(codes(&out), ["can-convert-to-catalog-version"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].message, "Can be converted to catalog version");
        assert_eq!(out[0].range.start, Position::new(2, 4));
        assert_eq!(out[0].range.end, Position::new(2, 34));
        // Conflict: different version.
        let text2 = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core:9.9.9\n";
        let out2 = run_with_ctx(text2, &base_ctx);
        assert_eq!(codes(&out2), ["can-convert-to-catalog-version"]);
        assert_eq!(
            out2[0].message,
            "Can be converted to catalog version (with version 3.2.0 instead)"
        );
        // Dependency without version.
        let text3 = "product: jvm/app\ndependencies:\n  - io.ktor:ktor-client-core\n";
        let out3 = run_with_ctx(text3, &base_ctx);
        assert_eq!(
            out3[0].message,
            "Can be converted to catalog version (with version 3.2.0 instead)"
        );
        // No catalog match / `$` ref: no diagnostic.
        let text4 =
            "product: jvm/app\ndependencies:\n  - io.ktor:ktor-other:1.0\n  - $catalog.ktor\n";
        assert!(
            !codes(&run_with_ctx(text4, &base_ctx)).contains(&"can-convert-to-catalog-version")
        );
    }

    #[test]
    fn empty_module_inspection_uses_platform_source_folders() {
        let seen = std::cell::RefCell::new(Vec::<String>::new());
        let no_source = |names: &[String]| -> bool {
            *seen.borrow_mut() = names.to_vec();
            false
        };
        let ctx = ModuleContext {
            has_source_folder: Some(&no_source),
            ..Default::default()
        };
        let text = "product:\n  type: kmp/lib\n  platforms: [iosArm64]\n";
        let out = run_with_ctx(text, &ctx);
        assert_eq!(codes(&out), ["empty-module"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(out[0].message, "Empty module without sources");
        assert_eq!(out[0].range.start.line, 1);
        assert_eq!(out[0].range.start.character, 8);
        assert_eq!(out[0].range.end.character, 15);
        let names = seen.borrow().clone();
        assert!(names.contains(&"src".to_string()));
        assert!(names.contains(&"test".to_string()));
        assert!(names.contains(&"src@iosArm64".to_string()));
        assert!(names.contains(&"src@ios".to_string()));
        assert!(names.contains(&"src@apple".to_string()));
        assert!(names.contains(&"src@native".to_string()));
        // Source folder present: no diagnostic.
        let has_source = |_names: &[String]| -> bool { true };
        let ctx_ok = ModuleContext {
            has_source_folder: Some(&has_source),
            ..Default::default()
        };
        assert!(!codes(&run_with_ctx(text, &ctx_ok)).contains(&"empty-module"));
        // Scalar shorthand reports the product value span.
        let out2 = run_with_ctx("product: jvm/app\n", &ctx);
        assert_eq!(codes(&out2), ["empty-module"]);
        assert_eq!(out2[0].range.start.character, 9);
        assert_eq!(out2[0].range.end.character, 16);
        // Missing product: no empty-module (ProductNotDefined reports instead).
        assert!(!codes(&run_with_ctx("dependencies: []\n", &ctx)).contains(&"empty-module"));
    }

    #[test]
    fn module_not_in_project_inspection_checks_modules_list() {
        let modules = vec!["app".to_string(), "libs/*".to_string()];
        let ctx = ModuleContext {
            project_modules: Some(modules.as_slice()),
            module_dir_rel: Some("shared"),
            ..Default::default()
        };
        let out = run_with_ctx("product: jvm/app\n", &ctx);
        assert_eq!(codes(&out), ["module-not-in-project"]);
        assert_eq!(out[0].severity, Severity::Warning);
        assert_eq!(
            out[0].message,
            "Kotlin module is not registered in the project file"
        );
        assert_eq!(out[0].range.start, Position::new(0, 0));
        // Listed directly.
        let ctx_listed = ModuleContext {
            module_dir_rel: Some("app"),
            ..Default::default()
        };
        assert_eq!(
            codes(&run_with_ctx("product: jvm/app\n", &ctx_listed)),
            Vec::<&str>::new()
        );
        // Glob match.
        let ctx_glob = ModuleContext {
            module_dir_rel: Some("libs/common"),
            ..Default::default()
        };
        assert!(codes(&run_with_ctx("product: jvm/app\n", &ctx_glob)).is_empty());
        // Root module included by default.
        let ctx_root = ModuleContext {
            module_dir_rel: Some(""),
            ..Default::default()
        };
        assert!(codes(&run_with_ctx("product: jvm/app\n", &ctx_root)).is_empty());
        // Without project.yaml context: inspection skipped.
        assert!(
            !codes(&run_with_ctx(
                "product: jvm/app\n",
                &ModuleContext::default()
            ))
            .contains(&"module-not-in-project")
        );
    }

    #[test]
    fn parse_project_modules_supports_block_and_inline_forms() {
        assert_eq!(
            parse_project_modules("modules:\n  - app\n  - //shared # note\n"),
            vec!["app", "//shared"]
        );
        assert_eq!(
            parse_project_modules("modules: [app, \"libs\"]\n"),
            vec!["app", "libs"]
        );
        assert_eq!(
            parse_project_modules("modules:\n  - app\ndescription: x\n"),
            vec!["app"]
        );
    }

    // ---- P3: YAML structure / references / interpolation / template naming ----

    #[test]
    fn p3_yaml_alias_not_supported() {
        let anchor = check_module_yaml("product: jvm/app\ndescription: &anchor text\n");
        let d = anchor
            .iter()
            .find(|d| d.code.as_deref() == Some("alias-not-supported"))
            .expect("anchor alias diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "YAML anchors/aliases are not supported in Kotlin project files"
        );
        assert_eq!(d.range.start.line, 1);
        let alias = check_module_yaml("product: jvm/app\ndescription: *alias\n");
        assert!(codes(&alias).contains(&"alias-not-supported"));
        let flow = check_module_yaml("product: jvm/app\ndescription: [&a x, *a]\n");
        let alias_hits = codes(&flow)
            .iter()
            .filter(|c| **c == "alias-not-supported")
            .count();
        assert_eq!(alias_hits, 2, "{:?}", codes(&flow));
        // Quoted strings, comments and mid-word globs stay clean.
        for text in [
            "product: jvm/app\ndescription: \"&anchor *alias\"\n",
            "product: jvm/app\ndescription: 'src/*'\n",
            "product: jvm/app\ndescription: src/*\n",
            "product: jvm/app\n# &anchor *alias\ndescription: plain\n",
        ] {
            assert!(
                !codes(&check_module_yaml(text)).contains(&"alias-not-supported"),
                "unexpected alias diagnostic for {text:?}"
            );
        }
    }

    #[test]
    fn p3_yaml_tags_not_supported() {
        let standard = check_module_yaml("product: jvm/app\ndescription: !!str foo\n");
        let d = standard
            .iter()
            .find(|d| d.code.as_deref() == Some("tag-not-supported"))
            .expect("standard tag diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Secondary (`!!`) YAML type tags are not supported in Kotlin project files"
        );
        assert_eq!(d.range.start.line, 1);
        let custom = check_module_yaml("product: jvm/app\ndescription: !custom foo\n");
        let d = custom
            .iter()
            .find(|d| d.code.as_deref() == Some("tag-not-supported"))
            .expect("custom tag diagnostic");
        assert_eq!(d.message, "Unexpected custom YAML type tag");
        // Key position.
        let key = check_module_yaml("product:\n  !custom type: jvm/app\n");
        assert!(
            codes(&key).contains(&"tag-not-supported"),
            "{:?}",
            codes(&key)
        );
        // Quoted strings, comments and mid-word `!` stay clean.
        for text in [
            "product: jvm/app\ndescription: \"!custom !!str\"\n",
            "product: jvm/app\ndescription: hello!world\n",
            "product: jvm/app\n# !custom !!str\ndescription: plain\n",
        ] {
            assert!(
                !codes(&check_module_yaml(text)).contains(&"tag-not-supported"),
                "unexpected tag diagnostic for {text:?}"
            );
        }
    }

    #[test]
    fn p3_multiple_yaml_documents() {
        let out = check_module_yaml("product: jvm/app\n---\nproduct: jvm/app\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("multiple-yaml-documents"))
            .expect("multiple docs diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.message, "Multiple YAML documents are not supported");
        assert_eq!(d.range.start.line, 1);
        // Leading `---` is not a diagnostic.
        assert!(
            !codes(&check_module_yaml("---\nproduct: jvm/app\n"))
                .contains(&"multiple-yaml-documents")
        );
        // Comment-only / blank lines do not count as content.
        assert!(
            !codes(&check_module_yaml("# comment\n\n---\nproduct: jvm/app\n"))
                .contains(&"multiple-yaml-documents")
        );
        // Shared with project.yaml.
        let p = check_project_yaml("modules:\n  - app\n---\nmodules:\n  - lib\n");
        assert!(codes(&p).contains(&"multiple-yaml-documents"));
    }

    #[test]
    fn p3_compound_key_not_supported() {
        for text in [
            "product:\n  ? [a, b]\n",
            "product:\n  [a, b]: value\n",
            "product:\n  {a: b}: value\n",
        ] {
            let out = check_module_yaml(text);
            let d = out
                .iter()
                .find(|d| d.code.as_deref() == Some("compound-key-not-supported"))
                .expect("compound key diagnostic");
            assert_eq!(d.severity, Severity::Error);
            assert_eq!(
                d.message,
                "Unexpected compound key. Only string keys are supported"
            );
        }
        // Normal keys and flow values stay clean.
        let ok = check_module_yaml("product: jvm/app\ndependencies: [a:b:1]\n");
        assert!(
            !codes(&ok).contains(&"compound-key-not-supported"),
            "{:?}",
            codes(&ok)
        );
    }

    #[test]
    fn p3_mapping_key_missing() {
        for text in [
            "product: jvm/app\n: value\n",
            "product: jvm/app\n:\n",
            "product: jvm/app\napply:\n  - : value\n",
        ] {
            let out = check_module_yaml(text);
            let d = out
                .iter()
                .find(|d| d.code.as_deref() == Some("mapping-key-missing"))
                .expect("mapping key missing diagnostic");
            assert_eq!(d.severity, Severity::Error);
            assert_eq!(d.message, "Expected a mapping key");
        }
        // `:foo` and normal URL values stay clean.
        for text in [
            "product: jvm/app\ndescription: :foo\n",
            "product: jvm/app\ndescription: http://example.com\n",
        ] {
            assert!(
                !codes(&check_module_yaml(text)).contains(&"mapping-key-missing"),
                "unexpected mapping-key-missing for {text:?}"
            );
        }
    }

    #[test]
    fn p3_multiple_qualifiers_not_supported() {
        let out = check_module_yaml("product: jvm/app\ndependencies@android+jvm:\n  - a:b:1\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("multiple-qualifiers-not-supported"))
            .expect("multiple qualifiers diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.message, "Multiple qualifiers are not supported yet");
        assert!(!codes(&out).contains(&"unknown-qualifier"));
        assert!(!codes(&out).contains(&"unknown-key"));
        // Shared project.yaml path (context entry runs schema checks).
        let p = check_project_yaml_with_context("modules@jvm+jvm:\n  - app\n", None, None, None);
        assert!(codes(&p).contains(&"multiple-qualifiers-not-supported"));
        // A single qualifier stays clean.
        assert!(
            !codes(&check_module_yaml(
                "product: jvm/app\ndependencies@jvm:\n  - a:b:1\n"
            ))
            .contains(&"multiple-qualifiers-not-supported")
        );
    }

    #[test]
    fn p3_references_not_supported_in_keys() {
        let out = check_module_yaml("product:\n  ${key}: value\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("references-not-supported-in-keys"))
            .expect("key reference diagnostic");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(
            d.message,
            "References are not yet supported in the mapping keys. The string is interpreted literally"
        );
        // A reference in a value is not a key diagnostic.
        let value = check_module_yaml("product: jvm/app\ndescription: ${key}\n");
        assert!(!codes(&value).contains(&"references-not-supported-in-keys"));
        // No reference syntax in the key -> clean.
        let plain = check_module_yaml("product:\n  description: value\n");
        assert!(!codes(&plain).contains(&"references-not-supported-in-keys"));
    }

    #[test]
    fn p3_references_not_supported_values() {
        let out = check_module_yaml("product: jvm/app\ndescription: ${config.name}\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("references-not-supported"))
            .expect("reference warning");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(
            d.message,
            "References are not yet supported in this file. The string is interpreted literally"
        );
        assert_eq!(d.range.start.line, 1);
        // String interpolation on a string-typed value is allowed as a
        // reference form -> same warning, not an interpolation error.
        let interp = check_module_yaml("product: jvm/app\ndescription: hello ${config.name}!\n");
        assert!(codes(&interp).contains(&"references-not-supported"));
        assert!(!codes(&interp).contains(&"type-does-not-support-interpolation"));
        // Malformed `${` keeps only the existing syntax diagnostics.
        let malformed = check_module_yaml("product: jvm/app\ndescription: ${config\n");
        assert_eq!(codes(&malformed), ["reference-missing-closing-brace"]);
        // Plain scalar stays clean.
        assert!(
            !codes(&check_module_yaml("product: jvm/app\ndescription: plain\n"))
                .contains(&"references-not-supported")
        );
    }

    #[test]
    fn p3_type_does_not_support_interpolation() {
        let int_text = "product: jvm/app\nsettings:\n  jvm:\n    release: ${jvmRelease}0\n";
        let out = check_module_yaml(int_text);
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("type-does-not-support-interpolation"))
            .expect("integer interpolation diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Value of type \"integer | null\" doesn't support string interpolation"
        );
        assert!(!codes(&out).contains(&"references-not-supported"));
        let bool_text =
            "product: jvm/app\nsettings:\n  jvm:\n    storeParameterNames: ${flag}true\n";
        let out = check_module_yaml(bool_text);
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("type-does-not-support-interpolation"))
            .expect("boolean interpolation diagnostic");
        assert_eq!(
            d.message,
            "Value of type \"boolean\" doesn't support string interpolation"
        );
        // 2+ references also count as interpolation.
        let two = check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    release: ${a}${b}\n");
        assert!(codes(&two).contains(&"type-does-not-support-interpolation"));
        // A single pure reference is not interpolation -> Warning only.
        let pure =
            check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    release: ${jvmRelease}\n");
        assert!(codes(&pure).contains(&"references-not-supported"));
        assert!(!codes(&pure).contains(&"type-does-not-support-interpolation"));
        // Malformed syntax still reports syntax first, not interpolation.
        let malformed =
            check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    release: ${jvmRelease\n");
        assert!(codes(&malformed).contains(&"reference-missing-closing-brace"));
        assert!(!codes(&malformed).contains(&"type-does-not-support-interpolation"));
    }

    #[test]
    fn p3_template_name_without_postfix() {
        let read_bad = |p: &str| -> Option<String> { (p == "/p/foo.yaml").then(|| "".to_string()) };
        let ctx_bad = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_bad),
            ..Default::default()
        };
        let text = "product: jvm/app\napply:\n  - //foo.yaml\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx_bad));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("template-name-without-postfix"))
            .expect("template postfix diagnostic");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Template names should have a `.module-template.yaml` suffix. Skipping the suffix might result in incorrect functioning of the Kotlin Toolchain."
        );
        assert_eq!(d.range.start.line, 2);
        // `.module-template.yaml` suffix and `.amper` extension stay clean.
        let read_ok = |p: &str| -> Option<String> {
            (p == "/p/common.module-template.yaml" || p == "/p/legacy.amper")
                .then(|| "".to_string())
        };
        let ctx_ok = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_ok),
            ..Default::default()
        };
        for entry in ["//common.module-template.yaml", "//legacy.amper"] {
            let text = format!("product: jvm/app\napply:\n  - {entry}\n");
            let out =
                check_module_yaml_with_context(&text, &|_| Some(true), &|| None, Some(&ctx_ok));
            assert!(
                !codes(&out).contains(&"template-name-without-postfix"),
                "unexpected postfix diagnostic for {entry}: {:?}",
                codes(&out)
            );
        }
        // Missing file -> UnresolvedTemplate only, not the postfix rule.
        let read_none = |_p: &str| -> Option<String> { None };
        let ctx_none = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let missing = "product: jvm/app\napply:\n  - //missing.yaml\n";
        let out =
            check_module_yaml_with_context(missing, &|_| Some(true), &|| None, Some(&ctx_none));
        assert!(codes(&out).contains(&"unresolved-template"));
        assert!(!codes(&out).contains(&"template-name-without-postfix"));
        // Only the current document's entries are checked: a template that
        // applies a bad-named file does not report on the module's lines.
        let read_nested = |p: &str| -> Option<String> {
            if p == "/p/common.module-template.yaml" {
                Some("apply:\n  - //inner.yaml\n".to_string())
            } else if p == "/p/inner.yaml" {
                Some(String::new())
            } else {
                None
            }
        };
        let ctx_nested = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_nested),
            ..Default::default()
        };
        let text = "product: jvm/app\napply:\n  - //common.module-template.yaml\n";
        let out =
            check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx_nested));
        assert!(
            !codes(&out).contains(&"template-name-without-postfix"),
            "{:?}",
            codes(&out)
        );
    }

    #[test]
    fn p3_official_id_mappings() {
        for (code, id) in [
            ("alias-not-supported", "AliasesAreNotSupported"),
            ("tag-not-supported", "TagsAreNotSupported"),
            (
                "multiple-yaml-documents",
                "MultipleYAMLDocumentsAreNotSupported",
            ),
            ("compound-key-not-supported", "CompoundKeysAreNotSupported"),
            ("mapping-key-missing", "MappingKeyIsMissing"),
            (
                "multiple-qualifiers-not-supported",
                "MultipleQualifiersAreNotSupported",
            ),
            (
                "references-not-supported-in-keys",
                "ReferencesAreNotSupportedInKeys",
            ),
            ("references-not-supported", "ReferencesAreNotSupported"),
            (
                "type-does-not-support-interpolation",
                "TypeDoesNotSupportInterpolation",
            ),
            (
                "template-name-without-postfix",
                "TemplateNameWithoutPostfix",
            ),
            ("test-only-swiftpm-dependency", "TestOnlySwiftPMDependency"),
        ] {
            assert_eq!(official_id(code), Some(id), "code {code}");
        }
    }

    // ---- P3 dependency family (CLI-verified 2026-12-21, p3dep probes) ----

    #[test]
    fn p3_test_only_swiftpm_dependency_flags_and_allows() {
        // Trigger: a `swiftPackage` item in the test-only block (official
        // TestOnlySwiftPMDependency, Error; the local package form is the same
        // declaration family per DiagnoseTestOnlySwiftPMDependenciesKt).
        for key in ["swiftPackage", "localSwiftPackage"] {
            let bad = format!(
                "product: jvm/app\n{TEST_DEPS_KEY}:\n  - {key}: https://example.com/pkg.git\n"
            );
            let out = check_module_yaml(&bad);
            assert!(
                codes(&out).contains(&"test-only-swiftpm-dependency"),
                "{key}: {:?}",
                codes(&out)
            );
            let d = out
                .iter()
                .find(|d| d.code.as_deref() == Some("test-only-swiftpm-dependency"))
                .unwrap();
            assert_eq!(d.range.start.line, 2);
            assert!(d.message.starts_with("Test-only SwiftPM "), "{}", d.message);
            assert!(d.message.contains(DEPS_KEY), "{}", d.message);
            assert!(
                d.message.contains("Please move SwiftPM dependency"),
                "{}",
                d.message
            );
        }

        // Non-trigger: the same items in the top-level block are legal.
        let ok = format!(
            "product: jvm/app\n{DEPS_KEY}:\n  - swiftPackage: https://example.com/pkg.git\n"
        );
        let out = check_module_yaml(&ok);
        assert!(
            !codes(&out).contains(&"test-only-swiftpm-dependency"),
            "{:?}",
            codes(&out)
        );
    }

    #[test]
    fn p3_bom_item_accepted_without_coordinate_warning() {
        // CLI-verified 2026-12-21 (probe deps-bom/testdeps-bom): a `bom:` item
        // is a legal BOM dependency — no space/classifier coordinate warnings.
        for block in [DEPS_KEY, TEST_DEPS_KEY] {
            let text =
                format!("product: jvm/app\n{block}:\n  - bom: ch.qos.logback:logback-bom:1.5.38\n");
            let out = check_module_yaml(&text);
            let cs = codes(&out);
            assert!(
                !cs.contains(&"maven-coordinates-space"),
                "{block}: {:?}",
                cs
            );
            assert!(
                !cs.contains(&"maven-classifiers-not-supported"),
                "{block}: {:?}",
                cs
            );
        }
    }

    #[test]
    fn p3_local_module_dependency_notation_accepted() {
        // CLI-verified 2026-12-21 (probes deps-local-*): `.`/`/`-prefixed
        // items parse as local module references (inferDependencyTypeFromStringKey
        // maps them to Local); failures are resolve-time only.
        for item in ["./common", "/common"] {
            let text = format!("product: jvm/app\n{DEPS_KEY}:\n  - {item}\n");
            let out = check_module_yaml(&text);
            let cs = codes(&out);
            assert!(!cs.contains(&"bad-dependency"), "{item}: {:?}", cs);
            assert!(!cs.contains(&"maven-coordinates-slash"), "{item}: {:?}", cs);
        }
    }

    #[test]
    fn p3_swiftpm_item_children_not_unknown_keys() {
        // CLI-verified 2026-12-21 (probes deps-swift-mapping/jvm-deps-swift-map):
        // products / repository / version are SwiftPM object keys, accepted by
        // the official parse — never unknown-key warnings.
        let text = format!(
            "product: jvm/app\n{DEPS_KEY}:\n  - swiftPackage:\n      products: [x]\n      repository:\n        value: https://example.com/pkg.git\n"
        );
        let out = check_module_yaml(&text);
        let cs = codes(&out);
        assert!(!cs.contains(&"unknown-key"), "{:?}", cs);
    }

    // ---- P3: publishing / signing / JVM-release families ----

    fn p3_ctx(read: &'static dyn Fn(&str) -> Option<String>) -> ModuleContext<'static> {
        ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(read),
            ..Default::default()
        }
    }

    fn read_none(_p: &str) -> Option<String> {
        None
    }

    #[test]
    fn p3_maven_central_family_flags_defaults() {
        let ctx = p3_ctx(&read_none);
        let text =
            "product: jvm/lib\nsettings:\n  publishing:\n    mavenCentral:\n      enabled: true\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let codes = codes(&out);
        for expected in [
            "maven-central-publishing-enabled-but-disabled",
            "signing-required-for-maven-central",
            "sources-jar-required-for-maven-central",
            "required-maven-central-properties",
        ] {
            assert!(codes.contains(&expected), "missing {expected}: {codes:?}");
        }
        let req = out
            .iter()
            .find(|d| d.code.as_deref() == Some("required-maven-central-properties"))
            .unwrap();
        for prop in [
            "description",
            "publishing.group",
            "publishing.version",
            "publishing.pom.url",
            "publishing.pom.licenses",
            "publishing.pom.developers",
            "publishing.pom.scm.url",
        ] {
            assert!(
                req.message.contains(&format!("`{prop}`")),
                "{prop} not listed: {}",
                req.message
            );
        }
        // scm.connection / developerConnection stay unlisted while scm.url
        // is unset (official conditional pair).
        assert!(!req.message.contains("scm.connection"));
        // Everything anchors on the mavenCentral.enabled line (index 4).
        assert_eq!(req.range.start.line, 4);
    }

    #[test]
    fn p3_maven_central_template_values_satisfy() {
        let template = "settings:\n  publishing:\n    enabled: true\n    signArtifacts: true\n    publishSources: true\n    group: com.example\n    version: 1.0.0\n    pom:\n      description: Demo\n      url: https://example.dev\n      licenses:\n        - name: Apache-2.0\n      developers:\n        - name: A\n      scm:\n        url: https://github.com/x/y\n        connection: scm:git:x\n        developerConnection: scm:git:y\n";
        let read = move |p: &str| -> Option<String> {
            if p == "/p/common.module-template.yaml" {
                Some(template.to_string())
            } else {
                None
            }
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text = "product: jvm/lib\napply:\n  - //common.module-template.yaml\nsettings:\n  publishing:\n    mavenCentral:\n      enabled: true\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(
            out.is_empty(),
            "template values must satisfy the family: {:?}",
            out.iter()
                .map(|d| (&d.code, &d.message))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn p3_maven_central_scm_pair_when_url_set() {
        let template = "settings:\n  publishing:\n    enabled: true\n    signArtifacts: true\n    publishSources: true\n    group: g\n    version: 1.0.0\n    description: d\n    pom:\n      url: u\n      licenses:\n        - name: MIT\n      developers:\n        - name: A\n      scm:\n        url: https://x\n";
        let read = move |p: &str| -> Option<String> {
            (p == "/p/common.module-template.yaml").then(|| template.to_string())
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text = "apply:\n  - //common.module-template.yaml\nsettings:\n  publishing:\n    mavenCentral:\n      enabled: true\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let req = out
            .iter()
            .find(|d| d.code.as_deref() == Some("required-maven-central-properties"))
            .expect("scm pair missing");
        assert!(req.message.contains("`publishing.pom.scm.connection`"));
        assert!(
            req.message
                .contains("`publishing.pom.scm.developerConnection`")
        );
    }

    #[test]
    fn p3_mandatory_keystore_property() {
        let props = "storeFile=my.jks\nkeyAlias=   \n";
        let read = move |p: &str| -> Option<String> {
            (p == "/p/app/keystore.properties").then(|| props.to_string())
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text =
            "product: android/app\nsettings:\n  android:\n    signing:\n      enabled: true\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let hits: Vec<&Diagnostic> = out
            .iter()
            .filter(|d| d.code.as_deref() == Some("mandatory-keystore-property"))
            .collect();
        assert_eq!(hits.len(), 1, "{:?}", codes(&out));
        assert!(hits[0].message.contains("`keyAlias`"));
        assert!(hits[0].message.contains("/p/app/keystore.properties"));
        // jvm/lib modules are never checked.
        let text = "product: jvm/app\nsettings:\n  android:\n    signing:\n      enabled: true\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(
            codes(&out)
                .iter()
                .all(|c| *c != "mandatory-keystore-property")
        );
    }

    #[test]
    fn p3_jvm_release_too_low() {
        let dep = "settings:\n  jvm:\n    release: 21\n";
        let read = move |p: &str| -> Option<String> {
            (p == "/p/lib/module.yaml").then(|| dep.to_string())
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read),
            ..Default::default()
        };
        let text = "dependencies:\n  - ../lib\nsettings:\n  jvm:\n    release: 17\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("jvm-release-too-low"))
            .expect("jvm-release-too-low");
        assert_eq!(
            d.message,
            "Module `app` uses JVM release 17 but depends on module `lib` with a higher JVM release 21"
        );
        assert_eq!(d.range.start.line, 1);
        // No explicit own release → skipped (defaults are not guessed).
        let text = "dependencies:\n  - ../lib\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        assert!(codes(&out).iter().all(|c| *c != "jvm-release-too-low"));
    }

    // ---- B2 DESCOPE closure tests (CLI 0.15.0 probes) ----

    #[test]
    fn b2_line_break_and_gradle_format_rules() {
        let quoted =
            "product: jvm/app\ndependencies:\n  - \"ch.qos.logback:logback-classic:\\n1.5.38\"\n";
        let out = check_module_yaml(quoted);
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("maven-coordinates-line-break"))
            .expect("quoted line break");
        assert_eq!(
            d.message,
            "Maven coordinates should not contain line breaks"
        );
        let block = "product: jvm/app\ndependencies:\n  - |-\n    ch.qos.logback:logback-classic:\n    1.5.38\n";
        let out = check_module_yaml(block);
        assert!(
            codes(&out).contains(&"maven-coordinates-line-break"),
            "{:?}",
            codes(&out)
        );
        assert!(!codes(&out).contains(&"bad-dependency"));
        let gradle = "product: jvm/app\ndependencies:\n  - 'implementation(\"ch.qos.logback:logback-classic:1.5.38\")'\n";
        let ctx = ModuleContext {
            cli_version: Some("0.15"),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(gradle, &|_| Some(true), &|| None, Some(&ctx));
        let cs = codes(&out);
        assert!(cs.contains(&"maven-coordinates-valid-path"), "{cs:?}");
        assert!(cs.contains(&"maven-coordinates-gradle-format"), "{cs:?}");
        let g = out
            .iter()
            .find(|d| d.code.as_deref() == Some("maven-coordinates-gradle-format"))
            .unwrap();
        assert!(g.message.contains("Gradle-specific functions"));
        assert!(
            g.message.contains(
                "https://kotlin-toolchain.org/0.15/user-guide/dependencies/#transitivity-and-scope."
            ),
            "{}",
            g.message
        );
        // A legal quoted coordinate is accepted like the CLI scalar parser.
        let ok = "product: jvm/app\ndependencies:\n  - 'ch.qos.logback:logback-classic:1.5.38'\n";
        assert!(
            codes(&check_module_yaml(ok))
                .iter()
                .all(|c| !c.starts_with("maven-coordinates"))
        );
    }

    #[test]
    fn b2_credentials_file_rules() {
        let missing_text = "product: jvm/app\nrepositories:\n  - id: custom\n    url: https://example.com/repo\n    credentials:\n      file: missing.properties\n      usernameKey: user\n      passwordKey: pass\n";
        let read_none = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let out =
            check_module_yaml_with_context(missing_text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("credentials-file-does-not-exist"))
            .expect("credentials missing file");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Credentials file `/p/app/missing.properties` does not exist."
        );
        assert_eq!(d.range.start.line, 5);

        let read_props = |p: &str| -> Option<String> {
            (p == "/p/app/creds.properties").then(|| "user=alice\n".to_string())
        };
        let text = "product: jvm/app\nrepositories:\n  - id: custom\n    url: https://example.com/repo\n    credentials:\n      file: creds.properties\n      usernameKey: user\n      passwordKey: pass\n";
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_props),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("credentials-file-does-not-have-key"))
            .expect("credentials missing key");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Credentials file `/p/app/creds.properties` does not have the key `pass`. Available keys are: [`user`]"
        );
        assert_eq!(d.range.start.line, 7);
        assert!(!codes(&out).contains(&"credentials-file-does-not-exist"));
    }

    #[test]
    fn b2_signing_keystore_family_rules() {
        let text =
            "product: android/app\nsettings:\n  android:\n    signing:\n      enabled: true\n";
        let read_none = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("signing-enabled-without-properties-file"))
            .expect("signing without properties file");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(
            d.message,
            "Android signing enabled, but `/p/app/keystore.properties` does not exist"
        );

        let props = "storeFile=missing.jks\n";
        let read_props = move |p: &str| -> Option<String> {
            (p == "/p/app/keystore.properties").then(|| props.to_string())
        };
        let stat = |p: &str| -> Option<openidea_plugin::FileKind> {
            (p == "/p/app/keystore.properties").then_some(openidea_plugin::FileKind::File)
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_props),
            stat: Some(&stat),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let cs = codes(&out);
        for key in ["storePassword", "keyAlias", "keyPassword"] {
            assert!(
                out.iter().any(|d| {
                    d.code.as_deref() == Some("keystore-properties-does-not-contain-key")
                        && d.message.contains(&format!("`{key}`"))
                }),
                "{key} missing: {cs:?}"
            );
        }
        assert!(cs.contains(&"mandatory-keystore-property"), "{cs:?}");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("keystore-file-does-not-exist"))
            .expect("keystore file missing");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.message, "Keystore file `missing.jks` does not exist");
        assert!(!cs.contains(&"signing-enabled-without-properties-file"));
    }

    #[test]
    fn b2_java_incremental_requires_jdk21() {
        let read_none = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let text = "product: jvm/app\nsettings:\n  java:\n    compileIncrementally: true\n  jvm:\n    jdk:\n      version: 20\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("java-incremental-compilation-requires-java16"))
            .expect("java incremental error");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Java incremental compilation requires JDK 21 or higher, but this module uses JDK 20."
        );
        assert_eq!(d.range.start.line, 3);
        let ok = text.replace("version: 20", "version: 21");
        let out = check_module_yaml_with_context(&ok, &|_| Some(true), &|| None, Some(&ctx));
        assert!(
            !codes(&out).contains(&"java-incremental-compilation-requires-java16"),
            "{:?}",
            codes(&out)
        );
    }

    #[test]
    fn b2_module_dependency_graph_rules() {
        let modules = ["app".to_string(), "libs/foo".to_string()];
        let read_none = |_p: &str| -> Option<String> { None };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/app"),
            module_dir_rel: Some("app"),
            project_modules: Some(modules.as_slice()),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let text = "product: jvm/app\ndependencies:\n  - //foo\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("unresolved-module-dependency"))
            .expect("unresolved dependency");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Cannot find module file in `//foo`. Did you mean `//libs/foo`?"
        );
        let ctx_rel = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/a"),
            module_dir_rel: Some("a"),
            project_modules: Some(&["a".to_string()]),
            read_file: Some(&read_none),
            ..Default::default()
        };
        let out = check_module_yaml_with_context(
            "product: jvm/app\ndependencies:\n  - ./../missing\n",
            &|_| Some(true),
            &|| None,
            Some(&ctx_rel),
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("unresolved-module-dependency"))
            .unwrap();
        assert_eq!(d.message, "Cannot find module file in `//missing`");

        // ModuleDependencyDoesntHaveNeededPlatforms + PublishingSettingsMissingInDependencies
        let modules2 = ["a".to_string(), "b".to_string()];
        let read = |p: &str| -> Option<String> {
            if p == "/p/b/module.yaml" {
                Some("product:\n  type: kmp/lib\n  platforms: [android]\n".to_string())
            } else {
                None
            }
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/a"),
            module_dir_rel: Some("a"),
            project_modules: Some(modules2.as_slice()),
            read_file: Some(&read),
            ..Default::default()
        };
        let text = "product: jvm/app\ndependencies:\n  - //b\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("module-dependency-doesnt-have-needed-platforms"))
            .expect("platforms error");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Module `b` does not support compiling to platforms [`jvm`]"
        );

        let read_pub = |p: &str| -> Option<String> {
            (p == "/p/b/module.yaml").then(|| "product: jvm/lib\n".to_string())
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/a"),
            module_dir_rel: Some("a"),
            project_modules: Some(modules2.as_slice()),
            read_file: Some(&read_pub),
            ..Default::default()
        };
        let text = "product: jvm/lib\nsettings:\n  publishing:\n    enabled: true\ndependencies:\n  - //b\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("publishing-settings-missing-in-dependencies"))
            .expect("publishing dependency error");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Module `a` is configured for publishing but depends on module `b` which is not"
        );

        // ModuleDependencyLoopProblem.
        let modules3 = ["a".to_string(), "b".to_string()];
        let read_loop = |p: &str| -> Option<String> {
            (p == "/p/b/module.yaml")
                .then(|| "product: jvm/app\ndependencies:\n  - //a\n".to_string())
        };
        let ctx = ModuleContext {
            project_root: Some("/p"),
            module_dir: Some("/p/a"),
            module_dir_rel: Some("a"),
            project_modules: Some(modules3.as_slice()),
            read_file: Some(&read_loop),
            ..Default::default()
        };
        let text = "product: jvm/app\ndependencies:\n  - //b\n";
        let out = check_module_yaml_with_context(text, &|_| Some(true), &|| None, Some(&ctx));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("module-dependency-loop"))
            .expect("module loop");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Module dependencies loop detected: `a -> b -> a`"
        );
    }

    #[test]
    fn b2_missing_value_uses_schema_render() {
        for (text, expected) in [
            (
                "product: jvm/app\ndescription:\n",
                "Expected a value: `string | null`",
            ),
            (
                "product: jvm/app\nlayout:\n",
                "Expected a value: `AmperLayout ( \"default\" | \"maven-like\" )`",
            ),
            (
                "product: jvm/app\nsettings:\n  jvm:\n    release:\n",
                "Expected a value: `integer | null`",
            ),
            (
                "product: jvm/app\nsettings:\n",
                "Expected a value: `Settings {..}`",
            ),
            (
                "product: jvm/app\ndependencies:\n",
                "Expected a value: `sequence [Dependency] | null`",
            ),
            (
                "product: jvm/app\nrepositories:\n",
                "Expected a value: `sequence [Repository] | null`",
            ),
            (
                "product: jvm/app\napply:\n",
                "Expected a value: `sequence [path] | null`",
            ),
            (
                "product: jvm/app\naliases:\n",
                "Expected a value: `mapping {string : sequence [Platform]} | null`",
            ),
        ] {
            let out = check_module_yaml(text);
            let d = out
                .iter()
                .find(|d| d.code.as_deref() == Some("missing-value"))
                .unwrap_or_else(|| {
                    panic!("missing-value not emitted for {text:?}: {:?}", codes(&out))
                });
            assert_eq!(d.message, expected, "text {text:?}");
            assert_eq!(d.severity, Severity::Error);
        }
        // product / product.type stay on their dedicated rules.
        let out = check_module_yaml("product:\n");
        assert!(!codes(&out).contains(&"missing-value"));
        assert!(codes(&out).contains(&"blank-value"));
    }

    #[test]
    fn b2_required_property_groups() {
        let out = check_module_yaml("product: jvm/app\nrepositories:\n  - id: custom\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("no-value-for-required-property"))
            .expect("required stack rule");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(d.message, "No value for required property `url`.");
        assert_eq!(d.range.start.line, 2);

        let creds = "product: jvm/app\nrepositories:\n  - id: custom\n    url: https://example.com/repo\n    credentials:\n      file: creds.properties\n";
        let out = check_module_yaml(creds);
        let d = out
            .iter()
            .find(|d| {
                d.code.as_deref() == Some("no-value-for-required-property")
                    && d.message.contains("passwordKey")
            })
            .expect("grouped required error");
        assert_eq!(
            d.message,
            "No value for required properties: `passwordKey`, `usernameKey`."
        );
        assert_eq!(d.range.start.line, 5);

        let license = "product: jvm/lib\nsettings:\n  publishing:\n    pom:\n      licenses:\n        - url: https://example.com\n";
        let out = check_module_yaml(license);
        let d = out
            .iter()
            .find(|d| {
                d.code.as_deref() == Some("no-value-for-required-property")
                    && d.message.contains("name")
            })
            .expect("license required name");
        assert_eq!(d.message, "No value for required property `name`.");
    }

    #[test]
    fn b2_deprecated_property_metadata() {
        let out = check_module_yaml("product: jvm/app\nsettings:\n  publishing:\n    name: foo\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("deprecated-property"))
            .expect("deprecated publishing.name");
        assert_eq!(d.severity, Severity::Warning);
        assert_eq!(d.message, "Obsolete, use `artifactId` instead");
        assert_eq!(d.range.start.line, 3);

        let out = check_module_yaml(
            "product: jvm/app\nsettings:\n  kotlin:\n    serialization:\n      format: json\n",
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("deprecated-property"))
            .expect("deprecated serialization.format");
        assert_eq!(d.severity, Severity::Warning);
        assert!(
            d.message
                .contains("`serialization.format` setting is deprecated")
        );

        let out = check_module_yaml(
            "product: jvm/app\nsettings:\n  kotlin:\n    languageFeatures: [foo]\n",
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("deprecated-property"))
            .expect("deprecated languageFeatures");
        assert_eq!(d.severity, Severity::Error);
        assert!(d.message.starts_with("This kind of compiler arguments"));

        let out = check_module_yaml(
            "product: android/app\nsettings:\n  android:\n    applicationId: com.example.app\n    maxSdk: 30\n",
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("deprecated-property"))
            .expect("deprecated maxSdk");
        assert_eq!(d.severity, Severity::Error);
        assert!(d.message.starts_with("The Android `maxSdk` setting"));
    }

    #[test]
    fn b2_map_sequence_shape_rules() {
        let out = check_module_yaml("product: jvm/app\naliases:\n  - foo\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("expected-key-value"))
            .expect("expected key value");
        assert_eq!(d.message, "Expected a key-value pair, but got `{0}`");
        assert_eq!(d.range.start.line, 2);
        let out = check_module_yaml("product: jvm/app\naliases:\n  - foo: [jvm]\n    bar: [jvm]\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("expected-single-key-value-pair"))
            .expect("expected single pair");
        assert_eq!(d.message, "Expected a single key-value pair");
        let ok = check_module_yaml("product: jvm/app\naliases:\n  - foo: [jvm]\n");
        assert!(!codes(&ok).contains(&"expected-key-value"));
        assert!(!codes(&ok).contains(&"expected-single-key-value-pair"));
        let inline = check_module_yaml("product: jvm/app\naliases: [foo]\n");
        assert!(codes(&inline).contains(&"expected-key-value"));
    }

    #[test]
    fn b2_interpolation_uses_full_type_render() {
        let out = check_module_yaml("product: jvm/app\nlayout: ${a}x\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("type-does-not-support-interpolation"))
            .expect("enum interpolation");
        assert_eq!(
            d.message,
            "Value of type \"AmperLayout\" doesn't support string interpolation"
        );
        let out = check_module_yaml("product: jvm/app\nsettings:\n  jvm:\n    mainClass: ${a}x\n");
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("type-does-not-support-interpolation"))
            .expect("string-semantics interpolation");
        assert_eq!(
            d.message,
            "Value of type \"non-blank jvm-main-class | null\" doesn't support string interpolation"
        );
    }

    #[test]
    fn b2_project_glob_rules() {
        let find = |glob: &str, _limit: u32| -> Vec<String> {
            if glob == "**/module.yaml" {
                vec!["libs/a/module.yaml".to_string()]
            } else {
                Vec::new()
            }
        };
        let out = check_project_yaml_with_context(
            "modules:\n  - //nomatch*\n",
            Some("/p"),
            None,
            Some(&find),
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("glob-matches-nothing"))
            .expect("glob matches nothing");
        assert_eq!(d.severity, Severity::Info);
        assert_eq!(
            d.message,
            "Glob pattern `//nomatch*` doesn't match any Kotlin module directory under the project root"
        );
        // Exact CLI quirk: the raw `//libs/*` pattern does not match relative
        // file paths, while `libs/*` does.
        let out = check_project_yaml_with_context(
            "modules:\n  - libs/*\n",
            Some("/p"),
            None,
            Some(&find),
        );
        assert!(
            !codes(&out).contains(&"glob-matches-nothing"),
            "{:?}",
            codes(&out)
        );
        let out = check_project_yaml_with_context(
            "modules:\n  - //libs/*\n",
            Some("/p"),
            None,
            Some(&find),
        );
        assert!(codes(&out).contains(&"glob-matches-nothing"));
        let out = check_project_yaml_with_context(
            "modules:\n  - //[abc\n",
            Some("/p"),
            None,
            Some(&find),
        );
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("invalid-glob-pattern"))
            .expect("invalid glob");
        assert_eq!(d.severity, Severity::Error);
        assert_eq!(
            d.message,
            "Invalid glob pattern `//[abc`: Missing '] near index 5\n//[abc\n     ^"
        );
        assert!(!codes(&out).contains(&"glob-matches-nothing"));
        let out =
            check_project_yaml_with_context("modules:\n  - //a{b\n", Some("/p"), None, Some(&find));
        let d = out
            .iter()
            .find(|d| d.code.as_deref() == Some("invalid-glob-pattern"))
            .expect("invalid brace glob");
        assert!(d.message.ends_with("Missing '} near index 4\n//a{b\n    ^"));
    }

    #[test]
    fn b2_descope_official_ids_registered() {
        for (code, id) in [
            (
                "maven-coordinates-line-break",
                "MavenCoordinatesHaveLineBreak",
            ),
            (
                "maven-coordinates-gradle-format",
                "CoordinatesInGradleFormat",
            ),
            ("missing-value", "MissingValue"),
            (
                "no-value-for-required-property",
                "NoValueForRequiredProperty",
            ),
            ("deprecated-property", "DeprecatedProperty"),
            ("expected-key-value", "ExpectedKeyValue"),
            (
                "expected-single-key-value-pair",
                "ExpectedSingleKeyValuePair",
            ),
            ("unresolved-module-dependency", "UnresolvedModuleDependency"),
            ("module-dependency-loop", "ModuleDependencyLoopProblem"),
            (
                "module-dependency-doesnt-have-needed-platforms",
                "ModuleDependencyDoesntHaveNeededPlatforms",
            ),
            (
                "publishing-settings-missing-in-dependencies",
                "PublishingSettingsMissingInDependencies",
            ),
            (
                "java-incremental-compilation-requires-java16",
                "JavaIncrementalCompilationRequiresJava16",
            ),
            (
                "credentials-file-does-not-exist",
                "CredentialsFileDoesNotExist",
            ),
            (
                "credentials-file-does-not-have-key",
                "CredentialsFileDoesNotHaveKey",
            ),
            (
                "signing-enabled-without-properties-file",
                "SigningEnabledWithoutPropertiesFile",
            ),
            (
                "keystore-properties-does-not-contain-key",
                "KeystorePropertiesDoesNotContainKey",
            ),
            ("keystore-file-does-not-exist", "KeystoreFileDoesNotExist"),
            ("glob-matches-nothing", "GlobMatchesNothing"),
            ("invalid-glob-pattern", "InvalidGlobPattern"),
        ] {
            assert_eq!(official_id(code), Some(id), "code {code}");
        }
    }
}
