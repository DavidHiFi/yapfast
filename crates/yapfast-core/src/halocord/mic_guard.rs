//! HaloCord's Mic spam guard, as it was in the web client's MicSpamGuard:
//! someone whose voice stays extremely loud is muted for you until they have
//! been quieter for a while, and then brought back in 1.5 seconds. With
//! Balance volumes on, each person's volume also moves towards one level, so
//! a loud friend and a quiet one sound alike. Everything here works on the
//! call's own 20 ms frames, as they are mixed: see `Hearing::tick`.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

/// One mixed frame of the call, in milliseconds.
const FRAME_MS: u32 = 20;
/// Loudness is shown from this level (0%) up to full scale (100%), in dBFS.
const LEVEL_FLOOR_DB: f32 = -45.0;
/// Below this, in dBFS, a voice isn't speaking and moves nothing.
const GATE_DB: f32 = -48.0;
/// Without speech for this long, balancing lets go.
const SPEECH_HOLD_MS: u32 = 1500;
/// The old guard looked every 100 ms: a "sample" is this many frames.
const FRAMES_PER_SAMPLE: u32 = 5;
/// How long the volume takes to come back after a hold.
const RECOVER_MS: u32 = 1500;
/// Balancing turns a loud voice down by this much for each dB too loud.
const RATIO: f32 = 2.0;
/// The most a balanced voice plays at, as Discord's slider ends.
const CEILING: f32 = 2.0;

/// What the plugin was set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Mute sustained extreme loudness.
    pub hold: bool,
    /// The level, in percent, at or above which loudness is extreme: 90 up.
    pub threshold: u32,
    /// 1 to 10: higher reacts after fewer loud samples.
    pub sensitivity: u32,
    /// Seconds without loudness before the volume comes back; 0 keeps the
    /// mute until the call ends.
    pub unmute_secs: u32,
    /// Balance volumes.
    pub balance: bool,
    /// The level, in percent, balanced voices go towards.
    pub target: u32,
    /// The most a voice is turned down, in dB.
    pub down_db: u32,
    /// The most a quiet voice is lifted, in dB.
    pub up_db: u32,
    /// How slowly volume moves, in milliseconds.
    pub smoothing_ms: u32,
}

impl Settings {
    /// The old plugin's own settings.
    pub const STOCK: Self = Self {
        hold: true,
        threshold: 98,
        sensitivity: 5,
        unmute_secs: 10,
        balance: false,
        target: 65,
        down_db: 12,
        up_db: 6,
        smoothing_ms: 250,
    };
}

static ON: AtomicBool = AtomicBool::new(false);
static HOLD: AtomicBool = AtomicBool::new(true);
static BALANCE: AtomicBool = AtomicBool::new(false);
static THRESHOLD: AtomicU32 = AtomicU32::new(98);
static SENSITIVITY: AtomicU32 = AtomicU32::new(5);
static UNMUTE: AtomicU32 = AtomicU32::new(10);
static TARGET: AtomicU32 = AtomicU32::new(65);
static DOWN: AtomicU32 = AtomicU32::new(12);
static UP: AtomicU32 = AtomicU32::new(6);
static SMOOTHING: AtomicU32 = AtomicU32::new(250);

static GUARD: LazyLock<Mutex<Guard>> = LazyLock::new(Mutex::default);

/// Turns the guard on with `settings`, or off for `None`. Off, the call's
/// volumes are untouched and what was learned is forgotten.
pub fn set(settings: Option<Settings>) {
    let Some(s) = settings else {
        ON.store(false, Ordering::Relaxed);
        reset();
        return;
    };
    HOLD.store(s.hold, Ordering::Relaxed);
    BALANCE.store(s.balance, Ordering::Relaxed);
    THRESHOLD.store(s.threshold.clamp(90, 100), Ordering::Relaxed);
    SENSITIVITY.store(s.sensitivity.clamp(1, 10), Ordering::Relaxed);
    UNMUTE.store(s.unmute_secs, Ordering::Relaxed);
    TARGET.store(s.target.clamp(0, 100), Ordering::Relaxed);
    DOWN.store(s.down_db, Ordering::Relaxed);
    UP.store(s.up_db, Ordering::Relaxed);
    SMOOTHING.store(s.smoothing_ms.max(1), Ordering::Relaxed);
    ON.store(true, Ordering::Relaxed);
}

