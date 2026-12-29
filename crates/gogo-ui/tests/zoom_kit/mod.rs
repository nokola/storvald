//! A page at `zoom=2` beside the same page as written in half the window:
//! what the first draws is what the second draws, twice as large.
//!
//! Needed because a length is multiplied where it is read: one read past
//! that stays small in a zoomed box, and only a page that has such a box
//! shows it. Both roads run a page through the same steps, so a page
//! that is hovered, picked, scrolled or typed in is compared too.
//!
//! Twice, and no other zoom, so the two are equal to the bit: a doubled
//! number keeps every digit.

use std::path::Path;

use gogo_ui::layout::{FoundPicture, ShownRich, TextMeasure};
use gogo_ui::page::ImageKey;
use gogo_ui::rich::FormatId;
use gogo_ui::runtime::{DISABLED, FOCUSED, HELD, HOVERED, LEAF, MENU_OPENED, OPENED, Runtime, SELECTED};
use gogo_ui::{Buttons, Draw, Epx, EventList, FixedAdvance, Input, KeptFrame, Kind, NodeId, Page, Phase, PointEpx, RectEpx, RichStr, SizeEpx, SizePx, SourceByte, Touch, WholeSizePx, prop};

/// The window of the page as written; the zoomed one has twice as much.
const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 480.0, 640.0);
const ZOOM: f32 = 2.0;

/// A text for each Document of a page, with a block of every kind.
const TEXT: &str = "# A title\n\nWords, **bold** ones and `code`, enough of them for two lines at least in a box this wide, and [a link](https://example.com) beside ![a picture](one.png).\n\n![alone](two.png)\n\n- one\n- two\n  1. three\n\n> Said by someone.\n\n```\nlet x = 1;\nlet y = 2;\n```\n\n| Left | Right |\n|---|---|\n| a | words in a cell |\n\n---\n\n- [ ] to do\n- [x] done\n\nThe end.\n";

/// `FixedAdvance` whose rich texts are as large as the largest size a format
/// of them writes, and that finds each picture 60 by 30.
///
/// Needed because `FixedAdvance` lays every letter out at the Label's own
/// size: a heading that does not zoom would show no other box.
struct Sized;

impl Sized {
    fn size(rich: RichStr<'_>, own: Epx) -> Epx {
        rich.formats().iter().filter_map(|format| format.font_size).fold(own, |most, size| most.max(size * rich.zoom()))
    }

    fn shown(shown: ShownRich<'_>) -> ShownRich<'_> {
        ShownRich { font_size: Sized::size(shown.rich, shown.font_size), ..shown }
    }
}

impl TextMeasure for Sized {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure(text, font_size, max_width, font)
    }
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        FixedAdvance.measure_rich(rich, Sized::size(rich, font_size), max_width, font)
    }
    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        FixedAdvance.narrowest_wrap_rich(rich, Sized::size(rich, font_size), font)
    }
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        FixedAdvance.rich_places(Sized::shown(shown), places);
    }
    fn rich_boxes(&self, shown: ShownRich<'_>, boxes: &mut Vec<(NodeId, RectEpx)>) {
        FixedAdvance.rich_boxes(Sized::shown(shown), boxes);
    }
    fn rich_index_at(&self, shown: ShownRich<'_>, at: PointEpx) -> usize {
        FixedAdvance.rich_index_at(Sized::shown(shown), at)
    }
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        FixedAdvance.rich_word_at(Sized::shown(shown), at)
    }
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        FixedAdvance.rich_range_rects(Sized::shown(shown), ranges, rects);
    }
    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut gogo_ui::field::CaretPlaces) {
        FixedAdvance.caret_places(text, font_size, width, font, places);
    }
    fn image_size(&self, _key: ImageKey) -> Option<SizePx> {
        Some(SizePx::new(60.0, 30.0))
    }
    fn find_picture(&self, _address: &str, _folder: Option<&Path>) -> FoundPicture {
        FoundPicture::Ready { image: ImageKey::new(1), size: WholeSizePx::new(60, 30) }
    }
}

/// One of the two: a page that runs, and what its last frame drew.
struct Road {
    page: Page,
    rt: Runtime,
    input: Input,
    now: f64,
    /// The sizes and values the page heard of (`on:edit=`, `on:change=`).
    heard: Vec<String>,
    kept: KeptFrame,
    draws: Vec<Draw>,
    /// How much larger it shows.
    zoom: f32,
}

impl Road {
    fn new(page: Page, zoom: f32) -> Road {
        let mut rt: Runtime = Runtime::new(&page);
        if zoom != 1.0 {
            rt.set_prop_instant(NodeId::new(0), prop::ZOOM, zoom);
        }
        Road { page, rt, input: Input::new(), now: 0.0, heard: Vec::new(), kept: KeptFrame::default(), draws: Vec::new(), zoom }
    }

