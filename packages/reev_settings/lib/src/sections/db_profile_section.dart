import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import '../state/settings_state.dart';
import '../widgets/parts.dart';
import 'common.dart';

/// Client-side blocking validation (host/user/database required, port
/// 1..65535). The reference UI (DatabaseProfileSection.tsx) sends the raw
/// values and shows the server's schema error, so this is OFF to match it.
/// Flip to true to block Save/Test locally.
const bool kDbProfileClientValidation = false;

/// "Remote Database (2P Mode)" (reference: DatabaseProfileSection.tsx),
/// rendered at the end of the General section once the hub bundle has loaded
/// (the only availability field read here is secretReady). The password is write-only: the field starts
/// empty, a blank save keeps the stored secret, and it is cleared after
/// every save/clear.
class DbProfileSection extends StatefulWidget {
  const DbProfileSection({super.key, required this.scope});
  final SectionScope scope;
  @override
  State<DbProfileSection> createState() => _DbProfileSectionState();
}

class _DbProfileSectionState extends State<DbProfileSection> {
  final _host = TextEditingController();
  final _port = TextEditingController(text: '1433');
  final _user = TextEditingController();
  final _pass = TextEditingController();
  final _db = TextEditingController();
  final _prompt = TextEditingController();
  bool _encrypt = true;
  bool _invalid = false;
  bool _busy = false;
  String? _saveMsg;
  bool _saveOk = false;
  DbLastTest? _localTest;
  DbProfileBundle? _seen;

  SettingsController get _c => widget.scope.c;

  @override
  void initState() {
    super.initState();
    _c.addListener(_sync);
    _load(_c.dbProfile);
  }

  @override
  void dispose() {
    _c.removeListener(_sync);
    for (final t in [_host, _port, _user, _pass, _db, _prompt]) {
      t.dispose();
    }
    super.dispose();
  }

  /// Like the reference, the form is seeded once from the first bundle. Later
  /// bundles (test/save invalidation, db-profile/onDidChange) only refresh the
  /// status, the missing-secret hint and the password check; they never
  /// overwrite what the user is typing. Clear reseeds explicitly.
  void _sync() {
    if (_seen == null && _c.dbProfile != null) _load(_c.dbProfile);
    if (mounted) setState(() {});
  }

  void _load(DbProfileBundle? b) {
    _seen = b;
    final p = b?.profile;
    _host.text = p?.host ?? '';
    _port.text = '${p?.port ?? 1433}';
    _user.text = p?.username ?? '';
    _db.text = p?.database ?? '';
    _encrypt = p?.encrypt ?? true;
    _prompt.text = b?.systemPrompt ?? '';
    _pass.clear();
    _localTest = null;
  }

  int? get _portValue {
    final n = int.tryParse(_port.text.trim());
    return n != null && n >= 1 && n <= 65535 ? n : null;
  }

  bool get _valid =>
      !kDbProfileClientValidation ||
      _host.text.trim().isNotEmpty &&
      _user.text.trim().isNotEmpty &&
      _db.text.trim().isNotEmpty &&
      _portValue != null;

  DbProfileDraft _draft() => DbProfileDraft(
    host: _host.text.trim(),
    port: _portValue ?? 1433,
    username: _user.text.trim(),
    database: _db.text.trim(),
    encrypt: _encrypt,
    password: _pass.text,
    systemPrompt: _prompt.text,
  );

  Future<void> _save() async {
    final h = _c.onDbProfileSave;
    if (h == null) return;
    if (!_valid) {
      setState(() => _invalid = true);
      return;
    }
    setState(() {
      _invalid = false;
      _busy = true;
      _saveMsg = null;
    });
    final r = await h(_draft());
    if (!mounted) return;
    setState(() {
      _busy = false;
      _saveOk = r.error == null;
      _saveMsg = r.error ?? widget.scope.l.settingsDbSaved;
      if (r.bundle != null) _c.dbProfile = r.bundle;
      if (r.error == null) _pass.clear();
    });
  }

  Future<void> _test() async {
    final h = _c.onDbProfileTest;
    if (h == null) return;
    if (!_valid) {
      setState(() => _invalid = true);
      return;
    }
    setState(() {
      _invalid = false;
      _busy = true;
    });
    final r = await h(_draft());
    if (!mounted) return;
    setState(() {
      _busy = false;
      _localTest =
          r.test ?? DbLastTest(ok: false, error: r.error ?? '');
    });
  }

  Future<void> _clear() async {
    final h = _c.onDbProfileClear;
    if (h == null) return;
    setState(() => _busy = true);
    final err = await h();
    if (!mounted) return;
    setState(() {
      _busy = false;
      _saveOk = err == null;
      _saveMsg = err;
      if (err == null) {
        _c.dbProfile = const DbProfileBundle(
          availability: DbAvailability(visible: true),
        );
        _load(_c.dbProfile);
      }
    });
  }

