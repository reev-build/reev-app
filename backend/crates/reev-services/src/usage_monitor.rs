//! BigModel monitor payloads -> ZCode usage snapshots. Port of usage-stats/providers/bigmodelUsageMonitorMapper.ts
//! (works on serde_json values; numbers follow the JS semantics of `toFiniteNumber` and `??`).
use serde_json::{json, Value};

pub const ESTIMATED_TOKEN_CHAR_DIVISOR: f64 = 3.0;
const BREAKDOWN_CODES: [&str; 9] = ["cached_input", "cachedInput", "cache_input", "cacheInput", "uncached_input", "uncachedInput", "output", "output_tokens", "outputTokens"];

/// number as JSON: integral values stay integers.
pub fn n(x: f64) -> Value {
    if x.is_finite() && x.fract() == 0.0 && x.abs() < 9e15 { json!(x as i64) } else { json!(x) }
}

/// `toFiniteNumber`
pub fn fnum(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(x) => x.as_f64().filter(|f| f.is_finite()),
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().ok().filter(|f| f.is_finite()),
        _ => None,
    }
}
fn num_or(v: Option<&Value>, d: f64) -> f64 { v.and_then(Value::as_f64).unwrap_or(d) } // `value ?? d` for typed numbers
fn tstr(v: Option<&Value>) -> Option<String> { v.and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from) }
fn arr<'a>(v: Option<&'a Value>) -> &'a [Value] { v.and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) }
fn strs(v: Option<&Value>) -> Vec<String> { arr(v).iter().filter_map(|x| x.as_str().map(String::from)).collect() }
fn sort_order(item: &Value, i: usize) -> f64 { item.get("sortOrder").and_then(Value::as_f64).unwrap_or(i as f64) }
fn sort_by_order(v: &mut [(f64, Value)]) { v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal)); }

fn normalize_number_series(v: Option<&[Value]>) -> Vec<f64> { v.unwrap_or(&[]).iter().map(|x| fnum(Some(x)).unwrap_or(0.0)).collect() }
fn sum_numbers(v: &[Value]) -> f64 { v.iter().map(|x| fnum(Some(x)).unwrap_or(0.0)).sum() }
fn sum_series(lists: &[Option<&Value>]) -> Option<Vec<Value>> {
    let max = lists.iter().map(|s| arr(*s).len()).max().unwrap_or(0);
    if max == 0 { return None; }
    Some((0..max).map(|i| n(lists.iter().map(|s| fnum(arr(*s).get(i)).unwrap_or(0.0)).sum())).collect())
}
fn pick_first_nonempty(lists: &[Option<Vec<Value>>]) -> Option<Vec<Value>> {
    lists.iter().flatten().find(|s| s.iter().any(|x| fnum(Some(x)).unwrap_or(0.0) > 0.0)).map(|s| normalize_number_series(Some(s)).into_iter().map(n).collect())
}
fn own(v: Option<&Value>) -> Option<Vec<Value>> { v.and_then(Value::as_array).cloned() }

