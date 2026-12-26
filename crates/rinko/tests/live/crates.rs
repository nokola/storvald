//! `Cargo.toml` and what cargo builds change while the program runs.

use std::time::Instant;

use rinko::session::Settings;

use super::files::{Saved, TIME_TO_ASK};
use super::*;

const MAIN: &str = r#"
fn main() {
    let mut at: u32 = 0;
    loop {
        at += 1;
        say(at);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn say(at: u32) {
    println!("at = {at}");
}
"#;

#[test]
fn a_crate_of_ones_own_joins_and_the_program_goes_on() {
    let name: &str = "live-own-crate";
    let project = Saved::start(name, MAIN, &[]);
    let before: u32 = project.until_shown("at =");

    // `Cargo.toml` first: the crate is not there yet.
    project.save("Cargo.toml", &manifest(name, "units = { path = \"units\" }\n"));
    let mistakes = project.mistakes();
    assert!(mistakes.len() == 1 && mistakes[0].file.ends_with("Cargo.toml") && mistakes[0].line == 7 && mistakes[0].text.contains("`units`"), "{mistakes:?}");
    project.save("units/Cargo.toml", &package("units"));
    project.save("units/src/lib.rs", "pub fn meters(at: u32) -> String {\n    format!(\"{at} m\")\n}\n");
    project.until_fixed();
    project.save("src/main.rs", &MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {}\", units::meters(at))"));
    let after: u32 = project.until_shown(" m");
    assert!(after > before);
    project.replace("units/src/lib.rs", " m\"", " km\"");
    project.until_shown(" km");

    // A mistake in it, and it is put back.
    project.save("Cargo.toml", &manifest(name, "units = = { path = \"units\" }\n"));
    let mistakes = project.mistakes();
    assert_eq!((mistakes[0].line, mistakes[0].column, mistakes[0].text.as_str()), (7, 9, "extra `=`, expected nothing"), "{mistakes:?}");
    project.replace("units/src/lib.rs", " km\"", " miles\"");
    project.until_shown(" miles");
    project.save("Cargo.toml", &manifest(name, "units = { path = \"units\" }\n"));
    project.until_fixed();

    // A feature of one's own.
    project.save("src/main.rs", &MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {}\", if cfg!(feature = \"loud\") { \"LOUD\" } else { \"quiet\" })"));
    project.until_shown("quiet");
    let with_feature: String = format!("{}\n[features]\ndefault = [\"loud\"]\nloud = []\n", manifest(name, "units = { path = \"units\" }\n"));
    project.save("Cargo.toml", &with_feature);
    assert!(project.until_shown("LOUD") > after);

    // And off while Rinko runs it: the program starts again.
    project.save("Cargo.toml", &format!("{with_feature}[package.metadata.rinko]\ndefault-features = false\n"));
    let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::Mistakes { .. } | News::Failed(_)));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "`default-features` changed in `Cargo.toml`"), "{news:?}");
    project.until_shown("quiet");
}

#[test]
fn a_new_dependency_is_built_and_the_program_starts_again_with_it() {
    let name: &str = "live-dependency";
    let project = Saved::start(name, MAIN, &[]);
    project.until_shown("at =");
    project.save("Cargo.toml", &manifest(name, "itoa = \"1\"\n"));
    project.save("src/main.rs", &MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {}\", itoa::Buffer::new().format(at + 1_000))"));
    let mut waits: u32 = 0;
    let news = project.live.until(TIME_TO_START, |news| {
        waits += u32::from(matches!(news, News::ChangesWait(Some(_))));
        matches!(news, News::StartsAgain { .. } | News::Mistakes { .. } | News::Failed(_))
    });
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "your app now uses `itoa`"), "{news:?}");
    assert!(waits > 0);
    project.until_shown("at = 1 1001");
    project.save("Cargo.toml", &manifest(name, "no-such-crate-of-ours = \"1\"\n"));
    let mistakes = project.mistakes();
    assert!(mistakes[0].line == 7 && mistakes[0].text.contains("no-such-crate-of-ours"), "{mistakes:?}");
}

