//! Voice plugins from the old web HaloCord, ported by own3:
//!
//! - Mic spam guard: someone who stays extremely loud is muted for you until
//!   they've been quieter a while; Balance volumes also moves each voice
//!   towards one level. The work is in the core's `halocord/mic_guard.rs`,
//!   in the call's own mixing, so only the entry lives here.
//! - Stereo guard: someone sending stereo or hard-panned sound (a music bot
//!   spoofing, an earrape trick, a mic left in stereo) is held silent for you
//!   until their sound is centred again; the work is the core's
//!   `halocord/stereo_guard.rs`.
//!
//! - Voice state fix: sends this account's mute and deafen again when Discord
//!   keeps showing them wrong (the core's `halocord/voice_state_fix.rs`).
//! - Auto camera off: the camera goes off when the server's owner, an admin
//!   or a moderator joins the call (the core's `halocord/auto_cam_off.rs`).
//!
//! The two guards can spare friends and tell what they did, as the web plugins' toasts
//! did; the core's `halocord/guard_notices.rs` raises those notices.

use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};

use yapfast_core::{
    application::Action,
    halocord::{auto_cam_off, guard_notices, mic_guard, stereo_guard, voice_state_fix},
    voice,
};

use super::{Kept, Kind, Plugin, Setting, id};
use crate::app::App;

static MIC_SPARES_FRIENDS: AtomicBool = AtomicBool::new(true);
static STEREO_SPARES_FRIENDS: AtomicBool = AtomicBool::new(true);

const FRIENDS: Setting = Setting {
    key: "friends",
    heading: "Leave friends alone",
    note: "Never mutes or turns down someone on your friends list.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

const NOTIFY: Setting = Setting {
    key: "notify",
    heading: "Tell me when it acts",
    note: "Shows a notice when someone is muted and when they're back.",
    kind: Kind::Switch {
        unless_changed: true,
    },
};

pub(super) const MIC_SPAM_GUARD: Plugin = Plugin {
    id: id::MIC_SPAM_GUARD,
    name: "Mic spam guard",
    about: "Mutes, just for you, someone whose voice stays extremely loud in a call, and brings them back once they've been quieter for a while. Balance volumes can also turn loud voices down and quiet ones up towards one level.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "mute",
            heading: "Mute extreme loudness",
            note: "Turns a person off for you while their voice stays past the level below.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
        Setting {
            key: "threshold",
            heading: "EXTREME LOUDNESS LEVEL",
            note: "How loud counts as extreme, as a share of the loudest a voice can be. Higher needs a louder blast.",
            kind: Kind::Choice {
                names: &["90%", "95%", "98%", "100%"],
                values: &[90, 95, 98, 100],
                unless_changed: 98,
            },
        },
        Setting {
            key: "sensitivity",
            heading: "MUTE SENSITIVITY",
            note: "Higher mutes after a shorter blast, from 1 to 10.",
            kind: Kind::Slider {
                most: 10,
                step: 1,
                unit: "",
                unless_changed: 5,
            },
        },
        Setting {
            key: "unmute",
            heading: "BRING THEM BACK AFTER",
            note: "How long they must stay quieter before their volume returns, over a second and a half. Never keeps them off until the call ends.",
            kind: Kind::Choice {
                names: &[
                    "Never",
                    "5 seconds",
                    "10 seconds",
                    "30 seconds",
                    "60 seconds",
                ],
                values: &[0, 5, 10, 30, 60],
                unless_changed: 10,
            },
        },
        Setting {
            key: "balance",
            heading: "Balance volumes",
            note: "Smoothly turns loud voices down and quiet ones up towards the level below, on top of each person's own volume.",
            kind: Kind::Switch {
                unless_changed: false,
            },
        },
        Setting {
            key: "target",
            heading: "BALANCE LEVEL",
            note: "The loudness voices are moved towards, as a share of the loudest a voice can be.",
            kind: Kind::Slider {
                most: 100,
                step: 5,
                unit: "%",
                unless_changed: 65,
            },
        },
        Setting {
            key: "down",
            heading: "MOST TURNED DOWN",
            note: "The most a loud voice is turned down.",
            kind: Kind::Slider {
                most: 24,
                step: 1,
                unit: " dB",
                unless_changed: 12,
            },
        },
        Setting {
            key: "up",
            heading: "MOST TURNED UP",
            note: "The most a quiet voice is lifted.",
            kind: Kind::Slider {
                most: 12,
                step: 1,
                unit: " dB",
                unless_changed: 6,
            },
        },
        Setting {
            key: "smoothing",
            heading: "HOW SMOOTHLY",
            note: "How slowly volume moves when a voice changes.",
            kind: Kind::Choice {
                names: &["Quick", "Balanced", "Slow"],
                values: &[100, 250, 500],
                unless_changed: 250,
            },
        },
        FRIENDS,
        NOTIFY,
    ],
    apply: apply_mic_guard,
    hooks: Some(&guard_notices::MicGuardNotices),
};

