//! The screen reader of a window: what `access` reads of the program, told to
//! Windows and macOS through AccessKit, and what the reader asks, handed back.
//!
//! Costs a compare a frame until somebody asks Windows or macOS what the
//! window holds. From then on, a page laid out again is read again, at most
//! once in `TELL_GAP`, and only its nodes that changed are told.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use accesskit::{Action, ActionData, TextPosition, TextSelection, ActionHandler, ActionRequest, ActivationHandler, Affine, DeactivationHandler, Live, Node, NodeId as KitId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use gogo_ui::access::{AccessAsk, AccessCaret, AccessLine, AccessNode, AccessPoint, AccessRole, AccessValue, ReadAt, read_page};
use gogo_ui::{LinkId, NO_NODE, NodeId, RectEpx};
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use crate::access::PageToRead;
use crate::app::App;
use crate::hooks::Waker;
use crate::page::PageKind;
use crate::pages::{PageId, PageUi};
use crate::panic::catch_panic;
use crate::program::Program;

/// The least time between two updates.
///
/// Needed so a page that moves for a second is not read sixty times: a reader
/// says a few words in that second.
const TELL_GAP: Duration = Duration::from_millis(50);

/// The window's own node. Every page is in it.
///
/// No page's node has it: `Runtime`s count from 1 (`page_root`).
const WINDOW: KitId = KitId(0);

/// The node of what is announced (`WindowReader::announce`), each time the
/// other one: a node that comes is said, one with the words it had is not.
const ANNOUNCED: [KitId; 2] = [KitId(1), KitId(2)];

/// What Windows or macOS asked for, from whichever thread it asks on.
struct Asked {
    /// Somebody asked what the window holds, and was told nothing yet.
    is_new: AtomicBool,
    is_on: AtomicBool,
    asks: Mutex<Vec<ActionRequest>>,
    waker: Waker,
}

/// Asks arrive inside the window's procedure, while the loop may hold the
/// program: they are noted here, and the next frame answers.
struct NotesAsks(Arc<Asked>);

impl ActivationHandler for NotesAsks {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.is_new.store(true, Ordering::Release);
        self.0.is_on.store(true, Ordering::Release);
        self.0.waker.wake();
        None
    }
}

impl ActionHandler for NotesAsks {
    fn do_action(&mut self, request: ActionRequest) {
        self.0.asks.lock().unwrap_or_else(PoisonError::into_inner).push(request);
        self.0.waker.wake();
    }
}

impl DeactivationHandler for NotesAsks {
    fn deactivate_accessibility(&mut self) {
        self.0.is_on.store(false, Ordering::Release);
    }
}

/// The screen reader's side of a window.
pub(crate) struct WindowReader {
    /// `None` once AccessKit refused what it was told (`tell`).
    adapter: Option<accesskit_winit::Adapter>,
    asked: Arc<Asked>,
    told: Told,
    told_at: Option<Instant>,
}

impl WindowReader {
    /// Loads the part of Windows a reader asks through, on a thread of its
    /// own.
    ///
    /// Needed because `new` waits for it, and the window for `new`: 3 ms of
    /// each start.
    pub(crate) fn warm_up() {
        #[cfg(target_os = "windows")]
        let _ = std::thread::Builder::new().name("turbodot-reader".to_string()).spawn(|| {
            use windows_sys::Win32::UI::Accessibility::{AutomationIdentifierType_Property, ControlType_Property_GUID, UiaLookupId};
            // The first call loads it, whatever it asks. AccessKit's own is
            // the same.
            // SAFETY: reads the id it is handed, and keeps nothing.
            unsafe { UiaLookupId(AutomationIdentifierType_Property, &ControlType_Property_GUID) };
        });
    }

    /// `None` for a window that shows already: AccessKit takes none.
    ///
    /// WARNING: before `window_color::fill`. That puts a window procedure of
    /// its own over the one it finds, and later puts the one it found back:
    /// AccessKit's, made in between, would be gone.
    pub(crate) fn new(event_loop: &ActiveEventLoop, window: &Window, waker: Waker) -> Option<WindowReader> {
        if window.is_visible() == Some(true) {
            log::warn!("TURBODOT_ACCESS off: the window shows already");
            return None;
        }
        let asked: Arc<Asked> = Arc::new(Asked { is_new: AtomicBool::new(false), is_on: AtomicBool::new(false), asks: Mutex::default(), waker });
        let adapter = accesskit_winit::Adapter::with_direct_handlers(event_loop, window, NotesAsks(asked.clone()), NotesAsks(asked.clone()), NotesAsks(asked.clone()));
        Some(WindowReader { adapter: Some(adapter), asked, told: Told::default(), told_at: None })
    }

    /// Every event of the window goes through here first: macOS hears from it
    /// that the window has the keyboard.
    pub(crate) fn window_event(&mut self, window: &Window, event: &WindowEvent) {
        if let Some(adapter) = &mut self.adapter {
            adapter.process_event(window, event);
        }
    }

    /// What the reader asked since the last call, each with its page and node.
    /// One that names a node that is gone is left out.
    pub(crate) fn take_asks<A: App>(&mut self, program: &Program<A>) -> Vec<(PageId, NodeId, AccessAsk)> {
        if !self.asked.is_on.load(Ordering::Acquire) {
            return Vec::new();
        }
        let requests: Vec<ActionRequest> = std::mem::take(&mut *self.asked.asks.lock().unwrap_or_else(PoisonError::into_inner));
        requests.into_iter().filter_map(|request| {
            let (id, node) = self.told.node_of(program, request.target_node)?;
            let ask: AccessAsk = ask_of(&request, &node)?;
            Some((id, node.node, ask))
        }).collect()
    }

    /// Has the reader say `words` at the next `tell`.
    ///
    /// Returns whether a reader is on.
    pub(crate) fn announce(&mut self, words: String) -> bool {
        let is_on: bool = self.asked.is_on.load(Ordering::Acquire);
        if is_on && !words.trim().is_empty() {
            self.told.to_announce.push(words);
        }
        is_on
    }

