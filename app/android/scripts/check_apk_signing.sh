#!/usr/bin/env bash
# check_apk_signing.sh APK [EXPECTED_SHA256]
# Fail unless the APK is signed by the project key: the signer certificate must
# not be the Android debug certificate, and when EXPECTED_SHA256 is given it must
# match exactly.
#
# Dec 2026: every CI run generated a throwaway ~/.android debug key, so no two
# REEV builds ever shared a certificate and every install needed an uninstall
# first. The build now signs with one fixed key from the REEV_KEYSTORE_B64
# secret; this is the guard that keeps that identity honest at build time and in
# the publish gate.
#
# The certificate is read with apksigner when its output is parseable, and
# otherwise straight out of the APK Signing Block, so the guard does not depend
# on one tool's output format.
set -euo pipefail

apk="${1:?usage: check_apk_signing.sh APK [expected_sha256]}"
expected="${2:-}"

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}"
apksigner="$(ls -1 "$sdk"/build-tools/*/apksigner 2>/dev/null | sort -V | tail -1 || true)"

dn=""
sha=""
schemes=""
raw=""

if [ -n "$apksigner" ] && [ -x "$apksigner" ]; then
  if raw="$("$apksigner" verify --verbose --print-certs "$apk" 2>&1)"; then
    dn="$(printf '%s\n' "$raw" | sed -n 's/^Signer #1 certificate DN: //p' | head -1)"
    sha="$(printf '%s\n' "$raw" | grep -o 'SHA-256 digest: [0-9a-fA-F:]*' | head -1 | sed 's/.*: //' | tr -d ':' | tr 'A-Z' 'a-z' || true)"
    schemes="$(printf '%s\n' "$raw" | sed -n 's/^Verified using \(v[0-9][a-z0-9]*\) scheme.*: true$/\1/p' | tr '\n' ' ' || true)"
  fi
fi

if [ -z "$sha" ]; then
  # Fallback: read the APK Signing Block (v2 id 0x7109871a, v3 id 0xf05368c0).
  fb="$(python3 - "$apk" <<'PYEOF'
import struct, sys, hashlib
path = sys.argv[1]
data = open(path, 'rb').read()
magic = b'APK Sig Block 42'
i = data.rfind(magic)
if i == -1:
    print('NOSIG')
    raise SystemExit(0)
size2 = struct.unpack('<Q', data[i-8:i])[0]
pos = i - size2 + 16
schemes = {}
while pos < i - 8:
    ln = struct.unpack('<Q', data[pos:pos+8])[0]
    pid = struct.unpack('<I', data[pos+8:pos+12])[0]
    schemes[pid] = data[pos+12:pos+8+ln]
    pos += 8 + ln
for pid, label in ((0xf05368c0, 'v3'), (0x7109871a, 'v2')):
    if pid in schemes:
        v = schemes[pid]
        sl = struct.unpack('<I', v[4:8])[0]
        signer = v[8:8+sl]
        dl = struct.unpack('<I', signer[0:4])[0]
        sd = signer[4:4+dl]
        dg = struct.unpack('<I', sd[0:4])[0]
        q = 4 + dg
        cl = struct.unpack('<I', sd[q:q+4])[0]
        certs = sd[q+4:q+4+cl]
        n = struct.unpack('<I', certs[0:4])[0]
        der = certs[4:4+n]
        print(label, hashlib.sha256(der).hexdigest())
        break
PYEOF
)"
  if printf '%s' "$fb" | grep -q '^NOSIG'; then
    echo "FAIL: $apk is not signed at all"
    [ -n "$raw" ] && printf '%s\n' "$raw"
    exit 1
  fi
  schemes="$(printf '%s' "$fb" | awk '{print $1}')"
  sha="$(printf '%s' "$fb" | awk '{print $2}')"
fi

if [ -z "$sha" ]; then
  echo "FAIL: $apk has no signer certificate"
  [ -n "$raw" ] && printf '%s\n' "$raw"
  exit 1
fi

# CN=Android Debug has this exact certificate fingerprint on every Android
# toolchain install, so the fingerprint alone is enough to refuse it.
DEBUG_SHA="08109a80fd0bfa24b81229a13bf52987de584e3d86e0dd4bd6a2c57844c38129"
if [ "$sha" = "$DEBUG_SHA" ] || printf '%s' "$dn" | grep -qi 'CN=Android Debug'; then
  echo "FAIL: $apk is signed with the Android debug certificate (${dn:-fingerprint $sha})"
  exit 1
fi
if [ -n "$expected" ]; then
  want="$(printf '%s' "$expected" | tr -d ':' | tr 'A-Z' 'a-z')"
  if [ "$sha" != "$want" ]; then
    echo "FAIL: $apk certificate $sha does not match expected $want"
    exit 1
  fi
fi

echo "OK: $apk${dn:+ signed by $dn}"
echo "schemes: ${schemes:-unknown}"
echo "CERT_SHA256=$sha"
