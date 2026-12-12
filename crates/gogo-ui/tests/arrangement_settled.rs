//! The `arrangement_settled` event: a flip of an arrangement that has
//! landed, heard by an `on:arrangement_settled=` line on the root of a
//! widget's body (that widget's own arrangement) or on a page's root
//! (the page's).
//!
//! Needed because no finger and no key ends a flip: its tweens and
//! glides do. Code that waits for one (labels hidden once a bar has
//! closed) had to ask every frame, and a widget could not ask at all.
//!
//! `Runtime::take_settled_arrangements` hands the events out; the code
//! the build writes for a handler is compiled and run by the example
//! `examples/widgets` (its `Drawer`).
use gogo_ui::emit::{WidgetCode, emit_rust_with, emit_widget_code};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Action, HandlerValue};
use gogo_ui::{ArrangementId, BASE, Compiled, Draw, Event, EventKind, EventList, KeptFrame, NodeId, Page, Runtime, Severity, compile, has_errors};
use gogo_ui::Epx;

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);
/// One frame of a 60 Hz screen, in seconds.
const FRAME: f32 = 1.0 / 60.0;

/// A switch whose knob takes one second to cross its well, with no code.
/// Its root raises `landed` when a flip of `on` has landed.
const SWITCH: &str = "widget Switch {
    signal landed
    arrangement on
    transition any -> on duration=1
    when on { knob.halign = right }
    Row box height=40, spacing=0, on:arrangement_settled=emit(landed) {
        Button well width=60, height=40, background=#00000000 {
            Button knob width=20, height=20, halign=left, valign=top, background=#FF0000FF
        }
    }
}
";

/// Two switches side by side, each wired to a handler of the page.
fn two_switches() -> String {
    format!("{SWITCH}View page {{\n    Row strip halign=left, valign=top, spacing=0 {{\n        Switch a on:landed=ALanded\n        Switch b on:landed=BLanded\n    }}\n}}\n")
}

/// A page with an arrangement of its own: its box takes one second to
/// widen. `action` is what the root's line does when the flip has landed.
fn wide_page(action: &str) -> String {
    format!("arrangement wide\ntransition duration=1\nwhen wide {{ box.width = 200 }}\nanim flash {{ box.opacity from=0.4, to=1, duration=0.2 }}\nView page on:arrangement_settled={action} {{\n    Rectangle box width=100, height=10, halign=left, valign=top, color=#FFFFFFFF\n}}\n")
}

/// The codes of the errors `src` gets.
fn error_codes(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|d| d.severity == Severity::Error).map(|d| d.code.clone()).collect()
}

/// The text of the errors `src` gets, one per line.
fn error_text(src: &str) -> String {
    compile(src, &|_| None).diags.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.clone()).collect::<Vec<_>>().join("\n")
}

/// One page run the way a host runs it: a tick, a layout, then the
/// flips that landed.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, kept: KeptFrame::default(), draws: Vec::new() };
        assert!(fx.frame(0.0).is_empty(), "a page at rest has no flip to tell");
        fx
    }

    /// One frame, `dt` seconds after the last.
    ///
    /// Returns the flips that landed in it.
    fn frame(&mut self, dt: f32) -> EventList {
        self.rt.tick(&mut self.page, dt);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
        self.rt.take_settled_arrangements(&self.page)
    }

    /// Frames of a 60 Hz screen until `seconds` have passed.
    ///
    /// Returns every flip that landed in them, each with the number of
    /// the frame it landed in (1 for the first).
    fn frames(&mut self, seconds: f32) -> Vec<(u32, Event)> {
        let mut landed: Vec<(u32, Event)> = Vec::new();
        for at in 1..=(seconds / FRAME).ceil() as u32 {
            for event in self.frame(FRAME) {
                landed.push((at, event));
            }
        }
        landed
    }

    fn id(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("no node `{name}`"))
    }

    fn x(&self, name: &str) -> Epx {
        self.kept.rects()[self.id(name).index()].x
    }

    /// The arrangement `name` of the instance `instance`, as `go_in_id`
    /// takes it.
    fn arrangement(&self, instance: &str, name: &str) -> ArrangementId {
        self.page.widget_arrangement(self.id(instance), name).unwrap_or_else(|| panic!("no arrangement `{name}`"))
    }

    /// Flips `instance` to `name`, with the motion its rule gives.
    fn go(&mut self, instance: &str, name: &str) {
        let to: ArrangementId = if name == "base" { BASE } else { self.arrangement(instance, name) };
        self.rt.go_in_id(self.id(instance), to);
    }

    /// The handler an event's line names.
    fn handler(&self, event: &Event) -> String {
        match event.action {
            Some(Action::Named(id)) => self.page.str(id).to_string(),
            other => format!("{other:?}"),
        }
    }
}

