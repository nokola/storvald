//! `Divider`: a thin line between the boxes of a Row, a Column or a
//! Toolbar, which way it runs and how long it is, drawn one thickness in
//! pixels wherever it sits, and the lines the build refuses.

use gogo_ui::compile;
use gogo_ui::draw::{DIVIDER_LINE, Draw, Side, line_px_box};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::Page;
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Epx, KeptFrame};

struct Fx {
    page: Page,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let mut rt = Runtime::new(&c.page);
        let mut page: Page = c.page;
        let mut kept: KeptFrame = KeptFrame::default();
        let mut draws: Vec<Draw> = Vec::new();
        kept.frame_retained(&mut rt, &mut page, RectEpx::new(0.0, 0.0, 400.0, 300.0), &FixedAdvance, &mut draws, None);
        Fx { page, kept, draws }
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.page.find(name).unwrap_or_else(|| panic!("a node named {name}")).index()]
    }

    /// The line drawn over Divider `name`'s box: its color and the side
    /// its thickness is measured from.
    fn line(&self, name: &str) -> (Color_Straight_Srgb_4xU8_RGBA, Side) {
        let at: RectEpx = self.rect(name);
        self.draws.iter().find_map(|draw| if let Draw::Line { rect, color, side } = draw && *rect == at { Some((*color, *side)) } else { None }).unwrap_or_else(|| panic!("a line for {name} at {at:?}: {:?}", self.draws))
    }
}

/// The codes of `src`'s build, errors and warnings.
fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.into_iter().map(|diag| diag.code).collect()
}

/// In a Row a Divider runs down, as tall as the Row unless its `height=`
/// says, 1 wide unless its `thickness=` says; in a Column it runs across,
/// as wide as the Column unless its `width=` says. Each is drawn as a line
/// (`Draw::Line`) measured from its left in a Row, its top in a Column,
/// a see-through gray unless its `color=` says.
///
/// Red when a Divider takes no room, runs the wrong way, or is drawn as a
/// plain quad.
#[test]
fn a_divider_runs_down_in_a_row_and_across_in_a_column() {
    let fx = Fx::new("View v {\n Column col width=300, halign=left, valign=top {\n  Row row width=fill, height=40 {\n   Panel a width=50\n   Divider tall\n   Panel b width=50\n   Divider short height=16, valign=center, thickness=2, color=#FF0000\n   Panel c width=50\n  }\n  Divider across\n  Divider part width=120\n  Panel d height=30\n }\n}\n");
    let row: RectEpx = fx.rect("row");
    let (tall, short) = (fx.rect("tall"), fx.rect("short"));
    assert_eq!((tall.x, tall.y, tall.w, tall.h), (Epx(50.0), row.y, Epx(1.0), Epx(40.0)), "between a and b, as tall as the Row");
    assert_eq!((short.x, short.y, short.w, short.h), (Epx(101.0), row.y + Epx(12.0), Epx(2.0), Epx(16.0)), "16 tall in the Row's middle, 2 thick");
    assert_eq!(fx.line("tall"), (DIVIDER_LINE, Side::Left));
    assert_eq!(fx.line("short"), (Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000), Side::Left));
    let (across, part) = (fx.rect("across"), fx.rect("part"));
    assert_eq!((across.x, across.y, across.w, across.h), (Epx(0.0), row.bottom(), Epx(300.0), Epx(1.0)), "under the Row, as wide as the Column");
    assert_eq!((part.w, part.h), (Epx(120.0), Epx(1.0)));
    assert_eq!(fx.line("across").1, Side::Top);
}

