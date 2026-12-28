//! A `page_transition` block: what its lines take, what its four slots
//! hold, and what a host that plays a slot sees move.

use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{ItemsOrder, NO_STR, NodeId, Page, PageSlot, StrId};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, Epx, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A page slides in from the right, and leaves to the right on Back.
const SLIDE: &str = "page_transition slide {
    forward_enter { translate.x from=60, to=0, duration=0.3, easing=cubic_out
                    and opacity from=0, to=1, duration=0.24 }
    forward_exit  { }
    back_exit     { translate.x to=60, duration=0.2, easing=cubic_in
                    and opacity to=0, duration=0.2 }
    back_enter    { translate.x from=-30, to=0, duration=0.2, easing=cubic_out
                    and opacity from=0, to=1, duration=0.16 }
}
";

/// Each marked box moves 100 to the right and back, one after another.
const ITEMS: &str = "page_transition items order=top_down, stagger_by=0.1 {
    forward_enter { each page_item { translate.x from=100, to=0, duration=0.2 } }
    forward_exit  { each page_item { translate.x to=100, duration=0.2 } }
    back_exit     { }
    back_enter    { }
}
";

fn codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().map(|d| d.code.clone()).collect()
}

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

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

    /// Time passes, then a frame.
    fn tick(&mut self, dt: f32) {
        self.rt.tick(&mut self.page, dt);
        self.frame();
    }

    fn x(&self, node: NodeId) -> f32 {
        self.rt.motion[node].translate.x.0
    }
}

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.001
}

/// The block is written with its four slots, and its root's
/// `page_transition=` names it.
#[test]
fn a_block_with_four_slots_builds() {
    let fx = Fx::new(&format!("{SLIDE}View v page_transition=slide {{ Panel p width=10, height=10 }}"));
    let transition = fx.rt.page_transition(&fx.page).expect("root names it");
    assert_eq!(fx.page.str(transition.name), "slide");
    assert_eq!(transition.order, ItemsOrder::FILE);
    assert!(transition.slot(PageSlot::ForwardExit).is_empty(), "`forward_exit {{ }}` moves nothing");
    assert!(!transition.slot(PageSlot::ForwardEnter).is_empty() && transition.slot(PageSlot::ForwardEnter).item_anim == NO_STR);
    // A page that names none has none.
    let fx = Fx::new(&format!("{SLIDE}View v {{ Panel p width=10, height=10 }}"));
    assert!(fx.rt.page_transition(&fx.page).is_none());
}

/// All four slots are written, each once, and nothing else is a line
/// of the block.
///
/// Needed so a reader sees what a page does at each of the four
/// moments: a slot left out would read as "nobody thought of it".
#[test]
fn a_block_is_refused_without_its_four_slots() {
    let page: &str = "View v page_transition=t { Panel p width=10, height=10 }";
    let lacks: String = messages(&format!("page_transition t {{ forward_enter {{ }}\n forward_exit {{ }}\n back_exit {{ }} }}\n{page}"));
    assert!(lacks.contains("G4009") && lacks.contains("lacks `back_enter`") && lacks.contains("`back_enter { }`"), "{lacks}");
    let all: &str = "forward_enter { }\n forward_exit { }\n back_exit { }\n back_enter { }";
    assert_eq!(codes(&format!("page_transition t {{ {all}\n forward_exit {{ }} }}\n{page}")), ["G4009"], "a slot twice");
    assert_eq!(codes(&format!("page_transition t {{ {all}\n sideways_enter {{ }} }}\n{page}")), ["G4009"], "a line that is no slot");
    assert_eq!(codes(&format!("page_transition {{ {all} }}\nView v {{ }}")), ["G4009"], "no name");
    assert_eq!(codes(&format!("page_transition t {{ {all} }}\npage_transition t {{ {all} }}\n{page}")), ["G4009"], "one name twice");
    assert_eq!(codes(&format!("page_transition t speed=2 {{ {all} }}\n{page}")), ["G4009"], "a word the block does not take");
    assert_eq!(codes(&format!("page_transition t order=sideways {{ {all} }}\n{page}")), ["G4009"]);
    assert!(codes(&format!("page_transition t order=from_tap, stagger_by=0.04, stagger_max_total=0.48, pivot_page=0x0.5, duration_each=0.2, easing=expo_out {{ {all} }}\n{page}")).is_empty());
}

/// `wait_for_completion=` goes on an exit slot: the other page's enter
/// is what waits.
#[test]
fn wait_for_completion_goes_on_an_exit_slot() {
    let page: &str = "View v page_transition=t { Panel p width=10, height=10 }";
    let block = |enter: &str, exit: &str| format!("page_transition t {{ forward_enter {enter} {{ }}\n forward_exit {exit} {{ translate.x to=10, duration=0.1 }}\n back_exit {{ }}\n back_enter {{ }} }}\n{page}");
    let fx = Fx::new(&block("", "wait_for_completion=true"));
    assert!(fx.rt.must_page_slot_complete_first(&fx.page, PageSlot::ForwardExit) && !fx.rt.must_page_slot_complete_first(&fx.page, PageSlot::BackExit));
    let on_enter: String = messages(&block("wait_for_completion=true", ""));
    assert!(on_enter.contains("G4009") && on_enter.contains("goes on an exit slot"), "{on_enter}");
    assert_eq!(codes(&block("", "wait_for_completion=maybe")), ["G4009"]);
}

/// A slot holds bare steps, which move the whole page, one
/// `each page_item` and one `each page_shared_item`. It names no node
/// and no style: the block belongs to no page.
#[test]
fn a_slot_names_no_node_and_no_style() {
    let page: &str = "style Tile width=10\nView v page_transition=t { Panel p .Tile, height=10 }";
    let block = |body: &str| format!("page_transition t {{ forward_enter {{ {body} }}\n forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\n{page}");
    assert!(codes(&block("opacity from=0, to=1, duration=0.2\n and each page_item { translate.y from=20, to=0, duration=0.2 }")).is_empty());
    let named: String = messages(&block("p.opacity from=0, to=1, duration=0.2"));
    assert!(named.contains("G4010") && named.contains("names no node") && named.contains("(`opacity`)"), "{named}");
    assert_eq!(codes(&block("each .Tile { opacity from=0, to=1, duration=0.2 }")), ["G4010"], "a style");
    assert_eq!(codes(&block("each p { opacity from=0, to=1, duration=0.2 }")), ["G4010"], "a node");
    assert_eq!(codes(&block("each page_item { opacity to=1, duration=0.2 }\n and each page_item { scale to=1, duration=0.2 }")), ["G4010"], "two of them");
    let own_word: String = messages(&block("each page_item { background to=red, duration=0.2 }"));
    assert!(own_word.contains("G4010") && own_word.contains("what every box has"), "{own_word}");
    assert_eq!(codes(&block("each page_item { each page_item { opacity to=1, duration=0.2 } }")), ["G0062"], "an `each` in an `each`");
}

/// `each page_shared_item` holds one `fly` line, in an enter slot: the
/// page that comes onto the screen says whether its shared items fly.
#[test]
fn a_fly_line_goes_in_an_enter_slot() {
    let page: &str = "View v page_transition=t { Panel p width=10, height=10 }";
    let block = |enter: &str, exit: &str| format!("page_transition t {{ forward_enter {{ {enter} }}\n forward_exit {{ {exit} }}\n back_exit {{ }}\n back_enter {{ }} }}\n{page}");
    let fx = Fx::new(&block("each page_shared_item { fly duration=0.5, easing=expo_out }", ""));
    let fly = fx.rt.page_transition(&fx.page).unwrap().slot(PageSlot::ForwardEnter).fly.expect("the slot's fly");
    assert_eq!((fly.start, fly.duration, fx.page.str(fly.easing)), (0.0, 0.5, "expo_out"));
    assert_eq!(codes(&block("", "each page_shared_item { fly duration=0.5 }")), ["G4010"], "in an exit slot");
    assert_eq!(codes(&block("each page_shared_item { opacity to=1, duration=0.5 }", "")), ["G4010"], "a line that is no `fly`");
    assert_eq!(codes(&block("each page_shared_item { fly easing=expo_out }", "")), ["G4010"], "no duration");
}

/// The three words a node takes: `page_transition=` on the root alone
/// and naming a block, `page_shared_as=` one word, and no `page_item`
/// inside another.
#[test]
fn the_words_of_a_node_are_checked() {
    let off_root: String = messages(&format!("{SLIDE}View v {{ Panel p page_transition=slide, width=10, height=10 }}"));
    assert!(off_root.contains("G4011") && off_root.contains("goes on the page's root"), "{off_root}");
    let unknown: String = messages(&format!("{SLIDE}View v page_transition=slid {{ Panel p width=10, height=10 }}"));
    assert!(unknown.contains("G4011") && unknown.contains("names no `page_transition` block") && unknown.contains("this page sees slide"), "{unknown}");
    let nested: String = messages("View v { Panel outer page_item=true { Panel inner page_item=true, width=10, height=10 } }");
    assert!(nested.contains("G4011") && nested.contains("inside another"), "{nested}");
    assert!(codes("View v { Panel a page_item=true, width=10, height=10; Panel b page_item=true, page_shared_as=photo, width=10, height=10 }").is_empty());
    assert_eq!(codes("View v { Panel a page_shared_as=\"a photo\", width=10, height=10 }"), ["G4011"]);
    assert_eq!(codes("View v { Panel a page_item=maybe, width=10, height=10 }"), ["G0078"]);
}

/// A style may carry the root's word, as it carries any other.
#[test]
fn a_style_carries_the_roots_word() {
    let fx = Fx::new(&format!("{SLIDE}style SlidingPage page_transition=slide\nView v .SlidingPage {{ Panel p width=10, height=10 }}"));
    assert!(fx.rt.page_transition(&fx.page).is_some());
}

