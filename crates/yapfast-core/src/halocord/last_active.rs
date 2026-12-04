//! Last active: a row in a Discord user's menu that searches the open chat
//! for what they wrote last. The results list newest first, so the top
//! one is their last message; a click on it jumps there.

use super::{Hooks, Picked, discord_user};
use crate::application::Action;

pub struct LastActive;

impl Hooks for LastActive {
    fn id(&self) -> &'static str {
        "last-active"
    }

    fn person_menu(&self, user: &str) -> Vec<(&'static str, &'static str)> {
        discord_user(user).map_or_else(Vec::new, |_| vec![("find", "Find their last message")])
    }

    fn person_pick(&self, action: &str, user: &str) -> Picked {
        Picked {
            actions: discord_user(user)
                .filter(|_| action == "find")
                .map(|id| vec![Action::Search(format!("from:{id}"))])
                .unwrap_or_default(),
            ..Picked::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::halocord::{person_menu, person_pick, plug};

    #[test]
    fn the_row_searches_the_chat_for_what_they_wrote() {
        assert!(person_menu("123").is_empty());
        plug(&LastActive, true);
        assert_eq!(
            person_menu("123"),
            [("last-active/find".to_owned(), "Find their last message")]
        );
        let picked = person_pick("last-active/find", "123");
        assert!(matches!(
            picked.actions.as_slice(),
            [Action::Search(query)] if query == "from:123"
        ));
        plug(&LastActive, false);
        assert!(person_pick("last-active/find", "123").actions.is_empty());
    }

    #[test]
    fn other_networks_people_get_no_row() {
        plug(&LastActive, true);
        assert!(person_menu("@sam:matrix.org").is_empty());
    }
}
