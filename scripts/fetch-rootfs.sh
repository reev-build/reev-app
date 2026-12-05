#!/usr/bin/env bash
# Fetch the Debian rootfs archive that ships inside the APK.
#
# WHY THIS SCRIPT EXISTS
# The Debian environment is an offline upgrade: the archive travels in the APK, so it works with no
# network and with no dependency on anyone else's server being up. It is 90 MB of binary, which does
# not belong in git, so the build fetches it, verifies it, and fails loudly if it cannot.
#
# WHERE IT COMES FROM
# Our own release asset, not the upstream mirror. The upstream daily mirror
# (images.linuxcontainers.org) keeps three builds and then deletes them, so a pinned upstream URL is
# guaranteed to rot - the one the reference app pins already 404s. A build that silently fetches
# nothing is worse than one that fails at review time, so this script never falls back.
#
# PROVENANCE - what this archive is, so it can be regenerated if it is ever lost:
#   image      debian trixie, arm64, default variant
#   build      20261205_05:24 (linuxcontainers.org daily build)
#   upstream   https://images.linuxcontainers.org/images/debian/trixie/arm64/default/20261205_05:24/rootfs.tar.xz
#              (dead upstream - kept only as the record of where the bytes came from)
#   sha256     534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f
#   bytes      90357752
#   contents   12565 files, 1727 symlinks, 454 MB unpacked
#
# TO PUBLISH A NEW ARCHIVE (needs write access to the repo; a human or CI does this, not the build):
#   gh release create rootfs-trixie-arm64-20261205_0524 --title 'Debian trixie arm64 rootfs' \
#      --notes 'linuxcontainers.org build 20261205_05:24, sha256 534dfa7b...' \
#      backend/assets/rootfs/debian-rootfs.tar.xz
# Then update SHA256 / BYTES / TAG below, ROOTFS_VERSION and ROOTFS_SHA256 in
# backend/crates/reev-supervisor/src/rootfs.rs, and EXPECTED_SHA256 in ReevDebianRootfs.kt.
#
# USAGE
#   scripts/fetch-rootfs.sh              # fetch into backend/assets/rootfs/ (no-op when current)
#   scripts/fetch-rootfs.sh --check      # verify only, exit 1 when missing or wrong
#   REEV_ROOTFS_URL=... scripts/fetch-rootfs.sh   # override the asset URL (a mirror, an offline copy)
#
set -euo pipefail

SHA256="534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f"
BYTES=90357752
TAG="rootfs-trixie-arm64-20261205_0524"
ASSET="debian-rootfs.tar.xz"

repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
out="$repo_root/backend/assets/rootfs/$ASSET"

die() { printf 'fetch-rootfs: %s\n' "$*" >&2; exit 1; }

verify() {
    [ -f "$1" ] || return 1
    local size
    size=$(wc -c <"$1" | tr -d ' ')
    [ "$size" = "$BYTES" ] || { printf 'fetch-rootfs: %s is %s bytes, expected %s\n' "$1" "$size" "$BYTES" >&2; return 1; }
    local got
    got=$(sha256sum "$1" | cut -d' ' -f1)
    [ "$got" = "$SHA256" ] || { printf 'fetch-rootfs: %s has sha256 %s, expected %s\n' "$1" "$got" "$SHA256" >&2; return 1; }
    return 0
}

if [ "${1:-}" = "--check" ]; then
    verify "$out" || die "rootfs archive missing or wrong at $out - run scripts/fetch-rootfs.sh"
    printf 'fetch-rootfs: ok %s\n' "$out"
    exit 0
fi

if verify "$out" 2>/dev/null; then
    printf 'fetch-rootfs: already current %s\n' "$out"
    exit 0
fi

url=${REEV_ROOTFS_URL:-}
if [ -z "$url" ]; then
    # Derive the repo from the checkout instead of hardcoding a slug: CI checks out with an origin,
    # and a fork's build then fetches from the fork's own release asset.
    origin=$(git -C "$repo_root" config --get remote.origin.url 2>/dev/null || true)
    slug=$(printf '%s' "$origin" | sed -E 's#^(git@github.com:|https://github.com/)##; s#\.git$##')
    case "$slug" in
        */*) ;;
        *) die "cannot tell which repo to fetch from (no origin remote). Set REEV_ROOTFS_URL=<url> or place a verified archive at $out" ;;
    esac
    url="https://github.com/$slug/releases/download/$TAG/$ASSET"
fi

mkdir -p "$(dirname "$out")"
tmp="$out.part"
rm -f "$tmp"
printf 'fetch-rootfs: fetching %s\n' "$url"
# -f: an HTML error page must not be saved as an archive. --retry: transient 5xx only.
curl -fL --retry 3 --retry-delay 2 --connect-timeout 20 -o "$tmp" "$url" \
    || die "download failed: $url (if the release asset does not exist yet, see the publish step in this script's header)"

verify "$tmp" || { rm -f "$tmp"; die "downloaded archive failed verification - refusing to ship it"; }
mv -f "$tmp" "$out"
printf 'fetch-rootfs: ok %s (%s bytes, sha256 %s)\n' "$out" "$BYTES" "$SHA256"
