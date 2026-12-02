use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::util::{b64url_decode, unix_now};
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct IdentityClaims {
    pub subject: String,
    pub email: Option<String>,
    pub account_id: Option<String>,
}

pub fn decode_payload(token: &str) -> Result<Value> {
    let p = token.split('.').nth(1).ok_or_else(|| AuthError::IdToken("not a JWT".into()))?;
    serde_json::from_slice(&b64url_decode(p)?).map_err(|e| AuthError::IdToken(e.to_string()))
}

/// ChatGPT account/workspace id from a token payload (no signature check; for header use only).
pub fn account_id_from(token: &str) -> Option<String> {
    let c = decode_payload(token).ok()?;
    c.get("chatgpt_account_id")
        .and_then(|v| v.as_str())
        .or_else(|| c.pointer("/https:~1~1api.openai.com~1auth/chatgpt_account_id").and_then(|v| v.as_str()))
        .or_else(|| c.pointer("/organizations/0/id").and_then(|v| v.as_str()))
        .map(String::from)
}

/// Verify an RS256 ID token: signature (JWKS), issuer, audience, exp, nonce, sub.
pub fn verify_id_token(
    http: &Http,
    jwks_url: &str,
    token: &str,
    issuer: &str,
    audience: &str,
    nonce: Option<&str>,
) -> Result<IdentityClaims> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::IdToken("malformed".into()));
    }
    let header: Value = serde_json::from_slice(&b64url_decode(parts[0])?).map_err(|e| AuthError::IdToken(e.to_string()))?;
    if header.get("alg").and_then(|v| v.as_str()) != Some("RS256") {
        return Err(AuthError::IdToken("unsupported alg".into()));
    }
    let kid = header.get("kid").and_then(|v| v.as_str());
    let jwks = http.json("GET", jwks_url, &[], Body::None)?;
    let key = jwks
        .get("keys")
        .and_then(|k| k.as_array())
        .and_then(|keys| {
            keys.iter().find(|k| {
                k.get("kty").and_then(|v| v.as_str()) == Some("RSA")
                    && (kid.is_none() || k.get("kid").and_then(|v| v.as_str()) == kid)
            })
        })
        .ok_or_else(|| AuthError::IdToken("no matching JWKS key".into()))?;
    let n = b64url_decode(key.get("n").and_then(|v| v.as_str()).unwrap_or(""))?;
    let e = b64url_decode(key.get("e").and_then(|v| v.as_str()).unwrap_or(""))?;
    let signed = format!("{}.{}", parts[0], parts[1]);
    let sig = b64url_decode(parts[2])?;
    RsaPublicKeyComponents { n: &n, e: &e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, signed.as_bytes(), &sig)
        .map_err(|_| AuthError::IdToken("bad signature".into()))?;

    let c = decode_payload(token)?;
    if c.get("iss").and_then(|v| v.as_str()) != Some(issuer) {
        return Err(AuthError::IdToken("issuer mismatch".into()));
    }
    let aud_ok = match c.get("aud") {
        Some(Value::String(s)) => s == audience,
        Some(Value::Array(a)) => a.iter().any(|x| x.as_str() == Some(audience)),
        _ => false,
    };
    if !aud_ok {
        return Err(AuthError::IdToken("audience mismatch".into()));
    }
    match c.get("exp").and_then(|v| v.as_u64()) {
        Some(exp) if exp + 60 > unix_now() => {}
        _ => return Err(AuthError::IdToken("expired".into())),
    }
    if let Some(n) = nonce {
        if c.get("nonce").and_then(|v| v.as_str()) != Some(n) {
            return Err(AuthError::IdToken("nonce mismatch".into()));
        }
    }
    let subject = c.get("sub").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if subject.trim().is_empty() {
        return Err(AuthError::IdToken("missing sub".into()));
    }
    Ok(IdentityClaims {
        subject,
        email: c.get("email").and_then(|v| v.as_str()).map(String::from),
        account_id: account_id_from(token),
    })
}
