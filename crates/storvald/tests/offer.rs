//! "Offer to Storvald" over a rule, a fact or a skill of the person's own, and
//! "Change it" over one of Storvald's, run with no window (`src/offer.rs`).

use crate::place;

use std::path::{Path, PathBuf};

use place::*;
use storvald::AppState;
use storvald::side_rows::{List, RowKey};
use storvald::ui::file_page;
use turbodot::Program;
use turbodot::gogo::{Key, Mods, NodeId, NodeName, Phase, PointEpx, RectEpx};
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
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("its page")
}

fn place_of(program: &Program<AppState>, path: &str, node: impl NodeName) -> RectEpx {
    file_ui(program, path).layout().expect("laid out").rect(node)
}

/// The buttons that show in the bar over the file.
fn buttons(program: &Program<AppState>, path: &str) -> Vec<String> {
    let ui: &PageUi = file_ui(program, path);
    [FILE.change_it, FILE.open_own, FILE.copy_offer, FILE.remove_own, FILE.offer, FILE.close_offer].into_iter().filter(|button| place_of(program, path, *button).h > Epx::ZERO).map(|button| ui.text_of(button).unwrap_or_default().to_string()).collect()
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

/// A project with a fact and a rule of the person's own, their rows in view.
/// The rule has the name of one Storvald carries, and says `rule`.
fn with_own_files(name: &str, rule: &str) -> (Place, Program<AppState>) {
    let place: Place = Place::new(name, &["main.rs"]);
    write(&place.claude, "memory/ai/public/MEMORY.md", "- [Fuel: short](fuel.md) - the tank\n");
    write(&place.claude, "memory/ai/public/fuel.md", "---\nname: fuel\n---\n\nFuel runs out at 3 seconds. Ask anna@example.com, see `D:\\games\\moon`.\n");
    write(&place.claude, "rules/human/treat-repos-as-public.md", rule);
    write(&place.claude, "rules/storvald/treat-repos-as-public.md", "# Storvald's");
    let mut program: Program<AppState> = place.start();
    // Closed, so the rows below stay in view however many rules Storvald
    // carries.
    for list in [List::WorkingOn, List::Terminals] {
        tap(&mut program, &RowKey::List(list));
    }
    // The project has none, so "System" opens with the list, and "Public" with
    // "Memory", where it is alone.
    tap(&mut program, &RowKey::List(List::SkillsAndRules));
    for group in ["system/rules", "system/rules/human", "system/rules/storvald", "system/memory"] {
        tap(&mut program, &RowKey::Group(group.to_string()));
    }
    (place, program)
}

/// What the rows of "Skills & rules" with the name `name` say beside it, from the
/// first on. An open file that is in no list any more has a row elsewhere.
fn beside(program: &Program<AppState>, name: &str) -> Vec<String> {
    page(program).side_rows().iter().filter(|row| row.title == name && matches!(row.key, RowKey::AiFile(_))).map(|row| row.status.clone()).collect()
}

/// What the line over the open file at `path` says in the place of a path.
fn line_over(program: &Program<AppState>, path: &str) -> String {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the file has a pane");
    content(program).text_of(PROJECT.open_files.at(pane).file_path).unwrap_or_default().to_string()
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

/// A rule of the person's own with the name of one Storvald carries is used in
/// its place: both rows and both files say so. Moved away, Storvald's is used
/// again, in the sessions of every editor too.
#[test]
fn the_persons_own_rule_is_used_and_can_go() {
    const NAME: &str = "treat-repos-as-public.md";
    let (place, mut program) = with_own_files("offer_twice", "# My own words");
    let rule: String = own(&place, "rules/human/treat-repos-as-public.md");
    let storvalds: String = format!("storvald:/rules/{NAME}");
    // The person's, then Storvald's.
    assert_eq!(beside(&program, NAME), ["", "yours is used"]);
    let ui: &PageUi = tree_ui(&program);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(&RowKey::AiFile(storvalds.clone())))).expect("its row");
    assert!(ui.page.descendants(row).any(|node| ui.text_of(node) == Some("yours is used") && tree_rect(&program, node).w > Epx::ZERO), "and its row shows it");
    open(&mut program, &storvalds);
    assert_eq!((line_over(&program, &storvalds).as_str(), buttons(&program, &storvalds)), ("Part of Storvald. Claude uses yours in its place.", vec!["Open yours".to_string()]));
    press(&mut program, &storvalds, FILE.open_own);
    until(&mut program, |program| content(program).row_for_key(PROJECT.panes, &ItemKey::from(rule.as_str())).is_some());
    until(&mut program, |program| file_ui(program, &rule).source_of(FILE.markdown) == Some("# My own words"));
    assert_eq!(words(&program, &rule), "Claude uses yours in place of Storvald's.");
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&RowKey::AiFile(rule.clone()))]);
    assert_eq!(buttons(&program, &rule), ["Remove mine", "Offer to Storvald"]);
    press(&mut program, &rule, FILE.remove_own);
    assert!(words(&program, &rule).starts_with("Claude uses Storvald's again. Yours is now `"), "{}", words(&program, &rule));
    assert!(std::fs::read_to_string(place.claude.join("rules/storvald").join(NAME)).expect("written again").starts_with("# Treat every repository"));
    assert!(buttons(&program, &rule).is_empty() && !Path::new(&rule).exists());
    let removed: PathBuf = std::fs::read_dir(place.data.join("removed")).expect("kept").filter_map(Result::ok).next().expect("one folder").path();
    assert_eq!(std::fs::read_to_string(removed.join("rules/human/treat-repos-as-public.md")).expect("kept"), "# My own words");
    program.files_changed(&[PathBuf::from(&rule)]);
    until(&mut program, |program| beside(program, NAME) == [""]);
    assert!(page(&program).side_rows().iter().any(|row| row.key == RowKey::Elsewhere(rule.clone())), "its tab is still open");

    // The same words, as when a new version came with theirs: there is nothing
    // more to offer.
    let (place, mut program) = with_own_files("offer_whole", include_str!("../system/rules/treat-repos-as-public.md"));
    let rule: String = own(&place, "rules/human/treat-repos-as-public.md");
    assert_eq!(beside(&program, NAME), ["as Storvald's", "yours is used"]);
    open(&mut program, &rule);
    assert_eq!(words(&program, &rule), "Claude uses yours in place of Storvald's, which says the same.");
    assert_eq!(buttons(&program, &rule), ["Remove mine"]);
}

