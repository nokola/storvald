//! "Offer to Storvald" over a rule, a fact or a skill of the person's own,
//! run with no window (`src/offer.rs`).

mod place;

use std::path::{Path, PathBuf};

use place::*;
use storvald::AppState;
use storvald::side_rows::{List, RowKey};
use storvald::ui::file_page;
use turbodot::Program;
use turbodot::gogo::{NodeId, NodeName, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};

/// Nodes of an open file's page.
const FILE: file_page::Names = file_page::NAMES;

fn write(folder: &Path, file: &str, text: &str) {
    let path: PathBuf = folder.join(file);
    std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
    std::fs::write(path, text).expect("the file can be written");
}

/// The path of the person's own file `key`, as its row and its pane have it.
fn own(place: &Place, key: &str) -> String {
    format!("{}/{key}", place.claude.display().to_string().replace('\\', "/"))
}

/// The page of the open file at `path`.
fn file_ui<'a>(program: &'a Program<AppState>, path: &str) -> &'a PageUi {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the file has a pane");
    program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content]).expect("its page")
}

fn place_of(program: &Program<AppState>, path: &str, node: impl NodeName) -> RectEpx {
    file_ui(program, path).layout().expect("laid out").rect(node)
}

/// The buttons that show in the bar over the file.
fn buttons(program: &Program<AppState>, path: &str) -> Vec<String> {
    let ui: &PageUi = file_ui(program, path);
    [FILE.copy_offer, FILE.remove_own, FILE.offer, FILE.close_offer].into_iter().filter(|button| place_of(program, path, *button).h > Epx::ZERO).map(|button| ui.text_of(button).unwrap_or_default().to_string()).collect()
}

/// What the bar over the file says; "" while it says nothing.
fn words(program: &Program<AppState>, path: &str) -> String {
    if place_of(program, path, FILE.offer_words).h > Epx::ZERO { file_ui(program, path).source_of(FILE.offer_words).unwrap_or_default().to_string() } else { String::new() }
}

fn press(program: &mut Program<AppState>, path: &str, node: impl NodeName) {
    let rect: RectEpx = place_of(program, path, node);
    assert!(rect.h > Epx::ZERO, "it shows");
    tap_at(program, rect.center());
}

/// Presses the row of the person's own file at `path`, until its text shows.
fn open(program: &mut Program<AppState>, path: &str) {
    tap(program, &RowKey::AiFile(path.to_string()));
    let key: ItemKey = ItemKey::from(path);
    until(program, |program| content(program).row_for_key(PROJECT.panes, &key).is_some());
    until(program, |program| place_of(program, path, FILE.markdown).h > Epx::ZERO);
}

/// A project with a fact and a rule of the person's own, its "System" open.
/// The rule has the name of one Storvald carries, and says `rule`.
fn with_own_files(name: &str, rule: &str) -> (Place, Program<AppState>) {
    let place: Place = Place::new(name, &["main.rs"]);
    write(&place.claude, "memory/ai/public/MEMORY.md", "- [Fuel: short](fuel.md) - the tank\n");
    write(&place.claude, "memory/ai/public/fuel.md", "---\nname: fuel\n---\n\nFuel runs out at 3 seconds. Ask anna@example.com, see `D:\\games\\moon`.\n");
    write(&place.claude, "rules/human/treat-repos-as-public.md", rule);
    write(&place.claude, "rules/storvald/treat-repos-as-public.md", "# Storvald's");
    let mut program: Program<AppState> = place.start();
    // The folder `human` opens with "Rules": the copy of Storvald's own rule
    // beside it is not listed here.
    for key in [RowKey::List(List::SkillsAndRules), RowKey::Group("system/rules".to_string()), RowKey::Group("system/memory".to_string())] {
        tap(&mut program, &key);
    }
    (place, program)
}

