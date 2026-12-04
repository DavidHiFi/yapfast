//! Server plugins ported from HaloCord: Mute all servers, New server
//! settings and Account panel server profile.

use yapfast_core::{
    application::{AppState, Navigation},
    halocord::{self as engine, new_guild_settings::Defaults},
};

use super::{Kind, Plugin, Setting, id};

pub(super) const MUTE_ALL_SERVERS: Plugin = Plugin {
    id: id::MUTE_ALL_SERVERS,
    name: "Mute all servers",
    about: "Adds two rows to a server's menu: one mutes every server for good, holds back @everyone and role mentions, and marks everything read; the other lifts the mutes again.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: Some(&engine::mute_all_servers::MuteAllServers),
};

const fn on_switch(key: &'static str, heading: &'static str, note: &'static str) -> Setting {
    Setting {
        key,
        heading,
        note,
        kind: Kind::Switch {
            unless_changed: true,
        },
    }
}

pub(super) const NEW_GUILD_SETTINGS: Plugin = Plugin {
    id: id::NEW_GUILD_SETTINGS,
    name: "New server settings",
    about: "A server you join while Yapfast is open gets the notification settings you pick here, once. Every server's menu also gets Apply new server settings, to set them on a server you already have.",
    on_at_first: false,
    settings: &[
        on_switch(
            "mute",
            "Mute the server",
            "Mutes a new server for good, so its messages don't mark the rail.",
        ),
        Setting {
            key: "level",
            heading: "MESSAGES THAT NOTIFY",
            note: "Which messages notify you in a new server.",
            kind: Kind::Choice {
                names: &[
                    "All messages",
                    "Only @mentions",
                    "Nothing",
                    "Server default",
                ],
                values: &[0, 1, 2, 3],
                unless_changed: 1,
            },
        },
        on_switch(
            "everyone",
            "Hold back @everyone and @here",
            "A new server doesn't notify you for @everyone and @here.",
        ),
        on_switch(
            "roles",
            "Hold back role mentions",
            "A new server doesn't notify you for role mentions.",
        ),
        on_switch(
            "show_all",
            "Show all channels",
            "A new server lists every channel, including the ones you could mute away.",
        ),
    ],
    apply: |kept, plugin| {
        let flag = |at: usize| kept.flag(plugin, &plugin.settings[at]);
        engine::new_guild_settings::set(kept.on(plugin).then(|| Defaults {
            mute: flag(0),
            level: kept.choice(plugin, &plugin.settings[1]),
            everyone: flag(2),
            roles: flag(3),
            show_all: flag(4),
        }));
    },
    hooks: Some(&engine::new_guild_settings::NewGuildSettings),
};

pub(super) const ACCOUNT_SERVER_PROFILE: Plugin = Plugin {
    id: id::ACCOUNT_SERVER_PROFILE,
    name: "Account panel server profile",
    about: "While a server is open, the account panel's profile row reads Edit server profile and opens your profile for that server. Your account profile stays under Settings.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

/// The server the window is in, while Account panel server profile is on
/// and a server (not the DM home or Favorites) is open.
pub fn profile_server(state: &AppState, on: bool) -> Option<String> {
    match &state.navigation {
        Navigation::Server(server) if on => Some(server.clone()),
        _ => None,
    }
}

/// Hook, after each message: servers that show up in the list after the
/// first get New server settings' defaults, once.
pub fn new_servers(app: &mut crate::app::App) -> iced::Task<crate::app::Message> {
    if app.client.state().preview || !app.layout.halocord.is(id::NEW_GUILD_SETTINGS) {
        return iced::Task::none();
    }
    let servers: Vec<String> = app
        .client
        .state()
        .servers
        .iter()
        .map(|server| server.id.clone())
        .collect();
    let actions = engine::new_guild_settings::fresh(&servers);
    if actions.is_empty() {
        return iced::Task::none();
    }
    for action in actions {
        app.client.dispatch(action);
    }
    app.sync()
}
