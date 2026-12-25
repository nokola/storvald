//! A second start: the program from last time, and the project behind it.

use super::*;

const COUNTER: &str = r#"
struct Counter {
    at: u32,
}

fn say(counter: &Counter) {
    println!("counted = {}", counter.at);
}

fn main() {
    let mut counter = Counter { at: 0 };
    loop {
        counter.at += 1;
        say(&counter);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

/// Puts each second text in the place of the first, and saves once.
fn save(live: &mut Live, changes: &[(&str, &str)]) {
    for (old, new) in changes {
        assert_eq!(live.source.matches(old).count(), 1, "`{old}`");
        live.source = live.source.replace(old, new);
    }
    std::fs::write(live.folder.join("src/main.rs"), &live.source).unwrap();
}

/// The first news: whether the program from last time runs.
fn runs_at_once(live: &Live) -> bool {
    match live.until(TIME_TO_START, |_| true) {
        News::Started { seconds } => {
            println!("started after {seconds:.3} s");
            true
        }
        News::Step(_) => false,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_program_from_last_time_runs_at_once_and_takes_what_changed_meanwhile() {
    // A comment of its own: this first start is one that reads the project.
    let first: String = format!("// {:?}\n{COUNTER}", std::time::SystemTime::now());
    let window: String = with_window();
    drop(Live::start_with("live-again", &first, &window));

    let mut live = Live::begin("live-again", &first, &window);
    assert!(runs_at_once(&live));
    let before: u32 = number_in(&live.until_printed("counted ="));
    // Saved while the project is read: a type changes. Once, because the program
    // could start again between two saves.
    let new_field = ("    at: u32,\n", "    at: u32,\n    step: u32,\n");
    let its_value = ("Counter { at: 0 }", "Counter { at: 0, step: 1 }");
    let its_use = ("println!(\"counted = {}\", counter.at);", "println!(\"counted on = {} by {}\", counter.at, counter.step);");
    save(&mut live, &[new_field, its_value, its_use]);
    // `main` holds the value itself: it can only start again.
    live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. }));
    live.until_printed("counted on = 1 by 1");
    assert!(before > 0);

    // The next start has the newest code, and an editor's text shows once the
    // project is read.
    let now: String = live.source.clone();
    drop(live);
    let mut live = Live::begin("live-again", &now, &window);
    assert!(runs_at_once(&live));
    live.until_printed("counted on = 1 by 1");
    live.edit("counted on = {} by {}", "steps = {} by {}");
    live.until_read();
    assert!(number_in(&live.until_printed("steps = ")) > 1, "it did not start again");
    drop(live);

    // What was not saved is not kept. What changed while no Rinko ran starts the
    // program again.
    let changed: String = now.replace("counted on", "changed");
    let live = Live::begin("live-again", &changed, &window);
    assert!(runs_at_once(&live));
    live.until_printed("counted on = 1 by 1");
    live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. }));
    live.until_printed("changed = 1 by 1");
    drop(live);

    // A mistake in it is told of, and the program runs on.
    let live = Live::begin("live-again", &changed.replace("counter.step", "counter.steps"), &window);
    assert!(runs_at_once(&live));
    live.until(TIME_TO_START, |news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.len() == 1));
    live.until_read();
    live.until_printed("changed = ");
}

/// Red when a person who starts the program and saves at once loses what the
/// program has by then.
#[test]
fn a_save_right_after_the_start_keeps_the_values() {
    let project = "live-early-save";
    drop(Live::start(project, COUNTER));
    let mut live = Live::begin(project, COUNTER, "");
    assert!(runs_at_once(&live));
    live.until_printed("counted = 5");
    save(&mut live, &[("counted = ", "saved = ")]);
    until_read_without_a_start(&live);
    assert!(number_in(&live.until_printed("saved = ")) > 5);
}

