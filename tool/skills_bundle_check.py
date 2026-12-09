"""Internal-consistency guard for the builtin skills bundle.

backend/assets/builtin_skills is hand-maintained: index.json, the skill
directories and the files inside them are edited by people, and nothing else
compares them. This guard checks that they agree.

Counts are stated in the shape the guard checks: index entries against
directories, and files in total.

__init__.py is exempt from the no-empty-file rule by name, because it is an
empty Python package marker and an empty one is correct. SKILL.md is NOT
exempt: a skill that is indexed, ships to a device and contains nothing is the
failure this guard exists for.
"""
import json, os, sys

root = sys.argv[1] if len(sys.argv) > 1 else 'backend/assets/builtin_skills'
EXEMPT_EMPTY = {'__init__.py'}

index = json.load(open(f'{root}/index.json'))
ids = [s['id'] for s in index['skills']]
dirs = sorted(d for d in os.listdir(root) if os.path.isdir(f'{root}/{d}'))
files = []
for dp, dn, fn in os.walk(root):
    for f in fn:
        files.append(os.path.join(dp, f))

errs = []
for i in sorted({i for i in ids if ids.count(i) > 1}):
    errs.append(f'index.json lists {i} more than once')
for i in sorted(set(ids) - set(dirs)):
    errs.append(f'index.json lists {i} but {root}/{i}/ does not exist')
for d in sorted(set(dirs) - set(ids)):
    errs.append(f'{root}/{d}/ is a directory with no entry in index.json')
if len(set(ids)) != len(dirs):
    errs.append(f'{len(set(ids))} index entries for {len(dirs)} directories')

for i in sorted(set(ids) & set(dirs)):
    p = f'{root}/{i}/SKILL.md'
    if not os.path.isfile(p):
        errs.append(f'{p} is missing')
    elif os.path.getsize(p) == 0:
        errs.append(f'SKILL.md for {i} is empty: {p} (a skill that ships with no instructions)')

covered = {f'{root}/{i}/SKILL.md' for i in set(ids) & set(dirs)}
for p in files:
    if os.path.basename(p) in EXEMPT_EMPTY or p in covered:
        continue
    if os.path.getsize(p) == 0:
        errs.append(f'{p} is empty')

if errs:
    print('BUILTIN SKILLS BUNDLE INCONSISTENT. backend/assets/builtin_skills is hand-maintained, '
          'so index.json, the directories and the files inside them must agree.')
    for e in errs:
        print('  ' + e)
    print(f'Checked {len(set(ids))} index entries against {len(dirs)} directories and {len(files)} files. '
          f'__init__.py is exempt from the no-empty-file rule by name (an empty Python package marker); '
          f'SKILL.md is not exempt.')
    sys.exit(1)

print(f'builtin skills bundle consistent: {len(set(ids))} index entries against {len(dirs)} directories, '
      f'{len(files)} files, SKILL.md present and non-empty in every skill, no empty file '
      f'(__init__.py exempt by name).')
