//! Functions in the player that give a compiled thread-local's address in the
//! thread that calls them, one for each.
//!
//! Needed on Linux and macOS: there rustc's code goes to a thread-local of
//! another crate by itself, and the symbol says only which one it is. On Windows
//! rustc makes such a function (`{shim:tls#0}`), and live code calls that.

use object::write::{Object, Relocation, Symbol, SymbolId, SymbolSection};
use object::{Architecture, BinaryFormat, RelocationFlags, SymbolFlags, SymbolKind, SymbolScope, elf, macho};

/// Machine code that returns the address.
struct Code {
    bytes: &'static [u8],
    /// Where the linker writes which thread-local it is.
    links: &'static [(u64, RelocationFlags)],
}

/// The thread-locals of a program are at a fixed distance from where `fs`
/// points.
const LINUX_X64: Code = Code {
    bytes: &[
        0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, // mov rax, fs:0
        0x48, 0x8d, 0x80, 0, 0, 0, 0, // lea rax, [rax + distance]
        0xc3, // ret
    ],
    links: &[(12, RelocationFlags::Elf { r_type: elf::R_X86_64_TPOFF32 })],
};

/// Each has a descriptor, whose first word is a function that takes the
/// descriptor and returns the address.
const MAC_ARM64: Code = Code {
    bytes: &[
        0xfd, 0x7b, 0xbf, 0xa9, // stp x29, x30, [sp, #-16]!
        0xfd, 0x03, 0x00, 0x91, // mov x29, sp
        0x00, 0x00, 0x00, 0x90, // adrp x0, descriptor
        0x00, 0x00, 0x40, 0xf9, // ldr x0, [x0, descriptor]
        0x08, 0x00, 0x40, 0xf9, // ldr x8, [x0]
        0x00, 0x01, 0x3f, 0xd6, // blr x8
        0xfd, 0x7b, 0xc1, 0xa8, // ldp x29, x30, [sp], #16
        0xc0, 0x03, 0x5f, 0xd6, // ret
    ],
    links: &[
        (8, RelocationFlags::MachO { r_type: macho::ARM64_RELOC_TLVP_LOAD_PAGE21, r_pcrel: true, r_length: 2 }),
        (12, RelocationFlags::MachO { r_type: macho::ARM64_RELOC_TLVP_LOAD_PAGEOFF12, r_pcrel: false, r_length: 2 }),
    ],
};

/// `None`: rustc makes them, or Rinko can't.
fn code_for(format: BinaryFormat, architecture: Architecture) -> Option<&'static Code> {
    match (format, architecture) {
        (BinaryFormat::Elf, Architecture::X86_64) => Some(&LINUX_X64),
        (BinaryFormat::MachO, Architecture::Aarch64) => Some(&MAC_ARM64),
        _ => None,
    }
}

/// Whether `add` can make them for the system of such an object file.
pub fn can_add(format: BinaryFormat, architecture: Architecture) -> bool {
    code_for(format, architecture).is_some()
}

/// The symbol of the function for this thread-local.
pub fn name_of(thread_local: &str) -> String {
    format!("rinko_address_of_{thread_local}")
}

/// Puts the function for a thread-local of another object file into this one.
pub fn add(object: &mut Object<'_>, thread_local: &str) -> Result<SymbolId, String> {
    let code: &Code = code_for(object.format(), object.architecture()).ok_or("no thread-locals on this system")?;
    add_code(object, code, thread_local)
}

fn add_code(object: &mut Object<'_>, code: &Code, thread_local: &str) -> Result<SymbolId, String> {
    let undefined = Symbol { name: thread_local.into(), value: 0, size: 0, kind: SymbolKind::Tls, scope: SymbolScope::Unknown, weak: false, section: SymbolSection::Undefined, flags: SymbolFlags::None };
    let thread_local_symbol: SymbolId = object.add_symbol(undefined);
    let section = object.section_id(object::write::StandardSection::Text);
    let start: u64 = object.append_section_data(section, code.bytes, 16);
    for (at, flags) in code.links {
        object.add_relocation(section, Relocation { offset: start + at, symbol: thread_local_symbol, addend: 0, flags: *flags }).map_err(|why| why.to_string())?;
    }
    let function = Symbol { name: name_of(thread_local).into(), value: start, size: code.bytes.len() as u64, kind: SymbolKind::Text, scope: SymbolScope::Linkage, weak: false, section: SymbolSection::Section(section), flags: SymbolFlags::None };
    Ok(object.add_symbol(function))
}

#[cfg(test)]
mod tests {
    use object::{Endianness, Object as _, ObjectSection as _, ObjectSymbol as _, RelocationTarget};

    use super::*;

    #[test]
    fn the_linker_is_told_which_thread_local_each_function_is_for() {
        for (code, format, architecture, before) in [(&LINUX_X64, BinaryFormat::Elf, Architecture::X86_64, ""), (&MAC_ARM64, BinaryFormat::MachO, Architecture::Aarch64, "_")] {
            let mut written: Object<'_> = Object::new(format, architecture, Endianness::Little);
            for name in ["first", "second"] {
                add_code(&mut written, code, name).unwrap();
            }
            let bytes: Vec<u8> = written.write().unwrap();
            let read = object::File::parse(&*bytes).unwrap();
            let start: u64 = read.symbols().find(|symbol| symbol.name() == Ok(&format!("{before}rinko_address_of_second"))).unwrap().address();
            let text = read.sections().find(|section| section.kind() == object::SectionKind::Text).unwrap();
            let links: Vec<(u64, String)> = text
                .relocations()
                .map(|(at, link)| {
                    let RelocationTarget::Symbol(target) = link.target() else { panic!("{link:?}") };
                    (at, read.symbol_by_index(target).unwrap().name().unwrap().to_string())
                })
                .filter(|(at, _)| *at >= start)
                .collect();
            let mut wanted: Vec<(u64, String)> = code.links.iter().map(|(at, _)| (start + at, format!("{before}second"))).collect();
            wanted.sort();
            let mut links = links;
            links.sort();
            assert_eq!(links, wanted);
        }
    }
}
