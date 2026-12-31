//! Several pages in one stack, run with no window: which page takes a
//! finger, which pages are drawn, what a page reads from the screen, and
//! the picture table.
//!
//! Not in the crates.io package (`exclude` in Cargo.toml): it reads a font
//! from `assets/Fonts` at the top of the repository, which a package does
//! not carry.

// Built with no feature (a build script's use), TurboDot has no pages to test.
#![cfg(feature = "ui")]

use gogo_text::TextEngine;
use gogo_ui::{Buttons, Color_Straight_Srgb_4xU8_RGBA, Event, EventKind, EventList, HoverPhase, ImageKey, Images, MOUSE_ID, Mods, NodeId, Orientation, Page, Phase, PointerSample, PointPx, RectEpx, ScreenClass, Tool, Touch, compile, has_errors};
use turbodot::pages::{PageUi, ImageTable, PageId, PagePlatform, PageStack, PictureFile, UiAssets};
use gogo_ui::{EdgesEpx, Epx, PointEpx, Px, PxPerEpx, SizeEpx, WholeSizePx};

/// A page with one wide button at its top left.
const BOTTOM: &str = r#"
View bottom background=#101010 {
    Button wide text="Wide", width=300, height=200, halign=left, valign=top
}
"#;

/// A page with one small button at its top left, and nothing else that
/// takes a touch.
const TOP: &str = r#"
View top {
    Button small text="Small", width=100, height=50, halign=left, valign=top
}
"#;

const SIZE: WholeSizePx = WholeSizePx::new(400, 300);
const EPX: PxPerEpx = PxPerEpx(1.0);

fn page(text: &str) -> Page {
    let compiled = compile(text, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    compiled.page
}

fn assets() -> UiAssets {
    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    UiAssets::new(TextEngine::new([("Roboto Regular", font)]), ImageTable::from_keys(Images::from_names(std::iter::empty::<&str>())))
}

fn platform() -> PagePlatform {
    PagePlatform::new(EdgesEpx::ZERO, Orientation::from_view(SizeEpx::new(SIZE.w as f32, SIZE.h as f32)), ScreenClass::from_view(SizeEpx::new(SIZE.w as f32, SIZE.h as f32)), None)
}

/// The two pages in one stack after a frame: `BOTTOM` below, `TOP` above.
fn two_pages() -> (PageStack, UiAssets, PageId, PageId) {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let bottom: PageId = stack.add(PageUi::new(page(BOTTOM)));
    let top: PageId = stack.add(PageUi::new(page(TOP)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    (stack, assets, bottom, top)
}

/// The node of the page `id` that its file names `name`.
fn node(stack: &PageStack, id: PageId, name: &str) -> NodeId {
    stack.get(id).page.find(name).unwrap_or_else(|| panic!("no node named `{name}`"))
}

/// A press and a lift at (`x`, `y`) epx.
///
/// Returns the page that took the press, with the events of both.
fn tap(stack: &mut PageStack, assets: &UiAssets, x: f32, y: f32) -> Option<(PageId, EventList)> {
    let (id, mut events) = stack.touch(Phase::Down, PointEpx::new(x, y), 1.0, 1, EPX, assets)?;
    events.extend(stack.touch(Phase::Up, PointEpx::new(x, y), 1.05, 1, EPX, assets).expect("the lift follows the press").1);
    Some((id, events))
}

/// Outline names every node that shows, with the rectangle a test reads
/// from the same frame. Empty before first frame.
#[test]
fn the_outline_gives_each_node_its_kind_its_name_and_its_rectangle() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(BOTTOM)));
    assert_eq!(stack.get(id).outline(), "", "no frame yet");
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let outline: String = stack.get(id).outline();
    let lines: Vec<&str> = outline.lines().collect();
    assert_eq!(lines, ["View bottom x=0 y=0 w=400 h=300", "  Button wide x=0 y=0 w=300 h=200"], "{outline}");
    let wide: RectEpx = stack.get(id).layout().expect("laid out").rect(stack.get(id).node("wide"));
    assert_eq!((wide.x, wide.y, wide.w, wide.h), (Epx(0.0), Epx(0.0), Epx(300.0), Epx(200.0)));
}

/// Root's opaque `background=` is read with no frame drawn: a window is
/// filled with it before its first frame.
#[test]
fn a_page_names_its_roots_opaque_background_before_any_frame() {
    let mut stack: PageStack = PageStack::new();
    let opaque: PageId = stack.add(PageUi::new(page("View card background=#17181C, corner_radius=12")));
    let no_background: PageId = stack.add(PageUi::new(page(TOP)));
    let see_through: PageId = stack.add(PageUi::new(page("View sheet background=alpha(black, 0.6)")));
    assert_eq!(stack.get(opaque).root_background(), Some(Color_Straight_Srgb_4xU8_RGBA([0x17, 0x18, 0x1C, 0xFF])));
    assert_eq!(stack.get(no_background).root_background(), None);
    assert_eq!(stack.get(see_through).root_background(), None);
}

/// Page covers its viewport when root paints an opaque plate with square
/// corners over all of it, and from first frame on.
#[test]
fn a_page_covers_its_viewport_when_its_root_is_an_opaque_plate() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let opaque: PageId = stack.add(PageUi::new(page(BOTTOM)));
    let no_background: PageId = stack.add(PageUi::new(page(TOP)));
    let see_through: PageId = stack.add(PageUi::new(page("View sheet background=alpha(black, 0.6)")));
    let rounded: PageId = stack.add(PageUi::new(page("View card background=#101010, corner_radius=12")));
    let small: PageId = stack.add(PageUi::new(page("View box background=#101010, width=200, height=100")));
    assert!(!stack.get(opaque).covers_viewport(), "no frame yet");
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    assert!(stack.get(opaque).covers_viewport());
    assert!(!stack.get(no_background).covers_viewport());
    assert!(!stack.get(see_through).covers_viewport());
    assert!(!stack.get(rounded).covers_viewport());
    assert!(!stack.get(small).covers_viewport());
}

/// A press where both pages have a button goes to the page on top. A
/// press where only the page below has one goes through the page on top
/// to it. A press where neither has one goes to no page.
#[test]
fn a_press_goes_to_the_topmost_page_with_a_node_under_it() {
    let (mut stack, assets, bottom, top) = two_pages();
    let small: RectEpx = stack.get(top).kept.rects()[node(&stack, top, "small").index()];
    assert_eq!((small.x, small.y, small.w, small.h), (Epx(0.0), Epx(0.0), Epx(100.0), Epx(50.0)));

    let (id, events) = tap(&mut stack, &assets, 50.0, 25.0).expect("a page takes it");
    assert_eq!(id, top);
    assert!(events.iter().any(|event| event.kind == EventKind::Activate && event.node == node(&stack, top, "small")), "{events:?}");

    let (id, events) = tap(&mut stack, &assets, 250.0, 150.0).expect("a page takes it");
    assert_eq!(id, bottom, "the page on top has nothing there");
    assert!(events.iter().any(|event| event.kind == EventKind::Activate && event.node == node(&stack, bottom, "wide")), "{events:?}");

    assert!(tap(&mut stack, &assets, 350.0, 250.0).is_none(), "no page has a node there");
}

