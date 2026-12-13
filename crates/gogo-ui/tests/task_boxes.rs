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
