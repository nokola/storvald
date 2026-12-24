//! Edits that change a type while the program has values of it.

use super::*;

/// A crate that runs a program frame by frame, as one with a window does, and
/// holds its one value.
const WINDOW: &str = r#"
pub mod memory;

use std::alloc::{Layout, dealloc};
use std::cell::RefCell;

pub trait App: 'static {
    fn frame(&mut self);
}

struct Held {
    name: &'static str,
    layout: Layout,
    value: *mut u8,
    frame: fn(*mut u8),
}

thread_local! {
    static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
}

pub fn run() -> ! {
    std::process::exit(rinko_player::connect().expect("Rinko starts this program").serve())
}

pub fn start<A: App>(app: A) {
    fn frame<A: App>(value: *mut u8) {
        unsafe { (*value.cast::<A>()).frame() }
    }
    start_held(Held { name: std::any::type_name::<A>(), layout: Layout::new::<A>(), value: Box::into_raw(Box::new(app)).cast(), frame: frame::<A> });
}

fn start_held(held: Held) {
    HELD.set(Some(held));
    let player = rinko_player::connect().expect("Rinko starts this program");
    player.on_waiting(|| {});
    while !player.apply_waiting().shall_quit {
        let (value, frame) = HELD.with_borrow(|held| held.as_ref().map(|held| (held.value, held.frame)).unwrap());
        frame(value);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// # Safety
///
/// `Old` is the type `name` as it was.
pub unsafe fn convert<Old: 'static, New: 'static>(name: &str, convert: fn(Old) -> New) -> bool {
    convert_held(name, Layout::new::<Old>(), Layout::new::<New>(), &mut |old| Box::into_raw(Box::new(convert(unsafe { old.cast::<Old>().read() }))).cast())
}

fn convert_held(name: &str, old: Layout, new: Layout, convert: &mut dyn FnMut(*mut u8) -> *mut u8) -> bool {
    HELD.with_borrow_mut(|held| {
        let Some(held) = held.as_mut().filter(|held| held.name == name) else { return true };
        if held.layout != old {
            return false;
        }
        let value: *mut u8 = convert(held.value);
        if old.size() > 0 {
            unsafe { dealloc(held.value, old) };
        }
        (held.value, held.layout) = (value, new);
        true
    })
}
"#;

/// Leaves a file alone that has this text already: cargo builds the crate again
/// after a write, while another test may be reading what it built before.
fn write_new(file: &Path, text: &str) {
    if std::fs::read_to_string(file).ok().as_deref() != Some(text) {
        std::fs::write(file, text).unwrap();
    }
}

impl Live {
    /// A program that `WINDOW` runs.
    pub fn start_in_window(name: &str, source: &str) -> Live {
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-window");
        std::fs::create_dir_all(folder.join("src")).unwrap();
        let player: String = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rinko-player").display().to_string();
        write_new(&folder.join("Cargo.toml"), &format!("[package]\nname = \"window\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.rinko]\nrun = \"run\"\nconvert = \"convert\"\n\n[dependencies]\nrinko-player = {{ path = '{player}' }}\n\n[workspace]\n"));
        write_new(&folder.join("src/lib.rs"), WINDOW);
        write_new(&folder.join("src/memory.rs"), include_str!("memory.rs"));
        Live::start_with(name, source, "window = { path = \"../live-window\" }\n")
    }

    /// Several edits in one save, and what the session says about the change.
    fn edit_all(&mut self, edits: &[(&str, &str)]) -> News {
        for (old, new) in edits {
            assert_eq!(self.source.matches(old).count(), 1, "`{old}`");
            self.source = self.source.replace(old, new);
        }
        self.asks.send(Ask::SetText { file: self.folder.join("src/main.rs"), text: self.source.clone() }).unwrap();
        self.until_news()
    }

    /// What the session says next, but for lines and that all is well.
    pub fn until_news(&self) -> News {
        self.until(TIME_TO_CHANGE, |news| match news {
            News::Printed { .. } => false,
            News::Mistakes { mistakes, .. } => !mistakes.is_empty(),
            _ => true,
        })
    }

    /// Waits for a number that is smaller than `large`: the program has begun
    /// anew. Lines of the old one can still be on their way.
    fn until_it_starts_again(&self, words: &str, large: u32) {
        while number_in(&self.until_printed(words)) >= large {}
    }
}

const GAME: &str = r#"
#[derive(Default)]
struct Enemy {
    name: String,
    health: i32,
}

struct Game {
    score: u32,
    enemies: Vec<Enemy>,
}

impl window::App for Game {
    fn frame(&mut self) {
        self.score += 1;
        self.enemies[0].health += 1;
        println!("{}", self.line());
    }
}

impl Game {
    fn line(&self) -> String {
        let first = &self.enemies[0];
        format!("score = {} {} of {} {}", self.score, first.name, self.enemies.len(), first.health)
    }
}

fn enemy(name: &str, health: i32) -> Enemy {
    Enemy { name: name.to_string(), health }
}

fn main() {
    window::start(Game { score: 100, enemies: vec![enemy("bat", 1000), enemy("rat", 5)] });
}
"#;

#[test]
fn a_struct_in_a_list_gets_a_field_and_the_game_goes_on() {
    let mut live = Live::start_in_window("live-values", GAME);
    let before: u32 = number_in(&live.until_printed("score ="));
    // Wider numbers, another order, a field more, and the code for it.
    let news = live.edit_all(&[
        ("    name: String,\n    health: i32,", "    health: i64,\n    armor: Option<u8>,\n    name: String,"),
        ("    score: u32,", "    round: u8,\n    score: u64,"),
        ("health }", "health: health.into(), ..Enemy::default() }"),
        ("Game { score: 100", "Game { round: 1, score: 100"),
        ("\"score = {} {} of {} {}\", self.score", "\"score = {} round {} {} of {} {} {:?}\", self.score, self.round"),
        ("first.health)", "first.health, first.armor)"),
    ]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    let line: String = live.until_printed("round");
    let score: u32 = number_in(&line);
    assert!(score > before && line == format!("score = {score} round 0 bat of 2 {} None", score + 900), "{line} after {before}");

    // Once more, now from the new one. The old code's names are in use again.
    let news = live.edit_all(&[("    armor: Option<u8>,", "    armor: u8,\n    shield: Option<Box<Enemy>>,"), ("{:?}\", self.score", "{:?} {}\", self.score"), ("first.armor)", "first.armor, first.shield.is_none())")]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    let line: String = live.until_printed("true");
    assert!(number_in(&line) > score && line.contains("bat of 2") && line.ends_with(" 0 true"), "{line}");

    // And a change of no type at all goes on as ever.
    live.edit("\"score = ", "\"points = ");
    assert!(number_in(&live.until_printed("points =")) > score);
}

/// A new name for a type, saved halfway: the old one is gone from the source,
/// and code still uses it.
#[test]
fn a_type_with_a_new_name_keeps_its_values_once_all_code_has_it() {
    let mut live = Live::start_in_window("live-renamed", GAME);
    let before: u32 = number_in(&live.until_printed("score ="));
    let news = live.edit_all(&[("struct Enemy {", "struct Foe {")]);
    assert!(matches!(news, News::Mistakes { is_held: true, .. }), "{news:?}");
    live.until_printed("score =");

    let news = live.edit_all(&[("Vec<Enemy>", "Vec<Foe>"), ("-> Enemy {", "-> Foe {"), ("    Enemy { name", "    Foe { name"), ("score = {} {}", "score = {} foe {}")]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    let line: String = live.until_printed("foe");
    let score: u32 = number_in(&line);
    assert!(score > before && line == format!("score = {score} foe bat of 2 {}", score + 900), "{line} after {before}");
}

/// Values that lead to each other: two lists with the same enemies in them, a
/// way back from each to the game's map, and a lock.
const SHARED: &str = r#"
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

struct Map {
    enemies: Vec<Rc<Enemy>>,
    size: u32,
}

struct Enemy {
    name: String,
    at: Cell<Place>,
    map: Weak<RefCell<Map>>,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    x: i32,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Bat,
    Rat { teeth: u32 },
    Boss(String, [Place; 2]),
}

struct Game {
    frame: u32,
    map: Rc<RefCell<Map>>,
    first: Rc<Enemy>,
    names: HashMap<String, Rc<Enemy>>,
    log: Arc<Mutex<Vec<Kind>>>,
    places: BTreeMap<u32, (Place, bool)>,
}

impl window::App for Game {
    fn frame(&mut self) {
        self.frame += 1;
        self.first.at.set(Place { x: self.first.at.get().x + 1, ..self.first.at.get() });
        println!("{}", self.line());
    }
}

impl Game {
    fn line(&self) -> String {
        let map = self.map.borrow();
        let same = Rc::ptr_eq(&map.enemies[0], &self.first) && Rc::ptr_eq(&self.names["bat"], &self.first);
        let back = self.first.map.upgrade().is_some_and(|back| Rc::ptr_eq(&back, &self.map));
        let kinds: Vec<Kind> = map.enemies.iter().map(|enemy| enemy.kind.clone()).collect();
        let counts = (Rc::strong_count(&self.first), Rc::strong_count(&self.map), Rc::weak_count(&self.map));
        format!("frame = {} same {same} back {back} counts {counts:?} moved {} log {:?} places {:?} kinds {kinds:?}", self.frame, self.first.at.get().x == map.enemies[0].at.get().x, self.log.lock().unwrap(), self.places)
    }
}

fn place(x: i32) -> Place {
    Place { x }
}

fn main() {
    let map = Rc::new(RefCell::new(Map { enemies: Vec::new(), size: 9 }));
    let enemy = |name: &str, kind: Kind| Rc::new(Enemy { name: name.to_string(), at: Cell::new(place(3)), map: Rc::downgrade(&map), kind });
    let first = enemy("bat", Kind::Bat);
    let boss = Kind::Boss("Al".to_string(), [place(1), place(2)]);
    map.borrow_mut().enemies = vec![first.clone(), enemy("rat", Kind::Rat { teeth: 4 }), enemy("boss", boss.clone())];
    let names = HashMap::from([("bat".to_string(), first.clone())]);
    window::start(Game { frame: 0, map, first, names, log: Arc::new(Mutex::new(vec![boss])), places: BTreeMap::from([(7, (place(8), true))]) });
}
"#;

#[test]
fn values_that_share_others_still_share_them() {
    let mut live = Live::start_in_window("live-shared", SHARED);
    let before: String = live.until_printed("frame =");
    let rest = |line: &str| line.split_once(" same ").map(|(_, rest)| rest.to_string()).unwrap();
    let old: &str = "true back true counts (3, 1, 3) moved true log [Boss(\"Al\", [Place { x: 1 }, Place { x: 2 }])] places {7: (Place { x: 8 }, true)} kinds [Bat, Rat { teeth: 4 }, Boss(\"Al\", [Place { x: 1 }, Place { x: 2 }])]";
    assert_eq!(rest(&before), old);
    let news = live.edit_all(&[("struct Place {\n    x: i32,", "struct Place {\n    x: i32,\n    y: i16,"), ("    Place { x }", "    Place { x, y: 5 }"), ("    Rat { teeth: u32 },", "    Rat { teeth: u8, tail: Option<u8> },"), ("Rat { teeth: 4 }", "Rat { teeth: 4, tail: Some(1) }")]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    let after: String = live.until_printed("y: 0");
    assert!(number_in(&after) > number_in(&before), "{after}");
    assert_eq!(rest(&after), old.replace("Place { x: 1 }", "Place { x: 1, y: 0 }").replace("Place { x: 2 }", "Place { x: 2, y: 0 }").replace("Place { x: 8 }", "Place { x: 8, y: 0 }").replace("teeth: 4", "teeth: 4, tail: None"));
}

#[test]
fn a_value_nobody_can_convert_starts_the_program_again_and_says_why() {
    let mut live = Live::start_in_window("live-lost", GAME);
    while number_in(&live.until_printed("score =")) < 120 {}
    let restarts = |live: &mut Live, edits: &[(&str, &str)], says: &str| {
        let News::StartsAgain { changed, why } = live.edit_all(edits) else { panic!("it does not start again") };
        assert_eq!((changed, why.as_str()), (vec!["live_lost::Enemy".to_string()], says));
        assert!(matches!(live.until_news(), News::Changed { .. }));
        live.until_it_starts_again("score =", 120);
    };
    // No `Default`.
    let since = ("health }", "health, since: std::time::Instant::now() }");
    restarts(&mut live, &[("#[derive(Default)]\n", ""), ("    health: i32,", "    health: i32,\n    since: std::time::Instant,"), since], "`since` of `live_lost::Enemy`, which the program holds in `live_lost::Game`: `std::time::Instant` has no `Default`");
    while number_in(&live.until_printed("score =")) < 120 {}

    // Behind a `dyn`: only the type itself changes, and nothing names it.
    live.edit_all(&[("impl window::App", "trait Shape {\n    fn size(&self) -> i32;\n}\n\nimpl Shape for Enemy {\n    fn size(&self) -> i32 {\n        self.health\n    }\n}\n\nimpl window::App"), ("self.score += 1;", "self.score += 1;\n        let shape: Box<dyn Shape> = Box::new(enemy(\"cat\", 1));\n        assert!(shape.size() == 1);")]);
    live.until_printed("score =");
    restarts(&mut live, &[("    health: i32,", "    armor: u8,\n    health: i32,"), ("health, since", "health, armor: 1, since")], "a `live_lost::Enemy` behind a `dyn live_lost::Shape` holds a value that changed");
}

/// A future keeps its locals while it waits, and nobody can reach them.
#[test]
fn a_waiting_future_with_a_changed_value_starts_the_program_again() {
    const WALK: &str = r#"
type Walk = std::pin::Pin<Box<dyn Future<Output = ()>>>;

struct Enemy {
    health: i32,
}

struct Game {
    walk: Walk,
}

impl window::App for Game {
    fn frame(&mut self) {
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        _ = self.walk.as_mut().poll(&mut context);
    }
}

async fn walk() {
    let mut enemy = Enemy { health: 0 };
    loop {
        enemy.health += 1;
        println!("health = {}", enemy.health);
        let mut is_next = false;
        std::future::poll_fn(|_| if std::mem::replace(&mut is_next, true) { std::task::Poll::Ready(()) } else { std::task::Poll::Pending }).await;
    }
}

fn main() {
    window::start(Game { walk: Box::pin(walk()) });
}
"#;
    let mut live = Live::start_in_window("live-future", WALK);
    while number_in(&live.until_printed("health =")) < 100 {}
    let news = live.edit_all(&[("    health: i32,", "    armor: u64,\n    health: i32,"), ("{ health: 0 }", "{ armor: 1, health: 0 }")]);
    let News::StartsAgain { changed, why } = news else { panic!("{news:?}") };
    assert_eq!((changed, why.as_str()), (vec!["live_future::Enemy".to_string()], "a future behind a `dyn core::future::future::Future` holds a value that changed"));
    live.until_it_starts_again("health =", 100);
}

#[test]
fn a_program_that_holds_its_values_itself_starts_again() {
    let mut live = Live::start("live-own", "struct Game {\n    at: u32,\n}\n\nfn main() {\n    let mut game = Game { at: 0 };\n    loop {\n        game.at += 1;\n        println!(\"at = {}\", game.at);\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n");
    while number_in(&live.until_printed("at =")) < 100 {}
    live.edit("    at: u32,", "    at: u64,");
    let news = live.until_news();
    assert!(matches!(&news, News::StartsAgain { changed, .. } if changed == &["live_own::Game"]), "{news:?}");
    live.until_it_starts_again("at =", 100);
}
