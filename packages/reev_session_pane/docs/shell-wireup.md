# Shell wire-up spec: workflow confirmation settings, artifact strip, run digest, settings-change row

Intended home: `packages/reev_session_pane/docs/shell-wireup.md`.
Base tree: wip-stack aaf3d52 + pane model-line delta (patch `reev-pane-model-line-aaf3d52.patch`).
Reference source: zai-org/ZCode v4.0.0 (a4b44451). Audience: shell lane. Every field name below was checked against the live tree; nothing here is aspirational.

## 1. Model catalog for the confirmation window's model line

Pane entry points (all in `packages/reev_session_pane`):

- `lib/src/logic/workflow_settings_model_choices.dart`
  - `buildWorkflowSettingsModelCatalog({providers, models, format})` returns `WorkflowSettingsModelCatalog<ThoughtLevelOption>`.
    - `providers`: `List<({String providerId, String providerName})>`
    - `models`: `List<WorkflowCatalogModel>` where `WorkflowCatalogModel(providerId: ..., modelId: ..., thoughtValues: [...])`
    - `format`: `(String id, [Map<String, Object>? values]) -> String`, a PaneStrings-backed formatter (same shape the pane tests use: `s.t(paneMessageKey(id))` / `s.tf(...)`).
  - `WorkflowSettingsModelChoices<ThoughtLevelOption>(formatMessage:, catalog:, sessionModel:)` where `sessionModel` is `({String providerId, String modelId})?`.
- `WorkflowPermissionBlock(modelCatalog:, sessionModel:, onSettingsChange:, onSettingsBlockedChange:)` in `lib/src/widgets/workflow_permission.dart`.

### 1.1 Data source and field mapping

Use `sessionModelCatalogProvider(sessionId)` (`packages/reev_composer/lib/src/catalog.dart`). It already merges the hub registry view (`host/model-selection/getView` via `registryModelCatalogProvider`, `app/lib/shell/model_registry_hub.dart`) with session thought levels and guarantees the current model. Map it like this:

| Pane field | Source | Notes |
| --- | --- | --- |
| `providers[i].providerId` | `ModelCatalog.providers[i].id` | 1:1 |
| `providers[i].providerName` | `ModelCatalog.providers[i].label` | empty label falls back to bare modelId on screen, never the providerId |
| `models[i].providerId` | `ModelCatalog.models[i].providerId` | 1:1 |
| `models[i].modelId` | `ModelCatalog.models[i].id` | the RAW model id. Do NOT pass `ModelOption.label`: the window's menu item name is the raw modelId (zcode `modelSelectionGroups.ts`: `name: modelId`); `displayName` from model rule config is a composer-only display name. |
| `models[i].thoughtValues` | `ModelCatalog.models[i].thoughtValues` | wire values low-to-high. Labels come from the pane's own thought-level table (`thought_levels.dart`); `ModelOption.thoughtLevels` (labels) and `ModelOption.defaultThought` are NOT consumed by this surface. A fresh pick takes the LAST value (`completeNewModelSelection`, `packages/provider/src/model-selection-config.ts`: `values.at(-1)`), which the pane applies itself. |
| `sessionModel` | snapshot `settings.model.current.ref` -> `{providerId, modelId}` | absent -> the session entry label is the localized fallback word ("session model") |

Exclude `ModelOption` entries with `synthesized == true` (added by `catalogWithCurrent`): they are a display guarantee for the composer picker, not evidence the model exists in the registry. The confirmation window's unavailable-detection depends on the exclusion.

### 1.2 Missing-data behavior (already implemented pane-side; do not compensate in shell)

- `modelCatalog == null` (hub unanswered or failed): the model line is the non-selectable sentence. Never offer a picker the agent could not serve.
- Catalog ready with zero groups (`noCatalog`): same non-selectable sentence.
- Model in the draft but absent from the ready catalog: "unavailable" badge plus `onSettingsBlockedChange(true)`; picking a listed model reports `false`.
- `thoughtValues` empty: no thought chip; the canonical carries no `$level`.

### 1.3 Answer plumbing (shell)

