//! HaloCord's media plugins, ported from the old HaloCord: one test each.

use super::preview;
use crate::{
    app::App,
    halocord::{self, Change, changed, place},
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
    turn_on(&mut app, halocord::FIX_IMAGES_QUALITY, true);
    assert_eq!(image_quality(), Quality::Sharp);
    let plugin = place(halocord::FIX_IMAGES_QUALITY).expect("the plugin");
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
    turn_on(&mut app, halocord::FIX_IMAGES_QUALITY, false);
    assert_eq!(image_quality(), Quality::Off);
}

/// Better audio player: its page switch turns the voice message player for
/// plain sounds on and off.
#[test]
fn better_audio_player_follows_its_switch() {
    use yapfast_core::yapfast_discord::halocord::audio_player::audio_player;

    let (mut app, _folder) = preview();
    assert!(!audio_player());
    turn_on(&mut app, halocord::BETTER_AUDIO_PLAYER, true);
    assert!(audio_player());
    turn_on(&mut app, halocord::BETTER_AUDIO_PLAYER, false);
    assert!(!audio_player());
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
    turn_on(&mut app, halocord::TIDAL_EMBEDS, true);
    assert!(
        song_buttons(app.ctx(), &message(&app)).is_some(),
        "a button"
    );
    super::change(&mut app, |state| {
        std::sync::Arc::make_mut(&mut std::sync::Arc::make_mut(&mut state.messages)[0]).body =
            "no music here".into();
    });
    assert!(song_buttons(app.ctx(), &message(&app)).is_none(), "no link");
    turn_on(&mut app, halocord::TIDAL_EMBEDS, false);
}

/// GIF transfer: Export and Import show by the field in the GIF picker's
/// Favorites view only, while the plugin is on; a file that isn't a list of
/// GIFs says so.
#[test]
fn gif_transfer_shows_its_buttons_in_favorites() {
    use crate::halocord::{Event, Media, gif_buttons, update};
    use yapfast_core::application::GifView;

    let (mut app, _folder) = preview();
    super::change(&mut app, |state| state.gifs.view = GifView::Favorites);
    assert!(gif_buttons(app.ctx()).is_none(), "off");
    turn_on(&mut app, halocord::GIF_TRANSFER, true);
    assert!(gif_buttons(app.ctx()).is_some(), "on, in Favorites");
    super::change(&mut app, |state| state.gifs.view = GifView::Home);
    assert!(gif_buttons(app.ctx()).is_none(), "not in Favorites");
    let _ = update(
        &mut app,
        Event::Media(Media::GifImportRead(Some(Some("junk".into())))),
    );
    assert_eq!(
        app.client.state().notice.as_deref(),
        Some("That file isn't a list of GIFs.")
    );
    turn_on(&mut app, halocord::GIF_TRANSFER, false);
}

/// Expression cloner: its rows join a message's menu only while the plugin is
/// on and there's a server to add to; a picture that couldn't come down says
/// so in the banner.
#[test]
fn expression_cloner_gives_rows_only_where_it_can_add() {
    use crate::halocord::{Event, Media, message_rows, update};
    use yapfast_core::chat::CustomEmoji;

    let (mut app, _folder) = preview();
    super::change(&mut app, |state| {
        std::sync::Arc::make_mut(&mut std::sync::Arc::make_mut(&mut state.messages)[0]).emoji =
            vec![CustomEmoji {
                text: ":pog:".into(),
                id: "123".into(),
                animated: false,
                usable: true,
                picture: String::new(),
            }];
    });
    let message = |app: &App| (*app.client.state().messages[0]).clone();
    let labels = |app: &App| -> Vec<String> {
        message_rows(app, &message(app))
            .iter()
            .map(|row| row.label.to_string())
            .filter(|label| label.starts_with("Clone"))
            .collect()
    };
    turn_on(&mut app, halocord::EXPRESSION_CLONER, true);
    assert!(
        labels(&app).is_empty(),
        "no server of this account takes an emoji"
    );
    let _ = update(
        &mut app,
        Event::Media(Media::Cloned(
            "discord:1".into(),
            Err("The download stopped.".into()),
        )),
    );
    assert_eq!(
        app.client.state().notice.as_deref(),
        Some("The download stopped.")
    );
    turn_on(&mut app, halocord::EXPRESSION_CLONER, false);
}

