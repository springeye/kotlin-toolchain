//! Verbatim skeleton template bodies extracted from
//! generators/kotlin-toolchain.toml (CLI 0.15.0 measured artifacts).
//!
//! Do not edit the content strings by hand: the tests in src/skeleton.rs
//! (`templates_match_generator_toml`) parse generators/kotlin-toolchain.toml
//! and assert every entry below is byte-identical to its generator [[files]]
//! entry. Placeholders ({{package}}, {{name}}) and template conditionals are
//! rendered by src/skeleton.rs.

#[allow(dead_code)]
pub struct TemplateFile {
    /// Path relative to the module directory where the rendered file is written.
    pub target: &'static str,
    /// The generator TOML [[files]] `path` this body comes from.
    pub source_path: &'static str,
    /// The generator TOML [[files]] `when.template` selector.
    pub when_template: &'static str,
    /// Additional generator TOML `when` selector (platform checkbox), if any.
    pub extra_when: Option<(&'static str, &'static str)>,
    /// Raw template body (before placeholder/conditional rendering).
    pub content: &'static str,
}
pub const JVM_CLI_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "src/main.kt",
        source_path: "src/main.kt",
        when_template: "jvm-cli",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/main.kt" when = { template = 'jvm-cli' }
        content: r###"fun main() {
    println("Hello, ${World.get()}!")
}
"###,
    },
    TemplateFile {
        target: "src/World.kt",
        source_path: "src/World.kt",
        when_template: "jvm-cli",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/World.kt" when = { template = 'jvm-cli' }
        content: r###"object World {
    fun get(): String {
        return "World";
    }
}
"###,
    },
    TemplateFile {
        target: "test/WorldTest.kt",
        source_path: "test/WorldTest.kt",
        when_template: "jvm-cli",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "test/WorldTest.kt" when = { template = 'jvm-cli' }
        content: r###"import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class WorldTest {
    @Test
    fun doTest() {
        assertEquals("World", World.get())
    }

    @Test
    fun shouldFail() {
        assertTrue(false)
    }
}
"###,
    },
];

pub const KMP_LIBRARY_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "src/World.kt",
        source_path: "src/World.kt",
        when_template: "kmp-library",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/World.kt" when = { template = 'kmp-library' }
        content: r###"expect fun getWorld(): String
"###,
    },
    TemplateFile {
        target: "src@android/World.kt",
        source_path: "src@android/World.kt",
        when_template: "kmp-library",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src@android/World.kt" when = { template = 'kmp-library' }
        content: r###"actual fun getWorld() = "Android World"
"###,
    },
    TemplateFile {
        target: "src@ios/World.kt",
        source_path: "src@ios/World.kt",
        when_template: "kmp-library",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src@ios/World.kt" when = { template = 'kmp-library' }
        content: r###"actual fun getWorld() = "iOS World"
"###,
    },
    TemplateFile {
        target: "src@jvm/World.kt",
        source_path: "src@jvm/World.kt",
        when_template: "kmp-library",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src@jvm/World.kt" when = { template = 'kmp-library' }
        content: r###"actual fun getWorld() = "JVM World"
"###,
    },
    TemplateFile {
        target: "test/LibWorldTest.kt",
        source_path: "test/LibWorldTest.kt",
        when_template: "kmp-library",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "test/LibWorldTest.kt" when = { template = 'kmp-library' }
        content: r###"import kotlin.test.Test
import kotlin.test.assertTrue

class LibWorldTest {
    @Test
    fun doTest() {
        assertTrue(getWorld().contains("World"))
    }
}
"###,
    },
];

pub const KTOR_SERVER_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "resources/application.yaml",
        source_path: "resources/application.yaml",
        when_template: "ktor-server",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "resources/application.yaml" when = { template = 'ktor-server' }
        content: r###"ktor:
    application:
        modules:
            - org.jetbrains.amper.ktor.ApplicationKt.module
    deployment:
        port: 8080
