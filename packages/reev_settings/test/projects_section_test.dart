// The Projects section: what it reads, what it asks before it removes, and what it sends back.
//
// The assertions are about outbound effects - the count in the dialog, the id the removal sends,
// the roots the restore sends - because those are the parts a person cannot check by looking at the
// screen afterwards. The section's own rules, and the failure each one exists for, are in
// projects_section.dart's header.
import 'package:flutter/widgets.dart' show Locale, Size, Widget;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show AlertDialog, TextButton, TextField;
import 'package:reev_l10n/reev_l10n.dart';
import 'package:reev_settings/reev_settings.dart';

import 'harness.dart';

final _en = lookupReevL10n(const Locale('en'));

ManagedProject _p(
  String id,
  String name,
  List<String> roots, {
  int sessions = 0,
  int? lastActive,
  bool deleted = false,
}) => ManagedProject(
  id: id,
  name: name,
  roots: roots,
  sessions: sessions,
  lastActiveAt: lastActive,
  createdAt: 0,
  pinned: false,
  deleted: deleted,
);

/// A wire whose answers are scripted per call, so a test can change what the tree says between the
/// render and the click - which is the whole reason the dialog re-reads.
class _ScriptedWire implements ProjectManagementWire {
  _ScriptedWire(this.snapshot);

  ProjectTreeSnapshot snapshot;

  /// Answers the next read. Null returns [snapshot].
  Future<ProjectTreeSnapshot> Function()? onRead;
  Object? readError;
  Object? removeError;
  Object? restoreError;

  int reads = 0;
  final List<String> removed = [];
  final List<ManagedProject> restored = [];

  @override
  Future<ProjectTreeSnapshot> read() async {
    reads++;
    final e = readError;
    if (e != null) throw e;
    final handler = onRead;
    return handler == null ? snapshot : handler();
  }

  @override
  Future<void> remove(String projectId) async {
    final e = removeError;
    if (e != null) throw e;
    removed.add(projectId);
  }

  @override
  Future<void> restore(ManagedProject project) async {
    final e = restoreError;
    if (e != null) throw e;
    restored.add(project);
  }
}

