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
  next gate run instead of on the next re-cut. `GOLDEN_DIFF` in
  `app/test/effort_pill_golden_test.dart` and
  `packages/reev_settings/test/settings_test.dart` is the shape.
- The bound is chosen from a measurement, not a preference. The pill test's
  0.0001 is there because the runner and the sandbox both read 0 against those
  masters; the slack is a hair above zero, not a margin of comfort.
- If you cannot say the bound in pixels of that frame, you have not set one.

## The count, and what not to do with it

126 test files call `matchesGoldenFile`, 262 call sites. One file compares at a
bound of its own. The other 125 compare at the framework default.

Do not tighten them in a sweep. Each file's masters were cut on some machine, and
a tighter bound on a master that has drifted under 1% turns a green suite red
with a real finding nobody has measured yet: that is a change that needs its own
gate run and its own evidence, file by file or package by package, with the
`GOLDEN_DIFF` line naming the master and its percentage when it goes red.

The order that works: a file being edited for another reason gets its bound
tightened in the same change, with the numbers recorded in the commit. That is
how the pill test and the settings section masters got theirs. A file nobody is
touching keeps its default until someone has a reason to run it.
