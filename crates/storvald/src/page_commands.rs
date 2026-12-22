//! The `.gogo` pages of a project with no window: what is wrong with them
//! (`storvald check-pages`), and a picture of one (`storvald draw-page`).
//!
//! For an AI agent that is asked to look at a page it made
//! (`system/skills/see-pages`). It sees what the preview beside the file's
//! text shows the person: both compile a file by the same code
//! (`preview_page::compiled`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use turbodot::gogo::SizeEpx;
use turbodot::{FileOnlyPage, Gpu, PageWithFiles, Picture, Program};

use crate::preview_page::compiled::{Preview, compile_file, compile_or_crash, workspace_of};
use crate::preview_page::is_gogo;
use crate::project_files::{LEFT_OUT, key_of};
use crate::typed_gogo::Texts;
use crate::{AppState, Start, program_on};

/// The two commands.
pub const CHECK_PAGES: &str = "check-pages";
pub const DRAW_PAGE: &str = "draw-page";

/// How `draw-page` is written, for a call that is not.
pub const DRAW_USAGE: &str = "storvald draw-page <file.gogo> [--size phone|tablet|window|<width>x<height>] [--landscape] [--theme <name>] [--arrangement <name>] [--rows <count>] [--out <file.png>]";

/// The most mistakes printed: an agent reads each one, and a folder of old
/// pages has hundreds.
const MOST_MISTAKES: usize = 40;

/// The longest side of a picture. A longer one is made smaller before an agent
/// sees it, and its small letters are gone.
const LONGEST_SIDE: f32 = 4096.0;

/// What lies behind a page that paints no background of its own: the color of
/// the preview's pane.
const BEHIND: [u8; 3] = [0x17, 0x18, 0x1C];

/// A page to draw, and how: what `draw-page` was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawPage {
    pub file: PathBuf,
    /// The screen it is laid out on.
    pub size: SizeEpx,
    /// The theme variant it shows in; `None`: the theme's defaults.
    pub theme: Option<String>,
    /// The arrangement it is in; `None`: its base.
    pub arrangement: Option<String>,
    /// How many made-up rows each of its lists has: the real ones come from
    /// code.
    pub rows: usize,
    /// Where the picture goes. `None`: into the project's `PICTURES`.
    pub out: Option<PathBuf>,
}

/// The folder of the pictures, from the project's. Git leaves it out.
const PICTURES: &str = ".storvald/pictures";

impl DrawPage {
    /// Reads the words after `draw-page`.
    ///
    /// Returns what is wrong with them, in words.
    pub fn parse(args: &[String]) -> Result<DrawPage, String> {
        let mut page: DrawPage = DrawPage { file: PathBuf::new(), size: screen("window").expect("a screen"), theme: None, arrangement: None, rows: 3, out: None };
        let mut is_landscape: bool = false;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().cloned().ok_or_else(|| format!("{arg} needs a value"));
            match arg.as_str() {
                "--landscape" => is_landscape = true,
                "--size" => {
                    let size: String = value()?;
                    page.size = screen(&size).ok_or_else(|| format!("--size {size}: write phone, tablet, window or a size such as 800x600"))?;
                }
                "--theme" => page.theme = Some(value()?),
                "--arrangement" => page.arrangement = Some(value()?),
                "--rows" => {
                    let rows: String = value()?;
                    page.rows = rows.parse().ok().filter(|rows| *rows <= 1000).ok_or_else(|| format!("--rows {rows}: write a number up to 1000"))?;
                }
                "--out" => page.out = Some(PathBuf::from(value()?)),
                file if !file.starts_with("--") && page.file.as_os_str().is_empty() => page.file = PathBuf::from(file),
                other => return Err(format!("{other} is nothing {DRAW_PAGE} knows")),
            }
        }
        if !is_gogo(&page.file.to_string_lossy()) {
            return Err("name a .gogo file".to_string());
        }
        if is_landscape && page.size.h > page.size.w {
            page.size = SizeEpx { w: page.size.h, h: page.size.w };
        }
        Ok(page)
    }
}

/// The screen `word` names, upright, or a size (`800x600`).
fn screen(word: &str) -> Option<SizeEpx> {
    match word {
        "phone" => Some(crate::preview_page::PHONE),
        "tablet" => Some(crate::preview_page::TABLET),
        // As wide as a laptop's window beside another, and no larger: an agent
        // pays for each pixel.
        "window" => Some(SizeEpx::new(1000.0, 700.0)),
        _ => {
            let (width, height) = word.split_once('x')?;
            let side = |side: &str| side.parse::<u32>().ok().map(|side| side as f32).filter(|side| (16.0..=LONGEST_SIDE).contains(side));
            Some(SizeEpx::new(side(width)?, side(height)?))
        }
    }
}

