//! What a program in a terminal hears: the bytes a terminal sends for a key,
//! for the mouse and for a text that is pasted, as xterm does.

use turbodot::gogo::{Key, Mods};

/// What the program asked the terminal for (its "modes").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The arrows, Home and End in their other form: a full-screen program.
    pub app_cursor: bool,
    /// A pasted text marked as one, so it is not read as keys.
    pub marked_paste: bool,
    /// The mouse's places as numbers, not as letters.
    pub mouse_numbers: bool,
}

/// What the program hears for `key` with `mods` held.
pub fn key_bytes(key: Key, mods: Mods, asked: Asked) -> Vec<u8> {
    // xterm's number for the keys held.
    let held: u8 = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    let letter = |letter: char| match (held > 1, asked.app_cursor) {
        (true, _) => format!("\x1b[1;{held}{letter}"),
        (false, true) => format!("\x1bO{letter}"),
        (false, false) => format!("\x1b[{letter}"),
    };
    let number = |number: u8| if held > 1 { format!("\x1b[{number};{held}~") } else { format!("\x1b[{number}~") };
    let text: String = match key {
        Key::Char(c) => return char_bytes(c, mods),
        // Claude Code reads Esc and Enter as a new line in what is typed; a
        // plain Enter sends it. Ctrl+Enter is its other way (Ctrl+J).
        Key::Enter if mods.shift || mods.alt => "\x1b\r".to_string(),
        Key::Enter if mods.ctrl => "\n".to_string(),
        Key::Enter => "\r".to_string(),
        // A word back, where Backspace is a letter back.
        Key::Backspace if mods.ctrl => "\x08".to_string(),
        Key::Backspace if mods.alt => "\x1b\x7f".to_string(),
        Key::Backspace => "\x7f".to_string(),
        Key::Tab => "\t".to_string(),
        Key::TabBack => "\x1b[Z".to_string(),
        Key::Escape => "\x1b".to_string(),
        Key::Up => letter('A'),
        Key::Down => letter('B'),
        Key::Right => letter('C'),
        Key::Left => letter('D'),
        Key::End => letter('F'),
        Key::Home => letter('H'),
        Key::Insert => number(2),
        Key::Menu => number(29),
        Key::Delete => number(3),
        Key::PageUp => number(5),
        Key::PageDown => number(6),
        Key::F(at @ 1..=4) => {
            let last: char = ['P', 'Q', 'R', 'S'][usize::from(at) - 1];
            if held > 1 { format!("\x1b[1;{held}{last}") } else { format!("\x1bO{last}") }
        }
        Key::F(at @ 5..=12) => number([15, 17, 18, 19, 20, 21, 23, 24][usize::from(at) - 5]),
        Key::F(_) => String::new(),
    };
    text.into_bytes()
}

/// What the program hears for the letter `c`.
fn char_bytes(c: char, mods: Mods) -> Vec<u8> {
    let typed: Vec<u8> = c.to_string().into_bytes();
    // Windows says AltGr as Ctrl and Alt, and a Mac's Option types letters of
    // its own: `@`, `{` and `ą` are what was typed, with no key held.
    let is_typed: bool = if mods.ctrl { mods.alt && !c.is_ascii_alphabetic() && c != ' ' } else { mods.alt && !c.is_ascii() };
    if is_typed {
        return typed;
    }
    let mut bytes: Vec<u8> = if mods.alt { vec![0x1b] } else { Vec::new() };
    let of_ctrl: Option<u8> = match c.to_ascii_lowercase() {
        letter @ 'a'..='z' => Some(letter as u8 & 0x1f),
        ' ' | '@' | '2' => Some(0),
        '[' | '3' => Some(0x1b),
        '\\' | '4' => Some(0x1c),
        ']' | '5' => Some(0x1d),
        '^' | '6' => Some(0x1e),
        '_' | '-' | '/' | '7' => Some(0x1f),
        '?' | '8' => Some(0x7f),
        _ => None,
    };
    match of_ctrl.filter(|_| mods.ctrl) {
        Some(byte) => bytes.push(byte),
        None => bytes.extend(typed),
    }
    bytes
}

/// What the program hears when `text` is pasted.
///
/// Gotcha: the sign that ends a marked paste is taken out of the text, so a
/// text cannot end the mark itself and have its rest read as keys.
pub fn paste_bytes(text: &str, asked: Asked) -> Vec<u8> {
    let lines: String = text.replace("\r\n", "\r").replace('\n', "\r");
    if asked.marked_paste { format!("\x1b[200~{}\x1b[201~", lines.replace('\x1b', "")).into_bytes() } else { lines.into_bytes() }
}

/// What the mouse did, for a program that asked to hear of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAct {
    /// A button went down: 0 the left one, 1 the middle one, 2 the right one.
    Down(u8),
    Up(u8),
    /// It moved with this button down.
    Drag(u8),
    /// It moved with none down.
    Move,
    WheelUp,
    WheelDown,
}

