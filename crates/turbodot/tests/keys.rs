//! Android's key codes as gogo's keys (`android/keys.rs`): what a
//! hardware or Bluetooth keyboard's key reaches a page as.

use gogo_ui::{Key, Mods};
use turbodot::android::keys::key_from_key_event;

// Android KeyEvent meta state bits.
const META_SHIFT: i32 = 0x1;
const META_CTRL: i32 = 0x1000;

#[test]
fn navigation_and_editing_keys_map_and_a_printable_key_is_its_char() {
    let plain: Mods = Mods::NONE;
    assert_eq!(key_from_key_event(61, 0, 0), Some((Key::Tab, plain)));
    assert_eq!(key_from_key_event(61, META_SHIFT, 0), Some((Key::TabBack, Mods { shift: true, ..plain })), "Shift+Tab goes back");
    for (code, key) in [(19, Key::Up), (20, Key::Down), (21, Key::Left), (22, Key::Right), (66, Key::Enter), (160, Key::Enter), (67, Key::Backspace), (112, Key::Delete), (122, Key::Home), (123, Key::End)] {
        assert_eq!(key_from_key_event(code, 0, 0), Some((key, plain)), "code {code}");
    }
    assert_eq!(key_from_key_event(29, META_CTRL, 'a' as i32), Some((Key::Char('a'), Mods { ctrl: true, ..plain })), "a letter is its char, Ctrl kept");
    assert_eq!(key_from_key_event(29, 0, 0), None, "a key with no char and no meaning is nothing");
    assert_eq!(key_from_key_event(29, 0, -1), None, "nor is a char that is no char");
}
