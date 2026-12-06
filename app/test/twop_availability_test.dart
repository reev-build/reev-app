import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_app/shell/db_profile_hub.dart';
import 'package:reev_settings/reev_settings.dart';

/// The 2P gate is about whether the HOST serves the Db tools, not about whether a database answers.
/// Before this, `twopAvailable` was `availability.available` (profile saved + secret + last test ok),
/// so a user with no server never saw the mode and reported that the database tools do not exist.
void main() {
  ProviderContainer host(DbProfileBundle? bundle) =>
      ProviderContainer(overrides: [dbProfileProvider.overrideWith((ref) async => bundle)]);

  Future<bool> offered(ProviderContainer c) async {
    await c.read(dbProfileProvider.future);
    return c.read(twopAvailableProvider);
  }

  test('offered with no profile saved and no test run: the tools name the cause', () async {
    final c = host(const DbProfileBundle());
    addTearDown(c.dispose);
    expect(await offered(c), isTrue);
  });

  test('offered when a profile is saved but nothing is reachable yet', () async {
    final c = host(const DbProfileBundle(
      availability: DbAvailability(profileFile: true, secretReady: false, available: false, visible: true),
    ));
    addTearDown(c.dispose);
    expect(await offered(c), isTrue);
  });

  test('offered when the connection is ready', () async {
    final c = host(const DbProfileBundle(
      availability: DbAvailability(profileFile: true, secretReady: true, available: true, visible: true),
    ));
    addTearDown(c.dispose);
    expect(await offered(c), isTrue);
  });

  test('absent on a platform with no db-profile hub: null bundle means no Db tools exist', () async {
    final c = host(null);
    addTearDown(c.dispose);
    expect(await offered(c), isFalse);
  });
}
