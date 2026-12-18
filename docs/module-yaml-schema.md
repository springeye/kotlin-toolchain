# module.yaml Schema (maintenance manual)

> The Chinese version of this document is at
> [module-yaml-schema.zh-CN.md](module-yaml-schema.zh-CN.md).

This document is the single source of truth for the key tables used by the
plugin's completion/navigation. Data basis: the `DeclarationOfModule`
declaration model inside the CLI's `schema-jvm.jar` (properties carry
documentation/default/deprecated metadata), extracted from the upstream
frontend-api sources; the reference checkout currently sits at the
**v0.15.0** tag (baseline was 0.14.1; the 2026-12-18 regeneration follows
the upstream removal of `settings.ktor.openApi.*` and the addition of the
hidden `module.tasks` key). Cross-verified against a real-world project
(key names byte-verified). On CLI upgrades, follow the "update procedure"
at the end of this document, then sync the tables in `src/completion.rs`.

Note: display-layer word pollution (fake tokens such as
`dependencies`/`test-dependencies`/`settings`) has occurred in sessions working on this
repository. Key names in this document and in code are governed by
byte-level verification results.

## Top-level keys

| Key | Type | Description |
| --- | --- | --- |
| product | mapping or string | Required. Mapping form: type + platforms (example: `type: kmp/lib`, `platforms: [android, iosArm64, iosSimulatorArm64]`); string form: `jvm/app`, `jvm/lib`, `android/app`, `android/lib`, `ios/app`, `ios/lib`, etc. |
| apply | list of strings | Template references: `//<relative-path>.module-template.yaml` (`//` prefix = project-root-relative). Templates cannot define product/apply; on merge the module.yaml wins last (scalars override, lists and mappings append) |
| dependencies | dependency list | See section below |
| test-dependencies | dependency list | Same as dependencies, applied to the test source set |
| settings | mapping | Platform/toolchain settings, see section below |
| repositories | list | Maven repository declarations |
| tasks | mapping | Tasks registered by local plugins |

## dependencies entry syntax

- `group:artifact:version` — Maven coordinates
- `//other-module` — in-project module dependency (relative to project root)
- `.<alias>` — version catalog alias (the `libs.versions.toml` at project root or under
  `gradle/`, standard Gradle format)
- `$compose.*` / `$kotlin.*` / `$ktor.*` / `$springBoot.*` — built-in
  catalogue aliases (versions derived from settings). Diagnostics resolve
  them the CLI way (CLI-verified 2026-12-18 against 0.15.0): the alias must
  exist in the CLI's built-in catalog and its feature gate be enabled
  (`settings.compose`, `settings.ktor`, nested
  `settings.kotlin.dataframe`/`kotlin.serialization`/`kotlin.rpc`,
  `settings.springBoot`); unknown `$names` and a `@<platform>` suffix on an
  alias are rejected by the CLI and warned here. The factual source of the
  alias list is `src/catalog_data.rs` (see the update flow below).
- `bom: group:artifact:version` — BOM import
- Suffix modifiers: `: exported` (passed through to consumers), `:
  compile-only`, `: runtime-only`
- Platform variants: key name with `@<platform>` (e.g. `dependencies@android`)

## settings subkeys (observed on a real project)

- jvm: mainClass (defaults to the `main()` inside src), jdk.version
- kotlin: version, languageVersion, compilerPlugins (list, elements with
  id/dependency)
- android: applicationId, namespace, minSdk, targetSdk, compileSdk,
  versionCode, versionName, signing
- compose: enabled; compose.resources: packageName, exposedAccessors
- The rest (java, publishing, ksp, serialization, …) are added on demand
  following the official model

## Completion alignment (2026-12-17)

- **project.yaml mavenPlugins**: top-level 3 keys modules/plugins/mavenPlugins;
  mavenPlugins carries the official `@HiddenFromCompletion` — a legal key
  (diagnostics do not report unknown-key) but never suggested by completion at
  either level (module + project).
- **HiddenFromCompletion / deprecated-key modeling**: the generator no longer
  skips `@HiddenFromCompletion` and prop-level
  `@DeprecatedSchema`/`@Deprecated` — keys enter the table as usual with
  `hidden: true` (new Def/Entry field). They remain legal keys (diagnostics do
  not report unknown-key) but the completion side filters them uniformly:
  `all_top_keys` (schema_keys.rs) and `schema_subkeys` (completion.rs) exclude
  hidden; retired keys are excluded by name. 9 hidden entries total
  (0.15.0 baseline): module/project-level mavenPlugins (module-level
  explicitly registered via the generator's `HIDDEN_OVERRIDES` — the schema
  source annotates the project level only), settings internal, module
  tasks (new in 0.15.0, "Experimental and will be replaced"), the
  deprecated kotlin.languageFeatures / android.maxSdk / publishing.name.
  The 0.14.1-era `ktor openApi` debug/logDir pair no longer exists — the
  upstream 0.15.0 removed the whole `settings.ktor.openApi` section.
  Open point: `@DeprecatedSchema(isError=false)` keys (serialization.format,
  publishing.name) are suspected to render as strikethrough-degraded rather
  than excluded in the official plugin; we currently exclude them simply,
  pending official-plugin verification.
