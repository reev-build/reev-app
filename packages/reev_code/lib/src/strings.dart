import 'package:material_ui/material_ui.dart';

/// Small string table for the code UI (en/ar). The host may swap in ARB.
class CodeStrings {
  const CodeStrings(this.isArabic);
  final bool isArabic;

  static CodeStrings of(BuildContext context) =>
      CodeStrings(Localizations.localeOf(context).languageCode == 'ar');

  String t(String id, [Map<String, Object?> args = const {}]) {
    var s = (isArabic ? _ar[id] : null) ?? _en[id] ?? id;
    args.forEach((k, v) => s = s.replaceAll('{$k}', '$v'));
    return s;
  }

  static const _en = {
    'find': 'Find',
    'replace': 'Replace',
    'replaceOne': 'Replace',
    'replaceAll': 'Replace all',
    'matchCase': 'Match case',
    'wholeWord': 'Whole word',
    'regex': 'Regex',
    'next': 'Next match',
    'prev': 'Previous match',
    'matchOf': '{i} of {n}',
    'noMatches': 'No matches',
    'badRegex': 'Invalid regex',
    'close': 'Close',
    'changed': 'This file was changed by the agent while you were editing.',
    'reload': 'Reload',
    'keepMine': 'Keep mine',
    'showDiff': 'Show diff',
    'approve': 'Approve',
    'reject': 'Reject',
    'approved': 'Approved',
    'rejected': 'Rejected',
    'hunk': 'Hunk {i} of {n}',
    'comment': 'Comment',
    'nextHunk': 'Next hunk',
    'prevHunk': 'Previous hunk',
    'unchanged': '{n} unchanged lines',
    'tab': 'Tab',
    'esc': 'Esc',
    'left': 'Left',
    'right': 'Right',
    'up': 'Up',
    'down': 'Down',
    'undo': 'Undo',
    'redo': 'Redo',
    'symbols': 'Symbols',
  };
  static const _ar = {
    'find': 'بحث',
    'replace': 'استبدال',
    'replaceOne': 'استبدال',
    'replaceAll': 'استبدال الكل',
    'matchCase': 'مطابقة حالة الأحرف',
    'wholeWord': 'كلمة كاملة',
    'regex': 'تعبير نمطي',
    'next': 'النتيجة التالية',
    'prev': 'النتيجة السابقة',
    'matchOf': '{i} من {n}',
    'noMatches': 'لا نتائج',
    'badRegex': 'تعبير نمطي غير صالح',
    'close': 'إغلاق',
    'changed': 'غيّر الوكيل هذا الملف أثناء تعديلك له.',
    'reload': 'إعادة التحميل',
    'keepMine': 'الإبقاء على تعديلي',
    'showDiff': 'عرض الفروقات',
    'approve': 'موافقة',
    'reject': 'رفض',
    'approved': 'تمت الموافقة',
    'rejected': 'تم الرفض',
    'hunk': 'المقطع {i} من {n}',
    'comment': 'تعليق',
    'nextHunk': 'المقطع التالي',
    'prevHunk': 'المقطع السابق',
    'unchanged': '{n} أسطر دون تغيير',
    'tab': 'مسافة بادئة',
    'esc': 'هروب',
    'left': 'يسار',
    'right': 'يمين',
    'up': 'أعلى',
    'down': 'أسفل',
    'undo': 'تراجع',
    'redo': 'إعادة',
    'symbols': 'الرموز',
  };
}