/// Profile copy button: its row is in a person's menu only while the plugin is
/// on and their profile card is open, and a copy that couldn't download says so.
#[test]
fn profile_copy_button_shows_only_on_an_open_profile() {
    use crate::halocord::{Event, Media, person_rows, update};
    use yapfast_core::application::ProfileView;

    let (mut app, _folder) = preview();
    let copies = |app: &App| {
        person_rows(app, "55")
            .iter()
            .any(|row| row.label == "Copy profile to mine")
    };
    turn_on(&mut app, halocord::PROFILE_COPY_BUTTON, true);
    assert!(!copies(&app), "no card open");
    super::change(&mut app, |state| {
        state.panel_profile = Some(std::sync::Arc::new(ProfileView {
            profile: yapfast_core::chat::Profile {
                id: "55".into(),
                ..Default::default()
            },
            ..Default::default()
        }));
    });
    assert!(copies(&app), "their card is open");
    turn_on(&mut app, halocord::PROFILE_COPY_BUTTON, false);
    assert!(!copies(&app), "off");
    let _ = update(
        &mut app,
        Event::Media(Media::ProfileCopied(
            "55".into(),
            Err("The download stopped.".into()),
        )),
    );
    assert_eq!(
        app.client.state().notice.as_deref(),
        Some("The download stopped.")
    );
}

/// Lyrics status: it only ticks while it's on, and a tick with nothing playing
/// leaves the status alone.
#[test]
fn lyrics_status_ticks_only_while_on() {
    use crate::halocord::{Event, Media, lyrics_subscription, update};

    let (mut app, _folder) = preview();
    assert!(lyrics_subscription(&app).is_none(), "off");
    turn_on(&mut app, halocord::LYRICS_STATUS, true);
    assert!(lyrics_subscription(&app).is_some(), "on");
    let _ = update(&mut app, Event::Media(Media::LyricsTick));
    assert!(
        crate::halocord::lyrics_song(&app).is_none(),
        "nothing is playing in a fresh account"
    );
    turn_on(&mut app, halocord::LYRICS_STATUS, false);
    assert!(lyrics_subscription(&app).is_none(), "off again");
}

/// Better sessions: the beat runs only while the plugin is on, and a beat
/// asks the account's Discord for its devices.
#[test]
fn better_sessions_beat_only_while_on() {
    use crate::halocord::{Event, Media, sessions_subscription, update};

    let (mut app, _folder) = preview();
    assert!(sessions_subscription(&app).is_none(), "off");
    turn_on(&mut app, halocord::BETTER_SESSIONS, true);
    assert!(sessions_subscription(&app).is_some(), "on");
    let _ = update(&mut app, Event::Media(Media::SessionsBeat));
    turn_on(&mut app, halocord::BETTER_SESSIONS, false);
    assert!(sessions_subscription(&app).is_none(), "off again");
}

/// GIF maker, Clip upload and Voice messages: listed, off at first, and
/// their buttons share the message box with the others.
#[test]
fn halocord_message_box_media_plugins_are_listed_and_off_at_first() {
    use crate::halocord::{Area, PLUGINS, area};

    for (id, wanted) in [
        (halocord::GIF_MAKER, Area::Buttons),
        (halocord::CLIP_UPLOAD, Area::Buttons),
        (halocord::VOICE_MESSAGES, Area::Voice),
    ] {
        let plugin = place(id).expect("listed");
        assert!(!PLUGINS[plugin].on_at_first, "{id} is off at first");
        assert_eq!(area(id), wanted, "{id}");
    }
}

