//! A second start reads only the crates that the program goes by, and all of
//! them as soon as an edit may have to do with another.

use rinko::project::{Last, Mistake, Project, LeftOutWork, Update};
use rinko::session::READS_LEFT_OUT;

use super::*;

/// The program names `kit` alone. `greeting` was compiled, so nobody has to
/// know what it uses.
const CRATES: [(&str, &str, &str); 5] = [
    (
        "kit",
        "words = { path = \"../words\" }\ntones = { path = \"../tones\" }\nhush = { path = \"../hush\" }\n",
        r#"
pub trait Loud {
    fn say(&self) -> &'static str;
}

impl Loud for i32 {
    fn say(&self) -> &'static str {
        "loud"
    }
}

pub mod voices {
    pub use hush::Quiet;
}

pub fn greeting(count: u32) -> String {
    words::joined("greeting", count)
}

pub fn high() -> tones::Tone {
    tones::Tone { pitch: 9000 }
}
"#,
    ),
    ("words", "marks = { path = \"../marks\" }\n", "pub fn joined(word: &str, count: u32) -> String {\n    format!(\"{word}{}{count}\", marks::EQUALS)\n}\n"),
    ("marks", "", "pub const EQUALS: &str = \" = \";\n"),
    ("tones", "", "pub struct Tone {\n    pub pitch: u32,\n}\n"),
    // A method that takes the value comes before one that borrows it.
    ("hush", "", "pub trait Quiet {\n    fn say(self) -> &'static str;\n}\n\nimpl Quiet for i32 {\n    fn say(self) -> &'static str {\n        \"quiet\"\n    }\n}\n"),
];

const PROGRAM: &str = r#"
use kit::Loud;

fn line(count: u32) -> String {
    format!("{} {}", kit::greeting(count), 5i32.say())
}

