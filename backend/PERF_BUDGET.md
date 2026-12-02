# REEV on-device performance and size budget (draft, delta M)

Scope: the Rust core that ships inside the Flutter APK as `libreev_android.so` (cdylib:
reev-android + reev-protocol + reev-services + reev-hub + reev-data + reev-index +
reev-agent-* + reev-extensions + reev-supervisor). All numbers below are measured on this
repository (host x86_64, cargo 1.100.1, rustc stable, release profile) unless labeled
otherwise. aarch64 .so numbers require the Android NDK, which is not available in the
build sandbox used here; x86_64 ELF size is a proxy for ordering and percentage effects,
not for absolute on-device bytes. No number here is measured on a phone.

## 1. Size budget

Goal: keep the .so under 12 MB unstripped-symbol-equivalent shipped bytes (post-strip),
because every MB multiplies APK download, install time and cold-start mmap.

Measured (libreev_android.so, x86_64):

| profile | bytes | vs previous |
|---|---|---|
| cargo default release (opt 3, cgu 16, no lto, debuginfo stripped) | 19,988,128 | - |
| same but fully stripped (`strip`) | 15,923,720 | -20.3% (symbols) |
| tuned: opt-level z, thin LTO, codegen-units 1, strip | 10,989,704 | -31.0% vs stripped default, -45.0% vs default |

The tuned profile is the committed delta (workspace Cargo.toml `[profile.release]`).
Notes and honesty labels:
- `panic = "abort"` was considered and rejected for now: the engine deliberately catches
  tool panics with JoinHandle (`"tool panicked"` fallback in flush_batch), which requires
  unwinding. Expected saving from abort is small (landing pads); revisit after a panic
  audit.
- opt-level z is applied workspace-wide, including the protocol codec. No throughput
  regression has been measured (no codec benchmark exists yet); the rows-bridge
  measurements in section 3 were taken with the z profile and are fast enough that parse
  throughput is not the constraint (2.6 us/row ingest, 23 ms for an 11 MB snapshot).
  If a codec benchmark later shows a hot path, raise reev-protocol to opt-level 2/3 via
  the existing per-package override.
- fat LTO was not measured; thin LTO at cgu=1 already serializes most cross-crate
  inlining. Measuring fat LTO and opt-level "s" is future work.

Top contributors (nm symbol-size attribution on the default .so, text section only;
attribution is approximate, Rust symbols bucketed by crate prefix):
- SQLite (libsqlite3 + FTS5/3, C): ~0.84 MB — the session-search index. Unavoidable while
  FTS is required; a `-DSQLITE_OMIT_*` audit could shave it.
- reev-protocol 226 KB, reev-services 185 KB, reev-extensions 144 KB, reev-agent-core
  141 KB, reev-agent-tools 105 KB, reev-agent-models 104 KB, reev-android 61 KB,
  reev-agent-auth 35 KB (REEV total ~1.0 MB text).
- ring + rustls + ecp tables: ~0.4 MB (TLS for provider APIs and WebSocket).
- regex_automata 78 KB.
- The remainder (~2 MB) is Rust std/core/alloc and monomorphized generics; thin LTO +
  cgu 1 is what cuts this.

## 2. Memory budget (rows bridge, 10k-message session)

Measured with `cargo run --release -p reev-protocol --example mem_profile` (host, z
profile): 10,000 rows, 2/3 assistant text (~500 B), 1/3 tool calls (~2 KB output):

| metric | value |
|---|---|
| resident rows | 10,000 (the publisher snapshot never trims on ingest) |
| RSS growth after ingest | +24.1 MB (2,471 B/row, 2.2x the JSON size) |
| rows as JSON | 11.1 MB (1,114 B/row) |
| full snapshot serialize | 11.14 MB, 23.3 ms, transient RSS +21.9 MB (Value clone + String) |
| tail window (200 rows) | 223 KB (2.0% of full snapshot) |
| rows_range page (200 rows, mid-session) | 223 KB, ~0.6 ms |
| ingest throughput | 2.6 us/row |

Findings:
1. The publisher keeps every row of the session resident. A 10k-row session costs
   ~24 MB; the 100k-row edge would be ~240 MB, which a phone will not survive. The
   session store (FileStore) persists messages; the bridge does not need to mirror all
   rows. Budget: cap resident rows (spill older rows to the store, keep row count +
   first/last ids) at 2,000 rows (~5 MB at the measured 2.5 KB/row).
2. Never send a full snapshot for an established session. Reconnect must use
   rows_range (223 KB) or the lazy-rows transport from delta B; a full 10k-row snapshot
   is 11 MB on the wire and a 22 MB transient RSS spike on the host.
3. Ingest cost is not a concern (2.6 us/row; a 60-row turn costs ~0.16 ms).

## 3. Cold start

Not measured (needs the Android app and a device/emulator; the sandbox has neither).
Budget and measurement plan, to be validated on-device:
- Budget: publisher/engine init under 50 ms, first frame to the UI under 300 ms after
  process start, .so mmap under 100 ms at the section-1 size.
- The measured proxy: `ConversationPublisher::new` is 30 us; engine create+first turn is
  dominated by model streaming, not init. Cold-start work is therefore .so loading and
  the tokio/hub startup, both of which need on-device measurement.

## 4. Fuzz/property test coverage added (delta M)

- `crates/reev-protocol/tests/prop_frames.rs` (4 tests): arbitrary JSON (incl. NULs,
  Arabic, CJK, huge ints, frame-shaped bait) never panics `is_valid_conversation_frame`,
  `WireFrame::from_value`, or `TopicFrame` deserialize (20k cases); fragmented frames
  reassemble byte-exact under shuffle/duplication (300 cases over a 60 KB frame);
  corrupted fragment data or checksum is never accepted silently (300 cases); junk wire
  values never panic reassembly (5k cases).
- `crates/reev-agent-core/tests/loopguard_prop.rs` (4 tests): the first two occurrences
  of any call are never blocked (50 seeds x 200 calls); the k-th consecutive identical
  call blocks exactly at k=3; alternation blocks at A B A B A B; 50k arbitrary calls
  never panic; every block message carries the `[loop guard]` marker the engine matches.
- Not covered: the bandwidth deflate negotiation — that code (delta B, reev-protocol
  bandwidth.rs) is not present in merged-19; fuzz hooks for it should land with that
  delta. Coverage-guided fuzzing (cargo-fuzz/libfuzzer) needs a nightly toolchain and is
  future work; the current tests are deterministic-seed property tests.

## 5. Future work

1. Rebuild and re-measure the size table on aarch64-linux-android with the NDK; confirm
   the z profile on-device; measure fat LTO and opt-level s.
2. Panic audit, then reconsider panic=abort.
3. SQLite compile-flag audit (omit unused modules).
4. Resident-row cap for the publisher (spill to FileStore) before shipping long sessions.
5. Cold-start timing on a real device (budgets in section 3 are unvalidated).
6. cargo-fuzz harnesses for frame parse, assembler and (once merged) deflate negotiation.
