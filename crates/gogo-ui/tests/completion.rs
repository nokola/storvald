//! What an editor offers under the caret of a `.gogo` text
//! (`WrittenNames::completions`, docs/todo-gogo-tools.md, GT22): the words at
//! each place, what a pick writes, and that the compiler takes every one.

use gogo_ui::page::{Color_Straight_Srgb_4xU8_RGBA, KIND_WORDS, Kind};
use gogo_ui::{Completion, CompletionSort, Completions, CompileOptions, FileSort, Diagnostic, Severity, WrittenNames, compile_with};

const LOOK: &str = r#"theme {
    $accent = #5B8CFF
    $space = 8
    $title = "Hello"
}
style Card for=Panel, background=$accent
style Quiet opacity=0.5
widget Badge $text="", $tint=red {
    signal picked
    Label text=$text, font_color=$tint
}
"#;

/// A file with a name of each sort; `%` stands for the line that is typed.
const PAGE: &str = r#"uses "look.gogo"
$gap = 4
style Big for=Button, width=200
arrangement open
anim fade {
    title.opacity from=0, to=1, duration=1
}
widget Tile $label="" {
    Panel {
        Label words text=$label
    }
}
View v {
    Column main {
        Label title text="Hello"
        repeat tasks as $task by $task.id {
            Label text=$task.title
        }
%
    }
}
"#;

fn compiled(source: &str) -> (WrittenNames, Vec<Diagnostic>) {
    let loader = |name: &str| match name {
        "look.gogo" => Some(LOOK.to_string()),
        "side.gogo" => Some("View side { }\n".to_string()),
        _ => None,
    };
    let compiled = compile_with(source, &loader, CompileOptions { keeps_word_lines: true, ..CompileOptions::default() });
    (compiled.written_names, compiled.diags)
}

/// The files of the program the texts are of, as a line writes each.
fn files(sort: FileSort) -> Vec<String> {
    let all = ["look.gogo", "side.gogo", "res://art/play-all.svg", "res://art/pause.png", "res://toys.png", "res://fonts/Light.ttf"];
    all.iter().filter(|file| sort.takes(file)).map(|file| file.to_string()).collect()
}

/// What is offered at the `|` of `source`, and the source without it.
fn offered_in(source: &str) -> (Option<Completions>, String) {
    let at: usize = source.find('|').expect("a `|` says where the caret is");
    let text: String = source.replacen('|', "", 1);
    // The names are those of the text before the line was typed in.
    let before: String = source.lines().filter(|line| !line.contains('|')).collect::<Vec<&str>>().join("\n");
    (compiled(&before).0.completions(&text, at, &mut files), text)
}

/// `offered_in` for a line of `PAGE`'s Column.
fn offered(line: &str) -> Option<Completions> {
    offered_in(&PAGE.replace('%', line)).0
}

fn words(list: &Option<Completions>) -> Vec<&str> {
    list.iter().flat_map(|list| &list.rows).map(|row| row.word.as_str()).collect()
}

/// The text after the best row for `|` in `line` is picked.
fn picked(line: &str) -> String {
    let (list, text) = offered_in(&PAGE.replace('%', line));
    let list: Completions = list.unwrap_or_else(|| panic!("nothing is offered for `{line}`"));
    let after: String = with_picked(&text, &list, &list.rows[0]);
    let lines: Vec<&str> = after.lines().collect();
    let place: usize = PAGE.lines().position(|line| line == "%").expect("the line typed");
    lines[place].to_string()
}

fn with_picked(text: &str, list: &Completions, row: &Completion) -> String {
    let mut after: String = text.to_string();
    let edits: Vec<_> = list.edits(row).collect();
    for (bytes, new) in edits.into_iter().rev() {
        after.replace_range(bytes, new);
    }
    after
}

#[test]
fn a_property_is_offered_by_its_first_letters_its_parts_and_its_letters() {
    let list = offered("Button ok text=\"OK\", wi|");
    assert_eq!(words(&list)[..1], ["width"]);
    assert!(words(&list).contains(&"min_width"), "{:?}", words(&list));
    let first: &Completion = &list.as_ref().unwrap().rows[0];
    assert_eq!((first.text.as_str(), first.note.as_str(), first.sort, first.leads_on), ("width=", "a number, fill, hug", CompletionSort::Property, true));
    // Of equal ones a kind's own come first.
    assert_eq!(words(&offered("Label a pad|"))[..2], ["padding", "padding_left"]);
    assert_eq!(words(&offered("Label a font|"))[..3], ["font", "font_size", "font_color"]);
    assert_eq!(words(&offered("Label fsz|")), Vec::<&str>::new(), "a name may be typed there: only what begins with it");
    assert_eq!(words(&offered("Label fon|"))[0], "font_size");
    assert_eq!(words(&offered("Label a text=\"A\", fsz|")), ["font_size"]);
    // What the line has already is left out, before the caret and after it.
    assert!(!words(&offered("Label a width=10, wi|")).contains(&"width"));
    assert!(!words(&offered("Label a wi|, height=2,\n            width=10")).contains(&"width"));
}