"###,
    },
    TemplateFile {
        target: "resources/logback.xml",
        source_path: "resources/logback.xml",
        when_template: "ktor-server",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "resources/logback.xml" when = { template = 'ktor-server' }
        content: r###"<configuration>
    <appender name="STDOUT" class="ch.qos.logback.core.ConsoleAppender">
        <encoder>
            <pattern>%d{YYYY-MM-dd HH:mm:ss.SSS} [%thread] %-5level %logger{36} - %msg%n</pattern>
        </encoder>
    </appender>
    <root level="INFO">
        <appender-ref ref="STDOUT"/>
    </root>
    <logger name="org.eclipse.jetty" level="INFO"/>
    <logger name="io.netty" level="INFO"/>
</configuration>
"###,
    },
    TemplateFile {
        target: "src/Application.kt",
        source_path: "src/Application.kt",
        when_template: "ktor-server",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/Application.kt" when = { template = 'ktor-server' }
        content: r###"package org.jetbrains.amper.ktor

import io.ktor.server.application.*

fun main(args: Array<String>) {
    io.ktor.server.netty.EngineMain.main(args)
}

fun Application.module() {
    configureRouting()
}
"###,
    },
    TemplateFile {
        target: "src/Routing.kt",
        source_path: "src/Routing.kt",
        when_template: "ktor-server",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/Routing.kt" when = { template = 'ktor-server' }
        content: r###"package org.jetbrains.amper.ktor

import io.ktor.server.application.*
import io.ktor.server.response.*
import io.ktor.server.routing.*

fun Application.configureRouting() {
    routing {
        get("/") {
            call.respondText("Hello World!")
        }
    }
}
"###,
    },
];

pub const SPRING_BOOT_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "src/org/jetbrains/amper/spring/Main.kt",
        source_path: "src/org/jetbrains/amper/spring/Main.kt",
        when_template: "spring-boot-kotlin",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "src/org/jetbrains/amper/spring/Main.kt" when = { template = 'spring-boot-kotlin' }
        content: r###"package org.jetbrains.amper.spring

import org.springframework.boot.autoconfigure.SpringBootApplication
import org.springframework.boot.runApplication


@SpringBootApplication
class Application

fun main(args: Array<String>) {
    runApplication<Application>(*args)
}
"###,
    },
    TemplateFile {
        target: "test/org/jetbrains/amper/spring/ExampleTest.kt",
        source_path: "test/org/jetbrains/amper/spring/ExampleTest.kt",
        when_template: "spring-boot-kotlin",
        extra_when: None,
        // Source: generators/kotlin-toolchain.toml [[files]] path = "test/org/jetbrains/amper/spring/ExampleTest.kt" when = { template = 'spring-boot-kotlin' }
        content: r###"package org.jetbrains.amper.spring

import org.springframework.boot.test.context.SpringBootTest
import kotlin.test.Test

@SpringBootTest
class ExampleTest {

    @Test
    fun contextLoads() {

    }
}
"###,
    },
];

pub const ANDROID_APP_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "res/drawable/ic_launcher_background.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/res/drawable/ic_launcher_background.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/res/drawable/ic_launcher_background.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
        android:width="108dp"
        android:height="108dp"
        android:viewportWidth="108"
        android:viewportHeight="108">
    <path
            android:fillColor="#FFFFFF"
            android:pathData="M0,0h108v108h-108z"/>
</vector>
"###,
    },
    TemplateFile {
        target: "res/drawable-v24/ic_launcher_foreground.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/res/drawable-v24/ic_launcher_foreground.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/res/drawable-v24/ic_launcher_foreground.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
        xmlns:aapt="http://schemas.android.com/aapt"
        android:width="108dp"
        android:height="108dp"
        android:viewportWidth="108"
        android:viewportHeight="108">
    <group
            android:scaleX="0.95"
            android:scaleY="0.95"
            android:translateX="31.2"
            android:translateY="31.2">
        <path android:pathData="M0,22.5629V0.0835311L22.4794,22.5629H0ZM0,25.4372V48H0.0572568L22.6201,25.4372H0ZM25.9906,22.0094L48,0H3.98128L25.9906,22.0094ZM26.0193,26.1028L4.1221,48H47.9164L26.0193,26.1028Z">
            <aapt:attr name="android:fillColor">
                <gradient
                        android:type="radial"
                        android:centerX="43.5"
                        android:centerY="4.5"
                        android:gradientRadius="61.5183">
                    <item android:color="#37BCFD" android:offset="0"/>
                    <item android:color="#7F52FF" android:offset="0.580197"/>
                    <item android:color="#C711E1" android:offset="1"/>
                </gradient>
            </aapt:attr>
        </path>
    </group>
</vector>
"###,
    },
    TemplateFile {
        target: "res/mipmap-anydpi-v26/ic_launcher.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/res/mipmap-anydpi-v26/ic_launcher.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/res/mipmap-anydpi-v26/ic_launcher.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background"/>
    <foreground android:drawable="@drawable/ic_launcher_foreground"/>
</adaptive-icon>
"###,
    },
    TemplateFile {
        target: "res/mipmap-anydpi-v26/ic_launcher_round.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/res/mipmap-anydpi-v26/ic_launcher_round.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/res/mipmap-anydpi-v26/ic_launcher_round.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@drawable/ic_launcher_background"/>
    <foreground android:drawable="@drawable/ic_launcher_foreground"/>
</adaptive-icon>
"###,
    },
    TemplateFile {
        target: "res/values/strings.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/res/values/strings.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/res/values/strings.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<resources>
    <string name="app_name">{{name}}</string>
</resources>
"###,
    },
    TemplateFile {
        target: "src/AndroidManifest.xml",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/src/AndroidManifest.xml",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/src/AndroidManifest.xml" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">

    <application
            android:allowBackup="true"
            android:icon="@mipmap/ic_launcher"
            android:label="@string/app_name"
            android:roundIcon="@mipmap/ic_launcher_round"
            android:supportsRtl="true"
            android:theme="@android:style/Theme.Material.Light.NoActionBar">
        <activity
                android:exported="true"
                android:name=".MainActivity">
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>

                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
    </application>

</manifest>
"###,
    },
    TemplateFile {
        target: "src/MainActivity.kt",
        source_path: "{{#if p-server}}app/{{/if}}androidApp/src/MainActivity.kt",
        when_template: "kmp-app",
        extra_when: Some(("p-android", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}androidApp/src/MainActivity.kt" when = { template = 'kmp-app', p-android = 'true' }
        content: r###"package {{package}}

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            App()
        }
    }
}

