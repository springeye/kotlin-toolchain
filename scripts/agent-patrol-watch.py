#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""agent-patrol-watch.py - event detector for the AI patrol workflow.

Polls GitHub state for:
  * this repository (resolved from `git remote get-url origin`), and
  * automatic registry PRs on l0ng-ai/openidea-plugins (head repo owned by the
    origin owner, e.g. springeye/openidea-plugins or springeye/kotlin-toolchain,
    or branch publish/*), and
  * stable releases of the upstream JetBrains/kotlin-toolchain repository
    (prerelease/draft and `-dev-` builds are filtered out). A new stable
    release emits an `upstream_release` event that wakes the upgrade-adaptation
    patrol (diff-audit first, report before any code change), and
  * Issues and PRs on the host repository l0ng-ai/openidea, filtered for
    relevance to the maintainer (origin owner) or this plugin: the author is
    the origin owner, an assignee is the origin owner, or the title/body
    mentions `springeye` or `kotlin-toolchain`. Relevant host events wake the
    host patrol (investigate and report in Chinese; no GitHub writes or code
    changes without explicit maintainer confirmation), and
   * host capability updates: the SDK wit directory tree on l0ng-ai/openidea
     (`host_sdk_change`, kind `wit_tree`: any file added/removed/modified
     under the wit directory — e.g. PR #12449 adding editor-tab-title.wit)
     and the `package openidea:plugin@<ver>` declaration in plugin.wit
     (`host_sdk_change`, kind `wit_version`) and
     new stable host releases/tags (`host_release`) — authoritative signals
     for the host-capability patrol — and the latest commit touching the
     official JetBrains plugin sources (`sources/frontend`,
     `sources/frontend-api`,
     `sources/amper-project-wizard`, `sources/amper-project-templates`) on
     JetBrains/kotlin-toolchain (`official_plugin_change`) for the
     official-parity patrol.

On real events it prints one JSON object to stdout and exits with code 2 (watch
mode) or prints the JSON and exits 2 (--once). With no events, --watch stays
silent and keeps polling, --once prints {"event": false, "events": []} and
exits 0.

State lives at `<git-common-dir>/agent-patrol/watch-state.json` (not committed)
and is written atomically (temp file + os.replace). The first run only records
a baseline and reports "已建立基线，无事件".

API access uses `gh api` when `gh` is on PATH and authenticated; otherwise it
falls back to unauthenticated urllib requests against api.github.com (proxy env
vars are honored automatically by urllib). In anonymous mode each round uses
at most two base endpoints per round, rotated modulo 6: [issues, open pulls],
[action runs, registry pulls], [upstream releases], [host issues/PRs],
[host SDK wit + releases], [official plugin sources]; on-demand detail fetches
happen only for items that changed. Rate limit responses (403/429) double the next watch interval up
to 1800 seconds.

Python 3.8+, standard library only.
"""
import argparse
import base64
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

REGISTRY_REPO = "l0ng-ai/openidea-plugins"
UPSTREAM_REPO = "JetBrains/kotlin-toolchain"
HOST_REPO = "l0ng-ai/openidea"
HOST_WIT_PATH = "sdk/rust/openidea-plugin/wit/plugin.wit"
HOST_WIT_DIR = "sdk/rust/openidea-plugin/wit"
OFFICIAL_PLUGIN_SOURCE_PATHS = (
    "sources/frontend",
    "sources/frontend-api",
    "sources/amper-project-wizard",
    "sources/amper-project-templates",
)
# `sources/core-intellij` was dropped from the watch list on 2026-12-23: the
# directory was emptied upstream on 2026-12-21 (KTC-6106 removed the IntelliJ
# platform code), so it no longer produces new commits — keeping it only let
# its stale dir-latest commit surface in the multi-path union and interfere
# with baseline tracking (see the 2026-12-22 regression note below).
# `sources/amper-project-templates` stays: templates remain live upstream.
# Multi-path commits API union matches are not ordered globally by date, so a
# small window is inspected and the newest author date wins (see
# fetch_official_plugin_commit; regression observed 2026-12-22).
OFFICIAL_PLUGIN_SCAN_DEPTH = 30
WIT_PACKAGE_RE = re.compile(r"package\s+openidea:plugin@([0-9]+\.[0-9]+\.[0-9]+)")
EXIT_EVENT = 2
DEFAULT_INTERVAL = 300
MAX_BACKOFF_INTERVAL = 1800
FAILURE_CONCLUSIONS = ("failure", "timed_out", "startup_failure")
STATE_VERSION = 1


class ApiError(Exception):
    def __init__(self, message, status=None, rate_limited=False):
        super().__init__(message)
        self.status = status
        self.rate_limited = rate_limited


def iso_now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_ts(value):
    if not value:
        return 0.0
    text = str(value).strip()
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        return 0.0
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return dt.timestamp()


def subtract_seconds(iso_value, seconds):
    if not iso_value:
        return None
    text = str(iso_value).strip()
    if text.endswith("Z"):
        text = text[:-1] + "+00:00"
    try:
        dt = datetime.fromisoformat(text)
    except ValueError:
        return None
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    dt = datetime.fromtimestamp(dt.timestamp() - seconds, timezone.utc)
    return dt.strftime("%Y-%m-%dT%H:%M:%SZ")


def body_preview(body, limit=200):
    text = (body or "").strip()
    if len(text) > limit:
        text = text[:limit] + "..."
    return text


# --------------------------------------------------------------------------
# git / paths
# --------------------------------------------------------------------------

def repo_root():
    return Path(__file__).resolve().parent.parent


def run_git(args):
    proc = subprocess.run(
        ["git"] + args,
        cwd=str(repo_root()),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )
    if proc.returncode != 0:
        raise RuntimeError("git %s failed: %s" % (" ".join(args), proc.stderr.strip()))
    return proc.stdout.strip()


def parse_github_repo(url):
    text = (url or "").strip()
    if text.startswith("git@") and ":" in text:
        text = text.split(":", 1)[1]
    elif "://" in text:
        text = text.split("://", 1)[1]
        if "/" in text:
            host, rest = text.split("/", 1)
            if "@" in host:
                host = host.split("@", 1)[1]
            text = rest
    if text.endswith(".git"):
        text = text[:-4]
    text = text.strip("/")
    parts = [p for p in text.split("/") if p]
    if len(parts) < 2:
        raise RuntimeError("cannot parse GitHub repo from origin URL: %s" % url)
    return parts[0] + "/" + parts[1]


def resolve_origin_repo():
    return parse_github_repo(run_git(["remote", "get-url", "origin"]))


def state_file_path():
    common = run_git(["rev-parse", "--git-common-dir"])
    common_path = Path(common)
    if not common_path.is_absolute():
        common_path = (repo_root() / common_path).resolve()
    return common_path / "agent-patrol" / "watch-state.json"


def load_state(path):
    if not path.exists():
        return None
    try:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError) as exc:
        print("警告: 状态文件不可读，重新建立基线: %s" % exc, file=sys.stderr)
        return None
    if not isinstance(data, dict):
        return None
    return data


def save_state(path, state):
    parent = path.parent
    parent.mkdir(parents=True, exist_ok=True)
    tmp_path = parent / (path.name + ".tmp." + str(os.getpid()))
    payload = json.dumps(state, ensure_ascii=False, indent=2, sort_keys=True)
    try:
        with open(tmp_path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(payload)
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(str(tmp_path), str(path))
    except Exception:
        try:
            if tmp_path.exists():
                tmp_path.unlink()
        except OSError:
            pass
        raise


# --------------------------------------------------------------------------
# GitHub API client
# --------------------------------------------------------------------------

class GitHubClient:
    def __init__(self):
        self.has_gh = self._detect_gh()
        self.api_label = "gh" if self.has_gh else "anonymous"

    @staticmethod
    def _detect_gh():
        if not shutil.which("gh"):
            return False
        try:
            proc = subprocess.run(
                ["gh", "auth", "status"],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                timeout=20,
            )
            return proc.returncode == 0
        except Exception:
            return False

    def get(self, path):
        path = path.lstrip("/")
        if self.has_gh:
            return self._gh_get(path)
        return self._urllib_get(path)

    def _gh_get(self, path):
        cmd = ["gh", "api", "-H", "Accept: application/vnd.github+json", path]
        try:
            proc = subprocess.run(
                cmd,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                timeout=60,
            )
        except Exception as exc:
            raise ApiError("gh api failed: %s" % exc)
        if proc.returncode != 0:
            stderr = (proc.stderr or "").strip()
            low = stderr.lower()
            status = None
            for code in (429, 403, 401, 404, 422, 500, 502, 503):
                if ("HTTP %d" % code) in stderr:
                    status = code
                    break
            limited = ("rate limit" in low) or ("http 429" in low)
            if status == 403 and ("secondary rate" in low or "rate limit" in low):
                limited = True
            raise ApiError(
                "gh api %s: %s" % (path, stderr[:400]),
                status=status,
                rate_limited=limited,
            )
        out = (proc.stdout or "").strip()
        if not out:
            return None
        try:
            return json.loads(out)
        except ValueError as exc:
            raise ApiError("gh api returned non-JSON for %s: %s" % (path, exc))

    def _urllib_get(self, path):
        url = "https://api.github.com/" + path
        request = urllib.request.Request(
            url,
            headers={
                "Accept": "application/vnd.github+json",
                "User-Agent": "agent-patrol-watch/1.0",
                "X-GitHub-Api-Version": "2022-11-28",
            },
        )
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                raw = response.read().decode("utf-8")
                if not raw.strip():
                    return None
                return json.loads(raw)
        except urllib.error.HTTPError as exc:
            body = ""
            try:
                body = exc.read().decode("utf-8", "replace")
            except Exception:
                pass
            remaining = None
            try:
                remaining = exc.headers.get("X-RateLimit-Remaining") if exc.headers else None
            except Exception:
                remaining = None
            low = body.lower()
            limited = (
                exc.code == 429
                or ("rate limit" in low)
                or ("secondary rate" in low)
                or (exc.code == 403 and remaining == "0")
            )
            raise ApiError(
                "HTTP %s for %s: %s" % (exc.code, path, body[:300]),
                status=exc.code,
                rate_limited=limited,
            )
        except urllib.error.URLError as exc:
            raise ApiError("network error for %s: %s" % (path, exc.reason))
        except ValueError as exc:
            raise ApiError("invalid JSON for %s: %s" % (path, exc))


# --------------------------------------------------------------------------
# endpoint helpers
# --------------------------------------------------------------------------

def fetch_issues(client, repo, since=None):
    query = "state=all&sort=updated&direction=desc&per_page=100"
    if since:
        query += "&since=" + urllib.parse.quote(since)
    data = client.get("repos/%s/issues?%s" % (repo, query))
    return data if isinstance(data, list) else []


def fetch_open_pulls(client, repo):
    query = "state=open&sort=updated&direction=desc&per_page=100"
    data = client.get("repos/%s/pulls?%s" % (repo, query))
    return data if isinstance(data, list) else []


def fetch_actions_runs(client, repo):
    data = client.get("repos/%s/actions/runs?per_page=20" % repo)
    if isinstance(data, dict):
        runs = data.get("workflow_runs")
        if isinstance(runs, list):
            return runs
    return []


def fetch_registry_pulls(client):
    query = "state=all&sort=updated&direction=desc&per_page=50&base=main"
    data = client.get("repos/%s/pulls?%s" % (REGISTRY_REPO, query))
    return data if isinstance(data, list) else []


def is_stable_release(release):
    """True for a stable upstream release: not draft/prerelease, no `-dev-`."""
    if not isinstance(release, dict):
        return False
    if release.get("draft") or release.get("prerelease"):
        return False
    for value in (release.get("tag_name"), release.get("name")):
        if isinstance(value, str) and "-dev-" in value:
            return False
    return True


def fetch_upstream_releases(client):
    data = client.get("repos/%s/releases?per_page=30" % UPSTREAM_REPO)
    return data if isinstance(data, list) else []


def upstream_release_event(release):
    event = make_base_event("upstream_release", "upstream", UPSTREAM_REPO)
    event.update({
        "tag": release.get("tag_name"),
        "name": release.get("name"),
        "url": release.get("html_url"),
        "published_at": release.get("published_at"),
        "body_preview": body_preview(release.get("body")),
        "prerelease": False,
    })
    return event


def process_upstream_releases(state, releases, emit, events):
    """Record seen stable upstream releases; emit events for new ones.

    State compat: `upstream_releases` bucket missing (old state file or fresh
    baseline) means the newest stable release currently visible becomes the
    baseline silently — no event is emitted for it. A new stable release only
    produces an event once a baseline exists and its id is unseen.
    """
    bucket = state.get("upstream_releases")
    fresh_bucket = not isinstance(bucket, dict)
    bucket = bucket if isinstance(bucket, dict) else {}
    stable = [r for r in releases or [] if is_stable_release(r)]
    stable.sort(key=lambda r: parse_ts(r.get("published_at")), reverse=True)
    if fresh_bucket:
        # Baseline: record current latest stable release without events.
        for release in stable[:1]:
            bucket[str(release.get("id"))] = {
                "tag_name": release.get("tag_name"),
                "published_at": release.get("published_at"),
                "html_url": release.get("html_url"),
            }
        state["upstream_releases"] = bucket
        return
    for release in stable:
        release_id = release.get("id")
        if release_id is None:
            continue
        key = str(release_id)
        if key in bucket:
            continue
        if emit:
            # Only report releases published after the baseline was taken,
            # so a release already visible at baseline never fires an event.
            baseline_seen = max(
                (parse_ts(v.get("published_at")) for v in bucket.values()),
                default=0.0,
            )
            if parse_ts(release.get("published_at")) > baseline_seen:
                events.append(upstream_release_event(release))
        bucket[key] = {
            "tag_name": release.get("tag_name"),
            "published_at": release.get("published_at"),
            "html_url": release.get("html_url"),
        }
    state["upstream_releases"] = bucket


def fetch_host_sdk_wit(client):
    """Fetch the SDK wit package declaration from the host repository.

    Uses the contents API for a single file (no clone). Returns a dict with
    the parsed `package openidea:plugin@<ver>` version and the blob sha, or
    None when the fetch fails (the caller skips this round).
    """
    data = client.get("repos/%s/contents/%s" % (HOST_REPO, HOST_WIT_PATH))
    if not isinstance(data, dict):
        return None
    content = data.get("content") or ""
    text = ""
    if content:
        try:
            text = base64.b64decode(content).decode("utf-8", "replace")
        except Exception:
            text = ""
    match = WIT_PACKAGE_RE.search(text)
    return {
        "version": match.group(1) if match else None,
        "blob_sha": data.get("sha"),
    }


def fetch_host_sdk_wit_tree(client):
    """Fingerprint the whole SDK wit directory tree on the host repository.

    Uses the contents API on the wit directory (one call). The fingerprint is
    a sha256 over the sorted "name blob_sha" lines of all regular files, so
    ANY file added, removed, or modified under the directory changes the
    fingerprint (e.g. #12449 adding editor-tab-title.wit). Returns a dict
    {"fingerprint", "files": {"<name>": "<blob_sha>"}, "count"} or None when
    the fetch fails (the caller skips this round).
    """
    data = client.get("repos/%s/contents/%s" % (HOST_REPO, HOST_WIT_DIR))
    if not isinstance(data, list):
        return None
    files = {}
    for entry in data:
        if not isinstance(entry, dict) or entry.get("type") != "file":
            continue
        name = entry.get("name")
        sha = entry.get("sha")
        if name and sha:
            files[name] = sha
    if not files:
        return None
    canonical = "\n".join(
        name + " " + files[name] for name in sorted(files)
    )
    fingerprint = hashlib.sha256(canonical.encode("utf-8")).hexdigest()
    return {
        "fingerprint": fingerprint,
        "files": files,
        "count": len(files),
    }


def fetch_host_releases(client):
    data = client.get("repos/%s/releases?per_page=30" % HOST_REPO)
    return data if isinstance(data, list) else []


def process_host_sdk(client, state, releases, emit, events):
    """Track host SDK capability signals; emit events on change.

    Three signals, three event kinds (all scoped to the host SDK):
      * `host_sdk_change` (kind="wit_tree"): ANY file added/removed/modified
        under the wit directory (fingerprint over sorted name+blob_sha lines
        — catches new wit files like editor-tab-title.wit from #12449, which
        a plugin.wit-only blob check missed).
      * `host_sdk_change` (kind="wit_version"): the `package
        openidea:plugin@<ver>` declaration in HOST_WIT_PATH changed — either
        the version or the blob sha (wit surface edits within a version).
      * `host_release` (kind="stable_release"): a new stable (non-draft,
        non-prerelease, no `-dev-`) host release/tag appeared.

    State compat: the `host_sdk` bucket missing (old state file or fresh
    baseline) means the currently visible wit version, wit-tree fingerprint
    and newest stable release become the baseline silently — no event is
    emitted for them (same approach as upstream_releases). Backward
    compatibility for the wit-tree addition specifically: an existing
    `host_sdk` bucket WITHOUT a `wit_tree` key is treated as first-sight for
    the tree only (record baseline silently), while the plugin.wit version
    tracking keeps its existing baseline.
    """
    bucket = state.get("host_sdk")
    fresh_bucket = not isinstance(bucket, dict)
    bucket = bucket if isinstance(bucket, dict) else {}

    wit = fetch_host_sdk_wit(client)
    if wit is not None:
        old = bucket.get("wit")
        if not fresh_bucket and old is not None and (
            old.get("version") != wit.get("version")
            or old.get("blob_sha") != wit.get("blob_sha")
        ):
            event = make_base_event("host_sdk_change", "host_sdk", HOST_REPO)
            event.update({
                "kind": "wit_version",
                "path": HOST_WIT_PATH,
                "old_version": old.get("version"),
                "new_version": wit.get("version"),
                "old_blob_sha": old.get("blob_sha"),
                "new_blob_sha": wit.get("blob_sha"),
            })
            events.append(event)
        bucket["wit"] = wit

    # Wit-directory tree fingerprint: a missing `wit_tree` key in an
    # existing bucket means the pre-#12449 baseline (plugin.wit blob only) —
    # migrate silently, no event for the current visible state.
    wit_tree = fetch_host_sdk_wit_tree(client)
    if wit_tree is not None:
        old_tree = bucket.get("wit_tree")
        if (
            not fresh_bucket
            and isinstance(old_tree, dict)
            and old_tree.get("fingerprint") != wit_tree.get("fingerprint")
        ):
            old_files = old_tree.get("files") or {}
            new_files = wit_tree.get("files") or {}
            added = sorted(set(new_files) - set(old_files))
            removed = sorted(set(old_files) - set(new_files))
            modified = sorted(
                name for name in set(old_files) & set(new_files)
                if old_files[name] != new_files[name]
            )
            event = make_base_event("host_sdk_change", "host_sdk", HOST_REPO)
            event.update({
                "kind": "wit_tree",
                "dir": HOST_WIT_DIR,
                "old_fingerprint": old_tree.get("fingerprint"),
                "new_fingerprint": wit_tree.get("fingerprint"),
                "file_count": wit_tree.get("count"),
                "added": added,
                "removed": removed,
                "modified": modified,
            })
            events.append(event)
        bucket["wit_tree"] = {
            "fingerprint": wit_tree.get("fingerprint"),
            "files": wit_tree.get("files"),
            "count": wit_tree.get("count"),
        }

    stable = [r for r in releases or [] if is_stable_release(r)]
    stable.sort(key=lambda r: parse_ts(r.get("published_at")), reverse=True)
    seen_releases = bucket.setdefault("releases", {})
    if fresh_bucket:
        for release in stable[:1]:
            seen_releases[str(release.get("id"))] = {
                "tag_name": release.get("tag_name"),
                "published_at": release.get("published_at"),
                "html_url": release.get("html_url"),
            }
    else:
        for release in stable:
            release_id = release.get("id")
            if release_id is None:
                continue
            key = str(release_id)
            if key in seen_releases:
                continue
            baseline_seen = max(
                (parse_ts(v.get("published_at")) for v in seen_releases.values()),
                default=0.0,
            )
            if emit and parse_ts(release.get("published_at")) > baseline_seen:
                event = make_base_event("host_release", "host_sdk", HOST_REPO)
                event.update({
                    "kind": "stable_release",
                    "tag": release.get("tag_name"),
                    "name": release.get("name"),
                    "url": release.get("html_url"),
                    "published_at": release.get("published_at"),
                })
                events.append(event)
            seen_releases[key] = {
                "tag_name": release.get("tag_name"),
                "published_at": release.get("published_at"),
                "html_url": release.get("html_url"),
            }
    state["host_sdk"] = bucket


def fetch_official_plugin_commit(client):
    """Latest commit touching the official JetBrains plugin source dirs.

    One commits API call with one `path` query parameter per source
    directory; GitHub matches the union of paths. The response ordering is
    NOT guaranteed to be globally newest-first for multi-path unions (a
    directory with no recent activity can surface its stale dir-latest
    first — observed 2026-12-22: 01770a2e of 2026-10-28 came back while the
    real newest was 0b09b3f4 of 2026-12-15), so up to
    OFFICIAL_PLUGIN_SCAN_DEPTH commits are inspected and the first one with
    the newest author date wins; ties keep the earlier (higher) list
    position. Returns a small dict or None when the fetch fails (the caller
    skips this round).
    """
    query = "&".join(
        "path=" + urllib.parse.quote(p) for p in OFFICIAL_PLUGIN_SOURCE_PATHS
    )
    data = client.get(
        "repos/%s/commits?%s&per_page=%d"
        % (UPSTREAM_REPO, query, OFFICIAL_PLUGIN_SCAN_DEPTH)
    )
    best = None
    for item in data if isinstance(data, list) else []:
        if not isinstance(item, dict):
            continue
        info = item.get("commit") or {}
        author = info.get("author") or {}
        candidate = {
            "sha": item.get("sha"),
            "message_preview": body_preview(info.get("message")),
            "author": author.get("name"),
            "date": author.get("date"),
            "html_url": item.get("html_url"),
        }
        if best is None or parse_ts(candidate["date"]) > parse_ts(best["date"]):
            best = candidate
    return best


def process_official_plugin(state, commit, emit, events):
    """Track the official plugin sources' latest commit; emit on change.

    State compat: the `official_plugin` bucket missing (old state file or
    fresh baseline) means the currently visible commit becomes the baseline
    silently — no event is emitted for it (same approach as
    upstream_releases).

    Anti-regression: a fetched commit that is older than the recorded
    baseline, lacks a parseable date, or is listed under `ignored_shas`
    must never overwrite `latest` nor emit an event. This guards against
    stale multi-path union ordering (regression observed 2026-12-22:
    baseline fell back to a 2026-10-28 commit) and against
    `ignored_shas` false positives repeating. Such a sha is remembered
    under `ignored_shas` so later rounds stay quiet too. Only a commit
    with a parseable date newer than the baseline can advance it.
    """
    bucket = state.get("official_plugin")
    fresh_bucket = not isinstance(bucket, dict)
    bucket = bucket if isinstance(bucket, dict) else {}
    if commit is not None:
        old = bucket.get("latest")
        new_sha = commit.get("sha")
        ignored = bucket.get("ignored_shas")
        ignored = set(ignored) if isinstance(ignored, list) else set()
        new_date = parse_ts(commit.get("date"))
        old_date = parse_ts(old.get("date")) if isinstance(old, dict) else 0.0
        if not fresh_bucket and old is not None and old.get("sha") != new_sha:
            # Not-newer rule: a commit with no parseable date, or older than
            # the baseline, or already known false-positive, can never
            # regress the baseline nor emit an event. `latest` stays as-is;
            # the sha is remembered so later rounds also stay quiet.
            if new_sha in ignored or not new_date or new_date < old_date:
                # Stale fetch or known false-positive sha: never regress the
                # baseline and never emit for it. `latest` is kept as-is; the
                # stale commit is remembered so later rounds also stay quiet.
                ignored.add(new_sha)
                bucket["ignored_shas"] = sorted(ignored)
            else:
                event = make_base_event("official_plugin_change", "official_plugin", UPSTREAM_REPO)
                event.update({
                    "kind": "source_commit",
                    "paths": list(OFFICIAL_PLUGIN_SOURCE_PATHS),
                    "old_sha": old.get("sha"),
                    "new_sha": new_sha,
                    "message_preview": commit.get("message_preview"),
                    "author": commit.get("author"),
                    "date": commit.get("date"),
                    "url": commit.get("html_url"),
                })
                events.append(event)
                bucket["latest"] = commit
                bucket["ignored_shas"] = sorted(ignored)
        elif old is None or fresh_bucket:
            bucket["latest"] = commit
    state["official_plugin"] = bucket


def fetch_host_issue(client, number):
    """Single host Issue (or PR) by number; None when not found."""
    data = client.get("repos/%s/issues/%d" % (HOST_REPO, number))
    return data if isinstance(data, dict) else None


def tracked_host_issue_events(client, investigated):
    """Re-check investigated-but-still-relevant host issues individually.

    The relevance-window scan (latest 50 by updated_at) can miss state
    changes on issues that left the window (root cause of the #12096
    blindness: the tab-title issue went in early, the implementing PR
    #12449 merged on 2026-12-24 while #12096 no longer surfaced in the
    window). This re-checks every investigated issue number directly —
    cheap (one call per number, batched here by the caller's budget) — and
    emits events for: closed, reopened (state change), or new comments
    since the recorded last check.

    `investigated` is the list stored in host.json under "investigated";
    each entry needs at least "number". Entries may carry "last_checked_at"
    (ISO); when absent, the entry's own "created_at" (or its reply_at) is
    used as the comment cutoff. Returns (events, updated_state) where
    updated_state maps number -> {"state", "comments", "last_checked_at"}
    for the caller to persist into host.json.
    """
    events = []
    updates = {}
    for entry in investigated or []:
        if not isinstance(entry, dict):
            continue
        number = entry.get("number")
        if not isinstance(number, int):
            continue
        item = fetch_host_issue(client, number)
        if item is None:
            continue
        old_state = entry.get("state")
        new_state = item.get("state")
        comments = fetch_issue_comments(client, HOST_REPO, number, None)
        comment_count = len(comments) if isinstance(comments, list) else 0
        old_count = entry.get("comments")
        cutoff = entry.get("last_checked_at") or entry.get("reply_at") or entry.get("created_at")
        cutoff_ts = parse_ts(cutoff) if cutoff else 0.0
        if new_state and new_state != old_state:
            event = host_issue_event("host_issue_state_change", number, item)
            event.update({
                "from_state": old_state,
                "to_state": new_state,
                "source": "tracked_recheck",
            })
            events.append(event)
        if isinstance(old_count, int) and comment_count > old_count:
            for comment in comments or []:
                if parse_ts(comment.get("created_at")) > cutoff_ts:
                    events.append(comment_event(
                        "issue_comment", "host", HOST_REPO, number, comment,
                        source="tracked_recheck",
                    ))
        updates[str(number)] = {
            "state": new_state,
            "comments": comment_count,
            "last_checked_at": iso_now(),
        }
    return events, updates


def fetch_host_issues(client, since=None):
    """Fetch l0ng-ai/openidea issues+PRs (the issues API returns both)."""
    query = "state=all&sort=updated&direction=desc&per_page=100"
    if since:
        query += "&since=" + urllib.parse.quote(since)
    data = client.get("repos/%s/issues?%s" % (HOST_REPO, query))
    return data if isinstance(data, list) else []


def is_host_relevant(item, origin_repo):
    """True when a host repo Issue/PR concerns the origin owner or this plugin.

    Matches: author is the origin owner; any assignee is the origin owner; or
    the title/body (case-insensitive) mentions `springeye` (covers @springeye)
    or `kotlin-toolchain` (covers the springeye.kotlin-toolchain plugin).
    """
    if not isinstance(item, dict):
        return False
    owner = origin_repo.split("/", 1)[0]
    if owner and (item.get("user") or {}).get("login") == owner:
        return True
    assignees = item.get("assignees") or []
    if owner and any((a or {}).get("login") == owner for a in assignees if isinstance(a, dict)):
        return True
    if not owner:
        return False
    haystack = ((item.get("title") or "") + "\n" + (item.get("body") or "")).lower()
    return "springeye" in haystack or "kotlin-toolchain" in haystack


def host_issue_event(event_type, number, item):
    event = make_base_event(event_type, "host", HOST_REPO)
    event.update({
        "number": number,
        "title": item.get("title"),
        "author": (item.get("user") or {}).get("login"),
        "url": item.get("html_url"),
        "created_at": item.get("created_at"),
    })
    return event


def emit_host_comments(client, number, cutoff_iso, events):
    if not cutoff_iso:
        return
    cutoff = parse_ts(cutoff_iso)
    comments = fetch_issue_comments(client, HOST_REPO, number, cutoff_iso)
    for comment in comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "issue_comment", "host", HOST_REPO, number, comment
            ))


def emit_host_pr_details(client, number, pr, cutoff_iso, events):
    if not cutoff_iso:
        return
    cutoff = parse_ts(cutoff_iso)
    comments = fetch_issue_comments(client, HOST_REPO, number, cutoff_iso)
    for comment in comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "pr_comment", "host", HOST_REPO, number, comment
            ))
    review_comments = fetch_review_comments(client, HOST_REPO, number, cutoff_iso)
    for comment in review_comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "pr_comment", "host", HOST_REPO, number, comment, source="review_comment"
            ))
    reviews = fetch_reviews(client, HOST_REPO, number)
    for review in reviews:
        submitted = review.get("submitted_at") or review.get("created_at")
        if not submitted or parse_ts(submitted) <= cutoff:
            continue
        event = make_base_event("pr_review", "host", HOST_REPO)
        event.update({
            "number": number,
            "title": pr.get("title"),
            "review_id": review.get("id"),
            "author": (review.get("user") or {}).get("login"),
            "state": review.get("state"),
            "created_at": submitted,
            "url": review.get("html_url"),
            "body_preview": body_preview(review.get("body")),
        })
        events.append(event)


def process_host_items(client, origin_repo, state, items, emit, baseline_at, events):
    """Track relevant host Issues and PRs; emit scoped events on change.

    State compat: the `host_issues` / `host_prs` buckets being absent means an
    old state file — the first incremental run silently records currently
    visible relevant items as the baseline and emits nothing (same approach as
    upstream_releases, so historical items never fire a burst of events after
    an upgrade). Intentionally no setdefault: an empty bucket created too
    early would defeat the "missing bucket = first-sight baseline" check.

    Once tracked, an item stays tracked even if it later stops matching the
    relevance filter, so its follow-up comments are not missed. Detail events
    (comments/reviews) only fire for relevant items, after the watermark.
    """
    issues_bucket = state.get("host_issues")
    prs_bucket = state.get("host_prs")
    first_sight = not (isinstance(issues_bucket, dict) and isinstance(prs_bucket, dict))
    issues_bucket = issues_bucket if isinstance(issues_bucket, dict) else {}
    prs_bucket = prs_bucket if isinstance(prs_bucket, dict) else {}
    watermark = state.get("host_watermark")
    now = iso_now()

    for item in items or []:
        if not isinstance(item, dict):
            continue
        number = item.get("number")
        if number is None:
            continue
        is_pr = bool(item.get("pull_request"))
        bucket = prs_bucket if is_pr else issues_bucket
        key = str(number)
        known = key in bucket
        relevant = is_host_relevant(item, origin_repo)
        if first_sight:
            # Silent baseline: record relevant items only, never emit.
            if relevant:
                record = host_pr_record(item) if is_pr else {
                    "number": number,
                    "title": item.get("title"),
                    "state": item.get("state"),
                    "updated_at": item.get("updated_at"),
                    "created_at": item.get("created_at"),
                    "user": (item.get("user") or {}).get("login"),
                    "html_url": item.get("html_url"),
                    "comments": item.get("comments", 0),
                }
                bucket[key] = record
            continue
        if not known and not relevant:
            continue
        if is_pr:
            process_host_pr(client, bucket, key, item, relevant, emit, baseline_at, events)
        else:
            process_host_issue(client, bucket, key, item, relevant, emit, baseline_at, events)

    state["host_issues"] = issues_bucket
    state["host_prs"] = prs_bucket
    state["host_watermark"] = now


def process_host_issue(client, bucket, key, item, relevant, emit, baseline_at, events):
    number = item.get("number")
    old = bucket.get(key)
    record = {
        "number": item.get("number"),
        "title": item.get("title"),
        "state": item.get("state"),
        "updated_at": item.get("updated_at"),
        "created_at": item.get("created_at"),
        "user": (item.get("user") or {}).get("login"),
        "html_url": item.get("html_url"),
        "comments": item.get("comments", 0),
    }
    if old is None:
        if emit and relevant:
            if parse_ts(item.get("created_at")) > parse_ts(baseline_at):
                events.append(host_issue_event("new_issue", number, item))
            else:
                emit_host_comments(client, number, baseline_at, events)
        bucket[key] = record
        return
    if emit and relevant:
        old_updated = old.get("updated_at")
        suspect = (
            old_updated != item.get("updated_at")
            or old.get("comments", 0) != item.get("comments", 0)
        )
        if suspect and old_updated:
            emit_host_comments(client, number, old_updated, events)
    bucket[key] = record


def process_host_pr(client, bucket, key, item, relevant, emit, baseline_at, events):
    number = item.get("number")
    pull_request = item.get("pull_request") or {}
    old = bucket.get(key)
    new_record = host_pr_record(item)
    if old is None:
        if emit and relevant:
            if parse_ts(item.get("created_at")) > parse_ts(baseline_at):
                event = make_base_event("new_pr", "host", HOST_REPO)
                event.update({
                    "number": number,
                    "title": item.get("title"),
                    "author": new_record["user"],
                    "url": item.get("html_url"),
                    "created_at": item.get("created_at"),
                })
                events.append(event)
            else:
                emit_host_pr_details(client, number, new_record, baseline_at, events)
        bucket[key] = new_record
        return

    if emit and relevant:
        old_state = old.get("state")
        new_state = item.get("state")
        old_draft = bool(old.get("draft"))
        new_draft = bool(item.get("draft"))
        old_merged = bool(old.get("merged"))
        new_merged = bool(pull_request.get("merged_at")) or new_record["merged"]
        if (new_state and new_state != old_state) or (new_merged and not old_merged):
            event = make_base_event("pr_state_change", "host", HOST_REPO)
            event.update({
                "number": number,
                "title": item.get("title"),
                "author": new_record["user"],
                "url": item.get("html_url"),
                "created_at": item.get("created_at"),
                "from_state": old_state,
                "to_state": new_state,
                "merged": new_merged,
            })
            events.append(event)
        if new_draft != old_draft:
            event = make_base_event("pr_state_change", "host", HOST_REPO)
            event.update({
                "number": number,
                "title": item.get("title"),
                "author": new_record["user"],
                "url": item.get("html_url"),
                "from_state": old_state,
                "to_state": new_state,
                "from_draft": old_draft,
                "to_draft": new_draft,
                "merged": new_merged,
            })
            events.append(event)

        old_updated = old.get("updated_at")
        suspect = (
            old_updated != item.get("updated_at")
            or old.get("comments", 0) != item.get("comments", 0)
        )
        if suspect and old_updated:
            emit_host_pr_details(client, number, new_record, old_updated, events)

    merged_record = dict(old)
    for field, value in new_record.items():
        if value not in (None, ""):
            merged_record[field] = value
    merged_record["merged"] = bool(old.get("merged")) or new_record["merged"]
    bucket[key] = merged_record


def is_registry_auto_pr(pr, origin_repo):
    """True only for registry auto-PRs belonging to the origin owner.

    Strictness note: other publishers also create `publish/*` head branches on
    their own forks (e.g. l0ng-ai/openidea-plugins#901: author antlordGit,
    head antlordGit/openidea-plugins-1, head_ref publish/antlord-v0.1.9). The
    head_ref prefix alone is therefore not a safe signal and is only used as a
    fallback when the head repo is unknown, and even then only when the PR
    author is the origin owner.
    """
    if not isinstance(pr, dict):
        return False
    base = pr.get("base") or {}
    base_repo = (base.get("repo") or {}).get("full_name") or ""
    if base_repo != REGISTRY_REPO:
        return False
    if base.get("ref") != "main":
        return False
    owner = origin_repo.split("/", 1)[0]
    head = pr.get("head") or {}
    head_repo = (head.get("repo") or {}).get("full_name") or ""
    if head_repo == origin_repo:
        return True
    if owner and head_repo == owner + "/openidea-plugins":
        return True
    head_ref = head.get("ref") or ""
    if head_ref.startswith("publish/") and (not head_repo) and owner:
        author = (pr.get("user") or {}).get("login") or (pr.get("author") or {}).get("login")
        return author == owner
    return False


def prune_registry_state(state, origin_repo):
    """Drop registry PRs recorded under rules looser than the current filter.

    Old state files may contain entries that the tightened
    is_registry_auto_pr no longer matches (e.g. other publishers' auto-PRs).
    Removing them prevents future comments/state changes on those PRs from
    emitting events. Runs on every load; cheap relative to API calls.
    """
    bucket = state.get("registry_prs")
    if not isinstance(bucket, dict):
        return
    for key in list(bucket.keys()):
        record = bucket.get(key)
        if not isinstance(record, dict):
            continue
        fake = {
            "base": {"ref": "main", "repo": {"full_name": REGISTRY_REPO}},
            "head": {
                "ref": record.get("head_ref"),
                "repo": {"full_name": record.get("head_repo")},
                "sha": record.get("head_sha"),
            },
            "user": {"login": record.get("user")},
            "number": record.get("number"),
        }
        if not is_registry_auto_pr(fake, origin_repo):
            del bucket[key]


def fetch_issue_comments(client, repo, number, since=None):
    query = "per_page=100"
    if since:
        query += "&since=" + urllib.parse.quote(since)
    data = client.get("repos/%s/issues/%d/comments?%s" % (repo, number, query))
    return data if isinstance(data, list) else []


def fetch_review_comments(client, repo, number, since=None):
    query = "per_page=100"
    if since:
        query += "&since=" + urllib.parse.quote(since)
    data = client.get("repos/%s/pulls/%d/comments?%s" % (repo, number, query))
    return data if isinstance(data, list) else []


def fetch_reviews(client, repo, number):
    data = client.get("repos/%s/pulls/%d/reviews?per_page=100" % (repo, number))
    return data if isinstance(data, list) else []


def fetch_check_runs(client, repo, sha):
    data = client.get("repos/%s/commits/%s/check-runs?per_page=100" % (repo, sha))
    if isinstance(data, dict):
        runs = data.get("check_runs")
        if isinstance(runs, list):
            return runs
    return []


# --------------------------------------------------------------------------
# event construction
# --------------------------------------------------------------------------

def make_base_event(event_type, scope, repo):
    return {"type": event_type, "scope": scope, "repo": repo}


def issue_event(event_type, repo, number, issue):
    event = make_base_event(event_type, "repo", repo)
    event.update({
        "number": number,
        "title": issue.get("title"),
        "author": (issue.get("user") or {}).get("login"),
        "url": issue.get("html_url"),
        "created_at": issue.get("created_at"),
    })
    return event


def comment_event(event_type, scope, repo, number, item, source=None):
    event = make_base_event(event_type, scope, repo)
    event.update({
        "number": number,
        "comment_id": item.get("id"),
        "author": (item.get("user") or {}).get("login"),
        "created_at": item.get("created_at"),
        "url": item.get("html_url"),
        "body_preview": body_preview(item.get("body")),
    })
    if source:
        event["source"] = source
    return event


def pr_base_event(event_type, scope, repo, pr):
    event = make_base_event(event_type, scope, repo)
    event.update({
        "number": pr.get("number"),
        "title": pr.get("title"),
        "author": pr.get("user"),
        "url": pr.get("html_url"),
        "created_at": pr.get("created_at"),
    })
    if scope == "registry":
        event["head_repo"] = pr.get("head_repo")
        event["head_ref"] = pr.get("head_ref")
        event["head_sha"] = pr.get("head_sha")
    return event


# --------------------------------------------------------------------------
# processing
# --------------------------------------------------------------------------

def emit_issue_comments(client, repo, number, cutoff_iso, events):
    if not cutoff_iso:
        return
    cutoff = parse_ts(cutoff_iso)
    comments = fetch_issue_comments(client, repo, number, cutoff_iso)
    for comment in comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "issue_comment", "repo", repo, number, comment, source="issue_comment"
            ))


def process_issue(client, repo, state, item, emit, baseline_at, events):
    number = item.get("number")
    if number is None:
        return
    key = str(number)
    record = {
        "number": number,
        "title": item.get("title"),
        "state": item.get("state"),
        "updated_at": item.get("updated_at"),
        "created_at": item.get("created_at"),
        "user": (item.get("user") or {}).get("login"),
        "html_url": item.get("html_url"),
        "comments": item.get("comments", 0),
    }
    old = state["issues"].get(key)
    if old is None:
        if emit:
            if parse_ts(item.get("created_at")) > parse_ts(baseline_at):
                events.append(issue_event("new_issue", repo, number, item))
            else:
                # Pre-existing issue missing from baseline snapshot (e.g. >100
                # items): only report comments created after baseline.
                emit_issue_comments(client, repo, number, baseline_at, events)
        state["issues"][key] = record
        return
    if emit:
        old_updated = old.get("updated_at")
        suspect = (
            old_updated != item.get("updated_at")
            or old.get("comments", 0) != item.get("comments", 0)
        )
        if suspect and old_updated:
            emit_issue_comments(client, repo, number, old_updated, events)
    state["issues"][key] = record


def map_pulls(open_pulls, issue_items):
    prmap = {}
    for pull in open_pulls or []:
        if not isinstance(pull, dict) or pull.get("number") is None:
            continue
        head = pull.get("head") or {}
        base = pull.get("base") or {}
        prmap[pull["number"]] = {
            "number": pull.get("number"),
            "title": pull.get("title"),
            "state": pull.get("state") or "open",
            "draft": bool(pull.get("draft")),
            "draft_known": True,
            "merged": bool(pull.get("merged")) or bool(pull.get("merged_at")),
            "head_sha": head.get("sha"),
            "head_ref": head.get("ref"),
            "head_repo": (head.get("repo") or {}).get("full_name"),
            "base_ref": base.get("ref"),
            "base_repo": (base.get("repo") or {}).get("full_name"),
            "updated_at": pull.get("updated_at"),
            "created_at": pull.get("created_at"),
            "user": (pull.get("user") or {}).get("login"),
            "html_url": pull.get("html_url"),
            "comments": (pull.get("comments") or 0) + (pull.get("review_comments") or 0),
        }
    for item in issue_items or []:
        if not isinstance(item, dict) or not item.get("pull_request"):
            continue
        number = item.get("number")
        if number is None:
            continue
        if number in prmap:
            if item.get("state"):
                prmap[number]["state"] = item["state"]
            merged_at = (item.get("pull_request") or {}).get("merged_at")
            if merged_at:
                prmap[number]["merged"] = True
            continue
        pull_request = item.get("pull_request") or {}
        prmap[number] = {
            "number": number,
            "title": item.get("title"),
            "state": item.get("state"),
            "draft": bool(item.get("draft")) if "draft" in item else False,
            "draft_known": "draft" in item,
            "merged": bool(pull_request.get("merged_at")),
            "head_sha": None,
            "head_ref": None,
            "head_repo": None,
            "base_ref": None,
            "base_repo": None,
            "updated_at": item.get("updated_at"),
            "created_at": item.get("created_at"),
            "user": (item.get("user") or {}).get("login"),
            "html_url": item.get("html_url"),
            "comments": item.get("comments", 0),
        }
    return prmap


def emit_pr_details(client, repo, scope, pr, cutoff_iso, events):
    if not cutoff_iso:
        return
    cutoff = parse_ts(cutoff_iso)
    number = pr["number"]
    comments = fetch_issue_comments(client, repo, number, cutoff_iso)
    for comment in comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "pr_comment", scope, repo, number, comment, source="issue_comment"
            ))
    review_comments = fetch_review_comments(client, repo, number, cutoff_iso)
    for comment in review_comments:
        if parse_ts(comment.get("created_at")) > cutoff:
            events.append(comment_event(
                "pr_comment", scope, repo, number, comment, source="review_comment"
            ))
    reviews = fetch_reviews(client, repo, number)
    for review in reviews:
        submitted = review.get("submitted_at") or review.get("created_at")
        if not submitted or parse_ts(submitted) <= cutoff:
            continue
        event = make_base_event("pr_review", scope, repo)
        event.update({
            "number": number,
            "title": pr.get("title"),
            "review_id": review.get("id"),
            "author": (review.get("user") or {}).get("login"),
            "state": review.get("state"),
            "created_at": submitted,
            "url": review.get("html_url"),
            "body_preview": body_preview(review.get("body")),
        })
        if scope == "registry":
            event["head_repo"] = pr.get("head_repo")
            event["head_ref"] = pr.get("head_ref")
            event["head_sha"] = pr.get("head_sha")
        events.append(event)


def process_pr(client, repo, state_bucket, pr, scope, emit, baseline_at, events):
    number = pr.get("number")
    if number is None:
        return
    key = str(number)
    old = state_bucket.get(key)
    if old is None:
        if emit:
            if parse_ts(pr.get("created_at")) > parse_ts(baseline_at):
                events.append(pr_base_event("new_pr", scope, repo, pr))
            else:
                emit_pr_details(client, repo, scope, pr, baseline_at, events)
        state_bucket[key] = dict(pr)
        return

    old_state = old.get("state")
    new_state = pr.get("state")
    old_draft = bool(old.get("draft"))
    new_draft = bool(pr.get("draft")) if pr.get("draft_known") else old_draft
    old_merged = bool(old.get("merged"))
    new_merged = bool(pr.get("merged"))

    if emit:
        if new_state and new_state != old_state:
            event = pr_base_event("pr_state_change", scope, repo, pr)
            event.update({
                "from_state": old_state,
                "to_state": new_state,
                "merged": new_merged,
            })
            events.append(event)
        elif new_merged and not old_merged:
            event = pr_base_event("pr_state_change", scope, repo, pr)
            event.update({
                "from_state": old_state,
                "to_state": new_state,
                "merged": True,
            })
            events.append(event)
        if new_draft != old_draft:
            event = pr_base_event("pr_state_change", scope, repo, pr)
            event.update({
                "from_state": old_state,
                "to_state": new_state,
                "from_draft": old_draft,
                "to_draft": new_draft,
                "merged": new_merged,
            })
            events.append(event)
        old_sha = old.get("head_sha")
        new_sha = pr.get("head_sha")
        if old_sha and new_sha and old_sha != new_sha:
            event = pr_base_event("pr_head_change", scope, repo, pr)
            event.update({"old_sha": old_sha, "new_sha": new_sha})
            events.append(event)
        old_base = old.get("base_ref")
        new_base = pr.get("base_ref")
        if old_base and new_base and old_base != new_base:
            event = pr_base_event("pr_base_change", scope, repo, pr)
            event.update({"old_base": old_base, "new_base": new_base})
            events.append(event)

        suspect = (
            old.get("updated_at") != pr.get("updated_at")
            or old.get("comments", 0) != pr.get("comments", 0)
            or (old.get("head_sha") and pr.get("head_sha") and old.get("head_sha") != pr.get("head_sha"))
        )
        if suspect and old.get("updated_at"):
            emit_pr_details(client, repo, scope, pr, old.get("updated_at"), events)

    merged_record = dict(old)
    for field in (
        "title", "state", "updated_at", "created_at", "user", "html_url",
        "head_sha", "head_ref", "head_repo", "base_ref", "base_repo",
    ):
        value = pr.get(field)
        if value not in (None, ""):
            merged_record[field] = value
    if pr.get("draft_known"):
        merged_record["draft"] = bool(pr.get("draft"))
        merged_record["draft_known"] = True
    merged_record["merged"] = bool(old.get("merged")) or new_merged
    merged_record["comments"] = max(
        int(old.get("comments") or 0), int(pr.get("comments") or 0)
    )
    state_bucket[key] = merged_record


def process_actions_runs(state, runs, repo, emit, events):
    runs_state = state.setdefault("actions_runs", {})
    for run in runs or []:
        if not isinstance(run, dict):
            continue
        run_id = run.get("id")
        if run_id is None:
            continue
        key = str(run_id)
        prev = runs_state.get(key)
        status = run.get("status")
        conclusion = run.get("conclusion")
        record = {
            "id": run_id,
            "name": run.get("name"),
            "workflow_id": run.get("workflow_id"),
            "status": status,
            "conclusion": conclusion,
            "head_branch": run.get("head_branch"),
            "head_sha": run.get("head_sha"),
            "event": run.get("event"),
            "html_url": run.get("html_url"),
            "created_at": run.get("created_at"),
        }
        if emit:
            prev_conclusion = prev.get("conclusion") if prev else None
            if (
                status == "completed"
                and conclusion in FAILURE_CONCLUSIONS
                and prev_conclusion != conclusion
            ):
                event = make_base_event("ci_failure", "repo", repo)
                event.update({
                    "run_id": run_id,
                    "name": run.get("name"),
                    "workflow": run.get("name"),
                    "conclusion": conclusion,
                    "status": status,
                    "head_branch": run.get("head_branch"),
                    "head_sha": run.get("head_sha"),
                    "trigger": run.get("event"),
                    "url": run.get("html_url"),
                    "created_at": run.get("created_at"),
                })
                events.append(event)
        runs_state[key] = record
    if len(runs_state) > 200:
        ordered = sorted(runs_state.keys(), key=lambda k: int(k) if k.isdigit() else 0, reverse=True)
        keep = set(ordered[:200])
        for key in list(runs_state.keys()):
            if key not in keep:
                del runs_state[key]


def process_registry_checks(client, state, registry_prs, emit, events):
    checks_state = state.setdefault("registry_checks", {})
    current_keys = set()
    for pr in registry_prs or []:
        if pr.get("state") != "open":
            continue
        sha = pr.get("head_sha")
        number = pr.get("number")
        if not sha or number is None:
            continue
        key = "%s:%s" % (number, sha)
        current_keys.add(key)
        check_runs = fetch_check_runs(client, REGISTRY_REPO, sha)
        old_snapshot = checks_state.get(key, {})
        snapshot = {}
        for check in check_runs:
            name = check.get("name") or str(check.get("id"))
            status = check.get("status")
            conclusion = check.get("conclusion")
            snapshot[name] = {
                "status": status,
                "conclusion": conclusion,
                "details_url": check.get("details_url"),
                "html_url": check.get("html_url"),
            }
            if not emit:
                continue
            prev = old_snapshot.get(name)
            prev_conclusion = prev.get("conclusion") if prev else None
            if (
                status == "completed"
                and conclusion in FAILURE_CONCLUSIONS
                and prev_conclusion != conclusion
            ):
                event = make_base_event("ci_failure", "registry", REGISTRY_REPO)
                event.update({
                    "number": number,
                    "pr_number": number,
                    "title": pr.get("title"),
                    "head_sha": sha,
                    "head_repo": pr.get("head_repo"),
                    "check_name": name,
                    "conclusion": conclusion,
                    "status": status,
                    "url": check.get("details_url") or check.get("html_url"),
                    "pr_url": pr.get("html_url"),
                })
                events.append(event)
        checks_state[key] = snapshot
    for key in list(checks_state.keys()):
        if key not in current_keys:
            del checks_state[key]


def new_state(repo):
    return {
        "version": STATE_VERSION,
        "repo": repo,
        "registry": REGISTRY_REPO,
        "baseline_at": None,
        "last_checked_at": None,
        "issues_watermark": None,
        "round": 0,
        "issues": {},
        "prs": {},
        "registry_prs": {},
        "actions_runs": {},
        "registry_checks": {},
        "upstream_releases": {},
        "host_issues": {},
        "host_prs": {},
        "host_watermark": None,
        "host_sdk": {},
        "official_plugin": {},
    }


def host_json_path():
    return state_file_path().parent / "host.json"


def load_host_investigated(path):
    """Read the investigated list from host.json (best effort)."""
    try:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return []
    if isinstance(data, dict):
        return data.get("investigated") or []
    return []


def update_host_json_tracked(path, updates):
    """Persist tracked-issue recheck results into host.json (atomic).

    Updates each entry in "investigated" matching a number in `updates`
    with state/comments/last_checked_at; appends a note about the recheck.
    """
    try:
        with open(path, "r", encoding="utf-8") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return False
    if not isinstance(data, dict):
        return False
    entries = data.get("investigated")
    if not isinstance(entries, list):
        return False
    for entry in entries:
        if isinstance(entry, dict):
            update = updates.get(str(entry.get("number")))
            if update:
                entry["state"] = update["state"]
                entry["comments"] = update["comments"]
                entry["last_checked_at"] = update["last_checked_at"]
    notes = data.setdefault("notes", [])
    notes.append(
        "%s: tracked-issue recheck of %d investigated item(s) by watcher."
        % (iso_now(), len(updates))
    )
    if len(notes) > 50:
        del notes[: len(notes) - 50]
    parent = path.parent
    tmp_path = parent / (path.name + ".tmp." + str(os.getpid()))
    try:
        with open(tmp_path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(json.dumps(data, ensure_ascii=False, indent=1, sort_keys=True))
            handle.flush()
            os.fsync(handle.fileno())
        os.replace(str(tmp_path), str(path))
        return True
    except Exception:
        try:
            if tmp_path.exists():
                tmp_path.unlink()
        except OSError:
            pass
        return False


def run_tracked_issue_recheck(client, emit, events):
    """Re-check investigated host issues; returns True when host.json was read."""
    path = host_json_path()
    investigated = load_host_investigated(path)
    if not investigated:
        return False
    recheck_events, updates = tracked_host_issue_events(client, investigated)
    if recheck_events and emit:
        events.extend(recheck_events)
    if updates:
        update_host_json_tracked(path, updates)
    return True


def build_baseline(client, repo, state_path):
    issues = fetch_issues(client, repo, None)
    open_pulls = fetch_open_pulls(client, repo)
    runs = fetch_actions_runs(client, repo)
    raw_registry = fetch_registry_pulls(client)
    registry_prs = [p for p in raw_registry if is_registry_auto_pr(p, repo)]

    now = iso_now()
    state = new_state(repo)
    state["baseline_at"] = now

    for item in issues:
        if isinstance(item, dict) and not item.get("pull_request"):
            process_issue(client, repo, state, item, False, now, [])
    prmap = map_pulls(open_pulls, issues)
    for number in sorted(prmap.keys()):
        process_pr(client, repo, state["prs"], prmap[number], "repo", False, now, [])
    process_actions_runs(state, runs, repo, False, [])
    registry_map = map_pulls(registry_prs, [])
    for number in sorted(registry_map.keys()):
        process_pr(
            client, REGISTRY_REPO, state["registry_prs"], registry_map[number],
            "registry", False, now, [],
        )
    process_registry_checks(client, state, list(registry_map.values()), False, [])
    process_upstream_releases(state, fetch_upstream_releases(client), False, [])
    process_host_items(client, repo, state, fetch_host_issues(client), False, now, [])
    process_host_sdk(client, state, fetch_host_releases(client), False, [])
    process_official_plugin(state, fetch_official_plugin_commit(client), False, [])

    state["issues_watermark"] = now
    state["last_checked_at"] = now
    state["round"] = 0
    save_state(state_path, state)
    return state


def run_incremental(client, repo, state):
    state.setdefault("issues", {})
    state.setdefault("prs", {})
    state.setdefault("registry_prs", {})
    state.setdefault("actions_runs", {})
    state.setdefault("registry_checks", {})
    # Note: intentionally no setdefault for "upstream_releases" here — its
    # absence signals an old state file, and process_upstream_releases must
    # treat the first sight as a silent baseline. Same for "host_sdk" and
    # "official_plugin" (process_host_sdk / process_official_plugin).
    baseline_at = state.get("baseline_at") or iso_now()
    prune_registry_state(state, repo)
    events = []
    now = iso_now()

    if client.has_gh:
        issues_since = subtract_seconds(state.get("issues_watermark"), 120)
        issues = fetch_issues(client, repo, issues_since)
        open_pulls = fetch_open_pulls(client, repo)
        runs = fetch_actions_runs(client, repo)
        raw_registry = fetch_registry_pulls(client)
        registry_raw = [p for p in raw_registry if is_registry_auto_pr(p, repo)]
        upstream_releases = fetch_upstream_releases(client)
        host_items = fetch_host_issues(client, subtract_seconds(state.get("host_watermark"), 120))
        host_releases = fetch_host_releases(client)
        official_commit = fetch_official_plugin_commit(client)
        run_tracked_issue_recheck(client, True, events)
    else:
        # Anonymous budget: at most 2 base endpoints per round, rotated mod 6.
        round_index = int(state.get("round") or 0)
        slot = round_index % 6
        if slot == 0:
            issues_since = subtract_seconds(state.get("issues_watermark"), 120)
            issues = fetch_issues(client, repo, issues_since)
            open_pulls = fetch_open_pulls(client, repo)
            runs = None
            registry_raw = None
            upstream_releases = None
            host_items = None
            host_releases = None
            official_commit = None
        elif slot == 1:
            issues = None
            open_pulls = None
            runs = fetch_actions_runs(client, repo)
            raw_registry = fetch_registry_pulls(client)
            registry_raw = [p for p in raw_registry if is_registry_auto_pr(p, repo)]
            upstream_releases = None
            host_items = None
            host_releases = None
            official_commit = None
        elif slot == 2:
            issues = None
            open_pulls = None
            runs = None
            registry_raw = None
            upstream_releases = fetch_upstream_releases(client)
            host_items = None
            host_releases = None
            official_commit = None
        elif slot == 3:
            issues = None
            open_pulls = None
            runs = None
            registry_raw = None
            upstream_releases = None
            host_items = fetch_host_issues(client, subtract_seconds(state.get("host_watermark"), 120))
            host_releases = None
            official_commit = None
            run_tracked_issue_recheck(client, True, events)
        elif slot == 4:
            issues = None
            open_pulls = None
            runs = None
            registry_raw = None
            upstream_releases = None
            host_items = None
            host_releases = fetch_host_releases(client)
            official_commit = None
        else:
            issues = None
            open_pulls = None
            runs = None
            registry_raw = None
            upstream_releases = None
            host_items = None
            host_releases = None
            official_commit = fetch_official_plugin_commit(client)
        state["round"] = round_index + 1

    if issues is not None:
        for item in issues:
            if not isinstance(item, dict):
                continue
            if item.get("pull_request"):
                continue
            process_issue(client, repo, state, item, True, baseline_at, events)

    if open_pulls is not None:
        prmap = map_pulls(open_pulls, issues or [])
        for number in sorted(prmap.keys()):
            process_pr(
                client, repo, state["prs"], prmap[number], "repo", True,
                baseline_at, events,
            )

    if runs is not None:
        process_actions_runs(state, runs, repo, True, events)

    if registry_raw is not None:
        registry_map = map_pulls(registry_raw, [])
        for number in sorted(registry_map.keys()):
            process_pr(
                client, REGISTRY_REPO, state["registry_prs"], registry_map[number],
                "registry", True, baseline_at, events,
            )
        process_registry_checks(client, state, list(registry_map.values()), True, events)

    if upstream_releases is not None:
        process_upstream_releases(state, upstream_releases, True, events)

    if host_items is not None:
        process_host_items(client, repo, state, host_items, True, baseline_at, events)

    if host_releases is not None:
        process_host_sdk(client, state, host_releases, True, events)

    if official_commit is not None:
        process_official_plugin(state, official_commit, True, events)

    if issues is not None:
        state["issues_watermark"] = now
    state["last_checked_at"] = now

    payload = {
        "event": bool(events),
        "events": events,
        "repo": repo,
        "registry": REGISTRY_REPO,
        "upstream": UPSTREAM_REPO,
        "host": HOST_REPO,
        "baseline": False,
        "api": client.api_label,
        "checked_at": now,
    }
    return payload, state


# --------------------------------------------------------------------------
# entry points
# --------------------------------------------------------------------------

def run_once(client, repo, state_path):
    state = load_state(state_path)
    if state is None:
        state = build_baseline(client, repo, state_path)
        payload = {
            "event": False,
            "events": [],
            "repo": repo,
            "registry": REGISTRY_REPO,
            "host": HOST_REPO,
            "baseline": True,
            "api": client.api_label,
            "message": "已建立基线，无事件",
            "checked_at": state.get("last_checked_at"),
        }
        print(json.dumps(payload, ensure_ascii=False))
        return 0
    payload, state = run_incremental(client, repo, state)
    save_state(state_path, state)
    print(json.dumps(payload, ensure_ascii=False))
    return EXIT_EVENT if payload["event"] else 0


def run_watch(client, repo, state_path, interval):
    delay = interval
    while True:
        try:
            state = load_state(state_path)
            if state is None:
                build_baseline(client, repo, state_path)
                print("已建立基线，无事件", file=sys.stderr)
            else:
                payload, state = run_incremental(client, repo, state)
                save_state(state_path, state)
                if payload["event"]:
                    print(json.dumps(payload, ensure_ascii=False))
                    return EXIT_EVENT
            delay = interval
        except ApiError as exc:
            print("警告: %s" % exc, file=sys.stderr)
            if exc.rate_limited:
                delay = min(delay * 2, MAX_BACKOFF_INTERVAL)
                print("警告: 限流，下一轮间隔 %d 秒" % delay, file=sys.stderr)
        except Exception as exc:
            print("警告: %s" % exc, file=sys.stderr)
        time.sleep(delay)


# --------------------------------------------------------------------------
# watcher single-instance guard (--watch mode only)
# --------------------------------------------------------------------------

def list_script_processes():
    """List running instances of this watcher script.

    Pure stdlib: on Windows uses PowerShell Get-CimInstance (process id +
    command line); elsewhere falls back to reading /proc via os.listdir.
    Returns a list of dicts: {"pid": int, "cmdline": str}. Best-effort —
    failures yield an empty list (guard then does nothing rather than kill
    blindly).
    """
    me = Path(__file__).resolve()
    results = []
    if os.name == "nt":
        try:
            proc = subprocess.run(
                [
                    "powershell", "-NoProfile", "-Command",
                    "Get-CimInstance Win32_Process -Filter \"Name like "
                    "'%python%'\" | "
                    "Select-Object ProcessId,CommandLine | "
                    "ConvertTo-Json -Compress",
                ],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                timeout=30,
            )
        except Exception:
            return results
        if proc.returncode != 0 or not (proc.stdout or "").strip():
            return results
        try:
            data = json.loads(proc.stdout)
        except ValueError:
            return results
        if isinstance(data, dict):  # single object, not a list
            data = [data]
        for item in data if isinstance(data, list) else []:
            if not isinstance(item, dict):
                continue
            try:
                pid = int(item.get("ProcessId"))
            except (TypeError, ValueError):
                continue
            cmdline = item.get("CommandLine") or ""
            results.append({"pid": pid, "cmdline": cmdline})
    else:
        script_name = me.name
        for entry in os.listdir("/proc"):
            if not entry.isdigit():
                continue
            try:
                with open("/proc/%s/cmdline" % entry, "r", encoding="utf-8",
                          errors="replace") as handle:
                    parts = handle.read().split("\0")
            except OSError:
                continue
            cmdline = " ".join(p for p in parts if p)
            if script_name in cmdline:
                try:
                    results.append({"pid": int(entry), "cmdline": cmdline})
                except ValueError:
                    pass
    return results


def is_watcher_invocation(cmdline, script_name):
    """True when a command line runs THIS watcher script in --watch mode.

    Only `--watch` invocations are peers that must be killed. `--once`
    invocations (the automation daily fallback) must never be touched.
    """
    if not cmdline or script_name not in cmdline:
        return False
    if "watch-prs-issues" in cmdline:
        # The PowerShell wrapper itself is not the python watcher.
        return False
    return "--watch" in cmdline


def kill_stale_watchers():
    """Kill all other --watch instances of this script; never --once runs.

    Called at startup in --watch mode so a newly started watcher replaces
    (rather than races with) any older instance still running old code —
    root cause of the 2026-12-23 official_plugin double-watcher baseline
    regression. Returns the list of killed pids.
    """
    me = Path(__file__).resolve()
    script_name = me.name
    current_pid = os.getpid()
    killed = []
    for proc in list_script_processes():
        pid = proc["pid"]
        if pid == current_pid:
            continue
        if not is_watcher_invocation(proc["cmdline"], script_name):
            continue
        try:
            if os.name == "nt":
                subprocess.run(
                    ["taskkill", "/F", "/PID", str(pid)],
                    stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                    timeout=15,
                )
            else:
                os.kill(pid, 9)
            killed.append(pid)
            print(
                "已终止旧 watcher 实例 pid=%d (cmdline=%s)"
                % (pid, proc["cmdline"][:200]),
                file=sys.stderr,
            )
        except Exception as exc:
            print(
                "警告: 终止旧 watcher 实例 pid=%d 失败: %s" % (pid, exc),
                file=sys.stderr,
            )
    return killed


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Event detector for the AI patrol workflow (GitHub polling)."
    )
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--once", action="store_true", help="run one check and exit")
    group.add_argument("--watch", action="store_true", help="poll until an event occurs, then exit 2")
    parser.add_argument(
        "--interval",
        type=int,
        default=DEFAULT_INTERVAL,
        help="poll interval in seconds for --watch (default: %d)" % DEFAULT_INTERVAL,
    )
    args = parser.parse_args(argv)
    if args.interval < 1:
        parser.error("--interval must be >= 1")

    repo = resolve_origin_repo()
    path = state_file_path()
    client = GitHubClient()

    if args.once:
        try:
            return run_once(client, repo, path)
        except ApiError as exc:
            print("警告: %s" % exc, file=sys.stderr)
            return 1
    killed = kill_stale_watchers()
    if killed:
        print(
            "启动防护: 已清理 %d 个旧 --watch 实例 %s" % (len(killed), killed),
            file=sys.stderr,
        )
    return run_watch(client, repo, path, args.interval)


if __name__ == "__main__":
    sys.exit(main())
