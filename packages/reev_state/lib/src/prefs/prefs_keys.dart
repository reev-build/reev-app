/// Every localStorage key used by the web app. Names are kept byte-identical
/// so data can be migrated and so the golden key list stays diffable.
class PrefsKeys {
  PrefsKeys._();
  static const theme = 'zcode-theme';
  static const darkVariant = 'zcode-dark-variant';
  static const localePreference = 'zcode-locale-preference';
  static const uiFontSizePx = 'zcode-ui-font-size-px';
  static const interfaceMode = 'zcode-interface-mode';
  static const performanceMode = 'zcode-performance-mode';
  static const powerSettings = 'reev.powerSettings';
  static const lastRoute = 'zcode-last-route';
  static const lastEditorId = 'zcode-last-editor-id';
  static const lastAgentProvider = 'zcode-last-agent-provider';
  static const settingsLastSection = 'zcode-settings-last-section';
  static const notificationEnabled = 'zcode-notification-enabled';
  static const notificationSoundEnabled = 'zcode-notification-sound-enabled';
  static const sourceUpdateNotifications = 'zcode-source-update-notifications-v1';
  static const codePreviewSettings = 'zcode-code-preview-settings';
  static const taskOrderPrefix = 'zcode-task-order:';
  static const groupedTaskCollapsedGroups = 'zcode-grouped-task-collapsed-groups';
  static const workspaceExpansion = 'zcode-workspace-expansion';
  static const chatPromptHistoryPrefix = 'zcode-chat-prompt-history:';
  static const v4ClientId = 'zcode-v4-client-id:v1';
  static const v4PendingCommands = 'zcode-v4-pending-commands:v1';
  static const jwtInvalidRestart = 'zcode:auth:jwt-invalid-restart';
  static const codingPlanReportContext = 'zcode:coding-plan:report-context';
  static const sideFloatingAnchor = 'zcode:side-pane-full-view:floating-anchor';
  static const sidebarWidthPx = 'zcode:workspace-shell:sidebar-width-px';
  static const globalNotice = 'zcode:global-notice:v1';
  static const workflowRunAcknowledged = 'zcode-workflow-run-acknowledged';
  static const taskSnapshotCache = 'zcode-task-snapshot-cache:v1';
  static const startPlanReminderPrefix = 'zcode:start-plan-reminder:v1:';
  static const composerDraftsPrefix = 'zcode-v4-composer-drafts:v1:';
  static const pendingTaskDraftPrefix = 'zcode-pending-task-draft:v1:';
  static const workbenchGroups = 'zcode-v4-session-workbench-groups:v1';
  static const paneLayoutV2 = 'zcode-v4-pane-layout:v2';
  static const tabsRestore = 'zcode-tabs-restore:v1';
  static const route = 'zcodeRoute';

  /// One-shot navigation hints. In Flutter these are route arguments, not
  /// stored; kept only so migration code can delete leftovers.
  static const settingsIntentKeys = <String>[
    'zcode-settings-mcp-intent',
    'zcode-settings-plugin-intent',
    'zcode-settings-skill-intent',
    'zcode-settings-hooks-intent',
    'zcode-settings-subagents-intent',
    'zcode-settings-commands-intent',
    'zcode-settings-automation-intent',
    'zcode-settings-model-intent',
  ];
}
