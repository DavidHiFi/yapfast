//! Message latency: a tag after the author of a message that took a while
//! to reach Discord, worked out as Vencord's plugin does. A client stamps a
//! message it sends with a nonce, a snowflake for the moment it sent it;
//! Discord gives the message an id, a snowflake for the moment it took it.
//! The gap between the two is how late it came. Only messages that came
//! live carry a nonce, so history loaded later shows none.

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
};

use super::{Hooks, Tag};
use crate::{application::Application, chat::ChatMessage};

/// Old Discord Android clients stamp nonces about 17 days behind.
const KOTLIN_DELAY_MS: i64 = 1_471_228_928;
const DAY_MS: i64 = 86_400_000;
/// A gap past this, or a clock ahead, is likely a made-up nonce: the tag
/// shows greyed.
const TROLL_LIMIT_MS: i64 = 2 * 60 * 1000;
/// The most gaps kept; past it they start over, as the chats loaded again
/// carry no nonce to lose.
const MOST_KEPT: usize = 20_000;

const WARNING: u32 = 0xf0b232;
const DANGER: u32 = 0xf23f43;
const MUTED: u32 = 0x80848e;

static THRESHOLD_S: AtomicU32 = AtomicU32::new(2);
static KOTLIN: AtomicBool = AtomicBool::new(true);
static IGNORE_SELF: AtomicBool = AtomicBool::new(false);

/// Sets the settings: the least delay in seconds that gets a tag, whether
/// old Android clients get their own tag, and whether this account's own
/// messages are left alone.
pub fn set(threshold_s: u32, kotlin: bool, ignore_self: bool) {
    THRESHOLD_S.store(threshold_s.max(1), Ordering::Relaxed);
    KOTLIN.store(kotlin, Ordering::Relaxed);
    IGNORE_SELF.store(ignore_self, Ordering::Relaxed);
}

#[cfg(not(test))]
static GAPS: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

#[cfg(test)]
thread_local! {
    static GAPS: Mutex<Option<HashMap<String, i64>>> = const { Mutex::new(None) };
}

fn gaps<T>(with: impl FnOnce(&mut HashMap<String, i64>) -> T) -> T {
    let run = |cell: &Mutex<Option<HashMap<String, i64>>>| {
        let mut held = cell.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        with(held.get_or_insert_with(HashMap::new))
    };
    #[cfg(not(test))]
    return run(&GAPS);
    #[cfg(test)]
    return GAPS.with(run);
}

/// Notes the nonce a Discord message came with, as its channel draws it, so
/// its tag can tell how late it was. A message drawn again without one
/// keeps what was noted.
pub fn note(id: &str, nonce: Option<&str>) {
    let (Some(sent), Some(taken)) = (nonce.and_then(snowflake_ms), snowflake_ms(id)) else {
        return;
    };
    gaps(|gaps| {
        if gaps.len() >= MOST_KEPT && !gaps.contains_key(id) {
            gaps.clear();
        }
        gaps.insert(id.to_owned(), taken - sent);
    });
}

/// A snowflake's time in Unix milliseconds; none for a nonce that isn't one.
fn snowflake_ms(snowflake: &str) -> Option<i64> {
    let value: u64 = snowflake.parse().ok()?;
    i64::try_from((value >> 22) + 1_420_070_400_000).ok()
}

/// How late a message was, as its tag shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Late {
    /// It took this many milliseconds.
    By(i64),
    /// The sender's clock runs this many milliseconds ahead.
    Ahead(i64),
    /// An old Discord Android client, which stamps nonces days behind.
    OldAndroid,
}

/// How late a message with this gap (Discord's time less the sender's) was,
/// in whole seconds, if it's at least `threshold_s`.
pub fn late(gap_ms: i64, threshold_s: u32, kotlin: bool) -> Option<Late> {
    let mut gap = gap_ms;
    let mut android = false;
    if -gap >= KOTLIN_DELAY_MS - DAY_MS {
        android = kotlin;
        gap += KOTLIN_DELAY_MS;
    }
    // Round to whole seconds after the Kotlin stamp comes off, so a message
    // 3 s past it says 3 s late, not 2.928 s rounded to 2.
    let gap = (gap as f64 / 1000.0).round() as i64 * 1000;
    if android {
        return Some(Late::OldAndroid);
    }
    if gap.abs() < i64::from(threshold_s.max(1)) * 1000 {
        return None;
    }
    Some(if gap < 0 {
        Late::Ahead(-gap)
    } else {
        Late::By(gap)
    })
}

/// A span as the tag says it: whole seconds, minutes, hours or days.
fn span(ms: i64) -> String {
    let seconds = ms / 1000;
    match seconds {
        ..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        3600..86_400 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86_400),
    }
}

/// The tag's words and colour for how late a message was.
pub fn words(late: Late, threshold_s: u32) -> (String, u32) {
    match late {
        Late::OldAndroid => ("Old Android".into(), MUTED),
        Late::Ahead(ms) => (format!("Clock {} ahead", span(ms)), MUTED),
        Late::By(ms) => {
            let color = if ms >= TROLL_LIMIT_MS {
                MUTED
            } else if ms >= i64::from(threshold_s) * 2000 {
                DANGER
            } else {
                WARNING
            };
            (format!("{} late", span(ms)), color)
        }
    }
}

