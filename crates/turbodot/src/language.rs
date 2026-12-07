//! Program's language: which one its pages show, the app's function that
//! gives a language's texts, and the scripts that have a font.
//!
//! Needed in the engine so a page switches the language with one call
//! (`host.language.set`) and every app gets the same order for it:
//! script's font first, then the texts, then every live page is told
//! (`Page::language_changed`). Done in another order, the first layout
//! in the new language draws boxes, or a page keeps a text its code
//! wrote in the old one.

use gogo_ui::Locale;

use crate::script_fonts::ScriptFonts;

/// Program's language as a page reaches it: `host.language`.
///
/// A language is named by its tag, as the device says its own (`de`,
/// `pt-BR`, `zh-Hant-TW`). Which texts serve a tag is the answer of the
/// app's function (`Program::set_translations`).
///
/// One pointer: a call into a page costs nothing more for it, and the
/// tags are looked up where a page reads them.
pub struct Language<'a> {
    pub(crate) pick: &'a mut LanguagePick,
}

impl Language<'_> {
    /// Switches every page to the language `tag`. `None`: the device's
    /// language (`DeviceFacts::system_language`).
    ///
    /// Needed by a settings page: one call, and the engine loads the font
    /// the language's script needs, then its texts, then tells every live
    /// page (`Page::language_changed`).
    ///
    /// Carried out once the running function has returned, before pages
    /// are laid out: this frame draws the new language. `picked` and
    /// `shown` say the old one until then.
    ///
    /// A tag the app's function has no texts for shows the texts as the
    /// pages' files have them. A program with no such function
    /// (`Program::set_translations`) keeps the ask and shows no other
    /// language.
    ///
    /// The engine does not keep the pick between runs: the app saves it
    /// with its settings and hands it over at start
    /// (`Program::set_language`).
    pub fn set(&mut self, tag: Option<&str>) {
        self.pick.ask = Some(tag.map(str::to_string));
    }

    /// Language last asked for with `set` or `Program::set_language`.
    /// `None`: none, pages follow the device's language.
    pub fn picked(&self) -> Option<&str> {
        self.pick.picked.as_deref()
    }

    /// Tag of the language pages show. `None`: texts as the pages' files
    /// have them (no language asked for and the device says none, or the
    /// app has no texts for it).
    pub fn shown(&self) -> Option<&str> {
        self.pick.shown.as_deref()
    }
}

/// App's function that gives a language's texts by its tag, or `None`
/// for a language it has none for.
pub(crate) type Translations = Box<dyn Fn(&str) -> Option<Locale>>;

/// Part of program's language state a page reaches (`Language`).
///
/// Needed apart from `Languages`: a page's host borrows it whole, beside
/// the scripts' fonts its `Fonts` borrows.
#[derive(Default)]
pub(crate) struct LanguagePick {
    /// Language asked for. `None`: the device's.
    pub(crate) picked: Option<String>,
    /// Tag of the language pages show. `None`: files' own texts.
    pub(crate) shown: Option<String>,
    /// Page's ask (`Language::set`), until carried out.
    pub(crate) ask: Option<Option<String>>,
}

/// Program's language state.
#[derive(Default)]
pub(crate) struct Languages {
    pub(crate) translations: Option<Translations>,
    /// Tag of the language the pages' files are written in: text is
    /// shaped by it while no translation shows. Empty until
    /// `Program::set_translations`.
    pub(crate) files_language: String,
    /// Part a page reaches: `host.language`.
    pub(crate) pick: LanguagePick,
    /// Tag last carried out: asked for, or the device's. Outer `None`:
    /// none carried out yet. Same tag again costs nothing.
    pub(crate) carried_out: Option<Option<String>>,
    /// True when the language may have changed with no page asking
    /// (app's function set, another device): next frame looks.
    pub(crate) is_stale: bool,
    /// Scripts that have a font in program's text engine.
    pub(crate) script_fonts: ScriptFonts,
}
