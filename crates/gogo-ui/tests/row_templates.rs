//! A List's `template` lines: the body a row with none takes, one a
//! layout (`for_layout=`), and the errors a wrong one gets.

use gogo_ui::compile;
use gogo_ui::draw::Draw;
use gogo_ui::input::{EventKind, EventList, Input, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{Kind, NodeId, Page, PropKey, Value};
use gogo_ui::prop;
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{ArrangementId, BASE, Color_Straight_Srgb_4xU8_RGBA, KeptFrame, PointEpx};

const VIEW: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 800.0);

fn messages(src: &str) -> String {
    compile(src, &|_| None).diags.iter().map(|d| format!("{}: {}\n", d.code, d.message)).collect()
}

fn record(id: i64, title: &str) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string()))])
}

/// A page whose List is named `picker` and whose repeat is named `rows`,
/// drawn through the kept frame a host uses.
struct Fx {
    page: Page,
    rt: Runtime,
    kept: KeptFrame,
    input: Input,
    picker: NodeId,
    rows: Vec<NodeId>,
}

impl Fx {
    fn new(src: &str, count: i64) -> Fx {
        let c = compile(src, &|_| None);
        assert!(c.diags.is_empty(), "{src}\n{:#?}", c.diags);
        let mut page: Page = c.page;
        let mut rt = Runtime::new(&page);
        let repeat: NodeId = page.find("rows").expect("a repeat named rows");
        let items: Vec<Item> = (1..=count).map(|i| record(i, &format!("item {i}"))).collect();
        rt.set_items(&mut page, repeat, &items).unwrap();
        let rows: Vec<NodeId> = rt.items(&page, repeat);
        let picker: NodeId = page.find("picker").expect("a List named picker");
        let mut fx = Fx { page, rt, kept: KeptFrame::default(), input: Input::default(), picker, rows };
        fx.frame();
        fx
    }

    /// One frame of the road a host draws by.
    fn frame(&mut self) {
        let mut draws: Vec<Draw> = Vec::new();
        self.kept.frame_retained(&mut self.rt, &mut self.page, VIEW, &FixedAdvance, &mut draws, None);
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.kept.rects()[node.index()]
    }

    /// The bodies a row holds, in the order its List's templates are
    /// written.
    fn bodies(&self, row: NodeId) -> Vec<NodeId> {
        self.page.children(row).collect()
    }

    /// Which of a row's bodies are shown now.
    fn shown(&self, row: NodeId) -> Vec<bool> {
        self.bodies(row).iter().map(|body| !self.kept.look().gone(&self.page, *body)).collect()
    }

    /// The first node of `kind` under `under`.
    fn first(&self, under: NodeId, kind: Kind) -> NodeId {
        self.page.descendants(under).find(|d| self.page.nodes[*d].kind == kind).expect("a node of that kind")
    }

    fn text(&self, node: NodeId) -> String {
        self.rt.text_of(&self.page, node).unwrap_or_default().to_string()
    }

    /// A tap in the middle of `node`.
    fn tap(&mut self, node: NodeId) -> EventList {
        let mut events: EventList = EventList::new();
        for (phase, t) in [(Phase::Down, 1.0), (Phase::Up, 1.05)] {
            let r: RectEpx = self.rect(node);
            let at = PointEpx::new(r.x.0 + r.w.0 / 2.0, r.y.0 + r.h.0 / 2.0);
            events.extend(self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at, t, id: 1, ..Touch::PLAIN }));
            self.frame();
        }
        events
    }
}

/// One template: each row is one line, and takes the template's body
/// with its own words.
const ONE: &str = "View v {
    List picker {
        template ListItem $title=\"\", $mark=\"-\" {
            Row spacing=4 {
                Label text=$mark
                Label title text=$title
            }
            when selected title.font_weight=bold
        }
        empty { }
        repeat rows by $item.id {
            ListItem title=$item.title, padding=3
        }
    }
}
";

/// A row with no body takes the template's, with the words the template
/// declares; a word of the row itself stays on the row.
#[test]
fn a_row_with_no_body_takes_the_template() {
    let fx = Fx::new(ONE, 3);
    for (at, row) in fx.rows.iter().enumerate() {
        let bodies: Vec<NodeId> = fx.bodies(*row);
        assert_eq!(bodies.len(), 1, "one template, one body");
        assert_eq!(fx.page.nodes[bodies[0]].kind, Kind::Row);
        let labels: Vec<NodeId> = fx.page.children(bodies[0]).collect();
        assert_eq!(fx.text(labels[0]), "-", "a `$param` the row does not write has the template's value");
        assert_eq!(fx.text(labels[1]), format!("item {}", at + 1), "the row's `title=` reaches the template");
        assert_eq!(fx.rect(bodies[0]).x.0, fx.rect(*row).x.0 + 3.0, "`padding=` is the row's own word");
        assert!(fx.rect(labels[1]).w.0 > 0.0);
    }
}

