//! HaloCord's Stereo guard, as it was in the web client's StereoGuard:
//! someone whose voice is not plain centred mono (panned, wide, swinging
//! side to side, or with stereo reverb tails) is silenced for you, and
//! brought back over 1.5 seconds once they have stayed mono or quiet for the
//! chosen time. Everything here works on the call's own 20 ms frames, as
//! they are mixed: see `Hearing::tick`.
//!
//! The score is the old detector's: the highest of stereo width (side against
//! mid), left/right imbalance, and how far the pan swung over the last four
//! seconds, from 0 (centred mono) to 1 (full width or hard pan).

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

/// One mixed frame of the call, in milliseconds.
const FRAME_MS: u32 = 20;
/// The old guard looked every 50 ms; its counts and smoothing were per look.
const LOOK_MS: f32 = 50.0;
/// Left plus right RMS (of full scale) under this is silence.
const NOISE_GATE: f32 = 0.01;
/// How far the smoothed score falls towards a lower one per look.
const RELEASE: f32 = 0.3;
/// How much evidence is kept per look while the stereo stops.
const EVIDENCE_DECAY: f32 = 0.96;
/// Pans are compared over this long.
const PAN_WINDOW_MS: u32 = 4000;
/// Nobody is held within this long of first being heard.
const JOIN_GRACE_MS: u32 = 1000;
/// After a release, nobody is held again for this long.
const REMUTE_COOLDOWN_MS: u32 = 5000;
/// A held voice counts as safe this far under the threshold.
const RELEASE_MARGIN_DB: f32 = 6.0;
/// How long the volume takes to come back after a hold.
const RECOVER_MS: u32 = 1500;

/// What the plugin was set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// How much stereo is too much, in dB under full width, as a positive
    /// number: 40 catches a hint of panning, 4 only heavy stereo.
    pub threshold_db: u32,
    /// 1 to 10: higher acts on shorter bits of stereo.
    pub sensitivity: u32,
    /// Seconds mono or quiet before the volume comes back; 0 keeps the hold
    /// until the call ends.
    pub unmute_secs: u32,
}

impl Settings {
    /// The old plugin's own settings.
    pub const STOCK: Self = Self {
        threshold_db: 22,
        sensitivity: 7,
        unmute_secs: 10,
    };
}

/// Something the guard did, for a notice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Happened {
    /// Held silent, at this many dB of stereo (zero or less).
    Held(u64, i32),
    /// Their volume came back by itself.
    Released(u64),
}

static ON: AtomicBool = AtomicBool::new(false);
static THRESHOLD: AtomicU32 = AtomicU32::new(22);
static SENSITIVITY: AtomicU32 = AtomicU32::new(7);
static UNMUTE: AtomicU32 = AtomicU32::new(10);

#[derive(Default)]
struct Guard {
    people: HashMap<u64, Person>,
    /// People never held: friends, while Ignore friends is on.
    spared: HashSet<u64>,
    happened: Vec<Happened>,
}

static GUARD: LazyLock<Mutex<Guard>> = LazyLock::new(Mutex::default);

/// Turns the guard on with `settings`, or off for `None`. Off, the call's
/// volumes are untouched and what was learned is forgotten.
pub fn set(settings: Option<Settings>) {
    let Some(s) = settings else {
        ON.store(false, Ordering::Relaxed);
        reset();
        return;
    };
    THRESHOLD.store(s.threshold_db.clamp(4, 40), Ordering::Relaxed);
    SENSITIVITY.store(s.sensitivity.clamp(1, 10), Ordering::Relaxed);
    UNMUTE.store(s.unmute_secs, Ordering::Relaxed);
    ON.store(true, Ordering::Relaxed);
}

/// Whether the guard is on.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What the guard is set to now.
pub fn settings() -> Settings {
    Settings {
        threshold_db: THRESHOLD.load(Ordering::Relaxed),
        sensitivity: SENSITIVITY.load(Ordering::Relaxed),
        unmute_secs: UNMUTE.load(Ordering::Relaxed),
    }
}

