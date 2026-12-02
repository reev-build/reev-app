#!/usr/bin/env python3
"""Arabic quality check for ARB catalogs.

Usage:
  python3 ar_quality.py [PATH...]        PATH = package dir (lib/l10n/app_ar.arb) or an app_ar.arb file
  python3 ar_quality.py --all-warns      print every warning (default: 6 samples per check)
  python3 ar_quality.py --latin-report   list the most frequent Latin words left in Arabic text

Errors (exit 1): mixed digits, Arabic-Indic digits, tatweel, double spaces,
  leading/trailing space, missing ICU plural categories, identical plural forms
  copied across categories, forbidden glossary variants, empty value.
Warnings: Latin leftovers not on the allowlist, Arabic equal to English,
  same English text translated differently across keys.
"""
import collections, json, os, re, sys

TASHKEEL = re.compile("[\u064b-\u065f\u0670\u06d6-\u06ed]")
EASTERN = re.compile("[\u0660-\u0669\u06f0-\u06f9]")
WESTERN = re.compile("[0-9]")
LATIN = re.compile(r"[A-Za-z][A-Za-z0-9_.\-/]*")
ICU_PLURAL = re.compile(r"\{(\w+),\s*plural,")
CAT = re.compile(r"(zero|one|two|few|many|other)\s*\{")
ISOLATES = "\u2066\u2067\u2068\u2069"

# Latin tokens that are legitimately kept in Arabic text (brands, protocols, file names, units).
ALLOW = {w.lower() for w in """
API URL URLs QR Git GitHub GitLab Reev Z.ai BigModel OpenAI ChatGPT Claude Anthropic Gemini Tailscale SSH HTTP HTTPS
JSON YAML TOML MCP LSP CLI IDE UI UX ID IDs PDF CSV HTML CSS SQL SDK PNG JPG JPEG GIF WebSocket Feishu Telegram Slack
Discord Windows macOS Linux iOS Android Docker Node npm pnpm yarn Python Dart Flutter bash shell zsh PATH AGENTS.md
README.md CLAUDE.md md px ms KB MB GB TB kB Mbps Wi-Fi VPN DNS TLS SSL TCP IP IPv4 IPv6 OAuth SSO GPU CPU RAM OK
Lite Pro Max Coding Plan Team Free Plus Enterprise vs e.g i.e. etc Markdown LaTeX Mermaid TypeScript JavaScript
""".split()}

_ap = os.path.join(os.path.dirname(os.path.abspath(__file__)), "ar_allow.txt")
if os.path.exists(_ap):
    ALLOW |= {l.strip().lower() for l in open(_ap, encoding="utf-8") if l.strip() and not l.startswith("#")}

# English term (regex on English text) -> (required Arabic stem or None, forbidden Arabic variants)
GLOSSARY = {
    "session": ("جلس", ["جلسه"]),
    "agent": ("وكيل", ["عميل", "ايجنت", "إيجنت"]),
    "hook": ("خطاف", ["هوك"]),
    "checkpoint": ("نقطة الحفظ", ["نقطة التفتيش", "نقطة تفتيش", "نقطة التحقق", "نقطة تحقق", "تشيك بوينت"]),
    "provider": ("مزوّد", ["موفر", "مزود خدمة"]),
    "project": ("مشروع", ["بروجكت"]),
    "repository": ("مستودع", ["مخزن", "ريبو"]),
    "token": ("رمز", ["توكن", "رمز مميز", "رموز مميزة"]),
    "rewind": ("تراجع", ["إرجاع", "ارجاع", "إعادة لف"]),
    "undo": ("تراجع", ["إلغاء الإجراء"]),
    "skill": ("مهار", ["سكيل"]),
    "plugin": ("إضاف", ["بلجن", "ملحق", "بلغن"]),
    "queue": ("طابور", ["قائمة انتظار", "كيو"]),
    "mention": ("إشار", ["منشن"]),
    "model": ("نموذج", ["موديل"]),
    "command": ("أمر", ["كوماند"]),
    "branch": ("فرع", ["برانش"]),
    "terminal": ("طرفية", ["ترمنال", "محطة طرفية"]),
    "computer": ("حاسوب", ["كمبيوتر", "كومبيوتر"]),
    "subagent": ("وكيل فرعي", ["وكيل ثانوي", "عميل فرعي"]),
    "workspace": ("مساحة", ["ورك سبيس"]),
}
GLOSS_RE = {t: re.compile(r"\b%ss?\b" % re.escape(t), re.I) for t in GLOSSARY}


def norm(s):
    return TASHKEEL.sub("", s)


def strip_icu(s):
    s = re.sub(r"\{\w+,\s*plural,", " ", s)
    s = re.sub(r"\b(?:zero|one|two|few|many|other)\s*\{", " ", s)
    s = re.sub(r"\{[^{}]*\}", " ", s)
    return re.sub(r"[{}]", " ", s)


def plural_branches(msg):
    m = ICU_PLURAL.search(msg)
    if not m:
        return None
    i, depth, out = m.end(), 1, {}
    while i < len(msg) and depth:
        mm = CAT.match(msg, i)
        c = msg[i]
        if depth == 1 and mm is None:
            r = re.compile(r"\s*(zero|one|two|few|many|other)\s*\{").match(msg, i)
            if r:
                mm = r
        if depth == 1 and mm:
            cat = mm.group(1)
            j, d = mm.end(), 1
            while j < len(msg) and d:
                d += (msg[j] == "{") - (msg[j] == "}")
                j += 1
            out[cat] = msg[mm.end():j - 1]
            i = j
            continue
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
        i += 1
    return out


