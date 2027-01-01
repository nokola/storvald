//! A program with live code, with no window and no Rinko: each test has two
//! versions of a page, and puts the second in the first one's place between two
//! frames, as Rinko does.

mod asks;
mod hooks;
mod new_nodes;
mod projects_program;

use std::any::type_name;
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;

use gogo_ui::page::StaticPage;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, CommandSurface, Draw, Epx, EventKind, GpuSurface, HandlerName, Phase, PointEpx, RectEpx, SizeEpx, SurfaceCommands, SurfacesOf};
use rinko_player::Applied;

use super::app::set_functions;
use super::code_state::{let_code_run, let_panics_go_on, take_panic};
use super::page_calls::{live_program, same_bytes};
use super::values::with_held_values;
use super::*;
use crate::page::{PageAround, plain_around};
use crate::pages::{PageId, PageUi};
use crate::start::tests::ui;
use crate::{AppHost, BuiltPage, Host, Page, PageEvent, PageKind};
use ui::loop_test_page::{NAMES, PAGE};

/// The project's state.
struct AppState {
    presses: u32,
    /// How often a state was dropped.
    drops: Rc<Cell<u32>>,
}

impl App for AppState {}

impl Drop for AppState {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 1);
    }
}

/// One version of a page's code. A test writes what differs.
trait Code: Sized + 'static {
    const FILE: &'static BuiltPage = &PAGE;
    const KIND: PageKind = PageKind::Fullscreen;
    type Handler: HandlerName + SurfacesOf<GamePage<Self>, AppState> + 'static;
    fn loaded(_caught: &mut u32, _host: &mut Host<'_, AppState>) {}
    fn show(_caught: &mut u32, _host: &mut Host<'_, AppState>) {}
    fn covered(_host: &mut Host<'_, AppState>) {}
    fn frame(_host: &mut Host<'_, AppState>) {}
    fn handle(_caught: &mut u32, _host: &mut Host<'_, AppState>, _handler: Self::Handler) {}
    fn draw_surface(_out: &mut SurfaceCommands<'_>) {}
}

/// The project's page. Every version of its code has the same struct.
struct GamePage<C: Code> {
    caught: u32,
    _code: PhantomData<C>,
}

impl<C: Code> GamePage<C> {
    const NEW: GamePage<C> = GamePage { caught: 3, _code: PhantomData };
}

impl<C: Code> Page<AppState> for GamePage<C> {
    const PAGE: &'static BuiltPage = C::FILE;
    const KIND: PageKind = C::KIND;
    type Handler = C::Handler;

    fn loaded(&mut self, host: &mut Host<'_, AppState>) {
        C::loaded(&mut self.caught, host);
    }
    fn show(&mut self, host: &mut Host<'_, AppState>) {
        C::show(&mut self.caught, host);
    }
    fn covered(&mut self, host: &mut Host<'_, AppState>) {
        C::covered(host);
    }
    fn frame(&mut self, host: &mut Host<'_, AppState>, _dt_sec: f32) {
        C::frame(host);
    }
    fn handle(&mut self, host: &mut Host<'_, AppState>, event: PageEvent<'_, C::Handler>) {
        // A finger's lift is an event of its own.
        if !matches!(event.kind, EventKind::Pointer(Phase::Up, _)) {
            C::handle(&mut self.caught, host, event.handler);
        }
    }
    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        C::draw_surface(out);
    }
}

/// `Handler` as the first build of a project has it.
#[derive(Clone)]
struct Pressed;

impl HandlerName for Pressed {
    fn from_name(name: &str) -> Option<Pressed> {
        (name == "GridPressed").then_some(Pressed)
    }
}

/// `Handler` with a variant more, which makes it larger: a table of the small
/// one's has no room for these.
#[derive(Clone)]
enum PressedOrTyped {
    Pressed,
    Typed([u64; 4]),
}

impl HandlerName for PressedOrTyped {
    fn from_name(name: &str) -> Option<PressedOrTyped> {
        match name {
            "GridPressed" => Some(PressedOrTyped::Pressed),
            "GridKey" => Some(PressedOrTyped::Typed([7; 4])),
            _ => None,
        }
    }
}

/// The page's file has no `Surface draw=gpu`.
impl<P, A> SurfacesOf<P, A> for Pressed {
    fn has_changed(_page: &mut P, _app: &A, _surface: GpuSurface) -> bool {
        false
    }
}

impl<P, A> SurfacesOf<P, A> for PressedOrTyped {
    fn has_changed(_page: &mut P, _app: &A, _surface: GpuSurface) -> bool {
        false
    }
}

const SIZE: SizeEpx = SizeEpx::new(480.0, 800.0);

/// A running program on a page with the code `C`, as `start_live` has it, and
/// the count of its dropped states.
fn started<C: Code>() -> (Program<LiveApp>, Rc<Cell<u32>>) {
    let drops: Rc<Cell<u32>> = Rc::default();
    let program: Program<AppState> = Program::new(&ui::BUILT, AppState { presses: 0, drops: drops.clone() }, GamePage::<C>::NEW).expect("the test page can be shown");
    set_functions(Some(AppFunctions::of::<AppState>()));
    let_code_run();
    let mut program: Program<LiveApp> = live_program(program);
    frame(&mut program);
    frame(&mut program);
    (program, drops)
}

/// What the loop does: news first, then a frame. Returns whether anything
/// still moves.
fn frame(program: &mut Program<LiveApp>) -> bool {
    if let Some(panic) = take_panic() {
        program.show_panic(&panic);
    }
    program.frame(SIZE, 0.016)
}

/// The program as the project's own code has it.
fn as_the_projects(program: &mut Program<LiveApp>) -> &mut Program<AppState> {
    // SAFETY: one `Program` for two states, and the state is an `AppState`.
    unsafe { same_bytes(program) }
}

fn press_the_grid(program: &mut Program<LiveApp>) {
    let at: PointEpx = program.ui().layout().expect("laid out").rect(NAMES.grid).center();
    program.touch(Phase::Down, at, 1.0);
    program.touch(Phase::Up, at, 1.05);
}

fn words(program: &Program<LiveApp>) -> &str {
    program.ui().text_of(NAMES.words).unwrap_or_default()
}

/// The words of the box a panic shows, title first. `None`: it does not show.
fn panic_words(program: &Program<LiveApp>) -> Option<Vec<String>> {
    let box_ui: &PageUi = program.stack.get(program.panic_layer()?);
    (!box_ui.draws.is_empty()).then(|| ["where", "says", "calls", "next"].map(|label| box_ui.text_of(box_ui.node(label)).unwrap_or_default().to_string()).to_vec())
}

const NEW_CODE: Applied = Applied { has_new_code: true, shall_quit: false };

/// `values::take_change`, for a program without hooks.
fn take_change(program: &mut Program<LiveApp>, apply: impl FnOnce() -> Applied) -> bool {
    super::values::take_change(program, &mut LiveHooks::none(), apply).shall_quit
}

/// While a change goes in: the pages of type `Old` have the code of `New` from
/// here on.
///
/// Rinko does it by writing over the functions themselves, so what the program
/// took from them before stays right.
fn write_code_over<Old: 'static, New: Page<AppState>>() {
    // SAFETY: a function that returns a box of a page, for two states.
    let new_code: PageAround<LiveApp> = unsafe { same_bytes::<PageAround<AppState>, _>(plain_around::<AppState, New>) };
    with_held_values(|values| {
        for value in values.iter_mut().filter(|value| value.type_name == type_name::<Old>()) {
            let Place::Page { around, .. } = &mut value.place else { panic!("`{}` is no page", value.type_name) };
            *around = new_code;
        }
    });
}

/// Every page that runs `Old` runs `New` from here on, with what it caught.
fn swap_code<Old: Code, New: Code>(program: &mut Program<LiveApp>) {
    take_change(program, || {
        write_code_over::<GamePage<Old>, GamePage<New>>();
        // SAFETY: the type of that name.
        let has_all: bool = unsafe { convert(type_name::<GamePage<Old>>(), |old: GamePage<Old>| GamePage::<New> { caught: old.caught, _code: PhantomData }) };
        assert!(has_all);
        NEW_CODE
    });
}

/// A press counts in the state, and says so in this version's words.
struct SaysPresses<const VERSION: u32>;

impl Code for SaysPresses<1> {
    type Handler = Pressed;
    fn handle(_caught: &mut u32, host: &mut Host<'_, AppState>, _handler: Pressed) {
        host.app.presses += 1;
        host.ui.set_text(NAMES.words, &format!("{} presses", host.app.presses));
    }
}

impl Code for SaysPresses<2> {
    type Handler = PressedOrTyped;
    fn handle(caught: &mut u32, host: &mut Host<'_, AppState>, handler: PressedOrTyped) {
        match handler {
            PressedOrTyped::Pressed => {
                host.app.presses += 1;
                host.ui.set_text(NAMES.words, &format!("Pressed {} times, caught {caught}", host.app.presses));
            }
            PressedOrTyped::Typed(value) => host.ui.set_text(NAMES.words, &format!("Typed {value:?}")),
        }
    }
}

/// New code runs at the next press, a handler the first build did not have
/// among it, and the state goes on from where it was.
#[test]
fn a_change_between_two_frames_runs_the_new_code_on_the_old_state() {
    let (mut program, _) = started::<SaysPresses<1>>();
    press_the_grid(&mut program);
    assert_eq!(words(&program), "1 presses");

    swap_code::<SaysPresses<1>, SaysPresses<2>>(&mut program);
    frame(&mut program);
    press_the_grid(&mut program);
    assert_eq!(words(&program), "Pressed 2 times, caught 3");
    program.key(gogo_ui::Key::Char('a'), gogo_ui::Mods::NONE);
    assert_eq!(words(&program), "Typed [7, 7, 7, 7]", "the press gave the grid the keyboard");
}

/// The page's values never change: only what the code makes of them.
struct ShowsCaught<const VERSION: u32>;

const BLUE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF);
const RED: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);

fn square(color: Color_Straight_Srgb_4xU8_RGBA) -> Draw {
    Draw::Quad { rect: RectEpx::new(0.0, 0.0, 10.0, 10.0), color, corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }
}

impl Code for ShowsCaught<1> {
    type Handler = Pressed;
    fn show(caught: &mut u32, host: &mut Host<'_, AppState>) {
        host.ui.set_text(NAMES.words, &format!("Caught {caught}"));
    }
    fn draw_surface(out: &mut SurfaceCommands<'_>) {
        out.draw(square(BLUE));
    }
}

impl Code for ShowsCaught<2> {
    type Handler = Pressed;
    fn show(caught: &mut u32, host: &mut Host<'_, AppState>) {
        host.ui.set_text(NAMES.words, &format!("{caught} caught"));
    }
    fn covered(host: &mut Host<'_, AppState>) {
        let words: String = format!("{} and covered", host.ui.text_of(NAMES.words).unwrap_or_default());
        host.ui.set_text(NAMES.words, &words);
    }
    fn draw_surface(out: &mut SurfaceCommands<'_>) {
        out.draw(square(RED));
    }
}

fn grid_color(ui: &PageUi) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    match ui.page.surface_commands(NAMES.grid) {
        [Draw::Quad { color, .. }] => Some(*color),
        _ => None,
    }
}

