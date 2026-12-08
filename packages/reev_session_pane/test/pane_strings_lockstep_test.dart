// PaneStrings is the session pane's own catalog: 544 keys in each language, held
// as private const maps in lib/src/l10n/strings.dart and selected by
// PaneStrings.of(context). It is outside app_ar.arb, so check_i18n never sees it,
// and PaneStrings.t returns the key itself when a lookup misses - a missing
// translation therefore renders as a camelCase id in the UI. Dart has no
// reflection and the maps are library-private, so this test reads the source.
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

final _src = File('lib/src/l10n/strings.dart').readAsStringSync();

Map<String, String> _map(String name) {
  final start = _src.indexOf('static const $name = {');
  if (start < 0) throw StateError('map $name not found');
  final open = _src.indexOf('{', start);
  final close = _src.indexOf('\n  };', open);
  final body = _src.substring(open, close < 0 ? _src.length : close);
  return {
    for (final m in RegExp(r"'((?:[^'\\]|\\.)*)'\s*:\s*'((?:[^'\\]|\\.)*)'").allMatches(body))
      m.group(1)!: _unescape(m.group(2)!),
  };
}

bool _placeholderOnly(String v) =>
    !RegExp(r'[A-Za-z\u0600-\u06FF]')
        .hasMatch(v.replaceAll(RegExp(r'\{[^}]*\}'), ''));

/// Same in both languages on purpose: a keyboard shortcut, a product name, a
/// fixture example and a trace label. Anything else equal to its English string
/// is a fallback.
const _sameOnPurpose = {
  'newTaskShortcut', // Ctrl+N
  'reevAgent', // Reev Agent
  'chatToolCallWorkflowSaveRunNamePlaceholder', // pr-layered-review
  'errCopyTraceId', // TraceID: {traceId}
};

/// Arabic-only keys, reported to the Arabic sweep on 2026-12-06. Remove each
/// name here when the English key lands.
const _arabicOnly = {
  'chatToolCallWorkflowTimelineOpenScript',
  'errBiz1005',
};

/// Arabic still carrying the English sentence, reported to the sweep on
/// 2026-12-06 (needs a translation, which is the owner's call). Remove when it
/// is translated.
const _untranslated = {
  'wfSaveArgsShowAll', // "Show all {count} arguments"
};