/// Code that runs once has run by the time the change is in: `main` itself, and
/// what makes its first values.
#[test]
fn what_ran_already_runs_again_when_it_changed_meanwhile() {
    let project = "live-other-start";
    let window: String = with_window();
    let from = |first: u32, step: u32| {
        let counter: String = COUNTER.replace("Counter { at: 0 }", "Counter::new()").replace("counter.at += 1", &format!("counter.at += {step}"));
        format!("{counter}\nimpl Counter {{\n    #[inline(never)]\n    fn new() -> Counter {{\n        Counter {{ at: {first} }}\n    }}\n}}\n")
    };
    // Whatever ran here last.
    drop(Live::start_with(project, &from(0, 1), &window));

    let starts_again = |source: String, line: &str| {
        let live = Live::begin(project, &source, &window);
        assert!(runs_at_once(&live));
        let News::StartsAgain { changed, why } = live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. })) else { unreachable!() };
        assert_eq!((changed.len(), why.as_str()), (0, "your code changed since the last run"));
        live.until_printed(line);
    };
    // `Counter::new`, then `main`.
    starts_again(from(5000, 1), "counted = 5001");
    starts_again(from(5000, 100), "counted = 5100");

    // More lines above change nothing that the program does.
    let live = Live::begin(project, &format!("// The program.\n{}", from(5000, 100)), &window);
    assert!(runs_at_once(&live));
    until_read_without_a_start(&live);
}

/// A page: a build script makes Rust of it.
#[test]
fn a_page_that_changed_meanwhile_comes_into_the_program_that_runs() {
    const SCRIPT: &str = r#"fn main() {
    println!("cargo::rerun-if-changed=data/title.txt");
    let title = std::fs::read_to_string("data/title.txt").unwrap();
    let page = std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("page.rs");
    std::fs::write(page, format!("fn title() -> &'static str {{ {title:?} }}")).unwrap();
}
"#;
    let source: String = COUNTER.replace("counted = {}\", counter.at", "{} = {}\", title(), counter.at") + "\ninclude!(concat!(env!(\"OUT_DIR\"), \"/page.rs\"));\n";
    let write_title = |title: &str| write_all(&folder_of("live-other-page"), &[("build.rs", SCRIPT), ("data/title.txt", title)]);
    write_title("first");
    let window: String = with_window();
    let live = Live::start_with("live-other-page", &source, &window);
    live.until_printed("first = ");
    drop(live);

    write_title("second");
    let live = Live::begin("live-other-page", &source, &window);
    assert!(runs_at_once(&live));
    until_read_without_a_start(&live);
    assert!(number_in(&live.until_printed("second = ")) > 1);
}

/// Runs it as in a terminal, until it ends by itself. Returns the lines it printed,
/// and whether the program from last time was good enough.
fn run_to_its_end(name: &str, source: &str, dependencies: &str) -> (Vec<String>, bool) {
    let live = Live::begin_with(name, source, dependencies, |settings| settings.outlives_program = false);
    let is_from_last_time: bool = runs_at_once(&live);
    let printed = live.until_over().into_iter().filter_map(|news| match news {
        News::Printed { line, .. } => Some(line),
        News::Mistakes { mistakes, .. } => panic!("{mistakes:?}"),
        _ => None,
    });
    let lines: Vec<String> = printed.collect();
    assert_eq!(live.code(), Ok(0));
    (lines, is_from_last_time)
}

/// Red when somebody changes a tool while no Rinko runs, starts it, and sees what
/// the old code does: it ends before the project is read.
#[test]
fn a_tool_that_changed_meanwhile_never_runs_its_old_code() {
    const TOOL: &str = "fn main() {\n    println!(\"one {} {}\", include_str!(\"words.txt\").trim(), include_bytes!(\"bytes.bin\").len());\n}\n";
    let project = "live-tool";
    let write_beside = |words: &str, bytes: &str| write_all(&folder_of(project), &[("src/words.txt", words), ("src/bytes.bin", bytes)]);
    let run = |source: &str| {
        let (lines, is_from_last_time) = run_to_its_end(project, source, "");
        assert_eq!(lines.len(), 1, "{lines:?}");
        (lines[0].clone(), is_from_last_time)
    };
    write_beside("moon", "123");
    run(&format!("// {:?}\n{TOOL}", std::time::SystemTime::now()));
    assert_eq!(run(TOOL), ("one moon 3".to_string(), false));
    assert_eq!(run(TOOL), ("one moon 3".to_string(), true));

    let changed: String = TOOL.replace("one", "two");
    assert_eq!(run(&changed), ("two moon 3".to_string(), false));
    write_beside("star", "123");
    assert_eq!(run(&changed), ("two star 3".to_string(), false));
    write_beside("star", "12345");
    assert_eq!(run(&changed), ("two star 5".to_string(), false));
    assert_eq!(run(&changed), ("two star 5".to_string(), true));

    // A mistake is told at each start, until it is gone.
    let wrong: String = changed.replace("\"two", "\"three\").len() + \"two");
    for _ in 0..2 {
        let live = Live::begin_with(project, &wrong, "", |settings| settings.outlives_program = false);
        live.until(TIME_TO_START, |news| match news {
            News::Printed { line, .. } => panic!("{line}"),
            News::Mistakes { mistakes, .. } => !mistakes.is_empty(),
            _ => false,
        });
    }
    let mended: String = changed.replace("two", "four");
    assert_eq!(run(&mended), ("four star 5".to_string(), false));
}

