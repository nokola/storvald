//! `valign=baseline`: the letters of a Row's or a Toolbar's boxes stand on
//! one line, whatever their sizes; the Row is as tall as they need; a change of one
//! text moves the others; and the lines the build refuses.
//!
//! That the letters stand on one row of pixels on a screen, in a real font,
//! is `crates/gogo-text/tests/baselines.rs`.

use gogo_ui::layout::{FixedAdvance, RectEpx, TextMeasure, layout};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::prop::{self, TextValign};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Epx, KeptFrame, SizeEpx, compile};

const SCREEN: RectEpx = RectEpx { x: Epx(0.0), y: Epx(0.0), w: Epx(400.0), h: Epx(300.0) };

/// `FixedAdvance`, whose lines are 1.25 of the font size, with the letters
/// standing 1.0 of it under the top; a text with a `^` has them 1.1 of it
/// down, as one with a letter out of a taller font.
struct Stands;

impl TextMeasure for Stands {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }

    fn first_baseline(&self, text: &str, font_size: Epx, _max_width: Option<Epx>, _font: Option<&str>) -> Epx {
        font_size * if text.contains('^') { 1.1 } else { 1.0 }
    }
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let mut fx: Fx = Fx { rt: Runtime::new(&c.page), page: c.page, kept: KeptFrame::default() };
        fx.frame();
        fx
    }

    /// One frame, its kept rects compared with those of a layout from
    /// scratch.
    fn frame(&mut self) {
        self.kept.frame_retained(&mut self.rt, &mut self.page, SCREEN, &Stands, &mut Vec::new(), None);
        assert_eq!(self.kept.rects(), layout(&self.page, self.kept.look(), SCREEN, &Stands), "the kept layout is the whole one's");
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    fn write(&mut self, name: &str, text: &str) {
        let node: NodeId = self.id(name);
        self.rt.set_text(&mut self.page, node, text);
        self.frame();
    }
}

fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.into_iter().map(|diag| diag.code).collect()
}

/// A small text beside a large one stands on its line, under a top of its
/// own, and a box that says nothing keeps its place.
///
/// Red when the word does what `top` does: the small text hangs at the top
/// of the large one.
#[test]
fn texts_of_two_sizes_stand_on_one_line() {
    let fx: Fx = Fx::new("View v {\n Row row halign=left, valign=top {\n  Label big text=\"Boss\", font_size=20, valign=baseline\n  Label small text=\"busy\", font_size=12, valign=baseline\n  Label plain text=\"top\", font_size=12\n  Label low text=\"low\", font_size=12, valign=bottom\n }\n}\n");
    let (big, small): (RectEpx, RectEpx) = (fx.rect("big"), fx.rect("small"));
    assert_eq!((big.y + Epx(20.0), small.y + Epx(12.0)), (Epx(20.0), Epx(20.0)));
    assert_eq!((big.h, small.h), (Epx(25.0), Epx(15.0)), "each as tall as its text");
    assert_eq!(fx.rect("plain").y, Epx(0.0));
    assert_eq!(fx.rect("low").bottom(), fx.rect("row").bottom());
}

