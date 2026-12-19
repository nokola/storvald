#![doc = include_str!("../README.md")]

mod brackets;
mod caret;
mod changes;
mod commands;
mod edit;
mod indent;
mod language;
mod letters;
mod lines;
mod matches;
mod moves;
mod rows;
mod typing;

pub use caret::Caret;
pub use changes::{ChangedPlace, Changes, SourceByte};
pub use commands::EditCommand;
pub use edit::{EditError, TextEdit};
pub use indent::Indent;
pub use language::{Language, Pair, Quote};
pub use moves::{Move, SelectBy};
pub use rows::{MonospaceRows, RowPlace, TextRows};
pub use typing::Copied;
