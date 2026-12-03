//! GIF maker: a button by the message box that turns the pictures you pick
//! into one looping GIF and puts it in your message, as a file waiting to be
//! sent. The pictures are read and joined off the window's thread; the file
//! goes in a folder of its own under the system's temporary one.

use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use iced::{Element, Task};
use image::{
    Delay, Frame, ImageReader,
    codecs::gif::{GifEncoder, Repeat},
    imageops::FilterType,
};
use yapfast_core::application::Action;

use super::{
    Kind, Plugin, Setting,
    port_media::{self, Media, ids},
};
use crate::{
    app::{App, Message},
    ctx::Ctx,
    pictures::Icon,
};

/// The most pictures one GIF takes.
const MOST_FRAMES: usize = 100;
/// The pictures a GIF is made of, by what the file ends with.
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

pub const GIF_MAKER: Plugin = Plugin {
    id: ids::GIF_MAKER,
    name: "GIF maker",
    about: "A button by the message box: pick pictures and they become one looping GIF, added to your message. The first picture sets the size; the rest are fitted to it.",
    on_at_first: false,
    settings: &[
        Setting {
            key: "speed",
            heading: "Time on each picture",
            note: "How long each picture stays before the next.",
            kind: Kind::Choice {
                names: &[
                    "0.1 seconds",
                    "0.2 seconds",
                    "0.5 seconds",
                    "1 second",
                    "2 seconds",
                ],
                values: &[100, 200, 500, 1000, 2000],
                unless_changed: 500,
            },
        },
        Setting {
            key: "width",
            heading: "Width",
            note: "The GIF is no wider than this, in pixels. Smaller makes a lighter file.",
            kind: Kind::Choice {
                names: &["240", "360", "480", "640", "800"],
                values: &[240, 360, 480, 640, 800],
                unless_changed: 480,
            },
        },
    ],
    apply: |_, _| {},
    hooks: None,
};

/// Hook: the button before the message box's others, while GIF maker is on
/// and files can go in the message.
pub fn button<'a>(cx: Ctx<'a>) -> Option<Element<'a, Message>> {
    if !cx.layout.halocord.on(&GIF_MAKER) || !cx.state.can_attach() {
        return None;
    }
    Some(super::media_buttons::slot(
        cx,
        Icon::Gif,
        "Make a GIF from pictures",
        Some(port_media::message(Media::GifMake)),
    ))
}

/// Opens the picture picker.
pub fn pick() -> Task<Message> {
    Task::perform(
        async {
            let files = rfd::AsyncFileDialog::new()
                .set_title("Pick pictures for a GIF")
                .add_filter("Pictures", PICTURES)
                .pick_files()
                .await;
            files
                .map(|files| {
                    files
                        .into_iter()
                        .map(|file| file.path().to_owned())
                        .collect()
                })
                .unwrap_or_default()
        },
        |paths: Vec<PathBuf>| port_media::message(Media::GifPicked(paths)),
    )
}

/// Makes the GIF of `paths` as the settings say, off the window's thread.
pub fn make(app: &App, paths: Vec<PathBuf>) -> Task<Message> {
    let kept = &app.layout.halocord;
    let delay = kept.value(&GIF_MAKER, &GIF_MAKER.settings[0]);
    let width = kept.value(&GIF_MAKER, &GIF_MAKER.settings[1]);
    Task::perform(
        async move {
            tokio::task::spawn_blocking(move || build(&paths, delay, width))
                .await
                .unwrap_or_else(|_| Err("Making the GIF broke off.".to_owned()))
        },
        |made| port_media::message(Media::GifMade(made)),
    )
}

