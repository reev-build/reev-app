#!/usr/bin/env python3
"""Pixel diff of kit parity goldens vs original shots.
usage: parity_diff.py [--shots DIR] [--goldens DIR] [--out DIR] [--tol 24] [--max-pct 2.0]
Pairs shots/<name>__dark__ltr__1.0__390x844.png with goldens/parity_<name with - -> _>_ltr.png.
Shots are downscaled to golden size. Per-pixel tolerance: max channel delta.
Writes <out>/<name>_side.png (shot | golden | diff) and report.md."""
import argparse, glob, os
from PIL import Image, ImageChops
ap=argparse.ArgumentParser()
ap.add_argument('--shots',default=os.path.expanduser('~/reev/ref/shots'))
ap.add_argument('--goldens',default='test/goldens')
ap.add_argument('--out',default='/tmp/parity')
ap.add_argument('--tol',type=int,default=24)
ap.add_argument('--max-pct',type=float,default=2.0)
a=ap.parse_args(); os.makedirs(a.out,exist_ok=True)
rows=[]
for s in sorted(glob.glob(a.shots+'/*__dark__ltr__1.0__390x844.png')):
    name=os.path.basename(s).split('__')[0]
    g=os.path.join(a.goldens,'parity_'+{'add-context-menu':'add_context'}.get(name,name.replace('-','_'))+'_ltr.png')
    if not os.path.exists(g): rows.append((name,None,None,'NO GOLDEN')); continue
    G=Image.open(g).convert('RGB'); S=Image.open(s).convert('RGB').resize(G.size,Image.LANCZOS)
    d=ImageChops.difference(S,G).convert('L')
    m=d.point(lambda v:255 if v>a.tol else 0)
    n=sum(1 for v in m.getdata() if v); pct=100*n/(G.width*G.height)
    bb=m.getbbox()
    # band summary: rows of 60px
    bands=[]
    for y in range(0,G.height,60):
        c=m.crop((0,y,G.width,min(y+60,G.height))); k=sum(1 for v in c.getdata() if v)
        if k>300: bands.append(f'{y}-{y+60}:{k}')
    heat=Image.merge('RGB',(m,Image.new('L',G.size),Image.new('L',G.size)))
    W=Image.new('RGB',(G.width*3,G.height)); W.paste(S,(0,0)); W.paste(G,(G.width,0)); W.paste(heat,(2*G.width,0))
    W.save(f'{a.out}/{name}_side.png')
    rows.append((name,pct,bb,'PASS' if pct<=a.max_pct else 'REVIEW', bands))
with open(a.out+'/report.md','w') as f:
    f.write('| shot | diff % | bbox | status | heavy bands (y:px) |\n|---|---|---|---|---|\n')
    for r in rows:
        f.write(f'| {r[0]} | {r[1] if r[1] is None else round(r[1],2)} | {r[2]} | {r[3]} | {", ".join(r[4]) if len(r)>4 else ""} |\n')
print(open(a.out+'/report.md').read())
