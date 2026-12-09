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

# 1b. format-patch's trailing "-- " signature is an mbox trailer, not a diff
#     line. Read as one, it makes the last hunk look a line longer on the old
#     side than its header declares, and a patch that applies perfectly is
#     refused as miscounted. The same bytes with and without it must both pass.
{ cat "$work/good-root.patch"; printf -- '-- \n2.43.0\n\n'; } > "$work/good-root-sig.patch"
if python3 "$guard" "$work/good-root-sig.patch" >"$work/good-root-sig.out" 2>&1; then
  ok "accepts a patch carrying format-patch's -- signature trailer"
else
  bad "refused a patch carrying format-patch's -- signature trailer ($(head -2 "$work/good-root-sig.out"))"
fi
if python3 "$guard" "$work/good-root.patch" >/dev/null 2>&1; then
  ok "accepts the same patch cut with --no-signature"
else
  bad "refused the same patch cut with --no-signature"
fi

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
if printf '%s' "$out" | grep -q "none of them touch this patch's"; then
  ok "accepts a stale base when none of the commits since touch this patch's files, and says so"
else
  bad "did not accept a stale base whose own files did not move (output: $out)"
fi
if printf '%s' "$out" | grep -q 'behind by 1 commit'; then
  ok "the stale-base warning names how far behind the base is"
else
  bad "the stale-base warning does not say how far behind the base is (output: $out)"
fi

# 2c-2. a patch whose own file DID move between its base and the head is refused
pre="$(git rev-parse HEAD)"
git checkout -q -- .
printf 'tail\n' >> app/x.txt
git add app/x.txt
git commit -q -m "a change to the same file after the base"
printf 'one\ntwo\nthree\nfour\nfive\nsix\n' > app/x.txt
git diff | with_decl app/x.txt | sed "s/^Base-Commit: .*/Base-Commit: $old_base/" > "$work/moved-base.patch"
git checkout -q -- .
out="$(python3 "$guard" "$work/moved-base.patch" 2>&1)"
# This patch's pre-image is verbatim in this tree, so it applies here and cannot revert
# what landed after its base: the base sha is metadata, the pre-image is the gate.
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'NOTE .*re-cut carrying an older Base-Commit'; then
  ok "a patch whose own file moved but whose pre-image is verbatim here passes with a NOTE"
else
  bad "refused a patch whose pre-image is verbatim in the tree it was read against (output: $out)"
fi
if printf '%s' "$out" | grep -q 'app/x.txt'; then
  ok "the overlap NOTE names the file that moved"
else
  bad "the overlap NOTE does not name the file (output: $out)"
fi
if python3 "$guard" --allow-stale-base "$work/moved-base.patch" >/dev/null 2>&1; then
  ok "--allow-stale-base still accepts the same patch on the record"
else
  bad "refused an overlap even with --allow-stale-base, which now accepts, never skips"
fi
git reset -q --hard "$pre"

# 2c-3. a patch that has already landed is refused as applied, not as an overlap
printf 'one\ntwo\nthree\nfour\nfive\nsix\nseven\n' > app/x.txt
git diff | with_decl app/x.txt > "$work/landed.patch"
git add app/x.txt && git commit -q -m "the change the patch describes"
out="$(python3 "$guard" "$work/landed.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'ALREADY APPLIED'; then
  ok "a patch whose post-image is already in the tree is refused as ALREADY APPLIED"
else
  bad "did not report a landed patch as already applied (output: $out)"
fi
if printf '%s' "$out" | grep -q 'most recent commit touching'; then
  ok "the already-applied refusal names the commit that applied it"
else
  bad "the already-applied refusal does not name the commit (output: $out)"
fi
git reset -q --hard "$pre"

# 2c-3b. one hunk, TWO deletions, both still in the tree: placeable, not already applied
# A -U3 hunk that deletes two lines with context between them is two deletions, and
# joining them into one block made the block unfindable in any file - so an unapplied
# patch was reported ALREADY APPLIED, the one verdict a lane acts on without checking.
git checkout -q -- .
printf 'one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\n' > app/two-dels.txt
git add app/two-dels.txt && git commit -q -m "a file with two lines to delete"
printf 'one\nthree\nfour\nfive\nseven\neight\n' > app/two-dels.txt
git diff -U3 | with_decl app/two-dels.txt > "$work/two-dels.patch"
git checkout -q -- app/two-dels.txt
if [ "$(grep -c '^@@' "$work/two-dels.patch")" = "1" ]; then
  ok "the two deletions share one hunk, which is what puts the run-splitting under test"
