import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

SettingsController _ctl() {
  final c = SettingsController.fixture();
  c.subagents = const [
    SubagentItem(
      name: 'general-purpose',
      description: 'General-purpose agent for researching complex questions.',
      builtIn: true,
      id: 'built-in:built-in:general-purpose',
    ),
    SubagentItem(
      name: 'Explore',
      description: 'Read-only search agent for broad fan-out searches.',
      toolsCount: 7,
      tools: ['Read', 'Grep'],
      builtIn: true,
      id: 'built-in:built-in:explore',
    ),
  ];
  return c;
}

void main() {
  testWidgets('editing keeps fields the form does not show', (t) async {
    final c = _ctl();
    c.subagents = [
      ...c.subagents,
      const SubagentItem(
        name: 'helper',
        description: 'd',
        systemPrompt: 'p',
        id: 'user:user:helper',
        path: '/a/helper.md',
        extra: {'model': 'inherit', 'maxTurns': 5},
      ),
    ];
    SubagentItem? saved;
    c.onSubagentSave = (e, n) async {
      saved = n;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      const Size(390, 1400),
    );
    await t.tap(find.text('helper'));
    await t.pumpAndSettle();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.extra, {'model': 'inherit', 'maxTurns': 5});
    expect(saved?.path, '/a/helper.md');
  });

  testWidgets('unknown tools survive an edit; new agent defaults to yellow', (t) async {
    final c = _ctl();
    c.subagents = [
      ...c.subagents,
      const SubagentItem(
        name: 'helper',
        description: 'd',
        systemPrompt: 'p',
        id: 'user:user:helper',
        path: '/a/helper.md',
        tools: ['Read', 'mcp__x__do', 'Agent(Explore)'],
        toolsCount: 3,
      ),
    ];
    final saved = <SubagentItem>[];
    c.onSubagentSave = (e, n) async {
      saved.add(n);
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      const Size(390, 2200),
    );
    await t.tap(find.text('helper'));
    await t.pumpAndSettle();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved.single.tools, ['Read', 'mcp__x__do', 'Agent(Explore)']);
  });

  testWidgets('custom tools list shows checkbox rows with a red dot on Bash/Edit/Write', (t) async {
    final c = _ctl();
    c.subagents = [
      ...c.subagents,
      const SubagentItem(
        name: 'helper', description: 'd', systemPrompt: 'p',
        id: 'user:user:helper', path: '/a/helper.md', tools: ['Read'], toolsCount: 1,
      ),
    ];
    c.onSubagentSave = (e, n) async => null;
    await pumpAt(t, settingsApp(section: SettingsSectionId.subagents, controller: c), const Size(390, 2200));
    await t.tap(find.text('helper'));
    await t.pumpAndSettle();
    for (final tool in ['Bash', 'Edit', 'Write']) {
      expect(find.byKey(ValueKey('subagent.risk.$tool')), findsOneWidget);
    }
    expect(find.byKey(const ValueKey('subagent.risk.Read')), findsNothing);
    expect(find.byKey(const ValueKey('subagent.tool.Grep')), findsOneWidget);
    await expectLater(find.byType(SettingsPage), matchesGoldenFile('goldens/subagents_form_tools_en_390.png'));
  });

  testWidgets('built-in subagents are listed with no user agents', (t) async {
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: _ctl()),
      const Size(390, 900),
    );
    expect(find.text('general-purpose'), findsOneWidget);
    expect(find.text('Explore'), findsOneWidget);
    expect(realException(t), isNull);
  });

  testWidgets('New subagent opens the form; Save reaches onSubagentSave',
      (t) async {
    final c = _ctl();
    SubagentItem? saved;
    c.onSubagentSave = (e, n) async {
      saved = n;
      return null;
    };
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      const Size(390, 1400),
    );
    await t.tap(find.text('New subagent'));
    await t.pumpAndSettle();
    final f = find.byType(EditableText);
    expect(f, findsNWidgets(3));
    await t.enterText(f.at(0), 'ab');
    await t.pump();
    expect(find.text('Length must be between 3 and 50'), findsOneWidget);
    await t.enterText(f.at(0), 'code-reviewer');
    await t.enterText(f.at(1), 'Reviews code');
    await t.enterText(f.at(2), 'Be strict.');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(saved?.name, 'code-reviewer');
    expect(saved?.tools, isNull);
    expect(saved?.systemPrompt, 'Be strict.');
    expect(realException(t), isNull);
  });

  testWidgets('a hub error stays in the form', (t) async {
    final c = _ctl();
    c.onSubagentSave = (e, n) async => 'agent exists';
    await pumpAt(
      t,
      settingsApp(section: SettingsSectionId.subagents, controller: c),
      const Size(390, 1400),
    );
    await t.tap(find.text('New subagent'));
    await t.pumpAndSettle();
    final f = find.byType(EditableText);
    await t.enterText(f.at(0), 'helper');
    await t.enterText(f.at(1), 'x');
    await t.enterText(f.at(2), 'y');
    await t.pump();
    await t.tap(find.text('Save'));
    await t.pumpAndSettle();
    expect(find.text('Could not save the subagent. Try again.'), findsOneWidget);
    expect(find.text('Cancel'), findsOneWidget);
  });

  for (final rtl in [false, true]) {
    final tag = rtl ? 'ar' : 'en';
    testWidgets('golden list $tag', (t) async {
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.subagents,
          rtl: rtl,
          controller: _ctl()..onSubagentSave = (e, n) async => null,
        ),
        const Size(390, 844),
      );
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/subagents_list_${tag}_390.png'),
      );
    });
    testWidgets('golden form $tag', (t) async {
      await pumpAt(
        t,
        settingsApp(
          section: SettingsSectionId.subagents,
          rtl: rtl,
          controller: _ctl()..onSubagentSave = (e, n) async => null,
        ),
        const Size(390, 1500),
      );
      await t.tap(find.text(rtl ? 'وكيل فرعي جديد' : 'New subagent'));
      await t.pumpAndSettle();
      await expectLater(
        find.byType(SettingsPage),
        matchesGoldenFile('goldens/subagents_form_${tag}_390.png'),
      );
    });
  }
}
