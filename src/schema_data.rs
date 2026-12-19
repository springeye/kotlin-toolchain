//! GENERATED FILE — do not edit by hand.
//! Source: `_ref_kotlin-toolchain/sources/frontend-api/**/schema/*.kt`
//!         + `frontend/plugins/PluginDeclarationSchema.kt` (Apache-2.0)
//! Generator: `scripts/extract_schema_data.py` — rerun to regenerate (idempotent).
#![allow(non_upper_case_globals)] // 静态名 N_xxx 镜像 schema 类型标识，保留生成器原样命名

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
    pub hidden: bool,
    pub shorthand: bool,
    pub known_ints: &'static [&'static str],
    pub ptypes: &'static [&'static str],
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
    pub hidden: bool,
    pub shorthand: bool,
    pub known_ints: &'static [&'static str],
    pub ptypes: &'static [&'static str],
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
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "catalogKey",
            kind: Kind::Str,
            doc: "Dependency from [a library catalog]($dependenciesGuideUrl/#library-catalogs)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "path",
            kind: Kind::Str,
            doc: "Dependency [on another module]($dependenciesGuideUrl/#module-dependencies) in the codebase",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
        child: None,
    }],
};

static N_RemoteSwiftPMDependencySchema: Node = Node {
    entries: &[Def {
        name: "swiftPackage",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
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
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
        child: None,
    }],
};

