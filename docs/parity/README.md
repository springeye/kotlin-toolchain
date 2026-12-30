# docs/parity — 2026-12-19 parity audit & reference restore

Internal working documents, not user-facing docs. Bilingual rule exemption applies:
by maintainer decision (2026-12-22) `docs/parity/` is English-master single-language,
with no `.zh-CN.md` twins maintained. Exception: `pre-design/` carries requested
English + `.zh-CN.md` pre-design notes for the two parity-blocked capability
groups (issues #3 and #4), linked from the host capability patrol runbook.

Provenance:

- `feasibility-verdict.md`, `gap-report.md`, `summary.md` — produced by the
  2026-12-19 1:1 parity audit against the official JetBrains plugin and CLI
  (originally untracked session scratch under `.superpowers/sdd/2026-12-19-parity-audit/`).
- `ground-truth-cli.md`, `ground-truth-editor.md` — measured ground-truth references
  restored per [docs/cli-upgrade-runbook.md](../cli-upgrade-runbook.md)
  (from `.superpowers/sdd/2026-12-19-reference-restore/`; the restore report itself is
  session scratch and is not committed).

These files are frozen snapshots of that audit; they are not regenerated automatically.
Use `feasibility-verdict.md` section 3 as the current priority list for lead dev work
(see `.agents/skills/kt-dev/SKILL.md`).
