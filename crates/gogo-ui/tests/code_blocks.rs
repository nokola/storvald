//! The boxes a Document puts over each block of code of its text
//! (`template CodeBlock`): where they sit, what they leave the words, and the
//! block a press on one reaches the page with (docs/todo-claude.md, CL102).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Buttons, CodeBlock, Draw, Epx, Input, KeptFrame, NodeId, Page, Phase, PointEpx, TextPlace, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A chat: `Copy` and `Run` on shell blocks, `Copy` on every other one. The
/// room of each button is its width and 4 at its right.
const PAGE: &str = r#"
View v {
    Column col valign=top {
        Document talk height=300 {
            template CodeBlock for_type=sh {
                Row halign=right, valign=top, spacing=6, margin_right=4, margin_top=4 {
                    Button copy text="Copy", width=50, height=20, on:activate=CopyCode
                    Button run text="Run", width=40, height=20, on:activate=RunCode
                }
            }
            template CodeBlock {
                Button copy halign=right, valign=top, margin_right=4, margin_top=4, text="Copy", width=50, height=20, on:activate=CopyCode
            }
        }
    }
}
"#;

const TALK: &str = "Push it:\n\n```sh\ncd wgpu\ngit push\n```\n\nThen look:\n\n```\nall done\n```\n\nThe end.";

struct Fx {
    page: Page,
    rt: Runtime,
    input: Input,
    kept: KeptFrame,
    draws: Vec<Draw>,
    now: f64,
}

impl Fx {
    fn new(src: &str, talk: &str) -> Fx {
        let c = compile(src, &|_| None);
        assert!(!has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let mut fx = Fx { page: c.page, rt, input: Input::new(), kept: KeptFrame::default(), draws: Vec::new(), now: 0.0 };
        fx.say(talk);
        fx
    }

    fn talk(&self) -> NodeId {
        self.page.find("talk").expect("the Document")
    }

    fn say(&mut self, talk: &str) {
        let document: NodeId = self.talk();
        self.rt.set_markdown(&mut self.page, document, talk);
        self.frame();
    }

    fn frame(&mut self) {
        self.input.tick(&self.page, &mut self.rt, self.kept.frame(), 0.016);
        self.rt.tick(&mut self.page, 0.016);
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut self.draws, None);
    }

    /// Each plate the frame draws for a button with the words `words`, by
    /// where the words are.
    fn words(&self, words: &str) -> Vec<RectEpx> {
        self.draws.iter().filter_map(|draw| if let Draw::Text { rect, text, .. } = draw { (self.page.str(*text) == words).then_some(*rect) } else { None }).collect()
    }

    /// The button with `words` over the block of code `block`, where it shows.
    fn button(&self, block: usize, words: &str) -> RectEpx {
        let row: NodeId = self.rt.code_block_row(&self.page, self.talk(), block).unwrap_or_else(|| panic!("block {block} has boxes over it"));
        let is_in_row = |node: NodeId| std::iter::successors(Some(node), |at| (*at != NodeId::new(0)).then(|| self.page.nodes[*at].parent)).any(|at| at == row);
        let node: NodeId = self.page.node_ids().filter(|node| is_in_row(*node)).find(|node| self.rt.text_of(&self.page, *node) == Some(words)).unwrap_or_else(|| panic!("a `{words}` over block {block}"));
        self.kept.frame().rects()[node.index()]
    }