/// The folder of the project that the file or folder at `place` is in, for
/// a command that works in `works_in`: its Cargo workspace's, where a build
/// finds the page's files from. With none: `works_in` when it holds `place`,
/// else the nearest above it that is a repository's, else its own.
fn project_of(place: &Path, works_in: &Path) -> PathBuf {
    let own: &Path = if place.is_dir() { place } else { place.parent().unwrap_or(place) };
    if let Some(workspace) = workspace_of(own) {
        return workspace.to_path_buf();
    }
    let folder: &Path = if own.starts_with(works_in) { works_in } else { own.ancestors().find(|at| at.join(LEFT_OUT).exists()).unwrap_or(own) };
    folder.to_path_buf()
}

/// `place`, from the disk's root. Returns that it is not there.
fn whole_path(place: &Path, works_in: &Path) -> Result<PathBuf, String> {
    let whole: PathBuf = std::path::absolute(works_in.join(place)).map_err(|why| format!("{}: {why}", place.display()))?;
    if whole.exists() { Ok(whole) } else { Err(format!("{} is not there", place.display())) }
}

/// Every `.gogo` file in `folder`, at any depth, by its path. What Git ignores
/// is passed: a build's copies.
fn pages_in(folder: &Path) -> Vec<PathBuf> {
    let walk = ignore::WalkBuilder::new(folder).hidden(false).ignore(false).require_git(false).filter_entry(|entry| entry.file_name() != LEFT_OUT).build();
    let mut pages: Vec<PathBuf> = walk.filter_map(Result::ok).map(|entry| entry.into_path()).filter(|path| is_gogo(&path.to_string_lossy()) && path.is_file()).collect();
    pages.sort();
    pages
}

/// What a compile of one file brought `check`.
struct Checked {
    /// The file, from the disk's root.
    file: PathBuf,
    /// It is of the places asked about.
    is_asked: bool,
    /// What is wrong, a line each, the file's path first as `check` prints it.
    mistakes: Vec<String>,
    /// The files it `uses`, from the disk's root.
    uses: Vec<PathBuf>,
}

/// Compiles the pages of `places`, files and folders, for a command that works
/// in `works_in`; the pages of that folder when there are none.
///
/// All pages of their projects are compiled: a file of styles or widgets that
/// another page `uses` is a piece, which a build reads as a part of that page.
/// So its mistakes are those that page has in it, not those it has alone.
///
/// Returns what `check-pages` prints, and whether nothing is wrong; or that a
/// place is not there.
pub fn check(places: &[PathBuf], works_in: &Path) -> Result<(String, bool), String> {
    let places: Vec<PathBuf> = if places.is_empty() { vec![works_in.to_path_buf()] } else { places.iter().map(|place| whole_path(place, works_in)).collect::<Result<_, _>>()? };
    let mut files: Vec<PathBuf> = places.iter().flat_map(|place| pages_in(&project_of(place, works_in))).chain(places.iter().filter(|place| place.is_file()).cloned()).collect();
    files.sort();
    files.dedup();
    let next: AtomicUsize = AtomicUsize::new(0);
    let checked: Mutex<Vec<Checked>> = Mutex::new(Vec::with_capacity(files.len()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from).min(files.len()) {
            scope.spawn(|| {
                while let Some(file) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let is_asked: bool = places.iter().any(|place| file.starts_with(place));
                    let page: Checked = check_file(file, is_asked, works_in);
                    checked.lock().unwrap_or_else(PoisonError::into_inner).push(page);
                }
            });
        }
    });
    let mut checked: Vec<Checked> = checked.into_inner().unwrap_or_else(PoisonError::into_inner);
    checked.sort_unstable_by(|a, b| a.file.cmp(&b.file));
    let pieces: HashSet<&PathBuf> = checked.iter().flat_map(|page| page.uses.iter().filter(|used| **used != page.file)).collect();
    let asked: usize = checked.iter().filter(|page| page.is_asked).count();
    let mut mistakes: Vec<&String> = Vec::new();
    // A piece's mistake is said once, however many pages have it.
    let mut said: HashSet<&String> = HashSet::new();
    for page in checked.iter().filter(|page| !pieces.contains(&page.file)) {
        let is_of_asked = |mistake: &String| page.is_asked || page.uses.iter().any(|used| places.iter().any(|place| used.starts_with(place)) && mistake.starts_with(&shown_path(used, works_in)));
        mistakes.extend(page.mistakes.iter().filter(|mistake| is_of_asked(mistake)).filter(|mistake| said.insert(*mistake)));
    }
    let counted = |count: usize, what: &str| format!("{count} {what}{}", if count == 1 { "" } else { "s" });
    if mistakes.is_empty() {
        return Ok((format!("{}, no mistakes", counted(asked, "page")), true));
    }
    let mut out: String = mistakes.iter().take(MOST_MISTAKES).map(|mistake| format!("{mistake}\n")).collect();
    if mistakes.len() > MOST_MISTAKES {
        out.push_str(&format!("… and {} more\n", mistakes.len() - MOST_MISTAKES));
    }
    out.push_str(&format!("{} in {}", counted(mistakes.len(), "mistake"), counted(asked, "page")));
    Ok((out, false))
}

