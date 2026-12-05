import 'package:flutter/widgets.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/usage_budget.dart';

/// The spending hard stop as one sentence. Amounts come pre-formatted
/// (`$1.50`): the catalog does not add a currency symbol. With both amounts
/// known it uses the WithAmounts getter, else the plain one.
String budgetExceededText(ReevL10n l, BudgetExceeded e) {
  final s = e.spentUsd, lim = e.limitUsd;
  return s != null && lim != null
      ? l.settingsBudgetExceededMessageWithAmounts(formatUsd(s), formatUsd(lim))
      : l.settingsBudgetExceededMessage;
}

/// Three sentences with no catalog key yet, kept local EXACTLY as approved.
/// The two daily-lift sentences are about money and move to the catalog as
/// `settingsBudgetDailyLiftWarning` and `settingsBudgetDailyLifted` once the
/// l10n lane lands them; delete this class's matching members then.
/// `noSession` has no key in the catalog list received; it needs one too.
class BudgetLocal {
  const BudgetLocal._(this.ar);
  final bool ar;

  static BudgetLocal of(BuildContext context) =>
      BudgetLocal._(Localizations.maybeLocaleOf(context)?.languageCode == 'ar');

  String _t(String en, String arabic) => ar ? arabic : en;

  /// -> settingsBudgetDailyLiftWarning (pending). Shown before the tap.
  String get dailyLiftWarning => _t(
    'Approving also lifts the daily limit: spending is allowed past it for the rest of the day, until you save the limits again.',
    'الموافقة ترفع الحد اليومي أيضًا: يُسمح بالإنفاق بعده لبقية اليوم، إلى أن تحفظ الحدود مرة أخرى.',
  );

  /// -> settingsBudgetDailyLifted (pending). A statement of state.
  String get dailyLifted => _t(
    'Approved. The daily limit is lifted for the rest of the day.',
    'تمت الموافقة. الحد اليومي مرفوع لبقية اليوم.',
  );

  /// No catalog key yet.
  String get noSession => _t(
    'Open a session first, then approve the overrun from there.',
    'افتح جلسة أولاً، ثم وافق على التجاوز منها.',
  );
}
