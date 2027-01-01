//! A task's box in Markdown (`- [ ]`, `- [x]`): a box gogo draws in its
//! letter's place, so it shows in any font, while a copy gives its letter
//! (docs/todo-richtext.md, RT22).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::markdown::{MarkdownFormats, read_markdown};
use gogo_ui::rich::{RichStr, RichText};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Blocks, Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, EventKind, EventList, Input, KeptFrame, Key, LineBox, Mods, NodeId, Page, Phase, PointEpx, SizeEpx, TaskMark, TaskToggle, Touch, compile, has_errors};
use gogo_ui::emit::emit_rust;

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn formats() -> MarkdownFormats {
    MarkdownFormats::new(Epx(15.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020))
}

/// A task keeps its letter in the blocks, "☑" or "☐", and any writer
/// shows a box in its place: a square 0.8 of the text's size, marked to
/// stand at the middle of its line's letters, with the task's mark.
///
/// Red when a task's box is written as its letter (a font with no ☐ shows
/// an empty box), loses its mark, or the blocks lose its letter.
#[test]
fn a_task_is_a_box_in_its_line_and_its_letter_in_the_blocks() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("- [x] a task done\n- [ ] a task to do", &formats(), &mut blocks);
    assert_eq!(blocks.len(), 2);
    assert_eq!((blocks.block(0).1.text(), blocks.block(1).1.text()), ("☑ a task done", "☐ a task to do"));
    let mut out: RichText = RichText::new();
    for (index, mark, words) in [(0, TaskMark::Done, "a task done"), (1, TaskMark::ToDo, "a task to do")] {
        for is_with_pictures in [false, true] {
            if is_with_pictures {
                blocks.write_block_with(index, &mut out, &|_| None);
            } else {
                blocks.write_block(index, &mut out);
            }
            let rich: RichStr<'_> = out.as_rich_str();
            assert_eq!(rich.text(), format!("\u{FFFC} {words}"));
            let line_box: LineBox = rich.boxes()[0];
            assert_eq!((line_box.at, line_box.task, line_box.size, line_box.corner, line_box.is_centered), (0, Some(mark), SizeEpx::new(12.0, 12.0), Epx(2.4), true));
            assert!(!line_box.is_node() && !line_box.is_picture(), "a task's box holds no node and no picture");
        }
    }
}

/// A Document's tasks are drawn as boxes with no bullet before them, a
/// plain item keeps its bullet, and a copy of the tasks gives each one's
/// letter: "☑ a task done".
///
/// Red when a Document draws a task's letter or a bullet before its box,
/// or a copy gives the box's U+FFFC.
#[test]
fn a_documents_tasks_show_as_boxes_and_copy_as_letters() {
    let c = compile(
        r#"
View v {
    Column col valign=top {
        Document doc height=400, font_size=20
    }
}
"#,
        &|_| None,
    );
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let mut page: Page = c.page;
    let mut rt: Runtime = Runtime::new(&page);
    let mut input: Input = Input::new();
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    let doc: NodeId = page.find("doc").expect("the Document");
    rt.set_markdown(&mut page, doc, "Tasks:\n\n- [x] a task done\n- [ ] a task to do\n- a note");
    let mut now: f64 = 0.0;
    let frame = |page: &mut Page, rt: &mut Runtime, input: &mut Input, kept: &mut KeptFrame, draws: &mut Vec<Draw>| {
        input.tick(page, rt, kept.frame(), 0.0);
        rt.tick(page, 0.0);
        kept.frame_retained(rt, page, VIEW, &FixedAdvance, draws, None);
    };
    frame(&mut page, &mut rt, &mut input, &mut kept, &mut draws);
    let marks: Vec<(String, Option<TaskMark>)> = draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::RichText { rich, .. } => {
                let rich: RichStr<'_> = page.rich(*rich);
                Some((rich.text().to_string(), rich.boxes().first().and_then(|line_box| line_box.task)))
            }
            _ => None,
        })
        .collect();
    let shown = |words: &str, mark: Option<TaskMark>| (words.to_string(), mark);
    assert_eq!(marks, vec![shown("Tasks:", None), shown("\u{FFFC} a task done", Some(TaskMark::Done)), shown("\u{FFFC} a task to do", Some(TaskMark::ToDo)), shown("•", None), shown("a note", None)]);
    // A double press on `Tasks:` puts the Document in charge of the keys,
    // then Ctrl+A picks all of it.
    for after in [1.0, 0.1] {
        for (phase, wait) in [(gogo_ui::Phase::Down, after), (gogo_ui::Phase::Up, 0.01)] {
            now += wait;
            input.touch(&page, &mut rt, kept.frame(), &FixedAdvance, Touch::mouse(phase, PointEpx { x: Epx(5.0), y: Epx(5.0) }, now, gogo_ui::Buttons::PRIMARY));
            frame(&mut page, &mut rt, &mut input, &mut kept, &mut draws);
        }
    }
    input.key(&mut page, &mut rt, kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
    frame(&mut page, &mut rt, &mut input, &mut kept, &mut draws);
    assert_eq!(input.selected_text(&page, &rt).as_deref(), Some("Tasks:\n\n☑ a task done\n☐ a task to do\na note"));
}

