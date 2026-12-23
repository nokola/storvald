//! The first page. Picture: `ui/home_page.gogo`.

use turbodot::prelude::*;

use crate::ui::home_page::{Handler, NAMES, PAGE};
use crate::{AppState, updates};

pub struct HomePage;

impl HomePage {
    fn show_presses(host: &mut Host<AppState>) {
        let text: String = match host.app.kept.presses {
            0 => "Not pressed yet".to_string(),
            1 => "Pressed once".to_string(),
            presses => format!("Pressed {presses} times"),
        };
        host.ui.set_text(NAMES.presses, &text);
    }
}

impl Page<AppState> for HomePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host<AppState>) {
        HomePage::show_presses(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        updates::show(host, NAMES.update_line);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Pressed => {
                host.app.kept.presses += 1;
                HomePage::show_presses(host);
            }
            Handler::UpdatePressed => host.updates.install(),
            Handler::ChangesToggled(is_open) => updates::show_changes(host, NAMES.update_line, is_open),
        }
    }
}