else
  bad "the fixture made more than one hunk, so it does not test separated runs in one hunk"
fi
out="$(python3 "$guard" "$work/two-dels.patch" 2>&1)"
if [ $? -eq 0 ] && ! printf '%s' "$out" | grep -q 'ALREADY APPLIED'; then
  ok "a hunk whose two separated deletions are both still in the tree is placeable, not ALREADY APPLIED"
else
  bad "called an unapplied two-deletion hunk already applied (output: $out)"
fi

# 2c-4. a half-applied patch is its own loud failure, not an overlap
git checkout -q -- .
printf 'a\nb\nc\n' > app/x.txt
printf 'p\nq\nr\n' > app/y.txt
git add app/x.txt app/y.txt && git commit -q -m "two files to change in two places"
printf 'a\nB\nc\n' > app/x.txt
printf 'p\nQ\nr\n' > app/y.txt
git diff | with_decl app/x.txt app/y.txt > "$work/partial.patch"
git checkout -q -- .
git apply "$work/partial.patch"
git add app/x.txt && git commit -q -m "only the first file landed"
git checkout -q -- .
out="$(python3 "$guard" "$work/partial.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'PARTIALLY APPLIED'; then
  ok "a half-applied patch is refused as PARTIALLY APPLIED"
else
  bad "did not refuse a half-applied patch (output: $out)"
fi
if printf '%s' "$out" | grep -q 'two versions of'; then
  ok "the partial refusal says why a half-applied patch is dangerous"
else
  bad "the partial refusal does not say why it is dangerous (output: $out)"
fi
git reset -q --hard "$pre"

# 2c-5. a create-only patch settles its own root with a Patch-Root line
mkdir -p app backend/app
printf 'alpha\nbeta\n' > app/created_only.txt
git add -N app/created_only.txt
git diff -- app/created_only.txt | python3 -c "
import sys, subprocess
body = sys.stdin.read()
hdr = 'Subject: [PATCH] demo: a created file\n\nBase-Commit: %s\nDeclared-Files:\n  app/created_only.txt\n\n' % subprocess.check_output(['git','rev-parse','HEAD'], text=True).strip()
sys.stdout.write(hdr + body)" > "$work/created.patch"
git reset -q app/created_only.txt; rm -f app/created_only.txt
out="$(python3 "$guard" "$work/created.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'more than one path root'; then
  ok "a create-only patch that fits both roots is refused and told how to settle it"
else
  bad "did not refuse an ambiguous create-only patch (output: $out)"
fi
if printf '%s' "$out" | grep -q 'Patch-Root: repo'; then
  ok "the ambiguity refusal names the line that would settle it"
else
  bad "the ambiguity refusal does not name the Patch-Root line (output: $out)"
fi
sed 's/^Declared-Files:/Patch-Root: repo\nDeclared-Files:/' "$work/created.patch" > "$work/created-root.patch"
if python3 "$guard" "$work/created-root.patch" >/dev/null 2>&1; then
  ok "a create-only patch with Patch-Root: repo is accepted"
else
  bad "refused a create-only patch that declares its root"
fi
rmdir backend/app 2>/dev/null || true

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

# 7. a patch that modifies a path this tree does not have
cd "$repo" || exit 1
{
  echo "Declared-Files:"; echo "app/missing.txt"; echo
  cat <<'PATCH'
diff --git a/app/missing.txt b/app/missing.txt
--- a/app/missing.txt
+++ b/app/missing.txt
@@ -1,2 +1,2 @@
-one
+ONE
 two
PATCH
} > "$work/missing.patch"
if python3 "$guard" "$work/missing.patch" >/dev/null 2>&1; then bad "accepted a patch for a missing file"; else ok "rejects a patch that modifies a file the tree does not have"; fi

# 7b. a patch that only creates a new file is placed by the directory the file
#     goes into, not refused for fitting both roots: a creation hunk has no
#     pre-image, so its context matches anywhere.
{
  echo "Declared-Files:"; echo "app/created.txt"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/created.txt b/app/created.txt
new file mode 100644
--- /dev/null
+++ b/app/created.txt
@@ -0,0 +1,2 @@
+hello
+world
PATCH
} > "$work/create.patch"
out="$(python3 "$guard" "$work/create.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'applies at the repo root prefix'; then
  ok "accepts a creation-only patch at the root whose directory it lands in"
