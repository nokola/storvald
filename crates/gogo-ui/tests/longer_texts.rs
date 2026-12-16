//! Longer texts: `Page::lengthen_texts` writes every text a page shows in
//! a made-up language about 40% longer, as a tool that previews a `.gogo`
//! file tries it before it is translated.
use gogo_ui::KeptFrame;
use gogo_ui::draw::Draw;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{NodeId, PropKey, Value};
use gogo_ui::runtime::Runtime;
use gogo_ui::{Page, compile};

const SCREEN: RectEpx = RectEpx::new(0.0, 0.0, 800.0, 600.0);

/// One frame of the road a host draws by: the texts drawn, in order.
fn texts(kept: &mut KeptFrame, rt: &mut Runtime, page: &mut Page) -> Vec<String> {
    let mut draws: Vec<Draw> = Vec::new();
    kept.frame_retained(rt, page, SCREEN, &FixedAdvance, &mut draws, None);
    draws.iter().filter_map(|d| if let Draw::Text { text, .. } = d { Some(page.str(*text).to_string()) } else { None }).collect()
}

/// A Label's text, a page value, a `when`'s text, a placeholder and a
/// sentence's words come out longer; a number, a picture's path, the
/// sentence's marks and the boxes' names stay as written.
///
/// Red when a place a page holds a shown text in is missed, or a path or
/// a name is made longer.
#[test]
fn every_text_a_page_shows_is_longer() {
    let compiled = compile(
        r#"
$title = "Settings"
arrangement open
when open {
    hello.text = "Bye"
}
View v {
    Column {
        Label head text=$title
        Label hello text="Hello"
        Input name text="", placeholder_text="Your name"
        Label sum text="100%"
        Label saved text=rich"Delete **{$title}** in [your docs](docs)?" {
            Run docs underline=true
        }
        Image logo source="res://logo.png", width=10, height=10
    }
}
"#,
        &|_: &str| None::<String>,
    );
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    let logo: NodeId = page.find("logo").expect("an Image");
    let picture: Option<Value> = page.prop(logo, PropKey::Source);
    page.lengthen_texts();
    let mut rt: Runtime = Runtime::new(&page);
    let mut kept: KeptFrame = KeptFrame::default();
    assert_eq!(texts(&mut kept, &mut rt, &mut page), ["Séttíngssétt", "Héllöhé", "", "Yöüryö náméná", "100%"]);
    let saved: NodeId = page.find("saved").expect("the sentence's Label keeps its name");
    assert_eq!(rt.rich_of(&page, saved).map(|rich| rich.text().to_string()).as_deref(), Some("Délétédél Séttíngssétt íní yöüryö döcsdö?"));
    assert_eq!(page.find("logo"), Some(logo), "the Image keeps its name");
    assert_eq!(page.prop(logo, PropKey::Source), picture, "and its picture");
    rt.go_instant_id(gogo_ui::ArrangementId::from_index(0));
    assert!(texts(&mut kept, &mut rt, &mut page).contains(&"Byéby".to_string()), "the `when`'s text");
}

/// A page value a `font=` reads names a font, not words: it stays.
///
/// Red when every page value is made longer.
#[test]
fn a_page_value_a_font_reads_stays() {
    let compiled = compile("$face = \"Inter\"\nView v {\n    Label hello text=\"Hello\", font=$face\n}\n", &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    page.lengthen_texts();
    let face: Vec<&str> = page.theme.iter().filter_map(|entry| if let Value::VText { text, .. } = entry.value { Some(page.str(text)) } else { None }).collect();
    assert_eq!(face, ["Inter"]);
}
