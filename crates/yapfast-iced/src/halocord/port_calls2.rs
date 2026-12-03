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
//! - Voice buttons: point at someone in the voice lists for Chat and Mute
//!   buttons by their name.
//! - Solo audio: solo someone in a call and everyone else drops to the
//!   background volume.
//! - Random voice: a button on your card that joins a random voice channel.
//! - Big file upload: a file over the room's limit goes to a file host and
//!   its link lands in the message box.

use std::{path::PathBuf, sync::Mutex};

use iced::{Element, Task, widget::tooltip};
use yapfast_core::{
    application::{Action, Relation},
    chat::{ChatMessage, VoicePerson},
    voice::Participant,
};

use super::{Kept, Kind, Plugin, Setting, id, kept::off};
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
        heading: "Volume",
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

pub(super) const VOICE_BUTTONS: Plugin = Plugin {
    id: id::VOICE_BUTTONS,
    name: "Voice buttons",
    about: "Point at someone in the voice lists and buttons show by their name: one opens a chat with them, one mutes them for you (their side hears nothing of it).",
    on_at_first: false,
    settings: &[
        on_switch(
            "chat_button",
            "Chat button",
            "The button that opens a chat with them.",
        ),
        on_switch(
            "mute_button",
            "Mute button",
            "The button that mutes them for you alone, as their voice menu's Local mute does.",
        ),
    ],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const SOLO_AUDIO: Plugin = Plugin {
    id: id::SOLO_AUDIO,
    name: "Solo audio",
    about: "Solo someone in a call (their voice menu) and everyone else drops to the background volume, or goes silent at 0%. Soloing someone else moves it; stopping puts the volumes back as they were.",
    on_at_first: false,
    settings: &[Setting {
        key: "background",
        heading: "Background volume",
        note: "How loud everyone but the soloed one stays. 0 mutes them.",
        kind: Kind::Slider {
            most: 100,
            step: 5,
            unit: "%",
            unless_changed: 0,
        },
    }],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            solo_restore();
        }
    },
    hooks: None,
};

pub(super) const RANDOM_VOICE: Plugin = Plugin {
    id: id::RANDOM_VOICE,
    name: "Random voice",
    about: "A button on your card: join a random voice channel of the servers you're in — any of them, one with people already in it, or an empty one. It can mute or deafen you as it joins.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "which",
            heading: "Which channels",
            note: "Any voice channel, one with people in it, or an empty one.",
            kind: Kind::Choice {
                names: &["Any", "With people", "Empty"],
                values: &[0, 1, 2],
                unless_changed: 0,
            },
        },
        off(
            "mute",
            "Mute when joining",
            "Turns your microphone off as you join.",
        ),
        off(
            "deafen",
            "Deafen when joining",
            "Turns your microphone and sound off as you join.",
        ),
    ],
    apply: |_, _| {},
    hooks: None,
};

pub(super) const BIG_FILE_UPLOAD: Plugin = Plugin {
    id: id::BIG_FILE_UPLOAD,
    name: "Big file upload",
    about: "A file dropped or picked that is over the room's size limit goes to a file host instead, and its link lands in the message box: Catbox (up to 200 MB) or Litterbox (up to 1 GB, kept for 72 hours).",
    on_at_first: false,
    settings: &[Setting {
        key: "host",
        heading: "File host",
        note: "Where the too-large files go. Litterbox keeps them for 72 hours; Catbox keeps them for good.",
        kind: Kind::Choice {
            names: &["Catbox", "Litterbox (72 hours)"],
            values: &[0, 1],
            unless_changed: 0,
        },
    }],
    apply: |_, _| {},
    hooks: None,
};

/// The messages this file's plugins send and answer.
#[derive(Clone, Debug)]
pub enum Calls2 {
    /// A file over the room's limit went to the file host, or why not.
    Uploaded(PathBuf, Result<String, String>),
    /// A voice person row's button: open their chat.
    PersonChat(String),
    /// A voice person row's button: mute (or unmute) them for you.
    PersonMute(String),
    /// Random voice's button: join a random voice channel.
    RandomVoice,
}

/// This file's plugins' message.
pub fn message(event: Calls2) -> Message {
    Message::HaloCord(super::Event::Calls2(event))
}

