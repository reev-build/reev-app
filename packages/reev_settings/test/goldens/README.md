# db_profile goldens

Recorded on the gate's runner, never on a developer box: `.github/workflows/db-profile-goldens.yml`
re-renders the pair on the runner and commits only what changed. A golden's baseline is the gating
environment's render, so a master recorded anywhere else carries that box's anti-aliasing.

## Rule: a commit that changes what a surface draws carries its golden re-record in the same commit

Not a follow-up and not a fix-up commit on top. The re-record commit says what moved and by how much,
beside the old number, so the next reader can tell a deliberate deletion from a layout regression
without re-deriving it from pixels.

## 2026-12-07: db_profile_ar_dark_390 re-recorded after the retention row was deleted

The "Keep complete model I/O" row was removed on purpose (14e2ad5c), and with it the Arabic
description that the General card summarised, so this master moved by one text line.

Measured on run 47918663347 (head 19329413), master vs render:

- 658 of 585000 pixels, 0.112%
- one band only: rows 66 to 87 (22 rows), x 46 to 355
- nothing below row 87 differs (dy 0). The card keeps its height, so only the text line disappears
  and the list below it does not move. That is the pair of facts that makes this a deletion rather
  than a layout regression.
- per-row bright pixels across the band, master: 27 13 5 1 3 5 11 8 11 30 29 31 55 7 9 7 1 3;
  render: 13 11 7 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0.

The new master is that run's own `db_profile_ar_dark_390_testImage.png` from the
`golden-failures-packages` artifact, i.e. the gate's render of this commit's tree, not a local render.
