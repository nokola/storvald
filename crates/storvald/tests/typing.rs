//! Files that are typed in, in a project of one test's own with no window:
//! when they are saved and how, what another program writes into them
//! meanwhile, and the bars over their text (docs/todo-richtext.md, RT8.3).

use crate::place;

use std::path::{Path, PathBuf};

use place::*;
use storvald::file_page::FilePage;
use storvald::kept_typing::{Kept, KeptTyping};
use storvald::preview_page::PreviewPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::RowKey;
use storvald::text_file::Encoding;
use storvald::zoom_parts;
use storvald::ui::{CodePreviewNames, file_page, home_page, preview_page, project_page};
use storvald::{AppState, UnsavedFile, WINDOW_SIZE_EPX};
use turbodot::gogo::{Buttons, Color_Straight_Srgb_4xU8_RGBA, Draw, Key, Kind, Mods, NodeId, NodeName, Phase, PointEpx, PropKey, RectEpx, SizeEpx, SourceByte, Tap, Value};
use turbodot::prelude::{Epx, Host, ItemKey, PageUi};
use turbodot::{ClipboardAct, FileOnlyPage, PlatformAsk, Program};

/// Nodes of an open file's page.
const FILE: file_page::Names = file_page::NAMES;

const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, ..Mods::NONE };

/// Frames as a window draws them: while the program asks for more. After the
/// last one a window sleeps, and what is not drawn by then shows at the next
/// touch of the mouse.
#[track_caller]
fn frames_asked_for(program: &mut Program<AppState>) {
    let started: std::time::Instant = std::time::Instant::now();
    while program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0) {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the program comes to rest");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn set_read_only(path: &Path, is: bool) {
    let mut may: std::fs::Permissions = std::fs::metadata(path).expect("the file is there").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    may.set_readonly(is);
    std::fs::set_permissions(path, may).expect("it can be set");
}

/// A project with `files` in it, open in Storvald.
struct Open {
    place: Place,
    program: Program<AppState>,
}

impl Open {
    fn with(name: &str, files: &[(&str, &str)]) -> Open {
        let place: Place = Place::new(name, &[]);
        for (path, text) in files {
            let path: PathBuf = place.folder.join(path);
            std::fs::create_dir_all(path.parent().expect("a file is in a folder")).expect("the folder can be made");
            std::fs::write(path, text).expect("the file can be written");
        }
        let program: Program<AppState> = place.start();
        Open { place, program }
    }

    /// Presses the row of `path`, and waits for its text.
    fn show(&mut self, path: &str) {
        tap(&mut self.program, &RowKey::File(path.to_string()));
        self.read(path);
    }