/// Carries out one of this file's plugins' messages.
pub fn update(app: &mut App, event: Calls2) -> Task<Message> {
    match event {
        Calls2::Uploaded(path, answer) => uploaded(app, &path, &answer),
        Calls2::PersonChat(user) => {
            app.client.dispatch(Action::MessagePerson(user));
            app.sync()
        }
        Calls2::PersonMute(key) => {
            let muted = yapfast_core::volume::muted(&key);
            yapfast_core::volume::mute(&key, !muted);
            app.sync()
        }
        Calls2::RandomVoice => random_voice(app),
    }
}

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
    })() else {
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
    vec![
        MenuRow::new(MenuAct::Plugin, "Cancel friend request", Icon::UserX)
            .key(format!("{}/cancel", id::CANCEL_FRIEND_REQUEST)),
    ]
}

/// Whether `key` is one of this file's person-menu rows.
pub fn owns(key: &str) -> bool {
    [id::CANCEL_FRIEND_REQUEST, id::SOLO_AUDIO]
        .iter()
        .any(|prefix| {
            key.strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('/'))
        })
}

/// What a pick of one of this file's person-menu rows does.
pub fn pick(app: &mut App, key: &str, user: &str) -> Option<Task<Message>> {
    if key == format!("{}/cancel", id::CANCEL_FRIEND_REQUEST) {
        app.client
            .dispatch(Action::RemoveFriendRequest(user.to_owned()));
        app.client
            .dispatch(Action::ShowNotice("Friend request cancelled".to_owned()));
        return Some(app.sync());
    }
    // Solo audio's row, in a voice person's menu (`place` is them).
    if key == format!("{}/solo", id::SOLO_AUDIO) {
        solo_pick(app, user);
        return Some(app.sync());
    }
    None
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
    let mine = state
        .messages
        .iter()
        .position(|one| one.item == message.item);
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

/// Hook: the buttons by someone's name in the voice lists, while Voice
/// buttons is on and their row is pointed at. The mute is the same one
/// their voice menu's Local mute works; a deafen for one person alone
/// isn't in the call's volumes, so there is no such button.
pub fn person_buttons<'a>(
    cx: Ctx<'a>,
    person: &VoicePerson,
    live: Option<&Participant>,
) -> Vec<Element<'a, Message>> {
    let kept = &cx.layout.halocord;
    if !kept.is(id::VOICE_BUTTONS) || person.elsewhere {
        return Vec::new();
    }
    let key = live.map_or_else(|| person.id.clone(), |live| live.person.clone());
    let theme = cx.look.theme;
    let mut buttons = Vec::new();
    if kept.flag(&VOICE_BUTTONS, &VOICE_BUTTONS.settings[0]) {
        buttons.push(
            iced::widget::mouse_area(cx.look.glyph(Icon::MessageCircle, 16, theme.muted))
                .on_press(message(Calls2::PersonChat(key.clone())))
                .interaction(iced::mouse::Interaction::Pointer)
                .into(),
        );
    }
    if kept.flag(&VOICE_BUTTONS, &VOICE_BUTTONS.settings[1]) {
        let (icon, ink) = if yapfast_core::volume::muted(&key) {
            (Icon::MicOff, theme.danger)
        } else {
            (Icon::Mic, theme.muted)
        };
        buttons.push(
            iced::widget::mouse_area(cx.look.glyph(icon, 16, ink))
                .on_press(message(Calls2::PersonMute(key)))
                .interaction(iced::mouse::Interaction::Pointer)
                .into(),
        );
    }
    buttons
}

/// Who is soloed, and what the others' volumes were before, so stopping
/// puts them back.
static SOLO_TARGET: Mutex<Option<String>> = Mutex::new(None);
static SOLOED: Mutex<Vec<(String, f32)>> = Mutex::new(Vec::new());

/// Whether `person` is the one soloed now (Solo audio).
pub fn soloed(person: &str) -> bool {
    SOLO_TARGET
        .lock()
        .is_ok_and(|target| target.as_deref() == Some(person))
}

/// Puts the volumes solo audio changed back, and forgets the solo.
fn solo_restore() {
    if let Ok(mut changed) = SOLOED.lock() {
        for (person, percent) in changed.drain(..) {
            yapfast_core::volume::mute(&person, false);
            yapfast_core::volume::set(
                yapfast_core::volume::Kind::Voice,
                &person,
                yapfast_core::volume::from_slider(percent),
            );
        }
    }
    if let Ok(mut target) = SOLO_TARGET.lock() {
        *target = None;
    }
}

/// Solo audio's row in a voice person's menu: solo them, or stop.
fn solo_pick(app: &mut App, person: &str) {
    let stopping = soloed(person);
    solo_restore();
    if stopping {
        app.client
            .dispatch(Action::ShowNotice("Solo audio off".to_owned()));
        return;
    }
    if let Ok(mut target) = SOLO_TARGET.lock() {
        *target = Some(person.to_owned());
    }
    let name = app
        .client
        .state()
        .person(person)
        .map(|member| member.name.clone())
        .unwrap_or_else(|| person.to_owned());
    app.client
        .dispatch(Action::ShowNotice(format!("Soloing {name}")));
}