    /// The mouse in `node`'s box, `at` how far across it, 0 to 1, and `off`
    /// epx of the page as written on.
    fn mouse(&mut self, phase: Phase, node: NodeId, at: (f32, f32), off: (f32, f32)) {
        self.now += if phase == Phase::Down { 5.0 } else { 0.05 };
        let rect: RectEpx = self.kept.rects()[node.index()];
        let at: PointEpx = PointEpx { x: rect.x + rect.w * at.0 + Epx(off.0 * self.zoom), y: rect.y + rect.h * at.1 + Epx(off.1 * self.zoom) };
        let buttons: Buttons = if phase == Phase::Up { Buttons::NONE } else { Buttons::PRIMARY };
        if phase == Phase::Down {
            self.input.hover(&self.page, &mut self.rt, self.kept.frame(), at);
            self.frame();
        }
        let events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &Sized, Touch::mouse(phase, at, self.now, buttons));
        // Places are the page's, and a value is what the file writes.
        self.heard.extend(events.into_iter().map(|event| format!("{:?}", event.kind)).filter(|kind| kind.starts_with("Edit") || kind.starts_with("Change")));
    }

    fn frame(&mut self) {
        let view: RectEpx = RectEpx::new(0.0, 0.0, VIEW.w.0 * self.zoom, VIEW.h.0 * self.zoom);
        self.kept.frame_retained(&mut self.rt, &mut self.page, view, &Sized, &mut self.draws, None);
    }
}

/// `of`, a page's boxes of `kinds`.
fn nodes_of(page: &Page, is_one: impl Fn(Kind) -> bool) -> Vec<NodeId> {
    (0..page.nodes.len()).map(NodeId::from_index).filter(|node| is_one(page.nodes[*node].kind)).collect()
}

/// What `page` draws at `zoom=2`, where it is not twice what `same`, the same
/// page, draws in half the window. Empty: nowhere.
///
/// Each line names the step it was seen after; a step says its first alone.
///
/// `rows`: how many each `repeat` shows. `most`: how many boxes are pressed and
/// scrolled, each in a step of its own.
pub fn differences(page: Page, same: Page, rows: usize, most: usize) -> Vec<String> {
    let mut roads: [Road; 2] = [Road::new(page, ZOOM), Road::new(same, 1.0)];
    let mut found: Vec<String> = Vec::new();
    let mut step = |roads: &mut [Road; 2], what: &str, change: &dyn Fn(&mut Road)| {
        for road in roads.iter_mut() {
            change(road);
            // Twice: what a frame finds out, a List's length say, the next one
            // shows.
            road.frame();
            road.frame();
        }
        found.extend(first_difference(&roads[0], &roads[1]).map(|line| format!("{what}: {line}")));
    };
    step(&mut roads, "as it starts", &|_| {});
    step(&mut roads, "as it comes in", &|road| {
        road.rt.play_entrances(&road.page);
        road.rt.tick(&mut road.page, 0.05);
    });
    step(&mut roads, "with rows", &|road| {
        let _ = road.rt.show_sample_rows(&mut road.page, rows);
    });
    let documents: Vec<NodeId> = nodes_of(&roads[0].page, |kind| kind == Kind::Document);
    if !documents.is_empty() {
        step(&mut roads, "with plain text", &|road| documents.iter().for_each(|doc| road.rt.set_text(&mut road.page, *doc, TEXT)));
        step(&mut roads, "with selected words", &|road| documents.iter().for_each(|doc| road.rt.select_places(*doc, SourceByte(20)..SourceByte(90))));
        step(&mut roads, "with Markdown", &|road| documents.iter().for_each(|doc| road.rt.set_markdown(&mut road.page, *doc, TEXT)));
    }
    for (what, bit) in [("hovered", HOVERED), ("picked", SELECTED), ("held", HELD), ("open", OPENED), ("with a menu open", MENU_OPENED), ("a leaf", LEAF), ("off", DISABLED)] {
        let set = |road: &mut Road, is_on: bool| {
            for node in nodes_of(&road.page, |_| true) {
                road.rt.set_state(node, bit, is_on);
            }
            road.rt.tick(&mut road.page, 10.0);
        };
        step(&mut roads, what, &|road| set(road, true));
        step(&mut roads, &format!("no more {what}"), &|road| set(road, false));
    }
    for node in nodes_of(&roads[0].page, |kind| matches!(kind, Kind::Input | Kind::Button | Kind::Document)).into_iter().take(most) {
        step(&mut roads, "with the keyboard", &|road| road.rt.set_state(node, FOCUSED, true));
        step(&mut roads, "without the keyboard", &|road| road.rt.set_state(node, FOCUSED, false));
    }
    // The mouse, on what is in view: it lands on what is drawn.
    let is_pressed = |kind: Kind| matches!(kind, Kind::Slider | Kind::Input | Kind::Check | Kind::Toggle | Kind::Radio | Kind::Document | Kind::Splitter | Kind::DropDown | Kind::Tab | Kind::ListItem | Kind::Menu | Kind::Custom);
    for node in nodes_of(&roads[1].page, is_pressed).into_iter().take(most) {
        let rect: RectEpx = roads[1].kept.rects()[node.index()];
        if rect.w.0 >= 1.0 && rect.h.0 >= 1.0 && VIEW.contains(rect.center()) {
            let name: String = format!("node {}", node.index());
            step(&mut roads, &format!("after a press on {name}"), &|road| {
                road.mouse(Phase::Down, node, (0.5, 0.5), (0.0, 0.0));
                road.mouse(Phase::Up, node, (0.5, 0.5), (0.0, 0.0));
            });
            step(&mut roads, &format!("with {name} dragged"), &|road| {
                road.mouse(Phase::Down, node, (0.2, 0.5), (0.0, 0.0));
                road.mouse(Phase::Move, node, (0.7, 0.5), (3.0, 0.0));
            });
            step(&mut roads, &format!("after a drag of {name}"), &|road| road.mouse(Phase::Up, node, (0.7, 0.5), (3.0, 0.0)));
        }
    }
    // A bar that takes room: the one a Dock's bars are copied from has none,
    // and a press at its place is a press on whatever lies at the page's
    // corner.
    let bars: Vec<NodeId> = nodes_of(&roads[0].page, |kind| kind == Kind::Splitter).into_iter().filter(|bar| roads[0].kept.rects()[bar.index()].w > Epx::ZERO).collect();
    for node in bars.into_iter().take(most) {
        for far in [-400.0, 400.0] {
            step(&mut roads, &format!("with node {} dragged as far as it goes", node.index()), &|road| {
                road.mouse(Phase::Down, node, (0.5, 0.5), (0.0, 0.0));
                road.mouse(Phase::Move, node, (0.5, 0.5), (far, far));
                road.mouse(Phase::Up, node, (0.5, 0.5), (0.0, 0.0));
            });
        }
    }
    let scrollers: Vec<NodeId> = nodes_of(&roads[0].page, |kind| matches!(kind, Kind::Scroll | Kind::List | Kind::Tree | Kind::Document));
    for node in scrollers.iter().copied().take(most.div_ceil(4)) {
        // Past the reach of a Splitter beside the box, which is the mouse's and
        // the same at any zoom.
        for (what, from, to) in [("down", (1.0, 0.0), (-9.0, 40.0)), ("across", (0.0, 1.0), (40.0, -9.0))] {
            let start: (f32, f32) = if what == "down" { (-9.0, 5.0) } else { (5.0, -9.0) };
            step(&mut roads, &format!("with node {} scrolled {what} by its bar", node.index()), &|road| {
                road.mouse(Phase::Down, node, from, start);
                road.mouse(Phase::Move, node, from, to);
            });
            step(&mut roads, "with its bar let go", &|road| road.mouse(Phase::Up, node, from, to));
        }
    }
    for offset in [37.0, 611.0] {
        step(&mut roads, "scrolled", &|road| scrollers.iter().for_each(|node| road.rt.set_scroll(*node, PointEpx::new(0.0, offset * road.zoom))));
    }
    found
}

