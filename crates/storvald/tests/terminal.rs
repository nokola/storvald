//! A terminal in a pane of a project's page: what its program hears of the
//! keyboard and the mouse, and when it ends. The programs are a stand-in
//! (`place`), but for one real shell.

use crate::place;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use place::*;
use storvald::{AppState, WINDOW_SIZE_EPX};
use storvald::claude_code::ProgramStart;
use storvald::kept_terminals::{KeptText, OpenTerminal};
use storvald::pane_kind::guest_path;
use storvald::programs::{Console, ConsoleSize, FromConsole, OsPrograms, Programs, shell_in};
use storvald::project_page::ProjectPage;
use storvald::run_code::{Shell, what_to_type};
use storvald::settings::Accent;
use storvald::settings_page::SettingsPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::terminal::{Begin, Run, Terminal, terminal_path};
use storvald::terminal_page::TerminalPage;
use storvald::ui::project_page::Pane;
use storvald::zoom_parts;
use storvald::ui::terminal_page;
use turbodot::gogo::{Buttons, Draw, Key, Mods, NodeId, NodeName, PointEpx, RectEpx, SizeEpx, TextMeasure};
use turbodot::prelude::{Epx, ItemKey, PageUi, PxPerEpx};
use turbodot::{PlatformAsk, Program, Waker, WindowId, WindowsAsk};

/// Nodes of a terminal's page.
const TERMINAL: terminal_page::Names = terminal_page::NAMES;

/// The size of one letter, and the room around the letters, in epx.
const LETTER: (f32, f32) = (13.0 * 1229.0 / 2048.0, 17.0);
const PAD: f32 = 8.0;

/// A project with a terminal of the person's own shell in it, whose program
/// has started.
fn with_terminal(place: &Place) -> (Program<AppState>, ConsoleProgram) {
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::NewTerminal);
    until_runs(&mut program, 0);
    let shell: ConsoleProgram = place.programs.console(0);
    (program, shell)
}

/// Frames until the terminal `id` knows that its program runs.
///
/// Needed because a program starts on a thread of its own, and is in
/// `StandIn::started` a moment before its terminal knows of it: a tab closed in
/// between ends the program, also one that a test has at work.
#[track_caller]
fn until_runs(program: &mut Program<AppState>, id: u32) {
    until(program, |program| program.app().terminals.iter().any(|terminal| terminal.id == id && terminal.run() == Run::Runs));
}

/// The rows of the terminals in "Working on", with when each was opened.
fn of_terminals(program: &Program<AppState>) -> Vec<String> {
    page(program).side_rows().iter().filter(|row| matches!(row.key, RowKey::Terminal(_))).map(|row| format!("  {} [{}]", row.title, row.status)).collect()
}

fn terminal(program: &Program<AppState>, id: u32) -> Arc<Terminal> {
    program.app().terminals.iter().find(|terminal| terminal.id == id).expect("it is open").clone()
}

/// The program writes `words`; the terminal shows `shown` after it.
#[track_caller]
fn write(program: &mut Program<AppState>, shell: &ConsoleProgram, words: &str, shown: &str) {
    shell.write(words);
    until(program, |program| terminal(program, 0).text().contains(shown));
}

/// The page of the terminal with the number `id`.
fn terminal_ui(program: &Program<AppState>, id: u32) -> &PageUi {
    let ui: &PageUi = content(program);
    let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from(terminal_path(id).as_str())).expect("it has a pane");
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("its page")
}

/// The place in the window of the letter in `column` and `line` of the first
/// terminal.
fn letter(program: &Program<AppState>, column: usize, line: usize) -> PointEpx {
    let grid: RectEpx = terminal_ui(program, 0).layout().expect("laid out").rect(TERMINAL.grid);
    PointEpx { x: grid.x + Epx(PAD + LETTER.0 * (column as f32 + 0.3)), y: grid.y + Epx(PAD + LETTER.1 * (line as f32 + 0.5)) }
}

/// A press of `button` at `from`, with a move to `to` before its lift.
fn drag(program: &mut Program<AppState>, button: Buttons, from: PointEpx, to: PointEpx, mods: Mods) {
    press_at(program, program_clock(), button, from, to, mods);
}

fn press_at(program: &mut Program<AppState>, t: f64, button: Buttons, from: PointEpx, to: PointEpx, mods: Mods) {
    program.mouse_button(button, true, from, t, mods);
    if to != from {
        program.mouse_moved(to, t + 0.02, mods);
    }
    program.mouse_button(button, false, to, t + 0.04, mods);
    frame(program);
}

/// What the program asks of the PC since the last call.
fn asks(program: &mut Program<AppState>) -> Vec<PlatformAsk> {
    std::iter::from_fn(|| program.take_platform_ask()).collect()
}

fn copied(text: &str) -> Vec<PlatformAsk> {
    vec![PlatformAsk::CopyText { text: text.to_string() }]
}

/// Presses the mouse's middle button on the last tab, a terminal's, which
/// closes it.
fn close_last_tab(program: &mut Program<AppState>) {
    let title: String = program.app().terminals.last().expect("a terminal").title.clone();
    let before: usize = page(program).open_files().len();
    let side: RectEpx = rect(program, PROJECT.side_pane);
    let ui: &PageUi = content(program);
    let tabs = (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.text_of(*node) == Some(title.as_str())).map(|node| rect(program, node)).filter(|tab| tab.w > Epx::ZERO && tab.x > side.x + side.w);
    let at: PointEpx = tabs.max_by(|a, b| a.x.0.total_cmp(&b.x.0)).expect("its tab").center();
    drag(program, Buttons::MIDDLE, at, at, Mods::NONE);
    frame(program);
    assert_eq!(page(program).open_files().len(), before - 1, "the tab is gone");
}

/// "+ New terminal" opens the shell in a pane, in the project's folder, as
/// large as the pane, with the keyboard: it hears every key, also those that
/// mean something in Storvald elsewhere. It gets a row, and goes with its
/// program.
///
/// Red when Esc goes back, Ctrl+W closes the tab, Tab leaves the terminal, or
/// a terminal is in the files the project opens with at the next start.
#[test]
fn a_terminal_is_a_pane_that_hears_every_key() {
    let place: Place = Place::new("terminal", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    assert_eq!(shell.start.folder.file_name(), place.folder.file_name());
    let [row] = of_terminals(&program).try_into().expect("one terminal");
    assert!(row.contains(':') && working_on(&program) == [row.clone()], "with the time it was opened, and no session: {row}");
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&RowKey::Terminal(0))], "its row is picked");

    write(&mut program, &shell, "\x1b[1mready\x1b[0m> ", "ready>");
    for letter in "dir".chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    for (key, mods) in [(Key::Enter, Mods::NONE), (Key::Tab, Mods::NONE), (Key::Escape, Mods::NONE), (Key::Char('w'), Mods::CTRL), (Key::Char('c'), Mods::CTRL), (Key::Enter, Mods::SHIFT), (Key::Up, Mods::NONE)] {
        program.key(key, mods);
    }
    frame(&mut program);
    assert_eq!(shell.take_heard(), "dir\r\t\x1b\x17\x03\x1b\r\x1b[A");
    assert_eq!(shown_terminal(&program), Some(0), "it stays");
    program.key(Key::Char('p'), Mods::CTRL);
    frame(&mut program);
    assert!(go_to_ui(&program).is_some() && shell.take_heard().is_empty(), "Ctrl+P is Storvald's");
    assert!(program.back(), "Esc closes the box");
    frame(&mut program);
    assert!(go_to_ui(&program).is_none());

    let before: (u16, u16) = *shell.sizes.lock().unwrap().last().expect("a size");
    for _ in 0..3 {
        program.frame(SizeEpx::new(700.0, 400.0), 1.0 / 60.0);
    }
    let after: (u16, u16) = *shell.sizes.lock().unwrap().last().expect("a size");
    assert!(after.0 < before.0 && after.1 < before.1 && shell.sizes.lock().unwrap().len() == 2, "one size for a new window: {before:?} {after:?}");
    frame(&mut program);

    shell.end("");
    until(&mut program, |program| of_terminals(program).is_empty());
    assert!(page(&program).open_files().is_empty() && program.app().terminals.is_empty());
}

