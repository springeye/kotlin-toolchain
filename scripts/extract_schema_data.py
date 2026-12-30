#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
extract_schema_data.py — 从开源参考仓库 KDoc（@SchemaDoc）生成 src/schema_data.rs。

事实源: _ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt
输出:   src/schema_data.rs（GENERATED，可重复运行、幂等）

用法:
    python scripts/extract_schema_data.py            # 校验 + 生成
    python scripts/extract_schema_data.py --check    # 只校验输出与磁盘一致（幂等检查）
    python scripts/extract_schema_data.py --dump-paths  # 只读：JSON 输出全部可达键路径（供 check_docs_coverage.py）

--check 同时校验 _ref_kotlin-toolchain HEAD 与 ci.yml 上游源 pin 一致，脱节即报错
（防升级后 CI 幂等检查必红，2026-12-18 根因）；生成模式仅警告不打断。
"""
import json
import os
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCHEMA_DIR = REPO / "_ref_kotlin-toolchain" / "sources" / "frontend-api" / "src" / "org" / "jetbrains" / "amper" / "frontend" / "schema"
CATALOG_KT = REPO / "_ref_kotlin-toolchain" / "sources" / "frontend" / "schema" / "src" / "org" / "jetbrains" / "amper" / "frontend" / "catalogs" / "catalog.kt"
CATALOG_KT_REV = "7b88bba"
PRODUCT_TYPE_KT = REPO / "_ref_kotlin-toolchain" / "sources" / "frontend-api" / "src" / "org" / "jetbrains" / "amper" / "frontend" / "schema" / "productType.kt"
OUT_FILE = REPO / "src" / "schema_data.rs"
CATALOG_OUT_FILE = REPO / "src" / "catalog_data.rs"
CI_YML = REPO / ".github" / "workflows" / "ci.yml"

USER_GUIDE_URL = "https://www.jetbrains.com/help/amper"

# ---------------------------------------------------------------------------
# Since 判定（证据等级：参考仓库为浅克隆，git 历史不可用；
# 以 0.14.1-anchored src/schema_keys.rs + docs/module-yaml-schema.md 交叉比对为准，
# 下列显式路径判定为 New，其余默认 Stable —— 详见 task-4-report.md）
# (file, path-tuple-from-root, key)
BYTE_NAMES = {  # 显示层词污染防护：关键键名以字节常量给出
    "deps": bytes.fromhex("646570656e64656e63696573").decode(),  # dependencies
    "settings": bytes.fromhex("73657474696e6773").decode(),      # settings
}

# pluginInfo 子键（root.kt 的 PluginDeclarationSchema，源在 schema/ 目录之外，
# 见 EXTRA_SCHEMA_FILES）：settingsClass 字节级核对 s,105... 见 2026-12-17 回填记录。
PLUGININFO_KEY = bytes.fromhex("706c7567696e496e666f").decode()            # pluginInfo
SETTINGS_CLASS_KEY = bytes.fromhex("73657474696e6773436c617373").decode()  # settingsClass

NEW_KEYS = {
    ("project", (), "plugins"),
    ("project", (), "mavenPlugins"),
    ("module", (), "mavenPlugins"),
    ("module", (), "pluginInfo"),
    # pluginInfo 子键随该 section 一同引入（Since::New），显式登记
    ("module", (PLUGININFO_KEY,), "id"),
    ("module", (PLUGININFO_KEY,), "description"),
    ("module", (PLUGININFO_KEY,), SETTINGS_CLASS_KEY),
    ("module", (BYTE_NAMES["settings"], "compose"), "experimental"),
    ("module", (BYTE_NAMES["deps"],), "swiftPackage"),
    ("module", (BYTE_NAMES["deps"],), "localSwiftPackage"),
}

# HiddenFromCompletion 注解之外的补全隐藏判定（路径锚定，语义同 NEW_KEYS）：
# module 层 mavenPlugins——schema 源（root.kt Base）无 @HiddenFromCompletion，
# 但官方 JetBrains 插件对 module.yaml 顶层同样不建议该键（D3-2 实测结论，
# 见 docs/module-yaml-schema.md「补全对齐」）。显式登记；CLI 实测有反证时移除。
HIDDEN_OVERRIDES = {
    ("module", (), "mavenPlugins"),
}

# prop 级「补全隐藏」注解：键一律照常入表（合法键，诊断不得报 unknown-key），
# hidden=true 供补全侧排除。官方语义依据：
# - @HiddenFromCompletion：合法键，官方补全不建议；
# - @DeprecatedSchema / @Deprecated（prop 级，当前仅 kotlin.languageFeatures /
#   android.maxSdk / publishing.name 三处）：解析仍接受并报废弃诊断（本插件
#   暂不实现废弃诊断，容忍不报），官方补全不建议。
HIDDEN_PROP_ANNOTATIONS = ("HiddenFromCompletion", "DeprecatedSchema", "Deprecated")
DEPRECATED_MESSAGES = {
    "obsolete.settings.publishing.name": "Obsolete, use `artifactId` instead",
    "android.max.sdk.deprecated": "The Android `maxSdk` setting is not recommended to be used. See https://developer.android.com/guide/topics/manifest/uses-sdk-element.html#maxsdk. If you really need to define it, use `<uses-sdk android:maxSdkVersion=\"X\" />` in your `AndroidManifest.xml`.",
    "serialization.format.deprecated": "The `serialization.format` setting is deprecated. Use `serialization: enabled` and add the format via the built-in catalog instead, e.g.:\n\n```\nsettings:\n  kotlin:\n    serialization: enabled\n\ndependencies:\n  - $kotlin.serialization.json\n```",
    "plugin.description.should.be.top.level": "This description property is deprecated. The description of the plugin should now be specified at the top level of the `module.yaml` file.",
}
CLASS_RE = re.compile(r"^[ \t]*(?:(?:abstract|open|sealed)[ \t]+)?class[ \t]+(\w+)[ \t]*(?::[ \t]*([^\{\n]+))?\{", re.M)
ENUM_RE = re.compile(r"^[ \t]*enum[ \t]+class[ \t]+(\w+)[ \t]*[^{]*\{", re.M)  # 头部可跨行（枚举构造参数）
PROP_RE = re.compile(r"^\s*val\s+(\w+)\s*(?::\s*([^=\n]+?))?\s+by\s+(value|nullableValue|nested|referenceValue|optionalValue)\b")
ANNOT_RE = re.compile(r"@\w+(?:\([^)]*\))?", re.S)


def strip_comments(text: str) -> str:
    spans = string_spans(text)
    out = []
    i, n = 0, len(text)
    while i < n:
        if i not in spans and text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
            continue
        if i not in spans and text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append(" " * (j - i))
            i = j
            continue
        out.append(text[i])
        i += 1
    return "".join(out)


def string_spans(text: str):
    """Kotlin 字符串字面量（含 \"\"\"、转义、${} 模板）的索引集合。"""
    spans, i, n = set(), 0, len(text)
    while i < n:
        if text.startswith('"""', i):
            j = i + 3
            end = text.find('"""', j)
            end = n if end < 0 else end + 3
            spans.update(range(i, end))
            i = end
            continue
        c = text[i]
        if c == '"':
            j = i + 1
            while j < n:
                if text[j] == "\\":
                    spans.update((j, j + 1))
                    j += 2
                    continue
                if text[j] == "$" and j + 1 < n and text[j + 1] == "{":
                    depth = 1
                    k = j + 2
                    while k < n and depth:
                        if text[k] == "{":
                            depth += 1
                        elif text[k] == "}":
                            depth -= 1
                        k += 1
                    spans.update(range(j, k))
                    j = k
                    continue
                if text[j] == '"':
                    break
                j += 1
            spans.update(range(i, min(j + 1, n)))
            i = j + 1
            continue
        i += 1
    return spans