    /// Tells the reader what changed since the last call.
    ///
    /// Returns whether something is left to tell, for want of time since the
    /// last: call again in a later frame.
    pub(crate) fn tell<A: App>(&mut self, program: &Program<A>, title: &str) -> bool {
        if !self.asked.is_on.load(Ordering::Acquire) {
            return false;
        }
        if self.asked.is_new.swap(false, Ordering::AcqRel) {
            log::info!("TURBODOT_ACCESS asked");
            (self.told, self.told_at) = (Told::default(), None);
        }
        let Some(behind) = self.told.behind(program, title) else { return false };
        if behind == Behind::Pages && self.told_at.is_some_and(|at| at.elapsed() < TELL_GAP) {
            return true;
        }
        if let Some(update) = self.told.update(program, title) && let Some(adapter) = &mut self.adapter {
            // AccessKit panics at a tree with a hole in it. The tests keep it
            // whole; a person who does not even use a reader must not lose
            // their work to one they missed.
            if catch_panic(|| adapter.update_if_active(|| update)).is_err() {
                log::error!("TURBODOT_ACCESS off: AccessKit refused an update");
                self.adapter = None;
                self.asked.is_on.store(false, Ordering::Release);
            }
            self.told_at = Some(Instant::now());
        }
        false
    }
}

impl<A: App> Program<A> {
    /// Whether page `id` is a dialog: it takes every touch, and lets a page
    /// under it show.
    fn is_dialog(&self, id: PageId) -> bool {
        let page: &PageUi = self.stack.get(id);
        let is_over_another = || self.stack.order.first() != Some(&id);
        page.is_modal && self.parent_of[id.index()].is_none() && !self.window.layers.contains(&id) && is_over_another() && self.objects[id.index()].as_ref().is_some_and(|object| object.kind(page) == PageKind::Overlay)
    }

    /// Where a reader is (`gogo_ui::Input::read_at`), and on which page.
    fn read_at(&self) -> Option<(PageId, ReadAt)> {
        let id: PageId = self.page_with_menu().or_else(|| self.stack.focused())?;
        let page: &PageUi = self.stack.get(id);
        page.input.read_at(&page.runtime).map(|at| (id, at))
    }
}

/// What is not told yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Behind {
    Pages,
    /// Where the keyboard is: told at once, or a reader says each control late.
    Focus,
}

/// What the reader was told last.
#[derive(Default)]
struct Told {
    window: Option<Node>,
    pages: Vec<ToldPage>,
    /// `None`: nothing told yet.
    focus: Option<(PageId, ReadAt)>,
    /// What the pages had announced since the last update, and the node of what
    /// they had before.
    to_announce: Vec<String>,
    announced: Option<KitId>,
}

struct ToldPage {
    page: PageToRead,
    seen: Seen,
    /// Each node's box, by its id: a List's row goes from box to box.
    ids: HashMap<NodeId, KitId>,
    /// The links in its texts, each by the text it is in.
    links: HashMap<(NodeId, LinkId), KitId>,
    nodes: HashMap<KitId, Node>,
}

/// What a page looked like when it was read. The same again: it reads the same.
#[derive(Clone, PartialEq)]
struct Seen {
    /// Which `Runtime` the page runs on: a page freed leaves its `PageId` to
    /// the next.
    runtime: u64,
    layouts: u32,
    place: Affine,
    /// The boxes other pages are in, each with that page's root.
    boxes: Vec<(NodeId, KitId)>,
}

impl Seen {
    fn of<A: App>(program: &Program<A>, page: &PageToRead, pages: &[PageToRead]) -> Seen {
        let page_ui: &PageUi = program.stack.get(page.id);
        let boxes: Vec<(NodeId, KitId)> = pages.iter().filter_map(|child| child.parent.filter(|(parent, _)| *parent == page.id).map(|(_, node)| (node, page_root(program.stack.get(child.id))))).collect();
        // Told against the page it is in, whose own place it is drawn at too.
        let around: Affine = page.parent.map_or(Affine::IDENTITY, |(parent, _)| place_of(program.stack.get(parent)));
        Seen { runtime: runtime_of(page_ui), layouts: page_ui.layouts, place: around.inverse() * place_of(page_ui), boxes }
    }
}

/// The start of the block of numbers a page's `Runtime` counts from: no other
/// has it, for as long as the program runs.
fn runtime_of(page: &PageUi) -> u64 {
    page.runtime.resolve_changes().serial >> 32 << 32
}

fn page_root(page: &PageUi) -> KitId {
    KitId(runtime_of(page))
}

/// The id of `node`, one of `page`'s: like no other page's.
fn kit_id(page: &PageUi, node: &AccessNode) -> KitId {
    match node.parent {
        None => page_root(page),
        // An odd number times the page's: two pages from the same file have
        // the same ids of their own.
        Some(_) => KitId(node.id.0 ^ runtime_of(page).wrapping_mul(0x9e37_79b9_7f4a_7c15)),
    }
}

/// The ids of `nodes`, all of `page`, no two alike.
///
/// Needed apart from `kit_id`: two nodes with one id are a wrong tree, and
/// that stops AccessKit. The second is told as a thing of its own.
fn kit_ids(page: &PageUi, nodes: &[AccessNode]) -> Vec<KitId> {
    let mut taken: HashSet<KitId> = HashSet::with_capacity(nodes.len());
    nodes.iter().enumerate().map(|(at, node)| {
        let id: KitId = kit_id(page, node);
        let own = if taken.insert(id) { id } else { KitId(id.0.wrapping_add(at as u64)) };
        taken.insert(own);
        own
    }).collect()
}

