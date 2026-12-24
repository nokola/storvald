//! What a change of the project's code means for the program's pages, and the
//! box that says why that code stopped (`crate::live`).

use std::alloc::Layout;

use gogo_ui::CommandSurface;
use rinko_player::message::Panic;

use super::*;
use crate::live::{HeldValue, LiveApp, Place, is_code_lost, panic_box, take_not_loaded};
use crate::{BuiltPage, FileOnlyPage};

/// A page's compiled file, to tell whether a change has another one.
///
/// Its address alone does not tell: Rinko writes a changed `static` into the
/// place of the old one. A list that changed gets new memory, and none is
/// freed, so the addresses of the file's lists tell.
#[derive(PartialEq, Eq)]
pub(crate) struct BuiltFile {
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
    }

    /// By page's id: the compiled file each live page's code names.
    pub(crate) fn built_pages(&self) -> Vec<Option<BuiltFile>> {
        self.objects.iter().map(|object| object.as_ref()?.built_page().map(BuiltFile::of)).collect()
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

    /// Puts the value in the box `new` in the place of `value`, and frees the
    /// memory of `value`, which was taken out of it. `value` is the new one from
    /// then on, of `new_layout`.
    ///
    /// # Safety
    ///
    /// `value` is one of `held_values`, still in its place. `new` comes from a
    /// `Box` of the type `value` has now.
    pub(crate) unsafe fn put_value(&mut self, value: &mut HeldValue, new: *mut u8, new_layout: Layout) {
        // SAFETY: the caller's word. A `Box` of the old value is made a pointer
        // and never dropped.
        unsafe {
            let (old, layout): (*mut u8, Layout) = match &mut value.place {
                Place::State => {
                    let old: Box<LiveApp> = std::mem::replace(&mut self.app, Box::from_raw(new.cast()));
                    value.address = new;
                    (Box::into_raw(old).cast(), value.layout)
                }
                Place::Page { id, object_layout, around } => {
                    let mut object: Box<dyn PageObject<LiveApp>> = around(new);
                    value.address = std::ptr::from_mut(object.page_mut()).cast();
                    let old_layout: Layout = std::mem::replace(object_layout, Layout::for_value(&*object));
                    let Some(old) = self.objects[id.index()].replace(object) else { return };
                    (Box::into_raw(old).cast(), old_layout)
                }
            };
            value.layout = new_layout;
            if layout.size() != 0 {
                std::alloc::dealloc(old, layout);
            }
        }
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
    /// again. `is_changed`: false when nothing of it went in. `built_before`:
    /// `built_pages` of before.
    ///
    /// With a change in, all that the old code made is made again
    /// (`make_everything_again`).
    pub(crate) fn after_change(&mut self, is_changed: bool, built_before: &[Option<BuiltFile>]) {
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
        let mut to_load: Vec<PageId> = take_not_loaded();
        let changed_files = self.built_pages().into_iter().enumerate().filter(|(index, built)| built.is_some() && built_before.get(*index).is_some_and(|before| before != built));
        for id in changed_files.map(|(index, _)| PageId::from_index(index)).collect::<Vec<PageId>>() {
            if self.stack.contains(id) && !self.show_built_page(id) && !to_load.contains(&id) {
                to_load.push(id);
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
            page_ui.is_modal = object.takes_every_touch() && !self.layers.contains(&id);
            page_ui.runtime.dirty = true;
            draw_surfaces_again(page_ui);
        }
        self.languages.carried_out = None;
        self.languages.is_stale = true;
        self.order_drawn_pages();
        self.show_pages_in_view();
    }

    /// Shows page `id` as the compiled file its code names now, which is
    /// another than the one it was opened with.
    ///
    /// Needed because Rinko compiles a page's file again with the project's
    /// code, and the code then names its nodes by the numbers of that compile.
    ///
    /// Returns false when the file has other nodes than before: the page
    /// starts anew, and must hear `loaded`. The project's struct stays as it
    /// is. What its boxes held is freed: `loaded` and `show` set it again.
    fn show_built_page(&mut self, id: PageId) -> bool {
        let Some(mut object) = self.objects[id.index()].take() else { return true };
        let fresh: gogo_ui::Page = object.open_page(&mut self.reload, &mut self.assets);
        self.files_asks.set_not_shown(id, None);
        if self.stack.get_mut(id).take_built_page(fresh) {
            object.read_handler_names(self.stack.get(id));
            self.objects[id.index()] = Some(object);
            return true;
        }
        let is_modal: bool = self.stack.get(id).is_modal;
        self.objects[id.index()] = Some(object);
        while let Some(child) = self.child_order.iter().rev().copied().find(|child| self.parent_of[child.index()].is_some_and(|(parent, _)| parent == id)) {
            self.end_child_page(child);
        }
        while let Some(kept) = self.kept_off_screen.iter().find(|kept| kept.keeper == id).map(|kept| kept.page) {
            self.free(kept);
        }
        self.saved_asleep.retain(|saved| saved.parent != id);
        self.release_pictures_of(id);
        self.has_freed_a_page = true;
        let Some(mut object) = self.objects[id.index()].take() else { return true };
        let mut page_ui: PageUi = self.open_page_ui(object.as_mut(), false, None);
        page_ui.is_modal = is_modal;
        *self.stack.get_mut(id) = page_ui;
        self.objects[id.index()] = Some(object);
        self.is_kind_checked[id.index()] = false;
        self.order_drawn_pages();
        false
    }

    /// Calls `Page::show` of each page in view: the pages of the back stack that
    /// are drawn, the backdrop page, the layers, pages kept off screen, and what
    /// their boxes show.
    fn show_pages_in_view(&mut self) {
        let top: PageId = self.top();
        for id in self.back_stack.clone() {
            if self.stack.is_ordered(id) {
                self.show_in_view(id, id != top);
            }
        }
        let others: Vec<PageId> = self.backdrop.into_iter().chain(self.layers.iter().copied()).chain(self.kept_off_screen.iter().map(|kept| kept.page)).collect();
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

    /// Shows what a panic in the project's code said, in a box over every page.
    pub(crate) fn show_panic(&mut self, panic: &Panic) {
        if self.panic_layer().is_none() {
            self.add_layer_object(Box::new(panic_box::page()));
        }
        let Some(id) = self.panic_layer() else { return };
        let page_ui: &mut PageUi = self.stack.get_mut(id);
        for (label, words) in panic_box::words(panic, is_code_lost()) {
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
        self.layers.iter().copied().find(|id| self.page_type(*id) == Some(TypeId::of::<FileOnlyPage>()) && self.stack.get(*id).page.find(panic_box::ROOT).is_some())
    }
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
