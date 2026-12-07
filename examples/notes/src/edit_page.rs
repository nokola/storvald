//! A new note. Picture: `ui/edit_page.gogo`. It comes back after the
//! device ended the program (`Restorable`), with what the user typed.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use turbodot::prelude::*;

use crate::AppState;
use crate::footer_page::FooterPage;
use crate::toast_page::ToastPage;
use crate::ui::edit_page::{Handler, NAMES, PAGE};

pub struct EditPage {
    /// Note's place in `AppState::notes` once saved.
    index: usize,
    is_saved: bool,
    /// True when a back request was answered with "not saved" already.
    did_warn: bool,
    /// What the user had typed, from the page's `restore` until its
    /// `loaded` writes it into the field.
    typed_at_restore: Option<String>,
    /// The photo the user picked for the note, if any.
    photo: Option<PathBuf>,
}

/// What an edit page keeps to come back after the device ended the
/// program: its place, what the user typed, its warning, its photo.
#[derive(Serialize, Deserialize)]
pub struct EditSaved {
    index: usize,
    typed: String,
    did_warn: bool,
    photo: Option<PathBuf>,
}

impl EditPage {
    /// Page for the note that will be number `index` + 1.
    pub fn new(index: usize) -> EditPage {
        EditPage { index, is_saved: false, did_warn: false, typed_at_restore: None, photo: None }
    }

    /// The photo the user picked for the note, if any.
    #[cfg(test)]
    pub fn photo(&self) -> Option<&std::path::Path> {
        self.photo.as_deref()
    }

    /// Writes the photo's file name under the field.
    fn show_photo(&self, host: &mut Host<AppState>) {
        let name: String = self.photo.as_ref().map(|path| path.display().to_string()).unwrap_or_default();
        host.ui.set_text(NAMES.photo_path, &name);
    }

    /// Note's title, and its text when user typed none.
    fn title(&self) -> String {
        format!("Note {}", self.index + 1)
    }
}

impl Page<AppState> for EditPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Same footer page the home page has, one of its own: freed with
    /// this page.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.set_child_page(NAMES.footer, FooterPage);
        // A page that came back shows what the user left on it.
        if let Some(typed) = self.typed_at_restore.take() {
            host.ui.set_text(NAMES.note_text, &typed);
            host.ui.set_visible(NAMES.unsaved, self.did_warn);
        }
        self.show_photo(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.title, &self.title());
    }

    fn arrived(&mut self, host: &mut Host<AppState>) {
        host.app.page_log.push("edit arrived");
    }

    /// Slide out ended: last call before page is freed.
    fn left(&mut self, host: &mut Host<AppState>) {
        host.app.page_log.push("edit left");
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // Each change of the field: typing, a paste, a cut, the
            // on-screen keyboard.
            Handler::NoteEdited | Handler::NoteText => {
                let typed: usize = host.ui.text_of(NAMES.note_text).unwrap_or("").chars().count();
                host.ui.set_text(NAMES.typed_count, &format!("{typed} characters"));
            }
            Handler::SaveNote => {
                let typed: String = host.ui.text_of(NAMES.note_text).unwrap_or("").to_string();
                host.app.notes.push(if typed.is_empty() { self.title() } else { typed });
                self.is_saved = true;
                host.with_page::<ToastPage>(|toast, host| toast.say(host, "Saved"));
                host.nav.back();
            }
            Handler::AddPhoto => host.platform.select_image(),
        }
    }

    /// The gallery's answer: the note's photo, or none when the user
    /// picked none.
    fn image_picked(&mut self, host: &mut Host<AppState>, image: Option<PickedImage>) {
        let Some(image) = image else { return };
        self.photo = Some(image.path);
        self.show_photo(host);
    }

    /// First back request on unsaved note shows warning and stays. Second one leaves.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.is_saved || self.did_warn {
            return Back::Leave;
        }
        self.did_warn = true;
        host.ui.set_visible(NAMES.unsaved, true);
        Back::Stay
    }
}

impl Restorable<AppState> for EditPage {
    type Saved = EditSaved;

    fn save(&self, host: &SaveHost<AppState>) -> EditSaved {
        EditSaved { index: self.index, typed: host.ui.text_of(NAMES.note_text).unwrap_or("").to_string(), did_warn: self.did_warn, photo: self.photo.clone() }
    }

    /// `None` when the notes changed meanwhile: the note would no longer
    /// be number `index` + 1.
    fn restore(saved: EditSaved, app: &mut AppState) -> Option<EditPage> {
        if saved.index != app.notes.len() {
            return None;
        }
        Some(EditPage { index: saved.index, is_saved: false, did_warn: saved.did_warn, typed_at_restore: Some(saved.typed), photo: saved.photo })
    }
}