/// A switch flipped to `on` glides for one second. Its root's line hears
/// one event, in the frame the knob reaches the other end, with the
/// arrangement landed in; a second ask in that frame gets nothing.
#[test]
fn a_widget_s_flip_is_heard_once_in_the_frame_its_boxes_land() {
    let mut fx = Fx::new(&two_switches());
    fx.go("a", "on");
    assert!(fx.rt.take_settled_arrangements(&fx.page).is_empty(), "asked before the layout: not known yet");
    assert!(fx.frame(0.0).is_empty(), "the knob has just started");
    assert!(fx.frames(0.5).is_empty(), "the knob is half way");
    let half_way: Epx = fx.x("a/knob");
    assert!(half_way > Epx(0.0) && half_way < Epx(40.0), "the knob glides: {half_way}");
    let landed: Vec<(u32, Event)> = fx.frames(1.0);
    assert_eq!(landed.len(), 1, "{landed:?}");
    let (frame, event): (u32, Event) = landed[0];
    // One second at 60 Hz: 60 frames, 30 of them in the first half.
    assert!((30..=31).contains(&frame), "the knob lands a second after the flip, frame {frame} of the second half");
    assert_eq!(event.node, fx.id("a"), "on the root of the instance that flipped");
    assert_eq!(event.kind, EventKind::ArrangementSettled(ArrangementId::new(0)), "`on` is the widget's first arrangement");
    assert_eq!(fx.handler(&event), "ALanded", "the handler the line that places `a` names");
    assert_eq!(fx.x("a/knob"), Epx(40.0), "the knob is at the other end");
    assert!(fx.rt.take_settled_arrangements(&fx.page).is_empty(), "one flip, one event");
}

/// A switch that still glides does not hold back another: `b`, flipped
/// with no motion while `a` glides, is heard in the frame it was asked.
/// The page's own arrangement would wait for everything on the page.
#[test]
fn a_flip_with_no_motion_lands_in_the_frame_it_was_asked_while_another_instance_glides() {
    let mut fx = Fx::new(&two_switches());
    fx.go("a", "on");
    fx.frames(0.2);
    let b: NodeId = fx.id("b");
    let on: ArrangementId = fx.arrangement("b", "on");
    fx.rt.go_in_instant_id(b, on);
    let landed: EventList = fx.frame(FRAME);
    assert_eq!(landed.len(), 1, "`b` alone: {:?}", landed.as_slice());
    assert_eq!((landed[0].node, landed[0].kind, fx.handler(&landed[0]).as_str()), (b, EventKind::ArrangementSettled(ArrangementId::new(0)), "BLanded"));
    assert!(fx.x("a/knob") < Epx(40.0), "`a` still glides");
    let later: Vec<(u32, Event)> = fx.frames(1.0);
    assert_eq!(later.iter().map(|(_, e)| fx.handler(e)).collect::<Vec<_>>(), ["ALanded"]);
}

/// A flip to the arrangement already in force is no flip, and says
/// nothing. A switch sent back before it landed says one thing: where it
/// ended.
#[test]
fn a_flip_to_the_same_arrangement_says_nothing_and_a_flip_turned_back_says_where_it_ended() {
    let mut fx = Fx::new(&two_switches());
    fx.go("a", "base");
    assert!(fx.frames(0.1).is_empty(), "`a` was in base");
    fx.go("a", "on");
    assert!(fx.frames(0.3).is_empty());
    fx.go("a", "base");
    let landed: Vec<(u32, Event)> = fx.frames(2.0);
    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!((landed[0].1.node, landed[0].1.kind), (fx.id("a"), EventKind::ArrangementSettled(BASE)));
    assert_eq!(fx.x("a/knob"), Epx(0.0), "the knob is back");
}

