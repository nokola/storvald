//! The style suffix a font key may carry: `"Angelina#bold"`. Needed so a
//! callout's bold/italic reach the renderer through the same `font=`
//! word every label already has — the app spells the key, the text
//! engine reads the suffix (`text::TextEngine`), and neither depends on
//! the other for it. A text engine decides what the style is made of:
//! `gogo-text` takes a variable font file's own bold and italic, and
//! draws them for any other face, the regular letters thickened and
//! skewed.

use std::sync::Arc;

pub const BOLD_SUFFIX: &str = "#bold";
pub const ITALIC_SUFFIX: &str = "#italic";
pub const BOLD_ITALIC_SUFFIX: &str = "#bold-italic";

/// A font key with its style spelled on the end; the bare key when
/// neither is asked for.
pub fn styled_key(key: &str, bold: bool, italic: bool) -> String {
    match (bold, italic) {
        (false, false) => key.to_string(),
        (true, false) => format!("{key}{BOLD_SUFFIX}"),
        (false, true) => format!("{key}{ITALIC_SUFFIX}"),
        (true, true) => format!("{key}{BOLD_ITALIC_SUFFIX}"),
    }
}

/// `styled_key` undone: the face key, bold, italic.
pub fn split_style(key: &str) -> (&str, bool, bool) {
    // Every style ending ends in `d` or `c`. A key that ends in another
    // letter, as a file's `.ttf` does, has none: told by one letter.
    if !matches!(key.as_bytes().last(), Some(b'd' | b'c')) {
        return (key, false, false);
    }
    if let Some(k) = key.strip_suffix(BOLD_ITALIC_SUFFIX) {
        (k, true, true)
    } else if let Some(k) = key.strip_suffix(BOLD_SUFFIX) {
        (k, true, false)
    } else if let Some(k) = key.strip_suffix(ITALIC_SUFFIX) {
        (k, false, true)
    } else {
        (key, false, false)
    }
}

/// The endings that say whose line ends a text takes (`lines_key`): a
/// bold look's, a bold and italic look's, a look's with neither.
pub const LINES_SUFFIXES: [(&str, bool, bool); 3] = [("#lines-bold", true, false), ("#lines-bold-italic", true, true), ("#lines-unstyled", false, false)];

/// A font key for a text drawn in the face `key` with the style `shown`
/// (bold, italic), its lines ended where they end in the same face with
/// the style `lines`. `"Title#lines-bold"`: regular letters, each line
/// ended where the bold text ends it.
///
/// Needed so a wrapped text that a `when` turns bold keeps every word on
/// its line: a font file's own bold is wider, and the bold text folds
/// sooner. The look rides the key, as a style does, so a measure and a
/// draw of the same node cannot break its lines two ways.
///
/// The lines ending sits before the style ending
/// (`"Title#lines-bold#italic"`): `split_style` reads the style off the
/// end as it does of any key, and what it hands back as the face is the
/// face with its lines ending. So a key with no lines ending pays
/// nothing for this, and what a text engine keeps by face it keeps by
/// lines too. `split_lines` takes the ending off.
pub fn lines_key(key: &str, shown: (bool, bool), lines: (bool, bool)) -> String {
    let ending: &str = LINES_SUFFIXES.iter().find(|(_, is_bold, is_italic)| (*is_bold, *is_italic) == lines).map_or("", |(ending, ..)| ending);
    styled_key(&format!("{key}{ending}"), shown.0, shown.1)
}

/// The face key `key`, which `split_style` took the style off, without
/// its lines ending (`lines_key`), and the (bold, italic) look whose
/// line ends the text takes; `None` for a key with no such ending.
#[cold]
#[inline(never)]
pub fn split_lines(key: &str) -> (&str, Option<(bool, bool)>) {
    for (ending, is_bold, is_italic) in LINES_SUFFIXES {
        if let Some(face) = key.strip_suffix(ending) {
            return (face, Some((is_bold, is_italic)));
        }
    }
    (key, None)
}

