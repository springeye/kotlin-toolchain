#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
extract_schema_data.py — 从开源参考仓库 KDoc（@SchemaDoc）生成 src/schema_data.rs。

事实源: _ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt
输出:   src/schema_data.rs（GENERATED，可重复运行、幂等）

用法:
    python scripts/extract_schema_data.py            # 校验 + 生成
    python scripts/extract_schema_data.py --check    # 只校验输出与磁盘一致（幂等检查）
"""
import os
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
SCHEMA_DIR = REPO / "_ref_kotlin-toolchain" / "sources" / "frontend-api" / "src" / "org" / "jetbrains" / "amper" / "frontend" / "schema"
BUILTIN_CATALOG_YAML = REPO / "_ref_kotlin-toolchain" / "sources" / "frontend" / "schema" / "testResources" / "catalogs" / "built-in-catalogue.yaml"
OUT_FILE = REPO / "src" / "schema_data.rs"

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

NEW_KEYS = {
    ("project", (), "plugins"),
    ("project", (), "mavenPlugins"),
    ("module", (), "mavenPlugins"),
    ("module", (), "pluginInfo"),
    ("module", (BYTE_NAMES["settings"], "compose"), "experimental"),
    ("module", (BYTE_NAMES["deps"],), "swiftPackage"),
    ("module", (BYTE_NAMES["deps"],), "localSwiftPackage"),
}

SKIP_PROP_ANNOTATIONS = ("HiddenFromCompletion", "DeprecatedSchema", "Deprecated")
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
    def __init__(self, name, values):
        self.name = name
        self.values = values  # list[str]


class ClassDef:
    def __init__(self, name, parents, body, srcfile):
        self.name = name
        self.parents = parents
        self.body = body
        self.srcfile = srcfile
        self.props = []  # list of dict(name, decltype, delegate, doc, skip, known, enum_const_kind)
        self.sealed = False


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


def collect_annotation(lines, idx):
    """从 idx 行向上收集紧邻的注解块，返回注解文本。"""
    buf = []
    j = idx - 1
    while j >= 0:
        line = lines[j].strip()
        if line == "":
            if buf:
                break
            j -= 1
            continue
        if line.startswith("@") or line.startswith("\"") or ")" == line[-1:] and "(" in line and "@" in "".join(buf[-1:]):
            buf.insert(0, line)
            if not line.startswith("@") and not any(p.rstrip().endswith(",") or p.rstrip().endswith("(") for p in buf[1:]):
                pass
            j -= 1
            # 继续向上直到上一行不是注解的一部分
            if not (line.startswith("@") or line.startswith("\"") or buf and buf[0].startswith("@")):
                break
            continue
        if buf and (line.endswith(",") or line.endswith("(")):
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


def parse_builtin_catalog_aliases() -> list:
    """内建目录别名（catalogs/built-in-catalogue.yaml）：`- $compose.ui` 形态的
    依赖项，剥掉 `$` 前缀返回（`bom:` 映射形态不收）。事实源与 schema KDoc
    同仓库同版本，CLI 升级时随 schema_data 再生成一并更新。"""
    if not BUILTIN_CATALOG_YAML.exists():
        raise SystemExit(f"FATAL: builtin catalogue not found: {BUILTIN_CATALOG_YAML}")
    aliases = []
    for line in BUILTIN_CATALOG_YAML.read_text(encoding="utf-8").splitlines():
        m = re.match(r"^\s*-\s+(\$[A-Za-z][\w.]*)\s*$", line)
        if m:
            aliases.append(m.group(1)[1:])
    if not aliases:
        raise SystemExit("FATAL: no builtin catalogue aliases parsed")
    return aliases


def parse_files():
    classes, enums = {}, {}
    files = sorted(SCHEMA_DIR.rglob("*.kt"))
    for f in files:
        rel = f.relative_to(SCHEMA_DIR).as_posix()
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
                enums[name] = EnumDef(name, parse_enum_body(body))
            else:
                cd = ClassDef(name, parents, body, rel)
                cd.sealed = "sealed" in text[pick.start():pick.start() + 20]
                classes[name] = cd
            i = close_idx + 1
    return classes, enums


def parse_props(cd: ClassDef, enums):
    lines = cd.body.splitlines()
    i = 0
    while i < len(lines):
        m = PROP_RE.match(lines[i])
        if not m:
            i += 1
            continue
        name, decltype, delegate = m.group(1), (m.group(2) or "").strip(), m.group(3)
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
        ann_text = ""
        j = i - 1
        buf = []
        while j >= 0:
            line = lines[j].strip()
            if line == "" and not buf:
                j -= 1
                continue
            if line.startswith("@") or (buf and (line.endswith(",") or line.endswith("(") or line.startswith("\""))):
                buf.insert(0, line)
                j -= 1
                if line.startswith("@") or not line.endswith(","):
                    if not line.endswith(",") and not line.endswith("("):
                        break
                continue
            break
        ann_text = "\n".join(buf)
        doc = ""
        known = []
        skip = False
        for am in ANNOT_RE.finditer(ann_text):
            aname = am.group(0)
            base = aname.split("(")[0].lstrip("@")
            if base == "SchemaDoc":
                doc = " ".join(extract_strings(aname[aname.index("("):] if "(" in aname else ""))
            elif base in SKIP_PROP_ANNOTATIONS:
                skip = True
            elif base == "KnownStringValues":
                known = extract_strings(aname)
        if skip or name == "internal":
            i += 1
            continue
        cd.props.append(dict(name=name, decltype=decltype, delegate=delegate, doc=doc, known=known))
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


# 依赖联合节点（sealed Dependency 族）：合并所有子类字段 + Maven 坐标合成字段
DEP_UNION_SYNTHETIC = [
    ("groupId", "String"), ("artifactId", "String"), ("version", "String"),
    ("classifier", "String"), ("packagingType", "String"),
]


def emit():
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
                                        doc=pr["doc"], child=child, new=False))
        for fname, ftype in DEP_UNION_SYNTHETIC:
            if fname not in seen:
                dep_entries.append(dict(name=fname,
                                        kind="Kind::%s" % rust_kind_name(ftype, enums),
                                        doc="Maven coordinate part of the dependency notation.",
                                        child=None, new=False))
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
                ents.append(dict(name=pr["name"], kind=kind, doc=pr["doc"],
                                 child=child, new=False))
        nodes[cls_name] = ents
        order.append(cls_name)
        return "N_" + cls_name

    # Module root = class Module；Project root = class Project
    module_node = node_for_class("Module")
    project_node = node_for_class("Project")

    build_deps_union()

    # 应用 NEW 判定：递归遍历 child 节点链，使嵌套路径可达
    def apply_new(root_key, root_name):
        def walk(node_key, path):
            for ent in nodes[node_key]:
                if not ent["new"] and (root_name, path, ent["name"]) in NEW_KEYS:
                    ent["new"] = True
                if ent["child"]:
                    # Node 的 Rust 名 = "N_" + nodes 字典键
                    walk(ent["child"][2:], path + (ent["name"],))
        walk(root_key, ())

    apply_new("Module", "module")
    apply_new("Project", "project")

    # ---------- 生成 Rust ----------
    def rust_str(s):
        return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\r", "") + '"'

    def emit_entry(ent, indent):
        pad = " " * indent
        child = "Some(&%s)" % ent["child"] if ent["child"] else "None"
        since = "Since::New" if ent["new"] else "Since::Stable"
        return (f'{pad}Def {{ name: {rust_str(ent["name"])}, kind: {ent["kind"]}, '
                f'doc: {rust_str(ent["doc"])}, since: {since}, child: {child} }},\n')

    out = []
    out.append("//! GENERATED FILE — do not edit by hand.\n")
    out.append("//! Source: `_ref_kotlin-toolchain/sources/frontend-api/**/schema/*.kt` (Apache-2.0)\n")
    out.append("//! Generator: `scripts/extract_schema_data.py` — rerun to regenerate (idempotent).\n\n")
    out.append("/// Built-in catalogue aliases for dependency list items (without the leading\n")
    out.append('/// `$`): e.g. `$compose.ui` -> "compose.ui". From built-in-catalogue.yaml.\n')
    out.append("pub const BUILTIN_CATALOG_ALIASES: &[&str] = &[\n")
    for alias in BUILTIN_ALIASES:
        out.append('    "%s",\n' % alias)
    out.append("];\n\n")
    out.append("#[derive(Clone, Copy)]\npub enum Since {\n    Stable,\n    New,\n}\n\n")
    out.append("#[derive(Clone)]\npub enum Kind {\n    Object,\n    Str,\n    Bool,\n    Int,\n    Enum(&'static [&'static str]),\n    List(&'static str),\n    Variant,\n}\n\n")
    out.append("pub struct Entry {\n    pub name: &'static str,\n    pub kind: Kind,\n    pub doc: &'static str,\n    pub since: Since,\n}\n\n")
    out.append("#[derive(Clone, Copy)]\npub enum SchemaFile {\n    Module,\n    Project,\n}\n\n")
    out.append("pub(crate) struct Def {\n    pub name: &'static str,\n    pub kind: Kind,\n    pub doc: &'static str,\n    pub since: Since,\n    pub child: Option<&'static Node>,\n}\n\n")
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
    out.append(TESTS_SRC)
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
        .map(|d| Entry { name: d.name, kind: d.kind.clone(), doc: d.doc, since: d.since })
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
            .map(|d| Entry { name: d.name, kind: d.kind.clone(), doc: d.doc, since: d.since })
            .collect(),
        None => Vec::new(),
    }
}

pub fn find(path: &[&str], name: &str) -> Option<Entry> {
    entries_at(path).into_iter().find(|e| e.name == name)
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
    fn top_keys_module_covers_0_14_1() {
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
'''


def byte_validate(content: str):
    """生成内容字节级自检：所有 name 字面量必须为 ASCII 合法键名。"""
    for m in re.finditer(r'name: "([^"]*)"', content):
        n = m.group(1)
        if not re.fullmatch(r"[A-Za-z][\w.-]*", n):
            raise SystemExit(f"FATAL: invalid key name bytes: {n!r}")


def main():
    global CLASSES, enums, BUILTIN_ALIASES
    classes, enums = parse_files()
    CLASSES = classes
    BUILTIN_ALIASES = parse_builtin_catalog_aliases()
    for cd in classes.values():
        parse_props(cd, enums)
    required = ["Module", "Project", "FragmentBase", "Base"]
    missing = [r for r in required if r not in classes]
    if missing:
        raise SystemExit(f"FATAL: required schema classes not found: {missing}")
    content = emit()
    byte_validate(content)
    if "--check" in sys.argv:
        current = OUT_FILE.read_text(encoding="utf-8") if OUT_FILE.exists() else None
        if current == content:
            print("check: OK (idempotent)")
        else:
            print("check: MISMATCH")
            sys.exit(1)
    else:
        OUT_FILE.write_text(content, encoding="utf-8", newline="\n")
        n_defs = content.count("Def {")
        n_enum = content.count("Kind::Enum(&[")
        n_new = content.count("Since::New")
        print(f"written {OUT_FILE}")
        print(f"stats: Def entries={n_defs}, Enum kinds={n_enum}, Since::New={n_new}")


if __name__ == "__main__":
    main()
