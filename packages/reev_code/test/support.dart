import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:reev_design/reev_design.dart';

Widget host(
  Widget child, {
  bool dark = false,
  bool rtl = false,
  double scale = 1,
}) => MaterialApp(
  debugShowCheckedModeBanner: false,
  theme: dark ? ReevTheme.zaiDark() : ReevTheme.zaiLight(),
  locale: Locale(rtl ? 'ar' : 'en'),
  supportedLocales: const [Locale('en'), Locale('ar')],
  localizationsDelegates: GlobalMaterialLocalizations.delegates,
  builder: (c, w) => MediaQuery(
    data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
    child: w!,
  ),
  home: Scaffold(body: child),
);

void useSize(WidgetTester t, [Size s = const Size(390, 844)]) {
  t.view.physicalSize = s;
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
}

String sampleCode({int lines = 40}) {
  final b = StringBuffer();
  b.writeln('// مرحبا بالعالم: تعليق عربي طويل يجب ألا يكسر المحاذاة');
  b.writeln('import "package:app/app.dart";');
  for (var i = 0; i < lines; i++) {
    b.writeln(
      i % 7 == 0
          ? '  final label$i = "نص $i"; // سطر $i'
          : '  var value$i = ${i * 3}; // line $i',
    );
  }
  b.write('void main() {}');
  return b.toString();
}

const hunkPatch = '''diff --git a/lib/a.dart b/lib/a.dart
--- a/lib/a.dart
+++ b/lib/a.dart
@@ -1,14 +1,14 @@
 l1
 l2
 l3
-old1
+new1
 l5
 l6
 l7
 l8
 l9
 l10
 l11
 l12
 l13
 l14
@@ -40,5 +40,6 @@
 m1
 m2
+added
 m3
 m4
 m5
''';
