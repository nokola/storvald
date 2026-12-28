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

/// Code gives a page any of gogo's own, whatever its View names, and the
/// page's file writes nothing for it. The page takes each block once.
///
/// Red when a page is given only the block it was built with, or takes a
/// copy at each pick.
#[test]
fn code_gives_a_page_any_of_gogos_own() {
    for source in [page_that_names("feather"), "View v { Panel first page_item=true, width=100, height=40 }".to_string()] {
        let c = compile(&source, &|_| None);
        assert!(c.diags.is_empty(), "{:#?}", c.diags);
        let mut page: Page = c.page;
        let built_with: usize = page.page_transitions.len();
        let mut rt = Runtime::new(&page);
        for _ in 0..2 {
            for own in OwnPageTransition::ALL {
                rt.set_page_transition(&mut page, *own);
                assert_eq!(page.str(rt.page_transition(&page).expect("code picked one").name), own.name());
            }
        }
        assert_eq!(page.page_transitions.len(), 13, "each of the thirteen once");
        assert!(built_with <= 1, "the page was built with the one its View names, or none");
    }
}

/// What a page shows in each frame of each slot is the same whether its
/// View names the block or code gave it: every item's motion and every
/// draw, for all thirteen.
///
/// Red when a copy leaves out a step, a calculation, a curve or a number
/// of the block.
#[test]
fn a_block_code_gives_plays_as_one_the_view_names() {
    let pressed_at = Some(gogo_ui::PointEpx { x: gogo_ui::Epx(30.0), y: gogo_ui::Epx(60.0) });
    for own in OwnPageTransition::ALL {
        let built = compile(&page_that_names(own.name()), &|_| None);
        // The page code gives it to is built with a block that holds
        // calculations of its own: the copy's come after them.
        let other: &str = if own.name() == "burst" { "ripple" } else { "burst" };
        let given = compile(&page_that_names(other), &|_| None);
        assert!(built.diags.is_empty() && given.diags.is_empty(), "{:#?} {:#?}", built.diags, given.diags);
        let (mut built, mut given): (Page, Page) = (built.page, given.page);
        let (mut rt_built, mut rt_given) = (Runtime::new(&built), Runtime::new(&given));
        rt_given.set_page_transition(&mut given, *own);
        for slot in PageSlot::ALL {
            let mut frames: [Vec<String>; 2] = [Vec::new(), Vec::new()];
            for (at, (page, rt)) in [(&mut built, &mut rt_built), (&mut given, &mut rt_given)].into_iter().enumerate() {
                let (mut rects, mut draws): (Vec<RectEpx>, Vec<Draw>) = (Vec::new(), Vec::new());
                rt.frame_retained(page, VIEW, &FixedAdvance, &mut rects, &mut draws, None);
                rt.play_page_slot(page, slot, pressed_at);
                // `blinds` and `louvers` move strips of a picture of the
                // page, which a host hands over.
                if rt.page_strips_want_picture() {
                    rt.set_page_strip_picture(gogo_ui::ImageKey::from_index(7), gogo_ui::WholeSizePx::new(800, 1600));
                }
                let mut strips: Vec<Draw> = Vec::new();
                for _ in 0..12 {
                    rt.tick(page, 0.05);
                    rt.frame_retained(page, VIEW, &FixedAdvance, &mut rects, &mut draws, None);
                    rt.page_strip_draws(page, &mut strips);
                    let motions: Vec<String> = ["v", "first", "second", "third"].iter().map(|name| format!("{:?}", rt.motion[page.find(name).expect("a box of the page")])).collect();
                    frames[at].push(format!("{motions:?} {draws:?} {strips:?}"));
                }
                rt.end_page_slots_now(page);
            }
            assert!(frames[0].iter().any(|frame| *frame != frames[0][11]) || own.file().text.contains(&format!("{} {{ }}", slot.word())), "{} {}: the slot moves something", own.name(), slot.word());
            assert_eq!(frames[0], frames[1], "{} {}", own.name(), slot.word());
        }
    }
}

/// A block of the page's own files with the name of one of gogo's own is
/// what code picks by that name: the page takes no copy of gogo's.
///
/// Red when gogo's block is copied in beside the program's.
#[test]
fn code_picks_a_block_of_the_program_in_place_of_gogos() {
    const BLOCK: &str = "page_transition tiles {\n    forward_enter { }\n    forward_exit { }\n    back_exit { }\n    back_enter { }\n}\n";
    let c = compile(&format!("{BLOCK}{}", page_that_names("feather")), &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    rt.set_page_transition(&mut page, OwnPageTransition::Tiles);
    assert_eq!(page.page_transitions.len(), 2, "the program's `tiles` and gogo's `feather`");
    let tiles = rt.page_transition(&page).expect("code picked one");
    assert!(page.str(tiles.name) == "tiles" && tiles.slot(PageSlot::ForwardEnter).is_empty(), "the program's block: it moves nothing");
}

/// A name that is no block the page sees and none of gogo's own stops a
/// debug build.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "does not see `page_transition wipe`")]
fn code_that_picks_a_block_nobody_has_stops_a_debug_build() {
    let c = compile(&page_that_names("feather"), &|_| None);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    rt.set_page_transition(&mut page, "wipe");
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

/// A `uses` line names a file in quotes: a path with none is refused,
/// and the error shows it with them.
#[test]
fn a_uses_line_with_no_quotes_is_refused() {
    let c = compile("uses look.gogo\nView v { }\n", &|_| None);
    let errors: Vec<&str> = c.diags.iter().filter(|d| d.code == "G0023").map(|d| d.message.as_str()).collect();
    assert_eq!(errors.len(), 1, "{:#?}", c.diags);
    assert!(errors[0].contains("uses \"look.gogo\""), "{}", errors[0]);
}
