//! A small host for gogo pages, in pieces.
//!
//! Needed because the docs teach the host side of gogo with Rust
//! examples, and an example nobody compiles goes stale without a sound.
//! Every `rust` example in `docs/` is cut from this file, and
//! `crates/gogo-ui/tests/docs_examples.rs` compiles it, runs `tour`, and
//! checks each example against the text here.
//!
//! The pages here are compiled while the program runs (`compile`), which
//! needs no build step. A shipping app compiles its pages in `build.rs`
//! (`build_pages`) and gets its names as generated code; the docs show
//! that form beside these.

use gogo_ui::prop;
use gogo_ui::prop::{Halign, Sizing};

use std::sync::{Arc, Mutex};

use gogo_ui::layout::FixedAdvance;
use gogo_ui::locale::Keys;
use gogo_ui::markdown::{MarkdownFormats, read_markdown};
use gogo_ui::reload::{Reloader, Sources};
use gogo_ui::runtime::{Item, ItemKey, ItemValue};
use gogo_ui::{ArrangementId, Behavior, BehaviorSpec, Blocks, Claim, Color_Straight_Srgb_4xU8_RGBA, CommandSurface, Compiled, CompileOptions, Cx, Draw, EdgesEpx, Epx, Event, EventKind, EventList, Finish, ImageKey, Input, KEYS_ARROWS, KeptFrame, Key, KeyAction, KeyId, Locale, Mods, NO_KEY, NO_STR, NodeId, Orientation, Page, Payload, Phase, PictureSurface, PointEpx, PointerSample, RectEpx, RichText, Runtime, ScreenClass, SourceByte, StrId, SurfaceCommands, TextAlign, TextFormat, Touch, Value, compile, compile_with, has_errors};

/// Compiles a page from text and prints what the compiler says.
///
/// Returns the page with its translation keys, or `None` when the text has
/// an error.
pub fn compile_page(source: &str) -> Option<(Page, Keys)> {
    // The second argument reads the files that `uses "..."` lines name.
    // This page names none.
    let compiled: Compiled = compile(source, &|_| None);
    for d in &compiled.diags {
        // One line, the place first: `page.gogo:3: error G2001: ...`.
        // This text has no file, so the page is named here.
        eprintln!("{}", d.to_text("page.gogo"));
    }
    if has_errors(&compiled.diags) {
        return None;
    }
    Some((compiled.page, compiled.keys))
}

/// One page on screen: the page, its state, and the last frame.
pub struct Hosted {
    pub page: Page,
    /// Everything that changes while the page lives: states, scroll
    /// positions, running animations, what code wrote.
    pub rt: Runtime,
    /// The touch and key machine: it turns raw touches into events.
    pub input: Input,
    /// Where every node sat in the last frame, and how it looked.
    pub kept: KeptFrame,
    /// The last frame's draw commands, in paint order.
    pub draws: Vec<Draw>,
    /// The screen in epx.
    pub screen: RectEpx,
}

