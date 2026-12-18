# Generate generators/kotlin-toolchain.toml from the official CLI template sources
# (GitHub JetBrains/kotlin-toolchain @v0.15.0, Apache-2.0) plus CLI 0.15.0 measured
# outputs (wrapper scripts, AGENTS.md, official .gitignore/.gitattributes).
#
# Data sources (kept out of the repository):
#   --templates-src: a checkout of JetBrains/kotlin-toolchain at the release tag
#     (sparse clone of sources/amper-project-templates/resources/templates is enough).
#   --ptx-dir: a directory of measured `kotlin new` outputs, one subdirectory per
#     combination (k-android, k-ios, k-desktop, k-web, k-server, k-default3, k-all,
#     k-ad, k-ws, t-jvm-cli, t-kmp-library, t-ktor-server, t-spring-boot), generated
#     with `kotlin new <dir> --project-id org.example.ptx --agent=other …` at the
#     CLI version the generator mirrors.
#   --out: the repository's generators/kotlin-toolchain.toml.
import argparse
import pathlib

ap = argparse.ArgumentParser()
ap.add_argument("--templates-src", required=True)
ap.add_argument("--ptx-dir", required=True)
ap.add_argument("--out", required=True)
args = ap.parse_args()

T = pathlib.Path(args.templates_src) / "sources/amper-project-templates/resources/templates"
PTX = pathlib.Path(args.ptx_dir)
OUT = pathlib.Path(args.out)

def content_of(p, subs=True):
    s = p.read_bytes().decode("utf-8")
    if "'''" in s:
        raise SystemExit(f"triple quote inside template: {p}")
    if "{{#" in s:
        raise SystemExit(f"conditional tag inside template source: {p}")
    if subs:
        s = s.replace("{{PROJECT_ID}}", "{{package}}").replace("{{PROJECT_NAME}}", "{{name}}")
        # module-name placeholders the CLI fills with fixed names; the app/
        # module dir prefix and the root path from an app module are the only
        # ones that vary with the server selection, so they become template
        # expressions (the same prefix rule the paths use).
        s = s.replace("{{IOS_APP_MODULE_NAME}}", "iosApp")
        s = s.replace("{{ANDROID_APP_MODULE_NAME}}", "androidApp")
        s = s.replace("{{DESKTOP_APP_MODULE_NAME}}", "desktopApp")
        s = s.replace("{{WEB_APP_MODULE_NAME}}", "webApp")
        s = s.replace("{{CORE_MODULE_NAME}}", "core")
        s = s.replace("{{SERVER_MODULE_NAME}}", "server")
        s = s.replace("{{APP_MODULE_DIR}}", "{{#if p-server}}app/{{/if}}")
        s = s.replace("{{SHARED_MODULE_NAME}}", "shared")
        s = s.replace("{{PROJECT_ROOT_FROM_APP_MODULE}}", "{{#if p-server}}../..{{/if}}{{#if p-server!=true}}..{{/if}}")
        # The host template engine renders unknown fields empty, so the web
        # template's literal `{{kotlin.scripts}}` anchor (the `kotlin add`
        # injection point) cannot be carried; the line stays empty.
        s = s.replace("{{kotlin.scripts}}", "")
    return s

def when_clause(when):
    """when = { template = "..." , field = "value" } (values may be lists)."""
    parts = []
    if isinstance(when, (list, tuple)):
        parts.append("template = [" + ", ".join(f'"{t}"' for t in when) + "]")
    elif isinstance(when, str):
        parts.append(f'template = "{when}"')
    return parts

def files_entry(path, when=None, content="", executable=False, extra_when=None):
    lines = ["[[files]]", f'path = "{path}"']
    parts = when_clause(when) if when else []
    for k, v in (extra_when or {}).items():
        if isinstance(v, (list, tuple)):
            parts.append(f'{k} = [' + ", ".join(f'"{x}"' for x in v) + ']')
        else:
            parts.append(f'{k} = "{v}"')
    if parts:
        lines.append("when = { " + ", ".join(parts) + " }")
    if executable:
        lines.append("executable = true")
    lines.append("content = '''")
    lines.append(content.rstrip("\n"))
    lines.append("'''")
    return "\n".join(lines) + "\n"