/// Hook: the state changed. While Solo audio is on and someone is soloed,
/// keeps everyone else in the call at the background volume — new joiners
/// too. People you muted yourself are left as they are, and anyone who
/// leaves gets their volume back.
pub fn solo_audio(app: &mut App) {
    let kept = &app.layout.halocord;
    if !kept.is(id::SOLO_AUDIO) {
        if SOLOED.lock().is_ok_and(|changed| !changed.is_empty()) {
            solo_restore();
        }
        return;
    }
    let Some(target) = SOLO_TARGET.lock().ok().and_then(|target| target.clone()) else {
        return;
    };
    let background = kept.value(&SOLO_AUDIO, &SOLO_AUDIO.settings[0]);
    let others: Vec<String> = app
        .client
        .state()
        .voice
        .participants
        .iter()
        .filter(|one| !one.local && one.person != target)
        .map(|one| one.person.clone())
        .collect();
    if let Ok(mut changed) = SOLOED.lock() {
        changed.retain(|(person, percent)| {
            if others.iter().any(|one| one == person) {
                return true;
            }
            yapfast_core::volume::mute(person, false);
            yapfast_core::volume::set(
                yapfast_core::volume::Kind::Voice,
                person,
                yapfast_core::volume::from_slider(*percent),
            );
            false
        });
    }
    for person in others {
        let known = SOLOED
            .lock()
            .is_ok_and(|changed| changed.iter().any(|(one, _)| one == &person));
        // Yours to mute stays yours; the solo doesn't touch it.
        if known || yapfast_core::volume::muted(&person) {
            continue;
        }
        let percent = yapfast_core::volume::to_slider(yapfast_core::volume::get(
            yapfast_core::volume::Kind::Voice,
            &person,
        ));
        if background == 0 {
            yapfast_core::volume::mute(&person, true);
        } else {
            yapfast_core::volume::set(
                yapfast_core::volume::Kind::Voice,
                &person,
                yapfast_core::volume::from_slider(background as f32),
            );
        }
        if let Ok(mut changed) = SOLOED.lock() {
            changed.push((person, percent));
        }
    }
}

/// What Random voice asked for as it joined: mute, deafen.
static WANTED: Mutex<Option<(bool, bool)>> = Mutex::new(None);

/// Hook: the state changed. Random voice's mute and deafen go once the
/// joined call is up; Discord takes them during the join, so they're
/// waiting here for it.
pub fn random_settle(app: &mut App) {
    let Some((mute, deafen)) = WANTED.lock().ok().and_then(|want| *want) else {
        return;
    };
    let voice = &app.client.state().voice;
    if voice.phase != yapfast_core::voice::Phase::Connected {
        return;
    }
    if let Ok(mut want) = WANTED.lock() {
        *want = None;
    }
    if mute {
        app.client
            .dispatch(Action::Voice(yapfast_core::voice::Command::Mute(true)));
    }
    if deafen {
        app.client
            .dispatch(Action::Voice(yapfast_core::voice::Command::Deafen(true)));
    }
}

/// Random voice's button: join a voice channel that fits its settings.
pub fn random_voice(app: &mut App) -> Task<Message> {
    let kept = &app.layout.halocord;
    if !kept.is(id::RANDOM_VOICE) {
        return Task::none();
    }
    let which = kept.value(&RANDOM_VOICE, &RANDOM_VOICE.settings[0]);
    let candidates: Vec<String> = app
        .client
        .state()
        .rooms
        .iter()
        .filter(|room| room.voice && !room.direct && !room.locked && !room.join_locked)
        .filter(|room| match which {
            1 => !room.people.is_empty(),
            2 => room.people.is_empty(),
            _ => true,
        })
        .map(|room| room.id.clone())
        .collect();
    let Some(room) = (!candidates.is_empty()).then(|| pick_random(&candidates)) else {
        app.client
            .dispatch(Action::ShowNotice("No voice channel fits".to_owned()));
        return app.sync();
    };
    app.client.dispatch(Action::RequestJoinVoice(room));
    // The plugin's own doing, so it skips the "switch call?" prompt.
    app.client.dispatch(Action::ConfirmVoiceSwitch);
    let mute = kept.flag(&RANDOM_VOICE, &RANDOM_VOICE.settings[1]);
    let deafen = kept.flag(&RANDOM_VOICE, &RANDOM_VOICE.settings[2]);
    if mute || deafen {
        if let Ok(mut want) = WANTED.lock() {
            *want = Some((mute, deafen));
        }
    }
    app.sync()
}

