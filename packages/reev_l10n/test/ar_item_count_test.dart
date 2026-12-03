import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';

// Arabic item-count plural: the number goes with the right form
// (CLDR: 0 zero, 1 one, 2 two, 3-10 few, 11-99 many, 100+ other).
void main() {
  for (final key in ['group', 'memory']) {
    test('ar item count forms ($key)', () async {
      final l = await ReevL10n.delegate.load(const Locale('ar'));
      String f(int n) => key == 'group'
          ? l.settingsResourceGroupItem(n)
          : l.settingsMemoryViewerItemCount(n);
      expect(f(0), '0 عنصر');
      expect(f(1), 'عنصر واحد');
      expect(f(2), 'عنصران');
      expect(f(3), '3 عناصر');
      expect(f(10), '10 عناصر');
      expect(f(11), '11 عنصرًا');
      expect(f(100), '100 عنصر');
    });
  }
}