/// Copy, paste and links as in Windows Terminal.
///
/// Red when Ctrl+C stops a program while text is selected, a paste of many
/// lines runs the first by itself in a program that marks pastes, or a link
/// opens at a plain press.
#[test]
fn copy_paste_and_links() {
    let place: Place = Place::new("terminal_copy", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "one two three\r\nsee https://example.com/a for more", "for more");
    let ctrl_c = (Key::Char('c'), Mods::CTRL);

    let (from, to): (PointEpx, PointEpx) = (letter(&program, 4, 0), letter(&program, 7, 0));
    drag(&mut program, Buttons::PRIMARY, from, to, Mods::NONE);
    program.key(ctrl_c.0, ctrl_c.1);
    assert_eq!(asks(&mut program), copied("two"));
    assert_eq!(shell.take_heard(), "", "the program hears nothing of it");
    program.key(ctrl_c.0, ctrl_c.1);
    assert_eq!((asks(&mut program), shell.take_heard().as_str()), (vec![], "\x03"), "nothing is selected any more: it stops the program");

    // Two presses take a word, three a line, as slow as the system lets a
    // double click be (`DeviceFacts::double_click_time`); the right button
    // copies.
    for presses in [(2, "three"), (3, "one two three\n")] {
        let (at, t): (PointEpx, f64) = (letter(&program, 9, 0), program_clock());
        for press in 0..presses.0 {
            press_at(&mut program, t + 0.45 * f64::from(press), Buttons::PRIMARY, at, at, Mods::NONE);
        }
        drag(&mut program, Buttons::SECONDARY, at, at, Mods::NONE);
        assert_eq!(asks(&mut program), copied(presses.1), "{} presses", presses.0);
    }
    // And pastes when nothing is selected, as Ctrl+V does.
    let at: PointEpx = letter(&program, 0, 5);
    drag(&mut program, Buttons::SECONDARY, at, at, Mods::NONE);
    assert_eq!(asks(&mut program), [PlatformAsk::PasteText]);
    program.text_pasted(Some("a\r\nb".to_string()));
    assert_eq!(shell.take_heard(), "a\rb");
    shell.write("\x1b[?2004h");
    write(&mut program, &shell, "marks", "marks");
    program.key(Key::Char('v'), Mods::CTRL);
    assert_eq!(asks(&mut program), [PlatformAsk::PasteText]);
    program.text_pasted(Some("a\nb".to_string()));
    assert_eq!(shell.take_heard(), "\x1b[200~a\rb\x1b[201~");
    // A picture is on the clipboard: the program looks for it itself.
    program.key(Key::Char('v'), Mods::CTRL);
    program.text_pasted(None);
    assert_eq!((asks(&mut program).len(), shell.take_heard().as_str()), (1, "\x16"));

    let at: PointEpx = letter(&program, 12, 1);
    drag(&mut program, Buttons::PRIMARY, at, at, Mods::NONE);
    assert_eq!(asks(&mut program), [], "a plain press selects");
    drag(&mut program, Buttons::PRIMARY, at, at, Mods::CTRL);
    assert_eq!(asks(&mut program), [PlatformAsk::OpenUrl { url: "https://example.com/a".to_string() }]);
    // A program may put a text on the clipboard, and read none.
    write(&mut program, &shell, "\x1b]52;c;?\x07\x1b]52;c;aGVsbG8=\x07copied", "copied");
    assert_eq!(asks(&mut program), copied("hello"));
    assert_eq!(shell.take_heard(), "");
}

/// Behind selected letters lies the color of a picked row, in the accent the
/// person picked: a pick shows at once, with the letters still selected.
///
/// Red when a terminal selects in blue in a red Storvald.
#[test]
fn selected_letters_have_the_accent_behind_them() {
    let place: Place = Place::new("terminal_accent", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "one two three", "three");
    let (from, to): (PointEpx, PointEpx) = (letter(&program, 4, 0), letter(&program, 7, 0));
    drag(&mut program, Buttons::PRIMARY, from, to, Mods::NONE);
    // The plate behind "two": the one three letters wide.
    let behind = |program: &Program<AppState>| -> Vec<[u8; 4]> {
        terminal_ui(program, 0).page.surface_commands(TERMINAL.grid).iter().filter_map(|draw| if let Draw::Quad { rect, color, .. } = draw { ((rect.w.0 / LETTER.0).round() == 3.0).then_some(color.0) } else { None }).collect()
    };
    let blue: Vec<[u8; 4]> = behind(&program);
    assert!(matches!(blue[..], [[red, _, blue, 255]] if blue > red), "{blue:?}");
    assert!(program.with_page(|_: &mut ShellPage, host| {
        host.app.set_look(|settings| settings.accent = Accent::Red).expect("the settings can be written");
        ShellPage::show_look(host);
    }));
    frames(&mut program);
    let red: Vec<[u8; 4]> = behind(&program);
    assert!(matches!(red[..], [[red, _, blue, 255]] if red > blue), "{red:?}");
}

/// On a screen of any scaling the letters stand where the terminal counts
/// them: the text of a whole line is as wide as its places, and two presses
/// on a word take that word.
///
/// Red when a letter is counted as wide as 13 epx ask for: at 150 % the engine
/// draws it at 19 pixels, not 19.5, and "path" in column 40 selects "ath ".
#[test]
fn letters_stand_in_their_places_at_every_scaling() {
    let place: Place = Place::new("terminal_scaled", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let line: &str = "Check the spelling of the name, or if a path was included";
    write(&mut program, &shell, &format!("{line}\r\n\x1b[1m{line}\x1b[0m"), "included");
    for scaling in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
        program.set_px_per_epx(PxPerEpx(scaling));
        frame(&mut program);
        frame(&mut program);
        let ui: &PageUi = terminal_ui(&program, 0);
        let measure = program.assets().measure(PxPerEpx(scaling));
        let mut place_of_bold: Option<RectEpx> = None;
        for draw in ui.page.surface_commands(TERMINAL.grid) {
            let Draw::Text { text, rect, font, font_size, .. } = draw else { continue };
            let (text, font): (&str, &str) = (ui.page.str(*text), ui.page.str(*font));
            let letters: f32 = text.chars().count() as f32;
            // The rectangle has room for one letter more.
            let places: f32 = rect.w.0 * letters / (letters + 1.0);
            let drawn: f32 = measure.measure(text, *font_size, None, Some(font)).w.0;
            assert!((drawn - places).abs() * scaling <= 1.0, "at {scaling}, {font}: {letters} letters are {drawn} epx wide, their places {places}");
            if font.ends_with("#bold") {
                place_of_bold = Some(*rect);
            }
        }
        let (grid, bold): (RectEpx, RectEpx) = (ui.layout().expect("laid out").rect(TERMINAL.grid), place_of_bold.expect("a bold line"));
        let each: Epx = bold.w / (line.len() as f32 + 1.0);
        let on_the_word: PointEpx = PointEpx { x: grid.x + bold.x + each * (line.find("path").expect("a word") as f32 + 0.2), y: grid.y + bold.y + bold.h / 2.0 };
        let t: f64 = program_clock();
        for press in 0..2 {
            press_at(&mut program, t + 0.1 * f64::from(press), Buttons::PRIMARY, on_the_word, on_the_word, Mods::NONE);
        }
        program.key(Key::Char('c'), Mods::CTRL);
        assert_eq!(asks(&mut program), copied("path"), "at {scaling}");
    }
}

