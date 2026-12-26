//! The names of what rustc compiled into the player.
//!
//! Live code calls a compiled function by its symbol, `_RNvNtCs…`, which
//! nothing but rustc can work out. So the player's build reads the symbols
//! from the compiled crates and keeps each beside the path a person would
//! write: `core::panicking::panic_fmt`. The same symbols go into a table in
//! the player, with their addresses.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::Path;

use object::read::archive::ArchiveFile;
use object::write::{Object, Relocation, Symbol as ObjectSymbol, SymbolSection};
use object::{BinaryFormat, Object as _, ObjectSection as _, ObjectSymbol as _, RelocationEncoding, RelocationFlags, RelocationKind, SectionKind, SymbolFlags, SymbolKind, SymbolScope};
use rayon::prelude::*;
use rinko_player::compiled::{TABLE_NAME, hash_of};
use rinko_player::helpers::REPLACED;

use crate::thread_addresses;
use crate::world::numbered;

/// A function or a static other crates can reach.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Symbol {
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Function,
    Static,
    /// Has an address in each thread: `thread_addresses` makes a function that
    /// gives it.
    ThreadLocal,
}

/// The compiled functions and statics by their paths.
#[derive(PartialEq, Eq)]
pub struct Compiled {
    /// Lines of a path, a tab and a symbol, sorted. Another tab, where the line
    /// before has the same function, made by another crate.
    text: String,
    /// Where each line starts.
    lines: Vec<u32>,
}

impl Compiled {
    /// Reads the file `write_names` wrote.
    pub fn read(path: &Path) -> io::Result<Compiled> {
        Ok(Compiled::of(fs::read_to_string(path)?))
    }

    fn of(text: String) -> Compiled {
        let lines: Vec<u32> = text.split_inclusive('\n').scan(0, |at, line| { let start: u32 = *at; *at += line.len() as u32; Some(start) }).collect();
        Compiled { text, lines }
    }

    /// What a player has that lacks these crates, and is the same otherwise. By the
    /// names that source has for them: all versions of each.
    pub fn without(&self, crates: &[String]) -> Compiled {
        let names: Vec<String> = crates.iter().map(|name| name_in_symbol(name)).collect();
        let is_of_one = |symbol: &str| names.iter().any(|name| names_crate(symbol, name));
        let mut text = String::with_capacity(self.text.len());
        // The path of a line that is gone, up to the next line that stands alone.
        let mut gone: Option<&str> = None;
        for (path, symbol, is_same) in self.lines.iter().map(|line| self.line_at(*line)) {
            gone = gone.filter(|gone| is_same && *gone == path);
            if is_of_one(symbol) {
                gone = if is_same { gone } else { Some(path) };
                continue;
            }
            // The next one takes its place.
            write_line(&mut text, path, symbol, is_same && gone.take().is_none());
        }
        Compiled::of(text)
    }

    /// The symbol of a function or a static. `path`: as rustc-demangle writes
    /// it without hashes, with the version of each crate that is not Rust's:
    /// `<app@0.1.0::Title as core::fmt::Write>::write_str`.
    ///
    /// `None` too when two have that path: then nobody knows which is meant.
    pub fn find(&self, path: &str) -> Option<&str> {
        let first: usize = self.lines.partition_point(|line| self.line_at(*line).0 < path);
        let mut found = self.lines[first..].iter().map(|line| self.line_at(*line)).take_while(|(found, ..)| *found == path);
        let (_, symbol, _) = found.next()?;
        found.all(|(.., is_same)| is_same).then_some(symbol)
    }

    /// How many there are, those of the same path and of other makers too.
    pub fn count(&self) -> usize {
        self.lines.len()
    }

    /// Path and symbol of all.
    pub fn all(&self) -> impl Iterator<Item = (&str, &str)> {
        self.lines.iter().map(|line| self.line_at(*line)).map(|(path, symbol, _)| (path, symbol))
    }