def files_entry_basic(path, content):
    """A [[files]] entry whose content uses a multiline basic string.

    The host parses generator TOMLs with the `toml` crate: literal CR bytes in
    any multiline string are normalized to LF (TOML 1.0), so a CRLF file such
    as the kotlin.bat wrapper cannot be carried in a `'''` literal. The basic
    string form expresses the carriage returns as \\r escapes, which survive
    parsing as U+000D; literal backslashes and quotes are escaped.
    """
    s = content.replace("\\", "\\\\").replace('"', '\\"').replace("\r", "\\r")
    lines = ["[[files]]", f'path = "{path}"', "executable = true", 'content = """', s.rstrip("\n"), '"""']
    return "\n".join(lines) + "\n"

sections = []

# ── header ──────────────────────────────────────────────────────────────
header = """# Kotlin Toolchain project generator (Welcome / File › New Project, API 1.24).
#
# Declared through [[contributes.projectGenerators]] in plugin.toml; the TOML
# schema is the host's built-in generators/*.toml format (ide-scaffold
# GeneratorDef). The wizard mirrors the official `kotlin` CLI 0.15.0
# interactive flow: five entry forms (the parameterized Compose Multiplatform
# application plus the four `--from-template` templates the CLI accepts) with
# per-platform checkboxes for the KMP application form (the same five targets
# the CLI's `--target-platform` accepts). The CLI is the only judge of what a
# valid skeleton is; template file contents come from the upstream
# JetBrains/kotlin-toolchain repository @v0.15.0 (Apache-2.0), and the wrapper
# scripts from measured CLI 0.15.0 output (pin 0.15.0-dev-4679).
#
# Deliberate deviations from the raw CLI output (kept as small as possible):
#  - the Android launcher density PNG/WebP icons and the iOS Assets.xcassets
#    icon PNGs are binary files a text-file generator cannot emit; every text
#    file (including the iOS Xcode project) is generated.
#  - `.mcp.json` is agent-specific and is not generated; AGENTS.md carries the
#    agent-neutral part the CLI writes (the Compose Hot Reload section appears
#    exactly when a desktop app module does, as in the CLI).
#  - `shared` is emitted for every KMP platform selection (the CLI drops it
#    for a server-only project); a server-only selection also produces an
#    empty shared platforms list. The wizard's hint steers server-only needs
#    to the Ktor template instead.
#  - the generated text files carry LF line endings (the host engine writes
#    content bytes as-is); the CLI writes CRLF on Windows and LF on
#    macOS/Linux. Only `kotlin.bat` is semantic CRLF (cmd requires it) and is
#    carried with \\r escapes.
#  - the .gitignore/.gitattributes pair follows the CLI's two variants
#    verbatim (the KMP application flow adds the Xcode ignore rules and
#    `*.png binary`); the CLI additionally runs `git init` for the KMP app
#    flow, which the declarative generator leaves to the user (and to the
#    host's "Create Git repository" checkbox).
#
# No [[requires]]/[[steps]]/[[after]]/[[remote-fields]]: creating the skeleton
# runs no program, so the generator adds zero capabilities.

id = "kotlin-toolchain"
name = "Kotlin (Toolchain)"
group = "Kotlin"
icon = "icons/brand-cutout.svg"
order = 1
description = "A Kotlin project using the Kotlin Toolchain layout (project.yaml / module.yaml / version catalog)."

[[fields]]
id = "template"
label = "Template:"
type = "choice"
options = [
  { value = "kmp-app", label = "Kotlin Multiplatform application" },
  { value = "jvm-cli", label = "JVM console application" },
  { value = "kmp-library", label = "Kotlin Multiplatform library" },
  { value = "ktor-server", label = "Ktor server application" },
  { value = "spring-boot-kotlin", label = "Spring Boot application (Kotlin)" },
]
default = "kmp-app"

[[fields]]
id = "jdk"
label = "JDK:"
type = "sdk"
sdk = "jdk"

[[fields]]
id = "package"
label = "Project id:"
type = "text"
pattern = '^[a-z][a-z0-9]*(\\.[a-z][a-z0-9]*)+$'
default = "org.example.{{name|lower}}"
visible = { template = "kmp-app" }
hint = "The project id is used as the Kotlin package, Android namespace and application id, and iOS bundle id. Changing it later requires updating source packages, source layout, and platform configuration, so choose carefully."

[[fields]]
id = "p-android"
label = "Android"
type = "checkbox"
default = "true"
visible = { template = "kmp-app" }
hint = "At least one platform must be selected; for a server-only project use the Ktor server application template."

[[fields]]
id = "p-ios"
label = "iOS"
type = "checkbox"
default = "true"
visible = { template = "kmp-app" }
hint = "At least one platform must be selected; for a server-only project use the Ktor server application template."

[[fields]]
id = "p-desktop"
label = "Desktop (fast UI development with Compose Hot Reload)"
type = "checkbox"
default = "true"
visible = { template = "kmp-app" }
hint = "At least one platform must be selected; for a server-only project use the Ktor server application template. Android/iOS apps are normally created with the desktop target as well: it runs the shared UI on the JVM with Compose Hot Reload, the only target that supports it."

[[fields]]
id = "p-web"
label = "Web (Wasm)"
type = "checkbox"
default = "false"
visible = { template = "kmp-app" }
hint = "At least one platform must be selected; for a server-only project use the Ktor server application template."

[[fields]]
id = "p-server"
label = "Server (Ktor)"
type = "checkbox"
default = "false"
visible = { template = "kmp-app" }
hint = "At least one platform must be selected; for a server-only project use the Ktor server application template."
"""
sections.append(header)

