# Where each fixture's shape comes from

A fixture is a rendering of what the tool actually returns, not a plausible
map. Each row below names the code the shape was read from; a row with no
source is a row someone invented.

| fixture | shape read from |
| --- | --- |
| automation | `reev-agent-tools/src/automation.rs` CronCreateTool result (`{"automation": ..., "message": ...}`) and `to_model_automation` for the field list |
| offpeak | `reev-agent-tools/src/automation.rs` OffPeakList result (`{"tasks": [...]}`) |
| session_context | `reev-agent-tools/src/session_context.rs:846-866` (status, sessionId, strategy, query, source, content, counts, truncated, references) |
| repo_map | `reev-agent-tools/src/repo_map.rs:286-290` (text body; meta carries filesShown, filesOmitted, filesTotal) |
| recall | `reev-agent-tools/src/recall.rs:72-74` (a text slice, with the offset hint when the artifact is larger) |
| doctor | `reev-agent-tools/src/doctor.rs:198` (a text report) |
| skill | `reev-agent-tools/src/skill_tool.rs:83` (skill body as text; meta carries name, content, baseDirectory, truncated) |
| message | `reev-agent-tools/src/messaging.rs:83` (formatted send confirmation as text; meta carries the envelope) |
| session_search | `reev-agent-tools/src/session_search.rs:216-225` (one line per hit: session, title, #message, role, snippet; "No matches found" when empty) |
| code_search | `reev-agent-tools/src/semantic.rs:978-996` (header line, then per-file blocks of numbered lines) |
| harness | `reev-agent-tools/src/admin.rs:150-152` ManageHarness get (pretty JSON of rules.ask, rules.deny and tools[]) |
| db | `reev-agent-tools/src/db_tools.rs:31-39` render_query (pretty JSON of columns, rows, rowCount, elapsedMs; a TRUNCATED header when truncated) |
| providers | `reev-agent-tools/src/admin.rs:119-126` ManageProviders result: `format!("{action} {status}: {v}")` where v is the redacted `ProviderTool::call` JSON (`reev-agent-auth/src/manage.rs:55-56` list: pending_approvals, providers, revision, status; each provider from `summary()` at `:140-145`) |
| task_output | `reev-agent-tools/src/bash.rs:783-789` TaskOutput result: `"[{status}] {command}\n{output}"`, status completed / failed (exit N) / running, or the still-running head when a blocking read timed out |
| repl | `reev-agent-tools/src/jsrepl/tool.rs:216-255` format_js_model_content: error header, logs, then `=> {result}`, `(no output)` when all three are empty |
| plan_enter | `reev-agent-tools/src/todo.rs:112-120` EnterPlanMode result: `"Entered plan mode. Explore read-only, then call ExitPlanMode with your plan."`, empty input schema |
| plan_exit | `reev-agent-tools/src/todo.rs:144-157` ExitPlanMode result: `"Plan approved. You can now start implementing it."`; the plan comes from the call input, and a denied ask returns an error output instead |
| browser | `reev-android/src/browser_tool.rs:116-200` BrowserTool result: `serde_json::to_string` of the executor's result (`{"ok":true,"elapsedMs":..,"state":{url,title,canGoBack,canGoForward}}` for getState, per `browser/tests.rs:83-85`); a failed command is the same JSON with `ok:false` and an error object, as an error output |

## Notes

- `harness` is the one family whose body is JSON the user is meant to see: ManageHarness get returns
  the harness config (rules.ask, rules.deny, tools[]), so a JSON body there is the answer, not a
  defect. Do not "fix" it the way session_context was fixed.
- `code_search` and `session_search` both carry structured results in meta while the body is text.
  The card cannot read meta - ToolCallRow has no field for it - so code_search parses the header
  line with two regexes and session_search reads only its input. See code_search_header_test.dart
  for the exact header shape those regexes are pinned to.

- The meta problem is wider than those two. Five families put their structured result in meta while
  the body is text, and ToolCallRow has no field for meta at all: the wire row is built as
  `output: {"text": ...}` (`reev-protocol/src/v4_bridge.rs:348`), which drops meta before the card
  ever sees the row. So every card either parses human-readable text or shows nothing structured.
  The fix is a meta path on ToolCallRow from the adapter, not a card change; until it exists, do not
  add another regex to work around it.

- `providers` is where that bites hardest, and there is no card-side fix. ManageProviders reports a
  queued change as a normal success: `status: "success"` on the row, body
  `add needs_approval: {...}` plus a second line `PENDING: nothing changed yet; tell the user to
  approve it in the app.` (`admin.rs:119-126`, meta `{"pending_approval": true}`). The card type has
  a pending state - ToolRowStatus.pendingApproval renders "Pending" / "معلّق" - but nothing sets it
  here, because the state lives in meta and meta does not reach the row. A card that renders this
  row as an ordinary result is therefore telling the user something happened when nothing did. That
  is a state distinction the engine has to send, not a wording the card can recover by reading the
  PENDING line out of the body; sniffing that English literal would be untranslatable and fragile.
  Left as a reported defect rather than worked around in the fixture.

- `task_output` carries no `display` on the wire: the engine builds the row from meta
  (task_id, status, exitCode, untrusted, origin, output, truncated, droppedBytes, outputPath) and
  nothing emits a TaskOutputDisplay, so the card's `secondary` from that display is always empty in
  a real row. The fixture has no display for the same reason.

- Two fixtures render tools the app cannot call today, and that is worth knowing
  before either is trusted as coverage: `offpeak` (OffPeakCreate/List) and
  `session_context` (ReadSessionContext). Both have implementations and both are
  registered only by an `AgentTools::with_*` builder that no host calls -
  `with_offpeak` and `with_session_context` have no call sites outside
  `runtime.rs`. The fixtures are faithful to the impls and will be live the day
  the host registers the tools; until then they are green for a row the app does
  not produce. The same reasoning is why `fixture_coverage_test.dart` keeps a
  separate `_noRegisteredTool` list: a fixture for a tool that cannot be called
  is not coverage of anything.

- `saved_workflows`, `saved_workflows_empty`, `saved_workflows_unreadable`: `ListSavedWorkflows`
  (`saved_workflow_tools.rs:263-296`). The body is the tool's own text: `- name (scope):
  description`, with ` When to use: ...` and ` Args: ...` appended when the saved file declares
  them; the empty-state sentence when there are none; and a second `- path: reason` list for files
  that would not read. The card renders no count, and the fixture is why: that second list means a
  count would have to know where the first one ends.

- `list_models`, `list_models_empty`: `ListModels` (`catalog.rs:367-410`). The tool answers inside
  `<models count="N">` ... `</models>` with one line per model, `[current]` and
  `[disabled: reason]` appended to the line they belong to; a host with no catalog answers
  `<models count="0">` and one sentence. The card drops the envelope, puts the count on the chip
  and keeps every line verbatim, marks included: `current` and `disabledReason` are fields in the
  tool's meta, so the card that should read them is the one that gets meta.

- `get_workflow_run`, `get_workflow_run_missing`: `GetWorkflowRun` (`workflow_runs.rs:154-232`).
  One run, described by the tool's own lines: `run <id>`, then `name:`, `status:`, `stopped:`,
  `script:`, `session:`, `waiting at holes:`, `pending questions:`, each omitted when it does not
  apply. A run the app is not tracking answers `run_not_found: ...` as an error. The card takes its
  primary from the input `run_id` and reads nothing out of these lines.

- `ls_tree`, `ls_truncated`: `LS` (`search_tools.rs:449-528`). A tree, written as it walks: the
  root as `- /abs/path/`, then one indented `- name` per entry with a trailing `/` on directories,
  and `(truncated at 1000 entries; list a subdirectory for more)` when the walk stops. Hidden
  files, `node_modules` and any `ignore` globs are skipped before the line is written. The card
  puts the tree in a code body and the path in the primary.
