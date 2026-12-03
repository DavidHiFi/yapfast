//! Message fetch timer: how long a Discord channel's newest messages took
//! to load once it opened, shown in its top bar, as Vencord's plugin does.
//! The clock starts when the app asks to open the channel and stops when
//! its newest page is in.

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use super::Hooks;
use crate::{
    chat::{Command, Direction, Event, History},
    network::Network,
};

/// A load still on its way, or how one went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    /// Asked for at this Unix millisecond.
    Waiting(u64),
    /// In, after this many milliseconds.
    Took(u64),
    /// It failed.
    Failed,
}

static SHOW_ALL: AtomicBool = AtomicBool::new(false);

#[cfg(not(test))]
static LOADS: Mutex<Option<HashMap<String, Load>>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static LOADS: Mutex<Option<HashMap<String, Load>>> = const { Mutex::new(None) };
}

fn loads<T>(with: impl FnOnce(&mut HashMap<String, Load>) -> T) -> T {
    let run = |cell: &Mutex<Option<HashMap<String, Load>>>| {
        let mut held = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(held.get_or_insert_with(HashMap::new))
    };
    #[cfg(not(test))]
    return run(&LOADS);
    #[cfg(test)]
    return LOADS.with(run);
}

/// Sets whether a load shows however quick it was; otherwise one under a
/// tenth of a second shows nothing.
pub fn set(show_all: bool) {
    SHOW_ALL.store(show_all, Ordering::Relaxed);
}

/// The app asked to open `room` at `at_ms`.
pub fn opened(room: &str, at_ms: u64) {
    if Network::of(room) == Network::Discord {
        loads(|loads| loads.insert(room.to_owned(), Load::Waiting(at_ms)));
    }
}

/// `room`'s newest page came in at `at_ms`, or failed.
pub fn loaded(room: &str, at_ms: u64, ok: bool) {
    loads(|loads| {
        if let Some(load) = loads.get_mut(room)
            && let Load::Waiting(asked) = *load
        {
            *load = if ok {
                Load::Took(at_ms.saturating_sub(asked))
            } else {
                Load::Failed
            };
        }
    });
}

/// What `room`'s top bar says, such as "Loaded in 312 ms"; nothing while
/// it loads or when it never did here.
pub fn shown(room: &str) -> Option<String> {
    match loads(|loads| loads.get(room).copied())? {
        Load::Waiting(_) => None,
        Load::Failed => Some("Didn't load".into()),
        Load::Took(ms) if ms < 100 && !SHOW_ALL.load(Ordering::Relaxed) => None,
        Load::Took(ms) if ms < 1000 => Some(format!("Loaded in {ms} ms")),
        Load::Took(ms) => Some(format!("Loaded in {:.1} s", ms as f64 / 1000.0)),
    }
}

/// Times each Discord channel's newest page.
pub struct MessageFetchTimer;

impl Hooks for MessageFetchTimer {
    fn id(&self) -> &'static str {
        "message-fetch-timer"
    }

    fn command(&self, command: &Command) -> bool {
        if let Command::Open(room) = command {
            opened(room, crate::clock::now_ms());
        }
        true
    }

    fn event(&self, event: &Event) -> bool {
        if let Event::HistoryLoaded {
            room,
            direction: Direction::Latest,
            history,
        } = event
        {
            loaded(room, crate::clock::now_ms(), *history != History::Failed);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: &str = "discord:1";

    #[test]
    fn a_channel_says_how_long_its_messages_took() {
        set(false);
        opened(ROOM, 1_000);
        assert_eq!(shown(ROOM), None, "nothing while it loads");
        loaded(ROOM, 1_312, true);
        assert_eq!(shown(ROOM).as_deref(), Some("Loaded in 312 ms"));
        // A later page leaves the first one's time.
        loaded(ROOM, 9_000, true);
        assert_eq!(shown(ROOM).as_deref(), Some("Loaded in 312 ms"));

        opened(ROOM, 2_000);
        loaded(ROOM, 4_500, true);
        assert_eq!(shown(ROOM).as_deref(), Some("Loaded in 2.5 s"));

        opened(ROOM, 5_000);
        loaded(ROOM, 5_040, true);
        assert_eq!(shown(ROOM), None, "a quick one shows nothing");
        set(true);
        assert_eq!(shown(ROOM).as_deref(), Some("Loaded in 40 ms"));
        set(false);

        opened(ROOM, 6_000);
        loaded(ROOM, 6_500, false);
        assert_eq!(shown(ROOM).as_deref(), Some("Didn't load"));

        opened("matrix-room", 1);
        loaded("matrix-room", 500, true);
        assert_eq!(shown("matrix-room"), None, "only Discord channels");
    }

    #[test]
    fn the_hooks_start_and_stop_the_clock() {
        let room = "discord:2";
        assert!(MessageFetchTimer.command(&Command::Open(room.into())));
        assert!(matches!(
            loads(|loads| loads.get(room).copied()),
            Some(Load::Waiting(_))
        ));
        assert!(MessageFetchTimer.event(&Event::HistoryLoaded {
            room: room.into(),
            direction: Direction::Kept,
            history: History::Loaded {
                start: false,
                present: true
            },
        }));
        assert!(matches!(
            loads(|loads| loads.get(room).copied()),
            Some(Load::Waiting(_))
        ));
        MessageFetchTimer.event(&Event::HistoryLoaded {
            room: room.into(),
            direction: Direction::Latest,
            history: History::Loaded {
                start: false,
                present: true,
            },
        });
        assert!(matches!(
            loads(|loads| loads.get(room).copied()),
            Some(Load::Took(_))
        ));
    }
}
