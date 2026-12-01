#!/usr/bin/env python3
"""One-off generator: fixed '{count} <noun>' ARB keys -> ICU plurals (same ARB key). Writes into tools/extras.json plural_inplace.
Run from /downloads/i18n after build/ exists. Arabic is machine drafted (native review)."""
import json,re
e=json.load(open('reev_l10n/lib/l10n/app_en.arb')); a=json.load(open('reev_l10n/lib/l10n/app_ar.arb'))
km=json.load(open('build/key-map.json')); inv={v:k for k,v in km.items()}
ex=json.load(open('tools/extras.json'))
C='{c}'
def N(one,two,few,many,zero): return (one,two,few,many,zero)
NO={
'sess':N('جلسة واحدة','جلستان','{c} جلسات','{c} جلسة','لا جلسات'),
'file':N('ملف واحد','ملفان','{c} ملفات','{c} ملفًا','لا ملفات'),
'item':N('عنصر واحد','عنصران','{c} عناصر','{c} عنصرًا','لا عناصر'),
'plugin':N('إضافة واحدة','إضافتان','{c} إضافات','{c} إضافة','لا إضافات'),
'skill':N('مهارة واحدة','مهارتان','{c} مهارات','{c} مهارة','لا مهارات'),
'phase':N('مرحلة واحدة','مرحلتان','{c} مراحل','{c} مرحلة','لا مراحل'),
'question':N('سؤال واحد','سؤالان','{c} أسئلة','{c} سؤالًا','لا أسئلة'),
'hole':N('فجوة واحدة','فجوتان','{c} فجوات','{c} فجوة','لا فجوات'),
'task':N('مهمة واحدة','مهمتان','{c} مهام','{c} مهمة','لا مهام'),
'window':N('نافذة واحدة','نافذتان','{c} نوافذ','{c} نافذة','لا نوافذ'),
'msg':N('رسالة واحدة','رسالتان','{c} رسائل','{c} رسالة','لا رسائل'),
'attach_after':None,
}
# (ck, var, en_plural_phrase, en_singular_phrase, ar_old_or_None, forms_or_noun)
S=[
('archivesCount','count','sessions','session',None,'sess'),
('archivesDeleteTitle','count','archived sessions','archived session','{count} جلسة مؤرشفة',('جلسة مؤرشفة واحدة','جلستين مؤرشفتين','{c} جلسات مؤرشفة','{c} جلسة مؤرشفة',None)),
('chatSelectionsMixedCount','count','selections','selection','{count} تحديدات',('تحديد واحد','تحديدان','{c} تحديدات','{c} تحديدًا','لا تحديدات')),
('botsTopicCoverage','count','discussion messages archived','discussion message archived','{count} رسالة نقاش',('رسالة نقاش واحدة','رسالتي نقاش','{c} رسائل نقاش','{c} رسالة نقاش',None)),
('botsTopicGap','count','discussion messages archived','discussion message archived','{count} رسالة نقاش',('رسالة نقاش واحدة','رسالتي نقاش','{c} رسائل نقاش','{c} رسالة نقاش',None)),
('conversationShareRangeExceeded','count','rows over limit','row over limit','{count} صف فوق الحد',('صف واحد فوق الحد','صفان فوق الحد','{c} صفوف فوق الحد','{c} صفًا فوق الحد','لا صفوف فوق الحد')),
('taskListArchivedTaskCount','count','archived tasks','archived task','{count} مهمة مؤرشفة',('مهمة مؤرشفة واحدة','مهمتان مؤرشفتان','{c} مهام مؤرشفة','{c} مهمة مؤرشفة','لا مهام مؤرشفة')),
('taskListDeleteAllArchivedTitle','count','archived tasks','archived task','{count} مهمة مؤرشفة',('مهمة مؤرشفة واحدة','مهمتين مؤرشفتين','{c} مهام مؤرشفة','{c} مهمة مؤرشفة',None)),
('botsAllowedWorkspacesSelectedDescription','count','selected projects','selected project','{count} مشاريع محددة',('مشروع واحد محدد','مشروعين محددين','{c} مشاريع محددة','{c} مشروعًا محددًا',None)),
('botsUserCount','count','users','user','{count} مستخدمين',('مستخدم واحد','مستخدمان','{c} مستخدمين','{c} مستخدمًا','لا مستخدمين')),
('workflowDirectoryTruncated','count','most recent runs','most recent run','أحدث {count} تشغيلات',('أحدث تشغيل','أحدث تشغيلين','أحدث {c} تشغيلات','أحدث {c} تشغيلًا',None)),
('chatSelectionsCount','count','conversation selections','conversation selection','{count} تحديدات من المحادثة',('تحديد واحد من المحادثة','تحديدان من المحادثة','{c} تحديدات من المحادثة','{c} تحديدًا من المحادثة','لا تحديدات من المحادثة')),
('modelTrajectorySummaryCalls','count','calls','call','{count} استدعاءات',('استدعاء واحد','استدعاءان','{c} استدعاءات','{c} استدعاءً','لا استدعاءات')),
('treemappingDetailDirectoryFiles','count','files','file',None,'file'),
('gitActionMenuCommitDialogChangesValue','count','files','file',None,'file'),
('gitBranchSwitcherCommitDialogChangesValue','count','files','file',None,'file'),
('gitBranchSwitcherCurrentDirty','count','files','file',None,'file'),
('resourceManagerStorageFilesCount','count','files','file',None,'file'),
('chatToolCallEditMultipleFiles','count','files','file',None,'file'),
('chatToolCallWorkflowScriptResultFiles','count','files','file',None,'file'),
('gitBranchSwitcherErrorMoreFiles','count','more files','more file','و{count} ملفات أخرى',('وملف آخر','وملفان آخران','و{c} ملفات أخرى','و{c} ملفًا آخر',None)),
('diffPreviewTruncatedLines','count','lines omitted','line omitted','حُذف {count} أسطر',('حُذف سطر واحد','حُذف سطران','حُذف {c} أسطر','حُذف {c} سطرًا',None)),
('gitGraphMetricMerges','count','merges','merge','{count} عمليات دمج',('عملية دمج واحدة','عمليتا دمج','{c} عمليات دمج','{c} عملية دمج','لا عمليات دمج')),
('gitGraphMetricRefs','count','refs','ref','{count} مراجع',('مرجع واحد','مرجعان','{c} مراجع','{c} مرجعًا','لا مراجع')),
('chatCodeCommentCardsExpandAll','count','comments','comment','{count} تعليقات',('تعليق واحد','تعليقين','{c} تعليقات','{c} تعليقًا',None)),
('taskSearchExpandMoreSnippets','count','more snippets','more snippet','{count} مقتطفات أخرى',('مقتطف آخر','مقتطفين آخرين','{c} مقتطفات أخرى','{c} مقتطفًا آخر',None)),
('taskTimelineDaysAgo','days','days ago','day ago','منذ {days} أيام',('منذ يوم واحد','منذ يومين','منذ {c} أيام','منذ {c} يومًا',None)),
('settingsMigrationCandidatesCount','count','candidates','candidate','{count} مرشحة',('مرشحة واحدة','مرشحتان','{c} مرشحات','{c} مرشحة','لا مرشحات')),
('resourceManagerStorageLegendMore','count','other categories','other category','{count} فئات أخرى',('فئة أخرى واحدة','فئتان أخريان','{c} فئات أخرى','{c} فئة أخرى',None)),
('resourceManagerStorageErrors','count','directories could not be read','directory could not be read','تعذّرت قراءة {count} أدلة',('تعذّرت قراءة دليل واحد','تعذّرت قراءة دليلين','تعذّرت قراءة {c} أدلة','تعذّرت قراءة {c} دليلًا',None)),
('resourceManagerStorageMoreEntries','count','more items','more item','{count} عناصر أخرى',('عنصر واحد آخر','عنصران آخران','{c} عناصر أخرى','{c} عنصرًا آخر',None)),
('resourceManagerStorageCleanPartial','count','items could not be deleted','item could not be deleted','وتعذّر حذف {count} عناصر',('وتعذّر حذف عنصر واحد','وتعذّر حذف عنصرين','وتعذّر حذف {c} عناصر','وتعذّر حذف {c} عنصرًا',None)),
('settingsMcpServersImportSummary','count','importable MCP servers','importable MCP server','عُثر على {count} خوادم MCP قابلة للاستيراد',('عُثر على خادم MCP واحد قابل للاستيراد','عُثر على خادمي MCP قابلين للاستيراد','عُثر على {c} خوادم MCP قابلة للاستيراد','عُثر على {c} خادم MCP قابلًا للاستيراد',None)),
('settingsMcpServersImportItemCount','count','MCP servers','MCP server','{count} خوادم MCP',('خادم MCP واحد','خادما MCP','{c} خوادم MCP','{c} خادم MCP','لا خوادم MCP')),
('settingsModelProviderCodingPlanEnterpriseSeatCountValue','count','seats','seat','{count} مقاعد',('مقعد واحد','مقعدان','{c} مقاعد','{c} مقعدًا','لا مقاعد')),
('settingsModelProviderModelsCount','count','models','model','{count} نماذج',('نموذج واحد','نموذجان','{c} نماذج','{c} نموذجًا','لا نماذج')),
('codingPlanQuotaResetOpenDialog','count','reset quotas','reset quota','{count} إعادة ضبط للحصة',('إعادة ضبط واحدة للحصة','إعادتي ضبط للحصة','{c} إعادات ضبط للحصة','{c} إعادة ضبط للحصة',None)),
('settingsSkillsImportSummary','count','importable skills','importable skill','عُثر على {count} مهارات قابلة للاستيراد',('عُثر على مهارة واحدة قابلة للاستيراد','عُثر على مهارتين قابلتين للاستيراد','عُثر على {c} مهارات قابلة للاستيراد','عُثر على {c} مهارة قابلة للاستيراد',None)),
('settingsSkillsImportSkillCount','count','skills','skill',None,'skill'),
('settingsSkillsImportItemCount','count','skills','skill',None,'skill'),
('settingsPluginsStoreSourcesPluginCount','count','plugins','plugin',None,'plugin'),
('settingsPluginsMarketplacesPlugins','count','plugins','plugin',None,'plugin'),
('settingsPluginsMarketplaceGroupCount','count','plugins','plugin',None,'plugin'),
('settingsPluginsImportItemCount','count','plugins','plugin',None,'plugin'),
('settingsPluginsMarketplacesCount','count','marketplaces','marketplace','{count} متاجر',('متجر واحد','متجران','{c} متاجر','{c} متجرًا','لا متاجر')),
('settingsPluginsMarketplaceSearchResults','count','matching plugins','matching plugin','{count} إضافات مطابقة',('إضافة مطابقة واحدة','إضافتان مطابقتان','{c} إضافات مطابقة','{c} إضافة مطابقة','لا إضافات مطابقة')),
('settingsPluginsDetailItems','count','items','item',None,'item'),
('settingsSyncUnitItemCount','count','items','item',None,'item'),
('chatToolCallWorkflowRunArtifactsPresetItems','count','items','item',None,'item'),
('settingsPluginsImportSummary','count','importable plugins','importable plugin','عُثر على {count} إضافات قابلة للاستيراد',('عُثر على إضافة واحدة قابلة للاستيراد','عُثر على إضافتين قابلتين للاستيراد','عُثر على {c} إضافات قابلة للاستيراد','عُثر على {c} إضافة قابلة للاستيراد',None)),
('settingsCommandsImportSummary','count','importable commands','importable command','عُثر على {count} أوامر قابلة للاستيراد',('عُثر على أمر واحد قابل للاستيراد','عُثر على أمرين قابلين للاستيراد','عُثر على {c} أوامر قابلة للاستيراد','عُثر على {c} أمرًا قابلًا للاستيراد',None)),
('settingsCommandsImportItemCount','count','commands','command','{count} أوامر',('أمر واحد','أمران','{c} أوامر','{c} أمرًا','لا أوامر')),
('settingsSyncUnitCategoryCount','count','categories','category','{count} فئات',('فئة واحدة','فئتان','{c} فئات','{c} فئة','لا فئات')),
('onboardingFooterSelection','count','items selected','item selected','تم تحديد {count} عنصر',('تم تحديد عنصر واحد','تم تحديد عنصرين','تم تحديد {c} عناصر','تم تحديد {c} عنصرًا',None)),
('chatQueueSendConfirmDescription','count','previously queued messages','previously queued message','مسح {count} رسائل الموجودة في الطابور سابقًا',('مسح الرسالة الموجودة في الطابور سابقًا','مسح الرسالتين الموجودتين في الطابور سابقًا','مسح {c} رسائل موجودة في الطابور سابقًا','مسح {c} رسالة موجودة في الطابور سابقًا',None)),
('chatReasoningDurationSeconds','seconds','seconds','second','{seconds} ثانية',('ثانية واحدة','ثانيتان','{c} ثوانٍ','{c} ثانية','لا ثوانٍ')),
('chatToolCallWorkflowGraphCardTasks','count','tasks','task',None,'task'),
('chatToolCallWorkflowGraphCardReads','count','reads','read','{count} قراءات',('قراءة واحدة','قراءتان','{c} قراءات','{c} قراءة','لا قراءات')),
('chatToolCallWorkflowTimelineRounds','count','times','time','تمت زيارته {count} مرات',('تمت زيارته مرة واحدة','تمت زيارته مرتين','تمت زيارته {c} مرات','تمت زيارته {c} مرة',None)),
]
for ck in ('chatToolCallWorkflowTimelineRosterMoreTitle','chatToolCallWorkflowTimelineRosterDoorList','chatToolCallWorkflowTimelineRosterDoorFold'):
    S.append((ck,'count','more subagents','more subagent','{count} وكلاء فرعيين آخرين',('وكيل فرعي آخر','وكيلان فرعيان آخران','{c} وكلاء فرعيين آخرين','{c} وكيلًا فرعيًا آخر',None)))
