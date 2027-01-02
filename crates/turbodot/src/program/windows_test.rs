//! A program with two windows, run with no real window.

use gogo_ui::{Epx, PointEpx};

use crate::screen::SizeEpx;
use crate::start::tests::{test_program, ui};
use crate::{ChildPageBoxId, FileOnlyPage, Host, Page, PageEvent, PlatformAsk, Program, StaysOver, WindowId, WindowName, WindowOptions, WindowsAsk};

const TOOLS: WindowName = WindowName::new("tools");
const FIRST_VIEW: SizeEpx = SizeEpx { w: Epx(800.0), h: Epx(600.0) };
const TOOLS_VIEW: SizeEpx = SizeEpx { w: Epx(500.0), h: Epx(450.0) };
const DT: f32 = 0.016;

fn tools_options() -> WindowOptions {
    WindowOptions { title: "Tools".to_string(), size: TOOLS_VIEW, stays_over: StaysOver::Opener, remembers_place: false, held_at: None }
}

/// The page of the tools window. Asked whether its window may close, it
/// keeps the size of the screen it read: a test sees what a page reads while
/// another window has the turn.
#[derive(Default)]
struct ToolsPage {
    view_read: Option<SizeEpx>,
}

impl Page<()> for ToolsPage {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}

    fn may_close(&mut self, host: &mut Host<'_, ()>) -> bool {
        self.view_read = Some(host.device.screen().view_epx);
        true
    }
}

/// A program whose first page opened the tools window, both framed once.
fn with_tools() -> (Program<()>, WindowId) {
    let mut program: Program<()> = test_program();
    program.frame(FIRST_VIEW, DT);
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools_options(), ToolsPage::default)));
    let Some(WindowsAsk::Open { id, name, options, opener }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!((name, options, opener), (TOOLS, tools_options(), WindowId::FIRST));
    frame_both(&mut program, id);
    (program, id)
}

/// One frame of the program, as a loop with two windows does it.
fn frame_both(program: &mut Program<()>, tools: WindowId) {
    program.frame(FIRST_VIEW, DT);
    program.in_window(tools, |program| program.frame_window_pages(TOOLS_VIEW, DT));
}

fn laid_out_size(program: &Program<()>) -> SizeEpx {
    let root = program.ui().layout().expect("laid out").rect(gogo_ui::NodeId::new(0));
    SizeEpx { w: root.w, h: root.h }
}

/// Red when a second window's page is laid out for the first window, or
/// comes onto the first window's back stack.
#[test]
fn a_window_has_its_own_pages_and_its_own_size() {
    let (mut program, tools) = with_tools();
    assert_eq!(program.window_count(), 2);
    assert_eq!(program.window_named(&TOOLS), Some(tools));
    assert_eq!((program.depth(), laid_out_size(&program)), (1, FIRST_VIEW), "the first window is as it was");
    assert!(program.page::<ToolsPage>().is_none(), "the page on screen in the first window is its own");
    let in_tools = program.in_window(tools, |program| (program.depth(), laid_out_size(program), program.page::<ToolsPage>().is_some()));
    assert_eq!(in_tools, Some((1, TOOLS_VIEW, true)));
    assert_eq!(program.window_in_turn(), WindowId::FIRST, "the turn goes back");
}

/// Red when a second ask makes a second page or a second window.
#[test]
fn showing_an_open_window_again_brings_it_to_the_front() {
    let (mut program, tools) = with_tools();
    let pages_before: usize = program.live_page_count();
    program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools_options(), ToolsPage::default));
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::BringToFront { id: tools }));
    assert_eq!((program.window_count(), program.live_page_count()), (2, pages_before));
}

