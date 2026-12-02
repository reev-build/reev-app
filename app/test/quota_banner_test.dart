import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_app/screens/quota_text.dart';

Future<ReevL10n> _load(String lang) => ReevL10n.delegate.load(Locale(lang));

void main() {
  test('quota texts resolve for every kind in en and ar', () async {
    for (final lang in ['en', 'ar']) {
      final r = await _load(lang);
      final l = Locale(lang);
      for (final kind in [
        'model-very-low', 'model-exhausted', 'daily-exhausted',
        'concurrent-limit', 'provider-limited', 'mcp-quota-exhausted',
        'mcp-plan-required',
      ]) {
        final t = quotaBannerText(r, l, {
          'kind': kind, 'modelName': 'GLM', 'mcpServerName': 'web',
          'remainingTokens': 12000, 'remainingPercent': 8.4,
        });
        expect(t, isNotNull, reason: '$lang/$kind');
        expect(t!.isNotEmpty, isTrue);
      }
      expect(quotaBannerText(r, l, {'kind': 'nope'}), isNull);
    }
  });

  test('very-low picks the bucket variant and fills placeholders', () async {
    final r = await _load('en');
    final t = quotaBannerText(r, const Locale('en'), {
      'kind': 'model-very-low', 'modelName': 'GLM-5',
      'remainingTokens': 12000, 'remainingPercent': 8.4,
      'quotaPeriod': 'daily',
    })!;
    expect(t, contains('GLM-5'));
    expect(t, contains('8'));
  });

  test('provider-limited prefers the server message', () async {
    final r = await _load('en');
    expect(
        quotaBannerText(r, const Locale('en'),
            {'kind': 'provider-limited', 'providerLimitedMessage': ' slow down '}),
        'slow down');
  });
}
