# reev_timeline_rows

V4 timeline rows on `reev_design`, consuming `reev_state` row maps (`RowMap`).

Ground truth: original `packages/shared/src/zcode-protocol-v4/rows.ts` (closed union of 9 kinds) and
`ui/src/v4/ConversationRowView.tsx`. The frontend-understanding doc's 19-kind list does not match it.

- 9 row kinds: turnHeader, userInput, assistantText, reasoning, toolCall (fallback card + `toolRenderer` hook),
  artifact, subagent, hookInvocation, timelineMarker. Entry: `ReevConversationRowView(row: ...)`.
- 8 timelineMarker payloads: compact, forkNotice, modelChange (with/without source), goalVerify render as dividers;
  goalSet, forkCreated, retryNotice, checkpointRestored render nothing (same as the original default branch).
- Snapshot surfaces: ReevGoalBanner, ReevQuotaBanner, ReevPendingCommandRecoveryBanner, ReevOpeningIndicator,
  ReevWorkingRow, ReevPendingInteractionCard, ReevStatusPanel.
- Strings: `ReevRowStrings` (en + machine-drafted ar, add to native review list). Hook points: assistant markdown
  (`assistantTextBuilder`), tool renderers (`toolRenderer`), model labels (`modelLabel`).
- Arrow glyphs come from the design system (Noto Sans Symbols in the sans fallback, reev_design ef3176bf).
Tests: `flutter test` (goldens in test/goldens, LTR+RTL per kind, 2.0x scale overflow checks).