    /// Frames until the page of `path` knows what the disk holds.
    fn read(&mut self, path: &str) {
        let started: std::time::Instant = std::time::Instant::now();
        while self.in_file(path, |file, _| file.is_reading()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(120), "the read ends");
            std::thread::sleep(std::time::Duration::from_millis(1));
            frame(&mut self.program);
        }
        frame(&mut self.program);
        frame(&mut self.program);
    }

    /// Frames until the names and colors of the `.gogo` file at `path` are those
    /// of its text now, also those from a file it `uses`: a thread reads them.
    /// No time passes for the program: what waits a while to be kept waits on.
    fn read_names(&mut self, path: &str) {
        let started: std::time::Instant = std::time::Instant::now();
        let mut is_reading: bool = true;
        while is_reading {
            assert!(started.elapsed() < std::time::Duration::from_secs(20), "the names are read");
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.program.frame(WINDOW_SIZE_EPX, 0.0);
            self.in_file(path, |_, host| assert!(host.with_child_page(FILE.preview, |preview: &mut PreviewPage, _| is_reading = preview.is_compiling()), "a `.gogo` file"));
        }
        frame(&mut self.program);
    }

    fn pane(&self, path: &str) -> Option<NodeId> {
        content(&self.program).row_for_key(PROJECT.panes, &ItemKey::from(path))
    }

    /// Calls `call` with the page of the open file at `path`.
    fn in_file<R>(&mut self, path: &str, call: impl FnOnce(&mut FilePage, &mut Host<'_, AppState>) -> R) -> R {
        let pane: NodeId = self.pane(path).unwrap_or_else(|| panic!("no pane for `{path}`"));
        let mut answer: Option<R> = None;
        self.program.with_child_page(shown_box(&self.program), |_: &mut storvald::project_page::ProjectPage, host| {
            host.with_child_page(PROJECT.open_files.at(pane).content, |file: &mut FilePage, host| answer = Some(call(file, host)));
        });
        answer.unwrap_or_else(|| panic!("no page for `{path}`"))
    }

    fn rect(&mut self, path: &str, node: impl NodeName) -> RectEpx {
        let node: NodeId = node.node();
        self.in_file(path, |_, host| if host.ui.runtime.resolved().gone(&host.ui.page, node) { RectEpx::default() } else { host.ui.layout().expect("laid out").rect(node) })
    }

    /// The words of a Label, a Button's words or a Document's text.
    fn words(&mut self, path: &str, node: impl NodeName) -> String {
        let node: NodeId = node.node();
        self.in_file(path, |_, host| host.ui.source_of(node).or_else(|| host.ui.text_of(node)).unwrap_or_default().to_string())
    }

    /// The file's text, as it is typed in.
    fn text(&mut self, path: &str) -> String {
        self.words(path, FILE.code)
    }

    fn on_disk(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.place.folder.join(path)).expect("the file can be read")
    }

    /// Another program writes `text` into the file at `path`, and the OS tells
    /// of it.
    fn write_elsewhere(&mut self, path: &str, text: &str) {
        std::fs::write(self.place.folder.join(path), text).expect("the file can be written");
        self.tell(path);
    }

    /// The OS tells that the file at `path` changed.
    fn tell(&mut self, path: &str) {
        self.program.files_changed(&[self.place.folder.join(path)]);
        self.read(path);
    }

    /// A press in the middle of `node`, of the page of the file at `path`.
    fn press(&mut self, path: &str, node: impl NodeName) {
        let at: RectEpx = self.rect(path, node);
        assert!(at.h > Epx::ZERO, "it shows");
        tap_at(&mut self.program, at.center());
        frame(&mut self.program);
    }

    /// A press in the text of `path`, then the caret at its start.
    fn type_at_start(&mut self, path: &str, words: &str) {
        self.press(path, FILE.code);
        self.key(Key::Home, Mods::CTRL);
        self.type_words(words);
    }

    fn type_words(&mut self, words: &str) {
        for letter in words.chars() {
            self.program.key(Key::Char(letter), Mods::NONE);
        }
        frame(&mut self.program);
        frame(&mut self.program);
    }

    fn key(&mut self, key: Key, mods: Mods) {
        self.program.key(key, mods);
        frame(&mut self.program);
        frame(&mut self.program);
    }

    /// A point on the second letter of `words`, which the text of `path` has
    /// once, in view.
    fn point_of(&mut self, path: &str, words: &str) -> PointEpx {
        let text: String = self.text(path);
        assert_eq!(text.matches(words).count(), 1, "`{words}`");
        let letter: SourceByte = SourceByte(text.find(words).expect("just counted") + 1);
        let code: RectEpx = self.rect(path, FILE.code);
        self.in_file(path, |_, host| {
            let points = (0..code.h.0 as usize / 6).flat_map(|row| (0..code.w.0 as usize / 2).map(move |column| PointEpx { x: code.x + Epx(column as f32 * 2.0), y: code.y + Epx(row as f32 * 6.0) }));
            points.filter(|at| host.letter_at(FILE.code, *at) == Some(letter)).nth(3).expect("the letter shows")
        })
    }

    /// The mouse goes to `at` with `mods` held, and a frame after it.
    fn hover(&mut self, at: PointEpx, mods: Mods) {
        self.program.set_mods(mods);
        self.program.mouse_moved(at, 9.0, mods);
        frame(&mut self.program);
        frame(&mut self.program);
    }

    /// A click at `at` with `mods` held.
    fn click(&mut self, at: PointEpx, mods: Mods) {
        self.hover(at, mods);
        self.program.mouse_button(Buttons::PRIMARY, true, at, 20.0, mods);
        self.program.mouse_button(Buttons::PRIMARY, false, at, 20.1, mods);
        self.program.set_mods(Mods::NONE);
        frames_asked_for(&mut self.program);
    }

    /// The lines under letters of the text of `path`, each as thick as
    /// `thickness`, by color.
    fn lines_under_letters(&mut self, path: &str, thickness: Epx) -> Vec<String> {
        let code: RectEpx = self.rect(path, FILE.code);
        self.in_file(path, |_, host| {
            let lines = host.ui.draws.iter().filter_map(|draw| match draw {
                Draw::Line { rect, color, .. } if rect.h == thickness && code.contains(rect.origin()) => Some(color.0.iter().map(|part| format!("{part:02X}")).collect::<String>()),
                _ => None,
            });
            lines.collect()
        })
    }

    /// How many lines a link's are.
    fn underlines(&mut self, path: &str) -> usize {
        self.lines_under_letters(path, Epx(1.0)).len()
    }

    /// A press in the text of `path`, then the caret right after the first
    /// `words` of it, at the end of what is written there.
    fn caret_after(&mut self, path: &str, words: &str) {
        self.press(path, FILE.code);
        let at: usize = self.text(path).find(words).unwrap_or_else(|| panic!("no `{words}`")) + words.len();
        self.in_file(path, |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(at)..SourceByte(at)));
        frames_asked_for(&mut self.program);
    }

    /// The rows in view of the list under the caret of `path`, each as
    /// "word note", the one that Tab writes after a `>`. None: no list shows.
    fn offered(&mut self, path: &str) -> Vec<String> {
        frames_asked_for(&mut self.program);
        let list: RectEpx = self.rect(path, FILE.word_rows);
        self.in_file(path, |_, host| {
            let ui: &PageUi = host.ui;
            let picked: Option<RectEpx> = ui.selected_keys(FILE.word_rows).first().and_then(|key| ui.row_for_key(FILE.word_rows, key)).zip(ui.layout()).map(|(row, layout)| layout.rect(row));
            let mut rows: Vec<(RectEpx, String)> = Vec::new();
            for draw in &ui.draws {
                let Draw::Text { rect, text, .. } = draw else { continue };
                let word: &str = ui.page.str(*text);
                if !list.contains(rect.center()) || word.is_empty() {
                    continue;
                }
                match rows.last_mut().filter(|(row, _)| (row.center().y - rect.center().y).0.abs() < 8.0) {
                    Some((_, words)) => *words += &format!(" {word}"),
                    None => rows.push((*rect, word.to_string())),
                }
            }
            rows.sort_by(|(a, _), (b, _)| a.y.0.total_cmp(&b.y.0));
            rows.into_iter().map(|(rect, words)| if picked.is_some_and(|picked| picked.contains(rect.center())) { format!("> {words}") } else { words }).collect()
        })
    }

    /// What the lit row of that list does, as the list says it.
    fn explained(&mut self, path: &str) -> String {
        if self.rect(path, FILE.word_says).h > Epx::ZERO { self.words(path, FILE.word_says_text) } else { String::new() }
    }

    /// The line of the text of `path` that has the caret, with a `|` there.
    fn line(&mut self, path: &str) -> String {
        let text: String = self.text(path);
        let caret: usize = self.in_file(path, |_, host| host.ui.lone_caret(FILE.code)).expect("one caret").0;
        let start: usize = text[..caret].rfind('\n').map_or(0, |end| end + 1);
        let end: usize = text[caret..].find('\n').map_or(text.len(), |length| caret + length);
        format!("{}|{}", &text[start..caret], &text[caret..end])
    }

    /// Where a caret right after the first `words` of the text of `path` shows.
    fn place_box(&mut self, path: &str, words: &str) -> RectEpx {
        let at: usize = self.text(path).find(words).unwrap_or_else(|| panic!("no `{words}`")) + words.len();
        self.in_file(path, |_, host| host.place_box(FILE.code, SourceByte(at))).expect("it is in view")
    }

    /// Waits until the page of `path` was made of the text as it is now.
    fn until_names(&mut self, path: &str) {
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(3));
            frame(&mut self.program);
        }
        frames_asked_for(&mut self.program);
        self.press(path, FILE.code);
    }

    /// The colors of the bars in the text of `path`, from the top.
    fn bars(&mut self, path: &str) -> Vec<String> {
        self.lines_under_letters(path, Epx(2.0))
    }

    /// What is selected in the text of `path`.
    fn selected(&mut self, path: &str) -> String {
        self.in_file(path, |_, host| host.ui.selected_source(FILE.code).unwrap_or_default().to_string())
    }

    /// The open files, by the order of their panes.
    fn open_files(&mut self) -> Vec<String> {
        let mut files: Vec<String> = Vec::new();
        self.program.with_child_page(shown_box(&self.program), |project: &mut storvald::project_page::ProjectPage, _| files = project.open_files().to_vec());
        files
    }

    /// The names of the boxes with an outline on the page that the `.gogo`
    /// file at `path` makes.
    fn outlined(&mut self, path: &str) -> Vec<String> {
        self.in_file(path, |_, host| {
            let mut names: Vec<String> = Vec::new();
            host.with_child_page(FILE.preview, |_: &mut PreviewPage, host| {
                host.with_child_page(preview_page::NAMES.page, |_: &mut FileOnlyPage, host| {
                    names = host.ui.marks().iter().map(|(node, _)| host.ui.page.str(host.ui.page.nodes[node.index()].name).to_string()).collect();
                });
            });
            names
        })
    }

    /// The words drawn on the page that the `.gogo` file at `path` makes.
    fn preview_words(&mut self, path: &str) -> Vec<String> {
        self.in_file(path, |_, host| {
            let mut words: Vec<String> = Vec::new();
            host.with_child_page(FILE.preview, |_: &mut PreviewPage, host| {
                host.with_child_page(preview_page::NAMES.page, |_: &mut FileOnlyPage, host| {
                    words = host.ui.draws.iter().filter_map(|draw| if let Draw::Text { text, .. } = draw { Some(host.ui.page.str(*text).to_string()) } else { None }).collect();
                });
            });
            words
        })
    }

    /// Drags the tab of `path` to the right side of the files: it shows beside
    /// the others.
    fn dock_beside(&mut self, path: &str) {
        let ui: &PageUi = content(&self.program);
        let layout = ui.layout().expect("laid out");
        let tab: NodeId = (0..ui.page.nodes.len()).map(NodeId::from_index).find(|tab| ui.page.nodes[tab.index()].kind == Kind::Tab && layout.rect(*tab).w > Epx::ZERO && ui.page.descendants(*tab).any(|node| ui.text_of(node) == Some(path))).expect("its tab shows");
        let pane: RectEpx = layout.rect(self.pane(path).expect("it is open"));
        let (from, to): (PointEpx, PointEpx) = (layout.rect(tab).center(), PointEpx { x: pane.right() - Epx(20.0), y: pane.center().y });
        self.program.mouse_moved(from, 5.0, Mods::NONE);
        self.program.mouse_button(Buttons::PRIMARY, true, from, 5.1, Mods::NONE);
        self.program.mouse_moved(to, 5.2, Mods::NONE);
        frame(&mut self.program);
        self.program.mouse_button(Buttons::PRIMARY, false, to, 5.3, Mods::NONE);
        frames_asked_for(&mut self.program);
    }

    /// The names on the tabs that show a dot, and on those that show a cross.
    fn dots_and_crosses(&self) -> (Vec<String>, Vec<String>) {
        let ui: &PageUi = content(&self.program);
        let layout = ui.layout().expect("laid out");
        let shown = |tab: NodeId, name: &str| ui.page.descendants(tab).find(|node| ui.page.str(ui.page.nodes[node.index()].name).rsplit('/').next() == Some(name)).filter(|node| layout.rect(*node).w > Epx::ZERO && !ui.runtime.resolved().hidden(&ui.page, *node));
        let tabs: Vec<(String, bool, bool)> = (0..ui.page.nodes.len())
            .map(NodeId::from_index)
            .filter(|node| ui.page.nodes[node.index()].kind == Kind::Tab && layout.rect(*node).w > Epx::ZERO)
            .filter_map(|tab| Some((ui.text_of(shown(tab, "title")?)?.to_string(), shown(tab, "dot").is_some(), shown(tab, "close").is_some() || shown(tab, "closeNotSaved").is_some())))
            .collect();
        (tabs.iter().filter(|tab| tab.1).map(|tab| tab.0.clone()).collect(), tabs.iter().filter(|tab| tab.2).map(|tab| tab.0.clone()).collect())
    }

    /// The files that are not saved, as the window knows them.
    fn unsaved(&self) -> Vec<String> {
        self.program.app().unsaved_files.iter().map(|file: &UnsavedFile| file.path.clone()).collect()
    }

    /// Storvald was ended by force, and starts again.
    fn start_again(&mut self) {
        self.program = self.place.start();
        frame(&mut self.program);
    }

    /// What is kept for the next start: the files and what was typed.
    fn kept(&self) -> Vec<(String, String)> {
        let places = std::fs::read_dir(self.place.data.join("unsaved")).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|place| place.extension().is_some_and(|ending| ending == "json"));
        let mut kept: Vec<(String, String)> = places.filter_map(|place| Kept::read(&place)).map(|kept| (kept.path, kept.typed)).collect();
        kept.sort();
        kept
    }

    /// Waits until that is `wanted`: a thread writes it.
    #[track_caller]
    fn until_kept(&self, wanted: &[(&str, &str)]) {
        let started: std::time::Instant = std::time::Instant::now();
        while !self.kept().iter().map(|(path, typed)| (path.as_str(), typed.as_str())).eq(wanted.iter().copied()) {
            assert!(started.elapsed() < std::time::Duration::from_secs(10), "{:?}, not {wanted:?}", self.kept());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    /// What the bar over the text of `path` says; "" while it does not show.
    fn bar(&mut self, path: &str) -> String {
        if self.rect(path, FILE.save_bar).h > Epx::ZERO { self.words(path, FILE.save_words) } else { String::new() }
    }
}

/// What is typed comes to the disk at Ctrl+S, and by itself when the person
/// leaves the text: for another file, for another tab by a key, for a list of
/// the side pane, for another program, for another page of the window, and at
/// the close. Until then the file's tab shows a dot in the place of its cross,
/// and the file that was only looked at stays in its pane.
///
/// Red when a way out of a text loses what was typed, when a letter is written
/// at each key, or when the dot lies.
#[test]
fn what_is_typed_is_saved_when_the_person_leaves() {
    let mut open: Open = Open::with("typing_saves", &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    open.show("a.txt");
    assert_eq!(open.dots_and_crosses(), (vec![], vec!["a.txt".to_string()]));
    open.type_at_start("a.txt", "x");
    assert_eq!((open.text("a.txt").as_str(), open.on_disk("a.txt").as_slice()), ("xone\n", &b"one\n"[..]), "not at each key");
    assert_eq!((open.dots_and_crosses(), open.unsaved()), ((vec!["a.txt".to_string()], vec![]), vec!["a.txt".to_string()]));
    assert!(page(&open.program).temporary_files().is_empty(), "a file that is typed in stays");
    // Typed and taken back: nothing to save.
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((open.dots_and_crosses().0.len(), open.unsaved().len()), (0, 0));
    open.key(Key::Char('y'), Mods::CTRL);
    open.key(Key::Char('s'), Mods::CTRL);
    assert_eq!((open.on_disk("a.txt").as_slice(), open.dots_and_crosses()), (&b"xone\n"[..], (vec![], vec!["a.txt".to_string()])), "Ctrl+S");

    // The other file, by a press in the tree.
    open.type_words("y");
    open.show("b.txt");
    assert_eq!(open.on_disk("a.txt"), b"xyone\n", "a press on another file");
    open.type_at_start("b.txt", "1");
    open.key(Key::Tab, Mods::CTRL);
    assert_eq!(open.on_disk("b.txt"), b"1two\n", "Ctrl+Tab");
    open.type_at_start("a.txt", "");
    open.key(Key::End, Mods::NONE);
    open.type_words("p");
    open.key(Key::Char('p'), Mods::CTRL);
    open.type_words("b.txt");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!(open.on_disk("a.txt"), b"xyonep\n", "Ctrl+P");
    open.show("a.txt");
    open.press("a.txt", FILE.code);
    open.key(Key::Backspace, Mods::NONE);
    open.show("a.txt");
    assert_eq!(open.on_disk("a.txt").len(), 6, "a press on its own row");
    open.press("a.txt", FILE.code);
    open.type_words("z");
    tap(&mut open.program, &RowKey::List(storvald::side_rows::List::Todos));
    assert_eq!(open.on_disk("a.txt").len(), 7, "a press in the side pane");
    open.type_at_start("a.txt", "2");
    open.program.focus_lost();
    assert_eq!(open.on_disk("a.txt").len(), 8, "another program");
    open.type_words("3");
    open.program.tap(home_tab(&open.program), 1000.0);
    frame(&mut open.program);
    assert_eq!(open.on_disk("a.txt").len(), 9, "another page");
    assert!(open.unsaved().is_empty());
    let tab: NodeId = project_tab(&open.program, 0);
    let at: RectEpx = open.program.ui().layout().expect("laid out").rect(tab);
    tap_at(&mut open.program, PointEpx { x: at.x + Epx(12.0), y: at.center().y });
    open.type_at_start("a.txt", "4");
    open.program.quitting();
    assert_eq!(open.on_disk("a.txt").len(), 10, "the close");
}

/// With two files side by side, the one that is left for the other by Ctrl+P
/// stays in view, and is saved.
///
/// Red when its dot stays until the window loses the keyboard.
#[test]
fn a_file_left_by_ctrl_p_is_saved_where_it_stays_in_view() {
    let mut open: Open = Open::with("typing_split", &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    open.show("b.txt");
    // b's tab dragged to the right half of the pane.
    let pane: RectEpx = open.rect("b.txt", FILE.code);
    let from: PointEpx = PointEpx { x: pane.x + Epx(130.0), y: pane.y - Epx(46.0) };
    let to: PointEpx = PointEpx { x: pane.right() - Epx(20.0), y: pane.center().y };
    for (phase, at, t) in [(Phase::Down, from, 900.0), (Phase::Move, PointEpx { x: from.x + Epx(40.0), y: from.y + Epx(40.0) }, 900.1), (Phase::Move, to, 900.2), (Phase::Up, to, 900.3)] {
        open.program.touch(phase, at, t);
        frame(&mut open.program);
    }
    for _ in 0..30 {
        frame(&mut open.program);
    }
    assert!(open.rect("a.txt", FILE.code).right() <= open.rect("b.txt", FILE.code).x, "side by side: {:?} {:?}", open.rect("a.txt", FILE.code), open.rect("b.txt", FILE.code));
    open.type_at_start("a.txt", "y");
    assert_eq!(open.unsaved(), ["a.txt"]);
    open.key(Key::Char('p'), Mods::CTRL);
    open.type_words("b.txt");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!((open.on_disk("a.txt").as_slice(), open.unsaved().len()), (&b"yxone\n"[..], 0));
}

/// A new session of Claude starts after the file was saved: it reads what the
/// person sees.
#[test]
fn claude_finds_what_was_typed() {
    let mut open: Open = Open::with("typing_claude", &[("a.txt", "one\n")]);
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    start_session_by(&mut open.program, &RowKey::NewSession);
    assert_eq!(open.on_disk("a.txt"), b"xone\n");
    open.place.programs.chat(0);
}

/// A save gives a file back as it was written but for what was typed: its line
/// ends, the mark before its first letter, its UTF-16.
#[test]
fn a_file_is_saved_as_it_was_written() {
    let mut open: Open = Open::with("typing_bytes", &[]);
    let utf_16 = |text: &str| -> Vec<u8> { [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect() };
    for (path, before, after) in [("ends.txt", b"a\r\nb\r\nc\nd".to_vec(), b"x\r\na\r\nb\r\nc\nd".to_vec()), ("mark.txt", b"\xEF\xBB\xBFa\n".to_vec(), b"\xEF\xBB\xBFx\na\n".to_vec()), ("wide.txt", utf_16("é\n"), utf_16("x\né\n"))] {
        std::fs::write(open.place.folder.join(path), &before).expect("the file can be written");
        open.program.files_changed(&[open.place.folder.join(path)]);
        until(&mut open.program, |program| page(program).rows().iter().any(|row| row.path == path));
        open.show(path);
        open.type_at_start(path, "x");
        open.key(Key::Enter, Mods::NONE);
        open.key(Key::Char('s'), Mods::CTRL);
        assert_eq!(open.on_disk(path), after, "{path}");
    }
}

/// What Claude writes into an open file comes into its text as one step of
/// undo, with the caret at its letter: Ctrl+Z brings back what Claude took.
/// With changes of the person's own in other lines, both stay, and a save
/// writes both; also when the OS has not told of Claude's yet.
///
/// Red when a file that another program wrote shows its old text, loses what
/// was typed, or is written over.
#[test]
fn what_claude_writes_comes_in_beside_what_was_typed() {
    let mut open: Open = Open::with("typing_merge", &[("a.txt", "one\ntwo\nthree\nfour\n")]);
    open.show("a.txt");
    open.type_at_start("a.txt", "");
    open.write_elsewhere("a.txt", "zero\none\ntwo\nthree\n");
    assert_eq!((open.text("a.txt").as_str(), open.unsaved().len()), ("zero\none\ntwo\nthree\n", 0));
    open.type_words("x");
    assert_eq!(open.text("a.txt"), "zero\nxone\ntwo\nthree\n", "the caret is at its letter");
    open.key(Key::Char('z'), Mods::CTRL);
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((open.text("a.txt").as_str(), open.unsaved().len()), ("one\ntwo\nthree\nfour\n", 1), "one step of undo, and it is not on the disk");
    open.key(Key::Char('y'), Mods::CTRL);
    assert_eq!(open.unsaved().len(), 0);

    open.type_words("my ");
    open.write_elsewhere("a.txt", "zero\none\ntwo\nthree\nlast\n");
    assert_eq!((open.text("a.txt").as_str(), open.unsaved().len()), ("zero\nmy one\ntwo\nthree\nlast\n", 1));
    assert_eq!(open.bar("a.txt"), "", "nothing to ask");
    open.key(Key::Char('s'), Mods::CTRL);
    assert_eq!(open.on_disk("a.txt"), b"zero\nmy one\ntwo\nthree\nlast\n");
    // The OS tells of Storvald's own save too: nothing is read for it.
    open.program.files_changed(&[open.place.folder.join("a.txt")]);
    assert!(!open.in_file("a.txt", |file, _| file.is_reading()));
    open.type_words("new ");
    std::fs::write(open.place.folder.join("a.txt"), "zero\nmy one\ntwo\nthree\nthe last\n").expect("the file can be written");
    open.key(Key::Char('s'), Mods::CTRL);
    assert_eq!(open.on_disk("a.txt"), b"zero\nmy new one\ntwo\nthree\nthe last\n", "not told of yet");
    assert_eq!((open.text("a.txt").as_str(), open.unsaved().len()), ("zero\nmy new one\ntwo\nthree\nthe last\n", 0));
}

/// Lines that both changed wait for the person: a bar shows both sides, no
/// save writes over Claude's, and the pane stays open. "Keep mine" and "Take
/// theirs" do what they say, and the file is then saved.
///
/// Red when one side is written over the other with no question.
#[test]
fn lines_that_both_changed_are_asked_about() {
    for takes_theirs in [false, true] {
        let mut open: Open = Open::with(if takes_theirs { "typing_theirs" } else { "typing_mine" }, &[("a.txt", "one\ntwo\nthree\n")]);
        open.show("a.txt");
        open.type_at_start("a.txt", "my ");
        open.write_elsewhere("a.txt", "their one\ntwo\nthree!\n");
        assert_eq!(open.text("a.txt"), "my one\ntwo\nthree!\n", "what only one changed comes at once");
        let says: String = open.bar("a.txt");
        assert!(says.contains("Line 1, yours:\n\n```\nmy one\n```") && says.contains("Theirs:\n\n```\ntheir one\n```"), "{says}");
        open.key(Key::Char('s'), Mods::CTRL);
        open.key(Key::Char('w'), Mods::CTRL);
        assert!(open.program.may_close(), "what was typed is kept for the next start");
        assert!(open.pane("a.txt").is_some(), "its pane stays");
        assert_eq!(open.on_disk("a.txt"), b"their one\ntwo\nthree!\n", "nothing is written");
        open.press("a.txt", if takes_theirs { FILE.take_theirs } else { FILE.keep_mine });
        let wanted: &str = if takes_theirs { "their one\ntwo\nthree!\n" } else { "my one\ntwo\nthree!\n" };
        assert_eq!((open.text("a.txt").as_str(), open.on_disk("a.txt").as_slice(), open.bar("a.txt").as_str(), open.unsaved().len()), (wanted, wanted.as_bytes(), "", 0));
        assert!(open.program.may_close());
        // The person's other way out: the lines made the same by hand.
        open.type_words("again ");
        open.key(Key::Char('w'), Mods::CTRL);
        assert!(open.pane("a.txt").is_none(), "saved, so its pane closes");
        assert!(String::from_utf8_lossy(&open.on_disk("a.txt")).contains("again"));
    }
}

/// A file that cannot be written stays open and says why, and the project's
/// tab stays for it. "Try again" saves it once it can be, "Drop my changes"
/// takes them out, and Ctrl+Z brings them back.
#[test]
fn a_file_that_cannot_be_saved_says_why() {
    let mut open: Open = Open::with("typing_refused", &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    let path: PathBuf = open.place.folder.join("a.txt");
    let set_read_only = |is: bool| set_read_only(&path, is);
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    set_read_only(true);
    open.show("b.txt");
    assert_eq!((open.unsaved(), open.dots_and_crosses().0), (vec!["a.txt".to_string()], vec!["a.txt".to_string()]));
    let tab: NodeId = project_tab(&open.program, 0);
    let close: NodeId = open.program.ui().page.descendants(tab).find(|node| open.program.ui().page.str(open.program.ui().page.nodes[node.index()].name).ends_with("close")).expect("its cross");
    let at: PointEpx = open.program.ui().layout().expect("laid out").rect(close).center();
    tap_at(&mut open.program, at);
    assert_eq!(open.program.app().tabs.projects.len(), 1, "the project's tab stays");
    frame(&mut open.program);
    assert_eq!(content(&open.program).picked_tab(PROJECT.panes), Some(project_page::Pane::File(ItemKey::from("a.txt"))), "and shows the file");
    assert_eq!(open.bar("a.txt"), "Cannot save file `a.txt`. The file is read-only. Your changes are only in this window.");
    // The X on Home takes it off the list no more than the one on its tab.
    let folder: PathBuf = open.place.folder.clone();
    assert!(open.program.with_page(|_: &mut ShellPage, host| host.app.settings.note_opened(folder.clone())));
    let home: PointEpx = open.program.ui().layout().expect("laid out").rect(home_tab(&open.program)).center();
    tap_at(&mut open.program, home);
    let ui: &PageUi = content(&open.program);
    let x: NodeId = home_page::NAMES.projects.at(ui.rows(home_page::NAMES.projects)[0]).remove;
    let at: PointEpx = ui.layout().expect("laid out").rect(x).center();
    tap_at(&mut open.program, at);
    assert_eq!((open.program.app().tabs.projects.len(), open.program.app().settings.recent_projects.len()), (1, 1), "nothing typed is lost");
    assert_eq!(content(&open.program).picked_tab(PROJECT.panes), Some(project_page::Pane::File(ItemKey::from("a.txt"))), "and the file shows");
    open.press("a.txt", FILE.save_again);
    assert_ne!(open.bar("a.txt"), "");
    set_read_only(false);
    open.press("a.txt", FILE.save_again);
    assert_eq!((open.on_disk("a.txt").as_slice(), open.bar("a.txt").as_str(), open.unsaved().len()), (&b"xone\n"[..], "", 0));

    set_read_only(true);
    open.press("a.txt", FILE.code);
    open.type_words("y");
    open.key(Key::Char('s'), Mods::CTRL);
    assert_ne!(open.bar("a.txt"), "");
    open.press("a.txt", FILE.drop_changes);
    assert_eq!((open.text("a.txt").as_str(), open.bar("a.txt").as_str(), open.unsaved().len()), ("xone\n", "", 0));
    open.press("a.txt", FILE.code);
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(open.text("a.txt").matches('y').count(), 1, "Ctrl+Z brings them back");
    set_read_only(false);
    open.key(Key::Char('s'), Mods::CTRL);
    assert_eq!(open.on_disk("a.txt").len(), 6);
}

/// What is typed and not saved is there at the next start of Storvald, however
/// this one ended: a second after the last letter it lies in Storvald's own
/// folder. The file is open again, with a dot, and Ctrl+Z takes all that was
/// typed back at once. Once the file is saved nothing is kept.
///
/// Red when typing is lost with the program, when it is written at each
/// letter, or when the next start has typing that was saved.
#[test]
fn typing_outlives_a_storvald_that_is_ended() {
    for path in ["a.txt", "b.md"] {
        let mut open: Open = Open::with(&format!("typing_ended_{}", path.len()), &[("a.txt", "one\n"), ("b.md", "# Two\n")]);
        let before: String = String::from_utf8(open.on_disk(path)).expect("a text");
        open.show(path);
        if path == "b.md" {
            open.press(path, FILE.edit_toggle);
        }
        open.type_at_start(path, "my ");
        for _ in 0..40 {
            frame(&mut open.program);
        }
        assert!(open.program.app().kept_typing.files().is_empty(), "not at each letter");
        frames_asked_for(&mut open.program);
        let typed: String = format!("my {before}");
        open.until_kept(&[(path, &typed)]);
        open.type_words("and ");
        frames_asked_for(&mut open.program);
        let typed: String = format!("my and {before}");
        open.until_kept(&[(path, &typed)]);

        open.start_again();
        assert_eq!(page(&open.program).open_files(), [path], "no tab was written down, and the file is open");
        open.read(path);
        assert_eq!((open.text(path), open.on_disk(path), open.dots_and_crosses().0, open.unsaved()), (typed.clone(), before.clone().into_bytes(), vec![path.to_string()], vec![path.to_string()]));
        assert!(open.rect(path, FILE.code).h > Epx::ZERO, "as it is written: there it was typed");
        assert_eq!(open.bar(path), "");
        open.press(path, FILE.code);
        open.key(Key::Char('z'), Mods::CTRL);
        assert_eq!((open.text(path), open.unsaved().len()), (before.clone(), 0), "one step");
        open.until_kept(&[]);
        open.key(Key::Char('y'), Mods::CTRL);
        assert_eq!((open.text(path), open.unsaved().len()), (typed.clone(), 1));
        open.program.focus_lost();
        assert_eq!(open.on_disk(path), typed.as_bytes(), "saved as any typing is");
        open.until_kept(&[]);

        open.start_again();
        open.show(path);
        assert_eq!((open.dots_and_crosses().0.len(), open.unsaved().len(), open.on_disk(path)), (0, 0, typed.into_bytes()));
    }
}

/// Typing that was kept comes together with what another program wrote while
/// Storvald did not run, as it does while it runs.
///
/// Red when the next start writes over the other program's lines, or loses
/// the typing of a file that is gone.
#[test]
fn kept_typing_meets_what_another_program_wrote_meanwhile() {
    const GONE: &str = " Your changes are only in this window.";
    /// A name, what the other program wrote (`None`: it deleted the file),
    /// the text that shows, what the bar starts with, and whether it waits to
    /// be saved.
    type Wrote<'a> = (&'a str, Option<&'a [u8]>, &'a str, String, bool);
    let wrote: [Wrote; 6] = [
        ("other_lines", Some(b"one\ntwo\nthree!\n"), "my one\ntwo\nthree!\n", String::new(), true),
        ("the_same", Some(b"my one\ntwo\nthree\n"), "my one\ntwo\nthree\n", String::new(), false),
        ("same_lines", Some(b"their one\ntwo\nthree\n"), "my one\ntwo\nthree\n", "Another program changed the same lines as you.".to_string(), true),
        ("deleted", None, "my one\ntwo\nthree\n", format!("Another program deleted this file.{GONE}"), true),
        ("no_text", Some(b"\0\x01"), "my one\ntwo\nthree\n", format!("Another program wrote something else than text into this file.{GONE}"), true),
        ("old_page", Some(b"caf\xE9\n"), "my one\ntwo\nthree\n", format!("Another program wrote this file anew, and not in UTF-8.{GONE}"), true),
    ];
    for (name, bytes, text, bar, is_unsaved) in wrote {
        let mut open: Open = Open::with(&format!("typing_meets_{name}"), &[("a.txt", "one\ntwo\nthree\n")]);
        open.show("a.txt");
        open.type_at_start("a.txt", "my ");
        frames_asked_for(&mut open.program);
        open.until_kept(&[("a.txt", "my one\ntwo\nthree\n")]);
        let path: PathBuf = open.place.folder.join("a.txt");
        match bytes {
            Some(bytes) => std::fs::write(&path, bytes).expect("the file can be written"),
            None => std::fs::remove_file(&path).expect("the file can be deleted"),
        }
        open.start_again();
        open.read("a.txt");
        let says: String = open.bar("a.txt");
        assert!(if bar.is_empty() { says.is_empty() } else { says.starts_with(&bar) }, "{name}: {says}");
        assert_eq!((open.text("a.txt").as_str(), open.unsaved().len()), (text, usize::from(is_unsaved)), "{name}");
        if !is_unsaved {
            open.until_kept(&[]);
        }
        open.program.focus_lost();
        let saved: Option<Vec<u8>> = if name == "other_lines" { Some(text.as_bytes().to_vec()) } else { bytes.map(<[u8]>::to_vec) };
        assert_eq!(std::fs::read(&path).ok(), saved, "{name}");
    }

    // Kept, and the same as on the disk: nothing waits to be saved.
    let mut open: Open = Open::with("typing_meets_nothing", &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    open.show("b.txt");
    open.show("a.txt");
    open.program.quitting();
    let one = || "one\n".to_string();
    let mut typing: KeptTyping = KeptTyping::read(Some(&open.place.data));
    typing.keep(Kept { project: open.place.folder.clone(), path: "a.txt".to_string(), encoding: Encoding::Utf8, on_disk: one(), typed: one() });
    assert!(typing.settle());
    open.start_again();
    open.read("a.txt");
    frame(&mut open.program);
    assert_eq!((open.text("a.txt").as_str(), open.dots_and_crosses().0.len()), ("one\n", 0));
    open.until_kept(&[]);

    // One that was among the open files, and is gone.
    open.press("a.txt", FILE.code);
    open.type_words("x");
    frames_asked_for(&mut open.program);
    let path: PathBuf = open.place.folder.join("a.txt");
    set_read_only(&path, true);
    open.program.quitting();
    set_read_only(&path, false);
    std::fs::remove_file(&path).expect("the file can be deleted");
    open.start_again();
    open.read("a.txt");
    assert_eq!((open.text("a.txt").matches('x').count(), open.dots_and_crosses().0), (1, vec!["a.txt".to_string()]));
}

/// The window closes over a file that cannot be saved, with no question: the
/// next start has it. Its tab shows a dot before its page is made, and it is
/// saved once it can be, whether the person looked at it or not.
///
/// Red when the window asks about typing it keeps, or when a file nobody
/// looked at since the start stays as it was.
#[test]
fn the_window_closes_over_changes_it_keeps() {
    let mut open: Open = Open::with("typing_kept", &[("a.txt", "one\n"), ("b.txt", "two\n"), ("c.txt", "three\n")]);
    let path: PathBuf = open.place.folder.join("a.txt");
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    set_read_only(&path, true);
    open.show("b.txt");
    assert!(open.program.may_close());
    open.until_kept(&[("a.txt", "xone\n")]);
    open.program.quitting();

    open.start_again();
    assert_eq!((page(&open.program).open_files(), page(&open.program).temporary_files()), (&["a.txt".to_string(), "b.txt".to_string()][..], &["b.txt".to_string()][..]));
    assert_eq!((open.dots_and_crosses().0, open.unsaved().len()), (vec!["a.txt".to_string()], 0), "a dot, and no page yet");
    open.show("c.txt");
    assert_eq!(open.on_disk("a.txt"), b"one\n", "it is read-only still");
    open.show("a.txt");
    assert_eq!((open.text("a.txt").as_str(), open.unsaved()), ("xone\n", vec!["a.txt".to_string()]));

    open.show("b.txt");
    open.program.quitting();
    set_read_only(&path, false);
    open.start_again();
    assert_eq!(open.dots_and_crosses().0, ["a.txt"]);
    open.show("c.txt");
    assert_eq!((open.on_disk("a.txt").as_slice(), open.dots_and_crosses().0.len()), (&b"xone\n"[..], 0), "saved with no page");
    open.until_kept(&[]);
}

/// The program ends once what was typed is kept, however long that takes.
///
/// Red when the last letters of a large file are lost with the window.
#[test]
fn the_last_letters_are_kept_before_the_program_ends() {
    let text: String = "a line of a large file\n".repeat(100_000);
    let mut open: Open = Open::with("typing_last", &[("a.txt", &text)]);
    open.show("a.txt");
    set_read_only(&open.place.folder.join("a.txt"), true);
    open.type_at_start("a.txt", "x");
    open.program.quitting();
    let kept: Vec<(String, String)> = open.kept();
    assert_eq!(kept.iter().map(|(path, typed)| (path.as_str(), typed.len())).collect::<Vec<_>>(), [("a.txt", text.len() + 1)]);
    set_read_only(&open.place.folder.join("a.txt"), false);
}

/// Where what was typed cannot be kept either, the window asks before it
/// closes over it.
#[test]
fn the_window_asks_where_typing_cannot_be_kept() {
    let mut open: Open = Open::with("typing_not_kept", &[("a.txt", "one\n")]);
    // A file where its folder would be.
    std::fs::write(open.place.data.join("unsaved"), "").expect("the file can be written");
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    set_read_only(&open.place.folder.join("a.txt"), true);
    assert!(!open.program.may_close(), "the window asks");
    frame(&mut open.program);
    assert_eq!(open.program.ui().text_of(SHELL.closing_work), Some("Your changes in a.txt are not saved."));
    assert!(open.program.back(), "Esc keeps it open");
    frame(&mut open.program);
    set_read_only(&open.place.folder.join("a.txt"), false);
    assert!(open.program.may_close(), "saved by now");
    assert_eq!(open.on_disk("a.txt"), b"xone\n");
}

/// A file deleted while it was typed in is not made again by itself: the bar
/// asks. One with nothing typed says that it is missing, as a file that was
/// never there.
#[test]
fn a_deleted_file_is_not_made_again_by_itself() {
    let mut open: Open = Open::with("typing_deleted", &[("a.txt", "one\n"), ("b.txt", "two\n")]);
    let (a, b): (PathBuf, PathBuf) = (open.place.folder.join("a.txt"), open.place.folder.join("b.txt"));
    open.show("a.txt");
    open.type_at_start("a.txt", "x");
    std::fs::remove_file(&a).expect("the file can be deleted");
    open.tell("a.txt");
    assert_eq!(open.bar("a.txt"), "Another program deleted this file. Your changes are only in this window.");
    open.program.focus_lost();
    assert!(!a.exists(), "a checkout took it: no save brings it back");
    open.press("a.txt", FILE.save_again);
    assert_eq!((open.on_disk("a.txt").as_slice(), open.bar("a.txt").as_str()), (&b"xone\n"[..], ""));
    std::fs::remove_file(&a).expect("the file can be deleted");
    open.type_at_start("a.txt", "y");
    open.key(Key::Char('s'), Mods::CTRL);
    assert!(!a.exists() && !open.bar("a.txt").is_empty(), "not told of yet");
    open.press("a.txt", FILE.drop_changes);
    open.read("a.txt");
    assert_eq!((open.words("a.txt", FILE.note).as_str(), open.unsaved().len()), ("Missing file", 0));

    open.show("b.txt");
    std::fs::remove_file(&b).expect("the file can be deleted");
    open.tell("b.txt");
    open.read("b.txt");
    assert_eq!(open.words("b.txt", FILE.note), "Missing file");
    open.write_elsewhere("b.txt", "back\n");
    open.read("b.txt");
    assert_eq!(open.text("b.txt"), "back\n");
}

/// A text in an old code page shows, says why it cannot be typed in, and no
/// key changes it: a save would write `�` in the place of its letters.
#[test]
fn a_file_that_is_not_utf_8_is_only_read() {
    let mut open: Open = Open::with("typing_old_page", &[]);
    let bytes: &[u8] = b"caf\xE9\n";
    for path in ["old.txt", "old.md"] {
        std::fs::write(open.place.folder.join(path), bytes).expect("the file can be written");
        open.program.files_changed(&[open.place.folder.join(path)]);
        until(&mut open.program, |program| page(program).rows().iter().any(|row| row.path == path));
        open.show(path);
        assert!(open.bar(path).starts_with("This file is not written in UTF-8"), "{path}");
        assert_eq!(open.rect(path, FILE.edit_toggle).h, Epx::ZERO, "no Edit");
        open.key(Key::Char('v'), CTRL_SHIFT);
        let shown: NodeId = if path == "old.txt" { FILE.code.node() } else { FILE.markdown.node() };
        open.press(path, shown);
        open.type_words("x");
        open.program.focus_lost();
        assert_eq!((open.words(path, shown).as_str(), open.on_disk(path).as_slice()), ("caf\u{FFFD}\n", bytes));
    }
    // Written in UTF-8 by another program, it is typed in.
    open.show("old.txt");
    open.write_elsewhere("old.txt", "café\n");
    open.read("old.txt");
    assert_eq!(open.bar("old.txt"), "");
    open.type_at_start("old.txt", "x");
    assert_eq!(open.text("old.txt"), "xcafé\n");
}

/// "Edit" over a Markdown file shows it as it is written, with the same part
/// in view and the caret there, and "Done" as it reads, with what was typed.
/// Ctrl+Shift+V does the same. One who comes back with nothing scrolled finds
/// the caret where it was. An empty file has nothing to read, and is there to
/// type in; what Claude writes into it shows from its first line.
#[test]
fn a_markdown_file_is_read_and_typed_in_by_turns() {
    let text: String = (0..60).map(|part| format!("## Part {part}\n\nWords of **part** {part}.\n\n")).collect();
    let mut open: Open = Open::with("typing_markdown", &[("a.md", &text), ("none.md", "")]);
    open.show("a.md");
    let part_30: usize = text.find("## Part 30\n").expect("a part");
    open.in_file("a.md", |_, host| host.ui.runtime.set_place_at_top(FILE.markdown, SourceByte(part_30)));
    frame(&mut open.program);
    open.press("a.md", FILE.edit_toggle);
    assert_eq!(open.words("a.md", FILE.edit_toggle), "Done");
    assert!(open.rect("a.md", FILE.code).h > Epx::ZERO && open.rect("a.md", FILE.markdown).h == Epx::ZERO);
    assert_eq!(open.in_file("a.md", |_, host| host.ui.place_at_top(FILE.code)), Some(SourceByte(part_30)), "the same part in view");
    assert_eq!(open.in_file("a.md", |_, host| host.ui.input.focused()), Some(FILE.code.node()), "it has the keyboard");
    open.type_words("New. ");
    assert_eq!(open.unsaved(), ["a.md"]);
    open.key(Key::Char('v'), CTRL_SHIFT);
    assert!(open.rect("a.md", FILE.markdown).h > Epx::ZERO);
    assert!(open.words("a.md", FILE.markdown).contains("New. ## Part 30"), "what was typed shows");
    assert!(String::from_utf8_lossy(&open.on_disk("a.md")).contains("New. ## Part 30"), "and is saved");
    let caret = |open: &mut Open| open.in_file("a.md", |_, host| host.ui.runtime.selection_start(FILE.code));
    let was: Option<SourceByte> = caret(&mut open);
    assert_eq!(was, Some(SourceByte(part_30 + 5)));
    open.key(Key::Char('v'), CTRL_SHIFT);
    assert_eq!(caret(&mut open), was, "the caret is where it was");
    // What Claude writes shows in both.
    let changed: String = String::from_utf8(open.on_disk("a.md")).expect("UTF-8").replace("Part 2\n", "Part two\n");
    open.write_elsewhere("a.md", &changed);
    assert_eq!(open.text("a.md"), changed);
    open.press("a.md", FILE.edit_toggle);
    open.write_elsewhere("a.md", &changed.replace("Part 3\n", "Part three\n"));
    assert!(open.words("a.md", FILE.markdown).contains("Part three\n") && open.text("a.md").contains("Part three\n"));

    open.show("none.md");
    assert!(open.rect("none.md", FILE.code).h > Epx::ZERO, "an empty file is there to type in");
    open.write_elsewhere("none.md", "# Plan\n\nFirst.\n");
    assert_eq!(open.in_file("none.md", |_, host| host.ui.place_at_top(FILE.code)), Some(SourceByte(0)), "from its first line");
    assert_eq!(open.text("none.md"), "# Plan\n\nFirst.\n");
}

/// Ctrl+H: Enter or "Replace" puts the words in the place of the one selected
/// and goes to the next, "Replace all" in the place of all in one step of
/// undo, and the file is saved. Letters typed into the text while the find bar
/// shows keep its places and its count right. Ctrl+G shows the line typed,
/// Enter leaves the caret there and Esc goes back.
#[test]
fn replace_and_go_to_line() {
    let mut open: Open = Open::with("typing_replace", &[("a.txt", "one two\nOne\nthree one\n")]);
    open.show("a.txt");
    open.type_at_start("a.txt", "");
    open.key(Key::Char('h'), Mods::CTRL);
    open.type_words("one");
    assert_eq!(open.words("a.txt", FILE.find.count), "1 of 3");
    open.press("a.txt", FILE.replace_text);
    open.type_words("1");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!((open.text("a.txt").as_str(), open.words("a.txt", FILE.find.count).as_str()), ("1 two\nOne\nthree one\n", "1 of 2"));
    assert_eq!(open.on_disk("a.txt"), b"1 two\nOne\nthree one\n");
    // The person pressed elsewhere: the next place shows before it is replaced.
    open.press("a.txt", FILE.code);
    open.press("a.txt", FILE.replace_one);
    assert_eq!(open.text("a.txt"), "1 two\nOne\nthree one\n");
    open.press("a.txt", FILE.replace_all);
    assert_eq!((open.text("a.txt").as_str(), open.words("a.txt", FILE.find.count).as_str()), ("1 two\n1\nthree 1\n", "2 replaced"));
    open.press("a.txt", FILE.code);
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((open.text("a.txt").as_str(), open.words("a.txt", FILE.find.count).as_str()), ("1 two\nOne\nthree one\n", "2 of 2"), "with the place that was selected");
    open.key(Key::Home, Mods::CTRL);
    open.type_words("one ");
    assert_eq!(open.words("a.txt", FILE.find.count), "3 results", "found again as it is typed");
    open.press("a.txt", FILE.find.next);
    let selected = |open: &mut Open| open.in_file("a.txt", |_, host| host.ui.runtime.selected_places(FILE.code).map(|places| (places.start.0, places.end.0)));
    assert_eq!((selected(&mut open), open.words("a.txt", FILE.find.count)), (Some((10, 13)), "2 of 3".to_string()), "the next after the caret");
    assert!(open.program.back());
    frame(&mut open.program);
    assert_eq!((open.rect("a.txt", FILE.find.root).h, open.rect("a.txt", FILE.replace_bar).h), (Epx::ZERO, Epx::ZERO));

    open.key(Key::Char('g'), Mods::CTRL);
    assert_eq!(open.words("a.txt", FILE.line_count), "of 4");
    open.type_words("3");
    let caret = |open: &mut Open| open.in_file("a.txt", |_, host| host.ui.runtime.selection_start(FILE.code).map(|at| at.0));
    assert_eq!((selected(&mut open), caret(&mut open)), (None, Some(14)), "the line shows, with the caret at its start");
    assert!(open.program.back());
    frame(&mut open.program);
    frame(&mut open.program);
    assert_eq!((selected(&mut open), open.rect("a.txt", FILE.line_bar).h), (Some((10, 13)), Epx::ZERO), "Esc goes back");
    open.key(Key::Char('g'), Mods::CTRL);
    open.type_words("3");
    open.key(Key::Enter, Mods::NONE);
    open.type_words("x");
    assert_eq!(open.text("a.txt"), "one 1 two\nOne\nxthree one\n", "the caret is at the line's start, and the text has the keyboard");
}

/// The page a `.gogo` file makes follows the typing beside it, before any
/// save, in a window that sleeps when the program asks for no more frames.
///
/// Red when the page shows only after a save, or after the next touch of the
/// mouse.
#[test]
fn a_gogo_files_page_follows_the_typing() {
    let mut open: Open = Open::with("typing_gogo", &[("menu.gogo", "View menu {\n    Label hello text=\"Hello\"\n}\n")]);
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(34)..SourceByte(34)));
    frames_asked_for(&mut open.program);
    let mut typed: String = String::new();
    for letter in "Well, ".chars() {
        typed.push(letter);
        open.program.key(Key::Char(letter), Mods::NONE);
        frames_asked_for(&mut open.program);
        assert_eq!(open.preview_words("menu.gogo"), [format!("{typed}Hello")], "after each letter");
    }
    assert!(!String::from_utf8_lossy(&open.on_disk("menu.gogo")).contains("Well"), "before any save");
}

/// The box that the caret's line makes keeps its outline while the line is
/// typed in, in every frame. A line that comes above a box moves no outline to
/// another box.
///
/// Red when the page of each letter comes with no outline (it blinked as the
/// person typed, and was gone after the last letter), or when Enter outlines
/// the box that had the caret's new line before.
#[test]
fn the_outline_of_a_line_stays_while_it_is_typed_in() {
    // Many boxes: the page of a letter takes longer than the frame that shows
    // the letter waits for it.
    let more: String = (0..400).map(|at| format!("        Label more{at} text=\"More\"\n")).collect();
    let text: String = format!("View menu {{\n    Label hello text=\"Hello\"\n    Label bye text=\"Bye\"\n    Column list {{\n{more}    }}\n}}\n");
    let mut open: Open = Open::with("typing_outline", &[("menu.gogo", &text)]);
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(34)..SourceByte(34)));
    open.key(Key::Right, Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!(open.outlined("menu.gogo"), ["hello"]);
    for letter in "Well, ".chars() {
        open.program.key(Key::Char(letter), Mods::NONE);
        for at in 0..8 {
            assert_eq!(open.outlined("menu.gogo"), ["hello"], "frame {at} after `{letter}`");
            frame(&mut open.program);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        frames_asked_for(&mut open.program);
        assert_eq!(open.outlined("menu.gogo"), ["hello"], "after `{letter}`");
    }
    assert_eq!(open.preview_words("menu.gogo")[..2], ["HWell, ello", "Bye"]);
    open.program.key(Key::End, Mods::NONE);
    open.program.key(Key::Enter, Mods::NONE);
    for at in 0..8 {
        assert!(!open.outlined("menu.gogo").contains(&"bye".to_string()), "frame {at} after Enter");
        frame(&mut open.program);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    frames_asked_for(&mut open.program);
    assert!(open.outlined("menu.gogo").is_empty(), "an empty line makes no box");
    open.type_words("Label new text=\"New\"");
    frames_asked_for(&mut open.program);
    assert_eq!(open.outlined("menu.gogo"), ["new"], "in the first page that has it");
}

/// A file that a page `uses`, typed in beside that page, changes the page at
/// each letter, before any save; so does undo.
///
/// Red when the page follows its own file alone, and the other one at a save.
#[test]
fn a_page_follows_the_typing_in_a_file_it_uses() {
    let mut open: Open = Open::with("typing_uses", &[("look.gogo", "$hello = \"Hello\"\n"), ("menu.gogo", "uses \"look.gogo\"\nView menu {\n    Label hello text=$hello\n}\n")]);
    open.show("look.gogo");
    // Typed in, it keeps its tab when another file is opened.
    open.type_at_start("look.gogo", " ");
    open.key(Key::Char('z'), Mods::CTRL);
    open.show("menu.gogo");
    open.dock_beside("menu.gogo");
    assert_eq!(open.preview_words("menu.gogo"), ["Hello"]);
    open.press("look.gogo", FILE.code);
    open.in_file("look.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(10)..SourceByte(10)));
    frames_asked_for(&mut open.program);
    let mut typed: String = String::new();
    for letter in "Well, ".chars() {
        typed.push(letter);
        open.program.key(Key::Char(letter), Mods::NONE);
        frames_asked_for(&mut open.program);
        assert_eq!(open.preview_words("menu.gogo"), [format!("{typed}Hello")], "after each letter");
    }
    assert!(!String::from_utf8_lossy(&open.on_disk("look.gogo")).contains("Well"), "before any save");
    // A word at a time.
    for _ in 0..2 {
        open.program.key(Key::Char('z'), Mods::CTRL);
        frames_asked_for(&mut open.program);
    }
    assert_eq!((open.preview_words("menu.gogo"), open.unsaved()), (vec!["Hello".to_string()], Vec::new()), "undone, and on the disk as it is");
}

/// A word half typed keeps the page before it, and its mistake shows once the
/// person stops typing.
///
/// Red when the mistake shows at each letter, or never.
#[test]
fn a_mistake_waits_until_the_typing_stops() {
    let mut open: Open = Open::with("typing_mistake", &[("menu.gogo", "View menu {\n    Label hello text=\"Hello\"\n}\n")]);
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(40)..SourceByte(40)));
    frames_asked_for(&mut open.program);
    let problem = |open: &mut Open| -> String {
        open.in_file("menu.gogo", |_, host| {
            let mut words: String = String::new();
            host.with_child_page(FILE.preview, |_: &mut PreviewPage, host| {
                let node: NodeId = preview_page::NAMES.problem.node();
                if !host.ui.runtime.resolved().gone(&host.ui.page, node) {
                    words = host.ui.source_of(node).unwrap_or_default().to_string();
                }
            });
            words
        })
    };
    for letter in ", font_size=40".chars() {
        open.program.key(Key::Char(letter), Mods::NONE);
        for _ in 0..6 {
            frame(&mut open.program);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!((problem(&mut open).as_str(), open.preview_words("menu.gogo")), ("", vec!["Hello".to_string()]), "at `{letter}`");
    }
    frames_asked_for(&mut open.program);
    assert_eq!(problem(&mut open), "", "whole");
    open.type_words(", siz=4");
    frames_asked_for(&mut open.program);
    assert!(problem(&mut open).starts_with("menu.gogo:2: error"), "{} in {}", problem(&mut open), open.text("menu.gogo"));
    open.key(Key::Char('z'), Mods::CTRL);
    frames_asked_for(&mut open.program);
    assert_eq!(problem(&mut open), "", "in {}", open.text("menu.gogo"));
}

const LOOK_FILE: &str = "theme {\n    $accent = #5B8CFF\n}\nstyle Card thickness=4\n";
const MENU_FILE: &str = "uses \"look.gogo\"\nstyle Own thickness=8\nView menu {\n    Column {\n    Divider one .Own,\n        color=$accent\n    Divider two .Card,\n        color=#FF8000\n    }\n}\n";

/// With Ctrl held, the name under the mouse is a link, and a click on it goes
/// to the line that writes it, in this file or in another, with the name
/// selected and the keyboard there. The file it was pressed in stays open, its
/// typing saved. F12 goes there from the caret.
///
/// Red when a name leads to another line, when a click with no Ctrl goes
/// anywhere, when the file left gives its pane to the other one, or when what
/// was typed there is lost.
#[test]
fn a_name_leads_to_where_it_is_written() {
    let mut open: Open = Open::with("typing_names", &[("look.gogo", LOOK_FILE), ("menu.gogo", MENU_FILE)]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let own: PointEpx = open.point_of("menu.gogo", ".Own");
    open.hover(own, Mods::NONE);
    assert_eq!(open.underlines("menu.gogo"), 0, "no Ctrl");
    open.hover(own, Mods::CTRL);
    assert_eq!(open.underlines("menu.gogo"), 1);
    // A number is no word, and leads nowhere.
    let number: PointEpx = open.point_of("menu.gogo", "=8");
    open.hover(number, Mods::CTRL);
    assert_eq!(open.underlines("menu.gogo"), 0);
    open.hover(own, Mods::CTRL);
    open.hover(own, CTRL_SHIFT);
    assert_eq!(open.underlines("menu.gogo"), 0, "another key with it");
    open.click(own, Mods::NONE);
    assert_eq!(open.selected("menu.gogo"), "", "a caret");
    open.click(own, Mods::CTRL);
    assert_eq!(open.selected("menu.gogo"), "Own");
    assert_eq!(open.in_file("menu.gogo", |_, host| host.ui.selected_places(FILE.code)), Some(SourceByte(23)..SourceByte(26)), "on its line");
    // The keyboard is there: a letter takes its place, and is taken back.
    open.type_words("x");
    assert!(open.text("menu.gogo").contains("style x thickness"), "{}", open.text("menu.gogo"));
    open.key(Key::Char('z'), Mods::CTRL);
    // Typed long enough ago to be kept for the next start, and typed on since.
    open.type_at_start("menu.gogo", "//");
    frames_asked_for(&mut open.program);
    open.until_kept(&[("menu.gogo", &format!("//{MENU_FILE}"))]);
    open.type_words(" ");
    open.program.key(Key::Enter, Mods::NONE);
    frame(&mut open.program);
    open.read_names("menu.gogo");
    // In another file, which opens beside this one.
    let accent: PointEpx = open.point_of("menu.gogo", "$accent");
    open.click(accent, Mods::CTRL);
    open.read("look.gogo");
    frames_asked_for(&mut open.program);
    assert_eq!(open.open_files(), ["menu.gogo", "look.gogo"]);
    assert_eq!(open.selected("look.gogo"), "$accent");
    assert!(String::from_utf8_lossy(&open.on_disk("menu.gogo")).starts_with("// \nuses"), "saved: {}", String::from_utf8_lossy(&open.on_disk("menu.gogo")));
    assert_eq!(open.bar("menu.gogo"), "", "no one else wrote it");
    open.type_words("$");
    assert!(open.text("look.gogo").contains("    $ = #5B8CFF"), "the keyboard is there: {}", open.text("look.gogo"));
    open.key(Key::Char('z'), Mods::CTRL);
    // F12, from right after the name, to a file that is open.
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    let after: usize = open.text("menu.gogo").find(".Card").expect("there") + ".Card".len();
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(after)..SourceByte(after)));
    frame(&mut open.program);
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected("look.gogo"), "Card");
    assert!(open.rect("look.gogo", FILE.code).h > Epx::ZERO, "its tab shows");
    // The file itself.
    open.show("menu.gogo");
    let file: PointEpx = open.point_of("menu.gogo", "look.gogo");
    open.click(file, Mods::CTRL);
    assert!(open.rect("look.gogo", FILE.code).h > Epx::ZERO);
}

/// Ctrl+click and F12 on a handler go to the Rust line that hears it, as "Go to
/// definition" does. One that no Rust code hears is no link.
///
/// Red when it leads to another page's handler of the same name, or a handler
/// with no code looks as if it led somewhere.
#[test]
fn a_handler_leads_to_the_rust_code_that_hears_it() {
    const PAGE: &str = "View menu {\n    Button save text=\"Save\", on:activate=SavePressed\n    Button gone text=\"Gone\", on:activate=NobodyHears\n}\n";
    const CODE: &str = "use crate::ui::menu::{Handler, NAMES};\n\nfn handle(handler: Handler) {\n    match handler {\n        Handler::SavePressed => save(),\n        _ => {}\n    }\n}\n";
    const OTHER: &str = "use crate::ui::about::Handler;\nfn handle() { match h { Handler::SavePressed => {} } }\n";
    let mut open: Open = Open::with("typing_handlers", &[("Cargo.toml", "[package]\n"), ("about.rs", OTHER), ("menu.gogo", PAGE), ("menu.rs", CODE)]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let nobody: PointEpx = open.point_of("menu.gogo", "NobodyHears");
    open.hover(nobody, Mods::CTRL);
    frames_asked_for(&mut open.program);
    assert_eq!(open.underlines("menu.gogo"), 0);
    let save: PointEpx = open.point_of("menu.gogo", "SavePressed");
    open.hover(save, Mods::CTRL);
    frames_asked_for(&mut open.program);
    assert_eq!(open.underlines("menu.gogo"), 1);
    open.click(save, Mods::CTRL);
    open.read("menu.rs");
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected("menu.rs"), "SavePressed");
    // By the key, with nothing looked for yet.
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.caret_after("menu.gogo", "on:activate=Save");
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert!(open.rect("menu.rs", FILE.code).h > Epx::ZERO, "its tab shows");
    open.show("menu.gogo");
    open.caret_after("menu.gogo", "on:activate=Nobody");
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert!(open.rect("menu.gogo", FILE.code).h > Epx::ZERO, "nowhere to go");
}

/// A right click in a text opens its menu there, the caret on the word under
/// the mouse: Cut, Copy and Paste do what their keys do, and in a `.gogo` file
/// "Go to definition" and "Docs" are about that word. A click on selected words
/// leaves them selected.
///
/// Red when the menu is about the word the caret was on before, or offers a
/// definition of a word that has none.
#[test]
fn a_right_click_in_a_text_opens_its_menu() {
    let mut open: Open = Open::with("typing_menu", &[("look.gogo", LOOK_FILE), ("menu.gogo", MENU_FILE), ("a.txt", "one two\n")]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let right_click = |open: &mut Open, at: PointEpx| {
        open.program.mouse_button(Buttons::SECONDARY, true, at, 30.0, Mods::NONE);
        open.program.mouse_button(Buttons::SECONDARY, false, at, 30.1, Mods::NONE);
        frame(&mut open.program);
        frame(&mut open.program);
    };
    let items = |open: &mut Open, path: &str| -> Vec<String> {
        open.in_file(path, |_, host| {
            let ui = &host.ui;
            let shown = (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.page.nodes[node.index()].kind == Kind::MenuItem && ui.runtime.is_menu_open() && ui.layout().expect("laid out").rect(*node).h > Epx::ZERO);
            shown.map(|node| format!("{}{}", ui.text_of(node).unwrap_or_default(), if ui.runtime.disabled(&ui.page, node) { " (off)" } else { "" })).collect()
        })
    };
    let card: PointEpx = open.point_of("menu.gogo", ".Card");
    right_click(&mut open, card);
    assert_eq!(items(&mut open, "menu.gogo"), ["Cut", "Copy", "Paste", "Go to definition", "Docs"]);
    open.press("menu.gogo", FILE.go_to_definition);
    open.read("look.gogo");
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected("look.gogo"), "Card");

    open.show("menu.gogo");
    let thickness: PointEpx = open.point_of("menu.gogo", "thickness");
    right_click(&mut open, thickness);
    assert_eq!(items(&mut open, "menu.gogo"), ["Cut", "Copy", "Paste", "Go to definition (off)", "Docs"]);
    open.press("menu.gogo", FILE.docs_of_word);
    frame(&mut open.program);
    assert_eq!(open.words("menu.gogo", FILE.docs_word), "thickness");

    // Selected words stay selected under it.
    open.program.take_platform_ask();
    let two: usize = open.text("menu.gogo").find("thickness").expect("there");
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(two)..SourceByte(two + 9)));
    frame(&mut open.program);
    right_click(&mut open, thickness);
    assert_eq!(open.selected("menu.gogo"), "thickness");
    for (item, act) in [(FILE.cut_item, ClipboardAct::Cut), (FILE.copy_item, ClipboardAct::Copy), (FILE.paste_item, ClipboardAct::Paste)] {
        right_click(&mut open, thickness);
        open.press("menu.gogo", item);
        assert_eq!(open.program.take_platform_ask(), Some(PlatformAsk::Clipboard(act)));
    }

    open.show("a.txt");
    let one: PointEpx = open.point_of("a.txt", "one");
    right_click(&mut open, one);
    assert_eq!(items(&mut open, "a.txt"), ["Cut", "Copy", "Paste"]);
}

