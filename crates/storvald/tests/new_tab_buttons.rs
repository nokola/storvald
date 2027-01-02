//! The buttons for a new chat and a new terminal at the right end of the tabs of
//! the group in use, in a project's page.

use crate::guests::{open_and_keep, pane_of, two_projects};
use crate::place;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use place::*;
use storvald::AppState;
use storvald::chat_page::ChatPage;
use storvald::project_page::ProjectPage;
use storvald::sessions::chat_path;
use storvald::shell_page::ShellPage;
use storvald::terminal::terminal_path;
use turbodot::Program;
use turbodot::gogo::{Key, Mods, NodeId, PointEpx, Side};
use turbodot::prelude::{Epx, ItemKey, PageUi, RectEpx, SizeEpx};

/// Names of the two buttons in `ui/project_page.gogo`.
const NEW_CHAT: &str = "newChat";
const NEW_TERMINAL: &str = "newTerminal";

/// Where the button `name` shows in the project's page `ui`, once for each
/// strip that shows it.
fn buttons(ui: &PageUi, name: &str) -> Vec<RectEpx> {
    let layout = ui.layout().expect("laid out");
    let is_it = |node: &NodeId| ui.page.str(ui.page.nodes[node.index()].name).ends_with(name);
    (0..ui.page.nodes.len()).map(NodeId::from_index).filter(is_it).map(|node| layout.rect(node)).filter(|rect| rect.w > Epx::ZERO && rect.h > Epx::ZERO).collect()
}

/// Presses the button `name` of the project whose tab shows. Red when it does
/// not show, or shows twice.
#[track_caller]
fn press(program: &mut Program<AppState>, name: &str) {
    let [at] = buttons(content(program), name)[..] else { panic!("one `{name}` shows: {:?}", buttons(content(program), name)) };
    tap_at(program, at.center());
    frames(program);
}

/// Presses `pane` near its foot, as a person does who works in it: under the
/// tree's rows, where a press opens nothing.
fn press_in(program: &mut Program<AppState>, pane: NodeId) {
    let at: RectEpx = rect(program, pane);
    tap_at(program, PointEpx { x: at.center().x, y: at.bottom() - Epx(20.0) });
    frames(program);
}

/// Where the tab of `pane` is.
fn tab_of(program: &Program<AppState>, pane: NodeId) -> RectEpx {
    let ui: &PageUi = content(program);
    let strip: NodeId = ui.strip_of_pane(pane).expect("its tab shows");
    let tabs: Vec<NodeId> = ui.runtime.tab_rows(&ui.page, strip);
    rect(program, tabs.into_iter().find(|tab| ui.page.nodes[tab.index()].parent == pane).expect("a tab of its own"))
}

/// The paths of the panes whose tabs are in one strip with the tab of `pane`,
/// from the left. The tree's pane has none.
fn tabs_beside(program: &Program<AppState>, pane: NodeId) -> Vec<String> {
    let ui: &PageUi = content(program);
    let strip: NodeId = ui.strip_of_pane(pane).expect("its tab shows");
    let mut tabs: Vec<(f32, String)> = Vec::new();
    for path in page(program).open_files() {
        let other: NodeId = pane_of(program, path);
        if ui.strip_of_pane(other) == Some(strip) {
            tabs.push((tab_of(program, other).x.0, path.clone()));
        }
    }
    tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
    tabs.into_iter().map(|(_, path)| path).collect()
}

/// Puts the pane at `path` at the right of the one at `beside`.
fn put_beside(program: &mut Program<AppState>, path: &str, beside: &str) {
    let (pane, beside): (NodeId, NodeId) = (pane_of(program, path), pane_of(program, beside));
    assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_beside(pane, beside, Side::Right))));
    frames(program);
}

/// The one chat among the open files. Red with none or two.
#[track_caller]
fn the_chat(place: &Place, program: &Program<AppState>) -> String {
    let [session] = &place.sessions()[..] else { panic!("one session: {:?}", place.sessions()) };
    let path: String = chat_path(session);
    assert_eq!(page(program).open_files().iter().filter(|open| **open == path).count(), 1);
    path
}