void main() {
  final en = _map('_en');
  final ar = _map('_ar');

  test('the catalogs are non-trivial', () {
    expect(en.length, greaterThan(200), reason: 'english keys: ${en.length}');
    expect(ar.length, greaterThan(200), reason: 'arabic keys: ${ar.length}');
  });

  test('en and ar carry the same key set', () {
    final missingAr = en.keys.where((k) => !ar.containsKey(k)).toList()..sort();
    final missingEn = ar.keys
        .where((k) => !en.containsKey(k) && !_arabicOnly.contains(k))
        .toList()
      ..sort();
    expect(missingAr, isEmpty, reason: 'keys with no arabic (would render as the key): $missingAr');
    expect(missingEn, isEmpty, reason: 'keys with no english: $missingEn');
  });

  test('no value is empty in either language', () {
    final bad = <String>[];
    en.forEach((k, v) { if (v.trim().isEmpty) bad.add('en $k'); });
    ar.forEach((k, v) { if (v.trim().isEmpty) bad.add('ar $k'); });
    expect(bad, isEmpty, reason: 'empty values: $bad');
  });

  test('every english placeholder survives into arabic', () {
    final withPlaceholders =
        en.keys.where((k) => _placeholders(en[k]!).isNotEmpty).length;
    expect(withPlaceholders, greaterThan(5),
        reason: 'placeholder scan found only $withPlaceholders keys carrying '
            'placeholders - the check is not reading the catalog');
    final gaps = <String>[];
    en.forEach((k, v) {
      final a = ar[k];
      if (a == null || _placeholderGaps.contains(k)) return;
      final want = _placeholders(v);
      if (!_placeholders(a).containsAll(want)) {
        gaps.add('$k: english $want, arabic ${_placeholders(a)}');
      }
    });
    expect(gaps, isEmpty, reason: 'placeholders lost in arabic: $gaps');
  });

  // The plural tables say "verbatim from app_en.arb / app_ar.arb", so the arb
  // pair is the source of truth. A dropped CLDR category is not a wording
  // defect: the pane's CLDR picker then falls through to the wrong form.
  test('the plural tables match the arb categories and placeholders', () {
    final arbEn = jsonDecode(
        File('../reev_l10n/lib/l10n/app_en.arb').readAsStringSync())
        as Map<String, dynamic>;
    final arbAr = jsonDecode(
        File('../reev_l10n/lib/l10n/app_ar.arb').readAsStringSync())
        as Map<String, dynamic>;
    final pen = _pluralMap('_pluralsEn');
    final par = _pluralMap('_pluralsAr');
    expect(pen, isNotEmpty,
        reason: 'no plural tables parsed - the check is looking at nothing');
    expect(pen.length, greaterThan(10),
        reason: 'only ${pen.length} plural keys parsed - the tables are not '
            'being read');
    // Control: a form known to carry {count} must come back with it, otherwise
    // the parser is truncated and every category comparison below is worthless.
    expect(_placeholders(pen.values.first.values.join(' ')), contains('count'),
        reason: 'plural parser lost a known {count} - the tables are mis-parsed');
    final orphan = pen.keys.where((k) => !arbEn.containsKey(k)).toList();
    expect(orphan, isEmpty,
        reason: 'plural keys with no arb message to check them against: $orphan');
    final gaps = <String>[];
    var compared = 0;
    pen.forEach((k, forms) {
      final arForms = par[k];
      if (arForms == null) {
        gaps.add('$k: no arabic plural table at all');
        return;
      }
      // Without a message on the arabic side there is nothing to compare the
      // arabic table against, and the category checks below would skip the key
      // and report a pass. Removing a key from app_ar.arb alone used to leave
      // this test green; it is a gap now.
      if (!arbAr.containsKey(k)) {
        gaps.add('$k: no message in app_ar.arb, so the arabic table was never '
            'checked against anything');
        return;
      }
      final wantEn = _arbCategories(arbEn[k] as String? ?? '');
      final gotEn = forms.keys.toSet();
      if (wantEn.isNotEmpty && !_sameSet(wantEn, gotEn)) {
        gaps.add('$k (en): arb $wantEn, table $gotEn');
      }
      final wantAr = _arbCategories(arbAr[k] as String? ?? '');
      final gotAr = arForms.keys.toSet();
      if (wantAr.isNotEmpty && !_sameSet(wantAr, gotAr)) {
        gaps.add('$k (ar): arb $wantAr, table $gotAr');
      }
      if (wantEn.isNotEmpty && wantAr.isNotEmpty) compared++;
      // Across all forms: a placeholder that is nowhere in the arabic has
      // disappeared from the screen in every form.
      final allEn = _placeholders(forms.values.join(' '));
      final allAr = _placeholders(arForms.values.join(' '));
      if (!allAr.containsAll(allEn)) {
        gaps.add('$k: english $allEn, arabic $allAr');
      }
      // And per form, which the union above hides. Arabic drops {count} from the
      // zero/one/two forms on purpose ("لا ملاحظات", "ملاحظة واحدة", "ملاحظتان")
      // because there the count is the word. Outside those three, a form that
      // keeps the sentence and loses the number is the defect this test exists
      // for: deleting {count} from one arabic form used to leave it green.
      const mayDropCount = {'zero', 'one', 'two'};
      forms.forEach((cat, ev) {
        final av = arForms[cat];
        if (av == null) return;
        final want = _placeholders(ev);
        if (mayDropCount.contains(cat)) want.remove('count');
        final lost = want.difference(_placeholders(av));
        if (lost.isNotEmpty) gaps.add('$k ($cat): arabic lost $lost');
      });
      // The arabic-only categories have no english form to compare against: the
      // english tables declare one and other, while arabic must declare zero,
      // one, two, few, many and other. They get their own rule instead - the
      // counted forms carry the number, the word forms (zero, one, two) do not.
      // Without it, deleting {count} from the few form left this test green,
      // which is the exact defect it claims to catch.
      for (final cat in const ['few', 'many', 'other']) {
        final av = arForms[cat];
        if (av != null && !_placeholders(av).contains('count')) {
          gaps.add('$k ($cat): arabic form lost {count}: "$av"');
        }
      }
    });
    // Both sides have to have been read for the comparison to mean anything: if
    // every arb lookup missed, the loop would report a gap per key today, but a
    // future reshuffle of the arb files could empty it silently.
    expect(compared, greaterThan(10),
        reason: 'only $compared plural keys had a plural message on both '
            'sides - the category comparison ran on almost nothing');
    expect(gaps, isEmpty, reason: 'plural tables drifted from the arb: $gaps');
  });

  // A plain key duplicated between this table and the app catalog drifts in
  // silence. check_i18n only reads the arbs, the plural test above only compares
  // the plural tables, and the key-set tests never look at a value. So a key
  // that says one thing here and another in the shipped catalog renders
  // differently depending on which catalog the screen happens to ask, and
  // nothing notices. modelTrajectorySummaryTokens did exactly that: "إجمالي
  // استخدام الرموز" in app_ar.arb, "إجمالي استهلاك الرموز" here.
  test('every key shared with the app catalog says the same thing in both languages',
      () {
    final arbEn = jsonDecode(
        File('../reev_l10n/lib/l10n/app_en.arb').readAsStringSync())
        as Map<String, dynamic>;
    final arbAr = jsonDecode(
        File('../reev_l10n/lib/l10n/app_ar.arb').readAsStringSync())
        as Map<String, dynamic>;
    final drift = <String>[];
    final heal = <String>[];
    var compared = 0;
    en.forEach((k, v) {
      final wantEn = arbEn[k];
      if (wantEn is! String) return; // pane-only key: no catalog copy to agree with
      compared++;
      if (v != wantEn) drift.add('en $k: table "$v", catalog "$wantEn"');
      final wantAr = arbAr[k];
      final gotAr = ar[k];
      if (gotAr != wantAr) {
        drift.add('ar $k: table "$gotAr", catalog "$wantAr"');
      }
      if (v == wantEn && gotAr == wantAr && _knownDrift.contains(k)) {
        heal.add(k);
      }
    });
    expect(compared, greaterThan(150),
        reason: 'only $compared keys are shared with the app catalog - the '
            'comparison is not reading both catalogs');
    final unexpected = drift.where((d) {
      final name = d.split(':').first.split(' ').last;
      return !_knownDrift.contains(name) &&
          !_structurallyDifferent.contains(name);
    }).toList();
    expect(unexpected, isEmpty,
        reason: 'the pane and the shipped catalog disagree on these keys. '
            'Either copy the catalog value here, or add the key to _knownDrift '
            'with the reason it differs: $unexpected');
    // The list may only shrink: a key that agrees again must come off it, so the
    // exceptions cannot quietly become the permanent wording.
    expect(heal, isEmpty,
        reason: 'these keys now agree with the app catalog; remove them from '
            '_knownDrift: $heal');
  });

  test('no arabic value is still the english string', () {
    final same = <String>[];
    en.forEach((k, v) {
      final a = ar[k];
      if (a != null &&
          a == v &&
          !_placeholderOnly(v) &&
          !_sameOnPurpose.contains(k) &&
          !_untranslated.contains(k)) {
        same.add('$k = "$v"');
      }
    });
    expect(same, isEmpty, reason: 'arabic is the english fallback: $same');
  });
}

