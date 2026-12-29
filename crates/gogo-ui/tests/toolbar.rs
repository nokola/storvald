//! `Toolbar`: a row of tools, each in the middle of its height, that the
//! keyboard takes as one stop of Tab, with the arrows going from tool to
//! tool inside it. The tools that do not fit its width wait in a list a
//! "…" button opens (`overflow=more`) or go on to a new line
//! (`overflow=wrap`).

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Buttons, EventList, Input, Key, Mods, Phase, Tool, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Color_Straight_Srgb_4xU8_RGBA, NodeId, Page, PropKey, Value};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Epx, KeptFrame, MOUSE_ID, PointEpx};

const DT: f32 = 1.0 / 60.0;

/// A field before the toolbar and a button after it; in the toolbar three
/// buttons, a line between the first two, and the third one off. Its "…"
/// button wears the style `Dim`.
const TOOLS: &str = "style Dim background=#404040
View v {
    Column page width=fill, height=fill {
        Input before width=200, height=30
        Toolbar tools width=fill, height=40, spacing=4, padding=4, background=#202020, overflow=more {
            template More .Dim, font_size=10 {
                when hovered background=#505050
            }
            Button cut text=\"Cut\", width=60, height=24
            Rectangle line width=1, height=20, color=#808080
            Button copy text=\"Copy\", width=60, height=24
            Button paste text=\"Paste\", width=60, height=24, disabled=true
            Button find text=\"Find\", width=60, height=24
        }
        Button after text=\"After\", width=100, height=30
    }
}
";

/// `TOOLS` with a Toolbar that wraps: no `height=`, and no `template More`.
fn wrapping_tools() -> String {
    let template: &str = "            template More .Dim, font_size=10 {\n                when hovered background=#505050\n            }\n";
    assert_eq!(TOOLS.matches(template).count(), 1, "TOOLS has its template once");
    TOOLS.replace("height=40, spacing=4, padding=4, background=#202020, overflow=more", "spacing=4, padding=4, background=#202020, overflow=wrap").replace(template, "")
}

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
    /// The page's width.
    width: f32,
    /// The clock of the presses, in seconds.
    t: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new(), width: 600.0, t: 0.0 };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.rt.tick(&mut self.page, DT);
        if self.kept.rects().len() == self.page.nodes.len() {
            self.input.tick(&self.page, &mut self.rt, self.kept.frame(), DT);
        }
        self.kept.frame_retained(&mut self.rt, &mut self.page, RectEpx::new(0.0, 0.0, self.width, 400.0), &FixedAdvance, &mut self.draws, None);
    }

    /// The page `width` wide, in one frame.
    fn resize(&mut self, width: f32) {
        self.width = width;
        self.frame();
    }

    /// A press and a lift of the mouse at `at`.
    fn click(&mut self, at: PointEpx) -> EventList {
        let mut events: EventList = EventList::new();
        for phase in [Phase::Down, Phase::Up] {
            self.t += 0.05;
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t: self.t, id: MOUSE_ID, tool: Tool::Mouse, buttons: Buttons::PRIMARY, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }

    /// The middle of the box named `name`.
    fn middle(&self, name: &str) -> PointEpx {
        let rect: RectEpx = self.rect(name);
        PointEpx::new(rect.x.0 + rect.w.0 / 2.0, rect.y.0 + rect.h.0 / 2.0)
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    fn key(&mut self, key: Key, shift: bool) {
        self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, key, Mods { shift, ..Mods::default() });
        self.frame();
    }

    /// The name of the node the keyboard is on.
    fn focused(&self) -> Option<&str> {
        self.input.focused().map(|node| self.page.str(self.page.nodes[node].name))
    }
}

