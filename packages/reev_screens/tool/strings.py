#!/usr/bin/env python3
"""Single source for the usage / rewind / subagents / automations strings -> lib/l10n/app_{en,ar}.arb.
Arabic is machine-drafted (native review). Wording reuses catalog terms; catalog key noted where reused."""
import json,os
I=lambda n:'\u2068{%s}\u2069'%n
S={}
def s(k,en,ar,ph=None): S[k]=(en,ar,ph or {})
T={'type':'String'}; N={'type':'int'}
def plural(k,en1,enN,forms,name='count'):
    z,o,t,f,m,ot=forms
    s(k,'{%s, plural, one{%s} other{%s}}'%(name,en1,enN),'{%s, plural, zero{%s} one{%s} two{%s} few{%s} many{%s} other{%s}}'%(name,z,o,t,f,m,ot),{name:N})
# shared
s('screensRetry','Retry','إعادة المحاولة')              # catalog remoteActionRetry
s('screensCancel','Cancel','إلغاء')                      # catalog projectCancel
s('screensEdit','Edit','تعديل')
s('screensOffline','Offline - showing cached data','غير متصل، تُعرض البيانات المخزّنة مؤقتًا')
s('screensExpand','Expand','توسيع')
s('screensCollapse','Collapse','طي')
# automations
s('automationsEmptyTitle','No automations yet','لا توجد أتمتة بعد')
s('automationsErrorTitle','Could not load automations','تعذّر تحميل الأتمتة')
s('automationsHistory','Run history','سجل التشغيل')       # catalog automationsRunsTitle
s('automationsEditTooltip','Edit {name}','تعديل '+I('name'),{'name':T})
s('automationsRunSuccess','Success','نجح')
s('automationsRunFailed','Failed','فشل')                 # catalog projectDeviceStatusFailed
s('automationsRunRunning','Running','قيد التشغيل')         # catalog bashOutputStatusRunning
s('automationsRunSkipped','Skipped','تم التخطي')          # catalog settingsMcpRemoteSyncSkipped
s('automationsScheduleNext','{schedule} - {next}','⁨{schedule}⁩ - ⁨{next}⁩'.replace('⁨','\u2068').replace('⁩','\u2069'),{'schedule':T,'next':T})
# rewind
s('rewindEmptyTitle','Nothing to rewind','لا شيء للتراجع عنه')
s('rewindErrorTitle','Could not load turns','تعذّر تحميل الدورات')
s('rewindTurn','Turn {n}','الدورة {n}',{'n':N})             # catalog turn {count}
s('rewindTurnDone','Done','اكتملت')
s('rewindTurnCurrent','Current','الحالية')
s('rewindTurnUpcoming','Upcoming','القادمة')
s('rewindTurnFailed','Failed','فشلت')
s('rewindTurnSelected','Selected','محددة')
s('rewindConflictTitle','Newer local changes','تغييرات محلية أحدث')
s('rewindConflictKeep','Keep both','الإبقاء على الاثنين')
s('rewindConflictOverwrite','Overwrite local','استبدال المحلي')
s('rewindChangeAdded','Added','مضاف')                     # catalog gitKindAdded
s('rewindChangeModified','Modified','معدَّل')              # catalog gitKindModified
s('rewindChangeDeleted','Deleted','محذوف')                # catalog gitKindDeleted
s('rewindLines','+{added} -{removed}','+\u2068{added}\u2069 -\u2068{removed}\u2069',{'added':N,'removed':N})  # catalog taskListChangeStats
plural('rewindFilesWillChange','{count} file will be restored','{count} files will be restored',['لن يُستعاد أي ملف','سيُستعاد ملف واحد','سيُستعاد ملفان','ستُستعاد {count} ملفات','سيُستعاد {count} ملفًا','سيُستعاد {count} ملف'])
# subagents
s('subagentsEmptyTitle','No subagents running','لا وكلاء فرعيين قيد التشغيل')  # catalog subagentDirectoryRunningEmpty
s('subagentsErrorTitle','Could not load subagents','تعذّر تحميل الوكلاء الفرعيين')
s('subagentsCancelTooltip','Cancel {name}','إلغاء '+I('name'),{'name':T})
s('subagentQueued','Queued','في الطابور')
s('subagentRunning','Running','قيد التشغيل')
s('subagentDone','Done','اكتمل')
s('subagentFailed','Failed','فشل')
s('subagentCanceled','Canceled','أُلغي')                  # catalog subagentDirectoryStatusCancelled
# usage
s('usageEmptyTitle','No usage yet','لا استخدام بعد')
s('usageErrorTitle','Could not load usage','تعذّر تحميل الاستخدام')
s('usageSectionDaily','Daily','يوميًا')                     # catalog manualClaimPlanBannerPeriodDaily
s('usageSectionSession','Session metrics','مقاييس الجلسة')
s('usageChartDailyCost','Daily cost','التكلفة اليومية')
s('usageStatTokens','Tokens','الرموز')
s('usageStatCost','Cost','التكلفة')
s('usageStatSessions','Sessions','الجلسات')
s('usageStatRequests','Requests','الطلبات')
# notifications + integrations kits (design 6378c4c3), catalog terms reused where they exist
s('notificationsSystem','System','النظام')
s('notificationsPermissions','Permissions','الأذونات')
s('notificationsEmptyTitle','No notifications','لا توجد إشعارات')
s('notificationsErrorTitle','Could not load notifications','تعذر تحميل الإشعارات')
s('integrationsConnect','Connect','اتصال')
s('integrationsDisconnect','Disconnect','قطع الاتصال')
s('integrationsConnected','Connected','متصل')
s('integrationsConnecting','Connecting','جارٍ الاتصال')
s('integrationsFailed','Failed','فشل')
s('integrationsDisconnected','Disconnected','غير متصل')
s('integrationsEmptyTitle','Nothing here yet','لا شيء هنا بعد')
s('integrationsErrorTitle','Could not load','تعذر التحميل')
plural('integrationsToolsCount','{count} tool','{count} tools',['لا أدوات','أداة واحدة','أداتان','{count} أدوات','{count} أداة','{count} أداة'])
# hub error codes reev.error.<CODE> (hub-rpc-api 56da9e64); shared messages, resolved by hubErrorMessage()
s('hubErrorOauthFlowExpired','Login expired. Please try again.','انتهت صلاحية تسجيل الدخول. حاول مرة أخرى.')
s('hubErrorOauthFlowSuperseded','Replaced by a newer login request.','حلّ محله طلب تسجيل دخول أحدث.')
s('hubErrorOauthNoActiveProvider','No login provider is available.','لا يتوفر مزوّد لتسجيل الدخول.')
s('hubErrorNotSignedIn','You are not signed in.','لم تسجّل الدخول.')
s('hubErrorOauthNoRefreshToken','Please sign in again.','سجّل الدخول مرة أخرى.')
s('hubErrorOauthInitInvalid','Could not start login. Please try again.','تعذر بدء تسجيل الدخول. حاول مرة أخرى.')
s('hubErrorOauthCallbackInvalid','The login response is incomplete. Please try again.','استجابة تسجيل الدخول غير مكتملة. حاول مرة أخرى.')
s('hubErrorOauthRefreshUnsupported','{displayName} cannot be refreshed. Please sign in again.','لا يمكن تجديد الدخول إلى \u2068{displayName}\u2069. سجّل الدخول مرة أخرى.',{'displayName':T})
s('hubErrorTokenExchangeFailed','Could not complete sign-in with the provider.','تعذر إكمال تسجيل الدخول لدى المزوّد.')
s('hubErrorBigmodelExchangeFailed','Could not complete sign-in with the provider (code {code}).','تعذر إكمال تسجيل الدخول لدى المزوّد (الرمز \u2068{code}\u2069).',{'code':T})
s('hubErrorAccountSettingsChanged','Account settings changed. Please try again.','تغيرت إعدادات الحساب. حاول مرة أخرى.')
s('hubErrorDeviceNameLength','The device name must be 1 to 80 characters.','يجب أن يتراوح اسم الجهاز بين 1 و80 حرفًا.')
s('hubErrorWidgetStateInvalid','The widget state is not valid.','حالة الأداة غير صالحة.')
s('hubErrorInternal','Something went wrong. Please try again later.','حدث خطأ ما. حاول لاحقًا.')
s('hubErrorZaiOauthRequired','Sign in to Z.ai first.','سجّل الدخول إلى Z.ai أولًا.')
s('hubErrorNoBigmodelApiKey','Add a BigModel API key first.','أضف مفتاح API لـ BigModel أولًا.')
here=os.path.dirname(os.path.abspath(__file__))
for loc,i in(('en',0),('ar',1)):
    a={'@@locale':loc}
    for k,v in S.items():
        a[k]=v[i].replace("'","''")
        if loc=='en': a['@'+k]={'placeholders':v[2]} if v[2] else {}
    json.dump(a,open(f'{here}/../lib/l10n/app_{loc}.arb','w'),ensure_ascii=False,indent=1)
print(len(S),'keys')
