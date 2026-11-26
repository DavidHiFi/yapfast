//! Bulk friend remove: pick several friends from their menus, then remove
//! them one after the other. Nobody goes without a yes: each one gets
//! Yapfast's own "Unfriend" question, and the first "no" ends the rest.
//!
//! This file keeps who is picked and who is next; the window asks the
//! questions (`halocord/port_users.rs`).

use std::{
    collections::{BTreeSet, VecDeque},
    sync::Mutex,
};

use super::Hooks;
use crate::{application::Action, chat::RelationshipChange};

pub struct BulkFriendRemove;

#[derive(Default)]
struct Bulk {
    /// Friends picked, not yet started on.
    picked: BTreeSet<String>,
    /// Friends still to be asked about.
    queue: VecDeque<String>,
    /// The friend whose question is open or being answered.
    asked: Option<String>,
}

static BULK: Mutex<Bulk> = Mutex::new(Bulk {
    picked: BTreeSet::new(),
    queue: VecDeque::new(),
    asked: None,
});

fn bulk<T>(with: impl FnOnce(&mut Bulk) -> T) -> T {
    with(&mut BULK.lock().unwrap_or_else(|held| held.into_inner()))
}

/// Whether `user` is picked.
pub fn picked(user: &str) -> bool {
    bulk(|held| held.picked.contains(user))
}

/// Picks `user`, or takes them off the picks.
pub fn toggle(user: &str) {
    bulk(|held| {
        if !held.picked.remove(user) {
            held.picked.insert(user.to_owned());
        }
    });
}

/// How many friends are picked.
pub fn count() -> usize {
    bulk(|held| held.picked.len())
}

/// Starts on the picks: from now each is asked about in turn.
pub fn start() {
    bulk(|held| {
        let picks = std::mem::take(&mut held.picked);
        held.queue.extend(picks);
    });
}

/// Whether a run is going: someone is waiting to be asked about, or being
/// asked.
pub fn running() -> bool {
    bulk(|held| !held.queue.is_empty() || held.asked.is_some())
}

/// The next friend to ask about, once no question is open and the last
/// one is answered; none otherwise.
pub fn next(question_open: bool) -> Option<String> {
    bulk(|held| {
        if question_open || held.asked.is_some() {
            return None;
        }
        let user = held.queue.pop_front()?;
        held.asked = Some(user.clone());
        Some(user)
    })
}

/// The question for the last friend never opened (they're no longer a
/// friend): moves on.
pub fn skipped() {
    bulk(|held| held.asked = None);
}

/// Forgets the picks and the run, as switching the plugin off does.
pub fn clear() {
    bulk(|held| *held = Bulk::default());
}

impl Hooks for BulkFriendRemove {
    fn id(&self) -> &'static str {
        "bulk-friend-remove"
    }

    fn action(&self, action: &Action) -> bool {
        match action {
            // A "no": nobody else is asked.
            Action::ClosePersonDialog => bulk(|held| {
                if held.asked.take().is_some() {
                    held.queue.clear();
                }
            }),
            // A "yes" for the one asked about: the next may be asked.
            Action::ChangeRelationship {
                user,
                change: RelationshipChange::Unfriend,
                ..
            } => bulk(|held| {
                if held.asked.as_deref() == Some(user.as_str()) {
                    held.asked = None;
                }
            }),
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests share one run, so they take turns.
    static TURN: Mutex<()> = Mutex::new(());

    fn unfriend(user: &str) -> Action {
        Action::ChangeRelationship {
            user: user.into(),
            change: RelationshipChange::Unfriend,
            location: "ContextMenu",
        }
    }

    #[test]
    fn everyone_is_asked_in_turn_and_a_no_ends_the_run() {
        let _turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
        clear();
        toggle("1");
        toggle("2");
        toggle("3");
        toggle("2");
        assert_eq!((picked("1"), picked("2"), count()), (true, false, 2));
        start();
        assert_eq!(count(), 0);
        assert!(running());

        // The first question waits for its answer.
        assert_eq!(next(false).as_deref(), Some("1"));
        assert_eq!(next(false), None);
        // A yes opens the way to the next.
        assert!(BulkFriendRemove.action(&unfriend("1")));
        assert_eq!(next(true), None, "a question is still open");
        assert_eq!(next(false).as_deref(), Some("3"));
        // A no ends the run.
        assert!(BulkFriendRemove.action(&Action::ClosePersonDialog));
        assert!(!running());
        assert_eq!(next(false), None);
        clear();
    }

    #[test]
    fn a_friend_who_is_gone_is_skipped() {
        let _turn = TURN.lock().unwrap_or_else(|held| held.into_inner());
        clear();
        toggle("7");
        toggle("8");
        start();
        assert_eq!(next(false).as_deref(), Some("7"));
        skipped();
        assert_eq!(next(false).as_deref(), Some("8"));
        // An answer about someone else doesn't release 8.
        BulkFriendRemove.action(&unfriend("7"));
        assert_eq!(next(false), None);
        clear();
    }
}
