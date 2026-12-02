use reev_services::usage_monitor::*;
use serde_json::{json, Value};

#[test]
fn legacy_monitor_snapshot() {
    let model = json!({
        "x_time": ["2026-12-01", "2026-12-02", "2026-12-03"], "tokensUsage": [10, 0, 30], "modelCallCount": [1, 0, 4],
        "totalUsage": {"totalTokensUsage": 40, "totalModelCallCount": 5, "modelSummaryList": [{"modelName": "glm-a", "totalTokens": 10}, {"modelName": "glm-b", "totalTokens": 30}, {"totalTokens": 5}]}
    });
    let tool = json!({"networkSearchCount": [1, 2], "totalUsage": {"totalWebReadMcpCount": 7, "totalSearchMcpCount": 3}});
    let s = build_usage_stats_snapshot_from_monitor(&json!({"range": "7d"}), &model, &tool, 123);
    assert_eq!(s["timeZone"], "UTC");
    assert_eq!(s["summary"]["totalCharacters"], 120);
    assert_eq!(s["summary"]["activeDays"], 2);
    assert_eq!(s["summary"]["mostActiveDay"]["date"], "2026-12-03");
    assert_eq!(s["summary"]["firstActivityDate"], "2026-12-01");
    assert_eq!(s["summary"]["lastActivityDate"], "2026-12-03");
    assert_eq!(s["daily"][1]["sessionCount"], 0);
    assert_eq!(s["daily"][2]["sessionCount"], 1);
    assert_eq!(s["models"][0]["modelId"], "glm-b");
    assert_eq!(s["models"][0]["share"], 0.75);
    assert_eq!(s["models"].as_array().unwrap().len(), 2);
    assert_eq!(s["summary"]["favoriteModel"]["modelId"], "glm-b");
    assert_eq!(s["heatmap"]["maxActivityScore"], 30);
    assert_eq!(s["tools"][0], json!({"toolCode": "network-search", "displayName": "联网搜索 MCP", "totalCalls": 3, "dailyCalls": [1, 2]}));
    assert_eq!(s["tools"][1]["totalCalls"], 7);
    assert_eq!(s["tools"][3]["toolCode"], "search-mcp");
    assert_eq!(s["source"], "bigmodel-monitor");
}