fn find_time(v: &str) -> Option<String> {
    let b = v.as_bytes();
    let d = |i: usize| b.get(i).map(u8::is_ascii_digit).unwrap_or(false);
    for i in 0..b.len() {
        if d(i) && d(i + 1) && b.get(i + 2) == Some(&b':') && d(i + 3) && d(i + 4) {
            let sec = if b.get(i + 5) == Some(&b':') && d(i + 6) && d(i + 7) { &v[i + 6..i + 8] } else { "00" };
            return Some(format!("{}:{}:{}", &v[i..i + 2], &v[i + 3..i + 5], sec));
        }
    }
    None
}
fn find_date(v: &str) -> Option<String> {
    let b = v.as_bytes();
    let d = |i: usize| b.get(i).map(u8::is_ascii_digit).unwrap_or(false);
    (0..b.len()).find(|&i| (0..4).all(|k| d(i + k)) && b.get(i + 4) == Some(&b'-') && d(i + 5) && d(i + 6) && b.get(i + 7) == Some(&b'-') && d(i + 8) && d(i + 9)).map(|i| v[i..i + 10].to_string())
}
fn norm_axis(v: &str, hour: bool) -> String {
    if hour { if let Some(t) = find_time(v) { return t; } }
    find_date(v).unwrap_or_else(|| v.to_string())
}
fn align(src_x: &[String], target: &[String], values: Option<&[Value]>, hour: bool) -> Vec<Value> {
    let sv = normalize_number_series(values);
    if src_x.is_empty() && sv.len() == target.len() { return sv.into_iter().map(n).collect(); }
    let mut map = std::collections::HashMap::new();
    for (i, t) in src_x.iter().enumerate() { map.insert(norm_axis(t, hour), sv.get(i).copied().unwrap_or(0.0)); }
    target.iter().enumerate().map(|(i, t)| n(map.get(&norm_axis(t, hour)).copied().unwrap_or(if src_x.is_empty() { sv.get(i).copied().unwrap_or(0.0) } else { 0.0 }))).collect()
}
fn al(src_x: &[String], target: &[String], v: Option<&Value>, hour: bool) -> Value { Value::Array(align(src_x, target, v.and_then(Value::as_array).map(Vec::as_slice), hour)) }

// ---------- legacy monitor -> UsageStatsSnapshot ----------
pub fn build_usage_stats_snapshot_from_monitor(request: &Value, model: &Value, tool: &Value, now_ms: i64) -> Value {
    let x_time = strs(model.get("x_time"));
    let tokens = arr(model.get("tokensUsage"));
    let calls = arr(model.get("modelCallCount"));
    let daily: Vec<(Value, f64)> = x_time.iter().enumerate().map(|(i, date)| {
        let t = num_or(tokens.get(i), 0.0);
        let m = num_or(calls.get(i), 0.0);
        (json!({"date": date, "label": date, "totalCharacters": n(t * ESTIMATED_TOKEN_CHAR_DIVISOR), "totalEstimatedTokens": n(t), "sessionCount": if m > 0.0 { 1 } else { 0 }, "messageCount": n(m), "activityScore": n(t)}), t)
    }).collect();
    let total_tokens = num_or(model.pointer("/totalUsage/totalTokensUsage"), 0.0);
    let total_calls = num_or(model.pointer("/totalUsage/totalModelCallCount"), 0.0);
    let active = daily.iter().filter(|d| d.1 > 0.0).count();
    let most_active = daily.iter().fold(None::<&(Value, f64)>, |best, d| match best { Some(b) if d.1 <= b.1 => Some(b), _ => Some(d) }).map(|d| d.0.clone());
    let first = daily.iter().find(|d| d.1 > 0.0).map(|d| d.0["date"].clone());
    let last = daily.iter().rev().find(|d| d.1 > 0.0).map(|d| d.0["date"].clone());
    let summary_list = model.pointer("/totalUsage/modelSummaryList").filter(|v| !v.is_null()).or_else(|| model.get("modelSummaryList").filter(|v| !v.is_null()));
    let mut models: Vec<(f64, Value)> = arr(summary_list).iter().filter(|e| e.get("modelName").and_then(Value::as_str).map(|s| !s.is_empty()).unwrap_or(false)).map(|e| {
        let t = num_or(e.get("totalTokens"), 0.0);
        (t, json!({"modelId": e["modelName"], "totalCharacters": n(t * ESTIMATED_TOKEN_CHAR_DIVISOR), "totalEstimatedTokens": n(t),
            "inputCharacters": 0, "inputEstimatedTokens": 0, "outputCharacters": 0, "outputEstimatedTokens": 0, "sessionCount": 0, "messageCount": 0,
            "share": if total_tokens > 0.0 { t / total_tokens } else { 0.0 }}))
    }).collect();
    models.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let favorite = models.first().map(|(_, m)| json!({"modelId": m["modelId"], "totalCharacters": m["totalCharacters"], "totalEstimatedTokens": m["totalEstimatedTokens"], "share": m["share"]}));
    let max_score = daily.iter().fold(0.0f64, |m, d| if d.1 > m { d.1 } else { m });
    json!({
        "range": request.get("range").cloned().unwrap_or(Value::Null),
        "generatedAt": now_ms,
        "timeZone": request.get("timeZone").filter(|t| !t.is_null()).cloned().unwrap_or(json!("UTC")),
        "estimatedTokenCharDivisor": 3,
        "summary": {
            "totalSessions": n(total_calls), "totalCharacters": n(total_tokens * ESTIMATED_TOKEN_CHAR_DIVISOR), "totalEstimatedTokens": n(total_tokens),
            "totalMessages": n(total_calls), "activeDays": active, "mostActiveDay": most_active, "favoriteModel": favorite,
            "longestSessionMs": 0, "longestStreakDays": 0, "currentStreakDays": 0,
            "firstActivityDate": first.clone().unwrap_or(Value::Null), "lastActivityDate": last.clone().unwrap_or(Value::Null), "peakHour": null,
        },
        "daily": daily.into_iter().map(|d| d.0).collect::<Vec<_>>(),
        "heatmap": {"startDate": first.unwrap_or(Value::Null), "endDate": last.unwrap_or(Value::Null), "maxActivityScore": n(max_score), "weeks": [], "monthLabels": []},
        "models": models.into_iter().map(|m| m.1).collect::<Vec<_>>(),
        "source": "bigmodel-monitor",
        "tools": build_tool_usages(tool),
    })
}

