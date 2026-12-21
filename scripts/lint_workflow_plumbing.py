#!/usr/bin/env python3
"""Repo-specific lint rules for .github/workflows/*.yml (stdlib only).

Stock actionlint cannot know repo conventions, so this script adds:

  Rule A: any step whose `run` block references `$GITHUB_WORKSPACE/` paths
          must live in a job that contains an actions/checkout step.
          (Regression guard: registry-pr failed once because the plumbing
          assumed a checkout that was never present.)

  Rule B: every referenced scripts/<file>.py must exist in the repo.
          (Regression guard: a renamed/moved script silently broke the
          publish workflow plumbing.)

The parser is a deliberately small line-based YAML subset reader, not a
full YAML parser: it walks `jobs:` -> job keys -> steps and collects
`uses:` / `run:` values (including block scalars). Workflows in this repo
are hand-written and simple; anything the parser cannot understand is
reported as an UNPARSED warning rather than silently ignored.

Run:  python scripts/lint_workflow_plumbing.py            (lint repo workflows)
      python scripts/lint_workflow_plumbing.py FILE...    (lint explicit files)
Exit code 0 = clean, 1 = findings.

Tests: python scripts/test_lint_workflow_plumbing.py
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

WORKSPACE_REF_RE = re.compile(r"\$GITHUB_WORKSPACE/")
SCRIPT_REF_RE = re.compile(r"\bscripts/[\w.-]+\.py\b")
CHECKOUT_USE_RE = re.compile(r"uses:\s*actions/checkout@")


class Finding:
    def __init__(self, file: str, job: str, rule: str, message: str):
        self.file = file
        self.job = job
        self.rule = rule
        self.message = message

    def __str__(self) -> str:
        return f"{self.file}: [{self.rule}] job '{self.job}': {self.message}"


def _job_name(line: str) -> str | None:
    """Top-level `jobs:` entries are indented exactly two spaces."""
    m = re.match(r"^  ([\w-]+):\s*(?:#.*)?$", line)
    return m.group(1) if m else None


def lint_workflow(text: str, file: str = "<inline>") -> list[Finding]:
    findings: list[Finding] = []
    lines = text.splitlines()

    in_jobs = False
    job: str | None = None
    run_texts: list[str] = []
    has_checkout = False
    block_indent: int | None = None  # inside a `run: |` block scalar
    saw_step_structure = False

    i = 0
    while i < len(lines):
        line = lines[i]
        indent = len(line) - len(line.lstrip(" "))

        if block_indent is not None:
            # Continuation of a block scalar: more indented (or blank) lines.
            if line.strip() == "" or indent > block_indent:
                run_texts.append(line)
                i += 1
                continue
            block_indent = None  # block scalar ended, re-process this line

        stripped = line.strip()

        if indent == 0 and stripped and not stripped.startswith("#"):
            in_jobs = stripped == "jobs:"
            if job is not None:
                # Job ended: evaluate rules for the previous job.
                findings.extend(_check_job(file, job, run_texts, has_checkout))
                job, run_texts, has_checkout = None, [], False
            i += 1
            continue

        if in_jobs:
            name = _job_name(line)
            if name is not None and indent == 2:
                if job is not None:
                    findings.extend(_check_job(file, job, run_texts, has_checkout))
                job, run_texts, has_checkout = name, [], False
                saw_step_structure = False
                i += 1
                continue

            if job is not None:
                # Normalize `- key: value` step markers to their key form so
                # the same parsing applies to both list styles.
                content = line
                s = line.lstrip(" ")
                if s.startswith("- "):
                    content = " " * (indent + 2) + s[2:]
                    saw_step_structure = True
                if CHECKOUT_USE_RE.search(content):
                    has_checkout = True
                m = re.match(r"^(\s*)run:\s*(.*)$", content)
                if m:
                    rest = m.group(2).strip()
                    if rest in ("|", ">") or re.match(r"[|>][-+\d]*$", rest):
                        # Block scalar: capture body, strip the block for the
                        # scalar itself (keep content lines only).
                        block_indent = len(m.group(1))
                    elif rest:
                        run_texts.append(rest)
                elif s.startswith("- "):
                    saw_step_structure = True

        i += 1

    if job is not None:
        findings.extend(_check_job(file, job, run_texts, has_checkout))
    if in_jobs and not saw_step_structure and job is not None:
        findings.append(Finding(file, job, "UNPARSED",
                                "job parsed without any recognizable steps; "
                                "parser may have missed content"))
    return findings


def _check_job(file: str, job: str, run_texts: list[str],
               has_checkout: bool) -> list[Finding]:
    findings: list[Finding] = []
    body = "\n".join(run_texts)

    if WORKSPACE_REF_RE.search(body) and not has_checkout:
        findings.append(Finding(file, job, "A",
                                "run block references $GITHUB_WORKSPACE/ but "
                                "the job has no actions/checkout step"))

    for ref in sorted(set(SCRIPT_REF_RE.findall(body))):
        if not (REPO_ROOT / ref).exists():
            findings.append(Finding(file, job, "B",
                                    f"referenced script does not exist: {ref}"))
    return findings


def main(argv: list[str]) -> int:
    files = [Path(a) for a in argv[1:]] if len(argv) > 1 else \
        sorted((REPO_ROOT / ".github" / "workflows").glob("*.yml"))
    if not files:
        print("no workflow files found", file=sys.stderr)
        return 1
    findings: list[Finding] = []
    for f in files:
        findings.extend(lint_workflow(f.read_text(encoding="utf-8"), str(f)))
    for fnd in findings:
        print(fnd)
    print(f"lint_workflow_plumbing: {len(files)} file(s), "
          f"{len(findings)} finding(s)")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
