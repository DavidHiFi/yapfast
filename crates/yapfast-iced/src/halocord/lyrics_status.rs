//! Lyrics status: the line of the song you're listening to, as it is sung,
//! becomes your custom status. The song is the "Listening to" activity this
//! account already shows (a music player's Discord presence); its lyrics come
//! from lrclib.net, and the line is shown through the same presence-only
//! status Animated status uses, so Discord's own settings are never saved.

use std::{
    sync::{Arc, LazyLock, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use iced::{Subscription, Task};
use yapfast_core::{
    chat::{Activities, ActivityKind},
    yapfast_discord::halocord::presence::{Animated, set_animated},
};

use super::{
    Kind, Plugin, Setting,
    expression_cloner::client,
    port_media::{self, Media, ids},
};
use crate::app::{App, Message};

/// The most bytes of lyrics read from lrclib.
const MOST_BYTES: usize = 512 * 1024;

pub const LYRICS_STATUS: Plugin = Plugin {
    id: ids::LYRICS_STATUS,
    name: "Lyrics status",
    about: "Puts the line of the song you're listening to, as it's sung, in your custom status. It reads the song from the music you share on your profile and looks its lyrics up on lrclib.net. It uses the same status line as Animated status, so keep that one off.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "emoji",
            heading: "EMOJI",
            note: "A Unicode emoji shown before each line. Leave empty for none.",
            kind: Kind::Text {
                placeholder: "",
                unless_changed: "",
            },
        },
        Setting {
            key: "song",
            heading: "Show the song when there are no lyrics",
            note: "Without lyrics for it, the status says the artist and the title instead.",
            kind: Kind::Switch {
                unless_changed: false,
            },
        },
    ],
    apply: |kept, plugin| {
        if !kept.on(plugin) {
            stop(&mut lock());
        }
    },
    hooks: None,
};

/// The song being listened to, as the activity names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    /// When it started playing, in Unix milliseconds, if the player says.
    pub start: Option<u64>,
}

/// What lrclib had for the song.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Lyrics {
    Asking,
    Missing,
    /// Each line with the millisecond it begins at, in order.
    Found(Arc<[(u64, String)]>),
}

struct Now {
    song: Option<Song>,
    lyrics: Lyrics,
    /// The line this plugin put in the status, if it has.
    shown: Option<String>,
}

static NOW: LazyLock<Mutex<Now>> = LazyLock::new(|| {
    Mutex::new(Now {
        song: None,
        lyrics: Lyrics::Missing,
        shown: None,
    })
});

fn lock() -> MutexGuard<'static, Now> {
    NOW.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Takes this plugin's line out of the status.
fn stop(now: &mut Now) {
    if now.shown.take().is_some() {
        set_animated(None);
    }
    now.song = None;
    now.lyrics = Lyrics::Missing;
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// The song `activities` say is playing: the first "Listening to" one with a
/// title and an artist. Of several artists, the first.
pub fn listening(activities: &Activities) -> Option<Song> {
    activities.iter().find_map(|activity| {
        if activity.kind != ActivityKind::Listening {
            return None;
        }
        let title = activity.details.as_deref()?.trim();
        let artist = activity
            .state
            .as_deref()?
            .split(';')
            .next()
            .unwrap_or_default()
            .trim();
        (!title.is_empty() && !artist.is_empty()).then(|| Song {
            title: title.to_owned(),
            artist: artist.to_owned(),
            start: activity.start,
        })
    })
}

/// The `[mm:ss.xx]` stamp at the start of `text` in milliseconds, and what
/// follows it; none when `text` doesn't open with a time (an `[ar:...]` tag).
fn stamp(text: &str) -> Option<(u64, &str)> {
    let rest = text.strip_prefix('[')?;
    let (inside, after) = rest.split_once(']')?;
    let (minutes, seconds) = inside.split_once(':')?;
    let minutes: u64 = minutes.trim().parse().ok()?;
    let (whole, fraction) = seconds.split_once(['.', ':']).unwrap_or((seconds, ""));
    let whole: u64 = whole.trim().parse().ok()?;
    if whole >= 60 {
        return None;
    }
    let fraction = fraction.trim();
    let millis = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        3 => fraction.parse::<u64>().ok()?,
        _ => return None,
    };
    let total = minutes
        .checked_mul(60_000)?
        .checked_add(whole.checked_mul(1_000)?)?
        .checked_add(millis)?;
    Some((total, after))
}

