#!/usr/bin/env bash
# Push to a branch only when nothing is running on it, and only as a fast-forward.
#
# Why this file exists: the rule "never push while a linux-gates run is in flight on the ref
# you are pushing to" was written down and then broken at 05:10 on 2026-12-10, by the person
# who wrote it, ninety seconds after reading the run list. An intention cannot be relied on to
# fire at the end of a long turn; a precondition inside the push command can. So the run-list
# read lives here, at the top, and the script refuses instead of warning.
#
# It also refuses a push that would not be a fast-forward. The standing rule is that main
# tracks the newest green tip and a refused or forced push stops and reports; a force flag is
# not something this script will ever take.
#
# Usage:
#   GH_TOKEN=... tool/push_checked.sh <branch> <sha> [repo]
#   GH_TOKEN=... tool/push_checked.sh batch-rb2 477fe930
#
# GH_TOKEN must hold a token that can read the repo's Actions runs and push to it. The run
# list is read from the API rather than from a local cache: a cache is the same promise with
# more steps.
set -uo pipefail

ref=${1:-}
sha=${2:-}
repo=${3:-reev-build/reev-app}

if [ -z "$ref" ] || [ -z "$sha" ]; then
  echo "usage: GH_TOKEN=... tool/push_checked.sh <branch> <sha> [repo]" >&2
  exit 2
fi
if [ -z "${GH_TOKEN:-}" ]; then
  echo "REFUSED: GH_TOKEN is not set, so the run list cannot be read." >&2
  echo "A push that did not check the run list is the thing this script exists to prevent." >&2
  exit 2
fi
command -v python3 >/dev/null 2>&1 || { echo "REFUSED: python3 is not on PATH." >&2; exit 2; }

api="https://api.github.com/repos/$repo"
runs_file=$(mktemp)
trap 'rm -f "$runs_file"' EXIT
if ! curl -s -H "Authorization: token $GH_TOKEN" -H "Accept: application/vnd.github+json" \
    "$api/actions/runs?branch=$ref&per_page=30" -o "$runs_file"; then
  echo "REFUSED: the run list could not be read, and an unread list is not an empty one." >&2
  exit 2
fi

in_flight=$(python3 - "$sha" "$runs_file" <<'PY'
import json, sys
sha, path = sys.argv[1], sys.argv[2]
try:
    with open(path, encoding="utf-8") as fh:
        d = json.load(fh)
except Exception as e:
    print("PARSE-FAILED %s" % e)
    raise SystemExit(0)
runs = d.get("workflow_runs") or []
if not runs and d.get("message"):
    print("PARSE-FAILED %s" % d["message"])
    raise SystemExit(0)
live = [
    r
    for r in runs
    if r.get("status") in ("queued", "in_progress", "waiting", "pending", "requested")
]
for r in live:
    print("%s %s %s %s" % (r["id"], r["name"], r["head_sha"][:8], r["status"]))
PY
)

case "$in_flight" in
  PARSE-FAILED*)
    echo "REFUSED: the run list answered something this script cannot read (${in_flight#PARSE-FAILED })." >&2
    echo "An unreadable list is not an empty one." >&2
    exit 2
    ;;
esac

if [ -n "$in_flight" ]; then
  echo "REFUSED: a workflow run is still in flight on $repo ref $ref:" >&2
  printf '%s\n' "$in_flight" | sed 's/^/  /' >&2
  echo "Wait for it, or say in the report why this push cannot wait. A cancelled run is not a verdict." >&2
  exit 3
fi

echo "== fast-forward check"
hdr="AUTHORIZATION: basic $(printf 'x-access-token:%s' "$GH_TOKEN" | base64 -w0)"
if ! git -c "http.extraheader=$hdr" fetch -q "https://github.com/$repo.git" \
    "refs/heads/$ref:refs/remotes/push-check/$ref"; then
  echo "REFUSED: the remote ref could not be fetched, so this push is not known to be a fast-forward." >&2
  exit 2
fi
if ! git merge-base --is-ancestor "refs/remotes/push-check/$ref" "$sha"; then
  echo "REFUSED: $sha does not contain the current tip of $ref, so this push is not a fast-forward." >&2
  echo "A force is not an option here: stop and report instead." >&2
  exit 3
fi

echo "== push $sha -> $ref"
git -c "http.extraheader=$hdr" push "https://github.com/$repo.git" "$sha:refs/heads/$ref"
