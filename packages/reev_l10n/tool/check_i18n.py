#!/usr/bin/env python3
"""CI gate for the REEV i18n pipeline.  usage: check_i18n.py [--strict] [--en-source en.json]
Fails (exit 1) when:
  - a key in a requiredNamespaces namespace has no Arabic             (always)
  - a key listed in ratchet.json lost its Arabic                       (always)
  - an Arabic value's placeholders differ from English                 (always)
  - an Arabic plural lacks any of the 6 CLDR categories                (always)
  - an English plural lacks one/other                                  (always)
  - ICU braces unbalanced / unescaped apostrophe problems              (always)
  - a key appears twice in one object of app_en.arb or app_ar.arb,
    including @-metadata keys (json.load keeps the last one silently)  (always)
  - --strict: ANY non-deferred key (wave1 + product) is untranslated.
phase2 keys (key-status.json: ssh/wsl/docker/remote/desktop/dev tools) are never required, --all-phases includes them.
pending-review keys (key-status.json) are required and not written yet: they are skipped for the
required-namespace error, still count as untranslated (--strict fails), and every run WARNs each one."""
import json,re,sys,os
here=os.path.dirname(os.path.abspath(__file__)); root=os.path.dirname(here)
L=lambda p:json.load(open(p))
def dup_keys(path):
    # json.load keeps the last of two equal keys without a word, so a stray copy
    # changes nothing until a toolchain picks the first one. Walk every object.
    found=[]
    def hook(pairs):
        seen={}
        for k,v in pairs: seen.setdefault(k,[]).append(v)
        for k,vs in seen.items():
            if len(vs)>1: found.append((k,vs))
        return dict(pairs)
    json.load(open(path),object_pairs_hook=hook)
    return found
en=L(f'{root}/lib/l10n/app_en.arb'); ar=L(f'{root}/lib/l10n/app_ar.arb')
pol=L(f'{here}/ci-policy.json'); ratchet=set(L(f'{here}/ratchet.json')); status=L(f'{here}/key-status.json')
strict='--strict' in sys.argv
all_phases='--all-phases' in sys.argv
ISO='\u2068\u2069'
def phs(v):
    v=v.replace("''","")  # escaped apostrophes
    v=re.sub(r"'[^']*'","",v)
    return set(re.findall(r'(?<!zero)(?<!one)(?<!two)(?<!few)(?<!many)(?<!other)(?<!=0)(?<!=1)(?<!=2)\{(\w+)\}',v))|set(re.findall(r'\{(\w+),\s*plural',v))
def balanced(v):
    d=0
    for c in re.sub(r"''","",v):
        d+= c=='{'; d-= c=='}'
        if d<0: return False
    return d==0
errs=[]; keys=[k for k in en if not k.startswith('@')]
for name in ('app_en.arb','app_ar.arb'):
    for k,vs in dup_keys(f'{root}/lib/l10n/{name}'):
        errs.append(f'{name}: duplicate key {k} appears {len(vs)} times, values: '+' | '.join(json.dumps(v,ensure_ascii=False) for v in vs))
def nsof(k):
    # The namespace comes from the @-metadata description. 61 keys carry no
    # @-metadata at all; for those, fall back to the key's own name so a key
    # that sits in a required namespace is still held to Arabic. Treating a
    # missing description as "no namespace" would let exactly those keys pass,
    # which is the blind spot this check exists to close.
    d=(en.get('@'+k) or {}).get('description','') or ''
    d=d.split('|')[0].replace('Source key: ','').strip()
    if d: return d.split('.')[0]
    low=k.lower()
    for ns in pol['requiredNamespaces']:
        if low.startswith(ns.lower()): return ns
    return ''