/// A Label's Markdown shows a task's box with no bullet before it, as a
/// Document does; a plain item keeps its bullet.
///
/// Red when a Label writes a bullet before a task's box.
#[test]
fn a_labels_tasks_show_with_no_bullet() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("- [x] a task done\n- a note", &formats(), &mut blocks);
    let mut out: RichText = RichText::new();
    blocks.write_rich(&mut out);
    let rich: RichStr<'_> = out.as_rich_str();
    assert_eq!(rich.text(), "\u{FFFC} a task done\n• a note");
    assert_eq!(rich.boxes().iter().map(|line_box| line_box.task).collect::<Vec<_>>(), vec![Some(TaskMark::Done)]);
}

/// A text theme's `task` line names the style of its tasks' Checks: the
/// build makes one hidden Check for each style named, which a theme that
/// one it starts from it shares, and gogo's for a theme with none. Each template
/// is a node of the page that never shows.
///
/// Red when the `task` line's style is dropped, a theme does not take its
/// parent's, or a template shows.
#[test]
fn a_text_themes_task_style_makes_the_checks_template() {
    let c = compile(
        r#"
style TaskCheck for=Check, background=#FF0000
text_theme Reader {
    task .TaskCheck size=14
}
text_theme Night .Reader {
    h1 font_weight=regular
}
text_theme Plain {
    h1 font_weight=regular
}
View v {
    Document doc height=100
}
"#,
        &|_| None,
    );
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let mut page: Page = c.page;
    // Out of the page's nodes until a text holds a task: the View and
    // its Document are all a frame walks.
    assert!(page.task_templates.is_empty());
    assert_eq!((page.nodes.len(), page.task_tail.nodes.len()), (2, 2), "gogo's and Reader's wait beside the page");
    let template_of = |name: &str| page.text_themes.iter().find(|theme| page.str(theme.name) == name).expect("the text theme").task_template;
    assert_eq!((template_of("Reader"), template_of("Night"), template_of("Plain")), (1, 1, 0));
    assert!(page.attach_task_tail(), "the first task brings them in");
    assert!(!page.attach_task_tail(), "once");
    assert_eq!((page.nodes.len(), page.task_templates.len()), (4, 2));
    let reader: NodeId = page.task_templates[1];
    assert_eq!(page.nodes[reader].kind, gogo_ui::Kind::Check);
    assert_eq!(page.prop(reader, gogo_ui::PropKey::Background), Some(gogo_ui::Value::VColor(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000))), "the template wears the style");
    let runtime: Runtime = Runtime::new(&page);
    let kept: KeptFrame = KeptFrame::fresh(&page, gogo_ui::runtime::resolve(&page, &runtime), VIEW, &FixedAdvance);
    let draws: Vec<Draw> = gogo_ui::draw::draw(&page, kept.frame());
    assert!(!draws.iter().any(|draw| matches!(draw, Draw::Quad { color, .. } if *color == Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000))), "a template never shows");
}

/// A `task` line names one style, one the file declares, for a Check:
/// each refusal points at the `task` line.
///
/// Red when a second style, an unknown one or one for another kind
/// builds, or its error points elsewhere.
#[test]
fn a_task_lines_style_is_one_the_file_declares_for_a_check() {
    let codes = |src: &str| -> Vec<(String, u32)> { compile(src, &|_| None).diags.iter().filter(|diag| diag.code.starts_with('G')).map(|diag| (diag.code.to_string(), diag.line)).collect() };
    let page = |task: &str| format!("style A for=Check, background=#FF0000\nstyle B for=Check, background=#00FF00\nstyle S for=Slider, background=#0000FF\ntext_theme Reader {{\n    {task}\n}}\nView v {{\n    Document doc\n}}\n");
    let at_task_line = |code: &str| vec![(code.to_string(), 5)];
    assert_eq!(codes(&page("task .A .B")), at_task_line("G6009"));
    assert_eq!(codes(&page("task .Nope")), at_task_line("G5002"));
    assert_eq!(codes(&page("task .S")), at_task_line("G3006"));
    assert!(codes(&page("task .A size=14")).is_empty());
}

/// A Label and the frame it is drawn in, for a test of its Markdown's
/// tasks.
struct LabelFx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
}

impl LabelFx {
    fn new(src: &str) -> LabelFx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt: Runtime = Runtime::new(&c.page);
        let mut fx: LabelFx = LabelFx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new() };
        fx.frame();
        fx
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.0);
        self.rt.tick(&mut self.page, 0.0);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    /// The nodes the task boxes of `name`'s text hold, in order.
    fn task_nodes(&self, name: &str) -> Vec<NodeId> {
        let rich: RichStr<'_> = self.rt.rich_of(&self.page, self.page.find(name).expect("the Label")).expect("a rich text");
        rich.boxes().iter().filter(|line_box| line_box.task.is_some()).map(|line_box| line_box.node).collect()
    }
}

