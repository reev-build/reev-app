#!/usr/bin/env python3
"""en-US.ts dump (JSON) -> app_en.arb, key-map.json, plural-families.json, deferred.json, todo-translate.csv
usage: extract.py en.json outdir"""
import json,re,sys,os,csv,collections
src=json.load(open(sys.argv[1])); out=sys.argv[2]; os.makedirs(out,exist_ok=True)
DEFERRED_NS={'desktopMenu','titleBar','docker','wsl','ssh','remote','developerTools','tokenDebug','debugInfo'}
DEFERRED_PREFIX=()  # settings.shortcuts.* promoted to required (Arabic added)
PRODUCT_NS={'feedback','offPeak','manualClaimPlan','codingPlan','marketingTouch','purchase','rewards'}
INT_NAMES={'count','total','tokens','size','percent','amount','seconds','minutes','days','limit','duration'}
PH=re.compile(r'\{([A-Za-z_]\w*)\}')
TRANSLIT={'高':'High','中':'Medium','低':'Low'}
def camel(k):
    k=''.join(TRANSLIT.get(c,c) for c in k)
    parts=[p for p in re.split(r'[.\-_]',k) if p]
    return parts[0][0].lower()+parts[0][1:]+''.join(p[0].upper()+p[1:] for p in parts[1:])
# ---- plural families
RENAME={'default':'defaultValue','when':'whenValue'}  # Dart reserved words cannot be parameter names
PHMAP=[]
def fixph(v):
    return PH.sub(lambda m:'{'+RENAME.get(m.group(1),m.group(1))+'}',v)
DROPPED_ZH=[k for k,v in src.items() if re.search(r'[\u4e00-\u9fff]',v)]
_ex=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),'extras.json')))
for _k,_v in _ex['simple'].items(): src[_k]=_v['en']
for _b,_v in _ex['plural'].items(): src[_b+'.one']=_v['one']; src[_b+'.other']=_v['other']
for _b,_v in _ex.get('plural_inplace',{}).items():
    src.pop(_b,None); src[_b+'.one']=_v['one']; src[_b+'.other']=_v['other']
for _k,_v in _ex.get('overrides',{}).items():
    assert _k in src,_k; src[_k]=_v['en']
src={k:fixph(v) for k,v in src.items() if k not in DROPPED_ZH}
json.dump(RENAME,open(f'{out}/placeholder-renames.json','w'))
entries=dict(src); families={}; consumed=set()
# explore buckets: the number moves into the ICU forms (callers no longer assemble "count + label")
for _b in ('fetch','search','list','file'):
    _p='chat.toolCall.explore.bucket.'+_b
    if _p+'.one' in entries and _p+'.other' in entries:
        entries[_p+'.one']='{count} '+entries[_p+'.one']; entries[_p+'.other']='{count} '+entries[_p+'.other']
SPECIAL_ZERO={'settings.plugins.store.viewMore':'settings.plugins.store.viewMoreFew'}  # =0 / other
def vars_(v): return set(PH.findall(v))
def try_family(base,one_k,pl_k):
    if one_k in entries and pl_k in entries and one_k not in consumed and pl_k not in consumed:
        o,p=entries[one_k],entries[pl_k]
        if 'count' in vars_(p) and ((vars_(o)<= {'count'} and (vars_(p)-{'count'})==set()) or (base in _ex.get('plural_inplace',{}) and vars_(p)-{'count'}==vars_(o)-{'count'})):
            families[base]=(one_k,pl_k); consumed.update([one_k,pl_k]); return True
    return False
for k in list(entries):
    if k.endswith('.one'):
        b=k[:-4]
        for suf in ('.other','.many',''):
            if try_family(b,k,b+suf): break
    elif k.endswith('Plural') and k[:-6] in entries:
        try_family(k[:-6],k[:-6],k)
    elif k.endswith('One') and not k.endswith('.one'):
        b=k[:-3]
        for suf in ('','Many','Plural'):
            if try_family(b,k,b+suf): break
def esc(v): return v.replace("'","''")
for _b,_f in SPECIAL_ZERO.items():
    if _b in entries and _f in entries:
        families[_b]=(_f,_b); consumed.update([_f,_b])
def icu_plural(o,p):
    return '{count, plural, one{%s} other{%s}}'%(esc(o),esc(p))
arb={'@@locale':'en'}; keymap={}; seen={}; meta_ns={}
rows=[]; collisions=[]
def add(origkeys,key,val,plural=False):
    ck=camel(key)
    n=1; base_ck=ck
    while ck in seen:
        n+=1; ck=f'{base_ck}Alt{n}'; collisions.append((key,seen[base_ck],ck))
    seen[ck]=key
    arb[ck]=val
    names=sorted(vars_(val) if not plural else (vars_(val)|{'count'}))
    if plural: names=sorted(set(re.findall(r'\{(\w+)(?:,|\})',val)))
    m={'description':'Source key: '+key}
    if names:
        m['placeholders']={n:({'type':'int'} if (plural and n=='count') else {'type':'num'} if n in INT_NAMES else {'type':'String'}) for n in names}
    if re.search(r'`|<[\w-]+>',val): m['description']+=' | DO NOT TRANSLATE code tokens/literals'
    if key.startswith('chat.opening.'): m['description']+=' | transcreate (playful loading phrase)'
    arb['@'+ck]=m
    for o in origkeys: keymap[o]=ck
    ns=key.split('.')[0]
    status='phase2' if (ns in DEFERRED_NS or key.startswith(DEFERRED_PREFIX)) else 'wave1'
    group='platform-deferred' if status=='phase2' else ('product' if ns in PRODUCT_NS else 'core')
    meta_ns[ck]=(ns,status)
    rows.append((ck,ns,status,group,val))
for k,v in src.items():
    if k in consumed: continue
    add([k],k,esc(v))
for b,(o,p) in families.items():
    add([o,p],b,('{count, plural, =0{%s} other{%s}}'%(esc(entries[o]),esc(entries[p]))) if b in SPECIAL_ZERO else icu_plural(entries[o],entries[p]),plural=True)
json.dump(arb,open(f'{out}/app_en.arb','w'),ensure_ascii=False,indent=1)
json.dump(keymap,open(f'{out}/key-map.json','w'),indent=1)
json.dump({b:{'one':o,'plural':p} for b,(o,p) in families.items()},open(f'{out}/plural-families.json','w'),indent=1)
json.dump({ck:v[1] for ck,v in meta_ns.items() if v[1]=='phase2'},open(f'{out}/key-status.json','w'),indent=1)
with open(f'{out}/todo-translate.csv','w',newline='') as f:
    w=csv.writer(f); w.writerow(['key','namespace','phase','group','english','arabic_draft','arabic_reviewed']); w.writerows([r+('','') for r in rows])
print(len(src),'source keys ->',len([k for k in arb if not k.startswith('@')]),'ARB keys;',len(families),'plural families merged;',
      collections.Counter((r[2],r[3]) for r in rows))

json.dump(collisions,open(f'{out}/collisions.json','w'),indent=1); print('collisions:',collisions)
json.dump(DROPPED_ZH,open(f'{out}/dropped-zh.json','w'),indent=1); print('dropped zh-only keys:',DROPPED_ZH)
