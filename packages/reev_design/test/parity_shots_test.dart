import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

/// Parity diff renders: the kit equivalents of the three library shots in
/// reev/ref/shots (home-empty, mode-menu, add-context-menu), dark LTR
/// 390x844. Each golden sits next to a comment listing the visible deltas
/// against the original and their verdicts (see HANDOFF.md for the full
/// parity table).

Widget _host(Widget child) {
  return MediaQuery(
    data: const MediaQueryData(size: Size(390, 844), disableAnimations: true),
    child: MaterialApp(
      theme: ReevTheme.zaiDark(),
      debugShowCheckedModeBanner: false,
      home: Directionality(
        textDirection: TextDirection.ltr,
        child: Scaffold(body: SafeArea(child: child)),
      ),
    ),
  );
}

void _view(WidgetTester t) {
  t.view.physicalSize = const Size(390, 844);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

/// Header row shared by the home compositions: sidebar + new chat on the
/// left, terminal + split on the right (original home-empty shot).
Widget _homeHeader() {
  return Padding(
    padding: const EdgeInsetsDirectional.symmetric(
      horizontal: ReevSpacing.s2,
      vertical: ReevSpacing.s2,
    ),
    child: Row(
      children: [
        ReevGlassHeaderButton(
          icon: Icons.view_sidebar_outlined,
          tooltip: 'Sidebar',
          onPressed: () {},
        ),
        ReevGlassHeaderButton(
          icon: Icons.add_comment_outlined,
          tooltip: 'New chat',
          onPressed: () {},
        ),
        const Spacer(),
        ReevGlassHeaderButton(
          icon: Icons.terminal,
          tooltip: 'Terminal',
          onPressed: () {},
        ),
        ReevGlassHeaderButton(
          icon: Icons.vertical_split_outlined,
          tooltip: 'Split view',
          onPressed: () {},
        ),
      ],
    ),
  );
}

Widget _projectHeader() => Builder(
  builder: (ctx) => Padding(
    padding: const EdgeInsetsDirectional.only(bottom: ReevSpacing.s1),
    child: Row(
      children: [
        Icon(
          Icons.folder_outlined,
          size: 18,
          color: ctx.colors.foregroundSubtle,
        ),
        const SizedBox(width: ReevSpacing.s2),
        Text(
          'Select project',
          style: ctx.typography.base.copyWith(color: ctx.colors.foreground),
        ),
        const SizedBox(width: ReevSpacing.s1),
        Icon(Icons.expand_more, size: 18, color: ctx.colors.foregroundSubtle),
      ],
    ),
  ),
);

Widget _manageModels() => Builder(
  builder: (ctx) => Align(
    alignment: AlignmentDirectional.centerEnd,
    child: Text(
      'Manage models',
      style: ctx.typography.caption.copyWith(color: ctx.colors.foreground),
    ),
  ),
);

Widget _homeComposer(
  ReevComposerController c, {
  List<Widget> toolbar = const [],
  Widget? header,
  List<ReevSuggestion> Function(String trigger, String query)? suggestionsFor,
}) {
  return Padding(
    padding: const EdgeInsetsDirectional.all(ReevSpacing.s3),
    child: ReevComposer(
      controller: c,
      hint:
          'Ask Reev anything, @ to add context, / for commands or capabilities',
      sendLabel: 'Send',
      stopLabel: 'Stop',
      attachLabel: 'Add context',
      onSend: () {},
      onAttach: () {},
      toolbar: toolbar,
      header: header,
      footerHints: const [
        ReevSuggestionHint(trigger: '@', label: 'Add context'),
        ReevSuggestionHint(trigger: '/', label: 'Choose capabilities'),
        ReevSuggestionHint(trigger: r'$', label: 'Choose skills'),
      ],
      footerNote: 'Type to search plugins, files, and chats',
      suggestionsFor: suggestionsFor,
    ),
  );
}

/// Quick-action chip row (Weekly Summary, Error Fix, PPT Slides).
Widget _quickChips() {
  const chips = [
    (Icons.alarm, 'Weekly Summary'),
    (Icons.bug_report_outlined, 'Error Fix'),
    (Icons.monitor_outlined, 'PPT Slides'),
  ];
  return SingleChildScrollView(
    scrollDirection: Axis.horizontal,
    padding: const EdgeInsetsDirectional.symmetric(horizontal: ReevSpacing.s3),
    child: Row(
      children: [
        for (final (icon, label) in chips) ...[
          ReevButton(
            label: label,
            variant: ReevButtonVariant.ghost,
            size: ReevButtonSize.compact,
            shape: ReevButtonShape.rounded,
            icon: Icon(icon, size: 16),
            onPressed: () {},
          ),
          const SizedBox(width: ReevSpacing.s2),
        ],
      ],
    ),
  );
}

void main() {
  testWidgets('parity home empty', (t) async {
    _view(t);
    final c = ReevComposerController();
    await t.pumpWidget(
      _host(
        Column(
          children: [
            _homeHeader(),
            const SizedBox(height: 222),
            // Greeting (the gradient REEV wordmark above it in the original
            // is shell artwork, not a kit widget).
            Builder(
              builder: (ctx) => Padding(
                padding: const EdgeInsetsDirectional.symmetric(
                  horizontal: ReevSpacing.s5,
                ),
                child: Text(
                  'Good afternoon! Leave the rest to me.',
                  textAlign: TextAlign.center,
                  style: ctx.typography.xl.copyWith(
                    color: ctx.colors.foreground,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 72),
            Padding(
              padding: const EdgeInsetsDirectional.symmetric(
                horizontal: ReevSpacing.s3,
              ),
              child: Builder(
                builder: (ctx) => Container(
                  padding: const EdgeInsetsDirectional.symmetric(
                    horizontal: ReevSpacing.s2,
                    vertical: ReevSpacing.s1,
                  ),
                  decoration: BoxDecoration(
                    color: ctx.colors.card,
                    border: Border.all(color: ctx.colors.border),
                    borderRadius: ctx.shape.xlRadius,
                  ),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.end,
                    children: [
                      ReevButton(
                        label: 'Set',
                        variant: ReevButtonVariant.ghost,
                        size: ReevButtonSize.compact,
                        shape: ReevButtonShape.rounded,
                        icon: const Icon(Icons.settings_outlined, size: 16),
                        onPressed: () {},
                      ),
                      ReevGlassHeaderButton(
                        icon: Icons.close,
                        tooltip: 'Dismiss',
                        onPressed: () {},
                      ),
                    ],
                  ),
                ),
              ),
            ),
            const SizedBox(height: 22),
            _homeComposer(
              c,
              header: _projectHeader(),
              toolbar: [
                ReevGlassHeaderButton(
                  icon: Icons.back_hand_outlined,
                  tooltip: 'Mode',
                  onPressed: () {},
                ),
                _manageModels(),
              ],
            ),
            _quickChips(),
            const Spacer(),
          ],
        ),
      ),
    );
    await t.pump(const Duration(milliseconds: 400));
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/parity_home_empty_ltr.png'),
    );
  });

  testWidgets('parity mode menu', (t) async {
    _view(t);
    final c = ReevComposerController();
    String selected = 'ask';
    await t.pumpWidget(
      _host(
        Column(
          children: [
            _homeHeader(),
            const SizedBox(height: 222),
            const SizedBox(height: 150),
            _homeComposer(
              c,
              header: _projectHeader(),
              toolbar: [
                ReevSelectMenu<String>(
                  semanticLabel: 'Mode',
                  icon: Icons.back_hand_outlined,
                  selected: selected,
                  onSelected: (v) => selected = v,
                  options: const [
                    ReevOption(
                      value: 'plan',
                      label: 'Plan mode',
                      subtitle: 'Plan before editing.',
                      icon: Icons.lightbulb_outline,
                    ),
                    ReevOption(
                      value: 'ask',
                      dividerBefore: true,
                      label: 'Ask before changes',
                      subtitle: 'Ask before file changes.',
                      icon: Icons.back_hand_outlined,
                    ),
                    ReevOption(
                      value: 'auto',
                      label: 'Autonomous mode',
                      subtitle: "Ask when there's risk",
                      icon: Icons.verified_user_outlined,
                    ),
                    ReevOption(
                      value: 'full',
                      label: 'Full access',
                      subtitle: 'Run with fewer confirmations.',
                      icon: Icons.shield_outlined,
                    ),
                  ],
                ),
                _manageModels(),
              ],
            ),
            _quickChips(),
            const Spacer(),
          ],
        ),
      ),
    );
    await t.pumpAndSettle();
    await t.tap(find.byType(ReevSelectMenu<String>));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/parity_mode_menu_ltr.png'),
    );
  });

  testWidgets('parity add context', (t) async {
    _view(t);
    final c = ReevComposerController();
    ReevSuggestion s(
      ReevChipKind kind,
      String label, {
      String? subtitle,
      String? group,
      bool enabled = true,
      Color? tint,
    }) => ReevSuggestion(
      leading: tint == null
          ? null
          : DecoratedBox(
              decoration: BoxDecoration(
                color: tint,
                borderRadius: BorderRadius.circular(3),
              ),
            ),
      chip: ReevComposerChip(kind: kind, label: label),
      subtitle: subtitle,
      group: group,
      enabled: enabled,
    );
    final suggestions = [
      s(ReevChipKind.file, 'Attachments', group: 'ADD'),
      s(ReevChipKind.session, 'Goal'),
      s(ReevChipKind.plugin, 'Searching...', group: 'PLUGINS', enabled: false),
      s(
        ReevChipKind.file,
        'build-remote.ts',
        subtitle: 'server',
        group: 'FILES',
        tint: const Color(0xFF3178C6),
      ),
      s(
        ReevChipKind.file,
        'buildRemoteValidation.ts',
        subtitle: 'server',
        tint: const Color(0xFF3178C6),
      ),
      s(
        ReevChipKind.file,
        'broker-helper-health-B5LT3UBG.js',
        subtitle: 'dist/ · server',
        tint: const Color(0xFFF7DF1E),
      ),
      s(
        ReevChipKind.file,
        'chunk-4VNS5WPM.js',
        subtitle: 'dist/ · server',
        tint: const Color(0xFFF7DF1E),
      ),
    ];
    await t.pumpWidget(
      _host(
        Column(
          children: [
            _homeHeader(),
            const Spacer(),
            _homeComposer(
              c,
              header: _projectHeader(),
              toolbar: [
                ReevGlassHeaderButton(
                  icon: Icons.back_hand_outlined,
                  tooltip: 'Mode',
                  onPressed: () {},
                ),
                _manageModels(),
              ],
              suggestionsFor: (trigger, query) => suggestions,
            ),
            _quickChips(),
            const SizedBox(height: ReevSpacing.s3),
          ],
        ),
      ),
    );
    await t.pumpAndSettle();
    // Type the @ trigger to open the suggestion popup.
    await t.enterText(find.byType(TextField), '@');
    await t.pump();
    expect(t.takeException(), isNull);
    expect(find.text('Attachments'), findsOneWidget);
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/parity_add_context_ltr.png'),
    );
  });
}
