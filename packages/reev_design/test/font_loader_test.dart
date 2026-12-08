import 'package:flutter_test/flutter_test.dart';
import 'package:reev_design/testing.dart';

// The icons font lives in the SDK, not in a package asset, so the loader has to
// find the SDK. When it cannot, it must say which paths it tried: a loader that
// silently loads nothing draws every Icon as tofu and leaves the run green, and
// a golden recorded that way differs from one recorded with the icons present.
void main() {
  test('a missing icons font names the path it tried', () {
    expect(
      () => resolveMaterialIconsFont(const ['/no-such-sdk']),
      throwsA(isA<StateError>().having(
        (e) => e.message,
        'message',
        contains('/no-such-sdk/bin/cache/artifacts/material_fonts/'
            'MaterialIcons-Regular.otf'),
      )),
    );
  });

  test('the SDK root is five levels up from the dart binary', () {
    expect(
      sdkRootOf('/opt/flutter/bin/cache/dart-sdk/bin/dart'),
      '/opt/flutter',
    );
  });
}
