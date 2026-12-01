#!/usr/bin/env python3
"""Gate (a): every non-plural English ARB value, with '' unescaped, equals the source en-US.ts value. usage: roundtrip.py en.json"""
import json,sys,os,re
here=os.path.dirname(os.path.abspath(__file__)); root=os.path.dirname(here)
src=json.load(open(sys.argv[1])); km=json.load(open(f'{here}/key-map.json')); arb=json.load(open(f'{root}/lib/l10n/app_en.arb'))
ren=json.load(open(f'{here}/placeholder-renames.json')) if os.path.exists(f'{here}/placeholder-renames.json') else {}
ov=json.load(open(f'{here}/extras.json')).get('overrides',{}) if os.path.exists(f'{here}/extras.json') else {}  # intentionally rewritten (two-count templates)
bad=0;n=0
for k,ck in km.items():
    if k not in src or k in ov or ', plural,' in arb[ck]: continue
    exp=re.sub(r'\{(\w+)\}',lambda m:'{'+ren.get(m.group(1),m.group(1))+'}',src[k]); n+=1
    if arb[ck].replace("''","'")!=exp: bad+=1; print('MISMATCH',k)
print(f'roundtrip checked={n} mismatches={bad}'); sys.exit(1 if bad else 0)