/// The page's own arrangement is heard on the page's root, with the
/// page's own id of the arrangement.
#[test]
fn the_page_s_own_flip_is_heard_on_the_page_s_root() {
    let mut fx = Fx::new(&wide_page("PageSettled"));
    let wide: ArrangementId = ArrangementId::new(0);
    fx.rt.go_id(wide);
    assert!(fx.frames(0.5).is_empty(), "the box is half way");
    let landed: Vec<(u32, Event)> = fx.frames(1.0);
    assert_eq!(landed.len(), 1, "{landed:?}");
    assert_eq!((landed[0].1.node, landed[0].1.kind, fx.handler(&landed[0].1).as_str()), (fx.id("page"), EventKind::ArrangementSettled(wide), "PageSettled"));
    fx.rt.go_id(BASE);
    let back: Vec<(u32, Event)> = fx.frames(2.0);
    assert_eq!(back.iter().map(|(_, e)| e.kind).collect::<Vec<_>>(), [EventKind::ArrangementSettled(BASE)]);
}

/// A line that names an action of the file's own (`play`, `go`,
/// `toggle`) needs no code: the runtime carries it out as it hands the
/// event out.
#[test]
fn an_action_the_line_names_runs_with_no_code() {
    let mut fx = Fx::new(&wide_page("play(flash)"));
    let flash = fx.page.intern_lookup("flash");
    fx.rt.go_id(ArrangementId::new(0));
    fx.frames(0.5);
    assert!(!fx.rt.is_playing_id(flash), "not while the box glides");
    let landed: Vec<(u32, Event)> = fx.frames(1.0);
    assert_eq!(landed.len(), 1);
    // `flash` takes 0.2 s: it started in the landing's frame and has
    // ended by now, so ask right at the landing instead.
    let mut again = Fx::new(&wide_page("play(flash)"));
    again.rt.go_id(ArrangementId::new(0));
    let mut was_playing_at_landing: bool = false;
    for _ in 0..120 {
        if !again.frame(FRAME).is_empty() {
            was_playing_at_landing = again.rt.is_playing_id(flash);
            break;
        }
    }
    assert!(was_playing_at_landing, "`play(flash)` ran in the frame the flip landed");
}

