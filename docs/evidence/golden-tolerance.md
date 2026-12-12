# A golden compare at the default tolerance is not a comparison

2026-12-10.

The framework's default golden comparator accepts a difference of up to 0.01 of
a frame's pixels. That reads as "1%" and is written down nowhere near the test
that relies on it. On a 390x844 frame it is 3291 pixels. On the composer's
500x800 pill frame it is 4000, and a whole 28x49 element is 1372 of them: an
element can appear, move or vanish and the compare still passes.

It is not hypothetical here. The effort pill masters carried a 0.33% redraw (the
chip row's edge fade, one 28x49 box) for three days while the gate stayed green.
What surfaced it was a re-cut that rewrote the file, not the test that is
supposed to pin it (docs/evidence/three-masters-byte-vs-pixel.md). The same
morning, the session pane lane measured a status word moving 67 points at normal
text size in a header that the same default would have accepted.

## The rule

A golden compare with a default tolerance is not a comparison. It is a smoke
test that happens to produce images.

- A test that pins pixels states its own bound, and prints the number on every
  compare, pass or fail, so a master drifting inside the bound is visible on the
  next gate run instead of on the next re-cut. The bound, the line and the
  failure live in one place, `BoundedGolden` in
  `packages/reev_test_support/lib/src/bounded_golden.dart`, installed per test
  file with `useBoundedGolden('test/<file>.dart', tolerance: <the bound>)`.
  `GOLDEN_DIFF` is the line it prints.
- The bound is chosen from a measurement, not a preference. The pill test's
  0.0001 is there because the runner and the sandbox both read 0 against those
  masters; the slack is a hair above zero, not a margin of comfort.
- If you cannot say the bound in pixels of that frame, you have not set one.

## The count, and what not to do with it

126 test files call `matchesGoldenFile`, 262 call sites. Eight of those files
state a bound of their own, 32 call sites in all; the other 118 files and 230
call sites compare at the framework default and are smoke tests. That split is
the decision of 2026-12-12, and it is written here so a reader does not have to
guess which is which from a file's contents.

The eight, and the surface each one pins:

| file | sites | what it pins |
|---|---|---|
| `app/test/effort_pill_golden_test.dart` | 2 | the composer's effort pill: the level word, en and ar |
| `app/test/shell_test.dart` | 3 | the home screen and the side pane, 1x and 2x text |
| `app/test/sidebar_test.dart` | 3 | the sidebar: task titles, running dot, project groups |
| `app/test/session_transcript_golden_test.dart` | 1 (15 masters) | the transcript a person reads: reply body, markdown, permission prompt, time label; three widths, both directions |
| `app/test/connect_screen_test.dart` | 1 | the first-run connect screen |
| `packages/reev_settings/test/settings_test.dart` | 14 | every settings section at phone, rail and desktop sizes |
| `packages/reev_composer/test/view_test.dart` | 6 | the composer: field, attachment strip, model menu, popups, RTL |
| `packages/reev_tool_cards/test/status_word_golden_test.dart` | 2 | the tool card's status word, closed and expanded |

What puts a file on that list: a wrong pixel there is a defect a person would
notice and say so about - a word that changed, a control that moved, a label that
dropped out - rather than a shape that is roughly right. Everything else is a
smoke test, and a red in one of them means the shape changed and nobody has
measured the pixels yet.

Do not tighten the remaining 118 in a sweep. Each file's masters were cut on some
machine, and a tighter bound on a master that has drifted under 1% turns a green
suite red with a real finding nobody has measured yet: that is a change that
needs its own gate run and its own evidence, file by file or package by package,
with the `GOLDEN_DIFF` line naming the master and its percentage when it goes red.

A file being edited for another reason gets its bound tightened in the same
change, with the numbers recorded in the commit. That is how the pill test and
the settings sections got theirs, and how the other six on the list got theirs on
2026-12-12: every master in all eight files measured 0.0000% on the tip, so the
tightening changed no result that day and changed what the next sub-1% redraw
does. A new golden of a surface on this list states its bound; a new golden
anywhere else is a smoke test until someone has a reason to run it.