/// A page that stands still, whose values are the same as before, shows what
/// the new code makes of them: its texts, and the draw commands gogo keeps.
///
/// Red without `make_everything_again`: nothing on the page changed, so the
/// frame after the change has nothing to do.
#[test]
fn a_page_whose_values_stay_shows_what_the_new_code_makes_of_them() {
    let (mut program, _) = started::<ShowsCaught<1>>();
    while frame(&mut program) {}
    let layouts: u32 = program.ui().layouts;
    frame(&mut program);
    assert_eq!(program.ui().layouts, layouts, "the page stands still");
    assert_eq!((words(&program), grid_color(program.ui())), ("Caught 3", Some(BLUE)));

    swap_code::<ShowsCaught<1>, ShowsCaught<2>>(&mut program);
    frame(&mut program);
    assert_eq!((words(&program), grid_color(program.ui())), ("3 caught", Some(RED)));
    assert!(program.ui().layouts > layouts, "laid out again");
}

/// A see-through page to open over another one.
struct Dialog;

impl Code for Dialog {
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;
}

/// A page that shows under a dialog is made again too, and stays covered.
#[test]
fn a_page_under_a_dialog_is_made_again_and_stays_covered() {
    let (mut program, _) = started::<ShowsCaught<1>>();
    let under: PageId = program.top();
    as_the_projects(&mut program).go(GamePage::<Dialog>::NEW);
    frame(&mut program);

    swap_code::<ShowsCaught<1>, ShowsCaught<2>>(&mut program);
    frame(&mut program);
    let ui = program.stack.get(under);
    assert_eq!((ui.text_of(NAMES.words), grid_color(ui)), (Some("3 caught and covered"), Some(RED)));
}