/// A modal page takes a press that lands on none of its nodes, so the
/// page below does not get it.
#[test]
fn a_modal_page_takes_a_press_beside_its_nodes() {
    let (mut stack, assets, _bottom, top) = two_pages();
    stack.get_mut(top).is_modal = true;
    let (id, events) = tap(&mut stack, &assets, 250.0, 150.0).expect("the modal page takes it");
    assert_eq!(id, top);
    assert!(events.is_empty(), "nothing of the page below is pressed: {events:?}");
}

/// A finger that came down on one page stays with it: when it lifts where
/// the page on top has a button, the tap is still the lower page's.
#[test]
fn a_finger_stays_with_the_page_it_came_down_on() {
    let (mut stack, assets, bottom, top) = two_pages();
    let (id, _) = stack.touch(Phase::Down, PointEpx::new(250.0, 150.0), 1.0, 7, EPX, &assets).expect("the page below takes it");
    assert_eq!(id, bottom);
    assert_eq!(stack.touched_by(7), Some(bottom));
    let (id, _) = stack.touch(Phase::Move, PointEpx::new(50.0, 25.0), 1.1, 7, EPX, &assets).expect("the move follows the finger's page");
    assert_eq!(id, bottom);
    let (id, events) = stack.touch(Phase::Up, PointEpx::new(50.0, 25.0), 1.2, 7, EPX, &assets).expect("the lift follows the finger's page");
    assert_eq!(id, bottom);
    assert!(events.iter().any(|event| event.kind == EventKind::Activate && event.node == node(&stack, bottom, "wide")), "the tap is the wide button's: {events:?}");
    assert!(!stack.get(top).runtime.dirty, "the page on top saw nothing of the finger");
    assert_eq!(stack.touched_by(7), None, "a lifted finger belongs to no page");
}

/// A page taken out of the order is neither drawn nor touched, and comes
/// back as it was.
#[test]
fn a_page_out_of_the_order_is_neither_drawn_nor_touched() {
    let (mut stack, assets, bottom, top) = two_pages();
    assert_eq!(stack.draws().len(), 2);
    stack.order_remove(top);
    assert!(stack.contains(top) && !stack.is_ordered(top));
    assert_eq!(stack.draws().len(), 1);
    let (id, _) = tap(&mut stack, &assets, 50.0, 25.0).expect("the page below takes it");
    assert_eq!(id, bottom, "the page on top is out of the order");

    stack.order_top(top);
    assert_eq!(stack.order, [bottom, top]);
    assert_eq!(tap(&mut stack, &assets, 50.0, 25.0).expect("a page takes it").0, top);

    stack.order_below(top, bottom);
    assert_eq!(stack.order, [top, bottom]);
    assert_eq!(tap(&mut stack, &assets, 50.0, 25.0).expect("a page takes it").0, bottom, "the wide button is on top now");

    stack.remove(top);
    assert!(!stack.contains(top));
    assert!(stack.take_freed() && !stack.take_freed(), "a removed page is reported once");
}

/// An event with no `on:` action is for the handler named like the nearest
/// named node above it.
#[test]
fn an_event_names_its_handler() {
    let (mut stack, assets, bottom, _top) = two_pages();
    let (id, events) = tap(&mut stack, &assets, 250.0, 150.0).expect("the page below takes it");
    let activate: &Event = events.iter().find(|event| event.kind == EventKind::Activate).expect("a tap");
    assert_eq!(stack.get(id).page.handler_name(activate), Some("wide"));
    assert_eq!(id, bottom);
}

/// A page with a box its code handles itself at its top left.
const PAD: &str = r#"
View below background=#101010 {
    Panel pad width=300, height=200, halign=left, valign=top, interactive=true, on:pointer=drawn, on:hover=over, mouse_buttons=any
}
"#;

/// A page with one small button at its bottom right, and nothing else
/// that takes a touch.
const CORNER: &str = r#"
View above {
    Button small text="Small", width=100, height=50, halign=right, valign=bottom
}
"#;

/// `PAD` below, `CORNER` above, after a frame.
fn pad_under_a_button() -> (PageStack, UiAssets, PageId, PageId) {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let below: PageId = stack.add(PageUi::new(page(PAD)));
    let above: PageId = stack.add(PageUi::new(page(CORNER)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    (stack, assets, below, above)
}

/// `pointer` hands a page all a device said about a sample: here a pen
/// with its side button, its pressure, its lean and a key held.
#[test]
fn the_whole_sample_reaches_the_box_under_a_pen() {
    let (mut stack, assets, below, _above) = pad_under_a_button();
    let pen = Touch { phase: Phase::Down, at: PointEpx::new(40.0, 30.0), t: 4.0, id: 9, tool: Tool::Pen, buttons: Buttons::PRIMARY.with(Buttons::SECONDARY), pressure: 0.4, tilt: 20.0, tilt_toward: 90.0, mods: Mods::CTRL, window_px: None };
    let (id, events) = stack.pointer(pen, EPX, &assets).expect("the page with the pad takes it");
    assert_eq!(id, below);
    let EventKind::Pointer(phase, sample) = events[0].kind else { panic!("{events:?}") };
    assert_eq!(stack.get(id).page.handler_name(&events[0]), Some("drawn"));
    assert_eq!((phase, sample.at.x, sample.at.y, sample.finger, sample.tool, sample.pressure, sample.tilt, sample.tilt_toward, sample.time, sample.mods), (Phase::Down, Epx(40.0), Epx(30.0), 9, Tool::Pen, 0.4, 20.0, 90.0, 4.0, Mods::CTRL));
    assert!(sample.buttons.has(Buttons::SECONDARY));
}

/// A page laid out at 2.5 device pixels an epx hands a box its sample's
/// place in pixels at that scale, with no word from the host: a press,
/// and a mouse that presses nothing. A place the host gave in pixels is
/// handed on as it is.
#[test]
fn a_sample_carries_its_place_in_pixels_at_the_scale_the_page_is_laid_out_for() {
    const DENSE: PxPerEpx = PxPerEpx(2.5);
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(PAD)));
    stack.frame(0.0, WholeSizePx::new(1000, 750), DENSE, &platform(), &assets);
    let (_, events) = stack.touch(Phase::Down, PointEpx::new(40.0, 30.0), 1.0, 1, DENSE, &assets).expect("the pad takes it");
    let EventKind::Pointer(_, sample) = events[0].kind else { panic!("{events:?}") };
    assert_eq!((sample.window.x, sample.window.y, sample.window_px), (Epx(40.0), Epx(30.0), PointPx { x: Px(100.0), y: Px(75.0) }));
    let given = PointPx { x: Px(101.13), y: Px(76.4) };
    let (_, events) = stack.pointer(Touch { phase: Phase::Move, at: PointEpx { x: given.x / DENSE, y: given.y / DENSE }, t: 1.1, id: 1, window_px: Some(given), ..Touch::PLAIN }, DENSE, &assets).expect("the same page");
    let EventKind::Pointer(_, sample) = events[0].kind else { panic!("{events:?}") };
    assert_eq!(sample.window_px, given, "the host's own numbers");
    stack.touch(Phase::Up, PointEpx::new(40.0, 30.0), 1.2, 1, DENSE, &assets);
    let mut heard: Vec<(PageId, Event)> = Vec::new();
    stack.hover(Some(id), Touch::mouse(Phase::Move, PointEpx::new(60.0, 20.0), 0.0, Buttons::NONE), &mut heard);
    let EventKind::Hover(_, over) = heard[0].1.kind else { panic!("{heard:?}") };
    assert_eq!(over.window_px, PointPx { x: Px(150.0), y: Px(50.0) });
    // Laid out for another scale: the next sample is at that one.
    stack.frame(0.0, WholeSizePx::new(400, 300), PxPerEpx(1.0), &platform(), &assets);
    let (_, events) = stack.touch(Phase::Down, PointEpx::new(40.0, 30.0), 2.0, 1, PxPerEpx(1.0), &assets).expect("the pad takes it");
    let EventKind::Pointer(_, sample) = events[0].kind else { panic!("{events:?}") };
    assert_eq!(sample.window_px, PointPx { x: Px(40.0), y: Px(30.0) });
}

