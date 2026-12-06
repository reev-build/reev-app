import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/markdown_context.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_screens/reev_screens.dart';

/// "Download CSV" used to toast `Saved <name>` no matter what happened. The
/// file goes to the app cache and leaves through the system chooser, so the
/// sentence now follows the saver's answer. The decision lives in
/// [tableSaveToast] rather than inside the toast call so it can be read here:
/// the toast itself is a thin render of it, and notifyToast needs the running
/// app's overlay.
void main() {
  // onSaveTable's failure path reports through the app's toast, and the toast
  // reaches WidgetsBinding.instance. A plain `test()` does not initialize the
  // binding the way testWidgets does, so the case has to ask for it.
  TestWidgetsFlutterBinding.ensureInitialized();

  for (final locale in const [Locale('en'), Locale('ar')]) {
    test('the save toast follows the outcome (${locale.languageCode})', () {
      final saved = tableSaveToast(locale, 'sales.csv', shared: true);
      final failed = tableSaveToast(locale, 'sales.csv', shared: false);

      expect(saved, lookupScreensL10n(locale).tableSaved('sales.csv'));
      expect(failed, lookupReevL10n(locale).markdownTableDownloadFailed);
      expect(saved, isNot(failed));
      expect(failed, isNotEmpty);
      // The failure line names the table's fate, not a success.
      expect(failed, isNot(contains('sales.csv')));
    });
  }

  test('onSaveTable forwards the saver answer instead of assuming one',
      () async {
    final seen = <(String, String)>[];
    var answer = false;
    final ctx = markdownContextFor('en', (name, csv) async {
      seen.add((name, csv));
      return answer;
    });

    expect(ctx.onSaveTable, isNotNull);
    await ctx.onSaveTable!('sales.csv', 'a,b\n1,2\n');
    expect(seen, [('sales.csv', 'a,b\n1,2\n')]);

    // A saver that fails must not throw out of the markdown action: the toast
    // is the report, and the sheet stays usable.
    answer = false;
    await ctx.onSaveTable!('sales.csv', 'a,b\n');
    expect(seen, hasLength(2));
  });

  test('no saver means no Download CSV button', () {
    expect(markdownContextFor('en', null).onSaveTable, isNull);
  });
}