    /// Presses the middle of `rect`; each event's handler, with the block of
    /// code the event's node is over.
    fn press(&mut self, rect: RectEpx) -> Vec<(String, Option<CodeBlock>)> {
        let at: PointEpx = rect.center();
        let mut heard: Vec<(String, Option<CodeBlock>)> = Vec::new();
        for (phase, buttons) in [(Phase::Down, Buttons::PRIMARY), (Phase::Up, Buttons::NONE)] {
            self.now += 0.05;
            for event in self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, self.now, buttons)) {
                if let Some(name) = self.page.handler_name(&event) {
                    let code: Option<CodeBlock> = self.rt.text_place_of(&self.page, event.node).map(|place| if let TextPlace::CodeBlock(code) = place { code } else { panic!("{place:?}") });
                    heard.push((name.to_string(), code));
                }
            }
            self.frame();
        }
        heard
    }

    /// Where the drawn block whose words start with `start` sits.
    fn block(&self, start: &str) -> RectEpx {
        let found = self.draws.iter().find_map(|draw| match draw {
            Draw::RichText { rect, rich, .. } if self.page.rich(*rich).text().starts_with(start) => Some(*rect),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("`{start}` shows"))
    }
}

/// The user's ask: `Copy` and `Run` in the top right corner of a block of
/// shell commands, in the first frame its text shows.
#[test]
fn a_block_of_code_has_its_templates_boxes_in_its_corner() {
    let fx = Fx::new(PAGE, TALK);
    let shell: RectEpx = fx.block("cd wgpu");
    let (copy, run): (RectEpx, RectEpx) = (fx.button(0, "Copy"), fx.button(0, "Run"));
    // The plate is the words' rectangle and 8 around it.
    assert_eq!((run.right(), run.y), (Epx(400.0 - 4.0), shell.y - Epx(8.0) + Epx(4.0)), "{run:?} in the corner of {shell:?}");
    assert_eq!((copy.right(), copy.y), (run.x - Epx(6.0), run.y));
    // The block with no language has the other template's.
    assert!(fx.button(1, "Copy").y > run.bottom());
    assert_eq!((fx.words("Copy").len(), fx.words("Run").len()), (2, 1), "drawn in the frame the text came");
}

/// A press on a button reaches the page with the block it lies over: its
/// commands, as the text has them.
#[test]
fn a_press_on_a_box_over_code_carries_the_code() {
    let mut fx = Fx::new(PAGE, TALK);
    let shell: CodeBlock = CodeBlock { language: "sh".to_string(), text: "cd wgpu\ngit push".to_string() };
    assert_eq!(fx.press(fx.button(0, "Run")), [("RunCode".to_string(), Some(shell.clone()))]);
    assert_eq!(fx.press(fx.button(0, "Copy")), [("CopyCode".to_string(), Some(shell))]);
    assert_eq!(fx.press(fx.button(1, "Copy")), [("CopyCode".to_string(), Some(CodeBlock { language: String::new(), text: "all done".to_string() }))]);
    assert_eq!(fx.rt.text_place_of(&fx.page, fx.talk()), None, "the Document itself is over no block");
}

/// A long line of code goes on in the next row before it comes under the
/// buttons.
#[test]
fn code_folds_before_the_boxes_over_it() {
    let long: String = "word ".repeat(30);
    let with: Fx = Fx::new(PAGE, &format!("```sh\n{long}\n```"));
    let words: RectEpx = with.block("word");
    assert_eq!(words.right() + Epx(8.0), with.button(0, "Copy").x, "its room ends 8 before the first button");
    let bare: String = PAGE.replace("template CodeBlock {", "template CodeBlock for_type=rust {").replace("for_type=sh", "for_type=toml");
    let without: Fx = Fx::new(&bare, &format!("```sh\n{long}\n```"));
    assert_eq!(without.block("word").right(), Epx(400.0 - 8.0), "a block with no template takes its whole width");
    assert!(words.h > without.block("word").h, "so it has more rows");
    assert!(without.rt.code_block_row(&without.page, without.talk(), 0).is_none());
}

/// A template taller than one line of code makes the block as tall as it is.
#[test]
fn a_block_of_code_is_as_tall_as_its_boxes() {
    let tall: String = PAGE.replace("width=50, height=20", "width=50, height=60");
    let fx: Fx = Fx::new(&tall, "```\none\n```\n\nAfter.");
    let button: RectEpx = fx.button(0, "Copy");
    // The plate starts 8 over the words; the next block is 0.75 ems of the 15
    // epx text under it.
    let plate_top: Epx = fx.block("one").y - Epx(8.0);
    assert_eq!(fx.block("After").y - plate_top, Epx(64.0) + Epx(11.25), "{button:?}");
}

