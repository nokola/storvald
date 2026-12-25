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

/// The text on disk as well, as an editor that saves.
fn save(live: &mut Live, old: &str, new: &str) {
    assert_eq!(live.source.matches(old).count(), 1, "`{old}`");
    live.source = live.source.replace(old, new);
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
    // Saved while the project is read: a type changes.
    save(&mut live, "    at: u32,\n", "    at: u32,\n    step: u32,\n");
    save(&mut live, "Counter { at: 0 }", "Counter { at: 0, step: 1 }");
    save(&mut live, "println!(\"counted = {}\", counter.at);", "println!(\"counted on = {} by {}\", counter.at, counter.step);");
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

    // What was not saved is not kept. What changed while no Rinko ran comes
    // into the program that runs.
    let changed: String = now.replace("counted on", "changed");
    let live = Live::begin("live-again", &changed, "");
    assert!(runs_at_once(&live));
    live.until_printed("counted on = 1 by 1");
    live.until_read();
    assert!(number_in(&live.until_printed("changed = ")) > 1, "it did not start again");
    drop(live);

    // A mistake in it is told of, and the program runs on.
    let live = Live::begin("live-again", &changed.replace("counter.step", "counter.steps"), "");
    assert!(runs_at_once(&live));
    live.until(TIME_TO_START, |news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.len() == 1));
    live.until_read();
    live.until_printed("changed = ");
}

/// `main` runs once: what changed in it while no Rinko ran would never show in
/// the program from last time.
#[test]
fn a_main_that_changed_meanwhile_runs_from_its_first_line() {
    let project = "live-other-main";
    let from = |first: u32| COUNTER.replace("Counter { at: 0 }", &format!("Counter {{ at: {first} }}"));
    // Whatever ran last here, this one does then.
    for first in [0, 1000] {
        drop(Live::start(project, &from(first)));
        let live = Live::begin(project, &from(first), "");
        assert!(runs_at_once(&live));
        live.until_printed(&format!("counted = {}", first + 1));
    }

    // More lines above it change nothing that it does.
    let live = Live::begin(project, &format!("// The program.\n{}", from(1000)), "");
    assert!(runs_at_once(&live));
    live.until(TIME_TO_START, |news| {
        assert!(!matches!(news, News::StartsAgain { .. }), "{news:?}");
        matches!(news, News::ChangesWait(None))
    });
    drop(live);

    let live = Live::begin(project, &from(5000), "");
    assert!(runs_at_once(&live));
    let News::StartsAgain { why, .. } = live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. })) else { unreachable!() };
    assert_eq!(why, "`main` changed since the last run");
    live.until_printed("counted = 5001");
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