pub(super) const STEREO_GUARD: Plugin = Plugin {
    id: id::STEREO_GUARD,
    name: "Stereo guard",
    about: "Mutes, just for you, someone sending stereo or hard-panned sound into a call, such as a music bot trick or a sound that jumps between your ears, and brings them back once their sound is centred again.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "threshold",
            heading: "HOW MUCH STEREO",
            note: "How far from centred a voice may be before it counts. Strict catches slight stereo too.",
            kind: Kind::Choice {
                names: &["Loose", "Normal", "Strict", "Very strict"],
                values: &[16, 22, 28, 34],
                unless_changed: 22,
            },
        },
        Setting {
            key: "sensitivity",
            heading: "MUTE SENSITIVITY",
            note: "Higher mutes after a shorter burst, from 1 to 10.",
            kind: Kind::Slider {
                most: 10,
                step: 1,
                unit: "",
                unless_changed: 7,
            },
        },
        Setting {
            key: "unmute",
            heading: "BRING THEM BACK AFTER",
            note: "How long their sound must stay centred before their volume returns. Never keeps them off until the call ends.",
            kind: Kind::Choice {
                names: &[
                    "Never",
                    "5 seconds",
                    "10 seconds",
                    "30 seconds",
                    "60 seconds",
                ],
                values: &[0, 5, 10, 30, 60],
                unless_changed: 10,
            },
        },
        FRIENDS,
        NOTIFY,
    ],
    apply: apply_stereo_guard,
    hooks: Some(&guard_notices::StereoGuardNotices),
};

fn apply_mic_guard(kept: &Kept, plugin: &Plugin) {
    let at = |key: &str| {
        let setting = plugin
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .expect("a Mic spam guard setting");
        (setting, kept)
    };
    let number = |key: &str| {
        let (setting, kept) = at(key);
        kept.value(plugin, setting)
    };
    let flag = |key: &str| {
        let (setting, kept) = at(key);
        kept.flag(plugin, setting)
    };
    MIC_SPARES_FRIENDS.store(flag("friends"), Ordering::Relaxed);
    guard_notices::set_mic(flag("notify"));
    mic_guard::set(kept.on(plugin).then(|| mic_guard::Settings {
        hold: flag("mute"),
        threshold: number("threshold"),
        sensitivity: number("sensitivity"),
        unmute_secs: number("unmute"),
        balance: flag("balance"),
        target: number("target"),
        down_db: number("down"),
        up_db: number("up"),
        smoothing_ms: number("smoothing"),
    }));
}

fn apply_stereo_guard(kept: &Kept, plugin: &Plugin) {
    let at = |key: &str| {
        plugin
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .expect("a Stereo guard setting")
    };
    STEREO_SPARES_FRIENDS.store(kept.flag(plugin, at("friends")), Ordering::Relaxed);
    guard_notices::set_stereo(kept.flag(plugin, at("notify")));
    stereo_guard::set(kept.on(plugin).then(|| stereo_guard::Settings {
        threshold_db: kept.value(plugin, at("threshold")),
        sensitivity: kept.value(plugin, at("sensitivity")),
        unmute_secs: kept.value(plugin, at("unmute")),
    }));
}