impl Hosted {
    pub fn new(page: Page, width_epx: f32, height_epx: f32) -> Hosted {
        let rt: Runtime = Runtime::new(&page);
        let mut hosted = Hosted { page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), screen: RectEpx::new(0.0, 0.0, width_epx, height_epx) };
        // Tell the page which `when screen.*` words hold.
        hosted.rt.set_screen(&hosted.page, Orientation::from_view(hosted.screen.size()), ScreenClass::from_view(hosted.screen.size()));
        // Play each visible node's `on:show` once: the page's entrance.
        hosted.rt.play_entrances(&hosted.page);
        hosted.frame(0.0);
        hosted
    }

    /// One frame, `dt` seconds after the last.
    ///
    /// Returns true while something still moves; a host may stop asking
    /// for frames when it returns false.
    pub fn frame(&mut self, dt: f32) -> bool {
        let mut moving: bool = self.rt.tick(&mut self.page, dt);
        if self.kept.is_laid_out() {
            moving |= self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt);
        }
        // Lays the page out and fills `draws`. `FixedAdvance` measures
        // text as if every letter had one width; a real host passes its
        // own `TextMeasure`.
        self.kept.frame_retained(&mut self.rt, &mut self.page, self.screen, &FixedAdvance, &mut self.draws, None);
        moving | self.rt.is_moving()
    }

    /// Hands one touch to the page. `t` is the time in seconds.
    pub fn touch(&mut self, phase: Phase, x: Epx, y: Epx, t: f64) -> EventList {
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx { x, y }, t, id: 1, ..Touch::PLAIN })
    }

    /// A finger down and up at the middle of `node`.
    pub fn tap(&mut self, node: NodeId, t: f64) -> EventList {
        let r: RectEpx = self.kept.rects()[node.index()];
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let mut events: EventList = self.touch(Phase::Down, x, y, t);
        events.extend(self.touch(Phase::Up, x, y, t + 0.05));
        events
    }
}

const MENU: &str = r#"
$ink = #202020
theme dark {
    $ink = #FFFFFF
}
text_theme Reader {
    h1 font_size=20
    link font_color=#2060FF, underline=false
}
theme {
    text_theme = Reader
}
arrangement expanded
anim appear {
    menu.opacity from=0, to=1, duration=0.3
}
View menuPage {
    Column menu halign=center, valign=center, spacing=12 {
        Label title text="Paint"/appTitle, font_size=24, font_color=$ink {
            Rectangle saved 16x16, color=#20A020, valign=center
        }
        Button startButton text="Start"/start, min_width=160, min_height=44
        Button quitButton text="Quit"/quit, min_width=160, min_height=44, on:activate=QuitPressed
        Slider sizeSlider min=1, max=300, value=80, width=160
        Label notes wrap=true, width=160, font_color=$ink
        Document readme width=160, height=120, font_color=$ink
    }
    when expanded {
        menu.spacing = 24
    }
}
"#;

/// The same keys a build writes as `KEYS`: (name, English), in id order.
static MENU_KEYS: &[(&str, &str)] = &[("appTitle", "Paint"), ("start", "Start"), ("quit", "Quit")];

fn events_tour(host: &mut Hosted) {
    let start: NodeId = host.page.find("startButton").expect("startButton");
    let quit: NodeId = host.page.find("quitButton").expect("quitButton");

    // Which node would a touch at this point land on? `false`: only
    // nodes that take input count.
    let r: RectEpx = host.kept.rects()[start.index()];
    assert_eq!(gogo_ui::hit(&host.page, host.kept.frame(), PointEpx { x: r.x + Epx(5.0), y: r.y + Epx(5.0) }, false), Some(start));

    for ev in host.tap(start, 1.0) {
        if ev.kind == EventKind::Activate {
            // No `on:activate=` on the line: the handler is the node's name.
            assert_eq!(host.page.handler_name(&ev), Some("startButton"));
        }
    }
    for ev in host.tap(quit, 2.0) {
        if ev.kind == EventKind::Activate {
            assert_eq!(host.page.handler_name(&ev), Some("QuitPressed"));
        }
    }

    // A drag on the Slider: `Edit` while the finger moves, one `Change`
    // when it lifts. Both carry the value.
    let slider: NodeId = host.page.find("sizeSlider").expect("sizeSlider");
    let r: RectEpx = host.kept.rects()[slider.index()];
    let y: Epx = r.y + r.h / 2.0;
    let mut events: EventList = host.touch(Phase::Down, r.x + Epx(10.0), y, 3.0);
    events.extend(host.touch(Phase::Move, r.x + Epx(120.0), y, 3.1));
    events.extend(host.touch(Phase::Up, r.x + Epx(120.0), y, 3.2));
    let mut committed: Option<f32> = None;
    for ev in &events {
        match ev.kind {
            EventKind::Edit(Value::VNum(_live)) => {} // update a preview
            EventKind::Change(Value::VNum(v)) => committed = Some(v),
            _ => {}
        }
    }
    assert!(committed.is_some(), "a drag commits one value: {events:?}");

    // Code writes a value the same way a finger would have left it.
    host.rt.set_prop(slider, prop::VALUE, 42.0);
    host.frame(0.0);
    assert_eq!(host.kept.look().slider_value(&host.page, slider), 42.0);
}

