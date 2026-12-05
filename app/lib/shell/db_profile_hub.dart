import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_settings/reev_settings.dart';

import 'host_services.dart';

/// Remote Database (2P Mode) profile: hub channel `host/db-profile`
/// (get / save / test / clear; event `db-profile/onDidChange` carries the
/// fresh bundle). Positional args ride in `{'args': [...]}` like the other
/// host/CHANNEL/METHOD calls. The password only ever goes up, never back.
final dbProfileProvider = FutureProvider<DbProfileBundle?>((ref) async {
  final rpc = ref.watch(hostRpcProvider);
  // No hub at all: the reference's "no endpoint, no section" case
  // (DatabaseProfileSection.tsx returns null when its fetch is unavailable).
  if (rpc == null) return null;
  // A hub that answers with an error stays an error. This used to be
  // `catch (_) { return null; }`, which turned every failure into "no
  // bundle": the section then vanished with no message anywhere,
  // indistinguishable from a platform without the feature, and 2P mode went
  // with it. An empty reply is not this case - it parses into a bundle and
  // renders the form the reference shows before anything is saved.
  return DbProfileBundle.fromJson(
    await rpc('host/db-profile/get', {'args': []}),
  );
});

/// 2P composer mode is offered only while the hub reports it usable
/// (profile saved, secret ready, last test ok).
final twopAvailableProvider = Provider<bool>(
  (ref) =>
      ref.watch(dbProfileProvider).valueOrNull?.availability.available ?? false,
);

Map<String, dynamic> dbProfileWire(DbProfileDraft d, {bool forTest = false}) => {
      if (!forTest) 'engine': 'mssql',
      'host': d.host,
      'port': d.port,
      'username': d.username,
      'database': d.database,
      'encrypt': d.encrypt,
      // Blank password = keep the stored secret (save) / use it (test).
      if (d.password.isNotEmpty) 'password': d.password,
      if (!forTest) 'systemPrompt': d.systemPrompt,
    };

Future<DbProfileBundle> saveDbProfile(HostRpc rpc, DbProfileDraft d) async =>
    DbProfileBundle.fromJson(await rpc('host/db-profile/save', {
      'args': [dbProfileWire(d)],
    }));

Future<DbLastTest?> testDbProfile(HostRpc rpc, DbProfileDraft d) async =>
    DbLastTest.fromJson(await rpc('host/db-profile/test', {
      'args': [dbProfileWire(d, forTest: true)],
    }));

Future<void> clearDbProfile(HostRpc rpc) =>
    rpc('host/db-profile/clear', {'args': []});
