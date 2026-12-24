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
import base64
import json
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

# ---- wit-tree fingerprint (2026-12-24 #12096/#12449 blindness fix) ----

class TreeClient:
    """Fake client that answers the wit dir listing; anything else -> None."""
    def __init__(self, entries):
        self.entries = entries
        self.last_path = None

    def get(self, path):
        self.last_path = path
        if ("contents/" + mod.HOST_WIT_DIR) in path:
            return self.entries
        return None


def tree_entry(name, sha, kind="file"):
    return {"name": name, "sha": sha, "type": kind}


A_SHA = "a" * 40
B_SHA = "b" * 40
C_SHA = "c" * 40
base_entries = [tree_entry("plugin.wit", A_SHA), tree_entry("views.wit", B_SHA)]

# Case 13: fingerprint is stable across order, changes on any change.
t1 = mod.fetch_host_sdk_wit_tree(TreeClient(base_entries))
t2 = mod.fetch_host_sdk_wit_tree(TreeClient(list(reversed(base_entries))))
check("case13 fingerprint stable", t1["fingerprint"] == t2["fingerprint"])
tree_client = TreeClient(base_entries)
mod.fetch_host_sdk_wit_tree(tree_client)
check("case13 dir path requested",
      mod.HOST_WIT_DIR in tree_client.last_path, tree_client.last_path)
added = base_entries + [tree_entry("editor-tab-title.wit", C_SHA)]
t3 = mod.fetch_host_sdk_wit_tree(TreeClient(added))
check("case13 new file changes fingerprint",
      t3["fingerprint"] != t1["fingerprint"])
t4 = mod.fetch_host_sdk_wit_tree(TreeClient(
    [tree_entry("plugin.wit", A_SHA), tree_entry("views.wit", C_SHA)]))
check("case13 modified file changes fingerprint",
      t4["fingerprint"] != t1["fingerprint"])
check("case13 empty dir -> None",
      mod.fetch_host_sdk_wit_tree(TreeClient([])) is None)
check("case13 non-list -> None",
      mod.fetch_host_sdk_wit_tree(TreeClient({"message": "nf"})) is None)
check("case13 subdirs ignored",
      mod.fetch_host_sdk_wit_tree(TreeClient(
          base_entries + [tree_entry("sub", C_SHA, kind="dir")]))["count"] == 2)

# Case 14: baseline migration — existing bucket WITHOUT wit_tree key
# (pre-#12449 plugin.wit-blob baseline) must adopt the tree silently.
state = {"host_sdk": {"wit": {"version": "1.26.0", "blob_sha": A_SHA},
                      "releases": {}}}
events = []
mod.process_host_sdk(TreeClient(base_entries), state, [], True, events)
bucket = state["host_sdk"]
check("case14 migration silent", events == [], events)
check("case14 tree recorded", bucket["wit_tree"]["count"] == 2)

# Case 15: after migration, a NEW wit file (editor-tab-title.wit) fires
# a wit_tree event naming the added file.
events = []
mod.process_host_sdk(TreeClient(added), state, [], True, events)
check("case15 event fired", len(events) == 1, events)
event = events[0]
check("case15 kind/type", event["type"] == "host_sdk_change"
      and event["kind"] == "wit_tree", event)
check("case15 added file named",
      event["added"] == ["editor-tab-title.wit"], event.get("added"))
check("case15 modified/removed empty",
      event["modified"] == [] and event["removed"] == [])

# Case 16: removal and modification also detected (separately).
state2 = {"host_sdk": {"wit_tree": {"fingerprint": t1["fingerprint"],
                                    "files": {"plugin.wit": A_SHA,
                                              "views.wit": B_SHA},
                                    "count": 2},
                       "releases": {}}}
events = []
mod.process_host_sdk(TreeClient([tree_entry("plugin.wit", A_SHA)]),
                     state2, [], True, events)
check("case16 removal detected",
      len(events) == 1 and events[0]["removed"] == ["views.wit"], events)

