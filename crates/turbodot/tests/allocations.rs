//! Count of heap allocations a page costs while it runs, by
//! `turbodot::alloc_count`. The page runs in a `pages::PageStack`, which a
//! `Program` and a host with its own pages both stand on.
//!
//! One test in this file, on purpose: counts are for the whole process,
//! and cargo runs the tests of one file at the same time.
//!
//! Not in the crates.io package (`exclude` in Cargo.toml): it reads a font
//! from `assets/Fonts` at the top of the repository, which a package does
//! not carry.

// Built with no feature (a build script's use), TurboDot has no pages to test.
#![cfg(feature = "ui")]

use gogo_text::TextEngine;
use gogo_ui::{Buttons, Color_Straight_Srgb_4xU8_RGBA, CommandSurface, Draw, Event, EventKind, EventList, ImageKey, Images, MOUSE_ID, NO_KEY, NO_STR, NodeId, Orientation, Phase, PictureSurface, RectEpx, ScreenClass, StrId, TextAlign, Touch, compile, has_errors};
use turbodot::alloc_count::{self, CountingAlloc};
use turbodot::pages::{PageUi, ImageTable, PageId, PagePlatform, PageStack, UiAssets};
use gogo_ui::{EdgesEpx, Epx, FixedAdvance, PointEpx, PxPerEpx, SizeEpx, WholeSizePx};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

const PAGE: &str = r#"
View page background=#202020 {
    Column menu halign=left, valign=top, spacing=10, width=300 {
        Label title text="Volume", font_size=20, font_color=#FFFFFF
        Button tapButton text="Tap me", width=200, height=50
        Slider volume width=200, value=20
        Button turned text="Turned", width=120, height=40, rotate=15
        Scroll box width=200, height=80 {
            Label long text="one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten one two three four five six seven eight nine ten", wrap=true, width=fill, font_color=#FFFFFF
        }
    }
}
"#;

const SIZE: WholeSizePx = WholeSizePx::new(400, 400);
const EPX: PxPerEpx = PxPerEpx(1.0);
const FRAME_SECONDS: f32 = 0.016;

/// Held by a test for as long as it counts.
///
/// Needed because the count is of the whole process: a test that runs
/// on another thread at the same time adds its allocations to it.
static ONE_TEST_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Allocations `work` makes.
fn allocations_of(work: impl FnOnce()) -> u64 {
    let before: u64 = alloc_count::allocations();
    work();
    alloc_count::allocations() - before
}

/// One page in a stack, with what it lays out and draws against.
struct Shown {
    stack: PageStack,
    assets: UiAssets,
    platform: PagePlatform,
    id: PageId,
    /// `on:hover=` events of the last mouse move.
    heard: Vec<(PageId, Event)>,
}

impl Shown {
    fn new() -> Shown {
        Shown::of(PAGE)
    }

    /// The page `text` describes, in a stack.
    fn of(text: &str) -> Shown {
        let compiled = compile(text, &|_| None);
        assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
        let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
        let assets: UiAssets = UiAssets::new(TextEngine::new([("Roboto Regular", font)]), ImageTable::from_keys(Images::from_names(std::iter::empty::<&str>())));
        let platform: PagePlatform = PagePlatform::new(EdgesEpx::ZERO, Orientation::from_view(SizeEpx::new(SIZE.w as f32, SIZE.h as f32)), ScreenClass::from_view(SizeEpx::new(SIZE.w as f32, SIZE.h as f32)), None);
        let mut stack: PageStack = PageStack::new();
        let id: PageId = stack.add(PageUi::new(compiled.page));
        Shown { stack, assets, platform, id, heard: Vec::new() }
    }

    fn frame(&mut self) {
        self.stack.frame(FRAME_SECONDS, SIZE, EPX, &self.platform, &self.assets);
    }

    fn page(&self) -> &PageUi {
        self.stack.get(self.id)
    }

    fn touch(&mut self, phase: Phase, x: Epx, y: Epx, t: f64) -> EventList {
        self.stack.touch_to(self.id, phase, PointEpx { x, y }, t, MOUSE_ID, EPX, &self.assets)
    }

    fn hover(&mut self, x: Epx, y: Epx) {
        self.heard.clear();
        self.stack.hover(Some(self.id), Touch::mouse(Phase::Move, PointEpx { x, y }, 0.0, Buttons::NONE), &mut self.heard);
    }

