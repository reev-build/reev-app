//! JSON routes the TS web UI calls over plain HTTP on the hub port (`HttpOptions::api`):
//! * `POST /api/v1/model-provider/models`, `POST /api/v1/model-provider/test-model` -> `reev_agent_models::discovery`.
//! * `GET/PUT /api/v1/db-profile`, `POST /api/v1/db-profile/test` -> the `db-profile` service
//!   (`reev_services::db_profile::DbProfileService`), not a second implementation.
//!
//! db-profile response shapes follow what `DatabaseProfileSection.tsx` reads: PUT answers `{ok:true, ...bundle}` or
//! 400 `{ok:false, error}` (the UI checks `ok`), POST test answers the service result as is (always 200).
use reev_services::execution_profile::ExecutionProfileService;
use reev_services::rpc::Services;
use reev_services::ServiceError;
use serde_json::{json, Value};
use std::sync::Arc;

fn bundle_ok(mut b: Value) -> Value {
    if let Some(o) = b.as_object_mut() { o.insert("ok".into(), json!(true)); }
    b
}
fn err(e: ServiceError) -> (u16, Value) { (400, json!({"ok": false, "error": e.to_string()})) }

pub fn db_profile_route(services: &Services, method: &str, path: &str, body: &[u8]) -> Option<(u16, Value)> {
    let svc = &services.db_profile;
    let parse = || serde_json::from_slice::<Value>(body);
    Some(match (path, method) {
        ("/api/v1/db-profile", "GET") => (200, svc.bundle()),
        ("/api/v1/db-profile", "PUT") => {
            let Ok(v) = parse() else { return Some((400, json!({"error": "invalid JSON body"}))) };
            if !v.is_object() { return Some((400, json!({"error": "body must be an object"}))) }
            let r = if v.get("clear") == Some(&json!(true)) { svc.dispatch("clear", &[]) } else { svc.dispatch("save", &[v]) };
            match r { Ok(b) => (200, bundle_ok(b)), Err(e) => err(e) }
        }
        ("/api/v1/db-profile/test", "POST") => {
            // a missing or malformed body is "no overrides", like the reference route
            let v = parse().ok().filter(|v| v.is_object());
            match svc.dispatch("test", &v.into_iter().collect::<Vec<_>>()) {
                Ok(r) => (200, r),
                Err(e) => (200, json!({"ok": false, "latencyMs": null, "serverVersion": null, "error": e.to_string()})),
            }
        }
        ("/api/v1/db-profile" | "/api/v1/db-profile/test", _) => (405, json!({"error": "method not allowed"})),
        _ => return None,
    })
}

/// `GET/PUT /api/v1/execution-profile`, `POST /api/v1/execution-profile/test`.
///
/// The reference's section also calls `POST /execution-profile/connect` (it starts an SSH mux
/// daemon). This build has no SSH client, so that route answers 501 with the reason instead of a
/// 404: the UI can then say "not in this build" rather than looking broken.
pub fn execution_profile_route(svc: &ExecutionProfileService, method: &str, path: &str, body: &[u8]) -> Option<(u16, Value)> {
    Some(match (path, method) {
        ("/api/v1/execution-profile", "GET") => (200, svc.bundle()),
        ("/api/v1/execution-profile", "PUT") => {
            let Ok(v) = serde_json::from_slice::<Value>(body) else {
                return Some((400, json!({"ok": false, "error": "invalid JSON body"})));
            };
            if !v.is_object() {
                return Some((400, json!({"ok": false, "error": "body must be an object"})));
            }
            match svc.save(&v) {
                Ok(b) => (200, b),
                Err(e) => (400, json!({"ok": false, "error": e.to_string()})),
            }
        }
        ("/api/v1/execution-profile/test", "POST") => {
            let v = serde_json::from_slice::<Value>(body).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
            (200, svc.test(&v))
        }
        ("/api/v1/execution-profile/connect", "POST") => (
            501,
            json!({"connected": false, "state": "unreachable", "latencyMs": 0,
                   "detail": "this build has no SSH client - Local and Local Debian run without one"}),
        ),
        ("/api/v1/execution-profile" | "/api/v1/execution-profile/test" | "/api/v1/execution-profile/connect", _) => {
            (405, json!({"error": "method not allowed"}))
        }
        _ => return None,
    })
}

