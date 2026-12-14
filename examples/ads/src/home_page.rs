//! First page, with the ad's box on top. Picture: `ui/home_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::help_page::HelpPage;
use crate::more_page::MorePage;
use crate::ui::home_page::{Handler, PAGE};

#[derive(Default)]
pub struct HomePage;

impl Page<AppState> for HomePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // An app starts its purchase here, and turns ads off once it
            // went through.
            Handler::BuyAdFree => host.nav.set_ads_enabled(false),
            Handler::More => host.nav.go(MorePage),
            Handler::Help => host.nav.go(HelpPage),
            // The file does it all: `when selected` on the Check.
            Handler::Pause(_) => {}
        }
    }
}
