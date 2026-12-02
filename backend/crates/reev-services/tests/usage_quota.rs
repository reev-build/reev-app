use reev_services::usage_quota::*;
use serde_json::json;

#[test]
fn limits_and_primary() {
    let l = normalize_limits(Some(&json!([
        {"type": "TOKENS_LIMIT", "unit": 3, "remaining": 5.0, "percentage": 40, "junk": 1, "usageDetails": [{"modelCode": "m", "displayName": " M ", "usage": 3}, {"displayName": "x"}, {"modelCode": "n"}]},
        {"type": ""}, {"type": "TIME_LIMIT", "nextResetTime": 99}, {"nope": 1}
    ])));
    assert_eq!(l.len(), 2);
    assert_eq!(l[0], json!({"type": "TOKENS_LIMIT", "unit": 3, "remaining": 5.0, "percentage": 40, "usageDetails": [{"modelCode": "m", "displayName": "M", "usage": 3}, {"modelCode": "n", "usage": 0}]}));
    assert_eq!(l[1]["usageDetails"], json!([]));
    assert_eq!(pick_primary_limit(&l).unwrap()["type"], "TIME_LIMIT");
    let only = vec![json!({"type": "A", "usageDetails": []}), json!({"type": "B", "remaining": 1, "usageDetails": []})];
    assert_eq!(pick_primary_limit(&only).unwrap()["type"], "B");
    assert!(pick_primary_limit(&[]).is_none());
    assert!(normalize_limits(None).is_empty());
    assert_eq!(format_plan_name("pRO"), "GLM Coding Pro");
    assert!(is_no_plan_message("xx没有资格yy"));
}

#[test]
fn subscription_pick() {
    let item = |auto: serde_json::Value| json!([
        {"productId": "other", "status": "VALID", "inCurrentPeriod": true},
        {"productId": "glm-coding-pro", "productName": "GLM Coding Pro", "status": "VALID", "inCurrentPeriod": true, "autoRenew": auto, "nextRenewTime": "2026-02-01 08:00:00", "valid": "2026-01-01 00:00:00 ~ 2026-03-01 12:30:00", "billingCycle": " monthly "}
    ]);
    let s = pick_current_subscription_from_list(Some(&item(json!(1))), 0).unwrap();
    assert_eq!(s["renewTime"], "2026-02-01T08:00:00.000Z");
    assert_eq!(s["expireTime"], "2026-03-01T12:30:00.000Z");
    assert_eq!(s["billingCycle"], "monthly");
    let s = pick_current_subscription_from_list(Some(&item(json!(false))), 3 * 3600).unwrap();
    assert_eq!(s["renewTime"], json!(null));
    assert_eq!(s["expireTime"], "2026-02-01T05:00:00.000Z"); // local time east of UTC
    assert!(pick_current_subscription_from_list(Some(&json!([{"productId": "coding", "status": "EXPIRED", "inCurrentPeriod": true}])), 0).is_none());
    assert!(pick_current_subscription_from_list(Some(&json!([])), 0).is_none());
    assert_eq!(parse_local_datetime(Some("garbage"), 0), None);
    assert_eq!(parse_local_datetime(Some("2026-05-05"), 7200).unwrap(), "2026-05-05T00:00:00.000Z");
}

#[test]
fn ranges() {
    // 2026-12-01 20:00:00 UTC
    let now = (days_from_civil(2026, 12, 1) * 86_400 + 20 * 3600) * 1000;
    assert_eq!(resolve_usage_time_range(Some("7d"), now, 0), ("2026-11-25 00:00:00".into(), "2026-12-01 23:59:59".into()));
    // +5h pushes into Dec 2
    assert_eq!(resolve_usage_time_range(None, now, 5 * 3600).1, "2026-12-02 23:59:59");
    assert_eq!(resolve_usage_time_range(Some("30d"), now, 0).0, "2026-11-02 00:00:00");
    assert_eq!(add_days_to_date_key("2026-03-01", -1), "2026-02-28");
    assert_eq!(add_days_to_date_key("2028-02-28", 1), "2028-02-29");
    let t = resolve_coding_plan_usage_time_range(&json!({"range": "today"}), "2026-12-01").unwrap();
    assert_eq!(t["granularity"], "hour");
    assert_eq!(t["xTime"][23], "23:00:00");
    let t = resolve_coding_plan_usage_time_range(&json!({"range": "7d"}), "2026-12-01").unwrap();
    assert_eq!(t["startDateKey"], "2026-11-25");
    assert_eq!(t["xTime"].as_array().unwrap().len(), 7);
    let c = |a: &str, b: &str| resolve_coding_plan_usage_time_range(&json!({"range": "custom", "customStartDate": a, "customEndDate": b}), "2026-12-01").map_err(|e| e.to_string());
    assert_eq!(c("2026-01-01", "2026-01-03").unwrap()["xTime"], json!(["2026-01-01", "2026-01-02", "2026-01-03"]));
    assert_eq!(c("2026-01-03", "2026-01-01").unwrap_err(), "coding_plan_usage_custom_range_invalid_order");
    assert_eq!(c("2026-01-01", "2026-03-01").unwrap_err(), "coding_plan_usage_custom_range_too_long");
    assert_eq!(c("x", "2026-03-01").unwrap_err(), "coding_plan_usage_custom_start_date_invalid");
}
