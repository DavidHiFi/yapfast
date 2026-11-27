//! The media group's plugins, ported from the old HaloCord: Sharper
//! pictures (Fix images quality) and TIDAL links (Tidal embeds). Their ids
//! live here, so the shared id list stays as it was.

use iced::{
    Element, Task,
    widget::{column, row},
};
use yapfast_core::{
    application::{Action, Cloned, CopiedProfile},
    chat::ChatMessage,
    halocord::toast_notifications,
    yapfast_discord::halocord::{
        audio_player::set_audio_player,
        image_quality::{Quality, set_image_quality},
    },
};

use super::{
    Area, Event, Kept, Kind, Plugin, Setting, better_sessions, clip_upload, gif_maker,
    gif_transfer, kept::off, lyrics_status, song_buttons, voice_messages,
};
use crate::{
    app::{App, Message},
    controls::{Kind as Look, action},
    ctx::Ctx,
};

/// The plugins' ids, as `layout.json` keeps them.
pub mod ids {
    pub const FIX_IMAGES_QUALITY: &str = "fix-images-quality";
    pub const TIDAL_EMBEDS: &str = "tidal-embeds";
    pub const TOAST_NOTIFICATIONS: &str = "toast-notifications";
    pub const GIF_TRANSFER: &str = "gif-transfer";
    pub const EXPRESSION_CLONER: &str = "expression-cloner";
    pub const PROFILE_COPY_BUTTON: &str = "profile-copy-button";
    pub const LYRICS_STATUS: &str = "lyrics-status";
    pub const BETTER_SESSIONS: &str = "better-sessions";
    pub const GIF_MAKER: &str = "gif-maker";
    pub const CLIP_UPLOAD: &str = "clip-upload";
    pub const VOICE_MESSAGES: &str = "voice-messages";
    pub const BETTER_AUDIO_PLAYER: &str = "better-audio-player";
}

/// The area of a media plugin, or none when `id` isn't one of them.
pub fn area(id: &str) -> Option<Area> {
    match id {
        ids::FIX_IMAGES_QUALITY
        | ids::TIDAL_EMBEDS
        | ids::TOAST_NOTIFICATIONS
        | ids::BETTER_AUDIO_PLAYER => Some(Area::Chat),
        ids::GIF_TRANSFER | ids::EXPRESSION_CLONER | ids::PROFILE_COPY_BUTTON => Some(Area::Chat),
        ids::GIF_MAKER | ids::CLIP_UPLOAD => Some(Area::Buttons),
        ids::VOICE_MESSAGES => Some(Area::Voice),
        ids::LYRICS_STATUS => Some(Area::Status),
        ids::BETTER_SESSIONS => Some(Area::Other),
        _ => None,
    }
}

/// The media plugins' own messages, carried by `Event::Media`.
#[derive(Clone, Debug)]
pub enum Media {
    /// GIF transfer: Export and Import pressed in the Favorites view, the
    /// text of the file picked (none when the window was closed, an inner
    /// none when it couldn't be read), and whether the file was saved.
    GifExport,
    GifImport,
    GifImportRead(Option<Option<String>>),
    GifExported(Option<bool>),
    /// Expression cloner: the picture came down, for this server, or why not.
    Cloned(String, Result<Cloned, String>),
    /// Profile copy button: their pictures came down for this person, or why
    /// not.
    ProfileCopied(String, Result<CopiedProfile, String>),
    /// Lyrics status: a second went by, and lrclib's answer for a song (its
    /// synced lines with the millisecond each begins at, none when it has
    /// none).
    LyricsTick,
    /// Better sessions: half a minute went by.
    SessionsBeat,
    /// GIF maker: its button pressed, the pictures picked (none when the
    /// window was closed), and the GIF made, or why not.
    GifMake,
    GifPicked(Vec<std::path::PathBuf>),
    GifMade(Result<std::path::PathBuf, String>),
    /// Clip upload: its button pressed, and the video picked.
    ClipPick,
    ClipPicked(Option<std::path::PathBuf>),
    /// Voice messages: its button pressed, half a second of recording went
    /// by, and the recording made, or why not.
    VoiceToggle,
    VoiceTick,
    VoiceMade(Result<yapfast_core::voice_recording::Recorded, String>),
    LyricsFetched {
        artist: String,
        title: String,
        lines: Option<Vec<(u64, String)>>,
    },
}

/// A media plugin's message as the window's.
pub fn message(media: Media) -> Message {
    Message::HaloCord(Event::Media(media))
}

/// Says `words` in the notice banner.
pub(super) fn say(app: &mut App, words: &str) -> Task<Message> {
    app.client.dispatch(Action::ShowNotice(words.to_owned()));
    app.sync()
}

