//! What a change of the project's code means for the program's pages, and the
//! box that says why that code stopped (`crate::live`).

use std::alloc::Layout;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::ManuallyDrop;

use gogo_ui::{CommandSurface, NewNumbers};
use rinko_player::{FileText, Panic};

use super::*;
use crate::live::{HeldValue, LiveApp, Place, is_code_lost, panic_box, take_not_loaded};
use crate::{BuiltPage, FileOnlyPage};

/// How many nodes a page's file may gain while the page is open with every row
/// of its lists at the number it had (`gogo_ui::Page::leave_room`): the
/// project's code, a widget in a row say, holds some of them.
pub(super) const ROOM_FOR_NEW_NODES: usize = 256;

/// A page's compiled file, to tell whether a change has another one.
///
/// Its address alone does not tell: Rinko writes a changed `static` into the
/// place of the old one. A list that changed gets new memory, and none is
/// freed, so the addresses of the file's lists tell.
#[derive(PartialEq, Eq)]
struct BuiltFile {
    at: *const BuiltPage,
    bytes: Box<[u8]>,
}

impl BuiltFile {
    fn of(built: &'static BuiltPage) -> BuiltFile {
        // SAFETY: a `static`: all its bytes are there, those between the fields
        // too, and none changes while no code of the project runs.
        let bytes: &[u8] = unsafe { std::slice::from_raw_parts(std::ptr::from_ref(built).cast(), size_of::<BuiltPage>()) };
        BuiltFile { at: built, bytes: bytes.into() }
    }
}

/// What tells what the project's build says now from what it said before a
/// change (`Program::build_marks`).
#[derive(PartialEq)]
pub(crate) struct BuildMarks {
    /// Of the texts, pictures and fonts, of when they load, and of each page.
    all: u64,
    /// By page's id: the compiled file each live page's code names.
    pages: Vec<Option<PageMark>>,
}

/// One compile of a page's file.
#[derive(PartialEq)]
struct PageMark {
    built: BuiltFile,
    /// The file's name. `None`: the build does not list the page.
    file: Option<&'static str>,
    /// The outermost node of each widget on the page.
    widgets: Vec<NodeId>,
}

/// What pages have to hear once they show the files their new code was made
/// with.
#[derive(Default)]
struct PagesShown {
    /// The ones that show another compile of their file.
    of_same_file: Vec<PageId>,
    /// The ones whose code names another file than before.
    of_other_file: Vec<PageId>,
    /// The child pages whose box is gone.
    without_box: Vec<PageId>,
}

impl Program<LiveApp> {
    /// Before a change goes in, with the old code still there: does what pages
    /// asked for, and frees what TurboDot made with the project's `Handler`,
    /// whose size may be another in the new code. `after_change` makes it
    /// again.
    pub(crate) fn before_change(&mut self) {
        self.carry_out_requests();
        self.signals_to_hear.fill_with(|| None);
        for object in self.objects.iter_mut().flatten() {
            object.forget_handler_names();
        }
        // The new code may draw something else for the same state.
        #[cfg(feature = "gpu")]
        for (_, page_ui) in self.stack.iter_mut() {
            page_ui.surface_contents.clear();
        }
    }

    /// Drops the program's own parts (`crate::door::Own`): each field of that
    /// type is named here.
    ///
    /// # Safety
    ///
    /// Nothing uses the program afterwards.
    pub(crate) unsafe fn drop_own_parts(&mut self) {
        let Program { languages, assets, platform, stack, objects, nav, reload, pictures, signals_to_hear, restorers, posed, platform_asks, sound_asks, files_asks, updates, group_asks, facts, .. } = self;
        // SAFETY: the caller's word.
        unsafe {
            ManuallyDrop::drop(languages);
            ManuallyDrop::drop(assets);
            ManuallyDrop::drop(platform);
            ManuallyDrop::drop(stack);
            ManuallyDrop::drop(objects);
            ManuallyDrop::drop(nav);
            ManuallyDrop::drop(reload);
            ManuallyDrop::drop(pictures);
            ManuallyDrop::drop(signals_to_hear);
            ManuallyDrop::drop(restorers);
            ManuallyDrop::drop(posed);
            ManuallyDrop::drop(platform_asks);
            ManuallyDrop::drop(sound_asks);
            ManuallyDrop::drop(files_asks);
            ManuallyDrop::drop(updates);
            ManuallyDrop::drop(group_asks);
            ManuallyDrop::drop(facts);
        }
    }

