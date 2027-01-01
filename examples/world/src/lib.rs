//! A 3D world under a page's nodes, on TurboDot: a page whose own GPU
//! calls draw a spinning cube in a `Surface draw=gpu, depth=true`, with a
//! label and buttons over it.
//!
//! - `world_page`: the cube. A drag turns it, the wheel moves the
//!   camera, "Look around" captures the mouse.
//! - `pause_page`: overlay page. Esc opens it while the mouse is
//!   captured, and the mouse is free while it is on top.
//!
//! One `Surface` that says `depth=true` gives every frame of the program
//! a depth buffer. A program with none never makes one.
//!
//! Run it with `cargo run --example world`.

mod pause_page;
mod world_page;

turbodot::built_pages!();

use turbodot::{Program, StartOptions};
use world_page::WorldPage;
use turbodot::gogo::SizeEpx;

/// Cube's tip toward the camera when the program starts.
const START_TILT_RAD: f32 = 0.5;

/// Program-wide state. The page reaches it as `host.app`.
pub struct AppState {
    /// How far the cube is turned about its upright axis.
    pub spin_rad: f32,
    /// How far the cube is tipped toward the camera.
    pub tilt_rad: f32,
    /// True while the cube turns by itself.
    pub is_spinning: bool,
    /// Camera's distance from the cube's center.
    pub camera_distance: f32,
    /// True from "Look around" to "Stop looking": the world's Surface
    /// says `capture_mouse=true`.
    pub is_looking: bool,
    /// True while a button of the mouse is down on the world.
    pub is_mouse_down: bool,
}

/// Program's state has no calls of its own: its pages do all the work.
impl turbodot::App for AppState {}

impl Default for AppState {
    fn default() -> AppState {
        AppState { spin_rad: 0.0, tilt_rad: START_TILT_RAD, is_spinning: true, camera_distance: world_page::START_CAMERA_DISTANCE, is_looking: false, is_mouse_down: false }
    }
}

/// Opens window on the world page, stays until window is closed. Debug
/// build: the page follows its `.gogo` file.
///
/// Needed so `src/main.rs` and `examples/world.rs` open one and the same
/// program.
///
/// Returns why page or window could not show.
pub fn run_in_window() -> Result<(), String> {
    let mut program: Program<AppState> = Program::new(&ui::BUILT, AppState::default(), WorldPage::default())?;
    program.follow_page_files();
    turbodot::start(StartOptions::window("World", SizeEpx::new(960.0, 640.0)), program)
}

#[cfg(test)]
mod tests {
    use turbodot::Program;
    use turbodot::gogo::RectEpx;
    use turbodot::prelude::*;

    use super::*;
    use crate::pause_page::PausePage;
    use crate::ui::world_page::NAMES;
    use crate::world_page::{CAMERA_STEP_PER_NOTCH, FACE_COLORS, SPIN_RAD_PER_SEC, START_CAMERA_DISTANCE, TURN_RAD_PER_MOVE};

    const PAUSE: crate::ui::pause_page::Names = crate::ui::pause_page::NAMES;