/// What the program hears of the mouse at the letter in `column` and `line`,
/// both from 0.
pub fn mouse_bytes(act: MouseAct, column: usize, line: usize, mods: Mods, asked: Asked) -> Vec<u8> {
    let held: u8 = 4 * u8::from(mods.shift) + 8 * u8::from(mods.alt) + 16 * u8::from(mods.ctrl);
    let button: u8 = held
        + match act {
            MouseAct::Down(button) | MouseAct::Up(button) => button,
            MouseAct::Drag(button) => 32 + button,
            MouseAct::Move => 35,
            MouseAct::WheelUp => 64,
            MouseAct::WheelDown => 65,
        };
    if asked.mouse_numbers {
        let end: char = if matches!(act, MouseAct::Up(_)) { 'm' } else { 'M' };
        return format!("\x1b[<{button};{};{}{end}", column + 1, line + 1).into_bytes();
    }
    // The old form has a letter for each place, and none for one far out. A
    // lift does not say which button it was.
    let (Ok(x), Ok(y)) = (u8::try_from(column + 33), u8::try_from(line + 33)) else { return Vec::new() };
    let button: u8 = if matches!(act, MouseAct::Up(_)) { held + 3 } else { button };
    vec![0x1b, b'[', b'M', button + 32, x, y]
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL_ALT: Mods = Mods { shift: false, ctrl: true, alt: true };

    fn sent(key: Key, mods: Mods) -> String {
        String::from_utf8(key_bytes(key, mods, Asked::default())).expect("text")
    }

    #[test]
    fn letters_are_sent_as_typed() {
        assert_eq!([sent(Key::Char('a'), Mods::NONE), sent(Key::Char('A'), Mods::SHIFT), sent(Key::Char('é'), Mods::NONE), sent(Key::Char(' '), Mods::NONE)], ["a", "A", "é", " "]);
        assert_eq!([sent(Key::Char('c'), Mods::CTRL), sent(Key::Char('Z'), Mods::CTRL), sent(Key::Char(' '), Mods::CTRL), sent(Key::Char('['), Mods::CTRL), sent(Key::Char('/'), Mods::CTRL)], ["\x03", "\x1a", "\0", "\x1b", "\x1f"]);
        assert_eq!([sent(Key::Char('b'), Mods::ALT), sent(Key::Char('b'), CTRL_ALT)], ["\x1bb", "\x1b\x02"]);
        assert_eq!([sent(Key::Char('@'), CTRL_ALT), sent(Key::Char('ą'), CTRL_ALT), sent(Key::Char('å'), Mods::ALT)], ["@", "ą", "å"], "typed with AltGr, or a Mac's Option");
    }

    #[test]
    fn keys_are_sent_as_xterm_does() {
        assert_eq!([Key::Enter, Key::Backspace, Key::Tab, Key::TabBack, Key::Escape].map(|key| sent(key, Mods::NONE)), ["\r", "\x7f", "\t", "\x1b[Z", "\x1b"]);
        assert_eq!([Mods::SHIFT, Mods::ALT, Mods::CTRL].map(|mods| sent(Key::Enter, mods)), ["\x1b\r", "\x1b\r", "\n"]);
        assert_eq!([Key::Up, Key::Left, Key::Home, Key::PageDown, Key::Delete, Key::Insert].map(|key| sent(key, Mods::NONE)), ["\x1b[A", "\x1b[D", "\x1b[H", "\x1b[6~", "\x1b[3~", "\x1b[2~"]);
        assert_eq!([sent(Key::Right, Mods::CTRL), sent(Key::Up, Mods::SHIFT), sent(Key::Delete, Mods::CTRL)], ["\x1b[1;5C", "\x1b[1;2A", "\x1b[3;5~"]);
        assert_eq!([sent(Key::F(1), Mods::NONE), sent(Key::F(4), Mods::SHIFT), sent(Key::F(5), Mods::NONE), sent(Key::F(12), Mods::CTRL)], ["\x1bOP", "\x1b[1;2S", "\x1b[15~", "\x1b[24;5~"]);
        let full_screen: Asked = Asked { app_cursor: true, ..Asked::default() };
        assert_eq!([key_bytes(Key::Up, Mods::NONE, full_screen), key_bytes(Key::End, Mods::NONE, full_screen), key_bytes(Key::Up, Mods::CTRL, full_screen)], [b"\x1bOA".to_vec(), b"\x1bOF".to_vec(), b"\x1b[1;5A".to_vec()]);
    }

    /// Red when a text from a web page can end the mark and run a command.
    #[test]
    fn a_pasted_text_stays_a_text() {
        assert_eq!(paste_bytes("a\r\nb\nc", Asked::default()), b"a\rb\rc");
        let marked: Asked = Asked { marked_paste: true, ..Asked::default() };
        assert_eq!(paste_bytes("a\x1b[201~\nrm", marked), b"\x1b[200~a[201~\rrm\x1b[201~");
    }

    #[test]
    fn the_mouse_is_told_by_its_place() {
        let numbers: Asked = Asked { mouse_numbers: true, ..Asked::default() };
        let told = |act: MouseAct, asked: Asked| String::from_utf8(mouse_bytes(act, 4, 9, Mods::NONE, asked)).expect("text");
        assert_eq!([MouseAct::Down(0), MouseAct::Up(2), MouseAct::Drag(0), MouseAct::Move, MouseAct::WheelUp].map(|act| told(act, numbers)), ["\x1b[<0;5;10M", "\x1b[<2;5;10m", "\x1b[<32;5;10M", "\x1b[<35;5;10M", "\x1b[<64;5;10M"]);
        assert_eq!([MouseAct::Down(0), MouseAct::Up(0)].map(|act| told(act, Asked::default())), ["\x1b[M %*", "\x1b[M#%*"]);
        assert!(mouse_bytes(MouseAct::Down(0), 300, 0, Mods::NONE, Asked::default()).is_empty(), "too far out for the old form");
        assert_eq!(mouse_bytes(MouseAct::WheelDown, 0, 0, Mods::CTRL, numbers), b"\x1b[<81;1;1M");
    }
}
