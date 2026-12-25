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

/// How many arguments a function takes, and how many it got.
pub fn other_argument_count(takes: usize, given: usize) -> String {
    let (many, were): (&str, &str) = (if takes == 1 { "" } else { "s" }, if given == 1 { "was" } else { "were" });
    format!("this function takes {takes} argument{many}, but {given} {were} given")
}

/// `op`: `==`.
pub fn no_operator(op: impl fmt::Display, ty: &str) -> String {
    format!("`{op}` cannot be applied to type `{ty}`")
}

/// `name`: of a function given where one with other parameters is wanted.
pub fn other_parameters(name: &str) -> String {
    format!("`{name}` is used as a function with other parameters than it has")
}

/// `wanted`: `Moon: Debug`.
pub fn lacks_trait(wanted: &str) -> String {
    let (mut ty, of): (&str, &str) = wanted.split_once(": ").unwrap_or((wanted, "this trait"));
    let is = |text: &str, name: &str| text.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('<'));
    if is(of, "FromResidual") {
        return match is(ty, "Result") || is(ty, "Option") {
            true => format!("`?` gives something else here than this function returns: `{ty}`"),
            false => "`?` works only in a function that returns `Result` or `Option`".to_string(),
        };
    }
    // `fn area(&Row) -> u32`.
    if ["Fn", "FnMut", "FnOnce"].iter().any(|name| is(of, name))
        && let Some((name, _)) = ty.strip_prefix("fn ").and_then(|ty| ty.split_once(['(', '<']))
    {
        return other_parameters(name);
    }
    // A reference has these two when what it points at does.
    while let Some(to) = ty.strip_prefix('&').filter(|_| matches!(of, "Debug" | "Display")) {
        ty = to.strip_prefix("mut ").unwrap_or(to);
    }
    format!("`{ty}` doesn't implement `{of}`")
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

#[test]
fn what_is_wrong_is_said_as_rustc_does() {
    assert_eq!(other_argument_count(3, 4), "this function takes 3 arguments, but 4 were given");
    assert_eq!(other_argument_count(1, 0), "this function takes 1 argument, but 0 were given");
    assert_eq!(other_argument_count(0, 1), "this function takes 0 arguments, but 1 was given");
    assert_eq!(lacks_trait("Moon: Debug"), "`Moon` doesn't implement `Debug`");
    assert_eq!(lacks_trait("&&mut Moon: Debug"), "`Moon` doesn't implement `Debug`");
    assert_eq!(lacks_trait("&Moon: Iterator"), "`&Moon` doesn't implement `Iterator`");
    assert_eq!(lacks_trait("fn area(&Row, u32) -> u32: Fn<(&Row,)>"), "`area` is used as a function with other parameters than it has");
    assert_eq!(lacks_trait("u32: FromResidual<Result<!, ParseIntError>>"), "`?` works only in a function that returns `Result` or `Option`");
    assert_eq!(lacks_trait("Result<u32, Lost>: FromResidual<Option<!>>"), "`?` gives something else here than this function returns: `Result<u32, Lost>`");
}
