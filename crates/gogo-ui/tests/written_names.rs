//! Where the names of a `.gogo` file are written, and the colors its words
//! stand for (`Compiled::written_names`), as an editor asks
//! (docs/todo-gogo-tools.md, GT16 and GT17).

use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use gogo_ui::{ColorsInLine, CompileOptions, Diagnostic, LeadsTo, NameInText, WrittenNames, compile_with, has_errors, name_in_line};

const LOOK: &str = r#"theme {
    $accent = #5B8CFF
    $space = 8
    $faint = alpha($accent, 0.5)
    warning = #FFAA00
}
style Card background=$accent
text_theme Body {
    h1 font_size=30
}
widget Badge $text="" { Label text=$text }
page_transition slide {
    forward_enter { translate.x from=60, to=0, duration=0.3 }
    forward_exit { }
    back_exit { translate.x to=60, duration=0.2 }
    back_enter { }
}
style Sliding page_transition=slide
"#;

const PAGE: &str = r#"uses "look.gogo"
theme dark {
    $accent = #102030
}
style Wide width=200
style Wider .Wide, height=300
widget Tile $label="", $tint=red {
    style Inner padding=4
    Panel .Inner, background=$tint {
        Badge title text=$label
    }
    when screen.landscapeSmall title.font_color = white
}
arrangement open
anim fade {
    title.opacity from=0, to=1, duration=1
}
when open {
    menu.visibility = visible
}
View v background=surface, page_transition=turn {
    Column .Wide, .Card {
        theme text_theme=Body
        Label title text="Hello", font_color=$accent, background=$faint
        Tile label="One", tint=$accent
        Image pic source="res://art/play.svg", width=$space
        Button more text="More", on:activate=play(fade)
        Button menu text="Menu", on:activate=go(open)
        ChildPage side page="side.gogo"
        repeat tasks as $task by $task.id {
            Label text=$task.title
        }
        repeat people as $task by $task.id {
            Label text=$task.name
        }
    }
}
page_transition turn {
    forward_enter { rotate.y from=-48, to=0, duration=0.5 }
    forward_exit { }
    back_exit { }
    back_enter { }
}
style Slides page_transition=slide
"#;

fn names_of(source: &str) -> (WrittenNames, Vec<Diagnostic>) {
    let loader = |name: &str| match name {
        "look.gogo" => Some(LOOK.to_string()),
        "side.gogo" => Some("View side { }".to_string()),
        _ => None,
    };
    let compiled = compile_with(source, &loader, CompileOptions { keeps_word_lines: true, ..CompileOptions::default() });
    (compiled.written_names, compiled.diags)
}

/// What `name` in `place`, words that `source` has once, leads to, as
/// `<words underlined> -> <file>:<line> <name>`.
fn leads(names: &WrittenNames, source: &str, place: &str, name: &str) -> Option<String> {
    assert_eq!(source.matches(place).count(), 1, "`{place}`");
    let at: usize = source.find(place).expect("just counted") + place.find(name).expect("in the place") + name.len() / 2;
    let NameInText { bytes, leads_to } = names.at(source, at)?;
    let said: &str = &source[bytes];
    Some(match leads_to {
        LeadsTo::Line { file, line, name, .. } => format!("{said} -> {file}:{line} {name}"),
        LeadsTo::File(file) => format!("{said} -> file {file}"),
        LeadsTo::Asset(asset) => format!("{said} -> asset {asset}"),
        LeadsTo::Handler(handler) => format!("{said} -> handler {handler}"),
    })
}