/// Carries out a media plugin's message.
pub fn update(app: &mut App, media: Media) -> Task<Message> {
    match media {
        Media::GifExport => {
            let favorites = app.client.state().favorite_gifs.clone().unwrap_or_default();
            if favorites.is_empty() {
                return say(app, "You have no Favorite GIFs to save yet.");
            }
            gif_transfer::export(&favorites)
        }
        Media::GifImport => gif_transfer::import(),
        Media::Cloned(server, Ok(cloned)) => {
            app.client.dispatch(Action::CloneExpression { server, cloned });
            app.sync()
        }
        Media::Cloned(_, Err(words)) => say(app, &words),
        Media::ProfileCopied(user, Ok(copied)) => {
            app.client.dispatch(Action::CopyProfile { user, copied });
            app.sync()
        }
        Media::ProfileCopied(_, Err(words)) => say(app, &words),
        Media::LyricsTick => lyrics_status::tick(app),
        Media::SessionsBeat => better_sessions::beat(app),
        Media::GifMake => gif_maker::pick(),
        Media::GifPicked(paths) if paths.is_empty() => Task::none(),
        Media::GifPicked(paths) => gif_maker::make(app, paths),
        Media::GifMade(made) => gif_maker::made(app, made),
        Media::ClipPick => clip_upload::pick(),
        Media::ClipPicked(path) => clip_upload::picked(app, path),
        Media::VoiceToggle => voice_messages::toggle(app),
        Media::VoiceTick => voice_messages::tick(app),
        Media::VoiceMade(made) => voice_messages::made(app, made),
        Media::LyricsFetched {
            artist,
            title,
            lines,
        } => lyrics_status::fetched(app, &artist, &title, lines),
        Media::GifExported(None) => Task::none(),
        Media::GifExported(Some(true)) => say(app, "Saved your Favorite GIFs to a file."),
        Media::GifExported(Some(false)) => say(app, "Couldn't save the file there. Try another folder."),
        Media::GifImportRead(None) => Task::none(),
        Media::GifImportRead(Some(None)) => say(app, "Couldn't read that file."),
        Media::GifImportRead(Some(Some(text))) => match gif_transfer::read(&text) {
            Some(gifs) => {
                app.client.dispatch(Action::ImportFavoriteGifs(gifs));
                app.sync()
            }
            None => say(app, "That file isn't a list of GIFs."),
        },
    }
}

pub const FIX_IMAGES_QUALITY: Plugin = Plugin {
    id: ids::FIX_IMAGES_QUALITY,
    name: "Sharper pictures",
    about: "Pictures in chat load sharp, up to 2000 by 1200 pixels' worth, instead of Discord's small preview, and the picture viewer always opens the original.",
    on_at_first: false,
    settings: &[off(
        "original",
        "Original size in chat",
        "Pictures in chat load in full too. Big pictures can make chat heavy.",
    )],
    apply: |kept, plugin| {
        set_image_quality(if !kept.on(plugin) {
            Quality::Off
        } else if kept.flag(plugin, &plugin.settings[0]) {
            Quality::Original
        } else {
            Quality::Sharp
        });
    },
    hooks: None,
};

pub const BETTER_AUDIO_PLAYER: Plugin = Plugin {
    id: ids::BETTER_AUDIO_PLAYER,
    name: "Better audio player",
    about: "A song or sound sent as a file plays right in chat, with the same player voice messages have: play, pause, move along the bar and change the speed. Messages already in view change the next time they load.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| set_audio_player(kept.on(plugin)),
    hooks: None,
};

pub const TIDAL_EMBEDS: Plugin = Plugin {
    id: ids::TIDAL_EMBEDS,
    name: "TIDAL links",
    about: "Under a message with a TIDAL track, album, playlist or video, a button plays it in the TIDAL app, or on tidal.com when the app isn't there.",
    on_at_first: false,
    settings: &[Setting {
        key: "app",
        heading: "Open in the TIDAL app",
        note: "Off, the button opens tidal.com in the browser.",
        kind: Kind::Switch {
            unless_changed: true,
        },
    }],
    apply: |_, _| {},
    hooks: None,
};

