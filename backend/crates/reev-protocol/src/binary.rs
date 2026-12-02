//! crc32 (reflected 0xEDB88320) and strict standard base64, matching the reference TS byte for byte.

pub fn crc32_hex(bytes: &[u8]) -> String {
    let mut crc: u32 = 0xffff_ffff;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 != 0 { 0xedb8_8320 } else { 0 };
        }
    }
    format!("{:08x}", crc ^ 0xffff_ffff)
}

const ALPHA: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        out.push(ALPHA[(a >> 2) as usize] as char);
        out.push(ALPHA[(((a & 3) << 4) | (b >> 4)) as usize] as char);
        out.push(if chunk.len() > 1 {
            ALPHA[(((b & 15) << 2) | (c >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHA[(c & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Same grammar as the reference regex: `(?:[A-Za-z0-9+/]{4})*(?:..==|...=)?`, min length 4.
pub fn is_valid_base64(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() < 4 || b.len() % 4 != 0 {
        return false;
    }
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    b[..b.len() - pad].iter().all(|c| ALPHA.contains(c))
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    if !is_valid_base64(s) {
        return None;
    }
    let b = s.as_bytes();
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    let idx = |c: u8| -> u32 {
        if c == b'=' {
            0
        } else {
            ALPHA.iter().position(|&x| x == c).unwrap() as u32
        }
    };
    let mut out = Vec::with_capacity(b.len() / 4 * 3);
    for q in b.chunks(4) {
        let v = (idx(q[0]) << 18) | (idx(q[1]) << 12) | (idx(q[2]) << 6) | idx(q[3]);
        out.push((v >> 16) as u8);
        out.push((v >> 8) as u8);
        out.push(v as u8);
    }
    out.truncate(out.len() - pad);
    Some(out)
}
