// Every settings section, rendered in Arabic, must draw Arabic.
//
// The settings tree is the largest surface in the app and the one most likely
// to grow a row with an English literal in it. This walks every section in
// SettingsSectionId.values with the fixture controller at phone width in Arabic
// and fails on any Latin word that is not on the allowlists below, so the next
// row that skips the catalog is caught here instead of by someone reading a
// screenshot. It walks the enum rather than a list of names so that a section
// added to the enum is covered without anyone remembering this file exists; the
// sentence here used to say "all twenty sections", which was true and still a
// second place to remember, since nothing fails when a number in a comment drifts.
//
// The allowlists are data, not prose. Keep them tight: a list wide enough to
// cover everything proves nothing.
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:reev_settings/reev_settings.dart';
import 'package:reev_test_support/testing.dart';

import 'harness.dart';

/// Names that are the same in every language: the tools are called this, the
/// protocols and formats are called this, and the paths and fonts are spelled
/// this way.
const _names = {
  // Tool names.
  'ApplyPatch', 'Edit', 'Find', 'Grep', 'Read', 'Write',
  // Protocol, format and unit names.
  'API', 'HTTP', 'HTTPS', 'MCP', 'PEM', 'SQL', 'TLS', 'URL', 'Markdown', 'px',
  // The parts of NODE_EXTRA_CA_CERTS and of a certificate path, as spelled.
  'CA', 'CERTS', 'EXTRA', 'NODE', 'ca', 'certs', 'pem',
  // Platform, product and font names.
  'Debian', 'Termux', 'Windows', 'Kubernetes', 'Chrome', 'Flutter',
  'MesloLGS', 'NF', 'monospace', 'GLM', 'OpenRouter', 'Reev', 'reev',
  'GitHub', 'Dark', 'Light',
  // Paths and hosts that the settings show as values.
  'com', 'corp', 'example', 'http', 'https', 'localhost', 'root', 'Users',
  'zcode', 'db',
};

/// The tokens each section's own fixture carries: example code, provider and
/// subagent names, command names, key names, and the user's archived session
/// titles. None of it is our prose, and none of it is shared, so it stays with
/// the section that shows it.
const _sectionData = <SettingsSectionId, Set<String>>{
  SettingsSectionId.general: {'name'},
  SettingsSectionId.migration: {'name'},
  SettingsSectionId.workspaceFileSearch: {'name'},
  SettingsSectionId.automations: {'name'},
  // The theme preview draws a small code sample.
  SettingsSectionId.appearance: {
    'Hello', 'function', 'greet', 'name', 'return', 'string',
  },
  // The official add-on's name.
  SettingsSectionId.browser: {'Browser', 'Use'},
  // Provider and model names, and the shape of a base URL.
  SettingsSectionId.modelProvider: {
    'Chat', 'Local', 'ai', 'api', 'chat', 'completions', 'mini',
  },
  // Archived session titles: the user's words, not ours.
  SettingsSectionId.archives: {
    'Fix', 'Migrate', 'login', 'redirect', 'settings', 'to',
  },
  // Subagent names and the words their own descriptions use.
  SettingsSectionId.subagents: {
    'Reviews', 'and', 'code', 'codebase', 'diffs', 'exploration',
    'explorer', 'flags', 'only', 'planner', 'reviewer', 'risks',
  },
  // A command name and the .md file it lives in.
  SettingsSectionId.commands: {'command', 'md', 'name'},
  // Key names and the action ids the shortcuts list pairs them with.
  SettingsSectionId.shortcuts: {
    'Ctrl', 'New', 'Open', 'Toggle', 'session', 'settings', 'sidebar',
  },
  // A project's name and its folder paths: the user's own words and their own
  // disk, spelled the way they are.
  SettingsSectionId.projects: {'home', 'u', 'reev'},
};

SettingsEnv _envFor(SettingsSectionId section) => section == SettingsSectionId.projects
    ? projectsFixtureEnv()
    : const SettingsEnv(isDesktop: true, isMac: true);

void main() {
  for (final section in SettingsSectionId.values) {
    testWidgets('${section.name}: the Arabic section draws no English prose',
        (t) async {
      await pumpAt(
          t,
          settingsApp(section: section, rtl: true, env: _envFor(section)),
          const Size(390, 844));
      expectNoLatinProse(
        t,
        subject: find.byType(MaterialApp),
        allow: {..._names, ...?_sectionData[section]},
        reason: 'settings/${section.name} in Arabic',
      );
    });
  }
}
