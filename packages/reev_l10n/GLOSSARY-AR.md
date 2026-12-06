# Arabic glossary (UI copy)

One word per concept, everywhere. A surface that uses a synonym is the defect,
not a matter of taste: mixed vocabulary is what makes a product read as
machine-translated.

The reference ships no Arabic: its locale directory holds en, ko and ru. Every
Arabic string in this product is ours, so this file is the source of truth for
them rather than a diff against someone else's translation.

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

- **harness** was التهيئة, which means setup or initialization. A harness is the
  runner around the model, so التهيئة read wrong to anyone who knows the
  domain. Now **المشغّل**.
- **settingsHooksType** was also المشغّل, for the English "Runner" (the hook
  type beside Process and Shell command). The reference has no Arabic for it -
  the reference ships ko, ru and en only - so both strings are ours, and the
  collision is ours to resolve. Resolved by the rule that the frequent,
  app-wide concept keeps the plain word: harness is المشغّل, and the one-off
  settings row is qualified as **مشغّل الخطاف**. Rejected: منفّذ, which is the
  more literal rendering of the Russian Исполнитель but would give the same
  concept a second word.
- **mode** kept as وضع rather than corrected to نمط. Consistency with what
  ships beats precision here, and the composer context decides it.

## Provenance

The reference ships no Arabic: its locale directory holds en, ko and ru. So
every Arabic string in this product is ours, and "port the reference" applies
to nothing today. Where a reference locale does exist, its wording is a source
for the English intent, never for the Arabic.
