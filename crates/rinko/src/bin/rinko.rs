//! `rinko run`: runs a Rust project, and has it change as its files are saved.
//! `rinko ask`: asks the program that runs there.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};

use rinko::ask::{self, Answer};
use rinko::project::{Mistake, skip_checks};
use rinko::session::{self, Ask, News, Settings};
use rinko::talk;

/// Reading a project takes a fifth less time than with the system's own.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const HELP: &str = "Runs a Rust project and changes it while it runs.

    rinko run [folder] [--bin name] [--features a,b] [--talk] [-- arguments for the program]

Save a file of the project: the running program goes on with the new code.

--talk  for a program that runs Rinko: says everything as JSON, one line each,
        and takes lines such as {\"set_text\":{\"file\":\"src/main.rs\",\"text\":\"…\"}}

    rinko ask <words>

Asks the program that runs live in this folder. Several with commas between,
in quotes: rinko ask \"press playAgain, wait 0.5, picture look.png\"

status       whether it runs, its mistakes, its last panic
start again  with everything it holds forgotten
stop         ends a function that does not end
wait <seconds>

A program with TurboDot also answers:
page, page <name>            what is on the open page, with names and places
press <name>, press <x>,<y>  a box by its name in the .gogo file, its words or its place
type <text>, key <key>       such as key Ctrl+S
picture <file.png>           the window as it is now";

fn main() -> ExitCode {
    if let Some(code) = skip_checks() {
        return code;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some((_, words)) = args.split_first().filter(|(first, words)| *first == "ask" && !words.is_empty()) {
        return tell_answer(ask::ask(Path::new("."), words));
    }
    let Some(settings) = settings_of(args) else {
        eprintln!("{HELP}");
        return ExitCode::from(2);
    };
    let ended: Result<i32, String> = match settings.reads_output {
        true => session::run(settings, Some(asks()), say),
        false => session::run(settings, None, show),
    };
    match ended {
        Ok(code) => ExitCode::from(code as u8),
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Prints the answer. It ends well when what was asked for is done.
fn tell_answer(answer: Result<Answer, String>) -> ExitCode {
    match answer {
        Ok(Answer { text, is_done }) => {
            println!("{text}");
            if is_done { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// `None`: the arguments are not understood.
fn settings_of(args: Vec<String>) -> Option<Settings> {
    let mut parts = args.splitn(2, |arg| arg == "--");
    let own: &[String] = parts.next()?;
    let mut settings = Settings { program_args: parts.next().unwrap_or_default().to_vec(), skipper: std::env::current_exe().ok(), ..Settings::default() };
    settings.options.folder = ".".into();
    let mut rest = own.strip_prefix(&["run".to_string()])?.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--bin" => settings.options.program = Some(rest.next()?.clone()),
            "--features" => settings.options.features.extend(rest.next()?.split(',').map(str::to_string)),
            "--talk" => (settings.reads_output, settings.outlives_program) = (true, true),
            folder if !folder.starts_with('-') => settings.options.folder = folder.into(),
            _ => return None,
        }
    }
    Some(settings)
}

/// What comes in on standard input. Its end is the end of who runs Rinko.
fn asks() -> Receiver<Ask> {
    let (to, from) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(ask) = talk::ask_of(&line) {
                _ = to.send(ask);
            }
        }
        _ = to.send(Ask::Quit);
    });
    from
}

fn say(news: News) {
    let mut out = std::io::stdout().lock();
    _ = writeln!(out, "{}", talk::line_of(&news)).and_then(|()| out.flush());
}

fn show(news: News) {
    match news {
        News::Step(step) => eprintln!("rinko {step}"),
        News::Started { seconds } => eprintln!("rinko started the program after {seconds:.1} s"),
        News::ChangesWait(Some(_)) => {}
        News::ChangesWait(None) => eprintln!("rinko has read the project: a change shows from now on"),
        News::Changed { functions, milliseconds } => eprintln!("rinko changed {functions} functions in {milliseconds:.1} ms"),
        News::StartsAgain { changed, why } => {
            let changed: String = if changed.is_empty() { String::new() } else { format!("{} changed, and ", changed.join(", ")) };
            eprintln!("rinko starts the program again: {changed}{why}");
        }
        News::Mistakes { mistakes, is_held } => {
            mistakes.iter().for_each(show_mistake);
            match (mistakes.is_empty(), is_held) {
                (true, _) => eprintln!("rinko: no mistakes any more"),
                (false, true) => eprintln!("rinko keeps the program as it is until this is fixed"),
                (false, false) => {}
            }
        }
        News::Printed { line, .. } => println!("{line}"),
        News::Panicked(panic) => {
            for (name, file, line) in &panic.calls {
                eprintln!("    {name} ({}:{line})", shown(Path::new(file)));
            }
        }
        News::Ended { code: Some(0) } => {}
        News::Ended { code } => eprintln!("rinko: the program ended{}. Save a change to start it again.", code.map(|code| format!(" with {code}")).unwrap_or_default()),
        News::Failed(why) => eprintln!("rinko: {why}"),
    }
}

fn show_mistake(mistake: &Mistake) {
    let Mistake { file, line, column, text, function, is_limit } = mistake;
    let place: String = if *line == 0 { String::new() } else { format!("{}:{line}:{column}: ", shown(file)) };
    let of: String = function.as_deref().map(|name| format!(" (in `{name}`)")).unwrap_or_default();
    match is_limit {
        true => eprintln!("{place}Rinko can't run {text}{of}"),
        false => eprintln!("{place}{text}{of}"),
    }
}

/// From the folder the person is in.
fn shown(file: &Path) -> String {
    let here: Option<PathBuf> = std::env::current_dir().ok();
    here.and_then(|here| file.strip_prefix(here).ok()).unwrap_or(file).display().to_string()
}
