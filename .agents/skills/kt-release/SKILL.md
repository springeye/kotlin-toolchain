---
name: kt-release
description: Release and publish the openidea-kotlin-toolchain plugin (version bump, changelog cut, release PR, tag push, publish pipeline, registry PR). Use whenever the user wants to release, publish, or cut a version, mentions tagging vX.Y.Z, asks about marketplace or registry status, reports a red release CI, or asks whether the project is ready to release — even casually ("发个版吧", "v0.1.9 准备好了吗", "为什么发布 CI 红了", "怎么还没上架").
---

# Kotlin Toolchain plugin release

Verified flow (2026-12-22, releases v0.1.2–v0.1.8, registry PRs #845–#960+). Follow it; do not
improvise. AGENTS.md §Release Process holds the standing facts (registry layout, signing
secrets); this file is the step-by-step flow plus traps that were actually tripped.

## Gate: explicit authorization

Releases are maintainer-authorized. A user request to release IS the authorization. Never
tag or release on your own initiative. Two open decisions to confirm with the user before
cutting the release PR: (a) any new capability grant — required vs optional (default
optional, see item 3); (b) anything unusual shipping in the release.

## The flow, in order

1. **Release PR first, tag last** (trap 1). Branch `agent/release-vX.Y.Z`, PR title
   `[agent] chore: release vX.Y.Z`, label `internal-agent`. In this PR:
   - `plugin.toml`: version bump; leave `change-notes` as the fixed pointer unchanged —
     verify the two GitHub links (`CHANGELOG.md` / `CHANGELOG.zh-CN.md` on `main`) and
     the host-requirement line are still present, and do not append this release's notes
     there (they go only into CHANGELOG.md / CHANGELOG.zh-CN.md; see AGENTS.md §Commits & Docs).
   - `CHANGELOG.md` + `CHANGELOG.zh-CN.md`: cut `## [Unreleased]` into
     `## [X.Y.Z] - YYYY-MM-DD`, keep an empty `[Unreleased]` section above. Plain human
     language, jargon ban, bilingual.
   - New host-capability grants default to **optional** unless the feature is broken without
     them. Every optional grant needs a tested degrade path (pattern: `jdk_sdks()` uses
     `unwrap_or_default()` so a denied capability yields empty JDKs, plus a mock-host test
     denying the capability — PR #57, test `structure_sync_degrades_when_build_read_not_granted`).
   - Gates: `cargo fmt --check`, `cargo check`, `cargo test` green, `cargo clippy` no new
     warnings, `openidea-plugin check .` passes and names the new version.
   - Merge after CI green (standing grant), then fast-forward local main.
2. **Tag the merge commit on main**: lightweight tag (`git tag vX.Y.Z`; past tags are
   lightweight — `git cat-file -t v0.1.7` → `commit`), then `git push origin vX.Y.Z`.
3. **publish.yml runs automatically**: the `release` job builds/signs/packs and uploads
   `springeye.kotlin-toolchain-X.Y.Z.oiplugin` to the GitHub Release; the `registry-pr` job
   appends the `[[versions]]` entry on a fork of l0ng-ai/openidea-plugins and opens the
   registry PR (author `springeye`, via `SPRINGEYE_GH_TOKEN`).
4. **STOP once the registry PR exists.** It is merged by the REGISTRY maintainers (l0ng-ai),
   never by us — verified: v0.1.7's registry PR #960 was mergedBy `l0ng-ai`. Marketplace
   surfaces ~1h after that merge. Only report the PR link; check it with
   `gh pr list -R l0ng-ai/openidea-plugins --author springeye`.

## Traps (all actually tripped — do not re-trip them)

1. Tag comes AFTER the release PR merges, never before; the tag must point at the release
   commit on main.
2. The registry PR goes to `l0ng-ai/openidea-plugins` (separate repo), NOT `l0ng-ai/openidea`
   (that is the host repo).
3. Do not merge the registry PR ourselves and do not assume CI auto-merges it. Publisher PRs
   sit open until the registry maintainer merges them (other publishers' PRs sat open for
   days, e.g. antlordGit #990/#987).
4. The `registry-pr` job is historically the fragile one: v0.1.1–3, v0.1.6 and v0.1.7 failed
   there while the `release` job succeeded and the `.oiplugin` asset was fine. v0.1.7's cause
   (missing job checkout) was fixed by PR #38; PR #39 added a workflow lint gate. If
   registry-pr fails again: the release asset is still good — remediate the registry append
   manually with `scripts/registry_append.py` (extracted for exactly this, PR #30) instead of
   re-tagging.
5. Local `openidea-plugin check` may run an older CLI than CI's (the Windows-installed CLI
   rejected `contributes.projectGenerators` and silently dropped files in past versions).
   Trust CI's check for packaging validation; local check is a smoke test only — but do read
   its output to confirm the new version number.
6. Bilingual changelog + zh twin required; the jargon ban applies to every user-facing line.

## Environment (this machine)

- Git ssh is proxied: `~/.ssh/config` routes github.com via ssh.github.com:443 through Git's
  bundled `connect.exe` and the local proxy (port 22 is blocked on the network path). Https
  push fallback: `git push https://github.com/springeye/kotlin-toolchain.git <ref>:<ref>`.
- Watch a publish run without polling: `gh run watch <run-id> -R springeye/kotlin-toolchain
  --exit-status` as a background shell (proxy env needed for gh).
- Registry PR check: `gh pr list -R l0ng-ai/openidea-plugins --author springeye`.
