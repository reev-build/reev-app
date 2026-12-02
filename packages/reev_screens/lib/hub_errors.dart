import 'gen/app_localizations.dart';

/// Resolves a hub wire error code (`reev.error.<CODE>` or a legacy code)
/// to localized text. Returns null for unknown codes: show the hub's
/// fallback message then.
String? hubErrorMessage(
  ScreensL10n l,
  String code, {
  String? displayName,
  String? providerCode,
}) {
  final c = code.startsWith('reev.error.') ? code.substring(11) : code;
  switch (c) {
    case 'OAUTH_FLOW_EXPIRED':
      return l.hubErrorOauthFlowExpired;
    case 'OAUTH_FLOW_SUPERSEDED':
      return l.hubErrorOauthFlowSuperseded;
    case 'OAUTH_NO_ACTIVE_PROVIDER':
      return l.hubErrorOauthNoActiveProvider;
    case 'NOT_SIGNED_IN':
      return l.hubErrorNotSignedIn;
    case 'OAUTH_NO_REFRESH_TOKEN':
      return l.hubErrorOauthNoRefreshToken;
    case 'OAUTH_INIT_INVALID':
      return l.hubErrorOauthInitInvalid;
    case 'OAUTH_CALLBACK_PARAMS_MISSING':
      return l.hubErrorOauthCallbackInvalid;
    case 'OAUTH_REFRESH_UNSUPPORTED':
      return displayName == null
          ? l.hubErrorOauthNoRefreshToken
          : l.hubErrorOauthRefreshUnsupported(displayName);
    case 'TOKEN_EXCHANGE_MISSING_TOKEN':
    case 'TOKEN_EXCHANGE_MISSING_ZAI_ACCESS_TOKEN':
    case 'ZAI_BACKEND_EXCHANGE_FAILED':
    case 'BIGMODEL_EXCHANGE_MISSING_TOKEN':
    case 'BIGMODEL_EXCHANGE_MISSING_ACCESS_TOKEN':
      return l.hubErrorTokenExchangeFailed;
    case 'BIGMODEL_EXCHANGE_FAILED':
      return providerCode == null
          ? l.hubErrorTokenExchangeFailed
          : l.hubErrorBigmodelExchangeFailed(providerCode);
    case 'ACCOUNT_CONNECTION_CAS_REQUIRED':
    case 'ACCOUNT_CONNECTION_SETTINGS_CHANGED':
      return l.hubErrorAccountSettingsChanged;
    case 'DEVICE_NAME_LENGTH':
      return l.hubErrorDeviceNameLength;
    case 'WIDGET_STATE_INVALID':
      return l.hubErrorWidgetStateInvalid;
    case 'OAUTH_API_CLIENT_MISSING':
    case 'GEN_UI_STORE_NOT_CONFIGURED':
    case 'GEN_UI_DOC_ROOT_NOT_CONFIGURED':
      return l.hubErrorInternal;
    case 'zai_oauth_required':
      return l.hubErrorZaiOauthRequired;
    case 'no_bigmodel_api_key':
      return l.hubErrorNoBigmodelApiKey;
  }
  return null;
}