@Preview
@Composable
fun AppAndroidPreview() {
    App()
}
"###,
    },
];

pub const IOS_APP_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "module.xcodeproj/project.pbxproj",
        source_path: "{{#if p-server}}app/{{/if}}iosApp/module.xcodeproj/project.pbxproj",
        when_template: "kmp-app",
        extra_when: Some(("p-ios", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}iosApp/module.xcodeproj/project.pbxproj" when = { template = 'kmp-app', p-ios = 'true' }
        content: r###"// !$*UTF8*$!
{
	archiveVersion = 1;
	classes = {
	};
	objectVersion = 77;
	objects = {

/* Begin PBXFileReference section */
		B5CA0C6D31B66EF4CF7614F8 /* Info.plist */ = {isa = PBXFileReference; fileEncoding = 4; lastKnownFileType = text.plist.info; name = Info.plist; path = src/Info.plist; sourceTree = "<group>"; };
		A49CFD63DEA202D2D91DB9D3 /* {{name}}.app */ = {isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = "{{name}}.app"; sourceTree = BUILT_PRODUCTS_DIR; };
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedBuildFileExceptionSet section */
		6066B733DC5AD5C2ECF12116 /* PBXFileSystemSynchronizedBuildFileExceptionSet */ = {
			isa = PBXFileSystemSynchronizedBuildFileExceptionSet;
			membershipExceptions = (
				Info.plist,
			);
			target = EBADC742E15BFA0F64A10094 /* app */;
		};
/* End PBXFileSystemSynchronizedBuildFileExceptionSet section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		21A598F0A89A5FBE9878140A /* src */ = {
			isa = PBXFileSystemSynchronizedRootGroup;
			exceptions = (
				6066B733DC5AD5C2ECF12116 /* PBXFileSystemSynchronizedBuildFileExceptionSet */,
			);
			path = src;
			sourceTree = SOURCE_ROOT;
		};
/* End PBXFileSystemSynchronizedRootGroup section */

/* Begin PBXFrameworksBuildPhase section */
		02E8D6E0720B90BB6ED7B9B4 /* Frameworks */ = {
			isa = PBXFrameworksBuildPhase;
			runOnlyForDeploymentPostprocessing = 0;
		};
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		43DD0AB81060D46051671402 = {
			isa = PBXGroup;
			children = (
				94B4317B4C9F889501505013 /* Products */,
				B5CA0C6D31B66EF4CF7614F8 /* Info.plist */,
				21A598F0A89A5FBE9878140A /* src */,
			);
			sourceTree = "<group>";
		};
		94B4317B4C9F889501505013 /* Products */ = {
			isa = PBXGroup;
			children = (
				A49CFD63DEA202D2D91DB9D3 /* {{name}}.app */,
			);
			name = Products;
			sourceTree = "<group>";
		};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		EBADC742E15BFA0F64A10094 /* app */ = {
			isa = PBXNativeTarget;
			buildConfigurationList = 68D91D71CE61B52A3E7785BC /* Build configuration list for PBXNativeTarget "app" */;
			buildPhases = (
				B3FBF14248C09B7BDA6B5F77 /* Build Kotlin */,
				19D2F8FC52971908865C3460 /* Sources */,
				02E8D6E0720B90BB6ED7B9B4 /* Frameworks */,
				B1068CD70AF81464D0EF2C59 /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
			);
			fileSystemSynchronizedGroups = (
				21A598F0A89A5FBE9878140A /* src */,
			);
			name = app;
			productName = app;
			productReference = A49CFD63DEA202D2D91DB9D3 /* {{name}}.app */;
			productType = "com.apple.product-type.application";
		};
/* End PBXNativeTarget section */

/* Begin PBXProject section */
		5C428D8D49DE9B4FE92CA3DF /* Project object */ = {
			isa = PBXProject;
			attributes = {
				BuildIndependentTargetsInParallel = 1;
				LastSwiftUpdateCheck = 2630;
				LastUpgradeCheck = 2700;
			};
			buildConfigurationList = CB5A5C54E118B231298A7105 /* Build configuration list for PBXProject "module" */;
			developmentRegion = en;
			hasScannedForEncodings = 0;
			knownRegions = (
				en,
				Base,
			);
			mainGroup = 43DD0AB81060D46051671402;
			minimizedProjectReferenceProxies = 1;
			preferredProjectObjectVersion = 77;
			productRefGroup = 94B4317B4C9F889501505013 /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				EBADC742E15BFA0F64A10094 /* app */,
			);
		};
/* End PBXProject section */

/* Begin PBXResourcesBuildPhase section */
		B1068CD70AF81464D0EF2C59 /* Resources */ = {
			isa = PBXResourcesBuildPhase;
			runOnlyForDeploymentPostprocessing = 0;
		};
/* End PBXResourcesBuildPhase section */

/* Begin PBXShellScriptBuildPhase section */
		B3FBF14248C09B7BDA6B5F77 /* Build Kotlin */ = {
			isa = PBXShellScriptBuildPhase;
			alwaysOutOfDate = 1;
			inputPaths = (
			);
			name = "Build Kotlin";
			outputPaths = (
			);
			runOnlyForDeploymentPostprocessing = 0;
			shellPath = /bin/sh;
			shellScript = "# !KOTLIN INTEGRATION STEP!\n# This script is managed by the Kotlin Toolchain, do not edit manually!\n\"${KOTLIN_CLI_WRAPPER_PATH}\" tool xcode-integration\n";
		};
/* End PBXShellScriptBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		19D2F8FC52971908865C3460 /* Sources */ = {
			isa = PBXSourcesBuildPhase;
			runOnlyForDeploymentPostprocessing = 0;
		};
/* End PBXSourcesBuildPhase section */

/* Begin XCBuildConfiguration section */
		0FD5E7EEE286A5FAF63D1539 /* Debug */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon;
				CODE_SIGN_IDENTITY = "Apple Development";
				CODE_SIGN_STYLE = Automatic;
				CURRENT_PROJECT_VERSION = 1;
				DEVELOPMENT_TEAM = "";
				ENABLE_PREVIEWS = YES;
				INFOPLIST_FILE = src/Info.plist;
				KOTLIN_CLI_WRAPPER_PATH = "$(SRCROOT)/{{#if p-server}}../..{{/if}}{{#if p-server!=true}}..{{/if}}/kotlin";
				LD_RUNPATH_SEARCH_PATHS = "$(inherited) @executable_path/Frameworks @loader_path/Frameworks";
				MARKETING_VERSION = 1.0;
				PRODUCT_BUNDLE_IDENTIFIER = "{{package}}";
				PRODUCT_MODULE_NAME = app;
				PRODUCT_NAME = "{{name}}";
				SDKROOT = iphoneos;
				SWIFT_APPROACHABLE_CONCURRENCY = YES;
				SWIFT_DEFAULT_ACTOR_ISOLATION = MainActor;
				SWIFT_EMIT_LOC_STRINGS = YES;
				SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY = YES;
				SWIFT_VERSION = 5.0;
				TARGETED_DEVICE_FAMILY = (
					1,
					2,
				);
			};
			name = Debug;
		};
		32E3F5C4A9879D9D3A791DD8 /* Release */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon;
				CODE_SIGN_IDENTITY = "Apple Development";
				CODE_SIGN_STYLE = Automatic;
				CURRENT_PROJECT_VERSION = 1;
				DEVELOPMENT_TEAM = "";
				ENABLE_PREVIEWS = YES;
				INFOPLIST_FILE = src/Info.plist;
				KOTLIN_CLI_WRAPPER_PATH = "$(SRCROOT)/{{#if p-server}}../..{{/if}}{{#if p-server!=true}}..{{/if}}/kotlin";
				LD_RUNPATH_SEARCH_PATHS = "$(inherited) @executable_path/Frameworks @loader_path/Frameworks";
				MARKETING_VERSION = 1.0;
				PRODUCT_BUNDLE_IDENTIFIER = "{{package}}";
				PRODUCT_MODULE_NAME = app;
				PRODUCT_NAME = "{{name}}";
				SDKROOT = iphoneos;
				SWIFT_APPROACHABLE_CONCURRENCY = YES;
				SWIFT_DEFAULT_ACTOR_ISOLATION = MainActor;
				SWIFT_EMIT_LOC_STRINGS = YES;
				SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY = YES;
				SWIFT_VERSION = 5.0;
				TARGETED_DEVICE_FAMILY = (
					1,
					2,
				);
				VALIDATE_PRODUCT = YES;
			};
			name = Release;
		};
		481085C97D8C317376B31672 /* Release */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				ALWAYS_SEARCH_USER_PATHS = NO;
				ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS = YES;
				CLANG_ANALYZER_NONNULL = YES;
				CLANG_ANALYZER_NUMBER_OBJECT_CONVERSION = YES_AGGRESSIVE;
				CLANG_CXX_LANGUAGE_STANDARD = "gnu++20";
				CLANG_ENABLE_MODULES = YES;
				CLANG_ENABLE_OBJC_ARC = YES;
				CLANG_ENABLE_OBJC_WEAK = YES;
				CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING = YES;
				CLANG_WARN_BOOL_CONVERSION = YES;
				CLANG_WARN_COMMA = YES;
				CLANG_WARN_CONSTANT_CONVERSION = YES;
				CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS = YES;
				CLANG_WARN_DIRECT_OBJC_ISA_USAGE = YES_ERROR;
				CLANG_WARN_DOCUMENTATION_COMMENTS = YES;
				CLANG_WARN_EMPTY_BODY = YES;
				CLANG_WARN_ENUM_CONVERSION = YES;
				CLANG_WARN_INFINITE_RECURSION = YES;
				CLANG_WARN_INT_CONVERSION = YES;
				CLANG_WARN_NON_LITERAL_NULL_CONVERSION = YES;
				CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF = YES;
				CLANG_WARN_OBJC_LITERAL_CONVERSION = YES;
				CLANG_WARN_OBJC_ROOT_CLASS = YES_ERROR;
				CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER = YES;
				CLANG_WARN_RANGE_LOOP_ANALYSIS = YES;
				CLANG_WARN_STRICT_PROTOTYPES = YES;
				CLANG_WARN_SUSPICIOUS_MOVE = YES;
				CLANG_WARN_UNGUARDED_AVAILABILITY = YES_AGGRESSIVE;
				CLANG_WARN_UNREACHABLE_CODE = YES;
				CLANG_WARN__DUPLICATE_METHOD_MATCH = YES;
				COPY_PHASE_STRIP = NO;
				DEAD_CODE_STRIPPING = YES;
				DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym";
				ENABLE_NS_ASSERTIONS = NO;
				ENABLE_STRICT_OBJC_MSGSEND = YES;
				ENABLE_USER_SCRIPT_SANDBOXING = NO;
				GCC_C_LANGUAGE_STANDARD = gnu17;
				GCC_NO_COMMON_BLOCKS = YES;
				GCC_WARN_64_TO_32_BIT_CONVERSION = YES;
				GCC_WARN_ABOUT_RETURN_TYPE = YES_ERROR;
				GCC_WARN_UNDECLARED_SELECTOR = YES;
				GCC_WARN_UNINITIALIZED_AUTOS = YES_AGGRESSIVE;
				GCC_WARN_UNUSED_FUNCTION = YES;
				GCC_WARN_UNUSED_VARIABLE = YES;
				IPHONEOS_DEPLOYMENT_TARGET = 18.0;
				LOCALIZATION_PREFERS_STRING_CATALOGS = YES;
				MTL_ENABLE_DEBUG_INFO = NO;
				MTL_FAST_MATH = YES;
				STRING_CATALOG_GENERATE_SYMBOLS = YES;
				SWIFT_COMPILATION_MODE = wholemodule;
			};
			name = Release;
		};
		6CD6CB9D41B52B06A838D3A9 /* Debug */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				ALWAYS_SEARCH_USER_PATHS = NO;
				ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS = YES;
				CLANG_ANALYZER_NONNULL = YES;
				CLANG_ANALYZER_NUMBER_OBJECT_CONVERSION = YES_AGGRESSIVE;
				CLANG_CXX_LANGUAGE_STANDARD = "gnu++20";
				CLANG_ENABLE_MODULES = YES;
				CLANG_ENABLE_OBJC_ARC = YES;
				CLANG_ENABLE_OBJC_WEAK = YES;
				CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING = YES;
				CLANG_WARN_BOOL_CONVERSION = YES;
				CLANG_WARN_COMMA = YES;
				CLANG_WARN_CONSTANT_CONVERSION = YES;
				CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS = YES;
				CLANG_WARN_DIRECT_OBJC_ISA_USAGE = YES_ERROR;
				CLANG_WARN_DOCUMENTATION_COMMENTS = YES;
				CLANG_WARN_EMPTY_BODY = YES;
				CLANG_WARN_ENUM_CONVERSION = YES;
				CLANG_WARN_INFINITE_RECURSION = YES;
				CLANG_WARN_INT_CONVERSION = YES;
				CLANG_WARN_NON_LITERAL_NULL_CONVERSION = YES;
				CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF = YES;
				CLANG_WARN_OBJC_LITERAL_CONVERSION = YES;
				CLANG_WARN_OBJC_ROOT_CLASS = YES_ERROR;
				CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER = YES;
				CLANG_WARN_RANGE_LOOP_ANALYSIS = YES;
				CLANG_WARN_STRICT_PROTOTYPES = YES;
				CLANG_WARN_SUSPICIOUS_MOVE = YES;
				CLANG_WARN_UNGUARDED_AVAILABILITY = YES_AGGRESSIVE;
				CLANG_WARN_UNREACHABLE_CODE = YES;
				CLANG_WARN__DUPLICATE_METHOD_MATCH = YES;
				COPY_PHASE_STRIP = NO;
				DEAD_CODE_STRIPPING = YES;
				DEBUG_INFORMATION_FORMAT = dwarf;
				ENABLE_STRICT_OBJC_MSGSEND = YES;
				ENABLE_TESTABILITY = YES;
				ENABLE_USER_SCRIPT_SANDBOXING = NO;
				GCC_C_LANGUAGE_STANDARD = gnu17;
				GCC_DYNAMIC_NO_PIC = NO;
				GCC_NO_COMMON_BLOCKS = YES;
				GCC_OPTIMIZATION_LEVEL = 0;
				GCC_PREPROCESSOR_DEFINITIONS = (
					"DEBUG=1",
					"$(inherited)",
				);
				GCC_WARN_64_TO_32_BIT_CONVERSION = YES;
				GCC_WARN_ABOUT_RETURN_TYPE = YES_ERROR;
				GCC_WARN_UNDECLARED_SELECTOR = YES;
				GCC_WARN_UNINITIALIZED_AUTOS = YES_AGGRESSIVE;
				GCC_WARN_UNUSED_FUNCTION = YES;
				GCC_WARN_UNUSED_VARIABLE = YES;
				IPHONEOS_DEPLOYMENT_TARGET = 18.0;
				LOCALIZATION_PREFERS_STRING_CATALOGS = YES;
				MTL_ENABLE_DEBUG_INFO = INCLUDE_SOURCE;
				MTL_FAST_MATH = YES;
				ONLY_ACTIVE_ARCH = YES;
				STRING_CATALOG_GENERATE_SYMBOLS = YES;
				SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG $(inherited)";
				SWIFT_OPTIMIZATION_LEVEL = "-Onone";
			};
			name = Debug;
		};
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		68D91D71CE61B52A3E7785BC /* Build configuration list for PBXNativeTarget "app" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				0FD5E7EEE286A5FAF63D1539 /* Debug */,
				32E3F5C4A9879D9D3A791DD8 /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
		CB5A5C54E118B231298A7105 /* Build configuration list for PBXProject "module" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				6CD6CB9D41B52B06A838D3A9 /* Debug */,
				481085C97D8C317376B31672 /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
