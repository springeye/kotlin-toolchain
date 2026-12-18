//! BuiltInCatalog 别名 → Maven 坐标静态映射（手写副本）。
//!
//! 事实源：`_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/
//! frontend/catalogs/catalog.kt`（Apache-2.0）的 `BuiltInCatalog.entries` 逐条
//! `put("alias", library("group:module", version))`。别名清单的生成表在
//! `catalog_data.rs`（BUILTIN_ALIASES）；本表补坐标（group:module）与版本来源
//! feature（settings 点路径）。两表以 alias 关联，查不到坐标时 hover 降级为
//! 仅别名说明（漂移无害）。
//!
//! 已知偏差（与 CLI 求值语义的差异，均为有意不做）：
//! - `compose.desktop.currentOs`：官方 module 尾段取运行主机的
//!   `SystemInfo.familyArch`（如 windows-x64）。wasm 插件无宿主主机信息 API，
//!   坐标以 `{hostArch}` 占位显示。
//! - `compose.material3`：官方在 CMP 1.9.0–1.13.0 区间按发布信息派生独立
//!   material3 版本（`composeMaterial3VersionForCMPVersion`，官方 catalogs/
//!   CatalogKt.kt:50-114）。已逐字对齐该派生链（见
//!   `material3_version_for_cmp`），仅版本比较器为 Maven
//!   `ComparableVersion` 的受限复刻（判定链锚点均为 `1.x.0[-betaNN]`
//!   形态，受限域内语义等价）。

/// 别名 → (坐标 group:module 静态部分, 版本来源 settings 点路径)。
pub struct BuiltinCoord {
    pub alias: &'static str,
    pub coords: &'static str,
    pub version_feature: &'static str,
}

const K: &str = "kotlin";
const DF: &str = "kotlin.dataframe";
const SX: &str = "kotlin.serialization";
const RPC: &str = "kotlin.rpc";
const CMP: &str = "compose";
const HR: &str = "compose.experimental.hotReload";
const KTOR: &str = "ktor";
const SB: &str = "springBoot";