    /// One sample of a pointer that presses, with all a device says.
    fn pointer(&mut self, touch: Touch) -> EventList {
        self.stack.pointer_to(self.id, touch, EPX, &self.assets)
    }
}

/// Still page allocates nothing, and neither does a touch, a mouse move
/// or a frame of a moving one: a pan, a slider drag with an event per
/// step.
///
/// Needed because a page does these most of the time: an allocation in
/// one repeats every frame or every finger move, and user sees stutter on
/// a slow phone.
#[test]
fn a_still_page_and_a_moving_one_allocate_nothing() {
    let _alone = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut shown: Shown = Shown::new();
    for _ in 0..3 {
        shown.frame();
    }
    let (button, slider, scroll): (NodeId, NodeId, NodeId) = (shown.page().node("tapButton"), shown.page().node("volume"), shown.page().node("box"));

    assert_eq!(allocations_of(|| shown.frame()), 0, "a frame of a page where nothing changed");
    assert_eq!(allocations_of(|| { shown.page().node("tapButton"); }), 0, "finding a node by its name");

    // Mouse comes onto the button, then moves on it.
    let on_button: RectEpx = shown.page().layout().expect("laid out").rect(button);
    shown.hover(on_button.x + Epx(10.0), on_button.y + Epx(10.0));
    shown.frame();
    shown.frame();
    assert_eq!(allocations_of(|| shown.hover(on_button.x + Epx(20.0), on_button.y + Epx(12.0))), 0, "the mouse moves on the node it is over");
    assert_eq!(allocations_of(|| shown.frame()), 0, "the frame after that move");
    shown.stack.unhover(&mut shown.heard);

    // Mouse moves on the turned button. Page with a turned node finds
    // node under mouse through point turned back, for every move.
    let turned: NodeId = shown.page().node("turned");
    let on_turned: RectEpx = shown.page().layout().expect("laid out").rect(turned);
    let at: PointEpx = on_turned.center();
    shown.hover(at.x, at.y);
    shown.frame();
    shown.frame();
    assert_eq!(gogo_ui::hit(&shown.page().page, shown.page().kept.frame(), at, false), Some(turned), "the mouse is over the turned button");
    assert_eq!(allocations_of(|| shown.hover(at.x + Epx(3.0), at.y + Epx(1.0))), 0, "the mouse moves on a turned node");
    assert_eq!(allocations_of(|| shown.frame()), 0, "the frame after that move");
    shown.stack.unhover(&mut shown.heard);

    // Finger pans the scrolling box.
    let in_box: RectEpx = shown.page().layout().expect("laid out").rect(scroll);
    let mut t: f64 = 1.0;
    shown.touch(Phase::Down, in_box.x + Epx(20.0), in_box.y + Epx(70.0), t);
    for step in 0..6 {
        t += FRAME_SECONDS as f64;
        let y: Epx = in_box.y + Epx(60.0) - Epx(8.0) * step as f32;
        let mut events: EventList = EventList::new();
        let for_the_touch: u64 = allocations_of(|| events = shown.touch(Phase::Move, in_box.x + Epx(20.0), y, t));
        let for_the_frame: u64 = allocations_of(|| shown.frame());
        assert!(events.is_empty(), "a pan causes no event: {events:?}");
        if step >= 2 {
            assert!(for_the_touch == 0 && for_the_frame == 0, "step {step} of the pan: {for_the_touch} for the touch, {for_the_frame} for the frame after it");
        }
    }
    assert!(shown.page().scroll_of(scroll).y > Epx(0.0), "the pan moved the text");
    shown.touch(Phase::Up, in_box.x + Epx(20.0), in_box.y + Epx(20.0), t + 0.02);
    for _ in 0..120 {
        shown.frame();
    }

    // Finger drags the slider.
    let on_slider: RectEpx = shown.page().layout().expect("laid out").rect(slider);
    t += 1.0;
    shown.touch(Phase::Down, on_slider.x + Epx(20.0), on_slider.y + on_slider.h / 2.0, t);
    for step in 0..6 {
        t += FRAME_SECONDS as f64;
        let x: Epx = on_slider.x + Epx(30.0) + Epx(10.0) * step as f32;
        let mut events: EventList = EventList::new();
        let for_the_touch: u64 = allocations_of(|| events = shown.touch(Phase::Move, x, on_slider.y + on_slider.h / 2.0, t));
        let for_the_frame: u64 = allocations_of(|| shown.frame());
        assert_eq!(events.len(), 1, "each step of the drag changes the value: {events:?}");
        if step >= 3 {
            assert!(for_the_touch == 0 && for_the_frame == 0, "step {step} of the drag: {for_the_touch} for the touch, {for_the_frame} for the frame after it");
        }
    }
    shown.touch(Phase::Up, on_slider.x + Epx(80.0), on_slider.y + on_slider.h / 2.0, t + 0.02);
    for _ in 0..60 {
        shown.frame();
    }

    // Finger taps the button: the tap comes back as an event.
    let (x, y): (Epx, Epx) = (on_button.x + Epx(10.0), on_button.y + Epx(10.0));
    for tap in 0..3 {
        t += 1.0;
        let for_the_down: u64 = allocations_of(|| { shown.touch(Phase::Down, x, y, t); });
        let mut events: EventList = EventList::new();
        let for_the_up: u64 = allocations_of(|| events = shown.touch(Phase::Up, x, y, t + 0.05));
        assert!(events.iter().any(|event| event.kind == EventKind::Activate), "a tap activates the button: {events:?}");
        if tap >= 1 {
            assert!(for_the_down == 0 && for_the_up == 0, "tap {tap}: {for_the_down} for the finger down, {for_the_up} for the finger up");
        }
        for _ in 0..60 {
            shown.frame();
        }
    }
}