fn build_tool_usages(t: &Value) -> Value {
    let defs = [("network-search", "联网搜索 MCP", "networkSearchCount", "totalNetworkSearchCount"), ("web-reader", "网页读取 MCP", "webReadMcpCount", "totalWebReadMcpCount"), ("zread", "开源仓库 MCP", "zreadMcpCount", "totalZreadMcpCount")];
    let mut out: Vec<Value> = defs.iter().map(|(code, name, dk, tk)| {
        let daily: Vec<Value> = arr(t.get(*dk)).to_vec();
        let total = t.pointer(&format!("/totalUsage/{tk}")).and_then(Value::as_f64).unwrap_or_else(|| daily.iter().map(|v| v.as_f64().unwrap_or(0.0)).sum());
        json!({"toolCode": code, "displayName": name, "totalCalls": n(total), "dailyCalls": daily})
    }).collect();
    let s = num_or(t.pointer("/totalUsage/totalSearchMcpCount"), 0.0);
    if s > 0.0 { out.push(json!({"toolCode": "search-mcp", "displayName": "Search MCP", "totalCalls": n(s), "dailyCalls": []})); }
    Value::Array(out)
}

// ---------- coding plan ----------
fn is_breakdown(item: &Value) -> bool {
    if let Some(c) = tstr(item.get("modelCode")) { if BREAKDOWN_CODES.contains(&c.as_str()) { return true; } }
    matches!(tstr(item.get("modelName")).map(|s| s.to_lowercase()).as_deref(), Some("缓存") | Some("未缓存") | Some("输出"))
}

fn token_series(item: &Value) -> Vec<Value> {
    pick_first_nonempty(&[own(item.get("totalTokensUsage")), own(item.get("tokensUsage")),
        sum_series(&[item.get("cachedInputTokensUsage"), item.get("uncachedInputTokensUsage"), item.get("outputTokensUsage")])]).unwrap_or_default()
}
fn credit_series(item: &Value) -> Vec<Value> {
    pick_first_nonempty(&[own(item.get("totalCreditsUsage")),
        sum_series(&[item.get("cachedInputCreditsUsage"), item.get("uncachedInputCreditsUsage"), item.get("outputCreditsUsage")])]).unwrap_or_default()
}