/// A font's key that a text engine holds a face under: what code
/// writes a node's font with (`Runtime::set_font`).
///
/// Needed so a mistyped key cannot reach a node: a text engine draws
/// a key it holds no face under in its first font and says nothing.
/// No text turns into a `FontKey` on its own; the engine's calls that
/// add or find a face hand one out (`gogo-text`'s `add_face`,
/// `add_system_face`, `face_key`).
///
/// The text sits behind a shared pointer: a clone copies no text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontKey(Arc<str>);

impl FontKey {
    /// The key of a face the calling text engine holds under `key`.
    ///
    /// Needed public because the engine is another crate (`gogo-text`,
    /// a host's own, a test's stand-in for one).
    ///
    /// WARNING: only a text engine calls this, and only for a key it
    /// has a face under. Page code that calls it with a text of its own
    /// is back to a bare string: a wrong key draws in the first font.
    pub fn of_face_in_engine(key: &str) -> FontKey {
        FontKey(Arc::from(key))
    }

    /// The key as text, a style ending included (`"Title#bold"`).
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// This face bold, italic, both or plain. A text engine takes the
    /// face's own bold and italic where its file has them, and draws
    /// them where it has not (the regular letters thickened and
    /// skewed). A style this key already carries is replaced.
    ///
    /// Returns this key when it carries that style already (no
    /// allocation), else a new key.
    pub fn styled(&self, is_bold: bool, is_italic: bool) -> FontKey {
        let (base, was_bold, was_italic): (&str, bool, bool) = split_style(&self.0);
        if (was_bold, was_italic) == (is_bold, is_italic) {
            return self.clone();
        }
        FontKey(Arc::from(styled_key(base, is_bold, is_italic)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_key_takes_a_style_and_swaps_it_for_another() {
        let plain: FontKey = FontKey::of_face_in_engine("res://x.ttf");
        assert_eq!(plain.styled(false, false), plain);
        let bold: FontKey = plain.styled(true, false);
        assert_eq!(bold.as_str(), "res://x.ttf#bold");
        assert_eq!(bold.styled(false, true).as_str(), "res://x.ttf#italic", "the bold ending went, the italic one came");
        assert_eq!(bold.styled(false, false), plain);
    }

    #[test]
    fn a_style_rides_the_key_and_comes_back_off() {
        assert_eq!(styled_key("A", false, false), "A");
        assert_eq!(styled_key("A", true, false), "A#bold");
        assert_eq!(styled_key("A", false, true), "A#italic");
        assert_eq!(styled_key("A", true, true), "A#bold-italic");
        for (b, i) in [(false, false), (true, false), (false, true), (true, true)] {
            assert_eq!(split_style(&styled_key("res://x.ttf", b, i)), ("res://x.ttf", b, i));
        }
    }

    #[test]
    fn a_lines_ending_sits_before_the_style_and_comes_off_the_face() {
        assert_eq!(lines_key("A", (false, false), (true, false)), "A#lines-bold");
        assert_eq!(lines_key("A", (false, true), (true, true)), "A#lines-bold-italic#italic");
        assert_eq!(lines_key("A", (true, true), (true, false)), "A#lines-bold#bold-italic");
        assert_eq!(lines_key("A", (false, true), (false, false)), "A#lines-unstyled#italic");
        // The style comes off as off any key; the face keeps its lines
        // ending until `split_lines` takes it.
        assert_eq!(split_style("res://x.ttf#lines-bold"), ("res://x.ttf#lines-bold", false, false));
        assert_eq!(split_style("res://x.ttf#lines-bold-italic#italic"), ("res://x.ttf#lines-bold-italic", false, true));
        assert_eq!(split_style("A#lines-bold#bold-italic"), ("A#lines-bold", true, true));
        assert_eq!(split_lines("res://x.ttf#lines-bold"), ("res://x.ttf", Some((true, false))));
        assert_eq!(split_lines("A#lines-unstyled"), ("A", Some((false, false))));
        assert_eq!(split_lines("A"), ("A", None));
    }
}