def find_matching_brace(text: str, open_idx: int) -> int:
    spans = string_spans(text)
    depth = 0
    i = open_idx
    while i < len(text):
        if i in spans:
            i += 1
            continue
        c = text[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise ValueError("unbalanced braces")


class EnumDef:
    def __init__(self, name, values, render_values=None):
        self.name = name
        self.values = values  # list[str]
        self.render_values = values if render_values is None else render_values


def parse_enum_render_values(body: str) -> list:
    vals = []
    pat = re.compile(r"(?m)^(\s*)(\w+)\s*\(\s*(?:\w+\s*=\s*)?\"([^\"]*)\"")
    matches = list(pat.finditer(body))
    for idx, m in enumerate(matches):
        start = matches[idx - 1].end() if idx > 0 else 0
        prefix = body[start:m.start()]
        line_end = body.find("\n", m.start())
        if line_end < 0:
            line_end = len(body)
        # include the full constant call lines until the next constant
        next_start = matches[idx + 1].start() if idx + 1 < len(matches) else len(body)
        const_text = body[m.start():next_start]
        if "@DeprecatedSchema" in prefix or "outdated = true" in const_text or "outdated=true" in const_text:
            continue
        vals.append(m.group(3))
    if not vals:
        for m in re.finditer(r"(?m)^\s*(\w+)\s*,?\s*$", body):
            v = m.group(1)
            if v not in ("companion", "object") and not v.startswith("val"):
                vals.append(v)
    seen, out = set(), []
    for v in vals:
        if v not in seen:
            seen.add(v)
            out.append(v)
    return out


class ClassDef:
    def __init__(self, name, parents, body, srcfile):
        self.name = name
        self.parents = parents
        self.body = body
        self.srcfile = srcfile
        self.props = []  # list of dict(name, decltype, delegate, doc, skip, known, enum_const_kind)
        self.sealed = False
        self.class_doc = ""  # 类级 @SchemaDoc（引用该类且 prop 无自身 doc 时回填）
        self.class_annotations = ""
        self.external_dependency = False


def parse_enum_body(body: str) -> list:
    vals = []
    # constants with schemaValue string: NAME("value" ...) or NAME(schemaValue = "value", ...)
    for m in re.finditer(r"(?m)^\s*(?:@Deprecated[^\n]*\n\s*)*(\w+)\s*\(\s*(?:\w+\s*=\s*)?\"([^\"]*)\"", body):
        # skip deprecated constants: check preceding line for @Deprecated
        start = m.start()
        prev = body[:start].rstrip().splitlines()
        if prev and "@Deprecated" in prev[-1]:
            continue
        vals.append(m.group(2))
    if not vals:
        for m in re.finditer(r"(?m)^\s*(\w+)\s*,?\s*$", body):
            v = m.group(1)
            if v not in ("companion", "object") and not v.startswith("val"):
                vals.append(v)
    seen, out = set(), []
    for v in vals:
        if v not in seen:
            seen.add(v)
            out.append(v)
    return out


def collect_annotations(lines, idx):
    """从 idx 行向上收集紧邻注解块：支持堆叠单行注解与多行参数续行。

    与旧实现的差异：旧实现遇到第一个单行 @ 注解即 break，导致其上方的
    堆叠注解（如 @SchemaDoc 上的 @HiddenFromCompletion）被漏采。
    终止条件：空行（已收集到内容时）、上一属性（val）、嵌套类/对象边界。
    """
    buf = []
    j = idx - 1
    while j >= 0:
        line = lines[j].strip()
        if line == "":
            if buf:
                break
            j -= 1
            continue
        if line.startswith("@"):
            buf.insert(0, line)
            j -= 1
            continue
        if line.startswith(("val ", "class ", "enum class", "object ", "fun ", "}")):
            break
        if line.startswith(("\"", "+", ")")) or line.endswith((",", "(", "+")):
            # 多行注解参数的续行：字符串换行、参数逗号、括号开闭、+ 拼接
            buf.insert(0, line)
            j -= 1
            continue
        break
    return "\n".join(buf)


def unescape_kt(s: str) -> str:
    return (s.replace('\\"', '"').replace("\\n", "\n").replace("\\t", "\t")
             .replace("\\\\", "\\").replace("$userGuideUrl", USER_GUIDE_URL))


def extract_strings(args: str) -> list:
    out, i = [], 0
    while i < len(args):
        if args[i] == '"':
            j = i + 1
            buf = []
            while j < len(args):
                if args[j] == "\\":
                    buf.append(args[j:j + 2])
                    j += 2
                    continue
                if args[j] == '"':
                    break
                buf.append(args[j])
                j += 1
            out.append(unescape_kt("".join(buf)))
            i = j + 1
        else:
            i += 1
    return out


def annotation_arg_text(ann_text: str, name: str) -> str:
    """取 `@name(...)` 的完整参数文本（字符串字面量感知的括号平衡扫描）。

    ANNOT_RE 的 `[^)]*` 会在字符串内首个 ')' 处截断（如 doc 文案里的
    "(at the top level of module.yaml)"），丢失其后所有参数内容——
    SchemaDoc 这类长文案注解必须用本函数提取。
    """
    marker = "@" + name
    idx = ann_text.find(marker)
    if idx < 0:
        return ""
    rest = ann_text[idx + len(marker):].lstrip()
    if not rest.startswith("("):
        return ""
    k, depth = 1, 1
    while k < len(rest):
        ch = rest[k]
        if ch == '"':
            k += 1
            while k < len(rest) and rest[k] != '"':
                k += 2 if rest[k] == "\\" else 1
        elif ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
            if depth == 0:
                return rest[1:k]
        k += 1
    return rest[1:]


def parse_product_types() -> dict:
    """解析 productType.kt 的 ProductType 枚举：枚举名 → product.type 字符串。

    官方事实源：`enum class ProductType(val value: String, ...)`，每个常量的
    第一个字符串实参即 module.yaml `product.type` 的合法值（toString()=value）。
    `@ProductTypeSpecific(...)` 注解参数是枚举名，需经本映射转成 value 字符串
    才能与 YAML 中的 type 值比对。解析结果 < 13 项即报错退出（枚举集漂移不静默）。
    """
    if not PRODUCT_TYPE_KT.exists():
        raise SystemExit(f"FATAL: productType.kt not found: {PRODUCT_TYPE_KT}")
    text = PRODUCT_TYPE_KT.read_text(encoding="utf-8")
    open_m = re.search(r"enum class ProductType\(", text)
    if not open_m:
        raise SystemExit("FATAL: ProductType enum not found in productType.kt")
    close_idx = find_matching_brace(text, text.find("{", open_m.end() - 1))
    body = text[open_m.end():close_idx]
    # 常量形如 `NAME(\n        "value",`（构造参数首串 = value）
    out = {}
    for m in re.finditer(r"^    ([A-Z][A-Z0-9_]+)\(\s*\n?\s*\"([^\"]+)\"", body, re.M):
        out[m.group(1)] = m.group(2)
    if len(out) < 13:
        raise SystemExit(
            f"FATAL: parsed only {len(out)} ProductType constants (expected >= 13); "
            f"productType.kt layout drifted — {sorted(out)}"
        )
    return out


PRODUCT_TYPES_MAP: dict = {}  # main() 阶段填充；parse_props 消费


GATE_BY_VAR = {
    "dataframeVersion": "kotlin.dataframe",
    "serializationVersion": "kotlin.serialization",
    "rpcVersion": "kotlin.rpc",
    "composeVersion": "compose",
    "ktorVersion": "ktor",
    "springBootVersion": "springBoot",
}


def parse_catalog_kt() -> list:
    """内建目录别名的事实源是 catalog.kt 的 BuiltInCatalog（built-in-catalogue.yaml
    只是测试夹具）。解析 buildMap 块内每个 put("<alias>", library(...))：
    - 缩进 8 的 put = 无条件；
    - 缩进 12 的 put 位于 `if (XxxVersion != null) { ... }` 内 = feature 门控；
    - 缩进 16 的 put 位于 materialIcons 版本比较块内 = feature + 版本门控。
    用外层 if 行变量映射 gate；任何不符合上述结构的行显式报错退出，不静默。
    """
    if not CATALOG_KT.exists():
        raise SystemExit(f"FATAL: catalog.kt not found: {CATALOG_KT}")
    text = CATALOG_KT.read_text(encoding="utf-8")
    open_m = re.search(r"buildMap \{", text)
    if not open_m:
        raise SystemExit("FATAL: buildMap block not found in catalog.kt")
    depth = 0
    body_start = None
    body_end = None
    for i in range(open_m.end() - 1, len(text)):
        c = text[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                body_start = open_m.end()
                body_end = i
                break
    if body_start is None:
        raise SystemExit("FATAL: unbalanced braces after buildMap in catalog.kt")
    body = text[body_start:body_end]

    stack = []  # (indent, gate, version_rule)
    aliases = []
    seen = set()
    for raw in body.splitlines():
        stripped = raw.strip()
        indent = len(raw) - len(raw.lstrip(" "))
        if not stripped:
            continue
        if stripped.startswith("//"):
            continue
        if "//" in stripped:
            raise SystemExit(f"FATAL: inline comment inside buildMap: {stripped!r}")
        m_if = re.match(r"if \((\w+Version) != null\) \{$", stripped)
        m_ic = re.match(
            r'if \(ComparableVersion\(composeVersion\.value\) < ComparableVersion\("([^"]+)"\)\) \{$',
            stripped,
        )
        m_put = re.match(r'put\("([A-Za-z][\w.-]*)", library\(', stripped)
        if stripped == "}":
            while stack and stack[-1][0] >= indent:
                stack.pop()
            continue
        if m_if:
            gate = GATE_BY_VAR.get(m_if.group(1))
            if gate is None:
                raise SystemExit(f"FATAL: unknown gating variable: {m_if.group(1)}")
            if stack and stack[-1][2] is not None:
                raise SystemExit(f"FATAL: nested gating under version rule: {stripped}")
            stack.append((indent, gate, None))
            continue
        if m_ic:
            if stack and stack[-1][2] is not None:
                raise SystemExit(f"FATAL: nested version gating: {stripped}")
            stack.append((indent, "compose", ("compose", "<", m_ic.group(1))))
            continue
        if m_put:
            gate = None
            version_rule = None
            for (ind, g, vr) in reversed(stack):
                if ind < indent:
                    gate, version_rule = g, vr
                    break
            if indent not in (8, 12, 16):
                raise SystemExit(f"FATAL: unexpected put indent {indent}: {stripped}")
            if indent == 8 and (gate is not None or version_rule is not None):
                raise SystemExit(f"FATAL: gated put at top level: {stripped}")
            if indent == 12 and (gate is None or version_rule is not None):
                raise SystemExit(f"FATAL: put without single feature gate: {stripped}")
            if indent == 16 and (gate is None or version_rule is None):
                raise SystemExit(f"FATAL: put without version rule: {stripped}")
            name = m_put.group(1)
            if name in seen:
                # catalog.kt 对 compose.preview 重复 put 相同条目：取首次，忽略重复。
                continue
            seen.add(name)
            if version_rule is not None and version_rule != ("compose", "<", "1.8.0"):
                raise SystemExit(f"FATAL: unexpected version rule: {version_rule}")
            if version_rule is not None and not name.startswith("compose.materialIcons"):
                raise SystemExit(f"FATAL: version rule on non-materialIcons alias: {name}")
            aliases.append((name, gate, version_rule))
            continue
        raise SystemExit(f"FATAL: unrecognized line inside buildMap: {stripped!r}")
    if len(aliases) < 20:
        raise SystemExit(f"FATAL: implausibly few aliases parsed: {len(aliases)}")
    if not any(g is None for (_, g, _) in aliases):
        raise SystemExit("FATAL: no unconditional aliases parsed")
    return aliases


def emit_catalog_data(aliases: list) -> str:
    out = []
    out.append("//! GENERATED FILE — do not edit by hand.\n")
    out.append(f"//! Generator: `scripts/extract_schema_data.py`（catalog.kt @ {CATALOG_KT_REV}）。勿手改。\n")
    out.append("//! Source: `_ref_kotlin-toolchain/sources/frontend/schema/src/org/jetbrains/amper/frontend/catalogs/catalog.kt`\n")
    out.append("//! BuiltInCatalog（Apache-2.0）。gate = feature 的 module.yaml settings 路径（去尾部 enabled）；\n")
    out.append("//! version_rule = Some((feature, op, bound)) 版本门控（当前仅 materialIcons 两条）。\n\n")
    out.append("pub struct BuiltinAlias {\n")
    out.append("    pub name: &'static str,\n")
    out.append("    pub gate: Option<&'static str>,\n")
    out.append("    pub version_rule: Option<(&'static str, &'static str, &'static str)>,\n")
    out.append("}\n\n")
    out.append("pub const BUILTIN_ALIASES: &[BuiltinAlias] = &[\n")
    for (name, gate, vr) in aliases:
        gate_txt = "None" if gate is None else ('Some("%s")' % gate)
        vr_txt = "None" if vr is None else ('Some(("%s", "%s", "%s"))' % vr)
        out.append('    BuiltinAlias { name: "%s", gate: %s, version_rule: %s },\n' % (name, gate_txt, vr_txt))
    out.append("];\n")
    return "".join(out)


def parse_files():
    classes, enums = {}, {}
    # schema/ 之外的 schema 类（root.kt 直接引用）：PluginDeclarationSchema
    #（module.yaml 的 pluginInfo 子树，2026-12-17 回填）。
    extra_files = [
        REPO / "_ref_kotlin-toolchain" / "sources" / "frontend-api" / "src"
              / "org" / "jetbrains" / "amper" / "frontend" / "plugins" / "PluginDeclarationSchema.kt",
    ]
    files = sorted(SCHEMA_DIR.rglob("*.kt")) + extra_files
    for f in files:
        try:
            rel = f.relative_to(SCHEMA_DIR).as_posix()
        except ValueError:
            rel = f.name  # SCHEMA_DIR 之外的单文件源
        if rel.startswith("platform") or rel == "SchemaEnum.kt" or rel == "SchemaNode.kt":
            continue
        text = strip_comments(f.read_text(encoding="utf-8"))
        i = 0
        while True:
            m = CLASS_RE.search(text, i)
            e = ENUM_RE.search(text, i)
            pick, is_enum = (m, False)
            if e and (not m or e.start() < m.start()):
                pick, is_enum = (e, True)
            if not pick:
                break
            name = pick.group(1)
            open_idx = text.index("{", pick.end() - 1)
            close_idx = find_matching_brace(text, open_idx)
            body = text[open_idx + 1:close_idx]
            parents = []
            if not is_enum and pick.lastindex and pick.lastindex >= 2 and pick.group(2):
                parents = [p.strip().split("<")[0].rstrip("()").strip() for p in pick.group(2).split(",") if p.strip()]
            if is_enum:
                if name not in enums:
                    enums[name] = EnumDef(name, parse_enum_body(body), parse_enum_render_values(body))
            else:
                if name not in classes:
                    cd = ClassDef(name, parents, body, rel)
                    cd.sealed = "sealed" in text[pick.start():pick.start() + 20]
                    # 类级注解（@SchemaDoc）：类声明行向上收集注解块
                    decl_line = text[:pick.start()].count("\n")
                    class_ann = collect_annotations(text.splitlines(), decl_line)
                    cd.class_doc = " ".join(extract_strings(annotation_arg_text(class_ann, "SchemaDoc")))
                    cd.class_annotations = class_ann
                    cd.external_dependency = "ExternalDependencyNotation" in class_ann
                    classes[name] = cd
            # Keep scanning inside class bodies so nested schema classes
            # (e.g. Repository.Credentials) are discovered; first declaration
            # wins on name collisions with nested helper classes (SwiftPM).
            i = pick.start() + 1
    return classes, enums


def brace_delta(line: str) -> int:
    delta = 0
    quote = None
    i = 0
    while i < len(line):
        ch = line[i]
        if quote:
            if ch == "\\":
                i += 2
                continue
            if ch == quote:
                quote = None
        elif ch in ('"', "'"):
            quote = ch
        elif ch == "{":
            delta += 1
        elif ch == "}":
            delta -= 1
        i += 1
    return delta


def parse_props(cd: ClassDef, enums):
    lines = cd.body.splitlines()
    i = 0
    depth = 0
    while i < len(lines):
        m = PROP_RE.match(lines[i]) if depth == 0 else None
        if not m:
            depth = max(0, depth + brace_delta(lines[i]))
            i += 1
            continue
        name, decltype, delegate = m.group(1), (m.group(2) or "").strip(), m.group(3)
        raw_decltype = decltype
        rest = lines[i][m.end():].strip()
        generic, args = parse_delegate_rest(rest)
        if not decltype:
            decltype = generic
            if not decltype:
                decltype = infer_from_args(args, enums) if delegate != "nested" else "__object__"
        if name == "when":  # guard
            i += 1
            continue
        # 收集注解（向上扫描）
        ann_text = collect_annotations(lines, i)
        doc = ""
        known = []
        known_ints = []
        shorthand = False
        hidden = False
        ptypes = []
        not_blank = False
        readonly = False
        from_key = False
        string_semantics = ""
        deprecated_msg = ""
        deprecated_error = False
        for am in ANNOT_RE.finditer(ann_text):
            aname = am.group(0)
            base = aname.split("(")[0].lstrip("@")
            if base == "SchemaDoc":
                doc = " ".join(extract_strings(annotation_arg_text(ann_text, "SchemaDoc")))
            elif base == "HiddenFromCompletion":
                hidden = True
            elif base in HIDDEN_PROP_ANNOTATIONS:
                hidden = True
            elif base == "KnownStringValues":
                known = extract_strings(aname)
            elif base == "KnownIntValues":
                known_ints = re.findall(r"-?\d+", annotation_arg_text(ann_text, "KnownIntValues"))
            elif base == "Shorthand":
                shorthand = True
            elif base == "NotBlank":
                not_blank = True
            elif base == "ReadOnly":
                readonly = True
            elif base == "FromKeyAndTheRestIsNested":
                from_key = True
        sem_arg = annotation_arg_text(ann_text, "StringSemantics")
        if sem_arg:
            m_sem = re.search(r"Semantics\.(\w+)", sem_arg)
            if m_sem:
                string_semantics = m_sem.group(1)
        dep_arg = annotation_arg_text(ann_text, "DeprecatedSchema")
        if dep_arg:
            dep_raw = "".join(extract_strings(dep_arg))
            if dep_raw in DEPRECATED_MESSAGES:
                deprecated_msg = DEPRECATED_MESSAGES[dep_raw]
            elif " " in dep_raw or "\n" in dep_raw or "`" in dep_raw:
                deprecated_msg = dep_raw
            else:
                raise SystemExit(f"FATAL: unknown DeprecatedSchema message key: {dep_raw} (prop {name})")
            deprecated_error = not bool(re.search(r"isError\s*=\s*false", dep_arg))
        # @ProductTypeSpecific：官方语义（annotations.kt）为 vararg OR 列表；
        # 官方生成器转 specificToProducts 集合。此处经 ProductType 枚举映射
        # 转成 module.yaml `product.type` 的字符串值。未知名显式报错退出。
        pt_arg = annotation_arg_text(ann_text, "ProductTypeSpecific")
        if pt_arg:
            for ename in re.findall(r"ProductType\.(\w+)", pt_arg):
                if ename not in PRODUCT_TYPES_MAP:
                    raise SystemExit(
                        f"FATAL: unknown ProductType.{ename} in @ProductTypeSpecific "
                        f"(prop {name}) — update mapping from productType.kt"
                    )
                ptypes.append(PRODUCT_TYPES_MAP[ename])
        has_default = not (delegate == "value" and args.strip() == "")
        cd.props.append(dict(name=name, decltype=decltype, delegate=delegate, doc=doc, known=known,
                             known_ints=known_ints, shorthand=shorthand, hidden=hidden, ptypes=ptypes,
                             raw_decltype=raw_decltype, args=args, required=not has_default,
                             not_blank=not_blank, readonly=readonly, from_key=from_key,
                             string_semantics=string_semantics,
                             deprecated=deprecated_msg, deprecated_error=deprecated_error))
        depth = max(0, depth + brace_delta(lines[i]))
        i += 1
    # 合并父类属性（父在前）
    merged = []
    seen = set()

    def walk(cls):
        for p in cls.parents:
            if p in CLASSES and p not in ("SchemaNode",):
                walk(CLASSES[p])
        for pr in cls.props:
            if pr["name"] not in seen:
                seen.add(pr["name"])
                merged.append(pr)
    walk(cd)
    cd.props = merged
    # referenceValue-derived properties: recover the rendered type from the
    # referenced sibling / nested property (render metadata only).
    by_name = {pr["name"]: pr for pr in merged}
    for pr in merged:
        pr["render_decltype"] = pr.get("raw_decltype") or pr["decltype"]
        pr["render_nullable"] = pr["delegate"] == "nullableValue" or pr["render_decltype"].rstrip().endswith("?")
        if pr["delegate"] == "referenceValue" and not pr.get("raw_decltype"):
            ref_args = pr.get("args", "")
            m_deep = re.search(r"(\w+)::(\w+)", ref_args)
            if m_deep and m_deep.group(1) in CLASSES:
                target_cls = CLASSES[m_deep.group(1)]
                tgt = next((x for x in target_cls.props if x["name"] == m_deep.group(2)), None)
                if tgt is not None:
                    pr["render_decltype"] = tgt.get("render_decltype") or tgt["decltype"]
                    pr["render_nullable"] = tgt["delegate"] == "nullableValue" or pr["render_decltype"].rstrip().endswith("?")
                    pr["not_blank"] = tgt.get("not_blank", False)
                    pr["string_semantics"] = tgt.get("string_semantics", "")
            else:
                m_ref = re.search(r"::(\w+)", ref_args)
                if m_ref and m_ref.group(1) in by_name:
                    tgt = by_name[m_ref.group(1)]
                    pr["render_decltype"] = tgt.get("render_decltype") or tgt["decltype"]
                    pr["render_nullable"] = tgt["delegate"] == "nullableValue" or pr["render_decltype"].rstrip().endswith("?")
                    pr["not_blank"] = tgt.get("not_blank", False)
                    pr["string_semantics"] = tgt.get("string_semantics", "")


def parse_delegate_rest(rest: str):
    """从 `by value<...>(...)` 的 value 之后取泛型类型与参数文本（限单行）。"""
    generic = ""
    if rest.startswith("<"):
        depth, k = 0, 0
        for k, ch in enumerate(rest):
            if ch == "<":
                depth += 1
            elif ch == ">":
                depth -= 1
                if depth == 0:
                    generic = rest[1:k]
                    break
        rest = rest[k + 1:]
    if rest.startswith("("):
        depth = 0
        end = len(rest)
        for k, ch in enumerate(rest):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0:
                    end = k
                    break
        args = rest[1:end]
    else:
        args = ""
    return generic.strip(), args.strip()


INT_RE = re.compile(r"^-?\d+$")


def infer_from_args(args: str, enums) -> str:
    """value(false)/value(1)/value("x")/value(AmperLayout.DEFAULT) 的类型推断。"""
    a = re.sub(r"^\w+\s*=\s*", "", args).strip()  # strip `default = `
    if not a:
        return "String"
    if a in ("true", "false"):
        return "Boolean"
    if INT_RE.match(a):
        return "Int"
    if a.startswith('"'):
        return "String"
    head = a.split(".")[0].strip()
    if head in enums:
        return head
    return "String"


# 集合类型/值类型映射
VALUE_CLASS_STR = {"KotlinVersion", "AndroidVersion", "KotlinLanguageVersion", "JvmDistribution",
                   "Checksum", "AmperLayout", "JUnitVersion", "DependencyScope", "Platform",
                   "AllOpenPreset", "NoArgPreset", "ProductType", "JdkSelectionMode",
                   "ExplicitApiMode", "PublishingMode", "KotlinxSerializationFormat", "JvmTarget"}
PRIM_STR = {"String", "Path", "TraceableString", "TraceablePath", "TraceableValue",
            "Char", "UnscopedExternalDependency"}


def base_type(t: str) -> str:
    t = t.strip()
    t = re.sub(r"^\w+\s*:\s*", "", t)  # "release: Int?" handled upstream; strip property-type prefix
    t = t.rstrip("?").strip()
    if t.startswith("List<") and t.endswith(">"):
        return "List:" + t[5:-1]
    if t.startswith("Map<") and t.endswith(">"):
        return "Map:" + t[4:-1]
    return t.split("<")[0].strip().rstrip("?")


def kind_for(pr, enums):
    raw = pr["decltype"]
    delegate = pr["delegate"]
    if pr["known"]:
        vals = ", ".join('"%s"' % v for v in pr["known"])
        return 'Kind::Enum(&[%s])' % vals
    bt = base_type(raw) if raw else "String"
    if bt.startswith("List:"):
        inner = base_type(bt[5:])
        inner_k = rust_kind_name(inner, enums)
        if inner_k.startswith("Enum"):
            inner_k = "Enum"
        return 'Kind::List("%s")' % inner_k
    if bt.startswith("Map:"):
        return "Kind::Object"
    return "Kind::%s" % rust_kind_name(bt, enums)


def rust_kind_name(bt, enums):
    if bt == "__object__":
        return "Object"
    if bt in enums:
        vals = enums[bt].values
        if not vals:
            return "Str"
        return "Enum(&[%s])" % ", ".join('"%s"' % v for v in vals)
    if bt in CLASSES:
        return "Object"  # child node attached separately
    if bt in ("Boolean", "Bool"):
        return "Bool"
    if bt in ("Int", "Long", "Short"):
        return "Int"
    return "Str"


SEMANTICS_RENDER = {
    "": "string",
    "JvmMainClass": "jvm-main-class",
    "PluginSettingsClass": "plugin-settings-class",
    "MavenPlexusConfigXml": "valid-xml",
    "TaskName": "task-name",
}
INT_VALUE_CLASSES = {"AndroidVersion"}
STRING_VALUE_CLASSES = {"KotlinVersion", "KotlinLanguageVersion", "JvmDistribution", "Checksum"}


def split_top_level(s: str):
    parts, depth, buf = [], 0, []
    for ch in s:
        if ch == "<":
            depth += 1
        elif ch == ">":
            depth -= 1
        if ch == "," and depth == 0:
            parts.append("".join(buf).strip())
            buf = []
            continue
        buf.append(ch)
    parts.append("".join(buf).strip())
    return parts


def unwrap_generic(s: str):
    if s.endswith("?") and s.count("<") == s.count(">"):
        return s[:-1].strip(), True
    return s, False


def render_type_str(t: str, enums, include_syntax: bool, only_nested: bool = False, flags=None) -> str:
    flags = flags or {}
    t = t.strip()
    base, nullable = unwrap_generic(t)
    out = ""
    if base.startswith("List<") and base.endswith(">"):
        inner = base[5:-1]
        if inner.strip().startswith("TraceableValue<") and inner.strip().endswith(">"):
            inner = inner.strip()[len("TraceableValue<"):-1]
        out = "sequence [" + render_type_str(inner, enums, False, False, {}) + "]"
    elif base.startswith("Map<") and base.endswith(">"):
        kv = split_top_level(base[4:-1])
        k = render_type_str(kv[0], enums, False, False, {}) if kv else "string"
        v = render_type_str(kv[1], enums, False, False, {}) if len(kv) > 1 else "string"
        out = "mapping {" + k + " : " + v + "}"
    else:
        name = base.split(".")[-1]
        if name in ("Boolean", "Bool"):
            out = "boolean ( \"true\" | \"false\" )" if include_syntax else "boolean"
        elif name in ("Int", "Long", "Short") or name in INT_VALUE_CLASSES:
            out = "integer"
        elif name in ("Path", "TraceablePath"):
            out = "path"
        elif name in ("String", "TraceableString", "Char") or name in STRING_VALUE_CLASSES:
            sem = flags.get("string_semantics", "")
            out = SEMANTICS_RENDER.get(sem, "string")
            if flags.get("not_blank") and name not in STRING_VALUE_CLASSES:
                out = "non-blank " + out
        elif name in enums:
            ed = enums[name]
            out = name
            if include_syntax:
                vals = ed.render_values
                if vals:
                    out += " ( " + " | ".join('"' + v + '"' for v in vals) + " )"
        elif name in CLASSES:
            cls = CLASSES[name]
            from_key = any(p.get("from_key") for p in cls.props)
            external = cls.external_dependency
            only_nested_eff = (from_key or external) and only_nested
            out = "" if only_nested_eff else name
            if include_syntax:
                if not only_nested_eff:
                    out += " "
                possible = []
                bool_sh = None
                sec_sh = None
                for p in cls.props:
                    if p.get("shorthand"):
                        pt = p.get("render_decltype") or p["decltype"]
                        bt = base_type(pt)
                        if bt in ("Boolean", "Bool"):
                            bool_sh = p
                            break
                        if sec_sh is None:
                            sec_sh = p
                if bool_sh is not None:
                    possible.append('"' + bool_sh["name"] + '"')
                if sec_sh is not None:
                    st = sec_sh.get("render_decltype") or sec_sh["decltype"]
                    sname = base_type(st).split(".")[-1]
                    if sname in enums:
                        for ev in enums[sname].render_values:
                            possible.append('"' + ev + '"')
                    else:
                        possible.append(render_type_str(st, enums, True, False, {}))
                possible.append("{..}")
                if len(possible) == 1:
                    out += possible[0]
                else:
                    sep = " | "
                    if only_nested_eff:
                        out += sep.join(possible)
                    else:
                        out += "( " + sep.join(possible) + " )"
        elif cls_is_sealed(name):
            out = name
            if include_syntax:
                out += " ( ... )"
        else:
            out = name if name else "string"
    if nullable:
        out += " | null"
    return out


def cls_is_sealed(name: str) -> bool:
    c = CLASSES.get(name)
    return bool(c and c.sealed)


def prop_final_type(pr):
    raw = pr.get("render_decltype") or pr.get("raw_decltype") or pr["decltype"]
    if pr.get("render_nullable") and not raw.rstrip().endswith("?"):
        raw = raw + "?"
    return raw


def prop_non_interpolatable(pr) -> bool:
    raw = pr.get("render_decltype") or pr["decltype"]
    bt = base_type(raw) if raw else "String"
    if bt.startswith("List:") or bt.startswith("Map:"):
        return True
    name = bt.split(".")[-1]
    if name in ("String", "TraceableString", "Path", "TraceablePath") or name in STRING_VALUE_CLASSES:
        if name in ("String", "TraceableString") and pr.get("string_semantics"):
            return True
        return False
    if name in ("Boolean", "Bool", "Int", "Long", "Short") or name in INT_VALUE_CLASSES:
        return True
    return True


# 依赖联合节点（sealed Dependency 族）：合并所有子类字段 + Maven 坐标合成字段
DEP_UNION_SYNTHETIC = [
    ("groupId", "String"), ("artifactId", "String"), ("version", "String"),
    ("classifier", "String"), ("packagingType", "String"),
]


def build_model():
    """构建 schema 节点模型（emit 与 --dump-paths 共用）。返回 (nodes, order)。

    节点构建与 NEW/HIDDEN 判定必须与历史 emit() 行为逐字节一致——
    --check 幂等锁保证任何重构漂移立即显形。
    """
    nodes = {}       # name -> list[dict(name, kind_expr, doc, child_name_or_None, new)]
    order = []

    def build_deps_union():
        if "__deps__" in nodes:
            return "N___deps__"
        for name, cls in sorted(CLASSES.items()):
            parents = set(cls.parents)
            if "ScopedDependency" in parents or "UnscopedDependency" in parents or "Dependency" in parents:
                node_for_class(name)
        dep_entries = []
        seen = set()
        for name, cls in sorted(CLASSES.items()):
            parents = set(cls.parents)
            if not ("ScopedDependency" in parents or "UnscopedDependency" in parents or "Dependency" in parents):
                continue
            for pr in cls.props:
                if pr["name"] in seen:
                    continue
                seen.add(pr["name"])
                bt = base_type(pr["decltype"]) if pr["decltype"] else "String"
                if bt.startswith("List:"):
                    bt = base_type(bt[5:])
                child = node_for_class(bt) if bt in CLASSES else None
                dep_entries.append(dict(name=pr["name"], kind=kind_for(pr, enums),
                                        doc=pr["doc"], child=child, new=False,
                                        shorthand=pr.get("shorthand", False),
                                        known_ints=pr.get("known_ints", []),
                                        hidden=pr.get("hidden", False),
                                        ptypes=pr.get("ptypes", []),
                                        required=pr.get("required", False),
                                        deprecated=pr.get("deprecated", ""),
                                        deprecated_error=pr.get("deprecated_error", False),
                                        map=base_type(pr.get("render_decltype") or pr.get("decltype") or "").startswith("Map:"),
                                        from_key=pr.get("from_key", False),
                                        render_missing=render_type_str(prop_final_type(pr), enums, True, True, pr),
                                        render_bare=render_type_str(prop_final_type(pr), enums, False, False, pr),
                                        interpolatable=not prop_non_interpolatable(pr)))
        for fname, ftype in DEP_UNION_SYNTHETIC:
            if fname not in seen:
                dep_entries.append(dict(name=fname,
                                        kind="Kind::%s" % rust_kind_name(ftype, enums),
                                        doc="Maven coordinate part of the dependency notation.",
                                        child=None, new=False, shorthand=False,
                                        known_ints=[], hidden=False, required=False,
                                        deprecated="", deprecated_error=False, map=False,
                                        from_key=False,
                                        render_missing=render_type_str(ftype, enums, True, True, {}),
                                        render_bare=render_type_str(ftype, enums, False, False, {}),
                                        interpolatable=False))
        nodes["__deps__"] = dep_entries
        order.append("__deps__")
        return "N___deps__"

    def node_for_class(cls_name):
        if cls_name in ("Dependency", "UnscopedDependency"):
            # 无 body 的 sealed 联合根：引用合并后的依赖联合节点
            if "__deps__" not in nodes:
                build_deps_union()
            return "N___deps__"
        if cls_name in nodes:
            return "N_" + cls_name
        cls = CLASSES.get(cls_name)
        ents = []
        if cls:
            for pr in cls.props:
                bt = base_type(pr["decltype"]) if pr["decltype"] else "String"
                if bt.startswith("List:"):
                    bt = base_type(bt[5:])
                child = None
                kind = kind_for(pr, enums)
                if bt in CLASSES or bt in ("Dependency", "UnscopedDependency"):
                    child = node_for_class(bt)
                # prop 无自身 @SchemaDoc 且挂接的是带类级 @SchemaDoc 的 schema 类
                # 时回填类文档（pluginInfo 等类级文档键）。
                doc = pr["doc"]
                if not doc and child and bt in CLASSES and CLASSES[bt].class_doc:
                    doc = CLASSES[bt].class_doc
                ents.append(dict(name=pr["name"], kind=kind, doc=doc,
                                 child=child, new=False,
                                 shorthand=pr.get("shorthand", False),
                                 known_ints=pr.get("known_ints", []),
                                 hidden=pr.get("hidden", False),
                                 ptypes=pr.get("ptypes", []),
                                 required=pr.get("required", False),
                                 deprecated=pr.get("deprecated", ""),
                                 deprecated_error=pr.get("deprecated_error", False),
                                 map=base_type(pr.get("render_decltype") or pr.get("decltype") or "").startswith("Map:"),
                                 from_key=pr.get("from_key", False),
                                 render_missing=render_type_str(prop_final_type(pr), enums, True, True, pr),
                                 render_bare=render_type_str(prop_final_type(pr), enums, False, False, pr),
                                 interpolatable=not prop_non_interpolatable(pr)))
        nodes[cls_name] = ents
        order.append(cls_name)
        return "N_" + cls_name

    # Module root = class Module；Project root = class Project
    node_for_class("Module")
    node_for_class("Project")

    build_deps_union()

    # 应用 NEW / HIDDEN 判定：递归遍历 child 节点链，使嵌套路径可达
    def apply_flags(root_key, root_name, flag_set, attr):
        def walk(node_key, path):
            for ent in nodes[node_key]:
                if not ent[attr] and (root_name, path, ent["name"]) in flag_set:
                    ent[attr] = True
                if ent["child"]:
                    # Node 的 Rust 名 = "N_" + nodes 字典键
                    walk(ent["child"][2:], path + (ent["name"],))
        walk(root_key, ())

    apply_flags("Module", "module", NEW_KEYS, "new")
    apply_flags("Project", "project", NEW_KEYS, "new")
    apply_flags("Module", "module", HIDDEN_OVERRIDES, "hidden")
    apply_flags("Project", "project", HIDDEN_OVERRIDES, "hidden")
    return nodes, order


def dump_paths() -> str:
    """--dump-paths：以 JSON 输出 Module/Project 两棵树全部可达键路径。

    只读（不写盘、不触碰生成产物），供 scripts/check_docs_coverage.py
    做官方文档键面 ↔ schema 键集交叉校验。路径为点号连接；每条含
    hidden / new 标记、kind 表达式与 doc 是否为空。
    """
    nodes, _order = build_model()
    out = {}
    for file_key in ("Module", "Project"):
        rows = []

        def walk(node_key, prefix):
            for ent in nodes[node_key]:
                path = prefix + [ent["name"]]
                rows.append({
                    "path": ".".join(path),
                    "hidden": bool(ent["hidden"]),
                    "new": bool(ent["new"]),
                    "kind": ent["kind"],
                    "doc_empty": ent["doc"] == "",
                    "product_types": list(ent.get("ptypes", [])),
                })
                if ent["child"]:
                    walk(ent["child"][2:], path)

        walk(file_key, [])
        out[file_key.lower()] = rows
    return json.dumps(out, ensure_ascii=False)


def emit():
    nodes, order = build_model()

    # ---------- 生成 Rust ----------
    def rust_str(s):
        return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\r", "") + '"'

    def emit_entry(ent, indent):
        pad = " " * indent
        child = "Some(&%s)" % ent["child"] if ent["child"] else "None"
        since = "Since::New" if ent["new"] else "Since::Stable"
        hidden = "true" if ent["hidden"] else "false"
        shorthand = "true" if ent.get("shorthand", False) else "false"
        known_ints = "&[" + ", ".join(rust_str(v) for v in ent.get("known_ints", [])) + "]"
        ptypes = "&[" + ", ".join(rust_str(p) for p in ent.get("ptypes", [])) + "]"
        required = "true" if ent.get("required", False) else "false"
        mapf = "true" if ent.get("map", False) else "false"
        from_key = "true" if ent.get("from_key", False) else "false"
        dep = rust_str(ent.get("deprecated", ""))
        dep_err = "true" if ent.get("deprecated_error", False) else "false"
        rend_missing = rust_str(ent.get("render_missing", ""))
        rend_bare = rust_str(ent.get("render_bare", ""))
        interp = "true" if ent.get("interpolatable", True) else "false"
        return (f'{pad}Def {{ name: {rust_str(ent["name"])}, kind: {ent["kind"]}, '
                f'doc: {rust_str(ent["doc"])}, since: {since}, hidden: {hidden}, '
                f'shorthand: {shorthand}, known_ints: {known_ints}, '
                f'ptypes: {ptypes}, required: {required}, map: {mapf}, '
                f'from_key: {from_key}, deprecated: {dep}, deprecated_error: {dep_err}, '
                f'render_missing: {rend_missing}, render_bare: {rend_bare}, '
                f'interpolatable: {interp}, child: {child} }},\n')

    out = []
    out.append("//! GENERATED FILE — do not edit by hand.\n")
    out.append("//! Source: `_ref_kotlin-toolchain/sources/frontend-api/**/schema/*.kt`\n")
    out.append("//!         + `frontend/plugins/PluginDeclarationSchema.kt` (Apache-2.0)\n")
    out.append("//! Generator: `scripts/extract_schema_data.py` — rerun to regenerate (idempotent).\n")
    out.append("#![allow(non_upper_case_globals)] // 静态名 N_xxx 镜像 schema 类型标识，保留生成器原样命名\n\n")
    out.append("#[derive(Clone, Copy)]\npub enum Since {\n    Stable,\n    New,\n}\n\n")
    out.append("#[derive(Clone)]\npub enum Kind {\n    Object,\n    Str,\n    Bool,\n    Int,\n    Enum(&'static [&'static str]),\n    List(&'static str),\n    Variant,\n}\n\n")
    out.append("pub struct Entry {\n    pub name: &'static str,\n    pub kind: Kind,\n    pub doc: &'static str,\n    pub since: Since,\n    pub hidden: bool,\n    pub shorthand: bool,\n    pub known_ints: &'static [&'static str],\n    pub ptypes: &'static [&'static str],\n    pub required: bool,\n    pub map: bool,\n    pub from_key: bool,\n    pub deprecated: &'static str,\n    pub deprecated_error: bool,\n    pub render_missing: &'static str,\n    pub render_bare: &'static str,\n    pub interpolatable: bool,\n}\n\n")
    out.append("#[derive(Clone, Copy)]\npub enum SchemaFile {\n    Module,\n    Project,\n}\n\n")
    out.append("pub(crate) struct Def {\n    pub name: &'static str,\n    pub kind: Kind,\n    pub doc: &'static str,\n    pub since: Since,\n    pub hidden: bool,\n    pub shorthand: bool,\n    pub known_ints: &'static [&'static str],\n    pub ptypes: &'static [&'static str],\n    pub required: bool,\n    pub map: bool,\n    pub from_key: bool,\n    pub deprecated: &'static str,\n    pub deprecated_error: bool,\n    pub render_missing: &'static str,\n    pub render_bare: &'static str,\n    pub interpolatable: bool,\n    pub child: Option<&'static Node>,\n}\n\n")
    out.append("pub(crate) struct Node {\n    pub entries: &'static [Def],\n}\n\n")
    for cls in order:
        ent_txt = "".join(emit_entry(e, 4) for e in nodes[cls])
        out.append(f"static N_{cls}: Node = Node {{\n    entries: &[\n{ent_txt}    ],\n}};\n\n")
    out.append("static EMPTY: Node = Node { entries: &[] };\n\n")
    out.append(f"static MODULE_ROOT: Node = Node {{ entries: &N_Module.entries }};\n")
    out.append(f"static PROJECT_ROOT: Node = Node {{ entries: &N_Project.entries }};\n\n")
    out.append(PUBLIC_FN_SRC)
    out.append("\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n")
    out.append(f'    const DEPS_KEY: &str = {rust_str(BYTE_NAMES["deps"])};\n')
    out.append(f'    const SETTINGS_KEY: &str = {rust_str(BYTE_NAMES["settings"])};\n\n')
    out.append(TESTS_SRC
               .replace("__PLUGININFO_KEY__", rust_str(PLUGININFO_KEY))
               .replace("__SETTINGS_CLASS_KEY__", rust_str(SETTINGS_CLASS_KEY)))
    out.append("}\n")
    return "".join(out)


PUBLIC_FN_SRC = r'''
pub fn top_keys(file: SchemaFile) -> Vec<Entry> {
    let node = match file {
        SchemaFile::Module => &MODULE_ROOT,
        SchemaFile::Project => &PROJECT_ROOT,
    };
    node.entries
        .iter()
        .map(|d| Entry { name: d.name, kind: d.kind.clone(), doc: d.doc, since: d.since, hidden: d.hidden, shorthand: d.shorthand, known_ints: d.known_ints, ptypes: d.ptypes, required: d.required, map: d.map, from_key: d.from_key, deprecated: d.deprecated, deprecated_error: d.deprecated_error, render_missing: d.render_missing, render_bare: d.render_bare, interpolatable: d.interpolatable })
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
    entries_in(SchemaFile::Module, path)
}

/// File-aware node entries (`SchemaFile::Project` uses the Project root).
pub fn entries_in(file: SchemaFile, path: &[&str]) -> Vec<Entry> {
    match resolve(root_of(file), path) {
        Some(node) => node
            .entries
            .iter()
            .map(|d| Entry { name: d.name, kind: d.kind.clone(), doc: d.doc, since: d.since, hidden: d.hidden, shorthand: d.shorthand, known_ints: d.known_ints, ptypes: d.ptypes, required: d.required, map: d.map, from_key: d.from_key, deprecated: d.deprecated, deprecated_error: d.deprecated_error, render_missing: d.render_missing, render_bare: d.render_bare, interpolatable: d.interpolatable })
            .collect(),
        None => Vec::new(),
    }
}

pub fn find_in(file: SchemaFile, path: &[&str], name: &str) -> Option<Entry> {
    entries_in(file, path).into_iter().find(|e| e.name == name)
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
'''

TESTS_SRC = r'''
    #[test]
    fn find_product_type_has_doc() {
        let e = find(&["product"], "type").expect("product.type entry must exist");
        assert!(!e.doc.is_empty(), "product.type must carry a non-empty doc");
    }

    #[test]
    fn dependencies_entries_contain_version_str() {
        let entries = entries_at(&[DEPS_KEY]);
        assert!(
            entries.iter().any(|e| e.name == "version" && matches!(e.kind, Kind::Str)),
            "dependency entries must contain a string-typed 'version'"
        );
    }

    #[test]
    fn top_keys_module_covers_baseline() {
        let keys = ["product", DEPS_KEY, SETTINGS_KEY, "repositories", "aliases", "apply", "layout"];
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
        let s = find(&[SETTINGS_KEY, "kotlin"], "suppressWarnings").expect("settings.kotlin.suppressWarnings");
        assert!(matches!(s.kind, Kind::Bool), "suppressWarnings must be Bool");
        let a = find(&[SETTINGS_KEY, "kotlin"], "explicitApi").expect("settings.kotlin.explicitApi");
        assert!(matches!(a.kind, Kind::Enum(_)), "explicitApi must be Enum");
        // Critical 2：嵌套路径 New 判定必须可达
        let e = find(&[SETTINGS_KEY, "compose"], "experimental").expect("settings.compose.experimental");
        assert!(matches!(e.since, Since::New), "compose.experimental must be Since::New");
        let d = find(&[DEPS_KEY], "swiftPackage").expect("deps.swiftPackage");
        assert!(matches!(d.since, Since::New), "swiftPackage must be Since::New");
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
        assert!(matches!(pm.since, Since::New), "project mavenPlugins must be Since::New");
        let mm = top_keys(SchemaFile::Module)
            .into_iter()
            .find(|e| e.name == "mavenPlugins")
            .expect("module mavenPlugins");
        assert!(mm.hidden, "module mavenPlugins hidden via HIDDEN_OVERRIDES (D3-2)");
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
        let lf = find(&[SETTINGS_KEY, "kotlin"], "languageFeatures").expect("settings.kotlin.languageFeatures");
        assert!(lf.hidden, "deprecated languageFeatures must be hidden, not dropped");
    }

    #[test]
    fn plugininfo_subtree_enriched() {
        // module.yaml 的 pluginInfo 子树（PluginDeclarationSchema，2026-12-17 回填）：
        // 类级 @SchemaDoc 回填 + 三子键 + description 因 @DeprecatedSchema 隐藏。
        const PLUGININFO_KEY: &str = __PLUGININFO_KEY__;
        const SETTINGS_CLASS_KEY: &str = __SETTINGS_CLASS_KEY__;
        let top = top_keys(SchemaFile::Module);
        let pi = top.iter().find(|e| e.name == PLUGININFO_KEY).expect("pluginInfo top key");
        assert!(!pi.doc.is_empty(), "pluginInfo must carry the class-level SchemaDoc");
        // @ProductTypeSpecific(JVM_AMPER_PLUGIN) → 仅 jvm/amper-plugin 模块建议（2026-12-17 门控）。
        assert_eq!(pi.ptypes, ["jvm/amper-plugin"], "pluginInfo must carry its product-type gate");
        let id = find(&[PLUGININFO_KEY], "id").expect("pluginInfo.id");
        assert!(matches!(id.kind, Kind::Str) && matches!(id.since, Since::New));
        assert!(!id.doc.is_empty(), "pluginInfo.id must carry its prop SchemaDoc");
        let desc = find(&[PLUGININFO_KEY], "description").expect("pluginInfo.description");
        assert!(desc.hidden, "pluginInfo.description must be hidden (DeprecatedSchema)");
        assert!(matches!(desc.since, Since::New));
        let sc = find(&[PLUGININFO_KEY], SETTINGS_CLASS_KEY).expect("pluginInfo.settingsClass");
        assert!(matches!(sc.kind, Kind::Str) && !sc.hidden);
    }

    #[test]
    fn product_type_specific_contract() {
        // @ProductTypeSpecific 建模契约（productType.kt 枚举映射，2026-12-17）：
        // vararg OR 列表 → ptypes 字符串值；无注解键 ptypes 为空。
        let main_class = find(&[SETTINGS_KEY, "jvm"], "mainClass").expect("settings.jvm.mainClass");
        assert_eq!(main_class.ptypes, ["jvm/app"], "mainClass must be gated to jvm/app");
        let native = find(&[SETTINGS_KEY], "native").expect("settings.native");
        assert_eq!(
            native.ptypes,
            ["macos/app", "linux/app", "windows/app"],
            "native must be gated to the three desktop app types (OR list)"
        );
        let app_id = find(&[SETTINGS_KEY, "android"], "applicationId").expect("settings.android.applicationId");
        assert_eq!(app_id.ptypes, ["android/app"], "applicationId must be gated to android/app");
        let version_code = find(&[SETTINGS_KEY, "android"], "versionCode").expect("settings.android.versionCode");
        assert_eq!(version_code.ptypes, ["android/app"]);
        let product_type = find(&["product"], "type").expect("product.type");
        assert!(product_type.ptypes.is_empty(), "product.type itself is not gated");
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
            find(&["product"], "platforms").expect("product.platforms").shorthand == false,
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
'''


def rustfmt_normalize(text: str, hint: str) -> str:
    """经 rustfmt 归一生成内容，使生成文件与 `rustfmt --check` 零 diff。

    直接在 Python 里模拟 rustfmt 规则不可行；这里写临时文件后用
    `rustfmt --emit stdout` 拿归一结果，写盘与 --check 比较都用归一后的
    内容，保证重新生成不会把 fmt 形态打回去。
    """
    import subprocess
    import tempfile

    tmp = Path(tempfile.gettempdir()) / f"_extract_schema_fmt_{hint}"
    tmp.write_text(text, encoding="utf-8", newline="\n")
    try:
        # 注意：rustfmt 1.11 的 `--emit stdout` 会在输出头混入 `\\?\路径:` 诊断行，
        # 不可直接采用；改用默认 --emit files 原地格式化后再读回 tmp。
        subprocess.run(
            ["rustfmt", "--edition", "2024", "--config", "newline_style=Unix", str(tmp)],
            capture_output=True,
            text=True,
            check=True,
        )
        out = tmp.read_text(encoding="utf-8")
    finally:
        tmp.unlink(missing_ok=True)
    out = out.replace("\r\n", "\n")
    if out and not out.endswith("\n"):
        out += "\n"
    return out


def byte_validate(content: str):
    """生成内容字节级自检：所有 name 字面量必须为 ASCII 合法键名。"""
    for m in re.finditer(r'name: "([^"]*)"', content):
        n = m.group(1)
        if not re.fullmatch(r"[A-Za-z][\w.-]*", n):
            raise SystemExit(f"FATAL: invalid key name bytes: {n!r}")


def check_ref_pin_consistency(warn_only: bool) -> None:
    """校验本地 reference checkout HEAD 与 ci.yml 上游源 pin 一致。

    两者脱节时本地 --check 仍绿（按 ref 重新生成 == 产物），CI 却按旧 pin
    的源重新生成 != 产物 → 幂等检查 MISMATCH 全红（2026-12-18 根因）。
    --check 门禁模式（warn_only=False）不一致即硬失败；生成模式仅警告继续
    （升级流程中不打断）。
    """
    import subprocess

    def hard_fail(msg: str):
        # 结构性异常（ref 目录缺失 / git 失败 / ci.yml 里找不到 pin）两模式都硬失败。
        raise SystemExit(f"ref/pin: {msg}")

    ref_dir = REPO / "_ref_kotlin-toolchain"
    if not ref_dir.is_dir():
        hard_fail(f"reference checkout missing: {ref_dir}")
    proc = subprocess.run(
        ["git", "-C", str(ref_dir), "rev-parse", "HEAD"],
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0:
        hard_fail(f"git rev-parse HEAD failed in {ref_dir.name}: {proc.stderr.strip()}")
    ref_sha = proc.stdout.strip()

    if not CI_YML.exists():
        hard_fail(f"ci.yml not found: {CI_YML}")
    text = CI_YML.read_text(encoding="utf-8")
    m = re.search(
        r"repository:\s*JetBrains/kotlin-toolchain\s*\n(?:[^\n]*\n)*?\s*ref:\s*([0-9a-f]{40})",
        text,
    )
    if not m:
        hard_fail(
            "no `ref: <40-hex>` pin found under the JetBrains/kotlin-toolchain "
            "checkout step in .github/workflows/ci.yml — workflow structure changed?"
        )
    pin_sha = m.group(1)

    if ref_sha == pin_sha:
        if not warn_only:
            print(f"ref/pin: {ref_sha[:8]} OK")
        return
    msg = (
        f"reference checkout {ref_sha[:8]} != ci.yml pin {pin_sha[:8]} — CI would "
        "regenerate from the pinned (older) sources and MISMATCH; sync them "
        "(see docs/module-yaml-schema.md 'Update procedure')"
    )
    if warn_only:
        print(f"ref/pin: WARNING: {msg}")
    else:
        raise SystemExit(f"ref/pin: {msg}")


def main():
    global CLASSES, enums
    PRODUCT_TYPES_MAP.update(parse_product_types())
    classes, enums = parse_files()
    CLASSES = classes
    for cd in classes.values():
        parse_props(cd, enums)
    required = ["Module", "Project", "FragmentBase", "Base"]
    missing = [r for r in required if r not in classes]
    if missing:
        raise SystemExit(f"FATAL: required schema classes not found: {missing}")
    if "--dump-paths" in sys.argv:
        # 只读导出：不需要 catalog.kt，也不触碰任何生成产物。
        print(dump_paths())
        return
    check_ref_pin_consistency(warn_only="--check" not in sys.argv)
    content = rustfmt_normalize(emit(), "schema_data.rs")
    byte_validate(content)
    aliases = parse_catalog_kt()
    catalog_content = rustfmt_normalize(emit_catalog_data(aliases), "catalog_data.rs")
    if "--check" in sys.argv:
        current = OUT_FILE.read_text(encoding="utf-8") if OUT_FILE.exists() else None
        current_cat = CATALOG_OUT_FILE.read_text(encoding="utf-8") if CATALOG_OUT_FILE.exists() else None
        if current == content and current_cat == catalog_content:
            print("check: OK (idempotent)")
        else:
            print("check: MISMATCH")
            sys.exit(1)
    else:
        OUT_FILE.write_text(content, encoding="utf-8", newline="\n")
        CATALOG_OUT_FILE.write_text(catalog_content, encoding="utf-8", newline="\n")
        n_defs = content.count("Def {")
        n_enum = content.count("Kind::Enum(&[")
        n_new = content.count("Since::New")
        n_hidden = content.count("hidden: true")
        print(f"written {OUT_FILE}")
        by_gate = {}
        for (_, g, _) in aliases:
            by_gate[g or "(unconditional)"] = by_gate.get(g or "(unconditional)", 0) + 1
        print(f"stats: Def entries={n_defs}, Enum kinds={n_enum}, Since::New={n_new}, hidden={n_hidden}")
        print(f"written {CATALOG_OUT_FILE} aliases={len(aliases)} by_gate={by_gate}")


if __name__ == "__main__":
    main()