/// Where the window shows `page` against where it is laid out, in epx.
fn place_of(page: &PageUi) -> Affine {
    let mut place: Affine = Affine::IDENTITY;
    if let Some(fit) = page.fit {
        let scale: f64 = f64::from(fit.scale);
        // `PageFit::to_window`.
        let to = |origin: f32, offset: f32| f64::from(origin) * (1.0 - scale) + f64::from(offset);
        place = Affine::new([scale, 0.0, 0.0, scale, to(fit.origin.x.0, fit.offset.x.0), to(fit.origin.y.0, fit.offset.y.0)]);
    }
    if let Some(pose) = page.pose {
        place = Affine::translate((f64::from(pose.offset_x.0), f64::from(pose.offset_y.0))) * place;
    }
    place
}

impl Told {
    /// What of `program` was not told; `None`: all was.
    fn behind<A: App>(&self, program: &Program<A>, title: &str) -> Option<Behind> {
        if self.focus != program.read_at() || self.window.is_none() {
            return Some(Behind::Focus);
        }
        if !self.to_announce.is_empty() {
            return Some(Behind::Pages);
        }
        let pages: Vec<PageToRead> = program.pages_to_read();
        let is_told = pages.len() == self.pages.len() && pages.iter().zip(&self.pages).all(|(page, told)| *page == told.page && Seen::of(program, page, &pages) == told.seen);
        (!is_told || self.window != Some(self.window_node(program, title))).then_some(Behind::Pages)
    }

    /// Reads what changed, and keeps it as told. `None`: nothing did.
    fn update<A: App>(&mut self, program: &Program<A>, title: &str) -> Option<TreeUpdate> {
        let pages: Vec<PageToRead> = program.pages_to_read();
        let mut changed: Vec<(KitId, Node)> = Vec::new();
        let mut before: Vec<ToldPage> = std::mem::take(&mut self.pages);
        for page in &pages {
            // The box it is in is not read (it does not show): nor is it.
            if page.parent.is_some_and(|(parent, node)| !self.pages.iter().any(|told| told.page.id == parent && told.ids.contains_key(&node))) {
                continue;
            }
            let seen: Seen = Seen::of(program, page, &pages);
            let last: Option<ToldPage> = before.iter().position(|told| told.page == *page && told.seen.runtime == seen.runtime).map(|at| before.swap_remove(at));
            self.pages.push(match last {
                Some(last) if last.seen == seen => last,
                last => ToldPage::read(program, *page, seen, last, &mut changed),
            });
        }
        if !self.to_announce.is_empty() {
            let id: KitId = ANNOUNCED[usize::from(self.announced == Some(ANNOUNCED[0]))];
            let mut announced: Node = Node::new(Role::Label);
            announced.set_value(std::mem::take(&mut self.to_announce).join("\n"));
            announced.set_live(Live::Polite);
            self.announced = Some(id);
            changed.push((id, announced));
        }
        let is_first: bool = self.window.is_none();
        let window: Node = self.window_node(program, title);
        if self.window.as_ref() != Some(&window) {
            self.window = Some(window.clone());
            changed.push((WINDOW, window));
        }
        let focus: Option<(PageId, ReadAt)> = program.read_at();
        if changed.is_empty() && focus == self.focus {
            return None;
        }
        self.focus = focus;
        Some(TreeUpdate { nodes: changed, tree: is_first.then(|| TreeInfo { toolkit_name: Some("TurboDot".to_string()), ..TreeInfo::new(WINDOW) }), tree_id: TreeId::ROOT, focus: self.focus_id(program) })
    }

    fn window_node<A: App>(&self, program: &Program<A>, title: &str) -> Node {
        let mut window: Node = Node::new(Role::Window);
        window.set_label(title);
        window.set_transform(Affine::scale(f64::from(program.px_per_epx().0)));
        let size = program.size();
        window.set_bounds(Rect::new(0.0, 0.0, f64::from(size.w.0), f64::from(size.h.0)));
        if let Some(language) = program.shown_language() {
            window.set_language(language);
        }
        window.set_children(self.pages.iter().filter(|told| told.page.parent.is_none()).map(|told| page_root(program.stack.get(told.page.id))).chain(self.announced).collect::<Vec<KitId>>());
        window
    }

    /// The node told of where the keyboard is, or the nearest one it is in:
    /// AccessKit stops the program at a focus it was not told of.
    fn focus_id<A: App>(&self, program: &Program<A>) -> KitId {
        let Some((id, ReadAt { mut node, link })) = self.focus else { return WINDOW };
        let Some(told) = self.pages.iter().find(|told| told.page.id == id) else { return WINDOW };
        if let Some(id) = link.and_then(|link| told.links.get(&(node, link))) {
            return *id;
        }
        let page: &PageUi = program.stack.get(id);
        while node != NO_NODE {
            if let Some(id) = told.ids.get(&node) {
                return *id;
            }
            node = page.runtime.resolved().placed_parent(&page.page, node);
        }
        page_root(page)
    }

    /// The page and the node told as `id`, as they are now: the page may have
    /// been laid out since.
    fn node_of<A: App>(&self, program: &Program<A>, id: KitId) -> Option<(PageId, AccessNode)> {
        let told: &ToldPage = self.pages.iter().find(|told| told.nodes.contains_key(&id))?;
        let page_id: PageId = told.page.id;
        if !program.stack.contains(page_id) || runtime_of(program.stack.get(page_id)) != told.seen.runtime {
            return None;
        }
        let page: &PageUi = program.stack.get(page_id);
        let boxes: Vec<NodeId> = told.seen.boxes.iter().map(|(node, _)| *node).collect();
        let read: Vec<AccessNode> = read_page(&page.page, &page.runtime, page.kept.frame(), &boxes);
        read.into_iter().find(|node| kit_id(page, node) == id).map(|node| (page_id, node))
    }
}

