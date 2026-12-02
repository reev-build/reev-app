#!/usr/bin/env python3
"""Screenshot-diff harness for the goldens across all kits.

Workflow:
  1. Snapshot the trusted baseline:  cp -r test/goldens /tmp/golden-baseline
  2. Change the kit, run:            flutter test
  3. Compare:  python3 tool/golden_diff.py --baseline /tmp/golden-baseline \
                 --current test/goldens --out build/golden-report

Exit code is non-zero when any image differs by more than --threshold
(default 0.1% of pixels, anti-alias tolerant). The report directory gets one
diff image per mismatch (changed pixels highlighted) and an index.html
linking every compared pair, so a reviewer can eyeball exactly what moved.
New or deleted goldens are reported and counted as failures: a golden set
change is always a deliberate act.
"""
import argparse
import os
import sys

from PIL import Image, ImageChops


def compare(base_path, cur_path, diff_path, threshold):
    base = Image.open(base_path).convert('RGB')
    cur = Image.open(cur_path).convert('RGB')
    if base.size != cur.size:
        return 1.0, 'size %s -> %s' % (base.size, cur.size), None
    diff = ImageChops.difference(base, cur)
    gray = diff.convert('L')
    # Pixels differing by more than 8/255 in any channel count; below that
    # is rasterizer noise.
    changed = sum(1 for v in gray.getdata() if v > 8)
    total = gray.width * gray.height
    ratio = changed / total if total else 0.0
    if ratio > threshold:
        mask = gray.point(lambda v: 255 if v > 8 else 0)
        red = Image.new('RGB', base.size, (255, 64, 64))
        marked = Image.composite(red, cur, mask)
        blend = Image.blend(cur, marked, 0.5)
        os.makedirs(os.path.dirname(diff_path), exist_ok=True)
        blend.save(diff_path)
        return ratio, None, diff_path
    return ratio, None, None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--baseline', required=True)
    ap.add_argument('--current', required=True)
    ap.add_argument('--out', default='build/golden-report')
    ap.add_argument('--threshold', type=float, default=0.001)
    args = ap.parse_args()

    rows, failures = [], 0
    base_files = {f for f in os.listdir(args.baseline) if f.endswith('.png')}
    cur_files = {f for f in os.listdir(args.current) if f.endswith('.png')}
    for f in sorted(base_files | cur_files):
        if f not in base_files:
            rows.append((f, 'NEW', 1.0, None))
            failures += 1
            continue
        if f not in cur_files:
            rows.append((f, 'DELETED', 1.0, None))
            failures += 1
            continue
        ratio, note, diff_path = compare(
            os.path.join(args.baseline, f), os.path.join(args.current, f),
            os.path.join(args.out, 'diffs', f), args.threshold)
        status = 'OK' if ratio <= args.threshold and note is None else (
            note or 'DIFF %.3f%%' % (ratio * 100))
        if ratio > args.threshold or note is not None:
            failures += 1
        rows.append((f, status, ratio, diff_path))

    os.makedirs(args.out, exist_ok=True)
    html = ['<html><body><h1>Golden diff report</h1><table border=1 '
            'cellpadding=4><tr><th>golden</th><th>status</th><th>diff</th>'
            '</tr>']
    for f, status, ratio, diff_path in rows:
        img = ('<a href="%s"><img src="%s" width="200"></a>'
               % (os.path.relpath(diff_path, args.out),
                  os.path.relpath(diff_path, args.out))) if diff_path else ''
        html.append('<tr><td>%s</td><td>%s</td><td>%s</td></tr>'
                    % (f, status, img))
    html.append('</table></body></html>')
    with open(os.path.join(args.out, 'index.html'), 'w') as fh:
        fh.write('\n'.join(html))

    bad = [r for r in rows if r[1] != 'OK']
    print('%d goldens compared, %d OK, %d failed' % (len(rows),
          len(rows) - failures, failures))
    for f, status, _, _ in bad:
        print('  %s: %s' % (f, status))
    print('report: %s' % os.path.join(args.out, 'index.html'))
    sys.exit(1 if failures else 0)


if __name__ == '__main__':
    main()
