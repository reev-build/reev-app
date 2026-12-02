// Composer trigger/panel widget tests: @ / # / $ mention panels with group
// routing, the / slash picker, dismissal by signature, pick behavior. The
// trigger rules are ported from the original MentionPlugin.tsx /
// SlashCommandPlugin.tsx (pane T).
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';
import 'package:reev_session_pane/reev_session_pane.dart';

class _MentionSrc implements ComposerMentionSource {
  _MentionSrc(this.byCategory);
  final Map<MentionCategory, List<MentionItem>> byCategory;
  final requests = <MentionRequest>[];
  @override
  Future<List<MentionItem>> fetch(MentionRequest request) async {
    requests.add(request);
    return byCategory[request.category] ?? const [];
  }
}

class _SlashSrc implements ComposerSlashSource {
  _SlashSrc(this.items);
  final List<SlashSuggestion> items;
  final queries = <String>[];
  @override
  Future<List<SlashSuggestion>> fetch(String query) async {
    queries.add(query);
    return items;
  }
}

MentionItem _mi(String label, MentionCategory cat,
        {String? value, String description = '', String? kind, bool disabled = false}) =>
    MentionItem(
        id: '${cat.name}:$label',
        category: cat,
        label: label,
        description: description,
        value: value ?? label,
        markdown: '[$label](./$label)',
        data: kind == null ? null : MentionItemData(kind: kind),
        disabled: disabled);

class _Sent {
  final texts = <String>[];
  final chips = <List<ComposerChip>>[];
}

Widget _app(Widget child, {bool rtl = false}) => MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ReevTheme.zaiLight(),
      locale: Locale(rtl ? 'ar' : 'en'),
      supportedLocales: const [Locale('en'), Locale('ar')],
      localizationsDelegates: [...GlobalMaterialLocalizations.delegates],
      home: Scaffold(body: Align(alignment: Alignment.bottomCenter, child: child)),
    );

Composer _composer(_Sent s,
        {ComposerMentionSource? mention,
        ComposerSlashSource? slash,
        void Function(String)? onWhiteboard}) =>
    Composer(
      enabled: true,
      running: false,
      mode: ApprovalMode.normal,
      onSend: (t, c) async {
        s.texts.add(t);
        s.chips.add(c);
      },
      onStop: () {},
      onModeChanged: (_) {},
      mentionSource: mention,
      slashSource: slash,
      onWhiteboardMentionSelected: onWhiteboard,
    );

void _phone(WidgetTester t) {
  t.view.physicalSize = const Size(412 * 2.75, 915 * 2.75);
  t.view.devicePixelRatio = 2.75;
  addTearDown(t.view.reset);
}

Finder get _field => find.byKey(const Key('composer-field'));
Finder get _panel => find.byKey(const Key('mention-panel'));

Future<void> _type(WidgetTester t, String s) async {
  await t.enterText(_field, s);
  await t.pump();
  await t.pump(const Duration(milliseconds: 50));
}

_MentionSrc _fullSource() => _MentionSrc({
      MentionCategory.plugins: [_mi('clock', MentionCategory.plugins)],
      MentionCategory.files: [
        _mi('main.dart', MentionCategory.files,
            description: 'lib/main.dart'),
        _mi('docs', MentionCategory.files, kind: 'directory'),
      ],
      MentionCategory.sessions: [
        _mi('Login fix', MentionCategory.sessions, value: 'sess_1'),
      ],
      MentionCategory.whiteboards: [
        _mi('Sketch', MentionCategory.whiteboards, value: 'board_1'),
      ],
      MentionCategory.skills: [
        _mi('code-review', MentionCategory.skills),
        _mi('commit', MentionCategory.skills),
      ],
    });