const LABEL_PAGE: &str = r#"
theme {
    accent = #2060FF
}
View v {
    Column col valign=top, halign=left {
        Label notes width=300, font_size=20, font_color=#202020
    }
}
"#;

/// A Label's Markdown tasks are Checks: each task's box in the line
/// holds a Check the box's size (0.8 of the text's), checked as its task
/// is done, drawn with the native look: a checked one's check mark, an
/// unchecked one's box edged in the text's color.
///
/// Red when a task's box holds no Check, a Check is not where its box
/// is, or a Check's side is not its task's.
#[test]
fn a_labels_tasks_are_checks_in_their_lines() {
    let mut fx: LabelFx = LabelFx::new(LABEL_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [x] done\n- [ ] to do");
    fx.frame();
    let checks: Vec<NodeId> = fx.task_nodes("notes");
    assert_eq!(checks.len(), 2, "a Check for each task");
    assert!(checks.iter().all(|check| fx.page.nodes[*check].kind == gogo_ui::Kind::Check));
    let rects: &[RectEpx] = fx.kept.frame().rects();
    let label: RectEpx = rects[notes.index()];
    for check in &checks {
        let at: RectEpx = rects[check.index()];
        assert_eq!((at.w, at.h), (Epx(16.0), Epx(16.0)), "the box's size");
        assert!(at.x >= label.x && at.right() <= label.right() && at.y >= label.y && at.bottom() <= label.bottom(), "in the Label: {at:?} in {label:?}");
    }
    let marks: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| match draw {
        Draw::Mark { rect, .. } => Some(*rect),
        _ => None,
    }).collect();
    assert_eq!(marks, vec![rects[checks[0].index()]], "the done task's Check alone is checked");
    let edged: bool = fx.draws.iter().any(|draw| matches!(draw, Draw::Quad { rect, border_color, .. } if *rect == rects[checks[1].index()] && *border_color == Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020)));
    assert!(edged, "the task to do: a box edged in the text's color");
}

impl LabelFx {
    /// The rects of the check marks drawn.
    fn marks(&self) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| match draw {
            Draw::Mark { rect, .. } => Some(*rect),
            _ => None,
        }).collect()
    }

    /// The plates drawn in `color`.
    fn plates_in(&self, color: u32) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| match draw {
            Draw::Quad { rect, color: drawn, .. } if *drawn == Color_Straight_Srgb_4xU8_RGBA::opaque(color) => Some(*rect),
            _ => None,
        }).collect()
    }
}

/// A Label's Checks follow its Markdown as code writes it again: a task
/// ticked in the text shows checked in the next frame, a text with fewer
/// tasks hides the Checks past them, and plain text hides them all.
///
/// Red when a Check keeps an old task's side, or a Check past the text's
/// tasks still shows.
#[test]
fn a_labels_checks_follow_its_markdown() {
    let mut fx: LabelFx = LabelFx::new(LABEL_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [x] done\n- [ ] to do");
    fx.frame();
    let checks: Vec<NodeId> = fx.task_nodes("notes");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] done\n- [x] to do");
    fx.frame();
    assert_eq!(fx.task_nodes("notes"), checks, "the same Checks, task by task");
    assert_eq!(fx.marks(), vec![fx.kept.frame().rects()[checks[1].index()]], "the second task is ticked now");
    fx.rt.set_markdown(&mut fx.page, notes, "- [x] alone");
    fx.frame();
    assert_eq!(fx.task_nodes("notes"), vec![checks[0]]);
    assert_eq!(fx.marks().len(), 1, "one Check shows");
    assert!(fx.plates_in(0x2060FF).len() == 1, "one accent box: the second Check hides");
    fx.rt.set_text(&mut fx.page, notes, "plain");
    fx.frame();
    assert!(fx.marks().is_empty() && fx.plates_in(0x2060FF).is_empty(), "plain text shows no Check");
}

/// A text theme's `task` line restyles its tasks' Checks, and a page's
/// `theme { Check … }` reaches them as it reaches every Check; a theme
/// variant that picks another text theme shows that one's Checks in the
/// frame it turns.
///
/// Red when a task's Check does not wear its text theme's style, or a
/// variant shows the other theme's Checks a frame late.
#[test]
fn a_tasks_check_wears_its_text_themes_style() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
style RedCheck for=Check, background=#FF0000
style GreenCheck for=Check, background=#00FF00
text_theme Reader {
    task .RedCheck
}
text_theme Night {
    task .GreenCheck
}
theme {
    text_theme = Reader
}
theme dark {
    text_theme = Night
}
View v {
    Column col valign=top, halign=left {
        Label notes width=300, font_size=20
    }
}
"#,
    );
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] one\n- [x] two");
    fx.frame();
    let red: Vec<RectEpx> = fx.plates_in(0xFF0000);
    assert_eq!(red.len(), 2, "both tasks' Checks wear Reader's style: {red:?}");
    assert!(fx.plates_in(0x00FF00).is_empty());
    fx.rt.set_theme_variant(&fx.page, "dark");
    fx.frame();
    assert_eq!(fx.plates_in(0x00FF00).len(), 2, "Night's Checks, in the frame the variant turns");
    assert!(fx.plates_in(0xFF0000).is_empty(), "Reader's Checks hide");
}

