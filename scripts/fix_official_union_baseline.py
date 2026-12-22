#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Offline repair for the official_plugin bucket in watch-state.json.

Run from the repo root after merging the watcher union-baseline fix:

    python scripts/fix_official_union_baseline.py

Repairs the baseline regression caused by the 2026-12-22 false union event:
`fetch_official_plugin_commit` took `data[0]` from a multi-path commits API
call, but GitHub's multi-`path` union match returned a stale single-directory
latest (01770a2e, 2026-10-28) as the first item, overwriting the real newest
baseline (0b09b3f4, 2026-12-15) in `official_plugin.latest`. This script sets
`latest` back to the audited-good commit and records known regression-window
shas under `ignored_shas` so the fixed `process_official_plugin` suppresses
events for them.

Idempotent: re-running makes no further changes.
"""
import json
import os
import subprocess
import sys
from pathlib import Path

GOOD_SHA = "0b09b3f467a82d1e6c145edaf560cdccee735f33"
IGNORED_SHAS = (
    "0b09b3f467a82d1e6c145edaf560cdccee735f33",
    "01770a2ebb8a8e3e3f69f26f9077729a2556422d",
)


def state_file_path():
    proc = subprocess.run(
        ["git", "rev-parse", "--git-common-dir"],
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
    )
    if proc.returncode != 0:
        raise SystemExit("not a git repository: %s" % proc.stderr.strip())
    common = proc.stdout.strip()
    p = Path(common)
    if not p.is_absolute():
        p = Path.cwd() / common
    return p / "agent-patrol" / "watch-state.json"


def main():
    path = state_file_path()
    if not path.exists():
        print("state file not found: %s (nothing to repair)" % path)
        return 1
    with open(path, "r", encoding="utf-8") as handle:
        state = json.load(handle)
    bucket = state.get("official_plugin")
    if not isinstance(bucket, dict):
        bucket = {}
        state["official_plugin"] = bucket

    changed = False
    latest = bucket.get("latest")
    if not isinstance(latest, dict) or latest.get("sha") != GOOD_SHA:
        old_meta = dict(latest) if isinstance(latest, dict) else {}
        old_meta.update({
            "sha": GOOD_SHA,
            "message_preview": "[frontend] KTC-6106 Remove the PSI parser modules",
            "author": "Stanislav Utikeev",
            "date": "2026-12-15T15:18:04Z",
            "html_url": "https://github.com/JetBrains/kotlin-toolchain/commit/" + GOOD_SHA,
            "repaired_at": __import__("datetime").datetime.now(
                __import__("datetime").timezone.utc
            ).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "repair_reason": "baseline regression from false union event 2026-12-22 "
                             "(multi-path commits API returned stale dir-latest first)",
        })
        bucket["latest"] = old_meta
        changed = True
        print("baseline restored -> %s" % GOOD_SHA[:8])

    ignored = bucket.setdefault("ignored_shas", [])
    for sha in IGNORED_SHAS:
        if sha not in ignored:
            ignored.append(sha)
            changed = True

    if changed:
        parent = path.parent
        parent.mkdir(parents=True, exist_ok=True)
        tmp = parent / (path.name + ".tmp.fix")
        with open(tmp, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(json.dumps(state, ensure_ascii=False, indent=2, sort_keys=True))
        os.replace(str(tmp), str(path))
        print("state written: %s" % path)
    else:
        print("no changes needed")
    print("official_plugin.latest.sha = %s" % bucket["latest"]["sha"])
    print("ignored_shas = %s" % bucket.get("ignored_shas"))
    return 0


if __name__ == "__main__":
    sys.exit(main())
