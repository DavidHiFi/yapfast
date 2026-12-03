//! HaloCalls' Rejoin after restart: the call this account is in is kept in
//! `halocord-last-call.json` in Yapfast's data folder, and a start that finds
//! one that wasn't left goes back in, under the plugin's rules (how long to
//! wait, how old the call may be, only DMs, not a call nobody else is in).
//!
//! [`Memory`] holds the decisions and the file; the window's hook feeds it
//! the call it sees and acts on its verdict.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file in the data folder.
pub const FILE: &str = "halocord-last-call.json";
/// How often a call is seen again while it goes on, in seconds, so its age
/// counts from when it was last seen and not when it began.
pub const BEAT_SECS: u64 = 10;
/// How long a start waits for the room to be listed before giving up, on top
/// of the delay, in seconds.
pub const LISTED_SECS: u64 = 10;

/// The call last seen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    /// The room's id, such as `discord:@me:123`.
    pub room: String,
    /// When it was last seen, in Unix seconds.
    pub at: u64,
    /// Not left since: false once the call ended on purpose.
    pub in_call: bool,
}

/// What the plugin's settings say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// Seconds to wait after the start before going back in.
    pub delay: u64,
    /// The oldest a call may be, in seconds, and still be rejoined.
    pub timeout: u64,
    pub dms_only: bool,
    /// Skip a DM call nobody else is in.
    pub skip_empty_dms: bool,
    /// Skip a server voice channel nobody else is in.
    pub skip_empty_servers: bool,
}

/// The saved room as the client lists it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed {
    /// A DM or group DM call.
    pub direct: bool,
    /// The people in it other than this account.
    pub others: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not yet: the delay hasn't passed or the room isn't listed.
    Wait,
    /// The call is let go, for good.
    Drop,
    /// Go back in.
    Join,
}

/// What is remembered, and whether a rejoin is still to be decided.
#[derive(Debug, Default)]
pub struct Memory {
    path: Option<PathBuf>,
    saved: Option<Saved>,
    /// This run has seen a call of its own going on.
    active: bool,
    /// The saved call was joined or let go: nothing more to decide.
    resolved: bool,
    /// When the first verdict was asked for.
    started: Option<u64>,
}

impl Memory {
    /// Reads what the data folder keeps.
    pub fn open(root: &Path) -> Self {
        let path = root.join(FILE);
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self {
            path: Some(path),
            saved,
            ..Self::default()
        }
    }

    /// The call as it was last kept.
    pub fn saved(&self) -> Option<&Saved> {
        self.saved.as_ref()
    }

    /// Whether a call from before is still to be rejoined or let go.
    pub fn waiting(&self) -> bool {
        !self.resolved && !self.active && self.saved.as_ref().is_some_and(|saved| saved.in_call)
    }

    /// Takes in the voice room this account is in now, or none. Keeps it
    /// when it changes and every [`BEAT_SECS`] while it goes on; one this run
    /// left is marked left. A start that is in no call yet leaves what the
    /// last run kept alone.
    pub fn note(&mut self, room: Option<&str>, now: u64) {
        match room {
            Some(room) => {
                self.active = true;
                self.resolved = true;
                let fresh = self.saved.as_ref().is_some_and(|saved| {
                    saved.room == room && saved.in_call && now.saturating_sub(saved.at) < BEAT_SECS
                });
                if !fresh {
                    self.keep(Saved {
                        room: room.to_owned(),
                        at: now,
                        in_call: true,
                    });
                }
            }
            None if self.active => {
                self.active = false;
                self.leave();
            }
            None => {}
        }
    }

    /// What to do about the call the last run left going, while
    /// [`Memory::waiting`]. `room` is that call's room as the client lists
    /// it, none while the rooms haven't loaded.
    pub fn verdict(&mut self, now: u64, rules: Rules, room: Option<Listed>) -> Verdict {
        if !self.waiting() {
            return Verdict::Drop;
        }
        let started = *self.started.get_or_insert(now);
        let since = now.saturating_sub(started);
        if since < rules.delay {
            return Verdict::Wait;
        }
        let saved_at = self.saved.as_ref().map_or(0, |saved| saved.at);
        if now.saturating_sub(saved_at) > rules.timeout {
            return self.let_go();
        }
        let Some(room) = room else {
            return if since < rules.delay + LISTED_SECS {
                Verdict::Wait
            } else {
                self.let_go()
            };
        };
        let empty = room.others == 0;
        let skip = if room.direct {
            rules.skip_empty_dms
        } else {
            rules.skip_empty_servers
        };
        if (rules.dms_only && !room.direct) || (skip && empty) {
            return self.let_go();
        }
        self.resolved = true;
        Verdict::Join
    }

