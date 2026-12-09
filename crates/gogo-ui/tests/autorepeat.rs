//! A Button that repeats while held: `on:autorepeat=` with
//! `autorepeat_after_sec=`, `autorepeat_per_sec=` and, for a pace that
//! speeds up, `autorepeat_speed_up_sec=`.
//!
//! Needed because a stepper, an undo button held down or a scroll arrow
//! otherwise needs a pump in the app's own frame code, which reads the
//! button's held state and keeps its own clock.
//!
//! The build refuses an autorepeat written in part (G2024); a press counts
//! one `autorepeat` event for each repeat that fell due, each wait counted
//! from the time the repeat before it was due, so the count a second is the
//! written one whatever the frames.
use gogo_ui::input::{EventKind, Input, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Action, NodeId};
use gogo_ui::runtime::{DISABLED, resolve_animated};
use gogo_ui::{KeptFrame, Page, Runtime, Severity, Visibility, compile, has_errors};
use gogo_ui::PointEpx;

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A page with one Button, 100 x 100 at the top left, whose line ends
/// with `words`.
fn button(words: &str) -> String {
    format!("View page {{\n    Button step width=100, height=100, halign=left, valign=top, on:press=Step, {words}\n}}\n")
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
/// input's own clock.
struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    /// Seconds since the page started.
    now: f64,
}

impl Fx {
    fn new(src: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{src}\n{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), now: 0.0 };
        fx.lay();
        fx
    }

    fn lay(&mut self) {
        self.kept = KeptFrame::fresh(&self.page, resolve_animated(&self.page, &mut self.rt), VIEW, &FixedAdvance);
    }

    /// A finger on the Button's middle.
    fn finger(&mut self, phase: Phase) {
        self.finger_at(phase, PointEpx::new(50.0, 50.0));
    }

    /// A finger at `at`.
    fn finger_at(&mut self, phase: Phase, at: PointEpx) {
        let t = Touch { phase, at, t: self.now, id: 1, ..Touch::PLAIN };
        let _ = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, t);
    }

    /// One frame, `dt` seconds after the last.
    ///
    /// Returns how many `autorepeat` events it counted, and whether the
    /// input asks for the next frame.
    fn frame(&mut self, dt: f32) -> (usize, bool) {
        self.now += f64::from(dt);
        self.rt.tick(&mut self.page, dt);
        self.lay();
        let is_moving: bool = self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt);
        let events = self.input.take_autorepeats();
        for event in &events {
            assert_eq!(event.kind, EventKind::Autorepeat, "{events:?}");
            assert!(matches!(event.action, Some(Action::Named(id)) if self.page.str(id) == "Step"), "the line's handler: {events:?}");
        }
        (events.len(), is_moving)
    }

    /// Frames of `dt` seconds for `secs` seconds.
    ///
    /// Returns how many `autorepeat` events they counted in all.
    fn run(&mut self, secs: f32, dt: f32) -> usize {
        let frames: usize = (secs / dt).round() as usize;
        (0..frames).map(|_| self.frame(dt).0).sum()
    }
}

/// An even pace: the first repeat after `autorepeat_after_sec=`, then
/// `autorepeat_per_sec=` a second, the same count at 60 frames a second,
/// at 24, and in one late frame that counts every repeat it missed.
#[test]
fn a_held_button_repeats_on_the_clock_whatever_the_frames() {
    let src: String = button("autorepeat_after_sec=0.5, autorepeat_per_sec=10, on:autorepeat=Step");
    for dt in [1.0 / 60.0, 1.0 / 24.0] {
        let mut fx = Fx::new(&src);
        fx.finger(Phase::Down);
        assert_eq!(fx.run(0.45, dt), 0, "dt {dt}: nothing before the first wait");
        // Repeats due at 0.5, 0.6 … 1.5 s: eleven by 1.55 s.
        assert_eq!(fx.run(1.1, dt), 11, "dt {dt}: one at 0.5 s, then ten a second");
        assert!(fx.frame(dt).1, "dt {dt}: a held repeat asks for the next frame");
    }
    let mut fx = Fx::new(&src);
    fx.finger(Phase::Down);
    assert_eq!(fx.frame(0.45).0, 0);
    assert_eq!(fx.frame(0.4).0, 4, "a frame that came 0.4 s late counts the repeats due at 0.5, 0.6, 0.7 and 0.8 s");
    assert_eq!(fx.frame(0.03).0, 0, "the next is due at 0.9 s");
    assert_eq!(fx.frame(0.04).0, 1);
}

