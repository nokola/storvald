//! `page { backdrop  View root { … } }`: what a page is made of, bottom
//! first.
//!
//! `backdrop` says the page is drawn on the host program's backdrop page
//! (a painting, a game's world). gogo only notes the line
//! (`Page::has_backdrop`): the host program draws the backdrop. A file
//! with a bare root means `page { root }`. `backdrop in=<box>` names the
//! box of the page the backdrop shows in (`Page::backdrop_in`).
use gogo_ui::reload::{ShapeChange, same_shape};
use gogo_ui::{Compiled, Page, compile, has_errors};

#[path = "reload_kit/mod.rs"]
mod reload_kit;

fn compiled(src: &str) -> Compiled {
    compile(src, &|_| None)
}

/// A page that must compile with no error.
fn page(src: &str) -> Page {
    let c: Compiled = compiled(src);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    c.page
}

/// Codes of every diagnostic `src` gets.
fn codes(src: &str) -> Vec<String> {
    compiled(src).diags.iter().map(|d| d.code.clone()).collect()
}

/// The message of the first diagnostic of `src` with `code`.
fn message(src: &str, code: &str) -> String {
    let c: Compiled = compiled(src);
    c.diags.iter().find(|d| d.code == code).unwrap_or_else(|| panic!("no {code} in {:#?}", c.diags)).message.clone()
}

const BARE: &str = "View v width=fill, height=fill {
    Label title text=\"x\"
}";

const WITH_BACKDROP: &str = "page {
    backdrop
    View v width=fill, height=fill {
        Label title text=\"x\"
    }
}";

const WITHOUT_BACKDROP: &str = "page {
    View v width=fill, height=fill {
        Label title text=\"x\"
    }
}";

#[test]
fn a_page_block_with_backdrop_is_the_same_page_and_says_so() {
    let bare: Page = page(BARE);
    let on_backdrop: Page = page(WITH_BACKDROP);
    assert!(on_backdrop.has_backdrop, "the file says `backdrop`");
    assert!(!bare.has_backdrop, "a bare root says nothing of a backdrop");
    assert_eq!(on_backdrop.nodes.len(), bare.nodes.len(), "the block adds no node");
    assert_eq!(on_backdrop.find("title"), bare.find("title"), "the root's nodes keep their places");
    assert_eq!(on_backdrop.find("v"), bare.find("v"));
}

#[test]
fn a_page_block_without_backdrop_is_a_bare_root() {
    let in_block: Page = page(WITHOUT_BACKDROP);
    assert!(!in_block.has_backdrop);
    assert_eq!(in_block.nodes.len(), page(BARE).nodes.len());
}

#[test]
fn the_built_page_carries_the_line() {
    let on_backdrop: Page = page(WITH_BACKDROP);
    assert!(Page::from_static(reload_kit::as_built(&on_backdrop, &[])).has_backdrop, "a page started from the build's tables");
    assert!(!Page::from_static(reload_kit::as_built(&page(BARE), &[])).has_backdrop);
}

#[test]
fn backdrop_outside_a_page_block_does_not_build() {
    let top: &str = "backdrop\nView v { Label a text=\"x\" }";
    assert!(codes(top).contains(&"G7021".to_string()));
    assert!(message(top, "G7021").contains("first line inside a `page` block"), "{}", message(top, "G7021"));
    let inside_root: &str = "View v {\n    backdrop\n    Label a text=\"x\"\n}";
    assert!(message(inside_root, "G7021").contains("is not a node"), "{}", message(inside_root, "G7021"));
    assert!(!compiled(top).page.has_backdrop, "a line that did not build marks nothing");
}

#[test]
fn backdrop_is_first_in_its_block_once_and_alone_on_its_line() {
    let after_root: &str = "page {\n    View v { Label a text=\"x\" }\n    backdrop\n}";
    assert!(message(after_root, "G7021").contains("first line of its `page` block"), "{}", message(after_root, "G7021"));
    assert!(!compiled(after_root).page.has_backdrop);
    let twice: &str = "page {\n    backdrop\n    backdrop\n    View v { Label a text=\"x\" }\n}";
    assert!(message(twice, "G7021").contains("once"), "{}", message(twice, "G7021"));
    let named: &str = "page {\n    backdrop painting\n    View v { Label a text=\"x\" }\n}";
    assert!(message(named, "G7021").contains("one word on a line of its own"), "{}", message(named, "G7021"));
    let with_property: &str = "page {\n    backdrop opacity=0.5\n    View v { Label a text=\"x\" }\n}";
    assert!(codes(with_property).contains(&"G7021".to_string()));
}

