//! Widgets with code on TurboDot. A widget whose file has a `code` line
//! (`code crate::custom_stepper_with_int32::CustomStepperWithInt32`) has a
//! struct of its own (`impl Widget`), and the build writes the rest: the
//! widget's signal and handler enums, each page's `Widgets`, a field per
//! placed instance, and the routing that hands an event to the instance it
//! happened in and each signal to the handler its placement names
//! (`on:changed=`).
//!
//! - `custom_stepper_with_int32`: a whole number with a minus and a
//!   plus button.
//! - `size_picker`: a width and a height, each a CustomStepperWithInt32
//!   inside it; its signal carries a type of its own (`Size`).
//! - `fader`: a widget with code and a slider behavior. The behavior
//!   moves the number, the code shows it and tells the page; the root's
//!   press and release raise the drag's two ends straight out.
//! - `note`: a widget with code and no `signal` line, a line of text the
//!   page's code writes.
//! - `shape_picker`: a widget with code and a `choice`; the pick reaches
//!   its code as the choice's own enum (`ShapePickerShape`), and its code
//!   writes a pick with it (`rt.pick`).
//! - `drawer`: a widget with code and an arrangement of its own; its
//!   code hears a flip land (`on:arrangement_settled=`) and tells the
//!   page once the strip has closed.
//! - `counter_page`: places a CustomStepperWithInt32, a SizePicker, a
//!   CustomStepperWithInt32 inside a widget with no code (`LabeledStepper`,
//!   which passes its signal on), a Fader, Notes, a CustomStepperWithInt32
//!   whose signal plays an anim (`play(flash)`), a ShapePicker, and a
//!   `choice` of its own, heard as its enum (`counter_page::Speed`).
//!
//! Run it with `cargo run -p turbodot-example-widgets`.

mod counter_page;
mod drawer;
mod fader;
mod note;
mod shape_picker;
mod size_picker;
mod custom_stepper_with_int32;

turbodot::built_pages!();

use counter_page::CounterPage;
use turbodot::{Program, StartOptions};

/// Opens a window on the counter page, stays until it is closed.
///
/// Returns why the page or the window could not show.
fn main() -> Result<(), String> {
    let program: Program<()> = Program::new(&ui::BUILT, (), CounterPage::new())?;
    turbodot::start(StartOptions::window("Widgets", 480.0, 640.0), program)
}

#[cfg(test)]
mod tests {
    use turbodot::Program;
    use turbodot::alloc_count::{self, CountingAlloc};
    use turbodot::gogo::{Event, EventKind, NodeId, PropKey, Value, WidgetSet, resolve};
    use turbodot::prelude::*;

    use super::*;
    use crate::size_picker::Size;
    use crate::ui::counter_page::{self, Handler};

    #[global_allocator]
    static ALLOC: CountingAlloc = CountingAlloc;

    /// Held by every test for as long as it runs.
    ///
    /// Needed because the allocation count is of the whole process: a test
    /// on another thread at the same time adds its allocations to it.
    static ONE_TEST_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    const PAGE: counter_page::Names = counter_page::NAMES;

    /// Size tests lay the page out for, in epx.
    const SIZE_EPX: (f32, f32) = (480.0, 640.0);

