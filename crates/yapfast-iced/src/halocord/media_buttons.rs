//! The media plugins' buttons by the message box: GIF maker, Clip upload and
//! Voice messages. They sit before the box's own buttons, in a Discord room
//! where files can go in the message, each only while its plugin is on.

use iced::{Alignment, Color, Element, widget::container, widget::row};

use super::{clip_upload, gif_maker, voice_messages};
use crate::{
    app::Message,
    ctx::Ctx,
    pictures::Icon,
};

/// One round button of the message box, in the box's own look.
pub fn slot<'a>(
    cx: Ctx<'a>,
    icon: Icon,
    label: &'static str,
    message: Option<Message>,
) -> Element<'a, Message> {
    slot_tinted(cx, icon, label, cx.look.theme.secondary, message)
}

/// [`slot`] in another colour, such as a recording's red.
pub fn slot_tinted<'a>(
    cx: Ctx<'a>,
    icon: Icon,
    label: &'static str,
    tint: Color,
    message: Option<Message>,
) -> Element<'a, Message> {
    container(crate::composer::composer_button(
        cx, icon, label, 20, tint, message,
    ))
    .padding(iced::Padding::ZERO.bottom(crate::composer::BUTTON_INSET))
    .into()
}

/// Hook: the media plugins' buttons before the message box's `buttons`
/// (`docs/halocord.md`).
pub fn buttons<'a>(
    cx: Ctx<'a>,
    buttons: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let discord = cx
        .state
        .selected
        .as_deref()
        .and_then(yapfast_core::discord::parse_room)
        .is_some();
    if !discord {
        return buttons.into();
    }
    let found: Vec<Element<'a, Message>> = [
        gif_maker::button(cx),
        clip_upload::button(cx),
        voice_messages::button(cx),
    ]
    .into_iter()
    .flatten()
    .collect();
    if found.is_empty() {
        return buttons.into();
    }
    let mut line = row![];
    for button in found {
        line = line.push(button);
    }
    line.push(buttons.into())
        .spacing(6)
        .align_y(Alignment::End)
        .into()
}
