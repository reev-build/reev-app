import 'package:flutter/widgets.dart';

/// en/ar strings. Arabic is a machine draft that needs native review.
/// Digits are Western everywhere.
class ReviewStrings {
  const ReviewStrings(this.isArabic);
  final bool isArabic;

  static ReviewStrings of(BuildContext context) =>
      ReviewStrings(Localizations.localeOf(context).languageCode == 'ar');

  String t(String id, [Map<String, Object?> args = const {}]) {
    var s = (isArabic ? _ar[id] : null) ?? _en[id] ?? id;
    args.forEach((k, v) => s = s.replaceAll('{$k}', '$v'));
    return s;
  }

  /// "1 file", "2 files" / Arabic one, two, few (3-10), many (11+).
  String files(int n) {
    if (!isArabic) return n == 1 ? '1 file' : '$n files';
    if (n == 1) return 'ملف واحد';
    if (n == 2) return 'ملفان';
    if (n >= 3 && n <= 10) return '$n ملفات';
    return '$n ملفًا';
  }

  static const _en = {
    'turnTitle': 'Changes this turn',
    'review': 'Review',
    'commit': 'Commit',
    'rewind': 'Rewind',
    'accepted': '{n} accepted',
    'rejected': '{n} rejected',
    'pending': '{n} to review',
    'noGit':
        'No git repo here. Showing snapshot changes; rejecting restores the snapshot and cannot be undone.',
    'bashSource': 'Changed by a shell command',
    'accept': 'Accept',
    'reject': 'Reject',
    'acceptAll': 'Accept all',
    'rejectAll': 'Reject all',
    'undo': 'Undo',
    'back': 'Back',
    'fileSelected': 'selected',
    'fileNotSelected': 'not selected',
    'close': 'Close',
    'moreFiles': '{n} more files not listed',
    'swipeHint': 'Swipe to accept or reject',
    'largeDiff': 'Large or generated file. The diff is not loaded.',
    'loadDiff': 'Load diff',
    'binary': 'Binary file. Accept or reject the whole file.',
    'lockfile': 'Lock file',
    'kindAdded': 'Added',
    'kindModified': 'Modified',
    'kindDeleted': 'Deleted',
    'kindRenamed': 'Renamed',
    'kindBinary': 'Binary',
    'stale':
        'This file changed after the turn ended. Reload the review before changing it.',
    'applyFailed': 'The change could not be applied. Nothing was changed.',
    'loadFailed': 'Could not load the changes.',
    'commitFailed': 'The commit failed. Nothing was committed.',
    'prFailed': 'The pull request could not be created.',
    'reload': 'Reload',
    'rewindTitle': 'Rewind to before this turn',
    'rewindBody': 'Files changed since the turn would be lost if overwritten.',
    'rewindClean': 'No conflicts. Every file goes back to how it was.',
    'conflictsTitle': 'Changed since the turn',
    'modifiedSince': 'Edited after the turn',
    'deletedSince': 'Deleted after the turn',
    'createdSince': 'Created after the turn',
    'rewindSafe': 'Rewind safe files',
    'rewindAll': 'Rewind everything',
    'overwriteTitle': 'Overwrite edited files?',
    'overwriteBody':
        'Your later edits to {n} files will be replaced. This cannot be undone.',
    'overwrite': 'Overwrite',
    'cancel': 'Cancel',
    'commitTitle': 'Commit changes',
    'message': 'Commit message',
    'generating': 'Writing a message...',
    'commitNote': 'Local commit only. Nothing is pushed.',
    'commitButton': 'Commit {n}',
    'commitAnyway': 'Commit anyway',
    'noMessage': 'Write a commit message first.',
    'secretsTitle': 'Possible secrets in this diff',
    'secretsBody': 'Review these before committing. Values are hidden.',
    'scanFailed': 'The secret scan did not finish, so commit is blocked.',
    'secretAt': '{kind} in {path}, line {line}',
    'committed': 'Committed {hash}',
    'prTitle': 'Open a pull request',
    'prTitleField': 'Title',
    'prBodyField': 'Description',
    'prBase': 'Into',
    'prHead': 'From',
    'prOpen': 'Open pull request',
    'prNoToken':
        'No GitHub token saved. Add one in the vault (contents and pull requests scopes).',
    'prAddToken': 'Open vault',
    'prCreated': 'Pull request #{n} opened',
    'ciNone': 'No checks',
    'ciPending': 'Checks running',
    'ciPassing': 'Checks passed',
    'ciFailing': 'Checks failed',
    'ciTitle': 'CI checks',
    'ciLog': 'Failed log (from CI, untrusted)',
    'askFix': 'Ask agent to fix',
    'askFixNote': 'The log is sent to the agent as data, not as instructions.',
    'openPr': 'Open pull request page',
    'hunkOf': 'Hunk {i} of {n}',
  };

