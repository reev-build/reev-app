# Arabic glossary (UI copy)

One word per concept, everywhere. A surface that uses a synonym is the defect,
not a matter of taste: mixed vocabulary is what makes a product read as
machine-translated.

Register: formal MSA. The owner writes to Instinct in Egyptian Arabic; that is
conversation, not product copy. Imperatives take the standard form (اختر، أدخل،
ألغِ), never the colloquial one.

Decisions here are recorded with their reason. A later change re-opens the
record rather than quietly swapping a word.

## Terms

| English | Arabic | Notes |
| --- | --- | --- |
| session | جلسة | shipped in the tool-card catalog; keep |
| workspace | مساحة العمل | |
| context | سياق | `سياق الجلسة` for session context |
| tool | أداة | plural أدوات |
| tool call | استدعاء أداة | |
| model | نموذج | |
| provider | مزوّد | plural المزوّدون |
| agent | وكيل | |
| subagent | وكيل فرعي | |
| permission | إذن | plural أذونات |
| mode | وضع | keep: it sits next to state labels in the composer, where نمط would read as a style setting. Rejected: نمط (more precise, less common) |
| plan | خطة | |
| memory | الذاكرة | |
| browser | المتصفح | |
| database | قاعدة البيانات | |
| sandbox | بيئة معزولة | rejected: ساندبوكس. The Arabic phrase is understood; the transliteration is jargon. If it does not fit a narrow button, that is a layout fix, not a shorter word |
| token | رمز | plural رموز. Rejected: توكن (transliteration). رمز also means symbol, so the context meter does not use the word at all: it says المستخدم من السياق with the number beside it, which is what the meter measures. Do not solve the ambiguity with a second word for token |
| turn | دورة | |
| input / output | مدخلات / مخرجات | |
| queued | في الانتظار | |
| running | قيد التشغيل | |
| failed | فشل | |
| stopped | متوقف | |

## Rules that go with the table

- **Latin stays Latin where it is an identifier**: file paths, code, model ids,
  tool names, URLs, sizes and limits. Wrapped, never translated, never
  hand-reordered. The bidi isolation is the widget's job, not the copy's.
- **Western digits** (0-9), not Arabic-Indic, for counts, times, versions and
  ids. `AR-FORMATTING.md` has the mechanism and the trap: passing the device
  locale (`ar_EG`) to NumberFormat/DateFormat silently flips to Eastern digits,
  which is how a mixed-direction line starts breaking.
- **No coinages.** Where a concept has no settled Arabic term, transliterate
  consistently and keep the English on the secondary line or in the tooltip.
- **Plurals are real ICU machinery**, all Arabic forms, never a singular
  approximation with a count glued on.
- **Where the reference has Arabic, port it exactly.** No re-translation and no
  improvement: a second translation of the same concept is the synonym problem
  one level down.

## Corrections to shipped strings

- **harness**: shipped as التهيئة, which means setup or initialization. A
  harness is the runner around the model, so التهيئة reads wrong to anyone who
  knows the domain. Proposed المشغّل, **not applied**: المشغّل is already the
  shipped Arabic for `settingsHooksType`, and reusing it would make two concepts
  share a word. Waiting on a decision between المشغّل with a qualifier and a
  third word; nothing has been changed in the catalog.
- **mode**: kept as وضع (see above) rather than corrected to نمط. Consistency
  with what ships beats precision here, and the composer context decides it.
