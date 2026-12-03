//! HaloCord's people plugins: Last active, Notify user changes,
//! Relationship notifier, Follow user and Bulk friend remove.

use std::sync::Arc;

use yapfast_core::{
    application::{Action, PersonAsk},
    chat::VoicePerson,
    halocord as engine,
};

use super::{change, preview};
use crate::{
    app::App,
    halocord::{Area, Change, PLUGINS, area, changed, chosen, id, person_rows, place},
};

fn turn_on(app: &mut App, id: &str) {
    let plugin = place(id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
}

fn turn_off(app: &mut App, id: &str) {
    let plugin = place(id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
}

fn labels(app: &App, user: &str) -> Vec<String> {
    person_rows(app, user)
        .iter()
        .map(|row| row.label.to_string())
        .collect()
}

/// The preview as a real account with these friends, and its DM "Sam"
/// being friend 900.
fn with_friends(app: &mut App, friends: &[&str]) {
    change(app, |state| {
        state.preview = false;
        state.discord_user = Some("1".into());
        state.discord_friends = friends.iter().map(|id| (*id).to_owned()).collect();
        for room in &mut state.rooms {
            if room.id == "sam" {
                Arc::make_mut(room).person = Some("900".into());
            }
        }
    });
}

#[test]
fn the_people_plugins_are_listed_in_an_area() {
    for plugin in [
        id::LAST_ACTIVE,
        id::NOTIFY_USER_CHANGES,
        id::RELATIONSHIP_NOTIFIER,
        id::FOLLOW_USER,
        id::BULK_FRIEND_REMOVE,
    ] {
        assert!(PLUGINS.iter().any(|one| one.id == plugin), "{plugin}");
        assert_ne!(area(plugin), Area::Other, "{plugin}");
    }
}

#[test]
fn last_active_and_notify_user_changes_add_rows_to_a_persons_menu() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    let someone = "1234567890";
    assert!(!labels(&app, someone).contains(&"Find their last message".to_owned()));
    turn_on(&mut app, id::LAST_ACTIVE);
    turn_on(&mut app, id::NOTIFY_USER_CHANGES);
    let rows = labels(&app, someone);
    assert!(
        rows.contains(&"Find their last message".to_owned()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"Notify about their changes".to_owned()),
        "{rows:?}"
    );
    let _ = chosen(&mut app, "notify-user-changes/start", "", Some(someone));
    assert!(labels(&app, someone).contains(&"Stop notifying about their changes".to_owned()));
    let _ = chosen(&mut app, "notify-user-changes/stop", "", Some(someone));
    turn_off(&mut app, id::LAST_ACTIVE);
    turn_off(&mut app, id::NOTIFY_USER_CHANGES);
    assert!(!labels(&app, someone).contains(&"Notify about their changes".to_owned()));
}

#[test]
fn you_join_the_voice_channel_of_someone_you_follow() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    turn_on(&mut app, id::FOLLOW_USER);
    let someone = "900";
    assert!(labels(&app, someone).contains(&"Follow into voice channels".to_owned()));
    let _ = chosen(&mut app, "follow-user/start", "", Some(someone));
    assert!(labels(&app, someone).contains(&"Stop following".to_owned()));

    let seat = |app: &mut App, lounge: &[&str], games: &[&str]| {
        change(app, |state| {
            for room in &mut state.rooms {
                let who = match room.id.as_str() {
                    "lounge" => lounge,
                    "games" => games,
                    _ => continue,
                };
                let room = Arc::make_mut(room);
                room.voice = true;
                room.people = who
                    .iter()
                    .map(|id| VoicePerson {
                        id: (*id).into(),
                        name: (*id).into(),
                        ..Default::default()
                    })
                    .collect();
            }
        });
    };
    let room = |app: &App| app.client.state().voice.room.clone();
    seat(&mut app, &[], &[]);
    app.client
        .dispatch(Action::RequestJoinVoice("lounge".into()));
    let _ = app.sync();
    assert_eq!(room(&app).as_deref(), Some("lounge"));
    // They join Games: so do you.
    seat(&mut app, &[], &[someone]);
    assert_eq!(room(&app).as_deref(), Some("games"));
    // Stopped, they go back and you stay.
    let _ = chosen(&mut app, "follow-user/stop", "", Some(someone));
    app.client
        .dispatch(Action::RequestJoinVoice("lounge".into()));
    // In a call already, Yapfast asks before it moves you, as Discord does.
    app.client.dispatch(Action::ConfirmVoiceSwitch);
    let _ = app.sync();
    seat(&mut app, &[], &[someone]);
    assert_eq!(room(&app).as_deref(), Some("lounge"));
    turn_off(&mut app, id::FOLLOW_USER);
}

