//! The people plugins that need the window: what they add to a person's
//! menu and what they do when the window's lists change.
//!
//! - Last active, Notify user changes and Relationship notifier work in the
//!   core (`yapfast-core/src/halocord/`), so only their entries live here.
//! - Follow user: "Follow into voice channels" in someone's menu; whenever
//!   they join a voice channel, so do you.
//! - Bulk friend remove: pick friends from their menus, then "Remove N
//!   picked friends" asks about each one in turn with Yapfast's own Unfriend
//!   question.

use std::{borrow::Cow, collections::BTreeSet, sync::Mutex};

use iced::Task;
use yapfast_core::{
    application::{Action, PersonAsk, Relation},
    halocord as engine,
};

use super::{Kind, Plugin, Setting, id, kept::off};
use crate::{
    app::{App, Message},
    menus::{MenuAct, MenuRow},
    pictures::Icon,
};

pub(super) const LAST_ACTIVE: Plugin = Plugin {
    id: id::LAST_ACTIVE,
    name: "Last active",
    about: "\"Find their last message\" in someone's menu searches the open chat for what they wrote last; the top result is it, and a click jumps there.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: Some(&engine::last_active::LastActive),
};

pub(super) const NOTIFY_USER_CHANGES: Plugin = Plugin {
    id: id::NOTIFY_USER_CHANGES,
    name: "Notify user changes",
    about: "\"Notify about their changes\" in someone's menu watches them: a notification says when they come online, go offline, or join, move between or leave a voice channel. It sees what Yapfast already holds, so a person's online state needs a DM with them. Who is watched lasts until Yapfast closes.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            engine::watch_user::clear();
        }
    },
    hooks: Some(&engine::watch_user::WatchUser),
};

pub(super) const RELATIONSHIP_NOTIFIER: Plugin = Plugin {
    id: id::RELATIONSHIP_NOTIFIER,
    name: "Relationship notifier",
    about: "A notification says when someone stops being your friend, turns down a friend request you sent, or when a server or group no longer lists you. What you do yourself isn't reported, and nothing that happened while Yapfast was closed is.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            engine::relationship_notifier::clear();
        }
    },
    hooks: Some(&engine::relationship_notifier::RelationshipNotifier),
};

pub(super) const FOLLOW_USER: Plugin = Plugin {
    id: id::FOLLOW_USER,
    name: "Follow user",
    about: "\"Follow into voice channels\" in someone's menu: while you're in a voice channel, you join theirs whenever they join or move to another. \"Stop following\" ends it; who you follow lasts until Yapfast closes.",
    on_at_first: false,
    settings: &[off(
        "idle",
        "Join even when you're not in a voice channel",
        "Off, you only follow them from one voice channel to another. On, you also join when you're in none.",
    )],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            followed(|set| set.clear());
            last_asked(|room| *room = None);
        }
    },
    hooks: None,
};

pub(super) const BULK_FRIEND_REMOVE: Plugin = Plugin {
    id: id::BULK_FRIEND_REMOVE,
    name: "Bulk friend remove",
    about: "\"Add to the removal list\" in a friend's menu picks them; \"Remove N picked friends\" then asks about each one in turn, with Yapfast's own Unfriend question. Nobody is removed without a yes, and a no ends the rest.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            engine::bulk_friend_remove::clear();
        }
    },
    hooks: Some(&engine::bulk_friend_remove::BulkFriendRemove),
};

/// Who is followed into voice channels.
static FOLLOWED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// The voice channel Follow user last asked to join, so one move is asked
/// once.
static LAST_ASKED: Mutex<Option<String>> = Mutex::new(None);

fn followed<T>(with: impl FnOnce(&mut BTreeSet<String>) -> T) -> T {
    with(&mut FOLLOWED.lock().unwrap_or_else(|held| held.into_inner()))
}

fn last_asked<T>(with: impl FnOnce(&mut Option<String>) -> T) -> T {
    with(&mut LAST_ASKED.lock().unwrap_or_else(|held| held.into_inner()))
}

