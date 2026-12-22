//! `zoom=`: a box and all in it larger, laid out again.

use gogo_ui::layout::RectEpx;
use gogo_ui::zoom::ZoomBy;
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::surface::SurfaceAsk;
use gogo_ui::{Draw, Epx, Event, EventKind, EventList, FixedAdvance, Input, KeptFrame, NodeId, Page, PointEpx, compile, has_errors, prop};

#[path = "zoom_kit/mod.rs"]
mod zoom_kit;

fn page(source: &str) -> Page {
    let compiled = compile(source, &|_| None);
    assert!(!has_errors(&compiled.diags), "{source}\n{:#?}", compiled.diags);
    compiled.page
}

/// The kinds that have lengths of their own, each as it shows them.
const CONTROLS: &str = r#"
anim drift { moved.translate.x to=12, duration=0.1 }
View v on:show=play(drift) {
    Column all spacing=6, padding=8 {
        Row marks spacing=5 {
            Check tick text="Tick", font_size=6
            Toggle sw text="Switch", padding=4
            Slider level width=120, value=30, on:change=Leveled
            gap 9
            choice size value=small { Radio small text="Small"; Radio large text="Large" }
        }
        Row filled width=fill { Label left text="Left"; gap 7; Label rest text="Rest", width=fill; gap 5; Label right text="Right" }
        Button go text="Go", border_thickness=1, border_color=#FF0000, corner_radius=4
        Button moved text="Moved"
        Input words text="some words", width=140
        Input many text="some words of more than one line", multiline=true, width=90, padding=5
        Input low text="one\ntwo\nthree\nfour", multiline=true, width=90, height=40
        Divider
        Label mixed text="Some **bold** words, and a wrapped line of them", wrap=true, width=90
        Label boxed text="A box {dot} in its line, which wraps", wrap=true, width=70 { Circle dot 9x9, margin_left=2 }
        Row pictures { Image own source="res://one.png", width=hug, height=hug; Image small_one source="res://one.png", aspect=natural, height=20 }
        DropDown pick value=two {
            Radio one text="One"
            Radio two text="Two"
        }
        DropDown long { repeat names by $item.id { Radio name text=$item.name } }
        Label linked text="Press [the link](https://example.com) here", padding=3, wrap=true, width=90
    }
}
"#;

/// Three hundred rows of known height under a line that scrolls with them, in a
/// box of a tenth of that.
const ROWS: &str = r#"
View v {
    List list width=200, height=150, row_height=17, spacing=3, padding=4 {
        Label head text="Head"
        repeat items by $item.id { ListItem row width=fill { Label name text=$item.name } }
        empty { }
    }
}
"#;

/// Panes on both sides of two bars, with and without a least size.
const PANES: &str = r#"
View v {
    Row work width=fill, height=fill {
        Column files width=120, max_width=300 { Button open width=fill, height=40, text="open" }
        Splitter first on:edit=Sliding, on:change=Sized
        Panel middle width=fill { Button save width=fill, height=40, text="save" }
        Splitter second on:edit=Sliding, on:change=Sized
        Panel last width=90, min_width=60 { }
    }
}
"#;

/// Every kind of box that has a length of its own, at twice its size.
///
/// `docs_examples.rs` does the same with every page of the examples and the docs.
#[test]
fn a_zoomed_page_is_the_page_twice_as_large() {
    for source in [CONTROLS, ROWS, PANES] {
        let found: Vec<String> = zoom_kit::differences(page(source), page(source), 300, 16);
        assert!(found.is_empty(), "{source}\n{}", found.join("\n"));
    }
}

/// A page that runs, a frame of a 60 Hz screen at a time.
struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 300.0, 200.0);

