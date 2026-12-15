//! A List's `layout` written after the page is built: by a `when`
//! (`picker.layout = Column`) and by code (`prop::LAYOUT`). The rows
//! stay the nodes they are; how their box places them changes.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::prop::{self, PropValue};
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{ArrangementId, BASE, KeptFrame, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A strip of rows 60 wide and 30 high that an arrangement turns into a
/// column.
const STRIP: &str = "arrangement side
View v {
    List picker width=fill, height=30 {
        empty { }
        layout Row spacing=2 {
            repeat rows by $item.id {
                ListItem width=60, height=30 { Label text=$item.title }
            }
        }
    }
}
when side {
    picker.layout = Column
    picker.height = fill
}
";

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

fn record(id: i64, title: &str) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string()))])
}

/// A page whose repeat is named `rows` and whose List is named `picker`,
/// drawn through the kept frame a host uses.
struct Strip {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    picker: NodeId,
    rows: Vec<NodeId>,
}

impl Strip {
    fn new(src: &str, count: i64) -> Strip {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let mut page: Page = c.page;
        let mut rt = Runtime::new(&page);
        let repeat: NodeId = page.find("rows").expect("a repeat named rows");
        let items: Vec<Item> = (1..=count).map(|i| record(i, &format!("item {i}"))).collect();
        rt.set_items(&mut page, repeat, &items).unwrap();
        let rows: Vec<NodeId> = rt.items(&page, repeat);
        let picker: NodeId = page.find("picker").expect("a List named picker");
        let mut strip = Strip { page, rt, kept: KeptFrame::default(), picker, rows };
        strip.frame();
        strip
    }

    /// One frame of the road a host draws by.
    fn frame(&mut self) {
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut draws, None);
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    /// Where each row is, as (x, y).
    fn places(&self) -> Vec<(f32, f32)> {
        self.rows.iter().map(|row| (self.rect(*row).x.0, self.rect(*row).y.0)).collect()
    }
}

/// A `when` turns a strip into a column and back, the rows and the pick
/// kept.
///
/// Needed so a List follows the room its page has: a strip on top of a
/// wide window, a column at the side of a narrow one.
#[test]
fn a_when_turns_a_strip_into_a_column_and_back() {
    let mut s = Strip::new(STRIP, 3);
    assert_eq!(s.places(), vec![(0.0, 0.0), (62.0, 0.0), (124.0, 0.0)], "a strip: side by side, 2 apart");
    assert_eq!(gogo_ui::layout::scroll_axes_of(&s.page, s.kept.look(), s.picker), (true, false));
    s.rt.set_selected(&s.page, s.picker, &[ItemKey::Int(2)]).unwrap();
    s.frame();

    s.rt.go_instant_id(ArrangementId::new(0));
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (0.0, 32.0), (0.0, 64.0)], "a column: one under another, 2 apart");
    assert_eq!(s.rect(s.picker).h.0, 800.0, "the `when` wrote the List's height");
    assert_eq!(gogo_ui::layout::scroll_axes_of(&s.page, s.kept.look(), s.picker), (false, true));
    assert_eq!(s.rt.selected_keys(&s.page, s.picker), vec![ItemKey::Int(2)], "the pick stays with its row");
    assert_eq!(s.rt.items(&s.page, s.page.find("rows").unwrap()), s.rows, "the rows are the nodes they were");

    s.rt.go_instant_id(BASE);
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (62.0, 0.0), (124.0, 0.0)], "back to the strip its block writes");
    assert_eq!(s.rect(s.picker).h.0, 30.0);
}

/// Code writes the layout, and takes its write back.
#[test]
fn code_writes_a_lists_layout_and_takes_it_back() {
    let mut s = Strip::new(STRIP, 3);
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Column);
    s.rt.set_prop(s.picker, prop::HEIGHT, prop::Sizing::Fill(1.0));
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (0.0, 32.0), (0.0, 64.0)]);
    assert_eq!(prop::Layout::read(s.kept.look(), &s.page, s.picker, prop::LAYOUT.key()), Some(prop::Layout::Column));

    s.rt.clear_prop(s.picker, prop::LAYOUT);
    s.rt.clear_prop(s.picker, prop::HEIGHT);
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (62.0, 0.0), (124.0, 0.0)]);
}

/// A List that hugs its rows is as high as they are after a turn: the
/// rows' box is measured again, not read from the frame before.
#[test]
fn a_list_that_hugs_its_rows_follows_a_turn() {
    let mut s = Strip::new(STRIP, 3);
    assert_eq!(s.rect(s.picker).h.0, 30.0);
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Column);
    s.rt.set_prop(s.picker, prop::HEIGHT, prop::Sizing::HUG);
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (0.0, 32.0), (0.0, 64.0)]);
    assert_eq!(s.rect(s.picker).h.0, 94.0, "three rows of 30 and two gaps of 2");
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Row);
    s.frame();
    assert_eq!(s.rect(s.picker).h.0, 30.0, "a strip again: one row high");
}

