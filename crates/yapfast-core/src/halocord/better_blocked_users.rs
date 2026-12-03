//! Better blocked users: a search box over Settings' list of blocked
//! Discord accounts, which finds them by name, username or id.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::chat::Blocked;

#[cfg(not(test))]
static ON: AtomicBool = AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    // Each test turns its own on, out of the way of the tests beside it.
    static ON: AtomicBool = const { AtomicBool::new(false) };
}

/// Turns the plugin on or off.
pub fn set(on: bool) {
    #[cfg(not(test))]
    ON.store(on, Ordering::Relaxed);
    #[cfg(test)]
    ON.with(|cell| cell.store(on, Ordering::Relaxed));
}

/// Whether the blocked list has its search box.
pub fn on() -> bool {
    #[cfg(not(test))]
    return ON.load(Ordering::Relaxed);
    #[cfg(test)]
    return ON.with(|cell| cell.load(Ordering::Relaxed));
}

/// Whether `person` is found by `search`: every word of it in their name
/// or username, any case, or their whole id. An empty search finds all.
pub fn finds(search: &str, person: &Blocked) -> bool {
    let search = search.trim();
    if search.is_empty() || search == person.id {
        return true;
    }
    let names = format!(
        "{} {}",
        person.name,
        person.username.as_deref().unwrap_or_default()
    )
    .to_lowercase();
    search
        .to_lowercase()
        .split_whitespace()
        .all(|word| names.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blocked_account_is_found_by_name_username_or_id() {
        let ann = Blocked {
            id: "42".into(),
            name: "Ann Lee".into(),
            username: Some("annie".into()),
            avatar: None,
        };
        assert!(finds("", &ann));
        assert!(finds("  ", &ann));
        assert!(finds("ann", &ann));
        assert!(finds("LEE", &ann));
        assert!(finds("lee ann", &ann), "words in any order");
        assert!(finds("annie", &ann), "the username");
        assert!(finds("42", &ann), "the id");
        assert!(!finds("4", &ann), "only the whole id");
        assert!(!finds("bob", &ann));
        assert!(!finds("ann bob", &ann), "every word must be found");
    }
}