#[test]
fn only_what_the_kind_takes_is_offered() {
    let of_label = offered("Label a text=\"A\", |");
    let of_panel = offered("Panel a width=1, |");
    assert!(words(&of_label).contains(&"clip_text") && !words(&of_panel).contains(&"clip_text"));
    assert!(words(&offered("Button a text=\"A\", on:|")).contains(&"on:activate"));
    assert!(!words(&offered("Label a text=\"A\", on:|")).contains(&"on:activate"));
    // A widget's parameters and signals, then what its box takes.
    let of_badge = offered("Badge a |");
    assert_eq!(words(&of_badge)[..2], ["text", "tint"]);
    assert!(words(&of_badge).contains(&"on:picked") && words(&of_badge).contains(&"font_size") && !words(&of_badge).contains(&"on:show"));
    assert_eq!(of_badge.unwrap().rows[1].note, "red", "its default");
    // A cell's words, in a grid's row alone.
    assert!(words(&offered("Grid g cols=[fill, fill] {\n row {\n Label a text=\"A\", |\n } }")).contains(&"col_span"));
    assert!(!words(&of_label).contains(&"col_span"));
}

/// gogo's own widgets are offered as its kinds are, with what their lines take.
/// One that the file has a widget of its own for takes what that one does.
#[test]
fn gogos_own_widgets_are_words_of_the_language() {
    assert_eq!(words(&offered("OnOf|")), ["OnOffSwitch"]);
    assert_eq!(picked("OnOffSwitch music on:cha|"), "OnOffSwitch music on:changed=");
    assert_eq!(picked("FindBar find placeh|"), "FindBar find placeholder=");
    assert!(!words(&offered("ProgressBar bar on:|")).contains(&"on:changed"));
    let own = "widget ProgressBar $percent=0 {\n    signal full\n    Panel { }\n}\nView v {\n    ProgressBar bar |\n}";
    let list = offered_in(own).0.expect("a list");
    assert!(list.rows.iter().any(|row| row.word == "percent") && list.rows.iter().all(|row| row.word != "min"), "{:?}", list.rows.iter().map(|row| &row.word).collect::<Vec<_>>());
}

#[test]
fn a_property_s_words_and_the_values_that_fit_it() {
    assert_eq!(words(&offered("Label a halign=|")), ["left", "center", "right"]);
    assert_eq!(words(&offered("Label a halign=le|")), ["left"]);
    assert_eq!(words(&offered("Button a disabled=|")), ["true", "false"]);
    let list = offered("Label a width=|");
    assert_eq!(words(&list), ["fill", "hug", "$gap", "$space"], "its words, then the file's numbers");
    assert_eq!(list.as_ref().unwrap().rows[3].note, "8");
    assert_eq!(words(&offered("Label a text=|")), ["$title"]);
    // A color: the theme's, then the palette's.
    let list = offered("Label a font_color=|");
    assert_eq!(words(&list)[0], "$accent");
    let first: &Completion = &list.as_ref().unwrap().rows[0];
    assert_eq!((first.note.as_str(), first.sort), ("look.gogo", CompletionSort::Value { color: Some(Color_Straight_Srgb_4xU8_RGBA([0x5B, 0x8C, 0xFF, 0xFF])) }));
    assert!(words(&list).contains(&"white") && !words(&list).contains(&"$space"));
    // After the `$`: the same, without the palette.
    assert_eq!(words(&offered("Label a font_color=$|")), ["accent"]);
    assert_eq!(words(&offered("Label a font_color=$acc|")), ["accent"]);
    assert_eq!(words(&offered("Gradient a stops=[$|")), ["accent"]);
    // Of an item, the fields that the file says.
    assert_eq!(words(&offered("repeat more as $task by $task.id { Label text=$task.|")), ["id", "title"]);
    assert_eq!(picked("repeat more as $task by $task.id { Label text=$ta|"), "repeat more as $task by $task.id { Label text=$task.");
}

/// After `page_transition=` the blocks of the file and of the files it
/// uses are offered, the file's own first, then gogo's own: all but one
/// whose name a block of the file has.
///
/// Red when a page's root is typed with nothing to pick from, or gogo's
/// own are not offered to a file that writes no block.
#[test]
fn the_page_transitions_a_file_can_name() {
    const BLOCK: &str = "{\n forward_enter { }\n forward_exit { }\n back_exit { }\n back_enter { }\n}\n";
    let source: String = format!("uses \"look.gogo\"\npage_transition turn {BLOCK}page_transition feather {BLOCK}View v page_transition=| {{\n}}\n");
    let list = offered_in(&source).0;
    assert_eq!(words(&list)[..4], ["turn", "feather", "turnstile", "continuum"], "the file's, then gogo's own without `feather`");
    assert_eq!(words(&list).len(), 2 + 12);
    let tiles = list.iter().flat_map(|list| &list.rows).find(|row| row.word == "tiles").expect("gogo's `tiles` is offered");
    assert!(tiles.note == "gogo's own" && tiles.explained.starts_with("Each item turns over about its own middle"), "{tiles:?}");
    assert_eq!(words(&offered_in(&source.replace("=|", "=fe|")).0), ["feather"]);
    assert_eq!(words(&offered("View v page_transition=sw|")), ["swivel"], "a file with no block is offered gogo's own");
}

