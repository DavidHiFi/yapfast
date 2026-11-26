//! HaloCord's Better audio player: a message whose first file is a sound
//! (an mp3, a flac, an m4a) gets the voice message player in place of a file
//! card, with its waveform and its play, move and speed controls. Discord
//! describes only voice messages' length and loudness, so a plain sound
//! shows a flat waveform, and its length where Discord gave one.
//! `docs/halocord.md` lists the hook.

use serde_json::Value;

use crate::message::VoiceMessage;

/// How high each bar of a waveform Discord didn't describe stands, out of 255.
const FLAT: u8 = 90;
/// How many bars it has: the player draws 32 and takes each one's loudest.
const BARS: usize = 32;

#[cfg(not(test))]
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Better audio player: switches it on or off.
pub fn set_audio_player(on: bool) {
    #[cfg(not(test))]
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    ON.with(|cell| cell.set(on));
}

/// Better audio player: whether it's on.
pub fn audio_player() -> bool {
    #[cfg(not(test))]
    return ON.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    ON.with(std::cell::Cell::get)
}

/// The recording of a message that isn't a voice message but starts with a
/// sound, while Better audio player is on.
pub(crate) fn of(message: &Value) -> Option<VoiceMessage> {
    if !audio_player() {
        return None;
    }
    let sound = &message["attachments"][0];
    let kind = sound["content_type"].as_str()?;
    if !kind.starts_with("audio/") {
        return None;
    }
    let seconds = sound["duration_secs"].as_f64().unwrap_or_default();
    Some(VoiceMessage {
        duration_ms: (seconds.max(0.0) * 1000.0).round() as u64,
        waveform: vec![FLAT; BARS].into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(kind: &str) -> Value {
        json!({"flags": 0, "attachments": [
            {"filename": "song", "content_type": kind, "duration_secs": 12.5},
        ]})
    }

    #[test]
    fn a_sound_gets_the_voice_player_only_while_it_is_on() {
        assert_eq!(of(&message("audio/mpeg")), None, "off");
        set_audio_player(true);
        let voice = of(&message("audio/mpeg")).expect("a sound");
        assert_eq!(voice.duration_ms, 12_500);
        assert_eq!(voice.waveform.len(), BARS);
        assert_eq!(of(&message("video/mp4")), None, "a video is not a sound");
        assert_eq!(of(&json!({"flags": 0, "attachments": []})), None);
        set_audio_player(false);
        assert_eq!(of(&message("audio/flac")), None);
    }
}