#[test]
fn a_page_block_holds_one_root_and_takes_no_words() {
    let no_root: &str = "page {\n    backdrop\n}";
    assert!(message(no_root, "G7021").contains("holds the page's root"), "{}", message(no_root, "G7021"));
    let named: &str = "page main {\n    View v { Label a text=\"x\" }\n}";
    assert!(message(named, "G7021").contains("takes no name"), "{}", message(named, "G7021"));
    let two_blocks: &str = "page {\n    View v { Label a text=\"x\" }\n}\npage {\n    View w { Label b text=\"y\" }\n}";
    assert!(message(two_blocks, "G7021").contains("one `page` block"), "{}", message(two_blocks, "G7021"));
    let two_roots: &str = "page {\n    View v { Label a text=\"x\" }\n    View w { Label b text=\"y\" }\n}";
    assert!(codes(two_roots).contains(&"G7003".to_string()), "two roots in the block: {:?}", codes(two_roots));
    let block_and_bare_root: &str = "page {\n    View v { Label a text=\"x\" }\n}\nView w { Label b text=\"y\" }";
    assert!(codes(block_and_bare_root).contains(&"G7003".to_string()), "a root in the block and one beside it: {:?}", codes(block_and_bare_root));
    let inside_root: &str = "View v {\n    page {\n        Label a text=\"x\"\n    }\n}";
    assert!(message(inside_root, "G7021").contains("is not a node"), "{}", message(inside_root, "G7021"));
}

#[test]
fn a_used_file_with_a_page_block_marks_nothing() {
    let loader = |path: &str| (path == "other.gogo").then(|| WITH_BACKDROP.to_string());
    let c: Compiled = compile("uses \"other.gogo\"\nView main { Label a text=\"x\" }", &loader);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert!(!c.page.has_backdrop, "only the page's own file says what it is drawn on");
    assert!(c.page.find("main").is_some());
}

#[test]
fn a_reload_refuses_a_gained_or_lost_backdrop_line() {
    let bare: Page = page(BARE);
    let on_backdrop: Page = page(WITH_BACKDROP);
    assert_eq!(same_shape(&bare, &on_backdrop).unwrap_err(), ShapeChange::Backdrop { has_now: true });
    assert_eq!(same_shape(&on_backdrop, &bare).unwrap_err(), ShapeChange::Backdrop { has_now: false });
    assert!(same_shape(&bare, &on_backdrop).unwrap_err().to_string().contains("needs a rebuild"));
    same_shape(&on_backdrop, &page(WITH_BACKDROP)).expect("the same file");
    same_shape(&bare, &page(WITHOUT_BACKDROP)).expect("a `page` block with no `backdrop` is the bare root");
}

const BACKDROP_IN_A_BOX: &str = "page {
    backdrop in=picture
    View v width=fill, height=fill {
        Row {
            Layers tools width=100, height=fill
            Layers picture width=fill, height=fill
        }
    }
}";

