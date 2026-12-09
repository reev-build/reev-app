import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:reev_l10n/reev_l10n.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// The notifications row.
///
/// While the OS permission is granted, or on a host that never asks for it,
/// this is the local preference it has always been: it decides whether a task
/// notification fires, and nothing outside the app is in the way.
///
/// Once POST_NOTIFICATIONS has been denied, Android will not show the prompt a
/// second time, so the row stops pretending to be a preference. The description
/// says the OS is blocking notifications and the action opens this app's
/// notification settings page, the only place the switch can be turned on. The
/// local preference is kept rather than replaced: it still governs whether a
/// task notification fires once the OS allows one.
class NotificationRow extends StatefulWidget {
  const NotificationRow({
    super.key,
    required this.l,
    required this.c,
    required this.env,
  });

  final ReevL10n l;
  final SettingsController c;
  final SettingsEnv env;

  @override
  State<NotificationRow> createState() => _NotificationRowState();
}

class _NotificationRowState extends State<NotificationRow>
    with WidgetsBindingObserver {
  /// null until the first read lands, and on every host that has no OS
  /// permission to read. Both render the preference, which is the row's
  /// baseline: nothing is claimed before something is known.
  bool? _granted;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_read());
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// The person leaves for the Android page and comes back: re-read instead of
  /// leaving the row describing the state it had when they left.
  @override
  void didChangeAppLifecycleState(AppLifecycleState s) {
    if (s == AppLifecycleState.resumed) unawaited(_read());
  }

  Future<void> _read() async {
    final read = widget.env.notificationsPermission;
    if (read == null) return;
    final granted = await read();
    if (!mounted || granted == _granted) return;
    setState(() => _granted = granted);
  }

  Future<void> _open() async {
    final open = widget.env.openNotificationSettings;
    if (open == null) return;
    await open();
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.l;
    final c = widget.c;
    final blocked =
        _granted == false && widget.env.openNotificationSettings != null;
    if (!blocked) {
      return SettingsRow(
        label: l.settingsNotification,
        description: l.settingsNotificationDescription,
        control: switchControl(
          l.settingsNotification,
          c.notificationEnabled,
          (v) => c.update((s) => s.notificationEnabled = v),
        ),
      );
    }
    return SettingsRow(
      label: l.settingsNotification,
      description: l.notificationDeniedHint,
      control: SettingsPillButton(
        label: l.notificationOpenSettings,
        onPressed: _open,
      ),
    );
  }
}