    /// Path, symbol, and whether it is the function of the line before.
    fn line_at(&self, start: u32) -> (&str, &str, bool) {
        let line: &str = &self.text[start as usize..];
        let (path, symbol) = line[..line.find('\n').unwrap_or(line.len())].split_once('\t').unwrap_or_default();
        symbol.strip_suffix('\t').map_or((path, symbol, false), |symbol| (path, symbol, true))
    }
}

impl crate::world::Compiled for Compiled {
    fn symbol(&self, name: &str) -> Option<&str> {
        self.find(name)
    }

    fn crate_number(&self, name: &str) -> Option<u64> {
        let start: String = format!("{name}::");
        let first: usize = self.lines.partition_point(|line| self.line_at(*line).0 < start.as_str());
        let (path, symbol, _) = self.line_at(*self.lines.get(first)?);
        let (name, _) = name.split_once('@').unwrap_or((name, ""));
        path.starts_with(&start).then(|| crate_number_in(symbol, name))?
    }
}

/// Writes the symbols with their paths, for `Compiled::read`.
pub fn write_names(crates: &[Rlib], path: &Path) -> io::Result<()> {
    let versions: Versions<'_> = versions_of(crates);
    let mut lines: Vec<(String, Cow<'_, str>)> = crates.par_iter().flat_map_iter(|rlib| &rlib.symbols).map(|symbol| (path_in_table(symbol, &versions), name_in_table(symbol))).collect();
    lines.retain(|(path, _)| REPLACED.iter().all(|(replaced, _)| replaced != path));
    lines.extend(REPLACED.map(|(path, helper)| (path.to_owned(), helper.into())));
    lines.par_sort_unstable();
    lines.dedup();
    let mut text = String::new();
    let mut last: (&str, &str) = Default::default();
    for (path, symbol) in &lines {
        // Several crates can have made the same function.
        let is_same: bool = last.0 == path && without_maker(last.1, path, &versions) == without_maker(symbol, path, &versions);
        write_line(&mut text, path, symbol, is_same);
        if !is_same {
            last = (path, symbol);
        }
    }
    fs::write(path, text)
}

/// `is_same`: see `Compiled::line_at`.
fn write_line(to: &mut String, path: &str, symbol: &str, is_same: bool) {
    [path, "\t", symbol, if is_same { "\t\n" } else { "\n" }].into_iter().for_each(|part| to.push_str(part));
}

/// The version of each crate that has one, by its name and the number rustc
/// gave it.
type Versions<'a> = HashMap<(&'a str, String), &'a str>;

fn versions_of(crates: &[Rlib]) -> Versions<'_> {
    // A crate's symbols name it, and other crates.
    let mut numbers: Vec<(&Rlib, HashSet<String>)> = crates
        .par_iter()
        .filter(|rlib| rlib.version.is_some())
        .map(|rlib| (rlib, rlib.symbols.iter().flat_map(|symbol| crates_in(&symbol.name).1).filter(|(_, name, _)| *name == rlib.name).map(|(.., number)| number).collect()))
        .collect();
    // Two numbers: the crate uses another version of itself. Which is its own
    // is clear when the other one's rlib was looked at.
    numbers.sort_by_key(|(_, numbers)| numbers.len());
    let mut versions: Versions<'_> = HashMap::new();
    for (rlib, numbers) in numbers {
        let mut own = numbers.into_iter().filter(|number| !versions.contains_key(&(rlib.name.as_str(), number.clone())));
        if let (Some(number), None, Some(version)) = (own.next(), own.next(), &rlib.version) {
            versions.insert((&rlib.name, number), version);
        }
    }
    versions
}

/// The number `hash` stands for in `_RNvNtCshash_4core9panicking9panic_fmt`:
/// digits, small and large letters, and `_` after 0, 1 and so on.
fn crate_number_in(symbol: &str, name: &str) -> Option<u64> {
    let (before, _) = symbol.split_once(&name_in_symbol(name))?;
    number_before(before)
}

/// Whether a crate with this `name_in_symbol` has to do with the symbol: the item
/// is its own, has a type of it, or was made by it.
fn names_crate(symbol: &str, name: &str) -> bool {
    symbol.match_indices(name).any(|(at, _)| number_before(&symbol[..at]).is_some())
}

