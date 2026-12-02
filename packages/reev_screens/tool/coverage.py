#!/usr/bin/env python3
"""i18n coverage + parity check for Flutter packages.

Checks, per package (a dir with lib/l10n/app_en.arb):
  1. every en key exists in ar, and ar has no keys en lacks
  2. every key used in lib/**.dart exists in the catalog (missing), and reports
     keys no source references (unused, warning only)
  3. en/ar placeholder sets match for every message
  4. ICU plural parity: en plural must use one/other; ar plural must define all
     six CLDR categories (zero, one, two, few, many, other); placeholder names
     inside the branches must match en
  5. Arabic text policy: Western digits only, no Arabic-Indic digits; String
     placeholders in Arabic should be bidi-isolated (warning)

Usage:
  python3 tool/coverage.py            # the package that owns this script
  python3 tool/coverage.py DIR...     # explicit package dirs
  python3 tool/coverage.py --strict   # unused keys are errors too
Exit code 1 when errors are found.
"""
import json, os, re, sys

ICU_PLURAL = re.compile(r"\{(\w+),\s*plural,")
CAT = re.compile(r"(zero|one|two|few|many|other)\s*\{")
PH = re.compile(r"\{(\w+)\}")
EASTERN = re.compile("[\u0660-\u0669\u06f0-\u06f9]")
L10N_CALL = re.compile(r"([A-Z][A-Za-z0-9]*L10n)\.of\(context\)\.([A-Za-z_]\w*)")
ALIAS = re.compile(r"\b(?:final|var)\s+([a-z]\w*)\s*=\s*[A-Z][A-Za-z0-9]*L10n\.of\(context\)")
USE = re.compile(r"\b([a-z]\w*)\.([A-Za-z_]\w*)\b")
IGNORE = {"const", "return", "await", "this", "widget", "super", "final", "var", "new"}


def load(d):
    en = json.load(open(os.path.join(d, "lib/l10n/app_en.arb")))
    ar = json.load(open(os.path.join(d, "lib/l10n/app_ar.arb")))
    keys = lambda a: [k for k in a if not k.startswith("@")]
    return en, ar, keys(en), keys(ar)


def sources(d):
    for root, dirs, files in os.walk(os.path.join(d, "lib")):
        dirs[:] = [x for x in dirs if x not in ("gen", "l10n")]
        for f in files:
            if f.endswith(".dart"):
                yield os.path.join(root, f)


def used_keys(d, all_keys):
    used = {}
    for p in sources(d):
        text = open(p, encoding="utf-8").read()
        names = set()
        for m in L10N_CALL.finditer(text):
            names.add(m.group(2))
        aliases = set(ALIAS.findall(text)) | {"l", "loc", "l10n", "t", "s"}
        for m in USE.finditer(text):
            if m.group(1) in aliases:
                names.add(m.group(2))
        for n in names:
            used.setdefault(n, os.path.relpath(p, d))
    return used


def placeholders(msg):
    # a plural branch like one{x} is text, not a placeholder
    msg = re.sub(r"\b(?:zero|one|two|few|many|other)\s*\{(\w+)\}", "", msg)
    return set(PH.findall(msg))


def plural_cats(msg):
    out = set()
    for m in ICU_PLURAL.finditer(msg):
        start = m.end()
        depth, i = 1, start
        while i < len(msg) and depth:
            if msg[i] == "{":
                depth += 1
            elif msg[i] == "}":
                depth -= 1
            i += 1
        out |= set(CAT.findall(msg[start:i]))
    if "=0{" in msg.replace(" ", ""):
        out.add("zero")
    return out


def check(d, strict=False):
    errors, warns = [], []
    if not os.path.exists(os.path.join(d, "lib/l10n/app_en.arb")):
        return None
    en, ar, ek, ak = load(d)
    es, as_ = set(ek), set(ak)
    for k in sorted(es - as_):
        errors.append(f"missing in ar: {k}")
    for k in sorted(as_ - es):
        errors.append(f"key only in ar: {k}")
    for k in sorted(es & as_):
        pe, pa = placeholders(en[k]), placeholders(ar[k])
        if pe != pa:
            errors.append(f"placeholder mismatch {k}: en={sorted(pe)} ar={sorted(pa)}")
        ce, ca = plural_cats(en[k]), plural_cats(ar[k])
        if ce:
            if not ce <= {"one", "other"}:
                warns.append(f"en plural categories {sorted(ce)} for {k}")
            want = {"zero", "one", "two", "few", "many", "other"}
            if not want <= ca:
                errors.append(f"ar plural missing {sorted(want - ca)} for {k}")
        elif ca:
            warns.append(f"ar uses plural where en has none (intentional upgrade): {k}")
        if EASTERN.search(ar[k]):
            errors.append(f"Arabic-Indic digits in ar {k}")
        if EASTERN.search(en[k]):
            warns.append(f"Arabic-Indic digits in en {k}")
        for ph in sorted(pe):
            is_str = en.get("@" + k, {}).get("placeholders", {}).get(ph, {}).get("type", "String") == "String"
            if is_str and f"\u2068{{{ph}}}\u2069" not in ar[k] and ce == set():
                warns.append(f"String placeholder not bidi-isolated in ar: {k} ({ph})")
    used = used_keys(d, es)
    prefixes = {m.group(0) for m in (re.match(r"[a-z]+[A-Z][a-z]+", k) for k in es) if m}
    for k in sorted(set(used) - es):
        if k not in IGNORE and re.match(r"[a-z]+[A-Z][a-z]+", k) and re.match(r"[a-z]+[A-Z][a-z]+", k).group(0) in prefixes:
            errors.append(f"used but not in catalog: {k} ({used[k]})")
    unused = sorted(es - set(used)) if (set(used) & es) else []  # catalog package has no UI code: skip
    if unused:
        msg = f"{len(unused)} keys never referenced in lib/: {', '.join(unused[:8])}" + (" ..." if len(unused) > 8 else "")
        (errors if strict else warns).append(msg)
    return {"dir": os.path.basename(os.path.abspath(d)), "keys": len(es), "errors": errors, "warns": warns}


def main(argv):
    strict = "--strict" in argv
    dirs = [a for a in argv if not a.startswith("-")]
    if not dirs:
        dirs = [os.path.dirname(os.path.dirname(os.path.abspath(__file__)))]
    total_err = 0
    for d in dirs:
        r = check(d, strict)
        if r is None:
            print(f"{d}: no lib/l10n/app_en.arb, skipped")
            continue
        print(f"== {r['dir']}: {r['keys']} keys, {len(r['errors'])} errors, {len(r['warns'])} warnings")
        for e in r["errors"]:
            print("  ERROR", e)
        for w in r["warns"][:20]:
            print("  warn ", w)
        total_err += len(r["errors"])
    print("coverage: OK" if total_err == 0 else f"coverage: {total_err} errors")
    return 1 if total_err else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
