#!/usr/bin/env python3
"""Pixel diff of kit parity goldens vs original reference shots.

usage: parity_diff.py [--shots DIR] [--goldens DIR] [--out DIR] [--tol 24]
                      [--max-pct 2.0] [--allow-resize]

Pairs `shots/<name>__<theme>__<dir>__<scale>__<W>x<H>.png` with
`goldens/parity_<name with - -> _>_<dir>.png`, for dir in ltr and rtl. Shots are
downscaled to the golden's size. Per-pixel tolerance: max channel delta.
Writes `<out>/<name>_<dir>_side.png` (shot | golden | diff) and report.md.

Three rules exist because a measurement tool that measures nothing looks exactly
like a clean run:

  * A missing shots directory is an error, not an empty comparison. The default
    path is outside this repo, so the wrong machine used to pair nothing and
    print an empty table.
  * A shot with no golden is a named SKIP in the report, and a run that pairs
    zero shots exits non-zero naming the path it looked in.
  * A shot whose size differs from its golden is a named MISMATCH and is not
    compared, unless --allow-resize says to distort it. Reference shots are
    1080x1920 at 3x, which is 360x640: a 9:16 phone, where the app's own goldens
    are 390x844, a 19.5:9 one. Resizing across those two aspect ratios invents
    the diff the tool exists to measure, so parity goldens for a 360x640 shot
    are rendered at 360x640 on purpose and must stay there.
"""
import argparse, glob, os, re, sys
from PIL import Image, ImageChops

SHOT = re.compile(r'^(?P<name>[^_].*?)__(?P<theme>dark|light)__(?P<dir>ltr|rtl)__'
                  r'(?P<scale>[0-9.]+)__(?P<w>\d+)x(?P<h>\d+)\.png$')
ALIAS = {'add-context-menu': 'add_context'}


def golden_path(goldens, name, dir):
    return os.path.join(goldens, 'parity_' + ALIAS.get(name, name.replace('-', '_')) + '_' + dir + '.png')


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--shots', default=os.path.expanduser('~/reev/ref/shots'))
    ap.add_argument('--goldens', default='test/goldens')
    ap.add_argument('--out', default='/tmp/parity')
    ap.add_argument('--tol', type=int, default=24)
    ap.add_argument('--max-pct', type=float, default=2.0)
    ap.add_argument('--allow-resize', action='store_true')
    a = ap.parse_args()

    if not os.path.isdir(a.shots):
        sys.exit(f'parity_diff: no shots directory at {a.shots}. '
                 f'Pass --shots with the directory that holds the reference shots.')
    os.makedirs(a.out, exist_ok=True)

    files = sorted(glob.glob(os.path.join(a.shots, '*.png')))
    if not files:
        sys.exit(f'parity_diff: {a.shots} holds no .png files.')

    rows, unmatched, paired = [], [], 0
    for s in files:
        m = SHOT.match(os.path.basename(s))
        if not m:
            unmatched.append(os.path.basename(s))
            continue
        name, dir = m.group('name'), m.group('dir')
        key = f'{name}_{dir}'
        g = golden_path(a.goldens, name, dir)
        if not os.path.exists(g):
            rows.append((key, None, None, 'SKIP: no golden at ' + g, ''))
            continue
        S0 = Image.open(s)
        G = Image.open(g).convert('RGB')
        shot_logical = (int(m.group('w')), int(m.group('h')))
        if shot_logical != G.size and not a.allow_resize:
            rows.append((key, None, None,
                         f'MISMATCH: shot {shot_logical[0]}x{shot_logical[1]} vs golden '
                         f'{G.width}x{G.height}, not compared (--allow-resize to distort)', ''))
            continue
        S = S0.convert('RGB').resize(G.size, Image.LANCZOS)
        d = ImageChops.difference(S, G).convert('L')
        mask = d.point(lambda v: 255 if v > a.tol else 0)
        px = list(mask.getdata())
        pct = 100 * sum(1 for v in px if v) / (G.width * G.height)
        bands = []
        for y in range(0, G.height, 60):
            c = mask.crop((0, y, G.width, min(y + 60, G.height)))
            k = sum(1 for v in c.getdata() if v)
            if k > 300:
                bands.append(f'{y}-{y + 60}:{k}')
        heat = Image.merge('RGB', (mask, Image.new('L', G.size), Image.new('L', G.size)))
        W = Image.new('RGB', (G.width * 3, G.height))
        W.paste(S, (0, 0)); W.paste(G, (G.width, 0)); W.paste(heat, (2 * G.width, 0))
        W.save(os.path.join(a.out, key + '_side.png'))
        rows.append((key, pct, mask.getbbox(), 'PASS' if pct <= a.max_pct else 'REVIEW', bands))
        paired += 1

    with open(os.path.join(a.out, 'report.md'), 'w') as f:
        f.write('| shot | diff % | bbox | status | heavy bands (y:px) |\n|---|---|---|---|---|\n')
        for r in rows:
            f.write(f'| {r[0]} | {"-" if r[1] is None else round(r[1], 2)} | {r[2] or "-"} '
                    f'| {r[3]} | {", ".join(r[4]) if len(r) > 4 else ""} |\n')
        f.write(f'\npaired {paired} of {len(rows)} named shot(s) in {a.shots}'
                f'{"; " + str(len(unmatched)) + " file(s) not in the naming convention" if unmatched else ""}\n')
    print(open(os.path.join(a.out, 'report.md')).read())
    if unmatched:
        print('not in the naming convention: ' + ', '.join(unmatched))
    if paired == 0:
        sys.exit(f'parity_diff: paired 0 shots out of {len(rows)} candidate(s) in {a.shots}. '
                 f'Nothing was compared, so this run proves nothing.')


if __name__ == '__main__':
    main()
