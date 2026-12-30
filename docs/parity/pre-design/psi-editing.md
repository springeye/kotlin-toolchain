# Pre-design: Kotlin/Plugin PSI and UAST editor features (issue #3)

Status: pre-design only — **parity-blocked**, no implementation scheduled.

- Companion pre-design (issue #4): [External-system sync and build-file link/unlink](external-sync.md)
- Chinese twin: [psi-editing.zh-CN.md](psi-editing.zh-CN.md)
- Tracking issue: [#3 — Parity tracking: Kotlin/Plugin PSI/UAST-dependent editor features (blocked by host)](https://github.com/springeye/kotlin-toolchain/issues/3)

## 1. Scope and fact baseline

This note covers the 30 P3 parity items of issue #3 (Kotlin/Plugin PSI, UAST,
compiler diagnostics and symbol resolution). It records the item-level host
dependency and a plugin-side design draft only; it adds no implementation.

Facts checked for this note on 2026-12-30:

- This plugin pins `openidea-plugin` rev
  `99fed337097be4a73edf4b25b7280c8b8c3fc14c` (stable OpenIDEA v0.1.64,
  WIT package `openidea:plugin@1.27.0`) in `Cargo.toml`, with
  `engines.openidea = "^1.27"` in `plugin.toml`.
- The WIT evidence below is from the corresponding SDK tree,
  `sdk/rust/openidea-plugin/wit/*.wit` on `l0ng-ai/openidea`. The original
  parity audit (issue #3) used SDK rev
  `2ecabf4af72cdefcf5dbc08b31f436fc262ad26e` (WIT `openidea:plugin@1.24.0`);
  the 1.25–1.27 additions (rendered docs, editor tab titles, rename policy,
  editor syntax context, call budget, detached tasks, `read-files`,
  `project-structure.set-script-libraries`, etc.) add **no** Kotlin PSI/UAST,
  compiler-diagnostics or plugin-schema model API. All 30 items remain
  blocked on 1.27.0.
- Upstream ruling recorded in the issue #3 comment of 2026-12-22: the host
  maintainer declined a general PSI-like API (not willing to build a second
  Kotlin frontend; kotlin-lsp is a separate track). A P4 evaluation route
  (in-plugin tree-sitter Kotlin offline parsing + `documentIndexers`) is
  registered as evaluation only, not scheduled. Targeted single-point LSP
  queries could later be proposed as a small, focused upstream request.
- The issue #3 progress comments also record 0/30 items delivered; the
  feasible P1/P2/P3 history did not touch these rows.

## 2. What the current wit surface (1.27.0) provides

The current WIT has **text-editing, diagnostics and indexing channels**, but no
Kotlin frontend model. The following channels are usable today and shape every
design below:

| Channel | What exists in 1.27.0 | What it does **not** provide |
|---|---|---|
| `providers.wit` (`[[contributes.providers]]`) | Per declared language: document text + version, `completion`, `code-actions` (text `file-edit`s, lazy `data` + `resolve-code-action`; `ui.pick`/`pick-many`/`input`/`confirm` allowed while resolving), `definition`, `hover`, `inlay-hints`, `rename`, `line-markers`, etc. Budget: ~50 ms soft, 500 ms hard on the edit path. | No AST/PSI/UAST model, no type or symbol resolution, no compiler diagnostics, no quick-fix contributor registrar, no intention-menu registration (only a free-form `kind` such as `quickfix`/`refactor`). |
| `file-actions.wit` + `file_actions` world (already registered in `src/lib.rs`) | Atomic quick fixes/refactorings with `create` (missing parents created), `rename`, `delete`, plus text `edits`; lazy `resolve` with the same prompts; paths must stay inside the project. | No PSI rewriters, no semantic validation. |
| `diagnostics.wit` | `diagnostics-provider.diagnostics(doc)` checks unsaved document text of declared languages (editor-provider budget, cannot prompt, at most 5,000 items); `diagnostics.publish` for manual plugin diagnostics. Kotlin diagnostics are already declared in `plugin.toml` and served by the syntax-level `src/kotlinnav.rs::check_kotlin`. | No Kotlin compiler diagnostics feed, no plugin-schema build-problem stream, no cross-file type resolution during the provider call. |
| `host.wit` `language-servers` (API 1.9 / 1.21) | Read-only semantic queries against **running** IDE language servers under `code.semantics` + trusted project: `definition`, `type-definition`, `implementations`, `references`, `hover-info`, `document-symbols`. `request`/`notify` proxy the declared server's own methods. | Point queries only; no compiler diagnostics, no type-member/annotation/parameter model, no quick fixes, no plugin Kotlin model; nothing starts a server for this call; restricted/untrusted projects denied. |
| `workspace.wit` `project.symbols` | Read-only fuzzy symbol search over the host's current in-memory index (`project.read`); can be incomplete while indexing; ranges reflect indexed text, not necessarily unsaved edits; external content roots excluded. | Symbol search only; no definitions of annotations/parameters/types, no task graph, no plugin settings/task model. |
| `indexing.wit` `document-indexer` | Host-maintained cross-file graph (`definitions`, `references`, `aliases`, `markers`) driving Go to Declaration, Find Usages and Rename; host calls `index` in background batches. Already declared for YAML/TOML in this plugin (`src/indexer.rs`). | Syntax-level symbol/range data only; no semantic model or fixes. |
| `language-features.wit` | `document-symbols`, `folding`, `code-lenses`, `gutter-actions`, `document-links`, `implementation`, `type-definition`, etc. for declared languages. | No AST/type/compiler model. |
| `syntax-decorations.wit` | The host sends a bounded slice of the editor's existing parser tree (node names, ranges, parents) for foreground marks only; node names are explicitly not a stable vocabulary across parsers. | Not a query/edit API; cannot be used to resolve types or navigate declarations. |
| `exports.wit` `syntax-provider` | Highlighting/outline/folding for languages the plugin itself defines (`world plugin-syntax`). | Kotlin is a host language; this is not a Kotlin frontend. |

Existing plugin assets that a P4/text-level fallback or a future model adapter
can reuse (all are text heuristics today, not authoritative):

- `src/kotlinnav.rs`: Kotlin lexer, syntax diagnostics (`check_kotlin`),
  heuristic declarations, references and hover.
- `src/plugincompletion.rs`: text scanners for `@TaskAction` functions,
  parameters, declared task names, action tags and plugin.yaml completions.
- `src/pluginschema.rs`: text-level `plugin.yaml` checks, task-action tag
  validation (`MissingTaskActionType`/`InvalidTaskActionType` wording),
  folding.
- `src/mainclass.rs`: cached heuristic Kotlin/Java main-class index.
- `src/indexer.rs`: existing document-indexer export.

Missing from 1.27.0 (the exact blockers, grouped):

- **K-PSI**: Kotlin PSI/UAST model (classes, interfaces, functions,
  parameters, annotations, imports, visibility modifiers, const properties)
  plus safe PSI-aware annotation/modifier/class rewrites.
- **P-UAST**: plugin schema model in Kotlin/plugin.yaml (settings types,
  task actions, commands, annotations, defaults, user types).
- **K-COMP**: Kotlin compiler diagnostics and symbol resolution (unresolved
  references → dependency coordinates; const evaluation; plugin-schema Kotlin
  build problems).
- **T-GRAPH**: plugin task dependency graph, task inputs/outputs/generated
  directories.
- **SETTINGS-REG**: settings-type registry editing and entrypoint model.

## 3. Item inventory (30 items), host dependency and plugin-side design draft

Legend for the dependency column: **EXISTS** = a channel in 1.27.0 carries
this part; **MISSING** = no API in 1.27.0. The plugin-side column describes
the intended implementation once the missing capability is available (or the
bounded text-level approximation where stated). Every edit would still flow
through the existing `providers.code-actions` / `file-actions` text-edit
channels unless a future host API adds something else; plugin-side edits do
not require a new editing API. Intentions surface as code actions because the
host has no separate intention-menu registration channel.

| # | Official item | Host capability dependency (1.27.0) | Plugin-side design draft |
|---|---|---|---|
| 1 | `AmperSetConfigurableClassAsSettings` | **MISSING** K-PSI + SETTINGS-REG. EXISTS: text edits via code-actions once a Kotlin `code-actions` provider kind is declared. Need PSI to recognize the class/settings shape and the settings registry model to know the registration edit. | Code action on a `.kt` class declaration: verify Kotlin class/interface shape and existing annotations via the PSI adapter, compute the registration edit (annotation and/or registration config per measured official behavior), apply as text edit(s) in one action. Without PSI only a clearly-labelled text heuristic is possible under P4. |
| 2 | `AmperAddDependencyQuickFix` | **MISSING** K-COMP (unresolved-symbol diagnostics + symbol resolution). EXISTS: catalog/module knowledge in plugin code and multi-file edits to `module.yaml`. | On an unresolved-reference compiler diagnostic, resolve the symbol to an FQN/coordinate through the host symbol model; map it to catalog/module/builtin coordinates; emit a lazy code action adding the dependency to the owning module's `module.yaml` (reuse catalog replacement helpers). No guessing from source text. |
| 3 | `AddParameterToTaskActionFix` | **MISSING** P-UAST (+ Kotlin PSI). EXISTS: text scan of `@TaskAction` parameters in `src/plugincompletion.rs`; Kotlin/YAML text edits. | Quick fix anchored on the plugin schema diagnostic: locate the task action function and missing parameter through the plugin/Kotlin model; insert the parameter (and required `@Input`/`@Output` annotations + imports) in the Kotlin declaration, and any matching `params` edit when required, in one lazy action. |
| 4 | `AddPropertyToConfigurableInterfaceFix` | **MISSING** K-PSI + plugin settings type model. EXISTS: text edits. | Quick fix on an unknown-property diagnostic: find the `@Configurable` interface declaration through PSI and insert the missing property (type/annotation/import) at the right declaration range; a lazy action lets the user choose a type when ambiguous. |
| 5 | `AmperAddTaskActionToFileCommand` | **MISSING** P-UAST task model. EXISTS: plugin.yaml text edits and the heuristic action scanner. | Action on a `plugin.yaml` file command/task: use the plugin model to derive the legal task-action function/tag, edit `plugin.yaml` to reference it, and create or update the Kotlin declaration through `file-actions` when needed. |
| 6 | `AmperCreateFileForTaskActionCommand` | **MISSING** P-UAST. EXISTS: `file_actions` create + code-action edits. | Lazy file action: pick package/module/class through `ui.pick`/`input` during resolve, create the Kotlin file with `FileOperation::Create`, and add the plugin.yaml reference in the same workspace edit; signatures come from the plugin task model, not text guessing. |
| 7 | `CreateTaskActionQuickFix` | **MISSING** P-UAST. EXISTS: `file-actions`, YAML/Kotlin text edits. | From a missing task-action diagnostic, offer model-derived candidates or create a new `@TaskAction` function/file; apply through a lazy `file-actions` resolve so the user picks the target before any file is written. |
| 8 | `SetTaskActionQuickFix` | **MISSING** P-UAST task-action model (candidate validation/parameters). EXISTS: YAML tag editing on `tasks.<name>.action` (same text approach as current task-action diagnostics/folding). | List valid task-action qnames from the plugin model as code actions; replace the `!qname` tag/action value via a YAML text edit. The plugin model is required to validate the action signature and parameter compatibility. |
| 9 | `AmperSetMainMethodAsEntrypoint` | **MISSING** K-PSI/UAST + entrypoint model. EXISTS: heuristic `src/mainclass.rs` main detection and code-action edits; no intention menu. | Code action on a Kotlin `fun main` (or Java main): PSI confirms the canonical main signature; compute the entrypoint edit against the project model (exact target must be measured against official plugin/CLI before implementation) and apply via code-actions. The heuristic index stays for completion only. |
| 10 | `MakeConfigurablePublic` | **MISSING** K-PSI. EXISTS: text edits. | Modifier quick fix on a configurable class: PSI locates the declaration/modifier list; insert or replace the visibility modifier (`public`/remove `private`/`internal` per official rule) as one text edit. |
| 11 | `ConvertConfigurableToInterfaceFix` | **MISSING** K-PSI (class→interface rewrite). EXISTS: text edits. | Rewrite the declaration from class to interface through PSI: replace the class header, convert members/properties per the official transformation, preserve imports/formatting; expose as a lazy refactor code action with preview. Requires a real Kotlin rewriter, not regex patches. |
| 12 | `SetTaskActionCommand` | **MISSING** P-UAST. EXISTS: YAML text edits. | Nested quick fix on a `plugin.yaml` task action: write or change the command/task-action name using model-validated action data; apply as a YAML text edit. |
| 13 | `AmperAddConfigurableAnnotationQuickFix` | **MISSING** K-PSI (annotation insertion + imports). EXISTS: multi-edit code actions in the same file. | Code action on a Kotlin class that is used as a settings type: insert the configurable annotation at the class header and add its import in one `file-edit`; PSI finds annotation target/import section and avoids duplicates. |
| 14 | `AddInputOutputToParameterFixFactory` | **MISSING** P-UAST annotations. EXISTS: Kotlin text edits. | Quick fix on the plugin schema diagnostic: add `@Input`/`@Output` (and imports) to the matched task-action parameter; the model decides which annotation is required and which parameter is missing it. |
| 15 | `InvalidTaskActionTypeQuickFixFactory` | **MISSING** P-UAST (authoritative action type model). EXISTS: text-level diagnostic `invalid-task-action-type` in `src/pluginschema.rs` and heuristic `@TaskAction` scan. | Quick fix replaces an invalid tag with a valid task-action qname chosen from the model, or offers to create the missing implementation via `file-actions`; apply as a YAML tag edit. |
| 16 | `RemoveInputOutputAnnotationFixFactory` | **MISSING** P-UAST annotations + Kotlin PSI. EXISTS: text edits. | Quick fix removes `@Input`/`@Output` annotations from the matching task-action function/parameter; PSI verifies the annotation belongs to the diagnostic's declaration and removes the import when unused. |
| 17 | `RemoveInputOutputAnnotationFromParameterFixFactory` | **MISSING** P-UAST + Kotlin PSI. EXISTS: text edits. | Same as #16 but scoped to one parameter identified by the diagnostic/model, with exact parameter location from PSI. |
| 18 | `RemoveRedundantNullFixFactory` | **MISSING** P-UAST plugin schema Kotlin-defaults model. EXISTS: Kotlin text edits. | Quick fix on the redundant-null diagnostic in the schema Kotlin declaration: remove the `= null` default (and clean up unused imports) after model confirmation that the default is redundant. |
| 19 | `UnknownPropertyInUserTypeFactory` | **MISSING** P-UAST user-type model + Kotlin PSI. EXISTS: YAML/Kotlin text edits. | Quick fix on an unknown-property diagnostic: either remove/rename the YAML key or add the missing property to the user-type interface (PSI insertion); offer both through lazy resolve when both are legal. Needs user-type member lookup. |
| 20 | `AmperPluginQuickFixContributor` | **MISSING** P-UAST model + plugin build-problem producer. EXISTS: `code-actions`/`file-actions` are the host port for quick fixes (no build-problem registrar); offline plugin.yaml diagnostics already exist in `src/pluginschema.rs`. | Route plugin.yaml build problems into our `code-actions` provider: map official problem IDs to action builders and publish problems not covered by offline checks through `diagnostics.publish`. The contributor itself is equivalent to our provider dispatch; authoritative problems need the plugin model. |
| 21 | `AmperKotlinQuickFixContributor` | **MISSING** K-COMP (compiler diagnostics + PSI). EXISTS: Kotlin diagnostics provider receives text (`check_kotlin`), code-actions channel exists. | Map Kotlin compiler diagnostics to code actions once the host exposes compiler diagnostics; unknown fixes remain unavailable without PSI/compiler quick-fix data. P4 can offer only syntax-level fixes (clearly labelled approximation). |
| 22 | `UnknownPropertyInUserControlledType` | **MISSING** P-UAST settings-type model. EXISTS: diagnostics provider on YAML documents; cache/event infrastructure. | Diagnostics provider checks YAML properties against a cached settings-type member index (built from Kotlin files during background tasks); ignore declared schema keys and known shorthand; emit the official ID/message. Needs cross-file type lookup. |
| 23 | `ConstInitPropertyIsNotFullyResolved` | **MISSING** K-COMP (const evaluation). EXISTS: text diagnostics/analysis. | Diagnostic on plugin/command references to a `const` initializer that cannot be fully resolved; evaluate const initializers through the Kotlin model/compiler analysis. Text-only analysis cannot reliably distinguish constants; an optional CLI oracle would be a bounded fallback, not parity. |
| 24 | `PluginMissingSchemaClass` | **MISSING** P-UAST Kotlin plugin model. EXISTS: plugin.yaml diagnostics provider and text checks. | Resolve `schemaClass`/plugin-info class references during plugin model build (package + class index); emit the official diagnostic when the class is missing. |
| 25 | `PluginInvalidSchemaClass` | **MISSING** P-UAST Kotlin plugin model. EXISTS: plugin.yaml diagnostics provider. | Validate the resolved schema class shape (kind/visibility/annotations/members per official rules); emit the official diagnostic with the measured message/range. |
| 26 | `TaskDependencyLoop` | **MISSING** T-GRAPH. EXISTS: diagnostics provider, `kotlin show tasks` CLI output adapter (names only). | Build the task dependency graph from the plugin/task model; detect cycles with DFS/SCC; emit the diagnostic at the task location with the cycle path. The CLI `show tasks` listing is not a complete graph model. |
| 27 | `TaskOutputProducedByMultipleTasks` | **MISSING** T-GRAPH. EXISTS: diagnostics provider. | Aggregate declared task outputs/generated directories from the task model; report duplicate producers on the task declarations. |
| 28 | `UndeclaredGeneratedDirectoryOutput` | **MISSING** T-GRAPH. EXISTS: diagnostics provider. | Compare generated-directory declarations against task outputs in the model; emit the official diagnostic at the declaration. |
| 29 | `UnproducedInputInBuildDirectory` | **MISSING** T-GRAPH. EXISTS: diagnostics provider. | Check build-directory inputs against task producers in the model; report inputs produced by no task. |
| 30 | `KotlinSchemaBuildProblem` | **MISSING** K-COMP + plugin-schema Kotlin analysis (36 nested diagnostics: `CyclicClassReference`, `DefaultsInvalid*` ×7, `Forbidden*` ×20, `MustBePublic`, `NotInterface`, `TaskAction*` ×6, `Type*` ×3). | Route the host/compiler plugin-schema analyzer results through our diagnostics provider with official IDs and measured messages. P4 text scanning might cover a handful of trivial checks but must not claim parity; the real analyzer belongs in the Kotlin frontend, not in a wasm plugin. |

## 4. Design draft (plugin side)

### 4.1 Channel plan

No new host capability is required for the **editing mechanics**:

- Add `code-actions` to the existing Kotlin provider declaration in `plugin.toml`
  (`languages = ["kotlin"]`) alongside `definition`/`diagnostics`; reuse the
  already registered `file_actions` world for create/rename/delete.
- Emit inspections/diagnostics through the existing Kotlin `diagnostics`
  provider; publish non-provider results with `diagnostics.publish` where
  appropriate. Edit only files inside the project; VCS/control files stay
  refused by the host.
- Multi-file fixes stay atomic; use `code-action.data` + `resolve-code-action`
  (or `file-actions.resolve`) for choices and previews. Prompts are limited to
  the documented four (`ui.pick`, `ui.pick-many`, `ui.input`, `ui.confirm`)
  and only during resolve.
- No separate intention menu exists; all UAST intentions appear as code actions
  (same documented deviation as earlier parity batches).

### 4.2 Layered architecture

Proposed module layout (no code written in this pre-design):

1. **Model interface** (`kotlin_model`): read-only trait exposing Kotlin
   declarations (package, imports, classes/interfaces, modifiers, annotations,
   functions, parameters, properties, const initializers) and plugin declarations
   (settings types, task actions, commands, task graph). Adapters:
   - *Host PSI/UAST adapter* — the primary route, available only after the host
     API gate clears.
   - *LSP point-query adapter* — optional evidence from
     `language-servers.definition/references/hover-info/document-symbols` when
     a Kotlin LSP is running, `code.semantics` is granted and the project is
     trusted. Point queries can supplement navigation but cannot provide type
     members, compiler diagnostics or task graphs.
   - *P4 fallback* — in-plugin tree-sitter Kotlin parsing (or the existing text
     scanners) plus `document-indexer`/`workspace.symbols` data. Explicitly an
     approximation, never presented as authoritative PSI.
2. **Model cache**: build the plugin model in background work (`tasks.begin` /
   `tasks.begin-detached`), keyed by project root + `Project::generation` +
   file versions; invalidate on `file-opened`/`file-saved`/`files-changed`/
   `editor-focused`. Edit-path providers (50 ms soft) read only the cache;
   no file scans or process spawns on the edit path.
3. **Rule layer**: diagnostics and quick-fix builders grouped by capability
   cluster (K-PSI edits, P-UAST plugin model, K-COMP/compiler, T-GRAPH).
   Each rule maps model facts to the official diagnostic ID/message/range and
   returns existing `Diagnostic`, `code-action` or `file-action` data. Wording
   and IDs must be measured from the official plugin/CLI before implementation.
4. **Verification harness**: pure model/rule tests over fixture Kotlin and
   plugin.yaml files; mock-host wiring tests for provider dispatch, lazy
   resolve, prompt paths and edit application. No live host required for
   unit tests.

### 4.3 P4 evaluation route (not scheduled)

If the maintainer schedules the P4 evaluation, keep it a bounded spike:

- Measure adding a tree-sitter Kotlin grammar to the wasm32-wasip2 build
  (binary size, compile cost, runtime performance) and compare with the
  existing hand-written lexer/parser in `src/kotlinnav.rs` /
  `src/plugincompletion.rs`.
- Prototype only rules where syntax-level confidence is high and edits are
  small/reversible (for example candidate validation for task-action tags,
  annotation/property insertion confirmed by parser nodes), behind explicit
  "approximate" messaging.
- Use `document-indexer` and host `workspace.project.symbols` for cross-file
  navigation rather than duplicating a project index.
- Do not attempt type resolution, compiler diagnostics, const evaluation or
  full task-graph parity in the spike; record the remaining gap instead.

## 5. Gate conditions

### 5.1 Primary gate (authoritative model)

- A **stable host release** ships a plugin-accessible Kotlin/plugin model
  surface. Proposed shape (not present in 1.27.0; the host owns the naming):
  - read-only Kotlin PSI/UAST queries (classes/interfaces/functions/parameters/
    annotations/imports/const initializers), and plugin schema/task/settings
    model queries;
  - Kotlin symbol resolution or compiler diagnostics and plugin-schema
    build-problem feed;
  - task graph/task input-output model;
  - an editing story for PSI-safe rewrites (text edits are acceptable if the
    host validates/positions them).
- The **SDK pin is bumped** in `Cargo.toml` to a stable rev carrying the new
  wit package; `plugin.toml` `engines.openidea` floor is raised to the API
  level that declares the new surface; the local `openidea-plugin` CLI is
  upgraded to match and `openidea-plugin check` passes.
- The host capability patrol detects the wit/release change and produces an
  alignment plan with a per-API verdict ((a) implement on current pin, (b)
  SDK pin upgrade, (c) not applicable) per
  [agent-host-capability-patrol.md](../../agent-host-capability-patrol.md).
  Only after the stable release + pin bump gates clear does implementation
  dispatch.
- Upstream status note: the general PSI-like API request was declined on
  2026-12-22 (issue #3 comment). Until a new upstream decision or an accepted
  focused request exists, this gate is expected to stay closed.

### 5.2 Per-cluster gates

| Cluster | Items | Gate |
|---|---|---|
| K-PSI edits | 1, 3, 4, 9, 10, 11, 13, 14–17 (with P-UAST), 18 | Kotlin PSI/UAST read model + safe rewrite/annotation import support (3/14–17 also need P-UAST annotations). |
| P-UAST plugin model | 3, 5–8, 12, 14–20, 22, 24, 25 | Plugin schema/task/settings/user-type model in the host (or an officially supported plugin frontend). |
| K-COMP / compiler | 2, 21, 23, 30 | Kotlin compiler diagnostics/symbol resolution/const evaluation + plugin-schema Kotlin analysis feed. |
| T-GRAPH | 26–29 | Task graph model with tasks, dependencies, inputs, outputs and generated directories. |
| SETTINGS-REG / entrypoint | 1, 9 | Settings registry editing model and project entrypoint model. |

### 5.3 P4 gate

- Explicit maintainer decision to schedule the evaluation spike described in
  issue #3 (currently evaluation only, not scheduled).
- Acceptance criteria agreed before implementation: wasm size/latency budget,
  false-positive limits, explicit approximate labeling, and a documented list
  of items not reachable by syntax-level parsing.

## 6. Risks and open questions

- **Upstream availability**: the host maintainer declined a general PSI API;
  the authoritative-model gate may stay closed indefinitely. P4 cannot deliver
  type resolution, compiler diagnostics or task graphs, so any P4 output must
  be framed as an approximation, not parity.
- **Edit safety**: text edits derived from regex/heuristic Kotlin parsing can
  corrupt user code (visibility changes, class→interface rewrites, imports,
  annotation matching). Rules must require unambiguous matches, prefer lazy
  resolve/preview, and never apply destructive rewrites without strong
  evidence.
- **Edit-path budget**: all `providers` calls are ~50 ms soft / 500 ms hard
  and `diagnostics-provider` uses the same editor budget. Cross-file plugin
  models must be cached and invalidated by events; no compilation/spawn on the
  edit path. `tasks.begin` only helps commands/events, not editor providers.
- **LSP point queries**: `language-servers` requires a running declared server,
  `code.semantics`, trust, and supports only fixed point queries; it is not a
  Kotlin compiler or plugin-UAST model and cannot run in restricted projects.
- **Wasm/tree-sitter cost**: P4 adds a grammar dependency and parse cost in
  wasm32-wasip2; tree-sitter node names and host `syntax-decorations` nodes are
  not a stable cross-parser contract. Performance and size need measurement.
- **Semantics to measure before coding**: exact files/ranges mutated by each
  official action/intention (especially #1 settings registration, #5/#6/#12
  task commands, #9 entrypoint target), official messages/IDs for the 36
  `KotlinSchemaBuildProblem` diagnostics, and when imports are added/removed.
  The repository rule is to measure the CLI/official plugin, not guess.
- **Model freshness**: plugin declarations span `plugin.yaml`, Kotlin files
  and module config; cache invalidation must handle unsaved editor buffers
  (`providers`/`diagnostics` receive unsaved text, but background model builds
  read disk via `Project::read_file`, where unsaved editor contents also win
  only through the host read path—verify the behavior per call path).
- **Open question**: whether a focused upstream request for targeted LSP
  queries (e.g. resolve symbol at position) or a read-only Kotlin PSI slice
  should be filed again, needs a maintainer decision; this pre-design takes no
  position beyond recording the 2026-12-22 ruling.
- **Open question**: whether `documentIndexers` can index Kotlin plugin files
  usefully for a P4 subset (filename matching supports arbitrary globs/names;
  the host supplies syntax symbols), or whether indexed symbols are too coarse
  for plugin annotations/parameters.
