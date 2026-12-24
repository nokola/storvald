//! The numbers of one page's nodes, from one build to the next.

use std::borrow::Cow;

use crate::page::{KIND_WORDS, Kind, NO_NODE, NO_STR, Node, NodeId, Page, RepeatInfo, StrId, SubtreeEnd};
use crate::reshape::{Gone, Reshaped, count_of, numbers_after, renumbered};
use crate::units::Epx;

use super::{from_one_line, on_one_line};

/// A page as a build left it, for the next build: what tells its nodes apart,
/// and the numbers they have.
///
/// Needed so the program's code goes on with the nodes it holds: a widget's
/// struct keeps the numbers it was made with.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptPage {
    /// Its nodes in the file's order: their links, kinds and names, and where
    /// its templates are. Nothing else of the page is here.
    page: Page,
    /// By place in `page.nodes`.
    numbers: Vec<NodeId>,
    /// How many numbers were given so far.
    count: usize,
    gone: Vec<Gone>,
}

impl KeptPage {
    /// For a page no running program has: its nodes are numbered in the file's
    /// order.
    pub(crate) fn first(page: &Page) -> KeptPage {
        KeptPage { numbers: page.node_ids().collect(), count: page.nodes.len(), gone: Vec::new(), page: page.clone() }
    }

    /// The numbers for `fresh`, a new compile of this page's file.
    pub(crate) fn next(&self, fresh: &Page) -> KeptPage {
        if self.is_in_file_order() && has_nodes_of(&self.page, fresh) {
            return KeptPage::first(fresh);
        }
        // Its hidden Checks become nodes like any other.
        let mut fresh: Page = fresh.clone();
        fresh.attach_task_tail();
        let (numbers, gone) = numbers_after(&self.page, &self.numbers, self.count, &self.gone, &fresh);
        KeptPage { count: count_of(&numbers).max(self.count), numbers, gone, page: fresh }
    }

    /// Whether every node has the number the compile gives it.
    pub(crate) fn is_in_file_order(&self) -> bool {
        self.count == self.numbers.len() && self.numbers.iter().enumerate().all(|(at, node)| node.index() == at)
    }

    /// `fresh`, the page these numbers are for, with them, and what a page
    /// keeps beside it then.
    pub(crate) fn numbered(&self, mut fresh: Page) -> (Page, Reshaped) {
        fresh.attach_task_tail();
        renumbered(fresh, &self.numbers, self.count, self.gone.clone())
    }

    /// `code`, which names nodes by the numbers of the compile, with these
    /// numbers.
    pub(crate) fn in_code(&self, code: &str) -> String {
        const NODE: &str = "NodeId::new(";
        let mut parts = code.split(NODE);
        let mut out: String = parts.next().unwrap_or_default().to_string();
        for part in parts {
            out.push_str(NODE);
            let digits: usize = part.bytes().take_while(u8::is_ascii_digit).count();
            match part[..digits].parse::<usize>().ok().and_then(|at| self.numbers.get(at)) {
                Some(node) => out.push_str(&format!("{}{}", node.index(), &part[digits..])),
                None => out.push_str(part),
            }
        }
        out
    }

    /// The lines of the build's file that `read` takes in.
    pub(super) fn push_lines(&self, module: &str, out: &mut String) {
        let page: &Page = &self.page;
        out.push_str(&format!("page\t{module}\t{}\n", self.count));
        for (node, number) in page.nodes.iter().zip(&self.numbers) {
            let words: [&str; 2] = [node.name, node.widget].map(|word| page.str(word));
            out.push_str(&format!("node\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", number.index(), parent_word(node.parent), node.children.0, node.children.1, node.subtree_end.index(), node.kind.word(), on_one_line(words[0]), on_one_line(words[1])));
        }
        for repeat in &page.repeats {
            out.push_str(&format!("repeat\t{}\t{}\n", repeat.node.index(), repeat.template.index()));
        }
        for check in &page.task_templates {
            out.push_str(&format!("check\t{}\n", check.index()));
        }
        for gone in &self.gone {
            out.push_str(&format!("gone\t{}\t{}\t{}\n", gone.node.index(), gone.kind.word(), on_one_line(&gone.name)));
        }
    }

    /// A page of `count` numbers, its lines still to `read`.
    pub(super) fn of_count(count: &str) -> KeptPage {
        KeptPage { count: count.parse().unwrap_or(0), ..KeptPage::default() }
    }

