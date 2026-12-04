//! The font a translation needs beyond the page fonts. The table assumes
//! page fonts that cover Latin, Cyrillic and Greek (Roboto does), so `es`
//! and `ru` shape as they are; an Arabic, Hebrew, Indic, Thai, Khmer,
//! Georgian or CJK translation needs a face from the OS or every label is
//! a row of boxes (seen 2026-09-13: an Arabic translation showed boxes
//! until an OS font scan ran).
//! Two arms, both gated on the language id so `en`/`es`/`ru` load
//! nothing and cost what they cost before this module existed: the
//! phone's known Noto file for the script (one mmap), else the whole OS
//! font scan (`TextEngine::load_system_fonts`, hundreds of ms — the
//! desktop's only arm, and the phone's when a vendor ROM renamed the
//! file; a caller can forbid that scan on a phone, see
//! `ScriptFonts::load`). The gate is the id, never a glyph probe: a probe
//! would shape every translation's strings on every boot.

use std::path::Path;

use gogo_text::TextEngine;

/// Android's font folder; every build keeps its Noto faces here.
const ANDROID_FONTS_DIR: &str = "/system/fonts";

const ARABIC: &[&str] = &["NotoNaskhArabicUI-Regular.ttf", "NotoNaskhArabic-Regular.ttf", "NotoSansArabicUI-Regular.ttf", "NotoSansArabic-Regular.ttf"];
const KHMER: &[&str] = &["NotoSansKhmerUI-Regular.ttf", "NotoSansKhmer-Regular.ttf", "NotoSansKhmer-VF.ttf"];
const CJK: &[&str] = &["NotoSansCJK-Regular.ttc", "NotoSerifCJK-Regular.ttc", "NotoSansSC-Regular.otf", "NotoSansJP-Regular.otf", "NotoSansKR-Regular.otf"];

/// (bare language, the Android files that carry its script; the first
/// that exists wins). AOSP's UI face first, the plain and variable-font
/// spellings after. A language absent here is one the page fonts cover.
/// A NEW translation in a script Roboto lacks needs a row here, or it
/// boots to tofu on the phone.
const SCRIPT_FONTS: &[(&str, &[&str])] = &[
    ("ar", ARABIC),
    ("fa", ARABIC),
    ("ur", ARABIC),
    ("he", &["NotoSansHebrew-Regular.ttf", "NotoSansHebrew-VF.ttf"]),
    ("hi", &["NotoSansDevanagariUI-Regular.ttf", "NotoSansDevanagari-Regular.ttf", "NotoSansDevanagari-VF.ttf"]),
    ("bn", &["NotoSansBengaliUI-Regular.ttf", "NotoSansBengali-Regular.ttf", "NotoSansBengali-VF.ttf"]),
    ("ta", &["NotoSansTamilUI-Regular.ttf", "NotoSansTamil-Regular.ttf", "NotoSansTamil-VF.ttf"]),
    ("th", &["NotoSansThaiUI-Regular.ttf", "NotoSansThai-Regular.ttf"]),
    ("kh", KHMER),
    ("km", KHMER),
    ("ka", &["NotoSansGeorgian-Regular.ttf", "NotoSansGeorgian-VF.ttf"]),
    ("ja", CJK),
    ("ko", CJK),
    ("zh", CJK),
];

/// The Android files for `id`'s script; None when the page fonts cover
/// it (`en`, `es`, `ru`, `pt-BR`, `en-pirate`…). `id` as the translation
/// file names it, any case, the country dropped: `fa-IR` → `fa`,
/// `zh-hant` → `zh`.
pub fn script_font_files(id: &str) -> Option<&'static [&'static str]> {
    let lower: String = id.to_ascii_lowercase();
    let bare: &str = lower.split('-').next().unwrap_or(&lower);
    SCRIPT_FONTS.iter().find(|(lang, _)| *lang == bare).map(|(_, files)| *files)
}

/// What `load_script_font` did, for the boot log.
#[derive(Debug, PartialEq)]
pub enum ScriptFont {
    /// The page fonts cover the script: nothing loaded.
    Covered,
    /// This one OS file joined as a fallback face.
    File(String),
    /// No known file (the desktop, or a ROM without it): the whole OS
    /// scan ran; the family count it found.
    Scan(usize),
    /// The script got its face earlier in this run: nothing loaded.
    AlreadyLoaded,
    /// No known file and the scan was not allowed: the script shows boxes.
    Missing,
}

/// The scripts that already have a face in the text engine. Needed
/// because a script can be asked for again — a language switch back and
/// forth, a list of languages after the start's language — and loading the
/// same file twice would put duplicate faces in the engine.
#[derive(Default)]
pub struct ScriptFonts {
    /// Each loaded script by the first name of its file list (unique per
    /// script: the CJK list serves ja, ko and zh).
    loaded: Vec<&'static str>,
}

impl ScriptFonts {
    /// Loads what `id` needs into `text`: nothing for a language the page
    /// fonts cover or a script loaded before; on Android the first known
    /// file that exists; else the whole OS scan when `may_scan` (hundreds
    /// of ms on a phone), else nothing (`Missing` — boxes). Call BEFORE the
    /// strings that need it lay out, so their first layout has the glyphs.
    pub fn load(&mut self, text: &mut TextEngine, id: &str, may_scan: bool) -> ScriptFont {
        let Some(files) = script_font_files(id) else {
            return ScriptFont::Covered;
        };
        let key: &'static str = files[0];
        if self.loaded.contains(&key) {
            return ScriptFont::AlreadyLoaded;
        }
        if cfg!(target_os = "android") {
            for name in files {
                let path = Path::new(ANDROID_FONTS_DIR).join(name);
                if text.add_fallback_font_file(&path) {
                    self.loaded.push(key);
                    return ScriptFont::File(path.display().to_string());
                }
            }
        }
        if !may_scan {
            return ScriptFont::Missing;
        }
        self.loaded.push(key);
        ScriptFont::Scan(text.load_system_fonts())
    }
}
