//! Takes an update's program out of the zip it is published in
//! (docs/todo-updates.md/UP2).
//!
//! A release holds one zip a system, `storvald-windows-x64.zip`, with one
//! file in it: the program under its plain name, `storvald.exe` or
//! `storvald`. A person who downloads Storvald unpacks it; an update reads
//! it here.
//!
//! Reads only what `scripts/zip-program.py` writes: one file, deflated. The
//! zip's bytes are trusted already: its SHA-256 matched the signed list
//! before it is read (`update_check`).

use std::io::Read;

/// The one file in `zip`, which must be called `name`: `limit` bytes at
/// most.
///
/// Returns its bytes; or why the zip is not one with that file alone.
pub fn only_file(zip: &[u8], name: &str, limit: u64) -> Result<Vec<u8>, String> {
    // A little-endian number of `size` bytes at `at`.
    let number = |at: usize, size: usize| -> Result<usize, String> { zip.get(at..at + size).map(|bytes| bytes.iter().rev().fold(0, |number, &byte| number << 8 | usize::from(byte))).ok_or_else(|| "the zip is cut short".to_string()) };
    let end: usize = zip.windows(4).rposition(|word| word == b"PK\x05\x06").ok_or("not a zip")?;
    if number(end + 10, 2)? != 1 {
        return Err("the zip holds more than one file".to_string());
    }
    let entry: usize = number(end + 16, 4)?;
    let (packing, packed, size, named): (usize, usize, usize, usize) = (number(entry + 10, 2)?, number(entry + 20, 4)?, number(entry + 24, 4)?, number(entry + 28, 2)?);
    let held: &[u8] = zip.get(entry + 46..entry + 46 + named).ok_or("the zip is cut short")?;
    if held != name.as_bytes() {
        return Err(format!("the zip holds {}, not {name}", String::from_utf8_lossy(held)));
    }
    if size as u64 > limit {
        return Err(format!("{name} has {size} bytes, more than {limit}"));
    }
    // Deflated: anything else is a zip `zip-program.py` didn't write.
    if packing != 8 {
        return Err(format!("{name} is packed in a way Storvald doesn't read"));
    }
    let local: usize = number(entry + 42, 4)?;
    let start: usize = local + 30 + number(local + 26, 2)? + number(local + 28, 2)?;
    let bytes: &[u8] = zip.get(start..start + packed).ok_or("the zip is cut short")?;
    let mut file: Vec<u8> = Vec::with_capacity(size);
    flate2::read::DeflateDecoder::new(bytes).take(size as u64 + 1).read_to_end(&mut file).map_err(|e| format!("{name}: {e}"))?;
    if file.len() != size {
        return Err(format!("{name} came out with {} bytes, not {size}", file.len()));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The zip `scripts/zip-program.py` made of `a program`, as
    /// `storvald.exe`.
    const ZIP: &[u8] = include_bytes!("../tests/updates/storvald-windows-x64.zip");

    /// Red when an update's program doesn't come out of its zip as it went
    /// in.
    #[test]
    fn a_program_comes_out_of_its_zip() {
        assert_eq!(only_file(ZIP, "storvald.exe", 1024).as_deref(), Ok(&b"a program"[..]));
    }

    /// Red when a zip that isn't the release's is read: another file's name,
    /// a second file, a program larger than the limit, a zip cut short.
    #[test]
    fn only_a_zip_with_the_program_alone_is_read() {
        assert!(only_file(ZIP, "storvald", 1024).is_err(), "another name");
        assert!(only_file(ZIP, "storvald.exe", 8).is_err(), "more than the limit");
        assert!(only_file(&ZIP[..ZIP.len() - 30], "storvald.exe", 1024).is_err(), "cut short");
        assert!(only_file(b"a program", "storvald.exe", 1024).is_err(), "not a zip");
        let end: usize = ZIP.windows(4).rposition(|word| word == b"PK\x05\x06").unwrap();
        let mut two: Vec<u8> = ZIP.to_vec();
        two[end + 10] = 2;
        assert!(only_file(&two, "storvald.exe", 1024).is_err(), "two files");
    }
}