state3 = {"host_sdk": {"wit_tree": {"fingerprint": t1["fingerprint"],
                                    "files": {"plugin.wit": A_SHA,
                                              "views.wit": B_SHA},
                                    "count": 2},
                       "releases": {}}}
events = []
mod.process_host_sdk(TreeClient(
    [tree_entry("plugin.wit", A_SHA), tree_entry("views.wit", C_SHA)]),
    state3, [], True, events)
check("case16 modification detected",
      len(events) == 1 and events[0]["modified"] == ["views.wit"], events)

# Case 17: fresh bucket (no host_sdk at all) — silent baseline for tree.
state4 = {}
events = []
mod.process_host_sdk(TreeClient(base_entries), state4, [], True, events)
check("case17 fresh bucket silent", events == []
      and state4["host_sdk"]["wit_tree"]["count"] == 2)

# Case 18: wit-tree fetch failure must keep the existing tree baseline
# (no event, no wipe), while plugin.wit version tracking still runs.
state5 = {"host_sdk": {"wit": {"version": "1.25.0", "blob_sha": "old"},
                       "wit_tree": {"fingerprint": "keep", "files": {"x": "y"},
                                    "count": 1},
                       "releases": {}}}


class FailTreeClient(TreeClient):
    def get(self, path):
        if path.endswith("/plugin.wit"):
            # Single-file wit fetch (contents payload dict).
            return {
                "name": "plugin.wit",
                "sha": A_SHA,
                "content": base64.b64encode(
                    b"package openidea:plugin@1.26.0;").decode("ascii"),
            }
        if ("contents/" + mod.HOST_WIT_DIR) in path:
            return None  # tree fetch fails
        return super().get(path)


client = FailTreeClient(base_entries)
events = []
mod.process_host_sdk(client, state5, [], True, events)
tree = state5["host_sdk"]["wit_tree"]
check("case18 tree kept on fetch failure",
      tree["fingerprint"] == "keep" and tree["files"] == {"x": "y"},
      tree)
# plugin.wit version DID change (1.25.0 -> 1.26.0) so a wit_version event
# fires; the point is that NO wit_tree event fires and the tree baseline
# survives the failed tree fetch.
wit_events = [e for e in events if e.get("kind") == "wit_tree"]
check("case18 no wit_tree events", wit_events == [], events)
check("case18 tree untouched",
      len(state5["host_sdk"]["wit_tree"]["files"]) == 1)
wit = state5["host_sdk"]["wit"]
check("case18 wit still updated", wit["version"] == "1.26.0"
      and wit["blob_sha"] == A_SHA, wit)

# ---- tracked host-issue recheck (host.json investigated list) ----

def investigated_entry(number, state=None, comments=None, **kw):
    entry = {"number": number, "title": "t", "type": "new_issue"}
    entry.update(kw)
    if state is not None:
        entry["state"] = state
    if comments is not None:
        entry["comments"] = comments
    return entry


class IssueClient:
    """Maps issue numbers to dicts; answers issue + comments endpoints."""
    def __init__(self, issues):
        self.issues = issues  # {number: issue dict}
        self.comment_log = {}  # {number: [comments]}
        for number, item in issues.items():
            self.comment_log[number] = [{
                "id": 1, "body": "c1", "created_at": "2026-12-23T00:00:00Z",
                "user": {"login": "l0ng-ai"},
                "html_url": "https://example.com/c1",
            }]

    def get(self, path):
        if path.startswith("repos/%s/issues/" % mod.HOST_REPO):
            rest = path[len("repos/%s/issues/" % mod.HOST_REPO):]
            if "/" in rest:
                number_part, tail = rest.split("/", 1)
                number = int(number_part)
                if tail.startswith("comments"):
                    return self.comment_log.get(number, [])
                return None
            try:
                return self.issues.get(int(rest))
            except ValueError:
                return None
        return None


