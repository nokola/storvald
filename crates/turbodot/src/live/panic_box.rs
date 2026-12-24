//! The box that shows what a panic in the project's code said, over the
//! program's pages.

use std::path::Path;

use rinko_player::message::Panic;

use crate::{FileOnlyPage, PageWithFiles};

/// The box's page, compiled when the first panic comes. Its words are in the
/// program's first font: the one font every program has.
const PAGE: &str = r#"
View codePanicked padding=safe {
    Column width=fill, valign=bottom, padding=12 {
        Column width=fill, max_width=760, halign=center, padding=16, spacing=8, background=#2A1416F5, corner_radius=8, border_thickness=1, border_color=#E5484D {
            Label where text="", width=fill, wrap=true, font_size=15, bold=true, font_color=#FFB3B5
            Label says text="", width=fill, wrap=true, font_size=15, font_color=#FFFFFF
            Label calls text="", width=fill, wrap=true, font_size=13, font_color=#C9A9AB
            Label next text="", width=fill, wrap=true, font_size=13, font_color=#FFFFFF
        }
    }
}
"#;

/// The name of the page's root, by which the program finds it among its layers.
pub(crate) const ROOT: &str = "codePanicked";

/// The most lines of a message the box shows: one that prints a long list
/// would cover the page.
const MOST_LINES: usize = 12;

/// The most letters of one line of it.
const MOST_LETTERS: usize = 300;

/// How many of the calls that led to the panic the box shows.
const MOST_CALLS: usize = 6;

pub(crate) fn page() -> FileOnlyPage {
    let compiled = gogo_ui::compile(PAGE, &|_| None);
    debug_assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
    let no_folders: [&Path; 0] = [];
    FileOnlyPage::with_files(PageWithFiles::read(compiled, &no_folders))
}

/// What each Label of the box shows, by its name. `is_lost`: no fix helps this
/// program any more (`live::convert`).
pub(crate) fn words(panic: &Panic, is_lost: bool) -> [(&'static str, String); 4] {
    let title: String = if panic.file.is_empty() { "Your code panicked".to_string() } else { format!("Your code panicked at {}:{}", panic.file, panic.line) };
    let mut calls: Vec<String> = panic.calls.iter().take(MOST_CALLS).enumerate().map(|(at, (name, file, line))| format!("{} {name}, {file}:{line}", if at == 0 { "in" } else { "called from" })).collect();
    if panic.calls.len() > MOST_CALLS {
        calls.push("…".to_string());
    }
    let next: &str = if is_lost { "What your code kept is lost. Start the program again." } else { "Save a fix, and the program goes on." };
    [("where", title), ("says", shortened(&panic.message)), ("calls", calls.join("\n")), ("next", next.to_string())]
}

/// `message`, cut to what the box has room for.
fn shortened(message: &str) -> String {
    let mut lines: Vec<String> = message
        .lines()
        .take(MOST_LINES)
        .map(|line| match line.char_indices().nth(MOST_LETTERS) {
            Some((end, _)) => format!("{}…", &line[..end]),
            None => line.to_string(),
        })
        .collect();
    if message.lines().nth(MOST_LINES).is_some() {
        lines.push("…".to_string());
    }
    lines.join("\n")
}