else
  bad "refused a creation-only patch (output: $out)"
fi
mkdir -p backend/crates/x
{
  echo "Declared-Files:"; echo "backend/crates/x/new.rs"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/crates/x/new.rs b/crates/x/new.rs
new file mode 100644
--- /dev/null
+++ b/crates/x/new.rs
@@ -0,0 +1,1 @@
+fn x() {}
PATCH
} > "$work/create-backend.patch"
out="$(python3 "$guard" "$work/create-backend.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'applies at the backend/ prefix'; then
  ok "accepts a creation-only patch under backend/ when that is where the directory is"
else
  bad "refused a backend creation-only patch (output: $out)"
fi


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

# 8b. metadata written across several lines is the same JSON as metadata on one
#     line: a new key whose @-block spans lines must not be read as re-adding
#     the nested names ("description", "placeholders", "type") that an older
#     key's block already carries. The catalog check is about top-level keys.
printf '{\n  "settingsExistingKey": "Failed",\n  "@settingsExistingKey": {\n    "description": "Existing",\n    "placeholders": {\n      "type": "String"\n    }\n  }\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git add -A && git commit -qm arb-meta
printf '{\n  "settingsExistingKey": "Failed",\n  "@settingsExistingKey": {\n    "description": "Existing",\n    "placeholders": {\n      "type": "String"\n    }\n  },\n  "settingsMultiMeta": "Hi {name}",\n  "@settingsMultiMeta": {\n    "description": "Greeting",\n    "placeholders": {\n      "name": {\n        "type": "String"\n      }\n    }\n  }\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_en.arb > "$work/multimeta.patch"
git checkout -q -- .
if python3 "$guard" "$work/multimeta.patch" >"$work/multimeta.out" 2>&1; then
  ok "accepts a new catalog key whose @-metadata is written across several lines"
else
  bad "refused multi-line @-metadata as duplicate catalog keys ($(cat "$work/multimeta.out"))"
fi

# 8c. and the scoping must not weaken the check: a second top-level entry under
#     an existing key is still a duplicate, metadata block or not.
printf '{\n  "settingsExistingKey": "Failed",\n  "settingsExistingKey": "Again",\n  "@settingsExistingKey": {\n    "description": "Existing",\n    "placeholders": {\n      "type": "String"\n    }\n  }\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_en.arb > "$work/dupmeta.patch"
git checkout -q -- .
if python3 "$guard" "$work/dupmeta.patch" >"$work/dupmeta.out" 2>&1; then
  bad "accepted a duplicate top-level key next to a multi-line metadata block"
else
  ok "still rejects a duplicate top-level key beside a multi-line metadata block"
fi

# 8d. the check is about duplicates inside ONE file, not against the template.
#     A key that app_en.arb already carries and app_ar.arb does not is the
#     normal translation, and refusing it made the Arabic catalog unlandable.
printf '{\n  "settingsExistingKey": "Failed",\n  "settingsOtherKey": "Other"\n}\n' > packages/reev_l10n/lib/l10n/app_ar.arb
git add -A && git commit -qm arb-ar
printf '{\n  "settingsExistingKey": "Failed",\n  "settingsOtherKey": "Other",\n  "settingsNewArabicKey": "فشل"\n}\n' > packages/reev_l10n/lib/l10n/app_ar.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_ar.arb > "$work/ar-new-key.patch"
git checkout -q -- .
if python3 "$guard" "$work/ar-new-key.patch" >"$work/ar-new-key.out" 2>&1; then
  ok "accepts a new Arabic key whose name already exists in app_en.arb"
else
  bad "refused a new Arabic key because the template has it ($(cat "$work/ar-new-key.out"))"
fi

# 8e. an in-place value edit of a key that already exists is an edit, not a
#     second entry under that key, and must pass.
printf '{\n  "settingsExistingKey": "Could not save",\n  "settingsOtherKey": "Other"\n}\n' > packages/reev_l10n/lib/l10n/app_en.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_en.arb > "$work/value-edit.patch"
git checkout -q -- .
if python3 "$guard" "$work/value-edit.patch" >"$work/value-edit.out" 2>&1; then
  ok "accepts an in-place value edit of an existing catalog key"
else
  bad "refused an in-place value edit as a duplicate key ($(cat "$work/value-edit.out"))"
fi