/// A page with two boxes its code handles itself.
const PADS: &str = r#"
View page background=#202020 {
    Row halign=left, valign=top, spacing=10 {
        Panel left width=150, height=300, interactive=true, on:pointer=drawn, on:hover=aimed, on:wheel=zoomed
        Panel right width=150, height=300, interactive=true, on:pointer=drawn
    }
}
"#;

/// A sample of a pointer that presses, a mouse move over a box with
/// `on:hover=` and a wheel turn over one with `on:wheel=` allocate
/// nothing, each with the event it makes.
///
/// Needed because a phone hands several samples of a finger between two
/// frames, a brush reads every one, and a second finger doubles them: an
/// allocation in a sample repeats hundreds of times a second.
#[test]
fn a_pointer_sample_a_hover_and_a_wheel_turn_allocate_nothing() {
    let _alone = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut shown: Shown = Shown::of(PADS);
    for _ in 0..3 {
        shown.frame();
    }
    let (left, right): (RectEpx, RectEpx) = (shown.page().layout().expect("laid out").rect(shown.page().node("left")), shown.page().layout().expect("laid out").rect(shown.page().node("right")));
    // With the place in device pixels, as a host with a platform's sample hands it.
    let pen = |phase: Phase, x: Epx, y: Epx, t: f64, id: u64| Touch { phase, at: PointEpx { x, y }, t, id, tool: gogo_ui::Tool::Pen, pressure: 0.3, tilt: 25.0, tilt_toward: 40.0, window_px: Some(gogo_ui::PointPx { x: x * EPX, y: y * EPX }), ..Touch::PLAIN };

    // Mouse over the box that hears it. First moves make the lists they
    // need, once.
    shown.hover(left.x + Epx(20.0), left.y + Epx(20.0));
    shown.hover(left.x + Epx(22.0), left.y + Epx(20.0));
    assert_eq!(allocations_of(|| shown.hover(left.x + Epx(24.0), left.y + Epx(21.0))), 0, "a mouse move over a box with on:hover");
    assert_eq!(shown.heard.len(), 1, "and the box heard it");

    // Wheel over the same box.
    drop(shown.stack.wheel_to(shown.id, PointEpx { x: left.x + Epx(24.0), y: left.y + Epx(21.0) }, 1.0, gogo_ui::Mods::NONE));
    assert_eq!(allocations_of(|| drop(shown.stack.wheel_to(shown.id, PointEpx { x: left.x + Epx(24.0), y: left.y + Epx(21.0) }, -1.0, gogo_ui::Mods::CTRL))), 0, "a wheel turn over a box with on:wheel");

    // A pen on the left box, then a finger on the right one: two presses.
    assert_eq!(shown.pointer(pen(Phase::Down, left.x + Epx(30.0), left.y + Epx(30.0), 1.0, 1)).len(), 1);
    drop(shown.pointer(pen(Phase::Move, left.x + Epx(32.0), left.y + Epx(30.0), 1.01, 1)));
    assert_eq!(allocations_of(|| drop(shown.pointer(pen(Phase::Move, left.x + Epx(34.0), left.y + Epx(31.0), 1.02, 1)))), 0, "a sample of the first pointer");
    assert_eq!(shown.pointer(Touch { phase: Phase::Down, at: PointEpx { x: right.x + Epx(30.0), y: right.y + Epx(30.0) }, t: 1.03, id: 2, ..Touch::PLAIN }).len(), 1, "a second finger presses the other box");
    drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: right.x + Epx(32.0), y: right.y + Epx(30.0) }, t: 1.04, id: 2, ..Touch::PLAIN }));
    // Frames after the first samples take up what the mouse's leaving
    // and the two presses changed, once.
    shown.frame();
    shown.frame();
    assert_eq!(allocations_of(|| drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: right.x + Epx(34.0), y: right.y + Epx(30.0) }, t: 1.05, id: 2, ..Touch::PLAIN }))), 0, "a sample of the second pointer");
    assert_eq!(allocations_of(|| drop(shown.pointer(pen(Phase::Move, left.x + Epx(36.0), left.y + Epx(32.0), 1.06, 1)))), 0, "a sample of the first, with two down");
    assert_eq!(allocations_of(|| shown.frame()), 0, "the frame after");
    assert_eq!(allocations_of(|| drop(shown.pointer(Touch { phase: Phase::Up, at: PointEpx { x: right.x + Epx(34.0), y: right.y + Epx(30.0) }, t: 1.07, id: 2, ..Touch::PLAIN }))), 0, "the second finger lifts");
    assert_eq!(allocations_of(|| drop(shown.pointer(pen(Phase::Up, left.x + Epx(36.0), left.y + Epx(32.0), 1.08, 1)))), 0, "the first pointer lifts");
}

