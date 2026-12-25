//! `Cargo.toml` and what cargo builds change while the program runs.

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
    project.until_mended();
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
    project.until_mended();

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
    let name: &str = "live-waits-for-mend";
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
        edit(&MAIN.replace("at = {at}", &format!("at = {{at}} mended {at}")));
        let news = project.live.until(TIME_TO_ASK, |news| matches!(news, News::StartsAgain { .. } | News::Changed { .. } | News::Failed(_) | News::Ended { .. }));
        assert!(matches!(&news, News::StartsAgain { why: told, .. } if told == why), "{news:?}");
        project.until_shown(&format!(" mended {at}"));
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

/// Such as TurboDot, for who works on it and runs an app with it.
#[test]
fn a_crate_that_runs_compiled_is_built_again_when_its_source_changes() {
    let engine = |word: &str| format!("pub fn word() -> &'static str {{\n    \"{word}\"\n}}\n");
    let main: String = MAIN.replace("println!(\"at = {at}\")", "println!(\"at = {at} {}\", units::word())");
    let dependencies: &str = "units = { path = \"units\" }\n\n[package.metadata.rinko]\ncompiled = [\"units\"]\n";
    let project = Saved::start_with("live-engine", &main, dependencies, &[("units/Cargo.toml", &package("units")), ("units/src/lib.rs", &engine("one"))]);
    project.until_shown("one");
    project.save("units/src/lib.rs", &engine("two").replace("\"two\"", "2"));
    let mistakes = project.mistakes();
    assert!(mistakes[0].file.ends_with("units/src/lib.rs") && mistakes[0].line == 2 && mistakes[0].text == "mismatched types", "{mistakes:?}");
    project.save("units/src/lib.rs", &engine("two"));
    let news = project.live.until(TIME_TO_START, |news| matches!(news, News::StartsAgain { .. } | News::Failed(_)));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "the crates your app uses were rebuilt"), "{news:?}");
    project.until_shown("two");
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
