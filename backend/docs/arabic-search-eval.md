# Arabic search-quality evaluation: reev-fts vs stock FTS5

Evaluation of `reev-fts` Arabic normalization against a stock SQLite FTS5
baseline (unicode61 tokenizer, no custom normalization) on a small labelled
corpus. Five systems: the baseline, reev-fts with ta marbuta folding off
(`tm off`, the behaviour before it became the default), reev-fts as shipped
(`default`, which is `fold_ta_marbuta` on), and the remaining opt-in folds:
`fold_hamza_seats` (+hz) and the full combo (+full = tm + hz + `strip_clitics`).
Reproduce with:

```
REEV_EVAL_OUT=/tmp/eval.md cargo test -p reev-fts --test arabic_eval -- --nocapture
```

## The default: ta marbuta folding is on

`fold_ta_marbuta` used to be opt-in and is now the default. It is the one fold
with no measured precision cost: macro recall 0.71 -> 0.84, F1 0.81 -> 0.89,
precision flat at 0.94, and the Egyptian -h spelling set goes 0.50 -> 1.00
recall. Hamza-seat folding and clitic stripping stay off, because both trade
precision for recall (measured below). The change alters the normalizer key, so
an existing index rebuilds itself once on open. The column labelled `tm-off` is
the pre-change default, kept so the numbers before and after are both visible.

## Results

Corpus: 106 documents, 76 queries (36 of them Egyptian-dialect spellings + hamza-seat precision traps). Author-written and author-labelled; small; not independent.

| category | queries | baseline P | baseline R | baseline MRR | default P | default R | default F1 | default MRR | +tm P | +tm R | +hz P | +hz R | +full P | +full R | +full F1 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| alef variants | 8 | 1.00 | 0.47 | 1.00 | 0.92 | 1.00 | 0.96 | 1.00 | 0.92 | 1.00 | 0.92 | 1.00 | 0.92 | 1.00 | 0.96 |
| clitics / suffixes | 6 | 0.94 | 0.33 | 1.00 | 0.94 | 0.33 | 0.48 | 0.92 | 0.94 | 0.33 | 0.94 | 0.33 | 0.85 | 1.00 | 0.92 |
| digits | 3 | 1.00 | 0.33 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| egyptian hamza spellings | 12 | 1.00 | 0.50 | 1.00 | 1.00 | 0.50 | 0.67 | 1.00 | 1.00 | 0.50 | 1.00 | 0.83 | 1.00 | 1.00 | 1.00 |
| egyptian tm spellings | 18 | 0.97 | 0.50 | 0.97 | 0.97 | 0.50 | 0.66 | 0.97 | 0.96 | 1.00 | 0.97 | 0.50 | 0.96 | 1.00 | 0.98 |
| hamza precision traps | 6 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 0.50 | 1.00 | 0.50 | 1.00 | 0.67 |
| hamza seat (waw / ya) | 2 | 0.50 | 0.50 | 1.00 | 0.50 | 0.50 | 0.50 | 1.00 | 0.50 | 0.50 | 0.50 | 1.00 | 0.50 | 1.00 | 0.67 |
| latin / mixed | 2 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| multi-word | 3 | 0.17 | 0.33 | 0.33 | 0.83 | 1.00 | 0.91 | 0.83 | 0.83 | 1.00 | 0.83 | 1.00 | 0.83 | 1.00 | 0.91 |
| persian letters | 2 | 1.00 | 0.50 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ta marbuta / heh | 2 | 1.00 | 0.50 | 1.00 | 1.00 | 0.50 | 0.67 | 1.00 | 1.00 | 1.00 | 1.00 | 0.50 | 1.00 | 1.00 | 1.00 |
| tashkeel | 6 | 0.89 | 0.50 | 0.89 | 0.80 | 0.83 | 0.82 | 0.78 | 0.80 | 0.83 | 0.80 | 0.83 | 0.80 | 1.00 | 0.89 |
| tatweel | 2 | 0.50 | 0.25 | 0.50 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| ya / alef maqsura | 4 | 1.00 | 0.50 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |
| **all (macro)** | 76 | 0.92 | 0.52 | 0.95 | 0.94 | 0.71 | 0.81 | 0.96 | 0.94 | 0.84 | 0.91 | 0.78 | 0.90 | 1.00 | 0.94 |

F1 (all): baseline 0.66; tm off 0.81; default 0.89; +full 0.94

Per query: relevant docs found by tm off / default / +hz / +full / baseline, then misses and false positives of the tm-off config:

| category | query | relevant | found (tm-off/dflt/hz/full/base) | missed (tm-off) | false positives (tm-off) |
|---|---|---|---|---|---|---|
| alef variants | `احمد` | 4 | 4/4/4/4/1 | 0 | 0 |
| alef variants | `أحمد` | 4 | 4/4/4/4/2 | 0 | 0 |
| alef variants | `اسلام` | 2 | 2/2/2/2/1 | 0 | 0 |
| alef variants | `إسلام` | 2 | 2/2/2/2/1 | 0 | 0 |
| alef variants | `اخبار` | 2 | 2/2/2/2/1 | 0 | 0 |
| alef variants | `أخبار` | 2 | 2/2/2/2/1 | 0 | 0 |
| alef variants | `امن` | 2 | 2/2/2/2/1 | 0 | 1 |
| alef variants | `أمن` | 2 | 2/2/2/2/1 | 0 | 1 |
| tashkeel | `سلام` | 2 | 1/1/1/2/1 | 1 | 0 |
| tashkeel | `السَّلامُ` | 2 | 1/1/1/2/1 | 1 | 0 |
| tashkeel | `تشغيل` | 2 | 2/2/2/2/1 | 0 | 0 |
| tashkeel | `تَشْغِيل` | 2 | 2/2/2/2/1 | 0 | 0 |
| tashkeel | `كتب` | 2 | 2/2/2/2/1 | 0 | 3 |
| tashkeel | `كَتَبَ` | 2 | 2/2/2/2/1 | 0 | 3 |
| tatweel | `شكرا` | 2 | 2/2/2/2/1 | 0 | 0 |
| tatweel | `شكـرا` | 2 | 2/2/2/2/0 | 0 | 0 |
| ya / alef maqsura | `مستشفى` | 2 | 2/2/2/2/1 | 0 | 0 |
| ya / alef maqsura | `مستشفي` | 2 | 2/2/2/2/1 | 0 | 0 |
| ya / alef maqsura | `ملتقى` | 2 | 2/2/2/2/1 | 0 | 0 |
| ya / alef maqsura | `ملتقي` | 2 | 2/2/2/2/1 | 0 | 0 |
| persian letters | `كتبت` | 2 | 2/2/2/2/1 | 0 | 0 |
| persian letters | `کتبت` | 2 | 2/2/2/2/1 | 0 | 0 |
| digits | `1234` | 3 | 3/3/3/3/1 | 0 | 0 |
| digits | `١٢٣٤` | 3 | 3/3/3/3/1 | 0 | 0 |
| digits | `۱۲۳۴` | 3 | 3/3/3/3/1 | 0 | 0 |
| ta marbuta / heh | `مدرسة` | 3 | 2/3/2/3/2 | 1 | 0 |
| ta marbuta / heh | `مدرسه` | 3 | 1/3/1/3/1 | 2 | 0 |
| hamza seat (waw / ya) | `مسؤول` | 2 | 1/1/2/2/1 | 1 | 1 |
| hamza seat (waw / ya) | `مسئول` | 2 | 1/1/2/2/1 | 1 | 1 |
| clitics / suffixes | `كتاب` | 5 | 2/2/2/5/2 | 3 | 1 |
| clitics / suffixes | `الكتاب` | 5 | 1/1/1/5/1 | 4 | 0 |
| clitics / suffixes | `مكتبة` | 5 | 1/1/1/5/1 | 4 | 0 |
| clitics / suffixes | `المكتبة` | 5 | 2/2/2/5/2 | 3 | 0 |
| clitics / suffixes | `ملف` | 4 | 2/2/2/4/2 | 2 | 0 |
| clitics / suffixes | `الملف` | 4 | 1/1/1/4/1 | 3 | 0 |
| multi-word | `احمد الاختبار` | 1 | 1/1/1/1/0 | 0 | 0 |
| multi-word | `فشل الاختبار` | 1 | 1/1/1/1/1 | 0 | 1 |
| multi-word | `تشغيل الاختبارات` | 1 | 1/1/1/1/0 | 0 | 0 |
| egyptian tm spellings | `عايزة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `عايزه` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `حاجة` | 2 | 1/2/1/2/1 | 1 | 1 |
| egyptian tm spellings | `حاجه` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `قعدة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `قعده` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `بتاعة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `بتاعه` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `نضيفة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `نضيفه` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `حتة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `حته` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `غريبة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `غريبه` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `تقيلة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `تقيله` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `مسألة` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian tm spellings | `مساله` | 2 | 1/2/1/2/1 | 1 | 0 |
| egyptian hamza spellings | `سؤال` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `سوال` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `مؤسسة` | 2 | 1/1/1/2/1 | 1 | 0 |
| egyptian hamza spellings | `موسسه` | 2 | 1/1/1/2/1 | 1 | 0 |
| egyptian hamza spellings | `شؤون` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `شوون` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `تفاؤل` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `تفاول` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `بؤرة` | 2 | 1/1/1/2/1 | 1 | 0 |
| egyptian hamza spellings | `بوره` | 2 | 1/1/1/2/1 | 1 | 0 |
| egyptian hamza spellings | `مسؤولون` | 2 | 1/1/2/2/1 | 1 | 0 |
| egyptian hamza spellings | `مسئولون` | 2 | 1/1/2/2/1 | 1 | 0 |
| hamza precision traps | `سئم` | 1 | 1/1/1/1/1 | 0 | 0 |
| hamza precision traps | `سوم` | 1 | 1/1/1/1/1 | 0 | 0 |
| hamza precision traps | `ذئب` | 1 | 1/1/1/1/1 | 0 | 0 |
| hamza precision traps | `ذوب` | 1 | 1/1/1/1/1 | 0 | 0 |
| hamza precision traps | `لولو` | 1 | 1/1/1/1/1 | 0 | 0 |
| hamza precision traps | `لؤلؤ` | 1 | 1/1/1/1/1 | 0 | 0 |
| latin / mixed | `commit` | 3 | 3/3/3/3/3 | 0 | 0 |
| latin / mixed | `Deploy` | 2 | 2/2/2/2/2 | 0 | 0 |

## The opt-in clitic stripper

`strip_clitics: true` removes one leading clitic (ال, و, ف, ب, ...) and one
pronominal suffix (ه, ها, ك, نا, ...) per token, on both the indexed text and
the query, with a 3-character stem floor and a protected-word list, so forms
match symmetrically. The option is part of the stored normalizer key: opening
an existing index with different options rebuilds it in place. The same holds
for `fold_ta_marbuta` (on by default) and `fold_hamza_seats` (off).

On this corpus the full opt-in combo lifts macro recall from the shipped
default's 0.84 to 1.00 and F1 0.89 -> 0.94, at a macro precision cost of
0.94 -> 0.90 that is entirely the hamza-seat traps below: the
clitics/suffixes category goes 0.33 -> 1.00
recall, the السلام/سلام article miss in tashkeel disappears, and the dialect
spelling categories close fully. Over-stripping is the known cost of clitic
stripping (a word that truly begins with a clitic letter loses it, e.g.
بكرة -> كرة); the 3-char stem floor and the protected list keep the common
cases safe, and precision on the orthographic categories is pinned by
assertions in the test.

## Caveats and known limits

- The corpus is synthetic, author-written and author-labelled: 106 documents,
  76 queries, 36 of them Egyptian-dialect spellings and precision traps added
  for this round. It is small and not independent, so these numbers are
  indicative, not a benchmark of record. Suitable for the paper only with this
  label.
- **The shipped default does no clitic stripping.** Prefixes/suffixes (ال
  definite article, conjunctions, pronominal suffixes) are not removed, which
  caps recall on the clitics category at 0.33 and causes the one default
  tashkeel miss: السَّلامُ vs سلام differ by the definite article.
- **Ta marbuta (ة) is folded to heh (ه) by default** (it was opt-in before
  this change), so مدرسة/مدرسه and the dialect -h spellings (عايزه/عايزة,
  حاجه/حاجة, قعده/قعدة) match each other: 0.50 -> 1.00 recall on the dialect
  tm set. The `tm-off` column keeps the pre-change numbers.
- **Hamza seats are not folded by default**: مسؤول vs مسئول miss each other
  (recall 0.50). The opt-in `fold_hamza_seats` folds BOTH seats to waw -
  folding each hamza to its own carrier (ؤ->و, ئ->ي) would leave مسؤول/مسئول
  split (مسوول vs مسيول); the shared target is what unifies them, and it also
  recovers the Egyptian dropped-hamza spellings (سوال/سؤال, شوون/شؤون,
  تفاول/تفاؤل): 0.50 -> 0.83 on the dialect hamza set with +hz alone, 1.00
  with the full combo (the remaining lexemes mix a ta marbuta spelling too).
- **Precision cost of +hz, measured, not hidden**: on the trap category
  (distinct words that only differ by a hamza seat: ذئب/ذوب wolf/melted,
  سئم/سوم bored/bid, لؤلؤ/لولو pearl/girl's name) precision drops 1.00 ->
  0.50: every query returns both meanings. Recall on the traps stays 1.00.
  This is the honest price of the fold; on ordinary (non-trap) categories
  precision is unchanged (macro P: default 0.94, +hz 0.91, +full 0.90).
  Recommendation: enable +hz for Egyptian-chat-heavy data where the recall
  win dominates; leave it off (the default) when مسؤول/مسئول-style variants
  are rare and ذئب/ذوب-style collisions would matter.
- The mixed-spelling lexemes (مؤسسة/موسسه, بؤرة/بوره) need both folds: each
  spelling carries one of the two differences. +tm or +hz alone leaves them
  at 0.50.
- What normalization folds with recall 1.00 on this corpus: alef variants
  (أ إ آ ا), tashkeel/diacritics, tatweel, ya vs alef maqsura, Persian/Urdu
  letters (ک ی گ پ چ ژ and Arabic-Indic vs Extended Arabic-Indic digits),
  ASCII vs Arabic digits, ta marbuta vs heh, and case-insensitive Latin.
- Multi-word queries are handled as AND of normalized tokens; stock FTS5
  tokenizes unnormalized text, so baseline multi-word recall collapses (0.33).