fn anim_tour(host: &mut Hosted) {
    // An anim's id on a page compiled while the program runs.
    let appear: StrId = host.page.intern_lookup("appear");
    host.rt.play_id(&host.page, appear, Finish::Nothing); // restarts if already running
    assert!(host.rt.is_playing_id(appear));
    host.frame(0.5); // the anim lasts 0.3 s
    assert!(!host.rt.is_playing_id(appear));
    assert!(host.rt.take_finished().contains(&appear)); // the finished anims, once each

    host.rt.play_id(&host.page, appear, Finish::Nothing);
    host.rt.stop_id(appear, true); // true: every property goes back to what stands without the anim
    assert!(!host.rt.is_playing_id(appear));
}

fn arrangement_tour(host: &mut Hosted) {
    let menu: NodeId = host.page.find("menu").expect("menu");
    let expanded = ArrangementId::from_index(host.page.arrangements.iter().position(|a| host.page.str(*a) == "expanded").expect("arrangement expanded"));
    host.rt.go_id(expanded);
    host.frame(1.0);
    assert_eq!(host.kept.look().get(&host.page, menu, prop::SPACING), Some(Epx(24.0)));
    host.rt.go_id(gogo_ui::BASE); // back to what the page declares
    host.frame(1.0);
    assert_eq!(host.kept.look().get(&host.page, menu, prop::SPACING), Some(Epx(12.0)));
}

fn writes_tour(host: &mut Hosted) {
    let title: NodeId = host.page.find("title").expect("title");
    // A text code writes is shown as it is, never translated.
    host.rt.set_text(&mut host.page, title, "Paint 2");
    assert_eq!(host.rt.text_of(&host.page, title), Some("Paint 2"));
    // Any property the file could write, code can write. A code write
    // wins over the file until `clear_prop` takes it back.
    host.rt.set_prop(title, prop::WIDTH, Epx(200.0));
    host.frame(0.0);
    assert_eq!(host.kept.rects()[title.index()].w, Epx(200.0));
    host.rt.clear_prop(title, prop::WIDTH);
    // A key says what its property holds: a length, a plain number, a
    // word. A value of another kind does not build.
    host.rt.set_prop(title, prop::WIDTH, Sizing::FILL);
    host.rt.set_prop(title, prop::OPACITY, 0.5);
    host.rt.set_prop(title, prop::HALIGN, Halign::Right);
    host.frame(0.0);
    assert_eq!(host.kept.look().get(&host.page, title, prop::OPACITY), Some(0.5));
    host.rt.clear_prop(title, prop::OPACITY);
    host.rt.clear_prop(title, prop::HALIGN);
    host.rt.clear_prop(title, prop::WIDTH);
    // Hidden nodes take no space and no touches.
    host.rt.set_visible(&mut host.page, title, false);
    host.frame(0.0);
    assert!(host.kept.look().gone(&host.page, title));
    host.rt.set_visible(&mut host.page, title, true);
    host.rt.set_text(&mut host.page, title, "Paint");
    host.frame(0.0);
}