/* End XCConfigurationList section */
	};
	rootObject = 5C428D8D49DE9B4FE92CA3DF /* Project object */;
}
"###,
    },
    TemplateFile {
        target: "module.xcodeproj/xcshareddata/xcschemes/app.xcscheme",
        source_path: "{{#if p-server}}app/{{/if}}iosApp/module.xcodeproj/xcshareddata/xcschemes/app.xcscheme",
        when_template: "kmp-app",
        extra_when: Some(("p-ios", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}iosApp/module.xcodeproj/xcshareddata/xcschemes/app.xcscheme" when = { template = 'kmp-app', p-ios = 'true' }
        content: r###"<?xml version="1.0" encoding="UTF-8"?>
<Scheme
   version = "1.7">
   <BuildAction
      parallelizeBuildables = "YES"
      buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry
            buildForTesting = "YES"
            buildForRunning = "YES"
            buildForProfiling = "YES"
            buildForArchiving = "YES"
            buildForAnalyzing = "YES">
            <BuildableReference
               BuildableIdentifier = "primary"
               BlueprintIdentifier = "EBADC742E15BFA0F64A10094"
               BuildableName = "{{name}}.app"
               BlueprintName = "app"
               ReferencedContainer = "container:module.xcodeproj">
            </BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
   <TestAction
      buildConfiguration = "Debug"
      selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB"
      selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB"
      shouldUseLaunchSchemeArgsEnv = "YES"
      shouldAutocreateTestPlan = "YES">
   </TestAction>
   <LaunchAction
      buildConfiguration = "Debug"
      selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB"
      selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB"
      launchStyle = "0"
      useCustomWorkingDirectory = "NO"
      ignoresPersistentStateOnLaunch = "NO"
      debugDocumentVersioning = "YES"
      debugServiceExtension = "internal"
      allowLocationSimulation = "YES">
      <BuildableProductRunnable
         runnableDebuggingMode = "0">
         <BuildableReference
            BuildableIdentifier = "primary"
            BlueprintIdentifier = "EBADC742E15BFA0F64A10094"
            BuildableName = "{{name}}.app"
            BlueprintName = "app"
            ReferencedContainer = "container:module.xcodeproj">
         </BuildableReference>
      </BuildableProductRunnable>
   </LaunchAction>
   <ProfileAction
      buildConfiguration = "Release"
      shouldUseLaunchSchemeArgsEnv = "YES"
      savedToolIdentifier = ""
      useCustomWorkingDirectory = "NO"
      debugDocumentVersioning = "YES">
   </ProfileAction>
   <AnalyzeAction
      buildConfiguration = "Debug">
   </AnalyzeAction>
   <ArchiveAction
      buildConfiguration = "Release"
      revealArchiveInOrganizer = "YES">
   </ArchiveAction>
</Scheme>
"###,
    },
    TemplateFile {
        target: "src/Info.plist",
        source_path: "{{#if p-server}}app/{{/if}}iosApp/src/Info.plist",
        when_template: "kmp-app",
        extra_when: Some(("p-ios", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}iosApp/src/Info.plist" when = { template = 'kmp-app', p-ios = 'true' }
        content: r###"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
    <dict>
        <key>CFBundleDevelopmentRegion</key>
        <string>$(DEVELOPMENT_LANGUAGE)</string>
        <key>CFBundleExecutable</key>
        <string>$(EXECUTABLE_NAME)</string>
        <key>CFBundleIdentifier</key>
        <string>$(PRODUCT_BUNDLE_IDENTIFIER)</string>
        <key>CFBundleInfoDictionaryVersion</key>
        <string>6.0</string>
        <key>CFBundleName</key>
        <string>$(PRODUCT_NAME)</string>
        <key>CFBundlePackageType</key>
        <string>APPL</string>
        <key>CFBundleShortVersionString</key>
        <string>$(MARKETING_VERSION)</string>
        <key>CFBundleVersion</key>
        <string>$(CURRENT_PROJECT_VERSION)</string>
        <key>UILaunchScreen</key>
        <dict/>
        <key>UIApplicationSupportsIndirectInputEvents</key>
        <true/>
        <key>UISupportedInterfaceOrientations</key>
        <array>
            <string>UIInterfaceOrientationPortrait</string>
            <string>UIInterfaceOrientationLandscapeLeft</string>
            <string>UIInterfaceOrientationLandscapeRight</string>
        </array>
        <key>UISupportedInterfaceOrientations~ipad</key>
        <array>
            <string>UIInterfaceOrientationPortrait</string>
            <string>UIInterfaceOrientationPortraitUpsideDown</string>
            <string>UIInterfaceOrientationLandscapeLeft</string>
            <string>UIInterfaceOrientationLandscapeRight</string>
        </array>
        <key>CADisableMinimumFrameDurationOnPhone</key>
        <true/>
    </dict>
</plist>
"###,
    },
    TemplateFile {
        target: "src/iosApp.swift",
        source_path: "{{#if p-server}}app/{{/if}}iosApp/src/iosApp.swift",
        when_template: "kmp-app",
        extra_when: Some(("p-ios", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}iosApp/src/iosApp.swift" when = { template = 'kmp-app', p-ios = 'true' }
        content: r###"import KotlinModules
import SwiftUI

struct ComposeView: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> some UIViewController {
        ViewControllerKt.ViewController()
    }
    func updateUIViewController(_ uiViewController: UIViewControllerType, context: Context) {}
}

struct ContentView: View {
    var body: some View {
        ComposeView().ignoresSafeArea()
    }
}

@main
struct iosApp: App {
    var body: some Scene {
        WindowGroup {
            ContentView()
        }
    }
}
"###,
    },
    TemplateFile {
        target: "src/ViewController.kt",
        source_path: "{{#if p-server}}app/{{/if}}iosApp/src/ViewController.kt",
        when_template: "kmp-app",
        extra_when: Some(("p-ios", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}iosApp/src/ViewController.kt" when = { template = 'kmp-app', p-ios = 'true' }
        content: r###"package {{package}}

import androidx.compose.ui.window.ComposeUIViewController

fun ViewController() = ComposeUIViewController { App() }
"###,
    },
];

pub const WASM_JS_APP_FILES: &[TemplateFile] = &[
    TemplateFile {
        target: "resources/index.html",
        source_path: "{{#if p-server}}app/{{/if}}webApp/resources/index.html",
        when_template: "kmp-app",
        extra_when: Some(("p-web", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}webApp/resources/index.html" when = { template = 'kmp-app', p-web = 'true' }
        content: r###"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>{{name}}</title>
    <link type="text/css" rel="stylesheet" href="styles.css">
</head>
<body style="text-align: center; align-content: center">
<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 50 50" role="presentation">
    <circle cx="25" cy="25" r="20" stroke="#ccc" stroke-width="4" fill="none"/>
    <circle cx="25" cy="25" r="20" stroke="#333" stroke-width="4" fill="none" stroke-linecap="round"
            stroke-dasharray="90 125">
        <animateTransform attributeName="transform" type="rotate" from="0 25 25" to="360 25 25" dur="1s"
                          repeatCount="indefinite"/>
    </circle>
</svg>

</body>
</html>
"###,
    },
    TemplateFile {
        target: "resources/styles.css",
        source_path: "{{#if p-server}}app/{{/if}}webApp/resources/styles.css",
        when_template: "kmp-app",
        extra_when: Some(("p-web", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}webApp/resources/styles.css" when = { template = 'kmp-app', p-web = 'true' }
        content: r###"html, body {
    width: 100%;
    height: 100%;
    margin: 0;
    padding: 0;
    overflow: hidden;
}
"###,
    },
    TemplateFile {
        target: "src/main.kt",
        source_path: "{{#if p-server}}app/{{/if}}webApp/src/main.kt",
        when_template: "kmp-app",
        extra_when: Some(("p-web", "true")),
        // Source: generators/kotlin-toolchain.toml [[files]] path = "{{#if p-server}}app/{{/if}}webApp/src/main.kt" when = { template = 'kmp-app', p-web = 'true' }
        content: r###"package {{package}}

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.window.ComposeViewport

@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    ComposeViewport {
        App()
    }
}
"###,
    },
];

pub const KTOR_SERVER_MODULE_YAML: &str = r###"product: jvm/app

settings:
  ktor: enabled
  jvm:
    mainClass: org.jetbrains.amper.ktor.ApplicationKt

dependencies:
  - $ktor.server.core
  - $ktor.server.netty
  - $ktor.server.config.yaml
  - ch.qos.logback:logback-classic:1.5.38

test-dependencies:
  - $ktor.server.testHost
"###;

pub const SPRING_BOOT_MODULE_YAML: &str = r###"product: jvm/app

settings:
  springBoot: enabled
  jvm:
    mainClass: org.jetbrains.amper.spring.MainKt

dependencies:
  - $kotlin.reflect
  - $spring.boot.starter

test-dependencies:
  - $spring.boot.starter.test
"###;

pub const ANDROID_APP_MODULE_YAML: &str = r###"product: android/app

dependencies:
  - //{{#if p-server}}app/{{/if}}shared
  - $libs.androidx.activity.compose
  - $compose.preview
  - $compose.uiTooling

settings:
  compose: enabled
  android:
    applicationId: {{package}}
    namespace: {{package}}
"###;