/// Compiles `file` alone.
fn check_file(file: &Path, is_asked: bool, works_in: &Path) -> Checked {
    let project: PathBuf = project_of(file, works_in);
    let path: String = key_of(&project, file).unwrap_or_default();
    let made: Preview = compile_or_crash(|| compile_file(&project, &path, &Texts::default(), false));
    // The mistakes name files from the project's folder: from the folder the
    // command works in, an agent opens them as they are.
    let from_here: String = shown_path(&project, works_in);
    let from_here: String = if from_here.is_empty() { from_here } else { format!("{from_here}/") };
    Checked {
        file: file.to_path_buf(),
        is_asked,
        mistakes: made.mistakes(&path).into_iter().map(|mistake| format!("{from_here}{mistake}")).collect(),
        uses: made.uses.iter().filter(|used| is_gogo(used)).map(|used| project.join(used)).map(|used| std::path::absolute(&used).unwrap_or(used)).collect(),
    }
}

/// `path` as a command that works in `works_in` prints it: from there when it
/// is in it, else from the disk's root.
fn shown_path(path: &Path, works_in: &Path) -> String {
    key_of(works_in, path).unwrap_or_else(|| path.display().to_string().replace('\\', "/"))
}

/// Draws `page` into a file, for a command that works in `works_in`.
///
/// Returns what `draw-page` prints: the file with its size, then what else
/// there is to know; or why there is no picture.
pub fn draw(page: &DrawPage, works_in: &Path) -> Result<String, String> {
    let file: PathBuf = whole_path(&page.file, works_in)?;
    let project: PathBuf = project_of(&file, works_in);
    let path: String = key_of(&project, &file).ok_or("the page is in no folder")?;
    let made: Preview = compile_or_crash(|| compile_file(&project, &path, &Texts::default(), false));
    let mut notes: Vec<String> = made.mistakes(&path);
    // A widget that shows in no page of its own says why, too.
    let why_not = |notes: &[String]| if notes.is_empty() { made.problem.as_deref().map_or_else(String::new, |why| if why.starts_with(&path) { why.to_string() } else { format!("{path}: {why}") }) } else { notes.join("\n") };
    let shown: PageWithFiles = made.page.ok_or_else(|| why_not(&notes))?;
    for (what, picked, known) in [("theme", &page.theme, &made.variants), ("arrangement", &page.arrangement, &made.arrangements)] {
        match picked {
            Some(picked) if !known.contains(picked) => return Err(format!("{path} has no {what} {picked}{}", if known.is_empty() { String::new() } else { format!(": it has {}", known.join(", ")) })),
            None if !known.is_empty() => notes.push(format!("--{what}: {}", known.join(", "))),
            _ => {}
        }
    }
    let mut shown: FileOnlyPage = FileOnlyPage::with_files(shown).with_sample_rows(page.rows).without_entrances();
    if let Some(theme) = &page.theme {
        shown = shown.with_theme_variant(theme);
    }
    if let Some(arrangement) = &page.arrangement {
        shown = shown.in_arrangement(arrangement);
    }
    let mut program: Program<AppState> = program_on(shown, Start::default())?;
    // The page, then a second for what moves by itself to come to rest.
    for passed in [1.0 / 60.0, 1.0 / 60.0, 1.0, 1.0 / 60.0] {
        program.frame(page.size, passed);
    }
    let gpu: Gpu = Gpu::new().ok_or("no graphics card can draw here")?;
    let picture: Picture = over(gpu.draw_program(&mut program)?, BEHIND);
    let out: PathBuf = match &page.out {
        Some(out) => works_in.join(out),
        None => pictures_folder(&project)?.join(picture_name(&path, page)),
    };
    picture.save_png(&out)?;
    notes.insert(0, format!("{} ({}x{})", out.display().to_string().replace('\\', "/"), picture.width, picture.height));
    Ok(notes.join("\n"))
}

/// The folder of the pictures of the project in `project`, made when it is
/// not there, with a file that has Git leave it out.
fn pictures_folder(project: &Path) -> Result<PathBuf, String> {
    let folder: PathBuf = project.join(PICTURES);
    let ignored: PathBuf = folder.join(".gitignore");
    if !ignored.exists() {
        std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&ignored, "*\n")).map_err(|why| format!("{}: {why}", folder.display()))?;
    }
    Ok(folder)
}

/// What the picture of the page at `path` is called: each way to draw it is
/// a file of its own, and the same way takes the place of the last one.
fn picture_name(path: &str, page: &DrawPage) -> String {
    let picks: String = [&page.theme, &page.arrangement].into_iter().flatten().map(|pick| format!("-{pick}")).collect();
    let path: &str = path.rsplit_once('.').map_or(path, |(name, _)| name);
    format!("{}-{}x{}{picks}.png", path.replace('/', "-"), page.size.w.0, page.size.h.0)
}

/// `picture` over a background of `color`.
fn over(mut picture: Picture, color: [u8; 3]) -> Picture {
    for pixel in picture.pixels.Bytes.as_chunks_mut::<4>().0 {
        let alpha: u32 = u32::from(pixel[3]);
        for (part, behind) in pixel.iter_mut().zip(color) {
            *part = ((u32::from(*part) * alpha + u32::from(behind) * (255 - alpha) + 127) / 255) as u8;
        }
        pixel[3] = 255;
    }
    picture
}
