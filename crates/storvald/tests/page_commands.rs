//! `storvald check-pages` and `storvald draw-page` on a small project of
//! their own.

use std::path::{Path, PathBuf};

use storvald::chat_pictures;
use storvald::page_commands::{DrawPage, check, draw};
use turbodot::Picture;
use turbodot::prelude::Epx;

/// A project with a workspace, whose pages use a file of looks and one of
/// widgets, in a folder of its own. Deleted when it is dropped.
struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_pages_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let project: Project = Project(folder);
        project.write("Cargo.toml", "[workspace]\n");
        project.write("ui/look.gogo", "$accent = #5B8CFF\nstyle Slides for=View\nanim comeIn on:show {\n    each .Slides duration_each=0.2 { opacity from=0, to=1 }\n}\n");
        project.write("ui/parts.gogo", "widget Pill $label=\"\" { Panel plate padding=8, background=#FF0000 { Label words text=$label } }\n");
        project.write("ui/menu.gogo", "uses \"look.gogo\"\nuses \"parts.gogo\"\ntheme dark { $accent = #000000 }\narrangement open\nwhen open { menu.background = #00FF00 }\nView menu .Slides, background=$accent {\n    Pill first label=\"Hello\", halign=center, valign=center\n}\n");
        project
    }

    fn write(&self, path: &str, text: &str) {
        let file: PathBuf = self.0.join(path);
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(file, text).expect("written");
    }

    fn check(&self, places: &[&str]) -> (String, bool) {
        check(&places.iter().map(PathBuf::from).collect::<Vec<_>>(), &self.0).expect("the places are there")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn asked(words: &[&str]) -> Result<DrawPage, String> {
    DrawPage::parse(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

/// A page with no mistake says so in a few words. A file that is a piece of
/// another page has the mistakes it has in that page: `each .Slides` drives a
/// box there, and nothing alone.
///
/// Red when a piece's mistake shows that no build has, when one of a page is
/// missed, or when a page is counted that was not asked about.
#[test]
fn mistakes_are_those_a_build_has() {
    let project: Project = Project::new("check");
    assert_eq!(project.check(&[]), ("3 pages, no mistakes".to_string(), true));
    assert_eq!(project.check(&["ui/look.gogo"]), ("1 page, no mistakes".to_string(), true));
    project.write("ui/odd.gogo", "View odd {\n    Label a texts=\"x\"\n    Label b text=\"y\", colour=red\n}\n");
    let (said, is_fine) = project.check(&[]);
    let lines: Vec<&str> = said.lines().collect();
    assert!(!is_fine && lines.len() == 3 && lines[0].starts_with("ui/odd.gogo:2: error G2001: ") && lines[1].starts_with("ui/odd.gogo:3: error G"), "{said}");
    assert_eq!(lines[2], "2 mistakes in 4 pages");
    assert!(project.check(&["ui/menu.gogo", "ui/parts.gogo"]).1, "the others have none");
    // A mistake in a piece is said at the piece, for it and for its page.
    std::fs::remove_file(project.0.join("ui/odd.gogo")).expect("deleted");
    project.write("ui/parts.gogo", "widget Pill $label=\"\" {\n    Panel plate pading=8 { Label words text=$label }\n}\n");
    for places in [&["ui/parts.gogo"][..], &["ui/menu.gogo"], &["ui"], &[]] {
        let (said, _) = project.check(places);
        assert!(said.starts_with("ui/parts.gogo:2: error G2001: ") && said.contains("\n1 mistake in "), "{places:?}: {said}");
    }
    assert_eq!(check(&[PathBuf::from("ui/gone.gogo")], &project.0), Err("ui/gone.gogo is not there".to_string()));
    // From a folder above, a path leads there as it is.
    let (above, name) = (project.0.parent().expect("a folder"), project.0.file_name().expect("a name").to_string_lossy().into_owned());
    assert!(check(std::slice::from_ref(&project.0), above).expect("there").0.starts_with(&format!("{name}/ui/parts.gogo:2: ")));
}

#[test]
fn how_to_draw_is_read_from_the_call() {
    let page: DrawPage = asked(&["ui/menu.gogo"]).expect("read");
    assert_eq!((page.file, page.size.w, page.size.h, page.rows), (PathBuf::from("ui/menu.gogo"), Epx(1000.0), Epx(700.0), 3));
    let page: DrawPage = asked(&["--size", "phone", "--landscape", "a.gogo", "--theme", "dark", "--rows", "10", "--out", "b.png"]).expect("read");
    assert_eq!((page.size.w, page.size.h, page.rows, page.theme.as_deref(), page.out), (Epx(915.0), Epx(412.0), 10, Some("dark"), Some(PathBuf::from("b.png"))));
    assert_eq!(asked(&["a.gogo", "--size", "600x400"]).map(|page| page.size.w), Ok(Epx(600.0)));
    for wrong in [&["a.png"][..], &[], &["a.gogo", "b.gogo"], &["a.gogo", "--size"], &["a.gogo", "--size", "watch"], &["a.gogo", "--size", "9000x10"], &["a.gogo", "--rows", "many"], &["a.gogo", "--wide"]] {
        assert!(asked(wrong).is_err(), "{wrong:?}");
    }
}

/// A page is drawn into the project's own folder, which Git leaves out, in the
/// theme and the arrangement asked for.
///
/// Red when the picture is of another size, is see-through, or shows the page
/// in another way than asked.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_page_is_drawn() {
    let project: Project = Project::new("draw");
    let picture_of = |words: &[&str]| -> (String, Picture) {
        let said: String = draw(&asked(words).expect("read"), &project.0).unwrap_or_else(|why| panic!("{words:?}: {why}"));
        let file: &str = said.split(" (").next().expect("a path");
        (said.clone(), chat_pictures::read(Path::new(file)).expect("a picture"))
    };
    let (said, picture) = picture_of(&["ui/menu.gogo", "--size", "300x200"]);
    assert!(said.contains("/.storvald/pictures/ui-menu-300x200.png (300x200)\n--theme: dark\n--arrangement: open"), "{said}");
    assert_eq!(((picture.width, picture.height), picture.at(5, 5), picture.at(150, 90)), ((300, 200), [0x5B, 0x8C, 0xFF, 255], [255, 0, 0, 255]), "the page, and the widget in its middle");
    assert_eq!(std::fs::read_to_string(project.0.join(".storvald/pictures/.gitignore")).expect("there"), "*\n");
    let (said, picture) = picture_of(&["ui/menu.gogo", "--size", "300x200", "--theme", "dark"]);
    assert!(said.contains("ui-menu-300x200-dark.png") && !said.contains("--theme"), "{said}");
    assert_eq!(picture.at(5, 5), [0, 0, 0, 255]);
    let (_, picture) = picture_of(&["ui/menu.gogo", "--size", "300x200", "--arrangement", "open", "--out", "after.png"]);
    assert_eq!(picture.at(5, 5), [0, 255, 0, 255]);
    assert!(project.0.join("after.png").exists());
    let why = |words: &[&str]| draw(&asked(words).expect("read"), &project.0).expect_err("no picture");
    assert_eq!(why(&["ui/menu.gogo", "--theme", "light"]), "ui/menu.gogo has no theme light: it has dark");
    project.write("ui/colors.gogo", "$accent = #5B8CFF\n");
    assert_eq!(why(&["ui/colors.gogo"]), "ui/colors.gogo: No View or widget to show.");
    project.write("ui/menu.gogo", "View menu {\n    Label a texts=\"x\"\n}\n");
    assert!(why(&["ui/menu.gogo"]).starts_with("ui/menu.gogo:2: error G2001: "));
}