/// The lines of an LRC file with the time each begins at, in order. A line
/// with several stamps appears at each.
pub fn parse_lrc(text: &str) -> Vec<(u64, String)> {
    let mut lines = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim();
        let mut times = Vec::new();
        while let Some((time, after)) = stamp(rest) {
            times.push(time);
            rest = after.trim_start();
        }
        let words = rest.trim();
        for time in times {
            lines.push((time, words.to_owned()));
        }
    }
    lines.sort_by_key(|(time, _)| *time);
    lines
}

/// The line sung at `position` milliseconds: the last that has begun. Empty
/// before the first and in a rest.
pub fn line_at(lines: &[(u64, String)], position: u64) -> &str {
    lines
        .iter()
        .rev()
        .find(|(time, _)| *time <= position)
        .map_or("", |(_, words)| words.as_str())
}

/// What the status should say now: a lyric, the song's name when asked to
/// and there are no lyrics, or nothing.
fn say(song: &Song, lyrics: &Lyrics, now: u64, with_song: bool) -> Option<String> {
    let named = || with_song.then(|| format!("{} - {}", song.artist, song.title));
    match (lyrics, song.start) {
        (Lyrics::Found(lines), Some(start)) => {
            let line = line_at(lines, now.saturating_sub(start));
            (!line.is_empty()).then(|| line.to_owned())
        }
        (Lyrics::Found(_), None) | (Lyrics::Missing, _) => named(),
        (Lyrics::Asking, _) => None,
    }
}

/// A line as one status line: the list's separator can't be in it.
fn one_line(line: &str) -> String {
    line.replace('|', "/")
}

/// The song the account's activities say is playing now.
#[cfg(test)]
pub fn playing(app: &App) -> Option<Song> {
    listening(&app.client.state().discord_activities)
}

/// Once a second, while the plugin is on.
pub fn subscription(app: &App) -> Option<Subscription<Message>> {
    app.layout.halocord.is(ids::LYRICS_STATUS).then(|| {
        iced::time::every(Duration::from_secs(1)).map(|_| port_media::message(Media::LyricsTick))
    })
}

/// Looks at what's playing: asks lrclib for a new song's lyrics, and puts
/// the line now sung in the status when it changed.
pub fn tick(app: &App) -> Task<Message> {
    let kept = &app.layout.halocord;
    if !kept.is(ids::LYRICS_STATUS) {
        stop(&mut lock());
        return Task::none();
    }
    let emoji = kept
        .text(&LYRICS_STATUS, &LYRICS_STATUS.settings[0])
        .trim()
        .to_owned();
    let with_song = kept.flag(&LYRICS_STATUS, &LYRICS_STATUS.settings[1]);
    let song = listening(&app.client.state().discord_activities);
    let mut now = lock();
    let Some(song) = song else {
        stop(&mut now);
        return Task::none();
    };
    let same = now
        .song
        .as_ref()
        .is_some_and(|known| known.title == song.title && known.artist == song.artist);
    if !same {
        now.song = Some(song.clone());
        now.lyrics = Lyrics::Asking;
        let (artist, title) = (song.artist, song.title);
        return Task::perform(fetch(artist.clone(), title.clone()), move |found| {
            port_media::message(Media::LyricsFetched {
                artist,
                title,
                lines: found,
            })
        });
    }
    if let Some(known) = now.song.as_mut() {
        known.start = song.start;
    }
    let line = say(&song, &now.lyrics, now_ms(), with_song);
    if line != now.shown {
        match &line {
            Some(words) => set_animated(Some(Animated {
                lines: one_line(words),
                every_seconds: 60,
                emoji,
            })),
            None => set_animated(None),
        }
        now.shown = line;
    }
    Task::none()
}

