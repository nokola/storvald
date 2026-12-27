//! Less motion: what a page plays while its program plays no page
//! transitions, or no other anims (`Runtime::set_motion`).

use gogo_ui::compile;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, Page, PageSlot, StrId};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Draw, Finish, MotionSetting, MotionSettings, OsMotion};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

const NO_OTHER_ANIMS: MotionSettings = MotionSettings { page_transitions: MotionSetting::On, other_anims: MotionSetting::Off };
const NO_PAGE_TRANSITIONS: MotionSettings = MotionSettings { page_transitions: MotionSetting::Off, other_anims: MotionSetting::On };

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
        let mut fx = Fx { page, rt, rects: Vec::new(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node named {name}"))
    }

    fn anim(&self, name: &str) -> StrId {
        self.page.intern_lookup(name)
    }

    fn frame(&mut self) {
        self.rt.frame_retained(&mut self.page, VIEW, &FixedAdvance, &mut self.rects, &mut self.draws, None);
    }

    /// Time passes, then a frame. Returns what `tick` did: whether
    /// anything still moves.
    fn tick(&mut self, dt: f32) -> bool {
        let is_moving: bool = self.rt.tick(&mut self.page, dt);
        self.frame();
        is_moving
    }

    fn set_motion(&mut self, settings: MotionSettings) {
        self.rt.set_motion(&self.page, settings, OsMotion::Full);
    }
}

/// With anims off, a play shows the anim's end in the call that asks for
/// it, and what follows its end runs with the next tick.
///
/// Red when the play starts at `from=` and takes its second to get
/// there.
#[test]
fn an_anim_is_at_its_end_at_once_while_anims_are_off() {
    let mut fx = Fx::new("View v { Panel p width=10, height=10 }\nanim move { p.translate.x from=0, to=100, duration=1\n and p.background to=#FF0000FF, duration=1 }");
    let (p, anim): (NodeId, StrId) = (fx.node("p"), fx.anim("move"));
    fx.set_motion(NO_OTHER_ANIMS);
    fx.rt.play_id(&fx.page, anim, Finish::Nothing);
    assert_eq!(fx.rt.motion[p].translate.x.0, 100.0, "at its end before any frame");
    fx.tick(0.0);
    assert!(!fx.rt.is_playing_id(anim));
    assert_eq!(fx.rt.take_finished(), vec![anim], "code hears the end");
    assert_eq!(fx.rt.motion[p].translate.x.0, 100.0, "the end stays");
    assert!(!fx.tick(0.016), "nothing moves after");
}

/// An anim that plays when anims are turned off is at its end with the
/// next tick.
#[test]
fn an_anim_that_plays_goes_to_its_end_when_anims_are_turned_off() {
    let mut fx = Fx::new("View v { Panel p width=10, height=10 }\nanim move { p.translate.x from=0, to=100, duration=1 }");
    let (p, anim): (NodeId, StrId) = (fx.node("p"), fx.anim("move"));
    fx.rt.play_id(&fx.page, anim, Finish::Nothing);
    fx.tick(0.25);
    assert_eq!(fx.rt.motion[p].translate.x.0, 25.0);
    fx.set_motion(NO_OTHER_ANIMS);
    fx.tick(0.0);
    assert_eq!(fx.rt.motion[p].translate.x.0, 100.0);
    assert!(!fx.rt.is_playing_id(anim));
}

/// With anims off, an anim that never ends stands where it is and asks
/// for no frame; it goes on from there when anims play again.
///
/// Red when a spinner jumps to an end it does not have, or keeps the
/// program drawing.
#[test]
fn a_repeat_forever_anim_stands_while_anims_are_off() {
    let mut fx = Fx::new("View v { Panel p width=10, height=10 }\nanim spin repeat=forever { p.rotate from=0, to=360, duration=1, easing=linear }");
    let (p, anim): (NodeId, StrId) = (fx.node("p"), fx.anim("spin"));
    fx.rt.play_id(&fx.page, anim, Finish::Nothing);
    fx.tick(0.25);
    assert_eq!(fx.rt.motion[p].rotate, 90.0);
    fx.set_motion(NO_OTHER_ANIMS);
    assert!(!fx.tick(0.25), "asks for no frame");
    assert!(!fx.rt.is_moving());
    assert_eq!(fx.rt.motion[p].rotate, 90.0, "stands where it was");
    assert!(fx.rt.is_playing_id(anim), "not ended");
    fx.set_motion(MotionSettings::default());
    assert!(fx.tick(0.25));
    assert_eq!(fx.rt.motion[p].rotate, 180.0, "goes on from where it stood");
}

