// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class ScreensL10nEn extends ScreensL10n {
  ScreensL10nEn([String locale = 'en']) : super(locale);

  @override
  String get screensRetry => 'Retry';

  @override
  String get screensCancel => 'Cancel';

  @override
  String get screensEdit => 'Edit';

  @override
  String get screensOffline => 'Offline - showing cached data';

  @override
  String get screensExpand => 'Expand';

  @override
  String get screensCollapse => 'Collapse';

  @override
  String get automationsEmptyTitle => 'No automations yet';

  @override
  String get automationsErrorTitle => 'Could not load automations';

  @override
  String get automationsHistory => 'Run history';

  @override
  String automationsEditTooltip(String name) {
    return 'Edit $name';
  }

  @override
  String get automationsRunSuccess => 'Success';

  @override
  String get automationsRunFailed => 'Failed';

  @override
  String get automationsRunRunning => 'Running';

  @override
  String get automationsRunSkipped => 'Skipped';

  @override
  String automationsScheduleNext(String schedule, String next) {
    return '$schedule - $next';
  }

  @override
  String get rewindEmptyTitle => 'Nothing to rewind';

  @override
  String get rewindErrorTitle => 'Could not load turns';

  @override
  String rewindTurn(int n) {
    return 'Turn $n';
  }

  @override
  String get rewindTurnDone => 'Done';

  @override
  String get rewindTurnCurrent => 'Current';

  @override
  String get rewindTurnUpcoming => 'Upcoming';

  @override
  String get rewindTurnFailed => 'Failed';

  @override
  String get rewindTurnSelected => 'Selected';

  @override
  String get rewindConflictTitle => 'Newer local changes';

  @override
  String get rewindConflictKeep => 'Keep both';

  @override
  String get rewindConflictOverwrite => 'Overwrite local';

  @override
  String get rewindChangeAdded => 'Added';

  @override
  String get rewindChangeModified => 'Modified';

  @override
  String get rewindChangeDeleted => 'Deleted';

  @override
  String rewindLines(int added, int removed) {
    return '+$added -$removed';
  }

  @override
  String rewindFilesWillChange(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files will be restored',
      one: '$count file will be restored',
    );
    return '$_temp0';
  }

  @override
  String get subagentsEmptyTitle => 'No subagents running';

  @override
  String get subagentsErrorTitle => 'Could not load subagents';

  @override
  String subagentsCancelTooltip(String name) {
    return 'Cancel $name';
  }

  @override
  String get subagentQueued => 'Queued';

  @override
  String get subagentRunning => 'Running';

  @override
  String get subagentDone => 'Done';

  @override
  String get subagentFailed => 'Failed';

  @override
  String get subagentCanceled => 'Canceled';

  @override
  String get usageEmptyTitle => 'No usage yet';

  @override
  String get usageErrorTitle => 'Could not load usage';

  @override
  String get usageSectionDaily => 'Daily';

  @override
  String get usageSectionSession => 'Session metrics';

  @override
  String get usageChartDailyCost => 'Daily cost';

  @override
  String get usageStatTokens => 'Tokens';

  @override
  String get usageStatCost => 'Cost';

  @override
  String get usageStatSessions => 'Sessions';

  @override
  String get usageStatRequests => 'Requests';

  @override
  String get notificationsSystem => 'System';

  @override
  String get notificationsPermissions => 'Permissions';

  @override
  String get notificationsEmptyTitle => 'No notifications';

  @override
  String get notificationsErrorTitle => 'Could not load notifications';

  @override
  String get integrationsConnect => 'Connect';

  @override
  String get integrationsDisconnect => 'Disconnect';

  @override
  String get integrationsConnected => 'Connected';

  @override
  String get integrationsConnecting => 'Connecting';

  @override
  String get integrationsFailed => 'Failed';

  @override
  String get integrationsDisconnected => 'Disconnected';

  @override
  String get integrationsEmptyTitle => 'Nothing here yet';

  @override
  String get integrationsErrorTitle => 'Could not load';

  @override
  String integrationsToolsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools',
      one: '$count tool',
    );
    return '$_temp0';
  }

  @override
  String get hubErrorOauthFlowExpired => 'Login expired. Please try again.';

  @override
  String get hubErrorOauthFlowSuperseded =>
      'Replaced by a newer login request.';

  @override
  String get hubErrorOauthNoActiveProvider => 'No login provider is available.';

  @override
  String get hubErrorNotSignedIn => 'You are not signed in.';

  @override
  String get hubErrorOauthNoRefreshToken => 'Please sign in again.';

  @override
  String get hubErrorOauthInitInvalid =>
      'Could not start login. Please try again.';

  @override
  String get hubErrorOauthCallbackInvalid =>
      'The login response is incomplete. Please try again.';

  @override
  String hubErrorOauthRefreshUnsupported(String displayName) {
    return '$displayName cannot be refreshed. Please sign in again.';
  }

  @override
  String get hubErrorTokenExchangeFailed =>
      'Could not complete sign-in with the provider.';

  @override
  String hubErrorBigmodelExchangeFailed(String code) {
    return 'Could not complete sign-in with the provider (code $code).';
  }

  @override
  String get hubErrorAccountSettingsChanged =>
      'Account settings changed. Please try again.';

  @override
  String get hubErrorDeviceNameLength =>
      'The device name must be 1 to 80 characters.';

  @override
  String get hubErrorWidgetStateInvalid => 'The widget state is not valid.';

  @override
  String get hubErrorInternal =>
      'Something went wrong. Please try again later.';

  @override
  String get hubErrorZaiOauthRequired => 'Sign in to Z.ai first.';

  @override
  String get hubErrorNoBigmodelApiKey => 'Add a BigModel API key first.';
}
