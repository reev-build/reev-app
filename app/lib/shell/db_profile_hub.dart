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

/// Whether the composer offers 2P Mode.
///
/// It is NOT gated on a saved profile or a successful test. The host registers the eight Db tools
/// unconditionally (backend/crates/reev-android/src/inproc.rs:614-621), and each one refuses at call
/// time with the specific cause and the fix: no profile / no saved password / the pool is down
/// (backend/crates/reev-agent-tools/src/db_tools.rs:23-43). Gating the whole mode on a working
/// connection hid the feature behind a test that needs a server the user may not have yet, so the
/// composer offered no 2P at all and the report came back as "the database tools do not exist"
/// (Ahmed, 2026-12-06 14:47). His ruling the same afternoon: the tools show with no profile and
/// refuse with the named cause.
///
/// The one case the mode stays out of the menu is a platform with no db-profile hub: the provider
/// above answers null there, and nothing in that build can serve a Db tool.
final twopAvailableProvider = Provider<bool>((ref) {
  return ref.watch(dbProfileProvider).when(
        // A bundle - even the empty one the form renders before anything is saved - means the host
        // answered the channel, so the tools exist and will name their own refusal.
        data: (bundle) => bundle != null,
        // The channel exists and failed. Offering the mode is still right and the tools report the
        // cause; hiding it would turn a hub error into "this build has no database tools".
        error: (_, __) => true,
        // Before the hub answers, do not offer a mode this platform may not have.
        loading: () => false,
      );
});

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
