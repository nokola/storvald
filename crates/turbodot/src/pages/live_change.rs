//! What a change of the project's code means for a page's picture, and for the
//! pictures and fonts the program holds (`crate::live`).

use gogo_ui::outlines::Outlines;
use gogo_ui::{ImageKey, KeptFrame, NewNumbers, Page, PxPerEpx, WholeSizePx};

use super::{ImageTable, PageUi, PictureFile, UiAssets, outlines_bytes};
use crate::Built;
use crate::load_groups::Groups;

/// How many pictures a build of a running program may have more than the one it
/// started with.
///
/// Needed because a build numbers its pictures one after the other, and the
/// ones code makes come after them (`ImageTable::intern`). Each place is about
/// a hundred bytes.
const ROOM_FOR_NEW_PICTURES: usize = 4096;

impl PageUi {
    /// Shows `fresh`, the page's file as the program's new code has it, in the
    /// place of the page before, with all the person and the code did there
    /// (`gogo_ui::reload::renumber`).
    ///
    /// Adds the keys of the pictures code made to `freed`: pixels' first,
    /// textures' second. The next frame gives them new ones, by their nodes'
    /// numbers.
    ///
    /// Returns the nodes' new numbers.
    pub(crate) fn take_built_page(&mut self, fresh: Page, freed: &mut (Vec<ImageKey>, Vec<ImageKey>)) -> NewNumbers {
        let numbers: NewNumbers = gogo_ui::reload::renumber(&mut self.page, &mut self.runtime, &mut self.input, fresh);
        #[cfg(feature = "ads")]
        {
            self.ad_banners = super::ad_banners_of(&self.page);
        }
        numbers.follow(&mut self.above_children);
        numbers.follow(&mut self.explained);
        numbers.follow(&mut self.mouse_capture_seen);
        numbers.follow_in(&mut self.child_sizes, |(node, _)| node);
        numbers.follow_in(&mut self.child_classes, |(node, _)| node);
        numbers.follow_in(&mut self.heard, |node| node);
        numbers.follow_in(&mut self.marks, |(node, _)| node);
        numbers.follow_in(&mut self.marks_in, |(node, ..)| node);
        self.size_story = None;
        freed.0.extend(self.code_pictures.iter_mut().filter_map(|picture| picture.key.take()));
        freed.1.extend(self.picture_textures.iter_mut().filter_map(|picture| picture.key.take()));
        numbers.follow_in(&mut self.code_pictures, |picture| &mut picture.node);
        numbers.follow_in(&mut self.picture_textures, |picture| &mut picture.node);
        for picture in &mut self.code_pictures {
            (picture.is_size_new, picture.is_uploaded) = (true, false);
        }
        for picture in &mut self.picture_textures {
            picture.is_new = true;
        }
        // Other nodes, and maybe other code: each counts as changed.
        self.surface_contents.clear();
        numbers.follow_in(&mut self.windows, |written| &mut written.node);
        self.write_windows_again();
        // Of the page before: a press finds nothing until the next layout.
        self.kept = KeptFrame::default();
        self.laid_out_for = (WholeSizePx::new(0, 0), PxPerEpx(0.0), None);
        self.runtime.dirty = true;
        numbers
    }
}

impl ImageTable {
    /// Leaves room for the pictures a later build has more of (`take_build`).
    ///
    /// WARNING: before code makes a picture. The room comes after the build's.
    pub(crate) fn leave_room(&mut self) {
        self.built_until = self.keys.len() + ROOM_FOR_NEW_PICTURES;
        self.keys.leave_room(ROOM_FOR_NEW_PICTURES);
        self.sizes.resize(self.built_until, None);
        self.is_lazy.resize(self.built_until, false);
        self.pending.resize(self.built_until, None);
        self.files.resize(self.built_until, None);
        self.can_release.resize(self.built_until, false);
    }

    /// Takes in the pictures of `built`, the program's pages built again: the
    /// ones there were have the same keys (`gogo_ui::NumbersFile`), and new ones
    /// come after them.
    ///
    /// Returns the keys whose file is new or another one.
    fn take_build(&mut self, built: &Built) -> Vec<ImageKey> {
        let count: usize = built.tables.images.len();
        if count > self.built_until {
            log::warn!("TURBODOT_LIVE the pages name {} pictures more than there is room for: start the program again", count - self.built_until);
        }
        let mut changed: Vec<ImageKey> = Vec::new();
        for (at, (name, bytes)) in built.tables.images.iter().enumerate().take(self.built_until) {
            let key: ImageKey = ImageKey::from_index(at);
            if self.keys.name(key) != *name {
                self.keys.rename(key, name);
            }
            // With none, no page names it any more: one that still shows it
            // keeps it.
            let Some(bytes) = bytes else { continue };
            if !self.files[at].as_deref().is_some_and(|had| std::ptr::eq(had, *bytes) || had == *bytes) {
                self.put_file(at, bytes);
                changed.push(key);
            }
        }
        let count: usize = count.min(self.built_until);
        self.is_lazy[..count].copy_from_slice(&crate::pictures::lazy_pictures(&self.keys, built.tables.pages)[..count]);
        self.can_release[..self.built_until].fill(false);
        self.set_release_unused(built.release_unused);
        let groups: Groups = Groups::new(&self.keys, &built.loads, &mut self.is_lazy);
        self.groups.take_build(groups);
        changed
    }

    fn put_file(&mut self, at: usize, bytes: &'static [u8]) {
        self.sizes[at] = crate::pictures::picture_size(bytes);
        self.pending_count -= usize::from(self.pending[at].is_some());
        let file: PictureFile = PictureFile::Built(bytes);
        // Outlines are never decoded: the text engine draws them.
        self.pending[at] = (!Outlines::is_outlines(bytes)).then(|| file.clone());
        self.pending_count += usize::from(self.pending[at].is_some());
        self.files[at] = Some(file);
    }
}

impl UiAssets {
    /// Takes in the fonts and pictures of `built`, the program's pages built
    /// again while it runs. A page that names a new one shows it at its next
    /// layout.
    ///
    /// Gotcha: a font whose file changed keeps its face.
    ///
    /// Returns the keys of the pictures whose file is new or another one.
    pub(crate) fn take_build(&mut self, built: &Built) -> Vec<ImageKey> {
        let changed: Vec<ImageKey> = self.images.take_build(built);
        let text = self.text.get_mut();
        for (key, file) in self.images.outlines().filter(|(key, _)| changed.contains(key)) {
            text.set_outlines(key, outlines_bytes(file));
        }
        for (key, bytes) in built.fonts {
            text.add_face(key, *bytes);
        }
        if let Some((key, _)) = built.fonts.first() {
            text.set_default_face(key);
        }
        if !changed.is_empty() {
            self.note_picture_files_changed();
        }
        changed
    }
}
