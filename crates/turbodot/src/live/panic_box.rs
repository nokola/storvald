//! The box that shows what a panic in the project's code said, over the
//! program's pages.

use std::path::Path;

use rinko_player::Panic;

use crate::{FileOnlyPage, PageWithFiles};

/// The box's page, compiled when the first panic comes. Its words are in the
/// program's first font, the one of its pages' theme: every program has one.
const PAGE: &str = r#"
View codePanicked padding=safe {
    Column width=fill, valign=bottom, padding=12 {
        Column width=fill, max_width=760, halign=center, padding=16, spacing=8, background=#2A1416F5, corner_radius=8, border_thickness=1, border_color=#E5484D {
            Label where text="", width=fill, wrap=true, font_size=15, font_weight=bold, font_color=#FFB3B5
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

/// What each Label of the box shows, by its name. `folder`: the project's, from
/// which its files are named. `is_lost`: no fix helps this program any more
/// (`live::convert`).
pub(crate) fn words(panic: &Panic, folder: &Path, is_lost: bool) -> [(&'static str, String); 4] {
    let place = |file: &str, line: u32| format!("{}:{line}", super::place_in(folder, file).unwrap_or_else(|| file.to_string()));
    let title: String = if panic.file.is_empty() { "Your code panicked".to_string() } else { format!("Your code panicked at {}", place(&panic.file, panic.line)) };
    // Rinko knows the lines of the project's own functions alone. The others are
    // TurboDot's and Rust's, which nobody can fix here.
    let of_project = panic.calls.iter().filter(|(_, file, line)| !file.is_empty() && *line != 0);
    let calls: Vec<String> = of_project.take(MOST_CALLS).enumerate().map(|(at, (name, file, line))| format!("{} {}, {}", if at == 0 { "in" } else { "called from" }, short_name(name), place(file, *line))).collect();
    let next: &str = if is_lost { "What your code kept is lost. Start the program again." } else { "Save a fix, and the program goes on." };
    [("where", title), ("says", shortened(&panic.message)), ("calls", calls.join("\n")), ("next", next.to_string())]
}

/// The function `name` as its code writes it: `HomePage::handle` for
/// `<my_project::home_page::HomePage as turbodot::page::Page<…>>::handle`, and
/// `main` for `my_project::main`. A closure goes by the function it is in.
fn short_name(name: &str) -> String {
    // The parts between the `::`, with what is in angle brackets left out. A
    // name that begins with some, `<Type as Trait>::function`, begins with that
    // type.
    let mut parts: Vec<String> = vec![String::new()];
    let mut depth: u32 = 0;
    let of_type: Option<&str> = name.strip_prefix('<').map(|rest| rest.split_once(" as ").map_or(rest, |(of_type, _)| of_type));
    for letter in name.chars() {
        match letter {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => parts.push(String::new()),
            _ if depth == 0 => parts.last_mut().expect("one is there").push(letter),
            _ => {}
        }
    }
    parts.retain(|part| !part.is_empty() && !part.starts_with('{'));
    let function: String = parts.pop().unwrap_or_else(|| name.to_string());
    let owner: Option<String> = match of_type {
        Some(of_type) => Some(short_name(of_type.split('<').next().unwrap_or(of_type).trim_end_matches('>'))),
        None => parts.pop().filter(|part| part.starts_with(char::is_uppercase)),
    };
    owner.map_or(function.clone(), |owner| format!("{owner}::{function}"))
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
