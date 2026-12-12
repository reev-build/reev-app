#!/usr/bin/env python3
"""CI gate for the REEV i18n pipeline.  usage: check_i18n.py [--strict] [--en-source en.json]
Fails (exit 1) when:
  - a key in a requiredNamespaces namespace has no Arabic             (always)
  - a key present in app_ar.arb with an empty value while English has text (always:
    a blank string is not a translation, and it is invisible to every count
    that asks whether the key is there)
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
def selectors(v):
    # Every branch an ICU plural declares: the six CLDR categories plus exact
    # value branches (=0, =1, =2...). =0 is the same branch as zero, so it is
    # normalized rather than counted twice. "Arabic uses valid CLDR categories"
    # and "Arabic carries the branches English declares" are different claims;
    # this one is the second, and an =1 branch that exists only in English falls
    # through to whichever form Arabic happens to have.
    out=set(re.findall(r'\b(zero|one|two|few|many|other)\s*\{',v))
    for n in re.findall(r'=(\d+)\s*\{',v):
        out.add('zero' if n=='0' else '='+n)
    return out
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
untranslated=[]; pending=[]; plural_seen=0; exact_seen=0
pending_review={k for k,v in status.items() if v=='pending-review'}
# The tracked baseline of keys that are required and not yet written. Loaded before the key loop because
# the loop needs it: a key on it is recorded debt, not a ratchet failure (see below).
baseline_path=f'{here}/pending-review-baseline.json'
baseline=set(json.load(open(baseline_path))) if os.path.exists(baseline_path) else set()
for k in keys:
    ev=en[k]
    if not balanced(ev): errs.append(f'{k}: en braces unbalanced')
    if ', plural,' in ev and not ('other{' in ev and ('one{' in ev or '=0{' in ev)): errs.append(f'{k}: en plural missing one/other (or =0/other)')
    if k not in ar:
        if (all_phases or status.get(k)!='phase2'): untranslated.append(k)
        if k in pending_review: pending.append(k)
        elif nsof(k) in pol['requiredNamespaces']: errs.append(f'{k}: missing Arabic in required namespace {nsof(k)}')
        # The ratchet says a translation that existed must not vanish. A key that is marked
        # pending-review and sits on the tracked baseline is recorded debt - the run prints it by name -
        # so it is not also a ratchet failure. Without this, the only way to record a key whose Arabic
        # was blanked is to leave the blank value in the file, which is the hole this change closes.
        if k in ratchet and k not in baseline: errs.append(f'{k}: Arabic translation was removed (ratchet)')
        continue
    av=ar[k]
    # A key present in app_ar.arb with an empty value counted as translated, because every check here
    # asked whether the key was there rather than what it said. That is how a string ships blank in
    # Arabic under a green gate: `"key": ""` is present, so the required-namespace check, the
    # untranslated count and the pending-review baseline all saw it as done. An empty value for a key
    # that has English text is a missing translation, and the only way to record a missing translation
    # is to remove the entry and mark the key pending-review.
    if str(ev).strip() and not str(av).strip():
        errs.append(f'{k}: empty Arabic for a key that has English - remove the entry and mark it pending-review')
    if not balanced(av): errs.append(f'{k}: ar braces unbalanced')
    if phs(ev)!=phs(av): errs.append(f'{k}: placeholder mismatch en={sorted(phs(ev))} ar={sorted(phs(av))}')
    if ', plural,' in ev:
        plural_seen+=1
        if re.search(r'=\d+\s*\{',ev): exact_seen+=1
        _miss=selectors(ev)-selectors(av)
        if _miss:
            errs.append(f'{k}: ar plural is missing branch(es) {sorted(_miss)} that en declares (en {sorted(selectors(ev))}, ar {sorted(selectors(av))})')
        for c in ('zero','one','two','few','many','other'):
            if not re.search(r'\b'+c+r'\{',av) and not (c=='zero' and '=0{' in av): errs.append(f'{k}: ar plural missing category {c}')
    if re.search(r'[\u4e00-\u9fff]',av): errs.append(f'{k}: CJK text in ar')
    if '=0{' in av and re.search(r'\bzero\{',av): errs.append(f'{k}: ar plural has both =0 and zero (keep one)')
    if re.search('[\u2190-\u21ff\u2700-\u27bf\u2600-\u26ff]',av): errs.append(f'{k}: ar uses an arrow/symbol glyph that Arabic fonts may lack (tofu risk); use words')
for k in ar:
    if not k.startswith('@') and k not in en: errs.append(f'{k}: ar key not in en template')
# ---- declared placeholders must be exactly the message's own arguments -------
# This gate compared the English text with the Arabic text and never read the
# "placeholders" metadata at all, so a key whose message uses {count} but
# declares {"number"} passed: errors=0. gen-l10n types the generated parameter
# from the declaration, not from the message, so the two disagreeing is how a
# signature ends up taking the wrong thing. Both directions are errors - an
# argument with no declaration is a placeholder the signature drops, and a
# declaration the message never uses is a parameter every caller must pass for
# nothing - so the two name sets have to be equal, not merely overlapping.
def argnames(v):
    # An ICU argument is `{name}` or `{name, type...}`. The branch keywords
    # (one{...}, other{...}, =0{...}) are not followed by a comma or a closing
    # brace, so they never match; quoted runs are literal text under
    # use-escaping and are stripped the way phs() strips them.
    v=v.replace("''","")
    v=re.sub(r"'[^']*'","",v)
    return set(re.findall(r'\{(\w+)\s*[,}]',v))
for k in keys:
    decl=set((en.get('@'+k) or {}).get('placeholders') or {})
    used=argnames(en[k])
    if decl!=used:
        why=[]
        if used-decl: why.append(f'used but not declared: {sorted(used-decl)}')
        if decl-used: why.append(f'declared but not used: {sorted(decl-used)}')
        errs.append(f'{k}: placeholders declared {sorted(decl)} vs used {sorted(used)} ('+'; '.join(why)+')')
if strict and untranslated: errs.append(f'--strict: {len(untranslated)} untranslated non-deferred keys (first 5: {untranslated[:5]})')
# pending-review keys are required and not written yet. They used to WARN, and that
# is how an Arabic user came to see English on the models page while this gate said
# fine: a WARN nobody reads is not a check. They fail now, and the list is printed
# grouped by namespace so it is on screen in the job summary rather than in a count.
# The list can only shrink by translating the key - adding a marker does not silence
# it, and a marker left on a key that is translated or gone is itself a failure - so
# it cannot become a place where new misses get parked.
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
# ---- every arb pair in the tree, not just this one ---------------------------
# This gate used to open exactly two files. Four other catalogs live in the tree
# (reev_screens' own arb pair, plus the in-Dart maps covered by their packages'
# lockstep tests), and a fifth could have appeared without a word. This phase
# discovers every lib/l10n/app_en.arb + app_ar.arb pair, runs the checks that do
# not depend on this package's namespace policy, and fails on a pair that is not
# listed in arb-pairs.json, so a new catalog has to be acknowledged.
repo=os.path.dirname(os.path.dirname(root))
pairs_file=f'{here}/arb-pairs.json'
known_pairs=set(L(pairs_file)) if os.path.exists(pairs_file) else set()
debt_file=f'{here}/arb-pair-baseline.json'
debt=set(L(debt_file)) if os.path.exists(debt_file) else set()
AR_PLURAL={'zero','one','two','few','many','other'}
found_pairs=[]
for dirpath,dirs,files in os.walk(repo):
    dirs[:]=[d for d in dirs if d not in ('.git','build','.dart_tool','node_modules')]
    rel=dirpath.replace('\\','/')
    if '/dev/' in rel or rel.endswith('/dev'):
        continue  # fixtures, not shipped catalogs
    if 'app_en.arb' in files and 'app_ar.arb' in files and rel.endswith('/lib/l10n'):
        found_pairs.append(os.path.relpath(dirpath,repo))
found_pairs.sort()
for pair in found_pairs:
    if pair not in known_pairs:
        errs.append(f'arb pair {pair}: not listed in tool/arb-pairs.json - add it so the new catalog is checked on purpose')
    if pair==os.path.relpath(f'{root}/lib/l10n',repo):
        continue  # this package's own pair: the checks above already own it, with its policy
    pen=os.path.join(repo,pair,'app_en.arb'); par=os.path.join(repo,pair,'app_ar.arb')
    for f in ('app_en.arb','app_ar.arb'):
        for k,vs in dup_keys(os.path.join(repo,pair,f)):
            errs.append(f'{pair}/{f}: duplicate key {k} appears {len(vs)} times')
    pen=L(pen); par=L(par)
    pkeys=[k for k in pen if not k.startswith('@')]; akeys=[k for k in par if not k.startswith('@')]
    for k in pkeys:
        if k not in par:
            errs.append(f'{pair}: no Arabic for {k}')
        else:
            if phs(pen[k])!=phs(par[k]):
                errs.append(f'{pair}: {k}: placeholders differ, en {sorted(phs(pen[k]))} ar {sorted(phs(par[k]))}')
            if not balanced(par[k]): errs.append(f'{pair}: {k}: unbalanced ICU braces in Arabic')
            if not str(par[k]).strip(): errs.append(f'{pair}: {k}: empty Arabic')
            if '{' in pen[k] and ', plural' in pen[k]:
                if not AR_PLURAL <= selectors(par[k]):
                    errs.append(f'{pair}: {k}: Arabic plural is missing CLDR categories')
                _miss=selectors(pen[k])-selectors(par[k])
                if _miss:
                    errs.append(f'{pair}: {k}: Arabic plural is missing branch(es) {sorted(_miss)} that English declares')
    for k in akeys:
        if k not in pen: errs.append(f'{pair}: Arabic-only key {k} has no English')
# The debt list may only shrink: a pair that passes now must leave it.
for pair in sorted(debt):
    if pair not in found_pairs:
        errs.append(f'arb-pair-baseline: {pair} is not an arb pair any more, remove it')
if debt:
    still=[e for e in errs if e.split(':')[0] in debt or any(e.startswith(p+':') or e.startswith(p+'/') for p in debt)]
    if still: print(f'arb_pairs_known={len(known_pairs)} found={len(found_pairs)} pairs_on_baseline={len(debt)}')
# A plural check that found no plural message would pass on an empty set - the
# defect this whole gate exists to catch. If the template ever carries none,
# that is a change of ground, not a green run.
if plural_seen==0:
    errs.append('no ICU plural message found in the English template: the plural branch check is evaluating nothing')
print(f'plural_branches: messages={plural_seen} with_exact_value={exact_seen}')
print(f'arb_pairs: found={len(found_pairs)} known={len(known_pairs)}')
# Two pairs sharing a key with different Arabic is a decision, not a bug the
# gate can settle - print it so it is visible instead of silent.
loaded={pair:L(os.path.join(repo,pair,'app_ar.arb')) for pair in found_pairs}
for i,a in enumerate(found_pairs):
    for b in found_pairs[i+1:]:
        ka={k for k in loaded[a] if not k.startswith('@')}
        kb={k for k in loaded[b] if not k.startswith('@')}
        shared=ka&kb
        if not shared: continue
        diff=[k for k in shared if loaded[a][k]!=loaded[b][k]]
        print(f'arb_pair_value_drift: {a} vs {b}: {len(shared)} shared keys, {len(diff)} disagree')
deferred=len([1 for v in status.values() if v=='phase2'])
print(f'keys={len(keys)} translated={len([k for k in keys if k in ar and str(ar[k]).strip()])} untranslated_non_deferred={len(untranslated)} deferred={deferred} pending_review={len(pending)} errors={len(errs)}')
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