/// Each drawn block whose words hold a task's Check, with its rect, and
/// the rect of that Check: (block's words, Check's node, Check's rect).
fn drawn_task_checks(fx: &LabelFx) -> Vec<(RectEpx, NodeId, RectEpx)> {
    let rects: &[RectEpx] = fx.kept.frame().rects();
    fx.draws
        .iter()
        .filter_map(|draw| match draw {
            Draw::RichText { rich, rect, .. } => {
                let line_box = fx.page.rich(*rich).boxes().iter().find(|line_box| line_box.task.is_some()).copied()?;
                (line_box.node != gogo_ui::NO_NODE).then(|| (*rect, line_box.node, rects[line_box.node.index()]))
            }
            _ => None,
        })
        .collect()
}

/// A Document's tasks are Checks too: each shown block's task box holds
/// one, placed where its box is, and the Checks follow the text as it
/// scrolls; a block scrolled out of view takes its Check with it.
///
/// Red when a Document's task shows no Check, a Check stays where the
/// text was before a scroll, or a Check of a block out of view still
/// shows.
#[test]
fn a_documents_tasks_are_checks_that_scroll_with_its_text() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
theme {
    accent = #2060FF
}
View v {
    Column col valign=top, halign=left {
        Document doc width=300, height=200, font_size=20
    }
}
"#,
    );
    let doc: NodeId = fx.page.find("doc").expect("the Document");
    let markdown: String = (0..40).map(|at| format!("- [{}] task {at}", if at % 2 == 0 { "x" } else { " " })).collect::<Vec<String>>().join("\n");
    fx.rt.set_markdown(&mut fx.page, doc, &markdown);
    fx.frame();
    let before: Vec<(RectEpx, NodeId, RectEpx)> = drawn_task_checks(&fx);
    assert!(before.len() >= 6, "a Check for each task in view: {before:?}");
    for (words, check, at) in &before {
        assert_eq!(fx.page.nodes[check.index()].kind, gogo_ui::Kind::Check);
        assert_eq!((at.x, at.w, at.h), (words.x, Epx(16.0), Epx(16.0)), "at its box, the box's size");
        assert!(at.y >= words.y && at.bottom() <= words.bottom(), "in its line: {at:?} in {words:?}");
    }
    let document: RectEpx = fx.kept.frame().rects()[doc.index()];
    let marks: usize = fx.draws.iter().filter(|draw| matches!(draw, Draw::Mark { rect, .. } if rect.bottom() > document.y && rect.y < document.bottom())).count();
    assert!(marks >= 3, "the done tasks in view are checked: {marks}");
    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(300.0) });
    fx.frame();
    let after: Vec<(RectEpx, NodeId, RectEpx)> = drawn_task_checks(&fx);
    assert!(!after.is_empty());
    for (words, _, at) in &after {
        assert_eq!(at.x, words.x);
        assert!(at.y >= words.y && at.bottom() <= words.bottom(), "the Check moved with its line: {at:?} in {words:?}");
    }
    let first_check: NodeId = before[0].1;
    assert!(!after.iter().any(|(_, check, _)| *check == first_check), "the first task scrolled out");
    let drawn_first: bool = fx.draws.iter().any(|draw| matches!(draw, Draw::Quad { rect, .. } if *rect == fx.kept.frame().rects()[first_check.index()]));
    assert!(!drawn_first, "the first task's Check no longer shows");
}

impl LabelFx {
    /// A tap at the middle of `rect`, a frame after it.
    fn tap(&mut self, rect: RectEpx, id: u64) -> EventList {
        let at: PointEpx = PointEpx { x: rect.x + rect.w * 0.5, y: rect.y + rect.h * 0.5 };
        let mut events: EventList = self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase: Phase::Down, at, id, t: id as f64, ..Touch::PLAIN });
        self.frame();
        events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase: Phase::Up, at, id, t: id as f64 + 0.1, ..Touch::PLAIN }));
        self.frame();
        events
    }
}

/// The `task_toggle`s among `events`, with the node each was on.
fn task_toggles(events: &EventList) -> Vec<(NodeId, TaskToggle)> {
    events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::TaskToggle(toggle) => Some((event.node, toggle)),
            _ => None,
        })
        .collect()
}

const TICKED_PAGE: &str = r#"
theme {
    accent = #2060FF
}
View v {
    Column col valign=top, halign=left {
        Label notes width=300, font_size=20, on:task_toggle=ticked
    }
}
"#;

