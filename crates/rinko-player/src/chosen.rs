//! Runs the tests that a program's arguments choose, as the `main` does that
//! rustc writes for tests: `--exact parse::tests::a_number --nocapture`.

use std::time::Instant;

use crate::connection::{PANICKED_CODE, call, no_function, on_new_thread};
use crate::loader::Program;
use crate::message::{NamedTest, Panic};

#[derive(Debug, Default, PartialEq)]
struct Chosen {
    /// Parts of names, or whole ones. None: all tests.
    names: Vec<String>,
    skipped: Vec<String>,
    is_exact: bool,
    only_ignored: bool,
    with_ignored: bool,
    only_lists: bool,
}

impl Chosen {
    /// Leaves out what changes only how the tests look, or how many run at
    /// once: here one follows the other, and what they print shows.
    fn from_args(args: Vec<String>) -> Result<Chosen, String> {
        let mut chosen = Chosen::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let (name, value): (&str, Option<String>) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
                _ => (&arg, None),
            };
            let mut value = || value.clone().or_else(|| args.next()).ok_or_else(|| format!("`{name}` needs a value"));
            match name {
                "--exact" => chosen.is_exact = true,
                "--ignored" => chosen.only_ignored = true,
                "--include-ignored" => chosen.with_ignored = true,
                "--list" => chosen.only_lists = true,
                "--skip" => chosen.skipped.push(value()?),
                "--test-threads" | "--color" | "--format" | "-Z" => _ = value()?,
                "--nocapture" | "--no-capture" | "--show-output" | "--quiet" | "-q" | "--test" => {}
                _ if name.starts_with('-') => return Err(format!("Rinko does not know the argument `{name}` for tests")),
                _ => chosen.names.push(arg),
            }
        }
        Ok(chosen)
    }

    fn has(&self, test: &NamedTest) -> bool {
        let fits = |part: &String| if self.is_exact { test.name == *part } else { test.name.contains(part.as_str()) };
        (self.names.is_empty() || self.names.iter().any(fits)) && !self.skipped.iter().any(fits) && (!self.only_ignored || test.is_ignored)
    }

    fn runs(&self, test: &NamedTest) -> bool {
        !test.is_ignored || self.only_ignored || self.with_ignored
    }
}

/// Returns the exit code.
pub fn run(program: &Program, tests: &[NamedTest], args: Vec<String>) -> Result<i32, String> {
    let chosen: Chosen = Chosen::from_args(args)?;
    let named: Vec<&NamedTest> = tests.iter().filter(|test| chosen.has(test)).collect();
    if chosen.only_lists {
        named.iter().for_each(|test| println!("{}: test", test.name));
        return Ok(0);
    }
    let started: Instant = Instant::now();
    println!("\nrunning {} test{}", named.len(), if named.len() == 1 { "" } else { "s" });
    let (mut passed, mut failed, mut ignored): (usize, usize, usize) = (0, 0, 0);
    for test in &named {
        let (count, word) = match () {
            () if !chosen.runs(test) => (&mut ignored, "ignored"),
            () if has_passed(program, test) => (&mut passed, "ok"),
            () => (&mut failed, "FAILED"),
        };
        *count += 1;
        println!("test {} ... {word}", test.name);
    }
    let result: &str = if failed == 0 { "ok" } else { "FAILED" };
    println!("\ntest result: {result}. {passed} passed; {failed} failed; {ignored} ignored; 0 measured; {} filtered out; finished in {:.2}s\n", tests.len() - named.len(), started.elapsed().as_secs_f32());
    Ok(if failed == 0 { 0 } else { PANICKED_CODE })
}

fn has_passed(program: &Program, test: &NamedTest) -> bool {
    let ended: Result<i32, Panic> = match program.function(&test.function) {
        Some(address) => on_new_thread(test.name.clone(), move || call(address)),
        None => Err(no_function(&test.function)),
    };
    match (&test.should_panic, ended) {
        (None, ended) => ended == Ok(0),
        (Some(words), Err(panic)) => panic.message.contains(words),
        (Some(_), Ok(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(args: &str) -> Vec<String> {
        let test = |name: &str, is_ignored: bool| NamedTest { name: name.into(), function: String::new(), is_ignored, should_panic: None };
        let all = [test("parse", false), test("parse::deep", false), test("slow", true)];
        let chosen: Chosen = Chosen::from_args(args.split_whitespace().map(str::to_string).collect()).unwrap();
        all.iter().filter(|test| chosen.has(test) && chosen.runs(test)).map(|test| test.name.clone()).collect()
    }

    #[test]
    fn arguments_choose_as_with_cargo() {
        assert_eq!(names(""), ["parse", "parse::deep"]);
        assert_eq!(names("parse --test-threads 1 --nocapture"), ["parse", "parse::deep"]);
        assert_eq!(names("--exact parse"), ["parse"]);
        assert_eq!(names("--ignored"), ["slow"]);
        assert_eq!(names("--include-ignored --skip=deep"), ["parse", "slow"]);
        assert_eq!(Chosen::from_args(vec!["--shuffle".into()]), Err("Rinko does not know the argument `--shuffle` for tests".into()));
        assert_eq!(Chosen::from_args(vec!["--skip".into()]), Err("`--skip` needs a value".into()));
    }
}