impl ToldPage {
    /// Reads `page`, told before as `last`, and adds to `changed` each node
    /// that reads differently now.
    fn read<A: App>(program: &Program<A>, page: PageToRead, seen: Seen, last: Option<ToldPage>, changed: &mut Vec<(KitId, Node)>) -> ToldPage {
        let page_ui: &PageUi = program.stack.get(page.id);
        let boxes: Vec<NodeId> = seen.boxes.iter().map(|(node, _)| *node).collect();
        let read: Vec<AccessNode> = read_page(&page_ui.page, &page_ui.runtime, page_ui.kept.frame(), &boxes);
        let ids: Vec<KitId> = kit_ids(page_ui, &read);
        let mut inside: Vec<Vec<KitId>> = vec![Vec::new(); read.len()];
        for (node, id) in read.iter().zip(&ids) {
            if let Some(parent) = node.parent {
                inside[parent].push(*id);
            }
        }
        let last: HashMap<KitId, Node> = last.map(|last| last.nodes).unwrap_or_default();
        let mut told: ToldPage = ToldPage { page, seen, ids: HashMap::with_capacity(read.len()), links: HashMap::new(), nodes: HashMap::with_capacity(read.len()) };
        for ((node, id), mut inside) in read.iter().zip(ids).zip(inside) {
            inside.extend(told.seen.boxes.iter().filter(|(of, _)| *of == node.node).map(|(_, root)| *root));
            let mut kit: Node = kit_node(node, inside);
            if node.parent.is_none() {
                if told.seen.place != Affine::IDENTITY {
                    kit.set_transform(told.seen.place);
                }
                if program.is_dialog(page.id) {
                    kit.set_role(Role::Dialog);
                    kit.set_modal();
                }
            }
            let runs: Runs = Runs::of(id, &node.lines);
            if let Some(AccessCaret { anchor, head }) = node.caret && let (Some(anchor), Some(focus)) = (runs.position_of(anchor), runs.position_of(head)) {
                kit.set_text_selection(TextSelection { anchor, focus });
            }
            for (id, _) in &runs.nodes {
                kit.push_child(*id);
            }
            for (id, kit) in runs.nodes.into_iter().chain([(id, kit)]) {
                if last.get(&id) != Some(&kit) {
                    changed.push((id, kit.clone()));
                }
                told.nodes.insert(id, kit);
            }
            // The first is the box; what follows is a part of its text.
            told.ids.entry(node.node).or_insert(id);
            if let Some(link) = node.link {
                told.links.insert((node.node, link), id);
            }
        }
        told
    }
}

/// The most letters of a `TextRun`: AccessKit counts to 255 in it.
const MOST_IN_A_RUN: usize = 200;

/// The lines of a field as AccessKit has them: a node each, or some, all on
/// that line, when it is a long one.
#[derive(Default)]
struct Runs {
    nodes: Vec<(KitId, Node)>,
    /// Each node's line, by its place among `AccessNode::lines`, and the byte
    /// of the line it starts at.
    starts: Vec<(usize, usize)>,
}