/// Alt+Left goes back to the caret as it was before a jump: to a name's line in
/// this file, to another file by a name in it, by its tab. Alt+Right goes
/// forward again. The keyboard is where it goes.
///
/// Red when a jump is passed over, or a file comes back with its caret
/// elsewhere.
#[test]
fn alt_left_goes_back_to_before_a_jump() {
    let mut open: Open = Open::with("typing_jumps", &[("look.gogo", LOOK_FILE), ("menu.gogo", MENU_FILE)]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let caret = |open: &mut Open, file: &str| open.in_file(file, |_, host| host.ui.runtime.selection_start(FILE.code)).map(|at| at.0);
    let shows = |open: &mut Open, file: &str| open.in_file(file, |_, host| host.ui.input.focused()) == Some(FILE.code.node());
    let own: PointEpx = open.point_of("menu.gogo", ".Own");
    open.click(own, Mods::NONE);
    let first: Option<usize> = caret(&mut open, "menu.gogo");
    open.click(own, Mods::CTRL);
    assert_eq!(open.selected("menu.gogo"), "Own");
    let accent: PointEpx = open.point_of("menu.gogo", "$accent");
    open.click(accent, Mods::NONE);
    let second: Option<usize> = caret(&mut open, "menu.gogo");
    open.click(accent, Mods::CTRL);
    open.read("look.gogo");
    frames_asked_for(&mut open.program);
    let in_look: Option<usize> = caret(&mut open, "look.gogo");
    assert_eq!(open.selected("look.gogo"), "$accent");

    let step = |open: &mut Open, key: Key| {
        open.key(key, Mods::ALT);
        frames_asked_for(&mut open.program);
    };
    step(&mut open, Key::Left);
    assert!(shows(&mut open, "menu.gogo"));
    assert_eq!(caret(&mut open, "menu.gogo"), second);
    open.type_words("x");
    assert!(open.text("menu.gogo").contains("x"), "the keyboard is there");
    open.key(Key::Char('z'), Mods::CTRL);
    step(&mut open, Key::Left);
    assert_eq!(caret(&mut open, "menu.gogo"), first);
    step(&mut open, Key::Left);
    assert_eq!(caret(&mut open, "menu.gogo"), first, "there is no place before it");
    step(&mut open, Key::Right);
    assert_eq!(caret(&mut open, "menu.gogo"), second);
    step(&mut open, Key::Right);
    assert!(shows(&mut open, "look.gogo"));
    assert_eq!(caret(&mut open, "look.gogo"), in_look);
    // By a tab, and Ctrl+G.
    open.show("menu.gogo");
    step(&mut open, Key::Left);
    assert!(shows(&mut open, "look.gogo"), "the tab picked was a jump");
    step(&mut open, Key::Right);
    open.press("menu.gogo", FILE.code);
    let before: Option<usize> = caret(&mut open, "menu.gogo");
    open.key(Key::Char('g'), Mods::CTRL);
    open.type_words("1");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!(caret(&mut open, "menu.gogo"), Some(0));
    step(&mut open, Key::Left);
    assert_eq!(caret(&mut open, "menu.gogo"), before, "Ctrl+G");
}

/// The name of a picture leads to the picture, and one that no file has leads
/// nowhere. F12 in a file with no names is left to debug mode.
///
/// Red when the link is there with no file behind it.
#[test]
fn a_pictures_name_leads_to_the_picture() {
    const PAGE: &str = "View menu {\n  Image one source=\"res://dot.svg\"\n  Image two source=\"res://gone.svg\"\n}\n";
    let svg: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\"><path d=\"M0 0h8v8H0z\"/></svg>";
    let mut open: Open = Open::with("typing_name_picture", &[("dot.svg", svg), ("menu.gogo", PAGE), ("notes.txt", "dot.svg\n")]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let gone: PointEpx = open.point_of("menu.gogo", "gone.svg");
    open.hover(gone, Mods::CTRL);
    assert_eq!(open.underlines("menu.gogo"), 0);
    let dot: PointEpx = open.point_of("menu.gogo", "dot.svg");
    open.click(dot, Mods::CTRL);
    open.read("dot.svg");
    assert_eq!(open.open_files(), ["menu.gogo", "dot.svg"]);
    open.show("notes.txt");
    open.press("notes.txt", FILE.code);
    assert!(open.program.shortcut(Key::F(12), Mods::NONE));
    frames_asked_for(&mut open.program);
    assert!(open.program.debug_painting().flash_repaints);
}

/// A bar of its color lies under each color of a `.gogo` file, also under a
/// name, whose color comes from a file it `uses`; it follows the typing
/// there. A mistake half typed keeps the bars, also one that hides the
/// file's theme from the compiler, and a Markdown file has none.
///
/// Red when the bars go away with each half word, or keep a color that the
/// theme has no more.
#[test]
fn colors_show_under_their_words() {
    let mut open: Open = Open::with("typing_bars", &[("look.gogo", LOOK_FILE), ("menu.gogo", MENU_FILE), ("notes.md", "Blue is #5B8CFF.\n"), ("own.gogo", "\ntheme {\n  $own = #112233\n}\nView v background=$own {\n}\n")]);
    open.show("look.gogo");
    open.type_at_start("look.gogo", " ");
    open.key(Key::Char('z'), Mods::CTRL);
    open.show("menu.gogo");
    open.read_names("menu.gogo");
    assert_eq!(open.bars("menu.gogo"), ["5B8CFFFF", "FF8000FF"]);
    open.dock_beside("menu.gogo");
    assert_eq!(open.bars("menu.gogo"), ["5B8CFFFF", "FF8000FF"]);
    assert_eq!(open.bars("look.gogo"), ["5B8CFFFF"]);
    // Another color, typed in the other file: `#5B8CFF` to `#5B8C00`.
    open.press("look.gogo", FILE.code);
    let end: usize = LOOK_FILE.find("FF\n").expect("there");
    open.in_file("look.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(end)..SourceByte(end + 2)));
    open.type_words("00");
    frames_asked_for(&mut open.program);
    assert_eq!((open.bars("look.gogo"), open.bars("menu.gogo")), (vec!["5B8C00FF".to_string()], vec!["5B8C00FF".to_string(), "FF8000FF".to_string()]));
    // Half a line above them: the file does not compile.
    open.press("menu.gogo", FILE.code);
    let at: usize = MENU_FILE.find("    Divider one").expect("there");
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(at)..SourceByte(at)));
    for letter in "theme { ".chars() {
        open.program.key(Key::Char(letter), Mods::NONE);
        for _ in 0..6 {
            frame(&mut open.program);
            assert_eq!(open.bars("menu.gogo"), ["5B8C00FF", "FF8000FF"], "after `{letter}`");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
    open.show("notes.md");
    open.press("notes.md", FILE.edit_toggle);
    assert!(open.bars("notes.md").is_empty());
    // Three quotes make the whole file a text, its own theme too.
    open.show("own.gogo");
    frames_asked_for(&mut open.program);
    open.press("own.gogo", FILE.code);
    open.key(Key::Home, Mods::CTRL);
    for letter in "$a = \"\"\"".chars() {
        open.program.key(Key::Char(letter), Mods::NONE);
        frames_asked_for(&mut open.program);
        assert_eq!(open.bars("own.gogo"), ["112233FF", "112233FF"], "after `{letter}`");
    }
}

/// The text of a page with an empty line in its Column, and a file it uses.
const WORDS_FILE: &str = "uses \"look.gogo\"\nView menu {\n    Column main {\n        Label title text=\"Hello\"\n        \n    }\n}\nstyle Big width=8\nstyle Bigger width=9\n";

/// The file those tests type in, and the end of the line before the empty one.
const WORDS: &str = "menu.gogo";
const WORDS_LINE: &str = "text=\"Hello\"\n        ";

/// No list shows.
const NONE: [&str; 0] = [];

/// `WORDS_FILE`, with the caret on its empty line.
fn words_open(name: &str) -> Open {
    let mut open: Open = Open::with(name, &[("look.gogo", LOOK_FILE), (WORDS, WORDS_FILE)]);
    open.show(WORDS);
    frames_asked_for(&mut open.program);
    open.caret_after(WORDS, WORDS_LINE);
    open
}

/// Two letters of a word open a list of the words that fit, under the word;
/// Down and Up go through it, Tab and Enter write the lit one, and what comes
/// next opens at once. One Ctrl+Z takes a pick back.
///
/// Red when a key of the list moves the caret too, when a pick is written
/// twice, or when the text is not typed in on after it.
#[test]
fn a_word_is_picked_from_the_list() {
    let mut open: Open = words_open("typing_words");
    assert_eq!(open.offered(WORDS), NONE);
    open.type_words("L");
    assert_eq!(open.offered(WORDS), NONE, "one letter");
    open.type_words("a");
    assert_eq!(open.offered(WORDS), ["> Layers", "Label"]);
    assert_eq!(open.explained(WORDS), "Boxes over each other, each where its line says.");
    // Under the line, the words of the rows under the word typed.
    let (list, text): (RectEpx, RectEpx) = (open.rect(WORDS, FILE.word_box), open.rect(WORDS, FILE.code));
    let word: RectEpx = open.place_box(WORDS, "\"Hello\"\n        La");
    assert!((list.y - word.bottom()).0.abs() < 1.0 && list.right() <= text.right() && list.x < word.x, "{list:?} under {word:?}");
    // The same in a text that is zoomed: the list is larger too.
    open.program.app_mut().set_zoom(zoom_parts::TEXT, 2.0);
    frames_asked_for(&mut open.program);
    let (large, text): (RectEpx, RectEpx) = (open.rect(WORDS, FILE.word_box), open.rect(WORDS, FILE.code));
    let word: RectEpx = open.place_box(WORDS, "\"Hello\"\n        La");
    assert!((large.y - word.bottom()).0.abs() < 1.5 && large.right() <= text.right() + Epx(0.5) && large.x < word.x, "{large:?} under {word:?}");
    assert!((large.h.0 - list.h.0 * 2.0).abs() < 2.0, "{large:?} for {list:?}");
    open.program.app_mut().set_zoom(zoom_parts::TEXT, 1.0);
    frames_asked_for(&mut open.program);
    open.key(Key::Down, Mods::NONE);
    assert_eq!(open.offered(WORDS), ["Layers", "> Label"]);
    assert_eq!(open.explained(WORDS), "Words to read.");
    open.key(Key::Down, Mods::NONE);
    assert_eq!(open.offered(WORDS), ["> Layers", "Label"], "around");
    open.key(Key::Up, Mods::NONE);
    open.key(Key::Tab, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Label|".to_string(), vec![]));
    // All at once, as in a frame that took long.
    open.type_words(" ok ha");
    assert_eq!(open.offered(WORDS), ["> halign left, center, right"]);
    open.key(Key::Tab, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Label ok halign=|");
    assert_eq!(open.offered(WORDS), ["> left", "center", "right"]);
    assert_eq!(open.explained(WORDS), "Where it is from left to right.");
    open.key(Key::Down, Mods::NONE);
    open.key(Key::Enter, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Label ok halign=center|".to_string(), vec![]));
    // The comma that is missing is written with it, and both go at one Ctrl+Z.
    open.type_words(" font_co");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Label ok halign=center, font_color=|");
    assert_eq!(open.offered(WORDS).first().map(String::as_str), Some("> $accent look.gogo"), "what comes next, with no letter");
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!(open.line(WORDS), "        Label ok halign=center font_co|");
    assert_eq!(open.offered(WORDS), ["> font_color a color"], "as before the pick");
    open.program.back();
    open.key(Key::Char('z'), Mods::CTRL);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Label ok halign=center|".to_string(), vec![]), "taking back opens none");
}

/// A word picked at the pane's right edge has its caret past the edge until the
/// text scrolls to it. The list of what comes next opens there all the same.
///
/// Red when that list is gone in a file with a line past the edge.
#[test]
fn what_comes_next_is_offered_at_the_edge_of_the_pane() {
    let mut open: Open = words_open("typing_words_edge");
    let long: String = format!("// {}\n", "far ".repeat(60));
    open.in_file(WORDS, |_, host| host.ui.edit_text(FILE.code, [(SourceByte(0)..SourceByte(0), long.as_str())])).expect("a place of the text");
    open.caret_after(WORDS, WORDS_LINE);
    open.type_words("Label text=\"Some words here\", font_c");
    assert_eq!(open.offered(WORDS), ["> font_color a color"]);
    open.key(Key::Enter, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Label text=\"Some words here\", font_color=|");
    assert_eq!(open.offered(WORDS).first().map(String::as_str), Some("> $accent look.gogo"));
    let (code, list): (RectEpx, RectEpx) = (open.rect(WORDS, FILE.code), open.rect(WORDS, FILE.word_rows));
    assert!(code.contains(open.place_box(WORDS, "font_color=").origin()) && list.right() <= code.right(), "{list:?} in {code:?}");
}

/// The list goes away by Esc, by an arrow to the side, by a click, at a whole
/// word's Enter, and with the keyboard; Ctrl+Space brings it back. Closed, its
/// keys are the text's.
///
/// Red when the list stays with nothing typed, or keeps Down or Enter.
#[test]
fn the_list_of_words_closes() {
    let mut open: Open = words_open("typing_words_close");
    open.type_words("Pan");
    assert_eq!(open.offered(WORDS), ["> Panel"]);
    open.program.back();
    assert_eq!(open.offered(WORDS), NONE, "Esc");
    open.key(Key::Char(' '), Mods::CTRL);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Pan|".to_string(), vec!["> Panel".to_string()]), "no space is typed");
    open.key(Key::Left, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Pa|n".to_string(), vec![]));
    // The rest of the word after the caret goes too.
    open.key(Key::Char(' '), Mods::CTRL);
    open.key(Key::Tab, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Panel|");
    // Backspace follows the word, and closes the list before two letters.
    open.key(Key::Backspace, Mods::NONE);
    open.key(Key::Backspace, Mods::NONE);
    assert_eq!(open.offered(WORDS), NONE, "it opens none");
    open.type_words("e");
    assert_eq!(open.offered(WORDS), ["> Panel"]);
    open.key(Key::Backspace, Mods::NONE);
    open.key(Key::Backspace, Mods::NONE);
    assert_eq!(open.offered(WORDS), ["> Panel", "ChildPage"]);
    open.key(Key::Backspace, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        P|".to_string(), vec![]));
    // A word that is whole, with others that go on from it: Enter is a new line.
    open.key(Key::Backspace, Mods::NONE);
    open.type_words("Tab");
    open.key(Key::Char(' '), Mods::CTRL);
    assert_eq!(open.offered(WORDS), ["> Tabs"]);
    open.type_words("s");
    assert_eq!(open.offered(WORDS), NONE, "the only one, typed whole");
    open.key(Key::Enter, Mods::NONE);
    assert_eq!(open.line(WORDS), "        |");
    open.type_words("List");
    assert_eq!(open.offered(WORDS), NONE);
    open.key(Key::Enter, Mods::NONE);
    open.type_words("Panel .Big");
    assert_eq!(open.offered(WORDS), ["> Big", "Bigger"]);
    open.key(Key::Enter, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        |".to_string(), vec![]), "a new line, not a name");
    open.key(Key::Backspace, Mods::CTRL);
    open.key(Key::Backspace, Mods::NONE);
    open.key(Key::Home, Mods::SHIFT);
    open.type_words("Panel width=8, corner_radius");
    open.key(Key::Char(' '), Mods::CTRL);
    assert_eq!(open.offered(WORDS).first().map(String::as_str), Some("> corner_radius a number"));
    // With nothing open, Down and Up go through the text.
    open.program.back();
    open.key(Key::Up, Mods::NONE);
    assert_eq!(open.line(WORDS), "        List|");
    // The keyboard goes to the find bar.
    open.key(Key::Char(' '), Mods::CTRL);
    open.key(Key::Backspace, Mods::NONE);
    open.key(Key::Char(' '), Mods::CTRL);
    assert_eq!(open.offered(WORDS).first().map(String::as_str), Some("> List"));
    open.key(Key::Char('f'), Mods::CTRL);
    assert_eq!(open.offered(WORDS), NONE, "the keyboard is elsewhere");
}

/// A press on a row writes its word: the text has the keyboard again, and the
/// file is not saved, as nobody left it.
///
/// Red when the press saves half a line, or the next letter goes nowhere.
#[test]
fn a_word_is_picked_with_the_mouse() {
    let mut open: Open = words_open("typing_words_mouse");
    open.type_words("La");
    assert_eq!(open.offered(WORDS), ["> Layers", "Label"]);
    let at: PointEpx = {
        let list: RectEpx = open.rect(WORDS, FILE.word_rows);
        PointEpx { x: list.x + Epx(30.0), y: list.y + Epx(36.0) }
    };
    open.click(at, Mods::NONE);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Label|".to_string(), vec![]));
    assert_eq!(open.unsaved(), [WORDS]);
    open.type_words(" title2");
    assert_eq!(open.line(WORDS), "        Label title2|", "typed in on");
    // A press beside it closes it.
    open.type_words(" wi");
    assert_eq!(open.offered(WORDS), ["> width a number, fill, hug", "min_width a number", "max_width a number, fill"]);
    let first: PointEpx = open.point_of(WORDS, "uses");
    open.click(first, Mods::NONE);
    assert_eq!(open.offered(WORDS), NONE);
}

/// The names of the file and of those it uses, also while a line half typed
/// hides them from the compiler; the files of the project in quotes.
///
/// Red when a color shows no square, or a pick writes a path the page does
/// not find.
#[test]
fn names_and_files_are_picked_from_the_list() {
    let svg: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 8 8\"><path d=\"M0 0h8v8H0z\"/></svg>";
    let mut open: Open = Open::with("typing_words_names", &[("look.gogo", LOOK_FILE), (WORDS, WORDS_FILE), ("dot.svg", svg), ("art/play.svg", svg), ("notes.txt", "Pa\n")]);
    open.show(WORDS);
    frames_asked_for(&mut open.program);
    open.caret_after(WORDS, WORDS_LINE);
    open.type_words("Label a font_color=");
    assert!(open.offered(WORDS).is_empty() || open.offered(WORDS)[0].contains("accent"), "{:?}", open.offered(WORDS));
    open.type_words("$");
    assert_eq!(open.offered(WORDS), ["> accent look.gogo"]);
    assert_eq!(open.explained(WORDS), "#5B8CFF");
    open.key(Key::Tab, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Label a font_color=$accent|");
    open.key(Key::Enter, Mods::NONE);
    open.type_words("Image b source=\"");
    frames_asked_for(&mut open.program);
    assert_eq!(open.offered(WORDS), ["> art/play.svg", "dot.svg"]);
    open.type_words("pl");
    open.key(Key::Tab, Mods::NONE);
    assert_eq!(open.line(WORDS), "        Image b source=\"res://art/play.svg\"|");
    open.until_names(WORDS);
    let play: PointEpx = open.point_of(WORDS, "play.svg");
    open.hover(play, Mods::CTRL);
    assert!(open.underlines(WORDS) > 0, "the page finds it");
    // A block with no end hides the styles after it from the compiler.
    open.program.set_mods(Mods::NONE);
    open.caret_after(WORDS, "uses \"look.gogo\"");
    open.program.paste("\ntheme {");
    open.until_names(WORDS);
    open.caret_after(WORDS, "play.svg\"");
    open.key(Key::Enter, Mods::NONE);
    open.type_words("Panel .");
    assert_eq!(open.offered(WORDS), ["> Big", "Bigger", "Card look.gogo"]);
    // A file that is no `.gogo` file has no list, with Ctrl+Space neither.
    open.show("notes.txt");
    open.press("notes.txt", FILE.code);
    open.key(Key::End, Mods::CTRL);
    // It starts a line of a `.gogo` file.
    open.type_words("sty");
    assert_eq!(open.offered("notes.txt"), NONE);
    assert!(!open.program.shortcut(Key::Char(' '), Mods::CTRL), "left to others");
    assert_eq!(open.offered("notes.txt"), NONE);
}

/// Words that were pasted open no list, nor do the words of a text. Over the
/// line where there is no room under it.
#[test]
fn where_the_list_of_words_shows() {
    let mut open: Open = words_open("typing_words_where");
    open.program.paste("Lab");
    frames_asked_for(&mut open.program);
    assert_eq!((open.line(WORDS), open.offered(WORDS)), ("        Lab|".to_string(), vec![]), "pasted");
    open.type_words("e");
    assert_eq!(open.offered(WORDS), ["> Label"]);
    open.type_words("l x text=\"wi");
    assert_eq!(open.offered(WORDS), NONE, "the words of a text");
    let lines: String = (0..60).map(|line| format!("        Label line{line} text=\"Line\"\n")).collect();
    let page: String = WORDS_FILE.replacen("        \n", &format!("        \n{lines}"), 1);
    let mut open: Open = Open::with("typing_words_over", &[("look.gogo", LOOK_FILE), (WORDS, &page)]);
    open.show(WORDS);
    frames_asked_for(&mut open.program);
    open.caret_after(WORDS, "Label line21 text=\"Line\"");
    open.type_words(" ma");
    assert!(open.offered(WORDS).len() > 5);
    let (list, word): (RectEpx, RectEpx) = (open.rect(WORDS, FILE.word_box), open.place_box(WORDS, "line21 text=\"Line\""));
    assert!((list.bottom() - word.y).0.abs() < 1.0 && list.y >= open.rect(WORDS, FILE.code).y, "{list:?} over {word:?}");
    // It goes with its line as the text scrolls, and away when that is out of
    // view. The wheel is turned beside the list, which scrolls by it too.
    let code: RectEpx = open.rect(WORDS, FILE.code);
    let bottom: PointEpx = PointEpx { x: code.center().x, y: code.bottom() - Epx(8.0) };
    open.program.mouse_moved(bottom, 30.0, Mods::NONE);
    open.program.wheel(bottom, -1.0, Mods::NONE);
    frames_asked_for(&mut open.program);
    let before: Epx = word.y;
    let (list, word): (RectEpx, RectEpx) = (open.rect(WORDS, FILE.word_box), open.place_box(WORDS, "line21 text=\"Line\""));
    assert!(word.y < before, "it scrolled");
    assert!((open.point_of(WORDS, "line21").y - word.center().y).0.abs() < 9.0, "{word:?} is where the line is");
    assert!(!open.offered(WORDS).is_empty() && ((list.bottom() - word.y).0.abs() < 1.0 || (list.y - word.bottom()).0.abs() < 1.0), "{list:?} at {word:?}");
    for _ in 0..12 {
        open.program.wheel(bottom, -3.0, Mods::NONE);
        frames_asked_for(&mut open.program);
    }
    assert_eq!(open.offered(WORDS), NONE);
}

/// A file's words have the colors of its language, known by its name, and
/// keep them while it is typed in; Ctrl+/ puts that language's comment. A
/// Markdown file being edited has its headings in color; a file of no language
/// Storvald knows has none.
///
/// Red when a file shows in one color, or in another language's.
#[test]
fn a_file_has_the_colors_of_its_language() {
    let files: [(&str, &str); 5] = [("main.rs", "fn main() {}\n"), ("tool.py", "def main(): pass\n"), ("Cargo.toml", "[package]\nname = \"a\"\n"), ("notes.md", "# Plan\n\nWords.\n"), ("LICENSE", "fn main\n")];
    let mut open: Open = Open::with("typing_colors", &files);
    // The colored words of the line that says `line`, as it is drawn.
    let colored = |open: &mut Open, path: &str, line: &str| -> Vec<String> {
        open.in_file(path, |_, host| {
            let page = &host.ui.page;
            let rich = host.ui.draws.iter().find_map(|draw| if let Draw::RichText { rich, .. } = draw && page.rich(*rich).text() == line { Some(page.rich(*rich)) } else { None }).unwrap_or_else(|| panic!("`{line}` shows in {path}"));
            rich.spans().filter(|(_, format)| rich.format(*format).color.is_some()).map(|(at, _)| rich.text()[at].to_string()).collect()
        })
    };
    open.show("main.rs");
    assert_eq!(colored(&mut open, "main.rs", "fn main() {}"), ["fn", "main"]);
    open.type_at_start("main.rs", "pub ");
    assert_eq!(colored(&mut open, "main.rs", "pub fn main() {}"), ["pub", "fn", "main"]);
    open.show("tool.py");
    assert_eq!(colored(&mut open, "tool.py", "def main(): pass"), ["def", "main", "pass"]);
    open.type_at_start("tool.py", "");
    open.key(Key::Char('/'), Mods::CTRL);
    assert_eq!(colored(&mut open, "tool.py", "# def main(): pass"), ["# def main(): pass"]);
    open.show("Cargo.toml");
    assert_eq!(colored(&mut open, "Cargo.toml", "name = \"a\""), ["name", "\"a\""]);
    open.show("notes.md");
    open.press("notes.md", FILE.edit_toggle);
    assert_eq!(colored(&mut open, "notes.md", "# Plan"), ["# Plan"]);
    open.show("LICENSE");
    assert_eq!(colored(&mut open, "LICENSE", "fn main"), Vec::<String>::new());
}

/// Draws a file as it is typed in, its bars and a Markdown file's two sides,
/// for a person to look at (`target/pictures/typing_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn typing_is_drawn() {
    let code: String = (0..40).map(|line| format!("fn line_{line}(at: usize) -> usize {{\n    at + {line}\n}}\n")).collect();
    let notes: String = format!("# Plan\n\nWhat comes **next**, and why.\n\n{}", (0..30).map(|item| format!("- item {item}\n")).collect::<String>());
    let mut open: Open = Open::with("typing_drawn", &[("main.rs", &code), ("notes.md", &notes), ("menu.gogo", "View menu {\n    Label hello text=\"Hello\", font_size=40\n}\n")]);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |open: &mut Open, name: &str| {
        for _ in 0..30 {
            frame(&mut open.program);
        }
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("typing_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    };
    open.show("main.rs");
    open.type_at_start("main.rs", "// new");
    open.key(Key::Enter, Mods::NONE);
    for _ in 0..2 {
        open.key(Key::Down, Mods { ctrl: true, alt: true, ..Mods::NONE });
    }
    draw(&mut open, "code");
    open.program.back();
    open.key(Key::Char('h'), Mods::CTRL);
    open.type_words("line");
    draw(&mut open, "replace");
    let theirs: String = code.replacen("fn line_0(at: usize)", "fn line_0(place: usize)", 1);
    open.type_at_start("main.rs", "my ");
    open.write_elsewhere("main.rs", &theirs);
    draw(&mut open, "clash");
    open.press("main.rs", FILE.keep_mine);
    open.show("notes.md");
    draw(&mut open, "markdown_read");
    open.press("notes.md", FILE.edit_toggle);
    open.type_words("New ");
    draw(&mut open, "markdown_written");
    open.key(Key::Char('g'), Mods::CTRL);
    open.type_words("12");
    draw(&mut open, "go_to_line");
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(34)..SourceByte(34)));
    open.type_words("Typed: ");
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(3));
        frame(&mut open.program);
    }
    draw(&mut open, "gogo");
}

/// Draws a `.gogo` file with a bar under each color and a name that is a link, for a person to look at (`target/pictures/names_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn names_and_colors_are_drawn() {
    const PAGE: &str = "theme {\n    $accent = #5B8CFF\n    $ink = #E8E8EC\n    $night = #101114\n}\n\nstyle Card corner_radius=8, background=$night, border_color=alpha($accent, 0.5)\n\nView menu background=#17181C {\n    Column .Card, padding=24, spacing=12 {\n        Label title text=\"Color\", font_color=$ink, font_size=24\n        Button play text=\"Play\", background=$accent, font_color=white\n        Divider line color=alpha(#FF8000, 0.6)\n        Label note text=\"red is a word here\", font_color=red\n    }\n    Gradient behind angle=90, stops=[$night@0, alpha(black, 0)@1]\n}\n";
    let mut open: Open = Open::with("typing_names_drawn", &[("menu.gogo", PAGE)]);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let card: PointEpx = open.point_of("menu.gogo", ".Card");
    open.hover(card, Mods::CTRL);
    let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/names_gogo.png"));
    gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
}

/// Draws the list under the caret, for a person to look at it
/// (`target/pictures/words_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_list_of_words_is_drawn() {
    let lines: String = (0..40).map(|line| format!("        Label line{line} text=\"Line {line}\"\n")).collect();
    let page: String = WORDS_FILE.replacen("        \n", &format!("        \n{lines}        \n"), 1).replacen("\"Line 21\"\n", "\"Line 21\"\n        \n", 1);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let typed: [(&str, &str, &str); 4] = [
        ("kinds", "text=\"Hello\"\n        ", "Pa"),
        ("properties", "text=\"Hello\"\n        ", "Label font_size=12 co"),
        ("colors", "text=\"Hello\"\n        ", "Label font_color=$"),
        ("over", "text=\"Line 21\"\n        ", "Label ma"),
    ];
    for (name, after, words) in typed {
        let mut open: Open = Open::with(&format!("typing_drawn_words_{name}"), &[("look.gogo", LOOK_FILE), ("menu.gogo", &page)]);
        open.show("menu.gogo");
        open.caret_after("menu.gogo", after);
        open.type_words(words);
        assert!(!open.offered("menu.gogo").is_empty(), "{name}");
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("words_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    }
}

/// Draws a file of each of many languages, for a person to look at their
/// colors (`target/pictures/colors_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn colors_are_drawn() {
    const C_SHARP: &str = "using System;\n\nnamespace Game {\n    /// <summary>A ship.</summary>\n    [Serializable]\n    public sealed class Ship : MonoBehaviour {\n        private const int MAX_SPEED = 0x1F;\n        [SerializeField] private float speed = 4.5f;\n\n        private void Update() {\n            foreach (var part in parts) {\n                part.Move(Vector3.up * speed, $\"at {transform.position}\");\n            }\n            /* Two\n               lines. */\n            if (speed > MAX_SPEED) return;\n        }\n    }\n}\n";
    const PAGE: &str = "<!DOCTYPE html>\n<!-- A card -->\n<div class=\"card\" id='one'>Tom &amp; Jerry</div>\n<style>\n  .card > a:hover {\n    color: #FF8800;\n    margin: 0 12px;\n  }\n</style>\n<script>\n  const card = document.querySelector('.card');\n  if (card) card.remove(); // gone\n</script>\n";
    const SCRIPT: &str = "param([string]$Round = 'a')\n\n# Every test, one after another.\nforeach ($name in Get-ChildItem -Path $env:TEMP -Recurse) {\n    Write-Host \"$name is $($name.Length) long\"\n}\n";
    const PYTHON: &str = "import re\n\n@cached\ndef words(text: str, most: int = 12) -> list:\n    \"\"\"The words of\n    a text.\"\"\"\n    for word in re.findall(r\"\\w+\", text):\n        if len(word) > most:\n            yield f\"{word}\"  # long\n    return None\n";
    const YAML: &str = "name: Tests\non:\n  push:\n    branches: [main]\njobs:\n  test:\n    runs-on: ubuntu-latest # for now\n    timeout-minutes: 30\n    steps:\n      - uses: actions/checkout@v4\n      - run: cargo test --workspace\n";
    let here = |path: &str| std::fs::read_to_string(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join(path)).expect("a file of the repository");
    let files: [(&str, String); 9] = [
        ("syntax.rs", here("crates/gogo-edit/src/colors.rs").split_at(4200).1.to_string()),
        ("Ship.cs", C_SHARP.to_string()),
        ("page.html", PAGE.to_string()),
        ("build.ps1", SCRIPT.to_string()),
        ("words.py", PYTHON.to_string()),
        ("tests.yml", YAML.to_string()),
        ("Cargo.toml", here("Cargo.toml")),
        ("part.wgsl", here("crates/gogo-wgpu/src/ui.wgsl")),
        ("notes.md", here("crates/gogo-edit/README.md")),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
    let mut open: Open = Open::with("typing_colors_drawn", &files);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    for (name, _) in files {
        open.show(name);
        if name == "notes.md" {
            open.press(name, FILE.edit_toggle);
        }
        for _ in 0..30 {
            frame(&mut open.program);
        }
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("colors_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    }
}

const DOCS_FILE: &str = "uses \"look.gogo\"\n// What a card has.\nwidget Pill $label=\"\" {\n    Label text=$label, padding=8\n}\nView menu {\n    Column main spacing=4 {\n        Pill first label=\"Hello\"\n        Divider one .Card, color=$accent\n    }\n}\n";

/// What the docs under the page of `path` say: the word, what it is, and their
/// Markdown. Empty: no docs show.
fn docs(open: &mut Open, path: &str) -> [String; 3] {
    if open.rect(path, FILE.docs_pane).h == Epx::ZERO {
        return Default::default();
    }
    [open.words(path, FILE.docs_word), open.words(path, FILE.docs_sort), open.words(path, FILE.docs)]
}

/// Tab to the link of the docs that leads to `address`, then Enter. Tab goes to
/// the links in view: Page Down shows the next ones.
fn press_docs_link(open: &mut Open, path: &str, address: &str) {
    open.in_file(path, |_, host| host.focus(FILE.docs));
    for _ in 0..80 {
        open.key(Key::Tab, Mods::NONE);
        let at: Option<String> = open.in_file(path, |_, host| match host.ui.runtime.focused_link() {
            Some((node, Tap::Link(link))) if node == FILE.docs.node() => host.ui.link_url(FILE.docs, link).map(str::to_string),
            _ => None,
        });
        if at.as_deref() == Some(address) {
            open.key(Key::Enter, Mods::NONE);
            frames_asked_for(&mut open.program);
            return;
        }
        if at.is_none() {
            open.in_file(path, |_, host| host.focus(FILE.docs));
            open.key(Key::PageDown, Mods::NONE);
            frames_asked_for(&mut open.program);
        }
    }
    panic!("no link to `{address}` in {}", open.words(path, FILE.docs));
}

/// The boxes of the block of code `index` of the docs under the file at `path`.
fn example(open: &mut Open, path: &str, index: usize) -> file_page::DocsGogoCodeSlot {
    open.in_file(path, |_, host| FILE.docs_gogo_code.at(host.ui.runtime.code_block_row(&host.ui.page, FILE.docs, index).expect("the block is in view")))
}

/// Under a `.gogo` file's page, the docs of the word at the caret: a word of
/// gogo's own with its example, a name of the project with the lines that write
/// it, also those of another file. On a line's end they are of its widget, on
/// an empty line every word there is, and in a comment they stay. "Copy" copies
/// an example.
///
/// Red when the docs stay behind the caret, or show another word's page.
#[test]
fn the_docs_follow_the_caret() {
    const FILE_PATH: &str = "menu.gogo";
    let mut open: Open = Open::with("typing_docs", &[("look.gogo", LOOK_FILE), (FILE_PATH, DOCS_FILE)]);
    open.show(FILE_PATH);
    frames_asked_for(&mut open.program);
    assert_eq!(docs(&mut open, FILE_PATH)[0], "gogo", "on at the first run, with no caret yet: the home page");
    let at = |open: &mut Open, words: &str| -> [String; 3] {
        open.caret_after(FILE_PATH, words);
        docs(open, FILE_PATH)
    };
    let [word, sort, page] = at(&mut open, "paddi");
    assert_eq!((word.as_str(), sort.as_str()), ("padding", "property"));
    assert!(page.starts_with("The room between its edge and what is in it.\n\n```gogo\nPanel plate"), "{page}");
    // Its value, still that property.
    assert_eq!(at(&mut open, "padding=8")[0], "padding");
    assert_eq!(at(&mut open, "    Col")[0], "Column");
    // In a comment: as before.
    assert_eq!(at(&mut open, "What a")[0], "Column");
    // The project's names, here and in the file it uses.
    let [word, sort, page] = at(&mut open, "        Pil");
    assert_eq!((word.as_str(), sort.as_str()), ("Pill", "widget"));
    assert_eq!(page, "What a card has.\n\n```gogo partial\nwidget Pill $label=\"\" {\n    Label text=$label, padding=8\n}\n```\n\n[menu.gogo, line 3](place:)");
    assert_eq!(at(&mut open, "$acc")[1], "color");
    assert_eq!(docs(&mut open, FILE_PATH)[2], "```gogo partial\n$accent = #5B8CFF\n```\n\n[look.gogo, line 2](place:)");
    // An example is copied, and its button says so for a while.
    while open.program.take_platform_ask().is_some() {}
    let copy: NodeId = example(&mut open, FILE_PATH, 0).copy_code;
    open.press(FILE_PATH, copy);
    let Some(PlatformAsk::CopyText { text }) = open.program.take_platform_ask() else { panic!("nothing was copied") };
    assert_eq!(text, "$accent = #5B8CFF");
    let says = |open: &mut Open| open.in_file(FILE_PATH, |_, host| host.ui.text_of(copy).unwrap_or_default().to_string());
    assert_eq!(says(&mut open), "Copied");
    frames_asked_for(&mut open.program);
    assert_eq!(says(&mut open), "Copy");
    // The line that writes it, in the other file.
    press_docs_link(&mut open, FILE_PATH, "place:");
    open.read("look.gogo");
    assert_eq!(open.selected("look.gogo"), "$accent");
    open.show(FILE_PATH);
    // An empty line: all that can stand there.
    let [word, sort, page] = at(&mut open, "color=$accent\n    }\n}\n");
    assert_eq!((word.as_str(), sort.as_str()), ("gogo", ""));
    assert!(page.contains("- [`Label`](word:line/Label) Words to read.\n"), "{page}");
}

/// Ctrl+click and F12 on one of gogo's own show its lines in the docs, all of
/// them: no file opens. "Copy into my project" under a page transition writes
/// gogo's block into the project, adds the `uses` line and opens the copy, and
/// the name then leads to that file. A widget of gogo's offers no copy.
///
/// Red when one of gogo's own leads nowhere, when its block is cut short, when
/// a widget offers a copy, or when the copy is not the file the page uses.
#[test]
fn one_of_gogos_own_shows_its_lines_and_copies_into_the_project() {
    const PAGE: &str = "// A page.\nView menu page_transition=feather {\n    ProgressBar bar value=3\n}\n";
    const COPY: &str = "page_transitions/feather.gogo";
    let gogos: &str = turbodot::gogo::own_widgets::own_file_text("<gogo>/page_transitions/feather.gogo").expect("gogo has it");
    let block: &str = gogos[gogos.find("page_transition feather").expect("the block")..].trim_end();
    assert!(block.lines().count() > 14, "longer than what the docs show of a file's name");
    let mut open: Open = Open::with("typing_gogos_own", &[("menu.gogo", PAGE)]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let feather: PointEpx = open.point_of("menu.gogo", "=feather");
    open.hover(feather, Mods::CTRL);
    assert_eq!(open.underlines("menu.gogo"), 1, "a link");
    open.click(feather, Mods::CTRL);
    assert_eq!(open.open_files(), ["menu.gogo"], "no file opens");
    let [word, sort, page] = docs(&mut open, "menu.gogo");
    assert_eq!((word.as_str(), sort.as_str()), ("feather", "gogo's own page transition"));
    assert!(page.contains(&format!("```gogo partial\n{block}\n```\n\n[Copy into my project](own:)\n\nThis page transition is made available by gogo.")), "{page}");
    // A widget of gogo's, by F12: its lines, and no copy.
    let after: usize = PAGE.find("ProgressBar").expect("there") + "ProgressBar".len();
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(after)..SourceByte(after)));
    frame(&mut open.program);
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    let [word, sort, page] = docs(&mut open, "menu.gogo");
    assert_eq!((word.as_str(), sort.as_str()), ("ProgressBar", "gogo's own widget"));
    assert!(page.contains("widget ProgressBar $value=0") && page.ends_with("This widget is made available by gogo. It is not in your project's files.") && !page.contains("(own:)"), "{page}");
    // "Back" in the docs: the page transition again. Its copy.
    open.press("menu.gogo", FILE.docs_back);
    frames_asked_for(&mut open.program);
    assert_eq!(docs(&mut open, "menu.gogo")[0], "feather");
    press_docs_link(&mut open, "menu.gogo", "own:");
    open.read(COPY);
    frames_asked_for(&mut open.program);
    assert_eq!(String::from_utf8_lossy(&open.on_disk(COPY)), gogos, "gogo's file, word for word");
    assert_eq!(open.open_files(), ["menu.gogo", COPY]);
    let with_uses: String = PAGE.replace("View menu", "uses \"page_transitions/feather.gogo\"\nView menu");
    assert_eq!(open.text("menu.gogo"), with_uses);
    assert_eq!(String::from_utf8_lossy(&open.on_disk("menu.gogo")), with_uses, "saved");
    assert!(open.rect(COPY, FILE.code).h > Epx::ZERO, "the copy shows");
    // The name leads to the project's block now.
    open.show("menu.gogo");
    open.read_names("menu.gogo");
    let feather: PointEpx = open.point_of("menu.gogo", "=feather");
    open.click(feather, Mods::CTRL);
    open.read(COPY);
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected(COPY), "feather");
}

/// With Ctrl held, a word that is no name of the project is a link too, and a
/// click on it shows its docs: a kind, a property. A word that gogo has no
/// docs of says so, with the word and a way to the cookbook. F12 does the same
/// from the caret. No file opens, and a name of the project still leads to the
/// line that writes it.
///
/// Red when a kind or a property is no link, when a word written wrong shows
/// the docs of its line's kind, or when a `$value` shows docs.
#[test]
fn a_word_that_is_no_name_leads_to_its_docs() {
    const PAGE: &str = "uses \"look.gogo\"\nView menu {\n    Column main spacing=4 {\n        Divider one .Card, widht=3, color=$accent\n    }\n}\n";
    let mut open: Open = Open::with("typing_word_docs", &[("look.gogo", LOOK_FILE), ("menu.gogo", PAGE)]);
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    let click = |open: &mut Open, words: &str| -> [String; 3] {
        let at: PointEpx = open.point_of("menu.gogo", words);
        open.hover(at, Mods::CTRL);
        assert_eq!(open.underlines("menu.gogo"), 1, "`{words}` is a link");
        open.click(at, Mods::CTRL);
        frames_asked_for(&mut open.program);
        docs(open, "menu.gogo")
    };
    assert_eq!(click(&mut open, "Column")[0], "Column");
    let [word, sort, page] = click(&mut open, "spacing");
    assert_eq!((word.as_str(), sort.as_str()), ("spacing", "property"));
    assert!(!page.contains("Docs not found"), "{page}");
    // Written wrong: no docs, and the word that may be why.
    let [word, sort, page] = click(&mut open, "widht");
    assert_eq!((word.as_str(), sort.as_str()), ("widht", ""));
    assert_eq!(page, "Docs not found. Is there a misspelling in `widht`?\n\n[Look in the cookbook](docs:questions)");
    assert_eq!(open.open_files(), ["menu.gogo"], "no file opens");
    press_docs_link(&mut open, "menu.gogo", "docs:questions");
    assert!(docs(&mut open, "menu.gogo")[2].contains("](docs:question/0)"), "the cookbook's questions");
    // A number is no word.
    let number: PointEpx = open.point_of("menu.gogo", "=3,");
    open.hover(number, Mods::CTRL);
    assert_eq!(open.underlines("menu.gogo"), 0);
    // F12, from right after a word.
    let after: usize = PAGE.find("Divider").expect("there") + "Divider".len();
    open.press("menu.gogo", FILE.code);
    open.in_file("menu.gogo", |_, host| host.ui.runtime.select_places(FILE.code, SourceByte(after)..SourceByte(after)));
    frame(&mut open.program);
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!(docs(&mut open, "menu.gogo")[0], "Divider");
    // A name of the project: to the line that writes it, as before.
    let accent: PointEpx = open.point_of("menu.gogo", "$accent");
    open.click(accent, Mods::CTRL);
    open.read("look.gogo");
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected("look.gogo"), "$accent");
    assert_eq!(docs(&mut open, "menu.gogo")[0], "Divider", "the docs stay");
}

/// A page of the docs stays while the caret moves once a link led to it, or
/// "Pin" was pressed. "Back" goes to the page the link was in, where it was
/// read, and they follow the caret again; with "Pin" on they stay. F1 is the
/// word at the caret, pinned or not.
///
/// Red when a pinned page goes away by itself, when "Pin" says otherwise than
/// they do, or when "Back" starts the page it goes to at its top.
#[test]
fn a_page_of_the_docs_can_be_pinned() {
    const FILE_PATH: &str = "menu.gogo";
    let mut open: Open = Open::with("typing_docs_pinned", &[("look.gogo", LOOK_FILE), (FILE_PATH, DOCS_FILE)]);
    open.show(FILE_PATH);
    let at = |open: &mut Open, words: &str| -> String {
        open.caret_after(FILE_PATH, words);
        docs(open, FILE_PATH)[0].clone()
    };
    let press = |open: &mut Open, button: NodeId| {
        open.press(FILE_PATH, button);
        frames_asked_for(&mut open.program);
    };
    // Whether "Pin" is on, and whether "Back" shows.
    let head = |open: &mut Open| -> (bool, bool) { (open.in_file(FILE_PATH, |_, host| host.ui.is_checked(FILE.docs_pin)), open.rect(FILE_PATH, FILE.docs_back).h > Epx::ZERO) };
    let scroll = |open: &mut Open| -> Epx { open.in_file(FILE_PATH, |_, host| host.ui.scroll_of(FILE.docs.node()).y) };
    assert_eq!((at(&mut open, "paddi").as_str(), head(&mut open)), ("padding", (false, false)));
    // From page to page, and back: the caret moves meanwhile.
    press_docs_link(&mut open, FILE_PATH, "word:property/margin");
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), head(&mut open)), ("margin", (true, true)));
    assert_eq!(at(&mut open, "    Col"), "margin", "it stays");
    press(&mut open, FILE.docs_back);
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), head(&mut open)), ("padding", (false, false)));
    assert_eq!(at(&mut open, "        Pil"), "Pill", "the caret's again");
    // Home, a page far down on it, and back to that place.
    press(&mut open, FILE.docs_home);
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), head(&mut open), scroll(&mut open)), ("gogo", (true, true), Epx::ZERO));
    press_docs_link(&mut open, FILE_PATH, "word:line/Popup");
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), scroll(&mut open)), ("Popup", Epx::ZERO));
    press(&mut open, FILE.docs_back);
    assert_eq!(docs(&mut open, FILE_PATH)[0], "gogo");
    assert!(scroll(&mut open) > Epx(300.0), "{:?}", scroll(&mut open));
    // A question of the cookbook, and a whole page to copy.
    press(&mut open, FILE.docs_back);
    press(&mut open, FILE.docs_home);
    press_docs_link(&mut open, FILE_PATH, "docs:questions");
    assert_eq!(docs(&mut open, FILE_PATH)[0], "How do I…?");
    press_docs_link(&mut open, FILE_PATH, "docs:question/0");
    assert_eq!(docs(&mut open, FILE_PATH)[0], "How do I create a button?");
    // "Pin" off, in the middle of it: the caret's at once.
    press(&mut open, FILE.docs_pin);
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), head(&mut open)), ("Pill", (false, false)));
    // On: it stays, also after a link and "Back".
    press(&mut open, FILE.docs_pin);
    assert_eq!((at(&mut open, "    Col").as_str(), head(&mut open)), ("Pill", (true, false)));
    press(&mut open, FILE.docs_home);
    press(&mut open, FILE.docs_back);
    assert_eq!((at(&mut open, "paddi").as_str(), head(&mut open)), ("Pill", (true, false)));
    open.key(Key::F(1), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!((docs(&mut open, FILE_PATH)[0].as_str(), head(&mut open)), ("padding", (false, false)));
}

