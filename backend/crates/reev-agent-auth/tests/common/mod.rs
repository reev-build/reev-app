#![allow(dead_code)]
use reev_agent_auth::util::{b64url, parse_query};
use ring::rand::SystemRandom;
use ring::signature::{RsaKeyPair, RSA_PKCS1_SHA256};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct Req {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: HashMap<String, String>,
    pub body: String,
}
impl Req {
    pub fn form(&self) -> HashMap<String, String> {
        parse_query(&self.body).into_iter().collect()
    }
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}
pub struct Resp {
    pub status: u16,
    pub ctype: &'static str,
    pub body: String,
    pub etag: Option<&'static str>,
}
pub fn json_resp(status: u16, v: Value) -> Resp {
    Resp { status, ctype: "application/json", body: v.to_string(), etag: None }
}

pub struct Fake {
    pub base: String,
    pub log: Arc<Mutex<Vec<Req>>>,
}

pub fn serve(handler: impl Fn(&Req) -> Resp + Send + Sync + 'static) -> Fake {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    let log = Arc::new(Mutex::new(vec![]));
    let (lg, h) = (log.clone(), Arc::new(handler));
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let (lg, h) = (lg.clone(), h.clone());
            std::thread::spawn(move || {
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let (head_end, clen) = loop {
                    let n = s.read(&mut tmp).unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                        let cl = head.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                        break (p + 4, cl);
                    }
                };
                while buf.len() < head_end + clen {
                    let n = s.read(&mut tmp).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
                let mut lines = head.lines();
                let mut first = lines.next().unwrap().split_whitespace();
                let (method, target) = (first.next().unwrap().to_string(), first.next().unwrap().to_string());
                let (path, query) = target.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((target.clone(), String::new()));
                let headers = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string())).collect();
                let body = String::from_utf8_lossy(&buf[head_end..]).to_string();
                let req = Req { method, path, query, headers, body };
                lg.lock().unwrap().push(req.clone());
                let r = h(&req);
                let et = r.etag.map(|e| format!("ETag: {e}\r\n")).unwrap_or_default();
                let _ = write!(s, "HTTP/1.1 {} X\r\nContent-Type: {}\r\n{}Content-Length: {}\r\nConnection: close\r\n\r\n{}", r.status, r.ctype, et, r.body.len(), r.body);
            });
        }
    });
    Fake { base, log }
}

pub fn keypair() -> RsaKeyPair {
    RsaKeyPair::from_pkcs8(include_bytes!("../fixtures/test_rsa.pk8")).unwrap()
}

pub fn jwks() -> Value {
    let kp = keypair();
    let ne = der_ne(kp.public().as_ref());
    json!({"keys":[{"kty":"RSA","kid":"k1","alg":"RS256","use":"sig",
        "n": b64url(&ne.0), "e": b64url(&ne.1)}]})
}

pub fn sign_jwt(claims: Value) -> String {
    let h = b64url(json!({"alg":"RS256","kid":"k1","typ":"JWT"}).to_string().as_bytes());
    let p = b64url(claims.to_string().as_bytes());
    let signed = format!("{h}.{p}");
    let mut sig = vec![0u8; keypair().public().modulus_len()];
    keypair().sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), signed.as_bytes(), &mut sig).unwrap();
    format!("{signed}.{}", b64url(&sig))
}

fn der_len(d: &[u8], i: &mut usize) -> usize {
    let b = d[*i];
    *i += 1;
    if b < 0x80 { return b as usize; }
    let n = (b & 0x7f) as usize;
    let mut l = 0;
    for _ in 0..n { l = (l << 8) | d[*i] as usize; *i += 1; }
    l
}
fn der_int(d: &[u8], i: &mut usize) -> Vec<u8> {
    assert_eq!(d[*i], 0x02);
    *i += 1;
    let l = der_len(d, i);
    let mut v = d[*i..*i + l].to_vec();
    *i += l;
    while v.len() > 1 && v[0] == 0 { v.remove(0); }
    v
}
fn der_ne(d: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut i = 1;
    let _ = der_len(d, &mut i);
    let n = der_int(d, &mut i);
    let e = der_int(d, &mut i);
    (n, e)
}
