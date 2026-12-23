#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Offline self-test for the official_plugin union-baseline fix.

Reproduces the 2026-12-22 regression without network access:
  fetch_official_plugin_commit receives a multi-path union list whose first
  item is a STALE single-directory latest (older than the real newest), and
  must return the genuinely newest commit by author date, never the stale
  first item.
  process_official_plugin must, when a fetched commit is older than the
  recorded baseline (stale fetch / partial regression), keep the baseline,
  emit nothing, and remember the sha in ignored_shas.

Run: python scripts/test_official_plugin_watch.py
Exit 0 = all cases pass.
"""
import importlib.util
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location(
    "agent_patrol_watch", HERE / "agent-patrol-watch.py"
)
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)


class FakeClient:
    def __init__(self, payload):
        self.payload = payload
        self.last_path = None

    def get(self, path):
        self.last_path = path
        return self.payload


def commit(sha, date, message):
    return {
        "sha": sha,
        "commit": {"author": {"name": "Someone", "date": date}, "message": message},
        "html_url": "https://example.com/commit/" + sha,
        "date": date,
    }


def check(name, cond, detail=""):
    if not cond:
        print("FAIL: %s %s" % (name, detail))
        sys.exit(1)
    print("ok: %s" % name)


# Case 1: stale dir-latest first in the union list (regression scenario).
stale = commit("01770a2e" + "0" * 32, "2026-10-28T17:46:31Z",
               "[templates] KTC-5912 Update icons in templates.")
newest = commit("0b09b3f4" + "0" * 32, "2026-12-15T15:18:04Z",
                "[frontend] KTC-6106 Remove the PSI parser modules.")
payload = [stale, newest]
client = FakeClient(payload)
result = mod.fetch_official_plugin_commit(client)
check("case1 picks newest by date", result["sha"] == newest["sha"], result["sha"])
check("case1 scan depth requested", "per_page=" + str(mod.OFFICIAL_PLUGIN_SCAN_DEPTH)
      in client.last_path, client.last_path)

# Case 2: dates missing / malformed -> falls back to first item.
payload2 = [commit("a" * 40, None, "x"), commit("b" * 40, "garbage", "y")]
result2 = mod.fetch_official_plugin_commit(FakeClient(payload2))
check("case2 falls back without dates", result2["sha"] == "a" * 40, result2["sha"])

# Case 3: empty / malformed payload -> None.
check("case3 empty list", mod.fetch_official_plugin_commit(FakeClient([])) is None)
check("case3 dict payload", mod.fetch_official_plugin_commit(FakeClient({})) is None)

# Case 4: process_official_plugin — stale fetch older than baseline: keep
# baseline, no event, sha remembered.
state = {
    "official_plugin": {
        "latest": {"sha": newest["sha"], "date": newest["date"]},
    }
}
events = []
mod.process_official_plugin(state, stale, True, events)
bucket = state["official_plugin"]
check("case4 no event for stale", events == [], events)
check("case4 baseline kept", bucket["latest"]["sha"] == newest["sha"])
check("case4 sha remembered", stale["sha"] in bucket.get("ignored_shas", []))

# Case 5: same stale sha again later — still quiet (ignored_shas).
events = []
mod.process_official_plugin(state, stale, True, events)
check("case5 repeat stale quiet", events == [], events)

# Case 6: genuinely new commit (newer date) — event fires, baseline advances.
fresh = commit("c" * 40, "2026-12-21T10:00:00Z", "[frontend] real new commit")
events = []
mod.process_official_plugin(state, fresh, True, events)
check("case6 event for real new commit", len(events) == 1 and
      events[0]["type"] == "official_plugin_change", events)
check("case6 baseline advanced", state["official_plugin"]["latest"]["sha"] == fresh["sha"])

# Case 7: regression-repaired state with ignored_shas already containing the
# stale sha — no event, baseline untouched (post-repair steady state).
state = {
    "official_plugin": {
        "latest": {"sha": newest["sha"], "date": newest["date"]},
        "ignored_shas": [stale["sha"], newest["sha"]],
    }
}
events = []
mod.process_official_plugin(state, stale, True, events)
check("case7 ignored sha quiet", events == [] and
      state["official_plugin"]["latest"]["sha"] == newest["sha"])

# Case 8: fresh bucket (no baseline) — silent baseline, no event.
state = {}
events = []
mod.process_official_plugin(state, newest, True, events)
check("case8 silent baseline", events == [] and
      state["official_plugin"]["latest"]["sha"] == newest["sha"])

# Case 9: no date in new commit but sha differs and not ignored — old
# behavior would regress if date missing; with date-less fetch (0.0) the
# guard treats it as not-newer and keeps the baseline.
nodate = commit("d" * 40, None, "?")
state = {
    "official_plugin": {"latest": {"sha": newest["sha"], "date": newest["date"]}}
}
events = []
mod.process_official_plugin(state, nodate, True, events)
check("case9 dateless fetch cannot regress", events == [] and
      state["official_plugin"]["latest"]["sha"] == newest["sha"])

# Case 10: is_watcher_invocation — only this script's --watch invocations
# are killable peers; --once runs (automation daily fallback), the PowerShell
# wrapper, and unrelated scripts are never matched.
name = "agent-patrol-watch.py"
check("case10 watch matched",
      mod.is_watcher_invocation("python scripts/agent-patrol-watch.py --watch", name))
check("case10 once never matched",
      not mod.is_watcher_invocation("python scripts/agent-patrol-watch.py --once", name))
check("case10 wrapper not matched",
      not mod.is_watcher_invocation("pwsh -File scripts/watch-prs-issues.ps1 --watch", name))
check("case10 other script not matched",
      not mod.is_watcher_invocation("python fix_official_union_baseline.py --watch", name))
check("case10 empty cmdline not matched",
      not mod.is_watcher_invocation("", name))

# Case 11: kill_stale_watchers with a mocked process list — kills only other
# --watch peers, skips self pid and --once runs.
fake_procs = [
    {"pid": 111, "cmdline": "python scripts/agent-patrol-watch.py --watch"},
    {"pid": 222, "cmdline": "python scripts/agent-patrol-watch.py --once"},
    {"pid": 333, "cmdline": "pwsh -File scripts/watch-prs-issues.ps1"},
    {"pid": 444, "cmdline": "python C:/other/agent-patrol-watch.py --watch --interval 60"},
]
orig_list, orig_getpid, orig_kill = (
    mod.list_script_processes, os.getpid, None,
)
killed_pids = []
mod.list_script_processes = lambda: fake_procs
os.getpid = lambda: 111
orig_taskkill = mod.subprocess.run
mod.subprocess.run = lambda cmd, **kw: killed_pids.append(cmd[-1])
try:
    killed = mod.kill_stale_watchers()
finally:
    mod.list_script_processes = orig_list
    os.getpid = orig_getpid
    mod.subprocess.run = orig_taskkill
check("case11 kills only watch peers", killed == [444], killed)
check("case11 self skipped", 111 not in killed)
check("case11 once skipped", 222 not in killed)
check("case11 wrapper skipped", 333 not in killed)

# Case 12: constant demotion — core-intellij is out of the watch list.
check("case12 core-intellij removed",
      "sources/core-intellij" not in mod.OFFICIAL_PLUGIN_SOURCE_PATHS,
      mod.OFFICIAL_PLUGIN_SOURCE_PATHS)
check("case12 templates kept",
      "sources/amper-project-templates" in mod.OFFICIAL_PLUGIN_SOURCE_PATHS)

print("all cases passed")