/// A page called while another window has the turn reads its own window,
/// and what it asks of `Nav` happens in its own window.
///
/// Red when a page's host follows the turn and not the page.
#[test]
fn a_pages_calls_mean_its_own_window() {
    let (mut program, tools) = with_tools();
    assert_eq!(program.window_in_turn(), WindowId::FIRST);
    assert!(program.may_close_window(tools));
    assert_eq!(program.in_window(tools, |program| program.page::<ToolsPage>().expect("its page").view_read), Some(Some(TOOLS_VIEW)));
    // Opened from the first window's turn, by the tools window's page.
    assert!(program.with_page::<ToolsPage>(|_, host| host.nav.go(FileOnlyPage::new(&ui::loop_test_page::PAGE))));
    assert_eq!(program.depth(), 1, "nothing opened in the first window");
    assert_eq!(program.in_window(tools, |program| program.depth()), Some(2));
    // Its ask to close a window is about its own.
    program.with_page::<ToolsPage>(|_, host| host.platform.close_window());
    assert_eq!(program.take_platform_ask_of_window(), Some((PlatformAsk::CloseWindow, tools)));
    program.with_page::<FileOnlyPage>(|_, host| host.platform.close_window());
    assert_eq!(program.take_platform_ask_of_window(), Some((PlatformAsk::CloseWindow, WindowId::FIRST)));
}

/// Red when a touch in one window reaches a page of the other.
#[test]
fn a_touch_goes_to_the_window_it_is_in() {
    let (mut program, tools) = with_tools();
    let field = ui::loop_test_page::NAMES.field;
    let focused = |program: &Program<()>| program.ui().input.focused();
    program.in_window(tools, |program| program.tap(field, 1.0));
    frame_both(&mut program, tools);
    assert_eq!(program.in_window(tools, |program| focused(program)), Some(Some(field)));
    assert_eq!(focused(&program), None, "the first window's field was not touched");
    // The mouse of each window is its own.
    program.in_window(tools, |program| program.hover(PointEpx { x: Epx(10.0), y: Epx(20.0) }));
    assert!(program.with_page::<FileOnlyPage>(|_, host| assert_eq!(host.device.mouse_at(), None)));
    assert!(program.with_page::<ToolsPage>(|_, host| assert_eq!(host.device.mouse_at(), Some(PointEpx { x: Epx(10.0), y: Epx(20.0) }))));
}

/// Back on a window's first page closes that window, and its pages are freed.
///
/// Red when back there does nothing, or when the window's pages stay alive.
#[test]
fn back_on_a_windows_first_page_closes_the_window() {
    let (mut program, tools) = with_tools();
    let pages_with_tools: usize = program.live_page_count();
    assert_eq!(program.in_window(tools, |program| program.back()), Some(true));
    assert_eq!(program.window_count(), 2, "open until the loop takes the ask");
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: tools }));
    assert_eq!((program.window_count(), program.live_page_count()), (1, pages_with_tools - 1));
    assert_eq!((program.window_named(&TOOLS), program.in_window(tools, |_| ())), (None, None));
    // The first window goes on as before, and the name opens a new window.
    program.frame(FIRST_VIEW, DT);
    assert_eq!((program.depth(), laid_out_size(&program)), (1, FIRST_VIEW));
    program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools_options(), ToolsPage::default));
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::Open { id, .. }) if id != tools));
}

/// Where the host shows one window alone, the page opens over the page that
/// asked.
///
/// Red when a press on "Settings" shows nothing on a PC with no GPU.
#[test]
fn a_host_with_one_window_shows_the_page_in_it() {
    let mut program: Program<()> = test_program();
    program.frame(FIRST_VIEW, DT);
    program.set_shows_one_window(true);
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools_options(), ToolsPage::default)));
    assert_eq!((program.take_windows_ask(), program.window_count(), program.depth()), (None, 1, 2));
    assert!(program.page::<ToolsPage>().is_some(), "over the page that asked");
}