/// A `when selected` beside a template's node answers the ROW's state,
/// and takes the place of the row's default look for it.
#[test]
fn a_templates_when_answers_the_rows_state() {
    let mut fx = Fx::new(ONE, 3);
    let title = |fx: &Fx, row: usize| -> NodeId { fx.page.children(fx.bodies(fx.rows[row])[0]).nth(1).unwrap() };
    let bold = |fx: &Fx, row: usize| -> bool { fx.kept.look().prop(&fx.page, title(fx, row), PropKey::FontWeight) == Some(Value::VNum(700.0)) };
    assert!(!bold(&fx, 1));
    fx.rt.set_selected(&fx.page, fx.picker, &[ItemKey::Int(2)]).unwrap();
    fx.frame();
    assert!(bold(&fx, 1), "the picked row's title is bold");
    assert!(!bold(&fx, 0) && !bold(&fx, 2));
    assert_eq!(fx.kept.look().prop(&fx.page, fx.rows[1], PropKey::Background), None, "no default fill: the template says how a picked row looks");
}

/// A word with no name before it in a template's `when` is the row's; a
/// name is a node inside. The row's own `when` for the same state wins
/// where both write one property, and the template's other words stand.
///
/// Red when the bare word lands on the template's node, and when a
/// `when` on the row's line takes the template's `title.bold` away.
#[test]
fn a_templates_bare_word_is_the_rows() {
    let page = |row: &str| -> String {
        format!(
            "View v {{
    List picker width=fill, height=fill {{
        template ListItem $title=\"\" {{
            Row card {{ Label title text=$title }}
            when selected background=#112233FF, title.font_weight=bold, card.opacity=0.5
        }}
        empty {{ }}
        repeat rows by $item.id {{
            ListItem title=$item.title {{ {row} }}
        }}
    }}
}}
"
        )
    };
    for (row, background) in [("", [0x11, 0x22, 0x33, 0xFF]), ("when selected background=#445566FF", [0x44, 0x55, 0x66, 0xFF])] {
        let mut fx = Fx::new(&page(row), 3);
        fx.rt.set_selected(&fx.page, fx.picker, &[ItemKey::Int(2)]).unwrap();
        fx.frame();
        let look = fx.kept.look();
        let card: NodeId = fx.bodies(fx.rows[1])[0];
        let title: NodeId = fx.first(fx.rows[1], Kind::Label);
        assert_eq!(look.prop(&fx.page, fx.rows[1], PropKey::Background), Some(Value::VColor(Color_Straight_Srgb_4xU8_RGBA(background))), "`{row}`: the row has the color");
        assert_eq!(look.prop(&fx.page, card, PropKey::Background), None, "`{row}`: the template's node has none");
        assert_eq!(look.prop(&fx.page, card, PropKey::Opacity), Some(Value::VNum(0.5)), "`{row}`: the template's own node goes by its name");
        assert_eq!(look.prop(&fx.page, title, PropKey::FontWeight), Some(Value::VNum(700.0)), "`{row}`: the title is bold");
        assert_eq!(look.prop(&fx.page, fx.rows[0], PropKey::Background), None, "a row not picked has no color");
    }
}

/// Two templates, one a layout: a row shows the body of the layout its
/// List has now, in the frame the layout changes.
const TWO: &str = "arrangement side
View v {
    List picker width=fill, height=30, on:activate=Picked {
        template ListItem for_layout=Row, $title=\"\" {
            Label title text=$title
        }
        template ListItem for_layout=Column, $title=\"\" {
            Row spacing=8 {
                Label title text=$title, width=fill
                Button close text=\"x\", on:activate=Closed
            }
            when selected title.font_weight=bold
        }
        empty { }
        layout Row spacing=2 {
            repeat rows by $item.id {
                ListItem title=$item.title
            }
        }
    }
}
when side {
    picker.layout = Column
    picker.height = fill
}
";

#[test]
fn a_row_shows_the_template_of_its_lists_layout() {
    let mut fx = Fx::new(TWO, 3);
    for row in fx.rows.clone() {
        assert_eq!(fx.bodies(row).len(), 2, "a row holds a body a template");
        assert_eq!(fx.shown(row), vec![true, false], "a strip shows the Row template");
        assert_eq!(fx.text(fx.bodies(row)[0]), fx.text(fx.first(fx.bodies(row)[1], Kind::Label)), "both bodies have the row's title");
    }
    fx.rt.go_instant_id(ArrangementId::new(0));
    fx.frame();
    for row in fx.rows.clone() {
        assert_eq!(fx.shown(row), vec![false, true], "a column shows the Column template, in the frame of the turn");
        let close: NodeId = fx.first(row, Kind::Button);
        assert!(fx.rect(close).w.0 > 0.0, "the Column template's button has room");
    }
    fx.rt.go_instant_id(BASE);
    fx.frame();
    assert_eq!(fx.shown(fx.rows[0]), vec![true, false]);
    // Code's write is followed as a `when`'s is.
    fx.rt.set_prop(fx.picker, prop::LAYOUT, prop::Layout::Column);
    fx.rt.set_prop(fx.picker, prop::HEIGHT, prop::Sizing::Fill(1.0));
    fx.frame();
    assert_eq!(fx.shown(fx.rows[0]), vec![false, true]);
}