impl Runs {
    /// Of the field told as `field`.
    fn of(field: KitId, lines: &[AccessLine]) -> Runs {
        let mut runs: Runs = Runs::default();
        for (at, line) in lines.iter().enumerate() {
            // A letter with a hundred accents counts by its parts: a length is
            // a byte.
            let letters: Vec<&str> = line.letters().flat_map(|letter| if letter.len() <= usize::from(u8::MAX) { vec![letter] } else { letter.split_inclusive(|_| true).collect() }).collect();
            let mut start: usize = 0;
            // A line with nothing on it is one too: the caret can be there.
            for (part, letters) in letters.chunks(MOST_IN_A_RUN).chain(letters.is_empty().then_some(&[] as &[&str])).enumerate() {
                // By its line of the whole text: it stays the same as others
                // scroll past.
                let id = KitId((field.0 ^ (((line.number as u64) << 16) | part as u64)).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                let words: String = letters.concat();
                let length: usize = words.len();
                let mut run: Node = Node::new(Role::TextRun);
                run.set_character_lengths(letters.iter().map(|letter| letter.len() as u8).collect::<Vec<u8>>());
                run.set_word_starts((1..letters.len()).filter(|at| is_space(letters[at - 1]) && !is_space(letters[*at])).map(|at| at as u8).collect::<Vec<u8>>());
                run.set_bounds(kit_rect(line.rect));
                run.set_value(words);
                if part > 0 && let Some((before, before_run)) = runs.nodes.last_mut() {
                    run.set_previous_on_line(*before);
                    before_run.set_next_on_line(id);
                }
                runs.nodes.push((id, run));
                runs.starts.push((at, start));
                start += length;
            }
        }
        runs
    }

    fn position_of(&self, point: AccessPoint) -> Option<TextPosition> {
        let at: usize = self.starts.iter().rposition(|(line, start)| *line == point.line && *start <= point.byte)?;
        let (node, run) = &self.nodes[at];
        let mut left: usize = point.byte - self.starts[at].1;
        let mut character_index: usize = 0;
        for length in run.character_lengths() {
            if left < usize::from(*length) {
                break;
            }
            left -= usize::from(*length);
            character_index += 1;
        }
        Some(TextPosition { node: *node, character_index })
    }

    /// The other way, by the line of the whole text, as `AccessAsk::Select`
    /// has it.
    fn point_at(&self, position: &TextPosition, lines: &[AccessLine]) -> Option<AccessPoint> {
        let at: usize = self.nodes.iter().position(|(id, _)| *id == position.node)?;
        let (line, start): (usize, usize) = self.starts[at];
        let before: usize = self.nodes[at].1.character_lengths().iter().take(position.character_index).map(|length| usize::from(*length)).sum();
        Some(AccessPoint { line: lines[line].number, byte: start + before })
    }
}

fn is_space(letter: &str) -> bool {
    letter.chars().all(char::is_whitespace)
}

/// `node` as AccessKit has it, with the nodes `inside` it.
fn kit_node(node: &AccessNode, inside: Vec<KitId>) -> Node {
    let role: Role = match node.role {
        AccessRole::Page | AccessRole::ChildPage => Role::GenericContainer,
        AccessRole::Group => Role::Group,
        AccessRole::Text => Role::Label,
        AccessRole::Heading => Role::Heading,
        AccessRole::Link => Role::Link,
        AccessRole::Image => Role::Image,
        AccessRole::Button => Role::Button,
        AccessRole::Check => Role::CheckBox,
        AccessRole::Switch => Role::Switch,
        AccessRole::Radio => Role::RadioButton,
        AccessRole::Slider => Role::Slider,
        AccessRole::Field if matches!(node.value, AccessValue::Text { is_multiline: false, .. }) => Role::TextInput,
        AccessRole::Field => Role::MultilineTextInput,
        AccessRole::Document => Role::Document,
        AccessRole::DropDown => Role::ComboBox,
        AccessRole::PickList => Role::ListBox,
        AccessRole::PickRow => Role::ListBoxOption,
        AccessRole::List => Role::List,
        AccessRole::Row => Role::ListItem,
        AccessRole::Tree => Role::Tree,
        AccessRole::TreeRow => Role::TreeItem,
        AccessRole::TabStrip => Role::TabList,
        AccessRole::Tab => Role::Tab,
        AccessRole::Pane => Role::TabPanel,
        AccessRole::Toolbar => Role::Toolbar,
        AccessRole::Splitter => Role::Splitter,
        AccessRole::Menu => Role::Menu,
        AccessRole::MenuItem => Role::MenuItem,
        AccessRole::Scroll => Role::ScrollView,
        AccessRole::Drawing => Role::Canvas,
    };
    let mut kit: Node = Node::new(role);
    kit.set_children(inside);
    kit.set_bounds(kit_rect(node.rect));
    if !node.name.is_empty() {
        // AccessKit reads the words of a Label from its value.
        if role == Role::Label { kit.set_value(node.name.as_str()) } else { kit.set_label(node.name.as_str()) }
    }
    match &node.value {
        AccessValue::Nothing => {}
        AccessValue::Words(address) if role == Role::Link => kit.set_url(address.as_str()),
        AccessValue::Words(words) => kit.set_value(words.as_str()),
        AccessValue::Number(number) => {
            kit.set_numeric_value(as_written(number.now));
            kit.set_min_numeric_value(as_written(number.least));
            kit.set_max_numeric_value(as_written(number.most));
            kit.set_numeric_value_step(as_written(number.step));
        }
        AccessValue::Text { text, placeholder, is_read_only, .. } => {
            kit.set_value(text.as_str());
            if !placeholder.is_empty() {
                kit.set_placeholder(placeholder.as_str());
            }
            if *is_read_only {
                kit.set_read_only();
            }
        }
    }
    if let Some(is_on) = node.is_on {
        kit.set_toggled(Toggled::from(is_on));
    }
    if let Some(is_picked) = node.is_picked {
        kit.set_selected(is_picked);
    }
    if let Some(is_open) = node.is_open {
        kit.set_expanded(is_open);
    }
    if let Some(level) = node.level {
        kit.set_level(usize::from(level));
    }
    if let Some(place) = node.place {
        kit.set_position_in_set(place.at as usize);
        kit.set_size_of_set(place.of as usize);
    }
    if node.takes_many {
        kit.set_multiselectable();
    }
    if !node.keys.is_empty() {
        kit.set_keyboard_shortcut(node.keys.as_str());
    }
    if matches!(node.role, AccessRole::Scroll | AccessRole::List | AccessRole::PickList | AccessRole::Tree | AccessRole::Page) {
        // What is scrolled away is told, so it can be asked for, and says it
        // does not show.
        kit.set_clips_children();
    }
    if node.is_disabled {
        kit.set_disabled();
        return kit;
    }
    for action in asks_of(node) {
        kit.add_action(*action);
    }
    if node.takes_keys || node.role == AccessRole::MenuItem {
        kit.add_action(Action::Focus);
    }
    kit
}

fn kit_rect(rect: RectEpx) -> Rect {
    Rect::new(f64::from(rect.x.0), f64::from(rect.y.0), f64::from(rect.right().0), f64::from(rect.bottom().0))
}

/// What a reader may ask of `node`, beside the keyboard's focus.
fn asks_of(node: &AccessNode) -> &'static [Action] {
    match node.role {
        AccessRole::Button | AccessRole::Check | AccessRole::Radio | AccessRole::PickRow | AccessRole::Row | AccessRole::Tab => &[Action::Click, Action::ScrollIntoView, Action::ShowContextMenu],
        AccessRole::Switch => &[Action::Click, Action::ScrollIntoView],
        AccessRole::MenuItem => &[Action::Click],
        AccessRole::Slider | AccessRole::Splitter => &[Action::Increment, Action::Decrement, Action::SetValue, Action::ScrollIntoView],
        AccessRole::Field if matches!(node.value, AccessValue::Text { is_read_only: false, .. }) => &[Action::SetValue, Action::ReplaceSelectedText, Action::SetTextSelection, Action::ScrollIntoView, Action::ShowContextMenu],
        // A Document that is typed in: its whole text is not one value.
        AccessRole::Field => &[Action::ReplaceSelectedText, Action::SetTextSelection, Action::ScrollIntoView, Action::ShowContextMenu],
        AccessRole::Link => &[Action::Click],
        AccessRole::DropDown => &[Action::Click, Action::Expand, Action::Collapse, Action::ScrollIntoView],
        AccessRole::TreeRow if node.is_open.is_some() => &[Action::Click, Action::Expand, Action::Collapse, Action::ScrollIntoView, Action::ShowContextMenu],
        AccessRole::TreeRow => &[Action::Click, Action::ScrollIntoView, Action::ShowContextMenu],
        AccessRole::Page | AccessRole::ChildPage => &[],
        _ => &[Action::ScrollIntoView],
    }
}