/// Forgets everyone: a new call starts clean.
pub fn reset() {
    let mut guard = GUARD.lock().unwrap();
    guard.people.clear();
    guard.happened.clear();
}

/// The people never to hold; anyone held among them is let go at once.
pub fn spare(people: impl IntoIterator<Item = u64>) {
    let mut guard = GUARD.lock().unwrap();
    guard.spared = people.into_iter().collect();
    let Guard { people, spared, .. } = &mut *guard;
    for user in spared.iter() {
        if let Some(person) = people.get_mut(user) {
            person.hold = None;
        }
    }
}

/// What the guard did since the last call, oldest first.
pub fn take_happened() -> Vec<Happened> {
    std::mem::take(&mut GUARD.lock().unwrap().happened)
}

/// Looks at everyone's 20 ms of interleaved stereo. A person missing from
/// `voices` counts as silent. Does nothing while off.
pub fn tick(voices: &[(u64, &[i16])]) {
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
    for (user, samples) in voices {
        let person = people.entry(*user).or_default();
        person.seen = true;
        let levels = Levels::of(samples);
        if let Some(event) = person.step(Some(levels), spared.contains(user), &settings) {
            happened.push(at(*user, event));
        }
    }
    people.retain(|user, person| {
        if !std::mem::take(&mut person.seen) {
            if let Some(event) = person.step(None, spared.contains(user), &settings) {
                happened.push(at(*user, event));
            }
            return person.hold.is_some() || person.score > 0.001;
        }
        true
    });
    // A notice nobody collects shouldn't grow without end.
    if happened.len() > 64 {
        let extra = happened.len() - 64;
        happened.drain(..extra);
    }
}

fn at(user: u64, event: Event) -> Happened {
    match event {
        Event::Held(db) => Happened::Held(user, db),
        Event::Released => Happened::Released(user),
    }
}

/// What `user`'s volume is multiplied by: 1.0 unless held.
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

/// A frame's RMS levels, as shares of full scale.
#[derive(Clone, Copy, Debug)]
struct Levels {
    left: f32,
    right: f32,
    mid: f32,
    side: f32,
}

impl Levels {
    fn of(samples: &[i16]) -> Self {
        let frames = samples.len() / 2;
        if frames == 0 {
            return Self {
                left: 0.0,
                right: 0.0,
                mid: 0.0,
                side: 0.0,
            };
        }
        let (mut left, mut right, mut mid, mut side) = (0f32, 0f32, 0f32, 0f32);
        for pair in samples.as_chunks::<2>().0 {
            let l = f32::from(pair[0]) / 32768.0;
            let r = f32::from(pair[1]) / 32768.0;
            left += l * l;
            right += r * r;
            mid += ((l + r) / 2.0).powi(2);
            side += ((l - r) / 2.0).powi(2);
        }
        let n = frames as f32;
        Self {
            left: (left / n).sqrt(),
            right: (right / n).sqrt(),
            mid: (mid / n).sqrt(),
            side: (side / n).sqrt(),
        }
    }
}

fn to_db(score: f32) -> f32 {
    if score > 0.0 {
        (20.0 * score.log10()).max(-60.0)
    } else {
        -60.0
    }
}

