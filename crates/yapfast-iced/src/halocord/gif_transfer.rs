//! GIF transfer: the favourite GIFs out to a JSON file and back in. Two
//! small buttons sit by the search field in the GIF picker's Favorites
//! view; Export saves every favourite, Import adds those of a file the
//! account hasn't got (`Action::ImportFavoriteGifs`). The file dialogs work
//! as Backup & Restore's do.

use iced::{Alignment, Element, Task, widget::row};
use yapfast_core::{application::GifView, chat::FavoriteGif};

use super::port_media::{Media, ids, message};
use crate::{
    app::Message,
    controls::{Kind as Look, action},
    ctx::Ctx,
};

/// What an exported file says it is.
const KIND: &str = "halocord-favorite-gifs";
/// The file's layout; a newer one is refused rather than half read.
const VERSION: u32 = 1;
/// A list of thousands of GIFs is a few hundred kilobytes.
const LARGEST: u64 = 16 * 1024 * 1024;
/// The file name offered.
pub const FILE_NAME: &str = "favorite-gifs.json";

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct Entry {
    url: String,
    src: String,
    #[serde(default)]
    video: bool,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    order: u32,
}

#[derive(Debug, serde::Deserialize, serde::Serialize)]
struct Export {
    kind: String,
    version: u32,
    gifs: Vec<Entry>,
}

/// The favourites as a file's text, the oldest first.
pub fn text(favorites: &[FavoriteGif]) -> String {
    let mut gifs: Vec<Entry> = favorites
        .iter()
        .map(|favorite| Entry {
            url: favorite.url.clone(),
            src: favorite.src.clone(),
            video: favorite.video,
            width: favorite.width,
            height: favorite.height,
            order: favorite.order,
        })
        .collect();
    gifs.sort_by_key(|entry| entry.order);
    serde_json::to_string_pretty(&Export {
        kind: KIND.to_owned(),
        version: VERSION,
        gifs,
    })
    .unwrap_or_default()
}

/// The favourites a file's text holds, the oldest first; none when it isn't
/// a list of GIFs. A bare list of GIFs reads too, as other tools write one.
pub fn read(text: &str) -> Option<Vec<FavoriteGif>> {
    let mut gifs: Vec<Entry> = match serde_json::from_str::<Export>(text) {
        Ok(file) if file.kind == KIND && file.version <= VERSION => file.gifs,
        Ok(_) => return None,
        Err(_) => serde_json::from_str(text).ok()?,
    };
    gifs.sort_by_key(|entry| entry.order);
    Some(
        gifs.into_iter()
            .map(|entry| FavoriteGif {
                url: entry.url,
                src: entry.src,
                video: entry.video,
                width: entry.width,
                height: entry.height,
                order: entry.order,
            })
            .collect(),
    )
}

/// Asks where to save the favourites, then writes them there.
pub fn export(favorites: &[FavoriteGif]) -> Task<Message> {
    let contents = text(favorites);
    Task::perform(
        async move {
            let file = rfd::AsyncFileDialog::new()
                .set_title("Save your Favorite GIFs")
                .set_file_name(FILE_NAME)
                .add_filter("GIF list", &["json"])
                .save_file()
                .await?;
            Some(std::fs::write(file.path(), contents).is_ok())
        },
        |written| message(Media::GifExported(written)),
    )
}

/// Asks for a file of GIFs, then reads it: the text, none when the window
/// was closed, and an inner none when the file couldn't be read.
pub fn import() -> Task<Message> {
    Task::perform(
        async {
            let file = rfd::AsyncFileDialog::new()
                .set_title("Add Favorite GIFs from a file")
                .add_filter("GIF list", &["json"])
                .pick_file()
                .await?;
            let path = file.path().to_owned();
            let small = std::fs::metadata(&path).is_ok_and(|meta| meta.len() <= LARGEST);
            Some(if small {
                std::fs::read_to_string(&path).ok()
            } else {
                None
            })
        },
        |text| message(Media::GifImportRead(text)),
    )
}

/// Hook: Export and Import by the GIF picker's field in its Favorites view,
/// while GIF transfer is on.
pub fn header_buttons<'a>(cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    if !cx.layout.halocord.is(ids::GIF_TRANSFER) || cx.state.gifs.view != GifView::Favorites {
        return None;
    }
    let theme = cx.look.theme;
    Some(
        row![
            action(
                theme,
                "Export",
                Look::Plain,
                Some(message(Media::GifExport))
            )
            .small(),
            action(
                theme,
                "Import",
                Look::Plain,
                Some(message(Media::GifImport))
            )
            .small(),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(name: &str, order: u32) -> FavoriteGif {
        FavoriteGif {
            url: format!("https://klipy.com/gifs/{name}"),
            src: format!("https://static.klipy.com/{name}.webp"),
            video: false,
            width: 320,
            height: 200,
            order,
        }
    }

    #[test]
    fn halocord_a_saved_list_of_gifs_reads_back_oldest_first() {
        let saved = text(&[gif("new", 7), gif("old", 2)]);
        let back = read(&saved).unwrap();
        assert_eq!(back, [gif("old", 2), gif("new", 7)]);
    }

    #[test]
    fn halocord_a_bare_list_reads_and_other_files_do_not() {
        let bare =
            r#"[{"url":"https://klipy.com/gifs/a","src":"https://static.klipy.com/a.webp"}]"#;
        assert_eq!(read(bare).unwrap().len(), 1);
        assert!(read("not json").is_none());
        assert!(read(r#"{"kind":"something-else","version":1,"gifs":[]}"#).is_none());
        assert!(read(&format!(r#"{{"kind":"{KIND}","version":2,"gifs":[]}}"#)).is_none());
    }
}