# ── always-present files (every form, exactly as the CLI emits them) ────
# The CLI emits two variants: the KMP application flow adds the Xcode ignore
# rules and `*.png binary` (its iOS assets); the four --from-template flows
# emit the plain pair. AGENTS.md likewise: the Compose Hot Reload section
# appears exactly when a desktop app module does.
sections.append("# ── CLI-generated root files, common to every form ──")
TEMPLATES4 = ["jvm-cli", "kmp-library", "ktor-server", "spring-boot-kotlin"]
sections.append(files_entry(".gitignore", "kmp-app", content_of(PTX / "k-android/.gitignore", subs=False)))
sections.append(files_entry(".gitignore", TEMPLATES4, content_of(PTX / "t-jvm-cli/.gitignore", subs=False)))
sections.append(files_entry(".gitattributes", "kmp-app", content_of(PTX / "k-android/.gitattributes", subs=False)))
sections.append(files_entry(".gitattributes", TEMPLATES4, content_of(PTX / "t-jvm-cli/.gitattributes", subs=False)))
sections.append(files_entry("kotlin", None, content_of(PTX / "k-android/kotlin", subs=False), executable=True))
sections.append(files_entry_basic("kotlin.bat", (PTX / "k-android/kotlin.bat").read_bytes().decode("utf-8")))

# AGENTS.md: base part always, Compose Hot Reload section only when a desktop
# app module exists (exactly the CLI rule for the AGENTS.md content).
base_agents = (PTX / "k-android/AGENTS.md").read_text(encoding="utf-8")
hot_agents = (PTX / "k-default3/AGENTS.md").read_text(encoding="utf-8")
marker = "## UI Development"
if marker not in hot_agents:
    raise SystemExit("Hot Reload section not found in k-default3 AGENTS.md")