/// A lamp with no box that moves: `rule` is the line that times its flip
/// to `lit`.
fn two_lamps(rule: &str) -> String {
    format!("widget Lamp {{
    signal landed
    arrangement lit
{rule}    when lit {{ bulb.color = #FFFF00FF }}
    Panel box width=20, height=20, on:arrangement_settled=emit(landed) {{
        Rectangle bulb width=20, height=20, color=#333333FF
    }}
}}
View page {{ Row both halign=left, valign=top {{ Lamp l1 on:landed=L1Landed; Lamp l2 on:landed=L2Landed }} }}
")
}

/// A flip that moves no box still takes its time: one that slides a
/// color for a second, and one whose rule plays an anim of a second.
/// Each lands when that ends.
#[test]
fn a_flip_that_slides_a_color_or_plays_an_anim_lands_when_that_ends() {
    for (what, rule) in [("a color slides", "    transition any -> lit duration=1
"), ("an anim plays", "    anim glow { bulb.opacity from=0, to=1, duration=1 }
    transition base -> lit anim=glow
")] {
        let mut fx = Fx::new(&two_lamps(rule));
        fx.go("l2", "lit");
        assert!(fx.frames(0.5).is_empty(), "{what}: half way");
        let landed: Vec<(u32, Event)> = fx.frames(1.0);
        assert_eq!(landed.len(), 1, "{what}: {landed:?}");
        assert!((30..=32).contains(&landed[0].0), "{what}: lands a second after the flip, frame {} of the second half", landed[0].0);
        assert_eq!(fx.handler(&landed[0].1), "L2Landed", "{what}");
    }
}

/// A page where no line hears a landing hands out no event.
#[test]
fn a_page_with_no_such_line_tells_nothing() {
    let quiet: String = two_switches().replace(", on:arrangement_settled=emit(landed)", "").replace(" on:landed=ALanded", "").replace(" on:landed=BLanded", "").replace("    signal landed\n", "");
    let mut fx = Fx::new(&quiet);
    fx.go("a", "on");
    assert!(fx.frames(1.5).is_empty());
    assert_eq!(fx.x("a/knob"), Epx(40.0), "the switch still flips");
}

/// The line goes on a root: of a widget's body, or of a page. Each needs
/// an arrangement to hear. The line that places a widget is no such
/// place: it wires the widget's signals, and the error says how a page
/// hears the landing.
#[test]
fn the_build_refuses_the_line_where_no_flip_is_heard() {
    // A node inside.
    assert_eq!(error_codes(&wide_page("PageSettled").replace("Rectangle box", "Rectangle box on:arrangement_settled=BoxSettled,")), ["G0087"]);
    assert!(error_text(&wide_page("PageSettled").replace("Rectangle box", "Rectangle box on:arrangement_settled=BoxSettled,")).contains("goes on a root line"));
    // A page with no arrangement.
    let no_arrangement: &str = "View page on:arrangement_settled=PageSettled {\n    Rectangle box width=100, height=10, color=#FFFFFFFF\n}\n";
    assert_eq!(error_codes(no_arrangement), ["G0087"]);
    assert!(error_text(no_arrangement).contains("a file that declares no arrangement"));
    // A widget with no arrangement.
    let plain_widget: &str = "widget Card {\n    signal landed\n    Panel box width=10, height=10, on:arrangement_settled=emit(landed)\n}\nView page { Card card on:landed=CardLanded }\n";
    assert_eq!(error_codes(plain_widget), ["G0087"]);
    assert!(error_text(plain_widget).contains("widget `Card`, which declares no arrangement"));
    // The line that places a widget.
    let on_placement: String = two_switches().replace("Switch a on:landed=ALanded", "Switch a on:arrangement_settled=ASettled");
    assert_eq!(error_codes(&on_placement), ["G5005"]);
    assert!(error_text(&on_placement).contains("a page hears a widget through its signals: the root line of the widget's body hears the flip land"), "{}", error_text(&on_placement));
}

/// A handler the line names carries the arrangement landed in, as the
/// enum of its level: a widget's code gets `<Widget>Arrangement`, a
/// page's code its own `Arrangement`. A signal raised straight out
/// carries nothing.
#[test]
fn a_named_handler_carries_the_arrangement_as_its_level_s_enum() {
    let with_code: String = SWITCH.replace("    signal landed\n", "    code crate::Switch\n    signal landed\n").replace("on:arrangement_settled=emit(landed)", "on:arrangement_settled=PoseSettled");
    let c: Compiled = compile(&format!("{with_code}View page {{ Switch a on:landed=ALanded }}\n"), &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let root = &c.page.nodes[c.page.find("a").unwrap().index()];
    let on_root: Vec<HandlerValue> = c.page.handlers[root.handlers.0 as usize..(root.handlers.0 + root.handlers.1) as usize].iter().filter(|h| c.page.str(h.event) == "arrangement_settled").map(|h| h.value).collect();
    assert_eq!(on_root, [HandlerValue::ValueArrangement]);
    let widgets: String = emit_widget_code(&[("m", &c.page)], &WidgetCode { widgets: &c.widgets }).unwrap();
    assert!(widgets.contains("    PoseSettled(SwitchArrangement),\n"), "{widgets}");
    assert!(widgets.contains("gogo_ui::EventKind::ArrangementSettled(id) => Some(SwitchHandler::PoseSettled(<SwitchArrangement as gogo_ui::WidgetArrangementName>::from_id(*id))),"), "{widgets}");
    // A page's own.
    let page: Compiled = compile(&wide_page("PageSettled"), &|_| None);
    assert!(!has_errors(&page.diags), "{:#?}", page.diags);
    let code: String = emit_rust_with(&page.page, "m", &WidgetCode { widgets: &page.widgets }).unwrap();
    assert!(code.contains("        PageSettled(Arrangement),\n"), "{code}");
    assert!(code.contains("gogo_ui::EventKind::ArrangementSettled(id) => Some(Handler::PageSettled(<Arrangement as gogo_ui::ArrangementName>::from_id(*id))),"), "{code}");
    assert!(code.contains("        fn from_id(id: gogo_ui::ArrangementId) -> Arrangement {\n            match id.index() {\n                0 => Arrangement::Wide,\n                _ => Arrangement::Base,"), "{code}");
    assert!(code.contains("const TAKES_VALUE: &'static [&'static str] = &[\"PageSettled\"];"), "{code}");
    // Raised straight out as a signal: no value.
    let plain: Compiled = compile(&two_switches(), &|_| None);
    let page_code: String = emit_rust_with(&plain.page, "m", &WidgetCode { widgets: &plain.widgets }).unwrap();
    assert!(page_code.contains("        ALanded,\n") && page_code.contains("        BLanded,\n"), "{page_code}");
}
