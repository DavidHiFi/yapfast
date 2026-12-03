//! HaloCord's Voice state fix, from the web plugin: Discord sometimes keeps
//! showing this account muted or deafened (or not) after a reconnect or a
//! dropped update, while the client itself isn't. When what the call's
//! server shows for this account stays different from what it should for a
//! couple of seconds, the voice state is sent again, at most every 15
//! seconds, with an optional notice.

use std::{
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use super::Hooks;
use crate::{
    application::{Application, Effect},
    chat::Alert,
};

/// How long a difference may last before it counts: the server's echo of a
/// change just sent takes a moment.
const GRACE_MS: u64 = 2_500;
/// The least time between two sends, as the web plugin's 15 s check.
const EVERY_MS: u64 = 15_000;

static NOTIFY: AtomicBool = AtomicBool::new(false);
static CHECK: LazyLock<Mutex<(Instant, Check)>> =
    LazyLock::new(|| Mutex::new((Instant::now(), Check::default())));

/// Whether a fix is told with a notice.
pub fn set_notify(notify: bool) {
    NOTIFY.store(notify, Ordering::Relaxed);
}

/// Sends this account's voice state to Discord again, as it is now.
pub fn resend() {
    super::FAKE_CHANGED.notify_one();
}

/// When a difference started and when the state was last sent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Check {
    since_ms: Option<u64>,
    sent_ms: Option<u64>,
}

impl Check {
    /// Whether to send again at `now_ms`, given the (muted, deafened) this
    /// account should show and what the server shows, if it lists it.
    pub fn decide(
        &mut self,
        now_ms: u64,
        wanted: (bool, bool),
        seen: Option<(bool, bool)>,
    ) -> bool {
        if seen.is_none_or(|seen| seen == wanted) {
            self.since_ms = None;
            return false;
        }
        let since = *self.since_ms.get_or_insert(now_ms);
        let rested = self
            .sent_ms
            .is_none_or(|sent| now_ms.saturating_sub(sent) >= EVERY_MS);
        if now_ms.saturating_sub(since) < GRACE_MS || !rested {
            return false;
        }
        self.sent_ms = Some(now_ms);
        true
    }
}

/// What the server shows for this account in its call, as (muted,
/// deafened): its own flags, not a server's mute.
fn seen(app: &Application) -> Option<(bool, bool)> {
    let state = &app.state;
    let room = state.voice.room.as_deref()?;
    let me = state
        .voice
        .participants
        .iter()
        .find(|person| person.local)?;
    let listed = state.rooms.iter().find(|listed| listed.id == room)?;
    let person = listed.people.iter().find(|person| person.id == me.person)?;
    Some((person.muted, person.deafened))
}

pub struct VoiceStateFix;

impl Hooks for VoiceStateFix {
    fn id(&self) -> &'static str {
        "voice-state-fix"
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let voice = &app.state.voice;
        let wanted = super::voice_state(voice.muted, voice.deafened);
        let seen = if app.state.discord_online {
            seen(app)
        } else {
            None
        };
        let mut check = CHECK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let (start, check) = &mut *check;
        let now_ms = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
        if !check.decide(now_ms, wanted, seen) {
            return;
        }
        resend();
        if NOTIFY.load(Ordering::Relaxed)
            && let Some(room) = voice.room.clone()
        {
            effects.push(Effect::Notify(Alert {
                room,
                title: "Voice state fix".into(),
                body: "Discord showed your mute or deafen wrong, so it was sent again.".into(),
                picture: None,
                call: false,
                mention: false,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lasting_difference_is_sent_again_at_most_every_15_seconds() {
        let mut check = Check::default();
        let unmuted = (false, false);
        let shown_muted = Some((true, false));
        // Agreeing, or not listed: nothing to do.
        assert!(!check.decide(0, unmuted, Some(unmuted)));
        assert!(!check.decide(0, unmuted, None));
        // A difference waits out the echo's grace.
        assert!(!check.decide(1_000, unmuted, shown_muted));
        assert!(!check.decide(3_000, unmuted, shown_muted));
        assert!(check.decide(3_500, unmuted, shown_muted));
        // Still wrong: not again until 15 s on.
        assert!(!check.decide(10_000, unmuted, shown_muted));
        assert!(check.decide(18_500, unmuted, shown_muted));
        // The server caught up; a short blip later is let be.
        assert!(!check.decide(19_000, unmuted, Some(unmuted)));
        assert!(!check.decide(40_000, unmuted, shown_muted));
        assert!(!check.decide(41_000, unmuted, Some(unmuted)));
        // Deafened but shown hearing counts too.
        assert!(!check.decide(50_000, (true, true), Some((true, false))));
        assert!(check.decide(53_000, (true, true), Some((true, false))));
    }
}
