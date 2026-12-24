//! Addresses: finding them, and writing them into code and data.

use crate::compiled::{self, Found};
use crate::helpers;
use crate::message::LinkKind;

/// A function or a static rustc compiled into the program. The player's own
/// helpers can stand in for one of std's (`helpers::rinko_caught`).
pub fn find_compiled(symbol: &str) -> Option<Found> {
    compiled::find(symbol).or_else(|| helpers::find(symbol))
}

/// A function or a static with a C name: the player's own first, then what was
/// compiled into the program, then the system's.
pub fn find_foreign(name: &str) -> Option<Found> {
    helpers::find(name).or_else(|| compiled::find(name)).or_else(|| Some(Found { address: address_in_libraries(name)?, is_function: true }))
}

/// Loads a library by the name `#[link(name = "…")]` has for it. Returns
/// whether it is there: one that rustc links into a program instead is not.
pub fn load_library(name: &str) -> bool {
    file_names(name).iter().any(|file| is_loaded(file))
}

#[cfg(windows)]
fn file_names(name: &str) -> [String; 1] {
    [format!("{name}.dll")]
}

#[cfg(target_vendor = "apple")]
fn file_names(name: &str) -> [String; 2] {
    [format!("lib{name}.dylib"), format!("/System/Library/Frameworks/{name}.framework/{name}")]
}

#[cfg(not(any(windows, target_vendor = "apple")))]
fn file_names(name: &str) -> [String; 1] {
    [format!("lib{name}.so")]
}

#[cfg(windows)]
fn is_loaded(file: &str) -> bool {
    let file: Vec<u16> = file.encode_utf16().chain([0]).collect();
    // SAFETY: the name ends with a 0. The library's own start code runs, as it
    // would at the start of the program.
    unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(file.as_ptr()) != 0 }
}

#[cfg(unix)]
fn is_loaded(file: &str) -> bool {
    let Ok(file) = std::ffi::CString::new(file) else { return false };
    // SAFETY: the name ends with a 0. The library's own start code runs, as it
    // would at the start of the program.
    unsafe { !libc::dlopen(file.as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL).is_null() }
}

/// Looks in every library the program has loaded.
#[cfg(windows)]
fn address_in_libraries(name: &str) -> Option<usize> {
    use std::ffi::CString;

    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::GetProcAddress;
    use windows_sys::Win32::System::ProcessStatus::K32EnumProcessModules;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let name: CString = CString::new(name).ok()?;
    let mut libraries: Vec<HMODULE> = Vec::new();
    let mut needed_bytes: u32 = 0;
    // The first round asks how many there are.
    // SAFETY: the list is as long as is said.
    while unsafe { K32EnumProcessModules(GetCurrentProcess(), libraries.as_mut_ptr(), size_of_val(libraries.as_slice()) as u32, &mut needed_bytes) } != 0 {
        let count: usize = needed_bytes as usize / size_of::<HMODULE>();
        if count <= libraries.len() {
            libraries.truncate(count);
            break;
        }
        libraries.resize(count, 0);
    }
    // SAFETY: the libraries are loaded, and the name ends with a 0.
    libraries.into_iter().find_map(|library| unsafe { GetProcAddress(library, name.as_ptr().cast()) }).map(|function| function as usize)
}

/// Looks in every library the program has loaded.
#[cfg(unix)]
fn address_in_libraries(name: &str) -> Option<usize> {
    let name = std::ffi::CString::new(name).ok()?;
    // SAFETY: the name ends with a 0.
    let address: usize = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) } as usize;
    (address != 0).then_some(address)
}

/// The address does not fit in the bits the instruction has for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooFar;

/// Writes `target` into the link at `at` in `bytes`, which will run or be read
/// at `address`.
pub fn write_link(bytes: &mut [u8], at: usize, address: usize, kind: LinkKind, target: usize) -> Result<(), TooFar> {
    let place: usize = address + at;
    match kind {
        LinkKind::Absolute64 => bytes[at..][..8].copy_from_slice(&(target as u64).to_le_bytes()),
        LinkKind::Relative32 => {
            let distance: i32 = i32::try_from(target.wrapping_sub(place) as isize).map_err(|_| TooFar)?;
            bytes[at..][..4].copy_from_slice(&distance.to_le_bytes());
        }
        // The distance in instructions, in the low 26 bits.
        LinkKind::ArmCall26 => {
            let distance: isize = target.wrapping_sub(place) as isize;
            set_bits(bytes, at, 0, signed_bits(distance >> 2, 26)?);
        }
        // The distance in pages: 2 low bits at 29, 19 high ones at 5.
        LinkKind::ArmPage21 => {
            let pages: u32 = signed_bits((target as isize >> 12) - (place as isize >> 12), 21)?;
            set_bits(bytes, at, 29, pages & 3);
            set_bits(bytes, at, 5, pages >> 2);
        }
        LinkKind::ArmLow12 => set_bits(bytes, at, 10, target as u32 & 0xfff),
    }
    Ok(())
}

