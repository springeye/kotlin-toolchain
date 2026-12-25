# Event watcher for agent PRs/issues (gh api based).
# Snapshots state, then exits on any change to wake the calling session.
#
# Usage (run as an opencode BACKGROUND shell - never a foreground poll, never
# an interactive loop; the process is meant to sit for hours):
#   pwsh -NoProfile -File scripts/watch-prs-issues.ps1 -Prs 9,10,11,12 -Issues 3,4,5,6,7,8
#   pwsh -NoProfile -File scripts/watch-prs-issues.ps1 -Repo springeye/kotlin-toolchain -Prs 13 -IntervalSec 60 -MaxHours 8
# On exit it prints "WATCH-EVENT <details>" and the diff vs. the baseline, then returns 0.

param(
    [string]$Repo = "springeye/kotlin-toolchain",
    [int[]]$Prs = @(9, 10, 11, 12),
    [int[]]$Issues = @(3, 4, 5, 6, 7, 8),
    [int]$IntervalSec = 60,
    [int]$MaxHours = 8
)

$ErrorActionPreference = "Stop"

# gh writes UTF-8; on Windows pwsh otherwise decodes its stdout with the
# system ANSI code page, which corrupts non-ASCII JSON bodies (e.g. PR #10).
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new()
$OutputEncoding = [System.Text.UTF8Encoding]::new()

# Baseline snapshot lives next to this script so restarts keep continuity.
$SnapshotPath = Join-Path -Path $PSScriptRoot -ChildPath "watch-prs-issues.snapshot.json"

function Get-Snapshot {
    param([string]$Repo, [int[]]$Prs, [int[]]$Issues)

    $snap = [ordered]@{ prs = @{}; issues = @{} }
    foreach ($n in $Prs) {
        $j = gh api ("repos/{0}/pulls/{1}" -f $Repo, $n) | ConvertFrom-Json
        $snap.prs["$n"] = [ordered]@{
            state           = $j.state
            draft           = $j.draft
            merged          = $j.merged
            mergeable_state = $j.mergeable_state
            head_sha        = $j.head.sha
            comments        = $j.comments
            review_comments = $j.review_comments
        }
    }
    foreach ($n in $Issues) {
        $j = gh api ("repos/{0}/issues/{1}" -f $Repo, $n) | ConvertFrom-Json
        $snap.issues["$n"] = [ordered]@{
            state    = $j.state
            comments = $j.comments
        }
    }
    return $snap
}

function Compare-Snapshots {
    param($Old, $New)
    $changes = @()
    foreach ($side in @(@("prs", "PR"), @("issues", "Issue"))) {
        $key = $side[0]; $kind = $side[1]
        foreach ($n in $New[$key].Keys) {
            $o = $Old[$key][$n]; $w = $New[$key][$n]
            if ($null -eq $o) { continue }
            foreach ($field in $w.Keys) {
                if ("$($o[$field])" -ne "$($w[$field])") {
                    $changes += ("{0} #{1}: {2} {3} -> {4}" -f $kind, $n, $field, $o[$field], $w[$field])
                }
            }
        }
    }
    return $changes
}

$Deadline = (Get-Date).AddHours($MaxHours)

# Always re-arm from a fresh baseline snapshot so a restarted watcher does not
# replay old events; the file documents what was compared.
$Baseline = Get-Snapshot -Repo $Repo -Prs $Prs -Issues $Issues
($Baseline | ConvertTo-Json -Depth 6) | Set-Content -Path $SnapshotPath -Encoding ASCII
Write-Output ("WATCH-START baseline saved ({0} PRs, {1} issues, interval {2}s, max {3}h)" -f $Prs.Count, $Issues.Count, $IntervalSec, $MaxHours)

while ($true) {
    if ((Get-Date) -ge $Deadline) {
        Write-Output "WATCH-TIMEOUT max hours reached without events"
        exit 0
    }
    Start-Sleep -Seconds $IntervalSec
    try {
        $Current = Get-Snapshot -Repo $Repo -Prs $Prs -Issues $Issues
    } catch {
        # Transient gh/network errors must not kill the watcher.
        Write-Output "WATCH-WARN snapshot failed: $($_.Exception.Message)"
        continue
    }
    $Changes = Compare-Snapshots -Old $Baseline -New $Current
    if ($Changes.Count -gt 0) {
        Write-Output ("WATCH-EVENT {0} change(s)" -f $Changes.Count)
        foreach ($c in $Changes) { Write-Output "  $c" }
        ($Current | ConvertTo-Json -Depth 6) | Set-Content -Path $SnapshotPath -Encoding ASCII
        exit 0
    }
}