fn rich_tour(host: &mut Hosted) {
    let title: NodeId = host.page.find("title").expect("title");
    // A format's `None` is the label's own: its font, size and color.
    let link: TextFormat = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)), is_underlined: true, ..TextFormat::PLAIN };
    let mut text: RichText = RichText::new();
    text.push("Saved to ");
    text.push_with("notes.md", &link);
    host.rt.set_rich(&mut host.page, title, text.as_rich_str());
    assert_eq!(host.rt.text_of(&host.page, title), Some("Saved to notes.md"));
    // Filled again in the room it has: no allocation, and the page's
    // copy is written in place.
    text.clear();
    text.push("Saved to ");
    text.push_with("draft.md", &link);
    host.rt.set_rich(&mut host.page, title, text.as_rich_str());
    // Words that arrive one by one take the format of the last run.
    host.rt.append_rich(&mut host.page, title, " and copied");
    assert_eq!(host.rt.text_of(&host.page, title), Some("Saved to draft.md and copied"));
    host.frame(0.0);
    assert!(host.draws.iter().any(|draw| matches!(draw, Draw::RichText { .. })));
    // A picture between the words: `saved`, the Label's child in the
    // file, sits where `push_box` puts it. A child no box places is not
    // shown.
    let saved: NodeId = host.page.find("saved").expect("saved");
    text.clear();
    text.push("Saved ");
    text.push_box(saved);
    host.rt.set_rich(&mut host.page, title, text.as_rich_str());
    host.frame(0.0);
    assert!(host.kept.rects()[saved.index()].w > Epx(0.0));
    host.rt.set_text(&mut host.page, title, "Paint");
    host.frame(0.0);
}

fn markdown_tour(host: &mut Hosted) {
    let title: NodeId = host.page.find("title").expect("title");
    // gogo's formats for Markdown in the label's size and color.
    let formats: MarkdownFormats = MarkdownFormats::new(Epx(15.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
    let mut blocks: Blocks = Blocks::new();
    read_markdown("Saved **notes.md**.\n\n- one\n- two", &formats, &mut blocks);
    let mut text: RichText = RichText::new();
    blocks.write_rich(&mut text);
    host.rt.set_rich(&mut host.page, title, text.as_rich_str());
    assert_eq!(host.rt.text_of(&host.page, title), Some("Saved notes.md.\n\n• one\n• two"));
    host.rt.set_text(&mut host.page, title, "Paint");
    host.frame(0.0);
    // Code writes Markdown on any Label, and the Label's `Run`s named
    // after the parts format them.
    let notes: NodeId = host.page.find("notes").expect("notes");
    host.rt.set_markdown(&mut host.page, notes, "## Notes\n\nSee [the guide](https://example.com/guide).");
    host.frame(0.0);
    assert_eq!(host.rt.text_of(&host.page, notes), Some("Notes\n\nSee the guide."));
}

fn document_tour(host: &mut Hosted) {
    // A long text: the Document lays out the blocks in its view, and
    // scrolls by itself.
    let readme: NodeId = host.page.find("readme").expect("readme");
    host.rt.set_markdown(&mut host.page, readme, "# Read me\n\nA long text, a block at a time.");
    // A reply that arrives a few words at a time: the new words alone.
    host.rt.append_markdown(&mut host.page, readme, " More words.");
    host.frame(0.0);
    let shows = |host: &Hosted, words: &str| host.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if host.page.rich(*rich).text() == words));
    assert!(shows(host, "A long text, a block at a time. More words."));
    // The reader selects: a tap gives the Document the keyboard, and
    // Ctrl+A selects its whole text. Code reads where the selection
    // starts and ends in the text it wrote, that text as written, and
    // the words as they show (what a copy puts on the clipboard).
    host.tap(readme, 1.0);
    host.input.key(&mut host.page, &mut host.rt, host.kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
    host.frame(0.0);
    let places: std::ops::Range<SourceByte> = host.rt.selected_places(readme).expect("the whole text");
    assert_eq!(places, SourceByte(0)..SourceByte(54));
    assert_eq!(host.rt.selected_source(readme), Some("# Read me\n\nA long text, a block at a time. More words."));
    assert_eq!(host.rt.selected_words(&host.page, readme).as_deref(), Some("Read me\n\nA long text, a block at a time. More words."));
    // Plain text, a log or a file of code: a block a line.
    host.rt.set_text(&mut host.page, readme, "line one\nline two");
    host.frame(0.0);
    assert!(shows(host, "line two"));
    // A text to type in: `editable=true` in the file, or from code.
    host.rt.set_prop(readme, prop::EDITABLE, true);
    host.frame(0.0);
    host.tap(readme, 2.0);
    host.input.key(&mut host.page, &mut host.rt, host.kept.frame(), &FixedAdvance, Key::End, Mods::CTRL);
    host.input.key(&mut host.page, &mut host.rt, host.kept.frame(), &FixedAdvance, Key::Char('!'), Mods::NONE);
    assert_eq!(host.rt.source_of(readme), Some("line one\nline two!"));
    // Code changes it beside the person: one step of undo, and the caret
    // stays at its letter.
    host.rt.mark_saved(readme);
    host.rt.edit_text(&host.page, readme, [(SourceByte(5)..SourceByte(8), "1"), (SourceByte(14)..SourceByte(17), "2")]).expect("places of the text");
    assert_eq!(host.rt.source_of(readme), Some("line 1\nline 2!"));
    assert!(host.rt.is_changed(readme), "since it was saved");
    host.rt.undo(readme);
    assert!(!host.rt.is_changed(readme));
    host.frame(0.0);
}

fn theme_tour(host: &mut Hosted) {
    let title: NodeId = host.page.find("title").expect("title");
    let light = host.kept.look().font_color(&host.page, title);
    host.rt.set_theme_variant(&host.page, "dark"); // "" = back to the defaults
    host.frame(0.0);
    assert_ne!(host.kept.look().font_color(&host.page, title), light);
}

fn locale_tour(host: &mut Hosted, keys: &Keys) {
    // One language: (key, translated text). A key the list leaves out
    // shows its English.
    let title_key: KeyId = keys.get("appTitle").expect("the page names /appTitle");
    let german: Locale = Locale::build(MENU_KEYS, &[(title_key, "Malen")]);
    host.rt.set_locale(Some(Arc::new(german)));
    host.frame(0.0);
    assert_eq!(host.rt.translate("appTitle", "Paint"), "Malen");
    assert_eq!(host.rt.translate("start", "Start"), "Start");
    host.rt.set_locale(None); // the literals as the file wrote them
}

const TASKS: &str = r#"
View tasksPage {
    List picker width=200, height=300, halign=left, valign=top {
        empty { Label text="Nothing to do" }
        repeat tasks as $task by $task.id {
            ListItem row min_height=40 {
                Label title text=$task.title
            }
        }
    }
}
"#;

fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}