/// A host plays a slot: its bare steps move the page's root from the
/// first value to the last, and the slot is over when its longest step
/// is.
#[test]
fn a_slots_bare_steps_move_the_whole_page() {
    let mut fx = Fx::new(&format!("{SLIDE}View v page_transition=slide {{ Panel p width=10, height=10 }}"));
    let v = fx.node("v");
    fx.frame();
    assert!(!fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None), "an empty slot plays nothing");
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter) && !fx.rt.is_page_slot_playing(&fx.page, PageSlot::BackEnter), "the asked slot only");
    assert_eq!((fx.x(v), fx.rt.motion[v].opacity), (60.0, 0.0), "starts at its first values");
    fx.tick(0.15);
    assert!(fx.x(v) > 0.0 && fx.x(v) < 60.0, "{}", fx.x(v));
    fx.tick(0.2);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter));
    assert_eq!((fx.x(v), fx.rt.motion[v].opacity), (0.0, 1.0), "in place");
}

/// `back_exit` puts back what it moved when it ends: host takes the
/// page off screen in that frame, and a page kept for a later open
/// comes back as its file says.
#[test]
fn back_exit_puts_back_what_it_moved() {
    let mut fx = Fx::new(&format!("{SLIDE}View v page_transition=slide {{ Panel p width=10, height=10 }}"));
    let v = fx.node("v");
    fx.frame();
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::BackExit, None));
    fx.tick(0.1);
    assert!(fx.x(v) > 0.0 && fx.rt.motion[v].opacity < 1.0, "on its way out");
    fx.tick(0.15);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::BackExit));
    assert_eq!((fx.x(v), fx.rt.motion[v].opacity), (0.0, 1.0), "as the file says");
}

/// A `forward_exit` leaves the page as its last step has it, under the
/// page that opened. The next enter starts from a page at rest: with an
/// empty enter slot the page shows as its file says.
///
/// Needed because a page whose exit moved it away would else come back
/// still moved away.
#[test]
fn an_enter_starts_from_a_page_at_rest() {
    let src: String = "page_transition away {
        forward_enter { }
        forward_exit  { translate.x to=-80, duration=0.1
                        and scale to=0.5, duration=0.1 }
        back_exit     { }
        back_enter    { }
    }
    View v page_transition=away { Panel p width=10, height=10 }".to_string();
    let mut fx = Fx::new(&src);
    let v = fx.node("v");
    fx.frame();
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None));
    fx.tick(0.2);
    fx.tick(1.0);
    assert_eq!((fx.x(v), fx.rt.motion[v].scale), (-80.0, [0.5, 0.5]), "stays as its last step has it");
    assert!(!fx.rt.play_page_slot(&fx.page, PageSlot::BackEnter, None), "an empty slot plays nothing");
    fx.frame();
    assert_eq!((fx.x(v), fx.rt.motion[v].scale), (0.0, [1.0, 1.0]), "at rest");
}

/// `each page_item` moves the marked boxes that show, in view, one
/// after another in the block's `order=`. A box off the screen, a box
/// that is gone and a box that is not marked take no part.
#[test]
fn each_page_item_moves_the_marked_boxes_in_view() {
    let mut fx = Fx::new(&format!(
        "{ITEMS}View v page_transition=items {{ Scroll s width=fill, height=fill {{ Column c width=fill {{
            Panel high page_item=true, width=50, height=300
            Panel plain width=50, height=100
            Panel low page_item=true, width=50, height=300
            Panel gone page_item=true, width=50, height=50, visibility=gone
            Panel filler width=50, height=200
            Panel off page_item=true, width=50, height=300
        }} }} }}"
    ));
    let (low, high, off, gone, plain, v) = (fx.node("low"), fx.node("high"), fx.node("off"), fx.node("gone"), fx.node("plain"), fx.node("v"));
    fx.frame();
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    assert_eq!((fx.x(high), fx.x(low)), (100.0, 100.0), "each starts at its first value, at once");
    assert_eq!((fx.x(off), fx.x(gone), fx.x(plain), fx.x(v)), (0.0, 0.0, 0.0, 0.0), "the others stay");
    fx.tick(0.1);
    assert!(near(fx.x(high), 50.0) && near(fx.x(low), 100.0), "the upper one first: {} {}", fx.x(high), fx.x(low));
    fx.tick(0.1);
    assert!(near(fx.x(high), 0.0) && near(fx.x(low), 50.0), "{} {}", fx.x(high), fx.x(low));
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter));
    fx.tick(0.15);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter) && near(fx.x(low), 0.0));
}

/// A page that marks no box is one item, its root: every page works
/// with every `page_transition`.
#[test]
fn a_page_with_no_mark_is_one_item() {
    let mut fx = Fx::new(&format!("{ITEMS}View v page_transition=items {{ Panel p width=50, height=50 }}"));
    let (v, p) = (fx.node("v"), fx.node("p"));
    fx.frame();
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    assert_eq!((fx.x(v), fx.x(p)), (100.0, 0.0));
}

/// `stagger_max_total=` is the latest the last item starts: with many
/// items the time between two shrinks.
#[test]
fn stagger_max_total_holds_the_last_items_start() {
    let boxes: String = (0..5).map(|i| format!("Panel p{i} page_item=true, width=50, height=20, margin_top={}\n", i * 30)).collect();
    let mut fx = Fx::new(&format!(
        "page_transition items order=top_down, stagger_by=0.1, stagger_max_total=0.2 {{
            forward_enter {{ each page_item {{ translate.x from=100, to=0, duration=0.2 }} }}
            forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }}
        }}
        View v page_transition=items {{ Layers l width=fill, height=fill {{ {boxes} }} }}"
    ));
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    // Five items, four gaps of 0.05: the last starts at 0.2 and ends at 0.4.
    fx.tick(0.3);
    let last: f32 = fx.x(fx.node("p4"));
    assert!(near(last, 50.0), "{last}");
    fx.tick(0.11);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter));
}

/// `order=from_tap` starts with the item nearest to where the person
/// pressed, and is `top_down` for a page opened with no press.
#[test]
fn order_from_tap_starts_nearest_to_the_press() {
    let src: &str = "page_transition items order=from_tap, stagger_by=0.1 {
            forward_enter { each page_item { translate.x from=100, to=0, duration=0.2 } }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=items { Layers l width=fill, height=fill {
            Panel top page_item=true, width=50, height=50, margin_top=100
            Panel bottom page_item=true, width=50, height=50, margin_top=600
        } }";
    let mut fx = Fx::new(src);
    let (top, bottom) = (fx.node("top"), fx.node("bottom"));
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, Some(PointEpx { x: Epx(25.0), y: Epx(700.0) }));
    fx.tick(0.1);
    assert!(near(fx.x(bottom), 50.0) && near(fx.x(top), 100.0), "{} {}", fx.x(bottom), fx.x(top));
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    assert!(near(fx.x(top), 50.0) && near(fx.x(bottom), 100.0), "{} {}", fx.x(top), fx.x(bottom));
}

/// The rows a `repeat` makes are items like any other box: the items
/// are found when the slot plays, not when the page is built.
#[test]
fn the_rows_of_a_repeat_are_items() {
    let mut fx = Fx::new(&format!("{ITEMS}View v page_transition=items {{ Column c width=fill {{ repeat rows {{ Panel row page_item=true, width=fill, height=40 }} }} }}"));
    let rows = fx.node("rows");
    fx.rt.set_count(&mut fx.page, rows, 3);
    fx.frame();
    let made: Vec<NodeId> = fx.rt.items(&fx.page, rows).to_vec();
    assert_eq!(made.len(), 3);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    assert!(near(fx.x(made[0]), 50.0) && near(fx.x(made[1]), 100.0) && near(fx.x(made[2]), 100.0), "{} {} {}", fx.x(made[0]), fx.x(made[1]), fx.x(made[2]));
}

/// A page that has had no frame does not know where its boxes are: its
/// `each page_item` starts in its first frame, before that frame is
/// drawn, so no item shows at rest first.
#[test]
fn a_new_pages_items_start_in_its_first_frame() {
    let mut fx = Fx::new(&format!("{ITEMS}View v page_transition=items {{ Layers l width=fill, height=fill {{ Panel p page_item=true, width=50, height=50 }} }}"));
    let p = fx.node("p");
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter), "it waits for the first frame");
    fx.frame();
    assert_eq!(fx.x(p), 100.0, "at its first value in the first frame");
    fx.tick(0.25);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter) && near(fx.x(p), 0.0));
}

/// Host ends the slots that play in one call, when the person goes on
/// while a transition plays: the page is where the slot's last step
/// has it, and an anim of the page's own stays where it was.
#[test]
fn a_host_ends_the_playing_slots_at_once() {
    let mut fx = Fx::new(&format!("{SLIDE}anim other {{ p.translate.y to=40, duration=1 }}\nView v page_transition=slide {{ Panel p width=10, height=10 }}"));
    let (v, p) = (fx.node("v"), fx.node("p"));
    let other: StrId = fx.page.intern_lookup("other");
    fx.frame();
    fx.rt.play_id(&fx.page, other, gogo_ui::anim::Finish::Nothing);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    let y_before: f32 = fx.rt.motion[p].translate.y.0;
    fx.rt.end_page_slots_now(&mut fx.page);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter));
    assert_eq!((fx.x(v), fx.rt.motion[v].opacity), (0.0, 1.0), "arrived");
    assert_eq!(fx.rt.motion[p].translate.y.0, y_before, "no time passed for the page's own anim");
    assert!(fx.rt.is_playing_id(other));
}

/// One turn of a page's draw list: angle about the vertical line, hinge,
/// camera, its distance, and whether clips turn.
type Turn = (f32, (Epx, Epx), (Epx, Epx), Epx, bool);

/// The turns in a page's draw list, in the list's order.
fn turns(draws: &[Draw]) -> Vec<Turn> {
    draws.iter().filter_map(|d| if let Draw::TurnPush { rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned, .. } = d { Some((*rotate_y, (*hinge_x, *hinge_y), (*eye_x, *eye_y), *focal, *is_clip_turned)) } else { None }).collect()
}

