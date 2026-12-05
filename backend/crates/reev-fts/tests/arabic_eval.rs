//! Arabic search-quality evaluation for reev-fts against stock SQLite FTS5 (unicode61, no Arabic folding).
//!
//! The corpus and labels are written by the author of this crate, NOT by independent annotators, and the set is
//! small (see `DOCS` / `QUERIES`). The numbers describe behaviour on this set; they are not a benchmark result.
//!
//! Labelling rule: a document is relevant to a query when it contains the same lexeme (the `tags` of the
//! document), in any spelling variant and with any attached clitic or suffix. That rule is deliberately generous
//! so the clitic and hamza-seat cases show up as misses instead of being excluded.
//!
//! Run `cargo test -p reev-fts --test arabic_eval -- --nocapture`; set `REEV_EVAL_OUT=<file>` to also write the
//! Markdown report.
use reev_fts::{FtsIndex, MessageRec, NormOptions, SearchOptions};
use std::collections::{BTreeMap, BTreeSet};

/// (text, lexeme tags). A tag is a lexeme id, not a spelling.
const DOCS: &[(&str, &[&str])] = &[
    // alef variants
    ("أحمد كتب الدالة الجديدة اليوم", &["ahmad", "dala"]),
    ("احمد رفع التعديلات على المستودع", &["ahmad"]),
    ("إحمد غلط في الاسم بس عرفنا قصده", &["ahmad"]),
    ("إسلام راجع طلب الدمج الصبح", &["islam"]),
    ("اسلام ما شافش الخطأ في الاختبار", &["islam"]),
    ("آمن الاتصال بعد تحديث الشهادة", &["secure"]),
    ("فريق أمن المعلومات فحص الكود", &["security"]),
    ("امن المعلومات مهم جدا في التطبيق", &["security"]),
    ("أخبار الإصدار الجديد وصلت للفريق", &["akhbar"]),
    ("اخبار الاصدار الجديد وصلت للفريق", &["akhbar"]),
    // tashkeel
    ("السَّلامُ عليكم ورحمة الله وبركاته", &["salam"]),
    ("سلام عليكم يا جماعة", &["salam"]),
    ("تَشْغِيلُ الاختبارات فشل مرتين", &["tashgheel", "ikhtibar"]),
    ("تشغيل الخادم المحلي بدون أخطاء", &["tashgheel"]),
    ("كَتَبَ المطور رسالة الالتزام بوضوح", &["katab-verb"]),
    ("كتب المطور رسالة الالتزام بوضوح", &["katab-verb"]),
    // tatweel
    ("شكـــرا جزيلا على المساعدة", &["shukran"]),
    ("شكرا على المساعدة السريعة", &["shukran"]),
    // alef maqsura / ya
    ("رحت مستشفى كبيرة امبارح", &["mustashfa"]),
    ("في مستشفي تانية قريبة من هنا", &["mustashfa"]),
    ("ملتقى المطورين هيتعمل الأسبوع الجاي", &["multaqa"]),
    ("ملتقي المطورين اتأجل", &["multaqa"]),
    // Persian letters
    ("كتبت الوثيقة بالكامل", &["wathiqa"]),
    ("کتبت الوثیقة بالکامل", &["wathiqa"]),
    // digits
    ("رقم الطلب ١٢٣٤ اتأجل", &["n1234"]),
    ("رقم الطلب 1234 اتنفذ", &["n1234"]),
    ("رقم الطلب ۱۲۳۴ بالأرقام الفارسية", &["n1234"]),
    // ta marbuta written as heh
    ("في مدرسة قريبة من هنا", &["madrasa"]),
    ("في مدرسه قريبه من هنا", &["madrasa"]),
    ("رحنا مدرسة جديدة السنة دي", &["madrasa"]),
    // hamza on waw / ya seat
    ("مسؤول النشر غايب النهاردة", &["masool"]),
    ("مسئول النشر غايب النهاردة", &["masool"]),
    // clitics and suffixes
    ("كتاب البرمجة الجديد وصل", &["kitab"]),
    ("والكتاب ده مفيد جدا", &["kitab"]),
    ("بالكتاب كل الشرح المطلوب", &["kitab"]),
    ("كتابي ضاع في المكتب", &["kitab"]),
    ("الكتاب مفتوح على الصفحة الأولى", &["kitab"]),
    ("كتابة الكود بسرعة مهارة", &["kitaba"]),
    ("مكتبة الدوال فيها خطأ", &["maktaba"]),
    ("المكتبة اتحدثت امبارح", &["maktaba"]),
    ("بالمكتبة دي مشكلة", &["maktaba"]),
    ("مكتبتي الخاصة فيها نسخة قديمة", &["maktaba"]),
    ("ملف الإعدادات تالف", &["malaf"]),
    ("بالملف ده خطأ في السطر الخامس", &["malaf"]),
    ("ملفي الشخصي اتغير", &["malaf"]),
    ("فتحت الملف وطلع فاضي", &["malaf"]),
    // multi-word targets
    ("فشل الاختبار بعد تحديث المكتبة", &["fashal", "ikhtibar", "maktaba"]),
    ("نجح الاختبار على الخادم المحلي", &["ikhtibar"]),
    ("أحمد شغل الاختبار مرتين", &["ahmad", "ikhtibar"]),
    // Latin / mixed (control)
    ("git commit فشل بسبب الهوك", &["commit"]),
    ("Commit message لازم يكون واضح", &["commit"]),
    ("اتعمل committed بالغلط", &["commit"]),
    ("deploy اتأجل لحد بكرة", &["deploy"]),
    ("Deploy failed على السيرفر", &["deploy"]),
    // Egyptian-dialect ta marbuta spellings (MSA query, dialect doc and vice versa)
    ("عايزه أشوف التقرير قبل الاجتماع", &["3ayza"]),
    ("هي عايزة تغير الخطة كلها", &["3ayza"]),
    ("في حاجه غلط في التقرير ده", &["haga"]),
    ("كل حاجة تمام في النسخة دي", &["haga"]),
    ("قعده على القهوة كانت حلوه", &["qa3da"]),
    ("قعدة الفريق الأسبوعية اتأجلت", &["qa3da"]),
    ("الشنطة بتاعه الشغل اتنسيت", &["bita3"]),
    ("ده بتاعة المكتب مش بتاعي", &["bita3"]),
    ("الشقة نضيفه دلوقتي", &["nadifa"]),
    ("خلينا الكود نضيفة وواضح", &["nadifa"]),
    ("حته صغيرة من الكود وقعت", &["hetta"]),
    ("خد حتة من الكيكة دي", &["hetta"]),
    ("المشكلة غريبه فعلا ومش واضحة", &["ghariba"]),
    ("ظاهرة غريبة في السجلات", &["ghariba"]),
    ("العملية تقيله على الجهاز", &["ta2ila"]),
    ("حقيبة تقيلة أوي كده", &["ta2ila"]),
    ("دي مساله وقت بس ونخلص", &["masala"]),
    ("مسألة التوقيت مهمة جدا", &["masala"]),
    // Egyptian-dialect hamza-seat spellings
    ("عندي سوال عن الفاتورة الأخيرة", &["soal"]),
    ("سؤالك عن الاشتراك واضح", &["soal"]),
    ("موسسه صغيرة بدأت السنة دي", &["moasasa"]),
    ("مؤسسة النشر أعلنت النتائج", &["moasasa"]),
    ("شوون العملاء عندهم ضغط", &["sho2on"]),
    ("شؤون الموظفين ردت على الطلب", &["sho2on"]),
    ("تفاول بالخير دايما يا صاحبي", &["tafa2ol"]),
    ("تفاؤل كبير بعد الإصلاح", &["tafa2ol"]),
    ("لقينا بوره التسريب في الشبكة", &["bo2ra"]),
    ("بؤرة المشكلة في الذاكرة", &["bo2ra"]),
    ("هم مسئولون عن النشر النهاردة", &["mas2olon"]),
    ("مسؤولون كتير غابوا عن الاجتماع", &["mas2olon"]),
    // precision traps: distinct words that merge when hamza seats fold to waw
    ("سئم من التكرار اليومي بجد", &["sa2m"]),
    ("سوم كبير على العربية المستعملة", &["soum"]),
    ("لقينا ذئب في المنطقة الصحراوية", &["za2b"]),
    ("السكر ذوب في الشاي السخن", &["zoub"]),
    ("لولو بتضحك على كل حاجة", &["lolo"]),
    ("لؤلؤ نادر في السوق ده", &["lo2lo2"]),
    // distractors
    ("الجو حلو النهاردة والبحر هادي", &[]),
    ("هنروح السينما بعد الشغل", &[]),
    ("القهوة خلصت من المطبخ", &[]),
    ("الاجتماع اتنقل للساعة خمسة", &[]),
    ("مين هيجيب الغدا النهاردة", &[]),
    ("السيرفر بطيء من الصبح", &[]),
    ("لازم نعمل نسخة احتياطية قبل التحديث", &[]),
    ("التصميم الجديد أحلى بكتير", &[]),
    ("الواجهة محتاجة تحسين في الموبايل", &[]),
    ("قاعدة البيانات كبرت أوي", &[]),
    ("شغلنا الإنتاج على جهاز تاني", &[]),
    ("الرسوم البيانية مش ظاهرة", &[]),
    ("اكتب لي ملخص قصير للنتيجة", &[]),
    ("كل سنة وانتم طيبين", &[]),
    ("الطريق زحمة من بدري", &[]),
    ("خد استراحة وارجع كمل", &[]),
];