/// With anims off, an anim that never ends does not start: its nodes
/// stay as the file has them. It starts when anims play again, unless
/// code stopped it meanwhile.
#[test]
fn a_repeat_forever_anim_asked_for_while_anims_are_off_waits() {
    let src = "View v { Panel p width=10, height=10\n Panel q width=10, height=10 }
        anim spin repeat=forever { p.rotate from=45, to=360, duration=1, easing=linear }
        anim pulse repeat=forever { q.opacity from=0.2, to=1, duration=1, easing=linear }";
    let mut fx = Fx::new(src);
    let (p, q): (NodeId, NodeId) = (fx.node("p"), fx.node("q"));
    let (spin, pulse): (StrId, StrId) = (fx.anim("spin"), fx.anim("pulse"));
    fx.set_motion(NO_OTHER_ANIMS);
    fx.rt.play_id(&fx.page, spin, Finish::Nothing);
    fx.rt.play_id(&fx.page, pulse, Finish::Nothing);
    fx.tick(0.1);
    assert!(!fx.rt.is_playing_id(spin));
    assert_eq!((fx.rt.motion[p].rotate, fx.rt.motion[q].opacity), (0.0, 1.0), "as written, not at `from=`");
    fx.rt.stop_id(pulse, true);
    fx.set_motion(MotionSettings::default());
    assert!(fx.rt.is_playing_id(spin), "starts once anims play");
    assert!(!fx.rt.is_playing_id(pulse), "one that code stopped does not");
}

/// With anims off, a state's `transition` timing and `tap_pulse` play
/// nothing: the new look is there in the frame of the change.
#[test]
fn a_transition_and_a_tap_pulse_play_nothing_while_anims_are_off() {
    let mut fx = Fx::new("View v { Panel p width=10, height=10 }\ntransition p.opacity duration=0.4");
    let p: NodeId = fx.node("p");
    fx.rt.set_prop(p, gogo_ui::prop::OPACITY, 0.5);
    fx.frame();
    assert!(fx.rt.is_moving(), "with anims on the opacity slides");
    fx.set_motion(NO_OTHER_ANIMS);
    fx.tick(0.0);
    assert!(!fx.rt.is_moving(), "the slide in flight landed");
    fx.rt.set_prop(p, gogo_ui::prop::OPACITY, 1.0);
    fx.frame();
    assert!(!fx.rt.is_moving(), "a new value is there at once");
    fx.rt.tap_pulse(p);
    assert_eq!(fx.rt.tap_pulse_angle(p), 0.0);
    assert!(!fx.rt.is_moving());
}

const SLIDE: &str = "page_transition slide {
    forward_enter { translate.x from=60, to=0, duration=0.3 }
    forward_exit wait_for_completion=true { translate.x to=-60, duration=0.3 }
    back_exit { translate.x to=60, duration=0.2 }
    back_enter { translate.x from=-30, to=0, duration=0.2 }
}
View v page_transition=slide { Panel p width=10, height=10 }
anim spin repeat=forever { p.rotate from=0, to=360, duration=1, easing=linear }";

/// With page transitions off, a page whose `page_transition` writes no
/// `opacity` line is there at once and gone at once: no slot plays, and
/// no page waits for another.
///
/// Red when the slide still plays, or a fade nobody wrote does.
#[test]
fn a_page_whose_block_writes_no_opacity_is_there_at_once_while_page_transitions_are_off() {
    let mut fx = Fx::new(SLIDE);
    let v: NodeId = fx.node("v");
    fx.set_motion(NO_PAGE_TRANSITIONS);
    for slot in PageSlot::ALL {
        assert!(!fx.rt.play_page_slot(&fx.page, slot, None), "{slot:?} plays nothing");
        assert!(!fx.rt.is_page_slot_playing(&fx.page, slot));
        assert_eq!((fx.rt.motion[v].translate.x.0, fx.rt.motion[v].opacity), (0.0, 1.0), "{slot:?}: in place, solid");
    }
    assert!(!fx.rt.must_page_slot_complete_first(&fx.page, PageSlot::ForwardExit), "nothing to wait for");
    assert!(!fx.tick(0.1), "nothing moves");
}

const FEATHER: &str = "page_transition feather stagger_by=0.1 {
    forward_enter {
        each page_item {
            rotate.y from=-80, to=0, duration=0.4
            and opacity from=0, to=1, duration=0.2, offset=0.1
        }
    }
    forward_exit wait_for_completion=true {
        translate.x to=-60, duration=0.3
        and opacity to=0, duration=0.1, offset=0.2
    }
    back_exit { each page_item { translate.x to=60, duration=0.2 } }
    back_enter { }
}
View v page_transition=feather {
    Panel a page_item=true, width=10, height=10
    Panel b page_item=true, width=10, height=10, valign=bottom
}";