/// Puts zeros where `write_link` wrote: the bytes are as Rinko sent them.
pub fn clear_link(bytes: &mut [u8], at: usize, kind: LinkKind) {
    let kept_bits: u32 = match kind {
        LinkKind::Absolute64 | LinkKind::Relative32 => return bytes[at..][..link_bytes(kind)].fill(0),
        LinkKind::ArmCall26 => !((1 << 26) - 1),
        LinkKind::ArmPage21 => !(3 << 29 | ((1 << 19) - 1) << 5),
        LinkKind::ArmLow12 => !(0xfff << 10),
    };
    let instruction: &mut [u8] = &mut bytes[at..][..4];
    let was: u32 = u32::from_le_bytes([instruction[0], instruction[1], instruction[2], instruction[3]]);
    instruction.copy_from_slice(&(was & kept_bits).to_le_bytes());
}

/// How long a link is. A link past its function's end would write into the
/// next one.
pub fn link_bytes(kind: LinkKind) -> usize {
    if kind == LinkKind::Absolute64 { 8 } else { 4 }
}

/// Whether the link is a call, and not the address of what it leads to.
pub fn is_call(kind: LinkKind) -> bool {
    matches!(kind, LinkKind::Relative32 | LinkKind::ArmCall26)
}

fn signed_bits(value: isize, count: u32) -> Result<u32, TooFar> {
    let limit: isize = 1 << (count - 1);
    if (-limit..limit).contains(&value) { Ok(value as u32 & ((1 << count) - 1)) } else { Err(TooFar) }
}

/// Adds bits to an instruction that has zeros there.
fn set_bits(bytes: &mut [u8], at: usize, shift: u32, bits: u32) {
    let instruction: &mut [u8] = &mut bytes[at..][..4];
    let was: u32 = u32::from_le_bytes([instruction[0], instruction[1], instruction[2], instruction[3]]);
    instruction.copy_from_slice(&(was | bits << shift).to_le_bytes());
}

/// A jump to anywhere, for a call that can't reach that far itself.
pub const FAR_JUMP_BYTES: usize = 16;

pub fn far_jump(to: usize) -> [u8; FAR_JUMP_BYTES] {
    let mut code: [u8; FAR_JUMP_BYTES] = [0xcc; FAR_JUMP_BYTES];
    let at: usize = if cfg!(target_arch = "aarch64") {
        // `ldr x16, 8 bytes on; br x16`
        code[..8].copy_from_slice(&[0x50, 0x00, 0x00, 0x58, 0x00, 0x02, 0x1f, 0xd6]);
        8
    } else {
        // `jmp [rip + 0]`
        code[..6].copy_from_slice(&[0xff, 0x25, 0, 0, 0, 0]);
        6
    };
    code[at..][..8].copy_from_slice(&(to as u64).to_le_bytes());
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn written(instruction: u32, address: usize, kind: LinkKind, target: usize) -> Result<u32, TooFar> {
        let mut bytes: [u8; 4] = instruction.to_le_bytes();
        write_link(&mut bytes, 0, address, kind, target).map(|()| u32::from_le_bytes(bytes))
    }

    #[test]
    fn a_link_is_cleared_and_the_rest_of_its_instruction_stays() {
        let instructions: [(u32, LinkKind); 4] = [(0x9400_0000, LinkKind::ArmCall26), (0x9000_001f, LinkKind::ArmPage21), (0x9100_03ff, LinkKind::ArmLow12), (0, LinkKind::Relative32)];
        for (instruction, kind) in instructions {
            let mut bytes: [u8; 4] = instruction.to_le_bytes();
            write_link(&mut bytes, 0, 0x10_0000, kind, 0x7_8abc).unwrap();
            assert_ne!(u32::from_le_bytes(bytes), instruction);
            clear_link(&mut bytes, 0, kind);
            assert_eq!(u32::from_le_bytes(bytes), instruction);
        }
    }

    /// Against what an assembler makes of the same instructions.
    #[test]
    fn arm_instructions_get_their_address() {
        assert_eq!(written(0x9400_0000, 0x10000, LinkKind::ArmCall26, 0x10040), Ok(0x9400_0010));
        assert_eq!(written(0x9400_0000, 0x10000, LinkKind::ArmCall26, 0xfffc), Ok(0x97ff_ffff));
        assert_eq!(written(0x9400_0000, 0, LinkKind::ArmCall26, 1 << 27), Err(TooFar));
        // `adrp x0, #0x5000`, `adrp x0, #-0x1000`
        assert_eq!(written(0x9000_0000, 0x10ff8, LinkKind::ArmPage21, 0x15008), Ok(0xb000_0020));
        assert_eq!(written(0x9000_0000, 0x10ff8, LinkKind::ArmPage21, 0xfff0), Ok(0xf0ff_ffe0));
        // `add x0, x0, #0x468`
        assert_eq!(written(0x9100_0000, 0, LinkKind::ArmLow12, 0x7468), Ok(0x9111_a000));
    }

    #[test]
    fn a_distance_that_does_not_fit_is_an_error() {
        assert_eq!(written(0, 0x1_0000_0000, LinkKind::Relative32, 0x1_0000_0010), Ok(0x10));
        assert_eq!(written(0, 0x1_0000_0000, LinkKind::Relative32, 0xffff_fff0), Ok(0xffff_fff0));
        assert_eq!(written(0, 0x1_0000_0000, LinkKind::Relative32, 0x2_0000_0000), Err(TooFar));
    }

    #[test]
    fn the_systems_functions_are_found_by_name() {
        assert!(address_in_libraries(if cfg!(windows) { "GetTickCount64" } else { "getpid" }).is_some());
        assert_eq!(address_in_libraries("rinko_has_no_such_function"), None);
    }
}
