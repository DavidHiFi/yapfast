//! HaloCord plugins ported by own3: Mic spam guard, Stereo guard, Voice
//! state fix, Auto camera off and Rejoin calls.

use std::sync::Arc;

use yapfast_core::{
    application::Effect,
    chat::{Friend, VoicePerson},
    halocord::{auto_cam_off, guard_notices, mic_guard, stereo_guard},
    voice::CameraPhase,
};

use super::{change, plugin_alone, preview};
use crate::halocord::{
    AUTO_CAM_OFF, Change, HALO_CALLS_REJOIN, MIC_SPAM_GUARD, PLUGINS, STEREO_GUARD,
    VOICE_STATE_FIX, changed, place,
};

/// Mic spam guard starts off; switched on it hands the core the old
/// plugin's own numbers, a change to a setting reaches the core, and off it
/// stops guarding.
#[test]
fn mic_spam_guard_switches_the_cores_guard_and_carries_its_settings() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    let plugin = place(MIC_SPAM_GUARD).expect("the plugin");
    assert!(!app.layout.halocord.is(MIC_SPAM_GUARD), "off at first");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    assert!(mic_guard::on());
    assert_eq!(mic_guard::settings(), mic_guard::Settings::STOCK);
    let slide = |setting| Change::Slide {
        plugin,
        setting,
        value: 9,
    };
    let sensitivity = crate::halocord::PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == "sensitivity")
        .expect("the sensitivity slider");
    changed(&mut app.layout, &mut app.client, slide(sensitivity));
    let balance = crate::halocord::PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == "balance")
        .expect("the balance switch");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Flag {
            plugin,
            setting: balance,
            on: true,
        },
    );
    let now = mic_guard::settings();
    assert_eq!(now.sensitivity, 9);
    assert!(now.balance);
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
    assert!(!mic_guard::on());
}

/// A call kept from the last run, still going and not too old, is joined again
/// once Rejoin calls is on and the room is listed with someone in it; the
/// call stays kept for the next start.
#[test]
fn rejoin_calls_goes_back_into_the_call_the_last_run_left_going() {
    let (mut app, folder) = preview();
    let _alone = plugin_alone();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock")
        .as_secs();
    let file = app
        .client
        .root()
        .join(yapfast_core::halocord::last_call::FILE);
    std::fs::write(
        &file,
        format!(r#"{{"room":"lounge","at":{},"in_call":true}}"#, now - 5),
    )
    .expect("a kept call");
    change(&mut app, |state| {
        state.discord_online = true;
        for room in &mut state.rooms {
            if room.id == "lounge" {
                let room = Arc::make_mut(room);
                room.voice = true;
                room.people = vec![VoicePerson {
                    id: "900".into(),
                    name: "Sam".into(),
                    ..Default::default()
                }];
            }
        }
    });
    let plugin = place(HALO_CALLS_REJOIN).expect("the plugin");
    let delay = PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == "delay")
        .expect("the wait");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Slide {
            plugin,
            setting: delay,
            value: 0,
        },
    );
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    assert!(app.client.state().voice.room.is_none(), "not in a call yet");
    let _ = app.sync();
    let _ = app.sync();
    assert_eq!(app.client.state().voice.room.as_deref(), Some("lounge"));
    let kept = std::fs::read_to_string(&file).expect("the kept call");
    assert!(kept.contains("lounge") && kept.contains("true"), "{kept}");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
    drop(folder);
}

fn setting(plugin: usize, key: &str) -> usize {
    PLUGINS[plugin]
        .settings
        .iter()
        .position(|setting| setting.key == key)
        .expect("the setting")
}