/// The items of a page turn under one camera, in front of the page's
/// center, about the block's `pivot_page` point of the page. What cuts
/// an item at rest turns with it.
///
/// Red when each item gets a camera of its own (a column of rows would
/// look like separate doors), or the hinge is the item's own pivot.
#[test]
fn items_turn_about_the_pages_point_under_the_pages_camera() {
    let src = "page_transition feather pivot_page=0x0.5, order=top_down, stagger_by=0.1 {
            forward_enter { each page_item { rotate.y from=-48, to=0, duration=0.2, easing=linear } }
            forward_exit { each page_item { rotate.y to=80, duration=0.2, easing=linear } }
            back_exit { }\n back_enter { }
        }
        View v page_transition=feather { Column c halign=right, width=100 {
            Panel a page_item=true, width=100, height=50
            Panel b page_item=true, width=100, height=50
        } }";
    let mut fx = Fx::new(src);
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let found = turns(&fx.draws);
    assert_eq!(found.len(), 1, "the second item waits its turn: {found:?}");
    let (angle, hinge, eye, focal, is_clip_turned) = found[0];
    assert!(near(angle, 40.0), "{angle}");
    assert_eq!(hinge, (Epx(0.0), Epx(400.0)), "the middle of the page's left edge, not the item's");
    assert_eq!(eye, (Epx(200.0), Epx(400.0)), "the page's center");
    assert!((focal - gogo_ui::draw::swing_focal(Epx(800.0))).abs() < Epx(1e-3) && is_clip_turned, "{focal:?}");
    fx.tick(0.1);
    let found = turns(&fx.draws);
    assert_eq!(found.len(), 2);
    assert_eq!((found[0].2, found[1].2), ((Epx(200.0), Epx(400.0)), (Epx(200.0), Epx(400.0))), "one camera for both");
}

/// A block with no `pivot_page` turns each item about its own pivot,
/// still under the page's camera. A slot played before the page's first
/// layout does the same from its first frame.
///
/// Red when the first frame of an opened page is drawn by a camera for
/// each item: the items would jump as the second frame comes.
#[test]
fn items_with_no_page_point_turn_about_their_own_pivot_from_the_first_frame() {
    let src = "page_transition tiles {
            forward_enter { each page_item { rotate.x from=90, to=0, duration=0.2, easing=linear } }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=tiles { Panel a page_item=true, width=100, height=50, halign=left, valign=top }";
    let mut fx = Fx::new(src);
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    fx.frame();
    let first: Vec<Draw> = fx.draws.iter().filter(|d| matches!(d, Draw::TurnPush { .. })).copied().collect();
    let [Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, is_clip_turned, .. }] = first[..] else { panic!("{first:?}") };
    assert!(near(rotate_x, 90.0) && rotate_y == 0.0, "{rotate_x} {rotate_y}");
    assert_eq!((hinge_x, hinge_y), (Epx(50.0), Epx(25.0)), "the item's own center");
    assert_eq!((eye_x, eye_y), (Epx(200.0), Epx(400.0)), "the page's camera, in the first frame too");
    assert!(is_clip_turned);
    fx.tick(0.3);
    assert!(turns(&fx.draws).is_empty(), "flat once it is in place");
}

/// `pivot_item=` turns each item about that point of its own box,
/// whatever the box's `pivot=` says, under the page's one camera, from
/// the first frame on.
///
/// Red when the hinge is the item's own `pivot=` or a point of the page.
#[test]
fn each_item_turns_about_the_blocks_point_of_its_own_box() {
    let src = "page_transition domino pivot_item=0.5x1 {
            forward_enter { each page_item { rotate.x from=90, to=0, duration=0.2, easing=linear } }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=domino {
            Panel a page_item=true, width=100, height=50, halign=left, valign=top
            Panel b page_item=true, width=100, height=50, halign=right, valign=bottom, pivot=0x0
        }";
    let mut fx = Fx::new(src);
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    fx.frame();
    let hinges: Vec<((Epx, Epx), (Epx, Epx))> = turns(&fx.draws).iter().map(|turn| (turn.1, turn.2)).collect();
    let camera: (Epx, Epx) = (Epx(200.0), Epx(400.0));
    assert_eq!(hinges, [((Epx(50.0), Epx(50.0)), camera), ((Epx(350.0), Epx(800.0)), camera)], "the middle of each item's bottom edge, one camera");
    fx.tick(0.1);
    assert_eq!(turns(&fx.draws).iter().map(|turn| turn.1).collect::<Vec<(Epx, Epx)>>(), [(Epx(50.0), Epx(50.0)), (Epx(350.0), Epx(800.0))], "in a later frame too");
}

/// `every_other_item=mirrored`: the second item in the block's order
/// plays the slot as its mirror image left to right. It turns the other
/// way about the page's other edge and moves the other way.
///
/// Red when both items turn about the left edge, or the same way.
#[test]
fn every_other_item_plays_the_mirror_image() {
    let src = "page_transition zipper pivot_page=0x0.5, order=top_down, every_other_item=mirrored {
            forward_enter { }
            forward_exit { each page_item {
                rotate.y to=80, duration=0.2, easing=linear
                and translate.x to=40, duration=0.2, easing=linear
            } }
            back_exit { }\n back_enter { }
        }
        View v page_transition=zipper { Column c {
            Panel a page_item=true, width=100, height=50
            Panel b page_item=true, width=100, height=50
            Panel c3 page_item=true, width=100, height=50
        } }";
    let mut fx = Fx::new(src);
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let found: Vec<(f32, Epx)> = turns(&fx.draws).iter().map(|turn| (turn.0, turn.1.0)).collect();
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(near(found[0].0, 40.0) && near(found[1].0, -40.0) && near(found[2].0, 40.0), "the second turns the other way: {found:?}");
    assert_eq!((found[0].1, found[1].1, found[2].1), (Epx(0.0), Epx(400.0), Epx(0.0)), "the second about the page's right edge");
    let moved: Vec<f32> = ["a", "b", "c3"].iter().map(|name| fx.rt.motion[fx.node(name)].translate.x.0).collect();
    assert!(near(moved[0], 20.0) && near(moved[1], -20.0) && near(moved[2], 20.0), "the second moves the other way: {moved:?}");
}

/// A block takes one of `pivot_page=` and `pivot_item=`, and
/// `every_other_item=` takes `mirrored`.
#[test]
fn the_words_for_an_items_point_and_its_mirror_image() {
    let all = "forward_enter { }\n forward_exit { }\n back_exit { }\n back_enter { }";
    let page = "View v { Label l text=\"x\" }";
    assert!(codes(&format!("page_transition t pivot_item=0.5x1, every_other_item=mirrored {{ {all} }}\n{page}")).is_empty());
    let both: String = messages(&format!("page_transition t pivot_page=0x0.5, pivot_item=0.5x1 {{ {all} }}\n{page}"));
    assert!(both.contains("G4009") && both.contains("not both"), "{both}");
    let far: String = messages(&format!("page_transition t pivot_item=2x0 {{ {all} }}\n{page}"));
    assert!(far.contains("G4009") && far.contains("each side 0 to 1"), "{far}");
    let word: String = messages(&format!("page_transition t every_other_item=sometimes {{ {all} }}\n{page}"));
    assert!(word.contains("G4009") && word.contains("`mirrored`"), "{word}");
}

/// A bare step turns the whole page about the block's point, and a
/// turn outside a `page_transition` keeps a camera of its own.
#[test]
fn a_bare_step_turns_the_whole_page() {
    let src = "page_transition turnstile pivot_page=0x0.5 {
            forward_enter { rotate.y from=-48, to=0, duration=0.2, easing=linear }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        anim nod { a.rotate.y from=0, to=30, duration=0.2, easing=linear }
        View v page_transition=turnstile { Panel a width=100, height=50, halign=left, valign=top }";
    let mut fx = Fx::new(src);
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    let found = turns(&fx.draws);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(near(found[0].0, -24.0) && found[0].1 == (Epx(0.0), Epx(400.0)) && found[0].4, "{found:?}");
    fx.tick(0.2);
    let nod = fx.page.intern_lookup("nod");
    fx.rt.play_id(&fx.page, nod, gogo_ui::Finish::Nothing);
    fx.tick(0.1);
    let found = turns(&fx.draws);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(near(found[0].0, 15.0) && found[0].2 == (Epx(50.0), Epx(25.0)) && !found[0].4, "the box's own camera, and its clips stay straight: {found:?}");
}

/// A turn of 40 degrees under a camera `field_of_view` degrees wide, for
/// the camera's distance in the draw list.
fn page_turned_under(field_of_view: &str) -> Fx {
    let mut fx = Fx::new(&format!(
        "page_transition turnstile pivot_page=0x0.5{field_of_view} {{
            forward_enter {{ rotate.y from=80, to=0, duration=0.2, easing=linear }}
            forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }}
        }}
        View v page_transition=turnstile {{ Panel a width=100, height=50 }}"
    ));
    fx.frame();
    fx
}

/// `field_of_view=` on a block's line is how wide the camera sees the
/// boxes the block turns: 90 degrees puts it half the page's height
/// away, and no word leaves the 57 degrees of Windows Phone. A number
/// outside 1 to 170 is refused.
///
/// Red when the word does not reach the turn that is drawn.
#[test]
fn field_of_view_sets_the_camera_of_a_blocks_turns() {
    for (written, degrees) in [("", 57.0), (", field_of_view=90", 90.0), (", field_of_view=20", 20.0)] {
        let mut fx = page_turned_under(written);
        fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
        fx.tick(0.1);
        let found = turns(&fx.draws);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!((found[0].3 - gogo_ui::draw::focal_for(Epx(800.0), degrees)).abs() < Epx(1e-3), "`{written}`: {:?}", found[0].3);
    }
    assert!((gogo_ui::draw::focal_for(Epx(800.0), 90.0) - Epx(400.0)).abs() < Epx(1e-3));
    for wrong in ["0.5", "171", "wide"] {
        let said: String = messages(&format!("page_transition t field_of_view={wrong} {{ forward_enter {{ }}\n forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\nView v {{ }}"));
        assert!(said.contains("G4009: `field_of_view=` is how wide the camera sees a box that turns, in degrees, 1 to 170"), "{wrong}: {said}");
    }
}