fn normalize_model_data_list(p: &Value, x: &[String], hour: bool) -> Vec<Value> {
    let sx = strs(p.get("x_time"));
    let mut v: Vec<(f64, Value)> = arr(p.get("modelDataList")).iter().enumerate().filter(|(_, i)| tstr(i.get("modelName")).is_some()).map(|(idx, i)| {
        (sort_order(i, idx), json!({"modelName": tstr(i.get("modelName")), "sortOrder": n(sort_order(i, idx)), "tokensUsage": al(&sx, x, i.get("tokensUsage"), hour), "totalTokens": n(num_or(i.get("totalTokens"), 0.0))}))
    }).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}

fn normalize_credit_model_data_list(p: &Value, x: &[String], hour: bool) -> Vec<Value> {
    let sx = strs(p.get("xTime"));
    let mut v: Vec<(f64, Value)> = arr(p.get("modelDataList")).iter().filter(|i| tstr(i.get("modelName")).is_some() || tstr(i.get("modelCode")).is_some())
        .filter(|i| !is_breakdown(i)).enumerate().map(|(idx, i)| {
            let ts = token_series(i);
            let cs = credit_series(i);
            let name = tstr(i.get("modelName")).or(tstr(i.get("modelCode"))).unwrap_or("unknown".into());
            let so = sort_order(i, idx);
            (so, json!({
                "modelName": name, "sortOrder": n(so),
                "tokensUsage": Value::Array(align(&sx, x, Some(&ts), hour)), "creditsUsage": Value::Array(align(&sx, x, Some(&cs), hour)),
                "cachedInputTokensUsage": al(&sx, x, i.get("cachedInputTokensUsage"), hour),
                "uncachedInputTokensUsage": al(&sx, x, i.get("uncachedInputTokensUsage"), hour),
                "outputTokensUsage": al(&sx, x, i.get("outputTokensUsage"), hour),
                "cachedInputCreditsUsage": al(&sx, x, i.get("cachedInputCreditsUsage"), hour),
                "uncachedInputCreditsUsage": al(&sx, x, i.get("uncachedInputCreditsUsage"), hour),
                "outputCreditsUsage": al(&sx, x, i.get("outputCreditsUsage"), hour),
                "totalTokens": n(fnum(i.get("totalTokens")).unwrap_or_else(|| sum_numbers(&ts))),
                "totalCredits": n(fnum(i.get("totalCredits")).unwrap_or_else(|| sum_numbers(&cs))),
            }))
        }).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}

fn sum_credit_model_tokens(p: &Value) -> f64 {
    let items = arr(p.get("modelDataList"));
    let has_real = items.iter().any(|i| !is_breakdown(i));
    items.iter().filter(|i| !has_real || !is_breakdown(i)).map(|i| match fnum(i.get("totalTokens")) { Some(t) => t, None => sum_numbers(&token_series(i)) }).sum()
}

fn hour_granularity(x: &[String]) -> bool {
    x.iter().any(|v| { let b = v.as_bytes(); (0..b.len()).any(|i| b.get(i).map(u8::is_ascii_digit) == Some(true) && b.get(i + 1).map(u8::is_ascii_digit) == Some(true) && b.get(i + 2) == Some(&b':') && b.get(i + 3).map(u8::is_ascii_digit) == Some(true) && b.get(i + 4).map(u8::is_ascii_digit) == Some(true)) })
}

fn normalize_model_summary_list(p: &Value) -> Vec<Value> {
    let l = p.get("modelSummaryList").filter(|v| !v.is_null()).or_else(|| p.pointer("/totalUsage/modelSummaryList"));
    let mut v: Vec<(f64, Value)> = arr(l).iter().enumerate().filter(|(_, i)| tstr(i.get("modelName")).is_some()).map(|(idx, i)| (sort_order(i, idx), json!({"modelName": tstr(i.get("modelName")), "totalTokens": n(num_or(i.get("totalTokens"), 0.0)), "sortOrder": n(sort_order(i, idx))}))).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}
