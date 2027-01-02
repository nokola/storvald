//! The style suffix a font key may carry: `"Angelina#bold"`. Needed so a
//! callout's bold/italic reach the renderer through the same `font=`
//! word every label already has — the app spells the key, the text
//! engine reads the suffix (`text::TextEngine`), and neither depends on
//! the other for it. A text engine decides what the style is made of:
//! `gogo-text` takes a variable font file's own bold and italic, and
//! draws them for any other face, the regular letters thickened and
//! skewed.

use std::sync::Arc;

/// How heavy a font's letters are, as font files and CSS count it:
/// 100 the thinnest, 400 regular, 700 bold, 900 the heaviest.
///
/// Needed as a type of its own so a weight is not read as a size or an
/// opacity, and so the names a file writes (`font_weight=light`) and the
/// numbers a font file holds are one thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FontWeight(pub u16);

impl FontWeight {
    pub const THIN: FontWeight = FontWeight(100);
    pub const EXTRA_LIGHT: FontWeight = FontWeight(200);
    pub const LIGHT: FontWeight = FontWeight(300);
    pub const REGULAR: FontWeight = FontWeight(400);
    pub const MEDIUM: FontWeight = FontWeight(500);
    pub const SEMIBOLD: FontWeight = FontWeight(600);
    pub const BOLD: FontWeight = FontWeight(700);
    pub const EXTRA_BOLD: FontWeight = FontWeight(800);
    pub const BLACK: FontWeight = FontWeight(900);

