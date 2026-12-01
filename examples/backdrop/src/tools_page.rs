//! Fullscreen list of tools. Picture: `ui/tools_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::pen_page::PenPage;
use crate::split_page::SplitPage;
use crate::ui::tools_page::{Handler, PAGE};

#[derive(Default)]
pub struct ToolsPage;

impl Page<AppState> for ToolsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Pen => host.nav.go(PenPage),
            Handler::Split => host.nav.go(SplitPage),
        }
    }
}
