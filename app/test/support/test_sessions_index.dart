// One place for the sessions-index transport a widget test needs.
//
// `sessionsIndexTransportProvider` throws unless something overrides it, on
// purpose: a silent empty index would look like "this workspace has no
// sessions" instead of "nobody wired the index". Production overrides it in
// bootstrap.dart (hub-backed) and in demo mode (DemoSessionsIndex). A test that
// pumps the app with an active workspace reaches it through the launcher's
// recent-tasks provider, so it has to say which index it is pretending to have.
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:reev_app/shell/demo.dart';
import 'package:reev_state/reev_state.dart';

/// Override for a test that does not care what the index contains.
final Override demoSessionsIndexOverride = sessionsIndexTransportProvider
    .overrideWithValue(DemoSessionsIndex());