/// Hands each guard this account's friends to spare, while it's asked to.
pub fn spare_friends(app: &mut App) {
    let mic = mic_guard::on() && MIC_SPARES_FRIENDS.load(Ordering::Relaxed);
    let stereo = stereo_guard::on() && STEREO_SPARES_FRIENDS.load(Ordering::Relaxed);
    if !mic && !stereo {
        mic_guard::spare([]);
        stereo_guard::spare([]);
        return;
    }
    let state = app.client.state();
    let friends: Vec<u64> = state
        .friends
        .iter()
        .filter_map(|friend| friend.id.parse().ok())
        .collect();
    mic_guard::spare(friends.iter().copied().filter(|_| mic));
    stereo_guard::spare(friends.into_iter().filter(|_| stereo));
}

pub(super) const VOICE_STATE_FIX: Plugin = Plugin {
    id: id::VOICE_STATE_FIX,
    name: "Voice state fix",
    about: "When Discord keeps showing you muted or deafened in a call (or not) while you aren't, sends your real state again, at most every 15 seconds.",
    on_at_first: false,
    settings: &[Setting {
        key: "notify",
        heading: "Tell me when it fixes it",
        note: "Shows a notice each time your state is sent again.",
        kind: Kind::Switch {
            unless_changed: false,
        },
    }],
    apply: apply_voice_state_fix,
    hooks: Some(&voice_state_fix::VoiceStateFix),
};

fn apply_voice_state_fix(kept: &Kept, plugin: &Plugin) {
    voice_state_fix::set_notify(kept.flag(plugin, &plugin.settings[0]));
}

pub(super) const AUTO_CAM_OFF: Plugin = Plugin {
    id: id::AUTO_CAM_OFF,
    name: "Auto camera off",
    about: "Turns your camera off when the server's owner, an admin or a moderator joins the voice channel you're filming in.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "owners",
            heading: "Server owner",
            note: "Turn it off when the owner joins.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
        Setting {
            key: "admins",
            heading: "Admins",
            note: "Turn it off when someone with admin rights joins.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
        Setting {
            key: "mods",
            heading: "Moderators",
            note: "Turn it off when someone who can manage or moderate the server joins.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
        Setting {
            key: "ignore",
            heading: "LEAVE THESE PEOPLE OUT",
            note: "User ids, split by commas, whose joining never turns the camera off.",
            kind: Kind::Text {
                placeholder: "123456789012345678, 234567890123456789",
                unless_changed: "",
            },
        },
        Setting {
            key: "notify",
            heading: "Tell me when it acts",
            note: "Shows a notice saying who joined.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
    ],
    apply: apply_auto_cam_off,
    hooks: Some(&auto_cam_off::AutoCamOff),
};

static CAM_RULES: Mutex<Option<auto_cam_off::Rules>> = Mutex::new(None);
static CAM_WATCH: LazyLock<Mutex<auto_cam_off::Watch>> = LazyLock::new(Mutex::default);

fn apply_auto_cam_off(kept: &Kept, plugin: &Plugin) {
    let at = |key: &str| {
        plugin
            .settings
            .iter()
            .find(|setting| setting.key == key)
            .expect("an Auto camera off setting")
    };
    auto_cam_off::set_notify(kept.flag(plugin, at("notify")));
    *CAM_RULES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) =
        kept.on(plugin).then(|| auto_cam_off::Rules {
            owners: kept.flag(plugin, at("owners")),
            admins: kept.flag(plugin, at("admins")),
            mods: kept.flag(plugin, at("mods")),
            ignore: auto_cam_off::ignore_list(kept.text(plugin, at("ignore"))),
        });
}

/// Hook: the state changed (`sync.rs`). Turns the camera off when someone
/// Auto camera off counts joins the call.
pub fn auto_cam_off(app: &mut App) {
    let rules = CAM_RULES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    let mut watch = CAM_WATCH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(rules) = rules else {
        *watch = auto_cam_off::Watch::default();
        return;
    };
    let core = &app.client.app;
    let who = watch.look(core, &rules, |room, user| core.member_standing(room, user));
    drop(watch);
    let (Some(who), Some(room)) = (who, app.client.state().voice.room.clone()) else {
        return;
    };
    auto_cam_off::tell(room, who);
    app.client
        .dispatch(Action::Voice(voice::Command::Video(false)));
}
