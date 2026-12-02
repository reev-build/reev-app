import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

import 'package:reev_screens/reev_screens.dart';

import '../l10n/app_localization.dart';
import '../shell/connection.dart';

/// Direct-connect form: server URL (ws/wss), access token, optional origin.
/// Relay-v2 pairing links are detected and rejected with a clear message.
class ConnectScreen extends StatefulWidget {
  const ConnectScreen({
    super.key,
    required this.clientId,
    required this.onConnect,
    this.initial,
  });
  final String clientId;
  final HubConnection? initial;
  final void Function(HubConnection) onConnect;
  @override
  State<ConnectScreen> createState() => _ConnectScreenState();
}

class _ConnectScreenState extends State<ConnectScreen> {
  late final _url = TextEditingController(text: widget.initial?.uri.toString() ?? '');
  late final _token = TextEditingController(text: widget.initial?.token ?? '');
  late final _origin = TextEditingController(text: widget.initial?.origin ?? '');
  String? _error;

  @override
  void dispose() {
    _url.dispose();
    _token.dispose();
    _origin.dispose();
    super.dispose();
  }

  void _submit() {
    final l = ScreensL10n.of(context);
    final parsed = parseServerUrl(_url.text);
    final String? err = switch (parsed) {
      ConnectRelayUnsupported() => l.connectRelayUnsupported,
      ConnectInvalid(:final reason) => switch (reason) {
          'empty' => l.connectErrEmpty,
          'scheme' => l.connectErrScheme,
          _ => l.connectErrUrl,
        },
      ConnectOk() => _token.text.trim().isEmpty ? l.connectErrToken : null,
    };
    if (err != null) {
      setState(() => _error = err);
      return;
    }
    final origin = _origin.text.trim();
    widget.onConnect(HubConnection(
      uri: (parsed as ConnectOk).uri,
      token: _token.text.trim(),
      clientId: widget.clientId,
      origin: origin.isEmpty ? null : origin,
    ));
  }

  @override
  Widget build(BuildContext context) {
    final l = ScreensL10n.of(context);
    final colors = context.colors;
    final type = context.typography;
    Widget label(String t) => Padding(
          padding: const EdgeInsetsDirectional.only(start: 4, bottom: 6, top: 14),
          child: Text(t, style: type.sm.copyWith(color: colors.foregroundSubtle)),
        );
    return ColoredBox(
      color: colors.background,
      child: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(20),
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 440),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Semantics(
                    header: true,
                    child: Text(l.connectTitle, style: type.xl.copyWith(color: colors.foreground)),
                  ),
                  const SizedBox(height: 6),
                  Text(l.connectBody, style: type.sm.copyWith(color: colors.foregroundSubtle)),
                  label(l.connectUrlLabel),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    // Merge so the text field node itself carries the
                    // label/hint (the visual label is a sibling Text).
                    child: MergeSemantics(
                      child: Semantics(
                        label: l.connectUrlLabel,
                        hint: 'wss://host:port',
                        child: ReevTextField(
                          key: const ValueKey('connect.url'),
                          controller: _url,
                          hint: 'wss://host:port',
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  label(l.connectTokenLabel),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: MergeSemantics(
                      child: Semantics(
                        label: l.connectTokenLabel,
                        child: ReevTextField(
                          key: const ValueKey('connect.token'),
                          controller: _token,
                          obscureText: true,
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  label(l.connectOriginLabel),
                  Directionality(
                    textDirection: TextDirection.ltr,
                    child: MergeSemantics(
                      child: Semantics(
                        label: l.connectOriginLabel,
                        hint: 'https://host',
                        child: ReevTextField(
                          key: const ValueKey('connect.origin'),
                          controller: _origin,
                          hint: 'https://host',
                          mobileInputSafe: false,
                          onSubmitted: (_) => _submit(),
                        ),
                      ),
                    ),
                  ),
                  if (_error != null)
                    Padding(
                      padding: const EdgeInsets.only(top: 12),
                      child: Semantics(
                        liveRegion: true,
                        child: Text(_error!,
                            key: const ValueKey('connect.error'),
                            style: type.sm.copyWith(color: colors.destructive)),
                      ),
                    ),
                  const SizedBox(height: 20),
                  // 48dp minimum tap target (Android a11y); visual height
                  // grows from the button's own 44.
                  ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: 48),
                    child: ReevButton(
                      key: const ValueKey('connect.submit'),
                      label: context.r.remoteActionConnect,
                      onPressed: _submit,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
