//! What Rinko cannot run, said so that a person can act on it.

use std::fmt;

use crate::steps::Span;

/// Why there is no machine code for a function: something in it that Rinko
/// does not know how to run, or that does not compile.
///
/// Needed so that nothing ever runs wrong in silence: the function's callers
/// still get code, and a call of the function itself panics with this text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// "async functions", "a type error: expected `u32`, found `&str`".
    pub what: String,
    pub span: Span,
    /// Whether the source does not compile: nothing could run it, and the
    /// person has to change it.
    pub is_mistake: bool,
}

impl Refusal {
    pub fn new(what: impl Into<String>, span: Span) -> Refusal {
        Refusal { what: what.into(), span, is_mistake: false }
    }

    /// Of source that does not compile.
    pub fn mistake(what: impl Into<String>, span: Span) -> Refusal {
        Refusal { what: what.into(), span, is_mistake: true }
    }

    /// Of something that has no place in the source: a type, a layout.
    pub fn anywhere(what: impl Into<String>) -> Refusal {
        Refusal::new(what, Span::default())
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.is_mistake {
            true => write!(f, "does not compile: {}", self.what),
            false => write!(f, "Rinko can't run {}", self.what),
        }
    }
}
