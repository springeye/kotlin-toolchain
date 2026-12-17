//! GENERATED FILE — do not edit by hand.
//! Generator: `scripts/extract_schema_data.py`（catalog.kt @ 7b88bba）。勿手改。
//! Source: `_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/frontend/catalogs/catalog.kt`
//! BuiltInCatalog（Apache-2.0）。gate = feature 的 module.yaml settings 路径（去尾部 enabled）；
//! version_rule = Some((feature, op, bound)) 版本门控（当前仅 materialIcons 两条）。

pub struct BuiltinAlias {
    pub name: &'static str,
    pub gate: Option<&'static str>,
    pub version_rule: Option<(&'static str, &'static str, &'static str)>,
}

pub const BUILTIN_ALIASES: &[BuiltinAlias] = &[
    BuiltinAlias {
        name: "kotlin.test",
        gate: None,
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.test.junit",
        gate: None,
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.test.junit5",
        gate: None,
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.reflect",
        gate: None,
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.json",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.csv",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.excel",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.jdbc",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.arrow",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.geo",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.openapi",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.dataframe.openapi-generator",
        gate: Some("kotlin.dataframe"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.core",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.cbor",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.hocon",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.json",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.json-io",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.json-okio",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.properties",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.serialization.protobuf",
        gate: Some("kotlin.serialization"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.bom",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.core",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.client",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.core",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.ktor.client",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.ktor.core",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.ktor.server",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.serialization.cbor",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.serialization.core",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.serialization.json",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.serialization.protobuf",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "kotlin.rpc.krpc.server",
        gate: Some("kotlin.rpc"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.animation",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.animationGraphics",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.components.resources",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.common",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.components.animatedImage",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.components.splitPane",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.currentOs",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.linux_arm64",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.linux_x64",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.macos_arm64",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.macos_x64",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.uiTestJUnit4",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.desktop.windows_x64",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.foundation",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.html.core",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.html.svg",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.html.testUtils",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.material",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.material3",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.materialIconsCore",
        gate: Some("compose"),
        version_rule: Some(("compose", "<", "1.8.0")),
    },
    BuiltinAlias {
        name: "compose.materialIconsExtended",
        gate: Some("compose"),
        version_rule: Some(("compose", "<", "1.8.0")),
    },
    BuiltinAlias {
        name: "compose.preview",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.runtime",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.runtimeSaveable",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.ui",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.uiBackHandler",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.uiTest",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.uiTooling",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "compose.hotReload.runtimeApi",
        gate: Some("compose"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.bom",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.auth",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.auth.jwt",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.auth.ldap",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.freemarker",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.html.builder",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.http",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.http.cio",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.locations",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.mustache",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.pebble",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.auth",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.auth.jwt",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.auth.ldap",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.autoHeadResponse",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.bodyLimit",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.cachingHeaders",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.callId",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.callLogging",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.cio",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.compression",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.conditionalHeaders",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.config.yaml",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.contentNegotiation",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.core",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.cors",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.csrf",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.dataConversion",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.defaultHeaders",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.doubleReceive",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.forwardedHeader",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.freemarker",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.hsts",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.htmlBuilder",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.httpRedirect",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.i18n",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.jetty",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.jetty.legacy",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.jte",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.locations",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.methodOverride",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.metrics",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.metrics.micrometer",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.mustache",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.netty",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.openapi",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.partialContent",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.pebble",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.plugins",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.rateLimit",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.requestValidation",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.resources",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.servlet",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.servlet.legacy",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.sessions",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.sse",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.statusPages",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.swagger",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.testHost",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.thymeleaf",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.tomcat",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.tomcat.legacy",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.velocity",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.webjars",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.server.websockets",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.thymeleaf",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.velocity",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.webjars",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.websockets",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.apache",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.apache5",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.auth",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.authBasic",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.callId",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.cio",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.contentNegotiation",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.core",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.darwin",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.encoding",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.features",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.gson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.jackson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.java",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.jetty",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.jetty.legacy",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.json",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.logging",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.mock",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.okhttp",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.plugins",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.resources",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.serialization",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.websocket",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.websockets",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.client.winhttp",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.callId",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.events",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.features",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.gson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.io",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.jackson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.metrics",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.metrics.micrometer",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.network",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.network.tls",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.network.tls.certificates",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.resources",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.gson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.jackson",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.kotlinx",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.kotlinx.cbor",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.kotlinx.json",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.kotlinx.protobuf",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.serialization.kotlinx.xml",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.sse",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.utils",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "ktor.websockets.serialization",
        gate: Some("ktor"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.actuator",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.actuator.autoconfigure",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.autoconfigure",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.autoconfigure.processor",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.buildpack.platform",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.configuration.metadata",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.configuration.processor",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.devtools",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.docker.compose",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.jarmode.tools",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.loader",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.loader.classic",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.loader.tools",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.properties.migrator",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.activemq",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.actuator",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.amqp",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.aop",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.artemis",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.batch",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.cache",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.cassandra",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.cassandra.reactive",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.couchbase",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.couchbase.reactive",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.elasticsearch",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.jdbc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.jpa",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.ldap",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.mongodb",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.mongodb.reactive",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.neo4j",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.r2dbc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.redis",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.redis.reactive",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.data.rest",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.freemarker",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.graphql",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.groovy.templates",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.hateoas",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.integration",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.jdbc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.jersey",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.jetty",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.jooq",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.json",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.log4j2",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.logging",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.mail",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.mustache",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.oauth2.authorization.server",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.oauth2.client",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.oauth2.resource.server",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.pulsar",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.pulsar.reactive",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.quartz",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.reactor.netty",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.rsocket",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.security",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.test",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.test.data.jpa",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.test.jdbc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.test.restclient",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.test.webmvc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.thymeleaf",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.tomcat",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.undertow",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.validation",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.web",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.web.services",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.webflux",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.webmvc",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.starter.websocket",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.test",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.test.autoconfigure",
        gate: Some("springBoot"),
        version_rule: None,
    },
    BuiltinAlias {
        name: "spring.boot.testcontainers",
        gate: Some("springBoot"),
        version_rule: None,
    },
];
