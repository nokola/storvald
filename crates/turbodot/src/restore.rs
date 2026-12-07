//! Pages that come back: a page writes down what it shows
//! (`Restorable::save`), and a later start of the program makes it again
//! from that (`Restorable::restore`), over the pages that were under it.
//!
//! Needed because a phone's OS ends a program it does not show when it
//! needs the memory (the gallery, the camera, any app the user switched
//! to), and expects the user to come back to the screen they left, with
//! their work on it.

use std::any::{Any, TypeId};
use std::io;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::device_facts::DeviceRef;
use crate::page::{IntoPage, PageObject};
use crate::pages::PageUi;

/// What a page's `save` gets (`Restorable::save`): everything it reads
/// to say what it keeps.
///
/// Needed as one value, as a page's `Host` is: `save` takes one
/// parameter, reads through the names a page's other calls use
/// (`host.app`, `host.ui`, `host.device`), and gets a fact more later
/// with no page changed. Read-only: a save writes nothing.
pub struct SaveHost<'a, A = ()> {
    /// Program-wide state.
    pub app: &'a A,
    /// The page's nodes, for what the user typed or moved there.
    pub ui: &'a PageUi,
    /// Facts of the device, program's screen and clock: a size the page
    /// keeps in device pixels reads `host.device.screen()`.
    pub device: DeviceRef<'a>,
}

/// A page that comes back after the OS ended the program: it says what
/// it keeps, and how it is made again from that.
///
/// ```text
/// #[derive(Serialize, Deserialize)]
/// pub struct EditSaved { index: usize, typed: String }
///
/// impl Restorable<AppState> for EditPage {
///     type Saved = EditSaved;
///     fn save(&self, host: &SaveHost<AppState>) -> EditSaved { .. }
///     fn restore(saved: EditSaved, app: &mut AppState) -> Option<EditPage> { .. }
/// }
///
/// // once, at start:
/// program.restorable::<EditPage, _>();
/// ```
///
/// Written for a `Page` and a `CachedPage` alike. The program lists each
/// such page once (`Program::restorable`), saves its pages when the OS
/// sends it away (`Program::save_pages`), and makes them again at a start
/// after the OS ended it (`Program::restore_pages`).
pub trait Restorable<A = ()>: Sized + 'static {
    /// What the page keeps: a struct of its own with `#[derive(Serialize,
    /// Deserialize)]` (crate `serde`), or `()` for a page that keeps
    /// nothing.
    ///
    /// Small: what the page shows and where (a few KB). Big data (a
    /// photo, a picture the user drew) stays in files the page names
    /// here.
    type Saved: Serialize + DeserializeOwned;

    /// What the page keeps now. `host.ui`: the page's nodes, for what
    /// the user typed or moved there. `host.app`: program's state.
    /// `host.device`: the screen, for a size kept in device pixels.
    ///
    /// Called when the program is sent away (`Program::save_pages`),
    /// never each frame.
    fn save(&self, host: &SaveHost<'_, A>) -> Self::Saved;

    /// Makes the page again from what it kept, as its `new` makes it;
    /// its `loaded` and `show` follow, as at an open.
    ///
    /// Called at a start after the OS ended the program, before its
    /// first frame (`Program::restore_pages`), bottom page first: the
    /// pages under this one are made already, `app` too.
    ///
    /// Returns `None` when the page cannot come back (a file it names is
    /// gone): the pages that were over it do not come back either.
    fn restore(saved: Self::Saved, app: &mut A) -> Option<Self>;
}

/// The pages a program had on its back stack, as `Program::save_pages`
/// wrote them: JSON, for `Program::restore_pages` at a later start.
///
/// Needed as text a person or an agent can read: `cat` the file to see
/// what the user will come back to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedPages(pub(crate) String);

impl SavedPages {
    /// Saved pages from their JSON, as `as_json` gave it.
    pub fn from_json(json: String) -> SavedPages {
        SavedPages(json)
    }

    /// The saved pages as JSON.
    pub fn as_json(&self) -> &str {
        &self.0
    }

    /// Reads saved pages from the file `path`, as `write` wrote it.
    ///
    /// Returns the file's error: no file is `io::ErrorKind::NotFound`.
    pub fn read(path: &Path) -> io::Result<SavedPages> {
        std::fs::read_to_string(path).map(SavedPages)
    }

    /// Writes the saved pages to the file `path`: to a file beside it
    /// first (`.tmp`), then in its place.
    ///
    /// Needed so the OS ending the program in the middle of the write
    /// leaves the file before it, whole, never half of one.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let beside: PathBuf = path.with_extension("tmp");
        std::fs::write(&beside, self.0.as_bytes())?;
        std::fs::rename(&beside, path)
    }
}

/// How the program saves and makes again one type of page that comes
/// back (`Program::restorable`).
pub(crate) struct Restorer<A> {
    pub(crate) page_type: TypeId,
    /// The page's type name (`std::any::type_name`): its name in the
    /// saved file.
    ///
    /// Good for a start of the same build only. A later build may name a
    /// type differently, and no OS brings saved pages back into another
    /// build: it ends the program when it is updated.
    pub(crate) name: &'static str,
    /// What the page keeps, as JSON. `None`: `page` is not of this type,
    /// or what it keeps cannot be written as JSON.
    pub(crate) save: fn(&dyn Any, &SaveHost<'_, A>) -> Option<serde_json::Value>,
    /// The page made again from what it kept. `None`: the JSON does not
    /// fit the page's `Saved`, or the page cannot come back.
    pub(crate) restore: RestoreFn<A>,
}

/// Makes a page again from what it kept (`Restorer::restore`).
type RestoreFn<A> = fn(serde_json::Value, &mut A) -> Option<Box<dyn PageObject<A>>>;

impl<A: 'static> Restorer<A> {
    pub(crate) fn of<P: Restorable<A> + IntoPage<A, Kind>, Kind>() -> Restorer<A> {
        Restorer { page_type: TypeId::of::<P>(), name: std::any::type_name::<P>(), save: save_page::<A, P>, restore: restore_page::<A, P, Kind> }
    }
}

fn save_page<A, P: Restorable<A>>(page: &dyn Any, host: &SaveHost<'_, A>) -> Option<serde_json::Value> {
    let page: &P = page.downcast_ref()?;
    serde_json::to_value(page.save(host)).ok()
}

fn restore_page<A: 'static, P: Restorable<A> + IntoPage<A, Kind>, Kind>(saved: serde_json::Value, app: &mut A) -> Option<Box<dyn PageObject<A>>> {
    let saved: P::Saved = serde_json::from_value(saved).ok()?;
    Some(P::restore(saved, app)?.into_page_object().0)
}

/// The saved file: the pages over the program's first page, bottom
/// first, the page that waits for a photo and the page that waits for a
/// save's answer.
#[derive(Serialize, Deserialize)]
pub(crate) struct SavedFile {
    pub(crate) pages: Vec<SavedPage>,
    /// The page that waits for a photo (the name a file written before
    /// saves had answers holds it under).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) waiting: Option<WaitingAsk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) waiting_save: Option<WaitingAsk>,
}

/// One saved page: its type's name (`Restorer::name`) and what it kept.
#[derive(Serialize, Deserialize)]
pub(crate) struct SavedPage {
    pub(crate) page: String,
    pub(crate) saved: serde_json::Value,
}

/// A page that waits for an answer: its place on the back stack (0: the
/// program's first page). A file written before saves had answers also
/// holds what the page asked (`ask`), which is not read.
#[derive(Serialize, Deserialize)]
pub(crate) struct WaitingAsk {
    pub(crate) place: usize,
}
