#!/usr/bin/env bash
# Per-file size breakdown of a built APK: category rollup + top 40 entries.
# Usage: apk_size_report.sh <apk> — read-only, no build side effects.
set -e
APK="$1"
[ -f "$APK" ] || { echo "apk_size_report: no such file: $APK" >&2; exit 1; }
python3 - "$APK" <<'PY'
import sys, zipfile, collections, os
apk = sys.argv[1]
z = zipfile.ZipFile(apk)
infos = z.infolist()
cat = collections.defaultdict(lambda: [0, 0, 0])
for i in infos:
    n = i.filename
    if n.startswith('lib/'): c = 'lib (native .so)'
    elif n.startswith('assets/builtin_skills/'): c = 'assets/builtin_skills'
    elif n.startswith('assets/flutter_assets/'): c = 'assets/flutter_assets'
    elif n.startswith('assets/'): c = 'assets/other'
    elif n.startswith('classes') and n.endswith('.dex'): c = 'dex'
    elif n.startswith('res/'): c = 'res'
    elif n == 'resources.arsc': c = 'resources.arsc'
    elif n.startswith('kotlin/'): c = 'kotlin metadata'
    elif n.startswith('META-INF/'): c = 'META-INF'
    else: c = 'other'
    e = cat[c]; e[0] += 1; e[1] += i.compress_size; e[2] += i.file_size
apk_size = os.path.getsize(apk)
print(f"== {apk}")
print(f"APK file: {apk_size:,} bytes | sum(compressed entries): {sum(v[1] for v in cat.values()):,} | overhead: {apk_size - sum(v[1] for v in cat.values()):,}")
print(f"{'category':28} {'files':>6} {'compressed':>14} {'uncompressed':>14}")
for c, (f, cs, us) in sorted(cat.items(), key=lambda kv: -kv[1][1]):
    print(f"{c:28} {f:6} {cs:14,} {us:14,}")
print()
print("top 40 entries by compressed size:")
print(f"{'compressed':>14} {'uncompressed':>14}  file")
for i in sorted(infos, key=lambda x: -x.compress_size)[:40]:
    print(f"{i.compress_size:14,} {i.file_size:14,}  {i.filename}")
PY