/// What a tool turns on top of the blocks' numbers
/// (`Runtime::set_page_transition_tuning`): its field of view takes the
/// place of the block's, and its stagger scale stretches both the time
/// between two items and the latest start of the last one.
///
/// Red when a number of the tuning does not reach the slot that plays.
#[test]
fn a_tools_tuning_goes_on_top_of_the_blocks_numbers() {
    use gogo_ui::PageTransitionTuning;
    let mut fx = page_turned_under(", field_of_view=90");
    fx.rt.set_page_transition_tuning(PageTransitionTuning { field_of_view_deg: Some(30.0), ..PageTransitionTuning::default() });
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    assert!((turns(&fx.draws)[0].3 - gogo_ui::draw::focal_for(Epx(800.0), 30.0)).abs() < Epx(1e-3));

    // Five items, 0.1 s apart as written, the last no later than 0.2 s:
    // 0.05 s apart. Twice as far: 0.1 s apart, the last at 0.4 s.
    let boxes: String = (0..5).map(|i| format!("Panel p{i} page_item=true, width=50, height=20, margin_top={}\n", i * 30)).collect();
    let src: String = format!(
        "page_transition items order=top_down, stagger_by=0.1, stagger_max_total=0.2 {{
            forward_enter {{ each page_item {{ translate.x from=100, to=0, duration=0.2 }} }}
            forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }}
        }}
        View v page_transition=items {{ Layers l width=fill, height=fill {{ {boxes} }} }}"
    );
    let mut fx = Fx::new(&src);
    fx.frame();
    fx.rt.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 2.0, ..PageTransitionTuning::default() });
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.2);
    let (second, last): (f32, f32) = (fx.x(fx.node("p1")), fx.x(fx.node("p4")));
    assert!(near(second, 50.0) && near(last, 100.0), "the second started at 0.1 s, the last has not: {second} {last}");
    fx.tick(0.3);
    let last: f32 = fx.x(fx.node("p4"));
    assert!(near(last, 50.0), "the last started at 0.4 s: {last}");

    // No stagger: every item starts with the slot.
    let mut fx = Fx::new(&src);
    fx.frame();
    fx.rt.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 0.0, ..PageTransitionTuning::default() });
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.tick(0.1);
    let (first, last): (f32, f32) = (fx.x(fx.node("p0")), fx.x(fx.node("p4")));
    assert!(near(first, 50.0) && near(last, 50.0), "{first} {last}");
}

/// `MotionSetting::AtSpeed` plays a page's slots faster or slower than
/// written, and leaves other anims as they are: at half the speed a slot
/// is as far after 0.3 s as it is after 0.15 s as written. A speed of
/// zero plays no page transition, as `Off`.
///
/// Red when the speed does not reach a slot's clock, or reaches the clock
/// of an anim that is no page transition.
#[test]
fn at_speed_plays_the_slots_slower_and_other_anims_as_written() {
    use gogo_ui::{MotionSetting, MotionSettings, OsMotion};
    let src: String = format!("{SLIDE}anim nudge {{ p.translate.x from=0, to=100, duration=0.2, easing=linear }}\nView v page_transition=slide {{ Panel p width=10, height=10 }}");
    let mut as_written = Fx::new(&src);
    let mut at_half = Fx::new(&src);
    at_half.rt.set_motion(&at_half.page, MotionSettings { page_transitions: MotionSetting::AtSpeed(0.5), other_anims: MotionSetting::On }, OsMotion::Full);
    let (v, p) = (as_written.node("v"), as_written.node("p"));
    let nudge = as_written.page.intern_lookup("nudge");
    for fx in [&mut as_written, &mut at_half] {
        fx.frame();
        assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
        fx.rt.play_id(&fx.page, nudge, gogo_ui::Finish::Nothing);
    }
    as_written.tick(0.15);
    at_half.tick(0.1);
    assert!(near(at_half.x(p), 50.0), "the anim plays as written: {}", at_half.x(p));
    at_half.tick(0.2);
    assert!(near(as_written.x(v), at_half.x(v)) && as_written.x(v) > 0.0, "{} as written after 0.15 s, {} at half the speed after 0.3 s", as_written.x(v), at_half.x(v));
    assert!(at_half.rt.is_page_slot_playing(&at_half.page, PageSlot::ForwardEnter));
    at_half.tick(0.31);
    assert!(!at_half.rt.is_page_slot_playing(&at_half.page, PageSlot::ForwardEnter) && at_half.x(v) == 0.0);

    let mut stopped = Fx::new(&src);
    stopped.rt.set_motion(&stopped.page, MotionSettings { page_transitions: MotionSetting::AtSpeed(0.0), other_anims: MotionSetting::On }, OsMotion::Full);
    assert!(!stopped.rt.plays_page_transitions() && at_half.rt.plays_page_transitions());
}

/// Code picks the block a page plays by the block's name: the variant of
/// the file's `enum PageTransition`, or the name as text.
#[test]
fn code_picks_the_block_a_page_plays() {
    let mut fx = Fx::new(&format!("{SLIDE}{ITEMS}View v page_transition=slide {{ Panel p width=10, height=10 }}"));
    assert_eq!(fx.page.str(fx.rt.page_transition(&fx.page).expect("the root names one").name), "slide");
    fx.rt.set_page_transition(&mut fx.page, "items");
    assert_eq!(fx.page.str(fx.rt.page_transition(&fx.page).expect("code picked one").name), "items");
}

/// A debug build stops at a block the page's file does not see: the
/// file lacks the `uses` line for the file that writes it.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "page `v` does not see `page_transition wipe`: its file needs a `uses` line for the file that writes the block")]
fn a_block_the_page_does_not_see_stops_a_debug_build() {
    let mut fx = Fx::new(&format!("{SLIDE}View v page_transition=slide {{ Panel p width=10, height=10 }}"));
    fx.rt.set_page_transition(&mut fx.page, "wipe");
}

/// The build writes the blocks of a file many pages use once, as the
/// file's own module with `enum PageTransition`: code names a block the
/// same way on every page. A page's own blocks stay in the page's
/// module.
///
/// Red when each page gets an enum of its own for the blocks it uses:
/// code would need one name for the same block on each page.
#[test]
fn a_file_of_blocks_gets_one_enum_for_the_pages_that_use_it() {
    let dir = std::env::temp_dir().join(format!("gogo_page_transition_build_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ui = dir.join("ui");
    std::fs::create_dir_all(&ui).unwrap();
    let out = dir.join("pages.rs");
    let block = |name: &str| format!("page_transition {name} {{\n    forward_enter {{ opacity from=0, to=1, duration=0.2 }}\n    forward_exit {{ }}\n    back_exit {{ }}\n    back_enter {{ }}\n}}\n");
    std::fs::write(ui.join("effects.gogo"), format!("{}{}", block("slide"), block("turn_in"))).unwrap();
    std::fs::write(ui.join("people.gogo"), format!("uses \"effects.gogo\"\n{}View people page_transition=slide {{\n    Panel photo width=40, height=40\n}}\n", block("own_way"))).unwrap();
    std::fs::write(ui.join("person.gogo"), "uses \"effects.gogo\"\nView person page_transition=turn_in {\n    Panel photo width=200, height=200\n}\n").unwrap();
    let built = gogo_ui::build_pages(&ui, &out, gogo_ui::BuildOptions::new(&dir));
    let source: String = std::fs::read_to_string(&out).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&dir);
    built.expect("the three files build");
    let enums: Vec<&str> = source.split("pub enum PageTransition {").skip(1).map(|after| after.split('}').next().unwrap_or("").trim()).collect();
    assert_eq!(enums.len(), 2, "one for the page's own block, one for the file's: {enums:?}");
    assert!(enums.contains(&"OwnWay,") && enums.iter().any(|variants| variants.split_whitespace().collect::<Vec<&str>>() == ["Slide,", "TurnIn,"]), "{enums:?}");
    let file_module: &str = source.split("pub mod effects {").nth(1).expect("the file's module");
    assert!(file_module.contains("PageTransition::TurnIn => \"turn_in\""), "a variant gives the block's name as the file writes it");
}

/// The box each `Draw::Quad` of a draw list fills, in the list's order.
fn quads(draws: &[Draw]) -> Vec<RectEpx> {
    draws.iter().filter_map(|d| if let Draw::Quad { rect, .. } = d { Some(*rect) } else { None }).collect()
}

fn near_rect(got: RectEpx, want: RectEpx) -> bool {
    [(got.x, want.x), (got.y, want.y), (got.w, want.w), (got.h, want.h)].iter().all(|(got, want)| (*got - *want).abs() < Epx(0.01))
}

/// `translate.z` brings an item toward the person: half way to the
/// page's camera it is drawn twice as large, and twice as far from the
/// point the camera is in front of, the page's center. It is still a
/// flat box, so its draw list has no turn.
///
/// Red when the word moves nothing, or the box grows about its own
/// middle (the items of a page would not spread as they come nearer).
#[test]
fn an_item_nearer_the_camera_is_larger_and_further_from_the_pages_center() {
    let camera: f32 = gogo_ui::draw::swing_focal(Epx(800.0)).0;
    let src = format!(
        "page_transition near {{
            forward_exit {{ each page_item {{ translate.z to={camera}, duration=0.2, easing=linear }} }}
            forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }}
        }}
        View v page_transition=near {{ Panel a page_item=true, width=100, height=50, halign=left, valign=top, background=#FF0000 }}"
    );
    let mut fx = Fx::new(&src);
    fx.frame();
    assert_eq!(quads(&fx.draws), [RectEpx::new(0.0, 0.0, 100.0, 50.0)], "at rest");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let found = quads(&fx.draws);
    // Its middle 50x25 is 150 left of the page's center 200x400 and 375
    // above it; twice as far out is -100x-350.
    assert!(found.len() == 1 && near_rect(found[0], RectEpx::new(-200.0, -400.0, 200.0, 100.0)), "{found:?}");
    assert!(turns(&fx.draws).is_empty(), "a box that only comes nearer stays flat");
}

