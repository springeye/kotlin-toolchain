#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""check_docs_coverage.py — 官方文档键面 ↔ schema_data 键集交叉校验（只读报告）。

事实源：
- schema 侧：`python scripts/extract_schema_data.py --dump-paths` 以 JSON 输出
  Module/Project 两棵树全部可达键路径（含 hidden/new/doc_empty 标记）。
- 文档侧：docs/src/reference/{module,project}.md，`##`/`###`/`####` 标题反引号
  给出点号键路径（组合标题 `A` and `B` 拆多键；fenced code block 先剥离；
  test- 变体按 normalize_schema_path 同口径归一到基键；任意段剥 @<platform>）。

输出四组（只读报告，不改任何生成产物）：
  1) 文档有而 schema 路径不可达的键（疑似抽取遗漏/结构建模缺口）
  2) schema 有而文档标题未覆盖的键（hidden 单列——hidden 键不进文档属预期）
  3) 文档有但 schema 侧 hidden 的键（信息组：文档与补全侧口径不同步）
  4) 空 doc 键回填候选（有文档覆盖者优先；另列无文档覆盖的空 doc 键）
"""
import json
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
DOCS = {
    "module": REPO / "_ref_kotlin-toolchain" / "docs" / "src" / "reference" / "module.md",
    "project": REPO / "_ref_kotlin-toolchain" / "docs" / "src" / "reference" / "project.md",
}
HEADING_RE = re.compile(r"^#{2,4}\s+(.*)$")
SPAN_RE = re.compile(r"`([^`]+)`")
KEY_RE = re.compile(r"^[A-Za-z][A-Za-z0-9_.@-]*$")


def strip_code_blocks(text: str) -> str:
    """剥离 fenced code block：yaml 代码块内的 `#` 行不得被当作标题。"""
    out = []
    in_fence = False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        out.append("" if in_fence else line)
    return "\n".join(out)


def normalize_key(key: str) -> str:
    """与 completion.rs normalize_schema_path 同口径：任意段剥 @<platform> 后缀，
    首段剥 test- / test_ 前缀（官方 test- 变体是基键的修饰）。"""
    segs = [seg.split("@", 1)[0] for seg in key.split(".")]
    if segs:
        first = segs[0]
        if first.startswith("test-"):
            segs[0] = first[5:]
        elif first.startswith("test_"):
            segs[0] = first[5:]
    return ".".join(segs)


def docs_key_paths(md: Path) -> set:
    text = strip_code_blocks(md.read_text(encoding="utf-8"))
    out = set()
    for line in text.splitlines():
        m = HEADING_RE.match(line)
        if not m:
            continue
        for span in SPAN_RE.findall(m.group(1)):
            span = span.strip()
            if KEY_RE.match(span):
                out.add(normalize_key(span))
    return out


def schema_key_paths() -> dict:
    gen = REPO / "scripts" / "extract_schema_data.py"
    r = subprocess.run(
        [sys.executable, str(gen), "--dump-paths"],
        capture_output=True, text=True, encoding="utf-8", check=True,
    )
    raw = json.loads(r.stdout)
    out = {}
    for file_key, rows in raw.items():
        out[file_key] = {row["path"]: row for row in rows}
    return out


def main() -> None:
    docs = {f: docs_key_paths(p) for f, p in DOCS.items()}
    schema = schema_key_paths()
    for f in DOCS:
        if f not in schema:
            raise SystemExit(f"FATAL: dump-paths missing file key: {f}")

    print("docs key-surface cross-check: heading key paths vs schema reachable paths")
    total = {"1": 0, "2v": 0, "2h": 0, "3": 0, "4a": 0, "4b": 0}
    for f, md in DOCS.items():
        dset, sset = docs[f], schema[f]
        print()
        print(f"== {md.name} (docs {len(dset)} paths vs schema {len(sset)} paths) ==")

        missing = sorted(p for p in dset if p not in sset)
        print(f"1) docs-only (not reachable in schema) [{len(missing)}]:")
        for p in missing:
            print(f"   - {p}")
        total["1"] += len(missing)

        uncov_vis = sorted(p for p, row in sset.items() if p not in dset and not row["hidden"])
        uncov_hid = sorted(p for p, row in sset.items() if p not in dset and row["hidden"])
        print(f"2) schema-only (no docs heading; {len(uncov_vis)} visible + {len(uncov_hid)} hidden):")
        for p in uncov_vis:
            print(f"   - {p}")
        total["2v"] += len(uncov_vis)
        total["2h"] += len(uncov_hid)

        hidden_doced = sorted(p for p in dset if p in sset and sset[p]["hidden"])
        print(f"3) documented but schema-hidden (info) [{len(hidden_doced)}]:")
        for p in hidden_doced:
            print(f"   - {p}")
        total["3"] += len(hidden_doced)

        backfill = sorted(p for p, row in sset.items()
                          if row["doc_empty"] and not row["hidden"] and p in dset)
        empty_no_docs = sorted(p for p, row in sset.items()
                               if row["doc_empty"] and not row["hidden"] and p not in dset)
        print(f"4) empty doc with docs coverage -> backfill candidates [{len(backfill)}]:")
        for p in backfill:
            print(f"   - {p}")
        print(f"   empty doc without docs coverage [{len(empty_no_docs)}]:")
        for p in empty_no_docs:
            print(f"   - {p}")
        total["4a"] += len(backfill)
        total["4b"] += len(empty_no_docs)

    print()
    print("Summary: 1) docs-only=%d  2) schema-only visible=%d hidden=%d  3) hidden-but-docs=%d  "
          "4) backfill=%d empty-no-docs=%d" % (
              total["1"], total["2v"], total["2h"], total["3"], total["4a"], total["4b"]))


if __name__ == "__main__":
    main()
