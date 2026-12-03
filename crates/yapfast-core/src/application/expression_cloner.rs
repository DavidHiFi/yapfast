//! Expression cloner: an emoji or sticker seen in chat, added to one of
//! this account's own servers. The window downloads the picture; this
//! checks the account may add one there and asks Discord, as the server's
//! Emoji and Stickers pages do for a file chosen.

use super::*;
use crate::chat::{EmojiAction, Permission, PickedPicture, StickerAction, StickerForm};

/// What is copied, with its picture as the window downloaded it.
#[derive(Clone, Debug)]
pub enum Cloned {
    Emoji {
        name: String,
        picture: PickedPicture,
    },
    Sticker {
        name: String,
        picture: PickedPicture,
    },
}

impl Cloned {
    fn name(&self) -> &str {
        match self {
            Cloned::Emoji { name, .. } | Cloned::Sticker { name, .. } => name,
        }
    }
}

impl Application {
    /// The Discord servers this account may add an emoji or sticker to, as
    /// `(server, name)`, in the rail's order.
    pub fn expression_servers(&self) -> Vec<(String, String)> {
        self.state
            .servers
            .iter()
            .filter(|server| server.discord)
            .filter(|server| {
                self.may(&server.id, Permission::CreateExpressions)
                    || self.may(&server.id, Permission::ManageExpressions)
            })
            .map(|server| (server.id.clone(), server.name.clone()))
            .collect()
    }

    pub(super) fn clone_expression(&mut self, server: String, cloned: Cloned) -> Vec<Effect> {
        if self.state.preview {
            return vec![];
        }
        let Some(place) = self
            .expression_servers()
            .into_iter()
            .find(|(id, _)| *id == server)
        else {
            self.state.notice = Some("You can't add emoji or stickers to that server.".to_owned());
            return vec![];
        };
        let kind = match cloned {
            Cloned::Emoji { .. } => "emoji",
            Cloned::Sticker { .. } => "sticker",
        };
        self.state.notice = Some(format!(
            "Adding the {kind} {} to {}. It shows in the server's {kind} list once Discord has taken it.",
            cloned.name(),
            place.1
        ));
        let command = match cloned {
            Cloned::Emoji { name, picture } => DiscordCommand::Emoji {
                server,
                action: EmojiAction::Upload { name, picture },
            },
            Cloned::Sticker { name, picture } => DiscordCommand::Stickers {
                server,
                action: Box::new(StickerAction::Upload {
                    form: StickerForm {
                        tags: name.clone(),
                        name,
                        description: String::new(),
                    },
                    file: picture,
                }),
            },
        };
        vec![Effect::Backend(Command::Discord(command))]
    }
}