/// lrclib's answer for a song came: keep it when the song is still playing.
pub fn fetched(
    app: &App,
    artist: &str,
    title: &str,
    lines: Option<Vec<(u64, String)>>,
) -> Task<Message> {
    {
        let mut now = lock();
        let current = now
            .song
            .as_ref()
            .is_some_and(|song| song.artist == artist && song.title == title);
        if !current {
            return Task::none();
        }
        now.lyrics = match lines {
            Some(lines) => Lyrics::Found(lines.into()),
            None => Lyrics::Missing,
        };
    }
    tick(app)
}

/// The synced lyrics lrclib has for the song, if any.
async fn fetch(artist: String, title: String) -> Option<Vec<(u64, String)>> {
    let client = client().ok()?;
    let url = reqwest::Url::parse_with_params(
        "https://lrclib.net/api/get",
        [
            ("artist_name", artist.as_str()),
            ("track_name", title.as_str()),
        ],
    )
    .ok()?;
    let mut response = client.get(url).send().await.ok()?;
    if !response.status().is_success()
        || response
            .content_length()
            .is_some_and(|length| length > MOST_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::with_capacity(
        response
            .content_length()
            .unwrap_or(0)
            .min(MOST_BYTES as u64) as usize,
    );
    while let Some(chunk) = response.chunk().await.ok()? {
        if bytes.len().saturating_add(chunk.len()) > MOST_BYTES {
            return None;
        }
        bytes.extend_from_slice(&chunk);
    }
    let found: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    let lines = parse_lrc(found["syncedLyrics"].as_str()?);
    (!lines.is_empty()).then_some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LRC: &str =
        "[ar:Someone]\n[00:01.50] first\n[00:05.00]\n[00:07.2][00:30.25] chorus\n[01:02.123] last";

    #[test]
    fn halocord_lyrics_are_read_with_the_time_each_line_begins() {
        let lines = parse_lrc(LRC);
        assert_eq!(
            lines,
            [
                (1_500, "first".to_owned()),
                (5_000, String::new()),
                (7_200, "chorus".to_owned()),
                (30_250, "chorus".to_owned()),
                (62_123, "last".to_owned()),
            ],
            "tags that aren't times are skipped, two stamps give two lines"
        );
        assert_eq!(line_at(&lines, 0), "", "before the first line");
        assert_eq!(line_at(&lines, 1_500), "first");
        assert_eq!(line_at(&lines, 6_000), "", "a rest");
        assert_eq!(line_at(&lines, 40_000), "chorus");
        assert_eq!(line_at(&lines, 99_000), "last");
    }

    #[test]
    fn malformed_lyrics_timestamps_are_ignored_without_overflow() {
        assert!(parse_lrc("[18446744073709551615:00]bad\n[00:99]bad").is_empty());
        assert_eq!(parse_lrc("[00:59.99]ok"), [(59_990, "ok".to_owned())]);
    }

    #[test]
    fn halocord_lyrics_status_says_what_is_sung_or_the_song() {
        let song = Song {
            title: "Title".into(),
            artist: "Band".into(),
            start: Some(10_000),
        };
        let found = Lyrics::Found(parse_lrc(LRC).into());
        assert_eq!(
            say(&song, &found, 10_000 + 2_000, false).as_deref(),
            Some("first")
        );
        assert_eq!(say(&song, &found, 10_000 + 6_000, false), None, "a rest");
        assert_eq!(say(&song, &Lyrics::Asking, 0, true), None, "still asking");
        assert_eq!(say(&song, &Lyrics::Missing, 0, false), None);
        assert_eq!(
            say(&song, &Lyrics::Missing, 0, true).as_deref(),
            Some("Band - Title")
        );
        let unstamped = Song {
            start: None,
            ..song
        };
        assert_eq!(
            say(&unstamped, &found, 0, true).as_deref(),
            Some("Band - Title"),
            "without a start time it can't follow the song"
        );
        assert_eq!(one_line("a | b"), "a / b");
    }
}