# 8f. and the scoping must not weaken it: two entries under one key inside the
#     file being patched is still a duplicate, in the Arabic catalog too.
printf '{\n  "settingsExistingKey": "فشل",\n  "settingsExistingKey": "خطأ"\n}\n' > packages/reev_l10n/lib/l10n/app_ar.arb
git diff | with_decl packages/reev_l10n/lib/l10n/app_ar.arb > "$work/ar-dup.patch"
git checkout -q -- .
if python3 "$guard" "$work/ar-dup.patch" >"$work/ar-dup.out" 2>&1; then
  bad "accepted two entries under one key inside app_ar.arb"
else
  ok "still rejects two entries under one key inside the patched file"
fi

# 8g. a re-cut that keeps an older Base-Commit line is not a stale patch: if every
#     hunk's pre-image is verbatim in this tree, it cannot revert anything, so it is
#     a NOTE and it passes. Refusing it for the metadata called a legitimate re-cut
#     a re-cut.
printf 'alpha\nbeta\ngamma\n' > app/stale.txt
git add -A && git commit -qm stale-base
base_sha="$(git rev-parse HEAD)"
printf 'alpha\nBETA\ngamma\n' > app/stale.txt
git add -A && git commit -qm moved-on
{
  echo "Declared-Files:"
  echo "  app/stale.txt"
  echo "Base-Commit: $base_sha"
  echo
  printf 'diff --git a/app/stale.txt b/app/stale.txt\n--- a/app/stale.txt\n+++ b/app/stale.txt\n@@ -1,3 +1,4 @@\n alpha\n BETA\n gamma\n+delta\n'
} > "$work/recut-stale-line.patch"
out="$(python3 "$guard" "$work/recut-stale-line.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q "NOTE .*re-cut carrying an older Base-Commit"; then
  ok "accepts a re-cut whose pre-images are verbatim here but whose Base-Commit line is older"
else
  bad "refused a re-cut that only carried an older Base-Commit line (output: $out)"
fi

# 8h. and it must not weaken the check it replaces: a patch whose own file moved
#     under it, and whose pre-image is NOT in this tree, is still refused.
{
  echo "Declared-Files:"
  echo "  app/stale.txt"
  echo "Base-Commit: $base_sha"
  echo
  printf 'diff --git a/app/stale.txt b/app/stale.txt\n--- a/app/stale.txt\n+++ b/app/stale.txt\n@@ -1,3 +1,4 @@\n alpha\n beta\n gamma\n+delta\n'
} > "$work/stale-patch.patch"
if python3 "$guard" "$work/stale-patch.patch" >"$work/stale-patch.out" 2>&1; then
  bad "accepted a patch whose pre-image is not in this tree at all"
else
  ok "still refuses a patch whose pre-image is not in this tree"
fi

# 9. a hunk that ends on an added line while the file goes on past it.
#    git apply cannot anchor the end of such a hunk and refuses the whole patch
#    even though every context line is in the tree, which is what a lane patch
#    did twice tonight. The guard has to say so itself.
cd "$repo" || exit 1
base="$(git rev-parse HEAD)"
{
  echo "Declared-Files:"; echo "app/x.txt"; echo "Base-Commit: $base"; echo
  cat <<'PATCH'
diff --git a/app/x.txt b/app/x.txt
--- a/app/x.txt
+++ b/app/x.txt
@@ -2,2 +2,3 @@
 two
-three
+THREE
+added
PATCH
} > "$work/tail-added.patch"
out="$(python3 "$guard" "$work/tail-added.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'ends on an added line while the file goes on'; then
  ok "rejects a hunk that ends on an added line with the file continuing"
else
  bad "accepted a hunk that ends on an added line (output: $out)"
fi

# 9b. the same change with one real line appended as context applies, so the
#     refusal above is about the hunk's shape and not about the edit
{
  echo "Declared-Files:"; echo "app/x.txt"; echo "Base-Commit: $base"; echo
  cat <<'PATCH'
diff --git a/app/x.txt b/app/x.txt
--- a/app/x.txt
+++ b/app/x.txt
@@ -2,3 +2,4 @@
 two
-three
+THREE
+added
 four
PATCH
} > "$work/tail-context.patch"
if python3 "$guard" "$work/tail-context.patch" >/dev/null 2>&1; then
  ok "accepts the same hunk once it ends on a context line"
else
  bad "rejected a hunk that ends on a context line"
fi