/// `pivot_depth=` puts the point a page turns about behind the page, in
/// widths of the page: at 0.5, with `pivot_page=0.5x0.5`, the page is
/// one face of a cube that turns about its middle. An eighth of a turn
/// takes the face's middle 0.5 x sin 45 widths to the right and
/// 0.5 x (1 - cos 45) widths away, so it is drawn smaller.
///
/// Red when the page turns about a point on itself, as a door about
/// its middle: its middle would stay where it is.
#[test]
fn pivot_depth_turns_a_page_as_a_face_of_a_cube() {
    let src = "page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5 {
            forward_exit { rotate.y to=90, duration=0.2, easing=linear }
            forward_enter { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=cube, background=#FF0000 { }";
    let mut fx = Fx::new(src);
    fx.frame();
    assert_eq!(quads(&fx.draws), [VIEW], "at rest");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let camera: f32 = gogo_ui::draw::swing_focal(Epx(800.0)).0;
    let (aside, away): (f32, f32) = (200.0 * 45f32.to_radians().sin(), 200.0 * (1.0 - 45f32.to_radians().cos()));
    let smaller: f32 = camera / (camera + away);
    let middle_x: f32 = 200.0 + aside * smaller;
    let found = quads(&fx.draws);
    assert!(found.len() == 1 && near_rect(found[0], RectEpx::new(middle_x - 200.0 * smaller, 400.0 - 400.0 * smaller, 400.0 * smaller, 800.0 * smaller)), "{found:?}");
    let found = turns(&fx.draws);
    let [(angle, hinge, eye, _, _)] = found[..] else { panic!("{found:?}") };
    assert!(near(angle, 45.0), "{angle}");
    assert!((hinge.0 - Epx(middle_x)).abs() < Epx(0.01) && hinge.1 == Epx(400.0), "the turn is about the face's middle, where it is drawn: {hinge:?}");
    assert_eq!(eye, (Epx(200.0), Epx(400.0)), "the camera stays in front of the page's center");
}

/// A slot played before the page's first frame has the hinge behind
/// the page in that frame too: a quarter turn away, the hinge is drawn
/// half a page's width to the right of the page's middle, and smaller.
///
/// Red when a new page's first frame turns its items about a point on
/// the page: they would jump as the second frame comes.
#[test]
fn pivot_depth_is_in_a_new_pages_first_frame() {
    let src = "page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5 {
            forward_enter { each page_item { rotate.y from=90, to=0, duration=0.2, easing=linear } }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=cube { Panel a page_item=true, width=100, height=50, halign=left, valign=top }";
    let mut fx = Fx::new(src);
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    fx.frame();
    let camera: f32 = gogo_ui::draw::swing_focal(Epx(800.0)).0;
    let found = turns(&fx.draws);
    let [(angle, hinge, _, _, _)] = found[..] else { panic!("{found:?}") };
    assert!(near(angle, 90.0), "{angle}");
    assert!((hinge.0 - Epx(200.0 + 200.0 * camera / (camera + 200.0))).abs() < Epx(0.01), "{hinge:?}");
}

/// `back_side=hidden`: a page the camera sees from behind is not drawn.
/// The side face of a cube 400 wide, seen by a camera 737 in front of
/// its near face, shows its back from 78 degrees on. With no word the
/// page is drawn there, as a mirror image.
///
/// Red when the word hides nothing (the page that leaves a cube is
/// drawn mirrored over the one that comes), or hides the page while
/// its front still shows.
#[test]
fn back_side_hidden_draws_no_page_seen_from_behind() {
    let cube = |words: &str| -> Fx {
        let mut fx = Fx::new(&format!(
            "page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5{words} {{
                forward_exit {{ rotate.y to=90, duration=0.2, easing=linear }}
                forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }}
            }}
            View v page_transition=cube, background=#FF0000 {{ }}"
        ));
        fx.frame();
        fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
        fx
    };
    let mut hidden = cube(", back_side=hidden");
    hidden.tick(0.16);
    assert_eq!((quads(&hidden.draws).len(), turns(&hidden.draws).len()), (1, 1), "at 72 degrees its front shows");
    hidden.tick(0.02);
    assert!(hidden.draws.is_empty(), "at 81 degrees the camera is behind it: {:?}", hidden.draws);
    let mut shown = cube("");
    shown.tick(0.18);
    assert_eq!(quads(&shown.draws).len(), 1, "with no word it is drawn");
    assert_eq!(quads(&cube(", back_side=shown").draws).len(), 1);
    assert!(messages("page_transition cube back_side=maybe { forward_enter { }\n forward_exit { }\n back_exit { }\n back_enter { } }\nView v page_transition=cube { }").contains("G4009: `back_side=` takes `hidden` or `shown`"));
}

/// A page 400 by 800 whose `forward_exit` turns four strips of it away,
/// left to right and 0.1 s apart, and darkens them; its `forward_enter`
/// turns six rows in.
const BLINDS: &str = "page_transition blinds order=left_right, stagger_by=0.1 {
        forward_exit { each page_strip columns=4 {
            rotate.y to=90, duration=0.2, easing=linear
            and brightness to=0.5, duration=0.2, easing=linear
        } }
        forward_enter { each page_strip rows=6 { rotate.x from=-90, to=0, duration=0.2, easing=linear } }
        back_exit { }\n back_enter { }
    }
    View v page_transition=blinds, background=#FF0000 { }";

/// The strips of a draw list: each one's box, the part of the picture
/// it shows, and its tint.
fn strips(draws: &[Draw]) -> Vec<(RectEpx, [f32; 4], [u8; 4])> {
    draws.iter().filter_map(|d| if let Draw::Image { rect, window: Some(window), tint, .. } = d { Some((*rect, *window, tint.0)) } else { None }).collect()
}

/// `each page_strip columns=4` shows the page as a picture of itself,
/// cut into four strips that the slot's steps move one after another.
/// Host makes the picture when the runtime asks, and draws
/// `page_strip_draws` in the page's place.
///
/// Red when the strips show the whole picture each, turn about the
/// page's middle and not their own, or all start at once.
#[test]
fn each_page_strip_shows_the_page_as_strips_of_its_picture() {
    let mut fx = Fx::new(BLINDS);
    fx.frame();
    let mut shown: Vec<Draw> = Vec::new();
    assert!(!fx.rt.has_page_strips() && !fx.rt.page_strips_want_picture());
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    assert!(fx.rt.page_strips_want_picture(), "host is asked for a picture of the page");
    assert!(!fx.rt.page_strip_draws(&fx.page, &mut shown) && shown.is_empty(), "the page is drawn as it is until host has the picture");
    // A picture at two pixels for each epx.
    let picture = gogo_ui::ImageKey::new(7);
    fx.rt.set_page_strip_picture(picture, gogo_ui::WholeSizePx::new(800, 1600));
    assert!(!fx.rt.page_strips_want_picture() && fx.rt.has_page_strips());
    fx.tick(0.1);
    assert!(fx.rt.page_strip_draws(&fx.page, &mut shown), "the strips are drawn in the page's place");
    let found = strips(&shown);
    assert_eq!(found.len(), 4);
    assert!(shown.iter().all(|d| !matches!(d, Draw::Image { image, .. } if *image != picture)));
    // Half of the first strip's 0.2 s: 45 degrees, and three quarters as
    // light. The second starts now, the others wait.
    assert_eq!(found[0], (RectEpx::new(0.0, 0.0, 100.0, 800.0), [0.0, 0.0, 200.0, 1600.0], [191, 191, 191, 255]));
    assert_eq!(found[1], (RectEpx::new(100.0, 0.0, 100.0, 800.0), [200.0, 0.0, 200.0, 1600.0], [255, 255, 255, 255]));
    assert_eq!(found[3].0, RectEpx::new(300.0, 0.0, 100.0, 800.0));
    let turned = turns(&shown);
    let [(angle, hinge, eye, _, _)] = turned[..] else { panic!("one strip turns: {turned:?}") };
    assert!(near(angle, 45.0), "{angle}");
    assert_eq!((hinge, eye), ((Epx(50.0), Epx(400.0)), (Epx(200.0), Epx(400.0))), "about the strip's own middle, under the page's camera");
    assert!(matches!(shown[..], [Draw::TurnPush { .. }, Draw::Image { .. }, Draw::TurnPop, Draw::Image { .. }, Draw::Image { .. }, Draw::Image { .. }]), "{shown:?}");
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
    // The fourth strip starts at 0.3 s and ends at 0.5 s.
    fx.tick(0.3);
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
    fx.tick(0.15);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
    fx.rt.page_strip_draws(&fx.page, &mut shown);
    assert!(fx.rt.has_page_strips() && turns(&shown).len() == 4 && turns(&shown).iter().all(|turn| near(turn.0, 90.0)), "a page that left stays as its last step has it");
    // The next slot asks for a picture of its own: the page may have
    // changed while another page covered it.
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    assert!(fx.rt.page_strips_want_picture() && !fx.rt.page_strip_draws(&fx.page, &mut shown), "a new play, a new picture");
    fx.rt.rest_page_slots();
    assert!(!fx.rt.page_strip_draws(&fx.page, &mut shown) && !fx.rt.has_page_strips() && shown.is_empty(), "at rest the page is drawn as it is");
}

/// `rows=6` cuts the page into strips one under another, top first. A
/// page that came in as strips is drawn as it is once the slot ends.
///
/// Red when the page stays a picture after it is in place: nothing on
/// it would change or take a press's look.
#[test]
fn page_strips_in_rows_end_with_the_page_as_it_is() {
    let mut fx = Fx::new(BLINDS);
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.rt.set_page_strip_picture(gogo_ui::ImageKey::new(7), gogo_ui::WholeSizePx::new(400, 800));
    fx.tick(0.05);
    let mut shown: Vec<Draw> = Vec::new();
    fx.rt.page_strip_draws(&fx.page, &mut shown);
    let found = strips(&shown);
    assert_eq!(found.len(), 6);
    let (first, second) = (found[0], found[1]);
    assert!(near_rect(first.0, RectEpx::new(0.0, 0.0, 400.0, 800.0 / 6.0)) && near_rect(second.0, RectEpx::new(0.0, 800.0 / 6.0, 400.0, 800.0 / 6.0)), "{first:?} {second:?}");
    assert!((second.1[1] - 800.0 / 6.0).abs() < 0.01 && second.1[2] == 400.0, "the second row's part of the picture: {:?}", second.1);
    fx.tick(2.0);
    assert!(!fx.rt.page_strip_draws(&fx.page, &mut shown) && !fx.rt.has_page_strips() && shown.is_empty());
}