/// Red when the program ends for a start with a function that does not compile, or
/// never starts again.
#[test]
fn the_program_goes_on_until_the_source_compiles_and_then_starts_again() {
    let name: &str = "live-waits-for-fix";
    let project = Saved::start(name, MAIN, &[]);
    project.until_shown("at =");
    let with_itoa: String = manifest(name, "itoa = \"1\"\n");
    let changes: [(String, &str, bool); 3] = [
        (with_itoa.clone(), "your app now uses `itoa`", true),
        (format!("{with_itoa}[package.metadata.rinko]\ndefault-features = false\n"), "`default-features` changed in `Cargo.toml`", true),
        (with_itoa, "`default-features` changed in `Cargo.toml`", false),
    ];
    for (at, (cargo, why, is_saved)) in changes.iter().enumerate() {
        let edit = |text: &str| match is_saved {
            true => project.save("src/main.rs", text),
            false => project.live.asks.send(Ask::SetText { file: project.live.folder.join("src/main.rs"), text: text.to_string() }).unwrap(),
        };
        edit(&MAIN.replace("{at}\")", "{at}\"); let wide: u32 = \"one\""));
        assert!(project.mistakes()[0].text.contains("u32"));
        project.save("Cargo.toml", cargo);
        let (mut is_reading, mut is_held): (bool, bool) = (false, false);
        project.live.until(TIME_TO_ASK, |news| match news {
            News::StartsAgain { .. } | News::Failed(_) | News::Panicked(_) | News::Ended { .. } => panic!("{why}: {news:?}"),
            News::ChangesWait(Some(_)) => {
                is_reading = true;
                false
            }
            News::Mistakes { mistakes, is_held: told } => {
                is_held = *told && mistakes.len() == 1;
                false
            }
            News::ChangesWait(None) => is_reading,
            _ => false,
        });
        assert!(is_held, "{why}");
        // Another edit, and the mistake is still there.
        edit(&MAIN.replace("{at}\")", "{at}!\"); let wide: u32 = \"one\""));
        project.mistakes();
        project.until_shown("at =");
        edit(&MAIN.replace("at = {at}", &format!("at = {{at}} fixed {at}")));
        let news = project.live.until(TIME_TO_ASK, |news| matches!(news, News::StartsAgain { .. } | News::Changed { .. } | News::Failed(_) | News::Ended { .. }));
        assert!(matches!(&news, News::StartsAgain { why: told, .. } if told == why), "{news:?}");
        project.until_shown(&format!(" fixed {at}"));
    }
}

#[test]
fn a_build_script_changes_and_what_it_sets_shows() {
    let script = |word: &str| format!("fn main() {{\n    println!(\"cargo::rustc-env=WORD={word}\");\n    println!(\"cargo::rerun-if-changed=data\");\n    println!(\"cargo::rerun-if-changed=not-there.txt\");\n    let text = std::fs::read_to_string(\"data/set.txt\").unwrap();\n    println!(\"cargo::rustc-env=TEXT={{}}\", text.trim());\n    assert!(!text.contains(\"bad\"), \"set.txt is bad\");\n}}\n");
    let main: String = MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {} {}\", env!(\"WORD\"), env!(\"TEXT\"))");
    let project = Saved::start("live-script", &main, &[("build.rs", &script("one")), ("data/set.txt", "salt")]);
    let before: u32 = project.until_shown("one salt");
    project.save("data/set.txt", "foam");
    project.until_shown("one foam");
    project.save("build.rs", &script("two"));
    assert!(project.until_shown("two foam") > before);
    project.save("data/set.txt", "bad");
    let mistakes = project.mistakes();
    assert_eq!((mistakes[0].line, mistakes[0].text.as_str()), (7, "set.txt is bad"), "{mistakes:?}");
    assert!(mistakes[0].file.ends_with("build.rs"));
    project.save("data/set.txt", "wind");
    project.until_shown("two wind");
    project.save("build.rs", "fn main() {\n    let word: u32 = \"three\";\n}\n");
    let mistakes = project.mistakes();
    assert!(mistakes[0].file.ends_with("build.rs") && mistakes[0].line == 2 && mistakes[0].text == "mismatched types", "{mistakes:?}");
}

/// A project that has its crate `units` compiled, such as TurboDot for who works on
/// it. `change`: what is other than `Live::begin` has it.
fn with_compiled_units(name: &str, change: impl FnOnce(&mut Settings)) -> Saved {
    let main: String = MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {}\", units::word())");
    let dependencies: &str = "units = { path = \"units\" }\n\n[package.metadata.rinko]\ncompiled = [\"units\"]\n";
    Saved { live: Live::begin_with(name, &main, dependencies, change) }
}

const UNITS: &str = "pub fn word() -> String {\n    format!(\"{} meters\", words::word())\n}\n";

fn words(word: &str) -> String {
    format!("pub fn word() -> &'static str {{\n    \"{word}\"\n}}\n")
}

/// Writes `units`, and `words`, which it uses. No player was built with them yet.
fn write_units(name: &str) {
    forget_players(name);
    let units: String = format!("{}\n[dependencies]\nwords = {{ path = \"../words\" }}\n", package("units"));
    write_all(&folder_of(name), &[("units/Cargo.toml", &units), ("units/src/lib.rs", UNITS), ("words/Cargo.toml", &package("words")), ("words/src/lib.rs", &words("one"))]);
}

