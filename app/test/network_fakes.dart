import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_app/shell/network_state.dart';

/// Controllable stand-in for the platform connectivity source.
///
/// Widget tests must never touch the real channels. Flutter's EventChannel
/// reports the MissingPluginException raised while activating the stream
/// through FlutterError rather than through the stream, so a shell that
/// listens with no plugin behind it fails the test instead of degrading.
/// Override [networkSourceProvider] with this and the shell only ever sees
/// this stream.
class FakeNetworkSource implements NetworkSource {
  FakeNetworkSource([this.availability = NetworkAvailability.online]);

  /// What [read] answers. `unknown` is what a build with no plugin answers,
  /// and the shell then never listens.
  NetworkAvailability availability;

  final _controller = StreamController<NetworkAvailability>.broadcast();

  /// How many times the shell asked for [changes]. A shell that asks while
  /// nothing implements the channel is the regression this guards.
  int changesRequested = 0;

  @override
  Future<NetworkAvailability> read() async => availability;

  @override
  Stream<NetworkAvailability> get changes {
    changesRequested++;
    return _controller.stream;
  }

  /// What the OS callback would deliver: a change in the link set.
  void emit(NetworkAvailability a) {
    availability = a;
    if (!_controller.isClosed) _controller.add(a);
  }

  void setOffline() => emit(NetworkAvailability.offline);
  void setOnline() => emit(NetworkAvailability.online);

  Future<void> close() => _controller.close();
}

/// Override [networkSourceProvider] with a fake source. Keep the instance to
/// drive it from the test body.
List<Override> networkOverrides([FakeNetworkSource? source]) =>
    [networkSourceProvider.overrideWithValue(source ?? FakeNetworkSource())];
