//! What a page's code writes into its page and reads from it.

use std::fmt::Write as _;
use std::marker::PhantomData;
use std::sync::Arc;

#[cfg(feature = "gpu")]
use gogo_ui::page::{PropKey, Value};
use gogo_ui::prop::{Key, PropValue, WriteAs};
use gogo_ui::rich::{LinkId, RichStr, TextFormat};
use gogo_ui::runtime::{Item, ItemKey, Resolved};
use gogo_ui::{RowAtTop, SavedLayout, CommandSurface, EventList, FontKey, Kind, Mods, NO_NODE, NO_STR, NodeId, NodeName, PictureSurface, RectEpx, RepeatName, TabName, TabsName, TextStyleName, ThemeName, Visibility};

use crate::guest_input::{ForGuest, GuestInput};
use crate::pages::{CodePicture, PageUi};
use gogo_ui::{Epx, PointEpx, WholeSizePx, ZoomBy};

/// Distance one notch of a mouse wheel moves a scrolling box, in epx.
const WHEEL_NOTCH_EPX: Epx = Epx(48.0);

/// What a press of the mouse's middle button is for (`PageUi::middle_button_at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum MiddleButton {
    /// It drags what this scroller shows.
    Drags(NodeId),
    /// A box there takes it.
    IsTaken,
    /// Nothing of the page takes it: perhaps the page around it does.
    PassesOn,
}

/// Where each node of a page sat at page's last layout.
///
/// Needed as a value apart from `PageUi`: a page has no rectangles
/// until its first layout, and its `loaded`, `show` and first `frame`
/// run before that. `Page::after_layout` gets one, of the layout just
/// made. Any other call asks `PageUi::layout`, which answers `None`
/// while there is none.
///
/// Holds no borrow of the page: page's code writes its nodes
/// (`host.ui`) while it reads rectangles from this.
pub struct Layout<'a> {
    rects: Arc<Vec<RectEpx>>,
    /// Ties this value to the call it was handed to, or to the borrow
    /// it was asked with: it cannot be kept past a later layout.
    of: PhantomData<&'a ()>,
}

impl Layout<'_> {
    /// Where `node` sat at that layout, in epx of the page.
    ///
    /// WARNING: panics for a node made since then, such as a row that
    /// `set_items` just added: `try_rect` is for those.
    #[inline]
    pub fn rect(&self, node: impl NodeName) -> RectEpx {
        self.rects[node.node().index()]
    }

    /// As `rect`. `None`: `node` was made after that layout.
    pub fn try_rect(&self, node: impl NodeName) -> Option<RectEpx> {
        self.rects.get(node.node().index()).copied()
    }
}

impl PageUi {
    /// Node the page's file names `name`.
    ///
    /// WARNING: panics when page has no such node. Page built with the
    /// program has its nodes as `ui::<file>::NAMES`, which cannot name a
    /// missing one.
    pub fn node(&self, name: &str) -> NodeId {
        self.page.find(name).unwrap_or_else(|| panic!("the page has no node named `{name}`"))
    }

    /// Picks the `page_transition` block the page comes and goes by from
    /// now on, in place of the one its file names:
    /// `ui::turns::PageTransition::Feather` for a block that the
    /// program's `turns.gogo` writes, on every page whose file uses that
    /// file, and `gogo::OwnPageTransition::Feather` for one of gogo's
    /// own, on any page.
    ///
    /// Needed by code that knows more than the file: a page that opens
    /// one way from a list and another way from a notification. Call it
    /// in `loaded` for how the page comes in, and before `nav.go` on the
    /// page that opens another for how that page goes.
    pub fn set_page_transition<T: gogo_ui::PageTransitionName>(&mut self, transition: T) {
        self.runtime.set_page_transition(&mut self.page, transition);
    }

    /// Names `node` as the page's shared item: of the boxes that carry
    /// its `page_shared_as=` label, this one flies to the next page, and
    /// back from it.
    ///
    /// Needed where the page knows more than a press says: a row chosen
    /// with a key, a page opened by code for one of many rows. Call it
    /// before `nav.go`. With no call the box in the item that was
    /// pressed flies, else the one that flew last, else the first on
    /// screen.
    pub fn set_page_shared_item(&mut self, node: impl NodeName) {
        self.runtime.set_page_shared_item(node);
    }

    /// Writes text `node` shows. Same text written again changes nothing.
    pub fn set_text(&mut self, node: NodeId, text: &str) {
        self.runtime.set_text(&mut self.page, node, text);
    }

    /// Writes the font `node`'s text shows in: a key `host.fonts` handed
    /// out (`Fonts::add_face`, `add_system_face`, `face_key`). Same key
    /// written again changes nothing.
    ///
    /// Needed for a font no file names on that node: one the user
    /// picks. Takes no text: a key no face is under cannot be written
    /// here.
    ///
    /// Allocates the first time page meets this key.
    #[inline]
    pub fn set_font(&mut self, node: impl NodeName, key: &FontKey) {
        self.runtime.set_font(&mut self.page, node, key);
    }

    /// Writes a property on every strip of tabs that the Dock `dock` makes, the
    /// ones made later too (`Runtime::set_dock_strips`).
    pub fn set_dock_strips<T: PropValue>(&mut self, dock: impl NodeName, key: Key<T>, value: impl WriteAs<T>) {
        self.runtime.set_dock_strips(&self.page, dock, key, value);
    }

    /// `set_dock_strips` that lands at once: for a page that comes back into
    /// view.
    pub fn set_dock_strips_instant<T: PropValue>(&mut self, dock: impl NodeName, key: Key<T>, value: impl WriteAs<T>) {
        self.runtime.set_dock_strips_instant(&self.page, dock, key, value);
    }

    /// Takes `set_font` back: `node` shows its text in the font its
    /// file says again.
    #[inline]
    pub fn clear_font(&mut self, node: impl NodeName) {
        self.runtime.clear_font(node);
    }

    /// Text `node` shows: last `set_text`, else `text=` from its file.
    pub fn text_of(&self, node: NodeId) -> Option<&str> {
        self.runtime.text_of(&self.page, node)
    }

    /// Writes the rich text `node`, a Label, shows: letters in runs of
    /// formats. Written in place after its first write.
    #[inline]
    pub fn set_rich(&mut self, node: impl NodeName, rich: RichStr<'_>) {
        self.runtime.set_rich(&mut self.page, node, rich);
    }

    /// As `Runtime::set_markdown`: shows Markdown on a Label or a
    /// Document, each part in the looks of the node's text theme
    /// (`text_theme Reader { h1 font_size=28 }`). Read before the next
    /// frame's layout: the text shows in that frame, and `text_of` returns
    /// the old text until then.
    pub fn set_markdown(&mut self, node: impl NodeName, source: &str) {
        self.runtime.set_markdown(&mut self.page, node, source);
    }

    /// As `Runtime::set_markdown_in`: `set_markdown`, with the folder a
    /// picture's relative path is read against (a Markdown file the user
    /// opened, its pictures beside it).
    pub fn set_markdown_in(&mut self, node: impl NodeName, source: &str, folder: &std::path::Path) {
        self.runtime.set_markdown_in(&mut self.page, node, source, folder);
    }

    /// As `Runtime::text_reader`: what the Document `node`'s text needs to
    /// be read into blocks on another thread (`TextReader::read_markdown`,
    /// `TextReader::read_plain`), for `set_read_text` to show. A file's
    /// thread reads its text there, and the window does not stop for a
    /// long one.
    ///
    /// Gotcha: taken in a page's `loaded`, it resolves the page first, so
    /// its looks are the page's and not gogo's defaults.
    pub fn text_reader(&mut self, node: impl NodeName) -> gogo_ui::TextReader {
        self.runtime.text_reader(&self.page, node)
    }

    /// As `Runtime::set_read_text`: shows a text read on another thread
    /// on the Document `node`, from the next frame. Read again on the
    /// window's thread only if the Document's looks changed since its
    /// reader was taken.
    pub fn set_read_text(&mut self, node: impl NodeName, read: gogo_ui::ReadText) {
        self.runtime.set_read_text(&mut self.page, node, read);
    }