/// The mouse is one pointer: a second button that goes down while a page
/// holds the mouse stays with that page, also over another page's node.
#[test]
fn a_second_button_of_the_mouse_stays_with_the_page_that_holds_it() {
    let (mut stack, assets, below, above) = pad_under_a_button();
    let (first, _) = stack.pointer(Touch::mouse(Phase::Down, PointEpx::new(40.0, 30.0), 1.0, Buttons::MIDDLE), EPX, &assets).expect("the pad takes the middle button");
    assert_eq!(first, below);
    // Over the small button of the page above, the left button goes down.
    let (second, events) = stack.pointer(Touch::mouse(Phase::Down, PointEpx::new(390.0, 290.0), 1.1, Buttons::MIDDLE.with(Buttons::PRIMARY)), EPX, &assets).expect("the same page");
    assert_eq!(second, below, "the page that holds the mouse, not the one under it now");
    assert!(matches!(events[0].kind, EventKind::Pointer(Phase::Move, PointerSample { finger: MOUSE_ID, .. })), "a move of the press it has: {events:?}");
    assert!(!stack.get(above).runtime.has(node(&stack, above, "small"), gogo_ui::runtime::HELD), "the button of the page above is not pressed");
    let (last, events) = stack.pointer(Touch::mouse(Phase::Up, PointEpx::new(390.0, 290.0), 1.2, Buttons::NONE), EPX, &assets).expect("the lift follows");
    assert_eq!(last, below);
    assert!(matches!(events[0].kind, EventKind::Pointer(Phase::Up, _)));
    // The mouse is free again: a press over the small button is that page's.
    let (free, _) = stack.pointer(Touch::mouse(Phase::Down, PointEpx::new(390.0, 290.0), 2.0, Buttons::PRIMARY), EPX, &assets).expect("the page above");
    assert_eq!(free, above);
}

/// `hover` tells the box under the mouse, and tells it once more when
/// the mouse is over another page.
#[test]
fn hover_reaches_the_box_under_the_mouse_and_says_when_it_left() {
    let (mut stack, _assets, below, above) = pad_under_a_button();
    let mut heard: Vec<(PageId, Event)> = Vec::new();
    stack.hover(Some(below), Touch::mouse(Phase::Move, PointEpx::new(40.0, 30.0), 0.0, Buttons::NONE), &mut heard);
    assert_eq!(heard.len(), 1);
    assert!(heard[0].0 == below && matches!(heard[0].1.kind, EventKind::Hover(HoverPhase::Over, PointerSample { at, .. }) if at == PointEpx::new(40.0, 30.0)), "{heard:?}");
    heard.clear();
    stack.hover(Some(above), Touch::mouse(Phase::Move, PointEpx::new(390.0, 290.0), 0.1, Buttons::NONE), &mut heard);
    assert_eq!(heard.len(), 1, "the button has no `on:hover=`: only the pad hears, that the mouse left");
    assert!(heard[0].0 == below && matches!(heard[0].1.kind, EventKind::Hover(HoverPhase::Left, _)), "{heard:?}");
    heard.clear();
    stack.unhover(&mut heard);
    assert!(heard.is_empty(), "it left once");
}

/// A child page at the window's edge gets the whole inset, a child that
/// starts inside the window gets what its distance from the edge leaves,
/// and a child far inside gets none.
#[test]
fn a_child_page_gets_the_part_of_the_inset_its_place_does_not_cover() {
    let window: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
    let mut platform: PagePlatform = platform();
    platform.safe = EdgesEpx::new(10.0, 40.0, 0.0, 20.0);
    assert_eq!(platform.residual(window, window).safe, EdgesEpx::new(10.0, 40.0, 0.0, 20.0));
    assert_eq!(platform.residual(window, RectEpx::new(4.0, 30.0, 396.0, 260.0)).safe, EdgesEpx::new(6.0, 10.0, 0.0, 10.0));
    assert_eq!(platform.residual(window, RectEpx::new(100.0, 100.0, 100.0, 100.0)).safe, EdgesEpx::ZERO);
}

/// A page is laid out again when the insets change, and not when the same
/// platform comes again.
#[test]
fn the_same_platform_twice_lays_nothing_out_again() {
    let (mut stack, assets, bottom, _top) = two_pages();
    let mut platform: PagePlatform = platform();
    stack.frame(0.0, SIZE, EPX, &platform, &assets);
    assert!(!stack.get(bottom).runtime.dirty);
    platform.safe = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
    let page_ui: &mut PageUi = stack.get_mut(bottom);
    platform.apply(&page_ui.page, &mut page_ui.runtime);
    assert!(page_ui.runtime.dirty, "new insets ask for a layout");
    stack.frame(0.0, SIZE, EPX, &platform, &assets);
    let page_ui: &mut PageUi = stack.get_mut(bottom);
    platform.apply(&page_ui.page, &mut page_ui.runtime);
    assert!(!page_ui.runtime.dirty, "the same insets again ask for none");
}