- Gate: while `onSettingsBlockedChange` last reported `true`, disable Allow options whose `PermissionOption.kind` is `allowOnce` or `allowAlways` (the original's `isWorkflowSettingsCarrier`; deny/custom are never gated).
- Content: `onSettingsChange` delivers `WorkflowAskSettingsContent?`. Non-null -> serialize its two optional fields `subagent_model` (`String?`; null = back to session model) and `max_concurrency` (`int?`; null = back to default concurrency) and attach them to the allow answer. Null content = nothing changed; send the bare answer with no content key. This mirrors zcode `onRespond(requestId, option, feedback?, content?)` where content appears only on the workflow ask's allow answer (`PermissionDialog.tsx`).
- Transport: `ReevInteractionCommands.resolvePermission` (`packages/reev_state/lib/src/ws/interactions.dart`) builds `answer = {'optionId': ..., 'freeText': ...}`. Add an optional `content` key carrying the map above. Backend follow-up: the bridge/engine must forward that content on the permission response (zcode attaches it to the allow response for the workflow confirmation; the exact engine-side field is owned by the backend lane).

## 2. What PermissionDock cannot supply, and the minimum PermissionPrompt input

### 2.1 The gap

`pane.PermissionPrompt` (`lib/src/model/state.dart`) carries `id, subject, detail?, options, risk, command?` only. `WorkflowPermissionBlock` needs a `WorkflowPermissionRequest`:

| `WorkflowPermissionRequest` field | Meaning | Available today? |
| --- | --- | --- |
| `requestId` | interaction id | YES: `PendingInteraction.interactionId` |
| `input` | the raw tool input record (`request.raw`): keys `subagent_model`, `max_concurrency`, `adjustable_settings` (`{subagent_model: bool, concurrency_ceiling?: int}`), `model_bindings`, `script`/`script_ref`, `run_id`, `predecessor`, `holes`, `saved` | YES: `PendingInteraction.detail` IS this record when the engine sent `input`. The v4 bridge puts it there (`backend/crates/reev-protocol/src/v4_bridge.rs`, permission.requested mapping: "`detail`: the tool input when the engine sends one"). Today `permissionPrompt()` in `app/lib/screens/state_session_controller.dart` DROPS it (`d is String ? d : reasonDetail`). |
| `kind` | wire tool name for the amend/fill/save matchers (`matchesWorkflowToolName` normalizes: createworkflow / amendworkflow / fillworkflowhole / saveworkflow) | YES: `PendingInteraction.toolName` |
| `title` | secondary matcher input | YES: the reason title segment (`reason.split(': ').first`) or `summary` |
| `displayKind` | `display.kind` == `create_workflow` gates the timeline graph | NO: the bridge does not pass `display` on permission payloads |
| `causalityGraph` | `display.causalityGraph` for the in-window timeline | NO: same bridge gap |

### 2.2 Minimum change (shell only, no wire change)

In `permissionPrompt()`: when `i.detail is Map` and `i.toolName` matches a workflow tool name, build `WorkflowPermissionRequest(requestId: i.interactionId, input: i.detail, kind: i.toolName, title: <reason title segment>)` with `displayKind: null, causalityGraph: null`. Render `WorkflowPermissionBlock` above the existing `PermissionDock` options (the dock keeps owning the option row and free-text slot) and wire section 1.3's callbacks. With no graph the block renders the script view; everything else (holes chips, settings lines, model chips, bound stepper, lineage) works.

### 2.3 Backend follow-up (not shell)

Pass the engine's `display` projection through on the permission payload (`payload.display = {kind, causalityGraph}`, same bounded shape as toolCall rows) so the window can render the graph. Also decide the engine-side field for the answer `content` (1.3).

### 2.4 Known behavior difference to decide (shell product call)

In zcode, Deny+feedback on the workflow ask becomes a Refine (feedback upgrades to a real user message, `workflow_refine_feedback`); REEV's dock answers the deny option with the text. The pane does not own this.

## 3. Artifact-data seam (feeds the artifact strip delta)

### 3.1 What the pane declares

- `WorkflowArtifactData { String id; WorkflowArtifactKind kind; String? title; int? version; }`
- `WorkflowArtifactKind`: closed set `file | markdown | chart | table | metrics | board` (zcode `ARTIFACT_KINDS`, `workflow-runs-artifacts.ts`). Unknown kind = the summary is unusable and dropped (the original's own rule: "一张认不出种类的卡既选不出图标也分派不了渲染器").
- Feed interface: `WorkflowArtifactLookup = List<WorkflowArtifactData>? Function(String workflowRunId)` (null = no feed; empty = the run published nothing). Strips take the resolved list directly, so widget callers never see the lookup.
- Open hook: reuse the existing `PaneHost.onOpenArtifact(String id)` (`lib/src/interfaces/controller.dart`); absence of the callback disables pills (the original gates openability on callback presence).

### 3.2 Strip semantics being ported (zcode `WorkflowArtifactStrip` + `WorkflowArtifactPill` + `artifactPresentation.tsx`)

- At most 3 pills visible (`ARTIFACT_CHIP_MAX_VISIBLE = 3`); the rest fold into one equal-width `+N` chip; when the emission side cut the list, the chip reads `+…` (`truncated: true`).
- Sizes: `md` (32px, timeline strip / hub recent) and `sm` (24px, single-line contexts).
- Title: `title?.trim() || id`, truncated to 24 chars on the chip, full title in the tooltip (default tooltip "<kind word> · <title>").
- Version badge only from v2 (`version ?? 1`; v1 is noise). Republish re-keys the tail slot.
- Pills are buttons; taps on a pill never reach the host row (in Flutter: pill GestureDetector wins; the strip itself does not absorb taps on gaps or the `+N`).
- Entry stagger 30ms per pill (`PILL_STAGGER_MS`).

### 3.3 Host mapping (when the feed exists)

Engine `artifact-published` events reduce to per-run summaries `{id, kind, version, title?, contentType?, bytes?, primary?}` (`workflowArtifactSummary`, limits: `WORKFLOW_ARTIFACT_LIMITS`). The shell builds the lookup from those summaries keyed by run. REEV's current `ArtifactRow {id, title}` carries no kind/version: rows without a kind keep today's plain ListTile rendering; the strip renders only fully-specified summaries. Backend follow-up if the engine does not yet emit artifact events for REEV sessions.

## 4. Run-digest feed and settings-change feed (delta 3)

### 4.1 Run-digest feed

`WorkflowRunDigest` needs `WorkflowRunCardSummary` (`ToolCallBlocks/fileSummaryTypes.ts`): `{runId, toolCallId?, status, stopReason?, nodesSettled, nodesTotal, actors, ...}` plus the launch graph (`display.causalityGraph` of the CreateWorkflow row), pending-question count, and callbacks (open/resume/cancel/openPill/openWorkspace/openArtifact/providerName/settingsHost).

Pane seam: `WorkflowRunDigestSummary` (pane-owned struct mirroring the fields above) plus per-field optionality. The honest missing-feed state is part of the original: `summary == null` renders the neutral single-line card (kind word "workflow ended", no lamps, no tracks, no Cancel/Resume, only the open affordance, which itself disappears without `onOpenRun`). The pane delta implements both states; the shell fills the summary when a run-state projection exists.

REEV has one now, so this is a shell adapter and not a backend item. The snapshot the hub sends carries `workflowRuns` as `{revision, runs: [...]}` (`packages/reev_state/lib/src/conversation/models.dart:47-48`, parsed at `:115`), and the rows already carry `runId`, `status`, `nodesSettled` and `nodesTotal` - the status panel joins them to background works today (`app/lib/screens/state_session_controller.dart:1215-1247`, `app/lib/screens/session_screen.dart:1165-1176`). What the projection does not carry is `toolCallId`, `actors`, the launch causality graph and the pending-question count, so the shell fills what it has and the digest renders its degraded state for the rest. Nothing is faked either way.

### 4.2 Settings-change feed

`workflowSettingsChange.ts` + `WorkflowSettingsChangeRow.tsx` read one metadata block off a controlOnly turn/row: `WorkflowSettingsAmendMeta {predecessorRunId?, subagentModel?: {from?, to?}, maxConcurrency?: {from?, to?}, ceiling?}` (`workflow-row-meta.ts`). Rules: only changed fields are present; `to` absent means "back to default" (model = session model, limit = default concurrency); `to == ceiling` also reads as default; `predecessorRunId` absent means the change applied in place (render the line, no new run card).

Pane seam: the row model gains the optional amend meta on the relevant row; absent meta = the row is not emitted at all (never render an empty change line). The transcript line composes segments model-first, limit-second ("Settings adjusted · subagents switch to X · at most N at once"); the detail page's provenance block reuses the same meta with from -> to rows. Provider name resolution reuses the same `providerName` lookup as the model line (fall back to bare modelId, never providerId).

## 5. What the shell should NOT do

- Do not pass composer display names (`ModelOption.label`) into the workflow window.
- Do not synthesize placeholder artifacts, runs, or amend metas; every surface has a defined empty state.
- Do not gate on `provider.config` access kinds in the shell; the pane already encodes the builtin-family and group-label rules.
