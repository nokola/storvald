//! A task's box in Markdown (`- [ ]`, `- [x]`): a box gogo draws in its
//! letter's place, so it shows in any font, while a copy gives its letter
//! (docs/todo-richtext.md, RT22).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::markdown::{MarkdownFormats, read_markdown};
use gogo_ui::rich::{RichStr, RichText};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Blocks, Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, Input, KeptFrame, Key, LineBox, Mods, NodeId, Page, PointEpx, SizeEpx, TaskMark, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn formats() -> MarkdownFormats {
    MarkdownFormats::new(Epx(15.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020))
}

/// A task keeps its letter in the blocks, "☑" or "☐", and any writer
/// shows a box in its place: a square 0.8 of the text's size, its middle
/// at the middle of the small letters, with the task's mark.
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
    input.key(&mut page, &mut rt, kept.frame(), Key::Char('a'), Mods::CTRL);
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
/// `extends=` it shares, and gogo's for a theme with none. Each template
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
text_theme Night extends=Reader {
    h1 bold=false
}
text_theme Plain {
    h1 bold=false
}
View v {
    Document doc height=100
}
"#,
        &|_| None,
    );
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let page: Page = c.page;
    assert_eq!(page.task_templates.len(), 2, "gogo's and Reader's");
    let template_of = |name: &str| page.text_themes.iter().find(|theme| page.str(theme.name) == name).expect("the text theme").task_template;
    assert_eq!((template_of("Reader"), template_of("Night"), template_of("Plain")), (page.task_templates[1], page.task_templates[1], page.task_templates[0]));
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
        Draw::CheckMark { rect, .. } => Some(*rect),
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
            Draw::CheckMark { rect, .. } => Some(*rect),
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
    let marks: usize = fx.draws.iter().filter(|draw| matches!(draw, Draw::CheckMark { rect, .. } if rect.bottom() > document.y && rect.y < document.bottom())).count();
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