for ck in ('chatToolCallWorkflowCardPhases','chatToolCallWorkflowHolePhasesAdded'): S.append((ck,'count','phases','phase',None,'phase'))
S+=[
('chatToolCallWorkflowCardAgents','count','agents','agent','{count} وكلاء',('وكيل واحد','وكيلان','{c} وكلاء','{c} وكيلًا','لا وكلاء')),
('chatToolCallWorkflowCardAgentsWorking','count','agents working','agent working','{count} وكلاء يعملون',('وكيل واحد يعمل','وكيلان يعملان','{c} وكلاء يعملون','{c} وكيلًا يعمل',None)),
('chatToolCallWorkflowCardRounds','count','rounds','round','{count} جولات',('جولة واحدة','جولتان','{c} جولات','{c} جولة','لا جولات')),
('chatToolCallWorkflowCardArtifacts','count','artifacts','artifact','{count} نواتج',('ناتج واحد','ناتجان','{c} نواتج','{c} ناتجًا','لا نواتج')),
('chatToolCallWorkflowDigestQuestions','count','questions','question',None,'question'),
('chatAskQuestionQuestionsCount','count','questions','question',None,'question'),
('chatToolCallWorkflowDigestHoles','count','holes to fill','hole to fill','{count} فجوات للملء',('فجوة واحدة للملء','فجوتان للملء','{c} فجوات للملء','{c} فجوة للملء','لا فجوات للملء')),
('chatToolCallWorkflowCardHoles','count','holes','hole',None,'hole'),
('chatToolCallWorkflowGetRunRunningNodes','count','running nodes','running node','{count} عقد قيد التشغيل',('عقدة واحدة قيد التشغيل','عقدتان قيد التشغيل','{c} عقد قيد التشغيل','{c} عقدة قيد التشغيل','لا عقد قيد التشغيل')),
('chatToolCallWorkflowScriptListTruncated','count','steps are shown','step is shown','تُعرض أول {count} خطوات فقط',('تُعرض أول خطوة فقط','تُعرض أول خطوتين فقط','تُعرض أول {c} خطوات فقط','تُعرض أول {c} خطوة فقط',None)),
('chatToolCallWorkflowScriptResultMatches','count','matches','match','{count} تطابقات',('تطابق واحد','تطابقان','{c} تطابقات','{c} تطابقًا','لا تطابقات')),
('chatToolCallWorkflowScriptResultLines','count','lines','line','{count} أسطر',('سطر واحد','سطران','{c} أسطر','{c} سطرًا','لا أسطر')),
('chatToolCallAgentOutputHiddenRows','count','earlier rows omitted','earlier row omitted','حُذف {count} صفوف سابقة',('حُذف صف سابق واحد','حُذف صفان سابقان','حُذف {c} صفوف سابقة','حُذف {c} صفًا سابقًا',None)),
('chatAttachmentsMaxFiles','count','attachments','attachment','{count} مرفقات كحد أقصى',('مرفق واحد كحد أقصى','مرفقين كحد أقصى','{c} مرفقات كحد أقصى','{c} مرفقًا كحد أقصى',None)),
('feedbackSupplementAttachmentLimit','count','attachments','attachment','حتى {count} مرفقات',('حتى مرفق واحد','حتى مرفقين','حتى {c} مرفقات','حتى {c} مرفقًا',None)),
('feedbackSubmitScreenshotLimit','count','screenshots','screenshot','حتى {count} لقطات شاشة',('حتى لقطة شاشة واحدة','حتى لقطتي شاشة','حتى {c} لقطات شاشة','حتى {c} لقطة شاشة',None)),
('chatAttachmentsTopicHistory','count','messages','message',None,'msg'),
('chatMentionCategoryResults','count','matches','match','{count} نتائج مطابقة',('نتيجة مطابقة واحدة','نتيجتان مطابقتان','{c} نتائج مطابقة','{c} نتيجة مطابقة','لا نتائج مطابقة')),
('chatMentionWhiteboardsStrokeCount','count','strokes','stroke','{count} ضربات',('ضربة واحدة','ضربتان','{c} ضربات','{c} ضربة','لا ضربات')),
('chatPermissionWorkflowMaxConcurrency','count','subagents at once','subagent at once','{count} وكلاء فرعيين كحد أقصى في الوقت نفسه',('وكيل فرعي واحد كحد أقصى في الوقت نفسه','وكيلين فرعيين كحد أقصى في الوقت نفسه','{c} وكلاء فرعيين كحد أقصى في الوقت نفسه','{c} وكيلًا فرعيًا كحد أقصى في الوقت نفسه',None)),
('chatPermissionWorkflowSaveArgsShowAll','count','arguments','argument','عرض كل المعاملات ({count})',('عرض المعامل الواحد','عرض المعاملين','عرض كل المعاملات ({c})','عرض كل المعاملات ({c})',None)),
('resourceManagerProcessCount','count','processes','process','{count} عمليات',('عملية واحدة','عمليتان','{c} عمليات','{c} عملية','لا عمليات')),
('resourceManagerNetworkCount','count','requests','request','{count} طلبات',('طلب واحد','طلبان','{c} طلبات','{c} طلبًا','لا طلبات')),
('taskListWorkflowRunLiveCount','count','workflows running','workflow running','{count} من مسارات العمل قيد التشغيل',('مسار عمل واحد قيد التشغيل','مساران للعمل قيد التشغيل','{c} مسارات عمل قيد التشغيل','{c} مسار عمل قيد التشغيل',None)),
('automationsErrorCreateLimit','limit','scheduled tasks','scheduled task','ما يصل إلى {limit} مهام مجدولة',('ما يصل إلى مهمة مجدولة واحدة','ما يصل إلى مهمتين مجدولتين','ما يصل إلى {c} مهام مجدولة','ما يصل إلى {c} مهمة مجدولة',None)),
('automationsRunCount','count','times','time','شُغّلت {count} مرات',('شُغّلت مرة واحدة','شُغّلت مرتين','شُغّلت {c} مرات','شُغّلت {c} مرة',None)),
('chatToolCallCuaListWindowsCount','count','windows','window',None,'window'),
('chatToolCallCuaDetailsWindowsFound','count','windows','window','{count} نوافذ',('نافذة واحدة','نافذتين','{c} نوافذ','{c} نافذة',None)),
('chatToolCallCuaDetailsTyped','count','characters','character','{count} حرفًا',('حرف واحد','حرفان','{c} أحرف','{c} حرفًا',None)),
('chatToolCallCuaDetailsAppsFound','count','running apps','running app','{count} تطبيقات عاملة',('تطبيق عامل واحد','تطبيقين عاملين','{c} تطبيقات عاملة','{c} تطبيقًا عاملًا',None)),
('settingsUsageDailyChartDescription','days','days','day','{days} يومًا',('يوم واحد','يومين','{c} أيام','{c} يومًا',None)),
]
ISO='\u2068\u2069'
done=[]
for ck,var,enpl,ensg,old,spec in S:
    key=inv[ck]; ev=e[ck].replace("''","'"); av=re.sub('['+ISO+']','',a[ck]).replace("''","'")
    assert '{'+var+'}' in ev and 'plural,' not in ev,(ck,ev)
    pat='{%s} %s'%(var,enpl)
    if enpl=='times' or enpl=='days ago':
        pass
    assert pat in ev,(ck,pat,ev)
    en1=ev.replace(pat,'{count} '+ensg); eno=ev.replace(pat,'{count} '+enpl)
    en1=en1.replace('{%s}'%var,'{count}') if var!='count' else en1
    eno=eno.replace('{%s}'%var,'{count}') if var!='count' else eno
    if isinstance(spec,str):
        one,two,few,many,zero=NO[spec]
        cands=[few.replace('{c}','{%s}'%var),many.replace('{c}','{%s}'%var)]
        o=[c for c in cands if c in av]; assert o,(ck,av,cands); old=o[0]
    else:
        one,two,few,many,zero=spec[:5] if len(spec)==5 else None
    if old.startswith('و') and av.find(old)<0 and ' '+old in av: pass
    assert av.count(old)==1,(ck,old,av)
    pre,post=av.split(old)
    pure=(pre+post).strip()==''
    if zero is None or not pure: zero=many
    forms=dict(zero=zero,one=one,two=two,few=few,many=many,other=many)
    ar={c:(pre+f+post).replace('{%s}'%var,'{count}').replace('{c}','{count}') for c,f in forms.items()}
    ex['plural_inplace'][key]={'one':en1,'other':eno,'ar':ar}
    done.append(ck)
json.dump(ex,open('tools/extras.json','w'),ensure_ascii=False,indent=1)
print(len(done),'converted')