/// A page with what takes the keyboard: two buttons, a slider and a
/// text field.
const KEYS: &str = r#"
View page background=#202020 {
    Column halign=left, valign=top, spacing=10, width=300 {
        Button first text="First", width=200, height=50
        Button second text="Second", width=200, height=50
        Slider volume width=200, value=20
        Input name width=200, on:edit=nameEdited
    }
}
"#;

/// The `KEYS` page with its field holding the keyboard and a text typed
/// into it.
fn shown_with_typed_field() -> Shown {
    use gogo_ui::{Key, Mods};
    let mut shown: Shown = Shown::of(KEYS);
    for _ in 0..3 {
        shown.frame();
    }
    let field: RectEpx = shown.page().layout().expect("laid out").rect(shown.page().node("name"));
    drop(shown.touch(Phase::Down, field.x + Epx(20.0), field.y + field.h / 2.0, 2.0));
    drop(shown.touch(Phase::Up, field.x + Epx(20.0), field.y + field.h / 2.0, 2.1));
    shown.frame();
    for letter in "one two three".chars() {
        drop(shown.stack.key(Key::Char(letter), Mods::NONE, &shown.assets));
    }
    shown.frame();
    shown
}

/// A key press allocates nothing in the stack. A Tab from button to
/// button and an arrow that steps a slider allocate nothing at all. A
/// key, a cut and a paste in a text field allocate what gogo's own
/// editing of the field does, and the stack adds nothing to it.
///
/// Needed because a held key repeats about 30 times a second, and a
/// list made per press to carry its events would be made that often.
#[test]
fn a_key_press_a_cut_and_a_paste_allocate_nothing_in_the_stack() {
    use gogo_ui::{Key, Mods};
    let _alone = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut shown: Shown = Shown::of(KEYS);
    for _ in 0..3 {
        shown.frame();
    }
    let slider: RectEpx = shown.page().layout().expect("laid out").rect(shown.page().node("volume"));

    // No page has the keyboard: Tab goes into the page, then on.
    assert!(shown.stack.key(Key::Tab, Mods::NONE, &shown.assets).is_some(), "the page takes the first Tab");
    drop(shown.stack.key(Key::Tab, Mods::NONE, &shown.assets));
    shown.frame();
    assert_eq!(allocations_of(|| drop(shown.stack.key(Key::TabBack, Mods::NONE, &shown.assets))), 0, "a Tab from one button to the other");
    shown.frame();

    // The slider has the keyboard: an arrow steps it and it says so.
    drop(shown.touch(Phase::Down, slider.x + Epx(20.0), slider.y + slider.h / 2.0, 1.0));
    drop(shown.touch(Phase::Up, slider.x + Epx(20.0), slider.y + slider.h / 2.0, 1.1));
    shown.frame();
    let stepped: Option<(PageId, EventList)> = shown.stack.key(Key::Right, Mods::NONE, &shown.assets);
    assert!(stepped.is_some_and(|(id, events)| id == shown.id && !events.is_empty()), "the slider's page hears the step");
    shown.frame();
    assert_eq!(allocations_of(|| drop(shown.stack.key(Key::Right, Mods::NONE, &shown.assets))), 0, "an arrow that steps the slider");

    // The field has the keyboard. Two pages in the same state: one gets
    // each call through the stack, the other through gogo's own input.
    let mut through_stack: Shown = shown_with_typed_field();
    let mut through_gogo: Shown = shown_with_typed_field();
    let id: PageId = through_gogo.id;
    let gogo_key = |shown: &mut Shown, key: Key| -> EventList {
        let ui: &mut PageUi = shown.stack.get_mut(id);
        ui.input.key(&mut ui.page, &mut ui.runtime, ui.kept.frame(), &FixedAdvance, key, Mods::NONE)
    };
    for (key, what) in [(Key::Left, "an arrow that moves the field's caret"), (Key::Char('s'), "a letter typed into the field"), (Key::Backspace, "a letter deleted")] {
        let in_gogo: u64 = allocations_of(|| drop(gogo_key(&mut through_gogo, key)));
        assert_eq!(allocations_of(|| drop(through_stack.stack.key(key, Mods::NONE, &through_stack.assets))), in_gogo, "{what}: the stack adds nothing to gogo's own");
    }
    through_stack.stack.select_all_focused();
    through_gogo.stack.select_all_focused();
    let cut_in_gogo: u64 = allocations_of(|| {
        let ui: &mut PageUi = through_gogo.stack.get_mut(id);
        drop(ui.input.delete_selection(&mut ui.page, &mut ui.runtime));
    });
    let mut cut: Option<(PageId, EventList)> = None;
    assert_eq!(allocations_of(|| cut = through_stack.stack.delete_selection()), cut_in_gogo, "a cut: the stack adds nothing to gogo's own");
    assert!(cut.is_some_and(|(page, events)| page == through_stack.id && !events.is_empty()), "the field's page hears the cut");
    let paste_in_gogo: u64 = allocations_of(|| {
        let ui: &mut PageUi = through_gogo.stack.get_mut(id);
        drop(ui.input.paste(&mut ui.page, &mut ui.runtime, "one"));
    });
    let mut pasted: Option<(PageId, EventList)> = None;
    assert_eq!(allocations_of(|| pasted = through_stack.stack.paste("one")), paste_in_gogo, "a paste: the stack adds nothing to gogo's own");
    assert!(pasted.is_some_and(|(page, events)| page == through_stack.id && events.len() == 1), "the field's page hears the paste");
}

