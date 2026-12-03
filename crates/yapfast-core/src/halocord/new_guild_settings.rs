//! New server settings: a server you've just joined gets the notification
//! settings you picked (muted, which messages notify, @everyone and role
//! mentions held back, every channel shown), and every server's menu gets
//! Apply new server settings to set them on one you already have.

use std::{
    collections::HashSet,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use super::{Hooks, Picked};
use crate::{
    application::{Action, Application},
    chat::{Muting, NotificationChange, NotifyLevel},
};

/// What a new server gets. The level is one of [`LEVELS`]' indexes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Defaults {
    pub mute: bool,
    pub level: usize,
    pub everyone: bool,
    pub roles: bool,
    pub show_all: bool,
}

/// Which messages notify, in the order the plugin's setting names them: the
/// server's own default (no level) comes last.
pub const LEVELS: [Option<NotifyLevel>; 4] = [
    Some(NotifyLevel::All),
    Some(NotifyLevel::Mentions),
    Some(NotifyLevel::Nothing),
    None,
];

/// No defaults set: the plugin is out.
const OUT: u32 = 0;

#[cfg(not(test))]
static DEFAULTS: AtomicU32 = AtomicU32::new(OUT);
#[cfg(not(test))]
static KNOWN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    // Each test sets its own, out of the way of the tests beside it.
    static DEFAULTS: AtomicU32 = const { AtomicU32::new(OUT) };
    static KNOWN: Mutex<Option<HashSet<String>>> = const { Mutex::new(None) };
}

fn defaults_cell<T>(with: impl FnOnce(&AtomicU32) -> T) -> T {
    #[cfg(not(test))]
    return with(&DEFAULTS);
    #[cfg(test)]
    return DEFAULTS.with(with);
}

fn known_cell<T>(with: impl FnOnce(&mut Option<HashSet<String>>) -> T) -> T {
    let run = |known: &Mutex<Option<HashSet<String>>>| {
        with(
            &mut known
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    };
    #[cfg(not(test))]
    return run(&KNOWN);
    #[cfg(test)]
    return KNOWN.with(run);
}

/// Sets what a new server gets, or takes the plugin out for `None`.
pub fn set(defaults: Option<Defaults>) {
    let packed = defaults.map_or(OUT, |defaults| {
        1 << 31
            | u32::from(defaults.mute)
            | u32::from(defaults.everyone) << 1
            | u32::from(defaults.roles) << 2
            | u32::from(defaults.show_all) << 3
            | (defaults.level.min(LEVELS.len() - 1) as u32) << 4
    });
    defaults_cell(|cell| cell.store(packed, Ordering::Relaxed));
    if defaults.is_none() {
        known_cell(|known| *known = None);
    }
}

fn defaults() -> Option<Defaults> {
    let packed = defaults_cell(|cell| cell.load(Ordering::Relaxed));
    (packed != OUT).then_some(Defaults {
        mute: packed & 1 != 0,
        everyone: packed >> 1 & 1 != 0,
        roles: packed >> 2 & 1 != 0,
        show_all: packed >> 3 & 1 != 0,
        level: (packed >> 4 & 3) as usize,
    })
}

/// What sets `defaults` on `server`: only what the plugin was asked for.
fn actions(server: &str, defaults: Defaults) -> Vec<Action> {
    let notify = |change| Action::ChangeNotifications {
        place: server.to_owned(),
        change,
    };
    let mut actions = Vec::new();
    if defaults.mute {
        actions.push(notify(NotificationChange::Mute(Muting::Always)));
    }
    if let Some(level) = LEVELS[defaults.level] {
        actions.push(notify(NotificationChange::Level(Some(level))));
    }
    if defaults.everyone {
        actions.push(notify(NotificationChange::SuppressEveryone(true)));
    }
    if defaults.roles {
        actions.push(notify(NotificationChange::SuppressRoles(true)));
    }
    if defaults.show_all {
        actions.push(Action::ShowAllChannels {
            server: server.to_owned(),
            show: true,
        });
    }
    actions
}

/// What the servers now listed need: the first list only says which
/// servers there already are, and a server that shows up after it gets the
/// defaults. Nothing while the plugin is out or no server is listed yet.
pub fn fresh(servers: &[String]) -> Vec<Action> {
    let Some(defaults) = defaults() else {
        return Vec::new();
    };
    if servers.is_empty() {
        return Vec::new();
    }
    known_cell(|known| {
        let Some(known) = known.as_mut() else {
            *known = Some(servers.iter().cloned().collect());
            return Vec::new();
        };
        let mut actions = Vec::new();
        for server in servers {
            if known.insert(server.clone()) {
                actions.extend(self::actions(server, defaults));
            }
        }
        actions
    })
}

pub struct NewGuildSettings;

impl Hooks for NewGuildSettings {
    fn id(&self) -> &'static str {
        "new-server-settings"
    }

    fn server_menu(&self, _server: &str, _app: &Application) -> Vec<(&'static str, &'static str)> {
        vec![("apply", "Apply new server settings")]
    }

    fn server_pick(&self, action: &str, server: &str, _app: &Application) -> Picked {
        let actions = match (action, defaults()) {
            ("apply", Some(defaults)) => actions(server, defaults),
            _ => Vec::new(),
        };
        Picked {
            actions,
            ..Picked::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    #[test]
    fn a_server_that_shows_up_after_the_first_list_gets_the_defaults() {
        set(Some(Defaults {
            mute: true,
            level: 1,
            everyone: true,
            roles: false,
            show_all: false,
        }));
        // The servers there already are: nothing.
        assert!(fresh(&ids(&["a", "b"])).is_empty());
        assert!(fresh(&ids(&["a", "b"])).is_empty());
        // A new one: mute, Only @mentions and no @everyone.
        let actions = fresh(&ids(&["a", "b", "c"]));
        assert_eq!(actions.len(), 3);
        assert!(actions.iter().all(|action| matches!(
            action,
            Action::ChangeNotifications { place, .. } if place == "c"
        )));
        // Only once.
        assert!(fresh(&ids(&["a", "b", "c"])).is_empty());
    }

    #[test]
    fn nothing_happens_while_the_plugin_is_out() {
        set(None);
        assert!(fresh(&ids(&["a"])).is_empty());
        assert!(fresh(&ids(&["a", "b"])).is_empty());
    }

    #[test]
    fn the_server_default_level_sets_no_level() {
        let all = Defaults {
            mute: false,
            level: 3,
            everyone: false,
            roles: false,
            show_all: true,
        };
        assert_eq!(actions("a", all).len(), 1);
        set(Some(all));
        assert_eq!(defaults(), Some(all));
    }
}