fn main() {
    let mut count = 0;
    loop {
        count += 1;
        println!("{}", line(count));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

const DEPENDENCIES: &str = "kit = { path = \"kit\" }\n\n[package.metadata.rinko]\ncompiled = [\"kit\", \"chords\"]\n";

/// A crate this large is left out. A small one that another lacks is not.
const LARGE_BYTES: usize = 300_000;

/// A new dependency, which names `tones` and not what the others have.
const CHORDS: (&str, &str, &str) = ("chords", "tones = { path = \"../tones\" }\n", "pub fn chord() -> tones::Tone {\n    tones::Tone { pitch: 440 }\n}\n");

fn write_crate(folder: &Path, (name, dependencies, source): (&str, &str, &str)) {
    let about: String = format!("{}\n[dependencies]\n{dependencies}", package(name));
    let source: String = format!("{source}// {}\n", "-".repeat(LARGE_BYTES));
    write_all(&folder.join(name), &[("Cargo.toml", &about), ("src/lib.rs", &source)]);
}

fn kept(folder: &Path) -> Last {
    Last::find(&options_of(folder)).expect("the program was kept")
}

/// As the next start reads it, and whether the program comes out as it was.
fn open_again(folder: &Path, last: &Last) -> (Project, bool) {
    let options = options_of(folder);
    let mut project: Project = Project::open_as_it_was(&options, Some(env!("CARGO_BIN_EXE_rinko").as_ref()), Some(&last.texts), &|_| {}).unwrap();
    project.update();
    let is_same: bool = project.is_same_as(&last.start).unwrap();
    (project, is_same)
}

/// Whether the edit shows with no crate read for it.
fn shows_at_once(live: &Live) -> bool {
    match live.until(TIME_TO_START, |news| matches!(news, News::Changed { .. } | News::ChangesWait(Some(_)))) {
        News::ChangesWait(step) => {
            assert_eq!(step.as_deref(), Some(READS_LEFT_OUT));
            false
        }
        _ => true,
    }
}

/// The mistakes that Rinko tells of next.
fn mistakes(live: &Live) -> Vec<Mistake> {
    match live.until(TIME_TO_START, |news| matches!(news, News::Mistakes { .. })) {
        News::Mistakes { mistakes, .. } => mistakes,
        _ => unreachable!(),
    }
}

#[test]
fn crates_the_program_does_not_go_by_are_read_when_they_matter() {
    const NAME: &str = "live-part";
    let folder: PathBuf = folder_of(NAME);
    CRATES.into_iter().for_each(|one| write_crate(&folder, one));
    let begin = |source: &str| {
        let live = Live::begin(NAME, source, DEPENDENCIES);
        live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
        live
    };
    // A comment of its own: this first start is one that reads the project.
    let first: String = format!("// {:?}\n{PROGRAM}", std::time::SystemTime::now());
    drop(begin(&first));
    let (project, is_same) = open_again(&folder, &kept(&folder));
    assert_eq!((project.left_out_count(), is_same), (4, true), "`words`, `marks`, `tones` and `hush`");

    let mut live = begin(&first);
    live.until_read();
    live.edit("\"{} {}\"", "\"{} and {}\"");
    assert!(shows_at_once(&live));
    live.until_printed(" and loud");
    // Is it a mistake, or is it in a crate that is not here?
    live.edit("kit::greeting(count)", "kit::greetings(count)");
    assert!(!shows_at_once(&live));
    let told: Vec<Mistake> = mistakes(&live);
    assert!(told.len() == 1 && told[0].line == 6, "{told:?}");
    live.edit("{} and {}\", kit::greetings(count)", "{} but {}\", kit::greeting(count)");
    assert!(shows_at_once(&live));
    let count: u32 = number_in(&live.until_printed(" but loud"));
    assert!(count > 1, "it started again");
    drop(live);

    let mut live = begin(&first);
    live.until_read();
    // Without `hush` that is no mistake: `Loud` has a `say`, too.
    live.edit("use kit::Loud;", "use kit::Loud;\nuse kit::voices::*;");
    assert!(!shows_at_once(&live));
    live.until(TIME_TO_START, |news| matches!(news, News::Printed { line, .. } if line.ends_with(" quiet")));
    live.edit("\"{} {}\", kit::greeting(count)", "\"{} at {} {}\", kit::greeting(count), kit::high().pitch");
    assert!(shows_at_once(&live));
    live.until_printed(" at 9000 quiet");
    let now: String = live.source.clone();
    std::fs::write(folder.join("src/main.rs"), &now).unwrap();
    drop(live);
    let (project, is_same) = open_again(&folder, &kept(&folder));
    assert_eq!((project.left_out_count(), is_same), (2, true), "`words` and `marks`");
    drop(project);

    // Nobody knows what the program goes by with other crates.
    let last: Last = kept(&folder);
    let manifest: PathBuf = folder.join("Cargo.toml");
    std::fs::write(&manifest, std::fs::read_to_string(&manifest).unwrap().replace("[dependencies]\n", "[dependencies]\nmarks = { path = \"marks\" }\n")).unwrap();
    assert_eq!(open_again(&folder, &last).0.left_out_count(), 0);
}

/// A project in the folder `name` that was started once, as the next start reads
/// it, and its source.
fn part_of(name: &str) -> (Project, PathBuf, String) {
    let (project, folder, source) = second_start_of(name, CRATES.into_iter().chain([CHORDS]), PROGRAM);
    assert_eq!(project.left_out_count(), 4);
    (project, folder, source)
}

fn second_start_of<'a>(name: &str, crates: impl Iterator<Item = (&'a str, &'a str, &'a str)>, program: &str) -> (Project, PathBuf, String) {
    let folder: PathBuf = folder_of(name);
    crates.for_each(|one| write_crate(&folder, one));
    let source: String = format!("// {:?}\n{program}", std::time::SystemTime::now());
    let live = Live::begin(name, &source, DEPENDENCIES);
    live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
    drop(live);
    let (project, _) = open_again(&folder, &kept(&folder));
    (project, folder, source)
}

/// Red when the first mistake after a start waits for the crates that were left out,
/// though nothing happened for a while before it.
#[test]
fn a_mistake_long_after_the_start_is_told_at_once() {
    const NAME: &str = "live-part-rests";
    let (project, _, source) = part_of(NAME);
    drop(project);
    let is_told_after = |seconds: u64| {
        let mut live = Live::begin(NAME, &source, DEPENDENCIES);
        live.until_read();
        std::thread::sleep(Duration::from_secs(seconds));
        live.edit("kit::greeting(count)", "kit::greetings(count)");
        matches!(live.until(TIME_TO_START, |news| matches!(news, News::Mistakes { .. } | News::ChangesWait(Some(_)))), News::Mistakes { .. })
    };
    // They are read in the time that the rest of the computer leaves over.
    assert!([10, 20, 40, 120].into_iter().any(is_told_after));
}

/// Has the crates join that were left out.
fn read_the_rest(project: &mut Project) {
    while let Some(work) = project.left_out_work(true).unwrap() {
        let is_done: bool = work.run();
        project.left_out_done(is_done);
    }
    assert_eq!(project.left_out_count(), 0);
}