/// Lines that scrolled away come back with the wheel, Shift+Page up and the
/// thumb at the right; a key typed shows the last ones again. A program that
/// fills the screen gets arrows for the wheel.
#[test]
fn what_scrolled_away_comes_back() {
    let place: Place = Place::new("terminal_scroll", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let lines: String = (0..200).map(|line| format!("line {line}\r\n")).collect();
    write(&mut program, &shell, &format!("{lines}end"), "end");
    let shows = |program: &Program<AppState>, line: &str| terminal(program, 0).text().lines().any(|shown| shown == line);
    assert!(shows(&program, "line 199") && !shows(&program, "line 150"));
    let at: PointEpx = letter(&program, 3, 3);
    program.wheel(at, 16.0, Mods::NONE);
    assert!(shows(&program, "line 150") && !shows(&program, "line 199"), "three lines a notch");
    program.key(Key::PageUp, Mods::SHIFT);
    assert!(!shows(&program, "line 150"));
    assert_eq!(shell.take_heard(), "");
    program.key(Key::Char('x'), Mods::NONE);
    assert!(shows(&program, "line 199"));
    assert_eq!(shell.take_heard(), "x");

    let grid: RectEpx = terminal_ui(&program, 0).layout().expect("laid out").rect(TERMINAL.grid);
    let thumb = |down: Epx| PointEpx { x: grid.x + grid.w - Epx(6.0), y: grid.y + down };
    drag(&mut program, Buttons::PRIMARY, thumb(grid.h - Epx(4.0)), thumb(Epx(-40.0)), Mods::NONE);
    assert!(shows(&program, "line 0"));
    drag(&mut program, Buttons::PRIMARY, thumb(grid.h / 2.0), thumb(grid.h / 2.0), Mods::NONE);
    assert!(shows(&program, "line 100"), "a press beside it brings it there: {}", terminal(&program, 0).text());

    write(&mut program, &shell, "\x1b[?1049h\x1b[Hfull", "full");
    program.wheel(at, 1.0, Mods::NONE);
    program.key(Key::PageUp, Mods::SHIFT);
    assert_eq!(shell.take_heard(), "\x1b[A\x1b[A\x1b[A\x1b[5;2~", "Shift+Page up is the program's");
}

/// A program that asks for it hears the mouse, and when its terminal gets the
/// keyboard or loses it; Shift keeps the mouse for a selection.
#[test]
fn a_program_that_asks_hears_the_mouse() {
    let place: Place = Place::new("terminal_mouse", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "\x1b[?1002h\x1b[?1006h\x1b[?1004hpick me", "pick me");
    let (from, to): (PointEpx, PointEpx) = (letter(&program, 5, 0), letter(&program, 7, 2));
    drag(&mut program, Buttons::PRIMARY, from, to, Mods::NONE);
    assert_eq!(shell.take_heard(), "\x1b[<0;6;1M\x1b[<32;8;3M\x1b[<0;8;3m");
    drag(&mut program, Buttons::SECONDARY, from, from, Mods::NONE);
    program.wheel(from, 1.0, Mods::NONE);
    program.mouse_moved(to, program_clock(), Mods::NONE);
    assert_eq!(shell.take_heard(), "\x1b[<2;6;1M\x1b[<2;6;1m\x1b[<64;6;1M", "a move with no button is not asked for");
    assert_eq!(asks(&mut program), []);
    let end: PointEpx = letter(&program, 7, 0);
    drag(&mut program, Buttons::PRIMARY, from, end, Mods::SHIFT);
    program.key(Key::Char('c'), Mods::CTRL);
    assert_eq!((asks(&mut program), shell.take_heard().as_str()), (copied("me"), ""));

    tap(&mut program, &RowKey::List(List::Todos));
    program.key(Key::Down, Mods::NONE);
    program.key(Key::Char('p'), Mods::CTRL);
    frame(&mut program);
    assert_eq!(shell.take_heard(), "\x1b[O", "the side pane has the keyboard, and Ctrl+P is Storvald's");
    assert!(files_to_go_to(&program).iter().all(|(_, path)| *path != terminal_path(0)), "a terminal is no file to go to");
    assert!(program.back());
    frame(&mut program);
    tap(&mut program, &RowKey::Terminal(0));
    frame(&mut program);
    assert_eq!(shell.take_heard(), "\x1b[I");
}

/// A closed tab ends a shell with nothing at work in it. One at work goes on
/// with its row, and a press there brings it back as it is by then.
#[test]
fn a_closed_tab_ends_a_shell_at_rest() {
    let place: Place = Place::new("terminal_close", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    place.programs.at_work.lock().unwrap().push(100);
    close_last_tab(&mut program);
    assert!(shell.is_running() && of_terminals(&program).len() == 1);
    write(&mut program, &shell, "built in 3 s", "built");
    tap(&mut program, &RowKey::Terminal(0));
    frame(&mut program);
    assert_eq!(shown_terminal(&program), Some(0));
    program.key(Key::Char('x'), Mods::NONE);
    assert_eq!(shell.take_heard(), "x", "it has the keyboard again");
    assert_eq!(place.programs.started.lock().unwrap().len(), 1, "the same program");

    place.programs.at_work.lock().unwrap().clear();
    close_last_tab(&mut program);
    assert!(!shell.is_running());
    until(&mut program, |program| of_terminals(program).is_empty() && program.app().terminals.is_empty());

    // Closed while at work, it ends by itself later.
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |program| program.app().terminals.last().is_some_and(|terminal| terminal.run() == Run::Runs));
    place.programs.at_work.lock().unwrap().push(101);
    close_last_tab(&mut program);
    place.programs.console(1).end("exit code: 1");
    until(&mut program, |program| of_terminals(program).is_empty() && program.app().terminals.is_empty());
}

/// A closed tab ends a `claude` that waits for the next message, and one in
/// which nothing was said; one at work goes on.
#[test]
fn a_closed_tab_leaves_a_session_at_work() {
    let place: Place = Place::new("terminal_session", &["main.rs"]);
    place.begin_in_terminal();
    let mut program: Program<AppState> = place.start_and_look();
    go_on_in_terminal(&place, &mut program, 0);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&session_key(&program, 0))], "its row is picked");
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    place.programs.set_live(&[(100, &id, Some("Boss fight"), "busy", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Boss fight [busy]"]);
    let close = |program: &mut Program<AppState>| {
        program.with_child_page(shown_box(program), |page: &mut ProjectPage, host| page.close_pane(host, &terminal_path(0)));
        frame(program);
        assert_eq!(shown_terminal(program), None);
    };
    close(&mut program);
    assert!(place.programs.console(0).is_running());
    let row: RowKey = session_key(&program, 0);
    tap(&mut program, &row);
    assert_eq!(shown_terminal(&program), Some(0));
    place.programs.set_live(&[(100, &id, Some("Boss fight"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Boss fight [idle]"]);
    close(&mut program);
    assert!(!place.programs.console(0).is_running());
    place.programs.set_live(&[]);
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);

    // Opened and closed, before Claude Code lists it.
    drop(program);
    place.begin_in_terminal();
    let mut program: Program<AppState> = place.start_and_look();
    go_on_in_terminal(&place, &mut program, 1);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
    let opened: u32 = program.app().terminals[0].id;
    program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.close_pane(host, &terminal_path(opened)));
    until(&mut program, |program| working_on(program) == ["  Earlier", "    Boss fight"]);
    assert!(!place.programs.console(1).is_running() && place.sessions().len() == 1, "{:?}", place.sessions());
}

/// A `claude` in a terminal that writes by itself is at work: the ring turns on
/// its project's tab, also while another project's is picked. One that shows
/// what the person types is not, nor a shell with a command that writes.
///
/// Red when Claude works in a terminal and the project's tab says nothing, or
/// when it says so while the person types.
#[test]
fn a_projects_tab_says_that_claude_works_in_a_terminal() {
    let place: Place = Place::new("terminal_ring", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    place.begin_in_terminal();
    let mut program: Program<AppState> = place.start_and_look();
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    go_on_in_terminal(&place, &mut program, 0);
    until_runs(&mut program, 0);
    tap(&mut program, &RowKey::NewTerminal);
    until_runs(&mut program, 1);
    let (claude, shell): (ConsoleProgram, ConsoleProgram) = (place.programs.console(0), place.programs.console(1));
    // A key is pressed before each word, or none; the ring after 1.3 seconds.
    let write_on = |program: &mut Program<AppState>, console: &ConsoleProgram, is_typed: bool| -> Vec<bool> {
        for _ in 0..13 {
            if is_typed {
                terminal(program, 0).key(Key::Char('a'), Mods::NONE);
            }
            console.write("a");
            std::thread::sleep(Duration::from_millis(100));
            frame(program);
        }
        frame(program);
        claude_works_by_tabs(program)
    };
    assert_eq!(write_on(&mut program, &shell, false), [false, false], "a shell's command");
    assert_eq!(write_on(&mut program, &claude, true), [false, false], "what the person types");
    // Its last answer is over.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(write_on(&mut program, &claude, false), [true, false]);
    show_project(&mut program, &rover);
    frame(&mut program);
    assert_eq!(claude_works_by_tabs(&program), [true, false], "out of view");
    claude.end("");
    until(&mut program, |program| claude_works_by_tabs(program) == [false, false]);
}

/// What the question before the window closes says. `None`: it does not show.
fn question(program: &Program<AppState>) -> Option<String> {
    let window: &PageUi = program.ui();
    let is_shown: bool = window.layout().expect("laid out").rect(SHELL.closing).h > Epx::ZERO;
    is_shown.then(|| format!("{} {}", window.text_of(SHELL.closing_work).unwrap_or_default(), window.text_of(SHELL.closing_ask).unwrap_or_default()))
}

/// The person closes the window. Returns whether it closes.
fn close_window(program: &mut Program<AppState>) -> bool {
    let does_close: bool = program.may_close();
    frame(program);
    frame(program);
    does_close
}

fn press_button(program: &mut Program<AppState>, button: NodeId) {
    let at: PointEpx = program.ui().layout().expect("laid out").rect(button).center();
    tap_at(program, at);
}

/// The window closes at once with nothing at work. Over a command in a
/// terminal it asks: Enter, Esc and "Keep open" keep it, with the keyboard
/// back where it was; "Close anyway" and a second close are a yes.
///
/// Red when a build is gone at a press on the X, or when the question cannot
/// be got past.
#[test]
fn the_window_asks_before_it_closes_over_a_command() {
    let place: Place = Place::new("closing", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "ready> ", "ready>");
    assert!(close_window(&mut program) && question(&program).is_none(), "a shell at rest");

    place.programs.at_work.lock().unwrap().push(100);
    assert!(!close_window(&mut program));
    assert_eq!(question(&program).as_deref(), Some("A command is still running in a terminal. Close Storvald anyway?"));
    program.key(Key::Char('x'), Mods::NONE);
    assert_eq!(shell.take_heard(), "", "the terminal does not hear the question's keys");
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    frame(&mut program);
    assert_eq!(question(&program), None);
    program.key(Key::Char('x'), Mods::NONE);
    assert_eq!(shell.take_heard(), "x", "it has the keyboard again");

    assert!(!close_window(&mut program));
    assert!(program.back(), "Esc");
    frame(&mut program);
    assert_eq!(question(&program), None);
    assert!(!close_window(&mut program));
    press_button(&mut program, SHELL.keep_open.node());
    assert!(question(&program).is_none() && asks(&mut program).is_empty());

    // The title bar is the person's still: a pick of a tab goes on working, and
    // the window's X pressed again is a yes.
    assert!(!close_window(&mut program));
    press_button(&mut program, SHELL.window_buttons.close_window.node());
    assert_eq!(asks(&mut program), [PlatformAsk::AskToCloseWindow]);
    let home: NodeId = home_tab(&program);
    press_button(&mut program, home);
    assert_eq!(question(&program), None);

    assert!(!close_window(&mut program));
    press_button(&mut program, SHELL.close_anyway.node());
    assert_eq!(asks(&mut program), [PlatformAsk::CloseWindow]);
    assert!(close_window(&mut program), "the X pressed twice");
}

/// Esc over Settings answers the question before the window closes first, as
/// the question is on top; the next Esc leaves Settings.
///
/// Red when Settings goes and the question stays.
#[test]
fn esc_answers_the_question_before_it_leaves_settings() {
    let place: Place = Place::new("closing_settings", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "ready> ", "ready>");
    place.programs.at_work.lock().unwrap().push(100);
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| host.nav.go(SettingsPage::default())));
    frame(&mut program);
    let shows_settings = |program: &Program<AppState>| program.child_page::<SettingsPage>(shown_box(program)).is_some();
    assert!(shows_settings(&program) && !close_window(&mut program) && question(&program).is_some());
    for (is_settings, _press) in [(true, "first"), (false, "second")] {
        assert!(program.back());
        frame(&mut program);
        assert_eq!((question(&program), shows_settings(&program)), (None, is_settings));
    }
}

/// Claude in the middle of its turn counts, in a terminal as in a chat, also
/// while it asks the person something; one that waits for the next message
/// does not.
#[test]
fn the_window_asks_before_it_closes_over_claude() {
    let place: Place = Place::new("closing_claude", &["main.rs"]);
    for _ in 0..2 {
        place.begin_in_terminal();
    }
    let mut program: Program<AppState> = place.start_and_look();
    go_on_in_terminal(&place, &mut program, 0);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    let claude: ConsoleProgram = place.programs.console(0);
    write(&mut program, &claude, "thinking", "thinking");
    assert!(close_window(&mut program), "nothing was said to it");
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    write(&mut program, &claude, " harder", "harder");
    assert!(!close_window(&mut program));
    assert_eq!(question(&program).as_deref(), Some("Claude is still working. Close Storvald anyway? You can continue the conversation later."));
    assert!(program.back());
    claude.end("");
    until(&mut program, |program| program.app().terminals.is_empty());

    go_on_in_terminal(&place, &mut program, 1);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
    let id: String = place.programs.arg_after(1, "--session-id").expect("a new conversation");
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    assert!(close_window(&mut program), "it waits for the next message, and writes nothing");
    place.programs.console(1).end("");
    until(&mut program, |program| program.app().terminals.is_empty());

    start_session_by(&mut program, &RowKey::NewSession);
    until(&mut program, |program| program.app().chats.iter().all(|chat| chat.is_running()));
    assert!(close_window(&mut program), "it waits for a message");
    program.app().chats[0].say("Write them");
    assert!(!close_window(&mut program));
    assert!(question(&program).is_some_and(|words| words.starts_with("Claude is still working. ")));
}

/// A closed project takes its terminals at rest with it. One at work has its
/// row again when the project is opened, in the side pane as it was left.
#[test]
fn a_closed_project_ends_its_terminals_at_rest() {
    let place: Place = Place::new("terminal_project", &["main.rs"]);
    place.begin_in_terminal();
    let (mut program, at_rest) = with_terminal(&place);
    tap(&mut program, &RowKey::NewTerminal);
    go_on_in_terminal(&place, &mut program, 0);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 3);
    let (at_work, session): (ConsoleProgram, ConsoleProgram) = (place.programs.console(1), place.programs.console(2));
    place.programs.at_work.lock().unwrap().push(101);
    let id: String = place.programs.arg_after(2, "--session-id").expect("a new conversation");
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    place.programs.set_live(&[(102, &id, Some("Waits for me"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program).first().is_some_and(|row| row == "  Waits for me [idle]"));

    let shell: &PageUi = program.ui();
    let tab: RectEpx = (0..shell.page.nodes.len()).map(NodeId::from_index).find(|node| shell.text_of(*node) == Some("Moon Lander")).map(|node| shell.layout().expect("laid out").rect(node)).expect("the project's tab");
    drag(&mut program, Buttons::MIDDLE, tab.center(), tab.center(), Mods::NONE);
    frame(&mut program);
    assert!(program.app().tabs.projects.is_empty(), "the project is closed");
    assert_eq!([at_rest.is_running(), at_work.is_running(), session.is_running()], [false, true, false]);
    assert_eq!(program.app().terminals.len(), 1);

    program.with_page(|window: &mut ShellPage, host| {
        host.app.open_project(place.folder.clone()).expect("the settings can be written");
        window.show_project(host, &place.folder);
    });
    until(&mut program, |program| program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| !page.is_reading()) && of_terminals(program).len() == 1);
    tap(&mut program, &RowKey::Terminal(1));
    assert_eq!(shown_terminal(&program), Some(1));
}

/// A program that ends with trouble, or does not start, says why in its pane.
#[test]
fn a_program_that_ends_with_trouble_says_why() {
    let place: Place = Place::new("terminal_trouble", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let says = |program: &Program<AppState>, id: u32| {
        let ui: &PageUi = terminal_ui(program, id);
        if ui.layout().expect("laid out").rect(TERMINAL.ended).h > Epx::ZERO { ui.text_of(TERMINAL.ended).unwrap_or_default().to_string() } else { String::new() }
    };
    assert_eq!(says(&program, 0), "");
    write(&mut program, &shell, "panicked", "panicked");
    shell.end("exit code: 101");
    until(&mut program, |program| !says(program, 0).is_empty());
    assert!(says(&program, 0).contains("exit code: 101") && terminal(&program, 0).text().contains("panicked"), "{}", says(&program, 0));
    assert!(of_terminals(&program).is_empty(), "nothing runs");

    *place.programs.no_console.lock().unwrap() = "pwsh.exe: not found".to_string();
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |program| !says(program, 1).is_empty());
    assert!(says(&program, 1).contains("pwsh.exe: not found"));
    close_last_tab(&mut program);
    until(&mut program, |program| program.app().terminals.len() == 1);
    assert_eq!(page(&program).open_files(), [terminal_path(0)]);
    program.quitting();
    assert!(page(&place.start()).open_files().is_empty(), "what it said is not asked for again");
}

/// Storvald closed and started again has the terminals it had: each pane where
/// it was, with its last lines and their colors over a new shell. One behind
/// another tab begins as its tab is picked, and what the person types before
/// the shell is there reaches it. One that was closed is gone, with its lines
/// (the user, 2026-12-20: "terminal windows are not restored").
///
/// Red when a start runs a shell nobody sees, or a terminal opened after it
/// gets the number of one that came back.
#[test]
fn terminals_come_back_at_the_next_start() {
    let place: Place = Place::new("terminal_back", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "\x1b[32mone\x1b[0m> ", "one>");
    program.key(Key::Char('x'), Mods::NONE);
    write(&mut program, &shell, "x\r\nsaid by one\r\none> ", "said by one");
    for at in 1..3 {
        tap(&mut program, &RowKey::NewTerminal);
        place.programs.console(at).write("just looked at> ");
        until(&mut program, |program| terminal(program, at as u32).text().contains("looked"));
    }
    close_last_tab(&mut program);
    let rows: Vec<String> = of_terminals(&program);
    let lines = |id: u32| place.data.join(format!("terminals/{id}.txt"));
    std::fs::create_dir_all(place.data.join("terminals")).expect("the folder can be made");
    std::fs::write(lines(2), "of the one that was closed").expect("the file can be written");
    tap(&mut program, &RowKey::Terminal(0));
    program.quitting();
    drop(program);
    assert_eq!([0, 1, 2].map(|id| lines(id).exists()), [true, false, false], "of the one that was used alone");

    let mut again: Program<AppState> = place.start();
    let is_in_view = |program: &Program<AppState>, id: u32| {
        let ui: &PageUi = content(program);
        ui.is_pane_shown(ui.row_for_key(PROJECT.panes, &ItemKey::from(terminal_path(id).as_str())).expect("it has a pane"))
    };
    assert_eq!(page(&again).open_files(), [terminal_path(0), terminal_path(1)]);
    assert_eq!([0, 1].map(|id| is_in_view(&again, id)), [true, false], "the tab that was picked");
    assert_eq!(of_terminals(&again), rows);
    assert_eq!(tree_ui(&again).selected_keys(TREE.lists), [ItemKey::from(&RowKey::Terminal(0))]);
    let shell: ConsoleProgram = place.programs.console(3);
    assert_eq!(shell.start.folder.file_name(), place.folder.file_name());
    write(&mut again, &shell, "new> ", "new>");
    let shown: String = terminal(&again, 0).text();
    let shown: Vec<&str> = shown.lines().collect();
    assert!(matches!(shown[..], ["one> x", "said by one", "one>", says, "new>"] if says.starts_with("I kept the lines above from 20") && says.ends_with(". The shell below is new.")), "{shown:?}");
    let green = turbodot::gogo::Color_Straight_Srgb_4xU8_RGBA([0x7F, 0xC9, 0x7F, 0xFF]);
    let ui: &PageUi = terminal_ui(&again, 0);
    assert!(ui.page.surface_commands(TERMINAL.grid).iter().any(|draw| matches!(draw, Draw::Text { text, color, .. } if ui.page.str(*text) == "one" && *color == green)));
    assert_eq!((terminal(&again, 1).run(), place.programs.started.lock().unwrap().len()), (Run::Waits, 4), "nobody sees the other one");

    // Typed, and its pane made narrower, before its program is there.
    let holds = place.programs.started.lock().unwrap();
    tap(&mut again, &RowKey::Terminal(1));
    again.key(Key::Char('h'), Mods::NONE);
    again.key(Key::Char('i'), Mods::NONE);
    again.frame(SizeEpx::new(700.0, 400.0), 1.0 / 60.0);
    assert_eq!(terminal(&again, 1).run(), Run::Starts);
    drop(holds);
    let second: ConsoleProgram = place.programs.console(4);
    while terminal(&again, 1).run() != Run::Runs {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(second.take_heard(), "hi");
    let sizes: Vec<(u16, u16)> = second.sizes.lock().unwrap().clone();
    let (wide, narrow): (u16, u16) = (shell.sizes.lock().unwrap()[0].0, sizes.last().expect("a size").0);
    // One size alone where the program's thread began only after the frame.
    assert!(sizes.len() <= 2 && narrow < wide, "{sizes:?}, {wide} wide before");
    frame(&mut again);
    tap(&mut again, &RowKey::NewTerminal);
    assert_eq!(shown_terminal(&again), Some(2), "the next number");
}

/// Red when a terminal is kept only as Storvald ends in order: its program runs on
/// after a crash, and nobody would see it again.
#[test]
fn a_terminal_comes_back_after_storvald_was_killed() {
    let place: Place = Place::new("terminal_killed", &["main.rs"]);
    let (mut program, _shell) = with_terminal(&place);
    frame(&mut program);
    let rows: Vec<String> = of_terminals(&program);
    assert_eq!(rows.len(), 1, "{rows:?}");
    drop(program);
    assert_eq!(of_terminals(&place.start()), rows);
}

/// A terminal that is closed before its program is there leaves none running.
#[test]
fn a_terminal_closed_as_it_starts_leaves_no_program() {
    let place: Place = Place::new("terminal_closed_early", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    let holds = place.programs.started.lock().unwrap();
    tap(&mut program, &RowKey::NewTerminal);
    assert_eq!(terminal(&program, 0).run(), Run::Starts);
    close_last_tab(&mut program);
    drop(holds);
    let shell: ConsoleProgram = place.programs.console(0);
    until(&mut program, |_| !shell.is_running());
    assert!(program.app().terminals.is_empty() && of_terminals(&program).is_empty());
}

/// What was kept of a terminal stays as it is until the person uses it again:
/// no greeting of a shell is added at each start.
#[test]
fn a_terminal_nobody_used_comes_back_as_it_was() {
    let place: Place = Place::new("terminal_unused", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    program.key(Key::Enter, Mods::NONE);
    write(&mut program, &shell, "first> \r\nsecond> ", "second>");
    program.focus_lost();
    let file = place.data.join("terminals/0.txt");
    let kept = || std::fs::read_to_string(&file).expect("its lines are kept");
    assert_eq!(kept(), "first>\r\nsecond>");
    write(&mut program, &shell, "ls\r\nthird> ", "third>");
    program.focus_lost();
    assert_eq!(kept(), "first>\r\nsecond> ls\r\nthird>");
    program.quitting();
    for start in 1..3 {
        let mut again: Program<AppState> = place.start();
        place.programs.console(start).write("hello> ");
        until(&mut again, |program| terminal(program, 0).text().contains("hello>"));
        again.quitting();
        assert_eq!(kept(), "first>\r\nsecond> ls\r\nthird>", "start {start}");
    }
}

/// A session's terminal comes back on the same conversation, as its tab is
/// picked. Until then its session is an earlier one, whose row leads there.
#[test]
fn a_sessions_terminal_comes_back_on_its_conversation() {
    let place: Place = Place::new("terminal_session_back", &["main.rs"]);
    place.begin_in_terminal();
    let mut program: Program<AppState> = place.start_and_look();
    go_on_in_terminal(&place, &mut program, 0);
    let id: String = place.programs.arg_after(0, "--session-id").expect("a new conversation");
    place.keep_conversation(&id, &[said_elsewhere("user", "hi", "2026-12-15T09:12:08.254Z")]);
    program.key(Key::Char('h'), Mods::NONE);
    place.programs.console(0).write("hello");
    until(&mut program, |program| terminal(program, 0).text() == "hello");
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    program.quitting();
    drop(program);

    let mut again: Program<AppState> = place.start();
    assert_eq!((shown_terminal(&again), working_on(&again)), (None, vec!["  Earlier".to_string(), "    (no name)".to_string()]));
    assert_eq!(place.programs.started.lock().unwrap().len(), 1, "nobody sees it");
    open_earlier(&mut again);
    tap(&mut again, &RowKey::EarlierSession(place.sessions()[0].clone()));
    assert_eq!(shown_terminal(&again), Some(0), "the pane it had");
    assert_eq!(place.programs.arg_after(1, "--resume"), Some(id));
    until(&mut again, |program| working_on(program) == ["  New session [starting]"]);
    assert!(!place.data.join("terminals/0.txt").exists(), "Claude Code shows its talk again itself");
}

/// A session the person started by typing `claude` in a terminal here is that
/// terminal's row while it runs, picked as the terminal's was, and leads there.
/// The ring on the project's tab turns while Claude works in it. While it waits
/// for the next message, the window closes with no question, and a closed tab
/// ends it.
///
/// Red when one terminal has two rows, or when Storvald takes a `claude` that
/// waits for a command at work.
#[test]
fn a_session_typed_into_a_shell_is_found_there() {
    let place: Place = Place::new("terminal_typed", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let picked = |program: &Program<AppState>| tree_ui(program).selected_keys(TREE.lists);
    let before: Vec<String> = working_on(&program);
    assert_eq!((before.len(), picked(&program)), (1, vec![ItemKey::from(&RowKey::Terminal(0))]));
    // The shell has started a program that runs: `claude`.
    place.programs.at_work.lock().unwrap().push(100);
    place.programs.over.lock().unwrap().push((150, 100));
    place.programs.set_live(&[(150, "typed", Some("Typed by hand"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Typed by hand [idle]"]);
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::Session("typed".to_string()))]);
    assert!(close_window(&mut program), "it waits for a message");
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    assert_eq!(shown_terminal(&program), None);
    tap(&mut program, &RowKey::Session("typed".to_string()));
    assert_eq!(shown_terminal(&program), Some(0));
    assert!(place.programs.shown.lock().unwrap().is_empty() && !is_shown_in_tree(&program, TREE.notice), "no window is looked for");
    // The pane that shows again gives it its size: for 300 ms it answers that.
    for _ in 0..17 {
        shell.write("a");
        std::thread::sleep(Duration::from_millis(100));
        frame(&mut program);
    }
    frame(&mut program);
    assert_eq!(claude_works_by_tabs(&program), [true]);
    assert!(!close_window(&mut program));
    assert_eq!(question(&program).as_deref(), Some("Claude is still working. Close Storvald anyway? You can continue the conversation later."));
    assert!(program.back());

    place.programs.set_live(&[]);
    until(&mut program, |program| working_on(program) == before);
    assert_eq!(picked(&program), [ItemKey::from(&RowKey::Terminal(0))]);
    place.programs.set_live(&[(150, "typed", Some("Typed by hand"), "idle", &place.folder)]);
    until(&mut program, |program| working_on(program) == ["  Typed by hand [idle]"]);
    close_last_tab(&mut program);
    assert!(!shell.is_running());
}

/// A real shell on a console of this PC: it starts in the folder it is given,
/// draws for a terminal, hears what is typed, and its end is heard. One whose
/// console closes ends with what it started.
#[test]
fn a_shell_of_this_pc_runs_on_a_console() {
    let (shell, echo): (&str, &str) = if cfg!(windows) { ("cmd.exe", "echo in %CD% %TERM% %CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT%\r") } else { ("sh", "echo in $PWD $TERM $CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT\r") };
    let folder: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_console_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let start: ProgramStart = ProgramStart { program: shell.into(), args: Vec::new(), folder: folder.clone(), left_out: Vec::new() };
    let programs: Arc<dyn Programs> = Arc::new(OsPrograms::default());
    let wakes: Arc<AtomicUsize> = Arc::default();
    let counted: Arc<AtomicUsize> = wakes.clone();
    let waker: Waker = Waker::for_test(move || _ = counted.fetch_add(1, Ordering::Relaxed));
    let open = || -> Arc<Terminal> { Terminal::new(folder.clone(), OpenTerminal::default(), Begin::with(start.clone())) };
    let wait = |what: &str, is_it: &dyn Fn() -> bool| {
        let started: std::time::Instant = std::time::Instant::now();
        while !is_it() {
            assert!(started.elapsed() < Duration::from_secs(30), "{what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let terminal: Arc<Terminal> = open();
    assert_eq!(terminal.pid(), None, "not before it is shown");
    terminal.fit(&programs, &waker, SizeEpx::new(1600.0, 400.0), PxPerEpx(1.0), 1.0);
    wait("it runs", &|| terminal.pid().is_some());
    let pid: u32 = terminal.pid().expect("it runs");
    wait("it says who it is", &|| !terminal.text().is_empty());
    let typed = |words: &str| words.chars().for_each(|letter| terminal.key(if letter == '\r' { Key::Enter } else { Key::Char(letter) }, Mods::NONE));
    typed(echo);
    let name: String = folder.file_name().expect("a name").to_string_lossy().into_owned();
    wait("it echoes", &|| terminal.text().lines().any(|line| line.starts_with("in ") && line.contains(&format!("{name} xterm-256color 1"))));
    assert!(!programs.has_started_any(pid), "at rest");
    assert!(programs.programs_over(pid).contains(&std::process::id()));
    typed("exit 3\r");
    wait("its end is heard", &|| terminal.has_ended());
    assert!(format!("{:?}", terminal.run()).contains('3'), "{:?}", terminal.run());
    wait("its end wakes the window, though nobody took the news before", &|| wakes.load(Ordering::Relaxed) == 2);

    let closed: Arc<Terminal> = open();
    closed.fit(&programs, &Waker::for_test(|| {}), SizeEpx::new(800.0, 400.0), PxPerEpx(1.0), 1.0);
    wait("it runs", &|| closed.pid().is_some());
    let pid: u32 = closed.pid().expect("it runs");
    closed.close();
    wait("it is gone", &|| programs.programs_over(pid).is_empty());

    let missing: ProgramStart = ProgramStart { program: "storvald-has-no-such-program".into(), ..start.clone() };
    let (to_us, _heard) = mpsc::channel();
    let why: String = programs.start_on_console("terminal:9", &missing, ConsoleSize { columns: 80, lines: 24 }, Box::new(move |said: FromConsole| drop(to_us.send(said)))).map(|console: Box<dyn Console>| console.pid()).expect_err("there is none");
    assert!(why.contains("storvald-has-no-such-program"), "{why}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A real console of this PC under a pane that is dragged narrower and lower,
/// and back (docs/todo-claude.md/CL60): each line its shell wrote is there
/// once, in its order, and the pane shows what it did. So it is at the next
/// start of Storvald, with those lines over a new shell.
///
/// Red when a higher pane takes back the lines that scrolled away (Windows'
/// console writes its own screen over them), or each size of a drag is given
/// before the console has answered the one before.
#[test]
fn no_line_is_lost_as_a_pane_is_dragged() {
    const LINES: usize = 30;
    let (shell, counts): (&str, String) = if cfg!(windows) { ("cmd.exe", format!("for /l %i in (1,1,{LINES}) do @echo line %i.\r")) } else { ("sh", format!("i=1; while [ $i -le {LINES} ]; do echo line $i.; i=$((i+1)); done\r")) };
    let data: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_dragged_{}", std::process::id()));
    let start: ProgramStart = ProgramStart { program: shell.into(), args: Vec::new(), folder: std::env::temp_dir(), left_out: Vec::new() };
    let programs: Arc<dyn Programs> = Arc::new(OsPrograms::default());
    let wait = |terminal: &Terminal, what: &str, is_it: &dyn Fn() -> bool| {
        let started: std::time::Instant = std::time::Instant::now();
        while !is_it() {
            assert!(started.elapsed() < Duration::from_secs(30), "{what}: {}", terminal.text());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let fit = |terminal: &Arc<Terminal>, columns: usize, lines: usize| {
        terminal.fit(&programs, &Waker::for_test(|| {}), SizeEpx::new(23.0 + LETTER.0 * columns as f32, 2.0 * PAD + LETTER.1 * lines as f32), PxPerEpx(1.0), 1.0);
    };
    let comes_to_rest = |terminal: &Terminal| {
        // As its page does in the frames after a drag.
        wait(terminal, "it has its pane's size", &|| terminal.follow_pane() || !terminal.is_behind_its_pane());
        std::thread::sleep(Duration::from_millis(400));
    };
    let last: String = format!("line {LINES}.");
    let is_at_rest_after = |terminal: &Terminal, line: &str| terminal.text().lines().rev().take(4).skip(1).any(|shown| shown.contains(line));
    let is_dragged = |terminal: &Arc<Terminal>| {
        let before: String = terminal.text();
        for step in (0..32).chain((0..32).rev()) {
            fit(terminal, 100 - step, 40 - step);
            std::thread::sleep(Duration::from_millis(8));
        }
        comes_to_rest(terminal);
        assert_eq!(terminal.text(), before);
        // All there is, in one pane.
        fit(terminal, 100, 120);
        comes_to_rest(terminal);
        let there: Vec<String> = terminal.text().lines().filter(|line| line.starts_with("line ")).map(str::to_string).collect();
        assert_eq!(there, (1..=LINES).map(|at| format!("line {at}.")).collect::<Vec<_>>());
        fit(terminal, 100, 40);
        comes_to_rest(terminal);
    };
    let terminal: Arc<Terminal> = Terminal::new(std::env::temp_dir(), OpenTerminal::default(), Begin::with(start.clone()));
    fit(&terminal, 100, 40);
    wait(&terminal, "it says who it is", &|| !terminal.text().is_empty());
    counts.chars().for_each(|letter| terminal.key(if letter == '\r' { Key::Enter } else { Key::Char(letter) }, Mods::NONE));
    wait(&terminal, "it counts", &|| is_at_rest_after(&terminal, &last));
    is_dragged(&terminal);
    let prompt: String = terminal.text().lines().last().unwrap_or_default().to_string();
    KeptText::of(&data, 0).keep(&terminal);
    terminal.close();

    let again: Arc<Terminal> = Terminal::new(std::env::temp_dir(), OpenTerminal::default(), Begin { kept: Some(KeptText::of(&data, 0)), ..Begin::with(start) });
    fit(&again, 100, 40);
    let says: &str = "The shell below is new.";
    let has_prompt = || again.text().lines().skip_while(|line| !line.contains(says)).skip(1).last().is_some_and(|line| line == prompt);
    wait(&again, "the new shell waits for a command", &has_prompt);
    std::thread::sleep(Duration::from_millis(400));
    assert!(again.text().lines().any(|line| line == last), "{}", again.text());
    is_dragged(&again);
    again.close();
    let _ = std::fs::remove_dir_all(&data);
}

/// The sizes of a pane that is dragged go to a console one by one, each when
/// the console has shown its screen again for the one before, or has not for a
/// while; the last one always.
#[test]
fn a_console_gets_one_size_at_a_time() {
    let place: Place = Place::new("terminal_sizes", &["main.rs"]);
    place.programs.shows_consoles_again.store(true, Ordering::Relaxed);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "ready> ", "ready>");
    let sizes = || -> Vec<(u16, u16)> { shell.sizes.lock().unwrap().clone() };
    let frame_at = |program: &mut Program<AppState>, height: f32| {
        let asks_for_more: bool = program.frame(SizeEpx { h: Epx(height), ..WINDOW_SIZE_EPX }, 1.0 / 60.0);
        assert!(asks_for_more || !terminal(program, 0).is_behind_its_pane(), "the window may come to rest with the size it had");
    };
    let lower_by = |lines: u8| WINDOW_SIZE_EPX.h.0 - LETTER.1 * f32::from(lines);
    // How long it takes until the console has the size of a window that is
    // lower by `lines`.
    let takes = |program: &mut Program<AppState>, lines: u8| -> Duration {
        let started: std::time::Instant = std::time::Instant::now();
        frame_at(program, lower_by(lines));
        while terminal(program, 0).is_behind_its_pane() {
            assert!(started.elapsed() < Duration::from_secs(20), "it gets it: {:?}", sizes());
            std::thread::sleep(Duration::from_millis(1));
            frame_at(program, lower_by(lines));
        }
        started.elapsed()
    };
    // It waits for the answer to the one before, and the one between is passed
    // over. Tried again on a PC that is busy: its frames take longer than the
    // wait is.
    assert!((0..20).any(|_| {
        takes(&mut program, 1);
        let (first, count): ((u16, u16), usize) = (*sizes().last().expect("a size"), sizes().len());
        frame_at(&mut program, lower_by(2));
        let has_waited: bool = sizes().len() == count;
        takes(&mut program, 4);
        assert_eq!(sizes().last(), Some(&(first.0, first.1 - 3)), "the last one always");
        has_waited && sizes().len() == count + 1
    }), "{:?}", sizes());
    // An answer ends the wait. Tried again on a PC that is busy.
    assert!((0..20).any(|at| {
        shell.write("\x1b[Hready> ");
        takes(&mut program, 5 + at % 2) < Duration::from_millis(60)
    }));
}

/// A terminal behind another tab keeps its size: its shell hears nothing as the
/// person goes to a file and back.
///
/// Red when it gets the size of a pane with no room. The shell then folds its
/// prompt into two letters a line, and the cursor stood a line under the prompt
/// each time the person came back.
#[test]
fn a_terminal_behind_another_tab_keeps_its_size() {
    let place: Place = Place::new("terminal_behind", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "C:\\games\\Moon Lander> ", "Lander>");
    crate::guests::open_and_keep(&mut program, "main.rs");
    let before: (Vec<(u16, u16)>, String) = (shell.sizes.lock().unwrap().clone(), terminal(&program, 0).text());
    for _ in 0..3 {
        for path in [terminal_path(0).as_str(), "main.rs"] {
            assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.pick_tab(PROJECT.panes, &Pane::File(ItemKey::from(path))))));
            frames(&mut program);
        }
    }
    assert_eq!((shell.sizes.lock().unwrap().clone(), terminal(&program, 0).text()), before);
}

/// Letters that look the same are one text, a rule across the window is one
/// line, and a link's underline ends with its last letter. The cursor is
/// filled while the terminal has the keyboard.
///
/// Red when each letter is a text of its own (a window has ten thousand), or
/// the underline runs on to the window's edge, as Claude Code writes its links.
#[test]
fn letters_are_drawn_in_few_pieces() {
    let place: Place = Place::new("terminal_pieces", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    write(&mut program, &shell, "two words \x1b[31mred one\x1b[0m\r\n──────────\r\n\x1b]8;;https://example.com\x1b\\the guide     \x1b]8;;\x1b\\\r\n日本\r\n> ", ">");
    let drawn = |program: &Program<AppState>| -> Vec<Draw> { terminal_ui(program, 0).page.surface_commands(TERMINAL.grid).to_vec() };
    let ui: &PageUi = terminal_ui(&program, 0);
    let texts: Vec<(String, f32)> = drawn(&program).iter().filter_map(|draw| if let Draw::Text { text, rect, .. } = draw { Some((ui.page.str(*text).to_string(), ((rect.x.0 - PAD) / LETTER.0).round())) } else { None }).collect();
    let named = |texts: &[(&str, f32)]| -> Vec<(String, f32)> { texts.iter().map(|(text, at)| (text.to_string(), *at)).collect() };
    assert_eq!(texts, named(&[("two words", 0.0), ("red one", 10.0), ("the guide", 0.0), ("日", 0.0), ("本", 2.0), (">", 0.0)]));
    let lines: Vec<f32> = drawn(&program).iter().filter_map(|draw| if let Draw::Line { rect, .. } = draw { Some((rect.w.0 / LETTER.0).round()) } else { None }).collect();
    assert_eq!(lines.last(), Some(&9.0), "under \"the guide\": {lines:?}");
    assert!(lines.len() <= 3, "the rule is no more than its two halves: {lines:?}");

    let cursor = |program: &Program<AppState>| drawn(program).iter().filter_map(|draw| if let Draw::Quad { rect, border, .. } = draw { Some((((rect.x.0 - PAD) / LETTER.0).round(), ((rect.y.0 - PAD) / LETTER.1).round(), border.0 > 0.0)) } else { None }).collect::<Vec<_>>();
    assert_eq!(cursor(&program), [(2.0, 4.0, false)]);
    tap(&mut program, &RowKey::List(List::Todos));
    frame(&mut program);
    assert_eq!(cursor(&program), [(2.0, 4.0, true)], "an empty box");
}

/// A terminal with what Claude Code and cargo write, and the question before
/// the window closes over it, for a look by eye:
/// `target/pictures/terminal.png` and `closing.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_terminal_is_drawn() {
    let place: Place = Place::new("terminal_drawn", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let colors: String = (0..16).map(|at| format!("\x1b[38;5;{at}m##\x1b[0m\x1b[48;5;{at}m  \x1b[0m")).collect();
    let boxed: &str = "\x1b[38;5;208m╭─── Claude Code ───────────────╮\r\n│\x1b[0m  ▐▛███▜▌   \x1b[1mWelcome back!\x1b[0m      \x1b[38;5;208m│\r\n│\x1b[0m ▝▜█████▛▘  \x1b[2mopus, high effort\x1b[0m  \x1b[38;5;208m│\r\n│\x1b[0m   ▘▘ ▝▝    \x1b[3m~/moon-lander\x1b[0m      \x1b[38;5;208m│\r\n╰───────────────────────────────╯\x1b[0m\r\n";
    let tables: &str = "┌──┬──┐ ╔══╦══╗ ┏━━┳━━┓  ░▒▓█ ▁▂▃▄▅▆▇█ ⣿⡇⢸⠿ → ✓ ● ⏺ ✻ ❯\r\n│ab│cd│ ║ab║cd║ ┃ab┃cd┃\r\n├──┼──┤ ╠══╬══╣ ┣━━╋━━┫  \x1b[4munderlined\x1b[0m \x1b[9mstruck\x1b[0m \x1b[7minverse\x1b[0m\r\n└──┴──┘ ╚══╩══╝ ┗━━┻━━┛  日本語 wide, é ü ж\r\n";
    let words: String = format!("PS D:\\games\\moon> cargo test\r\n\x1b[32;1m   Compiling\x1b[0m moon v0.1.0\r\n\x1b[31;1merror[E0308]\x1b[0m\x1b[1m: mismatched types\x1b[0m\r\n{colors}\r\n{boxed}{tables}see https://example.com/docs\r\n\x1b[48;5;236m❯ make the boss fire \x1b[0m\r\n> ");
    write(&mut program, &shell, &words, "make the boss");
    let (from, to): (PointEpx, PointEpx) = (letter(&program, 4, 13), letter(&program, 12, 13));
    drag(&mut program, Buttons::PRIMARY, from, to, Mods::NONE);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let draw = |program: &mut Program<AppState>, name: &str| {
        for _ in 0..30 {
            frame(program);
        }
        gpu.draw_program(program).expect("the window is drawn").save_png(&std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
    };
    draw(&mut program, "terminal.png");
    place.programs.at_work.lock().unwrap().push(100);
    assert!(!close_window(&mut program));
    draw(&mut program, "closing.png");
}

/// Ctrl and the wheel make the letters larger in the next frames; the program
/// hears how many fit once, when the wheel rests. The line with the cursor
/// stays in view meanwhile, and a press finds the letter drawn there.
///
/// Red when each step of the zoom is a new size for the program, which draws
/// its whole screen anew for each.
#[test]
fn a_terminal_zooms_and_its_program_hears_it_once() {
    let place: Place = Place::new("terminal_zoom", &["main.rs"]);
    let (mut program, shell) = with_terminal(&place);
    let lines: String = (0..100).map(|line| format!("line {line}\r\n")).collect();
    write(&mut program, &shell, &format!("{lines}last"), "last");
    let sizes = |shell: &ConsoleProgram| shell.sizes.lock().unwrap().clone();
    let before: Vec<(u16, u16)> = sizes(&shell);
    let (columns, rows): (u16, u16) = *before.last().expect("a size");
    let at: PointEpx = letter(&program, 3, 3);
    program.app_mut().set_zoom_wheel_step(turbodot::WheelStep::of_percent(10)).expect("kept");
    for _ in 0..4 {
        assert!(program.wheel(at, 1.0, Mods::CTRL));
        for _ in 0..8 {
            frame(&mut program);
        }
    }
    let zoom: f32 = program.app().settings.zoom.of(zoom_parts::TERMINAL);
    assert!((zoom - 1.1_f32.powi(4)).abs() < 0.001);
    assert_eq!(shell.take_heard(), "", "the wheel is not the program's");
    let mut lowest: Epx = Epx::ZERO;
    let mut largest: Epx = Epx::ZERO;
    let ui: &PageUi = terminal_ui(&program, 0);
    let surface = turbodot::gogo::CommandSurface::find(&ui.page, "grid").expect("the letters' Surface");
    for draw in ui.page.surface_commands(surface.node()) {
        if let Draw::Text { rect, font_size, .. } = draw {
            (lowest, largest) = (lowest.max(rect.bottom()), largest.max(*font_size));
        }
    }
    assert!((largest.0 - 13.0 * zoom).abs() < 0.01, "the letters are larger now: {largest:?}");
    let grid: RectEpx = ui.layout().expect("laid out").rect(TERMINAL.grid);
    if sizes(&shell) == before {
        assert!(lowest <= grid.h && lowest > grid.h - Epx(17.0 * zoom * 2.0), "the last line is in view: {lowest:?} of {:?}", grid.h);
    }
    until(&mut program, |program| !terminal(program, 0).is_behind_its_pane());
    let after: Vec<(u16, u16)> = sizes(&shell);
    assert_eq!(after.len(), before.len() + 1, "once: {after:?}");
    let (fewer, lower): (u16, u16) = after[after.len() - 1];
    assert!((f32::from(columns) / zoom - f32::from(fewer)).abs() <= 2.0 && (f32::from(rows) / zoom - f32::from(lower)).abs() <= 2.0, "{fewer} x {lower} of {columns} x {rows}");
}

/// Where the page is that shows the terminal in the pane with the path
/// `path`, of the project whose tab shows. `None`: no pane has that path,
/// or its pane shows no page.
fn terminal_page_at(program: &mut Program<AppState>, path: &str) -> Option<*const TerminalPage> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    let mut at: Option<*const TerminalPage> = None;
    program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
        host.with_child_page(PROJECT.open_files.at(pane).content, |page: &mut TerminalPage, _| at = Some(std::ptr::from_ref(page)));
    });
    at
}

/// A terminal of one project, let go in its pane's window over the panes of
/// another project, shows there as a guest: with the page that showed it,
/// its program running on, and a tab that names its own project. Its row
/// stays in its own project's tree, where a press shows it in the other
/// project and gives it the keyboard. Its tab closed there ends a shell at
/// rest, as in its own project.
///
/// Red when a person cannot put a terminal beside another project's files:
/// the window let go over them stays a window of its own.
#[test]
fn a_terminal_let_go_over_another_projects_panes_is_a_guest_there() {
    let place: Place = Place::new("terminal_guest", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, shell) = with_terminal(&place);
    let title: String = terminal(&program, 0).title.clone();
    let before: *const TerminalPage = terminal_page_at(&mut program, &terminal_path(0)).expect("the terminal has its page");
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &terminal_path(0), &rover);

    let guest: String = guest_path(&place.folder, &terminal_path(0));
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");
    assert_eq!(terminal_page_at(&mut program, &guest), Some(before), "with the page that showed it in Moon Lander");
    let ui: &PageUi = content(&program);
    let says = |words: &str| (0..ui.page.nodes.len()).map(NodeId::from_index).any(|node| ui.text_of(node) == Some(words) && rect(&program, node).w > Epx::ZERO);
    assert!(says(&title) && says("Moon Lander"), "its tab names it and its project");
    write(&mut program, &shell, "built in 3 s", "built");

    // Its row is in Moon Lander's tree. A press there shows it in Rover.
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "no pane of it in Moon Lander");
    assert_eq!(of_terminals(&program).len(), 1, "its row stays");
    tap(&mut program, &RowKey::Terminal(0));
    until(&mut program, |program| program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.folder() == rover));
    assert_eq!(content(&program).picked_tab(PROJECT.panes), Some(Pane::File(ItemKey::Str(guest.clone()))));
    shell.take_heard();
    program.key(Key::Char('x'), Mods::NONE);
    assert_eq!(shell.take_heard(), "x", "it has the keyboard");

    close_last_tab(&mut program);
    assert!(!shell.is_running(), "a shell at rest ends with its tab");
    show_project(&mut program, &place.folder);
    until(&mut program, |program| of_terminals(program).is_empty() && program.app().terminals.is_empty());
}

/// The tab of the project a guest terminal shows in is closed: the terminal
/// has its pane in its own project again, its program running on. Its own
/// project's tab is closed: the guest closes with it, and a shell at rest
/// ends.
///
/// Red when a terminal that was put into another project's panes is lost
/// with that project's tab, or stays there after its own project is closed.
#[test]
fn a_guest_terminal_goes_home_and_closes_with_its_own_project() {
    let place: Place = Place::new("terminal_guest_closed", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, shell) = with_terminal(&place);
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &terminal_path(0), &rover);

    close_project(&mut program, "Rover");
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), [terminal_path(0)], "home again");
    assert!(shell.is_running());
    tap(&mut program, &RowKey::Terminal(0));
    until(&mut program, |program| shown_terminal(program) == Some(0));
    frames(&mut program);
    assert!(terminal_page_at(&mut program, &terminal_path(0)).is_some(), "with a page");
    write(&mut program, &shell, "built in 3 s", "built");

    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &terminal_path(0), &rover);
    assert_eq!(page(&program).open_files().len(), 1, "a guest in Rover");
    close_project(&mut program, "Moon Lander");
    assert_eq!(page(&program).folder(), rover);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "closed with Moon Lander");
    assert!(!shell.is_running(), "a shell at rest ends with its project");
    until(&mut program, |program| program.app().terminals.is_empty());
}

/// A press on the row of a terminal whose pane is in a window of its own
/// brings that window to the front: in its own project, and where it is a
/// guest in another project, whose tab is then not picked.
///
/// Red when such a press shows nothing, the window lying behind others, or
/// when it takes the person to the other project's tab though the terminal
/// is in a window that shows with every tab.
#[test]
fn a_press_on_a_row_brings_the_window_of_its_pane_to_the_front() {
    let place: Place = Place::new("terminal_front", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, _shell) = with_terminal(&place);
    // The pane with the path `path`, of the project whose tab shows, goes
    // into a window of its own.
    let into_window = |program: &mut Program<AppState>, path: &str| -> WindowId {
        while program.take_windows_ask().is_some() {}
        assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
            let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("the pane");
            assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(400.0, 300.0)).is_some());
        }));
        frames(program);
        let Some(WindowsAsk::OpenPaneWindow { id, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
        id
    };
    let asks = |program: &mut Program<AppState>| -> Vec<WindowsAsk> { std::iter::from_fn(|| program.take_windows_ask()).collect() };

    // A guest in Rover, in a window of its own there.
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &terminal_path(0), &rover);
    let window: WindowId = into_window(&mut program, &guest_path(&place.folder, &terminal_path(0)));
    show_project(&mut program, &place.folder);
    frames(&mut program);
    asks(&mut program);
    tap(&mut program, &RowKey::Terminal(0));
    frames(&mut program);
    assert_eq!(asks(&mut program), [WindowsAsk::BringToFront { id: window }]);
    assert_eq!(page(&program).folder(), place.folder, "Moon Lander's tab stays picked");

    // At home, in a window of its own.
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
    frames(&mut program);
    let window: WindowId = into_window(&mut program, &terminal_path(1));
    asks(&mut program);
    tap(&mut program, &RowKey::Terminal(1));
    frames(&mut program);
    assert_eq!(asks(&mut program), [WindowsAsk::BringToFront { id: window }]);
}

