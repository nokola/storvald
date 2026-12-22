//! `access_kit` on a system it does not reach, or with the cargo feature
//! `accessibility` off: a window has no screen reader.

use gogo_ui::NodeId;
use gogo_ui::access::AccessAsk;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use crate::app::App;
use crate::hooks::Waker;
use crate::pages::PageId;
use crate::program::Program;

pub(crate) enum WindowReader {}

impl WindowReader {
    pub(crate) fn warm_up() {}

    pub(crate) fn new(_event_loop: &ActiveEventLoop, _window: &Window, _waker: Waker) -> Option<WindowReader> {
        None
    }

    pub(crate) fn window_event(&mut self, _window: &Window, _event: &WindowEvent) {
        match *self {}
    }

    pub(crate) fn take_asks<A: App>(&mut self, _program: &Program<A>) -> Vec<(PageId, NodeId, AccessAsk)> {
        match *self {}
    }

    pub(crate) fn announce(&mut self, _words: String) -> bool {
        match *self {}
    }

    pub(crate) fn tell<A: App>(&mut self, _program: &Program<A>, _title: &str) -> bool {
        match *self {}
    }
}
