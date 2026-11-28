//! The calls port, second batch (port-calls2): the plugins of calls and
//! messages that need the window, next to the ports already here.
//!
//! - Cancel friend request: "Cancel friend request" in the menu of someone
//!   you've asked to be friends with takes the request back.
//! - Voice download: a Save button on a voice message's player.
//! - DM read receipt: a Seen note under your messages of a direct chat once
//!   the person you're talking with has written after them.
//! - Notification volume: the message and mention sounds louder or quieter
//!   on their own, without touching call sounds.
//! - Fake detector: a mark on someone in a call who says they're muted or
//!   deafened and is speaking anyway.
//! - Anti-move: while it's on, being moved out of your voice channel (or
//!   joining another) sends you straight back.
//! - Who's watching: pointing at a LIVE pill says who watches that stream.

use std::sync::Mutex;

use iced::{Element, Task, widget::tooltip};
use yapfast_core::{
    application::{Action, Relation},
    chat::ChatMessage,
    voice::Participant,
};

use super::{Kept, Kind, Plugin, Setting, id};
use crate::{
    app::{App, Message},
    ctx::Ctx,
    menus::{MenuAct, MenuRow},
    pictures::Icon,
};

pub(super) const CANCEL_FRIEND_REQUEST: Plugin = Plugin {
    id: id::CANCEL_FRIEND_REQUEST,
    name: "Cancel friend request",
    about: "\"Cancel friend request\" in the menu of someone you've asked to be friends with takes the request back, from any of their menus.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const VOICE_DOWNLOAD: Plugin = Plugin {
    id: id::VOICE_DOWNLOAD,
    name: "Voice download",
    about: "A Save button on a voice message's player, beside its speed and mute while you point at it: it asks where to keep the recording, then saves it.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const DM_READ_RECEIPT: Plugin = Plugin {
    id: id::DM_READ_RECEIPT,
    name: "DM read receipt",
    about: "Under your messages in a direct chat, a small Seen note shows once the person you're talking with has written after them — with \"typing...\" while they do. Discord never says when a DM was read, so this reads between the lines.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const NOTIFICATION_VOLUME: Plugin = Plugin {
    id: id::NOTIFICATION_VOLUME,
    name: "Notification volume",
    about: "Turns the message and mention sounds up or down on their own, without touching the call sounds or anyone's voice.",
    on_at_first: false,
    settings: &[Setting {
        key: "gain",
        heading: "VOLUME",
        note: "How loud the message and mention sounds play. 100% is as they come.",
        kind: Kind::Slider {
            most: 200,
            step: 5,
            unit: "%",
            unless_changed: 100,
        },
    }],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const FAKE_DETECTOR: Plugin = Plugin {
    id: id::FAKE_DETECTOR,
    name: "Fake detector",
    about: "Marks someone in a call who is speaking while their mute or deafen is on — which no honest client does. The mark says which: Faking mute, or Faking deafen.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const ANTI_MOVE: Plugin = Plugin {
    id: id::ANTI_MOVE,
    name: "Anti-move",
    about: "Keeps you in the voice channel it was on in: being moved to another one, or joining a different one, sends you straight back. Switch it off to stay where you go.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            protected(|set| *set = None);
            asked(|set| *set = None);
        }
    },
    hooks: None,
};

pub(super) const WHOS_WATCHING: Plugin = Plugin {
    id: id::WHOS_WATCHING,
    name: "Who's watching",
    about: "Point at a LIVE pill in the voice lists and it says who watches that stream: yours, or the one you're watching.",
    on_at_first: false,
    settings: &[],
    apply: |_, _| {},
    hooks: None,
};

