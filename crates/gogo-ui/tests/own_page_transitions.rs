//! gogo's own page transitions (`gogo_ui::own_page_transitions`): a page
//! names one on its View, with no `uses` and no block of its own.

use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::own_page_transitions::{OWN_PAGE_TRANSITIONS, OwnPageTransition};
use gogo_ui::page::{NodeId, Page, PageSlot};
use gogo_ui::runtime::{PageTransitionName, Runtime};
use gogo_ui::Draw;

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A page of three items whose View names the block `name`.
fn page_that_names(name: &str) -> String {
    format!("View v page_transition={name} {{ Column c {{
        Panel first page_item=true, width=100, height=40, background=#FF0000
        Panel second page_item=true, width=100, height=40, background=#00FF00
        Panel third page_item=true, width=100, height=40, background=#0000FF
    }} }}")
}

/// Each of them builds on a page that names it and writes nothing else,
/// and the page is built with that block alone.
///
/// Red when one of gogo's own files has an error, or when a page that
/// names one is built with all thirteen.
#[test]
fn a_page_names_one_of_gogos_own_with_no_block_and_no_uses() {
    assert_eq!(OWN_PAGE_TRANSITIONS.len(), 13);
    for own in OWN_PAGE_TRANSITIONS {
        let c = compile(&page_that_names(own.name), &|_| None);
        assert!(c.diags.is_empty(), "{}: {:#?}", own.name, c.diags);
        let seen: Vec<&str> = c.page.page_transitions.iter().map(|block| c.page.str(block.name)).collect();
        assert_eq!(seen, [own.name], "the block named, and no other");
        assert!(c.uses.is_empty(), "no file of the program was read: {:?}", c.uses);
        let rt = Runtime::new(&c.page);
        assert_eq!(c.page.str(rt.page_transition(&c.page).expect("the View names one").name), own.name);
    }
}