fn until_live(project: &Saved, name: &str) {
    project.live.until(TIME_TO_ASK, |news| matches!(news, News::GoesLive(names) if *names == [name]));
}

fn until_started_for(project: &Saved, name: &str) {
    let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::Failed(_)));
    assert!(matches!(&news, News::StartsAgain { why, .. } if *why == format!("you changed `{name}`, and your next changes there will show at once")), "{news:?}");
}

/// Red when each save there has cargo compile the crate, and the program start
/// again.
#[test]
fn a_compiled_crate_goes_live_at_its_first_change_and_stays_so() {
    let name: &str = "live-compiled";
    write_units(name);
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.until_shown("one meters");

    project.save("words/src/lib.rs", &words("two").replace("\"two\"", "2"));
    until_live(&project, "words");
    let mistakes = project.mistakes();
    assert!(mistakes.len() == 1 && mistakes[0].file.ends_with("words/src/lib.rs") && mistakes[0].line == 2, "{mistakes:?}");
    project.save("words/src/lib.rs", &words("two"));
    until_started_for(&project, "words");
    let started: u32 = project.until_shown("two meters");

    // What uses it is live too.
    project.replace("units/src/lib.rs", "meters", "miles");
    project.until_shown("two miles");
    project.replace("words/src/lib.rs", "two", "three");
    assert!(project.until_shown("three miles") > started);
    drop(project);

    // At the next start too.
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.replace("words/src/lib.rs", "three", "four");
    project.until_shown("four miles");
}

/// Red when code calls a function that only the compiled crate had. It is made while
/// the program without the crate is built, and nothing in the name of a C function
/// says whose it is.
#[test]
fn a_compiled_crate_with_a_c_function_goes_live() {
    let name: &str = "live-compiled-c-function";
    write_units(name);
    let words = |word: &str| format!("#[unsafe(no_mangle)]\npub extern \"C\" fn rinko_test_length() -> usize {{\n    {word:?}.len()\n}}\n\npub fn word() -> String {{\n    format!(\"{word} {{}}\", rinko_test_length())\n}}\n");
    write(&folder_of(name).join("words/src/lib.rs"), &words("one"));
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.save("words/src/lib.rs", &words("three"));
    until_started_for(&project, "words");
    project.until_shown("three 5 meters");
}

/// Red when the program runs from another folder once a crate went live: one that
/// keeps files beside itself comes back without them.
#[test]
fn a_program_finds_what_lies_beside_it_after_a_compiled_crate_goes_live() {
    let name: &str = "live-compiled-beside";
    write_units(name);
    write(&target_of(&folder_of(name)).join("rinko/player").join(name).join("kept.txt"), "kept");
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.replace("src/main.rs", "units::word()", "units::word() + \" \" + &std::fs::read_to_string(std::env::current_exe().unwrap().with_file_name(\"kept.txt\")).unwrap()");
    project.until_shown("one meters kept");
    project.save("words/src/lib.rs", &words("two"));
    until_started_for(&project, "words");
    project.until_shown("two meters kept");
}

/// Red when the crate stays live for ever, or the program starts again for it.
#[test]
fn a_crate_that_went_live_is_compiled_quietly_for_the_next_start() {
    let name: &str = "live-compiled-again";
    write_units(name);
    let project = with_compiled_units(name, |settings| settings.compiles_after = Some(Duration::from_millis(100)));
    project.live.until_ready();
    project.save("words/src/lib.rs", &words("two"));
    until_started_for(&project, "words");
    project.until_shown("two meters");

    let note: PathBuf = target_of(&project.live.folder).join("rinko/player").join(name).join("made-of.txt");
    let changed_at = |path: &Path| std::fs::metadata(path).and_then(|about| about.modified()).unwrap();
    let until_compiled = |source: &str| {
        let (source, started): (PathBuf, Instant) = (folder_of(name).join(source), Instant::now());
        while changed_at(&note) < changed_at(&source) || std::fs::read_to_string(&note).unwrap().starts_with("over") {
            assert!(started.elapsed() < TIME_TO_ASK, "nobody compiled it");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    until_compiled("words/src/lib.rs");
    project.replace("units/src/lib.rs", "meters", "miles");
    project.until_shown("two miles");
    // One that ends halfway leaves both live at the next start.
    until_compiled("units/src/lib.rs");
    drop(project);

    // `units` is live at the next start, and `words` is not.
    write(&folder_of(name).join("units/src/lib.rs"), &UNITS.replace("meters", "yards"));
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.replace("units/src/lib.rs", "yards", "feet");
    project.until_shown("two feet");
    project.save("words/src/lib.rs", &words("three"));
    until_started_for(&project, "words");
    project.until_shown("three feet");
}

/// Red when Rinko makes code of what only rustc can compile.
#[test]
fn a_compiled_crate_with_assembly_is_compiled_at_each_change() {
    let name: &str = "live-assembly";
    let units = |word: &str| format!("#[inline(never)]\npub fn word() -> &'static str {{\n    // SAFETY: it does nothing.\n    unsafe {{ std::arch::asm!(\"nop\") }};\n    \"{word}\"\n}}\n");
    forget_players(name);
    write_all(&folder_of(name), &[("units/Cargo.toml", &package("units")), ("units/src/lib.rs", &units("one"))]);
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    for word in ["two", "three"] {
        project.save("units/src/lib.rs", &units(word));
        let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::GoesLive(_) | News::Failed(_)));
        assert!(matches!(&news, News::StartsAgain { why, .. } if why == "the crates your app uses were rebuilt"), "{news:?}");
        project.until_shown(word);
    }
}

