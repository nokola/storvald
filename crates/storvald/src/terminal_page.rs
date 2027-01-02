//! A terminal, as its pane of a project's page shows it. Picture:
//! `ui/terminal_page.gogo`; the letters and the program are `terminal`'s.
//!
//! Copy and paste are as in Windows Terminal: Ctrl+C copies what is
//! selected, and stops the program when nothing is; Ctrl+V pastes; the right
//! button does one or the other. Shift has the mouse select where a program
//! hears it itself. Ctrl and a click open a link.

use std::sync::Arc;

use turbodot::gogo::{Buttons, Color_Straight_Srgb_4xU8_RGBA, HoverPhase, Key, Mods, Phase, PointEpx, PointerSample, RectEpx, SizeEpx, SurfaceCommands};
use turbodot::prelude::*;

use crate::AppState;
use crate::find_key::{FindKey, find_in_all_files};
use crate::go_to_page::is_go_to_key;
use crate::project_page::ProjectPage;
use crate::terminal::{Run, Terminal};
use crate::terminal_keys::MouseAct;
use crate::ui::terminal_page::{Handler, NAMES, PAGE, Theme};
use crate::zoom_parts;

/// Beside the scroll thumb, how much still counts as a press on it.
const THUMB_MARGIN: Epx = Epx(6.0);

/// What a press that is held does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Select,
    /// The program hears it: this button (`MouseAct`).
    Told(u8),
    /// It drags the scroll thumb, held this far under its top.
    Thumb(Epx),
}

/// The page of a terminal.
pub struct TerminalPage {
    terminal: Arc<Terminal>,
    press: Option<Press>,
    /// How many presses in a row there were, when the last came, and on which
    /// letter.
    presses: (u32, f64, (usize, usize)),
    /// The letter the mouse was over last.
    letter: (usize, usize),
    has_keyboard: bool,
    /// The color behind selected letters: that of a picked row in Storvald's
    /// pages, in the accent the person picked.
    selected: Color_Straight_Srgb_4xU8_RGBA,
    zoom: PageZoom,
    /// It takes the keyboard once it is laid out.
    is_keyboard_due: bool,
}

impl TerminalPage {
    /// The page of `terminal`. `is_keyboard_due`: the person opened it, and
    /// types next.
    pub fn new(terminal: Arc<Terminal>, is_keyboard_due: bool) -> TerminalPage {
        TerminalPage { terminal, press: None, presses: (0, 0.0, (0, 0)), letter: (0, 0), has_keyboard: false, selected: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, zoom: PageZoom::new(zoom_parts::TERMINAL), is_keyboard_due }
    }

    /// Takes the keyboard: the terminal's pane was picked.
    pub fn take_keyboard(&mut self, host: &mut Host<AppState>) {
        host.focus(NAMES.grid);
    }

    /// The Surface's size; nothing before the first layout.
    fn size(host: &Host<AppState>) -> SizeEpx {
        host.ui.layout().map_or(SizeEpx::ZERO, |layout| {
            let rect: RectEpx = layout.rect(NAMES.grid);
            SizeEpx { w: rect.w, h: rect.h }
        })
    }

    /// `$pick` of `ui/look.gogo` as it shows over `$back`: solid, as the
    /// backgrounds of letters are.
    fn picked_color(host: &Host<AppState>) -> Color_Straight_Srgb_4xU8_RGBA {
        let color = |name: Theme| host.ui.runtime.theme_color(&host.ui.page, name).expect("`look.gogo` has the color");
        let ([red, green, blue, alpha], back): ([u8; 4], [u8; 4]) = (color(Theme::Pick).0, color(Theme::Back).0);
        let over = |color: u8, back: u8| ((u32::from(color) * u32::from(alpha) + u32::from(back) * (255 - u32::from(alpha)) + 127) / 255) as u8;
        Color_Straight_Srgb_4xU8_RGBA([over(red, back[0]), over(green, back[1]), over(blue, back[2]), 255])
    }

    /// Puts what is selected on the clipboard, and selects nothing after.
    /// Returns false when nothing is selected.
    fn copy(&self, host: &mut Host<AppState>) -> bool {
        let Some(text) = self.terminal.selected() else { return false };
        host.platform.copy_text(&text);
        self.terminal.select_nothing();
        true
    }

