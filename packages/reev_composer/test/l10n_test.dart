import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_composer/reev_composer.dart';
import 'package:reev_l10n/reev_l10n.dart';

void main() {
  test('labels come from the catalog (en)', () async {
    final l = await ReevL10n.delegate.load(const Locale('en'));
    final c = composerLabelsFrom(l, hint: ComposerHintKind.newTask, mobile: false);
    expect(c.send, 'Send');
    expect(c.stop, 'Stop');
    expect(c.heldTitle, 'Send message?');
    expect(c.heldClear, 'Clear queue');
    expect(c.heldKeep, 'Send message');
    expect(c.remove('a.md'), contains('a.md'));
    expect(c.failed('a.md'), 'a.md, failed');
    expect(c.hint, startsWith('Ask Reev anything'));
    expect(composerLabelsFrom(l).hint, 'Ask for follow-up changes');
  });

  test('labels exist in Arabic and are not the English fallback', () async {
    final l = await ReevL10n.delegate.load(const Locale('ar'));
    final c = composerLabelsFrom(l);
    expect(c.sendFailed, 'تعذّر الإرسال. تمت استعادة نصك.');
    expect(c.blocked, isNotEmpty);
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(c.heldTitle), isTrue);
    expect(RegExp(r'[\u0600-\u06FF]').hasMatch(c.remove('x')), isTrue);
  });
}
