//! Voice messages: a microphone button by the message box. Press it to
//! start recording, press again to stop; the recording is added to your
//! message as Discord's own apps send a voice message, with its length and
//! waveform. It records from the default microphone, up to five minutes.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use iced::{
    Alignment, Element, Subscription, Task,
    widget::{container, row, text},
};
use yapfast_core::{
    application::Action,
    voice_recording::{FILE_NAME, Recorded, Recorder},
    yapfast_discord::halocord::staged::{self, Kind as Staged},
};

use super::{
    Plugin, media_buttons,
    port_media::{self, Media, ids},
};
use crate::{
    app::{App, Message},
    ctx::Ctx,
    pictures::Icon,
};

pub const VOICE_MESSAGES: Plugin = Plugin {
    id: ids::VOICE_MESSAGES,
    name: "Voice messages",
    about: "A microphone button by the message box. Press it to record, press again to stop, then send the voice message like on the phone app. It uses your default microphone and takes up to five minutes.",
    on_at_first: false,
    settings: &[],
    apply: |kept, plugin| {
        // Turning it off in the middle of a recording drops the recording.
        if !kept.on(plugin) {
            cancel();
        }
    },
    hooks: None,
};

/// The recording in progress, if there is one. One at a time, for the whole
/// window.
static RECORDING: Mutex<Option<Recorder>> = Mutex::new(None);

fn recording<R>(with: impl FnOnce(&mut Option<Recorder>) -> R) -> R {
    with(&mut RECORDING.lock().unwrap_or_else(PoisonError::into_inner))
}

/// How long the recording has gone, or none when there isn't one.
pub fn elapsed() -> Option<Duration> {
    recording(|now| now.as_ref().map(Recorder::elapsed))
}

/// Drops a recording in progress without keeping it.
pub fn cancel() {
    if let Some(recorder) = recording(Option::take) {
        std::thread::spawn(move || {
            drop(recorder.finish());
        });
    }
}

/// Hook: the microphone button, while Voice messages is on. While recording
/// it stays, in red with the time, even when the message is full.
pub fn button<'a>(cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    if !cx.layout.halocord.on(&VOICE_MESSAGES) {
        return None;
    }
    let press = Some(port_media::message(Media::VoiceToggle));
    if let Some(time) = elapsed() {
        let seconds = time.as_secs();
        let clock = container(
            text(format!("{}:{:02}", seconds / 60, seconds % 60))
                .size(13)
                .color(cx.look.theme.danger),
        )
        .padding(iced::Padding::ZERO.bottom(crate::composer::BUTTON_INSET + 8.0));
        let stop = media_buttons::slot_tinted(
            cx,
            Icon::Mic,
            "Stop recording and add the voice message",
            cx.look.theme.danger,
            press,
        );
        return Some(row![clock, stop].spacing(4).align_y(Alignment::End).into());
    }
    cx.state
        .can_attach()
        .then(|| media_buttons::slot(cx, Icon::Mic, "Record a voice message", press))
}

/// Twice a second while recording, so the time moves and a recording that
/// ended by itself (the longest length, or a microphone that stopped) is
/// picked up.
pub fn subscription(app: &App) -> Option<Subscription<Message>> {
    (app.layout.halocord.on(&VOICE_MESSAGES) && elapsed().is_some()).then(|| {
        iced::time::every(Duration::from_millis(500)).map(|_| port_media::message(Media::VoiceTick))
    })
}

/// The button pressed: start, or stop and keep.
pub fn toggle(app: &mut App) -> Task<Message> {
    if !app.layout.halocord.on(&VOICE_MESSAGES) {
        return Task::none();
    }
    match recording(Option::take) {
        None => {
            if !app.client.state().can_attach() {
                return port_media::say(app, "There's no room for a voice message here.");
            }
            recording(|now| *now = Some(Recorder::start()));
            Task::none()
        }
        Some(recorder) => finish(recorder),
    }
}

/// A tick: a recording that ended by itself is finished.
pub fn tick(_: &mut App) -> Task<Message> {
    let ended = recording(|now| {
        now.as_ref()
            .is_some_and(Recorder::ended)
            .then(|| now.take())
    })
    .flatten();
    ended.map_or_else(Task::none, finish)
}

/// Stops `recorder` off the window's thread and carries what it made.
fn finish(recorder: Recorder) -> Task<Message> {
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || recorder.finish())
                .await
                .unwrap_or_else(|_| Err("The recording broke off.".to_owned()))
        },
        |made| port_media::message(Media::VoiceMade(made)),
    )
}

/// The recording came: it goes in the message as a voice message, or the
/// notice says why not.
pub fn made(app: &mut App, made: Result<Recorded, String>) -> Task<Message> {
    match made {
        Ok(recorded) => {
            staged::mark(
                FILE_NAME,
                Staged::Voice {
                    seconds: recorded.seconds,
                    waveform: recorded.waveform,
                },
            );
            app.client.dispatch(Action::Stage(vec![recorded.path]));
            app.sync()
        }
        Err(words) => port_media::say(app, &words),
    }
}