pub const GIF_TRANSFER: Plugin = Plugin {
    id: ids::GIF_TRANSFER,
    name: "GIF transfer",
    about: "Export and Import by the search field in the GIF picker's Favorites: save every Favorite GIF to a file, or add those of a file you saved, skipping the ones you already have.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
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

pub const TOAST_NOTIFICATIONS: Plugin = Plugin {
    id: ids::TOAST_NOTIFICATIONS,
    name: "Notification filter",
    about: "Picks which messages may pop up a notification: direct messages and group chats, messages in servers, and a list of people who never do. Where a notification shows and for how long is Windows' to say.",
    on_at_first: false,
    settings: &[
        on_switch(
            "direct",
            "Direct messages and groups",
            "Messages in direct chats and group chats notify.",
        ),
        on_switch(
            "servers",
            "Server messages",
            "Messages in servers notify.",
        ),
        Setting {
            key: "ignore_people",
            heading: "NEVER NOTIFY FOR",
            note: "Discord ids of people, separated by commas.",
            kind: Kind::Text {
                placeholder: "",
                unless_changed: "",
            },
        },
    ],
    apply: |kept, plugin| {
        toast_notifications::set(toast_notifications::Settings {
            on: kept.on(plugin),
            direct: kept.flag(plugin, &plugin.settings[0]),
            servers: kept.flag(plugin, &plugin.settings[1]),
            ignore_people: toast_notifications::Settings::ids(
                kept.text(plugin, &plugin.settings[2]),
            ),
        });
    },
    hooks: Some(&toast_notifications::ToastNotifications),
};

/// A TIDAL page a message links to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tidal {
    /// `track`, `album`, `playlist` or `video`.
    pub kind: &'static str,
    pub id: String,
}

impl Tidal {
    /// The page on tidal.com.
    pub fn page(&self) -> String {
        format!("https://tidal.com/browse/{}/{}", self.kind, self.id)
    }

    /// The same in the TIDAL app.
    pub fn app(&self) -> String {
        format!("tidal://{}/{}", self.kind, self.id)
    }
}

/// The TIDAL pages `body` links to, each once, at most three: `tidal.com`'s
/// or `listen.tidal.com`'s `track`, `album`, `playlist` and `video` links,
/// with or without `browse`.
pub fn tidal_links(body: &str) -> Vec<Tidal> {
    let mut found: Vec<Tidal> = Vec::new();
    for word in body.split(|char: char| char.is_whitespace() || char == '<' || char == '>') {
        let Some(rest) = word.strip_prefix("https://") else {
            continue;
        };
        let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
        if !matches!(
            host,
            "tidal.com" | "www.tidal.com" | "listen.tidal.com" | "embed.tidal.com"
        ) {
            continue;
        }
        let path = path.split(['?', '#']).next().unwrap_or_default();
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        let mut first = parts.next();
        if first == Some("browse") || first == Some("embed") {
            first = parts.next();
        }
        let kind = match first {
            Some("track" | "tracks") => "track",
            Some("album" | "albums") => "album",
            Some("playlist" | "playlists") => "playlist",
            Some("video" | "videos") => "video",
            _ => continue,
        };
        let Some(id) = parts
            .next()
            .map(|id| id.trim_end_matches(['.', ',', ')', '!', '?']))
            .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        else {
            continue;
        };
        let link = Tidal {
            kind,
            id: id.to_owned(),
        };
        if !found.contains(&link) {
            found.push(link);
        }
        if found.len() == 3 {
            break;
        }
    }
    found
}

/// Hook: the buttons under `message`: Song link's, then TIDAL links'.
pub fn message_buttons<'a>(cx: Ctx<'a>, message: &ChatMessage) -> Option<Element<'a, Message>> {
    let songs = song_buttons::buttons(cx, message);
    match (songs, tidal_buttons(cx, message)) {
        (Some(songs), Some(tidal)) => Some(column([songs, tidal]).spacing(4).into()),
        (songs, tidal) => songs.or(tidal),
    }
}

/// TIDAL links' buttons, while it's on and `message` has a TIDAL link.
fn tidal_buttons<'a>(cx: Ctx<'a>, message: &ChatMessage) -> Option<Element<'a, Message>> {
    let kept: &Kept = &cx.layout.halocord;
    if message.deleted || !kept.is(ids::TIDAL_EMBEDS) {
        return None;
    }
    let links = tidal_links(&message.body);
    if links.is_empty() {
        return None;
    }
    let in_app = kept.flag(&TIDAL_EMBEDS, &TIDAL_EMBEDS.settings[0]);
    let buttons: Vec<Element<'a, Message>> = links
        .into_iter()
        .map(|link| {
            let address = if in_app { link.app() } else { link.page() };
            action(
                cx.look.theme,
                format!("Play {} on TIDAL", link.kind),
                Look::Plain,
                Some(Message::HaloCord(Event::OpenSong(address))),
            )
            .small()
            .into()
        })
        .collect();
    Some(row(buttons).spacing(6).wrap().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidal_links_are_read_from_the_pages_tidal_has() {
        let found = tidal_links(
            "try https://tidal.com/browse/track/12345?u and <https://listen.tidal.com/album/678> \
             also https://tidal.com/track/12345. but not https://tidal.com/browse/artist/9 \
             or https://example.com/track/1",
        );
        assert_eq!(
            found,
            [
                Tidal {
                    kind: "track",
                    id: "12345".into()
                },
                Tidal {
                    kind: "album",
                    id: "678".into()
                },
            ]
        );
        assert_eq!(found[0].app(), "tidal://track/12345");
        assert_eq!(found[1].page(), "https://tidal.com/browse/album/678");
    }
}