/// `sh`, `bash` and `zsh` are one language; another word is another one.
#[test]
fn a_template_serves_every_word_of_its_language() {
    let fx: Fx = Fx::new(PAGE, "```bash\na\n```\n\n```ZSH\nb\n```\n\n```rust\nc\n```\n\n```nonsense\nd\n```");
    assert_eq!((fx.words("Run").len(), fx.words("Copy").len()), (2, 4));
}

/// A press anywhere on a block that is a link follows the link, so no box lies
/// over it.
#[test]
fn a_block_of_code_that_is_a_link_has_no_boxes() {
    let fx: Fx = Fx::new(PAGE, "```sh [48 more lines](all.txt)\nls\n```\n\n```sh\npwd\n```");
    assert_eq!(fx.words("Copy").len(), 1);
    assert!(fx.button(0, "Copy").y > fx.block("ls").bottom(), "the second one's");
}

/// The boxes move with their block as the text scrolls, and a block that comes
/// into view has them in that frame, however many there are.
#[test]
fn the_boxes_scroll_with_their_code() {
    let many: String = (0..40).map(|at| format!("Step {at}:\n\n```sh\nmake {at}\n```\n\n")).collect();
    let mut fx: Fx = Fx::new(PAGE, &many);
    let before: RectEpx = fx.button(0, "Run");
    fx.rt.set_scroll(fx.talk(), PointEpx { x: Epx::ZERO, y: Epx(30.0) });
    fx.frame();
    assert_eq!(fx.button(0, "Run").y, before.y - Epx(30.0));
    for y in [500.0, 1500.0, 2500.0, 700.0] {
        fx.rt.set_scroll(fx.talk(), PointEpx { x: Epx::ZERO, y: Epx(y) });
        fx.frame();
        let blocks: Vec<RectEpx> = fx.draws.iter().filter_map(|draw| match draw {
            Draw::RichText { rect, rich, .. } if fx.page.rich(*rich).text().starts_with("make") => Some(*rect),
            _ => None,
        }).collect();
        let buttons: Vec<RectEpx> = fx.words("Run");
        assert_eq!(blocks.len(), buttons.len(), "one for each block in view at {y}");
        for (block, button) in blocks.iter().zip(&buttons) {
            assert!(button.y >= block.y - Epx(8.0) && button.y < block.bottom(), "at {y}: {button:?} lies over {block:?}");
        }
    }
    let Some(CodeBlock { text, .. }) = fx.press(fx.words("Run")[1]).pop().and_then(|(_, code)| code) else { panic!("a press on a button carries its code") };
    let shown: Vec<&str> = fx.draws.iter().filter_map(|draw| match draw {
        Draw::RichText { rich, .. } if fx.page.rich(*rich).text().starts_with("make") => Some(fx.page.rich(*rich).text()),
        _ => None,
    }).collect();
    assert_eq!(text, shown[1]);
}

/// A reply that grows keeps the buttons over its code, and its block its row:
/// the button under the mouse stays the same node.
#[test]
fn a_reply_that_grows_keeps_the_boxes_of_its_code() {
    let mut fx: Fx = Fx::new(PAGE, "```sh\nls\n```");
    let row: NodeId = fx.rt.code_block_row(&fx.page, fx.talk(), 0).expect("a row");
    for words in ["```sh\nls\n```\n\nAnd", "```sh\nls\n```\n\nAnd:\n\n```sh\npw", "```sh\nls\n```\n\nAnd:\n\n```sh\npwd\n```"] {
        fx.say(words);
        assert_eq!(fx.rt.code_block_row(&fx.page, fx.talk(), 0), Some(row), "{words}");
    }
    assert_eq!(fx.words("Run").len(), 2);
    fx.say("No code.");
    assert_eq!((fx.words("Run").len(), fx.words("Copy").len()), (0, 0));
}

