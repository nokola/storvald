//! `Toolbar`: a row of tools, each in the middle of its height, that the
//! keyboard takes as one stop of Tab, with the arrows going from tool to
//! tool inside it.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{Input, Key, Mods};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page};
use gogo_ui::runtime::Runtime;
use gogo_ui::KeptFrame;

const DT: f32 = 1.0 / 60.0;

/// A field before the toolbar and a button after it; in the toolbar three
/// buttons, a line between the first two, and the third one off.
const TOOLS: &str = "View v {
    Column page width=fill, height=fill {
        Input before width=200, height=30
        Toolbar tools width=fill, height=40, spacing=4, padding=4, background=#202020 {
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

struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), input: Input::default(), draws: Vec::new() };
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

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("a node named {name}"))
    }

    fn rect(&self, name: &str) -> RectEpx {
        self.kept.rects()[self.id(name).index()]
    }

    fn key(&mut self, key: Key, shift: bool) {
        self.input.key(&mut self.page, &mut self.rt, self.kept.frame(), key, Mods { shift, ..Mods::default() });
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
    assert_eq!(errors("View v { Toolbar t spacing=4, padding=2, background=#000000, corner_radius=4 { Button b text=\"b\" } }"), Vec::<String>::new());
    assert_eq!(errors("View v { Toolbar t cols=2 { Button b text=\"b\" } }"), ["G2002"]);
}