issue_ok = {"number": 12096, "state": "closed", "title": "tab title",
            "html_url": "https://example.com/12096",
            "user": {"login": "springeye"}, "created_at": "2026-12-22T03:13:16Z"}
client = IssueClient({12096: issue_ok})
events, updates = mod.tracked_host_issue_events(
    client, [investigated_entry(12096, state="open", comments=1)])
check("case19 closed detected", any(
    e["type"] == "host_issue_state_change" and e["to_state"] == "closed"
    for e in events), events)
check("case19 update recorded", updates["12096"]["state"] == "closed"
      and updates["12096"]["comments"] == 1)

# Case 20: unchanged open issue, same comment count -> no events, still updated.
issue_open = dict(issue_ok, state="open")
client = IssueClient({12096: issue_open})
events, updates = mod.tracked_host_issue_events(
    client, [investigated_entry(12096, state="open", comments=1,
                                last_checked_at="2026-12-24T00:00:00Z")])
check("case20 quiet when unchanged", events == [], events)
check("case20 last_checked advanced",
      updates["12096"]["last_checked_at"] >= "2026-12-24T00:00:00Z")

# Case 21: new comment after last_checked_at fires issue_comment event.
later_comment = {"id": 2, "body": "new", "created_at": "2026-12-24T12:00:00Z",
                 "user": {"login": "l0ng-ai"},
                 "html_url": "https://example.com/c2"}
client = IssueClient({12096: issue_open})
client.comment_log[12096] = [client.comment_log[12096][0], later_comment]
events, updates = mod.tracked_host_issue_events(
    client, [investigated_entry(12096, state="open", comments=1,
                                last_checked_at="2026-12-24T00:00:00Z")])
check("case21 new comment detected", any(
    e["type"] == "issue_comment" and e.get("source") == "tracked_recheck"
    and e["comment_id"] == 2 for e in events), events)

# Case 22: reopened issue (open -> closed -> open) fires state change.
client = IssueClient({12096: issue_open})
events, updates = mod.tracked_host_issue_events(
    client, [investigated_entry(12096, state="closed", comments=1)])
check("case22 reopen detected", any(
    e["type"] == "host_issue_state_change" and e["to_state"] == "open"
    for e in events), events)

# Case 23: unknown issue number / bad entries are skipped safely.
client = IssueClient({})
events, updates = mod.tracked_host_issue_events(
    client, [investigated_entry(99999), {"number": "x"}, "junk", None])
check("case23 bad entries skipped", events == [] and updates == {},
      (events, updates))

# Case 24: update_host_json_tracked — atomic update of matching entries
# plus a note; load_host_investigated round-trips.
import tempfile
tmpdir = tempfile.mkdtemp()
hj = Path(tmpdir) / "host.json"
hj.write_text(json.dumps({
    "repo": mod.HOST_REPO,
    "investigated": [investigated_entry(12096, state="open", comments=1)],
    "notes": ["old note"],
}, ensure_ascii=False, indent=1), encoding="utf-8")
ok = mod.update_host_json_tracked(hj, {
    "12096": {"state": "closed", "comments": 2,
              "last_checked_at": "2026-12-24T15:00:00Z"}})
check("case24 update ok", ok is True)
reloaded = json.loads(hj.read_text(encoding="utf-8"))
entry = reloaded["investigated"][0]
check("case24 entry updated", entry["state"] == "closed"
      and entry["comments"] == 2
      and entry["last_checked_at"] == "2026-12-24T15:00:00Z")
check("case24 note appended", len(reloaded["notes"]) == 2)
check("case24 load round-trip",
      mod.load_host_investigated(hj)[0]["number"] == 12096)
check("case24 missing file tolerated",
      mod.load_host_investigated(Path(tmpdir) / "nope.json") == [])
check("case24 stray tmp removed", not any(
    p.name.startswith("host.json.tmp") for p in Path(tmpdir).iterdir()))

print("all cases passed")
