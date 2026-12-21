#!/usr/bin/env python3
"""Append a [[versions]] entry for a new release to the registry fork and push.

Extracted from .github/workflows/publish.yml (registry-pr job) so the logic is
committed, reviewable and locally testable via scripts/test_registry_append.py.
Stdlib only.

Behavior:
  1. Idempotent upstream remote setup: `gh repo clone` of a fork already
     registers an `upstream` remote, so a bare `git remote add` aborts the
     step (Publish run 50715574782). Add when missing, else set-url.
  2. Per attempt (max 3): fetch upstream main fresh, rebuild
     publish/<version> on it (never append against a stale main -- PR #912),
     skip cleanly if the version is already registered, else insert the
     [[versions]] entry in ascending version order (with a sanity check),
     commit, fetch origin (refresh force-with-lease baselines), push.
  3. On push rejection: retry with fresh upstream/origin state; the retry
     rebuilds the branch and replays the append.

Structured stdout result: APPEND / SKIP / FAILED (last line).
Exit codes: 0 = appended or skipped; 1 = push rejected after all retries;
2 = clean precondition failure (missing registry toml, git command error).
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

UPSTREAM_URL = "https://github.com/l0ng-ai/openidea-plugins.git"
TOML_PATH = Path("plugins") / "springeye.kotlin-toolchain.toml"
ENTRY_RE = re.compile(r'(?m)^\[\[versions\]\]\s*version\s*=\s*"([^"]+)"')
BOT_NAME = "springeye-publish-bot"
BOT_EMAIL = "springeye-publish-bot@users.noreply.github.com"
MAX_ATTEMPTS = 3


class CleanFail(Exception):
    """A precondition or git failure that is not worth retrying."""


def git(repo: Path, *args: str, check: bool = True) -> subprocess.CompletedProcess:
    proc = subprocess.run(
        ("git",) + args, cwd=str(repo), text=True,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE,
    )
    if check and proc.returncode != 0:
        raise CleanFail("git " + " ".join(args) + " failed: " + proc.stderr.strip())
    return proc


def version_key(v: str) -> tuple:
    # Numeric-aware ordering ("0.1.10" > "0.1.9"); non-numeric parts sort after.
    parts = []
    for piece in v.split("."):
        parts.append((0, int(piece), "") if piece.isdigit() else (1, 0, piece))
    return tuple(parts)


def append_entry(text: str, version: str, url: str, sha256: str) -> tuple:
    """Return (new_text, status). status is SKIP when already registered."""
    if re.search(r'(?m)^\s*version\s*=\s*"' + re.escape(version) + r'"\s*$', text):
        return text, "SKIP"
    entry = (
        chr(10)
        + "[[versions]]" + chr(10)
        + 'version = "' + version + '"' + chr(10)
        + 'package = "' + url + '"' + chr(10)
        + 'sha256 = "' + sha256 + '"' + chr(10)
    )
    insert_at = len(text)
    for m in ENTRY_RE.finditer(text):
        if version_key(m.group(1)) > version_key(version):
            insert_at = m.start()
            break
    new_text = text[:insert_at] + entry + text[insert_at:]
    versions = [m.group(1) for m in ENTRY_RE.finditer(new_text)]
    keys = [version_key(v) for v in versions]
    if keys != sorted(keys):
        raise CleanFail("ascending-order sanity check failed: " + str(versions))
    if len(set(versions)) != len(versions):
        raise CleanFail("duplicate versions after append: " + str(versions))
    return new_text, "APPEND"


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description="Append a registry [[versions]] entry and push.")
    ap.add_argument("--version", required=True, help="plugin version, e.g. 0.1.6")
    ap.add_argument("--asset-url", required=True, help="release download URL for the package")
    ap.add_argument("--sha256", required=True, help="sha256 of the package")
    ap.add_argument("--registry-dir", required=True, help="cloned registry fork working dir")
    ap.add_argument(
        "--upstream-url", default=UPSTREAM_URL,
        help="community registry URL (injectable for tests)",
    )
    args = ap.parse_args(argv)
    repo = Path(args.registry_dir).resolve()
    upstream_url = args.upstream_url

    cur = git(repo, "remote", "get-url", "upstream", check=False)
    if cur.returncode != 0:
        git(repo, "remote", "add", "upstream", upstream_url)
    elif cur.stdout.strip() != upstream_url:
        git(repo, "remote", "set-url", "upstream", upstream_url)

    git(repo, "config", "user.name", BOT_NAME)
    git(repo, "config", "user.email", BOT_EMAIL)

    branch = "publish/" + args.version
    for attempt in range(1, MAX_ATTEMPTS + 1):
        # Never append against a stale main: fetch upstream at the moment of
        # the append, not from the initial clone (PR #912).
        git(repo, "fetch", "upstream", "main")
        git(repo, "checkout", "-B", branch, "upstream/main")
        toml = repo / TOML_PATH
        if not toml.is_file():
            raise CleanFail(
                str(TOML_PATH) + " missing: run the first-time publisher registration by hand first"
            )
        new_text, status = append_entry(
            toml.read_text(encoding="utf-8"), args.version, args.asset_url, args.sha256
        )
        if status == "SKIP":
            print("SKIP")
            return 0
        toml.write_text(new_text, encoding="utf-8", newline=chr(10))
        git(repo, "add", str(TOML_PATH))
        git(repo, "commit", "-m", "Update springeye.kotlin-toolchain to " + args.version)
        # Refresh lease baselines so a rejection from a concurrent publisher
        # is recoverable on the next attempt.
        git(repo, "fetch", "origin", "--prune")
        push = git(repo, "push", "--force-with-lease", "origin", branch, check=False)
        if push.returncode == 0:
            print("APPEND")
            return 0
        print(
            "push of " + branch + " rejected; retrying against fresh upstream/origin fetch"
            " (attempt " + str(attempt) + ")",
            file=sys.stderr,
        )
    print("FAILED")
    return 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except CleanFail as exc:
        print("error: " + str(exc), file=sys.stderr)
        sys.exit(2)
