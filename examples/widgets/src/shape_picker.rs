//! The code of widget `ShapePicker` (`ui/shape_picker.gogo`): three
//! shapes, one picked. The choice's change comes as the choice's own enum,
//! `ShapePickerShape`, and a pick from code is written with it.

use turbodot::gogo::{Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{ShapePickerHandler, ShapePickerNames, ShapePickerShape, ShapePickerSignal};

/// One placed ShapePicker: the shape it shows picked.
pub struct ShapePicker {
    names: ShapePickerNames,
    shape: ShapePickerShape,
}

impl ShapePicker {
    pub fn shape(&self) -> ShapePickerShape {
        self.shape
    }

    /// Picks `shape` from the page's code. Signals nothing: the page knows
    /// what it wrote.
    pub fn set_shape(&mut self, rt: &mut Runtime, shape: ShapePickerShape) {
        self.shape = shape;
        rt.pick(self.names.shape, shape);
    }
}

impl Widget for ShapePicker {
    /// On the circle, where the file's `value=circle` starts it.
    fn new(names: &ShapePickerNames) -> ShapePicker {
        ShapePicker { names: *names, shape: ShapePickerShape::Circle }
    }

    /// The choice's change (`Picked`), with the shape: the page hears it.
    fn handle(&mut self, cx: &mut WidgetCx<'_, ShapePickerSignal>, event: WidgetEvent<ShapePickerHandler>) {
        match event.handler {
            ShapePickerHandler::Picked(shape) => {
                self.shape = shape;
                cx.emit(ShapePickerSignal::ShapeChanged(shape));
            }
        }
    }
}
