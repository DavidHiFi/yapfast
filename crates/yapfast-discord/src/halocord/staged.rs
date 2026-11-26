//! How files about to go in a message are to be sent: as a Discord clip, or
//! as a voice message with its length and waveform. HaloCord's Clip upload and
//! Voice messages register the file's name here when they stage it; the
//! sender reads it back ([`kind_of`]) when it builds the upload request and
//! the message.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
};

/// What a staged file is sent as.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A video Discord shows as a clip.
    Clip,
    /// A voice message: its length in seconds and its waveform, as Discord
    /// asks for it (base64 of up to 256 bytes of 0 to 255).
    Voice { seconds: f32, waveform: String },
}

/// The message flag of a voice message.
pub const VOICE_MESSAGE: u64 = 1 << 13;

static KINDS: LazyLock<Mutex<HashMap<String, Kind>>> = LazyLock::new(Mutex::default);

fn kinds() -> std::sync::MutexGuard<'static, HashMap<String, Kind>> {
    KINDS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Sends the file called `filename` as `kind`, until it's sent.
pub fn mark(filename: &str, kind: Kind) {
    kinds().insert(filename.to_owned(), kind);
}

/// How the file called `filename` goes, if it's marked.
pub fn kind_of(filename: &str) -> Option<Kind> {
    kinds().get(filename).cloned()
}

/// Forgets the files called `filenames`: they're sent, or won't be.
pub fn forget(filenames: &[&str]) {
    let mut kinds = kinds();
    for name in filenames {
        kinds.remove(*name);
    }
}

/// Whether any of `filenames` is a voice message.
pub fn any_voice<'a>(filenames: impl IntoIterator<Item = &'a str>) -> bool {
    filenames
        .into_iter()
        .any(|name| matches!(kind_of(name), Some(Kind::Voice { .. })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halocord_staged_files_are_sent_as_what_they_were_marked() {
        mark("clip-test.mp4", Kind::Clip);
        mark(
            "voice-test.ogg",
            Kind::Voice {
                seconds: 2.5,
                waveform: "AAEC".into(),
            },
        );
        assert_eq!(kind_of("clip-test.mp4"), Some(Kind::Clip));
        assert!(any_voice(["a.png", "voice-test.ogg"]));
        assert!(!any_voice(["clip-test.mp4"]));
        forget(&["clip-test.mp4", "voice-test.ogg"]);
        assert_eq!(kind_of("clip-test.mp4"), None);
    }
}