/// A press that panics, and its fix.
struct Panics<const VERSION: u32>;

impl Code for Panics<1> {
    type Handler = Pressed;
    fn frame(host: &mut Host<'_, AppState>) {
        host.app.presses += 100;
    }
    fn handle(_caught: &mut u32, host: &mut Host<'_, AppState>, _handler: Pressed) {
        host.ui.set_text(NAMES.words, "Half done");
        panic!("no star number {}", host.app.presses);
    }
    fn draw_surface(out: &mut SurfaceCommands<'_>) {
        out.draw(square(BLUE));
    }
}

impl Code for Panics<2> {
    type Handler = Pressed;
    fn show(_caught: &mut u32, host: &mut Host<'_, AppState>) {
        host.ui.set_text(NAMES.words, "Shown");
    }
    fn handle(_caught: &mut u32, host: &mut Host<'_, AppState>, _handler: Pressed) {
        host.ui.set_text(NAMES.words, &format!("{} so far", host.app.presses));
    }
}

/// A panic says what happened in a box over the page. The page stays, none of
/// its code is called, the window closes when asked. The next change goes on.
#[test]
fn a_panic_stops_the_code_and_the_next_change_goes_on() {
    let (mut program, _) = started::<Panics<1>>();
    assert_eq!(panic_words(&program), None);
    press_the_grid(&mut program);
    assert!(is_code_stopped());
    frame(&mut program);
    let words_shown: Vec<String> = panic_words(&program).expect("the box shows");
    assert_eq!(words_shown, ["Your code panicked", "no star number 200", "", "Save a fix, and the program goes on."]);

    let ui = program.ui_mut();
    ui.runtime.surface_changed(&mut ui.page, NAMES.grid);
    press_the_grid(&mut program);
    frame(&mut program);
    frame(&mut program);
    assert_eq!((words(&program), grid_color(program.ui())), ("Half done", Some(BLUE)), "the picture stays");
    assert!(program.back() && program.depth() == 1, "the page stays at a back request");
    assert!(program.may_close());

    swap_code::<Panics<1>, Panics<2>>(&mut program);
    frame(&mut program);
    assert_eq!((words(&program), panic_words(&program)), ("Shown", None));
    press_the_grid(&mut program);
    assert_eq!(words(&program), "200 so far", "two frames were counted, and none after the panic");
}