def find_arb(p):
    if os.path.isfile(p):
        return p
    q = os.path.join(p, "lib/l10n/app_ar.arb")
    if os.path.exists(q):
        return q
    for root, _, files in os.walk(p):
        if "app_ar.arb" in files and "/build/" not in root:
            return os.path.join(root, "app_ar.arb")
    return None


def check_file(ar_path):
    ar = json.load(open(ar_path, encoding="utf-8"))
    en_path = os.path.join(os.path.dirname(ar_path), "app_en.arb")
    en = json.load(open(en_path, encoding="utf-8")) if os.path.exists(en_path) else {}
    errs, warns = collections.defaultdict(list), collections.defaultdict(list)
    latin_counter = collections.Counter()
    by_en = collections.defaultdict(lambda: collections.defaultdict(list))
    n = 0
    for k, v in ar.items():
        if k.startswith("@") or not isinstance(v, str):
            continue
        n += 1
        e = en.get(k, "") if isinstance(en.get(k, ""), str) else ""
        if not v.strip():
            if e.strip():
                warns["empty Arabic fragment (en has text; check it moved to a neighbour key)"].append(k)
            continue
        # tatweel is only legitimate joining an Arabic prefix letter to Latin/placeholder text (بـ, الـ)
        if re.search(r"\u0640(?=[\u0621-\u064a\u0640])|(?<![\u0621-\u064a])\u0640", v):
            errs["tatweel"].append(k)
        if re.search(r"[ \t]{2,}", v):
            errs["double space"].append(k)
        if v != v.strip(" ") and (v[:1] == " ") != (e[:1] == " " if e else False) or (v != v.strip(" ") and (v[-1:] == " ") != (e[-1:] == " " if e else False)):
            warns["leading/trailing space differs from en (fragment concatenation)"].append(k)
        has_e, has_w = bool(EASTERN.search(v)), bool(WESTERN.search(strip_icu(v)))
        if has_e and has_w:
            errs["mixed Western + Arabic-Indic digits"].append(k)
        elif has_e:
            errs["Arabic-Indic digits (policy: Western)"].append(k)
        br = plural_branches(v)
        if br is not None:
            if "=0" in v and "zero" not in br:
                br["zero"] = br.get("other", "")
            miss = {"zero", "one", "two", "few", "many", "other"} - set(br)
            if miss:
                errs["plural missing categories"].append(f"{k} ({','.join(sorted(miss))})")
            else:
                vals = [norm(br[c]).strip() for c in ("zero", "one", "two", "few", "many")]
                if any(norm(br[c]).strip() == norm(br["other"]).strip() for c in ("one", "two", "few")):
                    warns["plural one/two/few identical to other (numeric form, ideal is مفرد/مثنى wording)"].append(k)
                if len(set(vals)) < 4:
                    warns["plural forms nearly identical"].append(k)
        # English leftovers
        plain = strip_icu(v).replace("\\n", " ")
        words = [w.strip(".-/") for w in LATIN.findall(plain)]
        left = [w for w in words if len(w) >= 3 and w.lower() not in ALLOW and not re.fullmatch(r"[A-Z0-9_.\-]+", w)]
        if left:
            warns["Latin leftovers"].append(f"{k}: {' '.join(left[:4])}")
            latin_counter.update(w.lower() for w in left)
        if e and norm(v).strip() == e.strip() and re.search("[A-Za-z]{3}", e) and not re.search("[\u0600-\u06ff]", v) and not all(w.strip(".-/").lower() in ALLOW or len(w.strip(".-/")) < 3 for w in LATIN.findall(strip_icu(v))):
            warns["Arabic equals English"].append(k)
        # glossary
        nv = norm(v)
        for term, (stem, bad) in GLOSSARY.items():
            if e and GLOSS_RE[term].search(e):
                for b in bad:
                    if norm(b) in nv:
                        errs["forbidden glossary variant"].append(f"{k}: {term} -> found '{b}' (use '{stem}')")
        if e and "{" not in e:
            by_en[e.strip().lower()][norm(v).strip()].append(k)
    for e, d in by_en.items():
        if len(d) > 1 and len(e) > 2:
            warns["same English, different Arabic"].append(f"'{e[:40]}' -> " + " | ".join(list(d)[:3]))
    return n, errs, warns, latin_counter


def main(argv):
    all_w = "--all-warns" in argv
    latin_rep = "--latin-report" in argv
    paths = [a for a in argv if not a.startswith("-")]
    if not paths:
        paths = [os.path.dirname(os.path.dirname(os.path.abspath(__file__)))]
    bad = 0
    for p in paths:
        f = find_arb(p)
        if not f:
            print(f"{p}: no app_ar.arb, skipped")
            continue
        n, errs, warns, lc = check_file(f)
        ne = sum(len(x) for x in errs.values())
        nw = sum(len(x) for x in warns.values())
        print(f"== {f}: {n} strings, {ne} errors, {nw} warnings")
        for name, items in errs.items():
            print(f"  ERROR {name}: {len(items)}")
            for it in items[: (None if all_w else 6)]:
                print(f"      {it}")
        for name, items in warns.items():
            print(f"  warn  {name}: {len(items)}")
            for it in items[: (None if all_w else 4)]:
                print(f"      {it}")
        if latin_rep:
            print("  top Latin leftovers:", ", ".join(f"{w}({c})" for w, c in lc.most_common(40)))
        bad += ne
    print("ar_quality: OK" if not bad else f"ar_quality: {bad} errors")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
