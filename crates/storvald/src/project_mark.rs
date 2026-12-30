//! The mark on a project's tab in the title bar: the first letter of its
//! name, on a plate in a color of its own.
//!
//! Needed because projects' tabs are words alone otherwise: a person who has
//! five open finds one by its color before its name is read.

use turbodot::gogo::Color_Straight_Srgb_4xU8_RGBA;

/// The plates' colors. White is read on each (a contrast of 4 to 1 or
/// more), and none is the orange of what Claude says.
const PLATES: [u32; 12] = [0xC2553F, 0xB3672E, 0x96791C, 0x6A8A2C, 0x3A8D4A, 0x22897A, 0x2A83A6, 0x3F72C8, 0x6560D0, 0x8A55C4, 0xAE4A9C, 0xC04870];

/// The first letter or digit of `name`, large: "S" for "storvald". Of a name
/// with none, its first sign.
pub fn letter_of(name: &str) -> String {
    let first: Option<char> = name.chars().find(|letter| letter.is_alphanumeric()).or_else(|| name.chars().next());
    first.map(|letter| letter.to_uppercase().to_string()).unwrap_or_default()
}

/// The plate's color of the project `name`: the same at each start and on
/// each PC, and however its letters are written.
///
/// Gotcha: two projects can have one color. There are 12.
pub fn color_of(name: &str) -> Color_Straight_Srgb_4xU8_RGBA {
    // FNV-1a. The standard library's hashes may change with its version.
    let hash: u32 = name.to_lowercase().bytes().fold(0x811C_9DC5, |hash: u32, byte| (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193));
    Color_Straight_Srgb_4xU8_RGBA::opaque(PLATES[(hash ^ (hash >> 13)) as usize % PLATES.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a tab shows a small letter, a dot, or nothing.
    #[test]
    fn a_project_has_the_first_letter_of_its_name() {
        assert_eq!(["storvald", "Moon Lander", ".dotfiles", "2048", "\u{e9}toile", "--", ""].map(letter_of), ["S", "M", "D", "2", "\u{c9}", "-", ""]);
    }

    /// Red when a project's color changes with a new version of Storvald, or
    /// when most projects have one color.
    #[test]
    fn a_project_keeps_its_color() {
        assert_eq!(["Storvald", "Scribefu", "Makepad"].map(color_of), [PLATES[4], PLATES[11], PLATES[2]].map(Color_Straight_Srgb_4xU8_RGBA::opaque));
        assert_eq!(color_of("storvald"), color_of("Storvald"));
        let colors: Vec<_> = (0..200).map(|at| color_of(&format!("project {at}"))).collect();
        for plate in PLATES.map(Color_Straight_Srgb_4xU8_RGBA::opaque) {
            let count: usize = colors.iter().filter(|color| **color == plate).count();
            assert!((5..=35).contains(&count), "{plate:?} is the color of {count} of 200");
        }
    }
}