    /// What the mouse's press does, from its landing to its lift.
    fn pressed(&mut self, host: &mut Host<AppState>, phase: Phase, sample: &PointerSample) {
        let (at, mods): (PointEpx, Mods) = (sample.at, sample.mods);
        let size: SizeEpx = TerminalPage::size(host);
        match (phase, self.press) {
            (Phase::Down, _) => self.press = self.begin(host, sample, size),
            (Phase::Move, Some(Press::Select)) => self.terminal.select_to(at),
            (Phase::Move, Some(Press::Thumb(held))) => self.terminal.drag_thumb(at.y - held, size),
            // Once for each letter it comes to.
            (Phase::Move, Some(Press::Told(button))) => {
                let letter: (usize, usize) = self.terminal.letter_at(at);
                if std::mem::replace(&mut self.letter, letter) != letter {
                    self.terminal.mouse(MouseAct::Drag(button), at, mods);
                }
            }
            (Phase::Up | Phase::Cancel, Some(press)) => {
                self.press = None;
                if let Press::Told(button) = press {
                    self.terminal.mouse(MouseAct::Up(button), at, mods);
                }
            }
            _ => {}
        }
        host.ui.surface_changed(NAMES.grid);
    }

    /// A button went down. Returns what its press does while it is held.
    fn begin(&mut self, host: &mut Host<AppState>, sample: &PointerSample, size: SizeEpx) -> Option<Press> {
        let (at, mods): (PointEpx, Mods) = (sample.at, sample.mods);
        let button: u8 = if sample.buttons.has(Buttons::PRIMARY) { 0 } else if sample.buttons.has(Buttons::MIDDLE) { 1 } else { 2 };
        if let Some(thumb) = self.terminal.thumb(size).filter(|thumb| button == 0 && at.x >= thumb.x - THUMB_MARGIN) {
            let is_on_it: bool = at.y >= thumb.y && at.y < thumb.y + thumb.h;
            let held: Epx = if is_on_it { at.y - thumb.y } else { thumb.h / 2.0 };
            self.terminal.drag_thumb(at.y - held, size);
            return Some(Press::Thumb(held));
        }
        if button == 0 && mods.ctrl && let Some(address) = self.terminal.link_at(at).filter(|address| turbodot::is_web_or_mail(address)) {
            host.platform.open_url(&address);
            return None;
        }
        self.letter = self.terminal.letter_at(at);
        if self.terminal.hears_the_mouse() && !mods.shift {
            self.terminal.mouse(MouseAct::Down(button), at, mods);
            return Some(Press::Told(button));
        }
        match button {
            0 => {
                let (count, last, letter): (u32, f64, (usize, usize)) = self.presses;
                // Two in a row select a word, three a line.
                let is_in_a_row: bool = sample.time - last < host.device.double_click_time().as_secs_f64() && letter == self.letter;
                self.presses = (if is_in_a_row { count % 3 + 1 } else { 1 }, sample.time, self.letter);
                self.terminal.select_from(at, self.presses.0);
                Some(Press::Select)
            }
            2 => {
                if !self.copy(host) {
                    host.platform.paste_text();
                }
                None
            }
            _ => None,
        }
    }

    /// A key, every one the person presses here.
    fn typed(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) {
        let letter: Option<char> = if let Key::Char(letter) = key { Some(letter.to_ascii_lowercase()) } else { None };
        let is_ctrl: bool = mods.ctrl && !mods.alt;
        match (key, letter) {
            // With Shift it copies alone: it never stops a program.
            (_, Some('c')) if is_ctrl && (self.copy(host) || mods.shift) => {}
            (_, Some('v')) if is_ctrl => host.platform.paste_text(),
            // Storvald's everywhere: it goes to a file of any open project.
            _ if is_go_to_key(key, mods) => _ = host.with_parent_page(|project: &mut ProjectPage, host| project.open_go_to(host)),
            // A shell needs no Ctrl+F; an editor turns a page with it.
            _ if FindKey::of(key, mods) == Some(FindKey::Here) && !self.terminal.does_program_fill_screen() => {
                host.with_parent_page(|project: &mut ProjectPage, host| project.find_from_pane(host));
            }
            _ if FindKey::of(key, mods) == Some(FindKey::InAllFiles) => {
                let words: String = self.terminal.selected().filter(|words| !words.contains('\n')).unwrap_or_default();
                find_in_all_files(host, &words);
            }
            (Key::Insert, _) if mods.shift => host.platform.paste_text(),
            (Key::PageUp | Key::PageDown, _) if mods.shift && self.terminal.scroll_a_view(key == Key::PageUp) => {}
            _ => self.terminal.key(key, mods),
        }
        host.ui.surface_changed(NAMES.grid);
    }
}

