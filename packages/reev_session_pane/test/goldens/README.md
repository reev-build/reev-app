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
