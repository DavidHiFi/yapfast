//! Expression cloner: "Clone to..." in the right-click menu of a custom
//! emoji or sticker in chat, with a list of the servers this account may add
//! one to. The window downloads the picture from Discord's picture servers;
//! the core checks the right and asks Discord (`application/expression_cloner.rs`).

use iced::Task;
use yapfast_core::{
    application::{Action, Cloned},
    chat::{ChatMessage, PickedPicture, Picture, Pixels, Placement},
};

use super::{
    Plugin,
    port_media::{self, Media, ids},
};
use crate::{
    app::{App, Message},
    menus::{MenuAct, MenuRow},
    pictures::Icon,
};

/// The most emoji of one message that get a row.
const MOST_EMOJI: usize = 4;
/// The most a downloaded picture may be.
const MOST_BYTES: usize = 2 * 1024 * 1024;
/// Where Discord keeps its pictures: the only hosts a picture is fetched from.
const HOSTS: [&str; 2] = ["cdn.discordapp.com", "media.discordapp.net"];

pub const EXPRESSION_CLONER: Plugin = Plugin {
    id: ids::EXPRESSION_CLONER,
    name: "Expression cloner",
    about: "Adds Clone to... to the right-click menu of a custom emoji in a message, and of a sticker. Pick one of your servers, where you may add emoji or stickers, and it's added there under the same name.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

/// What a row copies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Copy {
    Emoji {
        id: String,
        animated: bool,
        name: String,
    },
    Sticker {
        url: String,
        name: String,
    },
}

fn key(copy: &Copy, server: &str) -> String {
    match copy {
        Copy::Emoji { id, animated, name } => format!(
            "{}/emoji/{id}/{}/{name}/{server}",
            ids::EXPRESSION_CLONER,
            if *animated { "a" } else { "s" }
        ),
        Copy::Sticker { url, name } => format!(
            "{}/sticker/{}/{}/{server}",
            ids::EXPRESSION_CLONER,
            encode(url),
            encode(name)
        ),
    }
}

