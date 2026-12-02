//! `js` tool (Code-Act) replacement: the reference's Node REPL
//! (`core/src/repl/*` + `tool/handlers/node-repl.ts`) re-based on the embedded QuickJS
//! runtime instead of Node's `vm` (the no-Node ruling makes a literal port impossible).
//!
//! Deviations from the reference, all forced and documented at the sites:
//! - instrumentation uses a conservative hand-written scanner instead of meriyah
//!   (`instrument.rs`); scanner doubt falls back to raw code exactly like the reference's
//!   parse-failure path.
//! - `require`/`importModule` cannot load Node/npm modules; they throw a clear error.
//! - the restricted `process` facade and CUA channels are dropped (desktop-only).
//! - the completion-value stringify for typed arrays mirrors Node `inspect` only in shape.

pub mod instrument;

#[cfg(feature = "quickjs")]
pub mod session;

#[cfg(feature = "quickjs")]
pub mod browser;

#[cfg(feature = "quickjs")]
pub mod tool;

pub mod snippet_port;