    /// What the project's build says now, read anew.
    fn built(&self) -> Built {
        // SAFETY: a `static` of the project's: shared references and numbers. A
        // change writes over it between two frames, when nobody reads it.
        unsafe { std::ptr::read_volatile(self.built) }
    }

    pub(crate) fn build_marks(&self) -> BuildMarks {
        let built: Built = self.built();
        let mark_of_page = |page: &'static BuiltPage| PageMark {
            built: BuiltFile::of(page),
            file: built.tables.pages.iter().find(|row| std::ptr::eq(row.page, page)).map(|row| row.file),
            widgets: page.nodes.iter().enumerate().filter(|(_, node)| node.widget != gogo_ui::NO_STR).map(|(at, _)| NodeId::from_index(at)).collect(),
        };
        let pages: Vec<Option<PageMark>> = self.objects.iter().map(|object| object.as_ref()?.built_page().map(mark_of_page)).collect();
        BuildMarks { all: mark_of(&built), pages }
    }

    /// The project's values the program holds: the state, then the struct of
    /// every live page, also one that is not drawn.
    pub(crate) fn held_values(&mut self) -> Vec<HeldValue> {
        let mut values: Vec<HeldValue> = Vec::new();
        if let Some(functions) = crate::live::functions() {
            values.push(HeldValue { type_name: (functions.type_name)().to_string(), address: (&raw mut *self.app).cast(), layout: (functions.layout)(), place: Place::State });
        }
        for (index, object) in self.objects.iter_mut().enumerate() {
            let Some(object) = object else { continue };
            // One of TurboDot's own pages never changes.
            let Some(around) = object.page_around() else { continue };
            let place: Place = Place::Page { id: PageId::from_index(index), object_layout: Layout::for_value(&**object), around };
            let type_name: String = object.page_type_name().to_string();
            let page: &mut dyn std::any::Any = object.page_mut();
            values.push(HeldValue { type_name, layout: Layout::for_value(page), address: std::ptr::from_mut(page).cast(), place });
        }
        values
    }

    /// Puts the state in the box `new` in the place of the one there. Returns the
    /// address of the old box, for the caller to free: nothing is dropped.
    ///
    /// # Safety
    ///
    /// `new` comes from a `Box` of the state's type now.
    pub(crate) unsafe fn put_state(&mut self, new: *mut u8) -> *mut u8 {
        // SAFETY: the caller's word.
        let new: Box<LiveApp> = unsafe { Box::from_raw(new.cast()) };
        Box::into_raw(std::mem::replace(&mut self.app, new)).cast()
    }

    /// As `put_state`, for the object of the live page `id`.
    pub(crate) fn put_page(&mut self, id: PageId, new: Box<dyn PageObject<LiveApp>>) -> *mut u8 {
        let old: Box<dyn PageObject<LiveApp>> = self.objects[id.index()].replace(new).expect("the page is alive");
        Box::into_raw(old).cast()
    }

    /// Forgets every struct of the project's pages, and shows their pictures on
    /// with no code behind them.
    ///
    /// Needed once a change lost a value: the ones after it still have their old
    /// fields, and all code there is reads new ones. Nothing is dropped, for
    /// the same reason.
    pub(crate) fn forget_pages(&mut self) {
        for object in self.objects.iter_mut().flatten().filter(|object| object.page_around().is_some()) {
            let no_code: Box<dyn PageObject<LiveApp>> = Box::new(FileOnlyPage::with_its_file_open());
            std::mem::forget(std::mem::replace(object, no_code));
        }
    }

    /// After a change, with the new code there: pages know their handlers
    /// again. `is_changed`: false when nothing of it went in. `before`:
    /// `build_marks` of before.
    ///
    /// With a change in, all that the old code made is made again
    /// (`make_everything_again`), and pages show the files the new code was made
    /// with (`show_build`). `Page::loaded` is not called again for a page that
    /// is open: it often makes what is there once, a layer or a child page.
    pub(crate) fn after_change(&mut self, is_changed: bool, before: &BuildMarks) {
        let shown: PagesShown = if is_changed { self.show_build(before) } else { PagesShown::default() };
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            let Some(object) = self.objects[index].as_mut().filter(|_| self.stack.contains(id)) else { continue };
            object.read_handler_names(self.stack.get(id));
            let signals: Option<SignalsToHear> = object.new_signals_to_hear();
            self.set_signals_to_hear(id, signals);
        }
        if !is_changed {
            return;
        }
        // The last first: a page opened over another goes before it.
        for child in shown.without_box.into_iter().rev() {
            if self.stack.contains(child) {
                self.end_child_page(child);
            }
        }
        let mut to_load: Vec<PageId> = take_not_loaded();
        to_load.extend(shown.of_other_file);
        to_load.sort_unstable_by_key(|id| id.index());
        to_load.dedup();
        for id in shown.of_same_file {
            if self.stack.contains(id) && !to_load.contains(&id) {
                let had: &[NodeId] = before.pages.get(id.index()).and_then(Option::as_ref).map_or(&[], |mark| &mark.widgets);
                self.call(id, |page, host| page.load_new_widgets(host, &|node| !had.contains(&node)));
            }
        }
        for id in to_load {
            if self.stack.contains(id) {
                self.tell_loaded(id);
            }
        }
        self.make_everything_again();
        self.hide_panic();
        self.carry_out_requests();
    }

    /// Everything the program keeps that the project's code made is out of
    /// date: what it wrote into the pages, the draw commands of their Surfaces,
    /// the texts of the language. The next frame makes all of it again and lays
    /// every page out (`Page::after_layout` follows each layout).
    ///
    /// Needed because what is kept is kept by its values, and with new code the
    /// same values give another result: a page that stands still would go on
    /// showing the old one. This is the one place that says so, for all of it.
    ///
    /// A page that is not in view hears `show` when it comes into view, as
    /// always.
    fn make_everything_again(&mut self) {
        for index in 0..self.objects.len() {
            let id: PageId = PageId::from_index(index);
            let Some(object) = self.objects[index].as_ref().filter(|_| self.stack.contains(id)) else { continue };
            let page_ui: &mut PageUi = self.stack.get_mut(id);
            page_ui.is_modal = object.takes_every_touch() && !self.window.layers.contains(&id);
            page_ui.runtime.dirty = true;
            draw_surfaces_again(page_ui);
        }
        self.languages.carried_out = None;
        self.languages.is_stale = true;
        self.order_drawn_pages();
        self.show_pages_in_view();
    }

    /// Takes in the project's build when it says something else than `before`
    /// the change: its pictures and fonts, and the file of each open page whose
    /// code names another compile of it now.
    fn show_build(&mut self, before: &BuildMarks) -> PagesShown {
        let mut shown = PagesShown::default();
        let now: BuildMarks = self.build_marks();
        if now == *before {
            return shown;
        }
        if now.all != before.all {
            self.take_build();
        }
        for (index, page) in now.pages.iter().enumerate() {
            let id: PageId = PageId::from_index(index);
            let Some(page) = page.as_ref().filter(|_| self.stack.contains(id)) else { continue };
            let had: Option<&PageMark> = before.pages.get(index).and_then(Option::as_ref);
            if had == Some(page) {
                continue;
            }
            self.show_built_page(id, &mut shown.without_box);
            let is_same_file: bool = had.is_none_or(|had| had.file == page.file);
            if is_same_file { shown.of_same_file.push(id) } else { shown.of_other_file.push(id) }
        }
        shown
    }

    /// Takes in the pictures and fonts of the project's build, for a page that
    /// names one it did not have, and has each page compared with its file
    /// again: a save that named one was refused until now.
    fn take_build(&mut self) {
        let built: Built = self.built();
        let changed: Vec<ImageKey> = self.assets.take_build(&built);
        self.pictures.forget(&changed);
        self.tables = built.tables;
        self.edit_bar_page = built.edit_bar;
        self.reload.take_build(built.tables);
        for (_, page_ui) in self.stack.iter_mut() {
            page_ui.page.follows.compare_again();
        }
    }

    /// Shows page `id` as the compiled file its code names now
    /// (`PageUi::take_built_page`), and brings what the program keeps by the
    /// page's nodes to their new numbers. Adds the child pages whose box is gone
    /// to `without_box`.
    ///
    /// Needed because Rinko compiles a page's file again with the project's
    /// code, and the code then names its nodes by the numbers of that compile.
    fn show_built_page(&mut self, id: PageId, without_box: &mut Vec<PageId>) {
        let Some(object) = self.objects[id.index()].as_mut() else { return };
        let fresh: gogo_ui::Page = object.open_page(&mut self.reload, &mut self.assets);
        self.files_asks.set_not_shown(id, None);
        let mut freed: (Vec<ImageKey>, Vec<ImageKey>) = Default::default();
        let numbers: NewNumbers = self.stack.get_mut(id).take_built_page(fresh, &mut freed);
        self.code_pictures_to_release.extend(freed.0);
        self.pictures_to_release.extend(freed.1);
        for (child, parent_of) in self.parent_of.iter_mut().enumerate() {
            let Some((_, node)) = parent_of.as_mut().filter(|(parent, _)| *parent == id) else { continue };
            match numbers.of(*node) {
                Some(new) => *node = new,
                None => without_box.push(PageId::from_index(child)),
            }
        }
        self.saved_asleep.retain(|saved| saved.parent != id || numbers.of(saved.node).is_some());
        for saved in self.saved_asleep.iter_mut().filter(|saved| saved.parent == id) {
            saved.node = numbers.of(saved.node).unwrap_or(saved.node);
        }
        if self.window.captured.is_some_and(|by| by.page == id) {
            // The next frame captures it for the Surface that asks.
            self.window.captured = None;
            self.assets.note_mouse_capture_news();
        }
        self.window.middle_drag = self.window.middle_drag.filter(|drag| drag.page != id);
    }

    /// Calls `Page::show` of each page in view: the pages of the back stack that
    /// are drawn, the backdrop page, the layers, pages kept off screen, and what
    /// their boxes show.
    fn show_pages_in_view(&mut self) {
        let top: PageId = self.top();
        for id in self.window.back_stack.clone() {
            if self.stack.is_ordered(id) {
                self.show_in_view(id, id != top);
            }
        }
        let others: Vec<PageId> = self.window.backdrop.into_iter().chain(self.window.layers.iter().copied()).chain(self.kept_off_screen.iter().map(|kept| kept.page)).collect();
        for id in others {
            self.show_in_view(id, false);
        }
    }

    /// Calls `show` of page `id` and of the pages its boxes show. `is_covered`:
    /// a page that lets it show is open over it, so it hears `covered` again
    /// after `show`.
    fn show_in_view(&mut self, id: PageId, is_covered: bool) {
        self.call(id, |page, host| page.show(host));
        if is_covered {
            self.call(id, |page, host| page.covered(host));
        }
        for child in self.child_order.clone() {
            let is_in_box: bool = self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id);
            let is_shown: bool = self.stack.is_ordered(child) && !is_set(&self.is_box_hidden, child) && !self.is_leaving(child);
            if is_in_box && is_shown {
                self.show_in_view(child, is_covered || is_set(&self.is_passed, child));
            }
        }
    }

    /// Makes pages follow their `.gogo` files, in folder build read them
    /// from. Does nothing when pages follow a folder already.
    ///
    /// Needed for a program Rinko runs whose code never asks for it
    /// (`Program::new` alone): ONLY a page following its file knows which
    /// line wrote each of its boxes. Without it Storvald's Pick outlined no
    /// box of such a program and opened no line, and text typed in a page's
    /// file showed only after a save.
    ///
    /// WARNING: next frame reads file of each open page, and each page
    /// opened later compiles its file once more.
    pub(crate) fn follow_page_files_unless_followed(&mut self) {
        if !self.reload.is_on() {
            let folder: PathBuf = self.built().folder.into();
            self.follow_page_files_in(&folder);
        }
    }

    /// Pages say what is typed in their files from the next frame on, before
    /// anybody saves it. A text that is no page yet leaves the page as it was.
    ///
    /// The numbers a new node gets here are not the build's, which come with the
    /// save: the page is brought to those then (`show_built_page`).
    pub(crate) fn take_texts(&mut self, texts: Vec<FileText>) {
        if texts.is_empty() {
            return;
        }
        let folder: PathBuf = self.page_folder.clone().unwrap_or_else(|| self.built().folder.into());
        for FileText { path, text } in texts {
            if let Some(name) = crate::live::place_in(&folder, &path) {
                self.reload.set_text(&name, text);
            }
        }
    }

    /// Shows what a panic in the project's code said, in a box over every page.
    pub(crate) fn show_panic(&mut self, panic: &Panic) {
        if self.panic_layer().is_none() {
            self.add_layer_object(Box::new(panic_box::page()));
        }
        let Some(id) = self.panic_layer() else { return };
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        for (label, words) in panic_box::words(panic, crate::live::project_folder(), is_code_lost()) {
            let label: NodeId = page_ui.node(label);
            page_ui.set_text(label, &words);
            page_ui.set_visible(label, !words.is_empty());
        }
        page_ui.set_visible(ROOT, true);
    }

    fn hide_panic(&mut self) {
        if let Some(id) = self.panic_layer() {
            self.stack.get_mut(id).set_visible(ROOT, false);
        }
    }

    /// The layer of the box, once a panic made it.
    pub(crate) fn panic_layer(&self) -> Option<PageId> {
        self.window.layers.iter().copied().find(|id| self.page_type(*id) == Some(TypeId::of::<FileOnlyPage>()) && self.stack.get(*id).page.find(panic_box::ROOT).is_some())
    }
}

