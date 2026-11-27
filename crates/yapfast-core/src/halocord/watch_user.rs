//! Notify user changes: "Notify about their changes" in a Discord user's
//! menu watches them, and a notification says when they come online, go
//! offline, join a voice channel, move to another or leave it. Who is watched
//! lasts until Yapfast closes. "Stop notifying" in the same menu ends it.
//!
//! What it sees is what the app already holds: a person's presence comes
//! from their DM (so it needs one open), their voice channel from the
//! servers' voice lists. Nothing extra is asked of Discord.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use super::{Hooks, Picked, discord_user};
use crate::{
    application::{Application, Effect},
    chat::{Alert, ChatRoom, Presence},
};

pub struct WatchUser;

/// What was last seen of a watched person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Seen {
    /// Whether they were around; none while no DM of theirs says.
    online: Option<bool>,
    /// The voice channel they were in, as its room id and name.
    voice: Option<(String, String)>,
}

#[derive(Default)]
struct Watch {
    users: BTreeSet<String>,
    seen: BTreeMap<String, Seen>,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch {
    users: BTreeSet::new(),
    seen: BTreeMap::new(),
});

fn watch<T>(with: impl FnOnce(&mut Watch) -> T) -> T {
    with(&mut WATCH.lock().unwrap_or_else(|held| held.into_inner()))
}

/// Whether `user` is being watched.
pub fn watched(user: &str) -> bool {
    watch(|held| held.users.contains(user))
}

/// Forgets everyone watched, as switching the plugin off does.
pub fn clear() {
    watch(|held| *held = Watch::default());
}

impl Hooks for WatchUser {
    fn id(&self) -> &'static str {
        "notify-user-changes"
    }

    fn person_menu(&self, user: &str) -> Vec<(&'static str, &'static str)> {
        let Some(user) = discord_user(user) else {
            return Vec::new();
        };
        if watched(user) {
            vec![("stop", "Stop notifying about their changes")]
        } else {
            vec![("start", "Notify about their changes")]
        }
    }

    fn person_pick(&self, action: &str, user: &str) -> Picked {
        if let Some(user) = discord_user(user) {
            watch(|held| match action {
                "start" => {
                    held.users.insert(user.to_owned());
                }
                "stop" => {
                    held.users.remove(user);
                    held.seen.remove(user);
                }
                _ => {}
            });
        }
        Picked::default()
    }

    fn after(&self, app: &Application, effects: &mut Vec<Effect>) {
        let state = &app.state;
        if !state.discord_online {
            return;
        }
        let users: Vec<String> = watch(|held| held.users.iter().cloned().collect());
        for user in users {
            let now = look(&state.rooms, &user);
            let name = name_of(&state.rooms, &user);
            let before = watch(|held| held.seen.insert(user.clone(), now.clone()));
            let Some(before) = before else { continue };
            for body in changes(&before, &now) {
                effects.push(Effect::Notify(Alert {
                    room: now
                        .voice
                        .as_ref()
                        .map_or_else(String::new, |(id, _)| id.clone()),
                    title: name.clone(),
                    body,
                    picture: None,
                    call: false,
                    mention: false,
                }));
            }
        }
    }
}

/// How `user` stands in the rooms the app holds.
fn look(rooms: &[std::sync::Arc<ChatRoom>], user: &str) -> Seen {
    let online = rooms
        .iter()
        .find(|room| room.direct && room.person.as_deref() == Some(user))
        .and_then(|room| room.presence)
        .map(|presence| presence != Presence::Offline);
    let voice = rooms
        .iter()
        .find(|room| room.voice && room.people.iter().any(|person| person.id == user))
        .map(|room| (room.id.clone(), room.name.clone()));
    Seen { online, voice }
}

/// What to call `user`: their DM's name, else the name in a voice list.
fn name_of(rooms: &[std::sync::Arc<ChatRoom>], user: &str) -> String {
    rooms
        .iter()
        .find(|room| room.direct && room.person.as_deref() == Some(user))
        .map(|room| room.name.clone())
        .or_else(|| {
            rooms
                .iter()
                .flat_map(|room| room.people.iter())
                .find(|person| person.id == user)
                .map(|person| person.name.clone())
        })
        .unwrap_or_else(|| "Someone you watch".to_owned())
}

/// What changed between two looks, in words for a notification.
fn changes(before: &Seen, now: &Seen) -> Vec<String> {
    let mut said = Vec::new();
    match (before.online, now.online) {
        (Some(false), Some(true)) => said.push("came online".to_owned()),
        (Some(true), Some(false)) => said.push("went offline".to_owned()),
        _ => {}
    }
    match (&before.voice, &now.voice) {
        (None, Some((_, name))) => said.push(format!("joined the voice channel {name}")),
        (Some((_, name)), None) => said.push(format!("left the voice channel {name}")),
        (Some((was, _)), Some((is, name))) if was != is => {
            said.push(format!("moved to the voice channel {name}"));
        }
        _ => {}
    }
    said
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{
        application::Action,
        chat::VoicePerson,
        halocord::{person_menu, person_pick, plug},
    };

    /// The preview's rooms, with its DM "Sam" being person 900 in `presence`
    /// and its voice channel "Lounge" holding `people`.
    fn app_with(presence: Presence, people: &[&str]) -> Application {
        let mut app = Application::default();
        app.dispatch(Action::Preview);
        app.state.discord_online = true;
        for room in &mut app.state.rooms {
            let room = Arc::make_mut(room);
            match room.id.as_str() {
                "sam" => {
                    room.person = Some("900".into());
                    room.presence = Some(presence);
                }
                "lounge" => {
                    room.people = people
                        .iter()
                        .map(|id| VoicePerson {
                            id: (*id).into(),
                            name: "Sam".into(),
                            ..VoicePerson::default()
                        })
                        .collect();
                }
                _ => {}
            }
        }
        app
    }

    #[test]
    fn says_what_changed_in_words() {
        let off = Seen {
            online: Some(false),
            voice: None,
        };
        let on = Seen {
            online: Some(true),
            voice: Some(("v1".into(), "Lounge".into())),
        };
        assert_eq!(
            changes(&off, &on),
            ["came online", "joined the voice channel Lounge"]
        );
        assert_eq!(
            changes(&on, &off),
            ["went offline", "left the voice channel Lounge"]
        );
        let moved = Seen {
            online: Some(true),
            voice: Some(("v2".into(), "Games".into())),
        };
        assert_eq!(changes(&on, &moved), ["moved to the voice channel Games"]);
        assert!(changes(&on, &on).is_empty());
        // No DM says whether they're around: that alone is no change.
        let unknown = Seen::default();
        assert!(changes(&unknown, &off).is_empty());
    }

    #[test]
    fn a_watched_person_raises_a_notification_when_they_come_online() {
        clear();
        plug(&WatchUser, true);
        assert_eq!(
            person_menu("900"),
            [(
                "notify-user-changes/start".to_owned(),
                "Notify about their changes"
            )]
        );
        person_pick("notify-user-changes/start", "900");
        assert_eq!(
            person_menu("900")[0].1,
            "Stop notifying about their changes"
        );

        let mut effects = Vec::new();
        WatchUser.after(&app_with(Presence::Offline, &[]), &mut effects);
        assert!(effects.is_empty(), "the first look only notes");

        WatchUser.after(&app_with(Presence::Online, &["900"]), &mut effects);
        let bodies: Vec<_> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Notify(alert) => Some(alert.body.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(bodies, ["came online", "joined the voice channel Lounge"]);

        person_pick("notify-user-changes/stop", "900");
        assert!(!watched("900"));
        clear();
    }
}