/// A page with three boxes its code draws: a photo it hands over, the
/// points it writes as draw commands, and a pad that takes fingers.
const SURFACES: &str = r#"
View page background=#202020 {
    Layers width=fill, height=fill {
        Surface photo draw=picture, fit=cover, width=fill, height=fill
        Surface score draw=commands, width=120, height=32, halign=right, valign=top
        Surface pad draw=commands, width=fill, height=200, valign=bottom, interactive=true, on:pointer_multi=drawn
    }
}
"#;

/// Writes the draw commands of every Surface the page asks for, as a
/// host does after its frame: a plate over the whole Surface and
/// `points` as text. Returns the count of Surfaces written.
fn write_surfaces(shown: &mut Shown, points: &str) -> usize {
    let ui: &mut PageUi = shown.stack.get_mut(shown.id);
    let mut written: usize = 0;
    while let Some(ask) = ui.runtime.next_surface_to_draw() {
        let mut out = ui.page.write_surface(ask);
        let whole: RectEpx = RectEpx { x: Epx(0.0), y: Epx(0.0), w: out.width(), h: out.height() };
        out.draw(Draw::Quad { rect: whole, color: Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0x80]), corner: Epx(6.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        let text: StrId = out.text(points);
        out.draw(Draw::Text { rect: whole, text, key: NO_KEY, font_size: Epx(16.0), color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), halign: TextAlign::Center, valign: TextAlign::Center, wrap: false, font: NO_STR, clip: gogo_ui::ClipText::NoClip });
        written += 1;
    }
    written
}

