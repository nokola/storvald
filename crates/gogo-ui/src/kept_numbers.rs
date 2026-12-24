//! Nodes, pictures, atlas slices and texts keep their numbers from one build of
//! the pages to the next, while the program they are for runs.
//!
//! Needed by a tool that builds the pages again and hands them to that program
//! (Rinko): the program holds each by its number (`NodeId`, `ImageKey`), in its
//! pages, in its lists and in the structs of its own code. With one more box at
//! the top of a page, all after it would have other numbers, and a widget would
//! write into another box.
//!
//! - Each build writes what it numbered into a file beside its own
//!   (`NumbersFile`).
//! - A build for a program that runs starts from that file: what is named
//!   again has the number it had, and what is new comes after all of them.
//! - What no page names any more keeps its number too, with nothing in it. The
//!   next build for no running program leaves it out.

mod page;

use std::path::Path;

use crate::locale::Keys;
use crate::page::{ImageKey, ImageSlice, Images, Page};

pub(crate) use page::KeptPage;

/// The file a build keeps its numbers in (`BuildOptions::numbers`).
#[derive(Clone, Copy, Debug)]
pub struct NumbersFile<'a> {
    pub path: &'a Path,
    /// The program of the build that wrote the file runs, and gets what this
    /// build makes. `false`: numbers start anew, and the file is written alone.
    pub is_program_running: bool,
}

/// What a build before numbered.
#[derive(Default)]
pub(crate) struct Kept {
    pub(crate) keys: Keys,
    pub(crate) images: Images,
    /// Each page with the name of its module.
    pages: Vec<(String, KeptPage)>,
}

impl Kept {
    /// The numbers for the nodes of `page`, a new compile of the page of
    /// `module`.
    pub(crate) fn numbers_of(&self, module: &str, page: &Page) -> KeptPage {
        let before: Option<&KeptPage> = self.pages.iter().find(|(of, _)| of == module).map(|(_, page)| page);
        before.map_or_else(|| KeptPage::first(page), |before| before.next(page))
    }

    /// From the text of a build's file (`numbers_text`).
    pub(crate) fn of(text: &str) -> Kept {
        let mut texts: Vec<(String, String)> = Vec::new();
        let mut pictures: Vec<String> = Vec::new();
        let mut slices: Vec<ImageSlice> = Vec::new();
        let mut pages: Vec<(String, KeptPage)> = Vec::new();
        for line in text.lines() {
            let words: Vec<&str> = line.split('\t').collect();
            match words[..] {
                ["text", name, english] => texts.push((from_one_line(name), from_one_line(english))),
                ["picture", name] => pictures.push(from_one_line(name)),
                ["slice", picture, numbers] => slices.extend(slice_of(picture, numbers)),
                ["page", module, count] => pages.push((module.to_string(), KeptPage::of_count(count))),
                [what, ..] => {
                    if let Some((_, page)) = pages.last_mut() {
                        page.read(what, &words[1..]);
                    }
                }
                [] => {}
            }
        }
        Kept { keys: Keys::keeping(texts), images: Images::keeping(pictures, slices), pages }
    }
}

/// What a build numbered, for the next one: a line for each text, picture and
/// slice, in the order of their numbers, then each of `pages`, with the name of
/// its module.
pub(crate) fn numbers_text(keys: &Keys, images: &Images, pages: &[(String, KeptPage)]) -> String {
    let mut text = String::new();
    for (name, english) in keys.names.iter().zip(&keys.english) {
        text.push_str(&format!("text\t{}\t{}\n", on_one_line(name), on_one_line(english)));
    }
    for name in &images.names {
        text.push_str(&format!("picture\t{}\n", on_one_line(name)));
    }
    for slice in &images.slices {
        let numbers: Vec<String> = [slice.rect, slice.edge, slice.untrimmed].concat().iter().map(u16::to_string).collect();
        text.push_str(&format!("slice\t{}\t{}\n", slice.picture.index(), numbers.join(" ")));
    }
    for (module, page) in pages {
        page.push_lines(module, &mut text);
    }
    text
}

fn slice_of(picture: &str, numbers: &str) -> Option<ImageSlice> {
    let numbers: Vec<u16> = numbers.split(' ').filter_map(|number| number.parse().ok()).collect();
    let four = |at: usize| -> Option<[u16; 4]> { numbers.get(at..at + 4)?.try_into().ok() };
    Some(ImageSlice { picture: ImageKey::from_index(picture.parse().ok()?), rect: four(0)?, edge: four(4)?, untrimmed: four(8)? })
}

/// `text` with no line end and no tab in it.
fn on_one_line(text: &str) -> String {
    text.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn from_one_line(line: &str) -> String {
    let mut text = String::with_capacity(line.len());
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' => text.push(match letters.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(other) => other,
                None => break,
            }),
            other => text.push(other),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELL: ImageSlice = ImageSlice { picture: ImageKey::from_index(1), rect: [0, 8, 16, 16], edge: [0; 4], untrimmed: [1, 2, 3, 4] };

    /// What is named again has its number, what is new comes after all of
    /// before, and what is not named is gone and leaves its place.
    #[test]
    fn a_build_for_a_running_program_goes_on_from_the_numbers_of_before() {
        let Kept { mut keys, mut images, .. } = Kept::default();
        for (name, english) in [("ok", "OK"), ("two", "one\\n\ttwo\nthree")] {
            keys.intern(name, english, "a.gogo").expect("a new text");
        }
        images.intern("res://a.png");
        images.intern("res://b.png");
        let slices: [ImageKey; 2] = [CELL, ImageSlice { rect: [9; 4], ..CELL }].map(|slice| images.push_slice(slice));

        let Kept { mut keys, mut images, .. } = Kept::of(&numbers_text(&keys, &images, &[]));
        assert_eq!(keys.intern("new", "New", "").map(|id| id.index()), Ok(2));
        assert_eq!(keys.intern("two", "one\\n\ttwo\nthree", "").map(|id| id.index()), Ok(1), "the same English, line end and all");
        assert_eq!(keys.intern("ok", "Fine", "").map(|id| id.index()), Ok(0), "its English changed: no second one beside the first");
        assert!(keys.intern("ok", "OK", "").is_err(), "two pages of one build have two Englishes for it");
        assert_eq!(keys.english[0], "Fine");

        assert_eq!((images.intern("res://aa.png").index(), images.intern("res://b.png").index()), (2, 1));
        assert_eq!((images.is_gone(ImageKey::from_index(0)), images.is_gone(ImageKey::from_index(1)), images.is_gone(ImageKey::from_index(2))), (true, false, false));
        assert_eq!(images.push_slice(ImageSlice { rect: [9; 4], ..CELL }), slices[1]);
        assert_eq!(images.push_slice(ImageSlice { rect: [9; 4], ..CELL }).slice_index(), 2, "a slice two atlases cut has two numbers, as in any build");
        assert_eq!(images.slices[0], CELL, "the slice of before stays for a page that shows it");
    }
}