/// Of a crate: `_4core`.
fn name_in_symbol(name: &str) -> String {
    format!("_{}{}{name}", name.len(), if name.starts_with('_') { "_" } else { "" })
}

/// `before`: the symbol up to the crate's name.
fn number_before(before: &str) -> Option<u64> {
    let (_, digits) = before.rsplit_once("Cs")?;
    number_behind_s(digits)
}

/// The number `digits` stand for between an `s` and a `_`.
fn number_behind_s(digits: &str) -> Option<u64> {
    let number: u64 = digits.bytes().try_fold(0_u64, |number, digit| {
        let digit: u8 = match digit {
            b'0'..=b'9' => digit - b'0',
            b'a'..=b'z' => digit - b'a' + 10,
            b'A'..=b'Z' => digit - b'A' + 36,
            _ => return None,
        };
        number.checked_mul(62)?.checked_add(u64::from(digit))
    })?;
    // No digits are 0, and `s_` without them is 1 already.
    number.checked_add(if digits.is_empty() { 1 } else { 2 })
}

/// The symbol's path (`path_of`), and which it is of several statics of one
/// name in a function: nothing in the path itself says so. Of a thread-local:
/// the path of the function that gives its address, as rustc calls it where it
/// makes one.
fn path_in_table(symbol: &Symbol, versions: &Versions<'_>) -> String {
    let path: String = path_of(&symbol.name, versions);
    match symbol.kind {
        Kind::Function => path,
        Kind::Static => numbered(path, static_number(&symbol.name)),
        Kind::ThreadLocal => numbered(path, static_number(&symbol.name)) + "::{shim:tls#0}",
    }
}

/// What live code links to.
fn name_in_table(symbol: &Symbol) -> Cow<'_, str> {
    match symbol.kind {
        Kind::Function | Kind::Static => symbol.name.as_str().into(),
        Kind::ThreadLocal => thread_addresses::name_of(&symbol.name).into(),
    }
}

/// How many items of its name rustc came to before it in the same function: it
/// writes `s_` before the second one's name, and `s0_` before the third one's.
fn static_number(symbol: &str) -> u64 {
    let path_in = |symbol: &str| rustc_demangle::try_demangle(symbol).ok().map(|symbol| format!("{symbol:#}"));
    let Some(path) = path_in(symbol) else { return 0 };
    let name: &str = path.rsplit("::").next().unwrap_or_default();
    let between: &str = if name.starts_with('_') { "_" } else { "" };
    let name: String = format!("{}{between}{name}", name.len());
    let Some(before) = symbol.strip_suffix(&name).and_then(|before| before.strip_suffix('_')) else { return 0 };
    // An `s` may be part of the number, or the last letter of the name before:
    // without the number the path stays the same.
    let mut starts = before.rmatch_indices('s').filter(|(at, _)| path_in(&format!("{}{name}", &before[..*at])).as_ref() == Some(&path));
    starts.next().and_then(|(at, _)| number_behind_s(&before[at + 1..])).unwrap_or(0)
}

/// `_RNvNtCshash_4core9panicking9panic_fmt` as `core::panicking::panic_fmt`,
/// and `_RNvNtCshash_4wgpu3api4open` as `wgpu@31.0.1::api::open`: every crate
/// but Rust's own has its version, as in `World::crate_name`.
fn path_of(symbol: &str, versions: &Versions<'_>) -> String {
    let (mut path, crates) = crates_in(symbol);
    // From the end on, so that the places before stay right.
    for (end, name, number) in crates.into_iter().rev() {
        if let Some(version) = versions.get(&(name.as_str(), number)) {
            path.insert_str(end, &format!("@{version}"));
        }
    }
    path
}

