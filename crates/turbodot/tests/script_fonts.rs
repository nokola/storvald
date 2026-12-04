//! The font a translation needs beyond the page fonts
//! (`script_fonts`): which languages load a face, and the desktop's scan
//! of the OS fonts.
//!
//! These tests read Roboto from `assets/Fonts` at the top of the
//! repository, so they live here, apart from the module: a crate's
//! package carries no `assets/`.

use gogo_text::TextEngine;
use turbodot::script_fonts::{script_font_files, ScriptFont, ScriptFonts};

fn roboto() -> TextEngine {
    let bytes: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("font");
    TextEngine::new(&[("assets/Fonts/Roboto Regular.ttf", bytes)])
}

/// The gate: a Latin, Cyrillic or Greek id maps to nothing, so
/// `en`/`es`/`ru` load no file and run no scan.
#[test]
fn page_fonts_cover_latin_cyrillic_greek() {
    for id in ["en", "es", "ru", "uk", "el", "bg", "pt-br", "vi", "tr", "en-pirate", "eng-ina"] {
        assert_eq!(script_font_files(id), None, "{id}");
    }
    let mut e = roboto();
    assert_eq!(ScriptFonts::default().load(&mut e, "es", true), ScriptFont::Covered);
    assert!(!e.has_glyph('س'), "nothing joined the database");
}

/// Every script id with a row maps, any case, with or without a country.
#[test]
fn script_ids_map_case_and_country_insensitively() {
    assert_eq!(script_font_files("ar"), script_font_files("AR"));
    assert_eq!(script_font_files("fa-IR"), script_font_files("fa"));
    assert_eq!(script_font_files("zh-hant"), script_font_files("ja"));
    for id in ["ar", "ur", "hi", "bn-IN", "ta-in", "th", "kh-ang", "ka-GE", "ko", "zh"] {
        assert!(script_font_files(id).is_some(), "{id}");
    }
}

/// The desktop arm: an Arabic id runs the OS scan and the glyphs are
/// there after it (Windows ships Arabic in Arial / Segoe UI).
#[test]
#[ignore = "needs an OS font with Arabic letters: run with --include-ignored on Windows"]
fn a_script_id_scans_the_os_fonts_on_the_desktop() {
    let mut e = roboto();
    let mut fonts = ScriptFonts::default();
    assert!(!e.has_glyph('س'));
    assert_eq!(fonts.load(&mut e, "ar", false), ScriptFont::Missing, "no known file on the desktop and no scan allowed");
    assert!(!e.has_glyph('س'));
    match fonts.load(&mut e, "ar", true) {
        ScriptFont::Scan(families) => assert!(families > 0, "the scan found families"),
        other => panic!("the desktop has no known file: {other:?}"),
    }
    assert!(e.has_glyph('س'), "an Arabic glyph after the scan");
    assert_eq!(fonts.load(&mut e, "ur", true), ScriptFont::AlreadyLoaded, "Urdu shares the Arabic script: nothing again");
}
