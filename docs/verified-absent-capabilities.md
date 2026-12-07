# Verified absent capabilities

What this file is for: comments in this tree that say a capability is missing. Each row below was
checked against source and the absence is real, so a reader can trust or correct such a comment from
here instead of re-deriving it. A row is evidence about today's tree, not a decision: if a feature is
added, delete the row with the comment it defends.

Why it is worth checking at all: of four such comments a later lane then tried to fix, three
described a capability as missing that we had already shipped and tested, and the code was correct
under every one of them. A comment claiming absence is a claim, and it has to be checked before
anyone builds against it - including when it is not in this table.

How the list was built: a sweep for comments claiming absence found 178 phrase hits, 48 blocks that
claim absence, 14 that name something checkable, and 4 that were wrong. The ten below are the true
ones. Do not sweep the other 34 blocks: they are local design rationale, not capability claims, and
reading them as a backlog is how this becomes a forty-comment cleanup that fixes nothing.

| Where | The claim | What was checked |
| --- | --- | --- |
| app/lib/sidebar/task_context_menu.dart:19 | no provider-config file path on the wire | no such field anywhere in reev-protocol |
| app/lib/shell/media_preview_host.dart:16 and packages/reev_media_preview/lib/src/media_host.dart:30 | no local-url preview branch in the hub | media_preview.rs:102 says so outright, and refreshPlaybackUrl and release both error as authorizer-only; only the inline base64 branch exists |
| app/lib/shell/subagent_directory_pane.dart:17,44 | the subagent list has no cursor | reev-extensions/src/subagent_runs.rs:276 returns every run, filtered by parent and status only |
| packages/reev_state/lib/src/sessions/sessions_index_ws.dart:7 | no v4/controller/* methods in the hub | zero hits in backend/crates |
| app/lib/shell/other_sections.dart:255 | no browser-data service in reev-protocol/src/services | clearCookies exists only as an agent tool method, not as a settings route; no browser-data service in the directory |
| packages/reev_settings/lib/src/sections/model_provider_section.dart:1665 | ProviderModelMeta has no output-modality field | settings_state.dart:815-841 carries inputModalities only |
| app/lib/shell/files_ops.dart:68 | a write with no expectedRevision is create-only | files.rs:658-660; true behaviour, correctly described |
| packages/reev_settings/lib/src/widgets/mcp_import_dialog.dart:75 | importMcpServers writes the global user config only | backend/crates/reev-extensions/src/mcp.rs:385 sets `let target = config_path(Source::Zcode, home, None);`, dispatched from rpc.rs:839 in the same crate |
| app/lib/screens/state_session_controller.dart:1207 | the reference has no subagent.controlWorkId | no hits in zcode/packages/ui |
| app/lib/sidebar/search_backend.dart:296 | no conversation search service in reev-protocol/src/services | the services directory has no search service; fsearch.rs is file search |

## Near miss: a capability gap, not an absent capability

app/lib/sidebar/connected_sidebar.dart:413 says the hub has no mark-unread command. That part holds.
Its parenthetical - that tasks.unread_at is written by nothing outside its tests - does not:
reev-agent-core/src/taskindex.rs:38-43 and :144-171 patch it with an expected watermark, which is the
reference's expectedUnreadAt shape. The index can already do this; only the wire route is missing.
Whoever picks this up is adding a route, not building the mechanism, and the comment should say so.

## How to re-check

Open the cited file at the line, and for the backend rows grep the crate named in the third column
rather than reading the whole service directory. Rows 2, 3, 5 and 10 were re-verified against source
on 2026-12-07, independently of the sweep that produced the list; the rest are the sweep's result.
