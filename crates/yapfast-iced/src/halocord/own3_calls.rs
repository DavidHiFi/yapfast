//! Call plugins from the old web HaloCord's HaloCalls, ported by own3:
//!
//! - Rejoin after restart: the call you're in is kept, and a start that finds
//!   one you didn't leave goes back in. The remembering and the rules are the
//!   core's `halocord/last_call.rs`; this file reads the call off the client's
//!   state on each sync and joins.
//!
//! The call tiles' looks (corner radius, avatars, glow, banners) were the web
//! page's CSS and have no part in Yapfast's own call view, so they aren't here.

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use yapfast_core::{
    application::Action,
    halocord::last_call::{Listed, Memory, Rules, Verdict},
};

use super::{Kept, Kind, Plugin, Setting, id};
use crate::app::App;

pub(super) const HALO_CALLS_REJOIN: Plugin = Plugin {
    id: id::HALO_CALLS_REJOIN,
    name: "Rejoin calls",
    about: "Remembers the call you're in. If Yapfast closes or restarts while you're still in it, it goes back in when it opens again, once the wait below is up.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "delay",
            heading: "WAIT BEFORE REJOINING",
            note: "Seconds after Yapfast connects before it goes back in.",
            kind: Kind::Slider {
                most: 30,
                step: 1,
                unit: " s",
                unless_changed: 2,
            },
        },
        Setting {
            key: "timeout",
            heading: "GIVE UP AFTER",
            note: "The longest Yapfast may have been closed and still rejoin.",
            kind: Kind::Choice {
                names: &[
                    "15 seconds",
                    "30 seconds",
                    "1 minute",
                    "2 minutes",
                    "5 minutes",
                ],
                values: &[15, 30, 60, 120, 300],
                unless_changed: 30,
            },
        },
        Setting {
            key: "skip",
            heading: "DON'T REJOIN AN EMPTY CALL IN",
            note: "A call with nobody else in it by now is let go, in DMs, in servers, in both, or never.",
            kind: Kind::Choice {
                names: &["Both", "DMs", "Servers", "Never"],
                values: &[1, 2, 3, 0],
                unless_changed: 1,
            },
        },
        Setting {
            key: "dms",
            heading: "Only rejoin DM calls",
            note: "A call in a server channel is let go.",
            kind: Kind::Switch {
                unless_changed: false,
            },
        },
    ],
    apply: |_, _| {},
    hooks: None,
};

/// What this run knows of the last call, opened from the data folder the first
/// time it's needed (before anything overwrites it).
static MEMORY: Mutex<Option<(PathBuf, Memory)>> = Mutex::new(None);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn rules(kept: &Kept) -> Rules {
    let number = |key: &str| {
        let setting = HALO_CALLS_REJOIN
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .expect("a Rejoin calls setting");
        kept.value(&HALO_CALLS_REJOIN, setting)
    };
    let skip = number("skip");
    Rules {
        delay: u64::from(number("delay")),
        timeout: u64::from(number("timeout")),
        dms_only: number("dms") != 0,
        skip_empty_dms: matches!(skip, 1 | 2),
        skip_empty_servers: matches!(skip, 1 | 3),
    }
}

/// Hook: the state changed (`sync.rs`). Keeps the call this account is in, and
/// goes back into the one a closed Yapfast left going.
pub fn rejoin_call(app: &mut App) {
    if !app.layout.halocord.is(id::HALO_CALLS_REJOIN) {
        return;
    }
    let state = app.client.state();
    // A dropped connection clears the call too, which isn't leaving it.
    if !state.discord_online {
        return;
    }
    let root = app.client.root().to_path_buf();
    let mut held = MEMORY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if held.as_ref().is_none_or(|(path, _)| *path != root) {
        let memory = Memory::open(&root);
        *held = Some((root, memory));
    }
    let Some((_, memory)) = held.as_mut() else {
        return;
    };
    let now = now();
    let mine = state.voice.room.as_deref();
    memory.note(mine, now);
    if mine.is_some() || !memory.waiting() {
        return;
    }
    let listed = memory
        .saved()
        .and_then(|saved| state.rooms.iter().find(|room| room.id == saved.room))
        .filter(|room| room.voice || room.direct)
        .map(|room| {
            // The server may list this account's old session for a moment, so
            // it isn't counted as someone else.
            let me = |name: &str| {
                [state.account.as_deref(), state.account_username.as_deref()].contains(&Some(name))
            };
            Listed {
                direct: room.direct,
                others: room
                    .people
                    .iter()
                    .filter(|person| !me(&person.name))
                    .count(),
            }
        });
    let room = memory.saved().map(|saved| saved.room.clone());
    let verdict = memory.verdict(now, rules(&app.layout.halocord), listed);
    drop(held);
    if let (Verdict::Join, Some(room)) = (verdict, room) {
        app.client.dispatch(Action::RequestJoinVoice(room));
        app.client.dispatch(Action::ConfirmVoiceSwitch);
    }
}
