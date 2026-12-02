# Machine-drafted Arabic (MSA) for the core namespaces. NEEDS NATIVE REVIEW. Keys are source (dotted) keys.
# Policy: brand names (Reev, Claude Code) stay Latin; ICU placeholders untouched; Western digits via NumberFormat at call sites.
AR = {
"common.loading":"جارٍ التحميل...","common.listSeparator":"، ","common.generating":"جارٍ الإنشاء...","common.connecting":"جارٍ الاتصال...",
"common.cancel":"إلغاء","common.retry":"إعادة المحاولة","common.close":"إغلاق","common.gotIt":"حسنًا","common.confirm":"تأكيد","common.more":"المزيد",
"common.refresh":"تحديث","common.open":"فتح","common.save":"حفظ","common.saveChanges":"حفظ التغييرات","common.saving":"جارٍ الحفظ...","common.delete":"حذف",
"common.back":"رجوع","common.next":"التالي","common.justNow":"الآن","common.minutesAgo":"منذ {count} د","common.hoursAgo":"منذ {count} س","common.yesterday":"أمس",
"mode.default":"افتراضي","mode.plan":"تخطيط","mode.acceptEdits":"قبول التعديلات",
"mode.label.glm.default":"افتراضي","mode.label.glm.build":"اسأل قبل التغييرات","mode.label.glm.edit":"عدّل تلقائيًا","mode.label.glm.plan":"وضع التخطيط",
"mode.label.glm.guarded":"الوضع المستقل","mode.description.glm.guarded":"اسأل عند وجود مخاطرة","mode.label.glm.twop":"وضع 2P",
"mode.description.glm.twop":"حلّل قاعدة بيانات بعيدة (للقراءة فقط) باستخدام أدوات SQL.","mode.label.glm.yolo":"وصول كامل",
"mode.description.glm.default":"استخدم رسائل التأكيد الافتراضية.","mode.description.glm.build":"اسأل قبل تغيير الملفات.","mode.description.glm.edit":"عدّل الملفات تلقائيًا.",
"mode.description.glm.plan":"خطّط قبل التعديل.","mode.description.glm.yolo":"شغّل مع تأكيدات أقل.",
"appError.title":"واجه التطبيق مشكلة","appError.description":"تم رصد خطأ في الصفحة، فلا داعي لعرض شاشة فارغة. جرّب مرة أخرى أولًا، وأعد تحميل التطبيق إذا استمرت المشكلة.",
"appError.retry":"حاول مرة أخرى","appError.reload":"إعادة تحميل التطبيق","appError.hint":"تم تسجيل تفاصيل التشخيص للمساعدة في التحقيق.","appError.details":"عرض مكدّس المكوّنات",
"appError.unknown":"خطأ غير معروف","appError.sectionTitle":"واجه هذا القسم مشكلة","appError.sectionDescription":"الخطأ محصور في هذا القسم، لذا يمكن لبقية التطبيق متابعة العمل. جرّب هذا القسم مرة أخرى أولًا، وأعد تحميل التطبيق إذا استمرت المشكلة.",
"appError.sectionRetry":"أعد محاولة هذا القسم","appError.sectionHint":"تم تسجيل تفاصيل التشخيص للمساعدة في التحقيق.",
"taskTimeline.today":"اليوم","taskTimeline.yesterday":"أمس","taskTimeline.daysAgo":"منذ {days} أيام","taskTimeline.thisWeek":"هذا الأسبوع","taskTimeline.lastWeek":"الأسبوع الماضي",
"taskTimeline.thisMonth":"هذا الشهر","taskTimeline.lastMonth":"الشهر الماضي","taskTimeline.older":"أقدم",
"confirmDialog.taskDeleteTitle":"حذف هذه المهمة؟","confirmDialog.taskDeleteDescription":"ستتم إزالة المهمة «{taskTitle}» من مساحة العمل هذه ولا يمكن استعادة السجل الحالي.",
"confirmDialog.archivedTaskDeleteTitle":"حذف هذه المهمة المؤرشفة؟","confirmDialog.archivedTaskDeleteDescription":"ستتم إزالة المهام من قائمة المهام والأرشيف.",
"confirmDialog.taskArchiveTitle":"أرشفة هذه المهمة؟","confirmDialog.taskArchiveDescription":"ستنتقل المهمة «{taskTitle}» إلى قائمة الأرشيف ويمكن استعادتها لاحقًا.",
"notification.taskWithTitle":"المهمة: {title}","notification.taskWaiting":"مهمة بانتظار تأكيدك","notification.completed":"اكتملت المهمة","notification.completedBody":"اكتملت المهمة",
"notification.error":"حدث خطأ في المهمة","notification.permissionRequired":"مطلوب تأكيدك","notification.inputRequired":"مطلوب ردّك","notification.planApprovalRequired":"الخطة بانتظار الموافقة",
"notification.planApprovalBody":"راجع الخطة للمتابعة.","notification.command":"الأمر: {command}","notification.file":"الملف: {paths}",
"welcome.title":"مرحبًا بك في Reev","welcome.username":"اسم المستخدم","welcome.password":"كلمة المرور","welcome.login":"تسجيل الدخول","welcome.loggingIn":"جارٍ تسجيل الدخول...","welcome.loginFailed":"فشل تسجيل الدخول",
"terminal.exited":"[انتهت العملية]","terminal.title":"الطرفية","terminal.show":"تبديل الطرفية","terminal.hide":"تبديل الطرفية","terminal.toggle":"تبديل الطرفية","terminal.close":"إغلاق لوحة الطرفية",
"terminal.new":"طرفية جديدة","terminal.closeTab":"إغلاق {title}","terminal.contextMenu.copy":"نسخ","terminal.contextMenu.paste":"لصق",
"taskNav.back":"رجوع","taskNav.forward":"تقدّم","taskNav.noMoreBack":"لا توجد مهام سابقة","taskNav.noMoreForward":"لا توجد مهام تالية",
"archives.nav":"إدارة الأرشيف","archives.title":"الجلسات المؤرشفة","archives.deleteAll":"حذف الكل","archives.search":"بحث في الجلسات المؤرشفة","archives.clearSearch":"مسح البحث",
"archives.sortLabel":"ترتيب حسب","archives.sort.updated":"وقت التحديث","archives.sort.created":"وقت الإنشاء","archives.projectLabel":"المشروع","archives.allProjects":"كل المشاريع",
"archives.unclassified":"غير مصنّف","archives.removedProject":"مشروع محذوف","archives.removed":"محذوف","archives.count":"{count} جلسة","archives.groupActions":"إجراءات الأرشيف لـ {name}",
"archives.delete":"حذف","archives.deleteTask":"حذف «{title}»","archives.unarchive":"إلغاء الأرشفة","archives.unarchiveAll":"إلغاء أرشفة الكل","archives.showMore":"عرض المزيد",
"archives.deleteTitle":"حذف {count} جلسة مؤرشفة؟","archives.deleteDescription":"سيتم حذف الجلسات الواردة في هذا التحديد المؤكد فقط. لا يمكنك استعادتها داخل التطبيق.",
"archives.working":"جارٍ المعالجة…","archives.result":"نجح: {succeeded}؛ فشل: {failed}؛ تم تخطيه بعد التغييرات: {skipped}","archives.loadFailed":"تعذّر تحميل الجلسات المؤرشفة",
"archives.retry":"إعادة المحاولة","archives.loading":"جارٍ تحميل الجلسات المؤرشفة…","archives.empty":"لا توجد جلسات مؤرشفة","archives.noResults":"لا توجد جلسات مؤرشفة مطابقة",
"zcode.unavailable":"وكيل الذكاء الاصطناعي غير متاح","zcode.initFailed":"تعذّر تشغيل وكيل الذكاء الاصطناعي",
"zcode.error.providerBusiness.3007":"رفضت بوابة الأمان الطلب. حاول لاحقًا أو تواصل مع الدعم.",
"zcode.error.modelSuspiciousEmpty":"لم يُرجع النموذج أي محتوى (غالبًا بسبب انتهاء صلاحية الرمز أو مشكلة في الخطة). أرسل مرة أخرى.",
"zcode.error.providerBusiness.1006":"انتهت جلسة تسجيل الدخول. سجّل الدخول مرة أخرى.","zcode.error.providerBusiness.2007":"الخدمة الأساسية غير متاحة مؤقتًا. حاول لاحقًا.",
"zcode.error.providerBusiness.3002":"ترسل الطلبات بسرعة كبيرة. حاول لاحقًا.","zcode.error.providerBusiness.429":"ترسل الطلبات بسرعة كبيرة. حاول لاحقًا.",
"zcode.error.providerBusiness.3001":"معاملات الطلب غير صالحة. تحقق من المدخلات وحاول مرة أخرى.",
"locale.switchLanguage":"تغيير اللغة","connectionHealth.degraded":"الاتصال غير مستقر — تتم إعادة الاتصال تلقائيًا",
"taskList.title":"قائمة المهام","taskList.newThread":"مهمة جديدة","taskList.forkedUntitled":"مهمة جديدة","taskList.noTasks":"لا توجد مهام بعد","taskList.loading":"جارٍ تحميل المهام...",
"taskList.showMore":"عرض المزيد","taskList.showLess":"عرض أقل","taskList.pinnedSection":"المثبّتة","taskList.pin":"تثبيت المهمة","taskList.unpin":"إلغاء تثبيت المهمة","taskList.rename":"إعادة تسمية المهمة",
"taskList.archive":"أرشفة المهمة","taskList.archiveFailed":"تعذّرت أرشفة المهمة","taskList.unarchive":"إلغاء أرشفة المهمة","taskList.renamePlaceholder":"اسم المهمة","taskList.renameFailed":"تعذّرت إعادة تسمية المهمة",
"taskList.pinFailed":"تعذّر تحديث حالة التثبيت","taskList.markAsUnread":"تحديد كغير مقروءة","taskList.markAsUnreadFailed":"تعذّر تحديد المهمة كغير مقروءة","taskList.feedback":"الإبلاغ عن مشكلة",
"taskList.untitled":"مهمة جديدة","taskList.justNow":"الآن","taskList.minutesAgo":"{minutes} د","taskList.hoursAgo":"{hours} س","taskList.daysAgo":"{days} ي","taskList.openSettings":"الإعدادات",
"taskList.permissionTag":"بانتظار الموافقة","taskList.userInputTag":"بانتظار الموافقة","taskList.stopCountdown":"إيقاف المؤقت","taskList.mobileActive":"الهاتف يستخدم هذه المهمة",
"taskList.cronTaskLabel":"مهمة مجدولة","taskList.offPeakTaskLabel":"مهمة وقت الخمول","taskList.archivedTaskCount":"{count} مهمة مؤرشفة","taskList.deleteAllArchived":"حذف كل المهام المؤرشفة",
"taskList.deleteAllArchivedTitle":"حذف {count} مهمة مؤرشفة؟","taskList.deleteAllArchivedBusy":"جارٍ المعالجة…","taskList.deleteAllArchivedResult":"تم حذف {deleted}، وتخطي {skipped}، وفشل {failed}.",
"taskList.workflowRun.moreRuns":"+{count} أخرى","taskList.workflowRun.liveCount":"{count} من مسارات العمل قيد التشغيل",
"startup.global.silent":"جارٍ تشغيل Reev","startup.global.upgrading":"جارٍ ترقية البيانات المحلية","startup.global.initializing":"جارٍ تهيئة البيانات المحلية","startup.global.waiting":"بانتظار تجهيز قاعدة البيانات",
"startup.global.saving":"جارٍ حفظ التحديثات","startup.global.finishing":"جارٍ إنهاء التشغيل","startup.global.starting":"جارٍ تجهيز البيانات المحلية","startup.global.ready":"البيانات المحلية جاهزة",
"startup.global.failed":"فشل تجهيز التشغيل","startup.global.copy":"نسخ التشخيص","startup.global.exit":"خروج","startup.global.copied":"تم النسخ","startup.global.diagnostic":"معرّف التشخيص",
"startup.global.copyFailed":"فشل النسخ. دوّن معرّف التشخيص.",
}
def N(s,d,p,x=""):  # noun forms -> 6 plural categories
    x=(" "+x) if x else ""
    return {"zero":f"{{count}} {s}{x}","one":f"{s} واحد{x}" if False else None,"two":f"{d}{x}","few":f"{{count}} {p}{x}","many":f"{{count}} {s}{x}","other":f"{{count}} {s}{x}"}
