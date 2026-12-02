#!/usr/bin/env bash
# Token lint wrapper: bash tool/check_tokens.sh [--warn] [--allow FILE] DIR...
# With no DIR it checks lib/ of this package. See tool/check_tokens.dart.
set -euo pipefail
cd "$(dirname "$0")/.."
has_dir=0
skip=0
for a in "$@"; do
  if [ "$skip" = 1 ]; then skip=0; continue; fi
  case "$a" in
    --allow) skip=1 ;;
    --warn) ;;
    *) has_dir=1 ;;
  esac
done
if [ "$has_dir" = 0 ]; then set -- "$@" lib; fi
exec dart run tool/check_tokens.dart "$@"