untranslated=[]; pending=[]
pending_review={k for k,v in status.items() if v=='pending-review'}
for k in keys:
    ev=en[k]
    if not balanced(ev): errs.append(f'{k}: en braces unbalanced')
    if ', plural,' in ev and not ('other{' in ev and ('one{' in ev or '=0{' in ev)): errs.append(f'{k}: en plural missing one/other (or =0/other)')
    if k not in ar:
        if (all_phases or status.get(k)!='phase2'): untranslated.append(k)
        if k in pending_review: pending.append(k)
        elif nsof(k) in pol['requiredNamespaces']: errs.append(f'{k}: missing Arabic in required namespace {nsof(k)}')
        if k in ratchet: errs.append(f'{k}: Arabic translation was removed (ratchet)')
        continue
    av=ar[k]
    if not balanced(av): errs.append(f'{k}: ar braces unbalanced')
    if phs(ev)!=phs(av): errs.append(f'{k}: placeholder mismatch en={sorted(phs(ev))} ar={sorted(phs(av))}')
    if ', plural,' in ev:
        for c in ('zero','one','two','few','many','other'):
            if not re.search(r'\b'+c+r'\{',av) and not (c=='zero' and '=0{' in av): errs.append(f'{k}: ar plural missing category {c}')
    if re.search(r'[\u4e00-\u9fff]',av): errs.append(f'{k}: CJK text in ar')
    if '=0{' in av and re.search(r'\bzero\{',av): errs.append(f'{k}: ar plural has both =0 and zero (keep one)')
    if re.search('[\u2190-\u21ff\u2700-\u27bf\u2600-\u26ff]',av): errs.append(f'{k}: ar uses an arrow/symbol glyph that Arabic fonts may lack (tofu risk); use words')
for k in ar:
    if not k.startswith('@') and k not in en: errs.append(f'{k}: ar key not in en template')
if strict and untranslated: errs.append(f'--strict: {len(untranslated)} untranslated non-deferred keys (first 5: {untranslated[:5]})')
# pending-review keys are required and not written yet. They used to WARN, and that
# is how an Arabic user came to see English on the models page while this gate said
# fine: a WARN nobody reads is not a check. They fail now, and the list is printed
# grouped by namespace so it is on screen in the job summary rather than in a count.
# The list can only shrink by translating the key - adding a marker does not silence
# it, and a marker left on a key that is translated or gone is itself a failure - so
# it cannot become a place where new misses get parked.
baseline_path=f'{here}/pending-review-baseline.json'
baseline=set(json.load(open(baseline_path))) if os.path.exists(baseline_path) else set()
pending_by_ns={}
for k in pending: pending_by_ns.setdefault(nsof(k) or '(no namespace)',[]).append(k)
for ns,ks in sorted(pending_by_ns.items()):
    for k in sorted(ks):
        if k not in baseline: errs.append(f'pending-review key has no Arabic and is not in the baseline: {k} (namespace {ns})')
# The baseline is debt, not a hiding place: it may only shrink. A key that has been
# translated or removed must leave it, so the entry cannot outlive the reason for it.
for k in sorted(baseline):
    if k not in en: errs.append(f'baseline key {k}: not in app_en.arb any more, remove it from pending-review-baseline.json')
    elif k in ar: errs.append(f'baseline key {k}: has Arabic now, remove it from pending-review-baseline.json')
for k in sorted(pending_review):
    if k not in en: errs.append(f'pending-review marker on {k}: not in app_en.arb, remove the marker')
    elif k in ar: errs.append(f'pending-review marker on {k}: already has Arabic, remove the marker')
deferred=len([1 for v in status.values() if v=='phase2'])
print(f'keys={len(keys)} translated={len([k for k in keys if k in ar])} untranslated_non_deferred={len(untranslated)} deferred={deferred} pending_review={len(pending)} errors={len(errs)}')
for e in errs[:50]: print('FAIL',e)
if len(errs)>50: print(f'FAIL ... {len(errs)-50} more (the summary below is complete)')
summary=[]
if baseline or pending_by_ns:
    summary.append(f'### i18n: {len(pending)} key(s) marked pending-review still have no Arabic, {len(baseline)} of them on the tracked baseline')
    for ns,ks in sorted(pending_by_ns.items()):
        summary.append(f'- **{ns}** ({len(ks)}): '+', '.join(sorted(ks)))
    if not baseline: summary.append('- baseline is empty: pending-review keys now fail the run outright')
    else: summary.append(f'- the baseline only shrinks: translate a key and remove it here in the same change ({len(baseline)} left)')
print(f'pending_review_baseline={len(baseline)}')
for line in summary: print(line)
gh=os.environ.get('GITHUB_STEP_SUMMARY')
if gh and summary:
    with open(gh,'a') as fh: fh.write('\n'.join(summary)+'\n')
sys.exit(1 if errs else 0)
