import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/ask_auto_resolution_wire.dart';
import '../state/db_pool_idle_wire.dart';
import '../state/permission_timeout_wire.dart';
import '../state/session_migration_wire.dart';
import '../state/user_instructions_wire.dart';
import '../state/project_management_wire.dart';
import '../state/settings_state.dart';
import '../widgets/parts.dart';

/// Platform facts the original reads from `usePlatform()`.
/// Reads the OS notification permission. Null where no OS prompt exists
/// (desktop, web, a test fixture): the notifications row then stays the plain
/// local preference it has always been, because that is all it is there.
typedef NotificationsPermissionRead = Future<bool> Function();

/// Opens this app's system notification settings page - the route back after a
/// deny. Null on the same hosts as [NotificationsPermissionRead].
typedef NotificationSettingsOpen = Future<bool> Function();

class SettingsEnv {
  const SettingsEnv({
    this.isDesktop = false,
    this.isWindows = false,
    this.isLinux = false,
    this.isMac = false,
    this.hasWorkspace = true,
    this.isRemoteWorkspace = false,
    this.workspacePath,
    this.powerWire,
    this.permissionTimeoutWire,
    this.askAutoResolutionWire,
    this.dbPoolIdleWire,
    this.sessionMigration,
    this.userInstructionsWire,
    this.projectManagementWire,
    this.notificationsPermission,
    this.openNotificationSettings,
  });
  final bool isDesktop,
      isWindows,
      isLinux,
      isMac,
      hasWorkspace,
      isRemoteWorkspace;

  /// The workspace this page was opened from, when there is one. The Migration section's
  /// "current workspace" filter narrows to it; with no path the filter is offered and
  /// disabled, and the section says so rather than silently scanning everything.
  final String? workspacePath;

  /// Push a power setting to the hub and get its answer. Null on a host that
  /// cannot take it (no hub connection, desktop, tests): the power card then
  /// renders nothing, because a control with nowhere to go is not a control.
  final PowerSettingsWire? powerWire;

  /// Read or write the permission timeout through the hub. Null when there is
  /// no route (desktop, a fixture): the row then renders nothing, because a
  /// control with nowhere to write is not a control.
  final PermissionTimeoutWire? permissionTimeoutWire;

  /// Read or write the AskUserQuestion auto-resolution switch through the hub. Null when there is no
  /// route (desktop, a fixture): the row then renders nothing, because a control with nowhere to
  /// write is not a control - and a switch kept on the device is a switch the engine never sees.
  final AskAutoResolutionWire? askAutoResolutionWire;

  /// Read or write the 2P pool idle window through the hub. Null when there is
  /// no route (desktop, a fixture): the row then renders nothing, because a
  /// control with nowhere to write is not a control.
  final DbPoolIdleWire? dbPoolIdleWire;

  /// The Claude session scan, shared with the onboarding wizard so the two surfaces read
  /// one scan. Null when the app has no host to ask: the Migration section then draws the
  /// unavailable state instead of an empty result, because a control with nowhere to go is
  /// not a control and an empty list is a claim.
  final SessionMigrationWire? sessionMigration;

  /// Read or write the personalization document (`<files>/.zcode/AGENTS.md`) through the hub. Null
  /// when there is no route (web, desktop, a fixture): the section then says where the editor lives
  /// instead of drawing one that cannot save.
  final UserInstructionsWire? userInstructionsWire;

  /// Read and change the project tree through the hub. Null when there is no route (web, desktop, a
  /// fixture): the Projects section then says where projects are managed instead of drawing a list
  /// it cannot act on.
  final ProjectManagementWire? projectManagementWire;

  /// Reads the OS notification permission. Null where no OS prompt exists
  /// (desktop, web, a fixture): the row is then the plain local preference it
  /// has always been, because that is all it is there.
  final NotificationsPermissionRead? notificationsPermission;

  /// Opens this app's system notification settings page. Null on the same hosts
  /// as [notificationsPermission]: with nowhere to open, the row keeps its
  /// switch instead of an action that would do nothing.
  final NotificationSettingsOpen? openNotificationSettings;
}

/// What every section builder receives.
class SectionScope {
  const SectionScope({
    required this.controller,
    required this.env,
    required this.l,
  });
  final SettingsController controller;
  final SettingsEnv env;
  final ReevL10n l;
  SettingsController get c => controller;
}

/// Vertical stack with the original `space-y-8` rhythm (32).
class SectionStack extends StatelessWidget {
  const SectionStack({super.key, required this.children, this.gap = 6});
  final List<Widget> children;
  final double gap;
  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (var i = 0; i < children.length; i++) ...[
        if (i > 0) SizedBox(height: gap),
        children[i],
      ],
    ],
  );
}

/// Switch cell used by most General rows.
Widget switchControl(String label, bool value, ValueChanged<bool> onChanged) =>
    SettingsSwitch(value: value, onChanged: onChanged, label: label);

/// Row with a text field in the control cell + Save (terminal font, proxy...).
class SettingsTextEntryRow extends StatefulWidget {
  const SettingsTextEntryRow({
    super.key,
    required this.label,
    required this.description,
    required this.value,
    required this.hint,
    required this.onSave,
    this.saveLabel,
  });
  final String label, description, value, hint;
  final String? saveLabel;
  final ValueChanged<String> onSave;
  @override
  State<SettingsTextEntryRow> createState() => _SettingsTextEntryRowState();
}

class _SettingsTextEntryRowState extends State<SettingsTextEntryRow> {
  late final _c = TextEditingController(text: widget.value);
  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = ReevL10n.of(context);
    final c = context.colors;
    final t = context.typography;
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 18,
        vertical: 10,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      widget.label,
                      style: t.base.copyWith(
                        color: c.foreground,
                        fontWeight: FontWeight.w500,
                      ),
                    ),
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 4),
                      child: Text(
                        widget.description,
                        style: t.sm.copyWith(
                          color: c.foregroundSubtle,
                          height: 1.4,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 12),
              SettingsPillButton(
                label: widget.saveLabel ?? l.settingsDataBaseDirSave,
                onPressed: () => widget.onSave(_c.text.trim()),
              ),
            ],
          ),
          const SizedBox(height: 8),
          SettingsTextField(controller: _c, hint: widget.hint),
        ],
      ),
    );
  }
}

String itemCountLabel(ReevL10n l, int n) => l.settingsResourceGroupItem(n);

/// Header block for resource list sections (title + description + actions).
class ResourceSectionHeader extends StatelessWidget {
  const ResourceSectionHeader({
    super.key,
    required this.description,
    required this.actions,
  });
  final String? description;
  final Widget actions;
  @override
  Widget build(BuildContext context) {
    final c = context.colors;
    return Wrap(
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.start,
      spacing: 12,
      runSpacing: 12,
      children: [
        if (description != null)
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 560),
            child: Text(
              description!,
              style: context.typography.base.copyWith(
                color: c.foregroundSubtle,
                height: 1.5,
              ),
            ),
          ),
        actions,
      ],
    );
  }
}