/// A key that code makes while the app runs gets a row in every column of
/// the picture table, and the bytes to decode count down as they are
/// taken.
///
/// Needed because a key without a size row is laid out 0 wide: the user
/// sees an empty place where the picture belongs.
#[test]
fn a_key_made_later_has_its_rows_and_pending_bytes_count_down() {
    static FILE: [u8; 4] = [1, 2, 3, 4];
    let keys: Images = Images::from_names(["res://a.png", "res://b.png"]);
    let mut table: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(&FILE[..])), None], vec![true, false], vec![Some(WholeSizePx::new(7, 9)), None]);
    let (a, b): (ImageKey, ImageKey) = (table.get("res://a.png").expect("a key"), table.get("res://b.png").expect("a key"));
    assert!(table.is_lazy(a) && !table.is_lazy(b));
    assert_eq!((table.size(a), table.size(b)), (Some(WholeSizePx::new(7, 9)), None));

    let later: ImageKey = table.intern("code://later");
    assert_eq!(later.index(), 2);
    assert_eq!(table.sizes().len(), 3, "the size column grew with the key");
    assert_eq!((table.size(later), table.is_lazy(later), table.pending_bytes(later)), (None, false, None));
    assert_eq!(table.intern("code://later"), later, "the same name is the same key");
    assert_eq!(table.len(), 3);

    assert_eq!(table.pending_count(), 1);
    assert_eq!(table.take_pending(a).as_deref(), Some(&FILE[..]));
    assert_eq!((table.pending_count(), table.take_pending(a)), (0, None));
}

/// The picture table on a real GPU: an upload lands the size with the
/// pixels and says when the size changed, and only a `release=unused`
/// picture that no page marks leaves the GPU, to be decoded again.
///
/// Needed because both go wrong without a sign in the layout's numbers:
/// with a size that lags the pixels the user sees a picture 0 wide, and
/// with a picture that is never freed the app's memory grows with every
/// page visited.
///
/// Ignored unless asked for: it needs a GPU adapter, which a hosted test
/// machine may not have, and a test that returned early there would count
/// as passed without having run. On a machine with a GPU:
///
///     cargo test -p turbodot -- --include-ignored
#[cfg(feature = "gpu")]
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn an_upload_lands_its_size_and_only_an_unmarked_releasable_picture_is_freed() {
    static FILE_A: [u8; 4] = [1, 2, 3, 4];
    static FILE_B: [u8; 4] = [5, 6, 7, 8];
    static FILE_KEPT: [u8; 4] = [9, 9, 9, 9];
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
    let keys: Images = Images::from_names(["res://a.png", "res://b.png", "res://kept.png"]);
    let mut table: ImageTable = ImageTable::new(keys, vec![Some(PictureFile::Built(&FILE_A[..])), Some(PictureFile::Built(&FILE_B[..])), Some(PictureFile::Built(&FILE_KEPT[..]))], vec![false; 3], vec![Some(WholeSizePx::new(1, 1)); 3]);
    let (a, b, kept): (ImageKey, ImageKey, ImageKey) = (ImageKey::from_index(0), ImageKey::from_index(1), ImageKey::from_index(2));
    table.set_release_unused(&[a, b]);
    let from_code: ImageKey = table.intern("code://c");
    let one_pixel: Vec<u8> = vec![255u8; 4];
    for key in [a, b, kept] {
        assert!(table.take_pending(key).is_some());
        assert!(!table.upload_image(&mut renderer, &gpu.device, &gpu.queue, key, &one_pixel, WholeSizePx::new(1, 1)), "the size the header gave stays");
    }
    assert!(table.upload_image(&mut renderer, &gpu.device, &gpu.queue, from_code, &one_pixel, WholeSizePx::new(1, 1)), "the first upload of a picture from code changes its size");
    assert_eq!(table.size(from_code), Some(WholeSizePx::new(1, 1)));
    let six_pixels: Vec<u8> = vec![255u8; 3 * 2 * 4];
    assert!(table.upload_image(&mut renderer, &gpu.device, &gpu.queue, from_code, &six_pixels, WholeSizePx::new(3, 2)), "a new size is a change");
    assert!(!table.upload_image(&mut renderer, &gpu.device, &gpu.queue, from_code, &six_pixels, WholeSizePx::new(3, 2)), "the same size again is none");
    assert_eq!(table.size(from_code), Some(WholeSizePx::new(3, 2)));
    assert_eq!(table.pending_count(), 0);

    // Only `a` is marked as shown: `b` goes; `a`, the picture without
    // `release=unused` and the picture from code stay.
    let mut live: Vec<bool> = vec![false; table.len()];
    live[a.index()] = true;
    let mut freed: Vec<ImageKey> = Vec::new();
    table.release_unmarked(&mut renderer, &gpu.device, &live, &mut freed);
    assert_eq!(freed, [b]);
    assert!(renderer.has_image(a) && renderer.has_image(from_code) && renderer.has_image(kept));
    assert!(!renderer.has_image(b));
    assert_eq!(table.pending_bytes(b), Some(&FILE_B[..]), "its file is in line to be decoded again");
    assert_eq!((table.pending_count(), table.size(b)), (1, Some(WholeSizePx::new(1, 1))), "layout still knows its size");

    freed.clear();
    table.release_unmarked(&mut renderer, &gpu.device, &live, &mut freed);
    assert!(freed.is_empty(), "a freed picture is not freed twice");
}

/// A Button that repeats while held: after the frames of 0.35 s, the
/// page's `autorepeat` events of the repeats due at 0.2 s and 0.3 s are
/// there to take, named by their handler; after the lift, none comes.
///
/// Needed because the program hands a page these events from its frame,
/// where no finger is: a page that holds them back would never be heard.
#[test]
fn a_held_button_repeats_through_the_page_stack() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page("View held {\n    Button step text=\"+\", width=100, height=100, halign=left, valign=top, on:press=Step, autorepeat_after_sec=0.2, autorepeat_per_sec=10, on:autorepeat=Step\n}\n")));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let (pressed, events) = stack.touch(Phase::Down, PointEpx::new(50.0, 50.0), 1.0, 1, EPX, &assets).expect("the page takes the press");
    assert!(pressed == id && events.iter().any(|event| event.kind == EventKind::Press), "{events:?}");
    let mut heard: Vec<String> = Vec::new();
    let mut repeats: usize = 0;
    for _ in 0..21 {
        assert!(stack.frame(1.0 / 60.0, SIZE, EPX, &platform(), &assets), "a held repeat asks for the next frame");
        while let Some((at, events)) = stack.next_autorepeats(0) {
            assert_eq!(at, id);
            for event in &events {
                assert_eq!(event.kind, EventKind::Autorepeat);
                heard.push(stack.get(id).page.handler_name(event).expect("a handler").to_string());
                repeats += 1;
            }
        }
    }
    assert!(repeats == 2 && heard.iter().all(|name| name == "Step"), "due at 0.2 s and 0.3 s, both to `Step`: {heard:?}");
    let _ = stack.touch(Phase::Up, PointEpx::new(50.0, 50.0), 1.4, 1, EPX, &assets);
    stack.frame(1.0, SIZE, EPX, &platform(), &assets);
    assert!(stack.next_autorepeats(0).is_none(), "no repeat after the lift");
}


/// A label at the top left of a dark page.
#[cfg(all(feature = "gpu", target_os = "windows"))]
const LABEL_ALONE: &str = r#"
View page background=#101010 {
    Layers all width=fill, height=fill {
        Label words text="MMMM MMMM", font_size=40, font_color=#FFFFFF, halign=left, valign=top
    }
}
"#;

