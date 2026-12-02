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