hot_section = hot_agents[hot_agents.index(marker):].rstrip("\n")
base_head = base_agents.rstrip("\n")
# false branch: base_head + "\n" (exactly the CLI output without desktopApp);
# true branch: base_head + "\n\n" + hot_section + "\n" (the CLI output with one).
# The tag lines sit on their own so the engine swallows their newlines.
agents_content = base_head + "\n{{#if p-desktop}}\n\n" + hot_section + "\n{{/if}}"
sections.append(files_entry("AGENTS.md", None, agents_content))

# ── jvm-cli ─────────────────────────────────────────────────────────────
sections.append("# ════════════════════════ jvm-cli (JVM console application) ════════════════════════")
for rel in ["module.yaml", "src/main.kt", "src/World.kt", "test/WorldTest.kt"]:
    sections.append(files_entry(rel, "jvm-cli", content_of(T / "jvm-cli" / rel)))

# ── kmp-library ─────────────────────────────────────────────────────────
sections.append("# ════════════════════════ kmp-library (Kotlin Multiplatform library) ════════════════════════")
for rel in ["module.yaml", "src/World.kt", "src@android/World.kt", "src@ios/World.kt", "src@jvm/World.kt", "test/LibWorldTest.kt"]:
    sections.append(files_entry(rel, "kmp-library", content_of(T / "kotlin-multiplatform-library" / rel)))

# ── ktor-server ─────────────────────────────────────────────────────────
sections.append("# ════════════════════════ ktor-server (Ktor server application) ════════════════════════")
for rel in ["module.yaml", "resources/application.yaml", "resources/logback.xml", "src/Application.kt", "src/Routing.kt"]:
    sections.append(files_entry(rel, "ktor-server", content_of(T / "ktor-server" / rel)))

# ── spring-boot-kotlin ──────────────────────────────────────────────────
sections.append("# ════════════════════════ spring-boot-kotlin (Spring Boot application) ════════════════════════")
for rel in ["module.yaml", "src/org/jetbrains/amper/spring/Main.kt", "test/org/jetbrains/amper/spring/ExampleTest.kt"]:
    sections.append(files_entry(rel, "spring-boot-kotlin", content_of(T / "spring-boot-kotlin" / rel)))

# ── kmp-app (parameterized Compose Multiplatform application) ───────────
sections.append("# ════════════════════════ kmp-app (parameterized Compose Multiplatform application) ════════════════════════")
K = T / "kotlin-multiplatform-app"

# platform checkbox expression helpers
def ch(flag):
    return f"{{{{#if p-{flag}}}}}"

def ch_end():
    return "{{/if}}"

def first_item_chain(items, first_prefix=" "):
    """Items = [(flag, text)] in output order. Emits each item exactly once when
    its flag is true, as ", text" if any earlier item is selected, and as
    `first_prefix + text` when it is the first selected one (the README targets
    line keeps a space after "targeting"; the module.yaml platforms lists have
    no space after the bracket)."""
    out = []
    for i, (flag, text) in enumerate(items):
        preceding = [f for f, _ in items[:i]]
        # branch A: the current flag is true and each earlier flag is the first
        # selected one (each earlier flag selected -> ", text")
        parts = []
        for j, pf in enumerate(preceding):
            pre_false = "".join(f"{{{{#if p-{pf2}!=true}}}}" for pf2 in preceding[:j])
            pre_close = "{{/if}}" * j
            parts.append(f"{pre_false}{{{{#if p-{pf}}}}}, {text}{{{{/if}}}}{pre_close}")
        # branch B: current flag is true and no earlier flag is selected
        pre_false_all = "".join(f"{{{{#if p-{pf}!=true}}}}" for pf in preceding)
        pre_close_all = "{{/if}}" * len(preceding)
        parts.append(f"{pre_false_all}{first_prefix}{text}{pre_close_all}")
        out.append(f"{{{{#if p-{flag}}}}}" + "".join(parts) + "{{/if}}")
    return "".join(out)