/// A tap on a task's Check flips it and sends the Label's
/// `on:task_toggle=` handler the task: its place among the text's tasks,
/// its new side, and the byte of its mark in the Markdown; the Check
/// sends no `change` or `activate` of its own.
///
/// Red when a tap on a task's Check reaches no handler, names another
/// task or mark, or the Check speaks for itself.
#[test]
fn a_tap_on_a_tasks_check_reaches_its_texts_task_toggle() {
    let mut fx: LabelFx = LabelFx::new(TICKED_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    let markdown: &str = "Today:\n\n- [x] done\n- [ ] to do";
    fx.rt.set_markdown(&mut fx.page, notes, markdown);
    fx.frame();
    let checks: Vec<NodeId> = fx.task_nodes("notes");
    let rect: RectEpx = fx.kept.frame().rects()[checks[1].index()];
    let events: EventList = fx.tap(rect, 1);
    let at: u32 = markdown.find("[ ]").expect("the second task's mark") as u32;
    assert_eq!(task_toggles(&events), vec![(notes, TaskToggle { index: 1, is_done: true, at })]);
    let ticked: bool = events.iter().any(|event| matches!(event.kind, EventKind::TaskToggle(_)) && matches!(event.action, Some(gogo_ui::page::Action::Named(id)) if fx.page.str(id) == "ticked"));
    assert!(ticked, "the Label's handler hears it");
    assert!(!events.iter().any(|event| event.node == checks[1]), "the Check sends nothing of its own: {events:?}");
    assert_eq!(fx.marks().len(), 2, "the tapped Check shows checked");
    // Code writes the tick into its text: the Checks follow it.
    let mut text: String = markdown.to_string();
    let toggle: TaskToggle = task_toggles(&events)[0].1;
    assert!(toggle.write_into(&mut text));
    assert_eq!(text, "Today:\n\n- [x] done\n- [x] to do");
    fx.rt.set_markdown(&mut fx.page, notes, &text);
    fx.frame();
    let events: EventList = fx.tap(fx.kept.frame().rects()[checks[0].index()], 2);
    assert_eq!(task_toggles(&events), vec![(notes, TaskToggle { index: 0, is_done: false, at: markdown.find("[x]").expect("the first task's mark") as u32 })]);
}

/// A task's Check of a text whose Label or Document hears no
/// `on:task_toggle=` takes no tap: the tap reaches the words under it,
/// and the Check keeps its task's side.
///
/// Red when a read-only text's Check flips, or sends an event.
#[test]
fn a_tasks_check_takes_no_tap_with_no_task_toggle() {
    let mut fx: LabelFx = LabelFx::new(LABEL_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] to do");
    fx.frame();
    let check: NodeId = fx.task_nodes("notes")[0];
    let events: EventList = fx.tap(fx.kept.frame().rects()[check.index()], 1);
    assert!(task_toggles(&events).is_empty() && !events.iter().any(|event| event.node == check), "{events:?}");
    assert!(fx.marks().is_empty(), "the Check stays unchecked");
}

/// A tap on a Document's task's Check, after a scroll, reaches the
/// Document's `on:task_toggle=` with the task's place in the whole text.
///
/// Red when a Document's task Check takes no tap, or names the task's
/// place among the blocks in view.
#[test]
fn a_documents_task_check_is_tapped_where_it_shows() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
View v {
    Column col valign=top, halign=left {
        Document doc width=300, height=200, font_size=20, on:task_toggle=ticked
    }
}
"#,
    );
    let doc: NodeId = fx.page.find("doc").expect("the Document");
    let markdown: String = (0..40).map(|at| format!("- [ ] task {at}")).collect::<Vec<String>>().join("\n");
    fx.rt.set_markdown(&mut fx.page, doc, &markdown);
    fx.frame();
    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(300.0) });
    fx.frame();
    let (_, check, rect): (RectEpx, NodeId, RectEpx) = drawn_task_checks(&fx)[0];
    let toggles: Vec<(NodeId, TaskToggle)> = task_toggles(&fx.tap(rect, 1));
    assert_eq!(toggles.len(), 1, "one tap, one task");
    let (on, toggle): (NodeId, TaskToggle) = toggles[0];
    assert_eq!(on, doc);
    assert!(toggle.index > 5, "a task scrolled into view: {toggle:?}");
    assert!(toggle.is_done);
    assert_eq!(&markdown[toggle.at as usize..], &markdown[markdown.find(&format!("[ ] task {}", toggle.index)).expect("its line")..]);
    assert!(fx.rt.has(check, gogo_ui::runtime::SELECTED), "the tapped Check shows checked");
}

/// `TaskToggle::write_into` ticks or unticks the task's mark, and
/// writes nothing into a text with no mark at its byte.
///
/// Red when it writes past a mark, or into a text the tap was not on.
#[test]
fn a_task_toggle_writes_its_side_into_its_text() {
    let mut text: String = "- [ ] a\n- [X] b".to_string();
    assert!(TaskToggle { index: 0, is_done: true, at: 2 }.write_into(&mut text));
    assert!(TaskToggle { index: 1, is_done: false, at: 10 }.write_into(&mut text));
    assert_eq!(text, "- [x] a\n- [ ] b");
    assert!(!TaskToggle { index: 0, is_done: true, at: 0 }.write_into(&mut text), "no mark at byte 0");
    assert!(!TaskToggle { index: 0, is_done: true, at: 40 }.write_into(&mut text), "past the text");
    assert_eq!(text, "- [x] a\n- [ ] b", "unchanged");
}