/// A Toolbar lays its tools out side by side as a Row does, its spacing
/// between them, and each one in the middle of its height.
///
/// Red when the tools stack, or sit at the toolbar's top.
#[test]
fn a_toolbars_tools_lie_side_by_side_in_its_middle() {
    let fx = Fx::new(TOOLS);
    let bar: RectEpx = fx.rect("tools");
    let (cut, line, copy): (RectEpx, RectEpx, RectEpx) = (fx.rect("cut"), fx.rect("line"), fx.rect("copy"));
    assert_eq!((cut.x.0, line.x.0, copy.x.0), (bar.x.0 + 4.0, bar.x.0 + 68.0, bar.x.0 + 73.0), "side by side, 4 apart");
    let middle = |rect: RectEpx| rect.y.0 + rect.h.0 / 2.0;
    assert_eq!((middle(cut), middle(line)), (middle(bar), middle(bar)), "each in the toolbar's middle");
}

/// Tab goes into the toolbar at its first tool and leaves it at the next
/// press; Left and Right go from tool to tool, past the one that is off and
/// round from the last to the first; Home and End to the first and the
/// last. Tab back into it lands on the tool used last.
///
/// Red when Tab stops at each tool, the arrows leave the toolbar, a tool
/// that is off takes the keyboard, or Tab back starts at the first again.
#[test]
fn the_keyboard_takes_a_toolbar_as_one_stop() {
    let mut fx = Fx::new(TOOLS);
    fx.key(Key::Tab, false);
    assert_eq!(fx.focused(), Some("before"));
    fx.key(Key::Tab, false);
    assert_eq!(fx.focused(), Some("cut"), "into the toolbar at its first tool");
    fx.key(Key::Tab, false);
    assert_eq!(fx.focused(), Some("after"), "one stop for the whole toolbar");
    fx.key(Key::TabBack, false);
    assert_eq!(fx.focused(), Some("cut"));
    fx.key(Key::Right, false);
    assert_eq!(fx.focused(), Some("copy"));
    fx.key(Key::Right, false);
    assert_eq!(fx.focused(), Some("find"), "past the tool that is off");
    fx.key(Key::Right, false);
    assert_eq!(fx.focused(), Some("cut"), "round to the first");
    fx.key(Key::Left, false);
    assert_eq!(fx.focused(), Some("find"));
    fx.key(Key::Home, false);
    assert_eq!(fx.focused(), Some("cut"));
    fx.key(Key::End, false);
    assert_eq!(fx.focused(), Some("find"));
    fx.key(Key::TabBack, false);
    assert_eq!(fx.focused(), Some("before"), "Shift+Tab leaves it too");
    fx.key(Key::Tab, false);
    assert_eq!(fx.focused(), Some("find"), "back at the tool used last");
}

/// A Toolbar takes a Row's words and no others.
#[test]
fn a_toolbar_takes_a_rows_words() {
    let errors = |src: &str| -> Vec<String> { compile(src, &|_| None).diags.into_iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code).collect() };
    assert_eq!(errors("View v { Toolbar t spacing=4, padding=2, background=#000000, corner_radius=4, overflow=wrap { Button b text=\"b\" } }"), Vec::<String>::new());
    assert_eq!(errors("View v { Toolbar t cols=2, overflow=wrap { Button b text=\"b\" } }"), ["G2002"]);
}

/// Every Toolbar says on its own line what it does with the tools that do
/// not fit: `overflow=more` or `overflow=wrap`. Not in a style, not in a
/// `when`, and a Toolbar with a list takes a width it is given.
///
/// Red when a Toolbar without the word builds, or the word is taken from a
/// style or a `when`, or `overflow=more` builds with `width=hug` or with no
/// `template More`.
#[test]
fn a_toolbar_says_what_it_does_with_tools_that_do_not_fit() {
    let errors = |src: &str| -> Vec<String> { compile(src, &|_| None).diags.into_iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code).collect() };
    assert_eq!(errors("View v { Toolbar t { Button b text=\"b\" } }"), ["G7029"], "no word");
    assert_eq!(errors("View v { Toolbar t overflow=more, width=fill {\n template More\n Button b text=\"b\"\n } }"), Vec::<String>::new());
    assert_eq!(errors("View v { Toolbar t overflow=more, width=fill { Button b text=\"b\" } }"), ["G7029"], "no template More");
    assert_eq!(errors("View v { Toolbar t overflow=wrap { Button b text=\"b\" } }"), Vec::<String>::new());
    assert_eq!(errors("View v { Toolbar t overflow=sideways { Button b text=\"b\" } }"), ["G0057"], "a word of its own");
    assert_eq!(errors("style Bar overflow=wrap\nView v { Toolbar t .Bar, overflow=wrap { Button b text=\"b\" } }"), ["G7029"], "in a style");
    assert_eq!(errors("View v { Toolbar t overflow=more {\n template More\n Button b text=\"b\"\n when hovered overflow=wrap\n } }"), ["G7029"], "in a when");
    assert_eq!(errors("View v { Toolbar t overflow=more, width=hug {\n template More\n Button b text=\"b\"\n } }"), ["G7029"], "hugging its tools");
    assert_eq!(errors("View v { Row r overflow=more { Button b text=\"b\" } }"), ["G2002"], "a Toolbar's word only");
}

