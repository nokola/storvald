//! The names of what rustc compiled into the player.
//!
//! Live code calls a compiled function by its symbol, `_RNvNtCs…`, which
//! nothing but rustc can work out. So the player's build reads the symbols
//! from the compiled crates and keeps each beside the path a person would
//! write: `core::panicking::panic_fmt`. The same symbols go into a table in
//! the player, with their addresses.

use std::fs;
use std::io;
use std::path::Path;

use object::read::archive::ArchiveFile;
use object::write::{Object, Relocation, Symbol as ObjectSymbol, SymbolSection};
use object::{BinaryFormat, Object as _, ObjectSection as _, ObjectSymbol as _, RelocationEncoding, RelocationFlags, RelocationKind, SectionKind, SymbolFlags, SymbolKind, SymbolScope};
use rinko_player::compiled::{TABLE_NAME, hash_of};
use rinko_player::helpers::STAND_INS;

/// A function or a static other crates can reach.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Symbol {
    pub name: String,
    pub is_function: bool,
}

/// The compiled functions and statics by their paths.
pub struct Compiled {
    /// Lines of a path, a tab and a symbol, sorted.
    text: String,
    /// Where each line starts.
    lines: Vec<u32>,
}

impl Compiled {
    /// Reads the file `write_names` wrote.
    pub fn read(path: &Path) -> io::Result<Compiled> {
        let text: String = fs::read_to_string(path)?;
        let lines: Vec<u32> = text.split_inclusive('\n').scan(0, |at, line| { let start: u32 = *at; *at += line.len() as u32; Some(start) }).collect();
        Ok(Compiled { text, lines })
    }

    /// The symbol of a function or a static. `path`: as rustc-demangle writes
    /// it without hashes, `<alloc::string::String as core::fmt::Write>::write_str`.
    ///
    /// `None` too when two have that path: then nobody knows which is meant.
    pub fn find(&self, path: &str) -> Option<&str> {
        let first: usize = self.lines.partition_point(|line| self.line_at(*line).0 < path);
        let mut found = self.lines[first..].iter().map(|line| self.line_at(*line)).take_while(|(found, _)| *found == path);
        let (_, symbol) = found.next()?;
        found.next().is_none().then_some(symbol)
    }

    /// How many there are, those of the same path too.
    pub fn count(&self) -> usize {
        self.lines.len()
    }

    /// Path and symbol of all.
    pub fn all(&self) -> impl Iterator<Item = (&str, &str)> {
        self.lines.iter().map(|line| self.line_at(*line))
    }

    fn line_at(&self, start: u32) -> (&str, &str) {
        let line: &str = &self.text[start as usize..];
        line[..line.find('\n').unwrap_or(line.len())].split_once('\t').unwrap_or_default()
    }
}

impl crate::world::Compiled for Compiled {
    fn symbol(&self, name: &str) -> Option<&str> {
        self.find(name)
    }
}

/// Writes the symbols with their paths, for `Compiled::read`.
pub fn write_names(symbols: &[Symbol], path: &Path) -> io::Result<()> {
    let mut lines: Vec<(String, &str)> = symbols.iter().map(|symbol| (path_of(&symbol.name), symbol.name.as_str())).filter(|(path, _)| STAND_INS.iter().all(|(replaced, _)| replaced != path)).collect();
    lines.extend(STAND_INS.map(|(path, helper)| (path.to_owned(), helper)));
    lines.sort_unstable();
    fs::write(path, lines.iter().flat_map(|(path, symbol)| [path, "\t", symbol, "\n"]).collect::<String>())
}

/// `_RNvNtCshash_4core9panicking9panic_fmt` as `core::panicking::panic_fmt`.
fn path_of(symbol: &str) -> String {
    format!("{:#}", rustc_demangle::demangle(symbol))
}

/// What an rlib defines for other crates, but for what is generic.
pub fn symbols_in(rlib: &Path) -> Result<Vec<Symbol>, String> {
    let bytes: Vec<u8> = fs::read(rlib).map_err(|error| format!("can't read `{}`: {error}", rlib.display()))?;
    let broken = |error: object::Error| format!("can't read `{}`: {error}", rlib.display());
    let archive: ArchiveFile<'_> = ArchiveFile::parse(&*bytes).map_err(broken)?;
    let mut symbols: Vec<Symbol> = Vec::new();
    for member in archive.members() {
        let member: &[u8] = member.map_err(broken)?.data(&*bytes).map_err(broken)?;
        // The other members are rustc's own notes and lists of a DLL's
        // functions.
        if let Ok(object) = object::File::parse(member) {
            symbols.extend(object.symbols().filter_map(|symbol| for_live_code(&object, &symbol)));
        }
    }
    Ok(symbols)
}

fn for_live_code(object: &object::File<'_>, symbol: &object::Symbol<'_, '_>) -> Option<Symbol> {
    if !symbol.is_global() || symbol.is_undefined() {
        return None;
    }
    let section = symbol.section_index().and_then(|index| object.section_by_index(index).ok());
    // A thread-local has an address in each thread, not one. Where rustc lets
    // other crates use it, there is a function too that gives the address:
    // `path::NAME::{shim:tls#0}`.
    if section.as_ref().is_some_and(|section| section.kind() == SectionKind::Tls || section.name().is_ok_and(|name| name.starts_with(".tls"))) {
        return None;
    }
    // Windows lists a function that another may replace (`__udivti3`) without
    // its section.
    let is_function: bool = section.is_none_or(|section| section.kind() == SectionKind::Text);
    let name: &str = symbol.name().ok()?;
    // macOS puts a `_` before every name.
    let name: &str = if object.format() == BinaryFormat::MachO { name.strip_prefix('_')? } else { name };
    is_wanted(name).then(|| Symbol { name: name.to_owned(), is_function })
}

