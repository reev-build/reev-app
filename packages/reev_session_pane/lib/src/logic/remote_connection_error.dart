/// Remote connection error presentation, ported verbatim from
/// ui/src/lib/remoteConnectionPresentationErrors.ts +
/// remoteWorkspaceServiceError.ts. INFERRED: the @zcode/shared error-code
/// constant VALUES are absent from the reference snapshot; the file's own
/// switch literals prove the kebab-case values, and every mapped message id
/// exists verbatim in the i18n drop.
library;

const String remoteWorkspaceDisconnectedErrorCode =
    'ZCODE_REMOTE_WORKSPACE_DISCONNECTED';

/// Original isRemoteWorkspaceDisconnectedError: only the exact code, on the
/// code or message carrier, counts - never an includes match.
bool isRemoteWorkspaceDisconnectedError({String? code, String? message}) =>
    code == remoteWorkspaceDisconnectedErrorCode ||
    message == remoteWorkspaceDisconnectedErrorCode;

/// code -> PaneStrings key (original messageIdByCode). Membership doubles as
/// isPublicZCodeErrorCode.
const Map<String, String> remoteErrorMessageKeys = {
  'remote-authentication-failed': 'remErrAuthentication',
  'remote-host-unreachable': 'remErrHostUnreachable',
  'remote-connection-timeout': 'remErrConnectionTimeout',
  'remote-host-not-found': 'remErrHostNotFound',
  'remote-host-key-changed': 'remErrHostKeyChanged',
  'remote-download-failed': 'remErrDownloadFailed',
  'remote-upload-failed': 'remErrUploadFailed',
  'remote-preflight-failed': 'remErrPreflightFailed',
  'remote-install-failed': 'remErrInstallFailed',
  'remote-space-insufficient': 'remErrSpaceInsufficient',
  'remote-permission-denied': 'remErrPermissionDenied',
  'remote-connection-canceled': 'remErrConnectionCanceled',
  'remote-connection-unknown': 'remErrUnknown',
  'source-server-install-required': 'remErrSourceServerInstallRequired',
  'source-server-identity-change-pending':
      'remErrSourceServerIdentityChangePending',
  'source-server-upgrade-required': 'remErrSourceServerUpgradeRequired',
  'source-server-update-running-tasks': 'remErrSourceServerRunningTasks',
  'workspace-task-identity-conflict': 'remErrWorkspaceTaskIdentityConflict',
  'workspace-config-file-conflict': 'remErrWorkspaceConfigConflict',
  'workspace-migration-plan-diverged': 'remErrWorkspaceMigrationPlanDiverged',
  'workspace-session-generation-changed':
      'remErrWorkspaceSessionGenerationChanged',
  'remote-bind-canceled': 'remErrBindCanceled',
  'remote-recovery-budget-exhausted': 'remErrRecoveryBudgetExhausted',
  'remote-workspace-bind-session-missing': 'remErrBindSessionMissing',
  'remote-workspace-directory-unavailable':
      'remErrWorkspaceDirectoryUnavailable',
  'source-server-remove-callback-missing': 'remErrSrcRemoveCallbackMissing',
  'source-server-remove-callback-failed': 'remErrSrcRemoveCallbackFailed',
  'source-server-remove-persist-failed': 'remErrSrcRemovePersistFailed',
};

bool isPublicZCodeErrorCode(String code) =>
    remoteErrorMessageKeys.containsKey(code);

/// Original getRemoteConnectionFailureCode: only structured remote protocol
/// codes; a model network error or plain business text never reads as device
/// disconnection.
String? getRemoteConnectionFailureCode({String? code, String? message}) {
  if (isRemoteWorkspaceDisconnectedError(code: code, message: message)) {
    return remoteWorkspaceDisconnectedErrorCode;
  }
  if (code != null && isPublicZCodeErrorCode(code)) return code;
  return null;
}

enum RemoteConnectionAction {
  retry,
  editAuth,
  connect,
  install,
  updateDesktop,
  updateServer,
  confirmIdentity,
  editHost,
  security,
  details,
  credentials,
}

class RemoteConnectionErrorPresentation {
  const RemoteConnectionErrorPresentation({
    required this.category,
    required this.titleKey,
    required this.reasonKey,
    this.values,
    required this.primaryAction,
    required this.allowRemoteDownload,
  });
  final String category;
  final String titleKey;
  final String reasonKey;
  final Map<String, String>? values;
  final RemoteConnectionAction primaryAction;
  final bool allowRemoteDownload;
}

const _variantTitleKeys = {
  'remErrHostUnreachable',
  'remErrConnectionTimeout',
  'remErrHostNotFound',
  'remErrPreflightFailed',
  'remErrInstallFailed',
  'remErrSpaceInsufficient',
  'remErrPermissionDenied',
};

