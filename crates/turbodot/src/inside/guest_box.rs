//! `GuestBox`: another program in a box of a page.

use std::process::Command;

use gogo_ui::draw::area_px_box;
use gogo_ui::{Epx, EventKind, HoverPhase, Phase, PictureSurface, PointEpx, PointPx, PointerSample, PxPerEpx, RectEpx, RectPx, SizeEpx, WholeSizePx, prop};
use gogo_wgpu::{Pixels, Tex_Image_Straight_Srgb_4xU8_RGBA};

use super::guest::{Guest, GuestEnd, GuestPicture};
use crate::guest_input::{ForGuest, GuestInput};
use crate::pages::PageUi;
use crate::{Host, PageGpu, Waker};

/// A `Surface draw=picture` of a page that shows another program (`Guest`) and
/// hands it what the user does over it.
///
/// The page's file:
///
/// ```text
/// Surface app draw=picture, width=fill, height=fill, interactive=true, mouse_buttons=any,
///     on:pointer=App, on:hover=App, on:wheel=App, on:key=App
/// ```
///
/// The page's code, with `app: GuestBox` made by `GuestBox::new(NAMES.app)`:
///
/// ```text
/// fn show(&mut self, host: &mut Host<AppState>) {
///     let started = self.app.start(Command::new("notes.exe"), host.waker());
/// }
/// fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
///     match event.handler { Handler::App => self.app.handle(event.kind) }
/// }
/// fn before_draw(&mut self, host: &mut Host<AppState>, gpu: &mut PageGpu) {
///     self.app.before_draw(host, gpu);
/// }
/// ```
///
/// The guest is as large as the Surface, pixel for pixel, or of a size of its
/// own (`set_guest_size`). It has the keyboard after a press on it, and shows
/// its own cursor. What the page draws over the Surface is over the guest.
///
/// It also gets, with nothing written for it, the letters an input method
/// composes, a turn of the wheel sideways, two fingers that zoom, and files that
/// are dropped on it.
pub struct GuestBox {
    surface: PictureSurface,
    guest: Option<Guest>,
    /// The guest's size when it is not the Surface's.
    guest_size: Option<(WholeSizePx, PxPerEpx)>,
    /// How large the Surface was in the last frame, and the guest in it.
    box_size: SizeEpx,
    guest_size_px: WholeSizePx,
    has_keyboard: bool,
    holds_mouse: bool,
    /// What the program (`Program`) has for the guest that is no event.
    input: GuestInput,
}

impl GuestBox {
    /// A box with no program in it yet.
    pub fn new(surface: PictureSurface) -> GuestBox {
        GuestBox { surface, guest: None, guest_size: None, box_size: SizeEpx::ZERO, guest_size_px: WholeSizePx::new(1, 1), has_keyboard: false, holds_mouse: false, input: GuestInput::default() }
    }

    /// Starts `command` in the box, and ends the program that was in it. That
    /// one's last picture stays until the new one has drawn. `waker`:
    /// `host.waker()`.
    ///
    /// Returns why it could not be started.
    pub fn start(&mut self, command: Command, waker: Waker) -> Result<(), String> {
        self.guest = None;
        // The new one hears of both again.
        self.has_keyboard = false;
        self.holds_mouse = false;
        let mut guest: Guest = Guest::start(command, waker)?;
        guest.set_focused(false);
        self.guest = Some(guest);
        Ok(())
    }

    /// Ends the program in the box and shows nothing. `ui`: the page's
    /// (`host.ui`).
    ///
    /// Returns what tells when it is gone. `None`: there was none.
    pub fn stop(&mut self, ui: &mut PageUi) -> Option<GuestEnd> {
        let end: Option<GuestEnd> = self.guest.take().map(Guest::end);
        ui.clear_picture(self.surface);
        ui.guest_inputs.set(self.surface.node(), None);
        ui.set_capture_mouse(self.surface, false);
        ui.input.set_surface_cursor(self.surface, gogo_ui::MouseCursor::Arrow);
        end
    }

    /// `stop`, for a box whose page is gone.
    pub fn end(self) -> Option<GuestEnd> {
        self.guest.map(Guest::end)
    }

    /// The program in the box: where it is, what it wrote, `close`, `detach`.
    pub fn guest(&self) -> Option<&Guest> {
        self.guest.as_ref()
    }

    pub fn guest_mut(&mut self) -> Option<&mut Guest> {
        self.guest.as_mut()
    }

    /// Has the guest be `size` device pixels large, `px_per_epx` of them an
    /// epx, whatever the Surface's size: a phone's screen in an editor. It is
    /// shown as large as fits, in the middle. `None`: as large as the Surface.
    pub fn set_guest_size(&mut self, size: Option<(WholeSizePx, PxPerEpx)>) {
        self.guest_size = size;
    }