/// The list behind "…" lies on the Toolbar's own plate, however the Toolbar
/// got it: from its line, from a style, from a `when` in its body, in a
/// style or at the page's top, and from code. It is the same Toolbar, with
/// the tools that did not fit.
///
/// Red when a Toolbar whose `background=` is in a style has a list with no
/// plate (the page under the list showed between its tools), or the list
/// keeps a plate the Toolbar no longer has.
#[test]
fn the_list_lies_on_the_toolbars_plate() {
    let color = |gray: u8| Some(Color_Straight_Srgb_4xU8_RGBA([gray, gray, gray, 0xFF]));
    let page = |words: &str, more: &str| format!("style Bar background=#303030, padding=6 {{\n when disabled background=#606060\n}}\narrangement wide\nView v {{\n Toolbar tools {words}, width=fill, height=40, overflow=more {{\n  template More\n  Button cut text=\"Cut\", width=60\n{more} }}\n}}\nwhen wide {{\n tools.spacing = 9\n}}\n");
    let looks = |fx: &Fx, name: &str| {
        let node: NodeId = fx.id(name);
        // The paddings as layout reads them: a box's placement holds them, no word of its looks.
        (fx.kept.look().get(&fx.page, node, gogo_ui::prop::BACKGROUND), fx.kept.look().placement[node.index()].padding, fx.kept.look().get(&fx.page, node, gogo_ui::prop::SPACING))
    };
    // Its line's.
    let fx = Fx::new(&page("background=#202020, spacing=4, padding=4, padding_left=12", ""));
    assert_eq!(looks(&fx, "tools#tools"), looks(&fx, "tools"));
    assert_eq!((looks(&fx, "tools#tools").0, looks(&fx, "tools#tools").1), (color(0x20), [Epx(12.0), Epx(4.0), Epx(4.0), Epx(4.0)]));
    // A style's, and the line's own word over the style's.
    let mut fx = Fx::new(&page(".Bar", ""));
    assert_eq!((looks(&fx, "tools#tools").0, looks(&fx, "tools#tools").1), (color(0x30), [Epx(6.0); 4]), "a style's plate and paddings");
    assert_eq!(looks(&fx, "tools#tools"), looks(&fx, "tools"));
    // A `when` of the style, in the Toolbar's state.
    let toolbar: NodeId = fx.id("tools");
    fx.rt.set_prop_raw(toolbar, PropKey::Disabled, true);
    fx.frame();
    assert_eq!((looks(&fx, "tools").0, looks(&fx, "tools#tools").0), (color(0x60), color(0x60)), "a style's `when`");
    fx.rt.set_prop_raw(toolbar, PropKey::Disabled, false);
    fx.frame();
    assert_eq!(looks(&fx, "tools#tools").0, color(0x30));
    // A `when` in its body, and one at the page's top.
    let mut fx = Fx::new(&page("background=#202020", "  when disabled background=#707070\n"));
    let toolbar: NodeId = fx.id("tools");
    fx.rt.set_prop_raw(toolbar, PropKey::Disabled, true);
    fx.frame();
    assert_eq!(looks(&fx, "tools#tools").0, color(0x70), "a `when` in its body");
    fx.rt.go_id(gogo_ui::page::ArrangementId::new(0));
    fx.frame();
    assert_eq!(looks(&fx, "tools#tools").2, looks(&fx, "tools").2, "a `when` at the page's top");
    assert!(looks(&fx, "tools#tools").2.is_some());
    // What code writes, and takes back.
    let mut fx = Fx::new(&page("background=#202020", ""));
    let toolbar: NodeId = fx.id("tools");
    fx.rt.set_prop(toolbar, gogo_ui::prop::BACKGROUND, Color_Straight_Srgb_4xU8_RGBA([0x80, 0x80, 0x80, 0xFF]));
    fx.frame();
    assert_eq!(looks(&fx, "tools#tools").0, color(0x80), "a write of code");
    fx.rt.clear_prop(toolbar, gogo_ui::prop::BACKGROUND);
    fx.rt.set_prop(toolbar, gogo_ui::prop::PADDING_LEFT, Epx(20.0));
    fx.frame();
    assert_eq!((looks(&fx, "tools#tools").0, looks(&fx, "tools#tools").1[0]), (color(0x20), Epx(20.0)), "taken back, and a padding written");
    // A Toolbar with no plate has a list with none.
    let fx = Fx::new(&page("spacing=4", ""));
    assert_eq!(looks(&fx, "tools#tools").0, None);
}

