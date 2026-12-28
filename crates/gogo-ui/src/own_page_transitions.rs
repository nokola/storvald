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
//! Limit: code can give a page only a block the page was compiled with
//! (`Runtime::set_page_transition`), so of gogo's own that is the one its
//! View names.

/// One of gogo's own page transitions.
#[derive(Clone, Copy, Debug)]
pub struct OwnPageTransition {
    /// The name a page writes after `page_transition=`.
    pub name: &'static str,
    /// Its file, as an error names it.
    pub file: &'static str,
    /// What the file says: some lines of comment, then the block.
    pub text: &'static str,
}

impl OwnPageTransition {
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

/// All of them, in the order a list shows them: the whole page first,
/// then the ones that move a page's items, then the ones that cut the
/// page into strips.
pub const OWN_PAGE_TRANSITIONS: &[OwnPageTransition] = &[
    OwnPageTransition { name: "turnstile", file: "<gogo>/page_transitions/turnstile.gogo", text: include_str!("own_page_transitions/turnstile.gogo") },
    OwnPageTransition { name: "feather", file: "<gogo>/page_transitions/feather.gogo", text: include_str!("own_page_transitions/feather.gogo") },
    OwnPageTransition { name: "continuum", file: "<gogo>/page_transitions/continuum.gogo", text: include_str!("own_page_transitions/continuum.gogo") },
    OwnPageTransition { name: "ripple", file: "<gogo>/page_transitions/ripple.gogo", text: include_str!("own_page_transitions/ripple.gogo") },
    OwnPageTransition { name: "swivel", file: "<gogo>/page_transitions/swivel.gogo", text: include_str!("own_page_transitions/swivel.gogo") },
    OwnPageTransition { name: "tiles", file: "<gogo>/page_transitions/tiles.gogo", text: include_str!("own_page_transitions/tiles.gogo") },
    OwnPageTransition { name: "zipper", file: "<gogo>/page_transitions/zipper.gogo", text: include_str!("own_page_transitions/zipper.gogo") },
    OwnPageTransition { name: "domino", file: "<gogo>/page_transitions/domino.gogo", text: include_str!("own_page_transitions/domino.gogo") },
    OwnPageTransition { name: "flap", file: "<gogo>/page_transitions/flap.gogo", text: include_str!("own_page_transitions/flap.gogo") },
    OwnPageTransition { name: "burst", file: "<gogo>/page_transitions/burst.gogo", text: include_str!("own_page_transitions/burst.gogo") },
    OwnPageTransition { name: "revolve", file: "<gogo>/page_transitions/revolve.gogo", text: include_str!("own_page_transitions/revolve.gogo") },
    OwnPageTransition { name: "blinds", file: "<gogo>/page_transitions/blinds.gogo", text: include_str!("own_page_transitions/blinds.gogo") },
    OwnPageTransition { name: "louvers", file: "<gogo>/page_transitions/louvers.gogo", text: include_str!("own_page_transitions/louvers.gogo") },
];

/// The one named `name`, if gogo has it.
pub fn own_page_transition(name: &str) -> Option<&'static OwnPageTransition> {
    OWN_PAGE_TRANSITIONS.iter().find(|own| own.name == name)
}
