//! What the two programs say to each other: one message a line, as JSON.

use std::io::{self, BufRead, Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use gogo_ui::{Buttons, Key, Mods, MouseCursor, Phase, PointPx, PxPerEpx, Tool, WholeSizePx};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Raised when a program built with an older TurboDot would understand a
/// message wrongly, and never for a new one: a message it does not know it
/// passes by. `version_1.jsonl` has the messages as those programs write and
/// read them, and its test fails when one no longer means the same.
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
    /// The outer program reads `picture` of the set no more once its GPU has
    /// raised its fence to `after` (0: at once).
    Free { set: u32, picture: PictureId, after: u64 },
    /// The outer program took the last picture to show it.
    Seen,
    Pointer(PointerAt),
    /// The mouse the guest asked to hold moved by so many of its own counts.
    HeldMouse { dx: f32, dy: f32, buttons: Buttons, mods: Mods },
    MouseLeft,
    /// `notches` above 0: away from the user.
    Wheel { x_px: f32, y_px: f32, notches: f32, mods: Mods },
    /// `notches` above 0: to what is at the left.
    WheelSideways { x_px: f32, y_px: f32, notches: f32 },
    Key { key: Key, mods: Mods },
    /// Two fingers on a touchpad went so many times as far apart.
    Pinch { x_px: f32, y_px: f32, factor: f32 },
    /// Letters an input method has not decided on yet, in place of those before.
    Composing(String),
    /// Text that comes with no key: the letters it has decided on.
    Text(String),
    /// Files dropped at that place, or pasted (`None`).
    Files { files: Vec<String>, at_px: Option<(f32, f32)> },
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
    /// Where the caret is of what is typed in, from the guest's top left corner:
    /// its left, top, width and height in device pixels. `None`: nothing is.
    Caret(Option<[f32; 4]>),
    /// It wants the mouse for itself, with no cursor (`capture_mouse=`).
    HoldsMouse(bool),
    /// It is in a window of its own (true) or inside again.
    InOwnWindow(bool),
    /// Its pages follow their `.gogo` files (true): a save shows in it with no
    /// new start (`Program::follow_page_files`).
    FollowsPageFiles(bool),
    /// It ends, has saved what its user made and writes nothing any more: another
    /// one can start on the same files.
    Saved,
}

/// A picture the guest drew, or has handed to its GPU to draw.
#[derive(Clone, Debug, PartialEq, Serialize, serde::Deserialize)]
pub(crate) struct Drawn {
    pub set: u32,
    pub picture: PictureId,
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

/// Which picture of a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub(crate) enum PictureId {
    /// One of the textures.
    Texture(usize),
    /// The one in memory.
    Memory,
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
    /// The name of its textures, which Direct3D 12 opens. `None`: it has none,
    /// and every picture is in memory.
    pub textures_d3d12: Option<String>,
    /// The file of the picture in memory, which both programs have mapped. Beside
    /// textures it is for what the guest's CPU draws until its GPU has started.
    pub memory: Option<std::path::PathBuf>,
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

/// What one program reads of the other's messages. The threads that read, write
/// and close share the one connection.
///
/// Needed in place of `TcpStream::try_clone`: on Windows every program that
/// this one starts gets that handle, and the other side hears of the end of the
/// connection only once the last of them ends. The handle that std's `connect`
/// and `accept` give goes to none.
pub(super) struct Reader(pub(super) Arc<TcpStream>);

impl Read for Reader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buffer)
    }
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

    /// A line for each message of version 1. The outer program and its guest are
    /// made years apart: each has to read what the other writes.
    ///
    /// WARNING: only add lines. For another meaning raise `VERSION`, and start
    /// a new file.
    const VERSION_1: &str = include_str!("version_1.jsonl");

    /// Every line is read, and written with all it had.
    #[test]
    fn messages_of_this_version_stay_as_they_are() {
        let to_guest: Vec<String> = names_of::<ToGuest>();
        for line in VERSION_1.lines() {
            let is_to_guest: bool = names_in(&json(line)).first().is_some_and(|name| to_guest.contains(name));
            let written: Vec<u8> = if is_to_guest { written_again::<ToGuest>(line) } else { written_again::<FromGuest>(line) };
            let written: serde_json::Value = serde_json::from_slice(&written).unwrap();
            assert!(has_all_of(&written, &json(line)), "an older program reads this wrongly: {written}\nit knows: {line}");
        }
    }

    /// A new message or key is guarded from the day it is there.
    #[test]
    fn every_message_and_all_it_can_hold_has_a_line() {
        let lines: Vec<String> = VERSION_1.lines().flat_map(|line| names_in(&json(line))).collect();
        let all = [names_of::<ToGuest>(), names_of::<FromGuest>(), names_of::<PictureId>(), names_of::<ByteOrder>(), names_of::<Phase>(), names_of::<Tool>(), names_of::<Key>(), names_of::<MouseCursor>()];
        for name in all.concat() {
            assert!(lines.contains(&name), "add a line with `{name}` to version_1.jsonl");
        }
    }

    fn json(line: &str) -> serde_json::Value {
        serde_json::from_str(line).unwrap()
    }

    fn written_again<M: Serialize + DeserializeOwned>(line: &str) -> Vec<u8> {
        let message: M = serde_json::from_str(line).unwrap_or_else(|why| panic!("no longer read: {line}\n{why}"));
        serde_json::to_vec(&message).unwrap()
    }

    /// Whether `new` says all that `old` does. More is no harm: an older
    /// program passes by what it does not know.
    fn has_all_of(new: &serde_json::Value, old: &serde_json::Value) -> bool {
        match (new.as_object(), old.as_object()) {
            (Some(new), Some(old)) => old.iter().all(|(name, value)| new.get(name).is_some_and(|new| has_all_of(new, value))),
            _ => new == old,
        }
    }

    /// The names an enum can have, as its reader lists them.
    fn names_of<E: DeserializeOwned>() -> Vec<String> {
        let Err(why) = serde_json::from_str::<E>("\"no such name\"") else { panic!("it has any name") };
        let names: Vec<String> = why.to_string().split('`').skip(3).step_by(2).map(str::to_string).collect();
        assert!(names.len() > 1, "{why}");
        names
    }

    /// Every word and every field's name in `value`, the outermost first.
    fn names_in(value: &serde_json::Value) -> Vec<String> {
        match value {
            serde_json::Value::String(word) => vec![word.clone()],
            serde_json::Value::Array(all) => all.iter().flat_map(names_in).collect(),
            serde_json::Value::Object(all) => all.iter().flat_map(|(name, value)| [vec![name.clone()], names_in(value)].concat()).collect(),
            _ => Vec::new(),
        }
    }

    /// A line cut off by a program that ended is no message.
    #[test]
    fn half_a_line_is_no_message() {
        assert_eq!(read_message::<ToGuest>(&mut &b"\"Seen\""[..], &mut Vec::new()), None);
    }
}
