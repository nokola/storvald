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
    drop(Live::start("live-again", &first));

    let mut live = Live::begin("live-again", &first, "");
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
    let mut live = Live::begin("live-again", &now, "");
    assert!(runs_at_once(&live));
    live.until_printed("counted on = 1 by 1");
    live.edit("counted on = {} by {}", "steps = {} by {}");
    live.until_read();
    assert!(number_in(&live.until_printed("steps = ")) > 1, "it did not start again");
    drop(live);

    // What was not saved is not kept. What changed while no Rinko ran starts the
    // program again.
    let changed: String = now.replace("counted on", "changed");
    let live = Live::begin("live-again", &changed, "");
    assert!(runs_at_once(&live));
    live.until_printed("counted on = 1 by 1");
    live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. }));
    live.until_printed("changed = 1 by 1");
    drop(live);

    // A mistake in it is told of, and the program runs on.
    let live = Live::begin("live-again", &changed.replace("counter.step", "counter.steps"), "");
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
    let from = |first: u32, step: u32| {
        let counter: String = COUNTER.replace("Counter { at: 0 }", "Counter::new()").replace("counter.at += 1", &format!("counter.at += {step}"));
        format!("{counter}\nimpl Counter {{\n    #[inline(never)]\n    fn new() -> Counter {{\n        Counter {{ at: {first} }}\n    }}\n}}\n")
    };
    // Whatever ran here last.
    drop(Live::start(project, &from(0, 1)));

    let starts_again = |source: String, line: &str| {
        let live = Live::begin(project, &source, "");
        assert!(runs_at_once(&live));
        let News::StartsAgain { changed, why } = live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. })) else { unreachable!() };
        assert_eq!((changed.len(), why.as_str()), (0, "your code changed since the last run"));
        live.until_printed(line);
    };
    // `Counter::new`, then `main`.
    starts_again(from(5000, 1), "counted = 5001");
    starts_again(from(5000, 100), "counted = 5100");

    // More lines above change nothing that the program does.
    let live = Live::begin(project, &format!("// The program.\n{}", from(5000, 100)), "");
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
    let live = Live::start("live-other-page", &source);
    live.until_printed("first = ");
    drop(live);

    write_title("second");
    let live = Live::begin("live-other-page", &source, "");
    assert!(runs_at_once(&live));
    until_read_without_a_start(&live);
    assert!(number_in(&live.until_printed("second = ")) > 1);
}

fn until_read_without_a_start(live: &Live) {
    live.until(TIME_TO_START, |news| {
        assert!(!matches!(news, News::StartsAgain { .. }), "{news:?}");
        matches!(news, News::ChangesWait(None))
    });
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