/// The words that the docs show, each with how far from the top of the window.
fn docs_in_view(open: &mut Open, path: &str) -> Vec<(String, f32)> {
    let pane: RectEpx = open.rect(path, FILE.docs);
    open.in_file(path, |_, host| {
        let shown = |draw: &Draw| if let Draw::RichText { rect, rich, .. } = draw { Some((host.ui.page.rich(*rich).text().to_string(), *rect)) } else { None };
        host.ui.draws.iter().filter_map(shown).filter(|(_, rect)| rect.x >= pane.x && rect.y >= pane.y && rect.bottom() <= pane.bottom()).map(|(words, rect)| (words, rect.y.0)).collect()
    })
}

/// "Back" from an answer shows the questions as they were left: the line that
/// was pressed is where it was, but for the room between two paragraphs. From an
/// answer that fits the pane, and from a longer one.
///
/// Red when the place is a distance: held to the length of the answer, it was
/// the top after one that fits (the user: "I want on back to return to the same
/// place that I left, not to top of old doc"), and the end of the list after a
/// longer one.
#[test]
fn back_in_the_docs_shows_what_was_left() {
    const FILE_PATH: &str = "menu.gogo";
    let mut open: Open = Open::with("typing_docs_back", &[("look.gogo", LOOK_FILE), (FILE_PATH, DOCS_FILE)]);
    open.show(FILE_PATH);
    frames_asked_for(&mut open.program);
    // Higher than the first two answers.
    open.in_file(FILE_PATH, |_, host| host.ui.runtime.set_prop(FILE.docs_pane, turbodot::gogo::prop::HEIGHT, turbodot::gogo::prop::Sizing::Exact(Epx(480.0))));
    open.press(FILE_PATH, FILE.docs_home);
    press_docs_link(&mut open, FILE_PATH, "docs:questions");
    for down in [194.0, 873.0, 1455.0] {
        // Rolled there, line by line of what is in between.
        for part in 1..=10 {
            open.in_file(FILE_PATH, |_, host| host.ui.set_scroll(FILE.docs, PointEpx::new(0.0, down * part as f32 / 10.0)));
            frames_asked_for(&mut open.program);
        }
        let left: Vec<(String, f32)> = docs_in_view(&mut open, FILE_PATH).into_iter().filter(|(words, _)| words.ends_with('?')).collect();
        assert!(left.len() > 5, "{left:?}");
        // A question in the middle of the view: its link.
        let (question, was): (String, f32) = left[left.len() / 2].clone();
        let at: PointEpx = open.in_file(FILE_PATH, |_, host| {
            let rects = host.ui.layout().expect("laid out");
            let pane: RectEpx = rects.rect(FILE.docs);
            pane.origin() + PointEpx::new(60.0, 0.0) + PointEpx::new(0.0, was - pane.y.0 + 6.0)
        });
        tap_at(&mut open.program, at);
        frames_asked_for(&mut open.program);
        assert_ne!(docs(&mut open, FILE_PATH)[0], "How do I…?", "an answer");
        open.press(FILE_PATH, FILE.docs_back);
        frames_asked_for(&mut open.program);
        assert_eq!(docs(&mut open, FILE_PATH)[0], "How do I…?");
        let back: Vec<(String, f32)> = docs_in_view(&mut open, FILE_PATH);
        let now: f32 = back.iter().find(|(words, _)| *words == question).unwrap_or_else(|| panic!("`{question}` is out of view: {back:?}")).1;
        assert!((now - was).abs() <= 12.0, "{down}: `{question}` was at {was} and is at {now}");
    }
}