/// A box with no text stands with its bottom on the line, a button and a
/// field with their letters, wherever those are in the box; the Row is as
/// tall as what is over the line and what is under it.
///
/// Red when the Row is as tall as its tallest box alone: the letters' tails
/// hang out of it.
#[test]
fn a_row_is_as_tall_as_its_boxes_on_their_line() {
    let fx: Fx = Fx::new("View v {\n Row row halign=left, valign=top {\n  Rectangle mark 24x24, valign=baseline\n  Label words text=\"words\", font_size=20, valign=baseline\n  Button ok text=\"OK\", font_size=12, height=40, valign=baseline\n  Input name text=\"\", placeholder_text=\"Name\", font_size=12, width=80, height=30, valign=baseline\n  Label padded text=\"in\", font_size=10, padding_top=5, valign=baseline\n  Label middle text=\"mid\", font_size=10, height=20.5, vertical_alignment=center, valign=baseline\n }\n}\n");
    // The button has the most over its baseline: (40 - 15) / 2 + 12.
    let line: Epx = Epx(24.5);
    assert_eq!(fx.rect("mark").bottom(), line);
    assert_eq!(fx.rect("words").y + Epx(20.0), line);
    assert_eq!(fx.rect("ok"), RectEpx { y: Epx(0.0), h: Epx(40.0), ..fx.rect("ok") });
    assert_eq!(fx.rect("name").y + Epx((30.0 - 15.0) / 2.0 + 12.0), line);
    assert_eq!(fx.rect("padded").y + Epx(5.0 + 10.0), line);
    assert_eq!(fx.rect("middle").y + Epx((20.5 - 12.5) / 2.0 + 10.0), line);
    assert_eq!(fx.rect("row").h, Epx(40.0), "the button reaches from the top to the bottom");

    let fx: Fx = Fx::new("View v {\n Row row halign=left, valign=top {\n  Rectangle mark 24x24, valign=baseline\n  Label words text=\"words\", font_size=20, valign=baseline\n }\n}\n");
    assert_eq!((fx.rect("mark"), fx.rect("words").y, fx.rect("row").h), (RectEpx::new(0.0, 0.0, 24.0, 24.0), Epx(4.0), Epx(29.0)), "24 over the line, 5 under it");
}

/// In a Toolbar the tools that share a line are in its middle together, the
/// others each by itself, and it is as tall as the line needs. One that keeps
/// its tools in a "…" list is as tall with a tool in the list as in the row.
///
/// Red when they hang at its top as in a Row, or when it is as tall as its
/// tallest tool alone.
#[test]
fn a_toolbars_tools_on_one_line_are_in_its_middle() {
    let tools = |words: &str| format!("View v {{\n Toolbar bar {words}, halign=left, valign=top, background=#202020, overflow=more {{\n  template More text=\"m\", font_size=8, padding=0\n  Rectangle mark 24x24, valign=baseline\n  Label title text=\"words\", font_size=20, valign=baseline\n  Button ok text=\"OK\", font_size=12, padding=0, valign=baseline\n  Rectangle dot 10x10\n }}\n}}\n");
    // 24 over the line (the mark) and 5 under it (the title), in 60.
    let fx: Fx = Fx::new(&tools("width=300, height=60"));
    let line: Epx = Epx((60.0 - 29.0) / 2.0 + 24.0);
    assert_eq!((fx.rect("mark").bottom(), fx.rect("title").y + Epx(20.0), fx.rect("ok").y + Epx(12.0)), (line, line, line));
    assert_eq!(fx.rect("dot").y, Epx(25.0), "in the middle by itself");
    for width in [300, 130, 60] {
        let fx: Fx = Fx::new(&tools(&format!("width={width}")));
        assert_eq!(fx.rect("bar").h, Epx(29.0), "{width} wide");
    }
}

/// A Toolbar that wraps has a line of letters in each of its lines, each as
/// tall as its own needs, and a tool with another place keeps it.
///
/// Red when a line is as tall as its tallest tool alone, or its tools hang at
/// its top.
#[test]
fn a_toolbar_that_wraps_has_a_line_of_letters_in_each_line() {
    let src: &str = "View v {\n Column c halign=left, valign=top {\n  Toolbar bar width=100, spacing=4, overflow=wrap {\n   Rectangle mark 24x24, valign=baseline\n   Label title text=\"words\", font_size=20, width=60, valign=baseline\n   Rectangle tall 10x40\n   Label large text=\"a\", font_size=20, width=30, valign=baseline\n   Label small text=\"a\", font_size=12, width=30, valign=baseline\n  }\n  Rectangle under 10x10\n }\n}\n";
    let fx: Fx = Fx::new(src);
    // The first line holds the mark and the title: 24 over, 5 under.
    assert_eq!((fx.rect("mark").y, fx.rect("title").y), (Epx(0.0), Epx(4.0)));
    // The second starts at 29 + 4, 40 tall: 20 over and 5 under in its middle.
    let line: Epx = Epx(33.0 + (40.0 - 25.0) / 2.0 + 20.0);
    assert_eq!(fx.rect("tall").y, Epx(33.0));
    assert_eq!((fx.rect("large").y + Epx(20.0), fx.rect("small").y + Epx(12.0)), (line, line));
    assert_eq!(fx.rect("under").y, Epx(73.0), "the Toolbar holds both lines");
}

