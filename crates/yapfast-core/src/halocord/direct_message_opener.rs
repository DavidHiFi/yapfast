//! Direct message opener: the new DM box takes a Discord user id, as
//! Vencord's plugin's "Open DM by User ID" button does, and offers to
//! message whoever has it even when Yapfast has never seen them.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::chat::Contact;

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

/// Whether a typed user id is offered.
pub fn on() -> bool {
    #[cfg(not(test))]
    return ON.load(Ordering::Relaxed);
    #[cfg(test)]
    return ON.with(|cell| cell.load(Ordering::Relaxed));
}

/// Whether `text` looks like a Discord user id: 17 to 20 digits.
fn user_id(text: &str) -> bool {
    (17..=20).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Puts the account with the user id `query` first among `people` the
/// Discord search found, when the plugin is on, the query is an id and
/// that account isn't there already, nor this account itself.
pub fn offer(query: &str, me: Option<&str>, people: &mut Vec<Contact>) {
    let query = query.trim();
    if !on() || !user_id(query) || me == Some(query) || people.iter().any(|p| p.id == query) {
        return;
    }
    people.insert(
        0,
        Contact {
            id: query.to_owned(),
            name: format!("User {query}"),
            detail: "Open a DM by user id".into(),
            avatar: None,
            discord: true,
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "123456789012345678";

    #[test]
    fn a_typed_user_id_is_offered_only_when_on() {
        let mut people = vec![];
        offer(ID, None, &mut people);
        assert!(people.is_empty(), "off: nothing");

        set(true);
        offer(&format!(" {ID} "), None, &mut people);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].id, ID);
        assert!(people[0].discord);

        offer(ID, None, &mut people);
        assert_eq!(people.len(), 1, "never twice");

        let mut people = vec![];
        offer(ID, Some(ID), &mut people);
        assert!(people.is_empty(), "not this account");
        offer("12345", None, &mut people);
        offer("ann", None, &mut people);
        offer("12345678901234567x", None, &mut people);
        assert!(people.is_empty(), "only ids");
    }
}
