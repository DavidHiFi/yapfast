//! Toast notifications: picks which messages may notify. Direct messages
//! and server messages each have a switch, and a list of people never
//! notifies. Yapfast's own notifications are the OS's, so where they show,
//! for how long and how see-through is the system's to say.

use std::sync::{Mutex, MutexGuard};

use super::Hooks;

/// What the plugin's page says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub on: bool,
    /// Direct messages and group chats notify.
    pub direct: bool,
    /// Messages in servers notify.
    pub servers: bool,
    /// Discord ids of people who never notify.
    pub ignore_people: Vec<String>,
}

impl Settings {
    /// Nothing filtered: what the core does before the page tells it.
    pub const OFF: Self = Self {
        on: false,
        direct: true,
        servers: true,
        ignore_people: Vec::new(),
    };

    /// Ids from a list separated by commas, spaces or lines.
    pub fn ids(list: &str) -> Vec<String> {
        list.split([',', ' ', '\n', '\r'])
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect()
    }

    /// A message from `author`, in a server or, with none, a direct message,
    /// may notify.
    pub fn allows(&self, server: bool, author: &str) -> bool {
        if !self.on {
            return true;
        }
        (if server { self.servers } else { self.direct })
            && !self.ignore_people.iter().any(|id| id == author)
    }
}

#[cfg(not(test))]
static KEPT: Mutex<Settings> = Mutex::new(Settings::OFF);

#[cfg(test)]
thread_local! {
    // Each test its own.
    static KEPT: Mutex<Settings> = const { Mutex::new(Settings::OFF) };
}

fn lock<T>(then: impl FnOnce(&mut MutexGuard<'_, Settings>) -> T) -> T {
    #[cfg(not(test))]
    return then(&mut KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
    #[cfg(test)]
    KEPT.with(|kept| then(&mut kept.lock().unwrap_or_else(|poisoned| poisoned.into_inner())))
}

/// Takes the page's settings.
pub fn set(settings: Settings) {
    lock(|kept| **kept = settings);
}

/// The plugin's hook: a notification it doesn't allow never reaches the app.
pub struct ToastNotifications;

impl Hooks for ToastNotifications {
    fn id(&self) -> &'static str {
        "toast-notifications"
    }

    #[cfg(feature = "discord")]
    fn live(&self, live: &yapfast_discord::service::Live) -> bool {
        use yapfast_discord::service::Live;
        match live {
            Live::Notify { guild, message } => {
                lock(|kept| kept.allows(guild.is_some(), &message.author_id))
            }
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mine() -> Settings {
        Settings {
            on: true,
            direct: false,
            servers: true,
            ignore_people: Settings::ids("7, 8\n9"),
        }
    }

    #[test]
    fn the_page_picks_which_messages_notify() {
        assert!(Settings::OFF.allows(false, "1"), "off lets everything by");
        let settings = mine();
        assert!(!settings.allows(false, "1"), "direct messages are off");
        assert!(settings.allows(true, "1"), "a server's message");
        assert!(!settings.allows(true, "8"), "an ignored person");
        assert_eq!(settings.ignore_people, ["7", "8", "9"]);
    }

    #[cfg(feature = "discord")]
    #[test]
    fn the_hook_drops_the_notifications_the_page_refuses() {
        use yapfast_discord::{message::Message, service::Live};
        let notify = |guild: Option<&str>, author: &str| Live::Notify {
            guild: guild.map(str::to_owned),
            message: Message {
                author_id: author.into(),
                ..Message::default()
            },
        };
        let hook = ToastNotifications;
        set(mine());
        assert!(!hook.live(&notify(None, "1")), "a direct message");
        assert!(hook.live(&notify(Some("5"), "1")), "in a server");
        assert!(!hook.live(&notify(Some("5"), "7")), "an ignored person");
        assert!(hook.live(&Live::Names), "other events pass");
        set(Settings::OFF);
        assert!(hook.live(&notify(None, "1")), "off again");
    }
}
