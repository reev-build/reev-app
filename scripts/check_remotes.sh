#!/bin/sh
# Both remotes must point at the same commit after a placement.
#
# A push that exits 0 proves one remote accepted one ref. It says nothing about
# the other remote, and on 2026-12-06 three commits in a row went to the gate and
# not to the source, so every lane reading the source was three commits behind
# while every push had reported success. This asks the remotes instead of the
# push: two ls-remote calls, compared.
#
#   scripts/check_remotes.sh [branch]        default branch: batch-rb2
#
# Exit 0 when both agree, 1 when they do not, 2 when a remote could not be read.
# The gate is public, so it needs no credential; the source is private, so this
# reads GTOK when it is set and never prints it or any URL that carries it.
set -u
branch=${1:-batch-rb2}
gate_public=${GATE_URL:-https://github.com/reev-build/reev-app.git}

read_ref() {
  # $1 = remote to ask, $2 = url override for that ask
  url=$2
  out=$(git ls-remote --heads "$url" "refs/heads/$branch" 2>/dev/null) || return 2
  printf '%s' "$out" | cut -f1
}

src=$(read_ref origin origin) || { echo "check_remotes: cannot read origin/$branch - UNREADABLE is neither agreement nor mismatch, nothing was compared" >&2; exit 2; }
if [ -n "${GTOK:-}" ]; then
  gate_url="https://x-access-token:${GTOK}@${GATE_HOST:-github.com}/reev-build/reev-app.git"
else
  gate_url=$gate_public
fi
gate=$(read_ref gate "$gate_url") || { echo "check_remotes: cannot read gate/$branch - UNREADABLE is neither agreement nor mismatch, nothing was compared" >&2; exit 2; }

if [ -z "$src" ] || [ -z "$gate" ]; then
  echo "check_remotes: $branch is missing on one side (source='$src' gate='$gate') - UNREADABLE is neither agreement nor mismatch" >&2
  exit 2
fi

echo "source origin/$branch  ${src}"
echo "gate   reev-build/$branch  ${gate}"

if [ "$src" = "$gate" ]; then
  exit 0
fi

echo "MISMATCH: the two remotes disagree on $branch" >&2
ahead_src=$(git rev-list --count "${gate}..${src}" 2>/dev/null || echo '?')
ahead_gate=$(git rev-list --count "${src}..${gate}" 2>/dev/null || echo '?')
echo "  commits on source not on gate: ${ahead_src}" >&2
echo "  commits on gate not on source: ${ahead_gate}" >&2
if [ "$ahead_gate" != '?' ] && [ "$ahead_gate" != '0' ]; then
  echo "  the gate is ahead; these are the commits the source is missing:" >&2
  git log --oneline "${src}..${gate}" >&2
fi
exit 1