/// A handler a template names is the page's, and it carries the row.
#[test]
fn a_handler_in_a_template_is_the_pages() {
    let mut fx = Fx::new(TWO, 3);
    fx.rt.go_instant_id(ArrangementId::new(0));
    fx.frame();
    let close: NodeId = fx.first(fx.rows[1], Kind::Button);
    let events: EventList = fx.tap(close);
    let activate = events.iter().find(|ev| ev.kind == EventKind::Activate).expect("the button's tap");
    assert_eq!(fx.page.handler_name(activate), Some("Closed"));
    assert_eq!(fx.rt.row_of(&fx.page, activate.node), Some(1), "the event names its row");
    // A tap on the row beside the button is the row's.
    let title: NodeId = fx.first(fx.bodies(fx.rows[2])[1], Kind::Label);
    let events: EventList = fx.tap(title);
    let activate = events.iter().find(|ev| ev.kind == EventKind::Activate).expect("the row's tap");
    assert_eq!(fx.page.handler_name(activate), Some("Picked"));
    assert_eq!(fx.rt.selected_keys(&fx.page, fx.picker), vec![ItemKey::Int(3)]);
}

/// A template with no `for_layout=` serves every layout the others
/// leave, and a row that writes its body keeps it.
#[test]
fn a_template_with_no_layout_serves_the_rest() {
    let src: &str = "View v {
    List picker width=fill, height=fill {
        template ListItem for_layout=Row, $title=\"\" { Label text=$title }
        template ListItem $title=\"\" { Label text=$title, font_weight=bold }
        empty { }
        layout Column {
            repeat rows by $item.id {
                ListItem title=$item.title
            }
        }
    }
}
";
    let mut fx = Fx::new(src, 2);
    assert_eq!(fx.shown(fx.rows[0]), vec![false, true], "a column: the template with no layout");
    fx.rt.set_prop(fx.picker, prop::LAYOUT, prop::Layout::Flow);
    fx.frame();
    assert_eq!(fx.shown(fx.rows[0]), vec![false, true], "a Flow: the same one");
    fx.rt.set_prop(fx.picker, prop::LAYOUT, prop::Layout::Row);
    fx.frame();
    assert_eq!(fx.shown(fx.rows[0]), vec![true, false], "a strip: its own");

    let own: &str = "View v {
    List picker {
        template ListItem $title=\"\" { Label text=$title }
        empty { }
        repeat rows by $item.id {
            ListItem { Button text=$item.title }
        }
    }
}
";
    let fx = Fx::new(own, 2);
    let bodies: Vec<NodeId> = fx.bodies(fx.rows[0]);
    assert_eq!(bodies.len(), 1);
    assert_eq!(fx.page.nodes[bodies[0]].kind, Kind::Button, "a row that writes its body keeps it");
}

