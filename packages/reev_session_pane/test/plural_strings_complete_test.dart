import 'package:flutter_test/flutter_test.dart';
import 'package:reev_session_pane/src/l10n/strings.dart';

/// The pane's plural strings are form tables, one entry per CLDR category, and
/// `tf()` picks a form by rule. A key that is missing a category in one
/// language falls through to whatever the table returns, which is a blank or
/// wrong form on a phone and nothing in any golden would say so.
///
/// The categories are read from the tables themselves, so this is not a list of
/// keys to keep in sync: the only thing written down here is the CLDR rule that
/// English has two forms and Arabic six.
const _enForms = {'one', 'other'};
const _arForms = {'zero', 'one', 'two', 'few', 'many', 'other'};

void main() {
  test('the plural form tables carry the same keys and the same forms', () {
    final en = pluralFormsEn;
    final ar = pluralFormsAr;

    // A scan that stops seeing the tables must fail rather than pass empty.
    expect(en.length, greaterThan(10));
    expect(ar.length, greaterThan(10));

    final problems = <String>[];

    for (final key in en.keys) {
      if (!ar.containsKey(key)) problems.add('$key: no Arabic table');
    }
    for (final key in ar.keys) {
      if (!en.containsKey(key)) problems.add('$key: no English table');
    }

    for (final entry in en.entries) {
      final forms = entry.value.keys.toSet();
      for (final missing in _enForms.difference(forms)) {
        problems.add('${entry.key}: English has no "$missing" form');
      }
      for (final extra in forms.difference(_enForms)) {
        problems.add('${entry.key}: English has an unknown form "$extra"');
      }
      for (final f in entry.value.entries) {
        if (f.value.trim().isEmpty) {
          problems.add('${entry.key}: English "${f.key}" form is empty');
        }
      }
    }

    for (final entry in ar.entries) {
      final forms = entry.value.keys.toSet();
      for (final missing in _arForms.difference(forms)) {
        problems.add('${entry.key}: Arabic has no "$missing" form');
      }
      for (final extra in forms.difference(_arForms)) {
        problems.add('${entry.key}: Arabic has an unknown form "$extra"');
      }
      for (final f in entry.value.entries) {
        if (f.value.trim().isEmpty) {
          problems.add('${entry.key}: Arabic "${f.key}" form is empty');
        }
      }
    }

    expect(problems, isEmpty,
        reason: 'plural form tables that cannot render every category:\n'
            '${problems.join('\n')}');
  });
}