/// A page that stands in for a window, where the host shows one alone, shows
/// once, and closing "its window" is a step back from it: by its own ask
/// (a title bar's close button) and by the window's name.
///
/// Red when a second press on "Settings" opens Settings twice, or the close
/// button of Settings asks the host to close the program's one window.
#[test]
fn a_page_that_stands_in_for_a_window_closes_by_a_step_back() {
    let mut program: Program<()> = test_program();
    program.frame(FIRST_VIEW, DT);
    program.set_shows_one_window(true);
    let show = |program: &mut Program<()>| assert!(program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools_options(), ToolsPage::default)));
    show(&mut program);
    show(&mut program);
    assert_eq!(program.depth(), 2, "the second ask makes no second page");

    assert!(program.with_page::<ToolsPage>(|_, host| host.platform.ask_to_close_window()));
    assert_eq!((program.take_platform_ask_of_window(), program.depth()), (None, 1), "a step back, and no ask for the host");
    assert!(program.page::<ToolsPage>().is_none());

    show(&mut program);
    assert_eq!(program.depth(), 2, "it opens again after it closed");
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.nav.close_window(&TOOLS)));
    assert_eq!(program.depth(), 1, "closed by the window's name");

    // A page it goes on to closes with it: both stand in for the window.
    show(&mut program);
    assert!(program.with_page::<ToolsPage>(|_, host| host.nav.go(crate::start::tests::HasTitleBar)));
    assert_eq!(program.depth(), 3);
    assert!(program.with_page::<crate::start::tests::HasTitleBar>(|_, host| host.platform.ask_to_close_window()));
    assert_eq!((program.take_platform_ask_of_window(), program.depth()), (None, 1), "both pages left");

    // The first window's own ask is still the host's.
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.platform.ask_to_close_window()));
    assert_eq!(program.take_platform_ask_of_window(), Some((crate::PlatformAsk::AskToCloseWindow, WindowId::FIRST)));
}

/// A field that code gives the keyboard in one window leaves the field of
/// another window its caret: each window has a keyboard focus of its own. Code
/// that takes the keyboard from all controls (`Host::unfocus`) does so in its own
/// window.
///
/// Red when a find bar opened in one window takes the caret out of a field
/// of the other window.
#[test]
fn a_field_focused_in_one_window_keeps_the_other_windows() {
    const NAMES: ui::loop_test_page::Names = ui::loop_test_page::NAMES;
    let (mut program, tools) = with_tools();
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.focus(NAMES.field)));
    program.in_window(tools, |program| assert!(program.with_page::<ToolsPage>(|_, host| host.focus(NAMES.second_field))));
    frame_both(&mut program, tools);
    assert_eq!(program.ui().input.focused(), Some(NAMES.field), "the first window's field keeps the keyboard");
    assert_eq!(program.in_window(tools, |program| program.ui().input.focused()), Some(Some(NAMES.second_field)));
    assert!(program.with_page::<FileOnlyPage>(|_, host| host.unfocus()));
    assert_eq!((program.ui().input.focused(), program.in_window(tools, |program| program.ui().input.focused())), (None, Some(Some(NAMES.second_field))), "the first window's lets go");
}

/// Red when a page asks to close a window by its name and nothing happens.
#[test]
fn a_page_closes_a_window_by_its_name() {
    let (mut program, tools) = with_tools();
    program.with_page::<FileOnlyPage>(|_, host| host.nav.close_window(&TOOLS));
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: tools }));
    assert_eq!(program.window_count(), 1);
}

/// A page with a box of pages. One that `takes` moves a page into its box as
/// it is loaded, and shows it.
#[derive(Default)]
struct BoxPage {
    takes: Option<(ChildPageBoxId, &'static str)>,
}

impl Page<()> for BoxPage {
    const PAGE: &'static crate::BuiltPage = &ui::box_test_page::PAGE;
    type Handler = ui::box_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        if let Some((from, key)) = self.takes {
            host.nav.move_child_page_here(ui::box_test_page::NAMES.content, from, key);
            // Kept already: this makes none.
            host.nav.show_child_page(ui::box_test_page::NAMES.content, key, CountingPage::default);
        }
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A page shown in a box, which counts what it hears.
#[derive(Default)]
struct CountingPage {
    shows: u32,
    covers: u32,
    lefts: std::rc::Rc<std::cell::Cell<u32>>,
    view_read: Option<SizeEpx>,
}

impl Page<()> for CountingPage {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn show(&mut self, host: &mut Host<'_, ()>) {
        self.shows += 1;
        self.view_read = Some(host.device.screen().view_epx);
    }

