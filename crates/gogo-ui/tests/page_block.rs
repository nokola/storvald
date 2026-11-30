//! `page { backdrop  View root { … } }`: what a page is made of, bottom
//! first.
//!
//! `backdrop` says the page is drawn on the host program's backdrop page
//! (a painting, a game's world). gogo only notes the line
//! (`Page::has_backdrop`): the host program draws the backdrop. A file
//! with a bare root means `page { root }`.
use gogo_ui::reload::{ShapeChange, same_shape};
use gogo_ui::{Compiled, Page, compile, has_errors};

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
