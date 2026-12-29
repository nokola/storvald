//! `TitleBar` and `WindowButton`: the row of a page that is its window's
//! title bar, and the buttons in it that minimize, maximize and close the
//! window. gogo knows no window: it lays the bar out as a Row, says where
//! it is (`Page::title_bar`), and each button says `activate` as a Button
//! does. The program that shows the page does the rest.

use gogo_ui::compile;
use gogo_ui::diag::Severity;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, Event, EventKind, EventList, Input, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NodeId, Page};
use gogo_ui::prop::WindowAction;
use gogo_ui::runtime::Runtime;
use gogo_ui::{KeptFrame, MOUSE_ID, PointEpx};

const DT: f32 = 1.0 / 60.0;

/// A title bar with a title and three buttons, over a text. The button that
/// maximizes holds two signs, the second one gone until the window is as
/// large as its screen. The button that closes names a handler.
const WINDOW: &str = "View v {
    Column page width=fill, height=fill {
        TitleBar bar width=fill, height=32, show_under_system_title_bar_macos_linux=true {
            Label title text=\"Notes\", width=fill
            WindowButton minimize action=minimize, width=40, height=32, text=\"-\"
            WindowButton maximize action=maximize, width=40, height=32 {
                Row signs {
                    Rectangle grow width=10, height=10, color=#ffffff
                    Rectangle back width=10, height=10, color=#ffffff, visibility=gone
                }
                when maximized grow.visibility=gone
                when maximized back.visibility=visible
            }
            WindowButton close action=close, width=40, height=32, text=\"x\", on:activate=Closed
        }
        Label body text=\"Body\"
    }
}
";

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    /// The clock of the presses, in seconds.
    t: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), t: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, DT);
        if self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), DT);
        }
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, 600.0, 400.0), &FixedAdvance, &mut self.draws, None);
    }

    /// A press and a lift of the mouse in the middle of the box named `name`.
    fn click(&mut self, name: &str) -> EventList {
        let rect: RectEpx = self.rect(name);
        let at: PointEpx = PointEpx::new(rect.x.0 + rect.w.0 / 2.0, rect.y.0 + rect.h.0 / 2.0);
        let mut events: EventList = EventList::new();
        for phase in [Phase::Down, Phase::Up] {
            self.t += 0.05;
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t: self.t, id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }
}

/// The codes of the errors `src` builds with.
fn errors(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.severity == Severity::Error).map(|diag| diag.code.clone()).collect()
}

/// A TitleBar lays what it holds out side by side, as a Row does: the title
/// takes the room the buttons leave.
///
/// Red when a TitleBar stacks its boxes, or lays them one over another.
#[test]
fn a_title_bar_lays_out_as_a_row() {
    let fx = Fx::new(WINDOW);
    let (bar, title): (RectEpx, RectEpx) = (fx.rect("bar"), fx.rect("title"));
    assert_eq!((bar.w.0, bar.h.0), (600.0, 32.0));
    assert_eq!((title.x.0, title.w.0), (0.0, 480.0), "the title has what three buttons of 40 leave");
    assert_eq!((fx.rect("minimize").x.0, fx.rect("maximize").x.0, fx.rect("close").x.0), (480.0, 520.0, 560.0));
    assert_eq!(fx.rect("body").y.0, 32.0, "the page goes on under the bar");
}

/// The page says where its title bar is, and each button what it does: the
/// two things the program that shows the page reads.
///
/// Red when the build leaves `Page::title_bar` empty, or a button's
/// `action=` is not kept as its word.
#[test]
fn the_page_says_where_its_title_bar_is_and_what_its_buttons_do() {
    let fx = Fx::new(WINDOW);
    assert_eq!(fx.page.title_bar, Some(fx.id("bar")));
    assert_eq!(fx.page.nodes[fx.id("bar")].kind, Kind::TitleBar);
    let action = |name: &str| fx.page.window_action(fx.id(name));
    assert_eq!((action("minimize"), action("maximize"), action("close")), (Some(WindowAction::Minimize), Some(WindowAction::Maximize), Some(WindowAction::Close)));
    assert_eq!(fx.page.is_title_bar_shown_under_system(), Some(true));
    assert_eq!(fx.page.window_buttons().collect::<Vec<NodeId>>(), [fx.id("minimize"), fx.id("maximize"), fx.id("close")]);
    assert_eq!(fx.page.window_action(fx.id("title")), None, "a Label does nothing to the window");
    assert_eq!(Fx::new("View v { Label only text=\"No bar\" }").page.title_bar, None);
}