#[test]
fn the_names_a_file_has() {
    assert_eq!(words(&offered("Button a .|")), ["Big", "Quiet"], "those for its kind, then those for any");
    assert_eq!(words(&offered("Panel a .|")), ["Card", "Quiet"]);
    assert_eq!(words(&offered_in(&format!("text_theme Small {{\nh1 font_size=9\n}}\nstyle Big .|, width=9\n{}", PAGE.replace('%', ""))).0), ["Card", "Quiet"], "what a style starts from: not itself");
    assert_eq!(words(&offered_in(&format!("text_theme Small {{\nh1 font_size=9\n}}\ntext_theme Night .|\n{}", PAGE.replace('%', ""))).0), ["Small"], "a text theme starts from text themes");
    assert_eq!(words(&offered("Button a on:activate=go(|")), ["open", "base"]);
    assert_eq!(words(&offered("Button a on:activate=play(fa|")), ["fade"]);
    assert_eq!(words(&offered("Button a on:activate=|")), ["play", "go", "toggle"], "no signal: nothing to emit");
    assert_eq!(words(&offered("Button a on:show=|")), ["play"]);
    assert_eq!(words(&offered("seat side\n            Label a seat=|")), ["side", "home"]);
    assert_eq!(words(&offered("List rows { }\n            Input a unused_keys_to=|")), ["rows"]);
    assert_eq!(words(&offered("when op|")), ["open", "opened", "menu_opened"]);
    assert!(words(&offered("when |")).contains(&"hovered") && words(&offered("when |")).contains(&"screen.portrait"));
}

#[test]
fn what_starts_a_line() {
    let in_column = offered("La|");
    assert_eq!(words(&in_column)[..2], ["Layers", "Label"], "in the order of gogo's own table");
    let all = offered("|");
    let all = words(&all);
    assert_eq!(all[..5], ["gap", "Divider", "Splitter", "Tile", "Badge"], "a Column's own words, the file's widgets, the used files'");
    for word in ["Button", "when", "repeat", "seat"] {
        assert!(all.contains(&word), "{word}");
    }
    for word in ["View", "Radio", "row", "Tab", "slot", "template"] {
        assert!(!all.contains(&word), "{word}");
    }
    assert_eq!(words(&offered("choice c { |"))[0], "Radio");
    assert_eq!(words(&offered("DropDown d { |")), ["Radio", "Divider", "repeat", "when", "transition", "theme"]);
    assert_eq!(words(&offered("Image i source=\"res://a.png\" { |")), ["when", "transition", "theme"]);
    let top = offered_in("st|\nView v { }\n").0;
    assert_eq!(words(&top), ["style"]);
    // In a `when`: what the box it is in takes, then the file's boxes.
    let list = offered("Label a text=\"A\" {\n when hovered {\n |");
    assert_eq!((words(&list)[0], list.as_ref().unwrap().rows[0].text.as_str()), ("text", "text = "));
    assert!(words(&list).contains(&"title"));
    let list = offered("when open {\n title.vi|");
    assert_eq!(words(&list), ["visibility"]);
    let (list, _) = offered_in("View v { Label title text=\"A\" }\narrangement open\nwhen open {\n    ti|\n}\n");
    assert_eq!((words(&list), list.as_ref().unwrap().rows[0].text.as_str()), (vec!["title"], "title."));
}

#[test]
fn a_pick_writes_the_equals_and_the_comma() {
    assert_eq!(picked("Button ok text=\"OK\" wi|"), "Button ok text=\"OK\", width=");
    assert_eq!(picked("Button ok text=\"OK\", wi|"), "Button ok text=\"OK\", width=");
    assert_eq!(picked("Button ok .Big wi|"), "Button ok .Big width=", "none after a style");
    assert_eq!(picked("Button ok wi|"), "Button ok width=", "none after its name");
    assert_eq!(picked("Button ok on:activate=go(open) wi|"), "Button ok on:activate=go(open), width=");
    // Over a word that is there: its rest goes, its `=` stays.
    assert_eq!(picked("Label a hal|xx=left"), "Label a halign=left");
    assert_eq!(picked("Label a halign=le|ft"), "Label a halign=left");
    assert_eq!(picked("Button a on:activate=go(op|"), "Button a on:activate=go(open)");
    assert_eq!(picked("Button a on:activate=go(op|)"), "Button a on:activate=go(open)");
    assert_eq!(picked("Label a font_color=acc|"), "Label a font_color=$accent");
    assert_eq!(picked("Label a font_color=$acc|"), "Label a font_color=$accent");
    let list: Completions = offered("Label a halign=left|").unwrap();
    assert!(list.is_typed_whole(&list.rows[0], &PAGE.replace('%', "Label a halign=left")), "Enter there is a new line");
    let list: Completions = offered("Label a width|").unwrap();
    assert!(!list.is_typed_whole(&list.rows[0], &PAGE.replace('%', "Label a width")), "the `=` is missing");
}

