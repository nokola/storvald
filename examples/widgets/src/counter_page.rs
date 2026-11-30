//! The page that places a CustomStepperWithInt32, a SizePicker, a
//! LabeledStepper, a Fader, Notes, a ShapePicker, a Drawer and a choice of
//! its own
//! (`ui/counter_page.gogo`).

use turbodot::prelude::*;

use crate::ui::ShapePickerShape;
use crate::ui::counter_page::{self, Handler, Speed};

/// How many lines the page makes.
pub const LINES: usize = 3;

/// The Note of each line, in order.
pub const HINTS: [&str; LINES] = ["first", "second", "third"];

/// The page, with its widgets' code and what it heard.
pub struct CounterPage {
    /// The page's instances of widgets with code, made by the build.
    pub widgets: counter_page::Widgets,
    /// Every handler the page was called with, in order. A test reads it.
    pub heard: Vec<Handler>,
}

impl CounterPage {
    pub fn new() -> CounterPage {
        CounterPage { widgets: counter_page::Widgets::new(), heard: Vec::with_capacity(64) }
    }
}

impl Page for CounterPage {
    const PAGE: &'static BuiltPage = &counter_page::PAGE;
    type Handler = Handler;

    fn widgets(&mut self) -> Option<&mut dyn WidgetSet<Handler>> {
        Some(&mut self.widgets)
    }

    /// Three lines, each with a CustomStepperWithInt32 and a Note. Their
    /// structs are made with the rows; `sync_rows` makes them now, so this
    /// call can write into them.
    fn loaded(&mut self, host: &mut Host) {
        let ui: &mut PageUi = &mut *host.ui;
        ui.runtime.set_count(&mut ui.page, counter_page::NAMES.lines, LINES);
        self.widgets.sync_rows(&mut ui.page, &mut ui.runtime);
        for (line, row) in self.widgets.lines.iter_mut().enumerate() {
            row.amount.set_value(&mut ui.page, &mut ui.runtime, line as i32 * 10);
            row.hint.set_text(&mut ui.page, &mut ui.runtime, HINTS[line]);
        }
    }

    /// The handlers the placements name, each with its signal's value, and
    /// the page's choice by its name with the pick; each of its radios'
    /// taps reaches the radio's own handler too (`Slow`, `Fast`), as any
    /// named button's does. A Note signals nothing, so it has no handler.
    /// Reset puts the shape and the speed back as picks from code, which
    /// report nothing.
    fn handle(&mut self, host: &mut Host, event: PageEvent<Handler>) {
        match &event.handler {
            Handler::Reset => {
                self.widgets.count.set_value(&mut host.ui.page, &mut host.ui.runtime, 0);
                self.widgets.status.set_text(&mut host.ui.page, &mut host.ui.runtime, "Reset");
                self.widgets.shape.set_shape(&mut host.ui.runtime, ShapePickerShape::Circle);
                host.ui.runtime.pick(counter_page::NAMES.speed, Speed::Slow);
            }
            // The second drawer opens with no slide: its landing is heard
            // in this same frame, after this call returns.
            Handler::DrawerClosed => self.widgets.echo.open_at_once(&mut host.ui.runtime),
            Handler::CountChanged(_) | Handler::SizeChanged(_) | Handler::ZoomStepped(_) | Handler::VolumeChanged(_) | Handler::VolumeGrabbed | Handler::VolumeLetGo | Handler::AmountChanged(..) | Handler::ShapeChanged(_) | Handler::Speed(_) | Handler::Slow | Handler::Fast | Handler::EchoOpened => {}
        }
        self.heard.push(event.handler);
    }
}
