// ignore: unused_import
import 'package:intl/intl.dart' as intl;
import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class ReevL10nEn extends ReevL10n {
  ReevL10nEn([String locale = 'en']) : super(locale);

  @override
  String get fileViewerTruncatedChip => 'Truncated';

  @override
  String fileViewerTruncatedDetail(String size) {
    return 'Showing the first $size';
  }

  @override
  String get previewImageCopy => 'Copy image';

  @override
  String get previewImageActions => 'Image actions';

  @override
  String get previewImageAdded => 'Added to chat';

  @override
  String get previewImageAddFailed =>
      'Could not add the image. Open an editable chat in this workspace first.';

  @override
  String get previewImageCopied => 'Image copied';

  @override
  String get previewImageCopyFailed =>
      'Could not copy image. Check clipboard access and try again.';

  @override
  String get archivesNav => 'Archive management';

  @override
  String get archivesTitle => 'Archived sessions';

  @override
  String get archivesDeleteAll => 'Delete all';

  @override
  String get archivesSearch => 'Search archived sessions';

  @override
  String get archivesClearSearch => 'Clear search';

  @override
  String get archivesSortLabel => 'Sort by';

  @override
  String get archivesSortUpdated => 'Updated time';

  @override
  String get archivesSortCreated => 'Created time';

  @override
  String get archivesProjectLabel => 'Project';

  @override
  String get archivesAllProjects => 'All projects';

  @override
  String get archivesUnclassified => 'Unclassified';

  @override
  String get archivesRemovedProject => 'Removed project';

  @override
  String get archivesRemoved => 'Removed';

  @override
  String archivesGroupActions(String name) {
    return 'Archive actions for $name';
  }

  @override
  String get archivesDelete => 'Delete';

  @override
  String archivesDeleteTask(String title) {
    return 'Delete “$title”';
  }

  @override
  String get archivesUnarchive => 'Unarchive';

  @override
  String get archivesUnarchiveAll => 'Unarchive all';

  @override
  String get archivesShowMore => 'Show more';

  @override
  String get archivesDeleteDescription =>
      'Only the sessions in this confirmed selection will be deleted. You cannot restore them in the app.';

  @override
  String get archivesWorking => 'Processing…';

  @override
  String archivesResult(String failed, String skipped, String succeeded) {
    return 'Succeeded: $succeeded; failed: $failed; skipped after changes: $skipped';
  }

  @override
  String get archivesLoadFailed => 'Could not load archived sessions';

  @override
  String get archivesRetry => 'Retry';

  @override
  String get archivesLoading => 'Loading archived sessions…';

  @override
  String get archivesEmpty => 'No archived sessions';

  @override
  String get archivesNoResults => 'No matching archived sessions';

  @override
  String get projectSwitchDevice => 'Switch device?';

  @override
  String get projectSwitchDeviceDescription =>
      'The selected folders will be cleared. The project name will be kept.';

  @override
  String get projectConnectAndBrowse => 'Connect and choose folder';

  @override
  String get projectHostRemoved =>
      'This device was removed from the project list. Select a device again.';

  @override
  String get projectConnectionUnavailable =>
      'This device is unavailable. Reconnect it in settings.';

  @override
  String get projectAddRemoteDevice => 'Add remote device…';

  @override
  String get projectDeviceStatusOnline => 'Online';

  @override
  String get projectDeviceStatusOffline => 'Offline';

  @override
  String get projectDeviceStatusConnecting => 'Connecting';

  @override
  String get projectDeviceStatusPending => 'Needs attention';

  @override
  String get projectDeviceStatusFailed => 'Failed';

  @override
  String get projectDevice => 'Device';

  @override
  String get projectThisComputer => 'This computer';

  @override
  String get projectHasUnread => 'Project has unread tasks';

  @override
  String get projectProjectOrder => 'Project order';

  @override
  String get projectTaskOrder => 'Task order';

  @override
  String get projectBrowseHint => 'Reev can read and edit these folders';

  @override
  String projectConnectAndBrowseHint(String status) {
    return 'Device status: $status. Reev connects first.';
  }

  @override
  String get projectSelectHost => 'Choose a remote connection';

  @override
  String get projectBack => 'Back';

  @override
  String get projectNext => 'Next';

  @override
  String get projectRemoteDescription =>
      'Choose folders on a connected computer';

  @override
  String get projectLocalDescription =>
      'Edit, run, and test files on your computer';

  @override
  String get projectRemote => 'Remote';

  @override
  String get projectLocal => 'Local';

  @override
  String get projectType => 'Project type';

  @override
  String get projectCreate => 'Create project';

  @override
  String get projectTrustFolderTitle => 'Trust this folder?';

  @override
  String get projectTrustFoldersTitle => 'Trust these folders?';

  @override
  String get projectTrustFoldersDescription =>
      'Reev can read and edit files in these folders and run commands within your current permission settings. Continue only if you trust every folder listed.';

  @override
  String get projectTrustFoldersAndCreate => 'Trust folders and create';

  @override
  String get projectTrustFoldersAndRestore => 'Trust folders and restore';

  @override
  String get projectExistingOnDeviceHint =>
      'Already have projects on this device?';

  @override
  String get projectExistingOnDeviceAction => 'Add to sidebar';

  @override
  String get projectBackToCreate => 'Back to new project';

  @override
  String get projectNoExistingProjects => 'No existing projects on this device';

  @override
  String get projectAddRemoteProject => 'Add remote project';

  @override
  String get projectConnect => 'Connect';

  @override
  String get projectRemoveHost => 'Remove connection';

  @override
  String get projectAddHost => 'Add connection';

  @override
  String get projectOffline => 'Offline';

  @override
  String get projectLegacySingleRoot => 'Single folder';

  @override
  String get projectLegacyUpgradeRequired =>
      'Upgrade the server to create and edit projects';

  @override
  String get projectUnresolved => 'Select a project';

  @override
  String get projectRemoveEntry => 'Remove from this device';

  @override
  String get projectAddFolder => 'Add folder to project';

  @override
  String get projectProjects => 'Projects';

  @override
  String get projectTimeline => 'Timeline';

  @override
  String get projectView => 'Filter view';

  @override
  String get taskGroupNewGroup => 'New group';

  @override
  String get taskGroupEmptyDropZoneAction => 'New task, or drag here.';

  @override
  String get taskGroupRenameAction => 'Rename';

  @override
  String get taskGroupColor => 'Group color';

  @override
  String get taskGroupChangeColor => 'Change color';

  @override
  String get taskGroupMoveToGroup => 'Move to group';

  @override
  String get taskGroupMoveToTop => 'Move to top';

  @override
  String get taskGroupRemoveFromGroup => 'Remove from group';

  @override
  String get taskGroupCreateFailed => 'Could not create group';

  @override
  String get taskGroupRenameFailed => 'Could not rename group';

  @override
  String get taskGroupColorFailed => 'Could not update group color';

  @override
  String get taskGroupUngroupFailed => 'Could not ungroup tasks';

  @override
  String get taskGroupUpdateFailed => 'Could not update group order';

  @override
  String get taskGroupView => 'By group';

  @override
  String get taskGroupAdd => 'New group';

  @override
  String get taskGroupDefaultTitle => 'New group';

  @override
  String get taskGroupMove => 'Move to group';

  @override
  String get taskGroupRemove => 'Remove from group';

  @override
  String get taskGroupNoGroups => 'No groups';

  @override
  String get taskGroupFailed => 'Group action failed. Please retry.';

  @override
  String get taskGroupRetryPlacement => 'Retry group placement';

  @override
  String get taskGroupExpandAll => 'Expand all groups';

  @override
  String get taskGroupCollapseAll => 'Collapse all groups';

  @override
  String get taskGroupExpand => 'Expand group';

  @override
  String get taskGroupCollapse => 'Collapse group';

  @override
  String get taskGroupReorder => 'Drag to reorder';

  @override
  String get taskGroupNewTask => 'New task in group';

  @override
  String get taskGroupMenu => 'Group actions';

  @override
  String get taskGroupRename => 'Rename group';

  @override
  String get taskGroupUngroup => 'Ungroup';

  @override
  String get taskGroupEmpty => 'Drag tasks into this group';

  @override
  String get taskGroupCron => 'Scheduled tasks';

  @override
  String get taskGroupOffPeak => 'Off-peak tasks';

  @override
  String get taskGroupColorGray => 'Gray';

  @override
  String get taskGroupColorRed => 'Red';

  @override
  String get taskGroupColorOrange => 'Orange';

  @override
  String get taskGroupColorYellow => 'Yellow';

  @override
  String get taskGroupColorGreen => 'Green';

  @override
  String get taskGroupColorBlue => 'Blue';

  @override
  String get taskGroupColorPurple => 'Purple';

  @override
  String get projectViewByProject => 'By project';

  @override
  String get projectViewRecentlyUpdated => 'Recently updated';

  @override
  String get projectArchived => 'Archived';

  @override
  String get projectSort => 'Sort projects';

  @override
  String get projectManual => 'Project order';

  @override
  String get projectRecent => 'Recent activity';

  @override
  String get projectExpandAll => 'Expand all projects';

  @override
  String get projectCollapseAll => 'Collapse all projects';

  @override
  String get projectNew => 'New project';

  @override
  String get projectTasks => 'Tasks';

  @override
  String get projectCreateTask => 'New task';

  @override
  String get projectShowMore => 'Show more';

  @override
  String get projectRestore => 'Restore project';

  @override
  String get projectEdit => 'Edit project';

  @override
  String get projectDeviceSettings => 'Remote device settings';

  @override
  String get projectDescription =>
      'Group folders on the same host. Existing tasks keep their working directory.';

  @override
  String get projectName => 'Project name';

  @override
  String get projectFolders => 'Source folders';

  @override
  String get projectPrimary => 'Primary folder';

  @override
  String get projectPrimaryBadge => 'Primary';

  @override
  String get projectSetPrimary => 'Set as primary';

  @override
  String get projectAddSourceFolder => 'Add folder';

  @override
  String get projectRemoveFolder => 'Remove folder';

  @override
  String get projectFolderPath => 'Folder path';

  @override
  String get projectAdd => 'Add';

  @override
  String get projectBrowse => 'Choose folder';

  @override
  String get projectNoFolders => 'No source folders in this project';

  @override
  String get projectPrimaryRootMissing =>
      'This project\'s main folder has been deleted or moved';

  @override
  String get projectPrimaryRootUnavailable =>
      'This project\'s main folder cannot be accessed';

  @override
  String get projectCancel => 'Cancel';

  @override
  String get projectSave => 'Save';

  @override
  String projectRestoreDescription(String name) {
    return 'A deleted project $name uses the same folders. Restore it?';
  }

  @override
  String get projectActions => 'Project actions';

  @override
  String get projectUnpin => 'Unpin';

  @override
  String get projectPin => 'Pin';

  @override
  String get projectDelete => 'Delete project';

  @override
  String get settingsSourceCurrentProfile => 'Current';

  @override
  String get settingsSourceInfoVersion => 'Version';

  @override
  String get settingsSourceInfoHostname => 'Hostname';

  @override
  String get settingsSourceInfoOsUser => 'System user';

  @override
  String get settingsSourceInfoDeviceId => 'Device ID';

  @override
  String get settingsSourceUnfinishedConnections => 'Unfinished connections';

  @override
  String get settingsSourceClearUnfinished => 'Clear all';

  @override
  String get settingsSourceClearUnfinishedDescription =>
      'Delete all unfinished connection records. Previously connected devices are kept.';

  @override
  String get remoteChooseLater => 'Choose later';

  @override
  String get remoteConversationUnavailable => 'Reconnect to continue working.';

  @override
  String get remoteConversationTasksContinue =>
      'Tasks already running on the device will continue.';

  @override
  String get remoteConversationReconnect => 'Reconnect';

  @override
  String get remoteConversationPlaceholder =>
      'Device disconnected. Reconnect to continue this conversation.';

  @override
  String get remoteConversationSendUnavailable =>
      'Device disconnected. Sending is unavailable.';

  @override
  String get remoteConversationDraft => 'Unsent draft';

  @override
  String get remoteStatusOnline => 'Connected';

  @override
  String get remoteStatusConnecting => 'Connecting';

  @override
  String get remoteStatusOffline => 'Not connected';

  @override
  String get remoteStatusPending => 'Needs attention';

  @override
  String get remoteStatusFailed => 'Connection failed';

  @override
  String get remoteStatusUpdating => 'Updating';

  @override
  String get remoteStatusNeedsInstall => 'Installation required';

  @override
  String get remoteStatusNeedsUpdate => 'Update required';

  @override
  String get remoteStatusNeedsIdentity => 'Confirm new device';

  @override
  String get remoteStatusNeedsCredentials => 'Password required';

  @override
  String get remoteActionConnect => 'Connect';

  @override
  String get remoteActionDisconnect => 'Disconnect';

  @override
  String get remoteActionCancel => 'Cancel connection';

  @override
  String get remoteActionUpdateServer => 'Update remote device';

  @override
  String get remoteActionUpdateDesktop => 'Update desktop app';

  @override
  String get remoteActionInstall => 'Install and connect';

  @override
  String get remoteActionConfirmIdentity => 'Use as a new device';

  @override
  String remoteReusedConnection(String connection) {
    return 'This device is already connected through $connection. The existing connection is now in use.';
  }

  @override
  String get remoteConnectionCancelled => 'Cancelled';

  @override
  String get remoteCancelConnection => 'Cancel connection';

  @override
  String get remoteActionCredentials => 'Enter password';

  @override
  String get remoteActionEditAuth => 'Edit password or key';

  @override
  String get remoteActionEditHost => 'Edit host';

  @override
  String get remoteActionSecurity => 'View security information';

  @override
  String get remoteActionDetails => 'View details';

  @override
  String get remoteActionRetry => 'Retry';

  @override
  String get remoteActionNone => '';

  @override
  String get remoteErrorAuthentication => 'SSH authentication failed';

  @override
  String get remoteErrorDetails => 'Details';

  @override
  String get remoteErrorHostUnreachableReason =>
      'Check the device address and port, and make sure it is running and reachable.';

  @override
  String get remoteErrorConnectionTimeoutReason =>
      'The device did not respond in time. Check your connection and retry.';

  @override
  String get remoteErrorHostNotFoundReason =>
      'Check the hostname or try an IP address.';

  @override
  String get remoteErrorHostKeyChangedReason =>
      'The device identity differs from the saved record. Verify it with your administrator before updating your known hosts.';

  @override
  String get remoteErrorDownloadFailedReason =>
      'The installation package could not be downloaded. Check your connection and retry.';

  @override
  String get remoteErrorUploadFailedReason =>
      'The installation package could not be sent to the device. Check your connection and retry.';

  @override
  String get remoteErrorPreflightFailedReason =>
      'The device does not meet the installation requirements. View details.';

  @override
  String get remoteErrorInstallFailedReason =>
      'Installation did not complete. View details and retry.';

  @override
  String get remoteErrorSpaceInsufficientReason =>
      'Free up disk space on the device and retry.';

  @override
  String get remoteErrorPermissionDeniedReason =>
      'The current user cannot write to the installation directory. Check its permissions.';

  @override
  String get remoteErrorConnectionCanceledReason =>
      'The connection was canceled. You can reconnect at any time.';

  @override
  String get remoteErrorCredentialsRequiredReason =>
      'Enter the password or key passphrase for this connection.';

  @override
  String get remoteErrorAuthenticationReason =>
      'Check your SSH username, password or private key and retry.';

  @override
  String get remoteErrorUnknownReason =>
      'Unable to connect. Retry or view details.';

  @override
  String get remoteErrorHostUnreachableWsl => 'Cannot access WSL distribution';

  @override
  String get remoteErrorHostUnreachableWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorHostUnreachableDocker => 'Cannot access container';

  @override
  String get remoteErrorHostUnreachableDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorConnectionTimeoutWsl => 'WSL connection timed out';

  @override
  String get remoteErrorConnectionTimeoutWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorConnectionTimeoutDocker =>
      'Container connection timed out';

  @override
  String get remoteErrorConnectionTimeoutDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorHostNotFoundWsl => 'Distribution not found';

  @override
  String get remoteErrorHostNotFoundWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorHostNotFoundDocker => 'Container not found';

  @override
  String get remoteErrorHostNotFoundDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorPreflightFailedWsl =>
      'Distribution environment check failed';

  @override
  String get remoteErrorPreflightFailedWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorPreflightFailedDocker =>
      'Container environment check failed';

  @override
  String get remoteErrorPreflightFailedDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorInstallFailedWsl => 'Distribution installation failed';

  @override
  String get remoteErrorInstallFailedWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorInstallFailedDocker => 'Container installation failed';

  @override
  String get remoteErrorInstallFailedDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorSpaceInsufficientWsl => 'Distribution is out of space';

  @override
  String get remoteErrorSpaceInsufficientWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorSpaceInsufficientDocker => 'Container is out of space';

  @override
  String get remoteErrorSpaceInsufficientDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorPermissionDeniedWsl =>
      'No write permission in distribution';

  @override
  String get remoteErrorPermissionDeniedWslReason =>
      'Make sure the distribution is installed and can start.';

  @override
  String get remoteErrorPermissionDeniedDocker =>
      'No write permission in container';

  @override
  String get remoteErrorPermissionDeniedDockerReason =>
      'Make sure the container exists and is running.';

  @override
  String get remoteErrorSourceServerInstallRequiredReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorSourceServerIdentityChangePendingReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorSourceServerUpgradeRequiredReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorSourceServerRunningTasksReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorWorkspaceTaskIdentityConflictReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorWorkspaceConfigConflictReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorBindCanceledReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorBindSessionMissingReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorWorkspaceDirectoryUnavailableReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorRecoveryBudgetExhaustedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorWorkspaceMigrationPlanDivergedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorWorkspaceSessionGenerationChangedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorRetryableHintReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteErrorConnectionClosedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackMissingReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackFailedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get settingsSourceErrorSourceServerRemovePersistFailedReason =>
      'View details, follow the instructions, and retry.';

  @override
  String get remoteContinueInBackground => 'Continue in background';

  @override
  String get remoteCopyLog => 'Copy logs';

  @override
  String get remotePhaseSubDownloading => 'Downloading installation package';

  @override
  String get remoteRenameSaved => 'Saved';

  @override
  String get remoteRenameFailed => 'Could not save. Try again.';

  @override
  String get remoteBoundaryHint =>
      'Remote tasks keep running when this computer is offline.';

  @override
  String get remoteDismissBoundaryHint => 'Dismiss hint';

  @override
  String get remoteRecentDirectories => 'Recent';

  @override
  String get remoteStatusConnected => 'Connected';

  @override
  String get remoteInfoUnavailable => 'Unavailable';

  @override
  String get remoteInstallSize => 'Installation package size';

  @override
  String get remoteRunningTasksUnavailable =>
      'The device did not provide a task list. Forcing the update will interrupt running tasks.';

  @override
  String get remoteTransferTimeUnknown => 'Estimating remaining time';

  @override
  String remoteTransferTimeRemaining(num seconds) {
    return 'About $seconds s remaining';
  }

  @override
  String get remotePhaseChannelSsh => 'Connecting to SSH host';

  @override
  String get remotePhaseChannelWsl => 'Starting and connecting to distribution';

  @override
  String get remotePhaseChannelDocker => 'Connecting to container';

  @override
  String startPlanRecommendationSubagentDescription(String model) {
    return 'Your Start Plan has quota available for $model. Switch this subagent’s model to the Start Plan?';
  }

  @override
  String get startPlanRecommendationPreferenceSaveFailed =>
      'Could not save “Don’t ask again”. Continuing with your choice for this operation.';

  @override
  String get startPlanRecommendationTitle => 'Start Plan quota available';

  @override
  String startPlanRecommendationDescription(String model) {
    return 'Your Start Plan still has quota for $model. Would you like to use it?';
  }

  @override
  String get startPlanRecommendationSwitch => 'Switch plan';

  @override
  String get startPlanRecommendationDecline => 'Not now';

  @override
  String get startPlanRecommendationDismiss => 'Don’t show again';

  @override
  String get occupationOnboardingStepMode => 'UI mode';

  @override
  String get occupationOnboardingModeTitle => 'Choose your UI mode';

  @override
  String get occupationOnboardingModeDescription =>
      'How would you like Reev to show its work?';

  @override
  String get occupationOnboardingCoding => 'Coding mode';

  @override
  String get occupationOnboardingCodingDescription =>
      'I want to see code, command output, and change details throughout the development process.';

  @override
  String get occupationOnboardingOfficeMode => 'Office mode';

  @override
  String get occupationOnboardingOfficeModeDescription =>
      'I focus on task progress and results, without needing code, command output, or other technical details.';

  @override
  String get chatOpeningWorkingForYou => 'Wait — we are working for you…';

  @override
  String get chatOpeningPreparingConversation => 'Preparing your conversation…';

  @override
  String get chatOpeningAlmostThere => 'Almost there…';

  @override
  String get chatOpeningLoadingLatest => 'Loading the latest messages…';

  @override
  String get chatOpeningGatheringThoughts => 'Gathering our thoughts…';

  @override
  String get chatOpeningRestoringContext => 'Restoring your context…';

  @override
  String get chatOpeningDustingOffHistory => 'Dusting off the history…';

  @override
  String get chatOpeningWarmingUp => 'Warming up the engine…';

  @override
  String get chatOpeningHoldTight => 'Hold tight — almost ready…';

  @override
  String get chatOpeningGoodThings => 'Good things take a moment…';

  @override
  String get chatOpeningFetchingThreads => 'Fetching your threads…';

  @override
  String get chatOpeningJustAHeartbeat => 'Just a heartbeat away…';

  @override
  String get settingsPowerTitle => 'Power & performance';

  @override
  String get settingsPowerSubtitle =>
      'You decide how active Reev stays — speed vs battery. Applies immediately.';

  @override
  String get settingsPowerModePerformance => 'Full power';

  @override
  String get settingsPowerModePerformanceHint =>
      'Stays fully active in background; never throttled';

  @override
  String get settingsPowerModeBalanced => 'Balanced';

  @override
  String get settingsPowerModeBalancedHint =>
      'Full speed while you use it; light idle when closed';

  @override
  String get settingsPowerModeSaver => 'Battery saver';

  @override
  String get settingsPowerModeSaverHint =>
      'Minimal resources; background replies may be slower';

  @override
  String get settingsPowerTurnNotifications => 'Reply completion notification';

  @override
  String get settingsPowerTurnNotificationsHint =>
      'System notification when the agent finishes a reply';

  @override
  String get settingsExecutionTitle => 'Execution environment';

  @override
  String get settingsDbTitle => 'Remote Database (2P Mode)';

  @override
  String get settingsDbSubtitle =>
      'Connect a remote SQL Server and analyze it read-only from the chat with 2P Mode. The connection is independent of Debian/Termux.';

  @override
  String get settingsDbHost => 'Host';

  @override
  String get settingsDbPort => 'Port';

  @override
  String get settingsDbUsername => 'Username';

  @override
  String get settingsDbPassword => 'Password';

  @override
  String get settingsDbDatabase => 'Database';

  @override
  String get settingsDbEncrypt => 'Encrypt connection (TLS)';

  @override
  String get settingsDbEncryptHint =>
      'Off still encrypts the connection, but the server certificate is not verified, so the server identity is not proven.';

  @override
  String get settingsDbSystemPrompt => 'Custom system prompt';

  @override
  String get settingsDbSystemPromptPlaceholder =>
      'Extra instructions for the agent when 2P Mode is active (schema quirks, naming rules, business terms…)';

  @override
  String get settingsDbSave => 'Save';

  @override
  String get settingsDbSaved => 'Saved';

  @override
  String get settingsDbSaveFailed => 'Save failed';

  @override
  String get settingsDbTest => 'Test connection';

  @override
  String settingsDbTestOk(String latency, String version) {
    return 'Connected ${latency}ms — SQL Server $version';
  }

  @override
  String get settingsDbTestFailed => 'Connection failed';

  @override
  String get settingsDbTestCertFailed =>
      'The server certificate did not validate against the public CAs built into the app. Public CAs work; a self-signed or internal CA is not supported yet.';

  @override
  String get settingsDbClear => 'Clear profile';

  @override
  String get settingsDbPasswordMissing =>
      'Password not saved yet — 2P Mode stays hidden until a test succeeds and the password is saved.';

  @override
  String get settingsExecutionStatus => 'Bridge status';

  @override
  String settingsExecutionStatusGuestFailed(String error) {
    return 'Commands are running in the built-in shell. The Debian container did not start: $error.';
  }

  @override
  String get settingsExecutionModeAuto => 'Auto (Termux on this device)';

  @override
  String get settingsExecutionModeAutoHint =>
      'Not in this build - needs an SSH client the app does not have yet.';

  @override
  String get settingsExecutionModeCustom => 'Custom SSH target';

  @override
  String get settingsExecutionModeCustomHint =>
      'Not in this build - needs an SSH client the app does not have yet.';

  @override
  String get settingsExecutionModeLocal => 'Local (on-device, no SSH)';

  @override
  String get settingsExecutionModeLocalHint =>
      'Runs directly on the phone with the built-in shell. Always available, no download, works offline. No apt, no gcc, no root.';

  @override
  String get settingsExecutionModeLocalDebian => 'Local Debian (on-device)';

  @override
  String get settingsExecutionModeLocalDebianHint =>
      'Debian 13 with real apt, gcc and Python, running in a container inside the app. The container is root inside itself only - the app itself has no root and cannot reach other apps\' data. Slower than Local.';

  @override
  String get settingsExecutionHost => 'Host';

  @override
  String get settingsExecutionPort => 'Port';

  @override
  String get settingsExecutionUsername => 'Username';

  @override
  String get settingsExecutionWorkspaceRoot => 'Projects root';

  @override
  String get settingsExecutionAuthType => 'Authentication';

  @override
  String get settingsExecutionAuthTypeKey => 'SSH key (recommended)';

  @override
  String get settingsExecutionAuthTypePassword => 'Password (recommended)';

  @override
  String get settingsExecutionPassword => 'Password';

  @override
  String get settingsExecutionPasswordHint => 'Leave empty to keep existing';

  @override
  String get settingsExecutionPasswordNote =>
      'Used for both the connection test and agent command execution (kept encrypted on-device, never shown in logs).';

  @override
  String settingsExecutionTestAuthenticated(
      String host, String latency, String port) {
    return 'SSH login succeeded to $host:$port and executed a command (${latency}ms) — authentication works';
  }

  @override
  String settingsExecutionTestAuthFailed(String detail) {
    return 'Port answers but SSH login failed: $detail';
  }

  @override
  String get settingsExecutionPasswordSavedHint =>
      'Saved — type a new password to replace it';

  @override
  String get settingsExecutionConnect => 'Connect app';

  @override
  String get settingsExecutionConnecting =>
      'Connecting… (cold handshake may take up to 2 min)';

  @override
  String settingsExecutionConnectOk(String latency) {
    return 'App-level connection established and verified (${latency}ms) — agent commands run through it';
  }

  @override
  String get settingsExecutionConnectStill =>
      'Daemon still handshaking — try again in a few seconds (see connection.muxError for the live log)';

  @override
  String settingsExecutionConnectFailed(String detail) {
    return 'App-level connection failed: $detail';
  }

  @override
  String get settingsExecutionTest => 'Test credentials (fast, direct)';

  @override
  String get settingsExecutionSave => 'Save';

  @override
  String get settingsExecutionSaveFailed => 'Save failed';

  @override
  String settingsExecutionTestOk(String host, String port) {
    return 'Reachable: $host:$port accepted the connection';
  }

  @override
  String settingsExecutionTestFail(String detail) {
    return 'Unreachable: $detail';
  }

  @override
  String get settingsExecutionClearPin => 'Clear pinned host key';

  @override
  String get settingsExecutionPinNote =>
      'The server fingerprint is pinned (first-connection trust). It is verified on every connection; clear it only if you rebuilt the server.';

  @override
  String get appSshConnectionEstablished =>
      'Persistent SSH connection established';

  @override
  String get sourcePickerQuestion => 'Where are your project files?';

  @override
  String get sourcePickerPhone => 'Phone folders (Termux)';

  @override
  String get sourcePickerPhoneHint =>
      'Browse the phone\'s storage — shared with Debian';

  @override
  String get sourcePickerDebian => 'Inside Debian';

  @override
  String get sourcePickerDebianHint => 'Projects root and Linux filesystem';

  @override
  String get sourcePickerManualPath => 'Path…';

  @override
  String get sourcePickerGo => 'Go';

  @override
  String get sourcePickerLoading => 'Loading…';

  @override
  String get sourcePickerEmpty => 'Empty folder';

  @override
  String get sourcePickerSelect => 'Select this folder';

  @override
  String get sourcePickerNewFolderPlaceholder => 'New folder name…';

  @override
  String get sourcePickerNewFolder => 'New folder';

  @override
  String get settingsExecutionConnectionConnected =>
      'SSH connected — persistent connection is live';

  @override
  String get settingsExecutionConnectionDisconnected =>
      'SSH not connected — opens automatically on app launch';

  @override
  String settingsExecutionConnectionLastConnected(String time) {
    return 'Last connected: $time';
  }

  @override
  String settingsExecutionConnectionLastUpdate(String time) {
    return 'Settings updated: $time';
  }

  @override
  String get settingsExecutionPasswordStored => 'saved';

  @override
  String get chatInitializationFailed =>
      'Initialization failed. Sending is unavailable.';

  @override
  String get chatInitializationRetry => 'Retry';

  @override
  String get chatOfficeSuggestionsSetting => 'Proactive task suggestions';

  @override
  String get chatOfficeSuggestionsSettingDescription =>
      'Available only in Office mode.';

  @override
  String get chatPluginsBrowseMarketplace => 'Browse plugin marketplace';

  @override
  String get chatPluginsLoadError =>
      'Could not load plugins. Reopen the menu to try again.';

  @override
  String get chatOfficeSuggestionsSaveError =>
      'Could not save suggestions settings. Please try again.';

  @override
  String get chatOfficeSuggestionsRefresh => 'Show more';

  @override
  String get chatOfficeSuggestionsCloseTitle => 'Turn off task suggestions?';

  @override
  String get chatOfficeSuggestionsCloseDescription =>
      'You can turn them on again in Settings.';

  @override
  String get chatOfficeSuggestionsCloseError =>
      'Could not turn off suggestions. Please try again.';

  @override
  String get occupationOnboardingSuggestionsHeading => 'Suggested tasks';

  @override
  String get occupationOnboardingInfrastructure => 'QA / Operations / Security';

  @override
  String get occupationOnboardingProduct => 'Product / Project / Solutions';

  @override
  String get occupationOnboardingDesign => 'UI / UX / Visual Design';

  @override
  String get occupationOnboardingCreator => 'Media / Content Creation';

  @override
  String get occupationOnboardingOperations =>
      'Operations / Commerce / Customer Service';

  @override
  String get occupationOnboardingMarketing => 'Marketing / Brand / PR';

  @override
  String get occupationOnboardingFinance => 'Finance / Accounting / Consulting';

  @override
  String get occupationOnboardingIndependent =>
      'Entrepreneurship / Freelancing / OPC';

  @override
  String get occupationOnboardingAccounting => 'Accounting / Audit / Tax';

  @override
  String get occupationOnboardingLegal => 'Legal / Administration / HR';

  @override
  String get occupationOnboardingSkip => 'Skip';

  @override
  String get occupationOnboardingStart => 'Get started';

  @override
  String get occupationOnboardingContinue => 'Next';

  @override
  String get occupationOnboardingSaving => 'Saving…';

  @override
  String get occupationOnboardingBack => 'Back';

  @override
  String get occupationOnboardingError => 'Failed to save. Please try again.';

  @override
  String get occupationOnboardingStepRole => 'Your work';

  @override
  String get occupationOnboardingStepPreferences => 'Preferences';

  @override
  String get occupationOnboardingHeroTitle => 'Simple, Fast, Vibe‑Ready!';

  @override
  String get occupationOnboardingHeroDescription =>
      'Tackle complex goals with multiple agents.\nStay in control, wherever you are.';

  @override
  String get occupationOnboardingTitle => 'What do you do?';

  @override
  String get occupationOnboardingDescription =>
      'Choose the closest match to your everyday work.';

  @override
  String get occupationOnboardingOffice => 'Office professional';

  @override
  String get occupationOnboardingDeveloper => 'Software / Data / AI';

  @override
  String get occupationOnboardingStudent => 'Students / Teaching / Research';

  @override
  String get occupationOnboardingOther => 'Other professions';

  @override
  String get occupationOnboardingPreferences =>
      'Personalize your work assistant';

  @override
  String get occupationOnboardingPreferencesDescription =>
      'Choose which features to enable.';

  @override
  String get occupationOnboardingMigration => 'Migrate conversations';

  @override
  String get occupationOnboardingMigrationDescription =>
      'Migrate conversation history from Claude Code';

  @override
  String get occupationOnboardingMemory => 'Enable Workspace Memory';

  @override
  String get occupationOnboardingMemoryDescription =>
      'Let Reev remember your preferences and work context.';

  @override
  String get occupationOnboardingSuggestions =>
      'Enable proactive task suggestions';

  @override
  String get occupationOnboardingSuggestionsDescription =>
      'Show suggestions in new conversations. Click to fill the composer.';

  @override
  String get occupationOnboardingClose => 'Exit onboarding';

  @override
  String get startupGlobalSilent => 'Starting Reev';

  @override
  String get startupGlobalUpgrading => 'Upgrading local data';

  @override
  String get startupGlobalInitializing => 'Initializing local data';

  @override
  String get startupGlobalWaiting => 'Waiting for database preparation';

  @override
  String get startupGlobalSaving => 'Saving updates';

  @override
  String get startupGlobalFinishing => 'Finishing startup';

  @override
  String get startupGlobalServicesFailed =>
      'Local data is ready, but app services failed to start. Copy the diagnostics, then exit and reopen Reev.';

  @override
  String get startupGlobalStarting => 'Preparing local data';

  @override
  String get startupGlobalPreparingHostStorage => 'Preparing task index';

  @override
  String get startupGlobalPreparingSessionStorage => 'Preparing chat history';

  @override
  String get startupGlobalStartingServices => 'Starting Reev';

  @override
  String get startupGlobalReady => 'Local data is ready';

  @override
  String get startupGlobalFailed => 'Startup preparation failed';

  @override
  String get startupGlobalFailedReason => 'The app could not finish starting.';

  @override
  String get startupGlobalHelp =>
      'Reev will open when preparation finishes. Large histories may take longer. Please keep the app running.';

  @override
  String get startupGlobalDiagnostic => 'Diagnostic ID';

  @override
  String get startupGlobalCopy => 'Copy diagnostics';

  @override
  String get startupGlobalExit => 'Exit';

  @override
  String get startupGlobalCopied => 'Copied';

  @override
  String get startupGlobalCopyFailed =>
      'Copy failed. Please note the diagnostic ID.';

  @override
  String get startupGlobalErrorStorageFull =>
      'Storage is full or a capacity limit was reached. Check the drives containing your data and system temporary directories. Free space or adjust the quota, then retry.';

  @override
  String get startupGlobalErrorPermissionDenied =>
      'The database is not writable. Check permissions for the data and temporary directories, then retry.';

  @override
  String get startupGlobalErrorIoError =>
      'Database I/O failed. Check the disk or storage connection, then retry.';

  @override
  String get startupGlobalErrorOutOfMemory =>
      'A memory allocation failed while preparing data. Close other apps to free memory, then retry.';

  @override
  String get startupGlobalErrorCorrupt =>
      'The database appears damaged. Preserve your data and diagnostics and contact support. Do not delete the database.';

  @override
  String get startupGlobalErrorChecksumMismatch =>
      'The migration records do not match this app version. Preserve your data and diagnostics and contact support.';

  @override
  String get startupGlobalErrorOpenFailed =>
      'The database could not be opened. Check that the data directory exists and is accessible, then retry.';

  @override
  String get startupGlobalErrorLockTimeout =>
      'Waiting for the database write lock timed out. Another Reev or CLI process may be updating data. Retry after it finishes.';

  @override
  String get startupGlobalErrorSqlFailed =>
      'Preparation did not finish. Copy the diagnostics and check the logs. Resolve the issue, then retry manually. The app will not retry automatically.';

  @override
  String get startupGlobalErrorStartupStatusTimeout =>
      'No startup status was received. Exit and reopen Reev. If it fails again, provide the diagnostics to support.';

  @override
  String get startupGlobalErrorTransportClosed =>
      'The preparation process exited or disconnected. Exit and reopen Reev to check the migration records again.';

  @override
  String get startupGlobalErrorUnsupportedRuntime =>
      'The configured Agent does not support storage preparation. Restore the bundled Agent, then reopen Reev.';

  @override
  String get startupDatabaseChecking => 'Checking history';

  @override
  String get startupDatabaseWaitingForLock =>
      'Waiting for another window to prepare data';

  @override
  String get startupDatabaseMigrating => 'Upgrading history';

  @override
  String get startupDatabaseCommitting => 'Saving the upgrade';

  @override
  String get startupDatabaseReady => 'History is ready';

  @override
  String get startupDatabaseFailed => 'Could not prepare history';

  @override
  String get startupDatabaseHelp =>
      'The workspace will open when ready. Keep the app running.';

  @override
  String get startupDatabaseFailedHelp =>
      'The original database has been preserved. Check diagnostic logs, resolve the issue, and retry.';

  @override
  String startupDatabaseElapsed(num minutes, num seconds) {
    return 'Elapsed: $minutes min $seconds sec';
  }

  @override
  String get startupDatabaseLongRunning =>
      'Large histories can take longer. The app is still waiting for the database to finish.';

  @override
  String get rewardsTitle => 'Rewards';

  @override
  String get rewardsMenuTitle => 'Refer a friend';

  @override
  String get rewardsMenuBadge => 'Rewards';

  @override
  String get rewardsLoadFailed => 'Unable to load this page. Please retry.';

  @override
  String get rewardsOpenWebsite => 'Open website';

  @override
  String bashOutputOpen(String title) {
    return 'View output for $title';
  }

  @override
  String get bashOutputFullFile => 'Full output file';

  @override
  String get bashOutputRetry => 'Retry';

  @override
  String get bashOutputEmpty => 'No output yet';

  @override
  String get bashOutputStatusRunning => 'Running';

  @override
  String get bashOutputErrorUnavailable => 'Task or session is unavailable';

  @override
  String get bashOutputErrorUnsupported =>
      'This runtime does not support background output';

  @override
  String get bashOutputErrorReadFailed => 'Could not read the output file';

  @override
  String get bashOutputErrorQueryFailed =>
      'Could not connect to the task runtime';

  @override
  String get purchaseEntryLoading => 'Loading plans…';

  @override
  String get purchaseEntryRetry => 'Could not load plans. Retry';

  @override
  String get botsRuntimeDeliveryFailed => 'Bot reply delivery failed';

  @override
  String get botsRuntimeDeliveryFailedDescription =>
      'The message could not be delivered. Share the details below for troubleshooting. This notice clears after the next successful send.';

  @override
  String get chatSelectionsPreviewSideBlocked =>
      'Resolve pending requests in the main task or side conversation first.';

  @override
  String get chatSelectionsPreviewSideUnavailable =>
      'Use an editable main task that supports side conversations.';

  @override
  String chatSelectionsFile(String name) {
    return '$name · Selection';
  }

  @override
  String get chatPreviewCardsOpenExternalFailed =>
      'Could not open this file in the browser';

  @override
  String get settingsModelProviderConnectionModeSwitchToStartPlan =>
      'Switch to Start Plan';

  @override
  String get chatComposerContextSearchHint =>
      'Type to search plugins, files, and chats';

  @override
  String get chatComposerContextShortcut => 'Add context';

  @override
  String get chatComposerCapabilityShortcut => 'Choose capabilities';

  @override
  String get chatComposerSkillShortcut => 'Choose skills';

  @override
  String get chatComposerAddSection => 'Add';

  @override
  String get chatComposerAddWorkflow => 'Workflow';

  @override
  String get chatComposerAttachment => 'Attachments';

  @override
  String get chatPermissionFeedbackAriaLabel =>
      'Optional feedback for the model when denying';

  @override
  String get chatPermissionFeedbackPlaceholder =>
      'Tell the model what to do instead...';

  @override
  String get offPeakChatCreatedDefaultTitle => 'Idle-time task';

  @override
  String get offPeakChatCreatedQueued => 'Queued for idle-time compute';

  @override
  String offPeakChatCreatedQueuedAt(String position) {
    return '#$position in queue';
  }

  @override
  String get offPeakChatCreatedOpen => 'Go to idle-time tasks';

  @override
  String get settingsComputerUseDisabledToast =>
      'Computer Use is disabled. Existing conversations require a Reev restart to take effect.';

  @override
  String get settingsModelProviderConnectionUnavailableNotice =>
      'The current plan is unavailable.';

  @override
  String settingsModelProviderSwitchConnection(String connection) {
    return 'Switch to “$connection”';
  }

  @override
  String get settingsModelProviderConnectionSuggestionStale =>
      'Plan availability has changed. Please select a connection in model settings.';

  @override
  String get settingsModelProviderConnectionSwitchFailed =>
      'Could not switch plans. The original connection is unchanged. Please retry.';

  @override
  String get settingsModelProviderConnectionUnavailable =>
      'The selected connection is unavailable. Please choose another connection.';

  @override
  String get settingsModelProviderNavigationUnavailable =>
      'The requested provider is unavailable. Please choose another provider.';

  @override
  String get marketingTouchIdle => 'Ready';

  @override
  String get marketingTouchVerifying => 'Verifying…';

  @override
  String get marketingTouchSubmitting => 'Processing…';

  @override
  String get marketingTouchPreparing => 'Succeeded. Preparing the result…';

  @override
  String get marketingTouchFailed =>
      'The action failed. Please try again later.';

  @override
  String get marketingTouchUncertain =>
      'The result could not be confirmed. Check your benefits later. This action will not be retried this session to avoid duplicate submissions.';

  @override
  String get marketingTouchSucceeded => 'Action succeeded';

  @override
  String workspaceContextLastActivity(String time) {
    return 'Last active $time';
  }

  @override
  String get botsPrivateDeliveryRetry => 'Resend reply';

  @override
  String get botsPrivateDeliveryRetryHint =>
      'Resends the full reply as text. Content already received may be duplicated.';

  @override
  String get botsPrivateDeliveryRetryFailed =>
      'Sending failed. Check the error details before retrying.';

  @override
  String get botsBoundGroupsTitle => 'Bound groups';

  @override
  String botsBoundGroupsToggle(String name) {
    return 'Enable group: $name';
  }

  @override
  String get botsBoundGroupsLoading => 'Loading groups…';

  @override
  String get botsBoundGroupsEmpty =>
      'No bound groups. Mention the bot with /enable in a group to add it here.';

  @override
  String get botsBoundGroupsBotOff =>
      'The bot is off. Enable it to change group switches.';

  @override
  String get botsBoundGroupsLoadFailed =>
      'Could not load groups. Refresh to retry.';

  @override
  String get botsBoundGroupsSaveFailed =>
      'The group change could not be confirmed. Refresh and retry.';

  @override
  String get botsBoundGroupsRefresh => 'Refresh';

  @override
  String get botsTopicOpen => 'Open topic in Feishu / Lark';

  @override
  String get botsTopicDetails => 'Topic details';

  @override
  String get botsTopicLoading => 'Loading context…';

  @override
  String get botsTopicUnavailable => 'Context is unavailable. Try again later.';

  @override
  String get botsTopicHistoryOn =>
      'The next mention reads new topic discussion.';

  @override
  String get botsTopicHistoryOff =>
      'Topic history is off; only the current request and explicit references are submitted.';

  @override
  String get botsTopicContext => 'Turn background and summary';

  @override
  String get botsTopicCorrection =>
      'Submit corrections as a new request. Original records are retained.';

  @override
  String get botsGroupSyncing => 'Replies sync to the Feishu/Lark group';

  @override
  String get botsGroupPaused => 'Group sync paused';

  @override
  String get botsGroupSharedWorkspace => 'Members share workspace files.';

  @override
  String get botsGroupDeliveryUnknown => 'Feishu delivery unconfirmed';

  @override
  String get botsGroupDeliveryFailed => 'Feishu delivery failed';

  @override
  String get botsGroupConfirmReceived => 'Checked: received';

  @override
  String get botsGroupConfirmNotReceived => 'Checked: not received';

  @override
  String get botsGroupResend => 'Resend result';

  @override
  String get botsGroupProviderFeishu => 'Feishu';

  @override
  String get manualClaimPlanBannerAria => 'Claimable trial plan';

  @override
  String get manualClaimPlanBannerTag => 'Limited-time offer';

  @override
  String get manualClaimPlanBannerUnitTokens => 'TOKENS';

  @override
  String manualClaimPlanBannerSubtitleDaily(String model) {
    return '$model daily bonus';
  }

  @override
  String manualClaimPlanBannerSubtitleOneTime(String model) {
    return '$model one-time bonus';
  }

  @override
  String manualClaimPlanClaimTicketBenefit(
      num amount, String model, String unit) {
    return '$model $amount $unit';
  }

  @override
  String manualClaimPlanClaimTicketBenefitDaily(
      num amount, String model, String unit) {
    return '$model daily $amount $unit';
  }

  @override
  String get manualClaimPlanBannerPeriodDaily => 'Daily';

  @override
  String get manualClaimPlanBannerPeriodOneTime => 'One-time';

  @override
  String get manualClaimPlanBannerBonus => 'bonus';

  @override
  String get manualClaimPlanBannerClose => 'Close offer';

  @override
  String get manualClaimPlanBannerClaim => 'Claim';

  @override
  String get manualClaimPlanBannerDismissConfirmTitle =>
      'You’ll miss a claim opportunity';

  @override
  String get manualClaimPlanBannerDismissConfirmDescription =>
      'Claim opportunities for this offer are limited. If you close it, you may miss this opportunity. Would you like to claim it now?';

  @override
  String get manualClaimPlanBannerDismissConfirmClaim => 'Claim now';

  @override
  String get manualClaimPlanBannerDismissConfirmClose => 'Close anyway';

  @override
  String manualClaimPlanClaimSuccessTitle(String plan) {
    return 'You now have access to $plan';
  }

  @override
  String get manualClaimPlanClaimSuccessDescription =>
      'Start Plan is ready to use.';

  @override
  String get manualClaimPlanClaimSuccessDescriptionPrefix => '';

  @override
  String get manualClaimPlanClaimSuccessDescriptionSuffix =>
      ' is ready to use.';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionPrefix => '';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionBeforeTime =>
      ' will be available on ';

  @override
  String get manualClaimPlanClaimSuccessPendingDescriptionAfterTime => '.';

  @override
  String get manualClaimPlanClaimFailureTitle => 'Claim failed';

  @override
  String get manualClaimPlanClaimFailureNotFound => 'This plan does not exist.';

  @override
  String get manualClaimPlanClaimFailureUnavailable =>
      'This offer has ended or is unavailable.';

  @override
  String get manualClaimPlanClaimFailureAlreadyClaimed =>
      'You have already claimed this plan.';

  @override
  String get manualClaimPlanClaimFailureIneligible =>
      'Your account or app version is not eligible for this offer.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhausted =>
      'Today\'s claim quota has been exhausted.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhaustedNextTime =>
      'Today\'s claim quota has been exhausted. Please check back next time.';

  @override
  String get manualClaimPlanClaimFailureQuotaExhaustedTomorrow =>
      'Today\'s claim quota has been exhausted. Please try again tomorrow.';

  @override
  String get manualClaimPlanClaimFailureInvalidRequest =>
      'Invalid claim request. Refresh and try again.';

  @override
  String get manualClaimPlanClaimFailureLoginRequired =>
      'Sign in before claiming this plan.';

  @override
  String get manualClaimPlanClaimFailureGeneric =>
      'Claim failed. Please try again later.';

  @override
  String get manualClaimPlanClaimStartUsingUnavailable =>
      'Start Plan is not ready yet. Your model settings were not changed; refresh and try again later.';

  @override
  String get manualClaimPlanClaimDialogConfirm => 'Start using';

  @override
  String get manualClaimPlanClaimDialogModelSettings => 'View plan';

  @override
  String get manualClaimPlanClaimDialogAcknowledge => 'Got it';

  @override
  String get manualClaimPlanClaimDialogStartsAt => 'Starts';

  @override
  String get manualClaimPlanClaimDialogEndsAt => 'Valid until';

  @override
  String get manualClaimPlanClaimDialogReplay => 'Replay ticket animation';

  @override
  String get manualClaimPlanClaimShareLabel => 'Copy & share';

  @override
  String get manualClaimPlanClaimShareClose => 'Close sharing';

  @override
  String get manualClaimPlanClaimShareGetImage => 'Get image';

  @override
  String get manualClaimPlanClaimShareSaveImage => 'Save image';

  @override
  String get manualClaimPlanClaimShareCopyImage => 'Copy image';

  @override
  String get manualClaimPlanClaimShareCopyText => 'Copy text';

  @override
  String get manualClaimPlanClaimShareCopyTextSucceeded => 'Text copied';

  @override
  String get manualClaimPlanClaimShareCopyImageSucceeded => 'Image copied';

  @override
  String get manualClaimPlanClaimShareActionFailed =>
      'Share action failed. Please try again.';

  @override
  String manualClaimPlanClaimShareTwitterText(String subtitle) {
    return 'I claimed $subtitle on Reev. Download and install Reev to claim yours. https://zcode.z.ai';
  }

  @override
  String get manualClaimPlanClaimShareTwitterTextLabel => 'Twitter/X post text';

  @override
  String get commonLoading => 'Loading...';

  @override
  String get commonListSeparator => ', ';

  @override
  String get commonGenerating => 'Generating...';

  @override
  String get commonConnecting => 'Connecting...';

  @override
  String get commonCancel => 'Cancel';

  @override
  String get commonRetry => 'Retry';

  @override
  String get commonClose => 'Close';

  @override
  String get commonGotIt => 'Got it';

  @override
  String get chatPlanRemoveMarker => 'Remove Plan from the next submission';

  @override
  String get commonConfirm => 'Confirm';

  @override
  String get commonMore => 'More';

  @override
  String get commonRefresh => 'Refresh';

  @override
  String get commonOpen => 'Open';

  @override
  String get commonSave => 'Save';

  @override
  String get commonSaveChanges => 'Save changes';

  @override
  String get commonSaving => 'Saving...';

  @override
  String get commonDelete => 'Delete';

  @override
  String get conversationSharePopoverTitle => 'Share conversation';

  @override
  String get conversationShareRangeLabel => 'Shared content';

  @override
  String conversationShareRangeAll(num count) {
    return 'All completed turns · $count';
  }

  @override
  String conversationShareRangeSelected(num count) {
    return '$count selected';
  }

  @override
  String get conversationShareRangeLocate => 'Locate conversation';

  @override
  String get conversationShareRangeAdjust => 'Adjust';

  @override
  String get conversationShareRangeConfirm => 'Confirm';

  @override
  String get conversationShareTrigger => 'Share';

  @override
  String get conversationShareArtifactNotIncluded =>
      'This artifact was not included';

  @override
  String get conversationShareArtifactSourceUnavailable => 'Source unavailable';

  @override
  String get conversationShareArtifactUnsupported =>
      'Unsupported by this share';

  @override
  String get conversationShareArtifactLimitExceeded =>
      'Share size limit exceeded';

  @override
  String get conversationShareArtifactDashboardUnavailable =>
      'Dashboard unavailable';

  @override
  String get conversationShareArtifactDashboardInvalid =>
      'Unable to display dashboard';

  @override
  String get conversationShareArtifactOpenDownload => 'Open / download';

  @override
  String get conversationShareArtifactOpenFile => 'Open file';

  @override
  String get conversationShareArtifactResourceUnavailable =>
      'Resource unavailable';

  @override
  String get conversationShareArtifactPreviewFailed =>
      'Preview failed; try opening the file';

  @override
  String get conversationShareArtifactLoading => 'Loading…';

  @override
  String get conversationShareWorkflowUnavailable =>
      'Workflow snapshot unavailable';

  @override
  String get conversationShareWorkflowPartial =>
      'Some workflow data is unavailable in this snapshot';

  @override
  String get conversationShareCapturedSnapshot => 'Snapshot at sharing';

  @override
  String get conversationShareReadonlyHistory => 'Reasoning';

  @override
  String get conversationShareReadonlyComputerUse => 'Computer use';

  @override
  String get conversationShareReadonlyExplore => 'Explore';

  @override
  String get conversationShareReadonlyExecute => 'Execute';

  @override
  String get conversationShareReadonlyChanges => 'Changes';

  @override
  String get conversationShareReadonlyArtifactPreview => 'Download file';

  @override
  String get conversationShareReadonlyMarkerCompact => 'Context compacted';

  @override
  String get conversationShareReadonlyMarkerModelChange => 'Model switched';

  @override
  String get conversationShareReadonlyUnsupportedRows =>
      'Some content requires a newer version of Reev';

  @override
  String get conversationShareWorkflowSnapshot =>
      'Snapshot at tool execution; does not update live';

  @override
  String get conversationShareShareTitle => 'Share title';

  @override
  String get conversationSharePermissionLabel => 'Access';

  @override
  String get conversationSharePermissionPrivate => 'Only me';

  @override
  String get conversationSharePermissionLinkViewer => 'Link: view only';

  @override
  String get conversationSharePermissionLinkViewerSummary => 'Link: view only';

  @override
  String get conversationSharePermissionLinkEditor => 'Link: import & continue';

  @override
  String get conversationSharePermissionLinkEditorSummary =>
      'Link: import & continue';

  @override
  String get conversationSharePermissionPrivateSummary => 'Only me';

  @override
  String get conversationShareOpenLink => 'Open share page';

  @override
  String get conversationShareResultTitle => 'Share created';

  @override
  String get conversationShareResultOpenInBrowser => 'View in browser';

  @override
  String get conversationShareResultDismiss => 'Close share result';

  @override
  String get conversationShareGeneratingLink => 'Generating share link';

  @override
  String get conversationShareCopyLink => 'Copy link';

  @override
  String get conversationShareCopySucceeded => 'Share link copied';

  @override
  String get conversationSharePublishSucceeded => 'Share link created';

  @override
  String conversationSharePublishSucceededWithSkips(num count) {
    return 'Share link created; $count file(s) were skipped';
  }

  @override
  String get conversationShareCopyFailed => 'Could not copy share link';

  @override
  String get conversationShareErrorServiceUnavailable =>
      'The sharing service is temporarily unavailable. Try again later.';

  @override
  String get conversationShareErrorSafetyCheckRejected =>
      'Content did not pass the safety check. Adjust the selected conversation or files.';

  @override
  String get conversationShareErrorSafetyCheckUnavailable =>
      'The safety check service is unavailable. Try again later.';

  @override
  String get conversationShareErrorPreparationNotFound =>
      'Share preparation is no longer available. Generate a new link.';

  @override
  String get conversationShareErrorPreparationExpired =>
      'Share preparation expired. Generate a new link.';

  @override
  String get conversationShareImportNotAllowed =>
      'This share is view-only. Ask the author to enable importing.';

  @override
  String get conversationShareImportUnsupportedVersion =>
      'This share format is unsupported. Update Reev.';

  @override
  String get conversationShareIssueRuleLabel => 'Validation rule';

  @override
  String get conversationShareIssuePathLabel => 'Field path';

  @override
  String get conversationShareIssueFieldLabel => 'Field';

  @override
  String get conversationShareIssueRowLabel => 'Content row (starting at 1)';

  @override
  String get conversationShareIssueRowKindLabel => 'Content type';

  @override
  String get conversationSharePublishFailed =>
      'Could not generate the share link. Try again.';

  @override
  String get conversationShareErrorAuthenticationRequired =>
      'Sign in to Reev before sharing. If you\'re already signed in, sign in again and retry.';

  @override
  String get conversationShareErrorFeatureDisabled =>
      'Sharing is currently unavailable. Try again later.';

  @override
  String get conversationShareErrorArtifactNotAllowed =>
      'A previewed file type is not supported for sharing. Deselect that conversation and retry.';

  @override
  String get conversationShareErrorLimitExceeded =>
      'The selected conversation or its files exceed the sharing limit. Select fewer conversations.';

  @override
  String get conversationShareErrorRateLimited =>
      'Too many share attempts. Wait a moment, then try again.';

  @override
  String conversationShareErrorInvalidContractHttp(String status) {
    return 'The share service returned HTTP $status. Retry, and provide the error details if the problem persists.';
  }

  @override
  String get conversationShareErrorInvalidContract =>
      'Reev could not read the share service’s response, so sharing could not finish. Try again later. If it still fails, copy the request ID from Error details and contact support.';

  @override
  String get conversationShareIssueClientRequestIdLabel => 'Client request ID';

  @override
  String get conversationShareIssueCodeLabel => 'Error code';

  @override
  String get conversationShareErrorNetwork =>
      'The share connection was interrupted or timed out. Check your network and retry.';

  @override
  String get conversationShareErrorSafetyCheckTimeout =>
      'The share safety check took too long. Try again later.';

  @override
  String get conversationShareErrorInvalidSelection =>
      'The selected conversation changed. Reopen the share panel and select it again.';

  @override
  String get conversationShareErrorInvalidConversation =>
      'The selected conversation cannot be published. Review the specific issues and retry.';

  @override
  String get conversationShareErrorRunningTurn =>
      'A selected turn is still running. Deselect it and wait for it to finish before sharing.';

  @override
  String get conversationShareErrorStreamingRow =>
      'A selected response is still streaming. Wait for the turn to finish before sharing.';

  @override
  String get conversationShareErrorActiveToolCall =>
      'A selected tool call is still active. Wait for it to finish before sharing.';

  @override
  String get conversationShareErrorActiveSubagent =>
      'A selected subtask is still running. Wait for it to finish before sharing.';

  @override
  String get conversationShareErrorInputAttachment =>
      'A user-input attachment could not be shared. Check that it still exists and try again.';

  @override
  String get conversationShareErrorInlineToolImage =>
      'A selected turn contains an unsupported inline tool image. Deselect that turn and retry.';

  @override
  String get conversationShareErrorUnsupportedTimeline =>
      'A selected turn contains an unsupported branch or restore record. Deselect that turn and retry.';

  @override
  String get conversationShareErrorUnsafeUrl =>
      'The selected content contains a local or inline file URL. Remove it before sharing.';

  @override
  String get conversationShareErrorMissingProductTurn =>
      'The selected conversation is incomplete. Reopen the share panel and select the turn again.';

  @override
  String get conversationShareErrorArtifactTypeNotAllowed =>
      'A previewed file type is not allowed for sharing. Deselect its turn and retry.';

  @override
  String get conversationShareErrorArtifactExtensionMissing =>
      'A previewed file has no valid extension. Check the file and retry.';

  @override
  String get conversationShareErrorArtifactOutsideWorkspace =>
      'A previewed file is outside the current workspace. Regenerate or move it, then retry.';

  @override
  String get conversationShareErrorArtifactChanged =>
      'A previewed file changed before sharing. Regenerate the preview file and retry.';

  @override
  String get conversationShareErrorArtifactReadFailed =>
      'A previewed file could not be read. Check that it still exists and is accessible, then retry.';

  @override
  String get conversationShareErrorArtifactSizeLimit =>
      'A file exceeds the per-file size limit. Deselect that turn or use a smaller file, then retry.';

  @override
  String get conversationShareErrorArtifactManifest =>
      'The preview file manifest is incomplete. Regenerate the file and refresh the share panel.';

  @override
  String get conversationShareErrorPayloadLimit =>
      'The selected conversation or files exceed the sharing limit. Select less and retry.';

  @override
  String get conversationShareErrorDisclosureRequired =>
      'Review and confirm the shared content before creating the link.';

  @override
  String get conversationShareErrorUploadFailed =>
      'Upload is incomplete or the share state changed. Try again.';

  @override
  String get conversationShareErrorConnectionUnavailable =>
      'Desktop connection is not ready. Reopen the share panel and try again.';

  @override
  String get conversationShareErrorNoShareableContent =>
      'The current selection has no shareable content. Select different turns.';

  @override
  String conversationShareErrorSummary(num count) {
    return 'Share failed: $count issue(s) found. See the share panel for details.';
  }

  @override
  String conversationShareIssueArtifactTypeNotAllowed(String allowedFormats,
      String artifactDisplayName, String artifactType, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName ($artifactType) cannot be shared and will be skipped. Supported types: $allowedFormats.';
  }

  @override
  String conversationShareIssueArtifactExtensionMissing(String turnOrdinal) {
    return 'Turn $turnOrdinal: the preview file has no valid extension. Check the file name and try again.';
  }

  @override
  String conversationShareIssueArtifactOutsideWorkspace(String turnOrdinal) {
    return 'Turn $turnOrdinal: the preview file is outside the current workspace. Move or regenerate it and try again.';
  }

  @override
  String conversationShareIssueArtifactChanged(
      String artifactDisplayName, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName changed while it was being read. Regenerate the file and try again.';
  }

  @override
  String get conversationShareIssueContentUnavailable =>
      'Some workflow content is shared as a summary. See the availability notes in the share.';

  @override
  String conversationShareIssueArtifactReadFailed(
      String artifactDisplayName, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName could not be read. Check that it still exists and is accessible.';
  }

  @override
  String conversationShareIssueInputAttachment(String turnOrdinal) {
    return 'Turn $turnOrdinal contains a user-input attachment, which is not supported in this version. Deselect this turn.';
  }

  @override
  String conversationShareIssueInputAttachmentUnavailable(String turnOrdinal) {
    return 'Turn $turnOrdinal contains a user-input attachment that no longer exists or cannot be read.';
  }

  @override
  String conversationShareIssueInlineToolImage(String turnOrdinal) {
    return 'Turn $turnOrdinal contains an inline tool image that cannot be included in a public share.';
  }

  @override
  String conversationShareIssueRunningTurn(String turnOrdinal) {
    return 'Turn $turnOrdinal is still running. Wait for it to finish or deselect it.';
  }

  @override
  String conversationShareIssueStreamingRow(String turnOrdinal) {
    return 'Turn $turnOrdinal is still generating. Wait for it to finish or deselect it.';
  }

  @override
  String conversationShareIssueActiveToolCall(String turnOrdinal) {
    return 'Turn $turnOrdinal has an unfinished tool call. Deselect this turn.';
  }

  @override
  String conversationShareIssueActiveSubagent(String turnOrdinal) {
    return 'Turn $turnOrdinal has a running subtask. Wait for it to finish or deselect it.';
  }

  @override
  String conversationShareIssueUnsupportedTimeline(String turnOrdinal) {
    return 'Turn $turnOrdinal contains a timeline record that cannot be included in a public share.';
  }

  @override
  String get conversationShareIssueNoShareableContent =>
      'The current selection has no shareable content. Select different turns.';

  @override
  String conversationShareIssueUnsafeUrl(String turnOrdinal) {
    return 'Turn $turnOrdinal contains a local or inline file address, which is not supported. Remove it and try again.';
  }

  @override
  String get conversationShareIssueMissingProductTurn =>
      'The selection is missing a complete turn identity. Re-select the conversation.';

  @override
  String get conversationShareIssueInvalidSelection =>
      'The selected turns changed. Return to selection and choose them again.';

  @override
  String get conversationShareIssueInvalidConversation =>
      'The selected conversation is incomplete. Deselect the affected turn(s) and try again.';

  @override
  String get conversationShareIssueStaleConversation =>
      'The conversation changed while the share was prepared. Return to selection and try again.';

  @override
  String conversationShareIssueRowsLimit(String actual, num limit) {
    return 'The conversation has $actual rows, above the limit of $limit. Reduce the selected turns.';
  }

  @override
  String conversationShareIssueArtifactCountLimit(String actual, num limit) {
    return 'The conversation has $actual artifacts, above the limit of $limit. Reduce the selected turns.';
  }

  @override
  String conversationShareIssueArtifactSizeLimit(
      String actual, String artifactDisplayName, String limit) {
    return '$artifactDisplayName is $actual, above the per-file limit of $limit. Deselect the turn or regenerate a smaller file.';
  }

  @override
  String conversationShareIssueArtifactTotalSizeLimit(
      String actual, String limit) {
    return 'Artifacts total $actual, above the limit of $limit. Reduce artifacts or deselect the affected turn(s).';
  }

  @override
  String conversationShareIssuePayloadSizeLimit(String actual, num limit) {
    return 'The share request is $actual, above the limit of $limit. Reduce the selected turns or artifacts.';
  }

  @override
  String get conversationShareIssueArtifactManifest =>
      'The preview artifact manifest is duplicated or incomplete. Regenerate files and refresh the share panel.';

  @override
  String conversationShareIssueArtifactProtocolNotReady(String turnOrdinal) {
    return 'Turn $turnOrdinal: a file in this turn could not be opened for sharing. Regenerate it or deselect the turn.';
  }

  @override
  String conversationShareIssueUploadIncomplete(String artifactDisplayName) {
    return 'The upload acknowledgement for $artifactDisplayName does not match the file. Ensure it did not change and try again.';
  }

  @override
  String get conversationShareIssueInvalidServiceResponse =>
      'The share service returned an unreadable response. Try again later.';

  @override
  String get conversationShareIssueUnknown =>
      'Sharing failed; the cause could not be determined. Retry, and provide the error details if it persists.';

  @override
  String get conversationShareIssueDetails => 'Error details';

  @override
  String get conversationShareIssueRequestIdLabel => 'Server request ID';

  @override
  String conversationShareIssueRequestId(String requestId) {
    return 'Server request ID: $requestId';
  }

  @override
  String get conversationShareIssueRequestIdMissing =>
      'No server request ID was received.';

  @override
  String get conversationShareIssueCopyRequestId => 'Copy request ID';

  @override
  String get conversationShareIssueDeselectTurn => 'Deselect this turn';

  @override
  String get conversationShareIssueRetryPreflight => 'Check again';

  @override
  String conversationShareIssueMore(num count) {
    return '$count more issue(s) not shown.';
  }

  @override
  String conversationShareWarningSummary(num count) {
    return 'Shared successfully. $count file(s) were skipped and are not included in the link.';
  }

  @override
  String conversationShareWarningArtifactSkipped(
      String artifactDisplayName, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName could not be read, so it was skipped. If it should have been shared, regenerate the file and share again.';
  }

  @override
  String conversationShareWarningInputAttachmentSkipped(String turnOrdinal) {
    return 'Turn $turnOrdinal: the input attachment is not included in the share; the turn\'s text is still shared.';
  }

  @override
  String conversationShareWarningInputAttachmentUnavailable(
      String artifactDisplayName, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName no longer exists or cannot be read and was skipped.';
  }

  @override
  String conversationShareWarningArtifactTypeSkipped(String allowedFormats,
      String artifactDisplayName, String artifactType, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName ($artifactType) is not supported and was skipped. Supported types: $allowedFormats.';
  }

  @override
  String conversationShareWarningArtifactChangedSkipped(
      String artifactDisplayName, String turnOrdinal) {
    return 'Turn $turnOrdinal: $artifactDisplayName changed before sharing and was skipped.';
  }

  @override
  String get conversationSharePartialPanelLabel =>
      'Select conversations to share';

  @override
  String get conversationSharePartialEmpty =>
      'There are no completed conversations to share';

  @override
  String get conversationSharePreflightReviewIssues => 'Review share issues';

  @override
  String get conversationSharePreflightReviewSkipped =>
      'Files will be skipped · Details';

  @override
  String get conversationSharePreflightReviewDeferred =>
      'Some files need checking · Details';

  @override
  String get conversationSharePartialPreflightChecking =>
      'Checking share content…';

  @override
  String get conversationSharePartialPreflightUnavailable =>
      'Unable to check this share. Follow the instructions below.';

  @override
  String get conversationSharePartialPreflightBlocked =>
      'Some content cannot be shared. Fix the issues below first.';

  @override
  String conversationSharePartialPreflightSkipped(num count) {
    return '$count file(s) will not be included in the share. They will be skipped if you continue.';
  }

  @override
  String get conversationSharePartialPreflightDeferred =>
      'Some files cannot be checked yet. They will be verified again when publishing.';

  @override
  String get conversationSharePublishFailedTitle => 'Share publication failed';

  @override
  String get conversationSharePublishFailedDescription =>
      'Review the failure reason and error details below.';

  @override
  String get conversationSharePublishRetry => 'Retry generation';

  @override
  String conversationSharePublishFooterMeta(String access, String selected) {
    return 'Share $selected conversation turn(s), $access';
  }

  @override
  String get conversationSharePublishFailedFooter =>
      'Your selection is preserved. Review the error and retry.';

  @override
  String get conversationSharePartialSelectAll => 'Select all';

  @override
  String conversationSharePartialSelectionCount(String selected, num total) {
    return '$selected/$total';
  }

  @override
  String get conversationSharePartialCancel => 'Cancel';

  @override
  String get conversationSharePartialConfirm => 'Create share link';

  @override
  String get conversationSharePartialPublishing => 'Generating…';

  @override
  String get conversationShareProgressCollecting =>
      'Collecting conversation and artifacts…';

  @override
  String get conversationShareProgressUploading => 'Uploading artifacts…';

  @override
  String get conversationShareProgressChecking => 'Confirming publication…';

  @override
  String get conversationShareProgressCollectingFailed =>
      'Collecting conversation and artifacts failed';

  @override
  String get conversationShareProgressUploadingFailed =>
      'Uploading artifacts failed';

  @override
  String get conversationShareProgressCheckingFailed =>
      'Publication confirmation failed';

  @override
  String get conversationSharePhaseCollecting => 'Prepare content';

  @override
  String get conversationSharePhaseUploading => 'Upload artifacts';

  @override
  String get conversationSharePhaseChecking => 'Confirm publication';

  @override
  String get conversationSharePhaseCollectingComplete =>
      'Conversation and artifacts ready';

  @override
  String get conversationSharePhaseUploadingComplete => 'Artifacts uploaded';

  @override
  String conversationSharePhaseUploadingActive(String completed, num total) {
    return 'Uploading $completed / $total';
  }

  @override
  String get conversationSharePhaseCollectingPending => 'Waiting to start';

  @override
  String get conversationSharePhaseUploadingPending =>
      'Waiting for preparation';

  @override
  String get conversationSharePhaseCheckingPending => 'Waiting for upload';

  @override
  String get conversationSharePhaseFailed => 'Failed';

  @override
  String get conversationShareDisclosureDescription => 'No automatic checks.';

  @override
  String get conversationShareDisclosureCheckbox =>
      'I\'ve checked: no sensitive info.';

  @override
  String get conversationShareDisclosureScopeTrigger => 'What to check';

  @override
  String get conversationShareDisclosureScopeTitle => 'Review scope';

  @override
  String get conversationShareDisclosureScopeReviewLabel =>
      'Review these areas';

  @override
  String get conversationShareDisclosureScopeConversation =>
      'Conversation content: user messages, assistant replies, and task titles';

  @override
  String get conversationShareDisclosureScopeTools =>
      'Tool inputs and outputs: commands, parameters, and results';

  @override
  String get conversationShareDisclosureScopeGenerated =>
      'Generated content: code, files, and preview content';

  @override
  String get conversationShareDisclosureScopeSensitiveLabel =>
      'Check carefully';

  @override
  String get conversationShareDisclosureScopeSensitive =>
      'Credentials, tokens, passwords, private keys, internal addresses, and personal information';

  @override
  String get conversationShareDisclosureScopeNote =>
      'The system does not scan or redact this content automatically. Review each item before sharing.';

  @override
  String conversationShareImportSource(String title) {
    return 'Imported from share: $title';
  }

  @override
  String get conversationShareImportDividerLabel => 'Imported from share';

  @override
  String conversationShareImportFallbackRemoteWorkspace(
      String title, String workspacePath) {
    return 'Imported from share: $title. The current workspace is remote, which import does not support yet, so the session was created in the local workspace $workspacePath.';
  }

  @override
  String conversationShareImportFallbackDefaultWorkspace(
      String title, String workspacePath) {
    return 'Imported from share: $title. No target workspace was available, so the session was created in the default workspace $workspacePath.';
  }

  @override
  String conversationShareImportDownloading(String completed, num total) {
    return 'Downloading shared files: $completed/$total';
  }

  @override
  String get conversationShareImportInstalling => 'Installing shared files';

  @override
  String get conversationShareImportCommitting =>
      'Creating the shared conversation';

  @override
  String get conversationShareImportComplete => 'Share import complete';

  @override
  String get conversationShareImportLoginRequired =>
      'This share cannot be imported anonymously. Sign in to Reev and try again';

  @override
  String get conversationShareImportNotFound =>
      'Share not found or access denied. Check the link and your account.';

  @override
  String get conversationShareImportExpired =>
      'The share expired. Ask the author to create a new one';

  @override
  String get conversationShareImportIntegrityFailed =>
      'Share verification failed. Ask the author to create a new link.';

  @override
  String get conversationShareImportFailed =>
      'Share import failed. Try again later; if this persists, contact support.';

  @override
  String conversationShareImportIntegrityFailedWithArtifact(
      String artifactDisplayName) {
    return 'Verification failed for shared file $artifactDisplayName; import stopped. Ask the author to create a new link.';
  }

  @override
  String conversationShareImportFailedWithArtifact(String artifactDisplayName) {
    return 'Downloading shared file $artifactDisplayName failed. Check your network and retry.';
  }

  @override
  String get conversationShareImportRetry => 'Retry';

  @override
  String get pluginCreatorAdd => 'Add';

  @override
  String get pluginCreatorCreate => 'Create plugin';

  @override
  String get pluginCreatorAddMarketplace => 'Add plugin marketplace';

  @override
  String get pluginCreatorUnavailable =>
      'Plugin Creator is unavailable. Check the connection, then enable or restore Plugin Creator in the marketplace and retry.';

  @override
  String get settingsCreateAction => 'New';

  @override
  String get settingsResourceActionsImport => 'Import';

  @override
  String get settingsResourceActionsExport => 'Export';

  @override
  String get settingsResourceActionsMore => 'More actions';

  @override
  String get carouselPreviousSlide => 'Previous slide';

  @override
  String get carouselNextSlide => 'Next slide';

  @override
  String get quickPickTitle => 'Command palette';

  @override
  String get quickPickDescription =>
      'Search and run commands available in this workspace.';

  @override
  String get quickPickPlaceholder => 'Type a command';

  @override
  String get quickPickEmpty => 'No matching commands.';

  @override
  String quickPickCommandFailed(String error) {
    return 'Command failed: $error';
  }

  @override
  String get quickPickFindTitle => 'Find in task';

  @override
  String get quickPickFindDescription =>
      'Search messages and file changes in the current task.';

  @override
  String get quickPickFindPlaceholderConversation => 'Search messages...';

  @override
  String get quickPickFindPlaceholderChanges => 'Search file changes...';

  @override
  String get quickPickFindNoResultsConversation => 'No messages found';

  @override
  String get quickPickFindNoResultsChanges => 'No file changes found';

  @override
  String get quickPickFindEmptyConversation => 'Type to search messages';

  @override
  String get quickPickFindEmptyChanges => 'Type to search changed files';

  @override
  String get quickPickFindPrevious => 'Previous result';

  @override
  String get quickPickFindNext => 'Next result';

  @override
  String get quickPickFindScopeConversation => 'Search messages';

  @override
  String get quickPickFindScopeChanges => 'Search file changes';

  @override
  String get quickPickFindScopeTooltip => 'Switch search scope messages/file';

  @override
  String get quickPickSectionSuggested => 'Suggested';

  @override
  String get quickPickSectionRecommended => 'Recommended';

  @override
  String get quickPickSectionChat => 'Chat';

  @override
  String get quickPickSectionNavigation => 'Navigation';

  @override
  String get quickPickSectionPanels => 'Panels';

  @override
  String get quickPickSectionConfigure => 'Configure';

  @override
  String get quickPickSectionPanel => 'Panels';

  @override
  String get quickPickSectionConfig => 'Configuration';

  @override
  String get quickPickSectionApp => 'Application';

  @override
  String get quickPickCommandNewTask => 'New task';

  @override
  String get quickPickCommandOpenWorkspace => 'Open workspace';

  @override
  String get quickPickCommandOpenFile => 'Search files';

  @override
  String get quickPickCommandSettings => 'Settings';

  @override
  String get quickPickCommandPreviousConversation => 'Previous task';

  @override
  String get quickPickCommandNextConversation => 'Next task';

  @override
  String get quickPickCommandFind => 'Find tasks';

  @override
  String get quickPickCommandGoBack => 'Back';

  @override
  String get quickPickCommandGoForward => 'Forward';

  @override
  String get quickPickCommandSwitchThemeToDark => 'Switch theme to dark';

  @override
  String get quickPickCommandSwitchThemeToLight => 'Switch theme to light';

  @override
  String get quickPickCommandMcpServers => 'MCP Servers';

  @override
  String get quickPickCommandPersonalization => 'Personalization';

  @override
  String get quickPickCommandSkills => 'Skills';

  @override
  String get quickPickCommandToggleSidebar => 'Toggle sidebar';

  @override
  String get quickPickCommandToggleTerminal => 'Toggle terminal';

  @override
  String get quickPickCommandTogglePreview => 'Toggle preview';

  @override
  String get quickPickCommandAddTerminalTab => 'Add terminal tab';

  @override
  String get quickPickCommandAddBrowserTab => 'Add browser tab';

  @override
  String get quickPickCommandAddReviewTab => 'Add review tab';

  @override
  String get quickPickCommandToggleSidePane => 'Toggle panel';

  @override
  String get quickPickCommandToggleBrowserPanel => 'Show/hide browser panel';

  @override
  String get quickPickCommandToggleDiffPanel => 'Switch to diff panel';

  @override
  String get quickPickCommandFeedback => 'Feedback';

  @override
  String get quickPickCommandMyTickets => 'My feedback';

  @override
  String get quickPickCommandCommunity => 'Community';

  @override
  String get quickPickCommandProductDocs => 'Product docs';

  @override
  String get quickPickCommandLogin => 'Connect';

  @override
  String get quickPickCommandLogout => 'Disconnect';

  @override
  String get commandCenterPlaceholder => 'Search actions, tasks, or files';

  @override
  String get commandCenterOpen => 'Search';

  @override
  String get commandCenterNoResults => 'No related results';

  @override
  String get commandCenterScopeTabs => 'Command center sections';

  @override
  String get commandCenterScopeAll => 'All';

  @override
  String get commandCenterScopeCommands => 'Actions';

  @override
  String get commandCenterScopeConversations => 'Tasks';

  @override
  String get commandCenterScopeFiles => 'Files';

  @override
  String get commandCenterHistory => 'Search history';

  @override
  String get commandCenterClearHistory => 'Clear search history';

  @override
  String get commandCenterExpandHistory => 'Expand search history';

  @override
  String get commandCenterCollapseHistory => 'Collapse search history';

  @override
  String get commandCenterSectionRecentChanges => 'Recent changes';

  @override
  String get commandCenterSectionRecentTasks => 'Recent tasks';

  @override
  String get commandCenterSectionCommands => 'Quick actions';

  @override
  String get commandCenterSectionConversations => 'Tasks';

  @override
  String get commandCenterSectionFiles => 'Files';

  @override
  String get commandCenterEmptyRecentChanges =>
      'No recent changes in current task';

  @override
  String get commandCenterEmptyRecentTasks => 'No recent tasks';

  @override
  String get commandCenterMoreResults => 'Show more results';

  @override
  String get confirmDialogTaskDeleteTitle => 'Delete this task?';

  @override
  String confirmDialogTaskDeleteDescription(String taskTitle) {
    return 'Task “$taskTitle” will be removed from this workspace, and the current record cannot be restored.';
  }

  @override
  String get confirmDialogArchivedTaskDeleteTitle =>
      'Delete this archived task?';

  @override
  String get confirmDialogArchivedTaskDeleteDescription =>
      'Tasks will be removed from the task list and Archive.';

  @override
  String get taskListDeleteAllArchived => 'Delete all archived tasks';

  @override
  String get taskListArchivedActions => 'Archive actions';

  @override
  String get taskListDeleteAllArchivedMenu => 'Delete all archived tasks…';

  @override
  String get taskListDeleteAllArchivedBusy => 'Processing…';

  @override
  String taskListDeleteAllArchivedUnavailable(String projects) {
    return 'These projects cannot be processed right now: $projects. Try again after reconnecting.';
  }

  @override
  String taskListDeleteAllArchivedResult(
      String deleted, String failed, String skipped) {
    return 'Deleted $deleted, skipped $skipped, failed $failed.';
  }

  @override
  String get taskListDeleteAllArchivedError =>
      'The operation or list refresh failed. Refresh to check the remaining tasks.';

  @override
  String get confirmDialogTaskArchiveTitle => 'Archive this task?';

  @override
  String confirmDialogTaskArchiveDescription(String taskTitle) {
    return 'Task “$taskTitle” will move to the archive list and can still be restored later.';
  }

  @override
  String get botsTitle => 'Bots';

  @override
  String get botsDescription =>
      'Connect external chats and webhooks to Reev bots.';

  @override
  String get botsListTitle => 'Bots';

  @override
  String get botsAddBot => 'New bot';

  @override
  String get botsAddBinding => 'Add binding';

  @override
  String get botsSetupChooseBot => 'Choose bot';

  @override
  String get botsSetupCreateBot => 'Create bot';

  @override
  String get botsSetupCreateAndTest => 'Test and continue';

  @override
  String get botsSetupBindBot => 'Bind bot';

  @override
  String get botsSetupSetBot => 'Set bot';

  @override
  String get botsSetupNext => 'Next';

  @override
  String get botsSetupFinish => 'Finish';

  @override
  String get botsSetupBindDescription =>
      'Create a bind code, then send the bind command in the bot private chat.';

  @override
  String get botsSetupBindCodeCreating => 'Creating bind code...';

  @override
  String botsSetupBindExpiresIn(String time) {
    return 'Bind code expires in $time';
  }

  @override
  String get botsSetupBindRegenerating =>
      'Bind code expired. Creating a new one...';

  @override
  String get botsSetupRefreshBindCode => 'Refresh code';

  @override
  String botsSetupBound(num count) {
    return '$count user(s) bound. Continue to configure this bot.';
  }

  @override
  String botsSetupBindAdvanceIn(num seconds) {
    return 'Continuing in ${seconds}s.';
  }

  @override
  String get botsSetupAllowedWorkspaces => 'Allowed workspaces';

  @override
  String get botsSetupAllowedAll => 'Allow all workspaces (*)';

  @override
  String get botsSetupAllowedSelected => 'Allow selected workspaces only';

  @override
  String get botsSetupAllowedAllShort => 'All';

  @override
  String get botsSetupAllowedSelectedShort => 'Selected';

  @override
  String get botsSetupAllowedAllDescription =>
      'This bot can use every configured workspace.';

  @override
  String get botsSetupDescriptionChooseBot =>
      'Choose the third-party chat bot to connect.';

  @override
  String get botsSetupDescriptionCreateBot =>
      'Enter bot or webhook credentials. The next step tests connectivity first.';

  @override
  String get botsSetupDescriptionBindBot =>
      'Create a bind code and bind the account in the bot private chat.';

  @override
  String get botsSetupDescriptionSetBot =>
      'Set the default context, allowed workspaces, and third-party reply detail.';

  @override
  String get botsSetupGuideCreateTitle => 'Preparation guide';

  @override
  String get botsSetupGuideBindTitle => 'Binding guide';

  @override
  String get botsSetupGuideCreateNote =>
      'Prepare the third-party side first, then come back and click Test and continue.';

  @override
  String get botsSetupCallbackUrlTitle => 'Callback URL';

  @override
  String get botsSetupCallbackUrlDescriptionWebhook =>
      'Your external system should send inbound message callbacks to this address. Asynchronous outbound replies still use the Webhook URL entered on the left.';

  @override
  String get botsSetupCallbackUrlDescriptionWebhookBind =>
      'Webhook binding uses the same endpoint: send a private callback request here with text = /bind <code>.';

  @override
  String get botsSetupGuideTelegramCreate1 =>
      'Open @BotFather in Telegram and create a new bot.';

  @override
  String get botsSetupGuideTelegramCreate2 =>
      'Copy the HTTP API token returned by BotFather and paste it into this form.';

  @override
  String get botsSetupGuideTelegramCreate3 =>
      'It helps to open the bot\'s private chat now because the bind command must be sent there.';

  @override
  String get botsSetupGuideTelegramBind1 =>
      'Return to Telegram and open the private chat with the bot you created.';

  @override
  String botsSetupGuideTelegramBind2(String command) {
    return 'If the chat has never started, press Start or send any message first, then send $command.';
  }

  @override
  String get botsSetupGuideTelegramBind3 =>
      'Come back here after Telegram confirms the bind succeeded.';

  @override
  String get botsSetupGuideWeixinCreate1 =>
      'Start Weixin QR login, scan the QR code with Weixin, then confirm on your phone.';

  @override
  String get botsSetupGuideWeixinCreate2 =>
      'Reev saves the bot_token returned by iLink automatically; after scanning, send any message to the bot in Weixin to activate the chat.';

  @override
  String get botsSetupGuideWeixinCreate3 =>
      'Reev uses a built-in iLink client: `/ilink/bot/getupdates` for long polling and `/ilink/bot/sendmessage` for replies.';

  @override
  String get botsSetupGuideWeixinBind1 =>
      'Open the Weixin direct chat you want to bind.';

  @override
  String botsSetupGuideWeixinBind2(String command) {
    return 'Send $command.';
  }

  @override
  String get botsSetupGuideWeixinBind3 =>
      'Come back here after the bind succeeds to finish the workspace and CLI defaults.';

  @override
  String get botsSetupGuideFeishuCreate1 =>
      'Create a self-built app in the Feishu/Lark developer console and enable bot capability.';

  @override
  String get botsSetupGuideFeishuCreate2 =>
      'Copy the App ID and App Secret, then enable persistent connection events for `im.message.receive_v1` and card actions.';

  @override
  String get botsSetupGuideFeishuCreate3 =>
      'Choose the matching Feishu or Lark domain here, then paste the credentials into the form.';

  @override
  String get botsSetupGuideFeishuBind1 =>
      'Install the app into your tenant and open a direct chat with the bot.';

  @override
  String botsSetupGuideFeishuBind2(String command) {
    return 'Send $command in that direct chat.';
  }

  @override
  String get botsSetupGuideFeishuBind3 =>
      'Return here after the bind succeeds to finish the workspace and CLI defaults.';

  @override
  String get botsSetupGuideWebhookCreate1 =>
      'Webhook mode does not require a native bot in the third-party product; your integration only needs to POST messages to Reev.';

  @override
  String get botsSetupGuideWebhookCreate2 =>
      'Set a shared secret first; add an outbound webhook URL as well if you want asynchronous replies pushed back.';

  @override
  String get botsSetupGuideWebhookCreate3 =>
      'Keep one stable userId per external user so binding and future context resolve to the same person.';

  @override
  String get botsSetupGuideWebhookBind1 =>
      'POST a private-message callback to Reev\'s `/api/bots/webhook` endpoint.';

  @override
  String botsSetupGuideWebhookBind2(String command) {
    return 'The payload should at least include this botId, a stable userId, `chatType: \"private\"`, and set text to $command.';
  }

  @override
  String get botsSetupGuideWebhookBind3 =>
      'If the bot uses a secret, also send `x-zcode-bot-secret`; then return here after the bind succeeds.';

  @override
  String get botsSetupFooterChoose => 'Choose a supported bot to continue.';

  @override
  String get botsSetupFooterCreate => 'Connectivity must pass before binding.';

  @override
  String get botsSetupTestSuccess => 'Connectivity test passed';

  @override
  String get botsSetupTestFailed => 'Connectivity test failed';

  @override
  String get botsSetupFooterBind =>
      'The bind code initially allows all workspaces; the final scope is saved next.';

  @override
  String get botsSetupFooterSet =>
      'Finish enables the bot and returns it to the added list.';

  @override
  String get botsSetupDiscardTitle => 'Discard this bot?';

  @override
  String get botsSetupDiscardDescription =>
      'This setup flow is not finished. The temporary bot will be deleted.';

  @override
  String get botsSetupDiscardConfirm => 'Discard setup';

  @override
  String get botsRefresh => 'Refresh bots';

  @override
  String get botsNamePlaceholder => 'Bot name';

  @override
  String get botsCredentialPlaceholder => 'Link bot';

  @override
  String get botsWeixinBotTokenPlaceholder =>
      'Saved after QR login; you can also paste bot_token manually';

  @override
  String get botsWebhookSecretPlaceholder => 'Webhook secret';

  @override
  String get botsWebhookUrlPlaceholder => 'Outbound webhook URL';

  @override
  String get botsFeishuAppIdPlaceholder => 'Feishu App ID';

  @override
  String get botsFeishuAppSecretPlaceholder => 'Feishu App Secret';

  @override
  String get botsCallbackSecretPlaceholder => 'Callback secret';

  @override
  String get botsFeishuRegistrationTitle => 'Scan to create app';

  @override
  String get botsFeishuRegistrationDescription =>
      'Scan to create an app and save credentials.';

  @override
  String get botsFeishuRegistrationButton => 'Scan';

  @override
  String get botsFeishuRegistrationQrAlt => 'Feishu app registration QR code';

  @override
  String get botsFeishuRegistrationScanHint =>
      'Scan with Feishu/Lark and confirm app creation.';

  @override
  String get botsFeishuRegistrationScanHintFeishu =>
      'Scan with Feishu and confirm app creation.';

  @override
  String get botsFeishuRegistrationScanHintLark =>
      'Scan with Lark and confirm app creation.';

  @override
  String get botsFeishuRegistrationStarted => 'Feishu registration started';

  @override
  String get botsFeishuRegistrationSuccess => 'Feishu app credentials filled';

  @override
  String botsFeishuRegistrationFailed(String error) {
    return 'Failed to start Feishu registration: $error';
  }

  @override
  String get botsFeishuRegistrationExpired =>
      'The QR code expired. Start again.';

  @override
  String get botsFeishuRegistrationAccessDenied => 'Registration was denied.';

  @override
  String get botsFeishuRegistrationExpiredAlt2 =>
      'The QR code expired. Start again.';

  @override
  String get botsFeishuRegistrationError => 'Registration failed.';

  @override
  String botsEnabledToggle(String name) {
    return 'Enable $name';
  }

  @override
  String get botsReplyGranularity => 'Bot reply granularity';

  @override
  String get botsReplyGranularityDescription => 'Message detail level.';

  @override
  String get botsReplyGranularityAssistantChanges => 'Standard reply';

  @override
  String get botsReplyGranularityAssistantChangesDescription =>
      'Send assistant text and file changes, without tool-call progress.';

  @override
  String get botsReplyGranularityAssistantToolcallsChanges => 'Full reply';

  @override
  String get botsReplyGranularityAssistantToolcallsChangesDescription =>
      'Send assistant text, tool-call progress, and file changes.';

  @override
  String get botsReplyGranularitySummaryChanges => 'Summary reply';

  @override
  String get botsReplyGranularitySummaryChangesDescription =>
      'Send only the final result and change summary for quieter notifications.';

  @override
  String get botsReplyGranularityStreamingCard => 'Streaming card';

  @override
  String get botsReplyGranularityStreamingCardDescription =>
      'Feishu/Lark only support Card JSON 2.0 streaming cards, with tool calls shown only as collapsed summaries.';

  @override
  String get botsAdd => 'Add';

  @override
  String get botsChannelTelegram => 'Telegram';

  @override
  String get botsChannelWeixin => 'Weixin';

  @override
  String get botsChannelFeishu => 'Feishu';

  @override
  String get botsChannelLark => 'Lark';

  @override
  String get botsChannelDingding => 'DingTalk';

  @override
  String get botsChannelDiscord => 'Discord';

  @override
  String get botsChannelWecom => 'WeCom';

  @override
  String get botsChannelWebhook => 'Webhook';

  @override
  String get botsNewBotTitle => 'New bot';

  @override
  String get botsNewBotChooseChannel => 'Choose channel';

  @override
  String get botsNewBotDescription =>
      'Choose where this bot will receive messages. After selecting a channel, configure credentials, binding, allowed workspaces, and defaults.';

  @override
  String get botsNewBotSelectProviderHint =>
      'Choose a channel on the right to create a bot.';

  @override
  String get botsNewBotFallbackName => 'New bot';

  @override
  String get botsNewBotComingSoon => 'Coming soon';

  @override
  String get botsNewBotProviderDescriptionTelegram =>
      'Create a bot, then bind by message.';

  @override
  String get botsNewBotProviderDescriptionWeixin =>
      'Scan to log in; first message activates.';

  @override
  String get botsNewBotProviderDescriptionFeishu =>
      'Scan to create an app, then bind by message.';

  @override
  String get botsNewBotProviderDescriptionLark =>
      'Scan to create an app, then bind by message.';

  @override
  String get botsNewBotProviderDescriptionDingding =>
      'DingTalk bot integration is planned.';

  @override
  String get botsNewBotProviderDescriptionWebhook =>
      'Receive callbacks from your own system and optionally push replies back.';

  @override
  String get botsNewBotProviderDescriptionDiscord =>
      'Discord bot integration is planned.';

  @override
  String get botsNewBotProviderDescriptionWecom =>
      'WeCom bot integration is planned.';

  @override
  String get botsEmpty => 'No bots configured.';

  @override
  String get botsName => 'Bot name';

  @override
  String get botsProvider => 'Channel';

  @override
  String get botsEnabled => 'Enabled';

  @override
  String get botsEnabledDescription =>
      'Turn this bot on or off and clear its runtime state.';

  @override
  String get botsCredential => 'Credential';

  @override
  String get botsWebhookSecret => 'Webhook secret';

  @override
  String get botsWebhookUrl => 'Webhook URL';

  @override
  String get botsProviderSettings => 'Channel settings';

  @override
  String get botsProviderSettingsTelegram => 'Save the BotFather token.';

  @override
  String get botsProviderSettingsWeixin =>
      'Credentials are saved after scan; the first Weixin message activates the chat.';

  @override
  String get botsProviderSettingsFeishu => 'Scan to get app credentials.';

  @override
  String get botsProviderSettingsLark => 'Scan to get app credentials.';

  @override
  String get botsProviderSettingsWebhook =>
      'Webhook uses a callback secret for inbound requests and an optional outbound URL for replies.';

  @override
  String get botsProviderSettingsDiscord =>
      'Discord support is not available yet.';

  @override
  String get botsProviderSettingsWecom => 'WeCom support is not available yet.';

  @override
  String get botsTelegramBotToken => 'Link bot';

  @override
  String get botsWeixinRegistrationTitle => 'Weixin QR login';

  @override
  String get botsWeixinRegistrationDescription =>
      'Scan to log in, then send any message in Weixin to activate the chat.';

  @override
  String get botsWeixinRegistrationButton => 'Scan';

  @override
  String get botsWeixinRegistrationQrAlt => 'Weixin login QR code';

  @override
  String get botsWeixinRegistrationScanHint =>
      'Scan with Weixin and confirm login.';

  @override
  String get botsWeixinRegistrationStarted => 'Weixin QR login started';

  @override
  String get botsWeixinRegistrationSuccess =>
      'Weixin bot linked. Send any message in Weixin to activate it.';

  @override
  String get botsWeixinActivationHint =>
      'Send any message to the bot in Weixin; the first message will receive a welcome and command guide.';

  @override
  String botsWeixinRegistrationFailed(String error) {
    return 'Failed to start Weixin QR login: $error';
  }

  @override
  String get botsWeixinRegistrationPending => 'Waiting for scan';

  @override
  String get botsWeixinRegistrationScanned =>
      'Scanned, waiting for confirmation';

  @override
  String get botsWeixinRegistrationSuccessAlt2 => 'Login succeeded';

  @override
  String get botsWeixinRegistrationExpired =>
      'The QR code expired. Start again.';

  @override
  String get botsWeixinRegistrationError => 'Login failed.';

  @override
  String get botsWeixinBotToken => 'Weixin bot_token';

  @override
  String get botsFeishuAppSecret => 'Feishu App Secret';

  @override
  String get botsCallbackSecret => 'Callback secret';

  @override
  String get botsWebhookOutboundUrl => 'Outbound Webhook URL';

  @override
  String get botsWebhookAuthHeaderName => 'Auth header name';

  @override
  String get botsFeishuAppId => 'Feishu App ID';

  @override
  String get botsSaveSecrets => 'Save secrets';

  @override
  String get botsSaveSecret => 'Save';

  @override
  String get botsRemoveSecret => 'Remove secret';

  @override
  String botsRemoveSecretFailed(String error) {
    return 'Failed to remove secret: $error';
  }

  @override
  String get botsBotToken => 'Link bot';

  @override
  String get botsBotTokenDescriptionTelegram => 'Save the BotFather token.';

  @override
  String get botsBotTokenDescriptionFeishu => 'Scan to get app credentials.';

  @override
  String get botsBotTokenDescriptionLark => 'Scan to get app credentials.';

  @override
  String get botsBotTokenDescriptionWeixin =>
      'Credentials are saved after scan.';

  @override
  String get botsBotTokenDescriptionWebhook =>
      'Used to connect this webhook bot.';

  @override
  String get botsTelegramBotFatherQrAlt => 'Telegram BotFather QR code';

  @override
  String get botsTelegramBotFatherScanHint =>
      'Scan to open BotFather, create a bot, and paste the token.';

  @override
  String get botsOpenBotFather => 'Open BotFather';

  @override
  String get botsConnected => 'Connected';

  @override
  String get botsNotConnected => 'Not connected';

  @override
  String get botsRuntimeTelegramLongPollingRunning =>
      'Telegram long polling is running.';

  @override
  String get botsRuntimeTelegramLongPollingStarting =>
      'Telegram long polling is starting.';

  @override
  String get botsRuntimeTelegramLongPollingStopped =>
      'Telegram long polling is stopped.';

  @override
  String get botsRuntimeTelegramLongPollingHandledElsewhere =>
      'Telegram long polling is handled by another Reev window.';

  @override
  String get botsRuntimeTelegramTokenMissing =>
      'Telegram bot credential is missing.';

  @override
  String get botsRuntimeTelegramPollingFailedRetrying =>
      'Telegram polling failed; retrying.';

  @override
  String get botsRuntimeFeishuWebSocketStarting =>
      'Feishu WebSocket is starting.';

  @override
  String get botsRuntimeFeishuWebSocketConnecting =>
      'Feishu WebSocket is connecting.';

  @override
  String get botsRuntimeFeishuWebSocketRunning =>
      'Feishu WebSocket is running.';

  @override
  String get botsRuntimeFeishuWebSocketStopped =>
      'Feishu WebSocket is stopped.';

  @override
  String get botsRuntimeConnectionFailed => 'Bot connection failed';

  @override
  String get botsRuntimeFeishuConnectionFailed => 'Feishu connection failed';

  @override
  String get botsRuntimeLarkConnectionFailed => 'Lark connection failed';

  @override
  String get botsRuntimeCannotConnectFeishu => 'Unable to connect to Feishu';

  @override
  String get botsRuntimeCannotConnectLark => 'Unable to connect to Lark';

  @override
  String get botsRuntimeFeishuConnectionInterrupted =>
      'Feishu connection interrupted';

  @override
  String get botsRuntimeLarkConnectionInterrupted =>
      'Lark connection interrupted';

  @override
  String get botsRuntimeBoundConnectionInterrupted => 'Disconnected';

  @override
  String get botsRuntimeBoundConnectionInterruptedDescription =>
      'The bot is bound, but its persistent connection is interrupted.';

  @override
  String get botsRuntimeCredentialsSavedConnectionFailedDescription =>
      'App credentials are saved, but the persistent connection failed.';

  @override
  String get botsRuntimeConnectionBlocksBinding =>
      'The bot cannot receive messages, so binding is temporarily unavailable.';

  @override
  String get botsRuntimeFeishuConnectionRecoverySuggestion =>
      'The long-connection limit may have been reached, or Feishu may be busy. Try again later; if the problem persists, bind a new bot.';

  @override
  String get botsRuntimeLarkConnectionRecoverySuggestion =>
      'The long-connection limit may have been reached, or Lark may be busy. Try again later; if the problem persists, bind a new bot.';

  @override
  String get botsRuntimeErrorCode => 'Error code';

  @override
  String get botsRuntimeErrorDetail => 'Details';

  @override
  String get botsRuntimeUnknownError => 'Unknown connection error';

  @override
  String get botsRuntimeWeixinLongPollingRunning =>
      'Weixin long polling is running.';

  @override
  String get botsRuntimeWeixinLongPollingStarting =>
      'Weixin long polling is starting.';

  @override
  String get botsRuntimeWeixinLongPollingStopped =>
      'Weixin long polling is stopped.';

  @override
  String get botsRuntimeBotDisabled => 'Bot is disabled.';

  @override
  String get botsScanQrCode => 'Scan QR code';

  @override
  String get botsAuthorizationQr => 'Authorization QR';

  @override
  String get botsBindCommand => 'Bind command';

  @override
  String get botsBinding => 'Binding';

  @override
  String get botsAllowedCommands => 'Allowed commands';

  @override
  String get botsUnbound => 'Not bound';

  @override
  String get botsGenerateBindCode => 'Generate bind code';

  @override
  String get botsResetState => 'Reset state';

  @override
  String get botsAllowedWorkspaces => 'Project access';

  @override
  String get botsAllowedWorkspacesAll => 'All';

  @override
  String get botsAllowedWorkspacesModeAll => 'All projects';

  @override
  String get botsAllowedWorkspacesModeSelected => 'Selected projects';

  @override
  String get botsAllowedWorkspacesAllDescription =>
      'This bot can use any configured project.';

  @override
  String botsBotMeta(String users, String workspace) {
    return '$users bound users · workspace $workspace';
  }

  @override
  String botsBotSummary(String users, String workspace, String workspaces) {
    return '$users users · $workspaces workspaces · $workspace';
  }

  @override
  String get botsEditDescription =>
      'Review runtime state, default context, reply detail, and bound users.';

  @override
  String get botsEditBasicSettings => 'Basic settings';

  @override
  String get botsEditBinding => 'Bound users';

  @override
  String get botsEditEmptyUsers =>
      'No users bound yet. Create a bind code, then send the bind command in the bot private chat.';

  @override
  String botsEditUserWorkspaces(num count) {
    return '$count workspace(s) allowed';
  }

  @override
  String get botsTest => 'Test';

  @override
  String get botsBind => 'Bind';

  @override
  String get botsUnbind => 'Unbind';

  @override
  String get botsDelete => 'Delete bot';

  @override
  String get botsDeleteDescription => 'Remove this bot.';

  @override
  String botsDeleteConfirmTitle(String name) {
    return 'Delete bot \"$name\"?';
  }

  @override
  String get botsDeleteConfirmDescription =>
      'This removes the bot configuration, credentials, and binding state. This cannot be undone.';

  @override
  String get botsBindCode => 'Binding code';

  @override
  String botsBindHint(String command) {
    return 'Send $command in a private bot chat.';
  }

  @override
  String botsBindCodeExpires(String time) {
    return 'Bind code expires in $time';
  }

  @override
  String get botsBindCodeExpired => 'Bind code expired. Generate a new code.';

  @override
  String get botsBindSuccess => 'Bound successfully';

  @override
  String get botsCopyBindCommand => 'Copy bind command';

  @override
  String get botsBindCommandGuide =>
      'Copy the bind command below, then send it to the bot in a private chat.';

  @override
  String get botsBindCommandStepCopy => 'Copy the bind command';

  @override
  String get botsBindCommandStepOpenChat =>
      'Open the private chat with the bot';

  @override
  String get botsBindCommandStepSend =>
      'Paste and send it to bind the current workspace';

  @override
  String get botsBindCommandCopied =>
      'Bind command copied. Open the private bot chat, then paste and send it.';

  @override
  String botsBindCommandCopyFailed(String error) {
    return 'Failed to copy bind command: $error';
  }

  @override
  String botsLoadFailed(String error) {
    return 'Failed to load bots: $error';
  }

  @override
  String get botsSaveSuccess => 'Bot saved';

  @override
  String botsSaveFailed(String error) {
    return 'Failed to save bot: $error';
  }

  @override
  String botsTestFailed(String error) {
    return 'Bot test failed: $error';
  }

  @override
  String get botsBindCodeCreated => 'Binding code created';

  @override
  String botsBindCodeFailed(String error) {
    return 'Failed to create binding code: $error';
  }

  @override
  String get botsUnbindSuccess => 'Bot unbound';

  @override
  String botsUnbindFailed(String error) {
    return 'Failed to unbind bot: $error';
  }

  @override
  String botsDeleteFailed(String error) {
    return 'Failed to delete bot: $error';
  }

  @override
  String get welcomeTitle => 'Welcome to Reev';

  @override
  String get welcomeUsername => 'Username';

  @override
  String get welcomePassword => 'Password';

  @override
  String get welcomeLogin => 'Login';

  @override
  String get welcomeLoggingIn => 'Logging in...';

  @override
  String get welcomeLoginFailed => 'Login failed';

  @override
  String get loginTitle => 'Welcome to Reev';

  @override
  String get loginDescription => 'Connect your account to start using Reev';

  @override
  String loginOauthActiveProviderHint(String provider) {
    return 'Current active provider: $provider. Signing in again replaces the current identity.';
  }

  @override
  String get loginOauthLoadingProviders => 'Loading account providers...';

  @override
  String get loginOauthNoProviders =>
      'No account providers are available right now. Please try again later.';

  @override
  String loginOauthButton(String provider) {
    return 'Continue with $provider';
  }

  @override
  String get loginOauthButtonZai => 'Connect to Z.ai';

  @override
  String get loginOauthButtonBigmodel => 'Connect to BigModel';

  @override
  String get loginOauthRegionTagZai => 'Global';

  @override
  String get loginOauthRegionTagBigmodel => 'CN';

  @override
  String loginOauthWaiting(String provider) {
    return 'Waiting for $provider authentication...';
  }

  @override
  String get loginOauthLoginFailure => 'Login failed, please try again';

  @override
  String get loginOauthCancel => 'Cancel';

  @override
  String get loginOauthRetry => 'Retry login';

  @override
  String get loginExpiredTitle => 'Your session has expired';

  @override
  String get loginExpiredDescription =>
      'To keep your account secure, please sign in again.';

  @override
  String get loginExpiredAction => 'Sign in again';

  @override
  String get loginExpiredRestart => 'Confirm and restart';

  @override
  String get loginUseApiKey => 'Use API key';

  @override
  String get loginApiKeyTitle => 'API Key';

  @override
  String get loginApiKeyPlaceholder => 'Enter API key';

  @override
  String get loginApiKeyProviderLabel => 'API key provider';

  @override
  String get loginApiKeyProviderZai => 'Z.ai';

  @override
  String get loginApiKeyProviderBigmodel => 'BigModel';

  @override
  String get loginApiKeyGetApiKey => 'Get API Key';

  @override
  String get loginApiKeyCancel => 'Cancel';

  @override
  String get loginApiKeyContinue => 'Continue';

  @override
  String get loginApiKeyEmptyError => 'Enter an API key.';

  @override
  String loginApiKeyProviderMissingError(String provider) {
    return 'Built-in provider configuration for $provider was not found. Please try again later.';
  }

  @override
  String loginApiKeySaveError(String error) {
    return 'Failed to save API key: $error';
  }

  @override
  String loginApiKeySkipError(String error) {
    return 'Failed to skip API key setup: $error';
  }

  @override
  String get loginSkip => 'Skip for now';

  @override
  String get settingsOnboarding => 'Onboard';

  @override
  String get settingsOnboardingDescription =>
      'Choose your role, interface mode, and preferences again. Use Migration settings to import data.';

  @override
  String get settingsOnboardingOpen => 'Open onboarding';

  @override
  String appCurrentTheme(String theme) {
    return 'Current: $theme';
  }

  @override
  String get appLogin => 'Reev Agent';

  @override
  String get appLogout => 'Disconnect';

  @override
  String get logoutConfirmTitle => 'Disconnect and restart Reev?';

  @override
  String logoutConfirmDescriptionWithRunningSessions(num count) {
    return '$count session(s) are currently running. Disconnecting will interrupt them and restart the app.';
  }

  @override
  String get logoutConfirmDescriptionDefault =>
      'The app will restart after disconnecting. You will need to connect your account again.';

  @override
  String get logoutConfirmOk => 'Disconnect and restart';

  @override
  String get logoutConfirmCancel => 'Cancel';

  @override
  String sidebarProfileAccountId(String id) {
    return 'ID: $id';
  }

  @override
  String get sidebarProfileCopyUserId => 'Click to copy user ID';

  @override
  String get sidebarProfileUserIdCopied => 'User ID copied';

  @override
  String get sidebarProfileUserIdCopyFailed => 'Copy failed. Please try again';

  @override
  String get sidebarProfileNotLoggedIn => 'Reev Agent';

  @override
  String get appSelectFile => 'Select a file to get started';

  @override
  String get appWorkspace => 'Workspace';

  @override
  String get browserTitle => 'Browser';

  @override
  String get browserAddressPlaceholder => 'Enter a URL and press Enter';

  @override
  String get browserPermissionPromptAriaLabel => 'Site permission request';

  @override
  String get browserPermissionWantsToUse => 'wants to use';

  @override
  String get browserPermissionSiteInfo => 'View site information';

  @override
  String get browserPermissionSettings => 'Site permissions';

  @override
  String get browserPermissionClose => 'Close';

  @override
  String get browserPermissionSaved =>
      'Permissions updated. Reload the page to apply changes to active resources.';

  @override
  String get browserPermissionReadError => 'Could not load permissions.';

  @override
  String get browserPermissionSaveError => 'Could not save permission changes.';

  @override
  String get browserPermissionResetError =>
      'Could not complete the permission reset.';

  @override
  String get browserPermissionRetry => 'Retry';

  @override
  String get browserPermissionUnsupported =>
      'Site permissions are available in the desktop browser.';

  @override
  String get browserPermissionReset => 'Reset site permissions';

  @override
  String get browserPermissionResetDone =>
      'Permissions reset. Reload the page to request access again.';

  @override
  String get browserPermissionAllowOnce => 'Allow once';

  @override
  String get browserPermissionAllowAlways => 'Allow on this site';

  @override
  String get browserPermissionBlockAlways => 'Block';

  @override
  String get browserPermissionCancel => 'Cancel';

  @override
  String get browserPermissionShare => 'Share';

  @override
  String get browserPermissionMedia => 'camera and microphone';

  @override
  String get browserPermissionMediaVideo => 'camera';

  @override
  String get browserPermissionMediaAudio => 'microphone';

  @override
  String get browserPermissionMediaBoth => 'camera and microphone';

  @override
  String get browserPermissionClipboardRead => 'clipboard reading';

  @override
  String get browserPermissionGeolocation => 'location';

  @override
  String get browserPermissionNotifications => 'notifications';

  @override
  String get browserPermissionMidi => 'MIDI devices';

  @override
  String get browserPermissionIdleDetection => 'idle detection';

  @override
  String get browserPermissionSpeakerSelection => 'audio output selection';

  @override
  String get browserPermissionWindowManagement => 'window management';

  @override
  String get browserPermissionStorageAccess => 'storage access';

  @override
  String get browserPermissionKeyboardLock => 'keyboard lock';

  @override
  String get browserPermissionFileSystem => 'file access';

  @override
  String get browserPermissionDeviceHid => 'HID devices';

  @override
  String get browserPermissionDeviceUsb => 'USB devices';

  @override
  String get browserPermissionDeviceSerial => 'serial devices';

  @override
  String get browserPermissionDeviceBluetooth => 'Bluetooth devices';

  @override
  String get browserPermissionUnknownCapability => 'an unknown capability';

  @override
  String browserPermissionScreenShareTitle(String origin) {
    return '$origin wants to share your screen';
  }

  @override
  String get browserPermissionScreenShareDescription =>
      'Choose the screen or window to share. This choice applies only to this session.';

  @override
  String browserPermissionDeviceTitle(String origin) {
    return '$origin wants to connect a device';
  }

  @override
  String get browserPermissionConnect => 'Connect';

  @override
  String get browserPermissionScreenGroupScreen => 'Entire Screen';

  @override
  String get browserPermissionScreenGroupWindow => 'Window';

  @override
  String get browserPermissionStateAllow => 'Allow';

  @override
  String get browserPermissionStateDeny => 'Block';

  @override
  String get browserPermissionStateAsk => 'Ask';

  @override
  String get browserBack => 'Back';

  @override
  String get browserForward => 'Forward';

  @override
  String get browserReload => 'Refresh';

  @override
  String get browserMore => 'More browser actions';

  @override
  String get browserOpenExternal => 'Open in default browser';

  @override
  String get browserDevtools => 'Open DevTools';

  @override
  String get browserResponsiveEnter => 'Free-size viewport';

  @override
  String get browserResponsiveExit => 'Exit free-size viewport';

  @override
  String get browserResponsiveViewport => 'Free-size browser viewport';

  @override
  String get browserResponsiveResizeWidth => 'Resize browser viewport width';

  @override
  String get browserResponsiveResizeHeight => 'Resize browser viewport height';

  @override
  String get browserResponsiveWidth => 'Browser viewport width';

  @override
  String get browserResponsiveHeight => 'Browser viewport height';

  @override
  String get browserResponsiveZoom => 'Browser preview zoom';

  @override
  String get browserResponsiveFitToWindow => 'Fit to window';

  @override
  String browserResponsiveDimensionRangeError(String max, String min) {
    return 'Enter an integer between $min and $max';
  }

  @override
  String get browserElementPickerStart => 'Select page element for chat';

  @override
  String get browserElementPickerCancel => 'Cancel element selection';

  @override
  String browserElementPickerFailed(String message) {
    return 'Failed to select page element: $message';
  }

  @override
  String get browserElementPickerPopoverBackground => 'Background';

  @override
  String get browserElementPickerPopoverColor => 'Color';

  @override
  String get browserElementPickerPopoverFont => 'Font';

  @override
  String get browserShow => 'Toggle browser';

  @override
  String get browserHide => 'Toggle browser';

  @override
  String get browserToggle => 'Toggle browser';

  @override
  String get browserClose => 'Close browser pane';

  @override
  String get browserDesktopOnly => 'Browser pane is available on desktop only';

  @override
  String get browserEmpty => 'Paste or type a URL to open a page.';

  @override
  String get browserGuestFailedTitle => 'The built-in browser failed to start';

  @override
  String get browserGuestFailedDescription =>
      'The browser process exited before it could display the page. You can retry after checking the system environment.';

  @override
  String browserGuestFailedDetail(String exitCode, String reason) {
    return 'Renderer: $reason (exit code $exitCode)';
  }

  @override
  String get browserGuestFailedRetry => 'Retry browser';

  @override
  String get browserInvalidUrl =>
      'Only http, https, file, about, and data URLs are supported';

  @override
  String browserLoadFailed(String message) {
    return 'Failed to load page: $message';
  }

  @override
  String get browserLoadErrorTitle => 'This page could not be opened';

  @override
  String get browserLoadErrorCertTitle =>
      'This site\'s HTTPS certificate is not trusted';

  @override
  String get browserLoadErrorCertHint =>
      'If you trust this address, enable \"Ignore certificate errors\" under Settings → Browser → Security, then restart the app to access it.';

  @override
  String get browserLoadErrorRetry => 'Reload';

  @override
  String get browserResizeDuringOperationWarning =>
      'The browser size changed and may affect the current automated action';

  @override
  String get diffTitle => 'Diff';

  @override
  String get diffToggle => 'Toggle diff panel';

  @override
  String get diffClose => 'Close diff panel';

  @override
  String get sidePaneExpand => 'Expand side pane';

  @override
  String get sidePaneCollapse => 'Collapse side pane';

  @override
  String get sidePaneTogglePanel => 'Toggle panel';

  @override
  String get sidePaneFullViewEnter => 'Enter full view';

  @override
  String get sidePaneFullViewExit => 'Exit full view';

  @override
  String get sidePaneFullViewOpenAnswer => 'Show messages';

  @override
  String get sidePaneFullViewMinimize => 'Minimize editor';

  @override
  String get sidePaneFullViewRestore => 'Restore editor';

  @override
  String get sidePaneFullViewOpenConversation => 'Open in full view';

  @override
  String get sidePaneFullViewHandle => 'Drag to move · Click for options';

  @override
  String get sidePaneFullViewExpandMessages => 'Expand messages';

  @override
  String get sidePaneFullViewCollapseMessages => 'Collapse messages';

  @override
  String get sidePaneFullViewStatusRunning => 'Running';

  @override
  String get sidePaneFullViewStatusIdle => 'Idle';

  @override
  String get sidePaneMaximize => 'Expand panel';

  @override
  String get sidePaneRestoreSize => 'Restore panel width';

  @override
  String get sidePaneAddTab => 'Add tab';

  @override
  String get sidePaneNewTab => 'New tab';

  @override
  String get sidePaneOpenTab => 'New tab';

  @override
  String get sidePaneSubagent => 'Subagent';

  @override
  String get sidePaneSubagentDirectory => 'Subagents';

  @override
  String get sidePaneSelectionChat => 'Side conversation';

  @override
  String get sidePaneWorkflowRun => 'Workflow run';

  @override
  String get sidePaneWorkflowDirectory => 'Workflow runs';

  @override
  String get sidePaneWorkflowActor => 'Workflow subagent';

  @override
  String get sidePaneWorkflowScript => 'Script steps';

  @override
  String get sidePaneWorkflowArtifact => 'Artifact';

  @override
  String get subagentDirectoryTitle => 'Subagents';

  @override
  String get subagentDirectoryRunning => 'Running';

  @override
  String get subagentDirectoryRunningEmpty => 'No running subagents';

  @override
  String get subagentDirectoryEnded => 'Ended';

  @override
  String get subagentDirectoryShowMore => 'Show 20 more';

  @override
  String get subagentDirectoryLoadFailed => 'Unable to load subagents.';

  @override
  String get subagentDirectoryPhasePrewarming => 'Starting up';

  @override
  String get subagentDirectoryPhaseRunning => 'Working';

  @override
  String get subagentDirectoryPhaseCompletedSuccess => 'Finished';

  @override
  String get subagentDirectoryPhaseCompletedInterrupted => 'Interrupted';

  @override
  String get subagentDirectoryPhaseError => 'Failed';

  @override
  String get subagentDirectoryPhaseDraft => 'Draft';

  @override
  String get subagentDirectoryPhaseIdle => 'Idle';

  @override
  String subagentDirectoryQueued(int count) {
    return '$count queued';
  }

  @override
  String get subagentDirectoryStatusRunning => 'Running';

  @override
  String get subagentDirectoryStatusWaiting => 'Waiting';

  @override
  String get subagentDirectoryStatusBlocked => 'Blocked';

  @override
  String get subagentDirectoryStatusSuccess => 'Completed';

  @override
  String get subagentDirectoryStatusFailed => 'Failed';

  @override
  String get subagentDirectoryStatusCancelled => 'Cancelled';

  @override
  String get subagentDirectoryStatusLost => 'Lost';

  @override
  String get chatStatusPanelEndedAgents => 'Ended';

  @override
  String get chatStatusPanelEndedWorkflows => 'Ended workflows';

  @override
  String chatStatusPanelWorkflowsLive(num count) {
    return '$count running';
  }

  @override
  String get workflowDirectoryTitle => 'Workflow runs';

  @override
  String get workflowDirectoryRunning => 'Running';

  @override
  String get workflowDirectoryRunningEmpty => 'No workflows are running';

  @override
  String get workflowDirectoryEnded => 'Ended';

  @override
  String get workflowDirectoryEndedEmpty => 'No workflows have ended yet';

  @override
  String get workflowDirectoryEmpty =>
      'No workflow has run in this conversation yet';

  @override
  String get workflowDirectoryUnavailable =>
      'Workflow runs can\'t be listed for this conversation';

  @override
  String get chatSelectionsAddToTask => 'Add to chat';

  @override
  String get chatSelectionsAskInSideChat => 'Add in side chat';

  @override
  String get chatSelectionsSideBlocked =>
      'Resolve the side conversation request before adding another selection.';

  @override
  String get chatSelectionsRemove => 'Remove conversation selection';

  @override
  String get chatSelectionsTypeUser => 'User message';

  @override
  String get chatSelectionsTypeAssistant => 'Assistant message';

  @override
  String get chatSelectionsTypeReasoning => 'Reasoning';

  @override
  String get chatSelectionsTypeTool => 'Tool result';

  @override
  String get chatSelectionsLimitSingle =>
      'A selection can contain at most 8,000 characters.';

  @override
  String get chatSelectionsLimitCount =>
      'You can attach at most 8 conversation selections.';

  @override
  String get chatSelectionsLimitTotal =>
      'Conversation selections can contain at most 16,000 characters in total.';

  @override
  String get sidePaneLauncherSelectionSideConversation =>
      'Continue a conversation in the side pane.';

  @override
  String get sidePaneLauncherReview => 'Review code changes and diffs.';

  @override
  String get sidePaneLauncherTerminal => 'Run commands and view output.';

  @override
  String get sidePaneLauncherBrowser => 'Browse websites and preview apps.';

  @override
  String get sidePaneLauncherDeveloperTools => 'Inspect and debug the app.';

  @override
  String get sidePaneLauncherViewAllPlugins => 'View all plugins';

  @override
  String get sidePaneLauncherEmpty => 'No recommended app plugins yet';

  @override
  String get sidePaneOpenFile => 'Open file';

  @override
  String get sidePaneOpenFileDescription =>
      'Open a file from the current workspace in the side panel.';

  @override
  String get sidePaneOpenFilePlaceholder =>
      'Search files in the current workspace...';

  @override
  String get sidePaneOpenFileLoading => 'Loading files...';

  @override
  String get sidePaneOpenFileEmpty => 'No files found.';

  @override
  String get sidePaneOpenFileCategory => 'Files';

  @override
  String get sidePaneOpenFileEmptyQuery => 'Type to search files';

  @override
  String get sidePaneReview => 'Review';

  @override
  String get pluginUiLoading => 'Loading plugin UI...';

  @override
  String get pluginUiLoadFailed => 'Plugin UI failed to load.';

  @override
  String get pluginUiRetry => 'Reload';

  @override
  String get pluginUiPin => 'Keep expanded';

  @override
  String get pluginUiUnpin => 'Stop keeping expanded';

  @override
  String get pluginUiOpenInSidePane => 'Open in side pane';

  @override
  String get pluginUiOpenedInSidePane => 'Opened in side pane';

  @override
  String get genUiCopyImage => 'Copy image';

  @override
  String get genUiTitle => 'Interactive view';

  @override
  String get genUiDesktopOnly =>
      'Open this interactive view in the desktop app';

  @override
  String get genUiOpenPreview => 'Open interactive preview';

  @override
  String get genUiFinalPreview => 'Final result preview';

  @override
  String get sidePaneWebViewTitle => 'Interactive preview';

  @override
  String get sidePaneWebViewReload => 'Reload preview';

  @override
  String get sidePaneWebViewEmpty =>
      'No interactive preview yet — ask the agent to create one (for example with the visualize skill).';

  @override
  String get sidePaneWebViewLauncherHint =>
      'Interactive views and HTML previews from the agent';

  @override
  String get sidePaneWebViewAddressPlaceholder => 'Type a URL — like Chrome';

  @override
  String get sidePaneWebViewOpenExternal => 'Open in system browser';

  @override
  String get sidePaneWebViewConsole => 'Console messages';

  @override
  String get sidePaneWebViewViewport => 'Viewport width';

  @override
  String get sidePaneWebViewViewportAuto => 'Auto';

  @override
  String sidePaneWebViewConsoleCount(num count) {
    return '$count console message(s) — click to toggle';
  }

  @override
  String get sidePaneWebViewConsoleExternalUnavailable =>
      'Console capture is only available for agent-generated previews. External websites cannot expose their console for security reasons — copy a reproducible page into the workspace to debug it with the agent.';

  @override
  String get sidePaneWebViewInspectCopy => 'Copy';

  @override
  String get sidePaneWebViewInspectDismiss => 'Dismiss';

  @override
  String get genUiOffline => 'Workspace is offline. Reconnect and retry';

  @override
  String get genUiFailed => 'Unable to load interactive view';

  @override
  String get genUiLoading => 'Loading…';

  @override
  String get genUiRetry => 'Retry';

  @override
  String get genUiTweak => 'Adjust design';

  @override
  String get genUiExpand => 'Expand';

  @override
  String get genUiCollapse => 'Collapse';

  @override
  String get genUiExpanded => 'Showing in expanded view';

  @override
  String get genUiConfirm => 'Interactive view wants to send a message';

  @override
  String get genUiCancel => 'Cancel';

  @override
  String get genUiSend => 'Send';

  @override
  String get genUiIncomplete =>
      'This response did not finish. The interactive view was not loaded.';

  @override
  String get genUiWaiting =>
      'Interactive view will appear when generation completes';

  @override
  String get genUiInvalid => 'Invalid interactive view reference';

  @override
  String get genUiInvalidDetail =>
      'Could not resolve this interactive view reference. Ask the agent to regenerate the file and end the reply with ::visualize /absolute/path/file.html (an absolute path is required).';

  @override
  String get genUiReset => 'Reset';

  @override
  String get genUiOriginal => 'Preview original';

  @override
  String get genUiSubmit => 'Submit design changes';

  @override
  String genUiFrom(String name) {
    return 'From interactive view $name';
  }

  @override
  String pluginUiFromPlugin(String name) {
    return 'From plugin $name';
  }

  @override
  String get pluginUiFollowUpTitle => 'A plugin wants to send a message as you';

  @override
  String pluginUiFollowUpDescription(String name) {
    return 'From plugin $name. You can edit it before sending.';
  }

  @override
  String get pluginUiFollowUpSend => 'Send';

  @override
  String get pluginUiFollowUpCancel => 'Cancel';

  @override
  String get pluginUiModelContextLabel => 'Plugin context';

  @override
  String get pluginUiModelContextRemove => 'Remove plugin context';

  @override
  String get sidePanePluginUi => 'Plugin';

  @override
  String get whiteboardTitle => 'Whiteboard';

  @override
  String get whiteboardDefaultName => 'Whiteboard';

  @override
  String get whiteboardNameLabel => 'Whiteboard name';

  @override
  String get whiteboardCanvasLabel => 'Whiteboard canvas';

  @override
  String get whiteboardToolPen => 'Pen';

  @override
  String get whiteboardToolEraser => 'Eraser';

  @override
  String get whiteboardColor => 'Color';

  @override
  String get whiteboardStrokeWidth => 'Stroke width';

  @override
  String get whiteboardAddToChat => 'Add to chat';

  @override
  String get whiteboardUndo => 'Undo';

  @override
  String get whiteboardRedo => 'Redo';

  @override
  String get whiteboardClear => 'Clear';

  @override
  String get whiteboardMissing => 'This whiteboard is no longer available.';

  @override
  String get whiteboardExportMissing =>
      'This whiteboard is no longer available.';

  @override
  String whiteboardExportFailed(String message) {
    return 'Failed to export whiteboard: $message';
  }

  @override
  String get treemappingTitle => 'Treemapping';

  @override
  String get modelTrajectoryTitle => 'Model trajectory';

  @override
  String modelTrajectoryUsageInput(num count) {
    return 'in $count';
  }

  @override
  String modelTrajectoryUsageOutput(num count) {
    return 'out $count';
  }

  @override
  String get chatToolbarModelLoadFailedRetry => 'Models failed to load. Retry';

  @override
  String get chatToolbarModelRemoteWaiting => 'Waiting for remote models';

  @override
  String get chatToolbarModelTargetMissing => 'No model target';

  @override
  String get settingsSubagentsModelLoadFailed =>
      'The model list failed to load.';

  @override
  String get rootModelSelectionLoadFailed =>
      'Model configuration failed to load.';

  @override
  String get modelTrajectoryEmpty =>
      'No model calls recorded (only Reev Agent writes model-io)';

  @override
  String get modelTrajectorySummaryTokens => 'Total token usage';

  @override
  String get modelTrajectoryFinishStop => 'Stopped';

  @override
  String get modelTrajectoryFinishToolCalls => 'Tool call';

  @override
  String get modelTrajectoryFinishLength => 'Length limit';

  @override
  String get modelTrajectoryFinishContentFilter => 'Content filtered';

  @override
  String get modelTrajectorySourceMain => 'Main session';

  @override
  String get modelTrajectorySourceSessionTitle => 'Title generation';

  @override
  String get modelTrajectorySourceCompact => 'Compaction';

  @override
  String get modelTrajectorySourcePromptEnhance => 'Prompt enhance';

  @override
  String get modelTrajectorySourceTargetCompletion => 'Goal check';

  @override
  String get modelTrajectorySourceSubagent => 'Subagent';

  @override
  String get modelTrajectorySourceSidecar => 'Sidecar';

  @override
  String get modelTrajectorySourceUnknown => 'Unknown source';

  @override
  String get modelTrajectoryInputSection => 'Input';

  @override
  String get modelTrajectoryOutputSection => 'Output';

  @override
  String get modelTrajectoryReasoning => 'Reasoning';

  @override
  String get modelTrajectorySearchPlaceholder => 'Search trajectory content…';

  @override
  String get modelTrajectoryToolCall => 'Tool call';

  @override
  String get modelTrajectoryToolId => 'ID';

  @override
  String get modelTrajectoryToolInput => 'Input';

  @override
  String get modelTrajectoryToolOutput => 'Output';

  @override
  String get modelTrajectoryToolResult => 'Tool result';

  @override
  String get modelTrajectoryRoleSystem => 'System';

  @override
  String get modelTrajectoryRoleUser => 'User';

  @override
  String get modelTrajectoryRoleAssistant => 'Assistant';

  @override
  String get modelTrajectoryRoleTool => 'Tool result';

  @override
  String get treemappingBadgeLive => 'Live';

  @override
  String get treemappingBadgeSnapshot => 'Snapshot';

  @override
  String get treemappingScopeCurrent => 'Current turn tool activity';

  @override
  String treemappingScopeTurn(String turn) {
    return 'Turn $turn tool activity';
  }

  @override
  String get treemappingSummaryFiles => 'Files';

  @override
  String get treemappingSummaryDiff => 'Diff';

  @override
  String get treemappingSummaryViews => 'Views';

  @override
  String get treemappingEmptyTitle => 'No file activity yet';

  @override
  String get treemappingEmptyDescription =>
      'Treemapping appears after this turn reads, searches, edits, creates, or deletes files.';

  @override
  String treemappingEmptyRunning(num count) {
    return '$count tool call(s) are running without a file path yet.';
  }

  @override
  String get treemappingChangeWritten => 'Written';

  @override
  String get treemappingChangeModified => 'Modified';

  @override
  String get treemappingChangeDeleted => 'Deleted';

  @override
  String get treemappingChangeViewed => 'Viewed only';

  @override
  String get diffPlaceholderBadge => 'UI placeholder';

  @override
  String get diffPlaceholderDescription =>
      'This phase focuses on the right-side Diff panel shell first. Real Git services and command execution will be connected later.';

  @override
  String get diffPlaceholderToast =>
      'The Diff panel is still using UI placeholder mode for now because the Git service is not fully wired up yet.';

  @override
  String get gitReadonly => 'Read-only';

  @override
  String get gitHeadDetached => 'Detached HEAD';

  @override
  String gitSummaryAheadBehind(String ahead, String behind) {
    return 'Ahead $ahead / Behind $behind';
  }

  @override
  String get gitSummaryScopeWorkspace => 'Current workspace subtree';

  @override
  String get gitSourceUnstaged => 'Unstaged';

  @override
  String get gitSourceStaged => 'Staged';

  @override
  String get gitSourceBranch => 'All branch changes';

  @override
  String get gitSourceLastTurn => 'Last turn';

  @override
  String get gitSourceWorkspaceScope =>
      'Only the current workspace scope is shown by default.';

  @override
  String gitSourceLastTurnTurn(String turn) {
    return 'Task file snapshot from turn $turn';
  }

  @override
  String get gitSectionStaged => 'Staged';

  @override
  String get gitSectionUnstaged => 'Unstaged';

  @override
  String get gitSectionUntracked => 'Untracked';

  @override
  String get gitSectionConflicted => 'Conflicted';

  @override
  String get gitSectionBranch => 'Branch comparison';

  @override
  String get gitSectionLastTurn => 'Last turn';

  @override
  String get gitKindModified => 'Modified';

  @override
  String get gitKindAdded => 'Added';

  @override
  String get gitKindDeleted => 'Deleted';

  @override
  String get gitKindRenamed => 'Renamed';

  @override
  String get gitKindConflicted => 'Conflicted';

  @override
  String get gitDiffTitle => 'Diff preview';

  @override
  String get gitDiffSelectFile => 'Select a file to preview the diff';

  @override
  String get gitDiffSelectFileDescription =>
      'Switch sources, expand directories, and pick a file on the left to preview its diff here.';

  @override
  String get gitDiffBinaryTitle => 'Binary diff preview is unavailable';

  @override
  String get gitDiffTruncatedTitle => 'Diff has been truncated';

  @override
  String get gitDiffUnavailableTitle => 'This diff is unavailable right now';

  @override
  String get gitDiffUnavailableDescription =>
      'The placeholder data currently keeps summary information only. Full results will appear after the real service is connected.';

  @override
  String get diffLoadingDescription =>
      'Loading the real diff data from the environment that owns this workspace.';

  @override
  String get diffErrorTitle => 'Failed to load diff data';

  @override
  String diffErrorDescription(String message) {
    return 'Please try again later. Current error: $message';
  }

  @override
  String get sidePaneTabOverview => 'Search tabs';

  @override
  String get sidePaneSearchTabs => 'Search tabs...';

  @override
  String get sidePaneOpenTabs => 'Open tabs';

  @override
  String get sidePaneRecentlyClosedTabs => 'Recently closed tabs';

  @override
  String get sidePaneNoTabsFound => 'No tabs found.';

  @override
  String sidePaneCloseTab(String title) {
    return 'Close $title';
  }

  @override
  String get sidePaneCloseCurrentTab => 'Close tab';

  @override
  String get sidePaneCloseOtherTabs => 'Close other tabs';

  @override
  String get sidePaneCloseAllTabs => 'Close all tabs';

  @override
  String sidePaneOpenedRelativeTime(String time) {
    return 'Opened $time';
  }

  @override
  String sidePaneClosedRelativeTime(String time) {
    return 'Closed $time';
  }

  @override
  String get sidePaneTimeJustNow => 'just now';

  @override
  String sidePaneTimeMinutesAgo(num count) {
    return '${count}m ago';
  }

  @override
  String sidePaneTimeHoursAgo(num count) {
    return '${count}h ago';
  }

  @override
  String sidePaneTimeDaysAgo(num count) {
    return '${count}d ago';
  }

  @override
  String get gitActionRefresh => 'Refresh';

  @override
  String get gitActionStage => 'Stage';

  @override
  String get gitActionUnstage => 'Unstage';

  @override
  String get gitActionDiscard => 'Discard';

  @override
  String get gitActionCommit => 'Commit';

  @override
  String get gitActionShowTree => 'Show file tree';

  @override
  String get gitActionHideTree => 'Hide file tree';

  @override
  String get gitChangeContextRevealInFileManager => 'Open in file manager';

  @override
  String get gitChangeContextRevealInFileTree => 'Reveal in file tree';

  @override
  String get gitClose => 'Close Git pane';

  @override
  String get gitTreeToggleFolder => 'Toggle folder';

  @override
  String get gitTreeSearchPlaceholder => 'Filter files...';

  @override
  String get gitTreeClearSearch => 'Clear file filter';

  @override
  String get gitTreeEmptyTitle => 'No directories are available here';

  @override
  String get gitTreeEmptyDescription =>
      'This source does not currently expose any directory structure for navigation.';

  @override
  String get gitTreeEmptySearchTitle => 'No files match this filter';

  @override
  String get gitTreeEmptySearchDescription =>
      'Adjust the search text, or clear the filter to see every file in the current tree.';

  @override
  String get gitTreeEmptyDirectoryTitle =>
      'No changed files are in this directory';

  @override
  String get gitTreeEmptyDirectoryDescription =>
      'Switch to another directory, or click the current directory again to return to the full list.';

  @override
  String gitSelectionCount(num count) {
    return '$count selected';
  }

  @override
  String gitSelectionToggle(String file) {
    return 'Toggle selection for $file';
  }

  @override
  String get gitEmptyTitle => 'No changes are available in this source';

  @override
  String get gitEmptyDescription =>
      'Switch to another source, or wait until this workspace has new Git changes to inspect.';

  @override
  String get gitLoadingDescription =>
      'Reading Git status and changed files for the current workspace.';

  @override
  String get gitErrorTitle => 'Could not load Git changes';

  @override
  String gitErrorDescription(String message) {
    return 'Git returned an error: $message';
  }

  @override
  String get gitEmptyGitUnavailableTitle =>
      'Git is not available on this device';

  @override
  String get gitEmptyGitUnavailableDescription =>
      'File review still works, but git operations are disabled.';

  @override
  String get gitEmptyNotRepositoryTitle =>
      'This workspace is not inside a Git repository';

  @override
  String get gitEmptyNotRepositoryDescription =>
      'Open a Git repository directory and this pane will show changes scoped to the current workspace.';

  @override
  String get gitEmptyLastTurnTitle =>
      'The current task has no last-turn file changes yet';

  @override
  String get gitEmptyLastTurnDescription =>
      'Once the agent writes files, this view will reuse the existing task snapshot as a read-only review surface.';

  @override
  String get gitCommitIdentityTitle => 'Commit identity';

  @override
  String get gitCommitIdentityMissing =>
      'Real user.name / user.email loading is not connected yet, so the commit button stays disabled for now.';

  @override
  String get gitCommitNoStagedChanges =>
      'There are no staged changes yet. Select files on the left and stage them first.';

  @override
  String get gitCommitEnterMessage => 'Enter a commit message.';

  @override
  String get gitCommitReady =>
      'The frontend validation is satisfied. The real commit will work once the service layer is connected.';

  @override
  String get gitCommitPlaceholder =>
      'Enter a commit message (UI placeholder only, no real git commit will run yet)';

  @override
  String get gitActionMenuTrigger => 'Commit or push';

  @override
  String get gitActionMenuTriggerAriaLabel => 'Commit or push';

  @override
  String get gitActionMenuPush => 'Push';

  @override
  String get gitActionMenuCommitDialogTitle => 'Commit changes';

  @override
  String get gitActionMenuCommitDialogDescription =>
      'Save the current uncommitted workspace changes as a commit.';

  @override
  String get gitActionMenuCommitDialogCurrentBranchLabel => 'Current branch';

  @override
  String get gitActionMenuCommitDialogChangesLabel => 'Changes';

  @override
  String get gitActionMenuCommitDialogMessageLabel => 'Commit message';

  @override
  String get gitActionMenuCommitDialogMessagePlaceholder =>
      'Commit message (leave empty to generate)';

  @override
  String get gitActionMenuCommitDialogMessageHelper =>
      'Generate fills the message before you commit.';

  @override
  String get gitActionMenuCommitDialogGenerate => 'Generate message';

  @override
  String get gitActionMenuCommitDialogRegenerate => 'Regenerate';

  @override
  String get gitActionMenuCommitDialogIncludeUnstaged =>
      'Include unstaged changes';

  @override
  String get gitActionMenuCommitDialogActionCommit => 'Commit';

  @override
  String get gitActionMenuCommitDialogActionCommitAndPush => 'Commit and push';

  @override
  String get gitActionMenuCommitDialogConfirm => 'Commit';

  @override
  String get gitActionMenuCommitDialogIdentityMissing =>
      'No Git commit identity is available yet. Configure user.name and user.email first.';

  @override
  String get gitActionMenuCommitDialogErrorNoChanges =>
      'There are no changes available to commit.';

  @override
  String get gitActionMenuCommitDialogErrorMessageRequired =>
      'Enter or generate a commit message before committing.';

  @override
  String get gitActionMenuCommitDialogErrorGenerateFailed =>
      'Commit message generation failed. Try again or enter one manually.';

  @override
  String gitActionMenuCommitDialogErrorRequestFailed(String error) {
    return 'Commit failed: $error';
  }

  @override
  String gitActionMenuCommitDialogErrorPushAfterCommitFailed(String error) {
    return 'Committed, but push failed: $error';
  }

  @override
  String get gitActionMenuCommitDialogToastSuccess =>
      'Committed the current changes';

  @override
  String get gitActionMenuCommitDialogToastCommitAndPushSuccess =>
      'Committed and pushed the current changes';

  @override
  String get gitActionMenuPushDialogTitle => 'Push changes';

  @override
  String get gitActionMenuPushDialogDescriptionTracked =>
      'Push the latest commits on the current branch to the remote branch.';

  @override
  String get gitActionMenuPushDialogDescriptionUntracked =>
      'The first push will publish the current branch remotely and set its upstream.';

  @override
  String get gitActionMenuPushDialogCurrentBranchLabel => 'Branch';

  @override
  String get gitActionMenuPushDialogUpstreamLabel => 'Remote branch';

  @override
  String get gitActionMenuPushDialogAheadBehindLabel => 'Sync status';

  @override
  String gitActionMenuPushDialogAheadBehindValue(String ahead, String behind) {
    return 'Ahead $ahead / Behind $behind';
  }

  @override
  String get gitActionMenuPushDialogUpstreamPending =>
      'The first push will automatically create the upstream branch for the current branch.';

  @override
  String get gitActionMenuPushDialogPushLabel => 'Next step';

  @override
  String get gitActionMenuPushDialogPushValue => 'Push';

  @override
  String get gitActionMenuPushDialogUpToDate =>
      'There are no commits to push on the current branch.';

  @override
  String get gitActionMenuPushDialogConfirm => 'Push';

  @override
  String get gitActionMenuPushDialogErrorSummary =>
      'Push failed. Review the error details below.';

  @override
  String get gitActionMenuPushDialogErrorDetailsLabel => 'Error details';

  @override
  String get gitActionMenuPushDialogErrorCopy => 'Copy error';

  @override
  String get gitActionMenuPushDialogErrorCopyCopied => 'Copied';

  @override
  String gitActionMenuPushDialogErrorCopyFailed(String error) {
    return 'Failed to copy error details: $error';
  }

  @override
  String gitActionMenuPushDialogErrorRequestFailed(String error) {
    return 'Push failed: $error';
  }

  @override
  String gitActionMenuPushDialogToastSuccess(String target) {
    return 'Pushed to $target';
  }

  @override
  String get gitBranchSwitcherLabel => 'Branch';

  @override
  String get gitBranchSwitcherTriggerAriaLabel => 'Switch Git branch';

  @override
  String get gitBranchSwitcherSearchPlaceholder => 'Search branches';

  @override
  String get gitBranchSwitcherSectionBranches => 'Branches';

  @override
  String get gitBranchSwitcherEmpty => 'No matching branches';

  @override
  String get gitBranchSwitcherCreateAction =>
      'Create and switch to new branch...';

  @override
  String get gitBranchSwitcherCreateDialogTitle =>
      'Create and switch to a new branch';

  @override
  String get gitBranchSwitcherCreateDialogDescription =>
      'Create a new local branch from the current HEAD and switch to it immediately after it succeeds.';

  @override
  String get gitBranchSwitcherCreateDialogNameLabel => 'Branch name';

  @override
  String get gitBranchSwitcherCreateDialogPlaceholder =>
      'For example, feature/git-branch-switcher';

  @override
  String get gitBranchSwitcherCreateDialogHelper =>
      'Support creating and switching from the current HEAD only.';

  @override
  String get gitBranchSwitcherCreateDialogConfirm => 'Create and switch';

  @override
  String get gitBranchSwitcherBlockedDialogTitle =>
      'Commit changes to switch branches';

  @override
  String get gitBranchSwitcherBlockedDialogDescriptionTracked =>
      'Your changes to the following files would be overwritten by checkout:';

  @override
  String get gitBranchSwitcherBlockedDialogDescriptionUntracked =>
      'The following untracked files would be overwritten by checkout:';

  @override
  String get gitBranchSwitcherBlockedDialogFilesLabel => 'Affected files';

  @override
  String get gitBranchSwitcherBlockedDialogHelper =>
      'Commit the current changes first, then continue switching branches.';

  @override
  String get gitBranchSwitcherBlockedDialogSubmitAction =>
      'Commit and switch branch...';

  @override
  String get gitBranchSwitcherCommitDialogTitle => 'Commit changes';

  @override
  String gitBranchSwitcherCommitDialogDescription(String branchName) {
    return 'After the commit finishes, switching to $branchName will continue automatically.';
  }

  @override
  String get gitBranchSwitcherCommitDialogCurrentBranchLabel =>
      'Current branch';

  @override
  String get gitBranchSwitcherCommitDialogTargetBranchLabel => 'Target branch';

  @override
  String get gitBranchSwitcherCommitDialogChangesLabel => 'Changes';

  @override
  String get gitBranchSwitcherCommitDialogMessageLabel => 'Commit message';

  @override
  String get gitBranchSwitcherCommitDialogMessagePlaceholder =>
      'Leave empty to generate a commit message automatically';

  @override
  String get gitBranchSwitcherCommitDialogMessageHelper =>
      'This will commit all uncommitted changes inside the current workspace by default.';

  @override
  String get gitBranchSwitcherCommitDialogConfirm => 'Commit and switch branch';

  @override
  String get gitBranchSwitcherCommitDialogIdentityMissing =>
      'No Git commit identity is available yet. Configure user.name and user.email first.';

  @override
  String gitBranchSwitcherCommitDialogErrorRequestFailed(String error) {
    return 'Commit failed: $error';
  }

  @override
  String gitBranchSwitcherToastSwitchSuccess(String branchName) {
    return 'Switched to branch $branchName';
  }

  @override
  String gitBranchSwitcherToastCreateSuccess(String branchName) {
    return 'Created and switched to branch $branchName';
  }

  @override
  String get gitBranchSwitcherErrorInvalidBranchName =>
      'The branch name is invalid. Enter a different name.';

  @override
  String get gitBranchSwitcherErrorBranchAlreadyExists =>
      'That branch already exists. Choose another name.';

  @override
  String get gitBranchSwitcherErrorTargetBranchNotFound =>
      'The target branch does not exist locally yet.';

  @override
  String gitBranchSwitcherErrorTrackedOverwrite(
      String extraPaths, String paths) {
    return 'Switch blocked because tracked files would be overwritten: $paths$extraPaths.';
  }

  @override
  String gitBranchSwitcherErrorUntrackedOverwrite(
      String extraPaths, String paths) {
    return 'Switch blocked because untracked files would be overwritten: $paths$extraPaths.';
  }

  @override
  String get gitBranchSwitcherErrorConflictsPresent =>
      'The repository still has unresolved conflicts. Resolve them before switching branches.';

  @override
  String get gitBranchSwitcherErrorOperationInProgress =>
      'Another Git operation is still in progress. Finish it before switching branches.';

  @override
  String get gitBranchSwitcherErrorBranchInOtherWorktree =>
      'That branch is already checked out in another worktree.';

  @override
  String get gitBranchSwitcherErrorUnknown =>
      'Switching branches failed. Please try again.';

  @override
  String gitBranchSwitcherErrorRequestFailed(String error) {
    return 'Branch operation failed: $error';
  }

  @override
  String get gitGraphTitle => 'Git Graph';

  @override
  String gitGraphSubtitle(String commits, String lanes) {
    return '$commits across $lanes';
  }

  @override
  String gitGraphSubtitleHasMore(String commits, String lanes) {
    return '$commits across $lanes';
  }

  @override
  String get gitGraphGraphAriaLabel => 'Git commit graph';

  @override
  String get gitGraphSelectedCommit => 'Selected commit';

  @override
  String get gitGraphInspectAction => 'Inspect commit';

  @override
  String get gitGraphMenuAction => 'Git Graph';

  @override
  String get gitGraphDialogDescription =>
      'View the current repository commit graph.';

  @override
  String get gitGraphColumnGraph => 'Graph';

  @override
  String get gitGraphColumnDescription => 'Description';

  @override
  String get gitGraphColumnDate => 'Date';

  @override
  String get gitGraphColumnAuthor => 'Author';

  @override
  String get gitGraphColumnCommit => 'Commit';

  @override
  String get gitGraphDetailSubject => 'Subject';

  @override
  String get gitGraphDetailCommit => 'Commit';

  @override
  String get gitGraphDetailAuthor => 'Author';

  @override
  String get gitGraphDetailDate => 'Date';

  @override
  String get gitGraphDetailParents => 'Parents';

  @override
  String get gitGraphEmptyTitle => 'No commits';

  @override
  String get gitGraphEmptyDescription =>
      'This repository does not have commit history yet.';

  @override
  String gitGraphErrorRequestFailed(String error) {
    return 'Git Graph failed to load: $error';
  }

  @override
  String get gitGraphRefresh => 'Refresh Git Graph';

  @override
  String gitGraphRefreshFailed(String error) {
    return 'Git Graph refresh failed: $error';
  }

  @override
  String get gitGraphLoadMore => 'Load more commits';

  @override
  String get gitGraphLoadMoreLoading => 'Loading more...';

  @override
  String get fileManagerResizeNavigation => 'Resize file navigation';

  @override
  String get fileManagerTitle => 'Files';

  @override
  String get fileManagerShowNavigation => 'Show file navigation';

  @override
  String get fileManagerHideNavigation => 'Hide file navigation';

  @override
  String get fileManagerEmpty => 'Select a file from the navigation';

  @override
  String get codeViewerTitle => 'Code viewer';

  @override
  String get codeViewerClose => 'Close code viewer';

  @override
  String get codeViewerLoadingFile => 'Loading file...';

  @override
  String get codeViewerLoadingImage => 'Loading image preview...';

  @override
  String get codeViewerFileMissing =>
      'The file does not exist, or this environment cannot access that path.';

  @override
  String get codeViewerBinary =>
      'This file looks like binary data and cannot be previewed as code yet.';

  @override
  String get codeViewerEdit => 'Edit file';

  @override
  String get codeViewerSave => 'Save';

  @override
  String get codeViewerSaveConfirmTitle => 'Save changes?';

  @override
  String codeViewerSaveConfirmDescription(String path) {
    return 'Your edits will be written to $path';
  }

  @override
  String get codeViewerSaveConfirmCancel => 'Keep editing';

  @override
  String get codeViewerDiscard => 'Discard';

  @override
  String get codeViewerEditConflict =>
      'This file changed elsewhere. Reload it before saving.';

  @override
  String codeViewerTooLargeToEdit(String size) {
    return 'This file is too large to edit here. Only the first $size is loaded.';
  }

  @override
  String get codeViewerUnsavedChanges => 'Discard unsaved changes?';

  @override
  String get codeViewerDiscardUnsavedTitle => 'Discard unsaved changes?';

  @override
  String get codeViewerDiscardUnsavedDescription =>
      'Your unsaved changes to this file will be lost.';

  @override
  String get codeViewerSaving => 'Saving…';

  @override
  String get codeViewerSaved => 'Saved';

  @override
  String get codeViewerImageUnavailable =>
      'This image preview is currently unavailable.';

  @override
  String get codeViewerLoadingMedia => 'Loading media preview...';

  @override
  String get codeViewerMediaUnavailable =>
      'This media preview is currently unavailable.';

  @override
  String get codeViewerMediaUnsupported =>
      'This environment cannot play this media format.';

  @override
  String get codeViewerMediaLoadFailed =>
      'Media failed to load. Try again later or open it in an external application.';

  @override
  String get codeViewerLoadingPdf => 'Loading PDF preview...';

  @override
  String get codeViewerPdfUnavailable =>
      'This PDF preview is currently unavailable.';

  @override
  String get codeViewerPdfLoading => 'Loading PDF...';

  @override
  String get codeViewerPdfLoadError => 'Failed to load PDF';

  @override
  String get codeViewerPdfNoData => 'No PDF data';

  @override
  String get codeViewerPdfPreviousPage => 'Previous page';

  @override
  String get codeViewerPdfNextPage => 'Next page';

  @override
  String get codeViewerPdfPageInput => 'Page number';

  @override
  String get codeViewerPdfZoomIn => 'Zoom in';

  @override
  String get codeViewerPdfZoomOut => 'Zoom out';

  @override
  String get codeViewerOfficeUnavailable =>
      'This Office file cannot be previewed.';

  @override
  String get codeViewerOfficeTooLarge =>
      'This Office file is too large to preview (maximum 25 MB).';

  @override
  String get codeViewerExcelSheetTabs => 'Workbook sheets';

  @override
  String get codeViewerLoadingPptx => 'Loading presentation preview...';

  @override
  String get codeViewerPptxUnavailable =>
      'This presentation preview is currently unavailable.';

  @override
  String get codeViewerPptxLoading => 'Loading presentation...';

  @override
  String get codeViewerPptxLoadError => 'Failed to load presentation';

  @override
  String get codeViewerPptxNoSlides => 'This presentation has no slides';

  @override
  String get codeViewerPptxFileTooLarge =>
      'This presentation exceeds the 64 MB preview limit.';

  @override
  String get codeViewerPptxLegacyFileTooLarge =>
      'This remote environment can preview presentations up to 8 MB.';

  @override
  String get codeViewerPptxIncomplete =>
      'This presentation changed or was truncated while it was being read, so it cannot be previewed. Try again.';

  @override
  String get codeViewerPptxPreviousPage => 'Previous slide';

  @override
  String get codeViewerPptxNextPage => 'Next slide';

  @override
  String get codeViewerPptxPageInput => 'Slide number';

  @override
  String get codeViewerPptxZoomIn => 'Zoom in';

  @override
  String get codeViewerPptxSelectElement => 'Select element';

  @override
  String get codeViewerPptxExitElementSelection => 'Exit selection';

  @override
  String get codeViewerPptxAiEdit => 'AI Edit';

  @override
  String get codeViewerPptxCommentPlaceholder =>
      'Add a comment for this element';

  @override
  String get codeViewerPptxCancelAiEdit => 'Cancel';

  @override
  String get codeViewerPptxAddToConversation => 'Add to conversation';

  @override
  String get codeViewerPptxZoomOut => 'Zoom out';

  @override
  String get codeViewerPptxThumbnails => 'Slide thumbnails';

  @override
  String codeViewerPptxThumbnail(String pageNumber) {
    return 'Slide $pageNumber';
  }

  @override
  String get codeViewerPptxExportPdf => 'Export as PDF';

  @override
  String get codeViewerPptxExportingPdf => 'Exporting PDF...';

  @override
  String codeViewerPptxExportPdfSuccess(String path) {
    return 'PDF saved to $path';
  }

  @override
  String get codeViewerPptxExportPdfFailed => 'Failed to export PDF';

  @override
  String get codeViewerEmpty => 'File is empty';

  @override
  String get codeViewerFileTooLarge =>
      'This file exceeds the 256 KB preview limit. Open it in another editor to view the full contents.';

  @override
  String get codeViewerFileTooLargeHint =>
      'To edit it, ask the agent in chat (for example: “show the last 100 lines of this file”), or open it from the Files tab with an external tool.';

  @override
  String get codeViewerViewCode => 'View code';

  @override
  String get codeViewerViewDiff => 'View diff';

  @override
  String get codeViewerOpenSourcePreview => 'Source preview';

  @override
  String get codeViewerMarkdownMode => 'Markdown';

  @override
  String get codeViewerMarkdownPreview => 'Preview';

  @override
  String get codeViewerMarkdownSource => 'Source';

  @override
  String get codeViewerSvgMode => 'SVG';

  @override
  String get codeViewerSvgPreview => 'Preview';

  @override
  String get codeViewerSvgSource => 'Code';

  @override
  String get codeViewerWrapLines => 'Wrap lines';

  @override
  String get codeBlockMermaidAriaLabel => 'Mermaid diagram';

  @override
  String get codeBlockWrapLines => 'Wrap lines';

  @override
  String get codeBlockCopyCode => 'Copy code';

  @override
  String get codeBlockMermaidEmpty => 'Mermaid source is empty.';

  @override
  String get codeBlockMermaidError => 'Mermaid diagram render failed';

  @override
  String get codeBlockMermaidOpenPreview => 'Open preview';

  @override
  String get codeBlockMermaidPreviewDescription =>
      'Zoomable and pannable Mermaid diagram preview.';

  @override
  String get codeBlockMermaidZoomIn => 'Zoom in';

  @override
  String get codeBlockMermaidZoomOut => 'Zoom out';

  @override
  String get codeBlockMermaidZoomLevel => 'Zoom level';

  @override
  String codeBlockMermaidZoomToPercent(num percent) {
    return 'Zoom to $percent%';
  }

  @override
  String get codeBlockMermaidZoomToFit => 'Zoom to fit';

  @override
  String get codeBlockMermaidFit => 'Fit to window';

  @override
  String get codeBlockMermaidResetZoom => 'Reset zoom';

  @override
  String get codeBlockMermaidReset => 'Reset zoom';

  @override
  String get codeBlockMermaidClose => 'Close preview';

  @override
  String get codeBlockMermaidLoading => 'Rendering diagram...';

  @override
  String get codeBlockMermaidSource => 'Source';

  @override
  String get markdownTableCopyMarkdown => 'Copy Markdown';

  @override
  String get markdownTableDownloadCsv => 'Download CSV';

  @override
  String get markdownTableOpenPreview => 'Preview table';

  @override
  String get markdownTableExpandScrollMode => 'Expand table scroll area';

  @override
  String get markdownTableCollapseScrollMode => 'Collapse table scroll area';

  @override
  String get markdownTablePreviewTitle => 'Table preview';

  @override
  String get markdownTablePreviewDescription =>
      'Review the table in a larger scrollable view.';

  @override
  String get markdownTableCopySucceeded => 'Markdown table copied';

  @override
  String markdownTableCopyFailed(String error) {
    return 'Failed to copy table: $error';
  }

  @override
  String get markdownTableDownloadFailed => 'Failed to download table';

  @override
  String get codeViewerCommentAdd => 'Add comment';

  @override
  String get codeViewerCommentAddTooltip => 'Click or drag to comment';

  @override
  String get codeViewerCommentPlaceholder =>
      'Optional comment for this code...';

  @override
  String get codeViewerCommentSubmit => 'Add to chat';

  @override
  String get codeViewerCommentDelete => 'Delete comment';

  @override
  String codeViewerCommentLine(String line) {
    return 'Comment on line $line';
  }

  @override
  String codeViewerCommentRange(String endLine, String startLine) {
    return 'Comment on lines $startLine to $endLine';
  }

  @override
  String get codeViewerCommentContextLabel => 'Code context';

  @override
  String get codeViewerCommentCommentLabel => 'Comment';

  @override
  String get codeViewerReviewTargetLineMissing =>
      'The target line does not exist. The comment is shown at the top of the file.';

  @override
  String get chatCodeCommentsRemove => 'Remove code comments';

  @override
  String get chatCodeCommentCardsCollapseAll => 'Collapse comments';

  @override
  String chatCodeCommentCardsOpenReview(String title) {
    return 'Open code review for $title';
  }

  @override
  String get chatPptxElementsRemove => 'Remove slide element';

  @override
  String get chatPptxElementsPreviewFileMissing =>
      'The referenced presentation no longer exists.';

  @override
  String chatPptxElementsPreviewPageMissing(String pageNumber) {
    return 'Slide $pageNumber no longer exists. The presentation was opened instead.';
  }

  @override
  String chatPptxElementsPreviewSourceChanged(String pageNumber) {
    return 'The presentation has changed. Slide $pageNumber was opened, but its content may differ.';
  }

  @override
  String get chatPptxElementsPreviewScopeUnavailable =>
      'This presentation reference is not available in the current workspace.';

  @override
  String get chatWebElementsRemove => 'Remove web element context';

  @override
  String get appHeaderOpenInFinder => 'Open in Finder';

  @override
  String get appHeaderOpenInFileExplorer => 'Open in File Explorer';

  @override
  String get appHeaderOpenInFileManager => 'Open in File Manager';

  @override
  String get appHeaderOpenInFileManagerFailed =>
      'Could not open in the system file manager';

  @override
  String appHeaderOpenInEditor(String editor) {
    return 'Open in $editor';
  }

  @override
  String get appHeaderSelectOpenApp => 'Choose app';

  @override
  String get appHeaderCopyPath => 'Copy path';

  @override
  String get fileActionsCopyAbsolutePath => 'Copy absolute path';

  @override
  String get fileActionsCopyRelativePath => 'Copy relative path';

  @override
  String get appHeaderCopyTaskPath => 'Copy task path';

  @override
  String get appHeaderCopyClaudeJsonlPath => 'Copy JSONL path';

  @override
  String get appHeaderCopySessionId => 'Copy session ID';

  @override
  String get appHeaderReloadSession => 'Reload session';

  @override
  String get appHeaderReloadSessionSuccess => 'Session reloaded';

  @override
  String get appHeaderReloadSessionFailed => 'Could not reload session';

  @override
  String get appHeaderWorkspaceSessionActionLoading =>
      'Applying session changes...';

  @override
  String get appHeaderCopyLogPath => 'Copy log path';

  @override
  String get appHeaderGoToProviderConfig => 'Go to config';

  @override
  String get appHeaderGoToProviderConfigPrefix => 'Go to';

  @override
  String get appHeaderGoToProviderConfigSuffix => 'config';

  @override
  String get appHeaderOpenProviderConfigWithEditorPrefix => 'Use';

  @override
  String get appHeaderOpenProviderConfigWithEditorMiddle => 'to open';

  @override
  String get appHeaderOpenProviderConfigWithEditorSuffix => 'config file';

  @override
  String appHeaderOpenProviderConfigInEditorFailed(String editor) {
    return 'Could not open provider config in $editor';
  }

  @override
  String get workspaceHeaderHelpMenu => 'Help';

  @override
  String get workspaceHeaderHelpIssueReport => 'Report an issue';

  @override
  String get workspaceHeaderHelpReportVulnerability => 'Report a vulnerability';

  @override
  String get workspaceHeaderHelpProductRequest => 'Request a feature';

  @override
  String get workspaceHeaderHelpProductRequestDraft =>
      'I would like to suggest: ';

  @override
  String get workspaceHeaderHelpCommunity => 'User community';

  @override
  String get workspaceHeaderHelpDocs => 'Product docs';

  @override
  String get titleBarMenuFile => 'File';

  @override
  String get titleBarMenuView => 'View';

  @override
  String get titleBarMenuHelp => 'Help';

  @override
  String get titleBarMenuFileNewTask => 'New task';

  @override
  String get titleBarMenuFileOpenWorkspace => 'Open workspace';

  @override
  String get titleBarMenuFileCloseWindow => 'Close window';

  @override
  String get titleBarWindowMenu => 'Window menu';

  @override
  String get titleBarWindowMinimize => 'Minimize window';

  @override
  String get titleBarWindowToggleMaximize => 'Maximize or restore window';

  @override
  String get titleBarMenuViewToggleFullScreen => 'Toggle full screen';

  @override
  String get titleBarMenuViewActualSize => 'Actual size';

  @override
  String get titleBarMenuViewZoomIn => 'Zoom in';

  @override
  String get titleBarMenuViewZoomOut => 'Zoom out';

  @override
  String get titleBarMenuHelpAbout => 'About Reev';

  @override
  String get titleBarMenuHelpCheckForUpdates => 'Check for updates';

  @override
  String get titleBarMenuHelpFeedback => 'Feedback';

  @override
  String get sidebarMenuCommunity => 'Community';

  @override
  String get titleBarMenuHelpExportLogs => 'Export logs';

  @override
  String get titleBarMenuHelpToggleDevTools => 'Toggle developer tools';

  @override
  String get titleBarMenuHelpResourceManager => 'Resource manager';

  @override
  String get titleBarMenuHelpToggleReevStdioTap =>
      'Capture agent stdio traffic';

  @override
  String get titleBarMenuHelpClearAllData => 'Clear all data';

  @override
  String get directoryBrowserErrorUnavailable =>
      'Cannot open this folder. Check that it exists and you have access, or choose another folder.';

  @override
  String remoteDirectoryWillOpen(String path) {
    return 'Will open $path';
  }

  @override
  String get directoryBrowserTitle => 'Choose directory';

  @override
  String get directoryBrowserPathPlaceholder => 'Enter path';

  @override
  String get directoryBrowserGo => 'Jump';

  @override
  String get directoryBrowserShowHidden => 'Show hidden directories';

  @override
  String get directoryBrowserHideHidden => 'Hide hidden directories';

  @override
  String get directoryBrowserNoSubdirs => 'No subdirectories';

  @override
  String get directoryBrowserSelectDir => 'Open workspace here';

  @override
  String get directoryBrowserOpening => 'Opening…';

  @override
  String get directoryBrowserErrorSystem => 'Failed to get system info';

  @override
  String directoryBrowserErrorReadDir(String error) {
    return 'Failed to read directory: $error';
  }

  @override
  String get updateReadyShortTitle => 'Update';

  @override
  String updateReadyTitle(String version) {
    return 'Update v$version';
  }

  @override
  String updateReadyReleaseNotesTitle(String version) {
    return 'v$version Release Notes';
  }

  @override
  String updateReadyTooltip(String version) {
    return 'v$version ready, click to restart and update';
  }

  @override
  String updateAvailableTooltip(String version) {
    return 'New version v$version is available. Click to review.';
  }

  @override
  String updateReadyConfirmTitle(String version) {
    return 'Update to v$version?';
  }

  @override
  String get updateReadyConfirmDescription =>
      'The app will quit and restart to update. In-progress tasks will be interrupted.';

  @override
  String get updateReadyConfirmOk => 'Restart & update now';

  @override
  String get updateReadyConfirmCancel => 'Later';

  @override
  String updateDialogAvailableTitle(String version) {
    return 'New version v$version';
  }

  @override
  String updateDialogDownloadingTitle(String version) {
    return 'Downloading v$version';
  }

  @override
  String updateDialogReadyTitle(String version) {
    return 'v$version is ready';
  }

  @override
  String updateDialogReleaseDate(String date) {
    return '$date';
  }

  @override
  String get updateDialogReleaseNotesExpand => 'Show';

  @override
  String get updateDialogReleaseNotesCollapse => 'Hide';

  @override
  String get updateDialogDownloadAndUpdate => 'Download update';

  @override
  String get updateDialogCancelDownload => 'Cancel download';

  @override
  String get updateDialogAutoDownloadAndInstall =>
      'Automatically download and install updates next time';

  @override
  String get updateDialogDownloadingAction => 'Downloading';

  @override
  String get updateDialogDownloadProgress => 'Download progress';

  @override
  String get updateDialogRestartToUpdate => 'Restart to update';

  @override
  String get updateDialogSkipVersion => 'Skip this version';

  @override
  String get updateDialogLater => 'Later';

  @override
  String updateToastUpToDate(String version) {
    return 'You\'re on the latest version (v$version)';
  }

  @override
  String updateToastAvailable(String version) {
    return 'New version v$version is available';
  }

  @override
  String updateToastDownloading(String version) {
    return 'Downloading new version v$version';
  }

  @override
  String updateToastAlreadyDownloading(String progress) {
    return 'Downloading new version ($progress%)';
  }

  @override
  String updateToastReady(String version) {
    return 'v$version downloaded, restart to install';
  }

  @override
  String get updateToastDevSkipped => 'Updates are disabled in dev builds';

  @override
  String updateToastError(String error) {
    return 'Update check failed: $error';
  }

  @override
  String get forceUpdateTitle => 'Update Reev to continue';

  @override
  String forceUpdateDescription(String currentVersion, String minimalVersion) {
    return 'Your current version v$currentVersion is below the minimum supported version v$minimalVersion. Update first before continuing with this client.';
  }

  @override
  String get forceUpdateCurrentVersion => 'Current version';

  @override
  String get forceUpdateMinimalVersion => 'Minimum version';

  @override
  String get forceUpdateActionCheck => 'Check and download update';

  @override
  String get forceUpdateActionRestart => 'Restart to install update';

  @override
  String get forceUpdateActionReload => 'Reload page';

  @override
  String get desktopMenuHelpCheckingForUpdates => 'Checking for updates...';

  @override
  String desktopMenuHelpUpdateAvailableVersion(String version) {
    return 'Update available $version';
  }

  @override
  String desktopMenuHelpDownloadingUpdateVersion(String version) {
    return 'Downloading update $version...';
  }

  @override
  String desktopMenuHelpDownloadingUpdateProgress(String progress) {
    return 'Downloading update... $progress';
  }

  @override
  String get desktopMenuHelpRestartUpdateAction => 'Restart to update';

  @override
  String desktopMenuHelpRestartToUpdate(String version) {
    return 'Restart to update ($version)';
  }

  @override
  String get postUpdateReleaseNotesTitle => 'Release notes';

  @override
  String get postUpdateReleaseNotesAcknowledge => 'I know';

  @override
  String get projectSelectorHeroTitle => 'Open fast. Stay focused.';

  @override
  String get projectSelectorHeroDescription =>
      'Pick a workspace, jump back in, and keep the surface clean.';

  @override
  String get appErrorTitle => 'The app ran into a problem';

  @override
  String get appErrorDescription =>
      'The page error was caught, so the app does not need to fall back to a blank screen. Try again first, and refresh the app if the issue keeps happening.';

  @override
  String get appErrorRetry => 'Try again';

  @override
  String get appErrorReload => 'Reload app';

  @override
  String get appErrorHint =>
      'Diagnostic details have been recorded to help investigation.';

  @override
  String get appErrorDetails => 'View component stack';

  @override
  String get appErrorUnknown => 'Unknown error';

  @override
  String get appErrorSectionTitle => 'This section ran into a problem';

  @override
  String get appErrorSectionDescription =>
      'The error is isolated to this section, so the rest of the app can keep running. Try this section again first, and refresh the app if the issue keeps happening.';

  @override
  String get appErrorSectionRetry => 'Try this section again';

  @override
  String get appErrorSectionHint =>
      'Diagnostic details have been recorded to help investigation.';

  @override
  String get workspaceOpenWorkspace => 'Open workspace';

  @override
  String get workspaceOpenFolder => 'Open folder';

  @override
  String get workspaceOpenPluginsSettings => 'Plugin Marketplace';

  @override
  String get workspaceBackToWorkspace => 'Back to workspace';

  @override
  String get workspaceWslUncPromptTitle =>
      'Open this through WSL remote connection?';

  @override
  String workspaceWslUncPromptDescription(String path) {
    return 'You selected a WSL path:\n$path\n\nWe recommend opening it through WSL connection, though you can still continue with the path.';
  }

  @override
  String get workspaceWslUncPromptOpenWsl => 'Open WSL connection';

  @override
  String get workspaceWslUncPromptContinuePath => 'Continue with path';

  @override
  String taskListCodexConnectivityUnavailable(String host) {
    return 'Warmup could not reach $host. Starting a conversation may fail until the network is available.';
  }

  @override
  String get workspaceSidebarWorkspaces => 'Tasks';

  @override
  String get workspaceSidebarArchivedTasks => 'Archived';

  @override
  String get workspaceSidebarTaskViewOptions => 'Filter and sort';

  @override
  String get workspaceSidebarOrganize => 'View';

  @override
  String get workspaceSidebarOrganizeGrouped => 'Group';

  @override
  String get workspaceSidebarOrganizeByProject => 'Project';

  @override
  String get workspaceSidebarConversationsSection => 'Tasks';

  @override
  String get workspaceSidebarProjectsSection => 'Projects';

  @override
  String get workspaceSidebarNewConversation => 'New task';

  @override
  String workspaceSidebarReorderSection(String section) {
    return 'Move $section section';
  }

  @override
  String get workspaceSidebarSortBy => 'Sort by';

  @override
  String get workspaceSidebarSortByCreated => 'Created';

  @override
  String get workspaceSidebarSortByManual => 'Custom';

  @override
  String get workspaceSidebarSortByUpdated => 'Updated';

  @override
  String get workspaceSidebarReconnect => 'Reconnect';

  @override
  String get workspaceSidebarSourceTaskUnavailable =>
      'This device is not ready. Reconnect it first.';

  @override
  String get workspaceSidebarConnectIdentifyTitle => 'Connect this device';

  @override
  String get workspaceSidebarConnectionOffline => 'Offline';

  @override
  String get workspaceSidebarOpenRemoteProject => 'Open remote project';

  @override
  String get workspaceSidebarRemoteProject => 'Remote project';

  @override
  String workspaceSidebarConnectionDetails(String device) {
    return 'View connection details for $device';
  }

  @override
  String get workspaceSidebarOpenProjectHint =>
      'Click the project name to open it';

  @override
  String get workspaceSidebarReconnectProjectHint =>
      'Click the project name to reconnect and open this directory';

  @override
  String get workspaceSidebarProjectPath => 'Directory';

  @override
  String get workspaceSidebarProjectDevice => 'Device';

  @override
  String get workspaceSidebarProjectLine => 'Connection';

  @override
  String get settingsSourcePending => 'Not connected';

  @override
  String get settingsSourcePendingDescription =>
      'Device details update automatically after connecting';

  @override
  String get workspaceSidebarConnecting => 'Connecting';

  @override
  String get workspaceSidebarRecoveringAutomatic =>
      'Recovering connection automatically';

  @override
  String get connectionHealthDegraded =>
      'Connection unstable — reconnecting automatically';

  @override
  String workspaceSidebarRecoveringAutomaticShort(String attempt, num limit) {
    return 'Recovering $attempt/$limit';
  }

  @override
  String get workspaceSidebarManageDevice => 'Manage in settings';

  @override
  String get workspaceSidebarNewRemoteConnection => 'New remote connection…';

  @override
  String workspaceSidebarRecoveringAutomaticAttempt(String attempt, num limit) {
    return 'Recovering connection automatically ($attempt/$limit)';
  }

  @override
  String get workspaceSidebarReconnectingManual => 'Reconnecting manually';

  @override
  String get workspaceSidebarNotConnected => 'Not connected';

  @override
  String get remoteErrorSourceServerInstallRequired =>
      'The remote device is not installed. Confirm installation to continue.';

  @override
  String get remoteErrorSourceServerIdentityChangePending =>
      'The connection target identity has changed. Confirm whether to use it as a new device.';

  @override
  String get remoteErrorCredentialsRequired =>
      'No usable SSH password or private-key credential is available. Return to settings to add one.';

  @override
  String get remoteErrorSourceServerUpgradeRequired =>
      'remote device is incompatible with this Reev Desktop version and must be upgraded.';

  @override
  String get remoteErrorSourceServerRunningTasks =>
      'remote device still has running tasks. Wait for them to finish or confirm a forced update.';

  @override
  String get remoteErrorWorkspaceTaskIdentityConflict =>
      'This remote directory contains task identity conflicts that cannot be merged automatically.';

  @override
  String get remoteErrorWorkspaceConfigConflict =>
      'This remote directory contains configuration conflicts that cannot be merged automatically.';

  @override
  String get remoteErrorBindCanceled =>
      'The remote workspace attachment was canceled.';

  @override
  String get remoteErrorBindSessionMissing =>
      'The remote workspace session is no longer available. Reconnect and try again.';

  @override
  String get remoteErrorWorkspaceDirectoryUnavailable =>
      'The remote project directory is missing, is not a folder, or cannot be accessed. Check the directory and permissions, then try again.';

  @override
  String remoteErrorRecoveryBudgetExhausted(String attempt, num limit) {
    return 'Automatic recovery stopped after $attempt/$limit attempts. Reconnect manually to try again.';
  }

  @override
  String get remoteErrorWorkspaceMigrationPlanDiverged =>
      'A new workspace identity appeared while migration was paused. Review the migration report before retrying.';

  @override
  String get remoteErrorWorkspaceSessionGenerationChanged =>
      'The session database changed while migration was paused. Restore the recorded generation before retrying.';

  @override
  String get remoteErrorHostUnreachable => 'Unable to connect to host';

  @override
  String get remoteErrorConnectionTimeout => 'Connection timed out';

  @override
  String get remoteErrorHostNotFound => 'Host not found';

  @override
  String get remoteErrorHostKeyChanged => 'Host identity has changed';

  @override
  String get remoteErrorDownloadFailed => 'Download failed';

  @override
  String get remoteErrorUploadFailed => 'Upload failed';

  @override
  String get remoteErrorPreflightFailed => 'Remote environment check failed';

  @override
  String get remoteErrorInstallFailed => 'Remote installation failed';

  @override
  String get remoteErrorSpaceInsufficient =>
      'Not enough space on remote device';

  @override
  String get remoteErrorPermissionDenied => 'Remote write permission denied';

  @override
  String get remoteErrorConnectionCanceled => 'Connection canceled';

  @override
  String get remoteErrorUnknown => 'Connection failed';

  @override
  String get settingsSourceRecentLog => 'View recent logs';

  @override
  String get remoteErrorRetryableHint => 'You can try again later.';

  @override
  String get remoteErrorConnectionClosed => 'The remote connection was closed';

  @override
  String get workspaceSidebarUnavailableLocalDirectory =>
      'The workspace directory does not exist or cannot be accessed. You can only view history for now. Restore the directory and restart Reev to continue.';

  @override
  String get workspaceSidebarToggleSidebar => 'Toggle sidebar';

  @override
  String get workspaceSidebarResizeSidebar => 'Resize sidebar';

  @override
  String get workspaceSidebarShowFileTree => 'Show files';

  @override
  String get workspaceFileTreeTitle => 'Workspace';

  @override
  String get workspaceFileTreeBackToTasks => 'Back to tasks';

  @override
  String get workspaceFileTreeRefresh => 'Refresh file tree';

  @override
  String get workspaceFileTreeEmpty => 'This directory is empty.';

  @override
  String get workspaceFileTreeNoResults => 'No matching files.';

  @override
  String get workspaceFileTreeSearchLabel => 'Search files';

  @override
  String get workspaceFileTreeSearchPlaceholder => 'Search files...';

  @override
  String get workspaceFileTreeClearSearch => 'Clear file search';

  @override
  String get workspaceFileTreeShowChangedFiles => 'Show changed files only';

  @override
  String get workspaceFileTreeShowAllFiles => 'Show all files';

  @override
  String get workspaceFileTreeReadFailed => 'Failed to read directory';

  @override
  String get workspaceFileTreeOpenWith => 'Open with';

  @override
  String get workspaceFileTreeOpenInBrowser => 'Open in built-in browser';

  @override
  String get workspaceFileTreeOpenFailed => 'Could not open this item';

  @override
  String get workspaceFileTreeAddToChat => 'Add to chat';

  @override
  String get workspaceFileTreeGitStatusIgnored => 'Ignored';

  @override
  String get sshTrigger => 'SSH Connection';

  @override
  String get sshTitle => 'SSH Remote connection';

  @override
  String get sshHost => 'Host';

  @override
  String get sshHostPlaceholder =>
      'Enter host address or IP, e.g. 192.168.1.100';

  @override
  String get sshPort => 'Port';

  @override
  String get sshUsername => 'Username';

  @override
  String get sshUsernamePlaceholder => 'Enter username, e.g. root';

  @override
  String get sshAuthMethod => 'Authentication method';

  @override
  String get sshAuthPassword => 'Password';

  @override
  String get sshAuthPrivateKey => 'Private key';

  @override
  String get sshAssetInstallMode => 'Resource download method';

  @override
  String get sshAdvancedOptions => 'Advanced options';

  @override
  String get sshAssetInstallModeLocalDownloadUpload =>
      'Download locally, then upload';

  @override
  String get sshAssetInstallModeRemoteDownload => 'Download on remote server';

  @override
  String get sshAssetInstallModeDescription =>
      'Remote server download reduces upload waiting, but the server must reach the Reev CDN and have download, extract, and checksum tools.';

  @override
  String get sshPassword => 'Password';

  @override
  String get sshPasswordPlaceholder => 'Enter your SSH password';

  @override
  String get sshPrivateKey => 'Private key';

  @override
  String get sshPrivateKeyPlaceholder =>
      'Select or enter a private key file path';

  @override
  String get sshPrivateKeyPassphrase => 'Private key passphrase (optional)';

  @override
  String get sshPrivateKeyPassphrasePlaceholder =>
      'Enter your private key passphrase';

  @override
  String get sshPrivateKeySelect => 'Choose private key file';

  @override
  String get sshConfigAlias => 'SSH config alias (optional)';

  @override
  String get sshConfigAliasPlaceholder => 'No alias selected';

  @override
  String get sshConfigAliasSearchPlaceholder => 'Search SSH config alias';

  @override
  String get sshConfigAliasEmpty =>
      'No SSH config aliases available on this machine.';

  @override
  String get sshConfigAliasLoadFailed =>
      'Failed to load SSH config aliases. You can still enter connection info manually.';

  @override
  String get sshConfigAliasDescription =>
      'Prefilled host, port, username, and private key from ~/.ssh/config; editing any field detaches the alias.';

  @override
  String get sshConnect => 'Connect';

  @override
  String get sshCancel => 'Cancel';

  @override
  String get sshConnecting => 'Connecting...';

  @override
  String get sshSuccess => 'Connected. Opened in a new window.';

  @override
  String get sshValidationHostRequired => 'Enter a host';

  @override
  String get sshValidationUsernameRequired => 'Enter a username';

  @override
  String get sshImportFromConfig => 'Import from SSH config';

  @override
  String get sshImportEmpty => 'No SSH config hosts found';

  @override
  String sshConfigAliasLinked(String alias) {
    return 'Linked to Host $alias';
  }

  @override
  String get sshConfigAliasUnlink => 'Unlink';

  @override
  String get sshConfigAliasLinkedHint => 'Editing any field unlinks it';

  @override
  String sshPasteRecognized(String target) {
    return 'Recognized $target';
  }

  @override
  String get sshValidationPasswordRequired => 'Password is required';

  @override
  String get sshValidationPrivateKeyRequired => 'Private key path is required';

  @override
  String get commonBack => 'Back';

  @override
  String get commonNext => 'Next';

  @override
  String get remoteSelectionStep => 'Select device';

  @override
  String get remoteSelectionConnect => 'Connect';

  @override
  String get remoteSelectionSearch => 'Search devices, Hosts or containers';

  @override
  String get remoteSelectionSaved => 'Saved devices';

  @override
  String get remoteSelectionAliases => 'Hosts from SSH config';

  @override
  String get remoteSelectionWsl => 'WSL distributions';

  @override
  String get remoteSelectionDocker => 'Running containers';

  @override
  String get remoteSelectionEmpty =>
      'No matching devices. Create a connection below.';

  @override
  String get remoteSelectionNewSsh => 'New SSH connection';

  @override
  String get remoteSelectionNewWsl => 'Enter WSL manually';

  @override
  String get remoteSelectionNewDocker => 'Enter Docker manually';

  @override
  String get remoteSelectionNewServer => 'Development Server';

  @override
  String get remoteSelectionKeyboard =>
      'Tab / ↑↓ to select · Enter to connect · Click a recent directory to open';

  @override
  String get remoteSelectionBack => 'Back to list';

  @override
  String get remoteBackgroundReady => 'Connection complete';

  @override
  String get remoteBackgroundContinue => 'Continue';

  @override
  String get remoteBackgroundReview => 'View or resolve';

  @override
  String get remoteBackgroundCancel => 'Cancel connection';

  @override
  String get remoteMinimizedDevice => 'Continue choosing a device';

  @override
  String get remoteMinimizedKind => 'Continue choosing a device';

  @override
  String get remoteMinimizedSettings => 'Continue setting up the connection';

  @override
  String remoteMinimizedDirectory(String device) {
    return 'Choose a directory on $device';
  }

  @override
  String get remoteMinimizedResume => 'Click to resume the connection wizard';

  @override
  String remoteMinimizedConnecting(String device) {
    return 'Connecting to $device…';
  }

  @override
  String remoteMinimizedFailed(String device) {
    return 'Connection to $device failed';
  }

  @override
  String get remoteMinimizedWaiting =>
      'Waiting for confirmation or information';

  @override
  String get sshValidationPort => 'Port must be an integer from 1 to 65535';

  @override
  String get sshShowPassword => 'Show password';

  @override
  String get sshHidePassword => 'Hide password';

  @override
  String get dockerInputModeSelect => 'Select a running container';

  @override
  String get dockerInputModeManual => 'Enter a container manually';

  @override
  String get remoteTrigger => 'Remote connection';

  @override
  String get remoteWizard => 'Remote connect';

  @override
  String get remoteConnectionFeedback => 'Feedback';

  @override
  String get remoteStepDirectory => 'Choose directory';

  @override
  String get remoteDeviceStepTitle => 'Connect remotely';

  @override
  String get remoteDeviceStepDescription =>
      'Choose a saved connection, or add a new one.';

  @override
  String get remoteDeviceChat => 'Chat on this device';

  @override
  String get remoteDeviceConnectChat => 'Connect and chat';

  @override
  String get remoteDeviceReconnect => 'Connect';

  @override
  String get remoteDeviceReinstall => 'Reinstall and connect';

  @override
  String get remoteDeviceIdentify => 'Connect';

  @override
  String get remoteDirectServer => 'Direct server';

  @override
  String get remoteManage => 'Manage';

  @override
  String get remoteSettingsStepTitle => 'New connection';

  @override
  String get remoteHistoryEmpty => 'No matching saved connections';

  @override
  String get remoteConnectingStepTitle => 'Establish link';

  @override
  String remoteConnectingStepDescription(String method) {
    return 'Connecting through $method…';
  }

  @override
  String remoteConnectingSubtitleConnected(String device) {
    return 'Connected to $device · ready to choose a directory';
  }

  @override
  String get remoteConnectingSubtitleUpdating => 'Updating the remote server';

  @override
  String get remotePhaseSubUploading => 'Uploading the archive';

  @override
  String get remotePhaseSubExtracting => 'Extracting server files';

  @override
  String get remotePhaseSubVerifyingArchive => 'Verifying the archive';

  @override
  String get remotePhaseSubVerifyingFiles => 'Verifying server files';

  @override
  String get remotePhaseSubRestarting => 'Restarting the remote server';

  @override
  String get remoteConnectingSubtitleFailed =>
      'Connection failed · retry, or adjust the configuration and try again';

  @override
  String get remotePhaseChannel => 'Connect to device';

  @override
  String get remotePhaseIdentify => 'Identify device';

  @override
  String get remotePhaseDeploy => 'Install Reev Server';

  @override
  String get remotePhaseHandshake => 'Start and check compatibility';

  @override
  String remoteProgressStep(String current, num total) {
    return 'Step $current/$total';
  }

  @override
  String remoteProgressElapsedSeconds(num seconds) {
    return '${seconds}s elapsed';
  }

  @override
  String remoteProgressElapsedMinutesSeconds(num minutes, num seconds) {
    return '${minutes}m ${seconds}s elapsed';
  }

  @override
  String get remoteProgressCopyError => 'Copy error details';

  @override
  String get remoteProgressCopied => 'Copied';

  @override
  String get remoteLinkLocal => 'This device';

  @override
  String remoteLinkLocalVersion(String version) {
    return 'Reev v$version';
  }

  @override
  String get remoteLinkDeviceHint => 'Device details appear after connecting';

  @override
  String get remoteLinkDevicePending => 'Remote device';

  @override
  String remoteRecognizedDevice(String device) {
    return 'Connected to device $device';
  }

  @override
  String remoteRecognizedDeviceBody(String profile) {
    return 'This connection ($profile) is ready; task and workspace history stays unchanged.';
  }

  @override
  String remoteConnectedBanner(String device, String profile, String version) {
    return 'Connected $device · $profile · $version';
  }

  @override
  String remoteConnectedSummary(String device) {
    return 'Connection ready: $device';
  }

  @override
  String get remoteRemoteRecord => 'Remote record';

  @override
  String get remoteQuickOpenWithHistory =>
      'Quick open — recent and known remote workspaces';

  @override
  String get remoteSyncAll => 'Sync all';

  @override
  String get remoteSyncSkills => 'Sync skills to this device';

  @override
  String get remoteSyncMcp => 'Sync MCP config';

  @override
  String get remoteSyncPlugins => 'Sync plugins';

  @override
  String get remoteCollapseContinues =>
      'Connection continues in the background when collapsed';

  @override
  String get remoteGoToDirectory => 'Go to choose directory';

  @override
  String get remoteOpenWorkspaceHere => 'Open workspace here';

  @override
  String get remoteUseRemoteDownload => 'Download directly on the device';

  @override
  String get remoteErrorRetry => 'Retry';

  @override
  String get remoteRenameDevice => 'Device name';

  @override
  String get remoteRenameDeviceHint =>
      'Give it a memorable name on first connect; change it anytime in Settings · Remote devices';

  @override
  String get remoteQuickOpen => 'Quick open';

  @override
  String remoteConnectionLogLines(num count) {
    return '$count line(s)';
  }

  @override
  String get remoteErrorPanelUploadFailedTitle => 'Asset upload failed';

  @override
  String get remoteErrorPanelUploadFailedHint =>
      'If the target server has internet access, \"Download on remote server\" is usually faster.';

  @override
  String get remotePhaseSubChannelEstablishedSsh => 'Connected to the SSH host';

  @override
  String get remotePhaseSubChannelEstablishedWsl =>
      'Connected to the distribution';

  @override
  String get remotePhaseSubChannelEstablishedDocker =>
      'Connected to the container';

  @override
  String get remotePhaseSubChannelEstablished => 'Connected to device';

  @override
  String remotePhaseSubIdentifyExisting(String device) {
    return 'Connected to device $device';
  }

  @override
  String get remotePhaseSubIdentifyNew =>
      'New device · Reev Server not installed';

  @override
  String remotePhaseSubDeploySkipped(String version) {
    return 'Remote already on v$version · deployment skipped';
  }

  @override
  String get remotePhaseSubDeployWaitingConfirm =>
      'Waiting for install confirmation…';

  @override
  String remotePhaseSubDeployUploading(String file, String sent, num total) {
    return 'Uploading $file · $sent / $total';
  }

  @override
  String get remotePhaseSubInstalled => 'Installed; starting the connection';

  @override
  String remotePhaseSubUploadFailed(String reason) {
    return 'Installation failed: $reason';
  }

  @override
  String remotePhaseSubHandshakeDone(String port) {
    return 'systemd --user · port $port';
  }

  @override
  String get remotePhaseSubReadyOnline =>
      'Device online; workspace history ready';

  @override
  String get remoteSourceServerInstallCancelled =>
      'Installation cancelled. You can retry when ready.';

  @override
  String get webRemoteControlTrigger => 'Mobile remote control';

  @override
  String get webRemoteControlTriggerStatusIdle => 'Remote control is off';

  @override
  String get webRemoteControlTriggerStatusStarting =>
      'Remote control is starting';

  @override
  String get webRemoteControlTriggerStatusWaiting => 'Waiting for phone';

  @override
  String get webRemoteControlTriggerStatusConnecting => 'Connecting phone';

  @override
  String get webRemoteControlTriggerStatusConnected => 'Phone connected';

  @override
  String get webRemoteControlTriggerStatusError => 'Remote control failed';

  @override
  String get webRemoteControlAuthRequiredTitle => 'Sign in required';

  @override
  String get webRemoteControlAuthRequiredDescription =>
      'Sign in to control this computer from your phone. Use the same account on both devices.';

  @override
  String get webRemoteControlAuthRequiredLogin => 'Sign in';

  @override
  String get webRemoteControlTitle => 'Mobile remote control';

  @override
  String get webRemoteControlDescription =>
      'Scan the QR code or open the link on your phone to control this workspace.';

  @override
  String get webRemoteControlStatusLabel => 'Session status';

  @override
  String get webRemoteControlStatusIdle => 'Idle';

  @override
  String get webRemoteControlStatusStarting => 'Starting';

  @override
  String get webRemoteControlStatusRunning => 'Waiting for phone';

  @override
  String get webRemoteControlStatusConnecting => 'Connecting phone';

  @override
  String get webRemoteControlStatusActive => 'Phone connected';

  @override
  String get webRemoteControlStatusError => 'Connection failed';

  @override
  String get webRemoteControlThemeMenuTrigger => 'Choose theme';

  @override
  String get webRemoteControlStatusDetailIdle => 'Ready to connect.';

  @override
  String get webRemoteControlStatusDetailStarting =>
      'Starting remote control...';

  @override
  String get webRemoteControlStatusDetailRunning =>
      'Scan the QR code or open the link on your phone.';

  @override
  String get webRemoteControlStatusDetailConnecting => 'Phone is connecting...';

  @override
  String get webRemoteControlStatusDetailActive =>
      'Your phone can control this workspace.';

  @override
  String get webRemoteControlStatusDetailError =>
      'Could not start mobile remote control.';

  @override
  String get webRemoteControlGenerating => 'Preparing QR code...';

  @override
  String get webRemoteControlQrAlt => 'Web remote control QR code';

  @override
  String get webRemoteControlMobileQrTitle => 'Scan from phone';

  @override
  String get webRemoteControlMobileQrDescription =>
      'Use your phone camera to open this workspace remotely.';

  @override
  String get webRemoteControlStatusTagPhone => 'Phone';

  @override
  String get webRemoteControlStatusTagReady => 'Ready';

  @override
  String get webRemoteControlBotChannelTitle => 'Use a bot channel';

  @override
  String get webRemoteControlBotChannelDescription =>
      'Connect a chat bot for longer-running mobile access.';

  @override
  String get webRemoteControlBotChannelWeixinTitle => 'Weixin';

  @override
  String get webRemoteControlBotChannelWeixinDescription =>
      'Open this workspace from Weixin chat.';

  @override
  String get webRemoteControlBotChannelFeishuTitle => 'Feishu';

  @override
  String get webRemoteControlBotChannelFeishuDescription =>
      'Open this workspace from Feishu.';

  @override
  String get webRemoteControlBotChannelLarkTitle => 'Lark';

  @override
  String get webRemoteControlBotChannelLarkDescription =>
      'Open this workspace from Lark.';

  @override
  String get webRemoteControlBotChannelTelegramTitle => 'Telegram';

  @override
  String get webRemoteControlBotChannelTelegramDescription =>
      'Open this workspace from Telegram.';

  @override
  String get webRemoteControlBotChannelConfigure => 'Configure in bot channels';

  @override
  String get webRemoteControlBotChannelManageBots => 'Manage bots';

  @override
  String get webRemoteControlLinkLabel => 'Remote control link';

  @override
  String get webRemoteControlLinkPending =>
      'The remote control link will appear here once ready.';

  @override
  String get webRemoteControlSinglePageNote =>
      'This relay pairing supports one phone page at a time. If it is already open elsewhere, close the old page first.';

  @override
  String get webRemoteControlCopyLinkDescription =>
      'Can\'t scan? Open the link on your phone.';

  @override
  String get webRemoteControlFailureSessionNotFound =>
      'This Web remote control link is no longer valid. Start it again from desktop.';

  @override
  String get webRemoteControlFailureSessionExpired =>
      'This Web remote control session has already ended. Generate a new link from desktop to continue.';

  @override
  String get webRemoteControlFailureSessionConflict =>
      'This link is already being used by another page. Close the other page and scan again.';

  @override
  String get webRemoteControlFailureKicked =>
      'The relay kicked this pairing. Close the other page and generate a new QR code from desktop.';

  @override
  String get webRemoteControlFailureWorkspaceClosed =>
      'The shared desktop window has been closed. Go back to desktop and start Web remote control again.';

  @override
  String get webRemoteControlFailureDesktopDisconnected =>
      'The desktop side disconnected, so this Web remote control session can no longer continue.';

  @override
  String get webRemoteControlFailureInvalidMobileConnection =>
      'The current mobile connection is no longer valid. Reload the page and reconnect.';

  @override
  String get webRemoteControlFailureDesktopBootstrapTimeout =>
      'The desktop window did not respond in time. Make sure it is still running, then reload.';

  @override
  String get webRemoteControlFailureConnectionRecoveryTimeout =>
      'The mobile connection did not recover in time, so Web remote control cannot keep syncing yet.';

  @override
  String get webRemoteControlFailureRelayUnavailable =>
      'The external relay connection is unavailable. Make sure desktop is online, then try again.';

  @override
  String get webRemoteControlFailureUnsupportedAction =>
      'Web remote control mode can only open workspaces that are already open in the current desktop window.';

  @override
  String get webRemoteControlFailureUnexpectedError =>
      'Could not start mobile remote control. Try again from desktop.';

  @override
  String get webRemoteControlCopyLink => 'Copy link';

  @override
  String get webRemoteControlCopyLinkCopied => 'Remote control link copied';

  @override
  String webRemoteControlCopyLinkFailed(String error) {
    return 'Could not copy remote control link: $error';
  }

  @override
  String get webRemoteControlRefreshQr => 'Refresh QR';

  @override
  String get webRemoteControlRefreshQrConfirmTitle => 'Refresh QR code?';

  @override
  String get webRemoteControlRefreshQrConfirmDescription =>
      'Refreshing will invalidate any remote control links that were copied or scanned before. Connected phones will need to scan the new QR code.';

  @override
  String get webRemoteControlRefreshQrSuccess => 'Remote control QR refreshed';

  @override
  String webRemoteControlRefreshQrFailed(String error) {
    return 'Could not refresh remote control QR: $error';
  }

  @override
  String get webRemoteControlStop => 'Stop';

  @override
  String get webRemoteControlSwitchWorkspace => 'Switch workspace';

  @override
  String get webRemoteControlExpandNavigation => 'Expand tasks and workspaces';

  @override
  String get webRemoteControlCollapseNavigation =>
      'Collapse tasks and workspaces';

  @override
  String get webRemoteControlHomeOnlyWorkspaces => 'Workspaces';

  @override
  String get webRemoteControlNoSwitchableWorkspaces =>
      'No switchable workspaces';

  @override
  String get webRemoteControlNoTasks =>
      'No tasks available in the current desktop window';

  @override
  String webRemoteControlOpenTask(String title) {
    return 'Open task $title';
  }

  @override
  String get webRemoteControlTaskStatusIdle => 'Idle';

  @override
  String get webRemoteControlTaskStatusRunning => 'Running';

  @override
  String get webRemoteControlTaskStatusCompleted => 'Done';

  @override
  String get webRemoteControlTaskStatusError => 'Error';

  @override
  String get webRemoteControlSwitchDevice => 'Switch device';

  @override
  String get webRemoteControlUnnamedDevice => 'Unnamed device';

  @override
  String get webRemoteControlMobileShellBackHome => 'Back to task home';

  @override
  String get webRemoteControlMobileShellChatTitle => 'Task chat';

  @override
  String get webRemoteControlMobileShellReconnecting =>
      'Reconnecting automatically...';

  @override
  String get webRemoteControlStopSuccess => 'Web remote control stopped';

  @override
  String webRemoteControlStartFailed(String error) {
    return 'Failed to start Web remote control: $error';
  }

  @override
  String webRemoteControlStopFailed(String error) {
    return 'Failed to stop Web remote control: $error';
  }

  @override
  String get remoteSelectDirectoryTitle => 'Choose directory';

  @override
  String remoteSelectDirectoryDescription(String method) {
    return 'Choose a directory on $method as the workspace.';
  }

  @override
  String get remoteBackToConnection => 'Back to configuration';

  @override
  String get remoteSelectedMethod => 'Selected method';

  @override
  String get remoteMethods => 'Connection method';

  @override
  String get remoteConnectionType => 'Connection type';

  @override
  String get remoteKindSsh => 'SSH';

  @override
  String get remoteKindServer => 'Server';

  @override
  String get remoteKindWsl => 'WSL';

  @override
  String get remoteKindDocker => 'Docker';

  @override
  String get remoteKindServerNote =>
      'Server (direct connection to a running Reev service) is shown only in development builds.';

  @override
  String get remoteAddAndConnect => 'Add and connect';

  @override
  String get remoteConnect => 'Connect';

  @override
  String get remoteConnecting => 'Connecting...';

  @override
  String get remoteMinimize => 'Collapse — connection will continue';

  @override
  String get remoteStartConnection => 'Establish link';

  @override
  String get remoteRetryConnection => 'Retry connection';

  @override
  String remoteConnectingHint(String method) {
    return 'Connecting with $method.';
  }

  @override
  String get remoteConnectionLog => 'Connection log';

  @override
  String get remoteConnectionLogEmpty => 'waiting for connection output...';

  @override
  String get remoteConnectingConfirmTitle => 'Stop the current connection?';

  @override
  String get remoteSourceServerInstallTitle =>
      'Reev Server installation required';

  @override
  String get remoteSourceServerInstallDescription =>
      'Reev will upload the matching release, install it under ~/.zcode/server, and start the background daemon. Existing legacy remote files will be preserved.';

  @override
  String get remoteSourceServerInstallConfirm => 'Install and continue';

  @override
  String get remoteInstallTarget => 'Target account';

  @override
  String get remoteInstallVersion => 'Install version';

  @override
  String get remoteInstallLocation => 'Install location';

  @override
  String get remoteSourceServerBoundaryTitle =>
      'Local offline, tasks keep running';

  @override
  String get remoteSourceServerBoundaryDescription =>
      'Remote tasks keep running, even when you close Reev or put your computer to sleep.';

  @override
  String get remoteSourceServerBoundaryEyebrow => 'New remote connection';

  @override
  String get remoteSourceServerBoundaryLocalDevice => 'This computer';

  @override
  String get remoteSourceServerBoundaryLocalStatus => 'Sleeping / closed';

  @override
  String get remoteSourceServerBoundaryRemoteTask => 'Remote tasks';

  @override
  String get remoteSourceServerBoundaryRemoteStatus => 'Still running';

  @override
  String get settingsSourceLabel => 'Source';

  @override
  String get settingsSourceOffline => 'Not connected';

  @override
  String get settingsSourceUninstalled => 'Uninstalled';

  @override
  String get settingsSourceOperationFailed =>
      'The operation failed. Try again later.';

  @override
  String settingsSourceVersionDetails(String current, String minimum) {
    return 'Current v$current · Minimum compatible v$minimum · Remote tasks pause briefly during the update';
  }

  @override
  String get settingsSourceManagementTitle => 'Remote connections';

  @override
  String get settingsRemoteDevicesTitle => 'Remote devices';

  @override
  String get settingsRemoteDevicesDescription =>
      'Manage your servers, WSL distributions, and Docker containers.';

  @override
  String get settingsSourceNewConnection => 'New connection';

  @override
  String get settingsSourceAddRoute =>
      'Add a connection — use another SSH target for this device';

  @override
  String settingsSourceArchivedAt(String time) {
    return 'archived $time';
  }

  @override
  String get settingsSourceRetiredReasonReinstalled =>
      'Archived after the connection target identity changed; kept for records';

  @override
  String get settingsSourceRetiredEntryNote =>
      'Connection target changed; new identity confirmed';

  @override
  String get settingsSourceRetiredNameSuffix => ' (old)';

  @override
  String get settingsSourceReinstallRequired =>
      'Reev Server was uninstalled remotely; connection and task records remain on this device.';

  @override
  String get settingsSourceReinstallAndConnect => 'Reinstall and connect';

  @override
  String get settingsSourceCopyDeviceId => 'Copy device ID';

  @override
  String get commonJustNow => 'just now';

  @override
  String commonMinutesAgo(num count) {
    return '${count}m ago';
  }

  @override
  String commonHoursAgo(num count) {
    return '${count}h ago';
  }

  @override
  String get commonYesterday => 'yesterday';

  @override
  String get settingsSourceProfileName => 'Connection name';

  @override
  String get settingsSourceLinesTitle => 'Connections';

  @override
  String get settingsSourceEditConnection => 'Edit';

  @override
  String get settingsSourceEditConnectionTitle => 'Edit connection';

  @override
  String get settingsSourceEditConnectionDescription =>
      'Connection changes take effect the next time you connect. Existing projects and tasks are unchanged.';

  @override
  String get settingsSourceDeviceName => 'Device name';

  @override
  String get settingsSourceRemoveSourceServer => 'Remove device';

  @override
  String settingsSourceRemoveOpenProjects(String projects) {
    return 'These open projects will be disconnected:\n$projects';
  }

  @override
  String get settingsSourceNoOpenProjects =>
      'This device has no open projects.';

  @override
  String get settingsSourceDisconnectHint =>
      'Remote tasks will continue running after you disconnect.';

  @override
  String get settingsMachineLocal => 'This computer';

  @override
  String settingsMachineRemote(String name) {
    return '$name (remote)';
  }

  @override
  String get settingsMachineUnknownRemote => 'Remote device';

  @override
  String settingsMachineScope(String machine, String scope) {
    return '$scope · $machine';
  }

  @override
  String get settingsSourceConnectionName => 'Connection name';

  @override
  String get settingsSourceConnectionAddress => 'Address';

  @override
  String get settingsSourceConnectionNameHint =>
      'Used only to distinguish this connection in Reev.';

  @override
  String get settingsSourceDeviceNameRequired => 'Device name is required.';

  @override
  String get settingsSourceErrorConnectionProfileUnavailable =>
      'This connection is no longer available. Refresh and try again.';

  @override
  String get settingsSourceErrorRecentProjectUnresolved =>
      'The original project cannot be identified. Select a project from the sidebar.';

  @override
  String get settingsSourceConnectionNameRequired =>
      'Connection name is required.';

  @override
  String get settingsSourceKeepSavedSecret =>
      'Leave blank to keep the saved credential';

  @override
  String get settingsSourceOtherSavedConnections => 'Other saved connections';

  @override
  String settingsSourceOtherSavedConnectionsCount(num count) {
    return 'Other saved connections ($count)';
  }

  @override
  String get settingsSourceRetry => 'Retry';

  @override
  String settingsSourceLastConnected(String time) {
    return 'Last success $time';
  }

  @override
  String settingsSourceLastConnectError(String error) {
    return 'Last failure: $error';
  }

  @override
  String get settingsSourceDevicesHeading => 'Devices';

  @override
  String get settingsSourceRecentProjects => 'Recent projects';

  @override
  String settingsSourceShowAllProjects(num count) {
    return 'Show all ($count)';
  }

  @override
  String get settingsSourceShowLessProjects => 'Show less';

  @override
  String get settingsSourceProjectOpened => 'Opened';

  @override
  String settingsSourceProjectCount(num count) {
    return '$count project(s)';
  }

  @override
  String settingsSourceLastOnline(String time) {
    return 'Last online $time';
  }

  @override
  String get settingsSourceLastOnlineNow => 'Online just now';

  @override
  String get settingsSourceNeverOnline => 'Never online';

  @override
  String get settingsSourceMigrationConnectRequired =>
      'Available after connecting';

  @override
  String get settingsSourceConnectionHistoryNeedsAttention =>
      'Connection history needs attention';

  @override
  String get settingsSourceShowMigrationReport => 'Migration report';

  @override
  String get settingsSourceHideMigrationReport => 'Hide migration report';

  @override
  String get settingsSourceOnline => 'Connected';

  @override
  String get settingsSourceUnknownDevice => 'Remote device';

  @override
  String get settingsSourceUpdateAvailable =>
      'A remote component update is available.';

  @override
  String get settingsSourceUpdateRequired =>
      'Update the remote component before connecting.';

  @override
  String get settingsSourceUpdateInProgress => 'Updating the remote component…';

  @override
  String get settingsSourceUpdateProgress => 'Remote component update progress';

  @override
  String get settingsSourceUpdatePhasePreparing => 'Preparing the update';

  @override
  String get settingsSourceUpdatePhaseChecking =>
      'Checking the device and update files';

  @override
  String get settingsSourceUpdatePhaseDownloading => 'Downloading update files';

  @override
  String get settingsSourceUpdatePhaseUploading => 'Uploading update files';

  @override
  String get settingsSourceUpdatePhaseInstalling => 'Installing Reev Server';

  @override
  String get settingsSourceUpdatePhaseReconnecting =>
      'Starting the service and reconnecting';

  @override
  String get settingsSourceUpdatePhaseCompleted => 'Update complete';

  @override
  String settingsSourceUpdateLog(num count) {
    return 'Update log ($count)';
  }

  @override
  String get settingsSourceUpdateLogWaiting => 'Waiting for update logs…';

  @override
  String get settingsSourceDefaultProfile => 'Default';

  @override
  String get settingsSourceDefaultProfileMenuItem => 'Default connection';

  @override
  String get settingsSourceSetDefault => 'Set as default connection';

  @override
  String get settingsSourceRemoveProfile => 'Remove connection';

  @override
  String get settingsSourceRenameProfile => 'Rename connection';

  @override
  String get settingsSourceAssetInstallModeMenu => 'Resource download method';

  @override
  String get settingsSourceAssetInstallModeShortLocalDownloadUpload =>
      'Local upload';

  @override
  String get settingsSourceAssetInstallModeShortRemoteDownload =>
      'Remote download';

  @override
  String get settingsSourceShowInSidebar => 'Show in sidebar';

  @override
  String get settingsSourceRenameSource => 'Rename';

  @override
  String get settingsSourceConnectAndIdentify => 'Connect';

  @override
  String get settingsSourceDeleteProfileRecord => 'Delete connection record';

  @override
  String get settingsSourceDeleteConnectionRecord => 'Delete connection record';

  @override
  String settingsSourcePendingMigrationCount(num count) {
    return '$count pending';
  }

  @override
  String get settingsSourceRemoveAllLines => 'Remove all connections';

  @override
  String get settingsSourceRemoveSourceServerTitle => 'Remove this device?';

  @override
  String get settingsSourceRemoveSourceServerDescription =>
      'This removes all local connections, credentials, and project records. Remote services and data are not affected.';

  @override
  String get settingsSourceConnectionPreferences => 'Connection preferences';

  @override
  String get settingsSourceStartupAutoReconnect =>
      'Reconnect automatically at startup';

  @override
  String get settingsSourceStartupAutoReconnectDescription =>
      'Reconnects devices seen online in the last 7 days at startup. Changes take effect on the next startup.';

  @override
  String settingsSourceUpdateAvailableVersion(String version) {
    return 'Update to v$version';
  }

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackMissing =>
      'The device cannot be removed because desktop connection cleanup is not ready.';

  @override
  String get settingsSourceErrorSourceServerRemoveCallbackFailed =>
      'The device cannot be removed because connection cleanup failed. Nothing was deleted.';

  @override
  String get settingsSourceErrorSourceServerRemovePersistFailed =>
      'The device is disconnected, but local records could not be fully deleted. Try again later.';

  @override
  String get settingsSourceIdentityChangeTitle =>
      'Connection target identity has changed';

  @override
  String get settingsSourceIdentityChangeDescription =>
      'Confirm to create a new device record and independent connection record. Existing task history stays with the previous device.';

  @override
  String get settingsSourceIdentityChangeConfirm => 'Use as a new device';

  @override
  String get settingsSourceRemoveProfileTitle => 'Remove this connection?';

  @override
  String settingsSourceRemoveProfileDescription(String name) {
    return '$name and its saved credentials will be removed from this device.';
  }

  @override
  String get settingsSourceConnect => 'Connect';

  @override
  String get settingsSourceReconnect => 'Reconnect';

  @override
  String get settingsSourceDisconnect => 'Disconnect';

  @override
  String get settingsSourceNewTask => 'New task';

  @override
  String get settingsSourceUpdate => 'Update';

  @override
  String get settingsSourceUpdateNow => 'Update now';

  @override
  String sourceServerUpdateAvailableToast(
      String available, String current, String source) {
    return '$source has an update\nDevice $current → $available.';
  }

  @override
  String sourceServerUpdateRequiredToast(
      String available, String current, String source) {
    return '$source must be updated before it can connect\nCurrent $current; required $available.';
  }

  @override
  String sourceServerUpdateStartedToast(String source) {
    return 'Updating $source…';
  }

  @override
  String sourceServerUpdateCompletedToast(String source) {
    return '$source was updated and reconnected.';
  }

  @override
  String sourceServerUpdateFailedToast(String source) {
    return '$source could not be updated. Review the log under Remote devices and try again.';
  }

  @override
  String sourceServerControllerUpdateAvailableToast(
      String available, String current, String source) {
    return 'Reev has an update for $source\nDesktop $current → $available; update Reev to match this Source.';
  }

  @override
  String get settingsSourceForceUpdate => 'Force update';

  @override
  String get settingsSourceForceUpdateTitle => 'Force-update this device?';

  @override
  String get settingsSourceForceUpdateDescription =>
      'A forced update stops tasks that are still running on this device. Confirm that those tasks may be interrupted.';

  @override
  String get settingsSourceControllerUpdateRequired =>
      'Update this Reev Desktop first; the Server cannot be updated from here.';

  @override
  String get settingsSourceNeverConnected => 'Not connected';

  @override
  String get settingsSourceUnidentifiedProfiles => 'Not connected';

  @override
  String get settingsSourceUnidentifiedProfilesDescription =>
      'Saved records from older versions or not yet successfully connected. Device details update after a successful connection.';

  @override
  String get settingsSourceRetiredProfiles => 'Archived connections';

  @override
  String settingsSourceRetiredProfilesWithCount(num count) {
    return 'Archived connections ($count)';
  }

  @override
  String get settingsSourceRetiredProfilesDescription =>
      'Archived after the connection target identity changed; kept for records';

  @override
  String get settingsSourceEmpty => 'No remote device connections yet.';

  @override
  String get settingsSourceMigrationCountsRequireConnection =>
      'Connect this device to inspect its migration counts.';

  @override
  String get settingsSourceMigrationReport => 'Migration report';

  @override
  String get settingsSourceLoginUnavailable =>
      'Account login must be completed on this device and is unavailable from Settings.';

  @override
  String get settingsSourceExportMigrationReport => 'Export JSON';

  @override
  String get settingsSourceExportMigrationJson =>
      'Export migration details JSON';

  @override
  String get settingsSourceNoMigrationIssues => 'No migration issues.';

  @override
  String get settingsSourceAbandonMigration => 'Abandon merge';

  @override
  String get settingsSourceAbandonMigrationTitle =>
      'Keep current history and stop automatic merging?';

  @override
  String get settingsSourceAbandonMigrationDescription =>
      'Other history will be archived. This directory keeps the current history; you can retry merging later.';

  @override
  String get settingsSourceRetryMigration => 'Retry merge';

  @override
  String settingsSourceMigrationConflictCount(num count) {
    return '$count conflict(s)';
  }

  @override
  String settingsSourceMigrationMergedHistory(num count) {
    return 'Merged history from $count connection(s)';
  }

  @override
  String get settingsSourceMigrationDetailUnavailable => 'Details unavailable';

  @override
  String get settingsSourceStateAbsent => 'Not configured';

  @override
  String get settingsSourceStateBootstrapping => 'Starting';

  @override
  String get settingsSourceStateNeedsInstall => 'Install required';

  @override
  String get settingsSourceStateNeedsUpgrade => 'Upgrade required';

  @override
  String get settingsSourceStateUpdating => 'Updating';

  @override
  String get settingsSourceStateOnline => 'Online';

  @override
  String get settingsSourceStateRetrying => 'Recovering';

  @override
  String get settingsSourceStateOffline => 'Offline';

  @override
  String get settingsSourceStateIdentityChangePending =>
      'Identity replacement pending';

  @override
  String get settingsSourceStateFailed => 'Connection failed';

  @override
  String get settingsSourceMigrationStatusRunning => 'Migrating';

  @override
  String get settingsSourceMigrationStatusCompleted => 'Completed';

  @override
  String get settingsSourceMigrationStatusFailed => 'Failed';

  @override
  String get settingsSourceMigrationStatusAbandoned => 'Archived';

  @override
  String get settingsSourceMigrationStatusAbandonedDiverged =>
      'Archived (changed later)';

  @override
  String get settingsSourceMigrationPhasePreflight => 'Preflight';

  @override
  String get settingsSourceMigrationPhaseBackupsCreated => 'Backups created';

  @override
  String get settingsSourceMigrationPhaseTaskDbMerged => 'Task data merged';

  @override
  String get settingsSourceMigrationPhaseSessionDbMerged =>
      'Session data merged';

  @override
  String get settingsSourceMigrationPhaseConfigDirsMerged =>
      'Configuration directories merged';

  @override
  String get settingsSourceMigrationPhaseAliasPublished =>
      'Workspace alias published';

  @override
  String get settingsSourceMigrationPhaseCompleted => 'Migration completed';

  @override
  String get remoteConnectingConfirmDescription =>
      'The remote connection is still in progress. If you go back or close this window now, the current connection attempt will be cancelled.';

  @override
  String get remoteStopConnecting => 'Stop connecting';

  @override
  String get remoteConnectedConfirmTitle => 'Leave this connected session?';

  @override
  String get remoteConnectedConfirmDescription =>
      'The remote connection is ready, but no directory has been opened yet. If you go back or close this window now, the current remote session will be discarded.';

  @override
  String get remoteLeaveConnectedSession => 'Leave session';

  @override
  String get remoteOptionsLoadFailed =>
      'Failed to load local runtime options. You can still enter values manually.';

  @override
  String get remoteLogPrepare =>
      'Wizard parameters validated. Preparing the connection request.';

  @override
  String remoteLogSshTarget(String host, String port, String username) {
    return 'SSH target: $username@$host:$port';
  }

  @override
  String remoteLogDockerTarget(String container) {
    return 'Docker container target: $container';
  }

  @override
  String get remoteLogRequestingSession =>
      'Requesting the host process to create a remote session...';

  @override
  String get remoteLogSessionReady =>
      'Remote session created successfully. You can choose a directory next.';

  @override
  String get serverDescription => 'Connect to an already running Reev server.';

  @override
  String get serverUrl => 'Server URL';

  @override
  String get serverUrlPlaceholder => 'e.g. https://studio.example.com:3030';

  @override
  String get serverName => 'Display name';

  @override
  String get serverNamePlaceholder => 'e.g. Studio';

  @override
  String get serverToken => 'Token (optional)';

  @override
  String get serverTokenPlaceholder => 'Enter connection token';

  @override
  String get serverWorkspacePath => 'Default directory (optional)';

  @override
  String get serverWorkspacePathPlaceholder => 'e.g. /srv/project';

  @override
  String get serverWorkspacePathDescription =>
      'Leave empty to choose a directory on the server after connecting.';

  @override
  String get serverValidationUrlRequired => 'Server URL is required';

  @override
  String get serverValidationInvalidUrl => 'Server URL is invalid';

  @override
  String get wslDistro => 'Distribution';

  @override
  String get wslDefaultDistro => 'Default distribution';

  @override
  String get wslUser => 'Linux user';

  @override
  String get wslDefaultUser => 'Default user';

  @override
  String get wslUserDescription =>
      'Leave empty to use the distribution default user. Enter root or another existing Linux user to run WSL commands as that user.';

  @override
  String get wslRootWarning =>
      'Root mode runs the remote host, agent, and terminal as root. Files created during the session may be owned by root.';

  @override
  String get wslValidationInvalidUser =>
      'Linux user names cannot contain control characters, colons, slashes, or backslashes, and must be 64 characters or fewer.';

  @override
  String get wslLoading => 'Detecting WSL distribution...';

  @override
  String wslDetectedCount(num count) {
    return '$count distribution detected on this device.';
  }

  @override
  String get wslNoDistros =>
      'No WSL distribution were detected. You can still connect to the default distribution if WSL is installed.';

  @override
  String get dockerContainer => 'Container';

  @override
  String get dockerContainerPlaceholder =>
      'Enter container name or ID, e.g. my-container';

  @override
  String get dockerManualContainerHint =>
      'If the running container list is incomplete, enter a container name or ID manually to connect.';

  @override
  String get dockerSelectContainer => 'Choose a running container';

  @override
  String get dockerLoading => 'Detecting running containers...';

  @override
  String get dockerUnavailable => 'Docker is unavailable';

  @override
  String get dockerNoContainers => 'No running containers';

  @override
  String get dockerValidationRequired => 'Container name or ID is required';

  @override
  String get localeSwitchLanguage => 'Switch language';

  @override
  String get fileTreeLoading => 'Loading...';

  @override
  String get fileTreeError => 'Failed to load';

  @override
  String get terminalExited => '[Process exited]';

  @override
  String get terminalTitle => 'Terminal';

  @override
  String get terminalShow => 'Toggle terminal';

  @override
  String get terminalHide => 'Toggle terminal';

  @override
  String get terminalToggle => 'Toggle terminal';

  @override
  String get terminalClose => 'Close terminal pane';

  @override
  String get terminalNew => 'New terminal';

  @override
  String terminalCloseTab(String title) {
    return 'Close $title';
  }

  @override
  String get terminalContextMenuCopy => 'Copy';

  @override
  String get terminalContextMenuPaste => 'Paste';

  @override
  String get chatHistoryLoadingOlderMessages => 'Loading earlier messages...';

  @override
  String get chatHistoryLoadOlderMessages => 'Load earlier messages';

  @override
  String get chatPendingCommandDiscarded =>
      'An input submitted before the CLI restarted did not reach the conversation. Confirm whether to send it again.';

  @override
  String get chatPendingCommandResend => 'Send again';

  @override
  String get chatPendingCommandDismiss => 'Later';

  @override
  String chatWorkspaceHookPendingMessage(num count) {
    return '$count workspace hook(s) pending review; disabled for this session';
  }

  @override
  String get chatWorkspaceHookPendingReview => 'Review';

  @override
  String get chatWorkspaceHookPendingDismiss => 'Dismiss';

  @override
  String get taskListTitle => 'Task list';

  @override
  String get taskListNewThread => 'New task';

  @override
  String get taskListForkedUntitled => 'New task';

  @override
  String get taskListNoTasks => 'No tasks yet';

  @override
  String get taskListLoading => 'Loading tasks...';

  @override
  String get taskListRemoteConnectionUnknown => 'Remote connection unavailable';

  @override
  String get taskListWaitingForApproval => 'Waiting for your approval';

  @override
  String get taskListShowMore => 'Show more';

  @override
  String get taskListShowLess => 'Show less';

  @override
  String get taskListPinnedSection => 'Pinned';

  @override
  String get taskListPin => 'Pin task';

  @override
  String get taskListUnpin => 'Unpin task';

  @override
  String get taskListRename => 'Rename task';

  @override
  String get taskListArchive => 'Archive task';

  @override
  String get taskListArchiveFailed => 'Could not archive task';

  @override
  String get taskListUnarchive => 'Unarchive task';

  @override
  String get taskListRenamePlaceholder => 'Task name';

  @override
  String get taskListRenameFailed => 'Could not rename task';

  @override
  String get taskListPinFailed => 'Could not update pinned state';

  @override
  String get taskListMarkAsUnread => 'Mark as unread';

  @override
  String get chatToolCallAgentOpenInSidePane => 'Open in side pane';

  @override
  String get v4PaneRenamePlaceholder => 'Rename session…';

  @override
  String get v4PaneRenameSession => 'Rename session';

  @override
  String get v4PaneDeleteSession => 'Delete session';

  @override
  String get v4PaneClosePane => 'Close pane';

  @override
  String get v4PaneClosePaneTitle => 'Close pane (session keeps running)';

  @override
  String get v4PaneRemote => 'Remote';

  @override
  String get taskListMarkAsUnreadFailed => 'Could not mark task as unread';

  @override
  String get taskListFeedback => 'Report issue';

  @override
  String get taskListViewModelTrajectory => 'View model trajectory';

  @override
  String get taskListFeedbackOpened =>
      'Feedback opened with the current task context attached';

  @override
  String get taskListUntitled => 'New task';

  @override
  String get taskListJustNow => 'now';

  @override
  String taskListMinutesAgo(num minutes) {
    return '${minutes}m';
  }

  @override
  String taskListHoursAgo(String hours) {
    return '${hours}h';
  }

  @override
  String taskListDaysAgo(num days) {
    return '${days}d';
  }

  @override
  String get taskListOpenSettings => 'Settings';

  @override
  String get taskListPermissionTag => 'Awaiting approval';

  @override
  String get taskListUserInputTag => 'Awaiting approval';

  @override
  String get taskListStopCountdown => 'Stop timer';

  @override
  String taskListAttentionCount(num count, String label) {
    return '$label · $count';
  }

  @override
  String get taskListMobileActive => 'Phone is using this task';

  @override
  String taskListChangeStats(String added, String removed) {
    return '+$added -$removed';
  }

  @override
  String get taskSearchButton => 'Search';

  @override
  String get taskSearchTitle => 'Search tasks';

  @override
  String get taskSearchDescription =>
      'Search recent tasks by title or content.';

  @override
  String get taskSearchPlaceholder => 'Search tasks';

  @override
  String get taskSearchRecent => 'Recent tasks';

  @override
  String get taskSearchLoading => 'Searching...';

  @override
  String get taskSearchNoRecent => 'No recent tasks';

  @override
  String get taskSearchNoResults => 'No tasks found';

  @override
  String get taskTimelineToday => 'Today';

  @override
  String get taskTimelineYesterday => 'Yesterday';

  @override
  String get taskTimelineThisWeek => 'This week';

  @override
  String get taskTimelineLastWeek => 'Last week';

  @override
  String get taskTimelineThisMonth => 'This month';

  @override
  String get taskTimelineLastMonth => 'Last month';

  @override
  String get taskTimelineOlder => 'Older';

  @override
  String get chatChangeSummaryExpand => 'Expand changed files';

  @override
  String get chatChangeSummaryCollapse => 'Collapse changed files';

  @override
  String get chatChangeSummaryDiffUnavailable =>
      'This diff preview is currently unavailable.';

  @override
  String get chatChangeSummaryReview => 'Review';

  @override
  String get chatChangeSummaryOpenInEditor => 'Open in editor';

  @override
  String get chatChangeSummaryRewind => 'Undo';

  @override
  String get chatChangeSummaryReapply => 'Reapply';

  @override
  String get chatChangeSummaryReverted => 'Undone';

  @override
  String get chatChangeSummaryRewindDialogTitle => 'Undo file changes';

  @override
  String get chatChangeSummaryRewindDialogDescription =>
      'Reev checks current file content again before writing. If another process changed a file, no files will be written.';

  @override
  String get chatChangeSummaryRewindDialogLoading =>
      'Checking reversible files…';

  @override
  String chatChangeSummaryRewindDialogSafeTitle(num count) {
    return 'Safe to undo $count';
  }

  @override
  String chatChangeSummaryRewindDialogUnsafeTitle(num count) {
    return 'Unsafe to undo $count';
  }

  @override
  String chatChangeSummaryRewindDialogIgnoredTitle(num count) {
    return 'Ignored $count';
  }

  @override
  String get chatChangeSummaryRewindDialogNoSafeFiles =>
      'No files can be safely undone.';

  @override
  String get chatChangeSummaryRewindDialogNoUnsafeFiles =>
      'No unsafe files found.';

  @override
  String get chatChangeSummaryRewindDialogNoPreview =>
      'No preview is available yet.';

  @override
  String get chatChangeSummaryRewindDialogConfirm => 'Undo files';

  @override
  String get chatChangeSummaryRewindDialogCannotApply =>
      'At least one file is unsafe, so no files were written.';

  @override
  String get chatChangeSummaryRewindDialogError =>
      'The file undo request failed. Please try again.';

  @override
  String get chatChangeSummaryRewindDialogHostUnavailable =>
      'File undo is not available on this device.';

  @override
  String chatChangeSummaryRewindDialogOperationCount(num count) {
    return '$count change(s)';
  }

  @override
  String get chatChangeSummaryRewindDialogReasonBashIgnored =>
      'bash/shell change ignored';

  @override
  String get chatChangeSummaryRewindDialogReasonCheckpointMissing =>
      'checkpoint missing';

  @override
  String get chatChangeSummaryRewindDialogReasonCheckpointUnreadable =>
      'checkpoint unreadable';

  @override
  String get chatChangeSummaryRewindDialogReasonExternalModified =>
      'file changed externally';

  @override
  String get chatChangeSummaryRewindDialogReasonFileReadFailed =>
      'current file unreadable';

  @override
  String get chatChangeSummaryRewindDialogReasonUnsupportedCheckpoint =>
      'old checkpoint cannot be safely restored';

  @override
  String get chatEditResetConversationAndFiles => 'Reset chat + files';

  @override
  String get chatEditResetConversationAndFilesTooltip => 'Reset with files';

  @override
  String get chatEditResetConversationAndFilesAvailable =>
      'Restore this turn\'s files, reset the conversation, and send';

  @override
  String get chatEditResetConversationAndFilesNoFiles =>
      'This turn has no reversible file changes';

  @override
  String get chatEditResetConversationAndFilesReverted =>
      'This turn\'s file changes are already undone';

  @override
  String get chatEditResetConversationAndFilesRunning =>
      'Wait for the current work to stop';

  @override
  String get chatEditResetConversationAndFilesUnavailable =>
      'File reset is unavailable while compacting or an interaction is pending';

  @override
  String get chatEditWorkspaceConflictTitle =>
      'Files could not be safely reset';

  @override
  String get chatEditWorkspaceConflictDescription =>
      'No conversation history was changed. Review the conflicting or ignored files, then reset only the conversation or cancel.';

  @override
  String get chatEditWorkspaceConflictConversationOnly =>
      'Reset chat only and send';

  @override
  String get chatPreviewCardsWebsite => 'Website';

  @override
  String get chatPreviewCardsHtmlWebsite => 'Website · HTML';

  @override
  String get chatPreviewCardsMarkdown => 'Document · MD';

  @override
  String get chatPreviewCardsText => 'Text · TXT';

  @override
  String get chatPreviewCardsDocx => 'Document · DOCX';

  @override
  String get chatPreviewCardsXlsx => 'Spreadsheet · XLSX';

  @override
  String get chatPreviewCardsPptx => 'Presentation · PPTX';

  @override
  String get chatPreviewCardsPdf => 'Document · PDF';

  @override
  String get chatPreviewCardsVideo => 'Video';

  @override
  String get chatPreviewCardsAudio => 'Audio';

  @override
  String get chatPreviewCardsOpenExternal => 'Open in browser';

  @override
  String get chatPreviewCardsPreviewInSidePane => 'Preview';

  @override
  String get chatPreviewCardsOpenDefaultApp => 'Open';

  @override
  String get chatPreviewCardsOpenWith => 'Open with';

  @override
  String get chatPreviewCardsCopyLink => 'Copy link';

  @override
  String get chatPreviewCardsOpenFileFailed => 'Could not open this file';

  @override
  String get chatPreviewCardsNoOpenApps => 'No apps found';

  @override
  String get chatTurnNavigatorLabel => 'Conversation query map';

  @override
  String chatTurnNavigatorJumpToQuery(String index) {
    return 'Jump to query $index';
  }

  @override
  String get chatTurnNavigatorEmptyAssistant => 'No assistant text yet';

  @override
  String get chatTurnNavigatorRunningAssistant => 'Assistant is still working';

  @override
  String get chatTurnNavigatorUserFallback => 'User query';

  @override
  String chatRewindConflictConfirm(String paths) {
    return 'These files changed outside this turn. Force rewinding may create conflicts:\n\n$paths';
  }

  @override
  String get taskNavBack => 'Go back';

  @override
  String get taskNavForward => 'Go forward';

  @override
  String get taskNavNoMoreBack => 'No previous tasks';

  @override
  String get taskNavNoMoreForward => 'No next tasks';

  @override
  String get taskListSwitchBlockedByModelRestart =>
      'Model provider switch in progress. Task switching is temporarily disabled.';

  @override
  String get sidebarExportLogs => 'Export logs';

  @override
  String get sidebarExportLogsPending => 'Exporting logs...';

  @override
  String sidebarExportLogsError(String error) {
    return 'Failed to export logs: $error';
  }

  @override
  String get sidebarNewTask => 'New task';

  @override
  String get settingsTitle => 'Settings';

  @override
  String get settingsBreadcrumbLabel => 'Settings path';

  @override
  String get settingsSubtitle =>
      'Switch major settings on the left and edit the details in the panel on the right.';

  @override
  String get settingsNavLabel => 'Sections';

  @override
  String get settingsSidebarGroupBasics => 'Basics';

  @override
  String get settingsSidebarGroupAgentCapabilities => 'Agent capabilities';

  @override
  String get settingsSidebarGroupDataAndStats => 'Data and statistics';

  @override
  String get settingsNavGeneralDescription =>
      'Language and current window experience';

  @override
  String get settingsNavAppearanceDescription =>
      'Theme, UI font size, and code presentation';

  @override
  String get settingsThemeCardTitle => 'Theme';

  @override
  String get settingsThemeCardDescription =>
      'Use light, dark, or follow the system setting';

  @override
  String get chatEmptyGreetingOffice =>
      'What\'s on your plate today? Leave it to me.';

  @override
  String get settingsInterfaceMode => 'Interface mode';

  @override
  String get settingsInterfaceModeOffice => 'Office mode';

  @override
  String get settingsInterfaceModeCoding => 'Coding mode';

  @override
  String get settingsInterfaceModeDescription =>
      'Office mode focuses on summaries and results. Coding mode shows commands, output, and code changes.';

  @override
  String get chatToolCallExecuteConciseCompleted => 'Ran a command';

  @override
  String get chatContextOptimizationStarted => 'Optimizing conversation';

  @override
  String get chatContextOptimizationSkipped =>
      'No conversation optimization needed';

  @override
  String get chatContextOptimizationInterrupted =>
      'Conversation optimization stopped';

  @override
  String get chatContextOptimizationFailed =>
      'Conversation optimization failed';

  @override
  String get chatContextOptimizationCompleted => 'Conversation optimized';

  @override
  String get settingsThemeMode => 'App theme';

  @override
  String get settingsThemeModeDescription =>
      'Choose light, dark, or follow the system theme.';

  @override
  String get settingsThemeModeLight => 'Light';

  @override
  String get settingsThemeModeDark => 'Dark';

  @override
  String get settingsThemeModeZaiLight => 'Light';

  @override
  String get settingsThemeModeZaiDark => 'Default Dark';

  @override
  String get settingsThemeModeOled => 'OLED Black';

  @override
  String get settingsThemeModeMidnight => 'Midnight';

  @override
  String get settingsThemeModeGraphite => 'Graphite';

  @override
  String get settingsThemeModeNavy => 'Deep Navy';

  @override
  String get settingsThemeModeDim => 'Dim Dark';

  @override
  String get settingsAppearanceDarkVariants => 'Dark theme variant';

  @override
  String get settingsAppearanceDarkVariantsDescription =>
      'Choose a tailored dark appearance for your display and lighting conditions.';

  @override
  String get settingsThemeModeSystem => 'System';

  @override
  String get settingsAppearanceTitle => 'Appearance';

  @override
  String get settingsShortcutsSaveFailed =>
      'Failed to save shortcuts. Try again.';

  @override
  String get settingsShortcutsTitle => 'Keyboard Shortcuts';

  @override
  String get settingsShortcutsSearchPlaceholder => 'Search shortcuts';

  @override
  String get settingsShortcutsKeySearchAria => 'Search by key combination';

  @override
  String get settingsShortcutsKeySearchPlaceholder =>
      'Press a key combination to search…';

  @override
  String get settingsShortcutsKeySearchClearAria => 'Clear key search';

  @override
  String settingsShortcutsKeySearchEmpty(String keys) {
    return 'No command is bound to $keys';
  }

  @override
  String get settingsShortcutsSearchEmpty => 'No matching commands';

  @override
  String get settingsShortcutsResetAll => 'Reset all to defaults';

  @override
  String get settingsShortcutsResetAllConfirmTitle =>
      'Reset all shortcuts to defaults?';

  @override
  String get settingsShortcutsResetAllConfirmDescription =>
      'This clears all custom keybinding overrides and restores every command to its default binding.';

  @override
  String get settingsShortcutsColumnHeaderCommand => 'Command';

  @override
  String get settingsShortcutsColumnHeaderBinding => 'Keybinding';

  @override
  String get settingsShortcutsColumnHeaderActions => 'Actions';

  @override
  String get settingsShortcutsColumnHeaderScope => 'Scope';

  @override
  String get settingsShortcutsEmpty => 'This build has no keyboard shortcuts.';

  @override
  String get settingsShortcutsNotSet => 'Unassigned';

  @override
  String get settingsShortcutsDesktopOnly => 'Desktop only';

  @override
  String get settingsShortcutsScopeComposer => 'Composer';

  @override
  String get settingsShortcutsScopeGlobal => 'Global';

  @override
  String get settingsShortcutsRecording => 'Press new combination…';

  @override
  String get settingsShortcutsRecordingHint =>
      'Esc to cancel · Backspace to reset · press a new combo after a conflict';

  @override
  String get settingsShortcutsConflictReserved =>
      'This combination is reserved by the system';

  @override
  String settingsShortcutsConflictOccupied(String command) {
    return 'Already used by \"$command\"';
  }

  @override
  String settingsShortcutsClearConflict(String command) {
    return 'The default key is already used by \"$command\"; restoring it would create a conflict. Adjust that command first';
  }

  @override
  String get settingsShortcutsStealConfirm =>
      'Rebind anyway (current command loses it)';

  @override
  String get settingsShortcutsInvalidNoModifier =>
      'At least one modifier key is required (Ctrl / Cmd / Alt)';

  @override
  String get settingsShortcutsInvalidKey => 'Unsupported key';

  @override
  String settingsShortcutsRebindAria(String command) {
    return 'Rebind shortcut for \"$command\"';
  }

  @override
  String settingsShortcutsAddAria(String command) {
    return 'Add a binding for \"$command\"';
  }

  @override
  String settingsShortcutsRemoveBindingAria(String command) {
    return 'Remove this binding for \"$command\"';
  }

  @override
  String get settingsShortcutsDuplicateBinding =>
      'Already bound to this command';

  @override
  String settingsShortcutsClearAria(String command) {
    return 'Clear shortcut for \"$command\"';
  }

  @override
  String get settingsShortcutsCommandNewTask => 'New Task';

  @override
  String get settingsShortcutsCommandComposerSend => 'Send Message';

  @override
  String get settingsShortcutsCommandComposerInsertNewline =>
      'Insert Newline in Composer';

  @override
  String get settingsShortcutsCommandOpenWorkspace => 'Open Workspace';

  @override
  String get settingsShortcutsCommandCloseActiveContext =>
      'Close Current Context';

  @override
  String get settingsShortcutsCommandToggleSidebar => 'Toggle Sidebar';

  @override
  String get settingsShortcutsCommandSwitchTheme => 'Toggle Light/Dark Theme';

  @override
  String get settingsShortcutsCommandToggleSidePane => 'Toggle Side Pane';

  @override
  String get settingsShortcutsCommandToggleSidePaneFullView =>
      'Enter or Exit Full View';

  @override
  String get settingsShortcutsCommandToggleTerminal => 'Toggle Terminal';

  @override
  String get settingsShortcutsCommandPreviousConversation => 'Previous Task';

  @override
  String get settingsShortcutsCommandNextConversation => 'Next Task';

  @override
  String get settingsShortcutsCommandToggleInterfaceMode =>
      'Toggle coding/office mode';

  @override
  String get settingsShortcutsCommandOpenOnboarding => 'Toggle onboarding';

  @override
  String get settingsShortcutsCommandNavigateBack => 'Navigate Back';

  @override
  String get settingsShortcutsCommandNavigateForward => 'Navigate Forward';

  @override
  String get settingsShortcutsCommandOpenModelMenu => 'Open Model Menu';

  @override
  String get settingsShortcutsCommandCycleSessionMode => 'Cycle Session Mode';

  @override
  String get settingsShortcutsCommandCycleThoughtLevel => 'Cycle Thought Level';

  @override
  String get settingsShortcutsCommandFindInTask => 'Find in Task';

  @override
  String get settingsShortcutsCommandOpenCommandCenter => 'Open Command Center';

  @override
  String get settingsShortcutsCommandOpenSettings => 'Open Settings';

  @override
  String get settingsShortcutsCommandZoomIn => 'Zoom In';

  @override
  String get settingsShortcutsCommandZoomOut => 'Zoom Out';

  @override
  String get settingsShortcutsCommandResetZoom => 'Reset Zoom';

  @override
  String get settingsAppearanceInterfaceTitle => 'Interface Setting';

  @override
  String get settingsAppearanceInterfaceDescription =>
      'Choose the app theme and interface text size.';

  @override
  String get settingsAppearanceCodeTitle => 'Code settings';

  @override
  String get settingsAppearanceCodeDescription =>
      'Choose code themes, font size, and display options independently from the interface font size.';

  @override
  String get settingsUiFontSize => 'UI font size';

  @override
  String get settingsUiFontSizeDescription =>
      'Adjust interface text without changing icons or layout dimensions.';

  @override
  String get settingsSystemTitle => 'General';

  @override
  String get settingsSystemDescription =>
      'These preferences affect the current window experience.';

  @override
  String get settingsLocale => 'Language';

  @override
  String get settingsLocaleDescription =>
      'Choose the display language used by the application UI.';

  @override
  String get settingsTerminalProfile => 'Inherit system terminal profile';

  @override
  String get settingsTerminalProfileDescription =>
      'When launching the built-in terminal, inherit login shell environment, proxy, Kubernetes variables, and local terminal font when possible.';

  @override
  String get settingsTerminalFontFamily => 'Terminal font';

  @override
  String get settingsTerminalFontFamilyDescription =>
      'Leave blank to auto-detect system terminal settings; set a value to override the Reev terminal font.';

  @override
  String get settingsTerminalFontFamilyPlaceholder =>
      'Leave blank to inherit, e.g. MesloLGS NF, monospace';

  @override
  String get settingsIntegratedTerminalShell => 'Integrated terminal shell';

  @override
  String get settingsIntegratedTerminalShellDescription =>
      'Applies to new sessions only. On Windows, Bash uses this shell; Auto tries Git Bash, then cmd.exe.';

  @override
  String get settingsIntegratedTerminalShellAuto => 'Auto';

  @override
  String get settingsToolSearch => 'Tool search';

  @override
  String get settingsToolSearchDescription =>
      'Auto and Local both load tools on demand. Off sends the full tool catalog. Applies to new sessions and sessions restored after an app restart; active sessions keep their settings.';

  @override
  String get settingsToolSearchExperimentalNotice =>
      'Experimental feature. Using native mode with a model provider that does not fully support native ToolSearch may invalidate prompt caching and increase token usage.';

  @override
  String get settingsToolSearchAuto => 'Auto';

  @override
  String get settingsToolSearchLocal => 'Local';

  @override
  String get settingsToolSearchOff => 'Off';

  @override
  String get settingsNativeSearchEnhancements => 'Enhanced Find and Grep';

  @override
  String get settingsNativeSearchEnhancementsDescription =>
      'Use enhanced Find and Grep in new sessions and sessions restored after an app restart. Active sessions keep their current setting; Find remains unchanged on Windows.';

  @override
  String get settingsMemory => 'Memory';

  @override
  String get settingsMemoryWorkspaceMemory => 'Workspace Memory';

  @override
  String get settingsMemoryDescription =>
      'Save and reuse long-term context in workspaces. Applies to new sessions and may increase model requests and token costs.';

  @override
  String get settingsMemoryViewerDisabled =>
      'Enable Workspace Memory to view saved memories.';

  @override
  String get settingsMemoryViewerLocalOnly =>
      'Memory details are available only in the local desktop app. Open Memory settings there to view them.';

  @override
  String get settingsMemoryViewerTitle => 'Saved workspace memories';

  @override
  String get settingsMemoryViewerDescription =>
      'Browse memories saved by workspace on this device.';

  @override
  String get settingsMemoryViewerProjectsDescription =>
      'Select a project to view all of its saved memories.';

  @override
  String get settingsMemoryViewerRefresh => 'Refresh';

  @override
  String get settingsMemoryViewerLoading => 'Loading memories…';

  @override
  String get settingsMemoryViewerEmpty => 'No saved workspace memories';

  @override
  String get settingsMemoryViewerWorkspaces => 'Workspaces';

  @override
  String get settingsMemoryViewerFiles => 'Files';

  @override
  String get settingsMemoryViewerSearchPlaceholder => 'Search memory files…';

  @override
  String get settingsMemoryViewerSearchEmpty => 'No memory files found.';

  @override
  String get settingsMemoryViewerWorkspaceSearchPlaceholder =>
      'Search workspaces…';

  @override
  String get settingsMemoryViewerWorkspaceSearchEmpty => 'No workspaces found.';

  @override
  String get settingsMemoryViewerUpdatedJustNow => 'Just now';

  @override
  String settingsMemoryViewerUpdatedMinutesAgo(num count) {
    return '$count min ago';
  }

  @override
  String settingsMemoryViewerUpdatedToday(String time) {
    return 'Today $time';
  }

  @override
  String settingsMemoryViewerUpdatedYesterday(String time) {
    return 'Yesterday $time';
  }

  @override
  String settingsMemoryViewerUpdatedWeekday(String time, String weekday) {
    return '$weekday $time';
  }

  @override
  String settingsMemoryViewerUpdatedDate(String date, String time) {
    return '$date $time';
  }

  @override
  String settingsMemoryViewerUpdatedDateMonthDay(String day, String month) {
    return '$month/$day';
  }

  @override
  String settingsMemoryViewerUpdatedDateYearMonthDay(
      String day, String month, String year) {
    return '$year/$month/$day';
  }

  @override
  String get settingsMemoryViewerTree => 'Memory files';

  @override
  String get settingsMemoryViewerIndexMissing => 'MEMORY.md (not generated)';

  @override
  String get settingsMemoryViewerCollapse => 'Collapse memory items';

  @override
  String get settingsMemoryViewerExpand => 'Expand memory items';

  @override
  String get settingsMemoryViewerFileLoading => 'Loading file…';

  @override
  String get settingsMemoryViewerFileDeleted =>
      'This memory file has been deleted. Refresh the file list to update it.';

  @override
  String get settingsMemoryViewerFileTooLarge =>
      'This memory file exceeds the 5 MiB preview limit.';

  @override
  String get settingsMemoryViewerFileChanged =>
      'This memory file was updated while being read. Reopen it or refresh the file list.';

  @override
  String get settingsMemoryViewerNoSelection =>
      'Select a memory file to preview it.';

  @override
  String get settingsHttpProxy => 'HTTP Proxy';

  @override
  String get settingsHttpProxyDescription =>
      'Route model, MCP, command-tool, and app renderer egress traffic through this proxy; system environment variables are not read. Leave blank and that traffic connects directly, while the embedded browser follows your system proxy settings. Restart the app to take effect.';

  @override
  String get settingsHttpProxyPlaceholder =>
      'Blank means the embedded browser follows the system proxy, e.g. http://127.0.0.1:7890';

  @override
  String get settingsHttpProxyNoProxy => 'No proxy';

  @override
  String get settingsHttpProxyNoProxyDescription =>
      'Requests matching these hosts connect directly instead of using the HTTP proxy. Separate rules with commas. Restart the app to take effect.';

  @override
  String get settingsHttpProxyNoProxyPlaceholder =>
      'e.g. localhost,127.0.0.1,::1,.example.com,*.corp.com';

  @override
  String get settingsHttpProxyCaCertPath => 'Custom certificate';

  @override
  String get settingsHttpProxyCaCertPathDescription =>
      'Optional. Set a PEM root certificate path to inject it as NODE_EXTRA_CA_CERTS for models, MCP, and command tools, and to trust it in renderer certificate verification. Restart the app to take effect.';

  @override
  String get settingsHttpProxyCaCertPathPlaceholder =>
      'e.g. /Users/name/certs/root-ca.pem';

  @override
  String get settingsHttpProxySavedHint =>
      'Network proxy settings saved. Restart the app to take effect.';

  @override
  String get settingsDesktopChromiumHardwareAcceleration =>
      'Chrome hardware acceleration';

  @override
  String get settingsDesktopChromiumHardwareAccelerationDescription =>
      'Turn this off to work around blank windows, crashes, or rendering issues caused by some GPUs or drivers. Restart the app to take effect.';

  @override
  String get settingsDesktopChromiumHardwareAccelerationSavedHint =>
      'Chrome hardware acceleration setting saved. Restart the app to take effect.';

  @override
  String get settingsReceivePreviewUpdates => 'Receive preview updates early';

  @override
  String get settingsReceivePreviewUpdatesDescription =>
      'When enabled, you will get the earliest access to new features and improvements. When disabled, you will receive update pushes according to the regular release schedule.';

  @override
  String get settingsAutoDownloadAndInstallUpdates =>
      'Automatically download and install updates';

  @override
  String get settingsAutoDownloadAndInstallUpdatesDescription =>
      'When enabled, updates start downloading as soon as they are found. Restart still requires confirmation when tasks are running.';

  @override
  String get settingsNotification => 'Task notifications';

  @override
  String get settingsNotificationDescription =>
      'Send desktop notifications when a task completes, fails, or needs approval.';

  @override
  String get settingsNotificationSound => 'Notification sound';

  @override
  String get settingsNotificationSoundDescription =>
      'When notifications are enabled, you can mute the task notification sound separately.';

  @override
  String notificationTaskWithTitle(String title) {
    return 'Task: $title';
  }

  @override
  String get notificationTaskWaiting => 'Task waiting for your confirmation';

  @override
  String get notificationCompleted => 'Task completed';

  @override
  String get notificationCompletedBody => 'Task completed';

  @override
  String get notificationRunningTitle => 'REEV is running';

  @override
  String get notificationStopLabel => 'Stop';

  @override
  String get notificationChannelRun => 'Running';

  @override
  String get notificationChannelApproval => 'Approvals';

  @override
  String get notificationChannelDone => 'Completed';

  @override
  String get notificationError => 'Task error occurred';

  @override
  String get notificationPermissionRequired => 'Your confirmation is needed';

  @override
  String get notificationInputRequired => 'Your response is needed';

  @override
  String get notificationPlanApprovalRequired => 'Plan awaiting approval';

  @override
  String get notificationPlanApprovalBody => 'Review the plan to continue.';

  @override
  String notificationCommand(String command) {
    return 'Command: $command';
  }

  @override
  String get notificationDeniedHint =>
      'Notifications are turned off for this app. Turn them on in Android settings.';

  @override
  String get notificationOpenSettings => 'Open settings';

  @override
  String notificationFile(String paths) {
    return 'File: $paths';
  }

  @override
  String get settingsCloseToTrayOnWindows => 'Hide to tray when closing window';

  @override
  String get settingsCloseToTrayOnWindowsDescription =>
      'The close button and close-window shortcut hide the window, while Quit from the tray still exits the app. On by default on Windows; on Linux it depends on whether the desktop environment provides a system tray.';

  @override
  String get settingsCloseToTrayUnavailable =>
      'Your desktop environment has no system tray, so close-to-tray cannot be enabled.';

  @override
  String get settingsCloseToTrayGnomeHint =>
      'On GNOME, install an AppIndicator extension and restart the app to enable this.';

  @override
  String get settingsKeepAwakeWhileRunning => 'Keep computer running';

  @override
  String get settingsKeepAwakeWhileRunningDescription =>
      'Prevent the system from sleeping due to idle. You can still sleep manually or by closing the lid. Desktop only.';

  @override
  String get settingsMessageStreamShowReasoning => 'Show reasoning';

  @override
  String get settingsMessageStreamShowReasoningDescription =>
      'Show full reasoning inside the message stream. When off, the first reasoning item in each turn remains visible.';

  @override
  String get settingsMessageStreamShowTodos => 'Show todos';

  @override
  String get settingsMessageStreamShowTodosDescription =>
      'Show Todo tool cards inside the message stream. ';

  @override
  String get settingsToolGroupingExplore => 'Group exploration tools';

  @override
  String get settingsToolGroupingExploreDescription =>
      'Group consecutive reads and searches into an Explore section.';

  @override
  String get settingsToolGroupingTerminal => 'Group terminal commands';

  @override
  String get settingsToolGroupingTerminalDescription =>
      'Group consecutive non-read-only shell commands into a Terminal section.';

  @override
  String get settingsToolGroupingChanges => 'Group file changes';

  @override
  String get settingsToolGroupingChangesDescription =>
      'Group consecutive Write, Edit, and ApplyPatch calls into a Changes section.';

  @override
  String get settingsZcodeInteractionBehavior => 'Interaction behavior';

  @override
  String get settingsZcodeInteractionBehaviorDescription =>
      'While Reev is running, add follow-up actions to the queue or guide them to run after the next tool call.';

  @override
  String get settingsZcodeInteractionBehaviorOptionQueue => 'Queue';

  @override
  String get settingsZcodeInteractionBehaviorOptionGuide => 'Guide';

  @override
  String get settingsAskUserQuestionAutoResolution =>
      'Automatically continue questions';

  @override
  String get settingsAskUserQuestionAutoResolutionDescription =>
      'When enabled, Agent questions automatically continue after 5 minutes without an answer. When disabled, current and future questions wait for your response.';

  @override
  String get settingsDynamicWorkflow => 'Dynamic workflows';

  @override
  String get settingsDynamicWorkflowDescription =>
      'Let the model orchestrate many subagents working in parallel, so it can take on complex tasks and deliver polished results.';

  @override
  String get settingsDynamicWorkflowOptionDisabled => 'Off';

  @override
  String get settingsDynamicWorkflowOptionDisabledDescription =>
      'Turn workflows off. The model cannot start new ones, and the Workflows tab leaves the Automations page. Workflows already in your conversations stay readable.';

  @override
  String get settingsDynamicWorkflowOptionOnDemand => 'On command';

  @override
  String get settingsDynamicWorkflowOptionOnDemandDescription =>
      'The model starts a workflow only when you type /workflow.';

  @override
  String get settingsDynamicWorkflowOptionAlwaysOn => 'Always on';

  @override
  String get settingsDynamicWorkflowOptionAlwaysOnDescription =>
      'You can type /workflow, and the model can also start a workflow on its own when your request calls for one.';

  @override
  String get settingsDynamicWorkflowDefaultTag => 'Default';

  @override
  String get settingsDynamicWorkflowSaveError =>
      'Could not save the dynamic workflow setting';

  @override
  String get settingsPerformanceMode => 'Performance mode';

  @override
  String get settingsPerformanceModeDescription =>
      'Simplify rendered output to improve performance.';

  @override
  String get settingsTaskAutoArchive => 'Auto-archive old sessions';

  @override
  String get settingsTaskAutoArchiveDescription =>
      'Periodically archive sessions whose last activity is older than the retention window; pinned and running sessions are never affected.';

  @override
  String get settingsTaskAutoArchiveDays => 'Archive retention';

  @override
  String get settingsTaskAutoArchiveDaysDescription =>
      'A session becomes eligible for auto-archive only after its last update is older than this window.';

  @override
  String get settingsTaskAutoArchiveDaysOption3 => 'Archive after 3 days';

  @override
  String get settingsTaskAutoArchiveDaysOption7 => 'Archive after 7 days';

  @override
  String get settingsTaskAutoArchiveDaysOption14 => 'Archive after 14 days';

  @override
  String get settingsTaskAutoArchiveDaysOption30 => 'Archive after 30 days';

  @override
  String get settingsTaskAutoDeleteDays => 'Delete archived sessions';

  @override
  String get settingsTaskAutoDeleteDaysDescription =>
      'Archiving happens first; an archived session is then removed from the list after this window. Never keeps every archived session.';

  @override
  String get settingsTaskAutoDeleteDaysOptionNever => 'Never';

  @override
  String get settingsTaskAutoDeleteDaysOption7 => 'Delete after 7 days';

  @override
  String get settingsTaskAutoDeleteDaysOption30 => 'Delete after 30 days';

  @override
  String get settingsTaskAutoDeleteDaysOption90 => 'Delete after 90 days';

  @override
  String get settingsTaskAutoDeleteDaysOption365 => 'Delete after 365 days';

  @override
  String get settingsDataBaseDir => 'Data storage path';

  @override
  String settingsDeveloperCredit(String name) {
    return '$name — developed by ahmed abdulrahman';
  }

  @override
  String get settingsDataBaseDirDescription =>
      'Root directory for app data (defaults to user home directory). Existing data will be copied to the new location. The .zcode/v2 suffix cannot be changed.';

  @override
  String get settingsDataBaseDirPlaceholder => 'Default: user home directory';

  @override
  String get settingsDataBaseDirBrowse => 'Choose folder';

  @override
  String get settingsDataBaseDirSave => 'Save';

  @override
  String get settingsDataBaseDirCopying =>
      'Copying data, please do not close the app...';

  @override
  String get settingsDataBaseDirCopyFailed =>
      'Data copy failed. Path was not changed.';

  @override
  String get settingsDataBaseDirForbiddenInstallDir =>
      'The data directory cannot be the Reev installation folder on Windows. Choose a folder outside the app install location.';

  @override
  String get settingsDataBaseDirRestartRequired =>
      'Data saved. Please restart the app to take effect.';

  @override
  String get settingsLocaleSystem => 'System default';

  @override
  String get settingsLocaleEnUS => 'English';

  @override
  String get sidebarSettingsSystemDefault => 'System default';

  @override
  String get sidebarSettingsLocaleEnUS => 'English';

  @override
  String get sidebarSettingsInterfaceZoom => 'Interface zoom';

  @override
  String get sidebarSettingsThemeLight => 'Light theme';

  @override
  String get sidebarSettingsThemeZaiLight => 'Light theme';

  @override
  String get sidebarSettingsThemeZaiDark => 'Dark theme';

  @override
  String get sidebarSettingsThemeDark => 'Dark theme';

  @override
  String get settingsMigrationTitle => 'Migration';

  @override
  String get settingsMigrationSectionTitle => 'Claude History Migration';

  @override
  String get settingsMigrationSectionDescription =>
      'Scan native Claude Code history on this machine, optionally filter by workspace and activity window, then import the selected sessions into their matching Reev task lists.';

  @override
  String get settingsMigrationBadgeLocalOnly => 'Local Claude records';

  @override
  String get settingsMigrationBadgeManualOnly => 'Manual only';

  @override
  String get settingsMigrationCurrentWorkspace => 'Current workspace';

  @override
  String get settingsMigrationCurrentWorkspaceDescription =>
      'This is only an optional filter. If you do not choose the current workspace, the scan covers all Claude records.';

  @override
  String get settingsMigrationWorkspaceEmpty =>
      'No active workspace on this page. You can still scan all records.';

  @override
  String get settingsMigrationSourceDirectory => 'Source directory';

  @override
  String get settingsMigrationSourceMissing =>
      'No Claude Code history was found on this device. REEV looks in ~/.claude/projects under the home directory.';

  @override
  String get settingsMigrationHostUnreachable =>
      'Migration needs the host on this device, and the app is not connected to it.';

  @override
  String get settingsMigrationNoticeTitle => 'How migration works';

  @override
  String get settingsMigrationNoticeDescription =>
      'Migration copies the native jsonl files and generates minimal task snapshots. Without a workspace filter, the scan covers all Claude records and imports each session back into its own source workspace.';

  @override
  String get settingsMigrationUnsupportedTitle =>
      'Migration is unavailable here';

  @override
  String get settingsMigrationUnsupportedDesktopOnly =>
      'Migration is currently available on desktop only.';

  @override
  String get settingsMigrationFiltersTitle => 'Filters';

  @override
  String get settingsMigrationFiltersDescription =>
      'Filter by workspace, recent activity, and result size, then manually fetch the candidate sessions.';

  @override
  String get settingsMigrationWorkspaceFilterLabel => 'Workspace filter';

  @override
  String get settingsMigrationWorkspaceFilterAll => 'All workspaces';

  @override
  String get settingsMigrationWorkspaceFilterCurrent =>
      'Current workspace only';

  @override
  String get settingsMigrationRangeLabel => 'Recent activity';

  @override
  String get settingsMigrationRange7d => 'Last 7 days';

  @override
  String get settingsMigrationRange30d => 'Last 30 days';

  @override
  String get settingsMigrationRange90d => 'Last 90 days';

  @override
  String get settingsMigrationRangeAll => 'All time';

  @override
  String get settingsMigrationLimitLabel => 'Max results';

  @override
  String settingsMigrationLimitHint(String max) {
    return 'This scan will return up to $max sessions.';
  }

  @override
  String get settingsMigrationScan => 'Scan sessions';

  @override
  String get settingsMigrationScanFailedTitle => 'Scan failed';

  @override
  String settingsMigrationScanFailedDescription(String error) {
    return 'Failed to read Claude native history: $error';
  }

  @override
  String get settingsMigrationCandidatesTitle => 'Candidates';

  @override
  String get settingsMigrationCandidatesDescription =>
      'Select one or more sessions to import. Each imported session is written back into the task list for its own workspace.';

  @override
  String settingsMigrationSelectedCount(num count) {
    return '$count selected';
  }

  @override
  String get settingsMigrationSelectAll => 'Select all';

  @override
  String get settingsMigrationClearSelection => 'Clear';

  @override
  String get settingsMigrationImportSelected => 'Import selected';

  @override
  String get settingsMigrationImportFailedTitle => 'Import failed';

  @override
  String settingsMigrationImportFailedDescription(String error) {
    return 'Migration failed: $error';
  }

  @override
  String get settingsMigrationResultTitle => 'Latest migration result';

  @override
  String settingsMigrationResultSummary(
      String failed, String imported, String skipped) {
    return 'Imported $imported, skipped $skipped, failed $failed.';
  }

  @override
  String get settingsMigrationEmptyTitle => 'No candidate sessions yet';

  @override
  String get settingsMigrationEmptyDescription =>
      'Adjust the filters, then click \'Scan sessions\' to load matching results.';

  @override
  String get settingsMigrationWorkspacePathLabel => 'Workspace';

  @override
  String settingsMigrationUpdatedAt(String time) {
    return 'Last active: $time';
  }

  @override
  String get settingsMigrationSkippedTitle => 'Skipped';

  @override
  String get settingsMigrationFailedTitle => 'Failures';

  @override
  String get settingsMigrationReasonSessionNotFoundOrWorkspaceMismatch =>
      'The source session was not found, or it no longer matches the current workspace filter.';

  @override
  String get settingsUsageTitle => 'Usage stats';

  @override
  String get settingsUsageTopSessionsTitle => 'Most expensive sessions';

  @override
  String get settingsUsageWhyLowCacheHit => 'Low cache hit rate';

  @override
  String get settingsUsageWhyRetryLoops => 'Retry or error loops';

  @override
  String get settingsUsageWhyLargePrompts => 'Very large prompts';

  @override
  String get settingsUsageRetentionNote =>
      'Raw records are kept for 90 days. Older days keep token and cost totals only.';

  @override
  String get settingsUsageDescription =>
      'Review rough activity and model usage aggregated from local sessions.';

  @override
  String get resourceManagerStorageSummaryTotal => 'Total used by Reev';

  @override
  String get resourceManagerStorageScanning => 'Calculating…';

  @override
  String resourceManagerStorageLastScanned(String time) {
    return 'Last calculated $time';
  }

  @override
  String get resourceManagerStorageIdle => 'Not calculated yet';

  @override
  String get resourceManagerStorageFailed => 'Calculation failed';

  @override
  String get resourceManagerStorageRescan => 'Recalculate';

  @override
  String get resourceManagerStorageDisk => 'Disk';

  @override
  String resourceManagerStorageDiskUsage(String used) {
    return 'Reev uses $used';
  }

  @override
  String resourceManagerStorageDiskFree(String free, num total) {
    return '$free free of $total';
  }

  @override
  String get resourceManagerStorageDiskUnknown => 'Disk capacity unavailable';

  @override
  String get resourceManagerStorageRoots => 'Data directories';

  @override
  String get resourceManagerStorageEstimate =>
      'Sizes are estimates; hard links and cloned files may be counted twice.';

  @override
  String get resourceManagerStorageReveal => 'Show in file manager';

  @override
  String get resourceManagerStorageDetailBack => 'Back';

  @override
  String get resourceManagerStorageClean => 'Clean';

  @override
  String get resourceManagerStorageCleaning => 'Cleaning…';

  @override
  String resourceManagerStorageCleanSuccess(num size) {
    return 'Freed $size';
  }

  @override
  String get resourceManagerStorageCleanNothing => 'Nothing to clean';

  @override
  String get resourceManagerStorageCleanFailed => 'Clean failed';

  @override
  String resourceManagerStorageConfirmTitle(String category) {
    return 'Clean \"$category\"?';
  }

  @override
  String resourceManagerStorageConfirmSize(num size) {
    return 'About $size will be deleted.';
  }

  @override
  String get resourceManagerStorageCategorySessionStore =>
      'Sessions & databases';

  @override
  String get resourceManagerStorageCategorySubagentTranscripts =>
      'Subagent transcripts';

  @override
  String get resourceManagerStorageCategoryToolOutputs =>
      'Tool outputs & temporary caches';

  @override
  String get resourceManagerStorageCategoryModelTrajectory =>
      'Model call trajectories';

  @override
  String get resourceManagerStorageCategoryDevTraces => 'Development traces';

  @override
  String get resourceManagerStorageCategoryLogs => 'Logs & crash reports';

  @override
  String get resourceManagerStorageCategoryBackups => 'Backups';

  @override
  String get resourceManagerStorageCategoryExports =>
      'Exports & feedback bundles';

  @override
  String get resourceManagerStorageCategoryRuntimes =>
      'Agent runtimes & plugins';

  @override
  String get resourceManagerStorageCategoryConfig =>
      'Settings, credentials & workspace';

  @override
  String get resourceManagerStorageCategoryOther => 'Other';

  @override
  String get resourceManagerStorageCategoryDescriptionSessionStore =>
      'Task index, session snapshots and checkpoints; cleaned by deleting or archiving tasks.';

  @override
  String get resourceManagerStorageCategoryDescriptionSubagentTranscripts =>
      'Full conversation records of subagent runs (transcript.jsonl), up to tens of MB each; sessions active in the last 24 hours are kept.';

  @override
  String get resourceManagerStorageCategoryDescriptionToolOutputs =>
      'Archived tool results, full command outputs, image caches and temporary files; not cleanable yet.';

  @override
  String get resourceManagerStorageCategoryDescriptionModelTrajectory =>
      'Full model request/response records used by the trajectory viewer.';

  @override
  String get resourceManagerStorageCategoryDescriptionDevTraces =>
      'Development protocol captures and retired diagnostics directories.';

  @override
  String get resourceManagerStorageCategoryDescriptionLogs =>
      'App and agent logs plus crash reports; today\'s files are kept.';

  @override
  String get resourceManagerStorageCategoryDescriptionBackups =>
      'Database and settings copies made before upgrades or migrations.';

  @override
  String get resourceManagerStorageCategoryDescriptionExports =>
      'Exported log bundles and feedback attachments.';

  @override
  String get resourceManagerStorageCategoryDescriptionRuntimes =>
      'Bundled agent runtimes, Computer Use components and plugins.';

  @override
  String get resourceManagerStorageCategoryDescriptionConfig =>
      'Settings, credentials, memories and default workspace files.';

  @override
  String get resourceManagerStorageCategoryDescriptionOther =>
      'Unclassified files and stale copies left after changing the data directory.';

  @override
  String get resourceManagerStorageConfirmDescriptionBackups =>
      'These copies allow recovery if an upgrade or migration goes wrong; deleting them cannot be undone.';

  @override
  String get settingsBrowserTitle => 'Browser Use';

  @override
  String get settingsBrowserControlTitle => 'Enable built-in browser control';

  @override
  String get settingsBrowserControlDescription =>
      'Enable the official Browser Use plugin so new sessions can access and control web pages in the built-in browser.';

  @override
  String get settingsBrowserControlEnabledToast =>
      'Built-in browser control enabled';

  @override
  String get settingsBrowserControlDisabledToast =>
      'Built-in browser control disabled';

  @override
  String get settingsBrowserSecuritySection => 'Security';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificates =>
      'Ignore certificate errors';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificatesDescription =>
      'When enabled, the built-in browser stops verifying HTTPS certificates. Affects the built-in browser only. Restart to take effect.';

  @override
  String get settingsEmbeddedBrowserAllowInsecureCertificatesSavedHint =>
      'Certificate setting saved. Restart the app to take effect.';

  @override
  String get settingsBrowserDataSection => 'Browser data';

  @override
  String get settingsBrowserDesktopOnly =>
      'Browser data can only be managed in the Reev desktop app.';

  @override
  String get settingsBrowserImportTitle => 'Import Chrome sign-in state';

  @override
  String get settingsBrowserImportDescription =>
      'Bring your Chrome sign-in state into the built-in browser once, so the AI can open sites you are already signed in to and work more smoothly.';

  @override
  String get settingsBrowserImportAction => 'Import browser data';

  @override
  String get settingsBrowserImportNotFound =>
      'No importable Chrome profile was found. Open Chrome and make sure the profile contains browsing data.';

  @override
  String get settingsBrowserImportAmbiguous =>
      'Multiple Chrome profiles were found, but the most recently used profile could not be determined. Open the profile you want to import and try again.';

  @override
  String get settingsBrowserImportExecutableNotFound =>
      'Chrome was not found. Install Chrome and try again.';

  @override
  String get settingsBrowserImportAccessDenied =>
      'Import canceled: access to Chrome Safe Storage in the macOS Keychain was not allowed. No Chrome data was imported.';

  @override
  String get settingsBrowserImportElevationRequired =>
      'Confirm administrator access before importing Chrome cookies protected by App-Bound encryption.';

  @override
  String get settingsBrowserImportElevationCancelled =>
      'Windows administrator access was canceled. No cookies were imported.';

  @override
  String get settingsBrowserImportHelperVerificationFailed =>
      'Reev could not verify its Windows secure import component. Reinstall or update Reev before importing cookies.';

  @override
  String get settingsBrowserImportAppBoundFailed =>
      'Windows could not unlock Chrome\'s App-Bound cookies. No cookies were imported.';

  @override
  String get settingsBrowserImportAdminConfirmTitle =>
      'Allow administrator access to import Chrome cookies?';

  @override
  String get settingsBrowserImportAdminConfirmDescription =>
      'Chrome protects cookies with App-Bound encryption on Windows. For this import only, Reev will request administrator access, start a temporary system service, and delete it immediately afterward. Chrome passwords are never read or imported.';

  @override
  String get settingsBrowserImportAdminConsent =>
      'I confirm administrator access for this cookie import only';

  @override
  String get settingsBrowserImportAdminConfirmAction =>
      'Continue and request access';

  @override
  String get settingsBrowserImportCookieProtected =>
      'Chrome cookies are protected by application-bound encryption and cannot be imported safely. No LocalStorage data was available to import.';

  @override
  String get settingsBrowserImportProfileLocked =>
      'The Chrome profile is in use and a consistent snapshot could not be created. Close Chrome and try again.';

  @override
  String get settingsBrowserImportLocalStorageFailed =>
      'The Chrome LocalStorage snapshot could not be read. Close Chrome and try again.';

  @override
  String get settingsBrowserImportFailed =>
      'Chrome browser data import failed.';

  @override
  String settingsBrowserImportSuccess(
      String cookies, String entries, String origins) {
    return 'Imported $cookies cookies and $entries LocalStorage entries from $origins sites.';
  }

  @override
  String settingsBrowserImportSuccessWithSkipped(
      String cookies, String entries, String origins, String skipped) {
    return 'Imported $cookies cookies and $entries LocalStorage entries from $origins sites; $skipped cookies were not imported.';
  }

  @override
  String settingsBrowserImportPartialCookieProtected(
      String cookies, String entries, String origins, String skipped) {
    return 'Imported $cookies cookies and $entries LocalStorage entries from $origins sites; $skipped cookies were protected by Chrome and were not imported.';
  }

  @override
  String settingsBrowserImportPartialAppBound(String entries, String origins) {
    return 'Imported $entries LocalStorage entries from $origins sites, but Windows App-Bound cookies were not imported.';
  }

  @override
  String settingsBrowserImportPartialLocalStorage(String cookies) {
    return 'Imported $cookies cookies, but some LocalStorage data was not imported. Closing Chrome before retrying may improve the result.';
  }

  @override
  String get settingsBrowserClearCacheTitle => 'Clear built-in browser cache';

  @override
  String get settingsBrowserClearCacheDescription =>
      'Clear HTTP cache, Cache Storage, and service workers while keeping cookies and local site data.';

  @override
  String get settingsBrowserClearCacheAction => 'Clear cache';

  @override
  String get settingsBrowserClearCacheSuccess =>
      'Built-in browser cache cleared';

  @override
  String get settingsBrowserClearAllTitle => 'Clear all browser data';

  @override
  String get settingsBrowserClearAllDescription =>
      'Delete cookies, site data, and cache from the built-in browser. This cannot be undone.';

  @override
  String get settingsBrowserClearAllAction => 'Clear all';

  @override
  String get settingsBrowserClearAllSuccess =>
      'All built-in browser data cleared';

  @override
  String get settingsBrowserClearFailed =>
      'Failed to clear built-in browser data.';

  @override
  String get settingsBrowserClearAllConfirmTitle =>
      'Clear all built-in browser data?';

  @override
  String get settingsBrowserClearAllConfirmDescription =>
      'This signs you out of sites in the built-in browser and deletes cookies, site data, and cache. This cannot be undone.';

  @override
  String get settingsBrowserClearAllConfirmAction => 'Clear data';

  @override
  String get settingsLightTheme => 'Light code theme';

  @override
  String get settingsLightThemeDescription =>
      'Highlighting theme used for code content in the light interface.';

  @override
  String get settingsDarkTheme => 'Dark code theme';

  @override
  String get settingsDarkThemeDescription =>
      'Highlighting theme used for code content in the dark interface.';

  @override
  String get settingsShowLineNumbers => 'Show line numbers';

  @override
  String get settingsShowLineNumbersDescription =>
      'Display line numbers in code and diff views.';

  @override
  String get settingsWrapLongLines => 'Wrap long lines';

  @override
  String get settingsWrapLongLinesDescription =>
      'Wrap long code lines automatically.';

  @override
  String get settingsFontSize => 'Code font size';

  @override
  String get settingsFontSizeDescription =>
      'Adjust the default font size for code blocks, file previews, and diff views.';

  @override
  String get settingsPreviewSectionTitle => 'Code preview';

  @override
  String get settingsPreviewLight => 'Light preview';

  @override
  String get settingsPreviewDark => 'Dark preview';

  @override
  String get settingsPreviewDescription =>
      'Preview the light and dark code themes together. The theme used by the current interface is marked as active.';

  @override
  String get settingsPreviewBadgeActive => 'Active';

  @override
  String get settingsPreviewBadgeLight => 'Light';

  @override
  String get settingsPreviewBadgeDark => 'Dark';

  @override
  String get settingsModelProviderTitle => 'Model settings';

  @override
  String get settingsMcpTitle => 'MCP Servers';

  @override
  String get settingsMcpDescription =>
      'Manage MCP server configurations used by Reev Agent.';

  @override
  String get settingsMcpCreateOpen => 'Add MCP server';

  @override
  String get settingsMcpImportOpen => 'Import MCP servers from external agents';

  @override
  String get settingsMcpImportAction => 'Import';

  @override
  String get settingsMcpEmptyTitle => 'No MCP servers yet';

  @override
  String get settingsMcpEmptyDescription =>
      'Add an MCP server to give the agent extra capabilities.';

  @override
  String get settingsMcpSearchPlaceholder => 'Search MCP servers…';

  @override
  String get settingsMcpGroupLocal => 'Configured MCP servers';

  @override
  String get settingsMcpGroupPlugin => 'Plugin MCP servers';

  @override
  String get settingsRemoteSyncOpen => 'Sync';

  @override
  String get settingsRemoteSyncPreflighting =>
      'Checking remote write access...';

  @override
  String settingsRemoteSyncPreflightTimeout(num seconds) {
    return 'Remote write check timed out after ${seconds}s. Check the remote connection and try again.';
  }

  @override
  String settingsRemoteSyncPreflightFailed(String error, String path) {
    return 'Remote target is not writable: $path. $error';
  }

  @override
  String get settingsMcpRemoteSyncOpen => 'Sync MCP';

  @override
  String get settingsMcpRemoteSyncTitle => 'Sync MCP servers to remote target';

  @override
  String get settingsMcpRemoteSyncWarningTitle =>
      'MCP data and environment availability';

  @override
  String get settingsMcpRemoteSyncWarningDescription =>
      'Sync copies local user MCP server configuration to the remote host. HTTP MCP URLs are copied, and filesystem MCP paths are rewritten for the selected remote workspace, but not all dependent data and system environment capabilities can be guaranteed. If an MCP server is unavailable because of the remote environment, permissions, or missing dependencies, install it or add the dependencies on the remote server.';

  @override
  String settingsMcpRemoteSyncTarget(String target) {
    return 'Target: $target';
  }

  @override
  String get settingsMcpRemoteSyncLoading => 'Loading local MCP servers...';

  @override
  String get settingsMcpRemoteSyncEmpty => 'No local user MCP servers found.';

  @override
  String get settingsMcpRemoteSyncFilteredEmpty =>
      'All local user MCP servers already exist on the remote host.';

  @override
  String get settingsMcpRemoteSyncShowExisting =>
      'Show existing remote MCP servers';

  @override
  String get settingsMcpRemoteSyncSelectAll => 'Select all';

  @override
  String get settingsMcpRemoteSyncStart => 'Sync selected';

  @override
  String get settingsMcpRemoteSyncSyncing => 'Syncing MCP servers...';

  @override
  String get settingsMcpRemoteSyncExisting => 'Already exists on remote';

  @override
  String get settingsMcpRemoteSyncSynced => 'Synced';

  @override
  String get settingsMcpRemoteSyncSkipped => 'Skipped';

  @override
  String get settingsMcpRemoteSyncFailed => 'Failed';

  @override
  String get settingsMcpRemoteSyncResultEmpty =>
      'No MCP sync results were returned.';

  @override
  String settingsMcpRemoteSyncSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsMcpRemoteSyncNoSelection =>
      'Select at least one missing MCP server.';

  @override
  String settingsPluginsRemoteContext(String target) {
    return 'Current remote workspace: $target';
  }

  @override
  String get settingsPluginsRemoteSyncOpen => 'Sync Plugin';

  @override
  String get settingsPluginsRemoteSyncTitle => 'Sync Plugins to remote target';

  @override
  String get settingsPluginsRemoteSyncWarningTitle =>
      'Remote execution reminder';

  @override
  String get settingsPluginsRemoteSyncWarningDescription =>
      'Synced plugins can load or run Skills, Commands, Hooks, and MCP servers in the remote environment. Marketplace plugins are reinstalled on the remote target and require remote access to their marketplace source.';

  @override
  String settingsPluginsRemoteSyncTarget(String target) {
    return 'Target: $target';
  }

  @override
  String get settingsPluginsRemoteSyncLoading => 'Loading local Plugins...';

  @override
  String get settingsPluginsRemoteSyncEmpty =>
      'No local plugins available for remote sync.';

  @override
  String get settingsPluginsRemoteSyncFilteredEmpty =>
      'All local plugins already exist on the remote host.';

  @override
  String get settingsPluginsRemoteSyncShowExisting =>
      'Show existing remote plugins';

  @override
  String get settingsPluginsRemoteSyncSelectAll => 'Select all';

  @override
  String get settingsPluginsRemoteSyncStart => 'Sync selected';

  @override
  String get settingsPluginsRemoteSyncSyncing => 'Syncing plugins...';

  @override
  String get settingsPluginsRemoteSyncQueued => 'Queued';

  @override
  String get settingsPluginsRemoteSyncExisting => 'Already exists on remote';

  @override
  String get settingsPluginsRemoteSyncSynced => 'Synced';

  @override
  String get settingsPluginsRemoteSyncSkipped => 'Skipped';

  @override
  String get settingsPluginsRemoteSyncFailed => 'Failed';

  @override
  String get settingsPluginsRemoteSyncStopped => 'Stopped';

  @override
  String get settingsPluginsRemoteSyncStop => 'Stop sync';

  @override
  String get settingsPluginsRemoteSyncLogTooltip => 'Sync log';

  @override
  String settingsPluginsRemoteSyncOptionsSummary(
      String manual, String syncable) {
    return 'Options: $syncable will be attempted; $manual require manual setup on remote';
  }

  @override
  String get settingsPluginsRemoteSyncResultEmpty =>
      'No plugin sync results were returned.';

  @override
  String settingsPluginsRemoteSyncSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsPluginsRemoteSyncNoSelection =>
      'Select at least one missing plugin.';

  @override
  String settingsMcpRemoteContext(String target) {
    return 'Current remote workspace: $target';
  }

  @override
  String get settingsMcpPluginActive => 'Built-in';

  @override
  String get settingsMcpPluginActiveDescription =>
      'This MCP server is provided by an enabled plugin and is managed by that plugin.';

  @override
  String get settingsMcpPluginConnecting => 'Connecting';

  @override
  String get settingsMcpPluginConnectingDescription =>
      'This plugin MCP server is connecting to its runtime.';

  @override
  String get settingsMcpPluginConnected => 'Connected';

  @override
  String get settingsMcpPluginConnectedDescription =>
      'This plugin MCP server is connected and available.';

  @override
  String get settingsMcpPluginDisconnected => 'Disconnected';

  @override
  String get settingsMcpPluginDisconnectedDescription =>
      'This plugin MCP server is loaded but not currently connected.';

  @override
  String get settingsMcpHostActive => 'Host built-in';

  @override
  String settingsMcpHostActiveDescription(String pluginName) {
    return 'Reev provides this MCP server for the $pluginName plugin. Its runtime identity is managed by the host.';
  }

  @override
  String get settingsMcpPluginDisabled => 'Plugin disabled';

  @override
  String get settingsMcpPluginDisabledDescription =>
      'This MCP server is built into a plugin. Enable the plugin to load it.';

  @override
  String get settingsMcpPluginUnavailable => 'Not loaded';

  @override
  String get settingsMcpPluginUnavailableDescription =>
      'This plugin declares the MCP server, but it is not currently loaded. Check plugin diagnostics.';

  @override
  String get settingsMcpPluginAuthorizationRequired => 'Authorization required';

  @override
  String get settingsMcpPluginAuthorizationRequiredDescription =>
      'Open authorization to finish connecting this plugin MCP server.';

  @override
  String get settingsMcpOauthOpenAuthorization => 'Open authorization';

  @override
  String get settingsMcpStatusOnlyUnsupported =>
      'This Reev Agent cannot refresh OAuth status. Upgrade or restart Reev, then reopen MCP settings to run a full refresh.';

  @override
  String settingsMcpRefreshFailed(String error) {
    return 'Failed to refresh MCP status: $error';
  }

  @override
  String get settingsMcpStatusConnectedReason => 'Connected and available.';

  @override
  String get settingsMcpStatusConnectingReason =>
      'Connecting to the MCP runtime.';

  @override
  String get settingsMcpStatusErrorReason =>
      'The MCP server failed to connect.';

  @override
  String get settingsMcpStatusDisconnectedReason =>
      'The MCP server is not connected.';

  @override
  String get settingsMcpStatusUnknownReason =>
      'The MCP server status is unavailable.';

  @override
  String get settingsMcpFailureConfigInvalid =>
      'The MCP configuration is invalid. Check the server settings.';

  @override
  String get settingsMcpFailureRuntimeUnavailable =>
      'The MCP runtime is unavailable. Check the plugin and local dependencies.';

  @override
  String get settingsMcpFailureProcessStartFailed =>
      'The MCP process failed to start.';

  @override
  String get settingsMcpFailureNetworkUnreachable =>
      'Unable to connect to the MCP server. Check the network, proxy, and server URL.';

  @override
  String get settingsMcpFailureConnectionTimeout =>
      'The MCP server connection timed out. Try again later.';

  @override
  String get settingsMcpFailureProtocolNegotiationFailed =>
      'MCP protocol negotiation failed. The server version may be incompatible. Try editing this server and switching Protocol version to Legacy compatibility.';

  @override
  String get settingsMcpFailureToolListFailed =>
      'Connected to the MCP server, but failed to retrieve its tool list.';

  @override
  String get settingsMcpFailureUnexpectedDisconnect =>
      'The MCP connection was closed unexpectedly.';

  @override
  String get settingsMcpFailureOauthAuthorizationFailed =>
      'MCP authorization was not completed or timed out. Authorize again.';

  @override
  String get settingsMcpFailureOfficialOriginUntrusted =>
      'The MCP server URL failed the security check. The connection was blocked.';

  @override
  String get settingsMcpFailureNotAuthenticated =>
      'You are not signed in. Sign in to Reev to use this MCP server.';

  @override
  String get settingsMcpFailureCodingPlanRequired =>
      'This account has no Coding Plan. Purchase or configure a Coding Plan to use this MCP server.';

  @override
  String get settingsMcpFailureServerNotFound =>
      'The MCP server was not found. Check the plugin or server configuration.';

  @override
  String get settingsMcpFailureServerUnavailable =>
      'The MCP service is temporarily unavailable. Try again later.';

  @override
  String get settingsMcpFailureRateLimited =>
      'Too many MCP requests. Try again later.';

  @override
  String get settingsMcpFailureServerInternalError =>
      'The MCP service encountered an internal error. Try again later.';

  @override
  String get settingsMcpFailureProtocolError =>
      'The MCP protocol request failed. The client and server may be incompatible.';

  @override
  String get settingsMcpFailureStatusUnavailable =>
      'Unable to retrieve MCP status. Refresh or restart the Agent.';

  @override
  String get settingsMcpFailureConnectionFailed =>
      'Failed to connect to the MCP server. Try again later.';

  @override
  String get settingsMcpFailureTechnicalDetails => 'Details';

  @override
  String settingsMcpDeleteConfirmTitle(String name) {
    return 'Delete MCP server \"$name\"?';
  }

  @override
  String get settingsMcpDeleteConfirmDescription =>
      'This action cannot be undone. The server configuration will be removed from the file.';

  @override
  String get settingsMcpDeleteConfirmAction => 'Delete server';

  @override
  String get settingsMcpFormBackToList => 'Back';

  @override
  String get settingsMcpFormCreateTitle => 'New MCP server';

  @override
  String get settingsMcpFormEditTitle => 'Edit MCP server';

  @override
  String get settingsMcpFormCreateDescription =>
      'Fill in the new MCP configuration, then save to return to the list.';

  @override
  String get settingsMcpFormEditDescription =>
      'Modify the current MCP configuration, then save to return to the list.';

  @override
  String get settingsMcpFormJsonParseError => 'JSON parsing failed';

  @override
  String get settingsMcpFormEnvOptional => 'Environment variables (optional)';

  @override
  String get settingsMcpFormHeadersOptional => 'Headers (optional)';

  @override
  String get settingsMcpFormModeForm => 'Form';

  @override
  String get settingsMcpFormFullConfig => 'Full configuration';

  @override
  String get settingsMcpFormPasteHintPrefix => 'You can paste';

  @override
  String get settingsMcpFormPasteHintMiddle => 'or';

  @override
  String get settingsMcpFormPasteHintSuffix => '.';

  @override
  String get settingsMcpFormName => 'Name';

  @override
  String get settingsMcpFormType => 'Type';

  @override
  String get settingsMcpFormTimeoutMs => 'Timeout MS';

  @override
  String get settingsMcpFormProtocolVersion => 'Protocol version';

  @override
  String get settingsMcpFormProtocolVersionAuto => 'Auto (recommended)';

  @override
  String get settingsMcpFormProtocolVersionLegacy => 'Legacy compatibility';

  @override
  String get settingsMcpFormProtocolVersionModern => 'v2';

  @override
  String get settingsMcpFormTypeStdio => 'stdio (local command)';

  @override
  String get settingsMcpFormTypeSse => 'SSE (Server-Sent Events)';

  @override
  String get settingsMcpFormCommand => 'Command';

  @override
  String get settingsMcpFormArgs => 'Arguments (space separated)';

  @override
  String get settingsMcpFormAdd => 'Add';

  @override
  String get settingsMcpServersImportOpen =>
      'Import MCP servers from external agents';

  @override
  String get settingsMcpServersImportTitle =>
      'Import external agent MCP servers';

  @override
  String get settingsMcpServersImportScanning =>
      'Scanning importable MCP servers...';

  @override
  String get settingsMcpServersImportEmpty =>
      'No importable MCP servers found. Check the external agent MCP config files and scan again.';

  @override
  String get settingsMcpServersImportScopeLabel => 'Scope';

  @override
  String get settingsMcpServersImportScopeGlobal => 'Global';

  @override
  String get settingsMcpServersImportScopeProject => 'Project';

  @override
  String get settingsMcpServersImportScopeEmpty =>
      'No MCP servers found in this scope.';

  @override
  String get settingsMcpServersImportSelectAll => 'Select all';

  @override
  String get settingsMcpServersImportClearAll => 'Clear all';

  @override
  String settingsMcpServersImportSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsMcpServersImportExpandSource => 'Show MCP servers';

  @override
  String get settingsMcpServersImportCollapseSource => 'Hide MCP servers';

  @override
  String get settingsMcpServersImportSelectSource =>
      'Select all MCP servers from this source';

  @override
  String get settingsMcpServersImportDeselectSource =>
      'Deselect all MCP servers from this source';

  @override
  String get settingsMcpServersImportSkipReasonSameNameExists =>
      'Server exists';

  @override
  String get settingsMcpServersImportStart => 'Import selected MCP servers';

  @override
  String get settingsMcpServersImportTargetLabel => 'Import target';

  @override
  String get settingsMcpServersImportTargetGlobal => 'Import to Global';

  @override
  String get settingsMcpServersImportTargetProject => 'Import to Project';

  @override
  String get settingsMcpServersImportImporting =>
      'Importing MCP servers into Reev';

  @override
  String get settingsMcpServersImportImported => 'Imported';

  @override
  String get settingsMcpServersImportSkipped => 'Skipped';

  @override
  String get settingsMcpServersImportFailed => 'Failed';

  @override
  String get settingsMcpServersImportResultList => 'MCP server results';

  @override
  String get settingsMcpServersImportResultEmpty =>
      'No MCP server results were returned.';

  @override
  String get settingsMcpServersImportFinish => 'Done';

  @override
  String get settingsScopeLabel => 'Scope';

  @override
  String get settingsScopeUser => 'User';

  @override
  String get settingsScopeWorkspace => 'Workspace';

  @override
  String get settingsScopeDefault => 'Default';

  @override
  String get settingsPluginsScopeInheritedUser => 'Inherits User default';

  @override
  String get settingsPluginsScopeUserDefault => 'User default';

  @override
  String get settingsPluginsScopeWorkspaceOverride => 'Workspace override';

  @override
  String get settingsPluginsScopeRestoreUserDefault => 'Restore User default';

  @override
  String settingsPluginsScopeRestored(String plugin) {
    return 'Restored $plugin to User default';
  }

  @override
  String get settingsPluginsScopeWorkspaceHint =>
      'Changes here affect only this workspace and override the User default.';

  @override
  String settingsPluginsToggleEnable(String plugin) {
    return 'Enable $plugin';
  }

  @override
  String settingsPluginsToggleDisable(String plugin) {
    return 'Disable $plugin';
  }

  @override
  String settingsPluginsTogglePending(String plugin) {
    return 'Updating $plugin...';
  }

  @override
  String settingsPluginsToggleEnabled(String plugin) {
    return 'Enabled $plugin';
  }

  @override
  String settingsPluginsToggleDisabled(String plugin) {
    return 'Disabled $plugin';
  }

  @override
  String settingsPluginsToggleWorkspaceEnabled(String plugin) {
    return 'Enabled $plugin in this workspace (overriding User default)';
  }

  @override
  String settingsPluginsToggleWorkspaceDisabled(String plugin) {
    return 'Disabled $plugin in this workspace (overriding User default)';
  }

  @override
  String settingsPluginsToggleFailed(String plugin) {
    return 'Couldn\'t update $plugin. Try again.';
  }

  @override
  String get settingsModelProviderDescription =>
      'Manage custom model providers. Once configured, they can be selected during chat.';

  @override
  String get settingsModelProviderAdd => 'Add provider';

  @override
  String get settingsModelProviderCreateCustomProvider =>
      'Create custom provider';

  @override
  String get settingsModelProviderTemplateCreateFailed =>
      'Failed to create provider: invalid personal provider configuration';

  @override
  String get settingsModelProviderTemplateCreateRetry => 'Retry';

  @override
  String get settingsModelProviderEdit => 'Edit';

  @override
  String get settingsModelProviderEditModel => 'Edit model settings';

  @override
  String get settingsModelProviderEditModelDescription =>
      'Edit the context window for this model.';

  @override
  String get settingsModelProviderDelete => 'Delete';

  @override
  String get settingsModelProviderSave => 'Save';

  @override
  String settingsModelProviderProviderSaveSuccess(String provider) {
    return '$provider saved';
  }

  @override
  String settingsModelProviderProviderSaving(String provider) {
    return 'Saving $provider';
  }

  @override
  String settingsModelProviderProviderSaveFailure(
      String error, String provider) {
    return 'Failed to save $provider: $error';
  }

  @override
  String settingsModelProviderModelSaving(String model, String provider) {
    return 'Saving $provider / $model';
  }

  @override
  String settingsModelProviderModelSaveSuccess(String model, String provider) {
    return '$provider / $model saved';
  }

  @override
  String settingsModelProviderModelDeleting(String model, String provider) {
    return 'Deleting $provider / $model';
  }

  @override
  String settingsModelProviderModelDeleteSuccess(
      String model, String provider) {
    return '$provider / $model deleted';
  }

  @override
  String settingsModelProviderModelDeleteFailure(
      String error, String model, String provider) {
    return 'Failed to delete $provider / $model: $error';
  }

  @override
  String settingsModelProviderModelSaveFailure(
      String error, String model, String provider) {
    return 'Failed to save $provider / $model: $error';
  }

  @override
  String get settingsModelProviderCancel => 'Cancel';

  @override
  String get settingsModelProviderName => 'Name';

  @override
  String get settingsModelProviderNamePlaceholder => 'e.g. Z.ai GLM';

  @override
  String get settingsModelProviderAddProviderTitle => 'Add model provider';

  @override
  String get settingsModelProviderAddProviderDescription =>
      'Configure a custom API endpoint and initial model.';

  @override
  String get settingsModelProviderAddFromCatalog => 'Provider catalog';

  @override
  String get settingsModelProviderAddPureCustom => 'Custom endpoint';

  @override
  String get settingsModelProviderCatalogProviderSelect => 'Select provider';

  @override
  String get settingsModelProviderCatalogProviderSearch => 'Search providers';

  @override
  String get settingsModelProviderCatalogProviderEmpty => 'No providers found';

  @override
  String get settingsModelProviderAddProviderAction => 'Add provider';

  @override
  String get settingsModelProviderEmptyState =>
      'No providers yet. Use Add provider to connect one.';

  @override
  String get settingsModelProviderTemplatePickerTitle => 'Add provider';

  @override
  String get settingsModelProviderTemplateGroupZhipu => 'Zhipu';

  @override
  String get settingsModelProviderTemplateGroupOther => 'Other';

  @override
  String get settingsModelProviderTemplatePickerBack =>
      'Back to provider details';

  @override
  String get settingsModelProviderAddProviderModelReminder =>
      'Add at least one model before adding the provider.';

  @override
  String get settingsModelProviderBaseUrl => 'Base URL';

  @override
  String get settingsModelProviderBaseUrlPlaceholder =>
      'https://api.example.com/v1';

  @override
  String settingsModelProviderReadOnlyField(String field) {
    return '$field (read only)';
  }

  @override
  String settingsModelProviderEndpointPath(String format) {
    return 'Endpoint path: $format';
  }

  @override
  String get settingsModelProviderApiFormat => 'API format';

  @override
  String get settingsModelProviderApiFormatChatCompletions =>
      'Chat completions (/v1/chat/completions)';

  @override
  String get settingsModelProviderApiFormatResponses =>
      'Responses (/responses)';

  @override
  String get settingsModelProviderApiFormatAnthropicMessages =>
      'Anthropic messages (/anthropic/v1/messages)';

  @override
  String get settingsModelProviderApiFormatShortChatCompletions => 'Chat';

  @override
  String get settingsModelProviderApiFormatShortResponses => 'Responses';

  @override
  String get settingsModelProviderApiFormatShortAnthropicMessages =>
      'Anthropic';

  @override
  String get settingsModelProviderApiFormatTitleChatCompletions =>
      'Chat completions';

  @override
  String get settingsModelProviderApiFormatTitleResponses => 'Responses';

  @override
  String get settingsModelProviderApiFormatTitleAnthropicMessages =>
      'Anthropic messages';

  @override
  String get settingsModelProviderApiFormatTitleGoogleLiveApi =>
      'Google Live API';

  @override
  String get settingsModelProviderAudioTranscription => 'Audio transcription';

  @override
  String get settingsModelProviderAudioTranscriptionHint =>
      'Transcribe spoken input to text. Off by default. Only used by Google Live API providers.';

  @override
  String get settingsModelProviderAnthropicEndpoint => 'Anthropic endpoint';

  @override
  String get settingsModelProviderAnthropicEndpointPlaceholder =>
      'e.g. https://api.anthropic.com';

  @override
  String get settingsModelProviderOpenaiEndpoint => 'OpenAI endpoint';

  @override
  String get settingsModelProviderOpenaiEndpointPlaceholder =>
      'e.g. https://api.openai.com/v1';

  @override
  String get settingsModelProviderGeminiEndpoint => 'Gemini endpoint';

  @override
  String get settingsModelProviderGeminiEndpointPlaceholder =>
      'e.g. https://generativelanguage.googleapis.com';

  @override
  String get settingsModelProviderEndpointNoMatch => 'No matching endpoint';

  @override
  String get settingsModelProviderDiscover => 'Discover models';

  @override
  String get settingsModelProviderDiscoveryTitle => 'Discover provider models';

  @override
  String get settingsModelProviderDiscoveryDescription =>
      'Load the model IDs exposed by this provider, select the ones to use, then add them.';

  @override
  String get settingsModelProviderDiscoverySearch => 'Search models';

  @override
  String get settingsModelProviderDiscoveryEmpty =>
      'Press Discover models to load the provider list.';

  @override
  String get settingsModelProviderDiscoveryAdd => 'Add selected';

  @override
  String get settingsModelProviderDiscoveryInputLabel => 'Input';

  @override
  String get settingsModelProviderDiscoveryOutputLabel => 'Output';

  @override
  String get settingsModelProviderDiscoveryContextLabel => 'Context';

  @override
  String get settingsModelProviderDiscoveryUnknown => 'Unknown';

  @override
  String get settingsModelProviderDiscoveryContextUnset => 'not reported';

  @override
  String get settingsModelProviderDiscoveryTest => 'Test';

  @override
  String get settingsModelProviderDiscoveryTesting => 'Testing';

  @override
  String get settingsModelProviderDiscoveryPassed => 'Passed';

  @override
  String get settingsModelProviderDiscoveryFailed => 'Failed';

  @override
  String get settingsModelProviderApiKey => 'API key';

  @override
  String get settingsModelProviderApiKeyPlaceholder => 'Enter API key';

  @override
  String get settingsModelProviderApiKeyDisabledHint =>
      'Set an API key to enable this provider.';

  @override
  String get settingsModelProviderGetApiKey => 'Get API key';

  @override
  String get settingsModelProviderViewUsage => 'View usage';

  @override
  String get settingsModelProviderUseSubscription => 'Use subscription';

  @override
  String get settingsModelProviderOr => 'or';

  @override
  String get settingsModelProviderConnectionMode => 'Connection mode';

  @override
  String get settingsModelProviderConnectionModeOauth => 'OAuth';

  @override
  String get settingsModelProviderConnectionModeCodingPlan => 'Individual Plan';

  @override
  String get settingsModelProviderConnectionModeStartPlan => 'Start Plan';

  @override
  String settingsModelProviderConnectionModeStartPlanCount(num count) {
    return 'Start Plan × $count';
  }

  @override
  String get settingsModelProviderConnectionModeSwitchToStartPlanPrefix =>
      'Switch to';

  @override
  String get settingsModelProviderConnectionModeTeamPlan => 'Team Plan';

  @override
  String get settingsModelProviderConnectionModeApiKeyBadge => 'API';

  @override
  String get settingsModelProviderConnectionModeUsageBasedApi =>
      'Usage-based API';

  @override
  String get settingsModelProviderConnectionModeCodingPlanBadge => 'Individual';

  @override
  String get settingsModelProviderConnectionModeStartPlanBadge => 'Free';

  @override
  String get settingsModelProviderConnectionModeTeamPlanBadge => 'Team';

  @override
  String get settingsModelProviderConnectionModeLoadFailed =>
      'Connection settings failed';

  @override
  String get settingsModelProviderConnectionModeNoAvailablePlan =>
      'No available plan';

  @override
  String get settingsModelProviderStartPlanLogin => 'Log in';

  @override
  String get settingsModelProviderStartPlanStatusLoginRequired =>
      'Log in to view and use your Start Plan';

  @override
  String get settingsModelProviderStartPlanStatusExpired =>
      'Start Plan expired';

  @override
  String get settingsModelProviderStartPlanStatusNoPlan =>
      'No available Start Plan';

  @override
  String get settingsModelProviderStartPlanStatusLoginExpired =>
      'Your login has expired. Please log in again.';

  @override
  String settingsModelProviderStartPlanTitle(String provider) {
    return '$provider - Coding Plan';
  }

  @override
  String get settingsModelProviderStartPlanMetaToday => 'Today';

  @override
  String get settingsModelProviderStartPlanMetaTomorrow => 'Tomorrow';

  @override
  String get settingsModelProviderStartPlanQuotaSectionTitle => 'Trial plan';

  @override
  String get settingsModelProviderStartPlanEligibleNewUser => 'New User';

  @override
  String get settingsModelProviderStartPlanPreviewUnitTokens => 'tokens';

  @override
  String settingsModelProviderStartPlanPreviewPeriodDaily(String unit) {
    return '$unit per day';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementSummaryDaily(
      String details) {
    return 'Daily quota · $details';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementSummaryGeneric(
      String details) {
    return 'Quota · $details';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementGroupSingle(
      String model, String quota) {
    return '$model $quota';
  }

  @override
  String settingsModelProviderStartPlanPreviewEntitlementGroupEach(
      String models, String quota) {
    return '$models $quota each';
  }

  @override
  String get settingsModelProviderStartPlanBalanceTitle => 'Today\'s balance';

  @override
  String settingsModelProviderStartPlanBalanceRemaining(String value) {
    return '$value tokens remaining';
  }

  @override
  String settingsModelProviderStartPlanBalanceUsed(String value) {
    return '$value used';
  }

  @override
  String get settingsModelProviderStartPlanHighlightTrialLabel =>
      'Trial period';

  @override
  String get settingsModelProviderStartPlanHighlightTrialValue =>
      '5 calendar days';

  @override
  String get settingsModelProviderStartPlanHighlightTrialDescription =>
      'Timing starts after signing in to Reev 3.x.';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaLabel => 'Daily quota';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaValue =>
      '3M tokens daily';

  @override
  String get settingsModelProviderStartPlanHighlightQuotaDescription =>
      'Platform GLM flagship models share a 3M token daily trial quota.';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringLabel => 'Metering';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringValue =>
      'After platform model use';

  @override
  String get settingsModelProviderStartPlanHighlightMeteringDescription =>
      'Metered only after using platform GLM flagship models.';

  @override
  String get settingsModelProviderStartPlanCompatibility =>
      'Supports BYOK and BYOA. Base URL, API format, and API Key are maintained by Reev automatically.';

  @override
  String settingsModelProviderCodingPlanTitle(String provider) {
    return '$provider - Coding Plan';
  }

  @override
  String get settingsModelProviderCodingPlanWebviewTitle => 'Upgrade Plan';

  @override
  String get settingsModelProviderCodingPlanWebviewAuthInjectFailed =>
      'Couldn\'t sign you into the plan page. Please retry.';

  @override
  String get settingsModelProviderCodingPlanWebviewRetry => 'Retry';

  @override
  String get settingsModelProviderCodingPlanWebviewLoadFailed =>
      'The plan page failed to load.';

  @override
  String get settingsModelProviderCodingPlanWebviewOpenWebsite =>
      'Buy on the official website';

  @override
  String get settingsModelProviderCodingPlanStatusLoginRequired =>
      'Not signed in';

  @override
  String get settingsModelProviderCodingPlanStatusDisconnected =>
      'Not connected';

  @override
  String get settingsModelProviderCodingPlanStatusChecking => 'Checking';

  @override
  String get settingsModelProviderCodingPlanStatusNotPurchased =>
      'Not subscribed, enabled after subscription';

  @override
  String get settingsModelProviderCodingPlanStatusPurchased => 'Subscribed';

  @override
  String get settingsModelProviderCodingPlanStatusUnavailable => 'Fetch failed';

  @override
  String get settingsModelProviderRemoteOAuthNotReady =>
      'OAuth sign-in cannot be started directly on a remote Source. Configure an API key or sync the signed-in account from the local Source.';

  @override
  String get settingsModelProviderCodingPlanStatusTeamExpired =>
      'Team plan expired. Contact your team administrator.';

  @override
  String get settingsModelProviderCodingPlanStatusTeamUnavailable =>
      'Team plan not assigned. Contact your team admin.';

  @override
  String get settingsModelProviderCodingPlanStatusUnsupported =>
      'Not supported yet';

  @override
  String get settingsModelProviderCodingPlanBigmodelUnregisteredHint =>
      'This BigModel account is not registered yet. Register first.';

  @override
  String get settingsModelProviderCodingPlanBigmodelRegisterAction =>
      'Register';

  @override
  String get settingsModelProviderCodingPlanDescriptionDisconnected =>
      'Connect to view Coding Plan entitlements.';

  @override
  String get settingsModelProviderCodingPlanDescriptionChecking =>
      'Checking Coding Plan entitlement with the current provider API key.';

  @override
  String get settingsModelProviderCodingPlanDescriptionNotPurchased =>
      'No active Coding Plan was found for the current API key or account.';

  @override
  String get settingsModelProviderCodingPlanDescriptionPurchased =>
      'Coding Plan is active and can be used by this provider.';

  @override
  String get settingsModelProviderCodingPlanDescriptionCredentialFailed =>
      'Failed to retrieve your plan. Please sign in again and retry.';

  @override
  String get settingsModelProviderCodingPlanDescriptionUnavailable =>
      'Could not verify Coding Plan entitlement. Connect again and retry.';

  @override
  String get settingsModelProviderCodingPlanDescriptionUnsupported =>
      'This provider does not support Coding Plan status checks yet.';

  @override
  String settingsModelProviderCodingPlanLogin(String provider) {
    return 'Sign in to $provider';
  }

  @override
  String settingsModelProviderCodingPlanConnect(String provider) {
    return 'Connect to $provider';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseLoginRequiredShort =>
      'Sign in to purchase';

  @override
  String get settingsModelProviderCodingPlanPurchaseConnectRequiredShort =>
      'Connect to purchase';

  @override
  String get settingsModelProviderCodingPlanDisconnect => 'Unlink';

  @override
  String get settingsModelProviderCodingPlanSubscribe => 'Subscribe';

  @override
  String get settingsModelProviderCodingPlanUpgrade => 'Upgrade';

  @override
  String get settingsModelProviderCodingPlanRenew => 'Renew';

  @override
  String get settingsModelProviderCodingPlanCurrentPlan => 'Current';

  @override
  String get settingsModelProviderCodingPlanPurchased => 'Purchased';

  @override
  String get settingsModelProviderCodingPlanStartPlanExpiredBadge => 'Expired';

  @override
  String get settingsModelProviderCodingPlanStartPlanExpiredAction => 'Ended';

  @override
  String get settingsModelProviderCodingPlanCancelUpgrade => 'Back';

  @override
  String get settingsModelProviderCodingPlanPurchaseTitle =>
      'Upgrade Coding Plan';

  @override
  String get settingsModelProviderCodingPlanPurchasePricingTitle => 'Pricing';

  @override
  String get settingsModelProviderCodingPlanPurchasePricingDescription =>
      'Find the perfect plan for you and kick-start your AI coding journey.';

  @override
  String get settingsModelProviderCodingPlanPurchaseMoreInfo => 'More Info';

  @override
  String get settingsModelProviderCodingPlanPurchaseBillingCycleTitle =>
      'Choose billing cycle';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentConfirmTitle =>
      'Confirm payment';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentTitle => 'Payment';

  @override
  String get settingsModelProviderCodingPlanPurchasePersonal => 'Individuals';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeam => 'Teams';

  @override
  String get settingsModelProviderCodingPlanPurchaseIndividualsSectionTitle =>
      'For Individuals';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamsSectionTitle =>
      'For Teams';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerStartPlanTitle =>
      'Start Plan';

  @override
  String
      get settingsModelProviderCodingPlanPurchaseBannerStartPlanDescription =>
          'Try platform GLM flagship model quota for free.';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerPersonalTitle =>
      'For Individuals';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerPersonalDescription =>
      'For individual developers with dedicated Coding Plan quota.';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTemporarilySoldOut =>
      'Temporarily sold out';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTeamTitle =>
      'For Teams';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTeamDescription =>
      'For team collaboration with seats and centralized billing.';

  @override
  String
      get settingsModelProviderCodingPlanPurchaseBannerTeamStandardDescription =>
          'For small teams that need shared quota and seat management.';

  @override
  String get settingsModelProviderCodingPlanPurchaseBannerTeamAdvancedDescription =>
      'For high-throughput engineering teams that need more quota and flexible seats.';

  @override
  String get settingsModelProviderCodingPlanPurchaseChoosePlan =>
      'Choose a plan';

  @override
  String get settingsModelProviderCodingPlanPurchaseChoosePlanDescription =>
      'Compare plan capacity first. Billing cycle and final payment are confirmed next.';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelectPlan => 'Select';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelect => 'Select';

  @override
  String get settingsModelProviderCodingPlanPurchaseSelected => 'Selected';

  @override
  String settingsModelProviderCodingPlanPurchaseFromPrice(String price) {
    return '$price+';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseFromPriceSuffix => '';

  @override
  String get settingsModelProviderCodingPlanPurchasePreviewLoading =>
      'Calculating payment amount';

  @override
  String get settingsModelProviderCodingPlanPurchasePreviewLoadingDescription =>
      'Please wait. Confirmation and payment use the same payment details.';

  @override
  String get settingsModelProviderCodingPlanPurchasePreviewUnavailableDescription =>
      'Payment amount is unavailable. Go back and choose the billing cycle again.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamTitle => 'Team plans';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamDescription =>
      'Seats, shared quota, and centralized billing are coming later.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamCardDescription =>
      'Shared quota, seat management, and centralized billing.';

  @override
  String get settingsModelProviderCodingPlanPurchaseComingSoon => 'Coming soon';

  @override
  String settingsModelProviderCodingPlanPurchaseChooseBillingCycle(
      String plan) {
    return 'Choose billing cycle for $plan';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseBillingCycleDescription =>
      'Prices and discounts are refreshed before payment. Final amount is confirmed in the payment step.';

  @override
  String get settingsModelProviderCodingPlanPurchaseContinueToPayment =>
      'Continue to payment';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryPlan => 'Plan';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryBillingCycle =>
      'Billing cycle';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryDueToday =>
      'Due today';

  @override
  String get settingsModelProviderCodingPlanPurchaseSummaryStatus => 'Status';

  @override
  String get settingsModelProviderCodingPlanPurchaseServicePeriod =>
      'Service period';

  @override
  String settingsModelProviderCodingPlanPurchaseDurationValue(
      num duration, String unit) {
    return '$duration $unit';
  }

  @override
  String settingsModelProviderCodingPlanPurchaseAutoRenewPeriod(String period) {
    return 'Auto-renews every $period';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyTitle =>
      'Renewal policy';

  @override
  String settingsModelProviderCodingPlanPurchaseRenewalPolicyCharge(
      String price, String unit) {
    return 'Your subscription renews automatically at $price$unit unless cancelled.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyPreview =>
      'Final discounts, credits, and payment amount are confirmed in the next payment preview.';

  @override
  String get settingsModelProviderCodingPlanPurchaseRenewalPolicyCancel =>
      'You can turn off auto-renewal from plan management before the next renewal.';

  @override
  String get settingsModelProviderCodingPlanPurchaseTermsAccepted =>
      'I understand and agree to the renewal policy and subscription terms.';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentPreparing =>
      'Preparing payment';

  @override
  String get settingsModelProviderCodingPlanPurchaseSecurityChecking =>
      'Waiting for security verification';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentPolling =>
      'Waiting for payment confirmation';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentStarted =>
      'Complete payment on this payment page';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentStartedDescription =>
      'Keep this panel open while the payment channel finishes. You can go back to the payment confirmation page before payment succeeds.';

  @override
  String get settingsModelProviderCodingPlanPurchasePaymentInProgress =>
      'Payment in progress';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessTitle =>
      'Payment successful';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessDescription =>
      'Your Coding Plan payment was successful. The provider status will refresh after you close this panel.';

  @override
  String get settingsModelProviderCodingPlanPurchaseSuccessRefreshingDescription =>
      'Your payment was successful. We are refreshing plan status; you can close this panel and the provider page will continue refreshing.';

  @override
  String get settingsModelProviderCodingPlanPurchaseStatusSyncing => 'Syncing';

  @override
  String get settingsModelProviderCodingPlanPurchaseStatusActive => 'Active';

  @override
  String get settingsModelProviderCodingPlanPurchaseRefreshNow => 'Refresh now';

  @override
  String get settingsModelProviderCodingPlanPurchaseDone => 'Done';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamMemberNoticeTitle =>
      'Assign members to your team plan';

  @override
  String get settingsModelProviderCodingPlanPurchaseTeamMemberNoticeDescription =>
      'Add yourself or other members on the BigModel team plan management page. Once assigned, the team quota will be available in Reev.';

  @override
  String get settingsModelProviderCodingPlanPurchaseManageTeamPlan =>
      'Manage team plan';

  @override
  String get settingsModelProviderCodingPlanManage => 'Manage';

  @override
  String get settingsModelProviderPlanCardCodingPlan => 'Coding Plan';

  @override
  String get settingsModelProviderPlanCardStartPlan => 'Start Plan';

  @override
  String get settingsModelProviderPlanCardUsageFiveHour => '5h usage';

  @override
  String get settingsModelProviderPlanCardUsageWeek => '1w usage';

  @override
  String get settingsModelProviderPlanCardUsageTotalTokens => 'Total tokens';

  @override
  String get settingsModelProviderCodingPlanRecheck => 'Recheck';

  @override
  String get settingsModelProviderCodingPlanCheckingPlans => 'Checking...';

  @override
  String get settingsModelProviderCodingPlanSwitchAccount => 'Switch account';

  @override
  String get settingsModelProviderCodingPlanUseApiKeyProvider => 'Use API key';

  @override
  String settingsModelProviderCodingPlanNextResetAt(String date) {
    return 'Quota resets $date';
  }

  @override
  String settingsModelProviderCodingPlanRenewsAt(String date) {
    return 'Renews $date';
  }

  @override
  String settingsModelProviderCodingPlanExpiresAt(String date) {
    return 'Expires $date';
  }

  @override
  String settingsModelProviderStartPlanPendingUntil(String date) {
    return 'Pending $date';
  }

  @override
  String get settingsModelProviderStartPlanRefreshEntitlement =>
      'Refresh access';

  @override
  String settingsModelProviderStartPlanExpiresAt(String date) {
    return 'Expires $date';
  }

  @override
  String get settingsModelProviderCodingPlanOpenApiKeyProvider =>
      'Open BigModel - API key';

  @override
  String get settingsModelProviderCodingPlanPlansTitle => 'Coding Plan';

  @override
  String get settingsModelProviderCodingPlanBillingDiscountInfoOpen =>
      'View 150% quota campaign details';

  @override
  String get settingsModelProviderCodingPlanAudiencePersonal => 'Individuals';

  @override
  String get settingsModelProviderCodingPlanAudienceEnterprise => 'Enterprise';

  @override
  String get settingsModelProviderCodingPlanPeriodMonthly => 'Monthly';

  @override
  String get settingsModelProviderCodingPlanPeriodQuarterly => 'Quarterly';

  @override
  String get settingsModelProviderCodingPlanPeriodYearly => 'Yearly';

  @override
  String get settingsModelProviderCodingPlanUnitUsdMonth => '/mo';

  @override
  String get settingsModelProviderCodingPlanUnitUsdQuarter => '/quarter';

  @override
  String get settingsModelProviderCodingPlanUnitUsdYear => '/year';

  @override
  String get settingsModelProviderCodingPlanUnitCnyMonth => '/month';

  @override
  String get settingsModelProviderCodingPlanUnitCnyQuarter => '/quarter';

  @override
  String get settingsModelProviderCodingPlanUnitCnyYear => '/year';

  @override
  String settingsModelProviderCodingPlanMonthlyEquivalent(String price) {
    return 'Equivalent to $price/month';
  }

  @override
  String get settingsModelProviderCodingPlanMonthlyFlexibleBilling =>
      'Flexible monthly billing';

  @override
  String get settingsModelProviderCodingPlanProviderFormDescription =>
      'These settings are maintained by Coding Plan. Use the API Key entry for manual keys.';

  @override
  String get settingsModelProviderCodingPlanRetry => 'Retry';

  @override
  String get settingsModelProviderCodingPlanViewPrices => 'View prices';

  @override
  String get settingsModelProviderCodingPlanProductsLoading =>
      'Loading Coding Plan';

  @override
  String settingsModelProviderCodingPlanProductsLoadingDescription(
      String provider) {
    return 'Fetching the latest plans and prices from $provider.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseAuthStateError =>
      'Failed to read your sign-in status. Please retry.';

  @override
  String get settingsModelProviderCodingPlanPurchaseAuthStateRetry =>
      'Retry sign-in status';

  @override
  String get settingsModelProviderCodingPlanProductsError =>
      'Could not load plans';

  @override
  String get settingsModelProviderCodingPlanProductsReconnectTitle =>
      'Connect to view plans';

  @override
  String get settingsModelProviderCodingPlanReconnectToViewPlans => 'Reconnect';

  @override
  String settingsModelProviderCodingPlanProductsLoginRequired(String provider) {
    return 'Reconnect your $provider account to refresh prices and available Coding Plan products.';
  }

  @override
  String get settingsModelProviderCodingPlanPurchaseLoginRequired =>
      'Reconnect your account and try again.';

  @override
  String get settingsModelProviderCodingPlanProductsEmpty =>
      'No plans available';

  @override
  String settingsModelProviderCodingPlanProductsEmptyDescription(
      String provider) {
    return '$provider did not return any purchasable Coding Plan products for this account.';
  }

  @override
  String get settingsModelProviderCodingPlanDynamicUnsupportedTitle =>
      'Dynamic plans are not available';

  @override
  String get settingsModelProviderCodingPlanDynamicUnsupportedDescription =>
      'In-app subscription is only connected for Z.ai / BigModel Coding Plan right now.';

  @override
  String get settingsModelProviderCodingPlanPriceUnavailable =>
      'Price unavailable';

  @override
  String get settingsModelProviderCodingPlanSystemBusy =>
      'The system is busy. Please try again later.';

  @override
  String get settingsModelProviderCodingPlanSubscriptionBusy =>
      'Subscription busy';

  @override
  String get settingsModelProviderCodingPlanSubscriptionBusyButton =>
      'System busy';

  @override
  String get settingsModelProviderCodingPlanPendingOrder =>
      'There is an unfinished order. Complete or cancel it before starting another purchase.';

  @override
  String get settingsModelProviderCodingPlanPaymentTimeout =>
      'Payment is still pending. Recheck your Coding Plan status after the payment page finishes.';

  @override
  String get settingsModelProviderCodingPlanZaiOverseasPaymentRequired =>
      'Z.ai overseas plans must be paid through PayPal or the official Z.ai payment page, not the Alipay signing flow.';

  @override
  String get settingsModelProviderCodingPlanPaypalSetupRequired =>
      'Authorize PayPal before continuing the payment.';

  @override
  String get settingsModelProviderCodingPlanPaypalApproveUrlMissing =>
      'PayPal did not return an approval link. Try again later.';

  @override
  String get settingsModelProviderCodingPlanPaypalUnsupported =>
      'PayPal is not supported for this account or region.';

  @override
  String get settingsModelProviderCodingPlanPaypalCancelled =>
      'PayPal authorization was cancelled. Choose PayPal again to retry.';

  @override
  String get settingsModelProviderCodingPlanPaypalSubscribeFailed =>
      'PayPal subscription could not be created. Confirm that PayPal authorization finished, then try again or pay by card.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationRequired =>
      'Complete the security verification before continuing the purchase.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationCancelled =>
      'Security verification was cancelled.';

  @override
  String get settingsModelProviderCodingPlanSecurityVerificationFailed =>
      'Security verification failed. Try again in a moment.';

  @override
  String get settingsModelProviderCodingPlanStartLoginEnable =>
      'Connect to enable';

  @override
  String get settingsModelProviderCodingPlanStartLoginTrial => 'Connect Z.ai';

  @override
  String get settingsModelProviderCodingPlanStartEnabled => 'Enabled';

  @override
  String get settingsModelProviderCodingPlanStartFreeBadge => 'Free';

  @override
  String get settingsModelProviderCodingPlanStartFreeEquityTitle =>
      'Start free plan';

  @override
  String get settingsModelProviderCodingPlanStartFreeEquityDetails =>
      'Basic coding capability is available after sign-in.';

  @override
  String settingsModelProviderCodingPlanPaymentDialogTitle(String product) {
    return '$product auto-renewal plan';
  }

  @override
  String get settingsModelProviderCodingPlanPaymentDialogClose =>
      'Close payment dialog';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogOriginalAmount =>
      'Plan price';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogDiscountActivity =>
      'Discount';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogCurrentPlanCredit =>
      'Current plan remaining value';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPayAmount =>
      'Amount due';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogDeductions =>
      'Deductions';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAlipayScan =>
      'Scan with Alipay to pay';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPolling =>
      'Waiting for payment confirmation';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrAlt =>
      'Payment QR code';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrLoading =>
      'Generating QR code';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrError =>
      'Could not generate the QR code. Try again.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogQrExpired =>
      'QR code expired';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRefreshQr =>
      'Refresh QR code';

  @override
  String settingsModelProviderCodingPlanPaymentDialogTipAutoRenew(
      String price) {
    return 'The subscription will auto-renew at $price/month.';
  }

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipDeduction =>
      'Deduction priority: credits first, then balance, then Alipay.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipPeriodic =>
      'The plan renews monthly until you cancel it according to the service terms.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancel =>
      'You can turn off auto-renewal at least 3 days before the renewal date from your plan overview.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancelPrefix =>
      'You can turn off auto-renewal at least 3 days before the renewal date from your ';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogPlanOverviewLink =>
      'plan overview';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogTipCancelSuffix => '.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRuleTitle =>
      'Account usage policy';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogRuleDescription =>
      'Use the subscribed account only within officially permitted product scopes. Do not lend, transfer, or provide it to third parties, and do not use it for improper or rule-breaking behavior. If violations are found, the platform may restrict or ban the account without refund.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreement =>
      'Payment means you agree to the service and subscription auto-renewal terms. Virtual products are not refundable after payment.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethod =>
      'Service method';

  @override
  String
      get settingsModelProviderCodingPlanEnterprisePurchaseMethodTooltipTitle =>
          'Service method details';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethodTooltipDescription =>
      '1. Monthly one-time purchase only supports 1, 3, 6, or 12 months. 12 months gets 10% off.\n2. Continuous subscription: auto-renewal deducts in this order: gift balance > balance > Alipay.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierLite => 'Lite';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierPro => 'Pro';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTierMax => 'Max';

  @override
  String get settingsModelProviderCodingPlanEnterpriseConfigTitle =>
      'Team plan configuration';

  @override
  String get settingsModelProviderCodingPlanEnterprisePackageType =>
      'Plan type';

  @override
  String get settingsModelProviderCodingPlanEnterprisePackageSeats =>
      'Plan seats';

  @override
  String get settingsModelProviderCodingPlanEnterpriseAutoRenewAuthorization =>
      'You authorize us to enable auto-renewal for you';

  @override
  String settingsModelProviderCodingPlanEnterpriseSeatMonthlyPrice(
      String price) {
    return '$price / seat / month';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseRefresh => 'Refresh';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSingleSeatPrice =>
      'single-seat price';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSingleSeatFrom =>
      'Single-seat pricing';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitPrice =>
      'Single-seat price';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeats => 'Seats';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatInputUnit => 'seats';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatsUnit => 'seats';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDuration => 'Duration';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitMonth => 'mo';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitQuarter =>
      'qtr';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationUnitYear => 'yr';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationInputUnitMonth =>
      'months';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationInputUnitYear =>
      'years';

  @override
  String get settingsModelProviderCodingPlanEnterpriseDurationDiscountOption =>
      '10% off';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCalculating =>
      'Calculating';

  @override
  String
      get settingsModelProviderCodingPlanEnterpriseProductsLoadingDescription =>
          'Loading team plan pricing from BigModel.';

  @override
  String
      get settingsModelProviderCodingPlanEnterpriseProductsEmptyDescription =>
          'No team plan products are currently available.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseProductsError =>
      'Could not load team plans';

  @override
  String get settingsModelProviderCodingPlanEnterpriseChoosePurchaseMethod =>
      'Service method';

  @override
  String get settingsModelProviderCodingPlanEnterprisePurchaseMethodDescription =>
      'You authorize us to enable auto-renewal for you. Select service method, seats, and one-time purchase duration before confirming payment.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseContinuousDescription =>
      'Auto-renews for the selected billing period.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseOneTimeDescription =>
      'One-time purchase for the selected duration.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitMonthly =>
      '/ seat / month';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitQuarterly =>
      '/ seat / quarter';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUnitYearly =>
      '/ seat / year';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitSeats =>
      'Seat-based team access';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitBilling =>
      'Centralized billing and payment';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBenefitQuota =>
      'Team coding quota';

  @override
  String get settingsModelProviderCodingPlanEnterpriseBalanceTitle =>
      'Balance deduction';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUseGiftBalance =>
      'Use gift balance';

  @override
  String get settingsModelProviderCodingPlanEnterpriseUseCashBalance =>
      'Use balance';

  @override
  String settingsModelProviderCodingPlanEnterpriseCurrentGiftBalance(
      num amount) {
    return 'Current gift balance $amount';
  }

  @override
  String settingsModelProviderCodingPlanEnterpriseCurrentCashBalance(
      num amount) {
    return 'Current account balance $amount';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseRecharge => 'Top up';

  @override
  String get settingsModelProviderCodingPlanEnterpriseGiftBalance =>
      'Gift balance';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCashBalance =>
      'Cash balance';

  @override
  String settingsModelProviderCodingPlanEnterpriseBalanceAvailable(num amount) {
    return 'Available $amount';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseGiftBalanceDeduction =>
      'Gift balance deduction';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCashBalanceDeduction =>
      'Cash balance deduction';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCalculateDescription =>
      'Payment amount will update after the order estimate is ready.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentNotesTitle =>
      'Payment notes';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentNotesDescription =>
      'Balance and gift deductions are estimated by BigModel. Continuous subscriptions must keep at least the required third-party payment amount.';

  @override
  String get settingsModelProviderCodingPlanEnterpriseAmountDetails =>
      'Amount details';

  @override
  String get settingsModelProviderCodingPlanEnterpriseSeatQuantity => 'Seats';

  @override
  String get settingsModelProviderCodingPlanEnterpriseOrderOriginalAmount =>
      'Original order amount';

  @override
  String settingsModelProviderCodingPlanEnterpriseOrderDiscount(
      String discount) {
    return '$discount discount';
  }

  @override
  String get settingsModelProviderCodingPlanEnterpriseTeamAgreementPrefix =>
      'I agree to the ';

  @override
  String get settingsModelProviderCodingPlanEnterpriseTeamAgreementLink =>
      'Team plan purchase agreement';

  @override
  String get settingsModelProviderCodingPlanEnterpriseCancel => 'Cancel';

  @override
  String get settingsModelProviderCodingPlanEnterpriseConfirmPay =>
      'Confirm and pay';

  @override
  String settingsModelProviderCodingPlanEnterpriseConfirmTitle(String product) {
    return 'Buy $product enterprise plan';
  }

  @override
  String settingsModelProviderCodingPlanEnterprisePaymentDialogTitle(
      String product) {
    return '$product enterprise plan payment';
  }

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentDialogTipTotal =>
      'The QR amount is the calculated total for seats and purchase duration.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentDialogTipDeduction =>
      'Balance and gift deductions follow the confirmed estimate on the payment confirmation page.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePaymentDialogTipComplete =>
      'After payment succeeds, enterprise pricing and Coding Plan entitlement will refresh automatically.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderTitle =>
      'You have an unpaid order';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderDescription =>
      'Continue with it? You can cancel this order and choose a new plan, or continue paying for the original order.';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderCancel =>
      'Cancel order';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderContinue =>
      'Continue payment';

  @override
  String get settingsModelProviderCodingPlanEnterprisePendingOrderProductMissing =>
      'The plan for this unpaid order was not found. Refresh plans and try again.';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentTitle(String product) {
    return '$product overseas payment';
  }

  @override
  String settingsModelProviderCodingPlanOverseasPaymentDescription(
      String price) {
    return 'Amount due: $price. Choose PayPal or continue on the official Z.ai payment page.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypal => 'PayPal';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalDescription =>
      'Open PayPal authorization, then return here to continue.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalAuthorize =>
      'Continue to PayPal';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPaypalContinue =>
      'I authorized PayPal, continue payment';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSelectPaymentMethod =>
          'Payment method';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardPayment =>
      'Credit card / debit card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentSavedCards =>
      'Saved cards';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRefreshCards =>
      'Refresh cards';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentDeleteCard =>
      'Delete card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardsLoading =>
      'Loading saved cards...';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentNoSavedCards =>
      'No saved cards yet.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAddCard =>
      'Add card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentChangeCard =>
      'Change card';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentCardExpires(
      String month, String year) {
    return 'Expires $month/$year';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardInformation =>
      'Card information';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentNameOnCard =>
      'Name on card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentBillingAddress =>
      'Billing address';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCountry => 'Country';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCountryRequired =>
      'Select a billing country or region.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAddressLine1 =>
      'Address line 1';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCity => 'City';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPostalCode =>
      'Postal code';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPayWithCard =>
      'Pay with card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentSaveCard =>
      'Save card';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentConfirm => 'Confirm';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountOriginalAmount =>
          'Original price';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountDiscountActivity =>
          'Discount';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAmountCurrentPlanCredit =>
          'Current plan credit';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAmountPayAmount =>
      'Amount due';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAmountDeductions =>
      'Deductions';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAddCardBeforeConfirm =>
          'Add a card before confirming.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentStripeNotReady =>
      'Stripe is still loading. Try again in a moment.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentCardElementMissing =>
      'Card input is not ready. Refresh and try again.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentStripe3dsFailed =>
      'Stripe 3DS verification failed.';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentStripePaymentMethodFailed =>
          'Stripe payment method failed.';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentStripePublishableKeyMissing =>
          'Stripe card entry is not configured in this build.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentClose =>
      'Maybe later';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalPolicyTitle =>
      'Renewal Policy';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyTitle =>
      'Account Usage Policy';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodMonth =>
      'month';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodQuarter =>
      'quarter';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPeriodYear => 'year';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodMonth =>
          'Monthly';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodQuarter =>
          'Quarterly';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRecurringPeriodYear =>
          'Yearly';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentRenewalCharge(
      String period, String price) {
    return '$price will be charged automatically per $period.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalChargeFallback =>
      'Future renewals will follow your selected subscription cycle. The actual renewal amount is subject to your renewal invoice.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalDeduction =>
      'Payments will be deducted first from bonus credits, then from your account balance, and finally via credit card.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalMinimum =>
      'Please note that a small minimum applies when charging your credit card. If the remaining amount is less, we will round up the deduction to meet this minimum.';

  @override
  String settingsModelProviderCodingPlanOverseasPaymentRenewalRecurring(
      String period) {
    return '$period charges will continue on a recurring basis until you cancel in accordance with our Terms of Service.';
  }

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentRenewalCancelPrefix =>
      'You may disable auto-renewal at least 1 day before the renewal date in your ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSubscriptionSettingLink =>
          'subscription setting';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentRenewalCancelSuffix =>
          '.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyPrefix =>
      'The GLM Coding Plan is strictly limited to use by the subscriber within ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentSupportedProductsLink =>
          'officially supported products';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyAfterSupportedProducts =>
      '. Any sharing, resale, transfer, or third-party access is strictly prohibited. Any improper, unauthorized, or policy-violating use may result in immediate account restriction or suspension with no refunds. Please comply with our ';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentTermsLink => 'Terms';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAccountPolicyBetween =>
          ' and ';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentPolicyLink =>
      'Policy';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAccountPolicySuffix =>
          '.';

  @override
  String get settingsModelProviderCodingPlanOverseasPaymentAuthorizationPrefix =>
      'You agree that Z.ai will charge your card the above amount now and on a recurring basis according to your subscription plan until you cancel in accordance with our ';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAuthorizationTermsLink =>
          'terms';

  @override
  String
      get settingsModelProviderCodingPlanOverseasPaymentAuthorizationSuffix =>
          '.';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementPrefix =>
      'Payment means you agree to the ';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogServiceAgreementLink =>
      'Service agreement';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementBetween =>
      ' and the ';

  @override
  String
      get settingsModelProviderCodingPlanPaymentDialogSubscriptionAgreementLink =>
          'Subscription and auto-renewal agreement';

  @override
  String get settingsModelProviderCodingPlanPaymentDialogAgreementSuffix =>
      '. Virtual products are not refundable after payment.';

  @override
  String get settingsModelProviderCodingPlanProductSoldOut => 'Sold out';

  @override
  String get settingsModelProviderCodingPlanProductForbidden =>
      'Unavailable for this account';

  @override
  String get settingsModelProviderCodingPlanProductUnavailable => 'Unavailable';

  @override
  String get settingsModelProviderCodingPlanProductSubscribeNow =>
      'Subscribe now';

  @override
  String get settingsModelProviderCodingPlanProductUnavailableTooltipPrefix =>
      'This plan is unavailable for purchase. ';

  @override
  String get settingsModelProviderCodingPlanProductUnavailableTooltipLink =>
      'view details';

  @override
  String get settingsModelProviderCodingPlanProductIncluded => 'Included';

  @override
  String get settingsModelProviderCodingPlanProductFirstPromo =>
      'First-time subscription discount';

  @override
  String settingsModelProviderCodingPlanProductDelay(String time) {
    return 'Effective $time';
  }

  @override
  String get settingsModelProviderCodingPlanZaiPlanLiteName => 'Lite';

  @override
  String get settingsModelProviderCodingPlanZaiPlanLiteSummary =>
      'Base usage limits';

  @override
  String get settingsModelProviderCodingPlanZaiPlanProName => 'Pro';

  @override
  String get settingsModelProviderCodingPlanZaiPlanProSummary =>
      'Everything in Lite, plus 5x Lite usage';

  @override
  String get settingsModelProviderCodingPlanZaiPlanMaxName => 'Max';

  @override
  String get settingsModelProviderCodingPlanZaiPlanMaxSummary =>
      'Everything in Pro, plus 20x Lite usage';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanLiteName => 'Lite';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanLiteSummary =>
      'Base usage quota';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanProName => 'Pro';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanProSummary =>
      '5x Lite usage quota + all Lite benefits';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanMaxName => 'Max';

  @override
  String get settingsModelProviderCodingPlanBigmodelPlanMaxSummary =>
      '20x Lite usage quota + all Pro benefits';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail0 =>
      'Base usage allowance';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail1 =>
      'Light iteration for small repos';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail2 =>
      'Latest models rolled out over time';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanLiteDetail3 =>
      '20+ coding tools';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail0 =>
      '5x Lite usage allowance';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail1 =>
      'Daily development for mid-sized repos';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail2 =>
      'Priority access to latest models';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanProDetail3 =>
      'Curated MCP tools';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail0 =>
      '20x Lite usage allowance';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail1 =>
      'Deep work on mid-to-large repos';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail2 =>
      'First access to latest models';

  @override
  String get settingsModelProviderCodingPlanBigmodelPurchasePlanMaxDetail3 =>
      'Peak-time resource priority';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail0 =>
      'Base usage included';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail1 =>
      'Small repo iteration';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail2 =>
      'Latest models over time';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanLiteDetail3 =>
      '20+ coding tools';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail0 =>
      '5x Lite usage';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail1 =>
      'Mid-sized repo development';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail2 =>
      'Priority model access';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanProDetail3 =>
      'Curated MCP tools';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail0 =>
      '20x Lite usage';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail1 =>
      'Mid-to-large repo work';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail2 =>
      'First model access';

  @override
  String get settingsModelProviderCodingPlanZaiPurchasePlanMaxDetail3 =>
      'Peak-time priority';

  @override
  String get settingsModelProviderEnabledStatus => 'Enabled';

  @override
  String get settingsModelProviderEnableModel => 'Enable';

  @override
  String get settingsModelProviderDisabledStatus => 'Disabled';

  @override
  String get settingsModelProviderUnavailableStatus => 'Not ready';

  @override
  String get settingsModelProviderReadyStatus => 'Ready';

  @override
  String get settingsModelProviderEnableProvider => 'Enable provider';

  @override
  String get settingsModelProviderDisableProvider => 'Disable provider';

  @override
  String get settingsModelProviderRenameProvider => 'Rename';

  @override
  String get settingsModelProviderEnableCurrentPlan => 'Enable current plan';

  @override
  String get settingsModelProviderEnableAction => 'Enable';

  @override
  String get settingsModelProviderDisableAction => 'Disable';

  @override
  String get settingsModelProviderRestoreDefaultAction => 'Restore default';

  @override
  String get settingsModelProviderFollowRecommendedConfig =>
      'Smart configuration';

  @override
  String get settingsModelProviderSmartConfigSignIn =>
      'Sign in to an account to use recommended values.';

  @override
  String get settingsModelProviderRestoreConfig => 'Restore';

  @override
  String get settingsModelProviderResetForm => 'Reset form';

  @override
  String settingsModelProviderFieldHelp(String field) {
    return 'About $field';
  }

  @override
  String get settingsModelProviderHelpContextWindow =>
      'The context capacity the model can process at once, in tokens. Reev uses this to manage context.\nDo not exceed the model\'s actual limit.';

  @override
  String get settingsModelProviderHelpMaxOutputTokens =>
      'The maximum number of tokens a single model request may generate.\nDo not exceed the model\'s actual limit.';

  @override
  String get settingsModelProviderHelpInputModalities =>
      'Set the content types the model can receive:\n\n- **Text**: Receives text content. Required.\n- **Images**: Receives image content.\n- **Video**: Receives video content.\n- **PDF**: Receives PDF documents directly.';

  @override
  String get settingsModelProviderHelpOutputModalities =>
      'The content type of the model\'s replies. Only text is currently supported.';

  @override
  String get settingsModelProviderHelpCapabilities =>
      '- **Structured output**: Supports JSON Schema constraints on output fields, types, and structure.\n- **Native web search**: Supports the model API\'s built-in web search capability.\n- **Mid-conversation system messages**: Supports inserting system instructions during a conversation.\n\nDo not enable capabilities the model does not support.';

  @override
  String get settingsModelProviderHelpReasoningLevelsOrdered =>
      'Set the reasoning levels available in chat. **They must be ordered from lowest to highest reasoning effort**.\nDo not configure reasoning levels the model does not support.';

  @override
  String get settingsModelProviderHelpReasoningLevelMapping =>
      'Use a CEL expression to map the current reasoning level, `reasoningLevel`, to model API request fields. The JSON object returned by the expression is merged into the outgoing request body.';

  @override
  String get settingsModelProviderHelpAdvanced =>
      '**MFJS tool schema**: Enables Moonshot Flavored JSON Schema compatibility, commonly used by Moonshot\'s Kimi model API. Enable only when the model API requires this format.';

  @override
  String get settingsModelProviderHelpFollowRecommendedConfig =>
      'Matches recommended configuration using the model ID, Base URL, and API format. Reev continually updates recommendations and automatically syncs them to you.\nWhen you manually change a setting, that setting becomes manually managed and stops following recommendation updates; other settings remain managed by smart configuration.';

  @override
  String get settingsModelProviderModelDefaultsLoaded =>
      'Smart configuration matched for this model';

  @override
  String get settingsModelProviderModelConfigIncomplete =>
      'Model configuration is incomplete';

  @override
  String get settingsModelProviderModels => 'Model list';

  @override
  String get settingsModelProviderModelsEmpty =>
      'No models are configured. Add a model to use it in chat.';

  @override
  String get settingsModelProviderAddModel => 'Add model';

  @override
  String get settingsModelProviderModelId => 'Model ID';

  @override
  String get settingsModelProviderModelDisplayName => 'Display name';

  @override
  String get settingsModelProviderModelApiFormatAnthropic =>
      'Anthropic messages';

  @override
  String get settingsModelProviderModelApiFormatOpenaiCompatible =>
      'OpenAI Compatible';

  @override
  String get settingsModelProviderModelApiFormatOpenaiResponses =>
      'OpenAI Responses';

  @override
  String get settingsModelProviderContextWindow => 'Context window';

  @override
  String get settingsModelProviderCapabilities => 'Model capabilities';

  @override
  String get settingsModelProviderSupportsToolCall => 'Tool calls';

  @override
  String get settingsModelProviderSupportsJsonSchemaOutput =>
      'Structured output';

  @override
  String get settingsModelProviderSupportsNativeWebSearch =>
      'Native web search';

  @override
  String get settingsModelProviderSupportsMidConversationSystem =>
      'Mid-conversation system messages';

  @override
  String get settingsModelProviderRequiresMfjsToolSchema => 'MFJS tool schema';

  @override
  String get settingsModelProviderOtherSettings => 'Other settings';

  @override
  String get settingsModelProviderReasoningLevelOptionSpecJson =>
      'Reasoning level option spec JSON';

  @override
  String get settingsModelProviderReasoningLevelsOrdered => 'Reasoning levels';

  @override
  String get chatModelReasoningLevelMissing =>
      'This model cannot run the selected reasoning level. Choose a level or another model.';

  @override
  String get chatModelReasoningLevelNotSupported =>
      'This model does not support reasoning levels. Choose another model.';

  @override
  String get settingsModelProviderReasoningLevelAdd => 'Add reasoning level';

  @override
  String get settingsModelProviderReasoningLevelMapping =>
      'Reasoning parameter mapping';

  @override
  String get settingsModelProviderReasoningLevelMappingHint =>
      'Example: {\"reasoning_effort\": reasoningLevel}';

  @override
  String get settingsModelProviderReasoningLevelDelete =>
      'Delete reasoning level';

  @override
  String get settingsModelProviderModelMetadataInvalidReasoningLevelValues =>
      'Reasoning levels cannot be empty or duplicated';

  @override
  String get settingsModelProviderModelMetadataInvalidReasoningLevelMap =>
      'Reasoning parameter mapping is invalid';

  @override
  String settingsModelProviderContextWindowBadgeLabel(String value) {
    return 'Context window: $value';
  }

  @override
  String get modelCapabilityVision => 'Vision';

  @override
  String get settingsModelProviderAdvanced => 'Advanced settings';

  @override
  String get settingsModelProviderAdvancedConfig => 'Advanced settings';

  @override
  String get settingsModelProviderReasoning => 'Reasoning settings';

  @override
  String get settingsHooksAdvanced => 'Advanced';

  @override
  String get settingsModelProviderMaxOutputTokens => 'Max output tokens';

  @override
  String get settingsModelProviderInputModalities => 'Input types';

  @override
  String get settingsModelProviderOutputModalities => 'Output types';

  @override
  String get settingsModelProviderModalityText => 'Text';

  @override
  String get settingsModelProviderModalityImage => 'Image';

  @override
  String get settingsModelProviderModalityVideo => 'Video';

  @override
  String get settingsModelProviderModalityAudio => 'Audio';

  @override
  String get settingsModelProviderModalityPdf => 'PDF';

  @override
  String get settingsModelProviderModelMetadataInvalidId =>
      'Model ID is required';

  @override
  String get settingsModelProviderModelMetadataInvalidKinds =>
      'Select at least one API format';

  @override
  String get settingsModelProviderModelMetadataInvalidContextWindow =>
      'Context window must be a positive integer';

  @override
  String get settingsModelProviderModelMetadataInvalidMaxOutputTokens =>
      'Max output tokens must be a positive integer';

  @override
  String get settingsModelProviderModelMetadataInvalidInputModalities =>
      'Text input type is required';

  @override
  String get settingsModelProviderNewProviderName => 'New provider';

  @override
  String get settingsModelProviderModelsPlaceholder =>
      'One model name per line';

  @override
  String get settingsModelProviderClaudeMapping => 'Claude model mapping';

  @override
  String get settingsModelProviderClaudeMappingDescription =>
      'Choose a matching model for each Claude model slot';

  @override
  String get settingsModelProviderSlotHaiku => 'Haiku (light tasks)';

  @override
  String get settingsModelProviderSlotSonnet => 'Sonnet (general tasks)';

  @override
  String get settingsModelProviderSlotOpus => 'Opus (complex tasks)';

  @override
  String get settingsModelProviderSlotReasoning =>
      'Reasoning (reasoning tasks)';

  @override
  String get settingsModelProviderMappingNotSet => 'Not set';

  @override
  String get settingsModelProviderPresetTitle => 'Providers';

  @override
  String get settingsUsageSectionTitle => 'Usage stats';

  @override
  String get settingsUsageSectionDescription =>
      'Built from local app session history.';

  @override
  String get settingsUsageSectionDescriptionRemote =>
      'Synced from the selected provider monitor API for real token and tool usage.';

  @override
  String get settingsUsageCalls => 'Calls';

  @override
  String get usageErrorEntitlementCredential =>
      'No Coding Plan entitlement was found. Reconnect the Coding Plan account or confirm that the account has an active plan.';

  @override
  String get usageErrorEntitlementGeneric =>
      'Unable to load Coding Plan entitlement. Try again later or check the provider configuration.';

  @override
  String codingPlanQuotaResetCountdownDaysHours(num days, String hours) {
    return '${days}d ${hours}h';
  }

  @override
  String codingPlanQuotaResetCountdownDaysOnly(num days) {
    return '${days}d';
  }

  @override
  String codingPlanQuotaResetCountdownHoursMinutes(String hours, num minutes) {
    return '${hours}h ${minutes}m';
  }

  @override
  String codingPlanQuotaResetCountdownHoursOnly(String hours) {
    return '${hours}h';
  }

  @override
  String codingPlanQuotaResetCountdownMinutesSeconds(num minutes, num seconds) {
    return '${minutes}m ${seconds}s';
  }

  @override
  String get codingPlanQuotaResetDialogTitle => 'Resettable quota';

  @override
  String get codingPlanQuotaResetDialogRemaining => 'Remaining quota';

  @override
  String get codingPlanQuotaResetDialogResettable => 'Available resets';

  @override
  String get codingPlanQuotaResetDialogFiveHour => '5-hour quota reset';

  @override
  String get codingPlanQuotaResetDialogWeek => 'Weekly quota reset';

  @override
  String codingPlanQuotaResetDialogExpiresIn(String time) {
    return 'Expires in $time';
  }

  @override
  String codingPlanQuotaResetDialogExpiresInSoonest(String time) {
    return 'Soonest expires in $time';
  }

  @override
  String codingPlanQuotaResetDialogItemCount(num count) {
    return '×$count';
  }

  @override
  String codingPlanQuotaResetOpportunity(num count) {
    return '$count reset available';
  }

  @override
  String codingPlanQuotaResetExpiresIn(String time) {
    return 'Expires in $time';
  }

  @override
  String codingPlanQuotaResetContextReminderAvailable(num count) {
    return '$count reset available';
  }

  @override
  String get codingPlanQuotaResetContextReminderExpiresIn => 'Reset expires in';

  @override
  String get codingPlanQuotaResetContextReminderDismiss => 'Dismiss reminder';

  @override
  String get codingPlanQuotaResetReset => 'Reset';

  @override
  String get codingPlanQuotaResetResetAria => 'Reset 5-hour quota';

  @override
  String get codingPlanQuotaResetResetAriaWeek => 'Reset weekly quota';

  @override
  String get codingPlanQuotaResetSuccess => 'Reset successful';

  @override
  String get codingPlanQuotaResetFailed => 'Reset failed. Please try again.';

  @override
  String get codingPlanQuotaResetProcessing => 'Resetting 5-hour quota…';

  @override
  String get codingPlanQuotaResetProcessingWeek => 'Resetting weekly quota…';

  @override
  String get codingPlanQuotaResetDone => '5-hour quota reset';

  @override
  String get codingPlanQuotaResetDoneWeek => 'Weekly quota reset';

  @override
  String get codingPlanQuotaResetCompleted => 'Reset';

  @override
  String codingPlanQuotaResetCompletedAt(String time) {
    return 'Reset at $time';
  }

  @override
  String get settingsUsageTrendsTitle => 'Usage trends';

  @override
  String get sidebarUsageSummaryTitle => 'Last 30 days';

  @override
  String get sidebarUsagePlanTitle => 'Usage remaining';

  @override
  String get sidebarUsagePlanUpgrade => 'Upgrade';

  @override
  String get sidebarUsagePlanRenew => 'Renew';

  @override
  String get sidebarUsagePlanCodingPlanTitle => 'Coding Plan';

  @override
  String get sidebarUsagePlanAudienceIndividual => 'Individual';

  @override
  String get sidebarUsagePlanAudienceTeam => 'Team';

  @override
  String get sidebarUsagePlanOpen => 'More';

  @override
  String get sidebarUsagePlanLoading => 'Syncing...';

  @override
  String get sidebarUsagePlanUnavailable =>
      'No available entitlement data yet.';

  @override
  String get sidebarUsagePlanLoginRequired => 'Login to view plan usage.';

  @override
  String get sidebarUsagePlanNotConfigured =>
      'No connected Coding Plan account found.';

  @override
  String get sidebarUsagePlanNoPlanShort => 'No plan';

  @override
  String sidebarUsagePlanRemainingShort(String value) {
    return '$value left';
  }

  @override
  String sidebarUsagePlanPlanTypeValue(String plan) {
    return 'Plan: $plan';
  }

  @override
  String get sidebarUsagePlanTokensLimit => 'Token quota';

  @override
  String get sidebarUsagePlanTimeLimit => 'Time quota';

  @override
  String get sidebarUsagePlanOtherLimit => 'Quota';

  @override
  String sidebarUsagePlanPercentUsed(num percent) {
    return '$percent% used';
  }

  @override
  String get sidebarUsagePlanRemainingValue => 'Remaining';

  @override
  String get sidebarUsagePlanTotal => 'Total';

  @override
  String sidebarUsagePlanResetAt(String time) {
    return 'Resets $time';
  }

  @override
  String get sidebarUsagePlanModelUsage => 'Model usage';

  @override
  String get sidebarUsagePlanOpenStats => 'Usage stats';

  @override
  String get sidebarUsagePlanRefresh => 'Refresh quota';

  @override
  String get sidebarUsagePlanRefreshing => 'Updating quota';

  @override
  String get sidebarUsagePlanUpdateFailed => 'Possible network issue';

  @override
  String get sidebarUsagePlanUpdated => 'Quota updated';

  @override
  String get sidebarUsagePlanNoLimits => 'Quota details unavailable.';

  @override
  String get sidebarUsagePlanRemaining => 'Tool quota remaining';

  @override
  String get sidebarUsagePlanRealtime => 'Synced from quota api';

  @override
  String get sidebarUsagePlanHidden => 'Provider marked this balance as hidden';

  @override
  String get sidebarUsagePlanCurrentPlan => 'Plan level';

  @override
  String get sidebarUsagePlanNoPlan => 'No active Coding Plan';

  @override
  String get sidebarUsagePlanExpires => 'Resets';

  @override
  String get sidebarUsagePlanFiveHour => '5 hours';

  @override
  String get sidebarUsagePlanWeekly => 'Weekly';

  @override
  String get sidebarUsagePlanToolCalls => 'Tool calls';

  @override
  String get sidebarUsagePlanMcp => 'Reev MCP';

  @override
  String get sidebarUsagePlanZcodeMcp => 'Reev MCP';

  @override
  String get sidebarUsagePlanZcodeMcpDescription =>
      'Daily aggregate quota for Reev built-in plugin MCPs';

  @override
  String get chatPlanUsageTitle => 'Plan usage';

  @override
  String chatPlanUsageTitleWithPlan(String plan) {
    return '$plan Plan usage';
  }

  @override
  String get chatPlanUsageProviderFallback => 'Current provider';

  @override
  String get chatPlanUsageOpen => 'Details';

  @override
  String get chatPlanUsageNoPlan =>
      'No active Coding Plan was found for this account. Confirm that the connected account is subscribed.';

  @override
  String get chatPlanUsageContextWindow => 'Current context window';

  @override
  String chatPlanUsageContextDetail(num total, String used) {
    return '$used / $total';
  }

  @override
  String get chatPlanUsagePromptPool => '5-hour prompt pool';

  @override
  String chatPlanUsagePromptReset(String time) {
    return 'Resets $time';
  }

  @override
  String get chatPlanUsageWeeklyQuota => 'Weekly quota';

  @override
  String chatPlanUsageWeeklyReset(String time) {
    return 'Resets $time';
  }

  @override
  String get chatPlanUsageToolQuota => 'Monthly MCP / tool usage';

  @override
  String chatPlanUsageToolRemaining(String remaining, String time, num total) {
    return '$remaining / $total remaining · resets $time';
  }

  @override
  String chatPlanUsageToolUsed(String time, num total, String used) {
    return '$used / $total used · resets $time';
  }

  @override
  String get chatPlanUsageNoQuotaLimits =>
      'No Coding Plan quota was found. Confirm that the connected account has an active Coding Plan.';

  @override
  String get usageErrorChatPlanCredential =>
      'Unable to read plan quota. Reconnect the Coding Plan account or confirm that the account has an active plan.';

  @override
  String get usageErrorChatPlanGeneric =>
      'Unable to read plan quota. Try again later or check the provider configuration.';

  @override
  String get settingsUsageRangeAll => 'All time';

  @override
  String get settingsUsageRange7d => 'Last 7 days';

  @override
  String get settingsUsageRange30d => 'Last 30 days';

  @override
  String get settingsUsageAppUsageRangeTitle => 'Time range';

  @override
  String get settingsUsageHealthTitle => 'System health';

  @override
  String get settingsUsageHealthRange7d => 'Last 7 days';

  @override
  String get settingsUsageRefresh => 'Refresh';

  @override
  String get settingsUsageLoadingTitle => 'Computing usage';

  @override
  String get settingsUsageAppUsageLoadingDescription =>
      'Reading local app session history, so it can take a moment.';

  @override
  String settingsUsageLastRefreshTime(String time) {
    return 'Last refreshed: $time';
  }

  @override
  String get settingsUsageError =>
      'Unable to load usage stats. Try again later or check the network and provider configuration.';

  @override
  String get usageErrorStatsCredential =>
      'Unable to load usage stats. Reconnect the Coding Plan account or confirm that the account has an active plan.';

  @override
  String get usageErrorStatsGeneric =>
      'Unable to load usage stats. Try again later or check the network and provider configuration.';

  @override
  String get settingsUsageEmptyTitle => 'No usage data yet';

  @override
  String get settingsUsageEmptyDescription =>
      'No model calls have been recorded on this device yet.';

  @override
  String get settingsUsageEstimationHint =>
      'Estimated from local session history';

  @override
  String get settingsUsageTotalTokens => 'Token usage';

  @override
  String get settingsUsageTokenUnit => 'tokens';

  @override
  String get settingsUsageSessions => 'Sessions';

  @override
  String get settingsUsageMessages => 'Messages';

  @override
  String get settingsUsageActiveDays => 'Active days';

  @override
  String get settingsUsageFavoriteModel => 'Favorite model';

  @override
  String settingsUsageFavoriteModelShare(String share) {
    return '$share share';
  }

  @override
  String get settingsUsageLongestSession => 'Longest session';

  @override
  String get settingsUsageTotalUsageDuration => 'Total usage duration';

  @override
  String get settingsUsageActivityTitle => 'Activity';

  @override
  String get settingsUsageLifetimeTotalTokens => 'Total tokens';

  @override
  String get settingsUsageLifetimePeakTokens => 'Peak tokens';

  @override
  String get settingsUsageCurrentStreak => 'Current streak';

  @override
  String get settingsUsageLongestStreak => 'Longest streak';

  @override
  String get settingsUsageCacheHitRate => 'Cache hit rate';

  @override
  String get settingsUsagePeakHour => 'Peak hour';

  @override
  String settingsUsagePeakHourTokens(num tokens) {
    return '$tokens tokens';
  }

  @override
  String get settingsUsageUnknownModel => 'Unknown model';

  @override
  String get settingsUsageHeatmapTitle => 'Token activity';

  @override
  String settingsUsageHeatmapDescription(String day, num tokens) {
    return 'The busiest day was $day, with about $tokens tokens.';
  }

  @override
  String get settingsUsageHeatmapIntensity => 'Peak intensity';

  @override
  String get settingsUsageHeatmapLess => 'Less';

  @override
  String get settingsUsageHeatmapMore => 'More';

  @override
  String get settingsUsageHeatmapRangeDaily => 'Daily';

  @override
  String get settingsUsageHeatmapRangeWeekly => 'Weekly';

  @override
  String get settingsUsageHeatmapRangeCumulative => 'Cumulative';

  @override
  String get settingsUsageDailyChartTitle => 'Daily token trend chart';

  @override
  String get settingsUsageDailyChartPeak => 'Peak day';

  @override
  String get settingsUsageDailyChartMax => 'Max';

  @override
  String get settingsUsageModelChartTitle => 'Model usage';

  @override
  String get settingsUsageModelUsageTitle => 'Model usage';

  @override
  String get settingsUsageTokenTotal => 'Total token usage';

  @override
  String get settingsUsageTimesUnit => ' times';

  @override
  String settingsUsageModelChartDescription(String model, String share) {
    return '$model currently has the highest share at about $share.';
  }

  @override
  String get settingsUsageModelChartOther => 'Other models';

  @override
  String get settingsUsageModelChartInput => 'In';

  @override
  String get settingsUsageModelChartCachedInput => 'Cached';

  @override
  String get settingsUsageModelChartUncachedInput => 'Uncached';

  @override
  String get settingsUsageModelChartOutput => 'Out';

  @override
  String get settingsUsageModelChartRemoteTokens => 'From model-usage api';

  @override
  String get settingsUsageDurationDay => 'd';

  @override
  String get settingsUsageDurationHour => 'h';

  @override
  String get settingsUsageDurationMinute => 'm';

  @override
  String get settingsUsageDurationSecond => 's';

  @override
  String get settingsUsageDayLabelMon => 'Mon';

  @override
  String get settingsUsageDayLabelWed => 'Wed';

  @override
  String get settingsUsageDayLabelFri => 'Fri';

  @override
  String get settingsModelProviderPresetDescription =>
      'Built-in Z.ai and BigModel providers with OAuth-assisted configuration.';

  @override
  String get settingsModelProviderPresetEmpty =>
      'Not synced yet. Complete OAuth login first.';

  @override
  String get settingsModelProviderCustomTitle => 'Custom providers';

  @override
  String get settingsModelProviderRefresh => 'Refresh';

  @override
  String get settingsModelProviderReorderProvider => 'Drag to reorder provider';

  @override
  String get settingsModelProviderReorderModel => 'Drag to reorder model';

  @override
  String get settingsModelProviderEmpty => 'No custom model providers yet';

  @override
  String settingsModelProviderDeleteConfirm(String name) {
    return 'Delete \"$name\"?';
  }

  @override
  String settingsModelProviderDeleteConfirmTitle(String name) {
    return 'Delete provider \"$name\"?';
  }

  @override
  String get settingsModelProviderDeleteConfirmDescription =>
      'This removes the custom provider configuration. Related edits on the current settings page will not be restored automatically.';

  @override
  String get settingsModelProviderDeleteConfirmAction => 'Delete provider';

  @override
  String get settingsModelProviderRemoveKey => 'Remove key';

  @override
  String get settingsModelProviderTestConnection => 'Test connection';

  @override
  String get settingsModelProviderTestConnectionRunning =>
      'Testing connection…';

  @override
  String settingsModelProviderTestConnectionSuccess(String provider) {
    return 'Connected to $provider';
  }

  @override
  String settingsModelProviderTestConnectionFailed(
      String provider, String reason) {
    return 'Connection failed for $provider: $reason';
  }

  @override
  String get settingsModelProviderBaseUrlInvalid =>
      'Enter a full URL, like https://api.example.com/v1';

  @override
  String get settingsModelProviderTestModel => 'Test model';

  @override
  String get settingsModelProviderTestModelEnableProviderFirst =>
      'Enable the provider first';

  @override
  String get settingsModelProviderTestModelProviderUnavailable =>
      'This provider is currently unavailable for connectivity testing.';

  @override
  String get settingsModelProviderTestModelModelUnavailable =>
      'This model is currently unavailable for connectivity testing.';

  @override
  String settingsModelProviderTestModelConnectingWithIdentity(
      String model, String provider) {
    return 'Testing $provider / $model';
  }

  @override
  String settingsModelProviderTestModelSuccessWithIdentity(
      String model, String provider) {
    return '$provider / $model connected';
  }

  @override
  String get settingsModelProviderTestModelFailed => 'Connection failed';

  @override
  String settingsModelProviderTestModelFailedWithIdentity(
      String model, String provider, String reason) {
    return 'Failed to connect $provider / $model: $reason';
  }

  @override
  String get settingsModelProviderTestModelLocalWorkspaceUnavailable =>
      'A local workspace is unavailable for connectivity testing.';

  @override
  String get settingsModelProviderTestModelErrorAuth => 'Authentication failed';

  @override
  String get settingsModelProviderTestModelErrorModelNotFound =>
      'Model not found';

  @override
  String get settingsModelProviderTestModelErrorRateLimit => 'Rate limited';

  @override
  String get settingsModelProviderTestModelErrorNetwork => 'Network error';

  @override
  String get settingsModelProviderTestModelErrorServer => 'Server error';

  @override
  String get settingsModelProviderTestModelErrorUnknown => 'Test failed';

  @override
  String get settingsModelProviderTestModelErrorNoEndpoint =>
      'No endpoint configured';

  @override
  String get settingsSkillsTitle => 'Skills';

  @override
  String get settingsSkillsDescription =>
      'Manage workspace and user skills. Enabled skills can be referenced in chat with \$skill-name.';

  @override
  String get settingsSkillsSearchPlaceholder => 'Search skills...';

  @override
  String get settingsSkillsRefresh => 'Refresh';

  @override
  String get settingsSkillsRefreshing => 'Refreshing...';

  @override
  String settingsSkillsRemoteContext(String target) {
    return 'Current remote workspace: $target';
  }

  @override
  String get settingsSkillsEmpty => 'No skills found';

  @override
  String get settingsSkillsNoDescription => 'No description';

  @override
  String get settingsSkillsGroupLocal => 'Workspace and personal skills';

  @override
  String get settingsSkillsGroupPlugin => 'Plugin skills';

  @override
  String get settingsSkillsFilterLabel => 'Source filter';

  @override
  String get settingsSkillsFilterAll => 'All';

  @override
  String get settingsSkillsFilterEnabledLabel => 'Status filter';

  @override
  String get settingsResourceFilterLabel => 'Status filter';

  @override
  String get settingsResourceFilterAll => 'All';

  @override
  String get settingsResourceFilterEnabled => 'Enabled';

  @override
  String get settingsResourceFilterDisabled => 'Disabled';

  @override
  String get settingsSkillsAgentCommon => 'Common';

  @override
  String get settingsSkillsCopyToCommon => 'Copy to common';

  @override
  String get settingsSkillsRemoveFromCommon => 'Remove from common';

  @override
  String get settingsSkillsCopiedToCommon => 'Copied to common skills.';

  @override
  String get settingsSkillsRemovedFromCommon => 'Removed from common skills.';

  @override
  String get settingsSkillsCopyFailed => 'Failed to copy skill.';

  @override
  String get settingsSkillsRemoveFailed => 'Failed to remove skill.';

  @override
  String get settingsSkillsDeleteTitle => 'Delete skill';

  @override
  String settingsSkillsDeleteDescription(String name) {
    return 'Delete \"$name\"? This removes the skill folder from disk and cannot be undone.';
  }

  @override
  String get settingsSkillsAgentGlm => 'Reev Agent';

  @override
  String get settingsSkillsAgentUnknown => 'Unknown source';

  @override
  String get settingsSkillsCreateOpen => 'New skill';

  @override
  String get settingsSkillsCreateTaskCreateFailed =>
      'Could not create a new task for the selected agent. Check availability and try again.';

  @override
  String get settingsSkillsImportOpen => 'Import skills from external agents';

  @override
  String get settingsSkillsImportAction => 'Import';

  @override
  String get settingsSkillsImportTitle => 'Import external agent skills';

  @override
  String get settingsSkillsImportDescription =>
      'Scan reusable skills from Claude Code, Codex CLI, and OpenCode. Only missing skills are imported.';

  @override
  String get settingsSkillsImportScanning => 'Scanning importable skills...';

  @override
  String get settingsSkillsImportEmpty =>
      'No importable skills found. Check the external agent skills directories and scan again.';

  @override
  String get settingsSkillsImportScopeLabel => 'Scope';

  @override
  String get settingsSkillsImportScopeGlobal => 'Global';

  @override
  String get settingsSkillsImportScopeProject => 'Project';

  @override
  String get settingsSkillsImportScopeEmpty => 'No skills found in this scope.';

  @override
  String get settingsSkillsImportSelectAll => 'Select all';

  @override
  String get settingsSkillsImportClearAll => 'Clear all';

  @override
  String settingsSkillsImportSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsSkillsImportExpandSource => 'Show skills';

  @override
  String get settingsSkillsImportCollapseSource => 'Hide skills';

  @override
  String get settingsSkillsImportSelectSource =>
      'Select all skills from this source';

  @override
  String get settingsSkillsImportDeselectSource =>
      'Deselect all skills from this source';

  @override
  String get settingsSkillsImportSkillDetailsEmpty =>
      'No skill details available. Scan again after the app services refresh.';

  @override
  String get settingsSkillsImportImportable => 'Importable';

  @override
  String get settingsSkillsImportSkipReasonTargetExists => 'Directory exists';

  @override
  String get settingsSkillsImportSkipReasonSameNameExists => 'Name exists';

  @override
  String get settingsSkillsImportStart => 'Import selected skills';

  @override
  String get settingsSkillsImportTargetLabel => 'Import target';

  @override
  String get settingsSkillsImportTargetGlobal => 'Import to Global';

  @override
  String get settingsSkillsImportTargetProject => 'Import to Project';

  @override
  String get settingsSkillsImportModeLabel => 'Import mode';

  @override
  String get settingsSkillsImportModeHelp => 'Import mode help';

  @override
  String get settingsSkillsImportModeCopy => 'Copy';

  @override
  String get settingsSkillsImportModeSymlink => 'Symlink';

  @override
  String get settingsSkillsImportModeCopyDescription =>
      'Copy the full skill directory into Reev. Later changes in the external agent directory will not sync automatically.';

  @override
  String get settingsSkillsImportModeSymlinkDescription =>
      'Create a directory link to the external agent skill. Reev follows later source changes, but the skill depends on that source path remaining available.';

  @override
  String get settingsSkillsImportImporting => 'Importing skills into Reev';

  @override
  String get settingsSkillsImportImported => 'Imported';

  @override
  String get settingsSkillsImportSkipped => 'Skipped';

  @override
  String get settingsSkillsImportFailed => 'Failed';

  @override
  String get settingsSkillsImportResultList => 'Skill results';

  @override
  String get settingsSkillsImportResultEmpty =>
      'No skill results were returned.';

  @override
  String get settingsSkillsImportCompleteDescription =>
      'The skills list has been refreshed. Existing same-name skills were kept.';

  @override
  String get settingsSkillsImportFinish => 'Done';

  @override
  String get settingsSkillsRemoteSyncOpen => 'Sync Skill';

  @override
  String get settingsSkillsRemoteSyncTitle => 'Sync Skills to remote target';

  @override
  String get settingsSkillsRemoteSyncWarningTitle =>
      'Skill data and environment availability';

  @override
  String get settingsSkillsRemoteSyncWarningDescription =>
      'Sync migrates local user-level Skills to the remote host, but not all dependent data and system environment capabilities can be guaranteed. If a Skill is unavailable because of the remote environment, permissions, or missing dependencies, install it or add the dependencies on the remote server.';

  @override
  String settingsSkillsRemoteSyncTarget(String target) {
    return 'Target: $target';
  }

  @override
  String get settingsSkillsRemoteSyncLoading => 'Loading local Skills...';

  @override
  String get settingsSkillsRemoteSyncEmpty => 'No local user skills found.';

  @override
  String get settingsSkillsRemoteSyncFilteredEmpty =>
      'Only Skills that already exist on the remote are available. Enable \"Show existing remote skills\" to view them.';

  @override
  String get settingsSkillsRemoteSyncShowExisting =>
      'Show existing remote skills';

  @override
  String get settingsSkillsRemoteSyncSelectAll => 'Select all';

  @override
  String get settingsSkillsRemoteSyncClearAll => 'Clear all';

  @override
  String get settingsSkillsRemoteSyncStart => 'Sync selected';

  @override
  String get settingsSkillsRemoteSyncSyncing => 'Syncing skills...';

  @override
  String get settingsSkillsRemoteSyncExisting => 'Already exists on remote';

  @override
  String get settingsSkillsRemoteSyncExpandDescription => 'Show more';

  @override
  String get settingsSkillsRemoteSyncCollapseDescription => 'Show less';

  @override
  String get settingsSkillsRemoteSyncSynced => 'Synced';

  @override
  String get settingsSkillsRemoteSyncSkipped => 'Skipped';

  @override
  String get settingsSkillsRemoteSyncFailed => 'Failed';

  @override
  String get settingsSkillsRemoteSyncComplete => 'Skill sync complete.';

  @override
  String settingsSkillsRemoteSyncSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsSkillsRemoteSyncNoSelection =>
      'Select at least one missing skill.';

  @override
  String settingsSkillsRemoteSyncSizeLimitSelectedContent(
      String actualSize, String maxSize) {
    return 'Sync failed: the selected Skills contain about $actualSize of content, exceeding the $maxSize per-sync limit. Deselect some Skills and try again. Nothing was written to the remote host.';
  }

  @override
  String settingsSkillsRemoteSyncSizeLimitArchive(
      String actualSize, String maxSize) {
    return 'Sync failed: the generated sync archive is about $actualSize, exceeding the $maxSize per-sync limit. Deselect some Skills and try again. Nothing was written to the remote host.';
  }

  @override
  String settingsSkillsRemoteSyncSizeLimitExtractedContent(
      String actualSize, String maxSize) {
    return 'Sync failed: the extracted Skill content is about $actualSize, exceeding the $maxSize remote limit. Deselect some Skills and try again.';
  }

  @override
  String get settingsSkillsUserScopeDesktopOnly =>
      'User-level skills are available on desktop only in this phase.';

  @override
  String get settingsSkillsDetailDescription => 'Description';

  @override
  String get settingsSkillsDetailPath => 'File path';

  @override
  String get settingsSkillsDetailOpenPath => 'Open';

  @override
  String get settingsSkillsDetailScope => 'Scope';

  @override
  String get settingsSkillsDetailStatus => 'Status';

  @override
  String get settingsSkillsDetailVersion => 'Version';

  @override
  String get settingsSkillsDetailSlug => 'Slug';

  @override
  String get settingsSkillsDetailOwnerId => 'Owner ID';

  @override
  String get settingsSkillsDetailPublishedAt => 'Published at';

  @override
  String get settingsSkillsDetailEnabled => 'Enabled';

  @override
  String get settingsSkillsDetailDisabled => 'Disabled';

  @override
  String get settingsSkillsScopePersonal => 'Personal';

  @override
  String get settingsSkillsScopePlugin => 'Plugin';

  @override
  String get settingsSkillsScopeWorkspaceFallback => 'Project';

  @override
  String settingsSkillsDiagnosticsSummary(
      String errorCount, String warningCount) {
    return 'Skill diagnostics: $errorCount error(s), $warningCount warning(s)';
  }

  @override
  String get settingsSkillsDiagnosticsExpand => 'Expand diagnostics';

  @override
  String get settingsSkillsDiagnosticsCollapse => 'Collapse diagnostics';

  @override
  String get settingsSkillsDiagnosticsCodeSkillRootNotFound =>
      'Skill root directory not found';

  @override
  String get settingsSkillsDiagnosticsCodeSkillScanFailed =>
      'Failed to scan skill directory';

  @override
  String get settingsSkillsDiagnosticsCodeSkillReadFailed =>
      'Failed to read SKILL.md';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingFrontmatter =>
      'Missing YAML frontmatter';

  @override
  String get settingsSkillsDiagnosticsCodeSkillInvalidFrontmatter =>
      'Invalid frontmatter format';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingName =>
      'Frontmatter missing `name` field';

  @override
  String get settingsSkillsDiagnosticsCodeSkillInvalidName =>
      '`name` must be lowercase / digits / hyphens';

  @override
  String get settingsSkillsDiagnosticsCodeSkillMissingDescription =>
      'Frontmatter missing `description` field';

  @override
  String get settingsSkillsDiagnosticsCodeSkillDescriptionTooLong =>
      '`description` exceeds 1024 chars';

  @override
  String get settingsSkillsDiagnosticsCodeSkillUnknownFrontmatter =>
      'Unrecognized frontmatter key';

  @override
  String get settingsSkillsDiagnosticsCodeSkillDuplicateName =>
      'Duplicate skill name ignored';

  @override
  String get settingsSkillsDiagnosticsCodeSkillTooLarge =>
      'SKILL.md too large; content truncated';

  @override
  String get settingsSkillsDiagnosticsCodeSkillNotFound => 'Skill not found';

  @override
  String get settingsSubagentsTitle => 'Subagents';

  @override
  String get settingsSubagentsDescription =>
      'Manage user-level subagent Markdown files consumed by Reev Agent.';

  @override
  String get settingsSubagentsWorkspaceScopeUnsupported =>
      'Workspace-level creation or editing is unsupported';

  @override
  String get settingsSubagentsSearchPlaceholder => 'Search subagents...';

  @override
  String get settingsSubagentsEmpty => 'No subagents found';

  @override
  String get settingsSubagentsAddNew => 'New subagent';

  @override
  String get settingsSubagentsAddDescription =>
      'Fill in the subagent name, tools, and system prompt, then save to return to the list.';

  @override
  String get settingsSubagentsEdit => 'Edit subagent';

  @override
  String get settingsSubagentsEditDescription =>
      'Modify the subagent configuration, then save to return to the list.';

  @override
  String get settingsSubagentsBackToList => 'Back';

  @override
  String get settingsSubagentsOpenUserAgentsFolder =>
      'Open user subagents folder';

  @override
  String get settingsSubagentsNoDescription => 'No description';

  @override
  String get settingsSubagentsUserScopeDesktopOnly =>
      'User-level subagents are currently available on desktop only.';

  @override
  String get settingsSubagentsGroupUser => 'Installed';

  @override
  String get settingsSubagentsGroupPlugin => 'Plugin subagents';

  @override
  String get settingsSubagentsGroupPluginHint =>
      'Plugin profiles are loaded from enabled plugins; only the model and reasoning effort can be overridden here.';

  @override
  String get settingsSubagentsGroupBuiltIn => 'Built-in subagents';

  @override
  String get settingsSubagentsGroupBuiltInHint =>
      'Built-in profiles are runtime defaults and cannot be edited here.';

  @override
  String get settingsSubagentsScopeBuiltIn => 'Built-in';

  @override
  String get settingsSubagentsScopePlugin => 'Plugin';

  @override
  String get settingsSubagentsScopeWorkspace => 'Workspace';

  @override
  String get settingsSubagentsScopeLabel => 'Scope';

  @override
  String get settingsSubagentsFilterAll => 'All';

  @override
  String get settingsSubagentsFilterEnabled => 'Enabled';

  @override
  String get settingsSubagentsFilterDisabled => 'Disabled';

  @override
  String get settingsSubagentsTableName => 'Name';

  @override
  String get settingsSubagentsTableScope => 'Scope';

  @override
  String get settingsSubagentsTableModel => 'Model';

  @override
  String get settingsSubagentsTableTools => 'Tools';

  @override
  String get settingsSubagentsTableEnabled => 'Enabled';

  @override
  String get settingsSubagentsToolsInherit => 'Inherit tools';

  @override
  String get settingsSubagentsToolsAll => 'All tools';

  @override
  String settingsSubagentsToggleAria(String name) {
    return 'Toggle $name';
  }

  @override
  String get settingsSubagentsDeleteTitle => 'Delete subagent';

  @override
  String settingsSubagentsDeleteDescription(String name) {
    return 'Are you sure you want to delete the subagent \"$name\"? This action cannot be undone.';
  }

  @override
  String get settingsSubagentsFormDescription =>
      'Save writes a user-level Markdown profile into the same storage root used by the runtime.';

  @override
  String get settingsSubagentsFormNameLabel => 'Name';

  @override
  String get settingsSubagentsFormNamePlaceholder => 'code-reviewer';

  @override
  String get settingsSubagentsFormDescriptionLabel => 'Description';

  @override
  String get settingsSubagentsFormDescriptionPlaceholder =>
      'Short description shown to the model';

  @override
  String get settingsSubagentsFormModelLabel => 'Model';

  @override
  String get settingsSubagentsFormPermissionModeLabel => 'Permission mode';

  @override
  String get settingsSubagentsFormMaxTurnsLabel => 'Max turns';

  @override
  String get settingsSubagentsFormMaxTurnsPlaceholder => 'Inherit';

  @override
  String get settingsSubagentsFormColorLabel => 'Color';

  @override
  String get settingsSubagentsFormToolsLabel => 'Allowed tools';

  @override
  String get settingsSubagentsFormToolsInheritAll => 'Inherit all';

  @override
  String get settingsSubagentsFormToolsCardTitle =>
      'Control which tools this SubAgent can use.';

  @override
  String get settingsSubagentsFormToolsModeAll => 'Default all permissions';

  @override
  String get settingsSubagentsFormToolsModeCustom => 'Custom allowed tools';

  @override
  String get settingsSubagentsFormDisallowedToolsLabel => 'Disallowed tools';

  @override
  String get settingsSubagentsFormSkillsLabel => 'Skills';

  @override
  String get settingsSubagentsFormBackgroundLabel => 'Run in background';

  @override
  String get settingsSubagentsFormBackgroundDescription =>
      'Allow the subagent to run as a background task when requested by the model.';

  @override
  String get settingsSubagentsFormInjectAgentsMdLabel => 'Inject AGENTS.md';

  @override
  String get settingsSubagentsFormSystemPromptLabel => 'System prompt';

  @override
  String get settingsSubagentsFormSystemPromptPlaceholder =>
      'Describe this subagent\'s role and rules...';

  @override
  String settingsSubagentsFormValidationNameLength(String max, String min) {
    return 'Length must be between $min and $max';
  }

  @override
  String get settingsSubagentsFormValidationNameCharacters =>
      'Only letters, numbers, and hyphens allowed';

  @override
  String get settingsSubagentsFormValidationDescriptionRequired =>
      'Description is required';

  @override
  String get settingsSubagentsFormValidationPromptRequired =>
      'System prompt is required';

  @override
  String get settingsSubagentsFormValidationModelUnavailable =>
      'Select an available model before saving';

  @override
  String get settingsSubagentsFormValidationThoughtLevelUnavailable =>
      'Select a reasoning effort supported by this model';

  @override
  String get settingsSubagentsReasoningUnavailable =>
      'Reasoning effort unavailable';

  @override
  String get settingsSubagentsModelInherit => 'Inherit';

  @override
  String get settingsSubagentsModelDefaultMain => 'Inherit default';

  @override
  String get settingsSubagentsModelSelect => 'Select model';

  @override
  String get settingsSubagentsModelMain => 'Main';

  @override
  String get settingsSubagentsModelLite => 'Lite';

  @override
  String get settingsSubagentsPermissionModeDefault => 'Default';

  @override
  String get settingsSubagentsPermissionModeAcceptEdits => 'Accept edits';

  @override
  String get settingsSubagentsPermissionModeAuto => 'Auto';

  @override
  String get settingsSubagentsPermissionModeBypassPermissions =>
      'Bypass permissions';

  @override
  String get settingsSubagentsPermissionModeDontAsk => 'Don\'t ask';

  @override
  String get settingsSubagentsPermissionModePlan => 'Plan';

  @override
  String get settingsSubagentsColorBlue => 'Blue';

  @override
  String get settingsSubagentsColorCyan => 'Cyan';

  @override
  String get settingsSubagentsColorGreen => 'Green';

  @override
  String get settingsSubagentsColorOrange => 'Orange';

  @override
  String get settingsSubagentsColorPink => 'Pink';

  @override
  String get settingsSubagentsColorPurple => 'Purple';

  @override
  String get settingsSubagentsColorRed => 'Red';

  @override
  String get settingsSubagentsColorYellow => 'Yellow';

  @override
  String get settingsPluginManagedBadge => 'Plugin';

  @override
  String get settingsPluginManagedModifyInPlugin =>
      'Registered by a plugin. Edit it in the plugin.';

  @override
  String get settingsPluginsTitle => 'Plugins';

  @override
  String get settingsPluginScopeUser => 'User';

  @override
  String get settingsPluginScopeWorkspaces => 'Workspaces';

  @override
  String get settingsPluginTabPlugins => 'Plugins';

  @override
  String get settingsPluginTabMcps => 'MCP';

  @override
  String get settingsPluginTabSkills => 'Skills';

  @override
  String get settingsPluginTabCommands => 'Commands';

  @override
  String get settingsSearchClear => 'Clear search';

  @override
  String get settingsPluginPluginsInstalled => 'Installed';

  @override
  String get settingsPluginPluginsBuiltIn => 'Built-in';

  @override
  String get settingsPluginMcpInstalled => 'Installed';

  @override
  String get settingsPluginMcpPlugins => 'Plugins';

  @override
  String get settingsPluginMcpPluginsDescription =>
      'MCPs provided by installed plugins';

  @override
  String get settingsPluginMcpNeedsAttention => 'Needs Attention';

  @override
  String get settingsPluginPluginsSearchPlaceholder => 'Search plugins…';

  @override
  String get settingsPluginPluginsEmpty =>
      'No plugins are installed in this scope.';

  @override
  String get settingsPluginPluginsEmptyInstalledTitle => 'No plugins installed';

  @override
  String get settingsPluginPluginsEmptyInstalledDescription =>
      'Discover and install plugins to add MCPs, skills, and more.';

  @override
  String get settingsPluginPluginsBrowse => 'Browse plugins';

  @override
  String get settingsPluginMcpEmptyInstalledTitle => 'No MCP servers installed';

  @override
  String get settingsPluginMcpEmptyInstalledDescription =>
      'Add a server to connect its tools to Reev Agent.';

  @override
  String get settingsPluginMcpNewServer => 'New MCP server';

  @override
  String get settingsPluginMcpSearchEmpty => 'No MCP servers match your search';

  @override
  String get settingsPluginSkillsEmptyInstalledTitle => 'No skills installed';

  @override
  String get settingsPluginSkillsInstalled => 'Installed';

  @override
  String get settingsPluginSkillsEmptyInstalledDescription =>
      'Create a skill or import one from an external agent.';

  @override
  String get settingsPluginSkillsNewSkill => 'New skill';

  @override
  String get settingsPluginSkillsSearchEmpty => 'No skills match your search';

  @override
  String get settingsPluginCommandsInstalled => 'Installed';

  @override
  String get settingsPluginCommandsEmptyInstalledTitle =>
      'No commands installed';

  @override
  String get settingsPluginCommandsEmptyInstalledDescription =>
      'Create a command or import one from an external agent.';

  @override
  String get settingsPluginCommandsSearchEmpty =>
      'No commands match your search';

  @override
  String get settingsPluginHooksEmptyInstalledTitle => 'No hooks installed';

  @override
  String get settingsPluginHooksEmptyInstalledDescription =>
      'Create a hook to run commands during task lifecycle events.';

  @override
  String get settingsPluginNoWorkspace =>
      'Open a workspace to manage capabilities.';

  @override
  String get settingsPluginScopeUnavailableFallback =>
      'That workspace is no longer available. Showing User plugin settings instead.';

  @override
  String get settingsPluginEdit => 'Edit';

  @override
  String get settingsPluginDone => 'Done';

  @override
  String get settingsPluginAdd => 'Add';

  @override
  String get settingsPluginNew => 'New';

  @override
  String get settingsPluginSourcePlugin => 'Plugin';

  @override
  String get settingsPluginsDescription =>
      'Enable or disable installed plugins. Plugins bundle skills, commands, hooks, and MCP servers.';

  @override
  String get settingsPluginsStoreSearchPlaceholder => 'Search plugins';

  @override
  String settingsPluginsStoreSearchResults(num count) {
    return 'Search results ($count)';
  }

  @override
  String get settingsPluginsStoreSearchEmpty => 'No plugins match your search';

  @override
  String get settingsPluginsStoreInstalledStrip => 'Installed';

  @override
  String get settingsPluginsStoreManageInstalled => 'Manage plugins';

  @override
  String get settingsPluginsStoreSegmentCommunity => 'Community';

  @override
  String get settingsPluginsStoreCommunityEmpty => 'No community plugins yet';

  @override
  String get settingsPluginsStoreUiOpen => 'Open';

  @override
  String get settingsPluginsStoreUiUnsupported =>
      'Plugin UI is available in local desktop projects only.';

  @override
  String get settingsPluginsStoreUiNeedsSession =>
      'Open this plugin in an available session of the current project.';

  @override
  String get settingsPluginsStoreUiUnavailable =>
      'No plugin UI is available in this project. Check whether the plugin is enabled.';

  @override
  String get settingsPluginsStoreUiChooseSurface => 'Choose a plugin interface';

  @override
  String get settingsPluginsStoreUiPreview => 'Enlarge preview';

  @override
  String get settingsPluginsStoreUiCapability =>
      'Provides interactive interfaces that open in the side pane.';

  @override
  String get settingsPluginsStoreUiTitle => 'App plugins';

  @override
  String get settingsPluginsStoreBrowseAll => 'Browse all plugins';

  @override
  String get settingsPluginsStoreSegmentPublic => 'Public';

  @override
  String get settingsPluginsStoreSegmentPersonal => 'Personal';

  @override
  String get settingsPluginsStoreFeatured => 'Featured';

  @override
  String get settingsPluginsStoreCategoryDeveloperTools => 'Developer Tools';

  @override
  String get settingsPluginsStoreCategoryProductivity => 'Productivity';

  @override
  String get settingsPluginsStoreCategoryUtilities => 'Utilities';

  @override
  String get settingsPluginsStoreCategoryLegal => 'Legal';

  @override
  String get settingsPluginsStoreCategoryFinance => 'Finance';

  @override
  String get settingsPluginsStoreCategoryTemplate => 'Templates';

  @override
  String get settingsPluginsStoreCategoryOther => 'Other';

  @override
  String get settingsPluginsStoreShowLess => 'Show less';

  @override
  String get settingsPluginsStoreInstall => 'Install';

  @override
  String get settingsPluginsStorePaidPlanBadge => 'Coding Plan';

  @override
  String get settingsPluginsStoreRequiresPaidPlan =>
      'This plugin works better with a Coding Plan';

  @override
  String get settingsPluginsStoreTryNow => 'Try now';

  @override
  String get settingsPluginsStoreSourceMissing =>
      'Marketplace source is missing. This plugin remains usable, but updates are unavailable.';

  @override
  String get settingsPluginsStoreMenuLabel => 'More actions';

  @override
  String get settingsPluginsStoreMenuEnable => 'Enable';

  @override
  String get settingsPluginsStoreMenuDisable => 'Disable';

  @override
  String get settingsPluginsStoreMenuResetConfig => 'Restore User config';

  @override
  String get settingsPluginsStoreBack => 'Back';

  @override
  String get settingsPluginsStoreCreate => 'Create';

  @override
  String get settingsPluginsStoreSourcesTitle => 'Marketplace sources';

  @override
  String get settingsPluginsStoreSourcesEmpty =>
      'No marketplace sources registered yet';

  @override
  String settingsPluginsStoreSourcesLastUpdated(String time) {
    return 'Updated $time';
  }

  @override
  String settingsPluginsStoreSourcesRefreshFailed(String time) {
    return 'Refresh failed at $time';
  }

  @override
  String get settingsPluginsStoreSourcesUpdate => 'Refresh this marketplace';

  @override
  String get settingsPluginsStoreSourcesRemove => 'Remove this marketplace';

  @override
  String get settingsPluginsStoreSectionMcp => 'MCP servers';

  @override
  String get settingsPluginsStoreSectionSkills => 'Skills';

  @override
  String get settingsPluginsStoreSectionCommands => 'Commands';

  @override
  String get settingsPluginsStoreSectionAgents => 'Subagents';

  @override
  String get settingsPluginsStoreSectionHooks => 'Hooks';

  @override
  String get settingsPluginsStoreInfoTitle => 'Information';

  @override
  String get settingsPluginsStoreInfoDeveloper => 'Developer';

  @override
  String get settingsPluginsStoreInfoCategory => 'Category';

  @override
  String get settingsPluginsStoreInfoVersion => 'Version';

  @override
  String get settingsPluginsStoreInfoWebsite => 'Website';

  @override
  String get settingsPluginsStoreInfoPrivacyPolicy => 'Privacy policy';

  @override
  String get settingsPluginsStoreInfoTermsOfService => 'Terms of service';

  @override
  String get settingsPluginsStorePersonalEmpty =>
      'No plugins from personal sources yet. Use Create to add a marketplace source.';

  @override
  String get settingsPluginsFilterLabel => 'Status filter';

  @override
  String get settingsPluginsSearchPlaceholder => 'Search plugins...';

  @override
  String get settingsPluginsRefresh => 'Refresh';

  @override
  String get settingsPluginsRefreshing => 'Refreshing...';

  @override
  String get settingsPluginsEmpty => 'No plugins found';

  @override
  String get settingsPluginsNoWorkspace =>
      'Open a workspace to manage plugins.';

  @override
  String get settingsPluginsSourceBuiltin => 'Built-in';

  @override
  String settingsPluginsSourceFromMarketplace(String marketplace) {
    return 'From $marketplace';
  }

  @override
  String settingsPluginsCapability(
      String commands, String hooks, String mcp, String skills) {
    return '$skills skills · $commands commands · $hooks hooks · $mcp MCP';
  }

  @override
  String get settingsPluginsTabInstalled => 'Installed';

  @override
  String get settingsPluginsTabMarketplace => 'Discover';

  @override
  String get settingsPluginsInstalledTitle => 'Installed';

  @override
  String get settingsPluginsMarketplacesTitle => 'Marketplaces';

  @override
  String get settingsPluginsMarketplacesSource =>
      'GitHub repo, git URL, file, or directory';

  @override
  String get settingsPluginsMarketplacesChooseDirectory => 'Choose directory';

  @override
  String get settingsPluginsMarketplacesDropHint =>
      'Drag a file or folder here, or choose a directory.';

  @override
  String get settingsPluginsMarketplacesValidate => 'Validate marketplace';

  @override
  String get settingsPluginsMarketplacesAdd => 'Add marketplace';

  @override
  String get settingsPluginsMarketplacesUpdate => 'Update marketplace';

  @override
  String get settingsPluginsMarketplacesRemove => 'Remove marketplace';

  @override
  String get settingsPluginsMarketplacesEmpty => 'No marketplaces added';

  @override
  String get settingsPluginsMarketplacesOfficial => 'Official';

  @override
  String get settingsPluginsMarketplacesRefreshCatalogHint =>
      'Refresh to load the official catalog.';

  @override
  String get settingsPluginsMarketplacePluginsTitle => 'Marketplace plugins';

  @override
  String get settingsPluginsMarketplacePluginsEmpty =>
      'No marketplace plugins found';

  @override
  String get settingsPluginsMarketplacePluginsInstall => 'Install';

  @override
  String get settingsPluginsMarketplacePluginsInstalled => 'Installed';

  @override
  String get settingsPluginsMarketplaceSearchPlaceholder =>
      'Search Plugins, Skills, MCPs...';

  @override
  String get settingsPluginsMarketplaceRecommendTitle => 'Recommend';

  @override
  String get settingsPluginsMarketplaceClaudeCodePlugins =>
      'Claude Code Plugins';

  @override
  String get settingsPluginsMarketplaceCatalogLoading => 'Loading plugins…';

  @override
  String get settingsPluginsMarketplaceSourceInfoLabel =>
      'Discover source information';

  @override
  String get settingsPluginsMarketplaceSourceInfoTitle =>
      'Discover uses GitHub marketplaces';

  @override
  String get settingsPluginsMarketplaceSourceInfoDescription =>
      'Make sure this workspace can reach GitHub. Plugin catalogs, details, and installs may fail when GitHub is unavailable.';

  @override
  String settingsPluginsMarketplaceExpandGroup(num count) {
    return 'Show $count more';
  }

  @override
  String settingsPluginsMarketplaceShowMore(num count) {
    return 'Show $count more';
  }

  @override
  String settingsPluginsMarketplaceHiddenInstalledCount(num count) {
    return '+$count more';
  }

  @override
  String get settingsPluginsInstalledMarketplaceTitle =>
      'Installed from marketplaces';

  @override
  String get settingsPluginsInstalledMarketplaceUninstall => 'Uninstall plugin';

  @override
  String get settingsPluginsDetailUninstall => 'Uninstall';

  @override
  String get settingsPluginsDetailUpdate => 'Update';

  @override
  String settingsPluginsDetailUpdateAvailable(String version) {
    return 'Update available → v$version';
  }

  @override
  String get settingsPluginsDetailVersionChanged =>
      'A different version is available';

  @override
  String get settingsPluginsDetailUpdateNewSessionsNote =>
      'Takes effect in new sessions';

  @override
  String get settingsPluginsCheckForUpdates => 'Check for updates';

  @override
  String settingsPluginsCheckForUpdatesFound(num count) {
    return 'Found $count plugin update(s) available';
  }

  @override
  String get settingsPluginsCheckForUpdatesNone =>
      'All installed plugins are up to date';

  @override
  String get settingsPluginsListUpdateAvailable => 'Update';

  @override
  String get settingsPluginsListVersionChanged => 'Changed';

  @override
  String get settingsPluginsRestore => 'Restore';

  @override
  String get settingsPluginsRestorableBuiltinsTitle =>
      'Restore built-in plugins';

  @override
  String settingsPluginsUninstallConfirmTitle(String name) {
    return 'Uninstall $name?';
  }

  @override
  String get settingsPluginsUninstallConfirmDescription =>
      'This removes the plugin\'s cached files, its data directory, and any saved configuration. This cannot be undone.';

  @override
  String get settingsPluginsUninstallConfirm => 'Uninstall';

  @override
  String get settingsPluginsDetailEmpty => 'Select a plugin to view details.';

  @override
  String get settingsPluginsDetailEnabled => 'Enabled';

  @override
  String get settingsPluginsDetailDisabled => 'Disabled';

  @override
  String get settingsPluginsDetailNotInstalled => 'Not installed';

  @override
  String get settingsPluginsDetailComponents => 'Components';

  @override
  String get settingsPluginsDetailDescription => 'Description';

  @override
  String get settingsPluginsDetailSource => 'Source';

  @override
  String settingsPluginsDetailSourceFrom(String source) {
    return 'From $source';
  }

  @override
  String get settingsPluginsDetailDetails => 'Details';

  @override
  String get settingsPluginsDetailWarnings => 'Warnings';

  @override
  String get settingsPluginsDetailInstallation => 'Installation';

  @override
  String get settingsPluginsDetailStatus => 'Status';

  @override
  String get settingsPluginsDetailMoreDetails => 'Advanced details';

  @override
  String get settingsPluginsDetailComponentsEmpty => 'No components';

  @override
  String get settingsPluginsDetailComponentsWhenEnabled =>
      'Enable the plugin to view its components.';

  @override
  String get settingsPluginsDetailComponentAgent => 'Agents';

  @override
  String get settingsPluginsDetailComponentCommand => 'Commands';

  @override
  String get settingsPluginsDetailComponentSkill => 'Skills';

  @override
  String get settingsPluginsDetailComponentHook => 'Hooks';

  @override
  String get settingsPluginsDetailComponentMcp => 'MCP servers';

  @override
  String get settingsPluginsDetailComponentLsp => 'LSP servers';

  @override
  String get settingsPluginsDetailComponentUnknown => 'Components unavailable';

  @override
  String get settingsPluginsDetailConfiguration => 'Configuration';

  @override
  String get settingsPluginsDetailHooks => 'Hooks';

  @override
  String get settingsPluginsDetailHookAsync => 'Async';

  @override
  String get settingsPluginsDetailHookCommand => 'Command';

  @override
  String get settingsPluginsDetailHookDefaultMatcher => 'Default matcher';

  @override
  String get settingsPluginsDetailHookDiagnosticOnly => 'Diagnostic only';

  @override
  String get settingsPluginsDetailHookRunnable => 'Runnable';

  @override
  String get settingsPluginsDetailHookShell => 'Shell';

  @override
  String get settingsPluginsDetailHookSourcePath => 'Source';

  @override
  String get settingsPluginsDetailHookStatusMessage => 'Status';

  @override
  String get settingsPluginsDetailHookTimeout => 'Timeout';

  @override
  String get settingsPluginsDetailHookTimeoutMs => 'Timeout';

  @override
  String get settingsPluginsDetailMcpServers => 'MCP servers';

  @override
  String get settingsPluginsDetailRootPath => 'Root path';

  @override
  String get settingsPluginsDetailInstallPath => 'Install path';

  @override
  String get settingsPluginsDetailInstalledAt => 'Installed at';

  @override
  String get settingsPluginsDetailNone => 'None';

  @override
  String get settingsPluginsDetailHooksUnavailable =>
      'Hook details are not exposed by the current plugin protocol.';

  @override
  String get settingsPluginsDetailInstallForFullDetails =>
      'Install the plugin to view the full component list when the runtime exposes it.';

  @override
  String get settingsPluginsMarketplaceAllMarketplaces => 'All marketplaces';

  @override
  String get settingsPluginsMarketplaceSectionTitle => 'Browse plugins';

  @override
  String get settingsPluginsMarketplaceBack => 'Back';

  @override
  String get settingsPluginsMarketplaceGet => 'Get';

  @override
  String get settingsPluginsMarketplaceInstalling => 'Installing…';

  @override
  String get settingsPluginsInstallProgressManifest => 'Fetching marketplace…';

  @override
  String get settingsPluginsInstallProgressDownload => 'Downloading…';

  @override
  String get settingsPluginsInstallProgressExtract => 'Extracting…';

  @override
  String get settingsPluginsInstallProgressEnable => 'Enabling plugin…';

  @override
  String get settingsPluginsMarketplaceComponentsLoading =>
      'Loading components…';

  @override
  String get settingsPluginsMarketplaceComponentsError =>
      'Couldn\'t load the component list. Showing available info only.';

  @override
  String get settingsPluginsMarketplaceComponentsRetry => 'Retry';

  @override
  String get settingsPluginsMarketplaceComponentsEmpty =>
      'This plugin doesn\'t declare components, or they couldn\'t be read.';

  @override
  String get settingsPluginsConfigTitle => 'Configuration';

  @override
  String get settingsPluginsConfigRequired => 'Required';

  @override
  String get settingsPluginsConfigSave => 'Save configuration';

  @override
  String get settingsPluginsConfigShowSecret => 'Show secret';

  @override
  String get settingsPluginsConfigHideSecret => 'Hide secret';

  @override
  String get settingsPluginsConfigClearSecret => 'Clear saved secret';

  @override
  String get settingsPluginsConfigUndoClearSecret => 'Keep saved secret';

  @override
  String get settingsPluginsConfigRestoreOption => 'Restore inherited value';

  @override
  String get settingsPluginsConfigUndoRestoreOption =>
      'Keep workspace override';

  @override
  String get settingsPluginsConfigSensitiveUnavailable =>
      'Secure storage is required before this value can be configured.';

  @override
  String get settingsPluginsImportOpen => 'Import plugins from external agents';

  @override
  String get settingsPluginsImportTitle => 'Import external agent plugins';

  @override
  String get settingsPluginsImportScanning => 'Scanning importable plugins...';

  @override
  String get settingsPluginsImportEmpty =>
      'No importable plugins found. Check the external agent plugins directories and scan again.';

  @override
  String get settingsPluginsImportScopeLabel => 'Scope';

  @override
  String get settingsPluginsImportScopeGlobal => 'Global';

  @override
  String get settingsPluginsImportScopeProject => 'Project';

  @override
  String get settingsPluginsImportScopeEmpty =>
      'No plugins found in this scope.';

  @override
  String get settingsPluginsImportSelectAll => 'Select all';

  @override
  String get settingsPluginsImportClearAll => 'Clear all';

  @override
  String settingsPluginsImportSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsPluginsImportExpandSource => 'Show plugins';

  @override
  String get settingsPluginsImportCollapseSource => 'Hide plugins';

  @override
  String get settingsPluginsImportSelectSource =>
      'Select all plugins from this source';

  @override
  String get settingsPluginsImportDeselectSource =>
      'Deselect all plugins from this source';

  @override
  String get settingsPluginsImportSkipReasonTargetExists => 'Directory exists';

  @override
  String get settingsPluginsImportSkipReasonSameNameExists => 'Plugin exists';

  @override
  String get settingsPluginsImportStart => 'Import selected plugins';

  @override
  String get settingsPluginsImportTargetLabel => 'Import target';

  @override
  String get settingsPluginsImportTargetGlobal => 'Import to Global';

  @override
  String get settingsPluginsImportTargetProject => 'Import to Project';

  @override
  String get settingsPluginsImportModeLabel => 'Import mode';

  @override
  String get settingsPluginsImportModeHelp => 'Import mode help';

  @override
  String get settingsPluginsImportModeCopy => 'Copy';

  @override
  String get settingsPluginsImportModeSymlink => 'Symlink';

  @override
  String get settingsPluginsImportModeCopyDescription =>
      'Copy the full plugin directory into Reev and register it in plugins.dirs. Later changes in the external agent directory will not sync automatically.';

  @override
  String get settingsPluginsImportModeSymlinkDescription =>
      'Create a directory link to the external agent plugin and register it in plugins.dirs. Reev follows later source changes, but the plugin depends on that source path remaining available.';

  @override
  String get settingsPluginsImportImporting => 'Importing plugins into Reev';

  @override
  String get settingsPluginsImportImported => 'Imported';

  @override
  String get settingsPluginsImportSkipped => 'Skipped';

  @override
  String get settingsPluginsImportFailed => 'Failed';

  @override
  String get settingsPluginsImportResultList => 'Plugin results';

  @override
  String get settingsPluginsImportResultEmpty =>
      'No plugin results were returned.';

  @override
  String get settingsPluginsImportFinish => 'Done';

  @override
  String get settingsCommandsTitle => 'Commands';

  @override
  String get settingsCommandsDescription =>
      'Manage Reev Agent .md command files. Commands can be invoked with /command-name in chat.';

  @override
  String get settingsCommandsSourceFilterLabel => 'Source filter';

  @override
  String get settingsCommandsSourceZcodeAgent => 'Reev Agent';

  @override
  String get settingsCommandsAdd => 'New';

  @override
  String get settingsCommandsAddNew => 'New command';

  @override
  String get settingsCommandsAddDescription =>
      'Fill in the command name and prompt, then save to return to the list.';

  @override
  String get settingsCommandsEdit => 'Edit command';

  @override
  String get settingsCommandsEditDescription =>
      'Modify the command and save to return to the list.';

  @override
  String get settingsCommandsBackToList => 'Back';

  @override
  String get settingsCommandsDeleteTitle => 'Delete command';

  @override
  String settingsCommandsDeleteDescription(String name) {
    return 'Are you sure you want to delete the command \"$name\"? This action cannot be undone.';
  }

  @override
  String get settingsCommandsEmpty => 'No user commands';

  @override
  String get settingsCommandsSearchPlaceholder => 'Search commands...';

  @override
  String get settingsCommandsGroupLocal => 'User commands';

  @override
  String get settingsCommandsGroupPlugin => 'Plugin commands';

  @override
  String get settingsCommandsOpenUserCommandsFolder =>
      'Open user commands folder';

  @override
  String get settingsCommandsNoDescription => 'No description';

  @override
  String get settingsCommandsFormNameLabel => 'Name';

  @override
  String get settingsCommandsFormNamePlaceholder => 'my-command';

  @override
  String get settingsCommandsFormDescriptionLabel => 'Description (optional)';

  @override
  String get settingsCommandsFormDescriptionPlaceholder =>
      'Short description shown in command picker';

  @override
  String get settingsCommandsFormArgumentHintLabel =>
      'Argument hint (optional)';

  @override
  String get settingsCommandsFormArgumentHintPlaceholder => 'e.g. <file-path>';

  @override
  String get settingsCommandsFormPromptLabel => 'Prompt';

  @override
  String get settingsCommandsFormPromptPlaceholder =>
      'Write the prompt that will be sent when this command is invoked...';

  @override
  String settingsCommandsFormValidationNameLength(String max, String min) {
    return 'Length must be between $min and $max';
  }

  @override
  String get settingsCommandsFormValidationNameCharacters =>
      'Only letters, numbers, hyphens, and underscores allowed';

  @override
  String get settingsCommandsFormValidationPromptRequired =>
      'Prompt is required';

  @override
  String get settingsCommandsImportOpen =>
      'Import commands from external agents';

  @override
  String get settingsCommandsImportAction => 'Import';

  @override
  String get settingsCommandsImportTitle => 'Import external agent commands';

  @override
  String get settingsCommandsImportScanning =>
      'Scanning importable commands...';

  @override
  String get settingsCommandsImportEmpty =>
      'No importable commands found. Check the external agent commands directories and scan again.';

  @override
  String get settingsCommandsImportScopeLabel => 'Scope';

  @override
  String get settingsCommandsImportScopeGlobal => 'Global';

  @override
  String get settingsCommandsImportScopeProject => 'Project';

  @override
  String get settingsCommandsImportScopeEmpty =>
      'No commands found in this scope.';

  @override
  String get settingsCommandsImportSelectAll => 'Select all';

  @override
  String get settingsCommandsImportClearAll => 'Clear all';

  @override
  String settingsCommandsImportSelectionCount(String selected, num total) {
    return '$selected/$total selected';
  }

  @override
  String get settingsCommandsImportExpandSource => 'Show commands';

  @override
  String get settingsCommandsImportCollapseSource => 'Hide commands';

  @override
  String get settingsCommandsImportSelectSource =>
      'Select all commands from this source';

  @override
  String get settingsCommandsImportDeselectSource =>
      'Deselect all commands from this source';

  @override
  String get settingsCommandsImportSkipReasonTargetExists => 'File exists';

  @override
  String get settingsCommandsImportSkipReasonSameNameExists => 'Name exists';

  @override
  String get settingsCommandsImportStart => 'Import selected commands';

  @override
  String get settingsCommandsImportTargetLabel => 'Import target';

  @override
  String get settingsCommandsImportTargetGlobal => 'Import to Global';

  @override
  String get settingsCommandsImportTargetProject => 'Import to Project';

  @override
  String get settingsCommandsImportModeLabel => 'Import mode';

  @override
  String get settingsCommandsImportModeHelp => 'Import mode help';

  @override
  String get settingsCommandsImportModeCopy => 'Copy';

  @override
  String get settingsCommandsImportModeSymlink => 'Symlink';

  @override
  String get settingsCommandsImportModeCopyDescription =>
      'Copy the command file into Reev. Later changes in the external agent file will not sync automatically.';

  @override
  String get settingsCommandsImportModeSymlinkDescription =>
      'Create a file link to the external agent command. Reev follows later source changes, but the command depends on that source path remaining available.';

  @override
  String get settingsCommandsImportImporting => 'Importing commands into Reev';

  @override
  String get settingsCommandsImportImported => 'Imported';

  @override
  String get settingsCommandsImportSkipped => 'Skipped';

  @override
  String get settingsCommandsImportFailed => 'Failed';

  @override
  String get settingsCommandsImportResultList => 'Command results';

  @override
  String get settingsCommandsImportResultEmpty =>
      'No command results were returned.';

  @override
  String get settingsCommandsImportFinish => 'Done';

  @override
  String get settingsHooksReviewTrust => 'Trust';

  @override
  String get settingsHooksReviewNotice =>
      'Hooks can run outside of the sandbox so we ask you to review any recently installed or modified hooks';

  @override
  String get settingsHooksReviewUnavailable =>
      'This connection cannot trust this Hook.';

  @override
  String get settingsHooksReviewReasonReviewSuperseded =>
      'Review was updated — please confirm again';

  @override
  String get settingsHooksReviewReasonSnapshotMismatch =>
      'Hook configuration changed — review required';

  @override
  String get settingsHooksReviewReasonBundleChanged =>
      'Hook configuration changed — review required';

  @override
  String get settingsHooksReviewReasonConfigUnreadable =>
      'Hook configuration could not be read';

  @override
  String get settingsHooksReviewReasonConfigWriteFailed =>
      'Failed to write Hook configuration';

  @override
  String get settingsHooksReviewReasonConfigRebuildFailed =>
      'Failed to rebuild Hook configuration';

  @override
  String get settingsHooksReviewReasonTrustStoreCorrupt =>
      'Trust store is corrupted — review required';

  @override
  String get settingsHooksReviewReasonBlockedByPolicy => 'Blocked by policy';

  @override
  String get settingsHooksReviewReasonPolicyRequiresPretrust =>
      'Policy requires pre-established trust';

  @override
  String get settingsHooksReviewReasonInteractionTimeout => 'Review timed out';

  @override
  String get settingsHooksReviewReasonHostUnavailable =>
      'This connection cannot review this Hook';

  @override
  String get settingsHooksReviewReasonRejected => 'Request rejected';

  @override
  String get settingsHooksTitle => 'Hooks';

  @override
  String get settingsWorkspaceFileSearchTitle => 'Workspace Search Scope';

  @override
  String get settingsWorkspaceFileSearchDescription =>
      'Edit .zcodeignore rules (gitignore syntax) that scope workspace file search. Takes effect on the next search after saving.';

  @override
  String get settingsWorkspaceFileSearchTemplateHint =>
      '.zcodeignore does not exist yet: the content below is the initial preview (.gitignore copy + default exclusions); it is written to the workspace only after saving.';

  @override
  String get settingsWorkspaceFileSearchEditorLabel =>
      'Workspace search ignore rules editor';

  @override
  String get settingsWorkspaceFileSearchSave => 'Save';

  @override
  String get settingsWorkspaceFileSearchSaved =>
      'Saved; effective on the next search';

  @override
  String get settingsWorkspaceFileSearchSaveFailed =>
      'Save failed; check the logs';

  @override
  String get settingsWorkspaceFileSearchLoadFailed =>
      'Failed to load ignore rules; check the logs';

  @override
  String get settingsWorkspaceFileSearchResync => 'Sync from .gitignore';

  @override
  String get settingsWorkspaceFileSearchRestoreDefaults =>
      'Restore default rules';

  @override
  String get settingsWorkspaceFileSearchTransformFailed =>
      'Failed to apply the section operation; check the logs';

  @override
  String get settingsWorkspaceFileSearchReveal => 'Reveal file location';

  @override
  String get settingsWorkspaceFileSearchRevealHint =>
      'Save first; .zcodeignore lives at the workspace root';

  @override
  String get settingsWorkspaceFileSearchUnsaved => 'Unsaved changes';

  @override
  String get settingsWorkspaceFileSearchNoWorkspace =>
      'No workspace is open, so search ignore rules cannot be configured.';

  @override
  String get settingsHooksDescription =>
      'Manage task lifecycle hooks to automatically execute commands on specific events.';

  @override
  String get settingsHooksEnabled => 'Enabled';

  @override
  String get settingsHooksDisabled => 'Disabled';

  @override
  String get settingsHooksScopeUnknown => 'Scope unknown';

  @override
  String get settingsHooksAdd => 'New hook';

  @override
  String get settingsHooksEdit => 'Edit hook';

  @override
  String get settingsHooksDelete => 'Delete hook';

  @override
  String settingsHooksDeleteDescription(String event) {
    return 'Delete the $event hook?';
  }

  @override
  String get settingsHooksEmpty => 'No hooks configured';

  @override
  String get settingsHooksMatchAll => 'Match all';

  @override
  String get settingsHooksSessionSnapshot =>
      'Hook changes apply to new sessions.';

  @override
  String get settingsHooksGroupConfigured => 'Configured hooks';

  @override
  String get settingsHooksGroupCompatibility => 'Available to import';

  @override
  String get settingsHooksGroupPlugins => 'Plugin hooks';

  @override
  String get settingsHooksGroupInstalled => 'Installed';

  @override
  String get settingsHooksGroupLegacy => 'Legacy';

  @override
  String get settingsHooksImport => 'Import';

  @override
  String get settingsHooksImported => 'Hook imported';

  @override
  String get settingsHooksEvent => 'Event';

  @override
  String get settingsHooksType => 'Runner';

  @override
  String get settingsHooksTypeProcess => 'Process';

  @override
  String get settingsHooksTypeCommand => 'Shell command';

  @override
  String get settingsHooksMatcher => 'Matcher';

  @override
  String get settingsHooksCommand => 'Command';

  @override
  String get settingsHooksTimeout => 'Timeout (seconds)';

  @override
  String get settingsHooksSearchPlaceholder => 'Search hooks...';

  @override
  String get settingsHooksSearchEmpty => 'No hooks match your search.';

  @override
  String get settingsHooksBackToList => 'Back';

  @override
  String get settingsHooksMatcherPlaceholder => 'e.g. Write, Edit, Bash';

  @override
  String get settingsHooksMatcherHint =>
      'Leave blank to match all input for this event.';

  @override
  String get settingsHooksCommandPlaceholder => 'e.g. echo \'Hello from hook\'';

  @override
  String get settingsHooksArgs => 'Arguments';

  @override
  String get settingsHooksArgsPlaceholder => 'One argv argument per line';

  @override
  String get settingsHooksArgsHint => 'One argv argument per line.';

  @override
  String get settingsHooksShell => 'Shell';

  @override
  String get settingsHooksShellPlaceholder => 'System default';

  @override
  String get settingsHooksAsync => 'Run in background';

  @override
  String get settingsHooksStatusMessage => 'Status message';

  @override
  String get settingsHooksStatusMessagePlaceholder => 'e.g. Checking workspace';

  @override
  String get settingsHooksTimeoutHint => 'Timeout in seconds';

  @override
  String get settingsHooksCustomJson => 'Custom fields JSON';

  @override
  String get settingsHooksCustomJsonObjectError =>
      'Custom fields must be a JSON object.';

  @override
  String get settingsHooksCustomJsonParseError =>
      'Custom fields JSON parsing failed.';

  @override
  String get settingsPluginsZcodeOnly => 'Reev Agent only';

  @override
  String get settingsSyncDialogTitle => 'Import Settings';

  @override
  String get settingsSyncDialogDescription =>
      'Only missing items will be imported. Existing settings will be skipped automatically.';

  @override
  String get settingsSyncActionSkip => 'Not now';

  @override
  String get settingsSyncActionRescan => 'Scan again';

  @override
  String get settingsSyncActionRescanning => 'Scanning...';

  @override
  String get settingsSyncActionImportSelected => 'Import selected';

  @override
  String get settingsSyncActionImporting => 'Importing...';

  @override
  String get settingsSyncActionFinish => 'Start using Reev';

  @override
  String get settingsSyncAgentZcode => 'Reev Agent';

  @override
  String get settingsSyncAgentClaudeCode => 'Claude Code';

  @override
  String get settingsSyncAgentCodexCli => 'Codex CLI';

  @override
  String get settingsSyncAgentOpenCode => 'OpenCode';

  @override
  String get settingsSyncAgentOpenClaw => 'OpenClaw';

  @override
  String get settingsSyncAgentAugment => 'Augment';

  @override
  String get settingsSyncAgentContinue => 'Continue';

  @override
  String get settingsSyncAgentGoose => 'Goose';

  @override
  String get settingsSyncAgentQwenCode => 'Qwen Code';

  @override
  String get settingsSyncAgentQode => 'Qoder';

  @override
  String get settingsSyncAgentQodeCn => 'Qoder CN';

  @override
  String get settingsSyncAgentWindsurf => 'Windsurf';

  @override
  String get settingsSyncAgentTrae => 'Trae';

  @override
  String get settingsSyncAgentTraeCn => 'Trae CN';

  @override
  String get settingsSyncAgentKiroCli => 'Kiro CLI';

  @override
  String get settingsSyncAgentRoo => 'Roo Code';

  @override
  String get settingsSyncAgentCodeBuddy => 'CodeBuddy';

  @override
  String get settingsSyncAgentAgents => 'Shared .agents';

  @override
  String get settingsSyncCategoryProviders => 'Providers';

  @override
  String get settingsSyncCategoryProvidersDescription =>
      'Models and credentials';

  @override
  String get settingsSyncCategorySkills => 'Skills';

  @override
  String get settingsSyncCategorySkillsDescription =>
      'Copy local SKILL.md workflows from external agents';

  @override
  String get settingsSyncCategoryDefaultDescription => 'Importable settings.';

  @override
  String settingsSyncSelectionSelectedCategoryCount(num count) {
    return 'Selected $count';
  }

  @override
  String get settingsSyncSelectionReloading =>
      'Refreshing importable settings...';

  @override
  String get settingsSyncSelectionSelectAll => 'Select all';

  @override
  String get settingsSyncSelectionClearAll => 'Clear all';

  @override
  String get settingsSyncStatusPending => 'Pending';

  @override
  String get settingsSyncStatusRunning => 'Importing';

  @override
  String get settingsSyncStatusSuccess => 'Completed';

  @override
  String get settingsSyncStatusSkipped => 'Skipped';

  @override
  String get settingsSyncStatusFailed => 'Failed';

  @override
  String get settingsSyncImportingTitle => 'Importing settings';

  @override
  String get settingsSyncImportingProgressLabel => 'Overall progress';

  @override
  String settingsSyncImportingCurrentTask(String agent, String category) {
    return 'Current: $agent / $category';
  }

  @override
  String get settingsSyncImportingFinalizing => 'Finalizing import results...';

  @override
  String settingsSyncImportingSummarySuccess(num count) {
    return 'Completed $count';
  }

  @override
  String settingsSyncImportingSummarySkipped(num count) {
    return 'Skipped $count';
  }

  @override
  String settingsSyncImportingSummaryFailed(num count) {
    return 'Failed $count';
  }

  @override
  String get settingsSyncCompleteTitle => 'Settings import complete';

  @override
  String settingsSyncCompleteSummary(
      String failedCount, String skippedCount, String successCount) {
    return 'Imported $successCount items, skipped $skippedCount, failed $failedCount.';
  }

  @override
  String get settingsSyncCompleteFinished => 'The import flow has finished.';

  @override
  String get settingsSyncDiscoveryTitle => 'Found importable settings';

  @override
  String get settingsSyncDiscoveryDescription =>
      'Importable agent settings are no longer scanned automatically.';

  @override
  String get settingsSyncDiscoveryHelper =>
      'Only missing items will be imported and your current Reev settings will not be overwritten.';

  @override
  String settingsSyncDiscoveryAgentCount(num count) {
    return 'Agents found: $count';
  }

  @override
  String settingsSyncDiscoveryCategoryCount(num count) {
    return 'Categories found: $count';
  }

  @override
  String settingsSyncDiscoveryError(String error) {
    return 'Scan failed: $error';
  }

  @override
  String get settingsSyncDiscoveryContinue => 'Continue';

  @override
  String get onboardingDialogTitle => 'Welcome to Reev';

  @override
  String get onboardingDialogDescription =>
      'Choose how to start your first session.';

  @override
  String get onboardingWizardLabel => 'Migration guide';

  @override
  String get onboardingWelcomeEyebrow => 'First run setup';

  @override
  String get onboardingWelcomeTitle => 'Welcome to Reev';

  @override
  String get onboardingWelcomeStart => 'Start Reev';

  @override
  String get onboardingWelcomeMigrate => 'Migration Guide';

  @override
  String get onboardingWelcomeHelper =>
      'Import existing tool settings now, or skip and continue later from Settings.';

  @override
  String get onboardingStepSession => 'Sessions';

  @override
  String get onboardingStepSkillsImport => 'Skills';

  @override
  String get onboardingStepMcpImport => 'MCP servers';

  @override
  String get onboardingStepPluginsImport => 'Plugins';

  @override
  String get onboardingStepCommandsImport => 'Commands';

  @override
  String get onboardingStepAgentsFile => 'AGENTS.md';

  @override
  String get onboardingStepAgentSettings => 'Agent settings';

  @override
  String get onboardingStepMigration => 'Migration';

  @override
  String get onboardingStepDescriptionSession =>
      'Review what we found and choose sessions and workspaces to migrate.';

  @override
  String get onboardingStepDescriptionSkillsImport =>
      'Import selected skills from external agents before the final migration.';

  @override
  String get onboardingStepDescriptionMcpImport =>
      'Import selected MCP server definitions from external agent configs.';

  @override
  String get onboardingStepDescriptionPluginsImport =>
      'Import selected plugins from external agents before the final migration.';

  @override
  String get onboardingStepDescriptionCommandsImport =>
      'Import selected commands from external agents before the final migration.';

  @override
  String get onboardingStepDescriptionAgentSettings =>
      'Choose which agents\' providers to bring in.';

  @override
  String get onboardingStepDescriptionMigration =>
      'Start migration and wait while Reev imports your selections.';

  @override
  String get onboardingSessionsEmpty =>
      'No workspaces yet. Scan local history, then pick workspaces to migrate.';

  @override
  String get onboardingSessionsUnlimited => 'Unlimited';

  @override
  String get onboardingSessionsChooseWorkspace => 'Choose workspace';

  @override
  String get onboardingAgentSettingsEmpty =>
      'Nothing to import right now. Scan again or continue without migration.';

  @override
  String get onboardingAgentSettingsProvidersToggleAllAria =>
      'Select or clear providers for all agents';

  @override
  String onboardingAgentSettingsCategoryToggleAllAria(String category) {
    return 'Select or clear $category for all agents';
  }

  @override
  String get onboardingAgentsFileCopyTitle => 'Copy CLAUDE.md to AGENTS.md';

  @override
  String get onboardingAgentsFileSourceLabel => 'Source';

  @override
  String get onboardingAgentsFileTargetLabel => 'Target';

  @override
  String get onboardingAgentsFileLoading => 'Checking...';

  @override
  String get onboardingAgentsFileMissingSource =>
      'Could not find ~/.claude/CLAUDE.md, so Claude user memory cannot be migrated.';

  @override
  String onboardingAgentsFileError(String error) {
    return 'Could not check AGENTS.md migration status: $error';
  }

  @override
  String get onboardingAgentsFileConfirmTitle => 'Overwrite default AGENTS.md?';

  @override
  String onboardingAgentsFileConfirmDescription(String source, String target) {
    return 'Reev will copy $source to $target.\nIf the target file already exists, the Reev default AGENTS configuration will be overwritten.';
  }

  @override
  String get onboardingAgentsFileConfirmAction => 'Overwrite and migrate';

  @override
  String get onboardingFinishSummaryLabelImported => 'Imported';

  @override
  String get onboardingFinishSummaryLabelSkipped => 'Skipped';

  @override
  String get onboardingFinishSummaryLabelFailed => 'Failed';

  @override
  String get onboardingFooterHelper =>
      'Skip anytime and resume migration from Settings later.';

  @override
  String get onboardingActionContinue => 'Continue';

  @override
  String get onboardingActionBeginMigration => 'Begin migration';

  @override
  String onboardingMigrationProgress(String progress) {
    return 'Migrating... $progress%';
  }

  @override
  String get onboardingMigrationReady => 'Preparing migration plan...';

  @override
  String get onboardingMigrationConfirmCloseTitle => 'Migration still running';

  @override
  String get onboardingMigrationConfirmCloseDescription =>
      'History migration is still in progress. Closing now will interrupt the current import flow. Close anyway?';

  @override
  String get onboardingMigrationConfirmCloseConfirm => 'Close anyway';

  @override
  String get onboardingFinishDone => 'Migration complete';

  @override
  String get onboardingFinishReady =>
      'Review what was imported before you continue.';

  @override
  String onboardingFinishCurrentWorkspace(String workspace) {
    return 'Migrating sessions from $workspace';
  }

  @override
  String get onboardingFinishCurrentAgentsFile => 'Migrating AGENTS.md';

  @override
  String get onboardingFinishCurrentSettings => 'Importing agent settings';

  @override
  String get onboardingFinishSummarySessions => 'Session migration';

  @override
  String onboardingFinishSummarySessionsDetail(
      String failed, String imported, String skipped) {
    return 'Imported $imported, skipped $skipped, failed $failed.';
  }

  @override
  String get onboardingFinishSummarySettings => 'Settings import';

  @override
  String get onboardingFinishSummaryAgentsFile => 'AGENTS.md';

  @override
  String onboardingFinishSummarySettingsDetail(
      String failed, String imported, String skipped) {
    return 'Imported $imported, skipped $skipped, failed $failed.';
  }

  @override
  String get chatEmptyTitle => 'Start a Conversation';

  @override
  String chatEmptyDescription(String workspace) {
    return 'Start a new task in $workspace';
  }

  @override
  String get chatEmptyDescriptionBeforeWorkspace => 'Start a new task in';

  @override
  String get chatEmptyDescriptionAfterWorkspace => '';

  @override
  String get chatEmptyGreetingMorningEarly => 'Morning, ready when you are';

  @override
  String get chatEmptyGreetingMorning => 'Morning, how can I help?';

  @override
  String get chatEmptyGreetingNoon => 'Noon break?';

  @override
  String get chatEmptyGreetingAfternoon =>
      'Good afternoon! Leave the rest to me.';

  @override
  String get chatEmptyGreetingEvening => 'Evening, nice work today';

  @override
  String get chatEmptyGreetingLateNight =>
      'It\'s late—remember to take care of yourself.';

  @override
  String get chatDraftSuggestedPromptRecentCommits =>
      'Review commits from the last 7 days';

  @override
  String get chatDraftSuggestedPromptRecentCommitsPrompt =>
      'Review Git commits from the last 7 days in this workspace, summarize the main changes, and identify potential risks.';

  @override
  String get chatDraftSuggestedPromptCreatePdf => 'Create a PDF';

  @override
  String get chatDraftSuggestedPromptCreatePdfPrompt =>
      'Create a PDF document based on the contents of the current workspace.';

  @override
  String get chatDraftSuggestedPromptPluginDocumentSkills => 'Document Skills';

  @override
  String get chatDraftSuggestedPromptPluginGithub => 'Github';

  @override
  String chatDraftSuggestedPromptPluginUnavailable(String pluginLabel) {
    return '$pluginLabel plugin is not enabled or installed';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowInstalling =>
      'Installing the plugin…';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnabling =>
      'Enabling the plugin…';

  @override
  String get chatDraftSuggestedPromptPluginFlowChecking =>
      'Checking plugin status…';

  @override
  String chatDraftSuggestedPromptPluginFlowInstallConfirmation(
      String pluginLabel) {
    return 'Install $pluginLabel Plugin';
  }

  @override
  String chatDraftSuggestedPromptPluginFlowEnableConfirmation(
      String pluginLabel) {
    return 'Enable $pluginLabel Plugin';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowConfirm => 'Confirm';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallSucceeded =>
      'Installation successful';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallFailed =>
      'Plugin installation failed';

  @override
  String chatDraftSuggestedPromptPluginFlowInstallFailureToast(
      String error, String pluginLabel) {
    return 'Could not install $pluginLabel: $error';
  }

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallTimedOut =>
      'Installation timed out';

  @override
  String get chatDraftSuggestedPromptPluginFlowInstallReturnedEmpty =>
      'No installed plugin was returned';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnableSucceeded =>
      'Plugin enabled successfully';

  @override
  String get chatDraftSuggestedPromptPluginFlowEnableFailed =>
      'Plugin enable failed';

  @override
  String get chatEmptyNewRemoteConnection => 'New remote connection…';

  @override
  String chatRemoteFolderRestored(String device, String project) {
    return 'Returned to $device · $project';
  }

  @override
  String get chatRemoteFolderConfirm => 'Select folder';

  @override
  String get chatRemoteFolderUnresolved =>
      'This folder has no selected project. Choose another folder or cancel.';

  @override
  String get chatEmptyCreateProjectOnDevice => 'Create project on this device';

  @override
  String get chatEmptyWorkspaceMenu => 'Choose workspace';

  @override
  String get chatEmptySelectProject => 'Select project';

  @override
  String get chatEmptyWorkOutsideProject => 'Work outside a project';

  @override
  String get chatEmptyDetachProject => 'Remove current project selection';

  @override
  String get chatEmptyWorkspaceSearchPlaceholder =>
      'Search projects or devices';

  @override
  String get chatEmptyWorkspaceSearchEmpty => 'No matching projects';

  @override
  String get chatEmptyCliMenu => 'Choose CLI';

  @override
  String get chatEmptyHome => 'Home';

  @override
  String get chatEmptyCreateWorkspaceTitle => 'Create workspace';

  @override
  String get chatEmptyCreateWorkspacePlaceholder => 'Workspace name';

  @override
  String chatEmptyCreateWorkspaceLocationHint(String path) {
    return 'Location: $path';
  }

  @override
  String get chatEmptyCreateWorkspaceErrorRequired =>
      'Workspace name is required.';

  @override
  String get chatEmptyCreateWorkspaceErrorSeparator =>
      'Workspace name cannot contain / or \\.';

  @override
  String get chatEmptyCreateWorkspaceErrorCreateFailed =>
      'Could not create workspace.';

  @override
  String get chatEmptyResultTitle => 'No visible output';

  @override
  String get chatEmptyResultDescription =>
      'This task finished without any chat content. It may have been stopped before the model produced a response.';

  @override
  String get chatPlaceholderNewTask =>
      'Ask Reev anything, @ to add context, / for commands or capabilities';

  @override
  String get chatPlaceholderNewTaskMobile =>
      'Ask Reev anything, @ to add context, / for commands or capabilities';

  @override
  String get chatPlaceholderFollowUpAsk => 'Ask for follow-up changes';

  @override
  String get chatPlaceholderFollowUpQueue =>
      'Keep typing to queue follow-up changes';

  @override
  String get chatPlaceholderLoading => 'Initializing task...';

  @override
  String get chatAttachmentsDragHint => 'Drop to add attachments';

  @override
  String get chatComposerWorkspaceFileDragHint =>
      'Drop to mention this file or folder';

  @override
  String get chatSend => 'Send';

  @override
  String get chatScrollToBottom => 'Scroll to bottom';

  @override
  String get chatMessageEdit => 'Edit';

  @override
  String get chatMessageSentByScheduledTask => 'Sent by scheduled task';

  @override
  String get chatMessageRestore => 'Restore';

  @override
  String get chatMessageCopy => 'Copy';

  @override
  String get chatMessageCopyCopied => 'Copied';

  @override
  String get chatMessageCopyRequiresFull => 'Load full message before copying';

  @override
  String get chatMessageLike => 'Like';

  @override
  String get chatMessageLiked => 'Liked';

  @override
  String get chatMessageDislike => 'Dislike';

  @override
  String get chatMessageDisliked => 'Disliked';

  @override
  String get chatMessageFork => 'Fork';

  @override
  String get chatMessageReadAloud => 'Read aloud';

  @override
  String get chatMessageStopReading => 'Stop reading';

  @override
  String get chatMessageForking => 'Forking...';

  @override
  String get chatMessageForkUnavailable => 'Fork after task finishes';

  @override
  String get chatMessageForkUnsupported =>
      'The current agent does not support forking yet';

  @override
  String chatMessageForkFailed(String error) {
    return 'Could not fork session: $error';
  }

  @override
  String get chatMessageForkDerivedFrom => 'Forked from conversation';

  @override
  String get chatMessageForkDerivedFromMissing =>
      'Forked from an older conversation (tracking info lost)';

  @override
  String get chatMessageForkParentMissing =>
      'Source conversation no longer exists';

  @override
  String get chatMessageForkNoCheckpoint => 'Fork checkpoint not found';

  @override
  String get chatMessageForkTargetMessageMissing =>
      'Source message no longer exists in conversation';

  @override
  String get chatHooksLabel => 'Hooks';

  @override
  String get chatHooksSourceUser => 'User';

  @override
  String get chatHooksSourceProject => 'Workspace';

  @override
  String get chatHooksSourcePlugin => 'Plugin';

  @override
  String get chatHooksStateRunning => 'Running';

  @override
  String get chatHooksStateCompleted => 'Completed';

  @override
  String get chatHooksStateBlocked => 'Blocked';

  @override
  String get chatHooksStateFailed => 'Failed';

  @override
  String get chatHooksStateCancelled => 'Cancelled';

  @override
  String get chatHooksStateTimedOut => 'Timed out';

  @override
  String chatMessageMailboxFrom(String sessionId) {
    return 'New message from $sessionId';
  }

  @override
  String get chatMessageExpand => 'Expand';

  @override
  String get chatMessageCollapse => 'Collapse';

  @override
  String get chatUserInputEpilogueLabel => 'Workflow engine instructions';

  @override
  String chatMessageBodyPreviewNotice(String fullBytes, String previewBytes) {
    return 'This reply is large. Showing a preview only ($previewBytes / $fullBytes).';
  }

  @override
  String get chatMessageBodyPreviewLoadFull => 'View full message';

  @override
  String get chatMessageBodyPreviewLoading => 'Loading...';

  @override
  String get chatMessageBodyPreviewRetry => 'Load failed, retry';

  @override
  String get chatMessageToolSliceLoadMore => 'Load more tool calls';

  @override
  String get chatMessageToolSliceLoading => 'Loading...';

  @override
  String get chatMessageToolSliceRetry => 'Load failed, retry';

  @override
  String chatMessageToolSnapshotNotice(
      String fullBytes, String previewBytes, String toolCount) {
    return '$toolCount tool calls ($fullBytes) total, previewing $previewBytes.';
  }

  @override
  String get chatMessageToolSnapshotLoadAll => 'Load all tool data';

  @override
  String get chatMessageToolSnapshotLoading => 'Loading...';

  @override
  String get chatMessageToolSnapshotRetry => 'Load failed, retry';

  @override
  String chatMessageTimeYesterday(String time) {
    return 'Yesterday $time';
  }

  @override
  String get chatMessageRetry => 'Retry';

  @override
  String chatHistoryWorkingFor(num duration) {
    return 'Working for $duration';
  }

  @override
  String get chatWorkingIndicatorLabel => 'Working';

  @override
  String chatHistoryWorkedFor(num duration) {
    return 'Worked for $duration';
  }

  @override
  String get chatHistoryWorked => 'Worked';

  @override
  String get chatTopicPreparationPreparing => 'Preparing materials';

  @override
  String get chatTopicPreparationWaitingStop =>
      'Waiting for the current run to stop';

  @override
  String get chatTopicPreparationFailed => 'Material preparation failed';

  @override
  String get chatTopicPreparationRetry => 'Retry';

  @override
  String get chatHistoryTopicInterrupted => 'Interrupted by a new message';

  @override
  String get chatHistoryStopped => 'Stopped';

  @override
  String get chatHistoryDurationDay => 'd';

  @override
  String get chatHistoryDurationHour => 'h';

  @override
  String get chatHistoryDurationMinute => 'm';

  @override
  String get chatHistoryDurationSecond => 's';

  @override
  String get chatStop => 'Stop';

  @override
  String get chatStopShort => 'Stop';

  @override
  String get chatPromptEnhanceTitle => 'Enhance prompt';

  @override
  String get chatPromptEnhanceDescription =>
      'Refine the current draft with the selected model configuration.';

  @override
  String get chatPromptEnhanceCancel => 'Cancel enhance';

  @override
  String get chatPromptEnhanceCancelDescription =>
      'Click again to cancel the current prompt enhancement.';

  @override
  String get chatPromptEnhanceCancelled => 'Cancelled prompt enhancement';

  @override
  String get chatPromptEnhanceEmpty => 'Type a prompt before enhancing it';

  @override
  String get chatPromptEnhanceUnsupported =>
      'The selected model does not currently expose a direct enhancement configuration.';

  @override
  String get chatPromptEnhanceError =>
      'Prompt enhancement failed. Please try again.';

  @override
  String chatPromptEnhanceErrorWithDetail(String error) {
    return 'Prompt enhancement failed: $error';
  }

  @override
  String get chatQueueEnqueue => 'Queue message';

  @override
  String chatQueueTitle(num count) {
    return 'Queued messages ($count)';
  }

  @override
  String get chatQueueDrag => 'Drag to reorder';

  @override
  String get chatQueueSendNow => 'Steer';

  @override
  String get chatQueueRunNow => 'Run now';

  @override
  String get chatQueueEdit => 'Edit';

  @override
  String get chatQueueEditDraftConflict =>
      'Send or clear the current draft before editing a queued message.';

  @override
  String get chatQueueEditRestoreFailed =>
      'Couldn\'t return the queued message to the composer. Try again.';

  @override
  String get chatQueueRemove => 'Remove queued message';

  @override
  String get chatQueueTurnSteerSteering => 'Steering conversation';

  @override
  String get chatQueuePausedStopped =>
      'The queue was paused because you stopped the current response';

  @override
  String get chatQueuePausedError =>
      'The queue was paused because the response failed';

  @override
  String get chatQueuePausedGeneric => 'The queue is paused';

  @override
  String get chatQueueResume => 'Continue';

  @override
  String get chatQueueResumeDescription =>
      'Continue sending queued items in order';

  @override
  String get chatQueueSendConfirmTitle => 'Send message?';

  @override
  String get chatQueueSendConfirmClear => 'Clear queue';

  @override
  String get chatQueueSendConfirmKeep => 'Send message';

  @override
  String get chatMessageTurnSteerGuided => 'Conversation steered';

  @override
  String get chatMessageTurnSteerPending => 'Waiting to steer the current run…';

  @override
  String get chatFollowupGuideCurrent => 'Steer current run';

  @override
  String get chatFollowupSendNow => 'Send now';

  @override
  String get chatFollowupAddToQueue => 'Add to queue';

  @override
  String chatModelChangeNoticeChanged(String fromModel, String toModel) {
    return 'Switched from $fromModel to $toModel';
  }

  @override
  String get chatPreparing => 'Preparing...';

  @override
  String get chatRemoteGenerating => 'Another device is sending a message...';

  @override
  String get chatReasoningThinking => 'Thinking';

  @override
  String get chatReasoningThought => 'Thought';

  @override
  String get chatReasoningDurationFewSeconds => 'a few seconds';

  @override
  String chatContextUsage(num total, String used) {
    return 'Context usage $used of $total';
  }

  @override
  String get chatContextUsageTitle => 'Context windows';

  @override
  String get chatContextUsageDescription =>
      'Prompt text, tool calls, and responses all share this context window.';

  @override
  String get chatContextUsageCacheHitRate => 'Average cache hit rate';

  @override
  String get chatContextUsageBreakdown => 'Context sources';

  @override
  String get chatContextUsageBreakdownMessages => 'Messages';

  @override
  String get chatContextUsageBreakdownSystemPrompt => 'System prompt';

  @override
  String get chatContextUsageBreakdownMetaUserContext => 'Meta context';

  @override
  String get chatContextUsageBreakdownSkills => 'Skills';

  @override
  String get chatContextUsageBreakdownToolPrompt => 'Tool prompt';

  @override
  String get chatContextUsageBreakdownSystemTools => 'System tools';

  @override
  String get chatContextUsageBreakdownMcpTools => 'MCP tools';

  @override
  String get chatContextUsageBreakdownMemoryInstructions =>
      'Memory and instructions';

  @override
  String get chatContextUsageBreakdownSummary => 'Summary';

  @override
  String get chatContextUsageBreakdownUnavailable => 'Not counted';

  @override
  String get chatContextUsageBreakdownFailed => 'Could not load the breakdown';

  @override
  String get chatContextUsageBreakdownEstimate =>
      'Estimated from the assembled request, not a provider count';

  @override
  String get chatContextUsageProviderCaption =>
      'Used in the last request, as counted by the provider (input + cache read + cache write)';

  @override
  String get chatContextUsageEstimateCaption =>
      'Estimated after a compaction, not a provider count';

  @override
  String get chatContextUsageNoProviderCount =>
      'No provider count yet. Nothing has been measured in this session';

  @override
  String get chatContextUsageCompress => 'Compress';

  @override
  String chatContextUsageCompressDescription(String command) {
    return 'Send $command to compress the current context';
  }

  @override
  String get tokenDebugOpen => 'Open token debug';

  @override
  String get tokenDebugColumnTps => 'TPS (tokens/s)';

  @override
  String get tokenDebugTpsDescription =>
      'Output tokens ÷ seconds from first output token to request completion';

  @override
  String get developerToolsLoadError =>
      'Unable to read debug data. Retrying; previous records may be stale.';

  @override
  String get tokenDebugTitle => 'Token debug';

  @override
  String get tokenDebugSummaryRequests => 'Main requests';

  @override
  String get tokenDebugSummaryAverage => 'Average hit';

  @override
  String get tokenDebugSummaryInput => 'Total input';

  @override
  String get tokenDebugSummaryCacheRead => 'Total cache read';

  @override
  String get tokenDebugColumnRound => 'Round';

  @override
  String get tokenDebugColumnInput => 'Input';

  @override
  String get tokenDebugColumnOutput => 'Output';

  @override
  String get tokenDebugColumnTotal => 'Total';

  @override
  String get tokenDebugColumnReasoning => 'Reasoning';

  @override
  String get tokenDebugColumnCacheRead => 'Cache read';

  @override
  String get tokenDebugColumnCacheWrite => 'Cache write';

  @override
  String get tokenDebugColumnHitRate => 'Hit rate';

  @override
  String get tokenDebugEmpty => 'No main session token records yet';

  @override
  String get developerToolsTitle => 'Developer tools';

  @override
  String get developerToolsTokenSection => 'Token debug';

  @override
  String get developerToolsNetworkSection => 'Network status';

  @override
  String get developerToolsNetworkEmpty =>
      'No model network status records yet';

  @override
  String get developerToolsNetworkModel => 'Model';

  @override
  String get developerToolsNetworkProvider => 'Provider';

  @override
  String get developerToolsNetworkAttempt => 'Attempt';

  @override
  String get developerToolsNetworkHttp => 'HTTP';

  @override
  String get developerToolsNetworkDuration => 'Duration';

  @override
  String get developerToolsNetworkRetryDelay => 'Retry delay';

  @override
  String developerToolsNetworkRequestHeaders(num count) {
    return 'Request headers ($count)';
  }

  @override
  String developerToolsNetworkResponseHeaders(num count) {
    return 'Response headers ($count)';
  }

  @override
  String get developerToolsNetworkNoHeaders => 'No headers recorded';

  @override
  String get developerToolsNetworkStatusStarted => 'Request started';

  @override
  String get developerToolsNetworkStatusCompleted => 'Request completed';

  @override
  String get developerToolsNetworkStatusFailed => 'Request failed';

  @override
  String get developerToolsNetworkStatusRetry => 'Retry scheduled';

  @override
  String get developerToolsNetworkStatusStalled => 'Stream stalled';

  @override
  String get chatContextCompactionStarted => 'Compressing context';

  @override
  String chatContextCompactionRetrying(String attempt, String maxAttempts) {
    return 'Retrying context compression ($attempt/$maxAttempts)';
  }

  @override
  String get chatContextCompactionSkipped =>
      'Context is up to date; no compression needed';

  @override
  String get chatContextCompactionCompleted => 'Context compressed';

  @override
  String chatModelChangeSwitched(String from, String to) {
    return 'Model switched $from → $to';
  }

  @override
  String chatModelChangeUsing(String model) {
    return 'Using $model';
  }

  @override
  String get chatContextCompactionCompletedAuto =>
      'Context automatically compressed';

  @override
  String get chatContextCompactionFailed => 'Context compression failed';

  @override
  String get chatContextCompactionInterrupted =>
      'Context compression interrupted';

  @override
  String get chatContextCompactionRetry => 'Retry';

  @override
  String get chatGoalVerificationChecking => 'Verifying goal';

  @override
  String get chatGoalVerificationIncomplete => 'Goal incomplete, continuing';

  @override
  String get chatGoalVerificationComplete => 'Goal complete, ending task';

  @override
  String get chatGoalVerificationCancelled => 'Goal verification interrupted';

  @override
  String get chatGoalVerificationOpenSummary => 'Expand summary';

  @override
  String get chatGoalBannerLabel => 'Goal';

  @override
  String chatApiRetryStatus(String attempt, String maxRetries) {
    return 'Reconnecting... $attempt/$maxRetries';
  }

  @override
  String get chatTargetTitle => 'Goal';

  @override
  String get chatTargetStatusActive => 'Active';

  @override
  String get chatTargetStatusPaused => 'Paused';

  @override
  String get chatTargetStatusBudgetLimited => 'Budget limited';

  @override
  String get chatTargetStatusComplete => 'Done';

  @override
  String get chatTargetPause => 'Pause goal';

  @override
  String get chatTargetResume => 'Resume goal';

  @override
  String get chatTargetClear => 'Clear goal';

  @override
  String get chatSummaryPanelTitle => 'Status';

  @override
  String get chatSummaryPanelDurationHours => 'h';

  @override
  String get chatSummaryPanelDurationMinutes => 'm';

  @override
  String get chatSummaryPanelDurationSeconds => 's';

  @override
  String get chatSummaryPanelShowMini => 'Collapse to capsule';

  @override
  String get chatSummaryPanelShowPanel => 'Expand status';

  @override
  String get chatSummaryPanelDisplayMode => 'Status panel display mode';

  @override
  String get chatSummaryPanelDisplayModeAuto => 'Auto expand';

  @override
  String get chatSummaryPanelDisplayModeExpanded => 'Always expanded';

  @override
  String get chatSummaryPanelDisplayModeCollapsed => 'Always collapsed';

  @override
  String get chatSummaryPanelRunningBackgroundTasks =>
      'Running background tasks';

  @override
  String get chatSummaryPanelStopRunningBackgroundTask =>
      'Stop running background task';

  @override
  String get chatSummaryPanelOpenRunningSubagentSession =>
      'Open subagent session';

  @override
  String get chatComposerBackgroundWorksTooltipTerminal =>
      'Open running terminals';

  @override
  String get chatComposerBackgroundWorksTooltipAgent => 'Open running agents';

  @override
  String get chatComposerBackgroundWorksTooltipWorkflow =>
      'Open running workflows';

  @override
  String get chatComposerBackgroundWorksTooltipWorkflowDetails =>
      'Open workflow details';

  @override
  String get chatComposerBackgroundWorksTooltipMixed =>
      'Open running terminals and agents';

  @override
  String chatComposerBackgroundWorksAriaLabel(
      String bashCount, num count, String subagentCount, String workflowCount) {
    return 'Open running background tasks: $bashCount Bash, $workflowCount workflow, $subagentCount Subagent, $count total';
  }

  @override
  String chatSummaryPanelGoalIterationValue(num count) {
    return 'Iteration $count';
  }

  @override
  String chatSummaryPanelTodoGoalIterationGroup(num count) {
    return 'Iteration $count';
  }

  @override
  String get chatSummaryPanelTodoSessionGroup => 'Session';

  @override
  String get chatStatusPanelEnvironment => 'Git tools';

  @override
  String get chatStatusPanelChanges => 'Changes';

  @override
  String get chatStatusPanelBranch => 'Branch';

  @override
  String get chatStatusPanelCommitPush => 'Commit / Push';

  @override
  String get chatStatusPanelClean => 'Clean';

  @override
  String get chatStatusPanelGoal => 'Goal';

  @override
  String get chatStatusPanelSessionPlans => 'Plans';

  @override
  String get chatStatusPanelPlanFallback => 'Plan';

  @override
  String chatStatusPanelOpenPlan(String title) {
    return 'Open plan: $title';
  }

  @override
  String get chatStatusPanelTodo => 'Progress';

  @override
  String chatStatusPanelTodoCompletedExpanded(num count) {
    return 'Hide $count completed';
  }

  @override
  String chatStatusPanelTodoCompletedFold(num count) {
    return '$count completed';
  }

  @override
  String chatStatusPanelTodoEarlierFold(num count) {
    return '$count earlier';
  }

  @override
  String chatStatusPanelTodoLaterFold(num count) {
    return '$count later';
  }

  @override
  String chatStatusPanelTodoWaitingExpanded(num count) {
    return 'Hide $count waiting';
  }

  @override
  String chatStatusPanelTodoWaitingFold(num count) {
    return '$count waiting';
  }

  @override
  String get chatStatusPanelTerminals => 'Terminals';

  @override
  String get chatStatusPanelAgents => 'Agents';

  @override
  String get chatStatusPanelWorkflows => 'Workflows';

  @override
  String get chatStatusPanelRunningStop => 'Stop';

  @override
  String get chatToolbarConnectionSwitchFailed =>
      'Could not switch connection. Select again to retry.';

  @override
  String get chatToolbarCombinedProvider => 'Provider';

  @override
  String get chatToolbarCombinedModels => 'Models';

  @override
  String get chatToolbarCombinedEffort => 'Effort';

  @override
  String get chatToolbarCombinedSelectModel => 'Select model';

  @override
  String get chatToolbarModelLabel => 'Choose model';

  @override
  String get chatToolbarDraftConfigWriteFailed =>
      'Failed to update configuration. Please try again.';

  @override
  String get chatToolbarModelDescription =>
      'Choose the model used by this task. The shortcut opens the model menu.';

  @override
  String chatAgentSwitchSwitchTo(String provider) {
    return '$provider';
  }

  @override
  String chatAgentSwitchSuccess(String provider) {
    return 'Switched to $provider';
  }

  @override
  String get chatAgentSwitchFailed => 'Could not switch agent';

  @override
  String get chatToolbarModelManageModels => 'Manage models';

  @override
  String get chatToolbarModelSearchPlaceholder => 'Search models...';

  @override
  String get chatToolbarModelEmpty => 'No models found';

  @override
  String get chatToolbarModelSwitchStageSettingModel => 'Switching model...';

  @override
  String get chatToolbarModelSwitchStageFallbackConfigOption =>
      'Falling back to config option API...';

  @override
  String get chatToolbarModelSwitchStageApplyingCustomProvider =>
      'Applying custom model provider...';

  @override
  String get chatToolbarModelSwitchStageRestartingRuntime =>
      'Restarting model runtime...';

  @override
  String get chatToolbarModelSwitchStageSyncingSession =>
      'Syncing session model...';

  @override
  String get chatToolbarModelSwitchStagePersistingWorkspace =>
      'Saving workspace default model...';

  @override
  String get chatToolbarModelSwitchLockedByRunningTask =>
      'A task is running. Finish it before switching model providers.';

  @override
  String get chatToolbarModelSwitchLockedByRunningTaskShort => 'busy';

  @override
  String get chatGoalRunningBlocked =>
      'Set a goal after the current task finishes.';

  @override
  String get chatGoalPlanModeBlocked =>
      'Goal is unavailable in Plan mode. Switch modes to continue.';

  @override
  String get chatSlashAppPlanLabel => 'Plan mode';

  @override
  String get chatSlashAppPlanDescription => 'Enable Plan mode';

  @override
  String get chatCompactRunningBlocked =>
      'Compact context after the current task finishes.';

  @override
  String get chatCompactQueued => 'Compaction queued and will run in order.';

  @override
  String get chatCompactDuplicateBlocked =>
      'A compaction is already running or queued.';

  @override
  String get chatModelSwitchContextWindowGuardTitle =>
      'Compress context before switching models';

  @override
  String chatModelSwitchContextWindowGuardDescription(
      String modelName, String target, String used) {
    return 'This conversation has used $used tokens, which exceeds $modelName\'s available context of $target tokens after reserving maximum output.\nCompress the current conversation with the current model first. If the compressed context fits, Reev will continue switching models.';
  }

  @override
  String get chatModelSwitchContextWindowGuardCompress => 'Compress';

  @override
  String get chatModelSwitchContextWindowGuardRunningBlocked =>
      'This conversation has used more context than the target model\'s available context after reserving maximum output. The conversation must be compressed before switching models, but the current task is still running and context compression cannot run now. Wait for the task to finish, then switch models again.';

  @override
  String get chatModelSwitchContextWindowGuardStillTooLarge =>
      'After compression, the context used by this conversation is still larger than the target model\'s available context after reserving maximum output. Model switching was canceled.';

  @override
  String get chatToolbarModeLabel => 'Switch mode';

  @override
  String get chatToolbarComputerUseLabel => 'Computer Use';

  @override
  String get chatToolbarComputerUseTooltipIdle =>
      'Computer Use is idle — it will start automatically on first use';

  @override
  String get chatToolbarComputerUseTooltipStarting =>
      'Enabling Computer Use plugin…';

  @override
  String get chatToolbarComputerUseTooltipReady =>
      'Computer Use ready — just describe what you want Reev to do';

  @override
  String get chatToolbarComputerUseTooltipPermissionRequired =>
      'Missing macOS permissions — click to grant';

  @override
  String get chatToolbarComputerUseTooltipError =>
      'Computer Use enablement failed. Please restart Reev app and retry, or ask Reev to investigate the logs';

  @override
  String get chatToolbarComputerUseTooltipSessionBusy =>
      'A conversation is running. Computer Use can\'t be toggled right now — try again after it finishes.';

  @override
  String get chatToolbarModeDescription =>
      'Switch the task\'s permission and execution mode, such as default, plan, or accept edits.';

  @override
  String get chatToolbarThoughtLevelLabel => 'Reasoning effort';

  @override
  String get chatToolbarThoughtLevelTooltip => 'Thought level';

  @override
  String get chatToolbarThoughtLevelPlaceholder => 'Select reasoning level';

  @override
  String get chatToolbarThoughtLevelDescription =>
      'Adjust how much the agent thinks before answering. Higher effort is usually steadier but slower.';

  @override
  String get chatToolbarThoughtLevelValueOff => 'Off';

  @override
  String get chatToolbarThoughtLevelValueOn => 'On';

  @override
  String get chatToolbarThoughtLevelValueMinimal => 'Minimal';

  @override
  String get chatToolbarThoughtLevelValueLow => 'Low';

  @override
  String get chatToolbarThoughtLevelValueMedium => 'Medium';

  @override
  String get chatToolbarThoughtLevelValueHigh => 'High';

  @override
  String get chatToolbarThoughtLevelValueXhigh => 'Extra high';

  @override
  String get chatToolbarThoughtLevelValueMax => 'Max';

  @override
  String get chatToolbarThoughtLevelValueUltra => 'Ultra';

  @override
  String get chatLongRunningExpand => 'Expand long-running panel';

  @override
  String get chatLongRunningCollapse => 'Collapse long-running panel';

  @override
  String chatLongRunningElapsedSeconds(num seconds) {
    return 'Running for ${seconds}s';
  }

  @override
  String chatLongRunningElapsedMinutesSeconds(num minutes, num seconds) {
    return 'Running for ${minutes}m ${seconds}s';
  }

  @override
  String get chatToolCallStatusPending => 'Pending';

  @override
  String get chatToolCallStatusRunning => 'Running';

  @override
  String get chatToolCallStatusCompleted => 'Completed';

  @override
  String get chatToolCallStatusFailed => 'Failed';

  @override
  String get chatToolCallStatusDenied => 'Denied';

  @override
  String get chatToolCallStatusStopped => 'Stopped';

  @override
  String get chatToolCallExpandDetails => 'Expand tool details';

  @override
  String get chatToolCallCollapseDetails => 'Collapse tool details';

  @override
  String get chatToolCallPreviewFailed => 'Could not load preview';

  @override
  String get chatToolCallPreviewUnavailable => 'Preview unavailable';

  @override
  String get chatToolCallLoading => 'Loading...';

  @override
  String get chatToolCallPlanFile => 'Plan file';

  @override
  String get chatToolCallResult => 'Result';

  @override
  String get chatToolCallMcpCallDetails => 'View call details';

  @override
  String get chatToolCallMcpResult => 'Result';

  @override
  String get chatToolCallMcpCopyResult => 'Copy result';

  @override
  String get chatToolCallMcpWrapLines => 'Toggle line wrapping';

  @override
  String get chatToolCallMcpDescription => 'Description';

  @override
  String get chatToolCallMcpParameters => 'Parameters';

  @override
  String get chatToolCallToolCall => 'Tool call';

  @override
  String get chatToolCallKindRead => 'Read';

  @override
  String get chatToolCallKindWebFetch => 'Fetch';

  @override
  String get chatToolCallWebFetchFetching => 'Fetching';

  @override
  String get chatToolCallKindSearch => 'Search';

  @override
  String get chatToolCallKindWrite => 'Write';

  @override
  String get chatToolCallKindEdit => 'Edit';

  @override
  String get chatToolCallKindDelete => 'Delete';

  @override
  String get chatToolCallKindTerminal => 'Terminal';

  @override
  String get chatToolCallKindSkill => 'Skill';

  @override
  String get chatToolCallKindSessionContext => 'Session context';

  @override
  String get chatToolCallKindNodeRepl => 'Node.js';

  @override
  String get chatToolCallKindMessage => 'Message';

  @override
  String get chatToolCallKindResponse => 'Response';

  @override
  String get chatToolCallKindTaskOutput => 'Task output';

  @override
  String get chatToolCallKindTaskStop => 'Stop task';

  @override
  String get chatToolCallKindTodo => 'Todos';

  @override
  String get chatToolCallGoalLabel => 'Goal';

  @override
  String get chatToolCallEditWriting => 'Writing';

  @override
  String get chatToolCallEditWrote => 'Wrote';

  @override
  String get chatToolCallEditUpdating => 'Updating';

  @override
  String get chatToolCallEditUpdated => 'Updated';

  @override
  String get chatToolCallEditDeleting => 'Deleting';

  @override
  String get chatToolCallEditDeleted => 'Deleted';

  @override
  String get chatToolCallEditEditing => 'Editing';

  @override
  String get chatToolCallEditEdited => 'Edited';

  @override
  String chatToolCallSnapshotNotice(
      String fields, String fullBytes, String previewBytes) {
    return '$fields tool field(s) were truncated. Showing preview $previewBytes / $fullBytes.';
  }

  @override
  String get chatToolCallSnapshotLoadFull => 'Load full tool data';

  @override
  String get chatToolCallSnapshotLoading => 'Loading...';

  @override
  String get chatToolCallSnapshotRetry => 'Load failed, retry';

  @override
  String get chatToolCallExecuteRunning => 'Running';

  @override
  String get chatToolCallExecuteRan => 'Ran';

  @override
  String get chatToolCallExecuteExecute => 'Execute';

  @override
  String get chatToolCallExecuteGroupLabel => 'Terminal';

  @override
  String get chatToolCallChangesGroupLabel => 'Changes';

  @override
  String get chatToolCallExecuteTerminal => 'Terminal';

  @override
  String get chatToolCallExecuteExpandCommand => 'Show full command';

  @override
  String get chatToolCallExecuteCollapseCommand => 'Collapse';

  @override
  String get chatToolCallExecuteNoOutput => 'No output.';

  @override
  String chatToolCallExecuteGroupFailed(num count) {
    return '$count failed';
  }

  @override
  String chatToolCallExecuteGroupStopped(num count) {
    return '$count stopped';
  }

  @override
  String get chatToolCallNodeReplProcessing => 'Working';

  @override
  String get chatToolCallNodeReplCompleted => 'Completed';

  @override
  String get chatToolCallNodeReplFinished => 'Operation completed';

  @override
  String get chatToolCallNodeReplFailed => 'Operation failed';

  @override
  String get chatToolCallNodeReplDenied => 'Operation not performed';

  @override
  String get chatToolCallNodeReplStopped => 'Operation stopped';

  @override
  String get chatToolCallNodeReplResetting =>
      'Resetting the operation environment';

  @override
  String get chatToolCallNodeReplReset => 'Operation environment reset';

  @override
  String get chatToolCallNodeReplResetFailed =>
      'Failed to reset the operation environment';

  @override
  String get chatToolCallNodeReplConfiguring =>
      'Configuring the working directory';

  @override
  String get chatToolCallNodeReplConfigured => 'Working directory configured';

  @override
  String get chatToolCallNodeReplConfigureFailed =>
      'Failed to configure the working directory';

  @override
  String get chatToolCallNodeReplResult => 'Result';

  @override
  String get chatToolCallNodeReplNoResult => 'No result to display.';

  @override
  String get chatToolCallNodeReplDetails => 'View execution details';

  @override
  String get chatToolCallNodeReplDetailContent => 'Execution details';

  @override
  String get chatToolCallNodeReplTechnicalDetails => 'Technical details';

  @override
  String get chatToolCallNodeReplCopyResult => 'Copy result';

  @override
  String get chatToolCallNodeReplCopyDetails => 'Copy execution details';

  @override
  String get chatToolCallNodeReplWrapLines => 'Toggle line wrapping';

  @override
  String get chatToolCallNodeReplResultImage => 'Result image';

  @override
  String chatToolCallNodeReplFullResult(num size) {
    return 'Full result saved ($size)';
  }

  @override
  String get chatToolCallNodeReplOpenFullResult => 'View full result';

  @override
  String get chatToolCallSendMessageSending => 'Sending';

  @override
  String get chatToolCallSendMessageSent => 'Sent';

  @override
  String get chatToolCallSendMessageFailed => 'Message failed';

  @override
  String get chatToolCallSendMessageDenied => 'Send denied';

  @override
  String get chatToolCallSendMessageStopped => 'Sending stopped';

  @override
  String get chatToolCallSendMessageTarget => 'Target subagent';

  @override
  String get chatToolCallSendMessageSummary => 'Summary';

  @override
  String get chatToolCallSendMessageMessage => 'Message';

  @override
  String get chatToolCallSendMessageTo => 'to';

  @override
  String get chatToolCallRespondToCoordinatorReplying => 'Replying';

  @override
  String get chatToolCallRespondToCoordinatorQueued => 'Reply queued';

  @override
  String get chatToolCallRespondToCoordinatorCompleted => 'Completed';

  @override
  String get chatToolCallRespondToCoordinatorFailed => 'Reply failed';

  @override
  String get chatToolCallRespondToCoordinatorDenied => 'Reply denied';

  @override
  String get chatToolCallRespondToCoordinatorStopped => 'Reply stopped';

  @override
  String get chatToolCallSubmitResultSubmitting => 'Submitting result';

  @override
  String get chatToolCallSubmitResultSubmitted => 'Result submitted';

  @override
  String get chatToolCallSubmitResultRejected => 'Submission rejected';

  @override
  String get chatToolCallSubmitResultStopped => 'Submission stopped';

  @override
  String get chatToolCallSubmitResultResultHeading => 'Submitted result';

  @override
  String get chatToolCallTaskOutputFetching => 'Fetching output';

  @override
  String get chatToolCallTaskOutputCompleted => 'Completed';

  @override
  String get chatToolCallTaskOutputRetrieved => 'Output retrieved';

  @override
  String get chatToolCallTaskOutputRunning => 'Task running';

  @override
  String get chatToolCallTaskOutputTimeout => 'Wait timed out';

  @override
  String get chatToolCallTaskOutputFailed => 'Failed to fetch output';

  @override
  String get chatToolCallTaskOutputTaskFailed => 'Task failed';

  @override
  String get chatToolCallTaskOutputDenied => 'Fetch denied';

  @override
  String get chatToolCallTaskOutputStopped => 'Fetch stopped';

  @override
  String get chatToolCallTaskOutputTaskStopped => 'Task stopped';

  @override
  String get chatToolCallTaskOutputTruncated => 'Remaining output omitted.';

  @override
  String get chatToolCallTaskStopStopping => 'Stopping';

  @override
  String get chatToolCallTaskStopStopped => 'Stopped';

  @override
  String get chatToolCallTaskStopFailed => 'Failed to stop task';

  @override
  String get chatToolCallTaskStopDenied => 'Stop denied';

  @override
  String get chatToolCallTaskStopCancelled => 'Stop cancelled';

  @override
  String get chatToolCallTaskStopTaskType => 'Task type';

  @override
  String get chatToolCallTaskStopCommand => 'Command';

  @override
  String get chatToolCallTaskStopDescription => 'Task description';

  @override
  String get chatToolCallTaskStopResult => 'Result';

  @override
  String get chatToolCallTaskStopTruncated =>
      'Some task details were truncated.';

  @override
  String get chatToolCallSkillRunning => 'Running skill';

  @override
  String get chatToolCallSkillRan => 'Ran skill';

  @override
  String get chatToolCallSkillLabel => 'Skill';

  @override
  String get chatToolCallSkillArgs => 'Args';

  @override
  String get chatToolCallSkillUnknown => 'Unknown skill';

  @override
  String get chatToolCallSkillNoOutput => 'No output.';

  @override
  String get chatToolCallWorkflowWriting => 'Writing workflow';

  @override
  String get chatToolCallWorkflowRevising => 'Revising workflow';

  @override
  String get chatToolCallWorkflowDraft => 'Workflow draft';

  @override
  String chatToolCallWorkflowDraftOrdinal(String ordinal) {
    return 'draft $ordinal';
  }

  @override
  String get chatToolCallWorkflowAwaitingConfirmation =>
      'Awaiting workflow confirmation';

  @override
  String get chatToolCallWorkflowAmendWriting => 'Amending workflow';

  @override
  String get chatToolCallWorkflowAmendRevising => 'Revising amendment';

  @override
  String get chatToolCallWorkflowAmendDraft => 'Amendment draft';

  @override
  String get chatToolCallWorkflowAmendAwaitingConfirmation =>
      'Awaiting amendment confirmation';

  @override
  String get chatToolCallWorkflowAmendRan => 'Workflow amendment';

  @override
  String get chatToolCallWorkflowAmendAmended => 'Workflow amended';

  @override
  String get chatToolCallWorkflowAmendAmends => 'Amends run';

  @override
  String get chatToolCallWorkflowAmendScriptUnchanged => 'script unchanged';

  @override
  String get chatToolCallWorkflowRunning => 'Validating workflow';

  @override
  String get chatToolCallWorkflowRan => 'Workflow';

  @override
  String get chatToolCallWorkflowFallbackName => 'Workflow script';

  @override
  String get chatToolCallWorkflowFeedback => 'Compiler feedback';

  @override
  String get chatToolCallWorkflowFeedbackLede =>
      'Typecheck did not pass, so nothing ran. The feedback went back to the model to revise and resubmit.';

  @override
  String get chatToolCallWorkflowFeedbackLedeSaved =>
      'The saved workflow file did not pass typecheck, so nothing ran. The feedback went back to the model to fix the file or save a corrected version.';

  @override
  String chatToolCallWorkflowFeedbackRule(String code) {
    return 'rule $code';
  }

  @override
  String get chatToolCallWorkflowCompiled => 'compiled';

  @override
  String chatToolCallWorkflowToFix(num count) {
    return '$count to fix';
  }

  @override
  String get chatToolCallWorkflowNotRun => 'not run';

  @override
  String get chatToolCallWorkflowTruncated => 'Some diagnostics were omitted.';

  @override
  String get chatToolCallWorkflowNoScript => 'No workflow script provided.';

  @override
  String get chatToolCallWorkflowGraphTruncated =>
      'Graph too large — some participants were omitted.';

  @override
  String get chatToolCallWorkflowGraphLaneScript => 'Script';

  @override
  String get chatToolCallWorkflowGraphLaneUnresolved => 'Unresolved';

  @override
  String get chatToolCallWorkflowGraphLaneAnonymous => 'Anonymous Subagent';

  @override
  String chatToolCallWorkflowGraphLaneAnonymousIndexed(String index) {
    return 'Anonymous Subagent $index';
  }

  @override
  String get chatToolCallWorkflowGraphStatusRunning => 'running';

  @override
  String get chatToolCallWorkflowGraphStatusDone => 'done';

  @override
  String get chatToolCallWorkflowGraphStatusFailed => 'failed';

  @override
  String get chatToolCallWorkflowGraphStatusPending => 'pending';

  @override
  String get chatToolCallWorkflowGraphPhaseUnphased => 'Ungrouped';

  @override
  String get chatToolCallWorkflowGraphPhaseWorkflow => 'Workflow';

  @override
  String chatToolCallWorkflowTimelineOpenAgent(String name) {
    return 'Open the transcript of $name';
  }

  @override
  String chatToolCallWorkflowTimelineOpenScript(String phase) {
    return 'Open the script\'s steps at $phase';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDone(num count) {
    return '$count done';
  }

  @override
  String chatToolCallWorkflowTimelineRosterRunning(num count) {
    return '$count running';
  }

  @override
  String chatToolCallWorkflowTimelineRosterFailed(num count) {
    return '$count failed';
  }

  @override
  String chatToolCallWorkflowTimelineRosterPending(num count) {
    return '$count pending';
  }

  @override
  String chatToolCallWorkflowTimelineRosterMore(num count) {
    return '$count more';
  }

  @override
  String chatToolCallWorkflowTimelineLedgeEarlier(num count) {
    return '$count earlier phase(s), scrolled out of view';
  }

  @override
  String chatToolCallWorkflowTimelineLedgeLater(num count) {
    return '$count later phase(s), scrolled out of view';
  }

  @override
  String get chatToolCallWorkflowTimelineScrollbar =>
      'Timeline scroll position';

  @override
  String get chatToolCallWorkflowCardStarted => 'Workflow started';

  @override
  String get chatToolCallWorkflowCardRunning => 'Workflow running';

  @override
  String get chatToolCallWorkflowCardCompleted => 'Workflow completed';

  @override
  String get chatToolCallWorkflowCardErrored => 'Workflow errored';

  @override
  String get chatToolCallWorkflowCardStopped => 'Workflow stopped';

  @override
  String get chatToolCallWorkflowCardSuperseded => 'Workflow superseded';

  @override
  String get chatToolCallWorkflowCardEnded => 'Workflow ended';

  @override
  String chatToolCallWorkflowCardPhase(num count) {
    return '$count phase';
  }

  @override
  String chatToolCallWorkflowCardAgent(num count) {
    return '$count agent';
  }

  @override
  String chatToolCallWorkflowCardAgentWorking(num count) {
    return '$count agent working';
  }

  @override
  String chatToolCallWorkflowCardTokens(num count) {
    return '$count tokens';
  }

  @override
  String chatToolCallWorkflowCardRound(num count) {
    return 'round $count';
  }

  @override
  String chatToolCallWorkflowCardArtifact(num count) {
    return '$count artifact';
  }

  @override
  String chatToolCallWorkflowDigestQuestion(num count) {
    return '$count question';
  }

  @override
  String chatToolCallWorkflowDigestHole(num count) {
    return '$count hole to fill';
  }

  @override
  String chatToolCallWorkflowCardHole(num count) {
    return '$count hole';
  }

  @override
  String get chatToolCallWorkflowHoleWaiting => 'waiting';

  @override
  String chatToolCallWorkflowHoleHeadTitle(String name, String time) {
    return 'Hole “$name” · filled by the agent · $time';
  }

  @override
  String chatToolCallWorkflowHoleHeadTitleUntimed(String name) {
    return 'Hole “$name” · filled by the agent';
  }

  @override
  String chatToolCallWorkflowHoleOpen(String name) {
    return 'Open the fill of “$name”';
  }

  @override
  String get chatToolCallWorkflowHoleWriting => 'Filling hole';

  @override
  String get chatToolCallWorkflowHoleRevising => 'Revising hole fill';

  @override
  String get chatToolCallWorkflowHoleDraft => 'Hole draft';

  @override
  String get chatToolCallWorkflowHoleAwaitingConfirmation =>
      'Hole fill awaiting confirmation';

  @override
  String get chatToolCallWorkflowHoleRan => 'Hole fill';

  @override
  String get chatToolCallWorkflowHoleFilled => 'Hole filled';

  @override
  String chatToolCallWorkflowHoleStandsBetween(String after, String before) {
    return 'The hole stands after “$before” and before “$after”;';
  }

  @override
  String chatToolCallWorkflowHoleStandsAfter(String before) {
    return 'The hole stands after “$before”;';
  }

  @override
  String chatToolCallWorkflowHoleStandsBefore(String after) {
    return 'The hole stands before “$after”;';
  }

  @override
  String get chatToolCallWorkflowHoleDraftPath => 'Draft';

  @override
  String chatToolCallWorkflowHoleWaited(String time) {
    return 'Waiting · $time';
  }

  @override
  String get chatBackgroundResultWorkflowHoleWaiting =>
      'Workflow waiting for code';

  @override
  String get chatBackgroundResultWorkflowHoleFilled => 'Hole filled';

  @override
  String get chatBackgroundResultWorkflowHoleLeft => 'Workflow left a hole';

  @override
  String get chatToolCallWorkflowRunHoleWaitingFor =>
      'Waiting for the agent to fill it';

  @override
  String chatToolCallWorkflowRunHoleFilledAt(String time) {
    return 'Filled · $time';
  }

  @override
  String get chatPermissionWorkflowHoleTitle => 'Fill this hole?';

  @override
  String get chatPermissionWorkflowHolesLabel => 'Holes';

  @override
  String get chatPermissionWorkflowHolesNote =>
      'The run pauses at a hole until the agent fills it.';

  @override
  String taskListWorkflowRunHoleWaiting(String name) {
    return '$name · waiting';
  }

  @override
  String get chatToolCallWorkflowDigestShowAgents => 'Show subagents';

  @override
  String get chatToolCallWorkflowDigestHideAgents => 'Hide subagents';

  @override
  String get chatToolCallWorkflowCompletionTime => 'time';

  @override
  String get chatToolCallWorkflowCompletionTokens => 'tokens';

  @override
  String get chatToolCallWorkflowCompletionSubagents => 'subagents';

  @override
  String get chatToolCallWorkflowCompletionPhases => 'phases';

  @override
  String get chatToolCallWorkflowCompletionUnavailable => 'Not available';

  @override
  String chatToolCallWorkflowCompletionMoreArtifacts(num count) {
    return '$count more';
  }

  @override
  String chatToolCallWorkflowRunPhaseExpand(String name) {
    return 'Show phase $name';
  }

  @override
  String chatToolCallWorkflowRunPhaseCollapse(String name) {
    return 'Hide phase $name';
  }

  @override
  String get chatWorkflowLaunchScopeProject => 'Project';

  @override
  String get chatWorkflowLaunchScopeGlobal => 'Global';

  @override
  String get chatWorkflowLaunchStartedByYou =>
      'Started by you from the workflows hub';

  @override
  String get chatWorkflowLaunchSettingsChangedByYou =>
      'Settings changed by you';

  @override
  String get chatWorkflowLaunchSettingsModel => 'Subagent model';

  @override
  String get chatWorkflowLaunchSettingsLimit => 'Max concurrency';

  @override
  String get chatWorkflowLaunchSettingsSessionModel => 'session model';

  @override
  String get chatWorkflowLaunchSettingsDefaultLimit => 'default';

  @override
  String chatWorkflowLaunchSettingsDefaultLimitValue(String n) {
    return 'default $n';
  }

  @override
  String get chatToolCallWorkflowSaveSaving => 'Saving workflow';

  @override
  String get chatToolCallWorkflowSaveSaved => 'Saved workflow';

  @override
  String get chatToolCallWorkflowSaveOverwrite => 'overwrite';

  @override
  String get chatToolCallWorkflowSaveScopeLabel => 'Scope';

  @override
  String get chatToolCallWorkflowSaveScopeProject => 'Project';

  @override
  String get chatToolCallWorkflowSaveScopeGlobal =>
      'Global · visible from every project';

  @override
  String get chatToolCallWorkflowSaveScopeHidesGlobal =>
      'A global workflow with this name will be hidden by this one';

  @override
  String get chatToolCallWorkflowSaveScopeHiddenByProject =>
      'This project already has a workflow with this name, which will hide this one here';

  @override
  String get chatToolCallWorkflowScopeGlobal => 'Global';

  @override
  String get chatToolCallWorkflowListListing => 'Listing saved workflows';

  @override
  String get chatToolCallWorkflowListListed => 'Saved workflows';

  @override
  String get chatToolCallWorkflowListEmpty =>
      'No saved workflows in this project';

  @override
  String get chatToolCallWorkflowModelsListing => 'Listing models';

  @override
  String get chatToolCallWorkflowModelsListed => 'Available models';

  @override
  String get chatToolCallWorkflowModelsEmpty =>
      'No models are configured on this host';

  @override
  String get chatToolCallWorkflowModelsProvider => 'Provider';

  @override
  String get chatToolCallWorkflowModelsCurrent => 'current';

  @override
  String chatToolCallWorkflowModelsLevels(String defaultValue, String levels) {
    return 'Thinking levels: $levels (default $defaultValue)';
  }

  @override
  String chatToolCallWorkflowModelsLevelsNoDefault(String levels) {
    return 'Thinking levels: $levels';
  }

  @override
  String get chatToolCallWorkflowModelsNoLevels => 'No thinking levels';

  @override
  String get chatToolCallWorkflowModelsTruncated => 'Not all models are shown';

  @override
  String get automationsPageTabAriaLabel => 'Automations page';

  @override
  String get automationsPageTabAutomation => 'Automations';

  @override
  String get automationsPageTabWorkflow => 'Workflows';

  @override
  String get workflowsHubDescription =>
      'Workflows saved in your open projects. Fill in the arguments and run them again.';

  @override
  String get workflowsHubSectionTitle => 'Saved workflows';

  @override
  String get workflowsHubRefresh => 'Refresh';

  @override
  String get workflowsHubOpenSettings => 'Workflow settings';

  @override
  String get workflowsHubCreateViaChat => 'Create in chat';

  @override
  String get workflowsHubGroupCurrent => 'Current';

  @override
  String get workflowsHubGlobalTitle => 'Global';

  @override
  String get workflowsHubGlobalHint => 'Visible from every project';

  @override
  String get workflowsHubGlobalEmpty =>
      'No global workflows yet. Good for flows that depend on no particular project, such as deep research.';

  @override
  String get workflowsHubGlobalUnsupported =>
      'The current agent does not support global workflows.';

  @override
  String get workflowsHubGlobalNoLocalRuntime =>
      'Could not reach the local agent; global workflows are unavailable.';

  @override
  String get workflowsHubEmptyTitle =>
      'No saved workflows in your open projects yet';

  @override
  String get workflowsHubEmptyHint =>
      'Design a workflow with Reev in chat, then have it save the workflow to a project once it works. Projects that aren\'t open don\'t appear here.';

  @override
  String get workflowsHubNoWorkspace =>
      'Open a workspace to see its workflows.';

  @override
  String workflowsHubLoadError(String error) {
    return 'Could not read workflows: $error';
  }

  @override
  String get workflowsHubCardRun => 'Run';

  @override
  String get workflowsHubCardMenu => 'More actions';

  @override
  String get workflowsHubCardOpen => 'View details';

  @override
  String get workflowsHubCardRevise => 'Revise in chat';

  @override
  String get workflowsHubCardCopyPath => 'Copy path';

  @override
  String get workflowsHubCardPromoteToGlobal => 'Promote to global';

  @override
  String get workflowsHubCardMoveToProject => 'Move to project…';

  @override
  String get workflowsHubCardDelete => 'Delete workflow';

  @override
  String workflowsHubCardArgsMore(num count) {
    return '+$count';
  }

  @override
  String get workflowsHubLastRunNever => 'Not run yet';

  @override
  String get workflowsHubLastRunCompleted => 'Completed';

  @override
  String get workflowsHubLastRunErrored => 'Errored';

  @override
  String get workflowsHubLastRunRunning => 'Running';

  @override
  String get workflowsHubLastRunStopped => 'Stopped';

  @override
  String get workflowsHubCopied => 'Path copied';

  @override
  String workflowsHubDeleteTitle(String name) {
    return 'Delete workflow \"$name\"?';
  }

  @override
  String workflowsHubDeleteDescription(String path) {
    return 'This removes $path from the project. Existing run records are kept.';
  }

  @override
  String get workflowsHubDeleteConfirm => 'Delete';

  @override
  String workflowsHubDeleted(String name) {
    return 'Deleted workflow \"$name\"';
  }

  @override
  String workflowsHubDeleteFailed(String reason) {
    return 'Delete failed: $reason';
  }

  @override
  String workflowsHubPromoteFailed(String reason) {
    return 'Promote failed: $reason';
  }

  @override
  String workflowsHubMoveToastProject(String project) {
    return 'Moved to $project';
  }

  @override
  String get workflowsHubMoveTargetExists =>
      'A workflow with this name already exists there';

  @override
  String workflowsHubMoveFailed(String reason) {
    return 'Move failed: $reason';
  }

  @override
  String get workflowsHubMoveDialogTitle => 'Move to project';

  @override
  String get workflowsHubMoveDialogNoLocalProject =>
      'Open a local project to move this workflow';

  @override
  String get workflowsHubMoveDialogSubmit => 'Move';

  @override
  String workflowsHubLaunchTitle(String name) {
    return 'Run $name';
  }

  @override
  String get workflowsHubLaunchTarget => 'Run in';

  @override
  String get workflowsHubLaunchNoLocalProject =>
      'Open a local project to run this workflow';

  @override
  String get workflowsHubLaunchRequired => 'Required';

  @override
  String get workflowsHubLaunchScopeProject => 'Project';

  @override
  String get workflowsHubLaunchScopeGlobal => 'Global';

  @override
  String workflowsHubLaunchNote(String project) {
    return 'Starts right away in a new session in $project';
  }

  @override
  String get workflowsHubLaunchCancel => 'Cancel';

  @override
  String get workflowsHubLaunchSubmit => 'Run';

  @override
  String get workflowsHubLaunchErrorRequired => 'Required';

  @override
  String get workflowsHubLaunchErrorInvalidNumber => 'Must be a number';

  @override
  String get workflowsHubLaunchErrorInvalidJson => 'Not valid JSON';

  @override
  String get workflowsHubLaunchErrorInvalidName => 'Invalid workflow name';

  @override
  String get workflowsHubLaunchErrorNotFound =>
      'This workflow could not be found';

  @override
  String get workflowsHubLaunchErrorInvalidArgs => 'Some arguments are invalid';

  @override
  String get workflowsHubLaunchErrorCompileFailed =>
      'The workflow script did not compile';

  @override
  String get workflowsHubLaunchErrorSessionBusy =>
      'The session is busy; try again';

  @override
  String get workflowsHubLaunchErrorStartFailed =>
      'The workflow could not be started';

  @override
  String get workflowsHubLaunchErrorUnsupported =>
      'The current agent does not support running workflows directly';

  @override
  String get workflowsHubLaunchErrorGeneric =>
      'The workflow could not be started';

  @override
  String get workflowsHubDetailTabDefinition => 'Definition';

  @override
  String get workflowsHubDetailTabHistory => 'Run history';

  @override
  String get workflowsHubDetailProjectColumn => 'Project';

  @override
  String get workflowsHubDetailCopyPath => 'Copy path';

  @override
  String get workflowsHubDetailRun => 'Run';

  @override
  String get workflowsHubDetailBasics => 'Basics';

  @override
  String get workflowsHubDetailDescription => 'Description';

  @override
  String get workflowsHubDetailWhenToUse => 'When to use';

  @override
  String get workflowsHubDetailWhenToUseHelp =>
      'A routing hint for Reev: when this workflow is the right pick.';

  @override
  String get workflowsHubDetailArgs => 'Arguments';

  @override
  String get workflowsHubDetailArgsName => 'Name';

  @override
  String get workflowsHubDetailArgsType => 'Type';

  @override
  String get workflowsHubDetailArgsRequired => 'Required';

  @override
  String get workflowsHubDetailArgsDefault => 'Default';

  @override
  String get workflowsHubDetailArgsDescription => 'Description';

  @override
  String get workflowsHubDetailArgsAdd => 'Add argument';

  @override
  String get workflowsHubDetailArgsRemove => 'Remove argument';

  @override
  String get workflowsHubDetailArgsErrorEmptyName => 'Argument needs a name';

  @override
  String get workflowsHubDetailArgsErrorDuplicateName =>
      'Duplicate argument name';

  @override
  String get workflowsHubDetailArgsErrorInvalidDefault =>
      'Default does not match the type';

  @override
  String get workflowsHubDetailMetaNote =>
      'Only the metadata at the top of the file changes; the script body stays as is.';

  @override
  String get workflowsHubDetailMetaDiscard => 'Discard changes';

  @override
  String get workflowsHubDetailMetaSave => 'Save metadata';

  @override
  String get workflowsHubDetailMetaSaved => 'Metadata saved';

  @override
  String workflowsHubDetailMetaSaveFailed(String reason) {
    return 'Save failed: $reason';
  }

  @override
  String get workflowsHubDetailMetaDescriptionRequired =>
      'Description is required';

  @override
  String get workflowsHubDetailScript => 'Script';

  @override
  String get workflowsHubDetailScriptNote =>
      'The script is read-only. To change it, revise it with Reev in chat and save a new version.';

  @override
  String get workflowsHubDetailScriptCopy => 'Copy script';

  @override
  String workflowsHubDetailLoadError(String reason) {
    return 'Could not read this workflow: $reason';
  }

  @override
  String get workflowsHubDetailNotFound =>
      'This workflow is no longer in the project.';

  @override
  String get workflowsHubHistoryEmpty => 'No runs yet.';

  @override
  String get workflowsHubHistoryOpen => 'Open run';

  @override
  String get workflowsHubHistoryNote =>
      'Run records come from this project\'s workflow journal and survive restarts. \"Open run\" returns to the chat that started it and opens the run details.';

  @override
  String workflowsHubHistoryTokens(num tokens) {
    return '$tokens tokens';
  }

  @override
  String get workflowsHubArtifactsLatest => 'Latest artifacts';

  @override
  String get workflowsHubReasonInvalidName => 'Invalid name';

  @override
  String get workflowsHubReasonNotFound => 'File not found';

  @override
  String get workflowsHubReasonParseError =>
      'The metadata at the top of the file could not be parsed';

  @override
  String get workflowsHubReasonReadError => 'File could not be read';

  @override
  String workflowsHubTimeDurationSeconds(num seconds) {
    return '${seconds}s';
  }

  @override
  String workflowsHubTimeDurationMinutes(num minutes, num seconds) {
    return '${minutes}m ${seconds}s';
  }

  @override
  String get chatToolCallWorkflowGetRunFetching => 'Checking workflow status';

  @override
  String get chatToolCallWorkflowGetRunFetched => 'Workflow status';

  @override
  String chatToolCallWorkflowGetRunNodesLine(
      String done, String failed, String observed, String running) {
    return '$observed nodes · $done done · $running running · $failed failed';
  }

  @override
  String get chatToolCallWorkflowGetRunSectionActors => 'Subagents';

  @override
  String get chatToolCallWorkflowGetRunSectionLogTail => 'Logs';

  @override
  String get chatToolCallWorkflowGetRunSectionResult => 'Result';

  @override
  String get chatToolCallWorkflowGetRunSectionError => 'Error';

  @override
  String get chatToolCallWorkflowGetRunLogEmpty => 'No logs yet';

  @override
  String get chatToolCallWorkflowGetRunInterruptedHint =>
      'This session cannot confirm this run is still alive: it may have been interrupted.';

  @override
  String chatToolCallWorkflowGetRunAge(String age) {
    return '$age ago';
  }

  @override
  String get chatToolCallWorkflowGetRunTruncated =>
      'Some rows were left off this card.';

  @override
  String get chatToolCallWorkflowGetRunQuestionsUnknown =>
      'This session cannot see this run\'s pending questions. Resuming the run re-asks whatever a subagent still needs.';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateDone => 'done';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateCurrent => 'current';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateAhead => 'ahead';

  @override
  String get chatToolCallWorkflowGetRunPhaseStateUnfinished => 'unfinished';

  @override
  String chatToolCallWorkflowGetRunPhaseSettled(num count) {
    return '$count settled';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseRunning(num count) {
    return '$count running';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseUnfinished(num count) {
    return '$count unfinished';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseSoFar(num duration) {
    return '$duration so far';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentStateIdle => 'idle';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateExecuting => 'executing';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateWaiting => 'waiting';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateParked => 'parked';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateDone => 'done';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateFailed => 'failed';

  @override
  String get chatToolCallWorkflowGetRunSubagentStateUnfinished => 'unfinished';

  @override
  String chatToolCallWorkflowGetRunSubagentPhase(String name) {
    return 'phase $name';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentParkedOn(String qid) {
    return 'on question $qid';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentWaitingSlot =>
      'waiting for a slot';

  @override
  String get chatToolCallWorkflowGetRunSubagentWaitingBackoff => 'in backoff';

  @override
  String chatToolCallWorkflowGetRunSubagentWaitedFor(String age) {
    return 'for $age';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentRetryIn(num duration) {
    return 'retry in $duration';
  }

  @override
  String get chatToolCallWorkflowGetRunSubagentInFlightAtStop =>
      'was in flight at the stop';

  @override
  String chatToolCallWorkflowGetRunSubagentOnStep(String age) {
    return '$age on this step';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentTurn(num count) {
    return 'turn $count';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentLastTool(String name) {
    return 'last $name';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentStepsFailed(num count) {
    return '$count failed';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentTask(String task) {
    return 'task: $task';
  }

  @override
  String chatToolCallWorkflowGetRunHealthLastProgress(String age) {
    return 'last progress $age ago';
  }

  @override
  String chatToolCallWorkflowGetRunHealthConcurrency(
      String cap, String effective) {
    return 'concurrency $effective/$cap';
  }

  @override
  String chatToolCallWorkflowGetRunHealthConcurrencySince(String age) {
    return 'since $age ago';
  }

  @override
  String chatToolCallWorkflowGetRunHealthStalled(String age) {
    return 'stalled since $age ago';
  }

  @override
  String get chatToolCallWorkflowGetRunHealthStalledNoClock => 'stalled';

  @override
  String get chatToolCallWorkflowGetRunHealthNotStalled => 'not stalled';

  @override
  String get chatToolCallWorkflowResumeRunResuming => 'Resuming workflow run';

  @override
  String get chatToolCallWorkflowResumeRunLabel => 'Workflow run resumed';

  @override
  String get chatToolCallWorkflowResumeRunInBackground =>
      'Running in background';

  @override
  String get chatToolCallWorkflowResumeRunHint =>
      'The run continues under the same run ID: finished steps are replayed from the journal, unfinished ones are dispatched again. A completion notification with the final output will arrive.';

  @override
  String get chatToolCallWorkflowListRunsListing => 'Listing workflow runs';

  @override
  String get chatToolCallWorkflowListRunsListed => 'Workflow runs';

  @override
  String get chatToolCallWorkflowListRunsEmpty => 'No workflow runs yet';

  @override
  String get chatToolCallWorkflowListRunsTruncated =>
      'Showing the most recent runs only';

  @override
  String get chatToolCallWorkflowListRunsOwnSession => 'this session';

  @override
  String get chatToolCallWorkflowListRunsInterrupted => 'possibly interrupted';

  @override
  String get chatToolCallWorkflowSnippetValidating =>
      'Running workflow snippet';

  @override
  String get chatToolCallWorkflowSnippetRan => 'Workflow snippet';

  @override
  String get chatToolCallWorkflowSnippetPassed => 'PASS';

  @override
  String get chatToolCallWorkflowSnippetSectionCode => 'Code';

  @override
  String get chatToolCallWorkflowSnippetSectionLogs => 'Logs';

  @override
  String get chatToolCallWorkflowSnippetSectionResponse => 'Return value';

  @override
  String get chatToolCallWorkflowSnippetLogsEmpty => 'No logs';

  @override
  String get chatBackgroundResultWorkflowCompleted => 'Workflow completed';

  @override
  String get chatBackgroundResultWorkflowErrored => 'Workflow errored';

  @override
  String get chatBackgroundResultWorkflowStopped => 'Workflow stopped';

  @override
  String get chatBackgroundResultWorkflowStall =>
      'Workflow waiting on the model';

  @override
  String chatBackgroundResultWorkflowStallBody(num minutes) {
    return 'No model request in this run has succeeded for $minutes min. It is still running and retrying with backoff; stop it from the run card if you no longer need it.';
  }

  @override
  String get chatBackgroundResultWorkflowStallReason => 'Retry reason';

  @override
  String get chatBackgroundResultWorkflowStallCap => 'Max concurrency';

  @override
  String get chatBackgroundResultWorkflowBlocked =>
      'Workflow waiting on the agent';

  @override
  String chatBackgroundResultWorkflowBlockedOpenFor(num minutes) {
    return 'open for $minutes min';
  }

  @override
  String get chatBackgroundResultWorkflowWaiting =>
      'Subagent is waiting for an answer';

  @override
  String get chatBackgroundResultWorkflowAnswered =>
      'Subagent question answered';

  @override
  String get chatBackgroundResultWorkflowAsked => 'Subagent asked a question';

  @override
  String chatBackgroundResultWorkflowArtifactsMore(num count) {
    return '+$count';
  }

  @override
  String get chatToolCallWorkflowEscalateAsking => 'Asking the main agent';

  @override
  String get chatToolCallWorkflowEscalateAsked => 'Asked the main agent';

  @override
  String get chatToolCallWorkflowEscalateQuestion => 'Question';

  @override
  String get chatToolCallWorkflowEscalateContext => 'Context';

  @override
  String get chatToolCallWorkflowEscalateAnswer => 'Answer';

  @override
  String get chatToolCallWorkflowEscalateFallbackName => 'Question';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswering =>
      'Answering question';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswered => 'Answered question';

  @override
  String get chatToolCallWorkflowResolveQuestionQuestionId => 'Question ID';

  @override
  String get chatToolCallWorkflowResolveQuestionAnswer => 'Answer';

  @override
  String get chatToolCallWorkflowResolveQuestionOutcome => 'Outcome';

  @override
  String get chatToolCallWorkflowResolveQuestionFallbackName => 'Answer';

  @override
  String get chatToolCallWorkflowOpenRunDetails => 'Open run details';

  @override
  String get chatToolCallWorkflowRunStatusPending => 'Pending';

  @override
  String get chatToolCallWorkflowRunStatusRunning => 'Running';

  @override
  String get chatToolCallWorkflowRunStatusCompleted => 'Completed';

  @override
  String get chatToolCallWorkflowRunStatusErrored => 'Errored';

  @override
  String get chatToolCallWorkflowRunStatusStopped => 'Stopped';

  @override
  String get chatToolCallWorkflowRunStopReasonUser => 'by you';

  @override
  String get chatToolCallWorkflowRunStopReasonModel => 'by the agent';

  @override
  String get chatToolCallWorkflowRunStopReasonProvider => 'model error';

  @override
  String get chatToolCallWorkflowRunStopReasonInterrupted => 'process exited';

  @override
  String get chatToolCallWorkflowRunStopReasonSuperseded => 'superseded';

  @override
  String get chatToolCallWorkflowRunResumable => 'resumable';

  @override
  String get chatToolCallWorkflowRunAmends => 'Amends run';

  @override
  String get chatToolCallWorkflowRunSupersededBy => 'Superseded by run';

  @override
  String get chatToolCallWorkflowRunOutcomeOk => 'ok';

  @override
  String get chatToolCallWorkflowRunOutcomeFailed => 'failed';

  @override
  String get chatToolCallWorkflowRunOutcomeCancelled => 'cancelled';

  @override
  String get chatToolCallWorkflowRunUsageLabel => 'Usage';

  @override
  String chatToolCallWorkflowRunUsageTokens(num tokens) {
    return '$tokens tokens';
  }

  @override
  String get chatToolCallWorkflowRunCancel => 'Stop run';

  @override
  String get chatToolCallWorkflowRunCancelling => 'Stopping…';

  @override
  String get chatToolCallWorkflowRunCancelDisabled =>
      'Only a running workflow can be stopped.';

  @override
  String get chatToolCallWorkflowRunStopHint =>
      'You can resume later; finished steps are kept.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelNotFound =>
      'This run is not running in this agent, so nothing was stopped.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelNotRunning =>
      'This run has already ended, so nothing was stopped.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelCancelNotSupported =>
      'This run cannot be stopped from here.';

  @override
  String get chatToolCallWorkflowRunRejectionCancelUnsupported =>
      'This agent cannot stop workflow runs.';

  @override
  String chatToolCallWorkflowRunRejectionCancelGeneric(String code) {
    return 'The run could not be stopped ($code).';
  }

  @override
  String get chatToolCallWorkflowRunRejectionResumeCompileFailed =>
      'The stored script no longer compiles with this version of the workflow facade. Ask the agent to amend the workflow instead of resuming it.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeNotFound =>
      'This run is not in this session\'s journal.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeNotResumable =>
      'Only a stopped run can be resumed.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeSuperseded =>
      'An amended run has replaced this one; open the successor instead.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeAlreadyRunning =>
      'This run is already in flight.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeScriptMissing =>
      'This run has no stored script to re-run.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeScriptMismatch =>
      'The stored script no longer matches its recorded hash.';

  @override
  String get chatToolCallWorkflowRunRejectionResumeUnsupported =>
      'This agent cannot resume workflow runs.';

  @override
  String chatToolCallWorkflowRunRejectionResumeGeneric(String code) {
    return 'The run could not be resumed ($code).';
  }

  @override
  String get chatToolCallWorkflowRunResume => 'Resume run';

  @override
  String get chatToolCallWorkflowRunResumeHint =>
      'Continue from where it stopped: finished steps are reused, interrupted steps run again.';

  @override
  String get chatToolCallWorkflowSaveRunAction => 'Save';

  @override
  String get chatToolCallWorkflowSaveRunRunAgain => 'Run again';

  @override
  String get chatToolCallWorkflowSaveRunStarting => 'Starting…';

  @override
  String get chatToolCallWorkflowSaveRunChip => 'Saved';

  @override
  String get chatToolCallWorkflowSaveRunChipHint => 'View in the workflow hub';

  @override
  String get chatToolCallWorkflowSaveRunAnnounceProject =>
      'Saved to the project';

  @override
  String get chatToolCallWorkflowSaveRunAnnounceGlobal =>
      'Saved as a global workflow';

  @override
  String get chatToolCallWorkflowSaveRunTitle => 'Save workflow';

  @override
  String get chatToolCallWorkflowSaveRunLead => 'Let Reev refine and save it';

  @override
  String get chatToolCallWorkflowSaveRunLeadHint =>
      'Reev distills a reusable workflow for you, then asks you to confirm.';

  @override
  String get chatToolCallWorkflowSaveRunLeadSending => 'Handed to Reev…';

  @override
  String get chatToolCallWorkflowSaveRunLeadUnsupported =>
      'This agent cannot save directly.';

  @override
  String get chatToolCallWorkflowSaveRunOr => 'or save it as is';

  @override
  String get chatToolCallWorkflowSaveRunName => 'Name';

  @override
  String get chatToolCallWorkflowSaveRunNamePlaceholder => 'pr-layered-review';

  @override
  String get chatToolCallWorkflowSaveRunNameHelper =>
      'Letters, digits, - _ . ; 64 characters at most';

  @override
  String get chatToolCallWorkflowSaveRunNameInvalid =>
      'Only letters, digits and - _ .';

  @override
  String get chatToolCallWorkflowSaveRunScopeRemoteOnly =>
      'A remote project can only save into the project.';

  @override
  String get chatToolCallWorkflowSaveRunDescription => 'Description';

  @override
  String get chatToolCallWorkflowSaveRunDescriptionHelper =>
      'When-to-use and arguments can be added later in the workflow hub.';

  @override
  String chatToolCallWorkflowSaveRunConsequence(String path) {
    return 'Writes $path; afterwards it runs again by name from Automations › Workflows.';
  }

  @override
  String get chatToolCallWorkflowSaveRunOverwrite =>
      'This project already has a workflow of this name; saving overwrites it. Its run records stay.';

  @override
  String chatToolCallWorkflowSaveRunShadowing(String text) {
    return '$text.';
  }

  @override
  String get chatToolCallWorkflowSaveRunSubmit => 'Save as is';

  @override
  String get chatToolCallWorkflowSaveRunSubmitOverwrite =>
      'Overwrite and save as is';

  @override
  String get chatToolCallWorkflowSaveRunSubmitSaving => 'Saving…';

  @override
  String get chatToolCallWorkflowSaveRunErrorInvalidName =>
      'Only letters, digits and - _ .';

  @override
  String get chatToolCallWorkflowSaveRunErrorRunNotFound =>
      'This run has no record here, so it cannot be saved directly.';

  @override
  String get chatToolCallWorkflowSaveRunErrorScriptMissing =>
      'This run did not keep its script, so use the path above.';

  @override
  String get chatToolCallWorkflowSaveRunErrorTargetExists =>
      'A workflow of this name exists; confirm the overwrite and save again.';

  @override
  String get chatToolCallWorkflowSaveRunErrorCompileFailed =>
      'The script did not pass typecheck; nothing was written.';

  @override
  String get chatToolCallWorkflowSaveRunErrorWriteError =>
      'Writing failed; nothing was saved.';

  @override
  String get chatToolCallWorkflowSaveRunErrorGeneric => 'Saving failed.';

  @override
  String get chatToolCallWorkflowRunConfigure => 'Configure';

  @override
  String get chatToolCallWorkflowRunSettingsTitle => 'Configure workflow';

  @override
  String get chatToolCallWorkflowRunSettingsModel => 'Subagent model';

  @override
  String get chatToolCallWorkflowRunSettingsModelSession => 'session model';

  @override
  String get chatToolCallWorkflowRunSettingsModelSessionFallback =>
      'Session model';

  @override
  String get chatToolCallWorkflowRunSettingsModelUnavailable => 'unavailable';

  @override
  String get chatToolCallWorkflowRunSettingsModelNoCatalog =>
      'This agent has no model catalog; subagents stay on the session model.';

  @override
  String get chatToolCallWorkflowRunSettingsLimit => 'Max concurrency';

  @override
  String chatToolCallWorkflowRunSettingsLimitDefault(String n) {
    return 'default $n';
  }

  @override
  String get chatToolCallWorkflowRunSettingsLimitAtDefault => '= default';

  @override
  String get chatToolCallWorkflowRunSettingsLimitDecrease =>
      'Lower max concurrency';

  @override
  String get chatToolCallWorkflowRunSettingsLimitIncrease =>
      'Raise max concurrency';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceRunning =>
      'Stops this run and starts a new one with these settings; finished steps are kept.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequencePending =>
      'Starts a new run with these settings; this one has not begun any step yet.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceStopped =>
      'Continues as a new run with these settings; finished steps are kept.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceErrored =>
      'Retries as a new run with these settings; finished steps are kept.';

  @override
  String get chatToolCallWorkflowRunSettingsConsequenceConcurrencyLive =>
      'Applies to this run right away; no new run is started.';

  @override
  String get chatToolCallWorkflowRunSettingsApply => 'Apply';

  @override
  String get chatToolCallWorkflowRunSettingsApplying => 'Applying…';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionNotFound =>
      'This run is not in this conversation\'s records.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionNotConfigurable =>
      'This run can no longer be configured.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionUnchanged =>
      'These are the run\'s current settings.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionScriptMissing =>
      'This run has no stored script, so its settings cannot be changed here.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionModelUnavailable =>
      'That model is not available on this agent now.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionCompileFailed =>
      'The stored script no longer compiles with this version of the workflow facade. Ask the agent to amend the workflow.';

  @override
  String get chatToolCallWorkflowRunSettingsRejectionMissingBoundaries =>
      'This run\'s records are too old to carry its finished work over.';

  @override
  String chatToolCallWorkflowRunSettingsRejectionStartFailed(String message) {
    return 'The new run could not be started ($message).';
  }

  @override
  String get chatToolCallWorkflowRunSettingsRejectionUnsupported =>
      'This agent cannot change workflow settings from here.';

  @override
  String chatToolCallWorkflowRunSettingsRejectionGeneric(String code) {
    return 'The settings could not be changed ($code).';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeKind => 'Settings changed';

  @override
  String chatToolCallWorkflowSettingsChangeModel(String model) {
    return 'subagents on $model';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeModelSession =>
      'subagents back on the session model';

  @override
  String chatToolCallWorkflowSettingsChangeLimit(String n) {
    return 'at most $n at once';
  }

  @override
  String get chatToolCallWorkflowSettingsChangeLimitDefault =>
      'limit back to the default';

  @override
  String get chatToolCallWorkflowRunResultTitle => 'Result';

  @override
  String get chatToolCallWorkflowRunResultCompletedHint =>
      'This run finished. Its result was delivered to the conversation as a background result message.';

  @override
  String get chatToolCallWorkflowRunResultErroredTitle => 'Run errored';

  @override
  String get chatToolCallWorkflowRunResultStoppedTitle => 'Run stopped';

  @override
  String get chatToolCallWorkflowRunResultNoError =>
      'No error detail was recorded.';

  @override
  String get chatToolCallWorkflowRunArtifactsTitle => 'Artifacts';

  @override
  String get chatToolCallWorkflowRunArtifactsExpand => 'Show artifacts';

  @override
  String get chatToolCallWorkflowRunArtifactsCollapse => 'Hide artifacts';

  @override
  String get chatToolCallWorkflowRunArtifactsKindFile => 'File';

  @override
  String get chatToolCallWorkflowRunArtifactsKindMarkdown => 'Document';

  @override
  String get chatToolCallWorkflowRunArtifactsKindChart => 'Chart';

  @override
  String get chatToolCallWorkflowRunArtifactsKindTable => 'Table';

  @override
  String get chatToolCallWorkflowRunArtifactsKindMetrics => 'Metrics';

  @override
  String get chatToolCallWorkflowRunArtifactsKindBoard => 'Board';

  @override
  String chatToolCallWorkflowRunArtifactsVersion(String version) {
    return 'v$version';
  }

  @override
  String chatToolCallWorkflowRunArtifactsVersionTail(String version) {
    return 'v$version';
  }

  @override
  String chatToolCallWorkflowRunArtifactsVersionOf(num total, String version) {
    return 'v$version of $total';
  }

  @override
  String get chatToolCallWorkflowRunArtifactsPreviousVersion =>
      'Previous version';

  @override
  String get chatToolCallWorkflowRunArtifactsNextVersion => 'Next version';

  @override
  String get chatToolCallWorkflowRunArtifactsOpen => 'Open artifact';

  @override
  String get chatToolCallWorkflowRunArtifactsReveal => 'Reveal in workspace';

  @override
  String get chatToolCallWorkflowRunArtifactsCopy => 'Copy';

  @override
  String get chatToolCallWorkflowRunArtifactsCopied => 'Copied';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenAsFile => 'Open as file';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenAsFileFailed =>
      'Could not open this artifact as a file';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenInBrowser => 'Open in browser';

  @override
  String get chatToolCallWorkflowRunArtifactsOpenInBrowserNote =>
      'Opens the copy in your workspace, not the bytes pinned to this version.';

  @override
  String get chatToolCallWorkflowRunArtifactsLocalOnly =>
      'Preview is only available in a local workspace.';

  @override
  String get chatToolCallWorkflowRunArtifactsLoading => 'Loading artifact…';

  @override
  String get chatToolCallWorkflowRunArtifactsMissing =>
      'This artifact is no longer available.';

  @override
  String get chatToolCallWorkflowRunArtifactsLoadError =>
      'Failed to load this artifact.';

  @override
  String get chatToolCallWorkflowRunArtifactsUnsupported =>
      'No preview for this file type. It stays available in the workspace.';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetInvalid =>
      'This dashboard definition cannot be rendered.';

  @override
  String get chatToolCallWorkflowRunArtifactsUnavailable =>
      'Artifact details are not available for this conversation.';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetOtherColumn => 'Other';

  @override
  String get chatToolCallWorkflowRunArtifactsPresetEmpty => 'No data yet';

  @override
  String get chatToolCallWorkflowRunQuestionsTitle => 'Waiting on an answer';

  @override
  String get chatToolCallWorkflowRunGraphUnavailable =>
      'The workflow graph is not in this conversation\'s visible history.';

  @override
  String get chatToolCallWorkflowRunUntrackedTitle => 'No longer tracked live';

  @override
  String get chatToolCallWorkflowRunUntrackedBody =>
      'This run is outside the most recent runs kept for live status. Its record is still complete.';

  @override
  String get chatToolCallWorkflowScriptTitle => 'Script';

  @override
  String get chatToolCallWorkflowScriptNotStartedTitle =>
      'The script has not run anything yet';

  @override
  String get chatToolCallWorkflowScriptNotStartedBody =>
      'Reads, searches and commands appear here the moment the script touches the project.';

  @override
  String get chatToolCallWorkflowScriptVerbRead => 'Read';

  @override
  String get chatToolCallWorkflowScriptVerbSearched => 'Searched';

  @override
  String get chatToolCallWorkflowScriptSearchIn => 'in';

  @override
  String chatToolCallWorkflowScriptStartedAgo(String ago) {
    return 'started $ago ago';
  }

  @override
  String get chatToolCallWorkflowScriptNow => 'now';

  @override
  String chatToolCallWorkflowScriptResultMore(num count) {
    return '… $count more';
  }

  @override
  String get chatToolCallWorkflowScriptUnavailable =>
      'This session cannot show the script\'s steps. Update the CLI to read them.';

  @override
  String chatToolCallWorkflowScriptLoadFailed(String error) {
    return 'Could not load the script\'s steps: $error';
  }

  @override
  String get chatToolCallWorkflowScriptKindStep => 'Step';

  @override
  String chatToolCallWorkflowScriptStatusExit(String code) {
    return 'exit $code';
  }

  @override
  String get chatToolCallWorkflowScriptStatusTimedOut => 'timed out';

  @override
  String get chatToolCallWorkflowScriptStatusReplayed => 'replayed';

  @override
  String get chatToolCallWorkflowScriptStatusReplayedHint =>
      'Replayed from the journal of an earlier run; the command did not run again.';

  @override
  String get chatToolCallWorkflowScriptResultEmpty => 'Nothing matched.';

  @override
  String get chatToolCallWorkflowScriptResultLoading => 'Loading…';

  @override
  String chatToolCallWorkflowScriptResultLoadFailed(String error) {
    return 'Could not load the result: $error';
  }

  @override
  String chatToolCallWorkflowScriptResultTruncated(String shown, num total) {
    return 'Showing the first $shown of $total; the full result stays in the journal.';
  }

  @override
  String get chatToolCallWorkflowScriptResultStderr => 'stderr';

  @override
  String get chatToolCallWorkflowScriptArgsTruncated =>
      'Arguments were shortened before journaling.';

  @override
  String get chatToolCallWorkflowRunActorNotStartedTitle => 'Not started yet';

  @override
  String get chatToolCallWorkflowRunActorNotStartedBody =>
      'This subagent has not been asked anything yet. The transcript appears here as soon as its first step is dispatched.';

  @override
  String get chatToolCallWorkflowRunEventRunStarted => 'Run started';

  @override
  String get chatToolCallWorkflowRunEventActorCreated => 'Subagent created';

  @override
  String get chatToolCallWorkflowRunEventNodeQueued => 'Queued';

  @override
  String get chatToolCallWorkflowRunEventNodeDispatched => 'Dispatched';

  @override
  String chatToolCallWorkflowRunEventNodeRepairing(String attempt) {
    return 'Repairing (attempt $attempt)';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeNudged => 'Nudged';

  @override
  String chatToolCallWorkflowRunEventNodeSettled(String outcome) {
    return 'Settled · $outcome';
  }

  @override
  String chatToolCallWorkflowRunEventNodeSettledCached(String outcome) {
    return 'Settled · $outcome (cached)';
  }

  @override
  String get chatToolCallWorkflowRunEventUsageUpdated => 'Usage updated';

  @override
  String get chatToolCallWorkflowRunEventLog => 'Log';

  @override
  String get chatToolCallWorkflowRunEventImportCacheClosed =>
      'Cache closed by a workspace write';

  @override
  String get chatToolCallWorkflowRunEventReport => 'Reported';

  @override
  String get chatToolCallWorkflowRunEventPhaseEntered => 'Entered phase';

  @override
  String get chatToolCallWorkflowRunEventEscalationRaised => 'Asked main agent';

  @override
  String get chatToolCallWorkflowRunEventEscalationResolved => 'Answered';

  @override
  String chatToolCallWorkflowRunEventRunSettled(String status) {
    return 'Run settled · $status';
  }

  @override
  String chatToolCallWorkflowRunEventUnknown(String type) {
    return '$type';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeWaitingSlot =>
      'Waiting for a slot';

  @override
  String chatToolCallWorkflowRunEventNodeWaitingBackoff(
      String reason, num seconds) {
    return 'Waiting for provider ($reason) · retry in ${seconds}s';
  }

  @override
  String get chatToolCallWorkflowRunEventNodeExecuting => 'Request sent';

  @override
  String chatToolCallWorkflowRunEventConcurrencyChanged(
      String next, String previous) {
    return 'Concurrency $previous → $next';
  }

  @override
  String chatToolCallWorkflowRunEventRunCapsChanged(
      String next, String previous) {
    return 'Concurrency limit $previous → $next';
  }

  @override
  String get chatToolCallWorkflowRunThrottleReasonRateLimited => 'rate limited';

  @override
  String get chatToolCallWorkflowRunThrottleReasonOverloaded => 'overloaded';

  @override
  String get chatToolCallWorkflowRunThrottleReasonOffpeak => 'off-peak queue';

  @override
  String get chatToolCallWorkflowRunThrottleReasonTransient =>
      'transient error';

  @override
  String chatToolCallWorkflowRunConcurrencyLabel(String cap) {
    return 'Max concurrency $cap';
  }

  @override
  String chatToolCallWorkflowRunConcurrencyCooldown(String time) {
    return 'cooling down until $time';
  }

  @override
  String chatToolCallWorkflowRunSubagentModelLabel(String model) {
    return 'Subagents $model';
  }

  @override
  String chatToolCallWorkflowSubagentModelWithLevel(
      String level, String model) {
    return '$model · thinking $level';
  }

  @override
  String chatToolCallWorkflowSubagentModelTooltip(String model) {
    return 'Subagents run on $model. The main agent stays on the session model.';
  }

  @override
  String get chatToolCallTodoUpdating => 'Updating todos';

  @override
  String get chatToolCallTodoUpdated => 'Updated todo';

  @override
  String get chatToolCallSearchFind => 'Find';

  @override
  String chatToolCallSearchFindWithQuery(String query) {
    return 'Find $query';
  }

  @override
  String get chatToolCallSearchTools => 'Search tools';

  @override
  String chatToolCallSearchToolsWithQuery(String query) {
    return 'Search tools: $query';
  }

  @override
  String get chatToolCallSearchList => 'List';

  @override
  String chatToolCallSearchListIn(String cwd) {
    return 'List in $cwd';
  }

  @override
  String get chatToolCallSearchSearching => 'Searching';

  @override
  String get chatToolCallSearchSearched => 'Searched';

  @override
  String get chatToolCallReadReading => 'Reading';

  @override
  String get chatToolCallReadRead => 'Read';

  @override
  String get chatToolCallSessionContextReading => 'Reading context';

  @override
  String get chatToolCallSessionContextRead => 'Read context';

  @override
  String get chatToolCallSessionContextTitle => 'Read session context';

  @override
  String get chatToolCallSessionContextQuery => 'Query';

  @override
  String get chatToolCallSessionContextResult => 'Result';

  @override
  String get chatToolCallSessionContextNoResult => 'No context returned.';

  @override
  String get chatToolCallExploreLabel => 'Explore';

  @override
  String get chatToolCallExploreBucketItems => 'items';

  @override
  String get chatToolCallExploreEmptySummary => '0 files';

  @override
  String get chatToolCallSourceSubAgent => 'SubAgent';

  @override
  String get chatToolCallAgentLabel => 'SubAgent';

  @override
  String get chatToolCallAgentPrompt => 'Prompt';

  @override
  String get chatToolCallAgentFallback => 'SubAgent';

  @override
  String get chatToolCallAgentBackgroundProcess => 'Background Agent process';

  @override
  String get chatToolCallAgentBackgroundLaunch => 'Launch';

  @override
  String get chatToolCallAgentBackgroundLaunchFailed => 'Launch failed';

  @override
  String get chatToolCallAgentBackgroundLaunching => 'Launching';

  @override
  String get chatToolCallAgentBackgroundLaunched => 'Launched';

  @override
  String get chatToolCallAgentBackgroundActivity => 'Activity';

  @override
  String get chatToolCallAgentBackgroundActivityStreaming =>
      'Running in background, syncing output';

  @override
  String get chatToolCallAgentBackgroundActivityRunningWaiting =>
      'Running in background, waiting for output';

  @override
  String get chatToolCallAgentBackgroundActivityReceived =>
      'SubAgent output received';

  @override
  String get chatToolCallAgentBackgroundActivityWaiting =>
      'Waiting for SubAgent output';

  @override
  String get chatToolCallAgentOutputFile => 'Output file';

  @override
  String get chatToolCallAgentThought => 'SubAgent thought';

  @override
  String get chatToolCallAgentOutput => 'SubAgent output';

  @override
  String get chatToolCallAgentOutputSyncing => 'Syncing';

  @override
  String chatToolCallAgentOutputError(String error) {
    return 'Sync failed: $error';
  }

  @override
  String chatToolCallAgentOutputRecentRows(num total, String visible) {
    return 'Latest $visible rows / $total total';
  }

  @override
  String get chatToolCallAgentOutputEmpty => 'No output yet';

  @override
  String get chatToolCallCopyError => 'Copy';

  @override
  String get chatToolCallCopyErrorCopied => 'Copied';

  @override
  String get chatAttachmentsAdd => 'Add attachment';

  @override
  String get chatAttachmentsAddDescription =>
      'Add file attachments to the current message. You can also paste images directly.';

  @override
  String get chatAttachmentsRemove => 'Remove attachment';

  @override
  String chatAttachmentsMaxFileSize(String sizeMb) {
    return 'Attachments must be $sizeMb MB or smaller';
  }

  @override
  String chatAttachmentsReadFailed(String message) {
    return 'Failed to read attachment: $message';
  }

  @override
  String chatAttachmentsMissingInlineImageContent(String filename) {
    return 'Image attachment $filename is missing its file content. Please add it again.';
  }

  @override
  String chatAttachmentsMissingInlinePdfContent(String filename) {
    return 'PDF attachment $filename is missing its file content. Please add it again.';
  }

  @override
  String chatAttachmentsOversizedInlineImage(
      String filename, String maxSize, num size) {
    return 'Image attachment $filename is too large ($size). Please compress it to $maxSize or smaller and try again.';
  }

  @override
  String chatAttachmentsOversizedInlineVideo(
      String filename, String maxSize, num size) {
    return 'Video attachment $filename is too large ($size). Please compress it to $maxSize or smaller and try again.';
  }

  @override
  String chatAttachmentsOversizedInlinePdf(
      String filename, String maxSize, num size) {
    return 'PDF attachment $filename is too large ($size). Please compress it to $maxSize or smaller and try again.';
  }

  @override
  String chatAttachmentsRestoreDropped(String filenames) {
    return 'Some draft attachments could not be restored after restart. Please add them again: $filenames';
  }

  @override
  String get chatAttachmentsClipboardText => 'Pasted text';

  @override
  String chatAttachmentsClipboardTextDescription(String lineCount) {
    return '$lineCount lines';
  }

  @override
  String get chatAttachmentsPreviewOpen => 'Open image preview';

  @override
  String get chatAttachmentsPreviewOpenVideo => 'Open video preview';

  @override
  String get chatAttachmentsPreviewOpenText => 'Open text attachment';

  @override
  String get chatAttachmentsPreviewOpenPdf => 'Open PDF preview';

  @override
  String get chatAttachmentsPreviewTitle => 'Image preview';

  @override
  String get chatAttachmentsPreviewPdfLoading => 'Loading PDF preview…';

  @override
  String get chatAttachmentsPreviewPdfUnavailable =>
      'This PDF is no longer available to preview.';

  @override
  String get markdownImagePrevious => 'Previous image';

  @override
  String get markdownImageNext => 'Next image';

  @override
  String get markdownImageZoomIn => 'Zoom in';

  @override
  String get markdownImageZoomOut => 'Zoom out';

  @override
  String get markdownImageDownload => 'Download image';

  @override
  String get markdownImageDownloadFailed => 'Failed to download image';

  @override
  String get markdownImageDownloadStarted => 'Image download started';

  @override
  String get markdownImageDownloadSucceeded => 'Download complete';

  @override
  String get chatAttachmentsPreviewLoading => 'Loading image preview…';

  @override
  String get chatAttachmentsPreviewVideoLoading => 'Loading video preview…';

  @override
  String get chatAttachmentsPreviewUnavailable =>
      'This image is no longer available to preview.';

  @override
  String get chatAttachmentsPreviewVideoUnavailable =>
      'This video is no longer available to preview.';

  @override
  String get chatAttachmentsPreviewVideoUnsupported =>
      'This video can still be sent, but this device cannot preview its format or codec.';

  @override
  String get chatAttachmentsUploadWaitingSession => 'Waiting for session';

  @override
  String get chatAttachmentsUploadQueued => 'Waiting to upload';

  @override
  String chatAttachmentsUploadUploading(String progress) {
    return 'Uploading $progress%';
  }

  @override
  String get chatAttachmentsUploadCommitting => 'Finishing upload';

  @override
  String get chatAttachmentsUploadReady => 'Upload complete';

  @override
  String chatAttachmentsUploadFailed(String message) {
    return 'Upload failed: $message';
  }

  @override
  String chatAttachmentsOversizedInlineFile(
      String filename, String maxSize, num size) {
    return '“$filename” is $size — above the $maxSize inline upload limit. Ask the agent to load it from its folder instead.';
  }

  @override
  String get chatAttachmentsUploadRuntimeRestarted =>
      'The runtime restarted and invalidated this attachment';

  @override
  String get chatComposerDraftRuntimeRebuilding =>
      'Rebuilding session, please wait';

  @override
  String get chatAttachmentsUploadRemoteMaterializationRequired =>
      'This remote attachment could not be staged, so its local path was not sent.';

  @override
  String get chatAttachmentsUploadRetry => 'Retry upload';

  @override
  String get chatComposerActionMenu => 'Add context';

  @override
  String get chatComposerInsertMentionShortcut => 'Use @ to add context';

  @override
  String get chatComposerInsertSessionShortcut => 'Insert # session';

  @override
  String get chatComposerInsertSlashShortcut => 'Use / for capabilities';

  @override
  String get chatComposerInsertSkillShortcut => 'Use \$ for skills';

  @override
  String get chatSendDescription => 'Send the current text and attachments.';

  @override
  String get chatQueueEnqueueDescription =>
      'Queue the current draft and send it automatically after the current response finishes.';

  @override
  String get chatStopDescription =>
      'Stop only the current response. Queued messages stay held until you continue them.';

  @override
  String get chatMentionTitle => 'Mention';

  @override
  String get chatMentionBack => 'Back to categories';

  @override
  String get chatMentionSelectItem =>
      'Choose an item to insert into the editor';

  @override
  String get chatMentionSearchHint =>
      'Type to search plugins, files, or conversations';

  @override
  String chatMentionSearching(String query) {
    return 'Filtering: $query';
  }

  @override
  String get chatMentionEmptyResults => 'No matching mention results';

  @override
  String get chatMentionCategoryEmpty => 'No mention categories available';

  @override
  String get chatMentionCategoryFiles => 'Files';

  @override
  String get chatMentionCategoryFilesDescription =>
      'Search workspace files and insert a reference';

  @override
  String chatMentionCategoryFilesSearching(String query) {
    return 'Search workspace files for “$query”';
  }

  @override
  String get chatMentionCategoryLoading => 'Searching...';

  @override
  String get chatMentionFilesTitle => 'Files';

  @override
  String get chatMentionFilesEmpty => 'No matching files';

  @override
  String get chatMentionSkillsTitle => 'Skills';

  @override
  String get chatMentionSkillsEmpty => 'No matching skills';

  @override
  String get chatMentionSkillsSearchHint => 'Type to search skills';

  @override
  String get chatMentionSubagentsTitle => 'Agents';

  @override
  String get chatMentionSubagentsEmpty => 'No matching agents';

  @override
  String get chatMentionWhiteboardsTitle => 'Whiteboards';

  @override
  String get chatMentionWhiteboardsEmpty => 'No matching whiteboards';

  @override
  String get chatMentionPluginsTitle => 'Plugins';

  @override
  String get chatMentionPluginsEmpty => 'No plugins available to reference';

  @override
  String get chatMentionPluginsConflict =>
      'Name conflicts with another enabled plugin';

  @override
  String get chatMentionSessionsTitle => 'Sessions';

  @override
  String get chatMentionSessionsEmpty => 'No recent sessions match';

  @override
  String get chatMentionSessionsSearchHint => 'Type to search recent sessions';

  @override
  String get chatSlashTitle => 'Commands and capabilities';

  @override
  String get chatSlashSearchHint =>
      'Type to search commands, skills, or agents';

  @override
  String get chatSlashAppSideDescription => 'Open a new side conversation';

  @override
  String get chatSlashCommandsTitle => 'Commands';

  @override
  String get chatSlashSkillsTitle => 'Skills';

  @override
  String get chatSlashSkillsEmpty => 'No matching skills';

  @override
  String get chatSlashSubagentsTitle => 'Agents';

  @override
  String get chatSlashSubagentsEmpty => 'No matching agents';

  @override
  String get chatSlashEmptyUnavailable =>
      'No slash commands have been broadcast for the current Reev Agent session';

  @override
  String get chatSlashEmptyResults => 'No matching slash commands';

  @override
  String get chatErrorConnectionLost => 'Connection to agent lost';

  @override
  String get chatErrorProcessExited => 'Agent process exited unexpectedly';

  @override
  String get chatErrorDismiss => 'Dismiss error';

  @override
  String get chatErrorRetry => 'Retry';

  @override
  String chatErrorReloginProvider(String provider) {
    return 'Sign in to $provider';
  }

  @override
  String get chatErrorActionRelogin => 'Sign in again';

  @override
  String get chatErrorActionRefreshQuota => 'Refresh quota';

  @override
  String get chatErrorActionSwitchModel => 'Switch model';

  @override
  String get chatErrorActionRetryLater => 'Try again later';

  @override
  String get chatErrorCopyTraceId => 'Copy TraceID';

  @override
  String get chatErrorCopyFull => 'Copy';

  @override
  String get chatErrorCopyFullCopied => 'Full error details copied';

  @override
  String chatErrorCopyFailed(String error) {
    return 'Failed to copy error details: $error';
  }

  @override
  String get chatErrorExpandDetails => 'Show details';

  @override
  String get chatErrorCollapseDetails => 'Hide details';

  @override
  String get chatErrorFeedback => 'Report issue';

  @override
  String get chatErrorFeedbackOpened =>
      'Feedback opened with the error context attached';

  @override
  String get chatErrorNoAvailableModel =>
      'No model available. Upgrade or set a custom model.';

  @override
  String get chatErrorRemoteNoAvailableModel =>
      'This remote device has no available model yet. Configure models on this computer first; they will sync to the remote device automatically after you save.';

  @override
  String get chatErrorSendFailed => 'Failed to send. Try again later.';

  @override
  String get chatErrorModelSettings => 'Model settings';

  @override
  String get chatErrorSetModels => 'Set';

  @override
  String chatQuotaStartPlanBucketDailyLow(
      String model, num percent, String remaining) {
    return '$model has $percent of its daily quota remaining ($remaining tokens).';
  }

  @override
  String chatQuotaStartPlanBucketActivityLow(
      String model, num percent, String remaining) {
    return '$model has $percent of its promotional quota remaining ($remaining tokens).';
  }

  @override
  String chatQuotaStartPlanModelVeryLow(
      String model, num percent, String remaining) {
    return '$model has $percent of its plan quota remaining ($remaining tokens).';
  }

  @override
  String chatQuotaStartPlanModelExhausted(String model) {
    return 'All available quota for $model has been used up. Switch models or upgrade your plan.';
  }

  @override
  String get chatQuotaStartPlanDailyExhausted =>
      'Your Start Plan quota has been used up. Upgrade your plan or wait for the quota to reset.';

  @override
  String get chatQuotaStartPlanConcurrentLimit =>
      'The system is busy. Please switch models, upgrade your account, or try again later.';

  @override
  String get chatQuotaStartPlanConcurrentLimitRetryExhausted =>
      'The system is busy, and automatic retries have reached the maximum count. Please try again later or upgrade your account.';

  @override
  String get chatQuotaStartPlanConcurrentLimitSwitchModel =>
      'The current model request concurrency limit has been reached. Switch models to continue your current task.';

  @override
  String chatQuotaMcpQuotaExhausted(String server) {
    return 'Reev MCP \"$server\" has used up today\'s quota. It resets tomorrow.';
  }

  @override
  String chatQuotaMcpCodingPlanRequired(String server) {
    return 'No Reev MCP \"$server\" quota. Sign in or get a Coding Plan to use it.';
  }

  @override
  String get chatQuotaProviderLimited =>
      'The current account quota or plan limit has been reached. Upgrade or adjust the plan to continue.';

  @override
  String get chatQuotaActionUpgrade => 'Upgrade';

  @override
  String get chatQuotaActionRenew => 'Renew';

  @override
  String get chatQuotaActionSwitchModel => 'Switch model';

  @override
  String get chatQuotaActionSwitchProvider => 'Switch provider';

  @override
  String get chatQuotaActionRefresh => 'Refresh quota';

  @override
  String get chatPermissionTitle => 'Permission required';

  @override
  String get chatPermissionAwaitingApproval => 'Awaiting approval';

  @override
  String get chatPermissionApprove => 'Allow';

  @override
  String get chatPermissionApproveAlways => 'Always allow';

  @override
  String get chatPermissionAllowForSession => 'Allow for session';

  @override
  String get chatPermissionResponseFailed =>
      'Approval did not complete. Please retry.';

  @override
  String get chatPermissionTimeoutNoAnswer =>
      'The permission prompt expired with no answer, so this did not run.';

  @override
  String get chatPermissionFullAccess => 'Full access';

  @override
  String get chatPermissionFullAccessDescription =>
      'Grant the agent full access without further confirmation.';

  @override
  String get chatPermissionAllowCommandDescription =>
      'Do not ask again for matching commands in this project';

  @override
  String get chatPermissionAllowCommand => 'Always allow this command';

  @override
  String get chatPermissionAllowForProject => 'Always allow in this project';

  @override
  String get chatPermissionCuaAllowForProject =>
      'Always allow Computer Use in this project';

  @override
  String get chatPermissionCuaAllowForProjectDescription =>
      'Do not ask again for official Computer Use actions in this project';

  @override
  String get chatPermissionDeny => 'Deny';

  @override
  String get chatPermissionDenyAlways => 'Always deny';

  @override
  String get chatPermissionFiles => 'Files';

  @override
  String get chatPermissionKeyboardHint =>
      'Use Tab / arrow keys to choose, then press Enter to confirm';

  @override
  String get chatPermissionScopeCommandPrefix => 'Command prefix';

  @override
  String get chatPermissionScopeExactCommand => 'Exact command only';

  @override
  String get chatPermissionWorkflowTitle => 'Run this workflow?';

  @override
  String get chatPermissionWorkflowShowScript => 'Show full script';

  @override
  String get chatPermissionWorkflowHideScript => 'Hide full script';

  @override
  String get chatPermissionWorkflowRefine => 'Refine';

  @override
  String get chatPermissionWorkflowRefinePlaceholder =>
      'Describe how the workflow should change…';

  @override
  String get chatPermissionWorkflowAllowForSession =>
      'Always allow in this session';

  @override
  String get chatPermissionWorkflowAllowForSessionDescription =>
      'Do not ask again for workflows in this session';

  @override
  String get chatPermissionWorkflowAmendTitle => 'Amend this workflow?';

  @override
  String get chatPermissionWorkflowAmends => 'Amends run';

  @override
  String get chatPermissionWorkflowAmendsRunning =>
      'still running, will be stopped';

  @override
  String get chatPermissionWorkflowAmendsScriptUnchanged => 'script unchanged';

  @override
  String chatPermissionWorkflowSubagentModel(String model) {
    return 'Subagents run on $model';
  }

  @override
  String chatPermissionWorkflowSubagentModelDefault(String model) {
    return 'By default, subagents run on $model';
  }

  @override
  String get chatPermissionWorkflowSettingsModelLead => 'Subagents run on';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalog =>
      'Subagents stay on the session model';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalogReason =>
      'this agent has no model catalog';

  @override
  String get chatPermissionWorkflowSettingsModelLeadDefault =>
      'By default, subagents run on';

  @override
  String get chatPermissionWorkflowSettingsModelNoCatalogDefault =>
      'By default, subagents stay on the session model';

  @override
  String get chatPermissionWorkflowSettingsLimitLead => 'At most';

  @override
  String get chatPermissionWorkflowSettingsLimitTrail => 'subagents at once';

  @override
  String get chatPermissionWorkflowSettingsLimitNone => 'no limit of its own';

  @override
  String chatPermissionWorkflowSettingsWas(String value) {
    return 'was $value';
  }

  @override
  String get chatPermissionWorkflowSettingsReset =>
      'Back to the proposed value';

  @override
  String get chatPermissionWorkflowAllowOnceAdjusted =>
      'Run once with the adjusted settings';

  @override
  String get chatPermissionWorkflowAllowForSessionAdjusted =>
      'This run with the adjusted settings; later runs are not asked and carry their own';

  @override
  String get chatPermissionWorkflowSavedBadge => 'Saved workflow';

  @override
  String get chatPermissionWorkflowSavedScopeProject => 'project';

  @override
  String get chatPermissionWorkflowSavedArgs => 'Arguments';

  @override
  String get chatPermissionWorkflowSaveTitle =>
      'Save this workflow to the project?';

  @override
  String get chatPermissionWorkflowSaveOverwriteTitle =>
      'Overwrite the existing saved workflow?';

  @override
  String get chatPermissionWorkflowSaveOverwriteHint =>
      'A workflow with this name already exists at this path. Saving replaces the whole file.';

  @override
  String get chatPermissionWorkflowSavePath => 'Path';

  @override
  String get chatPermissionWorkflowSaveDescription => 'Description';

  @override
  String get chatPermissionWorkflowSaveWhenToUse => 'When to use';

  @override
  String get chatPermissionWorkflowSaveArgs => 'Arguments';

  @override
  String get chatPermissionWorkflowSaveArgsName => 'Name';

  @override
  String get chatPermissionWorkflowSaveArgsType => 'Type';

  @override
  String get chatPermissionWorkflowSaveArgsRequired => 'Required';

  @override
  String get chatPermissionWorkflowSaveArgsRequiredYes => 'Required';

  @override
  String get chatPermissionWorkflowSaveArgsRequiredNo => 'Optional';

  @override
  String get chatPermissionWorkflowSaveArgsDefault => 'Default';

  @override
  String get chatPermissionWorkflowSaveArgsShowFewer => 'Show fewer arguments';

  @override
  String get chatPermissionWorkflowSaveShowMore => 'Show more';

  @override
  String get chatPermissionWorkflowSaveShowLess => 'Show less';

  @override
  String get chatInteractionOriginSubagent => 'Subagent';

  @override
  String chatInteractionOriginSubagentTitle(String agentType) {
    return 'Request from subagent: $agentType';
  }

  @override
  String chatInteractionOriginSubagentNamed(String description) {
    return 'Subagent · $description';
  }

  @override
  String chatInteractionOriginSubagentTitleNamed(
      String agentType, String description) {
    return 'Request from subagent: $agentType · $description';
  }

  @override
  String get chatCuaPermissionOpenAccessibility =>
      'Open Accessibility Settings';

  @override
  String get chatCuaPermissionOpenScreenRecording => 'Open Screen Recording';

  @override
  String get chatCuaPermissionOpening => 'Opening...';

  @override
  String chatCuaPermissionOpenFailed(String error) {
    return 'Could not open CUA permissions: $error';
  }

  @override
  String get chatElicitationTitle => 'Input required';

  @override
  String get chatElicitationKeyboardHint =>
      'Use Tab / arrow keys to choose, then Enter or Space to select';

  @override
  String get chatElicitationCustomAnswer => 'Custom answer';

  @override
  String get chatElicitationCustomAnswerPlaceholder => 'Enter your answer...';

  @override
  String get chatElicitationNoAnswerProvided => 'No answer provided';

  @override
  String get chatElicitationNoQuestions => 'No questions available.';

  @override
  String get chatElicitationDismiss => 'Dismiss';

  @override
  String get chatElicitationContinue => 'Continue';

  @override
  String get chatElicitationReview => 'Review';

  @override
  String get chatElicitationSubmit => 'Submit';

  @override
  String get chatElicitationPreviousQuestion => 'Previous question';

  @override
  String get chatElicitationNextQuestion => 'Next question';

  @override
  String chatElicitationCountdownSeconds(num seconds) {
    return '${seconds}s';
  }

  @override
  String get chatElicitationExpandQuestion => 'Expand question';

  @override
  String get chatElicitationCollapseQuestion => 'Collapse question';

  @override
  String get chatElicitationExpandDialog => 'Expand question dialog';

  @override
  String get chatElicitationCollapseDialog => 'Collapse question dialog';

  @override
  String get chatElicitationPlanApprovalApprove => 'Approve';

  @override
  String get chatElicitationPlanApprovalApproveDescription =>
      'Exit plan mode and start implementation.';

  @override
  String get chatAskQuestionAsking => 'Asking questions';

  @override
  String get chatAskQuestionAsked => 'Asked';

  @override
  String get chatAskQuestionNoAnswerProvided => 'No answer provided';

  @override
  String get chatAskQuestionAutoContinued =>
      'No answer; continued automatically';

  @override
  String get chatPermissionAllowOnceDescription => 'Allow only this time';

  @override
  String get chatPermissionAllowAlwaysDescriptionCommand =>
      'Do not ask again for the same command';

  @override
  String get chatPermissionAllowAlwaysDescriptionFile =>
      'Do not ask again for the same file operation';

  @override
  String get chatPermissionAllowAlwaysDescriptionGeneric =>
      'Do not ask again for the same permission request';

  @override
  String get chatPermissionDenyOnceDescription => 'Reject it for now';

  @override
  String get chatPermissionDenyAlwaysDescriptionCommand =>
      'Always reject the same command in the future';

  @override
  String get chatPermissionDenyAlwaysDescriptionFile =>
      'Always reject the same file operation in the future';

  @override
  String get chatPermissionDenyAlwaysDescriptionGeneric =>
      'Always reject the same permission request in the future';

  @override
  String get chatPermissionFileChangeAdd => 'Create';

  @override
  String get chatPermissionFileChangeUpdate => 'Edit';

  @override
  String chatPermissionFileChangeAddMany(num count) {
    return 'Creates $count files';
  }

  @override
  String chatPermissionFileChangeUpdateMany(num count) {
    return 'Updates $count files';
  }

  @override
  String chatPermissionFileChangeMixedMany(num count) {
    return 'Update $count files';
  }

  @override
  String get modeDefault => 'Default';

  @override
  String get modePlan => 'Plan';

  @override
  String get modeAcceptEdits => 'Accept edits';

  @override
  String get modeLabelGlmDefault => 'Default';

  @override
  String get modeLabelGlmBuild => 'Ask before changes';

  @override
  String get modeLabelGlmEdit => 'Edit automatically';

  @override
  String get modeLabelGlmPlan => 'Plan mode';

  @override
  String get modeLabelGlmGuarded => 'Autonomous mode';

  @override
  String get modeDescriptionGlmGuarded => 'Ask when there’s risk';

  @override
  String get modeLabelGlmTwop => '2P Mode';

  @override
  String get modeDescriptionGlmTwop =>
      'Analyze a remote database (read-only) with SQL tools.';

  @override
  String get modeLabelGlmYolo => 'Full access';

  @override
  String get modeDescriptionGlmDefault => 'Use default confirmations.';

  @override
  String get modeDescriptionGlmBuild => 'Ask before file changes.';

  @override
  String get modeDescriptionGlmEdit => 'Edit files automatically.';

  @override
  String get modeDescriptionGlmPlan => 'Plan before editing.';

  @override
  String get modeDescriptionGlmYolo => 'Run with fewer confirmations.';

  @override
  String get todoPanelTitle => 'Todo';

  @override
  String get todoPanelCurrentTask => 'Current task';

  @override
  String get todoPanelCompleted => 'Todo completed';

  @override
  String get todoPanelToggle => 'Toggle todo panel';

  @override
  String get planToolPanelBadge => 'Plan panel';

  @override
  String get planToolPanelPlanTab => 'Plan';

  @override
  String get planToolPanelRawTab => 'Raw';

  @override
  String planToolPanelCurrentMode(String mode) {
    return 'Mode $mode';
  }

  @override
  String get planToolPanelModeActions => 'Switch mode';

  @override
  String planToolPanelModeSwitchFailed(String message) {
    return 'Failed to switch modes: $message';
  }

  @override
  String get planToolPanelEmpty => 'No structured steps yet.';

  @override
  String get planToolPanelExpand => 'Expand plan';

  @override
  String get planToolPanelCollapse => 'Collapse plan';

  @override
  String get planToolPanelCopy => 'Copy plan';

  @override
  String get planToolPanelCopied => 'Plan copied';

  @override
  String get planToolPanelOpen => 'Open plan in side pane';

  @override
  String get planToolPanelViewFull => 'View full plan';

  @override
  String get planToolPanelSyncing => 'Syncing plan…';

  @override
  String get planToolGuidanceEnterMode => 'Entered plan mode';

  @override
  String get chatPermissionSwitchModePlaceholder => 'Implementation plan';

  @override
  String get zcodeUnavailable => 'AI agent not available';

  @override
  String get zcodeInitFailed => 'Failed to start AI agent';

  @override
  String get zcodeErrorTASKOWNEDBYOTHERHOST =>
      'This task is already running in another connected view.';

  @override
  String get zcodeErrorSTALETASKOWNERCOMMAND =>
      'This action belongs to an older run and was ignored.';

  @override
  String get zcodeErrorNOACTIVETASKOWNER =>
      'No active task owner is available for this action.';

  @override
  String get zcodeErrorOWNERCOMMANDFAILED =>
      'The task owner could not complete this action.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTATTACHMENTTOOLARGE =>
      'Current attachments are too large for one request. Remove or compress attachments and try again.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTIMAGETOOLARGE =>
      'Current image attachments are too large. Remove or compress images and try again.';

  @override
  String get zcodeErrorMEDIABUDGETCURRENTVIDEOTOOLARGE =>
      'Current video attachments are too large. Remove or compress videos and try again.';

  @override
  String get zcodeErrorZCODERUNTIMEMODELUNAVAILABLE =>
      'The current model is no longer available. Select an available model from the current model list to continue.';

  @override
  String get zcodeErrorZCODEBIGMODELTEAMPLANMEMBERREQUIRED =>
      'The current model is unavailable. Check whether the current account has been added to the project member list.';

  @override
  String zcodeErrorCLAUDEUNKNOWNCOMMAND(String command) {
    return 'Claude Code does not recognize $command. Check the command name, or switch to an Agent/skill that supports it and try again.';
  }

  @override
  String zcodeErrorCLAUDEUNKNOWNCOMMANDWITHARGS(String args, String command) {
    return 'Claude Code does not recognize $command (args: $args). Check the command name, or switch to an Agent/skill that supports it and try again.';
  }

  @override
  String get zcodeErrorProviderBusiness1006 =>
      'Your login session has expired. Please sign in again.';

  @override
  String get zcodeErrorProviderBusiness1005 =>
      'Today\'s free plan quota has been used up. Upgrade to continue now, or wait for the quota to reset.';

  @override
  String get zcodeErrorProviderBusiness3006 =>
      'The current model is not included in this plan. Switch to an allowed model and try again.';

  @override
  String get zcodeErrorProviderBusiness3002 =>
      'You\'re sending requests too quickly. Please try again later.';

  @override
  String get zcodeErrorProviderBusiness3001 =>
      'The request parameters are invalid. Check the input and try again.';

  @override
  String get zcodeErrorProviderBusiness3008 =>
      'The system is busy. Please switch models, upgrade your account, or try again later.';

  @override
  String get zcodeErrorProviderBusiness3009 =>
      'The system is busy. Please switch models, upgrade your account, or try again later.';

  @override
  String get zcodeErrorProviderBusiness3010 =>
      'The system is busy. Please switch models, upgrade your account, or try again later.';

  @override
  String get zcodeErrorProviderBusiness3102 =>
      'This run exceeded the maximum single-run time. Create a new off-peak task to continue.';

  @override
  String get zcodeErrorProviderBusiness2007 =>
      'The upstream service is temporarily unavailable. Please try again later.';

  @override
  String get zcodeErrorProviderBusiness429 =>
      'You\'re sending requests too quickly. Please try again later.';

  @override
  String get debugInfoTaskId => 'Task ID';

  @override
  String get debugInfoTraceId => 'Trace ID';

  @override
  String get debugInfoSessionId => 'Session ID';

  @override
  String get debugInfoProvider => 'Provider';

  @override
  String get debugInfoCopied => 'Copied';

  @override
  String get resourceManagerTitle => 'Resource manager';

  @override
  String get resourceManagerLoading => 'Reading resource usage...';

  @override
  String get resourceManagerUnavailable =>
      'Resource manager bridge is unavailable';

  @override
  String get resourceManagerCpu => 'CPU';

  @override
  String get resourceManagerMemory => 'Memory';

  @override
  String get resourceManagerNetwork => 'Network';

  @override
  String get resourceManagerNetworkDescription =>
      'Records local app requests while this window is open. Keeps the latest 1,000.';

  @override
  String get resourceManagerNetworkFilter =>
      'Filter by URL, process, PID or method';

  @override
  String get resourceManagerNetworkClear => 'Clear';

  @override
  String get resourceManagerNetworkUnavailable =>
      'Network requests are unavailable';

  @override
  String get resourceManagerNetworkPrevious => 'Previous';

  @override
  String get resourceManagerNetworkNext => 'Next';

  @override
  String get resourceManagerNetworkTime => 'Time';

  @override
  String get resourceManagerNetworkProcess => 'Process / PID';

  @override
  String get resourceManagerNetworkMethod => 'Method';

  @override
  String get resourceManagerNetworkEmpty => 'Waiting for new network requests…';

  @override
  String get resourceManagerNetworkNoMatches => 'No matching requests';

  @override
  String get resourceManagerStorage => 'Storage';

  @override
  String get resourceManagerAppUsage => 'Reev';

  @override
  String get resourceManagerSystemUsage => 'System';

  @override
  String get resourceManagerCategoryBase => 'Base services';

  @override
  String get resourceManagerCategoryBuiltinPlugin => 'Built-in plugins';

  @override
  String get resourceManagerCategoryCommunityPlugin => 'Community plugins';

  @override
  String get resourceManagerEmpty => 'No processes';

  @override
  String get resourceManagerSampling => 'Sampling metrics';

  @override
  String get resourceManagerColumnProcess => 'Process';

  @override
  String get resourceManagerColumnPid => 'PID';

  @override
  String get feedbackCenterTitle => 'Feedback';

  @override
  String get feedbackCenterDescription =>
      'Describe the issue and track progress after submitting.';

  @override
  String get feedbackCenterSubmitTitle => 'Submit feedback';

  @override
  String get feedbackCenterTicketsTitle => 'My feedback';

  @override
  String get feedbackCenterBackToSubmit => 'Back to submit feedback';

  @override
  String get feedbackCenterSubmitTab => 'Submit';

  @override
  String get feedbackCenterTicketsTab => 'My feedback';

  @override
  String get feedbackBackgroundTitle => 'Submitting feedback';

  @override
  String get feedbackBackgroundOpen => 'Open feedback submission details';

  @override
  String get feedbackBackgroundOpenDetail => 'Open details';

  @override
  String get feedbackBackgroundDefaultDetail =>
      'Feedback submission continues and stops if you quit the app';

  @override
  String get feedbackBackgroundExpand => 'Expand feedback submission status';

  @override
  String get feedbackBackgroundCollapse =>
      'Collapse feedback submission status';

  @override
  String get feedbackBackgroundDismiss => 'Hide feedback submission status';

  @override
  String get feedbackBackgroundPauseLogs => 'Pause logs';

  @override
  String get feedbackModulePluginMcp => 'Plugin / MCP';

  @override
  String get feedbackModuleAgentTaskFailed => 'Agent task failed';

  @override
  String get feedbackModuleModelConfigApiKey => 'Model configuration / API key';

  @override
  String get feedbackModuleModelCallError => 'Model call error';

  @override
  String get feedbackModulePermissionConfigSave =>
      'Permissions / settings save';

  @override
  String get feedbackModuleSshConnectionFailed => 'SSH connection failed';

  @override
  String get feedbackModuleWslConnectionFailed => 'WSL connection failed';

  @override
  String get feedbackModuleUiLayoutInteraction => 'UI layout / interaction';

  @override
  String get feedbackModuleModelSlowQuota => 'Slow model response / quota';

  @override
  String get feedbackModuleCrashInternalError => 'Crash / Internal error';

  @override
  String get feedbackModuleDocsUsage => 'Docs / usage question';

  @override
  String get feedbackModuleOther => 'Other';

  @override
  String get feedbackStatusPendingReview => 'Submitted';

  @override
  String get feedbackStatusNeedInfo => 'Need more info';

  @override
  String get feedbackStatusAccepted => 'Accepted';

  @override
  String get feedbackStatusClosedByReply => 'Closed after reply';

  @override
  String get feedbackStatusCompleted => 'Completed';

  @override
  String get feedbackStatusRejected => 'Rejected';

  @override
  String get feedbackStatusInDevelopment => 'In development';

  @override
  String get feedbackStatusResolved => 'Resolved';

  @override
  String get feedbackStatusReleased => 'Released';

  @override
  String get feedbackStatusHintPendingReview =>
      'We received it and will handle it soon.';

  @override
  String get feedbackStatusHintNeedInfo =>
      'We need a bit more information. Check the team reply below.';

  @override
  String get feedbackStatusHintAccepted =>
      'Your feedback was accepted. We will schedule a fix or improvement.';

  @override
  String get feedbackStatusHintClosedByReply =>
      'The product team replied and closed this feedback. Submit a new one if the issue remains.';

  @override
  String get feedbackStatusHintArchived =>
      'The product team replied and closed this feedback. Submit a new one if the issue remains.';

  @override
  String get feedbackStatusHintRejected =>
      'This feedback is not planned for now. You can check the explanation below.';

  @override
  String get feedbackStatusHintInDevelopment =>
      'We are working on it. Updates will appear below.';

  @override
  String get feedbackStatusHintResolved =>
      'The issue has been fixed and is waiting for release.';

  @override
  String get feedbackStatusHintReleased =>
      'The related fix or improvement is live. Thanks for the feedback.';

  @override
  String get feedbackTimeJustNow => 'just now';

  @override
  String feedbackTimeMinutesAgo(num count) {
    return '$count min ago';
  }

  @override
  String feedbackTimeHoursAgo(num count) {
    return '$count hr ago';
  }

  @override
  String feedbackTimeDaysAgo(num count) {
    return '$count day(s) ago';
  }

  @override
  String feedbackTimeSubmittedAt(String time) {
    return 'Submitted $time';
  }

  @override
  String get feedbackTitleFallback => 'User feedback';

  @override
  String get feedbackSubmitNotReported => 'Not reported';

  @override
  String get feedbackTicketsNewFeedback => 'New feedback';

  @override
  String get feedbackTicketsBackToList => 'Back to list';

  @override
  String get feedbackTicketsEmptyTitle => 'No feedback yet';

  @override
  String get feedbackTicketsEmptyDescription =>
      'Send a note whenever you run into an issue. We will sync progress here.';

  @override
  String get feedbackTicketsEmptyAction => 'Submit feedback';

  @override
  String get feedbackTicketsPlaceholderTitle =>
      'Select feedback to view details';

  @override
  String get feedbackTicketsPlaceholderDescription =>
      'Replies from our team will appear here. You can also add reproduction steps, screenshots, or logs in the details.';

  @override
  String get feedbackTicketsGroupLast24h => 'Last 24 hours';

  @override
  String get feedbackTicketsGroupLast7d => 'Last 7 days';

  @override
  String get feedbackTicketsGroupEarlier => 'Earlier';

  @override
  String get feedbackTicketsColumnStatus => 'Status';

  @override
  String get feedbackTicketsColumnDescription => 'Issue description';

  @override
  String get feedbackTicketsColumnId => 'ID';

  @override
  String get feedbackTicketsIssuePrefix => 'Issue #';

  @override
  String get feedbackDetailNoActivity => 'No activity yet';

  @override
  String get feedbackDetailIssueCopy => 'Copy issue ID';

  @override
  String get feedbackDetailIssueCopied => 'Issue ID copied';

  @override
  String get feedbackDetailIssueCopyFailed => 'Failed to copy issue ID';

  @override
  String get feedbackDetailViewFullProcess => 'View full process';

  @override
  String get feedbackDetailYourDescription => 'Your description';

  @override
  String get feedbackProcessBackToDetail => 'Back to details';

  @override
  String get feedbackProcessTitle => 'Process';

  @override
  String get feedbackProcessCurrentLatest => 'Latest:';

  @override
  String get feedbackProgressTitle => 'Progress';

  @override
  String get feedbackProgressCurrentHandler => 'Current handler:';

  @override
  String get feedbackProgressAssigneeDev => 'Developer';

  @override
  String get feedbackProgressAssigneeUnassigned => 'Unassigned';

  @override
  String get feedbackProgressStageSubmitted => 'Submitted';

  @override
  String get feedbackProgressStageReviewing => 'Reviewing';

  @override
  String get feedbackProgressStageInProgress => 'In progress';

  @override
  String get feedbackProgressStageDone => 'Done';

  @override
  String get feedbackProgressStageClosed => 'Closed';

  @override
  String feedbackTimelineStepCount(num count) {
    return '$count step(s)';
  }

  @override
  String feedbackTimelineLatestUpdate(String time) {
    return 'Updated $time';
  }

  @override
  String get feedbackTimelineSyncWhenUpdated => 'Updates will sync here';

  @override
  String get feedbackTimelineOfficialReply => 'Team reply';

  @override
  String get feedbackTimelineYourSupplement => 'You added information';

  @override
  String get feedbackTimelineEmpty =>
      'No activity yet. We will notify you here when there is progress.';

  @override
  String feedbackTimelineDuration(String time) {
    return 'Took $time';
  }

  @override
  String get feedbackTimelineAssignedToDev => 'Assigned to development';

  @override
  String get feedbackTimelineEventSubmitted => 'Feedback submitted';

  @override
  String get feedbackTimelineEventProgressUpdated => 'Progress updated';

  @override
  String get feedbackTimelineEventConclusion => 'Conclusion added';

  @override
  String get feedbackTimelineEventFullLogUploaded =>
      'Full logs uploaded; feedback submitted';

  @override
  String feedbackTimelineEventStatusChanged(String status) {
    return 'Status changed to $status';
  }

  @override
  String feedbackTimelineEventAgentSubmitted(String name) {
    return '$name submitted feedback via Agent';
  }

  @override
  String feedbackTimelineEventProgressUpdatedWithStatus(
      String message, String status) {
    return 'Progress updated (status to $status): $message';
  }

  @override
  String feedbackTimelineEventProgressUpdatedWithMessage(String message) {
    return 'Progress updated: $message';
  }

  @override
  String feedbackTimelineEventMarkedStatus(String message, String status) {
    return 'Marked as $status: $message';
  }

  @override
  String get feedbackActorUser => 'User';

  @override
  String get feedbackActorProductManager => 'Product manager';

  @override
  String get feedbackActorDev => 'Developer';

  @override
  String get feedbackDurationInstant => 'Instant';

  @override
  String get feedbackDurationLessThanMinute => 'Less than 1 min';

  @override
  String feedbackDurationMinutes(num count) {
    return '$count min';
  }

  @override
  String feedbackDurationHours(num count) {
    return '$count hr';
  }

  @override
  String feedbackDurationDays(num count) {
    return '$count day(s)';
  }

  @override
  String get feedbackSupplementTitle => 'Additional information';

  @override
  String get feedbackSupplementDescription =>
      'Add reproduction steps, screenshot notes, log snippets, or more clues here.';

  @override
  String get feedbackSupplementContinueTitle => 'Add more information';

  @override
  String get feedbackSupplementContinueDescription =>
      'You can add reproduction steps, screenshot notes, log snippets, or new clues while viewing the process.';

  @override
  String feedbackSupplementAttachmentTooLarge(String name) {
    return '$name is over 100 MB and cannot be uploaded yet.';
  }

  @override
  String get feedbackSupplementAttachment => 'Attachment';

  @override
  String feedbackSupplementUploadedAttachments(String names) {
    return 'Attachments: $names';
  }

  @override
  String get feedbackSupplementAddAttachment => 'Add attachment';

  @override
  String get feedbackSupplementPlaceholder =>
      'Add more details, paste a screenshot, or add a local file...';

  @override
  String feedbackSupplementRemoveAttachment(String name) {
    return 'Remove $name';
  }

  @override
  String get feedbackSupplementAttachmentHint =>
      'Supports pasted screenshots or local files. Each attachment must be under 100 MB.';

  @override
  String get feedbackSupplementSending => 'Sending';

  @override
  String get feedbackSupplementSend => 'Send update';

  @override
  String get feedbackTypeBugLabel => 'Bug';

  @override
  String get feedbackTypeBugDescription =>
      'Errors, crashes, or unexpected behavior';

  @override
  String get feedbackTypeUsageLabel => 'How-to help';

  @override
  String get feedbackTypeUsageDescription => 'Unclear steps or configuration';

  @override
  String get feedbackTypeFeatureLabel => 'Suggestion';

  @override
  String get feedbackTypeFeatureDescription =>
      'New capabilities or UX improvements';

  @override
  String get feedbackTypePerformanceLabel => 'Slow performance';

  @override
  String get feedbackTypePerformanceDescription =>
      'Lag, slow response, or resource issues';

  @override
  String get feedbackSeverityP1HighLabel => 'Cannot use it';

  @override
  String get feedbackSeverityP2MediumLabel => 'Affects usage';

  @override
  String get feedbackSeverityP3LowLabel => 'Minor issue/suggestion';

  @override
  String get feedbackSubmitBugSectionTitle => 'What happened?';

  @override
  String get feedbackSubmitBugTitleLabel => 'Title';

  @override
  String get feedbackSubmitBugTitlePlaceholder =>
      'Example: SSH connection fails';

  @override
  String get feedbackSubmitBugDescriptionLabel => 'Details';

  @override
  String get feedbackSubmitBugDescriptionPlaceholder =>
      'Describe what you ran into: where you clicked, what happened, what you expected, and whether there was an error. We keep your original description and analyze it after submission.';

  @override
  String get feedbackSubmitBugHelper1 => 'Location';

  @override
  String get feedbackSubmitBugHelper2 => 'Steps to reproduce';

  @override
  String get feedbackSubmitBugHelper3 => 'Expected result';

  @override
  String get feedbackSubmitBugHelper4 => 'Actual result / error';

  @override
  String get feedbackSubmitBugSupplementalDescription => '';

  @override
  String get feedbackSubmitBugScreenshotHint =>
      'Paste a screenshot, or add a local screenshot as an attachment.';

  @override
  String get feedbackSubmitBugMissingTitle => 'Please enter a title';

  @override
  String get feedbackSubmitBugMissingDescription => 'Please describe the issue';

  @override
  String get feedbackSubmitUsageSectionTitle => 'Where are you stuck?';

  @override
  String get feedbackSubmitUsageTitleLabel => 'Question title';

  @override
  String get feedbackSubmitUsageTitlePlaceholder =>
      'Example: Not sure how to configure a remote connection';

  @override
  String get feedbackSubmitUsageDescriptionLabel => 'Blocked step';

  @override
  String get feedbackSubmitUsageDescriptionPlaceholder =>
      'Describe what you are trying to do, where you got stuck, what prompt you saw, and how you want us to explain or guide you.';

  @override
  String get feedbackSubmitUsageHelper1 => 'Current task';

  @override
  String get feedbackSubmitUsageHelper2 => 'Blocked step';

  @override
  String get feedbackSubmitUsageHelper3 => 'What you tried';

  @override
  String get feedbackSubmitUsageHelper4 => 'Help needed';

  @override
  String get feedbackSubmitUsageSupplementalDescription =>
      'Module and model help us locate documentation, guidance, or default configuration issues.';

  @override
  String get feedbackSubmitUsageScreenshotHint =>
      'You can paste a screenshot of the blocked screen.';

  @override
  String get feedbackSubmitUsageMissingTitle => 'Please enter a question title';

  @override
  String get feedbackSubmitUsageMissingDescription =>
      'Please describe where you are stuck';

  @override
  String get feedbackSubmitFeatureSectionTitle => 'What would you suggest?';

  @override
  String get feedbackSubmitFeatureTitleLabel => 'Suggestion title';

  @override
  String get feedbackSubmitFeatureTitlePlaceholder =>
      'Example: Support one-click task report export';

  @override
  String get feedbackSubmitFeatureDescriptionLabel => 'Suggestion';

  @override
  String get feedbackSubmitFeatureDescriptionPlaceholder =>
      'Describe what you want added or improved: the scenario, what is inconvenient now, the ideal behavior, and what it would save you.';

  @override
  String get feedbackSubmitFeatureHelper1 => 'Scenario';

  @override
  String get feedbackSubmitFeatureHelper2 => 'Current friction';

  @override
  String get feedbackSubmitFeatureHelper3 =>
      'Expected capability / interaction';

  @override
  String get feedbackSubmitFeatureHelper4 => 'Value';

  @override
  String get feedbackSubmitFeatureSupplementalDescription =>
      'Choose a module so we can assess priority and impact.';

  @override
  String get feedbackSubmitFeatureScreenshotHint =>
      'You can attach a reference screenshot, sketch, or current awkward screen.';

  @override
  String get feedbackSubmitFeatureMissingTitle =>
      'Please enter a suggestion title';

  @override
  String get feedbackSubmitFeatureMissingDescription =>
      'Please describe the suggestion';

  @override
  String get feedbackSubmitPerformanceSectionTitle => 'What feels slow?';

  @override
  String get feedbackSubmitPerformanceTitleLabel => 'Performance issue title';

  @override
  String get feedbackSubmitPerformanceTitlePlaceholder =>
      'Example: Task list opens slowly';

  @override
  String get feedbackSubmitPerformanceDescriptionLabel => 'Where it is slow';

  @override
  String get feedbackSubmitPerformanceDescriptionPlaceholder =>
      'Describe which operation is slow, how slow it feels, whether it happens every time, and the approximate data or task size.';

  @override
  String get feedbackSubmitPerformanceHelper1 => 'Operation';

  @override
  String get feedbackSubmitPerformanceHelper2 => 'Delay felt';

  @override
  String get feedbackSubmitPerformanceHelper3 => 'Stable reproduction';

  @override
  String get feedbackSubmitPerformanceHelper4 => 'Task scale / data size';

  @override
  String get feedbackSubmitPerformanceSupplementalDescription =>
      'Performance reports attach logs by default. Module and model help locate the slow path.';

  @override
  String get feedbackSubmitPerformanceScreenshotHint =>
      'You can attach loading, stuck, or resource-usage screenshots.';

  @override
  String get feedbackSubmitPerformanceMissingTitle =>
      'Please enter a performance issue title';

  @override
  String get feedbackSubmitPerformanceMissingDescription =>
      'Please describe what is slow';

  @override
  String get feedbackSubmitTemplateBugProblem => 'Problem:';

  @override
  String get feedbackSubmitTemplateBugSteps => 'Steps:';

  @override
  String get feedbackSubmitTemplateBugExpected => 'Expected result:';

  @override
  String get feedbackSubmitTemplateBugActual => 'Actual result / error:';

  @override
  String get feedbackSubmitTemplateUsageTask => 'Current task:';

  @override
  String get feedbackSubmitTemplateUsageBlockedStep => 'Blocked step:';

  @override
  String get feedbackSubmitTemplateUsageTried => 'What you tried:';

  @override
  String get feedbackSubmitTemplateUsageHelp => 'Help needed:';

  @override
  String get feedbackSubmitTemplateFeatureScenario => 'Scenario:';

  @override
  String get feedbackSubmitTemplateFeatureCurrentPain => 'Current friction:';

  @override
  String get feedbackSubmitTemplateFeatureExpected =>
      'Expected capability / interaction:';

  @override
  String get feedbackSubmitTemplatePerformanceAction => 'Operation:';

  @override
  String get feedbackSubmitTemplatePerformanceDelay => 'Delay felt:';

  @override
  String get feedbackSubmitTemplatePerformanceReproducible =>
      'Stable reproduction:';

  @override
  String feedbackSubmitTemplateOccurredAt(String timestamp) {
    return 'Time: $timestamp';
  }

  @override
  String get feedbackSubmitTemplateOccurredAtPrefix => 'Time:';

  @override
  String feedbackSubmitTemplateProposedAt(String timestamp) {
    return 'Proposed at: $timestamp';
  }

  @override
  String get feedbackSubmitTemplateProposedAtPrefix => 'Proposed at:';

  @override
  String get feedbackSubmitTemplateSectionErrorHeading =>
      'I encountered an error during use. Please help investigate.';

  @override
  String get feedbackSubmitTemplateSectionErrorSummary => 'Error Summary';

  @override
  String feedbackSubmitTemplateSectionErrorSummaryLine(String message) {
    return 'Error Summary: $message';
  }

  @override
  String get feedbackSubmitTemplateSectionErrorDetail => 'Error Details';

  @override
  String feedbackSubmitTemplateSectionErrorTraceId(String traceId) {
    return 'TraceID: $traceId';
  }

  @override
  String get feedbackSubmitTemplateSectionCopyErrorHeading => 'Reev Error Info';

  @override
  String get feedbackSubmitTemplateSectionNotProvided => 'Not provided';

  @override
  String get feedbackSubmitTemplateSectionRemoteLogEmpty =>
      'No connection logs captured';

  @override
  String feedbackSubmitTemplateSectionTaskFeedbackTitle(String title) {
    return 'Feedback about task: $title';
  }

  @override
  String get feedbackSubmitTemplateSectionRemoteConnectFailed =>
      'Remote connection failed';

  @override
  String get feedbackSubmitTemplateSectionTaskHeading =>
      'I encountered a problem with this task. Please help investigate.';

  @override
  String get feedbackSubmitTemplateSectionTaskInfo => 'Task Info';

  @override
  String feedbackSubmitTemplateSectionTaskTitle(String title) {
    return 'Task title: $title';
  }

  @override
  String feedbackSubmitTemplateSectionTaskId(String id) {
    return 'Task ID: $id';
  }

  @override
  String feedbackSubmitTemplateSectionTaskWorkspace(String path) {
    return 'Workspace: $path';
  }

  @override
  String feedbackSubmitTemplateSectionTaskSessionPath(String path) {
    return 'Task session: $path';
  }

  @override
  String feedbackSubmitTemplateSectionTaskLogPath(String path) {
    return 'Task log: $path';
  }

  @override
  String get feedbackSubmitTemplateSectionProblem => 'Issue';

  @override
  String get feedbackSubmitTemplateSectionWhatDoing => 'What I Was Doing';

  @override
  String get feedbackSubmitTemplateSectionExpectedResult => 'Expected result';

  @override
  String get feedbackSubmitTemplateSectionSupplement => 'Please describe:';

  @override
  String get feedbackSubmitTemplateSectionRemoteHeading =>
      'An error occurred during remote connection. Please help investigate.';

  @override
  String get feedbackSubmitTemplateSectionRemoteLog =>
      'Connection logs (last 30)';

  @override
  String get feedbackSubmitTemplateSectionRemoteEnvironment =>
      'Environment I Was Connecting To';

  @override
  String get feedbackSubmitTemplateSectionFeatureSource => 'Source';

  @override
  String get feedbackSubmitTypeLabel => 'Feedback type';

  @override
  String get feedbackSubmitTypeHint =>
      'Changing it updates the description guide below';

  @override
  String get feedbackSubmitSimpleDescriptionTitle => 'Issue description';

  @override
  String get feedbackSubmitSimpleDescriptionLabel => 'Description';

  @override
  String get feedbackSubmitSimpleDescriptionPlaceholder =>
      'Describe the issue, where it happened, what you expected, or what you want improved.';

  @override
  String get feedbackSubmitSimpleScreenshotTitle => 'Screenshots';

  @override
  String get feedbackSubmitSimpleScreenshotHint =>
      'Paste, drag images here, or choose files.';

  @override
  String get feedbackSubmitSimpleScreenshotPrivacyHint =>
      'Please check images for private information before uploading.';

  @override
  String get feedbackSubmitSimpleContactTitle => 'Contact';

  @override
  String get feedbackSubmitSimpleLogsTitle => 'Logs';

  @override
  String get feedbackSubmitSimpleLogsLabel => 'Upload diagnostic logs';

  @override
  String get feedbackSubmitSimpleLogsHint =>
      'On by default; you can turn it off. Uploads today\'s diagnostic logs, a safe projection of CLI configuration, and today\'s model-call traces; databases are excluded. Automatic redaction may not remove all business information. Please choose carefully.';

  @override
  String get feedbackSubmitSimpleFooterHint =>
      'Track progress later in My feedback.';

  @override
  String get feedbackSubmitMissingDescription =>
      'Please describe the issue first';

  @override
  String get feedbackSubmitAddScreenshot => 'Add screenshot';

  @override
  String get feedbackSubmitRemoveScreenshot => 'Remove';

  @override
  String get feedbackSubmitContactLabel => 'Contact';

  @override
  String get feedbackSubmitContactHint =>
      'Optional, for follow-up. You can also enter another social account.';

  @override
  String get feedbackSubmitContactPlaceholder =>
      'example@domain.com / social account';

  @override
  String get feedbackSubmitSupplementalTitle => 'Additional information';

  @override
  String get feedbackSubmitModuleLabel => 'Module';

  @override
  String get feedbackSubmitSeverityLabel => 'Impact';

  @override
  String get feedbackSubmitModelLabel => 'Current model';

  @override
  String get feedbackSubmitModelUnavailable => 'Model not detected';

  @override
  String get feedbackSubmitContinueUpload => 'Continue upload';

  @override
  String get feedbackSubmitProcessing => 'Processing';

  @override
  String get feedbackSubmitSubmitting => 'Submitting';

  @override
  String get feedbackSubmitSubmit => 'Submit feedback';

  @override
  String get feedbackFeatureRequestTitle => 'Request a feature';

  @override
  String get feedbackFeatureRequestDescriptionLabel => 'Request description';

  @override
  String get feedbackFeatureRequestDescriptionPlaceholder =>
      'Example: I want to save common prompts while a task is running, then insert them with one click later.';

  @override
  String get feedbackFeatureRequestSolutionLabel => 'Expected solution';

  @override
  String get feedbackFeatureRequestSolutionPlaceholder =>
      'Example: Add a quick prompt menu next to the composer with create, edit, and insert actions.';

  @override
  String get feedbackFeatureRequestContactLabel => 'Contact';

  @override
  String get feedbackFeatureRequestReset => 'Reset';

  @override
  String get feedbackFeatureRequestSubmit => 'Submit request';

  @override
  String get feedbackFeatureRequestMissingRequired =>
      'Please fill in the request description and expected solution';

  @override
  String get feedbackFeatureRequestSource =>
      'Workspace Header help menu / Request a feature';

  @override
  String get feedbackFeatureRequestSubmittedToast =>
      'Request submitted. We will review it carefully.';

  @override
  String get feedbackSubmissionConnectingLabel =>
      'Connecting to feedback service';

  @override
  String get feedbackSubmissionConnectingDetail =>
      'Screenshots and logs will continue uploading after the ticket is created';

  @override
  String get feedbackSubmissionCancelingCreateLabel => 'Canceling submission';

  @override
  String get feedbackSubmissionCancelingCreateDetail =>
      'Cancel request received. Stopping ticket creation.';

  @override
  String get feedbackSubmissionCanceledLabel => 'Feedback submission canceled';

  @override
  String get feedbackSubmissionCanceledDetail => 'Feedback submission canceled';

  @override
  String get feedbackSubmissionUploadingScreenshotLabel =>
      'Uploading screenshot';

  @override
  String get feedbackSubmissionSubmittedLabel => 'Feedback submitted';

  @override
  String get feedbackSubmissionSubmittedDetail => 'We will review it soon.';

  @override
  String get feedbackSubmissionSubmittedToast =>
      'Feedback submitted. We will review it soon.';

  @override
  String get feedbackSubmissionFailedLabel => 'Feedback submission failed';

  @override
  String get feedbackSubmissionNetworkErrorDetail =>
      'Could not connect to the feedback service. Check your network, VPN, or proxy settings, then try again.';

  @override
  String get feedbackSubmissionPostCreateNetworkErrorDetail =>
      'Feedback was created, but additional materials failed to upload. Open the existing feedback to add the missing files; do not submit it again.';

  @override
  String get feedbackSubmissionPausingLogLabel => 'Pausing log upload';

  @override
  String get feedbackSubmissionPausingLogDetail =>
      'Cancel request received. Please wait.';

  @override
  String get feedbackSubmissionExportingLogLabel => 'Exporting full logs';

  @override
  String get feedbackSubmissionExportingLogDetail =>
      'This may take a few seconds depending on local log size';

  @override
  String get feedbackSubmissionUploadingLogLabel => 'Uploading full logs';

  @override
  String get feedbackSubmissionLogUploadSuccessLabel => 'Log upload completed';

  @override
  String get feedbackSubmissionLogUploadPausedLabel => 'Log upload paused';

  @override
  String get feedbackSubmissionLogUploadPausedDetail =>
      'Logs are required for investigation. Please continue the upload.';

  @override
  String get feedbackSubmissionPreparingUploadDetail => 'Preparing upload';

  @override
  String get formsLabelsName => 'Name';

  @override
  String get formsLabelsDescription => 'Description';

  @override
  String get formsLabelsColor => 'Color';

  @override
  String get formsLabelsSystemPrompt => 'System Prompt';

  @override
  String get formsPlaceholdersAgentName => 'Enter subagent name';

  @override
  String get formsPlaceholdersAgentDescription => 'Enter subagent description';

  @override
  String get formsPlaceholdersAgentSystemPrompt => 'Enter system prompt';

  @override
  String get formsValidationNameRequired => 'Name is required';

  @override
  String formsValidationNameMinLength(String min) {
    return 'Name must be at least $min characters';
  }

  @override
  String formsValidationNameMaxLength(String max) {
    return 'Name cannot exceed $max characters';
  }

  @override
  String get formsValidationNamePattern =>
      'Name can only contain letters, numbers, and hyphens';

  @override
  String get formsValidationDescriptionRequired => 'Description is required';

  @override
  String get formsValidationSystemPromptRequired => 'System prompt is required';

  @override
  String get formsValidationAgentNameHint =>
      'Letters, numbers, and hyphens only, 3-50 characters';

  @override
  String get formsValidationAgentDescriptionHint =>
      'Briefly describe the subagent\'s purpose';

  @override
  String get formsValidationAgentSystemPromptHint =>
      'Define the subagent\'s behavior and capabilities';

  @override
  String formsValidationFileExists(String fileName) {
    return 'File $fileName already exists';
  }

  @override
  String get taskListCronTaskLabel => 'Scheduled task';

  @override
  String get taskListOffPeakTaskLabel => 'Idle-time task';

  @override
  String taskListWorkflowRunAriaLabel(String name, String status) {
    return 'Workflow run $name: $status';
  }

  @override
  String taskListWorkflowRunMoreRuns(num count) {
    return '+$count more';
  }

  @override
  String taskListWorkflowRunMoreStations(num count) {
    return '+$count';
  }

  @override
  String get taskGroupCronGroupName => 'Scheduled tasks';

  @override
  String get workspaceOpenScheduledSettings => 'Automations';

  @override
  String get settingsAutomationsTitle => 'Automations';

  @override
  String get automationsBreadcrumbLabel => 'Automation path';

  @override
  String get settingsAutomationsBetaBadge => 'Beta';

  @override
  String get automationsNoWorkspace =>
      'Open a workspace to manage its scheduled tasks.';

  @override
  String get automationsWorkspaceLabel => 'Project';

  @override
  String get automationsDescription =>
      'Schedule recurring tasks or queue background work that runs during idle time.';

  @override
  String get automationsDescriptionPopulated =>
      'Run tasks on a schedule or whenever you need them.';

  @override
  String get automationsRefresh => 'Refresh';

  @override
  String get automationsRefreshing => 'Refreshing…';

  @override
  String get automationsCreate => 'Create';

  @override
  String get automationsCreateViaChat => 'Create in chat';

  @override
  String get automationsCreateViaChatPrompt =>
      'Every weekday at 9 AM, summarize code changes and follow-ups for this project.';

  @override
  String get automationsCreateManually => 'Create scheduled task';

  @override
  String get automationsListTitle => 'Scheduled tasks';

  @override
  String get automationsCreatedLabel => 'Task created';

  @override
  String get offPeakNotifyCompletedTitle => 'Idle-time task finished';

  @override
  String offPeakNotifyCompletedBody(String title) {
    return '\"$title\" completed successfully.';
  }

  @override
  String get offPeakNotifyFailedTitle => 'Idle-time task failed';

  @override
  String offPeakNotifyFailedBody(String title) {
    return '\"$title\" stopped with an error.';
  }

  @override
  String get offPeakSidebarGroupTitle => 'Idle-time tasks';

  @override
  String get offPeakNewTaskBannerText =>
      'New feature for subscribers: Create \"Idle-time task\" , We will complete your assigned task for free during periods of surplus computing power.';

  @override
  String get offPeakNewTaskBannerTipText =>
      'This feature does not consume your subscription plan quota and is available exclusively to subscribers.';

  @override
  String offPeakNewTaskCarouselGoToSlide(String index) {
    return 'Go to idle-time task template $index';
  }

  @override
  String get offPeakNewTaskTemplateCustomizeTitle => 'Customize';

  @override
  String get offPeakNewTaskTemplateCustomizeDescription =>
      'Skip the template and tell it directly what you want to do.';

  @override
  String get offPeakTabsScheduled => 'Scheduled tasks';

  @override
  String get offPeakTabsIdle => 'Idle-time task';

  @override
  String get automationsStatusFilterAll => 'All';

  @override
  String get automationsStatusFilterInProgress => 'In progress';

  @override
  String get automationsStatusFilterCompleted => 'Completed';

  @override
  String get automationsStatusFilterFailed => 'Failed';

  @override
  String get automationsStatusFilterEmpty => 'No tasks match this filter';

  @override
  String get offPeakKeepAwakeBanner =>
      'Keep your computer awake while Reev is running a chat.';

  @override
  String get offPeakKeepAwakeBannerPhone =>
      'Keep your phone awake while Reev is running a chat.';

  @override
  String get offPeakSectionTitle => 'Idle-time tasks';

  @override
  String get offPeakCreateButton => 'Create idle-time task';

  @override
  String get offPeakTemplatesSectionTitle => 'Idle-time task template';

  @override
  String get offPeakListEmpty =>
      'No idle-time tasks yet. Create one to run it during off-peak hours at no extra cost.';

  @override
  String offPeakBadgePausedPosition(String position) {
    return '#$position Paused';
  }

  @override
  String get offPeakActionPauseHint =>
      'Tasks paused beyond the queue wait time will be placed back in the queue';

  @override
  String get offPeakActionContinueHint =>
      'If the queue ticket has expired, Continue re-queues the task at the back.';

  @override
  String offPeakBadgeQueuePosition(String position) {
    return '#$position in queue';
  }

  @override
  String get offPeakStatusQueued => 'Waiting for idle compute';

  @override
  String get offPeakStatusPaused => 'Paused';

  @override
  String get offPeakStatusRunning => 'Running';

  @override
  String get offPeakStatusCompleted => 'Succeeded';

  @override
  String get offPeakStatusFailed => 'Failed';

  @override
  String get offPeakStatusCancelled => 'Cancelled';

  @override
  String get offPeakGoToSession => 'Go to session';

  @override
  String offPeakBoundSessionLabel(String title) {
    return 'Runs in: $title';
  }

  @override
  String get offPeakNavListUnavailable =>
      'Idle-time task list failed to load. Refresh and try again.';

  @override
  String get offPeakBoundSessionHint =>
      'Runs in that session; stopping the session while the task runs cancels it.';

  @override
  String get offPeakChatCreatedBoundHint => 'Runs in this session';

  @override
  String get offPeakActionPause => 'Pause';

  @override
  String get offPeakActionContinue => 'Continue';

  @override
  String get offPeakActionCancel => 'Cancel task';

  @override
  String get offPeakCancelTitle => 'Cancel idle-time task?';

  @override
  String offPeakCancelDescription(String title) {
    return '\"$title\" will stop running. Files it already changed are kept.';
  }

  @override
  String get offPeakDeleteTitle => 'Delete this idle-time task?';

  @override
  String get offPeakDeleteDescription =>
      'This action can\'t be undone. If the task is currently queued or running, it will stop immediately.';

  @override
  String get offPeakDeleteConfirm => 'Delete idle-time task';

  @override
  String get offPeakErrorQuota => 'Free tier limit reached. Try again later.';

  @override
  String get offPeakErrorUnavailable =>
      'Idle-time task service is temporarily unavailable. Try again later.';

  @override
  String get offPeakErrorGeneric => 'Idle-time task operation failed.';

  @override
  String get offPeakCreateTitle => 'New Idle-time task';

  @override
  String get offPeakCreateSubtitle =>
      'Configure the instructions and how this task runs during idle time.';

  @override
  String get offPeakCreateDefaultTitle => 'Untitled';

  @override
  String get offPeakEditTitle => 'Edit Idle-time task';

  @override
  String get offPeakEditSubtitle =>
      'Update the instructions and how this task runs during idle time.';

  @override
  String get offPeakModelSelectionRepairRequired =>
      'The model configuration needs updating. Choose a model again and save.';

  @override
  String get modelSelectionInvalidatedFallback =>
      'The previous model selection is no longer available. Switched to the current default; review it before continuing.';

  @override
  String get modelSelectionInvalidatedReselect =>
      'The previous model selection is no longer available. Choose a model again.';

  @override
  String get offPeakCreateSubmit => 'Create Idle-time task';

  @override
  String get offPeakEditSave => 'Save';

  @override
  String get offPeakEditPeakHoursWarning =>
      'This task runs during peak hours, which may cause errors to occur.';

  @override
  String get offPeakFormSoonestAvailable => 'Soonest available';

  @override
  String get offPeakFormTitleLabel => 'Task title';

  @override
  String get offPeakFormTitlePlaceholder => 'e.g. Nightly refactor';

  @override
  String get offPeakFormInstructionsLabel => 'Instructions';

  @override
  String get offPeakFormInstructionsPlaceholder =>
      'Describe a task Reev can work on in the background, including the expected result and any constraints…';

  @override
  String get offPeakFormPermissionWarning =>
      'Idle-time runs are unattended. Actions that need confirmation will pause the task until you respond.';

  @override
  String get offPeakFormModelLabel => 'Model';

  @override
  String get offPeakThoughtMax => 'Max';

  @override
  String get offPeakThoughtHigh => 'High';

  @override
  String get offPeakThoughtLow => 'Low';

  @override
  String get offPeakThoughtEnabled => 'Enabled';

  @override
  String get offPeakThoughtOff => 'Off';

  @override
  String get offPeakThoughtNothink => 'No thinking';

  @override
  String get offPeakFormKeepAwakeLabel => 'Keep your computer running';

  @override
  String get offPeakFormKeepAwakeHint =>
      'Prevent idle sleep (desktop-wide switch; also available under Settings → General).';

  @override
  String get offPeakTabSettings => 'Settings';

  @override
  String get offPeakTabHistory => 'History';

  @override
  String get offPeakHistoryEmpty => 'No history yet.';

  @override
  String get offPeakHistoryColInstructions => 'Instructions';

  @override
  String get offPeakHistoryDelete => 'Delete history';

  @override
  String offPeakHistoryDurationMinutes(num count) {
    return '$count min';
  }

  @override
  String get offPeakFormFullAccessHint =>
      'Switch permissions to Full access to reduce task failures';

  @override
  String get offPeakDiscardTitle => 'Discard Idle-time task draft?';

  @override
  String get offPeakDiscardDescription =>
      'Your changes to the current idle-time task will be lost.';

  @override
  String get offPeakDiscardConfirm => 'Discard';

  @override
  String get offPeakCreateCodingPlanOnly => 'Coding plan users only';

  @override
  String get offPeakCreateAvailabilityUnavailable =>
      'Could not verify availability. Refresh and try again.';

  @override
  String offPeakCreateLimitReachedAt(String time) {
    return 'Free tier limit reached. You can create another task in $time.';
  }

  @override
  String offPeakCreateRemainingHoursMinutes(String hours, num minutes) {
    return '$hours hr $minutes min';
  }

  @override
  String offPeakCreateRemainingHours(String hours) {
    return '$hours hr';
  }

  @override
  String offPeakCreateRemainingMinutes(num minutes) {
    return '$minutes min';
  }

  @override
  String get offPeakCreateRemainingLessThanMinute => 'less than 1 min';

  @override
  String get offPeakCreateCodingPlanToast =>
      'Idle-time tasks are available for Coding Plan subscribers only.';

  @override
  String get automationsMoreIdeas => 'Scheduled task template';

  @override
  String get automationsTemplatesUnavailable => 'No templates available';

  @override
  String get automationsRunNow => 'Run now';

  @override
  String get automationsRunNowQueued => 'Triggered — starting soon';

  @override
  String get automationsRunNowAlreadyRunning => 'A run is already in progress';

  @override
  String get automationsRunNowFailed => 'Could not trigger run';

  @override
  String get automationsErrorCreate => 'Could not create the task. Try again.';

  @override
  String get automationsErrorUpdate => 'Could not save changes. Try again.';

  @override
  String get automationsErrorToggle =>
      'Could not update the task status. Try again.';

  @override
  String get automationsErrorRestart =>
      'Could not restart the task. Try again.';

  @override
  String get automationsErrorDelete => 'Could not delete the task. Try again.';

  @override
  String get automationsErrorTargetNotFound =>
      'This scheduled task was not found. It may have been deleted.';

  @override
  String get automationsEditNewTask => 'New task';

  @override
  String get automationsEditCreateSubtitle =>
      'Configure when this task runs, what it does, and how it works.';

  @override
  String get automationsEditEditSubtitle =>
      'Adjust when this task runs, what it does, and how it works.';

  @override
  String get automationsEditTabSettings => 'Settings';

  @override
  String get automationsEditTabHistory => 'History';

  @override
  String get automationsEditCreateButton => 'Create scheduled task';

  @override
  String get automationsEditTitlePlaceholder => 'Untitled Automation';

  @override
  String get automationsEditPromptPlaceholder =>
      'e.g. Review commits from the last 24 hours and summarize likely bugs and fixes';

  @override
  String get automationsEmptyTitle => 'No automations yet';

  @override
  String get automationsEmptyDescription =>
      'Create a task to run a prompt on a recurring schedule.';

  @override
  String get automationsEmptyCreateManually => 'Create manually';

  @override
  String get automationsLifecycleActive => 'Active';

  @override
  String get automationsLifecyclePaused => 'Paused';

  @override
  String get automationsLifecycleCompleted => 'Completed';

  @override
  String get automationsLifecycleFailed => 'Failure';

  @override
  String automationsRetryQueued(String attempt) {
    return 'Retry #$attempt in queue';
  }

  @override
  String automationsNextRun(String whenValue) {
    return 'Next run $whenValue';
  }

  @override
  String automationsRunCountLimited(num count, String max) {
    return 'Ran $count/$max times';
  }

  @override
  String get automationsPause => 'Pause';

  @override
  String get automationsResume => 'Continue';

  @override
  String get automationsRestart => 'Restart';

  @override
  String get automationsMoreActions => 'More actions';

  @override
  String get automationsEdit => 'Edit';

  @override
  String get automationsViewHistory => 'View history';

  @override
  String get automationsDelete => 'Delete';

  @override
  String get automationsDeleteTitle => 'Delete scheduled task';

  @override
  String automationsDeleteDescription(String title) {
    return 'Delete “$title”? This cannot be undone.';
  }

  @override
  String get automationsFrequencyHourly => 'Every hour';

  @override
  String get automationsFrequencyDaily => 'Every day';

  @override
  String get automationsFrequencyWeekdays => 'Every weekday';

  @override
  String get automationsFrequencyWeekly => 'Every week';

  @override
  String get automationsFrequencyMonthly => 'Every month';

  @override
  String get automationsFrequencyCustom => 'Custom';

  @override
  String get automationsWeekday0 => 'Sun';

  @override
  String get automationsWeekday1 => 'Mon';

  @override
  String get automationsWeekday2 => 'Tue';

  @override
  String get automationsWeekday3 => 'Wed';

  @override
  String get automationsWeekday4 => 'Thu';

  @override
  String get automationsWeekday5 => 'Fri';

  @override
  String get automationsWeekday6 => 'Sat';

  @override
  String get automationsWeekdaySeparator => ', ';

  @override
  String automationsScheduleHourly(String minute) {
    return 'Every hour at :$minute';
  }

  @override
  String automationsScheduleDaily(String time) {
    return 'Daily at $time';
  }

  @override
  String automationsScheduleWeekdays(String time) {
    return 'Every weekday at $time';
  }

  @override
  String automationsScheduleWeekly(num days, String time) {
    return 'Weekly on $days at $time';
  }

  @override
  String automationsScheduleMonthly(String day, String time) {
    return 'Monthly on day $day at $time';
  }

  @override
  String automationsScheduleCustomMinutes(String interval) {
    return 'Every $interval minutes';
  }

  @override
  String automationsScheduleCustomHourly(String interval, String time) {
    return 'Every $interval hours at :$time';
  }

  @override
  String automationsScheduleCustomDaily(String interval, String time) {
    return 'Every $interval days at $time';
  }

  @override
  String automationsScheduleCustom(String interval, String time, String unit) {
    return 'Every $interval $unit at $time';
  }

  @override
  String automationsScheduleCustomWeekly(
      num days, String interval, String time) {
    return 'Every $interval weeks on $days at $time';
  }

  @override
  String automationsScheduleCustomMonthlyDates(
      num days, String interval, String time) {
    return 'Every $interval months on day $days at $time';
  }

  @override
  String automationsScheduleCustomMonthlyWeekday(
      String day, String interval, String time) {
    return 'Every $interval months on the first $day at $time';
  }

  @override
  String automationsScheduleCustomYearly(
      String day, String interval, String month, String time) {
    return 'Every $interval year(s) on $month/$day at $time';
  }

  @override
  String get automationsScheduleOnce => 'One-time';

  @override
  String get automationsTimeSoon => 'soon';

  @override
  String get automationsTimeJustNow => 'just now';

  @override
  String automationsTimeMinutes(String value) {
    return '${value}m';
  }

  @override
  String automationsTimeHours(String value) {
    return '${value}h';
  }

  @override
  String automationsTimeDays(String value) {
    return '${value}d';
  }

  @override
  String automationsTimeIn(num amount) {
    return 'in $amount';
  }

  @override
  String automationsTimeAgo(num amount) {
    return '$amount ago';
  }

  @override
  String get automationsTriggerSchedule => 'Scheduled';

  @override
  String get automationsTriggerManual => 'Manual';

  @override
  String get automationsChatCreatedDefaultTitle => 'Scheduled task';

  @override
  String get automationsChatCreatedScheduleFallback => 'Created';

  @override
  String get automationsChatCreatedOpen => 'Go to scheduled tasks';

  @override
  String get automationsFormCreateTitle => 'New scheduled task';

  @override
  String get automationsFormEditTitle => 'Edit scheduled task';

  @override
  String get automationsFormStatusLabel => 'Status';

  @override
  String get automationsFormTitleLabel => 'Task title';

  @override
  String get automationsFormTitlePlaceholder => 'e.g. Daily standup summary';

  @override
  String get automationsFormProjectLocalRequired =>
      'Open a local project first';

  @override
  String get automationsFormScheduleLabel => 'Schedule';

  @override
  String automationsFormSchedulePreview(String summary) {
    return 'Runs $summary';
  }

  @override
  String get automationsFormScheduleAt => 'at';

  @override
  String automationsFormScheduleMonthDayValue(String day, String month) {
    return '$month/$day';
  }

  @override
  String get automationsFormScheduleYearDateLabel => 'Select month and day';

  @override
  String get automationsFormScheduleMinutePrefix => 'at minute';

  @override
  String get automationsFormScheduleMinuteSuffix => '';

  @override
  String get automationsFormScheduleWeekdaysLabel => 'Choose weekdays';

  @override
  String get automationsCustomRepeatTitle => 'Custom Repeat';

  @override
  String get automationsCustomRepeatFrequency => 'Repetition frequency';

  @override
  String get automationsCustomRepeatEnds => 'Ends';

  @override
  String get automationsCustomRepeatNeverEnds => 'Never ends';

  @override
  String get automationsCustomRepeatEndsOption => 'Ends';

  @override
  String get automationsCustomRepeatHours => 'hours';

  @override
  String get automationsCustomRepeatDays => 'days';

  @override
  String get automationsCustomRepeatMinutes => 'min';

  @override
  String automationsCustomRepeatEvery(String interval) {
    return 'Every $interval';
  }

  @override
  String automationsCustomRepeatCompactFrequency(String interval, String unit) {
    return 'Every $interval $unit';
  }

  @override
  String get automationsCustomRepeatUnitMinute => 'minutes';

  @override
  String get automationsCustomRepeatUnitHour => 'hours';

  @override
  String get automationsCustomRepeatUnitDay => 'days';

  @override
  String get automationsCustomRepeatUnitWeek => 'weeks';

  @override
  String get automationsCustomRepeatUnitMonth => 'months';

  @override
  String get automationsCustomRepeatUnitYear => 'years';

  @override
  String get automationsCustomRepeatRule => 'Repeat rule';

  @override
  String get automationsCustomRepeatByDate => 'By date';

  @override
  String get automationsCustomRepeatByWeekday => 'By weekday';

  @override
  String get automationsCustomRepeatPreviousMonth => 'Previous month';

  @override
  String get automationsCustomRepeatNextMonth => 'Next month';

  @override
  String automationsCustomRepeatMonthLabel(String month, String year) {
    return '$month/$year';
  }

  @override
  String automationsFormDayOfMonth(String day) {
    return 'Day $day';
  }

  @override
  String get automationsFormPromptLabel => 'Instructions';

  @override
  String get automationsFormPromptPlaceholder =>
      'What should this task do each time it runs?';

  @override
  String get automationsFormModelLabel => 'Model';

  @override
  String get automationsFormModelPreviewRetry =>
      'Model info failed to load. Retry';

  @override
  String get automationsFormWorkspaceUnavailableLabel => 'No available project';

  @override
  String get automationsFormWorkspaceUnavailable =>
      'Open an available project before creating a scheduled task.';

  @override
  String get automationsFormRecurringLabel => 'Repeat indefinitely';

  @override
  String get automationsFormRecurringHint =>
      'Turn off to stop after a fixed number of runs.';

  @override
  String get automationsFormMaxRunsLabel => 'Max runs';

  @override
  String get automationsFormMaxRunsPlaceholder => 'e.g. 5';

  @override
  String get automationsFormCancel => 'Cancel';

  @override
  String get automationsFormSave => 'Save';

  @override
  String get automationsFormSaving => 'Saving…';

  @override
  String get automationsUnsavedTitle => 'Discard scheduled task draft?';

  @override
  String get automationsUnsavedDescription =>
      'Your changes to this scheduled task will be lost';

  @override
  String get automationsUnsavedDiscard => 'Discard';

  @override
  String get automationsUnsavedSave => 'Save';

  @override
  String get automationsRunsTitle => 'Run history';

  @override
  String get automationsRunsAwakeHint =>
      'Scheduled tasks only run while your computer is awake.';

  @override
  String get automationsRunsEmpty => 'No runs yet.';

  @override
  String get automationsRunsColTriggered => 'Triggered';

  @override
  String get automationsRunsColTrigger => 'Source';

  @override
  String get automationsRunsColStatus => 'Status';

  @override
  String get automationsRunsColDuration => 'Duration';

  @override
  String get automationsRunsStatusRunning => 'In progress';

  @override
  String get automationsRunsStatusSucceeded => 'Succeeded';

  @override
  String get automationsRunsStatusFailed => 'Failure';

  @override
  String get automationsRunsErrorUnavailable => 'No error details available';

  @override
  String get automationsRunsStatusStopped => 'Stopped';

  @override
  String get automationsRunsStatusSkipped => 'Skipped';

  @override
  String get automationsRunsOpenSession => 'Go to session';

  @override
  String get automationsRunsOpenSessionFailed =>
      'The target project is not connected, so this session cannot be opened.';

  @override
  String get automationsRunsDelete => 'Delete run';

  @override
  String get automationsRunsPrevPage => 'Previous';

  @override
  String get automationsRunsNextPage => 'Next';

  @override
  String chatCuaReadinessToolsNotLoaded(num count) {
    return 'Reev Computer Use is still preparing — its tools aren\'t loaded yet ($count loaded). Grant the permissions below; tools appear once the helper is ready.';
  }

  @override
  String get chatCuaReadinessToolsPreparing =>
      'Reev Computer Use is still preparing — its tools aren\'t loaded yet. Grant the permissions below; tools appear once the helper is ready.';

  @override
  String get chatToolCallCuaRequestAccess => 'Check Computer Use access';

  @override
  String get chatToolCallCuaAppName => 'Computer Use';

  @override
  String get chatToolCallCuaGroupCompletedLabel => 'Computer Use';

  @override
  String get chatToolCallCuaListApps => 'List running apps';

  @override
  String get chatToolCallCuaGetAppState => 'Read app interface';

  @override
  String get chatToolCallCuaListWindows => 'List app windows';

  @override
  String get chatToolCallCuaScreenshot => 'Capture full screen';

  @override
  String get chatToolCallCuaZoom => 'Zoom screen region';

  @override
  String get chatToolCallCuaOpenApplication => 'Open application';

  @override
  String chatToolCallCuaOpenNamedApplication(String app) {
    return 'Open $app';
  }

  @override
  String chatToolCallCuaReadNamedApp(String app) {
    return 'Read $app interface';
  }

  @override
  String chatToolCallCuaListNamedWindows(String app) {
    return 'List $app windows';
  }

  @override
  String chatToolCallCuaOpenTarget(String target) {
    return 'Open “$target” folder';
  }

  @override
  String get chatToolCallCuaLeftClick => 'Click';

  @override
  String chatToolCallCuaElementTarget(String index) {
    return 'Element #$index';
  }

  @override
  String chatToolCallCuaClickElement(String index) {
    return 'Click element #$index';
  }

  @override
  String chatToolCallCuaClickElementFailed(String index) {
    return 'Failed to click element #$index';
  }

  @override
  String chatToolCallCuaClickTarget(String target) {
    return 'Click $target';
  }

  @override
  String chatToolCallCuaClickTargetFailed(String target) {
    return 'Failed to click $target';
  }

  @override
  String get chatToolCallCuaDoubleClick => 'Double-click';

  @override
  String get chatToolCallCuaTripleClick => 'Triple-click';

  @override
  String get chatToolCallCuaRightClick => 'Right-click';

  @override
  String get chatToolCallCuaMiddleClick => 'Middle-click';

  @override
  String get chatToolCallCuaScroll => 'Scroll';

  @override
  String get chatToolCallCuaDrag => 'Drag';

  @override
  String get chatToolCallCuaMouseMove => 'Move pointer';

  @override
  String get chatToolCallCuaType => 'Type text';

  @override
  String chatToolCallCuaTypeText(String text) {
    return 'Type “$text”';
  }

  @override
  String get chatToolCallCuaDetailsAction => 'Action';

  @override
  String get chatToolCallCuaDetailsResult => 'Result';

  @override
  String get chatToolCallCuaDetailsState => 'Returned interface state';

  @override
  String get chatToolCallCuaDetailsRaw => 'View raw data';

  @override
  String get chatToolCallCuaDetailsRawInput => 'Raw input';

  @override
  String get chatToolCallCuaDetailsRawOutput => 'Raw output';

  @override
  String get chatToolCallCuaDetailsApp => 'App';

  @override
  String get chatToolCallCuaDetailsOperation => 'Operation';

  @override
  String get chatToolCallCuaDetailsValue => 'Value';

  @override
  String get chatToolCallCuaDetailsTarget => 'Target';

  @override
  String get chatToolCallCuaDetailsWindow => 'Window';

  @override
  String get chatToolCallCuaDetailsFocus => 'Focus';

  @override
  String get chatToolCallCuaDetailsStateId => 'State ID';

  @override
  String get chatToolCallCuaDetailsChanges => 'Interface changes';

  @override
  String chatToolCallCuaDetailsElementTarget(String index) {
    return 'Interface element #$index';
  }

  @override
  String chatToolCallCuaDetailsCoordinateTarget(String x, String y) {
    return 'Coordinate $x, $y';
  }

  @override
  String chatToolCallCuaDetailsChangeCounts(String added, String removed) {
    return '$added added, $removed removed';
  }

  @override
  String get chatToolCallCuaDetailsCompleted => 'Action completed';

  @override
  String get chatToolCallCuaDetailsFailed => 'Action failed';

  @override
  String get chatToolCallCuaDetailsKeyPressed => 'Shortcut sent';

  @override
  String get chatToolCallCuaDetailsOpened => 'Target opened';

  @override
  String get chatToolCallCuaDetailsObserved => 'App interface read';

  @override
  String get chatToolCallCuaDetailsNoApps => 'No running apps found';

  @override
  String get chatToolCallCuaDetailsNoWindows => 'No windows found';

  @override
  String get chatToolCallCuaDetailsAppList => 'App list';

  @override
  String get chatToolCallCuaDetailsWindowList => 'Window list';

  @override
  String get chatToolCallCuaDetailsActive => 'Active';

  @override
  String get chatToolCallCuaDetailsMainWindow => 'Main window';

  @override
  String get chatToolCallCuaDetailsFocused => 'Focused';

  @override
  String get chatToolCallCuaDetailsUntitledWindow => 'Untitled window';

  @override
  String get chatToolCallCuaDetailsAccessReady => 'Computer Use is ready';

  @override
  String get chatToolCallCuaDetailsAccessIncomplete =>
      'Computer Use permissions are incomplete';

  @override
  String get chatToolCallCuaDetailsPermissions => 'Permission status';

  @override
  String get chatToolCallCuaDetailsEnvironment => 'Environment';

  @override
  String get chatToolCallCuaDetailsAccessibility => 'Accessibility';

  @override
  String get chatToolCallCuaDetailsScreenRecording => 'Screen Recording';

  @override
  String get chatToolCallCuaDetailsAutomation => 'Automation';

  @override
  String get chatToolCallCuaDetailsInputPermission => 'Input control';

  @override
  String get chatToolCallCuaDetailsGranted => 'Granted';

  @override
  String get chatToolCallCuaDetailsDenied => 'Not granted';

  @override
  String get chatToolCallCuaDetailsUnknown => 'Unknown';

  @override
  String get chatToolCallCuaDetailsPlatform => 'Platform';

  @override
  String get chatToolCallCuaDetailsBackend => 'Connection';

  @override
  String get chatToolCallCuaDetailsPermissionOwner => 'Permission owner';

  @override
  String get chatToolCallCuaDetailsElementStale => 'Element is stale';

  @override
  String get chatToolCallCuaDetailsFailureReason => 'Failure reason';

  @override
  String get chatToolCallCuaDetailsElementStaleReason =>
      'The interface changed and the original element is no longer available.';

  @override
  String get chatToolCallCuaDetailsSuggestedAction => 'Suggested action';

  @override
  String get chatToolCallCuaDetailsElementStaleAction =>
      'Read the app interface again, then select the target from the new state.';

  @override
  String get chatToolCallCuaDetailsDuration => 'Wait duration';

  @override
  String chatToolCallCuaDetailsWaited(num duration) {
    return 'Waited $duration seconds';
  }

  @override
  String get chatToolCallCuaDetailsScreenshotCaptured => 'Screen captured';

  @override
  String get chatToolCallCuaDetailsScreenshot => 'Screenshot';

  @override
  String get chatToolCallCuaDetailsScreenshotUnavailable =>
      'Screenshot data unavailable';

  @override
  String get chatToolCallCuaDetailsOpenScreenshot => 'Open screenshot preview';

  @override
  String get chatToolCallCuaDetailsScope => 'Scope';

  @override
  String get chatToolCallCuaDetailsFullScreen => 'Full screen';

  @override
  String get chatToolCallCuaDetailsDimensions => 'Dimensions';

  @override
  String get chatToolCallCuaDetailsFormat => 'Format';

  @override
  String get chatToolCallCuaDetailsZoomed => 'Screen region zoomed';

  @override
  String get chatToolCallCuaDetailsZoomPreview => 'Zoom preview';

  @override
  String get chatToolCallCuaDetailsZoomUnavailable =>
      'Zoom image data unavailable';

  @override
  String get chatToolCallCuaDetailsRegion => 'Source region';

  @override
  String get chatToolCallCuaDetailsBounds => 'Bounds handling';

  @override
  String get chatToolCallCuaDetailsClamped => 'Clamped to screen bounds';

  @override
  String get chatToolCallCuaSetValue => 'Fill value';

  @override
  String get chatToolCallCuaSelectText => 'Select text';

  @override
  String get chatToolCallCuaKey => 'Press key';

  @override
  String get chatToolCallCuaHoldKey => 'Hold key';

  @override
  String chatToolCallCuaPressKey(String key) {
    return 'Press $key';
  }

  @override
  String get chatToolCallCuaPressKeyAction => 'Press';

  @override
  String get chatToolCallCuaPerformAction => 'Perform interface action';

  @override
  String get chatToolCallCuaWait => 'Wait for interface';

  @override
  String chatToolCallCuaWaitDuration(num duration) {
    return 'Wait $duration seconds';
  }

  @override
  String chatToolCallCuaSeconds(num duration) {
    return '$duration seconds';
  }

  @override
  String get chatToolCallCuaReadClipboard => 'Read clipboard';

  @override
  String get chatToolCallCuaWriteClipboard => 'Write clipboard';

  @override
  String get chatToolCallCuaStop => 'Stop computer control';

  @override
  String get chatToolCallCuaDefault => 'Use Computer Use';

  @override
  String get cuaPermissionModalUnavailable =>
      'Couldn\'t verify the Helper permission status yet (it may still be starting). Check again before opening System Settings.';

  @override
  String get cuaPermissionLiveTitle => 'Computer Use needs macOS permissions';

  @override
  String get cuaPermissionLiveDescription =>
      'A running Computer Use task needs macOS permissions. Open the authorization guide?';

  @override
  String get cuaPermissionLiveConfirm => 'Authorize';

  @override
  String get cuaPermissionLiveCancel => 'Not now';

  @override
  String get cuaPermissionModalRestartButton => 'Restart Helper';

  @override
  String get cuaPermissionModalRestarting => 'Restarting Helper…';

  @override
  String cuaPermissionModalRestartFailed(String error) {
    return 'Couldn\'t restart Helper: $error';
  }

  @override
  String get cuaPermissionModalRelaunchAppButton => 'Restart Reev';

  @override
  String get cuaPermissionModalRelaunchAppHint =>
      'Still not working after restarting Helper? Restart Reev to fully reload the Helper process.';

  @override
  String get cuaPermissionStatusGranted => 'Granted';

  @override
  String get cuaPermissionStatusMissing => 'Missing';

  @override
  String get cuaPermissionStatusUnknown => 'Unknown';

  @override
  String get cuaPermissionStatusStale => 'Authorization needs verification';

  @override
  String get cuaPermissionStatusVerifying => 'Granted, verifying';

  @override
  String get cuaPermissionProbeVerifyingHint =>
      'System permission is present. Verifying real control and screen capture now.';

  @override
  String get cuaPermissionToolsPreparing =>
      'System permissions and local control are ready. Waiting for this session to load Computer Use tools.';

  @override
  String get cuaPermissionGrantAlreadySatisfied =>
      'This permission has already been granted.';

  @override
  String get cuaPermissionToolsAgentUpdateRequired =>
      'The connected Agent is too old for a safe readiness check. Update or restart it, then check again.';

  @override
  String get cuaPermissionToolsUntrustedRuntime =>
      'Computer Use tools were found, but they did not come from the verified Reev plugin. Review the plugin installation, then check again.';

  @override
  String get cuaPermissionPermAccessibility => 'Accessibility';

  @override
  String get cuaPermissionPermAccessibilityPurpose =>
      'Read/drive UI elements + synthesize input';

  @override
  String get cuaPermissionPermScreenRecording => 'Screen Recording';

  @override
  String get cuaPermissionPermScreenRecordingPurpose => 'Capture the screen';

  @override
  String cuaPermissionOsFloorTitle(String current, String minimum) {
    return 'Computer Use requires macOS $minimum or later (currently around macOS $current)';
  }

  @override
  String get cuaPermissionOsFloorDescription =>
      'Please upgrade macOS before using it. Permission setup cannot be completed on older versions.';

  @override
  String get cuaPermissionReady => 'Permissions ready';

  @override
  String get cuaPermissionReadySessionValidationHint =>
      'Reev will verify the Computer Use tools against the exact session when your first session starts.';

  @override
  String get settingsComputerUseTitle => 'Computer Use';

  @override
  String get settingsComputerUseToggleLabel => 'Enable Computer Use';

  @override
  String get settingsComputerUseToggleDescription =>
      'Turning this on enables Computer Use — its MCP server and skills.';

  @override
  String get settingsComputerUseComposerEntryLabel =>
      'Show Computer Use button in the composer';

  @override
  String get settingsComputerUseComposerEntryDescription =>
      'When off, the composer button is hidden.';

  @override
  String get settingsComputerUseComposerEntryRequiresEnabled =>
      'Turn on Computer Use first to show this button in the composer.';

  @override
  String settingsComputerUseComposerEntrySaveFailed(String error) {
    return 'Failed to save: $error';
  }

  @override
  String get settingsComputerUsePluginDisabledHint =>
      'The Computer Use plugin is not enabled. Enable it in Plugins to use Computer Use.';

  @override
  String get settingsComputerUseUnsupportedTitle =>
      'Computer Use is unavailable here';

  @override
  String get settingsComputerUseUnsupportedRemoteDescription =>
      'Computer Use is not yet supported for SSH, WSL, Docker, or other remote environments. Switch to a local macOS or Windows workspace.';

  @override
  String get settingsComputerUseUnsupportedLinuxDescription =>
      'Computer Use is not yet supported on Linux desktops. Switch to a local macOS or Windows workspace.';

  @override
  String get settingsComputerUseUnsupportedBadge => 'Unavailable here';

  @override
  String get settingsComputerUseUnsupportedGroup =>
      'Unavailable built-in capabilities';

  @override
  String get scheduledPreviewKeepAwakeEnabled => 'Keep awake enabled';

  @override
  String get scheduledPreviewKeepAwakeDisabled => 'Keep awake disabled';

  @override
  String scheduledPreviewToastRunning(String title) {
    return 'Running “$title”…';
  }

  @override
  String get scheduledPreviewToastView => 'View';

  @override
  String get scheduledPreviewAddSchedule => 'Add schedule';

  @override
  String get chatHighspeedLabel => 'Highspeed';

  @override
  String chatHighspeedExpiresAt(String time) {
    return 'Highspeed card expires at $time';
  }

  @override
  String chatHighspeedOriginalModel(String model) {
    return 'Original model: $model';
  }

  @override
  String chatHighspeedRemainingTime(String time) {
    return 'Time remaining: $time';
  }

  @override
  String get chatHighspeedGeneratedBy => 'Generated by Highspeed';

  @override
  String get chatHighspeedShareAction => 'Share';

  @override
  String get chatHighspeedViewAction => 'View';

  @override
  String get chatHighspeedShare => 'Share this accelerated run';

  @override
  String get chatHighspeedShareFailed => 'Could not share. Try again later.';

  @override
  String chatHighspeedSavedDuration(num duration) {
    return 'About $duration saved';
  }

  @override
  String get chatHighspeedStatusTag => 'HighSpeed';

  @override
  String get chatHighspeedCardExpiredFallback =>
      'The Highspeed card has expired. The rest of this turn will continue with the original model.';

  @override
  String get chatHighspeedRequestFailedFallback =>
      'Highspeed is temporarily unavailable. The rest of this turn will continue with the original model.';

  @override
  String get globalNoticeHighspeedTitle => 'Highspeed run completed';

  @override
  String globalNoticeHighspeedSummary(num duration, num tokens) {
    return '$tokens output tokens · ${duration}s';
  }

  @override
  String get globalNoticeHighspeedTagline => 'Share a Highspeed moment';

  @override
  String get globalNoticeHighspeedSidebarTagline => 'Share your speedup';

  @override
  String get globalNoticeHighspeedShare => 'Share';

  @override
  String get globalNoticeHighspeedView => 'View';

  @override
  String get globalNoticeHighspeedImageCopied => 'Acceleration stats copied';

  @override
  String get globalNoticeHighspeedImageCopyFailed =>
      'Could not copy image. Try again.';

  @override
  String get globalNoticeHighspeedTextCopied => 'Share text copied';

  @override
  String get globalNoticeHighspeedTextCopyFailed =>
      'Could not copy share text. Try again.';

  @override
  String get globalNoticeHighspeedCopyImage => 'Copy image';

  @override
  String get globalNoticeHighspeedBadge =>
      'Reev & Coding Plan Exclusive Benefits';

  @override
  String get globalNoticeHighspeedStandardTaskSpeed =>
      'Standard generation speed';

  @override
  String get globalNoticeHighspeedRelativeTaskDuration =>
      'Relative generation time';

  @override
  String globalNoticeHighspeedSpeedSummary(num duration) {
    return 'HighSpeed · $duration';
  }

  @override
  String globalNoticeHighspeedLessWaiting(num percent) {
    return '$percent% less waiting';
  }

  @override
  String globalNoticeHighspeedCopySummary(num duration) {
    return 'I used the Reev Highspeed card and saved ${duration}s. Give it a try. Download Reev https://zcode.z.ai';
  }

  @override
  String globalNoticeHighspeedImageSummary(num duration, num tokens) {
    return '$tokens tokens · ${duration}s saved';
  }

  @override
  String get globalNoticeHighspeedClose => 'Close Highspeed share card';

  @override
  String get zcodeErrorProviderBusiness3007 =>
      'The request was rejected by the gateway security check. Please try again later or contact support.';

  @override
  String get zcodeErrorModelSuspiciousEmpty =>
      'The model returned no content (often caused by an expired token or plan issues). Please send again.';

  @override
  String get chatQuotaClose => 'Close';

  @override
  String get chatRowTurn => 'turn';

  @override
  String get chatRowGuided => 'Guided';

  @override
  String get chatRowEpilogueShow => 'Show details';

  @override
  String get chatRowEpilogueHide => 'Hide details';

  @override
  String get chatRowOriginBackgroundResult => 'Background result';

  @override
  String get chatRowOriginGoalContinuation => 'Goal continuation';

  @override
  String get chatRowOriginMailbox => 'Message from another session';

  @override
  String get chatRowOriginSynthetic => 'System';

  @override
  String get chatRowOriginWorkflowLaunch => 'Workflow';

  @override
  String get chatRowStateInterrupted => 'Stopped';

  @override
  String get chatRowStateFailed => 'Failed';

  @override
  String get chatRowToolStatusInputStreaming => 'Preparing';

  @override
  String get chatRowToolStatusPendingApproval => 'Needs approval';

  @override
  String get chatRowToolStatusRunning => 'Running';

  @override
  String get chatRowToolStatusSuccess => 'Done';

  @override
  String get chatRowToolStatusError => 'Error';

  @override
  String get chatRowToolStatusCancelled => 'Cancelled';

  @override
  String get chatRowSubagentRunning => 'Running';

  @override
  String get chatRowSubagentSuccess => 'Done';

  @override
  String get chatRowSubagentFailed => 'Failed';

  @override
  String get chatRowSubagentCancelled => 'Cancelled';

  @override
  String chatRowBytes(num count) {
    return '$count bytes';
  }

  @override
  String get chatRowPendingTitle => 'Waiting for your answer';

  @override
  String get chatRowStatusRunning => 'Working';

  @override
  String get chatRowStatusIdle => 'Idle';

  @override
  String get explorerWorkspaceTitle => 'Workspace';

  @override
  String get explorerBackToTasks => 'Back to tasks';

  @override
  String get explorerRefresh => 'Refresh file tree';

  @override
  String get explorerEmpty => 'This directory is empty.';

  @override
  String get explorerNoResults => 'No matching files.';

  @override
  String get explorerSearchLabel => 'Search files';

  @override
  String get explorerSearchPlaceholder => 'Search files...';

  @override
  String get explorerClearSearch => 'Clear file search';

  @override
  String get explorerShowChangedFiles => 'Show changed files only';

  @override
  String get explorerShowAllFiles => 'Show all files';

  @override
  String get explorerReadFailed => 'Failed to read directory';

  @override
  String get explorerOpenWith => 'Open with';

  @override
  String get explorerOpenInBrowser => 'Open in built-in browser';

  @override
  String get explorerAddToChat => 'Add to chat';

  @override
  String get explorerOpen => 'Open';

  @override
  String get explorerReveal => 'Open in file manager';

  @override
  String get explorerCopyAbsolutePath => 'Copy absolute path';

  @override
  String get explorerCopyRelativePath => 'Copy relative path';

  @override
  String get explorerCopyPath => 'Copy path';

  @override
  String get explorerMore => 'More';

  @override
  String get explorerLoading => 'Loading...';

  @override
  String get explorerGitIgnored => 'Ignored';

  @override
  String get explorerGitModified => 'Modified';

  @override
  String get explorerGitAdded => 'Added';

  @override
  String get explorerGitDeleted => 'Deleted';

  @override
  String get explorerGitRenamed => 'Renamed';

  @override
  String get explorerGitUntracked => 'Untracked';

  @override
  String get explorerFileManagerTitle => 'Files';

  @override
  String get explorerShowNavigation => 'Show file navigation';

  @override
  String get explorerHideNavigation => 'Hide file navigation';

  @override
  String get explorerFileManagerEmpty => 'Select a file from the navigation';

  @override
  String get explorerResizeNavigation => 'Resize file navigation';

  @override
  String get explorerDirTitle => 'Choose directory';

  @override
  String get explorerDirPathPlaceholder => 'Enter path';

  @override
  String get explorerDirGo => 'Jump';

  @override
  String get explorerDirShowHidden => 'Show hidden directories';

  @override
  String get explorerDirHideHidden => 'Hide hidden directories';

  @override
  String get explorerDirNoSubdirs => 'No subdirectories';

  @override
  String get explorerDirSelect => 'Open workspace here';

  @override
  String get explorerDirOpening => 'Opening…';

  @override
  String get explorerCancel => 'Cancel';

  @override
  String get explorerTabClose => 'Close tab';

  @override
  String get explorerTabCloseOthers => 'Close other tabs';

  @override
  String get explorerTabCloseAll => 'Close all tabs';

  @override
  String get explorerTabMoveLeft => 'Move left';

  @override
  String get explorerTabMoveRight => 'Move right';

  @override
  String get explorerTabAdd => 'Add tab';

  @override
  String get explorerTabOverview => 'Search tabs';

  @override
  String get explorerTabSearch => 'Search tabs...';

  @override
  String get explorerTabsOpen => 'Open tabs';

  @override
  String get explorerTabsRecentlyClosed => 'Recently closed tabs';

  @override
  String get explorerTabNew => 'New tab';

  @override
  String get explorerTabReview => 'Review';

  @override
  String get explorerTabCodeViewer => 'Code viewer';

  @override
  String get explorerTabDiff => 'Diff';

  @override
  String get explorerViewerClose => 'Close code viewer';

  @override
  String get explorerViewerLoading => 'Loading file...';

  @override
  String get explorerViewerMissing =>
      'The file does not exist, or this environment cannot access that path.';

  @override
  String get explorerViewerBinary =>
      'This file looks like binary data and cannot be previewed as code yet.';

  @override
  String get explorerViewerImageUnavailable =>
      'This image preview is currently unavailable.';

  @override
  String get explorerViewerEdit => 'Edit file';

  @override
  String get explorerViewerOpenExternal => 'Open in another app';

  @override
  String get explorerViewerOpenExternalFailed =>
      'No app was found to open this file.';

  @override
  String get purchaseDialogTitle => 'Upgrade plan';

  @override
  String get purchaseLoadErrorGoToWebsite =>
      'The purchase page could not be loaded in the app. Continue on the website to finish your purchase.';

  @override
  String get purchaseOpenWebsite => 'Open website';

  @override
  String composerRemove(String name) {
    return 'Remove $name';
  }

  @override
  String composerAttachmentFailed(String name) {
    return '$name, failed';
  }

  @override
  String get composerAttach => 'Attach';

  @override
  String get composerAttachmentTooLarge =>
      'File is too large. The limit is 20 MB.';

  @override
  String get composerModel => 'Model';

  @override
  String get composerSendFailed => 'Could not send. Your text is restored.';

  @override
  String get composerBlocked => 'Not allowed right now.';

  @override
  String get composerChooseThought => 'Choose a thinking level';

  @override
  String get composerChooseLevel => 'Choose level';

  @override
  String get composerConnectionLost => 'Connection lost. Reconnecting…';

  @override
  String get runtimeHubStoppedBody =>
      'The hub is stopped, so nothing runs until you start it.';

  @override
  String get runtimeHubStoppedStart => 'Start';

  @override
  String get composerNoWorkspace => 'No folder selected for this chat.';

  @override
  String get runtimeStartFailed => 'The local engine could not start.';

  @override
  String get runtimeStartFailedTimedOut =>
      'The local engine did not answer in time.';

  @override
  String get runtimeStartFailedReported =>
      'The local engine reported a failure while starting.';

  @override
  String get runtimeStartFailedPlatform =>
      'Android refused to start the local engine.';

  @override
  String get runtimeStartFailedNoPlugin =>
      'This build has no local engine to start.';

  @override
  String get runtimeStartFailedUnknown =>
      'Something stopped the local engine from starting.';

  @override
  String get runtimeErrorDetails => 'Details';

  @override
  String get runtimeResetLabel => 'Reset local engine';

  @override
  String get runtimeResetConfirmTitle => 'Reset local engine?';

  @override
  String get runtimeResetConfirmBody =>
      'This clears the local engine state and caches on this phone so it can start fresh. Your chats, files, settings and sign-ins stay. To erase everything, use Android\'s Clear data.';

  @override
  String get runtimeResetConfirmAction => 'Reset and restart';

  @override
  String get runtimeResetFailed => 'Could not reset local data.';

  @override
  String get gitChangeContextOpenFile => 'Open file';

  @override
  String chatRowTasksChip(String done, num total) {
    return 'Tasks $done/$total';
  }

  @override
  String chatRowWorkedForTools(num seconds, String tools) {
    return 'Worked for $seconds s · $tools';
  }

  @override
  String botsBoundGroupsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count topics',
      one: '$count topic',
    );
    return '$_temp0';
  }

  @override
  String settingsResourceGroupItem(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String chatCodeComments(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count comments',
      one: '1 comment',
    );
    return '$_temp0';
  }

  @override
  String chatWebElements(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count web elements',
      one: '1 web element',
    );
    return '$_temp0';
  }

  @override
  String chatPptxElements(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count slide elements',
      one: '1 slide element',
    );
    return '$_temp0';
  }

  @override
  String chatChangeSummaryFilesChanged(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files changed',
      one: '$count file changed',
    );
    return '$_temp0';
  }

  @override
  String settingsMemoryViewerItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String settingsMemoryViewerMemoryCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count memories',
      one: '$count memory',
    );
    return '$_temp0';
  }

  @override
  String chatSummaryPanelRunningBackgroundTasksMiniValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count background',
      one: '$count background',
    );
    return '$_temp0';
  }

  @override
  String chatStatusPanelRunningStatusValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count in background',
      one: '$count in background',
    );
    return '$_temp0';
  }

  @override
  String chatStatusPanelRunningAgentsValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count running',
      one: '$count running',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketFetch(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count fetches',
      one: '$count fetch',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallChangesGroupFile(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallChangesGroupTool(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools',
      one: '$count tool',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExecuteGroupCommand(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count commands',
      one: '$count command',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowFeedbackCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count notes',
      one: '$count note',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterUnlisted(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count more agents not listed',
      one: '1 more agent not listed',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count workflows',
      one: '$count workflow',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListInvalid(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files could not be read',
      one: '$count file could not be read',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowModelsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count models',
      one: '$count model',
    );
    return '$_temp0';
  }

  @override
  String workflowsHubInvalid(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files could not be read',
      one: '$count file could not be read',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunPhaseRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count rounds',
      one: '$count round',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentToolCalls(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tool calls',
      one: '$count tool call',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunSubagentSteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count steps',
      one: '$count step',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthFailures(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count consecutive failures',
      one: '$count consecutive failure',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthCachedSteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count cached steps',
      one: '$count cached step',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunHealthLeftover(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'The $count steps below marked running are leftovers of the exited process, not live work.',
      one:
          'The step below marked running is a leftover of the exited process, not live work.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowListRunsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count runs',
      one: '$count run',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptSummaryPhases(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count phases',
      one: '1 phase',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptSummarySteps(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count steps',
      one: '1 step',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketSearch(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count searches',
      one: '$count search',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketList(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lists',
      one: '$count list',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallExploreBucketFile(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaGroupEvent(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count events',
      one: '$count event',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaGroupMessage(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count messages',
      one: '$count message',
    );
    return '$_temp0';
  }

  @override
  String chatRowStatusFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitPluralFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitPluralMoreFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: ' and $count more files',
      one: ' and $count more file',
    );
    return '$_temp0';
  }

  @override
  String gitPluralOmittedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lines omitted',
      one: '$count line omitted',
    );
    return '$_temp0';
  }

  @override
  String gitPluralUnmodifiedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count unmodified lines',
      one: '$count unmodified line',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleCommits(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count commits',
      one: '$count commit',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleLatestCommits(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Latest $count commits',
      one: 'Latest $count commit',
    );
    return '$_temp0';
  }

  @override
  String gitGraphSubtitleLanes(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lanes',
      one: '$count lane',
    );
    return '$_temp0';
  }

  @override
  String chatRowToolCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools',
      one: '$count tool',
    );
    return '$_temp0';
  }

  @override
  String settingsMcpStatusToolCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools',
      one: '$count tool',
    );
    return '$_temp0';
  }

  @override
  String settingsSubagentsToolsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools',
      one: '$count tool',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallChildCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count child tools',
      one: '$count child tool',
    );
    return '$_temp0';
  }

  @override
  String onboardingSessionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count sessions',
      one: '$count session',
    );
    return '$_temp0';
  }

  @override
  String onboardingFooterWorkspaceSelection(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count workspaces selected',
      one: '$count workspace selected',
    );
    return '$_temp0';
  }

  @override
  String archivesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count sessions',
      one: '$count session',
    );
    return '$_temp0';
  }

  @override
  String archivesDeleteTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Delete $count archived sessions?',
      one: 'Delete $count archived session?',
    );
    return '$_temp0';
  }

  @override
  String chatSelectionsMixedCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count selections',
      one: '$count selection',
    );
    return '$_temp0';
  }

  @override
  String botsTopicCoverage(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count discussion messages archived; only the read range is covered.',
      one:
          '$count discussion message archived; only the read range is covered.',
    );
    return '$_temp0';
  }

  @override
  String botsTopicGap(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          '$count discussion messages archived; some history is not covered.',
      one: '$count discussion message archived; some history is not covered.',
    );
    return '$_temp0';
  }

  @override
  String conversationShareRangeExceeded(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count rows over limit',
      one: '$count row over limit',
    );
    return '$_temp0';
  }

  @override
  String taskListArchivedTaskCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count archived tasks',
      one: '$count archived task',
    );
    return '$_temp0';
  }

  @override
  String taskListDeleteAllArchivedTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Delete $count archived tasks?',
      one: 'Delete $count archived task?',
    );
    return '$_temp0';
  }

  @override
  String botsAllowedWorkspacesSelectedDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'This bot can use $count selected projects.',
      one: 'This bot can use $count selected project.',
    );
    return '$_temp0';
  }

  @override
  String botsUserCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count users',
      one: '$count user',
    );
    return '$_temp0';
  }

  @override
  String workflowDirectoryTruncated(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Showing the $count most recent runs only',
      one: 'Showing the $count most recent run only',
    );
    return '$_temp0';
  }

  @override
  String chatSelectionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count conversation selections',
      one: '$count conversation selection',
    );
    return '$_temp0';
  }

  @override
  String modelTrajectorySummaryCalls(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count calls',
      one: '$count call',
    );
    return '$_temp0';
  }

  @override
  String treemappingDetailDirectoryFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitActionMenuCommitDialogChangesValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherCommitDialogChangesValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherCurrentDirty(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Uncommitted changes: $count files',
      one: 'Uncommitted changes: $count file',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageFilesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallEditMultipleFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '$count file',
    );
    return '$_temp0';
  }

  @override
  String gitBranchSwitcherErrorMoreFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: ' and $count more files',
      one: ' and $count more file',
    );
    return '$_temp0';
  }

  @override
  String diffPreviewTruncatedLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'Diff preview truncated: $count lines omitted to keep UI responsive.',
      one: 'Diff preview truncated: $count line omitted to keep UI responsive.',
    );
    return '$_temp0';
  }

  @override
  String gitGraphMetricMerges(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count merges',
      one: '$count merge',
    );
    return '$_temp0';
  }

  @override
  String gitGraphMetricRefs(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count refs',
      one: '$count ref',
    );
    return '$_temp0';
  }

  @override
  String chatCodeCommentCardsExpandAll(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Show $count comments',
      one: 'Show $count comment',
    );
    return '$_temp0';
  }

  @override
  String taskSearchExpandMoreSnippets(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Show $count more snippets',
      one: 'Show $count more snippet',
    );
    return '$_temp0';
  }

  @override
  String taskTimelineDaysAgo(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count days ago',
      one: '$count day ago',
    );
    return '$_temp0';
  }

  @override
  String settingsMigrationCandidatesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count candidates',
      one: '$count candidate',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageLegendMore(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count other categories',
      one: '$count other category',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageErrors(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count directories could not be read; totals may be low.',
      one: '$count directory could not be read; totals may be low.',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageMoreEntries(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count more items',
      one: '$count more item',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerStorageCleanPartial(int count, num size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Freed $size; $count items could not be deleted',
      one: 'Freed $size; $count item could not be deleted',
    );
    return '$_temp0';
  }

  @override
  String settingsMcpServersImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count importable MCP servers',
      one: 'Found $count importable MCP server',
    );
    return '$_temp0';
  }

  @override
  String settingsMcpServersImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count MCP servers',
      one: '$count MCP server',
    );
    return '$_temp0';
  }

  @override
  String settingsModelProviderCodingPlanEnterpriseSeatCountValue(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count seats',
      one: '$count seat',
    );
    return '$_temp0';
  }

  @override
  String settingsModelProviderModelsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count models',
      one: '$count model',
    );
    return '$_temp0';
  }

  @override
  String codingPlanQuotaResetOpenDialog(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Get $count reset quotas',
      one: 'Get $count reset quota',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count importable skills',
      one: 'Found $count importable skill',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportSkillCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count skills',
      one: '$count skill',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count skills',
      one: '$count skill',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsStoreSourcesPluginCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count plugins',
      one: '$count plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplacesPlugins(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count plugins',
      one: '$count plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplaceGroupCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count plugins',
      one: '$count plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count plugins',
      one: '$count plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplacesCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count marketplaces',
      one: '$count marketplace',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsMarketplaceSearchResults(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count matching plugins',
      one: '$count matching plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsDetailItems(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String settingsSyncUnitItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunArtifactsPresetItems(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items',
      one: '$count item',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count importable plugins',
      one: 'Found $count importable plugin',
    );
    return '$_temp0';
  }

  @override
  String settingsCommandsImportSummary(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count importable commands',
      one: 'Found $count importable command',
    );
    return '$_temp0';
  }

  @override
  String settingsCommandsImportItemCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count commands',
      one: '$count command',
    );
    return '$_temp0';
  }

  @override
  String settingsSyncUnitCategoryCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count categories',
      one: '$count category',
    );
    return '$_temp0';
  }

  @override
  String onboardingFooterSelection(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count items selected',
      one: '$count item selected',
    );
    return '$_temp0';
  }

  @override
  String chatQueueSendConfirmDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'You\'re about to send a message. Clear the $count previously queued messages?',
      one:
          'You\'re about to send a message. Clear the $count previously queued message?',
    );
    return '$_temp0';
  }

  @override
  String chatReasoningDurationSeconds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count seconds',
      one: '$count second',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGraphCardTasks(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tasks',
      one: '$count task',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGraphCardReads(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count reads',
      one: '$count read',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'visited $count times',
      one: 'visited $count time',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterMoreTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count more subagents · list everyone in the run pane',
      one: '$count more subagent · list everyone in the run pane',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDoorList(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count more subagents · list them here',
      one: '$count more subagent · list them here',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowTimelineRosterDoorFold(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count more subagents · fold',
      one: '$count more subagent · fold',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardPhases(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count phases',
      one: '$count phase',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowHolePhasesAdded(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count phases',
      one: '$count phase',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardAgents(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count agents',
      one: '$count agent',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardAgentsWorking(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count agents working',
      one: '$count agent working',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardRounds(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count rounds',
      one: '$count round',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardArtifacts(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count artifacts',
      one: '$count artifact',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowDigestQuestions(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count questions',
      one: '$count question',
    );
    return '$_temp0';
  }

  @override
  String chatAskQuestionQuestionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count questions',
      one: '$count question',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowDigestHoles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count holes to fill',
      one: '$count hole to fill',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardHoles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count holes',
      one: '$count hole',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowGetRunRunningNodes(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count running nodes',
      one: '$count running node',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptListTruncated(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Only the first $count steps are shown.',
      one: 'Only the first $count step is shown.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultMatches(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count matches',
      one: '$count match',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowScriptResultLines(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count lines',
      one: '$count line',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallAgentOutputHiddenRows(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count earlier rows omitted; open split view for full output',
      one: '$count earlier row omitted; open split view for full output',
    );
    return '$_temp0';
  }

  @override
  String chatAttachmentsMaxFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'You can attach up to $count attachments',
      one: 'You can attach up to $count attachment',
    );
    return '$_temp0';
  }

  @override
  String feedbackSupplementAttachmentLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'You can add up to $count attachments',
      one: 'You can add up to $count attachment',
    );
    return '$_temp0';
  }

  @override
  String feedbackSubmitScreenshotLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'You can add up to $count screenshots',
      one: 'You can add up to $count screenshot',
    );
    return '$_temp0';
  }

  @override
  String chatAttachmentsTopicHistory(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Topic history · $count messages',
      one: 'Topic history · $count message',
    );
    return '$_temp0';
  }

  @override
  String chatMentionCategoryResults(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count matches',
      one: '$count match',
    );
    return '$_temp0';
  }

  @override
  String chatMentionWhiteboardsStrokeCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count strokes',
      one: '$count stroke',
    );
    return '$_temp0';
  }

  @override
  String chatPermissionWorkflowMaxConcurrency(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'At most $count subagents at once',
      one: 'At most $count subagent at once',
    );
    return '$_temp0';
  }

  @override
  String chatPermissionWorkflowSaveArgsShowAll(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Show all $count arguments',
      one: 'Show all $count argument',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerProcessCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count processes',
      one: '$count process',
    );
    return '$_temp0';
  }

  @override
  String resourceManagerNetworkCount(int count, String dropped) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count requests · $dropped evicted or dropped',
      one: '$count request · $dropped evicted or dropped',
    );
    return '$_temp0';
  }

  @override
  String taskListWorkflowRunLiveCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count workflows running',
      one: '$count workflow running',
    );
    return '$_temp0';
  }

  @override
  String automationsErrorCreateLimit(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'You can keep up to $count scheduled tasks, including paused, completed, and failed tasks. Delete one before creating another.',
      one:
          'You can keep up to $count scheduled task, including paused, completed, and failed tasks. Delete one before creating another.',
    );
    return '$_temp0';
  }

  @override
  String automationsRunCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Ran $count times',
      one: 'Ran $count time',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaListWindowsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count windows',
      one: '$count window',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsWindowsFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count windows',
      one: 'Found $count window',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsTyped(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Typed $count characters',
      one: 'Typed $count character',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallCuaDetailsAppsFound(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Found $count running apps',
      one: 'Found $count running app',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageDailyChartDescription(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Token usage trend by day across $count days.',
      one: 'Token usage trend by day across $count day.',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$date\n$tokens tokens · $count messages',
      one: '$date\n$tokens tokens · $count message',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapWeeklyCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$date week\n$tokens tokens · $count messages',
      one: '$date week\n$tokens tokens · $count message',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCumulativeCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Through $date week cumulative\n$tokens tokens · $count messages',
      one: 'Through $date week cumulative\n$tokens tokens · $count message',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapToolCell(int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$date\n$tokens tokens · $count tools',
      one: '$date\n$tokens tokens · $count tool',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapWeeklyToolCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$date week\n$tokens tokens · $count tools',
      one: '$date week\n$tokens tokens · $count tool',
    );
    return '$_temp0';
  }

  @override
  String settingsUsageHeatmapCumulativeToolCell(
      int count, String date, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Through $date week cumulative\n$tokens tokens · $count tools',
      one: 'Through $date week cumulative\n$tokens tokens · $count tool',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunUsageValue(int count, num tokens) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$tokens tokens · $count steps',
      one: '$tokens tokens · $count step',
    );
    return '$_temp0';
  }

  @override
  String settingsSkillsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count skills · $enabled enabled',
      one: '$count skill · $enabled enabled',
    );
    return '$_temp0';
  }

  @override
  String get settingsSubagentsSaveConflict =>
      'A subagent with this name already exists.';

  @override
  String get settingsSubagentsSaveFailed =>
      'Could not save the subagent. Try again.';

  @override
  String settingsSubagentsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count subagents · $enabled enabled',
      one: '$count subagent · $enabled enabled',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsFooterSummary(int count, String enabled) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count plugins · $enabled enabled',
      one: '$count plugin · $enabled enabled',
    );
    return '$_temp0';
  }

  @override
  String quickPickFindResults(int count, String current) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$current / $count results',
      one: '$current / $count result',
    );
    return '$_temp0';
  }

  @override
  String chatMessageToolSliceNotice(int count, String shown) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Showing $shown / $count tool calls.',
      one: 'Showing $shown / $count tool call.',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowCardSteps(int count, String done) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$done/$count steps',
      one: '$done/$count step',
    );
    return '$_temp0';
  }

  @override
  String chatToolCallWorkflowRunTruncated(int count, String shown) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'Details shown for $shown of $count steps',
      one: 'Details shown for $shown of $count step',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsStoreViewMore(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'See $names, and $count more',
      zero: 'See $names',
    );
    return '$_temp0';
  }

  @override
  String get cmdNotSupportedYet =>
      'This server doesn\'t support that command yet. Update the server or try again later.';

  @override
  String get sidebarProjects => 'Projects';

  @override
  String get sidebarChats => 'Chats';

  @override
  String get taskListDeleteFailed => 'Could not delete task';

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
  String get signInErrorNetwork => 'Network error during sign-in';

  @override
  String get signInErrorDenied => 'Sign-in was declined';

  @override
  String get signInErrorExpired => 'Sign-in expired, try again';

  @override
  String get signInErrorInvalidState => 'Sign-in session mismatch, try again';

  @override
  String get signInErrorNotEntitled => 'This account has no eligible plan';

  @override
  String get signInErrorListenerUnavailable =>
      'Could not start the local sign-in listener';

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
  String get mediaPreviewPlay => 'Play';

  @override
  String get mediaPreviewPause => 'Pause';

  @override
  String get mediaPreviewSeek => 'Playback position';

  @override
  String get subagentsPageMaxConcurrentTitle => 'Max concurrent subagents';

  @override
  String get subagentsPageMaxConcurrentHint =>
      'How many subagents may run at the same time.';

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
  String reviewCiStatus(String status) {
    return 'CI: $status';
  }

  @override
  String get reviewSecretsScanFailed =>
      'Secret scan failed; commit is disabled';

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
  String get reviewBashChangesNotRewindable =>
      'Files changed by a command cannot be previewed or rewound on this device. Files changed with the editor still can.';

  @override
  String get reviewGitUnavailable =>
      'Git is not available on this device. File review still works, but git operations are disabled.';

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
  String get filesAccessTitle => 'All files access';

  @override
  String get filesAccessDescription =>
      'Lets Reev read and edit files in folders you choose on this device.';

  @override
  String get filesAccessGrant => 'Grant access';

  @override
  String get filesAccessGranted => 'Access granted';

  @override
  String get filesAccessPromptTitle => 'Allow access to your files?';

  @override
  String get filesAccessPromptBody =>
      'Reev needs all files access to work with the folders you pick. You can change this in Settings anytime.';

  @override
  String get modelRemovedPickAnother => 'This model was removed. Pick another.';

  @override
  String get filesNewFile => 'New file';

  @override
  String get homeSuggestionWeeklySummaryLabel => 'Weekly Summary';

  @override
  String get homeSuggestionWeeklySummaryPrompt =>
      'Summarize this week\'s changes, completed work, risks, and next steps.';

  @override
  String get homeSuggestionErrorFixLabel => 'Error Fix';

  @override
  String get homeSuggestionErrorFixPrompt =>
      'Find the reported errors, identify their root causes, and apply focused fixes.';

  @override
  String get homeSuggestionPptLabel => 'PPT Creation';

  @override
  String get homeSuggestionPptPrompt =>
      'Create a clean PowerPoint presentation from the requested topic and key points.';

  @override
  String get homeSuggestionIdleTaskLabel => 'Idle-time task';

  @override
  String settingsMcpPinsPendingTitle(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count tools waiting for approval',
      one: '$count tool waiting for approval',
    );
    return '$_temp0';
  }

  @override
  String get settingsMcpPinsPendingDescription =>
      'A connected MCP server offers tools you have not approved yet. Nothing runs until you approve it.';

  @override
  String get settingsMcpPinsStatusNew => 'New';

  @override
  String get settingsMcpPinsStatusChanged => 'Changed';

  @override
  String get settingsMcpPinsApprove => 'Approve';

  @override
  String get settingsMcpPinsDismiss => 'Dismiss';

  @override
  String get settingsDbStatusReady => '2P Mode ready';

  @override
  String get settingsDbStatusUnavailable => '2P Mode unavailable';

  @override
  String get settingsDbValidation =>
      'Host, port (1-65535), username and database are required.';

  @override
  String get composerOffline => 'You\'re offline. Your text is kept.';

  @override
  String get appOfflineStrip => 'Offline. Sending needs a network.';

  @override
  String get settingsBudgetTitle => 'Spending budget';

  @override
  String get settingsBudgetDescription =>
      'A hard stop. Model calls are refused once spending reaches the daily limit, until you approve an overrun.';

  @override
  String get settingsBudgetCurrentLimit => 'Daily limit';

  @override
  String get settingsBudgetNoLimit => 'No daily limit set';

  @override
  String get settingsBudgetSpent => 'Spent';

  @override
  String get settingsBudgetLimitField => 'Daily limit in USD';

  @override
  String get settingsBudgetSave => 'Save daily limit';

  @override
  String get settingsBudgetRemove => 'Remove daily limit';

  @override
  String get settingsBudgetSaved =>
      'Budget saved. Earlier overrun approvals were cleared.';

  @override
  String get settingsBudgetInvalid => 'Enter an amount greater than zero';

  @override
  String get settingsBudgetUnavailable =>
      'Budget is not available on this device';

  @override
  String get settingsBudgetExceededTitle => 'Budget reached';

  @override
  String get settingsBudgetApprove => 'Approve overrun';

  @override
  String get settingsBudgetApproved => 'Overrun approved';

  @override
  String get settingsBudgetApprovedNote =>
      'Overrun approved. Model calls are allowed past the limit.';

  @override
  String get settingsBudgetExceededMessage =>
      'Spending budget reached, so the model call was stopped. Approve an overrun in Settings > Usage stats to continue.';

  @override
  String settingsBudgetExceededMessageWithAmounts(String spent, String limit) {
    return 'Spending budget reached ($spent of $limit), so the model call was stopped. Approve an overrun in Settings > Usage stats to continue.';
  }

  @override
  String get settingsBudgetCostLabel => 'Total cost';

  @override
  String get settingsBudgetCostEstimatedLabel => 'Estimated cost';

  @override
  String settingsBudgetCostUnpriced(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count calls have no price',
      one: '$count call has no price',
    );
    return '$_temp0';
  }

  @override
  String shareIntakeFileRevoked(String name) {
    return 'Couldn\'t add $name: the app that shared it no longer allows access.';
  }

  @override
  String shareIntakeFileTooLarge(String name) {
    return 'Couldn\'t add $name: the shared files together are over 64 MB.';
  }

  @override
  String get composerMic => 'Dictate';

  @override
  String get composerMicStop => 'Stop dictation';

  @override
  String get composerSpeechFailed => 'Voice input failed.';

  @override
  String composerSpeechFailedCode(String code) {
    return 'Voice input failed (code $code).';
  }

  @override
  String get composerSpeechNoMatch => 'Nothing was heard. Try again.';

  @override
  String get composerSpeechPermission =>
      'Allow microphone access when the system asks.';

  @override
  String get composerSpeechPermissionBlocked =>
      'The microphone is blocked for this app. Allow it in system settings.';

  @override
  String get composerSpeechNetwork =>
      'Voice input needs a connection. Check the network and try again.';

  @override
  String get composerSpeechLanguage =>
      'This language is not available for voice input. Install its speech pack in system settings.';

  @override
  String get composerSpeechNoEngine => 'No speech recognizer on this device.';

  @override
  String get composerSpeechOnDevice =>
      'On-device recognition is not available for this language. Turn it off or install the language pack.';

  @override
  String get composerSpeechAudio =>
      'The microphone is busy in another app. Close it and try again.';

  @override
  String get composerSpeechBusy =>
      'Voice input is busy. Try again in a moment.';

  @override
  String reviewCommentTitleLine(String line) {
    return 'Comment on line $line';
  }

  @override
  String get reviewCommentHint => 'Tell the agent what to change';

  @override
  String get reviewCommentSend => 'Send to agent';

  @override
  String get reviewCommentCancel => 'Cancel';

  @override
  String get reviewCommentSent => 'Comment sent to the agent';

  @override
  String get reviewCommentFailed => 'The comment could not be sent.';

  @override
  String get codeHeaderComment => 'Comment';

  @override
  String get settingsBudgetDailyLiftWarning =>
      'Approving also lifts the daily limit: spending is allowed past it for the rest of the day, until you save the limits again.';

  @override
  String get settingsBudgetDailyLifted =>
      'Approved. The daily limit is lifted for the rest of the day.';

  @override
  String get settingsBudgetNoSession =>
      'Open a session first, then approve the overrun from there.';

  @override
  String get settingsModelProviderAccountSignedIn => 'Signed in';

  @override
  String settingsModelProviderAccountSignedInAs(String email) {
    return 'Signed in as $email';
  }

  @override
  String get settingsModelProviderAccountUsageNotLoaded =>
      'Usage not loaded yet';

  @override
  String settingsModelProviderAccountUsageSession(String percent) {
    return 'Session: $percent% left';
  }

  @override
  String get settingsModelProviderAccountUsageSessionLimit =>
      'Session: limit reached';

  @override
  String settingsModelProviderAccountUsageWeekly(String percent) {
    return 'Weekly: $percent% left';
  }

  @override
  String get settingsModelProviderAccountUsageWeeklyLimit =>
      'Weekly: limit reached';

  @override
  String settingsModelProviderAccountResetsIn(String time) {
    return 'Resets in $time';
  }

  @override
  String get settingsModelProviderAccountSignOut => 'Sign out';

  @override
  String get settingsModelProviderAccountNoModelsYet =>
      'No models yet. Discover what this account can use.';

  @override
  String get settingsModelProviderDiscoveryNoneFound =>
      'Discovery found no models for this account.';

  @override
  String get settingsModelProviderDiscoveryNotSignedIn =>
      'This account is not signed in, so no models could be loaded.';

  @override
  String get settingsModelProviderDiscoveryNetwork =>
      'Could not reach the server. Check the connection and try again.';

  @override
  String get settingsModelProviderDiscoveryNotJson =>
      'The reply from the server could not be read. Try again.';

  @override
  String settingsModelProviderDiscoveryHttp(String status) {
    return 'The server returned $status while listing models.';
  }

  @override
  String get settingsModelProviderAccountDiscoveryFailed =>
      'Discovery failed. Try again.';

  @override
  String get settingsModelProviderRetry => 'Retry';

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

  @override
  String settingsModelProviderAccountUsageAge(String age) {
    return 'Updated $age ago';
  }

  @override
  String get settingsPermissionTimeoutTitle => 'Permission timeout';

  @override
  String get settingsPermissionTimeoutSubtitle =>
      'How long an unanswered permission request waits before it is denied.';

  @override
  String settingsPermissionTimeoutDefaultLabel(String seconds) {
    return 'Default: $seconds seconds';
  }

  @override
  String settingsPermissionTimeoutInvalidRange(String min, String max) {
    return 'Enter a whole number from $min to $max seconds.';
  }

  @override
  String get settingsPermissionTimeoutCannotSave =>
      'Cannot save right now. The current timeout is unchanged.';

  @override
  String get commonSaved => 'Saved';

  @override
  String get commonUnitSeconds => 'seconds';

  @override
  String get settingsDbPoolIdleTitle => 'Warm connection idle timeout';

  @override
  String get settingsDbPoolIdleSubtitle =>
      'Close a warm 2P database connection after it sits unused this long. 0 keeps it open until the app closes.';

  @override
  String settingsDbPoolIdleDefaultLabel(String minutes) {
    return 'Default: $minutes minutes';
  }

  @override
  String get settingsDbPoolIdleNeverClosesLabel => 'Never closes by age';

  @override
  String settingsDbPoolIdleInvalidNumber(String min, String max) {
    return 'Enter a whole number of minutes from $min to $max.';
  }

  @override
  String get settingsDbPoolIdleCannotSave =>
      'Cannot save right now. The idle timeout is unchanged.';

  @override
  String get settingsDbPoolIdleIgnored =>
      'The stored value is not a usable number of minutes, so the default applies.';

  @override
  String get commonUnitMinutes => 'minutes';

  @override
  String get memoryApprovalTitle => 'Save to memory?';

  @override
  String get memoryApprovalDescription =>
      'The agent wants to keep this in workspace memory. Nothing is written until you allow it.';

  @override
  String get memoryApprovalSave => 'Save';

  @override
  String get memoryApprovalDiscard => 'Do not save';

  @override
  String memoryApprovalRedacted(int count) {
    return 'Redacted secrets: $count';
  }

  @override
  String get memoryApprovalSaved => 'Saved to memory';

  @override
  String get memoryApprovalUndo => 'Undo';

  @override
  String memoryApprovalUndoFailed(String message) {
    return 'Undo failed: $message';
  }

  @override
  String memoryApprovalFailed(String message) {
    return 'The memory update failed: $message';
  }

  @override
  String get memoryApprovalsEntry => 'Memory approvals';

  @override
  String memoryApprovalsWaiting(int count) {
    return 'Waiting: $count';
  }

  @override
  String memoryApprovalsPlace(String place) {
    return 'Writes to $place';
  }

  @override
  String commonDurationMinutes(int count) {
    return '${count}m';
  }

  @override
  String commonDurationHours(int count) {
    return '${count}h';
  }

  @override
  String commonDurationDays(int count) {
    return '${count}d';
  }

  @override
  String get storageUnattributed => 'unattributed';

  @override
  String get storageLabelChatHistory => 'chat history';

  @override
  String get storageLabelRowSpill => 'row spill';

  @override
  String get storageLabelJobLogs => 'job logs';

  @override
  String get storageLabelSearchIndex => 'search index';

  @override
  String get storageLabelCache => 'cache';

  @override
  String get storageLabelAppFiles => 'app files';

  @override
  String get storageLabelAppCache => 'app cache';

  @override
  String get storageLabelAppRoot => 'app root';

  @override
  String storageEntryFiles(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files',
      one: '1 file',
      zero: 'no files',
    );
    return '$_temp0';
  }

  @override
  String storageFilesCounted(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count files counted',
      one: '1 file counted',
      zero: 'no files counted',
    );
    return '$_temp0, walk stopped at the entry budget: these are floors, not totals.';
  }

  @override
  String commonDaysAgo(int count) {
    return '${count}d ago';
  }

  @override
  String get commonAnd => 'and';

  @override
  String get storageMaintenanceRunUnknown => 'unknown';

  @override
  String storageMaintenanceNewerBuild(String build, String expected) {
    return 'the status was written by a newer build (version $build); this build reads version $expected';
  }

  @override
  String get storageMaintenanceNeverRan =>
      'the pass has not run on this device';

  @override
  String storageMaintenanceCouldNotFinish(String ago, String error) {
    return 'last run $ago, could not finish: $error';
  }

  @override
  String storageMaintenanceNoPassYet(int seconds) {
    return 'no pass yet: the loop is looking every ${seconds}s';
  }

  @override
  String storageMaintenanceNothingToDo(String ago) {
    return 'last run $ago, nothing to do';
  }

  @override
  String storageMaintenanceDid(String ago, String did) {
    return 'last run $ago, $did';
  }

  @override
  String get storageMaintenanceChangedNothing => 'changed nothing';

  @override
  String get storageMaintenanceFoldedIndex => 'folded the search index';

  @override
  String storageMaintenanceRemovedSnapshots(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'removed $count snapshots ($size)',
      one: 'removed 1 snapshot ($size)',
      zero: 'removed no snapshots ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceTrimmedTranscripts(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'trimmed the oldest tool output in $count sessions ($size)',
      one: 'trimmed the oldest tool output in 1 session ($size)',
      zero: 'trimmed no transcripts ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceRemovedAttachments(int count, String size) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'removed $count attachment copies ($size)',
      one: 'removed 1 attachment copy ($size)',
      zero: 'removed no attachment copies ($size)',
    );
    return '$_temp0';
  }

  @override
  String storageMaintenanceStaleLoop(String ago) {
    return ' (the loop last looked $ago and has not since)';
  }

  @override
  String storageMaintenancePrefix(String body) {
    return 'maintenance: $body';
  }

  @override
  String get storageCacheTrimUnverified =>
      'Could not tell which files a message still uses, so nothing was trimmed.';

  @override
  String get settingsPluginsReviewAwaiting => 'Awaiting review';

  @override
  String get settingsPluginsReviewApproved => 'Approved';

  @override
  String get settingsPluginsReviewHooks => 'Hooks';

  @override
  String get settingsPluginsReviewMcp => 'MCP servers';

  @override
  String get settingsPluginsReviewScripts => 'Scripts';

  @override
  String get settingsPluginsReviewPendingHooks =>
      'This plugin runs hooks, awaiting your review';

  @override
  String settingsPluginsReviewPendingServers(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other:
          'This plugin ships $count MCP servers ($names), awaiting your review',
      one: 'This plugin ships 1 MCP server ($names), awaiting your review',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsReviewPendingScripts(int count, String names) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: 'This plugin ships $count scripts ($names), awaiting your review',
      one: 'This plugin ships 1 script ($names), awaiting your review',
    );
    return '$_temp0';
  }

  @override
  String settingsPluginsReviewAllowed(String kinds) {
    return 'Allowed: $kinds';
  }

  @override
  String get sessionPaneRewindTitle => 'Rewind';

  @override
  String get sessionPaneRewindHere => 'Rewind to here';

  @override
  String get sessionPaneRewindSwipeHint => 'Swipe to rewind to this message';

  @override
  String get sessionPaneRewindActions => 'Rewind options';

  @override
  String get sessionPaneActRestoreAll => 'Restore code and conversation';

  @override
  String get sessionPaneActRestoreAllHint =>
      'Files and chat go back to this point';

  @override
  String get sessionPaneActConversation => 'Restore conversation only';

  @override
  String get sessionPaneActConversationHint =>
      'Chat goes back, files stay as they are';

  @override
  String get sessionPaneActCode => 'Restore code only';

  @override
  String get sessionPaneActCodeHint => 'Files go back, chat stays as it is';

  @override
  String get sessionPaneActSummarize => 'Summarize from here';

  @override
  String get sessionPaneActSummarizeHint =>
      'Replace later messages with a short summary';

  @override
  String get sessionPaneDryRun => 'Files that will change';

  @override
  String get sessionPaneDryRunNone => 'No files will change';

  @override
  String get sessionPaneDryRunLoading => 'Checking files';

  @override
  String get sessionPaneConfirmRewind => 'Rewind';

  @override
  String get sessionPaneConfirmSummarize => 'Summarize';

  @override
  String get sessionPaneChooseConflict => 'Choose how to handle the conflicts';

  @override
  String get sessionPaneTurnDone => 'Done';

  @override
  String get sessionPaneTurnUpcoming => 'Not run';

  @override
  String sessionPaneFilesSelected(String n, String total) {
    return '$n of $total files selected';
  }

  @override
  String get sessionPaneSession => 'This session';

  @override
  String get sessionPaneCacheHit => 'Cache hit';

  @override
  String get sessionPaneModels => 'By model';

  @override
  String get sessionPaneBudgets => 'Budgets';

  @override
  String sessionPaneBudgetOf(String spent, String limit) {
    return '$spent of $limit';
  }

  @override
  String get sessionPaneOverBudget => 'Over budget';

  @override
  String get sessionPaneNearBudget => 'Close to the limit';

  @override
  String get sessionPaneMobileData => 'Mobile data';

  @override
  String get sessionPaneWifiOnly => 'Wi-Fi only';

  @override
  String get sessionPaneWifiOnlyHint => 'Pause large transfers on mobile data';

  @override
  String get sessionPaneDataThisMonth => 'Used this month';

  @override
  String get sessionPaneRecorder => 'Recorder';

  @override
  String sessionPaneShare(String pct) {
    return '$pct% of cost';
  }

  @override
  String get sessionPaneSubError => 'Could not load subagents';

  @override
  String sessionPaneSubSummary(String running, String done, String failed) {
    return '$running running, $done done, $failed failed';
  }

  @override
  String get sessionPaneTabInbox => 'Inbox';

  @override
  String get sessionPaneInboxEmpty => 'Inbox is empty';

  @override
  String sessionPaneInboxUnread(String n) {
    return '$n unread';
  }

  @override
  String get sessionPaneNewAuto => 'New automation';

  @override
  String get sessionPaneTemplates => 'Templates';

  @override
  String get sessionPaneEditAuto => 'Edit automation';

  @override
  String get sessionPanePrompt => 'What should it do?';

  @override
  String get sessionPaneBudget => 'Budget per run (USD)';

  @override
  String get sessionPaneDeleteAuto => 'Delete automation';

  @override
  String get sessionPaneDeleteAutoBody =>
      'This removes the automation and its run history.';

  @override
  String get sessionPaneProfile => 'Profile';

  @override
  String get sessionPaneWeekdays => 'Weekdays';

  @override
  String get sessionPaneCronExpr => 'Cron expression';

  @override
  String get sessionPaneCronInvalid => 'Use 5 fields, e.g. 0 9 * * 1-5';

  @override
  String get sessionPaneOnce => 'Once';

  @override
  String sessionPaneEveryN(String n) {
    return 'Every $n min';
  }

  @override
  String get sessionPaneEveryOne => 'Every 1 min';

  @override
  String get sessionPaneEveryTwo => 'Every 2 min';

  @override
  String get sessionPanePaused => 'Paused';

  @override
  String sessionPaneNextAt(String when) {
    return 'Next: $when';
  }

  @override
  String sessionPaneLastAt(String when) {
    return 'Last: $when';
  }

  @override
  String get sessionPaneNeverRun => 'Never ran';

  @override
  String sessionPaneMissed(String n) {
    return '$n missed';
  }

  @override
  String sessionPaneMissedHint(String n) {
    return '$n runs were missed while the device was off';
  }

  @override
  String get sessionPaneApprovalNeeded => 'Needs approval';

  @override
  String get sessionPaneExactCommand => 'Exact command';

  @override
  String get sessionPaneExactDiff => 'Exact change';

  @override
  String get sessionPaneRunFailed => 'Run failed';

  @override
  String get sessionPanePromptRequired => 'Describe what it should do';

  @override
  String get sessionPaneBudgetInvalid => 'Enter a number';

  @override
  String get sessionPaneUseTemplate => 'Use template';

  @override
  String sessionPaneFromAuto(String name) {
    return 'From $name';
  }

  @override
  String get sessionPaneHourly => 'Hourly';

  @override
  String get sessionPaneAt => 'at';

  @override
  String get settingsPersonalizationTitle => 'Personalization';

  @override
  String get settingsPersonalizationDescription =>
      'Instructions written here apply to every session on this device. The agent reads this file at the start of each session; a session that is already running keeps the text it started with.';

  @override
  String get settingsPersonalizationPlaceholder =>
      'Write your standing instructions for the agent…';

  @override
  String get settingsPersonalizationEditorLabel => 'Your instructions';

  @override
  String get settingsPersonalizationSaved => 'Saved';

  @override
  String get settingsPersonalizationSaveFailed =>
      'Could not save. Your text is still here; try again.';

  @override
  String get settingsPersonalizationLoadFailed =>
      'Could not read your instructions.';

  @override
  String settingsPersonalizationSaveNotLanded(String sent, String stored) {
    return 'The save did not land: the file holds $stored bytes, not $sent.';
  }

  @override
  String settingsPersonalizationSizeCount(String used, String limit) {
    return '$used / $limit';
  }

  @override
  String get settingsPersonalizationSizeOverLimit =>
      'Over the limit. Shorten it before saving.';

  @override
  String get settingsPersonalizationDirty => 'Unsaved changes';

  @override
  String get settingsPersonalizationCannotSave => 'Cannot save right now.';

  @override
  String get settingsPersonalizationLoading => 'Reading your instructions…';

  @override
  String get settingsPersonalizationLocalOnly =>
      'This editor is available on this device. Your instructions are a file on the machine the agent runs on, so open settings on that device to change them.';

  @override
  String get settingsProjectsNav => 'Projects';

  @override
  String get settingsProjectsTitle => 'Projects';

  @override
  String get settingsProjectsDescription =>
      'Projects group sessions by folder. Removing a project removes the grouping only: its sessions keep their files and stay in history.';

  @override
  String get settingsProjectsSearchHint => 'Search projects';

  @override
  String get settingsProjectsClearSearch => 'Clear search';

  @override
  String get settingsProjectsSortLabel => 'Sort';

  @override
  String get settingsProjectsSortLastActive => 'Last active';

  @override
  String get settingsProjectsSortName => 'Name';

  @override
  String get settingsProjectsSortSessions => 'Sessions';

  @override
  String settingsProjectsSessionsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count sessions',
      one: '$count session',
    );
    return '$_temp0';
  }

  @override
  String settingsProjectsRootsCount(int count) {
    String _temp0 = intl.Intl.pluralLogic(
      count,
      locale: localeName,
      other: '$count folders',
      one: '$count folder',
    );
    return '$_temp0';
  }

  @override
  String get settingsProjectsNoRoot => 'No folder';

  @override
  String get settingsProjectsRemove => 'Remove';

  @override
  String get settingsProjectsRemoveTitle => 'Remove project?';

  @override
  String settingsProjectsRemoveDescription(String name, String sessions) {
    return 'Removing $name removes the project, not its sessions. $sessions keep their files and stay in history.';
  }

  @override
  String get settingsProjectsRemoveFailed => 'Could not remove the project.';

  @override
  String settingsProjectsRemoved(String name) {
    return 'Removed $name.';
  }

  @override
  String get settingsProjectsUndo => 'Undo';

  @override
  String get settingsProjectsRestore => 'Restore';

  @override
  String settingsProjectsRestored(String name) {
    return 'Restored $name.';
  }

  @override
  String get settingsProjectsRestoreFailed => 'Could not restore the project.';

  @override
  String get settingsProjectsRemovalUnavailable =>
      'Removal is unavailable: the project list could not be read.';

  @override
  String get settingsProjectsAlreadyGone =>
      'That project is no longer in the list.';

  @override
  String settingsProjectsRemovedSection(int count) {
    return 'Removed ($count)';
  }

  @override
  String get settingsProjectsRemovedTitle => 'Removed projects';

  @override
  String get settingsProjectsLoadFailed => 'Could not read your projects.';

  @override
  String get settingsProjectsLoading => 'Reading your projects…';

  @override
  String get settingsProjectsEmpty => 'No projects yet.';

  @override
  String get settingsProjectsEmptySearch => 'No project matches that search.';

  @override
  String get settingsProjectsLocalOnly =>
      'Projects are managed on the device that hosts them, so open settings on that device.';
}
