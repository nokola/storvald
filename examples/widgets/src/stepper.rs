//! The code of widget `Stepper` (`ui/stepper.gogo`): a whole number the
//! user steps with a minus and a plus button.

use std::fmt::Write as _;

use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{StepperHandler, StepperNames, StepperSignal};

/// One placed Stepper: its number, and the text the number shows as.
pub struct Stepper {
    names: StepperNames,
    value: i32,
    /// The number as text, reused so a step allocates nothing.
    text: String,
}

impl Stepper {
    pub fn value(&self) -> i32 {
        self.value
    }

    /// Sets the number from the page's code. Raises no signal: the page
    /// knows what it set.
    pub fn set_value(&mut self, page: &mut Page, rt: &mut Runtime, value: i32) {
        self.value = value;
        self.show(page, rt);
    }

    /// Writes the number into the widget's label.
    fn show(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.text.clear();
        let _ = write!(self.text, "{}", self.value);
        rt.set_text(page, self.names.value, &self.text);
    }
}

impl Widget for Stepper {
    fn new(names: &StepperNames) -> Stepper {
        Stepper { names: *names, value: 0, text: String::with_capacity(12) }
    }

    /// A Stepper starts at 0 when its page is made.
    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.value = 0;
        self.show(page, rt);
    }

    /// A tap on minus or plus steps the number and tells the line that
    /// places the Stepper.
    fn handle(&mut self, cx: &mut WidgetCx<'_, StepperSignal>, event: WidgetEvent<StepperHandler>) {
        let step: i32 = match event.handler {
            StepperHandler::StepDown => -1,
            StepperHandler::StepUp => 1,
        };
        self.value += step;
        self.show(cx.page, cx.rt);
        cx.emit(StepperSignal::Changed(self.value));
    }
}
