//! More user tags: a tag after a name in a server's chat for what the
//! member may do there, as Vencord's plugin draws them: Owner, Admin, Staff
//! (manages the server, channels or roles), Mod (manages messages, kicks or
//! bans), VC Mod (moves, mutes or deafens in voice) and Chat Mod (times
//! people out). Each can be turned off; a member gets the first that fits.

use std::sync::atomic::{AtomicU8, Ordering};

use super::{Hooks, Tag};
use crate::{application::Application, chat::ChatMessage};

/// The tags, in the order they're tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Owner,
    Admin,
    Staff,
    Mod,
    VoiceMod,
    ChatMod,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Owner,
        Kind::Admin,
        Kind::Staff,
        Kind::Mod,
        Kind::VoiceMod,
        Kind::ChatMod,
    ];

    pub fn words(self) -> &'static str {
        match self {
            Kind::Owner => "Owner",
            Kind::Admin => "Admin",
            Kind::Staff => "Staff",
            Kind::Mod => "Mod",
            Kind::VoiceMod => "VC Mod",
            Kind::ChatMod => "Chat Mod",
        }
    }

    fn bit(self) -> u8 {
        1 << self as u8
    }

    /// The permissions that earn the tag; none for Owner, which is by
    /// ownership alone.
    #[cfg(feature = "discord")]
    fn permissions(self) -> u64 {
        use yapfast_discord::ready::permission::*;
        match self {
            Kind::Owner => 0,
            Kind::Admin => ADMINISTRATOR,
            Kind::Staff => MANAGE_GUILD | MANAGE_CHANNELS | MANAGE_ROLES,
            Kind::Mod => MANAGE_MESSAGES | KICK_MEMBERS | BAN_MEMBERS,
            Kind::VoiceMod => MOVE_MEMBERS | MUTE_MEMBERS | DEAFEN_MEMBERS,
            Kind::ChatMod => MODERATE_MEMBERS,
        }
    }
}

/// Discord's blurple, the colour of its own Bot tag, for a member without a
/// role colour.
const BLURPLE: u32 = 0x5865f2;

#[cfg(not(test))]
static SHOWN: AtomicU8 = AtomicU8::new(0b11_1111);

#[cfg(test)]
thread_local! {
    // Each test shows its own, out of the way of the tests beside it.
    static SHOWN: AtomicU8 = const { AtomicU8::new(0b11_1111) };
}

fn shown<T>(with: impl FnOnce(&AtomicU8) -> T) -> T {
    #[cfg(not(test))]
    return with(&SHOWN);
    #[cfg(test)]
    return SHOWN.with(with);
}

/// Shows or hides one tag.
pub fn set_shown(kind: Kind, on: bool) {
    shown(|shown| {
        if on {
            shown.fetch_or(kind.bit(), Ordering::Relaxed)
        } else {
            shown.fetch_and(!kind.bit(), Ordering::Relaxed)
        }
    });
}

/// The first shown tag that fits a member who does or doesn't own the
/// server and holds `permissions` there.
#[cfg(feature = "discord")]
pub fn kind(owner: bool, permissions: u64) -> Option<Kind> {
    let shown = shown(|shown| shown.load(Ordering::Relaxed));
    let admin = permissions & Kind::Admin.permissions() != 0;
    Kind::ALL.into_iter().find(|kind| {
        shown & kind.bit() != 0
            && match kind {
                Kind::Owner => owner,
                // An admin may do everything, as an owner may.
                _ => owner || admin || permissions & kind.permissions() != 0,
            }
    })
}

/// The plugin's hook: its tag in a server's chat.
pub struct MoreUserTags;

impl Hooks for MoreUserTags {
    fn id(&self) -> &'static str {
        "more-user-tags"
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
            if let Some((owner, permissions)) = app.member_standing(place, user)
                && let Some(kind) = kind(owner, permissions)
            {
                return vec![Tag {
                    text: kind.words(),
                    crown: false,
                    color: Some(message.color.unwrap_or(BLURPLE)),
                }];
            }
        }
        Vec::new()
    }
}

#[cfg(all(test, feature = "discord"))]
mod tests {
    use super::*;
    use crate::application::member_server;
    use yapfast_discord::ready::permission::*;

    fn said_by(user: &str) -> ChatMessage {
        ChatMessage {
            sender: crate::discord::sender_id(user),
            ..ChatMessage::default()
        }
    }

    fn all_shown() {
        for kind in Kind::ALL {
            set_shown(kind, true);
        }
    }

    #[test]
    fn each_tag_has_its_permissions() {
        all_shown();
        assert_eq!(kind(true, 0), Some(Kind::Owner));
        assert_eq!(kind(false, ADMINISTRATOR), Some(Kind::Admin));
        assert_eq!(kind(false, MANAGE_CHANNELS), Some(Kind::Staff));
        assert_eq!(kind(false, BAN_MEMBERS), Some(Kind::Mod));
        assert_eq!(kind(false, MOVE_MEMBERS), Some(Kind::VoiceMod));
        assert_eq!(kind(false, MODERATE_MEMBERS), Some(Kind::ChatMod));
        assert_eq!(kind(false, SEND_MESSAGES), None);
        // With Owner and Admin off, an admin still gets the next tag.
        set_shown(Kind::Owner, false);
        set_shown(Kind::Admin, false);
        assert_eq!(kind(true, 0), Some(Kind::Staff));
        assert_eq!(kind(false, ADMINISTRATOR), Some(Kind::Staff));
        set_shown(Kind::Mod, false);
        assert_eq!(
            kind(false, BAN_MEMBERS | MODERATE_MEMBERS),
            Some(Kind::ChatMod)
        );
        all_shown();
    }

    #[test]
    fn members_get_the_first_tag_that_fits() {
        all_shown();
        let app = member_server(&["30"]);
        let tagged = |user: &str| {
            MoreUserTags
                .extras(&said_by(user), &app)
                .first()
                .map(|tag| tag.text)
        };
        // Owen owns it, Gus holds Administrator, Alice manages roles; Dave
        // has nothing to manage.
        assert_eq!(tagged("99"), Some("Owner"));
        assert_eq!(tagged("6"), Some("Admin"));
        assert_eq!(tagged("1"), Some("Staff"));
        assert_eq!(tagged("4"), None);
        assert_eq!(tagged("nobody"), None);
        set_shown(Kind::Staff, false);
        assert_eq!(tagged("1"), Some("Mod"));
        all_shown();
    }
}