/// A text of several lines stands with its first on the line, and one that
/// folds at the width the Row gives it counts all its lines in the Row's
/// height.
#[test]
fn a_text_of_many_lines_stands_on_its_first() {
    let fx: Fx = Fx::new("View v {\n Row row width=130, halign=left, valign=top {\n  Label title text=\"Title\", font_size=20, width=60, valign=baseline\n  Label about text=\"words that fold\", font_size=10, width=fill, wrap=true, valign=baseline\n }\n}\n");
    let (title, about): (RectEpx, RectEpx) = (fx.rect("title"), fx.rect("about"));
    assert_eq!(title.y + Epx(20.0), about.y + Epx(10.0));
    assert_eq!(about.h, Epx(25.0), "two lines");
    assert_eq!(fx.rect("row").h, Epx(35.0), "10 over the first line's top, and the two lines");
}

/// A text written by code that stands deeper in its box moves the others of
/// its Row, though it is as wide and as tall as the one before; so does
/// where the text sits in its box, and a box that goes.
///
/// Red when the kept layout asks a changed text about its size alone, or
/// takes `vertical_alignment=` for a word of the draw alone.
#[test]
fn a_change_of_one_text_moves_the_others() {
    let mut fx: Fx = Fx::new("View v {\n Row row halign=left, valign=top {\n  Label big text=\"Boss\", font_size=20, height=35, valign=baseline\n  Label small text=\"busy\", font_size=10, valign=baseline\n }\n}\n");
    assert_eq!(fx.rect("small").y, Epx(10.0));
    fx.write("big", "Bos^");
    assert_eq!(fx.rect("small").y, Epx(12.0), "the line is 2 lower");
    fx.write("big", "Boss");
    assert_eq!(fx.rect("small").y, Epx(10.0));
    let big: NodeId = fx.id("big");
    fx.rt.set_prop(big, prop::VERTICAL_ALIGNMENT, TextValign::Bottom);
    fx.frame();
    assert_eq!(fx.rect("small").y, Epx(20.0), "10 under the top of its box now");
    fx.rt.set_visible(&mut fx.page, big, false);
    fx.frame();
    assert_eq!(fx.rect("small").y, Epx(0.0), "alone, it is at the top");
}

/// The word where no line is to stand on does not build: out of a Row and a
/// Toolbar, and on a box that holds boxes. `height=fill` beside it leaves nothing to
/// place.
#[test]
fn a_baseline_that_cannot_work_is_refused() {
    for refused in [
        "View v { Column c { Label a text=\"a\", valign=baseline } }",
        "View v { Label a text=\"a\", valign=baseline }",
        "View v { Flow f { Button a text=\"a\", valign=baseline } }",
        "View v { Row r { Row inner valign=baseline { Label a text=\"a\" } } }",
        "View v { Row r { Button b valign=baseline { Label a text=\"a\" } } }",
        "arrangement wide\nwhen wide { a.valign = baseline }\nView v { Column c { Label a text=\"a\" } }\n",
    ] {
        assert_eq!(codes(refused), ["G1022"], "{refused}");
    }
    assert_eq!(codes("View v { Row r { Label a text=\"a\", height=fill, valign=baseline } }"), ["G1011"]);
    assert_eq!(codes("View v { Row r { Label a text=\"a\", vertical_alignment=baseline } }"), ["G0057"], "a text in its own box has no line to stand on");
    assert_eq!(codes("View v { Row r { Label a text=\"a\", halign=baseline } }"), ["G0057"]);
    for built in ["View v { Toolbar t overflow=wrap { Button a text=\"a\", valign=baseline } }", "View v { Row r { Label a text=\"a\", valign=baseline; Button b text=\"b\", valign=baseline } }", "View v { Row r { repeat rows by $item.name { Label text=$item.name, valign=baseline } } }"] {
        assert_eq!(codes(built), Vec::<String>::new(), "{built}");
    }
}