pub static BUILTIN_COORDS: &[BuiltinCoord] = &[
    BuiltinCoord {
        alias: "kotlin.test",
        coords: "org.jetbrains.kotlin:kotlin-test",
        version_feature: K,
    },
    BuiltinCoord {
        alias: "kotlin.test.junit",
        coords: "org.jetbrains.kotlin:kotlin-test-junit",
        version_feature: K,
    },
    BuiltinCoord {
        alias: "kotlin.test.junit5",
        coords: "org.jetbrains.kotlin:kotlin-test-junit5",
        version_feature: K,
    },
    BuiltinCoord {
        alias: "kotlin.reflect",
        coords: "org.jetbrains.kotlin:kotlin-reflect",
        version_feature: K,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.json",
        coords: "org.jetbrains.kotlinx:dataframe-json",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.csv",
        coords: "org.jetbrains.kotlinx:dataframe-csv",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.excel",
        coords: "org.jetbrains.kotlinx:dataframe-excel",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.jdbc",
        coords: "org.jetbrains.kotlinx:dataframe-jdbc",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.arrow",
        coords: "org.jetbrains.kotlinx:dataframe-arrow",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.geo",
        coords: "org.jetbrains.kotlinx:dataframe-geo",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.openapi",
        coords: "org.jetbrains.kotlinx:dataframe-openapi",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.dataframe.openapi-generator",
        coords: "org.jetbrains.kotlinx:dataframe-openapi-generator",
        version_feature: DF,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.core",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-core",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.cbor",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-cbor",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.hocon",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-hocon",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.json",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-json",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.json-io",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-json-io",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.json-okio",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-json-okio",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.properties",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-properties",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.serialization.protobuf",
        coords: "org.jetbrains.kotlinx:kotlinx-serialization-protobuf",
        version_feature: SX,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.bom",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-bom",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.core",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-core",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.client",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-client",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.core",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-core",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.ktor.client",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-ktor-client",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.ktor.core",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-ktor-core",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.ktor.server",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-ktor-server",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.serialization.cbor",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-serialization-cbor",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.serialization.core",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-serialization-core",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.serialization.json",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-serialization-json",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.serialization.protobuf",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-serialization-protobuf",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "kotlin.rpc.krpc.server",
        coords: "org.jetbrains.kotlinx:kotlinx-rpc-krpc-server",
        version_feature: RPC,
    },
    BuiltinCoord {
        alias: "compose.animation",
        coords: "org.jetbrains.compose.animation:animation",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.animationGraphics",
        coords: "org.jetbrains.compose.animation:animation-graphics",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.components.resources",
        coords: "org.jetbrains.compose.components:components-resources",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.common",
        coords: "org.jetbrains.compose.desktop:desktop",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.components.animatedImage",
        coords: "org.jetbrains.compose.components:components-animatedimage",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.components.splitPane",
        coords: "org.jetbrains.compose.components:components-splitpane",
        version_feature: CMP,
    },
    // 主机相关：官方按 SystemInfo.familyArch 拼 module 尾段，wasm 侧无宿主信息。
    BuiltinCoord {
        alias: "compose.desktop.currentOs",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-{hostArch}",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.linux_arm64",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-linux-arm64",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.linux_x64",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-linux-x64",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.macos_arm64",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-macos-arm64",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.macos_x64",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-macos-x64",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.uiTestJUnit4",
        coords: "org.jetbrains.compose.ui:ui-test-junit4",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.desktop.windows_x64",
        coords: "org.jetbrains.compose.desktop:desktop-jvm-windows-x64",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.foundation",
        coords: "org.jetbrains.compose.foundation:foundation",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.html.core",
        coords: "org.jetbrains.compose.html:html-core",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.html.svg",
        coords: "org.jetbrains.compose.html:html-svg",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.html.testUtils",
        coords: "org.jetbrains.compose.html:html-test-utils",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.material",
        coords: "org.jetbrains.compose.material:material",
        version_feature: CMP,
    },
    // 1.9.0–1.13.0 区间官方按发布信息派生独立版本；此处直接用 compose.version。
    BuiltinCoord {
        alias: "compose.material3",
        coords: "org.jetbrains.compose.material:material3",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.materialIconsCore",
        coords: "org.jetbrains.compose.material:material-icons-core",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.materialIconsExtended",
        coords: "org.jetbrains.compose.material:material-icons-extended",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.preview",
        coords: "org.jetbrains.compose.ui:ui-tooling-preview",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.runtime",
        coords: "org.jetbrains.compose.runtime:runtime",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.runtimeSaveable",
        coords: "org.jetbrains.compose.runtime:runtime-saveable",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.ui",
        coords: "org.jetbrains.compose.ui:ui",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.uiBackHandler",
        coords: "org.jetbrains.compose.ui:ui-backhandler",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.uiTest",
        coords: "org.jetbrains.compose.ui:ui-test",
        version_feature: CMP,
    },
    BuiltinCoord {
        alias: "compose.uiTooling",
        coords: "org.jetbrains.compose.ui:ui-tooling",
        version_feature: CMP,
    },
    // hotReload 版本独立于 compose.version（compose.experimental.hotReload.version）。
    BuiltinCoord {
        alias: "compose.hotReload.runtimeApi",
        coords: "org.jetbrains.compose.hot-reload:hot-reload-runtime-api",
        version_feature: HR,
    },
    BuiltinCoord {
        alias: "ktor.bom",
        coords: "io.ktor:ktor-bom",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.auth",
        coords: "io.ktor:ktor-auth",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.auth.jwt",
        coords: "io.ktor:ktor-auth-jwt",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.auth.ldap",
        coords: "io.ktor:ktor-auth-ldap",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.freemarker",
        coords: "io.ktor:ktor-freemarker",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.html.builder",
        coords: "io.ktor:ktor-html-builder",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.http",
        coords: "io.ktor:ktor-http",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.http.cio",
        coords: "io.ktor:ktor-http-cio",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.locations",
        coords: "io.ktor:ktor-locations",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.mustache",
        coords: "io.ktor:ktor-mustache",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.pebble",
        coords: "io.ktor:ktor-pebble",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.auth",
        coords: "io.ktor:ktor-server-auth",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.auth.jwt",
        coords: "io.ktor:ktor-server-auth-jwt",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.auth.ldap",
        coords: "io.ktor:ktor-server-auth-ldap",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.autoHeadResponse",
        coords: "io.ktor:ktor-server-auto-head-response",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.bodyLimit",
        coords: "io.ktor:ktor-server-body-limit",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.callId",
        coords: "io.ktor:ktor-server-call-id",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.callLogging",
        coords: "io.ktor:ktor-server-call-logging",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.cachingHeaders",
        coords: "io.ktor:ktor-server-caching-headers",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.cio",
        coords: "io.ktor:ktor-server-cio",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.compression",
        coords: "io.ktor:ktor-server-compression",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.conditionalHeaders",
        coords: "io.ktor:ktor-server-conditional-headers",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.config.yaml",
        coords: "io.ktor:ktor-server-config-yaml",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.contentNegotiation",
        coords: "io.ktor:ktor-server-content-negotiation",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.core",
        coords: "io.ktor:ktor-server-core",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.cors",
        coords: "io.ktor:ktor-server-cors",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.csrf",
        coords: "io.ktor:ktor-server-csrf",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.dataConversion",
        coords: "io.ktor:ktor-server-data-conversion",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.defaultHeaders",
        coords: "io.ktor:ktor-server-default-headers",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.doubleReceive",
        coords: "io.ktor:ktor-server-double-receive",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.forwardedHeader",
        coords: "io.ktor:ktor-server-forwarded-header",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.freemarker",
        coords: "io.ktor:ktor-server-freemarker",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.hsts",
        coords: "io.ktor:ktor-server-hsts",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.htmlBuilder",
        coords: "io.ktor:ktor-server-html-builder",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.httpRedirect",
        coords: "io.ktor:ktor-server-http-redirect",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.i18n",
        coords: "io.ktor:ktor-server-i18n",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.jetty",
        coords: "io.ktor:ktor-server-jetty-jakarta",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.jetty.legacy",
        coords: "io.ktor:ktor-server-jetty",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.jte",
        coords: "io.ktor:ktor-server-jte",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.locations",
        coords: "io.ktor:ktor-server-locations",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.methodOverride",
        coords: "io.ktor:ktor-server-method-override",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.metrics",
        coords: "io.ktor:ktor-server-metrics",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.metrics.micrometer",
        coords: "io.ktor:ktor-server-metrics-micrometer",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.mustache",
        coords: "io.ktor:ktor-server-mustache",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.netty",
        coords: "io.ktor:ktor-server-netty",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.openapi",
        coords: "io.ktor:ktor-server-openapi",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.partialContent",
        coords: "io.ktor:ktor-server-partial-content",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.pebble",
        coords: "io.ktor:ktor-server-pebble",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.plugins",
        coords: "io.ktor:ktor-server-plugins",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.rateLimit",
        coords: "io.ktor:ktor-server-rate-limit",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.requestValidation",
        coords: "io.ktor:ktor-server-request-validation",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.resources",
        coords: "io.ktor:ktor-server-resources",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.servlet",
        coords: "io.ktor:ktor-server-servlet-jakarta",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.servlet.legacy",
        coords: "io.ktor:ktor-server-servlet",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.sessions",
        coords: "io.ktor:ktor-server-sessions",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.sse",
        coords: "io.ktor:ktor-server-sse",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.statusPages",
        coords: "io.ktor:ktor-server-status-pages",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.swagger",
        coords: "io.ktor:ktor-server-swagger",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.testHost",
        coords: "io.ktor:ktor-server-test-host",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.thymeleaf",
        coords: "io.ktor:ktor-server-thymeleaf",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.tomcat",
        coords: "io.ktor:ktor-server-tomcat-jakarta",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.tomcat.legacy",
        coords: "io.ktor:ktor-server-tomcat",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.velocity",
        coords: "io.ktor:ktor-server-velocity",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.webjars",
        coords: "io.ktor:ktor-server-webjars",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.server.websockets",
        coords: "io.ktor:ktor-server-websockets",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.thymeleaf",
        coords: "io.ktor:ktor-thymeleaf",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.velocity",
        coords: "io.ktor:ktor-velocity",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.webjars",
        coords: "io.ktor:ktor-webjars",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.websockets",
        coords: "io.ktor:ktor-websockets",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client",
        coords: "io.ktor:ktor-client",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.apache",
        coords: "io.ktor:ktor-client-apache",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.apache5",
        coords: "io.ktor:ktor-client-apache5",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.auth",
        coords: "io.ktor:ktor-client-auth",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.authBasic",
        coords: "io.ktor:ktor-client-auth-basic",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.callId",
        coords: "io.ktor:ktor-client-call-id",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.cio",
        coords: "io.ktor:ktor-client-cio",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.contentNegotiation",
        coords: "io.ktor:ktor-client-content-negotiation",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.core",
        coords: "io.ktor:ktor-client-core",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.darwin",
        coords: "io.ktor:ktor-client-darwin",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.encoding",
        coords: "io.ktor:ktor-client-encoding",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.features",
        coords: "io.ktor:ktor-client-features",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.gson",
        coords: "io.ktor:ktor-client-gson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.jackson",
        coords: "io.ktor:ktor-client-jackson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.java",
        coords: "io.ktor:ktor-client-java",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.jetty",
        coords: "io.ktor:ktor-client-jetty",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.jetty.legacy",
        coords: "io.ktor:ktor-client-jetty",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.json",
        coords: "io.ktor:ktor-client-json",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.logging",
        coords: "io.ktor:ktor-client-logging",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.mock",
        coords: "io.ktor:ktor-client-mock",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.okhttp",
        coords: "io.ktor:ktor-client-okhttp",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.plugins",
        coords: "io.ktor:ktor-client-plugins",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.resources",
        coords: "io.ktor:ktor-client-resources",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.serialization",
        coords: "io.ktor:ktor-client-serialization",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.websocket",
        coords: "io.ktor:ktor-client-websocket",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.websockets",
        coords: "io.ktor:ktor-client-websockets",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.client.winhttp",
        coords: "io.ktor:ktor-client-winhttp",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.callId",
        coords: "io.ktor:ktor-call-id",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.events",
        coords: "io.ktor:ktor-events",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.features",
        coords: "io.ktor:ktor-features",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.gson",
        coords: "io.ktor:ktor-gson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.io",
        coords: "io.ktor:ktor-io",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.jackson",
        coords: "io.ktor:ktor-jackson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.metrics",
        coords: "io.ktor:ktor-metrics",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.metrics.micrometer",
        coords: "io.ktor:ktor-metrics-micrometer",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.network",
        coords: "io.ktor:ktor-network",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.network.tls",
        coords: "io.ktor:ktor-network-tls",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.network.tls.certificates",
        coords: "io.ktor:ktor-network-tls-certificates",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.resources",
        coords: "io.ktor:ktor-resources",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization",
        coords: "io.ktor:ktor-serialization",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.gson",
        coords: "io.ktor:ktor-serialization-gson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.jackson",
        coords: "io.ktor:ktor-serialization-jackson",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.kotlinx",
        coords: "io.ktor:ktor-serialization-kotlinx",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.kotlinx.cbor",
        coords: "io.ktor:ktor-serialization-kotlinx-cbor",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.kotlinx.json",
        coords: "io.ktor:ktor-serialization-kotlinx-json",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.kotlinx.protobuf",
        coords: "io.ktor:ktor-serialization-kotlinx-protobuf",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.serialization.kotlinx.xml",
        coords: "io.ktor:ktor-serialization-kotlinx-xml",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.sse",
        coords: "io.ktor:ktor-sse",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.utils",
        coords: "io.ktor:ktor-utils",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "ktor.websockets.serialization",
        coords: "io.ktor:ktor-websocket-serialization",
        version_feature: KTOR,
    },
    BuiltinCoord {
        alias: "spring.boot",
        coords: "org.springframework.boot:spring-boot",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.actuator",
        coords: "org.springframework.boot:spring-boot-actuator",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.actuator.autoconfigure",
        coords: "org.springframework.boot:spring-boot-actuator-autoconfigure",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.autoconfigure",
        coords: "org.springframework.boot:spring-boot-autoconfigure",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.autoconfigure.processor",
        coords: "org.springframework.boot:spring-boot-autoconfigure-processor",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.buildpack.platform",
        coords: "org.springframework.boot:spring-boot-buildpack-platform",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.configuration.metadata",
        coords: "org.springframework.boot:spring-boot-configuration-metadata",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.configuration.processor",
        coords: "org.springframework.boot:spring-boot-configuration-processor",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.devtools",
        coords: "org.springframework.boot:spring-boot-devtools",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.docker.compose",
        coords: "org.springframework.boot:spring-boot-docker-compose",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.jarmode.tools",
        coords: "org.springframework.boot:spring-boot-jarmode-tools",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.loader",
        coords: "org.springframework.boot:spring-boot-loader",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.loader.classic",
        coords: "org.springframework.boot:spring-boot-loader-classic",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.loader.tools",
        coords: "org.springframework.boot:spring-boot-loader-tools",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.properties.migrator",
        coords: "org.springframework.boot:spring-boot-properties-migrator",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter",
        coords: "org.springframework.boot:spring-boot-starter",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.activemq",
        coords: "org.springframework.boot:spring-boot-starter-activemq",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.actuator",
        coords: "org.springframework.boot:spring-boot-starter-actuator",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.amqp",
        coords: "org.springframework.boot:spring-boot-starter-amqp",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.aop",
        coords: "org.springframework.boot:spring-boot-starter-aop",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.artemis",
        coords: "org.springframework.boot:spring-boot-starter-artemis",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.batch",
        coords: "org.springframework.boot:spring-boot-starter-batch",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.cache",
        coords: "org.springframework.boot:spring-boot-starter-cache",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.cassandra",
        coords: "org.springframework.boot:spring-boot-starter-data-cassandra",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.cassandra.reactive",
        coords: "org.springframework.boot:spring-boot-starter-data-cassandra-reactive",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.couchbase",
        coords: "org.springframework.boot:spring-boot-starter-data-couchbase",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.couchbase.reactive",
        coords: "org.springframework.boot:spring-boot-starter-data-couchbase-reactive",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.elasticsearch",
        coords: "org.springframework.boot:spring-boot-starter-data-elasticsearch",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.jdbc",
        coords: "org.springframework.boot:spring-boot-starter-data-jdbc",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.jpa",
        coords: "org.springframework.boot:spring-boot-starter-data-jpa",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.ldap",
        coords: "org.springframework.boot:spring-boot-starter-data-ldap",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.mongodb",
        coords: "org.springframework.boot:spring-boot-starter-data-mongodb",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.mongodb.reactive",
        coords: "org.springframework.boot:spring-boot-starter-data-mongodb-reactive",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.neo4j",
        coords: "org.springframework.boot:spring-boot-starter-data-neo4j",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.r2dbc",
        coords: "org.springframework.boot:spring-boot-starter-data-r2dbc",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.redis",
        coords: "org.springframework.boot:spring-boot-starter-data-redis",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.redis.reactive",
        coords: "org.springframework.boot:spring-boot-starter-data-redis-reactive",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.data.rest",
        coords: "org.springframework.boot:spring-boot-starter-data-rest",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.freemarker",
        coords: "org.springframework.boot:spring-boot-starter-freemarker",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.graphql",
        coords: "org.springframework.boot:spring-boot-starter-graphql",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.groovy.templates",
        coords: "org.springframework.boot:spring-boot-starter-groovy-templates",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.hateoas",
        coords: "org.springframework.boot:spring-boot-starter-hateoas",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.integration",
        coords: "org.springframework.boot:spring-boot-starter-integration",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.jdbc",
        coords: "org.springframework.boot:spring-boot-starter-jdbc",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.jersey",
        coords: "org.springframework.boot:spring-boot-starter-jersey",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.jetty",
        coords: "org.springframework.boot:spring-boot-starter-jetty",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.jooq",
        coords: "org.springframework.boot:spring-boot-starter-jooq",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.json",
        coords: "org.springframework.boot:spring-boot-starter-json",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.log4j2",
        coords: "org.springframework.boot:spring-boot-starter-log4j2",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.logging",
        coords: "org.springframework.boot:spring-boot-starter-logging",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.mail",
        coords: "org.springframework.boot:spring-boot-starter-mail",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.mustache",
        coords: "org.springframework.boot:spring-boot-starter-mustache",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.oauth2.authorization.server",
        coords: "org.springframework.boot:spring-boot-starter-oauth2-authorization-server",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.oauth2.client",
        coords: "org.springframework.boot:spring-boot-starter-oauth2-client",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.oauth2.resource.server",
        coords: "org.springframework.boot:spring-boot-starter-oauth2-resource-server",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.pulsar",
        coords: "org.springframework.boot:spring-boot-starter-pulsar",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.pulsar.reactive",
        coords: "org.springframework.boot:spring-boot-starter-pulsar-reactive",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.quartz",
        coords: "org.springframework.boot:spring-boot-starter-quartz",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.reactor.netty",
        coords: "org.springframework.boot:spring-boot-starter-reactor-netty",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.rsocket",
        coords: "org.springframework.boot:spring-boot-starter-rsocket",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.security",
        coords: "org.springframework.boot:spring-boot-starter-security",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.test",
        coords: "org.springframework.boot:spring-boot-starter-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.test.data.jpa",
        coords: "org.springframework.boot:spring-boot-starter-data-jpa-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.test.jdbc",
        coords: "org.springframework.boot:spring-boot-starter-jdbc-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.test.restclient",
        coords: "org.springframework.boot:spring-boot-starter-restclient-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.test.webmvc",
        coords: "org.springframework.boot:spring-boot-starter-webmvc-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.thymeleaf",
        coords: "org.springframework.boot:spring-boot-starter-thymeleaf",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.tomcat",
        coords: "org.springframework.boot:spring-boot-starter-tomcat",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.undertow",
        coords: "org.springframework.boot:spring-boot-starter-undertow",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.validation",
        coords: "org.springframework.boot:spring-boot-starter-validation",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.web",
        coords: "org.springframework.boot:spring-boot-starter-web",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.web.services",
        coords: "org.springframework.boot:spring-boot-starter-web-services",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.webflux",
        coords: "org.springframework.boot:spring-boot-starter-webflux",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.webmvc",
        coords: "org.springframework.boot:spring-boot-starter-webmvc",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.starter.websocket",
        coords: "org.springframework.boot:spring-boot-starter-websocket",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.test",
        coords: "org.springframework.boot:spring-boot-test",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.test.autoconfigure",
        coords: "org.springframework.boot:spring-boot-test-autoconfigure",
        version_feature: SB,
    },
    BuiltinCoord {
        alias: "spring.boot.testcontainers",
        coords: "org.springframework.boot:spring-boot-testcontainers",
        version_feature: SB,
    },
];

