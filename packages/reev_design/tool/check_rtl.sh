#!/usr/bin/env bash
# RTL lint (design-system-foundations 6.2): ban non-directional layout APIs in lib/.
# Fails the build if any are found outside this allowlist comment.
set -euo pipefail
cd "$(dirname "$0")/.."
hits=$(grep -rnE 'EdgeInsets\.only\(([^)]*,\s*)?(left|right):|Alignment\.centerLeft|Alignment\.centerRight|Alignment\.topLeft|Alignment\.topRight|Alignment\.bottomLeft|Alignment\.bottomRight|Positioned\(([^)]*,\s*)?(left|right):|BorderRadius\.only\(([^)]*,\s*)?(topLeft|topRight|bottomLeft|bottomRight):|TextAlign\.(left|right)' lib/ || true)
if [ -n "$hits" ]; then
  echo "RTL-unsafe APIs found (use Directional variants):"; echo "$hits"; exit 1
fi
echo "RTL lint clean."