/// Whether the guard is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What the guard is set to now.
pub fn settings() -> Settings {
    Settings {
        hold: HOLD.load(Ordering::Relaxed),
        threshold: THRESHOLD.load(Ordering::Relaxed),
        sensitivity: SENSITIVITY.load(Ordering::Relaxed),
        unmute_secs: UNMUTE.load(Ordering::Relaxed),
        balance: BALANCE.load(Ordering::Relaxed),
        target: TARGET.load(Ordering::Relaxed),
        down_db: DOWN.load(Ordering::Relaxed),
        up_db: UP.load(Ordering::Relaxed),
        smoothing_ms: SMOOTHING.load(Ordering::Relaxed),
    }
}

/// Something the guard did, for a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happened {
    /// Held silent for extreme loudness.
    Held(u64),
    /// Their volume came back by itself.
    Released(u64),
}

/// Forgets everyone: a new call starts clean.
pub fn reset() {
    let mut guard = GUARD.lock().unwrap();
    guard.people.clear();
    guard.happened.clear();
}

/// The people never held or balanced: friends, while Ignore friends is on.
/// Anyone held among them is let go at once.
pub fn spare(people: impl IntoIterator<Item = u64>) {
    let mut guard = GUARD.lock().unwrap();
    guard.spared = people.into_iter().collect();
    let Guard { people, spared, .. } = &mut *guard;
    people.retain(|user, _| !spared.contains(user));
}

/// What the guard did since the last call, oldest first.
pub fn take_happened() -> Vec<Happened> {
    std::mem::take(&mut GUARD.lock().unwrap().happened)
}

/// Looks at everyone's 20 ms of the call and works out how much each is
/// turned down or up on top of their own volume. `volume` is that volume.
/// A person missing from `voices` counts as silent. Does nothing while off.
pub fn tick(voices: &[(u64, &[i16])], volume: impl Fn(u64) -> f32) {
    if !on() {
        return;
    }
    let settings = settings();
    let mut guard = GUARD.lock().unwrap();
    let Guard {
        people,
        spared,
        happened,
    } = &mut *guard;
    let mut step = |user: u64, person: &mut Person, db: f32, base: f32| {
        let was = person.hold.is_some();
        person.step(db, base, &settings);
        match (was, person.hold.is_some()) {
            (false, true) => happened.push(Happened::Held(user)),
            (true, false) => happened.push(Happened::Released(user)),
            _ => {}
        }
    };
    for (user, samples) in voices {
        if spared.contains(user) {
            continue;
        }
        let person = people.entry(*user).or_default();
        person.seen = true;
        step(*user, person, level_db(samples), volume(*user));
    }
    people.retain(|user, person| {
        if !std::mem::take(&mut person.seen) {
            step(*user, person, f32::NEG_INFINITY, 1.0);
            // Someone gone and back to normal needs no memory.
            return person.hold.is_some() || person.gain_db.abs() > 0.01;
        }
        true
    });
    // A notice nobody collects shouldn't grow without end.
    if happened.len() > 64 {
        let extra = happened.len() - 64;
        happened.drain(..extra);
    }
}

/// What `user`'s volume is multiplied by: 1.0 unless the guard has them held
/// or balanced.
pub fn multiplier(user: u64) -> f32 {
    if !on() {
        return 1.0;
    }
    GUARD
        .lock()
        .unwrap()
        .people
        .get(&user)
        .map_or(1.0, Person::multiplier)
}

/// Whether the guard holds `user` silent just now.
pub fn held(user: u64) -> bool {
    on() && GUARD
        .lock()
        .unwrap()
        .people
        .get(&user)
        .is_some_and(|person| person.hold.is_some())
}

#[derive(Default)]
struct Guard {
    people: HashMap<u64, Person>,
    spared: HashSet<u64>,
    happened: Vec<Happened>,
}

/// RMS level of interleaved samples in dBFS; silence is minus infinity.
fn level_db(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return f32::NEG_INFINITY;
    }
    let power = samples
        .iter()
        .map(|sample| (f32::from(*sample) / 32768.0).powi(2))
        .sum::<f32>()
        / samples.len() as f32;
    if power <= 0.0 {
        f32::NEG_INFINITY
    } else {
        10.0 * power.log10()
    }
}

