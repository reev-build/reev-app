//! Process supervision port of the original `NodeRuntimeSupervisor.java`.
//! Pure parts (env, policy, tail ring, rootfs checks) are unit-tested; the
//! `Supervisor` drives a real child process.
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