/// The pane "Project" in a window of its own goes on showing its project
/// while another project's tab is picked: a file that comes is listed, and
/// a terminal whose program ended leaves its list.
///
/// Red when that window shows the project as it was when its tab was left:
/// a new file has no row, and a terminal that is gone keeps its row.
#[test]
fn the_project_pane_in_its_own_window_follows_its_project_behind_another_tab() {
    let place: Place = Place::new("tree_behind", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let (mut program, shell) = with_terminal(&place);
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, SizeEpx::new(320.0, 480.0)).is_some())));
    frames(&mut program);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::OpenPaneWindow { .. })), "the pane has its window");
    show_project(&mut program, &rover);
    frames(&mut program);

    // The keys of Moon Lander's rows, its page behind Rover's.
    let lander: PathBuf = place.folder.clone();
    let rows = |program: &mut Program<AppState>| -> Vec<RowKey> {
        let mut rows: Vec<RowKey> = Vec::new();
        program.with_page(|_: &mut ShellPage, host| {
            host.with_every_page(|page: &mut ProjectPage, _| {
                if page.folder() == lander {
                    rows = page.side_rows().iter().map(|row| row.key.clone()).collect();
                }
            });
        });
        rows
    };
    assert!(rows(&mut program).contains(&RowKey::Terminal(0)) && !rows(&mut program).contains(&RowKey::File("later.rs".to_string())));
    std::fs::write(place.folder.join("later.rs"), "text").expect("the file can be written");
    program.files_changed(&[place.folder.join("later.rs")]);
    shell.end("");
    let started: std::time::Instant = std::time::Instant::now();
    loop {
        frame(&mut program);
        let now: Vec<RowKey> = rows(&mut program);
        if now.contains(&RowKey::File("later.rs".to_string())) && !now.contains(&RowKey::Terminal(0)) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "the pane's window follows the project: {now:?}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The PC's own shell runs what "Run" over a block of commands types: one
/// command after another until one fails, a loop as it is written, and nothing
/// of a line the person began before.
///
/// Red when a shell of this system reads the typed line in another way than
/// `run_code` takes it to.
#[test]
fn the_shell_of_this_pc_runs_a_block_of_commands() {
    let folder: std::path::PathBuf = std::env::temp_dir().join(format!("storvald_run_code_it's_{}", std::process::id()));
    std::fs::create_dir_all(folder.join("inner")).expect("the folder can be made");
    let start: ProgramStart = shell_in(&folder);
    let shell: Shell = Shell::of(&start.program);
    let programs: Arc<dyn Programs> = Arc::new(OsPrograms::default());
    let terminal: Arc<Terminal> = Terminal::new(folder.clone(), OpenTerminal::default(), Begin::with(start));
    terminal.fit(&programs, &Waker::for_test(|| {}), SizeEpx::new(1600.0, 800.0), PxPerEpx(1.0), 1.0);
    let count = |line: &str| terminal.text().lines().filter(|shown| shown.trim() == line).count();
    let wait = |line: &str| {
        let started: std::time::Instant = std::time::Instant::now();
        while count(line) == 0 {
            assert!(started.elapsed() < Duration::from_secs(60), "no {line} in:\n{}", terminal.text());
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let run = |block: &str, back_to: Option<&std::path::Path>| terminal.type_commands(&what_to_type(block, shell, back_to).expect("there are commands"), shell, false);
    // Typed before it runs: its first words.
    run("echo is-there # not this", None);
    wait("is-there");
    "echo begun-and-".chars().for_each(|letter| terminal.key(Key::Char(letter), Mods::NONE));
    run("echo first\necho \\\n  second\ncd missing\necho never", None);
    wait("second");
    let (words, all): (&str, &str) = if shell == Shell::Unix { ("for name in a b; do\n  echo got-$name\ndone", "echo in-${PWD##*/}") } else { ("foreach ($name in 'a', 'b') {\n  echo got-$name\n}", "echo \"in-$(Split-Path -Leaf $PWD)\"") };
    run("cd inner", None);
    run(words, None);
    wait("got-b");
    run(all, Some(&folder));
    wait(&format!("in-{}", folder.file_name().expect("a name").to_string_lossy()));
    assert_eq!(["is-there", "first", "second", "never", "got-a", "got-b"].map(count), [1, 1, 1, 0, 1, 1], "{}", terminal.text());
    terminal.close();
    let _ = std::fs::remove_dir_all(&folder);
}