/// What `request` asks of `node`, as gogo has it.
fn ask_of(request: &ActionRequest, node: &AccessNode) -> Option<AccessAsk> {
    Some(match (request.action, &request.data) {
        (Action::Click, _) => node.link.map_or(AccessAsk::Press, AccessAsk::PressLink),
        (Action::Focus, _) => node.link.map_or(AccessAsk::Focus, AccessAsk::FocusLink),
        (Action::Increment, _) => AccessAsk::StepUp,
        (Action::Decrement, _) => AccessAsk::StepDown,
        (Action::SetValue, Some(ActionData::NumericValue(number))) => AccessAsk::SetNumber(*number as f32),
        (Action::SetValue, Some(ActionData::Value(text))) => AccessAsk::SetText(text.to_string()),
        (Action::ReplaceSelectedText, Some(ActionData::Value(text))) => AccessAsk::Type(text.to_string()),
        (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection))) => {
            let runs: Runs = Runs::of(request.target_node, &node.lines);
            AccessAsk::Select(AccessCaret { anchor: runs.point_at(&selection.anchor, &node.lines)?, head: runs.point_at(&selection.focus, &node.lines)? })
        }
        (Action::Expand, _) => AccessAsk::Open,
        (Action::Collapse, _) => AccessAsk::Close,
        (Action::ScrollIntoView, _) => AccessAsk::Show,
        (Action::ShowContextMenu, _) => AccessAsk::OpenMenu,
        _ => return None,
    })
}

