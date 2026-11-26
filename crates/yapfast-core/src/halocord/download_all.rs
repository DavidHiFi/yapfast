//! Download all attachments: a row in a message's menu that saves every file
//! it carries into the Downloads folder at once. A name already taken there,
//! or by another file of the same message, gets `_1`, `_2` and so on in front
//! of its ending. Only pictures and videos go unless the plugin is set to
//! take every kind of file.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use super::{Hooks, Picked};
use crate::{
    application::Action,
    chat::{ChatMessage, Placement},
};

pub struct DownloadAll;

static ALL_KINDS: AtomicBool = AtomicBool::new(false);

/// Whether files that aren't pictures or videos go too.
pub fn set_all_kinds(all: bool) {
    ALL_KINDS.store(all, Ordering::Relaxed);
}

/// The places of the files of `message` this plugin saves.
fn wanted(message: &ChatMessage) -> Vec<usize> {
    let all = ALL_KINDS.load(Ordering::Relaxed);
    message
        .attachments
        .iter()
        .enumerate()
        .filter(|(_, file)| {
            file.placement != Placement::Sticker
                && file.url.is_some()
                && (all || file.image || file.video)
        })
        .map(|(at, _)| at)
        .collect()
}

/// A name Windows and the other systems take: no folders, and none of the
/// marks they refuse.
fn clean(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let name: String = name
        .chars()
        .map(|letter| {
            if letter.is_control() || "<>:\"|?*".contains(letter) {
                '_'
            } else {
                letter
            }
        })
        .collect();
    let name = name.trim().trim_end_matches('.');
    if name.is_empty() {
        "file".to_owned()
    } else {
        name.to_owned()
    }
}

/// Where each of `names` goes in `folder`: its own name when free, else the
/// name with `_1`, `_2` before its ending. `taken` says what the folder holds.
fn places(folder: &Path, names: &[&str], taken: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut used: HashSet<PathBuf> = HashSet::new();
    names
        .iter()
        .map(|name| {
            let name = clean(name);
            let (stem, ending) = match name.rsplit_once('.') {
                Some((stem, ending)) if !stem.is_empty() => (stem.to_owned(), format!(".{ending}")),
                _ => (name.clone(), String::new()),
            };
            let mut place = folder.join(&name);
            let mut count = 0;
            while used.contains(&place) || taken(&place) {
                count += 1;
                place = folder.join(format!("{stem}_{count}{ending}"));
            }
            used.insert(place.clone());
            place
        })
        .collect()
}

/// What choosing the row does for `message`, saving into `folder`.
fn save_into(folder: &Path, message: &ChatMessage, taken: impl Fn(&Path) -> bool) -> Picked {
    let at = wanted(message);
    let names: Vec<&str> = at
        .iter()
        .map(|&at| message.attachments[at].name.as_str())
        .collect();
    let actions = at
        .iter()
        .zip(places(folder, &names, taken))
        .map(|(&index, path)| Action::SaveAttachment {
            item: message.item.clone(),
            index,
            path,
        })
        .collect();
    Picked {
        actions,
        ..Picked::default()
    }
}

impl Hooks for DownloadAll {
    fn id(&self) -> &'static str {
        "download-all-attachments"
    }

    fn menu(&self, message: &ChatMessage) -> Vec<(&'static str, &'static str)> {
        // One file has its own Save row already.
        if wanted(message).len() > 1 {
            vec![("save", "Save all files")]
        } else {
            Vec::new()
        }
    }

    fn pick(&self, action: &str, message: &ChatMessage) -> Picked {
        let Some(folder) = directories::UserDirs::new()
            .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
        else {
            return Picked::default();
        };
        if action != "save" {
            return Picked::default();
        }
        save_into(&folder, message, Path::exists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chat::Attachment,
        halocord::{menu, plug},
    };

    fn file(name: &str, image: bool, url: bool) -> Attachment {
        Attachment {
            name: name.into(),
            size: Some(10),
            image,
            dimensions: None,
            preview: None,
            preview_failed: false,
            placement: Placement::Message,
            spoiler: false,
            video: false,
            gif: None,
            url: url.then(|| format!("https://cdn.example/{name}").into()),
            description: None,
        }
    }

    fn message() -> ChatMessage {
        ChatMessage {
            item: "d:1".into(),
            attachments: vec![
                file("cat.png", true, true),
                file("cat.png", true, true),
                file("notes.txt", false, true),
                file("lost.png", true, false),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn same_names_get_numbers_the_row_needs_two_files_and_kinds_follow_the_setting() {
        set_all_kinds(false);
        let message = message();
        let picked = save_into(Path::new("dl"), &message, |place| {
            place == Path::new("dl").join("cat.png")
        });
        let paths: Vec<_> = picked
            .actions
            .iter()
            .map(|action| match action {
                Action::SaveAttachment { index, path, .. } => (*index, path.clone()),
                _ => panic!("only saves"),
            })
            .collect();
        assert_eq!(
            paths,
            [
                (0, Path::new("dl").join("cat_1.png")),
                (1, Path::new("dl").join("cat_2.png")),
            ]
        );
        plug(&DownloadAll, true);
        assert_eq!(
            menu(&message),
            [("download-all-attachments/save".to_owned(), "Save all files")]
        );
        let one = ChatMessage {
            attachments: vec![file("a.png", true, true)],
            ..Default::default()
        };
        assert!(menu(&one).is_empty());
        plug(&DownloadAll, false);

        // Other kinds go only when asked for. This test alone changes the
        // setting, so no other one sees it change.
        set_all_kinds(true);
        assert_eq!(wanted(&message), [0, 1, 2]);
        set_all_kinds(false);
        assert_eq!(wanted(&message), [0, 1]);
    }

    #[test]
    fn names_lose_folders_and_refused_marks() {
        assert_eq!(clean("..\\a/b?.png"), "b_.png");
        assert_eq!(clean("  "), "file");
        assert_eq!(clean("ok."), "ok");
    }
}