def fam(one,s,d,p,x="",fem=False):
    r=N(s,d,p,x); r["one"]=f"{s} {'واحدة' if fem else 'واحد'}{(' '+x) if x else ''}"; r["one"]=r["one"]; return r
AR_PLURALS={
"bots.boundGroups.count":fam(0,"موضوع","موضوعان","مواضيع"),
"settings.resourceGroup.item":fam(0,"عنصر","عنصران","عناصر"),
"chat.codeComments":fam(0,"تعليق","تعليقان","تعليقات"),
"chat.webElements":fam(0,"عنصر ويب","عنصرا ويب","عناصر ويب"),
"chat.pptxElements":fam(0,"عنصر شريحة","عنصرا شريحة","عناصر شرائح"),
"settings.memory.viewer.itemCount":fam(0,"عنصر","عنصران","عناصر"),
"settings.memory.viewer.memoryCount":fam(0,"ذاكرة","ذاكرتان","ذكريات",fem=True),
"chat.toolCall.changesGroup.file":fam(0,"ملف","ملفان","ملفات"),
"chat.toolCall.changesGroup.tool":fam(0,"أداة","أداتان","أدوات",fem=True),
"chat.toolCall.executeGroup.command":fam(0,"أمر","أمران","أوامر"),
"chat.toolCall.workflow.feedback.count":fam(0,"ملاحظة","ملاحظتان","ملاحظات",fem=True),
"chat.toolCall.workflow.list.count":fam(0,"مسار عمل","مساران للعمل","مسارات عمل"),
"chat.toolCall.workflow.models.count":fam(0,"نموذج","نموذجان","نماذج"),
"chat.toolCall.workflow.getRun.phase.rounds":fam(0,"جولة","جولتان","جولات",fem=True),
"chat.toolCall.workflow.getRun.subagent.toolCalls":fam(0,"استدعاء أداة","استدعاءان لأداة","استدعاءات أدوات"),
"chat.toolCall.workflow.getRun.subagent.steps":fam(0,"خطوة","خطوتان","خطوات",fem=True),
"chat.toolCall.workflow.getRun.health.failures":fam(0,"إخفاق متتالٍ","إخفاقان متتاليان","إخفاقات متتالية"),
"chat.toolCall.workflow.getRun.health.cachedSteps":fam(0,"خطوة مخزّنة مؤقتًا","خطوتان مخزّنتان مؤقتًا","خطوات مخزّنة مؤقتًا",fem=True),
"chat.toolCall.workflow.listRuns.count":fam(0,"تشغيل","تشغيلان","عمليات تشغيل"),
"chat.toolCall.cua.group.event":fam(0,"حدث","حدثان","أحداث"),
"chat.toolCall.cua.group.message":fam(0,"رسالة","رسالتان","رسائل",fem=True),
}
# hand-written (do not fit the noun template)
def P(z,o,t,f,m,ot): return {"zero":z,"one":o,"two":t,"few":f,"many":m,"other":ot}
AR_PLURALS["chat.changeSummary.filesChanged"]=P("لم يتغير أي ملف","تغيّر ملف واحد","تغيّر ملفان","تغيّرت {count} ملفات","تغيّر {count} ملفًا","تغيّر {count} ملف")
AR_PLURALS["chat.toolCall.workflow.timeline.roster.unlisted"]=P("لا وكلاء آخرون غير مدرجين","وكيل واحد آخر غير مدرج","وكيلان آخران غير مدرجين","{count} وكلاء آخرين غير مدرجين","{count} وكيلًا آخر غير مدرج","{count} وكيل آخر غير مدرج")
inv=P("لا ملفات تعذّرت قراءتها","تعذّرت قراءة ملف واحد","تعذّرت قراءة ملفين","تعذّرت قراءة {count} ملفات","تعذّرت قراءة {count} ملفًا","تعذّرت قراءة {count} ملف")
AR_PLURALS["chat.toolCall.workflow.list.invalid"]=inv; AR_PLURALS["workflows.hub.invalid"]=inv
AR_PLURALS["chat.toolCall.workflow.getRun.health.leftover"]=P("لا خطوات متبقية معلَّمة بأنها قيد التشغيل.","الخطوة أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.","الخطوتان أدناه المعلَّمتان بأنهما قيد التشغيل بقايا من العملية التي انتهت، وليستا عملًا نشطًا.","الخطوات الـ{count} أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.","الخطوات الـ{count} أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.","الخطوات الـ{count} أدناه المعلَّمة بأنها قيد التشغيل بقايا من العملية التي انتهت، وليست عملًا نشطًا.")