/// A GIF that loops, of the pictures at `paths`, `delay` milliseconds each,
/// at most `width` pixels wide, in a folder of its own. The first picture
/// sets the size; the others are fitted to it.
pub fn build(paths: &[PathBuf], delay: u32, width: u32) -> Result<PathBuf, String> {
    if paths.len() < 2 {
        return Err("Pick at least two pictures for a GIF.".to_owned());
    }
    let paths = &paths[..paths.len().min(MOST_FRAMES)];
    let first = open(&paths[0])?;
    let first_width = first.width();
    let width = first_width.min(width.max(16)).max(1);
    let height = (u64::from(first.height()) * u64::from(width) / u64::from(first_width))
        .clamp(1, 4096) as u32;
    drop(first);
    let folder = std::env::temp_dir().join("yapfast-gifs").join(
        SystemTime::now().duration_since(UNIX_EPOCH).map_or_else(
            |_| String::new(),
            |since| {
                // Two made in the same moment get folders of their own.
                static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                format!("{}-{made}", since.as_millis())
            },
        ),
    );
    std::fs::create_dir_all(&folder)
        .map_err(|error| format!("Couldn't make room for the GIF: {error}."))?;
    let path = folder.join("made.gif");
    let file =
        std::fs::File::create(&path).map_err(|error| format!("Couldn't save the GIF: {error}."))?;
    let mut encoder = GifEncoder::new_with_speed(std::io::BufWriter::new(file), 10);
    encoder
        .set_repeat(Repeat::Infinite)
        .map_err(|error| format!("Couldn't make the GIF: {error}."))?;
    for path in paths {
        let picture = open(path)?;
        let fitted = picture
            .resize_exact(width, height, FilterType::Triangle)
            .to_rgba8();
        let frame = Frame::from_parts(fitted, 0, 0, Delay::from_numer_denom_ms(delay.max(20), 1));
        encoder
            .encode_frame(frame)
            .map_err(|error| format!("Couldn't make the GIF: {error}."))?;
    }
    drop(encoder);
    Ok(path)
}

/// The picture at `path`, or why it can't be read.
fn open(path: &Path) -> Result<image::DynamicImage, String> {
    let name = path
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    ImageReader::open(path)
        .map_err(|_| format!("Couldn't open {name}."))?
        .with_guessed_format()
        .map_err(|_| format!("Couldn't read {name}."))?
        .decode()
        .map_err(|_| format!("{name} isn't a picture Yapfast can read."))
}

/// The made GIF came: put it in the message, or say why not.
pub fn made(app: &mut App, made: Result<PathBuf, String>) -> Task<Message> {
    match made {
        Ok(path) => {
            app.client.dispatch(Action::Stage(vec![path]));
            app.sync()
        }
        Err(words) => port_media::say(app, &words),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(folder: &Path, name: &str, width: u32, height: u32, shade: u8) -> PathBuf {
        let path = folder.join(name);
        image::RgbImage::from_pixel(width, height, image::Rgb([shade, 20, 200]))
            .save(&path)
            .unwrap();
        path
    }

    #[test]
    fn halocord_gif_maker_joins_pictures_into_a_looping_gif_of_the_first_size() {
        let folder = tempfile::tempdir().unwrap();
        let paths = vec![
            picture(folder.path(), "a.png", 64, 32, 10),
            picture(folder.path(), "b.png", 20, 20, 200),
        ];
        let made = build(&paths, 200, 32).unwrap();
        let bytes = std::fs::read(&made).unwrap();
        assert!(bytes.starts_with(b"GIF89a"));
        assert!(
            bytes.windows(11).any(|window| window == b"NETSCAPE2.0"),
            "it loops"
        );
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).unwrap();
        let frames = image::AnimationDecoder::into_frames(decoder)
            .collect_frames()
            .unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(
            (frames[1].buffer().width(), frames[1].buffer().height()),
            (32, 16),
            "the first picture sets the size, cut to the width asked"
        );
        let _ = std::fs::remove_dir_all(made.parent().unwrap());
    }

    #[test]
    fn halocord_gif_maker_wants_two_pictures_and_names_a_bad_one() {
        let folder = tempfile::tempdir().unwrap();
        let one = picture(folder.path(), "one.png", 8, 8, 1);
        assert!(build(std::slice::from_ref(&one), 100, 100).is_err());
        let bad = folder.path().join("bad.png");
        std::fs::write(&bad, b"not a picture").unwrap();
        let error = build(&[one, bad], 100, 100).unwrap_err();
        assert!(error.contains("bad.png"), "{error}");
    }
}
