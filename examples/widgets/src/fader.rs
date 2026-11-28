//! The code of widget `Fader` (`ui/fader.gogo`): a number the user drags
//! with the widget's slider behavior. Each drag sample and the drag's end
//! reach this code (`Moved`); the drag's two ends go to the page straight
//! from the root's press and release.

use std::fmt::Write as _;

use turbodot::gogo::{EventKind, Page, Runtime, Value, Widget, WidgetCx, WidgetEvent};

use crate::ui::{FaderHandler, FaderNames, FaderSignal};

/// One placed Fader: its number, and the text the number shows as.
pub struct Fader {
    names: FaderNames,
    value: f32,
    /// The number as text, reused so a drag allocates nothing.
    text: String,
}

impl Fader {
    pub fn value(&self) -> f32 {
        self.value
    }

    /// Sets the number from the page's code. Raises no signal: the page
    /// knows what it set.
    pub fn set_value(&mut self, page: &mut Page, rt: &mut Runtime, value: f32) {
        self.value = value;
        rt.set_value(page, self.names.root, value);
        self.show(page, rt);
    }

    /// Writes the number into the widget's label.
    fn show(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.text.clear();
        let _ = write!(self.text, "{:.0}", self.value);
        rt.set_text(page, self.names.value, &self.text);
    }
}

impl Widget for Fader {
    fn new(names: &FaderNames) -> Fader {
        Fader { names: *names, value: 0.0, text: String::with_capacity(12) }
    }

    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.show(page, rt);
    }

    /// A drag sample (`edit`) or its end (`change`) moves the number: the
    /// code shows it and tells the page.
    fn handle(&mut self, cx: &mut WidgetCx<'_, FaderSignal>, event: WidgetEvent<FaderHandler>) {
        match event.handler {
            FaderHandler::Moved => {
                // The end repeats the last sample's value, and says
                // nothing new.
                let (EventKind::Edit(Value::VNum(value)) | EventKind::Change(Value::VNum(value))) = event.kind else { return };
                if value == self.value {
                    return;
                }
                self.value = value;
                self.show(cx.page, cx.rt);
                cx.emit(FaderSignal::ValueChanged(value));
            }
        }
    }
}
