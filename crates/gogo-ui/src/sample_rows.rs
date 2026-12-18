//! Sample rows: made-up items in the repeats of a page shown with no
//! code, so a tool that previews a `.gogo` file shows its lists with rows.
//!
//! A repeat's rows come from code (`Runtime::set_items`). A page shown
//! from its file alone has none, and a list of no rows shows nothing of
//! what its row looks like.

use crate::page::{Color_Straight_Srgb_4xU8_RGBA, Kind, NO_STR, NodeId, Page, PropKey, RepeatInfo, RowTypeInfo, StrId, Value};
use crate::runtime::{Item, ItemKey, ItemValue, Runtime, tree_above};
use crate::units::Epx;

/// The colors a color field takes, row after row: four that tell apart
/// on a light and on a dark background.
const SAMPLE_COLORS: [Color_Straight_Srgb_4xU8_RGBA; 4] = [
    Color_Straight_Srgb_4xU8_RGBA([0x5B, 0x8C, 0xFF, 0xFF]),
    Color_Straight_Srgb_4xU8_RGBA([0xF2, 0xB3, 0x5A, 0xFF]),
    Color_Straight_Srgb_4xU8_RGBA([0x4C, 0xC3, 0x8A, 0xFF]),
    Color_Straight_Srgb_4xU8_RGBA([0xE5, 0x64, 0x6E, 0xFF]),
];

/// Where a `value=` field sits between its control's `min=` and `max=`,
/// row after row.
const SAMPLE_FRACTIONS: [f32; 3] = [0.3, 0.6, 0.9];

impl Runtime {
    /// Shows `n` rows of made-up items in every repeat of the page: a
    /// keyed repeat gets items whose fields are the ones its row reads
    /// (`$item.title` is "Title 1", "Title 2" …; a color, a length, true
    /// or false, a word of the property's), a counted repeat shows its
    /// first `n` rows as its file writes them. At 0 the `empty { }`
    /// content shows.
    ///
    /// Needed by a tool that previews a `.gogo` file: with no code, a
    /// repeat has no rows, and the page shows nothing of what a row looks
    /// like.
    ///
    /// Gotchas: the rows of a Tree are a folder, then a leaf under it,
    /// and so on; its folders open when none of its rows is open.
    /// A field that two properties of different types read (`text=` and
    /// `value=`) fits no item: that repeat keeps the rows it had.
    ///
    /// Returns the first repeat's refusal (`set_items`), after the other
    /// repeats are filled.
    pub fn show_sample_rows(&mut self, page: &mut Page, n: usize) -> Result<(), String> {
        let mut refusal: Result<(), String> = Ok(());
        for at in 0..page.repeats.len() {
            let info: RepeatInfo = page.repeats[at];
            if !info.keyed {
                self.set_count(page, info.node, n);
                continue;
            }
            let items: Vec<Item> = sample_items(page, &info, n);
            if let Err(why) = self.set_items(page, info.node, &items) {
                if refusal.is_ok() {
                    refusal = Err(why);
                }
                continue;
            }
            // A Tree of closed folders shows half its rows: the leaves
            // are under them.
            if let Some(tree) = tree_above(page, info.node)
                && self.opened_keys(tree).is_empty()
            {
                let by: &str = page.str(info.by);
                let keys: Vec<ItemKey> = items.iter().filter_map(|item| key_of(item, by)).collect();
                self.set_opened_keys(page, tree, &keys);
            }
        }
        refusal
    }
}

/// `n` made-up items for the keyed repeat `info`: each field its row
/// reads, of the type the first property that reads it takes, its key
/// different on each row.
fn sample_items(page: &Page, info: &RepeatInfo, n: usize) -> Vec<Item> {
    // Each field once, with the first property that reads it.
    let (first, count): (u32, u32) = info.sites;
    let mut fields: Vec<(StrId, NodeId, PropKey)> = Vec::new();
    for site in &page.bind_sites[first as usize..(first + count) as usize] {
        if fields.iter().any(|(field, ..)| *field == site.field) {
            continue;
        }
        let node: NodeId = info.template.offset(site.node_off);
        let key: PropKey = page.props[(page.nodes[node].props.0 + site.prop_off) as usize].key;
        fields.push((site.field, node, key));
    }
    let types: &[RowTypeInfo] = &page.row_types[info.types.0 as usize..(info.types.0 + info.types.1) as usize];
    let type_words: Vec<String> = type_words(page, types);
    (1..=n)
        .map(|row| {
            // `by $item`: the item is its own key.
            if info.by == NO_STR {
                let shown: Option<&(StrId, NodeId, PropKey)> = fields.iter().find(|(field, ..)| page.str(*field).is_empty());
                let value: ItemValue = shown.map_or(ItemValue::Int(row as i64), |(_, node, key)| sample_value(page, page.str(info.binding), *node, *key, row));
                return Item::Value(as_key(value, page.str(info.binding), row));
            }
            let mut record: Vec<(String, ItemValue)> = fields.iter().map(|(field, node, key)| (page.str(*field).to_string(), sample_value(page, page.str(*field), *node, *key, row))).collect();
            let by: &str = page.str(info.by);
            match record.iter_mut().find(|(field, _)| field == by) {
                Some((_, value)) => *value = as_key(std::mem::replace(value, ItemValue::Bool(false)), by, row),
                None => record.push((by.to_string(), ItemValue::Int(row as i64))),
            }
            if info.type_by != NO_STR && !type_words.is_empty() {
                record.push((page.str(info.type_by).to_string(), ItemValue::Str(type_words[(row - 1) % type_words.len()].clone())));
            }
            Item::Record(record)
        })
        .collect()
}

