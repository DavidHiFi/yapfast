//! HaloCord plugins ported by own3: Rejoin calls.

use std::sync::Arc;

use yapfast_core::chat::VoicePerson;

use super::{change, plugin_alone, preview};
use crate::halocord::{Change, HALO_CALLS_REJOIN, PLUGINS, changed, place};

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