# project.yaml: modules list in the CLI's sorted order, each module kept only
# when its target is selected; the app/ prefix appears only with a server.
mods = [
    ("p-android", "androidApp"),
    ("p-desktop", "desktopApp"),
    ("p-ios", "iosApp"),
    (None, "shared"),
    ("p-web", "webApp"),
    ("p-server", "core"),
    ("p-server", "server"),
]
proj_lines = ["modules:"]
for flag, mod in mods:
    prefix = "{{#if p-server}}app/{{/if}}" if mod not in ("core", "server") else ""
    if flag:
        proj_lines.append(f"{{{{#if {flag}}}}}  - {prefix}{mod}")
        proj_lines.append("{{/if}}")
    else:
        proj_lines.append(f"  - {prefix}{mod}")
sections.append(files_entry("project.yaml", "kmp-app", "\n".join(proj_lines) + "\n"))

sections.append(files_entry("libs.versions.toml", "kmp-app", content_of(K / "libs.versions.toml")))

# README.md — targets line with first-item handling, module bullets and the
# Running list follow the kept modules exactly as the CLI rewrites them.
DNAME = {
    "android": "Android",
    "ios": "iOS",
    "desktop": "Desktop (fast UI development with Compose Hot Reload)",
    "web": "Web (Wasm)",
    "server": "Server (Ktor)",
}
ORDER = ["android", "ios", "desktop", "web", "server"]

def targets_line():
    return first_item_chain([(f, DNAME[f]) for f in ORDER])

def running_line(flag, mod, label):
    # the body carries its own newline; the engine swallows the join newline
    # right after the inline {{/if}}, so the empty line before "### Testing"
    # survives exactly as the CLI emits it
    return f"{{{{#if p-{flag}}}}}- {label}: `./kotlin run -m {mod}`\n{{{{/if}}}}"

readme = []
readme.append("# Kotlin Multiplatform project")
readme.append("")
readme.append("This project is targeting" + targets_line() + ", built with")
readme.append("the [Kotlin Toolchain](https://kotlin-toolchain.org/latest/).")
readme.append("")
# bullets (in the template's original order)
readme.append("{{#if p-android}}- [/{{#if p-server}}app/{{/if}}androidApp](./{{#if p-server}}app/{{/if}}androidApp) contains the Android application.\n{{/if}}")
readme.append("{{#if p-desktop}}- [/{{#if p-server}}app/{{/if}}desktopApp](./{{#if p-server}}app/{{/if}}desktopApp) contains the desktop (JVM) application.\n{{/if}}")
readme.append("{{#if p-ios}}- [/{{#if p-server}}app/{{/if}}iosApp](./{{#if p-server}}app/{{/if}}iosApp) contains the iOS application.\n{{/if}}")
readme.append("- [/{{#if p-server}}app/{{/if}}shared](./{{#if p-server}}app/{{/if}}shared) holds the code shared across your applications — Compose UI,\n  business logic, and platform-specific implementations. [src](./{{#if p-server}}app/{{/if}}shared/src) is for common code; the\n  sibling `src@<platform>` folders (for example `src@android`) hold code compiled only for the platform named in the\n  folder.")
readme.append("{{#if p-web}}- [/{{#if p-server}}app/{{/if}}webApp](./{{#if p-server}}app/{{/if}}webApp) contains the web application, compiled to WebAssembly with Kotlin/Wasm.\n{{/if}}")
readme.append("{{#if p-server}}- [/core](./core) holds the code shared across the project.\n- [/server](./server) contains the Ktor server application.\n{{/if}}")
readme.append("")
readme.append("The `kotlin` (macOS/Linux) and `kotlin.bat` (Windows) scripts in the project root are self-bootstrapping wrappers for\nthe Kotlin Toolchain: they download the pinned toolchain version on first use, so no separate installation is required.\nBuild the whole project with `./kotlin build`.")
readme.append("")
readme.append("### Running")
readme.append("")
readme.append("Run each module from the command line:")
readme.append("")
readme.append(running_line("android", "androidApp", "Android app"))
readme.append(running_line("desktop", "desktopApp", "Desktop app"))
readme.append(running_line("ios", "iosApp", "iOS app"))
readme.append(running_line("web", "webApp", "Web app"))
readme.append(running_line("server", "server", "Server"))
readme.append("")
readme.append("### Testing")
readme.append("")
readme.append("Run the project's tests with `./kotlin test`, or `./kotlin test -m <module>` for a single module.")
readme.append("")
readme.append("---")
readme.append("")
readme.append("Learn more\nabout [Kotlin Multiplatform](https://www.jetbrains.com/help/kotlin-multiplatform-dev/get-started.html), [Kotlin Toolchain](https://kotlin-toolchain.org/latest/), [Compose Multiplatform](https://kotlinlang.org/compose-multiplatform/), [Kotlin/Wasm](https://kotl.in/wasm/), [Ktor](https://ktor.io/).")
sections.append(files_entry("README.md", "kmp-app", "\n".join(readme) + "\n"))