/// In a Toolbar a Divider runs down between its tools, in the middle of
/// the Toolbar's height as each tool is. A Divider that is the row of a
/// `repeat` in a Column builds: its rows are the Column's.
///
/// Red when a Toolbar's or a `repeat`'s Divider is refused, or runs the
/// wrong way.
#[test]
fn a_divider_in_a_toolbar_or_a_repeat_runs_by_its_stack() {
    let fx = Fx::new("View v {\n Toolbar tools width=300, height=30, overflow=wrap, halign=left, valign=top {\n  Button cut text=\"Cut\", width=50\n  Divider mark height=16\n  Button paste text=\"Paste\", width=50\n }\n}\n");
    let (cut, mark) = (fx.rect("cut"), fx.rect("mark"));
    assert_eq!((mark.w, mark.h, mark.center().y), (Epx(1.0), Epx(16.0), cut.center().y), "in the middle, as the tools are");
    assert_eq!(fx.line("mark").1, Side::Left);
    assert_eq!(codes("View v { Column list { repeat items capacity=2 { Divider } } }"), Vec::<String>::new(), "a `repeat`'s rows are its Column's");
}

/// In a Toolbar too narrow for its tools (`overflow=more`), a Divider is a
/// line between tools, as a `Rectangle` is: it never stays last before
/// the "…" button, and never waits in the button's list.
///
/// Red when a Divider is taken for a tool: it stays at the row's end, or
/// waits in the list as one.
#[test]
fn a_divider_in_a_full_toolbar_is_a_line_not_a_tool() {
    let fx = Fx::new("View v {\n Column page width=120, halign=left, valign=top {\n  Toolbar tools width=fill, height=40, spacing=4, padding=4, background=#202020, overflow=more {\n   template More\n   Button cut text=\"Cut\", width=60, height=24\n   Divider line height=20\n   Button copy text=\"Copy\", width=60, height=24\n  }\n }\n}\n");
    let parent = |name: &str| fx.kept.look().placed_parent(&fx.page, fx.page.find(name).unwrap_or_else(|| panic!("a node named {name}")));
    let (row, list) = (fx.page.find("tools").expect("the row"), fx.page.find("tools#tools").expect("the list's column"));
    assert_eq!((parent("cut"), parent("copy")), (row, list), "the first tool stays, the second waits in the list");
    let line = parent("line");
    assert!(line != row && line != list, "the line is neither last in the row nor a row of the list");
}

/// Dividers at odd places are each 2 pixels thick at 1.5 pixels an epx
/// (`line_px_box`): a stroke's thickness is rounded once.
///
/// Red when a Divider is drawn as a plain quad: its two edges snap on
/// their own, 1 pixel or 2 by where it sits.
#[test]
fn every_divider_is_one_thickness_in_pixels() {
    let fx = Fx::new("View v {\n Row row width=fill, height=20, spacing=3, halign=left, valign=top {\n  Panel a width=11\n  Divider one\n  Panel b width=11\n  Divider two\n  Panel c width=11\n  Divider three\n }\n}\n");
    for name in ["one", "two", "three"] {
        let (_, side) = fx.line(name);
        assert_eq!(line_px_box(&fx.rect(name), side, 1.5)[2], 2.0, "{name} at {:?}", fx.rect(name));
    }
}

/// The build refuses a Divider out of a Row, a Column or a Toolbar (it has
/// no way to run), a size written across it (its thickness is
/// `thickness=`), a child in it, and padding.
///
/// Red when any of these builds.
#[test]
fn a_divider_out_of_a_stack_or_sized_across_is_refused() {
    assert_eq!(codes("View v { Layers l { Divider d } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Panel p { Divider d } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Row r { Divider d width=2 } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Row r { Divider d 2x16 } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Column c { Divider d height=2 } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Column c { Divider d max_height=2 } }"), vec!["G7030"]);
    assert_eq!(codes("View v { Column c { Divider d { Label l text=\"x\" } } }"), vec!["G7014"]);
    assert_eq!(codes("View v { Column c { Divider d padding=4 } }"), vec!["G2002"]);
    assert_eq!(codes("View v { Column c { Divider d width=200, thickness=2, color=#FF0000, halign=center } }"), Vec::<String>::new());
}