#[test]
fn how_many_letters_open_it() {
    let opens = |line: &str| offered(line).map(|list| (list.typed, list.opens_at));
    assert_eq!(opens("Button ok w|"), Some((1, 2)), "a word of many: after two letters");
    assert_eq!(opens("Button ok .|"), Some((0, 0)));
    assert_eq!(opens("Button ok halign=|"), Some((0, 0)));
    assert_eq!(opens("Button ok font_size=|"), Some((0, 1)), "a number is typed there more often than a name");
    assert_eq!(opens("Button ok on:activate=go(|"), Some((0, 0)));
}

#[test]
fn nothing_is_offered_in_words_numbers_and_comments() {
    for line in ["// a wi|", "Label a text=\"a wi|\"", "Label a text=\"a wi|", "Label a width=2|", "Label a text=\"\"\"\nwi|\n\"\"\"", "Label a text=\"A\"/wo|", "Label a background=#5B|", "Button qq|"] {
        assert_eq!(offered(line), None, "`{line}`");
    }
    assert_eq!(offered_in("|\n").0.map(|list| list.rows.len() > 5), Some(true), "an empty file: what starts one");
}

/// A `.gogo` text in which a box of `kind` may be, with `%` for its line.
fn room_for(kind: Kind) -> &'static str {
    match kind {
        Kind::View => "%\n",
        Kind::Radio => "View v { choice c { Radio first text=\"A\"\n%\n} }",
        Kind::Run => "View v { Label l text=rich\"a [b](x)\" {\n%\n} }",
        Kind::MenuItem => "View v { Panel { Menu {\n%\n} } }",
        Kind::ListItem => "View v { List l { repeat rows by $item.id {\n%\n} } }",
        Kind::Tab => "View v { Tabs t { repeat rows by $item.id {\n%\n} } }",
        Kind::TreeItem => "View v { Tree t { repeat rows by $item.id {\n%\n} } }",
        Kind::GridRow => "View v { Grid g cols=[fill] {\n%\n} }",
        Kind::Splitter => "View v { Row {\nPanel a\n%\nPanel b\n} }",
        _ => "View v { Column width=300, height=300 {\n%\n} }",
    }
}

/// The line of a box of `kind` before what is typed, and its block.
fn line_of(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Choice => ("choice x ", " { Radio one text=\"A\" }"),
        Kind::DropDown => ("DropDown x ", " { Radio one text=\"A\" }"),
        Kind::Grid => ("Grid x cols=[fill], ", " { row { Panel } }"),
        Kind::GridRow => ("row ", " { Panel }"),
        Kind::Image => ("Image x source=\"res://a.png\", ", ""),
        Kind::Surface => ("Surface x draw=picture, ", ""),
        Kind::Gradient => ("Gradient x stops=[red, blue], ", ""),
        Kind::Menu => ("Menu ", " { MenuItem one text=\"A\" }"),
        Kind::Input => ("Input x ", ""),
        Kind::Popup => ("Popup x side=bottom, ", ""),
        Kind::List | Kind::Tree | Kind::Tabs => (if kind == Kind::List { "List x " } else if kind == Kind::Tree { "Tree x " } else { "Tabs x " }, if kind == Kind::List { " { repeat rows by $item.id { ListItem { Label text=$item.name } } }" } else if kind == Kind::Tree { " { repeat rows by $item.id { TreeItem { Label text=$item.name } } }" } else { " { repeat rows by $item.id { Tab { Label text=$item.name } } }" }),
        _ => ("", ""),
    }
}

/// A value that `row` takes, for a row with no words of its own.
fn a_value(row: &Completion) -> &'static str {
    match row.word.as_str() {
        "stops" => "[red, blue]",
        "cols" => "[fill]",
        "source" => "\"res://a.png\"",
        "font" => "\"res://a.ttf\"",
        "page" => "\"side.gogo\"",
        "keys" => "\"Ctrl+S\"",
        "url" => "\"https://example.com\"",
        "pivot" => "center",
        "window" => "[0, 0, 10, 10]",
        "areas" => "[\"a\"]",
        "dash" | "border_dash" => "[2, 2]",
        "row_height" => "20",
        word if word.starts_with("on:") => "play(fade)",
        _ => match row.note.as_str() {
            "a text" => "\"A\"",
            "a color" => "red",
            _ => "1",
        },
    }
}