/// A Document that hugs its words is as tall as its code is with the buttons'
/// room, in the frame its text comes.
#[test]
fn a_hugging_document_counts_the_boxes_room() {
    let hug: String = PAGE.replace("height=300", "height=hug, max_height=700");
    let long: String = "word ".repeat(30);
    let fx: Fx = Fx::new(&hug, &format!("```sh\n{long}\n```"));
    let words: RectEpx = fx.block("word");
    assert_eq!(fx.kept.frame().rects()[fx.talk().index()].h, words.h + Epx(16.0));
}

/// A `repeat` the build makes for a template is no child a Document stacks over
/// its text, and no name of the page's.
#[test]
fn a_template_takes_no_room_over_the_text() {
    let fx: Fx = Fx::new(PAGE, "First.");
    assert_eq!(fx.block("First").y, Epx::ZERO);
    let with_title: String = PAGE.replace("Document talk height=300 {", "Document talk height=300, spacing=10 {\n            Label title text=\"Title\", height=40");
    let fx: Fx = Fx::new(&with_title, "First.");
    assert_eq!(fx.block("First").y, Epx(50.0));
}

/// What lies over a block takes a press on its boxes alone: the code under it
/// is selected with the mouse as any words are, and the wheel scrolls.
#[test]
fn the_code_under_the_boxes_is_selected_with_the_mouse() {
    let mut fx: Fx = Fx::new(PAGE, TALK);
    let words: RectEpx = fx.block("cd wgpu");
    let (from, to): (PointEpx, PointEpx) = (PointEpx { x: words.x + Epx(1.0), y: words.y + Epx(4.0) }, PointEpx { x: words.x + Epx(30.0), y: words.y + Epx(4.0) });
    for (phase, at, buttons) in [(Phase::Down, from, Buttons::PRIMARY), (Phase::Move, to, Buttons::PRIMARY), (Phase::Up, to, Buttons::NONE)] {
        fx.now += 0.05;
        fx.input.touch(&fx.page, &mut fx.rt, fx.kept.frame(), &FixedAdvance, Touch::mouse(phase, at, fx.now, buttons));
        fx.frame();
    }
    let selected: String = fx.input.selected_text(&fx.page, &fx.rt).expect("the drag selects");
    assert!(selected.starts_with("cd") && "cd wgpu".starts_with(&selected), "{selected:?}");
}