/// A chat and a terminal open by a press on the buttons at the right end of the
/// tabs, in the group they are in: a group of files, and the tree's own. One
/// group shows the buttons, the one in use. A file that was looked at keeps its
/// tab.
///
/// Red when a button opens its tab in another group than its own, when two
/// groups show buttons, or when a new terminal takes the looked-at file's place.
#[test]
fn a_new_chat_and_a_new_terminal_open_in_the_group_of_their_button() {
    let place: Place = Place::new("new_tab_buttons", &["a.txt", "b.txt", "c.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    // Nothing is open yet: the tree's group is in use.
    let at_the_end = |program: &Program<AppState>, pane: NodeId| {
        let ([chat], [terminal]) = (&buttons(content(program), NEW_CHAT)[..], &buttons(content(program), NEW_TERMINAL)[..]) else { panic!("one of each shows") };
        let (tab, strip): (RectEpx, RectEpx) = (tab_of(program, pane), rect(program, content(program).strip_of_pane(pane).expect("its strip")));
        assert!(chat.x >= tab.right() && terminal.x >= chat.right() && terminal.right() == strip.right() - Epx(4.0), "{tab:?} {chat:?} {terminal:?} {strip:?}");
        assert!(chat.y >= strip.y && chat.bottom() <= strip.bottom(), "in the strip: {strip:?} {chat:?}");
    };
    at_the_end(&program, PROJECT.side_pane);

    open_and_keep(&mut program, "a.txt");
    open_and_keep(&mut program, "b.txt");
    put_beside(&mut program, "b.txt", "a.txt");
    let a: NodeId = pane_of(&program, "a.txt");
    press_in(&mut program, a);
    at_the_end(&program, a);
    // `c.txt` is only looked at, in the group of `a.txt`.
    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.open_link(host, "c.txt".to_string())));
    frames(&mut program);
    assert_eq!(tabs_beside(&program, a), ["a.txt", "c.txt"]);

    press(&mut program, NEW_TERMINAL);
    let first: String = terminal_path(0);
    assert_eq!(tabs_beside(&program, a), ["a.txt", "c.txt", &first]);
    assert_eq!(shown_terminal(&program), Some(0), "the new tab is picked");
    at_the_end(&program, pane_of(&program, &first));

    // The same in the group of `b.txt`.
    let b: NodeId = pane_of(&program, "b.txt");
    press_in(&mut program, b);
    at_the_end(&program, b);
    press(&mut program, NEW_CHAT);
    let chat: String = the_chat(&place, &program);
    assert_eq!(tabs_beside(&program, b), ["b.txt", &chat]);
    at_the_end(&program, pane_of(&program, &chat));

    // And in the tree's.
    press_in(&mut program, PROJECT.side_pane);
    at_the_end(&program, PROJECT.side_pane);
    press(&mut program, NEW_TERMINAL);
    assert_eq!(tabs_beside(&program, PROJECT.side_pane), [terminal_path(1)]);
}

