/// Pure-Dart host side of the gen-ui WebView bridge: the MCP-apps style
/// postMessage protocol from ui/src/gen-ui/adapters/page.ts, with the
/// allowlisted methods and schema validation from
/// shared/src/gen-ui/contract.ts. No WebView types here; the card wires
/// [send] to the injected shim and feeds guest messages to [handleGuestMessage].
library;

import 'dart:async';
import 'dart:convert';

import 'gen_ui_contract.dart';

enum GenUiPhase { loading, ready, error }

class GenUiBridgeSnapshot {
  const GenUiBridgeSnapshot({
    this.phase = GenUiPhase.loading,
    this.height = 240,
    this.error,
    this.hovered = false,
    this.escapeSequence = 0,
  });

  final GenUiPhase phase;

  /// Content height: 240px initial, 10000px ceiling (CONTRACT.md).
  final int height;
  final String? error;
  final bool hovered;
  final int escapeSequence;

  GenUiBridgeSnapshot copy({
    GenUiPhase? phase,
    int? height,
    String? error,
    bool? hovered,
    int? escapeSequence,
  }) =>
      GenUiBridgeSnapshot(
        phase: phase ?? this.phase,
        height: height ?? this.height,
        error: error,
        hovered: hovered ?? this.hovered,
        escapeSequence: escapeSequence ?? this.escapeSequence,
      );
}

/// Host services the bridge needs. The shell/hub implements them.
abstract class GenUiBridgeDelegate {
  /// Current theme: 'light' | 'dark'.
  String get theme;

  /// `--gen-ui-*` variables + font sizes projected into the guest.
  Map<String, String> get styleVariables;

  /// Latest stored widget state for this instance (host context key
  /// `zcode/genUiState`), or null.
  Object? get storedState;

  /// Persist a validated state snapshot. Serialized saves (the original
  /// chains them so writes never interleave).
  Future<void> saveState(GenUiWidgetState state);

  /// True when the session binding can send (not read-only/stale/hidden).
  bool get canSendFollowUp;

  /// Send the follow-up as a USER message tagged source.kind "genUi".
  Future<void> sendFollowUp(String prompt, String? title);

  /// Platform opener for validated http(s) links.
  Future<void> openExternal(String url);

  /// Confirm sheet: returns the (possibly edited) prompt to send, or null
  /// when the user cancels. Used by follow-up without a fresh gesture.
  Future<String?> confirmFollowUp(String prompt);

  /// Confirm sheet for external links: true opens.
  Future<bool> confirmOpenLink(String url);

  /// Android gesture check: last touch on this view within ~1s.
  bool consumeUserGesture();
}

class GenUiBridgeHost {
  GenUiBridgeHost({
    required this.delegate,
    required void Function(String message) send,
    this.handshakeTimeout = const Duration(seconds: 15),
    void Function()? onChanged,
  })  : _send = send,
        _onChanged = onChanged {
    _handshakeTimer = Timer(handshakeTimeout, () {
      if (_snapshot.phase == GenUiPhase.loading) {
        _fail('Gen UI handshake timed out');
      }
    });
  }

  final GenUiBridgeDelegate delegate;
  final void Function(String message) _send;
  final void Function()? _onChanged;
  final Duration handshakeTimeout;

  late final Timer _handshakeTimer;
  GenUiBridgeSnapshot _snapshot = const GenUiBridgeSnapshot();
  GenUiBridgeSnapshot get snapshot => _snapshot;

  bool _disposed = false;
  bool _visible = true;
  bool _sending = false;
  Future<void> _saves = Future.value();

  void setVisible(bool value) => _visible = value;

  void _update(GenUiBridgeSnapshot next) {
    if (_disposed) return;
    _snapshot = next;
    _onChanged?.call();
  }

  void _fail(Object error) {
    _update(_snapshot.copy(
        phase: GenUiPhase.error,
        error: error.toString(),
        height: _snapshot.height));
  }

  Map<String, Object?> _hostContext() => {
        'theme': delegate.theme,
        'styles': {
          'variables': {
            // MCP standard variables are enumerated SDK-side; gen-ui
            // projects its dedicated tokens through the extension context.
          },
        },
        genUiStyleContextKey: delegate.styleVariables,
        if (delegate.storedState != null)
          genUiStateContextKey: delegate.storedState,
      };

  void pushHostContext() {
    _sendMessage({
      'jsonrpc': '2.0',
      'method': 'ui/notifications/host-context-changed',
      'params': {'hostContext': _hostContext()},
    });
  }

  void _sendMessage(Map<String, Object?> message) => _send(jsonEncode(message));

  void _sendResult(Object? id, Object? result) =>
      _sendMessage({'jsonrpc': '2.0', 'id': id, 'result': result ?? const {}});

  void _sendError(Object? id, String message) => _sendMessage({
        'jsonrpc': '2.0',
        'id': id,
        'error': {'code': -32000, 'message': message},
      });

  void _assertCurrent() {
    if (_disposed) throw StateError('Gen UI instance was closed');
  }

  void _assertActiveVisible() {
    _assertCurrent();
    if (!_visible || _snapshot.phase != GenUiPhase.ready) {
      throw StateError('Gen UI is no longer active');
    }
  }

