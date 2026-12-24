//! `rinko run` runs a Rust project, and has it change as its files are saved.
//! `rinko test` runs its tests. `rinko ask` asks the program that runs there.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};

use rinko::ask::{self, Answer};
use rinko::build_folder::BuildFolder;
use rinko::project::skip_checks;
use rinko::session::{self, Ask, News, Settings};
use rinko::{shown, talk, testing};

/// Reading a project takes a fifth less time than with the system's own.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const HELP: &str = "Runs a Rust project, or its tests, and takes in what you save.

    rinko run [folder] [--bin name] [--features a,b] [--talk] [-- arguments for the program]
    rinko test [folder] [part of a name] [-p package] [--features a,b] [--once] [--talk]

run     The running program goes on with the new code.
test    After each save, the tests run that reach what changed.

--once  runs the tests once, and ends as `cargo test` does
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
    let ended: Option<ExitCode> = match args.split_first().map(|(command, args)| (command.as_str(), args)) {
        Some(("run", args)) => settings_of(args).map(run),
        Some(("test", args)) => test_settings_of(args).map(|(settings, talks)| test(settings, talks)),
        Some(("ask", words)) if !words.is_empty() => Some(tell_answer(ask::ask(Path::new("."), words))),
        _ => None,
    };
    ended.unwrap_or_else(|| {
        eprintln!("{HELP}\n\n{}", about_build_folder());
        ExitCode::from(2)
    })
}

fn run(settings: Settings) -> ExitCode {
    let ended: Result<i32, String> = match settings.reads_output {
        true => session::run(settings, Some(asks(talk::ask_of, Ask::Quit)), |news| say(talk::line_of(&news))),
        false => session::run(settings, None, show),
    };
    match ended {
        Ok(code) => ExitCode::from(code as u8),
        Err(why) => failed(&why),
    }
}

/// `talks`: for a program that runs Rinko.
fn test(settings: testing::Settings, talks: bool) -> ExitCode {
    let tests: Mutex<Vec<testing::ShownTest>> = Mutex::default();
    let ended: Result<bool, String> = match talks {
        true => {
            // One round needs no asks, and does not end with who sends them.
            let asks = (!settings.runs_once).then(|| asks(testing::ask_of, testing::Ask::Quit));
            testing::run(settings, asks, |news| say(testing::line_of(&news)))
        }
        false => testing::run(settings, None, |news| testing::show(news, &tests)),
    };
    match ended {
        Ok(true) => ExitCode::SUCCESS,
        // As `cargo test` ends.
        Ok(false) => ExitCode::from(101),
        Err(why) => failed(&why),
    }
}

fn failed(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::FAILURE
}

/// Where the crates are that every project uses, and how much room they take.
fn about_build_folder() -> String {
    let folder = match BuildFolder::of_user(&|| ()) {
        Ok(folder) => folder,
        Err(why) => return why,
    };
    let size: String = match folder.size_bytes() {
        Some(bytes) if bytes >= 1_000_000_000 => format!(" ({:.1} GB)", bytes as f64 / 1e9),
        Some(bytes) => format!(" ({} MB)", bytes / 1_000_000),
        None => String::new(),
    };
    format!("The crates of your projects are built in {}{size}. Rinko deletes what no project used for 30 days.", folder.path().display())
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
fn settings_of(args: &[String]) -> Option<Settings> {
    let mut parts = args.splitn(2, |arg| arg == "--");
    let own: &[String] = parts.next()?;
    let mut settings = Settings { program_args: parts.next().unwrap_or_default().to_vec(), skipper: std::env::current_exe().ok(), ends_process: true, ..Settings::default() };
    settings.options.folder = ".".into();
    let mut rest = own.iter();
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

/// Whether it talks, too. `None`: the arguments are not understood.
fn test_settings_of(args: &[String]) -> Option<(testing::Settings, bool)> {
    let mut settings = testing::Settings { skipper: std::env::current_exe().ok(), ends_process: true, ..testing::Settings::default() };
    settings.options.folder = ".".into();
    let (mut talks, mut has_folder): (bool, bool) = (false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-p" => settings.options.packages.push(rest.next()?.clone()),
            "--features" => settings.options.features.extend(rest.next()?.split(',').map(str::to_string)),
            "--once" => settings.runs_once = true,
            "--talk" => talks = true,
            folder if !has_folder && Path::new(folder).join("Cargo.toml").exists() => (settings.options.folder, has_folder) = (folder.into(), true),
            part if !part.starts_with('-') && settings.part_of_name.is_none() => settings.part_of_name = Some(part.to_string()),
            _ => return None,
        }
    }
    Some((settings, talks))
}

/// What comes in on standard input. Its end is the end of who runs Rinko.
fn asks<T: Send + 'static>(ask_of: fn(&str) -> Option<T>, quit: T) -> Receiver<T> {
    let (to, from) = mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Some(ask) = ask_of(&line) {
                _ = to.send(ask);
            }
        }
        _ = to.send(quit);
    });
    from
}

fn say(line: String) {
    let mut out = std::io::stdout().lock();
    _ = writeln!(out, "{line}").and_then(|()| out.flush());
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
            mistakes.iter().for_each(shown::mistake);
            match (mistakes.is_empty(), is_held) {
                (true, _) => eprintln!("rinko: no mistakes any more"),
                (false, true) => eprintln!("rinko keeps the program as it is until this is fixed"),
                (false, false) => {}
            }
        }
        News::Printed { line, .. } => println!("{line}"),
        News::Panicked(panic) => {
            for (name, file, line) in &panic.calls {
                eprintln!("    {name} ({}:{line})", shown::path(Path::new(file)));
            }
        }
        News::Ended { code: Some(0) } => {}
        News::Ended { code } => eprintln!("rinko: the program ended{}. Save a change to start it again.", code.map(|code| format!(" with {code}")).unwrap_or_default()),
        News::Failed(why) => eprintln!("rinko: {why}"),
    }
}
