//! `remote-projects` channel over `reev_services::remote_projects` (FnChannel adapter).
//!
//! Committed mutations emit the assembly-level `state:projects` broadcast so subscribed clients
//! re-read the directory; unchanged refreshes consume their CAS version without broadcasting.
use crate::services::ServiceRegistry;
use crate::services_backend::FnChannel;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// One registration line for the bootstrap: remote-projects over the shared project-storage
/// database (same `tasks-index.sqlite` as the `project` channel).
pub fn register_remote_projects(r: &mut ServiceRegistry, data_dir: &Path) {
    let db = reev_services::paths::app_config_dir(data_dir).join("tasks-index.sqlite");
    let svc = Arc::new(
        reev_services::remote_projects::RemoteProjectsService::open(&db, true)
            .expect("remote-projects service"),
    );
    r.register(Arc::new(FnChannel::new(
        reev_services::remote_projects::CHANNEL,
        reev_services::remote_projects::COMMANDS,
        Box::new(move |c, a, emit| {
            svc.call(c, a, &|| {
                emit("broadcast", "onMessage", json!({"channel": "state:projects", "payload": {}}));
            })
        }),
    )));
}

const HIGHSPEED_MOCK_SCENARIOS: &[&str] = &[
    "hit-fast",
    "miss",
    "hit-after-timeout",
    "hit-invalid-model",
    "hit-queue-edit",
    "existing-foreign-task-card",
    "expired-card",
];

/// One registration line for the bootstrap: highspeed-card over the Coding Plan gateway.
///
/// Auth resolves from the shared credential store (zcode JWT + `oauth:<family>:access_token`),
/// mirroring node.ts; TEAM identity headers and the provider-runtime model catalog are not
/// resolved in the hub, so draws go out PERSONAL with the TS option-default gates.
/// ZCODE_HIGHSPEED_MOCK_SCENARIO selects the mock transport, like node.ts.
pub fn register_highspeed(
    r: &mut ServiceRegistry,
    credentials: Arc<reev_services::credential::CredentialService>,
    env: HashMap<String, String>,
) {
    use reev_services::highspeed as hs;
    let scenario = env
        .get("ZCODE_HIGHSPEED_MOCK_SCENARIO")
        .filter(|s| HIGHSPEED_MOCK_SCENARIOS.contains(&s.as_str()))
        .cloned();
    let load_jwt = {
        let credentials = credentials.clone();
        move || {
            credentials
                .load("zcodejwttoken")
                .ok()
                .flatten()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        }
    };
    let load_plan = {
        let credentials = credentials.clone();
        move || {
            for family in ["zai", "bigmodel"] {
                if let Ok(Some(token)) = credentials.load(&format!("oauth:{family}:access_token")) {
                    let token = token.trim().to_string();
                    if !token.is_empty() {
                        return Some((family.to_string(), token));
                    }
                }
            }
            None
        }
    };
    let resolve_auth = {
        let load_jwt = load_jwt.clone();
        let load_plan = load_plan.clone();
        move || {
            let zcode_jwt =
                load_jwt().ok_or_else(|| reev_services::ServiceError::Invalid("highspeed request requires zcode jwt".into()))?;
            let (family, plan) = load_plan()
                .ok_or_else(|| reev_services::ServiceError::Invalid("highspeed request requires Coding Plan jwt".into()))?;
            Ok(hs::InferenceAuth {
                zcode_jwt,
                family,
                coding_plan_authorization: plan,
                target_type: "PERSONAL".into(),
                organization_id: None,
                project_id: None,
            })
        }
    };
    let transport: Arc<dyn hs::HighspeedTransport> = match &scenario {
        Some(s) => Arc::new(hs::MockTransport::new(s)),
        None => {
            let origin = reev_services::oauth_providers::zcode_origin(&env).expect("zcode origin");
            let draw_headers = {
                let resolve_auth = resolve_auth.clone();
                Box::new(move || hs::build_coding_plan_auth_headers(&resolve_auth()?))
                    as hs::HeaderResolver
            };
            let healthy_headers = Box::new(move || {
                let jwt = load_jwt()
                    .ok_or_else(|| reev_services::ServiceError::Invalid("highspeed request requires zcode jwt".into()))?;
                let bearer = if jwt.to_ascii_lowercase().starts_with("bearer ") { jwt } else { format!("Bearer {jwt}") };
                Ok(vec![("Authorization".to_string(), bearer)])
            }) as hs::HeaderResolver;
            Arc::new(hs::HttpTransport::new(
                Arc::new(reev_services::http_ureq::UreqClient::default()),
                format!("{origin}/api/v1/highspeed/draw"),
                format!("{origin}/api/v1/highspeed/"),
                draw_headers,
                healthy_headers,
            ))
        }
    };
    let mock = scenario.is_some();
    let svc = Arc::new(hs::HighspeedCardService::new(hs::HighspeedOptions {
        transport,
        inference_mode: match scenario.as_deref() {
            Some("hit-invalid-model") | Some("hit-queue-edit") | None => hs::InferenceMode::Highspeed,
            _ => hs::InferenceMode::SessionDefault,
        },
        resolve_inference_auth: Box::new(resolve_auth),
        resolve_coding_plan_supported: Box::new(move || Ok(mock || load_plan().is_some())),
        resolve_model_covered: Box::new(|_, _| Ok(true)),
        ..Default::default()
    }));
    r.register(Arc::new(FnChannel::new(
        hs::CHANNEL,
        hs::COMMANDS,
        Box::new(move |c, a, _| svc.call(c, a)),
    )));
}