/// In the quotes of a file's name are the files of its sort. A pick writes the
/// name whole, and the caret comes after its second `"`.
///
/// Red when a picture's line offers a font, when a pick leaves `res://` twice,
/// or when an Image's words are taken for a file's.
#[test]
fn the_files_that_a_line_names() {
    assert_eq!(words(&offered("Image a source=\"|\"")), ["art/play-all.svg", "art/pause.png", "toys.png"]);
    assert_eq!(words(&offered("Image a source=\"|")), ["art/play-all.svg", "art/pause.png", "toys.png"], "the second `\"` is not there");
    for typed in ["pl", "art/pl", "res://art/pl", "all"] {
        assert_eq!(words(&offered(&format!("Image a source=\"{typed}|\""))), ["art/play-all.svg"], "`{typed}`");
    }
    for typed in ["res", "res:/", "res://"] {
        assert_eq!(words(&offered(&format!("Image a source=\"{typed}|\""))).len(), 3, "`{typed}`");
    }
    assert_eq!(words(&offered("ChildPage a page=\"|\"")), ["look.gogo", "side.gogo"]);
    assert_eq!(words(&offered("Label a font=\"|\"")), ["fonts/Light.ttf"]);
    assert_eq!(words(&offered("Label a font=\"res://li|\"")), ["fonts/Light.ttf"]);
    assert_eq!(words(&offered_in("uses \"|\"\n").0), ["look.gogo", "side.gogo"]);
    assert_eq!(words(&offered_in("atlas toys source=\"|\", cell=8x8\n").0), ["art/pause.png", "toys.png"], "one made of pixels");
    assert_eq!(words(&offered_in("theme {\n  font = \"|\"\n}\n").0), ["fonts/Light.ttf"]);
    for line in ["Label a text=\"|\"", "Label a accessibility_name=\"l|\"", "Image a source=\"gone|\""] {
        assert!(offered(line).is_none(), "`{line}`");
    }
    assert_eq!(picked("Image a source=\"pl|\", width=8"), "        Image a source=\"res://art/play-all.svg\", width=8".trim_start());
    assert_eq!(picked("Image a source=\"res://art/pl|"), "Image a source=\"res://art/play-all.svg\"");
    assert_eq!(picked("ChildPage a page=\"|\""), "ChildPage a page=\"look.gogo\"");
    assert_eq!(offered("Image a source=\"|\"").map(|list| list.opens_at), Some(0), "at once");
    assert!(FileSort::Picture.takes("Art/Play.SVG") && !FileSort::Picture.takes(".svg") && !FileSort::Picture.takes("svg"));
}

/// The words of `list` that are gogo's own and say nothing of themselves.
fn unexplained(list: &Completions) -> Vec<&str> {
    let is_gogos = |row: &&Completion| !matches!(row.sort, CompletionSort::Name | CompletionSort::Value { .. });
    list.rows.iter().filter(is_gogos).filter(|row| row.explained.is_empty()).map(|row| row.word.as_str()).collect()
}

/// Under the list is what its row does, wherever the list opens.
///
/// Red when a word of some block has no sentence.
#[test]
fn every_word_offered_is_explained() {
    let lines = ["|", "style Wide |", "theme {\n|\n}", "theme { Label |\n}", "anim a {\n|\n}", "page_transition a |", "page_transition a {\n|\n}", "page_transition a {\nforward_exit |\n}", "page_transition a {\nforward_enter {\n|\n}\n}", "page_transition a {\nforward_enter {\nopacity |\n}\n}", "anim a {\nx.opacity |\n}", "anim a {\nx.opacity {\nkey |\n}\n}", "atlas a source=\"a.png\" {\n|\n}", "page {\n|\n}", "text_theme a {\n|\n}", "text_theme a {\nh1 |\n}", "transition |", "transition any -> held |", "when |", "widget W {\n|\n}", "View v { Label a on:activate=|\n}", "View v { Label a halign=|\n}", "transition any -> held easing=|", "View v { Panel a { when |\n}\n}"];
    for line in lines {
        let (list, _) = offered_in(&format!("arrangement open\nanim fade {{ v.opacity from=0, to=1, duration=1 }}\n{line}\n"));
        let list: Completions = list.unwrap_or_else(|| panic!("nothing is offered for `{line}`"));
        assert_eq!(unexplained(&list), Vec::<&str>::new(), "`{line}`");
    }
    let explained = |line: &str, word: &str| offered(line).and_then(|list| list.rows.into_iter().find(|row| row.word == word)).map(|row| row.explained.into_owned()).unwrap_or_else(|| panic!("no `{word}` for `{line}`"));
    assert_eq!(explained("Label a wi|", "width"), "How wide it is.");
    assert_eq!(explained("Label a halign=|", "left"), "Where it is from left to right.", "its property's");
    assert_eq!(explained("Ti|", "Tile"), "A widget. Its box: Panel.");
    assert_eq!(explained("Tile la|", "label"), "A parameter of the widget.");
    assert_eq!(explained("Label a font_color=$|", "accent"), "#5B8CFF", "its file is in its row");
    assert_eq!(explained("Label a width=$|", "gap"), "", "its value is in its row");
}

/// A word typed whole comes first, whatever its file says before it: Enter
/// after it would write the other one.
#[test]
fn a_whole_word_comes_first() {
    let source = "theme {\n$ink_dim = #888888\n$ink = #FFFFFF\n}\nView v {\nLabel a font_color=$ink|\n}\n";
    let (list, text) = offered_in(source);
    assert_eq!(words(&list), ["ink", "ink_dim"]);
    let list: Completions = list.expect("just read");
    assert!(list.is_typed_whole(&list.rows[0], &text));
}

