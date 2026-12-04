//! Pause invites forever: Security Actions offers "Until I resume" beside
//! its hours, as Discord once did. It sets the server's `INVITES_DISABLED`
//! feature, which has no end, in place of a pause for some hours; resuming
//! takes it off again.

use std::sync::atomic::{AtomicBool, Ordering};

/// The pause that lasts until resumed, as Security Actions' hours.
pub const FOREVER: u8 = 0;

#[cfg(not(test))]
static ON: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    // Each test turns its own on, out of the way of the tests beside it.
    static ON: AtomicBool = const { AtomicBool::new(false) };
}

/// Turns the plugin on or off.
pub fn set(on: bool) {
    #[cfg(not(test))]
    ON.store(on, Ordering::Relaxed);
    #[cfg(test)]
    ON.with(|cell| cell.store(on, Ordering::Relaxed));
}

/// Whether Security Actions offers to pause until resumed.
pub fn on() -> bool {
    #[cfg(not(test))]
    return ON.load(Ordering::Relaxed);
    #[cfg(test)]
    return ON.with(|cell| cell.load(Ordering::Relaxed));
}
