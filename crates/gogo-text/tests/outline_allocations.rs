//! Count of heap allocations a picture that plays costs a frame: none in
//! this crate once its first frames have made what they keep, and a few
//! in `vello_cpu`, each time it is asked for pixels.
//!
//! One test in this file, on purpose: its allocator belongs to the whole
//! test program.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use gogo_text::{OutlinesBytes, TextEngine};
use gogo_ui::outlines::motion::{Affine, Direction, Key, KeyEasing, Motion, MotionTrack, Outside, Part, PartId, Seconds, StrokeId, Timing, TrackKeys, TransformStep};
use gogo_ui::outlines::{Cap, Command, Fill, Group, Join, Outlines, Paint, Path, Shape, Stroke, Verb};
use gogo_ui::{ImageKey, PictureLook};

thread_local! {
    /// Allocations of this thread since a count was started; `None`
    /// outside a count.
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The system allocator, counting the allocations of a thread that asked.
///
/// Needed because "a frame allocates nothing" is a statement about
/// allocations, and nothing else in a test can see one.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = COUNT.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// How many allocations `work` makes on this thread.
fn allocations(work: impl FnOnce()) -> usize {
    COUNT.with(|c| c.set(Some(0)));
    work();
    COUNT.with(|c| c.replace(None)).expect("the count was started above")
}

/// A round shape of four curves about (`x`, `y`).
fn disc(x: f32, y: f32, r: f32) -> Shape {
    let k: f32 = 0.552_284_8 * r;
    let points: Vec<[f32; 2]> = vec![[x + r, y], [x + r, y + k], [x + k, y + r], [x, y + r], [x - k, y + r], [x - r, y + k], [x - r, y], [x - r, y - k], [x - k, y - r], [x, y - r], [x + k, y - r], [x + r, y - k], [x + r, y]];
    Shape { path: Path { verbs: vec![Verb::Move, Verb::Cubic, Verb::Cubic, Verb::Cubic, Verb::Cubic, Verb::Close], points }, even_odd: false, crisp: false }
}

/// A picture of the kinds of things a spinner has: a still ring in a
/// see-through, clipped group, a part that turns and grows, a part in it
/// that fades, and a line that keeps its width. With `has_moving_dashes`
/// the line has dashes that a track moves.
fn spinner(has_moving_dashes: bool) -> Vec<u8> {
    let forever = |length: f32| Timing { length: Seconds(length), delay: Seconds(0.0), repeats: f32::INFINITY, direction: Direction::ThereAndBack, outside: Outside::Rest, starts_again_every: None };
    let part = |origin: [f32; 2]| Part { id: String::new(), to_parent: Affine::IDENTITY, origin, rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about: origin };
    let turn = MotionTrack {
        timing: forever(1.3),
        keys: TrackKeys::PartTransform(PartId(0), vec![
            Key { at: 0.0, easing: KeyEasing::EASE, value: vec![TransformStep::Rotate(0.0), TransformStep::Scale(1.0, 1.0)] },
            Key { at: 1.0, easing: KeyEasing::EASE, value: vec![TransformStep::Rotate(300.0), TransformStep::Scale(1.4, 1.4)] },
        ]),
    };
    let fade = MotionTrack { timing: forever(0.7), keys: TrackKeys::PartOpacity(PartId(1), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 0.2 }]) };
    let dash = MotionTrack { timing: forever(0.9), keys: TrackKeys::StrokeDashOffset(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 0.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 30.0 }]) };
    Outlines {
        size: [48.0, 48.0],
        commands: vec![
            Command::Group(Group { opacity: 0.5, clip: Some(disc(24.0, 24.0, 22.0)) }),
            Command::Fill(Fill { shape: disc(24.0, 24.0, 20.0), paint: Paint::Current { opacity: 1.0 } }),
            Command::End,
            Command::Part(PartId(0)),
            Command::Fill(Fill { shape: disc(34.0, 24.0, 6.0), paint: Paint::Current { opacity: 1.0 } }),
            Command::Part(PartId(1)),
            Command::Fill(Fill { shape: disc(14.0, 24.0, 4.0), paint: Paint::Solid(gogo_ui::Color_Straight_Srgb_4xU8_RGBA([250, 20, 20, 255])) }),
            Command::End,
            Command::Stroke(Stroke { shape: disc(24.0, 24.0, 12.0), paint: Paint::Current { opacity: 1.0 }, width: 2.0, cap: Cap::Round, join: Join::Round, miter_limit: 4.0, dashes: if has_moving_dashes { vec![20.0, 10.0] } else { Vec::new() }, dash_offset: 0.0, keeps_width: true }),
            Command::End,
        ],
        motion: Motion { parts: vec![part([24.0, 24.0]), part([14.0, 24.0])], tracks: if has_moving_dashes { vec![turn, fade, dash] } else { vec![turn, fade] } },
        accessibility_name: None,
    }
    .to_bytes()
}