/// The same label with a red box drawn after it, over it.
#[cfg(all(feature = "gpu", target_os = "windows"))]
const LABEL_UNDER_A_BOX: &str = r#"
View page background=#101010 {
    Layers all width=fill, height=fill {
        Label words text="MMMM MMMM", font_size=40, font_color=#FFFFFF, halign=left, valign=top
        Panel cover background=#FF0000, width=390, height=120, halign=left, valign=top
    }
}
"#;

/// A page drawn on the CPU, as a window's frames are before its GPU's
/// first (`DrawWith::CpuThenGpuOnWindows`): the pixels of its top left
/// 380 by 100, as [red, green, blue].
#[cfg(all(feature = "gpu", target_os = "windows"))]
fn cpu_drawn_top_left(source: &str) -> Vec<[u8; 3]> {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    stack.add(PageUi::new(page(source)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, EPX, SIZE);
    assert_eq!((picture.width, picture.height), (SIZE.w, SIZE.h));
    (0..100).flat_map(|y| (0..380).map(move |x| (x, y))).map(|(x, y)| { let pixel: [u8; 4] = picture.at(x, y); [pixel[0], pixel[1], pixel[2]] }).collect()
}

/// The CPU draws a page's letters over its background, and a box drawn
/// after a text over that text's letters, as the list orders them. It
/// copies letters in after its boxes, so the order is its own work.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_box_over_the_letters_drawn_before_it() {
    let alone: Vec<[u8; 3]> = cpu_drawn_top_left(LABEL_ALONE);
    let white: usize = alone.iter().filter(|pixel| **pixel == [0xFF, 0xFF, 0xFF]).count();
    assert!(white > 200, "the label's letters show over the page: {white} white pixels");
    assert!(alone.iter().filter(|pixel| **pixel == [0x10, 0x10, 0x10]).count() > 20_000, "the page's own color around them");

    let covered: Vec<[u8; 3]> = cpu_drawn_top_left(LABEL_UNDER_A_BOX);
    let not_red: usize = covered.iter().filter(|pixel| **pixel != [0xFF, 0x00, 0x00]).count();
    assert_eq!(not_red, 0, "the box covers every letter under it");
}

/// A dark page whose label code gives a rich text.
const RICH_LABEL: &str = r#"
View page background=#101010 {
    Layers all width=fill, height=fill {
        Label words text="plain", font_size=40, font_color=#FFFFFF, halign=left, valign=top
    }
}
"#;

/// A rich label is laid out by its runs' formats: a run twice the label's
/// size makes the label taller. In every build of TurboDot: with the
/// `ads` feature, a page measures its text through the measure that also
/// knows the ad banner's size.
///
/// Red when a page measures a rich label as its plain letters.
#[test]
fn a_rich_label_is_as_tall_as_its_biggest_run() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(RICH_LABEL)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let words: NodeId = node(&stack, id, "words");
    let plain: f32 = stack.get(id).layout().expect("laid out").rect(words).h.0;
    let mut rich: gogo_ui::RichText = gogo_ui::RichText::new();
    rich.push("plain ");
    rich.push_with("big", &gogo_ui::TextFormat { font_size: Some(gogo_ui::Epx(80.0)), ..gogo_ui::TextFormat::PLAIN });
    let page_ui: &mut PageUi = stack.get_mut(id);
    page_ui.runtime.set_rich(&mut page_ui.page, words, rich.as_rich_str());
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let tall: f32 = stack.get(id).layout().expect("laid out").rect(words).h.0;
    assert!(tall > plain * 1.5, "{plain} epx, then {tall} epx");
}

/// A box in a sentence's line sits after the words before it, on the
/// text engine's lines: in every build of TurboDot, the `ads` feature's
/// measure too.
///
/// Red when a page's measure hands out no box: the box's node keeps the
/// zero rectangle.
#[test]
fn a_box_in_a_sentence_sits_after_the_words_before_it() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(r#"
View page background=#101010 {
    Layers all width=fill, height=fill {
        Label words halign=left, valign=top, font_size=20, text=rich"Press {save} now." {
            Rectangle save 16x16, color=#FF0000
        }
    }
}
"#)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let (words, save): (NodeId, NodeId) = (node(&stack, id, "words"), node(&stack, id, "save"));
    let layout = stack.get(id).layout().expect("laid out");
    let (label, square): (RectEpx, RectEpx) = (layout.rect(words), layout.rect(save));
    assert_eq!((square.w, square.h), (Epx(16.0), Epx(16.0)));
    assert!(square.x > label.x + Epx(40.0) && square.x + square.w < label.x + label.w - Epx(30.0), "after \"Press \", before \" now.\": {square:?} in {label:?}");
    assert!(square.y >= label.y && square.y + square.h <= label.y + label.h + Epx(1.0), "inside its line: {square:?} in {label:?}");
}

/// The CPU draws a rich label as the GPU does: each run's letters in its
/// format's color, and a run's background under its letters.
///
/// Red when the CPU leaves rich text out, or tints every letter by the
/// label's color.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_each_run_of_a_rich_label_in_its_format() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(RICH_LABEL)));
    let mut rich: gogo_ui::RichText = gogo_ui::RichText::new();
    rich.push("MM ");
    rich.push_with("MM", &gogo_ui::TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), ..gogo_ui::TextFormat::PLAIN });
    rich.push(" ");
    rich.push_with("MM", &gogo_ui::TextFormat { background: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF)), ..gogo_ui::TextFormat::PLAIN });
    let words: NodeId = node(&stack, id, "words");
    let page_ui: &mut PageUi = stack.get_mut(id);
    page_ui.runtime.set_rich(&mut page_ui.page, words, rich.as_rich_str());
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, EPX, SIZE);
    let pixels: Vec<[u8; 3]> = (0..100).flat_map(|y| (0..380).map(move |x| (x, y))).map(|(x, y)| { let pixel: [u8; 4] = picture.at(x, y); [pixel[0], pixel[1], pixel[2]] }).collect();
    let count = |color: [u8; 3]| pixels.iter().filter(|pixel| **pixel == color).count();
    assert!(count([0xFF, 0xFF, 0xFF]) > 200, "white letters, the label's color");
    assert!(count([0xFF, 0x00, 0x00]) > 200, "red letters, a run's color");
    assert!(count([0x00, 0x00, 0xFF]) > 300, "a run's blue background");
}

