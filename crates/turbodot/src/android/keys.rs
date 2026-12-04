//! Android's key codes as gogo's keys.

use gogo_ui::Mods;

/// One Android `KeyEvent` of a hardware or Bluetooth keyboard as a gogo
/// key press.
///
/// Navigation and editing codes map directly; a printable key is its
/// unicode char (the IME never saw it, or it would not have reached
/// dispatch).
///
/// Returns `None` for a code gogo has no meaning for.
pub fn key_from_key_event(code: i32, meta: i32, unicode: i32) -> Option<(gogo_ui::Key, Mods)> {
    const META_SHIFT: i32 = 0x1;
    const META_CTRL: i32 = 0x1000;
    let mods = Mods { shift: meta & META_SHIFT != 0, ctrl: meta & META_CTRL != 0, alt: false };
    let k = match code {
        61 => {
            if mods.shift {
                gogo_ui::Key::TabBack
            } else {
                gogo_ui::Key::Tab
            }
        }
        19 => gogo_ui::Key::Up,
        20 => gogo_ui::Key::Down,
        21 => gogo_ui::Key::Left,
        22 => gogo_ui::Key::Right,
        66 | 160 => gogo_ui::Key::Enter,
        67 => gogo_ui::Key::Backspace,
        112 => gogo_ui::Key::Delete,
        122 => gogo_ui::Key::Home,
        123 => gogo_ui::Key::End,
        _ => {
            let c = char::from_u32(u32::try_from(unicode).ok()?).filter(|c| !c.is_control())?;
            gogo_ui::Key::Char(c)
        }
    };
    Some((k, mods))
}
