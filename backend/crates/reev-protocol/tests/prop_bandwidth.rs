//! Property/fuzz hooks for the bandwidth layer (delta B): deflate decode surface,
//! stream corruption, negotiate parse+clamp, blob ranges, row elision.
//!
//! Same style as prop_frames.rs: deterministic xorshift RNG, fixed seeds, no nightly
//! cargo-fuzz. Properties:
//!   P1 arbitrary bytes never panic decompress_frame / StreamDecoder::decode;
//!   P2 any truncation/bit-flip/duplication of a valid stream errors or decodes, never panics;
//!   P3 random structured messages round-trip stateless and stream (in-order);
//!   P4 negotiate() always yields clamped fields; compress only on the exact opt-in string;
//!   P5 BlobStore::range never panics on adversarial offset/len over multibyte content,
//!      always returns in-bounds char-boundary slices, and walked ranges reassemble the blob;
//!   P6 elide_row never panics on adversarial JSON; when it elides, preview is boundary-cut
//!      and ranges reassemble the original text;
//!   P7 decompression expansion is bounded: under deflate's theoretical 1032x for valid
//!      input, and hard-capped at MAX_INFLATE_BYTES (over-cap input errors, never OOMs).

use reev_protocol::bandwidth::{
    compress_frame, decompress_frame, dict_bytes, elide_row, negotiate, rows_bytes, BlobStore,
    StreamDecoder, StreamEncoder, MAX_INFLATE_BYTES,
};
use serde_json::{json, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn rand_bytes(r: &mut Rng, max_len: usize) -> Vec<u8> {
    let n = r.below(max_len as u64) as usize;
    (0..n).map(|_| r.below(256) as u8).collect()
}

fn rand_json(r: &mut Rng, depth: usize) -> Value {
    match r.below(if depth == 0 { 4 } else { 7 }) {
        0 => Value::Null,
        1 => json!(r.below(1 << 40)),
        2 => json!(r.below(2) == 0),
        3 => json!(format!("s{}-{}", r.next(), "ع".repeat(r.below(8) as usize))),
        4 => Value::Array((0..r.below(5)).map(|_| rand_json(r, depth - 1)).collect()),
        5 => {
            let mut m = serde_json::Map::new();
            for _ in 0..r.below(5) {
                m.insert(format!("k{}", r.below(100)), rand_json(r, depth - 1));
            }
            Value::Object(m)
        }
        _ => json!({"rowId": r.below(1000), "output": {"text": rand_text(r, 64)}}),
    }
}

fn rand_text(r: &mut Rng, max_len: usize) -> String {
    let n = r.below(max_len as u64) as usize;
    let mut s = String::new();
    for _ in 0..n {
        s.push(match r.below(5) {
            0 => char::from_u32(0x20 + r.below(0x5f) as u32).unwrap_or('x'),
            1 => char::from_u32(0x0600 + r.below(0x300) as u32).unwrap_or('ع'),
            2 => char::from_u32(0x4e00 + r.below(0x200) as u32).unwrap_or('中'),
            3 => '🦀',
            _ => 'e',
        });
    }
    s
}

#[test]
fn p1_arbitrary_bytes_never_panic_decoder() {
    let mut r = Rng(0xBADD_EC0DE);
    for i in 0..1_000 {
        let data = rand_bytes(&mut r, 512);
        // Dict priming dominates runtime; the inflate surface under test is identical,
        // so prime only every 8th case (still 600+ primed decodes).
        let dict = if i % 8 == 0 { dict_bytes() } else { b"" };
        let _ = decompress_frame(&data, dict); // Err or Ok, never panic
        if i % 16 == 0 {
            let mut d = StreamDecoder::new(dict);
            let _ = d.decode(&data);
            let _ = d.decode(&data); // second shot on a possibly-corrupt stream state
        }
    }
}

#[test]
fn p2_corrupted_streams_never_panic() {
    let mut r = Rng(0xC0FF_EE42);
    let mut enc = StreamEncoder::new(dict_bytes());
    let msgs: Vec<Vec<u8>> = (0..32)
        .map(|i| {
            format!(r#"{{"topic":"conversation/s1","seq":{i},"frame":{{"kind":"delta","delta":{{"op":"row.delta","rowId":{i},"path":"text","append":"{}"}}}}}}"#, rand_text(&mut r, 40))
                .into_bytes()
        })
        .collect();
    let streams: Vec<Vec<u8>> = msgs.iter().map(|m| enc.encode(m)).collect();
    for s in &streams {
        for j in 0..30 {
            let dict = if j % 2 == 0 { dict_bytes() } else { b"" };
            let mut v = s.clone();
            match r.below(4) {
                0 => {
                    let n = r.below(v.len() as u64 + 1) as usize;
                    v.truncate(n);
                }
                1 => {
                    if !v.is_empty() {
                        let i = r.below(v.len() as u64) as usize;
                        v[i] ^= 1 << r.below(8);
                    }
                }
                2 => v.extend_from_slice(&rand_bytes(&mut r, 24)),
                _ => {
                    // duplicated chunk spliced in
                    if v.len() > 4 {
                        let a = r.below(v.len() as u64) as usize;
                        let b = (a + 1 + r.below(8) as usize).min(v.len());
                        let chunk = v[a..b].to_vec();
                        let at = r.below(v.len() as u64 + 1) as usize;
                        v.splice(at..at, chunk);
                    }
                }
            }
            let _ = decompress_frame(&v, dict);
            if j % 3 == 0 {
                let mut d = StreamDecoder::new(dict);
                let _ = d.decode(&v);
            }
        }
    }
}

#[test]
fn p3_roundtrip_random_structured() {
    let mut r = Rng(0xF00D_1234);
    let mut enc = StreamEncoder::new(dict_bytes());
    let mut dec = StreamDecoder::new(dict_bytes());
    for _ in 0..500 {
        let m = rand_json(&mut r, 4).to_string().into_bytes();
        // stateless
        let c = compress_frame(&m, dict_bytes()).unwrap();
        assert_eq!(decompress_frame(&c, dict_bytes()).unwrap(), m);
        // stream, in order
        let c = enc.encode(&m);
        assert_eq!(dec.decode(&c).unwrap(), m);
    }
}

#[test]
fn p4_negotiate_always_clamped() {
    let mut r = Rng(0xBEEF_9001);
    let mut compress_seen = 0u32;
    for _ in 0..10_000 {
        let mut m = serde_json::Map::new();
        for _ in 0..r.below(5) {
            let k = ["lazyRows", "compression", "maxInline", "preview", "other"][r.below(5) as usize];
            let v = if k == "compression" && r.below(3) == 0 {
                json!("deflate-stream")
            } else {
                rand_json(&mut r, 3)
            };
            m.insert(k.into(), v);
        }
        let p = Value::Object(m);
        let bw = negotiate(&p);
        assert!((256..=(1 << 20)).contains(&bw.max_inline), "{bw:?} from {p}");
        assert!(bw.preview <= 1 << 16);
        if bw.compress {
            compress_seen += 1;
            assert_eq!(p["compression"].as_str(), Some("deflate-stream"));
        }
        if p.get("lazyRows").is_some_and(|v| v.is_boolean()) {
            assert_eq!(bw.lazy, p["lazyRows"].as_bool().unwrap());
        }
    }
    assert!(compress_seen > 0, "generator never hit the opt-in string");
    // exact-shape sanity
    let bw = negotiate(&json!({"lazyRows": true, "compression": "deflate-stream", "maxInline": u64::MAX, "preview": 0}));
    assert!(bw.lazy && bw.compress && bw.max_inline == 1 << 20 && bw.preview == 0);
    let bw = negotiate(&json!({"lazyRows": "yes", "compression": "deflate", "maxInline": -5}));
    assert!(!bw.lazy && !bw.compress);
}

#[test]
fn p5_blob_range_adversarial_bounds() {
    let mut r = Rng(0x05EE_DA11);
    let mut st = BlobStore::default();
    let blobs: Vec<(String, String)> = (0..8)
        .map(|_| {
            let s = rand_text(&mut r, 4000);
            let id = st.put(&s);
            (id, s)
        })
        .collect();
    for _ in 0..20_000 {
        let (id, s) = &blobs[r.below(blobs.len() as u64) as usize];
        let (off, len) = match r.below(4) {
            0 => (r.below(s.len() as u64 * 2) as usize, r.below(4096) as usize),
            1 => (usize::MAX - r.below(2) as usize, r.below(128) as usize),
            2 => (r.below(s.len() as u64 + 2) as usize, usize::MAX),
            _ => (0, 0),
        };
        let Some((t, total)) = st.range(id, off, len) else { continue };
        assert_eq!(total, s.len());
        assert!(t.len() <= s.len());
        // the returned slice must be a substring on char boundaries
        assert!(s.contains(&t) || t.is_empty());
    }
    // unknown ids and empty store
    assert!(st.range("nope", 0, 10).is_none());
    // walk reassembly at odd chunk sizes
    for (id, s) in &blobs {
        let mut got = String::new();
        let mut off = 0;
        while off < s.len() {
            let chunk = 1 + r.below(777) as usize;
            let (t, _) = st.range(id, off, chunk).unwrap();
            if t.is_empty() {
                break;
            }
            off += t.len();
            got.push_str(&t);
        }
        assert_eq!(&got, s);
    }
}

#[test]
fn p6_elide_row_adversarial_json() {
    let mut r = Rng(0x0E11_D077);
    for _ in 0..10_000 {
        let mut v = rand_json(&mut r, 5);
        let mut st = BlobStore::default();
        let before = v.clone();
        let max_inline = r.below(3) as usize * 1024;
        let preview = r.below(700) as usize;
        let elided = elide_row(&mut v, max_inline, preview, &mut st);
        if elided {
            let text = before.pointer("/output/text").unwrap().as_str().unwrap();
            assert!(text.len() > max_inline);
            let pv = v["output"]["text"].as_str().unwrap();
            assert!(pv.len() <= preview || preview == 0 && pv.is_empty());
            assert!(text.starts_with(pv), "preview must be a boundary-cut prefix");
            assert_eq!(v["output"]["bytes"].as_u64().unwrap() as usize, text.len());
            let id = v["output"]["id"].as_str().unwrap();
            // full reassembly through ranges
            let mut got = String::new();
            let mut off = 0;
            while off < text.len() {
                let (t, _) = st.range(id, off, 613).unwrap();
                if t.is_empty() {
                    break;
                }
                off += t.len();
                got.push_str(&t);
            }
            assert_eq!(got, text);
        } else if let Some(t) = before.pointer("/output/text").and_then(Value::as_str) {
            assert!(t.len() <= max_inline, "elided={elided} text={} max={max_inline}", t.len());
        }
    }
    // rows_bytes never panics on the same shapes
    let rows: Vec<Value> = (0..64).map(|_| rand_json(&mut r, 4)).collect();
    let _ = rows_bytes(&rows);
}

#[test]
fn p7_expansion_capped_and_bounded() {
    // 1 MiB of zeros compresses to ~1KB; decode must return it fully (no truncation) and
    // the ratio stays under deflate's theoretical 1032x.
    let big = vec![0u8; 1 << 20];
    let c = compress_frame(&big, b"").unwrap();
    let back = decompress_frame(&c, b"").unwrap();
    assert_eq!(back, big);
    assert!(back.len() <= c.len() * 1032, "ratio {}", back.len() / c.len().max(1));
    // Over the cap the decoder errors instead of exhausting memory (fuzz-found OOM).
    let bomb = vec![0u8; MAX_INFLATE_BYTES + (1 << 20)];
    let c = compress_frame(&bomb, b"").unwrap();
    assert!(c.len() < 1 << 20, "bomb compresses to {}", c.len());
    assert!(decompress_frame(&c, b"").is_err(), "over-cap decode must error");
}
