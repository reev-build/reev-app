import 'dart:async';
import 'dart:io';

import 'src/ws/ws_channel.dart';

class _IoChannel implements WsChannel {
  _IoChannel(this._ws) {
    _ws.listen(
      (d) {
        if (d is String) {
          _ctl.add(d);
        } else {
          // binary frames are not part of this transport (server closes on them too)
          _ws.close(WebSocketStatus.unsupportedData);
        }
      },
      onError: (Object e) => _ctl.addError(e),
      onDone: _ctl.close,
      cancelOnError: false,
    );
  }
  final WebSocket _ws;
  final _ctl = StreamController<String>();
  @override
  Stream<String> get messages => _ctl.stream;
  @override
  void send(String text) => _ws.add(text);
  @override
  Future<void> close() async {
    try {
      await _ws.close().timeout(const Duration(seconds: 1));
    } catch (_) {}
  }
}

/// dart:io WebSocket connector. Header-only bearer token; Origin is set explicitly when given.
Future<WsChannel> ioWsConnector(Uri uri, Map<String, String> headers) async {
  try {
    final ws = await WebSocket.connect(uri.toString(), headers: headers)
        .timeout(const Duration(seconds: 10));
    ws.pingInterval = null; // heartbeat is the protocol-level v4/ping
    return _IoChannel(ws);
  } on WebSocketException catch (e) {
    throw WsUpgradeRejected(e.message);
  }
}
