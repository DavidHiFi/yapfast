//! Relationship notifier: a notification says when someone stops being your
//! friend, when a friend request you sent goes away unanswered by you, and
//! when a server or group you were in no longer lists you. What you did
//! yourself (unfriending, blocking, leaving, cancelling a request) is not
//! reported.
//!
//! It compares the lists the app holds with how they were at the last look,
//! so what changed while Yapfast was closed isn't reported.

use std::{collections::BTreeSet, sync::Mutex};

use super::Hooks;
use crate::{
    application::{Action, Application, Effect},
    chat::Alert,
};

pub struct RelationshipNotifier;

/// What the lists held at the last look, and what was done by hand since.
#[derive(Default)]
struct Look {
    primed: bool,
    friends: BTreeSet<String>,
    sent: BTreeSet<String>,
    servers: BTreeSet<String>,
    /// People, servers and groups this account acted on itself.
    mine: BTreeSet<String>,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);

fn look<T>(with: impl FnOnce(&mut Look) -> T) -> T {
    let mut held = LOOK.lock().unwrap_or_else(|held| held.into_inner());
    with(held.get_or_insert_with(Look::default))
}

/// Forgets the last look, as switching the plugin off does.
pub fn clear() {
    *LOOK.lock().unwrap_or_else(|held| held.into_inner()) = None;
}

/// Something went away: who, and in what words.
#[derive(Debug, PartialEq, Eq)]
struct Gone {
    id: String,
    body: &'static str,
}

impl Hooks for RelationshipNotifier {
    fn id(&self) -> &'static str {
        "relationship-notifier"
    }

    fn action(&self, action: &Action) -> bool {
        let mine = match action {
            Action::ChangeRelationship { user, .. } | Action::RemoveFriendRequest(user) => user,
            Action::AskLeaveServer(id) | Action::AskLeaveGroup(id) | Action::CloseDm(id) => id,
            _ => return true,
        };
        look(|held| held.mine.insert(mine.clone()));
        true
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let state = &app.state;
        if !state.discord_online {
            return;
        }
        let friends: BTreeSet<String> = state.discord_friends.iter().cloned().collect();
        let sent: BTreeSet<String> = state
            .friend_requests
            .iter()
            .filter(|request| !request.incoming)
            .map(|request| request.id.clone())
            .collect();
        let servers: BTreeSet<String> = state
            .servers
            .iter()
            .filter(|server| server.discord)
            .map(|server| server.id.clone())
            .collect();
        let name = |id: &str| {
            state
                .friends
                .iter()
                .find(|friend| friend.id == id)
                .map(|friend| friend.name.clone())
                .or_else(|| {
                    state
                        .servers
                        .iter()
                        .find(|server| server.id == id)
                        .map(|server| server.name.clone())
                })
                .unwrap_or_else(|| "Someone".to_owned())
        };
        let gone = look(|held| {
            if !held.primed {
                // A first look with nothing in it is the lists still loading.
                held.primed = !friends.is_empty() || !servers.is_empty();
                (held.friends, held.sent, held.servers) = (friends, sent, servers);
                return Vec::new();
            }
            let gone = vanished(
                &held.friends,
                &held.sent,
                &held.servers,
                &friends,
                &sent,
                &servers,
                &held.mine,
            );
            (held.friends, held.sent, held.servers) = (friends, sent, servers);
            held.mine.clear();
            gone
        });
        for one in gone {
            effects.push(Effect::Notify(Alert {
                room: String::new(),
                title: name(&one.id),
                body: one.body.to_owned(),
                picture: None,
                call: false,
                mention: false,
            }));
        }
    }
}

/// What disappeared from the lists since the last look, other than by hand.
fn vanished(
    friends: &BTreeSet<String>,
    sent: &BTreeSet<String>,
    servers: &BTreeSet<String>,
    now_friends: &BTreeSet<String>,
    now_sent: &BTreeSet<String>,
    now_servers: &BTreeSet<String>,
    mine: &BTreeSet<String>,
) -> Vec<Gone> {
    let mut gone = Vec::new();
    for id in friends
        .difference(now_friends)
        .filter(|id| !mine.contains(*id))
    {
        gone.push(Gone {
            id: id.clone(),
            body: "is no longer your friend",
        });
    }
    // A request that left the sent list and didn't become a friendship was
    // declined or cancelled by them.
    for id in sent
        .difference(now_sent)
        .filter(|id| !mine.contains(*id) && !now_friends.contains(*id))
    {
        gone.push(Gone {
            id: id.clone(),
            body: "turned down your friend request",
        });
    }
    for id in servers
        .difference(now_servers)
        .filter(|id| !mine.contains(*id))
    {
        gone.push(Gone {
            id: id.clone(),
            body: "no longer lists you: it was removed from your servers",
        });
    }
    gone
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::chat::RelationshipChange;

    fn set(ids: &[&str]) -> BTreeSet<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn reports_what_left_and_not_what_was_done_by_hand() {
        let gone = vanished(
            &set(&["1", "2", "3"]),
            &set(&["5", "6"]),
            &set(&["s1", "s2"]),
            &set(&["1"]),
            &set(&["5"]),
            &set(&["s1"]),
            &set(&["2"]),
        );
        let ids: Vec<_> = gone.iter().map(|one| (one.id.as_str(), one.body)).collect();
        assert_eq!(
            ids,
            [
                ("3", "is no longer your friend"),
                ("6", "turned down your friend request"),
                (
                    "s2",
                    "no longer lists you: it was removed from your servers"
                ),
            ]
        );
    }

    #[test]
    fn an_accepted_request_is_not_a_refusal() {
        let gone = vanished(
            &set(&[]),
            &set(&["5"]),
            &set(&[]),
            &set(&["5"]),
            &set(&[]),
            &set(&[]),
            &set(&[]),
        );
        assert!(gone.is_empty());
    }

    #[test]
    fn the_first_look_only_notes_and_a_later_one_reports() {
        clear();
        let mut app = Application::default();
        app.state.discord_online = true;
        app.state.discord_friends = ["1".to_owned(), "2".to_owned()].into();
        let mut effects = Vec::new();
        RelationshipNotifier.after(&app, &mut effects);
        assert!(effects.is_empty());
        // Unfriending 1 by hand is not reported; 2 vanishing is.
        RelationshipNotifier.action(&Action::ChangeRelationship {
            user: "1".into(),
            change: RelationshipChange::Unfriend,
            location: "ContextMenu",
        });
        app.state.discord_friends = Arc::from(Vec::<String>::new());
        RelationshipNotifier.after(&app, &mut effects);
        assert_eq!(effects.len(), 1);
        assert!(matches!(
            &effects[0],
            Effect::Notify(alert) if alert.body == "is no longer your friend"
        ));
        clear();
    }
}