/// A strip that is not to be seen is not drawn, and the page is still
/// shown as its strips: host draws nothing in its place. Here every
/// strip starts at no opacity, as those of a page that comes do while
/// the page that goes still turns.
///
/// Red when host is told to draw the page's own list: the page that
/// comes would stand whole over the one that turns away.
#[test]
fn a_page_whose_strips_are_all_hidden_is_still_drawn_as_strips() {
    let mut fx = Fx::new("page_transition blinds {
            forward_enter { each page_strip columns=4, offset=0.3 { opacity from=0, to=1, duration=0.1, easing=linear } }
            forward_exit { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=blinds, background=#FF0000 { }");
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.rt.set_page_strip_picture(gogo_ui::ImageKey::new(7), gogo_ui::WholeSizePx::new(400, 800));
    fx.tick(0.1);
    let mut shown: Vec<Draw> = vec![Draw::TurnPop];
    assert!(fx.rt.page_strip_draws(&fx.page, &mut shown), "shown as strips");
    assert!(shown.is_empty(), "and none of them is to be seen yet: {shown:?}");
    fx.tick(0.25);
    assert!(fx.rt.page_strip_draws(&fx.page, &mut shown) && strips(&shown).len() == 4);
}

/// With page transitions off a page is not shown as strips: it is
/// drawn as it is. And the words of `each page_strip` are checked.
#[test]
fn page_strips_with_transitions_off_and_their_words() {
    let mut fx = Fx::new(BLINDS);
    fx.frame();
    fx.rt.set_motion(&fx.page, gogo_ui::anim::MotionSettings { page_transitions: gogo_ui::anim::MotionSetting::Off, other_anims: gogo_ui::anim::MotionSetting::On }, gogo_ui::anim::OsMotion::Full);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    assert!(!fx.rt.has_page_strips() && !fx.rt.page_strips_want_picture());

    let block = |each: &str| format!("page_transition blinds {{ forward_exit {{ {each} }}\n forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\nView v page_transition=blinds {{ }}");
    assert!(codes(&block("each page_strip columns=8 { rotate.y to=90, duration=0.2 }")).is_empty());
    assert!(codes(&block("each page_strip rows=2 as $strip { rotate.x to=10 * $strip.index, duration=0.2 }")).is_empty(), "{}", messages(&block("each page_strip rows=2 as $strip { rotate.x to=10 * $strip.index, duration=0.2 }")));
    for wrong in ["each page_strip { rotate.y to=90, duration=0.2 }", "each page_strip columns=8, rows=6 { rotate.y to=90, duration=0.2 }", "each page_strip columns=1 { rotate.y to=90, duration=0.2 }", "each page_strip columns=2.5 { rotate.y to=90, duration=0.2 }", "each page_strip columns=33 { rotate.y to=90, duration=0.2 }"] {
        assert!(messages(&block(wrong)).contains("G4010: `each page_strip` says how the page is cut"), "{wrong}: {}", messages(&block(wrong)));
    }
    assert!(messages(&block("each page_item { opacity to=0, duration=0.2 }\n and each page_strip columns=4 { rotate.y to=90, duration=0.2 }")).contains("G4010: a slot takes one `each page_item` or one `each page_strip`"));
}

/// `translate.z` in an anim of the page's own comes toward a camera in
/// front of the box's own middle: the box grows about its middle.
/// `pivot_depth=` takes a number from 0 to 10.
#[test]
fn translate_z_outside_a_page_transition_and_the_words_of_pivot_depth() {
    let camera: f32 = gogo_ui::draw::swing_focal(Epx(100.0)).0;
    let mut fx = Fx::new(&format!(
        "View v {{ Panel a width=100, height=50, halign=left, valign=top, background=#FF0000 }}
        anim pop {{ a.translate.z to={camera}, duration=0.2, easing=linear }}"
    ));
    fx.frame();
    let pop: StrId = fx.page.intern_lookup("pop");
    fx.rt.play_id(&fx.page, pop, gogo_ui::anim::Finish::Nothing);
    fx.tick(0.1);
    let found = quads(&fx.draws);
    assert!(found.len() == 1 && near_rect(found[0], RectEpx::new(-50.0, -25.0, 200.0, 100.0)), "twice as large about its middle 50x25: {found:?}");

    let block = |header: &str| format!("page_transition cube {header} {{ forward_enter {{ }}\n forward_exit {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\nView v page_transition=cube {{ }}");
    assert!(codes(&block("pivot_depth=0.5")).is_empty());
    assert_eq!(codes(&block("pivot_depth=-1")), ["G4009"]);
    assert_eq!(codes(&block("pivot_depth=wide")), ["G4009"]);
}

/// Three boxes of a page, each 50 wide and 20 high, with their middles
/// at 360x660 for `far`, 60x260 for `near` and 160x260 for `beside`,
/// and a slot whose `each page_item` holds `steps`.
fn page_of_three(header: &str, steps: &str) -> Fx {
    page_of_three_with(header, "", steps)
}

/// `page_of_three`, with `each_words` on the slot's `each page_item`
/// line.
fn page_of_three_with(header: &str, each_words: &str, steps: &str) -> Fx {
    let mut fx = Fx::new(&format!(
        "page_transition burst {header} {{
            forward_exit {{ each page_item {each_words} as $item {{ {steps} }} }}
            forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }}
        }}
        View v page_transition=burst {{ Layers l width=fill, height=fill {{
            Panel far page_item=true, width=50, height=20, halign=left, valign=top, margin_left=335, margin_top=650
            Panel near page_item=true, width=50, height=20, halign=left, valign=top, margin_left=35, margin_top=250
            Panel beside page_item=true, width=50, height=20, halign=left, valign=top, margin_left=135, margin_top=250
        }} }}"
    ));
    fx.frame();
    fx
}

/// A step's number may be a calculation that reads the item the step
/// moves, by the name the `each` line gives it: its place in the order
/// and how many items there are.
///
/// Red when every item gets the same number.
#[test]
fn a_steps_number_is_worked_out_for_each_item() {
    let mut fx = page_of_three("order=top_down", "translate.x to=10 * $item.index + $item.count, duration=0.2");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.25);
    // Top down: `near` and `beside` share a top, and the left one goes
    // first; `far` is the lowest.
    let (near, beside, far): (f32, f32, f32) = (fx.x(fx.node("near")), fx.x(fx.node("beside")), fx.x(fx.node("far")));
    assert_eq!((near, beside, far), (3.0, 13.0, 23.0), "10 times the place, and 3 items");
}

/// `order=reversed(<order>)` takes an order from its other end,
/// `right_left` starts at the screen's right, and an `each` line's own
/// `order=` is its slot's, over the block's.
///
/// Red when `reversed` is not read, or a slot plays in the block's
/// order though its `each` line writes another.
#[test]
fn an_order_is_reversed_and_an_each_line_has_its_own() {
    const STEPS: &str = "translate.x to=10 * $item.index + $item.count, duration=0.2";
    // Where `near`, `beside` and `far` are after their slot: 10 times
    // each one's place in the order, and 3.
    fn places(mut fx: Fx) -> (f32, f32, f32) {
        fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
        fx.tick(0.25);
        (fx.x(fx.node("near")), fx.x(fx.node("beside")), fx.x(fx.node("far")))
    }
    assert_eq!(places(page_of_three("order=top_down", STEPS)), (3.0, 13.0, 23.0));
    assert_eq!(places(page_of_three("order=reversed(top_down)", STEPS)), (23.0, 13.0, 3.0), "top down from its other end: `far` first, `near` last");
    assert_eq!(places(page_of_three("order=right_left", STEPS)), (23.0, 13.0, 3.0), "`far` is the rightmost, `near` the leftmost");
    assert_eq!(places(page_of_three("order=reversed(right_left)", STEPS)), (3.0, 13.0, 23.0));
    assert_eq!(places(page_of_three_with("order=top_down", "order=reversed(top_down)", STEPS)), (23.0, 13.0, 3.0), "the `each` line's order, not the block's");
    assert_eq!(places(page_of_three_with("order=reversed(top_down)", "order=top_down", STEPS)), (3.0, 13.0, 23.0));
    let page: &str = "View v page_transition=t { Panel p page_item=true, width=10, height=10 }";
    let block = |header: &str, each_words: &str| -> Vec<String> { codes(&format!("page_transition t {header} {{ forward_exit {{ each page_item {each_words} {{ translate.x to=10, duration=0.2 }} }}\n forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\n{page}")) };
    assert!(block("order=reversed(from_tap)", "order=right_left").is_empty());
    assert_eq!(block("order=reversed(sideways)", ""), ["G4009"]);
    assert_eq!(block("order=reversed(top_down, left_right)", ""), ["G4009"]);
    assert_eq!(block("", "order=sideways"), ["G4010"]);
}

/// The strips of a page take the `order=` of their `each page_strip`
/// line: with `reversed(left_right)` the rightmost strip turns first.
///
/// Red when the strips start in the block's order.
#[test]
fn page_strips_take_the_order_of_their_each_line() {
    let mut fx = Fx::new(
        "page_transition blinds order=left_right, stagger_by=0.1 {
            forward_exit { each page_strip columns=4, order=reversed(left_right) { rotate.y to=90, duration=0.2, easing=linear } }
            forward_enter { }\n back_exit { }\n back_enter { }
        }
        View v page_transition=blinds, background=#FF0000 { }",
    );
    fx.frame();
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.rt.set_page_strip_picture(gogo_ui::ImageKey::new(7), gogo_ui::WholeSizePx::new(800, 1600));
    fx.tick(0.1);
    let mut shown: Vec<Draw> = Vec::new();
    assert!(fx.rt.page_strip_draws(&fx.page, &mut shown));
    let turned = turns(&shown);
    let [(angle, hinge, ..)] = turned[..] else { panic!("one strip turns: {turned:?}") };
    assert!(near(angle, 45.0), "{angle}");
    assert_eq!(hinge, (Epx(350.0), Epx(400.0)), "the rightmost strip's middle");
}