/// (category, query, required tags: a document must carry all of them).
const QUERIES: &[(&str, &str, &[&str])] = &[
    ("alef variants", "احمد", &["ahmad"]),
    ("alef variants", "أحمد", &["ahmad"]),
    ("alef variants", "اسلام", &["islam"]),
    ("alef variants", "إسلام", &["islam"]),
    ("alef variants", "اخبار", &["akhbar"]),
    ("alef variants", "أخبار", &["akhbar"]),
    ("alef variants", "امن", &["security"]),
    ("alef variants", "أمن", &["security"]),
    ("tashkeel", "سلام", &["salam"]),
    ("tashkeel", "السَّلامُ", &["salam"]),
    ("tashkeel", "تشغيل", &["tashgheel"]),
    ("tashkeel", "تَشْغِيل", &["tashgheel"]),
    ("tashkeel", "كتب", &["katab-verb"]),
    ("tashkeel", "كَتَبَ", &["katab-verb"]),
    ("tatweel", "شكرا", &["shukran"]),
    ("tatweel", "شكـرا", &["shukran"]),
    ("ya / alef maqsura", "مستشفى", &["mustashfa"]),
    ("ya / alef maqsura", "مستشفي", &["mustashfa"]),
    ("ya / alef maqsura", "ملتقى", &["multaqa"]),
    ("ya / alef maqsura", "ملتقي", &["multaqa"]),
    ("persian letters", "كتبت", &["wathiqa"]),
    ("persian letters", "کتبت", &["wathiqa"]),
    ("digits", "1234", &["n1234"]),
    ("digits", "١٢٣٤", &["n1234"]),
    ("digits", "۱۲۳۴", &["n1234"]),
    ("ta marbuta / heh", "مدرسة", &["madrasa"]),
    ("ta marbuta / heh", "مدرسه", &["madrasa"]),
    ("hamza seat (waw / ya)", "مسؤول", &["masool"]),
    ("hamza seat (waw / ya)", "مسئول", &["masool"]),
    ("clitics / suffixes", "كتاب", &["kitab"]),
    ("clitics / suffixes", "الكتاب", &["kitab"]),
    ("clitics / suffixes", "مكتبة", &["maktaba"]),
    ("clitics / suffixes", "المكتبة", &["maktaba"]),
    ("clitics / suffixes", "ملف", &["malaf"]),
    ("clitics / suffixes", "الملف", &["malaf"]),
    ("multi-word", "احمد الاختبار", &["ahmad", "ikhtibar"]),
    ("multi-word", "فشل الاختبار", &["fashal", "ikhtibar"]),
    ("multi-word", "تشغيل الاختبارات", &["tashgheel", "ikhtibar"]),
    ("egyptian tm spellings", "عايزة", &["3ayza"]),
    ("egyptian tm spellings", "عايزه", &["3ayza"]),
    ("egyptian tm spellings", "حاجة", &["haga"]),
    ("egyptian tm spellings", "حاجه", &["haga"]),
    ("egyptian tm spellings", "قعدة", &["qa3da"]),
    ("egyptian tm spellings", "قعده", &["qa3da"]),
    ("egyptian tm spellings", "بتاعة", &["bita3"]),
    ("egyptian tm spellings", "بتاعه", &["bita3"]),
    ("egyptian tm spellings", "نضيفة", &["nadifa"]),
    ("egyptian tm spellings", "نضيفه", &["nadifa"]),
    ("egyptian tm spellings", "حتة", &["hetta"]),
    ("egyptian tm spellings", "حته", &["hetta"]),
    ("egyptian tm spellings", "غريبة", &["ghariba"]),
    ("egyptian tm spellings", "غريبه", &["ghariba"]),
    ("egyptian tm spellings", "تقيلة", &["ta2ila"]),
    ("egyptian tm spellings", "تقيله", &["ta2ila"]),
    ("egyptian tm spellings", "مسألة", &["masala"]),
    ("egyptian tm spellings", "مساله", &["masala"]),
    ("egyptian hamza spellings", "سؤال", &["soal"]),
    ("egyptian hamza spellings", "سوال", &["soal"]),
    ("egyptian hamza spellings", "مؤسسة", &["moasasa"]),
    ("egyptian hamza spellings", "موسسه", &["moasasa"]),
    ("egyptian hamza spellings", "شؤون", &["sho2on"]),
    ("egyptian hamza spellings", "شوون", &["sho2on"]),
    ("egyptian hamza spellings", "تفاؤل", &["tafa2ol"]),
    ("egyptian hamza spellings", "تفاول", &["tafa2ol"]),
    ("egyptian hamza spellings", "بؤرة", &["bo2ra"]),
    ("egyptian hamza spellings", "بوره", &["bo2ra"]),
    ("egyptian hamza spellings", "مسؤولون", &["mas2olon"]),
    ("egyptian hamza spellings", "مسئولون", &["mas2olon"]),
    ("hamza precision traps", "سئم", &["sa2m"]),
    ("hamza precision traps", "سوم", &["soum"]),
    ("hamza precision traps", "ذئب", &["za2b"]),
    ("hamza precision traps", "ذوب", &["zoub"]),
    ("hamza precision traps", "لولو", &["lolo"]),
    ("hamza precision traps", "لؤلؤ", &["lo2lo2"]),
    ("latin / mixed", "commit", &["commit"]),
    ("latin / mixed", "Deploy", &["deploy"]),
];