    fn covered(&mut self, _host: &mut Host<'_, ()>) {
        self.covers += 1;
    }

    fn left(&mut self, _host: &mut Host<'_, ()>) {
        self.lefts.set(self.lefts.get() + 1);
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}
}

/// A page moves from a box in the first window into a box in a second one,
/// and back: the same struct with the text code wrote into it, laid out for
/// the window it is in, and it reads that window's screen. It hears `covered`
/// and `show` once a move, and never `left`.
///
/// Needed for a tab torn out into a window of its own
/// (docs/todo-windows.md/WN19): what the tab shows is not made again.
///
/// Red when the page is made again, stays in its first window, or is laid
/// out for the window it left.
#[test]
fn a_child_page_moves_alive_into_a_box_of_another_window() {
    const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
    const WORDS: gogo_ui::NodeId = ui::loop_test_page::NAMES.words;
    let lefts: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::default();
    let mut program: Program<()> = Program::new(&ui::BUILT, (), BoxPage::default()).expect("the test page can be shown");
    program.frame(FIRST_VIEW, DT);
    let counted: std::rc::Rc<std::cell::Cell<u32>> = lefts.clone();
    assert!(program.with_page::<BoxPage>(move |_, host| host.nav.show_child_page(BOX.content, "a", move || CountingPage { lefts: counted, ..CountingPage::default() })));
    program.frame(FIRST_VIEW, DT);
    assert!(program.with_child_page(BOX.content, |_: &mut CountingPage, host| host.ui.set_text(WORDS, "Kept")));
    program.frame(FIRST_VIEW, DT);
    let heard = |program: &Program<()>| program.child_page::<CountingPage>(BOX.content).map(|page| (page.shows, page.covers, page.view_read));
    assert_eq!(heard(&program), Some((1, 0, Some(FIRST_VIEW))));
    let width_in_first: Epx = program.child_page_ui(BOX.content).expect("the page in the box").layout().expect("laid out").rect(gogo_ui::NodeId::new(0)).w;
    assert_eq!(width_in_first, FIRST_VIEW.w);

    // Out into a second window.
    let mut from: Option<ChildPageBoxId> = None;
    assert!(program.with_page::<BoxPage>(|_, host| from = Some(host.child_page_box_id(BOX.content))));
    let from: ChildPageBoxId = from.expect("the box's id");
    assert!(program.with_page::<BoxPage>(move |_, host| host.nav.show_window(TOOLS, tools_options(), move || BoxPage { takes: Some((from, "a")) })));
    let Some(WindowsAsk::Open { id: tools, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frame_both(&mut program, tools);
    frame_both(&mut program, tools);
    assert!(program.child_page::<CountingPage>(BOX.content).is_none(), "the box it left shows nothing");
    let in_tools = program.in_window(tools, |program| {
        let ui = program.child_page_ui(BOX.content).expect("the page in the second window's box");
        (heard(program), ui.text_of(WORDS).map(str::to_string), ui.layout().expect("laid out").rect(gogo_ui::NodeId::new(0)).w)
    });
    assert_eq!(in_tools, Some((Some((2, 1, Some(TOOLS_VIEW))), Some("Kept".to_string()), TOOLS_VIEW.w)), "the same page, with its text, in the second window's size");
    assert_eq!(lefts.get(), 0, "the page never left");

    // A touch in the second window reaches it: its field takes the keyboard.
    let field: PointEpx = program.in_window(tools, |program| program.child_page_ui(BOX.content).expect("the moved page").layout().expect("laid out").rect(ui::loop_test_page::NAMES.field).center()).expect("the window is open");
    program.in_window(tools, |program| {
        program.touch(gogo_ui::Phase::Down, field, 1.0);
        program.touch(gogo_ui::Phase::Up, field, 1.05);
        program.frame_window_pages(TOOLS_VIEW, DT);
    });
    assert_eq!(program.in_window(tools, |program| program.child_page_ui(BOX.content).expect("the moved page").input.focused()), Some(Some(ui::loop_test_page::NAMES.field)));

    // And back into the first window's box, from the second window's.
    let mut back_from: Option<ChildPageBoxId> = None;
    program.in_window(tools, |program| assert!(program.with_page::<BoxPage>(|_, host| back_from = Some(host.child_page_box_id(BOX.content)))));
    let back_from: ChildPageBoxId = back_from.expect("the box's id");
    // Under another key there: the two boxes may call one thing by two keys.
    assert!(program.with_page::<BoxPage>(move |_, host| host.nav.move_child_page_here_as(BOX.content, back_from, "a", "b")));
    frame_both(&mut program, tools);
    assert!(program.child_page::<CountingPage>(BOX.content).is_none(), "kept in the first box, and not shown before the box is asked");
    assert_eq!(program.in_window(tools, |program| program.child_page::<CountingPage>(BOX.content).is_some()), Some(false));
    // Shown by its new key, it is the page that moved: none is made.
    assert!(program.with_page::<BoxPage>(move |_, host| host.nav.show_child_page(BOX.content, "b", CountingPage::default)));
    frame_both(&mut program, tools);
    frame_both(&mut program, tools);
    assert_eq!(heard(&program), Some((3, 2, Some(FIRST_VIEW))));
    assert_eq!(program.child_page_ui(BOX.content).expect("back in the first box").text_of(WORDS), Some("Kept"));
    assert_eq!(program.child_page_ui(BOX.content).expect("back in the first box").input.focused(), None, "its field let go of the keyboard as it moved");
    assert_eq!(program.in_window(tools, |program| program.child_page::<CountingPage>(BOX.content).is_some()), Some(false));

    // A page reaches the page with the box in each window.
    let mut reached: usize = 0;
    assert!(program.with_child_page(BOX.content, |_: &mut CountingPage, host| reached = host.with_every_page(|_: &mut BoxPage, _| ())));
    assert_eq!(reached, 2);

    // The second window closes: the page is not one of its pages any more.
    program.close_window(tools);
    program.frame(FIRST_VIEW, DT);
    assert_eq!((lefts.get(), heard(&program).map(|(shows, ..)| shows)), (0, Some(3)));
}

/// A page that keeps the phase of each press its Surface hears.
#[derive(Default)]
struct HearsPresses {
    phases: Vec<gogo_ui::Phase>,
}

impl Page<()> for HearsPresses {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        if let gogo_ui::EventKind::Pointer(phase, _) = event.kind {
            self.phases.push(phase);
        }
    }
}

/// What the mouse holds is let go when the system takes the pointer
/// (`Program::cancel_mouse_press`): the page that took the press hears a
/// cancel, and the lift that comes after it reaches nothing.
///
/// Needed for a window that opens under the pointer and follows it
/// (`WindowOptions::held_at`): the lift of the button goes to the system,
/// and the window the pointer came from must not wait for it.
///
/// Red when the press is still held after the cancel.
#[test]
fn a_mouse_press_that_is_cancelled_is_over() {
    use gogo_ui::{Buttons, Phase, Touch};
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HearsPresses::default()).expect("the test page can be shown");
    program.frame(FIRST_VIEW, DT);
    let at: PointEpx = program.ui().layout().expect("laid out").rect(ui::loop_test_page::NAMES.grid).center();
    program.pointer(Touch::mouse(Phase::Down, at, 1.0, Buttons::PRIMARY));
    program.cancel_mouse_press();
    program.pointer(Touch::mouse(Phase::Up, at, 1.05, Buttons::NONE));
    program.frame(FIRST_VIEW, DT);
    assert_eq!(program.page::<HearsPresses>().expect("the page").phases, [Phase::Down, Phase::Cancel]);
}

/// A page that writes down each window dropped on its own, and closes it.
#[derive(Default)]
struct HearsDrops {
    drops: Vec<(WindowName, PointEpx)>,
    /// Each call of `window_held_here`.
    held: Vec<(WindowName, Option<PointEpx>)>,
}

impl Page<()> for HearsDrops {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn window_dropped_here(&mut self, host: &mut Host<'_, ()>, window: &WindowName, at: PointEpx) {
        self.drops.push((window.clone(), at));
        host.nav.close_window(window);
    }