    fn let_go(&mut self) -> Verdict {
        self.resolved = true;
        self.leave();
        Verdict::Drop
    }

    fn leave(&mut self) {
        if let Some(saved) = self.saved.clone().filter(|saved| saved.in_call) {
            self.keep(Saved {
                in_call: false,
                ..saved
            });
        }
    }

    fn keep(&mut self, saved: Saved) {
        if let Some(path) = &self.path {
            match serde_json::to_vec_pretty(&saved) {
                Ok(bytes) => {
                    if let Err(error) = std::fs::write(path, bytes) {
                        tracing::warn!(%error, "could not keep the last call");
                    }
                }
                Err(error) => tracing::warn!(%error, "could not write the last call"),
            }
        }
        self.saved = Some(saved);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: Rules = Rules {
        delay: 2,
        timeout: 30,
        dms_only: false,
        skip_empty_dms: true,
        skip_empty_servers: true,
    };
    const ROOM: Listed = Listed {
        direct: false,
        others: 2,
    };

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("yapfast-last-call-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a temporary folder");
        folder
    }

    /// A call going on is kept across a restart; the next start waits out
    /// the delay, then goes back in to a room that is listed and not empty,
    /// and lets go of one that is too old, empty, or not a DM when only DMs
    /// are asked for. A call left on purpose is not rejoined.
    #[test]
    fn a_call_not_left_is_rejoined_under_the_rules() {
        let root = folder("rules");
        let mut before = Memory::open(&root);
        assert!(!before.waiting(), "nothing kept yet");
        before.note(Some("discord:1:2"), 1_000);
        // Seen again inside the beat: not written again, so its age holds.
        before.note(Some("discord:1:2"), 1_005);
        assert_eq!(before.saved().map(|saved| saved.at), Some(1_000));
        before.note(Some("discord:1:2"), 1_011);
        assert_eq!(before.saved().map(|saved| saved.at), Some(1_011));

        // The restart.
        let mut after = Memory::open(&root);
        assert!(after.waiting());
        assert_eq!(
            after.verdict(1_015, RULES, Some(ROOM)),
            Verdict::Wait,
            "delay"
        );
        assert_eq!(
            after.verdict(1_016, RULES, None),
            Verdict::Wait,
            "not listed yet"
        );
        assert_eq!(after.verdict(1_017, RULES, Some(ROOM)), Verdict::Join);
        assert!(!after.waiting(), "decided");

        let again = |rules: Rules, room: Option<Listed>, later: u64| {
            let mut memory = Memory::open(&root);
            memory.note(None, later);
            memory.verdict(later, rules, room)
        };
        // Too old: the delay passes first, so ask twice.
        let mut old = Memory::open(&root);
        assert_eq!(old.verdict(2_000, RULES, Some(ROOM)), Verdict::Wait);
        assert_eq!(old.verdict(2_003, RULES, Some(ROOM)), Verdict::Drop);
        assert!(!Memory::open(&root).waiting(), "let go for good");

        // Fresh again, for the skips.
        let mut keeper = Memory::open(&root);
        keeper.note(Some("discord:1:2"), 3_000);
        let mut empty = Memory::open(&root);
        let none = Listed {
            direct: false,
            others: 0,
        };
        assert_eq!(empty.verdict(3_000, RULES, Some(none)), Verdict::Wait);
        assert_eq!(
            empty.verdict(3_002, RULES, Some(none)),
            Verdict::Drop,
            "empty"
        );

        let mut keeper = Memory::open(&root);
        keeper.note(Some("discord:1:2"), 4_000);
        let only_dms = Rules {
            dms_only: true,
            ..RULES
        };
        let mut server = Memory::open(&root);
        assert_eq!(server.verdict(4_000, only_dms, Some(ROOM)), Verdict::Wait);
        assert_eq!(
            server.verdict(4_002, only_dms, Some(ROOM)),
            Verdict::Drop,
            "dms only"
        );

        // Left on purpose: marked, so the next start has nothing to join.
        let mut keeper = Memory::open(&root);
        keeper.note(Some("discord:1:2"), 5_000);
        keeper.note(None, 5_001);
        assert!(!Memory::open(&root).waiting());
        assert_eq!(again(RULES, Some(ROOM), 5_100), Verdict::Drop);
        let _ = std::fs::remove_dir_all(&root);
    }
}