    /// Size tests lay the page out for, in epx. One device pixel per epx.
    const SIZE_EPX: SizeEpx = SizeEpx::new(640.0, 300.0);
    /// The page's `background=`.
    const BACK: [u8; 4] = [0x10, 0x12, 0x18, 0xFF];
    /// The button's `background=`.
    const BUTTON: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];
    /// Color of the face toward the camera when the cube is not turned.
    const NEAR_FACE: [u8; 4] = FACE_COLORS[0];
    /// Color of the face away from the camera when the cube is not turned.
    const FAR_FACE: [u8; 4] = FACE_COLORS[5];

    /// Program whose cube stands still, not turned and not tipped, after
    /// its first frame: its near face is square to the camera.
    fn started_still() -> Program<AppState> {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState { tilt_rad: 0.0, is_spinning: false, ..AppState::default() }, WorldPage::default()).expect("the page can be shown");
        program.frame(SIZE_EPX, 0.0);
        program
    }

    /// The build knows that a Surface of the program says `depth=true`,
    /// and the program has a depth format by it.
    #[test]
    fn the_build_says_the_program_has_a_depth_surface() {
        assert!(crate::ui::HAS_DEPTH_SURFACE);
        assert!(crate::ui::BUILT.has_depth_surface);
        let program: Program<AppState> = started_still();
        assert_eq!(program.depth_format(), Some(turbodot::DEPTH_FORMAT));
    }

    /// What the cube's page says about it (`ui::world_page::SurfaceChanges`)
    /// decides what a window repaints: the cube in a frame that turned it,
    /// nothing in one that did not. A cube that was out of sight is painted
    /// anew, whatever the page says: the window's picture may be older.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn only_a_frame_that_turned_the_cube_repaints_it() {
        use gogo_wgpu::{ChangedParts, FrameCells, Parts, UiRenderer};
        let nothing: ChangedParts = ChangedParts::Parts(Parts::default());
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, turbodot::wgpu::TextureFormat::Rgba8Unorm, Some(turbodot::DEPTH_FORMAT));
        let mut program: Program<AppState> = started_still();
        let mut next_frame = |program: &mut Program<AppState>| -> FrameCells {
            program.frame(SIZE_EPX, 0.0);
            program.gpu_draw(&mut renderer, &gpu);
            let px_per_epx: PxPerEpx = program.px_per_epx();
            renderer.prepare_pages(&gpu.device, &gpu.queue, &*program, px_per_epx, (program.size() * px_per_epx).to_whole(), &mut program.assets().text.borrow_mut(), None);
            program.ask_surface_changes(&mut renderer);
            let mut cells = FrameCells::default();
            renderer.fill_frame_cells(&mut cells);
            cells
        };
        let first: FrameCells = next_frame(&mut program);
        let same: FrameCells = next_frame(&mut program);
        assert_eq!(same.changed_since(&first), nothing);
        program.app_mut().spin_rad += 0.1;
        let turned: FrameCells = next_frame(&mut program);
        assert_ne!(turned.changed_since(&same), nothing);
        assert_eq!(next_frame(&mut program).changed_since(&turned), nothing);

        program.ui_mut().set_visible(NAMES.world, false);
        next_frame(&mut program);
        program.ui_mut().set_visible(NAMES.world, true);
        let back: FrameCells = next_frame(&mut program);
        assert_ne!(back.changed_since(&turned), nothing, "it was out of sight for a frame");
        assert_eq!(next_frame(&mut program).changed_since(&back), nothing);
    }

    /// The cube turns while it spins and the page asks for frames; the
    /// button stops it, and then the page asks for none.
    #[test]
    fn the_button_stops_the_cube() {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), WorldPage::default()).expect("the page can be shown");
        assert!(program.frame(SIZE_EPX, 0.5), "a spinning cube needs the next frame");
        assert!((program.app().spin_rad - SPIN_RAD_PER_SEC * 0.5).abs() < 1e-6);
        assert_eq!(program.ui().text_of(NAMES.spin), Some("Stop"));
        program.tap(NAMES.spin, 1.0);
        assert!(!program.app().is_spinning);
        assert_eq!(program.ui().text_of(NAMES.spin), Some("Spin"));
        let spin_rad: f32 = program.app().spin_rad;
        // The tap's own look may still play; the cube does not turn.
        program.frame(SIZE_EPX, 0.5);
        program.frame(SIZE_EPX, 0.5);
        assert_eq!(program.app().spin_rad, spin_rad);
    }

    /// The cube's near face hides its far face, though the far face is
    /// drawn last: the page's draw calls are tested against the depth
    /// buffer. The page's nodes draw over the world, and the world draws
    /// over the page's background.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_cube_s_near_face_hides_its_far_face() {
        let mut program: Program<AppState> = started_still();
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        // Twice: the second picture's renderer and pipeline are new ones.
        for round in 0..2 {
            let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the page is drawn");
            assert_eq!((picture.width, picture.height), (640, 300));
            // Both faces are in front of this pixel: the near one from
            // 60 to 240 down the picture, the far one from 90 to 210.
            assert_eq!(picture.at(320, 180), NEAR_FACE, "the near face shows where the far face was drawn after it, picture {round}");
            assert_ne!(NEAR_FACE, FAR_FACE);
            // Beside the near face (it ends 90 pixels from the middle).
            assert_eq!(picture.at(60, 150), BACK, "the page's background shows beside the cube: the world clears nothing");
            // The button is over the near face.
            let button: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.spin);
            let middle_y: u32 = (button.y + button.h / 2.0).0 as u32;
            assert_eq!(picture.at(button.x.0 as u32 + 4, middle_y), BUTTON, "the button is drawn over the world, however near the cube is");
            assert_eq!(picture.at(button.x.0 as u32 - 4, middle_y), NEAR_FACE, "and the cube shows between it and the button beside it");
        }
    }

    /// The cube turned a quarter shows its left face to the camera: the
    /// page writes where the cube is each frame.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_turned_cube_shows_another_face() {
        let mut program: Program<AppState> = started_still();
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        program.app_mut().spin_rad = std::f32::consts::FRAC_PI_2;
        program.frame(SIZE_EPX, 0.016);
        let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the page is drawn");
        assert_eq!(picture.at(320, 180), FACE_COLORS[2], "the left face came round to the camera");
    }

    /// One frame, a sixtieth of a second after the last.
    fn frame(program: &mut Program<AppState>) {
        program.frame(SIZE_EPX, 1.0 / 60.0);
    }

    /// Frames until no page is on its way in or out any more.
    fn let_the_pages_arrive(program: &mut Program<AppState>) {
        for _ in 0..120 {
            frame(program);
            if !program.is_page_arriving_or_leaving() {
                return;
            }
        }
        panic!("a page is still on its way after two seconds");
    }

    /// A place on the world beside the buttons, in epx.
    const ON_THE_WORLD: PointEpx = PointEpx::new(100.0, 200.0);

    /// Program whose cube stands still, with the mouse captured: "Look
    /// around" was tapped and a frame went by.
    fn started_looking() -> Program<AppState> {
        let mut program: Program<AppState> = started_still();
        assert!(!program.is_mouse_captured());
        program.tap(NAMES.look, 1.0);
        assert!(program.app().is_looking);
        assert!(!program.is_mouse_captured(), "the mouse is captured from the next frame on");
        frame(&mut program);
        assert!(program.is_mouse_captured());
        program
    }

    /// "Look around" captures the mouse for the world: every move the
    /// mouse reports turns the cube, in the mouse's own counts, and a
    /// move of the cursor does nothing. A free mouse that passes over the
    /// world turns nothing.
    #[test]
    fn looking_captures_the_mouse_and_its_moves_turn_the_cube() {
        let mut program: Program<AppState> = started_still();
        assert!(program.mouse_moved(ON_THE_WORLD, 0.5, Mods::NONE));
        assert!(program.mouse_moved(PointEpx { x: ON_THE_WORLD.x + Epx(30.0), y: ON_THE_WORLD.y }, 0.6, Mods::NONE));
        assert_eq!((program.app().spin_rad, program.app().tilt_rad), (0.0, 0.0), "a free mouse over the world turns nothing");
        assert!(!program.captured_mouse_moved(40.0, 0.0, 0.7, Mods::NONE), "no Surface has the mouse yet");

        let mut program: Program<AppState> = started_looking();
        assert!(program.ui().is_shown() && program.ui().layout().expect("laid out").rect(NAMES.hint).h > Epx(0.0), "the hint names the key that pauses");
        assert!(program.captured_mouse_moved(40.0, -20.0, 2.0, Mods::NONE));
        assert!(program.captured_mouse_moved(10.0, 0.0, 2.01, Mods::NONE));
        assert!((program.app().spin_rad - 50.0 * TURN_RAD_PER_MOVE).abs() < 1e-6, "each move turned the cube: {}", program.app().spin_rad);
        assert!((program.app().tilt_rad + 20.0 * TURN_RAD_PER_MOVE).abs() < 1e-6);
        let spin_rad: f32 = program.app().spin_rad;
        // Two moves of the cursor over the world, as a host that still
        // hands them on would: a captured mouse has no place.
        assert!(program.mouse_moved(ON_THE_WORLD, 2.1, Mods::NONE));
        assert!(program.mouse_moved(PointEpx { x: ON_THE_WORLD.x + Epx(30.0), y: ON_THE_WORLD.y }, 2.2, Mods::NONE));
        assert_eq!(program.app().spin_rad, spin_rad, "the cursor's moves turn nothing while the mouse is captured");
    }

    /// With a free mouse, a drag on the world turns the cube by its move
    /// in epx, and the wheel over the world moves the camera. Captured,
    /// the buttons and the wheel reach the world wherever the cursor was.
    #[test]
    fn a_drag_turns_the_cube_and_the_wheel_moves_the_camera() {
        let mut program: Program<AppState> = started_still();
        let dragged: PointEpx = PointEpx { x: ON_THE_WORLD.x + Epx(20.0), y: ON_THE_WORLD.y };
        assert!(program.mouse_button(Buttons::PRIMARY, true, ON_THE_WORLD, 1.0, Mods::NONE));
        assert!(program.app().is_mouse_down);
        assert!(program.mouse_moved(dragged, 1.1, Mods::NONE));
        assert!((program.app().spin_rad - 20.0 * TURN_RAD_PER_MOVE).abs() < 1e-6);
        assert!(program.mouse_button(Buttons::PRIMARY, false, dragged, 1.2, Mods::NONE));
        assert!(!program.app().is_mouse_down);
        assert!(program.wheel(ON_THE_WORLD, 2.0, Mods::NONE));
        assert_eq!(program.app().camera_distance, START_CAMERA_DISTANCE - 2.0 * CAMERA_STEP_PER_NOTCH);

        // Captured while the cursor was on the "Look around" button: a
        // button of the mouse and the wheel go to the world all the same.
        let mut program: Program<AppState> = started_looking();
        let look: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.look);
        assert!(program.mouse_button(Buttons::PRIMARY, true, PointEpx { x: look.x + Epx(5.0), y: look.y + Epx(5.0) }, 3.0, Mods::NONE));
        assert!(program.app().is_mouse_down && program.app().is_looking, "the press went to the world, not to the button under the cursor");
        assert!(program.captured_mouse_moved(8.0, 0.0, 3.1, Mods::NONE));
        assert!((program.app().spin_rad - 8.0 * TURN_RAD_PER_MOVE).abs() < 1e-6, "a drag of a captured mouse");
        assert!(program.mouse_button(Buttons::PRIMARY, false, PointEpx { x: look.x + Epx(5.0), y: look.y + Epx(5.0) }, 3.2, Mods::NONE));
        assert!(!program.app().is_mouse_down);
        assert!(program.wheel(PointEpx { x: look.x + Epx(5.0), y: look.y + Epx(5.0) }, -1.0, Mods::NONE));
        assert_eq!(program.app().camera_distance, START_CAMERA_DISTANCE + CAMERA_STEP_PER_NOTCH);
    }

    /// Esc while the mouse is captured opens the pause page. The mouse is
    /// free while that page is on top, though the world still says
    /// `capture_mouse=true`, and the world has it again when the page
    /// leaves: no page's code frees or captures it.
    #[test]
    fn a_page_over_the_world_frees_the_mouse_until_it_leaves() {
        let mut program: Program<AppState> = started_looking();
        assert!(program.back(), "the world page uses the back request");
        assert!(program.is_drawn::<PausePage>());
        frame(&mut program);
        assert!(!program.is_mouse_captured(), "the pause page is on top: the user has their cursor for its buttons");
        assert!(program.app().is_looking);
        let_the_pages_arrive(&mut program);
        assert!(!program.captured_mouse_moved(10.0, 0.0, 5.0, Mods::NONE));

        program.tap(PAUSE.resume, 6.0);
        frame(&mut program);
        assert!(program.is_mouse_captured(), "the world is the top page again and has the mouse");
        let_the_pages_arrive(&mut program);
        assert!(program.is_mouse_captured());

        // "Stop looking" on the pause page: the world's Surface says
        // false, and the mouse stays free after the page left.
        assert!(program.back());
        let_the_pages_arrive(&mut program);
        program.tap(PAUSE.stop_looking, 8.0);
        let_the_pages_arrive(&mut program);
        assert!(!program.is_mouse_captured() && !program.app().is_looking);
        assert!(!program.back(), "with a free mouse Esc is the plain back request, and the first page has none before it");
    }

    /// A window that loses the keyboard frees the mouse, and has it again
    /// with the keyboard. A button that was down when the mouse was lost
    /// is cancelled for the world.
    #[test]
    fn a_window_without_the_keyboard_frees_the_mouse() {
        let mut program: Program<AppState> = started_looking();
        assert!(program.mouse_button(Buttons::PRIMARY, true, PointEpx::new(0.0, 0.0), 2.0, Mods::NONE));
        assert!(program.app().is_mouse_down);
        program.set_window_focused(false);
        assert!(program.is_mouse_captured(), "as the last frame found it");
        frame(&mut program);
        assert!(!program.is_mouse_captured());
        assert!(!program.app().is_mouse_down, "the world heard that its press was cancelled");
        program.set_window_focused(true);
        frame(&mut program);
        assert!(program.is_mouse_captured());
    }

    /// When the world gets the mouse the cursor is gone: the button it
    /// was over shows no hover any more, and a press the free mouse held
    /// is cancelled.
    #[test]
    fn a_captured_mouse_leaves_no_hover_and_no_press_behind() {
        use turbodot::gogo::runtime::HOVERED;
        let mut program: Program<AppState> = started_still();
        let look: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.look);
        let at: PointEpx = look.center();
        program.mouse_moved(at, 0.5, Mods::NONE);
        assert!(program.ui().runtime.has(NAMES.look, HOVERED), "the free mouse is over the button");
        program.mouse_button(Buttons::PRIMARY, true, at, 1.0, Mods::NONE);
        program.mouse_button(Buttons::PRIMARY, false, at, 1.05, Mods::NONE);
        assert!(program.app().is_looking, "the button was pressed");
        frame(&mut program);
        assert!(program.is_mouse_captured());
        assert!(!program.ui().runtime.has(NAMES.look, HOVERED), "no cursor, no hover");

        // A drag of the free mouse is under way when play starts.
        let mut program: Program<AppState> = started_still();
        program.mouse_button(Buttons::PRIMARY, true, ON_THE_WORLD, 1.0, Mods::NONE);
        assert!(program.app().is_mouse_down);
        assert!(program.with_page::<WorldPage>(|world, host| world.set_looking(host, true)));
        frame(&mut program);
        assert!(program.is_mouse_captured());
        assert!(!program.app().is_mouse_down, "the press the free mouse held was cancelled");
    }

    /// A host that keeps the mouse's buttons itself hands the free
    /// mouse's samples to `pointer`, and a captured mouse's buttons to
    /// `mouse_button`. Both roads know the same buttons: the lift of a
    /// press `pointer` began ends a press of the captured mouse too.
    #[test]
    fn a_press_handed_to_pointer_lifts_on_the_captured_road() {
        use turbodot::gogo::Touch;
        let mut program: Program<AppState> = started_still();
        assert!(program.pointer(Touch::mouse(Phase::Down, ON_THE_WORLD, 1.0, Buttons::PRIMARY)));
        assert!(program.app().is_mouse_down);
        assert!(program.with_page::<WorldPage>(|world, host| world.set_looking(host, true)));
        frame(&mut program);
        assert!(program.is_mouse_captured() && !program.app().is_mouse_down, "the free mouse's press was cancelled");
        assert!(program.mouse_button(Buttons::PRIMARY, false, ON_THE_WORLD, 1.1, Mods::NONE), "a lift of the button `pointer` was told of, not of one that went down outside the window");
    }
}
