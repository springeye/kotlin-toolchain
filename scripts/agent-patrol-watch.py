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
    patrol (diff-audit first, report before any code change).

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
at most two base endpoints per round, rotated modulo 3: [issues, open pulls],
[action runs, registry pulls], [upstream releases]; on-demand detail fetches
happen only for items that changed. Rate limit responses (403/429) double the next watch interval up
to 1800 seconds.

Python 3.8+, standard library only.
"""
import argparse
import json
import os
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


def is_registry_auto_pr(pr, origin_repo):
    if not isinstance(pr, dict):
        return False
    base = pr.get("base") or {}
    base_repo = (base.get("repo") or {}).get("full_name") or ""
    if base_repo != REGISTRY_REPO:
        return False
    if base.get("ref") != "main":
        return False
    head = pr.get("head") or {}
    head_repo = (head.get("repo") or {}).get("full_name") or ""
    if head_repo == origin_repo:
        return True
    owner = origin_repo.split("/", 1)[0]
    if owner and head_repo == owner + "/openidea-plugins":
        return True
    head_ref = head.get("ref") or ""
    return head_ref.startswith("publish/")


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
    }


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
    # treat the first sight as a silent baseline.
    baseline_at = state.get("baseline_at") or iso_now()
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
    else:
        # Anonymous budget: at most 2 base endpoints per round, rotated mod 3.
        round_index = int(state.get("round") or 0)
        slot = round_index % 3
        if slot == 0:
            issues_since = subtract_seconds(state.get("issues_watermark"), 120)
            issues = fetch_issues(client, repo, issues_since)
            open_pulls = fetch_open_pulls(client, repo)
            runs = None
            registry_raw = None
            upstream_releases = None
        elif slot == 1:
            issues = None
            open_pulls = None
            runs = fetch_actions_runs(client, repo)
            raw_registry = fetch_registry_pulls(client)
            registry_raw = [p for p in raw_registry if is_registry_auto_pr(p, repo)]
            upstream_releases = None
        else:
            issues = None
            open_pulls = None
            runs = None
            registry_raw = None
            upstream_releases = fetch_upstream_releases(client)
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

    if issues is not None:
        state["issues_watermark"] = now
    state["last_checked_at"] = now

    payload = {
        "event": bool(events),
        "events": events,
        "repo": repo,
        "registry": REGISTRY_REPO,
        "upstream": UPSTREAM_REPO,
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
    return run_watch(client, repo, path, args.interval)


if __name__ == "__main__":
    sys.exit(main())
