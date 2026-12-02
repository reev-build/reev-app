//! Power policy for the on-device runtime (see reev-runtime-survival.md).
//!
//! Pure state machine: the Kotlin service reports events (turn started/ended,
//! app foregrounded/backgrounded, thermal headroom, system suspend/resume)
//! and the policy says what to do: hold or release the partial wake lock, how
//! often (if ever) to ping the provider connection, whether a background
//! restart is worth doing. No Android APIs in this crate; the service maps
//! the decisions onto WakeLock/FGS/WorkManager calls.
//!
//! Design rules encoded here (from the survival doc):
//!  - no work when no turn is active: no keepalive pings while idle;
//!  - wake lock only while a turn (or user-started background task) runs —
//!    a held wake lock does not buy network in Doze anyway;
//!  - never auto-restart while backgrounded with nothing running: that burns
//!    battery for no one;
//!  - thermal headroom below 0.7 defers non-urgent work, never kills a turn.
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerState {
    /// A turn (or user-started background task) is running.
    Active,
    /// App visible, nothing running.
    IdleForeground,
    /// App backgrounded, nothing running.
    Backgrounded,
    /// System froze us (Doze / process cached). Nothing we do matters until
    /// a wake event (app open or push) arrives.
    Suspended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    TurnStarted,
    TurnEnded,
    Foregrounded,
    Backgrounded,
    SystemSuspended,
    SystemWoke,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerDecision {
    /// Hold the partial wake lock.
    pub wake_lock: bool,
    /// Provider-connection keepalive interval, if any.
    pub keepalive: Option<Duration>,
    /// Worth restarting a dead hub process in this state.
    pub restart_if_dead: bool,
    /// Defer non-urgent work (thermal). Never stops an active turn.
    pub thermal_defer: bool,
}

const KEEPALIVE_ACTIVE: Duration = Duration::from_secs(30);
/// Android PowerManager.getThermalHeadroom: below this we defer.
pub const THERMAL_DEFER_THRESHOLD: f32 = 0.7;

#[derive(Debug, Default)]
pub struct PowerPolicy {
    state: Option<PowerState>,
    /// Thermal headroom 0.0..=1.0 as last reported; None = cool/unknown.
    thermal: Option<f32>,
}

impl PowerPolicy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Current state; before any event the app has just started in the
    /// foreground with nothing running.
    pub fn state(&self) -> PowerState {
        self.state.unwrap_or(PowerState::IdleForeground)
    }

    pub fn on_event(&mut self, e: PowerEvent) {
        let s = self.state();
        self.state = Some(match (s, e) {
            (_, PowerEvent::SystemSuspended) => PowerState::Suspended,
            (PowerState::Suspended, PowerEvent::SystemWoke) => PowerState::Backgrounded,
            (PowerState::Suspended, PowerEvent::Foregrounded) => PowerState::IdleForeground,
            (_, PowerEvent::TurnStarted) => PowerState::Active,
            (PowerState::Active, PowerEvent::TurnEnded) => PowerState::IdleForeground,
            (PowerState::Active, PowerEvent::Backgrounded) => PowerState::Active, // turn keeps running with screen off
            (PowerState::Backgrounded, PowerEvent::Foregrounded) => PowerState::IdleForeground,
            (s, PowerEvent::Backgrounded) if s != PowerState::Suspended => PowerState::Backgrounded,
            (s, _) => s,
        });
    }

    /// headroom in 0.0..=1.0 (Android thermal API), None when unsupported.
    pub fn set_thermal_headroom(&mut self, headroom: Option<f32>) {
        self.thermal = headroom;
    }

    pub fn decision(&self) -> PowerDecision {
        let thermal_defer = self.thermal.is_some_and(|h| h < THERMAL_DEFER_THRESHOLD);
        match self.state() {
            PowerState::Active => PowerDecision {
                wake_lock: true,
                keepalive: Some(KEEPALIVE_ACTIVE),
                restart_if_dead: true,
                thermal_defer,
            },
            PowerState::IdleForeground => PowerDecision {
                wake_lock: false,
                keepalive: None,
                restart_if_dead: true,
                thermal_defer,
            },
            PowerState::Backgrounded => PowerDecision {
                wake_lock: false,
                keepalive: None,
                restart_if_dead: false,
                thermal_defer,
            },
            PowerState::Suspended => PowerDecision {
                wake_lock: false,
                keepalive: None,
                restart_if_dead: false,
                thermal_defer: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_holds_wake_lock_and_keepalive() {
        let mut p = PowerPolicy::new();
        assert_eq!(p.state(), PowerState::IdleForeground);
        assert!(!p.decision().wake_lock, "idle holds no wake lock");
        p.on_event(PowerEvent::TurnStarted);
        let d = p.decision();
        assert!(d.wake_lock && d.keepalive == Some(Duration::from_secs(30)) && d.restart_if_dead);
        p.on_event(PowerEvent::Backgrounded);
        assert_eq!(p.state(), PowerState::Active, "screen off mid-turn: turn still runs");
        assert!(p.decision().wake_lock, "wake lock survives screen-off during a turn");
        p.on_event(PowerEvent::TurnEnded);
        assert_eq!(p.state(), PowerState::IdleForeground);
        assert!(!p.decision().wake_lock && p.decision().keepalive.is_none());
    }

    #[test]
    fn backgrounded_idle_does_not_restart() {
        let mut p = PowerPolicy::new();
        p.on_event(PowerEvent::Backgrounded);
        let d = p.decision();
        assert!(!d.restart_if_dead && !d.wake_lock && d.keepalive.is_none());
        p.on_event(PowerEvent::Foregrounded);
        assert!(p.decision().restart_if_dead, "back in foreground: restart is worth it");
    }

    #[test]
    fn suspended_ignores_everything_until_wake() {
        let mut p = PowerPolicy::new();
        p.on_event(PowerEvent::Backgrounded);
        p.on_event(PowerEvent::SystemSuspended);
        assert_eq!(p.state(), PowerState::Suspended);
        assert!(!p.decision().restart_if_dead);
        p.on_event(PowerEvent::SystemWoke);
        assert_eq!(p.state(), PowerState::Backgrounded);
    }

    #[test]
    fn thermal_defers_but_never_stops_a_turn() {
        let mut p = PowerPolicy::new();
        p.set_thermal_headroom(Some(0.5));
        assert!(p.decision().thermal_defer);
        p.on_event(PowerEvent::TurnStarted);
        let d = p.decision();
        assert!(d.thermal_defer && d.wake_lock, "hot device: defer background work, keep the turn");
        p.set_thermal_headroom(Some(0.9));
        assert!(!p.decision().thermal_defer);
    }
}