/// A fact is offered into the Storvald repository among the person's
/// projects. First the bar says where it goes and what in it may be private;
/// nothing is written before "Copy it there".
#[test]
fn a_fact_is_offered_to_storvald() {
    let (place, mut program) = with_own_files("offer", "# My own words");
    let fuel: String = own(&place, "memory/ai/public/fuel.md");
    open(&mut program, &fuel);
    assert_eq!((words(&program, &fuel), buttons(&program, &fuel)), (String::new(), vec!["Offer to Storvald".to_string()]));
    assert_eq!(file_ui(&program, &fuel).text_of(FILE.offer_about), Some("A next version of Storvald can carry this fact, for everyone."));

    press(&mut program, &fuel, FILE.offer);
    assert!(words(&program, &fuel).contains("none of your projects is it"), "{}", words(&program, &fuel));
    assert_eq!(buttons(&program, &fuel), ["OK"]);
    press(&mut program, &fuel, FILE.close_offer);
    assert_eq!(buttons(&program, &fuel), ["Offer to Storvald"]);

    // The project is the Storvald repository.
    let rules: PathBuf = place.folder.join("crates/storvald/system/rules");
    std::fs::create_dir_all(&rules).expect("the folder can be made");
    press(&mut program, &fuel, FILE.offer);
    let said: String = words(&program, &fuel);
    for part in ["`crates/storvald/system/rules/fuel.md` in `", "The repository is public", "It goes in as a rule, which Claude reads at the start of every session, without the lines between its two `---`.", "- line 5: `anna@example.com` (an email address)", "- line 5: `D:\\games\\moon` (a folder of one PC)"] {
        assert!(said.contains(part), "`{part}` in {said}");
    }
    assert_eq!(buttons(&program, &fuel), ["Copy it there", "Cancel"]);
    press(&mut program, &fuel, FILE.close_offer);
    assert_eq!((words(&program, &fuel), rules.join("fuel.md").exists()), (String::new(), false));

    // Saved while the bar asks: what was read is no longer what would go.
    press(&mut program, &fuel, FILE.offer);
    write(&place.claude, "memory/ai/public/fuel.md", "Fuel runs out at 3 seconds.");
    assert!(program.files_changed(&[place.claude.join("memory/ai/public/fuel.md")]), "the page asked to hear of it");
    until(&mut program, |program| buttons(program, &fuel) == ["Offer to Storvald"]);
    until(&mut program, |program| file_ui(program, &fuel).source_of(FILE.markdown) == Some("Fuel runs out at 3 seconds."));

    press(&mut program, &fuel, FILE.offer);
    assert!(words(&program, &fuel).contains("at the start of every session.\n\nStorvald found no name of yours"), "{}", words(&program, &fuel));
    press(&mut program, &fuel, FILE.copy_offer);
    assert_eq!(std::fs::read_to_string(rules.join("fuel.md")).expect("copied"), "# Fuel: short\n\nFuel runs out at 3 seconds.\n");
    assert!(words(&program, &fuel).starts_with("Copied to `crates/storvald/system/rules/fuel.md` in `"), "{}", words(&program, &fuel));
    press(&mut program, &fuel, FILE.close_offer);
    press(&mut program, &fuel, FILE.offer);
    assert!(words(&program, &fuel).contains("has this fact already, word for word"), "{}", words(&program, &fuel));
    assert_eq!(buttons(&program, &fuel), ["OK"]);
}

/// A rule of a name this version of Storvald carries says so, on its row and
/// over its text, and can be moved away. Storvald's own has no bar.
#[test]
fn a_rule_storvald_carries_can_go() {
    let (place, mut program) = with_own_files("offer_twice", "# My own words");
    let rule: String = own(&place, "rules/human/treat-repos-as-public.md");
    let rows = |program: &Program<AppState>| -> Vec<String> { page(program).side_rows().iter().filter(|row| row.title == "treat-repos-as-public.md").map(|row| row.status.clone()).collect() };
    // The person's, and Storvald's own in its part.
    assert_eq!(rows(&program), ["twice", ""]);
    let ui: &PageUi = content(&program);
    let row: NodeId = ui.rows(PROJECT.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(&RowKey::AiFile(rule.clone())))).expect("its row");
    assert!(ui.page.descendants(row).any(|node| ui.text_of(node) == Some("twice") && rect(&program, node).w > Epx::ZERO), "and its row shows it");
    open(&mut program, &rule);
    assert!(words(&program, &rule).contains("in other words than yours"), "{}", words(&program, &rule));
    assert_eq!(buttons(&program, &rule), ["Remove mine", "Offer to Storvald"]);
    press(&mut program, &rule, FILE.remove_own);
    assert!(words(&program, &rule).starts_with("Moved to `"), "{}", words(&program, &rule));
    assert!(buttons(&program, &rule).is_empty() && !Path::new(&rule).exists());
    let removed: PathBuf = std::fs::read_dir(place.data.join("removed")).expect("kept").filter_map(Result::ok).next().expect("one folder").path();
    assert_eq!(std::fs::read_to_string(removed.join("rules/human/treat-repos-as-public.md")).expect("kept"), "# My own words");
    program.files_changed(&[PathBuf::from(&rule)]);
    until(&mut program, |program| rows(program) == [""]);

    // The same words: there is nothing more to offer.
    let (place, mut program) = with_own_files("offer_whole", include_str!("../system/rules/treat-repos-as-public.md"));
    let rule: String = own(&place, "rules/human/treat-repos-as-public.md");
    open(&mut program, &rule);
    assert!(words(&program, &rule).contains("word for word: Claude reads it twice"), "{}", words(&program, &rule));
    assert_eq!(buttons(&program, &rule), ["Remove mine"]);

    let storvalds: &str = "storvald:/rules/treat-repos-as-public.md";
    for key in ["storvald", "storvald/rules"] {
        tap(&mut program, &RowKey::Group(key.to_string()));
    }
    open(&mut program, storvalds);
    assert_eq!(place_of(&program, storvalds, FILE.offer_bar).h, Epx::ZERO);
}

/// Draws the bar as it asks, for a person to look at
/// (`target/pictures/offer.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_offer_is_drawn() {
    let (place, mut program) = with_own_files("offer_drawn", "# My own words");
    std::fs::create_dir_all(place.folder.join("crates/storvald/system/rules")).expect("the folder can be made");
    let fuel: String = own(&place, "memory/ai/public/fuel.md");
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |program: &mut Program<AppState>, name: &str| {
        for _ in 0..30 {
            frame(program);
        }
        gpu.draw_program(program).expect("the window is drawn").save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
    };
    open(&mut program, &fuel);
    draw(&mut program, "offer_before.png");
    press(&mut program, &fuel, FILE.offer);
    draw(&mut program, "offer.png");
    open(&mut program, &own(&place, "rules/human/treat-repos-as-public.md"));
    draw(&mut program, "offer_twice.png");
}
