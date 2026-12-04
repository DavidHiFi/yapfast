//! HaloCord's Voice messages: records the microphone into an Ogg Opus file
//! Discord takes as a voice message. [`Recorder::start`] opens the default
//! microphone on a thread of its own; [`Recorder::finish`] stops it and gives
//! the file, its length and its waveform. `docs/halocord.md` lists the hooks.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use yapfast_discord::{
    halocord::ogg_opus::{FRAME, ogg_opus, waveform},
    opus::{Application, Encoder},
};

use crate::audio_io::Input;

/// The longest a voice message is: Discord takes up to this much.
pub const LONGEST: Duration = Duration::from_secs(5 * 60);
/// The file's name, as Discord's own apps name a voice message.
pub const FILE_NAME: &str = "voice-message.ogg";
/// Opus's bit rate for speech.
const BITRATE: i32 = 32_000;
/// The samples of one packet: 20 ms at 48 kHz.
const SAMPLES: usize = FRAME as usize;

/// A finished recording.
#[derive(Clone, Debug, PartialEq)]
pub struct Recorded {
    pub path: PathBuf,
    pub seconds: f32,
    /// Discord's waveform of it: base64 of up to 256 bytes.
    pub waveform: String,
}

/// A recording in progress.
pub struct Recorder {
    stop: Arc<AtomicBool>,
    /// Packets made so far, so the window can show how long it's been.
    frames: Arc<AtomicU32>,
    worker: JoinHandle<Result<Recorded, String>>,
}

/// A folder of its own under the system's temporary one, for this recording;
/// folders more than a day old are cleared out.
fn folder() -> Result<PathBuf, String> {
    let base = std::env::temp_dir().join("yapfast-voice");
    if let Ok(entries) = std::fs::read_dir(&base) {
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age > Duration::from_secs(24 * 3600));
            if old {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let folder = base.join(stamp.to_string());
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("Couldn't make room for the recording: {error}."))?;
    Ok(folder)
}

/// The loudness of one frame, 0 to 1.
fn level(frame: &[f32]) -> f32 {
    let peak = frame
        .iter()
        .fold(0.0f32, |most, sample| most.max(sample.abs()));
    peak.clamp(0.0, 1.0).sqrt()
}

/// Records until `stop` is set or `longest` is reached, then writes the file.
fn record(stop: &AtomicBool, frames: &AtomicU32, longest: Duration) -> Result<Recorded, String> {
    let mut input = Input::<f32>::open(
        None,
        "Yapfast voice message",
        48_000,
        1,
        Duration::from_millis(20),
    )
    .map_err(|error| format!("Couldn't open the microphone: {error}."))?;
    let mut encoder = Encoder::new(1, Application::Voice, BITRATE)
        .map_err(|error| format!("Couldn't start recording: {error}."))?;
    let most = (longest.as_millis() / 20) as usize;
    let mut packets: Vec<Vec<u8>> = Vec::new();
    let mut levels: Vec<f32> = Vec::new();
    let mut pcm = [0.0f32; SAMPLES];
    let mut out = [0u8; 1500];
    while !stop.load(Ordering::Relaxed) && packets.len() < most {
        input
            .read(&mut pcm)
            .map_err(|error| format!("The microphone stopped: {error}."))?;
        let length = encoder
            .encode_float(&pcm, &mut out)
            .map_err(|error| format!("Couldn't record: {error}."))?;
        packets.push(out[..length].to_vec());
        levels.push(level(&pcm));
        frames.store(packets.len() as u32, Ordering::Relaxed);
    }
    if packets.len() < 5 {
        return Err("That was too short. Hold on a bit longer.".to_owned());
    }
    let serial = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |since| since.subsec_nanos());
    let path = folder()?.join(FILE_NAME);
    std::fs::write(&path, ogg_opus(&packets, serial))
        .map_err(|error| format!("Couldn't save the recording: {error}."))?;
    Ok(Recorded {
        path,
        seconds: packets.len() as f32 * 0.02,
        waveform: waveform(&levels),
    })
}

impl Recorder {
    /// Starts recording with the default microphone, up to [`LONGEST`].
    pub fn start() -> Self {
        Self::start_for(LONGEST)
    }

    fn start_for(longest: Duration) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let frames = Arc::new(AtomicU32::new(0));
        let worker = {
            let (stop, frames) = (stop.clone(), frames.clone());
            std::thread::spawn(move || record(&stop, &frames, longest))
        };
        Self {
            stop,
            frames,
            worker,
        }
    }

    /// How long it's been recording.
    pub fn elapsed(&self) -> Duration {
        Duration::from_millis(u64::from(self.frames.load(Ordering::Relaxed)) * 20)
    }

    /// Whether it ended on its own: the longest length, or a microphone that
    /// stopped. [`Self::finish`] then gives the file or why not.
    pub fn ended(&self) -> bool {
        self.worker.is_finished()
    }

    /// Stops, and gives the recording, or why it isn't one.
    pub fn finish(self) -> Result<Recorded, String> {
        self.stop.store(true, Ordering::Relaxed);
        self.worker
            .join()
            .unwrap_or_else(|_| Err("The recording broke off.".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halocord_voice_recording_makes_an_ogg_opus_file_of_what_it_heard() {
        crate::audio_io::silence_audio();
        let recorder = Recorder::start_for(Duration::from_millis(400));
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !recorder.ended() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(recorder.ended(), "it stops itself at the longest length");
        let recorded = recorder.finish().unwrap();
        let file = std::fs::read(&recorded.path).unwrap();
        assert!(file.starts_with(b"OggS"));
        assert!(file.windows(8).any(|bytes| bytes == b"OpusHead"));
        assert!(
            (0.35..=0.45).contains(&recorded.seconds),
            "{} seconds",
            recorded.seconds
        );
        assert_eq!(
            recorded.path.file_name().and_then(|name| name.to_str()),
            Some(FILE_NAME)
        );
        let _ = std::fs::remove_dir_all(recorded.path.parent().unwrap());
    }

    #[test]
    fn halocord_voice_recording_too_short_is_refused_and_stopped_early() {
        crate::audio_io::silence_audio();
        let recorder = Recorder::start_for(Duration::from_secs(30));
        let started = std::time::Instant::now();
        std::thread::sleep(Duration::from_millis(30));
        let result = recorder.finish();
        assert!(started.elapsed() < Duration::from_secs(2), "stop is quick");
        assert!(result.is_err(), "a moment of sound isn't a message");
    }
}
