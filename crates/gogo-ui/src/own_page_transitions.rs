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
//! Code picks any of them while the program runs
//! (`Runtime::set_page_transition` with an `OwnPageTransition`), on any
//! page, and the page's file writes nothing for it. The block is compiled
//! by itself the first time code asks for it, once for the thread a
//! program's pages are on (`OwnPageTransitionFile::with_compiled`), and
//! each page that asks takes a copy (`Page::take_page_transitions`). A
//! page that never asks holds none but the one its View names.

use std::cell::OnceCell;

use crate::page::Page;
use crate::runtime::PageTransitionName;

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
    /// What it looks like: the first sentence of its file's comment, for
    /// a list that offers it.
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
        // A line may end in the middle of the next sentence.
        if let Some(end) = says.find(". ") {
            says.truncate(end + 1);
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
        /// `Runtime::set_page_transition(&mut page, OwnPageTransition::Tiles)`,
        /// on any page.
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

thread_local! {
    /// Each block compiled by itself, by its place in
    /// `OWN_PAGE_TRANSITIONS`: empty until code first asks for it. One
    /// set a thread, because a `Page` is not shared between threads.
    static COMPILED: [OnceCell<Page>; OwnPageTransition::ALL.len()] = const { [const { OnceCell::new() }; OwnPageTransition::ALL.len()] };
}

impl OwnPageTransitionFile {
    /// Hands `read` the block as a page of its own that holds nothing
    /// else: what a page copies from when code gives it this block
    /// (`Page::take_page_transitions`).
    ///
    /// Needed so the text is compiled once, the first time code asks,
    /// and not into every page at build: a page with all thirteen is
    /// 72 KB more of built source than a page with none.
    pub fn with_compiled<R>(&self, read: impl FnOnce(&Page) -> R) -> R {
        COMPILED.with(|compiled| {
            read(compiled[self.transition as usize].get_or_init(|| {
                let compiled = crate::compile(&format!("{}\nView own {{ }}\n", self.text), &|_| None);
                debug_assert!(compiled.diags.is_empty(), "{}: {:?}", self.file, compiled.diags);
                compiled.page
            }))
        })
    }
}

/// The one named `name`, if gogo has it.
pub fn own_page_transition(name: &str) -> Option<&'static OwnPageTransitionFile> {
    OWN_PAGE_TRANSITIONS.iter().find(|own| own.name == name)
}