fn normalize_credit_model_summary_list(p: &Value) -> Vec<Value> {
    let x = strs(p.get("xTime"));
    normalize_credit_model_data_list(p, &x, hour_granularity(&x)).into_iter().map(|i| json!({"modelName": i["modelName"], "totalTokens": i["totalTokens"], "totalCredits": i["totalCredits"], "sortOrder": i["sortOrder"]})).collect()
}

fn normalize_tool_data_list(p: &Value, x: &[String], hour: bool) -> Vec<Value> {
    let sx = strs(p.get("x_time"));
    let mut v: Vec<(f64, Value)> = arr(p.get("toolDataList")).iter().enumerate().filter(|(_, i)| tstr(i.get("toolCode")).is_some() || tstr(i.get("toolName")).is_some()).map(|(idx, i)| {
        let (c, nme) = (tstr(i.get("toolCode")), tstr(i.get("toolName")));
        (sort_order(i, idx), json!({"toolCode": c.clone().or(nme.clone()).unwrap_or("unknown".into()), "toolName": nme.or(c).unwrap_or("Unknown".into()), "sortOrder": n(sort_order(i, idx)), "usageCount": al(&sx, x, i.get("usageCount"), hour), "totalUsageCount": n(num_or(i.get("totalUsageCount"), 0.0))}))
    }).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}
fn normalize_credit_tool_data_list(p: &Value, x: &[String], hour: bool) -> Vec<Value> {
    let sx = strs(p.get("xTime"));
    let mut v: Vec<(f64, Value)> = arr(p.get("mcpDataList")).iter().enumerate().filter(|(_, i)| ["mcpCode", "mcpName", "toolCode", "toolName"].iter().any(|k| tstr(i.get(*k)).is_some())).map(|(idx, i)| {
        let usage = pick_first_nonempty(&[own(i.get("mcpCallCount")), own(i.get("usageCount"))]).unwrap_or_default();
        let credits = arr(i.get("creditsUsage")).to_vec();
        let code = tstr(i.get("mcpCode")).or(tstr(i.get("toolCode"))).or(tstr(i.get("mcpName"))).unwrap_or("unknown".into());
        let name = tstr(i.get("mcpName")).or(tstr(i.get("toolName"))).or(tstr(i.get("mcpCode"))).unwrap_or(code.clone());
        (sort_order(i, idx), json!({"toolCode": code, "toolName": name, "sortOrder": n(sort_order(i, idx)),
            "usageCount": Value::Array(align(&sx, x, Some(&usage), hour)), "creditsUsage": Value::Array(align(&sx, x, Some(&credits), hour)),
            "totalUsageCount": n(fnum(i.get("totalUsageCount")).unwrap_or_else(|| sum_numbers(&usage))), "totalCredits": n(fnum(i.get("totalCredits")).unwrap_or_else(|| sum_numbers(&credits)))}))
    }).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}
fn normalize_tool_summary_list(p: &Value) -> Vec<Value> {
    let l = p.get("toolSummaryList").filter(|v| !v.is_null()).or_else(|| p.pointer("/totalUsage/toolSummaryList"));
    let mut v: Vec<(f64, Value)> = arr(l).iter().enumerate().filter(|(_, i)| tstr(i.get("toolCode")).is_some() || tstr(i.get("toolName")).is_some()).map(|(idx, i)| {
        let (c, nme) = (tstr(i.get("toolCode")), tstr(i.get("toolName")));
        (sort_order(i, idx), json!({"toolCode": c.clone().or(nme.clone()).unwrap_or("unknown".into()), "toolName": nme.or(c).unwrap_or("Unknown".into()), "totalUsageCount": n(num_or(i.get("totalUsageCount"), 0.0)), "sortOrder": n(sort_order(i, idx))}))
    }).collect();
    sort_by_order(&mut v);
    v.into_iter().map(|x| x.1).collect()
}
fn normalize_credit_tool_summary_list(p: &Value) -> Vec<Value> {
    let x = strs(p.get("xTime"));
    normalize_credit_tool_data_list(p, &x, hour_granularity(&x)).into_iter().map(|i| json!({"toolCode": i["toolCode"], "toolName": i["toolName"], "totalUsageCount": i["totalUsageCount"], "totalCredits": i["totalCredits"], "sortOrder": i["sortOrder"]})).collect()
}

