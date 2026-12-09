#!/usr/bin/env python3
"""Fail when the committed token classes are not what gen_dart.py produces.

Why this exists, and why it is not a plain diff: the committed files are the
generator's output after `dart format`, so line wrapping and trailing commas
differ while the tokens are identical. A raw diff reds on formatting and says
nothing useful, which is how a guard gets silenced. This compares the tokens
themselves and names each one with both values.

    python3 packages/reev_design/tool/check_tokens.py [repo-root]

Exits 0 when every class matches, 1 with one line per differing token.
"""
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CLASSES = {
    'ReevColors': 'lib/src/tokens/reev_colors.dart',
    'ReevDomainColors': 'lib/src/tokens/reev_domain_colors.dart',
    'ReevTerminalColors': 'lib/src/tokens/reev_terminal_colors.dart',
}
TOKEN = re.compile(r"(\w+)\s*:\s*Color\(0x([0-9A-Fa-f]{8})\)")
THEME = re.compile(r"static const (zai\w+)\s*=\s*\w+\(")


def tokens_in(text):
    """{theme: {token: '0xAARRGGBB'}} for the const theme blocks of one file."""
    out, theme = {}, None
    for line in text.splitlines():
        m = THEME.search(line)
        if m:
            theme = m.group(1)
            out.setdefault(theme, {})
            continue
        if theme is None:
            continue
        for name, argb in TOKEN.findall(line):
            out[theme][name] = '0x' + argb.upper()
    return out


def main():
    root = Path(sys.argv[1] if len(sys.argv) > 1 else '.').resolve()
    pkg = root / 'packages' / 'reev_design'
    source = pkg / 'assets' / 'tokens.resolved.json'
    if not source.is_file():
        print(f'check_tokens: no {source}', file=sys.stderr)
        return 2

    work = Path(tempfile.mkdtemp())
    try:
        # gen_dart.py reads assets/tokens.resolved.json and writes lib/src/tokens/,
        # both relative to the cwd, so it is run in a scratch package.
        (work / 'assets').mkdir()
        (work / 'lib' / 'src' / 'tokens').mkdir(parents=True)
        shutil.copy(source, work / 'assets' / 'tokens.resolved.json')
        run = subprocess.run(
            [sys.executable, str(pkg / 'tool' / 'gen_dart.py')],
            cwd=work, capture_output=True, text=True,
        )
        if run.returncode != 0:
            print('check_tokens: gen_dart.py failed:', file=sys.stderr)
            print(run.stdout, run.stderr, file=sys.stderr)
            return 2

        drift = []
        for cls, rel in CLASSES.items():
            committed = tokens_in((pkg / rel).read_text())
            generated = tokens_in((work / rel).read_text())
            for theme in sorted(set(committed) | set(generated)):
                have, want = committed.get(theme, {}), generated.get(theme, {})
                for name in sorted(set(have) | set(want)):
                    if have.get(name) != want.get(name):
                        drift.append(
                            f'{cls}.{theme}.{name}: committed {have.get(name, "<absent>")}, '
                            f'gen_dart.py produces {want.get(name, "<absent>")}'
                        )
    finally:
        shutil.rmtree(work, ignore_errors=True)

    if drift:
        print('DESIGN TOKEN DRIFT: the committed token classes are not what gen_dart.py produces.')
        for line in drift:
            print('  ' + line)
        print('Regenerate: cd packages/reev_design && python3 tool/gen_dart.py, then dart format the three files.')
        return 1

    total = 0
    for cls, rel in CLASSES.items():
        for theme_tokens in tokens_in((pkg / rel).read_text()).values():
            total += len(theme_tokens)
    print(f'check_tokens: {len(CLASSES)} classes, {total} token values match gen_dart.py.')
    return 0


if __name__ == '__main__':
    sys.exit(main())
