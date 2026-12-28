//! What a session says to a person in a terminal.

use super::{News, READS_LEFT_OUT};
use crate::project::listed;
use crate::shown;

/// Prints the news.
pub fn show(news: News) {
    match news {
        News::Step(step) => eprintln!("rinko: {step}…"),
        News::Started { seconds } => eprintln!("rinko started your app after {seconds:.1} s"),
        News::ChangesWait(Some(step)) if step == READS_LEFT_OUT => eprintln!("rinko: {step}. Your change shows after that"),
        News::ChangesWait(Some(_)) => {}
        News::ChangesWait(None) => eprintln!("rinko has read your app: every change shows from now on"),
        News::GoesLive(crates) => eprintln!("rinko: your app will restart once. Afterwards changes in {} show without restart", listed(&crates)),
        News::IsBehind(true) => eprintln!("rinko: your app is not responding. Changes will show once your app responds"),
        News::IsBehind(false) => eprintln!("rinko: your app responds again and has your changes"),
        News::Changed { functions, milliseconds } => eprintln!("rinko changed {functions} functions in {milliseconds:.1} ms"),
        News::ShowsAtNextStart(names) if names.is_empty() => {}
        News::ShowsAtNextStart(names) => eprintln!("rinko: {} changed, restart your app to see changes", listed(&names)),
        News::StartsAgain { changed, why } => {
            let changed: String = if changed.is_empty() { String::new() } else { format!("{} changed, and ", changed.join(", ")) };
            eprintln!("rinko starts your app again: {changed}{why}");
        }
        News::Mistakes { mistakes, is_held } => shown::mistakes(&mistakes, is_held, "keeps your app as it was"),
        News::Printed { line, .. } => println!("{line}"),
        News::Panicked(panic) => {
            for call in &panic.calls {
                eprintln!("    {} ({}:{})", call.name, shown::path(&call.file), call.line);
            }
        }
        News::CargoSays(_) | News::Builds { .. } | News::Ended { code: Some(0) } | News::Answered(_) => {}
        News::Ended { code: Some(code) } => eprintln!("rinko: your app ended with code {code}"),
        News::Ended { code: None } => eprintln!("rinko: your app crashed. Save a change to start your app again."),
        News::Failed(why) => eprintln!("rinko: {why}"),
        News::Fault(what) => eprintln!("rinko has a fault: {what}"),
        News::LostConnection => eprintln!("rinko lost the connection to your app"),
    }
}