- **Annotation-collector fix**: the old implementation truncated at the first
  single-line `@` annotation, missing annotations stacked above it — which
  lost `@SchemaDoc` documentation for 147 keys, `@KnownStringValues` value
  tables (LicenseInfo.name/url, serialization.format, etc.), and
  `@HiddenFromCompletion` detection. After the fix the annotation block is
  collected completely (stacked annotations + multi-line arguments).
- **Generator back-flow discipline**: a committed schema_data.rs was once
  hand-polished (multi-line formatting, allow header, hand-added project
  mavenPlugins) without flowing back into the generator, causing a `--check`
  MISMATCH. After everything flowed back, `--check` is idempotent again; from
  now on `python scripts/extract_schema_data.py --check` must pass before
  every commit.
- **Deprecated enum values**: `layout: amper` is deprecated (→ default /
  maven-like); `product.type: lib` is deprecated (→ kmp/lib). The CLI rules:
  values stay legal (no diagnostics error) while completion downgrades them
  to a "deprecated hint detail + sorted to the end of the list", mirroring
  the official strikethrough semantics.
- **Completion filter chain**: two levels — ① filter settings second-level
  platform-specific keys by the module's `product.platforms` (android keys
  need the android platform, native needs ios; unknown platforms filter
  nothing); ② exclude already-written keys (`written_keys_under`, compared
  after variant normalization). Entry point
  `module_yaml_completions_with_context` (lib.rs wiring passes the doc text
  up to the cursor line + platforms).
- **Modifier/test- variant resolution**: `normalize_schema_path` — strips a
  trailing `@<platform>` segment suffix, resolves a leading `test-`/`test_`
  prefix to the base key (the official test- variants are modifiers of the
  base key; the schema models the base key only).
- **detail documentation**: non-empty schema doc fills the completion detail
  (same source as hover).
- **name implicit key**: the artificially added `name` was removed from
  `schema_keys::all_top_keys`.

## Update procedure (when a new CLI version ships)