/// A Toolbar with `overflow=more` says how its "…" button looks in one
/// line of its body, `template More`: a Button's words, its styles and its
/// `when` lines. Its text is "…" until the line writes another. Any other
/// template, a second one, one in a Toolbar that wraps, a `$param` on it
/// and `toggle=` do not build.
///
/// Red when the button does not wear the line's words, style or `when`,
/// loses its "…", or a wrong template line builds.
#[test]
fn a_toolbars_more_button_looks_as_its_template_more_says() {
    let fx = Fx::new(TOOLS);
    let more: NodeId = fx.id("tools#more");
    let text = |page: &Page| match page.prop(more, PropKey::Text) {
        Some(Value::VText { text, .. }) => page.str(text).to_string(),
        other => format!("{other:?}"),
    };
    assert_eq!(fx.page.prop(more, PropKey::Background), Some(Value::VColor(Color_Straight_Srgb_4xU8_RGBA([0x40, 0x40, 0x40, 0xFF]))), "its style");
    assert_eq!(fx.page.prop(more, PropKey::FontSize), Some(Value::VLen(Epx(10.0))), "its own word");
    assert_eq!(text(&fx.page), "…", "the made text");
    let (first, count): (u32, u32) = fx.page.nodes[more].whens;
    let hovered: bool = fx.page.whens[first as usize..(first + count) as usize].iter().any(|when| fx.page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize].iter().any(|p| p.key == PropKey::Background));
    assert!(hovered, "its `when hovered`");
    let fx = Fx::new(&TOOLS.replace("template More .Dim, font_size=10 {", "template More .Dim, font_size=10, text=\"More\" {"));
    assert_eq!(text(&fx.page), "More", "a text it writes");
    let errors = |src: &str| -> Vec<String> { compile(src, &|_| None).diags.into_iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.code).collect() };
    let with = |line: &str| format!("View v {{ Toolbar t overflow=more, width=fill {{\n template More\n {line}\n Button b text=\"b\"\n }} }}");
    assert_eq!(errors(&with("template Less")), ["G7029"], "another template");
    assert_eq!(errors(&with("template More")), ["G7029"], "a second one");
    assert_eq!(errors("View v { Toolbar t overflow=more, width=fill {\n template More $size=1\n Button b text=\"b\"\n } }"), ["G7029"], "a param");
    assert_eq!(errors("View v { Toolbar t overflow=more, width=fill {\n template More toggle=false\n Button b text=\"b\"\n } }"), ["G7029"], "toggle=");
    assert_eq!(errors("View v { Toolbar t overflow=wrap {\n template More\n Button b text=\"b\"\n } }"), ["G7029"], "a Toolbar that wraps");
}

