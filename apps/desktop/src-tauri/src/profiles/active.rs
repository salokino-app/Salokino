//! The profile in use on the TV (ADR-017), held by Rust and observable, so the
//! interface and the remote API follow the same switch.

use std::sync::Arc;

use tokio::sync::watch;

#[derive(Clone)]
pub struct ActiveProfile(Arc<watch::Sender<Option<i64>>>);

impl Default for ActiveProfile {
    fn default() -> Self {
        Self(Arc::new(watch::Sender::new(None)))
    }
}

impl ActiveProfile {
    /// `None` until a profile is selected after launch.
    pub fn get(&self) -> Option<i64> {
        *self.0.borrow()
    }

    pub fn set(&self, profile: i64) {
        self.0.send_replace(Some(profile));
    }

    /// Notified of every switch.
    #[allow(dead_code)] // Used by the remote API (`profile.changed`, #54).
    pub fn subscribe(&self) -> watch::Receiver<Option<i64>> {
        self.0.subscribe()
    }
}