  /// Entry point for every guest->host postMessage payload (already a
  /// decoded JSON-RPC envelope string from the shim).
  Future<void> handleGuestMessage(String payload) async {
    if (_disposed) return;
    final Object? message;
    try {
      message = jsonDecode(payload);
    } catch (_) {
      return; // Not JSON: not ours, ignore.
    }
    if (message is! Map) return;
    final method = message['method'];
    final id = message['id'];
    try {
      switch (method) {
        case 'ui/initialize':
          _sendResult(id, {
            'protocolVersion': '2025-06-18',
            'hostInfo': {'name': 'zcode-gen-ui', 'version': '1'},
            'hostCapabilities': {
              'openLinks': {},
              'experimental': {'zcode/gen-ui': {}},
            },
            'hostContext': _hostContext(),
          });
        case 'ui/notifications/initialized':
          _handshakeTimer.cancel();
          _update(_snapshot.copy(phase: GenUiPhase.ready));
          pushHostContext();
        case 'ui/notifications/size-changed':
          final params = message['params'];
          final height = params is Map ? params['height'] : null;
          if (height is num && height.isFinite) {
            // Inline only: the preview keeps its own viewport height.
            final clamped = height.ceil().clamp(0, 10000);
            _update(_snapshot.copy(height: clamped, error: _snapshot.error));
          }
        case 'ui/open-link':
          await _handleOpenLink(id, message['params']);
        case genUiStateMethod:
          await _handleState(id, message['params']);
        case genUiFollowUpMethod:
          await _handleFollowUp(id, message['params']);
        case genUiPresentationMethod:
          _handlePresentation(id, message['params']);
        default:
          // Method allowlist: everything else is refused.
          if (id != null) _sendError(id, 'Method not allowed: $method');
      }
    } catch (error) {
      if (id != null) _sendError(id, error.toString());
    }
  }

  Future<void> _handleOpenLink(Object? id, Object? params) async {
    _assertCurrent();
    _assertActiveVisible();
    final url = params is Map ? params['url'] : null;
    if (url is! String) throw const FormatException('url required');
    final link = Uri.tryParse(url);
    if (link == null || (link.scheme != 'http' && link.scheme != 'https')) {
      throw const FormatException(
          'External links require an absolute HTTP(S) URL');
    }
    // Android spec v2: user gesture AND confirm sheet.
    if (!delegate.consumeUserGesture()) {
      throw StateError('External links require a user gesture');
    }
    _assertCurrent();
    _assertActiveVisible();
    if (!await delegate.confirmOpenLink(link.toString())) {
      throw StateError('Open link cancelled');
    }
    _assertCurrent();
    await delegate.openExternal(link.toString());
    _sendResult(id, const {});
  }

  Future<void> _handleState(Object? id, Object? params) async {
    _assertCurrent();
    final raw = params is Map ? params['state'] : null;
    final state = GenUiWidgetState.parse(raw);
    // Serialized saves: state changes never start a turn.
    final save = _saves.catchError((_) {}).then((_) {
      _assertCurrent();
      return delegate.saveState(state);
    });
    _saves = save;
    await save;
    _sendResult(id, const {});
  }

  Future<void> _handleFollowUp(Object? id, Object? params) async {
    _assertCurrent();
    _assertActiveVisible();
    if (_sending) throw StateError('A follow-up is already pending');
    final followUp = GenUiFollowUp.parse(params);
    if (!delegate.canSendFollowUp) {
      throw StateError('This session is read-only or disconnected');
    }
    _sending = true;
    try {
      var prompt = followUp.prompt;
      if (!delegate.consumeUserGesture()) {
        final confirmed = await delegate.confirmFollowUp(prompt);
        if (confirmed == null || confirmed.trim().isEmpty) {
          throw StateError('Follow-up cancelled');
        }
        prompt = confirmed.trim();
      }
      await _saves;
      _assertCurrent();
      _assertActiveVisible();
      if (!delegate.canSendFollowUp) {
        throw StateError('Session binding changed');
      }
      await delegate.sendFollowUp(prompt, followUp.title);
      _sendResult(id, const {});
    } finally {
      _sending = false;
    }
  }

  void _handlePresentation(Object? id, Object? params) {
    _assertCurrent();
    if (params is! Map) throw const FormatException('invalid presentation');
    for (final key in params.keys) {
      if (key != 'hovered' && key != 'escape') {
        throw FormatException('unknown key: $key');
      }
    }
    final hovered = params['hovered'];
    final escape = params['escape'];
    if (hovered != null && hovered is! bool) {
      throw const FormatException('invalid hovered');
    }
    if (escape != null && escape != true) {
      throw const FormatException('invalid escape');
    }
    _update(_snapshot.copy(
      height: _snapshot.height,
      error: _snapshot.error,
      hovered: hovered ?? _snapshot.hovered,
      escapeSequence: escape == true ? _snapshot.escapeSequence + 1 : null,
    ));
    if (id != null) _sendResult(id, const {});
  }

  void crash() => _fail('Gen UI page stopped');

  void dispose() {
    _disposed = true;
    _handshakeTimer.cancel();
  }
}