/// The tools that do not fit an `overflow=more` Toolbar's width leave its
/// row from the end, and a "…" button at its end opens a list of them
/// under it; a line between tools does not end the row. When the page is
/// wide enough again, every tool is back in the row and the button and
/// its list are gone, in the frame of the new width.
///
/// Red when a tool runs past the toolbar's edge, the button shows while
/// every tool fits, the list does not hold the tools that left, or the
/// tools come back a frame late.
#[test]
fn tools_that_do_not_fit_wait_in_the_list_the_more_button_opens() {
    let mut fx = Fx::new(TOOLS);
    let more: NodeId = fx.id("tools#more");
    assert_eq!(fx.rect("tools#more").w.0, 0.0, "every tool fits: no button");
    assert!(fx.rect("find").right() <= fx.rect("tools").right(), "{:?}", fx.rect("find"));
    // 200 wide: the toolbar holds 192 inside its padding.
    fx.resize(200.0);
    let bar: RectEpx = fx.rect("tools");
    let button: RectEpx = fx.rect("tools#more");
    assert!(button.w.0 > 0.0 && (button.right().0 - (bar.right().0 - 4.0)).abs() < 0.5, "the button at the toolbar's end: {button:?} in {bar:?}");
    assert!(fx.rect("cut").w.0 > 0.0 && fx.rect("cut").right() <= button.x, "the first tool stays");
    for tool in ["paste", "find"] {
        assert_eq!(fx.rect(tool).w.0, 0.0, "`{tool}` waits in the closed list");
    }
    let (in_row, in_list): (Vec<&str>, Vec<&str>) = ["cut", "copy", "paste", "find"].iter().partition(|tool| fx.kept.look().placed_parent(&fx.page, fx.id(tool)) == fx.id("tools"));
    assert!(!in_row.is_empty() && in_list.iter().all(|tool| fx.kept.look().placed_parent(&fx.page, fx.id(tool)) == fx.id("tools#tools")), "row {in_row:?}, list {in_list:?}");
    if in_row.last() == Some(&"cut") {
        assert_ne!(fx.kept.look().placed_parent(&fx.page, fx.id("line")), fx.id("tools"), "no line before the button");
    }
    // 120 wide: the first tool and the line after it fit, and the line
    // does not stay last before the button.
    let mut narrow: Fx = Fx::new(&TOOLS.replace("Input before width=200", "Input before width=50"));
    narrow.resize(120.0);
    let parent_of = |fx: &Fx, name: &str| fx.kept.look().placed_parent(&fx.page, fx.id(name));
    assert_eq!(parent_of(&narrow, "cut"), narrow.id("tools"), "the first tool stays");
    assert_eq!(parent_of(&narrow, "copy"), narrow.id("tools#tools"), "the second goes to the list");
    assert_ne!(parent_of(&narrow, "line"), narrow.id("tools"), "no line last before the button");
    assert_ne!(parent_of(&narrow, "line"), narrow.id("tools#tools"), "nor a row of the list");
    // The button opens the list, under the toolbar, with the tools that left.
    fx.click(fx.middle("tools#more"));
    assert!((fx.rt.states[more.index()] & gogo_ui::runtime::SELECTED != 0), "the button is on");
    let list: RectEpx = fx.rect("tools#list");
    assert!(list.y >= bar.bottom() - gogo_ui::Epx(0.5) && list.w.0 > 0.0, "the list under the toolbar: {list:?}");
    for tool in &in_list {
        let rect: RectEpx = fx.rect(tool);
        assert!(rect.w.0 > 0.0 && rect.y >= list.y && rect.bottom() <= list.bottom(), "`{tool}` in the list: {rect:?} in {list:?}");
    }
    // Wide again: every tool in the row, in this frame.
    fx.resize(600.0);
    assert_eq!(fx.rect("tools#more").w.0, 0.0, "no button");
    assert!(!(fx.rt.states[more.index()] & gogo_ui::runtime::SELECTED != 0), "its list closed with it");
    for tool in ["cut", "copy", "find"] {
        let rect: RectEpx = fx.rect(tool);
        assert!(rect.w.0 > 0.0 && rect.y >= fx.rect("tools").y && rect.right() <= fx.rect("tools").right(), "`{tool}` back in the row: {rect:?}");
    }
}

