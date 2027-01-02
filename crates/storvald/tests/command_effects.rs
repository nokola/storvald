//! The small effects that play beside a command that runs
//! (`src/command_effects.rs`), drawn one by one.

use std::path::Path;
use std::time::{Duration, Instant};

use storvald::AppState;
use storvald::command_effects::{EFFECTS, HEIGHT, PICTURE_TIME, ShownEffect, WIDTH};
use storvald::ui::home_page::NAMES as HOME;
use turbodot::gogo::{ClipText, Color_Straight_Srgb_4xU8_RGBA, CommandSurface, Draw, NO_KEY, NodeName, RectEpx, StrId, SurfaceAsk, SurfaceCommands, TextAlign};
use turbodot::prelude::{Epx, PageUi};
use turbodot::{Gpu, Program};

use crate::home::{run, shown};

const COLOR: [u8; 3] = [0xD9, 0x77, 0x57];

/// The box of one effect, with its left and its top edge at 0.
const BOX: RectEpx = RectEpx::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32);

/// Starts the drawing of a Surface of Home anew, for a box of `width` x `height`.
fn write<'a>(ui: &'a mut PageUi, surface: CommandSurface, width: f32, height: f32) -> SurfaceCommands<'a> {
    ui.page.write_surface(SurfaceAsk { surface, width: Epx(width), height: Epx(height), zoom: 1.0 })
}

/// What a person sees of `draw`: its box and how solid it is. `None` for a
/// command that shows nothing itself.
fn seen(draw: &Draw) -> Option<(RectEpx, u8)> {
    match draw {
        Draw::Quad { rect, color, border_color, .. } | Draw::QuadCorners { rect, color, border_color, .. } | Draw::Circle { rect, color, border_color, .. } => Some((*rect, color.0[3].max(border_color.0[3]))),
        Draw::Line { rect, color, .. } | Draw::Arc { rect, color, .. } => Some((*rect, color.0[3])),
        // Its box is twice as large as the letter.
        Draw::Text { rect, color, .. } => Some((RectEpx { x: rect.x + rect.w * 0.35, y: rect.y + rect.h * 0.3, w: rect.w * 0.3, h: rect.h * 0.4 }, color.0[3])),
        _ => None,
    }
}

/// Each effect, in each of its pictures for as long as it can show: it draws, in
/// its box for the most part, and never so much that a frame is late. A text it
/// writes takes the place of one of its picture before.
///
/// Red when an effect stops the program at one moment of its run, leaves its box
/// empty for seconds, or fills the page with texts.
#[test]
fn each_effect_draws_in_its_box_for_all_of_its_run() {
    let mut program: Program<AppState> = shown();
    run(&mut program, 0.1);
    let ui: &mut PageUi = program.ui_mut();
    let began: Instant = Instant::now();
    for (at, effect) in (0..EFFECTS.len()).map(|at| (at, ShownEffect::of_place(at, began))) {
        let name: &str = effect.title;
        let (mut empty, mut empty_in_a_row, mut inside, mut all): (u32, u32, usize, usize) = (0, 0, 0, 0);
        for picture in 0..900 {
            let mut out: SurfaceCommands<'_> = write(ui, HOME.stars, BOX.w.0, BOX.h.0);
            effect.draw(began + PICTURE_TIME * picture, COLOR, &mut out);
            let draws: &[Draw] = ui.page.surface_commands(HOME.stars);
            assert!(draws.len() <= 220, "{name}: {} draws in picture {picture}", draws.len());
            let boxes: Vec<RectEpx> = draws.iter().filter_map(seen).filter(|(_, alpha)| *alpha > 20).map(|(rect, _)| rect).collect();
            assert!(boxes.iter().all(|rect| [rect.x, rect.y, rect.w, rect.h].iter().all(|length| length.0.is_finite() && length.0.abs() < 200.0)), "{name}: picture {picture}");
            let in_box: usize = boxes.iter().filter(|rect| rect.x < BOX.right() && rect.right() > BOX.x && rect.y < BOX.bottom() && rect.bottom() > BOX.y).count();
            (inside, all) = (inside + in_box, all + boxes.len());
            empty_in_a_row = if in_box == 0 { empty_in_a_row + 1 } else { 0 };
            empty = empty.max(empty_in_a_row);
        }
        assert!(PICTURE_TIME * empty < Duration::from_millis(900), "{name} (number {at}) shows nothing for {empty} pictures");
        assert!(inside * 10 > all * 7, "{name} (number {at}): {inside} of {all} signs are in its box");
    }
    assert!(ui.page.strings.len() < 2000, "{} texts", ui.page.strings.len());
}

