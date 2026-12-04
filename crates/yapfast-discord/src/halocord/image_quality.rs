//! HaloCord's Fix images quality: how big a picture in chat or in the viewer
//! is asked for from Discord's media proxy. Off, Yapfast asks for the
//! official client's size. On, a picture in chat comes at up to 2000 by 1200
//! pixels' worth of area (its shape kept), or in full with `Original`, and
//! the viewer always gets the original. [`scale`] is what `scaled_url`
//! asks. `docs/halocord.md` lists the hook.

use crate::message::{PREVIEW_WIDTH, VIEW_WIDTH};

/// How pictures are fetched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// Yapfast's own sizes.
    #[default]
    Off,
    /// Chat pictures within 2000 by 1200 pixels' worth of area; the viewer
    /// gets the original.
    Sharp,
    /// Chat pictures and the viewer both get the original.
    Original,
}

impl Quality {
    fn number(self) -> u8 {
        match self {
            Quality::Off => 0,
            Quality::Sharp => 1,
            Quality::Original => 2,
        }
    }

    fn from_number(number: u8) -> Self {
        match number {
            1 => Quality::Sharp,
            2 => Quality::Original,
            _ => Quality::Off,
        }
    }
}

#[cfg(not(test))]
static QUALITY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
thread_local! {
    static QUALITY: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Fix images quality: sets how pictures are fetched.
pub fn set_image_quality(quality: Quality) {
    #[cfg(not(test))]
    QUALITY.store(quality.number(), std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    QUALITY.with(|cell| cell.set(quality.number()));
}

/// How pictures are fetched now.
pub fn image_quality() -> Quality {
    #[cfg(not(test))]
    return Quality::from_number(QUALITY.load(std::sync::atomic::Ordering::Relaxed));
    #[cfg(test)]
    QUALITY.with(|cell| Quality::from_number(cell.get()))
}

/// The scale (at most 1) a `width` by `height` picture asked for within
/// `max_width` is fetched at instead of Yapfast's own, or none while Fix
/// images quality is off or the ask is a small thumbnail.
pub(crate) fn scale(width: u64, height: u64, max_width: u64) -> Option<f64> {
    let quality = image_quality();
    if quality == Quality::Off || max_width < PREVIEW_WIDTH {
        return None;
    }
    // The viewer, always the original.
    if max_width >= VIEW_WIDTH || quality == Quality::Original {
        return Some(1.0);
    }
    let pixels = (width * height) as f64;
    let limit = 2000.0 * 1200.0;
    Some(if pixels <= limit {
        1.0
    } else {
        (limit / pixels).sqrt()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{PREVIEW_HEIGHT, VIEW_HEIGHT, scaled_url};
    use serde_json::json;

    fn url(width: u64, height: u64, max: (u64, u64)) -> String {
        scaled_url(
            &json!({"proxy_url": "https://media.discordapp.net/attachments/1/2/a.png",
                "width": width, "height": height, "content_type": "image/png"}),
            max.0,
            max.1,
            false,
        )
        .unwrap()
    }

    #[test]
    fn a_picture_is_fetched_as_sharp_as_the_setting_says() {
        let chat = (PREVIEW_WIDTH, PREVIEW_HEIGHT);
        let view = (VIEW_WIDTH, VIEW_HEIGHT);
        // Off: the official client's sizes.
        set_image_quality(Quality::Off);
        assert!(url(4000, 3000, chat).ends_with("width=533&height=400"));
        // Sharp: 2000 by 1200 pixels' worth of area, shape kept, the viewer in full.
        set_image_quality(Quality::Sharp);
        assert!(url(1600, 900, chat).ends_with("width=1600&height=900"));
        assert!(url(4000, 3000, chat).ends_with("width=1789&height=1342"));
        assert!(url(4000, 3000, view).ends_with("width=4000&height=3000"));
        // Original: chat in full too.
        set_image_quality(Quality::Original);
        assert!(url(4000, 3000, chat).ends_with("width=4000&height=3000"));
        // Small thumbnails stay small.
        assert!(url(4000, 2000, (150, 150)).ends_with("width=150&height=75"));
        set_image_quality(Quality::Off);
    }
}