/// A pace that speeds up: today's undo of the paint app, 5 a second to
/// 30 within 0.9 s. The first repeat after 0.225 s, each wait shorter
/// than the one before, then 30 a second on the clock.
#[test]
fn a_repeat_that_speeds_up_reaches_its_top_pace_on_time() {
    let mut fx = Fx::new(&button("autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30], autorepeat_speed_up_sec=0.9, on:autorepeat=Step"));
    fx.finger(Phase::Down);
    // Read the due times at 1 ms frames.
    let mut due_at: Vec<f64> = Vec::new();
    for _ in 0..3000 {
        if fx.frame(0.001).0 > 0 {
            due_at.push(fx.now);
        }
    }
    assert!((due_at[0] - 0.225).abs() < 0.0015, "the first repeat after 0.225 s: {}", due_at[0]);
    assert!((due_at[1] - due_at[0] - 0.2).abs() < 0.0015, "then a wait of 1/5 s: {due_at:?}");
    let waits: Vec<f64> = due_at.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(waits.windows(2).all(|w| w[1] <= w[0] + 0.0015), "each wait no longer than the one before: {waits:?}");
    // Eight waits, from 1/5 s down to 1/30 s, end near 0.225 + 0.93 s.
    let top_from: f64 = due_at[8];
    assert!((top_from - 1.158).abs() < 0.01, "the top pace from about 1.16 s: {top_from}");
    let in_last_second: usize = due_at.iter().filter(|t| **t > 2.0 && **t <= 3.0).count();
    assert_eq!(in_last_second, 30, "30 a second at the top");
}

/// The repeats stop with the press: a lift, and no frame is asked for
/// after it.
#[test]
fn the_lift_stops_the_repeats() {
    let mut fx = Fx::new(&button("autorepeat_after_sec=0.2, autorepeat_per_sec=10, on:autorepeat=Step"));
    fx.finger(Phase::Down);
    assert_eq!(fx.run(0.35, 1.0 / 60.0), 2, "due at 0.2 and 0.3 s");
    fx.finger(Phase::Up);
    let (count, is_moving) = fx.frame(1.0);
    assert!(count == 0 && !is_moving, "no repeat after the lift, and no frame asked for: {count} {is_moving}");
}

/// The repeats stop when the Button turns disabled, gone or hidden under
/// a finger held still (no samples come): an undo button that turns
/// disabled at the history's start.
#[test]
fn a_button_turned_off_under_a_still_finger_stops_repeating() {
    let src: String = button("autorepeat_after_sec=0.2, autorepeat_per_sec=10, on:autorepeat=Step");
    for (way, turn_off) in [
        ("disabled", (|fx: &mut Fx, step| fx.rt.set_state(step, DISABLED, true)) as fn(&mut Fx, NodeId)),
        ("gone", |fx: &mut Fx, step| fx.rt.set_visible(&mut fx.page, step, false)),
    ] {
        let mut fx = Fx::new(&src);
        let step: NodeId = fx.page.find("step").unwrap();
        fx.finger(Phase::Down);
        assert_eq!(fx.run(0.35, 1.0 / 60.0), 2, "{way}: due at 0.2 and 0.3 s");
        turn_off(&mut fx, step);
        let (count, is_moving) = fx.frame(1.0);
        assert!(count == 0 && !is_moving, "{way}: no repeat once the Button is {way}, and no frame asked for: {count} {is_moving}");
    }
}

/// The repeats stop when a box around the Button turns gone or hidden
/// under a finger held still: a toolbar that hides while its undo button
/// is held. The Button's own line still reads visible.
#[test]
fn a_button_in_a_panel_that_hides_stops_repeating() {
    let src: &str = "View page {
    Panel bar width=200, height=200, halign=left, valign=top {
        Panel inner width=fill, height=fill {
            Button step width=100, height=100, halign=left, valign=top, on:press=Step,
                autorepeat_after_sec=0.2, autorepeat_per_sec=10, on:autorepeat=Step
        }
    }
}
";
    for (way, visibility) in [("gone", Visibility::Gone), ("hidden", Visibility::SpaceOnly)] {
        let mut fx = Fx::new(src);
        let bar: NodeId = fx.page.find("bar").unwrap();
        fx.finger(Phase::Down);
        assert_eq!(fx.run(0.35, 1.0 / 60.0), 2, "{way}: due at 0.2 and 0.3 s");
        fx.rt.set_visibility(&mut fx.page, bar, visibility);
        let (count, is_moving) = fx.frame(1.0);
        assert!(count == 0 && !is_moving, "{way}: no repeat once the Panel around the Button is {way}, and no frame asked for: {count} {is_moving}");
    }
}

