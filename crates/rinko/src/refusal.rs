//! What Rinko cannot run, said so that a person can act on it.

use std::cell::Cell;
use std::fmt;
use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Once;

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

/// Of a file that source names and that is not there.
pub fn no_file(path: &Path) -> String {
    format!("there is no file `{}`", path.display())
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.is_mistake {
            true => write!(f, "does not compile: {}", self.what),
            false => write!(f, "Rinko can't run {}", self.what),
        }
    }
}

thread_local! {
    /// Whether a panic of this thread becomes a refusal.
    static IS_CAUGHT: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work`, and makes a refusal of a panic in it, which prints nothing.
///
/// Needed because one function that Rinko, rust-analyzer or Cranelift trips
/// over must not take the rest of the program with it. What `work` looks at
/// has to stay right when it ends halfway: databases do.
pub fn caught<T>(work: impl FnOnce() -> Result<T, Refusal>) -> Result<T, Refusal> {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let print = panic::take_hook();
        panic::set_hook(Box::new(move |panic| {
            if !IS_CAUGHT.get() {
                print(panic);
            }
        }));
    });
    let was_caught: bool = IS_CAUGHT.replace(true);
    let done = catch_unwind(AssertUnwindSafe(work));
    IS_CAUGHT.set(was_caught);
    done.unwrap_or_else(|payload| {
        let text: &str = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied()).unwrap_or_default();
        Err(Refusal::anywhere(format!("this: Rinko itself panics: {}", text.lines().next().unwrap_or_default())))
    })
}
