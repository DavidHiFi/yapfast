//! The notices HaloCord's Mic spam guard and Stereo guard raise when they
//! silence someone or let them back, as the web plugins' toasts did. The
//! guards work on the call's own thread; what they did waits in their queue
//! and is told here, when the next thing happens in the app.

use std::sync::atomic::{AtomicBool, Ordering};

use super::{Hooks, mic_guard, stereo_guard};
use crate::{
    application::{AppState, Application, Effect},
    chat::Alert,
};

static MIC_NOTIFY: AtomicBool = AtomicBool::new(true);
static STEREO_NOTIFY: AtomicBool = AtomicBool::new(true);

/// Whether Mic spam guard tells of what it does.
pub fn set_mic(notify: bool) {
    MIC_NOTIFY.store(notify, Ordering::Relaxed);
}

/// Whether Stereo guard tells of what it does.
pub fn set_stereo(notify: bool) {
    STEREO_NOTIFY.store(notify, Ordering::Relaxed);
}

/// The name `user` goes by in this account's call, else among its friends,
/// else their id.
pub fn name_of(state: &AppState, user: u64) -> String {
    let id = user.to_string();
    let in_call = state
        .voice
        .room
        .as_deref()
        .and_then(|room| state.rooms.iter().find(|listed| listed.id == room))
        .and_then(|room| room.people.iter().find(|person| person.id == id))
        .map(|person| person.name.clone());
    in_call
        .or_else(|| {
            state
                .friends
                .iter()
                .find(|friend| friend.id == id)
                .map(|friend| friend.name.clone())
        })
        .unwrap_or(id)
}

/// The notice `title` gives `body`, in this account's call; none when it
/// isn't in one.
pub fn alert(state: &AppState, title: &str, body: String) -> Option<Effect> {
    let room = state.voice.room.clone()?;
    Some(Effect::Notify(Alert {
        room,
        title: title.into(),
        body,
        picture: None,
        call: false,
        mention: false,
    }))
}

/// What a notice from Mic spam guard says.
pub fn mic_words(state: &AppState, event: mic_guard::Happened) -> String {
    match event {
        mic_guard::Happened::Held(user) => {
            format!("Muted {} for extreme loudness.", name_of(state, user))
        }
        mic_guard::Happened::Released(user) => {
            format!("{} is back at their own volume.", name_of(state, user))
        }
    }
}

/// What a notice from Stereo guard says.
pub fn stereo_words(state: &AppState, event: stereo_guard::Happened) -> String {
    match event {
        stereo_guard::Happened::Held(user, db) => {
            format!("Muted {} for stereo audio ({db} dB).", name_of(state, user))
        }
        stereo_guard::Happened::Released(user) => {
            format!("{} is back at their own volume.", name_of(state, user))
        }
    }
}

pub struct MicGuardNotices;

impl Hooks for MicGuardNotices {
    fn id(&self) -> &'static str {
        "mic-spam-guard"
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let happened = mic_guard::take_happened();
        if !MIC_NOTIFY.load(Ordering::Relaxed) {
            return;
        }
        for event in happened {
            effects.extend(alert(
                &app.state,
                "Mic spam guard",
                mic_words(&app.state, event),
            ));
        }
    }
}

pub struct StereoGuardNotices;

impl Hooks for StereoGuardNotices {
    fn id(&self) -> &'static str {
        "stereo-guard"
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let happened = stereo_guard::take_happened();
        if !STEREO_NOTIFY.load(Ordering::Relaxed) {
            return;
        }
        for event in happened {
            effects.extend(alert(
                &app.state,
                "Stereo guard",
                stereo_words(&app.state, event),
            ));
        }
    }
}