/// What the build refuses.
#[test]
fn the_build_refuses_a_wrong_template() {
    let list = |templates: &str, row: &str, layout: &str| -> String { format!("arrangement side\nView v {{ List picker width=fill, height=fill {{\n{templates}\nempty {{ }}\nlayout {layout} {{ repeat rows by $item.id {{ {row} }} }}\n}} }}\n") };
    let refused = |src: String, part: &str| {
        let text: String = messages(&src);
        assert!(text.contains("G9019") && text.contains(part), "wanted G9019 with `{part}`:\n{text}\n{src}");
    };
    // Outside a List.
    refused("View v { Column { template ListItem { Label text=\"x\" } } }".to_string(), "in the body of a `List`");
    // A look on a line of its own: it did nothing, with no word of it.
    let text: String = messages(&list("template ListItem { background = #FF0000; Label text=\"x\" }", "ListItem", "Column"));
    assert!(text.contains("G0022") && text.contains("`background = …`"), "{text}");
    // Another kind than the List's rows.
    refused(list("template Button { Label text=\"x\" }", "ListItem", "Column"), "this List's rows are `ListItem`s");
    // Two for one layout, two with none.
    refused(list("template ListItem for_layout=Row { Label text=\"a\" }\ntemplate ListItem for_layout=Row { Label text=\"b\" }", "ListItem", "Row"), "one template a layout");
    refused(list("template ListItem { Label text=\"a\" }\ntemplate ListItem { Label text=\"b\" }", "ListItem", "Row"), "with no `for_layout=`");
    // A word that is no layout, a word that is no template's.
    refused(list("template ListItem for_layout=Grid { Label text=\"a\" }", "ListItem", "Row"), "Row, Column, Flow or Tiles");
    refused(list("template ListItem width=40 { Label text=\"a\" }", "ListItem", "Row"), "on a `template` line");
    // Two nodes.
    refused(list("template ListItem { Label text=\"a\"\n Label text=\"b\" }", "ListItem", "Row"), "holds one node");
    // A parameter named as a row's own word.
    refused(list("template ListItem $padding=4 { Label text=\"a\" }", "ListItem", "Row"), "takes itself");
    // The layout the List starts in has no template.
    refused(list("template ListItem for_layout=Row { Label text=\"a\" }", "ListItem", "Column"), "none of its templates is for it");
    // A `when` writes a layout no template covers.
    refused(list("template ListItem for_layout=Row { Label text=\"a\" }", "ListItem", "Row") + "when side { picker.layout = Flow }\n", "no template is for `Flow`");
    // The node of a template a layout takes no `visibility=`.
    refused(list("template ListItem for_layout=Row { Label text=\"a\", visibility=space_only }", "ListItem", "Row"), "takes no `visibility=`");
    // A bare word is the row's, and the row is one box for both layouts.
    refused(list("template ListItem for_layout=Row { Label text=\"a\"\nwhen selected background=#112233FF }\ntemplate ListItem { Label text=\"b\" }", "ListItem", "Row"), "one box for every layout");
    // The row's color would be drawn over by the template's node.
    refused(list("template ListItem { Panel background=#000000FF { Label text=\"a\" }\nwhen selected background=#112233FF }", "ListItem", "Row"), "drawn over it");

    // A word on a row that no template declares is no word of the row.
    let unknown: String = messages(&list("template ListItem $title=\"\" { Label text=$title }", "ListItem subtitle=\"x\"", "Column"));
    assert!(unknown.contains("G2001"), "{unknown}");
    // What passes: a layout written with every row writing its body.
    assert_eq!(messages(&(list("template ListItem for_layout=Row { Label text=\"a\" }", "ListItem { Label text=\"own\" }", "Row") + "when side { picker.layout = Flow }\n")), "");
}

/// What a build writes for a page with templates: a handler named in a
/// template is a variant of the page's `Handler` that carries the row's key,
/// and a template gets no names struct of its own.
#[test]
fn a_build_writes_a_templates_handlers_and_no_names_for_it() {
    let c = compile(TWO, &|_| None);
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let code: String = gogo_ui::emit::emit_rust_with(&c.page, "m", &gogo_ui::emit::WidgetCode { widgets: &c.widgets }).expect("the page's code");
    assert!(code.contains("Closed(gogo_ui::ItemKey)"), "the button in the template reports its row's key:\n{code}");
    assert!(code.contains("Picked(gogo_ui::ItemKey)"), "the List's own line too:\n{code}");
    let counted: String = TWO.replace("repeat rows by $item.id", "repeat rows capacity=4").replace("title=$item.title", "");
    let c = compile(&counted, &|_| None);
    let code: String = gogo_ui::emit::emit_rust_with(&c.page, "m", &gogo_ui::emit::WidgetCode { widgets: &c.widgets }).expect("the page's code");
    assert!(code.contains("Closed(usize)") && code.contains("Picked,"), "rows with no `by` have no key, so a row's button carries its number:\n{code}");
    assert!(!code.contains("Template") && !code.contains("pub struct Template"), "no names struct for a template");
    let names: &str = code.split("pub struct Names").nth(1).expect("the page's names");
    let names: &str = names.split('}').next().unwrap();
    assert!(names.contains("picker") && names.contains("rows") && !names.contains("title") && !names.contains("close"), "a template's names are its own: {names}");
}

/// The template of the layout a List's block writes shows in the first
/// look of a page, on the road that resolves from scratch too.
#[test]
fn the_first_look_shows_the_blocks_template() {
    let c = compile(TWO, &|_| None);
    let mut page: Page = c.page;
    let mut rt = Runtime::new(&page);
    let repeat: NodeId = page.find("rows").unwrap();
    rt.set_items(&mut page, repeat, &[record(1, "one")]).unwrap();
    let row: NodeId = rt.items(&page, repeat)[0];
    let look = gogo_ui::runtime::resolve(&page, &rt);
    let shown: Vec<bool> = page.children(row).map(|body| !look.gone(&page, body)).collect();
    assert_eq!(shown, vec![true, false]);
}