/// `on:task_toggle=` is a Label's and a Document's word, and a build's
/// named handler carries the task tapped (`TaskToggle`).
///
/// Red when another kind takes the line, or the build's handler drops
/// the task.
#[test]
fn task_toggle_is_a_texts_and_its_handler_carries_the_task() {
    let button = compile("View v { Button b text=\"x\", on:task_toggle=ticked }", &|_| None);
    assert!(button.diags.iter().any(|diag| diag.code == "G0072"), "{:#?}", button.diags);
    let label = compile(TICKED_PAGE, &|_| None);
    let rust: String = emit_rust(&label.page, "notes_page").expect("emits");
    assert!(rust.contains("Ticked(gogo_ui::TaskToggle)"), "{rust}");
    assert!(rust.contains("gogo_ui::EventKind::TaskToggle(v) => Some(Handler::Ticked(*v))"), "{rust}");
}

impl LabelFx {
    /// A frame `dt_sec` after the last.
    fn frame_after(&mut self, dt_sec: f32) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt_sec);
        self.rt.tick(&mut self.page, dt_sec);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    /// Where the Check of the first task of `host`'s text sits from the
    /// host's corner.
    fn first_check_from(&self, host: NodeId) -> (Epx, Epx) {
        let rects: &[RectEpx] = self.kept.frame().rects();
        let check: NodeId = self.rt.task_check(host, 0).expect("the first task's Check shows");
        (rects[check.index()].x - rects[host.index()].x, rects[check.index()].y - rects[host.index()].y)
    }
}

/// A task's Check stays in its line while its Label or its Document
/// glides: a flip of a widget's arrangement moves the text, and its
/// Checks move with it in every frame of the glide.
///
/// Red when a Check jumps to where its text will land while the text is
/// still on its way.
#[test]
fn a_tasks_check_glides_with_its_text() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
widget Notes {
    arrangement moved
    transition any -> moved duration=1
    when moved { box.margin_left = 100 }
    Column box halign=left, valign=top {
        Label notes width=300, font_size=20
        Document doc width=300, height=200, font_size=20
    }
}
View v {
    Notes n
}
"#,
    );
    let notes: NodeId = fx.page.find("n/notes").expect("the Label");
    let doc: NodeId = fx.page.find("n/doc").expect("the Document");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] one\n- [x] two");
    fx.rt.set_markdown(&mut fx.page, doc, "- [ ] three\n- [x] four");
    fx.frame();
    let (label_at, doc_at) = (fx.first_check_from(notes), fx.first_check_from(doc));
    let label_x: Epx = fx.kept.frame().rects()[notes.index()].x;
    let moved = fx.page.widget_arrangement(fx.page.find("n").expect("the widget"), "moved").expect("its arrangement");
    fx.rt.go_in_id(fx.page.find("n").expect("the widget"), moved);
    for _ in 0..30 {
        fx.frame_after(1.0 / 60.0);
        let near = |(x, y): (Epx, Epx), (to_x, to_y): (Epx, Epx)| (x.0 - to_x.0).abs() < 0.01 && (y.0 - to_y.0).abs() < 0.01;
        assert!(near(fx.first_check_from(notes), label_at), "the Label's Check, in its line: {:?}, was {label_at:?}", fx.first_check_from(notes));
        assert!(near(fx.first_check_from(doc), doc_at), "the Document's Check, in its line: {:?}, was {doc_at:?}", fx.first_check_from(doc));
    }
    let half_way: Epx = fx.kept.frame().rects()[notes.index()].x;
    assert!(half_way > label_x + Epx(10.0) && half_way < label_x + Epx(90.0), "the Label is on its way: {label_x:?} to {half_way:?}");
}