/// A press on the button for a chat, with a chat open in which nobody wrote:
/// that chat moves into the button's group. Once a message is begun in it, the
/// press makes another.
///
/// Red when each press leaves one more empty chat in the project.
#[test]
fn a_chat_nobody_wrote_in_moves_to_the_buttons_group() {
    let place: Place = Place::new("new_tab_unused", &["a.txt", "b.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "a.txt");
    open_and_keep(&mut program, "b.txt");
    put_beside(&mut program, "b.txt", "a.txt");
    let (a, b): (NodeId, NodeId) = (pane_of(&program, "a.txt"), pane_of(&program, "b.txt"));
    press_in(&mut program, a);
    press(&mut program, NEW_CHAT);
    let chat: String = the_chat(&place, &program);
    assert_eq!(tabs_beside(&program, a), ["a.txt", &chat]);
    // Until what was said in it is read, on a thread, nobody knows that it is
    // nothing.
    let of_chat: NodeId = PROJECT.open_files.at(pane_of(&program, &chat)).content;
    let started: Instant = Instant::now();
    let is_reading = |program: &mut Program<AppState>| -> bool {
        let mut is_reading: bool = true;
        program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| _ = host.with_child_page(of_chat, |chat: &mut ChatPage, _| is_reading = chat.is_reading()));
        is_reading
    };
    while is_reading(&mut program) {
        assert!(started.elapsed() < Duration::from_secs(20), "the read ends");
        std::thread::sleep(Duration::from_millis(1));
        frame(&mut program);
    }

    press_in(&mut program, b);
    press(&mut program, NEW_CHAT);
    assert_eq!(the_chat(&place, &program), chat, "no second one");
    assert_eq!((tabs_beside(&program, a), tabs_beside(&program, b)), (vec!["a.txt".to_string()], vec!["b.txt".to_string(), chat.clone()]));

    // The new chat has the keyboard: a message is begun.
    program.key(Key::Char('L'), Mods::NONE);
    frames(&mut program);
    press(&mut program, NEW_CHAT);
    assert_eq!(place.sessions().len(), 2);
    assert_eq!(tabs_beside(&program, b).len(), 3);
}

/// With two projects side by side, the one in use shows the buttons, and the
/// other none. The strip of the projects' own tabs has none at all.
///
/// Red when a press on a button could open its tab in the project that the
/// person is not in.
#[test]
fn only_the_project_in_use_shows_the_buttons() {
    let (place, rover, mut program) = two_projects("new_tab_projects", &[("a.txt", "a")]);
    let pane_of_project = |program: &Program<AppState>, folder: &Path| program.ui().row_for_key(SHELL.top, &ItemKey::Str(folder.display().to_string())).expect("the project has a tab");
    let (moon, other): (NodeId, NodeId) = (pane_of_project(&program, &place.folder), pane_of_project(&program, &rover));
    assert!(program.with_page(|_: &mut ShellPage, host| assert!(host.ui.move_pane_beside(other, moon, Side::Right))));
    frames(&mut program);
    let shown = |program: &Program<AppState>| -> Vec<(PathBuf, usize)> {
        let boxes = [moon, other].map(|pane| SHELL.projects.at(pane).content);
        boxes.iter().map(|content| (program.child_page::<ProjectPage>(*content).expect("its page").folder().to_path_buf(), buttons(program.child_page_ui(*content).expect("its page"), NEW_CHAT).len())).collect()
    };
    for (project, in_use) in [(&place.folder, moon), (&rover, other)] {
        let at: RectEpx = program.ui().layout().expect("laid out").rect(in_use);
        tap_at(&mut program, at.center());
        frames(&mut program);
        let expected: Vec<(PathBuf, usize)> = [&place.folder, &rover].map(|folder| (folder.clone(), usize::from(folder == project))).to_vec();
        assert_eq!(shown(&program), expected);
    }
    assert_eq!(buttons(program.ui(), NEW_CHAT), [], "none beside the projects' tabs");
}

/// The buttons are in the strip of a window of its own too, and open their tab
/// there. The tree's window, as narrow as its pane, has room for its whole tab
/// beside them.
///
/// Red when the buttons take the room of the tab "Project", which then shows
/// without its start.
#[test]
fn a_window_of_panes_has_the_buttons() {
    let place: Place = Place::new("new_tab_window", &["a.txt", "b.txt"]);
    let mut program: Program<AppState> = place.start_and_look();
    open_and_keep(&mut program, "a.txt");
    open_and_keep(&mut program, "b.txt");
    let b: NodeId = pane_of(&program, "b.txt");
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(b, SizeEpx::new(600.0, 400.0)).is_some())));
    frames(&mut program);
    assert_eq!(tabs_beside(&program, b), ["b.txt"]);
    press_in(&mut program, b);
    press(&mut program, NEW_TERMINAL);
    assert_eq!(tabs_beside(&program, b), ["b.txt".to_string(), terminal_path(0)]);

    let as_a_pane: RectEpx = rect(&program, PROJECT.side_pane);
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, SizeEpx::new(as_a_pane.w.0, 480.0)).is_some())));
    frames(&mut program);
    // On the project's name: a row under it would open something.
    let pane: RectEpx = rect(&program, PROJECT.side_pane);
    tap_at(&mut program, PointEpx { x: pane.x + Epx(40.0), y: pane.y + Epx(20.0) });
    frames(&mut program);
    let strip: RectEpx = rect(&program, content(&program).strip_of_pane(PROJECT.side_pane).expect("its strip"));
    let (tab, terminal): (RectEpx, Vec<RectEpx>) = (tab_of(&program, PROJECT.side_pane), buttons(content(&program), NEW_TERMINAL));
    assert!(as_a_pane.w == Epx(300.0) && tab.x == strip.x + Epx(10.0), "the tab is whole: {tab:?} in {strip:?}");
    assert!(terminal.len() == 1 && terminal[0].x > tab.right() && terminal[0].right() <= strip.right(), "{terminal:?}");
}