fn relevant(tags: &[&str]) -> BTreeSet<usize> {
    DOCS.iter().enumerate().filter(|(_, (_, t))| tags.iter().all(|x| t.contains(x))).map(|(i, _)| i).collect()
}

/// Stock FTS5: unicode61 + remove_diacritics 2 over the raw text, same prefix-on-last-word query shape.
fn baseline() -> rusqlite::Connection {
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch("CREATE VIRTUAL TABLE b USING fts5(body, tokenize='unicode61 remove_diacritics 2', prefix='2 3')").unwrap();
    for (i, (t, _)) in DOCS.iter().enumerate() {
        c.execute("INSERT INTO b(rowid, body) VALUES(?1, ?2)", rusqlite::params![i as i64, t]).unwrap();
    }
    c
}
fn baseline_search(c: &rusqlite::Connection, q: &str) -> Vec<usize> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let n = words.len();
    let expr = words.iter().enumerate().map(|(i, w)| format!("\"{}\"{}", w.replace('"', ""), if i + 1 == n { " *" } else { "" })).collect::<Vec<_>>().join(" ");
    let Ok(mut st) = c.prepare("SELECT rowid FROM b WHERE b MATCH ?1 ORDER BY rank") else { return vec![] };
    let Ok(rows) = st.query_map([expr], |r| r.get::<_, i64>(0)) else { return vec![] };
    rows.filter_map(|r| r.ok()).map(|x| x as usize).collect()
}

