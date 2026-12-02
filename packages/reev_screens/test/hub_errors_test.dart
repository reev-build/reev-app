import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_screens/reev_screens.dart';

void main() {
  const codes = [
    'OAUTH_FLOW_EXPIRED','OAUTH_FLOW_SUPERSEDED','OAUTH_NO_ACTIVE_PROVIDER','NOT_SIGNED_IN',
    'OAUTH_NO_REFRESH_TOKEN','OAUTH_INIT_INVALID','OAUTH_API_CLIENT_MISSING',
    'OAUTH_CALLBACK_PARAMS_MISSING','OAUTH_REFRESH_UNSUPPORTED','TOKEN_EXCHANGE_MISSING_TOKEN',
    'TOKEN_EXCHANGE_MISSING_ZAI_ACCESS_TOKEN','ZAI_BACKEND_EXCHANGE_FAILED',
    'BIGMODEL_EXCHANGE_FAILED','BIGMODEL_EXCHANGE_MISSING_TOKEN',
    'BIGMODEL_EXCHANGE_MISSING_ACCESS_TOKEN','ACCOUNT_CONNECTION_CAS_REQUIRED',
    'ACCOUNT_CONNECTION_SETTINGS_CHANGED','DEVICE_NAME_LENGTH','GEN_UI_STORE_NOT_CONFIGURED',
    'GEN_UI_DOC_ROOT_NOT_CONFIGURED','WIDGET_STATE_INVALID',
  ];
  for (final loc in ['en', 'ar']) {
    test('all hub codes resolve ($loc)', () async {
      final l = await ScreensL10n.delegate.load(Locale(loc));
      for (final c in [...codes.map((c) => 'reev.error.$c'), 'zai_oauth_required', 'no_bigmodel_api_key']) {
        final m = hubErrorMessage(l, c, displayName: 'Z.ai', providerCode: '7');
        expect(m, isNotNull, reason: c);
        expect(m, isNotEmpty);
      }
      expect(hubErrorMessage(l, 'reev.error.NOPE'), isNull);
    });
  }
}
