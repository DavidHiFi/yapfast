//! Disguise: "Disguise as..." in someone's menu (yours too) shows them under
//! a name you choose, for you alone: on their messages, in the member list
//! and in your DMs. "Remove disguise" puts their own name back. The names
//! are kept in `halocord-disguises.json` in the app's folder, by user id;
//! nothing is sent to Discord.

use std::{borrow::Cow, collections::BTreeMap, path::Path, sync::Mutex};

use super::{Kept, Plugin, id};
use crate::{
    app::{App, Message},
    ctx::Ctx,
    menus::{MenuAct, MenuRow},
    pictures::Icon,
};

pub(super) const DISGUISE: Plugin = Plugin {
    id: id::DISGUISE,
    name: "Disguise",
    about: "\"Disguise as...\" in someone's menu, yours too, shows them under a name you copied, for you alone: on their messages, in the member list and in your DMs. \"Remove disguise\" puts their own name back. Kept in halocord-disguises.json in Yapfast's folder, on this computer only; nothing goes to Discord. Names only: pictures stay.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

const FILE: &str = "halocord-disguises.json";

type Held = Option<(std::path::PathBuf, BTreeMap<String, String>)>;

/// The names by user id, and the file they were read from.
static NAMES: Mutex<Held> = Mutex::new(None);

fn names<T>(with: impl FnOnce(&mut Held) -> T) -> T {
    with(
        &mut NAMES
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

fn read_into(held: &mut Held, path: &Path) {
    if held.as_ref().is_none_or(|(read, _)| read != path) {
        let read = std::fs::read(path)
            .ok()
            .and_then(|read| serde_json::from_slice(&read).ok())
            .unwrap_or_default();
        *held = Some((path.to_path_buf(), read));
    }
}

/// Hook, as the window makes its lists again: reads the names kept in
/// `root`, once for each folder, while the plugin is on.
pub fn load(kept: &Kept, root: &Path) {
    if kept.is(id::DISGUISE) {
        let path = root.join(FILE);
        names(|held| read_into(held, &path));
    }
}

/// Gives `person` a name, or with none takes it away, and keeps it in `root`.
fn set(root: &Path, person: &str, name: Option<&str>) {
    let path = root.join(FILE);
    let json = names(|held| {
        read_into(held, &path);
        let (_, kept) = held.as_mut()?;
        match name {
            Some(name) => kept.insert(person.to_owned(), name.to_owned()),
            None => kept.remove(person),
        };
        serde_json::to_vec(kept).ok()
    });
    if let Some(json) = json {
        let beside = path.with_extension("json.new");
        if let Err(error) =
            std::fs::write(&beside, json).and_then(|()| std::fs::rename(&beside, &path))
        {
            tracing::warn!(%error, "Disguise can't keep the names");
        }
    }
}

/// The name `person` (a user id, or a message's `discord:` and id) is
/// disguised as, while the plugin is on.
pub fn disguise_of(kept: &Kept, person: &str) -> Option<String> {
    if !kept.is(id::DISGUISE) {
        return None;
    }
    let person = yapfast_core::discord::sender_user(person).unwrap_or(person);
    names(|held| {
        held.as_ref()
            .and_then(|(_, kept)| kept.get(person).cloned())
    })
}

/// Hook: what `person` is called where their name is drawn: the disguise
/// when there is one, else `name`.
pub fn disguised<'a>(cx: Ctx<'_>, person: &str, name: &'a str) -> Cow<'a, str> {
    match disguise_of(&cx.layout.halocord, person) {
        Some(disguise) => Cow::Owned(disguise),
        None => Cow::Borrowed(name),
    }
}

/// Hook: what the person of the DM `room` is called in the DM list.
pub fn dm_disguised<'a>(cx: Ctx<'_>, room: &str, name: &'a str) -> Cow<'a, str> {
    let person = cx
        .state
        .rooms
        .iter()
        .find(|known| known.id == room)
        .and_then(|known| known.person.as_deref());
    match person {
        Some(person) => disguised(cx, person, name),
        None => Cow::Borrowed(name),
    }
}

/// The rows for `user`'s menu: "Disguise as..." with the clipboard's name,
/// and "Remove disguise" when one is set.
pub fn rows(app: &App, user: &str) -> Vec<MenuRow> {
    let kept = &app.layout.halocord;
    if !kept.is(id::DISGUISE) || user.parse::<u64>().is_err() {
        return Vec::new();
    }
    let mut set = MenuRow::new(MenuAct::Plugin, "Disguise as...", Icon::Palette)
        .key(format!("{}/menu", id::DISGUISE));
    set.submenu = vec![
        MenuRow::new(MenuAct::Plugin, "Name from clipboard", Icon::Palette)
            .key(format!("{}/clipboard", id::DISGUISE)),
    ];
    let mut rows = vec![set];
    if disguise_of(kept, user).is_some() {
        rows.push(
            MenuRow::new(MenuAct::Plugin, "Remove disguise", Icon::Palette)
                .key(format!("{}/reset", id::DISGUISE)),
        );
    }
    rows
}

/// What one of its rows does for `user`, if `key` is one.
pub fn pick(app: &App, key: &str, user: &str) -> Option<iced::Task<Message>> {
    let action = key.strip_prefix(id::DISGUISE)?.strip_prefix('/')?;
    match action {
        "reset" => set(app.client.root(), user, None),
        "clipboard" => {
            let user = user.to_owned();
            return Some(iced::clipboard::read().map(move |text| {
                Message::HaloCord(super::Event::DisguiseName(user.clone(), text))
            }));
        }
        _ => {}
    }
    Some(iced::Task::none())
}

/// A name worth showing: one line, not empty, short enough for a name.
pub fn clean(text: &str) -> Option<String> {
    let line: String = text.lines().next()?.trim().chars().take(32).collect();
    let line = line.trim().to_owned();
    (!line.is_empty()).then_some(line)
}

/// "Name from clipboard": the clipboard's `text`, as `user`'s disguise when
/// it's a name; anything else changes nothing.
pub fn from_clipboard(app: &App, user: &str, text: Option<&str>) {
    if let Some(name) = text.and_then(clean) {
        set(app.client.root(), user, Some(&name));
    }
}