/// Ctrl+F after a press in the docs finds in them: the words that show, not the
/// address of a link, every one lit and the first from the view's top on
/// selected. F3 and Shift+F3 go on and back, a link that is followed keeps the
/// words lit on the page it leads to, and Esc closes the bar. A press in the
/// text, and Ctrl+F is the text's again.
///
/// Red when Ctrl+F opens the text's bar, finds what nobody sees, or a page that
/// comes later has none of the words lit.
#[test]
fn ctrl_f_finds_in_the_docs() {
    const FILE_PATH: &str = "menu.gogo";
    let mut open: Open = Open::with("typing_docs_find", &[("look.gogo", LOOK_FILE), (FILE_PATH, DOCS_FILE)]);
    open.show(FILE_PATH);
    frames_asked_for(&mut open.program);
    open.press(FILE_PATH, FILE.docs_home);
    frames_asked_for(&mut open.program);
    // Which of the two bars shows, what the docs' says, and what is selected.
    let look = |open: &mut Open| -> (bool, bool, String, String) {
        frames_asked_for(&mut open.program);
        let (text, docs): (Epx, Epx) = (open.rect(FILE_PATH, FILE.find.root).h, open.rect(FILE_PATH, FILE.docs_find.root).h);
        let selected: String = open.in_file(FILE_PATH, |_, host| host.ui.selected_words(FILE.docs).unwrap_or_default());
        (text > Epx::ZERO, docs > Epx::ZERO, open.words(FILE_PATH, FILE.docs_find.count), selected)
    };
    open.key(Key::Char('f'), Mods::CTRL);
    open.type_words("word:");
    let (text, docs, count, _) = look(&mut open);
    assert_eq!((text, docs, count.as_str()), (false, true, "No results"), "an address is not seen");
    open.key(Key::Char('a'), Mods::CTRL);
    open.type_words("scroll");
    let (_, _, count, selected) = look(&mut open);
    let of: usize = count.strip_prefix("1 of ").unwrap_or_else(|| panic!("{count}")).parse().unwrap();
    assert!(of > 1 && selected.eq_ignore_ascii_case("scroll"), "{count} {selected}");
    open.key(Key::F(3), Mods::NONE);
    assert_eq!(look(&mut open).2, format!("2 of {of}"));
    open.key(Key::F(3), Mods::SHIFT);
    open.key(Key::Up, Mods::NONE);
    assert_eq!(look(&mut open).2, format!("{of} of {of}"), "round at the start");
    // To another page: its places, and it stays at its top.
    press_docs_link(&mut open, FILE_PATH, "word:property/scrollbar_side");
    let (_, is_shown, count, selected) = look(&mut open);
    assert!(is_shown && (count.ends_with(" results") || count == "1 result") && selected.is_empty(), "{count} {selected}");
    assert_eq!(open.in_file(FILE_PATH, |_, host| host.ui.scroll_of(FILE.docs).y), Epx::ZERO);
    assert!(open.program.back());
    assert_eq!((look(&mut open).0, look(&mut open).1), (false, false), "Esc closes it");
    // The keyboard is in the docs still, after "Back" too, then in the text.
    open.press(FILE_PATH, FILE.docs_back);
    open.key(Key::Char('f'), Mods::CTRL);
    assert_eq!((look(&mut open).0, look(&mut open).1), (false, true));
    open.press(FILE_PATH, FILE.code);
    open.key(Key::Char('f'), Mods::CTRL);
    assert_eq!((look(&mut open).0, look(&mut open).1), (true, true));
    assert!(open.program.back());
    assert_eq!((look(&mut open).0, look(&mut open).1), (false, true), "the one in use closes first");
    assert!(open.program.back());
    assert_eq!((look(&mut open).0, look(&mut open).1), (false, false));
}