    /// A drop lands in the left half of the page.
    fn window_held_here(&mut self, _host: &mut Host<'_, ()>, window: &WindowName, at: Option<PointEpx>) -> bool {
        self.held.push((window.clone(), at));
        at.is_some_and(|at| at.x.0 < 100.0)
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}
}

/// A window let go over another one is told to the pages of the window
/// under it, with its name and where the pointer is there, and what they
/// ask then is carried out. The pages of the window let go hear nothing.
///
/// Needed for a tab's window dropped on another window's strip of tabs
/// (`Page::window_dropped_here`).
///
/// Red when a window dropped on a strip of tabs stays a window.
#[test]
fn a_window_let_go_over_another_is_told_to_the_pages_under_it() {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HearsDrops::default()).expect("the test page can be shown");
    program.frame(FIRST_VIEW, DT);
    assert!(program.with_page::<HearsDrops>(|_, host| host.nav.show_window(TOOLS, tools_options(), HearsDrops::default)));
    let Some(WindowsAsk::Open { id: tools, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frame_both(&mut program, tools);
    let at: PointEpx = PointEpx::new(30.0, 12.0);
    let heard_in_tools: Option<usize> = program.in_window(tools, |program| {
        program.window_dropped_here(tools, at);
        program.page::<HearsDrops>().expect("the tools window's page").drops.len()
    });
    assert_eq!(heard_in_tools, Some(0), "a window is not dropped on itself");
    program.window_dropped_here(tools, at);
    assert_eq!(program.page::<HearsDrops>().expect("the page").drops, [(TOOLS, at)]);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: tools }), "what the page asked is carried out");
}

