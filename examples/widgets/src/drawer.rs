//! The code of widget `Drawer` (`ui/drawer.gogo`): a strip that a button
//! opens and closes. The file's `on:arrangement_settled=PoseSettled` line
//! calls this code in the frame a flip of the widget's arrangement lands,
//! with the arrangement it landed in.

use turbodot::gogo::{Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{DrawerArrangement, DrawerHandler, DrawerNames, DrawerSignal};

/// One placed Drawer.
pub struct Drawer {
    names: DrawerNames,
}

impl Drawer {
    /// Opens the strip with no slide, from the page's code. The landing
    /// still reaches `handle`, in the same frame.
    pub fn open_at_once(&mut self, rt: &mut Runtime) {
        rt.go_in_instant(&self.names, DrawerArrangement::Open);
    }
}

impl Widget for Drawer {
    fn new(names: &DrawerNames) -> Drawer {
        Drawer { names: *names }
    }

    /// A tap on the button flips the strip, and the note shows from the
    /// start of an opening. Once the strip has closed, the note hides and
    /// the page hears `closed`: both in the frame the strip lands. Once
    /// it has opened, the note shows and the page hears `opened`.
    fn handle(&mut self, cx: &mut WidgetCx<'_, DrawerSignal>, event: WidgetEvent<DrawerHandler>) {
        match event.handler {
            DrawerHandler::FlipTapped => {
                if cx.rt.arrangement_in(&self.names) == DrawerArrangement::Base {
                    cx.rt.set_visible(cx.page, self.names.note, true);
                }
                cx.rt.toggle_in(&self.names, DrawerArrangement::Open);
            }
            DrawerHandler::PoseSettled(DrawerArrangement::Base) => {
                cx.rt.set_visible(cx.page, self.names.note, false);
                cx.emit(DrawerSignal::Closed);
            }
            DrawerHandler::PoseSettled(DrawerArrangement::Open) => {
                cx.rt.set_visible(cx.page, self.names.note, true);
                cx.emit(DrawerSignal::Opened);
            }
        }
    }
}
