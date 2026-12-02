#!/usr/bin/env python3
"""Merge ar_core translations into app_ar.arb (keyed by ARB key), emit ci-policy.json and ratchet."""
import json,sys,re,collections
sys.path.insert(0,'tools'); import ar_core
b='build'; en=json.load(open(f'{b}/app_en.arb')); km=json.load(open(f'{b}/key-map.json')); fams=json.load(open(f'{b}/plural-families.json'))
status=json.load(open(f'{b}/key-status.json'))
def esc(v): return v.replace("'","''")
import glob
WAVE={}
for f in sorted(glob.glob('tools/ar_wave/*.json')): WAVE.update(json.load(open(f)))
ar={'@@locale':'ar'}
for ck,v in WAVE.items():
    assert ck in en and not ck.startswith('@'),ck
    ar[ck]=v   # already ARB-escaped by the translator

for k,v in ar_core.AR.items():
    ck=km[k]; assert ck in en,k
    ar[ck]=esc(v)
for base,forms in ar_core.AR_PLURALS.items():
    ck=km[fams[base]['one']]
    ar[ck]='{count, plural, '+' '.join('%s{%s}'%(c,esc(forms[c])) for c in ['zero','one','two','few','many','other'])+'}'
for base,val in getattr(ar_core,'AR_SPECIAL',{}).items():
    ar[km[fams[base]['one']]]=val
ISO=('\u2068','\u2069')
TERMS=r'(?:Find|Grep|Write|Edit|ApplyPatch|Bash|Glob)'
for ck in list(ar):
    if ck.startswith('@') or ck=='@@locale': continue
    v=ar[ck]
    v=v.replace('Individual Plan','الخطة الفردية').replace('Team Plan','خطة الفريق')
    v=re.sub(r'(?<![\w\u2068])و(?='+TERMS+r'\b)','و ',v)   # no conjunction glued to a Latin name
    v=re.sub(r'(?<![\w\u2068])('+TERMS+r')\b(?!\u2069)',lambda m:ISO[0]+m.group(1)+ISO[1],v)
    ar[ck]=v
for ck in list(ar):
    if ck.startswith('@') or ck=='@@locale': continue
    for n,t in (en['@'+ck].get('placeholders') or {}).items():
        if t['type']=='String': ar[ck]=ar[ck].replace('{%s}'%n, ISO[0]+'{%s}'%n+ISO[1])
json.dump(ar,open(f'{b}/app_ar.arb','w'),ensure_ascii=False,indent=1)
# namespaces fully translated -> required by CI
ns_total=collections.Counter(); ns_done=collections.Counter()
for ck,key in [(c,en['@'+c]['description'].split('|')[0].replace('Source key: ','').strip()) for c in en if not c.startswith('@')]:
    ns=key.split('.')[0]; ns_total[ns]+=1; ns_done[ns]+= (ck in ar)
DEF_NS={km_k.split('.')[0] for km_k,c in km.items() if c in status}
full=sorted(n for n in ns_total if ns_total[n]==ns_done[n] and n not in DEF_NS)  # deferred (phase2) namespaces are never required by CI
json.dump({'requiredNamespaces':full,'deferredKeysFile':'key-status.json','notes':'Fully translated namespaces must stay complete. Add a namespace here when its Arabic lands. --strict fails on every untranslated non-deferred key.'},open(f'{b}/ci-policy.json','w'),indent=1)
json.dump(sorted(k for k in ar if not k.startswith('@')),open(f'{b}/ratchet.json','w'),indent=0)
print('ar keys',len(ar)-1,'required namespaces',full)

# fill arabic_draft / arabic_reviewed columns in the review list
import csv
rows=list(csv.reader(open(f'{b}/todo-translate.csv',newline='')))
hdr=rows[0]
for r in rows[1:]:
    if r[0] in ar: r[5]=ar[r[0]].replace('\u2068','').replace('\u2069','')
csv.writer(open(f'{b}/todo-translate.csv','w',newline='')).writerows(rows)
