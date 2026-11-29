//! The code of widget `CustomStepperWithInt32`
//! (`ui/custom_stepper_with_int32.gogo`): a whole number the user steps with
//! a minus and a plus button.

use std::fmt::Write as _;

use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{CustomStepperWithInt32Handler, CustomStepperWithInt32Names, CustomStepperWithInt32Signal};

/// One placed CustomStepperWithInt32: its number, and the text the number
/// shows as.
pub struct CustomStepperWithInt32 {
    names: CustomStepperWithInt32Names,
    value: i32,
    /// The number as text, reused so a step allocates nothing.
    text: String,
}

impl CustomStepperWithInt32 {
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

impl Widget for CustomStepperWithInt32 {
    fn new(names: &CustomStepperWithInt32Names) -> CustomStepperWithInt32 {
        CustomStepperWithInt32 { names: *names, value: 0, text: String::with_capacity(12) }
    }

    /// A CustomStepperWithInt32 starts at 0 when its page is made.
    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.value = 0;
        self.show(page, rt);
    }

    /// A tap on minus or plus steps the number and tells the line that
    /// places the CustomStepperWithInt32.
    fn handle(&mut self, cx: &mut WidgetCx<'_, CustomStepperWithInt32Signal>, event: WidgetEvent<CustomStepperWithInt32Handler>) {
        let step: i32 = match event.handler {
            CustomStepperWithInt32Handler::StepDown => -1,
            CustomStepperWithInt32Handler::StepUp => 1,
        };
        self.value += step;
        self.show(cx.page, cx.rt);
        cx.emit(CustomStepperWithInt32Signal::Changed(self.value));
    }
}
