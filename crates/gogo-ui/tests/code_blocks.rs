//! What a Document shows for each block of code of its text (`template
//! CodeBlock`): its boxes, where they put the code's lines (`CodeLines`), and
//! the block a press or `on:change=` reaches the page with
//! (docs/todo-claude.md, CL102; docs/todo-gogo-tools.md, GT114).
#![cfg(feature = "markdown")]

use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Buttons, CodeBlock, Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, Input, KeptFrame, NodeId, Page, Phase, PointEpx, TextPlace, Touch, compile, has_errors};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

/// A chat: `Copy` and `Run` beside the lines of shell blocks, `Copy` beside
/// those of every other one, which can show a `more` of 60 under it.
const PAGE: &str = r#"
View v {
    Column col valign=top {
        Document talk height=300 {
            template CodeBlock for_type=sh {
                Row spacing=6 {
                    CodeLines
                    Button copy valign=top, text="Copy", width=50, height=20, on:activate=CopyCode
                    Button run valign=top, text="Run", width=40, height=20, on:activate=RunCode
                }
            }
            template CodeBlock on:change=CodeChanged {
                Column {
                    Row spacing=6 {
                        CodeLines lines
                        Button copy valign=top, text="Copy", width=50, height=20, on:activate=CopyCode
                    }
                    Rectangle more height=60, width=fill, color=#FF0000, visibility=gone
                }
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

    /// The box `name` of the row that the block of code `block` shows.
    fn part(&self, block: usize, name: &str) -> NodeId {
        let row: NodeId = self.rt.code_block_row(&self.page, self.talk(), block).unwrap_or_else(|| panic!("block {block} shows boxes"));
        let is_named = |node: &NodeId| self.page.str(self.page.nodes[*node].name).ends_with(&format!("/{name}"));
        let is_in_row = |node: &NodeId| std::iter::successors(Some(*node), |at| (*at != NodeId::new(0)).then(|| self.page.nodes[*at].parent)).any(|at| at == row);
        self.page.node_ids().filter(is_named).find(is_in_row).unwrap_or_else(|| panic!("a `{name}` in block {block}"))
    }

    /// The blocks that `on:change=` told of since the last call, and lays the
    /// page out again, as a host does.
    fn told(&mut self) -> Vec<String> {
        let events: Vec<gogo_ui::Event> = self.rt.take_document_events(&self.page).into_iter().collect();
        let told: Vec<String> = events.iter().map(|event| {
            assert_eq!(self.page.handler_name(event), Some("CodeChanged"));
            let Some(TextPlace::CodeBlock(code)) = self.rt.text_place_of(&self.page, event.node) else { panic!("the event's row is a block's") };
            assert_eq!(code.row, event.node);
            code.text
        }).collect();
        self.frame();
        told
    }

    fn scroll(&mut self, y: f32) {
        self.rt.set_scroll(self.talk(), PointEpx { x: Epx::ZERO, y: Epx(y) });
        self.frame();
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.frame().rects()[node.index()]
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

/// The user's ask: `Copy` and `Run` at the right of a block of shell commands,
/// in the first frame its text shows.
#[test]
fn a_block_of_code_shows_its_templates_boxes_beside_its_lines() {
    let fx = Fx::new(PAGE, TALK);
    let shell: RectEpx = fx.block("cd wgpu");
    let (copy, run): (RectEpx, RectEpx) = (fx.button(0, "Copy"), fx.button(0, "Run"));
    // The boxes have the plate less 8 on each side.
    assert_eq!((run.right(), run.y), (Epx(400.0 - 8.0), shell.y), "{run:?} beside {shell:?}");
    assert_eq!((copy.right(), copy.y), (run.x - Epx(6.0), run.y));
    assert_eq!((shell.x, shell.right()), (Epx(8.0), copy.x - Epx(6.0)), "the lines have the room that is left");
    // The block with no language has the other template's.
    assert!(fx.button(1, "Copy").y > run.bottom());
    assert_eq!((fx.words("Copy").len(), fx.words("Run").len()), (2, 1), "drawn in the frame the text came");
}

/// A press on a button reaches the page with its block: its commands, as the
/// text has them, and the boxes it shows.
#[test]
fn a_press_on_a_box_beside_code_carries_the_code() {
    let mut fx = Fx::new(PAGE, TALK);
    let row = |fx: &Fx, block: usize| fx.rt.code_block_row(&fx.page, fx.talk(), block).expect("a row");
    let shell: CodeBlock = CodeBlock { language: "sh".to_string(), info: String::new(), text: "cd wgpu\ngit push".to_string(), row: row(&fx, 0) };
    assert_eq!(fx.press(fx.button(0, "Run")), [("RunCode".to_string(), Some(shell.clone()))]);
    assert_eq!(fx.press(fx.button(0, "Copy")), [("CopyCode".to_string(), Some(shell))]);
    let plain: CodeBlock = CodeBlock { language: String::new(), info: String::new(), text: "all done".to_string(), row: row(&fx, 1) };
    assert_eq!(fx.press(fx.button(1, "Copy")), [("CopyCode".to_string(), Some(plain))]);
    assert_eq!(fx.rt.text_place_of(&fx.page, fx.talk()), None, "the Document itself is of no block");
}

/// A long line of code goes on in the next row before it comes under the
/// buttons, a path with no space in it too.
#[test]
fn code_folds_beside_its_boxes() {
    for long in ["word ".repeat(30), "word/".repeat(30)] {
        let with: Fx = Fx::new(PAGE, &format!("```sh\n{long}\n```"));
        let words: RectEpx = with.block("word");
        assert_eq!(words.right() + Epx(6.0), with.button(0, "Copy").x, "its room ends where the first button's space starts");
        assert_eq!(with.button(0, "Run").right(), Epx(392.0), "no button is pushed out");
    }
    let long: String = "word ".repeat(30);
    let bare: String = PAGE.replace("template CodeBlock on:change", "template CodeBlock for_type=rust, on:change").replace("for_type=sh", "for_type=toml");
    let without: Fx = Fx::new(&bare, &format!("```sh\n{long}\n```"));
    assert_eq!(without.block("word").right(), Epx(400.0 - 8.0), "a block with no template takes its whole width");
    assert!(Fx::new(PAGE, &format!("```sh\n{long}\n```")).block("word").h > without.block("word").h, "so it has more rows");
    assert!(without.rt.code_block_row(&without.page, without.talk(), 0).is_none());
}

/// Boxes taller than one line of code make the block as tall as they are.
#[test]
fn a_block_of_code_is_as_tall_as_its_boxes() {
    let tall: String = PAGE.replace("width=50, height=20", "width=50, height=60");
    let fx: Fx = Fx::new(&tall, "```\none\n```\n\nAfter.");
    // The plate starts 8 over the words; the next block is 0.75 ems of the 15
    // epx text under it.
    let plate_top: Epx = fx.block("one").y - Epx(8.0);
    assert_eq!(fx.block("After").y - plate_top, Epx(60.0 + 16.0) + Epx(11.25));
}

/// What code shows under the lines of one block makes that block taller, in the
/// frame it does so, and no other one.
#[test]
fn a_box_that_opens_under_the_lines_makes_its_block_taller() {
    for height in ["height=300", "height=hug, max_height=700"] {
        let mut fx: Fx = Fx::new(&PAGE.replace("height=300", height), "```\none\n```\n\nBetween.\n\n```\ntwo\n```\n\nAfter.");
        let of = |fx: &Fx| ["one", "Between", "two", "After"].map(|words| fx.block(words).y);
        let (before, was_tall): ([Epx; 4], Epx) = (of(&fx), fx.rect(fx.talk()).h);
        let more: NodeId = fx.part(0, "more");
        fx.rt.set_visible(&mut fx.page, more, true);
        fx.frame();
        let open: [Epx; 4] = of(&fx);
        assert_eq!(open, [before[0], before[1] + Epx(60.0), before[2] + Epx(60.0), before[3] + Epx(60.0)], "{height}");
        assert_eq!(fx.rect(more).y, fx.button(0, "Copy").bottom(), "under the lines and their button");
        assert_eq!(fx.rect(fx.talk()).h - was_tall, if height.contains("hug") { Epx(60.0) } else { Epx::ZERO });
        fx.rt.set_visible(&mut fx.page, more, false);
        fx.frame();
        assert_eq!(of(&fx), before, "{height}: and as tall as before once it is gone");
    }
}

/// A template with no `CodeLines` shows its boxes in place of the code: a chart
/// of its numbers.
#[test]
fn a_template_with_no_code_lines_shows_no_code() {
    let chart: String = PAGE.replace("template CodeBlock for_type=sh {", "template CodeBlock for_type=chart {\n                Rectangle bar height=40, width=100, color=#00FF00\n            }\n            template CodeBlock for_type=sh {");
    let mut fx: Fx = Fx::new(&chart, "```chart\nbefore 21\nafter 9\n```\n\nThe end.");
    let is_drawn = |fx: &Fx, words: &str| fx.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if fx.page.rich(*rich).text().starts_with(words)));
    assert!(!is_drawn(&fx, "before") && is_drawn(&fx, "The end"));
    assert_eq!((fx.rect(fx.part(0, "bar")).y, fx.block("The end").y), (Epx(8.0), Epx(56.0 + 11.25)), "as tall as the bar, and 8 around it");
    // A press on it is a press on no letter, and all of the text is still
    // selected with its code.
    fx.press(fx.rect(fx.part(0, "bar")));
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt), None);
    let talk: NodeId = fx.talk();
    fx.rt.select_places(talk, gogo_ui::SourceByte(0)..gogo_ui::SourceByte(44));
    fx.frame();
    assert_eq!(fx.input.selected_text(&fx.page, &fx.rt).as_deref(), Some("before 21\nafter 9\n\nThe end."));
    assert!(!is_drawn(&fx, "before"));
}

/// Code hides the lines of a block, and shows them again.
#[test]
fn code_hides_the_lines_of_one_block() {
    let mut fx: Fx = Fx::new(PAGE, "```\none\ntwo\nthree\n```\n\nAfter.");
    let (lines, was_at): (NodeId, Epx) = (fx.part(0, "lines"), fx.block("After").y);
    fx.rt.set_visible(&mut fx.page, lines, false);
    fx.frame();
    assert!(!fx.draws.iter().any(|draw| matches!(draw, Draw::RichText { rich, .. } if fx.page.rich(*rich).text().starts_with("one"))));
    assert_eq!(fx.block("After").y, Epx(20.0 + 16.0 + 11.25), "as tall as its button");
    fx.rt.set_visible(&mut fx.page, lines, true);
    fx.frame();
    assert_eq!((fx.block("After").y, fx.block("one").y), (was_at, Epx(8.0)));
}

/// `on:change=` says of each block once, as it comes into view, and again when
/// its text is another: a reply that grows.
#[test]
fn a_block_that_comes_into_view_or_changes_is_told() {
    let many: String = (0..40).map(|at| format!("Step {at}:\n\n```\nmake {at}\n```\n\n")).collect();
    let mut fx: Fx = Fx::new(PAGE, &many);
    let first: Vec<String> = fx.told();
    assert!(first.len() > 2 && first[..3] == ["make 0", "make 1", "make 2"], "{first:?}");
    assert!(fx.told().is_empty(), "told once");
    fx.scroll(1000.0);
    let later: Vec<String> = fx.told();
    assert!(!later.is_empty() && later.iter().all(|code| !first.contains(code)), "{later:?}");
    fx.scroll(0.0);
    assert!(fx.told().is_empty(), "the first ones have their rows still");

    let mut fx: Fx = Fx::new(PAGE, "```\nls\n```\n\n```\npw");
    assert_eq!(fx.told(), ["ls", "pw"]);
    fx.say("```\nls\n```\n\n```\npwd\n```\n\nDone.");
    assert_eq!(fx.told(), ["pwd"], "the one that grew alone");
}

/// What code opened in a block is open when the block comes into view again, and
/// stays with its block when words come before it.
#[test]
fn a_block_keeps_its_boxes() {
    let many: String = (0..40).map(|at| format!("Step {at}:\n\n```\nmake {at}\n```\n\n")).collect();
    let mut fx: Fx = Fx::new(PAGE, &many);
    let more: NodeId = fx.part(1, "more");
    fx.rt.set_visible(&mut fx.page, more, true);
    fx.frame();
    let open: RectEpx = fx.rect(more);
    fx.scroll(2000.0);
    assert!(fx.rt.code_block_row(&fx.page, fx.talk(), 1).is_none(), "out of view");
    let in_view: Vec<usize> = (0..40).filter(|block| fx.rt.code_block_row(&fx.page, fx.talk(), *block).is_some()).collect();
    assert!(in_view.len() > 2 && in_view.iter().all(|block| fx.part(*block, "more") != more), "no other block has them meanwhile: {in_view:?}");
    fx.scroll(0.0);
    assert_eq!((fx.part(1, "more"), fx.rect(more)), (more, open));
    fx.say(&format!("New first words.\n\n```\nnew\n```\n\n{many}"));
    assert_eq!(fx.part(2, "more"), more, "`make 1` is the third block now");
    assert_ne!(fx.part(1, "more"), more);
}

/// The boxes of a block keep their place in the draw list when something else on
/// the page changes, and take a font word that the Document gets.
///
/// Red when the page that a host draws under the code (`Runtime::draw_run`) is an
/// empty box until the mouse is over it: after a press anywhere else the host
/// finds no place for it. And when the words of a button beside the code keep the
/// color they had.
#[test]
fn what_changes_beside_the_boxes_leaves_them_drawn() {
    let mut fx: Fx = Fx::new(PAGE, TALK);
    let more: NodeId = fx.part(1, "more");
    fx.rt.set_visible(&mut fx.page, more, true);
    fx.frame();
    let was: std::ops::Range<usize> = fx.rt.draw_run(&fx.page, more).expect("drawn");
    let column: NodeId = fx.page.find("col").expect("around the Document");
    fx.rt.set_prop(column, gogo_ui::prop::BACKGROUND, Color_Straight_Srgb_4xU8_RGBA([9, 9, 9, 255]));
    fx.frame();
    assert!(!fx.rt.debug_draw_stats().full, "only what changed was drawn again");
    assert_eq!(fx.rt.draw_run(&fx.page, more), Some(was.start + 1..was.end + 1), "after the one command of the column's plate");
    let red: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255]);
    fx.rt.set_prop(fx.talk(), gogo_ui::prop::FONT_COLOR, red);
    fx.frame();
    let colors: Vec<Color_Straight_Srgb_4xU8_RGBA> = fx.draws.iter().filter_map(|draw| if let Draw::Text { text, color, .. } = draw { (fx.page.str(*text) == "Copy").then_some(*color) } else { None }).collect();
    assert_eq!(colors, [red; 2]);
}

