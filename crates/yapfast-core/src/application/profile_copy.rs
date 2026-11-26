//! Profile copy button: another person's profile, as their open card shows
//! it, written over this account's own. The window downloads their pictures;
//! this builds the change and asks Discord, as the profile editor's Save
//! does.

use super::*;
use crate::chat::{PickedPicture, ProfileChange};

/// What the copy takes besides the text and colours of the profile: the
/// pictures as the window downloaded them, and whether the display name goes
/// too.
#[derive(Clone, Debug, Default)]
pub struct CopiedProfile {
    pub name: bool,
    pub avatar: Option<PickedPicture>,
    pub banner: Option<PickedPicture>,
}

impl Application {
    /// `user`'s profile, from the card of theirs that's open.
    pub fn open_profile_of(&self, user: &str) -> Option<&chat::Profile> {
        [
            self.state.profile.as_ref(),
            self.state.panel_profile.as_ref(),
        ]
        .into_iter()
        .flatten()
        .map(|view| &view.profile)
        .find(|profile| profile.id == user)
    }

    pub(super) fn copy_profile(&mut self, user: String, copied: CopiedProfile) -> Vec<Effect> {
        if self.state.preview {
            return vec![];
        }
        // Only a Discord profile has the pronouns, bio and colours to take.
        if user.parse::<u64>().is_err() {
            self.state.notice = Some("Only a Discord profile can be copied.".to_owned());
            return vec![];
        }
        let Some(profile) = self.open_profile_of(&user) else {
            self.state.notice = Some("Open their profile first, then copy it.".to_owned());
            return vec![];
        };
        let change = ProfileChange {
            name: copied.name.then(|| profile.name.clone()),
            pronouns: Some(profile.pronouns.clone()),
            bio: Some(profile.bio.clone()),
            avatar: copied.avatar.map(Some),
            banner: copied.banner.map(Some),
            accent: Some(profile.accent),
            theme: Some(profile.theme),
            ..ProfileChange::default()
        };
        let name = profile.name.clone();
        self.state.notice = Some(format!(
            "Copying {name}'s profile onto yours. It shows once Discord has taken it."
        ));
        vec![Effect::Backend(Command::Discord(
            DiscordCommand::SaveProfile {
                server: None,
                change: Box::new(change),
            },
        ))]
    }
}