/// One of `candidates`, by the clock's nanoseconds, which differ each press.
fn pick_random(candidates: &[String]) -> String {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.subsec_nanos() as u64)
        .unwrap_or(0);
    let seed = since.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    candidates[(seed >> 33) as usize % candidates.len()].clone()
}

/// Where the too-large files go (Big file upload): endpoint, name, and
/// whether it's the temporary one.
fn upload_host(kept: &Kept) -> (&'static str, &'static str, bool) {
    let litter = kept.value(&BIG_FILE_UPLOAD, &BIG_FILE_UPLOAD.settings[0]) == 1;
    (
        if litter {
            "https://litterbox.catbox.moe/resources/internals/api.php"
        } else {
            "https://catbox.moe/user/api.php"
        },
        if litter { "Litterbox" } else { "Catbox" },
        litter,
    )
}

/// Hook: files for the next message, while Big file upload is on. The ones
/// over the room's limit go to the file host (each link lands in the
/// message box as it finishes); the rest stage as usual. `None` leaves the
/// staging to the caller.
pub fn stage_over_limit(app: &mut App, paths: Vec<PathBuf>) -> Option<Task<Message>> {
    let kept = &app.layout.halocord;
    if !kept.is(id::BIG_FILE_UPLOAD) || paths.is_empty() {
        return None;
    }
    let limit = app
        .client
        .state()
        .selected_room()
        .map_or(0, |room| room.upload_limit);
    if limit == 0 {
        return None;
    }
    let (small, big): (Vec<_>, Vec<_>) = paths
        .into_iter()
        .partition(|path| std::fs::metadata(path).is_ok_and(|metadata| metadata.len() <= limit));
    if big.is_empty() {
        return None;
    }
    if !small.is_empty() {
        app.client.dispatch(Action::Stage(small));
    }
    let (endpoint, host, litter) = upload_host(kept);
    for path in &big {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("The file");
        app.client.dispatch(Action::ShowNotice(format!(
            "{name} is over the limit; it goes to {host}"
        )));
    }
    let tasks: Vec<_> = big
        .into_iter()
        .map(|path| {
            Task::perform(upload(path.clone(), endpoint, litter), move |answer| {
                message(Calls2::Uploaded(path.clone(), answer))
            })
        })
        .collect();
    Some(Task::batch(tasks))
}

/// Sends `path`'s bytes to the file host, as the upload pages take them,
/// and gives back the link it answers with.
async fn upload(path: PathBuf, endpoint: &str, litter: bool) -> Result<String, String> {
    let read = {
        let path = path.clone();
        tokio::task::spawn_blocking(move || std::fs::read(&path))
            .await
            .map_err(|_| "the upload was cut short".to_owned())?
            .map_err(|error| format!("the file could not be read: {error}"))?
    };
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file")
        .replace(['"', '\r', '\n'], "_");
    let boundary = format!("yapfast{:016x}", std::process::id() as u64);
    let mut body = Vec::with_capacity(read.len() + 512);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"reqtype\"\r\n\r\nfileupload\r\n"
        )
        .as_bytes(),
    );
    if litter {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"time\"\r\n\r\n72h\r\n")
                .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"fileToUpload\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&read);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let client = reqwest::Client::new();
    let answer = client
        .post(endpoint)
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|error| format!("the host could not be reached: {error}"))?;
    let status = answer.status();
    let text = answer
        .text()
        .await
        .map_err(|_| "the host's answer could not be read".to_owned())?;
    let link = text.trim();
    if !status.is_success() || !link.starts_with("http") {
        let said = if link.is_empty() {
            format!("{status}")
        } else {
            link.chars().take(80).collect()
        };
        return Err(format!("the host said {said}"));
    }
    Ok(link.to_owned())
}

/// A file went to the file host (Big file upload): its link lands in the
/// message box, under what was already there.
fn uploaded(app: &mut App, path: &PathBuf, answer: &Result<String, String>) -> Task<Message> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("The file")
        .to_owned();
    match answer {
        Ok(link) => {
            let draft = app.client.state().draft().trim().to_owned();
            let body = if draft.is_empty() {
                link.clone()
            } else {
                format!("{draft}\n{link}")
            };
            app.client.dispatch(Action::SetDraft(body));
            app.client.dispatch(Action::ShowNotice(format!(
                "{name} is on the host; its link is in the message box"
            )));
        }
        Err(error) => {
            app.client.dispatch(Action::ShowNotice(format!(
                "{name} could not go to the file host: {error}"
            )));
        }
    }
    app.sync()
}