# shared module (always kept; the CLI keeps it when at least one UI target is
# selected — the wizard's hint asks for at least one platform, so `shared` is
# emitted unconditionally and its platforms list follows the selection).
shared_prefix = "{{#if p-server}}app/{{/if}}shared"

def platforms_expr():
    return first_item_chain([
        ("android", "android"),
        ("ios", "iosArm64, iosSimulatorArm64"),
        ("desktop", "jvm"),
        ("web", "wasmJs"),
    ], first_prefix="")

shared_module_yaml = (
    "product:\n"
    "  type: kmp/lib\n"
    f"  platforms: [{platforms_expr()}]\n"
    "\n"
    "dependencies:\n"
    "{{#if p-server}}  - //core\n"
    "{{/if}}  - $compose.runtime\n"
    "  - $compose.foundation\n"
    "  - $compose.material3\n"
    "  - $compose.ui\n"
    "  - $compose.components.resources\n"
    "  - $compose.preview\n"
    "  - $compose.hotReload.runtimeApi\n"
    "  - $libs.androidx.lifecycle.viewmodel.compose\n"
    "  - $libs.androidx.lifecycle.runtime.compose\n"
    "\n"
    "dependencies@android:\n"
    "  - $compose.uiTooling\n"
    "\n"
    "settings:\n"
    "  compose:\n"
    "    enabled: true\n"
    "    resources:\n"
    "      packageName: {{package}}.resources\n"
    "      # Generate public accessors so other modules (and previews) can use Res.*\n"
    "      exposedAccessors: true"
)
sections.append(files_entry(f"{shared_prefix}/module.yaml", "kmp-app", shared_module_yaml))

# shared sources (per-platform source sets conditioned on their target)
for rel, flag in [
    ("src/App.kt", None),
    ("src/Greeting.kt", None),
    ("src/Platform.kt", None),
    ("src@android/Platform.android.kt", "p-android"),
    ("src@ios/Platform.ios.kt", "p-ios"),
    ("src@jvm/Platform.jvm.kt", "p-desktop"),
    ("src@wasmJs/Platform.wasmJs.kt", "p-web"),
    ("test/PlatformTest.kt", None),
    ("test@android/PlatformAndroidTest.kt", "p-android"),
    ("test@ios/PlatformIosTest.kt", "p-ios"),
    ("test@jvm/PlatformJvmTest.kt", "p-desktop"),
    ("test@wasmJs/PlatformWasmJsTest.kt", "p-web"),
]:
    src = content_of(K / "app/shared" / rel)
    if rel == "src/Greeting.kt":
        src = (
            "package {{package}}\n\n"
            "class Greeting {\n"
            "    private val platform = getPlatform()\n"
            "\n"
            "    fun greet(): String {\n"
            "{{#if p-server}}        return sayHello(platform.name)\n"
            "{{/if}}{{#if p-server!=true}}        return \"Hello, ${platform.name}!\"\n"
            "{{/if}}    }\n"
            "}"
        )
    when = "kmp-app"
    path = f"{shared_prefix}/{rel}"
    if flag:
        sections.append(files_entry(path, when, src, extra_when={flag: "true"}))
    else:
        sections.append(files_entry(path, when, src))

