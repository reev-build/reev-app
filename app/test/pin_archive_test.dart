import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_app/l10n/app_localization.dart';
import 'package:reev_app/sidebar/connected_sidebar.dart';
import 'package:reev_design/reev_design.dart';

void main() {
  testWidgets('taskOf reads pinned/archived from the session summary', (t) async {
    SidebarTaskProbe? p;
    await t.pumpWidget(MaterialApp(
      theme: ReevTheme.zaiDark(),
      locale: const Locale('en'),
      supportedLocales: AppL10n.supportedLocales,
      localizationsDelegates: AppL10n.delegates,
      home: Builder(builder: (c) {
        final a = taskOf({'sessionId': 'a', 'pinned': true}, c);
        final b = taskOf({'sessionId': 'b', 'archived': true}, c);
        final d = taskOf({'sessionId': 'd'}, c);
        p = SidebarTaskProbe(a.pinned, b.archived, d.pinned || d.archived);
        return const SizedBox();
      }),
    ));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    expect(p!.pinned, isTrue);
    expect(p!.archived, isTrue);
    expect(p!.plain, isFalse);
  });
}

class SidebarTaskProbe {
  SidebarTaskProbe(this.pinned, this.archived, this.plain);
  final bool pinned, archived, plain;
}
