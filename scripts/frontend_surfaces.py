#!/usr/bin/env python3
"""Print the front-end coverage pair: how many user-visible surfaces have an
end-to-end assertion, out of how many surfaces there are.

The surfaces and their evidence live in scripts/frontend_surfaces.json. This
script does not judge anything at run time: it checks that every file and test
name the manifest cites still exists in the tree, then counts the rows by
status. A rename or a deletion fails the run instead of quietly moving the
number, so the pair can only change when someone edits the manifest on purpose.

Usage:
    scripts/frontend_surfaces.py            # the pair, one screenful
    scripts/frontend_surfaces.py -v         # plus one line per surface
    scripts/frontend_surfaces.py --json     # machine-readable

Exit status: 0 when every citation resolves, 1 when any is stale.
"""

import argparse
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MANIFEST = os.path.join(ROOT, 'scripts', 'frontend_surfaces.json')
ROUTER = os.path.join(ROOT, 'app', 'lib', 'router.dart')


def read(path):
    with open(path, encoding='utf-8', errors='replace') as f:
        return f.read()


def git_sha():
    try:
        out = subprocess.run(['git', '-C', ROOT, 'rev-parse', '--short', 'HEAD'],
                             capture_output=True, text=True, timeout=20)
        return out.stdout.strip() if out.returncode == 0 else 'unknown'
    except (OSError, subprocess.SubprocessError):
        return 'unknown'


def check_surface(s, router_src, problems):
    wid = s['id']
    if not (s.get('note') or '').strip():
        problems.append('%s: no note - every row carries the reason for its status' % wid)
    wf = os.path.join(ROOT, s['widget_file'])
    if not os.path.exists(wf):
        problems.append('%s: widget_file missing: %s' % (wid, s['widget_file']))
    anchor = s.get('route_anchor')
    if anchor:
        if not os.path.exists(ROUTER):
            problems.append('%s: router missing: app/lib/router.dart' % wid)
        elif anchor not in router_src:
            problems.append('%s: route not in router.dart: %s (%s)'
                            % (wid, s['route'], anchor))
    for ev in s.get('evidence', []):
        tf = os.path.join(ROOT, ev['test_file'])
        if not os.path.exists(tf):
            problems.append('%s: test_file missing: %s' % (wid, ev['test_file']))
            continue
        if ev['test_name'] not in read(tf):
            problems.append('%s: test name not found in %s: %s'
                            % (wid, ev['test_file'], ev['test_name']))


def router_paths(problems):
    """Every route the router declares, resolved to its path literal."""
    if not os.path.exists(ROUTER):
        problems.append('router missing: app/lib/router.dart')
        return []
    src = read(ROUTER)
    consts = dict(re.findall(r"static const (\w+) = '([^']*)';", src))
    out = []
    for expr in re.findall(r"path:\s*(Routes\.\w+|'[^']*')", src):
        if expr.startswith('Routes.'):
            out.append(consts.get(expr.split('.', 1)[1], expr))
        else:
            out.append(expr.strip("'"))
    return out


def falls_through(router_src, path):
    """True when the route still builds a SlotPlaceholder instead of a screen."""
    i = router_src.find("path: '%s'" % path)
    if i < 0:
        i = router_src.find('path: "%s"' % path)
    if i < 0:
        return False
    return 'SlotPlaceholder' in router_src[i:i + 400]


def declared_sections(problems):
    """The section ids, the ones hidden by product decision, and the ones a
    platform filter keeps off some hosts.

    Read from the source rather than a declared count: the enum, the hidden
    set, the section `createSettingsPageConfig` drops when !isDesktop, and the
    one `isSettingsSectionAvailable` hides the same way. A source whose shape
    changed fails the run instead of silently counting the old number.
    """
    path = os.path.join(ROOT, 'packages/reev_settings/lib/src/nav/settings_section.dart')
    if not os.path.exists(path):
        problems.append('sections: source missing: packages/reev_settings/lib/src/nav/settings_section.dart')
        return [], set(), set(), set()
    src = read(path)
    m = re.search(r'enum SettingsSectionId\s*\{(.*?)\}', src, re.S)
    if not m:
        problems.append('sections: enum SettingsSectionId not found in its source')
        return [], set(), set(), set()
    body = re.sub(r'//.*', '', m.group(1)).split(';')[0]
    names = [n.strip() for n in body.split(',') if n.strip()]
    hidden = set()
    # `= <SettingsSectionId>{...}` carries the type argument between the sign
    # and the brace, so the pattern allows anything that is not a brace there.
    hm = re.search(r'hiddenSettingsSections[^=]*=\s*[^{]*\{(.*?)\}', src, re.S)
    if hm:
        hidden = set(re.findall(r'SettingsSectionId\.(\w+)', hm.group(1)))
    else:
        problems.append('sections: hiddenSettingsSections not found in its source, so the '
                        'visible count cannot be checked')
    # The two platform filters, each read from the line that applies it.
    dropped = set(re.findall(r's\.id == SettingsSectionId\.(\w+) && !isDesktop', src))
    if '!isDesktop' in src and not dropped:
        problems.append('sections: createSettingsPageConfig has a !isDesktop filter this script '
                        'cannot read, so the visible count cannot be checked')
    avail = set(re.findall(r'isDesktop \|\| s != SettingsSectionId\.(\w+)', src))
    if 'isSettingsSectionAvailable' in src and not avail:
        problems.append('sections: isSettingsSectionAvailable has a platform rule this script '
                        'cannot read, so the visible count cannot be checked')
    return names, hidden, dropped, avail