/// A window the pointer holds over another one is told to the pages of the
/// window under it, with where the pointer is, and the program hands back
/// whether one of them takes a drop there. The pages of the held window
/// hear nothing.
///
/// Needed for the mark a strip of tabs shows under a tab's window that is
/// held over it (`Page::window_held_here`).
///
/// Red when a window held over a strip that takes it shows no mark there
/// and stays solid.
#[test]
fn a_window_held_over_another_is_told_to_the_pages_under_it() {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HearsDrops::default()).expect("the test page can be shown");
    program.frame(FIRST_VIEW, DT);
    assert!(program.with_page::<HearsDrops>(|_, host| host.nav.show_window(TOOLS, tools_options(), HearsDrops::default)));
    let Some(WindowsAsk::Open { id: tools, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frame_both(&mut program, tools);
    let (lands, beside): (PointEpx, PointEpx) = (PointEpx::new(30.0, 12.0), PointEpx::new(300.0, 12.0));
    let in_tools: Option<(bool, usize)> = program.in_window(tools, |program| (program.window_held_here(tools, Some(lands)), program.page::<HearsDrops>().expect("the tools window's page").held.len()));
    assert_eq!(in_tools, Some((false, 0)), "a window is not held over itself");
    assert_eq!([program.window_held_here(tools, Some(lands)), program.window_held_here(tools, Some(beside)), program.window_held_here(tools, None)], [true, false, false]);
    assert_eq!(program.page::<HearsDrops>().expect("the page").held, [(TOOLS, Some(lands)), (TOOLS, Some(beside)), (TOOLS, None)]);
}
