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
set -euo pipefail

apk="${1:?usage: check_apk_signing.sh APK [expected_sha256]}"
expected="${2:-}"

sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-/usr/local/lib/android/sdk}}"
apksigner="$(ls -1 "$sdk"/build-tools/*/apksigner 2>/dev/null | sort -V | tail -1 || true)"
if [ -z "$apksigner" ] || [ ! -x "$apksigner" ]; then
  echo "FAIL: apksigner not found under $sdk/build-tools"
  exit 1
fi

if ! out="$("$apksigner" verify --print-certs "$apk" 2>&1)"; then
  echo "FAIL: apksigner could not verify $apk"
  printf '%s\n' "$out"
  exit 1
fi

dn="$(printf '%s\n' "$out" | sed -n 's/^Signer #1 certificate DN: //p' | head -1)"
sha="$(printf '%s\n' "$out" | sed -n 's/^Signer #1 certificate SHA-256 digest: //p' | head -1 | tr -d ':' | tr 'A-Z' 'a-z')"
schemes="$(printf '%s\n' "$out" | sed -n 's/^Verified using \(v[0-9][a-z0-9]*\) scheme.*: true$/\1/p' | tr '\n' ' ')"

if [ -z "$sha" ]; then
  echo "FAIL: $apk has no signer certificate"
  exit 1
fi
if printf '%s' "$dn" | grep -qi 'CN=Android Debug'; then
  echo "FAIL: $apk is signed with the Android debug certificate ($dn)"
  exit 1
fi
if [ -n "$expected" ]; then
  want="$(printf '%s' "$expected" | tr -d ':' | tr 'A-Z' 'a-z')"
  if [ "$sha" != "$want" ]; then
    echo "FAIL: $apk certificate $sha does not match expected $want"
    exit 1
  fi
fi

echo "OK: $apk signed by $dn"
echo "schemes: ${schemes:-unknown}"
echo "CERT_SHA256=$sha"