# compose resource drawable (always)
sections.append(files_entry(f"{shared_prefix}/composeResources/drawable/compose-multiplatform.xml", "kmp-app", content_of(K / "app/shared/composeResources/drawable/compose-multiplatform.xml")))

# androidApp (text files only; the launcher density PNGs stay out)
for rel in [
    "module.yaml", "proguard-rules.pro",
    "res/drawable/ic_launcher_background.xml",
    "res/drawable-v24/ic_launcher_foreground.xml",
    "res/mipmap-anydpi-v26/ic_launcher.xml",
    "res/mipmap-anydpi-v26/ic_launcher_round.xml",
    "res/values/strings.xml",
    "src/AndroidManifest.xml", "src/MainActivity.kt",
]:
    sections.append(files_entry("{{#if p-server}}app/{{/if}}androidApp/" + rel, "kmp-app", content_of(K / "app/androidApp" / rel), extra_when={"p-android": "true"}))

# desktopApp
for rel in ["module.yaml", "resources/logback.xml", "src/main.kt"]:
    sections.append(files_entry("{{#if p-server}}app/{{/if}}desktopApp/" + rel, "kmp-app", content_of(K / "app/desktopApp" / rel), extra_when={"p-desktop": "true"}))

# iosApp (text files only; Assets.xcassets icon PNGs stay out)
for rel in [
    "module.yaml",
    "module.xcodeproj/project.pbxproj",
    "module.xcodeproj/xcshareddata/xcschemes/app.xcscheme",
    "src/Info.plist", "src/iosApp.swift", "src/ViewController.kt",
]:
    sections.append(files_entry("{{#if p-server}}app/{{/if}}iosApp/" + rel, "kmp-app", content_of(K / "app/iosApp" / rel), extra_when={"p-ios": "true"}))

# webApp
for rel in ["module.yaml", "resources/index.html", "resources/styles.css", "src/main.kt"]:
    sections.append(files_entry("{{#if p-server}}app/{{/if}}webApp/" + rel, "kmp-app", content_of(K / "app/webApp" / rel), extra_when={"p-web": "true"}))

# server
for rel in ["module.yaml", "resources/logback.xml", "src/Application.kt", "test/ApplicationTest.kt"]:
    sections.append(files_entry("server/" + rel, "kmp-app", content_of(K / "server" / rel), extra_when={"p-server": "true"}))

# core (only with the server target; platforms = the selected UI targets' shared
# platforms plus the server's [jvm], distinct, in the CLI's enumeration order —
# the trailing server jvm appears only when desktop is not selected, and is the
# first item when no UI target is selected either)
def core_platforms_expr():
    ui = platforms_expr()
    tail = ("{{#if p-desktop!=true}}"
            "{{#if p-android}}, jvm{{/if}}"
            "{{#if p-android!=true}}{{#if p-ios}}, jvm{{/if}}"
            "{{#if p-ios!=true}}{{#if p-web}}, jvm{{/if}}"
            "{{#if p-web!=true}}jvm{{/if}}"
            "{{/if}}{{/if}}"
            "{{/if}}")
    return ui + tail

core_module_yaml = (
    "product:\n"
    "  type: kmp/lib\n"
    f"  platforms: [{core_platforms_expr()}]"
)
sections.append(files_entry("core/module.yaml", "kmp-app", core_module_yaml, extra_when={"p-server": "true"}))
sections.append(files_entry("core/src/GreetingUtil.kt", "kmp-app", content_of(K / "core/src/GreetingUtil.kt"), extra_when={"p-server": "true"}))

# ── settings ────────────────────────────────────────────────────────────
sections.append("\n[settings.java]\njdk = \"{{jdk}}\"\n")

out = "\n".join(sections)
OUT.write_text(out, encoding="utf-8", newline="\n")
print(f"written {OUT} ({len(out)} chars, {out.count(chr(10))} lines, files entries: {out.count('[[files]]')})")