/// Half a line hides the lines after it from the compiler. What they name is
/// still offered, by the names of the compile before.
#[test]
fn a_mistake_hides_no_name() {
    let before: String = PAGE.replace('%', "");
    let half: String = before.replacen("style Big", "theme {\nstyle Big", 1);
    let (whole, hidden) = (compiled(&before).0, compiled(&half).0);
    let styles = |names: &WrittenNames| -> Vec<String> {
        let text: String = PAGE.replace('%', "Button a .");
        let at: usize = text.find("Button a .").expect("there") + "Button a .".len();
        names.completions(&text, at, &mut files).iter().flat_map(|list| &list.rows).map(|row| row.word.clone()).collect()
    };
    assert_eq!(styles(&whole), ["Big", "Quiet"]);
    assert_ne!(styles(&hidden), ["Big", "Quiet"], "the compiler did not see them");
    let filled: WrittenNames = hidden.filled_from(&whole);
    assert_eq!(styles(&filled), ["Big", "Quiet"]);
    assert_eq!(styles(&whole.filled_from(&whole)), ["Big", "Quiet"], "none twice");
}

/// Every property and event the list offers for every kind is put in a file,
/// and the compiler must take the word.
///
/// Red when a kind loses a word, or an event moves to other kinds, and the
/// list still offers it.
#[test]
fn every_word_offered_is_taken() {
    // The answers to a word that does not belong on its line.
    const NOT_ITS: [&str; 5] = ["G2001", "G2002", "G0049", "G0072", "G7023"];
    // And to a value that its property does not take.
    const NOT_A_VALUE: [&str; 8] = ["G0057", "G0058", "G0078", "G0085", "G1003", "G7020", "G2002", "G2007"];
    let mut wrong: Vec<String> = Vec::new();
    let mut tried: usize = 0;
    for (word, kind) in KIND_WORDS.iter().filter(|(_, kind)| !matches!(kind, Kind::Repeat | Kind::Gap | Kind::Skip | Kind::Slot | Kind::Seat | Kind::Empty | Kind::Dock | Kind::Pane | Kind::AdBanner)) {
        let (start, block) = line_of(*kind);
        let start: String = if start.is_empty() { format!("{word} x ") } else { start.to_string() };
        let room: String = format!("anim fade {{ x.opacity from=0, to=1, duration=1 }}\n{}", room_for(*kind));
        let source: String = room.replacen('%', &format!("{start}|{block}"), 1);
        let (list, text) = offered_in(&source);
        let list: Completions = list.unwrap_or_else(|| panic!("nothing is offered for a {word}"));
        assert_eq!(unexplained(&list), Vec::<&str>::new(), "{word}");
        for row in &list.rows {
            let mut full: Completion = row.clone();
            full.text.push_str(a_value(row));
            let after: String = with_picked(&text, &list, &full);
            tried += 1;
            let said: Vec<String> = compiled(&after).1.iter().filter(|diag| diag.severity == Severity::Error && NOT_ITS.contains(&diag.code.as_str())).map(|diag| format!("{}: {}", diag.code, diag.message)).collect();
            if !said.is_empty() {
                wrong.push(format!("{word} {}: {}", full.text, said.join(" / ")));
            }
            // The words of that property, each in its place.
            let with_key: String = with_picked(&text, &list, row);
            let caret: usize = with_key.len() - (text.len() - list.bytes.end);
            let Some(values) = compiled(&source.replacen('|', "", 1)).0.completions(&with_key, caret, &mut files) else { continue };
            for value in values.rows.iter().filter(|value| value.sort == CompletionSort::Word && row.sort == CompletionSort::Property) {
                tried += 1;
                let said: Vec<String> = compiled(&with_picked(&with_key, &values, value)).1.iter().filter(|diag| diag.severity == Severity::Error && NOT_A_VALUE.contains(&diag.code.as_str())).map(|diag| format!("{}: {}", diag.code, diag.message)).collect();
                if !said.is_empty() {
                    wrong.push(format!("{word} {}{}: {}", row.text, value.text, said.join(" / ")));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried} words:\n{}", wrong.len(), wrong.join("\n"));
    assert!(tried > 1500, "{tried}");
}

/// A line of a box of `kind` that starts with `word`, as short as the compiler
/// takes it.
fn shortest(word: &str, kind: Kind) -> &str {
    match word {
        "when" if kind == Kind::Run => "when hovered { font_color = red }",
        "repeat" if kind == Kind::DropDown => "repeat rows by $item.id { Radio text=$item.name, on:activate=Picked }",
        "repeat" if kind == Kind::Menu => "repeat rows by $item.id { MenuItem text=$item.name, on:activate=Picked }",
        "repeat" if kind == Kind::List => "repeat rows by $item.id { ListItem }",
        "repeat" if kind == Kind::Tree => "repeat rows by $item.id { TreeItem }",
        "repeat" if kind == Kind::Tabs => "repeat rows by $item.id { Tab y }",
        "layout" if kind == Kind::List => "layout Row { repeat rows by $item.id { ListItem } }",
        "Row" | "Column" | "Tabs" if kind == Kind::Dock => "Column { Pane p title=\"P\" }",
        "when" => "when hovered { opacity = 1 }",
        "transition" => "transition any -> hovered duration=0.1",
        "theme" => "theme font_size=12",
        "repeat" => "repeat rows by $item.id { Panel }",
        "seat" => "seat place",
        "gap" => "gap 8",
        "row" => "row { Panel }",
        "empty" => "empty { Panel }",
        "TreeItem" => "TreeItem y",
        "Tab" => "Tab y",
        "Pane" => "Pane p title=\"P\"",
        "template" if kind == Kind::Document => "template CodeBlock { Button y text=\"Copy\", on:activate=CopyCode }",
        "template" => "template More height=20",
        // The sentence must name it: an empty line stands for it here.
        "Run" => "",
        "Radio" => "Radio y text=\"A\"",
        "MenuItem" => "MenuItem y text=\"A\", on:activate=Picked",
        "Tiles" => "Tiles y cols=2",
        "Grid" => "Grid y cols=[fill] { row { Panel } }",
        "Image" => "Image y source=\"res://a.png\"",
        "Surface" => "Surface y draw=picture",
        "Gradient" => "Gradient y stops=[red, blue]",
        "Popup" => "Popup y side=bottom",
        "Menu" => "Menu { MenuItem y text=\"A\", on:activate=Picked }",
        "Dock" => "Dock y { template Tab $title=\"\" { Label text=$title }\nlayout Row { Pane z title=\"Z\" } }",
        "Toolbar" => "Toolbar y overflow=wrap",
        "TitleBar" => "TitleBar y show_under_system_title_bar_macos_linux=true",
        "WindowButton" => "WindowButton y action=close",
        "choice" => "choice y { Radio z text=\"A\" }",
        "DropDown" => "DropDown y { Radio z text=\"A\" }",
        "List" => "List y { repeat rows by $item.id { ListItem { Label text=$item.name } }\nempty { } }",
        "Tree" => "Tree y { repeat rows by $item.id { TreeItem { Label text=$item.name } }\nempty { } }",
        "Tabs" => "Tabs y { layout Row { Tab z { Panel } } }",
        "Splitter" => "Splitter y\nPanel z width=fill, height=fill",
        "Divider" => "Divider",
        word => word,
    }
}

/// A `.gogo` text with a box of `kind` that is whole, and `%` for a line in it.
fn room_in(kind: Kind) -> String {
    let in_column = |line: &str| format!("View v {{ Column {{\n{line}\n}} }}");
    match kind {
        Kind::View => "View v {\n%\n}".to_string(),
        Kind::Choice => in_column("choice x { Radio one text=\"A\"\n%\n}"),
        Kind::DropDown => in_column("DropDown x { Radio one text=\"A\"\n%\n}"),
        Kind::Menu => in_column("Menu { MenuItem one text=\"A\", on:activate=Picked\n%\n}"),
        Kind::MenuItem => in_column("Menu { MenuItem one text=\"A\", on:activate=Picked {\n%\n} }"),
        Kind::Radio => in_column("choice c { Radio x {\n%\n} }"),
        Kind::Label => in_column("Label l text=rich\"a [b](z)\" { Run z\n%\n}"),
        Kind::Run => in_column("Label l text=rich\"a [b](x)\" { Run x {\n%\n} }"),
        Kind::Image => in_column("Image x source=\"res://a.png\" {\n%\n}"),
        Kind::Surface => in_column("Surface x draw=picture {\n%\n}"),
        Kind::Gradient => in_column("Gradient x stops=[red, blue] {\n%\n}"),
        Kind::Grid => in_column("Grid x cols=[fill] {\n%\n}"),
        Kind::GridRow => in_column("Grid x cols=[fill, fill] { row { Panel\n%\n} }"),
        Kind::Tiles => in_column("Tiles x cols=2 {\n%\n}"),
        Kind::Popup => in_column("Popup x side=bottom {\n%\n}"),
        Kind::CodeLines => in_column("Document x { template CodeBlock { CodeLines {\n%\n} } }"),
        Kind::Toolbar => in_column("Toolbar x overflow=wrap {\n%\n}"),
        Kind::TitleBar => in_column("TitleBar x show_under_system_title_bar_macos_linux=true {\n%\n}"),
        Kind::WindowButton => in_column("TitleBar t show_under_system_title_bar_macos_linux=true { WindowButton x action=close {\n%\n} }"),
        Kind::List => in_column("List x {\n%\n}"),
        Kind::ListItem => in_column("List x { repeat rows by $item.id { ListItem {\n%\n} }\nempty { } }"),
        Kind::Tree => in_column("Tree x {\n%\n}"),
        Kind::TreeItem => in_column("Tree x { repeat rows by $item.id { TreeItem {\n%\n} }\nempty { } }"),
        Kind::Tabs => in_column("Tabs x { layout Row { Tab a { Panel }\n%\n} }"),
        Kind::Tab => in_column("Tabs x { layout Row { Tab a {\n%\n} } }"),
        Kind::Splitter => "View v { Row { Panel a width=100\nSplitter x {\n%\n}\nPanel b width=fill } }".to_string(),
        Kind::Row => in_column("Row { Panel a width=100\n%\n}"),
        Kind::Column => in_column("Panel a height=100\n%"),
        Kind::Dock => in_column("Dock x { template Tab $title=\"\" { Label text=$title }\nlayout Row { Pane a title=\"A\", width=100\n%\n} }"),
        Kind::Repeat => in_column("repeat all by $item.id {\n%\n}"),
        kind => in_column(&format!("{} x {{\n%\n}}", kind.word())),
    }
}

/// In a Document's `template CodeBlock` the list offers boxes and the code's
/// lines, in a box of it too, and no `when`, which the compiler refuses there.
#[test]
fn a_template_of_code_is_offered_boxes_and_lines() {
    let words = |source: &str| -> Vec<String> { offered_in(source).0.expect("a list").rows.iter().map(|row| row.word.clone()).collect() };
    let mut of_code: Vec<String> = words("View v {\n Document d {\n  template CodeBlock for_type=sh {\n   |\n  }\n }\n}");
    assert!(of_code.iter().any(|word| word == "Button") && !of_code.iter().any(|word| word == "when"), "{of_code:?}");
    let lines: usize = of_code.iter().position(|word| word == "CodeLines").expect("the code's lines");
    of_code.remove(lines);
    assert_eq!(words("View v {\n Document d {\n  template Bullet for_type=worked {\n   |\n  }\n }\n}"), of_code, "the boxes alone in place of a bullet");
    assert!(words("View v {\n Document d {\n  template CodeBlock {\n   Row {\n    |\n   }\n  }\n }\n}").contains(&"CodeLines".to_string()));
    assert!(!words("View v {\n Row {\n  |\n }\n}").contains(&"CodeLines".to_string()));
    assert_eq!(words("View v {\n Document d {\n  te|\n }\n}").first().map(String::as_str), Some("template"));
}

/// Every word that the list offers for a line of every box is put there, and
/// the compiler must take it in that box.
///
/// Red when a box takes other lines than it did.
#[test]
fn every_line_offered_is_taken() {
    // A List with its rows and no `empty`, or the other way around; a template
    // whose name is no row's.
    const IS_NOT_WHOLE: [&str; 3] = ["G9010", "G9016", "G9019"];
    let mut wrong: Vec<String> = Vec::new();
    let mut tried: usize = 0;
    for (word, kind) in KIND_WORDS.iter().filter(|(_, kind)| !matches!(kind, Kind::Gap | Kind::Skip | Kind::Slot | Kind::Seat | Kind::Empty | Kind::Pane | Kind::AdBanner)) {
        let (list, text) = offered_in(&room_in(*kind).replacen('%', "|", 1));
        let list: Completions = list.unwrap_or_else(|| panic!("nothing is offered in a {word}"));
        assert_eq!(unexplained(&list), Vec::<&str>::new(), "{word}");
        for row in &list.rows {
            let mut full: Completion = row.clone();
            full.text = shortest(&row.word, *kind).to_string();
            tried += 1;
            let said: Vec<String> = compiled(&with_picked(&text, &list, &full)).1.iter().filter(|diag| diag.severity == Severity::Error && !IS_NOT_WHOLE.contains(&diag.code.as_str())).map(|diag| format!("{}: {}", diag.code, diag.message)).collect();
            if !said.is_empty() {
                wrong.push(format!("{word} {{ {} }}: {}", full.text, said.join(" / ")));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {tried} lines:\n{}", wrong.len(), wrong.join("\n"));
    assert!(tried > 300, "{tried}");
}

/// The lines above the caret's that are no part of it are passed over, with no
/// look at their words: the list is made at each letter typed, in a long file
/// too. What they hold must not change it.
#[test]
fn the_lines_above_change_nothing_but_its_block() {
    let offered_after = |above: &str, line: &str| -> Vec<String> { words(&offered_in(&format!("$ink = red\nView v {{\n Column c {{\n{above}\n{line}\n}}\n}}\n")).0).into_iter().map(str::to_string).collect() };
    for line in ["La|", "Label a text=\"A\" wi|", "|", "Label a halign=|"] {
        let alone: Vec<String> = offered_after("", line);
        assert!(!alone.is_empty());
        for above in ["Label b text=\"B\"", "Label b text=\"} {\"", "Label b text=\"B\", // x {\nwidth=2", "Label b text=\"B\",\nwidth=2", "Label b {\nwhen hovered opacity=1\n}", "Gradient g stops=[red,\nblue]", "Layers s\nwidth=2", "Label b text=\"\"\"\n{ a=1\n\"\"\"", "// {", "Label b", "Row { Label b text=\"B\" }"] {
            assert_eq!(offered_after(above, line), alone, "`{line}` after `{above}`");
        }
    }
    // Of the caret's own block, every line of its first is read.
    for above in ["Grid g {", "Grid g width=2,\nheight=3 {", "Grid g\nwidth=2,\nheight=3 {"] {
        assert_eq!(offered_after(above, "r|\n}"), ["row"], "after `{above}`");
    }
}