/// 内置别名解析值：`group:module:version`。版本取自 `version_of`（调用方
/// 按本表的 version_feature 求值）；版本解析不到时返回不带版本的
/// `group:module`（hover 仍可提示归属）。坐标表未收录的别名 → None。
pub fn builtin_gav(alias: &str, version_of: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let c = BUILTIN_COORDS.iter().find(|c| c.alias == alias)?;
    // materialIcons 两条有 compose < 1.8.0 的存在性门控（catalog_data.rs
    // version_rule）——版本不满足时该别名不存在，hover 不显示。
    let rule = crate::catalog_data::BUILTIN_ALIASES
        .iter()
        .find(|a| a.name == alias)
        .and_then(|a| a.version_rule);
    if let Some((feature, op, bound)) = rule {
        if op == "<"
            && !matches!(
                version_of(feature).and_then(|v| crate::completion::version_lt(&v, bound)),
                Some(true)
            )
        {
            return None;
        }
    }
    // 含 `{hostArch}` 占位的坐标（currentOs）原样展示：官方按运行主机拼尾段，
    // wasm 插件无宿主主机信息 API。
    // material3 特例：官方 `composeMaterial3VersionForCMPVersion`（libraries-
    // amper org.jetbrains.amper.frontend.catalogs.CatalogKt.kt:50-114，
    // Apache-2.0）在 CMP 1.9.0–1.13.0 区间按发布信息派生独立 material3 版本；
    // 判定链逐字对齐，Some(derived) 取派生值，None = 对齐 compose 版本。
    Some(match version_of(c.version_feature) {
        Some(v) => {
            let v = if c.alias == "compose.material3" {
                match material3_version_for_cmp(&v) {
                    Some(derived) => derived.to_string(),
                    None => v,
                }
            } else {
                v
            };
            format!("{}:{v}", c.coords)
        }
        None => c.coords.to_string(),
    })
}

