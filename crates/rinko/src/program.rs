//! What `rinko` does when it is called. `rinko run` runs a Rust project, and has
//! it change as its files are saved. `rinko build` builds ahead what that needs.
//! `rinko test` runs its tests. `rinko ask` asks the program that runs there.
//!
//! In the library, because Storvald has Rinko in it: `storvald rinko run` is
//! `rinko run`.

use std::io::{BufRead, Write};
use std::num::NonZeroUsize;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use rinko_talk::{line_of, of_line};

use crate::ask::{self, Answer};
use crate::build_folder::BuildFolder;
use crate::memory;
use crate::project::{Options, cargo_args_of, folder_of_package};
pub use crate::project::skip_checks;
use crate::refusal::{or_fault, take_fault};
use crate::session::{self, Ask, Settings};
use crate::{children, testing};

const HELP: &str = "Runs a Rust project, or its tests, and takes in what you save.

    rinko run [folder] [--bin name] [--features a,b] [--no-reload] [--talk] [-- arguments for the program]
    rinko build [folder] [--bin name] [--features a,b] [--talk]
    rinko test [folder] [part of a name] [-p package] [--all-live] [--features a,b] [--once] [--test-threads n] [--talk]

run     The running program goes on with the new code.
build   Builds the crates that `run` needs, and ends. Other programs go first.
test    After each save, the tests run that reach what changed.

--no-reload  runs the program as `cargo run` does: a save changes nothing
--all-live   the tests of the workspace's packages that yours uses run too, but
             for those that are `compiled`
--once       runs the tests once, and ends as `cargo test` does
--talk       for a program that runs Rinko: says everything as JSON, one line
             each, and takes lines such as {\"set_text\":{\"file\":\"src/main.rs\",\"text\":\"…\"}}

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
at <x>,<y>                   the line of the .gogo file that wrote the box there
at <file>:<line>             where the boxes of that line of a .gogo file are
picture <file.png>           the window as it is now";

/// `Settings::compiles_after`: who works on a crate saves it again and again, and
/// each save makes a build of it useless.
const TIME_WITHOUT_CHANGES: Duration = Duration::from_secs(180);

/// Does what `args` ask for: the words after the program's name.
///
/// A first word `rinko` is passed over. Needed so that who starts Rinko calls
/// it in one way, whether it is a program of its own or is inside another.
///
/// The program's `main` asks `skip_checks` before this: Rinko has cargo start
/// that program again.
pub fn start(args: &[String]) -> ExitCode {
    memory::use_mimalloc();
    // Storvald hears by the end of its output that Rinko ended.
    rinko_player::handles::keep_own_pipes();
    let args: &[String] = if args.first().is_some_and(|word| word == "rinko") { &args[1..] } else { args };
    let ended: Option<ExitCode> = match args.split_first().map(|(command, args)| (command.as_str(), args)) {
        Some(("run", args)) => settings_of(args).map(run),
        Some(("build", args)) => settings_of(args).filter(|settings| !settings.runs_as_built).map(|settings| build(&settings)),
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
    // For a program that runs Rinko.
    let talks: bool = settings.reads_output;
    if talks && settings.runs_as_built {
        // Else its cargo goes on when who runs Rinko ends it.
        children::hold();
    }
    let run = || match talks {
        true => session::run(settings, Some(asks(of_line, Ask::Quit)), |news| say(line_of(&news))),
        false => session::run(settings, None, session::show),
    };
    let ended: Result<i32, String> = or_fault(run, "Rinko ended because of a fault in Rinko");
    print_fault();
    match ended {
        Ok(code) => ends_with(code),
        Err(why) if talks => {
            say(line_of(&session::News::Failed(why)));
            ExitCode::FAILURE
        }
        Err(why) => failed(&why),
    }
}

/// `ExitCode` holds a byte, and Windows has larger codes.
fn ends_with(code: i32) -> ExitCode {
    u8::try_from(code).map_or_else(|_| std::process::exit(code), ExitCode::from)
}

fn build(settings: &Settings) -> ExitCode {
    children::let_others_go_first();
    let talks: bool = settings.reads_output;
    if talks {
        children::hold();
        let asks: Receiver<Ask> = asks(of_line, Ask::Quit);
        std::thread::spawn(move || if asks.into_iter().any(|ask| ask == Ask::Quit) { children::end_all() });
        // It would hold up a start for as long as it takes. What is built by now
        // stays.
        let options: Options = settings.options.clone();
        std::thread::spawn(move || if options.build_folder(&|_| ()).is_ok_and(|folder| folder.until_others_wait().is_ok()) { children::end_all() });
    }
    let built: Result<(), String> = match talks {
        true => session::build(settings, |news| say(line_of(&news))),
        false => session::build(settings, session::show),
    };
    children::let_go();
    match built {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) if talks => {
            say(line_of(&session::News::Failed(why)));
            ExitCode::FAILURE
        }
        Err(why) => failed(&why),
    }
}

/// `talks`: for a program that runs Rinko.
fn test(settings: testing::Settings, talks: bool) -> ExitCode {
    let tests: Mutex<Vec<testing::ShownTest>> = Mutex::default();
    let ended: Result<bool, String> = match talks {
        true => {
            // One round needs no asks, and does not end with who sends them.
            let asks = (!settings.runs_once).then(|| asks(of_line, testing::Ask::Quit));
            testing::run(settings, asks, |news| {
                print_fault();
                say(line_of(&news));
            })
        }
        false => testing::run(settings, None, |news| {
            print_fault();
            testing::show(news, &tests);
        }),
    };
    print_fault();
    match ended {
        Ok(true) => ExitCode::SUCCESS,
        // As `cargo test` ends.
        Ok(false) => ExitCode::from(101),
        Err(why) if talks => {
            say(line_of(&testing::News::Failed(why)));
            ExitCode::FAILURE
        }
        Err(why) => failed(&why),
    }
}

/// For who fixes Rinko: what panicked.
fn print_fault() {
    take_fault().into_iter().for_each(|what| eprintln!("rinko has a fault: {what}"));
}

fn failed(why: &str) -> ExitCode {
    eprintln!("{why}");
    ExitCode::FAILURE
}

/// Where the crates are that every project uses, and how much room they take.
fn about_build_folder() -> String {
    let folder = match BuildFolder::of_user(&|_| ()) {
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
    settings.compiles_after = Some(TIME_WITHOUT_CHANGES);
    let mut rest = own.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--bin" => settings.options.program = Some(rest.next()?.clone()),
            "--features" => settings.options.features.extend(rest.next()?.split(',').map(str::to_string)),
            "--no-reload" => settings.runs_as_built = true,
            "--talk" => (settings.reads_output, settings.outlives_program) = (true, true),
            folder if !folder.starts_with('-') => settings.options.folder = folder.into(),
            _ => return None,
        }
    }
    settings.options.cargo_args = cargo_args_of(&settings.options.folder);
    Some(settings)
}