/// One widget placed twice: its Button repeats where the line that
/// places it writes the pace, and only taps where the line does not. The
/// pace is no `$param`: a word the widget does not name passes to its
/// root, the Button.
///
/// Needed because a `$param` for the pace has no "no repeat" default, so
/// an app would write the same widget twice, once with the repeat.
#[test]
fn a_widgets_button_repeats_where_its_placement_writes_the_pace() {
    let widget: &str = "widget IconButton $label=\"\" {
    signal tapped, pressed, repeated
    Button width=100, height=100, text=$label, on:activate=emit(tapped), on:press=emit(pressed), on:autorepeat=emit(repeated)
}
";
    let src: String = format!("{widget}View page {{
    IconButton step label=\"undo\", halign=left, valign=top, autorepeat_after_sec=0.2, autorepeat_per_sec=10,
        on:pressed=Step, on:repeated=Step
    IconButton plain label=\"back\", halign=right, valign=top, on:tapped=Back
}}
");
    let mut fx = Fx::new(&src);
    fx.finger(Phase::Down);
    assert_eq!(fx.run(0.35, 1.0 / 60.0), 2, "the placement with a pace repeats: due at 0.2 and 0.3 s");
    fx.finger(Phase::Up);
    // The other placement, at the view's right edge: held, it never repeats.
    let on_plain: PointEpx = PointEpx::new(350.0, 50.0);
    fx.finger_at(Phase::Down, on_plain);
    let (count, is_moving) = fx.frame(1.0);
    assert!(count == 0 && !is_moving, "the placement with no pace does not repeat: {count} {is_moving}");
    fx.finger_at(Phase::Up, on_plain);
    // A pace nobody hears is refused where it is placed, as on a Button's own line.
    let unheard: String = format!("{widget}View page {{
    IconButton step label=\"undo\", autorepeat_after_sec=0.2, autorepeat_per_sec=10, on:pressed=Step
}}
");
    assert!(error_text(&unheard).contains("no line hears it"), "{}", error_text(&unheard));
}

/// The words take theme values (`$name`), as any number word does: one
/// pace written once for every undo button of an app. A theme value that
/// is no number is refused as the number written in place would be.
#[test]
fn the_words_take_theme_values() {
    let words: &str = "autorepeat_after_sec=$wait, autorepeat_per_sec=$pace, autorepeat_speed_up_sec=$speedUp, on:autorepeat=Step";
    let mut fx = Fx::new(&format!("$wait = 0.2
$pace = [5, 30]
$speedUp = 0.9
{}", button(words)));
    fx.finger(Phase::Down);
    assert_eq!(fx.run(0.25, 1.0 / 60.0), 1, "the first repeat after the theme's 0.2 s");
    assert_eq!(fx.run(0.2, 1.0 / 60.0), 1, "then the theme's 5 a second");
    let refused: String = error_text(&format!("$wait = 0
$pace = [5, 30]
$speedUp = 0.9
{}", button(words)));
    assert!(refused.contains("`autorepeat_after_sec=` is the wait"), "a theme wait of 0 is refused: {refused}");
}

/// The build refuses an autorepeat written in part, out of range, in a
/// `when`, or on a box that is no Button.
#[test]
fn the_build_refuses_an_autorepeat_written_in_part() {
    let refused: &[(&str, &str)] = &[
        ("on:autorepeat=Step", "needs `autorepeat_after_sec=` and `autorepeat_per_sec=`"),
        ("autorepeat_after_sec=0.5, autorepeat_per_sec=10", "no line hears it"),
        ("autorepeat_per_sec=10, on:autorepeat=Step", "needs `autorepeat_after_sec=`"),
        ("autorepeat_after_sec=0.5, on:autorepeat=Step", "needs `autorepeat_per_sec=`"),
        ("autorepeat_after_sec=0, autorepeat_per_sec=10, on:autorepeat=Step", "a number above 0"),
        ("autorepeat_after_sec=0.5, autorepeat_per_sec=[30, 5], autorepeat_speed_up_sec=1, on:autorepeat=Step", "the second number higher"),
        ("autorepeat_after_sec=0.5, autorepeat_per_sec=[5, 30], on:autorepeat=Step", "say in how many seconds"),
        ("autorepeat_after_sec=0.5, autorepeat_per_sec=10, autorepeat_speed_up_sec=1, on:autorepeat=Step", "keeps the pace even"),
    ];
    for (words, said) in refused {
        let src: String = button(words);
        assert!(error_codes(&src).contains(&"G2024".to_string()), "{words}: {:?}", error_codes(&src));
        assert!(error_text(&src).contains(said), "{words}: {}", error_text(&src));
    }
    let in_when: &str = "View page {\n    Button step width=100, height=100, autorepeat_after_sec=0.5, autorepeat_per_sec=10, on:autorepeat=Step {\n        when held autorepeat_per_sec=20\n    }\n}\n";
    assert!(error_text(in_when).contains("read when the finger lands"), "{}", error_text(in_when));
    let on_label: &str = "View page {\n    Label note text=\"x\", on:autorepeat=Step\n}\n";
    assert!(error_text(on_label).contains("fires only on a Button that repeats while held"), "{}", error_text(on_label));
    let word_on_label: &str = "View page {\n    Label note text=\"x\", autorepeat_per_sec=10\n}\n";
    assert!(error_text(word_on_label).contains("is a Button's word"), "{}", error_text(word_on_label));
    let whole: String = button("autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30], autorepeat_speed_up_sec=0.9, on:autorepeat=Step");
    assert!(error_codes(&whole).is_empty(), "{}", error_text(&whole));
}