/// CMP → material3 版本派生：官方 `composeMaterial3VersionForCMPVersion`
/// 逐字对齐（if 链顺序、比较锚点、固定派生值均与官方一致）。返回
/// `Some(固定值)` = 派生独立版本；`None` = material3 对齐 compose 版本。
fn material3_version_for_cmp(compose: &str) -> Option<&'static str> {
    if cmp_maven_ge(compose, "1.13.0-beta01") {
        None // alignedWithComposeVersion
    } else if compose.contains("alpha") {
        None // alignedWithComposeVersion
    } else if cmp_maven_ge(compose, "1.12.0") {
        Some("1.12.0-alpha03") // derivedFromComposeVersion
    } else if cmp_maven_ge(compose, "1.11.0") {
        Some("1.11.0-alpha07")
    } else if cmp_maven_ge(compose, "1.10.0-beta02") {
        Some("1.10.0-alpha05")
    } else if compose == "1.10.0-beta01" {
        Some("1.10.0-alpha04")
    } else if compose == "1.9.3" {
        Some("1.9.0")
    } else if compose == "1.9.2" {
        Some("1.9.0")
    } else if compose == "1.9.1" {
        Some("1.9.0")
    } else if compose == "1.9.0" {
        Some("1.8.2")
    } else {
        None // alignedWithComposeVersion
    }
}