/// Hook 5: the people plugins' rows for a person's menu.
pub fn rows(app: &App, user: &str) -> Vec<MenuRow> {
    if user.parse::<u64>().is_err() {
        return Vec::new();
    }
    let kept = &app.layout.halocord;
    let relation = app.client.state().relation(user);
    let mut rows = Vec::new();
    let mut row = |label: &'static str, icon: Icon, plugin: &str, action: &str| {
        let row = MenuRow::new(MenuAct::Plugin, label, icon).key(format!("{plugin}/{action}"));
        rows.push(row);
    };
    if kept.is(id::FOLLOW_USER) && relation != Relation::Me {
        if followed(|set| set.contains(user)) {
            row("Stop following", Icon::Headphones, id::FOLLOW_USER, "stop");
        } else {
            row(
                "Follow into voice channels",
                Icon::Headphones,
                id::FOLLOW_USER,
                "start",
            );
        }
    }
    if kept.is(id::BULK_FRIEND_REMOVE) && relation == Relation::Friend {
        if engine::bulk_friend_remove::picked(user) {
            row(
                "Take off the removal list",
                Icon::UserMinus,
                id::BULK_FRIEND_REMOVE,
                "toggle",
            );
        } else {
            row(
                "Add to the removal list",
                Icon::UserMinus,
                id::BULK_FRIEND_REMOVE,
                "toggle",
            );
        }
        let count = engine::bulk_friend_remove::count();
        if count > 0 && !engine::bulk_friend_remove::running() {
            row("", Icon::UserX, id::BULK_FRIEND_REMOVE, "run");
            if let Some(last) = rows.last_mut() {
                last.label = Cow::Owned(match count {
                    1 => "Remove 1 picked friend".to_owned(),
                    count => format!("Remove {count} picked friends"),
                });
            }
        }
    }
    rows
}

/// Whether `key` is one of this file's rows.
pub fn owns(key: &str) -> bool {
    [id::FOLLOW_USER, id::BULK_FRIEND_REMOVE]
        .iter()
        .any(|plugin| {
            key.strip_prefix(plugin)
                .is_some_and(|rest| rest.starts_with('/'))
        })
}

/// What a pick of one of this file's rows does.
pub fn pick(app: &mut App, key: &str, user: &str) -> Option<Task<Message>> {
    match key.split_once('/')? {
        (id::FOLLOW_USER, "start") => {
            followed(|set| set.insert(user.to_owned()));
        }
        (id::FOLLOW_USER, "stop") => {
            followed(|set| set.remove(user));
            last_asked(|room| *room = None);
        }
        (id::BULK_FRIEND_REMOVE, "toggle") => engine::bulk_friend_remove::toggle(user),
        (id::BULK_FRIEND_REMOVE, "run") => engine::bulk_friend_remove::start(),
        _ => return None,
    }
    Some(app.sync())
}

/// Hook: the state changed (`sync.rs`). Follow user goes after the people
/// followed, and Bulk friend remove asks about the next friend.
pub fn follow_user(app: &mut App) {
    follow(app);
    ask_next(app);
}

/// The voice channel to join to be with a followed person, when there is one.
fn follow_target(app: &App) -> Option<String> {
    let kept = &app.layout.halocord;
    let state = app.client.state();
    let mine = state.voice.room.as_deref();
    if mine.is_none() && !kept.flag(&FOLLOW_USER, &FOLLOW_USER.settings[0]) {
        return None;
    }
    let who = followed(|set| set.clone());
    if who.is_empty() {
        return None;
    }
    let with = |room: &yapfast_core::chat::ChatRoom| {
        room.voice && room.people.iter().any(|person| who.contains(&person.id))
    };
    // Already with one of them.
    if state
        .rooms
        .iter()
        .any(|room| Some(room.id.as_str()) == mine && with(room))
    {
        return None;
    }
    state
        .rooms
        .iter()
        .find(|room| with(room) && !room.join_locked && Some(room.id.as_str()) != mine)
        .map(|room| room.id.clone())
}

fn follow(app: &mut App) {
    if !app.layout.halocord.is(id::FOLLOW_USER) {
        return;
    }
    let target = follow_target(app);
    let new = last_asked(|last| match &target {
        Some(room) if last.as_deref() != Some(room.as_str()) => {
            *last = Some(room.clone());
            true
        }
        Some(_) => false,
        None => {
            *last = None;
            false
        }
    });
    if let Some(room) = target.filter(|_| new) {
        app.client.dispatch(Action::RequestJoinVoice(room));
        app.client.dispatch(Action::ConfirmVoiceSwitch);
    }
}

/// Opens Yapfast's Unfriend question for the next picked friend, once the
/// last one is answered. A person who isn't a friend any more is passed by.
fn ask_next(app: &mut App) {
    use engine::bulk_friend_remove as bulk;
    if !bulk::running() {
        return;
    }
    if !app.layout.halocord.is(id::BULK_FRIEND_REMOVE) {
        bulk::clear();
        return;
    }
    while let Some(user) = bulk::next(app.client.state().person_dialog.is_some()) {
        if app.client.state().relation(&user) == Relation::Friend {
            app.client.dispatch(Action::AskPerson {
                user,
                ask: PersonAsk::Unfriend,
                location: "ContextMenu",
            });
        }
        if app.client.state().person_dialog.is_some() {
            return;
        }
        bulk::skipped();
    }
}