/// Stereo guard starts off; on, it hands the core the old plugin's numbers
/// and a stricter level, spares friends while Leave friends alone is on, and
/// its notices name the person in the call they're for.
#[test]
fn stereo_guard_carries_its_level_spares_friends_and_names_who_it_mutes() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    let plugin = place(STEREO_GUARD).expect("the plugin");
    assert!(!app.layout.halocord.is(STEREO_GUARD), "off at first");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: true },
    );
    assert!(stereo_guard::on());
    assert_eq!(stereo_guard::settings(), stereo_guard::Settings::STOCK);
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Choose {
            plugin,
            setting: setting(plugin, "threshold"),
            choice: 3,
        },
    );
    assert_eq!(stereo_guard::settings().threshold_db, 34, "Very strict");

    change(&mut app, |state| {
        state.friends = vec![Friend {
            id: "8".into(),
            name: "Pal".into(),
            decoration: None,
            nickname: None,
            avatar: None,
            presence: None,
            activity: None,
            activities: Default::default(),
            since: None,
            style: None,
        }];
        state.voice.room = Some("lounge".into());
        for room in &mut state.rooms {
            if room.id == "lounge" {
                Arc::make_mut(room).people = vec![VoicePerson {
                    id: "7".into(),
                    name: "Loud Larry".into(),
                    ..Default::default()
                }];
            }
        }
    });
    let _ = app.sync();
    // A friend sending hard-panned sound is never held; a stranger is. The
    // guard is shared by every test at once: another test's sync puts its
    // own friends in, and another test can drain the notice queue mid-run,
    // so the friends go back in before each tick and a whole run is tried
    // again until it comes out clean.
    let panned: Vec<i16> = (0..960)
        .flat_map(|i| [if i % 2 == 0 { 9000 } else { -9000 }, 0])
        .collect();
    let mut happened = Vec::new();
    for _ in 0..50 {
        stereo_guard::reset();
        for _ in 0..150 {
            crate::halocord::spare_friends(&app);
            stereo_guard::tick(&[(7, &panned), (8, &panned)]);
        }
        let whole = stereo_guard::held(7) && !stereo_guard::held(8);
        happened = stereo_guard::take_happened();
        if whole && happened.len() == 1 {
            break;
        }
    }
    assert!(
        matches!(happened.as_slice(), [stereo_guard::Happened::Held(7, _)]),
        "{happened:?}"
    );

    let state = app.client.state();
    let told = guard_notices::alert(
        state,
        "Stereo guard",
        guard_notices::stereo_words(state, happened[0]),
    );
    let Some(Effect::Notify(told)) = told else {
        panic!("a notice in the call");
    };
    assert_eq!(told.room, "lounge");
    assert!(
        told.body.starts_with("Muted Loud Larry for stereo audio"),
        "{}",
        told.body
    );
    assert_eq!(
        guard_notices::mic_words(state, mic_guard::Happened::Released(8)),
        "Pal is back at their own volume."
    );

    // Leave friends alone off: the friend is guarded like anyone.
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Flag {
            plugin,
            setting: setting(plugin, "friends"),
            on: false,
        },
    );
    let _ = app.sync();
    for _ in 0..50 {
        stereo_guard::reset();
        for _ in 0..150 {
            crate::halocord::spare_friends(&app);
            stereo_guard::tick(&[(8, &panned)]);
        }
        if stereo_guard::held(8) {
            break;
        }
    }
    assert!(stereo_guard::held(8), "no longer spared");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on: false },
    );
    assert!(!stereo_guard::on());
    stereo_guard::reset();
}

/// Voice state fix and Auto camera off are listed off at first, with their
/// settings, and switch on and off.
#[test]
fn voice_state_fix_and_auto_camera_off_are_listed_and_switch() {
    let (mut app, _folder) = preview();
    let _alone = plugin_alone();
    for (id, keys) in [
        (VOICE_STATE_FIX, &["notify"][..]),
        (
            AUTO_CAM_OFF,
            &["owners", "admins", "mods", "ignore", "notify"][..],
        ),
    ] {
        let plugin = place(id).expect("the plugin");
        let listed: Vec<_> = PLUGINS[plugin].settings.iter().map(|s| s.key).collect();
        assert_eq!(listed, keys);
        assert!(!app.layout.halocord.is(id), "{id} off at first");
        changed(
            &mut app.layout,
            &mut app.client,
            Change::Switch { plugin, on: true },
        );
        assert!(app.layout.halocord.is(id));
        let _ = app.sync();
        changed(
            &mut app.layout,
            &mut app.client,
            Change::Switch { plugin, on: false },
        );
    }
}

