//! gogo's own page transitions: the page turns of Windows Phone, each a
//! `page_transition` block written in gogo (`own_page_transitions/*.gogo`).
//! A page writes `page_transition=feather` on its View, with no `uses` and
//! no block of its own.
//!
//! Needed because a program had to copy the file that holds them, and a
//! repair of one reached no copy.
//!
//! The compiler reads the text of one when a page's View names it and no
//! file of the program writes a block of that name
//! (`Compiler::own_page_transition`): a page compiles the one block it
//! names and no other. A block of the same name in the program's own files
//! is used in its place.
//!
//! Code that picks one while the program runs (`Runtime::set_page_transition`
//! with an `OwnPageTransition`) needs all of them in the page: the page's
//! file, or one it uses, writes `uses gogo.page_transitions`
//! (`USES_PAGE_TRANSITIONS`).

use crate::runtime::PageTransitionName;

/// What a `uses` line writes, with no quotes, for all of gogo's own page
/// transitions: `uses gogo.page_transitions`.
pub const USES_PAGE_TRANSITIONS: &str = "gogo.page_transitions";

/// What every part of gogo that a `uses` line names starts with.
pub const USES_OWN_PREFIX: &str = "gogo.";

/// The file of one of gogo's own page transitions.
#[derive(Clone, Copy, Debug)]
pub struct OwnPageTransitionFile {
    /// Which of them it is.
    pub transition: OwnPageTransition,
    /// The name a page writes after `page_transition=`.
    pub name: &'static str,
    /// The file, as an error names it.
    pub file: &'static str,
    /// What the file says: some lines of comment, then the block.
    pub text: &'static str,
}

impl OwnPageTransitionFile {
    /// What it looks like, in a sentence: the first of its file's lines
    /// of comment, for a list that offers it.
    pub fn says(&self) -> String {
        let mut says = String::new();
        for line in self.text.lines().map_while(|line| line.strip_prefix("//")) {
            if !says.is_empty() {
                says.push(' ');
            }
            says.push_str(line.trim());
            if line.trim_end().ends_with('.') {
                break;
            }
        }
        says
    }
}

/// Writes `OwnPageTransition` and `OWN_PAGE_TRANSITIONS` from one list.
///
/// Needed so that the enum code names one by and the files the compiler
/// reads cannot differ: a name in one and not in the other would build.
macro_rules! own_page_transitions {
    ($($variant:ident $name:literal),+ $(,)?) => {
        /// One of gogo's own page transitions, for code:
        /// `Runtime::set_page_transition(&page, OwnPageTransition::Tiles)`.
        ///
        /// WARNING: a page that code gives one to is built with all of
        /// them only when its file, or one it uses, writes
        /// `uses gogo.page_transitions`. Without the line a debug build
        /// stops, and a release build keeps the block the page had.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum OwnPageTransition {
            $($variant),+
        }

        impl OwnPageTransition {
            /// All of them, in the order a list shows them
            /// (`OWN_PAGE_TRANSITIONS`).
            pub const ALL: &'static [OwnPageTransition] = &[$(OwnPageTransition::$variant),+];
        }

        impl PageTransitionName for OwnPageTransition {
            fn name(self) -> &'static str {
                match self {
                    $(OwnPageTransition::$variant => $name),+
                }
            }
        }

        /// All of them, in the order a list shows them: the whole page
        /// first, then the ones that move a page's items, then the ones
        /// that cut the page into strips.
        ///
        /// A `static`, so that a program has their text once: a `const`
        /// is written again in each part of the program that names it,
        /// 20 KB a time.
        pub static OWN_PAGE_TRANSITIONS: &[OwnPageTransitionFile] = &[
            $(OwnPageTransitionFile { transition: OwnPageTransition::$variant, name: $name, file: concat!("<gogo>/page_transitions/", $name, ".gogo"), text: include_str!(concat!("own_page_transitions/", $name, ".gogo")) }),+
        ];
    };
}

own_page_transitions! {
    Turnstile "turnstile",
    Feather "feather",
    Continuum "continuum",
    Ripple "ripple",
    Swivel "swivel",
    Tiles "tiles",
    Zipper "zipper",
    Domino "domino",
    Flap "flap",
    Burst "burst",
    Revolve "revolve",
    Blinds "blinds",
    Louvers "louvers",
}

impl OwnPageTransition {
    /// Its file: what the compiler reads for it.
    pub fn file(self) -> &'static OwnPageTransitionFile {
        &OWN_PAGE_TRANSITIONS[self as usize]
    }
}

/// The one named `name`, if gogo has it.
pub fn own_page_transition(name: &str) -> Option<&'static OwnPageTransitionFile> {
    OWN_PAGE_TRANSITIONS.iter().find(|own| own.name == name)
}
