//! HaloCord's Auto camera off, from the web plugin: when the server's owner,
//! an admin or a moderator joins the voice channel this account is filming
//! in, the camera goes off. The window watches the call and turns the camera
//! off; this keeps who was already there and tells it with a notice.

use std::{
    collections::HashSet,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use super::{
    Hooks,
    staff::{Rank, rank},
};
use crate::{
    application::{Application, Effect},
    chat::Alert,
    voice::CameraPhase,
};

static NOTIFY: AtomicBool = AtomicBool::new(true);
/// The notice waiting for the next turn of the app: (room, who).
static TOLD: Mutex<Option<(String, String)>> = Mutex::new(None);

/// Whether turning the camera off is told with a notice.
pub fn set_notify(notify: bool) {
    NOTIFY.store(notify, Ordering::Relaxed);
}

/// Which ranks turn the camera off, and whom never to count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub owners: bool,
    pub admins: bool,
    pub mods: bool,
    /// Discord user ids, from the plugin's comma-separated list.
    pub ignore: Vec<String>,
}

impl Rules {
    fn counts(&self, rank: Rank) -> bool {
        match rank {
            Rank::Owner => self.owners,
            Rank::Admin => self.admins,
            Rank::Mod => self.mods,
        }
    }
}

/// Reads the plugin's list of ids to leave alone: ids split by commas,
/// spaces or new lines.
pub fn ignore_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

/// Who was in this account's call when last looked at.
#[derive(Debug, Default)]
pub struct Watch {
    room: Option<String>,
    known: HashSet<String>,
}

impl Watch {
    /// Looks at the call: the name of a newcomer whose rank `standing` says
    /// counts under `rules`, while the camera is on. Everyone there when
    /// the call or this look began is already known, and so is this account.
    pub fn look(
        &mut self,
        app: &Application,
        rules: &Rules,
        standing: impl Fn(&str, &str) -> Option<(bool, u64)>,
    ) -> Option<String> {
        let voice = &app.state.voice;
        let Some(room) = voice.room.as_deref() else {
            *self = Watch::default();
            return None;
        };
        let listed = app.state.rooms.iter().find(|listed| listed.id == room);
        let people = listed
            .map(|listed| listed.people.as_slice())
            .unwrap_or_default();
        let ids: HashSet<String> = people.iter().map(|person| person.id.clone()).collect();
        let fresh = self.room.as_deref() != Some(room);
        let known = std::mem::replace(&mut self.known, ids);
        self.room = Some(room.to_owned());
        if fresh || voice.camera_phase == CameraPhase::Off || listed.is_some_and(|room| room.direct)
        {
            return None;
        }
        let me = voice
            .participants
            .iter()
            .find(|person| person.local)
            .map(|person| person.person.as_str());
        people
            .iter()
            .filter(|person| !known.contains(&person.id))
            .filter(|person| Some(person.id.as_str()) != me && !rules.ignore.contains(&person.id))
            .find(|person| {
                standing(room, &person.id)
                    .and_then(|(owner, permissions)| rank(owner, permissions))
                    .is_some_and(|rank| rules.counts(rank))
            })
            .map(|person| person.name.clone())
    }
}

/// Keeps the notice for the camera going off because `who` joined `room`.
pub fn tell(room: String, who: String) {
    if NOTIFY.load(Ordering::Relaxed) {
        *TOLD.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((room, who));
    }
}

pub struct AutoCamOff;

impl Hooks for AutoCamOff {
    fn id(&self) -> &'static str {
        "auto-cam-off"
    }

    fn after(&self, _app: &Application, effects: &mut Vec<Effect>) {
        let told = TOLD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some((room, who)) = told {
            effects.push(Effect::Notify(Alert {
                room,
                title: "Auto camera off".into(),
                body: format!("Turned your camera off: {who} joined the call."),
                picture: None,
                call: false,
                mention: false,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ignore_list_takes_ids_however_they_are_split() {
        assert_eq!(
            ignore_list("123, 456\n789,,abc 1x"),
            ["123", "456", "789"].map(String::from)
        );
        assert!(ignore_list("").is_empty());
    }

    #[test]
    fn each_rank_counts_only_when_asked() {
        let rules = Rules {
            owners: true,
            admins: false,
            mods: true,
            ignore: Vec::new(),
        };
        assert!(rules.counts(Rank::Owner));
        assert!(!rules.counts(Rank::Admin));
        assert!(rules.counts(Rank::Mod));
    }
}