// ---- heatmap (week starts Sunday) ----
fn level_for(v: f64, max: f64) -> i64 { if v <= 0.0 || max <= 0.0 { 0 } else { ((v / max * 4.0).ceil() as i64).clamp(1, 4) } }
fn heatmap(series: &[Value]) -> Value {
    use crate::usage_quota::{date_key, days_from_civil};
    let mut cells: Vec<(String, f64, f64, f64)> = series.iter().filter_map(|i| {
        let d = i.get("date").and_then(Value::as_str).map(str::trim).unwrap_or("");
        let b = d.as_bytes();
        if !(b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(k, c)| k == 4 || k == 7 || c.is_ascii_digit())) { return None; }
        Some((d.to_string(), fnum(i.get("totalTokens")).unwrap_or(0.0), fnum(i.get("modelCallCount")).unwrap_or(0.0), fnum(i.get("mcpCalls")).unwrap_or(0.0)))
    }).collect();
    cells.sort_by(|a, b| a.0.cmp(&b.0));
    let max = cells.iter().fold(0.0f64, |m, c| m.max(c.1));
    let day_index = |d: &str| { let p: Vec<i64> = d.split('-').map(|x| x.parse().unwrap_or(0)).collect(); days_from_civil(p[0], p[1], p[2]) };
    let mut starts: Vec<i64> = vec![];
    for c in &cells {
        let di = day_index(&c.0);
        let dow = (di + 4).rem_euclid(7); // 1970-01-01 was Thursday; Sunday = 0
        let ws = di - dow;
        if !starts.contains(&ws) { starts.push(ws); }
    }
    starts.sort();
    let weeks: Vec<Value> = starts.iter().enumerate().map(|(wi, ws)| {
        let days: Vec<Value> = (0..7).map(|k| {
            let d = date_key(ws + k);
            cells.iter().find(|c| c.0 == d).map(|c| json!({"date": c.0, "totalTokens": n(c.1), "turnCount": n(c.2), "toolCallCount": n(c.3), "level": level_for(c.1, max)})).unwrap_or(Value::Null)
        }).collect();
        json!({"weekIndex": wi, "days": days})
    }).collect();
    json!({"startDate": cells.first().map(|c| c.0.clone()), "endDate": cells.last().map(|c| c.0.clone()), "maxTokens": n(max), "weeks": weeks})
}

fn detail_summary(s: Option<&Value>) -> Value {
    let g = |k: &str, f: &str| fnum(s.and_then(|s| s.get(k)).and_then(|m| m.get(f)));
    let on = |x: Option<f64>| x.map(n).unwrap_or(Value::Null);
    json!({"cacheHitRate": on(g("cacheHitRate", "value")), "cacheHitRateTrend": on(g("cacheHitRate", "trend")),
        "totalCredits": n(g("totalCredits", "value").unwrap_or(0.0)), "totalCreditsTrend": on(g("totalCredits", "trend")),
        "averageDailyCredits": n(g("averageDailyCredits", "value").unwrap_or(0.0)), "averageDailyCreditsTrend": on(g("averageDailyCredits", "trend"))})
}

pub struct CodingPlanParams<'a> {
    pub request: &'a Value,
    pub provider: &'a Value,
    pub quota: Option<&'a Value>,
    pub granularity: &'a str,
    pub x_time: &'a [String],
    pub activity: Option<&'a Value>,
    pub model_detail: Option<&'a Value>,
    pub tool_detail: Option<&'a Value>,
    pub health: Option<&'a Value>,
    pub start_date_key: &'a str,
    pub end_date_key: &'a str,
    pub model_data: Option<&'a Value>,
    pub tool_data: Option<&'a Value>,
    pub now_ms: i64,
}

