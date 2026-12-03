//! SortFriends: friend requests already come newest first, as Discord
//! sorts them by when they were sent; with this on, each one also says the
//! day it was sent.

use std::sync::atomic::{AtomicBool, Ordering};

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

/// Whether friend requests say the day they were sent.
pub fn on() -> bool {
    #[cfg(not(test))]
    return ON.load(Ordering::Relaxed);
    #[cfg(test)]
    return ON.with(|cell| cell.load(Ordering::Relaxed));
}

/// What a friend request sent at `since` (Unix milliseconds) adds to its
/// row: the day, or nothing when the plugin is off or Discord didn't say.
pub fn sent_on(since: Option<u64>) -> String {
    match since {
        Some(ms) if on() => crate::clock::day(ms / 1000),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_says_its_day_only_when_on() {
        let ms = 1_790_000_000_000;
        assert_eq!(sent_on(Some(ms)), "");
        set(true);
        assert_eq!(sent_on(Some(ms)), crate::clock::day(ms / 1000));
        assert!(!sent_on(Some(ms)).is_empty());
        assert_eq!(sent_on(None), "", "nothing when Discord didn't say");
        set(false);
    }
}
