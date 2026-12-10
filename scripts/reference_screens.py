#!/usr/bin/env python3
"""Print the reference-coverage pair: how many of the screens the reference app puts on a
phone our app has, out of how many there are.

The definition is docs/reference-screen-parity.md; the rows are scripts/reference_screens.json.
This script judges nothing at run time. It checks that every citation still resolves - our side
always, the reference side when REFERENCE_ROOT points at the pinned checkout - and that the row
set still equals the reference's own registries, so a rename, a deletion or a dropped row fails
the run instead of quietly moving the number.

Usage:
    scripts/reference_screens.py                     # the pair, one screenful
    scripts/reference_screens.py -v                  # plus one line per screen
    REFERENCE_ROOT=/tmp/refpin scripts/reference_screens.py   # also check the reference side

Exit status: 0 when every citation resolves, 1 when any is stale.
"""

import argparse
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MANIFEST = os.path.join(ROOT, 'scripts', 'reference_screens.json')

MAIN_VIEWS = 'packages/ui/src/app-shell/types.ts'
SETTINGS_CONFIG = 'packages/ui/src/settings/settingsPageConfig.ts'
SETTINGS_NAV = 'packages/ui/src/lib/settingsNavigation.ts'
PANE_TABS = 'packages/ui/src/lib/workspaceSidePane.ts'


def read(path):
    with open(path, encoding='utf-8', errors='replace') as f:
        return f.read()


def line_at(path, n):
    lines = read(path).splitlines()
    if n < 1 or n > len(lines):
        return None
    return lines[n - 1]


def check_citation(where, root, cit, problems):
    """A citation resolves when the file exists and the cited line still carries the anchor."""
    path = os.path.join(root, cit['file'])
    if not os.path.exists(path):
        problems.append('%s: file missing: %s' % (where, cit['file']))
        return
    line = line_at(path, cit['line'])
    if line is None:
        problems.append('%s: %s has no line %d' % (where, cit['file'], cit['line']))
        return
    if cit['anchor'].strip() not in line.strip():
        problems.append('%s: %s:%d no longer says %r (it says %r)'
                        % (where, cit['file'], cit['line'], cit['anchor'], line.strip()[:120]))


def set_ids(text, name):
    i = text.index(name)
    seg = text[i:]
    j = seg.index(']);')
    return re.findall(r'"([A-Za-z]+)"', seg[:j])


def reference_inventory(root):
    """The screens the reference shows on a phone, read out of its own registries."""
    types = read(os.path.join(root, MAIN_VIEWS))
    m = re.search(r'export type WorkspaceMainView =([^;]*);', types)
    if not m:
        raise SystemExit('the reference no longer declares WorkspaceMainView in %s' % MAIN_VIEWS)
    main_views = re.findall(r'"([A-Za-z-]+)"', m.group(1))

    nav = read(os.path.join(root, SETTINGS_NAV))
    cfg = read(os.path.join(root, SETTINGS_CONFIG))
    hidden = set(set_ids(nav, 'HIDDEN_SETTINGS_SECTIONS'))
    desktop = set(set_ids(cfg, 'DESKTOP_ONLY_SETTINGS_SECTIONS'))
    entries = [mm.group(1) for line in cfg.splitlines()
               if not line.strip().startswith('//')
               for mm in [re.search(r'^\s*id:\s*"([A-Za-z]+)"', line)] if mm]
    # a group header carries an id but is not a screen; the SettingsSectionId union is the set
    # of real sections, so anything outside it is a header
    union = set(re.findall(r'"([A-Za-z]+)"',
                           re.search(r'export type SettingsSectionId =(.*?);', nav, re.S).group(1)))
    sections = [e for e in entries if e in union and e not in hidden and e not in desktop]
    return main_views, sections


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('-v', '--verbose', action='store_true')
    ap.add_argument('--json', action='store_true')
    args = ap.parse_args()

    doc = json.loads(read(MANIFEST))
    rows = doc['screens']
    problems = []

    for r in rows:
        where = r['id']
        if r['ours']:
            check_citation(where, ROOT, r['ours'], problems)
        if r['status'] not in ('matched', 'merged', 'absent'):
            problems.append('%s: unknown status %r' % (where, r['status']))
        if r['status'] in ('matched', 'merged') and not r['ours']:
            problems.append('%s: %s with no citation of ours' % (where, r['status']))
        if r['status'] == 'absent' and r['ours']:
            problems.append('%s: absent but cites %s' % (where, r['ours']['file']))
        if r['status'] == 'absent' and not (r.get('note') or '').strip():
            problems.append('%s: absent with no note saying what is missing' % where)

    ref_root = os.environ.get('REFERENCE_ROOT', '').strip()
    if ref_root:
        for r in rows:
            check_citation(r['id'] + ' (reference)', ref_root, r['reference'], problems)
        main_views, sections = reference_inventory(ref_root)
        want = set(main_views)
        want |= set('settings.' + s for s in sections)
        have = set(r['id'] for r in rows)
        for gone in sorted(want - have):
            problems.append('the reference shows %r and the manifest has no row for it' % gone)
        for extra in sorted(have - want):
            problems.append('the manifest has %r and the reference does not show it' % extra)

    matched = [r['id'] for r in rows if r['status'] == 'matched']
    merged = [r['id'] for r in rows if r['status'] == 'merged']
    absent = [r['id'] for r in rows if r['status'] == 'absent']

    if args.json:
        print(json.dumps({'matched': len(matched), 'total': len(rows), 'merged': merged,
                          'absent': absent, 'problems': problems,
                          'reference_checked': bool(ref_root)}, indent=1))
    else:
        print('%d of %d reference screens are in our app' % (len(matched), len(rows)))
        print('  the %d are the screens the reference shows on a phone, read out of its own '
              'registries (%s)' % (len(rows), doc['reference']['sha'][:8]))
        if merged:
            print('  merged, not counted: %d  %s' % (len(merged), ', '.join(merged)))
        if absent:
            print('  absent: %d  %s' % (len(absent), ', '.join(absent)))
        panes = doc['panes']
        print()
        print('side pane tabs: the reference declares %d kinds, ours has %d with real content, '
              'not counted in this pass' % (panes['reference_kinds'], panes['our_kinds']))
        print()
        if ref_root:
            print('reference side checked against %s' % ref_root)
        else:
            print('reference side not checked: set REFERENCE_ROOT to the pinned checkout (%s)'
                  % doc['reference']['sha'][:8])
        if args.verbose:
            print()
            for r in rows:
                ours = '%s:%d' % (r['ours']['file'], r['ours']['line']) if r['ours'] else '-'
                print('  %-26s %-8s %s' % (r['id'], r['status'], ours))

    if problems:
        print()
        for p in problems:
            print('STALE: %s' % p)
        return 1
    return 0


if __name__ == '__main__':
    sys.exit(main())
