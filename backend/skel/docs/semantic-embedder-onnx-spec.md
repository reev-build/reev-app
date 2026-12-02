# Neural Embedder for reev-search: feasibility spec (Rust only, opt-in model)

Status: spec + estimates. Nothing here is measured on a phone; figures marked (est.) are from public model cards and typical mobile CPU ratios, not from a run. No model is downloaded or bundled by default.

## Where it plugs in
`reev_search::Embedder { id(), dim(), embed(&str) -> Vec<f32> }`. Store, sketch prune, rerank, and fusion already use `v.len()`, so a 384-d model needs no schema change. The embedder id is stored in `meta`; changing it drops and rebuilds chunks (see "Migration" below).

## Candidate model
- all-MiniLM-L6-v2 (or a code-aware equivalent) exported to ONNX, dynamic int8 quantization: about 22 MB file (est.), 384 dims, 6 layers, max 256 tokens used here.
- Stored vectors: 384 B/chunk int8 (smaller than the current 1 KB hash vectors). 100k chunks = 38 MB vectors.
- Alternative smaller: 4-layer or 2-layer distilled variants (about 10-15 MB, est.) with lower quality. Pick by recall on REEV's own session/code pairs, which has not been measured.

## Runtime options (all Rust-callable, no Node)
| Option | Native lib in APK | Notes |
|---|---|---|
| `ort` (ONNX Runtime) | libonnxruntime.so about 8-12 MB per ABI (est.) | Fastest (NEON int8 kernels, XNNPACK). Needs arm64-v8a build, adds a C++ dependency. |
| `tract-onnx` | none (pure Rust) | Smaller footprint, simpler build; int8 dynamic-quant op coverage must be checked per model; typically 2-4x slower than ORT (est.). |
| `candle` | none (pure Rust) | Better for safetensors f32/f16; int8 ONNX not its path. Larger vectors if f16. |
Recommendation: `tract-onnx` first for zero native deps, `ort` behind a cargo feature if latency is not acceptable.

## Tokenizer
WordPiece vocab (about 230 KB) with a small pure-Rust implementation (basic split, lowercase, greedy longest-match), or the `tokenizers` crate (heavier). Truncate chunks to 256 tokens. Pre-split identifiers (reuse `reev_search::tokens`) before WordPiece to help code.

## Latency and size estimates (est., phone-class big core, 1 thread)
- 128-token chunk: about 15-40 ms with ORT int8, about 40-120 ms with tract.
- Query: one embed, same range. Search itself is unchanged (about 11 ms at 100k chunks, measured on a dev host).
- Cold start: model load about 100-300 ms (mmap file); keep it lazy, load on first semantic query, drop after idle.
- RAM: model about 25-40 MB resident plus activations; free when idle.
- Full index build for 100k chunks: roughly 25 min to 3 h (est.). So it must be background, resumable, charging/idle-gated, and never block the hash index.

## Migration plan (no blocking, no downloads by default)
1. Ship with `HashEmbedder` only (works now, 0 MB).
2. Model is an optional pack the user opts into (downloaded from the existing update channel, SHA-256 pinned, stored outside the APK). No network call without consent.
3. Dual index: keep the hash index serving queries while a second index file (`semantic-<embedder-id>.sqlite`) fills in the background. Switch `search` to the model index when coverage is above a threshold (for example 95% of chunks); fuse both until then via `rrf_fuse`.
4. Incremental updates already skip unchanged chunks by hash, so only the first fill is expensive.
Required code change (small, not done): make the index path per embedder id instead of rebuild-on-change, and add a `coverage()` method.

## Open risks
- Quality on code and mixed Arabic/English text is unproven; general MiniLM is English-centred. A multilingual small model (for example multilingual-MiniLM int8) is about 110 MB (est.) and probably too big by default.
- int8 dynamic quantization lowers cosine fidelity slightly; verify with a recall test on real REEV data before adoption.
- Battery cost of the first fill; gate on charging.

## What I need to validate (needs network and a device, not available in this sandbox)
Export or fetch the ONNX file, run `tract-onnx` and `ort` on an arm64 device, record per-chunk latency, RSS, and recall@10 against the hash embedder on a sample of real sessions.