/// One with a window starts with its old code, for the person to see something.
/// Red when it ends at once and nobody ever sees the new code.
#[test]
fn a_program_with_a_window_that_ended_too_early_starts_again_with_its_new_code() {
    const SHORT: &str = "fn main() {\n    println!(\"first one\");\n}\n";
    let project = "live-ended-early";
    let window: String = with_window();
    let run = |source: &str| run_to_its_end(project, source, &window);
    let lines = |lines: &[&str], is_from_last_time: bool| (lines.iter().map(|line| line.to_string()).collect::<Vec<_>>(), is_from_last_time);
    run(&format!("// {:?}\n{SHORT}", std::time::SystemTime::now()));
    run(SHORT);
    assert_eq!(run(SHORT), lines(&["first one"], true));
    let changed: String = SHORT.replace("first", "second");
    assert_eq!(run(&changed), lines(&["first one", "second one"], true));
    // Nothing it does is other: it does not run twice.
    assert_eq!(run(&format!("// More.\n{changed}")), lines(&["second one"], true));
}

fn until_read_without_a_start(live: &Live) {
    live.until(TIME_TO_START, |news| {
        assert!(!matches!(news, News::StartsAgain { .. }), "{news:?}");
        matches!(news, News::ChangesWait(None))
    });
}

/// Red when a program that is stopped and run again at once waits until the whole
/// project is read: the session before kept what it built only once its program
/// had saved and was gone.
#[test]
fn a_program_that_is_run_again_while_the_one_before_saves_runs_at_once() {
    const NOTES: &str = r#"
struct Notes;

impl window::App for Notes {
    fn frame(&mut self) {}
}

fn main() {
    println!("run = NOW");
    window::start(Notes);
    std::thread::sleep(std::time::Duration::from_millis(1500));
}
"#;
    let project = "live-right-away";
    // Another program than the last time this test ran.
    let source: String = NOTES.replace("NOW", &format!("{}", std::time::UNIX_EPOCH.elapsed().unwrap().as_millis()));
    let first = Live::start_in_window(project, &source);
    first.until_printed("run = ");
    first.asks.send(Ask::Quit).unwrap();
    // A process of its own takes longer to come to this.
    std::thread::sleep(Duration::from_millis(100));
    let live = Live::begin(project, &source, "window = { path = \"../live-window\" }\n");
    assert!(runs_at_once(&live));
    until_read_without_a_start(&live);
}

/// Red when Rinko takes what it writes itself for an edit: it would keep the
/// program again and again.
#[test]
fn a_program_nobody_edits_is_kept_once() {
    let live = Live::start("live-kept", COUNTER);
    let built: PathBuf = target_of(&live.folder);
    // Other tests can keep theirs in the same folder.
    let is_own = |file: &PathBuf| std::fs::read(file).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains("live-kept"));
    let written = || {
        let files = std::fs::read_dir(built.join("rinko/kept")).into_iter().flatten().flatten().map(|file| file.path());
        files.filter(is_own).filter_map(|file| file.metadata().ok()?.modified().ok()).max()
    };
    // It is kept once nothing has changed for 5 seconds.
    std::thread::sleep(Duration::from_secs(8));
    let first = written();
    std::fs::write(live.folder.join("score.txt"), "5").unwrap();
    std::thread::sleep(Duration::from_secs(8));
    assert!(first.is_some());
    assert_eq!(written(), first);
}