fn list_tour() {
    let (page, _) = compile_page(TASKS).expect("the tasks page compiles");
    let mut host: Hosted = Hosted::new(page, 360.0, 640.0);
    let tasks: NodeId = host.page.find("tasks").expect("repeat tasks");
    let picker: NodeId = host.page.find("picker").expect("List picker");

    // The whole collection, every time it changes. Rows are matched by
    // key: a kept key keeps its row.
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
    host.frame(0.0);
    assert_eq!(host.rt.items(&host.page, tasks).len(), 2);

    // Two rows with one key: the whole write is refused, the rows stay.
    let refused = host.rt.set_items(&mut host.page, tasks, &[task(3, "a", false), task(3, "b", false)]);
    assert!(refused.is_err());
    assert_eq!(host.rt.items(&host.page, tasks).len(), 2);

    // A tap on a row: `Change` when the selection changed, then
    // `Activate`, both on the row. Its key says which item it was.
    let first_row: NodeId = host.rt.items(&host.page, tasks)[0];
    for ev in host.tap(first_row, 1.0) {
        match ev.kind {
            EventKind::Change(_) | EventKind::Activate => assert_eq!(host.rt.item_key(&host.page, ev.node), Some(&ItemKey::Int(1))),
            _ => {}
        }
    }
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(1)]);

    // Code writes the selection too: a list of keys, empty to clear.
    host.rt.set_selected(&host.page, picker, &[ItemKey::Int(2)]).expect("key 2 is a row");
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(2)]);
}

