import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

void main() {
  test(
    'token lint flags literals, honors token-ok and the allowlist',
    () async {
      final d = Directory.systemTemp.createTempSync('tl');
      addTearDown(() => d.deleteSync(recursive: true));
      File('${d.path}/a.dart').writeAsStringSync('''
Widget w() => Container(
  color: const Color(0xFF123456),
  padding: const EdgeInsets.symmetric(horizontal: 14),
  child: Text('x', style: TextStyle(fontSize: 13)),
);
final ok = EdgeInsets.all(5); // token-ok: demo
Widget bad() => Text(
  'x',
  style: t.copyWith(color: colors.destructive),
);
Widget fine() => Text('x', style: t.copyWith(color: context.legibleStatus(c.warning)));
Widget icon() => Icon(Icons.add, color: c.destructive);
''');
      Directory('${d.path}/tokens').createSync();
      File(
        '${d.path}/tokens/t.dart',
      ).writeAsStringSync('final c = Color(0xFF111111);');
      final allow = File('${d.path}/allow.txt')
        ..writeAsStringSync('/tokens/\n');
      final r = await Process.run('dart', [
        'run',
        'tool/check_tokens.dart',
        '--allow',
        allow.path,
        d.path,
      ]);
      final out = r.stdout as String;
      expect(r.exitCode, 1);
      expect(out, contains('a.dart:2: raw color'));
      expect(out, contains('a.dart:3: EdgeInsets literal 14'));
      expect(out, contains('context.typography.base'));
      expect(out, isNot(contains('a.dart:6')));
      expect(out, contains('a.dart:7: plain Text with a raw status color'));
      expect(out, isNot(contains('a.dart:11')));
      expect(out, isNot(contains('a.dart:12')));
      expect(out, isNot(contains('t.dart')));
      final clean = await Process.run('dart', [
        'run',
        'tool/check_tokens.dart',
        '--allow',
        allow.path,
        '${d.path}/tokens',
      ]);
      expect(clean.exitCode, 0);
    },
    timeout: const Timeout(Duration(seconds: 90)),
  );
}
