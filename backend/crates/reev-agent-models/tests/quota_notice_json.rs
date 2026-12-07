//! A reset time the provider wrote with no zone is read as UTC, and the notice said so only in a flag nothing read.
//! The caveat belongs in the text the banner shows, so the flag decides that text.
use reev_agent_models::quota::classify;

const NOW: i64 = 1_800_000_000_000;

#[test]
fn a_reset_time_read_as_utc_says_so_where_the_notice_is_shown() {
    let n = classify("zai", "rate_limited", "Usage limit reached for 5 hour. Your limit will reset at 2027-02-01 14:30:00", NOW).unwrap();
    assert!(n.tz_assumed, "the text carries no zone");
    let shown = n.to_json()["message"].as_str().unwrap().to_string();
    assert!(shown.contains("UTC"), "the banner has to say the time was read as UTC: {shown}");
    // A zoned reset is shown exactly as the provider wrote it, with nothing added.
    let z = classify("zai", "rate_limited", "Usage limit reached. Your limit will reset at 2027-02-01T14:30:00+08:00", NOW).unwrap();
    assert!(!z.tz_assumed);
    let shown_z = z.to_json()["message"].as_str().unwrap().to_string();
    assert!(!shown_z.contains("UTC"), "{shown_z}");
}
