#!/usr/bin/env python3
"""print next N untranslated core keys: ARBkey|english. usage: next_batch.py N [ns,ns,...]"""
import json,sys,glob,csv
import os
G=os.environ.get('GRP','core')
n=int(sys.argv[1]); only=sys.argv[2].split(',') if len(sys.argv)>2 else None
en=json.load(open('build/app_en.arb')); ar=json.load(open('build/app_ar.arb'))
rows=[r for r in csv.DictReader(open('build/todo-translate.csv')) if r['phase']=='wave1' and r['group'] in (G,) and r['key'] not in ar]
if only: rows=[r for r in rows if r['namespace'] in only]
else:
    pri=['sidebar','workspaceSidebar','taskGroup','taskSearch','quickPick','commandCenter','onboarding','occupationOnboarding','login','chat','settings','git','gitGraph']
    rows.sort(key=lambda r:(pri.index(r['namespace']) if r['namespace'] in pri else 50 if r['namespace'] in ('bots','conversationShare') else 20))
for r in rows[:n]: print(r['key'],'|',en[r['key']])
print('REMAINING core untranslated:',len(rows),file=sys.stderr)