/// A symbol's path without crate numbers. And each crate in it: where its name
/// ends in the path, the name, and its number.
///
/// Compares the two ways the symbol can be written, `core[8b12f4]::fmt` and
/// `core::fmt`: one is the other with something left out.
fn crates_in(symbol: &str) -> (String, Vec<(usize, String, String)>) {
    let symbol = rustc_demangle::demangle(symbol);
    let (short, long): (String, String) = (format!("{symbol:#}"), symbol.to_string());
    let mut crates: Vec<(usize, String, String)> = Vec::new();
    let (mut end, mut rest): (usize, &str) = (0, &long);
    while !rest.is_empty() {
        let next: usize = rest.chars().next().map_or(1, char::len_utf8);
        if short[end..].starts_with(&rest[..next]) {
            (end, rest) = (end + next, &rest[next..]);
            continue;
        }
        if let Some((number, behind)) = rest.strip_prefix('[').and_then(|rest| rest.split_once(']')) {
            let start: usize = short[..end].rfind(|one: char| !one.is_alphanumeric() && one != '_').map_or(0, |at| at + 1);
            crates.push((end, short[start..end].to_owned(), number.to_owned()));
            rest = behind;
        } else {
            // The type behind a number: `3usize`.
            rest = &rest[next..];
        }
    }
    (short, crates)
}

/// The symbol without the crate that made it. rustc writes that one behind the
/// path of a generic or `#[inline]` function, which any crate can make.
fn without_maker<'a>(symbol: &'a str, path: &str, versions: &Versions<'_>) -> &'a str {
    // `Cs1f_3app`, or `B4_` where the symbol has named the crate before. What
    // is before it is a whole symbol of its own, and of the same path.
    let starts = symbol.rmatch_indices(['B', 'C']).map(|(at, _)| &symbol[..at]);
    starts.filter(|start| rustc_demangle::try_demangle(start).is_ok()).find(|start| path_of(start, versions) == path).unwrap_or(symbol)
}

/// One crate as rustc compiled it.
pub struct Rlib {
    /// As source names it: with `_` for `-`.
    pub name: String,
    /// `None`: it comes with Rust.
    pub version: Option<String>,
    pub symbols: Vec<Symbol>,
}

impl Rlib {
    /// `file`: such as `libserde_json-82250adf0dbdd46f.rlib`.
    pub fn read(file: &Path, version: Option<String>) -> Result<Rlib, String> {
        let name: &str = file.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        let name: &str = name.strip_prefix("lib").and_then(|name| name.rsplit_once('-')).map_or(name, |(name, _)| name);
        Ok(Rlib { name: name.to_owned(), version, symbols: symbols_in(file)? })
    }
}

