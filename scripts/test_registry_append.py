#!/usr/bin/env python3
"""Offline tests for scripts/registry_append.py (stdlib only, no network).

Builds throwaway git repos in a temp dir:
  upstream.git  bare "community registry" repo
  origin.git    bare clone of it (the publisher's "fork")
  seed          working clone used to churn upstream main and origin branches
  work          the registry-dir clone handed to registry_append.py

Cases:
  a) first append inserts the entry in ascending position
  b) re-running with the same version SKIPs and does not duplicate
  c) push-rejection retry: a pre-push hook in `work` simulates a concurrent
     publisher by advancing upstream main AND force-pushing origin's
     publish/<ver> between attempt 1 and 2; the script must recover and land
     the entry rebased on the advanced upstream main
  d) missing registry toml fails cleanly (exit code 2)

Run: python scripts/test_registry_append.py
"""

from __future__ import annotations

import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "registry_append.py"
TOML_REL = "plugins/springeye.kotlin-toolchain.toml"
VERSION_RE = re.compile(r'(?m)^\s*version\s*=\s*"([^"]+)"\s*$')
NL = chr(10)


def sh(*args, cwd):
    proc = subprocess.run(args, cwd=str(cwd), text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if proc.returncode != 0:
        raise AssertionError(
            "command failed: " + " ".join(args) + NL
            + "cwd: " + str(cwd) + NL + proc.stdout + NL + proc.stderr
        )
    return proc.stdout


def sh_ok(*args, cwd):
    """Run a command expected to fail; assert it does."""
    proc = subprocess.run(args, cwd=str(cwd), text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return proc


def run_script(work, version, url, sha, upstream_url):
    return subprocess.run(
        [sys.executable, str(SCRIPT), "--version", version,
         "--asset-url", url, "--sha256", sha,
         "--registry-dir", str(work),
         "--upstream-url", str(upstream_url)],
        text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )


def toml_text(repo, ref):
    return sh("git", "show", ref + ":" + TOML_REL, cwd=repo)


def versions_of(text):
    return VERSION_RE.findall(text)


def assert_ascending_no_dup(vs):
    assert vs == sorted(vs, key=version_key), "not ascending: " + str(vs)
    assert len(set(vs)) == len(vs), "duplicates: " + str(vs)


def version_key(v):
    parts = []
    for piece in v.split("."):
        parts.append((0, int(piece), "") if piece.isdigit() else (1, 0, piece))
    return tuple(parts)


def initial_toml():
    sha_a, sha_b = "a" * 64, "b" * 64
    return (
        "[[versions]]" + NL
        + 'version = "0.1.4"' + NL
        + 'package = "https://example.invalid/p/0.1.4.oiplugin"' + NL
        + 'sha256 = "' + sha_a + '"' + NL + NL
        + "[[versions]]" + NL
        + 'version = "0.1.5"' + NL
        + 'package = "https://example.invalid/p/0.1.5.oiplugin"' + NL
        + 'sha256 = "' + sha_b + '"' + NL
    )


def setup(root, with_toml=True):
    upstream = root / "upstream.git"
    origin = root / "origin.git"
    seed = root / "seed"
    work = root / "work"
    sh("git", "init", "--bare", "-b", "main", "upstream.git", cwd=root)
    sh("git", "init", "-b", "main", "seed", cwd=root)
    sh("git", "config", "user.name", "seed-bot", cwd=seed)
    sh("git", "config", "user.email", "seed@example.invalid", cwd=seed)
    (seed / "plugins").mkdir()
    (seed / "README.md").write_text("throwaway registry" + NL, encoding="utf-8")
    if with_toml:
        (seed / TOML_REL).write_text(initial_toml(), encoding="utf-8")
    sh("git", "add", "-A", cwd=seed)
    sh("git", "commit", "-m", "initial registry state", cwd=seed)
    sh("git", "remote", "add", "up", str(upstream), cwd=seed)
    sh("git", "remote", "add", "orig", str(origin), cwd=seed)
    sh("git", "push", "up", "main", cwd=seed)
    sh("git", "clone", "--bare", "upstream.git", "origin.git", cwd=root)
    sh("git", "clone", "-b", "main", str(origin), "work", cwd=root)
    sh("git", "remote", "add", "upstream", str(upstream), cwd=work)
    sh("git", "config", "user.name", "work-bot", cwd=work)
    sh("git", "config", "user.email", "work@example.invalid", cwd=work)
    return upstream, origin, seed, work


def install_churn_hook(root, seed, work):
    """pre-push hook: on first push from `work`, advance upstream main and
    force-push that tip to origin's publish branch (concurrent publisher)."""
    advance = root / "advance.py"
    fslash = lambda p: str(p).replace(chr(92), "/")
    advance_lines = [
        "import subprocess",
        "SEED = " + repr(fslash(seed)),
        "def g(*a): subprocess.run(('git', '-C', SEED) + a, check=True)",
        "g('fetch', 'up')",
        "g('reset', '--hard', 'up/main')",
        "open(SEED + '/churn.txt', 'a', encoding='utf-8').write('upstream advanced' + chr(10))",
        "g('add', '-A')",
        "g('commit', '-m', 'upstream advanced by test hook')",
        "g('push', 'up', 'main')",
        "g('push', 'orig', 'main:refs/heads/publish/0.1.7', '--force')",
    ]
    advance.write_text(NL.join(advance_lines) + NL, encoding="utf-8")
    hook = root / "hooks" / "pre-push"
    (root / "hooks").mkdir(exist_ok=True)
    hook_lines = [
        "#!/bin/sh",
        "if [ -f " + repr(fslash(root / "adv_done")) + " ]; then exit 0; fi",
        "touch " + repr(fslash(root / "adv_done")),
        "exec " + repr(sys.executable.replace(chr(92), "/")) + " " + repr(fslash(advance)),
    ]
    hook.write_text(NL.join(hook_lines) + NL, encoding="utf-8")
    hook.chmod(0o755)
    # Local core.hooksPath beats any global override (e.g. user-level config).
    sh("git", "config", "core.hooksPath", str(root / "hooks"), cwd=work)


def main():
    root = Path(tempfile.mkdtemp(prefix="reg_append_test_"))
    failures = []
    try:
        # --- case a: first append, ascending position -----------------------
        _, origin, seed, work = setup(root)
        upstream_url = root / "upstream.git"
        r = run_script(work, "0.1.6", "https://example.invalid/p/0.1.6.oiplugin", "c" * 64, upstream_url)
        assert r.returncode == 0, "case a rc=" + str(r.returncode) + NL + r.stderr
        assert r.stdout.strip().endswith("APPEND"), "case a stdout=" + r.stdout
        vs = versions_of(toml_text(work, "publish/0.1.6"))
        assert vs == ["0.1.4", "0.1.5", "0.1.6"], "case a versions=" + str(vs)
        assert_ascending_no_dup(vs)
        print("PASS a: first append inserts in ascending position ->", vs)

        # --- case b: idempotent SKIP after the registry merges the PR -------
        # Merge the pushed publish branch into the (fake) registry main, as
        # the real registry would, then re-run for the same version.
        sh("git", "fetch", "orig", "publish/0.1.6", cwd=seed)
        sh("git", "merge", "--ff-only", "FETCH_HEAD", cwd=seed)
        sh("git", "push", "up", "main", cwd=seed)
        r = run_script(work, "0.1.6", "https://example.invalid/p/0.1.6.oiplugin", "c" * 64, upstream_url)
        assert r.returncode == 0, "case b rc=" + str(r.returncode) + NL + r.stderr
        assert r.stdout.strip().endswith("SKIP"), "case b stdout=" + r.stdout
        vs2 = versions_of(toml_text(work, "publish/0.1.6"))
        assert vs2 == vs, "case b duplicate/changed: " + str(vs2)
        print("PASS b: same version again -> SKIP, no duplicate ->", vs2)

        # --- case c: push rejection + advanced upstream, retry recovers -----
        install_churn_hook(root, seed, work)
        r = run_script(work, "0.1.7", "https://example.invalid/p/0.1.7.oiplugin", "d" * 64, upstream_url)
        assert r.returncode == 0, "case c rc=" + str(r.returncode) + NL + r.stdout + NL + r.stderr
        assert r.stdout.strip().endswith("APPEND"), "case c stdout=" + r.stdout
        assert "rejected" in r.stderr, "case c: expected a rejection+retry, stderr=" + r.stderr
        vs3 = versions_of(toml_text(work, "publish/0.1.7"))
        assert vs3 == ["0.1.4", "0.1.5", "0.1.6", "0.1.7"], "case c versions=" + str(vs3)
        assert_ascending_no_dup(vs3)
        # rebased onto the churned (advanced) upstream main
        sh("git", "fetch", "upstream", "main", cwd=work)
        sh("git", "merge-base", "--is-ancestor", "upstream/main", "publish/0.1.7", cwd=work)
        churn = toml_text  # placeholder to keep flake quiet
        assert "upstream advanced" in sh(
            "git", "show", "publish/0.1.7:churn.txt", cwd=work), "case c: not rebased on advanced main"
        # origin actually holds the entry
        sh("git", "fetch", "origin", cwd=work)
        assert "0.1.7" in versions_of(toml_text(work, "origin/publish/0.1.7"))
        print("PASS c: push rejection retried, entry landed rebased on advanced upstream ->", vs3)

        # --- case d: missing toml fails cleanly ------------------------------
        root2 = root / "no_toml"
        root2.mkdir()
        _, _, _, work2 = setup(root2, with_toml=False)
        r = run_script(work2, "0.2.0", "https://example.invalid/p/0.2.0.oiplugin", "e" * 64, root2 / "upstream.git")
        assert r.returncode == 2, "case d rc=" + str(r.returncode)
        assert "missing" in r.stderr, "case d stderr=" + r.stderr
        print("PASS d: missing toml -> exit 2 with clean error")
    except AssertionError as exc:
        failures.append(str(exc))
    finally:
        shutil.rmtree(root, ignore_errors=True)
    if failures:
        print("FAIL:")
        for f in failures:
            print("  " + f)
        sys.exit(1)
    print("ALL PASS")


if __name__ == "__main__":
    main()