/// The CPU draws a task's box (Markdown's `- [ ]`, `- [x]`) as the GPU
/// does: a square's outline in its letter's color with the plate inside,
/// and for a task done a check mark through its lower middle.
///
/// Red when the CPU leaves a task's box out, fills it, or draws no check
/// mark in a task done.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_tasks_box_with_its_check_mark_once_done() {
    const RED: [u8; 3] = [0xFF, 0x00, 0x00];
    const GREEN: [u8; 3] = [0x00, 0xFF, 0x00];
    const PLATE: [u8; 3] = [0x10, 0x10, 0x10];
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(RICH_LABEL)));
    let mut rich: gogo_ui::RichText = gogo_ui::RichText::new();
    rich.push_task(gogo_ui::TaskMark::ToDo, Epx(32.0), Epx::ZERO, &gogo_ui::TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), ..gogo_ui::TextFormat::PLAIN });
    rich.push(" to do ");
    rich.push_task(gogo_ui::TaskMark::Done, Epx(32.0), Epx::ZERO, &gogo_ui::TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00)), ..gogo_ui::TextFormat::PLAIN });
    let words: NodeId = node(&stack, id, "words");
    let page_ui: &mut PageUi = stack.get_mut(id);
    page_ui.runtime.set_rich(&mut page_ui.page, words, rich.as_rich_str());
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, EPX, SIZE);
    let at = |x: u32, y: u32| -> [u8; 3] { let pixel: [u8; 4] = picture.at(x, y); [pixel[0], pixel[1], pixel[2]] };
    // Each box's edges, from the pixels in its color: left, top, right,
    // bottom.
    let edges = |color: [u8; 3]| -> [u32; 4] {
        let shown: Vec<(u32, u32)> = (0..100).flat_map(|y| (0..380).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == color).collect();
        assert!(shown.len() > 40, "a box in {color:?}: {} pixels", shown.len());
        [shown.iter().map(|p| p.0).min().unwrap_or(0), shown.iter().map(|p| p.1).min().unwrap_or(0), shown.iter().map(|p| p.0).max().unwrap_or(0), shown.iter().map(|p| p.1).max().unwrap_or(0)]
    };
    // The check mark's lowest point, where its two strokes meet.
    let corner_of_check = |[left, top, right, bottom]: [u32; 4]| -> (u32, u32) {
        let [[_, _], [x, y], [_, _]] = gogo_ui::draw::CHECK_MARK_POINTS;
        (left + (x * (right - left) as f32).round() as u32, top + (y * (bottom - top) as f32).round() as u32)
    };
    let to_do: [u32; 4] = edges(RED);
    assert!((30..=34).contains(&(to_do[2] - to_do[0] + 1)), "a square 32 pixels wide: {to_do:?}");
    assert_eq!(at((to_do[0] + to_do[2]) / 2, (to_do[1] + to_do[3]) / 2), PLATE, "the plate inside a task's box");
    let (x, y) = corner_of_check(to_do);
    assert_eq!(at(x, y), PLATE, "no check mark in a task to do");
    let done: [u32; 4] = edges(GREEN);
    let (x, y) = corner_of_check(done);
    assert_eq!(at(x, y), GREEN, "a check mark in a task done");
    assert_eq!(at((done[0] + done[2]) / 2, done[1] + (done[3] - done[1]) / 5), PLATE, "the plate around a check mark, not a filled box");
}