final _authenticationFallbackPattern = RegExp(
  r'all configured authentication methods failed|authentication failed|ssh authentication|SSH\s*认证失败',
  caseSensitive: false,
);

/// Original classifyRemoteConnectionError. [targetKind] is the RemoteTarget
/// kind ('ssh' | 'wsl' | 'docker', anything else treated as absent);
/// [assetInstallMode] defaults to 'local-download-upload'.
RemoteConnectionErrorPresentation classifyRemoteConnectionError({
  String? errorCode,
  String? error,
  String? targetKind,
  String assetInstallMode = 'local-download-upload',
  String? upgradeTarget,
  int? recoveryAttempt,
  int? recoveryLimit,
}) {
  final code = errorCode ?? '';
  var titleKey = isPublicZCodeErrorCode(code)
      ? remoteErrorMessageKeys[code]!
      : 'remErrUnknown';
  var category = isPublicZCodeErrorCode(code) ? code : 'unrecognized';
  var primaryAction = RemoteConnectionAction.retry;
  switch (code) {
    case 'remote-authentication-failed':
      category = 'authentication';
      primaryAction = RemoteConnectionAction.editAuth;
    case remoteWorkspaceDisconnectedErrorCode:
      category = 'disconnected';
      titleKey = 'remSendUnavailable';
      primaryAction = RemoteConnectionAction.connect;
    case 'source-server-install-required':
      primaryAction = RemoteConnectionAction.install;
    case 'source-server-upgrade-required':
      primaryAction = upgradeTarget == 'controller'
          ? RemoteConnectionAction.updateDesktop
          : RemoteConnectionAction.updateServer;
    case 'source-server-identity-change-pending':
      primaryAction = RemoteConnectionAction.confirmIdentity;
    case 'remote-host-not-found':
      primaryAction = RemoteConnectionAction.editHost;
    case 'remote-host-key-changed':
      primaryAction = RemoteConnectionAction.security;
    case 'remote-space-insufficient':
    case 'remote-permission-denied':
      primaryAction = RemoteConnectionAction.details;
    case 'remote-bind-canceled':
    case 'remote-connection-canceled':
      category = 'canceled';
      primaryAction = RemoteConnectionAction.connect;
    case 'credentials-required':
      category = 'credentials';
      titleKey = 'remErrCredentialsRequired';
      primaryAction = RemoteConnectionAction.credentials;
  }
  // Legacy transports carry no auth code; explicit authentication wording in
  // the fallback wins over the stage fallback only for these three codes.
  if ((code.isEmpty ||
          code == 'remote-connection-unknown' ||
          code == 'remote-preflight-failed') &&
      _authenticationFallbackPattern.hasMatch(error ?? '')) {
    category = 'authentication';
    titleKey = 'remErrAuthentication';
    primaryAction = RemoteConnectionAction.editAuth;
  }
  if ((targetKind == 'wsl' || targetKind == 'docker') &&
      _variantTitleKeys.contains(titleKey)) {
    titleKey = '$titleKey${targetKind == 'wsl' ? 'Wsl' : 'Docker'}';
  }
  const deployment = {
    'remote-download-failed',
    'remote-upload-failed',
    'remote-preflight-failed',
    'remote-install-failed',
  };
  return RemoteConnectionErrorPresentation(
    category: category,
    values: code == 'remote-recovery-budget-exhausted'
        ? {
            'attempt': '${recoveryAttempt ?? "?"}',
            'limit': '${recoveryLimit ?? "?"}',
          }
        : null,
    titleKey: titleKey,
    reasonKey: '${titleKey}Reason',
    primaryAction: primaryAction,
    allowRemoteDownload: deployment.contains(code) &&
        category != 'authentication' &&
        targetKind == 'ssh' &&
        assetInstallMode == 'local-download-upload',
  );
}

/// Original formatRemoteConnectionError: title text, plus the retryable hint
/// when retryable is true.
String formatRemoteConnectionError(
  String Function(String key, [Map<String, String>? values]) tf, {
  required String fallback,
  String? reasonCode,
  bool retryable = false,
  int? recoveryAttempt,
  int? recoveryLimit,
}) {
  final classified = classifyRemoteConnectionError(
    errorCode: reasonCode,
    error: fallback,
    recoveryAttempt: recoveryAttempt,
    recoveryLimit: recoveryLimit,
  );
  final message = tf(classified.titleKey, classified.values);
  return retryable ? '$message ${tf('remErrRetryableHint')}' : message;
}

/// Original shouldShowStandaloneRemoteErrorToast: the upgrade-required code
/// already raises an actionable toast from Source management.
bool shouldShowStandaloneRemoteErrorToast(String? reasonCode) =>
    reasonCode != 'source-server-upgrade-required';