/// A column turns into a Flow and into Tiles: every word a `layout`
/// block takes is one a write takes.
#[test]
fn a_write_takes_every_word_a_layout_block_takes() {
    let src: &str = "View v {
    List picker {
        empty { }
        layout Column {
            repeat rows by $item.id {
                ListItem width=150, height=30 { Label text=$item.title }
            }
        }
    }
}
";
    let mut s = Strip::new(src, 3);
    assert_eq!(s.places(), vec![(0.0, 0.0), (0.0, 30.0), (0.0, 60.0)]);
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Flow);
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (150.0, 0.0), (0.0, 30.0)], "a Flow: two rows fit in 400, the third wraps");
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Tiles);
    s.frame();
    let tiles: Vec<(f32, f32)> = s.places();
    assert!(tiles[0].1 == tiles[1].1 && tiles[1].0 > tiles[0].0, "Tiles: the first two rows share a line, {tiles:?}");
    s.rt.set_prop(s.picker, prop::LAYOUT, prop::Layout::Row);
    s.rt.set_prop(s.picker, prop::WIDTH, prop::Sizing::Fill(1.0));
    s.frame();
    assert_eq!(s.places(), vec![(0.0, 0.0), (150.0, 0.0), (300.0, 0.0)]);
    assert_eq!(gogo_ui::layout::scroll_axes_of(&s.page, s.kept.look(), s.picker), (true, false));
}

/// A strip panned sideways and then turned into a column shows its
/// first row, and is panned as it was when it is a strip again: a List
/// keeps one offset an axis, and reads the one it scrolls on.
#[test]
fn a_panned_strip_turned_into_a_column_starts_at_its_top() {
    let mut s = Strip::new(STRIP, 20);
    s.rt.set_scroll(s.picker, PointEpx::new(300.0, 0.0));
    s.frame();
    assert_eq!(s.places()[0], (-300.0, 0.0), "the strip is panned");
    s.rt.go_instant_id(ArrangementId::new(0));
    s.frame();
    assert_eq!(s.places()[0], (0.0, 0.0), "the column starts at its first row");
    s.rt.go_instant_id(BASE);
    s.frame();
    assert_eq!(s.places()[0], (-300.0, 0.0), "the strip is where it was");
}

/// The three mistakes the build refuses.
#[test]
fn the_build_refuses_a_layout_write_that_would_show_nothing() {
    // On the List's own line: the block is where a List says it.
    let on_line: String = messages("View v { List picker layout=Row { empty { } repeat rows by $item.id { ListItem { Label text=$item.title } } } }");
    assert!(on_line.contains("G9017") && on_line.contains("`layout=` on a List's line"), "{on_line}");

    // No block: no box to lay out another way.
    let no_block: String = messages("arrangement side\nView v { List picker { empty { } repeat rows by $item.id { ListItem { Label text=$item.title } } } }\nwhen side { picker.layout = Row }");
    assert!(no_block.contains("G9017") && no_block.contains("with no `layout` block"), "{no_block}");

    // Turned onto its other axis with no size written there.
    let no_size: String = messages("arrangement side\nView v { List picker { empty { } layout Row { repeat rows by $item.id { ListItem { Label text=$item.title } } } } }\nwhen side { picker.layout = Column }");
    assert!(no_size.contains("G9017") && no_size.contains("no `height` is written"), "{no_size}");

    // The size on the List's line, or beside the write, is enough.
    for ok in [
        "arrangement side\nView v { List picker height=200 { empty { } layout Row { repeat rows by $item.id { ListItem { Label text=$item.title } } } } }\nwhen side { picker.layout = Column }",
        "arrangement side\nView v { List picker { empty { } layout Row { repeat rows by $item.id { ListItem { Label text=$item.title } } } } }\nwhen side { picker.layout = Column\n picker.height = fill }",
        // The same axis: nothing to write.
        "arrangement side\nView v { List picker { empty { } layout Column { repeat rows by $item.id { ListItem { Label text=$item.title } } } } }\nwhen side { picker.layout = Flow }",
    ] {
        assert_eq!(messages(ok), "", "{ok}");
    }

    // A word outside the set.
    let word: String = messages("arrangement side\nView v { List picker { empty { } layout Column { repeat rows by $item.id { ListItem { Label text=$item.title } } } } }\nwhen side { picker.layout = Grid }");
    assert!(!word.is_empty(), "`Grid` is no layout of a List");
}
