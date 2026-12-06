import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/side_pane_tabs.dart';

void main() {
  test('every pane kind either renders real content or is the new-tab launcher', () {
    // _Body's switch has a case per kind and no default, so the compiler already forces a case
    // to exist. It cannot force the case to be more than a placeholder, which is why the set is
    // the review point: it must be the enum minus `other`, and the launcher filters on it.
    expect(
      paneKindsWithRealContent.union({PaneTabKind.other}),
      PaneTabKind.values.toSet(),
      reason: 'a PaneTabKind was added or removed: decide whether it renders real content and '
          'list it in paneKindsWithRealContent, or make it other-like and say why in the enum doc',
    );
    expect(
      paneKindsWithRealContent.contains(PaneTabKind.other),
      isFalse,
      reason: 'other is the new-tab launcher when untitled and a stub when titled, not a content '
          'pane, so it must never be offered as one',
    );
  });
}