/// Each kind of name leads to the line that writes it, in the file or in one
/// it `uses`; a file's name leads to the file. Of two of one name the nearest
/// counts: a repeat's `$task`, a widget's own value.
///
/// Red when a kind is not found, or leads to a line of another name.
#[test]
fn each_kind_of_name_leads_to_its_line() {
    let (names, diags) = names_of(PAGE);
    assert!(!has_errors(&diags), "{diags:#?}");
    let cases: &[(&str, &str, &str)] = &[
        ("uses \"look.gogo\"", "look.gogo", "look.gogo -> file look.gogo"),
        ("Wider .Wide", ".Wide", ".Wide -> :5 Wide"),
        ("Panel .Inner", ".Inner", ".Inner -> :8 Inner"),
        ("background=$tint", "$tint", "$tint -> :7 $tint"),
        ("Badge title", "Badge", "Badge -> look.gogo:11 Badge"),
        ("text=$label", "$label", "$label -> :7 $label"),
        ("title.opacity", "title", "title -> :24 title"),
        ("menu.visibility", "menu", "menu -> :28 menu"),
        ("Column .Wide", ".Wide", ".Wide -> :5 Wide"),
        (", .Card", ".Card", ".Card -> look.gogo:7 Card"),
        ("text_theme=Body", "Body", "Body -> look.gogo:8 Body"),
        ("font_color=$accent", "$accent", "$accent -> look.gogo:2 $accent"),
        ("background=$faint", "$faint", "$faint -> look.gogo:4 $faint"),
        ("Tile label", "Tile", "Tile -> :7 Tile"),
        ("art/play.svg", "play", "res://art/play.svg -> asset res://art/play.svg"),
        ("width=$space", "$space", "$space -> look.gogo:3 $space"),
        ("play(fade)", "fade", "fade -> :15 fade"),
        ("go(open)", "open", "open -> :14 open"),
        ("page=\"side.gogo\"", "side.gogo", "side.gogo -> file side.gogo"),
        ("text=$task.title", "$task", "$task.title -> :30 $task"),
        ("text=$task.name", "$task", "$task.name -> :33 $task"),
        ("when open", "open", "open -> :14 open"),
        // A `page_transition` block: the page's own, and one of a file it uses.
        ("page_transition=turn", "turn", "turn -> :38 turn"),
        ("page_transition=slide", "slide", "slide -> look.gogo:12 slide"),
        // A widget's box before the View's of the same name.
        ("title.font_color = white", "title", "title -> :10 title"),
    ];
    for (place, name, wanted) in cases {
        assert_eq!(leads(&names, PAGE, place, name).as_deref(), Some(*wanted), "`{name}` of `{place}`");
    }
}

/// A handler leads to its name in Rust, whatever letters it is written in. An
/// action is none: `play(fade)` leads to the anim.
///
/// Red when a handler leads nowhere, or an action's name is taken for one.
#[test]
fn a_handler_leads_to_its_name_in_rust() {
    const TEXT: &str = "View v {\n    Button save text=\"Save\", on:activate=SavePressed, on:press=savePressed\n    Button more on:activate=play(fade)\n}\nanim fade { more.opacity to=0, duration=1 }\n";
    let (names, _) = names_of(TEXT);
    assert_eq!(leads(&names, TEXT, "on:activate=SavePressed", "SavePressed").as_deref(), Some("SavePressed -> handler SavePressed"));
    assert_eq!(leads(&names, TEXT, "on:press=savePressed", "savePressed").as_deref(), Some("savePressed -> handler SavePressed"));
    assert_eq!(leads(&names, TEXT, "play(fade)", "fade").as_deref(), Some("fade -> :5 fade"));
    assert_eq!(leads(&names, TEXT, "text=\"Save\"", "Save"), None);
}

/// A name says what it is, in words to show beside it.
///
/// Red when one kind is taken for another, or a color is a mere value.
#[test]
fn a_name_says_what_it_is() {
    let (names, _) = names_of(PAGE);
    let cases: &[(&str, &str, &str)] = &[
        ("Badge title", "Badge", "widget"),
        (", .Card", ".Card", "style"),
        ("text_theme=Body", "Body", "text theme"),
        ("font_color=$accent", "$accent", "color"),
        ("width=$space", "$space", "value"),
        ("text=$label", "$label", "parameter"),
        ("text=$task.title", "$task", "item"),
        ("play(fade)", "fade", "anim"),
        ("go(open)", "open", "arrangement"),
        ("page_transition=turn", "turn", "page transition"),
        ("title.opacity", "title", "Label"),
    ];
    for (place, name, wanted) in cases {
        let at: usize = PAGE.find(place).expect("a place") + place.find(name).expect("in the place") + 1;
        let Some(NameInText { leads_to: LeadsTo::Line { sort, .. }, .. }) = names.at(PAGE, at) else { panic!("`{name}` of `{place}` leads nowhere") };
        assert_eq!(sort, *wanted, "`{name}` of `{place}`");
    }
}

/// Of two of one name the one that counts at the line is taken: a widget's own
/// value in the widget, the theme's elsewhere, the later of two styles. A
/// theme's value that a widget has too gets no color: which one a line means
/// is not the line's to say.
///
/// Red when a line of the View leads into a widget, or a widget's line out of
/// it.
#[test]
fn the_name_that_counts_at_a_line_is_taken() {
    let source: &str = "theme {\n    $tint = #111111\n}\nwidget Tile $tint=red {\n    Panel background=$tint\n}\nstyle Twice width=1\nstyle Twice width=2\nView v {\n    Panel p .Twice, border_color=$tint\n    Tile t\n}\n";
    let (names, diags) = names_of(source);
    assert!(!has_errors(&diags), "{diags:#?}");
    assert_eq!(leads(&names, source, "background=$tint", "$tint").as_deref(), Some("$tint -> :4 $tint"));
    assert_eq!(leads(&names, source, "border_color=$tint", "$tint").as_deref(), Some("$tint -> :2 $tint"));
    assert_eq!(leads(&names, source, "p .Twice", ".Twice").as_deref(), Some(".Twice -> :8 Twice"));
    assert_eq!(names.colors().value("tint"), None);
}

