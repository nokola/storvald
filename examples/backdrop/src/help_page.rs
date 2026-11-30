//! Overlay page over the pen's page. Picture: `ui/help_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::help_page::{Handler, PAGE};

#[derive(Default)]
pub struct HelpPage;

impl Page<AppState> for HelpPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    /// Root is see-through: the page that opened it stays drawn under it.
    const KIND: PageKind = PageKind::Overlay;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Ok => host.nav.back(),
        }
    }
}
