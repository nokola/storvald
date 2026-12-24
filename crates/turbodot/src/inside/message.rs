//! What the two programs say to each other: one message a line, as JSON.

use std::io::{self, BufRead, Write};

use gogo_ui::{Buttons, Key, Mods, MouseCursor, Phase, PointPx, PxPerEpx, Tool, WholeSizePx};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Raised when a program built with an older TurboDot would understand a
/// message wrongly. A message it does not know at all it passes by.
pub(crate) const VERSION: u32 = 1;

/// The longest line read, in bytes: a paste is the longest message.
const LONGEST_LINE_BYTES: u64 = 16 << 20;

/// What the outer program tells its guest.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) enum ToGuest {
    /// The guest said the right word: it is inside from now on.
    Welcome,
    /// The outer program wants another one: open a window of your own.
    NotYou,
    /// The pictures to draw into from now on, in place of those before.
    Pictures(NewPictures),
    /// How large the guest is.
    Size(GuestSize),
    /// The outer program reads `picture` no more once its GPU has raised its
    /// fence to `after` (0: at once).
    Free { picture: usize, after: u64 },
    /// The outer program took the last picture to show it.
    Seen,
    Pointer(PointerAt),
    /// The mouse the guest asked to hold moved by so many of its own counts.
    HeldMouse { dx: f32, dy: f32, buttons: Buttons, mods: Mods },
    MouseLeft,
    /// `notches` above 0: away from the user.
    Wheel { x_px: f32, y_px: f32, notches: f32, mods: Mods },
    Key { key: Key, mods: Mods },
    /// Text that comes with no key: from an input method.
    Text(String),
    /// Whether the guest has the keyboard.
    Focused(bool),
    /// As the button of a window that closes it.
    AskToClose,
    /// Go on in a window of your own.
    OpenWindow,
    /// Come back from it.
    CloseWindow,
}

impl ToGuest {
    /// Whether the guest draws a frame for it. Both programs count these, so
    /// that a picture can say which of them it shows (`Drawn::heard`).
    pub(crate) fn is_counted(&self) -> bool {
        !matches!(self, ToGuest::Welcome | ToGuest::NotYou | ToGuest::Free { .. } | ToGuest::Seen)
    }
}

/// What the guest tells the outer program.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) enum FromGuest {
    /// The first message. `word`: the one its address holds.
    Hello { word: String, version: u32, process_id: u32 },
    Drawn(Drawn),
    /// It has no use for the pictures `set`, and why: they are on another
    /// graphics card.
    CannotOpen { set: u32, why: String },
    /// Nothing moves in it, and its last picture shows all it heard: the
    /// first `heard` counted messages.
    AtRest { heard: u64 },
    Cursor(MouseCursor),
    /// It wants the mouse for itself, with no cursor (`capture_mouse=`).
    HoldsMouse(bool),
    /// It is in a window of its own (true) or inside again.
    InOwnWindow(bool),
}

/// A picture the guest drew, or has handed to its GPU to draw.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct Drawn {
    pub set: u32,
    /// Its place in the set.
    pub picture: usize,
    pub size: GuestSize,
    /// The guest's GPU is done with it once it has raised its fence to this.
    /// Textures alone.
    pub fence: u64,
    /// The rows that changed. Pictures in memory alone.
    pub rows: Rows,
    pub order: ByteOrder,
    /// The picture shows the first `heard` counted messages.
    pub heard: u64,
}

/// The first of some rows of a picture, and how many there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub(crate) struct Rows {
    pub first: u32,
    pub count: u32,
}

/// How a pixel's four bytes follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub(crate) enum ByteOrder {
    Rgba,
    Bgra,
}

/// How large a guest is: in device pixels, and how many of them are an epx.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct GuestSize {
    pub width_px: u32,
    pub height_px: u32,
    pub px_per_epx: f32,
}