/// A page that names `feather` and comes in forward plays it: its first
/// item is drawn turned in the first frame.
///
/// Red when the block is read and plays nothing.
#[test]
fn one_of_gogos_own_plays() {
    let c = compile(&page_that_names("feather"), &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    let (mut rects, mut draws): (Vec<RectEpx>, Vec<Draw>) = (Vec::new(), Vec::new());
    rt.frame_retained(&mut page, VIEW, &FixedAdvance, &mut rects, &mut draws, None);
    assert!(rt.play_page_slot(&page, PageSlot::ForwardEnter, None), "the slot moves something");
    rt.tick(&mut page, 0.05);
    rt.frame_retained(&mut page, VIEW, &FixedAdvance, &mut rects, &mut draws, None);
    assert!(draws.iter().any(|draw| matches!(draw, Draw::TurnPush { .. })), "an item is drawn turned: {draws:#?}");
    let first: NodeId = page.find("first").expect("the first item");
    assert!(rt.motion[first].rotate_y != 0.0, "the first item is part way round");
}

/// A block of the same name in the program's own files is used in place
/// of gogo's.
///
/// Red when gogo's block is read too: the name would be defined twice.
#[test]
fn a_block_of_the_program_takes_the_place_of_gogos() {
    let own_feather: &str = "page_transition feather {
    forward_enter { opacity from=0, to=1, duration=0.2 }
    forward_exit { }
    back_exit { }
    back_enter { }
}
";
    let c = compile(&format!("{own_feather}{}", page_that_names("feather")), &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    assert_eq!(c.page.page_transitions.len(), 1);
    let block = &c.page.page_transitions[0];
    assert!(block.slot(PageSlot::ForwardExit).is_empty(), "the program's block: its exit moves nothing");
}

/// A name that is neither a block of the program nor one of gogo's own
/// is refused, and the error lists gogo's.
#[test]
fn an_unknown_name_is_refused_and_the_error_lists_gogos_own() {
    let c = compile(&page_that_names("fether"), &|_| None);
    let said: Vec<&str> = c.diags.iter().filter(|d| d.code == "G4011").map(|d| d.message.as_str()).collect();
    assert_eq!(said.len(), 1, "{:#?}", c.diags);
    for own in OWN_PAGE_TRANSITIONS {
        assert!(said[0].contains(own.name), "{} is listed: {}", own.name, said[0]);
    }
}

/// Code gives a page only a block the page was built with: of gogo's own
/// that is the one its View names, and a debug build says so.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "of gogo's own a page is built with the one its View names")]
fn code_that_picks_another_of_gogos_own_stops_a_debug_build() {
    let c = compile(&page_that_names("feather"), &|_| None);
    let mut rt = Runtime::new(&c.page);
    rt.set_page_transition(&c.page, OwnPageTransition::Tiles);
}

/// A page whose file writes `uses gogo.page_transitions` is built with
/// all thirteen, and code gives it each of them by `OwnPageTransition`.
///
/// Red when the line reads nothing, or reads only the block the View
/// names.
#[test]
fn a_uses_line_builds_the_page_with_all_of_gogos_own() {
    let c = compile(&format!("uses gogo.page_transitions\n{}", page_that_names("feather")), &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let seen: Vec<&str> = c.page.page_transitions.iter().map(|block| c.page.str(block.name)).collect();
    let all: Vec<&str> = OWN_PAGE_TRANSITIONS.iter().map(|own| own.name).collect();
    assert_eq!(seen, all);
    assert!(c.uses.is_empty(), "no file of the program was read: {:?}", c.uses);
    let mut rt = Runtime::new(&c.page);
    assert_eq!(c.page.str(rt.page_transition(&c.page).expect("the View names one").name), "feather");
    for own in OwnPageTransition::ALL {
        rt.set_page_transition(&c.page, *own);
        assert_eq!(c.page.str(rt.page_transition(&c.page).expect("code picked one").name), own.name());
    }
}

/// The line works from a file the page uses, and on a page whose View
/// names none.
///
/// Red when only the page's own file is asked for the line.
#[test]
fn the_uses_line_may_be_in_a_file_the_page_uses() {
    let loader = |name: &str| (name == "look.gogo").then(|| "uses gogo.page_transitions\nstyle Big for=Label, font_size=30\n".to_string());
    let c = compile("uses \"look.gogo\"\nView v { Label a text=\"A\" }\n", &loader);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    assert_eq!(c.page.page_transitions.len(), 13);
    assert_eq!(c.uses, ["look.gogo"]);
}

/// With the line too, a block of the program's is used in place of
/// gogo's of the same name, wherever the file writes it.
///
/// Red when gogo's is read as well: the name would be defined twice.
#[test]
fn with_the_uses_line_a_block_of_the_program_still_takes_the_place_of_gogos() {
    const BLOCK: &str = "page_transition tiles {\n    forward_enter { }\n    forward_exit { }\n    back_exit { }\n    back_enter { }\n}\n";
    for source in [format!("uses gogo.page_transitions\n{BLOCK}{}", page_that_names("tiles")), format!("{BLOCK}uses gogo.page_transitions\n{}", page_that_names("tiles"))] {
        let c = compile(&source, &|_| None);
        assert!(c.diags.is_empty(), "{:#?}", c.diags);
        assert_eq!(c.page.page_transitions.len(), 13);
        let tiles = c.page.page_transitions.iter().find(|block| c.page.str(block.name) == "tiles").expect("a block named tiles");
        assert!(tiles.slot(PageSlot::ForwardEnter).is_empty(), "the program's block: it moves nothing");
    }
}

/// `OwnPageTransition` and gogo's files are one list: each variant's
/// name is its file's, in the same place.
#[test]
fn the_enum_names_each_file() {
    assert_eq!(OwnPageTransition::ALL.len(), OWN_PAGE_TRANSITIONS.len());
    for (own, file) in OwnPageTransition::ALL.iter().zip(OWN_PAGE_TRANSITIONS) {
        assert_eq!(own.name(), file.name);
        assert_eq!(own.file().name, file.name);
        assert_eq!(file.transition, *own);
    }
}

/// A `uses` line with no quotes names a part of gogo: another word is
/// refused, and the error says what to write.
///
/// Red when a path typed with no quotes, or a part gogo does not have,
/// builds and reads nothing.
#[test]
fn a_uses_line_with_no_quotes_names_a_part_of_gogo() {
    let said = |source: &str| -> String {
        let c = compile(source, &|_| None);
        let errors: Vec<&str> = c.diags.iter().filter(|d| d.code == "G0023").map(|d| d.message.as_str()).collect();
        assert_eq!(errors.len(), 1, "{source}: {:#?}", c.diags);
        errors[0].to_string()
    };
    let unknown: String = said("uses gogo.widgets\nView v { }\n");
    assert!(unknown.contains("gogo has no part of that name") && unknown.contains("gogo.page_transitions"), "{unknown}");
    let bare: String = said("uses look.gogo\nView v { }\n");
    assert!(bare.contains("uses \"look.gogo\""), "{bare}");
    let two: String = said("uses gogo.page_transitions, \"look.gogo\"\nView v { }\n");
    assert!(two.contains("on a line of its own"), "{two}");
}