/// `$item.direction_from_tap` is the direction from where the person
/// pressed to the item's middle, as two shares that make a length of 1,
/// and `$item.distance_from_tap` how far that is. A press at 60x260 and
/// a middle at 360x660: 300 across and 400 down, 500 long, so 0.6 and
/// 0.8. With no press both are measured from the page's middle.
///
/// Red when the press does not reach the items' numbers.
#[test]
fn an_item_knows_its_direction_and_distance_from_the_press() {
    let steps: &str = "translate.x to=150 * $item.direction_from_tap.x, duration=0.2
        and translate.y to=150 * $item.direction_from_tap.y, duration=0.2
        and rotate to=$item.distance_from_tap, duration=0.2";
    let mut fx = page_of_three("order=file", steps);
    let middle = |fx: &Fx, name: &str| -> PointEpx { fx.rects[fx.node(name)].center() };
    assert_eq!((middle(&fx, "far"), middle(&fx, "near"), middle(&fx, "beside")), (PointEpx::new(360.0, 660.0), PointEpx::new(60.0, 260.0), PointEpx::new(160.0, 260.0)));
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, Some(PointEpx::new(60.0, 260.0)));
    fx.tick(0.25);
    let of = |fx: &Fx, name: &str| -> (f32, f32, f32) {
        let motion = &fx.rt.motion[fx.node(name)];
        (motion.translate.x.0, motion.translate.y.0, motion.rotate)
    };
    let far: (f32, f32, f32) = of(&fx, "far");
    assert!(near(far.0, 90.0) && near(far.1, 120.0) && near(far.2, 500.0), "150 straight away from the press: {far:?}");
    assert_eq!(of(&fx, "near"), (0.0, 0.0, 0.0), "the pressed item has no direction");
    assert_eq!(of(&fx, "beside"), (150.0, 0.0, 100.0), "straight to the right of the press");

    // No press: from the middle of the 400x800 page, 200x400.
    let mut fx = page_of_three("order=file", steps);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.25);
    let far: (f32, f32, f32) = of(&fx, "far");
    let long: f32 = 160.0f32.hypot(260.0);
    assert!(near(far.0, 150.0 * 160.0 / long) && near(far.1, 150.0 * 260.0 / long) && (far.2 - long).abs() < 0.01, "{far:?}");
}

/// `offset=` may be worked out for each item: with the distance from the
/// press in it the items start as a wave, the far one later by what the
/// calculation comes to.
#[test]
fn an_offset_from_the_distance_starts_the_items_as_a_wave() {
    let mut fx = page_of_three("order=file", "translate.x to=100, duration=0.2, easing=linear, offset=0.001 * $item.distance_from_tap");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, Some(PointEpx::new(60.0, 260.0)));
    fx.tick(0.2);
    let (near_x, beside_x, far_x): (f32, f32, f32) = (fx.x(fx.node("near")), fx.x(fx.node("beside")), fx.x(fx.node("far")));
    assert!(near(near_x, 100.0) && near(beside_x, 50.0) && near(far_x, 0.0), "at once, after 0.1 s, after 0.5 s: {near_x} {beside_x} {far_x}");
    fx.tick(0.4);
    assert!(near(fx.x(fx.node("far")), 50.0), "the far one started at 0.5 s");
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
    fx.tick(0.11);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
}

/// The starts a calculated `offset=` gives count from the earliest
/// item's: only how much later one item is than another shows. A wave
/// worked out from where each item is on the page starts with its first
/// item, though no item is in the page's corner, and the same sum with
/// a minus runs the wave the other way. A step that is written later
/// than another of its item keeps that lead.
///
/// Red when the numbers are taken as written: nothing moves until the
/// first item's own number has passed.
#[test]
fn calculated_offsets_count_from_the_earliest_item() {
    // The middles: near 0.15 + 0.325, beside 0.4 + 0.325, far 0.9 + 0.825.
    let mut fx = page_of_three("order=file", "translate.x to=100, duration=0.2, easing=linear, offset=$item.x + $item.y\n and opacity to=0, duration=0.1, easing=linear, offset=0.1 + $item.x + $item.y");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let (near_x, beside_x, far_x): (f32, f32, f32) = (fx.x(fx.node("near")), fx.x(fx.node("beside")), fx.x(fx.node("far")));
    assert!(near(near_x, 50.0) && near(beside_x, 0.0) && near(far_x, 0.0), "the nearest to the corner started at once: {near_x} {beside_x} {far_x}");
    assert!(near(fx.rt.motion[fx.node("near")].opacity, 1.0), "its fade starts 0.1 s after its move, as written");
    fx.tick(0.05);
    assert!(near(fx.rt.motion[fx.node("near")].opacity, 0.5));
    fx.tick(0.2);
    assert!(near(fx.x(fx.node("beside")), 50.0), "0.25 further along the sum, 0.25 s later: {}", fx.x(fx.node("beside")));

    let mut fx = page_of_three("order=file", "translate.x to=100, duration=0.2, easing=linear, offset=0 - $item.x - $item.y");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.1);
    let (near_x, far_x): (f32, f32) = (fx.x(fx.node("near")), fx.x(fx.node("far")));
    assert!(near(far_x, 50.0) && near(near_x, 0.0), "the other way: the furthest from the corner first: {far_x} {near_x}");
}

/// `$item.x` and `$item.y` say where the item's middle is on the page,
/// from 0 to 1, and `$item.random` is another number from 0 to 1 for
/// each item.
#[test]
fn an_item_knows_its_place_on_the_page_and_a_number_of_its_own() {
    let mut fx = page_of_three("order=file", "translate.x to=100 * $item.x, duration=0.2\n and translate.y to=100 * $item.y, duration=0.2\n and rotate to=$item.random, duration=0.2");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.25);
    let far = &fx.rt.motion[fx.node("far")];
    assert!(near(far.translate.x.0, 90.0) && near(far.translate.y.0, 82.5), "360 of 400 across, 660 of 800 down: {far:?}");
    let randoms: Vec<f32> = ["far", "near", "beside"].map(|name| fx.rt.motion[fx.node(name)].rotate).to_vec();
    assert!(randoms.iter().all(|random| (0.0..=1.0).contains(random)) && randoms[0] != randoms[1] && randoms[1] != randoms[2], "{randoms:?}");
}

/// A calculation is numbers with `+`, `-`, `*`, `/` and parentheses
/// between them: `*` and `/` first, then left to right. A minus that
/// touches a number after a value subtracts.
#[test]
fn a_calculation_comes_to_what_the_signs_say() {
    for (written, comes_to) in [("2 + 3 * 4", 14.0), ("(2 + 3) * 4", 20.0), ("10 - 4 - 3", 3.0), ("10 -4", 6.0), ("10-4", 6.0), ("8 / 2 / 2", 2.0), ("-2 * -3", 6.0), ("-(2 + 3)", -5.0), ("2 * $step", 80.0), ("$step-1", 39.0)] {
        let mut fx = Fx::new(&format!("$step = 40\nanim nudge {{ p.translate.x to={written}, duration=0.1 }}\nView v {{ Panel p width=10, height=10 }}"));
        fx.frame();
        let nudge = fx.page.intern_lookup("nudge");
        fx.rt.play_id(&fx.page, nudge, gogo_ui::Finish::Nothing);
        fx.tick(0.2);
        assert!(near(fx.x(fx.node("p")), comes_to), "`{written}`: {}", fx.x(fx.node("p")));
    }
    assert!(fx_page_has_no_calc("anim nudge { p.translate.x to=2 + 3 * 4, duration=0.1 }\nView v { Panel p width=10, height=10 }"), "written numbers come to a number at the build");
}

/// True when the page of `src` keeps no calculation for when it plays.
fn fx_page_has_no_calc(src: &str) -> bool {
    Fx::new(src).page.calc_steps.is_empty()
}

/// An `each` of an anim names its wearer too: the build knows the
/// wearer's place and how many there are, so `$card.index` comes to a
/// number at the build. What needs the page laid out is refused there.
#[test]
fn an_each_of_an_anim_knows_its_wearers_place() {
    let src = "style Card width=40, height=60
        anim fan { each .Card as $card { rotate to=6 * $card.index - $card.count, duration=0.1 } }
        View v { Row r { Panel a .Card\n Panel b .Card\n Panel c .Card } }";
    let mut fx = Fx::new(src);
    fx.frame();
    assert!(fx.page.calc_steps.is_empty());
    let fan = fx.page.intern_lookup("fan");
    fx.rt.play_id(&fx.page, fan, gogo_ui::Finish::Nothing);
    fx.tick(0.2);
    assert_eq!(["a", "b", "c"].map(|name| fx.rt.motion[fx.node(name)].rotate), [-3.0, 3.0, 9.0]);
    let said: String = messages(&src.replace("6 * $card.index - $card.count", "40 * $card.x"));
    assert!(said.contains("G4012: `x` is known for the items of a page alone, in an `each page_item` of a `page_transition` — an `each` of an anim knows `index` and `count`"), "{said}");
}

