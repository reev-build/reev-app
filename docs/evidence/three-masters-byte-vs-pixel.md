# Three masters a re-cut moved: bytes, or pixels

2026-12-10. A runner re-cut runs `flutter test --update-goldens`, which rewrites
every master a test reaches, not only the ones failing. A passing master that
moves under a re-cut therefore proves only that it was rewritten. The two
possible causes are different findings: a re-encode is a note about the encoder,
a redraw is a defect in something drawn.

Both versions of each file were read out of git with `git show <rev>:<path>`,
compared byte for byte, then decoded and compared pixel for pixel in RGBA.

| master | versions compared | bytes | differing pixels | answer |
|---|---|---|---|---|
| packages/reev_settings/test/goldens/modelProvider_ar_dark_390.png | 740d7a0b -> e37f36e3 | 48878 -> 54155 | 0 of 329160 | re-encode |
| app/test/goldens/effort_pill_en.png | a6fd6567 -> 7a9aedde | 28786 -> 29197 | 1305 of 400000 (0.33%) | redraw |
| app/test/goldens/effort_pill_ar.png | 5985185b -> 7a9aedde | 28557 -> 28892 | 1317 of 400000 (0.33%) | redraw |

The run that raised the question (goldens-recut 48197325640, 12-09 02:56) was
refused by its own guard for four `test/shots/` paths and committed nothing, so
its own copies of these three are not in history. The measurements above are on
the pairs that later settled the same three masters.

## modelProvider_ar_dark_390: the same picture, written as RGBA

The two files decode to the same picture: 0 of 329160 pixels differ, and the
alpha plane in the newer file is 255 at every pixel, so the RGB planes carry all
of the content and they are identical.

What changed is the colour type in IHDR. The 12-07 master (740d7a0b,
"Re-baseline 62 goldens from the runner's own render") is type 2, RGB. The 12-10
re-cut (e37f36e3) is type 6, RGBA. An RGB PNG has no alpha plane at all; the
RGBA encode of the same frame carries 390x844 = 329160 alpha bytes, which
compress to about the 5277 bytes of growth.

So this master moves under every re-cut until the tree's copy is the RGBA
encode, which as of e37f36e3 it is. A re-cut of it from here should be
byte-identical while the engine build that cut e37f36e3 is the one cutting.

The row that raised this had already ruled the toolchain out: "same Flutter
3.50.2 and framework 7ba05ddf9b in both runs". That is true of the version
string and false of the encoder. Two encodes that disagree about whether to
write the alpha plane are two different engine builds, which is the hazard the
recut workflow's own header names when it records the engine content hash: a
version string pins the thing it names and not the thing that writes the bytes.
A toolchain comparison that stops at the version string cannot rule the encoder
out, so it should not be recorded as ruling it out.

## effort_pill_en / effort_pill_ar: the drawing had moved

Both masters were cut on 12-06 (00:57 en, 03:24 ar), before 238f65d2 at 04:27
("home: the suggestion chips say they scroll") put an edge fade over the end of
the chip row. The re-cut at 7a9aedde records that fade:

- en: 1305 of 400000 pixels (0.33%), one box, x456-483 y544-592.
- ar: 1317 of 400000 pixels (0.33%), one box, x16-43 y545-593.

Each box is exactly 28 px wide, which is `_EdgeFade`'s width
(app/lib/widgets/suggested_prompts.dart:178), and spans the chip row's full
height. The pixels inside it move from the chip's own background toward the
surface colour, which is what a gradient over `colors.background` does. The ar
frame's box is at the leading edge because that row is RTL.

Nothing ambient is in the frame. The test pins `greetingClock` to a fixed
DateTime and pumps a fixed 8 x 100 ms, and the pill's comparator reports
diffPercent 0 against these masters from both the runner and the sandbox
(app/test/effort_pill_golden_test.dart:35-43).

The fade sat unseen for three days because of the comparator's bound, not the
render: the default is 0.01, i.e. 1%, and 0.33% is inside it. That test now
bounds at 0.0001 and prints `GOLDEN_DIFF` on every compare, pass or fail, so a
master that drifts inside the bound is visible on the next gate run instead of
on the next re-cut.

## The census

Across the twelve runner re-cut commits on this branch (307 changed PNG paths,
305 with a predecessor in history), exactly one pair changed bytes without
changing a pixel: modelProvider_ar_dark_390 in e37f36e3. Every other re-cut
moved pixels, which is what re-cutting a failing master is for.

## What this patch changes

`packages/reev_settings/test/settings_test.dart` asserted the three section
masters at `goldens/${s.name}_ar_dark_390.png` at the framework's default bound.
They now compare through the same `_TolerantGolden` the pill test uses: 0.0001,
and a `GOLDEN_DIFF` line on every compare, pass or fail. The master that moved
here was pixel-exact, so this changes no result today; it changes what the next
sub-1% redraw in that file does, which is fail and name its percentage instead
of passing silently.

The three masters it now bounds tighter are already byte-identical on the gate's
own image, so the tighter bound reads 0 rather than failing on drift nobody
measured: the 12-10 re-cut ae23abe4 ran this package on the gate's image and
reported every master in it byte-identical except the one it was cutting
("41 passed, 1 failed on the missing file"). A green gate on this change is
therefore expected, and a red one would be a master that moved since 02:43
today, which is worth knowing.

## The rest of the goldens, counted and not changed

126 test files call `matchesGoldenFile`, 262 call sites. One of them, the effort
pill test, compares at a bound of its own. The other 125 files compare at the
framework default of 0.01, including the package that sets a comparator only to
choose which master to read (`packages/reev_git/test/flutter_test_config.dart`
selects by width, not by tolerance). That is a file family's worth of exposure,
not a handful of call sites, so it is recorded here rather than changed in this
patch: tightening 125 files' bound is a change that needs its own gate run and
its own evidence, and a red there would be a real sub-1% drift on a master
nobody has measured.

## For the next reader

- Compare colour type and pixels, not only bytes. A byte difference with no
  pixel difference is an encoder difference, and these two encoders differ in
  whether they write the alpha plane.
- A passing master that a re-cut rewrites is not evidence that nothing was
  drawn. Two of the three here were a real redraw that the 1% default bound
  could not see. The pixel comparison answers that question; the default bound
  answers a different one.