static N_UnscopedModuleDependency: Node = Node {
    entries: &[Def {
        name: "path",
        kind: Kind::Str,
        doc: "",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "exported",
            kind: Kind::Bool,
            doc: "Whether a dependency should be [visible as a part of a published API]($dependenciesGuideUrl/#transitivity)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "scope",
            kind: Kind::Enum(&["compile-only", "runtime-only", "all"]),
            doc: "When the dependency should be used. Read more about the [dependency scopes]($dependenciesGuideUrl/#scopes)",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "catalogKey",
            kind: Kind::Str,
            doc: "Dependency from [a library catalog]($dependenciesGuideUrl/#library-catalogs)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "path",
            kind: Kind::Str,
            doc: "Dependency [on another module]($dependenciesGuideUrl/#module-dependencies) in the codebase",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "localSwiftPackage",
            kind: Kind::Str,
            doc: "",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "swiftPackage",
            kind: Kind::Str,
            doc: "",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "groupId",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "artifactId",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "classifier",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "packagingType",
            kind: Kind::Str,
            doc: "Maven coordinate part of the dependency notation.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_JdkSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The major version of the JDK to use for this module. A JDK of this version will be found or  provisioned depending on the selection mode setting.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "distributions",
            kind: Kind::List("Str"),
            doc: "The list of acceptable JDK distributions, or null if all distributions should be accepted (the  default).",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "selectionMode",
            kind: Kind::Enum(&["auto", "alwaysProvision", "javaHome"]),
            doc: "Defines whether to use JAVA_HOME or provision a JDK. By default, the Kotlin Toolchain will use JAVA_HOME if it's  set to a JDK that matches the criteria, or provision a matching JDK from the network otherwise.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "acknowledgedLicenses",
            kind: Kind::List("Enum"),
            doc: "Declares that the user understands and accepts the licenses for the given JDK distributions.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_JvmTestSettings: Node = Node {
    entries: &[
        Def {
            name: "junitPlatformVersion",
            kind: Kind::Str,
            doc: "The JUnit platform version to use to run the tests.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "systemProperties",
            kind: Kind::Object,
            doc: "Pass JVM system properties to set for the test process.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "extraEnvironment",
            kind: Kind::Object,
            doc: "Additional environment variables that should be passed to the test process, in addition to the inherited  system environment. Note: the values passed here take precedence over the inherited environment.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "freeJvmArgs",
            kind: Kind::List("Str"),
            doc: "Pass any JVM command line arguments to the test process.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_JvmSettings: Node = Node {
    entries: &[
        Def {
            name: "jdk",
            kind: Kind::Object,
            doc: "Defines requirements for the JDK to use. These requirements are used to provision a JDK or validate  whether JAVA_HOME points to a suitable one.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JdkSettings),
        },
        Def {
            name: "release",
            kind: Kind::Int,
            doc: "",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &["25", "21", "17", "11", "8"],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "mainClass",
            kind: Kind::Str,
            doc: "(Only for `jvm/app` [product type](https://www.jetbrains.com/help/amper/product-types)). The fully-qualified name of the class used to run the application",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["jvm/app"],
            child: None,
        },
        Def {
            name: "storeParameterNames",
            kind: Kind::Bool,
            doc: "Enables storing formal parameter names of constructors and methods in the generated class files.  These can later be accessed using reflection. Behind the scenes, this passes the '-parameters' option  to the Java compiler, and the '-java-parameters' option to the Kotlin compiler.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "test",
            kind: Kind::Object,
            doc: "JVM test-specific settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JvmTestSettings),
        },
        Def {
            name: "runtimeClasspathMode",
            kind: Kind::Enum(&["classes", "jars"]),
            doc: "Specifies how runtime classpath is constructed for the application.  The default is `jars`, which means all the dependencies including local dependencies on Kotlin modules will  be built as jars. The `classes` mode will use classes for local modules as part of the runtime classpath.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N___deps__),
        },
        Def {
            name: "processorOptions",
            kind: Kind::Object,
            doc: "Options to pass to annotation processors",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JavaAnnotationProcessingSettings),
        },
        Def {
            name: "freeCompilerArgs",
            kind: Kind::List("Str"),
            doc: "Pass any compiler option directly to the Java compiler",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "compileIncrementally",
            kind: Kind::Bool,
            doc: "Enables incremental compilation for Java sources",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_KspSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of KSP to use",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "processors",
            kind: Kind::List("Str"),
            doc: "The list of KSP processors to use. Each item can be a path to a local module, a catalog reference, or maven coordinates.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N___deps__),
        },
        Def {
            name: "processorOptions",
            kind: Kind::Object,
            doc: "Some options to pass to KSP processors. Refer to each processor documentation for details.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_SerializationSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the kotlinx.serialization compiler plugin, which generates code based on  @Serializable annotations. This also automatically adds the kotlinx-serialization-core library to  provide the annotations and facilities for serialization, but no specific serialization format.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "format",
            kind: Kind::Enum(&[
                "json",
                "json-io",
                "json-okio",
                "hocon",
                "protobuf",
                "cbor",
                "properties",
                "none",
            ]),
            doc: "The [kotlinx.serialization format](https://github.com/Kotlin/kotlinx.serialization/blob/master/formats/README.md)  to use, such as `json`. When set, the corresponding `kotlinx-serialization-<format>` library is  automatically added to dependencies. When null, no format dependency is automatically added.  Prefer using the built-in catalog dependencies for this, as it gives control over the 'scope' and  'exported' properties.",
            since: Since::Stable,
            hidden: true,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of the kotlinx.serialization core and format libraries to use.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "annotations",
            kind: Kind::List("Str"),
            doc: "List of annotations that trigger no-arg constructor generation. Classes annotated with these annotations will have a no-arg constructor generated.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "invokeInitializers",
            kind: Kind::Bool,
            doc: "Whether to call initializers in the synthesized constructor. By default, initializers are not called.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "presets",
            kind: Kind::List("Enum"),
            doc: "Predefined sets of annotations. Currently only 'jpa' preset is supported, which automatically includes JPA entity annotations.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_AllOpenSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the [Kotlin all-open](https://kotlinlang.org/docs/all-open-plugin.html) compiler plugin",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "annotations",
            kind: Kind::List("Str"),
            doc: "List of annotations that the plugin should trigger on.  Classes/methods annotated with these annotations will be automatically made open.  See also `presets` to automatically configure the right set of annotations for some known frameworks.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "presets",
            kind: Kind::List("Enum"),
            doc: "Predefined sets of annotations for common frameworks.  Each preset automatically includes annotations specific to that framework.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_DataFrameSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables the [Kotlin Dataframe](https://kotlin.github.io/dataframe/home.html) compiler plugin",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of the Kotlin DataFrame library to use.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_JsPlainObjectsSettings: Node = Node {
    entries: &[Def {
        name: "enabled",
        kind: Kind::Bool,
        doc: "Enables the [Kotlin JS plain objects](https://kotlinlang.org/docs/js-plain-objects.html) compiler plugin.",
        since: Since::Stable,
        hidden: false,
        shorthand: true,
        known_ints: &[],
        ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "functions",
            kind: Kind::Str,
            doc: "A list of fully-qualified function names that the Power-assert plugin should transform.  If not specified, only kotlin.assert() calls will be transformed by default.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Applies the kotlinx.rpc BOM to enforce dependency version alignment",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of kotlinx.rpc to use",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "annotationTypeSafetyEnabled",
            kind: Kind::Bool,
            doc: "Controls `@Rpc` [annotation type-safety](https://github.com/Kotlin/kotlinx-rpc/pull/240)  compile-time checkers.\n CAUTION: Disabling is considered unsafe. This option is only needed to prevent cases where type-safety  analysis fails and valid code can't be compiled.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_ThirdPartyCompilerPlugin: Node = Node {
    entries: &[
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "The ID of this compiler plugin, used to pass options.  It is defined by the `pluginId` property in the `CommandLineProcessor` implementation of the plugin.  If the plugin is also implemented as a Gradle plugin, its ID can also be found in  `getCompilerPluginId()` in the corresponding `KotlinCompilerPluginSupportPlugin` subclass.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "dependency",
            kind: Kind::Str,
            doc: "The compiler plugin dependency, in the form of `groupId:artifactId:version` Maven coordinates, or  a catalog reference.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "options",
            kind: Kind::Object,
            doc: "The options to pass to this compiler plugin, as a key-value map.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_KotlinSettings: Node = Node {
    entries: &[
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of the Kotlin compiler and standard library to use",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "languageVersion",
            kind: Kind::Enum(&["2.5", "2.4", "2.3", "2.2", "2.1", "2.0"]),
            doc: "Source compatibility with the specified version of Kotlin",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "apiVersion",
            kind: Kind::Enum(&["2.5", "2.4", "2.3", "2.2", "2.1", "2.0"]),
            doc: "Allow using declarations only from the specified version of Kotlin bundled libraries",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "compileIncrementally",
            kind: Kind::Str,
            doc: "Whether Kotlin code should be compiled incrementally (only recompile what's necessary depending  on the changes). For [native targets](https://kotlinlang.org/docs/native-target-support.html), this  enables the Kotlin/Native compiler caches, which also make linking significantly faster by reusing  the compiled native code of external dependencies across builds. Note that it currently only affects  the linking of native binaries (compilation to klibs is always done as a whole), and only debug  (non-optimized) binaries for targets whose compiler supports caching. ",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "allWarningsAsErrors",
            kind: Kind::Bool,
            doc: "Turn any warnings into a compilation error",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "freeCompilerArgs",
            kind: Kind::List("Str"),
            doc: "Pass any [compiler option](https://kotlinlang.org/docs/compiler-reference.html#compiler-options) directly",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "suppressWarnings",
            kind: Kind::Bool,
            doc: "Suppress the compiler from displaying warnings during compilation",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "explicitApi",
            kind: Kind::Enum(&["strict", "warning", "disable"]),
            doc: "Configures the [explicit API mode](https://kotlinlang.org/docs/whatsnew14.html#explicit-api-mode-for-library-authors),  which requires explicit visibility modifiers and explicit return types in the public API.  This setting is ignored for test sources, because other modules cannot depend on them.  Possible values: `strict` to report violations as errors, `warning` to report only warnings, `disable` to disable the checks entirely.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "verbose",
            kind: Kind::Bool,
            doc: "Enables verbose logging output which includes details of the compilation process",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "linkerOptions",
            kind: Kind::List("Str"),
            doc: "(Only for [native targets](https://kotlinlang.org/docs/native-target-support.html))  Additional arguments to pass to the linker during binary building.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "debug",
            kind: Kind::Bool,
            doc: "(Only for [native targets](https://kotlinlang.org/docs/native-target-support.html))  Enables emitting debug information. Enabled in debug variants by default.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "optimization",
            kind: Kind::Bool,
            doc: "(Only for [native targets](https://kotlinlang.org/docs/native-target-support.html))  Enables compilation optimizations and produce a binary with better runtime performance.  Enabled in release variants by default.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "progressiveMode",
            kind: Kind::Bool,
            doc: "Enables the [progressive mode for the compiler](https://kotlinlang.org/docs/compiler-reference.html#progressive)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "languageFeatures",
            kind: Kind::List("Str"),
            doc: "",
            since: Since::Stable,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "optIns",
            kind: Kind::List("Str"),
            doc: "Usages of API that [requires opt-in](https://kotlinlang.org/docs/opt-in-requirements.html) with a requirement annotation with the given fully qualified name",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "ksp",
            kind: Kind::Object,
            doc: "[KSP (Kotlin Symbol Processing)](https://github.com/google/ksp) settings.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_KspSettings),
        },
        Def {
            name: "serialization",
            kind: Kind::Object,
            doc: "Configure [Kotlin serialization](https://github.com/Kotlin/kotlinx.serialization)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_SerializationSettings),
        },
        Def {
            name: "noArg",
            kind: Kind::Object,
            doc: "Configure the [Kotlin no-arg compiler plugin](https://kotlinlang.org/docs/no-arg-plugin.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_NoArgSettings),
        },
        Def {
            name: "allOpen",
            kind: Kind::Object,
            doc: "Configure the [Kotlin all-open compiler plugin](https://kotlinlang.org/docs/all-open-plugin.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_AllOpenSettings),
        },
        Def {
            name: "dataframe",
            kind: Kind::Object,
            doc: "Configure the [Kotlin Dataframe](https://kotlin.github.io/dataframe/home.html) compiler plugin",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_DataFrameSettings),
        },
        Def {
            name: "jsPlainObjects",
            kind: Kind::Object,
            doc: "Configure the [Kotlin JS plain objects compiler plugin](https://kotlinlang.org/docs/js-plain-objects.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JsPlainObjectsSettings),
        },
        Def {
            name: "powerAssert",
            kind: Kind::Object,
            doc: "Configure the [Kotlin power-assert compiler plugin](https://kotlinlang.org/docs/power-assert.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_PowerAssertSettings),
        },
        Def {
            name: "rpc",
            kind: Kind::Object,
            doc: "Configure the [kotlinx.rpc compiler plugin](https://kotlin.github.io/kotlinx-rpc/)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_KotlinxRpcSettings),
        },
        Def {
            name: "compilerPlugins",
            kind: Kind::List("Object"),
            doc: "Configure third party plugins for the Kotlin compiler. Note: IDE support might be limited.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ThirdPartyCompilerPlugin),
        },
    ],
};

static N_AndroidCompileSdkVersion: Node = Node {
    entries: &[
        Def {
            name: "apiLevel",
            kind: Kind::Str,
            doc: "The Android API level to compile the project against.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[
                "37", "36", "35", "34", "33", "32", "31", "30", "29", "28", "27", "26", "25", "24",
                "23", "22", "21",
            ],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "minorApiLevel",
            kind: Kind::Str,
            doc: "Minor API level of the Android API.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "sdkExtension",
            kind: Kind::Int,
            doc: "The Android SDK extension level to compile the project against.  [Read more](https://developer.android.com/guide/sdk-extensions)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "propertiesFile",
            kind: Kind::Str,
            doc: "Properties file where the keystore data is stored.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_AndroidJavaResourcesPackagingSettings: Node = Node {
    entries: &[
        Def {
            name: "excludes",
            kind: Kind::List("Str"),
            doc: "The set of excluded patterns.  Java resources matching any of these patterns do not get packaged in the APK.<br> Example: '**/*.md', 'META-INF/LICENSE.txt', etc.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "merges",
            kind: Kind::List("Str"),
            doc: "The set of patterns for which matching java resources are merged.  For each java resource APK entry path matching one of these patterns,  all java resources with that path are concatenated and packaged as a single entry in the APK.<br> Example: '**/*.properties', 'META-INF/NOTICE.md', etc.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "pickFirsts",
            kind: Kind::List("Str"),
            doc: "The set of patterns for which the first occurrence is packaged in the APK.  For each java resource APK entry path matching one of these patterns,  only the first java resource found with that path gets packaged in the APK.<br> Example: '**/*.version', 'META-INF/*.kotlin_module', etc.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_ParcelizeSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables [Parcelize](https://developer.android.com/kotlin/parcelize). When enabled, an  implementation of the `Parcelable` interface is automatically generated for classes annotated with  `@Parcelize`.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "additionalAnnotations",
            kind: Kind::List("Str"),
            doc: "The full-qualified name of additional annotations that should be considered as `@Parcelize`.  This is useful if you need to annotate classes in common code shared between different platforms, where  the real `@Parcelize` annotation is not available. In that case, create your own common annotation and  add its fully-qualified name here so that Parcelize recognizes it.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_DesugaringSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enables core library desugaring. When enabled, Java 8+ APIs, such as `java.time`,  can be used on Android versions that don't support them natively.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "library",
            kind: Kind::Str,
            doc: "The [desugar_jdk_libs](https://github.com/google/desugar_jdk_libs) library that provides  implementations of the desugared APIs, in the `groupId:artifactId[:version]` Maven coordinates,  or a catalog reference. The set of the desugared APIs is selected by the artifact:  `desugar_jdk_libs`, `desugar_jdk_libs_minimal`, or `desugar_jdk_libs_nio`.  An omitted version or library defaults to `com.android.tools:desugar_jdk_libs`  with the default version of the toolchain.  [Read more](https://d.android.com/r/tools/api-desugaring-flavors)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_AndroidSettings: Node = Node {
    entries: &[
        Def {
            name: "minSdk",
            kind: Kind::Str,
            doc: "Minimum API level needed to run the application.  [Read more](https://developer.android.com/guide/topics/manifest/uses-sdk-element.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[
                "37", "36", "35", "34", "33", "32", "31", "30", "29", "28", "27", "26", "25", "24",
                "23", "22", "21",
            ],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "maxSdk",
            kind: Kind::Str,
            doc: "Maximum API level on which the application can run.  [Read more](https://developer.android.com/guide/topics/manifest/uses-sdk-element.html)",
            since: Since::Stable,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "targetSdk",
            kind: Kind::Str,
            doc: "The target API level for the application.  [Read more](https://developer.android.com/guide/topics/manifest/uses-sdk-element.html)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[
                "37", "36", "35", "34", "33", "32", "31", "30", "29", "28", "27", "26", "25", "24",
                "23", "22", "21",
            ],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "compileSdk",
            kind: Kind::Object,
            doc: "The API level to compile the code. The code can use only the Android APIs up to that API level.  [Read more](https://developer.android.com/reference/tools/gradle-api/com/android/build/api/dsl/CommonExtension#compileSdk())",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_AndroidCompileSdkVersion),
        },
        Def {
            name: "applicationId",
            kind: Kind::Str,
            doc: "The ID for the application on a device and in the Google Play Store.  It must not change across publications of the same application, choose wisely.  If you need to change the package name for the generated `R` and `BuildConfig`  classes, leave the `applicationId` untouched, and set the `namespace` explicitly.  [Read more](https://developer.android.com/build/configure-app-module#set-application-id)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: None,
        },
        Def {
            name: "namespace",
            kind: Kind::Str,
            doc: "A Kotlin or Java package name for the generated `R` and `BuildConfig` classes.  For applications, defaults to the `applicationId`.  [Read more](https://developer.android.com/build/configure-app-module#set-namespace)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "signing",
            kind: Kind::Object,
            doc: "Application signing settings.  [Read more](https://developer.android.com/studio/publish/app-signing)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: Some(&N_AndroidSigningSettings),
        },
        Def {
            name: "versionCode",
            kind: Kind::Int,
            doc: "Version code.  [Read more](https://developer.android.com/studio/publish/versioning#versioningsettings)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: None,
        },
        Def {
            name: "versionName",
            kind: Kind::Str,
            doc: "Version name.  [Read more](https://developer.android.com/studio/publish/versioning#versioningsettings)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: None,
        },
        Def {
            name: "resourcePackaging",
            kind: Kind::Object,
            doc: "Packaging options for java resource files.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: Some(&N_AndroidJavaResourcesPackagingSettings),
        },
        Def {
            name: "abiFilters",
            kind: Kind::Enum(&["arm64-v8a", "armeabi-v7a", "x86_64", "x86", "riscv64"]),
            doc: "The set of Android ABIs to package native libraries for.  Only the ABI directories listed here are packaged in the APK or bundle.<br> When empty (the default), every ABI found in the native libraries of this module and its dependencies  is packaged.<br> Example: 'arm64-v8a', 'x86_64', etc.  [Read more](https://developer.android.com/ndk/guides/abis)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["android/app"],
            child: None,
        },
        Def {
            name: "parcelize",
            kind: Kind::Object,
            doc: "Configure [Kotlin Parcelize](https://developer.android.com/kotlin/parcelize) to automatically  implement the `Parcelable` interface for classes annotated with `@Parcelize`.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ParcelizeSettings),
        },
        Def {
            name: "desugaring",
            kind: Kind::Object,
            doc: "Configure [core library desugaring](https://developer.android.com/studio/write/java8-support)  to use Java 8+ APIs, such as `java.time`, on older Android versions.  For libraries, enabling it declares the desugaring requirement for the applications that consume them.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_DesugaringSettings),
        },
        Def {
            name: "buildToolsVersion",
            kind: Kind::Str,
            doc: "Version of [SDK Build Tools](https://developer.android.com/tools/releases/build-tools) to use.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_ComposeResourcesSettings: Node = Node {
    entries: &[
        Def {
            name: "packageName",
            kind: Kind::Str,
            doc: "A unique identifier for the resources in the current module.<br> Used as package for the generated Res class and for isolating resources in the final artifact.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "nameOfResClass",
            kind: Kind::Str,
            doc: "The name of the Kotlin object on which all the resource accessors are generated. `Res` by default.  Can be customized to avoid name clashes when using resources from multiple modules.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "exposedAccessors",
            kind: Kind::Bool,
            doc: "Whether the generated resources accessors should be exposed to other modules (public) or  internal.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_ComposeExperimentalHotReloadSettings: Node = Node {
    entries: &[Def {
        name: "version",
        kind: Kind::Str,
        doc: "The version of the Compose Hot Reload toolchain to use.",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
        child: None,
    }],
};

static N_ComposeExperimentalSettings: Node = Node {
    entries: &[Def {
        name: "hotReload",
        kind: Kind::Object,
        doc: "Experimental Compose hot-reload settings",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The Compose plugin version",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "resources",
            kind: Kind::Object,
            doc: "Compose Resources settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ComposeResourcesSettings),
        },
        Def {
            name: "experimental",
            kind: Kind::Object,
            doc: "Experimental Compose settings",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ComposeExperimentalSettings),
        },
    ],
};

static N_LicenseInfo: Node = Node {
    entries: &[
        Def {
            name: "name",
            kind: Kind::Enum(&[
                "The Apache License, Version 2.0",
                "MIT License",
                "BSD 2-Clause License",
                "BSD 3-Clause License",
                "GNU General Public License, version 3.0",
                "GNU Lesser General Public License, version 3.0",
                "Mozilla Public License 2.0",
                "Eclipse Public License 2.0",
                "The Unlicense",
            ]),
            doc: "The full name of this license. There is no strict constraint for it, but people generally  follow a convention in Maven POMs.  See https://spdx.org/licenses/ for an almost exhaustive list of licenses.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Enum(&[
                "https://www.apache.org/licenses/LICENSE-2.0.txt",
                "https://opensource.org/licenses/MIT",
                "https://opensource.org/licenses/BSD-2-Clause",
                "https://opensource.org/licenses/BSD-3-Clause",
                "https://www.gnu.org/licenses/gpl-3.0.html",
                "https://www.gnu.org/licenses/lgpl-3.0.html",
                "https://www.mozilla.org/en-US/MPL/2.0/",
                "https://www.eclipse.org/legal/epl-2.0/",
                "https://unlicense.org/",
            ]),
            doc: "The URL to the license's official text.  See https://spdx.org/licenses/ for an almost exhaustive list of licenses.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_ScmInfo: Node = Node {
    entries: &[
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "The URL to the repository hosting the source code of this module.  Required for Maven Central publication.\n\n Example: `https://github.com/spring-projects/spring-boot.git`",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "connection",
            kind: Kind::Str,
            doc: "A URL with `scm:` scheme that Maven uses to connect to the version control system with _read_ access.  See https://maven.apache.org/pom.html#scm for more details.\n\n Example: `scm:git:https://github.com/spring-projects/spring-boot.git`.\n\n By default, the `connection` URL is derived from the `url` by prefixing it with `scm:git:`.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "developerConnection",
            kind: Kind::Str,
            doc: "A URL with `scm:` scheme that Maven uses to connect to the version control system with _write_ access.  See https://maven.apache.org/pom.html#scm for more details.\n\n Example: `scm:git:https://github.com/spring-projects/spring-boot.git`.\n\n By default, the `developerConnection` URL is derived from the `url` by prefixing it with `scm:git:`.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "The full name of this developer. Required for Maven Central publication.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "The URL to this developer's website.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "email",
            kind: Kind::Str,
            doc: "The email address of this developer.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "organization",
            kind: Kind::Str,
            doc: "The organization to which this developer belongs.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "organizationUrl",
            kind: Kind::Str,
            doc: "The URL to the website of this developer's organization.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_PomSettings: Node = Node {
    entries: &[
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "A user-readable name for this module. Defaults to the Kotlin module name.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "description",
            kind: Kind::Str,
            doc: "A description for this module. Defaults to the Kotlin module description.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "The URL to the module's homepage in the POM metadata. Required for Maven Central publication.\n\n Note: this is usually the same for the whole project, thus configured in a common template.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "licenses",
            kind: Kind::List("Object"),
            doc: "The licenses that apply to this module. Required for Maven Central publication.\n\n Note: this is usually the same for the whole project, thus configured in a common template.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_LicenseInfo),
        },
        Def {
            name: "scm",
            kind: Kind::Object,
            doc: "The source control management information for this module. Required for Maven Central publication.\n\n Note: this is usually the same for the whole project, thus configured in a common template.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ScmInfo),
        },
        Def {
            name: "developers",
            kind: Kind::List("Object"),
            doc: "The developers working on this module. Required for Maven Central publication.\n\n Note: this is usually the same for the whole project, thus configured in a common template.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "publishingMode",
            kind: Kind::Enum(&["manual", "auto"]),
            doc: "Configures whether the publication should be fully automated, or pause for manual verification.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "notifyKlibsIo",
            kind: Kind::Bool,
            doc: "If set to true, notification is sent to klibs.io automatically after successfully publishing artifacts.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "group",
            kind: Kind::Str,
            doc: "Group ID of the published Maven artifact",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "Version of the published Maven artifact",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "artifactId",
            kind: Kind::Str,
            doc: "Base artifact ID of the published Maven artifacts (for multiplatform libraries, a suffix may be  appended to distinguish artifacts from different platforms)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "name",
            kind: Kind::Str,
            doc: "Obsolete, use 'artifactId' instead.",
            since: Since::Stable,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "pom",
            kind: Kind::Object,
            doc: "Custom metadata to configure in the published `pom.xml` file.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_PomSettings),
        },
        Def {
            name: "signArtifacts",
            kind: Kind::Bool,
            doc: "If set to true, artifacts published to Maven repositories (except Maven Local) are signed with a private  PGP signing key,  and these signatures are published as extra artifacts. \n\n The private PGP signing key must be specified via the `KOTLIN_TOOLCHAIN_SIGNING_KEY` environment variable in the  ASCII-armored format.\n If the key is encrypted, its passphrase must be specified via the `KOTLIN_TOOLCHAIN_SIGNING_KEY_PASSPHRASE`  environment variable.\n If the key contains multiple signing subkeys, the one to sign with must be specified via the  `KOTLIN_TOOLCHAIN_SIGNING_KEY_ID` environment variable.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "publishSources",
            kind: Kind::Bool,
            doc: "If set to true, JARs with sources for each platform are published as extra artifacts.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "checksums",
            kind: Kind::Str,
            doc: "The list of checksums to publish for each artifact. By default, only the checksums required by  Maven Central (md5 and sha1) are published to reduce the number of files.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "mavenCentral",
            kind: Kind::Object,
            doc: "Configures publication to Maven Central (via the Publish portal).",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_MavenCentralSettings),
        },
    ],
};

static N_NativeSettings: Node = Node {
    entries: &[Def {
        name: "entryPoint",
        kind: Kind::Str,
        doc: "The fully-qualified name of the application's entry point function",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
        child: None,
    }],
};

static N_KtorSettings: Node = Node {
    entries: &[
        Def {
            name: "enabled",
            kind: Kind::Bool,
            doc: "Enable the Ktor server framework. This is just a convenience to generate library catalog entries for Ktor libraries.",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The Ktor version used for the BOM and in the generated library catalog entries",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Whether to apply the Ktor BOM or not",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The Spring Boot version, which is used for the BOM and in the generated library catalog entries",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "applyBom",
            kind: Kind::Bool,
            doc: "Whether to apply the spring-boot-dependencies BOM or not",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "version",
            kind: Kind::Str,
            doc: "The version of Lombok to use for the runtime library and the annotation processor",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_InternalSettings: Node = Node {
    entries: &[Def {
        name: "excludeDependencies",
        kind: Kind::List("Str"),
        doc: "",
        since: Since::Stable,
        hidden: false,
        shorthand: false,
        known_ints: &[],
        ptypes: &[],
        child: None,
    }],
};

static N_Settings: Node = Node {
    entries: &[
        Def {
            name: "jvm",
            kind: Kind::Object,
            doc: "Settings that apply to all JVM-related sources (both Java and Kotlin)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JvmSettings),
        },
        Def {
            name: "java",
            kind: Kind::Object,
            doc: "Settings to configure the compilation of Java sources",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_JavaSettings),
        },
        Def {
            name: "kotlin",
            kind: Kind::Object,
            doc: "Settings to configure the compilation of Kotlin sources",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_KotlinSettings),
        },
        Def {
            name: "android",
            kind: Kind::Object,
            doc: "Android toolchain and platform settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_AndroidSettings),
        },
        Def {
            name: "compose",
            kind: Kind::Object,
            doc: "[Compose Multiplatform](https://www.jetbrains.com/lp/compose-multiplatform/) framework.  Read more about [Compose configuration](https://www.jetbrains.com/help/amper/builtin-tech/compose-multiplatform/)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ComposeSettings),
        },
        Def {
            name: "junit",
            kind: Kind::Enum(&["junit-4", "junit-5", "none"]),
            doc: "JUnit test runner on the JVM and Android platforms.  Read more about [testing support](https://www.jetbrains.com/help/amper/testing/)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "publishing",
            kind: Kind::Object,
            doc: "Publishing settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_PublishingSettings),
        },
        Def {
            name: "native",
            kind: Kind::Object,
            doc: "Native applications settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["macos/app", "linux/app", "windows/app"],
            child: Some(&N_NativeSettings),
        },
        Def {
            name: "ktor",
            kind: Kind::Object,
            doc: "Ktor server settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_KtorSettings),
        },
        Def {
            name: "springBoot",
            kind: Kind::Object,
            doc: "Spring Boot settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_SpringBootSettings),
        },
        Def {
            name: "lombok",
            kind: Kind::Object,
            doc: "Lombok settings",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_LombokSettings),
        },
        Def {
            name: "internal",
            kind: Kind::Object,
            doc: "",
            since: Since::Stable,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_InternalSettings),
        },
    ],
};

static N_Repository: Node = Node {
    entries: &[
        Def {
            name: "url",
            kind: Kind::Str,
            doc: "The url of the repository",
            since: Since::Stable,
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "The ID of the repository, used to reference it. Defaults to the repository url",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "credentials",
            kind: Kind::Str,
            doc: "Credentials to connect to this repository",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "publish",
            kind: Kind::Bool,
            doc: "Whether this repository can be used to publish artifacts",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "resolve",
            kind: Kind::Bool,
            doc: "Whether this repository can be used to resolve artifacts",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "file",
            kind: Kind::Str,
            doc: "A relative path to a file with the credentials. Currently, only `*.property` files are supported",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "usernameKey",
            kind: Kind::Str,
            doc: "A key in the file that holds the username",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "passwordKey",
            kind: Kind::Str,
            doc: "A key in the file that holds the password",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: true,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "platforms",
            kind: Kind::List("Str"),
            doc: "What platforms to generate the product for",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
    ],
};

static N_PluginDeclarationSchema: Node = Node {
    entries: &[
        Def {
            name: "id",
            kind: Kind::Str,
            doc: "Plugin id that is going to be used to refer to the plugin in the configuration files.  Module name is used by default.",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "description",
            kind: Kind::Str,
            doc: "Plugin description.  Can be used by tooling to provide documentation on plugin references in configuration files.  DEPRECATED: superseded by the description of the module (at the top level of module.yaml).  This `pluginInfo.description` field will be removed in a future version.",
            since: Since::New,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "settingsClass",
            kind: Kind::Str,
            doc: "Fully qualified name of the @Configurable-annotated interface to be used as plugin configuration.  This interface can't come from a dependency, it must be declared in the source directory.",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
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
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N___deps__),
        },
        Def {
            name: "settings",
            kind: Kind::Object,
            doc: "Configures the toolchains used in the build process. [Read more](https://www.jetbrains.com/help/amper/basics/#settings)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_Settings),
        },
        Def {
            name: "apply",
            kind: Kind::List("Str"),
            doc: "Lists the templates applied to the module. [Read more](https://www.jetbrains.com/help/amper/templates/)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "repositories",
            kind: Kind::List("Object"),
            doc: "The list of repositories used to look up and download external dependencies. [Read more](https://www.jetbrains.com/help/amper/dependencies/#managing-maven-repositories)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_Repository),
        },
        Def {
            name: "plugins",
            kind: Kind::Str,
            doc: "Plugins registered in `project.yaml` can be enabled and configured here",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "mavenPlugins",
            kind: Kind::Str,
            doc: "Maven plugin mojos (from Maven plugins registered in `project.yaml`) can be enabled and configured here",
            since: Since::New,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "tasks",
            kind: Kind::Object,
            doc: "Tasks settings. Experimental and will be replaced",
            since: Since::Stable,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "layout",
            kind: Kind::Enum(&["default", "maven-like", "amper"]),
            doc: "File layout of the module. [Read more](https://www.jetbrains.com/help/amper/advanced/maven-like-layout)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "product",
            kind: Kind::Object,
            doc: "Defines what should be produced out of the module. Read more about the [product types](https://www.jetbrains.com/help/amper/product-types/)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_ModuleProduct),
        },
        Def {
            name: "description",
            kind: Kind::Str,
            doc: "An optional description of the module. This description supports Markdown formatting and can span  multiple lines.\n\n When writing multiline descriptions, the first line should act as a short summary that can stand on its  own, like commit messages. Only the first line is displayed by default in `./kotlin show modules`.\n\n This description is used by the CLI and by IDEs to show information about the module.  For libraries, it is also used as a description in published metadata by default.",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "aliases",
            kind: Kind::Object,
            doc: "Defines names for custom groups of platforms. This is useful to share code between platforms if the  group doesn't already exist in the default hierarchy. [Read more](https://www.jetbrains.com/help/amper/multiplatform/#aliases)",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "pluginInfo",
            kind: Kind::Object,
            doc: "Current plugin manifest information",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &["jvm/amper-plugin"],
            child: Some(&N_PluginDeclarationSchema),
        },
    ],
};

static N_MavenPlugin: Node = Node { entries: &[] };

static N_Project: Node = Node {
    entries: &[
        Def {
            name: "modules",
            kind: Kind::List("Str"),
            doc: "The relative paths or glob patterns defining the modules to include in this Kotlin project.\n\n The module at the root of the project is always included by default and doesn't need to be listed.\n\n Relative paths should be paths to the root directory of a module, directly containing the module file.\n   For example, `./libs/util` will include the module defined by `./libs/util/module.yaml`.\n\n Glob patterns can be used to match multiple module directories in one expression.  Only directories that actually contain a module file will be taken into account.\n   For example, `./libs/*` will include the modules defined by `./libs/foo/module.yaml` and  `./libs/bar/module.yaml` (if these module files exist).",
            since: Since::Stable,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: None,
        },
        Def {
            name: "plugins",
            kind: Kind::List("Object"),
            doc: "The list of plugin dependencies to make *available* in the project modules.  Each plugin from this list can then be enabled and configured on the per-module basis using the  `plugins: { <plugin-id>: { enabled: true } }` configuration in the corresponding `module.yaml`s.  Currently, only dependencies on local plugin modules are supported here.",
            since: Since::New,
            hidden: false,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_UnscopedModuleDependency),
        },
        Def {
            name: "mavenPlugins",
            kind: Kind::List("Object"),
            doc: "",
            since: Since::New,
            hidden: true,
            shorthand: false,
            known_ints: &[],
            ptypes: &[],
            child: Some(&N_MavenPlugin),
        },
    ],
};

static EMPTY: Node = Node { entries: &[] };

static MODULE_ROOT: Node = Node {
    entries: &N_Module.entries,
};
static PROJECT_ROOT: Node = Node {
    entries: &N_Project.entries,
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
            hidden: d.hidden,
            shorthand: d.shorthand,
            known_ints: d.known_ints,
            ptypes: d.ptypes,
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
                hidden: d.hidden,
                shorthand: d.shorthand,
                known_ints: d.known_ints,
                ptypes: d.ptypes,
            })
            .collect(),
        None => Vec::new(),
    }
}

pub fn find(path: &[&str], name: &str) -> Option<Entry> {
    entries_at(path).into_iter().find(|e| e.name == name)
}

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
    fn top_keys_module_covers_baseline() {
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

    #[test]
    fn hidden_keys_contract() {
        // @HiddenFromCompletion（官方注解）与 HIDDEN_OVERRIDES（D3-2）：
        // 合法键照常入表（诊断不报 unknown-key），hidden=true 供补全侧排除。
        let pm = top_keys(SchemaFile::Project)
            .into_iter()
            .find(|e| e.name == "mavenPlugins")
            .expect("project mavenPlugins");
        assert!(pm.hidden, "project mavenPlugins must be hidden");
        assert!(
            matches!(pm.since, Since::New),
            "project mavenPlugins must be Since::New"
        );
        let mm = top_keys(SchemaFile::Module)
            .into_iter()
            .find(|e| e.name == "mavenPlugins")
            .expect("module mavenPlugins");
        assert!(
            mm.hidden,
            "module mavenPlugins hidden via HIDDEN_OVERRIDES (D3-2)"
        );
        let internal = find(&[SETTINGS_KEY], "internal").expect("settings.internal");
        assert!(internal.hidden, "settings.internal must be hidden");
        // 0.15.0：settings.ktor.openApi.* 整节移除（KTC-6024 起的默认版本
        // 大版本升级批次），hidden 契约锚点换为新增的 module.tasks（hidden
        // 注记 "Tasks settings. Experimental and will be replaced"）。
        let tasks = top_keys(SchemaFile::Module)
            .into_iter()
            .find(|e| e.name == "tasks")
            .expect("module tasks (0.15.0)");
        assert!(tasks.hidden, "module tasks must be hidden (0.15.0)");
        assert!(!tasks.doc.is_empty(), "hidden keys keep their SchemaDoc");
        // @DeprecatedSchema（isError=true）prop：键仍合法入表，补全排除
        let lf = find(&[SETTINGS_KEY, "kotlin"], "languageFeatures")
            .expect("settings.kotlin.languageFeatures");
        assert!(
            lf.hidden,
            "deprecated languageFeatures must be hidden, not dropped"
        );
    }

    #[test]
    fn plugininfo_subtree_enriched() {
        // module.yaml 的 pluginInfo 子树（PluginDeclarationSchema，2026-12-17 回填）：
        // 类级 @SchemaDoc 回填 + 三子键 + description 因 @DeprecatedSchema 隐藏。
        const PLUGININFO_KEY: &str = "pluginInfo";
        const SETTINGS_CLASS_KEY: &str = "settingsClass";
        let top = top_keys(SchemaFile::Module);
        let pi = top
            .iter()
            .find(|e| e.name == PLUGININFO_KEY)
            .expect("pluginInfo top key");
        assert!(
            !pi.doc.is_empty(),
            "pluginInfo must carry the class-level SchemaDoc"
        );
        // @ProductTypeSpecific(JVM_AMPER_PLUGIN) → 仅 jvm/amper-plugin 模块建议（2026-12-17 门控）。
        assert_eq!(
            pi.ptypes,
            ["jvm/amper-plugin"],
            "pluginInfo must carry its product-type gate"
        );
        let id = find(&[PLUGININFO_KEY], "id").expect("pluginInfo.id");
        assert!(matches!(id.kind, Kind::Str) && matches!(id.since, Since::New));
        assert!(
            !id.doc.is_empty(),
            "pluginInfo.id must carry its prop SchemaDoc"
        );
        let desc = find(&[PLUGININFO_KEY], "description").expect("pluginInfo.description");
        assert!(
            desc.hidden,
            "pluginInfo.description must be hidden (DeprecatedSchema)"
        );
        assert!(matches!(desc.since, Since::New));
        let sc = find(&[PLUGININFO_KEY], SETTINGS_CLASS_KEY).expect("pluginInfo.settingsClass");
        assert!(matches!(sc.kind, Kind::Str) && !sc.hidden);
    }

    #[test]
    fn product_type_specific_contract() {
        // @ProductTypeSpecific 建模契约（productType.kt 枚举映射，2026-12-17）：
        // vararg OR 列表 → ptypes 字符串值；无注解键 ptypes 为空。
        let main_class = find(&[SETTINGS_KEY, "jvm"], "mainClass").expect("settings.jvm.mainClass");
        assert_eq!(
            main_class.ptypes,
            ["jvm/app"],
            "mainClass must be gated to jvm/app"
        );
        let native = find(&[SETTINGS_KEY], "native").expect("settings.native");
        assert_eq!(
            native.ptypes,
            ["macos/app", "linux/app", "windows/app"],
            "native must be gated to the three desktop app types (OR list)"
        );
        let app_id = find(&[SETTINGS_KEY, "android"], "applicationId")
            .expect("settings.android.applicationId");
        assert_eq!(
            app_id.ptypes,
            ["android/app"],
            "applicationId must be gated to android/app"
        );
        let version_code =
            find(&[SETTINGS_KEY, "android"], "versionCode").expect("settings.android.versionCode");
        assert_eq!(version_code.ptypes, ["android/app"]);
        let product_type = find(&["product"], "type").expect("product.type");
        assert!(
            product_type.ptypes.is_empty(),
            "product.type itself is not gated"
        );
        let deps_key = find(&[DEPS_KEY], "exported").expect("dependencies.exported");
        assert!(deps_key.ptypes.is_empty(), "unannotated keys carry no gate");
    }

    #[test]
    fn shorthand_and_known_ints_contract() {
        // @Shorthand (base-layer object value completion, AmperSchemaCompletionProvider
        // fillShorthandValues): product.type and settings.compose.enabled.
        let product_type = find(&["product"], "type").expect("product.type");
        assert!(product_type.shorthand, "product.type carries @Shorthand");
        assert!(
            find(&["product"], "platforms")
                .expect("product.platforms")
                .shorthand
                == false,
            "platforms is not a shorthand property"
        );
        assert!(
            find(&[SETTINGS_KEY, "compose"], "enabled")
                .expect("settings.compose.enabled")
                .shorthand,
            "settings.compose.enabled carries @Shorthand"
        );
        // @KnownIntValues (fillKnownIntValues): settings.jvm.release and android apiLevel.
        let release = find(&[SETTINGS_KEY, "jvm"], "release").expect("settings.jvm.release");
        assert_eq!(
            release.known_ints,
            ["25", "21", "17", "11", "8"],
            "settings.jvm.release carries @KnownIntValues"
        );
        let api_level = find(&[SETTINGS_KEY, "android", "compileSdk"], "apiLevel")
            .expect("settings.android.compileSdk.apiLevel");
        assert!(
            api_level.shorthand && api_level.known_ints.contains(&"37"),
            "android compileSdk.apiLevel shorthand + known ints"
        );
    }
}