/// GIF maker: a picker closed without a choice does nothing, and a GIF that
/// couldn't be made says why.
#[test]
fn halocord_gif_maker_says_why_it_could_not_make_a_gif() {
    use crate::halocord::{Event, Media, update};

    let (mut app, _folder) = preview();
    turn_on(&mut app, halocord::GIF_MAKER, true);
    let _ = update(&mut app, Event::Media(Media::GifPicked(Vec::new())));
    assert_eq!(app.client.state().notice, None, "nothing picked");
    let _ = update(
        &mut app,
        Event::Media(Media::GifMade(Err(
            "Pick at least two pictures for a GIF.".into()
        ))),
    );
    assert_eq!(
        app.client.state().notice.as_deref(),
        Some("Pick at least two pictures for a GIF.")
    );
}

/// Clip upload: a video is marked as a clip only while "Send as a Discord
/// clip" is on.
#[test]
fn halocord_clip_upload_marks_the_video_only_when_asked() {
    use crate::halocord::{Event, Media, update};
    use yapfast_core::yapfast_discord::halocord::staged::{self, Kind};

    let (mut app, _folder) = preview();
    turn_on(&mut app, halocord::CLIP_UPLOAD, true);
    let _ = update(
        &mut app,
        Event::Media(Media::ClipPicked(Some("clip-test-plain.mp4".into()))),
    );
    assert_eq!(staged::kind_of("clip-test-plain.mp4"), None, "off, no mark");
    let plugin = place(halocord::CLIP_UPLOAD).expect("the plugin");
    changed(
        &mut app.layout,
        &mut app.client,
        Change::Flag {
            plugin,
            setting: 0,
            on: true,
        },
    );
    let _ = update(
        &mut app,
        Event::Media(Media::ClipPicked(Some(
            "folder/clip-test-marked.mp4".into(),
        ))),
    );
    assert_eq!(staged::kind_of("clip-test-marked.mp4"), Some(Kind::Clip));
    let _ = update(&mut app, Event::Media(Media::ClipPicked(None)));
    staged::forget(&["clip-test-marked.mp4"]);
}

/// Voice messages: no recording starts where nothing can be sent, a finished
/// one is marked with its length and waveform, a failed one says why, and
/// the half-second tick does nothing without a recording.
#[test]
fn halocord_voice_messages_mark_the_recording_and_say_when_it_failed() {
    use crate::halocord::{Event, Media, update, voice_cancel, voice_elapsed, voice_subscription};
    use yapfast_core::{
        voice_recording::{FILE_NAME, Recorded},
        yapfast_discord::halocord::staged::{self, Kind},
    };

    yapfast_core::silence_audio();
    let (mut app, _folder) = preview();
    turn_on(&mut app, halocord::VOICE_MESSAGES, true);
    assert!(voice_subscription(&app).is_none(), "nothing recording");
    let _ = update(&mut app, Event::Media(Media::VoiceTick));
    let _ = update(&mut app, Event::Media(Media::VoiceToggle));
    assert!(voice_elapsed().is_none(), "a preview can't send");
    assert!(app.client.state().notice.is_some(), "it says so");
    let _ = update(
        &mut app,
        Event::Media(Media::VoiceMade(Err(
            "That was too short. Hold on a bit longer.".into(),
        ))),
    );
    assert_eq!(
        app.client.state().notice.as_deref(),
        Some("That was too short. Hold on a bit longer.")
    );
    let _ = update(
        &mut app,
        Event::Media(Media::VoiceMade(Ok(Recorded {
            path: "folder/voice-message.ogg".into(),
            seconds: 3.0,
            waveform: "AAEC".into(),
        }))),
    );
    assert_eq!(
        staged::kind_of(FILE_NAME),
        Some(Kind::Voice {
            seconds: 3.0,
            waveform: "AAEC".into()
        })
    );
    staged::forget(&[FILE_NAME]);
    voice_cancel();
}
