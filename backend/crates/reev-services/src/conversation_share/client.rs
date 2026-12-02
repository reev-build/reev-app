//! Share API HTTP client (`conversationShareHttpClient.ts`): one method per
//! endpoint over a transport trait, with uniform auth, request-id correlation,
//! error normalization and contract validation. Synchronous (hub services are
//! sync); the default transport is ureq. Log lines from the original become
//! structured fields on ShareApiError / returned drop-lists (no service
//! logger in the hub; flagged as deviation).

use serde_json::Value;

use crate::conversation_share::api::{self, ContinuationWire, PreviewWire};
use crate::conversation_share::integrity::verify_conversation_share_integrity;
use crate::conversation_share::preview::{narrow_capabilities, Capabilities, CapabilitiesWire};
use crate::conversation_share::rows::ConversationRow;

pub const REQUEST_ID_HEADER_NAME: &str = "x-request-id";
pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
/// confirm 单请求放宽（服务端同步跑安全检查）。
pub const CONFIRM_TIMEOUT_MS: u64 = 120_000;
const UPLOAD_TIMEOUT_BASE_MS: u64 = 30_000;
const UPLOAD_MIN_THROUGHPUT_BYTES_PER_SEC: u64 = 128 * 1024;

/// `computeUploadTimeoutMs`: 30s base + guaranteed 128KB/s uplink, floored at
/// the client default (small files never shrink below it).
pub fn compute_upload_timeout_ms(file_size_bytes: u64, floor_ms: u64) -> u64 {
    floor_ms.max(
        UPLOAD_TIMEOUT_BASE_MS
            + file_size_bytes.div_ceil(UPLOAD_MIN_THROUGHPUT_BYTES_PER_SEC) * 1_000,
    )
}

pub fn join_url(base_url: &str, path: &str) -> String {
    format!("{}/{}", base_url.trim_end_matches('/'), path.trim_start_matches('/'))
}

fn new_request_id() -> String {
    use rand::Rng;
    let mut b = [0u8; 16];
    rand::thread_rng().fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    )
}

#[derive(Debug, Clone)]
pub struct ShareApiError {
    pub kind: &'static str,
    pub message: String,
    pub status: Option<u16>,
    pub code: Option<i64>,
    pub request_id: Option<String>,
    pub client_request_id: Option<String>,
    pub rejection: Option<api::Rejection>,
    pub retry_after_ms: Option<u64>,
}

impl std::fmt::Display for ShareApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind, self.message)
    }
}
impl std::error::Error for ShareApiError {}

type ClientResult<T> = Result<T, ShareApiError>;

pub struct ShareHttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub timeout_ms: u64,
}

pub struct ShareHttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub redirected: bool,
}

impl ShareHttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        let lower = name.to_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| k.to_lowercase() == lower)
            .map(|(_, v)| v.as_str())
    }
}

/// Transport port (TS `ApiClient`).
pub trait ShareHttpTransport: Send + Sync {
    fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String>;
    /// Binary body (artifact downloads). Default goes through `request` (UTF-8 lossy);
    /// transports that can stream bytes should override.
    fn request_bytes(&self, req: &ShareHttpRequest) -> Result<(ShareHttpResponse, Vec<u8>), String> {
        let r = self.request(req)?;
        let bytes = r.body.clone().into_bytes();
        Ok((r, bytes))
    }
}

/// ureq transport: bearer-safe (never logs headers), per-request timeout,
/// redirect detection via final URL comparison.
pub struct UreqTransport {
    pub agent: ureq::Agent,
}

impl Default for UreqTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqTransport {
    pub fn new() -> Self {
        Self { agent: ureq::AgentBuilder::new().redirects(10).build() }
    }
}

