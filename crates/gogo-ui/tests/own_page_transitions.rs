//! gogo's own page transitions (`gogo_ui::own_page_transitions`): a page
//! names one on its View, with no `uses` and no block of its own.

use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::own_page_transitions::OWN_PAGE_TRANSITIONS;
use gogo_ui::page::{NodeId, Page, PageSlot};
use gogo_ui::runtime::Runtime;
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
    rt.set_page_transition(&c.page, "tiles");
}