/// Every effect at eight moments of its run, with its title, on two pictures.
#[test]
#[ignore = "needs a GPU, and a person to look at target/pictures/command_effects_*.png"]
fn the_effects_are_drawn() {
    /// How far apart the moments are, and the first one after the start.
    const APART_SEC: f32 = 0.72;
    const ROWS: usize = 16;
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let mut program: Program<AppState> = shown();
    run(&mut program, 0.1);
    let places: Vec<usize> = (0..EFFECTS.len()).collect();
    for (number, places) in places.chunks(ROWS).enumerate() {
        let size: RectEpx = program.ui().layout().expect("laid out").rect(HOME.stars);
        let began: Instant = Instant::now();
        let mut out: SurfaceCommands<'_> = write(program.ui_mut(), HOME.stars, size.w.0, size.h.0);
        let font: StrId = out.text("res://assets/Roboto Regular.ttf");
        for (row, at) in places.iter().enumerate() {
            let effect: ShownEffect = ShownEffect::of_place(*at, began);
            let title: StrId = out.text(&format!("{at} {}", effect.title));
            let y: f32 = 6.0 + row as f32 * 36.0;
            let white: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xE3, 0xE6, 0xEC, 255]);
            out.draw(Draw::Text { rect: RectEpx::new(8.0, y, 200.0, 28.0), text: title, key: NO_KEY, font_size: Epx(14.0), color: white, halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font, clip: ClipText::NoClip });
            for moment in 0..8 {
                // A clip around each, which the move below finds it by.
                out.draw(Draw::ClipPush(BOX));
                effect.draw(began + Duration::from_secs_f32(0.3 + APART_SEC * moment as f32), COLOR, &mut out);
                out.draw(Draw::ClipPop);
            }
        }
        // Each effect draws at the top left: its commands are moved to its place.
        let ui: &mut PageUi = program.ui_mut();
        let (mut moved, mut depth, mut cell): (Vec<Draw>, usize, usize) = (Vec::new(), 0, 0);
        let back: Draw = Draw::Quad { rect: RectEpx::new(0.0, 0.0, size.w.0, size.h.0), color: Color_Straight_Srgb_4xU8_RGBA([0x16, 0x19, 0x1D, 255]), corner: Epx::ZERO, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT };
        moved.push(back);
        for draw in ui.page.surface_commands(HOME.stars) {
            if matches!(draw, Draw::ClipPush(_)) {
                depth += 1;
            }
            let (x, y): (f32, f32) = if depth == 0 { (0.0, 0.0) } else { (220.0 + (cell % 8) as f32 * 84.0, 6.0 + (cell / 8) as f32 * 36.0) };
            moved.push(draw.posed(Epx(x), Epx(y), 1.0));
            if matches!(draw, Draw::ClipPop) {
                depth -= 1;
                cell += usize::from(depth == 0);
            }
        }
        let mut out: SurfaceCommands<'_> = write(ui, HOME.stars, size.w.0, size.h.0);
        moved.into_iter().for_each(|draw| out.draw(draw));
        for hidden in [HOME.menu.node(), HOME.recent.node()] {
            ui.set_visible(hidden, false);
        }
        let picture = gpu.draw_program(&mut program).expect("Home is drawn");
        let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
        picture.save_png(&Path::new(pictures).join(format!("command_effects_{}.png", number + 1))).expect("the picture is saved");
    }
}
