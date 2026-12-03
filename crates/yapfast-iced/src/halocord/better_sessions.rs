//! Better sessions: tells you in the notice banner when a new device logs in
//! to your Discord account. Every few minutes it asks Discord which devices
//! are logged in; the first answer is only remembered, and a device that
//! shows up after it is named (`application/login_sessions.rs`). Discord has
//! no way to name a session, so none is offered.

use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use iced::{Subscription, Task};
use yapfast_core::application::Action;

use super::{
    Kind, Plugin, Setting,
    port_media::{self, Media, ids},
};
use crate::app::{App, Message};

/// How often the subscription wakes, in seconds.
const BEAT: u64 = 30;

pub const BETTER_SESSIONS: Plugin = Plugin {
    id: ids::BETTER_SESSIONS,
    name: "Better sessions",
    about: "Tells you when a new device logs in to your Discord account, with the app and place Discord shows for it. The first look only remembers your devices.",
    on_at_first: false,
    settings: &[Setting {
        key: "minutes",
        heading: "Look every",
        note: "How often Discord is asked which devices are logged in.",
        kind: Kind::Slider {
            most: 60,
            step: 1,
            unit: " min",
            unless_changed: 5,
        },
    }],
    apply: |_, _| {},
    hooks: None,
};

static BEATS: AtomicU32 = AtomicU32::new(0);

/// Every half minute, while the plugin is on.
pub fn subscription(app: &App) -> Option<Subscription<Message>> {
    app.layout.halocord.is(ids::BETTER_SESSIONS).then(|| {
        iced::time::every(Duration::from_secs(BEAT))
            .map(|_| port_media::message(Media::SessionsBeat))
    })
}

/// Whether the beat counted as `beats` is one to look on, given the
/// minutes between looks and whether any look has been made yet.
fn due(beats: u32, minutes: u32, looked: bool) -> bool {
    !looked || beats.is_multiple_of((minutes * 60 / BEAT as u32).max(1))
}

/// A beat: ask Discord for the devices when it's time.
pub fn beat(app: &mut App) -> Task<Message> {
    let kept = &app.layout.halocord;
    if !kept.is(ids::BETTER_SESSIONS) {
        return Task::none();
    }
    let minutes = kept.value(&BETTER_SESSIONS, &BETTER_SESSIONS.settings[0]);
    let beats = BEATS.fetch_add(1, Ordering::Relaxed);
    let looked = app.client.state().login_sessions_seen.is_some();
    if !due(beats, minutes, looked) {
        return Task::none();
    }
    app.client.dispatch(Action::CheckLoginSessions);
    app.sync()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halocord_sessions_look_at_once_then_at_the_chosen_pace() {
        assert!(due(7, 5, false), "the first look doesn't wait");
        assert!(due(0, 5, true));
        assert!(!due(1, 5, true));
        assert!(due(10, 5, true), "5 minutes is 10 beats of half a minute");
        assert!(due(2, 1, true), "a minute is 2 beats");
        assert!(due(1, 0, true), "0 counts as every half minute at least");
    }
}