/// How many allocations `vello_cpu` 0.5.0 makes each time it is asked for
/// pixels (`RenderContext::render`), whatever it draws: its source says
/// "TODO: Reuse fine and depth buffer across targets?".
const VELLO_CPU_RENDER_ALLOCATIONS: usize = 4;
/// How many more it makes for each layer: a see-through group, a clipped
/// group, a part that fades.
const VELLO_CPU_LAYER_ALLOCATIONS: usize = 4;
/// How many `kurbo` 0.13 makes for each line kept as a line
/// (`Command::Stroke`) with round corners, when it makes the shape the
/// line covers.
const KURBO_LINE_ALLOCATIONS: usize = 1;

/// A picture that plays is drawn again each frame, at a new time, with no
/// allocation of this crate's: the drawer, its pixels and the picture's
/// texels are kept from frame to frame. What is left is `vello_cpu`'s
/// own and `kurbo`'s, a fixed few a frame.
///
/// Needed because a spinner plays for as long as a program waits, and an
/// allocation that grows with the picture in each of its frames is a
/// pause a slow phone shows.
///
/// A line whose dashes move costs a few more: `kurbo` makes room anew
/// for some of the dashes it cuts, about two times a frame here.
///
/// Red when a frame of a playing picture allocates more: a list made
/// anew for its pose, its path or its pixels. Red too when `vello_cpu`
/// allocates less than it did: then lower the two numbers above.
#[test]
fn a_frame_of_a_picture_that_plays_allocates_only_in_vello_cpu_and_kurbo() {
    // The picture's two layers: its see-through, clipped group, and its
    // part that fades.
    let of_others: usize = 200 * (VELLO_CPU_RENDER_ALLOCATIONS + 2 * VELLO_CPU_LAYER_ALLOCATIONS + KURBO_LINE_ALLOCATIONS);
    assert_eq!(allocations_of_200_frames(false), of_others, "allocations of 200 more frames of a picture that plays");
    let with_dashes: usize = allocations_of_200_frames(true);
    assert!((of_others..=of_others + 200 * 3).contains(&with_dashes), "allocations of 200 more frames of one whose dashes move: {with_dashes}");
}

/// How many allocations 200 frames of `spinner` make, after 200 frames
/// that made what the engine keeps.
fn allocations_of_200_frames(has_moving_dashes: bool) -> usize {
    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    let mut text: TextEngine = TextEngine::new([("assets/Fonts/Roboto Regular.ttf", font)]);
    let key: ImageKey = ImageKey::new(0);
    text.set_outlines(key, OutlinesBytes::Read(spinner(has_moving_dashes).into()));
    let green = gogo_ui::Color_Straight_Srgb_4xU8_RGBA([20, 250, 20, 255]);
    let mut seconds: f32 = 0.0;
    let mut frame = |text: &mut TextEngine| {
        seconds += 1.0 / 60.0;
        text.start_frame();
        let quad = text.outline_quad(key, [10.0, 10.0, 144.0, 144.0], PictureLook { current_color: Some(green), time: Some(Seconds(seconds)) }, &[]).expect("a picture");
        assert!(quad.big_glyph.is_some(), "a picture that plays has pixels of its own");
    };
    // More than a loop of either track: every pose, and the most pieces
    // a curve is cut into.
    for _ in 0..200 {
        frame(&mut text);
    }
    assert_eq!(text.take_outline_work().pictures_drawn, 200, "each frame drew the picture again");
    allocations(|| {
        for _ in 0..200 {
            frame(&mut text);
        }
    })
}
