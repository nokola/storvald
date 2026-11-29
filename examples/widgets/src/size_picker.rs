//! The code of widget `SizePicker` (`ui/size_picker.gogo`): a width and a
//! height, each a CustomStepperWithInt32 inside it.

use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{SizePickerHandler, SizePickerNames, SizePickerSignal, SizePickerWidgets};

/// A width and a height: what a SizePicker tells the page that places it
/// (`signal size_changed(crate::size_picker::Size)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// One placed SizePicker.
pub struct SizePicker {
    /// The two steppers inside it. The build's routing reaches this
    /// field by its name: it is `widgets`, and seen by the crate.
    pub(crate) widgets: SizePickerWidgets,
}

impl SizePicker {
    /// The width and the height as the steppers show them.
    pub fn size(&self) -> Size {
        Size { width: self.widgets.width_stepper.value(), height: self.widgets.height_stepper.value() }
    }
}

impl Widget for SizePicker {
    fn new(names: &SizePickerNames) -> SizePicker {
        SizePicker { widgets: SizePickerWidgets::new(names) }
    }

    /// A size starts at 1 by 1. The steppers have loaded first, at 0.
    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.widgets.width_stepper.set_value(page, rt, 1);
        self.widgets.height_stepper.set_value(page, rt, 1);
    }

    /// Either CustomStepperWithInt32 changed (its placement wires `changed`
    /// here): the page hears the whole size.
    fn handle(&mut self, cx: &mut WidgetCx<'_, SizePickerSignal>, event: WidgetEvent<SizePickerHandler>) {
        match event.handler {
            SizePickerHandler::WidthChanged(_) | SizePickerHandler::HeightChanged(_) => cx.emit(SizePickerSignal::SizeChanged(self.size())),
        }
    }
}