void main() {
  const phone = Size(390, 1800);

  Finder pill(String label) => find.byWidgetPredicate(
    (w) => w is SettingsPillButton && w.label == label,
  );

  Future<void> tap(WidgetTester t, Finder f) async {
    await t.ensureVisible(f);
    await t.pumpAndSettle();
    await t.tap(f);
    await t.pumpAndSettle();
  }

  Widget app(_ScriptedWire wire) => settingsApp(
    section: SettingsSectionId.projects,
    env: SettingsEnv(projectManagementWire: wire),
  );

  testWidgets('a failed read offers a retry and draws no list', (t) async {
    // An empty list after a failed read is a claim that there are no projects. The section draws the
    // failure instead, and the retry is the only control on it.
    final wire = _ScriptedWire(const ProjectTreeSnapshot(projects: [], removed: []))
      ..readError = const ProjectsUnavailable();
    await pumpAt(t, app(wire), phone);

    expect(find.text(_en.settingsProjectsLoadFailed), findsOneWidget);
    expect(find.text(_en.settingsProjectsEmpty), findsNothing);
    expect(pill(_en.commonRetry), findsOneWidget);

    wire.readError = null;
    wire.snapshot = ProjectTreeSnapshot(projects: [_p('p1', 'reev', ['/home/u/reev'])], removed: const []);
    await tap(t, pill(_en.commonRetry));

    expect(find.text('reev'), findsOneWidget);
    expect(find.text(_en.settingsProjectsLoadFailed), findsNothing);
  });

  testWidgets('the confirm dialog asks with the count read at the click', (t) async {
    // The row was rendered when the project had 2 sessions; by the click it has 3. The dialog must
    // name 3, because that is what the person is agreeing about.
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [_p('p1', 'reev', ['/home/u/reev'], sessions: 2)],
        removed: const [],
      ),
    );
    await pumpAt(t, app(wire), phone);
    expect(find.text(_en.settingsProjectsSessionsCount(2)), findsOneWidget);

    wire.snapshot = ProjectTreeSnapshot(
      projects: [_p('p1', 'reev', ['/home/u/reev'], sessions: 3)],
      removed: const [],
    );
    await tap(t, pill(_en.settingsProjectsRemove));

    expect(
      find.text(_en.settingsProjectsRemoveDescription('reev', _en.settingsProjectsSessionsCount(3))),
      findsOneWidget,
      reason: 'the dialog names the count at the moment of the click',
    );
    // The row behind the dialog still draws the count it was rendered with, and that is the point:
    // the dialog is the one that counts, and it names what the click found.
    expect(find.text(_en.settingsProjectsSessionsCount(2)), findsOneWidget);
    expect(wire.removed, isEmpty, reason: 'nothing is removed until the dialog is answered');
  });

  testWidgets('a failed click-time read says removal is unavailable and opens no dialog', (
    t,
  ) async {
    // This is the rule the dialog exists for: no number, no removal. A dialog with a stale count is
    // a sentence the person cannot check.
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [_p('p1', 'reev', ['/home/u/reev'], sessions: 2)],
        removed: const [],
      ),
    );
    await pumpAt(t, app(wire), phone);

    wire.readError = const ProjectsUnavailable();
    await tap(t, pill(_en.settingsProjectsRemove));

    expect(find.text(_en.settingsProjectsRemovalUnavailable), findsOneWidget);
    expect(find.byType(AlertDialog), findsNothing);
    expect(find.text(_en.settingsProjectsRemoveTitle), findsNothing);
    expect(wire.removed, isEmpty);
  });

  testWidgets('answering the dialog removes the project and offers its undo', (t) async {
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [_p('p1', 'reev', ['/home/u/reev'], sessions: 4)],
        removed: const [],
      ),
    );
    await pumpAt(t, app(wire), phone);

    await tap(t, pill(_en.settingsProjectsRemove));
    await tap(t, find.widgetWithText(TextButton, _en.settingsProjectsRemove).last);

    expect(wire.removed, ['p1']);
    expect(find.text(_en.settingsProjectsRemoved('reev')), findsOneWidget);
    expect(pill(_en.settingsProjectsUndo), findsOneWidget);
  });

  testWidgets('undo restores with the roots the project had', (t) async {
    // The repository refuses a restore whose roots do not match the ones the project had, so the
    // row's own root list is what travels back - not a path rebuilt from anywhere else.
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [
          _p('p1', 'reev', ['/home/u/reev', '/home/u/reev-plugins'], sessions: 1),
        ],
        removed: const [],
      ),
    );
    await pumpAt(t, app(wire), phone);

    await tap(t, pill(_en.settingsProjectsRemove));
    await tap(t, find.widgetWithText(TextButton, _en.settingsProjectsRemove).last);
    wire.snapshot = ProjectTreeSnapshot(projects: const [], removed: [
      _p('p1', 'reev', ['/home/u/reev', '/home/u/reev-plugins'], deleted: true),
    ]);
    await tap(t, pill(_en.settingsProjectsUndo));

    expect(wire.restored, hasLength(1));
    expect(wire.restored.single.id, 'p1');
    expect(wire.restored.single.roots, ['/home/u/reev', '/home/u/reev-plugins']);
    expect(find.text(_en.settingsProjectsRestored('reev')), findsOneWidget);
  });

  testWidgets('search narrows to a root path as well as a name', (t) async {
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [
          _p('p1', 'reev', ['/home/u/reev']),
          _p('p2', 'notes', ['/home/u/scratch/notes']),
        ],
        removed: const [],
      ),
    );
    await pumpAt(t, app(wire), phone);
    expect(find.text('reev'), findsOneWidget);
    expect(find.text('notes'), findsOneWidget);

    await t.enterText(find.byType(TextField).first, 'scratch');
    await t.pumpAndSettle();

    expect(find.text('notes'), findsOneWidget);
    expect(find.text('reev'), findsNothing);
  });

  testWidgets('a removed project restores from the removed list', (t) async {
    final wire = _ScriptedWire(
      ProjectTreeSnapshot(
        projects: [_p('p1', 'reev', ['/home/u/reev'])],
        removed: [_p('p0', 'old', ['/home/u/old'], deleted: true)],
      ),
    );
    await pumpAt(t, app(wire), phone);

    await tap(t, pill(_en.settingsProjectsRemovedSection(1)));
    await tap(t, pill(_en.settingsProjectsRestore));

    expect(wire.restored, hasLength(1));
    expect(wire.restored.single.id, 'p0');
    expect(wire.restored.single.roots, ['/home/u/old']);
  });

  test('a tree answer carries the session counts the tasks give it', () {
    final snap = parseProjectTree({
      'projects': [
        {
          'id': 'p1',
          'name': 'reev',
          'deleted': false,
          'createdAt': 10,
          'roots': [
            {'rootPath': '/home/u/reev', 'position': 0, 'isPrimary': true},
            {'rootPath': '/home/u/reev-plugins', 'position': 1, 'isPrimary': false},
          ],
        },
        {'id': 'p2', 'name': 'gone', 'deleted': true, 'createdAt': 20, 'roots': <Object>[]},
      ],
      'tasks': [
        {'projectId': 'p1', 'updatedAt': 100},
        {'projectId': 'p1', 'updatedAt': 300},
        {'projectId': 'p2', 'updatedAt': 50},
        {'projectId': '', 'updatedAt': 900},
      ],
    });

    expect(snap, isNotNull);
    final p1 = snap!.projects.single;
    expect(p1.sessions, 2);
    expect(p1.lastActiveAt, 300, reason: 'the newest task, not the last one listed');
    expect(p1.roots, ['/home/u/reev', '/home/u/reev-plugins']);
    expect(p1.primaryRoot, '/home/u/reev');
    expect(snap.removed.single.id, 'p2');
    expect(snap.removed.single.sessions, 1);
  });

  test('an answer that is not a tree is not an empty tree', () {
    expect(parseProjectTree(null), isNull);
    expect(parseProjectTree({'projects': <Object>[]}), isNull, reason: 'no task list, no counts');
    expect(parseProjectTree(const <Object>[]), isNull);
  });

  test('the three orders fall back to name, then id', () {
    final rows = [
      _p('b', 'same', ['/x'], sessions: 1, lastActive: 100),
      _p('a', 'same', ['/x'], sessions: 1, lastActive: 100),
      _p('c', 'busy', ['/x'], sessions: 9, lastActive: 50),
      _p('d', 'quiet', ['/x'], sessions: 0),
    ];
    expect(
      [for (final r in selectProjects(rows, sort: ProjectSort.sessions)) r.id],
      ['c', 'a', 'b', 'd'],
    );
    expect(
      [for (final r in selectProjects(rows, sort: ProjectSort.lastActive)) r.id],
      ['a', 'b', 'c', 'd'],
      reason: 'a project with no sessions sorts last, not at epoch zero',
    );
    expect(
      [for (final r in selectProjects(rows, sort: ProjectSort.name)) r.id],
      ['c', 'd', 'a', 'b'],
    );
    expect(
      [for (final r in selectProjects(rows, query: '/x', sort: ProjectSort.name)) r.id],
      hasLength(4),
      reason: 'the query matches root paths too',
    );
  });
}