    /// Where `at`, a place in the Surface, is in the guest's window. With
    /// `rect_in_box`, for what a page draws over the guest: a line around a part
    /// of it.
    pub fn place_in_guest(&self, at: PointEpx) -> PointPx {
        place_in_guest(at, self.box_size, self.guest_size_px)
    }

    /// Where `part` of the guest's window is in the Surface.
    pub fn rect_in_box(&self, part: &RectPx) -> RectEpx {
        place_in_box(part, self.box_size, self.guest_size_px)
    }

    /// Hands the guest an event of the Surface. Call it from `Page::handle` for
    /// each one the page's file wires.
    pub fn handle(&mut self, kind: EventKind) {
        // First what came before it: the letters a key ends.
        self.hand_over_input();
        let Some(guest) = self.guest.as_mut() else { return };
        let to_guest = |at: PointEpx| place_in_guest(at, self.box_size, self.guest_size_px);
        match kind {
            EventKind::Pointer(..) | EventKind::Hover(HoverPhase::Over, _) if self.holds_mouse => {
                let (EventKind::Pointer(_, sample) | EventKind::Hover(_, sample)) = kind else { return };
                guest.held_mouse_moved(sample.mouse_counts, sample.buttons, sample.mods);
            }
            EventKind::Pointer(phase, sample) => guest.pointer(phase, &sample, to_guest(sample.at)),
            EventKind::Hover(HoverPhase::Over, sample) => guest.pointer(Phase::Move, &PointerSample { buttons: gogo_ui::Buttons::NONE, ..sample }, to_guest(sample.at)),
            EventKind::Hover(HoverPhase::Left, _) => guest.mouse_left(),
            EventKind::Wheel { at, notches, mods } => guest.wheel(to_guest(at), notches, mods),
            EventKind::Key { key, mods } => guest.key(key, mods),
            _ => {}
        }
    }

    /// Hands the guest what the person did that is no event of the page.
    fn hand_over_input(&mut self) {
        let Some(guest) = self.guest.as_mut() else { return };
        let to_guest = |at: PointEpx| place_in_guest(at, self.box_size, self.guest_size_px);
        for did in self.input.take() {
            match did {
                ForGuest::Composing(text) => guest.compose(&text),
                ForGuest::Composed(text) => guest.text(&text),
                ForGuest::WheelSideways { at, notches } => guest.wheel_sideways(to_guest(at), notches),
                ForGuest::Pinch { at, factor } => guest.pinch(to_guest(at), factor),
                ForGuest::Files { files, at } => guest.give_files(&files, at.map(to_guest)),
            }
        }
    }

    /// Shows the guest's newest picture, and tells it of its size and the
    /// keyboard. Call it from `Page::before_draw`.
    pub fn before_draw<A>(&mut self, host: &mut Host<'_, A>, gpu: &mut PageGpu<'_>) {
        self.hand_over_input();
        let Some(guest) = self.guest.as_mut() else { return };
        let Some(place) = host.ui.layout().map(|layout| layout.rect(self.surface)) else { return };
        let px_per_epx: PxPerEpx = host.device.screen().px_per_epx;
        let box_px: WholeSizePx = size_on_screen(&place, px_per_epx);
        // A box folded away keeps its guest as it was.
        if place.w > Epx::ZERO && place.h > Epx::ZERO {
            let (size, px_per_epx): (WholeSizePx, PxPerEpx) = self.guest_size.unwrap_or((box_px, px_per_epx));
            guest.resize(size, px_per_epx);
            self.box_size = SizeEpx { w: place.w, h: place.h };
            self.guest_size_px = size;
        }
        let pixels: Pixels = if guest.update(gpu.device, gpu.queue) { Pixels::Changed } else { Pixels::Same };

        let ui: &mut PageUi = &mut *host.ui;
        let has_keyboard: bool = ui.input.focused() == Some(self.surface.node()) && host.device.is_window_focused();
        if std::mem::replace(&mut self.has_keyboard, has_keyboard) != has_keyboard {
            guest.set_focused(has_keyboard);
        }
        ui.input.set_surface_cursor(self.surface, guest.cursor());
        self.input.set_caret(guest.caret().map(|caret| place_in_box(&caret, self.box_size, self.guest_size_px)));
        ui.guest_inputs.set(self.surface.node(), Some(self.input.clone()));
        let holds_mouse: bool = guest.wants_mouse_held() && guest.is_running();
        if std::mem::replace(&mut self.holds_mouse, holds_mouse) != holds_mouse {
            ui.set_capture_mouse(self.surface, holds_mouse);
        }
        if let Some(picture) = guest.picture() {
            show(ui, self.surface, &picture, pixels, self.guest_size.is_none().then_some(box_px));
        }
    }
}