/// What an rlib defines for other crates, but for what is generic.
fn symbols_in(rlib: &Path) -> Result<Vec<Symbol>, String> {
    let bytes: Vec<u8> = fs::read(rlib).map_err(|why| format!("can't read `{}`: {why}", rlib.display()))?;
    let broken = |why: object::Error| format!("can't read `{}`: {why}", rlib.display());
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
    let is_thread_local = |section: &object::Section<'_, '_>| matches!(section.kind(), SectionKind::Tls | SectionKind::UninitializedTls | SectionKind::TlsVariables) || section.name().is_ok_and(|name| name.starts_with(".tls"));
    let kind: Kind = match section {
        Some(section) if is_thread_local(&section) => Kind::ThreadLocal,
        Some(section) if section.kind() != SectionKind::Text => Kind::Static,
        // Windows lists a function that another may replace (`__udivti3`)
        // without its section.
        _ => Kind::Function,
    };
    // Where rustc lets other crates use one, it has made the function for it.
    if kind == Kind::ThreadLocal && !thread_addresses::can_add(object.format(), object.architecture()) {
        return None;
    }
    let name: &str = symbol.name().ok()?;
    // macOS puts a `_` before every name.
    let name: &str = if object.format() == BinaryFormat::MachO { name.strip_prefix('_')? } else { name };
    is_wanted(name).then(|| Symbol { name: name.to_owned(), kind })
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
    let mut sorted: Vec<(bool, u64, &Symbol)> = symbols.iter().map(|symbol| (symbol.kind == Kind::Static, hash_of(&name_in_table(symbol)), symbol)).collect();
    sorted.sort_unstable();
    if let Some([(.., first), (.., second)]) = sorted.array_windows().find(|[first, second]| (first.0, first.1) == (second.0, second.1)) {
        return Err(format!("`{}` and `{}` have the same hash", first.name, second.name));
    }
    let function_count: usize = sorted.partition_point(|(is_static, ..)| !is_static);

    let mut object: Object<'_> = Object::new(native_format(), native_architecture(), object::Endianness::Little);
    let section = object.section_id(object::write::StandardSection::ReadOnlyDataWithRel);
    let mut table: Vec<u8> = Vec::with_capacity(16 * (sorted.len() + 1));
    table.extend_from_slice(&(function_count as u64).to_le_bytes());
    table.extend_from_slice(&((sorted.len() - function_count) as u64).to_le_bytes());
    for (_, name_hash, Symbol { name, kind }) in sorted {
        let from_elsewhere = |kind: SymbolKind| ObjectSymbol { name: name.as_bytes().to_vec(), value: 0, size: 0, kind, scope: SymbolScope::Unknown, weak: false, section: SymbolSection::Undefined, flags: SymbolFlags::None };
        let symbol = match kind {
            Kind::Function => object.add_symbol(from_elsewhere(SymbolKind::Text)),
            Kind::Static => object.add_symbol(from_elsewhere(SymbolKind::Data)),
            Kind::ThreadLocal => thread_addresses::add(&mut object, name)?,
        };
        table.extend_from_slice(&name_hash.to_le_bytes());
        let flags: RelocationFlags = RelocationFlags::Generic { kind: RelocationKind::Absolute, encoding: RelocationEncoding::Generic, size: 64 };
        object.add_relocation(section, Relocation { offset: table.len() as u64, symbol, addend: 0, flags }).map_err(|why| why.to_string())?;
        table.extend_from_slice(&[0; 8]);
    }
    let size: u64 = table.len() as u64;
    object.section_mut(section).set_data(table, 16);
    object.add_symbol(ObjectSymbol { name: TABLE_NAME.into(), value: 0, size, kind: SymbolKind::Data, scope: SymbolScope::Linkage, weak: false, section: SymbolSection::Section(section), flags: SymbolFlags::None });
    object.write().map_err(|why| why.to_string())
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
        Symbol { name: name.to_owned(), kind: Kind::Function }
    }

    fn rlib(name: &str, version: Option<&str>, symbols: &[&str]) -> Rlib {
        Rlib { name: name.into(), version: version.map(str::to_owned), symbols: symbols.iter().map(|name| symbol(name)).collect() }
    }

    fn compiled(crates: &[Rlib]) -> Compiled {
        static FILES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let number: usize = FILES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file = std::env::temp_dir().join(format!("rinko-names-{}-{number}.txt", std::process::id()));
        write_names(crates, &file).unwrap();
        let compiled: Compiled = Compiled::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        compiled
    }

    #[test]
    fn a_function_is_found_by_its_path() {
        let std: Rlib = rlib("std", None, &["_RNvNtCs1_3std2fs4read", "_RNvNvNtCs1_3std9panicking12catch_unwind7cleanup", "c_name"]);
        let compiled: Compiled = compiled(&[std, rlib("app", Some("0.1.0"), &["_RNvCs9_3app3run"])]);
        assert_eq!(compiled.find("std::fs::read"), Some("_RNvNtCs1_3std2fs4read"));
        assert_eq!(compiled.find("app@0.1.0::run"), Some("_RNvCs9_3app3run"));
        assert_eq!(compiled.find("app::run"), None);
        assert_eq!(compiled.find("std::fs"), None);
        assert_eq!(compiled.find("zebra"), None);
        assert_eq!(compiled.find("c_name"), Some("c_name"));
        assert_eq!(compiled.find("std::panicking::catch_unwind::cleanup"), Some("rinko_caught"));
    }

    /// Red when live code calls a function that the player does not have.
    #[test]
    fn what_a_crate_made_goes_with_it() {
        let std = || rlib("std", None, &["_RNvNtCs1_3std2fs4read", "c_name"]);
        let words = || rlib("word_list", Some("1.0.0"), &["_RNvCs5_9word_list3run", "_RNvNtCs1_3std2fs5writeCs5_9word_list"]);
        // `app::run`, `Debug` for a type of its own, and two of `std` that it made: one of
        // them `word_list` made too.
        let app: Rlib = rlib("app", Some("0.1.0"), &["_RNvCs9_3app3run", "_RNvXs_Cs9_3appNtB4_4TypeNtNtCs1_3std3fmt5Debug3fmt", "_RNvNtCs1_3std2fs4copyCs3_3app", "_RNvNtCs1_3std2fs5writeCs3_3app"]);
        let whole: Compiled = compiled(&[std(), app, words()]);
        let expected: Compiled = compiled(&[std(), words()]);
        assert_eq!(whole.without(&["app".to_string()]).text, expected.text);
        assert_eq!(expected.find("std::fs::write"), Some("_RNvNtCs1_3std2fs5writeCs5_9word_list"));
        // `word_list` is not the crate `list`.
        assert_eq!(whole.without(&["list".to_string(), "gone".to_string()]).text, whole.text);
    }

    /// The second version of `twice` has a trait of the first for a type of
    /// its own.
    #[test]
    fn two_versions_of_a_crate_stay_apart() {
        let first: Rlib = rlib("twice", Some("1.0.0"), &["_RNvCs1_5twice3run"]);
        let second: Rlib = rlib("twice", Some("2.5.0"), &["_RNvCs2_5twice3run", "_RNvXs_Cs2_5twiceNtB4_4TypeNtCs1_5twice5Trait3run"]);
        let compiled: Compiled = compiled(&[second, first]);
        assert_eq!(compiled.find("twice@1.0.0::run"), Some("_RNvCs1_5twice3run"));
        assert_eq!(compiled.find("twice@2.5.0::run"), Some("_RNvCs2_5twice3run"));
        assert_eq!(compiled.find("<twice@2.5.0::Type as twice@1.0.0::Trait>::run"), Some("_RNvXs_Cs2_5twiceNtB4_4TypeNtCs1_5twice5Trait3run"));
    }

    #[test]
    fn one_function_made_by_two_crates_is_found() {
        let made = ["_RNvCs1_4core3runCs8_3lib", "_RNvCs1_4core3runCs7_3app", "_RNvCs1_4core3runB2_"];
        assert_eq!(compiled(&[rlib("lib", Some("1.0.0"), &made[..1]), rlib("app", Some("1.0.0"), &made[1..])]).find("core::run"), Some(made[2]));
        // Two functions of one name, each inside another block.
        let hidden = ["_RNvNvCs1_4core1_3run", "_RNvNvCs1_4cores_1_3run"];
        assert_eq!(compiled(&[rlib("core", None, &hidden)]).find("core::_::run"), None);
    }

    /// `run` in the crate `first`, and in `pass_`, whose name ends as a number
    /// does.
    #[test]
    fn statics_of_one_name_in_a_function_are_numbered() {
        for (symbol, number) in [("_RNvNvCs1_5first3run4SEEN", 0), ("_RNvNvCs1_5first3runs_4SEEN", 1), ("_RNvNvCs1_5first3runs0_4SEEN", 2), ("_RNvNvCs1_5first3runss_4SEEN", 30), ("_RNvNvCs1_5first3runs_6___SEEN", 1), ("_RNvCs1_5pass_4SEEN", 0)] {
            assert_eq!(static_number(symbol), number, "{symbol}");
        }
        let statics: [Symbol; 2] = ["_RNvNvCs1_5first3run4SEEN", "_RNvNvCs1_5first3runs_4SEEN"].map(|name| Symbol { name: name.into(), kind: Kind::Static });
        let compiled: Compiled = compiled(&[Rlib { name: "first".into(), version: None, symbols: statics.to_vec() }]);
        assert_eq!([compiled.find("first::run::SEEN"), compiled.find("first::run::SEEN#1")], statics.each_ref().map(|symbol| Some(symbol.name.as_str())));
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