#[test]
fn credit_usage_excludes_breakdown_buckets_and_aligns() {
    let x = vec!["2026-12-01".to_string(), "2026-12-02".to_string()];
    let detail = json!({
        "summary": {"cacheHitRate": {"value": "0.5", "trend": null}, "totalCredits": {"value": 12, "trend": 1.5}},
        "modelUsage": {"xTime": ["2026-12-02 00:00:00"], "modelDataList": [
            {"modelName": "缓存", "totalTokens": 100},
            {"modelCode": "cached_input", "totalTokens": 100},
            {"modelName": "glm-5", "sortOrder": 2, "cachedInputTokensUsage": [4], "uncachedInputTokensUsage": [6], "outputTokensUsage": [10], "totalCredits": 8},
            {"modelCode": "glm-4", "sortOrder": 1, "totalTokensUsage": [5], "totalCreditsUsage": [2]}
        ]},
        "mcpUsage": {"xTime": ["2026-12-01"], "mcpDataList": [{"mcpCode": "search", "mcpCallCount": [3], "creditsUsage": [1]}]}
    });
    let p = CodingPlanParams { request: &json!({"range": "7d"}), provider: &json!({"id": "p"}), quota: None, granularity: "day", x_time: &x,
        activity: Some(&json!({"summary": {"totalTokens": "9", "peakDailyTokensDate": " 2026-12-02 "}, "series": [
            {"date": "2026-12-02", "totalTokens": 10, "modelCallCount": 2, "mcpCalls": 1}, {"date": "2026-12-01", "totalTokens": 5}, {"date": "bad"}, {"date": "2026-12-08", "totalTokens": 1}]})),
        model_detail: Some(&detail), tool_detail: Some(&detail), health: Some(&json!({"xTime": ["a"], "proMaxDecodeSpeed": ["1", null]})),
        start_date_key: "2026-12-01", end_date_key: "2026-12-02", model_data: None, tool_data: None, now_ms: 5 };
    let s = build_coding_plan_usage_snapshot_from_monitor(&p);
    let m = &s["modelUsage"];
    assert_eq!(m["modelDataList"].as_array().unwrap().len(), 2);
    assert_eq!(m["modelDataList"][0]["modelName"], "glm-4"); // sortOrder 1 first
    assert_eq!(m["modelDataList"][0]["tokensUsage"], json!([0, 5]));
    assert_eq!(m["modelDataList"][1]["tokensUsage"], json!([0, 20])); // cached+uncached+output summed
    assert_eq!(m["modelDataList"][1]["totalTokens"], 20);
    assert_eq!(m["modelDataList"][1]["totalCredits"], 8);
    assert_eq!(m["totalTokensUsage"], 25); // buckets excluded
    assert_eq!(m["totalModelCallCount"], 4);
    assert_eq!(s["activity"]["summary"]["favoriteModelName"], "glm-4");
    assert_eq!(s["activity"]["summary"]["totalTokens"], 9);
    assert_eq!(s["activity"]["summary"]["peakDailyTokensDate"], "2026-12-02");
    assert_eq!(s["toolUsage"]["toolDataList"][0]["usageCount"], json!([3, 0]));
    assert_eq!(s["detail"]["model"]["cacheHitRate"], 0.5);
    assert_eq!(s["detail"]["model"]["cacheHitRateTrend"], Value::Null);
    assert_eq!(s["detail"]["model"]["totalCreditsTrend"], 1.5);
    assert_eq!(s["health"]["proMaxDecodeSpeed"], json!([1, 0]));
    // heatmap: 2026-12-01 is a Tuesday, week starts Sunday 2026-11-29; 12-08 starts the next-next week? (Tue Dec 8 -> Sun Dec 6)
    let weeks = s["activity"]["heatmap"]["weeks"].as_array().unwrap();
    assert_eq!(weeks.len(), 2);
    assert_eq!(weeks[0]["days"][2]["date"], "2026-12-01");
    assert_eq!(weeks[0]["days"][0], Value::Null);
    assert_eq!(weeks[0]["days"][3]["level"], 4);
    assert_eq!(weeks[0]["days"][2]["level"], 2);
    assert_eq!(s["activity"]["heatmap"]["maxTokens"], 10);
    assert_eq!(s["activity"]["heatmap"]["startDate"], "2026-12-01");
}

#[test]
fn legacy_coding_plan_hourly_alignment() {
    let x: Vec<String> = (0..24).map(|h| format!("{h:02}:00:00")).collect();
    let model = json!({"x_time": ["2026-12-01 03:00:00"], "totalUsage": {"totalTokensUsage": 7, "totalModelCallCount": 2},
        "modelDataList": [{"modelName": " m ", "tokensUsage": [7], "totalTokens": 7}], "modelSummaryList": [{"modelName": "m", "totalTokens": 7}]});
    let tool = json!({"x_time": ["03:00"], "toolDataList": [{"toolName": "T", "usageCount": [2]}], "totalUsage": {"toolSummaryList": [{"toolName": "T", "totalUsageCount": 2}]}});
    let p = CodingPlanParams { request: &json!({"range": "today"}), provider: &json!({}), quota: Some(&json!({"level": "pro"})), granularity: "hour", x_time: &x,
        activity: None, model_detail: None, tool_detail: None, health: None, start_date_key: "d", end_date_key: "d", model_data: Some(&model), tool_data: Some(&tool), now_ms: 1 };
    let s = build_coding_plan_usage_snapshot_from_monitor(&p);
    assert_eq!(s["modelUsage"]["modelDataList"][0]["modelName"], "m");
    assert_eq!(s["modelUsage"]["modelDataList"][0]["tokensUsage"][3], 7);
    assert_eq!(s["modelUsage"]["modelDataList"][0]["tokensUsage"][4], 0);
    assert_eq!(s["toolUsage"]["toolDataList"][0]["usageCount"][3], 2);
    assert_eq!(s["toolUsage"]["toolDataList"][0]["toolCode"], "T");
    assert_eq!(s["toolUsage"]["toolSummaryList"][0]["totalUsageCount"], 2);
    assert_eq!(s["modelUsage"]["totalTokensUsage"], 7);
    assert_eq!(s["quota"]["level"], "pro");
    assert_eq!(s["activity"]["heatmap"]["weeks"], json!([]));
    assert_eq!(s["health"]["xTime"], json!([]));
    assert_eq!(fnum(Some(&json!(" 3 "))), Some(3.0));
    assert_eq!(fnum(Some(&json!("x"))), None);
}
