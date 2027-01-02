//! A page compiled while the program runs, with the picture and font files
//! it names: what a tool shows as the preview of a `.gogo` file someone
//! writes (`FileOnlyPage::with_files`).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gogo_ui::{Compiled, Diagnostic, ImageKey, NO_IMAGE, Page};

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
    pictures: Vec<FileRead<Arc<[u8]>>>,
    /// Each font file the page names by `res://`, with what it holds and
    /// the key of its face in the program's text engine.
    fonts: Vec<FileRead<Vec<u8>>>,
    /// Why a picture file shows nothing: the import's error for an SVG it
    /// refused, named with the SVG's path and line.
    import_errors: Vec<Diagnostic>,
}

/// A file a page names, and when it was read, what it holds (`B`) with
/// its name in the program's tables.
type FileRead<B> = (PageFile, Option<(String, B)>);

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
    /// Reads the files of the pictures and fonts `compiled` names, each
    /// `res://` path from the first of `res_folders` that has the file: a
    /// program's own pages read them from the folder its build names (a
    /// crate's, or its workspace's). A font named without `res://` is a
    /// face the program has, and is read from nowhere. Its texts lose
    /// their translation keys and show as written, in any language the
    /// program is in (`Page::drop_translation_keys`).
    ///
    /// WARNING: reads every file, and hashes what each holds: call it on a
    /// thread.
    pub fn read<P: AsRef<Path>>(compiled: Compiled, res_folders: &[P]) -> PageWithFiles {
        PageWithFiles::read_with(compiled, |name| find_file(name, res_folders))
    }

    /// Takes the files of the pictures and fonts `compiled` names from `find`,
    /// which gets each as the page names it (`res://assets/moon.png`) and says
    /// where it is, and what it holds; `None` in place of that for a file that
    /// is not there.
    ///
    /// Needed by a tool that shows pages with no folder of their own, as the
    /// examples of a doc: it carries the files, or has one stand in for all.
    ///
    /// Gotcha: what a picture file is, its place's ending says: an `.svg` is
    /// imported as one, also where the page asked for a `.png`.
    pub fn read_with(compiled: Compiled, find: impl Fn(&str) -> (PathBuf, Option<Vec<u8>>)) -> PageWithFiles {
        let mut import_errors: Vec<Diagnostic> = Vec::new();
        #[cfg(feature = "import")]
        let mut settings = crate::import::settings::SettingsOfFiles::default();
        let pictures: Vec<FileRead<Arc<[u8]>>> = compiled
            .images
            .names
            .iter()
            .map(|name| {
                let (file, read) = named_by_what_it_holds(name, find(name));
                #[cfg(feature = "import")]
                let mut imported = |path: &Path, bytes: Vec<u8>| imported(path, bytes, &mut settings);
                let read = read.and_then(|(key, bytes)| match imported(&file.path, bytes) {
                    Ok(bytes) => Some((key, Arc::from(bytes))),
                    Err(e) => {
                        import_errors.push(e.in_file(&file.path.display().to_string()));
                        None
                    }
                });
                (file, read)
            })
            .collect();
        let fonts: Vec<FileRead<Vec<u8>>> = compiled.page.font_files().into_iter().filter(|name| name.starts_with("res://")).map(|name| named_by_what_it_holds(name, find(name))).collect();
        let mut page: Page = compiled.page;
        page.drop_translation_keys();
        page.drop_depth_surfaces();
        PageWithFiles { page, pictures, fonts, import_errors }
    }

    /// Why picture files the page names show nothing: the import's errors
    /// for SVGs it refused, each with the SVG's path and line. A tool
    /// shows them as it shows the page's own errors.
    pub fn import_errors(&self) -> &[Diagnostic] {
        &self.import_errors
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
        let PageWithFiles { mut page, pictures, fonts, .. } = self;
        let keys: Vec<ImageKey> = pictures.into_iter().map(|(_, read)| read.map_or(NO_IMAGE, |(name, bytes)| assets.add_picture_file(&name, bytes))).collect();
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

/// What the program keeps of the picture file at `path`: an SVG's
/// outlines, made by the import (`turbodot::import`); any other file as
/// it is.
///
/// The settings of `assets.toml` (`settings`) apply, as at a build: an SVG
/// they keep as a picture is drawn into pixels.
///
/// Returns the import's error for an SVG it refuses, or for its folder's
/// settings, or for any SVG in a program built without the `import`
/// feature, which can't show one.
#[cfg(feature = "import")]
fn imported(path: &Path, bytes: Vec<u8>, settings: &mut crate::import::settings::SettingsOfFiles) -> Result<Vec<u8>, Diagnostic> {
    let is_svg: bool = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !is_svg {
        return Ok(bytes);
    }
    match settings.settings_of(path) {
        Some(Err(errors)) => Err(errors.into_iter().next().expect("an error at least")),
        Some(Ok(s)) if s.svg.value == crate::import::settings::SvgAs::Picture => crate::import::svg_kept_as_picture(&bytes, &s.picture_scales.value).map(|picture| picture.to_bytes()),
        _ => crate::import::svg_outlines_bytes(&bytes),
    }
}

#[cfg(not(feature = "import"))]
fn imported(path: &Path, bytes: Vec<u8>) -> Result<Vec<u8>, Diagnostic> {
    let is_svg: bool = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !is_svg {
        return Ok(bytes);
    }
    Err(Diagnostic::error("A0009", 0, "an SVG read while the program runs is imported by TurboDot's `import` feature, which this program is built without"))
}

/// The file `name` (`res://assets/a.png`) names under the first of
/// `res_folders` that has it, and what it holds. A file no folder has is
/// looked for in the first.
fn find_file<P: AsRef<Path>>(name: &str, res_folders: &[P]) -> (PathBuf, Option<Vec<u8>>) {
    let inside: &str = name.strip_prefix("res://").unwrap_or(name);
    let mut places = res_folders.iter().map(|folder| folder.as_ref().join(inside));
    // Read at once, with no question first whether it is there: each takes
    // the disk a tenth of a millisecond.
    match places.clone().find_map(|place| std::fs::read(&place).ok().map(|bytes| (place, bytes))) {
        Some((path, bytes)) => (path, Some(bytes)),
        None => (places.next().unwrap_or_else(|| PathBuf::from(inside)), None),
    }
}

/// The file at `path` that a page names `name`, and what it holds with a name
/// for it: its path with a hash of its bytes, so a file saved again gets a name
/// of its own.
fn named_by_what_it_holds(name: &str, (path, bytes): (PathBuf, Option<Vec<u8>>)) -> FileRead<Vec<u8>> {
    let Some(bytes) = bytes else { return (PageFile { name: name.to_string(), path, stamp: None }, None) };
    let mut hasher: DefaultHasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let stamp: u64 = hasher.finish();
    let key: String = format!("{}#{stamp:016x}", path.display());
    (PageFile { name: name.to_string(), path, stamp: Some(stamp) }, Some((key, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gogo_ui::page::{NO_KEY, PropKey, Value};

    /// A page compiled alone shows its own words in any language: its
    /// texts lose the keys it numbered from 0.
    ///
    /// Red when a text keeps its key: under a program's language table it
    /// would show the translation of the program's key of that number.
    #[test]
    fn a_page_read_with_its_files_has_no_translation_keys() {
        let compiled: Compiled = gogo_ui::compile("View v {\n    Label hello text=\"Hello\"/hello\n}", &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let read: PageWithFiles = PageWithFiles::read(compiled, &[Path::new("no folder")]);
        let hello = read.page().find("hello").expect("a Label");
        assert!(matches!(read.page().prop(hello, PropKey::Text), Some(Value::VText { key: NO_KEY, .. })), "{:?}", read.page().prop(hello, PropKey::Text));
    }

    /// A page takes its files from code, each by the name the page says, and no
    /// `Surface` of it asks for a depth buffer: no code draws there.
    ///
    /// Red when a debug build of a program with no depth buffer would end at the
    /// preview of a page with a 3D world.
    #[test]
    fn a_page_takes_its_files_from_code() {
        let compiled: Compiled = gogo_ui::compile("View v {\n    Image one source=\"res://one.png\"\n    Image two source=\"res://two.png\"\n    Surface world draw=gpu, depth=true\n}", &|_| None);
        assert!(compiled.page.has_depth_surface());
        let read: PageWithFiles = PageWithFiles::read_with(compiled, |name| (PathBuf::from(name), (name == "res://one.png").then(|| vec![1, 2, 3])));
        assert_eq!(read.files().map(|file| (file.name.as_str(), file.stamp.is_some())).collect::<Vec<_>>(), [("res://one.png", true), ("res://two.png", false)]);
        assert!(!read.page().has_depth_surface());
    }
}
