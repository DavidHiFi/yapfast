//! No bullet points: a line a message starts with `- `, `* ` or `+ ` goes up
//! with its marker escaped, so Discord shows the dash instead of making a
//! list of it. Code blocks are left as typed.

use std::{
    borrow::Cow,
    sync::atomic::{AtomicBool, Ordering},
};

static ON: AtomicBool = AtomicBool::new(false);

/// Turns the plugin on or off.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// `text` with each list marker escaped, while the plugin is on.
pub fn wire(text: &str) -> Cow<'_, str> {
    if !ON.load(Ordering::Relaxed) {
        return Cow::Borrowed(text);
    }
    escaped(text)
}

fn escaped(text: &str) -> Cow<'_, str> {
    if !text.lines().any(is_bullet) {
        return Cow::Borrowed(text);
    }
    let mut fenced = false;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        lines.push(if !fenced && is_bullet(line) {
            let at = line.len() - line.trim_start().len();
            format!("{}\\{}", &line[..at], &line[at..])
        } else {
            line.to_owned()
        });
    }
    Cow::Owned(lines.join("\n"))
}

/// Whether Discord would make `line` a list item.
fn is_bullet(line: &str) -> bool {
    let line = line.trim_start();
    ["- ", "* ", "+ "]
        .iter()
        .any(|marker| line.starts_with(marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_each_marker_but_not_in_code() {
        assert_eq!(
            escaped("- one\n* two\n  + three"),
            "\\- one\n\\* two\n  \\+ three"
        );
        assert_eq!(escaped("a - b\n-no"), "a - b\n-no");
        assert_eq!(
            escaped("```\n- keep\n```\n- go"),
            "```\n- keep\n```\n\\- go"
        );
    }

    #[test]
    fn leaves_text_alone_while_off() {
        set(false);
        assert_eq!(wire("- one"), "- one");
    }
}
