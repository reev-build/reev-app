# Pane goldens

These files are recorded by `test/golden_test.dart`, which mounts `SessionPane`
with no `rowBuilder`. The pane then falls back to its own default row,
`lib/src/widgets/row_view.dart`.

**That widget has no production call site.** The app's only mount of
`SessionPane` (`app/lib/screens/session_screen.dart:1609`) passes a `rowBuilder`
at `:1619` and draws the app's own row (`ReevConversationRowView`). So a scene
here can be pixel-perfect and the shipped transcript can still be wrong.

What these are for: keeping the pane's default row honest for the tests that
mount it. 26 of the 29 pane test files mount `SessionPane` without a
`rowBuilder`, so this is the row most of the package's green is about.

What they are not: evidence about what users see. That is
`app/test/session_transcript_golden_test.dart`, which mounts the app through
`SessionScreen` and captures the transcript the app actually draws.

If a scene here fails, measure the band before re-recording it (see
`app/test/goldens/README.md` for the method). If a scene here disagrees with the
app-level one, the app-level one is right.

# Why these masters were re-recorded on 2026-12-07

Thirty-three masters in this directory were re-recorded in the merge
`914046fd` (branch `goldens-pane-stale-98272859`, source head `20ae4491`) on
top of `98272859`. Two explanations were offered for the 33 `golden_test`
failures that prompted the re-record, and they imply opposite actions, so the
change was measured instead of argued.

- The pane lane said the masters were stale: `perm-cluster` changed the
  permission dock, which sits lower and gained a hint line, so every scene
  containing it moved.
- The session-callbacks lane said it was a font-environment artefact, citing
  "the same 33 fail on an untouched tree with a 17.13% pixel diff".

## What the pixels say

Method: each re-recorded master was compared with the master it replaced
(`914046fd^1`), per pixel, with a change threshold of more than 8 levels on any
channel. For each frame the best rigid vertical translation was searched over
-30..+30 px, and the leftover after that translation was measured both as a
changed-pixel fraction and by locating its densest 24 px band.

The 33 split into two groups, and neither looks like a font change.

| group | frames | raw diff | rows changed | best translation | leftover | where the leftover sits |
| --- | --- | --- | --- | --- | --- | --- |
| permission scenes (ar_rtl permission, permission_simple, permission_wire_ar; en permission; 3 sizes each) | 15 | 14.9-24.1% | 65.5-74.6% | +22 px | 2.2-5.0% | one ~24 px band near the bottom |
| question scenes (ar/en, dark/light, question and question_multi; 3 sizes each) | 18 | 0.48-1.38% | 4.1-4.5% | none (0) | 0.48-1.38% | one ~38-row band at the bottom (y784..808 on 844-tall, y855..879 on 915, y872..896 on 932); nothing else in the frame changed |

So the permission scenes are a rigid 22 px vertical move plus one new line, and
the question scenes are the same new line and nothing else.

A font substitution cannot be confined like that. It rewrites every glyph in the
frame, so it shows up as noise spread across all the text, no vertical
translation reduces it, and it can never leave 65-75% of the rows matching to
within 2-5% after a 22 px shift. On the 18 question frames the old and new
masters agree everywhere outside the dock band.

The 17.13% figure in the second account matches the permission group's raw diff
(14.9-24.1%), and that raw number is dominated by the 22 px translation rather
than by glyph noise.

Note also that the move is 22 px, not the "about 11 px" the pane lane reported.

## What this does not settle

These numbers describe the difference between the old masters and the new ones.
They do not say whether the old masters ever matched CI's renderer. If
`reev_session_pane` is green on a head that predates this re-record, the 33
failures exist only on development machines and re-recording them would turn a
green CI red; if it is red with the same 33 scenes, the re-record is the fix.
That question is answered by the `dart-packages` job, not by this note.