/// The find bar of the docs says how many other pages have its words. A press on
/// that lists them all, each with its line; one of them opens at the words, and
/// "Back" goes to the list, where it was.
///
/// Red when a page with the words is not counted, when the list's links lead
/// nowhere, or when "Back" loses the list.
#[test]
fn ctrl_f_finds_in_every_page_of_the_docs() {
    const FILE_PATH: &str = "menu.gogo";
    let mut open: Open = Open::with("typing_docs_find_all", &[("look.gogo", LOOK_FILE), (FILE_PATH, DOCS_FILE)]);
    open.show(FILE_PATH);
    frames_asked_for(&mut open.program);
    open.press(FILE_PATH, FILE.docs_home);
    let more = |open: &mut Open| -> String {
        frames_asked_for(&mut open.program);
        if open.rect(FILE_PATH, FILE.docs_find.more).h > Epx::ZERO { open.words(FILE_PATH, FILE.docs_find.more) } else { String::new() }
    };
    let head = |open: &mut Open| -> String { format!("{} {}", open.words(FILE_PATH, FILE.docs_word), open.words(FILE_PATH, FILE.docs_sort)) };
    let selected = |open: &mut Open| -> String { open.in_file(FILE_PATH, |_, host| host.ui.selected_words(FILE.docs).unwrap_or_default()) };
    open.key(Key::Char('f'), Mods::CTRL);
    assert_eq!(more(&mut open), "", "no words");
    open.type_words("clip_te");
    let count: usize = more(&mut open).strip_suffix(" other pages").expect("some have it").parse().expect("a number");
    assert!(count > 3, "{count}");
    open.key(Key::Char('a'), Mods::CTRL);
    open.type_words("zzqzz");
    assert_eq!((more(&mut open).as_str(), open.words(FILE_PATH, FILE.docs_find.count).as_str()), ("", "No results"));
    open.key(Key::Char('a'), Mods::CTRL);
    open.type_words("clip_te");
    frames_asked_for(&mut open.program);
    open.press(FILE_PATH, FILE.docs_find.more);
    assert_eq!(more(&mut open), "", "all are listed");
    // Home has no text of its own: the list is as long as was said.
    assert_eq!(head(&mut open), format!("{count} pages with \u{201C}clip_te\u{201D}"));
    // A page of the list: at the first of its words, with the others said.
    press_docs_link(&mut open, FILE_PATH, "word:property/clip_text");
    assert_eq!(more(&mut open), format!("{} other pages", count - 1));
    assert_eq!((head(&mut open).as_str(), selected(&mut open).as_str()), ("clip_text property", "clip_te"));
    open.press(FILE_PATH, FILE.docs_back);
    assert_eq!((more(&mut open).as_str(), head(&mut open)), ("", format!("{count} pages with \u{201C}clip_te\u{201D}")));
    // Other words: the list of them takes its place.
    open.key(Key::Char('f'), Mods::CTRL);
    open.key(Key::Char('a'), Mods::CTRL);
    open.type_words("scrollbar_side");
    let says: String = more(&mut open);
    open.press(FILE_PATH, FILE.docs_find.more);
    frames_asked_for(&mut open.program);
    assert!(says.ends_with(" pages") && head(&mut open).starts_with(&says), "{says}");
    open.press(FILE_PATH, FILE.docs_back);
    frames_asked_for(&mut open.program);
    assert_eq!(open.words(FILE_PATH, FILE.docs_word), "gogo", "home, from before the first list");
}