#[test]
fn a_new_crate_is_read_and_those_left_out_stay_out() {
    let (mut project, folder, source) = part_of("live-part-grows");
    let manifest: PathBuf = folder.join("Cargo.toml");
    std::fs::write(&manifest, std::fs::read_to_string(&manifest).unwrap().replace("[dependencies]\n", "[dependencies]\nchords = { path = \"chords\" }\n")).unwrap();
    project.file_changed(&manifest).unwrap();
    assert!(project.has_other_crates());
    let answer = project.question(Some(env!("CARGO_BIN_EXE_rinko").as_ref())).ask(&|_| {});
    project.take_crates(answer).unwrap();
    project.set_text(&folder.join("src/main.rs"), source.replace("5i32.say()", "chords::chord().pitch"));
    let update: Update = project.update();
    assert!(!update.needs_all && update.mistakes.is_empty() && update.change.is_some(), "{:?}", update.mistakes);
    assert_eq!(project.left_out_count(), 3, "`words`, `marks` and `hush`");
}

#[test]
fn edits_show_while_the_other_crates_are_read() {
    let (mut project, folder, source) = part_of("live-part-beside");
    let edit = |project: &mut Project, new: &str| {
        project.set_text(&folder.join("src/main.rs"), source.replace("kit::greeting(count)", new));
        project.update()
    };
    let work: LeftOutWork = project.left_out_work(false).unwrap().unwrap();
    let is_done = std::thread::spawn(move || work.run());
    let update: Update = edit(&mut project, "kit::greeting(count + 1)");
    assert!(!update.needs_all && update.change.is_some());
    project.left_out_done(is_done.join().unwrap());
    assert!(edit(&mut project, "kit::greetings(count)").needs_all);
    assert_eq!(project.left_out_count(), 4);

    read_the_rest(&mut project);
    let update: Update = project.update();
    assert!(!update.needs_all && update.mistakes.len() == 1, "{:?}", update.mistakes);
    let update: Update = edit(&mut project, "kit::greeting(count + 2)");
    assert!(update.mistakes.is_empty() && update.change.is_some_and(|change| change.functions.len() == 1));
}

/// Red when the type has the trait's method still, and not the one that comes with
/// the `#[derive]`: without its crate that is no mistake. Or when each new attribute
/// waits for the crates that were left out.
#[test]
fn a_derive_of_a_crate_that_was_left_out_reaches_what_calls_the_type() {
    const KIT: (&str, &str, &str) = ("kit", "echo = { path = \"../echo\" }\n", "pub use echo::Echo;\n\npub trait Loud {\n    fn say(&self) -> &'static str;\n}\n");
    const ECHO: (&str, &str, &str) = (
        "echo",
        "[lib]\nproc-macro = true\n",
        "use proc_macro::TokenStream;\n\n#[proc_macro_derive(Echo)]\npub fn echo(_: TokenStream) -> TokenStream {\n    \"impl Page { fn say(&self) -> &'static str { \\\"echo\\\" } }\".parse().unwrap()\n}\n",
    );
    const PROGRAM: &str = "use kit::Loud;

struct Page;

impl Loud for Page {
    fn say(&self) -> &'static str {
        \"loud\"
    }
}

fn line(count: u32) -> String {
    format!(\"{count} {}\", Page.say())
}

fn main() {
    let mut count = 0;
    loop {
        count += 1;
        println!(\"{}\", line(count));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
";
    let (mut project, folder, source) = second_start_of("live-part-derive", [KIT, ECHO].into_iter(), PROGRAM);
    assert_eq!(project.left_out_count(), 1);
    let main: PathBuf = folder.join("src/main.rs");
    // What comes with Rust needs no other crate.
    let source: String = source.replace("fn line", "/// Of one round.\n#[inline(never)]\n#[must_use = \"text\"]\n#[rustfmt::skip]\nfn line");
    let source: String = source.replace("struct Page;", "#[derive(Clone, Debug)]\n#[allow(dead_code)]\n#[cfg_attr(test, derive(Default))]\nstruct Page;");
    project.set_text(&main, source.clone());
    let update: Update = project.update();
    assert!(!update.needs_all && update.mistakes.is_empty(), "{:?}", update.mistakes);
    project.set_text(&main, source.replace("#[derive(Clone", "#[derive(kit::Echo, Clone"));
    assert!(project.update().needs_all);
    read_the_rest(&mut project);
    let update: Update = project.update();
    assert!(!update.needs_all && update.mistakes.is_empty(), "{:?}", update.mistakes);
    let functions = update.change.map(|change| change.functions).unwrap_or_default();
    assert!(functions.iter().any(|one| one.name.as_str().contains("line")), "{:?}", functions.iter().map(|one| one.name).collect::<Vec<_>>());
}
