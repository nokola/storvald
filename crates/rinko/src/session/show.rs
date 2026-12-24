//! What a session says to a person in a terminal.

use std::path::Path;

use super::{News, READS_LEFT_OUT};
use crate::shown;

/// Prints the news.
pub fn show(news: News) {
    match news {
        News::Step(step) => eprintln!("rinko {step}"),
        News::Started { seconds } => eprintln!("rinko started the program after {seconds:.1} s"),
        News::ChangesWait(Some(step)) if step == READS_LEFT_OUT => eprintln!("rinko {step}: your change shows after that"),
        News::ChangesWait(Some(_)) => {}
        News::ChangesWait(None) => eprintln!("rinko is done: every change shows from now on"),
        News::IsBehind(true) => eprintln!("rinko: the program does not answer. What changed goes in when it does"),
        News::IsBehind(false) => eprintln!("rinko: the program has what changed"),
        News::Changed { functions, milliseconds } => eprintln!("rinko changed {functions} functions in {milliseconds:.1} ms"),
        News::StartsAgain { changed, why } => {
            let changed: String = if changed.is_empty() { String::new() } else { format!("{} changed, and ", changed.join(", ")) };
            eprintln!("rinko starts the program again: {changed}{why}");
        }
        News::Mistakes { mistakes, is_held } => shown::mistakes(&mistakes, is_held, "keeps the program as it is"),
        News::Printed { line, .. } => println!("{line}"),
        News::Panicked(panic) => {
            for (name, file, line) in &panic.calls {
                eprintln!("    {name} ({}:{line})", shown::path(Path::new(file)));
            }
        }
        News::CargoSays(_) | News::Builds { .. } | News::Ended { code: Some(0) } => {}
        News::Ended { code } => eprintln!("rinko: the program ended{}. Save a change to start it again.", code.map(|code| format!(" with {code}")).unwrap_or_default()),
        News::Failed(why) => eprintln!("rinko: {why}"),
    }
}