/// A word that writes a name leads nowhere, nor does one that is gogo's own,
/// one in a comment or in a text of several lines, or one nothing writes.
///
/// Red when such a word is underlined: a click on it would go to a line that
/// has nothing to do with it.
#[test]
fn what_is_no_name_leads_nowhere() {
    let (names, _) = names_of(PAGE);
    for (place, name) in [("$accent = #102030", "$accent"), ("style Wide width", "Wide"), ("width=200", "width"), ("widget Tile", "Tile"), ("text=\"Hello\"", "Hello"), ("$label=\"\"", "$label"), ("Label title", "title"), ("Button more", "Button")] {
        assert_eq!(leads(&names, PAGE, place, name), None, "`{name}` of `{place}`");
    }
    let source: &str = "style Wide width=200\nView v {\n    // .Wide here\n    Label a .Wide, text=\"\"\"\n        said .Wide here\n    \"\"\"\n    Label b .Gone, text=\"b\"\n}\n";
    let (names, _) = names_of(source);
    assert_eq!(leads(&names, source, "a .Wide", ".Wide").as_deref(), Some(".Wide -> :1 Wide"));
    for (place, name) in [("// .Wide", ".Wide"), ("said .Wide", ".Wide"), ("b .Gone", ".Gone")] {
        assert_eq!(leads(&names, source, place, name), None, "`{name}` of `{place}`");
    }
    assert_eq!(names.at(source, source.len() + 5), None, "past the end");
}

/// A file with a mistake, as one half typed is, leads where it led.
///
/// Red when names are kept for a page that compiles alone: the links would go
/// away with each letter typed.
#[test]
fn a_file_with_a_mistake_has_its_names() {
    let source: String = PAGE.replace("to=1, duration", "to=1, durtion");
    let (names, diags) = names_of(&source);
    assert!(has_errors(&diags));
    assert_eq!(leads(&names, &source, "font_color=$accent", "$accent").as_deref(), Some("$accent -> look.gogo:2 $accent"));
    assert_eq!(names.colors().value("accent"), Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x5B8CFF)));
}

/// On the line of a text theme `.Body` is a text theme, and on any other line a
/// style.
#[test]
fn a_text_theme_leads_to_the_one_it_starts_from() {
    let source: &str = "uses \"look.gogo\"\ntext_theme Loud .Body, spacing=9 { }\nView v { Label a .Card }\n";
    let (names, diags) = names_of(source);
    assert!(!has_errors(&diags), "{diags:#?}");
    assert_eq!(leads(&names, source, "Loud .Body", ".Body").as_deref(), Some(".Body -> look.gogo:8 Body"));
    assert_eq!(leads(&names, source, "a .Card", ".Card").as_deref(), Some(".Card -> look.gogo:7 Card"));
}

/// A name is found in the line it leads to, as a word of its own.
///
/// Red when `Wide` is found in `Wider`, or `$a` in `$accent`.
#[test]
fn a_name_is_found_as_a_whole_word() {
    assert_eq!(name_in_line("style Wider .Wide, width=300", "Wide"), Some(13..17));
    assert_eq!(name_in_line("    $accent = $a", "$a"), Some(14..16));
    assert_eq!(name_in_line("    $accent = 1", "$acc"), None);
}