/// Shows `picture` in `surface`: pixel for pixel from its top left corner in a
/// Surface of `box_px` pixels, or whole and as large as fits (`None`).
///
/// Needed pixel for pixel also while the picture is not of the box's size yet:
/// a box dragged larger shows more of it, and not the same stretched.
fn show(ui: &mut PageUi, surface: PictureSurface, picture: &GuestPicture<'_>, pixels: Pixels, box_px: Option<WholeSizePx>) {
    let shown: WholeSizePx = box_px.map_or(picture.size, |box_px| WholeSizePx::new(box_px.w.min(picture.texture.width()), box_px.h.min(picture.texture.height())));
    let (fit, sampling): (prop::Fit, prop::Sampling) = if box_px.is_some() { (prop::Fit::Distort, prop::Sampling::Pixel) } else { (prop::Fit::Contain, prop::Sampling::Smooth) };
    ui.runtime.set_prop(surface, prop::FIT, fit);
    ui.runtime.set_prop(surface, prop::SAMPLING, sampling);
    ui.set_picture_texture(surface, Tex_Image_Straight_Srgb_4xU8_RGBA::new(picture.texture).slice([0, 0, shown.w, shown.h]), pixels);
}

/// How many whole pixels a picture at `place` covers on the screen.
fn size_on_screen(place: &RectEpx, px_per_epx: PxPerEpx) -> WholeSizePx {
    let [_, _, width, height]: [f32; 4] = area_px_box(place, px_per_epx.0);
    WholeSizePx::new(width as u32, height as u32).at_least_one()
}

/// How a guest of `guest` pixels is shown in the middle of a box of `box_size`,
/// as large as fits: the epx one of its pixels takes, and where its top left
/// corner is.
fn shown_at(box_size: SizeEpx, guest: WholeSizePx) -> (f32, PointEpx) {
    let (width, height): (f32, f32) = (guest.w as f32, guest.h as f32);
    let epx_per_px: f32 = (box_size.w.0 / width).min(box_size.h.0 / height);
    (epx_per_px, PointEpx::new((box_size.w.0 - width * epx_per_px) / 2.0, (box_size.h.0 - height * epx_per_px) / 2.0))
}

/// Where `at`, a place in the box, is on the guest (`shown_at`).
fn place_in_guest(at: PointEpx, box_size: SizeEpx, guest: WholeSizePx) -> PointPx {
    let (epx_per_px, corner): (f32, PointEpx) = shown_at(box_size, guest);
    if epx_per_px <= 0.0 {
        return PointPx::ZERO;
    }
    PointPx::new((at.x.0 - corner.x.0) / epx_per_px, (at.y.0 - corner.y.0) / epx_per_px)
}

/// Where `part` of the guest is in the box (`shown_at`).
fn place_in_box(part: &RectPx, box_size: SizeEpx, guest: WholeSizePx) -> RectEpx {
    let (epx_per_px, corner): (f32, PointEpx) = shown_at(box_size, guest);
    RectEpx { x: corner.x + Epx(part.x.0 * epx_per_px), y: corner.y + Epx(part.y.0 * epx_per_px), w: Epx(part.w.0 * epx_per_px), h: Epx(part.h.0 * epx_per_px) }
}

#[cfg(test)]
mod tests {
    use gogo_ui::Px;

    use super::*;

    /// A guest of the box's own size, at 1.5 pixels an epx: a place is its
    /// pixels. A phone's screen in a wide box is in the middle of it.
    #[test]
    fn a_place_in_the_box_is_found_on_the_guest() {
        let full: PointPx = place_in_guest(PointEpx::new(100.0, 40.0), SizeEpx::new(400.0, 200.0), WholeSizePx::new(600, 300));
        assert_eq!(full, PointPx::new(150.0, 60.0));
        let box_size: SizeEpx = SizeEpx::new(400.0, 200.0);
        let phone: WholeSizePx = WholeSizePx::new(200, 400);
        assert_eq!(place_in_guest(PointEpx::new(200.0, 100.0), box_size, phone), PointPx::new(100.0, 200.0), "the middle");
        assert_eq!(place_in_guest(PointEpx::new(150.0, 0.0), box_size, phone), PointPx::new(0.0, 0.0), "its top left corner");
        let caret: RectPx = RectPx { x: Px(100.0), y: Px(200.0), w: Px(2.0), h: Px(20.0) };
        assert_eq!(place_in_box(&caret, box_size, phone), RectEpx { x: Epx(200.0), y: Epx(100.0), w: Epx(1.0), h: Epx(10.0) }, "the middle, and half as large");
    }
}