/// A Surface whose draw commands are written again every frame allocates
/// nothing, with the text they show changing each time. Neither does a
/// frame in which nothing changed, another picture handed to a Surface,
/// or a second finger on a Surface that holds one.
///
/// Needed because a game writes its world's commands every frame and a
/// painting takes two fingers for a zoom: an allocation there repeats
/// sixty times a second.
#[test]
fn a_surface_written_every_frame_allocates_nothing() {
    let _alone = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut shown: Shown = Shown::of(SURFACES);
    let photo: PictureSurface = PictureSurface::find(&shown.page().page, "photo").expect("photo");
    let score: CommandSurface = CommandSurface::find(&shown.page().page, "score").expect("score");
    let pad: CommandSurface = CommandSurface::find(&shown.page().page, "pad").expect("pad");

    // First frames: both command Surfaces are asked for, once.
    shown.frame();
    assert_eq!(write_surfaces(&mut shown, "3 points"), 2);
    shown.frame();
    assert_eq!(write_surfaces(&mut shown, "3 points"), 0, "nothing changed: nothing asked");
    assert_eq!(allocations_of(|| shown.frame()), 0, "a frame in which nothing changed");

    // The commands of one Surface, written again every frame. The first
    // round grows what the later ones use.
    for points in ["4 points", "5 points"] {
        shown.stack.get_mut(shown.id).surface_changed(score);
        shown.frame();
        assert_eq!(write_surfaces(&mut shown, points), 1);
    }
    for points in ["6 points", "7 points", "8 points"] {
        let allocations: u64 = allocations_of(|| {
            shown.stack.get_mut(shown.id).surface_changed(score);
            shown.frame();
            assert_eq!(write_surfaces(&mut shown, points), 1);
        });
        assert_eq!(allocations, 0, "commands written again, showing `{points}`");
    }
    let page: &PageUi = shown.page();
    assert!(matches!(page.page.surface_commands(score)[1], Draw::Text { text, .. } if page.page.str(text) == "8 points"));

    // A picture handed to the picture Surface, then another one.
    // The first two grow what the later ones use.
    for key in [1, 2] {
        shown.stack.get_mut(shown.id).runtime.set_picture(photo, ImageKey::new(key));
        shown.frame();
    }
    for key in [3, 4, 5] {
        let allocations: u64 = allocations_of(|| {
            shown.stack.get_mut(shown.id).runtime.set_picture(photo, ImageKey::new(key));
            shown.frame();
        });
        assert_eq!(allocations, 0, "another picture in a Surface, key {key}");
    }

    // Two fingers on one Surface: each has a press of its own.
    let on: RectEpx = shown.page().layout().expect("laid out").rect(pad);
    assert_eq!(shown.pointer(Touch { phase: Phase::Down, at: PointEpx { x: on.x + Epx(30.0), y: on.y + Epx(30.0) }, t: 1.0, id: 1, ..Touch::PLAIN }).len(), 1);
    assert_eq!(shown.pointer(Touch { phase: Phase::Down, at: PointEpx { x: on.x + Epx(90.0), y: on.y + Epx(30.0) }, t: 1.01, id: 2, ..Touch::PLAIN }).len(), 1, "the second finger on the Surface is heard too");
    drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: on.x + Epx(32.0), y: on.y + Epx(30.0) }, t: 1.02, id: 1, ..Touch::PLAIN }));
    drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: on.x + Epx(92.0), y: on.y + Epx(30.0) }, t: 1.03, id: 2, ..Touch::PLAIN }));
    shown.frame();
    shown.frame();
    assert_eq!(allocations_of(|| drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: on.x + Epx(34.0), y: on.y + Epx(31.0) }, t: 1.04, id: 1, ..Touch::PLAIN }))), 0, "a sample of the first finger on the Surface");
    assert_eq!(allocations_of(|| drop(shown.pointer(Touch { phase: Phase::Move, at: PointEpx { x: on.x + Epx(94.0), y: on.y + Epx(31.0) }, t: 1.05, id: 2, ..Touch::PLAIN }))), 0, "a sample of the second finger on the Surface");
    assert_eq!(allocations_of(|| shown.frame()), 0, "the frame after");
}
