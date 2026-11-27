//! Plugins ported from the old HaloCord that fit no other area's file:
//! Platform emulator and No bullet points.

use yapfast_core::{halocord as engine, yapfast_discord};

use yapfast_core::chat::ProfileConnection;

use super::{Kind, Plugin, Setting, id};
use crate::ctx::Ctx;

pub(super) const NO_BULLETS: Plugin = Plugin {
    id: id::NO_BULLETS,
    name: "No bullet points",
    about: "A line you start with a dash, star or plus and a space goes up with that mark kept as typed, so Discord doesn't turn it into a list. Code blocks stay as they are. The one EquiTweaks tweak Yapfast doesn't already have.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| engine::no_bullets::set(kept.on(plugin)),
    hooks: None,
};

pub(super) const PLATFORM_EMULATOR: Plugin = Plugin {
    id: id::PLATFORM_EMULATOR,
    name: "Platform emulator",
    about: "Signs in to Discord as another app (Windows, Android, a console...) instead of Yapfast's own, from the next connection on. Turn it off or restart to be yourself again. Discord may not like a client that says it is another app.",
    on_at_first: false,
    settings: &[Setting {
        key: "app",
        heading: "SIGN IN AS",
        note: "Takes effect the next time Yapfast connects, such as after a restart.",
        kind: Kind::Choice {
            names: &[
                "Windows",
                "Linux",
                "macOS",
                "Android",
                "iPhone",
                "Xbox",
                "PlayStation",
                "Web",
            ],
            values: &[0, 1, 2, 3, 4, 5, 6, 7],
            unless_changed: 0,
        },
    }],
    apply: |kept, plugin| {
        yapfast_discord::halocord::set_platform(
            kept.on(plugin)
                .then(|| kept.value(plugin, &plugin.settings[0]) as usize),
        );
    },
    hooks: None,
};

pub(super) const FAKE_CONNECTIONS: Plugin = Plugin {
    id: id::FAKE_CONNECTIONS,
    name: "Fake connections",
    about: "Adds accounts you write to the Connections of your own profile, as you see it in this client. Nobody else sees them and nothing goes to Discord.",
    on_at_first: false,
    settings: &[Setting {
        key: "list",
        heading: "Connections",
        note: "One or more, split by semicolons: service|name|link, such as github|DavidHiFi|https://github.com/DavidHiFi; twitch|david. The link is optional.",
        kind: Kind::Text {
            placeholder: "github|name|https://github.com/name",
            unless_changed: "",
        },
    }],
    apply: |_, _| {},
    hooks: None,
};

/// The connections `text` writes: `service|name|link` each, split by
/// semicolons. A line without a service or a name is skipped, and a link
/// that isn't a web address is left out.
pub fn parse_connections(text: &str) -> Vec<ProfileConnection> {
    text.split(';')
        .filter_map(|entry| {
            let mut parts = entry.split('|').map(str::trim);
            let kind = parts.next()?.to_lowercase();
            let name = parts.next()?;
            if kind.is_empty() || name.is_empty() {
                return None;
            }
            let url = parts
                .next()
                .filter(|link| link.starts_with("https://") || link.starts_with("http://"))
                .map(str::to_owned);
            Some(ProfileConnection {
                kind,
                name: name.to_owned(),
                url,
                ..Default::default()
            })
        })
        .collect()
}

/// Hook: the connections Fake connections adds to a profile, when it is
/// your own and the plugin is on.
pub fn fake_connections(cx: Ctx<'_>, own: bool) -> Vec<ProfileConnection> {
    let kept = &cx.layout.halocord;
    if !own || !kept.on(&FAKE_CONNECTIONS) {
        return Vec::new();
    }
    parse_connections(kept.text(&FAKE_CONNECTIONS, &FAKE_CONNECTIONS.settings[0]))
}