/// A press lands on a button beside the code where it is drawn while the page is
/// moved, as in the middle of an anim.
///
/// Red when a press on Copy on a page that slides in does nothing.
#[test]
fn a_press_finds_a_box_beside_code_on_a_moved_page() {
    let mut fx: Fx = Fx::new(&PAGE.replace("Column col valign=top {", "Column col valign=top, translate.y=100 {"), TALK);
    let copy: RectEpx = fx.words("Copy")[0];
    assert!(copy.y >= fx.button(0, "Copy").y + Epx(100.0), "drawn lower than laid out: {copy:?}");
    let heard: Vec<String> = fx.press(copy).into_iter().map(|(name, _)| name).collect();
    assert_eq!(heard, ["CopyCode"]);
}

/// A box that opens in a block that is cut off at the top of the view leaves what
/// is under the block where it is.
///
/// Red when a person who scrolls up in a file reads on a line that jumps down as
/// the page of the code over it comes.
#[test]
fn what_opens_in_a_block_over_the_view_moves_nothing_under_it() {
    let many: String = (0..40).map(|at| format!("Step {at}:\n\n```\nmake {at}\nand\nmore\n```\n\n")).collect();
    let mut fx: Fx = Fx::new(PAGE, &many);
    fx.scroll(2000.0);
    let cut_off: usize = (0..40).find(|block| fx.rt.code_block_row(&fx.page, fx.talk(), *block).is_some()).expect("one in view");
    let top: Epx = fx.rect(fx.talk()).y;
    let first: RectEpx = fx.block(&format!("make {cut_off}"));
    fx.scroll(2000.0 + (first.y - top).0 + 10.0);
    let under: String = format!("Step {}:", cut_off + 1);
    let (was, lines): (RectEpx, RectEpx) = (fx.block(&under), fx.block(&format!("make {cut_off}")));
    assert!(lines.y < top, "its first line is out of view: {lines:?}");
    let more: NodeId = fx.part(cut_off, "more");
    fx.rt.set_visible(&mut fx.page, more, true);
    fx.frame();
    assert_eq!(fx.block(&under), was);
    assert!(fx.rect(more).bottom() <= was.y && fx.rect(more).h == Epx(60.0), "it opened over that");
}