fn reload_tour(host: &mut Hosted) {
    // Where the program reads its page files while it runs. A real host
    // names a folder (`Sources::dir("ui")`), which is watched for saves.
    let file: Arc<Mutex<String>> = Arc::new(Mutex::new(MENU.to_string()));
    let read: Arc<Mutex<String>> = file.clone();
    let sources = Sources::read_with(move |name: &str| (name == "menu.gogo").then(|| read.lock().unwrap().clone()));
    // This host compiled its page itself: the reloader takes it over.
    let mut reload = Reloader::files(sources);
    reload.follow(&mut host.page, "menu.gogo");

    // The file is saved with another spacing.
    *file.lock().unwrap() = MENU.replace("spacing=12", "spacing=20");
    reload.mark_changed(); // a watched folder marks its own saves

    // Before the page's next frame:
    match reload.refresh(&mut host.page, &mut host.rt) {
        // The page shows its file again: lay it out anew.
        Ok(true) => {
            host.frame(0.0);
        }
        // Nothing was saved, or the `hot-reload` feature is off.
        Ok(false) => {}
        // The save cannot be shown: the page on screen stays.
        Err(why) => eprintln!("{why}"),
    }
    // With the feature off the calls above did nothing.
    if reload.is_on() {
        let menu: NodeId = host.page.find("menu").expect("menu");
        assert_eq!(host.kept.look().get(&host.page, menu, prop::SPACING), Some(Epx(20.0)));
    }
}

const SAFE: &str = r#"
View safePage {
    Layers content margin=safe {
        Label corner text="x", halign=left, valign=top
    }
}
"#;

fn safe_tour() {
    let (page, _) = compile_page(SAFE).expect("the safe page compiles");
    let mut host: Hosted = Hosted::new(page, 360.0, 640.0);
    let corner: NodeId = host.page.find("corner").expect("corner");
    // The screen's insets in epx: left, top, right, bottom.
    host.rt.safe = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
    host.rt.dirty = true; // a plain field: say that the page must lay out again
    host.frame(0.0);
    assert_eq!(host.kept.rects()[corner.index()].y, Epx(24.0));
}

/// A vertical fader: the value follows y over the track, bottom = min.
#[derive(Default)]
struct VFader;

static VFADER: BehaviorSpec = BehaviorSpec { name: "vfader", slots: &["track"], keys: KEYS_ARROWS, payload: Payload::Number };

impl VFader {
    fn apply(cx: &mut Cx, y: Epx) {
        let track = cx.slot(0); // the spec's slot order
        cx.set_fraction((track.y + track.h - y) / track.h); // snaps to step=, clamps
    }
}

impl Behavior for VFader {
    fn spec(&self) -> &'static BehaviorSpec {
        &VFADER
    }
    fn began(&mut self, cx: &mut Cx, at: PointEpx) -> Claim {
        Self::apply(cx, at.y);
        Claim::Take
    }
    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        Self::apply(cx, at.y);
    }
    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        match action {
            KeyAction::Increment => cx.set_value(cx.value() + cx.key_step()),
            KeyAction::Decrement => cx.set_value(cx.value() - cx.key_step()),
            _ => return false, // Home/End: not ours
        }
        true
    }
}

const VOLUME: &str = r#"
widget Vol $value=5, $min=0, $max=10, $step=0 {
    behavior vfader by $value in $min..$max, key_unit=10%
    state_builtin focused, held
    keys home_end
    Layers width=40, height=200 { slot track width=fill, height=fill { Rectangle color=gray } }
}
View volumePage {
    Vol volume halign=left, valign=top
}
"#;

