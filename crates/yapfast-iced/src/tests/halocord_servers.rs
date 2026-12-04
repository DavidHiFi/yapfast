//! HaloCord's server plugins: Mute all servers and New server settings in
//! a server's menu, New server settings for a server that shows up, and
//! Account panel server profile in the account popover.

use std::sync::Arc;

use iced::Point;
use yapfast_core::{
    application::{Action, Navigation},
    chat::{ChatServer, Command, DiscordCommand, Muting, NotificationChange, NotifyLevel},
};

use super::{interact, server::discord_server, shows};
use crate::{
    app::{App, Message},
    halocord::{
        ACCOUNT_SERVER_PROFILE, Change, MUTE_ALL_SERVERS, NEW_GUILD_SETTINGS, changed, place,
    },
    status::Event as StatusEvent,
};

const SERVER: &str = "discord:10";

fn switch(app: &mut App, id: &str) {
    let plugin = place(id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
}

fn labels(app: &App) -> Vec<String> {
    app.win
        .menu
        .as_ref()
        .map(|menu| menu.rows.iter().map(|row| row.label.to_string()).collect())
        .unwrap_or_default()
}

/// The notification changes sent to Discord since this was last asked.
fn notifications(app: &mut App) -> Vec<(String, NotificationChange)> {
    std::mem::take(&mut app.client.sent)
        .into_iter()
        .filter_map(|command| match command {
            Command::Discord(DiscordCommand::Notifications { place, change }) => {
                Some((place, change))
            }
            _ => None,
        })
        .collect()
}

fn open_server_menu(app: &mut App) {
    let _ = crate::place_menus::open_place_menu(app, SERVER, Point::new(100.0, 100.0), false);
}

#[test]
fn mute_all_servers_adds_its_row_and_mutes_the_server() {
    let (mut app, _folder) = discord_server(0, |_, _| {});
    let _alone = super::plugin_alone();
    open_server_menu(&mut app);
    assert!(!labels(&app).contains(&"Mute all servers and mark read".to_owned()));
    switch(&mut app, MUTE_ALL_SERVERS);
    open_server_menu(&mut app);
    assert!(labels(&app).contains(&"Mute all servers and mark read".to_owned()));
    let _ = notifications(&mut app);
    interact(&mut app, |ui| {
        ui.click("Mute all servers and mark read").expect("the row");
    });
    let sent = notifications(&mut app);
    assert!(
        sent.contains(&(SERVER.to_owned(), NotificationChange::Mute(Muting::Always))),
        "{sent:?}"
    );
    assert!(sent.contains(&(
        SERVER.to_owned(),
        NotificationChange::SuppressEveryone(true)
    )));
}

#[test]
fn apply_new_server_settings_sets_the_chosen_defaults() {
    let (mut app, _folder) = discord_server(0, |_, _| {});
    let _alone = super::plugin_alone();
    switch(&mut app, NEW_GUILD_SETTINGS);
    open_server_menu(&mut app);
    assert!(labels(&app).contains(&"Apply new server settings".to_owned()));
    let _ = notifications(&mut app);
    interact(&mut app, |ui| {
        ui.click("Apply new server settings").expect("the row");
    });
    let sent = notifications(&mut app);
    // Muted, Only @mentions, no @everyone and no role mentions, as the
    // plugin starts.
    for change in [
        NotificationChange::Mute(Muting::Always),
        NotificationChange::Level(Some(NotifyLevel::Mentions)),
        NotificationChange::SuppressEveryone(true),
        NotificationChange::SuppressRoles(true),
    ] {
        assert!(sent.contains(&(SERVER.to_owned(), change)), "{sent:?}");
    }
}

#[test]
fn a_server_that_shows_up_gets_the_new_server_settings_once() {
    let (mut app, _folder) = discord_server(0, |_, _| {});
    let _alone = super::plugin_alone();
    switch(&mut app, NEW_GUILD_SETTINGS);
    // The servers there already are.
    let _ = crate::halocord::new_servers(&mut app);
    assert!(notifications(&mut app).is_empty());
    super::change(&mut app, |state| {
        state.servers.push(Arc::new(ChatServer {
            id: "discord:77".into(),
            name: "Fresh".into(),
            discord: true,
            ..Default::default()
        }));
    });
    let _ = crate::halocord::new_servers(&mut app);
    let first = notifications(&mut app);
    assert!(
        first.iter().any(|(place, _)| place == "discord:77"),
        "{first:?}"
    );
    assert!(first.iter().all(|(place, _)| place != SERVER));
    let _ = crate::halocord::new_servers(&mut app);
    assert!(notifications(&mut app).is_empty(), "once");
}

#[test]
fn the_account_panel_edits_the_profile_of_the_open_server() {
    let (mut app, _folder) = discord_server(0, |_, _| {});
    let _alone = super::plugin_alone();
    app.client
        .dispatch(Action::Navigate(Navigation::Server(SERVER.into())));
    let _ = app.sync();
    let _ = app.update(Message::Status(StatusEvent::Toggle));
    assert!(shows(&app, "Edit Profile"), "off: the account's own");
    assert!(!shows(&app, "Edit server profile"));
    switch(&mut app, ACCOUNT_SERVER_PROFILE);
    assert!(shows(&app, "Edit server profile"));
    assert!(!shows(&app, "Edit Profile"));
    assert_eq!(
        crate::halocord::profile_server(app.client.state(), true).as_deref(),
        Some(SERVER)
    );
    assert!(crate::halocord::profile_server(app.client.state(), false).is_none());
}
