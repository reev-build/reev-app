import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/host_services.dart';

import 'host_channels.dart';

/// A fake host transport that refuses a call whose `params` shape the real host would refuse.
///
/// The permissive fakes this replaces were typed `HostRpc` (a Map), so a call site that sent a Map
/// to a positional channel compiled and passed: the fake promised the shape the caller used. This
/// one sits behind both providers (`call` for Map callers, `callArgs` for array callers) and applies
/// the host's own rule from `host_channels.dart` - which is generated from the Rust that decides it.
///
/// On a shape the host would refuse it records the call in [violations] and throws a
/// [TestFailure], so the test fails where the call happens instead of quietly exercising the
/// degraded path a refused call leaves behind.
class StrictHost {
  StrictHost(this.handler);

  /// Answers one call. It receives the options object the handler expects: for a positional
  /// channel that is `args[0]` (or `{}` when the array is empty), for an object channel the object.
  final Future<Object?> Function(String method, Map<String, dynamic> params) handler;

  final List<String> violations = [];
  final List<String> methods = [];

  /// What the app's `hostRpcProvider` gets: a Map payload.
  Future<Object?> call(String method, Map<String, dynamic> params) async {
    // The table describes host channels. A bare method (engine namespaces like `session/...`,
    // `subagent/...`) is not a host channel and is forwarded untouched.
    if (!method.startsWith('host/')) return handler(method, params);
    final channel = _channelOf(method);
    final shape = hostChannels[channel]?.shape;
    if (shape == null) {
      violations.add('$method: channel "$channel" is not in host_channels.dart');
      throw TestFailure('$method: channel "$channel" is not in host_channels.dart; '
          'regenerate it with app/tool/gen_host_channels.py');
    }
    if (shape == HostParamsShape.args && params.isNotEmpty && !params.containsKey('args')) {
      violations.add('$method: sent an object to a positional channel');
      throw TestFailure('$method: the host refuses this. "$channel" reads params through the '
          'argument-array decoder (services_backend.rs:10-21), so an object with keys '
          '${params.keys.toList()} is refused with proto.invalidPayload before the handler. '
          'Send a positional array.');
    }
    methods.add(method);
    final forwarded = shape == HostParamsShape.args && params['args'] is List
        ? Map<String, dynamic>.from((params['args'] as List).isEmpty
            ? const <String, dynamic>{}
            : (params['args'] as List).first as Map)
        : params;
    return handler(method, forwarded);
  }

  /// What the app's `hostRpcArgsProvider` gets: a positional array.
  Future<Object?> callArgs(String method, List<Object?> args) async {
    final channel = _channelOf(method);
    final shape = hostChannels[channel]?.shape;
    if (shape == null) {
      violations.add('$method: channel "$channel" is not in host_channels.dart');
      throw TestFailure('$method: channel "$channel" is not in host_channels.dart; '
          'regenerate it with app/tool/gen_host_channels.py');
    }
    if (shape == HostParamsShape.object) {
      violations.add('$method: sent an array to an object channel');
      throw TestFailure('$method: the host refuses this. "$channel" reads an options object '
          '(${hostChannels[channel]!.source}), so a positional array is the wrong payload.');
    }
    methods.add(method);
    final first = args.isEmpty ? const <String, dynamic>{} : args.first;
    return handler(method, first is Map ? Map<String, dynamic>.from(first) : <String, dynamic>{});
  }

  static String _channelOf(String method) {
    final rest = method.startsWith('host/') ? method.substring(5) : method;
    final cut = rest.lastIndexOf('/');
    return cut == -1 ? rest : rest.substring(0, cut);
  }
}

/// Both providers over one [StrictHost]: the Map-typed one the app's call sites use and the
/// array-typed one its positional call sites use. Spread it into a ProviderContainer's overrides.
List<Override> strictHostOverrides(
    Future<Object?> Function(String method, Map<String, dynamic> params) handler) {
  final host = StrictHost(handler);
  return [
    hostRpcProvider.overrideWithValue(host.call),
    hostRpcArgsProvider.overrideWithValue(host.callArgs),
  ];
}

/// The same rule for tests whose fake is written against the positional transport
/// (`HostRpcArgs`, a List): the handler keeps receiving the argument array, and a call that the
/// host would refuse fails the test instead of passing.
class StrictArgsHost {
  StrictArgsHost(this.handler);

  final Future<Object?> Function(String method, List<Object?> args) handler;
  final List<String> violations = [];

  Future<Object?> call(String method, List<Object?> args) async {
    if (!method.startsWith('host/')) return handler(method, args);
    final channel = StrictHost._channelOf(method);
    final shape = hostChannels[channel]?.shape;
    if (shape == null) {
      violations.add('$method: channel "$channel" is not in host_channels.dart');
      throw TestFailure('$method: channel "$channel" is not in host_channels.dart; '
          'regenerate it with app/tool/gen_host_channels.py');
    }
    if (shape == HostParamsShape.object) {
      violations.add('$method: sent an array to an object channel');
      throw TestFailure('$method: the host refuses this. "$channel" reads an options object '
          '(${hostChannels[channel]!.source}), so a positional array is the wrong payload.');
    }
    return handler(method, args);
  }
}

/// Both providers over one [StrictArgsHost].
List<Override> strictHostOverridesArgs(
    Future<Object?> Function(String method, List<Object?> args) handler) {
  final host = StrictArgsHost(handler);
  return [
    hostRpcProvider.overrideWithValue((m, p) => host.call(m, [p])),
    hostRpcArgsProvider.overrideWithValue(host.call),
  ];
}