/// `sh`, `bash` and `zsh` are one language; another word is another one.
#[test]
fn a_template_serves_every_word_of_its_language() {
    let fx: Fx = Fx::new(PAGE, "```bash\na\n```\n\n```ZSH\nb\n```\n\n```rust\nc\n```\n\n```nonsense\nd\n```");
    assert_eq!((fx.words("Run").len(), fx.words("Copy").len()), (2, 4));
}

/// What a text says after a block's language reaches the page with the block,
/// and the language alone picks the template.
#[test]
fn the_words_after_the_language_come_with_the_block() {
    let mut fx: Fx = Fx::new(PAGE, "```sh  title=Push it\nls\n```");
    let Some(CodeBlock { language, info, .. }) = fx.press(fx.button(0, "Run")).pop().and_then(|(_, code)| code) else { panic!("`Run` of the shell's template") };
    assert_eq!((language.as_str(), info.as_str()), ("sh", "title=Push it"));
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
            assert!(button.y >= block.y && button.y < block.bottom(), "at {y}: {button:?} is beside {block:?}");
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

/// A Document that hugs its words is as tall as its code is beside the buttons,
/// in the frame its text comes.
#[test]
fn a_hugging_document_counts_the_boxes_room() {
    let hug: String = PAGE.replace("height=300", "height=hug, max_height=700");
    let long: String = "word ".repeat(30);
    let fx: Fx = Fx::new(&hug, &format!("```sh\n{long}\n```"));
    let words: RectEpx = fx.block("word");
    assert_eq!(fx.rect(fx.talk()).h, words.h + Epx(16.0));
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

/// The boxes of a block take a press on themselves alone: its lines are
/// selected with the mouse as any words are.
#[test]
fn the_code_beside_the_boxes_is_selected_with_the_mouse() {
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
    let button: &str = "{ Row {\n CodeLines\n Button copy text=\"Copy\", on:activate=CopyCode\n } }";
    for (template, says) in [
        (format!("template Code {button}"), "a Document has two templates: `template CodeBlock`"),
        (format!("template CodeBlock for_type=300 {button}"), "takes one word, the language a text says"),
        (format!("template CodeBlock for_type=sh, padding=4 {button}"), "`padding=` on a `template CodeBlock` line"),
        (format!("template CodeBlock $title=\"\" {button}"), "`$title` on a `template CodeBlock` line"),
        ("template CodeBlock for_type=sh { when hovered { }  Button copy text=\"Copy\", on:activate=CopyCode }".to_string(), "`when` right in a `template CodeBlock`"),
        (format!("template Bullet on:change=Changed {button}"), "`on:change=` on a `template Bullet` line"),
        (format!("template CodeBlock on:activate=Pressed {button}"), "`on:activate=` on a `template CodeBlock` line"),
        ("template CodeBlock {\n CodeLines\n CodeLines\n }".to_string(), "a second `CodeLines` in one `template CodeBlock`"),
        ("template CodeBlock { CodeLines { Label text=\"x\" } }".to_string(), "`CodeLines` holds no children"),
        ("template Bullet { CodeLines }".to_string(), "`CodeLines` outside a Document's `template CodeBlock`"),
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
    for line in ["CopyCode(gogo_ui::CodeBlock),", "RunCode(gogo_ui::CodeBlock),", "const TAKES_TEXT_PLACE: &'static [&'static str] = &[\"CopyCode\", \"RunCode\", \"CodeChanged\"];", "(\"RunCode\", gogo_ui::TextPlace::CodeBlock(about)) => Some(Handler::RunCode(about)),"] {
        assert!(rust.contains(line), "{line}\n{rust}");
    }
    for line in ["CodeChanged(gogo_ui::CodeBlock),", "pub talk_sh_code: gogo_ui::RepeatNames<TalkShCodeSlot>,", "pub talk_code: gogo_ui::RepeatNames<TalkCodeSlot>,", "pub more: NodeId,"] {
        assert!(rust.contains(line), "code reaches the boxes of the block it got: {line}\n{rust}");
    }
    assert!(!rust.contains("TAKES_ROW"), "{rust}");
}