/// The first thing the two draw another way: a box, else a command.
fn first_difference(zoomed: &Road, plain: &Road) -> Option<String> {
    if zoomed.heard != plain.heard {
        return Some(format!("the page heard {:?}, not {:?}", zoomed.heard, plain.heard));
    }
    let name = |at: usize| {
        let node = &plain.page.nodes[at];
        format!("node {at}, {:?} `{}` of line {}", node.kind, plain.page.str(node.name), node.line)
    };
    let twice = |rect: &RectEpx| RectEpx::new(rect.x.0 * ZOOM, rect.y.0 * ZOOM, rect.w.0 * ZOOM, rect.h.0 * ZOOM);
    for (at, (is, was)) in zoomed.kept.rects().iter().zip(plain.kept.rects()).enumerate() {
        if *is != twice(was) {
            return Some(format!("{} is at {is:?}, not at {:?}", name(at), twice(was)));
        }
    }
    let (is, was) = (&zoomed.kept.look().tap_places, &plain.kept.look().tap_places);
    if is.len() != was.len() || is.iter().zip(was).any(|(is, was)| is.rect != twice(&was.rect)) {
        return Some(format!("links are pressed at {:?}, not twice {:?}", is.iter().map(|place| place.rect).collect::<Vec<_>>(), was.iter().map(|place| place.rect).collect::<Vec<_>>()));
    }
    let wanted: Vec<Draw> = plain.draws.iter().map(|draw| draw.scaled_about(PointEpx::ZERO, ZOOM)).collect();
    if zoomed.draws.len() != wanted.len() {
        return Some(format!("{} commands, not {}", zoomed.draws.len(), wanted.len()));
    }
    zoomed.draws.iter().zip(&wanted).enumerate().find(|(_, (is, wanted))| is != wanted).map(|(at, (is, wanted))| format!("command {at} is\n        {is:?}\n    not {wanted:?}"))
}