/// A mark of what `built` says: another one when a page, a picture, a font or a
/// text is new, or says something else.
fn mark_of(built: &Built) -> u64 {
    let mut mark = DefaultHasher::new();
    for page in built.tables.pages {
        (page.file, page.text).hash(&mut mark);
    }
    // By the place of its bytes: other ones are never in the place of old ones.
    for (name, bytes) in built.tables.images {
        (name, bytes.map(|bytes| (bytes.as_ptr(), bytes.len()))).hash(&mut mark);
    }
    for (key, bytes) in built.fonts {
        (key, bytes.as_ptr(), bytes.len()).hash(&mut mark);
    }
    (built.tables.keys, built.release_unused, built.loads.groups).hash(&mut mark);
    for (path, load) in built.loads.pictures {
        (path, load.loading as u8, load.load_group).hash(&mut mark);
    }
    mark.finish()
}

/// Has the next frame ask the page's code for the draw commands of each
/// `Surface draw=commands` again: the ones it has are the old code's.
fn draw_surfaces_again(page_ui: &mut PageUi) {
    for index in 0..page_ui.page.nodes.len() {
        let node: NodeId = NodeId::from_index(index);
        if let Some(surface) = CommandSurface::of(&page_ui.page, node) {
            page_ui.runtime.surface_changed(&mut page_ui.page, surface);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a page's file that Rinko writes into the place of the old one
    /// counts as the old one: an open page would go on with its old words.
    #[test]
    fn a_file_with_a_new_list_is_another_one_in_the_same_place() {
        // SAFETY: a page is shared slices and numbers, which a copy may share.
        let copy: BuiltPage = unsafe { std::ptr::read(&raw const crate::start::tests::ui::loop_test_page::PAGE) };
        let place: &'static mut BuiltPage = Box::leak(Box::new(copy));
        let at: *mut BuiltPage = place;
        // SAFETY: nothing else reads the place while it is written.
        let look = move || BuiltFile::of(unsafe { &*at });
        let before: BuiltFile = look();
        assert!(before == look());
        unsafe { (*at).strings = &["Go"] };
        assert!(before != look());
    }
}