fn behavior_tour() {
    // The compiler checks the `.gogo` text against the spec (slots, keys).
    let options = CompileOptions { behaviors: &[VFADER], ..CompileOptions::default() };
    let compiled: Compiled = compile_with(VOLUME, &|_| None, options);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut host: Hosted = Hosted::new(compiled.page, 360.0, 640.0);
    // While the program runs, the page's Input finds the behavior by name.
    host.input.register(Box::new(VFader));

    let volume: NodeId = host.page.find("volume").expect("Vol volume");
    let mut events: EventList = host.touch(Phase::Down, Epx(20.0), Epx(150.0), 1.0);
    events.extend(host.touch(Phase::Up, Epx(20.0), Epx(150.0), 1.1));
    let change = events.iter().find_map(|ev| if let EventKind::Change(Value::VNum(v)) = ev.kind { Some((ev.node, v)) } else { None });
    // The track is 200 tall and y = 150 is a quarter of the way up: 2.5 of 0..10.
    assert_eq!(change, Some((volume, 2.5)), "{events:?}");
    // The change is on the Vol's root, and the line that places it wires
    // no signal: it names no handler of the page.
    let ev: &Event = events.iter().find(|ev| matches!(ev.kind, EventKind::Change(_))).expect("a change");
    assert_eq!(host.page.handler_name(ev), None);
}

/// A page with two boxes the program's code draws: a photo it hands
/// over, and the points it writes as draw commands.
const BOARD: &str = r#"
View scorePage {
    Layers width=fill, height=fill {
        Surface photo draw=picture, fit=cover, width=fill, height=fill
        Surface score draw=commands, width=120, height=32, halign=right, valign=top
    }
}
"#;

/// Writes the draw commands of each Surface gogo asks for. Here that is
/// the one that shows the points: a dark plate and a text, in the
/// Surface's own space, where (0, 0) is its top left corner.
fn write_surfaces(host: &mut Hosted, points: u32) {
    while let Some(ask) = host.rt.next_surface_to_draw() {
        let mut out: SurfaceCommands = host.page.write_surface(ask);
        let whole: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: out.width(), h: out.height() };
        out.draw(Draw::Quad { rect: whole, color: Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0x80]), corner: Epx(6.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        let text: StrId = out.text(&format!("{points} points"));
        out.draw(Draw::Text { rect: whole, text, key: NO_KEY, font_size: Epx(16.0), color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), halign: TextAlign::Center, valign: TextAlign::Center, wrap: false, font: NO_STR, clip: gogo_ui::ClipText::NoClip });
    }
}

fn surface_tour() {
    let (page, _) = compile_page(BOARD).expect("the board compiles");
    let mut host: Hosted = Hosted::new(page, 360.0, 640.0);
    // A page compiled while the program runs finds its Surfaces by name.
    // A built page has them in `NAMES`, each with its type.
    let photo: PictureSurface = PictureSurface::find(&host.page, "photo").expect("photo");
    let score: CommandSurface = CommandSurface::find(&host.page, "score").expect("score");

    // `draw=picture`: a key of the host's picture table. The host hands
    // its renderer the texture under the same key.
    let picture: ImageKey = ImageKey::new(7);
    host.rt.set_picture(photo, picture);

    // `draw=commands`: gogo asks when the Surface first shows.
    host.frame(0.0);
    write_surfaces(&mut host, 3);
    assert_eq!(host.page.surface_commands(score).len(), 2);
    // Nothing changed: the next frame asks for nothing.
    host.frame(0.016);
    assert!(host.rt.next_surface_to_draw().is_none());
    // The points changed: say so, and the next frame asks again.
    host.rt.surface_changed(&mut host.page, score);
    host.frame(0.016);
    write_surfaces(&mut host, 4);
    assert_eq!(host.page.str(match host.page.surface_commands(score)[1] {
        Draw::Text { text, .. } => text,
        _ => NO_STR,
    }), "4 points");
    // The page's own list holds the photo, and the place of the points.
    assert!(host.draws.iter().any(|d| matches!(d, Draw::Image { image, .. } if *image == picture)));
    assert!(host.draws.iter().any(|d| matches!(d, Draw::Surface { surface, .. } if *surface == score)));
}

