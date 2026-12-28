//! gogo's own widgets: words of the language, as `Tree` is, that are written in
//! gogo (`own_widgets/*.gogo`). A page writes `ProgressBar value=57`, with no
//! `uses`.
//!
//! Needed because a program had to copy such a file, and a repair of it
//! reached no copy.
//!
//! The compiler reads the text of one the first time a file names it
//! (`Compiler::own_widgets`): a page that names none pays nothing. A widget of
//! the same name in the program's own files is used in its place.

mod names;

use crate::ast::{AstItem, AstNode};
pub use names::*;

/// The folder their files are in, for an error and for a tool that asks where
/// a box is written. Not a name a folder of a PC can have.
const OWN_FOLDER: &str = "<gogo>/";

/// One of gogo's own widgets.
#[derive(Clone, Copy, Debug)]
pub struct OwnWidget {
    /// The word a page writes.
    pub name: &'static str,
    /// Its file, as an error names it.
    pub file: &'static str,
    /// What the file says.
    pub text: &'static str,
}

/// All of them.
pub const OWN_WIDGETS: &[OwnWidget] = &[
    OwnWidget { name: "FindBar", file: "<gogo>/find_bar.gogo", text: include_str!("own_widgets/find_bar.gogo") },
    OwnWidget { name: "OnOffSwitch", file: "<gogo>/on_off_switch.gogo", text: include_str!("own_widgets/on_off_switch.gogo") },
    OwnWidget { name: "ProgressBar", file: "<gogo>/progress_bar.gogo", text: include_str!("own_widgets/progress_bar.gogo") },
];

/// Whether `file`, as a compile names the files it read, is one of gogo's own:
/// a widget's or a page transition's. No folder of a project has it.
pub fn is_own_file(file: &str) -> bool {
    file.starts_with(OWN_FOLDER)
}

/// What gogo's own file `file` says (`is_own_file`): the text of a widget or of
/// a page transition, as gogo is built with it.
///
/// Needed by a tool that shows a person where a name is written: for one of
/// gogo's own there is no file on the disk to open.
pub fn own_file_text(file: &str) -> Option<&'static str> {
    let of_widget = OWN_WIDGETS.iter().find(|own| own.file == file).map(|own| own.text);
    of_widget.or_else(|| crate::own_page_transitions::OWN_PAGE_TRANSITIONS.iter().find(|own| own.file == file).map(|own| own.text))
}

/// The line of `text`, from 1, that starts with `head`, a space and `name`:
/// where one of gogo's own files writes what it is for.
pub(crate) fn line_that_writes(text: &str, head: &str, name: &str) -> Option<u32> {
    let writes = |line: &str| line.strip_prefix(head).and_then(|rest| rest.strip_prefix(' ')).and_then(|rest| rest.strip_prefix(name)).is_some_and(|rest| !rest.starts_with(|next: char| next.is_alphanumeric() || next == '_'));
    text.lines().position(writes).map(|at| at as u32 + 1)
}

impl OwnWidget {
    /// Whether a line of `items`, or of the blocks in them, is about it: places
    /// it, or is a style for it.
    pub(crate) fn is_named_in(&self, items: &[AstItem]) -> bool {
        items.iter().any(|item| match item {
            AstItem::Node(node) => self.is_named_by(node) || self.is_named_in(&node.children),
            AstItem::Assign { .. } => false,
        })
    }

    fn is_named_by(&self, node: &AstNode) -> bool {
        node.type_word == self.name || node.props.iter().any(|word| word.key == "for" && word.value.as_ident() == Some(self.name))
    }
}