/// `number` as a file writes it: 0.1, where `f64::from` has
/// 0.10000000149011612, which a reader says digit by digit.
fn as_written(number: f32) -> f64 {
    number.to_string().parse().unwrap_or(f64::from(number))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};
    use gogo_ui::{Key, Mods, PointEpx, PxPerEpx, SizeEpx};

    use super::*;
    use crate::start::tests::ui;
    use crate::{FileOnlyPage, Host, PageEvent};

    const NAMES: ui::loop_test_page::Names = ui::loop_test_page::NAMES;

    /// A page other pages are put in.
    struct HoldsPages;

    impl crate::Page<()> for HoldsPages {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;
        const KIND: PageKind = PageKind::Overlay;

        fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}
    }

    fn file_page() -> FileOnlyPage {
        FileOnlyPage::new(&ui::loop_test_page::PAGE)
    }

    /// Counts what an update changed, as the system's side sees it.
    #[derive(Default)]
    struct Counts(RefCell<(usize, usize, usize)>);

    impl TreeChangeHandler for &Counts {
        fn node_added(&mut self, _node: &NodeRef) {
            self.0.borrow_mut().0 += 1;
        }

        fn node_updated(&mut self, _old_node: &NodeRef, _new_node: &NodeRef) {
            self.0.borrow_mut().1 += 1;
        }

        fn focus_moved(&mut self, _old_node: Option<&NodeRef>, _new_node: Option<&NodeRef>) {}

        fn node_removed(&mut self, _node: &NodeRef) {
            self.0.borrow_mut().2 += 1;
        }
    }

    /// A program and the tree the system's side has of it.
    ///
    /// `Tree` is AccessKit's own: it stops the test at a wrong update, as it
    /// would stop the program.
    struct Fx {
        program: Program<()>,
        told: Told,
        tree: Tree,
    }

    /// Each node of `tree` with its depth, as the reader has it.
    fn all_of(tree: &Tree) -> Vec<(usize, KitId, Node)> {
        fn add(node: NodeRef<'_>, depth: usize, out: &mut Vec<(usize, KitId, Node)>) {
            let id: KitId = node.locate().0;
            out.push((depth, id, node.data().clone()));
            for child in node.children() {
                add(child, depth + 1, out);
            }
        }
        let mut out: Vec<(usize, KitId, Node)> = Vec::new();
        add(tree.state().root(), 0, &mut out);
        out
    }

    impl Fx {
        fn new() -> Fx {
            let mut program: Program<()> = Program::new(&ui::BUILT, (), HoldsPages).expect("the test page can be shown");
            program.frame(SizeEpx::new(400.0, 800.0), 0.0);
            let mut told: Told = Told::default();
            let tree: Tree = Tree::new(told.update(&program, "Test").expect("the first is all of it"), true);
            Fx { program, told, tree }
        }

        /// Draws a frame and tells what changed. The tree is then what a
        /// reader who asks now for the first time would get.
        ///
        /// Returns how many nodes came, changed and went.
        fn frame(&mut self) -> (usize, usize, usize) {
            self.program.frame(SizeEpx::new(400.0, 800.0), 0.0);
            let is_behind: bool = self.told.behind(&self.program, "Test").is_some();
            let counts: Counts = Counts::default();
            if let Some(update) = self.told.update(&self.program, "Test") {
                assert!(is_behind, "what changed was seen before it was read");
                self.tree.update_and_process_changes(update, &mut &counts);
            }
            assert_eq!(self.told.behind(&self.program, "Test"), None);
            let mut fresh: Told = Told::default();
            let fresh: Tree = Tree::new(fresh.update(&self.program, "Test").expect("all of it"), true);
            assert_eq!(all_of(&self.tree), all_of(&fresh));
            assert_eq!(self.tree.state().focus_id_in_tree(), fresh.state().focus_id_in_tree());
            counts.0.into_inner()
        }

        fn focused(&self) -> Node {
            self.tree.state().focus_in_tree().data().clone()
        }

        fn count(&self) -> usize {
            all_of(&self.tree).len()
        }
    }

    /// What is told bit by bit makes the tree a first question gets: as a
    /// field is typed in, as a dialog and pages in boxes come and go, as a box
    /// hides with the page in it.
    ///
    /// Red when a page's nodes are told and its box is not told of them: that
    /// stops a program somebody reads.
    #[test]
    fn what_is_told_bit_by_bit_is_the_whole_tree() {
        let mut fx: Fx = Fx::new();
        assert_eq!(fx.frame(), (0, 0, 0), "a still page tells nothing");
        let own: usize = fx.count();
        assert!(own > 5, "{own}");

        // The keyboard: the field's words alone.
        fx.program.tap(NAMES.field, 1.0);
        fx.frame();
        assert_eq!(fx.focused().role(), Role::TextInput);
        fx.program.paste("Hi");
        fx.frame();
        assert_eq!(fx.focused().value(), Some("Hi"));

        // A page in a box, one in a box of that, and a page in its place.
        fx.program.with_page::<HoldsPages>(|_, host| host.nav.set_child_page(NAMES.grid.node(), HoldsPages));
        let (came, _, went) = fx.frame();
        assert_eq!((came, went), (own - 1, 0), "all but the window");
        fx.program.with_child_page::<HoldsPages>(NAMES.grid, |_, host| host.nav.set_child_page(NAMES.grid.node(), file_page()));
        fx.frame();
        assert_eq!(fx.count(), 1 + 3 * (own - 1));
        fx.program.with_page::<HoldsPages>(|_, host| host.nav.set_child_page(NAMES.grid.node(), file_page()));
        fx.frame();
        assert_eq!(fx.count(), 1 + 2 * (own - 1));

        // Its box hides, and shows again.
        for is_shown in [false, true] {
            fx.program.with_page::<HoldsPages>(|_, host| host.ui.set_visible(NAMES.grid, is_shown));
            fx.frame();
            fx.frame();
            assert_eq!(fx.count() > own, is_shown);
        }

        // A dialog: what is under it is not read until it is gone.
        fx.program.go(file_page());
        fx.frame();
        assert_eq!(fx.count(), own);
        let dialog: Node = all_of(&fx.tree)[1].2.clone();
        assert_eq!((dialog.role(), dialog.is_modal()), (Role::Dialog, true));
        fx.program.back();
        fx.frame();
        assert_eq!(fx.count(), 1 + 2 * (own - 1));
        fx.program.with_page::<HoldsPages>(|_, host| host.nav.remove_child_page(NAMES.grid));
        fx.frame();
        assert_eq!(fx.count(), own);
    }

    /// What a reader asks of a node reaches that node, by the id it was told:
    /// also when the page was laid out again since.
    #[test]
    fn an_ask_reaches_its_node() {
        let mut fx: Fx = Fx::new();
        let field = |fx: &Fx, at: usize| -> KitId { all_of(&fx.tree).iter().filter(|(_, _, node)| node.role() == Role::TextInput).nth(at).expect("a field").1 };
        let (first, second): (KitId, KitId) = (field(&fx, 0), field(&fx, 1));
        for (id, name) in [(first, NAMES.field), (second, NAMES.second_field)] {
            let (page, node) = fx.told.node_of(&fx.program, id).expect("it is there");
            assert_eq!(node.node, name);
            let request = ActionRequest { action: Action::SetValue, target_tree: TreeId::ROOT, target_node: id, data: Some(ActionData::Value("Ann".into())) };
            fx.program.carry_out_ask(page, node.node, &ask_of(&request, &node).expect("an ask gogo knows"));
            fx.frame();
            assert_eq!(fx.focused().value(), Some("Ann"));
        }
        fx.program.key(Key::Tab, Mods::NONE);
        fx.frame();
        assert!(fx.told.node_of(&fx.program, KitId(7)).is_none(), "one it was never told");
    }

    /// Tab to a link in a text: the reader is told of the link, not of the text
    /// around it, and can put the keyboard there itself.
    #[test]
    fn a_reader_is_told_which_link_has_the_keyboard() {
        let mut fx: Fx = Fx::new();
        fx.program.with_page::<HoldsPages>(|_, host| host.ui.set_markdown(NAMES.words, "See [why](https://example.com/why) and [how](https://example.com/how)."));
        fx.frame();
        fx.frame();
        let link = |fx: &Fx, name: &str| -> KitId { all_of(&fx.tree).iter().find(|(_, _, node)| node.role() == Role::Link && node.label() == Some(name)).expect("a link").1 };
        let (why, how): (KitId, KitId) = (link(&fx, "why"), link(&fx, "how"));
        let request = ActionRequest { action: Action::Focus, target_tree: TreeId::ROOT, target_node: how, data: None };
        let (page, node) = fx.told.node_of(&fx.program, how).expect("it is there");
        fx.program.carry_out_ask(page, node.node, &ask_of(&request, &node).expect("an ask gogo knows"));
        fx.frame();
        assert_eq!(fx.tree.state().focus_in_tree().locate().0, how);
        fx.program.key(Key::TabBack, Mods::NONE);
        fx.frame();
        assert_eq!(fx.tree.state().focus_in_tree().locate().0, why);
    }

    /// What a page announces is said once, by a node that comes: the same words
    /// again are said again.
    #[test]
    fn what_a_page_announces_is_said() {
        /// The announcements among the nodes that come.
        #[derive(Default)]
        struct Said(Vec<String>);
        impl TreeChangeHandler for Said {
            fn node_added(&mut self, node: &NodeRef) {
                if node.live() == Live::Polite {
                    self.0.push(node.value().expect("words"));
                }
            }
            fn node_updated(&mut self, _old_node: &NodeRef, new_node: &NodeRef) {
                assert_eq!(new_node.live(), Live::Off);
            }
            fn focus_moved(&mut self, _old_node: Option<&NodeRef>, _new_node: Option<&NodeRef>) {}
            fn node_removed(&mut self, _node: &NodeRef) {}
        }
        let mut fx: Fx = Fx::new();
        let mut said: Said = Said::default();
        for words in [&["Done."] as &[&str], &["Done."], &[], &["One.", "Two."]] {
            fx.told.to_announce.extend(words.iter().map(|words| words.to_string()));
            assert_eq!(fx.told.behind(&fx.program, "Test"), (!words.is_empty()).then_some(Behind::Pages));
            if let Some(update) = fx.told.update(&fx.program, "Test") {
                fx.tree.update_and_process_changes(update, &mut said);
            }
            assert_eq!(fx.told.behind(&fx.program, "Test"), None);
        }
        assert_eq!(said.0, ["Done.", "Done.", "One.\nTwo."]);
        fx.program.with_page::<HoldsPages>(|_, host| host.platform.announce("Hi"));
        assert_eq!(fx.program.take_platform_ask(), Some(crate::PlatformAsk::Announce { words: "Hi".to_string() }));
    }

    /// The lines of a text, what is selected in it, and where a reader puts the
    /// caret: also in a line longer than AccessKit counts to, past an emoji of
    /// many parts, and on the empty line at the end.
    #[test]
    fn a_text_reads_line_by_line_with_its_caret() {
        let family: &str = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let long: String = "word ".repeat(60);
        let texts: [(String, &[(usize, usize)]); 2] = [(format!("One {family} two\nlast\n"), &[(0, 0), (0, 4), (0, 4 + family.len()), (0, 5 + family.len()), (1, 4), (2, 0)]), (format!("{long}\nlast"), &[(0, 199), (0, 200), (0, 201), (0, long.len())])];
        for (text, points) in texts {
            let mut fx: Fx = Fx::new();
            fx.program.with_page::<HoldsPages>(|_, host| host.ui.set_text(NAMES.notes, &text));
            fx.program.tap(NAMES.notes, 1.0);
            fx.frame();
            let field = fx.tree.state().focus_in_tree();
            assert_eq!(field.role(), Role::MultilineTextInput);
            // A line out of view is not told.
            assert!(field.supports_text_ranges() && text.starts_with(&field.document_range().text()));
            let id: KitId = field.locate().0;
            for (line, byte) in points.iter().copied() {
                let (page, node) = fx.told.node_of(&fx.program, id).expect("it is there");
                let (runs, point) = (Runs::of(id, &node.lines), AccessPoint { line, byte });
                let position: TextPosition = runs.position_of(point).expect("told");
                assert_eq!(runs.point_at(&position, &node.lines), Some(point));
                let data = ActionData::SetTextSelection(TextSelection { anchor: runs.position_of(AccessPoint { line: 0, byte: 0 }).expect("told"), focus: position });
                let request = ActionRequest { action: Action::SetTextSelection, target_tree: TreeId::ROOT, target_node: id, data: Some(data) };
                fx.program.carry_out_ask(page, node.node, &ask_of(&request, &node).expect("an ask gogo knows"));
                fx.frame();
                let before: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
                assert_eq!(fx.tree.state().focus_in_tree().text_selection().expect("a caret").text(), &text[..before + byte], "{point:?}");
            }
        }
    }

    /// A page drawn smaller in its box reads where it shows, in the window's
    /// pixels: a reader draws its frame there, and a finger finds it there.
    #[test]
    fn a_page_reads_where_it_shows() {
        let mut fx: Fx = Fx::new();
        fx.program.set_px_per_epx(PxPerEpx(2.0));
        fx.program.with_page::<HoldsPages>(|_, host| {
            host.ui.set_child_page_size(NAMES.grid, Some(SizeEpx::new(400.0, 400.0)));
            host.nav.set_child_page(NAMES.grid.node(), file_page());
        });
        fx.frame();
        fx.frame();
        let child: &PageUi = fx.program.child_page_ui(NAMES.grid).expect("a page in the box");
        assert_eq!(child.fit().expect("smaller").scale, 0.1);
        let rect = child.kept.rects()[NAMES.field.index()];
        let (from, to): (PointEpx, PointEpx) = (child.to_window(PointEpx { x: rect.x, y: rect.y }), child.to_window(PointEpx { x: rect.right(), y: rect.bottom() }));
        let told: &ToldPage = fx.told.pages.iter().find(|told| told.seen.runtime == runtime_of(child)).expect("told");
        let read: Rect = fx.tree.state().node_by_tree_local_id(told.ids[&NAMES.field], TreeId::ROOT).expect("told").bounding_box().expect("a box");
        for (read, shown) in [(read.x0, from.x), (read.y0, from.y), (read.x1, to.x), (read.y1, to.y)] {
            assert!((read - f64::from(shown.0) * 2.0).abs() < 0.01, "{read} {shown:?}");
        }
    }

    /// Two pages from the same file have no id in common, nor has the page
    /// that gets the place of a freed one.
    #[test]
    fn no_two_pages_share_an_id() {
        let mut fx: Fx = Fx::new();
        let mut seen: std::collections::HashSet<KitId> = std::collections::HashSet::new();
        for _ in 0..3 {
            fx.program.go(file_page());
            fx.frame();
            for (_, id, _) in all_of(&fx.tree).into_iter().skip(1) {
                assert!(seen.insert(id), "{id:?}");
            }
            fx.program.back();
            fx.frame();
        }
    }

    /// Two nodes that say they are the same thing are told as two.
    #[test]
    fn no_two_nodes_of_a_page_share_an_id() {
        let fx: Fx = Fx::new();
        let page: &PageUi = fx.program.ui();
        let mut read: Vec<AccessNode> = read_page(&page.page, &page.runtime, page.kept.frame(), &[]);
        let again: AccessNode = read[2].clone();
        read.extend([again.clone(), again]);
        let ids: Vec<KitId> = kit_ids(page, &read);
        assert_eq!(ids.iter().collect::<HashSet<&KitId>>().len(), read.len());
        assert_eq!(ids[2], kit_id(page, &read[2]), "the first keeps its own");
    }

    #[test]
    fn a_number_is_told_as_it_is_written() {
        assert_eq!([0.1, 40.0, -2.5].map(as_written), [0.1, 40.0, -2.5]);
    }
}