/// Auto camera off counts only someone who joins while the camera is on, of
/// a rank it's asked to, and not on the ignore list; whoever was there
/// already doesn't count.
#[test]
fn auto_camera_off_counts_staff_who_join_while_filming() {
    let (mut app, _folder) = preview();
    let person = |id: &str, name: &str| VoicePerson {
        id: id.into(),
        name: name.into(),
        ..Default::default()
    };
    let set_people = |app: &mut crate::app::App, people: Vec<VoicePerson>, phase| {
        change(app, |state| {
            state.voice.room = Some("lounge".into());
            state.voice.camera_phase = phase;
            for room in &mut state.rooms {
                if room.id == "lounge" {
                    Arc::make_mut(room).people = people.clone();
                }
            }
        });
    };
    // 1 owns the server, 2 is an admin, 3 a moderator, 4 nobody special.
    let standing = |_: &str, user: &str| match user {
        "1" => Some((true, 0)),
        "2" => Some((false, 1 << 3)),
        "3" => Some((false, 1 << 1)),
        _ => Some((false, 0)),
    };
    let rules = auto_cam_off::Rules {
        owners: true,
        admins: false,
        mods: true,
        ignore: auto_cam_off::ignore_list("3"),
    };
    let mut watch = auto_cam_off::Watch::default();
    let look = |app: &crate::app::App, watch: &mut auto_cam_off::Watch| {
        watch.look(&app.client.app, &rules, standing)
    };

    // The owner was there when the call began: not counted.
    set_people(&mut app, vec![person("1", "Boss")], CameraPhase::On);
    assert_eq!(look(&app, &mut watch), None);
    // Joining while the camera is off isn't counted either.
    set_people(&mut app, vec![person("4", "Pat")], CameraPhase::Off);
    assert_eq!(look(&app, &mut watch), None);
    set_people(&mut app, vec![person("4", "Pat")], CameraPhase::On);
    assert_eq!(look(&app, &mut watch), None);
    // An admin (not asked for) and an ignored moderator join: nothing.
    set_people(
        &mut app,
        vec![person("4", "Pat"), person("2", "Ada"), person("3", "Mo")],
        CameraPhase::On,
    );
    assert_eq!(look(&app, &mut watch), None);
    // The owner comes back while filming: counted, by name.
    set_people(
        &mut app,
        vec![
            person("4", "Pat"),
            person("2", "Ada"),
            person("3", "Mo"),
            person("1", "Boss"),
        ],
        CameraPhase::On,
    );
    assert_eq!(look(&app, &mut watch).as_deref(), Some("Boss"));
    // Leaving the call forgets everyone.
    change(&mut app, |state| state.voice.room = None);
    assert_eq!(look(&app, &mut watch), None);
}

/// Better user tools' Off the radar keeps what it put aside in the data
/// folder: a later run that starts while off the radar still shows "Back on
/// the radar" and puts it back, and then the file goes.
#[test]
fn off_the_radar_is_kept_across_a_restart() {
    use crate::halocord::{Press, RADAR_FILE, id, off_the_radar};
    let press = |app: &mut crate::app::App| {
        let _ = app.update(crate::app::Message::Bar(crate::window_bar::Event::Halo(
            Press::OffTheRadar,
        )));
    };
    let turn_on = |app: &mut crate::app::App| {
        let plugin = place(id::USER_TOOLS).expect("the plugin");
        changed(
            &mut app.layout,
            &mut app.client,
            Change::Switch { plugin, on: true },
        );
    };
    let (mut first, _first_folder) = preview();
    let (mut later, _later_folder) = preview();
    let _alone = plugin_alone();
    for app in [&mut first, &mut later] {
        change(app, |state| {
            state.discord_user = Some("1".into());
            state.discord_presence = Some("dnd".into());
            state.discord_show_game = true;
        });
        turn_on(app);
    }
    let _ = first.sync();
    press(&mut first);
    assert!(off_the_radar());
    let file = first.client.root().join(RADAR_FILE);
    let kept: (Option<String>, bool) =
        serde_json::from_slice(&std::fs::read(&file).expect("kept")).expect("readable");
    assert_eq!(kept, (Some("dnd".into()), true));

    // A restart: the later run's folder gets the file and reads it in.
    let moved = later.client.root().join(RADAR_FILE);
    std::fs::copy(&file, &moved).expect("copied");
    let _ = later.sync();
    assert!(off_the_radar(), "still off the radar after the restart");
    press(&mut later);
    assert!(!off_the_radar(), "back as it was");
    assert!(!moved.exists(), "nothing left put aside");
    let plugin = place(id::USER_TOOLS).expect("the plugin");
    for app in [&mut first, &mut later] {
        changed(
            &mut app.layout,
            &mut app.client,
            Change::Switch { plugin, on: false },
        );
    }
}