  Widget _field(
    String label,
    TextEditingController ctl, {
    String? hint,
    bool obscure = false,
    int maxLines = 1,
    String? key,
    Widget? mark,
  }) {
    final c = context.colors;
    final t = context.typography;
    return Padding(
      padding: const EdgeInsetsDirectional.symmetric(
        horizontal: 16,
        vertical: 8,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Row(
            children: [
              Text(
                label,
                style: t.sm.copyWith(
                  color: c.foregroundSubtle,
                  fontWeight: FontWeight.w500,
                ),
              ),
              ?mark,
            ],
          ),
          const SizedBox(height: 6),
          Directionality(
            // Hostnames, usernames and passwords are data: always LTR.
            textDirection: maxLines > 1
                ? Directionality.of(context)
                : TextDirection.ltr,
            child: ReevTextField(
              key: key == null ? null : Key(key),
              controller: ctl,
              hint: hint,
              obscureText: obscure,
              maxLines: obscure ? 1 : maxLines,
              mobileInputSafe: false,
              onChanged: (_) => setState(() {}),
            ),
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = widget.scope.l;
    final b = _c.dbProfile;
    if (b == null) return const SizedBox.shrink();
    final c = context.colors;
    final t = context.typography;
    final test = _localTest;
    final secretMissing = b.profile != null && !b.availability.secretReady;
    String testText(DbLastTest x) => x.ok
        ? l.settingsDbTestOk('${x.latencyMs ?? 0}', x.serverVersion ?? '?')
        : (x.error == null || x.error!.isEmpty
              ? l.settingsDbTestFailed
              : '${l.settingsDbTestFailed}: ${x.error}');
    final canSave = _c.onDbProfileSave != null && !_busy;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.only(bottom: 8),
          child: Row(
            children: [
              Expanded(
                child: SettingsSubheading(
                  title: l.settingsDbTitle,
                  description: l.settingsDbSubtitle,
                ),
              ),
            ],
          ),
        ),
        SettingsGroupCard(
          children: [
            _field(l.settingsDbHost, _host, key: 'db-host', hint: 'db.example.com'),
            _field(l.settingsDbPort, _port, key: 'db-port', hint: '1433'),
            _field(l.settingsDbUsername, _user, key: 'db-user'),
            _field(
              l.settingsDbPassword,
              _pass,
              obscure: true,
              key: 'db-password',
              hint: b.availability.secretReady ? '••••••••' : null,
              // Reference shows a check after the label once the secret is
              // stored. Drawn as an icon: no bundled font has U+2713.
              mark: b.availability.secretReady
                  ? Padding(
                      padding: const EdgeInsetsDirectional.only(start: 4),
                      child: Icon(
                        Icons.check,
                        key: const Key('db-secret-ready'),
                        size: 14,
                        color: c.successSurfaceForeground,
                      ),
                    )
                  : null,
            ),
            if (secretMissing)
              Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: 16,
                  vertical: 4,
                ),
                child: Text(
                  l.settingsDbPasswordMissing,
                  key: const Key('db-password-missing'),
                  style: t.sm.copyWith(color: c.warningSurfaceForeground),
                ),
              ),
            _field(l.settingsDbDatabase, _db, key: 'db-database'),
            SettingsRow(
              label: l.settingsDbEncrypt,
              control: SettingsSwitch(
                label: l.settingsDbEncrypt,
                value: _encrypt,
                onChanged: (v) => setState(() => _encrypt = v),
              ),
            ),
            _field(
              l.settingsDbSystemPrompt,
              _prompt,
              hint: l.settingsDbSystemPromptPlaceholder,
              maxLines: 5,
              key: 'db-prompt',
            ),
            Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: 16,
                vertical: 8,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (_invalid)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(bottom: 8),
                      child: Text(
                        l.settingsDbValidation,
                        key: const Key('db-validation'),
                        style: t.sm.copyWith(color: c.destructive),
                      ),
                    ),
                  Wrap(
                    spacing: 8,
                    runSpacing: 0,
                    children: [
                      SettingsPillButton(
                        key: const Key('db-save'),
                        label: l.settingsDbSave,
                        primary: true,
                        onPressed: canSave ? _save : null,
                      ),
                      SettingsPillButton(
                        key: const Key('db-test'),
                        label: l.settingsDbTest,
                        onPressed: !_busy && _c.onDbProfileTest != null
                            ? _test
                            : null,
                      ),
                      SettingsPillButton(
                        key: const Key('db-clear'),
                        label: l.settingsDbClear,
                        destructive: true,
                        onPressed: !_busy &&
                                _c.onDbProfileClear != null &&
                                b.profile != null
                            ? _clear
                            : null,
                      ),
                    ],
                  ),
                  if (_saveMsg != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 6),
                      child: Text(
                        _saveMsg!,
                        key: const Key('db-save-result'),
                        style: t.sm.copyWith(
                          color: _saveOk ? c.successSurfaceForeground : c.destructive,
                        ),
                      ),
                    ),
                  if (test != null)
                    Padding(
                      padding: const EdgeInsetsDirectional.only(top: 6),
                      child: Text(
                        testText(test),
                        key: const Key('db-test-result'),
                        style: t.sm.copyWith(
                          color: test.ok
                              ? c.successSurfaceForeground
                              : c.destructive,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ),
      ],
    );
  }
}