/// The tools that do not fit an `overflow=wrap` Toolbar's width go on to a
/// new line under the first, each in the middle of its line.
///
/// Red when a tool runs past the toolbar's edge, or the toolbar does not
/// grow to hold its second line.
#[test]
fn a_wrapping_toolbar_puts_the_tools_that_do_not_fit_on_a_new_line() {
    let mut fx = Fx::new(&wrapping_tools());
    fx.resize(200.0);
    let bar: RectEpx = fx.rect("tools");
    let (cut, find): (RectEpx, RectEpx) = (fx.rect("cut"), fx.rect("find"));
    assert!(find.right() <= bar.right() && find.y >= cut.bottom(), "on a line under the first: {find:?} after {cut:?}");
    assert!(bar.bottom() >= find.bottom(), "the toolbar holds both lines: {bar:?}");
    let (line, cut_mid): (RectEpx, f32) = (fx.rect("line"), cut.y.0 + cut.h.0 / 2.0);
    assert!((line.y.0 + line.h.0 / 2.0 - cut_mid).abs() < 0.5, "the line in the middle of its line");
}

/// A Toolbar's list closes after a tool in it was used, and at a press
/// beside it; a press on its "…" button opens and closes it.
///
/// Red when a list stays open over the page after its tool did its work,
/// or after a press elsewhere.
#[test]
fn a_toolbars_list_closes_after_a_pick_and_at_a_press_beside_it() {
    let mut fx = Fx::new(TOOLS);
    fx.resize(200.0);
    let more: NodeId = fx.id("tools#more");
    let is_open = |fx: &Fx| fx.rt.states[more.index()] & gogo_ui::runtime::SELECTED != 0;
    fx.click(fx.middle("tools#more"));
    assert!(is_open(&fx));
    fx.click(fx.middle("tools#more"));
    assert!(!is_open(&fx), "the button closes it again");
    fx.click(fx.middle("tools#more"));
    let events: EventList = fx.click(fx.middle("find"));
    assert!(events.iter().any(|event| event.node == fx.id("find")), "the tool in the list is pressed: {events:?}");
    assert!(!is_open(&fx), "closed after its tool was used");
    fx.click(fx.middle("tools#more"));
    assert!(is_open(&fx));
    fx.click(PointEpx::new(20.0, 300.0));
    assert!(!is_open(&fx), "closed at a press beside it");
    fx.click(fx.middle("tools#more"));
    assert!(fx.input.hide_top_popup(&fx.page, &mut fx.rt).is_some(), "back hides it");
    assert!(!is_open(&fx), "closed at back");
}

/// A tool takes a press anywhere up and down its Toolbar, in the
/// Toolbar's padding too; in a Toolbar that wraps, up and down its line,
/// the first line from the Toolbar's top.
///
/// Red when a press in the padding over a tool presses nothing.
#[test]
fn a_tool_takes_a_press_over_its_toolbars_whole_height() {
    let mut fx = Fx::new(TOOLS);
    let (bar, cut): (RectEpx, RectEpx) = (fx.rect("tools"), fx.rect("cut"));
    assert!(cut.y.0 > bar.y.0 + 1.0, "the tool is shorter than its toolbar: {cut:?} in {bar:?}");
    let events: EventList = fx.click(PointEpx::new(cut.x.0 + cut.w.0 / 2.0, bar.y.0 + 1.0));
    assert!(events.iter().any(|event| event.node == fx.id("cut")), "the toolbar's top edge presses the tool under it: {events:?}");
    let events: EventList = fx.click(PointEpx::new(cut.x.0 + cut.w.0 / 2.0, bar.bottom().0 - 1.0));
    assert!(events.iter().any(|event| event.node == fx.id("cut")), "its bottom edge too: {events:?}");
    let mut fx = Fx::new(&wrapping_tools());
    fx.resize(200.0);
    let (bar, cut): (RectEpx, RectEpx) = (fx.rect("tools"), fx.rect("cut"));
    let events: EventList = fx.click(PointEpx::new(cut.x.0 + cut.w.0 / 2.0, bar.y.0 + 1.0));
    assert!(events.iter().any(|event| event.node == fx.id("cut")), "the first line from the toolbar's top: {events:?}");
}