/// The hidden Checks join a page's nodes at its first task, after the
/// rows a repeat has added since the build, and work from there: a
/// task's Check wears its text theme's style, its `when selected` look
/// and all.
///
/// Red when a page with no task holds a hidden Check among its nodes,
/// or a Check made after a repeat's rows loses its style's `when`.
#[test]
fn the_hidden_checks_join_a_page_at_its_first_task() {
    use gogo_ui::runtime::{Item, ItemValue};
    let mut fx: LabelFx = LabelFx::new(
        r#"
style TaskCheck for=Check, background=#FF0000 {
    transition duration=0
    when selected background=#00FF00
}
text_theme Reader {
    task .TaskCheck
}
theme {
    text_theme = Reader
}
View v {
    Column col valign=top, halign=left {
        Label notes width=300, font_size=20
        repeat rows by $item.key {
            Label row text=$item.title
        }
    }
}
"#,
    );
    let built: usize = fx.page.nodes.len();
    assert!(fx.page.task_templates.is_empty(), "no task yet: no hidden Check among the nodes");
    let rows: NodeId = fx.page.find("rows").expect("the repeat");
    let row = |key: i64| Item::Record(vec![("key".to_string(), ItemValue::Int(key)), ("title".to_string(), ItemValue::Str(format!("row {key}")))]);
    fx.rt.set_items(&mut fx.page, rows, &[row(1), row(2), row(3)]).expect("three rows");
    fx.frame();
    let with_rows: usize = fx.page.nodes.len();
    assert!(with_rows > built && fx.page.task_templates.is_empty(), "rows, and still no hidden Check");
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] one\n- [x] two");
    fx.frame();
    assert_eq!(fx.page.task_templates.len(), 2, "gogo's and Reader's, in the page now");
    assert!(fx.page.task_templates.iter().all(|template| template.index() >= with_rows), "after the rows");
    assert_eq!(fx.plates_in(0xFF0000).len(), 1, "the task to do wears the style");
    assert_eq!(fx.plates_in(0x00FF00).len(), 1, "the done task wears the style's `when selected`");
}

impl LabelFx {
    /// Where the words that press `tap` are drawn in the text of `host`:
    /// the first of their places.
    fn words_of(&self, host: NodeId, tap: gogo_ui::Tap) -> RectEpx {
        let place = self.kept.frame().look().tap_places.iter().find(|place| place.label == host && place.tap == Some(tap)).unwrap_or_else(|| panic!("no words press {tap:?}"));
        let origin: RectEpx = self.kept.frame().rects()[host.index()];
        RectEpx { x: origin.x + place.rect.x, y: origin.y + place.rect.y, ..place.rect }
    }
}

/// A tap on a task's words ticks the task as a tap on its Check does:
/// the Check flips and the Label's `on:task_toggle=` hears the task. A
/// tap on a link among those words opens the link and ticks nothing; a
/// tap on words of no task does nothing.
///
/// Red when only the Check takes a tap, a link in a task's words ticks
/// the task, or other words tick one.
#[test]
fn a_tap_on_a_tasks_words_ticks_it() {
    let mut fx: LabelFx = LabelFx::new(TICKED_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    let markdown: &str = "Today:\n\n- [x] done\n- [ ] read the [guide](https://example.com) now";
    fx.rt.set_markdown(&mut fx.page, notes, markdown);
    fx.frame();
    let checks: Vec<NodeId> = fx.task_nodes("notes");
    let events: EventList = fx.tap(fx.words_of(notes, gogo_ui::Tap::Task(1)), 1);
    let at: u32 = markdown.find("[ ]").expect("the second task's mark") as u32;
    assert_eq!(task_toggles(&events), vec![(notes, TaskToggle { index: 1, is_done: true, at })]);
    assert!(fx.rt.has(checks[1], gogo_ui::runtime::SELECTED), "the task's Check shows checked");
    assert!(!events.iter().any(|event| matches!(event.kind, EventKind::RunActivate(_))), "no link opens: {events:?}");
    // The first task's words untick it.
    let events: EventList = fx.tap(fx.words_of(notes, gogo_ui::Tap::Task(0)), 2);
    assert_eq!(task_toggles(&events), vec![(notes, TaskToggle { index: 0, is_done: false, at: markdown.find("[x]").expect("the first task's mark") as u32 })]);
    // The link in the second task's words: its own press.
    let link = fx.kept.frame().look().tap_places.iter().find_map(|place| if let Some(gogo_ui::Tap::Link(link)) = place.tap { Some(link) } else { None }).expect("the link's words");
    let events: EventList = fx.tap(fx.words_of(notes, gogo_ui::Tap::Link(link)), 3);
    assert!(task_toggles(&events).is_empty(), "a link ticks no task: {events:?}");
    assert!(events.iter().any(|event| event.kind == EventKind::RunActivate(link)), "the link is pressed: {events:?}");
    // The mouse over a task's words keeps the arrow; over the link in
    // them it shows the hand.
    let over = |fx: &mut LabelFx, words: RectEpx| -> gogo_ui::MouseCursor {
        fx.input.hover(&fx.page, &mut fx.rt, fx.kept.frame(), PointEpx { x: words.x + words.w * 0.5, y: words.y + words.h * 0.5 });
        fx.input.mouse_cursor()
    };
    let (task_words, link_words): (RectEpx, RectEpx) = (fx.words_of(notes, gogo_ui::Tap::Task(1)), fx.words_of(notes, gogo_ui::Tap::Link(link)));
    assert_eq!(over(&mut fx, task_words), gogo_ui::MouseCursor::Arrow, "over a task's words");
    assert_eq!(over(&mut fx, link_words), gogo_ui::MouseCursor::Hand, "over a link in a task's words");
    fx.input.unhover(&fx.page, &mut fx.rt);
    // "Today:" is no task's.
    let label: RectEpx = fx.kept.frame().rects()[notes.index()];
    let events: EventList = fx.tap(RectEpx { x: label.x + Epx(4.0), y: label.y + Epx(4.0), w: Epx(8.0), h: Epx(8.0) }, 4);
    assert!(events.is_empty(), "words of no task tick none: {events:?}");
}

/// A mouse that goes down on a Document's task's words and is dragged
/// along them selects the words and ticks nothing.
///
/// Red when a lift on the words the press took ticks the task however
/// far the mouse went: selecting a task's words would tick it.
#[test]
fn a_drag_along_a_tasks_words_ticks_nothing() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
View v {
    Column col valign=top, halign=left {
        Document doc width=600, height=200, font_size=20, on:task_toggle=ticked
    }
}
"#,
    );
    let doc: NodeId = fx.page.find("doc").expect("the Document");
    fx.rt.set_markdown(&mut fx.page, doc, "- [ ] a task with many words in its line");
    fx.frame();
    fx.frame();
    let words: RectEpx = fx.words_of(doc, gogo_ui::Tap::Task(0));
    // Past the task's Check, which starts the words' place.
    let from: PointEpx = PointEpx { x: words.x + Epx(60.0), y: words.y + words.h * 0.5 };
    let to: PointEpx = PointEpx { x: from.x + Epx(60.0), y: from.y };
    let mut events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Down, from, 1.0, gogo_ui::Buttons::PRIMARY));
    fx.frame();
    events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Move, to, 1.05, gogo_ui::Buttons::PRIMARY)));
    fx.frame();
    events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Up, to, 1.1, gogo_ui::Buttons::NONE)));
    fx.frame();
    assert!(task_toggles(&events).is_empty(), "a drag ticks no task: {events:?}");
    let check: NodeId = fx.rt.task_check(doc, 0).expect("the task's Check shows");
    assert!(!fx.rt.has(check, gogo_ui::runtime::SELECTED), "the Check stays unchecked");
    // A click on the same words, with no drag, ticks it.
    let mut events: EventList = fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Down, from, 2.0, gogo_ui::Buttons::PRIMARY));
    fx.frame();
    events.extend(fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(Phase::Up, from, 2.1, gogo_ui::Buttons::NONE)));
    fx.frame();
    assert_eq!(task_toggles(&events).len(), 1, "a click ticks the task: {events:?}");
}

