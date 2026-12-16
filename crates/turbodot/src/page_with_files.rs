//! A page compiled while the program runs, with the picture and font files
//! it names: what a tool shows as the preview of a `.gogo` file someone
//! writes (`FileOnlyPage::with_files`).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gogo_ui::{Compiled, ImageKey, NO_IMAGE, Page};

use crate::pages::UiAssets;

/// A page compiled alone (`gogo::compile_with`) with the bytes of the
/// pictures and fonts it names, read from the folder `res://` means for its
/// file.
///
/// Needed to show a page the program was not built with: a page compiled
/// alone numbers its pictures from 0 and names its fonts by their files,
/// as the program's own pages do, and the program would draw its own
/// pictures and fonts in their place. The program takes the files when it
/// makes the page (`FileOnlyPage::with_files`): each picture gets a key
/// of the program's, and each font a face.
pub struct PageWithFiles {
    page: Page,
    /// By the page's own key of each picture (`Compiled::images`): the
    /// file, and what it holds with its name in the program's table.
    pictures: Vec<(PageFile, Option<(String, Arc<[u8]>)>)>,
    /// Each font file the page names by `res://`, with what it holds and
    /// the key of its face in the program's text engine.
    fonts: Vec<(PageFile, Option<(String, Vec<u8>)>)>,
}

/// A picture or font file a page names.
#[derive(Clone, Debug, PartialEq)]
pub struct PageFile {
    /// As the page names it: `res://assets/moon.png`.
    pub name: String,
    /// Where it was looked for.
    pub path: PathBuf,
    /// A number for what it holds: the same bytes give the same number.
    /// `None` when there is no such file, or it cannot be read.
    pub stamp: Option<u64>,
}

impl PageWithFiles {
    /// Reads the files of the pictures and fonts `compiled` names, with
    /// `res://` meaning `res_folder`: for a program's own pages, its crate's
    /// folder (the one with its `Cargo.toml`). A font named without
    /// `res://` is a face the program has, and is read from nowhere.
    ///
    /// WARNING: reads every file, and hashes what each holds: call it on a
    /// thread.
    pub fn read(compiled: Compiled, res_folder: &Path) -> PageWithFiles {
        let pictures: Vec<(PageFile, Option<(String, Arc<[u8]>)>)> = compiled.images.names.iter().map(|name| read_file(name, res_folder, Arc::from)).collect();
        let fonts: Vec<(PageFile, Option<(String, Vec<u8>)>)> = compiled.page.font_files().into_iter().filter(|name| name.starts_with("res://")).map(|name| read_file(name, res_folder, |bytes| bytes)).collect();
        PageWithFiles { page: compiled.page, pictures, fonts }
    }

    /// The page, its pictures and fonts still the file's.
    pub fn page(&self) -> &Page {
        &self.page
    }

    /// The picture and font files the page names, pictures first: a tool
    /// watches them, and says which it did not find.
    pub fn files(&self) -> impl Iterator<Item = &PageFile> {
        self.pictures.iter().map(|(file, _)| file).chain(self.fonts.iter().map(|(file, _)| file))
    }

    /// The page, each of its pictures with a key of `assets`' table and
    /// each of its fonts with a face of its text engine. A file that was
    /// not found shows nothing (a picture), or the default face (a font).
    pub(crate) fn into_page(self, assets: &mut UiAssets) -> Page {
        let PageWithFiles { mut page, pictures, fonts } = self;
        let keys: Vec<ImageKey> = pictures.into_iter().map(|(_, read)| read.map_or(NO_IMAGE, |(name, bytes)| assets.images.add_file(&name, bytes))).collect();
        page.map_pictures(&keys);
        let mut faces: Vec<(String, String)> = Vec::with_capacity(fonts.len());
        for (file, read) in fonts {
            let Some((key, bytes)) = read else { continue };
            // A key the engine has keeps its face: the same key is the same
            // file. One that does not hold a font gives no face.
            if assets.text.borrow_mut().add_face(&key, bytes).is_some() {
                faces.push((file.name, key));
            }
        }
        page.map_fonts(|name| faces.iter().find(|(file, _)| file == name).map(|(_, key)| key.clone()));
        page
    }
}

/// Reads the file `name` (`res://assets/a.png`) names under `res_folder`,
/// and names what it holds: its path with a hash of its bytes, so a file
/// saved again gets a name of its own. `keep` makes the bytes what the
/// caller keeps.
fn read_file<B>(name: &str, res_folder: &Path, keep: impl FnOnce(Vec<u8>) -> B) -> (PageFile, Option<(String, B)>) {
    let path: PathBuf = res_folder.join(name.strip_prefix("res://").unwrap_or(name));
    let Ok(bytes) = std::fs::read(&path) else {
        return (PageFile { name: name.to_string(), path, stamp: None }, None);
    };
    let mut hasher: DefaultHasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let stamp: u64 = hasher.finish();
    let key: String = format!("{}#{stamp:016x}", path.display());
    (PageFile { name: name.to_string(), path, stamp: Some(stamp) }, Some((key, keep(bytes))))
}