    /// As `Runtime::set_read_text_in`: `set_read_text`, with the folder a
    /// picture's relative path is read against (a Markdown file the user
    /// opened, its pictures beside it).
    pub fn set_read_text_in(&mut self, node: impl NodeName, read: gogo_ui::ReadText, folder: &std::path::Path) {
        self.runtime.set_read_text_in(&mut self.page, node, read, folder);
    }

    /// As `Runtime::append_markdown`: adds Markdown to the end of the text
    /// a Document or a Label shows, for a reply that arrives a few words at
    /// a time.
    pub fn append_markdown(&mut self, node: impl NodeName, more: &str) {
        self.runtime.append_markdown(&mut self.page, node, more);
    }

    /// As `Runtime::replace_markdown_end`: `append_markdown` in place of the
    /// text's last `bytes` bytes, for a line at its end that changes.
    pub fn replace_markdown_end(&mut self, node: impl NodeName, bytes: usize, more: &str) {
        self.runtime.replace_markdown_end(&mut self.page, node, bytes, more);
    }

    /// As `Runtime::source_of`: the text code wrote on a Document, or the
    /// Markdown code wrote on a Label, as written.
    pub fn source_of(&self, node: impl NodeName) -> Option<&str> {
        self.runtime.source_of(node)
    }

    /// As `Runtime::lone_caret`: where the caret of the Document `node` is in
    /// its text, when it has one caret and nothing selected.
    pub fn lone_caret(&self, node: impl NodeName) -> Option<gogo_ui::SourceByte> {
        self.runtime.lone_caret(node)
    }

