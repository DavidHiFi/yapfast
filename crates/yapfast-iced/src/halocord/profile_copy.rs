//! Profile copy button: "Copy profile to mine" in the right-click menu of a
//! person whose profile card is open. It takes their pronouns, About me,
//! banner colour and theme, and, unless turned off, their avatar and banner
//! pictures, and saves them as this account's own profile. The window
//! downloads the pictures from Discord's picture servers; the core builds the
//! change and asks Discord (`application/profile_copy.rs`).

use iced::Task;
use yapfast_core::{
    application::{AppState, CopiedProfile},
    chat::Profile,
};

use super::{
    Kind, Plugin, Setting,
    expression_cloner::{client, get, picked},
    port_media::{self, Media, ids},
};
use crate::{
    app::{App, Message},
    menus::{MenuAct, MenuRow},
    pictures::Icon,
};

pub const PROFILE_COPY_BUTTON: Plugin = Plugin {
    id: ids::PROFILE_COPY_BUTTON,
    name: "Profile copy button",
    about: "\"Copy profile to mine\" in the menu of a person whose profile you have open: their pronouns, About me, colours and, if you like, name and pictures become your own profile.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "pictures",
            heading: "Copy their pictures",
            note: "Their avatar and banner replace yours. Off, only the text and colours are copied.",
            kind: Kind::Switch {
                unless_changed: true,
            },
        },
        Setting {
            key: "name",
            heading: "Copy their display name",
            note: "Your display name becomes theirs.",
            kind: Kind::Switch {
                unless_changed: false,
            },
        },
    ],
    apply: |_, _| {},
    hooks: None,
};

/// `user`'s profile, from their open card, when it's a Discord one.
fn open_profile(state: &AppState, user: &str) -> Option<Profile> {
    if user.parse::<u64>().is_err() {
        return None;
    }
    [state.profile.as_ref(), state.panel_profile.as_ref()]
        .into_iter()
        .flatten()
        .find(|view| view.profile.id == user)
        .map(|view| view.profile.clone())
}

/// Hook: the row for `user`'s menu, while the plugin is on and their card
/// is open.
pub fn row(app: &App, user: &str) -> Option<MenuRow> {
    if !app.layout.halocord.is(ids::PROFILE_COPY_BUTTON)
        || open_profile(app.client.state(), user).is_none()
    {
        return None;
    }
    Some(
        MenuRow::new(MenuAct::Plugin, "Copy profile to mine", Icon::Palette)
            .key(ids::PROFILE_COPY_BUTTON),
    )
}

/// The address of a picture at the size a copy wants, none for Discord's
/// stand-in avatars, which nobody chose.
fn sized(url: &str) -> Option<String> {
    if url.contains("/embed/avatars/") {
        return None;
    }
    let (path, _) = url.split_once('?').unwrap_or((url, ""));
    Some(format!("{path}?size=1024"))
}

/// The pictures of `profile`, down from Discord's servers.
async fn pictures(
    avatar: Option<String>,
    banner: Option<String>,
    name: bool,
) -> Result<CopiedProfile, String> {
    let client = client()?;
    let mut copied = CopiedProfile {
        name,
        ..CopiedProfile::default()
    };
    if let Some(url) = avatar.as_deref().and_then(sized) {
        let data = get(&client, &url).await?;
        copied.avatar = Some(picked(data.clone(), &data)?);
    }
    if let Some(url) = banner.as_deref().and_then(sized) {
        let data = get(&client, &url).await?;
        copied.banner = Some(picked(data.clone(), &data)?);
    }
    Ok(copied)
}

/// A pick of the row: fetch their pictures when asked to, then save.
pub fn pick(app: &App, user: &str) -> Option<Task<Message>> {
    let profile = open_profile(app.client.state(), user)?;
    let kept = &app.layout.halocord;
    let with_pictures = kept.flag(&PROFILE_COPY_BUTTON, &PROFILE_COPY_BUTTON.settings[0]);
    let name = kept.flag(&PROFILE_COPY_BUTTON, &PROFILE_COPY_BUTTON.settings[1]);
    let user = user.to_owned();
    let (avatar, banner) = if with_pictures {
        (profile.avatar, profile.banner)
    } else {
        (None, None)
    };
    if avatar.is_none() && banner.is_none() {
        return Some(Task::done(port_media::message(Media::ProfileCopied(
            user,
            Ok(CopiedProfile {
                name,
                ..CopiedProfile::default()
            }),
        ))));
    }
    Some(Task::perform(
        pictures(avatar, banner, name),
        move |result| port_media::message(Media::ProfileCopied(user, result)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halocord_profile_copy_asks_for_big_pictures_and_skips_stand_ins() {
        assert_eq!(
            sized("https://cdn.discordapp.com/avatars/5/abc.png?size=256").as_deref(),
            Some("https://cdn.discordapp.com/avatars/5/abc.png?size=1024")
        );
        assert_eq!(
            sized("https://cdn.discordapp.com/embed/avatars/3.png"),
            None
        );
    }
}