// ---- placeholder and plural parity -------------------------------------------
// A placeholder that survives in English and vanishes in Arabic is not a wording
// defect: it is a value that disappears from the screen, or a format call that
// throws. The pane's flat maps use brace placeholders; its counts live in the
// nested _pluralMap('_pluralsEn')/_pluralMap('_pluralsAr') tables, where the CLDR category is the inner key.
/// Source text as the UI sees it: the maps are Dart source, so an ellipsis can be
/// written `\u2026` here and as a literal character in the arb, and two equal
/// strings would compare unequal.
String _unescape(String v) => v
    .replaceAllMapped(RegExp(r'\\u([0-9a-fA-F]{4})'),
        (m) => String.fromCharCode(int.parse(m.group(1)!, radix: 16)))
    .replaceAll(r"\'", "'")
    .replaceAll(r'\"', '"');

/// Keys whose pane copy and catalog copy are known to disagree, grouped by why.
/// Remove a name when the two copies are made to match: the test above fails
/// when a listed key starts agreeing, so this list is a ratchet, not a licence.
const _knownDrift = <String>{
  // The genUi* family was renamed in the catalog ("Generated UI" -> "Interactive
  // view"); the pane still carries the older wording, in both languages.
  'genUiTitle',
  'genUiLoading',
  'genUiFailed',
  'genUiOffline',
  'genUiConfirm',
  'genUiWaiting',
  'genUiIncomplete',
  'genUiInvalidDetail',
  // Arabic only: the catalog's wording was revised (thought level "استدلال",
  // "متوقف"/"مفعّل" for the on/off values, and the workflow run/settings lines)
  // and the pane's Arabic predates the revision.
  'genUiCollapse',
  'chatToolbarThoughtLevelPlaceholder',
  'chatToolbarThoughtLevelValueOff',
  'chatToolbarThoughtLevelValueOn',
  'chatToolbarThoughtLevelValueHigh',
  'chatToolbarThoughtLevelValueXhigh',
  'chatToolbarThoughtLevelValueMax',
  'chatToolCallWorkflowRunArtifactsKindChart',
  'chatToolCallWorkflowRunArtifactsVersion',
  'chatToolCallWorkflowRunArtifactsVersionTail',
  'chatToolCallWorkflowRunSettingsTitle',
  'chatToolCallWorkflowRunStopHint',
  'chatToolCallWorkflowSettingsChangeKind',
  'chatToolCallWorkflowSettingsChangeLimit',
  'chatToolCallWorkflowSettingsChangeModel',
  'chatWorkflowLaunchSettingsDefaultLimit',
  'chatWorkflowLaunchSettingsDefaultLimitValue',
};