/// Maven `ComparableVersion` 的受限复刻：解析 `(数字段, qualifier)` 并给出
/// `>= bound` 判定。qualifier rank（官方 ComparableVersion 顺序的子集）：
/// dev < alpha/a < beta/b < milestone/m < rc/cr < snapshot < release(无
/// qualifier) < sp < 未知。qualifier 尾部数字参与比较（beta01 < beta02）。
/// 受限域声明：material3 判定链的锚点均为 `1.x.0[-betaNN]` 形态，本实现
/// 不追求完整 ComparableVersion（hyphen 分段、build号等边缘形态不在域内）。
fn cmp_maven_ge(value: &str, bound: &str) -> bool {
    fn parse(s: &str) -> Option<(Vec<u32>, (u8, u32))> {
        fn rank(q: &str) -> u8 {
            match q {
                "dev" => 0,
                "alpha" | "a" => 1,
                "beta" | "b" => 2,
                "milestone" | "m" => 3,
                "rc" | "cr" => 4,
                "snapshot" => 5,
                "sp" => 7,
                _ => 8, // 未知 qualifier 排 release 之后（Maven 同向）。
            }
        }
        let mut nums = Vec::new();
        let mut qual: (u8, u32) = (6, 0); // 无 qualifier = release。
        for seg in s.split(['.', '-']) {
            if seg.is_empty() {
                continue;
            }
            let letters: String = seg
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            let digits: String = seg
                .chars()
                .skip_while(|c| c.is_ascii_alphabetic())
                .collect();
            if letters.is_empty() {
                nums.push(digits.parse::<u32>().ok()?);
            } else if digits.is_empty() {
                qual = (rank(&letters.to_ascii_lowercase()), 0);
            } else {
                qual = (
                    rank(&letters.to_ascii_lowercase()),
                    digits.parse::<u32>().unwrap_or(0),
                );
            }
        }
        if nums.is_empty() {
            return None;
        }
        Some((nums, qual))
    }
    let (Some((na, qa)), Some((nb, qb))) = (parse(value), parse(bound)) else {
        return false;
    };
    for i in 0..na.len().max(nb.len()) {
        let x = na.get(i).copied().unwrap_or(0);
        let y = nb.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    qa >= qb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_uitooling_resolves_with_version() {
        let version_of = |f: &str| (f == "compose").then(|| "1.7.0".to_string());
        let gav = builtin_gav("compose.uiTooling", &version_of).expect("gav");
        assert_eq!(gav, "org.jetbrains.compose.ui:ui-tooling:1.7.0");
    }

    #[test]
    fn ungated_kotlin_alias_uses_kotlin_version() {
        let version_of = |f: &str| (f == "kotlin").then(|| "2.1.0".to_string());
        assert_eq!(
            builtin_gav("kotlin.test", &version_of).as_deref(),
            Some("org.jetbrains.kotlin:kotlin-test:2.1.0")
        );
    }

    #[test]
    fn hot_reload_uses_experimental_version() {
        let version_of =
            |f: &str| (f == "compose.experimental.hotReload").then(|| "0.10.1".to_string());
        assert_eq!(
            builtin_gav("compose.hotReload.runtimeApi", &version_of).as_deref(),
            Some("org.jetbrains.compose.hot-reload:hot-reload-runtime-api:0.10.1")
        );
    }

    #[test]
    fn material_icons_hidden_when_compose_ge_180() {
        let at_bound = |f: &str| (f == "compose").then(|| "1.8.0".to_string());
        assert!(builtin_gav("compose.materialIconsCore", &at_bound).is_none());
        let older = |f: &str| (f == "compose").then(|| "1.7.0".to_string());
        assert!(builtin_gav("compose.materialIconsCore", &older).is_some());
    }

    #[test]
    fn missing_version_still_shows_coords() {
        let no_version = |_: &str| None;
        assert_eq!(
            builtin_gav("compose.ui", &no_version).as_deref(),
            Some("org.jetbrains.compose.ui:ui")
        );
    }

    #[test]
    fn unknown_alias_none() {
        let no_version = |_: &str| None;
        assert!(builtin_gav("libs.something.else", &no_version).is_none());
        assert!(builtin_gav("", &no_version).is_none());
    }

    #[test]
    fn current_os_keeps_host_placeholder() {
        let version_of = |f: &str| (f == "compose").then(|| "1.7.0".to_string());
        assert_eq!(
            builtin_gav("compose.desktop.currentOs", &version_of).as_deref(),
            Some("org.jetbrains.compose.desktop:desktop-jvm-{hostArch}:1.7.0")
        );
    }

    #[test]
    fn coords_table_covers_all_builtin_aliases() {
        // 一致性冒烟：BUILTIN_ALIASES 的每一条都有坐标条目（两表以 alias
        // 关联；缺条 → hover 降级仅别名，但表完整性应在测试期暴露）。
        let missing: Vec<&str> = crate::catalog_data::BUILTIN_ALIASES
            .iter()
            .filter(|a| !BUILTIN_COORDS.iter().any(|c| c.alias == a.name))
            .map(|a| a.name)
            .collect();
        assert!(missing.is_empty(), "coords 表缺条: {missing:?}");
    }

    // ------------------------------------------------------------------
    // material3 派生链（官方 composeMaterial3VersionForCMPVersion 逐字对齐，
    // 锚点与分支顺序即官方 catalogs/CatalogKt.kt:50-114）。
    // ------------------------------------------------------------------

    fn m3(compose: &str) -> String {
        let version_of = |f: &str| (f == "compose").then(|| compose.to_string());
        builtin_gav("compose.material3", &version_of).expect("material3 gav")
    }

    #[test]
    fn material3_aligned_when_ge_1_13_0_beta01() {
        // release > beta01，以及边界相等。
        assert_eq!(
            m3("1.15.0"),
            "org.jetbrains.compose.material:material3:1.15.0"
        );
        assert_eq!(
            m3("1.13.0"),
            "org.jetbrains.compose.material:material3:1.13.0"
        );
        assert_eq!(
            m3("1.13.0-beta01"),
            "org.jetbrains.compose.material:material3:1.13.0-beta01"
        );
    }

    #[test]
    fn material3_alpha_always_aligned() {
        assert_eq!(
            m3("1.12.0-alpha01"),
            "org.jetbrains.compose.material:material3:1.12.0-alpha01"
        );
        assert_eq!(
            m3("1.9.0-alpha02"),
            "org.jetbrains.compose.material:material3:1.9.0-alpha02"
        );
    }

    #[test]
    fn material3_derived_between_1_12_and_1_13() {
        assert_eq!(
            m3("1.12.9"),
            "org.jetbrains.compose.material:material3:1.12.0-alpha03"
        );
        assert_eq!(
            m3("1.12.0"),
            "org.jetbrains.compose.material:material3:1.12.0-alpha03"
        );
    }

    #[test]
    fn material3_derived_between_1_11_and_1_12() {
        assert_eq!(
            m3("1.11.0"),
            "org.jetbrains.compose.material:material3:1.11.0-alpha07"
        );
        assert_eq!(
            m3("1.11.5"),
            "org.jetbrains.compose.material:material3:1.11.0-alpha07"
        );
    }

    #[test]
    fn material3_derived_between_1_10_beta02_and_1_11() {
        // >= 1.10.0-beta02（含边界与 beta03 > beta02 的 qualifier 数字比较）。
        assert_eq!(
            m3("1.10.0-beta02"),
            "org.jetbrains.compose.material:material3:1.10.0-alpha05"
        );
        assert_eq!(
            m3("1.10.0-beta03"),
            "org.jetbrains.compose.material:material3:1.10.0-alpha05"
        );
        assert_eq!(
            m3("1.10.0"),
            "org.jetbrains.compose.material:material3:1.10.0-alpha05"
        );
    }

    #[test]
    fn material3_exact_1_10_0_beta01() {
        assert_eq!(
            m3("1.10.0-beta01"),
            "org.jetbrains.compose.material:material3:1.10.0-alpha04"
        );
    }

    #[test]
    fn material3_1_9_x_table() {
        assert_eq!(
            m3("1.9.3"),
            "org.jetbrains.compose.material:material3:1.9.0"
        );
        assert_eq!(
            m3("1.9.2"),
            "org.jetbrains.compose.material:material3:1.9.0"
        );
        assert_eq!(
            m3("1.9.1"),
            "org.jetbrains.compose.material:material3:1.9.0"
        );
        assert_eq!(
            m3("1.9.0"),
            "org.jetbrains.compose.material:material3:1.8.2"
        );
    }

    #[test]
    fn material3_below_1_9_non_alpha_aligned() {
        assert_eq!(
            m3("1.8.2"),
            "org.jetbrains.compose.material:material3:1.8.2"
        );
    }

    #[test]
    fn material3_missing_version_keeps_bare_coords() {
        let no_version = |_: &str| None;
        assert_eq!(
            builtin_gav("compose.material3", &no_version).as_deref(),
            Some("org.jetbrains.compose.material:material3")
        );
    }

    #[test]
    fn material3_other_aliases_unaffected() {
        // 同为 CMP 版本族的非 material3 别名不参与派生。
        let version_of = |f: &str| (f == "compose").then(|| "1.12.5".to_string());
        assert_eq!(
            builtin_gav("compose.foundation", &version_of).as_deref(),
            Some("org.jetbrains.compose.foundation:foundation:1.12.5")
        );
    }

    #[test]
    fn cmp_maven_ge_qualifier_boundaries() {
        // 受限比较器自身的关键语义：qualifier 数字、release > beta、
        // 相等（含 qualified 相等必须判 >= 成立——旧 version_lt 语义缺口）。
        assert!(cmp_maven_ge("1.13.0", "1.13.0-beta01"));
        assert!(cmp_maven_ge("1.13.0-beta01", "1.13.0-beta01"));
        assert!(!cmp_maven_ge("1.13.0-alpha09", "1.13.0-beta01"));
        assert!(cmp_maven_ge("1.10.0-beta03", "1.10.0-beta02"));
        assert!(!cmp_maven_ge("1.10.0-beta01", "1.10.0-beta02"));
        assert!(cmp_maven_ge("1.12.1", "1.12.0"));
        assert!(cmp_maven_ge("1.12.0", "1.12.0"));
        assert!(!cmp_maven_ge("1.11.9", "1.12.0"));
        // 数字段长度补零：1.13 == 1.13.0。
        assert!(cmp_maven_ge("1.13", "1.13.0"));
    }
}
