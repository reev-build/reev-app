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

  @override
  String signInStartTitle(String provider) {
    return 'Sign in with $provider';
  }

  @override
  String get signInStartBody =>
      'Use your existing plan instead of an API key. Your browser opens to finish.';

  @override
  String signInStartAction(String provider) {
    return 'Sign in with $provider';
  }

  @override
  String get signInStartingTitle => 'Preparing sign-in';

  @override
  String signInWaitingTitle(String provider) {
    return 'Waiting for $provider authentication...';
  }

  @override
  String get signInWaitingBody =>
      'Finish signing in in your browser. The app continues on its own.';

  @override
  String get signInLoopbackCaption => 'Listening for the browser on';

  @override
  String get signInOpenAgain => 'Open browser again';

  @override
  String get signInCopyLink => 'Copy link';

  @override
  String get signInLinkCopied => 'Copied';

  @override
  String get signInPasteToggle =>
      'Browser did not return? Paste the redirect URL';

  @override
  String get signInPasteTitle => 'Redirect URL';

  @override
  String get signInPasteBody =>
      'Copy the full address from the browser bar after signing in and paste it here.';

  @override
  String get signInPasteSubmit => 'Finish sign-in';

  @override
  String get signInCompletingTitle => 'Finishing sign-in';

  @override
  String get signInSuccessTitle => 'Signed in';

  @override
  String get signInSuccessBody => 'Account linked';

  @override
  String get signInDone => 'Done';

  @override
  String get signInErrorTitle => 'Sign-in failed';

  @override
  String get signInErrorDetails => 'Technical details';

  @override
  String get signInRetry => 'Try again';

  @override
  String get signInProgress => 'Waiting';

  @override
  String accountName(String provider) {
    return '$provider account';
  }

  @override
  String get accountSignedIn => 'Signed in';

  @override
  String get accountSignedOut => 'Signed out';

  @override
  String get accountExpired => 'Expired';

  @override
  String get accountActionSignIn => 'Sign in';

  @override
  String get accountActionSignOut => 'Sign out';

  @override
  String get accountActionSignInAgain => 'Sign in again';

  @override
  String get subagentsPageActiveTitle => 'Active subagents';

  @override
  String get subagentsPageSettingsTitle => 'Context management';

  @override
  String get subagentsPageThresholdTitle => 'Context threshold';

  @override
  String get subagentsPageThresholdHint =>
      'The chosen action runs when a run reaches this share of its window.';

  @override
  String get subagentsPageActionTitle => 'At the threshold';

  @override
  String get subagentsPageCompactTitle => 'Compact early';

  @override
  String get subagentsPageCompactBody =>
      'The agent summarizes its context and continues in place.';

  @override
  String get subagentsPageHandoffTitle => 'Close and hand off';

  @override
  String get subagentsPageHandoffBody =>
      'The agent closes and a new subagent starts with a summary.';

  @override
  String get subagentsPageOffTitle => 'Off';

  @override
  String get subagentsPageOffBody => 'No automatic action at the threshold.';

  @override
  String get subagentsPageMaxDepthTitle => 'Max nesting depth';

  @override
  String get subagentsPageMaxDepthHint =>
      'How many levels of subagents may nest.';

  @override
  String get subagentsPageDecrease => 'Decrease';

  @override
  String get subagentsPageIncrease => 'Increase';

  @override
  String get subagentsPageStop => 'Stop';

  @override
  String get subagentsPageHandoff => 'Hand off';

  @override
  String get stopConfirmTitle => 'Stop this subagent?';

  @override
  String stopConfirmBody(String runName) {
    return '$runName stops now and cannot resume where it left off.';
  }

  @override
  String get stopConfirmAction => 'Stop';

  @override
  String get stopConfirmCancel => 'Cancel';

  @override
  String get subagentsPageContextUsed => 'Context used';

  @override
  String get subagentsPageTokens => 'Tokens';

  @override
  String get subagentsPageOverThreshold => 'Over threshold';

  @override
  String get subagentsPageStateRunning => 'Running';

  @override
  String get subagentsPageStateStopping => 'Stopping';

  @override
  String get subagentsPageStateStopped => 'Stopped';

  @override
  String get subagentsPageStateHandedOff => 'Handed off';

  @override
  String get subagentsPageStateDone => 'Done';

  @override
  String get subagentsPageStateFailed => 'Failed';

  @override
  String get subagentsPageEmptyTitle => 'No active subagents';

  @override
  String get subagentsPageErrorTitle => 'Could not load subagents';

  @override
  String get subagentsPageOffline => 'Offline';

  @override
  String get reviewScanSecrets => 'Scan secrets';

  @override
  String get reviewCreatePr => 'Create PR';

  @override
  String get reviewOpenPr => 'Open PR';

  @override
  String get reviewCiLabel => 'CI';

  @override
  String get reviewCiNone => 'No checks';

  @override
  String get reviewCiPending => 'Pending';

  @override
  String get reviewCiPassing => 'Passing';

  @override
  String get reviewCiFailing => 'Failing';

  @override
  String get reviewSecretsScanFailed =>
      'Secret scan failed; commit is disabled';

  @override
  String reviewCiStatus(String status) {
    return 'CI: $status';
  }

  @override
  String reviewSummary(int count, int added, int removed) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files changed',
      one: '$count file changed',
    );
    return '$_temp0, +$added -$removed';
  }

  @override
  String reviewSummaryCounts(int added, int removed) {
    return '+$added -$removed';
  }

  @override
  String get reviewTitle => 'Review';

  @override
  String get reviewFilesTitle => 'Changed files';

  @override
  String get reviewKindAdded => 'Added';

  @override
  String get reviewKindModified => 'Modified';

  @override
  String get reviewKindDeleted => 'Deleted';

  @override
  String get reviewKindRenamed => 'Renamed';

  @override
  String get reviewKindBinary => 'Binary';

  @override
  String get reviewApply => 'Apply';

  @override
  String get reviewDiscard => 'Discard';

  @override
  String get reviewDecisionApplied => 'Applied';

  @override
  String get reviewDecisionDiscarded => 'Discarded';

  @override
  String get reviewDiscardConfirmTitle => 'Discard changes?';

  @override
  String reviewDiscardConfirmBody(String path) {
    return 'Changes to $path will be discarded and cannot be recovered.';
  }

  @override
  String get reviewDiscardConfirmAction => 'Discard';

  @override
  String get reviewShowChanges => 'Show changes';

  @override
  String get reviewHideChanges => 'Hide changes';

  @override
  String get reviewBinaryNote => 'Binary file, no diff to show.';

  @override
  String get reviewNoHunksNote => 'No changes to show.';

  @override
  String get reviewLineAdded => 'Added line';

  @override
  String get reviewLineRemoved => 'Removed line';

  @override
  String get reviewSecretsTitle => 'Possible secrets found';

  @override
  String get reviewSecretsBody =>
      'Remove these values before committing. Commit stays disabled until then.';

  @override
  String reviewSecretLine(int n) {
    return 'Line $n';
  }

  @override
  String get reviewCommitBlockedNote =>
      'Commit is blocked by the secrets above.';

  @override
  String get reviewPageCreatePr => 'Create pull request';

  @override
  String get reviewPagePrCreated => 'Pull request created';

  @override
  String get reviewPageOpenPr => 'Open in browser';

  @override
  String get reviewPageCiNone => 'No checks';

  @override
  String get reviewPageCiPending => 'Checks running';

  @override
  String get reviewPageCiPassing => 'Checks passing';

  @override
  String get reviewPageCiFailing => 'A check failed';

  @override
  String get reviewCiLogTitle => 'Failed log tail';

  @override
  String get reviewEmptyTitle => 'Nothing to review';

  @override
  String get reviewErrorTitle => 'Could not load the review';

  @override
  String get reviewOffline => 'Offline';

  @override
  String get reviewProgress => 'Working';

  @override
  String get reviewPrSheetTitle => 'Create pull request';

  @override
  String get reviewPrTitleField => 'Title';

  @override
  String get reviewPrBodyField => 'Description';

  @override
  String get reviewPrBaseField => 'Base branch';

  @override
  String get reviewPrHeadField => 'Head branch';

  @override
  String get reviewPrSubmit => 'Create';

  @override
  String get reviewPrBusy => 'Creating pull request...';

  @override
  String get reviewPrError => 'Could not create the pull request. Try again.';

  @override
  String get reviewRestoreTitle => 'Restore files?';

  @override
  String get reviewRestoreBody =>
      'These changes will be made to the files in your workspace.';

  @override
  String get reviewRestoreEdited => 'Edited';

  @override
  String get reviewRestoreDeleted => 'Deleted';

  @override
  String get reviewRestoreCreated => 'Created';

  @override
  String get reviewRestoreEmpty => 'No file changes to restore';

  @override
  String get pluginPaneRefresh => 'Refresh';

  @override
  String get pluginPaneExpand => 'Expand pane';

  @override
  String get pluginPaneCollapse => 'Collapse pane';

  @override
  String get pluginPaneClose => 'Close';

  @override
  String get pluginPaneSandbox => 'Sandboxed';

  @override
  String get pluginPaneLoadingTitle => 'Loading app...';

  @override
  String get pluginPaneProgress => 'Loading';

  @override
  String get pluginPaneInstallTitle => 'This app needs to be installed';

  @override
  String get pluginPaneInstallBody =>
      'The app is downloaded and runs in a sandbox. It cannot reach your files.';

  @override
  String get pluginPaneInstall => 'Install';

  @override
  String get pluginPaneInstalling => 'Installing...';

  @override
  String get pluginPaneErrorTitle => 'Could not show the app';

  @override
  String get pluginPaneRetry => 'Try again';

  @override
  String get pluginPaneEmptyTitle => 'Nothing to show yet';

  @override
  String get pluginPaneEmptyBody =>
      'The plugin UI appears here when its tool runs.';

  @override
  String get pluginPaneErrorTimeout => 'The app UI took too long to load.';

  @override
  String pluginPaneSourceFrom(String name) {
    return 'From plugin $name';
  }

  @override
  String pluginPaneInstallSummary(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count packages',
      one: '$count package',
    );
    return '$_temp0 · $size';
  }

  @override
  String pluginPaneSizeBytes(String value) {
    return '$value B';
  }

  @override
  String pluginPaneSizeKb(String value) {
    return '$value KB';
  }

  @override
  String pluginPaneSizeMb(String value) {
    return '$value MB';
  }

  @override
  String pluginPaneSizeGb(String value) {
    return '$value GB';
  }

  @override
  String get connectTitle => 'Connect to your server';

  @override
  String get connectBody =>
      'Enter the address and access token of your Reev server.';

  @override
  String get connectUrlLabel => 'Server address';

  @override
  String get connectTokenLabel => 'Access token';

  @override
  String get connectOriginLabel => 'Origin (optional)';

  @override
  String get connectErrEmpty => 'Enter the server address.';

  @override
  String get connectErrUrl => 'That is not a valid address.';

  @override
  String get connectErrScheme =>
      'Use a ws://, wss://, http:// or https:// address.';

  @override
  String get connectErrToken => 'Enter the access token.';

  @override
  String get connectRelayUnsupported =>
      'Hosted-relay links aren\'t supported in this build. Use your server\'s direct address and token.';

  @override
  String get homeWorkspacesLoading => 'Loading workspaces…';

  @override
  String get homeWorkspacesEmpty => 'This server has no workspaces.';

  @override
  String get homeWorkspacesFailed => 'Could not load workspaces.';

  @override
  String get homeChangeServer => 'Change server';

  @override
  String get sidePaneNoWorkspace => 'No active workspace';

  @override
  String get sidePaneTabUnavailable => 'This tab type is not available yet';

  @override
  String get sidePaneNoFiles => 'No files to show';

  @override
  String get sidePaneNoFilesHint =>
      'Workspace files appear here once connected';

  @override
  String get sidePaneSemantics => 'Side pane';

  @override
  String get terminalStartFailed => 'Could not start the terminal';

  @override
  String get terminalUnavailable => 'Terminal unavailable';

  @override
  String get terminalLocalShellHint =>
      'Interactive local shell. The agent\'s command runs appear in the chat, not here.';

  @override
  String terminalExitedWithCode(String code) {
    return 'Process exited (code $code)';
  }

  @override
  String get terminalRun => 'Run';

  @override
  String tableSaved(String name) {
    return 'Saved $name';
  }

  @override
  String get userInputHint => 'Type your answer';

  @override
  String get userInputSkip => 'Skip';

  @override
  String get userInputOther => 'Other';

  @override
  String get userInputDismiss => 'Dismiss';

  @override
  String get mdImageLabel => 'Image';

  @override
  String get mdFileLabel => 'File';

  @override
  String get mdOpenImage => 'Open image full screen';

  @override
  String get mdTableWrap => 'Toggle cell wrap';
}