/// Whether it talks, too. `None`: the arguments are not understood.
fn test_settings_of(args: &[String]) -> Option<(testing::Settings, bool)> {
    let mut settings = testing::Settings { skipper: std::env::current_exe().ok(), ends_process: true, ..testing::Settings::default() };
    settings.options.folder = ".".into();
    // As cargo's tests do.
    settings.at_once = std::env::var("RUST_TEST_THREADS").ok().and_then(|count| count_of(&count));
    let (mut talks, mut has_folder): (bool, bool) = (false, false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-p" => settings.options.packages.push(rest.next()?.clone()),
            "--all-live" => settings.options.tests_all_live = true,
            "--features" => settings.options.features.extend(rest.next()?.split(',').map(str::to_string)),
            "--once" => settings.runs_once = true,
            "--test-threads" => settings.at_once = Some(count_of(rest.next()?)?),
            "--talk" => talks = true,
            folder if !has_folder && Path::new(folder).join("Cargo.toml").exists() => (settings.options.folder, has_folder) = (folder.into(), true),
            part if !part.starts_with('-') && settings.part_of_name.is_none() => settings.part_of_name = Some(part.to_string()),
            _ => return None,
        }
    }
    let options: &mut Options = &mut settings.options;
    // One package is tested as from its own folder: with what its `Cargo.toml`
    // wants of Rinko.
    if let [only] = options.packages.as_slice()
        && let Some(folder) = folder_of_package(&options.folder, only)
    {
        (options.folder, options.packages) = (folder, Vec::new());
    }
    options.cargo_args = cargo_args_of(&options.folder);
    Some((settings, talks))
}

fn count_of(arg: &str) -> Option<usize> {
    arg.parse::<NonZeroUsize>().ok().map(NonZeroUsize::get)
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
