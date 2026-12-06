//! Process supervision port of the original `NodeRuntimeSupervisor.java`.
//! Pure parts (env, policy, tail ring, rootfs checks) are unit-tested; the
//! `Supervisor` drives a real child process.
//!
//! # What runs in a shipped build
//!
//! The shipped APK is built `cargo ndk ... -p reev-android --no-default-features` (see
//! `.github/workflows/android.yml`), which drops the `node` feature of `reev-android`. Without it,
//! `Supervisor::start` is never called, so **no Node process is spawned on a phone**.
//!
//! * Ships and runs: [`bootstrap`] / [`rootfs`] / [`extract`] (Debian rootfs: checksum before
//!   touching the old tree, fall back to a valid older tree), `bind_policy`, `proot`.
//! * Compiled in but inert in the APK: [`supervisor`] (ready-timeout kill, replace-child reaping),
//!   [`orphan`] (pidfile / port-owner reaping), and `config::HOST` (loopback). They protect dev,
//!   emulator and any future Node-enabled build, not the shipped app.
//!
//! Open question, unverified on any device: does Android kill a node child together with the app
//! process? Check: start node, `kill -9` the app pid only, see whether node survives and still
//! holds the port. Until then the orphan case is neither assumed rare nor assumed common.
#[cfg(feature = "hub")]
pub mod bind_policy;
pub mod bootstrap;
#[cfg(feature = "hub")]
pub mod channel;
pub mod config;
pub mod extract;
pub mod orphan;
pub mod policy;
#[cfg(feature = "hub")]
pub mod proot;
pub mod power;
pub mod rootfs;
pub mod supervisor;
pub mod tail;

pub use bootstrap::{BootPaths, BootState, Bootstrap};
pub use config::{PowerMode, RuntimePaths, SupervisorConfig};
pub use policy::{RestartDecision, RestartPolicy};
pub use supervisor::{State, Supervisor};