# 9c. a hunk whose declared counts do not match the lines it emits
{
  echo "Declared-Files:"; echo "app/x.txt"; echo "Base-Commit: $base"; echo
  cat <<'PATCH'
diff --git a/app/x.txt b/app/x.txt
--- a/app/x.txt
+++ b/app/x.txt
@@ -2,3 +2,3 @@
 two
-three
+THREE
PATCH
} > "$work/bad-counts.patch"
out="$(python3 "$guard" "$work/bad-counts.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'declares -3 +3'; then
  ok "rejects a hunk whose declared counts do not match its lines"
else
  bad "accepted a hunk with wrong counts (output: $out)"
fi

# 9d. a hunk ending on an added line at end of file is fine: there is nothing
#     after it for an applier to misread
{
  echo "Declared-Files:"; echo "app/x.txt"; echo "Base-Commit: $base"; echo
  cat <<'PATCH'
diff --git a/app/x.txt b/app/x.txt
--- a/app/x.txt
+++ b/app/x.txt
@@ -4,2 +4,3 @@
 four
 five
+six
PATCH
} > "$work/tail-eof.patch"
if python3 "$guard" "$work/tail-eof.patch" >/dev/null 2>&1; then
  ok "accepts a hunk that ends on an added line at end of file"
else
  bad "rejected a hunk that ends on an added line at end of file"
fi

# 9e. a base that is not a commit in this tree: refused by default, and the
#     flag that exists to allow it must actually allow it. Lanes cut against
#     synthetic trees built from regions, so their base is never a real commit.
{
  echo "Declared-Files:"; echo "app/x.txt"; echo "Base-Commit: deadbeefdeadbeefdeadbeefdeadbeefdeadbeef"; echo
  cat <<'PATCH'
diff --git a/app/x.txt b/app/x.txt
--- a/app/x.txt
+++ b/app/x.txt
@@ -2,3 +2,4 @@
 two
-three
+THREE
+added
 four
PATCH
} > "$work/unknown-base.patch"
# An unresolvable base is provenance, not content: it is a NOTE and the hunks
# still decide. Two lanes tonight hit that warning before the real answer.
out="$(python3 "$guard" "$work/unknown-base.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'which is not a commit in this clone'; then
  ok "a base that is not a commit is a NOTE and the hunks still decide"
else
  bad "an unknown base did not read as a note (output: $out)"
fi
out="$(python3 "$guard" --allow-stale-base "$work/unknown-base.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'which is not a commit in this clone'; then
  ok "--allow-stale-base changes nothing for an unknown base, as it should"
else
  bad "--allow-stale-base changed the outcome for an unknown base (output: $out)"
fi

