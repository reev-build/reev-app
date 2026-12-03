use reev_agent_tools::ports::AutomationPort;
use reev_hub::ports_glue::SchedulerAutomationPort;
use serde_json::json;
use std::sync::Arc;

fn port(dir: &std::path::Path) -> SchedulerAutomationPort {
    SchedulerAutomationPort::new(dir.to_path_buf(), "/ws".into(), Arc::new(|| 1_700_000_000_000), Arc::new(|| Ok(120)))
}

#[test]
fn cron_create_list_update_delete() {
    let d = std::env::temp_dir().join(format!("pg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let p = port(&d);
    let a = p.create(json!({"title": "water", "prompt": "drink", "cron": "*/20 * * * *", "recurring": true}), "s1", Some("zai/glm-5".into())).unwrap();
    let id = a["automationId"].as_str().unwrap().to_string();
    assert_eq!((a["recurring"].clone(), a["lifecycleStatus"].clone(), a["cronExpr"].clone()), (json!(true), json!("active"), json!("*/20 * * * *")));
    assert!(a["nextRunAt"].as_i64().unwrap() > 1_700_000_000_000);
    // one-shot via delay
    let o = p.create(json!({"title": "later", "prompt": "x", "delayMinutes": 8, "recurring": false}), "s1", None).unwrap();
    assert_eq!((o["recurring"].clone(), o["maxRuns"].clone(), o["nextRunAt"].clone()), (json!(false), json!(1), json!(1_700_000_000_000i64 + 480_000)));
    // interval carrier
    let w = p.create(json!({"title": "w", "prompt": "x", "cron": "0 9 * * 1", "intervalUnit": "weekly", "interval": 2}), "s1", None).unwrap();
    assert!(w["scheduleRule"].is_object());
    assert_eq!(p.list().unwrap().len(), 3);
    // unsupported finite count is refused, bad cron refused
    assert!(p.create(json!({"title": "t", "prompt": "x", "cron": "0 9 * * *", "recurring": false, "maxRuns": 3}), "s", None).is_err());
    assert!(p.create(json!({"title": "t", "prompt": "x", "cron": "nope"}), "s", None).is_err());
    // update keeps id
    let u = p.update(json!({"id": id, "title": "water 6", "cron": "*/6 * * * *"})).unwrap();
    assert_eq!((u["automationId"].clone(), u["title"].clone(), u["cronExpr"].clone()), (json!(id), json!("water 6"), json!("*/6 * * * *")));
    assert!(p.update(json!({"id": "missing", "title": "x"})).is_err());
    // other workspace is invisible
    let other = SchedulerAutomationPort::new(d.clone(), "/other".into(), Arc::new(|| 1), Arc::new(|| Ok(0)));
    assert!(other.list().unwrap().is_empty());
    assert!(!other.delete(&id).unwrap());
    assert!(p.delete(&id).unwrap());
    assert!(!p.delete(&id).unwrap());
    let _ = std::fs::remove_dir_all(&d);
}