/// `backdrop in=<box>` names a box of the page: the page is on the
/// backdrop, the built page carries the box, and the line adds no node.
#[test]
fn backdrop_in_names_a_box_of_the_page() {
    let in_a_box: Page = page(BACKDROP_IN_A_BOX);
    assert!(in_a_box.has_backdrop, "the page is drawn on the backdrop");
    assert_eq!(in_a_box.backdrop_in, in_a_box.find("picture"), "the box the line names");
    assert!(in_a_box.backdrop_in.is_some());
    assert_eq!(page(WITH_BACKDROP).backdrop_in, None, "bare `backdrop`: the whole window");
    assert_eq!(page(BARE).backdrop_in, None);
    let bare_twin: Page = page(&BACKDROP_IN_A_BOX.replace("    backdrop in=picture
", ""));
    assert_eq!(in_a_box.nodes.len(), bare_twin.nodes.len(), "the line adds no node");
    assert_eq!(Page::from_static(reload_kit::as_built(&in_a_box, &[])).backdrop_in, in_a_box.find("picture"), "a page started from the build's tables");
    // The root itself is a box of the page.
    assert_eq!(page(&BACKDROP_IN_A_BOX.replace("in=picture", "in=v")).backdrop_in, Some(gogo_ui::page::NodeId::new(0)));
}

/// A box of the page's own root: not a name that is nowhere, not a part
/// of a widget (written in the widget's file), not a node of a
/// `repeat`'s row (every row is that node).
#[test]
fn backdrop_in_takes_a_box_written_in_the_pages_own_root() {
    let nowhere: String = BACKDROP_IN_A_BOX.replace("in=picture", "in=canvas");
    assert_eq!(codes(&nowhere), ["G7025"], "{:#?}", compiled(&nowhere).diags);
    assert!(message(&nowhere, "G7025").contains("no box named `canvas`"), "{}", message(&nowhere, "G7025"));
    assert_eq!(compiled(&nowhere).diags[0].line, 2, "the `backdrop` line");
    assert_eq!(compiled(&nowhere).page.backdrop_in, None, "a line that did not build names nothing");
    let widget_part: &str = "widget Frame {
    Panel inner width=fill, height=fill
}
page {
    backdrop in=inner
    View v { Frame f width=fill, height=fill }
}";
    assert_eq!(codes(widget_part), ["G7025"], "{:#?}", compiled(widget_part).diags);
    assert!(message(widget_part, "G7025").contains("written in the widget's file"), "{}", message(widget_part, "G7025"));
    let in_a_row: &str = "page {
    backdrop in=cell
    View v {
        Column c {
            repeat rows by $item.id {
                Panel cell width=fill, height=40
            }
        }
    }
}";
    assert_eq!(codes(in_a_row), ["G7025"], "{:#?}", compiled(in_a_row).diags);
    assert!(message(in_a_row, "G7025").contains("`repeat`'s row"), "{}", message(in_a_row, "G7025"));
    // A widget placed in the page's root is a box of the page; so is a
    // box of the page that carries a name a widget's part has too (the
    // part is named after its instance: `f/inner`).
    let instance: &str = "widget Frame {
    Panel inner width=fill, height=fill
}
page {
    backdrop in=f
    View v { Frame f width=fill, height=fill }
}";
    assert_eq!(page(instance).backdrop_in, page(instance).find("f"));
    let same_name: &str = "widget Frame {
    Panel shell width=fill, height=fill {
        Panel inner width=fill, height=fill
    }
}
page {
    backdrop in=inner
    View v { Row { Frame f width=100, height=fill; Layers inner width=fill, height=fill } }
}";
    // Either order in the file: the page's box written after the widget,
    // or before it.
    let box_first: String = same_name.replace("Frame f width=100, height=fill; Layers inner width=fill, height=fill", "Layers inner width=fill, height=fill; Frame f width=100, height=fill");
    assert_ne!(box_first, same_name);
    for text in [same_name, box_first.as_str()] {
        let named: Page = page(text);
        let chosen = named.backdrop_in.expect("the page's own box");
        assert_eq!(named.nodes[chosen].kind, gogo_ui::page::Kind::Layers, "the page's `Layers inner`, not the widget's `Panel inner`:\n{text}");
    }
}

/// A `backdrop` line takes `in=` with a name, and `page=` with `on:`
/// words (tests/backdrop_signals.rs), and no other word.
#[test]
fn backdrop_takes_in_and_no_other_word() {
    let number: String = BACKDROP_IN_A_BOX.replace("in=picture", "in=3");
    assert!(message(&number, "G7021").contains("(`in=<box>`)"), "{}", message(&number, "G7021"));
    let two_words: String = BACKDROP_IN_A_BOX.replace("in=picture", "in=picture, opacity=0.5");
    assert!(codes(&two_words).contains(&"G7021".to_string()), "{:?}", codes(&two_words));
    let other_word: String = BACKDROP_IN_A_BOX.replace("in=picture", "box=picture");
    assert!(codes(&other_word).contains(&"G7021".to_string()), "{:?}", codes(&other_word));
    // In a `uses` file the line marks nothing, as bare `backdrop` does.
    let loader = |path: &str| (path == "other.gogo").then(|| BACKDROP_IN_A_BOX.to_string());
    let c: Compiled = compile("uses \"other.gogo\"
View main { Label a text=\"x\" }", &loader);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    assert_eq!((c.page.has_backdrop, c.page.backdrop_in), (false, None));
}

/// The host program finds the backdrop's box when a page opens: a saved
/// file that names another box, or gains or loses `in=`, needs a rebuild.
#[test]
fn a_reload_refuses_another_backdrop_box() {
    let in_picture: Page = page(BACKDROP_IN_A_BOX);
    let in_tools: Page = page(&BACKDROP_IN_A_BOX.replace("in=picture", "in=tools"));
    let whole_window: Page = page(&BACKDROP_IN_A_BOX.replace(" in=picture", ""));
    assert_eq!(same_shape(&in_picture, &in_tools).unwrap_err(), ShapeChange::BackdropBox);
    assert_eq!(same_shape(&in_picture, &whole_window).unwrap_err(), ShapeChange::BackdropBox);
    assert_eq!(same_shape(&whole_window, &in_picture).unwrap_err(), ShapeChange::BackdropBox);
    assert!(same_shape(&in_picture, &in_tools).unwrap_err().to_string().contains("needs a rebuild"));
    same_shape(&in_picture, &page(BACKDROP_IN_A_BOX)).expect("the same file");
}