/// The colors of a line, with the place of each: one written out, a theme's
/// value, a word of the palette where a color is asked for, each with the
/// opacity after it.
///
/// Red when a color is missed, a word that is no color counts (`red` in a
/// text, `white` as a name), or the value a line gives a name counts as one
/// said.
#[test]
fn a_line_says_its_colors() {
    let (names, _) = names_of(PAGE);
    let said = |line: &str| -> Vec<(String, u32)> {
        let mut found: Vec<(String, u32)> = Vec::new();
        names.colors().colors_in(line, &mut |said| {
            // The letters that wear the color: all of a word, none of a name.
            let word: &str = &line[said.bytes.clone()];
            let color: &str = word.strip_prefix("alpha(").map_or(word, |inside| inside.split(',').next().unwrap_or(""));
            assert_eq!(&line[said.tinted.clone()], if color.starts_with('$') { "" } else { color });
            found.push((word.to_string(), u32::from_be_bytes(said.color.0)));
        });
        found
    };
    let has = |line: &str, wanted: &[(&str, u32)]| assert_eq!(said(line), wanted.iter().map(|(word, color)| (word.to_string(), *color)).collect::<Vec<_>>(), "{line}");
    has("    Panel background=#5B8CFF, border_color=#10203040", &[("#5B8CFF", 0x5B8C_FFFF), ("#10203040", 0x1020_3040)]);
    has("    Label title text=\"red\", font_color=$accent, width=$space", &[("$accent", 0x5B8C_FFFF)]);
    has("    Panel background=alpha($accent, 0.5), border_color=alpha(#102030, 0.5)", &[("alpha($accent, 0.5)", 0x5B8C_FF80), ("alpha(#102030, 0.5)", 0x1020_3080)]);
    has("    $accent = #102030", &[("#102030", 0x1020_30FF)]);
    has("    $faint = alpha($accent, 0.5)", &[("alpha($accent, 0.5)", 0x5B8C_FF80)]);
    has("    Panel white background=white", &[("white", 0xFFFF_FFFF)]);
    // The file's own theme gave the palette's word another color.
    has("    title.font_color = warning", &[("warning", 0xFFAA_00FF)]);
    has("    Panel background=linear(angle=90, stops=[white@0, #000000@1])", &[("white", 0xFFFF_FFFF), ("#000000", 0x0000_00FF)]);
    // A widget's own value: the line that places it says its color.
    has("    Panel background=$tint", &[]);
    has("    // background=#5B8CFF", &[]);
    has("    Column gap=8, halign=center", &[]);
    // A word of the palette where no color is asked for.
    has("    Label a text_theme=warning", &[]);
}

/// Half a line that hides the theme from the compiler takes no color away, and
/// a color that is there still counts as it is now.
///
/// Red when an old color wins over a new one, or a name with none now loses the
/// one it had.
#[test]
fn colors_are_filled_from_the_ones_before() {
    let before: &WrittenNames = &names_of("theme {\n    $ink = #111111\n    $sky = #222222\n}\n").0;
    let now: &WrittenNames = &names_of("theme {\n    $ink = #333333\n}\n").0;
    let filled = now.colors().filled_from(before.colors());
    assert_eq!(filled.value("ink"), Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x333333)));
    assert_eq!(filled.value("sky"), Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x222222)));
    assert_eq!(filled.filled_from(before.colors()), filled);
    assert_eq!(filled.word("white"), now.colors().word("white"));
}

/// One of gogo's own that no file of the program writes leads to the line of
/// gogo's own file that writes it: a page transition a View names, a widget a
/// line places. The file's text is what `own_file_text` gives.
///
/// Red when such a name leads nowhere, or a block of the program with the
/// same name does not come first.
#[test]
fn one_of_gogos_own_leads_to_gogos_file() {
    use gogo_ui::own_widgets::{is_own_file, own_file_text};
    const OWN_PAGE: &str = "View page page_transition=feather {\n    ProgressBar bar value=3\n}\n";
    let (names, diags) = names_of(OWN_PAGE);
    assert!(!has_errors(&diags), "{diags:#?}");
    let line_of = |file: &str, starts: &str| own_file_text(file).expect("gogo has the file").lines().position(|line| line.starts_with(starts)).expect("the line") + 1;
    for (place, name, file, starts) in [("page_transition=feather", "feather", "<gogo>/page_transitions/feather.gogo", "page_transition feather "), ("ProgressBar bar", "ProgressBar", "<gogo>/progress_bar.gogo", "widget ProgressBar ")] {
        assert!(is_own_file(file));
        assert_eq!(leads(&names, OWN_PAGE, place, name), Some(format!("{name} -> {file}:{} {name}", line_of(file, starts))));
    }
    assert_eq!(own_file_text("<gogo>/none.gogo"), None);
    // A block of the program with that name is the one the View means.
    const WITH_BLOCK: &str = "page_transition feather {\n    forward_enter { }\n    forward_exit { }\n    back_exit { }\n    back_enter { }\n}\nView page page_transition=feather { }\n";
    let (names, diags) = names_of(WITH_BLOCK);
    assert!(!has_errors(&diags), "{diags:#?}");
    assert_eq!(leads(&names, WITH_BLOCK, "page_transition=feather", "feather"), Some("feather -> :1 feather".to_string()));
    // A word that is neither.
    assert_eq!(leads(&names_of("View page {\n    Button ok\n}\n").0, "View page {\n    Button ok\n}\n", "Button ok", "Button"), None);
}