def shipped_platforms(problems):
    """Which hosts the app actually builds for, read from its target folders.

    The denominator is what a person can open in the product, so a section the
    code keeps only on a platform with no build target is not counted as
    visible. Add app/macos, app/windows or app/linux and the desktop-only
    sections start counting themselves.
    """
    app = os.path.join(ROOT, 'app')
    have = {d for d in os.listdir(app) if os.path.isdir(os.path.join(app, d))} if os.path.isdir(app) else set()
    phone = bool(have & {'android', 'ios'})
    desktop = bool(have & {'macos', 'linux', 'windows'})
    if not (phone or desktop):
        problems.append('sections: no platform target found under app/ (android, ios, macos, '
                        'windows, linux), so the visible set cannot be worked out')
    return phone, desktop


def pane_kinds(problems):
    """Count the side-pane kinds that render real content."""
    path = os.path.join(ROOT, 'app/lib/shell/side_pane_tabs.dart')
    if not os.path.exists(path):
        problems.append('panes: source missing: app/lib/shell/side_pane_tabs.dart')
        return 0
    m = re.search(r'paneKindsWithRealContent\s*=\s*\{(.*?)\}', read(path), re.S)
    if not m:
        problems.append('panes: paneKindsWithRealContent not found in its source')
        return 0
    return len(re.findall(r'PaneTabKind\.\w+', m.group(1)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('-v', '--verbose', action='store_true')
    ap.add_argument('--json', action='store_true')
    args = ap.parse_args()

    m = json.loads(read(MANIFEST))
    router_src = read(ROUTER) if os.path.exists(ROUTER) else ''
    surfaces = m['surfaces']
    problems = []
    for s in surfaces:
        check_surface(s, router_src, problems)

    sec = m['sections']
    names, hidden, dropped, avail = declared_sections(problems)
    phone, desktop = shipped_platforms(problems)
    # Visible means openable in a build that exists: on a phone host the
    # config filter and the availability rule both bite, on a desktop host
    # neither does. The set is the union over the platforms the app targets.
    on_phone = {n for n in names} - hidden - dropped - avail
    on_desktop = {n for n in names} - hidden
    visible_ids = set()
    if phone:
        visible_ids |= on_phone
    if desktop:
        visible_ids |= on_desktop
    desktop_only = sorted(visible_ids - on_phone)
    # The comparison runs whenever the enum could be counted, including when
    # nothing is hidden: a comparison that switches itself off is a check that
    # stops checking.
    if not names:
        problems.append('sections: could not count SettingsSectionId, so the visible count '
                        'was not checked')
    elif visible_ids and sec['visible_count'] != len(visible_ids):
        problems.append('sections: manifest says %d visible, the tree gives %d '
                        '(%d declared, %d hidden by product, %d only on a platform with no '
                        'build target)'
                        % (sec['visible_count'], len(visible_ids), len(names), len(hidden),
                           len(on_desktop - visible_ids) + 0))
    covered_ids = set()
    for row in sec.get('covered', []):
        if row['id'] not in visible_ids:
            problems.append('section %s: not a visible SettingsSectionId in this tree - a row '
                            'that names no section cannot count as one' % row['id'])
        elif row['id'] in covered_ids:
            problems.append('section %s: two covered rows for one section - the count is of '
                            'sections, not rows' % row['id'])
        else:
            covered_ids.add(row['id'])
        tf = os.path.join(ROOT, row['test_file'])
        if os.path.exists(tf) and ('// e2e-section: %s' % row['id']) not in read(tf):
            problems.append('section %s: %s carries no "// e2e-section: %s" marker, so nobody '
                            'declared an assertion for it' % (row['id'], row['test_file'], row['id']))
    paths = router_paths(problems)
    row_paths = {s['route'] for s in surfaces if s.get('route')}
    allow = {r['path']: r for r in m.get('unrouted_paths', [])}
    unrouted = [p for p in paths if p not in row_paths and p not in allow]
    # The manifest is the allowlist: every route the router declares is either a
    # surface row or an unrouted_paths entry that says why it is not one. A new
    # route with neither fails the run instead of printing a line nobody reads.
    for p in unrouted:
        problems.append('router path with no manifest row: %s - add a surface row, or an '
                        'unrouted_paths entry saying why it has none' % p)
    for p, r in allow.items():
        if p not in paths:
            problems.append('unrouted_paths: %s is listed but the router no longer declares it' % p)
        if not (r.get('note') or '').strip():
            problems.append('unrouted_paths %s: no note - say why it has no surface row' % p)
        if r.get('status') == 'known_unrouted' and not falls_through(router_src, p):
            problems.append('unrouted_paths %s: the row says it still falls through to a '
                            'placeholder, and the route no longer does - give it a surface row' % p)
    panes = pane_kinds(problems)
    if panes and m['panes'].get('count'):
        if panes != m['panes']['count']:
            problems.append('panes: manifest says %d kinds with real content, the tree says %d'
                            % (m['panes']['count'], panes))
    for row in sec.get('render_only', []):
        tf = os.path.join(ROOT, row['test_file'])
        if not os.path.exists(tf):
            problems.append('section %s: test_file missing: %s' % (row['id'], row['test_file']))
        elif row['test_name'] not in read(tf):
            problems.append('section %s: test name not found in %s: %s'
                            % (row['id'], row['test_file'], row['test_name']))

    by_status = {}
    for s in surfaces:
        by_status.setdefault(s['status'], []).append(s)
    covered = by_status.get('covered', [])
    mode_a = [s for s in covered
              if any(ev['mode'] == 'A' for ev in s.get('evidence', []))]
    mode_b = [s for s in covered if s not in mode_a]
    total = len(surfaces)
    n = len(covered)

    visible_sections = len(visible_ids) if visible_ids else sec['visible_count']
    sec_covered = len(covered_ids)
    citations = sum(len(s.get('evidence', [])) for s in surfaces) + len(sec.get('render_only', []))

    result = {
        'tree': git_sha(),
        'screens': {'total': total, 'covered': n,
                    'through_router': len(mode_a), 'at_surface_boundary': len(mode_b),
                    'partial': len(by_status.get('partial', [])),
                    'render_only': len(by_status.get('render_only', [])),
                    'untested': len(by_status.get('untested', [])),
                    'sentence': '%d of %d screens and pages have an end-to-end assertion' % (n, total)},
        'settings_sections': {'visible': visible_sections, 'covered': sec_covered,
                              'sentence': '%d of %d visible settings sections have an end-to-end assertion'
                                          % (sec_covered, visible_sections)},
        'panes': {'counted': m['panes']['counted']},
        'router_paths_without_row': unrouted,
        'citations': citations,
        'stale': problems,
    }

    if args.json:
        print(json.dumps(result, indent=2))
        return 1 if problems else 0

    # One line first, because this is the line that gets quoted: the count that
    # only rises, the total it rises against, and how many of them are through
    # the router rather than at the surface's own boundary.
    print('%d of %d screens covered end to end, %d of them through the router '
          '(tree %s)' % (n, total, len(mode_a), result['tree']))
    for label, key in (('partial: hub traffic asserted, screen never mounted', 'partial'),
                       ('render-only: mounted, nothing leaves the widget', 'render_only'),
                       ('untested', 'untested')):
        rows = by_status.get(key, [])
        if rows:
            print('  %-52s %d  %s' % (label, len(rows), ', '.join(r['id'] for r in rows)))
    print()
    print('%d of %d visible settings sections have an end-to-end assertion'
          % (sec_covered, visible_sections))
    print('  counted by section id, not by row, and the marker in the test file is what a row '
          'has to carry')
    print('  a marker says someone declared an assertion; it cannot show the assertion bites. '
          'The mutation pass in the cited test file is that evidence, not this line.')
    # Both halves of the excluded set are printed, so a denominator that
    # shrinks says so: hiding a section to raise the percentage is visible in
    # this job's own log instead of silent.
    if hidden:
        print('  excluded, hidden by hiddenSettingsSections (%d): %s'
              % (len(hidden), ', '.join(sorted(hidden))))
    everywhere = on_phone | on_desktop
    not_built = sorted(everywhere - visible_ids)
    if not_built:
        print('  excluded, kept only on a platform this app has no build target for (%d): %s'
              % (len(not_built), ', '.join(not_built)))
    if desktop_only:
        print('  (of the counted, %d need a desktop host: %s)'
              % (len(desktop_only), ', '.join(desktop_only)))
    if sec.get('render_only'):
        print('  render-only: %s' % ', '.join(r['id'] for r in sec['render_only']))
    print()
    if unrouted:
        print('router paths with no manifest row: %s' % ', '.join(unrouted))
    print()
    print('side pane tabs: %d kinds with real content, not counted in this pass'
          % (panes or m['panes'].get('count') or 0))

    if args.verbose:
        print()
        for s in surfaces:
            print('  %-16s %-12s %s' % (s['id'], s['status'],
                                        s.get('route') or s['kind']))
            for ev in s.get('evidence', []):
                print('      %-4s %s :: %s' % (ev['mode'], ev['test_file'], ev['test_name']))

    print()
    if problems:
        print('%d stale citation(s) - the manifest no longer matches the tree:' % len(problems))
        for p in problems:
            print('  ' + p)
        return 1
    print('verified: %d citations resolve in this tree' % citations)
    return 0


if __name__ == '__main__':
    sys.exit(main())
