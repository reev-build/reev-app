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

## Notes

- `harness` is the one family whose body is JSON the user is meant to see: ManageHarness get returns
  the harness config (rules.ask, rules.deny, tools[]), so a JSON body there is the answer, not a
  defect. Do not "fix" it the way session_context was fixed.
- `code_search` and `session_search` both carry structured results in meta while the body is text.
  The card cannot read meta - ToolCallRow has no field for it - so code_search parses the header
  line with two regexes and session_search reads only its input. See code_search_header_test.dart
  for the exact header shape those regexes are pinned to.
