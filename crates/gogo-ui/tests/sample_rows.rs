//! Sample rows: `Runtime::show_sample_rows` fills every repeat of a page
//! with made-up items its rows can show, as a tool that previews a
//! `.gogo` file with no code shows its lists.
use gogo_ui::KeptFrame;
use gogo_ui::draw::{Draw, draw};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::NodeId;
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Page, compile};

const FRAME: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 2000.0);

fn ok(src: &str) -> Page {
    let c = compile(src, &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{src}\n{:#?}", c.diags);
    c.page
}

/// The texts drawn, in the order they are drawn.
fn texts(page: &Page, rt: &Runtime) -> Vec<String> {
    let f = KeptFrame::fresh(page, resolve(page, rt), FRAME, &FixedAdvance);
    draw(page, f.frame()).iter().filter_map(|d| if let Draw::Text { text, .. } = d { Some(page.str(*text).to_string()) } else { None }).collect()
}

/// The texts drawn through the kept frame a host draws by: a Tree makes
/// the rows in view as it is laid out.
fn texts_kept(page: &mut Page, rt: &mut Runtime) -> Vec<String> {
    let mut draws: Vec<Draw> = Vec::new();
    KeptFrame::default().frame_retained(rt, page, FRAME, &FixedAdvance, &mut draws, None);
    draws.iter().filter_map(|d| if let Draw::Text { text, .. } = d { Some(page.str(*text).to_string()) } else { None }).collect()
}

/// A row that reads text, a length, a color, true or false and a word
/// gets made-up rows that fit it; at 0 its `empty { }` shows.
///
/// Red when the made-up items miss a field the row reads, or give one a
/// value its property refuses: `set_items` refuses them all.
#[test]
fn a_repeat_shows_made_up_rows_of_the_fields_it_reads() {
    let mut page: Page = ok("View v {
    Column c {
        repeat tasks by $item.id {
            empty { Label text=\"Nothing yet\" }
            Row {
                Label title text=$item.title
                Rectangle bar width=$item.share, height=8, color=$item.tint
                Label note text=$item.note, wrap=$item.wraps, visibility=$item.shown
            }
        }
    }
}");
    let tasks: NodeId = page.find("tasks").expect("repeat tasks");
    let mut rt: Runtime = Runtime::new(&page);
    assert_eq!(rt.show_sample_rows(&mut page, 3), Ok(()));
    assert_eq!(rt.items(&page, tasks).len(), 3);
    assert_eq!(texts(&page, &rt), ["Title 1", "Note 1", "Title 2", "Note 2", "Title 3", "Note 3"]);
    assert_eq!(rt.show_sample_rows(&mut page, 0), Ok(()));
    assert_eq!(texts(&page, &rt), ["Nothing yet"]);
    assert_eq!(rt.show_sample_rows(&mut page, 10), Ok(()));
    assert_eq!(rt.items(&page, tasks).len(), 10);
}

/// A Tree of three types of row gets rows of each type, with a number
/// in `level=`, and its folders open: the leaf under the first shows.
///
/// Red when the made-up items name no type, or one the Tree has no
/// template for, or its folders stay closed.
#[test]
fn a_tree_gets_made_up_rows_of_each_type() {
    let mut page: Page = ok("View v {
    Tree list width=fill, height=fill, row_height=20 {
        template TreeItem for_type=folder, $title=\"\" { Label title text=$title }
        template TreeItem for_type=note, row_height=44, $title=\"\", $done=\"\" { Column { Label title text=$title
Label done text=$done } }
        template TreeItem $title=\"\" { Label title text=$title }
        empty { }
        repeat rows by $item.path { TreeItem type=$item.type, level=$item.level, leaf=$item.is_file, title=$item.title, done=$item.done }
    }
}");
    let mut rt: Runtime = Runtime::new(&page);
    assert_eq!(rt.show_sample_rows(&mut page, 3), Ok(()));
    assert_eq!(texts_kept(&mut page, &mut rt), ["Title 1", "Title 2", "Done 2", "Title 3"]);
}

/// A counted repeat shows its first rows as its file writes them, and a
/// repeat whose item is its own key gets one text a row.
///
/// Red when either form is left with no rows.
#[test]
fn a_counted_repeat_and_a_repeat_keyed_by_its_item_get_rows() {
    let mut page: Page = ok("View v {
    Column c {
        repeat marks capacity=1 { Label text=\"mark\" }
        repeat words by $item { Label text=$item }
    }
}");
    let mut rt: Runtime = Runtime::new(&page);
    assert_eq!(rt.show_sample_rows(&mut page, 2), Ok(()));
    assert_eq!(texts(&page, &rt), ["mark", "mark", "Item 1", "Item 2"]);
}

/// A field that text and a slider's value both read fits no item: that
/// repeat is refused, and a repeat after it still gets its rows.
///
/// Red when one refusal stops the repeats after it.
#[test]
fn a_repeat_no_item_fits_leaves_the_others_filled() {
    let mut page: Page = ok("View v {
    Column c {
        repeat odd by $item.id {
            Row {
                Label text=$item.n
                Slider value=$item.n
            }
        }
        repeat fine by $item.id { Label text=$item.name }
    }
}");
    let mut rt: Runtime = Runtime::new(&page);
    let refusal: Result<(), String> = rt.show_sample_rows(&mut page, 2);
    assert!(refusal.as_ref().is_err_and(|why| why.contains("odd")), "{refusal:?}");
    assert_eq!(texts(&page, &rt), ["Name 1", "Name 2"]);
}
