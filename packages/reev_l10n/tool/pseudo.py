#!/usr/bin/env python3
"""Pseudo-locales for layout/RTL testing. ICU aware: placeholders, plural/select structure and '' escapes are kept.
  en_XA : accented Latin, ~+35% length, wrapped in [ ]   (finds clipping / fixed-height rows / hard-coded strings)
  ar_XB : Latin letters mapped to Arabic letters, RTL, all 6 plural categories, String placeholders isolated (finds mirroring + bidi bugs)
Output: dev/pseudo_pkg/lib/l10n/app_en.arb (template), app_en_XA.arb, app_ar_XB.arb ; generate with: flutter gen-l10n --arb-dir ... (see l10n-pseudo.yaml)."""
import json,os,re,sys
here=os.path.dirname(os.path.abspath(__file__)); root=os.path.dirname(here)
en=json.load(open(f'{root}/lib/l10n/app_en.arb')); out=f'{root}/dev/pseudo_pkg/lib/l10n'; os.makedirs(out,exist_ok=True)
ACC=dict(zip('aeiouyAEIOUYcdnsCDNSlLtT','àéîõüýÀÉÎÕÜÝçđñšÇĐÑŠłŁŧŦ'))
AR=dict(zip('abcdefghijklmnopqrstuvwxyz','ابتثجحخدذرزسشصضطظعغفقكلمنهوي'))
ISO=('\u2068','\u2069')
def accent(t):
    if not t.strip(): return t
    o=''.join(ACC.get(c,c) for c in t)
    extra=max(1,int(len(re.sub(r'\W','',t))*0.35))
    return o+('·'*extra if extra<4 else '·'*4+'~'*(extra-4))
def arab(t): return ''.join(AR.get(c.lower(),c) for c in t)
def parse(v,f,wrap_ph=None,types=None,ar_plural=False):
    """walk ICU string, apply f to literal text"""
    i=0;res='';lit=''
    def flush():
        nonlocal lit,res
        if lit: res+=f(lit); lit=''
    while i<len(v):
        c=v[i]
        if v.startswith("''",i): flush(); res+="''"; i+=2; continue
        if c=='{':
            # find matching brace
            d=0;j=i
            while j<len(v):
                d+= v[j]=='{'; d-= v[j]=='}'
                j+=1
                if d==0: break
            inner=v[i+1:j-1]; flush()
            m=re.match(r'^(\w+),\s*(plural|select),\s*(.*)$',inner,re.S)
            if m:
                name,kind,body=m.groups(); branches=[];k=0
                while k<len(body):
                    mm=re.match(r'\s*(=?\w+)\{',body[k:])
                    if not mm: break
                    st=k+mm.end(); d=1;e=st
                    while d: d+= body[e]=='{'; d-= body[e]=='}'; e+=1
                    branches.append((mm.group(1),parse(body[st:e-1],f,wrap_ph,types))); k=e
                if ar_plural and kind=='plural':
                    other=dict(branches).get('other',branches[-1][1])
                    one=dict(branches).get('one',other)
                    branches=[(c,one if c=='one' else other) for c in ('zero','one','two','few','many','other')]
                res+='{%s, %s, %s}'%(name,kind,' '.join('%s{%s}'%b for b in branches))
            else:
                name=inner.strip()
                res+= (ISO[0]+'{'+name+'}'+ISO[1]) if (wrap_ph and types and types.get(name,{}).get('type')=='String') else '{'+name+'}'
            i=j; continue
        lit+=c; i+=1
    flush(); return res
def build(code,f,**kw):
    d={'@@locale':code}
    for k,v in en.items():
        if k.startswith('@@'): continue
        if k.startswith('@'): d[k]=v; continue
        # Not every message key carries an '@key' metadata block; a key
        # without one simply has no placeholder types to declare. Assuming
        # the block exists is KeyError '@runtimeHubStoppedBody' on the first
        # of the 94 keys in app_en.arb that have none.
        d[k]=parse(v,f,types=(en.get('@'+k) or {}).get('placeholders'),**kw)
    return d
# Build all four files before writing any of them. A generator that cannot
# finish must write nothing: writing as it went meant a KeyError still
# rewrote app_en.arb (4,923 lines) and left the other three arbs untouched,
# so the package and its generator disagreed with no record of why.
XA=build('en_XA',accent)
for k in XA:
    if not k.startswith('@'): XA[k]='['+XA[k]+']' if ', plural,' not in XA[k] else XA[k]
AR_XB=build('ar_XB',arab,wrap_ph=True,ar_plural=True)
# gen-l10n needs a base 'ar' file as fallback for ar_XB: same pseudo content
AR=dict(AR_XB); AR['@@locale']='ar'
for name,data in (('app_en',en),('app_en_XA',XA),('app_ar_XB',AR_XB),('app_ar',AR)):
    json.dump(data,open(f'{out}/{name}.arb','w'),ensure_ascii=False,indent=1)
print('pseudo ARBs written to',out)