/// "Docs" in the page's toolbar turns the docs off in every open file and in the
/// next runs, and F1 turns them on again at the word at the caret. The height
/// they are dragged to is kept too.
///
/// Red when F1 does nothing, when another file or the next run has them as they
/// were, or when the button says otherwise than what shows.
#[test]
fn docs_are_turned_on_and_off() {
    let mut open: Open = Open::with("typing_docs_off", &[("look.gogo", LOOK_FILE), ("menu.gogo", DOCS_FILE)]);
    let button = |open: &mut Open, path: &str| -> (PointEpx, bool) {
        open.in_file(path, |_, host| {
            let mut found: Option<(PointEpx, bool)> = None;
            host.with_child_page(FILE.preview, |_: &mut PreviewPage, host| {
                let docs = preview_page::NAMES.docs;
                found = Some((host.ui.layout().expect("laid out").rect(docs).center(), host.ui.is_checked(docs)));
            });
            found.expect("a `.gogo` file")
        })
    };
    let is_on = |open: &mut Open, path: &str| -> bool {
        let is_shown: bool = open.rect(path, FILE.docs_pane).h > Epx::ZERO;
        assert_eq!(button(open, path).1, is_shown, "the button of {path}");
        is_shown
    };
    open.show("look.gogo");
    open.show("menu.gogo");
    frames_asked_for(&mut open.program);
    assert!(is_on(&mut open, "menu.gogo"));
    // A frame of a wide window: every tool is in the toolbar.
    let wide: SizeEpx = SizeEpx::new(2800.0, WINDOW_SIZE_EPX.h.0);
    open.program.frame(wide, 1.0 / 60.0);
    open.program.frame(wide, 1.0 / 60.0);
    let at: PointEpx = button(&mut open, "menu.gogo").0;
    assert!(at.x > Epx::ZERO);
    tap_at(&mut open.program, at);
    open.program.frame(wide, 1.0 / 60.0);
    frames_asked_for(&mut open.program);
    assert!(!is_on(&mut open, "menu.gogo"));
    open.show("look.gogo");
    assert!(!is_on(&mut open, "look.gogo"), "in the other file too");
    open.show("menu.gogo");
    open.caret_after("menu.gogo", "paddi");
    open.key(Key::F(1), Mods::NONE);
    assert!(is_on(&mut open, "menu.gogo"));
    assert_eq!(docs(&mut open, "menu.gogo")[0], "padding", "at once");
    // The bar over them, 60 up.
    let height: Epx = open.rect("menu.gogo", FILE.docs_pane).h;
    let bar: PointEpx = open.rect("menu.gogo", FILE.docs_split).center();
    let up: PointEpx = PointEpx { x: bar.x, y: bar.y - Epx(60.0) };
    open.hover(bar, Mods::NONE);
    open.program.mouse_button(Buttons::PRIMARY, true, bar, 30.0, Mods::NONE);
    frame(&mut open.program);
    open.program.mouse_moved(up, 30.1, Mods::NONE);
    frame(&mut open.program);
    open.program.mouse_button(Buttons::PRIMARY, false, up, 30.2, Mods::NONE);
    frames_asked_for(&mut open.program);
    let taller: Epx = open.rect("menu.gogo", FILE.docs_pane).h;
    assert!((taller - height - Epx(60.0)).0.abs() < 1.0, "{height:?} to {taller:?}");
    let look = open.program.app().settings.preview.clone();
    assert_eq!((look.shows_docs, look.docs_height), (true, Some(taller.0.round() as u32)));
    open.show("look.gogo");
    frames_asked_for(&mut open.program);
    assert!((open.rect("look.gogo", FILE.docs_pane).h - taller).0.abs() < 1.0, "in the other file too");
}

/// Shows `text`, Markdown, as the docs under the file at `path`, in a window
/// `width` wide, for one frame.
fn show_as_docs(open: &mut Open, path: &str, text: &str, width: f32) {
    let size: SizeEpx = SizeEpx { w: Epx(width), h: Epx(900.0) };
    frames_asked_for(&mut open.program);
    open.in_file(path, |_, host| host.ui.runtime.set_prop(FILE.docs_pane, turbodot::gogo::prop::HEIGHT, turbodot::gogo::prop::Sizing::Exact(Epx(600.0))));
    open.program.frame(size, 1.0 / 60.0);
    open.in_file(path, |_, host| host.ui.set_markdown(FILE.docs, text));
    open.program.frame(size, 1.0 / 60.0);
}

/// What a preview shows: the words of the boxes of its page that show, or what is
/// wrong in their place; empty for one that does not show.
fn previewed(open: &mut Open, path: &str, preview: CodePreviewNames) -> String {
    open.in_file(path, |_, host| {
        let shows = |ui: &PageUi, node: NodeId| !ui.runtime.resolved().gone(&ui.page, node) && ui.layout().expect("laid out").rect(node).h > Epx::ZERO;
        if shows(host.ui, preview.problem_room) {
            return host.ui.source_of(preview.problem).or_else(|| host.ui.text_of(preview.problem)).unwrap_or_default().to_string();
        }
        let mut words: Vec<String> = Vec::new();
        if shows(host.ui, preview.page) {
            host.with_child_page(preview.page, |_: &mut FileOnlyPage, host| words = (0..host.ui.page.nodes.len()).map(NodeId::from_index).filter(|node| shows(host.ui, *node)).filter_map(|node| host.ui.text_of(node)).filter(|words| !words.is_empty()).map(str::to_string).collect());
        }
        words.join(", ")
    })
}

/// The color `key` of the first Label in what a preview shows.
fn color_in_preview(open: &mut Open, path: &str, preview: CodePreviewNames, key: PropKey) -> Color_Straight_Srgb_4xU8_RGBA {
    open.in_file(path, |_, host| {
        let mut color: Option<Value> = None;
        host.with_child_page(preview.page, |_: &mut FileOnlyPage, host| {
            let ui: &PageUi = host.ui;
            let label: NodeId = (0..ui.page.nodes.len()).map(NodeId::from_index).find(|node| ui.page.nodes[node.index()].kind == Kind::Label).expect("a Label");
            color = ui.runtime.resolved().prop(&ui.page, label, key);
        });
        match color {
            Some(Value::VColor(color)) => color,
            other => panic!("a color, not {other:?}"),
        }
    })
}

/// An example in the docs has what it draws beside it, and under it where the
/// pane is narrow, in the frame it shows in: as tall as what it holds. One with a
/// mistake shows the mistake, with the line of the example. A part of a page, and
/// one with nothing to see, show their code alone.
///
/// Red when an example shows nothing or another one's page, when a mistake names
/// a line that the reader does not see, when an empty plate shows, also after a
/// press elsewhere, or when `accent` is another color than the one picked in
/// Settings.
#[test]
fn an_example_in_the_docs_shows_what_it_draws() {
    const PATH: &str = "menu.gogo";
    const PAGE: &str = "```gogo\nLabel one text=\"Saved\", font_size=40, font_color=accent\nButton two text=\"Undo\"\n```\n\n```gogo error=G2001\n$size = 20\nLabel one text=\"Saved\"\nLabel two txt=\"Gone\"\n```\n\n```gogo partial\nwhen hovered background=red\n```\n\n```gogo\nstyle Big font_size=20\n```\n\n```gogo\nPanel empty width=40, height=40\n```\n\n```gogo\nDocument notes width=fill, height=fill\n```";
    let mut open: Open = Open::with("typing_examples", &[(PATH, "View menu { }\n")]);
    open.show(PATH);
    show_as_docs(&mut open, PATH, PAGE, 2000.0);
    let rows: Vec<file_page::DocsGogoCodeSlot> = (0..6).map(|index| example(&mut open, PATH, index)).collect();
    let shown: Vec<String> = rows.iter().map(|row| previewed(&mut open, PATH, row.example)).collect();
    assert_eq!(shown, ["Saved, Undo", "**Line 3, G2001:** `txt=` is not a property \u{2014} did you mean `text=`?", "", "", "", ""]);
    let blue: Color_Straight_Srgb_4xU8_RGBA = open.program.accent().expect("Storvald's own, also before one is picked");
    assert_eq!(color_in_preview(&mut open, PATH, rows[0].example, PropKey::FontColor), blue, "an example's `accent` is Storvald's");
    let green: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x20, 0xC0, 0x60, 0xFF]);
    open.program.set_accent(green);
    open.program.frame(SizeEpx { w: Epx(2000.0), h: Epx(900.0) }, 1.0 / 60.0);
    assert_eq!(color_in_preview(&mut open, PATH, rows[0].example, PropKey::FontColor), green, "as it is picked");
    open.program.set_accent(blue);
    for row in &rows[2..] {
        assert_eq!(open.rect(PATH, row.example.root).h, Epx::ZERO, "no empty plate");
    }
    let (code, beside): (RectEpx, RectEpx) = (open.rect(PATH, rows[0].root), open.rect(PATH, rows[0].example.root));
    assert!(beside.x > code.center().x && (beside.y - code.y).0.abs() < 1.0, "{beside:?} beside the code, in {code:?}");
    assert!(beside.h > Epx(100.0) && beside.h < Epx(150.0), "as tall as its two boxes: {beside:?}");
    // A press anywhere else, as in a chat beside the file, and the window sleeps.
    frames_asked_for(&mut open.program);
    open.press(PATH, FILE.code);
    frames_asked_for(&mut open.program);
    assert!(open.in_file(PATH, |_, host| host.ui.runtime.draw_run(&host.ui.page, rows[0].example.page).is_some()), "its page is still drawn");
    show_as_docs(&mut open, PATH, PAGE, 1100.0);
    let (code, under): (RectEpx, RectEpx) = (open.rect(PATH, rows[0].root), open.rect(PATH, rows[0].example.root));
    assert!((under.x - code.x).0.abs() < 1.0 && under.y > code.y + Epx(30.0) && under.bottom() <= code.bottom() + Epx(0.5), "{under:?} under the code, in {code:?}");
}