/// A change that could not go in leaves everything as it was: the handlers are
/// known again, and code that stopped stays stopped.
#[test]
fn a_change_that_did_not_go_in_changes_nothing() {
    let refused = || Applied { has_new_code: false, shall_quit: true };
    let (mut program, _) = started::<SaysPresses<1>>();
    assert!(take_change(&mut program, refused), "the ask to end comes through");
    frame(&mut program);
    press_the_grid(&mut program);
    assert_eq!(words(&program), "1 presses");

    let (mut program, _) = started::<Panics<1>>();
    press_the_grid(&mut program);
    take_change(&mut program, refused);
    frame(&mut program);
    assert!(is_code_stopped() && panic_words(&program).is_some());
}

/// A page's `loaded` that panics at first.
struct Loads<const VERSION: u32>;

impl Code for Loads<1> {
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;
    fn loaded(_caught: &mut u32, _host: &mut Host<'_, AppState>) {
        panic!("no list");
    }
}

impl Code for Loads<2> {
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;
    fn loaded(caught: &mut u32, host: &mut Host<'_, AppState>) {
        *caught += 1;
        host.ui.set_text(NAMES.words, &format!("Loaded with {caught}"));
    }
}

/// A page whose `loaded` panicked hears it once its fix is in, and once only.
#[test]
fn a_page_hears_loaded_when_its_fix_is_in() {
    let (mut program, _) = started::<Dialog>();
    as_the_projects(&mut program).go(GamePage::<Loads<1>>::NEW);
    frame(&mut program);
    assert!(panic_words(&program).is_some());
    swap_code::<Loads<1>, Loads<2>>(&mut program);
    assert_eq!(words(&program), "Loaded with 4");
    swap_code::<Loads<2>, Loads<2>>(&mut program);
    assert_eq!(words(&program), "Loaded with 4");
}