/// Tags carry `&'static str`; the few words this plugin makes are kept
/// once each, so drawing a chat again makes no more.
fn kept_words(words: String) -> &'static str {
    static WORDS: Mutex<Option<HashSet<&'static str>>> = Mutex::new(None);
    let mut held = WORDS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let set = held.get_or_insert_with(HashSet::new);
    if let Some(kept) = set.get(words.as_str()) {
        return kept;
    }
    let kept: &'static str = Box::leak(words.into_boxed_str());
    set.insert(kept);
    kept
}

/// The plugin's hook: a tag after the author of a late message.
pub struct MessageLatency;

impl Hooks for MessageLatency {
    fn id(&self) -> &'static str {
        "message-latency"
    }

    fn extras(&self, message: &ChatMessage, _app: &Application) -> Vec<Tag> {
        // Bots seldom send a nonce, and when they do it isn't a snowflake.
        if message.bot || (message.own && IGNORE_SELF.load(Ordering::Relaxed)) {
            return Vec::new();
        }
        let Some(id) = message.item.strip_prefix("d:") else {
            return Vec::new();
        };
        let Some(gap) = gaps(|gaps| gaps.get(id).copied()) else {
            return Vec::new();
        };
        let threshold = THRESHOLD_S.load(Ordering::Relaxed);
        late(gap, threshold, KOTLIN.load(Ordering::Relaxed)).map_or_else(Vec::new, |late| {
            let (words, color) = words(late, threshold);
            vec![Tag {
                text: kept_words(words),
                crown: false,
                color: Some(color),
            }]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::halocord::{extras, plug};

    /// A snowflake for `ms` after Discord's epoch.
    fn flake(ms: u64) -> String {
        (ms << 22).to_string()
    }

    fn said(id: &str) -> ChatMessage {
        ChatMessage {
            item: format!("d:{id}"),
            ..ChatMessage::default()
        }
    }

    #[test]
    fn the_gap_is_discords_time_less_the_senders() {
        assert_eq!(late(400, 2, true), None);
        assert_eq!(late(1_600, 2, true), Some(Late::By(2_000)));
        assert_eq!(late(65_000, 2, true), Some(Late::By(65_000)));
        assert_eq!(late(-5_000, 2, true), Some(Late::Ahead(5_000)));
        assert_eq!(late(4_000, 5, true), None);
        // Old Android clients stamp about 17 days behind; a gap that big the
        // other way is only late.
        assert_eq!(
            late(KOTLIN_DELAY_MS + 1_000, 2, true),
            Some(Late::By(1_471_230_000))
        );
        // Without the Android correction, a stamp about 17 days ahead is
        // under the threshold.
        assert_eq!(late(-KOTLIN_DELAY_MS + 1_000, 2, false), None);
        assert_eq!(late(-KOTLIN_DELAY_MS, 2, true), Some(Late::OldAndroid));
        assert_eq!(
            late(-KOTLIN_DELAY_MS + 3_000, 2, false),
            Some(Late::By(3_000))
        );
    }

    #[test]
    fn the_words_and_colour_grow_with_the_delay() {
        assert_eq!(words(Late::By(3_000), 2), ("3s late".into(), WARNING));
        assert_eq!(words(Late::By(5_000), 2), ("5s late".into(), DANGER));
        assert_eq!(words(Late::By(130_000), 2), ("2m late".into(), MUTED));
        assert_eq!(
            words(Late::Ahead(7_200_000), 2),
            ("Clock 2h ahead".into(), MUTED)
        );
        assert_eq!(words(Late::OldAndroid, 2), ("Old Android".into(), MUTED));
    }

    #[test]
    fn a_late_live_message_gets_a_tag_and_others_none() {
        set(2, true, false);
        let app = Application::default();
        let id = flake(10_000);
        note(&id, Some(&flake(4_000)));
        note(&flake(20_000), Some(&flake(19_900)));
        // No nonce (history) notes nothing, and keeps an earlier note.
        note(&id, None);
        note(&flake(30_000), None);
        assert!(extras(&said(&id), &app).is_empty());
        plug(&MessageLatency, true);
        let tags = extras(&said(&id), &app);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].text, "6s late");
        assert_eq!(tags[0].color, Some(DANGER));
        assert!(extras(&said(&flake(20_000)), &app).is_empty());
        assert!(extras(&said(&flake(30_000)), &app).is_empty());
        let mut bot = said(&id);
        bot.bot = true;
        assert!(extras(&bot, &app).is_empty());
        let mut mine = said(&id);
        mine.own = true;
        assert_eq!(extras(&mine, &app).len(), 1);
        set(2, true, true);
        assert!(extras(&mine, &app).is_empty());
        set(2, true, false);
        plug(&MessageLatency, false);
    }
}