    /// Takes in a line of `push_lines`: `words`, without its first one, `what`.
    pub(super) fn read(&mut self, what: &str, words: &[&str]) {
        let number = |at: usize| -> u32 { words.get(at).and_then(|word| word.parse().ok()).unwrap_or(NO_NODE.index() as u32) };
        let word = |at: usize| -> String { from_one_line(words.get(at).copied().unwrap_or_default()) };
        match what {
            "node" => {
                self.numbers.push(NodeId::new(number(0)));
                let (name, widget) = (self.add_word(word(6)), self.add_word(word(7)));
                self.page.nodes.push(Node { parent: NodeId::new(number(1)), children: (number(2), number(3)), subtree_end: SubtreeEnd::new(number(4)), kind: kind_of(&word(5)), name, widget, ..Node::EMPTY });
            }
            "repeat" => self.page.repeats.push(RepeatInfo { node: NodeId::new(number(0)), template: NodeId::new(number(1)), binding: NO_STR, by: NO_STR, capacity: 0, keyed: false, sites: (0, 0), types: (0, 0), type_by: NO_STR, row_height: Epx::ZERO, is_windowed: false }),
            "check" => self.page.task_templates.push(NodeId::new(number(0))),
            "gone" => self.gone.push(Gone { node: NodeId::new(number(0)), kind: kind_of(&word(1)), name: word(2) }),
            _ => {}
        }
    }

    /// `word`, as a text of the page. Not looked up among those there are, as
    /// `Page::intern` does: words are compared by what they say.
    fn add_word(&mut self, word: String) -> StrId {
        if word.is_empty() {
            return NO_STR;
        }
        if self.page.strings.is_empty() {
            self.page.strings.push(Cow::Borrowed(""));
        }
        self.page.strings.push(Cow::Owned(word));
        StrId::from_index(self.page.strings.len() - 1)
    }
}

/// `-` for no parent.
fn parent_word(parent: NodeId) -> String {
    if parent == NO_NODE { "-".to_string() } else { parent.index().to_string() }
}

/// A kind with no word is one a file cannot write by a word of gogo's.
fn kind_of(word: &str) -> Kind {
    KIND_WORDS.iter().find(|(of, _)| *of == word).map_or(Kind::Custom, |(_, kind)| *kind)
}

