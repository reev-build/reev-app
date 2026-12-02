//! Mapping from a signed-in account to what `reev-agent-models` needs for a request, plus the provider catalog.
use crate::chatgpt::{ChatGptConfig, ModelInfo};
use crate::codex_legacy::CodexLegacy;
use crate::manager::AuthManager;
use crate::token::TokenSet;
use crate::error::Result;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    #[serde(alias = "openai_responses", alias = "openai-responses")]
    OpenAiResponses,
    #[serde(alias = "openai_chat", alias = "openai-chat-completions", alias = "openai-chat")]
    OpenAiChat,
    #[serde(alias = "anthropic-messages")]
    AnthropicMessages,
}

/// What the model layer needs. `bearer` is the CURRENT access token: ask `ManagedAuth` per request, don't cache it.
#[derive(Clone)]
pub struct ProviderBinding {
    pub provider_id: String,
    pub protocol: Protocol,
    pub base_url: String,
    pub bearer: String,
    pub headers: Vec<(String, String)>,
    pub models: Vec<ModelInfo>,
    /// Usage is billed to the user's subscription: show cost as zero / show "Using ChatGPT plan".
    pub subscription_billed: bool,
}

impl std::fmt::Debug for ProviderBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderBinding").field("provider_id", &self.provider_id).field("base_url", &self.base_url).field("bearer", &"<redacted>").finish()
    }
}

pub fn chatgpt_binding(cfg: &ChatGptConfig, t: &TokenSet, models: Vec<ModelInfo>, session_id: Option<&str>) -> ProviderBinding {
    let mut headers = vec![];
    if let Some(s) = session_id {
        // prompt-cache affinity, mirrors the Codex client
        headers.push(("session-id".to_string(), s.to_string()));
        headers.push(("x-client-request-id".to_string(), s.to_string()));
    }
    ProviderBinding {
        provider_id: "chatgpt".into(),
        protocol: Protocol::OpenAiResponses,
        base_url: cfg.api_base.clone(),
        bearer: t.access_token.clone(),
        headers,
        models,
        subscription_billed: true,
    }
}

pub fn codex_legacy_binding(c: &CodexLegacy, t: &TokenSet, originator: &str, models: Vec<ModelInfo>) -> ProviderBinding {
    ProviderBinding {
        provider_id: "chatgpt-codex".into(),
        protocol: Protocol::OpenAiResponses,
        base_url: c.backend_base.clone(),
        bearer: t.access_token.clone(),
        headers: c.headers(t, originator),
        models,
        subscription_billed: true,
    }
}

pub fn copilot_binding(t: &TokenSet) -> ProviderBinding {
    ProviderBinding {
        provider_id: "github-copilot".into(),
        protocol: Protocol::OpenAiChat,
        base_url: t.extra.get("api_endpoint").cloned().unwrap_or_else(|| "https://api.githubcopilot.com".into()),
        bearer: t.access_token.clone(),
        headers: vec![("Openai-Intent".into(), "conversation-edits".into())],
        models: vec![],
        subscription_billed: true,
    }
}

pub fn qwen_binding(t: &TokenSet) -> ProviderBinding {
    let host = t.extra.get("resource_url").cloned().unwrap_or_else(|| "portal.qwen.ai".into());
    let base = if host.starts_with("http") { host } else { format!("https://{host}") };
    ProviderBinding {
        provider_id: "qwen".into(),
        protocol: Protocol::OpenAiChat,
        base_url: format!("{}/v1", base.trim_end_matches('/').trim_end_matches("/v1")),
        bearer: t.access_token.clone(),
        headers: vec![],
        models: vec![],
        subscription_billed: true,
    }
}

/// Per-request auth for the model layer: always returns a fresh (auto-refreshed) bearer.
pub struct ManagedAuth {
    pub manager: Arc<AuthManager>,
    pub key: String,
}

impl ManagedAuth {
    pub fn bearer(&self) -> Result<String> {
        self.manager.access_token(&self.key)
    }
    pub fn authorization_header(&self) -> Result<(String, String)> {
        Ok(("Authorization".into(), format!("Bearer {}", self.bearer()?)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    BrowserPkceLoopback,
    DeviceCode,
    PlanApiKey,
    NotSupported,
}

#[derive(Debug, Clone, Copy)]
pub struct ProviderPreset {
    pub key: &'static str,
    pub name: &'static str,
    pub flow: Flow,
    pub implemented: bool,
    pub tos: &'static str,
}

pub const CATALOG: &[ProviderPreset] = &[
    ProviderPreset { key: "chatgpt", name: "ChatGPT (Sign in with ChatGPT)", flow: Flow::BrowserPkceLoopback, implemented: true, tos: "Official OpenAI program for open-source/local apps; plan usage limited to the connected app." },
    ProviderPreset { key: "chatgpt-codex", name: "ChatGPT (Codex client, legacy)", flow: Flow::DeviceCode, implemented: true, tos: "Unregistered use of Codex's public client; can be changed/blocked by OpenAI." },
    ProviderPreset { key: "github-copilot", name: "GitHub Copilot", flow: Flow::DeviceCode, implemented: true, tos: "Device flow against GitHub OAuth app; Copilot subscription required. Register REEV's own OAuth app." },
    ProviderPreset { key: "qwen", name: "Qwen (chat.qwen.ai)", flow: Flow::DeviceCode, implemented: true, tos: "Uses Qwen Code's public client; check current free-tier status before shipping." },
    ProviderPreset { key: "xai", name: "xAI Grok", flow: Flow::DeviceCode, implemented: true, tos: "Uses Grok CLI's public client; unregistered." },
    ProviderPreset { key: "zai-coding-plan", name: "Z.AI GLM Coding Plan", flow: Flow::PlanApiKey, implemented: false, tos: "No OAuth. Plan API key, restricted by Z.AI to officially supported tools." },
    ProviderPreset { key: "kimi-code", name: "Kimi Code", flow: Flow::PlanApiKey, implemented: false, tos: "No OAuth for third parties: user creates an API key in Kimi Code Console; documented for third-party tools." },
    ProviderPreset { key: "anthropic-claude", name: "Claude subscription", flow: Flow::NotSupported, implemented: false, tos: "Anthropic forbids third-party apps from offering Claude.ai login / routing through plan credentials." },
    ProviderPreset { key: "gemini-code-assist", name: "Google Gemini (Code Assist OAuth)", flow: Flow::NotSupported, implemented: false, tos: "Uses Gemini CLI's embedded client and private cloudcode-pa API; Google restricts third-party use. Not recommended." },
];
