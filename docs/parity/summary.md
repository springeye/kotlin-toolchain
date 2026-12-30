# 1:1 Parity Gap — Human-Readable Brief (2026-12-19; updated 2026-12-22)

This page is a 3-minute summary; the full row-by-row cross-check, evidence paths and complete lists
are in `gap-report.md` alongside it. Baseline: our plugin `springeye.kotlin-toolchain` v0.1.7
(HEAD `4b0ba8f`) vs the official JetBrains plugin 263.9005.22 and CLI v0.15.0. The 2026-12-19
audit below ran against v0.1.4 (`ca64295`); every bug it found has since been fixed, and the
feasible P1/P2 work plus the P3 high-value/medium-value batches have landed (PRs #2, #9, #10,
#25, #26, #27, #31–#36).

## Bugs found in the 2026-12-19 audit — all fixed

1. **Wrong diagnostic ID for a missing `product`** — FIXED (PR #2): the mapping now returns
   `ProductNotDefined` (`src/diagnostics_check.rs:95`, test at ~L4468).
2. **`kt-init` duplicated `--target-dir`, and `kt-new` accepted an Init-only option** — FIXED
   (PR #2): option tables split into `INIT_OPTIONS` / `NEW_OPTIONS` (`src/cli.rs:106,129`);
   `kt-new` parses with `NEW_OPTIONS` (`src/lib.rs:2373`).
3. **`kt-publish` lacked options** — FIXED (PR #2): `PUBLISH_OPTIONS` with `-m/--module`
   (repeatable) and `--transitive/--non-transitive` (`src/cli.rs:158`), parsed after the
   repository token (`src/lib.rs:2286`).
4. **Test configurations emitted teamcity output with no consumer** — FIXED (PR #9): the
   `test_results` provider is registered again (`src/lib.rs:1686`) with a teamcity/pretty parser
   (`src/testparse.rs`) and a wiring test (`src/lib.rs:3415`).
5. **Forwarded CLI diagnostics carried no official ID and triggered only manually** — FIXED
   (PR #2): text-to-official-ID mapping table `official_id_for_message`
   (`src/diag_forward.rs:287`; the `cli-forward` code remains by design for unmapped messages)
   plus save-debounced forwarding (`src/lib.rs:1874-1933`).
6. **One-column ranges and the `plugin.yaml` gate** — FIXED (PR #2): pointer-line span ranges
   parsed from the boxed snippet (`src/diag_forward.rs:37-68`); the file gate is case-insensitive
   and includes `plugin.yaml` (`src/lib.rs:389`).

## What remains (highlights)

Batches A–H have landed. Per the 2026-12-21 reconciliation and the 2026-12-30 wrap-up in
`feasibility-verdict.md`, the feasible residual is now zero: the documentation targets and the two
project-view decorations are complete in every layer the host can express (hover docs incl.
`//module` / enum entries / catalog definition / `plugin.yaml`; project-tree icons for root,
grouping folders, source/test roots and Android `res`). What remains is host-blocked and recorded:
the F1 Quick Documentation popup/target hook (no documentation API in SDK 1.27) and project-tree
text styling / location-string clearing (no API; badge/note are not official UI). Plus families
recorded as descoped (e.g. Ktor/Spring inlay hints — base classes absent from the decompile) and
61 blocked P3 rows (SDK-infeasible; a ceiling, not a backlog). Details and per-row markers:
`feasibility-verdict.md` §3.3 and §3.4.

## Totals

The totals below describe the original 2026-12-19 audit and stay valid as an audit snapshot;
they are not a live backlog.

- **P1**: 14 rows, 20 nominal hours (12 S + 2 M).
- **P2**: 168 rows, 330 nominal hours (114 S + 54 M).
- **P3**: 197 rows, 1280 nominal hours (88 S + 70 M + 2 L + 37 XL).
- **Total**: 379 rows, S 214 / M 126 / L 2 / XL 37, 1630 nominal hours.
- Notes: S=1h, M=4h, L=12h, XL=24h; replicated items and P10 deliberately cut features excluded. P1's 20h excludes the bug findings F1/F2/F6/F8 that overlap §3 (about +14h if counted separately). P3 is dominated by 37 XL SDK-infeasible items (XL alone accounts for 888h); it is a ceiling, not a backlog.
- Full detail, evidence paths and fixes: `gap-report.md`; implemented-state reconciliation with
  per-row DONE markers: `feasibility-verdict.md`.