/// Whether `fresh` has the nodes of `old`, each at its place.
fn has_nodes_of(old: &Page, fresh: &Page) -> bool {
    let is_same = |(was, is): (&Node, &Node)| (was.kind.word(), was.parent, was.children, was.subtree_end) == (is.kind.word(), is.parent, is.children, is.subtree_end) && old.str(was.name) == fresh.str(is.name) && old.str(was.widget) == fresh.str(is.widget);
    old.nodes.len() == fresh.nodes.len() && old.nodes.iter().zip(&fresh.nodes).all(is_same)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with a list, and `lines` above it. `row`: what its row holds.
    fn page(lines: &str, row: &str) -> Page {
        let source: String = format!("View all {{\n    Column parts {{\n{lines}        List cards height=90 {{\n            empty {{ }}\n            repeat card by $item.key {{ ListItem {{ {row} }} }}\n        }}\n    }}\n    Label last text=\"x\"\n}}\n");
        let compiled = crate::compile::compile(&source, &|_: &str| None::<String>);
        assert!(!crate::diag::has_errors(&compiled.diags), "{source}\n{:?}", compiled.diags);
        compiled.page
    }

    /// `page` after its way through the build's file.
    fn read_again(kept: &KeptPage) -> KeptPage {
        let mut lines = String::new();
        kept.push_lines("home", &mut lines);
        let mut read = KeptPage::of_count(lines.lines().next().and_then(|line| line.rsplit('\t').next()).expect("a count"));
        for line in lines.lines().skip(1) {
            let words: Vec<&str> = line.split('\t').collect();
            read.read(words[0], &words[1..]);
        }
        read
    }

    fn number(kept: &KeptPage, name: &str) -> usize {
        kept.numbers[kept.page.find(name).unwrap_or_else(|| panic!("no `{name}`"))].index()
    }

    const ROW: &str = "Label words text=$item.key";

    /// A box above the others leaves each its number, one that is gone and comes
    /// back has its own again, and a row that holds one more part gets one run
    /// of new numbers.
    #[test]
    fn a_node_keeps_its_number_from_build_to_build() {
        let title: &str = "        Label title text=\"A\"\n";
        let first: KeptPage = KeptPage::first(&page(title, ROW));
        assert!(first.is_in_file_order() && read_again(&first).next(&page(&title.replace('A', "B"), ROW)).is_in_file_order());

        let with_help: KeptPage = read_again(&first).next(&page(&format!("        Button help text=\"?\"\n{title}"), ROW));
        for name in ["title", "cards", "card", "last"] {
            assert_eq!(number(&with_help, name), number(&first, name), "{name}");
        }
        assert_eq!(number(&with_help, "help"), first.count, "after all others");

        let without_title: KeptPage = read_again(&with_help).next(&page("        Button help text=\"?\"\n", ROW));
        assert_eq!((number(&without_title, "help"), without_title.count), (first.count, with_help.count));
        let with_both: KeptPage = read_again(&without_title).next(&page(&format!("        Button help text=\"?\"\n{title}"), ROW));
        assert_eq!(number(&with_both, "title"), number(&first, "title"));

        let row: String = format!("{ROW}; Label more text=\"m\"");
        let other_row: KeptPage = read_again(&with_both).next(&page(title, &row));
        assert_eq!(number(&other_row, "card"), number(&first, "card"));
        let repeat: &RepeatInfo = &other_row.page.repeats[0];
        let run: Vec<usize> = (repeat.template.index()..other_row.page.nodes[repeat.template].subtree_end.index()).map(|at| other_row.numbers[at].index()).collect();
        assert_eq!(run, (with_both.count..with_both.count + run.len()).collect::<Vec<usize>>());
    }

    /// The page and its code say the same numbers, and a walk over the page
    /// finds its nodes in the file's order.
    #[test]
    fn a_numbered_page_reads_as_its_file_does() {
        let first: KeptPage = KeptPage::first(&page("", ROW));
        let fresh: Page = page("        Button help text=\"?\"\n", ROW);
        let kept: KeptPage = first.next(&fresh);
        let help: usize = fresh.find("help").expect("the box").index();
        assert_eq!(kept.in_code(&format!("{{ help: NodeId::new({help}), root: gogo_ui::NodeId::new(0), other: NodeId::new(row) }}")), format!("{{ help: NodeId::new({}), root: gogo_ui::NodeId::new(0), other: NodeId::new(row) }}", first.count));
        let (shown, _reshaped) = kept.numbered(fresh.clone());
        assert_eq!(shown.find("help").map(NodeId::index), Some(first.count));
        assert_eq!(shown.repeats[0].node.index(), number(&first, "card"));
        #[cfg(feature = "hot-reload")]
        {
            let shown = Page { reshaped: Some(Box::new(_reshaped)), ..shown };
            let words = |page: &Page| -> Vec<(Kind, String)> { page.descendants(NodeId::new(0)).map(|node| (page.nodes[node].kind, page.str(page.nodes[node].name).to_string())).collect() };
            assert_eq!(words(&shown), words(&fresh));
        }
    }

    /// On a page that runs, a box the file gains has one number, from the save
    /// that shows first and from the build after it, and a row that was there
    /// keeps its place: the program's code holds both by their numbers.
    #[cfg(feature = "hot-reload")]
    #[test]
    fn a_page_that_runs_keeps_the_numbers_of_its_rows() {
        use crate::runtime::{Item, ItemValue, Runtime};
        let first: Page = page("", ROW);
        let mut kept: KeptPage = KeptPage::first(&first);
        let mut shown: Page = first.clone();
        shown.leave_room(20);
        let (mut rt, mut input) = (Runtime::new(&shown), crate::input::Input::new());
        let card: NodeId = shown.find("card").expect("the repeat");
        let items: Vec<Item> = ["a", "b"].map(|key| Item::Record(vec![("key".to_string(), ItemValue::Str(key.to_string()))])).to_vec();
        rt.set_items(&mut shown, card, &items).expect("two rows");
        let rows: Vec<NodeId> = rt.items(&shown, card);
        let row_words = |shown: &Page, rt: &Runtime| -> Vec<String> { rt.items(shown, card).iter().map(|row| shown.descendants(*row).find_map(|node| rt.text_of(shown, node)).unwrap_or_default().to_string()).collect() };

        let mut lines = String::new();
        for name in ["help", "more"] {
            lines.push_str(&format!("        Button {name} text=\"?\"\n"));
            let fresh: Page = page(&lines, ROW);
            let saved: Page = crate::reshape::numbered_as(&shown, fresh.clone()).expect("the save shows");
            kept = kept.next(&fresh);
            let (built, reshaped) = kept.numbered(fresh);
            crate::reload::renumber(&mut shown, &mut rt, &mut input, Page { reshaped: Some(Box::new(reshaped)), ..built });
            let number: Option<NodeId> = shown.find(name);
            assert!(number.is_some_and(|node| rows.iter().all(|row| node < *row)), "{name} is {number:?}, and the rows {rows:?}");
            assert_eq!(saved.find(name), number, "{name}");
            assert_eq!((rt.items(&shown, card), row_words(&shown, &rt)), (rows.clone(), vec!["a".to_string(), "b".to_string()]));
        }
        rt.set_items(&mut shown, card, &[items, vec![Item::Record(vec![("key".to_string(), ItemValue::Str("c".to_string()))])]].concat()).expect("three rows");
        assert_eq!((rt.items(&shown, card)[..2].to_vec(), row_words(&shown, &rt).len()), (rows, 3));
    }
}