AR_PLURALS["chat.toolCall.workflow.script.summary.phases"]=P("لا مراحل","مرحلة واحدة","مرحلتان","{count} مراحل","{count} مرحلة","{count} مرحلة")
AR_PLURALS["chat.toolCall.workflow.script.summary.steps"]=P("لا خطوات","خطوة واحدة","خطوتان","{count} خطوات","{count} خطوة","{count} خطوة")
AR_PLURALS["chat.summaryPanel.runningBackgroundTasksMini"+"Value"]=P("لا شيء في الخلفية","واحد في الخلفية","اثنان في الخلفية","{count} في الخلفية","{count} في الخلفية","{count} في الخلفية")
AR_PLURALS["chat.statusPanel.runningStatusValue"]=P("لا شيء في الخلفية","واحد في الخلفية","اثنان في الخلفية","{count} في الخلفية","{count} في الخلفية","{count} في الخلفية")
AR_PLURALS["chat.statusPanel.runningAgentsValue"]=P("لا شيء قيد التشغيل","واحد قيد التشغيل","اثنان قيد التشغيل","{count} قيد التشغيل","{count} قيد التشغيل","{count} قيد التشغيل")

def _b(one,two,few,many,other,zero=None):
    return P(zero or other,one,two,few,many,other)
AR_PLURALS["chat.toolCall.explore.bucket.fetch"]=P("لا عمليات جلب","عملية جلب واحدة","عمليتا جلب","{count} عمليات جلب","{count} عملية جلب","{count} عملية جلب")
AR_PLURALS["chat.toolCall.explore.bucket.search"]=P("لا عمليات بحث","عملية بحث واحدة","عمليتا بحث","{count} عمليات بحث","{count} عملية بحث","{count} عملية بحث")
AR_PLURALS["chat.toolCall.explore.bucket.list"]=P("لا قوائم","قائمة واحدة","قائمتان","{count} قوائم","{count} قائمة","{count} قائمة")
AR_PLURALS["chat.toolCall.explore.bucket.file"]=P("لا ملفات","ملف واحد","ملفان","{count} ملفات","{count} ملفًا","{count} ملف")
AR_SPECIAL={"settings.plugins.store.viewMore":"{count, plural, =0{عرض {names}} one{عرض {names}، وإضافة أخرى} two{عرض {names}، وإضافتين أخريين} few{عرض {names}، و{count} إضافات أخرى} many{عرض {names}، و{count} إضافة أخرى} other{عرض {names}، و{count} إضافة أخرى}}"}