/// gogo code in a Markdown file has what it draws beside it with no press, and
/// under it in a narrow pane, with the files of the project. Code that its text
/// calls a part of a page shows alone, and so does code that draws nothing. After
/// a save each block shows what it says by then.
///
/// Red when the code shows alone until something is pressed, when the project's own
/// `uses` are not found, when the code's lines fold anew as the page comes, or when
/// a block shows another one's page.
#[test]
fn gogo_code_in_a_markdown_file_shows_what_it_draws() {
    const PATH: &str = "look.md";
    const TEXT: &str = "```gogo\nuses \"look.gogo\"\nPill one label=\"Ready\"\n```\n\n```gogo partial\nwhen hovered background=red\n```\n\n```gogo\nstyle Big font_size=20\n```\n\n```gogo\nLabel two txt=\"Gone\"\n```\n\nWords.\n";
    let mut open: Open = Open::with("typing_markdown_preview", &[(PATH, TEXT), ("app/ui/look.gogo", "widget Pill $label=\"\" {\n    Label text=$label, padding=8, background=accent\n}\n")]);
    tap(&mut open.program, &RowKey::File(PATH.to_string()));
    let started: std::time::Instant = std::time::Instant::now();
    // The first frame that shows the code: a thread draws its page, and on a quick
    // computer the page is there by now.
    while open.in_file(PATH, |_, host| host.ui.runtime.code_block_row(&host.ui.page, FILE.markdown, 0).is_none()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the file shows");
        frame(&mut open.program);
    }
    let rows: Vec<file_page::MarkdownGogoCodeSlot> = (0..4).map(|index| code_in_markdown(&mut open, PATH, index)).collect();
    let copy: RectEpx = open.rect(PATH, rows[0].copy_code);
    assert!(open.rect(PATH, rows[0].preview.root).w > Epx(200.0), "its place is there, with its page or before it");
    drawn_when(&mut open, PATH, rows[0].preview, "Ready");
    assert_eq!(color_in_preview(&mut open, PATH, rows[0].preview, PropKey::Background), Color_Straight_Srgb_4xU8_RGBA([0x64, 0x95, 0xED, 0xFF]), "`accent` is the app's, gogo's own here, and not Storvald's");
    drawn_when(&mut open, PATH, rows[3].preview, "**Line 1, G2001:** `txt=` is not a property \u{2014} did you mean `text=`?");
    assert_eq!([rows[1], rows[2]].map(|row| open.rect(PATH, row.preview.root).h), [Epx::ZERO; 2], "no empty plate");
    assert_eq!(open.rect(PATH, rows[0].copy_code), copy, "the code kept its room as the page came");
    let (code, beside): (RectEpx, RectEpx) = (open.rect(PATH, rows[0].root), open.rect(PATH, rows[0].preview.root));
    assert!(beside.x > code.center().x && (beside.y - code.y).0.abs() < 1.0, "{beside:?} beside the code, in {code:?}");
    // Saved again: another block comes before it, and its own words are others.
    open.write_elsewhere(PATH, &format!("```gogo\nLabel zero text=\"First\"\n```\n\n{}", TEXT.replace("Ready", "Done")));
    for (index, says) in ["First", "Done"].into_iter().enumerate() {
        let row: file_page::MarkdownGogoCodeSlot = code_in_markdown(&mut open, PATH, index);
        drawn_when(&mut open, PATH, row.preview, says);
    }
    open.program.frame(SizeEpx { w: Epx(700.0), h: WINDOW_SIZE_EPX.h }, 1.0 / 60.0);
    let row: file_page::MarkdownGogoCodeSlot = code_in_markdown(&mut open, PATH, 1);
    let (code, under): (RectEpx, RectEpx) = (open.rect(PATH, row.root), open.rect(PATH, row.preview.root));
    assert!((under.x - code.x).0.abs() < 1.0 && under.y > code.y + Epx(30.0) && under.bottom() <= code.bottom() + Epx(0.5), "{under:?} under the code, in {code:?}");
}

/// The boxes of the gogo code at `index` among the blocks of code of the Markdown
/// file at `path`.
fn code_in_markdown(open: &mut Open, path: &str, index: usize) -> file_page::MarkdownGogoCodeSlot {
    open.in_file(path, |_, host| FILE.markdown_gogo_code.at(host.ui.runtime.code_block_row(&host.ui.page, FILE.markdown, index).expect("in view")))
}

/// Waits until `preview` shows `says`.
fn drawn_when(open: &mut Open, path: &str, preview: CodePreviewNames, says: &str) {
    let started: std::time::Instant = std::time::Instant::now();
    while previewed(open, path, preview) != says {
        assert!(started.elapsed() < std::time::Duration::from_secs(5), "`{}`, not `{says}`", previewed(open, path, preview));
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(&mut open.program);
    }
}

/// Draws pages of the docs in a large window, each example with what it draws
/// beside it, and a Markdown file with gogo code in it, for a person to look at
/// (`target/pictures/examples_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn examples_are_drawn() {
    const WRONG: &str = "View menu {\n    Label hello text=\"Hello\", font_colr=red\n}\n";
    const NOTES: &str = "# The menu\n\nTwo buttons under a title:\n\n```gogo\nColumn spacing=8 {\n    Label title text=\"Moon Lander\", font_size=22\n    Button start text=\"Start\"\n    Button quit text=\"Quit\"\n}\n```\n\nA word with a slip in it:\n\n```gogo\nLabel hello text=\"Hello\", font_colr=red\n```\n\nA style, which draws nothing by itself:\n\n```gogo\nstyle Title font_size=22\n```\n";
    let mut open: Open = Open::with("typing_examples_drawn", &[("menu.gogo", "View menu {\n    Label hello text=\"Hello\"\n}\n"), ("wrong.gogo", WRONG), ("notes.md", NOTES)]);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |open: &mut Open, name: &str| {
        for _ in 0..60 {
            open.program.frame(SizeEpx { w: Epx(1500.0), h: Epx(900.0) }, 1.0 / 60.0);
        }
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("examples_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    };
    open.show("menu.gogo");
    for (name, link) in [("padding", "word:property/padding"), ("repeat", "word:line/repeat"), ("question", "docs:question/3"), ("document", "word:line/Document")] {
        let page: String = storvald::gogo_docs::DocsPage::at(link).and_then(|page| page.text()).expect("a page");
        show_as_docs(&mut open, "menu.gogo", &page, 1500.0);
        draw(&mut open, name);
    }
    // Scrolled with the mouse over a preview, which ends at the docs' edge.
    let over: PointEpx = { let preview: NodeId = example(&mut open, "menu.gogo", 0).example.root; open.rect("menu.gogo", preview).center() };
    open.program.wheel(over, -1.5, Mods::NONE);
    draw(&mut open, "scrolled");
    // What a mistake means: each example of it with what the compiler says.
    open.show("wrong.gogo");
    open.read_names("wrong.gogo");
    draw(&mut open, "mistake");
    // A Markdown file, in a wide pane and in a narrow one.
    open.show("notes.md");
    let first: CodePreviewNames = code_in_markdown(&mut open, "notes.md", 0).preview;
    drawn_when(&mut open, "notes.md", first, "Moon Lander, Start, Quit");
    draw(&mut open, "markdown");
    for _ in 0..60 {
        open.program.frame(SizeEpx { w: Epx(800.0), h: Epx(900.0) }, 1.0 / 60.0);
    }
    let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/examples_markdown_narrow.png"));
    gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
}

/// Draws the docs under a page, for a person to look at
/// (`target/pictures/docs_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn docs_are_drawn() {
    let mut open: Open = Open::with("typing_docs_drawn", &[("look.gogo", LOOK_FILE), ("menu.gogo", DOCS_FILE)]);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    open.show("menu.gogo");
    for (name, words) in [("property", "paddi"), ("widget", "    Lab"), ("project", "        Pil")] {
        open.caret_after("menu.gogo", words);
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("docs_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    }
    let copy: NodeId = example(&mut open, "menu.gogo", 0).copy_code;
    open.press("menu.gogo", copy);
    let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/docs_copied.png"));
    gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    // The home page and what it leads to, higher than the pane is at first.
    open.in_file("menu.gogo", |_, host| host.ui.runtime.set_prop(FILE.docs_pane, turbodot::gogo::prop::HEIGHT, turbodot::gogo::prop::Sizing::Exact(Epx(560.0))));
    open.press("menu.gogo", FILE.docs_home);
    frames_asked_for(&mut open.program);
    for (name, link) in [("home", "docs:questions"), ("questions", "docs:question/0"), ("answer", "")] {
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("docs_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
        if !link.is_empty() {
            press_docs_link(&mut open, "menu.gogo", link);
        }
    }
    // Ctrl+F in the docs.
    open.press("menu.gogo", FILE.docs_home);
    open.key(Key::Char('f'), Mods::CTRL);
    open.type_words("scroll");
    frames_asked_for(&mut open.program);
    for name in ["find", "found"] {
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("docs_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
        if name == "find" {
            open.press("menu.gogo", FILE.docs_find.more);
            frames_asked_for(&mut open.program);
        }
    }
    // The text's own menu.
    let word: PointEpx = open.point_of("menu.gogo", "$accent");
    open.program.mouse_button(Buttons::SECONDARY, true, word, 30.0, Mods::NONE);
    frame(&mut open.program);
    frame(&mut open.program);
    let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures/text_menu.png"));
    gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
}

/// "Preview" over a `.gogo` file hides the page the file makes and the docs
/// under it, for that file alone, and its text takes the room. F12 still goes
/// to where a name is written, also after more was typed; F1 brings the page
/// back for its docs. "Gogo UI preview" in Settings says whether a file that
/// opens shows its page.
///
/// Red when the button hides nothing, when a hidden page finds no names any
/// more, or when a file opens against the settings.
#[test]
fn preview_shows_or_hides_the_page_of_a_gogo_file() {
    const LOOK: &str = "style Card background=#202020\n";
    const MENU: &str = "uses \"look.gogo\"\n\nView menu {\n    Panel box .Card\n}\n";
    let mut open: Open = Open::with("typing_preview", &[("menu.gogo", MENU), ("look.gogo", LOOK), ("other.gogo", "View other {\n}\n"), ("third.gogo", "View third {\n}\n"), ("a.txt", "text")]);
    // Whether "Preview" over the file is lit. `None`: it has none.
    let preview = |open: &Open, path: &str| -> Option<bool> {
        let button: NodeId = PROJECT.open_files.at(open.pane(path).expect("an open file")).preview_toggle.node();
        let page: &PageUi = content(&open.program);
        (!page.runtime.resolved().gone(&page.page, button)).then(|| page.is_checked(button))
    };
    let keep = |open: &mut Open, path: &str| _ = open.program.with_child_page(shown_box(&open.program), |project: &mut storvald::project_page::ProjectPage, host| project.keep_file(host, path));
    let press_preview = |open: &mut Open, path: &str| {
        let button: NodeId = PROJECT.open_files.at(open.pane(path).expect("open")).preview_toggle.node();
        let at: PointEpx = content(&open.program).layout().expect("laid out").rect(button).center();
        tap_at(&mut open.program, at);
        frames_asked_for(&mut open.program);
    };
    open.show("menu.gogo");
    open.read_names("menu.gogo");
    keep(&mut open, "menu.gogo");
    let with_page: Epx = open.rect("menu.gogo", FILE.text_side).w;
    assert_eq!(preview(&open, "menu.gogo"), Some(true), "on at first");
    assert!(open.rect("menu.gogo", FILE.page_side).w > Epx(100.0));
    // The line under the page's tools says what Ctrl does over the page.
    let mut hint: Option<(String, bool)> = None;
    open.in_file("menu.gogo", |_, host| host.with_child_page(FILE.preview, |_: &mut PreviewPage, host| hint = Some((host.ui.text_of(preview_page::NAMES.pick_hint).unwrap_or_default().to_string(), host.ui.layout().expect("laid out").rect(preview_page::NAMES.pick_hint).h > Epx::ZERO))));
    assert_eq!(hint, Some(("Ctrl+click pick".to_string(), true)));

    press_preview(&mut open, "menu.gogo");
    assert_eq!((preview(&open, "menu.gogo"), open.rect("menu.gogo", FILE.page_side).w), (Some(false), Epx::ZERO));
    assert!(open.rect("menu.gogo", FILE.text_side).w > with_page + Epx(100.0), "the text has the room");
    // A name typed since is found: the hidden page is compiled on.
    open.caret_after("menu.gogo", "uses \"look.gogo\"");
    open.key(Key::Enter, Mods::NONE);
    open.type_words("style Plate background=#101010");
    open.caret_after("menu.gogo", ".Card");
    open.type_words(" { Panel two .Plate }");
    assert!(open.text("menu.gogo").contains("look.gogo\"\nstyle Plate background=#101010\n") && open.text("menu.gogo").contains(".Card { Panel two .Plate }"), "{}", open.text("menu.gogo"));
    open.read_names("menu.gogo");
    frames_asked_for(&mut open.program);
    open.caret_after("menu.gogo", ".Plate");
    open.key(Key::F(12), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!((open.selected("menu.gogo").as_str(), open.open_files()), ("Plate", vec!["menu.gogo".to_string()]), "on the line that writes it");
    open.caret_after("menu.gogo", ".Card");
    open.key(Key::F(12), Mods::NONE);
    open.read("look.gogo");
    frames_asked_for(&mut open.program);
    assert_eq!(open.selected("look.gogo"), "Card");
    keep(&mut open, "look.gogo");
    assert_eq!((preview(&open, "look.gogo"), preview(&open, "menu.gogo")), (Some(true), Some(false)), "for that file alone");

    // The docs are under the page.
    open.show("menu.gogo");
    open.press("menu.gogo", FILE.code);
    open.key(Key::F(1), Mods::NONE);
    frames_asked_for(&mut open.program);
    assert_eq!(preview(&open, "menu.gogo"), Some(true));
    assert!(open.rect("menu.gogo", FILE.page_side).w > Epx(100.0) && open.rect("menu.gogo", FILE.docs_pane).h > Epx::ZERO);

    open.show("a.txt");
    frames_asked_for(&mut open.program);
    assert_eq!(preview(&open, "a.txt"), None, "no `.gogo` file");
    keep(&mut open, "a.txt");

    // A file that opens while Settings say "Off" shows its text alone, and
    // "Preview" over it shows its page.
    open.program.with_child_page(shown_box(&open.program), |_: &mut storvald::project_page::ProjectPage, host| host.app.set_gogo_preview(storvald::settings::GogoPreview::Off).expect("the settings can be written"));
    open.show("other.gogo");
    frames_asked_for(&mut open.program);
    keep(&mut open, "other.gogo");
    assert_eq!((preview(&open, "other.gogo"), open.rect("other.gogo", FILE.page_side).w), (Some(false), Epx::ZERO));
    assert_eq!(preview(&open, "menu.gogo"), Some(true), "one that is open stays as it is");
    press_preview(&mut open, "other.gogo");
    assert!(preview(&open, "other.gogo") == Some(true) && open.rect("other.gogo", FILE.page_side).w > Epx(100.0));
    assert_eq!(storvald::settings::Settings::read(&open.place.data.join("settings.json")).gogo_preview, storvald::settings::GogoPreview::Off, "kept");
    open.program.with_child_page(shown_box(&open.program), |_: &mut storvald::project_page::ProjectPage, host| host.app.set_gogo_preview(storvald::settings::GogoPreview::On).expect("the settings can be written"));
    open.show("third.gogo");
    frames_asked_for(&mut open.program);
    assert_eq!(preview(&open, "third.gogo"), Some(true));
}

/// Long lines of a file go on past the edge of its pane, and "Wrap" over it
/// folds them, in every open file and at the next start; Alt+Z turns it too. It
/// does not stand over a Markdown file as it reads, whose words always fold, nor
/// over a picture.
///
/// Red when one file folds and the next does not, or "Wrap" is lit and the lines
/// go on.
#[test]
fn wrap_folds_the_lines_of_every_file() {
    let long: String = format!("{}end\nlast", "word ".repeat(100));
    let mut open: Open = Open::with("wrap", &[("a.txt", &long), ("b.txt", &long), ("a.md", &long), ("a.png", "no picture")]);
    let wrap = |open: &Open, path: &str| -> Option<bool> {
        let button: NodeId = PROJECT.open_files.at(open.pane(path).expect("an open file")).wrap_lines.node();
        let page: &PageUi = content(&open.program);
        (!page.runtime.resolved().gone(&page.page, button)).then(|| page.is_checked(button))
    };
    // How far the lines go sideways, and down.
    let range = |open: &mut Open, path: &str| -> (Epx, Epx) { open.in_file(path, |_, host| host.ui.scroll_range(FILE.code)).to_array().into() };
    open.show("a.txt");
    frames_asked_for(&mut open.program);
    let before: (Epx, Epx) = range(&mut open, "a.txt");
    // Its tab stays as the next file opens.
    open.program.with_child_page(shown_box(&open.program), |project: &mut storvald::project_page::ProjectPage, host| project.keep_file(host, "a.txt"));
    assert_eq!(wrap(&open, "a.txt"), Some(false));
    assert!(before.0 > Epx(1000.0), "{before:?}");
    // The caret brings the end of a long line into view.
    open.press("a.txt", FILE.code);
    open.key(Key::Home, Mods::CTRL);
    open.key(Key::End, Mods::NONE);
    assert_eq!(open.in_file("a.txt", |_, host| host.ui.scroll_of(FILE.code).x), before.0);

    let button: NodeId = PROJECT.open_files.at(open.pane("a.txt").expect("open")).wrap_lines.node();
    let at: PointEpx = content(&open.program).layout().expect("laid out").rect(button).center();
    tap_at(&mut open.program, at);
    frames_asked_for(&mut open.program);
    assert_eq!((wrap(&open, "a.txt"), range(&mut open, "a.txt").0), (Some(true), Epx::ZERO));
    assert_eq!(open.in_file("a.txt", |_, host| host.ui.scroll_of(FILE.code).x), Epx::ZERO);
    assert!(open.program.app().settings.wraps_lines && storvald::settings::Settings::read(&open.place.data.join("settings.json")).wraps_lines, "kept");
    // The next file folds from its first frame on, and Alt+Z turns both.
    open.show("b.txt");
    frames_asked_for(&mut open.program);
    assert_eq!((wrap(&open, "b.txt"), range(&mut open, "b.txt").0), (Some(true), Epx::ZERO));
    open.press("b.txt", FILE.code);
    open.key(Key::Char('z'), Mods { alt: true, ..Mods::NONE });
    frames_asked_for(&mut open.program);
    assert_eq!((wrap(&open, "b.txt"), wrap(&open, "a.txt"), range(&mut open, "b.txt").0), (Some(false), Some(false), before.0));
    assert_eq!(open.text("b.txt"), long, "no letter is typed");

    open.show("a.md");
    frames_asked_for(&mut open.program);
    assert_eq!(wrap(&open, "a.md"), None, "as it reads");
    open.key(Key::Char('z'), Mods { alt: true, ..Mods::NONE });
    assert!(!open.program.app().settings.wraps_lines, "nothing to turn");
    open.press("a.md", FILE.edit_toggle);
    frames_asked_for(&mut open.program);
    assert_eq!(wrap(&open, "a.md"), Some(false), "as it is written");
    open.press("a.md", FILE.edit_toggle);
    frames_asked_for(&mut open.program);
    assert_eq!(wrap(&open, "a.md"), None);
    open.show("a.png");
    frames_asked_for(&mut open.program);
    assert_eq!(wrap(&open, "a.png"), None);
}

/// Draws a file with long lines, gone sideways, with a box of carets and folded,
/// for a person to look at (`target/pictures/wrap_*.png`).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn long_lines_are_drawn() {
    let long: String = (0..30).map(|at| format!("part_{at}: usize, ")).collect();
    let code: String = (0..40).map(|line| if line % 7 == 3 { format!("fn line_{line}({long}) {{}}\n") } else { format!("    let value_{line}: usize = {line} + 1; // short\n") }).collect();
    let mut open: Open = Open::with("wrap_drawn", &[("main.rs", &code)]);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |open: &mut Open, name: &str| {
        frames_asked_for(&mut open.program);
        let file: PathBuf = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(format!("wrap_{name}.png"));
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&file).expect("the picture is saved");
    };
    open.show("main.rs");
    let from: PointEpx = open.point_of("main.rs", "value_4:");
    open.program.mouse_button(Buttons::PRIMARY, true, from, 20.0, Mods { alt: true, ..Mods::NONE });
    open.program.mouse_moved(from + PointEpx::new(60.0, 80.0), 20.1, Mods { alt: true, ..Mods::NONE });
    open.program.mouse_button(Buttons::PRIMARY, false, from + PointEpx::new(60.0, 80.0), 20.2, Mods { alt: true, ..Mods::NONE });
    draw(&mut open, "box");
    open.caret_after("main.rs", "fn line_3(");
    open.key(Key::End, Mods::NONE);
    let code: PointEpx = open.rect("main.rs", FILE.code).center();
    open.hover(code, Mods::NONE);
    draw(&mut open, "sideways");
    open.key(Key::Char('z'), Mods { alt: true, ..Mods::NONE });
    draw(&mut open, "folded");
}
