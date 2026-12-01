import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:reev_markdown/reev_markdown.dart';

import 'test_fonts.dart';

const _sample = r'''# عنوان الرد — Heading

مرحبا بالعالم، هذا **نص عريض** و *مائل* مع `npm run build` داخل الجملة، وملف [app.ts](./src/app.ts:12).

Plain English paragraph with **bold**, ~~strike~~, `inline code`, and a [link](https://example.com).

- بند أول
- بند ثان مع `code`
  - بند فرعي
1. one
2. two

> اقتباس عربي مع English words

| الاسم | Name | Value |
|:---|---:|---|
| أحمد | a | 1234567890123456789012345678901234567890 |
| ب | b | 2 |

```dart
void main() {
  print("hello"); // تعليق
}
```

Euler: $e^{i\pi}+1=0$ and cost $5 and $10.

$$\int_0^1 x^2\,dx = \frac13$$
''';

const _bidi = r"""## قائمة مرتبة

1. الخطوة الأولى
2. الخطوة الثانية مع `code`
3. الخطوة الثالثة

عربي مع رابط https://example.com/a/b?x=1 ومسار src/app/main.dart وهاش #تعليق ونسخة v1.2.3 هنا.

كلمة English وسط الجملة العربية، ثم كلمة عربية داخل English sentence.

جملة تنتهي بعلامات ترقيم (...) !؟

عربي مع إيموجي 😀 وبعدها 🚀 نهاية

AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA

| الاسم | العمر | المدينة |
|---|---:|---|
| أحمد | ٣٠ | القاهرة |
| Sara | 25 | Giza |
| --- | 12 | ... |

```dart
// تعليق عربي في الكود
void main() => print('مرحبا');
```

- [ ] مهمة غير منجزة
- [x] مهمة منجزة

> اقتباس خارجي
>> اقتباس متداخل بالعربية

שלום עולם, זה טקסט בעברית עם English.
""";

void _golden(
  String name,
  String text, {
  required bool dark,
  required bool rtl,
  required double scale,
}) {
  testWidgets(name, (t) async {
    t.view.physicalSize = const Size(420 * 2, 1500 * 2);
    t.view.devicePixelRatio = 2;
    addTearDown(t.view.reset);
    final theme = testTheme(dark: dark);
    await t.pumpWidget(
      MaterialApp(
        debugShowCheckedModeBanner: false,
        builder: (c, child) => MediaQuery(
          data: MediaQuery.of(c).copyWith(textScaler: TextScaler.linear(scale)),
          child: child!,
        ),
        home: Scaffold(
          backgroundColor: dark ? const Color(0xFF0D1117) : Colors.white,
          body: Directionality(
            textDirection: rtl ? TextDirection.rtl : TextDirection.ltr,
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(12),
              child: MarkdownView(
                text: text,
                theme: theme,
                context: const MdContext(workspacePath: '/ws'),
              ),
            ),
          ),
        ),
      ),
    );
    await t.pump();
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('goldens/$name.png'),
    );
  });
}

String _n(String k, bool dark, bool rtl, double s) =>
    'md_${k}_${dark ? 'dark' : 'light'}_${rtl ? 'rtl' : 'ltr'}_${s.toStringAsFixed(1)}';

void main() {
  for (final rtl in [false, true]) {
    for (final s in [1.0, 1.5, 2.0]) {
      _golden(
        _n('sample', false, rtl, s),
        _sample,
        dark: false,
        rtl: rtl,
        scale: s,
      );
    }
    _golden(
      _n('sample', true, rtl, 1.0),
      _sample,
      dark: true,
      rtl: rtl,
      scale: 1.0,
    );
    for (final s in [1.0, 2.0]) {
      _golden(
        _n('bidi', false, rtl, s),
        _bidi,
        dark: false,
        rtl: rtl,
        scale: s,
      );
    }
  }
}