/// The CPU draws a native Check as the GPU does: checked, an accent box
/// with a white check mark through its lower middle.
///
/// Red when the CPU leaves out a Check's check mark
/// (`Draw::Mark`).
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_checked_checks_check_mark() {
    const ACCENT: [u8; 3] = [0x20, 0x60, 0xFF];
    const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    stack.add(PageUi::new(page(r#"
theme {
    accent = #2060FF
}
View page background=#F0F0F0 {
    Layers all width=fill, height=fill {
        Check done 40x40, selected=true, halign=left, valign=top
    }
}
"#)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, EPX, SIZE);
    let at = |x: f32, y: f32| -> [u8; 3] { let pixel: [u8; 4] = picture.at(x as u32, y as u32); [pixel[0], pixel[1], pixel[2]] };
    // The 20 box sits at the Check's left, in the middle of its height.
    let [[_, _], [x, y], [_, _]] = gogo_ui::draw::CHECK_MARK_POINTS;
    assert_eq!(at(x * 20.0, 10.0 + y * 20.0), WHITE, "a white check mark where its strokes meet");
    assert_eq!(at(10.0, 14.0), ACCENT, "accent around the check mark");
}

/// The CPU draws a dashed box at 1.5 pixels an epx as the GPU does: each
/// of its four sides 2 pixels thick (`gogo_ui::draw::line_px_box`).
///
/// Red when the CPU snaps a dash's two edges on their own, as it does a
/// plate's: the box's left and top sides come out 1 pixel thick, its
/// right and bottom 2.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_dashed_box_one_thickness_on_all_four_sides() {
    let px_per_epx: PxPerEpx = PxPerEpx(1.5);
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    // A box 32 by 14 epx at an odd place, (11, 17), its border one long
    // dash all the way round.
    stack.add(PageUi::new(page(r#"
View page background=#FFFFFF {
    Rectangle r 32x14, margin_left=11, margin_top=17, halign=left, valign=top,
        border_thickness=1, border_color=#000000FF, border_dash=[100]
}
"#)));
    stack.frame(0.0, SIZE, px_per_epx, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, px_per_epx, SIZE);
    let is_dark = |x: u32, y: u32| -> bool {
        let pixel: [u8; 4] = picture.at(x, y);
        pixel[0] < 0x80 && pixel[1] < 0x80 && pixel[2] < 0x80
    };
    // In pixels the box is 17..65 across and 26..47 down; its middle is
    // (41, 36).
    let top: usize = (20..36).filter(|&y| is_dark(41, y)).count();
    let bottom: usize = (36..55).filter(|&y| is_dark(41, y)).count();
    let left: usize = (10..41).filter(|&x| is_dark(x, 36)).count();
    let right: usize = (41..75).filter(|&x| is_dark(x, 36)).count();
    assert_eq!([top, right, bottom, left], [2, 2, 2, 2], "each side's thickness in pixels: top, right, bottom, left");
}

/// The CPU draws a disc in the middle of its ring at 1.5 pixels an epx, as
/// the GPU does: both where layout put them (`gogo_ui::draw::curve_px_box`).
/// Measured as the middle of what each covers.
///
/// Red when the CPU rounds a circle's corner to a whole pixel: the disc jumps
/// by half a pixel as the GPU's first frame takes the place of the CPU's.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_disc_in_the_middle_of_its_ring() {
    let px_per_epx: PxPerEpx = PxPerEpx(1.5);
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    stack.add(PageUi::new(page(r#"
View page background=#000000 {
    Layers shapes 30x30, margin_left=11, margin_top=17, halign=left, valign=top {
        Circle ring 30x30, border_color=#FF0000, border_thickness=2
        Circle disc 20x20, halign=center, valign=center, color=#00FF00
    }
}
"#)));
    stack.frame(0.0, SIZE, px_per_epx, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, px_per_epx, SIZE);
    let middle_of = |channel: usize| -> (f32, f32) {
        let mut sums: (f32, f32, f32) = (0.0, 0.0, 0.0);
        for (x, y) in (0..80).flat_map(|y| (0..80).map(move |x| (x, y))) {
            let cover: f32 = f32::from(picture.at(x, y)[channel]);
            sums = (sums.0 + (x as f32 + 0.5) * cover, sums.1 + (y as f32 + 0.5) * cover, sums.2 + cover);
        }
        (sums.0 / sums.2, sums.1 / sums.2)
    };
    // (11 + 15, 17 + 15) epx.
    for (name, channel) in [("ring", 0), ("disc", 1)] {
        let (x, y): (f32, f32) = middle_of(channel);
        assert!((x - 39.0).abs() < 0.06 && (y - 48.0).abs() < 0.06, "the {name} is about {x}, {y}");
    }
}

/// The CPU draws a box's solid border at 1.5 pixels an epx as the GPU
/// does: each of its four sides 2 pixels thick, each pixel all black
/// (`gogo_ui::draw::stroke_px`).
///
/// Red when the CPU draws a border a fraction of a pixel thick: each side
/// a black pixel and a half-strength gray one, soft.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_bordered_box_one_sharp_thickness_on_all_four_sides() {
    let px_per_epx: PxPerEpx = PxPerEpx(1.5);
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    // A box 32 by 14 epx at an odd place, (11, 17), its border solid.
    stack.add(PageUi::new(page(r#"
View page background=#FFFFFF {
    Rectangle r 32x14, margin_left=11, margin_top=17, halign=left, valign=top,
        border_thickness=1, border_color=#000000FF
}
"#)));
    stack.frame(0.0, SIZE, px_per_epx, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, px_per_epx, SIZE);
    // The pixels of a run that are not white, and whether each is black.
    let touched = |pixels: Vec<[u8; 4]>| -> (usize, bool) {
        let touched: Vec<[u8; 4]> = pixels.into_iter().filter(|p| p[0] < 0xF8 || p[1] < 0xF8 || p[2] < 0xF8).collect();
        (touched.len(), touched.iter().all(|p| p[0] < 0x10 && p[1] < 0x10 && p[2] < 0x10))
    };
    // In pixels the box is 17..65 across and 26..47 down; its middle is
    // (41, 36).
    let top = touched((20..36).map(|y| picture.at(41, y)).collect());
    let bottom = touched((36..55).map(|y| picture.at(41, y)).collect());
    let left = touched((10..41).map(|x| picture.at(x, 36)).collect());
    let right = touched((41..75).map(|x| picture.at(x, 36)).collect());
    assert_eq!([top, right, bottom, left], [(2, true); 4], "each side's pixels and whether all are black: top, right, bottom, left");
}

/// The CPU draws a picture that fills its box up to the box beside it, at
/// scalings where the box is no whole number of pixels large
/// (`gogo_ui::draw::Fit::place_px`).
///
/// Red when a column of the page's color shows between the two: a dark line
/// through a sheet that is made of both.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_leaves_no_gap_between_a_picture_and_the_box_beside_it() {
    use gogo_ui::outlines::{Command, Fill, Outlines, Paint, Path, Shape, Verb};
    const BLACK: [u8; 4] = [0, 0, 0, 0xFF];
    // A black picture, all of it.
    let all = Path { verbs: vec![Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close], points: vec![[0.0, 0.0], [27.0, 0.0], [27.0, 28.0], [0.0, 28.0]] };
    let fill = Fill { shape: Shape { path: all, even_odd: false, crisp: false }, paint: Paint::Current { opacity: 1.0 } };
    let outlines: Vec<u8> = Outlines::still([27.0, 28.0], vec![Command::Fill(fill)]).to_bytes();
    for px_per_epx in [1.25, 1.6, 1.7].map(PxPerEpx) {
        for left in 0..12 {
            let assets: UiAssets = assets();
            let mut stack: PageStack = PageStack::new();
            stack.add(PageUi::new(page(&format!(r#"
View page background=#FFFFFF {{
    Row halign=left, valign=top, margin_left={left}.3, margin_top=8 {{
        Image end source="res://end.svg", width=27, height=28
        Rectangle middle color=#000000, width=40, height=28
    }}
}}
"#))));
            stack.frame(0.0, SIZE, px_per_epx, &platform(), &assets);
            let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
            let key: ImageKey = lists[0].0.iter().find_map(|draw| if let gogo_ui::Draw::Image { image, .. } = draw { Some(*image) } else { None }).expect("the picture is drawn");
            assets.text.borrow_mut().set_outlines(key, gogo_text::OutlinesBytes::Read(outlines.clone().into()));
            let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, px_per_epx, SIZE);
            let at = |epx: f32| -> u32 { (epx * px_per_epx.0).round() as u32 };
            let left: f32 = left as f32 + 0.3;
            let others: Vec<u32> = (at(left)..at(left + 67.0)).filter(|x| picture.at(*x, at(22.0)) != BLACK).collect();
            assert!(others.is_empty(), "from {left} at {px_per_epx:?}: {others:?} are not black");
        }
    }
}

/// The CPU draws a line through struck words (`~~words~~`), as the GPU
/// does: a row of their red across most of the word, between its letters'
/// top and bottom.
///
/// Red when the CPU leaves out the line through a run.
#[cfg(all(feature = "gpu", target_os = "windows"))]
#[test]
fn the_cpu_draws_a_line_through_struck_words() {
    const RED: [u8; 3] = [0xFF, 0x00, 0x00];
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(RICH_LABEL)));
    let mut rich: gogo_ui::RichText = gogo_ui::RichText::new();
    rich.push("Hi ");
    rich.push_with("Gone", &gogo_ui::TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), is_struck_through: true, ..gogo_ui::TextFormat::PLAIN });
    let words: NodeId = node(&stack, id, "words");
    let page_ui: &mut PageUi = stack.get_mut(id);
    page_ui.runtime.set_rich(&mut page_ui.page, words, rich.as_rich_str());
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let lists: Vec<(&[gogo_ui::Draw], &Page)> = stack.draws().into_iter().map(|(draws, page, _)| (draws, page)).collect();
    let picture: turbodot::Picture = turbodot::debug_cpu_picture_of_lists(&lists, &mut assets.text.borrow_mut(), None, EPX, SIZE);
    let at = |x: u32, y: u32| -> [u8; 3] { let pixel: [u8; 4] = picture.at(x, y); [pixel[0], pixel[1], pixel[2]] };
    let red: Vec<(u32, u32)> = (0..100).flat_map(|y| (0..380).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == RED).collect();
    assert!(red.len() > 100, "red letters: {} pixels", red.len());
    let (left, right): (u32, u32) = (red.iter().map(|p| p.0).min().unwrap_or(0), red.iter().map(|p| p.0).max().unwrap_or(0));
    let (top, bottom): (u32, u32) = (red.iter().map(|p| p.1).min().unwrap_or(0), red.iter().map(|p| p.1).max().unwrap_or(0));
    // No row of "Gone"'s letters runs red across the word: only a line
    // through them does.
    let longest_red_row: u32 = (top + 2..bottom.saturating_sub(1))
        .map(|y| {
            let (mut longest, mut run): (u32, u32) = (0, 0);
            for x in left..=right {
                run = if at(x, y) == RED { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            longest
        })
        .max()
        .unwrap_or(0);
    assert!(longest_red_row * 10 > (right - left) * 7, "a line through the run: {longest_red_row} of {} pixels", right - left);
}

/// A page whose long list lies under an empty `Layers`, as a page with a
/// button in its corner is often written. In the list: a short list, a strip
/// that pans sideways, and one that shows all it has.
const UNDER_AN_OVERLAY: &str = r#"
View page {
    Scroll all allow=vertical {
        Column {
            Scroll short allow=vertical, width=200, height=50 {
                Panel low width=100, height=20
            }
            Scroll strip allow=horizontal, width=200, height=50 {
                Panel wide width=900, height=50
            }
            Scroll fits allow=horizontal, width=200, height=50 {
                Panel narrow width=100, height=50
            }
            Panel tall width=200, height=900
        }
    }
    Layers overlay {
        Button corner text="Back", width=60, height=40, halign=right, valign=bottom
    }
}
"#;

/// The wheel scrolls the box a finger would, up to its edges: a box that
/// takes no input, drawn over it, is passed over. One with nothing to scroll
/// leaves the turn to the one around it, one at its end keeps it. A control
/// over the list keeps the turn, and nothing moves.
///
/// Red when a page with an empty `Layers` over its list does not scroll, or
/// when a short list in a long page stops the wheel.
#[test]
fn the_wheel_scrolls_what_a_finger_would() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(UNDER_AN_OVERLAY)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let mut turned = |x: f32, y: f32, notches: f32| -> (Epx, Epx) {
        assert!(stack.get_mut(id).wheel(PointEpx::new(x, y), notches, Mods::NONE).is_some(), "the turn is the page's");
        stack.frame(0.0, SIZE, EPX, &platform(), &assets);
        let of = |name: &str| stack.get(id).scroll_of(node(&stack, id, name));
        (of("all").y, of("strip").x)
    };
    let notch: Epx = Epx(48.0);
    assert_eq!(turned(300.0, 200.0, -1.0), (notch, Epx::ZERO), "under the empty box");
    assert_eq!(turned(399.0, 200.0, 1.0), (Epx::ZERO, Epx::ZERO), "at its edge, over its bar");
    assert_eq!(turned(100.0, 25.0, -1.0), (notch, Epx::ZERO), "over a list that shows all it has");
    assert_eq!(turned(300.0, 200.0, 1.0), (Epx::ZERO, Epx::ZERO));
    assert_eq!(turned(100.0, 125.0, -1.0), (notch, Epx::ZERO), "over a strip that does");
    assert_eq!(turned(300.0, 200.0, 1.0), (Epx::ZERO, Epx::ZERO));
    assert_eq!(turned(100.0, 75.0, -1.0), (Epx::ZERO, notch), "over a strip with more");
    assert_eq!(turned(100.0, 75.0, -100.0), (Epx::ZERO, Epx(700.0)), "to its end");
    assert_eq!(turned(100.0, 75.0, -1.0), (Epx::ZERO, Epx(700.0)), "which keeps the turn");
    assert_eq!(turned(380.0, 280.0, -1.0), (Epx::ZERO, Epx(700.0)), "over a Button");
}

/// Two fingers that go sideways on a touchpad move what pans sideways, and pass
/// over a list that goes down only. In a text whose lines do not fold they and
/// the wheel with Shift go along the lines, the wheel alone down.
///
/// Red when the end of a long line cannot be reached with a touchpad, or a list
/// goes down as the hand goes sideways.
#[test]
fn a_touchpad_goes_sideways() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(UNDER_AN_OVERLAY)));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let mut swiped = |x: f32, y: f32| -> (bool, Epx, Epx) {
        let is_taken: bool = stack.get_mut(id).scroll_sideways(PointEpx::new(x, y), -1.0);
        stack.frame(0.0, SIZE, EPX, &platform(), &assets);
        let of = |name: &str| stack.get(id).scroll_of(node(&stack, id, name));
        (is_taken, of("all").y, of("strip").x)
    };
    let notch: Epx = Epx(48.0);
    assert_eq!(swiped(300.0, 200.0), (false, Epx::ZERO, Epx::ZERO), "over a list that goes down only");
    assert_eq!(swiped(100.0, 75.0), (true, Epx::ZERO, notch), "over a strip");

    let text: PageId = stack.add(PageUi::new(page("View page { Document doc width=fill, height=fill }")));
    let doc: NodeId = node(&stack, text, "doc");
    stack.get_mut(text).set_text(doc, &format!("{}\n", "a long line of code ".repeat(20)).repeat(100));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let at: PointEpx = PointEpx::new(100.0, 75.0);
    let mut turned = |turn: &dyn Fn(&mut PageUi) -> bool| -> PointEpx {
        assert!(turn(stack.get_mut(text)));
        stack.frame(0.0, SIZE, EPX, &platform(), &assets);
        stack.get(text).scroll_of(doc)
    };
    assert_eq!(turned(&|page| page.scroll_sideways(at, -1.0)), PointEpx { x: notch, y: Epx::ZERO });
    assert_eq!(turned(&|page| page.scroll_by_wheel(at, -1.0, Mods::SHIFT)), PointEpx { x: notch * 2.0, y: Epx::ZERO });
    assert_eq!(turned(&|page| page.scroll_by_wheel(at, -1.0, Mods::NONE)), PointEpx { x: notch * 2.0, y: notch });
}