impl ShareHttpTransport for UreqTransport {
    fn request_bytes(&self, req: &ShareHttpRequest) -> Result<(ShareHttpResponse, Vec<u8>), String> {
        use std::io::Read;
        let mut call = self
            .agent
            .request(&req.method, &req.url)
            .timeout(std::time::Duration::from_millis(req.timeout_ms));
        for (k, v) in &req.headers {
            call = call.set(k, v);
        }
        let result = match &req.body {
            Some(bytes) => call.send_bytes(bytes),
            None => call.call(),
        };
        match result {
            Ok(resp) => {
                let redirected = resp.get_url() != req.url;
                let status = resp.status();
                let headers: Vec<(String, String)> = resp
                    .headers_names()
                    .into_iter()
                    .filter_map(|n| resp.header(&n).map(|v| (n, v.to_string())))
                    .collect();
                let mut bytes = Vec::new();
                resp.into_reader().read_to_end(&mut bytes).map_err(|e| format!("body read: {e}"))?;
                let body = String::from_utf8_lossy(&bytes).into_owned();
                Ok((ShareHttpResponse { status, headers, body, redirected }, bytes))
            }
            Err(ureq::Error::Status(code, resp)) => {
                let headers: Vec<(String, String)> = resp
                    .headers_names()
                    .into_iter()
                    .filter_map(|n| resp.header(&n).map(|v| (n, v.to_string())))
                    .collect();
                let body = resp.into_string().unwrap_or_default();
                Ok((ShareHttpResponse { status: code, headers, body, redirected: false }, vec![]))
            }
            Err(e) => Err(e.to_string()),
        }
    }
    fn request(&self, req: &ShareHttpRequest) -> Result<ShareHttpResponse, String> {
        let mut call = self
            .agent
            .request(&req.method, &req.url)
            .timeout(std::time::Duration::from_millis(req.timeout_ms));
        for (k, v) in &req.headers {
            call = call.set(k, v);
        }
        let result = match &req.body {
            Some(bytes) => call.send_bytes(bytes),
            None => call.call(),
        };
        match result {
            Ok(resp) => {
                let redirected = resp.get_url() != req.url;
                let status = resp.status();
                let headers: Vec<(String, String)> = resp
                    .headers_names()
                    .into_iter()
                    .filter_map(|n| resp.header(&n).map(|v| (n, v.to_string())))
                    .collect();
                let body = resp.into_string().map_err(|e| format!("body read: {e}"))?;
                Ok(ShareHttpResponse { status, headers, body, redirected })
            }
            Err(ureq::Error::Status(code, resp)) => {
                let headers: Vec<(String, String)> = resp
                    .headers_names()
                    .into_iter()
                    .filter_map(|n| resp.header(&n).map(|v| (n, v.to_string())))
                    .collect();
                let body = resp.into_string().unwrap_or_default();
                Ok(ShareHttpResponse { status: code, headers, body, redirected: false })
            }
            Err(e) => Err(e.to_string()),
        }
    }
}

#[derive(Debug)]
pub struct Preview {
    pub wire: PreviewWire,
    pub rows: Vec<ConversationRow>,
    pub unsupported_row_count: u64,
    pub unsupported_kinds: Vec<String>,
}

#[derive(Debug)]
pub struct Continuation {
    pub wire: ContinuationWire,
    pub rows: Vec<ConversationRow>,
    pub unsupported_row_count: u64,
    pub unsupported_kinds: Vec<String>,
}

pub struct ConversationShareHttpClient<T: ShareHttpTransport> {
    pub transport: T,
    pub base_url: String,
    /// `tokenProvider`: Ok(Some(token)) when signed in.
    pub token_provider: Box<dyn Fn() -> Result<Option<String>, String> + Send + Sync>,
    pub timeout_ms: u64,
    pub confirm_timeout_ms: u64,
}

impl<T: ShareHttpTransport> ConversationShareHttpClient<T> {
    pub fn new(
        transport: T,
        base_url: impl Into<String>,
        token_provider: Box<dyn Fn() -> Result<Option<String>, String> + Send + Sync>,
    ) -> Self {
        Self {
            transport,
            base_url: base_url.into(),
            token_provider,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            confirm_timeout_ms: CONFIRM_TIMEOUT_MS,
        }
    }

