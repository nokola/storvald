//! An SVG that moves, played in the tab that shows its file: its clock,
//! and its pixels at the clock's time.
//!
//! Needed because the tab draws an SVG into pixels itself, once: a file
//! with animation showed still, and what its motion looks like in a
//! program was seen only after a page was written that plays it.

use turbodot::gogo::WholeSizePx;
use turbodot::gogo::outlines::motion::Seconds;
use turbodot::gogo::outlines::{MotionEnd, Outlines};
use turbodot::pictures::{OutlineDrawer, PictureLook};

/// What the time slider's whole width stands for, in a picture whose
/// animations never show the same again together: such a picture has
/// no length of its own.
const SHOWN_OF_ENDLESS: Seconds = Seconds(30.0);

/// An SVG that moves, and where its clock is.
pub(super) struct PicturePlay {
    outlines: Outlines,
    size: WholeSizePx,
    drawer: OutlineDrawer,
    end: MotionEnd,
    /// The time shown, from the picture's start.
    at: Seconds,
    is_playing: bool,
    /// The slider is held: the clock stands until it is let go.
    is_held: bool,
    /// Another tab shows in the page's place: the clock stands, and the
    /// page asks for no frame.
    is_covered: bool,
    /// The pixels of the frame before the one that shows, to draw the
    /// next one into.
    pub(super) spare: Vec<u8>,
}

impl PicturePlay {
    /// The player of `outlines`, drawn `size` large, playing from its
    /// start.
    ///
    /// Returns `None` for a picture with no motion.
    pub(super) fn of(outlines: Outlines, size: WholeSizePx) -> Option<PicturePlay> {
        let end: MotionEnd = outlines.motion_end()?;
        Some(PicturePlay { outlines, size, drawer: OutlineDrawer::default(), end, at: Seconds(0.0), is_playing: true, is_held: false, is_covered: false, spare: Vec::new() })
    }

    pub(super) fn size(&self) -> WholeSizePx {
        self.size
    }

    /// The time the slider's right end stands for.
    fn length(&self) -> Seconds {
        match self.end {
            MotionEnd::At(end) => end,
            MotionEnd::Loops { from, every } => Seconds(from.0 + every.0),
            MotionEnd::Never => SHOWN_OF_ENDLESS,
        }
    }

    /// Whether the clock runs: the page asks for frames while it does.
    pub(super) fn is_moving(&self) -> bool {
        self.is_playing && !self.is_held && !self.is_covered
    }

    pub(super) fn is_playing(&self) -> bool {
        self.is_playing
    }

    /// A frame `passed` after the last one.
    ///
    /// A picture that ends stops at its end. One that repeats goes back
    /// by the time after which it shows the same again, so the slider
    /// stays inside its width.
    ///
    /// Returns whether another time shows.
    pub(super) fn advance(&mut self, passed: Seconds) -> bool {
        if !self.is_moving() || passed.0 <= 0.0 {
            return false;
        }
        let mut at: f32 = self.at.0 + passed.0;
        match self.end {
            MotionEnd::At(end) if at >= end.0 => {
                at = end.0;
                self.is_playing = false;
            }
            MotionEnd::Loops { from, every } if every.0 > 0.0 && at >= from.0 + every.0 => at = from.0 + (at - from.0) % every.0,
            _ => {}
        }
        self.at = Seconds(at);
        true
    }

    /// The Play / Pause button. Play on a picture that stands at its
    /// end starts it again.
    pub(super) fn press_play(&mut self) {
        if !self.is_playing && matches!(self.end, MotionEnd::At(end) if self.at.0 >= end.0) {
            self.at = Seconds(0.0);
        }
        self.is_playing = !self.is_playing;
    }

    /// The slider is held or let go.
    pub(super) fn hold(&mut self, is_held: bool) {
        self.is_held = is_held;
    }

    /// Another tab shows in the page's place, or the page shows again.
    pub(super) fn cover(&mut self, is_covered: bool) {
        self.is_covered = is_covered;
    }

    /// The slider was put at `share` of its width, 0 to 1.
    pub(super) fn go_to(&mut self, share: f32) {
        self.at = Seconds(share.clamp(0.0, 1.0) * self.length().0);
    }