void main() {
  for (final rtl in [false, true]) {
    final tag = rtl ? 'rtl' : 'ltr';

    testWidgets('@ opens the grouped context panel in routing order ($tag)',
        (t) async {
      _phone(t);
      final src = _fullSource();
      await t.pumpWidget(
          _app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, '@');
      expect(_panel, findsOneWidget);
      // routing order: plugins, files, sessions, whiteboards (skills absent)
      expect(src.requests.map((r) => r.category), [
        MentionCategory.plugins,
        MentionCategory.files,
        MentionCategory.sessions,
        MentionCategory.whiteboards,
      ]);
      // multi-group panel shows section headers; skills never fetched
      expect(find.byKey(const Key('suggestion-section-plugins')), findsOneWidget);
      expect(find.byKey(const Key('suggestion-section-files')), findsOneWidget);
      expect(find.byKey(const Key('suggestion-section-skills')), findsNothing);
      expect(find.text('clock'), findsOneWidget);
      expect(find.text('main.dart'), findsOneWidget);
      // files were searched host-side with the panel query
      expect(src.requests.any((r) =>
          r.category == MentionCategory.files &&
          r.trigger == '@' &&
          r.workspaceScope == SessionMentionWorkspaceScope.currentWorkspace), isTrue);
    });

    testWidgets('# opens sessions only, header shown, wide scope ($tag)',
        (t) async {
      _phone(t);
      final src = _fullSource();
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, '#');
      expect(_panel, findsOneWidget);
      // single group, but the session header still shows (original rule)
      expect(find.byKey(const Key('suggestion-section-sessions')), findsOneWidget);
      expect(find.byKey(const Key('suggestion-section-files')), findsNothing);
      expect(find.text('Login fix'), findsOneWidget);
      expect(
          src.requests.single.workspaceScope,
          SessionMentionWorkspaceScope.sameAuthorityWorkspaces);
      expect(src.requests.single.trigger, '#');
    });

    testWidgets('\$ and ¥ open skills only ($tag)', (t) async {
      _phone(t);
      final src = _fullSource();
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, r'$');
      // single group: no section header, just the rows (original rule)
      expect(find.byKey(const Key('suggestion-section-skills')), findsNothing);
      expect(find.text('code-review'), findsOneWidget);
      expect(find.text('clock'), findsNothing);
      await _type(t, '');
      await _type(t, '¥');
      expect(find.text('code-review'), findsOneWidget);
      expect(src.requests.last.trigger, r'$');
      expect(src.requests.map((r) => r.category).toSet(),
          {MentionCategory.skills});
    });

    testWidgets('picking a mention removes the token and adds a chip ($tag)',
        (t) async {
      _phone(t);
      final src = _fullSource();
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, 'look at @mai');
      await t.tap(find.text('main.dart'));
      await t.pump();
      expect(_panel, findsNothing);
      expect(find.byKey(const Key('chip-files:main.dart')), findsOneWidget);
      final field = t.widget<TextField>(_field);
      expect(field.controller!.text, 'look at ');
    });

    testWidgets('disabled mention rows are not selectable ($tag)', (t) async {
      _phone(t);
      final src = _MentionSrc({
        MentionCategory.plugins: [
          _mi('clock', MentionCategory.plugins, disabled: true),
        ],
      });
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, '@');
      expect(find.text('clock'), findsOneWidget);
      await t.tap(find.text('clock'), warnIfMissed: false);
      await t.pump();
      expect(_panel, findsOneWidget); // still open
      expect(find.byKey(const Key('chip-plugins:clock')), findsNothing);
    });

    testWidgets('whiteboard pick routes to the host callback ($tag)', (t) async {
      _phone(t);
      final boards = <String>[];
      await t.pumpWidget(_app(
          _composer(_Sent(),
              mention: _fullSource(), onWhiteboard: boards.add),
          rtl: rtl));
      await t.tap(_field);
      await _type(t, '@');
      await t.scrollUntilVisible(find.text('Sketch'), 60,
          scrollable:
              find.descendant(of: _panel, matching: find.byType(Scrollable)));
      await t.pump();
      await t.tap(find.text('Sketch'), warnIfMissed: false);
      await t.pump();
      expect(boards, ['board_1']);
      expect(find.byKey(const Key('chip-whiteboards:Sketch')), findsNothing);
    });

    testWidgets('slash picker: groups, pick command chip, app command runs ($tag)',
        (t) async {
      _phone(t);
      var ran = false;
      final slash = _SlashSrc([
        const SlashSuggestion(
            id: 'c1', label: 'compact', value: 'compact',
            group: SlashSuggestionGroup.commands, description: 'Compact history'),
        const SlashSuggestion(
            id: 's1', label: 'code-review', value: 'code-review',
            group: SlashSuggestionGroup.skills),
        SlashSuggestion(
            id: 'a1', label: 'clear', value: 'clear',
            group: SlashSuggestionGroup.commands, onRun: () => ran = true),
      ]);
      await t.pumpWidget(_app(_composer(_Sent(), slash: slash), rtl: rtl));
      await t.tap(_field);
      await _type(t, '/');
      expect(_panel, findsOneWidget);
      expect(find.byKey(const Key('suggestion-section-commands')), findsOneWidget);
      expect(find.byKey(const Key('suggestion-section-skills')), findsOneWidget);
      // commands come before skills
      final cmd = t.getTopLeft(find.text('compact'));
      final sk = t.getTopLeft(find.text('code-review'));
      expect(cmd.dy, lessThan(sk.dy));

      // pick the CLI command: chip added, token removed
      await t.tap(find.text('compact'));
      await t.pump();
      expect(find.byKey(const Key('chip-c1')), findsOneWidget);
      expect(t.widget<TextField>(_field).controller!.text, '');

      // app command: runs the callback, no chip
      await _type(t, '/cle');
      await t.tap(find.text('clear'));
      await t.pump();
      expect(ran, isTrue);
      expect(find.byKey(const Key('chip-a1')), findsNothing);
      expect(t.widget<TextField>(_field).controller!.text, '');
    });

    testWidgets('Esc dismisses; the same token stays closed, new query reopens ($tag)',
        (t) async {
      _phone(t);
      await t.pumpWidget(_app(_composer(_Sent(), mention: _fullSource()), rtl: rtl));
      await t.tap(_field);
      await _type(t, '@ma');
      expect(_panel, findsOneWidget);
      await t.sendKeyEvent(LogicalKeyboardKey.escape);
      await t.pump();
      expect(_panel, findsNothing);
      // unchanged token: still closed on the next updates
      await t.pump(const Duration(milliseconds: 50));
      expect(_panel, findsNothing);
      // a different query reopens
      await t.enterText(_field, '@mai');
      await t.pump();
      await t.pump(const Duration(milliseconds: 50));
      expect(_panel, findsOneWidget);
    });

    testWidgets('hardware arrows navigate with wrap; Enter selects ($tag)',
        (t) async {
      _phone(t);
      final src = _MentionSrc({
        MentionCategory.skills: [
          _mi('a-skill', MentionCategory.skills),
          _mi('b-skill', MentionCategory.skills),
        ],
      });
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, r'$');
      // up from the first row wraps to the last
      await t.sendKeyEvent(LogicalKeyboardKey.arrowUp);
      await t.pump();
      await t.sendKeyEvent(LogicalKeyboardKey.enter);
      await t.pump();
      expect(find.byKey(const Key('chip-skills:b-skill')), findsOneWidget);
    });

    testWidgets('files preview is capped at 10 with no query ($tag)', (t) async {
      _phone(t);
      final src = _MentionSrc({
        MentionCategory.files: [
          for (var i = 0; i < 25; i++) _mi('f$i.dart', MentionCategory.files),
        ],
      });
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, '@');
      final scrollable =
          find.descendant(of: _panel, matching: find.byType(Scrollable));
      await t.scrollUntilVisible(find.text('f9.dart'), 60,
          scrollable: scrollable);
      expect(find.text('f9.dart'), findsOneWidget);
      // the 11th file never enters the preview, even after scrolling down
      await t.drag(scrollable, const Offset(0, -400));
      await t.pump();
      expect(find.text('f10.dart'), findsNothing);
    });

    testWidgets('skills filter client-side with the fuzzy scorer ($tag)', (t) async {
      _phone(t);
      final src = _MentionSrc({
        MentionCategory.skills: [
          _mi('code-review', MentionCategory.skills),
          _mi('commit', MentionCategory.skills),
        ],
      });
      await t.pumpWidget(_app(_composer(_Sent(), mention: src), rtl: rtl));
      await t.tap(_field);
      await _type(t, r'$rev');
      expect(find.text('code-review'), findsOneWidget);
      expect(find.text('commit'), findsNothing);
    });
  }
}