/// The hook installed on the hub's `HttpOptions::api`.
pub fn api_handler(
    services: Arc<Services>,
    exec: Arc<ExecutionProfileService>,
) -> Arc<dyn Fn(&str, &str, &[u8]) -> Option<(u16, Value)> + Send + Sync> {
    Arc::new(move |method, path, body| {
        reev_agent_models::discovery::handle(method, path, body, &reev_agent_models::discovery::UreqDiscovery)
            .or_else(|| db_profile_route(&services, method, path, body))
            .or_else(|| execution_profile_route(&exec, method, path, body))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn svc() -> (Arc<Services>, std::path::PathBuf) {
        let d = std::env::temp_dir().join(format!("reev-http-api-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        (Arc::new(Services::open(&d, reev_services::cipher::Cipher::from_secret("s"), vec![])), d)
    }
    fn call(h: &dyn Fn(&str, &str, &[u8]) -> Option<(u16, Value)>, m: &str, p: &str, b: &str) -> (u16, Value) { h(m, p, b.as_bytes()).unwrap() }

    #[test]
    fn db_profile_routes_map_to_the_service() {
        let (s, d) = svc();
        let exec = Arc::new(ExecutionProfileService::new(reev_services::execution_profile::ExecPaths {
            data_root: d.clone(),
            files_dir: d.clone(),
            native_dir: d.join("native"),
        }));
        let h = api_handler(s, exec);
        let (c, v) = call(&*h, "GET", "/api/v1/db-profile", "");
        assert_eq!((c, v["profile"].clone(), v["availability"]["available"].clone()), (200, Value::Null, json!(false)));
        let put = json!({"engine":"mssql","host":"db.example","port":1433,"username":"sa","database":"D","encrypt":true,"systemPrompt":"p","password":"s3cret"});
        let (c, v) = call(&*h, "PUT", "/api/v1/db-profile", &put.to_string());
        assert_eq!((c, v["ok"].clone(), v["profile"]["host"].clone()), (200, json!(true), json!("db.example")), "{v}");
        assert!(!v.to_string().contains("s3cret"), "secret never echoed");
        let (c, v) = call(&*h, "GET", "/api/v1/db-profile", "");
        assert_eq!((c, v["availability"]["available"].clone(), v["systemPrompt"].clone()), (200, json!(true), json!("p")));
        // loud rejection from the service becomes {ok:false,error}
        let (c, v) = call(&*h, "PUT", "/api/v1/db-profile", r#"{"engine":"mssql","hots":"x"}"#);
        assert_eq!((c, v["ok"].clone()), (400, json!(false)));
        assert!(v["error"].as_str().unwrap().contains("unknown db-profile key"), "{v}");
        assert_eq!(call(&*h, "PUT", "/api/v1/db-profile", "nope"), (400, json!({"error":"invalid JSON body"})));
        assert_eq!(call(&*h, "PUT", "/api/v1/db-profile", "[]"), (400, json!({"error":"body must be an object"})));
        assert_eq!(call(&*h, "DELETE", "/api/v1/db-profile", "").0, 405);
        // test: always 200 with the result object; unreachable host -> ok:false + error text, recorded as lastTest
        let (c, v) = call(&*h, "POST", "/api/v1/db-profile/test", r#"{"host":"127.0.0.1","port":1}"#);
        assert_eq!((c, v["ok"].clone()), (200, json!(false)), "{v}");
        assert!(v["error"].is_string() && v["latencyMs"].is_null(), "{v}");
        assert_eq!(call(&*h, "GET", "/api/v1/db-profile", "").1["lastTest"]["ok"], false);
        assert_eq!(call(&*h, "POST", "/api/v1/db-profile/test", "garbage").0, 200);
        // clear
        let (c, v) = call(&*h, "PUT", "/api/v1/db-profile", r#"{"clear":true}"#);
        assert_eq!((c, v["ok"].clone(), v["profile"].clone()), (200, json!(true), Value::Null));
        std::fs::remove_dir_all(d).ok();
    }
    #[test]
    fn model_provider_routes_are_reachable_and_unknown_is_none() {
        let (s, d) = svc();
        let exec = Arc::new(ExecutionProfileService::new(reev_services::execution_profile::ExecPaths {
            data_root: d.clone(),
            files_dir: d.clone(),
            native_dir: d.join("native"),
        }));
        let h = api_handler(s, exec);
        assert_eq!(call(&*h, "POST", "/api/v1/model-provider/models", "{}"), (400, json!({"error":"invalid base URL"})));
        assert_eq!(call(&*h, "POST", "/api/v1/model-provider/test-model", r#"{"baseUrl":"https://x.example","apiKey":"k"}"#), (400, json!({"error":"model test input required"})));
        assert!(h("GET", "/api/v1/nope", b"").is_none());
        std::fs::remove_dir_all(d).ok();
    }
}