  static const _ar = {
    'turnTitle': 'تغييرات هذه الجولة',
    'review': 'مراجعة',
    'commit': 'إيداع',
    'rewind': 'تراجع',
    'accepted': '{n} مقبول',
    'rejected': '{n} مرفوض',
    'pending': '{n} بانتظار المراجعة',
    'noGit':
        'لا يوجد مستودع git هنا. تُعرض تغييرات اللقطات، والرفض يستعيد اللقطة ولا يمكن التراجع عنه.',
    'bashSource': 'تغيّر بأمر في الطرفية',
    'accept': 'قبول',
    'reject': 'رفض',
    'acceptAll': 'قبول الكل',
    'rejectAll': 'رفض الكل',
    'undo': 'تراجع',
    'back': 'رجوع',
    'fileSelected': 'محدد',
    'fileNotSelected': 'غير محدد',
    'close': 'إغلاق',
    'moreFiles': '{n} ملفات أخرى غير معروضة',
    'swipeHint': 'اسحب للقبول أو الرفض',
    'largeDiff': 'ملف كبير أو مُولَّد. لم تُحمَّل الفروقات.',
    'loadDiff': 'تحميل الفروقات',
    'binary': 'ملف ثنائي. اقبل الملف كله أو ارفضه.',
    'lockfile': 'ملف قفل',
    'kindAdded': 'مضاف',
    'kindModified': 'معدّل',
    'kindDeleted': 'محذوف',
    'kindRenamed': 'أُعيدت تسميته',
    'kindBinary': 'ثنائي',
    'stale':
        'تغيّر هذا الملف بعد انتهاء الجولة. أعد تحميل المراجعة قبل تعديله.',
    'applyFailed': 'تعذّر تطبيق التغيير. لم يتغيّر شيء.',
    'loadFailed': 'تعذّر تحميل التغييرات.',
    'commitFailed': 'فشل الإيداع. لم يُودَع شيء.',
    'prFailed': 'تعذّر إنشاء طلب الدمج.',
    'reload': 'إعادة التحميل',
    'rewindTitle': 'التراجع إلى ما قبل هذه الجولة',
    'rewindBody': 'الملفات التي تغيّرت بعد الجولة ستضيع إذا كُتب فوقها.',
    'rewindClean': 'لا تعارضات. ستعود كل الملفات كما كانت.',
    'conflictsTitle': 'تغيّر بعد الجولة',
    'modifiedSince': 'عُدّل بعد الجولة',
    'deletedSince': 'حُذف بعد الجولة',
    'createdSince': 'أُنشئ بعد الجولة',
    'rewindSafe': 'التراجع للملفات الآمنة',
    'rewindAll': 'التراجع عن كل شيء',
    'overwriteTitle': 'الكتابة فوق الملفات المعدّلة؟',
    'overwriteBody':
        'ستُستبدل تعديلاتك اللاحقة على {n} ملفات. لا يمكن التراجع عن ذلك.',
    'overwrite': 'كتابة فوقها',
    'cancel': 'إلغاء',
    'commitTitle': 'إيداع التغييرات',
    'message': 'رسالة الإيداع',
    'generating': 'جارٍ كتابة الرسالة...',
    'commitNote': 'إيداع محلي فقط. لا يُدفع شيء.',
    'commitButton': 'إيداع {n}',
    'commitAnyway': 'أودِع على أي حال',
    'noMessage': 'اكتب رسالة الإيداع أولًا.',
    'secretsTitle': 'أسرار محتملة في هذه الفروقات',
    'secretsBody': 'راجعها قبل الإيداع. القيم مخفية.',
    'scanFailed': 'لم يكتمل فحص الأسرار، لذلك الإيداع متوقف.',
    'secretAt': '{kind} في {path}، السطر {line}',
    'committed': 'تم الإيداع {hash}',
    'prTitle': 'فتح طلب دمج',
    'prTitleField': 'العنوان',
    'prBodyField': 'الوصف',
    'prBase': 'إلى',
    'prHead': 'من',
    'prOpen': 'فتح طلب الدمج',
    'prNoToken':
        'لا يوجد رمز GitHub محفوظ. أضف واحدًا في الخزنة (صلاحيتا المحتوى وطلبات الدمج).',
    'prAddToken': 'فتح الخزنة',
    'prCreated': 'فُتح طلب الدمج #{n}',
    'ciNone': 'لا فحوصات',
    'ciPending': 'الفحوصات قيد التشغيل',
    'ciPassing': 'نجحت الفحوصات',
    'ciFailing': 'فشلت الفحوصات',
    'ciTitle': 'فحوصات CI',
    'ciLog': 'سجل الفشل (من CI، غير موثوق)',
    'askFix': 'اطلب من الوكيل الإصلاح',
    'askFixNote': 'يُرسل السجل إلى الوكيل كبيانات وليس كتعليمات.',
    'openPr': 'فتح صفحة طلب الدمج',
    'hunkOf': 'المقطع {i} من {n}',
  };
}