/// Hook: the mark beside someone in a call who says they're muted or
/// deafened and is speaking anyway, while Fake detector is on. Discord's
/// mute and deafen flags come with the call; the speaking ring comes from
/// their audio, which the flags can't stop. What their client faked is
/// between the two.
pub fn fake_detector_mark<'a>(
    cx: Ctx<'a>,
    person: &yapfast_core::chat::VoicePerson,
    live: Option<&Participant>,
) -> Option<Element<'a, Message>> {
    let live = live.filter(|_| cx.layout.halocord.is(id::FAKE_DETECTOR))?;
    if !live.speaking || person.elsewhere {
        return None;
    }
    let (words, icon) = if live.deafened {
        ("Faking deafen", Icon::HeadphoneOff)
    } else if live.muted {
        ("Faking mute", Icon::MicOff)
    } else {
        return None;
    };
    let theme = cx.look.theme;
    Some(
        tooltip(
            cx.look.glyph(icon, 16, theme.danger),
            crate::controls::tip(theme, words),
            tooltip::Position::Top,
        )
        .gap(4)
        .into(),
    )
}

/// Where Anti-move keeps you, and whether a move was already answered, kept
/// until Yapfast closes.
static PROTECTED: Mutex<Option<String>> = Mutex::new(None);
static ASKED: Mutex<Option<String>> = Mutex::new(None);

fn protected(change: impl FnOnce(&mut Option<String>)) {
    if let Ok(mut room) = PROTECTED.lock() {
        change(&mut room);
    }
}

fn asked(change: impl FnOnce(&mut Option<String>)) {
    if let Ok(mut room) = ASKED.lock() {
        change(&mut room);
    }
}

/// Hook: the state changed. While Anti-move is on, notes the voice channel
/// you're in (the first one after it turned on), and joins it again whenever
/// you're somewhere else. One join per move; back home, the next move may be
/// answered again.
pub fn anti_move(app: &mut App) {
    let mine = app
        .client
        .state()
        .voice
        .room
        .clone()
        .filter(|_| app.layout.halocord.is(id::ANTI_MOVE));
    let Some(mine) = mine else {
        return;
    };
    let Some(protected) = (|| {
        let mut room = PROTECTED.lock().ok()?;
        if room.is_none() {
            *room = Some(mine.clone());
            return None;
        }
        room.clone()
    })()
    else {
        return;
    };
    if mine == protected {
        asked(|set| *set = None);
        return;
    }
    let asked = (|| {
        let mut set = ASKED.lock().ok()?;
        if set.as_deref() == Some(protected.as_str()) {
            return None;
        }
        *set = Some(protected.clone());
        Some(())
    })();
    if asked.is_none() {
        return;
    }
    // The plugin's own doing, so it skips the "switch call?" prompt.
    app.client.dispatch(Action::RequestJoinVoice(protected));
    app.client.dispatch(Action::ConfirmVoiceSwitch);
}

