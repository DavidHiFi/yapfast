//! Better formatting: a word written between a pair of marks goes out in
//! another style of letters, which Discord's own formatting has no way to
//! make. `^^small^^` is superscript, `%%small%%` small capitals, `##wide##`
//! fullwidth, `&&flip&&` upside down, `==mixed==` alternating capitals,
//! `++leet++` leet speak, `$$thick$$` thick strokes, `--first--` a capital
//! on each word, `>>loud>>` upper case and `<<quiet<<` lower case. A
//! backslash in front of a pair keeps it as written, and anything inside
//! backticks is left alone.

use std::{
    borrow::Cow,
    sync::atomic::{AtomicBool, Ordering},
};

static ON: AtomicBool = AtomicBool::new(false);

/// Turns the plugin on or off.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The letters the styles below replace, in their order.
const PLAIN: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}";
const SUPERSCRIPT: &str = " !\"#$%&'⁽⁾*⁺,⁻./⁰¹²³⁴⁵⁶⁷⁸⁹:;<⁼>?@ᴬᴮᶜᴰᴱᶠᴳᴴᴵᴶᴷᴸᴹᴺᴼᴾQᴿˢᵀᵁᵛᵂˣʸᶻ[\\]^_`ᵃᵇᶜᵈᵉᶠᵍʰĩʲᵏˡᵐⁿᵒᵖᑫʳˢᵗᵘᵛʷˣʸᶻ{|}";
const SMALL_CAPS: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ᴀʙᴄᴅᴇғɢʜɪᴊᴋʟᴍɴᴏᴘǫʀsᴛᴜᴠᴡxʏᴢ[\\]^_`ᴀʙᴄᴅᴇғɢʜɪᴊᴋʟᴍɴᴏᴘǫʀsᴛᴜᴠᴡxʏᴢ{|}";
const FULLWIDTH: &str = "　！＂＃＄％＆＇（）＊＋，－．／０１２３４５６７８９：；＜＝＞？＠ＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ［＼］＾＿｀ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ｛｜｝";
const UPSIDE_DOWN: &str = " ¡\"#$%℘,)(*+'-˙/0ƖᄅƐㄣϛ9ㄥ86:;>=<¿@∀qƆpƎℲפHIſʞ˥WNOԀQɹS┴∩ΛMXλZ]\\[^‾,ɐqɔpǝɟƃɥᴉɾʞlɯuodbɹsʇnʌʍxʎz}|{";
const LEET: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@48CD3FG#IJK1MN0PQЯ57UVWXY2[\\]^_`48cd3fg#ijk1mn0pqЯ57uvwxy2{|}";
const THICK: &str = "　!\"#$%&'()*+,-./0123456789:;<=>?@卂乃匚刀乇下厶卄工丁长乚从ん口尸㔿尺丂丅凵リ山乂丫乙[\\]^_`卂乃匚刀乇下厶卄工丁长乚从ん口尸㔿尺丂丅凵リ山乂丫乙{|}";

/// A style's marks and what it makes of the words between them.
type Wrapper = (&'static str, fn(&str) -> String);

/// The marks and what each makes of the words between them.
const WRAPPERS: [Wrapper; 10] = [
    ("^^", superscript),
    ("%%", small_caps),
    ("##", fullwidth),
    ("&&", upside_down),
    ("==", varied),
    ("++", leet),
    ("$$", thick),
    ("--", first_caps),
    (">>", upper),
    ("<<", lower),
];

/// `text` with each word between a pair of marks restyled, while the plugin
/// is on.
pub fn wire(text: &str) -> Cow<'_, str> {
    if !ON.load(Ordering::Relaxed) {
        return Cow::Borrowed(text);
    }
    let restyled = restyle(text);
    if restyled == text {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(restyled)
    }
}

fn restyle(text: &str) -> String {
    let mut done = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        if first == '`' {
            let ticks = rest.len() - rest.trim_start_matches('`').len();
            let fence = &rest[..ticks];
            // A code span or block ends at the same run of backticks; one
            // with no end is plain text.
            let Some(end) = rest[ticks..].find(fence).map(|at| ticks + at + ticks) else {
                done.push_str(rest);
                break;
            };
            done.push_str(&rest[..end]);
            rest = &rest[end..];
        } else if first == '\\'
            && let Some((marks, _)) = WRAPPERS
                .iter()
                .find(|(marks, _)| rest[1..].starts_with(marks))
        {
            done.push_str(marks);
            rest = &rest[1 + marks.len()..];
        } else if let Some((marks, style)) =
            WRAPPERS.iter().find(|(marks, _)| rest.starts_with(marks))
            && let Some(inner) = between(&rest[marks.len()..], marks)
        {
            done.push_str(&style(inner));
            rest = &rest[marks.len() + inner.len() + marks.len()..];
        } else {
            done.push(first);
            rest = &rest[first.len_utf8()..];
        }
    }
    done
}

