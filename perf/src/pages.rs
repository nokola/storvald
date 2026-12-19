//! Code of the three pages. Pictures: `ui/first_page.gogo`,
//! `ui/controls_page.gogo`, `ui/list_page.gogo`.

use turbodot::gogo::Syntax;
use turbodot::prelude::*;

use crate::AppState;
use crate::ui::{code_page, controls_page, dock_page, field_page, first_page, list_page, panes_page};

/// Count of rows the list page writes each time it comes into view.
pub const LIST_ROW_COUNT: usize = 100;

/// First page: the page the other two open over.
pub struct FirstPage;

impl Page<AppState> for FirstPage {
    const PAGE: &'static BuiltPage = &first_page::PAGE;
    type Handler = first_page::Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<first_page::Handler>) {
        match event.handler {
            first_page::Handler::OpenControls => host.nav.go(ControlsPage),
            first_page::Handler::OpenList => host.nav.go(ListPage),
        }
    }
}

/// Page of many controls. Made new at every open.
pub struct ControlsPage;

impl Page<AppState> for ControlsPage {
    const PAGE: &'static BuiltPage = &controls_page::PAGE;
    type Handler = controls_page::Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<controls_page::Handler>) {
        match event.handler {
            controls_page::Handler::GoBack => host.nav.back(),
            controls_page::Handler::FirstSlider => host.app.slider_change_count += 1,
        }
    }
}

/// Page of one long list. Made new at every open.
pub struct ListPage;

impl Page<AppState> for ListPage {
    const PAGE: &'static BuiltPage = &list_page::PAGE;
    type Handler = list_page::Handler;

    /// Each time page comes into view: writes the list's rows.
    fn show(&mut self, host: &mut Host<AppState>) {
        host.ui.set_items(list_page::NAMES.rows, &rows()).expect("every row has a key of its own");
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<list_page::Handler>) {
        match event.handler {
            list_page::Handler::GoBack => host.nav.back(),
        }
    }
}

/// The rows of the list page, the panes page and the dock page.
fn rows() -> Vec<Item> {
    (0..LIST_ROW_COUNT)
        .map(|row| Item::Record(vec![("key".to_string(), ItemValue::Str(row.to_string())), ("name".to_string(), ItemValue::Str(format!("Row {row}"))), ("hint".to_string(), ItemValue::Str(format!("hint of row {row}")))]))
        .collect()
}

/// A megabyte of gogo code, 21,000 lines of 49 letters.
pub fn megabyte_of_code() -> String {
    const LINE: &str = "    Label name text=\"A row\", font_size=14 // one\n";
    LINE.repeat((1 << 20) / LINE.len() + 1)
}

/// A megabyte of code in four languages, a quarter each: lines as a person
/// writes them, with comments and strings over many lines in between.
pub fn quarters_of_code() -> [(Syntax, String); 4] {
    const RUST: &str = "/// Moves `from` on to `to`.\npub(crate) fn step<'a>(from: &'a mut Vec<f32>, to: usize) -> Option<&'a f32> {\n    /* Not past\n       the end. */\n    if to >= MAX_STEPS { return None; }\n    from[to] = 0.5 * from[to - 1]; // \"half\"\n    let name: String = format!(\"step {to}\");\n    from.get(to)\n}\n\n";
    const C_SHARP: &str = "[Serializable]\npublic sealed class Ship : MonoBehaviour {\n    // How fast, in units a second.\n    [SerializeField] private float speed = 4.5f;\n    private void Update() {\n        foreach (var part in parts) part.Move(Vector3.up * speed * Time.deltaTime);\n        Debug.Log($\"at {transform.position}\");\n    }\n}\n\n";
    const JSON: &str = "{\n  \"name\": \"ship\",\n  \"speed\": 4.5,\n  \"parts\": [1, 2, 3, true, null],\n  \"path\": \"assets/ship.png\"\n},\n";
    const MARKDOWN: &str = "## What it does\n\n- **Moves** a ship, see [the docs](docs/ship.md) and `Ship::step`.\n- Nothing *else*, for now.\n\n```rust\nlet ship: Ship = Ship::new(4.5); // fast\n```\n\nA line of words that say what the code above is for, and no more than that.\n\n";
    let quarter = |name: &str, lines: &str| (Syntax::of_file(name), lines.repeat((1 << 18) / lines.len() + 1));
    [quarter("ship.rs", RUST), quarter("Ship.cs", C_SHARP), quarter("ship.json", JSON), quarter("ship.md", MARKDOWN)]
}

/// Page of one file of code that is typed in.
pub struct CodePage {
    pub code: String,
}

impl Page<AppState> for CodePage {
    const PAGE: &'static BuiltPage = &code_page::PAGE;
    type Handler = code_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let file = code_page::NAMES.file;
        let read = host.ui.text_reader(file).read_code(std::mem::take(&mut self.code), turbodot::gogo::Syntax::Gogo);
        host.ui.set_read_text(file, read);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<code_page::Handler>) {
        match event.handler {
            code_page::Handler::Edited => host.app.edit_count += 1,
        }
    }
}

/// Page of one field that is typed in.
pub struct FieldPage;

impl Page<AppState> for FieldPage {
    const PAGE: &'static BuiltPage = &field_page::PAGE;
    type Handler = field_page::Handler;

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<field_page::Handler>) {
        match event.handler {
            field_page::Handler::Edited => host.app.edit_count += 1,
            // The field's `change`.
            field_page::Handler::Prompt => {}
        }
    }
}

/// Page of two panes with a `Splitter` between them.
pub struct PanesPage;

impl Page<AppState> for PanesPage {
    const PAGE: &'static BuiltPage = &panes_page::PAGE;
    type Handler = panes_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_items(panes_page::NAMES.rows, &rows()).expect("every row has a key of its own");
    }

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<panes_page::Handler>) {}
}

/// Page of a `Dock`: 100 rows, two open texts, notes.
pub struct DockPage;

/// The titles of the dock page's open texts.
pub const TEXTS: [&str; 2] = ["first", "second"];

impl Page<AppState> for DockPage {
    const PAGE: &'static BuiltPage = &dock_page::PAGE;
    type Handler = dock_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_items(dock_page::NAMES.rows, &rows()).expect("every row has a key of its own");
        let texts: Vec<Item> = TEXTS
            .iter()
            .map(|key| Item::Record(vec![("key".to_string(), ItemValue::Str(key.to_string())), ("words".to_string(), ItemValue::Str(format!("The {key} text folds again at each step of a bar beside its pane, and the rows at the left are as wide as theirs.")))]))
            .collect();
        host.ui.set_items(dock_page::NAMES.texts, &texts).expect("every text has a key of its own");
    }

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<dock_page::Handler>) {}
}
