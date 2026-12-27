//! `brightness=`: how light a box and the boxes in it are drawn, as a
//! property, as code writes it and as an anim moves it.

use gogo_ui::anim::Finish;
use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page, PageSlot};
use gogo_ui::prop;
use gogo_ui::runtime::Runtime;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// An orange box at half brightness with white words and a gray box at
/// half brightness in it, and beside it an orange box as written.
const BOXES: &str = "View v { Column c {
    Panel dim brightness=0.5, background=#FF8040, width=100, height=100 {
        Label words text=\"x\", font_color=#FFFFFF
        Panel inner brightness=0.5, background=#C8C8C8, width=20, height=20
    }
    Panel plain background=#FF8040, width=100, height=100
} }
anim darker { dim.brightness to=0, duration=0.2, easing=linear }
";

/// A compiled page with its runtime, drawn in a 400x800 view.
struct Fx {
    page: Page,
    rt: Runtime,
    rects: Vec<RectEpx>,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
        let page = c.page;
        let rt = Runtime::new(&page);
        Fx { page, rt, rects: Vec::new(), draws: Vec::new() }
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node named {name}"))
    }

    /// One frame of the page, as a host draws it.
    fn frame(&mut self) {
        self.rt.frame_retained(&mut self.page, VIEW, &FixedAdvance, &mut self.rects, &mut self.draws, None);
    }

    /// The colors of the frame's boxes and words, in the list's order,
    /// each as red, green, blue, alpha.
    fn colors(&self) -> Vec<[u8; 4]> {
        self.draws.iter().filter_map(|d| match d { Draw::Quad { color: Color_Straight_Srgb_4xU8_RGBA(color), .. } | Draw::Text { color: Color_Straight_Srgb_4xU8_RGBA(color), .. } => Some(*color), _ => None }).collect()
    }
}

const ORANGE: [u8; 4] = [0xFF, 0x80, 0x40, 0xFF];

/// A box's `brightness=` darkens what it draws and what the boxes in it
/// draw, and a darkened box in a darkened box is darkened by both. The
/// alpha stays, and a box beside it is as written.
///
/// Red when only the box's own plate is darkened, or the two do not
/// multiply.
#[test]
fn brightness_darkens_a_box_and_the_boxes_in_it() {
    let mut fx = Fx::new(BOXES);
    fx.frame();
    assert_eq!(fx.colors(), [[128, 64, 32, 255], [128, 128, 128, 255], [50, 50, 50, 255], ORANGE], "the plate, the words, the gray box at a quarter, the box beside");
}

/// The next frames draw the same colors: a box that did not change is
/// copied from the frame before, dark as it was.
///
/// Red when a copied box under a darkened one is darkened once more
/// each frame.
#[test]
fn a_darkened_box_stays_as_dark_frame_after_frame() {
    let mut fx = Fx::new(BOXES);
    fx.frame();
    let first: Vec<[u8; 4]> = fx.colors();
    // A change in another box, so the page is drawn again and the
    // darkened boxes are the ones that did not change.
    let plain: NodeId = fx.node("plain");
    fx.rt.set_prop(plain, prop::OPACITY, 0.5);
    fx.frame();
    fx.frame();
    let mut wanted: Vec<[u8; 4]> = first.clone();
    wanted[3][3] = 128;
    assert_eq!(fx.colors(), wanted);
    // A change in the gray box: its run is made again under the
    // darkened box, the words' run is not.
    let inner: NodeId = fx.node("inner");
    fx.rt.set_prop(inner, prop::BRIGHTNESS, 1.0);
    fx.frame();
    fx.frame();
    wanted[2] = [100, 100, 100, 255];
    assert_eq!(fx.colors(), wanted, "the gray box at a half, the words as they were");
}

/// Code writes a box's brightness, and writing 1 gives the colors as
/// the file has them.
///
/// Red when the boxes in it stay dark after the box is light again.
#[test]
fn code_writes_brightness() {
    let mut fx = Fx::new(BOXES);
    fx.frame();
    let dim: NodeId = fx.node("dim");
    fx.rt.set_prop(dim, prop::BRIGHTNESS, 1.0);
    fx.frame();
    assert_eq!(fx.colors(), [ORANGE, [255, 255, 255, 255], [100, 100, 100, 255], ORANGE]);
    fx.frame();
    assert_eq!(fx.colors(), [ORANGE, [255, 255, 255, 255], [100, 100, 100, 255], ORANGE], "and the frame after");
}

/// An anim moves `brightness` as it moves `opacity`: a step with only
/// `to=` starts from what the box shows, here the 0.5 the file writes.
///
/// Red when the step starts from 1, or the word moves nothing.
#[test]
fn an_anim_moves_brightness_from_what_the_box_shows() {
    let mut fx = Fx::new(BOXES);
    fx.frame();
    fx.rt.play_id(&fx.page, fx.page.intern_lookup("darker"), Finish::Nothing);
    fx.rt.tick(&mut fx.page, 0.1);
    fx.frame();
    assert_eq!(fx.colors()[0], [64, 32, 16, 255], "half way from 0.5 to 0: a quarter");
    fx.rt.tick(&mut fx.page, 0.2);
    fx.frame();
    assert_eq!(fx.colors()[..3], [[0, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]], "at 0 the box and what is in it are black");
}

/// `brightness` is a step of `each page_item`, as every box has it.
///
/// Red when the word is refused there, or reaches no item.
#[test]
fn a_page_transition_darkens_its_items() {
    let mut fx = Fx::new(
        "page_transition dusk {
            forward_exit { each page_item { brightness to=0.5, duration=0.2, easing=linear } }
            forward_enter { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=dusk { Panel a page_item=true, background=#FF8040, width=100, height=100 }",
    );
    fx.frame();
    assert_eq!(fx.colors(), [ORANGE]);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.rt.tick(&mut fx.page, 0.2);
    fx.frame();
    assert_eq!(fx.colors(), [[128, 64, 32, 255]]);
}

/// On a page whose file writes no `brightness`, code that writes one
/// darkens the box, and a `when` that writes one darkens it while its
/// state holds.
///
/// Red when the draw walk reads `brightness` only on a page whose nodes
/// write it: these two would stay as light as written.
#[test]
fn brightness_from_code_and_from_a_when_on_a_page_that_declares_none() {
    let mut fx = Fx::new("View v { Panel plain background=#FF8040, width=100, height=100 }");
    fx.frame();
    assert_eq!(fx.colors(), [ORANGE]);
    let plain: NodeId = fx.node("plain");
    fx.rt.set_prop(plain, prop::BRIGHTNESS, 0.5);
    fx.frame();
    assert_eq!(fx.colors(), [[128, 64, 32, 255]]);
    fx.rt.set_prop(plain, prop::BRIGHTNESS, 1.0);
    fx.frame();
    assert_eq!(fx.colors(), [ORANGE]);

    let mut fx = Fx::new("View v { Button b background=#FF8040, disabled=true, width=100, height=100 { when disabled brightness=0.5, opacity=1 } }");
    fx.frame();
    assert_eq!(fx.colors()[0], [128, 64, 32, 255], "{:?}", fx.colors());
}