/// A page that calls into the first page, which panics there.
struct CallsOther;

impl Code for CallsOther {
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;
    fn frame(host: &mut Host<'_, AppState>) {
        host.with_page::<GamePage<SaysPresses<1>>>(|_page, _host| panic!("in the other page"));
    }
}

/// A panic on the way through `Host::with_page` leaves both pages in their
/// places: the program draws them, and the next change reaches them.
#[test]
fn a_panic_in_a_call_into_another_page_loses_no_page() {
    let (mut program, _) = started::<SaysPresses<1>>();
    as_the_projects(&mut program).go(GamePage::<CallsOther>::NEW);
    frame(&mut program);
    assert!(is_code_stopped());
    frame(&mut program);
    assert_eq!(panic_words(&program).map(|words| words[1].clone()).as_deref(), Some("in the other page"));
    assert_eq!(program.live_page_count(), 3, "two pages and the box");

    swap_code::<CallsOther, Dialog>(&mut program);
    frame(&mut program);
    assert!(!is_code_stopped());
}

/// A state with more fields than `AppState`, as an edit makes it.
struct LargerState {
    presses: u32,
    drops: Rc<Cell<u32>>,
    names: [String; 9],
}

impl Drop for LargerState {
    fn drop(&mut self) {
        self.drops.set(self.drops.get() + 10);
    }
}

impl App for LargerState {
    fn frame(host: &mut AppHost<'_, LargerState>, _dt_sec: f32) {
        host.app.presses += host.app.names.iter().map(|name| name.len() as u32).sum::<u32>();
    }
}

/// The program drops its state once, at its end, and frees it as what it is.
#[test]
fn the_state_is_dropped_once() {
    let (program, drops) = started::<SaysPresses<1>>();
    assert_eq!(drops.get(), 0);
    drop(program);
    assert_eq!(drops.get(), 1);
}

/// What Rinko writes for a state with more fields: each one moves over.
fn larger_state(old: AppState) -> LargerState {
    // `AppState` has a `drop` here, and the old struct Rinko makes has none.
    let old: std::mem::ManuallyDrop<AppState> = std::mem::ManuallyDrop::new(old);
    // SAFETY: read once: the old state is not dropped.
    LargerState { presses: old.presses, drops: unsafe { std::ptr::read(&old.drops) }, names: std::array::from_fn(|_| "ab".to_string()) }
}

/// A page's struct as it was, and as an edit makes it.
struct CardPage {
    cards: Vec<String>,
}

struct CardPageWithLives {
    lives: [u64; 5],
    cards: Vec<String>,
}

impl Page<AppState> for CardPage {
    const PAGE: &'static BuiltPage = &PAGE;
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;

    fn handle(&mut self, _host: &mut Host<'_, AppState>, _event: PageEvent<'_, Pressed>) {}
}

impl Page<AppState> for CardPageWithLives {
    const PAGE: &'static BuiltPage = &PAGE;
    const KIND: PageKind = PageKind::Overlay;
    type Handler = Pressed;

    fn show(&mut self, host: &mut Host<'_, AppState>) {
        host.ui.set_text(NAMES.words, &format!("{} with {:?} lives", self.cards.join(" "), self.lives));
    }
    fn handle(&mut self, _host: &mut Host<'_, AppState>, _event: PageEvent<'_, Pressed>) {}
}

/// A program with a page of cards open over the first one.
fn started_with_cards() -> (Program<LiveApp>, Rc<Cell<u32>>) {
    let (mut program, drops) = started::<SaysPresses<1>>();
    press_the_grid(&mut program);
    as_the_projects(&mut program).go(CardPage { cards: ["ace", "king"].map(String::from).to_vec() });
    frame(&mut program);
    (program, drops)
}