/// A drop-down of forty rows over a page that scrolls.
fn long_drop_down() -> String {
    let rows: String = (0..40).map(|at| format!("Radio row{at} text=\"Row {at}\"\n")).collect();
    format!("View page {{\n Scroll all allow=vertical {{\n Column {{\n DropDown rows value=row0, halign=left, on:change=RowPicked {{\n{rows}}}\n Panel tall width=200, height=900\n }} }} }}\n")
}

/// While the list of a drop-down is open, the wheel over it scrolls it, and
/// the page under it stays, also with the wheel beside the list.
///
/// Red when a list longer than the window cannot be scrolled with the mouse,
/// or the page moves away under it.
#[test]
fn the_wheel_scrolls_an_open_drop_down_and_nothing_under_it() {
    let assets: UiAssets = assets();
    let mut stack: PageStack = PageStack::new();
    let id: PageId = stack.add(PageUi::new(page(&long_drop_down())));
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let at: PointEpx = PointEpx::new(20.0, 10.0);
    stack.pointer_to(id, Touch::mouse(Phase::Down, at, 1.0, Buttons::PRIMARY), EPX, &assets);
    stack.pointer_to(id, Touch::mouse(Phase::Up, at, 1.1, Buttons::NONE), EPX, &assets);
    assert!(stack.get(id).runtime.is_menu_open());
    stack.frame(0.0, SIZE, EPX, &platform(), &assets);
    let list: NodeId = stack.get(id).page.drop_downs[0].scroll;
    let mut turned = |x: f32, y: f32| -> (Epx, Epx) {
        stack.get_mut(id).wheel_in_menu(PointEpx::new(x, y), -1.0);
        stack.frame(0.0, SIZE, EPX, &platform(), &assets);
        (stack.get(id).scroll_of(list).y, stack.get(id).scroll_of(node(&stack, id, "all")).y)
    };
    assert_eq!(turned(30.0, 100.0), (Epx(48.0), Epx::ZERO), "over the list");
    assert_eq!(turned(390.0, 100.0), (Epx(48.0), Epx::ZERO), "beside it");
}