/// A press on a WindowButton says `activate`, as a Button's does. Its name
/// is no handler: with no `on:activate=` the page's code hears nothing, and
/// the program does the button's action. With one, that handler is named.
///
/// Red when a WindowButton takes no press, or its name is taken for a
/// handler: a page would then need an empty arm for each button.
#[test]
fn a_press_on_a_window_button_says_activate_and_its_name_is_no_handler() {
    let mut fx = Fx::new(WINDOW);
    let events: EventList = fx.click("minimize");
    let presses: Vec<&Event> = events.iter().filter(|event| event.kind == EventKind::Activate).collect();
    assert_eq!(presses.len(), 1);
    assert_eq!(presses[0].node, fx.id("minimize"));
    assert_eq!(fx.page.handler_name(presses[0]), None, "a name alone is no handler");

    let events: EventList = fx.click("close");
    let press: &Event = events.iter().find(|event| event.kind == EventKind::Activate).expect("the close button says activate");
    assert_eq!(fx.page.handler_name(press), Some("Closed"), "its `on:activate=` is heard");
}

/// `when maximized` in a WindowButton's block shows while the program says
/// the window is as large as its screen.
///
/// Red when the state changes nothing: the button would show the sign of
/// a window that grows while a press makes it small again.
#[test]
fn maximized_changes_what_a_window_button_shows() {
    let mut fx = Fx::new(WINDOW);
    assert_eq!((fx.rect("grow").w.0, fx.rect("back").w.0), (10.0, 0.0));
    let maximize: NodeId = fx.id("maximize");
    fx.rt.set_window_maximized(&fx.page, maximize, true);
    fx.frame();
    assert_eq!((fx.rect("grow").w.0, fx.rect("back").w.0), (0.0, 10.0), "the other sign shows");
    fx.rt.set_window_maximized(&fx.page, maximize, false);
    fx.frame();
    assert_eq!((fx.rect("grow").w.0, fx.rect("back").w.0), (10.0, 0.0));
}

/// A WindowButton's text takes the theme's size and color, as a Button's
/// does, with no row of its own in the theme's table of each kind's
/// defaults.
///
/// Red when a title bar's "x" is drawn in another size than the page's
/// other buttons. (A row of its own for the kind made every read of a
/// default slower: GitHub's perf job, Storvald `d7278b9`.)
#[test]
fn a_window_buttons_text_takes_the_themes_looks() {
    let fx = Fx::new(&format!("theme {{\n font_size = 22\n font_color = #112233\n}}\n{WINDOW}"));
    let size = |name: &str| fx.kept.look().font_size(&fx.page, fx.id(name));
    let color = |name: &str| fx.kept.look().font_color(&fx.page, fx.id(name));
    assert_eq!(size("minimize"), Some(gogo_ui::Epx(22.0)));
    assert_eq!(color("minimize").map(|color| color.0), Some([0x11, 0x22, 0x33, 0xFF]));
    assert_eq!((size("minimize"), color("minimize")), (size("title"), color("title")), "as the Label beside it");
    assert!(fx.page.kind_defaults.iter().all(|row| row.kind != Kind::WindowButton), "no row of its own");
}

/// What does not build, each with the code that teaches it.
///
/// Red when one of them builds: the program would find no title bar, two
/// of them, or a button that does nothing.
#[test]
fn a_title_bar_that_cannot_work_does_not_build() {
    let bar = |words: &str, inside: &str| format!("View v {{ Column c {{ TitleBar bar {words} {{ {inside} }} }} }}");
    assert_eq!(errors(&bar("show_under_system_title_bar_macos_linux=false", "WindowButton x action=close, text=\"x\"")), Vec::<String>::new(), "the plain one builds");
    assert_eq!(errors(&bar("width=fill", "Label t text=\"t\"")), ["G7034"], "no `show_under_system_title_bar_macos_linux=`");
    assert_eq!(errors(&bar("show_under_system_title_bar_macos_linux=false", "WindowButton x text=\"x\"")), ["G7034"], "no `action=`");
    assert_eq!(errors("View v { Column c { WindowButton x action=close, text=\"x\" } }"), ["G7034"], "a WindowButton out of a TitleBar");
    assert_eq!(errors("View v { Column c { TitleBar a show_under_system_title_bar_macos_linux=false { Label t text=\"t\" }\n TitleBar b show_under_system_title_bar_macos_linux=false { Label u text=\"u\" } } }"), ["G7034"], "two title bars");
    assert_eq!(errors("style Close action=close\nView v { Column c { TitleBar a show_under_system_title_bar_macos_linux=false { WindowButton x .Close, action=close, text=\"x\" } } }"), ["G7034"], "`action=` in a style");
    assert_eq!(errors(&bar("show_under_system_title_bar_macos_linux=false", "WindowButton x action=close, text=\"x\" {\n when hovered action=minimize\n }")), ["G7034"], "`action=` in a `when`");
    assert!(!errors("View v { Column c { Button b action=close, text=\"b\" } }").is_empty(), "`action=` is a WindowButton's word, not a Button's");
    assert!(!errors(&bar("show_under_system_title_bar_macos_linux=false", "WindowButton x action=close, toggle=true, text=\"x\"")).is_empty(), "a WindowButton is no switch");
    assert!(!errors(&bar("show_under_system_title_bar_macos_linux=false", "Button b text=\"b\" {\n when maximized background=#ffffff\n }")).is_empty(), "`maximized` is a WindowButton's state");
}
