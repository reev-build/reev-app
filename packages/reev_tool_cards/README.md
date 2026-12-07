# reev_tool_cards
Flutter port of REEV ToolCallBlocks. Pure `ToolCardSpec` builders + `ToolCard`/`ToolGroupCard`/`ToolRowList` widgets.
Covered (Waves 0-2 core): Execute, Read, Search, WebFetch, Edit (+diff view), Todo, Agent, AskQuestion, Skill,
SendMessage, TaskOutput/Stop, Goal, Plan/SwitchMode, MCP (generic), NodeRepl, SessionContext, ToolSearch,
Automation, Workflow family (generic), Fallback; groupers Explore/Execute/Changes; partial-JSON parser.
Not yet: syntax-coloured diff, MCP plugin UI, CUA, workflow graph/timeline (Wave 3/4). Run: `flutter test`.

## Known deviations from the reference
Recorded decisions, not oversights. Each one names what the reference does, what
this port does, and why the gap stays.

| Where | What a reader sees | Decision |
|---|---|---|
| When a tool card opens itself | The reference starts every card closed (`ToolLayout.tsx:108-113` @82a618d4), opens one once through `autoOpen` (`:157-167`) and collapses it again when the run completes (`:178-186`). Here a card that carries a body opens on arrival, a failed card always opens, and no card closes itself while the reader is looking at it. | Kept, on the owner's instruction, and the owner's instruction wins over reference fidelity. `/memory/knowledge/preferences/reev-ui-design.md:29` records his words "Tool executions must not collapse and re-expand on their own", and `:30` "tools/chat must not appear collapsed on return". `fde50cd4` ("tool cards: a body-bearing tool card opens by default") exists because he said he could not see inside a tool row without knowing to press it. The reference's *information* is kept: a failed card's status word is dotted-underlined and carries the error in a tooltip with a copy button (`ToolLayout.tsx:241-290`), covered by `test/status_word_test.dart`. Do not "fix" the open state back to the reference. Decided 2026-12-07. |
| Inline diff in an Edit/Write card | The reference runs Shiki with a real grammar for the file's language, so it colours every token class from a parse: types, calls, properties, operators, punctuation. This port colours reserved words, strings, numbers and comments from a per-language keyword list (`KeywordHighlighter` in `reev_code`), with the language taken from the patch path's extension, which is the same input the reference's `inferCodeLanguage` gets. | Kept for this cycle. The gap is real and visible: a Shiki grammar parses, and a keyword list cannot, so a type name or a call stays in the plain ink. Closing it means registering per-language grammars against `reev_code` - a parser plus a grammar asset per language - which is a package-scale change and belongs to its own cycle, not to a card row. What the card does carry is the shape: the row tint, the 3px bar and the gutter say added or removed, and the keyword inks say what the code is. Evidence: `test/goldens/diff_highlight_en_390.png` and `diff_highlight_ar_390.png`. Decided 2026-12-07. |
| Script gutter on the Workflow draft row | A line a diagnostic points at is flagged with `!` in front of its number, so line 2 draws as `!2`. At phone size the `!` reads as a leading digit and lines 2 and 3 look like 12 and 13, next to a diagnostic that says L2 and L3. | Kept. The flag is the reference's, it is in the committed golden, and changing the gutter character would be a deviation from the reference that someone later reverts. Evidence: `docs/evidence/tool-cards/gutter-flag-4x.png`, a 4x crop of `test/goldens/sections_en_390.png`. Decided 2026-12-06. |

### Why a wrapped diff line starts at column zero
Recorded so it is not re-opened as a defect. A long line in a diff card wraps
(`wrapLongLines: true`) and the continuation starts at the card's left edge
rather than under the line's own indentation. It reads acceptably because the
row keeps its background tint across the wrap, so the eye stays with it.

A hanging indent is not available: Flutter's text stack has no indent field
(`TextStyle` and `ui.ParagraphStyle` both lack one in 3.50.2) and this tree has
no helper, so a continuation can only be moved by splitting the paragraph into
visual lines or by painting the paragraph line by line in a custom render
object. The first re-measures the line and breaks a selection that spans the
wrap - `wrapLongLines` is a user setting and people copy diffs across lines in
the git pane - and the second is a hundred lines of selection-sensitive paint
code. Both cost more than the indent is worth. Decided 2026-12-07: keep the
wrap, live with column zero.

### Workflow fill row: three title states and a draft rail
The reference's fill row is not its own card. It is the CreateWorkflow row's
renderer with the hole vocabulary, selected by tool name, so a fill row and a
deploy row are one component in two vocabularies. It has three title states:

1. While the body streams: a shimmer, and no number.
2. On diagnostics: a draft title carrying the draft number, the count of places
   still broken, and the fact it has not run, with the compiler-feedback body
   under it.
3. When joined: a completed title carrying the hole's name, the number of
   phases, and the number of subagents, with an arrow affordance.

Its draft line is the parent rail with the fill in place: the head at full ink
over the fill's stations, and the neighbouring stations it goes between ghosted
at 40% on either side. The spec says that is the one thing a CreateWorkflow
draft never shows, and that the card grows into the same picture. A path fill
has no pen, as a path submission has none.

What this port has: state 1 as the running shimmer with no name at all, which is
the state; state 2's count and its "not run" in the status badge rather than in
the title, and no draft number; state 3's name only, with no phase or subagent
counts and no arrow. There is no draft rail, for a fill or for a draft. The name
itself is right: it is read from the display's `fill` block, which the tool writes
from the resolved hole on every outcome, joined or refused. The row's input never
carries it, because the transcript keeps the model's own `run_id`, `hole_id` and
`script`, which is why rows used to be titled by the hole's site id.

What the missing parts need, so the list is workable: the joined counts come from
the causality graph, counting the phases and the non-hole lanes whose `fill` is
the hole's id, not from the display payload. The draft rail is a timeline built
from that graph and narrowed to the fill. While the body streams there is no
display yet, so the stations are scanned out of the partial script instead.

The words for these three titles are not decided and no catalog keys exist for
them.

## Testing notes
A golden that nothing compares against is a picture, not a test. The sections
fixture spelled the CreateWorkflow display kind `create-workflow` while the
engine sends `create_workflow`, so the parser's case never matched and the card
never received the display at all. The golden master agreed with the bug and
stayed green, because it was rendered from the same wrong spelling. The fixture
now uses the wire's spelling and the render is byte-identical to the old master,
which is the proof that the card was always able to draw the block. A fixture
that mirrors a parser's spelling instead of the wire's hides this class of bug,
and a golden only tests the code path its fixture actually reaches.