/// Loudness as the old guard showed it: 0% at -45 dBFS, 100% at full scale.
fn percent(db: f32) -> f32 {
    if db.is_finite() {
        ((db - LEVEL_FLOOR_DB) / -LEVEL_FLOOR_DB * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    }
}

#[derive(Default)]
struct Person {
    seen: bool,
    /// Frames in a row at or past the threshold.
    loud_run: u32,
    hold: Option<Hold>,
    /// The voice's level, smoothed, in dBFS; set while it speaks.
    input_db: Option<f32>,
    speech_ms: u32,
    since_speech_ms: u32,
    /// What balancing does now, in dB.
    gain_db: f32,
}

/// A voice held silent: how long it has been quiet, and how far back its
/// volume has come.
struct Hold {
    quiet_ms: u32,
    recovering: bool,
    back: f32,
}

impl Person {
    fn step(&mut self, db: f32, base: f32, s: &Settings) {
        self.hold_step(percent(db), s);
        self.balance_step(db, base, s);
    }

    fn hold_step(&mut self, level: f32, s: &Settings) {
        if !s.hold {
            self.hold = None;
            self.loud_run = 0;
            return;
        }
        let threshold = s.threshold as f32;
        if let Some(hold) = &mut self.hold {
            // Anything above ten under the threshold is not quiet yet.
            if level > threshold - 10.0 {
                *hold = Hold {
                    quiet_ms: 0,
                    recovering: false,
                    back: 0.0,
                };
            } else if s.unmute_secs > 0 {
                hold.quiet_ms += FRAME_MS;
                if hold.quiet_ms >= s.unmute_secs * 1000 {
                    if hold.recovering {
                        hold.back += FRAME_MS as f32 / RECOVER_MS as f32;
                    } else {
                        hold.recovering = true;
                    }
                }
                if hold.back >= 1.0 {
                    self.hold = None;
                }
            }
            return;
        }
        if level >= threshold {
            self.loud_run += 1;
        } else {
            self.loud_run = 0;
        }
        let samples = ((11 - s.sensitivity) as f32 * 0.4).round().max(1.0) as u32;
        if self.loud_run >= samples * FRAMES_PER_SAMPLE {
            self.loud_run = 0;
            self.hold = Some(Hold {
                quiet_ms: 0,
                recovering: false,
                back: 0.0,
            });
        }
    }

    fn balance_step(&mut self, db: f32, base: f32, s: &Settings) {
        if !s.balance {
            self.input_db = None;
            self.gain_db = 0.0;
            return;
        }
        if db >= GATE_DB {
            let tau = if self.input_db.is_some_and(|before| db <= before) {
                200.0
            } else {
                75.0
            };
            let before = *self.input_db.get_or_insert(db);
            let alpha = 1.0 - (-(FRAME_MS as f32) / tau).exp();
            self.input_db = Some(before + (db - before) * alpha);
            self.speech_ms += FRAME_MS;
            self.since_speech_ms = 0;
        } else {
            self.since_speech_ms += FRAME_MS;
            if self.since_speech_ms > SPEECH_HOLD_MS {
                self.input_db = None;
                self.speech_ms = 0;
            }
        }
        let wanted = match self.input_db {
            Some(input) if base > 0.0 => wanted_db(input, base, self.speech_ms, s),
            _ => 0.0,
        };
        let alpha = 1.0 - (-(FRAME_MS as f32) / s.smoothing_ms as f32).exp();
        self.gain_db += (wanted - self.gain_db) * alpha;
    }

    fn multiplier(&self) -> f32 {
        if let Some(hold) = &self.hold {
            return if hold.recovering { hold.back } else { 0.0 };
        }
        10f32.powf(self.gain_db / 20.0)
    }
}

/// How many dB a voice at `input` dB, played at `base`, is turned: a soft
/// knee compressor towards the target, never past the limits.
fn wanted_db(input: f32, base: f32, speech_ms: u32, s: &Settings) -> f32 {
    let target = LEVEL_FLOOR_DB + s.target as f32 * (-LEVEL_FLOOR_DB / 100.0);
    let output = input + 20.0 * base.log10();
    let error = target - output;
    let knee = 6.0;
    let gain = if error < -knee / 2.0 {
        error * (1.0 - 1.0 / RATIO)
    } else if error < knee / 2.0 {
        -(1.0 - 1.0 / RATIO) * (knee / 2.0 - error).powi(2) / (2.0 * knee)
    } else if speech_ms >= 750 {
        (error - knee / 2.0) * 0.75
    } else {
        0.0
    };
    let most_up = (s.up_db as f32).min(20.0 * (CEILING.max(base) / base).log10());
    gain.clamp(-(s.down_db as f32), most_up)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame at a constant sample value: its level is that value's.
    fn frame(level: i16) -> Vec<i16> {
        vec![level; 1920]
    }

    fn run(person: &mut Person, db: f32, frames: u32, base: f32, s: &Settings) {
        for _ in 0..frames {
            person.step(db, base, s);
        }
    }

    #[test]
    fn levels_read_as_percent_of_the_old_scale() {
        assert!((percent(level_db(&frame(i16::MAX))) - 100.0).abs() < 0.1);
        assert_eq!(percent(level_db(&frame(0))), 0.0);
        assert!((percent(-22.5) - 50.0).abs() < 1e-3);
    }

    #[test]
    fn sustained_extreme_loudness_is_held_then_comes_back_after_quiet() {
        let s = Settings::STOCK;
        let mut person = Person::default();
        // Sensitivity 5: 2 samples of 5 frames. A short blast does nothing.
        run(&mut person, -0.5, 9, 1.0, &s);
        run(&mut person, -30.0, 1, 1.0, &s);
        assert_eq!(person.multiplier(), 1.0, "a short blast is let through");
        run(&mut person, -0.5, 10, 1.0, &s);
        assert_eq!(person.multiplier(), 0.0, "held silent");
        // Loudness inside ten of the threshold keeps it held and restarts
        // the quiet time.
        run(&mut person, -3.0, 600, 1.0, &s);
        assert_eq!(person.multiplier(), 0.0);
        // Quiet for 10 s, still silent, then 1.5 s back.
        run(&mut person, -30.0, 499, 1.0, &s);
        assert_eq!(person.multiplier(), 0.0, "not yet");
        run(&mut person, -30.0, 2, 1.0, &s);
        run(&mut person, -30.0, 37, 1.0, &s);
        let half = person.multiplier();
        assert!(half > 0.3 && half < 0.7, "halfway back: {half}");
        run(&mut person, -30.0, 40, 1.0, &s);
        assert_eq!(person.multiplier(), 1.0, "fully back");
    }

    #[test]
    fn without_auto_unmute_the_hold_stays() {
        let s = Settings {
            unmute_secs: 0,
            ..Settings::STOCK
        };
        let mut person = Person::default();
        run(&mut person, -0.5, 10, 1.0, &s);
        run(&mut person, -60.0, 5000, 1.0, &s);
        assert_eq!(person.multiplier(), 0.0);
    }

    #[test]
    fn balancing_turns_a_loud_voice_down_and_a_quiet_one_up_within_limits() {
        let s = Settings {
            hold: false,
            balance: true,
            ..Settings::STOCK
        };
        // The target is 65%: -15.75 dBFS.
        let mut loud = Person::default();
        run(&mut loud, -3.0, 200, 1.0, &s);
        // 12.75 dB too loud: half of it comes off.
        assert!((loud.gain_db + 6.375).abs() < 0.05, "{}", loud.gain_db);
        let capped = Settings { down_db: 4, ..s };
        let mut limited = Person::default();
        run(&mut limited, -3.0, 200, 1.0, &capped);
        assert!((limited.gain_db + 4.0).abs() < 0.05, "{}", limited.gain_db);
        let mut quiet = Person::default();
        run(&mut quiet, -30.0, 400, 1.0, &s);
        assert!(
            quiet.gain_db > 5.0 && quiet.gain_db <= 6.0,
            "{}",
            quiet.gain_db
        );
        // Someone already on target is left alone.
        let mut right = Person::default();
        run(&mut right, -15.75, 200, 1.0, &s);
        assert!(right.gain_db.abs() < 0.5, "{}", right.gain_db);
        // Silence lets go: back to their own volume.
        run(&mut loud, f32::NEG_INFINITY, 400, 1.0, &s);
        assert!(loud.gain_db.abs() < 0.2, "{}", loud.gain_db);
    }

    #[test]
    fn the_call_threads_hook_mutes_the_loud_and_leaves_the_rest() {
        set(Some(Settings::STOCK));
        reset();
        spare([9004]);
        let blast = frame(i16::MAX);
        let calm = frame(3000);
        for _ in 0..12 {
            tick(&[(9001, &blast), (9002, &calm), (9004, &blast)], |_| 1.0);
        }
        assert_eq!(multiplier(9001), 0.0);
        assert!(held(9001));
        assert_eq!(multiplier(9002), 1.0);
        assert_eq!(multiplier(9003), 1.0, "a stranger");
        assert_eq!(multiplier(9004), 1.0, "a friend is spared");
        assert_eq!(take_happened(), [Happened::Held(9001)]);
        spare([]);
        set(None);
        assert_eq!(multiplier(9001), 1.0, "off lets everyone through");
        assert!(!held(9001));
    }
}
