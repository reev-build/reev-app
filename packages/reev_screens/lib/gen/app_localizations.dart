import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_ar.dart';
import 'app_localizations_en.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of ScreensL10n
/// returned by `ScreensL10n.of(context)`.
///
/// Applications need to include `ScreensL10n.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'gen/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: ScreensL10n.localizationsDelegates,
///   supportedLocales: ScreensL10n.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the ScreensL10n.supportedLocales
/// property.
abstract class ScreensL10n {
  ScreensL10n(String locale)
      : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static ScreensL10n of(BuildContext context) {
    return Localizations.of<ScreensL10n>(context, ScreensL10n)!;
  }

  static const LocalizationsDelegate<ScreensL10n> delegate =
      _ScreensL10nDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
    delegate,
    GlobalMaterialLocalizations.delegate,
    GlobalCupertinoLocalizations.delegate,
    GlobalWidgetsLocalizations.delegate,
  ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('ar'),
    Locale('en')
  ];

  /// No description provided for @screensRetry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get screensRetry;

  /// No description provided for @screensCancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get screensCancel;

  /// No description provided for @screensEdit.
  ///
  /// In en, this message translates to:
  /// **'Edit'**
  String get screensEdit;

  /// No description provided for @screensOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline - showing cached data'**
  String get screensOffline;

  /// No description provided for @screensExpand.
  ///
  /// In en, this message translates to:
  /// **'Expand'**
  String get screensExpand;

  /// No description provided for @screensCollapse.
  ///
  /// In en, this message translates to:
  /// **'Collapse'**
  String get screensCollapse;

  /// No description provided for @automationsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No automations yet'**
  String get automationsEmptyTitle;

  /// No description provided for @automationsErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load automations'**
  String get automationsErrorTitle;

  /// No description provided for @automationsHistory.
  ///
  /// In en, this message translates to:
  /// **'Run history'**
  String get automationsHistory;

  /// No description provided for @automationsEditTooltip.
  ///
  /// In en, this message translates to:
  /// **'Edit {name}'**
  String automationsEditTooltip(String name);

  /// No description provided for @automationsRunSuccess.
  ///
  /// In en, this message translates to:
  /// **'Success'**
  String get automationsRunSuccess;

  /// No description provided for @automationsRunFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get automationsRunFailed;

  /// No description provided for @automationsRunRunning.
  ///
  /// In en, this message translates to:
  /// **'Running'**
  String get automationsRunRunning;

  /// No description provided for @automationsRunSkipped.
  ///
  /// In en, this message translates to:
  /// **'Skipped'**
  String get automationsRunSkipped;

  /// No description provided for @automationsScheduleNext.
  ///
  /// In en, this message translates to:
  /// **'{schedule} - {next}'**
  String automationsScheduleNext(String schedule, String next);

  /// No description provided for @rewindEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing to rewind'**
  String get rewindEmptyTitle;

  /// No description provided for @rewindErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load turns'**
  String get rewindErrorTitle;

  /// No description provided for @rewindTurn.
  ///
  /// In en, this message translates to:
  /// **'Turn {n}'**
  String rewindTurn(int n);

  /// No description provided for @rewindTurnDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get rewindTurnDone;

  /// No description provided for @rewindTurnCurrent.
  ///
  /// In en, this message translates to:
  /// **'Current'**
  String get rewindTurnCurrent;

  /// No description provided for @rewindTurnUpcoming.
  ///
  /// In en, this message translates to:
  /// **'Upcoming'**
  String get rewindTurnUpcoming;

  /// No description provided for @rewindTurnFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get rewindTurnFailed;

  /// No description provided for @rewindTurnSelected.
  ///
  /// In en, this message translates to:
  /// **'Selected'**
  String get rewindTurnSelected;

  /// No description provided for @rewindConflictTitle.
  ///
  /// In en, this message translates to:
  /// **'Newer local changes'**
  String get rewindConflictTitle;

  /// No description provided for @rewindConflictKeep.
  ///
  /// In en, this message translates to:
  /// **'Keep both'**
  String get rewindConflictKeep;

  /// No description provided for @rewindConflictOverwrite.
  ///
  /// In en, this message translates to:
  /// **'Overwrite local'**
  String get rewindConflictOverwrite;

  /// No description provided for @rewindChangeAdded.
  ///
  /// In en, this message translates to:
  /// **'Added'**
  String get rewindChangeAdded;

  /// No description provided for @rewindChangeModified.
  ///
  /// In en, this message translates to:
  /// **'Modified'**
  String get rewindChangeModified;

  /// No description provided for @rewindChangeDeleted.
  ///
  /// In en, this message translates to:
  /// **'Deleted'**
  String get rewindChangeDeleted;

  /// No description provided for @rewindLines.
  ///
  /// In en, this message translates to:
  /// **'+{added} -{removed}'**
  String rewindLines(int added, int removed);

  /// No description provided for @rewindFilesWillChange.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} file will be restored} other{{count} files will be restored}}'**
  String rewindFilesWillChange(int count);

  /// No description provided for @subagentsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No subagents running'**
  String get subagentsEmptyTitle;

  /// No description provided for @subagentsErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load subagents'**
  String get subagentsErrorTitle;

  /// No description provided for @subagentsCancelTooltip.
  ///
  /// In en, this message translates to:
  /// **'Cancel {name}'**
  String subagentsCancelTooltip(String name);

  /// No description provided for @subagentQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued'**
  String get subagentQueued;

  /// No description provided for @subagentRunning.
  ///
  /// In en, this message translates to:
  /// **'Running'**
  String get subagentRunning;

  /// No description provided for @subagentDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get subagentDone;

  /// No description provided for @subagentFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get subagentFailed;

  /// No description provided for @subagentCanceled.
  ///
  /// In en, this message translates to:
  /// **'Canceled'**
  String get subagentCanceled;

  /// No description provided for @usageEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No usage yet'**
  String get usageEmptyTitle;

  /// No description provided for @usageErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load usage'**
  String get usageErrorTitle;

  /// No description provided for @usageSectionDaily.
  ///
  /// In en, this message translates to:
  /// **'Daily'**
  String get usageSectionDaily;

  /// No description provided for @usageSectionSession.
  ///
  /// In en, this message translates to:
  /// **'Session metrics'**
  String get usageSectionSession;

  /// No description provided for @usageChartDailyCost.
  ///
  /// In en, this message translates to:
  /// **'Daily cost'**
  String get usageChartDailyCost;

  /// No description provided for @usageStatTokens.
  ///
  /// In en, this message translates to:
  /// **'Tokens'**
  String get usageStatTokens;

  /// No description provided for @usageStatCost.
  ///
  /// In en, this message translates to:
  /// **'Cost'**
  String get usageStatCost;

  /// No description provided for @usageStatSessions.
  ///
  /// In en, this message translates to:
  /// **'Sessions'**
  String get usageStatSessions;

  /// No description provided for @usageStatRequests.
  ///
  /// In en, this message translates to:
  /// **'Requests'**
  String get usageStatRequests;

  /// No description provided for @notificationsSystem.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get notificationsSystem;

  /// No description provided for @notificationsPermissions.
  ///
  /// In en, this message translates to:
  /// **'Permissions'**
  String get notificationsPermissions;

  /// No description provided for @notificationsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No notifications'**
  String get notificationsEmptyTitle;

  /// No description provided for @notificationsErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load notifications'**
  String get notificationsErrorTitle;

  /// No description provided for @integrationsConnect.
  ///
  /// In en, this message translates to:
  /// **'Connect'**
  String get integrationsConnect;

  /// No description provided for @integrationsDisconnect.
  ///
  /// In en, this message translates to:
  /// **'Disconnect'**
  String get integrationsDisconnect;

  /// No description provided for @integrationsConnected.
  ///
  /// In en, this message translates to:
  /// **'Connected'**
  String get integrationsConnected;

  /// No description provided for @integrationsConnecting.
  ///
  /// In en, this message translates to:
  /// **'Connecting'**
  String get integrationsConnecting;

  /// No description provided for @integrationsFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get integrationsFailed;

  /// No description provided for @integrationsDisconnected.
  ///
  /// In en, this message translates to:
  /// **'Disconnected'**
  String get integrationsDisconnected;

  /// No description provided for @integrationsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing here yet'**
  String get integrationsEmptyTitle;

  /// No description provided for @integrationsErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load'**
  String get integrationsErrorTitle;

  /// No description provided for @integrationsToolsCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} tool} other{{count} tools}}'**
  String integrationsToolsCount(int count);

  /// No description provided for @hubErrorOauthFlowExpired.
  ///
  /// In en, this message translates to:
  /// **'Login expired. Please try again.'**
  String get hubErrorOauthFlowExpired;

  /// No description provided for @hubErrorOauthFlowSuperseded.
  ///
  /// In en, this message translates to:
  /// **'Replaced by a newer login request.'**
  String get hubErrorOauthFlowSuperseded;

  /// No description provided for @hubErrorOauthNoActiveProvider.
  ///
  /// In en, this message translates to:
  /// **'No login provider is available.'**
  String get hubErrorOauthNoActiveProvider;

  /// No description provided for @hubErrorNotSignedIn.
  ///
  /// In en, this message translates to:
  /// **'You are not signed in.'**
  String get hubErrorNotSignedIn;

  /// No description provided for @hubErrorOauthNoRefreshToken.
  ///
  /// In en, this message translates to:
  /// **'Please sign in again.'**
  String get hubErrorOauthNoRefreshToken;

  /// No description provided for @hubErrorOauthInitInvalid.
  ///
  /// In en, this message translates to:
  /// **'Could not start login. Please try again.'**
  String get hubErrorOauthInitInvalid;

  /// No description provided for @hubErrorOauthCallbackInvalid.
  ///
  /// In en, this message translates to:
  /// **'The login response is incomplete. Please try again.'**
  String get hubErrorOauthCallbackInvalid;

  /// No description provided for @hubErrorOauthRefreshUnsupported.
  ///
  /// In en, this message translates to:
  /// **'{displayName} cannot be refreshed. Please sign in again.'**
  String hubErrorOauthRefreshUnsupported(String displayName);

  /// No description provided for @hubErrorTokenExchangeFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not complete sign-in with the provider.'**
  String get hubErrorTokenExchangeFailed;

  /// No description provided for @hubErrorBigmodelExchangeFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not complete sign-in with the provider (code {code}).'**
  String hubErrorBigmodelExchangeFailed(String code);

  /// No description provided for @hubErrorAccountSettingsChanged.
  ///
  /// In en, this message translates to:
  /// **'Account settings changed. Please try again.'**
  String get hubErrorAccountSettingsChanged;

  /// No description provided for @hubErrorDeviceNameLength.
  ///
  /// In en, this message translates to:
  /// **'The device name must be 1 to 80 characters.'**
  String get hubErrorDeviceNameLength;

  /// No description provided for @hubErrorWidgetStateInvalid.
  ///
  /// In en, this message translates to:
  /// **'The widget state is not valid.'**
  String get hubErrorWidgetStateInvalid;

  /// No description provided for @hubErrorInternal.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong. Please try again later.'**
  String get hubErrorInternal;

  /// No description provided for @hubErrorZaiOauthRequired.
  ///
  /// In en, this message translates to:
  /// **'Sign in to Z.ai first.'**
  String get hubErrorZaiOauthRequired;

  /// No description provided for @hubErrorNoBigmodelApiKey.
  ///
  /// In en, this message translates to:
  /// **'Add a BigModel API key first.'**
  String get hubErrorNoBigmodelApiKey;

  /// No description provided for @signInStartTitle.
  ///
  /// In en, this message translates to:
  /// **'Sign in with {provider}'**
  String signInStartTitle(String provider);

  /// No description provided for @signInStartBody.
  ///
  /// In en, this message translates to:
  /// **'Use your existing plan instead of an API key. Your browser opens to finish.'**
  String get signInStartBody;

  /// No description provided for @signInStartAction.
  ///
  /// In en, this message translates to:
  /// **'Sign in with {provider}'**
  String signInStartAction(String provider);

  /// No description provided for @signInStartingTitle.
  ///
  /// In en, this message translates to:
  /// **'Preparing sign-in'**
  String get signInStartingTitle;

  /// No description provided for @signInWaitingTitle.
  ///
  /// In en, this message translates to:
  /// **'Waiting for {provider} authentication...'**
  String signInWaitingTitle(String provider);

  /// No description provided for @signInWaitingBody.
  ///
  /// In en, this message translates to:
  /// **'Finish signing in in your browser. The app continues on its own.'**
  String get signInWaitingBody;

  /// No description provided for @signInLoopbackCaption.
  ///
  /// In en, this message translates to:
  /// **'Listening for the browser on'**
  String get signInLoopbackCaption;

  /// No description provided for @signInOpenAgain.
  ///
  /// In en, this message translates to:
  /// **'Open browser again'**
  String get signInOpenAgain;

  /// No description provided for @signInCopyLink.
  ///
  /// In en, this message translates to:
  /// **'Copy link'**
  String get signInCopyLink;

  /// No description provided for @signInLinkCopied.
  ///
  /// In en, this message translates to:
  /// **'Copied'**
  String get signInLinkCopied;

  /// No description provided for @signInPasteToggle.
  ///
  /// In en, this message translates to:
  /// **'Browser did not return? Paste the redirect URL'**
  String get signInPasteToggle;

  /// No description provided for @signInPasteTitle.
  ///
  /// In en, this message translates to:
  /// **'Redirect URL'**
  String get signInPasteTitle;

  /// No description provided for @signInPasteBody.
  ///
  /// In en, this message translates to:
  /// **'Copy the full address from the browser bar after signing in and paste it here.'**
  String get signInPasteBody;

  /// No description provided for @signInPasteSubmit.
  ///
  /// In en, this message translates to:
  /// **'Finish sign-in'**
  String get signInPasteSubmit;

  /// No description provided for @signInCompletingTitle.
  ///
  /// In en, this message translates to:
  /// **'Finishing sign-in'**
  String get signInCompletingTitle;

  /// No description provided for @signInSuccessTitle.
  ///
  /// In en, this message translates to:
  /// **'Signed in'**
  String get signInSuccessTitle;

  /// No description provided for @signInSuccessBody.
  ///
  /// In en, this message translates to:
  /// **'Account linked'**
  String get signInSuccessBody;

  /// No description provided for @signInDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get signInDone;

  /// No description provided for @signInErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Sign-in failed'**
  String get signInErrorTitle;

  /// No description provided for @signInErrorDetails.
  ///
  /// In en, this message translates to:
  /// **'Technical details'**
  String get signInErrorDetails;

  /// No description provided for @signInRetry.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get signInRetry;

  /// No description provided for @signInProgress.
  ///
  /// In en, this message translates to:
  /// **'Waiting'**
  String get signInProgress;

  /// No description provided for @accountName.
  ///
  /// In en, this message translates to:
  /// **'{provider} account'**
  String accountName(String provider);

  /// No description provided for @accountSignedIn.
  ///
  /// In en, this message translates to:
  /// **'Signed in'**
  String get accountSignedIn;

  /// No description provided for @accountSignedOut.
  ///
  /// In en, this message translates to:
  /// **'Signed out'**
  String get accountSignedOut;

  /// No description provided for @accountExpired.
  ///
  /// In en, this message translates to:
  /// **'Expired'**
  String get accountExpired;

  /// No description provided for @accountActionSignIn.
  ///
  /// In en, this message translates to:
  /// **'Sign in'**
  String get accountActionSignIn;

  /// No description provided for @accountActionSignOut.
  ///
  /// In en, this message translates to:
  /// **'Sign out'**
  String get accountActionSignOut;

  /// No description provided for @accountActionSignInAgain.
  ///
  /// In en, this message translates to:
  /// **'Sign in again'**
  String get accountActionSignInAgain;

  /// No description provided for @subagentsPageActiveTitle.
  ///
  /// In en, this message translates to:
  /// **'Active subagents'**
  String get subagentsPageActiveTitle;

  /// No description provided for @subagentsPageSettingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Context management'**
  String get subagentsPageSettingsTitle;

  /// No description provided for @subagentsPageThresholdTitle.
  ///
  /// In en, this message translates to:
  /// **'Context threshold'**
  String get subagentsPageThresholdTitle;

  /// No description provided for @subagentsPageThresholdHint.
  ///
  /// In en, this message translates to:
  /// **'The chosen action runs when a run reaches this share of its window.'**
  String get subagentsPageThresholdHint;

  /// No description provided for @subagentsPageActionTitle.
  ///
  /// In en, this message translates to:
  /// **'At the threshold'**
  String get subagentsPageActionTitle;

  /// No description provided for @subagentsPageCompactTitle.
  ///
  /// In en, this message translates to:
  /// **'Compact early'**
  String get subagentsPageCompactTitle;

  /// No description provided for @subagentsPageCompactBody.
  ///
  /// In en, this message translates to:
  /// **'The agent summarizes its context and continues in place.'**
  String get subagentsPageCompactBody;

  /// No description provided for @subagentsPageHandoffTitle.
  ///
  /// In en, this message translates to:
  /// **'Close and hand off'**
  String get subagentsPageHandoffTitle;

  /// No description provided for @subagentsPageHandoffBody.
  ///
  /// In en, this message translates to:
  /// **'The agent closes and a new subagent starts with a summary.'**
  String get subagentsPageHandoffBody;

  /// No description provided for @subagentsPageOffTitle.
  ///
  /// In en, this message translates to:
  /// **'Off'**
  String get subagentsPageOffTitle;

  /// No description provided for @subagentsPageOffBody.
  ///
  /// In en, this message translates to:
  /// **'No automatic action at the threshold.'**
  String get subagentsPageOffBody;

  /// No description provided for @subagentsPageMaxDepthTitle.
  ///
  /// In en, this message translates to:
  /// **'Max nesting depth'**
  String get subagentsPageMaxDepthTitle;

  /// No description provided for @subagentsPageMaxDepthHint.
  ///
  /// In en, this message translates to:
  /// **'How many levels of subagents may nest.'**
  String get subagentsPageMaxDepthHint;

  /// No description provided for @subagentsPageDecrease.
  ///
  /// In en, this message translates to:
  /// **'Decrease'**
  String get subagentsPageDecrease;

  /// No description provided for @subagentsPageIncrease.
  ///
  /// In en, this message translates to:
  /// **'Increase'**
  String get subagentsPageIncrease;

  /// No description provided for @subagentsPageStop.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get subagentsPageStop;

  /// No description provided for @subagentsPageHandoff.
  ///
  /// In en, this message translates to:
  /// **'Hand off'**
  String get subagentsPageHandoff;

  /// No description provided for @stopConfirmTitle.
  ///
  /// In en, this message translates to:
  /// **'Stop this subagent?'**
  String get stopConfirmTitle;

  /// No description provided for @stopConfirmBody.
  ///
  /// In en, this message translates to:
  /// **'{runName} stops now and cannot resume where it left off.'**
  String stopConfirmBody(String runName);

  /// No description provided for @stopConfirmAction.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get stopConfirmAction;

  /// No description provided for @stopConfirmCancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get stopConfirmCancel;

  /// No description provided for @subagentsPageContextUsed.
  ///
  /// In en, this message translates to:
  /// **'Context used'**
  String get subagentsPageContextUsed;

  /// No description provided for @subagentsPageTokens.
  ///
  /// In en, this message translates to:
  /// **'Tokens'**
  String get subagentsPageTokens;

  /// No description provided for @subagentsPageOverThreshold.
  ///
  /// In en, this message translates to:
  /// **'Over threshold'**
  String get subagentsPageOverThreshold;

  /// No description provided for @subagentsPageStateRunning.
  ///
  /// In en, this message translates to:
  /// **'Running'**
  String get subagentsPageStateRunning;

  /// No description provided for @subagentsPageStateStopping.
  ///
  /// In en, this message translates to:
  /// **'Stopping'**
  String get subagentsPageStateStopping;

  /// No description provided for @subagentsPageStateStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped'**
  String get subagentsPageStateStopped;

  /// No description provided for @subagentsPageStateHandedOff.
  ///
  /// In en, this message translates to:
  /// **'Handed off'**
  String get subagentsPageStateHandedOff;

  /// No description provided for @subagentsPageStateDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get subagentsPageStateDone;

  /// No description provided for @subagentsPageStateFailed.
  ///
  /// In en, this message translates to:
  /// **'Failed'**
  String get subagentsPageStateFailed;

  /// No description provided for @subagentsPageEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No active subagents'**
  String get subagentsPageEmptyTitle;

  /// No description provided for @subagentsPageErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load subagents'**
  String get subagentsPageErrorTitle;

  /// No description provided for @subagentsPageOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline'**
  String get subagentsPageOffline;

  /// No description provided for @reviewScanSecrets.
  ///
  /// In en, this message translates to:
  /// **'Scan secrets'**
  String get reviewScanSecrets;

  /// No description provided for @reviewCreatePr.
  ///
  /// In en, this message translates to:
  /// **'Create PR'**
  String get reviewCreatePr;

  /// No description provided for @reviewOpenPr.
  ///
  /// In en, this message translates to:
  /// **'Open PR'**
  String get reviewOpenPr;

  /// No description provided for @reviewCiLabel.
  ///
  /// In en, this message translates to:
  /// **'CI'**
  String get reviewCiLabel;

  /// No description provided for @reviewCiNone.
  ///
  /// In en, this message translates to:
  /// **'No checks'**
  String get reviewCiNone;

  /// No description provided for @reviewCiPending.
  ///
  /// In en, this message translates to:
  /// **'Pending'**
  String get reviewCiPending;

  /// No description provided for @reviewCiPassing.
  ///
  /// In en, this message translates to:
  /// **'Passing'**
  String get reviewCiPassing;

  /// No description provided for @reviewCiFailing.
  ///
  /// In en, this message translates to:
  /// **'Failing'**
  String get reviewCiFailing;

  /// No description provided for @reviewSecretsScanFailed.
  ///
  /// In en, this message translates to:
  /// **'Secret scan failed; commit is disabled'**
  String get reviewSecretsScanFailed;

  /// No description provided for @reviewCiStatus.
  ///
  /// In en, this message translates to:
  /// **'CI: {status}'**
  String reviewCiStatus(String status);

  /// No description provided for @reviewSummary.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} file changed} other{{count} files changed}}, +{added} -{removed}'**
  String reviewSummary(int count, int added, int removed);

  /// No description provided for @reviewSummaryCounts.
  ///
  /// In en, this message translates to:
  /// **'+{added} -{removed}'**
  String reviewSummaryCounts(int added, int removed);

  /// No description provided for @reviewTitle.
  ///
  /// In en, this message translates to:
  /// **'Review'**
  String get reviewTitle;

  /// No description provided for @reviewFilesTitle.
  ///
  /// In en, this message translates to:
  /// **'Changed files'**
  String get reviewFilesTitle;

  /// No description provided for @reviewKindAdded.
  ///
  /// In en, this message translates to:
  /// **'Added'**
  String get reviewKindAdded;

  /// No description provided for @reviewKindModified.
  ///
  /// In en, this message translates to:
  /// **'Modified'**
  String get reviewKindModified;

  /// No description provided for @reviewKindDeleted.
  ///
  /// In en, this message translates to:
  /// **'Deleted'**
  String get reviewKindDeleted;

  /// No description provided for @reviewKindRenamed.
  ///
  /// In en, this message translates to:
  /// **'Renamed'**
  String get reviewKindRenamed;

  /// No description provided for @reviewKindBinary.
  ///
  /// In en, this message translates to:
  /// **'Binary'**
  String get reviewKindBinary;

  /// No description provided for @reviewApply.
  ///
  /// In en, this message translates to:
  /// **'Apply'**
  String get reviewApply;

  /// No description provided for @reviewDiscard.
  ///
  /// In en, this message translates to:
  /// **'Discard'**
  String get reviewDiscard;

  /// No description provided for @reviewDecisionApplied.
  ///
  /// In en, this message translates to:
  /// **'Applied'**
  String get reviewDecisionApplied;

  /// No description provided for @reviewDecisionDiscarded.
  ///
  /// In en, this message translates to:
  /// **'Discarded'**
  String get reviewDecisionDiscarded;

  /// No description provided for @reviewDiscardConfirmTitle.
  ///
  /// In en, this message translates to:
  /// **'Discard changes?'**
  String get reviewDiscardConfirmTitle;

  /// No description provided for @reviewDiscardConfirmBody.
  ///
  /// In en, this message translates to:
  /// **'Changes to {path} will be discarded and cannot be recovered.'**
  String reviewDiscardConfirmBody(String path);

  /// No description provided for @reviewDiscardConfirmAction.
  ///
  /// In en, this message translates to:
  /// **'Discard'**
  String get reviewDiscardConfirmAction;

  /// No description provided for @reviewShowChanges.
  ///
  /// In en, this message translates to:
  /// **'Show changes'**
  String get reviewShowChanges;

  /// No description provided for @reviewHideChanges.
  ///
  /// In en, this message translates to:
  /// **'Hide changes'**
  String get reviewHideChanges;

  /// No description provided for @reviewBinaryNote.
  ///
  /// In en, this message translates to:
  /// **'Binary file, no diff to show.'**
  String get reviewBinaryNote;

  /// No description provided for @reviewNoHunksNote.
  ///
  /// In en, this message translates to:
  /// **'No changes to show.'**
  String get reviewNoHunksNote;

  /// No description provided for @reviewLineAdded.
  ///
  /// In en, this message translates to:
  /// **'Added line'**
  String get reviewLineAdded;

  /// No description provided for @reviewLineRemoved.
  ///
  /// In en, this message translates to:
  /// **'Removed line'**
  String get reviewLineRemoved;

  /// No description provided for @reviewSecretsTitle.
  ///
  /// In en, this message translates to:
  /// **'Possible secrets found'**
  String get reviewSecretsTitle;

  /// No description provided for @reviewSecretsBody.
  ///
  /// In en, this message translates to:
  /// **'Remove these values before committing. Commit stays disabled until then.'**
  String get reviewSecretsBody;

  /// No description provided for @reviewSecretLine.
  ///
  /// In en, this message translates to:
  /// **'Line {n}'**
  String reviewSecretLine(int n);

  /// No description provided for @reviewCommitBlockedNote.
  ///
  /// In en, this message translates to:
  /// **'Commit is blocked by the secrets above.'**
  String get reviewCommitBlockedNote;

  /// No description provided for @reviewPageCreatePr.
  ///
  /// In en, this message translates to:
  /// **'Create pull request'**
  String get reviewPageCreatePr;

  /// No description provided for @reviewPagePrCreated.
  ///
  /// In en, this message translates to:
  /// **'Pull request created'**
  String get reviewPagePrCreated;

  /// No description provided for @reviewPageOpenPr.
  ///
  /// In en, this message translates to:
  /// **'Open in browser'**
  String get reviewPageOpenPr;

  /// No description provided for @reviewPageCiNone.
  ///
  /// In en, this message translates to:
  /// **'No checks'**
  String get reviewPageCiNone;

  /// No description provided for @reviewPageCiPending.
  ///
  /// In en, this message translates to:
  /// **'Checks running'**
  String get reviewPageCiPending;

  /// No description provided for @reviewPageCiPassing.
  ///
  /// In en, this message translates to:
  /// **'Checks passing'**
  String get reviewPageCiPassing;

  /// No description provided for @reviewPageCiFailing.
  ///
  /// In en, this message translates to:
  /// **'A check failed'**
  String get reviewPageCiFailing;

  /// No description provided for @reviewCiLogTitle.
  ///
  /// In en, this message translates to:
  /// **'Failed log tail'**
  String get reviewCiLogTitle;

  /// No description provided for @reviewEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing to review'**
  String get reviewEmptyTitle;

  /// No description provided for @reviewErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not load the review'**
  String get reviewErrorTitle;

  /// No description provided for @reviewOffline.
  ///
  /// In en, this message translates to:
  /// **'Offline'**
  String get reviewOffline;

  /// No description provided for @reviewProgress.
  ///
  /// In en, this message translates to:
  /// **'Working'**
  String get reviewProgress;

  /// No description provided for @reviewPrSheetTitle.
  ///
  /// In en, this message translates to:
  /// **'Create pull request'**
  String get reviewPrSheetTitle;

  /// No description provided for @reviewPrTitleField.
  ///
  /// In en, this message translates to:
  /// **'Title'**
  String get reviewPrTitleField;

  /// No description provided for @reviewPrBodyField.
  ///
  /// In en, this message translates to:
  /// **'Description'**
  String get reviewPrBodyField;

  /// No description provided for @reviewPrBaseField.
  ///
  /// In en, this message translates to:
  /// **'Base branch'**
  String get reviewPrBaseField;

  /// No description provided for @reviewPrHeadField.
  ///
  /// In en, this message translates to:
  /// **'Head branch'**
  String get reviewPrHeadField;

  /// No description provided for @reviewPrSubmit.
  ///
  /// In en, this message translates to:
  /// **'Create'**
  String get reviewPrSubmit;

  /// No description provided for @reviewPrBusy.
  ///
  /// In en, this message translates to:
  /// **'Creating pull request...'**
  String get reviewPrBusy;

  /// No description provided for @reviewPrError.
  ///
  /// In en, this message translates to:
  /// **'Could not create the pull request. Try again.'**
  String get reviewPrError;

  /// No description provided for @reviewRestoreTitle.
  ///
  /// In en, this message translates to:
  /// **'Restore files?'**
  String get reviewRestoreTitle;

  /// No description provided for @reviewRestoreBody.
  ///
  /// In en, this message translates to:
  /// **'These changes will be made to the files in your workspace.'**
  String get reviewRestoreBody;

  /// No description provided for @reviewRestoreEdited.
  ///
  /// In en, this message translates to:
  /// **'Edited'**
  String get reviewRestoreEdited;

  /// No description provided for @reviewRestoreDeleted.
  ///
  /// In en, this message translates to:
  /// **'Deleted'**
  String get reviewRestoreDeleted;

  /// No description provided for @reviewRestoreCreated.
  ///
  /// In en, this message translates to:
  /// **'Created'**
  String get reviewRestoreCreated;

  /// No description provided for @reviewRestoreEmpty.
  ///
  /// In en, this message translates to:
  /// **'No file changes to restore'**
  String get reviewRestoreEmpty;

  /// No description provided for @pluginPaneRefresh.
  ///
  /// In en, this message translates to:
  /// **'Refresh'**
  String get pluginPaneRefresh;

  /// No description provided for @pluginPaneExpand.
  ///
  /// In en, this message translates to:
  /// **'Expand pane'**
  String get pluginPaneExpand;

  /// No description provided for @pluginPaneCollapse.
  ///
  /// In en, this message translates to:
  /// **'Collapse pane'**
  String get pluginPaneCollapse;

  /// No description provided for @pluginPaneClose.
  ///
  /// In en, this message translates to:
  /// **'Close'**
  String get pluginPaneClose;

  /// No description provided for @pluginPaneSandbox.
  ///
  /// In en, this message translates to:
  /// **'Sandboxed'**
  String get pluginPaneSandbox;

  /// No description provided for @pluginPaneLoadingTitle.
  ///
  /// In en, this message translates to:
  /// **'Loading app...'**
  String get pluginPaneLoadingTitle;

  /// No description provided for @pluginPaneProgress.
  ///
  /// In en, this message translates to:
  /// **'Loading'**
  String get pluginPaneProgress;

  /// No description provided for @pluginPaneInstallTitle.
  ///
  /// In en, this message translates to:
  /// **'This app needs to be installed'**
  String get pluginPaneInstallTitle;

  /// No description provided for @pluginPaneInstallBody.
  ///
  /// In en, this message translates to:
  /// **'The app is downloaded and runs in a sandbox. It cannot reach your files.'**
  String get pluginPaneInstallBody;

  /// No description provided for @pluginPaneInstall.
  ///
  /// In en, this message translates to:
  /// **'Install'**
  String get pluginPaneInstall;

  /// No description provided for @pluginPaneInstalling.
  ///
  /// In en, this message translates to:
  /// **'Installing...'**
  String get pluginPaneInstalling;

  /// No description provided for @pluginPaneErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Could not show the app'**
  String get pluginPaneErrorTitle;

  /// No description provided for @pluginPaneRetry.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get pluginPaneRetry;

  /// No description provided for @pluginPaneEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'Nothing to show yet'**
  String get pluginPaneEmptyTitle;

  /// No description provided for @pluginPaneEmptyBody.
  ///
  /// In en, this message translates to:
  /// **'The plugin UI appears here when its tool runs.'**
  String get pluginPaneEmptyBody;

  /// No description provided for @pluginPaneErrorTimeout.
  ///
  /// In en, this message translates to:
  /// **'The app UI took too long to load.'**
  String get pluginPaneErrorTimeout;

  /// No description provided for @pluginPaneSourceFrom.
  ///
  /// In en, this message translates to:
  /// **'From plugin {name}'**
  String pluginPaneSourceFrom(String name);

  /// No description provided for @pluginPaneInstallSummary.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, one{{count} package} other{{count} packages}} · {size}'**
  String pluginPaneInstallSummary(int count, String size);

  /// No description provided for @pluginPaneSizeBytes.
  ///
  /// In en, this message translates to:
  /// **'{value} B'**
  String pluginPaneSizeBytes(String value);

  /// No description provided for @pluginPaneSizeKb.
  ///
  /// In en, this message translates to:
  /// **'{value} KB'**
  String pluginPaneSizeKb(String value);

  /// No description provided for @pluginPaneSizeMb.
  ///
  /// In en, this message translates to:
  /// **'{value} MB'**
  String pluginPaneSizeMb(String value);

  /// No description provided for @pluginPaneSizeGb.
  ///
  /// In en, this message translates to:
  /// **'{value} GB'**
  String pluginPaneSizeGb(String value);

  /// No description provided for @connectTitle.
  ///
  /// In en, this message translates to:
  /// **'Connect to your server'**
  String get connectTitle;

  /// No description provided for @connectBody.
  ///
  /// In en, this message translates to:
  /// **'Enter the address and access token of your Reev server.'**
  String get connectBody;

  /// No description provided for @connectUrlLabel.
  ///
  /// In en, this message translates to:
  /// **'Server address'**
  String get connectUrlLabel;

  /// No description provided for @connectTokenLabel.
  ///
  /// In en, this message translates to:
  /// **'Access token'**
  String get connectTokenLabel;

  /// No description provided for @connectOriginLabel.
  ///
  /// In en, this message translates to:
  /// **'Origin (optional)'**
  String get connectOriginLabel;

  /// No description provided for @connectErrEmpty.
  ///
  /// In en, this message translates to:
  /// **'Enter the server address.'**
  String get connectErrEmpty;

  /// No description provided for @connectErrUrl.
  ///
  /// In en, this message translates to:
  /// **'That is not a valid address.'**
  String get connectErrUrl;

  /// No description provided for @connectErrScheme.
  ///
  /// In en, this message translates to:
  /// **'Use a ws://, wss://, http:// or https:// address.'**
  String get connectErrScheme;

  /// No description provided for @connectErrToken.
  ///
  /// In en, this message translates to:
  /// **'Enter the access token.'**
  String get connectErrToken;

  /// No description provided for @connectRelayUnsupported.
  ///
  /// In en, this message translates to:
  /// **'Hosted-relay links aren\'\'t supported in this build. Use your server\'\'s direct address and token.'**
  String get connectRelayUnsupported;

  /// No description provided for @homeWorkspacesLoading.
  ///
  /// In en, this message translates to:
  /// **'Loading workspaces…'**
  String get homeWorkspacesLoading;

  /// No description provided for @homeWorkspacesEmpty.
  ///
  /// In en, this message translates to:
  /// **'This server has no workspaces.'**
  String get homeWorkspacesEmpty;

  /// No description provided for @homeWorkspacesFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not load workspaces.'**
  String get homeWorkspacesFailed;

  /// No description provided for @homeChangeServer.
  ///
  /// In en, this message translates to:
  /// **'Change server'**
  String get homeChangeServer;

  /// No description provided for @sidePaneNoWorkspace.
  ///
  /// In en, this message translates to:
  /// **'No active workspace'**
  String get sidePaneNoWorkspace;

  /// No description provided for @sidePaneTabUnavailable.
  ///
  /// In en, this message translates to:
  /// **'This tab type is not available yet'**
  String get sidePaneTabUnavailable;

  /// No description provided for @sidePaneNoFiles.
  ///
  /// In en, this message translates to:
  /// **'No files to show'**
  String get sidePaneNoFiles;

  /// No description provided for @sidePaneNoFilesHint.
  ///
  /// In en, this message translates to:
  /// **'Workspace files appear here once connected'**
  String get sidePaneNoFilesHint;

  /// No description provided for @sidePaneSemantics.
  ///
  /// In en, this message translates to:
  /// **'Side pane'**
  String get sidePaneSemantics;

  /// No description provided for @terminalStartFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not start the terminal'**
  String get terminalStartFailed;

  /// No description provided for @terminalUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Terminal unavailable'**
  String get terminalUnavailable;

  /// No description provided for @terminalLocalShellHint.
  ///
  /// In en, this message translates to:
  /// **'Interactive local shell. The agent\'\'s command runs appear in the chat, not here.'**
  String get terminalLocalShellHint;

  /// No description provided for @terminalExited.
  ///
  /// In en, this message translates to:
  /// **'Process exited (code {code})'**
  String terminalExited(String code);

  /// No description provided for @terminalRun.
  ///
  /// In en, this message translates to:
  /// **'Run'**
  String get terminalRun;

  /// No description provided for @tableSaved.
  ///
  /// In en, this message translates to:
  /// **'Saved {name}'**
  String tableSaved(String name);

  /// No description provided for @userInputHint.
  ///
  /// In en, this message translates to:
  /// **'Type your answer'**
  String get userInputHint;

  /// No description provided for @userInputSkip.
  ///
  /// In en, this message translates to:
  /// **'Skip'**
  String get userInputSkip;

  /// No description provided for @userInputOther.
  ///
  /// In en, this message translates to:
  /// **'Other'**
  String get userInputOther;

  /// No description provided for @userInputDismiss.
  ///
  /// In en, this message translates to:
  /// **'Dismiss'**
  String get userInputDismiss;

  /// No description provided for @mdImageLabel.
  ///
  /// In en, this message translates to:
  /// **'Image'**
  String get mdImageLabel;

  /// No description provided for @mdFileLabel.
  ///
  /// In en, this message translates to:
  /// **'File'**
  String get mdFileLabel;

  /// No description provided for @mdOpenImage.
  ///
  /// In en, this message translates to:
  /// **'Open image full screen'**
  String get mdOpenImage;

  /// No description provided for @mdTableWrap.
  ///
  /// In en, this message translates to:
  /// **'Toggle cell wrap'**
  String get mdTableWrap;
}

class _ScreensL10nDelegate extends LocalizationsDelegate<ScreensL10n> {
  const _ScreensL10nDelegate();

  @override
  Future<ScreensL10n> load(Locale locale) {
    return SynchronousFuture<ScreensL10n>(lookupScreensL10n(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['ar', 'en'].contains(locale.languageCode);

  @override
  bool shouldReload(_ScreensL10nDelegate old) => false;
}

ScreensL10n lookupScreensL10n(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'ar':
      return ScreensL10nAr();
    case 'en':
      return ScreensL10nEn();
  }

  throw FlutterError(
      'ScreensL10n.delegate failed to load unsupported locale "$locale". This is likely '
      'an issue with the localizations generation tool. Please file an issue '
      'on GitHub with a reproducible sample app and the gen-l10n configuration '
      'that was used.');
}
