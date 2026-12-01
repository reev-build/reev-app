import 'package:flutter_test/flutter_test.dart';
import 'package:reev_diff_viewer/reev_diff_viewer.dart';

String j(List<String> l) => l.join('\n');

void main() {
  group('plainTextPatchFallbackLines (ported from patchDiffPreview.test.ts)', () {
    test('created unknown-suffix file', () {
      expect(
          plainTextPatchFallbackLines(
              j(['--- /dev/null', '+++ b/test.123', '@@ -0,0 +1,1 @@', '+123'])),
          ['+123']);
    });
    test('created structured file', () {
      expect(
          plainTextPatchFallbackLines(
              j(['--- /dev/null', '+++ b/demo.json', '@@ -0,0 +1,1 @@', '+{}'])),
          ['+{}']);
    });
    test('oversized patch truncates to 800 lines with marker 501', () {
      final changed = List.generate(1300, (i) => '+line-${i + 1}');
      final fb = plainTextPatchFallbackLines(
          j(['--- a/demo.json', '+++ b/demo.json', '@@ -0,0 +1,1300 @@', ...changed]))!;
      expect(fb.first, '+line-1');
      final marker =
          fb.firstWhere((l) => parseTruncatedMarkerOmittedLineCount(l) != null);
      expect(parseTruncatedMarkerOmittedLineCount(marker), 501);
      expect(fb.last, '+line-1300');
      expect(fb.length, 800);
    });
    test('deep hunk line numbers', () {
      expect(
          plainTextPatchFallbackLines(j([
            '--- a/demo.json', '+++ b/demo.json', '@@ -1499,3 +1499,3 @@',
            ' line-1499', '-old', '+new', ' line-1501'
          ])),
          [' line-1499', '-old', '+new', ' line-1501']);
    });
    test('multi-file with diff --git', () {
      final p = j([
        'diff --git a/one.ts b/one.ts', '--- a/one.ts', '+++ b/one.ts',
        '@@ -1 +1 @@', '-old', '+new', 'diff --git a/two.ts b/two.ts',
        '--- a/two.ts', '+++ b/two.ts', '@@ -1 +1 @@', '-before', '+after'
      ]);
      expect(countPatchFileDiffs(p), 2);
      expect(plainTextPatchFallbackLines(p), containsAll(['+new', '+after']));
    });
    test('hunk-only', () {
      final p = j(['@@ -1 +1 @@', '-old', '+new']);
      expect(countPatchFileDiffs(p), 0);
      expect(plainTextPatchFallbackLines(p), ['-old', '+new']);
    });
    test('apply_patch payload', () {
      final p = j(['*** Begin Patch', '*** Update File: demo.ts', '@@', '-old', '+new', '*** End Patch']);
      expect(countPatchFileDiffs(p), 0);
      expect(plainTextPatchFallbackLines(p), ['-old', '+new', '*** End Patch']);
    });
    test('hunk text starting with +--- is not a file header', () {
      final p = j([
        '--- a/readme.md', '+++ b/readme.md', '@@ -1,3 +1,3 @@', ' title',
        '-before', '+--- not a file header', ' context'
      ]);
      expect(countPatchFileDiffs(p), 1);
      expect(plainTextPatchFallbackLines(p), isNull);
    });
    test('deleted SQL comment falls back', () {
      final p = j([
        '--- a/schema.sql', '+++ b/schema.sql', '@@ -1,2 +1,2 @@',
        '--- old table comment', '+-- new table comment', ' SELECT 1;'
      ]);
      expect(countPatchFileDiffs(p), 1);
      expect(plainTextPatchFallbackLines(p),
          ['--- old table comment', '+-- new table comment', ' SELECT 1;']);
    });
    test('multi-file without diff --git, off-by-one hunk counts', () {
      final p = j([
        '--- a/A.java', '+++ b/A.java', '@@ -5,3 +5,3 @@', ' import x;',
        '-import old;', '+import new;', '--- a/B.java', '+++ b/B.java',
        '@@ -30,3 +30,3 @@', '     @Autowired', '-    private Old o;',
        '+    private New n;', '--- a/C.java', '+++ b/C.java', '@@ -95,2 +95,2 @@',
        '     @Override', '-    old()', '+    new()'
      ]);
      expect(countPatchFileDiffs(p), 3);
      expect(plainTextPatchFallbackLines(p), isNotNull);
    });
    test('lone --- line in body counts as one file', () {
      expect(
          countPatchFileDiffs(j([
            '--- a/doc.md', '+++ b/doc.md', '@@ -1,3 +1,3 @@', ' heading',
            '-old text', '+--- a dash-prefixed sentence, not a header', ' trailing'
          ])),
          1);
    });
    test('two files, exact counts, no diff --git', () {
      final p = j([
        '--- a/first.ts', '+++ b/first.ts', '@@ -1,2 +1,2 @@', ' keep', '-old',
        '+new', '--- a/second.ts', '+++ b/second.ts', '@@ -1,2 +1,2 @@', ' keep',
        '-before', '+after'
      ]);
      expect(countPatchFileDiffs(p), 2);
      expect(plainTextPatchFallbackLines(p), isNotNull);
    });
    test('preview lines always buildable', () {
      expect(
          plainTextPatchPreviewLines(j([
            '--- a/demo.json', '+++ b/demo.json', '@@ -2,3 +2,3 @@', ' line-2',
            '-old', '+new', ' line-4'
          ])),
          [' line-2', '-old', '+new', ' line-4']);
    });
    test('deleted plain file strips metadata', () {
      expect(
          plainTextPatchFallbackLines(
              j(['--- a/demo.txt', '+++ /dev/null', '@@ -1,1 +0,0 @@', '-hello', ''])),
          ['-hello']);
    });
    test('created file keeps +++ content lines', () {
      expect(
          plainTextPatchFallbackLines(j([
            '--- /dev/null', '+++ b/demo.txt', '@@ -0,0 +1,3 @@', '+++ keep me',
            '++++ keep me too', '+plain'
          ])),
          ['+++ keep me', '++++ keep me too', '+plain']);
    });
    test('deleted file keeps --- content lines', () {
      expect(
          plainTextPatchFallbackLines(j([
            '--- a/demo.txt', '+++ /dev/null', '@@ -1,3 +0,0 @@', '--- keep me',
            '---- keep me too', '-plain'
          ])),
          ['--- keep me', '---- keep me too', '-plain']);
    });
    test('rename-only', () {
      expect(
          plainTextPatchFallbackLines(j([
            'diff --git a/old.ts b/new.ts', 'similarity index 100%',
            'rename from old.ts', 'rename to new.ts', ''
          ])),
          ['similarity index 100%', 'rename from old.ts', 'rename to new.ts']);
    });
    test('mode-only', () {
      expect(
          plainTextPatchFallbackLines(j([
            'diff --git a/script.sh b/script.sh', 'old mode 100644',
            'new mode 100755', ''
          ])),
          ['old mode 100644', 'new mode 100755']);
    });
    for (final (name, file) in [
      ('lockfile', 'pnpm-lock.yaml'),
      ('shell script', 'scripts/publish-release.sh'),
      ('gradle', 'test.gradle'),
      ('gradle kts', 'build.gradle.kts'),
    ]) {
      test('forced plain: $name', () {
        final p = j([
          'diff --git a/$file b/$file', '--- a/$file', '+++ b/$file',
          '@@ -1,3 +1,3 @@', ' a', '-b', '+c'
        ]);
        expect(plainTextPatchFallbackLines(p), [' a', '-b', '+c']);
      });
    }
    test('gradle with timestamps', () {
      final p = j([
        'diff --git a/test.gradle b/test.gradle',
        '--- a/test.gradle\t2026-05-13 16:00:00',
        '+++ b/test.gradle\t2026-05-13 16:01:00',
        '@@ -1,3 +1,3 @@', ' plugins {', "-    id 'java'", "+    id 'application'", ' }'
      ]);
      expect(plainTextPatchFallbackLines(p),
          [' plugins {', "-    id 'java'", "+    id 'application'", ' }']);
    });
    test('safe single-file patch renders rich', () {
      final p = j(['--- a/x.dart', '+++ b/x.dart', '@@ -1,2 +1,2 @@', ' a', '-b', '+c']);
      expect(plannedRich(p), isTrue);
    });
  });

  group('parser / word diff / content diff', () {
    test('parses numbers and sections', () {
      final f = parseUnifiedPatch(j([
        '--- a/x.dart', '+++ b/x.dart', '@@ -10,3 +10,3 @@ class A {', ' a', '-b', '+c', ' d'
      ])).single;
      expect(f.path, 'x.dart');
      final h = f.hunks.single;
      expect(h.section, 'class A {');
      expect(h.lines.map((l) => l.displayNumber), [10, 11, 11, 12]);
    });
    test('rejects count mismatch', () {
      expect(() => parseUnifiedPatch(j(['--- a/x', '+++ b/x', '@@ -1,3 +1,3 @@', ' a'])),
          throwsFormatException);
    });
    test('word-alt merges whitespace-separated changes', () {
      final (o, n) = wordDiff('final int count = 1;', 'final int total = 2;');
      expect(o.where((s) => s.changed).length, 2);
      final (o2, _) = wordDiff('a b c', 'x y c');
      expect(o2.first.changed, isTrue);
      expect(o2.first.end, 3); // "a b" merged through the single space
      expect(n.last.changed, isFalse); // trailing ';'
    });
    test('content diff yields hunks with 3 lines context', () {
      final before = List.generate(30, (i) => 'l${i + 1}').join('\n');
      final after = before.replaceFirst('l15', 'L15');
      final cd = diffContents(before, after);
      final h = cd.file.hunks.single;
      expect(h.oldStart, 12);
      expect(h.lines.length, 8);
    });
  });
}

bool plannedRich(String p) => planDiffPreview(p) is RichDiffPlan;