const GROUND: &str = r#"
View page {
    Layers width=fill, height=fill {
        Panel ground width=fill, height=fill, interactive=true,
            on:pointer_multi=ground_fingers
    }
}
"#;

/// The fingers down on one box, and the zoom two of them made.
pub struct Fingers {
    /// Each finger that is down: its id and its place in the box.
    pub down: Vec<(u64, PointEpx)>,
    pub zoom: f32,
}

impl Fingers {
    /// Takes one `Pointer` event of a box with `on:pointer_multi=`.
    pub fn sample(&mut self, phase: Phase, sample: PointerSample) {
        let spread_before: Option<Epx> = self.spread();
        match phase {
            Phase::Down => self.down.push((sample.finger, sample.at)),
            Phase::Move => {
                if let Some(finger) = self.down.iter_mut().find(|finger| finger.0 == sample.finger) {
                    *finger = (sample.finger, sample.at);
                }
            }
            Phase::Up | Phase::Cancel => self.down.retain(|finger| finger.0 != sample.finger),
        }
        // Two fingers that moved apart or together: a zoom.
        if let (Phase::Move, Some(before), Some(now)) = (phase, spread_before, self.spread()) {
            self.zoom *= now / before;
        }
    }

    /// Distance between the fingers, while exactly two are down.
    fn spread(&self) -> Option<Epx> {
        match self.down[..] {
            [(_, a), (_, b)] => Some(a.distance_to(b)),
            _ => None,
        }
    }
}

fn fingers_tour() {
    let (page, _) = compile_page(GROUND).expect("the ground compiles");
    let mut host: Hosted = Hosted::new(page, 360.0, 640.0);
    let mut fingers: Fingers = Fingers { down: Vec::new(), zoom: 1.0 };
    // Two fingers 100 epx apart, then the second moves to 200 epx away.
    let touches: [(Phase, f32, f32, u64); 5] = [(Phase::Down, 100.0, 300.0, 1), (Phase::Down, 200.0, 300.0, 2), (Phase::Move, 300.0, 300.0, 2), (Phase::Up, 300.0, 300.0, 2), (Phase::Up, 100.0, 300.0, 1)];
    for (phase, x, y, id) in touches {
        let events: EventList = host.input.touch(&host.page, &mut host.rt, host.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx::new(x, y), t: 0.0, id, ..Touch::PLAIN });
        for ev in &events {
            if let EventKind::Pointer(phase, sample) = ev.kind {
                assert_eq!(host.page.handler_name(ev), Some("ground_fingers"));
                fingers.sample(phase, sample);
            }
        }
    }
    assert_eq!(fingers.zoom, 2.0);
    assert!(fingers.down.is_empty());
}

/// Runs every piece above. The docs test calls it.
pub fn tour() {
    let (page, keys) = compile_page(MENU).expect("the menu compiles");
    assert_eq!(keys.names, MENU_KEYS.iter().map(|(name, _)| name.to_string()).collect::<Vec<String>>(), "MENU_KEYS lists the page's keys in id order");
    let mut host: Hosted = Hosted::new(page, 360.0, 640.0);
    host.frame(1.0); // let the entrance finish
    events_tour(&mut host);
    anim_tour(&mut host);
    arrangement_tour(&mut host);
    writes_tour(&mut host);
    rich_tour(&mut host);
    markdown_tour(&mut host);
    document_tour(&mut host);
    theme_tour(&mut host);
    locale_tour(&mut host, &keys);
    reload_tour(&mut host);
    list_tour();
    safe_tour();
    behavior_tour();
    surface_tour();
    fingers_tour();
    assert!(compile_page("View v { Label a no_such_word=1 }").is_none());
}