/// "Change it" over a rule and over a skill of Storvald's makes a copy of the
/// person's own and opens it. Claude then gets theirs alone, and Storvald's says
/// so while it is open.
///
/// Red when the copy's row waits for the OS to tell of it, or when Storvald's
/// stays in a place Claude reads.
#[test]
fn one_of_storvalds_is_changed_in_a_copy() {
    let (place, mut program) = with_own_files("change_it", "# My own words");
    let (rule, skill): (&str, &str) = ("storvald:/rules/ui-text.md", "storvald:/skills/doc/SKILL.md");
    write(&place.claude, "rules/storvald/ui-text.md", "# Storvald's");
    open(&mut program, rule);
    assert_eq!((words(&program, rule), buttons(&program, rule)), (String::new(), vec!["Change it".to_string()]));
    assert_eq!(file_ui(&program, rule).text_of(FILE.offer_about), Some("Makes a copy of your own, which Claude uses in place of this one."));
    // Pressed twice in a row, its tab stays beside the copy's.
    let (at, t): (PointEpx, f64) = (row_rect(&program, &RowKey::AiFile(rule.to_string())).center(), program_clock());
    for (phase, after) in [(Phase::Down, 0.0), (Phase::Up, 0.05), (Phase::Down, 0.2), (Phase::Up, 0.25)] {
        program.touch(phase, at, t + after);
        frame(&mut program);
    }
    press(&mut program, rule, FILE.change_it);
    let own_rule: String = own(&place, "rules/human/ui-text.md");
    until(&mut program, |program| content(program).row_for_key(PROJECT.panes, &ItemKey::from(own_rule.as_str())).is_some());
    assert_eq!(beside(&program, "ui-text.md"), ["as Storvald's", "yours is used"], "with no word of the OS");
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&RowKey::AiFile(own_rule.clone()))], "its row is picked");
    assert_eq!(Some(std::fs::read_to_string(&own_rule).expect("copied")), storvald::system_set::carried_text(rule));
    assert!(!place.claude.join("rules/storvald/ui-text.md").exists(), "Claude reads one of the two");
    until(&mut program, |program| place_of(program, &own_rule, FILE.remove_own).h > Epx::ZERO);
    assert_eq!(words(&program, &own_rule), "Claude uses yours in place of Storvald's, which says the same.");
    assert_eq!(line_over(&program, rule), "Part of Storvald. Claude uses yours in its place.");
    // It is ready to type in, and the bar says when it is no copy any more.
    let typed = |program: &Program<AppState>| file_ui(program, &own_rule).source_of(FILE.code).unwrap_or_default().to_string();
    until(&mut program, |program| place_of(program, &own_rule, FILE.code).h > Epx::ZERO);
    for key in [Key::Char('x'), Key::Enter] {
        program.key(key, Mods::NONE);
    }
    frame(&mut program);
    assert!(typed(&program).starts_with("x\n"), "{}", typed(&program));
    program.key(Key::Char('s'), Mods::CTRL);
    frame(&mut program);
    assert_eq!(std::fs::read_to_string(&own_rule).expect("saved"), typed(&program));
    assert_eq!(words(&program, &own_rule), "Claude uses yours in place of Storvald's.");
    assert!(storvald::system_set::carried_text(rule).is_some_and(|text| !text.starts_with('x')), "Storvald's stays as it is");

    // Closed, the rules leave the skills' rows room in the window.
    for group in ["system/rules", "system/skills"] {
        tap(&mut program, &RowKey::Group(group.to_string()));
    }
    open(&mut program, skill);
    press(&mut program, skill, FILE.change_it);
    let own_skill: String = own(&place, "skills/doc/SKILL.md");
    until(&mut program, |program| content(program).row_for_key(PROJECT.panes, &ItemKey::from(own_skill.as_str())).is_some());
    until(&mut program, |program| place_of(program, &own_skill, FILE.remove_own).h > Epx::ZERO);
    assert_eq!(words(&program, &own_skill), "Claude uses yours, `/doc`, in place of `/storvald:doc`, which says the same.");
    // Changed by them: it can go back to Storvald.
    write(&place.claude, "skills/doc/SKILL.md", "---\nname: doc\ndescription: Mine.\n---\n\nShort.\n");
    assert!(program.files_changed(&[PathBuf::from(&own_skill)]), "the page hears of a folder that came after it opened");
    until(&mut program, |program| beside(program, "doc") == ["", "yours is used"]);

    // Theirs deleted in another program: Storvald's, open all the while, says
    // that it is used again.
    std::fs::remove_file(&own_rule).expect("the file can be deleted");
    program.files_changed(&[PathBuf::from(&own_rule)]);
    until(&mut program, |program| line_over(program, rule) == "Part of Storvald. Claude follows it in every session.");
    tap(&mut program, &RowKey::Group("system/rules".to_string()));
    open(&mut program, rule);
    until(&mut program, |program| buttons(program, rule) == ["Change it"]);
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
    open(&mut program, "storvald:/rules/ui-text.md");
    draw(&mut program, "change_it.png");
    press(&mut program, "storvald:/rules/ui-text.md", FILE.change_it);
    draw(&mut program, "changed.png");
    open(&mut program, "storvald:/rules/ui-text.md");
    draw(&mut program, "replaced.png");
}
