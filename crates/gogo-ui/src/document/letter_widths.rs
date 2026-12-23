//! How wide a line is, told from its letters alone.
//!
//! Needed for the scroll bar of a text whose lines do not fold: it is as long
//! as the widest line, and laying out each line of a megabyte to find that one
//! takes a second.

use super::UNFOLDED_WIDTH;
use crate::field::CaretPlaces;
use crate::layout::TextMeasure;
use crate::units::Epx;

/// How many digits wide a tab is taken for.
const TAB_DIGITS: f32 = 4.0;

/// The first and the last letter of ASCII that shows.
const ASCII_SHOWN: (u8, u8) = (b' ', b'~');

/// How wide each letter of a font is at one size, by the first byte of the
/// letter. ASCII is measured. A letter of the scripts whose letters are as wide
/// as they are high counts as two digits, any other as one.
#[derive(Clone, Debug)]
pub(super) struct LetterWidths {
    of_byte: Box<[Epx; 256]>,
}

impl LetterWidths {
    /// The widths of `font` at `size`.
    ///
    /// All of ASCII is measured as one text: measured one by one, 95 letters
    /// take as long as 95 lines.
    pub(super) fn measured(text: &dyn TextMeasure, size: Epx, font: Option<&str>) -> LetterWidths {
        let ascii: String = (ASCII_SHOWN.0..=ASCII_SHOWN.1).map(char::from).collect();
        let mut places: CaretPlaces = CaretPlaces::default();
        text.caret_places(&ascii, size, UNFOLDED_WIDTH, font, &mut places);
        let mut of_byte: Box<[Epx; 256]> = Box::new([Epx::ZERO; 256]);
        for (byte, letter) in (ASCII_SHOWN.0..=ASCII_SHOWN.1).zip(places.places.windows(2)) {
            of_byte[byte as usize] = letter[1].x - letter[0].x;
        }
        let digit: Epx = of_byte[b'0' as usize];
        of_byte[b'\t' as usize] = digit * TAB_DIGITS;
        // 0x80 to 0xBF are the later bytes of a letter: they add nothing.
        of_byte[0xC0..=0xE2].fill(digit);
        of_byte[0xE3..=0xED].fill(digit * 2.0);
        of_byte[0xEE..=0xEF].fill(digit);
        of_byte[0xF0..].fill(digit * 2.0);
        LetterWidths { of_byte }
    }

    /// How wide a line of the letters `line`, in UTF-8, is. As good as laid out for
    /// ASCII: off by what the font moves two letters towards each other.
    ///
    /// Four sums, as one would wait at each letter for the letter before it. Needed
    /// because opening a text asks for all its lines.
    pub(super) fn of(&self, line: &[u8]) -> Epx {
        let (fours, rest): (&[[u8; 4]], &[u8]) = line.as_chunks();
        let mut sums: [Epx; 4] = [Epx::ZERO; 4];
        for four in fours {
            for (sum, byte) in sums.iter_mut().zip(four) {
                *sum += self.of_byte[*byte as usize];
            }
        }
        sums.into_iter().chain(rest.iter().map(|byte| self.of_byte[*byte as usize])).fold(Epx::ZERO, |sum, width| sum + width)
    }

    /// How wide a digit is.
    pub(super) fn digit(&self) -> Epx {
        self.of_byte[b'0' as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::FixedAdvance;

    /// Red when a letter of many bytes counts more than once, or a tab as one.
    #[test]
    fn a_line_is_as_wide_as_its_letters() {
        let widths: LetterWidths = LetterWidths::measured(&FixedAdvance, Epx(20.0), None);
        let digit: Epx = widths.digit();
        assert!(digit > Epx::ZERO);
        for (line, digits) in [("", 0.0), ("a line", 6.0), ("\tx", 5.0), ("é", 1.0), ("漢字", 4.0), ("🙂", 2.0)] {
            assert!((widths.of(line.as_bytes()) - digit * digits).0.abs() < 0.01, "{line:?}: {:?} of {digit:?}", widths.of(line.as_bytes()));
        }
    }
}