1. Update the reference checkout `_ref_kotlin-toolchain/` (shallow clone is
   fine) to the target version. On Windows set `core.longpaths true` first:
   the upstream tree contains `sources/test-integration/` paths beyond the
   MAX_PATH limit, and a plain checkout leaves hundreds of staged deletions
   behind ("Filename too long") while the working tree silently misses files
   (this repo's checkout had accumulated 5295 of them before the fix).
   After updating the checkout, also update the `ref:` pin of the
   "Checkout upstream schema sources" step in `.github/workflows/ci.yml`
   to the same commit — a stale pin makes the CI idempotency check
   ("Schema pipeline idempotency") fail with `MISMATCH`; the generator's
   `--check` also verifies checkout/pin consistency up front, so a drift
   is caught locally before anything is committed.
2. Run `python scripts/extract_schema_data.py` to regenerate
   `src/schema_data.rs` (idempotent; `--check` validates without writing).
3. Independently verify the generated file:
   `rustc --edition 2021 --test src/schema_data.rs -o schema_data_test.exe && ./schema_data_test.exe`
   (delete the exe afterwards, never commit it).
   The generator pipeline embeds a rustfmt pass (`rustfmt_normalize`): the
   written `schema_data.rs`/`catalog_data.rs` are already rustfmt-clean, so
   `--check` also guards fmt consistency (CI enforces `rustfmt --check` on
   both generated files).
4. Since (Stable/New) and hidden decisions: when the reference repo's git
   history is available, use the version where the key/type was first
   introduced (0.14.1 and earlier = Stable); with a shallow clone, cross-check
   against the 0.14.1 anchor in `src/schema_keys.rs`/this document and
   register new keys explicitly in the `NEW_KEYS` set of
   `scripts/extract_schema_data.py`; the official `@HiddenFromCompletion`
   annotation produces the hidden flag automatically, and completion-hiding
   decisions beyond annotations (module-level mavenPlugins) are registered in
   `HIDDEN_OVERRIDES`.
5. Sync the ALL_TOP_KEYS, nested_subkeys, PRODUCT_PLATFORMS, DEP_LIST_KEYS,
   DEP_PLATFORM_VARIANTS tables in src/completion.rs (key names are governed
   by byte-level verification — display-layer word pollution exists).
   The factual source of the built-in catalog aliases is catalog.kt's
   `BuiltInCatalog` in the upstream sources (the YAML file is only a test
   fixture); the generator extracts it into src/catalog_data.rs (with
   settings-feature gating and compose-version gating), upgraded along with
   the generation pipeline; schema_data.rs no longer contains the alias
   table.
6. Run cargo test, then verify completion on a real machine following the
   AGENTS.md build instructions.

> Extraction basis: the factual source is the KDoc (`@SchemaDoc`) and type
> declarations under
> `_ref_kotlin-toolchain/sources/frontend-api/src/org/jetbrains/amper/frontend/schema/**/*.kt`;
> sealed dependency unions (dependencies elements) merge the fields of each
> variant class and synthesize the Maven coordinate fields;
> `@HiddenFromCompletion`/`@DeprecatedSchema` properties do not enter the
> table.

## docs key-surface cross-check (2026-12-17)

Tool: `scripts/check_docs_coverage.py` (the generator gained a read-only
`--dump-paths` export of all reachable key paths in both trees). Basis:
official documentation heading-level key paths (`##`/`###`/`####` backtick
contents; combined headings split into multiple keys; `test-`/`@<platform>`
normalized via `normalize_schema_path`) ↔ schema reachable paths. Known
basis limitation: leaf keys detailed inside section tables (product.type,
repositories.url, …) do not count toward the documented surface.

Conclusions (module.md 40 key surfaces vs schema 218 paths; project.md 2 vs 4):

- **① Documented but unreachable in schema: 0 entries** — no extraction gaps
  at heading granularity; schema data needs no change.
- **② In schema but not covered by documentation headings**: 171 visible
  entries are expected (leaf keys are documented in tables, not headings);
  8 hidden entries are expected after the 0.15.0 re-run (hidden keys never
  appear in the official docs: kotlin.languageFeatures,
  kotlin.serialization.format, android.maxSdk, publishing.name,
  module.tasks, settings internal and its subkeys; the 0.14.1-era
  ktor.openApi.debug/logDir pair was removed upstream in 0.15.0).
- **③ Documented but hidden in schema: 1 entry** — module-level mavenPlugins
  (the docs mark it prototype and point to project.yaml only, confirming the
  HIDDEN_OVERRIDES decision).
- **④ Empty-doc backfill candidates: 1 entry** — module.pluginInfo
  (Since::New; the docs have a full property table while the schema doc was
  empty — an enhancement, not a defect); the other 12 empty-doc keys have no
  heading coverage in the docs either (dependencies.bom/swiftPackage/
  localSwiftPackage, settings.jvm.release, etc.).

**④ Backfilled (user-approved 2026-12-17)**: the pluginInfo subtree was
completed from the .kt source — the root cause was that
`PluginDeclarationSchema` (its source lives in `frontend/plugins/`, outside
the scanned `schema/` directory) was treated as a scalar leaf
(`Kind::Str, child: None`, empty doc). Generator changes: parse that file,
backfill class-level `@SchemaDoc` (when a prop has no own doc and its type
hooks a schema class, use the class doc), and make `@SchemaDoc` argument
extraction string-aware with balanced parentheses (fixing 34 docs truncated
at the first `)` inside the text, e.g. `(Only for [native targets]...)`),
registering the three pluginInfo subkeys in NEW_KEYS. After generation,
pluginInfo = `Kind::Object` + class doc "Current plugin manifest information"
+ subkeys id/description/settingsClass (description hidden=true due to
@DeprecatedSchema). Test `plugininfo_subtree_enriched` locks the contract;
wasm synced.

**Product-type gating modeled (user-approved 2026-12-17)**: the official
`@ProductTypeSpecific` annotation (`annotations.kt`; vararg OR-list, turned
into a `specificToProducts` set by the official generator) is now part of the
generation pipeline. All 9 usages covered: pluginInfo→jvm/amper-plugin,
settings.jvm.mainClass→jvm/app, settings.native→macos/linux/windows/app (OR),
and the six settings.android keys (applicationId/signing/versionCode/
versionName/resourcePackaging/abiFilters)→android/app. Implementation: the
generator parses the `productType.kt` enum-name→value mapping (≥13-entry
assertion guards against drift), Def/Entry gained a `ptypes` field, and
`--dump-paths` gained `product_types`; the completion side filters via
`entry_allowed_by_product_type` (unknown type = None = no filtering, same
principle as platform filtering), and `product_type_of` extracts the type
from module.yaml (inline mapping / block / scalar shorthand, isomorphic to
`module_platforms_of`). Key legality is unchanged (diagnostics do not report
unknown-key); only completion suggestions align with the official plugin.
Tests: `product_type_specific_contract` (schema contract) +
`product_type_gates_plugininfo_and_specific_keys` (completion behavior,
including typed-branch gating) + `product_type_extracts_inline_block_and_
shorthand` (parsing).
