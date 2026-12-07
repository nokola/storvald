//! The code of widget `Note` (`ui/note.gogo`): a line of text the page's
//! code writes. Its file has no `signal` line and names no handler, so
//! both its enums are empty and the page gets no handler for it.

use turbodot::gogo::{Page, Runtime, Widget, WidgetCx, WidgetEvent};

use crate::ui::{NoteHandler, NoteNames, NoteSignal};

/// One placed Note: the text it shows.
pub struct Note {
    names: NoteNames,
    text: String,
    /// Time left for a text shown for a while (`say_for`). 0: none.
    seconds_left: f32,
}

impl Note {
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Shows `text` from the page's code.
    pub fn set_text(&mut self, page: &mut Page, rt: &mut Runtime, text: &str) {
        self.text.clear();
        self.text.push_str(text);
        rt.set_text(page, self.names.root, text);
    }

    /// Shows `text` for `seconds`, then the text it keeps again.
    pub fn say_for(&mut self, page: &mut Page, rt: &mut Runtime, text: &str, seconds: f32) {
        rt.set_text(page, self.names.root, text);
        self.seconds_left = seconds;
    }
}

impl Widget for Note {
    fn new(names: &NoteNames) -> Note {
        Note { names: *names, text: String::from("Ready"), seconds_left: 0.0 }
    }

    /// Shows the text it keeps: "Ready" until the page writes one.
    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        rt.set_text(page, self.names.root, &self.text);
    }

    /// Counts down a text shown for a while, and puts the kept text
    /// back at 0.
    fn frame(&mut self, page: &mut Page, rt: &mut Runtime, dt_sec: f32) {
        if self.seconds_left <= 0.0 {
            return;
        }
        self.seconds_left -= dt_sec;
        if self.seconds_left <= 0.0 {
            rt.set_text(page, self.names.root, &self.text);
        }
    }

    /// Frames keep coming while a text is shown for a while: nobody
    /// touches the screen when its time is up.
    fn needs_frames(&self) -> bool {
        self.seconds_left > 0.0
    }

    /// Never called: its file names no handler.
    fn handle(&mut self, _cx: &mut WidgetCx<'_, NoteSignal>, event: WidgetEvent<NoteHandler>) {
        match event.handler {}
    }
}