impl Page<AppState> for TerminalPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn show(&mut self, host: &mut Host<AppState>) {
        self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.terminal]);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.terminal]);
        let has_keyboard: bool = host.ui.input.focused() == Some(NAMES.grid.node());
        let is_changed: bool = std::mem::replace(&mut self.has_keyboard, has_keyboard) != has_keyboard;
        if is_changed {
            self.terminal.tell_focus(has_keyboard);
        }
        let is_resized: bool = self.terminal.follow_pane();
        let selected: Color_Straight_Srgb_4xU8_RGBA = TerminalPage::picked_color(host);
        let is_recolored: bool = std::mem::replace(&mut self.selected, selected) != selected;
        if !self.terminal.take_news() && !is_changed && !is_resized && !is_recolored {
            return;
        }
        host.ui.surface_changed(NAMES.grid);
        if let Some(text) = self.terminal.take_copied() {
            host.platform.copy_text(&text);
        }
        if let Run::Ended(why) = self.terminal.run() && !why.is_empty() {
            host.ui.set_text(NAMES.ended, &format!("The program has ended: {why}"));
            host.ui.set_visible(NAMES.ended, true);
        }
    }

    /// The program gets each size its pane has, one after the other, and the
    /// last one a moment after the pane has it.
    fn needs_frames(&self, _app: &AppState) -> bool {
        self.terminal.is_behind_its_pane()
    }

    /// Fits the letters into the pane. The program starts at the first call with
    /// room for them.
    ///
    /// Gotcha: behind another tab the pane has no room, and its program keeps the
    /// size it had. Told of one with no room, a shell folds its prompt, and the
    /// cursor stands a line under it once the pane shows again.
    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_keyboard_due) {
            self.take_keyboard(host);
        }
        let size: SizeEpx = TerminalPage::size(host);
        if size.w <= Epx::ZERO || size.h <= Epx::ZERO {
            return;
        }
        let Some(programs) = host.app.programs.clone() else { return };
        let px_per_epx: PxPerEpx = host.device.screen().px_per_epx;
        let zoom: f32 = host.ui.runtime.resolved().zoom_of(NAMES.terminal);
        if self.terminal.fit(&programs, &host.waker(), size, px_per_epx, zoom) {
            host.ui.surface_changed(NAMES.grid);
        }
    }

    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands<'_>) {
        self.terminal.draw(self.has_keyboard, self.selected, out);
    }

    fn text_pasted(&mut self, host: &mut Host<AppState>, text: Option<String>) {
        self.terminal.paste(text.as_deref());
        host.ui.surface_changed(NAMES.grid);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match (event.handler, event.kind) {
            (Handler::GridPressed, EventKind::Pointer(phase, sample)) => self.pressed(host, phase, &sample),
            (Handler::GridHovered, EventKind::Hover(HoverPhase::Over, sample)) => {
                let letter: (usize, usize) = self.terminal.letter_at(sample.at);
                if std::mem::replace(&mut self.letter, letter) != letter {
                    self.terminal.mouse(MouseAct::Move, sample.at, sample.mods);
                }
            }
            (Handler::GridWheel, EventKind::Wheel { at, notches, mods }) => {
                self.terminal.wheel(at, notches, mods);
                host.ui.surface_changed(NAMES.grid);
            }
            (Handler::TerminalZoomed, heard) => host.app.take_zoom(zoom_parts::TERMINAL, heard),
            (Handler::GridKey, EventKind::Key { key, mods }) => self.typed(host, key, mods),
            _ => {}
        }
    }
}