#[derive(Default, Clone, Copy)]
struct Score {
    p: f64,
    r: f64,
    mrr: f64,
    n: f64,
}
impl Score {
    fn add(&mut self, got: &[usize], rel: &BTreeSet<usize>) {
        let hit = got.iter().filter(|d| rel.contains(d)).count() as f64;
        self.p += if got.is_empty() { 0.0 } else { hit / got.len() as f64 }; // empty result counts as precision 0
        self.r += hit / rel.len() as f64;
        self.mrr += got.iter().position(|d| rel.contains(d)).map(|i| 1.0 / (i + 1) as f64).unwrap_or(0.0);
        self.n += 1.0;
    }
    fn p(&self) -> f64 {
        self.p / self.n
    }
    fn r(&self) -> f64 {
        self.r / self.n
    }
    fn f1(&self) -> f64 {
        let (p, r) = (self.p(), self.r());
        if p + r == 0.0 { 0.0 } else { 2.0 * p * r / (p + r) }
    }
    fn mrr(&self) -> f64 {
        self.mrr / self.n
    }
}

#[test]
fn arabic_search_quality_report() {
    let build = |opts: NormOptions| {
        let mut ix = FtsIndex::open_in_memory_with_options(opts).unwrap();
        for (i, (t, _)) in DOCS.iter().enumerate() {
            ix.upsert_message(&MessageRec { message_id: format!("d{i}"), session_id: "s".into(), seq: i as i64, role: "user".into(), ts: i as i64, text: (*t).into() }).unwrap();
        }
        ix
    };
    // Column order: tm off (the behaviour before ta marbuta folding became the default), the shipped
    // default, +hz, +full. The tm-off numbers are what this report used to call "default"; the shipped
    // default column is what it used to call "+tm".
    let tm_off = NormOptions { fold_ta_marbuta: false, ..Default::default() };
    let shipped = NormOptions::default();
    let hz = NormOptions { fold_hamza_seats: true, ..Default::default() };
    let full = NormOptions { fold_ta_marbuta: true, fold_hamza_seats: true, strip_clitics: true };
    let ixs = [build(tm_off), build(shipped), build(hz), build(full)];
    let search = |ix: &FtsIndex, q: &str| {
        ix.search(q, &SearchOptions { limit: 100, ..Default::default() }).unwrap().into_iter().map(|h| h.message_id[1..].parse().unwrap()).collect::<Vec<usize>>()
    };
    let base = baseline();
    // scores: (baseline, tm off, default, +hz, +full)
    let mut per: BTreeMap<&str, (Score, Score, Score, Score, Score)> = BTreeMap::new();
    let mut all = (Score::default(), Score::default(), Score::default(), Score::default(), Score::default());
    let mut detail = String::new();
    for (cat, q, tags) in QUERIES {
        let rel = relevant(tags);
        assert!(!rel.is_empty(), "query {q:?} has no relevant document");
        let got = [
            baseline_search(&base, q),
            search(&ixs[0], q),
            search(&ixs[1], q),
            search(&ixs[2], q),
            search(&ixs[3], q),
        ];
        let e = per.entry(cat).or_default();
        e.0.add(&got[0], &rel);
        e.1.add(&got[1], &rel);
        e.2.add(&got[2], &rel);
        e.3.add(&got[3], &rel);
        e.4.add(&got[4], &rel);
        all.0.add(&got[0], &rel);
        all.1.add(&got[1], &rel);
        all.2.add(&got[2], &rel);
        all.3.add(&got[3], &rel);
        all.4.add(&got[4], &rel);
        let relset: BTreeSet<usize> = rel.iter().copied().collect();
        let missed: Vec<usize> = rel.difference(&got[1].iter().copied().collect()).copied().collect();
        let fps: Vec<usize> = got[1].iter().copied().filter(|d| !relset.contains(d)).collect();
        let cnt = |g: &[usize]| g.iter().filter(|d| relset.contains(d)).count();
        detail.push_str(&format!("| {cat} | `{q}` | {} | {}/{}/{}/{}/{} | {} | {} |\n", rel.len(), cnt(&got[1]), cnt(&got[2]), cnt(&got[3]), cnt(&got[4]), cnt(&got[0]), missed.len(), fps.len()));
    }
    let mut md = String::new();
    md.push_str(&format!("Corpus: {} documents, {} queries ({} of them Egyptian-dialect spellings + hamza-seat precision traps). Author-written and author-labelled; small; not independent.\n\n", DOCS.len(), QUERIES.len(), QUERIES.iter().filter(|q| q.0.starts_with("egyptian") || q.0 == "hamza precision traps").count()));
    md.push_str("| category | queries | baseline P | baseline R | baseline MRR | tm-off P | tm-off R | tm-off F1 | tm-off MRR | default P | default R | +hz P | +hz R | +full P | +full R | +full F1 |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (cat, (b, d, t, h, f)) in &per {
        md.push_str(&format!("| {cat} | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |\n", d.n, b.p(), b.r(), b.mrr(), d.p(), d.r(), d.f1(), d.mrr(), t.p(), t.r(), h.p(), h.r(), f.p(), f.r(), f.f1()));
    }
    md.push_str(&format!("| **all (macro)** | {} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |\n", all.1.n, all.0.p(), all.0.r(), all.0.mrr(), all.1.p(), all.1.r(), all.1.f1(), all.1.mrr(), all.2.p(), all.2.r(), all.3.p(), all.3.r(), all.4.p(), all.4.r(), all.4.f1()));
    md.push_str(&format!("\nF1 (all): baseline {:.2}; tm off {:.2}; default {:.2}; +full {:.2}\n\nPer query: relevant docs found by tm off / default / +hz / +full / baseline, then misses and false positives of the tm-off config:\n\n| category | query | relevant | found (tm-off/dflt/hz/full/base) | missed (tm-off) | false positives (tm-off) |\n|---|---|---|---|---|---|---|\n{detail}", all.0.f1(), all.1.f1(), all.2.f1(), all.4.f1()));
    println!("{md}");
    if let Ok(p) = std::env::var("REEV_EVAL_OUT") {
        std::fs::write(p, &md).unwrap();
    }

    // Floors from the observed run. Orthographic variants must be fully recovered; the known limits stay visible.
    for cat in ["alef variants", "tatweel", "ya / alef maqsura", "persian letters", "digits", "multi-word", "latin / mixed"] {
        assert!(per[cat].1.r() >= 0.999, "{cat}: recall {:.2}", per[cat].1.r());
    }
    // The opt-in clitic stripper (in the full combo) must recover most of the clitic/suffix miss and the
    // article case in tashkeel, without wrecking precision on the orthographic categories.
    assert!(per["clitics / suffixes"].4.r() >= per["clitics / suffixes"].1.r() + 0.3, "clitics on must clearly lift clitic recall: off {:.2} on {:.2}", per["clitics / suffixes"].1.r(), per["clitics / suffixes"].4.r());
    assert!(per["tashkeel"].4.r() >= 0.999, "clitics on folds the article in السلام/سلام: recall {:.2}", per["tashkeel"].4.r());
    for cat in ["alef variants", "tatweel", "ya / alef maqsura", "digits"] {
        assert!(per[cat].4.p() >= 0.9, "{cat}: full combo precision {:.2}", per[cat].4.p());
    }
    // tashkeel floor is lower on purpose: the pair السَّلامُ / سلام differs by the
    // definite article (ال), and there is no article stripping or stemming, so one
    // of the two salam docs is missed. Documented limit, like clitics below.
    assert!(per["tashkeel"].1.r() >= 0.8, "tashkeel: recall {:.2}", per["tashkeel"].1.r());
    assert!(all.1.r() > all.0.r() + 0.15, "default normalization must clearly beat stock FTS5 on recall: {:.2} vs {:.2}", all.1.r(), all.0.r());
    assert!(all.4.r() > all.0.r() + 0.4, "the full opt-in combo must dominate the baseline: {:.2} vs {:.2}", all.4.r(), all.0.r());
    // opt-in ta marbuta fold: off by default, recovers the dialect -h spellings when on.
    assert!(per["ta marbuta / heh"].1.r() < 1.0, "ta marbuta is not folded by default: if this now passes, update the docs");
    assert!(per["ta marbuta / heh"].2.r() >= 0.999, "+tm recovers ta marbuta: recall {:.2}", per["ta marbuta / heh"].2.r());
    assert!(per["egyptian tm spellings"].1.r() < 0.6, "dialect -h spellings must miss by default: recall {:.2}", per["egyptian tm spellings"].1.r());
    assert!(per["egyptian tm spellings"].2.r() >= 0.999, "+tm recovers the dialect spellings: recall {:.2}", per["egyptian tm spellings"].2.r());
    assert!(per["egyptian tm spellings"].2.p() >= 0.9, "+tm precision {:.2}", per["egyptian tm spellings"].2.p());
    // opt-in hamza-seat fold: off by default, fixes the seat-variant pair and the dropped-hamza
    // dialect spellings; mixed tm+hz lexemes need the full combo.
    assert!(per["hamza seat (waw / ya)"].1.r() < 1.0, "hamza seats not folded by default: if this passes, update the docs");
    assert!(per["hamza seat (waw / ya)"].3.r() >= 0.999, "+hz unifies seat variants: recall {:.2}", per["hamza seat (waw / ya)"].3.r());
    assert!(per["egyptian hamza spellings"].1.r() < 0.6, "dialect hamza spellings must miss by default: recall {:.2}", per["egyptian hamza spellings"].1.r());
    assert!(per["egyptian hamza spellings"].3.r() >= 0.8, "+hz fixes the pure-seat dialect spellings: recall {:.2}", per["egyptian hamza spellings"].3.r());
    assert!(per["egyptian hamza spellings"].4.r() >= 0.999, "+full fixes the mixed tm+hz spellings: recall {:.2}", per["egyptian hamza spellings"].4.r());
    // precision cost, kept visible: with seats folded the trap pairs (ذئب/ذوب, سئم/سوم, لؤلؤ/لولو) merge.
    assert!(per["hamza precision traps"].1.p() >= 0.999, "default precision on the traps: {:.2}", per["hamza precision traps"].1.p());
    assert!(per["hamza precision traps"].3.p() < per["hamza precision traps"].1.p(), "+hz must show its precision cost on the traps: default {:.2} hz {:.2}", per["hamza precision traps"].1.p(), per["hamza precision traps"].3.p());
    assert!(per["hamza precision traps"].3.r() >= 0.999, "+hz keeps trap recall: {:.2}", per["hamza precision traps"].3.r());
    assert!(per["clitics / suffixes"].1.r() < 1.0, "no stemming: if this now passes, update the docs");
}
