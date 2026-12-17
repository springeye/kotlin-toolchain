//! GENERATED FILE — do not edit by hand.
#![allow(non_upper_case_globals)] // 生成文件：静态名 N_xxx 镜像 schema 类型标识，保留生成器原样命名
//! Source: `_ref_kotlin-toolchain/sources/frontend-api/**/schema/*.kt` (Apache-2.0)
//! Generator: `scripts/extract_schema_data.py` — rerun to regenerate (idempotent).

/// Built-in catalogue aliases for dependency list items (without the leading
/// `$`): e.g. `$compose.ui` -> "compose.ui". Extracted from the reference
/// checkout's `sources/frontend/schema/testResources/catalogs/built-in-catalogue.yaml`
/// (same source the generator reads; see docs/module-yaml-schema.md).
pub const BUILTIN_CATALOG_ALIASES: &[&str] = &[
    "compose.animation",
    "compose.animationGraphics",
    "compose.foundation",
    "compose.material",
    "compose.material3",
    "compose.runtime",
    "compose.runtimeSaveable",
    "compose.ui",
    "compose.uiTooling",
    "compose.preview",
    "compose.components.resources",
    "compose.html.svg",
    "compose.html.testUtils",
    "compose.html.core",
    "compose.desktop.components.splitPane",
    "compose.desktop.components.animatedImage",
    "compose.desktop.linux_x64",
    "compose.desktop.linux_arm64",
    "compose.desktop.windows_x64",
    "compose.desktop.macos_x64",
    "compose.desktop.macos_arm64",
    "compose.desktop.uiTestJUnit4",
];

#[derive(Clone, Copy)]
pub enum Since {
    Stable,
    New,
}

#[derive(Clone)]
pub enum Kind {
    Object,
    Str,
    Bool,
    Int,
    Enum(&'static [&'static str]),
    List(&'static str),
    Variant,
}

pub struct Entry {
    pub name: &'static str,
    pub kind: Kind,
    pub doc: &'static str,
    pub since: Since,
}

#[derive(Clone, Copy)]
pub enum SchemaFile {
    Module,
    Project,
}

pub(crate) struct Def {
    pub name: &'static str,
    pub kind: Kind,
    pub doc: &'static str,
    pub since: Since,
    pub child: Option<&'static Node>,
}

pub(crate) struct Node {
    pub entries: &'static [Def],
}