    /// Narrowed capabilities plus the dropped values for the caller to log.
    pub fn get_capabilities(
        &self,
    ) -> ClientResult<(Capabilities, Vec<String>, Vec<String>)> {
        let data = self.request_data("/shares/capabilities", "GET", None, None, Auth::Required, None)?;
        let wire: CapabilitiesWire =
            serde_json::from_value(data).map_err(|e| self.invalid_contract(None, None, &e.to_string()))?;
        Ok(narrow_capabilities(&wire))
    }

    pub fn create_preparation(&self, input: &Value) -> ClientResult<api::Preparation> {
        api::validate_outbound_preparation_request(input)
            .map_err(|e| self.invalid_contract(None, None, &e))?;
        let body = serde_json::to_vec(input).map_err(|e| self.invalid_contract(None, None, &e.to_string()))?;
        let data = self.request_data(
            "/shares/preparations",
            "POST",
            Some(body),
            Some(("Content-Type", "application/json")),
            Auth::Required,
            None,
        )?;
        api::parse_preparation_data(&data).map_err(|e| self.invalid_contract(None, None, &e))
    }

    pub fn upload_artifact(
        &self,
        preparation_id: &str,
        descriptor: &Value,
        file: &[u8],
    ) -> ClientResult<api::ArtifactUpload> {
        let parsed = api::validate_outbound_descriptor(descriptor)
            .map_err(|e| self.invalid_contract(None, None, &e))?;
        let boundary = format!("----reevshare{}", new_request_id().replace('-', ""));
        let mut body: Vec<u8> = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"descriptor\"\r\n\r\n{}\r\n",
                serde_json::to_string(descriptor).map_err(|e| self.invalid_contract(None, None, &e.to_string()))?
            )
            .as_bytes(),
        );
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
                parsed.display_name.replace(['\\', '"'], "_")
            )
            .as_bytes(),
        );
        body.extend_from_slice(file);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        let data = self.request_data(
            &format!("/shares/preparations/{}/artifacts", encode_segment(preparation_id)),
            "POST",
            Some(body),
            Some(("Content-Type", Box::leak(format!("multipart/form-data; boundary={boundary}").into_boxed_str()) as &'static str)),
            Auth::Required,
            Some(compute_upload_timeout_ms(file.len() as u64, self.timeout_ms)),
        )?;
        api::parse_upload_data(&data).map_err(|e| self.invalid_contract(None, None, &e))
    }

    pub fn confirm(&self, preparation_id: &str, input: &Value) -> ClientResult<api::ShareRecord> {
        api::validate_outbound_confirm_request(input, crate::conversation_share::content::validate_content_block)
            .map_err(|e| self.invalid_contract(None, None, &e))?;
        let body = serde_json::to_vec(input).map_err(|e| self.invalid_contract(None, None, &e.to_string()))?;
        let data = self.request_data(
            &format!("/shares/preparations/{}/confirm", encode_segment(preparation_id)),
            "POST",
            Some(body),
            Some(("Content-Type", "application/json")),
            Auth::Required,
            Some(self.confirm_timeout_ms),
        )?;
        api::parse_confirm_data(&data).map_err(|e| self.invalid_contract(None, None, &e))
    }

    pub fn get_preview(&self, share_code: &str) -> ClientResult<Preview> {
        let data = self.request_data(
            &format!("/shares/{}/preview", encode_segment(share_code)),
            "GET",
            None,
            None,
            Auth::Optional,
            None,
        )?;
        let wire = api::parse_preview_data(&data).map_err(|e| self.invalid_contract(None, None, &e))?;
        self.assert_supported_schema_version(wire.schema_version)?;
        let decoded = api::decode_conversation_share_rows(&wire.rows);
        Ok(Preview {
            rows: decoded.rows,
            unsupported_row_count: decoded.unsupported_count,
            unsupported_kinds: decoded.unsupported_kinds,
            wire,
        })
    }

    pub fn get_continuation(&self, share_code: &str, input: &Value) -> ClientResult<Continuation> {
        api::validate_outbound_continuation_request(input)
            .map_err(|e| self.invalid_contract(None, None, &e))?;
        let body = serde_json::to_vec(input).map_err(|e| self.invalid_contract(None, None, &e.to_string()))?;
        // public_importable continuation 由 share code + client request id 授权。
        let data = self.request_data(
            &format!("/shares/{}/continuation", encode_segment(share_code)),
            "POST",
            Some(body),
            Some(("Content-Type", "application/json")),
            Auth::Optional,
            None,
        )?;
        let wire = api::parse_continuation_data(&data).map_err(|e| self.invalid_contract(None, None, &e))?;
        self.assert_supported_schema_version(wire.schema_version)?;
        // 完整性对服务端原样发来的值校验，不对解析产物。
        let raw_artifacts = data.get("artifacts").cloned().unwrap_or(Value::Array(vec![]));
        if !verify_conversation_share_integrity(
            &Value::Array(wire.rows.clone()),
            wire.content_blocks.as_ref().map(|b| Value::Array(b.clone())).as_ref(),
            &raw_artifacts,
            &wire.integrity,
        ) {
            return Err(ShareApiError {
                kind: "invalid_contract",
                message: "Conversation share integrity check failed".into(),
                status: None,
                code: None,
                request_id: None,
                client_request_id: None,
                rejection: None,
                retry_after_ms: None,
            });
        }
        let decoded = api::decode_conversation_share_rows(&wire.rows);
        Ok(Continuation {
            rows: decoded.rows,
            unsupported_row_count: decoded.unsupported_count,
            unsupported_kinds: decoded.unsupported_kinds,
            wire,
        })
    }

    /// Raw artifact download (no auth header; the URL carries the grant).
    /// Returns (bytes, response content-type).
    pub fn download(&self, url: &str, timeout_ms: u64) -> ClientResult<(Vec<u8>, Option<String>)> {
        let req = ShareHttpRequest {
            method: "GET".into(),
            url: url.to_string(),
            headers: vec![],
            body: None,
            timeout_ms,
        };
        let (resp, bytes) = self.transport.request_bytes(&req).map_err(|_e| ShareApiError {
            kind: "network",
            message: "Conversation artifact download failed".into(),
            status: None,
            code: None,
            request_id: None,
            client_request_id: None,
            rejection: None,
            retry_after_ms: None,
        }).and_then(|(r, b)| if r.status == 200 { Ok((r, b)) } else { Err(ShareApiError {
            kind: "network",
            message: "Conversation artifact download failed".into(),
            status: Some(r.status),
            code: None,
            request_id: None,
            client_request_id: None,
            rejection: None,
            retry_after_ms: None,
        }) })?;
        let mime = resp.header("content-type").map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
        Ok((bytes, mime))
    }

    fn assert_supported_schema_version(&self, version: u64) -> ClientResult<()> {
        if api::is_conversation_share_schema_version_supported(version) {
            return Ok(());
        }
        Err(ShareApiError {
            kind: "unsupported_schema_version",
            message: "Conversation share payload requires a newer ZCode version".into(),
            status: None,
            code: None,
            request_id: None,
            client_request_id: None,
            rejection: None,
            retry_after_ms: None,
        })
    }

    fn invalid_contract(
        &self,
        status: Option<u16>,
        request_id: Option<String>,
        detail: &str,
    ) -> ShareApiError {
        ShareApiError {
            kind: "invalid_contract",
            message: format!(
                "Conversation share API response does not match the client contract: {detail}"
            ),
            status,
            code: None,
            request_id,
            client_request_id: None,
            rejection: None,
            retry_after_ms: None,
        }
    }

    fn request_data(
        &self,
        path: &str,
        method: &str,
        body: Option<Vec<u8>>,
        content_type: Option<(&str, &str)>,
        auth: Auth,
        timeout_override: Option<u64>,
    ) -> ClientResult<Value> {
        let token = (self.token_provider)()
            .map_err(|e| ShareApiError {
                kind: "network",
                message: e,
                status: None,
                code: None,
                request_id: None,
                client_request_id: None,
                rejection: None,
                retry_after_ms: None,
            })?
            .and_then(|t| {
                let t = t.trim().to_string();
                if t.is_empty() { None } else { Some(t) }
            });
        if matches!(auth, Auth::Required) && token.is_none() {
            return Err(ShareApiError {
                kind: "authentication_required",
                message: "Conversation share authentication required".into(),
                status: Some(401),
                code: None,
                request_id: None,
                client_request_id: None,
                rejection: None,
                retry_after_ms: None,
            });
        }
        let mut headers: Vec<(String, String)> = Vec::new();
        if let Some((k, v)) = content_type {
            headers.push((k.to_string(), v.to_string()));
        }
        if let Some(t) = &token {
            headers.push(("Authorization".into(), format!("Bearer {t}")));
        }
        // 先生成并保留同一个 request id，非标准 transport 也能对账。
        headers.push((REQUEST_ID_HEADER_NAME.into(), new_request_id()));
        let client_request_id =
            api::normalize_request_id(headers.iter().find(|(k, _)| k == REQUEST_ID_HEADER_NAME).map(|(_, v)| v.as_str()));
        let req = ShareHttpRequest {
            method: method.into(),
            url: join_url(&self.base_url, path),
            headers,
            body,
            timeout_ms: timeout_override.unwrap_or(self.timeout_ms),
        };
        let resp = self.transport.request(&req).map_err(|e| ShareApiError {
            kind: "network",
            message: e,
            status: None,
            code: None,
            request_id: None,
            client_request_id: client_request_id.clone(),
            rejection: None,
            retry_after_ms: None,
        })?;
        let response_request_id = api::normalize_request_id(resp.header(REQUEST_ID_HEADER_NAME));
        if !(200..300).contains(&resp.status) {
            let parsed = if resp.body.trim().is_empty() {
                None
            } else {
                serde_json::from_str::<Value>(&resp.body)
                    .ok()
                    .and_then(|v| api::parse_error_envelope(&v).ok())
            };
            if let Some(envelope) = parsed {
                let kind = api::classify_conversation_share_error(resp.status, Some(envelope.code));
                let retry_after_ms = if envelope.code == 3215 {
                    resp.header("retry-after-ms")
                        .and_then(|h| {
                            let t = h.trim();
                            if !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) {
                                t.parse::<u64>().ok().filter(|n| *n > 0)
                            } else {
                                None
                            }
                        })
                        .or_else(|| {
                            api::parse_retry_after_ms(
                                resp.header("retry-after"),
                                now_ms(),
                            )
                        })
                } else {
                    None
                };
                return Err(ShareApiError {
                    kind,
                    message: envelope.msg,
                    status: Some(resp.status),
                    code: Some(envelope.code),
                    request_id: response_request_id.or(envelope.logid),
                    client_request_id,
                    rejection: envelope.rejection,
                    retry_after_ms,
                });
            }
            return Err(ShareApiError {
                kind: api::classify_conversation_share_error(resp.status, None),
                message: format!("Conversation share API failed with HTTP {}", resp.status),
                status: Some(resp.status),
                code: None,
                request_id: response_request_id,
                client_request_id,
                rejection: None,
                retry_after_ms: None,
            });
        }
        let value: Value = serde_json::from_str(&resp.body).map_err(|e| {
            self.invalid_contract(Some(resp.status), response_request_id.clone(), &e.to_string())
        })?;
        api::parse_success_envelope(&value).map_err(|e| {
            self.invalid_contract(Some(resp.status), response_request_id, &e)
        })
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn encode_segment(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*'
            | b'\'' | b'(' | b')' => (b as char).to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Auth {
    Required,
    Optional,
}