/// The state and a page have other fields after a change: each new one takes
/// the old one's place with what that held, the old ones are freed and not
/// dropped, and the new state is dropped once. A second save, which goes in
/// with the first one, converts what that one made.
#[test]
fn a_struct_with_new_fields_keeps_what_the_old_one_held() {
    let (mut program, drops) = started_with_cards();
    take_change(&mut program, || {
        write_code_over::<CardPage, CardPageWithLives>();
        // SAFETY: the types of these names.
        unsafe {
            assert!(convert(type_name::<AppState>(), larger_state));
            assert!(convert(type_name::<CardPage>(), |old: CardPage| CardPageWithLives { lives: [3; 5], cards: old.cards }));
            assert!(convert("game::NoSuchPage", |_: ()| panic!("the program holds none")));

            assert!(convert(type_name::<AppState>(), |old: LargerState| Box::new(old)));
            assert!(convert(type_name::<AppState>(), |old: Box<LargerState>| *old));
            assert!(convert(type_name::<CardPage>(), |old: CardPageWithLives| CardPageWithLives { lives: [2; 5], ..old }));
        }
        NEW_CODE
    });
    // Rinko keeps the functions' addresses, and gives them new code.
    set_functions(Some(AppFunctions::of::<LargerState>()));
    assert_eq!((words(&program), drops.get()), ("ace king with [2, 2, 2, 2, 2] lives", 0));
    assert_eq!(program.depth(), 2, "the page is where it was");

    frame(&mut program);
    // SAFETY: what the state is now.
    let state: &LargerState = unsafe { &*std::ptr::from_ref(program.app()).cast() };
    assert_eq!(state.presses, 1 + 18, "one press before the change, and a frame of the new code");
    drop(program);
    assert_eq!(drops.get(), 10);
}

/// A value that could not be converted is gone, and no code can run without it.
/// So the picture stays, the box says to start again, and neither a later
/// change nor the program's end calls the project or drops what is no more.
#[test]
fn a_value_lost_in_a_change_stops_the_code_for_good() {
    let panics = |old: CardPage| -> CardPageWithLives { panic!("no lives for {} cards", old.cards.len()) };
    // SAFETY: the type of that name.
    let panics = || unsafe { convert(type_name::<CardPage>(), panics) };
    // SAFETY: not the type of that name, which is found before anything is read.
    let is_no_card_page = || unsafe { convert(type_name::<CardPage>(), |old: u8| old) };
    let ways: [(&dyn Fn() -> bool, &str); 2] = [(&panics, "no lives for 2 cards"), (&is_no_card_page, "could not be kept")];
    for (convert_cards, why) in ways {
        let (mut program, drops) = started_with_cards();
        take_change(&mut program, || {
            assert!(!convert_cards());
            // SAFETY: the type of that name.
            assert!(!unsafe { convert(type_name::<AppState>(), larger_state) }, "nothing is converted after it");
            NEW_CODE
        });
        frame(&mut program);
        let shown: Vec<String> = panic_words(&program).expect("the box shows");
        assert!(shown[1].contains(why), "{shown:?}");
        assert_eq!(shown[3], "What your code kept is lost. Start the program again.");
        assert_eq!(program.depth(), 2, "the picture stays");

        take_change(&mut program, || NEW_CODE);
        press_the_grid(&mut program);
        frame(&mut program);
        assert!(is_code_stopped() && program.may_close());
        drop(program);
        assert_eq!(drops.get(), 0);
    }
}

/// The same page with another file, whose compile has other nodes.
struct OtherFile;

impl Code for OtherFile {
    const FILE: &'static BuiltPage = &ui::gogo_edit_bar::PAGE;
    type Handler = Pressed;
    fn loaded(caught: &mut u32, host: &mut Host<'_, AppState>) {
        host.ui.set_text(ui::gogo_edit_bar::NAMES.cut, &format!("{caught} loaded"));
    }
}

/// The same page's file with the same nodes, compiled again.
struct SameNodes;

// SAFETY: a page is shared slices and numbers, which a copy may share.
static SAME_NODES: StaticPage = unsafe { std::ptr::read(&raw const PAGE) };

