#!/bin/sh
# Push the branch to both remotes, then ask them where they are.
#
# A placement is not done when a push exits 0. On 2026-12-06 three commits in a
# row went to the gate and not to the source, every push reporting success, so
# the two remotes disagreed and nothing noticed. This is the only path that
# pushes: it does both, then ends in check_remotes.sh, and its exit code is that
# check's exit code. A placement claim carries its output line.
#
#   scripts/push_both.sh [branch]           default branch: batch-rb2
#
# Needs GTOK for the private source remote. Any token that appears in git's own
# output is scrubbed before this prints it.
set -u
branch=${1:-batch-rb2}
if [ -z "${GTOK:-}" ]; then
  echo "push_both: GTOK is not set; refusing to guess at credentials" >&2
  exit 2
fi

scrub() { sed -E 's#(x-access-token:)[^@]*@#\1***@#g'; }

for remote in origin gate; do
  if [ "$remote" = origin ]; then
    url=origin
  else
    url="https://x-access-token:${GTOK}@github.com/reev-build/reev-app.git"
  fi
  if out=$(git push "$url" "$branch" 2>&1); then
    printf '%s\n' "$out" | scrub | tail -1
  else
    printf '%s\n' "$out" | scrub >&2
    echo "push_both: push to $remote FAILED; not checking, because a failed push is already an answer" >&2
    exit 1
  fi
done

exec "$(dirname "$0")/check_remotes.sh" "$branch"