/// What a calculation does not take, each with the line that says what
/// to write.
#[test]
fn a_calculation_is_refused_where_it_cannot_be_worked_out() {
    let slot = |each: &str, step: &str| -> String {
        messages(&format!("page_transition t {{ forward_exit {{ {each} {{ {step} }} }}\n forward_enter {{ }}\n back_exit {{ }}\n back_enter {{ }} }}\nView v {{ }}"))
    };
    let said: String = slot("each page_item", "translate.x to=10 * $item.index, duration=0.2");
    assert!(said.contains("G4012: `$item.index`: no line names `$item` — an `each` line names its item: `each page_item as $item { … }`"), "{said}");
    let said: String = slot("each page_item as $item", "translate.x to=10 * $item.place, duration=0.2");
    assert!(said.contains("G4012: `$item.place`: an item has no `place` — it has `index`, `count`, `direction_from_tap.x`, `direction_from_tap.y`, `distance_from_tap`, `x`, `y`, `random`"), "{said}");
    let said: String = slot("each page_item as $item", "translate.x to=10 * $item, duration=0.2");
    assert!(said.contains("G4012: `$item` is the item — a calculation reads one of its numbers: `$item.index`"), "{said}");
    let said: String = slot("each page_item as item", "translate.x to=10, duration=0.2");
    assert!(said.contains("G4012: `as` names the item the steps read: `each page_item as $item { … }`"), "{said}");
    let said: String = slot("each page_item as $item", "translate.x to=10, duration=0.2 * $item.index");
    assert!(said.contains("G0091: a calculation is read in a step of an anim alone, in its `from=`, `to=` and `offset=`"), "{said}");
    let said: String = slot("each page_item as $item", "translate.x to=10, duration=0.2, offset=0.1 * $item.index\n then opacity to=0, duration=0.1");
    assert!(said.contains("G0062"), "nothing waits for a step whose start is worked out when it plays: {said}");
    let said: String = messages("anim a { p.opacity from=current-60, to=1, duration=0.1 }\nView v { Panel p }");
    assert!(said.contains("G0091: `current` is no number"), "{said}");
    let said: String = messages("View v { Panel p width=20 * 2 }");
    assert!(said.contains("G0091: a calculation is read in a step of an anim alone"), "{said}");
    let said: String = messages("anim a { p.background to=red * 2, duration=0.1 }\nView v { Panel p }");
    assert!(said.contains("G0091: `p.background`: a calculation is a number"), "{said}");
}

/// The camera of a block's turns is measured on the page's longer side:
/// a page 800 wide and 400 high has it as far away as one 400 wide and
/// 800 high.
///
/// Red when it is measured on the height alone: the far side of a wide
/// page that swings on its left edge comes past the camera.
#[test]
fn the_camera_of_a_wide_page_is_as_far_as_that_of_a_high_one() {
    let mut fx = page_turned_under(", field_of_view=90");
    fx.rt.frame_retained(&mut fx.page, RectEpx::new(0.0, 0.0, 800.0, 400.0), &FixedAdvance, &mut fx.rects, &mut fx.draws, None);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None);
    fx.rt.tick(&mut fx.page, 0.1);
    fx.rt.frame_retained(&mut fx.page, RectEpx::new(0.0, 0.0, 800.0, 400.0), &FixedAdvance, &mut fx.rects, &mut fx.draws, None);
    let found = turns(&fx.draws);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!((found[0].3 - Epx(400.0)).abs() < Epx(1e-3), "half the longer side away at 90 degrees: {:?}", found[0].3);
}

/// A tool's stagger and the block's `stagger_max_total=` hold for a
/// step whose `offset=` is a calculation: how much later than the
/// earliest item an item starts is what they stretch and cap.
/// `near` is pressed, `beside` is 100 away and `far` 500: as written
/// they start at 0, 0.1 and 0.5 s.
///
/// Red when a calculated offset is taken as it comes: a wave in a wide
/// window takes as long as the window is wide, and a tool's "stagger 0"
/// leaves it a wave.
#[test]
fn a_tools_stagger_and_the_blocks_cap_hold_for_a_calculated_offset() {
    use gogo_ui::PageTransitionTuning;
    const STEPS: &str = "translate.x to=100, duration=0.2, easing=linear, offset=0.001 * $item.distance_from_tap";
    let press: Option<PointEpx> = Some(PointEpx::new(60.0, 260.0));
    let xs = |fx: &Fx| -> (f32, f32, f32) { (fx.x(fx.node("near")), fx.x(fx.node("beside")), fx.x(fx.node("far"))) };

    // The cap: the far one starts 0.2 s after the pressed one, and the
    // one beside it a fifth of that.
    let mut fx = page_of_three("order=file, stagger_max_total=0.2", STEPS);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, press);
    fx.tick(0.14);
    let (near_x, beside_x, far_x) = xs(&fx);
    assert!(near(near_x, 70.0) && near(beside_x, 50.0) && near(far_x, 0.0), "started at 0, 0.04 and 0.2 s: {near_x} {beside_x} {far_x}");
    fx.tick(0.16);
    assert!(near(fx.x(fx.node("far")), 50.0), "the far one started at 0.2 s");

    // Half the stagger: 0, 0.05 and 0.25 s.
    let mut fx = page_of_three("order=file", STEPS);
    fx.rt.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 0.5, ..PageTransitionTuning::default() });
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, press);
    fx.tick(0.15);
    let (near_x, beside_x, far_x) = xs(&fx);
    assert!(near(near_x, 75.0) && near(beside_x, 50.0) && near(far_x, 0.0), "{near_x} {beside_x} {far_x}");

    // No stagger: all three at once.
    let mut fx = page_of_three("order=file", STEPS);
    fx.rt.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 0.0, ..PageTransitionTuning::default() });
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, press);
    fx.tick(0.1);
    assert_eq!(xs(&fx), (50.0, 50.0, 50.0), "every item as far along");
}

/// `pressed_item=last` on a block's line: in an exit slot the item the
/// person pressed starts after every other one, two of the slot's
/// `stagger_by` after the last of them. In the file's order `far`,
/// `near` and `beside` start at 0, 0.1 and 0.2 s; with `near` pressed
/// it starts at 0.4 s. With nothing pressed the order holds.
///
/// Red when the pressed item leaves at its place in the order.
#[test]
fn the_pressed_item_leaves_after_every_other_one() {
    const STEPS: &str = "translate.x to=100, duration=0.2, easing=linear";
    let mut fx = page_of_three("order=file, stagger_by=0.1, pressed_item=last", STEPS);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, Some(PointEpx::new(60.0, 260.0)));
    fx.tick(0.3);
    let (far_x, near_x, beside_x): (f32, f32, f32) = (fx.x(fx.node("far")), fx.x(fx.node("near")), fx.x(fx.node("beside")));
    assert!(near(far_x, 100.0) && near(near_x, 0.0) && near(beside_x, 50.0), "the pressed one waits: {far_x} {near_x} {beside_x}");
    fx.tick(0.2);
    assert!(near(fx.x(fx.node("near")), 50.0), "it started at 0.4 s");
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit), "the slot lasts until it is gone");

    let mut fx = page_of_three("order=file, stagger_by=0.1, pressed_item=last", STEPS);
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None);
    fx.tick(0.2);
    assert!(near(fx.x(fx.node("near")), 50.0), "nothing pressed: at its place in the order");

    let said: String = messages("page_transition t pressed_item=first { forward_enter { }\n forward_exit { }\n back_exit { }\n back_enter { } }\nView v { }");
    assert!(said.contains("G4009: `pressed_item=` takes `last` or `in_order`"), "{said}");
}

/// `pressed_item=last` with a wave: the pressed item is the nearest to
/// the press, and still leaves after the furthest one.
#[test]
fn the_pressed_item_leaves_last_in_a_wave_too() {
    let mut fx = page_of_three("order=file, pressed_item=last", "translate.x to=100, duration=0.2, easing=linear, offset=0.001 * $item.distance_from_tap");
    fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, Some(PointEpx::new(60.0, 260.0)));
    fx.tick(0.5);
    assert!(near(fx.x(fx.node("near")), 0.0) && near(fx.x(fx.node("beside")), 100.0), "the far one starts at 0.5 s, the pressed one 0.06 s after it");
    fx.tick(0.16);
    assert!(near(fx.x(fx.node("near")), 50.0), "{}", fx.x(fx.node("near")));
}

/// A host that draws something of its own in a box (another page) reads
/// the turn the box is drawn under: the command the draw list has for
/// the nearest box that turns, from that box up. A turn in 3D for
/// `rotate.y`, with the boxes above moved as an anim moves them; a
/// `rotate` for a box turned flat; none for a box that stands upright.
///
/// Red when the host is told nothing, or a turn that is not the one
/// drawn: a child page stays upright in a box that turns, or turns
/// about another point than its box.
#[test]
fn a_host_reads_the_turn_a_box_is_drawn_under() {
    use gogo_ui::anim::Finish;
    use gogo_ui::{KeptFrame, drawn_turn};
    let mut fx = Fx::new(
        "anim lean { card.rotate.y to=40, duration=1, easing=linear\n and outer.translate.x to=30, duration=1, easing=linear }
        View v { Layers outer width=fill, height=fill {
            Panel card width=200, height=100, halign=left, valign=top { Panel inner width=50, height=50 }
            Panel spun rotate=20, width=100, height=100, halign=right, valign=bottom { Panel in_spun width=10, height=10 }
            Panel still width=10, height=10, halign=right, valign=top
        } }",
    );
    let lean: StrId = fx.page.intern_lookup("lean");
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(&mut fx.rt, &mut fx.page, VIEW, &FixedAdvance, &mut draws, None);
    assert_eq!(drawn_turn(&fx.page, kept.frame(), fx.node("inner")), None, "at rest the card is upright");
    fx.rt.play_id(&fx.page, lean, Finish::Nothing);
    fx.rt.tick(&mut fx.page, 0.5);
    kept.frame_retained(&mut fx.rt, &mut fx.page, VIEW, &FixedAdvance, &mut draws, None);
    let in_3d: Vec<Draw> = draws.iter().filter(|draw| matches!(draw, Draw::TurnPush { .. })).copied().collect();
    let flat: Vec<Draw> = draws.iter().filter(|draw| matches!(draw, Draw::RotatePush { .. })).copied().collect();
    assert_eq!((in_3d.len(), flat.len()), (1, 1), "the card's turn and the flat one: {in_3d:?} {flat:?}");
    assert!(matches!(in_3d[0], Draw::TurnPush { rotate_y, .. } if (rotate_y - 20.0).abs() < 0.001), "half way to 40 degrees: {:?}", in_3d[0]);
    assert_eq!(drawn_turn(&fx.page, kept.frame(), fx.node("inner")), Some(in_3d[0]), "a box in the card: the card's turn, as drawn");
    assert_eq!(drawn_turn(&fx.page, kept.frame(), fx.node("card")), Some(in_3d[0]), "the card itself");
    assert_eq!(drawn_turn(&fx.page, kept.frame(), fx.node("in_spun")), Some(flat[0]), "a box in the one turned flat");
    assert_eq!(drawn_turn(&fx.page, kept.frame(), fx.node("still")), None, "a box beside them stands upright");
}