impl Code for SameNodes {
    const FILE: &'static BuiltPage = &SAME_NODES;
    type Handler = Pressed;
}

/// Rinko compiles a page's file with the project's code, and that code names
/// nodes by the numbers of that compile. So an open page shows that compile:
/// with its state when it has the nodes of before, else anew, with the
/// project's struct as it is.
#[test]
fn an_open_page_shows_the_file_its_new_code_was_made_with() {
    let (mut program, _) = started::<SaysPresses<1>>();
    program.tap(NAMES.field, 1.0);
    program.key(gogo_ui::Key::Char('x'), gogo_ui::Mods::NONE);
    press_the_grid(&mut program);

    swap_code::<SaysPresses<1>, SameNodes>(&mut program);
    frame(&mut program);
    assert_eq!((program.ui().text_of(NAMES.field), words(&program)), (Some("x"), "1 presses"));

    swap_code::<SameNodes, OtherFile>(&mut program);
    frame(&mut program);
    assert_eq!(program.ui().text_of(ui::gogo_edit_bar::NAMES.cut), Some("3 loaded"));
    assert!(program.ui().page.find("field").is_none(), "none of the nodes of before is left");
}

/// Without a window nobody would see the box: a panic ends the program, as
/// always.
#[test]
#[should_panic = "no star number"]
fn without_a_window_a_panic_goes_on_its_way() {
    let (mut program, _) = started::<Panics<1>>();
    let_panics_go_on();
    press_the_grid(&mut program);
}

/// Rinko asks for a test of the project's, which runs between two frames of the
/// window: a panic in its program fails it, and the window's code runs on.
#[test]
fn a_test_of_the_project_fails_beside_a_window_that_goes_on() {
    let (mut program, drops) = started::<SaysPresses<1>>();
    take_change(&mut program, || {
        let test = || {
            let mut other: Program<AppState> = Program::new(&ui::BUILT, AppState { presses: 0, drops: drops.clone() }, GamePage::<Panics<1>>::NEW).expect("the test page can be shown");
            other.frame(SIZE, 0.016);
            other.tap(NAMES.grid, 1.0);
        };
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(test)).is_err());
        Applied::default()
    });
    assert_eq!((drops.get(), is_code_stopped()), (1, false), "the test's state is gone, the window's is there");
    frame(&mut program);
    press_the_grid(&mut program);
    assert_eq!((words(&program), panic_words(&program)), ("1 presses", None));
}

/// A table written by hand: what each of `App`'s calls reaches.
///
/// Needed because `App`'s functions have bodies of their own: one that is in no
/// table would do nothing, and nothing would say so.
#[test]
fn every_function_of_the_state_goes_through_the_table() {
    let app: &str = include_str!("../app.rs");
    let the_trait: &str = app.split("pub trait App: Sized + 'static {").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("the trait `App`");
    let functions: Vec<&str> = the_trait.lines().filter_map(|line| line.strip_prefix("    fn ")?.split('(').next()).collect();
    assert_eq!(functions.len(), 11, "{functions:?}");
    let table: &str = include_str!("app.rs");
    for function in functions {
        assert!(table.contains(&format!("(functions.{function})(host")), "`App::{function}` is not in `impl App for LiveApp`");
    }
}

/// Red when `start` calls something once it has the `Program<LiveApp>`: Rinko
/// makes `start` anew for each project, and with it, for a panic in that call,
/// all that drops a program. That was 11,000 functions of 13,000.
#[test]
fn start_hands_the_program_on_at_once() {
    let live: &str = include_str!("../live.rs");
    for (name, hooks) in [("start", "None"), ("start_with_hooks", "Some(hooks)")] {
        let start: &str = live.split(&format!("pub fn {name}<A: App>(")).nth(1).and_then(|rest| rest.split("{\n").nth(1)?.split("\n}\n").next()).expect("it is there");
        let last: &str = start.lines().last().unwrap_or_default().trim();
        assert_eq!(last, format!("start_live(options, page_calls::live_program(program), AppFunctions::of::<A>, {hooks})"));
        assert_eq!(start.matches("live_program(").count(), 1, "`{name}`");
    }
}

