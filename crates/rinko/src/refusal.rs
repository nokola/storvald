//! What Rinko cannot run, said so that a person can act on it.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt;
use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Mutex, Once};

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
    /// What went wrong inside Rinko: for who fixes Rinko. `what` says what it means
    /// for the person.
    pub fault: Option<String>,
}

impl Refusal {
    pub fn new(what: impl Into<String>, span: Span) -> Refusal {
        Refusal { what: what.into(), span, is_mistake: false, fault: None }
    }

    /// Of source that does not compile.
    pub fn mistake(what: impl Into<String>, span: Span) -> Refusal {
        Refusal { what: what.into(), span, is_mistake: true, fault: None }
    }

    /// Of something that has no place in the source: a type, a layout.
    pub fn anywhere(what: impl Into<String>) -> Refusal {
        Refusal::new(what, Span::default())
    }

    /// Of something that Rinko itself does wrong. `what`: for who fixes Rinko.
    pub fn fault(what: impl Into<String>) -> Refusal {
        Refusal { fault: Some(in_one_line(&what.into())), ..Refusal::anywhere("this function because of a fault in Rinko") }
    }

    /// Has `take_fault` say what went wrong, if this is of a fault. Not for one that
    /// nobody is told about: rust-analyzer panics about each item that is gone.
    pub fn keep_fault(&self) {
        if let Some(fault) = &self.fault {
            *LAST_FAULT.lock().unwrap() = Some(fault.clone());
        }
    }
}

static LAST_FAULT: Mutex<Option<String>> = Mutex::new(None);

/// The last fault in Rinko that a person was told about, once.
pub fn take_fault() -> Option<String> {
    LAST_FAULT.lock().unwrap().take()
}

/// Of a file that source names and that is not there.
pub fn no_file(path: &Path) -> String {
    format!("there is no file `{}`", path.display())
}

/// The start of a type's or a function's name, as long as a person reads.
///
/// Needed because a mistake can be about a type that names thousands of others.
pub fn cut(name: &str) -> String {
    const LONGEST: usize = 150;
    name.char_indices().nth(LONGEST).map_or_else(|| name.to_string(), |(end, _)| format!("{}…", &name[..end]))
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
            true => format!("`?` gives something else here than this function returns: `{}`", cut(ty)),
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
    format!("`{}` doesn't implement `{}`", cut(ty), cut(of))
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
    /// The last such panic.
    static PANIC: RefCell<String> = const { RefCell::new(String::new()) };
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
        panic::set_hook(Box::new(move |panic| match IS_CAUGHT.get() {
            true => PANIC.set(panic.to_string()),
            false => print(panic),
        }));
    });
    let was_caught: bool = IS_CAUGHT.replace(true);
    let done = catch_unwind(AssertUnwindSafe(work));
    IS_CAUGHT.set(was_caught);
    done.unwrap_or_else(|payload| {
        // The hook hears nothing of a panic that comes from another thread.
        let said: String = Some(PANIC.take()).filter(|said| !said.is_empty()).unwrap_or_else(|| text_of(&*payload));
        Err(Refusal::fault(said))
    })
}

fn text_of(payload: &(dyn Any + Send)) -> String {
    let text: Option<&str> = payload.downcast_ref::<String>().map(String::as_str).or_else(|| payload.downcast_ref::<&str>().copied());
    text.unwrap_or("a panic").to_string()
}

/// `told`: what it means for the person when Rinko panics in `work`.
pub fn or_fault<T>(work: impl FnOnce() -> Result<T, String>, told: &str) -> Result<T, String> {
    caught(|| Ok(work())).unwrap_or_else(|why| {
        why.keep_fault();
        Err(told.to_string())
    })
}

/// The start of it. rust-analyzer writes whole tables into some.
fn in_one_line(fault: &str) -> String {
    const LONGEST: usize = 500;
    let start: String = fault.chars().take(LONGEST).collect();
    start.split_whitespace().collect::<Vec<&str>>().join(" ")
}

#[test]
fn a_panic_is_told_to_a_person_and_to_who_fixes_it() {
    let refusal: Refusal = caught(|| -> Result<(), Refusal> { panic!("no {}\n  such module", 7) }).unwrap_err();
    assert_eq!(refusal.to_string(), "Rinko can't run this function because of a fault in Rinko");
    let fault: String = refusal.fault.unwrap();
    assert!(fault.starts_with("panicked at ") && fault.contains("refusal.rs") && fault.ends_with(": no 7 such module"), "{fault}");
}

#[test]
fn what_is_wrong_is_said_as_rustc_does() {
    assert_eq!(other_argument_count(3, 4), "this function takes 3 arguments, but 4 were given");
    assert_eq!(other_argument_count(1, 0), "this function takes 1 argument, but 0 were given");
    assert_eq!(other_argument_count(0, 1), "this function takes 0 arguments, but 1 was given");
    assert_eq!(lacks_trait("Moon: Debug"), "`Moon` doesn't implement `Debug`");
    assert_eq!(lacks_trait(&format!("{}: Debug", "€".repeat(200))), format!("`{}…` doesn't implement `Debug`", "€".repeat(150)));
    assert_eq!(lacks_trait("&&mut Moon: Debug"), "`Moon` doesn't implement `Debug`");
    assert_eq!(lacks_trait("&Moon: Iterator"), "`&Moon` doesn't implement `Iterator`");
    assert_eq!(lacks_trait("fn area(&Row, u32) -> u32: Fn<(&Row,)>"), "`area` is used as a function with other parameters than it has");
    assert_eq!(lacks_trait("u32: FromResidual<Result<!, ParseIntError>>"), "`?` works only in a function that returns `Result` or `Option`");
    assert_eq!(lacks_trait("Result<u32, Lost>: FromResidual<Option<!>>"), "`?` gives something else here than this function returns: `Result<u32, Lost>`");
}
