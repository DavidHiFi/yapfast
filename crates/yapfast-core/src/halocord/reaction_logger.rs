//! Reaction logger: when people react to a message of yours, Yapfast tells
//! you with one notice for each emoji on it, not one for every reaction.
//! Reactions that come within the wait are counted together. Discord does not
//! say who reacted, so the notice says how many. Only messages of yours that
//! Yapfast has loaded can be told of; the notice appears after the wait, when
//! the next thing happens in the app.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use super::Hooks;
use crate::{
    application::{Application, Effect},
    chat::Alert,
};

pub struct ReactionLogger;

static WAIT_SECONDS: AtomicU64 = AtomicU64::new(15);
static IGNORE_OWN: AtomicBool = AtomicBool::new(true);

/// Sets how long reactions are counted together, and whether your own
/// reactions on your messages are left out.
pub fn set(wait_seconds: u64, ignore_own: bool) {
    WAIT_SECONDS.store(wait_seconds, Ordering::Relaxed);
    IGNORE_OWN.store(ignore_own, Ordering::Relaxed);
}

/// Reactions of one emoji on one message, not yet told of.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Reacted {
    message: String,
    emoji: String,
    count: u32,
    /// When the first of them came, in milliseconds.
    since: u64,
}

/// The most messages waiting for their notice; a flood past it is dropped.
const MOST_WAITING: usize = 200;

static WAITING: Mutex<Vec<Reacted>> = Mutex::new(Vec::new());

/// Counts a reaction added or taken back.
fn note(now: u64, message: &str, emoji: &str, added: bool) {
    let Ok(mut waiting) = WAITING.lock() else {
        return;
    };
    let at = waiting
        .iter()
        .position(|reacted| reacted.message == message && reacted.emoji == emoji);
    match (at, added) {
        (Some(at), true) => waiting[at].count += 1,
        (Some(at), false) => {
            waiting[at].count -= 1;
            if waiting[at].count == 0 {
                waiting.remove(at);
            }
        }
        (None, true) if waiting.len() < MOST_WAITING => waiting.push(Reacted {
            message: message.to_owned(),
            emoji: emoji.to_owned(),
            count: 1,
            since: now,
        }),
        _ => {}
    }
}

/// The counts that waited long enough, no longer waiting.
fn take_due(now: u64, wait_ms: u64) -> Vec<Reacted> {
    let Ok(mut waiting) = WAITING.lock() else {
        return Vec::new();
    };
    let (due, later): (Vec<_>, Vec<_>) = waiting
        .drain(..)
        .partition(|reacted| now.saturating_sub(reacted.since) >= wait_ms);
    *waiting = later;
    due
}

/// What a notice says.
fn words(emoji: &str, count: u32) -> String {
    if count == 1 {
        format!("Someone reacted with {emoji} to your message")
    } else {
        format!("You received {count} reactions of {emoji}")
    }
}

impl Hooks for ReactionLogger {
    fn id(&self) -> &'static str {
        "reaction-logger"
    }

    #[cfg(feature = "discord")]
    fn live(&self, live: &yapfast_discord::service::Live) -> bool {
        use yapfast_discord::service::Live;
        if let Live::Reaction {
            message,
            emoji,
            me,
            added,
            ..
        } = live
            && !(*me && IGNORE_OWN.load(Ordering::Relaxed))
        {
            note(crate::clock::now_ms(), message, emoji, *added);
        }
        true
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let wait = WAIT_SECONDS.load(Ordering::Relaxed) * 1000;
        for reacted in take_due(crate::clock::now_ms(), wait) {
            let item = format!("d:{}", reacted.message);
            let (Some(message), Some(room)) = (app.state.message(&item), app.state.room_of(&item))
            else {
                continue;
            };
            if message.own {
                effects.push(Effect::Notify(Alert {
                    room: room.clone(),
                    title: "Reactions on your message".into(),
                    body: words(&reacted.emoji, reacted.count),
                    picture: None,
                    call: false,
                    mention: false,
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One test, as the waiting list is shared by all.
    #[test]
    fn reactions_are_counted_together_and_wait_their_turn() {
        take_due(u64::MAX, 0);
        note(1_000, "5", "👍", true);
        note(2_000, "5", "👍", true);
        note(3_000, "5", "🎉", true);
        note(3_000, "6", "🎉", true);
        // One of the thumbs is taken back; a stranger's removal changes nothing.
        note(4_000, "5", "👍", false);
        note(4_000, "9", "👍", false);
        assert!(take_due(10_000, 15_000).is_empty());
        let mut due = take_due(17_000, 15_000);
        due.sort_by(|a, b| a.message.cmp(&b.message).then(a.emoji.cmp(&b.emoji)));
        assert_eq!(
            due.iter()
                .map(|reacted| (
                    reacted.message.as_str(),
                    reacted.emoji.as_str(),
                    reacted.count
                ))
                .collect::<Vec<_>>(),
            [("5", "👍", 1)]
        );
        let rest = take_due(u64::MAX, 0);
        assert_eq!(rest.len(), 2);
        assert!(take_due(u64::MAX, 0).is_empty());

        note(0, "7", "👍", true);
        note(0, "7", "👍", false);
        assert!(take_due(u64::MAX, 0).is_empty());
    }

    #[test]
    fn the_notice_says_how_many() {
        assert_eq!(words("👍", 1), "Someone reacted with 👍 to your message");
        assert_eq!(words("👍", 3), "You received 3 reactions of 👍");
    }
}