/// The word of each type of row of a repeat, in its file's order: its
/// name, or for the body with no `for_type=` a word no other type has.
fn type_words(page: &Page, types: &[RowTypeInfo]) -> Vec<String> {
    let names: Vec<&str> = types.iter().filter(|of| of.name != NO_STR).map(|of| page.str(of.name)).collect();
    let mut other: String = "other".to_string();
    while names.contains(&other.as_str()) {
        other.push('_');
    }
    types.iter().map(|of| if of.name == NO_STR { other.clone() } else { page.str(of.name).to_string() }).collect()
}

/// The key of `item`, a made-up item whose key is field `by` (`""`: the
/// item itself).
fn key_of(item: &Item, by: &str) -> Option<ItemKey> {
    let value: &ItemValue = match item {
        Item::Value(value) => value,
        Item::Record(fields) => &fields.iter().find(|(field, _)| field == by)?.1,
    };
    match value {
        ItemValue::Str(text) => Some(ItemKey::Str(text.clone())),
        ItemValue::Int(number) => Some(ItemKey::Int(*number)),
        _ => None,
    }
}

/// `value` as a key: text and whole numbers are keys, and every other
/// value is made one of them, different on each row.
fn as_key(value: ItemValue, field: &str, row: usize) -> ItemValue {
    match value {
        ItemValue::Str(_) | ItemValue::Int(_) => value,
        ItemValue::Num(_) => ItemValue::Int(row as i64),
        _ => ItemValue::Str(sample_text(field, row)),
    }
}

/// "Title 3" for the field `title` on row 3.
fn sample_text(field: &str, row: usize) -> String {
    let mut letters = field.chars();
    match letters.next() {
        Some(head) => format!("{}{} {row}", head.to_uppercase(), letters.as_str()),
        None => format!("Item {row}"),
    }
}

/// A made-up value of field `field` on row `row` (from 1), of the type
/// property `key` of `node` takes: what `set_items` takes there.
fn sample_value(page: &Page, field: &str, node: NodeId, key: PropKey, row: usize) -> ItemValue {
    let at: usize = row - 1;
    let number = |key: PropKey| -> Option<f32> {
        match page.prop(node, key) {
            Some(Value::VNum(v)) => Some(v),
            _ => None,
        }
    };
    if key.is_color() {
        return ItemValue::Color(SAMPLE_COLORS[at % SAMPLE_COLORS.len()]);
    }
    if let Some(words) = key.closed_words() {
        return ItemValue::Str(words[0].to_string());
    }
    match key {
        // A disabled row half the time would read as a mistake.
        PropKey::Disabled => ItemValue::Bool(false),
        // A Tree's rows: a folder, then a leaf under it.
        PropKey::Level => ItemValue::Int((at % 2) as i64),
        _ if key.is_bool() => ItemValue::Bool(at % 2 == 1),
        PropKey::FontSize => ItemValue::Len(Epx(14.0)),
        PropKey::Width | PropKey::MinWidth | PropKey::MaxWidth => ItemValue::Len(Epx(80.0 + 40.0 * (at % 4) as f32)),
        PropKey::Height | PropKey::MinHeight | PropKey::MaxHeight => ItemValue::Len(Epx(24.0 + 8.0 * (at % 4) as f32)),
        PropKey::Size | PropKey::MinSize | PropKey::RowHeight => ItemValue::Len(Epx(32.0)),
        PropKey::TranslateX | PropKey::TranslateY => ItemValue::Len(Epx::ZERO),
        _ if key.is_length() => ItemValue::Len(Epx(4.0)),
        PropKey::Value if page.nodes[node].kind != Kind::Choice => {
            let (min, max): (f32, f32) = (number(PropKey::Min).unwrap_or(0.0), number(PropKey::Max).unwrap_or(100.0));
            ItemValue::Num(min + (max - min) * SAMPLE_FRACTIONS[at % SAMPLE_FRACTIONS.len()])
        }
        PropKey::Min | PropKey::Angle => ItemValue::Num(0.0),
        PropKey::Max => ItemValue::Num(100.0),
        _ if key.is_number() => ItemValue::Num(1.0),
        PropKey::Font => ItemValue::Font(None),
        // A picture or a link of a made-up name would show a mistake.
        PropKey::Source => ItemValue::Picture(crate::page::NO_IMAGE),
        PropKey::Url => ItemValue::Str(String::new()),
        _ => ItemValue::Str(sample_text(field, row)),
    }
}
