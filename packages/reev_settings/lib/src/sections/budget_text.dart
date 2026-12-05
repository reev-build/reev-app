import 'package:reev_l10n/reev_l10n.dart';

import '../state/usage_budget.dart';

/// The spending hard stop as one sentence. Amounts come pre-formatted
/// (`$1.50`): the catalog does not add a currency symbol. With both amounts
/// known it uses the WithAmounts getter, else the plain one. The sentence
/// names no scope: the amounts are from whichever row blocked.
String budgetExceededText(ReevL10n l, BudgetExceeded e) {
  final s = e.spentUsd, lim = e.limitUsd;
  return s != null && lim != null
      ? l.settingsBudgetExceededMessageWithAmounts(formatUsd(s), formatUsd(lim))
      : l.settingsBudgetExceededMessage;
}
