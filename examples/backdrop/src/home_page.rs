//! First page, drawn on the board. Picture: `ui/home_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::board_page::BoardPage;
use crate::tools_page::ToolsPage;
use crate::ui::home_page::{Handler, PAGE};

#[derive(Default)]
pub struct HomePage;

impl Page<AppState> for HomePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    /// A touch beside this page's nodes is the board's.
    const TAKES_EVERY_TOUCH: bool = false;

    /// Says which page the backdrop is, once: the first page is made
    /// before any page that says `backdrop` is drawn.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.set_backdrop(BoardPage::default());
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Tools => host.nav.go(ToolsPage),
            Handler::BoardMarked => host.app.heard_marks.push("home"),
        }
    }
}