/// Not comparable value-for-value: the catalog stores this one as an ICU plural
/// and the pane's flat map cannot hold one, so it carries the `other` form
/// flattened. Its forms live in _pluralsEn/_pluralsAr if it ever needs them.
const _structurallyDifferent = <String>{
  'chatToolCallWorkflowRunTruncated',
};

/// Dart sets compare by identity, so two equal sets are `!=`. Compare contents.
bool _sameSet(Set<String> a, Set<String> b) =>
    a.difference(b).isEmpty && b.difference(a).isEmpty;

/// CLDR categories an arb message declares, in the order they appear.
Set<String> _arbCategories(String v) => {
      for (final m in RegExp(r'\b(zero|one|two|few|many|other)\s*\{').allMatches(v))
        m.group(1)!,
    };

Set<String> _placeholders(String v) {
  final s = v.replaceAll("''", '').replaceAll(RegExp(r"'[^']*'"), '');
  final out = <String>{};
  for (final m in RegExp(r'\{(\w+)\}').allMatches(s)) {
    out.add(m.group(1)!);
  }
  for (final m in RegExp(r'\{(\w+),\s*plural').allMatches(s)) {
    out.add(m.group(1)!);
  }
  out.removeAll({'zero', 'one', 'two', 'few', 'many', 'other'});
  return out;
}

/// The nested CLDR plural tables, parsed from source: they are private to the
/// library, so the test cannot import them. Brace-depth scan, not a regex: the
/// inner values contain {count}, and a non-greedy pattern stops at that brace.
Map<String, Map<String, String>> _pluralMap(String name) {
  final start = _src.indexOf('$name = {');
  if (start < 0) return {};
  // Bound the scan to this map's own closing brace: without it the walk runs on
  // into the next table and silently overwrites the entries with the other
  // language's categories.
  final openIdx = _src.indexOf('{', start);
  var mapDepth = 0;
  var mapEnd = openIdx;
  for (var c = openIdx; c < _src.length; c++) {
    if (_src[c] == '{') mapDepth++;
    if (_src[c] == '}') mapDepth--;
    if (mapDepth == 0) {
      mapEnd = c;
      break;
    }
  }
  final body = _src.substring(openIdx + 1, mapEnd);
  final out = <String, Map<String, String>>{};
  final keyRe = RegExp(r"'([\w.]+)':\s*\{");
  final pair =
      RegExp(r"""'(\w+)':\s*(?:'((?:[^'\\]|\\.)*)'|"((?:[^"\\]|\\.)*)")""");
  var i = 0;
  while (true) {
    final m = keyRe.firstMatch(body.substring(i));
    if (m == null) break;
    final subOpen = i + m.end;
    var depth = 1;
    var j = subOpen;
    while (j < body.length && depth > 0) {
      if (body[j] == '{') depth++;
      if (body[j] == '}') depth--;
      j++;
    }
    final sub = body.substring(subOpen, j - 1);
    out[m.group(1)!] = {
      for (final p in pair.allMatches(sub))
        p.group(1)!: (p.group(2) ?? p.group(3) ?? ''),
    };
    i = j;
  }
  return out;
}

/// Arabic that has lost an English placeholder. Reported to the Arabic sweep on
/// 2026-12-06; remove a name when its Arabic is corrected.
const _placeholderGaps = <String>{
  // csFilesOne: english is '{count} file changed', arabic is 'ملف واحد تغيّر',
  // where the count is the word واحد - the same way the arb's arabic one/two
  // forms drop {count}. Not a defect; listed so the exception is visible.
  'csFilesOne',
};