pub fn build_coding_plan_usage_snapshot_from_monitor(p: &CodingPlanParams) -> Value {
    let empty = json!({});
    let hour = p.granularity == "hour";
    let model_usage = p.model_detail.and_then(|d| d.get("modelUsage")).filter(|v| !v.is_null());
    let tool_usage = p.tool_detail.and_then(|d| d.get("mcpUsage")).filter(|v| !v.is_null());
    let md = p.model_data.unwrap_or(&empty);
    let td = p.tool_data.unwrap_or(&empty);
    let model_summary = model_usage.map(normalize_credit_model_summary_list).unwrap_or_else(|| normalize_model_summary_list(md));
    let tool_summary = tool_usage.map(normalize_credit_tool_summary_list).unwrap_or_else(|| normalize_tool_summary_list(td));
    let model_list = model_usage.map(|m| normalize_credit_model_data_list(m, p.x_time, hour)).unwrap_or_else(|| normalize_model_data_list(md, p.x_time, hour));
    let tool_list = tool_usage.map(|m| normalize_credit_tool_data_list(m, p.x_time, hour)).unwrap_or_else(|| normalize_tool_data_list(td, p.x_time, hour));
    let total_tokens = model_usage.map(sum_credit_model_tokens).unwrap_or_else(|| num_or(md.pointer("/totalUsage/totalTokensUsage"), 0.0));
    let act = p.activity;
    let g = |k: &str| fnum(act.and_then(|a| a.pointer(&format!("/summary/{k}")))).unwrap_or(0.0);
    let total_calls = model_usage.map(|m| arr(m.get("modelDataList")).len() as f64).unwrap_or_else(|| num_or(md.pointer("/totalUsage/totalModelCallCount"), 0.0));
    let h = p.health;
    let hx = h.and_then(|h| h.get("x_time").filter(|v| !v.is_null()).or_else(|| h.get("xTime"))).cloned().unwrap_or(json!([]));
    let series = |k: &str| Value::Array(normalize_number_series(h.and_then(|h| h.get(k)).and_then(Value::as_array).map(Vec::as_slice)).into_iter().map(n).collect());
    json!({
        "range": p.request.get("range").cloned().unwrap_or(Value::Null),
        "rangeStartDate": p.start_date_key, "rangeEndDate": p.end_date_key,
        "generatedAt": p.now_ms, "sourceProvider": p.provider, "quota": p.quota,
        "activity": {
            "summary": {
                "totalTokens": n(g("totalTokens")), "peakDailyTokens": n(g("peakDailyTokens")),
                "peakDailyTokensDate": tstr(act.and_then(|a| a.pointer("/summary/peakDailyTokensDate"))),
                "totalUsageDurationMs": n(g("totalUsageDurationMs")), "currentStreakDays": n(g("currentStreakDays")), "longestStreakDays": n(g("longestStreakDays")),
                "favoriteModelName": model_summary.first().map(|m| m["modelName"].clone()).unwrap_or(Value::Null),
            },
            "heatmap": heatmap(arr(act.and_then(|a| a.get("series")))),
        },
        "detail": {"model": detail_summary(p.model_detail.and_then(|d| d.get("summary"))), "tool": detail_summary(p.tool_detail.and_then(|d| d.get("summary")))},
        "modelUsage": {"xTime": p.x_time, "granularity": p.granularity, "totalModelCallCount": n(total_calls), "totalTokensUsage": n(total_tokens), "modelDataList": model_list, "modelSummaryList": model_summary},
        "toolUsage": {"xTime": p.x_time, "granularity": p.granularity, "toolDataList": tool_list, "toolSummaryList": tool_summary},
        "health": {"xTime": hx, "proMaxDecodeSpeed": series("proMaxDecodeSpeed"), "liteDecodeSpeed": series("liteDecodeSpeed")},
    })
}

