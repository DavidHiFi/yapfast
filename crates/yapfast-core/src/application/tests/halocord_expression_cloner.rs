//! HaloCord's Expression cloner: an emoji or sticker added to a server.

use super::*;
use crate::chat::{EmojiAction, PickedPicture, StickerAction};
use yapfast_discord::ready::permission;

const SERVER: &str = "discord:10";

fn granting(bits: u64) -> Application {
    let mut app = discord_server();
    change_server(&mut app, |server| {
        server.put_role(
            &serde_json::json!({"id": "20", "name": "Mods", "position": 2,
                                "permissions": bits.to_string()}),
        );
    });
    app
}

fn picked() -> PickedPicture {
    PickedPicture {
        mime: "image/png",
        data: Arc::from(&b"picture"[..]),
        preview: Arc::new(chat::Picture::default()),
    }
}

fn emoji() -> Cloned {
    Cloned::Emoji {
        name: "pog".into(),
        picture: picked(),
    }
}

#[test]
fn halocord_clone_expression_asks_discord_where_the_account_may_add() {
    let mut app = granting(permission::CREATE_GUILD_EXPRESSIONS);
    assert_eq!(app.expression_servers().len(), 1);
    let effects = app.dispatch(Action::CloneExpression {
        server: SERVER.into(),
        cloned: emoji(),
    });
    assert!(matches!(
        <[_; 1]>::try_from(effects).ok(),
        Some([Effect::Backend(Command::Discord(DiscordCommand::Emoji {
            action: EmojiAction::Upload { .. },
            ..
        }))])
    ));
    assert!(
        app.state
            .notice
            .as_deref()
            .is_some_and(|words| words.contains("pog"))
    );

    let effects = app.dispatch(Action::CloneExpression {
        server: SERVER.into(),
        cloned: Cloned::Sticker {
            name: "wave".into(),
            picture: picked(),
        },
    });
    let [Effect::Backend(Command::Discord(DiscordCommand::Stickers { action, .. }))] =
        <[_; 1]>::try_from(effects).ok().unwrap()
    else {
        panic!("a sticker was not asked for");
    };
    let StickerAction::Upload { form, .. } = *action else {
        panic!("not an upload");
    };
    assert_eq!((form.name.as_str(), form.tags.as_str()), ("wave", "wave"));
}

#[test]
fn halocord_clone_expression_refuses_a_server_the_account_may_not_add_to() {
    let mut app = granting(0);
    assert!(app.expression_servers().is_empty());
    let effects = app.dispatch(Action::CloneExpression {
        server: SERVER.into(),
        cloned: emoji(),
    });
    assert!(effects.is_empty());
    assert_eq!(
        app.state.notice.as_deref(),
        Some("You can't add emoji or stickers to that server.")
    );
}