/// Hook: a LIVE pill in the voice lists, wrapped to say who watches that
/// stream while Who's watching is on: yours, or the one this account
/// watches. Discord tells only about those two.
pub fn viewers_tip<'a>(
    cx: Ctx<'a>,
    live: Option<&Participant>,
    pill: Element<'a, Message>,
) -> Element<'a, Message> {
    if !cx.layout.halocord.is(id::WHOS_WATCHING) {
        return pill;
    }
    let state = cx.state;
    let watching = state.voice.watching.as_ref();
    let viewers = match live {
        Some(live) if live.local => state.voice.sharing.as_ref().map(|share| &share.viewers),
        Some(live) => watching
            .filter(|watch| watch.user == live.id)
            .map(|watch| &watch.viewers),
        None => None,
    };
    let Some(viewers) = viewers.filter(|viewers| !viewers.is_empty()) else {
        return pill;
    };
    let names = |viewers: &[String]| -> String {
        viewers
            .iter()
            .map(|viewer| {
                if state.discord_user.as_deref() == Some(viewer.as_str()) {
                    "You".to_owned()
                } else {
                    state
                        .person(viewer)
                        .map(|member| member.name)
                        .unwrap_or_else(|| viewer.clone())
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let theme = cx.look.theme;
    tooltip(
        pill,
        crate::controls::tip(theme, format!("Watching: {}", names(viewers))),
        tooltip::Position::Top,
    )
    .gap(4)
    .into()
}

/// Hook 5: the calls plugins' rows for a person's menu.
pub fn rows(app: &App, user: &str) -> Vec<MenuRow> {
    let kept = &app.layout.halocord;
    if !kept.is(id::CANCEL_FRIEND_REQUEST)
        || user.parse::<u64>().is_err()
        || app.client.state().relation(user) != Relation::Outgoing
    {
        return Vec::new();
    }
    vec![MenuRow::new(MenuAct::Plugin, "Cancel friend request", Icon::UserX)
        .key(format!("{}/cancel", id::CANCEL_FRIEND_REQUEST))]
}

/// Whether `key` is one of this file's person-menu rows.
pub fn owns(key: &str) -> bool {
    key.strip_prefix(id::CANCEL_FRIEND_REQUEST)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// What a pick of one of this file's person-menu rows does.
pub fn pick(app: &mut App, key: &str, user: &str) -> Option<Task<Message>> {
    if key != format!("{}/cancel", id::CANCEL_FRIEND_REQUEST) {
        return None;
    }
    app.client.dispatch(Action::RemoveFriendRequest(user.to_owned()));
    app.client
        .dispatch(Action::ShowNotice("Friend request cancelled".to_owned()));
    Some(app.sync())
}

/// Hook: the Save button on a voice message's card, while Voice download is
/// on and the recording is there to save. It opens Yapfast's own Save, which
/// asks where to keep it and saves the attachment.
pub fn voice_save<'a>(cx: Ctx<'a>, message: &ChatMessage) -> Option<iced::Element<'a, Message>> {
    if !cx.layout.halocord.is(id::VOICE_DOWNLOAD) || cx.state.preview {
        return None;
    }
    Some(
        cx.look
            .icon_button(
                Icon::Download,
                "Save the recording",
                Message::Image(crate::image_viewer::Event::Save(message.item.clone(), 0)),
            )
            .size(22.0, 14)
            .into(),
    )
}

/// Hook: the Seen note under an own message of a direct chat, while DM read
/// receipt is on: the person you're talking with has written after it, and
/// may be typing now. The room's own messages say it; nothing is asked of
/// Discord, which never tells.
pub fn seen_note<'a>(
    cx: crate::ctx::Ctx<'a>,
    message: &ChatMessage,
    content: iced::widget::Column<'a, Message>,
) -> iced::widget::Column<'a, Message> {
    use iced::widget::text;
    if !cx.layout.halocord.is(id::DM_READ_RECEIPT) || !message.own || message.deleted {
        return content;
    }
    let state = cx.state;
    let Some(room) = state.selected_room() else {
        return content;
    };
    if !room.direct {
        return content;
    }
    let Some(other) = room.person.as_deref() else {
        return content;
    };
    // Their last message in the room: seen means it came after this one.
    let theirs = state.messages.iter().rposition(|one| one.author == other);
    let mine = state.messages.iter().position(|one| one.item == message.item);
    let seen = matches!((mine, theirs), (Some(mine), Some(theirs)) if theirs > mine);
    if !seen {
        return content;
    }
    let words = if state.typing_dms.contains(&room.id) {
        "Seen · typing..."
    } else {
        "Seen"
    };
    content.push(
        text(words)
            .size(11)
            .color(cx.look.theme.muted)
            .wrapping(text::Wrapping::None),
    )
}

/// How much louder or quieter the message and mention sounds play while
/// Notification volume is on, as a gain; 1.0 is as they come.
pub fn notification_gain(kept: &Kept) -> f32 {
    if !kept.is(id::NOTIFICATION_VOLUME) {
        return 1.0;
    }
    yapfast_core::sounds::gain(
        kept.value(&NOTIFICATION_VOLUME, &NOTIFICATION_VOLUME.settings[0]) as u8,
    )
}