/// Rust's own names but for generic functions, which Rinko makes from source
/// for the types at hand. And C's names: `#[no_mangle]`, and C libraries that
/// are part of a crate.
fn is_wanted(name: &str) -> bool {
    match name.strip_prefix("_R") {
        // rustc gives a part it moved between two objects a second dot.
        Some(rust) => !rust.starts_with('I') && !rust.contains('.'),
        // The way into a DLL: its functions are found by their own names.
        None if name.starts_with("__imp_") || name.contains("IMPORT_DESCRIPTOR") => false,
        None => name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_') && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_'),
    }
}

/// An object file with the table `rinko_player::compiled` reads: linked into
/// the player, it keeps every one of the symbols in there.
///
/// `symbols`: no two of one name.
pub fn table_object(symbols: &[Symbol]) -> Result<Vec<u8>, String> {
    let mut sorted: Vec<(bool, u64, &str)> = symbols.iter().map(|symbol| (!symbol.is_function, hash_of(&symbol.name), symbol.name.as_str())).collect();
    sorted.sort_unstable();
    if let Some([(.., first), (.., second)]) = sorted.array_windows().find(|[first, second]| (first.0, first.1) == (second.0, second.1)) {
        return Err(format!("`{first}` and `{second}` have the same hash"));
    }
    let function_count: usize = sorted.partition_point(|(is_static, ..)| !is_static);

    let mut object: Object<'_> = Object::new(native_format(), native_architecture(), object::Endianness::Little);
    let section = object.section_id(object::write::StandardSection::ReadOnlyDataWithRel);
    let mut table: Vec<u8> = Vec::with_capacity(16 * (sorted.len() + 1));
    table.extend_from_slice(&(function_count as u64).to_le_bytes());
    table.extend_from_slice(&((sorted.len() - function_count) as u64).to_le_bytes());
    for (is_static, name_hash, name) in &sorted {
        let symbol = object.add_symbol(ObjectSymbol { name: name.as_bytes().to_vec(), value: 0, size: 0, kind: if *is_static { SymbolKind::Data } else { SymbolKind::Text }, scope: SymbolScope::Unknown, weak: false, section: SymbolSection::Undefined, flags: SymbolFlags::None });
        table.extend_from_slice(&name_hash.to_le_bytes());
        let flags: RelocationFlags = RelocationFlags::Generic { kind: RelocationKind::Absolute, encoding: RelocationEncoding::Generic, size: 64 };
        object.add_relocation(section, Relocation { offset: table.len() as u64, symbol, addend: 0, flags }).map_err(|error| error.to_string())?;
        table.extend_from_slice(&[0; 8]);
    }
    let size: u64 = table.len() as u64;
    object.section_mut(section).set_data(table, 16);
    object.add_symbol(ObjectSymbol { name: TABLE_NAME.into(), value: 0, size, kind: SymbolKind::Data, scope: SymbolScope::Linkage, weak: false, section: SymbolSection::Section(section), flags: SymbolFlags::None });
    object.write().map_err(|error| error.to_string())
}

fn native_format() -> BinaryFormat {
    if cfg!(windows) {
        BinaryFormat::Coff
    } else if cfg!(target_vendor = "apple") {
        BinaryFormat::MachO
    } else {
        BinaryFormat::Elf
    }
}

fn native_architecture() -> object::Architecture {
    if cfg!(target_arch = "aarch64") { object::Architecture::Aarch64 } else { object::Architecture::X86_64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(name: &str) -> Symbol {
        Symbol { name: name.to_owned(), is_function: true }
    }

    #[test]
    fn a_path_two_symbols_share_has_no_answer() {
        let file = std::env::temp_dir().join(format!("rinko-names-{}.txt", std::process::id()));
        // `first::run`, then `twice::run` of two versions of one crate, then
        // what the player has its own function for.
        let symbols = ["_RNvCs1_5first3run", "_RNvCs1_5twice3run", "_RNvCs2_5twice3run", "_RNvNvNtCs1_3std9panicking12catch_unwind7cleanup", "c_name"].map(symbol);
        write_names(&symbols, &file).unwrap();
        let compiled: Compiled = Compiled::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        assert_eq!(compiled.find("first::run"), Some("_RNvCs1_5first3run"));
        assert_eq!(compiled.find("twice::run"), None);
        assert_eq!(compiled.find("first"), None);
        assert_eq!(compiled.find("zebra"), None);
        assert_eq!(compiled.find("c_name"), Some("c_name"));
        assert_eq!(compiled.find("std::panicking::catch_unwind::cleanup"), Some("rinko_caught"));
    }

    #[test]
    fn generic_functions_and_the_linkers_own_names_are_left_out() {
        for wanted in ["_RNvCs1_5first3run", "_RNSNvCs1_5first3KEY3tls", "memcpy", "__udivti3"] {
            assert!(is_wanted(wanted), "{wanted}");
        }
        for unwanted in ["_RINvCs1_5first3runhE", "_RNvCs1_5first3run.llvm.12", "__imp_memcpy", "__IMPORT_DESCRIPTOR_ntdll", "??_C@_01", "__real@3f800000", "$unwind$x", ""] {
            assert!(!is_wanted(unwanted), "{unwanted}");
        }
    }
}
