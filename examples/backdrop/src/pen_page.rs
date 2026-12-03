//! The pen's page, drawn on the board. Picture: `ui/pen_page.gogo`.
//!
//! No `const KIND`: a page on the backdrop is a fullscreen page. Its file
//! says what is under it.

use turbodot::prelude::*;

use crate::AppState;
use crate::help_page::HelpPage;
use crate::ui::pen_page::{Handler, PAGE};

#[derive(Default)]
pub struct PenPage;

impl Page<AppState> for PenPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    /// A touch beside this page's nodes is the board's.
    const TAKES_EVERY_TOUCH: bool = false;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Help => host.nav.go(HelpPage),
            Handler::Done => host.nav.back(),
            Handler::BoardMarked => host.app.heard_marks.push("pen"),
        }
    }
}
