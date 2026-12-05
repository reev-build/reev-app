import 'package:flutter/widgets.dart';

import '../state/usage_budget.dart';

/// Budget strings. reev_l10n is out of scope for this patch, so the English
/// and Arabic copy lives here. To move to l10n: add the same keys to
/// app_en.arb / app_ar.arb (listed in the patch report) and replace the body
/// of [BudgetStrings.of]; call sites do not change.
class BudgetStrings {
  const BudgetStrings._(this.ar);
  final bool ar;

  static BudgetStrings of(BuildContext context) => BudgetStrings._(
    Localizations.maybeLocaleOf(context)?.languageCode == 'ar',
  );

  String _t(String en, String arabic) => ar ? arabic : en;

  String get title => _t('Spending budget', 'ميزانية الإنفاق');
  String get description => _t(
    'A hard stop. Model calls are refused once spending reaches this limit, until you approve an overrun.',
    'إيقاف صارم. يتم رفض طلبات النموذج بمجرد وصول الإنفاق إلى هذا الحد، إلى أن توافق على التجاوز.',
  );
  String get currentLimit => _t('Daily limit', 'الحد اليومي');
  String get noLimit => _t('No limit set', 'لا يوجد حد');
  String get spent => _t('Spent', 'تم إنفاقه');
  String get limitField => _t('Daily limit in USD', 'الحد اليومي بالدولار');
  String get save => _t('Save limit', 'حفظ الحد');
  String get remove => _t('Remove limit', 'إزالة الحد');
  String get saved => _t(
    'Budget saved. Earlier overrun approvals were cleared.',
    'تم حفظ الميزانية. تم مسح موافقات التجاوز السابقة.',
  );
  String get noSession => _t(
    'Open a session first, then approve the overrun from there.',
    'افتح جلسة أولاً، ثم وافق على التجاوز منها.',
  );
  String get invalid =>
      _t('Enter an amount greater than zero', 'أدخل مبلغًا أكبر من صفر');
  String get unavailable =>
      _t('Budget is not available on this device', 'الميزانية غير متاحة على هذا الجهاز');
  String get exceededTitle => _t('Budget reached', 'تم الوصول إلى الميزانية');
  String get approve => _t('Approve overrun', 'الموافقة على التجاوز');
  /// Shown before the tap whenever a daily row is also exceeded.
  String get approveLiftsDaily => _t(
    'Approving also lifts the daily limit: spending is allowed past it for the rest of the day, until you save the limits again.',
    'الموافقة ترفع الحد اليومي أيضًا: يُسمح بالإنفاق بعده لبقية اليوم، إلى أن تحفظ الحدود مرة أخرى.',
  );

  /// Shown after approve when the backend lifted more than the session row.
  String get approvedLiftedDaily => _t(
    'Approved. This also lifted the daily limit for the rest of the day.',
    'تمت الموافقة. وهذا رفع الحد اليومي أيضًا لبقية اليوم.',
  );
  String get approved => _t('Overrun approved', 'تمت الموافقة على التجاوز');
  String get approvedNote => _t(
    'Overrun approved. Model calls are allowed past the limit.',
    'تمت الموافقة على التجاوز. طلبات النموذج مسموحة بعد الحد.',
  );

  /// Message for the typed hard stop, used wherever the raw error showed.
  String exceededMessage(BudgetExceeded e) {
    final l = e.limitUsd, s = e.spentUsd;
    final amounts = l != null && s != null
        ? _t(' (${formatUsd(s)} of ${formatUsd(l)})', ' (${formatUsd(s)} من ${formatUsd(l)})')
        : '';
    return _t(
      'Spending budget reached$amounts, so the model call was stopped. Approve an overrun in Settings > Usage to continue.',
      'تم الوصول إلى ميزانية الإنفاق$amounts، لذلك تم إيقاف طلب النموذج. وافق على التجاوز من الإعدادات > الاستخدام للمتابعة.',
    );
  }

  String get costLabel => _t('Total cost', 'إجمالي التكلفة');
  String get costEstimatedLabel => _t('Estimated cost', 'التكلفة التقديرية');
  String costUnpriced(int n) =>
      _t('$n calls have no price', '$n طلبات بدون سعر');
}
