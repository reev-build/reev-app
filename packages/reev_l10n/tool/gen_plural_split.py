#!/usr/bin/env python3
"""Two-count keys -> one ICU plural (the governed noun) or composition template + plural parts. Writes tools/extras.json (plural_inplace, plural, overrides)."""
import json
ex=json.load(open('tools/extras.json')); ex.setdefault('overrides',{})
Z=('zero','one','two','few','many','other')
def six(pre,f,post,zero_label=None):
    one,two,few,many=f
    d={'zero':many,'one':one,'two':two,'few':few,'many':many,'other':many}
    return {c:(pre+d[c]+post).replace('{c}','{count}') for c in Z}
MSG=('رسالة واحدة','رسالتان','{c} رسائل','{c} رسالة')
TOOL=('أداة واحدة','أداتان','{c} أدوات','{c} أداة')
STEP=('خطوة واحدة','خطوتان','{c} خطوات','{c} خطوة')
def PI(key,en_pre,en1,enN,en_post,ar):
    ex['plural_inplace'][key]={'one':en_pre+'{count} '+en1+en_post,'other':en_pre+'{count} '+enN+en_post,'ar':ar}
# heatmap cells: plural on the message/tool count, tokens fixed
for key,pre_en,pre_ar in [('heatmapCell','{date}\n','{date}\n'),('heatmapWeeklyCell','{date} week\n','أسبوع {date}\n'),('heatmapCumulativeCell','Through {date} week cumulative\n','تراكمي حتى أسبوع {date}\n')]:
    PI('settings.usage.'+key,pre_en+'{tokens} tokens · ','message','messages','',six(pre_ar+'{tokens} رمز · ',MSG,''))
for key,pre_en,pre_ar in [('heatmapToolCell','{date}\n','{date}\n'),('heatmapWeeklyToolCell','{date} week\n','أسبوع {date}\n'),('heatmapCumulativeToolCell','Through {date} week cumulative\n','تراكمي حتى أسبوع {date}\n')]:
    PI('settings.usage.'+key,pre_en+'{tokens} tokens · ','tool','tools','',six(pre_ar+'{tokens} رمز · ',TOOL,''))
PI('chat.toolCall.workflow.run.usage.value','{tokens} tokens · ','step','steps','',six('{tokens} رمز · ',STEP,''))
# footer summaries: plural on total, enabled is an invariant number + adjective
PI('settings.skills.footerSummary','','skill','skills',' · {enabled} enabled',six('',('مهارة واحدة','مهارتان','{c} مهارات','{c} مهارة'),' · {enabled} مفعّلة'))
PI('settings.subagents.footerSummary','','subagent','subagents',' · {enabled} enabled',six('',('وكيل فرعي واحد','وكيلان فرعيان','{c} وكلاء فرعيين','{c} وكيلًا فرعيًا'),' · {enabled} مفعّلين'))
PI('settings.plugins.footerSummary','','plugin','plugins',' · {enabled} enabled',six('',('إضافة واحدة','إضافتان','{c} إضافات','{c} إضافة'),' · {enabled} مفعّلة'))
# "X / N noun": the governing number is the total (renamed to count)
PI('quickPick.find.results','{current} / ','result','results','',six('{current} / {c} ',('نتيجة','نتيجة','نتائج','نتيجة'),'').__class__({c:v.replace('{count} ','{count} ') for c,v in six('{current} / ',('{c} نتيجة','{c} نتيجة','{c} نتائج','{c} نتيجة'),'').items()}))
PI('chat.message.toolSlice.notice','Showing {shown} / ','tool call','tool calls','.',six('عرض {shown} / ',('{c} من استدعاء أداة','{c} من استدعاءات الأدوات','{c} من استدعاءات الأدوات','{c} من استدعاءات الأدوات'),'.'))
PI('chat.toolCall.workflow.card.steps','{done}/','step','steps','',six('{done}/',('{c} خطوة','{c} خطوتين','{c} خطوات','{c} خطوة'),''))
PI('chat.toolCall.workflow.run.truncated','Details shown for {shown} of ','step','steps','',six('تُعرض التفاصيل لـ {shown} من ',('{c} خطوة','{c} خطوتين','{c} خطوات','{c} خطوة'),''))
# git graph: composition template + two plural parts (gen-l10n allows one plural per message)
ex['overrides']['gitGraph.subtitle']={'en':'{commits} across {lanes}','ar':'{commits} عبر {lanes}'}
ex['overrides']['gitGraph.subtitle.hasMore']={'en':'{commits} across {lanes}','ar':'{commits} عبر {lanes}'}
def PL(base,one,other,f): ex['plural'][base]={'one':one,'other':other,'ar':{c:(f[0] if c=='one' else f[1] if c=='two' else f[2] if c=='few' else f[3]).replace('{c}','{count}') for c in Z}}
PL('gitGraph.subtitleCommits','{count} commit','{count} commits',('إيداع واحد','إيداعان','{c} إيداعات','{c} إيداعًا'))
PL('gitGraph.subtitleLatestCommits','Latest {count} commit','Latest {count} commits',('أحدث إيداع','أحدث إيداعين','أحدث {c} إيداعات','أحدث {c} إيداعًا'))
PL('gitGraph.subtitleLanes','{count} lane','{count} lanes',('مسار واحد','مساران','{c} مسارات','{c} مسارًا'))
for k in ('zero',):
    for b in ('gitGraph.subtitleCommits','gitGraph.subtitleLatestCommits','gitGraph.subtitleLanes'): ex['plural'][b]['ar']['zero']=ex['plural'][b]['ar']['other']
json.dump(ex,open('tools/extras.json','w'),ensure_ascii=False,indent=1)
print(len(ex['plural_inplace']),len(ex['plural']),len(ex['overrides']))