fn from_db(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

enum Event {
    Held(i32),
    Released,
}

#[derive(Default)]
struct Person {
    seen: bool,
    /// How long they've been heard in this call.
    heard_ms: u32,
    score: f32,
    evidence: f32,
    /// Pans over the last few seconds, with how long ago each was.
    pans: VecDeque<(u32, f32)>,
    /// Time left before they may be held again.
    cooldown_ms: u32,
    hold: Option<Hold>,
}

/// A voice held silent: how long it has been safe, and how far back its
/// volume has come.
struct Hold {
    safe_ms: u32,
    recovering: bool,
    back: f32,
}

impl Person {
    /// One frame: `levels` is none when they sent nothing (silence).
    fn step(&mut self, levels: Option<Levels>, spared: bool, s: &Settings) -> Option<Event> {
        let looks = FRAME_MS as f32 / LOOK_MS;
        self.cooldown_ms = self.cooldown_ms.saturating_sub(FRAME_MS);
        for (age, _) in &mut self.pans {
            *age += FRAME_MS;
        }
        while self
            .pans
            .front()
            .is_some_and(|(age, _)| *age > PAN_WINDOW_MS)
        {
            self.pans.pop_front();
        }
        let raw = match levels {
            Some(levels) => {
                self.heard_ms = self.heard_ms.saturating_add(FRAME_MS);
                self.raw(levels)
            }
            None => 0.0,
        };
        // Up at once, down a share per look.
        self.score = if raw >= self.score {
            raw
        } else {
            self.score + (raw - self.score) * (1.0 - (1.0 - RELEASE).powf(looks))
        };
        let threshold = -(s.threshold_db as f32);
        if spared {
            self.hold = None;
            self.evidence = 0.0;
            return None;
        }
        if let Some(hold) = &mut self.hold {
            if self.score >= from_db(threshold - RELEASE_MARGIN_DB) {
                *hold = Hold {
                    safe_ms: 0,
                    recovering: false,
                    back: 0.0,
                };
            } else if s.unmute_secs > 0 {
                hold.safe_ms += FRAME_MS;
                if hold.safe_ms >= s.unmute_secs * 1000 {
                    if hold.recovering {
                        hold.back += FRAME_MS as f32 / RECOVER_MS as f32;
                    } else {
                        hold.recovering = true;
                    }
                }
                if hold.back >= 1.0 {
                    self.hold = None;
                    self.cooldown_ms = REMUTE_COOLDOWN_MS;
                    return Some(Event::Released);
                }
            }
            return None;
        }
        let counts = levels.is_some()
            && self.score >= from_db(threshold)
            && self.cooldown_ms == 0
            && self.heard_ms >= JOIN_GRACE_MS;
        self.evidence = if counts {
            self.evidence + looks
        } else {
            self.evidence * EVIDENCE_DECAY.powf(looks)
        };
        let needed = (11 - s.sensitivity.clamp(1, 10)) as f32;
        if self.evidence >= needed {
            self.evidence = 0.0;
            self.hold = Some(Hold {
                safe_ms: 0,
                recovering: false,
                back: 0.0,
            });
            return Some(Event::Held(to_db(self.score).round() as i32));
        }
        None
    }

    /// The old detector's score for one frame.
    fn raw(&mut self, l: Levels) -> f32 {
        let total = l.left + l.right;
        if total < NOISE_GATE {
            return 0.0;
        }
        let pan = (l.right - l.left) / total;
        let stereo = if l.mid + l.side > 0.0 {
            (l.side / (l.mid + l.side) * 2.0).min(1.0)
        } else {
            0.0
        };
        self.pans.push_back((0, pan));
        let (min, max) = self
            .pans
            .iter()
            .fold((1f32, -1f32), |(min, max), (_, pan)| {
                (min.min(*pan), max.max(*pan))
            });
        let swing = if self.pans.len() > 1 {
            ((max - min) / 2.0).min(1.0)
        } else {
            0.0
        };
        stereo.max(pan.abs()).max(swing)
    }

    fn multiplier(&self) -> f32 {
        match &self.hold {
            Some(hold) if hold.recovering => hold.back.min(1.0),
            Some(_) => 0.0,
            None => 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 20 ms of a steady tone at `left` and `right` sample values.
    fn frame(left: i16, right: i16) -> Vec<i16> {
        (0..960)
            .flat_map(|i| {
                let sign = if i % 2 == 0 { 1 } else { -1 };
                [left * sign, right * sign]
            })
            .collect()
    }

    fn run(person: &mut Person, f: &[i16], frames: u32, s: &Settings) -> Vec<Event> {
        (0..frames)
            .filter_map(|_| person.step(Some(Levels::of(f)), false, s))
            .collect()
    }

    #[test]
    fn centred_mono_scores_nothing_and_a_hard_pan_scores_full() {
        let mut person = Person::default();
        assert_eq!(person.raw(Levels::of(&frame(8000, 8000))), 0.0);
        let mut panned = Person::default();
        assert!((panned.raw(Levels::of(&frame(8000, 0))) - 1.0).abs() < 1e-4);
        let mut quiet = Person::default();
        assert_eq!(quiet.raw(Levels::of(&frame(50, 0))), 0.0, "under the gate");
    }

    #[test]
    fn mono_is_never_held_and_stereo_is_held_after_the_grace_then_comes_back() {
        let s = Settings::STOCK;
        let mut mono = Person::default();
        assert!(run(&mut mono, &frame(9000, 9000), 500, &s).is_empty());
        assert_eq!(mono.multiplier(), 1.0);

        let mut wide = Person::default();
        // Sensitivity 7 needs 4 looks (200 ms) of stereo, after a 1 s grace.
        let events = run(&mut wide, &frame(9000, 2000), 50, &s);
        assert_eq!(events.len(), 0, "still in the grace: {}", wide.heard_ms);
        let events = run(&mut wide, &frame(9000, 2000), 11, &s);
        assert!(matches!(events.as_slice(), [Event::Held(db)] if *db <= 0));
        assert_eq!(wide.multiplier(), 0.0);
        // Stereo again keeps them held. Mono counts as safe once the old pans
        // leave the four second window (about 4.3 s), then ten seconds, then
        // 1.5 s back.
        run(&mut wide, &frame(9000, 2000), 100, &s);
        run(&mut wide, &frame(5000, 5000), 700, &s);
        assert_eq!(wide.multiplier(), 0.0, "not yet");
        run(&mut wide, &frame(5000, 5000), 50, &s);
        let half = wide.multiplier();
        assert!(half > 0.2 && half < 0.8, "on the way back: {half}");
        let events = run(&mut wide, &frame(5000, 5000), 60, &s);
        assert!(matches!(events.as_slice(), [Event::Released]));
        assert_eq!(wide.multiplier(), 1.0);
    }

    #[test]
    fn a_stricter_level_holds_slight_stereo_that_the_stock_one_lets_pass() {
        // A slight lean: about -30 dB of stereo.
        let slight = frame(9000, 8730);
        let mut stock = Person::default();
        let events = run(&mut stock, &slight, 200, &Settings::STOCK);
        assert!(events.is_empty(), "score {}", to_db(stock.score));
        let strict = Settings {
            threshold_db: 40,
            ..Settings::STOCK
        };
        let mut person = Person::default();
        assert_eq!(run(&mut person, &slight, 200, &strict).len(), 1);
    }

    #[test]
    fn the_call_threads_hook_holds_the_panned_spares_friends_and_reports() {
        set(Some(Settings {
            sensitivity: 10,
            ..Settings::STOCK
        }));
        reset();
        spare([7002]);
        let panned = frame(9000, 0);
        let mono = frame(9000, 9000);
        for _ in 0..60 {
            tick(&[(7001, &panned), (7002, &panned), (7003, &mono)]);
        }
        assert!(held(7001));
        assert_eq!(multiplier(7001), 0.0);
        assert!(!held(7002), "a friend is spared");
        assert_eq!(multiplier(7003), 1.0);
        assert!(matches!(
            take_happened().as_slice(),
            [Happened::Held(7001, _)]
        ));
        assert!(take_happened().is_empty());
        spare([7001]);
        assert!(!held(7001), "sparing lets go");
        set(None);
        assert_eq!(multiplier(7001), 1.0);
    }
}