static N_BomDependency: Node = Node {
    entries: &[Def {
        name: "bom",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_CatalogDependency: Node = Node {
    entries: &[
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "catalogKey",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ExternalMavenDependency: Node = Node {
    entries: &[
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_InternalDependency: Node = Node {
    entries: &[
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "path",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_LocalSwiftPMDependencySchema: Node = Node {
    entries: &[Def {
        name: "localSwiftPackage",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_RemoteSwiftPMDependencySchema: Node = Node {
    entries: &[Def {
        name: "swiftPackage",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_ScopedDependency: Node = Node {
    entries: &[
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_UnscopedBomDependency: Node = Node {
    entries: &[Def {
        name: "bom",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_UnscopedModuleDependency: Node = Node {
    entries: &[Def {
        name: "path",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N___deps__: Node = Node {
    entries: &[
        Def {
            name: "bom",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "catalogKey",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "path",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "localSwiftPackage",
            kind: Kind::Str,
            doc: "",
            since: Since::New,
            child: None,
        },
        Def {
            name: "swiftPackage",
            kind: Kind::Str,
            doc: "",
            since: Since::New,
            child: None,
        },
        Def {
            name: "groupId",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "artifactId",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "classifier",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "packagingType",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JdkSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "distributions",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "selectionMode",
            kind: Kind::Enum(&["auto", "alwaysProvision", "javaHome"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "acknowledgedLicenses",
            kind: Kind::List("Enum"),
            doc: "Declares that the user understands and accepts the licenses for the given JDK distributions.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JvmTestSettings: Node = Node {
    entries: &[
        Def {
            name: "junitPlatformVersion",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "systemProperties",
            kind: Kind::Object,
            doc: "Pass JVM system properties to set for the test process.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "extraEnvironment",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "freeJvmArgs",
            kind: Kind::List("Str"),
            doc: "Pass any JVM command line arguments to the test process.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JvmSettings: Node = Node {
    entries: &[
        Def {
            name: "jdk",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_JdkSettings),
        },
        Def {
            name: "release",
            kind: Kind::Int,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "mainClass",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "storeParameterNames",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "test",
            kind: Kind::Object,
            doc: "JVM test-specific settings",
            since: Since::Stable,
            child: Some(&N_JvmTestSettings),
        },
        Def {
            name: "runtimeClasspathMode",
            kind: Kind::Enum(&["classes", "jars"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JavaAnnotationProcessingSettings: Node = Node {
    entries: &[
        Def {
            name: "processors",
            kind: Kind::List("Str"),
            doc: "The list of annotation processors to use. Each item can be a path to a local module, a catalog reference, or maven coordinates",
            since: Since::Stable,
            child: Some(&N___deps__),
        },
        Def {
            name: "processorOptions",
            kind: Kind::Object,
            doc: "Options to pass to annotation processors",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JavaSettings: Node = Node {
    entries: &[
        Def {
            name: "annotationProcessing",
            kind: Kind::Object,
            doc: "Java annotation processing settings",
            since: Since::Stable,
            child: Some(&N_JavaAnnotationProcessingSettings),
        },
        Def {
            name: "freeCompilerArgs",
            kind: Kind::List("Str"),
            doc: "Pass any compiler option directly to the Java compiler",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "compileIncrementally",
            kind: Kind::Bool,
            doc: "Enables incremental compilation for Java sources",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_KspSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "processors",
            kind: Kind::List("Str"),
            doc: "The list of KSP processors to use. Each item can be a path to a local module, a catalog reference, or maven coordinates.",
            since: Since::Stable,
            child: Some(&N___deps__),
        },
        Def {
            name: "processorOptions",
            kind: Kind::Object,
            doc: "Some options to pass to KSP processors. Refer to each processor documentation for details.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_SerializationSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_NoArgSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the Kotlin no-arg compiler plugin",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "annotations",
            kind: Kind::List("Str"),
            doc: "List of annotations that trigger no-arg constructor generation. Classes annotated with these annotations will have a no-arg constructor generated.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "invokeInitializers",
            kind: Kind::Bool,
            doc: "Whether to call initializers in the synthesized constructor. By default, initializers are not called.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "presets",
            kind: Kind::List("Enum"),
            doc: "Predefined sets of annotations. Currently only 'jpa' preset is supported, which automatically includes JPA entity annotations.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_AllOpenSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the [Kotlin all-open](https://kotlinlang.org/docs/all-open-plugin.html)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "annotations",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "presets",
            kind: Kind::List("Enum"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_DataFrameSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the [Kotlin Dataframe](https://kotlin.github.io/dataframe/home.html)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_JsPlainObjectsSettings: Node = Node {
    entries: &[Def {
        name: "enabled",
        kind: Kind::Bool,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_PowerAssertSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the Kotlin power-assert compiler plugin",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "functions",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_KotlinxRpcSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the kotlinx.rpc compiler plugin",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Applies the kotlinx.rpc BOM to enforce dependency version alignment",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "annotationTypeSafetyEnabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ThirdPartyCompilerPlugin: Node = Node {
    entries: &[
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "dependency",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "options",
            kind: Kind::Object,
            doc: "The options to pass to this compiler plugin, as a key-value map.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_KotlinSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "languageVersion",
            kind: Kind::Enum(&["2.5", "2.4", "2.3", "2.2", "2.1", "2.0"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "apiVersion",
            kind: Kind::Enum(&["2.5", "2.4", "2.3", "2.2", "2.1", "2.0"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "compileIncrementally",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "allWarningsAsErrors",
            kind: Kind::Bool,
            doc: "Turn any warnings into a compilation error",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "freeCompilerArgs",
            kind: Kind::List("Str"),
            doc: "Pass any [compiler option](https://kotlinlang.org/docs/compiler-reference.html#compiler-options)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "suppressWarnings",
            kind: Kind::Bool,
            doc: "Suppress the compiler from displaying warnings during compilation",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "explicitApi",
            kind: Kind::Enum(&["strict", "warning", "disable"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "verbose",
            kind: Kind::Bool,
            doc: "Enables verbose logging output which includes details of the compilation process",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "linkerOptions",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "debug",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "optimization",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "progressiveMode",
            kind: Kind::Bool,
            doc: "Enables the [progressive mode for the compiler](https://kotlinlang.org/docs/compiler-reference.html#progressive)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "languageFeatures",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "optIns",
            kind: Kind::List("Str"),
            doc: "Usages of API that [requires opt-in](https://kotlinlang.org/docs/opt-in-requirements.html)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "ksp",
            kind: Kind::Object,
            doc: "[KSP (Kotlin Symbol Processing)",
            since: Since::Stable,
            child: Some(&N_KspSettings),
        },
        Def {
            name: "serialization",
            kind: Kind::Object,
            doc: "Configure [Kotlin serialization](https://github.com/Kotlin/kotlinx.serialization)",
            since: Since::Stable,
            child: Some(&N_SerializationSettings),
        },
        Def {
            name: "noArg",
            kind: Kind::Object,
            doc: "Configure the [Kotlin no-arg compiler plugin](https://kotlinlang.org/docs/no-arg-plugin.html)",
            since: Since::Stable,
            child: Some(&N_NoArgSettings),
        },
        Def {
            name: "allOpen",
            kind: Kind::Object,
            doc: "Configure the [Kotlin all-open compiler plugin](https://kotlinlang.org/docs/all-open-plugin.html)",
            since: Since::Stable,
            child: Some(&N_AllOpenSettings),
        },
        Def {
            name: "dataframe",
            kind: Kind::Object,
            doc: "Configure the [Kotlin Dataframe](https://kotlin.github.io/dataframe/home.html)",
            since: Since::Stable,
            child: Some(&N_DataFrameSettings),
        },
        Def {
            name: "jsPlainObjects",
            kind: Kind::Object,
            doc: "Configure the [Kotlin JS plain objects compiler plugin](https://kotlinlang.org/docs/js-plain-objects.html)",
            since: Since::Stable,
            child: Some(&N_JsPlainObjectsSettings),
        },
        Def {
            name: "powerAssert",
            kind: Kind::Object,
            doc: "Configure the [Kotlin power-assert compiler plugin](https://kotlinlang.org/docs/power-assert.html)",
            since: Since::Stable,
            child: Some(&N_PowerAssertSettings),
        },
        Def {
            name: "rpc",
            kind: Kind::Object,
            doc: "Configure the [kotlinx.rpc compiler plugin](https://kotlin.github.io/kotlinx-rpc/)",
            since: Since::Stable,
            child: Some(&N_KotlinxRpcSettings),
        },
        Def {
            name: "compilerPlugins",
            kind: Kind::List("Object"),
            doc: "Configure third party plugins for the Kotlin compiler. Note: IDE support might be limited.",
            since: Since::Stable,
            child: Some(&N_ThirdPartyCompilerPlugin),
        },
    ],
};

static N_AndroidCompileSdkVersion: Node = Node {
    entries: &[
        Def {
            name: "apiLevel",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "minorApiLevel",
            kind: Kind::Str,
            doc: "Minor API level of the Android API.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "sdkExtension",
            kind: Kind::Int,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_AndroidSigningSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables signing with keystore",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "propertiesFile",
            kind: Kind::Str,
            doc: "Properties file where the keystore data is stored.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_AndroidJavaResourcesPackagingSettings: Node = Node {
    entries: &[
        Def {
            name: "excludes",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "merges",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "pickFirsts",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ParcelizeSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "additionalAnnotations",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_DesugaringSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "library",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_AndroidSettings: Node = Node {
    entries: &[
        Def {
            name: "minSdk",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "targetSdk",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "compileSdk",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_AndroidCompileSdkVersion),
        },
        Def {
            name: "applicationId",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "namespace",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "signing",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_AndroidSigningSettings),
        },
        Def {
            name: "versionCode",
            kind: Kind::Int,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "versionName",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "resourcePackaging",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_AndroidJavaResourcesPackagingSettings),
        },
        Def {
            name: "abiFilters",
            kind: Kind::Enum(&["arm64-v8a", "armeabi-v7a", "x86_64", "x86", "riscv64"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "parcelize",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_ParcelizeSettings),
        },
        Def {
            name: "desugaring",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_DesugaringSettings),
        },
        Def {
            name: "buildToolsVersion",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ComposeResourcesSettings: Node = Node {
    entries: &[
        Def {
            name: "packageName",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "nameOfResClass",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "exposedAccessors",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ComposeExperimentalHotReloadSettings: Node = Node {
    entries: &[Def {
        name: "version",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_ComposeExperimentalSettings: Node = Node {
    entries: &[Def {
        name: "hotReload",
        kind: Kind::Object,
        doc: "Experimental Compose hot-reload settings",
        since: Since::Stable,
        child: Some(&N_ComposeExperimentalHotReloadSettings),
    }],
};

static N_ComposeSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the Compose compiler plugin, runtime dependency, and library catalog",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "resources",
            kind: Kind::Object,
            doc: "Compose Resources settings",
            since: Since::Stable,
            child: Some(&N_ComposeResourcesSettings),
        },
        Def {
            name: "experimental",
            kind: Kind::Object,
            doc: "Experimental Compose settings",
            since: Since::New,
            child: Some(&N_ComposeExperimentalSettings),
        },
    ],
};

static N_LicenseInfo: Node = Node {
    entries: &[
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ScmInfo: Node = Node {
    entries: &[
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "connection",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "developerConnection",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_DeveloperInfo: Node = Node {
    entries: &[
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "Some unique ID for this developer across an organization or in the SCM.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "The URL to this developer's website.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "email",
            kind: Kind::Str,
            doc: "The email address of this developer.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "organization",
            kind: Kind::Str,
            doc: "The organization to which this developer belongs.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "organizationUrl",
            kind: Kind::Str,
            doc: "The URL to the website of this developer's organization.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_PomSettings: Node = Node {
    entries: &[
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "description",
            kind: Kind::Str,
            doc: "A description for this module. Defaults to the Kotlin module description.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "licenses",
            kind: Kind::List("Object"),
            doc: "",
            since: Since::Stable,
            child: Some(&N_LicenseInfo),
        },
        Def {
            name: "scm",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_ScmInfo),
        },
        Def {
            name: "developers",
            kind: Kind::List("Object"),
            doc: "",
            since: Since::Stable,
            child: Some(&N_DeveloperInfo),
        },
    ],
};

static N_MavenCentralSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables publication to Maven Central, which can then be triggered using `kotlin publish mavenCentral`.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "publishingMode",
            kind: Kind::Enum(&["manual", "auto"]),
            doc: "Configures whether the publication should be fully automated, or pause for manual verification.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "notifyKlibsIo",
            kind: Kind::Bool,
            doc: "If set to true, notification is sent to klibs.io automatically after successfully publishing artifacts.",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_PublishingSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the publication of the module to Maven repositories (via `./kotlin publish`)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "group",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "artifactId",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "pom",
            kind: Kind::Object,
            doc: "Custom metadata to configure in the published `pom.xml` file.",
            since: Since::Stable,
            child: Some(&N_PomSettings),
        },
        Def {
            name: "signArtifacts",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "publishSources",
            kind: Kind::Bool,
            doc: "If set to true, JARs with sources for each platform are published as extra artifacts.",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "checksums",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "mavenCentral",
            kind: Kind::Object,
            doc: "Configures publication to Maven Central (via the Publish portal)",
            since: Since::Stable,
            child: Some(&N_MavenCentralSettings),
        },
    ],
};

static N_NativeSettings: Node = Node {
    entries: &[Def {
        name: "entryPoint",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        child: None,
    }],
};

static N_KtorOpenApiSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "codeInference",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "onlyCommented",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "debug",
            kind: Kind::Bool,
            doc: "Enables debug logging in the Ktor compiler plugin for OpenAPI",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "logDir",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_KtorSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Whether to apply the Ktor BOM or not",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "openApi",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_KtorOpenApiSettings),
        },
    ],
};

static N_SpringBootSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the Spring Boot framework support. This configures some Kotlin compiler plugins with Spring presets, and generates a built-in catalog with ",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Whether to apply the spring-boot-dependencies BOM or not",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_LombokSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables Lombok",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_Settings: Node = Node {
    entries: &[
        Def {
            name: "jvm",
            kind: Kind::Object,
            doc: "Settings that apply to all JVM-related sources (both Java and Kotlin)",
            since: Since::Stable,
            child: Some(&N_JvmSettings),
        },
        Def {
            name: "java",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_JavaSettings),
        },
        Def {
            name: "kotlin",
            kind: Kind::Object,
            doc: "Settings to configure the compilation of Kotlin sources",
            since: Since::Stable,
            child: Some(&N_KotlinSettings),
        },
        Def {
            name: "android",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_AndroidSettings),
        },
        Def {
            name: "compose",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_ComposeSettings),
        },
        Def {
            name: "junit",
            kind: Kind::Enum(&["junit-4", "junit-5", "none"]),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "publishing",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_PublishingSettings),
        },
        Def {
            name: "native",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: Some(&N_NativeSettings),
        },
        Def {
            name: "ktor",
            kind: Kind::Object,
            doc: "Ktor server settings",
            since: Since::Stable,
            child: Some(&N_KtorSettings),
        },
        Def {
            name: "springBoot",
            kind: Kind::Object,
            doc: "Spring Boot settings",
            since: Since::Stable,
            child: Some(&N_SpringBootSettings),
        },
        Def {
            name: "lombok",
            kind: Kind::Object,
            doc: "Lombok settings",
            since: Since::Stable,
            child: Some(&N_LombokSettings),
        },
    ],
};

static N_Repository: Node = Node {
    entries: &[
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "credentials",
            kind: Kind::Str,
            doc: "Credentials to connect to this repository",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "publish",
            kind: Kind::Bool,
            doc: "Whether this repository can be used to publish artifacts",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "resolve",
            kind: Kind::Bool,
            doc: "Whether this repository can be used to resolve artifacts",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "file",
            kind: Kind::Str,
            doc: "A relative path to a file with the credentials. Currently, only `*.property` files are supported",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "usernameKey",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "passwordKey",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_ModuleProduct: Node = Node {
    entries: &[
        Def {
            name: "type",
            kind: Kind::Enum(&[
                "lib",
                "jvm/app",
                "jvm/lib",
                "kmp/lib",
                "jvm/amper-plugin",
                "android/app",
                "ios/app",
                "macos/app",
                "linux/app",
                "windows/app",
                "wasm-js/app",
                "wasm-wasi/app",
                "js/app",
            ]),
            doc: "What type of product to generate",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "platforms",
            kind: Kind::List("Str"),
            doc: "What platforms to generate the product for",
            since: Since::Stable,
            child: None,
        },
    ],
};

static N_Module: Node = Node {
    entries: &[
        Def {
            name: "dependencies",
            kind: Kind::List("Str"),
            doc: "The list of modules and libraries necessary to build the Module. [Read more](https://www.jetbrains.com/help/amper/dependencies)",
            since: Since::Stable,
            child: Some(&N___deps__),
        },
        Def {
            name: "settings",
            kind: Kind::Object,
            doc: "Configures the toolchains used in the build process. [Read more](https://www.jetbrains.com/help/amper/basics/#settings)",
            since: Since::Stable,
            child: Some(&N_Settings),
        },
        Def {
            name: "apply",
            kind: Kind::List("Str"),
            doc: "Lists the templates applied to the module. [Read more](https://www.jetbrains.com/help/amper/templates/)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "repositories",
            kind: Kind::List("Object"),
            doc: "The list of repositories used to look up and download external dependencies. [Read more](https://www.jetbrains.com/help/amper/dependencies/#managing-maven-repositories)",
            since: Since::Stable,
            child: Some(&N_Repository),
        },
        Def {
            name: "plugins",
            kind: Kind::Str,
            doc: "Plugins registered in `project.yaml` can be enabled and configured here",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "mavenPlugins",
            kind: Kind::Str,
            doc: "Maven plugin mojos (from Maven plugins registered in `project.yaml`)",
            since: Since::New,
            child: None,
        },
        Def {
            name: "layout",
            kind: Kind::Enum(&["default", "maven-like", "amper"]),
            doc: "File layout of the module. [Read more](https://www.jetbrains.com/help/amper/advanced/maven-like-layout)",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "product",
            kind: Kind::Object,
            doc: "Defines what should be produced out of the module. Read more about the [product types](https://www.jetbrains.com/help/amper/product-types/)",
            since: Since::Stable,
            child: Some(&N_ModuleProduct),
        },
        Def {
            name: "description",
            kind: Kind::Str,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "aliases",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "pluginInfo",
            kind: Kind::Str,
            doc: "",
            since: Since::New,
            child: None,
        },
    ],
};

static N_Project: Node = Node {
    entries: &[
        Def {
            name: "modules",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            child: None,
        },
        Def {
            name: "plugins",
            kind: Kind::List("Object"),
            doc: "",
            since: Since::New,
            child: Some(&N_UnscopedModuleDependency),
        },
        Def {
            name: "mavenPlugins",
            kind: Kind::Str,
            doc: "Maven plugin mojos (from Maven plugins registered in `project.yaml`)",
            since: Since::New,
            child: None,
        },
    ],
};

static EMPTY: Node = Node { entries: &[] };

static MODULE_ROOT: Node = Node {
    entries: N_Module.entries,
};
static PROJECT_ROOT: Node = Node {
    entries: N_Project.entries,
};

pub fn top_keys(file: SchemaFile) -> Vec<Entry> {
    let node = match file {
        SchemaFile::Module => &MODULE_ROOT,
        SchemaFile::Project => &PROJECT_ROOT,
    };
    node.entries
        .iter()
        .map(|d| Entry {
            name: d.name,
            kind: d.kind.clone(),
            doc: d.doc,
            since: d.since,
        })
        .collect()
}

fn resolve(mut node: &'static Node, path: &[&str]) -> Option<&'static Node> {
    for seg in path {
        let def = node.entries.iter().find(|d| d.name == *seg)?;
        node = def.child?;
    }
    Some(node)
}

pub fn entries_at(path: &[&str]) -> Vec<Entry> {
    match resolve(&MODULE_ROOT, path) {
        Some(node) => node
            .entries
            .iter()
            .map(|d| Entry {
                name: d.name,
                kind: d.kind.clone(),
                doc: d.doc,
                since: d.since,
            })
            .collect(),
        None => Vec::new(),
    }
}

pub fn find(path: &[&str], name: &str) -> Option<Entry> {
    entries_at(path).into_iter().find(|e| e.name == name)
}

// ---- Root-parameterized lookups (D4-6 nested unknown-key diagnostics) ----
//
// `entries_at`/`find` always resolve under the module root; project.yaml
// nests under a different root (project.plugins carries
// N_UnscopedModuleDependency children), so the diagnostics side needs the
// same dereferencing against the file's own root.

fn root_of(file: SchemaFile) -> &'static Node {
    match file {
        SchemaFile::Module => &MODULE_ROOT,
        SchemaFile::Project => &PROJECT_ROOT,
    }
}

/// Whether `path` dereferences to a schema node under `file`'s root.
pub fn resolves_in(file: SchemaFile, path: &[&str]) -> bool {
    resolve(root_of(file), path).is_some()
}

/// Whether `name` is a known key of the node at `path` under `file`'s root.
/// Unknown when the path itself fails to resolve.
pub fn known_in(file: SchemaFile, path: &[&str], name: &str) -> bool {
    resolve(root_of(file), path).is_some_and(|node| node.entries.iter().any(|d| d.name == name))
}

/// Whether the entry `name` at `path` has a child node (a branch worth
/// descending into while walking nested YAML mappings).
pub fn branch_in(file: SchemaFile, path: &[&str], name: &str) -> bool {
    resolve(root_of(file), path).is_some_and(|node| {
        node.entries
            .iter()
            .any(|d| d.name == name && d.child.is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEPS_KEY: &str = "dependencies";
    const SETTINGS_KEY: &str = "settings";

    #[test]
    fn find_product_type_has_doc() {
        let e = find(&["product"], "type").expect("product.type entry must exist");
        assert!(!e.doc.is_empty(), "product.type must carry a non-empty doc");
    }

    #[test]
    fn dependencies_entries_contain_version_str() {
        let entries = entries_at(&[DEPS_KEY]);
        assert!(
            entries
                .iter()
                .any(|e| e.name == "version" && matches!(e.kind, Kind::Str)),
            "dependency entries must contain a string-typed 'version'"
        );
    }

    #[test]
    fn top_keys_module_covers_0_14_1() {
        let keys = [
            "product",
            DEPS_KEY,
            SETTINGS_KEY,
            "repositories",
            "aliases",
            "apply",
            "layout",
        ];
        let top = top_keys(SchemaFile::Module);
        for k in keys {
            assert!(
                top.iter().any(|e| e.name == k),
                "module top keys must contain {:?}",
                k
            );
        }
    }

    #[test]
    fn entries_at_unknown_path_returns_empty() {
        assert!(entries_at(&["no_such_key"]).is_empty());
        assert!(entries_at(&["product", "nope", "deeper"]).is_empty());
        assert!(find(&["no_such_key"], "x").is_none());
    }

    #[test]
    fn new_keys_present() {
        let module_top = top_keys(SchemaFile::Module);
        assert!(
            module_top
                .iter()
                .any(|e| e.name == "mavenPlugins" && matches!(e.since, Since::New)),
            "module must expose at least one Since::New key (mavenPlugins)"
        );
        let project_top = top_keys(SchemaFile::Project);
        assert!(
            project_top
                .iter()
                .any(|e| e.name == "plugins" && matches!(e.since, Since::New)),
            "project must expose Since::New 'plugins' key"
        );
    }

    #[test]
    fn fix_round_kind_and_since_contract() {
        // Critical 1：布尔键不得落入 Str 默认分支
        let b = find(&[SETTINGS_KEY, "compose"], "enabled").expect("settings.compose.enabled");
        assert!(matches!(b.kind, Kind::Bool), "compose.enabled must be Bool");
        let s = find(&[SETTINGS_KEY, "kotlin"], "suppressWarnings")
            .expect("settings.kotlin.suppressWarnings");
        assert!(
            matches!(s.kind, Kind::Bool),
            "suppressWarnings must be Bool"
        );
        let a =
            find(&[SETTINGS_KEY, "kotlin"], "explicitApi").expect("settings.kotlin.explicitApi");
        assert!(matches!(a.kind, Kind::Enum(_)), "explicitApi must be Enum");
        // Critical 2：嵌套路径 New 判定必须可达
        let e = find(&[SETTINGS_KEY, "compose"], "experimental")
            .expect("settings.compose.experimental");
        assert!(
            matches!(e.since, Since::New),
            "compose.experimental must be Since::New"
        );
        let d = find(&[DEPS_KEY], "swiftPackage").expect("deps.swiftPackage");
        assert!(
            matches!(d.since, Since::New),
            "swiftPackage must be Since::New"
        );
    }
}