/// `text` without the characters a key splits on.
fn encode(text: &str) -> String {
    let mut out = String::new();
    yapfast_core::yapfast_discord::halocord::percent_encode(text, &mut out);
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = bytes
            .get(at + 1..at + 3)
            .and_then(|pair| std::str::from_utf8(pair).ok())
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match (bytes[at], hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A key of this plugin read back: what to copy, and where to.
pub fn parse(key: &str) -> Option<(Copy, String)> {
    let rest = key
        .strip_prefix(ids::EXPRESSION_CLONER)?
        .strip_prefix('/')?;
    let (kind, rest) = rest.split_once('/')?;
    let mut parts = rest.splitn(if kind == "emoji" { 4 } else { 3 }, '/');
    match kind {
        "emoji" => {
            let id = parts.next()?.to_owned();
            let animated = parts.next()? == "a";
            let name = parts.next()?.to_owned();
            let server = parts.next()?.to_owned();
            (!id.is_empty() && !server.is_empty())
                .then_some((Copy::Emoji { id, animated, name }, server))
        }
        "sticker" => {
            let url = decode(parts.next()?);
            let name = decode(parts.next()?);
            let server = parts.next()?.to_owned();
            (!url.is_empty() && !server.is_empty()).then_some((Copy::Sticker { url, name }, server))
        }
        _ => None,
    }
}

/// The row "Clone to..." with a submenu of the servers.
fn row(app: &App, label: String, icon: Icon, copy: &Copy) -> Option<MenuRow> {
    let servers = app.client.expression_servers();
    if servers.is_empty() {
        return None;
    }
    let mut row = MenuRow::new(MenuAct::Plugin, "", icon);
    row.label = label.into();
    row.submenu = servers
        .into_iter()
        .map(|(server, name)| MenuRow::plain(MenuAct::Plugin, name).key(key(copy, &server)))
        .collect();
    Some(row)
}

/// A message's menu: one row for each of its custom emoji.
pub fn message_rows(app: &App, message: &ChatMessage) -> Vec<MenuRow> {
    if !app.layout.halocord.is(ids::EXPRESSION_CLONER) {
        return Vec::new();
    }
    message
        .emoji
        .iter()
        .take(MOST_EMOJI)
        .filter_map(|emoji| {
            let name = emoji.text.trim_matches(':').to_owned();
            let label = format!("Clone :{name}: to...");
            let copy = Copy::Emoji {
                id: emoji.id.clone(),
                animated: emoji.animated,
                name,
            };
            row(app, label, Icon::Image, &copy)
        })
        .collect()
}

/// A sticker's menu: its row. `at` is the sticker's place among the
/// message's attachments.
pub fn sticker_rows(app: &App, message: &ChatMessage, at: usize) -> Vec<MenuRow> {
    if !app.layout.halocord.is(ids::EXPRESSION_CLONER) {
        return Vec::new();
    }
    let Some(sticker) = message
        .attachments
        .get(at)
        .filter(|attachment| attachment.placement == Placement::Sticker)
    else {
        return Vec::new();
    };
    let Some(url) = sticker.url.as_deref().filter(|url| !url.ends_with(".json")) else {
        return Vec::new();
    };
    let name = sticker
        .name
        .rsplit_once('.')
        .map_or(sticker.name.as_str(), |(name, _)| name)
        .to_owned();
    let label = format!("Clone {name} to...");
    let copy = Copy::Sticker {
        url: url.to_owned(),
        name,
    };
    row(app, label, Icon::Sticker, &copy).into_iter().collect()
}

/// What choosing one of its rows does, if `key` is one: the download starts.
pub fn pick(app: &mut App, key: &str) -> Option<Task<Message>> {
    let (copy, server) = parse(key)?;
    app.client
        .dispatch(Action::ShowNotice("Getting the picture...".to_owned()));
    let task = Task::perform(fetch(copy), move |result| {
        port_media::message(Media::Cloned(server, result))
    });
    Some(Task::batch([app.sync(), task]))
}

pub(super) fn client() -> Result<reqwest::Client, String> {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .ok();
    reqwest::Client::builder()
        .user_agent(concat!("Yapfast/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|error| error.to_string())
}

/// `url`'s bytes, when it's on one of Discord's picture hosts and at most
/// [`MOST_BYTES`].
pub(super) async fn get(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "That picture has no address.".to_owned())?;
    if !parsed.host_str().is_some_and(|host| HOSTS.contains(&host)) {
        return Err("That picture isn't on Discord's own servers.".to_owned());
    }
    let response = client
        .get(parsed)
        .send()
        .await
        .map_err(|_| "Discord's picture server couldn't be reached.".to_owned())?;
    if !response.status().is_success() {
        return Err(format!(
            "Discord's picture server answered {}.",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MOST_BYTES as u64)
    {
        return Err("That picture is too big to copy.".to_owned());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "The download stopped.".to_owned())?;
    if bytes.len() > MOST_BYTES {
        return Err("That picture is too big to copy.".to_owned());
    }
    Ok(bytes.to_vec())
}

/// The kind of a picture by its first bytes.
fn mime(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if data.starts_with(b"GIF8") {
        Some("image/gif")
    } else {
        None
    }
}

/// A still preview of `data` at the size an editor shows; empty when it
/// can't be decoded (a GIF), which only leaves the preview blank.
fn preview(data: &[u8]) -> Picture {
    let Ok(decoded) = image::load_from_memory_with_format(data, image::ImageFormat::Png) else {
        return Picture::default();
    };
    let thumb = decoded.thumbnail(96, 96).to_rgba8();
    let (width, height) = thumb.dimensions();
    Picture {
        width,
        height,
        rgba: Pixels::new(width, height, thumb.into_raw()),
        animation: None,
    }
}

pub(super) fn picked(data: Vec<u8>, still: &[u8]) -> Result<PickedPicture, String> {
    let mime = mime(&data).ok_or_else(|| "That picture isn't a PNG or a GIF.".to_owned())?;
    let preview = preview(still);
    Ok(PickedPicture {
        mime,
        data: data.into(),
        preview: preview.into(),
    })
}

/// The picture of `copy` as Discord's servers give it.
async fn fetch(copy: Copy) -> Result<Cloned, String> {
    let client = client()?;
    match copy {
        Copy::Emoji { id, animated, name } => {
            let url = yapfast_core::yapfast_discord::ready::custom_emoji(&id, animated, 128);
            let data = get(&client, &url).await?;
            // An animated emoji's still picture is its `.png`.
            let still = if animated {
                let still = yapfast_core::yapfast_discord::ready::custom_emoji(&id, false, 64);
                get(&client, &still).await.unwrap_or_default()
            } else {
                data.clone()
            };
            Ok(Cloned::Emoji {
                name,
                picture: picked(data, &still)?,
            })
        }
        Copy::Sticker { url, name } => {
            let data = get(&client, &url).await?;
            let still = data.clone();
            Ok(Cloned::Sticker {
                name,
                picture: picked(data, &still)?,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halocord_clone_keys_read_back_what_they_were_made_from() {
        let emoji = Copy::Emoji {
            id: "123".into(),
            animated: true,
            name: "pog".into(),
        };
        let made = key(&emoji, "discord:10");
        assert!(
            !made.contains('#'),
            "a '#' would send it to the attachments"
        );
        assert_eq!(parse(&made), Some((emoji, "discord:10".to_owned())));

        let sticker = Copy::Sticker {
            url: "https://cdn.discordapp.com/stickers/9.png?size=160".into(),
            name: "wave / hello".into(),
        };
        let made = key(&sticker, "discord:10");
        assert!(!made.contains('#'));
        assert_eq!(parse(&made), Some((sticker, "discord:10".to_owned())));
        assert_eq!(parse("expression-cloner/other/1"), None);
        assert_eq!(parse("song-link"), None);
    }

    #[test]
    fn halocord_clone_only_takes_pictures_it_can_name() {
        assert_eq!(mime(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(mime(b"GIF89a"), Some("image/gif"));
        assert_eq!(mime(b"<html>"), None);
        assert!(picked(b"<html>".to_vec(), b"").is_err());
    }
}
