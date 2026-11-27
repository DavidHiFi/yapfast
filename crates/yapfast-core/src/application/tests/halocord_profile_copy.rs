//! HaloCord's Profile copy button: another person's open profile, written
//! over this account's own.

use super::*;
use crate::chat::PickedPicture;

fn viewing(id: &str) -> Application {
    let mut app = discord_server();
    app.state.panel_profile = Some(Arc::new(ProfileView {
        profile: chat::Profile {
            id: id.into(),
            name: "Mina".into(),
            pronouns: "she/her".into(),
            bio: "hello **there**".into(),
            accent: Some(0x112233),
            theme: Some([0x0A0B0C, 0x0D0E0F]),
            ..chat::Profile::default()
        },
        ..ProfileView::default()
    }));
    app
}

#[test]
fn halocord_profile_copy_writes_their_open_profile_over_the_accounts() {
    let mut app = viewing("55");
    let avatar = PickedPicture {
        mime: "image/png",
        data: Arc::from(&b"avatar"[..]),
        preview: Arc::new(chat::Picture::default()),
    };
    let effects = app.dispatch(Action::CopyProfile {
        user: "55".into(),
        copied: CopiedProfile {
            name: true,
            avatar: Some(avatar),
            banner: None,
        },
    });
    let [Effect::Backend(Command::Discord(DiscordCommand::SaveProfile { server, change }))] =
        <[_; 1]>::try_from(effects).ok().unwrap()
    else {
        panic!("a profile was not saved");
    };
    assert_eq!(server, None, "the main profile, not a server's");
    assert_eq!(change.name.as_deref(), Some("Mina"));
    assert_eq!(change.pronouns.as_deref(), Some("she/her"));
    assert_eq!(change.bio.as_deref(), Some("hello **there**"));
    assert_eq!(change.accent, Some(Some(0x112233)));
    assert_eq!(change.theme, Some(Some([0x0A0B0C, 0x0D0E0F])));
    assert!(matches!(change.avatar, Some(Some(_))));
    assert!(change.banner.is_none(), "a banner not taken stays as it is");
    assert!(
        app.state
            .notice
            .as_deref()
            .is_some_and(|words| words.contains("Mina"))
    );
}

#[test]
fn halocord_profile_copy_keeps_the_name_unless_asked() {
    let mut app = viewing("55");
    let effects = app.dispatch(Action::CopyProfile {
        user: "55".into(),
        copied: CopiedProfile::default(),
    });
    let [Effect::Backend(Command::Discord(DiscordCommand::SaveProfile { change, .. }))] =
        <[_; 1]>::try_from(effects).ok().unwrap()
    else {
        panic!("a profile was not saved");
    };
    assert!(change.name.is_none());
}

#[test]
fn halocord_profile_copy_needs_their_profile_open() {
    let mut app = viewing("55");
    let effects = app.dispatch(Action::CopyProfile {
        user: "77".into(),
        copied: CopiedProfile::default(),
    });
    assert!(effects.is_empty());
    assert_eq!(
        app.state.notice.as_deref(),
        Some("Open their profile first, then copy it.")
    );
    let effects = app.dispatch(Action::CopyProfile {
        user: "@mina:matrix.org".into(),
        copied: CopiedProfile::default(),
    });
    assert!(effects.is_empty());
    assert_eq!(
        app.state.notice.as_deref(),
        Some("Only a Discord profile can be copied.")
    );
}
