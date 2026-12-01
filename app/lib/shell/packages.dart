// Compile-time check that every feature package resolves with the app.
// Track wiring happens through ReevSlots; this file anchors the deps.
export 'package:reev_composer/reev_composer.dart' show ReevComposerView, ComposerPort, ReevWsComposerPort;
export 'package:reev_file_explorer/reev_file_explorer.dart' show FileTree, FileManagerPane, SidePaneTab;
export 'package:reev_timeline_rows/reev_timeline_rows.dart' show ReevConversationRowView;