/// Red when such a crate goes live: it names functions that the program does not have,
/// which holds Rinko's own `rinko-player`.
#[test]
fn a_crate_with_another_player_crate_is_compiled_at_each_change() {
    let name: &str = "live-other-player";
    let units = |word: &str| format!("pub fn word() -> &'static str {{\n    if rinko_player::connect().is_some() {{ \"{word}\" }} else {{ \"alone\" }}\n}}\n");
    let old_player: String = package("rinko-player").replace("0.1.0", "0.0.9");
    forget_players(name);
    write_all(&folder_of(name), &[("units/Cargo.toml", &format!("{}\n[dependencies]\nrinko-player = {{ path = \"../player\" }}\n", package("units"))), ("units/src/lib.rs", &units("one")), ("player/Cargo.toml", &old_player), ("player/src/lib.rs", "pub fn connect() -> Option<()> {\n    None\n}\n")]);
    let project = with_compiled_units(name, |_| {});
    project.live.until_ready();
    project.until_shown("one");
    project.save("units/src/lib.rs", &units("two"));
    let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::GoesLive(_) | News::Failed(_)));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "the crates your app uses were rebuilt"), "{news:?}");
    project.until_shown("two");
}

/// Red when what a build script writes is made with the crate as it was at the
/// start.
#[test]
fn a_build_script_is_built_again_with_a_live_crate_of_its_own() {
    let script: &str = "fn main() {\n    let folder = std::path::PathBuf::from(std::env::var(\"OUT_DIR\").unwrap());\n    std::fs::write(folder.join(\"sign.rs\"), format!(\"pub const SIGN: &str = {:?};\\n\", signs::sign())).unwrap();\n    println!(\"cargo::rerun-if-changed=build.rs\");\n}\n";
    let signs = |sign: &str| format!("pub fn sign() -> &'static str {{\n    \"{sign}\"\n}}\n");
    let main: String = format!("include!(concat!(env!(\"OUT_DIR\"), \"/sign.rs\"));\n{}", MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {SIGN} {}\", signs::sign())"));
    let dependencies: &str = "signs = { path = \"signs\" }\n\n[build-dependencies]\nsigns = { path = \"signs\" }\n";
    let project = Saved::start_with("live-script-crate", &main, dependencies, &[("build.rs", script), ("signs/Cargo.toml", &package("signs")), ("signs/src/lib.rs", &signs("salt"))]);
    let before: u32 = project.until_shown("salt salt");
    project.save("signs/src/lib.rs", &signs("foam"));
    assert!(project.until_shown("foam foam") > before);
}

/// Red when the new crates get the old source first: it can call what they have
/// no more, and the program panics before the new source comes.
#[test]
fn crates_and_source_that_changed_while_no_rinko_ran_come_together() {
    let name: &str = "live-both";
    let write = |function: &str| {
        let main: String = MAIN.replace("println!(\"at = {at}\")", &format!("println!(\"at = {{at}} {{}}\", units::{function}())"));
        write_all(&folder_of(name), &[("units/Cargo.toml", &package("units")), ("units/src/lib.rs", &format!("pub fn {function}() -> &'static str {{\n    \"{function}\"\n}}\n"))]);
        Live::begin(name, &main, &(with_window() + "units = { path = \"units\" }\n\n[package.metadata.rinko]\ncompiled = [\"units\"]\n"))
    };
    let live = write("before");
    live.until_ready();
    live.until_printed("before");
    drop(live);
    let live = write("after");
    live.until(TIME_TO_START, |news| match news {
        News::Panicked(_) | News::Ended { .. } | News::Failed(_) => panic!("{news:?}"),
        News::Printed { line, .. } => line.contains("after"),
        _ => false,
    });
}