    /// As `Runtime::edit_text`: changes places of the text of the Document
    /// `node`, in one step of undo. The places are of `source_of`, in any
    /// order.
    pub fn edit_text<'t>(&mut self, node: impl NodeName, edits: impl IntoIterator<Item = (std::ops::Range<gogo_ui::SourceByte>, &'t str)>) -> Result<(), gogo_ui::EditError> {
        self.runtime.edit_text(&self.page, node, edits)
    }

    /// As `Runtime::link_url`: the address of the link `link` on a Label or
    /// a Document, `None` for a link with none.
    ///
    /// Needed by an `on:run_activate=` handler that opens some addresses
    /// itself (a page of the program) and leaves the rest to TurboDot.
    pub fn link_url(&self, node: impl NodeName, link: LinkId) -> Option<&str> {
        self.runtime.link_url(&self.page, node, link)
    }

    /// As `Runtime::show_colors`: a thick bar of its color under each color
    /// `colors` finds in the text code wrote on the Document `node`.
    pub fn show_colors(&mut self, node: impl NodeName, colors: Option<Arc<dyn gogo_ui::ColorsInLine>>) {
        self.runtime.show_colors(node, colors);
    }

    /// As `Runtime::link_place`: letters of the text code wrote on the
    /// Document `node` are a link, until another call or an edit. Which letter
    /// the mouse is on: `Host::letter_at`.
    pub fn link_place(&mut self, node: impl NodeName, link: Option<(std::ops::Range<gogo_ui::SourceByte>, LinkId)>) {
        self.runtime.link_place(node, link);
    }

    /// As `Runtime::selected_places`: where the selection of the Document
    /// `node` starts and ends in the text code wrote on it.
    pub fn selected_places(&self, node: impl NodeName) -> Option<std::ops::Range<gogo_ui::SourceByte>> {
        self.runtime.selected_places(node)
    }

    /// As `Runtime::selected_source`: the text code wrote on the Document
    /// `node` between its selection's places, as written.
    pub fn selected_source(&self, node: impl NodeName) -> Option<&str> {
        self.runtime.selected_source(node)
    }

    /// As `Runtime::selected_words`: the selected words of the Document
    /// `node`, as they show.
    pub fn selected_words(&self, node: impl NodeName) -> Option<String> {
        self.runtime.selected_words(&self.page, node)
    }

    /// As `Runtime::find_words`: every place where the Document `node` shows
    /// `words`, for a find bar. `None`: a text written since the last frame
    /// shows first; ask again in `Page::after_layout`.
    pub fn find_words(&self, node: impl NodeName, words: &str) -> Option<Vec<std::ops::Range<gogo_ui::SourceByte>>> {
        self.runtime.find_words(&self.page, node, words)
    }

    /// Adds `text` to the last run of the rich text `node` shows, in that
    /// run's format: for words that arrive one by one.
    #[inline]
    pub fn append_rich(&mut self, node: impl NodeName, text: &str) {
        self.runtime.append_rich(&mut self.page, node, text);
    }

    /// The rich text `node` shows: one code wrote, or a sentence of its
    /// file (`text=rich"…"`).
    #[inline]
    pub fn rich_of(&self, node: impl NodeName) -> Option<RichStr<'_>> {
        self.runtime.rich_of(&self.page, node)
    }

    /// The format a style of page's file gives text, in the shown theme
    /// variant: `ui::<file>::TextStyle::Link` for a rich text code writes.
    ///
    /// Allocates only the first time a font is named.
    #[inline]
    pub fn style_format(&mut self, style: impl TextStyleName) -> TextFormat {
        self.runtime.style_format(&self.page, style)
    }

    /// Writes the text of a page value (`$name = "…"` in page's file):
    /// every sentence and every `text=$name` shows it from the next frame.
    #[inline]
    pub fn set_theme_text(&mut self, name: impl ThemeName, text: &str) {
        self.runtime.set_theme_text(&mut self.page, name, text);
    }

    /// Picks this page's own theme variant: `"dark"` shows what the
    /// file's `theme dark { … }` writes (its colors, its text theme), `""`
    /// the file's defaults. Shows from the next frame.
    ///
    /// Needed for a page that differs from the rest of the program (a
    /// dark photo viewer in a light app). The whole program turns with
    /// `Nav::set_theme_variant`.
    ///
    /// WARNING: from then on the page keeps its own: the program's
    /// variant passes it by.
    pub fn set_theme_variant(&mut self, variant: &str) {
        self.has_own_theme_variant = true;
        self.runtime.set_theme_variant(&self.page, variant);
    }

    /// Picks this page's own accent: all that says `accent` in its file, and
    /// gogo's own switches, sliders and marks in it. `None` is the color its
    /// file says. Shows from the next frame.
    ///
    /// Needed for a page that differs from the rest of the program (each
    /// project's page in the project's color). The whole program turns with
    /// `Nav::set_accent`.
    ///
    /// WARNING: from then on the page keeps its own, also with `None`: the
    /// program's accent passes it by.
    pub fn set_accent(&mut self, color: impl Into<Option<gogo_ui::Color_Straight_Srgb_4xU8_RGBA>>) {
        self.has_own_accent = true;
        self.runtime.set_accent(&mut self.page, color);
    }

    /// Shows a picture made in code in `surface`, a `Surface
    /// draw=picture` of page's file. `rgba`: `width` x `height` pixels,
    /// four bytes each (R, G, B, A; straight alpha, sRGB), row by row
    /// from the top.
    ///
    /// Needed for what no file holds: a thumbnail of user's work, a
    /// preview. Callable anywhere: `loaded`, `show`, a handler. It needs
    /// no GPU, so a page that calls it runs in a test.
    ///
    /// The Surface keeps the size its file gives it: the picture is
    /// fitted into it by the Surface's `fit=`. A Surface whose file says
    /// `aspect=natural` takes the picture's shape instead, from the next
    /// frame. Pixels reach the screen at the next frame drawn on a GPU.
    ///
    /// Page takes `rgba` over, with no copy, and keeps it while it
    /// lives: a renderer made new gets the pixels again. Picture that
    /// changes every frame: draw it into a texture on the GPU instead
    /// (`set_picture_texture`), which keeps no pixels.
    ///
    /// WARNING: panics when `rgba` is not `size.w * size.h * 4` bytes long.
    ///
    /// Returns buffer of the picture `surface` showed before, empty for
    /// its first picture. Page that fills it for its next picture
    /// allocates nothing.
    pub fn set_picture(&mut self, surface: PictureSurface, size: WholeSizePx, rgba: Vec<u8>) -> Vec<u8> {
        let node: NodeId = surface.node();
        let WholeSizePx { w: width, h: height } = size;
        let byte_count: usize = width as usize * height as usize * 4;
        assert_eq!(rgba.len(), byte_count, "set_picture: {width} x {height} pixels are {byte_count} bytes (4 a pixel, R G B A), and `rgba` holds {}", rgba.len());
        let at: usize = match self.code_pictures.iter().position(|picture| picture.node == node) {
            Some(at) => at,
            None => {
                self.code_pictures.push(CodePicture { node, key: None, width: 0, height: 0, rgba: Vec::new(), is_size_new: true, is_uploaded: false });
                self.code_pictures.len() - 1
            }
        };
        let picture: &mut CodePicture = &mut self.code_pictures[at];
        picture.width = width;
        picture.height = height;
        picture.is_size_new = true;
        picture.is_uploaded = false;
        std::mem::replace(&mut picture.rgba, rgba)
    }

    /// Test instrument: the size and the pixels `set_picture` last gave
    /// `surface`, four bytes a pixel.
    ///
    /// Needed by a test of a page that draws a picture of its own: the
    /// CPU's frame draws no Surface, so the page is where its pixels
    /// can be read.
    ///
    /// Returns `None` for a Surface that `set_picture` gave nothing.
    #[doc(hidden)]
    pub fn debug_picture(&self, surface: PictureSurface) -> Option<(WholeSizePx, &[u8])> {
        let node: NodeId = surface.node();
        self.code_pictures.iter().find(|picture| picture.node == node).map(|picture| (WholeSizePx::new(picture.width, picture.height), picture.rgba.as_slice()))
    }

    /// Shows a texture of page's own in `surface`, a `Surface
    /// draw=picture` of page's file: the whole texture, or one rectangle
    /// of it (`texture.slice([left, top, width, height])`). The renderer
    /// samples it where the Surface is, in the pass that draws every
    /// page. No copy, no pass of its own.
    ///
    /// Needed for a picture page draws on the GPU: a painting, a game's
    /// world drawn into a texture, thumbnails drawn into one texture in
    /// one pass. Callable anywhere: `before_draw` once or every frame, a
    /// handler, `frame`. The same texture and rectangle again cost a
    /// compare; another texture (page draws into two in turn) takes its
    /// place.
    ///
    /// `pixels`: whether page drew into the texture since the last call.
    /// Needed because gogo repaints only what changed, and cannot see into a
    /// texture. Page that draws into it again calls this again, with
    /// `Pixels::Changed`. WARNING: without that call the screen keeps the old
    /// pixels.
    ///
    /// A slice is the Surface's `window=`, written by this call over the
    /// file's: its rectangle fills the Surface by the Surface's `fit=`,
    /// and `aspect=natural` takes the rectangle's shape at the next
    /// layout. A whole texture after a slice takes that `window=` back.
    /// A Surface whose file says `aspect=natural` takes a whole texture's
    /// shape in the frame drawn with it.
    ///
    /// Page keeps a handle to the texture while it lives, so a renderer
    /// made new gets it again.
    #[cfg(feature = "gpu")]
    pub fn set_picture_texture<'a>(&mut self, surface: PictureSurface, picture: impl Into<gogo_wgpu::Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a>>, pixels: gogo_wgpu::Pixels) {
        let picture: gogo_wgpu::Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a> = picture.into();
        let node: NodeId = surface.node();
        match self.picture_textures.iter_mut().find(|shown| shown.node == node) {
            Some(shown) => {
                if shown.texture != *picture.RGBA {
                    shown.texture = picture.RGBA.clone();
                    shown.is_new = true;
                }
                if pixels == gogo_wgpu::Pixels::Changed {
                    shown.pixels = pixels;
                }
            }
            None => self.picture_textures.push(crate::pages::PictureTexture { node, key: None, texture: picture.RGBA.clone(), is_new: true, pixels }),
        }
        self.write_window(node, picture.window());
    }

    /// Writes `window` as `node`'s `window=`, or takes back the one this
    /// page wrote (`None`). A write equal to the last one does nothing.
    ///
    /// Needed so a slice is the Surface's `window=` with no allocation
    /// after a node's first: each node keeps two spans of four numbers in
    /// the page's value table and writes the free one, so the write is a
    /// new value and the layout sees it.
    #[cfg(feature = "gpu")]
    fn write_window(&mut self, node: NodeId, window: Option<[u32; 4]>) {
        let at: usize = match self.windows.iter().position(|written| written.node == node) {
            Some(at) => at,
            None if window.is_none() => return,
            None => {
                let first: u32 = self.page.values.len() as u32;
                self.page.values.extend([Value::VNum(0.0); 8]);
                self.windows.push(crate::pages::WindowWrite { node, first, span: 0, window: None });
                self.windows.len() - 1
            }
        };
        let written: &mut crate::pages::WindowWrite = &mut self.windows[at];
        if written.window == window {
            return;
        }
        written.window = window;
        let Some(window) = window else {
            self.runtime.clear_prop(node, PropKey::Window);
            return;
        };
        written.span = 1 - written.span;
        let first: u32 = written.first + 4 * written.span;
        for (i, n) in window.into_iter().enumerate() {
            self.page.values[first as usize + i] = Value::VNum(n as f32);
        }
        self.runtime.set_prop_raw(node, PropKey::Window, Value::VList(first, 4));
    }

    /// Writes the `window=` of each Surface shown a slice of a texture again.
    ///
    /// Needed once another page took this one's place, with what it kept
    /// (`refresh`): the numbers of a window were in the value table of the page
    /// before.
    #[cfg(feature = "gpu")]
    pub(crate) fn write_windows_again(&mut self) {
        for written in std::mem::take(&mut self.windows) {
            self.write_window(written.node, written.window);
        }
    }

    /// Takes the picture off `surface`, a `Surface draw=picture` of
    /// page's file: pixels (`set_picture`) or a texture
    /// (`set_picture_texture`). The Surface shows nothing from the next
    /// frame on, and keeps the size its file gives it (with
    /// `aspect=natural` it has no shape to take: 0 on the side that
    /// follows the picture). A slice's `window=` goes with it. A picture
    /// set after shows as a first one does.
    ///
    /// Needed for a picture that must not live as long as its page: a
    /// photo of tens of megabytes, let go of when the page starts to
    /// slide out. Without this call a Surface holds its picture until
    /// its page is freed.
    ///
    /// Page lets go now: the pixels' buffer is freed, the handle to the
    /// texture dropped. The renderer lets go at the next frame drawn on
    /// a GPU. A texture is freed once the page's own code holds no
    /// handle to it either.
    ///
    /// A Surface that shows no picture of the page's code: nothing
    /// happens.
    pub fn clear_picture(&mut self, surface: PictureSurface) {
        let node: NodeId = surface.node();
        let mut was_shown: bool = false;
        if let Some(at) = self.code_pictures.iter().position(|picture| picture.node == node) {
            let cleared: CodePicture = self.code_pictures.swap_remove(at);
            #[cfg(feature = "gpu")]
            self.cleared_pictures.0.extend(cleared.key);
            let _ = cleared;
            was_shown = true;
        }
        #[cfg(feature = "gpu")]
        if let Some(at) = self.picture_textures.iter().position(|picture| picture.node == node) {
            let cleared: crate::pages::PictureTexture = self.picture_textures.swap_remove(at);
            self.cleared_pictures.1.extend(cleared.key);
            self.write_window(node, None);
            was_shown = true;
        }
        if was_shown {
            self.runtime.set_picture(surface, gogo_ui::NO_IMAGE);
        }
    }

    /// Draws `node` of this page and everything inside it to a new
    /// texture, as page's last layout has them. The walk and the
    /// renderer are the screen's, so what the user sees is what the
    /// texture gets. A node that is hidden on screen is drawn too.
    ///
    /// Needed for a piece of a page kept as a picture: a text burned
    /// into a painting, at the painting's scale and not the screen's
    /// (`place.px_per_epx`).
    ///
    /// Called from `Page::before_draw`, the one call that has a
    /// `PageGpu`. A page kept off screen is drawn by
    /// `PageGpu::draw_to_texture`.
    ///
    /// WARNING: what page wrote in this same `before_draw` is not laid
    /// out yet, and is not drawn. Each call makes a texture, a pass and
    /// a submit: for a change, not for every frame.
    ///
    /// Returns a tile with colors multiplied by alpha, transparent where
    /// nothing was drawn.
    #[cfg(feature = "gpu")]
    #[inline]
    pub fn draw_to_texture(&self, gpu: &mut crate::PageGpu<'_>, node: impl NodeName, place: crate::pages::TexturePlacement) -> gogo_wgpu::Tex_Tile_Premul_Srgb_4xU8_RGBA {
        self.draw_to_texture_with_by_id(gpu.renderer, gpu.device, gpu.queue, gpu.assets, node.node(), place)
    }

    /// Format of the color target that the pass which draws the pages
    /// writes into, as `Page::before_draw` finds it.
    ///
    /// Needed by a page with a `Surface draw=gpu`: the pipeline of its
    /// own draw calls is made for this format, in `before_draw`, before
    /// `draw_surface_gpu` uses it. A window and a picture of the program
    /// (`Gpu::draw_program`) may have two formats: a page compares, and
    /// makes its pipeline again for another one.
    ///
    /// Returns `None` before page's first GPU frame.
    #[cfg(feature = "gpu")]
    pub fn target_format(&self) -> Option<wgpu::TextureFormat> {
        self.target_format
    }

    /// Format of the depth buffer of the pass which draws the pages, as
    /// `Page::before_draw` finds it. `Some` in a program with a `Surface
    /// draw=gpu, depth=true` in any of its pages.
    ///
    /// Needed by a page with a `Surface draw=gpu`, with `depth=true` or
    /// without: with `Some`, the pipeline of its own draw calls names
    /// this format in its `depth_stencil`. The GPU refuses a pipeline
    /// with no depth format in a pass that has a depth buffer.
    ///
    /// Returns `None` when the pass has no depth buffer, and before
    /// page's first GPU frame.
    #[cfg(feature = "gpu")]
    pub fn depth_format(&self) -> Option<wgpu::TextureFormat> {
        self.depth_format
    }

    /// Says what `surface`, a `Surface draw=commands` of page's file,
    /// shows is out of date: program calls page's `draw_surface` for it
    /// before the next frame is drawn.
    ///
    /// Needed because the Surface's draw commands are kept from frame
    /// to frame: a score that rose, a board after a move.
    pub fn surface_changed(&mut self, surface: CommandSurface) {
        self.runtime.surface_changed(&mut self.page, surface);
    }

    /// Writes `capture_mouse=` on `surface`, a Surface of page's file:
    /// true when play starts, false at a pause.
    ///
    /// While it is true, page is the top page and the window has the
    /// keyboard, the cursor is hidden and held in place, and everything
    /// the mouse does goes to `surface`: a move with no button down to
    /// its `on:hover=`, a move with one down and each button to its
    /// `on:pointer=`, the wheel to its `on:wheel=`. A sample's move is
    /// then in the mouse's own counts (`mouse_counts`), its `step` zero.
    ///
    /// WARNING: with no cursor the user cannot press a button of the
    /// page. Give them a key that ends it: Esc is the back request
    /// (`Page::back`).
    #[inline]
    pub fn set_capture_mouse(&mut self, surface: impl NodeName, is_captured: bool) {
        self.set_capture_mouse_by_id(surface.node(), is_captured)
    }

    /// What `set_capture_mouse` does, by the id of the node.
    fn set_capture_mouse_by_id(&mut self, surface: NodeId, is_captured: bool) {
        self.runtime.set_capture_mouse(surface, is_captured);
    }

    /// Shows or hides `node`. Hidden node takes no space and no touch.
    ///
    /// A `Pane` of a `Dock` goes with its tab, and its place with it when
    /// nothing else shows there; shown again it is where it was.
    #[inline]
    pub fn set_visible(&mut self, node: impl NodeName, is_visible: bool) {
        self.set_visible_by_id(node.node(), is_visible)
    }

    /// What `set_visible` does, by the id of the node.
    fn set_visible_by_id(&mut self, node: NodeId, is_visible: bool) {
        self.runtime.set_visible(&mut self.page, node, is_visible);
    }

    /// Writes `node`'s `visibility=`: shown, its room kept with nothing
    /// drawn (`Visibility::SpaceOnly`), or gone.
    ///
    /// Needed for the third word: `set_visible` says shown or gone. An
    /// ad row keeps its room while its banner waits.
    #[inline]
    pub fn set_visibility(&mut self, node: impl NodeName, visibility: Visibility) {
        self.set_visibility_by_id(node.node(), visibility)
    }

    /// What `set_visibility` does, by the id of the node.
    fn set_visibility_by_id(&mut self, node: NodeId, visibility: Visibility) {
        self.runtime.set_visibility(&mut self.page, node, visibility);
    }

    /// Shows or hides `node` with its `on:show` or `on:hide` anim: a
    /// hide plays first and the node goes when it ends. A node with
    /// neither anim shows or goes at once.
    ///
    /// Needed beside `set_visible`, which plays none: a dialog that
    /// fades in.
    #[inline]
    pub fn show(&mut self, node: impl NodeName, is_visible: bool) {
        self.show_by_id(node.node(), is_visible)
    }

    /// What `show` does, by the id of the node.
    fn show_by_id(&mut self, node: NodeId, is_visible: bool) {
        self.runtime.show(&mut self.page, node, is_visible);
    }

    /// Turns a Check, a Toggle, a Radio or an `OnOffSwitch` on or off, as a
    /// tap would leave it. Raises no event.
    ///
    /// Needed by a page that closes a menu after a pick: the menu is a
    /// `Popup` the file shows while its Check is `selected`.
    pub fn set_checked(&mut self, control: NodeId, is_checked: bool) {
        self.runtime.set_checked(&mut self.page, control, is_checked);
    }

    /// True while a Check, a Toggle, a Radio or an `OnOffSwitch` is on.
    pub fn is_checked(&self, control: NodeId) -> bool {
        self.runtime.has(control, gogo_ui::runtime::SELECTED)
    }

    /// Writes value of a Slider or of a control that has one.
    pub fn set_value(&mut self, control: NodeId, value: f32) {
        self.runtime.set_value(&mut self.page, control, value);
    }

    /// Hands a `repeat` its rows, one per item, in order of `items`. Row
    /// whose key stays keeps its node.
    ///
    /// Returns gogo's refusal, with its code, when an item does not fit
    /// the file's rows. Rows on screen then stay as they were.
    pub fn set_items(&mut self, repeat: impl RepeatName, items: &[Item]) -> Result<(), String> {
        self.runtime.set_items(&mut self.page, repeat, items)
    }

    /// Hands a `repeat` one item anew: the one with the same key is
    /// replaced, in its place, and its row alone is written.
    ///
    /// Needed by a page that hears of one change at a time, a file that
    /// was saved. An item that comes, goes or moves is `set_items`'.
    ///
    /// Returns whether an item has that key, or gogo's refusal when item
    /// does not fit the row.
    pub fn set_item(&mut self, repeat: impl RepeatName, item: &Item) -> Result<bool, String> {
        self.runtime.set_item(&mut self.page, repeat, item)
    }

    /// Rows of a `repeat`, in the order they show.
    pub fn rows(&self, repeat: impl RepeatName) -> Vec<NodeId> {
        self.runtime.items(&self.page, repeat)
    }

    /// The boxes that `template`, one of a Document's (`template CodeBlock`,
    /// `template Bullet`), shows in view, from the top down: a row for each
    /// block of code or bullet, whose boxes `NAMES` has by name.
    ///
    /// Needed by a page that draws in them as the time goes on
    /// (`surface_changed`).
    pub fn rows_in_view(&self, template: impl RepeatName) -> &[NodeId] {
        self.runtime.rows_in_view(&self.page, template)
    }

    /// Key of the row `node` is in. `None`: node outside a row.
    ///
    /// Needed to tell which item an event belongs to: event names a node,
    /// key names the item.
    #[inline]
    pub fn row_key(&self, node: impl NodeName) -> Option<&ItemKey> {
        self.row_key_by_id(node.node())
    }

    /// What `row_key` does, by the id of the node.
    fn row_key_by_id(&self, node: NodeId) -> Option<&ItemKey> {
        self.runtime.item_key(&self.page, node)
    }

    /// Row of `list` (a List or a Tree) that shows the item `key`.
    ///
    /// `None`: no such item, or, in a List with `row_height=`, item is
    /// out of view and has no row now. `scroll_to_key` brings it in.
    #[inline]
    pub fn row_for_key(&self, list: impl NodeName, key: &ItemKey) -> Option<NodeId> {
        self.runtime.row_for_key(&self.page, list, key)
    }

    /// Scrolls `list` (a List or a Tree) just enough to show the item
    /// `key`, in the next frame.
    ///
    /// Returns false, and scrolls nothing, when no item has the key or a
    /// closed row of its Tree folds it away.
    #[inline]
    pub fn scroll_to_key(&mut self, list: impl NodeName, key: &ItemKey) -> bool {
        self.runtime.scroll_to_key(&self.page, list, key)
    }

    /// Writes which rows of a List are selected.
    ///
    /// Returns true when selection changed, or gogo's refusal: List with
    /// `select=off` has no selection, `select=one` takes one key.
    pub fn set_selected(&mut self, list: NodeId, keys: &[ItemKey]) -> Result<bool, String> {
        self.runtime.set_selected(&self.page, list, keys)
    }

    /// Keys of the rows a List has selected.
    pub fn selected_keys(&self, list: NodeId) -> Vec<ItemKey> {
        self.runtime.selected_keys(&self.page, list)
    }

    /// Picks `tab` of `tabs`, as a tap on it would:
    /// `host.ui.pick_tab(NAMES.tabs, &Tab::Home)`. The tab is drawn over
    /// its neighbours and brought into view in the next frame. Raises no
    /// event.
    ///
    /// A tab of the `repeat` whose row is not there yet is picked when
    /// `set_items` brings its row. A hidden pane of a `Dock` shows again
    /// when it is picked.
    ///
    /// Returns true when the picked tab changed now.
    pub fn pick_tab<T: TabName>(&mut self, tabs: TabsName<T>, tab: &T) -> bool {
        self.runtime.pick_tab(&self.page, tabs, tab)
    }

    /// The picked tab of `tabs`, as the enum the build wrote for it.
    ///
    /// Needed after a `set_items` that took the picked tab's item away:
    /// the tab before it is picked then, with no event.
    ///
    /// Returns `None` for a `Tabs` with no tab.
    pub fn picked_tab<T: TabName>(&self, tabs: TabsName<T>) -> Option<T> {
        self.runtime.picked_tab(&self.page, tabs)
    }

    /// Whether `pane`, a `Pane` of a `Dock`, is hidden: by
    /// `set_visible(pane, false)`, or by `visibility=gone` on its line.
    ///
    /// Needed for a key or a button that hides a pane and shows it again:
    /// `host.ui.set_visible(NAMES.files, host.ui.is_pane_hidden(NAMES.files))`.
    ///
    /// Gotcha: a pane behind another tab is not hidden: its tab shows.
    pub fn is_pane_hidden(&self, pane: impl NodeName) -> bool {
        self.runtime.is_pane_hidden(pane)
    }

    /// Whether `pane`, a `Pane` of a `Dock`, is the one that shows in its
    /// place: its tab is the picked one, and it is not hidden.
    ///
    /// Needed for a page that makes what a pane holds when the pane first
    /// shows: twenty files open in tabs, one of them read. Right in the
    /// function that wrote the layout (`set_items`, `pick_tab`,
    /// `restore_layout`), before the frame that draws it.
    pub fn is_pane_shown(&self, pane: impl NodeName) -> bool {
        self.runtime.is_pane_shown(pane)
    }

    /// Whether the next new pane of the `repeat` that made `pane` opens
    /// where `pane` is, as a tab beside it: a new pane goes to the place
    /// the person used last.
    ///
    /// Needed by a page whose next file takes the place of one that was
    /// only looked at: with two places of tabs, each has such a file of
    /// its own.
    pub fn is_new_pane_beside(&self, pane: impl NodeName) -> bool {
        self.runtime.is_new_pane_beside(&self.page, pane)
    }

    /// Has the next new pane of a `repeat` open in the window `pane` is in,
    /// in the group of tabs used last that shows a pane whose key
    /// `is_beside` says yes to.
    ///
    /// Needed by a page with lists of files in panes: a file pressed in one
    /// opens among the files there, and the lists stay in view.
    ///
    /// Returns false when that window has no place for such a pane: give
    /// the new pane one with `move_pane_beside`.
    pub fn open_new_panes_in_window_of(&mut self, pane: impl NodeName, is_beside: impl Fn(&ItemKey) -> bool) -> bool {
        self.runtime.open_new_panes_in_window_of(&self.page, pane, is_beside)
    }

    /// Has the next new pane of a `repeat` open in the group of tabs `pane` is
    /// in, after those there.
    ///
    /// Needed where a press in `pane` opens others, as in a start page: they
    /// open beside it, and not where one was used last.
    ///
    /// Returns false for a node that is no pane of a Dock.
    pub fn open_new_panes_beside(&mut self, pane: impl NodeName) -> bool {
        self.runtime.open_new_panes_beside(&self.page, pane)
    }

    /// Has `pane`, a pane of a Dock's `repeat`, keep its width as the one
    /// beside it closes, as a pane does whose line writes a `width=`: the room
    /// goes to another (`gogo_ui::Runtime::keep_pane_width`).
    ///
    /// Needed by a page that shows another page's list of files among the files
    /// that open and close: the items of a `repeat` share one line.
    ///
    /// Gotcha: holds while its item stays, wherever the pane is dragged.
    ///
    /// Returns false for a node that is no pane of a Dock.
    pub fn keep_pane_width(&mut self, pane: impl NodeName) -> bool {
        self.runtime.keep_pane_width(pane)
    }

    /// Moves `pane`, a pane of a Dock, into a new group of tabs at the side
    /// `side` of the group `beside` is in, as the person does who drags its tab
    /// there (`gogo_ui::Runtime::move_pane_beside`).
    ///
    /// Needed by a page that opens something to be seen together with what
    /// led to it.
    ///
    /// Returns false, and moves nothing, when one of them is no pane with a
    /// tab, or both are one.
    pub fn move_pane_beside(&mut self, pane: impl NodeName, beside: impl NodeName, side: gogo_ui::Side) -> bool {
        self.runtime.move_pane_beside(&self.page, pane, beside, side)
    }

    /// Shows the line of a drop among `among`, tabs of the `Tabs` `tabs`:
    /// where what is let go at `at` of the page goes
    /// (`gogo_ui::Runtime::show_drop_line`). `None` takes the line away.
    ///
    /// Needed by a page whose strip takes the tabs of a window held over it
    /// (`Page::window_held_here`): the person sees where they land.
    ///
    /// Returns the place among `among` the line is at. `None` with no line:
    /// no `at`, no tab, or a page not laid out yet.
    pub fn show_drop_line(&mut self, tabs: impl NodeName, among: &[NodeId], at: Option<gogo_ui::PointEpx>) -> Option<usize> {
        let rects: &[RectEpx] = self.kept.rects();
        if rects.is_empty() {
            return None;
        }
        self.runtime.show_drop_line(&self.page, rects, tabs.node(), among, at)
    }

    /// Puts `panes`, panes of the Dock that just heard
    /// `on:pane_from_outside=`, where the person let go of the panes from
    /// outside: the first one there, each next one a tab behind it
    /// (`gogo_ui::Runtime::land_panes_from_outside`). Called in that
    /// handler, after `set_items` made the panes.
    ///
    /// Returns false, with nothing moved, outside that handler, and when
    /// none of `panes` is a pane of that Dock.
    pub fn land_panes_from_outside(&mut self, panes: &[NodeId]) -> bool {
        self.runtime.land_panes_from_outside(&self.page, panes)
    }

    /// Moves `pane`, a pane of a Dock, into a pane window of its own, `size`
    /// large: a window of the program shows it from the next frame on, and
    /// the pane stays a pane of this page
    /// (`gogo_ui::Runtime::move_pane_to_window`). The window that closes
    /// gives the pane back to its Dock.
    ///
    /// Needed for a command that sends a pane to another monitor: a pointer
    /// that drags its tab out of the Dock does the same.
    ///
    /// Returns `None`, with nothing moved, for a node that is no pane with
    /// a tab in a Dock, for the one pane of a pane window, and for a pane
    /// of a Dock whose line does not say `can_drag_pane_to_new_window=true`.
    pub fn move_pane_to_window(&mut self, pane: impl NodeName, size: gogo_ui::SizeEpx) -> Option<gogo_ui::dock::PaneWindowId> {
        self.runtime.move_pane_to_window(&self.page, pane, size)
    }

    /// Moves `pane`, a `Pane` of a `Dock`, to the group of tabs `beside` is
    /// in, as its last tab, from another group or from a window of its own.
    /// The pane that shows there goes on showing.
    ///
    /// Needed for a button on a pane's tab that puts back that pane alone: the
    /// close button of a pane's window puts back all it shows.
    ///
    /// Returns false, with nothing moved, for a pane that is in that group
    /// already.
    pub fn move_pane_to_tabs_of(&mut self, pane: impl NodeName, beside: impl NodeName) -> bool {
        self.runtime.move_pane_to_tabs_of(&self.page, pane, beside)
    }

    /// The strip with the tab of `pane`, a pane of a Dock
    /// (`gogo_ui::Runtime::strip_of_pane`, which says when to ask again).
    ///
    /// Needed by a page that lays a box of its own over the end of a strip.
    ///
    /// Returns `None` for a node that is no pane, and before the frame that
    /// first shows it.
    pub fn strip_of_pane(&self, pane: impl NodeName) -> Option<NodeId> {
        self.runtime.strip_of_pane(&self.page, pane)
    }

    /// Keys of the rows of a Tree that are open, in the order they
    /// opened. A key whose row is not among the rows now is kept: its
    /// row is open when it comes back.
    ///
    /// Needed to save which folders are open
    /// (`host.ui.opened_keys(NAMES.files).to_vec()`), and to hand them
    /// back with `set_opened_keys` at the next start.
    pub fn opened_keys(&self, tree: impl NodeName) -> &[ItemKey] {
        self.runtime.opened_keys(tree)
    }

    /// Whether the row of `tree` with key `key` is open.
    pub fn is_opened(&self, tree: impl NodeName, key: &ItemKey) -> bool {
        self.runtime.is_opened(tree, key)
    }

    /// Opens (`on`) or closes the row of `tree` with key `key`. Raises
    /// no event: `on:open=` is a tap's and a key's.
    ///
    /// A key with no row yet is kept, and its row is open when
    /// `set_items` brings it.
    ///
    /// Returns true when anything changed.
    pub fn set_opened(&mut self, tree: impl NodeName, key: &ItemKey, on: bool) -> bool {
        self.runtime.set_opened(&self.page, tree, key, on)
    }

    /// Selects all text of the `Input` or the `Document` of this page that has
    /// the keyboard (`Host::focus` gives it).
    ///
    /// Needed by a field that opens with old words in it, as a search does: the
    /// next key typed takes their place.
    ///
    /// Returns false when neither has the keyboard.
    pub fn select_all(&mut self) -> bool {
        self.input.select_all(&self.page, &mut self.runtime)
    }

    /// Selects the letters `letters` of the `Input` of this page that has the
    /// keyboard, caret after the last one (`Host::focus` gives it).
    ///
    /// Needed by a field that opens with a name in it: a file's is typed over,
    /// and its ending stays.
    ///
    /// Returns false when no `Input` has the keyboard.
    pub fn select_letters(&mut self, letters: std::ops::Range<usize>) -> bool {
        self.input.select_letters(&self.page, &mut self.runtime, letters)
    }

    /// Opens the `Menu` written in `node`, a button, under it, or over it
    /// where the page ends. Another press on the button closes it.
    ///
    /// Needed by a button that has more to it than one press: its
    /// `on:activate=` opens the list. Fill the Menu's items first: its own
    /// `on:open=` is not raised.
    ///
    /// Returns false when no Menu is written in `node`.
    pub fn open_menu(&mut self, node: impl NodeName) -> bool {
        self.runtime.open_menu(&self.page, node)
    }

    /// Closes the `Menu` that is open on this page, if one is.
    ///
    /// Needed by code whose news make what the Menu is about go away: the
    /// file of the row was deleted.
    pub fn close_menu(&mut self) {
        self.runtime.close_menu();
    }

    /// Makes `keys` the open rows of `tree`, and closes every other
    /// row. Raises no event.
    ///
    /// Needed to put a tree back as it was saved, in one call, before
    /// or after its rows are handed.
    pub fn set_opened_keys(&mut self, tree: impl NodeName, keys: &[ItemKey]) {
        self.runtime.set_opened_keys(&self.page, tree, keys);
    }

    /// Writes how far content of a Scroll or List has moved: `x` left,
    /// `y` up. gogo holds the far end on next frame.
    ///
    /// Not for a Document that got a new text in the same frame:
    /// `Runtime::set_place_at_top` goes there.
    pub fn set_scroll(&mut self, scroll: NodeId, offset: PointEpx) {
        self.runtime.set_scroll(scroll, offset);
    }

    /// How far content of a Scroll or List has moved: `x` left, `y` up.
    pub fn scroll_of(&self, scroll: NodeId) -> PointEpx {
        self.runtime.scroll_of(scroll)
    }

    /// How far content of a Scroll, a List or a Document can move, in the
    /// page's last layout: `x` left, `y` up. Zero when all of it shows.
    ///
    /// Needed to tell a chat at its end, which follows what is written, from
    /// one the person scrolled back in (`scroll_of` is less than this).
    pub fn scroll_range(&self, scroll: NodeId) -> PointEpx {
        self.kept.scroll_range(&self.page, scroll)
    }

    /// First row of `list` (a List or a Tree) in view, in the page's last
    /// layout: where the list is scrolled to, as a place among its items.
    ///
    /// Needed to save that place, or to keep it while the items change:
    /// `scroll_of` is a distance, and shows other rows once a row above
    /// came, went or grew.
    ///
    /// After `set_row_at_top` it is the place asked for, until the next
    /// frame has scrolled there.
    ///
    /// Returns `None` when no row is in view, and while page was never
    /// laid out.
    pub fn row_at_top(&self, list: impl NodeName) -> Option<RowAtTop> {
        self.runtime.row_at_top(&self.page, list, &self.layout()?.rects)
    }

    /// As `Runtime::place_at_top`: the place in the text of the Document
    /// `node` that shows at the top of its view. `Runtime::set_place_at_top`
    /// scrolls back there.
    pub fn place_at_top(&self, node: impl NodeName) -> Option<gogo_ui::SourceByte> {
        self.runtime.place_at_top(&self.page, node)
    }

    /// Scrolls `list` in the next frame to where it was when `row_at_top`
    /// said `at`. Hand it its items first.
    ///
    /// Gotcha: a list that a finger or a glide moves stays with it.
    ///
    /// Returns false, and scrolls nothing, when the list shows no row
    /// with that key now.
    pub fn set_row_at_top(&mut self, list: impl NodeName, at: &RowAtTop) -> bool {
        self.runtime.set_row_at_top(&self.page, list, at)
    }

    /// What the person changed of the page's layout: each pane they sized
    /// with a `Splitter`, by its name. Save it with what the program keeps
    /// between runs: `SavedLayout` is written by `serde`, in any format.
    ///
    /// Empty while they changed nothing. A pane with no name in the file is
    /// left out, and the build warns of it.
    pub fn save_layout(&self) -> SavedLayout {
        self.runtime.save_layout(&self.page)
    }

    /// Puts the page's layout back to `saved`, a value of `save_layout`;
    /// what it does not name goes back to what the file says.
    ///
    /// Call it in `Page::loaded`: the page is then laid out once, as the
    /// person left it.
    ///
    /// A pane the file has no more is left out. A size the window has no
    /// room for shows as large as it fits, and is still saved as it was.
    pub fn restore_layout(&mut self, saved: &SavedLayout) {
        self.runtime.restore_layout(&self.page, saved);
    }

    /// Puts the page's layout back to what its file says: a "reset layout"
    /// command.
    pub fn reset_layout(&mut self) {
        self.runtime.reset_layout(&self.page);
    }

    /// Page's last layout: where each node sat (`Layout::rect`).
    ///
    /// Needed outside `Page::after_layout`, which gets the layout of
    /// its frame handed in: a handler that turns a place in a node into
    /// a place on the screen, a test that checks a layout by numbers.
    /// In `Page::frame` this is the layout of the frame before.
    ///
    /// Returns `None` while page was never laid out: in `loaded`,
    /// `show`, its first `frame`, and in a call another page or
    /// program's state makes before page's first frame.
    pub fn layout(&self) -> Option<Layout<'_>> {
        self.kept.is_laid_out().then(|| self.layout_of_last_frame())
    }

    /// Layout that borrows nothing of page, for the call that gets it
    /// with page's host (`Page::after_layout`).
    ///
    /// WARNING: only for a page that is laid out. Rectangle read from
    /// the layout of a page that never was stops program.
    pub(crate) fn layout_of_last_frame<'a>(&self) -> Layout<'a> {
        Layout { rects: self.kept.share_rects(), of: PhantomData }
    }

    /// Where `node` sat at page's last layout.
    ///
    /// WARNING: only for a page that is laid out (`kept.is_laid_out`):
    /// stops program for one that never was.
    pub(crate) fn rect_at_last_layout(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    /// Page of last frame as text: one line per node that shows, with
    /// kind, name and rectangle, children indented under their parent.
    ///
    /// Needed so a layout is checked by numbers ("list is 260 wide, left
    /// of the text") where a picture has to be judged by eye.
    ///
    /// Returns empty text before first frame. A line reads
    /// `Label title x=16 y=12 w=228 h=28`.
    pub fn outline(&self) -> String {
        let mut out: String = String::new();
        if !self.kept.is_laid_out() {
            return out;
        }
        let look: &Resolved = self.kept.look();
        let count: usize = self.page.nodes.len();
        let mut children: Vec<Vec<NodeId>> = vec![Vec::new(); count];
        let mut roots: Vec<NodeId> = Vec::new();
        for i in 0..count {
            let node: NodeId = NodeId::from_index(i);
            if look.gone(&self.page, node) {
                continue;
            }
            match look.placed_parent(&self.page, node) {
                parent if parent == NO_NODE => roots.push(node),
                parent => children[parent.index()].push(node),
            }
        }
        // Each (node, depth) still to print; last one is printed next.
        let mut todo: Vec<(NodeId, usize)> = roots.into_iter().rev().map(|n| (n, 0)).collect();
        while let Some((node, depth)) = todo.pop() {
            let n = &self.page.nodes[node.index()];
            let r: RectEpx = self.rect_at_last_layout(node);
            let name: &str = if n.name == NO_STR { "-" } else { self.page.str(n.name) };
            let _ = writeln!(out, "{:indent$}{} {} x={} y={} w={} h={}", "", n.kind.word(), name, r.x.round(), r.y.round(), r.w.round(), r.h.round(), indent = depth * 2);
            todo.extend(children[node.index()].iter().rev().map(|c| (*c, depth + 1)));
        }
        out
    }

    /// Mouse wheel turned by `notches` at `at`. Positive count: turn
    /// away from user.
    ///
    /// Needed because gogo pans a `Scroll`, a `List` and a `Document` by
    /// touch only, and on a PC a list that does not follow the wheel reads
    /// as broken.
    ///
    /// `Slider` or `Toggle` under mouse takes the wheel first, as gogo's
    /// `Input::wheel` has it. Otherwise what scrolls there moves
    /// (`scroll_by_wheel`).
    ///
    /// Returns events of a control that took the wheel: none when a
    /// `Scroll`, a `List` or a `Document` moved, or when mouse is over a
    /// node that takes input and has nothing to turn. `None`: page has
    /// nothing for the wheel there, and nothing moved.
    pub fn wheel(&mut self, at: PointEpx, notches: f32, mods: Mods) -> Option<EventList> {
        self.turn(at, notches, mods).or_else(|| (notches != 0.0 && self.takes_press_at(at)).then(EventList::new))
    }

    /// As `wheel`, but `None` too where the mouse is over a node that has
    /// nothing to turn: around a page in a box, another may scroll.
    pub(crate) fn turn(&mut self, at: PointEpx, notches: f32, mods: Mods) -> Option<EventList> {
        if !self.kept.is_laid_out() || notches == 0.0 {
            return None;
        }
        let on_page: PointEpx = self.to_page(at);
        let events: EventList = self.input.wheel(&self.page, &mut self.runtime, self.kept.frame(), on_page, notches, mods);
        (!events.is_empty() || self.scroll_by_wheel(at, notches, mods)).then_some(events)
    }

    /// Whether a press at `at` would be this page's: so is a turn of the wheel
    /// there.
    pub(crate) fn takes_press_at(&self, at: PointEpx) -> bool {
        self.kept.is_laid_out() && self.hit(at).is_some()
    }

    /// What the mouse's middle button does as it goes down at `at`: it drags
    /// the nearest `Scroll allow=both`, or `Document` whose lines do not fold,
    /// with more than it shows, as a hand moves a map. Not over a box that takes every button
    /// (`mouse_buttons=any`), nor over a tab, which it closes.
    pub(crate) fn middle_button_at(&self, at: PointEpx) -> MiddleButton {
        if !self.kept.is_laid_out() {
            return MiddleButton::PassesOn;
        }
        let look: &Resolved = self.kept.look();
        let mut node: NodeId = self.hit_by_wheel(at).unwrap_or(NO_NODE);
        while node != NO_NODE {
            let kind: Kind = self.page.nodes[node.index()].kind;
            if kind == Kind::Tab || gogo_ui::takes_every_button(&self.page, look, node) {
                return MiddleButton::IsTaken;
            }
            if kind.is_scroller() && gogo_ui::layout::scroll_axes_of(&self.page, look, node) == (true, true) {
                let range: PointEpx = self.kept.scroll_range(&self.page, node);
                if range.x > Epx::ZERO || range.y > Epx::ZERO {
                    return MiddleButton::Drags(node);
                }
            }
            node = look.placed_parent(&self.page, node);
        }
        MiddleButton::PassesOn
    }

    /// What the lists and `Scroll`s that `node` is in leave of it: what is
    /// outside is scrolled out of view. `None`: they cut nothing off.
    ///
    /// Of no size when it is out of view whole.
    pub(crate) fn clip_of(&self, node: NodeId) -> Option<RectEpx> {
        match gogo_ui::drawn_box(&self.page, self.kept.frame(), node) {
            Some(shown) => shown.clip,
            None => Some(RectEpx::new(0.0, 0.0, 0.0, 0.0)),
        }
    }

    /// Moves what the scroller `node` shows by `by`, as a drag does.
    pub(crate) fn drag_scroll(&mut self, node: NodeId, by: PointEpx) {
        let (offset, range): (PointEpx, PointEpx) = (self.runtime.scroll_of(node), self.kept.scroll_range(&self.page, node));
        self.runtime.set_scroll(node, PointEpx { x: (offset.x - by.x).clamp(Epx::ZERO, range.x), y: (offset.y - by.y).clamp(Epx::ZERO, range.y) });
    }

    /// Hands the program that shows in the box at `at` what the person did there:
    /// `did` with the place in the box.
    ///
    /// Returns false when no program shows there.
    pub(crate) fn tell_guest_at(&self, at: PointEpx, did: impl FnOnce(PointEpx) -> ForGuest) -> bool {
        if !self.kept.is_laid_out() {
            return false;
        }
        let node: Option<NodeId> = self.hit_by_wheel(at);
        let (Some(input), Some(node)) = (self.guest_inputs.of(node), node) else { return false };
        input.push(did(self.to_page(at) - self.kept.rects()[node.index()].origin()));
        true
    }

    /// The program in the box that has the keyboard, and the box.
    pub(crate) fn guest_with_keyboard(&self) -> Option<(&GuestInput, NodeId)> {
        let node: NodeId = self.input.focused()?;
        Some((self.guest_inputs.of(Some(node))?, node))
    }

    /// The person zooms with the mouse at `at`: the box there with an `on:zoom=`
    /// line hears it (`gogo_ui::Input::zoom`).
    ///
    /// Returns its events; `None` where no box of the page zooms.
    pub fn zoom(&mut self, at: PointEpx, by: ZoomBy) -> Option<EventList> {
        if !self.kept.is_laid_out() || self.screen.is_some_and(|screen| !screen.contains(at)) {
            return None;
        }
        if let ZoomBy::Factor(factor) = by
            && self.tell_guest_at(at, |at| ForGuest::Pinch { at, factor })
        {
            return Some(EventList::new());
        }
        let on_page: PointEpx = self.to_page(at);
        let events: EventList = self.input.zoom(&self.page, &mut self.runtime, self.kept.frame(), on_page, by);
        (!events.is_empty()).then_some(events)
    }

    /// The wheel while a `Menu` or the list of a `DropDown` is open on this
    /// page: the list under `at` scrolls, and nothing beside it does.
    pub fn wheel_in_menu(&mut self, at: PointEpx, notches: f32) {
        if self.kept.is_laid_out() && gogo_ui::Input::is_over_menu(&self.page, &self.runtime, self.kept.frame(), self.to_page(at)) {
            self.scroll_by_wheel(at, notches, Mods::NONE);
        }
    }

    /// Scrolls what is under `at`, a point of the window, by `notches` of the
    /// wheel, and steps no control there: the nearest `Scroll`, `List`,
    /// `Tree`, `Tabs` or `Document` with more than it shows moves along the
    /// way it pans, up or down, and sideways for a strip (a `List` or a `Tabs`
    /// laid as a row, a `Scroll allow=horizontal`). A box that pans both ways (a
    /// `Document` whose lines do not fold too) moves sideways with `mods.shift`. An `Input` of many lines with more
    /// words than it shows moves them.
    ///
    /// Needed apart from `wheel` by a page that lies over another and takes
    /// its mouse (a tool that points at boxes): the wheel still scrolls the
    /// page under it.
    ///
    /// Finds its box as a finger does: a box that takes no input (an empty
    /// `Layers` over the whole page) is passed over. A list with nothing to
    /// scroll leaves the turn to the one around it; one at its end keeps it.
    /// gogo holds the far end on next frame.
    ///
    /// Returns whether one was there to scroll.
    pub fn scroll_by_wheel(&mut self, at: PointEpx, notches: f32, mods: Mods) -> bool {
        // A strip (a `List` or a `Tabs` laid as a row, a `Scroll
        // allow=horizontal`) pans sideways under a plain turn; a box that pans
        // both ways does with Shift held.
        self.scroll_under(at, notches, |pans_sideways, pans_down| Some(pans_sideways && (!pans_down || mods.shift)))
    }

    /// Scrolls what is under `at`, a point of the window, sideways by `notches`:
    /// two fingers that go left or right on a touchpad, a wheel that tilts. Above
    /// 0 what is at the left comes into view. A box that pans up and down only
    /// is passed over.
    ///
    /// Needed apart from `scroll_by_wheel`: a hand on a touchpad goes a little
    /// sideways as it scrolls down, and a list stays still under that.
    ///
    /// Returns whether one was there to scroll.
    pub fn scroll_sideways(&mut self, at: PointEpx, notches: f32) -> bool {
        self.tell_guest_at(at, |at| ForGuest::WheelSideways { at, notches }) || self.scroll_under(at, notches, |pans_sideways, _| pans_sideways.then_some(true))
    }

    /// Scrolls the nearest box under `at` that has more than it shows.
    /// `goes_sideways`: whether one that pans sideways and one that pans down
    /// (each true or false) is to go sideways; `None` passes over it.
    fn scroll_under(&mut self, at: PointEpx, notches: f32, goes_sideways: impl Fn(bool, bool) -> Option<bool>) -> bool {
        if !self.kept.is_laid_out() {
            return false;
        }
        let Some(mut node) = self.hit_by_wheel(at) else { return false };
        let look: &Resolved = self.kept.look();
        while node != NO_NODE {
            // An `Input` of many lines with more words than it shows.
            if self.page.nodes[node.index()].kind == gogo_ui::Kind::Input && goes_sideways(false, true) == Some(false) && self.runtime.scroll_input(&mut self.page, node, -notches * WHEEL_NOTCH_EPX) {
                return true;
            }
            let (pans_sideways, pans_down): (bool, bool) = gogo_ui::layout::scroll_axes_of(&self.page, look, node);
            if self.page.nodes[node.index()].kind.is_scroller()
                && let Some(is_sideways) = goes_sideways(pans_sideways, pans_down)
            {
                let offset: PointEpx = self.runtime.scroll_of(node);
                let range: PointEpx = self.kept.scroll_range(&self.page, node);
                if if is_sideways { range.x } else { range.y } > Epx::ZERO {
                    let step: Epx = notches * WHEEL_NOTCH_EPX;
                    let to: PointEpx = if is_sideways { PointEpx { x: (offset.x - step).max(Epx::ZERO), y: offset.y } } else { PointEpx { x: offset.x, y: (offset.y - step).max(Epx::ZERO) } };
                    self.runtime.set_scroll(node, to);
                    return true;
                }
            }
            node = look.placed_parent(&self.page, node);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page_with_a_picture_surface() -> (PageUi, PictureSurface) {
        let compiled = gogo_ui::compile("View root { Surface made draw=picture, width=40, height=40 }", &|_| None);
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:?}", compiled.diags);
        let ui: PageUi = PageUi::new(compiled.page);
        let surface: PictureSurface = PictureSurface::find(&ui.page, "made").expect("a Surface draw=picture");
        (ui, surface)
    }

    /// Page takes picture's bytes over with no copy, and hands back
    /// buffer of the picture before: page that fills it for its next
    /// picture allocates nothing.
    #[test]
    fn a_page_takes_a_pictures_bytes_over_and_hands_back_the_buffer_before() {
        let (mut ui, node) = page_with_a_picture_surface();
        let first: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];
        let first_memory: *const u8 = first.as_ptr();
        assert!(ui.set_picture(node, WholeSizePx::new(2, 1), first).is_empty(), "node's first picture replaces none");
        assert_eq!(ui.code_pictures[0].rgba.as_ptr(), first_memory, "page holds caller's own buffer: no copy");
        ui.code_pictures[0].is_size_new = false;
        ui.code_pictures[0].is_uploaded = true;
        let second: Vec<u8> = vec![9, 9, 9, 9, 8, 8, 8, 8];
        let second_memory: *const u8 = second.as_ptr();
        let handed_back: Vec<u8> = ui.set_picture(node, WholeSizePx::new(1, 2), second);
        assert_eq!(handed_back.as_ptr(), first_memory, "first picture's buffer comes back");
        assert_eq!(ui.code_pictures.len(), 1, "one picture per node");
        let picture: &CodePicture = &ui.code_pictures[0];
        assert_eq!(picture.rgba.as_ptr(), second_memory, "page holds the second buffer: no copy");
        assert_eq!((picture.width, picture.height, &picture.rgba[..]), (1, 2, &[9, 9, 9, 9, 8, 8, 8, 8][..]));
        assert!(picture.is_size_new && !picture.is_uploaded, "to place and to upload again");
    }

    /// A picture taken off its Surface is gone from the page; taking
    /// one off a Surface that shows none does nothing.
    #[test]
    fn a_cleared_picture_is_gone_from_its_page() {
        let (mut ui, node) = page_with_a_picture_surface();
        ui.clear_picture(node);
        assert!(ui.code_pictures.is_empty(), "nothing to take off");
        ui.set_picture(node, WholeSizePx::new(2, 1), vec![1, 2, 3, 4, 5, 6, 7, 8]);
        ui.clear_picture(node);
        assert!(ui.code_pictures.is_empty(), "page holds the pixels no more");
        ui.set_picture(node, WholeSizePx::new(1, 1), vec![9, 9, 9, 9]);
        assert_eq!(ui.code_pictures.len(), 1, "a picture set after is the Surface's picture");
        assert!(ui.code_pictures[0].is_size_new && !ui.code_pictures[0].is_uploaded, "to place and to upload, as a first one");
    }

    /// Bytes that do not make `width` x `height` pixels stop program with
    /// the counts, where the call is: a picture drawn skewed says nothing.
    #[test]
    #[should_panic(expected = "set_picture: 2 x 2 pixels are 16 bytes")]
    fn a_picture_with_the_wrong_count_of_bytes_is_refused() {
        let (mut ui, node) = page_with_a_picture_surface();
        ui.set_picture(node, WholeSizePx::new(2, 2), vec![0; 12]);
    }
}
