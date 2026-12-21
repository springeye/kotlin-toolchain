#!/usr/bin/env python3
"""Tests for scripts/lint_workflow_plumbing.py (stdlib only).

The checker is exercised with inline YAML strings so no repo file is ever
mutated. One additional test lints the repo's real .github/workflows/
(read-only) to guarantee the gate passes on current state.

Run: python scripts/test_lint_workflow_plumbing.py
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lint_workflow_plumbing as lwp


VALID = """\
name: CI
on:
  push:
    branches: [main]
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Run script
        run: python scripts/extract_schema_data.py --check
"""


class RuleATests(unittest.TestCase):
    def test_workspace_ref_without_checkout_fails(self):
        yaml = """\
name: X
jobs:
  release:
    runs-on: ubuntu-latest
    steps:
      - name: Append
        run: |
          out="$(python3 "$GITHUB_WORKSPACE/scripts/registry_append.py" \\
            --version v1)"
"""
        findings = lwp.lint_workflow(yaml, "x.yml")
        rules = [f.rule for f in findings]
        self.assertIn("A", rules)
        a = next(f for f in findings if f.rule == "A")
        self.assertEqual(a.job, "release")

    def test_workspace_ref_with_checkout_passes(self):
        yaml = """\
name: X
jobs:
  release:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Append
        run: python3 "$GITHUB_WORKSPACE/scripts/registry_append.py"
"""
        self.assertEqual(lwp.lint_workflow(yaml, "x.yml"), [])

    def test_workspace_ref_without_slash_is_not_rule_a(self):
        # $GITHUB_WORKSPACE alone (no path separator) is out of scope.
        yaml = """\
name: X
jobs:
  j:
    runs-on: ubuntu-latest
    steps:
      - run: echo "$GITHUB_WORKSPACE"
"""
        self.assertEqual(lwp.lint_workflow(yaml, "x.yml"), [])

    def test_second_job_without_checkout_still_flagged(self):
        yaml = """\
name: X
jobs:
  a:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: echo "$GITHUB_WORKSPACE/scripts/extract_schema_data.py"
  b:
    runs-on: ubuntu-latest
    steps:
      - run: echo "$GITHUB_WORKSPACE/scripts/extract_schema_data.py"
"""
        findings = lwp.lint_workflow(yaml, "x.yml")
        self.assertEqual([f.rule for f in findings], ["A"])
        self.assertEqual(findings[0].job, "b")


class RuleBTests(unittest.TestCase):
    def test_missing_script_fails(self):
        yaml = """\
name: X
jobs:
  j:
    runs-on: ubuntu-latest
    steps:
      - run: python scripts/does_not_exist.py
"""
        findings = lwp.lint_workflow(yaml, "x.yml")
        self.assertEqual([f.rule for f in findings], ["B"])
        self.assertIn("scripts/does_not_exist.py", findings[0].message)

    def test_existing_script_passes(self):
        yaml = """\
name: X
jobs:
  j:
    runs-on: ubuntu-latest
    steps:
      - run: python scripts/extract_schema_data.py --check
"""
        self.assertEqual(lwp.lint_workflow(yaml, "x.yml"), [])

    def test_script_ref_in_comment_still_checked(self):
        # References inside run-block comments count: a moved script breaks
        # the reader even when only mentioned in a comment.
        yaml = """\
name: X
jobs:
  j:
    runs-on: ubuntu-latest
    steps:
      - run: echo hi  # see scripts/nope_missing.py
"""
        self.assertEqual([f.rule for f in lwp.lint_workflow(yaml, "x.yml")],
                         ["B"])


class NonRegressionTests(unittest.TestCase):
    def test_current_repo_workflows_are_clean(self):
        root = Path(lwp.REPO_ROOT)
        files = sorted((root / ".github" / "workflows").glob("*.yml"))
        self.assertTrue(files, "no workflow files found")
        findings = []
        for f in files:
            findings.extend(lwp.lint_workflow(f.read_text(encoding="utf-8"),
                                              str(f)))
        self.assertEqual(findings, [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
