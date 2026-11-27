//! Clip upload: a button by the message box that picks a video on your
//! computer and adds it to your message. The room's file size limit is
//! checked as for any file (the notice says if it is too big). With "Send as
//! a Discord clip" on, the video is marked as a clip when it is sent.

use std::path::PathBuf;

use iced::{Element, Task};
use yapfast_core::{
    application::Action,
    yapfast_discord::halocord::staged::{self, Kind as Staged},
};

use super::{
    Plugin,
    kept::off,
    media_buttons,
    port_media::{self, Media, ids},
};
use crate::{
    app::{App, Message},
    ctx::Ctx,
    pictures::Icon,
};

/// The videos the picker shows, by what the file ends with.
const VIDEOS: &[&str] = &["mp4", "webm", "mov", "mkv", "m4v"];

pub const CLIP_UPLOAD: Plugin = Plugin {
    id: ids::CLIP_UPLOAD,
    name: "Clip upload",
    about: "A button by the message box: pick a video on your computer and it is added to your message, up to the size your Discord allows.",
    on_at_first: false,
    settings: &[off(
        "as-clip",
        "Send as a Discord clip",
        "Marks the video as a clip when it is sent. Discord may turn this down; off, it goes as an ordinary video.",
    )],
    apply: |_, _| {},
    hooks: None,
};

/// Hook: the button, while Clip upload is on and files can go in the message.
pub fn button<'a>(cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    if !cx.layout.halocord.on(&CLIP_UPLOAD) || !cx.state.can_attach() {
        return None;
    }
    Some(media_buttons::slot(
        cx,
        Icon::Video,
        "Upload a video",
        Some(port_media::message(Media::ClipPick)),
    ))
}

/// Opens the video picker.
pub fn pick() -> Task<Message> {
    Task::perform(
        async {
            rfd::AsyncFileDialog::new()
                .set_title("Pick a video to upload")
                .add_filter("Videos", VIDEOS)
                .pick_file()
                .await
                .map(|file| file.path().to_owned())
        },
        |path| port_media::message(Media::ClipPicked(path)),
    )
}

/// A video was picked: it goes in the message, as a clip if that's on.
pub fn picked(app: &mut App, path: Option<PathBuf>) -> Task<Message> {
    let Some(path) = path else {
        return Task::none();
    };
    let kept = &app.layout.halocord;
    if kept.on(&CLIP_UPLOAD) && kept.flag(&CLIP_UPLOAD, &CLIP_UPLOAD.settings[0]) {
        if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
            staged::mark(name, Staged::Clip);
        }
    }
    app.client.dispatch(Action::Stage(vec![path]));
    app.sync()
}
