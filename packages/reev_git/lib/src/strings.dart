import 'package:flutter/widgets.dart';

import 'strings_data.dart';

/// String table for the Git UI, keyed by the ORIGINAL REEV message ids
/// (`git.*`, `gitGraph.*`) so the i18n pipeline can map them 1:1 onto the ARB
/// keys later. Placeholders use the same `{name}` syntax as the original.
///
/// Counts ("{files}") are resolved here with real plural forms (Arabic has six
/// categories), instead of the original's fixed "{count} files".
class GitStrings {
  const GitStrings(this.languageCode, {this.toLocal});

  factory GitStrings.of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<GitStringsScope>()?.strings ??
      GitStrings(Localizations.localeOf(context).languageCode);

  static const en = GitStrings('en');
  static const ar = GitStrings('ar');

  final String languageCode;

  /// Maps an epoch-ms instant to the [DateTime] whose fields [commitTime]
  /// formats. Null means the device zone, which is what production wants. A
  /// golden pins it to UTC because the masters are cut there: the same fixture
  /// otherwise reads 13:53 in Cairo and 11:53 in CI, and the golden fails on
  /// every machine that is not in the zone it was cut in.
  final DateTime Function(int ms)? toLocal;
  bool get isArabic => languageCode == 'ar';

  Map<String, String> get _table => isArabic ? gitStringsAr : gitStringsEn;

  /// Looks up [id]; falls back to English, then to the id itself.
  String t(String id, [Map<String, Object?> args = const {}]) {
    var s = _table[id] ?? gitStringsEn[id] ?? id;
    args.forEach((k, v) {
      s = s.replaceAll('{$k}', '$v');
    });
    return s;
  }

  /// Digits are Western (0-9) in every locale: product ruling (one shared
  /// formatter, flip here if the ruling changes).
  String number(int n) => n.toString();

  /// Arabic plural category per CLDR: zero, one, two, few (3-10), many
  /// (11-99), other.
  String _arCategory(int n) {
    if (n == 0) return 'zero';
    if (n == 1) return 'one';
    if (n == 2) return 'two';
    final m = n % 100;
    if (m >= 3 && m <= 10) return 'few';
    if (m >= 11 && m <= 99) return 'many';
    return 'other';
  }

  /// "3 files" / "ملفان".
  String files(int n) {
    if (!isArabic) return n == 1 ? '1 file' : '${number(n)} files';
    return switch (_arCategory(n)) {
      'zero' => 'لا ملفات',
      'one' => 'ملف واحد',
      'two' => 'ملفان',
      'few' => '${number(n)} ملفات',
      'many' => '${number(n)} ملفًا',
      _ => '${number(n)} ملف',
    };
  }

  /// " and 3 more files" (branch switch error suffix).
  String moreFiles(int n) {
    if (!isArabic) return ' and ${number(n)} more file${n == 1 ? '' : 's'}';
    return switch (_arCategory(n)) {
      'zero' => ' و${number(n)} ملف آخر',
      'one' => ' وملف آخر',
      'two' => ' وملفان آخران',
      'few' => ' و${number(n)} ملفات أخرى',
      'many' => ' و${number(n)} ملفًا آخر',
      _ => ' و${number(n)} ملف آخر',
    };
  }

  /// "2 notes" / "ملاحظتان" for the review-notes entry point.
  String reviewNotes(int n) {
    if (!isArabic) return n == 1 ? '1 note' : '${number(n)} notes';
    return switch (_arCategory(n)) {
      'zero' => 'لا ملاحظات',
      'one' => 'ملاحظة واحدة',
      'two' => 'ملاحظتان',
      'few' => '${number(n)} ملاحظات',
      _ => '${number(n)} ملاحظة',
    };
  }

  /// Mirrors ARB `gitPluralOmittedLines` (the host's generated ICU plural
  /// replaces these four helpers; texts and categories are identical).
  String omittedLines(int n) {
    if (!isArabic) {
      return n == 1 ? '1 line omitted' : '${number(n)} lines omitted';
    }
    return switch (_arCategory(n)) {
      'zero' => 'تم حذف ${number(n)} سطرًا من العرض',
      'one' => 'تم حذف سطر واحد من العرض',
      'two' => 'تم حذف سطرين من العرض',
      'few' => 'تم حذف ${number(n)} أسطر من العرض',
      _ => 'تم حذف ${number(n)} سطرًا من العرض',
    };
  }

  String unmodifiedLines(int n) {
    if (!isArabic) {
      return n == 1 ? '1 unmodified line' : '${number(n)} unmodified lines';
    }
    return switch (_arCategory(n)) {
      'zero' => '${number(n)} سطرًا دون تعديل',
      'one' => 'سطر واحد دون تعديل',
      'two' => 'سطران دون تعديل',
      'few' => '${number(n)} أسطر دون تعديل',
      _ => '${number(n)} سطرًا دون تعديل',
    };
  }

  String get listComma => isArabic ? '، ' : ', ';
  String get listAnd => isArabic ? ' و' : ' & ';

  /// `MM/dd HH:mm`, Western digits, as ONE LTR isolate (LRI..PDI) so the
  /// numeric runs keep their order inside RTL paragraphs.
  String commitTime(int? ms) {
    if (ms == null || ms == 0) return '';
    final d = (toLocal ?? DateTime.fromMillisecondsSinceEpoch)(ms);
    String two(int v) => number(v).padLeft(2, '0');
    return '\u2066${two(d.month)}/${two(d.day)} ${two(d.hour)}:${two(d.minute)}\u2069';
  }
}

/// Supplies [GitStrings] to a subtree, so a host can choose the table and the
/// clock without changing the locale. Production never inserts one; a golden
/// test does, to pin the clock.
class GitStringsScope extends InheritedWidget {
  const GitStringsScope({
    super.key,
    required this.strings,
    required super.child,
  });

  final GitStrings strings;

  @override
  bool updateShouldNotify(GitStringsScope oldWidget) =>
      oldWidget.strings != strings;
}
