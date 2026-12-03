//! Dead members: a greyed "Left" tag after the name of someone who has left
//! the server a chat is in. Discord says so when they leave while the app
//! is open, or when the app asks for an author it doesn't know and Discord
//! finds no such member.

use super::{Hooks, Tag};
use crate::{application::Application, chat::ChatMessage};

const MUTED: u32 = 0x80848e;

/// The plugin's hook: its tag in a server's chat.
pub struct DeadMembers;

impl Hooks for DeadMembers {
    fn id(&self) -> &'static str {
        "dead-members"
    }

    #[cfg_attr(not(feature = "discord"), allow(unused_variables))]
    fn extras(&self, message: &ChatMessage, app: &Application) -> Vec<Tag> {
        #[cfg(feature = "discord")]
        {
            let (Some(place), Some(user)) = (
                app.state.selected.as_deref(),
                crate::discord::sender_user(&message.sender),
            ) else {
                return Vec::new();
            };
            if !message.own && app.left_server(place, user) {
                return vec![Tag {
                    text: "Left",
                    crown: false,
                    color: Some(MUTED),
                }];
            }
        }
        Vec::new()
    }
}

#[cfg(all(test, feature = "discord"))]
mod tests {
    use super::*;
    use crate::{
        application::member_server,
        halocord::{extras, plug},
    };

    fn said_by(user: &str) -> ChatMessage {
        ChatMessage {
            sender: crate::discord::sender_id(user),
            ..ChatMessage::default()
        }
    }

    #[test]
    fn only_someone_who_left_gets_the_tag() {
        // Eve, "5", left; Dave, "4", is still a member; "77" was never asked.
        let app = member_server(&["30"]);
        assert!(extras(&said_by("5"), &app).is_empty());
        plug(&DeadMembers, true);
        let tags = extras(&said_by("5"), &app);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].text, "Left");
        assert!(extras(&said_by("4"), &app).is_empty());
        assert!(extras(&said_by("77"), &app).is_empty());
        plug(&DeadMembers, false);
    }
}
