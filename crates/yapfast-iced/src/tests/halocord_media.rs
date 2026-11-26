//! HaloCord's media plugins, ported from the old HaloCord: one test each.

use super::preview;
use crate::{
    app::App,
    halocord::{Change, changed, id, place},
};

/// Switches a plugin on, as its switch on the page does.
fn turn_on(app: &mut App, id: &str, on: bool) {
    let plugin = place(id).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Switch { plugin, on },
    );
}

/// Sharper pictures: on, pictures in chat are asked for sharp; its "Original
/// size in chat" asks for them in full; off, Yapfast's own sizes return.
#[test]
fn sharper_pictures_set_how_pictures_are_asked_for() {
    use yapfast_core::yapfast_discord::halocord::image_quality::{Quality, image_quality};

    let (mut app, _folder) = preview();
    assert_eq!(image_quality(), Quality::Off);
    turn_on(&mut app, id::FIX_IMAGES_QUALITY, true);
    assert_eq!(image_quality(), Quality::Sharp);
    let plugin = place(id::FIX_IMAGES_QUALITY).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Flag {
            plugin,
            setting: 0,
            on: true,
        },
    );
    assert_eq!(image_quality(), Quality::Original);
    turn_on(&mut app, id::FIX_IMAGES_QUALITY, false);
    assert_eq!(image_quality(), Quality::Off);
}

/// TIDAL links: a message with a TIDAL link gets a button while the plugin
/// is on, and a message with none, or a deleted one, doesn't.
#[test]
fn tidal_links_get_a_play_button() {
    use crate::halocord::song_buttons;

    let (mut app, _folder) = preview();
    super::change(&mut app, |state| {
        std::sync::Arc::make_mut(&mut std::sync::Arc::make_mut(&mut state.messages)[0]).body =
            "listen https://tidal.com/browse/track/12345".into();
    });
    let message = |app: &App| (*app.client.state().messages[0]).clone();
    assert!(song_buttons(app.ctx(), &message(&app)).is_none(), "off");
    turn_on(&mut app, id::TIDAL_EMBEDS, true);
    assert!(
        song_buttons(app.ctx(), &message(&app)).is_some(),
        "a button"
    );
    super::change(&mut app, |state| {
        std::sync::Arc::make_mut(&mut std::sync::Arc::make_mut(&mut state.messages)[0]).body =
            "no music here".into();
    });
    assert!(song_buttons(app.ctx(), &message(&app)).is_none(), "no link");
    turn_on(&mut app, id::TIDAL_EMBEDS, false);
}