/// A saved page file keeps the text, and its code has the boxes the new file
/// says. Other boxes than before: `reshape::a_page_with_boxes_over_code_takes_a_save`.
#[test]
fn a_saved_page_file_gives_the_code_its_new_boxes() {
    let mut fx: Fx = Fx::new(PAGE, TALK);
    let c = compile(&PAGE.replace("text=\"Run\"", "text=\"Go\""), &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    gogo_ui::reload::swap(&mut fx.page, &mut fx.rt, c.page).unwrap_or_else(|why| panic!("{why:?}"));
    fx.frame();
    assert_eq!((fx.words("Copy").len(), fx.words("Go").len()), (2, 1));
    let heard = fx.press(fx.button(0, "Go"));
    assert_eq!(heard[0].1.as_ref().map(|code| code.text.as_str()), Some("cd wgpu\ngit push"));
}

/// In the body of a widget with code, the handlers of that code get the block.
#[test]
fn a_widgets_code_hears_the_block() {
    let c = compile("widget Talk {\n    code crate::Talk\n    Document words height=300 {\n        template CodeBlock {\n            Button copy halign=right, text=\"Copy\", on:activate=CopyCode\n        }\n    }\n}\nView v {\n    Talk talk\n}\n", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let rust: String = gogo_ui::emit::emit_widget_code(&[("m", &c.page)], &gogo_ui::emit::WidgetCode { widgets: &c.widgets }).expect("the widget builds");
    assert!(rust.contains("    CopyCode(gogo_ui::CodeBlock),"), "{rust}");
    assert!(rust.contains(".or_else(|| rt.text_place_of(page, event.node).and_then(|place| TalkHandler::from_text_event(page.str(id), &event.kind, place)))"), "{rust}");
}

/// The codes `src` is refused with.
fn refusals(src: &str) -> Vec<String> {
    compile(src, &|_| None).diags.iter().filter(|diag| diag.severity == gogo_ui::Severity::Error).map(|diag| diag.message.clone()).collect()
}

/// Each wrong line says what to write in its place.
#[test]
fn a_wrong_template_of_a_document_is_refused() {
    let of = |template: &str| format!("View v {{\n    Document talk height=300 {{\n        {template}\n    }}\n}}\n");
    let button: &str = "{ Button copy halign=right, text=\"Copy\", on:activate=CopyCode }";
    for (template, says) in [
        (format!("template Code {button}"), "a Document has two templates: `template CodeBlock`"),
        (format!("template CodeBlock for_type=300 {button}"), "takes one word, the language a text says"),
        (format!("template CodeBlock for_type=sh, padding=4 {button}"), "`padding=` on a `template CodeBlock` line"),
        (format!("template CodeBlock $title=\"\" {button}"), "`$title` on a `template CodeBlock` line"),
        ("template CodeBlock for_type=sh { when hovered { }  Button copy text=\"Copy\", on:activate=CopyCode }".to_string(), "`when` right in a `template CodeBlock`"),
        ("template CodeBlock for_type=sh { }".to_string(), "an empty `template CodeBlock` shows nothing"),
        (format!("template CodeBlock for_type=sh {button}\n        template CodeBlock for_type=bash {button}"), "a second `template CodeBlock` for one language"),
        (format!("template CodeBlock {button}\n        template CodeBlock {button}"), "a second `template CodeBlock` with no `for_type=`"),
        (["a", "b", "c", "d", "e", "f", "g", "h", "i"].map(|word| format!("template CodeBlock for_type={word}lang {button}")).join("\n        "), "more than 8 `template CodeBlock` lines"),
    ] {
        let found: Vec<String> = refusals(&of(&template));
        assert!(found.len() == 1 && found[0].contains(says), "{template}\n{found:#?}");
    }
    let in_row: String = format!("View v {{\n    Column col {{\n        repeat notes by $item.id {{\n            Document talk height=300 {{\n                template CodeBlock {button}\n            }}\n        }}\n    }}\n}}\n");
    assert!(refusals(&in_row).iter().any(|message| message.contains("in a row of a `repeat` is not built yet")), "{:#?}", refusals(&in_row));
    assert!(refusals(&of(&format!("template CodeBlock for_type=\"c++\" {button}"))).is_empty(), "a word with a sign is written in quotes");
}

/// The page's enum of handlers: the block first, in place of a row's number.
#[test]
fn a_handler_over_code_is_declared_with_the_block() {
    let c = compile(PAGE, &|_| None);
    let rust: String = gogo_ui::emit::emit_rust(&c.page, "chat").expect("the page builds");
    for line in ["CopyCode(gogo_ui::CodeBlock),", "RunCode(gogo_ui::CodeBlock),", "const TAKES_TEXT_PLACE: &'static [&'static str] = &[\"CopyCode\", \"RunCode\"];", "(\"RunCode\", gogo_ui::TextPlace::CodeBlock(about)) => Some(Handler::RunCode(about)),"] {
        assert!(rust.contains(line), "{line}\n{rust}");
    }
    assert!(!rust.contains("TAKES_ROW"), "{rust}");
    assert!(!rust.contains("Rows"), "the template's rows are no rows a page fills: {rust}");
}
