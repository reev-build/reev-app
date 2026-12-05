#!/usr/bin/env bash
# Self-test for scripts/verify_patch.py. The checker is only worth having if it
# rejects the things that actually got through and accepts a good patch:
#
#   1. a patch cut against a skeleton (placeholder lines in hunk context)
#   2. a patch that never says which files it touches
#   3. a patch that quietly carries a file it did not declare
#   4. a patch whose context lines are not in the tree
#   5. a patch that does not apply at all
#
# Runs in throwaway repos under $TMPDIR; needs nothing from this checkout except
# the checker itself.
set -uo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
guard="$here/verify_patch.py"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=patch-guard GIT_AUTHOR_EMAIL=patch-guard@invalid
export GIT_COMMITTER_NAME=patch-guard GIT_COMMITTER_EMAIL=patch-guard@invalid

fails=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fails=$((fails + 1)); }
with_decl() { { echo "Declared-Files:"; for f in "$@"; do echo "$f"; done; echo "Base-Commit: $(git rev-parse HEAD)"; echo; cat; } ; }

# --- a repo shaped like ours: app/ at the root, crates/ under backend/ -------
repo="$work/repo"
mkdir -p "$repo/app" "$repo/backend/crates/thing/src"
cd "$repo" || exit 1
git init -q .
printf 'one\ntwo\nthree\nfour\nfive\n' > app/x.txt
printf 'fn a() {}\nfn b() {}\n' > backend/crates/thing/src/lib.rs
git add -A && git commit -qm base

# 1. a good patch at the repo root, declared
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
git diff | with_decl app/x.txt > "$work/good-root.patch"
git checkout -q -- .

# 2. a good patch at the backend/ prefix, declared
printf 'fn a() {}\nfn b() {}\nfn c() {}\n' > backend/crates/thing/src/lib.rs
git diff | with_decl crates/thing/src/lib.rs > "$work/good-backend.patch"
git checkout -q -- .

if python3 "$guard" "$work/good-root.patch" >/dev/null; then ok "accepts a declared patch at the repo root"; else bad "rejected a good root patch"; fi
if python3 "$guard" "$work/good-backend.patch" >/dev/null; then ok "accepts a declared patch at the backend/ prefix"; else bad "rejected a good backend patch"; fi

# 2b. a two-file patch: each file's hunks must be checked against its own file
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
printf 'fn a() {}\nfn b() {}\nfn c() {}\n' > backend/crates/thing/src/lib.rs
git diff | with_decl app/x.txt crates/thing/src/lib.rs > "$work/two-files.patch"
git checkout -q -- .
if python3 "$guard" "$work/two-files.patch" >/dev/null; then ok "accepts a two-file patch, each file checked against itself"; else bad "rejected a valid two-file patch"; fi

# 2c. a patch cut against a base that is not the head is refused
git commit -q --allow-empty -m second
old_base="$(git rev-parse HEAD~1)"
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
git diff | with_decl app/x.txt | sed "s/^Base-Commit: .*/Base-Commit: $old_base/" > "$work/stale-base.patch"
git checkout -q -- .
out="$(python3 "$guard" "$work/stale-base.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'Re-cut it against the head'; then
  ok "rejects a patch cut against a base that is not the head"
else
  bad "accepted a patch with a stale base (output: $out)"
fi
if python3 "$guard" --allow-stale-base "$work/stale-base.patch" >/dev/null 2>&1; then
  ok "allows a stale base only when asked, and still checks the hunks"
else
  bad "refused a stale-base patch even with --allow-stale-base"
fi

# 3. same good patch, no declaration
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
git diff > "$work/undeclared.patch"
git checkout -q -- .
if python3 "$guard" "$work/undeclared.patch" >/dev/null 2>&1; then bad "accepted a patch with no file declaration"; else ok "rejects a patch that declares no files"; fi

# 4. a patch carrying a file it did not declare
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
printf 'extra\n' > app/y.txt
git add -N app/y.txt
git diff | with_decl app/x.txt > "$work/smuggled.patch"
git checkout -q -- . && git reset -q && rm -f app/y.txt
out="$(python3 "$guard" "$work/smuggled.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'without declaring'; then
  ok "rejects a patch that carries an undeclared file"
else
  bad "accepted an undeclared extra file (output: $out)"
fi

# 5. context lines that are not in the tree
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
git diff | with_decl app/x.txt | sed 's/^ three$/ THREE-ELSEWHERE/' > "$work/stale.patch"
git checkout -q -- .
out="$(python3 "$guard" "$work/stale.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'does not appear verbatim'; then
  ok "rejects a patch whose context is not in the tree"
else
  bad "accepted a patch with stale context (output: $out)"
fi

# 6. a skeleton patch: the placeholder sits in hunk context
repo2="$work/skel"
mkdir -p "$repo2/app"
cd "$repo2" || exit 1
git init -q .
printf 'one\n// (unseen 4321)\nthree\n' > app/x.txt
git add -A && git commit -qm base
printf 'one\n// (unseen 4321)\nthree\nfour\n' > app/x.txt
git diff | with_decl app/x.txt > "$work/skeleton.patch"
git checkout -q -- .
out="$(python3 "$guard" "$work/skeleton.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'skeleton placeholder'; then
  ok "rejects a patch cut against a skeleton"
else
  bad "accepted a skeleton patch (output: $out)"
fi
# the refusal must not quote the line it found, only locate it
if printf '%s' "$out" | grep -q '(unseen 4321)'; then bad "the refusal quoted the placeholder line"; else ok "the refusal locates the line without quoting it"; fi

# 7. a patch for a path this tree does not have
cd "$repo" || exit 1
printf 'nope\n' > app/missing.txt
git add -N app/missing.txt
git diff | with_decl app/missing.txt > "$work/missing.patch"
rm -f app/missing.txt
if python3 "$guard" "$work/missing.patch" >/dev/null 2>&1; then bad "accepted a patch for a missing file"; else ok "rejects a patch that does not apply"; fi


# 8. a patch that adds a catalog key the real app_en.arb already has
cd "$repo" || exit 1
mkdir -p packages/reev_l10n/lib/l10n packages/reev_l10n/lib/gen
printf '{\n  "settingsExistingKey": "Failed"\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
printf 'class A {\n  String get settingsExistingKey => "Failed";\n}\n' > packages/reev_l10n/lib/gen/app_localizations_en.dart
git add -A && git commit -qm arb
printf '{\n  "settingsExistingKey": "Failed",\n  "settingsExistingKey": "Something else."\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_en.arb > "$work/dupkey.patch"
git checkout -q -- .
if python3 "$guard" "$work/dupkey.patch" >"$work/dupkey.out" 2>&1; then
  bad "accepted a patch that duplicates an existing catalog key"
else
  ok "rejects a patch that duplicates an existing catalog key"
fi
grep -q 'already in packages/reev_l10n/lib/l10n/app_en.arb' "$work/dupkey.out" && ok "the duplicate-key refusal names the key's home" || bad "the duplicate-key refusal did not name the file"
printf '{\n  "settingsExistingKey": "Failed",\n  "settingsBrandNewKey": "New"\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_en.arb > "$work/newkey.patch"
git checkout -q -- .
if python3 "$guard" "$work/newkey.patch" >"$work/newkey.out" 2>&1; then
  ok "accepts a patch that adds a new catalog key"
else
  bad "rejected a patch that adds a new catalog key ($(cat "$work/newkey.out"))"
fi

if [ "$fails" -ne 0 ]; then
  echo "patch-guard self-test: $fails failed"
  exit 1
fi
echo "patch-guard self-test: all checks passed"