/// The words of a task of a text that hears no `on:task_toggle=` take no
/// tap: the text is read only.
///
/// Red when a read-only text's task flips at a tap on its words.
#[test]
fn a_tasks_words_take_no_tap_with_no_task_toggle() {
    let mut fx: LabelFx = LabelFx::new(LABEL_PAGE);
    let notes: NodeId = fx.page.find("notes").expect("the Label");
    fx.rt.set_markdown(&mut fx.page, notes, "- [ ] to do");
    fx.frame();
    let events: EventList = fx.tap(fx.words_of(notes, gogo_ui::Tap::Task(0)), 1);
    assert!(events.is_empty(), "a read-only text sends nothing: {events:?}");
    assert!(!fx.rt.has(fx.task_nodes("notes")[0], gogo_ui::runtime::SELECTED), "the Check stays unchecked");
}

/// A tap on the words of a Document's task, after a scroll, ticks that
/// task: the Document's `on:task_toggle=` hears its place in the whole
/// text.
///
/// Red when a Document's task's words take no tap, or tick the task of
/// another block.
#[test]
fn a_tap_on_a_documents_tasks_words_ticks_it() {
    let mut fx: LabelFx = LabelFx::new(
        r#"
View v {
    Column col valign=top, halign=left {
        Document doc width=300, height=200, font_size=20, on:task_toggle=ticked
    }
}
"#,
    );
    let doc: NodeId = fx.page.find("doc").expect("the Document");
    let markdown: String = (0..40).map(|at| format!("- [ ] task {at}")).collect::<Vec<String>>().join("\n");
    fx.rt.set_markdown(&mut fx.page, doc, &markdown);
    fx.frame();
    fx.rt.set_scroll(doc, PointEpx { x: Epx::ZERO, y: Epx(300.0) });
    fx.frame();
    fx.frame();
    let shown: u32 = fx.kept.frame().look().tap_places.iter().find_map(|place| if let Some(gogo_ui::Tap::Task(index)) = place.tap { Some(index) } else { None }).expect("a task's words in view");
    assert!(shown > 5, "a task scrolled into view: {shown}");
    let toggles: Vec<(NodeId, TaskToggle)> = task_toggles(&fx.tap(fx.words_of(doc, gogo_ui::Tap::Task(shown + 1)), 1));
    assert_eq!(toggles.len(), 1, "one tap, one task");
    assert_eq!((toggles[0].0, toggles[0].1.index, toggles[0].1.is_done), (doc, shown + 1, true));
    let check: NodeId = fx.rt.task_check(doc, shown + 1).expect("the task's Check shows");
    assert!(fx.rt.has(check, gogo_ui::runtime::SELECTED), "the task's Check shows checked");
}