#[test]
fn bulk_friend_remove_asks_about_each_friend_and_a_no_stops_it() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    engine::bulk_friend_remove::clear();
    with_friends(&mut app, &["900", "901"]);
    assert!(
        !labels(&app, "900").contains(&"Add to the removal list".to_owned()),
        "off"
    );
    turn_on(&mut app, id::BULK_FRIEND_REMOVE);
    assert!(labels(&app, "900").contains(&"Add to the removal list".to_owned()));
    assert!(
        !labels(&app, "5555").contains(&"Add to the removal list".to_owned()),
        "only friends"
    );
    let _ = chosen(&mut app, "bulk-friend-remove/toggle", "", Some("900"));
    let rows = labels(&app, "900");
    assert!(
        rows.contains(&"Take off the removal list".to_owned()),
        "{rows:?}"
    );
    assert!(
        rows.contains(&"Remove 1 picked friend".to_owned()),
        "{rows:?}"
    );
    let _ = chosen(&mut app, "bulk-friend-remove/toggle", "", Some("901"));
    assert!(labels(&app, "900").contains(&"Remove 2 picked friends".to_owned()));

    // Nobody is removed yet: the run starts with a question.
    let _ = chosen(&mut app, "bulk-friend-remove/run", "", Some("900"));
    let asked = app
        .client
        .state()
        .person_dialog
        .as_ref()
        .map(|dialog| (dialog.user.clone(), dialog.ask));
    assert_eq!(asked, Some(("900".to_owned(), PersonAsk::Unfriend)));
    assert!(
        app.client
            .state()
            .discord_friends
            .contains(&"900".to_owned())
    );
    // While it is open, the next waits.
    let _ = app.sync();
    assert_eq!(
        app.client
            .state()
            .person_dialog
            .as_ref()
            .map(|d| d.user.as_str()),
        Some("900")
    );
    // A no ends the run: 901 is never asked.
    app.client.dispatch(Action::ClosePersonDialog);
    let _ = app.sync();
    assert!(app.client.state().person_dialog.is_none());
    assert!(!engine::bulk_friend_remove::running());
    assert!(
        app.client
            .state()
            .discord_friends
            .contains(&"901".to_owned())
    );
    turn_off(&mut app, id::BULK_FRIEND_REMOVE);
}

#[test]
fn bulk_friend_remove_passes_by_a_friend_it_cannot_ask_about() {
    let (mut app, _folder) = preview();
    let _alone = super::plugin_alone();
    engine::bulk_friend_remove::clear();
    with_friends(&mut app, &["900", "901"]);
    turn_on(&mut app, id::BULK_FRIEND_REMOVE);
    // 901 has no name to ask with.
    let _ = chosen(&mut app, "bulk-friend-remove/toggle", "", Some("901"));
    let _ = chosen(&mut app, "bulk-friend-remove/run", "", Some("901"));
    assert!(app.client.state().person_dialog.is_none());
    assert!(!engine::bulk_friend_remove::running(), "moved past");
    turn_off(&mut app, id::BULK_FRIEND_REMOVE);
}
