#!/usr/bin/env python3
"""Build the two ARB fixtures for the check_i18n self-test.

Run once; the fixtures are committed and the self-test reads them, so this is
only here to show how they were produced and to make them easy to change.
"""
import json, os

base = os.path.dirname(os.path.abspath(__file__))

def pair(declared):
    en = {
        "selftestPlaceholderDrift": "Showing the first {size}",
        "@selftestPlaceholderDrift": {
            "description": "Source key: selftest.placeholderDrift",
            "placeholders": {declared: {"type": "int"}},
        },
        "selftestPlural": "{count, plural, one{One item} other{{count} items}}",
        "@selftestPlural": {
            "description": "Source key: selftest.plural",
            "placeholders": {"count": {"type": "int"}},
        },
    }
    ar = {
        "selftestPlaceholderDrift": "عرض الأول {size}",
        "@selftestPlaceholderDrift": {
            "description": "Source key: selftest.placeholderDrift",
            "placeholders": {declared: {"type": "int"}},
        },
        "selftestPlural": "{count, plural, zero{لا عناصر} one{عنصر واحد} two{عنصران} few{{count} عناصر} many{{count} عنصرًا} other{{count} عنصر}}",
        "@selftestPlural": {
            "description": "Source key: selftest.plural",
            "placeholders": {"count": {"type": "int"}},
        },
    }
    return en, ar

for name, declared in (("known-bad", "number"), ("known-good", "size")):
    d = os.path.join(base, name)
    os.makedirs(d, exist_ok=True)
    en, ar = pair(declared)
    for fn, obj in (("app_en.arb", en), ("app_ar.arb", ar)):
        with open(os.path.join(d, fn), "w", encoding="utf-8") as fh:
            json.dump(obj, fh, indent=2, ensure_ascii=False)
            fh.write("\n")
    print(f"{name}: declared {declared!r} for a message that uses {{size}}")