# 11. a patch that deletes a declaration two call sites still use, in another
#     part of the same file. This is the _FormatChip shape: the lane's region
#     window showed only the picker's use of the class.
cd "$repo" || exit 1
printf 'class _Chip {\n  const _Chip();\n}\nvoid a() {\n  const _Chip();\n}\nvoid b() {\n  const _Chip();\n}\n' > app/chips.dart
git add -A && git commit -qm chips
{
  echo "Declared-Files:"; echo "app/chips.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/chips.dart b/app/chips.dart
--- a/app/chips.dart
+++ b/app/chips.dart
@@ -1,4 +1,2 @@
-class _Chip {
-  const _Chip();
-}
+// gone
 void a() {
PATCH
} > "$work/ghost.patch"
out="$(python3 "$guard" "$work/ghost.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'removes `_Chip`, and 2 reference(s) survive'; then
  ok "refuses a deleted class that two call sites still use"
else
  bad "accepted a patch that deletes a class still in use (output: $out)"
fi
if printf '%s' "$out" | grep -q 'app/chips.dart (2)'; then
  ok "the refusal names the files and the reference count"
else
  bad "the refusal did not name the file and count (output: $out)"
fi
out="$(python3 "$guard" --allow-live-references "$work/ghost.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'allowed for this landing'; then
  ok "--allow-live-references lets a checked patch through with the references named"
else
  bad "--allow-live-references did not allow a checked patch (output: $out)"
fi
# a name only mentioned in a comment is not a reference
printf 'class _Chip {\n  const _Chip();\n}\n// _Chip is gone, see notes\nvoid a() {}\n' > app/chips.dart
git add -A && git commit -qm chips2
{
  echo "Declared-Files:"; echo "app/chips.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/chips.dart b/app/chips.dart
--- a/app/chips.dart
+++ b/app/chips.dart
@@ -1,4 +1,2 @@
-class _Chip {
-  const _Chip();
-}
+// gone
 // _Chip is gone, see notes
PATCH
} > "$work/ghost-comment.patch"
if python3 "$guard" "$work/ghost-comment.patch" >/dev/null 2>&1; then
  ok "a mention in a comment is not a surviving reference"
else
  bad "counted a comment as a reference"
fi

# 11b. a superclass change with live call sites is not a changed signature: the
# caller cannot see it, and firing here is what taught lanes to pass --allow-* by
# habit. Compare the parameter list, not the whole declaration line.
printf 'class _Card extends StatefulWidget {\n  const _Card();\n}\nvoid use() { print(_Card); }\n' > app/widgets.dart
git add -A && git commit -qm widgets
{
  echo "Declared-Files:"; echo "app/widgets.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/widgets.dart b/app/widgets.dart
--- a/app/widgets.dart
+++ b/app/widgets.dart
@@ -1,3 +1,3 @@
-class _Card extends StatefulWidget {
+class _Card extends ConsumerStatefulWidget {
   const _Card();
 }
PATCH
} > "$work/superclass.patch"
if python3 "$guard" "$work/superclass.patch" >/dev/null 2>&1; then
  ok "a superclass change with live call sites passes"
else
  bad "rejected a superclass change as a changed signature"
fi

# 11c. ...and a removed PUBLIC name is still a failure without the allow flag.
printf 'class Gadget {\n  const Gadget();\n}\nvoid keep() {}\n' > app/gadget.dart
printf 'void b() { print(Gadget()); }\n' > app/uses_gadget.dart
git add -A && git commit -qm gadget
{
  echo "Declared-Files:"; echo "app/gadget.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/gadget.dart b/app/gadget.dart
--- a/app/gadget.dart
+++ b/app/gadget.dart
@@ -1,4 +1,1 @@
-class Gadget {
-  const Gadget();
-}
 void keep() {}
PATCH
} > "$work/removed-name.patch"
if python3 "$guard" "$work/removed-name.patch" >/dev/null 2>&1; then
  bad "a removed name with a surviving reference was accepted"
else
  ok "a removed public name still fails with a surviving reference"
fi

# 11d. a PRIVATE name is per library, so the same name in another file is a
# different symbol. Six test files each defining their own _mount made a patch
# that touches one of them read as "removes _mount, 54 references survive" - the
# false positive that twice cost a lane a round trip in one night.
printf 'Future<void> _mount(WidgetTester t) async {\n  await t.pump();\n}\nvoid keep2() {}\n' > app/panel.dart
printf 'Future<void> _mount(WidgetTester t) async {\n  await t.pump();\n}\nvoid useIt() { _mount(null); }\n' > app/other_test.dart
git add -A && git commit -qm private-mount
{
  echo "Declared-Files:"; echo "app/panel.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/panel.dart b/app/panel.dart
--- a/app/panel.dart
+++ b/app/panel.dart
@@ -1,4 +1,1 @@
-Future<void> _mount(WidgetTester t) async {
-  await t.pump();
-}
 void keep2() {}
PATCH
} > "$work/private-mount.patch"
out="$(python3 "$guard" "$work/private-mount.patch" 2>&1)"
if [ $? -eq 0 ] && printf '%s' "$out" | grep -q 'per-library'; then
  ok "a private name in another file is not a reference, and the collision is named"
else
  bad "counted a same-named private declaration in another library (output: $out)"
fi

# 11e. A reference is Dart source. The same word in prose or in another language
# is not a call site, and counting it made `populated` fail on a pdf plugin's
# SKILL.md and an xlsx.py comment - the false positive that teaches a lane to pass
# --allow-live-references by habit.
printf 'class Gadget2 {\n  const Gadget2();\n}\nvoid keep3() {}\n' > app/gadget2.dart
printf 'The Gadget2 row is populated from the wire.\n' > notes.md
printf 'def g():\n    Gadget2 = None\n    return Gadget2\n' > helper.py
git add -A && git commit -qm gadget2
{
  echo "Declared-Files:"; echo "app/gadget2.dart"; echo "Base-Commit: $(git rev-parse HEAD)"; echo
  cat <<'PATCH'
diff --git a/app/gadget2.dart b/app/gadget2.dart
--- a/app/gadget2.dart
+++ b/app/gadget2.dart
@@ -1,4 +1,1 @@
-class Gadget2 {
-  const Gadget2();
-}
 void keep3() {}
PATCH
} > "$work/prose-only.patch"
out="$(python3 "$guard" "$work/prose-only.patch" 2>&1)"
if [ $? -eq 0 ]; then
  ok "a name in prose or in another language is not a surviving Dart reference"
else
  bad "counted prose as a reference (output: $out)"
fi

# 11f. ...and the same name in a Dart file is still a failure. The narrowing above
# must not have widened into "no references are ever found".
printf 'void b2() { print(Gadget2()); }\n' > app/uses_gadget2.dart
git add -A && git commit -qm uses-gadget2
out="$(python3 "$guard" "$work/prose-only.patch" 2>&1)"
if [ $? -ne 0 ] && printf '%s' "$out" | grep -q 'uses_gadget2.dart'; then
  ok "a surviving reference in Dart source still fails, and names the file"
else
  bad "a Dart reference went unfound after the scope narrowing (output: $out)"
fi

# --- the built commit message, not the patch it came from --------------------
# 976cfd22 landed with its whole Declared-Files block inside its subject line: the
# preamble was inserted before the blank line that ends the Subject block, and the
# message builder read continuation lines until a blank line. No patch-side check
# can see that, so the checker reads the message itself.
printf 'home: the row is served Declared-Files:\n  app/lib/widgets/x.dart\n\nbody\n' > "$work/m-merged.txt"
if python3 "$guard" --message "$work/m-merged.txt" >/dev/null 2>&1; then
  bad "a block header swallowed into the subject line was accepted"
else
  ok "a block header swallowed into the subject line is rejected"
fi
printf 'home: the row is served when the engine answers\n\nBase-Commit: abc1234\n\nbody\n' > "$work/m-clean.txt"
if python3 "$guard" --message "$work/m-clean.txt" >/dev/null 2>&1; then
  ok "a one-line subject with the preamble in the body is accepted"
else
  bad "rejected a clean message"
fi
printf 'home: the row is served\nBase-Commit: abc1234\n\nbody\n' > "$work/m-noblank.txt"
if python3 "$guard" --message "$work/m-noblank.txt" >/dev/null 2>&1; then
  bad "a message with no blank line after the subject was accepted"
else
  ok "a message with no blank line after the subject is rejected"
fi

# --- a count in the Declared-Files header is a claim, not decoration --------
# The automations cut at f2629b6a writes "Declared-Files (18):", which the old
# regex did not match at all: the guard rejected a patch that had declared its
# files perfectly, for not declaring them. Now the form parses, and a stated
# count is checked against the block rather than trusted.
cat > "$work/count-ok.patch" <<PATCH
Declared-Files (1):
app/count_check.dart
Base-Commit: $(git rev-parse HEAD)

diff --git a/app/count_check.dart b/app/count_check.dart
new file mode 100644
--- /dev/null
+++ b/app/count_check.dart
@@ -0,0 +1 @@
+void b() {}
PATCH
if python3 "$guard" "$work/count-ok.patch" >/dev/null 2>&1; then
  ok "a Declared-Files block with a correct count in the header is accepted"
else
  bad "rejected a declared block because the header carries a count"
fi
sed 's/^Declared-Files (1):/Declared-Files (2):/' "$work/count-ok.patch" > "$work/count-bad.patch"
if python3 "$guard" "$work/count-bad.patch" >/dev/null 2>&1; then
  bad "a header claiming two files with one declared was accepted"
else
  ok "a count in the header that does not match the block is rejected"
fi

# --- an inline Declared-Files block is a block ------------------------------
# The queue-items cut at 50ff01aa writes "Declared-Files: a b" on one line. The
# old split was on commas only, so the two paths became one name and the guard
# rejected a patch that had declared both of its files.
cat > "$work/inline.patch" <<PATCH
Base-Commit: $(git rev-parse HEAD)
Declared-Files: app/count_check.dart

diff --git a/app/count_check.dart b/app/count_check.dart
new file mode 100644
--- /dev/null
+++ b/app/count_check.dart
@@ -0,0 +1 @@
+void c() {}
PATCH
if python3 "$guard" "$work/inline.patch" >/dev/null 2>&1; then
  ok "a space-separated inline Declared-Files block is accepted"
else
  bad "rejected a patch whose declared files are space-separated on one line"
fi

# --- shape strictness, third and fourth instances ---------------------------
# The parser has twice been narrower than the formats lanes use. These pin the
# two remaining shapes rather than waiting for the next cut to find them.
cat > "$work/base-prose.patch" <<PATCH
Base-Commit: $(git rev-parse HEAD) (cut at the tip, retargeted later)
Declared-Files: app/count_check.dart

diff --git a/app/count_check.dart b/app/count_check.dart
new file mode 100644
--- /dev/null
+++ b/app/count_check.dart
@@ -0,0 +1 @@
+void d() {}
PATCH
if python3 "$guard" "$work/base-prose.patch" >/dev/null 2>&1; then
  ok "a Base-Commit with trailing prose after the sha is accepted"
else
  bad "rejected a declared base because prose followed the sha"
fi
cat > "$work/extless-binary.patch" <<PATCH
Base-Commit: $(git rev-parse HEAD)
Declared-Files: assets/logo

diff --git a/assets/logo b/assets/logo
index 1111111..2222222 100644
Binary files a/assets/logo and b/assets/logo differ
PATCH
if python3 "$guard" "$work/extless-binary.patch" >/dev/null 2>&1; then
  bad "accepted a binary placeholder for a path with no recognised extension"
else
  ok "a binary placeholder is rejected whatever the path is called"
fi

# --- landed work reads as landed, not as a bad cut -------------------------
# A hunk whose pre-image is gone because the change already landed used to read
# "the patch was cut against a different tree". Three lanes were told that about
# patches that were already in the tip.
# the change this patch makes is already in the working tree
printf '// gone\n// _Chip is gone, see notes\nvoid a() { }\n' > app/chips.dart
cat > "$work/landed.patch" <<PATCH
Base-Commit: $(git rev-parse HEAD)
Declared-Files: app/chips.dart

diff --git a/app/chips.dart b/app/chips.dart
--- a/app/chips.dart
+++ b/app/chips.dart
@@ -1,3 +1,3 @@
 // gone
 // _Chip is gone, see notes
-void a() {}
+void a() { }
PATCH
out="$(python3 "$guard" "$work/landed.patch" 2>&1)"
if printf '%s' "$out" | grep -q 'ALREADY PRESENT\|ALREADY APPLIED'; then
  ok "a hunk whose result is already in the tree reads ALREADY PRESENT or ALREADY APPLIED"
else
  bad "called a landed hunk a bad cut (output: $out)"
fi

# --- a base that is not a commit is a note, not a failure -------------------
cat > "$work/scratch-base.patch" <<PATCH
Base-Commit: deadbeefdeadbeefdeadbeefdeadbeefdeadbeef
Declared-Files: app/count_check.dart

diff --git a/app/count_check.dart b/app/count_check.dart
new file mode 100644
--- /dev/null
+++ b/app/count_check.dart
@@ -0,0 +1 @@
+void f() {}
PATCH
out="$(python3 "$guard" "$work/scratch-base.patch" 2>&1)"
if printf '%s' "$out" | grep -q 'NOTE' && printf '%s' "$out" | grep -q '^OK'; then
  ok "an unresolvable base is a NOTE and the content checks still run"
else
  bad "an unresolvable base stopped the check (output: $out)"
fi

# --- the format-patch trailer is not a removed line ------------------------
# format-patch ends with "-- " and a version. Inside a hunk that reads as a
# removed line, so the last hunk looked one line longer than its header and a
# patch that applies perfectly was refused as miscounted. A footer under the
# trailer made the old "looks like a version stamp" test miss it.
printf 'one\ntwo\n' > app/trailer.txt
git add -A && git commit -qm trailer
printf 'one\nTWO\n' > app/trailer.txt
git diff > "$work/trailer.raw"
git checkout -- app/trailer.txt
{
  echo "Base-Commit: $(git rev-parse HEAD)"
  echo "Declared-Files: app/trailer.txt"
  echo
  cat "$work/trailer.raw"
  printf -- '-- \n2.34.1\n\nSigned-off-by: lane <lane@example.invalid>\n'
} > "$work/trailer.patch"
if python3 "$guard" "$work/trailer.patch" >/dev/null 2>&1; then
  ok "a format-patch trailer under a lane footer is not counted as a removed line"
else
  bad "a format-patch trailer made the last hunk look miscounted"
fi

if [ "$fails" -ne 0 ]; then
  echo "patch-guard self-test: $fails failed"
  exit 1
fi
echo "# --message with a patch path in the same command is refused, not silently skipped
printf 'Subject: [PATCH] x\n\nBody.\n' > "$work/m.patch"
if python3 "$guard" --message "$work/m.patch" "$work/m.patch" >/dev/null 2>&1; then
  bad "checked a patch path as a message instead of refusing"
else
  ok "--message with a patch path in one command is refused rather than silently skipping the patch check"
fi

patch-guard self-test: all checks passed"