    /// Program on the counter page after its first frame.
    fn started() -> Program<()> {
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), CounterPage::new()).expect("the page can be shown");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
        program
    }

    /// What the page heard.
    fn heard(program: &Program<()>) -> Vec<Handler> {
        program.page::<CounterPage>().expect("the counter page is on screen").heard.clone()
    }

    /// The text a label shows.
    fn text(program: &Program<()>, node: NodeId) -> String {
        let ui = program.ui();
        match resolve(&ui.page, &ui.runtime).prop(&ui.page, node, PropKey::Text) {
            Some(Value::VText { text, .. }) => ui.page.str(text).to_string(),
            other => panic!("{node:?} shows no text: {other:?}"),
        }
    }

    /// A tap on a CustomStepperWithInt32's plus reaches the
    /// CustomStepperWithInt32's code, which shows the new number and raises a
    /// signal; the page hears it as the handler its placement names, in the
    /// same call.
    ///
    /// Needed because a widget's code that never hears its taps looks
    /// right and does nothing.
    #[test]
    fn a_tap_on_a_stepper_reaches_its_code_and_its_signal_reaches_the_page() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        program.tap(PAGE.count.plus, 1.0);
        program.tap(PAGE.count.plus, 2.0);
        program.tap(PAGE.count.minus, 3.0);
        assert_eq!(heard(&program), [Handler::CountChanged(1), Handler::CountChanged(2), Handler::CountChanged(1)]);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(text(&program, PAGE.count.value), "1");
    }

    /// A CustomStepperWithInt32 inside a widget with code signals that
    /// widget's code, and the page hears that widget's signal: the size, with
    /// both numbers.
    #[test]
    fn a_stepper_inside_a_widget_with_code_signals_through_that_widget() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        program.tap(PAGE.size.width_stepper.plus, 1.0);
        program.tap(PAGE.size.height_stepper.plus, 2.0);
        program.tap(PAGE.size.height_stepper.plus, 3.0);
        assert_eq!(heard(&program), [Handler::SizeChanged(Size { width: 2, height: 1 }), Handler::SizeChanged(Size { width: 2, height: 2 }), Handler::SizeChanged(Size { width: 2, height: 3 })]);
    }

    /// A CustomStepperWithInt32 inside a widget with no code is the page's
    /// own to route (its field is `zoom_stepper`): its signal passes out as
    /// that widget's `stepped`, with its number, to the handler the page's
    /// line names.
    #[test]
    fn a_stepper_inside_a_widget_without_code_signals_the_page() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        program.tap(PAGE.zoom.stepper.minus, 1.0);
        assert_eq!(heard(&program), [Handler::ZoomStepped(-1)]);
    }

    /// A drag on a Fader, a widget with code and a slider behavior: the
    /// behavior moves the number, the Fader's code shows it and tells the
    /// page, and the root's press and release raise the drag's two ends;
    /// the page hears each as the handler its placement names, in order.
    ///
    /// Needed because a page with two sliders must know which one a drag
    /// began on (a host pauses a live preview between the two ends).
    #[test]
    fn a_drag_on_a_fader_reaches_its_code_and_the_page_hears_which_fader() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        // The track spans the control's whole width.
        let track: turbodot::gogo::Rect = program.ui().layout().expect("laid out").rect(PAGE.volume.root);
        assert!(track.w > 0.0, "the Fader is laid out: {track:?}");
        let y: f32 = track.y + track.h / 2.0;
        program.touch(Phase::Down, track.x + track.w * 0.25, y, 1.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        program.touch(Phase::Move, track.x + track.w * 0.5, y, 1.1);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        program.touch(Phase::Up, track.x + track.w * 0.5, y, 1.2);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        let got: Vec<Handler> = heard(&program);
        assert_eq!(got.first(), Some(&Handler::VolumeGrabbed), "{got:?}");
        assert_eq!(got.last(), Some(&Handler::VolumeLetGo), "the end comes after the last value: {got:?}");
        let values: Vec<f32> = got.iter().filter_map(|h| if let Handler::VolumeChanged(v) = h { Some(*v) } else { None }).collect();
        assert_eq!(values.len(), 2, "the press's jump and the move, each once: {got:?}");
        assert!((values[0] - 25.0).abs() < 1.0 && (values[1] - 50.0).abs() < 1.0, "{values:?}");
        assert_eq!(program.page::<CounterPage>().expect("on screen").widgets.volume.value(), values[1]);
        assert_eq!(text(&program, PAGE.volume.value), "50");
    }

    /// A CustomStepperWithInt32 in a row the page made signals with the row's
    /// place; the row's struct was made and loaded with the row, and the page
    /// wrote into it at once.
    ///
    /// Needed for rows a page makes while it runs (a list of settings,
    /// one row per setting): their widgets would hear nothing otherwise.
    #[test]
    fn a_stepper_in_a_row_signals_with_its_row() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        let rows: Vec<NodeId> = program.ui().rows(PAGE.lines);
        assert_eq!(rows.len(), crate::counter_page::LINES);
        let second: counter_page::LinesSlot = PAGE.lines.at(rows[1]);
        assert_eq!(text(&program, second.amount.value), "10", "the page wrote into the row's CustomStepperWithInt32 at load");
        program.tap(second.amount.plus, 1.0);
        let third: counter_page::LinesSlot = PAGE.lines.at(rows[2]);
        program.tap(third.amount.minus, 2.0);
        assert_eq!(heard(&program), [Handler::AmountChanged(1, 11), Handler::AmountChanged(2, 19)]);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(text(&program, second.amount.value), "11");
    }

    /// A row made after the page loaded gets its struct at the next frame,
    /// loaded, without the page asking: its CustomStepperWithInt32 shows 0
    /// and signals.
    #[test]
    fn a_row_made_later_gets_its_widgets_at_the_next_frame() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        {
            let ui: &mut PageUi = program.ui_mut();
            ui.runtime.set_count(&mut ui.page, PAGE.lines, crate::counter_page::LINES + 1);
        }
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        let rows: Vec<NodeId> = program.ui().rows(PAGE.lines);
        let last: counter_page::LinesSlot = PAGE.lines.at(rows[crate::counter_page::LINES]);
        assert_eq!(program.page::<CounterPage>().expect("on screen").widgets.lines.len(), crate::counter_page::LINES + 1);
        assert_eq!(text(&program, last.amount.value), "0", "loaded with its row");
        program.tap(last.amount.plus, 1.0);
        assert_eq!(heard(&program), [Handler::AmountChanged(crate::counter_page::LINES, 1)]);
    }

    /// A signal of a widget with code wired to an action (`on:changed=
    /// play(flash)`): the routing carries the action out once the widget's
    /// code returns, the page hears nothing, and the widget's code still
    /// runs (its number shows). Routing it allocates nothing once warm.
    ///
    /// Needed because the placement of a widget with code takes the same
    /// words as any other: a page writer need not know which has code.
    #[test]
    fn a_signal_of_code_wired_to_an_action_runs_it_with_no_page_code() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        let flash = program.ui().page.intern_lookup("flash");
        assert!(!program.ui().runtime.is_playing_id(flash));
        program.tap(PAGE.blink.plus, 1.0);
        assert!(program.ui().runtime.is_playing_id(flash), "`play(flash)` ran");
        assert!(heard(&program).is_empty(), "the page heard nothing: {:?}", heard(&program));
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(text(&program, PAGE.blink.value), "1", "the widget's code ran too");
        let mut widgets: counter_page::Widgets = counter_page::Widgets::new();
        {
            let ui = program.ui_mut();
            widgets.load(&mut ui.page, &mut ui.runtime);
        }
        // A step up and one down: the number shows the same two texts.
        let plus: Event = Event::on(&program.ui().page, PAGE.blink.plus, EventKind::Activate);
        let minus: Event = Event::on(&program.ui().page, PAGE.blink.minus, EventKind::Activate);
        let mut step_and_frame = |program: &mut Program<()>| {
            for event in [&plus, &minus] {
                let ui = program.ui_mut();
                assert!(widgets.route(&mut ui.page, &mut ui.runtime, event, &mut |handler| panic!("no handler: {handler:?}")), "the event is a widget's");
            }
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.3);
        };
        for _ in 0..10 {
            step_and_frame(&mut program);
        }
        let before: u64 = alloc_count::allocations();
        for _ in 0..50 {
            step_and_frame(&mut program);
        }
        let made: u64 = alloc_count::allocations() - before;
        assert_eq!(made, 0, "100 routed events with their action and 50 frames allocated {made} times");
    }

    /// The page's own call into a widget raises no signal: Reset sets the
    /// CustomStepperWithInt32 to 0 and the page hears only the Reset button.
    #[test]
    fn a_page_s_own_call_into_a_widget_raises_no_signal() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        program.tap(PAGE.count.plus, 1.0);
        program.tap(PAGE.reset, 2.0);
        assert_eq!(heard(&program), [Handler::CountChanged(1), Handler::Reset]);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(text(&program, PAGE.count.value), "0");
    }

    /// A widget with code and no `signal` line, on the page and in each
    /// row: it is made and loaded with the page or its row, the page's code
    /// writes into it, and the page hears nothing from it (the page's
    /// `Handler` has no variant for it, which `CounterPage::handle`'s
    /// match with no catch-all arm shows).
    ///
    /// Needed for a widget whose code only keeps what it shows (a help
    /// line under a settings row): its signal and handler enums have no
    /// variants.
    #[test]
    fn a_widget_with_code_and_no_signal_is_loaded_and_written_and_signals_nothing() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        assert_eq!(text(&program, PAGE.status.root), "Ready", "loaded with the page");
        let rows: Vec<NodeId> = program.ui().rows(PAGE.lines);
        for (line, row) in rows.iter().enumerate() {
            assert_eq!(text(&program, PAGE.lines.at(*row).hint.root), crate::counter_page::HINTS[line], "the page wrote into row {line}'s Note");
        }
        program.tap(PAGE.status.root, 1.0);
        program.tap(PAGE.reset, 2.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(heard(&program), [Handler::Reset], "a tap on a Note reaches no handler");
        assert_eq!(text(&program, PAGE.status.root), "Reset");
        assert_eq!(program.page::<CounterPage>().expect("on screen").widgets.status.text(), "Reset");
    }

    /// A widget that needs frames keeps them coming, placed on the page
    /// or in a row of a `repeat`: the engine asks each one at a frame's
    /// end (`Widget::needs_frames`), and stops drawing when all say no.
    ///
    /// Needed because a widget's text shown for a while would stay
    /// until the next touch.
    #[test]
    fn a_widget_that_needs_frames_keeps_them_coming() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        for _ in 0..30 {
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        }
        assert!(!program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016), "a still page: no frame is asked for");
        // A Note placed on the page.
        assert!(program.with_page::<CounterPage>(|page, host| page.widgets.status.say_for(&mut host.ui.page, &mut host.ui.runtime, "Saved", 1.0)));
        assert!(program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.6), "the Note shows its text for a while");
        assert_eq!(text(&program, PAGE.status.root), "Saved");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.6);
        assert_eq!(text(&program, PAGE.status.root), "Ready", "its time is up: the text it keeps");
        assert!(!program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016), "and it asks for no frame");
        // A Note in a row.
        assert!(program.with_page::<CounterPage>(|page, host| page.widgets.lines[1].hint.say_for(&mut host.ui.page, &mut host.ui.runtime, "Saved", 1.0)));
        assert!(program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.6), "the row's Note shows its text for a while");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.6);
        assert!(!program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016), "and asks for no frame after");
    }

    /// The widgets load when the page is made, a widget's inner widgets
    /// before it: the SizePicker's steppers show 1, the value it set after
    /// they showed 0.
    #[test]
    fn widgets_load_before_the_page_shows_inner_ones_first() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let program: Program<()> = started();
        assert_eq!(text(&program, PAGE.count.value), "0");
        assert_eq!(text(&program, PAGE.size.width_stepper.value), "1");
        assert_eq!(text(&program, PAGE.size.height_stepper.value), "1");
        assert_eq!(program.page::<CounterPage>().expect("on screen").widgets.size.size(), Size { width: 1, height: 1 });
    }

    /// Routing an event to a widget two levels down, its signal up through
    /// the widget around it to the page, and the frame after it, allocate
    /// nothing once warm.
    ///
    /// A frame comes after each event, as in a program: the runtime keeps
    /// the texts a widget rewrote until the next layout.
    #[test]
    fn routing_an_event_to_a_widget_allocates_nothing() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        let mut widgets: counter_page::Widgets = counter_page::Widgets::new();
        {
            let ui = program.ui_mut();
            widgets.load(&mut ui.page, &mut ui.runtime);
        }
        let page = &program.ui().page;
        let plus: Event = Event::on(page, PAGE.size.width_stepper.plus, EventKind::Activate);
        let minus: Event = Event::on(page, PAGE.size.width_stepper.minus, EventKind::Activate);
        // And a CustomStepperWithInt32 in a row.
        let row: NodeId = program.ui().rows(PAGE.lines)[1];
        let row_plus: Event = Event::on(page, PAGE.lines.at(row).amount.plus, EventKind::Activate);
        let row_minus: Event = Event::on(page, PAGE.lines.at(row).amount.minus, EventKind::Activate);
        let mut signals: u32 = 0;
        let mut step_and_frame = |program: &mut Program<()>, signals: &mut u32| {
            for event in [&plus, &minus, &row_plus, &row_minus] {
                let ui = program.ui_mut();
                assert!(widgets.route(&mut ui.page, &mut ui.runtime, event, &mut |_| *signals += 1), "the event is a widget's");
            }
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        };
        for _ in 0..10 {
            step_and_frame(&mut program, &mut signals);
        }
        let before: u64 = alloc_count::allocations();
        for _ in 0..50 {
            step_and_frame(&mut program, &mut signals);
        }
        let made: u64 = alloc_count::allocations() - before;
        assert_eq!(signals, 240, "each event reached the page as one signal");
        assert_eq!(made, 0, "200 routed events and their 50 frames allocated {made} times");
    }

    /// A window tall enough for every row of the counter page, in epx: the
    /// ShapePicker and the page's choice sit under the Reset button.
    const TALL_EPX: f32 = 1200.0;

    /// A tap on a radio of a choice in a widget with code reaches that
    /// code as the choice's enum, and the page hears the widget's signal;
    /// a tap on a radio of the page's own choice reaches the page as that
    /// choice's enum, by the handler of the choice's name (and the radio's
    /// own tap its own handler); a re-tap reports no pick. Picks the page's
    /// code writes (`rt.pick`, on Reset) turn the radios on and report
    /// nothing. Routing a pick and writing one allocate nothing once warm.
    ///
    /// Needed because a pick read by a name or a number goes wrong without
    /// a word: inside a widget a radio's name is a path, and a radio added
    /// to the file is picked by no code.
    #[test]
    fn a_pick_reaches_code_as_its_choice_s_enum() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        program.frame(SIZE_EPX.0, TALL_EPX, 0.016);
        let is_on = |program: &Program<()>, radio: NodeId| program.ui().runtime.has(radio, turbodot::gogo::runtime::SELECTED);
        assert!(is_on(&program, PAGE.shape.circle) && is_on(&program, PAGE.slow), "each `value=` starts its choice, in a widget's body and on the page");
        program.tap(PAGE.shape.star, 1.0);
        program.tap(PAGE.fast, 2.0);
        program.tap(PAGE.fast, 3.0);
        assert_eq!(heard(&program), [Handler::ShapeChanged(crate::ui::ShapePickerShape::Star), Handler::Speed(counter_page::Speed::Fast), Handler::Fast, Handler::Fast]);
        assert_eq!(program.page::<CounterPage>().expect("on screen").widgets.shape.shape(), crate::ui::ShapePickerShape::Star);
        program.tap(PAGE.reset, 4.0);
        program.frame(SIZE_EPX.0, TALL_EPX, 0.016);
        assert_eq!(heard(&program).len(), 5, "Reset alone: {:?}", heard(&program));
        assert!(is_on(&program, PAGE.shape.circle) && !is_on(&program, PAGE.shape.star), "the code's pick turned its radio on and the others off");
        assert!(is_on(&program, PAGE.slow) && !is_on(&program, PAGE.fast));
        program.ui_mut().runtime.pick(PAGE.speed, counter_page::Speed::Fast);
        assert!(program.with_page::<CounterPage>(|page, host| page.widgets.shape.set_shape(&mut host.ui.runtime, crate::ui::ShapePickerShape::Square)));
        assert!(is_on(&program, PAGE.fast) && !is_on(&program, PAGE.slow), "a pick from code turns its radio on");
        assert!(is_on(&program, PAGE.shape.square) && !is_on(&program, PAGE.shape.circle));

        let mut widgets: counter_page::Widgets = counter_page::Widgets::new();
        {
            let ui = program.ui_mut();
            widgets.load(&mut ui.page, &mut ui.runtime);
        }
        let page = &program.ui().page;
        let square: Event = Event::on(page, PAGE.shape.square, EventKind::Change(Value::VPick(1)));
        let star: Event = Event::on(page, PAGE.shape.star, EventKind::Change(Value::VPick(2)));
        let mut shapes: Vec<Handler> = Vec::with_capacity(256);
        let mut pick_and_frame = |program: &mut Program<()>, shapes: &mut Vec<Handler>| {
            for event in [&square, &star] {
                let ui = program.ui_mut();
                assert!(widgets.route(&mut ui.page, &mut ui.runtime, event, &mut |handler| shapes.push(handler)), "the event is a widget's");
            }
            let ui = program.ui_mut();
            ui.runtime.pick(PAGE.speed, counter_page::Speed::Fast);
            ui.runtime.pick(PAGE.speed, counter_page::Speed::Slow);
            program.frame(SIZE_EPX.0, TALL_EPX, 0.016);
        };
        for _ in 0..10 {
            pick_and_frame(&mut program, &mut shapes);
        }
        assert_eq!(shapes[..2], [Handler::ShapeChanged(crate::ui::ShapePickerShape::Square), Handler::ShapeChanged(crate::ui::ShapePickerShape::Star)]);
        shapes.clear();
        let before: u64 = alloc_count::allocations();
        for _ in 0..50 {
            pick_and_frame(&mut program, &mut shapes);
        }
        let made: u64 = alloc_count::allocations() - before;
        assert_eq!(shapes.len(), 100, "each routed pick reached the page as one signal");
        assert_eq!(made, 0, "100 routed picks, 100 written and their 50 frames allocated {made} times");
    }

    /// The counter page's `Widgets`, counting what the engine calls.
    struct CountedWidgets {
        widgets: counter_page::Widgets,
        loads: u32,
        frames: u32,
        after_layouts: u32,
        /// How many frames the widgets ask for, from the first.
        frames_asked: u32,
    }

    impl WidgetSet<Handler> for CountedWidgets {
        fn route(&mut self, page: &mut turbodot::gogo::Page, rt: &mut turbodot::gogo::Runtime, event: &Event, heard: &mut dyn FnMut(Handler)) -> bool {
            self.widgets.route(page, rt, event, heard)
        }
        fn load(&mut self, page: &mut turbodot::gogo::Page, rt: &mut turbodot::gogo::Runtime) {
            self.loads += 1;
            self.widgets.load(page, rt);
        }
        fn frame(&mut self, page: &mut turbodot::gogo::Page, rt: &mut turbodot::gogo::Runtime, dt_sec: f32) {
            self.frames += 1;
            self.widgets.frame(page, rt, dt_sec);
        }
        fn needs_frames(&self) -> bool {
            self.frames <= self.frames_asked || self.widgets.needs_frames()
        }
        fn after_layout(&mut self, page: &mut turbodot::gogo::Page, rt: &mut turbodot::gogo::Runtime, rects: &[turbodot::gogo::Rect]) {
            assert!(!rects.is_empty(), "the page's rectangles of this frame");
            self.after_layouts += 1;
            self.widgets.after_layout(page, rt, rects);
        }
    }

    /// The counter page with `CountedWidgets`.
    struct CountingPage {
        widgets: CountedWidgets,
    }
    impl Page for CountingPage {
        const PAGE: &'static BuiltPage = &counter_page::PAGE;
        type Handler = Handler;
        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }
        fn handle(&mut self, _host: &mut Host, _event: PageEvent<Handler>) {}
    }

    /// The engine loads the widgets once, calls their `frame` every frame
    /// before the layout and their `after_layout` after a frame that laid
    /// the page out; a frame a widget asks for keeps the program drawing.
    ///
    /// Needed because a widget with something on its way (a hold that
    /// repeats, a fade) would stop between two touches.
    #[test]
    fn the_engine_calls_the_widgets_each_frame_and_after_layout() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let page: CountingPage = CountingPage { widgets: CountedWidgets { widgets: counter_page::Widgets::new(), loads: 0, frames: 0, after_layouts: 0, frames_asked: 3 } };
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), page).expect("the page can be shown");
        let mut asks: Vec<bool> = Vec::new();
        for _ in 0..5 {
            asks.push(program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016));
        }
        let counted: &CountedWidgets = &program.page::<CountingPage>().expect("on screen").widgets;
        assert_eq!(counted.loads, 1, "loaded once, when the page was made");
        assert_eq!(counted.frames, 5, "every frame");
        assert!(counted.after_layouts >= 1, "after the first layout at least");
        assert_eq!(asks[..3], [true, true, true], "the frames the widgets asked for: {asks:?}");
        assert_eq!(asks[4], false, "and none after: {asks:?}");
        // A rewrite of a widget's text lays the page out again: its
        // `after_layout` hears of it.
        let before: u32 = counted.after_layouts;
        program.tap(PAGE.count.plus, 1.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert!(program.page::<CountingPage>().expect("on screen").widgets.after_layouts > before, "the layout of the new number");
    }

    /// The counter page as a cached page, with `CountedWidgets`.
    struct CachedCounter {
        widgets: CountedWidgets,
        heard: Vec<Handler>,
        is_busy: bool,
    }
    impl CachedPage for CachedCounter {
        const PAGE: &'static BuiltPage = &counter_page::PAGE;
        type Handler = Handler;
        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }
        fn takes_input(&self) -> bool {
            !self.is_busy
        }
        fn handle(&mut self, _host: &mut Host, event: PageEvent<Handler>) {
            self.heard.push(event.handler);
        }
        fn reopened(&mut self, _fresh: CachedCounter) {}
    }

    /// A cached page's widgets are loaded, framed and laid out, and its
    /// taps routed, as a plain page's.
    #[test]
    fn a_cached_page_s_widgets_hear_the_engine_too() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let page: CachedCounter = CachedCounter { widgets: CountedWidgets { widgets: counter_page::Widgets::new(), loads: 0, frames: 0, after_layouts: 0, frames_asked: 1 }, heard: Vec::new(), is_busy: false };
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), page).expect("the page can be shown");
        let asked: bool = program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        program.tap(PAGE.size.width_stepper.plus, 1.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        let cached: &CachedCounter = program.page::<CachedCounter>().expect("on screen");
        assert_eq!(cached.heard, [Handler::SizeChanged(Size { width: 2, height: 1 })]);
        assert_eq!((cached.widgets.loads, cached.widgets.frames), (1, 2));
        assert!(cached.widgets.after_layouts >= 1 && asked, "laid out, and the frame the widgets asked for: {asked}");
        assert_eq!(text(&program, PAGE.size.width_stepper.value), "2");
    }

    /// The counter page, busy until a test says it is not.
    struct BusyPage {
        widgets: counter_page::Widgets,
        heard: Vec<Handler>,
        is_busy: bool,
    }
    impl Page for BusyPage {
        const PAGE: &'static BuiltPage = &counter_page::PAGE;
        type Handler = Handler;
        fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
            Some(&mut self.widgets)
        }
        fn takes_input(&self) -> bool {
            !self.is_busy
        }
        fn handle(&mut self, _host: &mut Host, event: PageEvent<Handler>) {
            self.heard.push(event.handler);
        }
    }

    /// While a page takes no input, a tap on a CustomStepperWithInt32 reaches
    /// neither the CustomStepperWithInt32's code nor the page, a plain page
    /// or a cached one; once the page takes input again, a tap reaches both.
    ///
    /// Needed for a page busy over several frames (a save being drawn): a
    /// widget's code hears a tap before the page's `handle` could drop it.
    #[test]
    fn a_page_that_takes_no_input_hands_its_widgets_nothing() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let page: BusyPage = BusyPage { widgets: counter_page::Widgets::new(), heard: Vec::new(), is_busy: true };
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), page).expect("the page can be shown");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
        program.tap(PAGE.count.plus, 1.0);
        program.tap(PAGE.size.width_stepper.plus, 2.0);
        program.tap(PAGE.reset, 3.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert!(program.page::<BusyPage>().expect("on screen").heard.is_empty(), "the page heard nothing while busy");
        assert_eq!(text(&program, PAGE.count.value), "0", "the CustomStepperWithInt32's code heard no tap");
        assert_eq!(text(&program, PAGE.size.width_stepper.value), "1", "nor the one inside the SizePicker");
        assert!(program.with_page::<BusyPage>(|page, _host| page.is_busy = false));
        program.tap(PAGE.count.plus, 4.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert_eq!(program.page::<BusyPage>().expect("on screen").heard, [Handler::CountChanged(1)]);
        assert_eq!(text(&program, PAGE.count.value), "1");

        let cached: CachedCounter = CachedCounter { widgets: CountedWidgets { widgets: counter_page::Widgets::new(), loads: 0, frames: 0, after_layouts: 0, frames_asked: 0 }, heard: Vec::new(), is_busy: true };
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), cached).expect("the page can be shown");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
        program.tap(PAGE.count.plus, 1.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        assert!(program.page::<CachedCounter>().expect("on screen").heard.is_empty(), "the cached page heard nothing while busy");
        assert_eq!(text(&program, PAGE.count.value), "0", "its CustomStepperWithInt32's code heard no tap");
    }

    /// A Drawer's strip closes over 0.2 s. Its code hears the flip land
    /// (`on:arrangement_settled=PoseSettled` in its file) in the frame the
    /// strip reaches its closed height; the note it hides then is hidden
    /// in that frame's layout, and the page hears `closed` in that frame.
    /// The opening's landing reaches the code too, with `Open`; the page's
    /// line wires no handler to it, so the page hears nothing.
    ///
    /// The page's code then opens a second Drawer with no slide. That
    /// flip lands in the same frame: its code hears it and the page hears
    /// `opened` before the frame ends.
    ///
    /// Needed because code that learns of a landing one frame later
    /// leaves a frame on screen with the strip closed and the note still
    /// in it.
    #[test]
    fn a_widget_s_code_hears_its_flip_land_in_the_frame_it_lands() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = started();
        let strip_height = |program: &Program<()>| -> f32 { program.ui().layout().expect("laid out").rect(PAGE.drawer.strip).h };
        let is_note_gone = |program: &Program<()>| -> bool {
            let ui = program.ui();
            ui.kept.look().gone(&ui.page, PAGE.drawer.note)
        };
        assert!(strip_height(&program) == 20.0 && is_note_gone(&program), "closed at rest");
        program.tap(PAGE.drawer.flip, 1.0);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        let opening: f32 = strip_height(&program);
        assert!(opening > 20.0 && opening < 80.0 && !is_note_gone(&program), "the strip grows with its note in it: {opening}");
        for _ in 0..20 {
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        }
        assert!(strip_height(&program) == 80.0 && !is_note_gone(&program) && heard(&program).is_empty(), "open: the page heard nothing");
        program.tap(PAGE.drawer.flip, 2.0);
        let mut frames: u32 = 0;
        loop {
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
            frames += 1;
            let height: f32 = strip_height(&program);
            if !heard(&program).is_empty() {
                assert_eq!(height, 20.0, "the strip has landed");
                assert!(is_note_gone(&program), "the note is hidden in the frame the strip lands");
                assert_eq!(heard(&program), [Handler::DrawerClosed, Handler::EchoOpened], "the second drawer's flip, made with no motion at the first one's landing, lands in the same frame");
                let ui = program.ui();
                assert!(ui.layout().expect("laid out").rect(PAGE.echo.strip).h == 80.0 && !ui.kept.look().gone(&ui.page, PAGE.echo.note), "the second drawer shows open, with its note, in that frame");
                break;
            }
            assert!(height > 20.0 && !is_note_gone(&program), "frame {frames}: the strip is closed at {height} and its code has not heard");
            assert!(frames < 40, "the strip never landed");
        }
        assert!(frames >= 12, "0.2 s is 13 frames of 16 ms, the page heard after {frames}");
        // One landing, one call.
        for _ in 0..5 {
            program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.016);
        }
        assert_eq!(heard(&program), [Handler::DrawerClosed, Handler::EchoOpened]);
    }

    /// The counter page's file, with a struct that does not hand over its
    /// `Widgets`.
    struct ForgetfulPage;
    impl Page for ForgetfulPage {
        const PAGE: &'static BuiltPage = &counter_page::PAGE;
        type Handler = Handler;
        fn handle(&mut self, _host: &mut Host, _event: PageEvent<Handler>) {}
    }

    /// A page whose file places widgets with code and that hands over no
    /// `Widgets` stops when it is made, naming the fix.
    ///
    /// Needed because its widgets would look right and do nothing.
    #[test]
    #[should_panic(expected = "places widgets with code")]
    fn a_page_that_forgets_its_widgets_stops_when_it_is_made() {
        let _one = ONE_TEST_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let mut program: Program<()> = Program::new(&crate::ui::BUILT, (), ForgetfulPage).expect("the page can be shown");
        program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
    }
}