    /// Where the slider is: 0 to 1.
    pub(super) fn share(&self) -> f32 {
        match self.length().0 {
            length if length > 0.0 => (self.at.0 / length).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// `0.4 s of 2.0 s`, and what the picture does at its end.
    pub(super) fn words(&self) -> String {
        match self.end {
            MotionEnd::At(end) => format!("{:.1} s of {:.1} s", self.at.0, end.0),
            MotionEnd::Loops { from, every } => format!("{:.1} s of {:.1} s, then again", self.at.0, from.0 + every.0),
            MotionEnd::Never => format!("{:.1} s, without end", self.at.0),
        }
    }

    /// The picture at the clock's time: four bytes a pixel, straight
    /// color, as `PageUi::set_picture` takes them.
    ///
    /// `rgba`: the pixels of the frame before, which `set_picture` hands
    /// back. Written over, so a frame of a playing picture allocates no
    /// pixels.
    pub(super) fn pixels(&mut self, mut rgba: Vec<u8>) -> Vec<u8> {
        rgba.clear();
        rgba.extend_from_slice(self.drawer.pixels(&self.outlines, self.size.w, self.size.h, PictureLook { time: Some(self.at), ..PictureLook::AT_REST }));
        straight_from_premultiplied(&mut rgba);
        rgba
    }
}

/// Turns pixels whose color is multiplied by their alpha, as the
/// outlines' drawer makes them, into straight color.
pub(super) fn straight_from_premultiplied(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let a: u32 = u32::from(pixel[3]);
        if a != 0 && a != 255 {
            for c in &mut pixel[..3] {
                *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbodot::gogo::outlines::motion::{Affine, Direction, Key, KeyEasing, Motion, MotionTrack, Outside, Part, PartId, Timing, TrackKeys, TransformStep};
    use turbodot::gogo::outlines::Command;

    /// A picture of one part that slides for `length` seconds, `repeats`
    /// times (`f32::INFINITY`: without end).
    fn sliding(length: f32, repeats: f32) -> Outlines {
        let slide = MotionTrack {
            timing: Timing { length: Seconds(length), delay: Seconds(0.0), repeats, direction: Direction::Forward, outside: Outside::HoldEnd, starts_again_every: None },
            keys: TrackKeys::PartTransform(PartId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: vec![TransformStep::Translate(0.0, 0.0)] }, Key { at: 1.0, easing: KeyEasing::Linear, value: vec![TransformStep::Translate(8.0, 0.0)] }]),
        };
        let part = Part { id: String::new(), to_parent: Affine::IDENTITY, origin: [0.0, 0.0], rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about: [0.0, 0.0] };
        Outlines { size: [16.0, 16.0], commands: vec![Command::Part(PartId(0)), Command::End], motion: Motion { parts: vec![part], tracks: vec![slide] }, accessibility_name: None }
    }

    fn player(length: f32, repeats: f32) -> PicturePlay {
        PicturePlay::of(sliding(length, repeats), WholeSizePx::new(16, 16)).expect("it moves")
    }

    /// Red when a picture that ends plays past its end or asks for
    /// frames once it stands there, when Play at the end does not start
    /// it again, or when a held slider lets the clock run.
    #[test]
    fn a_picture_that_ends_stops_there_and_plays_again_from_its_start() {
        let mut play: PicturePlay = player(2.0, 1.0);
        assert!(play.is_moving() && play.advance(Seconds(0.5)));
        assert_eq!((play.share(), play.words().as_str()), (0.25, "0.5 s of 2.0 s"));
        assert!(play.advance(Seconds(5.0)));
        assert!(!play.is_moving() && !play.is_playing() && play.share() == 1.0, "it stands at its end");
        assert!(!play.advance(Seconds(1.0)));
        play.press_play();
        assert!(play.is_moving() && play.share() == 0.0, "from its start");
        // Held, the clock stands; let go, it runs on from where it was put.
        play.hold(true);
        play.go_to(0.5);
        assert!(!play.is_moving() && !play.advance(Seconds(1.0)) && play.share() == 0.5);
        play.hold(false);
        assert!(play.advance(Seconds(0.5)) && play.share() == 0.75);
        // Paused in the middle, Play goes on from there.
        play.press_play();
        assert!(!play.advance(Seconds(0.5)));
        play.press_play();
        assert!(play.advance(Seconds(0.1)) && play.share() > 0.75);
        // Under another tab it asks for no frame.
        play.cover(true);
        assert!(!play.is_moving() && play.is_playing());
    }

    /// Red when a picture that repeats stops, or when its slider leaves
    /// its width after the first run.
    #[test]
    fn a_picture_that_repeats_goes_round() {
        let mut play: PicturePlay = player(2.0, f32::INFINITY);
        assert!(play.advance(Seconds(2.5)));
        assert!(play.is_moving() && (play.share() - 0.25).abs() < 1e-6, "{}", play.share());
        assert_eq!(play.words(), "0.5 s of 2.0 s, then again");
        assert!(PicturePlay::of(Outlines::still([16.0, 16.0], Vec::new()), WholeSizePx::new(16, 16)).is_none(), "a still picture has no player");
    }
}