thread_local! {
    static HEARD: Cell<Vec<&'static str>> = const { Cell::new(Vec::new()) };
}

fn hear(what: &'static str) {
    let mut heard: Vec<&'static str> = HEARD.take();
    heard.push(what);
    HEARD.set(heard);
}

#[test]
fn a_table_written_by_hand_hears_the_program() {
    let (mut program, _) = started::<Dialog>();
    set_functions(Some(AppFunctions {
        frame: |_host, _dt_sec| hear("frame"),
        needs_frames: |_host| {
            hear("needs_frames");
            true
        },
        paused: |_host| hear("paused"),
        resumed: |_host| panic!("not resumed"),
        quitting: |_host| hear("quitting"),
        ..AppFunctions::of::<AppState>()
    }));
    assert!(program.frame(SIZE, 0.016), "the state needs frames");
    program.paused();
    program.resumed();
    program.quitting();
    assert_eq!(HEARD.take(), ["frame", "needs_frames", "paused"], "nothing is called after the panic");
}

/// A function the state's `impl App` got in a change is called after it. It is
/// another function than the empty one of the trait, which the table had.
#[test]
fn a_function_the_state_did_not_have_is_called_after_the_change() {
    let (mut program, _) = started::<Dialog>();
    // The table after the change, as Rinko's new `AppFunctions::of` makes it.
    let of_now = || AppFunctions { focus_lost: |_host| hear("focus_lost"), ..AppFunctions::of::<AppState>() };
    set_functions(Some(AppFunctions { of_now, ..AppFunctions::of::<AppState>() }));
    program.focus_lost();
    assert_eq!(HEARD.take(), Vec::<&str>::new());
    take_change(&mut program, || NEW_CODE);
    program.focus_lost();
    assert_eq!(HEARD.take(), ["focus_lost"]);
}

/// The box says where, what and how it came there, in the project's own words: its
/// files from its folder on, its functions as its code writes them, and no other
/// ones. A long message leaves room for the page.
#[test]
fn the_box_says_where_and_what_and_is_never_long() {
    let folder: &Path = Path::new("D:\\Games\\stars");
    let call = |name: &str, line: u32| (name.to_string(), "d:\\games\\stars\\src\\game.rs".to_string(), line);
    let words = |message: &str, calls: Vec<(String, String, u32)>| {
        let panic = rinko_player::Panic { message: message.to_string(), file: "D:\\Games\\stars\\src\\game.rs".to_string(), line: 36, calls };
        panic_box::words(&panic, folder, false).map(|(_, words)| words)
    };
    let of_library = ("<turbodot@0.7.0::page::Plain<stars::GamePage, stars::Handler> as turbodot@0.7.0::page::PageObject<stars::AppState>>::handle".to_string(), String::new(), 0);
    let [where_, says, calls, _] = words("no star", vec![call("<stars::game_page::GamePage as turbodot@0.7.0::page::Page<stars::AppState>>::handle", 36), of_library.clone(), call("<stars::Sky<f32>>::fall::{closure#0}", 8), of_library, call("stars::Sky::<f32>::new", 7), ("stars program::main".to_string(), "D:\\Games\\starsky\\main.rs".to_string(), 12)]);
    assert_eq!((where_.as_str(), says.as_str()), ("Your code panicked at src/game.rs:36", "no star"));
    assert_eq!(calls.lines().collect::<Vec<&str>>(), ["in GamePage::handle, src/game.rs:36", "called from Sky::fall, src/game.rs:8", "called from Sky::new, src/game.rs:7", "called from main, D:\\Games\\starsky\\main.rs:12"]);

    let [_, says, calls, _] = words(&format!("{}\n", "é".repeat(400)).repeat(40), (0..9).map(|line| call("stars::step", line)).collect());
    assert_eq!((says.lines().count(), says.lines().next().map(|line| line.chars().count())), (13, Some(301)));
    assert_eq!((calls.lines().count(), calls.lines().next()), (6, Some("in step, src/game.rs:1")));
}

/// A program whose code panicked at a press.
pub(crate) fn program_that_panicked() -> Program<LiveApp> {
    let (mut program, _) = started::<Panics<1>>();
    press_the_grid(&mut program);
    program
}