    /// Each weight that has a name, with the word `font_weight=` and a
    /// row of a `font_family` take for it.
    pub const NAMES: [(&'static str, FontWeight); 9] = [("thin", FontWeight::THIN), ("extra_light", FontWeight::EXTRA_LIGHT), ("light", FontWeight::LIGHT), ("regular", FontWeight::REGULAR), ("medium", FontWeight::MEDIUM), ("semibold", FontWeight::SEMIBOLD), ("bold", FontWeight::BOLD), ("extra_bold", FontWeight::EXTRA_BOLD), ("black", FontWeight::BLACK)];

    /// The numbers `font_weight=` takes.
    pub const NUMBERS: std::ops::RangeInclusive<u16> = 1..=1000;

    /// The weight a name stands for.
    pub fn from_word(word: &str) -> Option<FontWeight> {
        FontWeight::NAMES.iter().find(|(name, _)| *name == word).map(|(_, weight)| *weight)
    }

    /// The weight a number of a file or of code stands for; `None`
    /// outside `NUMBERS`, or for a number with a fraction.
    pub fn from_number(number: f32) -> Option<FontWeight> {
        (number.fract() == 0.0 && number >= f32::from(*FontWeight::NUMBERS.start()) && number <= f32::from(*FontWeight::NUMBERS.end())).then_some(FontWeight(number as u16))
    }

    /// True from 600 up: a text asked this heavy is drawn thicker in a
    /// font that has no such letters.
    pub fn is_heavy(self) -> bool {
        self >= FontWeight::SEMIBOLD
    }

    /// Of the weights `have`, the one a text asked `self` takes, as CSS
    /// picks it: the same weight; else, for 400 to 500, the nearest up
    /// to 500, then the nearest lighter, then the nearest heavier; for
    /// under 400 the nearest lighter, then the nearest heavier; for
    /// over 500 the nearest heavier, then the nearest lighter.
    ///
    /// Returns `None` when `have` is empty.
    pub fn nearest_of(self, have: impl Iterator<Item = FontWeight> + Clone) -> Option<FontWeight> {
        let lighter = || have.clone().filter(|weight| *weight <= self).max();
        let heavier = || have.clone().filter(|weight| *weight >= self).min();
        if (FontWeight::REGULAR..=FontWeight::MEDIUM).contains(&self) {
            return have.clone().filter(|weight| (self..=FontWeight::MEDIUM).contains(weight)).min().or_else(lighter).or_else(heavier);
        }
        if self < FontWeight::REGULAR { lighter().or_else(heavier) } else { heavier().or_else(lighter) }
    }
}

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

/// Stands between a face and the one whose line ends its text takes, in a key
/// of two faces (`lines_key_in`).
const LINES_IN: &str = "#lines-in:";

/// `lines_key` for lines ended as they end in another face, `lines_face`, with
/// the style `lines`:
/// `"res://Regular.ttf#lines-in:res://Bold.ttf#lines-unstyled"`.
///
/// Needed for a `font_family`: its bold is another file, and a wrapped text
/// that a `when` turns bold keeps every word on its line only when the regular
/// letters end their lines where that file's do.
pub fn lines_key_in(key: &str, shown: (bool, bool), lines_face: &str, lines: (bool, bool)) -> String {
    lines_key(&format!("{key}{LINES_IN}{lines_face}"), shown, lines)
}

/// The look whose line ends a text takes, as its font key says
/// (`split_lines`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinesOf<'k> {
    /// The face key: the text's own, or another file of its family.
    pub face: &'k str,
    pub is_bold: bool,
    pub is_italic: bool,
}

/// The face key `key`, which `split_style` took the style off, without
/// its lines ending (`lines_key`, `lines_key_in`), and the look whose
/// line ends the text takes; `None` for a key with no such ending.
#[cold]
#[inline(never)]
pub fn split_lines(key: &str) -> (&str, Option<LinesOf<'_>>) {
    for (ending, is_bold, is_italic) in LINES_SUFFIXES {
        if let Some(key) = key.strip_suffix(ending) {
            let (own, face): (&str, &str) = key.split_once(LINES_IN).unwrap_or((key, key));
            return (own, Some(LinesOf { face, is_bold, is_italic }));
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

/// The files of a font family for a text's bold, italic, and bold italic
/// words (`Page::font_look` picks them, for the weight and slant of the
/// text around those words).
///
/// Needed because a format says "bold" and no file: a text engine alone
/// would draw the text's own letters thicker, and the family's bold file
/// would never be used. A rich text carries them beside its formats
/// (`RichStr::font_look`), which stay as the text's writer made them: in
/// another family, or another weight of the box, the same text needs no
/// second read.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StyledFiles {
    pub(crate) bold: StyledFile,
    pub(crate) italic: StyledFile,
    pub(crate) bold_italic: StyledFile,
}

/// One file of `StyledFiles`, and what is left for the text engine to draw:
/// a family with no italic file leans its upright one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StyledFile {
    pub(crate) file: Option<FontKey>,
    pub(crate) is_bold: bool,
    pub(crate) is_italic: bool,
}

impl StyledFiles {
    /// Whether two texts' files are one: compared by where they are kept, as
    /// each is made once (`Runtime::styled_files_of`).
    pub(crate) fn are_same(one: Option<&Arc<StyledFiles>>, other: Option<&Arc<StyledFiles>>) -> bool {
        match (one, other) {
            (None, None) => true,
            (Some(one), Some(other)) => Arc::ptr_eq(one, other),
            _ => false,
        }
    }

    /// The family's file for a look, and what is left for the text engine to
    /// draw: (the file, bold, italic), as `Page::font_look` answers.
    ///
    /// Returns `None` for a word neither bold nor italic: it is in the
    /// text's own font.
    pub(crate) fn font_look(&self, is_bold: bool, is_italic: bool) -> Option<(Option<&FontKey>, bool, bool)> {
        let look: &StyledFile = match (is_bold, is_italic) {
            (false, false) => return None,
            (true, false) => &self.bold,
            (false, true) => &self.italic,
            (true, true) => &self.bold_italic,
        };
        Some((look.file.as_ref(), look.is_bold, look.is_italic))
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
        assert_eq!(split_lines("res://x.ttf#lines-bold"), ("res://x.ttf", Some(LinesOf { face: "res://x.ttf", is_bold: true, is_italic: false })));
        assert_eq!(split_lines("A#lines-unstyled"), ("A", Some(LinesOf { face: "A", is_bold: false, is_italic: false })));
        assert_eq!(split_lines("A"), ("A", None));
    }

    #[test]
    fn a_key_says_the_other_face_its_lines_end_in() {
        for (shown, lines) in [((false, false), (false, false)), ((false, true), (true, false)), ((true, true), (true, true))] {
            let key: String = lines_key_in("res://a.ttf", shown, "res://b.ttf", lines);
            let (face_key, is_bold, is_italic) = split_style(&key);
            assert_eq!((is_bold, is_italic), shown, "{key}");
            assert_eq!(split_lines(face_key), ("res://a.ttf", Some(LinesOf { face: "res://b.ttf", is_bold: lines.0, is_italic: lines.1 })), "{key}");
        }
    }
}
