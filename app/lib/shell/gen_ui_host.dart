import 'dart:async';

import 'package:reev_session_pane/reev_session_pane.dart';
import 'package:url_launcher/url_launcher.dart';

import 'host_services.dart';

/// GenUiHost backed by the hub `gen-ui` channel (services lane) over the
/// app's HostRpc. Documents come from `gen-ui readDocument` (host-output-root
/// confined), widget state from `gen-ui getState/setState`, and the durable
/// cross-instance change feed is the `gen-ui.onStateChanged` hub event.
class RpcGenUiHost implements GenUiHost {
  RpcGenUiHost({
    required HostRpc rpc,
    required Stream<({String name, Object? payload})>? events,
    required String workspacePath,
    required String sessionId,
    required bool Function() canSend,
    required bool Function() online,
    required Future<void> Function(String prompt, Map<String, Object?> source)
    sendUserMessage,
  }) : _rpc = rpc,
       _events = events,
       _workspacePath = workspacePath,
       _sessionId = sessionId,
       _canSend = canSend,
       _online = online,
       _sendUserMessage = sendUserMessage;

  final HostRpc _rpc;
  final Stream<({String name, Object? payload})>? _events;
  final String _workspacePath;
  final String _sessionId;
  final bool Function() _canSend;
  final bool Function() _online;
  final Future<void> Function(String prompt, Map<String, Object?> source)
  _sendUserMessage;

  /// Local echo so a state set from this device notifies listeners without
  /// waiting for the hub round-trip.
  final _localEcho = StreamController<GenUiWidgetState?>.broadcast(sync: true);

  Map<String, Object?> _scope() => {
    'workspacePath': _workspacePath,
    'sessionId': _sessionId,
  };

  Map<String, Object?> _target(GenUiStateTarget t) => {
    ..._scope(),
    if (t.workspaceIdentity != null) 'workspaceIdentity': t.workspaceIdentity,
    'path': t.path,
  };

  @override
  Future<({String path, String html})> readDocument(
    GenUiStateTarget target,
  ) async {
    // Hub contract: params is an argument array for every gen-ui method
    // (rpc-fixtures gen-ui/getState.json: "params": [ {...} ]). readDocument
    // and getState take the flat target as argument 0; setState takes
    // {target, state}. A bare object here fails with
    // proto.invalidPayload: params must be an argument array.
    final res = await _rpc('host/gen-ui/readDocument', {
      'args': [_target(target)],
    });
    final m = (res as Map).cast<String, Object?>();
    return (path: m['path'] as String, html: m['html'] as String);
  }

  @override
  Future<Object?> getState(GenUiStateTarget target) =>
      _rpc('host/gen-ui/getState', {
        'args': [_target(target)],
      });

  @override
  Future<void> setState(GenUiStateTarget target, GenUiWidgetState state) async {
    await _rpc('host/gen-ui/setState', {
      'args': [
        {'target': _target(target), 'state': state.toJson()},
      ],
    });
    _localEcho.add(state);
  }

  @override
  Stream<GenUiWidgetState?> onStateChanged(GenUiStateTarget target) {
    final key = buildGenUiStateKey(target);
    final remote =
        _events
            ?.where((e) => e.name == 'gen-ui.onStateChanged')
            .map((e) => e.payload)
            .where((p) => p is Map)
            .cast<Map>()
            .where(
              (m) =>
                  buildGenUiStateKey(
                    _targetFromJson(
                      (m['target'] as Map).cast<String, Object?>(),
                    ),
                  ) ==
                  key,
            )
            .map(
              (m) => m['state'] == null
                  ? null
                  : GenUiWidgetState.parse(m['state']),
            ) ??
        const Stream<GenUiWidgetState?>.empty();
    return StreamGroup.merge([remote, _localEcho.stream]);
  }

  GenUiStateTarget _targetFromJson(Map<String, Object?> m) => GenUiStateTarget(
    workspacePath: m['workspacePath'] as String? ?? _workspacePath,
    workspaceIdentity: m['workspaceIdentity'] as String?,
    sessionId: m['sessionId'] as String? ?? _sessionId,
    path: m['path'] as String,
  );

  @override
  bool get canSendFollowUp => _canSend();

  @override
  Future<void> sendFollowUp(
    GenUiStateTarget target,
    String prompt,
    String? title,
  ) {
    return _sendUserMessage(prompt, {
      'kind': 'genUi',
      'path': target.path,
      if (title != null) 'title': title,
    });
  }

  @override
  Future<void> openExternal(String url) async {
    final uri = Uri.parse(url);
    if (uri.scheme != 'http' && uri.scheme != 'https') {
      throw ArgumentError('gen-ui openExternal only allows http(s): $url');
    }
    await launchUrl(uri, mode: LaunchMode.externalApplication);
  }

  @override
  bool get online => _online();
}

/// Minimal broadcast merge (avoids a package:async dependency here).
class StreamGroup {
  static Stream<T> merge<T>(List<Stream<T>> streams) {
    final subs = <StreamSubscription<T>>[];
    var done = 0;
    late StreamController<T> out;
    out = StreamController<T>.broadcast(
      onListen: () {
        for (final s in streams) {
          subs.add(
            s.listen(
              out.add,
              onError: out.addError,
              onDone: () {
                if (++done == streams.length && !out.isClosed) out.close();
              },
            ),
          );
        }
      },
      onCancel: () async {
        for (final s in subs) {
          await s.cancel();
        }
      },
    );
    return out.stream;
  }
}