/// With page transitions off, a slot plays the `opacity` lines its
/// block writes and nothing else: each for its own duration, from the
/// slot's start, for every item at once. No `offset=`, no
/// `stagger_by=`, and no page waits for another.
///
/// Red when an item turns, when the second item starts after the first,
/// or when the fade waits for its `offset=`.
#[test]
fn a_slot_plays_its_opacity_lines_alone_while_page_transitions_are_off() {
    let mut fx = Fx::new(FEATHER);
    let (v, a, b): (NodeId, NodeId, NodeId) = (fx.node("v"), fx.node("a"), fx.node("b"));
    fx.set_motion(NO_PAGE_TRANSITIONS);
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    for item in [a, b] {
        assert_eq!((fx.rt.motion[item].rotate_y, fx.rt.motion[item].opacity), (0.0, 0.0), "starts clear, not turned");
    }
    fx.tick(0.1);
    for item in [a, b] {
        assert!((fx.rt.motion[item].opacity - 0.5).abs() < 1e-4, "half way after 0.1 s, both items: {}", fx.rt.motion[item].opacity);
        assert_eq!(fx.rt.motion[item].rotate_y, 0.0);
    }
    assert!(fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter));
    fx.tick(0.1);
    fx.tick(0.0);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardEnter), "over after the line's 0.2 s");
    assert_eq!((fx.rt.motion[a].opacity, fx.rt.motion[b].opacity), (1.0, 1.0));

    // The whole page's steps: the fade from the start, the slide not at all.
    assert!(!fx.rt.must_page_slot_complete_first(&fx.page, PageSlot::ForwardExit), "the two pages fade together");
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardExit, None));
    fx.tick(0.05);
    assert!((fx.rt.motion[v].opacity - 0.5).abs() < 1e-4, "half way after 0.05 s: {}", fx.rt.motion[v].opacity);
    assert_eq!(fx.rt.motion[v].translate.x.0, 0.0);
    fx.tick(0.05);
    fx.tick(0.0);
    assert!(!fx.rt.is_page_slot_playing(&fx.page, PageSlot::ForwardExit));
    assert_eq!(fx.rt.motion[v].opacity, 0.0, "the page under stays clear, as its exit left it");

    // A slot with steps and no `opacity` among them, and an empty one.
    assert!(!fx.rt.play_page_slot(&fx.page, PageSlot::BackExit, None));
    assert!(!fx.rt.play_page_slot(&fx.page, PageSlot::BackEnter, None));
    assert_eq!(fx.rt.motion[v].opacity, 1.0, "an enter slot shows the page at rest");
}

/// Each setting covers its own kind: a page slides with anims off, and
/// an anim plays with page transitions off.
#[test]
fn each_setting_covers_its_own_kind_of_motion() {
    let mut fx = Fx::new(SLIDE);
    let (v, p, spin): (NodeId, NodeId, StrId) = (fx.node("v"), fx.node("p"), fx.anim("spin"));
    fx.set_motion(NO_OTHER_ANIMS);
    assert!(fx.rt.play_page_slot(&fx.page, PageSlot::ForwardEnter, None));
    fx.tick(0.15);
    assert_eq!(fx.rt.motion[v].translate.x.0, 30.0, "the slide plays with anims off");
    assert!(fx.rt.must_page_slot_complete_first(&fx.page, PageSlot::ForwardExit));

    fx.set_motion(NO_PAGE_TRANSITIONS);
    fx.rt.play_id(&fx.page, spin, Finish::Nothing);
    fx.tick(0.25);
    assert_eq!(fx.rt.motion[p].rotate, 90.0, "an anim plays with page transitions off");
}

/// `OsPreferred` plays unless the device's OS asks for less motion.
#[test]
fn os_preferred_follows_the_devices_os() {
    let mut fx = Fx::new(SLIDE);
    let settings = MotionSettings { page_transitions: MotionSetting::OsPreferred, other_anims: MotionSetting::OsPreferred };
    fx.rt.set_motion(&fx.page, settings, OsMotion::Full);
    assert!(fx.rt.plays_page_transitions() && fx.rt.plays_other_anims());
    fx.rt.set_motion(&fx.page, settings, OsMotion::Less);
    assert!(!fx.rt.plays_page_transitions() && !fx.rt.plays_other_anims());
    let mixed = MotionSettings { page_transitions: MotionSetting::On, other_anims: MotionSetting::OsPreferred };
    fx.rt.set_motion(&fx.page, mixed, OsMotion::Less);
    assert!(fx.rt.plays_page_transitions() && !fx.rt.plays_other_anims(), "the person keeps page transitions");
}