import json as _j,os as _o
_ex=_j.load(open(_o.path.join(_o.path.dirname(_o.path.abspath(__file__)),'extras.json')))
for _k,_v in _ex['simple'].items(): AR[_k]=_v['ar']
for _b,_v in _ex['plural'].items(): AR_PLURALS[_b]=P(*[_v['ar'][c] for c in ('zero','one','two','few','many','other')])

for _b,_v in _ex.get('plural_inplace',{}).items(): AR_PLURALS[_b]=P(*[_v['ar'][c] for c in ('zero','one','two','few','many','other')])
import ar_shortcuts as _sh
for _k,_v in _sh.S.items(): AR['settings.shortcuts.'+_k]=_v
for _b in _ex.get('plural_inplace',{}): AR.pop(_b,None)
for _k,_v in _ex.get('overrides',{}).items(): AR[_k]=_v['ar']

# terminology audit fixes (8 Dec 1): one Arabic term per English term
AR.update({"directoryBrowser.title":"اختيار مجلد","settings.plugins.marketplaces.chooseDirectory":"اختيار مجلد","settingsSync.agent.continue":"متابعة","sidebar.profile.notLoggedIn":"وكيل Reev","chat.contextUsage.breakdown.systemPrompt":"تعليمات النظام","chat.row.origin.workflowLaunch":"مسار العمل","login.oauth.regionTag.zai":"عام","explorer.tabDiff":"الفروقات"})
AR.update({"mode.plan":"الخطة","settingsSync.status.pending":"معلّق"})