impl Fx {
    fn new(source: &str) -> Fx {
        let page: Page = page(source);
        let mut fx: Fx = Fx { rt: Runtime::new(&page), page, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, 1.0 / 60.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    fn zoom(&mut self, at: PointEpx, by: ZoomBy) -> EventList {
        self.input.zoom(&self.page, &mut self.rt, self.kept.frame(), at, by)
    }

    /// The person zooms at `at` and the page's code takes the zoom, as a page
    /// does. Returns the zoom.
    fn zoomed(&mut self, at: PointEpx, by: ZoomBy) -> f32 {
        let events: EventList = self.zoom(at, by);
        let Some(Event { node, kind: EventKind::Zoom { to, .. }, .. }) = events.first().copied() else { panic!("no box zooms at {at:?}: {events:?}") };
        self.rt.set_prop(node, prop::ZOOM, to);
        to
    }
}

/// The innermost box with an `on:zoom=` line hears Ctrl and the wheel, with the
/// zoom to take. Beside one, nothing does: the host then scrolls.
#[test]
fn the_box_under_the_mouse_hears_the_zoom_to_take() {
    let mut fx: Fx = Fx::new(
        r#"View v {
    Row panes width=fill, height=fill, spacing=0 {
        Column left width=100, height=fill, on:zoom=LeftZoomed {
            Label words text="words"
            Panel inner width=50, height=50, zoom=2, on:zoom=InnerZoomed { }
        }
        Layers over width=100, height=fill { Label other text="other" }
        Layers covered width=100, height=fill, on:zoom=CoveredZoomed {
            Label low text="low"
            Layers empty width=fill, height=fill { }
        }
    }
}
"#,
    );
    let heard = |fx: &mut Fx, x: f32, y: f32, by: ZoomBy| -> Option<(String, f32)> {
        let events: EventList = fx.zoom(PointEpx::new(x, y), by);
        assert!(events.len() <= 1);
        events.first().map(|event| (fx.page.handler_name(event).expect("a handler").to_string(), if let EventKind::Zoom { to, .. } = event.kind { to } else { panic!("{event:?}") }))
    };
    assert_eq!(heard(&mut fx, 90.0, 190.0, ZoomBy::Notches(1.0)), Some(("LeftZoomed".to_string(), 1.1)), "where the box shows nothing too");
    assert_eq!(heard(&mut fx, 5.0, 5.0, ZoomBy::Notches(-1.0)), Some(("LeftZoomed".to_string(), 1.0 / 1.1)), "over its words");
    let inner: PointEpx = fx.rect("inner").center();
    assert_eq!(heard(&mut fx, inner.x.0, inner.y.0, ZoomBy::Notches(1.0)), Some(("InnerZoomed".to_string(), 2.2)), "the inner one, from its own zoom");
    assert_eq!(heard(&mut fx, inner.x.0, inner.y.0, ZoomBy::Reset), Some(("InnerZoomed".to_string(), 1.0)), "Ctrl+0");
    assert_eq!(heard(&mut fx, 105.0, 5.0, ZoomBy::Notches(1.0)), None, "over words no box zooms");
    assert_eq!(heard(&mut fx, 290.0, 190.0, ZoomBy::Notches(1.0)), Some(("CoveredZoomed".to_string(), 1.1)), "an empty box over it is passed over");
    // Two notches in one frame.
    fx.zoomed(PointEpx::new(5.0, 5.0), ZoomBy::Notches(1.0));
    assert_eq!(heard(&mut fx, 5.0, 5.0, ZoomBy::Notches(1.0)), Some(("LeftZoomed".to_string(), 1.1 * 1.1)));
}

/// A zoom code writes is reached in a tenth of a second, with letters of each
/// size on the way, and `set_prop_instant` is there at once.
#[test]
fn a_zoom_glides_and_an_instant_one_does_not() {
    let mut fx: Fx = Fx::new("View v { Label words text=\"words\", font_size=10, halign=left, valign=top }");
    let words: NodeId = fx.id("words");
    let size = |fx: &Fx| fx.draws.iter().find_map(|draw| if let Draw::Text { font_size, .. } = draw { Some(font_size.0) } else { None }).expect("words");
    fx.rt.set_prop(words, prop::ZOOM, 2.0);
    let mut sizes: Vec<f32> = Vec::new();
    for _ in 0..8 {
        fx.frame();
        assert_eq!(fx.rect("words").h, Epx(size(&fx) * 1.25), "laid out at the size it shows");
        sizes.push(size(&fx));
    }
    assert!(sizes.is_sorted() && sizes[0] < 15.0 && sizes[2] > sizes[1], "{sizes:?}");
    assert_eq!(sizes[7], 20.0, "{sizes:?}");
    assert!(!fx.rt.is_moving());
    fx.rt.set_prop_instant(words, prop::ZOOM, 1.0);
    fx.frame();
    assert_eq!(size(&fx), 10.0);
}

/// `fx`'s box `list` zoomed by three notches at `at`, then back by five: what is
/// under the mouse is there in every frame. `under`: where the words that were
/// under it are now.
fn stays_under(fx: &mut Fx, at: PointEpx, under: impl Fn(&Fx) -> Epx) {
    let was: Epx = under(fx);
    for (notches, turns) in [(1.0, 3), (-1.0, 5)] {
        for turn in 0..turns {
            fx.zoomed(at, ZoomBy::Notches(notches));
            for frame in 0..8 {
                fx.frame();
                let is: Epx = under(fx);
                assert!((is - was).abs() < Epx(0.6), "turn {turn} of {notches}, frame {frame}: at {is:?}, not {was:?}");
            }
        }
    }
}

/// In a `Scroll`, in a list that makes every row, and in one that makes only
/// those in view.
#[test]
fn what_is_under_the_mouse_stays_there() {
    let rows = |on_list: &str, on_row: &str| format!("View v {{\n    List list width=fill, height=fill{on_list}, on:zoom=Zoomed {{\n        repeat items by $item.id {{ ListItem row width=fill{on_row} {{ Label name text=$item.name }} }}\n        empty {{ }}\n    }}\n}}\n");
    for source in [rows("", ", height=20"), rows(", row_height=20", "")] {
        let mut fx: Fx = Fx::new(&source);
        let items: Vec<Item> = (0..100).map(|i| Item::Record(vec![("id".to_string(), ItemValue::Int(i)), ("name".to_string(), ItemValue::Str(format!("row {i}")))])).collect();
        let (list, repeat): (NodeId, NodeId) = (fx.id("list"), fx.id("items"));
        fx.rt.set_items(&mut fx.page, repeat, &items).expect("items");
        fx.frame();
        fx.rt.set_scroll(list, PointEpx::new(0.0, 1000.0));
        fx.frame();
        // Row 55 is 100 down, and the mouse 5 further.
        stays_under(&mut fx, PointEpx::new(50.0, 105.0), |fx| {
            let row: NodeId = fx.rt.row_for_key(&fx.page, list, &ItemKey::Int(55)).expect("the row is in view");
            let rect: RectEpx = fx.kept.rects()[row.index()];
            rect.y + rect.h * 0.25
        });
    }
}

/// In a `Scroll` of texts that fold, and in a Document, whose words are no
/// boxes.
#[test]
fn words_under_the_mouse_stay_there() {
    let mut labels: String = String::new();
    for label in 0..60 {
        labels.push_str(&format!("        Label l{label} text=\"some words of label {label}, enough of them for two lines or three\", wrap=true, width=fill\n"));
    }
    let mut fx: Fx = Fx::new(&format!("View v {{\n    Scroll page width=fill, height=fill, on:zoom=Zoomed {{\n        Column all width=fill {{\n{labels}        }}\n    }}\n}}\n"));
    let scroll: NodeId = fx.id("page");
    fx.rt.set_scroll(scroll, PointEpx::new(0.0, 900.0));
    fx.frame();
    let mouse: PointEpx = PointEpx::new(20.0, 120.0);
    let label: String = (0..60).map(|label| format!("l{label}")).find(|name| fx.rect(name).contains(mouse)).expect("a label under the mouse");
    let share: f32 = (mouse.y - fx.rect(&label).y) / fx.rect(&label).h;
    stays_under(&mut fx, mouse, |fx| fx.rect(&label).y + fx.rect(&label).h * share);

    let mut fx: Fx = Fx::new("View v { Document doc width=fill, height=fill, font_size=10, on:zoom=Zoomed }");
    let doc: NodeId = fx.id("doc");
    let text: String = (0..300).map(|line| format!("line {line}\n")).collect();
    fx.rt.set_text(&mut fx.page, doc, &text);
    fx.rt.set_scroll(doc, PointEpx::new(0.0, 1000.0));
    fx.frame();
    // A line's number is where its words are: the one the mouse is on.
    let line_at = |fx: &Fx| -> usize { fx.rt.letter_at(&fx.page, fx.kept.rects(), doc, mouse, &FixedAdvance).expect("words under the mouse").0 };
    let was: usize = line_at(&fx);
    let line: usize = text[..was].matches('\n').count();
    for notches in [1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0] {
        fx.zoomed(mouse, ZoomBy::Notches(notches));
        for _ in 0..8 {
            fx.frame();
            assert_eq!(text[..line_at(&fx)].matches('\n').count(), line, "the line under the mouse");
        }
    }
}

/// With no mouse in it, a list keeps what is at its top; one at its start stays
/// there.
#[test]
fn a_zoom_from_code_keeps_the_top() {
    let mut fx: Fx = Fx::new("View v { Scroll page width=fill, height=fill { Column all { Panel a width=50, height=300 { } Panel b width=50, height=300 { } Panel c width=50, height=300 { } } } }".replace("} Panel", "}; Panel").as_str());
    let scroll: NodeId = fx.id("page");
    let zoom = |fx: &mut Fx, to: f32| {
        fx.rt.set_prop(scroll, prop::ZOOM, to);
        (0..8).for_each(|_| fx.frame());
    };
    zoom(&mut fx, 2.0);
    assert_eq!((fx.rt.scroll[scroll.index()].y, fx.rect("a").y), (Epx(0.0), Epx(0.0)), "at its start");
    zoom(&mut fx, 1.0);
    fx.rt.set_scroll(scroll, PointEpx::new(0.0, 330.0));
    fx.frame();
    zoom(&mut fx, 2.0);
    assert!((fx.rect("b").y - Epx(-60.0)).abs() < Epx(0.5), "a tenth of `b` is over the top: {:?}", fx.rect("b"));
    zoom(&mut fx, 0.5);
    assert!((fx.rect("b").y - Epx(-15.0)).abs() < Epx(0.5) || fx.rect("c").bottom() == VIEW.bottom(), "{:?}", fx.rect("b"));
}

/// Code that draws a `Surface` is asked again at each zoom, though the
/// Surface's size stays: its letters are larger.
#[test]
fn a_surface_drawn_by_code_is_asked_at_each_zoom() {
    let mut fx: Fx = Fx::new("View v { Surface board draw=commands, width=fill, height=fill }");
    let answer = |fx: &mut Fx| -> Vec<SurfaceAsk> {
        let mut asks: Vec<SurfaceAsk> = Vec::new();
        while let Some(ask) = fx.rt.next_surface_to_draw() {
            assert_eq!(fx.page.write_surface(ask).zoom(), ask.zoom);
            asks.push(ask);
        }
        asks
    };
    assert_eq!(answer(&mut fx).iter().map(|ask| ask.zoom).collect::<Vec<_>>(), [1.0]);
    let board: NodeId = fx.id("board");
    fx.rt.set_prop_instant(board, prop::ZOOM, 1.5);
    fx.frame();
    let asks: Vec<SurfaceAsk> = answer(&mut fx);
    assert_eq!(asks.iter().map(|ask| (ask.zoom, ask.width)).collect::<Vec<_>>(), [(1.5, VIEW.w)]);
    fx.frame();
    assert!(answer(&mut fx).is_empty());
}
