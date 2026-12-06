//! Opt-in Arabic clitic stripping: token-level rules, index/query symmetry, rebuild on option change.
use reev_fts::norm::{index_text, norm_key, strip_clitics, tokens_with, NormOptions};
use reev_fts::{FtsIndex, MessageRec, SearchOptions};

const CL: NormOptions = NormOptions { fold_ta_marbuta: false, fold_hamza_seats: false, strip_clitics: true };

#[test]
fn prefix_and_suffix_rules() {
    // definite article and leading conjunctions / prepositions
    for (w, stem) in [
        ("الكتاب", "كتاب"), ("والكتاب", "كتاب"), ("فالكتاب", "كتاب"), ("بالكتاب", "كتاب"),
        ("كالكتاب", "كتاب"), ("للكتاب", "كتاب"), ("وكتاب", "كتاب"), ("فكتاب", "كتاب"), ("بكتاب", "كتاب"),
    ] {
        assert_eq!(strip_clitics(w), stem, "{w}");
    }
    // pronominal suffixes, longest first
    for (w, stem) in [
        ("كتابهم", "كتاب"), ("كتابهن", "كتاب"), ("كتابكم", "كتاب"), ("كتابكن", "كتاب"),
        ("كتابنا", "كتاب"), ("كتابها", "كتاب"), ("كتابه", "كتاب"), ("كتابك", "كتاب"), ("كتابي", "كتاب"),
    ] {
        assert_eq!(strip_clitics(w), stem, "{w}");
    }
}

#[test]
fn short_words_are_not_over_stripped() {
    // a stem keeps at least 2 chars: these "clitics" are really part of the word
    // protected function words: their stem would be another real word
    for w in ["عليكم", "عليك", "عليها", "فيه", "فيها", "منه", "عنهم", "معي"] {
        assert_eq!(strip_clitics(w), w, "{w}");
    }
    for w in ["في", "به", "لك", "ولا", "بحر", "كتب", "علي", "على", "بيت", "ولد"] {
        assert_eq!(strip_clitics(w), w, "{w}");
    }
    // one prefix and one suffix at most: وللكتاب loses و? no: وال is longest-first, وللكتاب -> لكتاب? و prefix, then ل prefix is not reapplied
    assert_eq!(strip_clitics("وللكتاب"), "للكتاب");
}

#[test]
fn tokens_strip_per_word_and_index_text_joins() {
    assert_eq!(tokens_with("رفعت الملف على المكتبة", &CL), vec!["رفعت", "ملف", "علي", "مكتبة"]);
    // default options keep the whole normalized text; clitics on switches to stripped joined tokens
    assert_eq!(index_text("السلام عليكم", &NormOptions::default()), "السلام عليكم");
    assert_eq!(index_text("السلام عليكم", &CL), "سلام عليكم");
}

#[test]
fn index_and_query_use_the_same_stemming() {
    let mut ix = FtsIndex::open_in_memory_with_options(CL).unwrap();
    let docs = ["كتاب البرمجة الجديد وصل", "والكتاب ده مفيد جدا", "كتابي ضاع في المكتب", "فتحت الملف وطلع فاضي", "الجو حلو النهاردة"];
    for (i, t) in docs.iter().enumerate() {
        ix.upsert_message(&MessageRec { message_id: format!("d{i}"), session_id: "s".into(), seq: i as i64, role: "user".into(), ts: i as i64, text: (*t).into() }).unwrap();
    }
    let ids = |q: &str| {
        let mut v: Vec<String> = ix.search(q, &SearchOptions { limit: 100, ..Default::default() }).unwrap().into_iter().map(|h| h.message_id).collect();
        v.sort();
        v
    };
    for q in ["كتاب", "الكتاب", "بالكتاب"] {
        assert_eq!(ids(q), ["d0", "d1", "d2"], "{q}");
    }
    assert_eq!(ids("ملفي"), ["d3"]);
    assert_eq!(ids("الجو"), ["d4"], "no false clitic hits");
}

#[test]
fn switching_options_rebuilds_the_index() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        ix.upsert_message(&MessageRec { message_id: "m".into(), session_id: "s".into(), seq: 0, role: "user".into(), ts: 0, text: "والكتاب مفيد".into() }).unwrap();
        assert_eq!(ix.search("كتاب", &SearchOptions { limit: 10, prefix_last: false, ..Default::default() }).unwrap().len(), 0, "default: no stemming");
    }
    {
        let ix = FtsIndex::open_with_options(&p, CL).unwrap();
        assert!(ix.rebuilt_on_open(), "option change must rebuild");
        assert_eq!(ix.search("كتاب", &SearchOptions { limit: 10, prefix_last: false, ..Default::default() }).unwrap().len(), 1);
    }
    {
        let ix = FtsIndex::open(&p).unwrap();
        assert!(ix.rebuilt_on_open(), "switching back rebuilds again");
        assert_eq!(ix.search("كتاب", &SearchOptions { limit: 10, prefix_last: false, ..Default::default() }).unwrap().len(), 0);
    }
}

#[test]
fn norm_key_tracks_options() {
    // ta marbuta folding is on by default, so the shipped key carries +tm and turning it off changes it
    assert_eq!(norm_key(&NormOptions::default()), format!("{}+tm", reev_fts::NORM_VERSION));
    assert_ne!(norm_key(&NormOptions { fold_ta_marbuta: false, ..Default::default() }), norm_key(&NormOptions::default()));
    assert_ne!(norm_key(&CL), norm_key(&NormOptions::default()));
}

#[test]
fn hamza_seat_fold_is_opt_in_and_unifies_both_seats() {
    use reev_fts::norm::{norm_key, normalize_with};
    let hz = NormOptions { fold_hamza_seats: true, ..Default::default() };
    // default: untouched
    assert_eq!(normalize_with("مسؤول مسئول", &NormOptions::default()), "مسؤول مسئول");
    // on: both seats fold to waw, so the legal spelling variants unify
    assert_eq!(normalize_with("مسؤول مسئول", &hz), "مسوول مسوول");
    assert_eq!(normalize_with("سؤال شؤون تفاؤل", &hz), "سوال شوون تفاول");
    // Hamza on the line (ء) and alef-seat hamza are untouched by this option. The ta marbuta in
    // قراءة still folds, because that is the default fold and a different rule: this line is about
    // what the hamza option does not touch.
    assert_eq!(normalize_with("قراءة جزء أحمد", &hz), "قراءه جزء احمد");
    // distinct option key -> index rebuilds
    assert_ne!(norm_key(&hz), norm_key(&NormOptions::default()));
}