/// The words before the next `marks` on the same line, when there are some.
fn between<'a>(after: &'a str, marks: &str) -> Option<&'a str> {
    let line = after.find('\n').map_or(after, |end| &after[..end]);
    let inner = &line[..line.find(marks)?];
    (!inner.is_empty()).then_some(inner)
}

/// Each letter `style` has a stand-in for becomes it; the rest stay.
fn restyle_letters(style: &str, text: &str) -> String {
    let stand_ins: Vec<char> = style.chars().collect();
    text.chars()
        .map(|letter| {
            PLAIN
                .chars()
                .position(|plain| plain == letter)
                .and_then(|at| stand_ins.get(at).copied())
                .unwrap_or(letter)
        })
        .collect()
}

fn superscript(text: &str) -> String {
    restyle_letters(SUPERSCRIPT, text)
}

fn small_caps(text: &str) -> String {
    restyle_letters(SMALL_CAPS, text)
}

fn fullwidth(text: &str) -> String {
    restyle_letters(FULLWIDTH, text)
}

fn upside_down(text: &str) -> String {
    restyle_letters(UPSIDE_DOWN, text).chars().rev().collect()
}

fn varied(text: &str) -> String {
    text.chars()
        .enumerate()
        .flat_map(|(at, letter)| -> Vec<char> {
            if at % 2 == 0 {
                letter.to_uppercase().collect()
            } else {
                letter.to_lowercase().collect()
            }
        })
        .collect()
}

fn leet(text: &str) -> String {
    restyle_letters(LEET, text)
}

fn thick(text: &str) -> String {
    restyle_letters(THICK, text)
}

fn first_caps(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut letters = word.chars();
            match letters.next() {
                Some(first) => first.to_uppercase().chain(letters).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

fn lower(text: &str) -> String {
    text.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_lines_up_with_the_plain_letters() {
        let plain = PLAIN.chars().count();
        for (name, style) in [
            ("superscript", SUPERSCRIPT),
            ("small caps", SMALL_CAPS),
            ("fullwidth", FULLWIDTH),
            ("upside down", UPSIDE_DOWN),
            ("leet", LEET),
            ("thick", THICK),
        ] {
            assert_eq!(style.chars().count(), plain, "{name}");
        }
    }

    #[test]
    fn each_pair_of_marks_restyles_what_is_between() {
        assert_eq!(restyle("a ^^2^^ b"), "a ² b");
        assert_eq!(restyle("%%abc%%"), "ᴀʙᴄ");
        assert_eq!(restyle("##Hi##"), "Ｈｉ");
        assert_eq!(restyle("&&abc&&"), "ɔqɐ");
        assert_eq!(restyle("==hello=="), "HeLlO");
        assert_eq!(restyle("++leet++"), "1337");
        assert_eq!(restyle("$$ab$$"), "卂乃");
        assert_eq!(restyle("--the big dog--"), "The Big Dog");
        assert_eq!(restyle(">>loud>>"), "LOUD");
        assert_eq!(restyle("<<QUIET<<"), "quiet");
    }

    #[test]
    fn code_escapes_and_unfinished_marks_stay_as_written() {
        assert_eq!(restyle("`^^x^^` and ^^x^^"), "`^^x^^` and ˣ");
        assert_eq!(restyle("```\n>>x>>\n```"), "```\n>>x>>\n```");
        assert_eq!(restyle("\\^^x^^"), "^^x^^");
        assert_eq!(restyle("^^no end"), "^^no end");
        assert_eq!(restyle("^^across\nlines^^"), "^^across\nlines^^");
        assert_eq!(restyle("^^^^"), "^^^^");
        assert_eq!(restyle("a ``` b"), "a ``` b");
        assert_eq!(restyle("`>>unclosed>>"), "`>>unclosed>>");
    }

    #[test]
    fn nothing_changes_while_off() {
        set(false);
        assert_eq!(wire("^^x^^"), "^^x^^");
    }
}