impl GuestSize {
    pub(crate) fn new(size: WholeSizePx, px_per_epx: PxPerEpx) -> GuestSize {
        let size: WholeSizePx = size.at_least_one();
        GuestSize { width_px: size.w, height_px: size.h, px_per_epx: px_per_epx.0 }
    }

    pub(crate) fn size_px(&self) -> WholeSizePx {
        WholeSizePx::new(self.width_px, self.height_px)
    }
}

/// A set of pictures the outer program made for both.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct NewPictures {
    /// Its number: each set of one guest has another.
    pub set: u32,
    /// How large each is. The guest draws in the top left of it, so that it
    /// can grow a little with no new set.
    pub width_px: u32,
    pub height_px: u32,
    pub kept_in: KeptIn,
}

/// Where the pictures of a set are, and the name both programs find them by.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) enum KeptIn {
    /// Textures of the graphics card, opened through Direct3D 12.
    TexturesD3d12 { name: String },
    /// A file that both programs have in their memory.
    Memory { file: std::path::PathBuf },
}

/// One sample of the mouse, a finger or a pen over the guest.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct PointerAt {
    pub phase: Phase,
    /// `gogo_ui::MOUSE_ID` for the mouse.
    pub finger: u64,
    pub tool: Tool,
    /// From the guest's top left corner, in its device pixels.
    pub x_px: f32,
    pub y_px: f32,
    /// The buttons that are down now.
    pub buttons: Buttons,
    pub pressure: f32,
    pub mods: Mods,
}

impl PointerAt {
    pub(crate) fn at(&self) -> PointPx {
        PointPx::new(self.x_px, self.y_px)
    }
}

/// Writes `message` as one line.
pub(crate) fn write_message(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line: Vec<u8> = serde_json::to_vec(message)?;
    line.push(b'\n');
    // One write, so the line leaves in one piece.
    to.write_all(&line)
}

/// Reads the next message this program knows; one it does not is passed by,
/// and logged.
///
/// Returns `None` when the connection is closed.
pub(crate) fn read_message<M: DeserializeOwned>(from: &mut impl BufRead, line: &mut Vec<u8>) -> Option<M> {
    loop {
        line.clear();
        let read: usize = io::Read::take(&mut *from, LONGEST_LINE_BYTES).read_until(b'\n', line).ok()?;
        if read == 0 || line.last() != Some(&b'\n') {
            return None;
        }
        match serde_json::from_slice(line) {
            Ok(message) => return Some(message),
            Err(why) => log::warn!("TURBODOT_INSIDE a message passed by: {why}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Messages come back as they were sent, with a line this version does
    /// not know between them, and the end of the connection is `None`.
    #[test]
    fn messages_come_back_as_sent_and_unknown_ones_are_passed_by() {
        let press: ToGuest = ToGuest::Pointer(PointerAt { phase: Phase::Down, finger: gogo_ui::MOUSE_ID, tool: Tool::Mouse, x_px: 10.5, y_px: 20.0, buttons: Buttons::PRIMARY, pressure: 1.0, mods: Mods::CTRL });
        let key: ToGuest = ToGuest::Key { key: Key::Char('ж'), mods: Mods::NONE };
        let mut sent: Vec<u8> = Vec::new();
        write_message(&mut sent, &press).unwrap();
        sent.extend_from_slice(b"{\"FromTheFuture\":1}\n");
        write_message(&mut sent, &key).unwrap();
        let (mut from, mut line) = (&sent[..], Vec::new());
        assert_eq!(read_message(&mut from, &mut line), Some(press));
        assert_eq!(read_message(&mut from, &mut line), Some(key));
        assert_eq!(read_message::<ToGuest>(&mut from, &mut line), None);
    }

    /// A line cut off by a program that ended is no message.
    #[test]
    fn half_a_line_is_no_message() {
        assert_eq!(read_message::<ToGuest>(&mut &b"\"Seen\""[..], &mut Vec::new()), None);
    }
}
