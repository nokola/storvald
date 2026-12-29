//! The grammar from `gogo-spec.md` (EBNF). Commas separate members;
//! a trailing comma continues the line; `{` must sit on the node's line.

use crate::ast::{AstItem, AstNode, AstProp, AstValue, Document, MathOp};
use crate::diag::Diagnostic;
use crate::lexer::{Tok, Token, lex};

/// Every word gogo reads for itself: the words that open a line, the
/// clause and step words, the state words, the value words and the action
/// names.
///
/// Needed so the parser and the compiler agree on what a keyword is: a
/// widget cannot be named one (G5001), because the name would be read as
/// the keyword wherever an instance is written. The parser's own word
/// lists below are parts of it (`the_parsers_words_are_keywords`).
pub(crate) const KEYWORDS: &[&str] = &[
    // Lines that are not nodes.
    "when", "transition", "anim", "repeat", "uses", "widget", "control", "style", "theme", "text_theme", "atlas", "slice", "arrangement", "allow", "layout", "choice", "empty", "key", "page", "backdrop", "template", "page_transition",
    // The slots of a `page_transition`, and what its `each` names.
    "forward_enter", "forward_exit", "back_enter", "back_exit", "page_item", "page_shared_item", "page_strip", "fly",
    // Lines of a widget body.
    "slot", "seat", "gap", "row", "skip", "script", "behavior", "keys", "signal", "state", "state_builtin", "code",
    // Clause and step words.
    "as", "by", "in", "and", "then", "play", "each", "group", "delay",
    // States, and the two words that stand for one.
    "held", "hovered", "focused", "focus_within", "disabled", "selected", "opened", "leaf", "menu_opened", "maximized", "base", "any", "screen",
    // Values and flags.
    "true", "false", "fill", "hug", "signals", "interactive",
    // Actions.
    "go", "toggle", "emit",
];

/// Reserved words that are never a node name.
const FLAGS: &[&str] = &["signals"];
/// Line heads that carry a NAME LIST, never a single node name
/// (`state_builtin hovered, focused`): every bare word is an entry.
const LIST_HEADS: &[&str] = &["state", "state_builtin", "signal", "keys"];

pub fn parse(source: &str, diags: &mut Vec<Diagnostic>) -> Document {
    let tokens = lex(source, diags);
    let mut p = Parser { tokens, pos: 0, diags };
    let items = p.items(false);
    refuse_calculations_nothing_reads(&items, false, diags);
    Document { items }
}

/// Refuses a calculation (`$w * 2`) written where nothing reads one.
///
/// Needed because a step of an anim alone takes a calculation, in its
/// `from=`, `to=` and `offset=`. Anywhere else the reader of the property
/// would find no number and say so in its own words, or say nothing.
///
/// `is_in_anim`: the items are inside an `anim` or a `page_transition`.
fn refuse_calculations_nothing_reads(items: &[AstItem], is_in_anim: bool, diags: &mut Vec<Diagnostic>) {
    fn refuse(value: &AstValue, is_read: bool, line: u32, diags: &mut Vec<Diagnostic>) {
        match value {
            AstValue::Math { .. } | AstValue::Negated(_) if is_read => {}
            // The spelling of an alpha until `/` came to divide.
            AstValue::Math { op: crate::ast::MathOp::Divide, left, right } if matches!(**left, AstValue::Ident { .. } | AstValue::Ref { .. } | AstValue::Color { .. }) && matches!(**right, AstValue::Num { .. }) => {
                let color: String = match &**left {
                    AstValue::Ident { word, .. } => word.clone(),
                    AstValue::Ref { name, .. } => format!("${name}"),
                    _ => "#RRGGBB".to_string(),
                };
                let amount: f32 = right.as_num().unwrap_or(0.5);
                diags.push(Diagnostic::error("G0007", line, format!("`{color}/{amount}` — `/` divides; a color's alpha is written `alpha({color}, {amount})`")));
            }
            AstValue::Math { .. } | AstValue::Negated(_) => diags.push(Diagnostic::error("G0091", line, "a calculation is read in a step of an anim alone, in its `from=`, `to=` and `offset=` — write the number here".to_string())),
            AstValue::List(values) | AstValue::Call { args: values, .. } => values.iter().for_each(|value| refuse(value, false, line, diags)),
            AstValue::Named { value, .. } => refuse(value, false, line, diags),
            AstValue::Range(from, to) => {
                refuse(from, false, line, diags);
                refuse(to, false, line, diags);
            }
            _ => {}
        }
    }
    for item in items {
        match item {
            AstItem::Node(node) => {
                let is_in_anim: bool = is_in_anim || matches!(node.type_word.as_str(), "anim" | "page_transition");
                // The line's own word: after `and` or `then` it is the
                // line's name. A line that moves a box takes a
                // calculation; an `each`, a `group` or a `play` holds
                // such lines and takes none itself.
                let word: &str = if matches!(node.type_word.as_str(), "and" | "then") { node.name.as_deref().unwrap_or("") } else { node.type_word.as_str() };
                let is_moving_line: bool = !matches!(word, "each" | "group" | "play" | "key" | "delay" | "anim" | "page_transition");
                for p in node.props.iter().chain(&node.params) {
                    refuse(&p.value, is_in_anim && is_moving_line && matches!(p.key.as_str(), "from" | "to" | "offset"), p.line, diags);
                }
                for value in node.args.iter().chain(node.clauses.iter().map(|(_, value)| value)) {
                    refuse(value, false, node.line, diags);
                }
                refuse_calculations_nothing_reads(&node.children, is_in_anim, diags);
            }
            AstItem::Assign { value, line, .. } => refuse(value, false, *line, diags),
        }
    }
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    diags: &'a mut Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Tok {
        &self.tokens[self.pos.min(self.tokens.len() - 1)].tok
    }

    fn peek_at(&self, ahead: usize) -> &Tok {
        &self.tokens[(self.pos + ahead).min(self.tokens.len() - 1)].tok
    }

    fn line(&self) -> u32 {
        self.tokens[self.pos.min(self.tokens.len() - 1)].line
    }

    fn next(&mut self) -> Tok {
        let t = self.tokens[self.pos.min(self.tokens.len() - 1)].tok.clone();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn error(&mut self, code: &str, message: String) {
        let line = self.line();
        self.diags.push(Diagnostic::error(code, line, message));
    }

    fn skip_newlines(&mut self) {
        while *self.peek() == Tok::Newline {
            self.pos += 1;
        }
    }

    /// `font_family { light = "…" … }`, the value of a `$name`: a call
    /// named `font_family` whose arguments are its rows, each a
    /// `Named` (the row's word and its value).
    ///
    /// Needed as a block and not as a call in parentheses: a family is
    /// a row for each font file, one under another, as a `theme` block
    /// holds its values.
    fn font_family(&mut self) -> Option<AstValue> {
        self.pos += 2; // `font_family {`
        let mut rows: Vec<AstValue> = Vec::new();
        loop {
            self.skip_newlines();
            match self.next() {
                Tok::RBrace => break,
                Tok::Ident { word, .. } => {
                    if self.next() != Tok::Eq {
                        self.error("G6012", format!("a row of a `font_family` is `<weight> = \"<font file>\"` — `{word}` needs `= \"…\"`"));
                        self.recover();
                        return None;
                    }
                    let value: AstValue = self.value()?;
                    rows.push(AstValue::Named { name: word, value: Box::new(value) });
                }
                _ => {
                    self.error("G6012", "a `font_family { … }` holds a row for each font file: `light = \"res://fonts/Light.ttf\"`, one under another, then `}`".to_string());
                    self.recover();
                    return None;
                }
            }
        }
        Some(AstValue::Call { name: "font_family".to_string(), args: rows })
    }

    /// Items until `}` (inside a block) or EOF.
    fn items(&mut self, in_block: bool) -> Vec<AstItem> {
        let mut items = Vec::new();
        loop {
            self.skip_newlines();
            match self.peek() {
                Tok::Eof => {
                    if in_block {
                        self.error("G0002", "missing `}`".to_string());
                    }
                    return items;
                }
                Tok::RBrace => {
                    if in_block {
                        self.pos += 1;
                    } else {
                        self.error("G0011", "unexpected `}`".to_string());
                        self.pos += 1;
                        continue;
                    }
                    return items;
                }
                _ => {}
            }
            if let Some(item) = self.item() {
                items.push(item);
            }
        }
    }

    fn item(&mut self) -> Option<AstItem> {
        let line = self.line();
        match self.next() {
            Tok::Ref { name, .. } => {
                // `$name = value`
                if self.next() != Tok::Eq {
                    self.diags.push(Diagnostic::error("G0012", line, format!("`${name}` needs `= value` here")));
                    self.recover();
                    return None;
                }
                if name.contains('.') {
                    self.error("G9008", format!("`${name}` — a value name holds no `.` (`$x.field` reads a repeat item; theme values and widget params are flat)"));
                }
                let is_font_family: bool = matches!(self.peek(), Tok::Ident { word, .. } if word == "font_family") && *self.peek_at(1) == Tok::LBrace;
                let value = if is_font_family { self.font_family()? } else { self.value()? };
                self.terminator();
                Some(AstItem::Assign { key: name, dollar: true, value, line })
            }
            Tok::Ident { word, .. } => {
                if *self.peek() == Tok::Eq {
                    // `node.prop = value` (a when response) or `prop = value`.
                    self.pos += 1;
                    let value = self.value()?;
                    self.terminator();
                    return Some(AstItem::Assign { key: word, dollar: false, value, line });
                }
                self.node(word, line).map(AstItem::Node)
            }
            other => {
                self.error("G0013", format!("expected a node type or `$value`, found {}", describe(&other)));
                self.recover();
                None
            }
        }
    }

    /// Skips to the end of the line (error recovery).
    fn recover(&mut self) {
        loop {
            match self.peek() {
                Tok::Newline | Tok::Eof => return,
                Tok::RBrace => return,
                Tok::LBrace => {
                    // Skip the whole block so its children don't parse as siblings.
                    let mut depth = 0;
                    loop {
                        match self.next() {
                            Tok::LBrace => depth += 1,
                            Tok::RBrace => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            Tok::Eof => return,
                            _ => {}
                        }
                    }
                    return;
                }
                _ => self.pos += 1,
            }
        }
    }

    fn terminator(&mut self) {
        match self.peek() {
            Tok::Newline => self.pos += 1,
            Tok::Eof | Tok::RBrace => {}
            other => {
                let msg = format!("expected end of line, found {}", describe(other));
                self.error("G0014", msg);
                self.recover();
            }
        }
    }

    fn node(&mut self, type_word: String, line: u32) -> Option<AstNode> {
        let mut node = AstNode { type_word, line, ..Default::default() };
        let mut need_comma = false;
        loop {
            match self.peek().clone() {
                Tok::Comma => {
                    self.pos += 1;
                    need_comma = false;
                    // A trailing comma continues onto the next line.
                    if *self.peek() == Tok::Newline {
                        self.skip_newlines();
                    }
                    if *self.peek() == Tok::LBrace {
                        self.error("G0015", "a comma before `{` is not allowed — the block opens after the line's last word (`Button ok text=\"OK\" {`)".to_string());
                    }
                    continue;
                }
                Tok::Newline if self.continues_after_name(&node) => {
                    self.skip_newlines();
                }
                Tok::Newline | Tok::Eof | Tok::RBrace => break,
                Tok::LBrace => {
                    self.pos += 1;
                    node.children = self.items(true);
                    break;
                }
                Tok::Style(s) => {
                    self.pos += 1;
                    node.styles.push(s);
                    need_comma = false;
                }
                Tok::Arrow => {
                    self.pos += 1;
                    match self.next() {
                        Tok::Ident { word, .. } => node.arrows.push(word),
                        other => {
                            self.error("G0016", format!("`->` needs a state name, found {}", describe(&other)));
                        }
                    }
                    need_comma = false;
                }
                Tok::Ident { word, opacity, pos } => {
                    let next_is_eq = self.tokens.get(self.pos + 1).map(|t| t.tok == Tok::Eq).unwrap_or(false);
                    // Keyword-anchored clauses, on the lines that take
                    // them: `repeat x as $t by $t.id`, `slot p automatic=length
                    // by $value in $min..$max`, `behavior slider by $value in
                    // $min..$max` (GP52). Comma-free (the keyword
                    // delimits); fixed order — introduce, then use.
                    // `each page_item as $item`: the name its steps
                    // read the item's own numbers by. The line may start
                    // with `and` or `then`, and `each` is then its name.
                    let is_each_line: bool = node.type_word == "each" || (matches!(node.type_word.as_str(), "and" | "then") && node.name.as_deref() == Some("each"));
                    let clause_here = (node.type_word == "repeat" && matches!(word.as_str(), "as" | "by")) || (matches!(node.type_word.as_str(), "slot" | "behavior") && matches!(word.as_str(), "by" | "in")) || (is_each_line && word == "as");
                    if clause_here && !next_is_eq {
                        self.pos += 1;
                        let has = |k: &str| node.clauses.iter().any(|(c, _)| c == k);
                        if has(&word) {
                            self.error("G9002", format!("duplicate `{word}` clause"));
                        } else if word == "as" && has("by") {
                            self.error("G9002", format!("'as' comes before 'by' — introduce the binding, then key it (`repeat {} as $x by $x.<field>`)", node.name.as_deref().unwrap_or("x")));
                        } else if word == "by" && has("in") {
                            self.error("G5107", "'by' comes before 'in' — name the driver, then its range (`automatic=length by $value in $min..$max`)".to_string());
                        }
                        let Some(v) = self.value() else { break };
                        node.clauses.push((word, v));
                        need_comma = false;
                        continue;
                    }
                    // `state_builtin hovered, focused`: every bare word is an
                    // entry; on a `signal` line an entry may carry its
                    // value's type (`value_changed(f64)`), a call here.
                    if LIST_HEADS.contains(&node.type_word.as_str()) && !next_is_eq {
                        if need_comma {
                            self.error("G0017", format!("missing `,` before `{word}` — names are comma-separated"));
                        }
                        self.pos += 1;
                        if *self.peek() == Tok::LParen {
                            node.args.push(self.call(word));
                        } else {
                            node.args.push(AstValue::Ident { word, opacity, pos });
                        }
                        need_comma = true;
                        continue;
                    }
                    // `when open screen.landscape`: the words after the first
                    // are more conditions (the compiler caps them at two).
                    let when_condition = node.type_word == "when" && node.name.is_some() && !next_is_eq && opacity.is_none() && pos.is_none();
                    // `then group drop …` / `and play appear`: the word after the
                    // connective's step word is that step's own name.
                    let step_name = matches!(node.type_word.as_str(), "and" | "then") && matches!(node.name.as_deref(), Some("group") | Some("each") | Some("play")) && node.args.is_empty() && node.props.is_empty() && !next_is_eq;
                    // `transition commandBar.opacity duration=0.4`: the
                    // first `key=` ends the target list, as `-> edit`
                    // ends a pose rule's endpoints.
                    let transition_payload = node.type_word == "transition" && next_is_eq && node.props.is_empty();
                    if need_comma && !step_name && !when_condition && !transition_payload {
                        self.missing_comma(&node, format!("`{word}`"));
                    }
                    self.pos += 1;
                    if step_name || when_condition {
                        node.args.push(AstValue::Ident { word, opacity, pos });
                        need_comma = false;
                        continue;
                    }
                    if *self.peek() == Tok::Eq {
                        self.pos += 1;
                        // The parameters are kept apart from the other
                        // words, so their order is known here alone.
                        if word == "for" && node.type_word == "widget" && !node.params.is_empty() {
                            self.error("G5001", "`for=` comes first — the reader knows the host before the parameters; reorder: `widget Name for=…, $param=…`".to_string());
                        }
                        let Some(value) = self.value() else { break };
                        node.props.push(AstProp { key: word, value, line: self.line(), origin: crate::ast::ORIGIN_UNSET });
                    } else if FLAGS.contains(&word.as_str()) {
                        // A reserved flag is its own delimiter, so no comma
                        // before the next member (`Button signals text=$x`) —
                        // the rule the name and repeat's `as`/`by` clauses
                        // already follow; a comma stays legal (GPAR98).
                        node.flags.push(word);
                        need_comma = false;
                        continue;
                    } else if *self.peek() == Tok::LParen {
                        node.args.push(self.call(word));
                    } else if word == "interactive" && !matches!(node.type_word.as_str(), "widget" | "control") {
                        // The bare-word typo net (D103): `Button interactive`
                        // would silently become the node's NAME, and the
                        // input switch would stay off.
                        self.error("G0046", "`interactive` is a property, not a name or flag — did you mean `interactive=true`?".to_string());
                    } else if node.name.is_none() && node.args.is_empty() && node.props.is_empty() && opacity.is_none() && pos.is_none() && !is_value_word(&node.type_word, &word) {
                        // The name: no comma after it (`Button ok .Tool text="x"`).
                        node.name = Some(word);
                        continue;
                    } else {
                        node.args.push(AstValue::Ident { word, opacity, pos });
                    }
                    need_comma = true;
                }
                Tok::Ref { name, opacity, pos } => {
                    if need_comma {
                        self.missing_comma(&node, format!("`${name}`"));
                    }
                    self.pos += 1;
                    if *self.peek() == Tok::Eq {
                        self.pos += 1;
                        if name.contains('.') {
                            self.error("G9008", format!("`${name}` — a parameter name holds no `.` (`$x.field` reads a repeat item; widget params are flat)"));
                        }
                        if node.params.iter().any(|p| p.key == name) {
                            self.error("G0018", format!("duplicate parameter `${name}`"));
                        }
                        let Some(value) = self.value() else { break };
                        node.params.push(AstProp { key: name, value, line: self.line(), origin: crate::ast::ORIGIN_UNSET });
                    } else {
                        node.args.push(AstValue::Ref { name, opacity, pos });
                    }
                    need_comma = true;
                }
                _ => {
                    if need_comma {
                        let d = describe(self.peek());
                        self.missing_comma(&node, d);
                    }
                    let Some(v) = self.value() else { break };
                    node.args.push(v);
                    need_comma = true;
                }
            }
        }
        if *self.peek() == Tok::Newline {
            self.pos += 1;
        }
        if LIST_HEADS.contains(&node.type_word.as_str()) && node.args.is_empty() {
            self.diags.push(Diagnostic::error("G0076", line, format!("`{}` needs at least one name (`{} hovered, focused`)", node.type_word, node.type_word)));
        }
        // Duplicate property on one node = parse error.
        for i in 0..node.props.len() {
            if node.props[..i].iter().any(|p| p.key == node.props[i].key) {
                let key = node.props[i].key.clone();
                self.diags.push(Diagnostic::error("G0018", line, format!("duplicate property `{key}`")));
            }
        }
        Some(node)
    }

    /// The error for a member written after another with no comma between
    /// them; `before` is the member, as the message shows it.
    ///
    /// A node whose first word is `x` and a number (`Rectangle x0 10x10`)
    /// is told what that word is: the size shorthand for "0 tall".
    /// Needed because a reader who meant `x0` as the node's name looks
    /// for a missing comma, and the comma is not the mistake.
    fn missing_comma(&mut self, node: &AstNode, before: String) {
        if let (None, [AstValue::Size { w: None, h: Some(h) }], true) = (&node.name, node.args.as_slice(), node.props.is_empty() && node.styles.is_empty()) {
            self.error("G0017", format!("missing `,` before {before} — `x{h}` is read as a size ({h} tall); meant as the node's name, it needs another one: a name cannot be `x` and a number"));
            return;
        }
        self.error("G0017", format!("missing `,` before {before}"));
    }

    /// `Layers wheelTouchTarget` alone on its line, members on the next
    /// (files are written this way): the line continues when the next line
    /// opens with a size or a `key=` member — never with a node type.
    fn continues_after_name(&self, node: &AstNode) -> bool {
        if node.name.is_none() || !node.args.is_empty() || !node.props.is_empty() || !node.styles.is_empty() {
            return false;
        }
        let mut i = self.pos;
        while self.tokens.get(i).map(|t| t.tok == Tok::Newline).unwrap_or(false) {
            i += 1;
        }
        match self.tokens.get(i).map(|t| &t.tok) {
            Some(Tok::Size { .. }) => true,
            Some(Tok::Ident { .. }) => self.tokens.get(i + 1).map(|t| t.tok == Tok::Eq).unwrap_or(false),
            _ => false,
        }
    }

    fn call(&mut self, name: String) -> AstValue {
        self.pos += 1; // (
        let mut args = Vec::new();
        loop {
            match self.peek() {
                Tok::RParen => {
                    self.pos += 1;
                    break;
                }
                Tok::Comma => self.pos += 1,
                Tok::Eof | Tok::Newline => {
                    self.error("G0019", format!("missing `)` in `{name}(`"));
                    break;
                }
                // `arc(from=-135, sweep=270)` — a named argument
                // (GPAR32: the production; the call site owns the names).
                Tok::Ident { word, opacity: None, pos: None } if self.peek_at(1) == &Tok::Eq => {
                    let aname = word.clone();
                    self.pos += 2;
                    match self.value() {
                        Some(v) => args.push(AstValue::Named { name: aname, value: Box::new(v) }),
                        None => break,
                    }
                }
                _ => match self.value() {
                    Some(v) => args.push(v),
                    None => break,
                },
            }
        }
        if name == "alpha" {
            return self.alpha(args);
        }
        AstValue::Call { name, args }
    }

    /// `alpha($accent, 0.3)`: the color with that alpha in place of its
    /// own, and `@0.24` after the `)` for a gradient stop's place.
    ///
    /// Needed as a call because `/` divides: the color was written
    /// `$accent/0.3` until calculations came.
    fn alpha(&mut self, args: Vec<AstValue>) -> AstValue {
        const SHAPE: &str = "`alpha(<color>, <0..1>)` — the color, then the alpha it gets: `alpha(black, 0.5)`";
        let place: Option<f32> = match self.peek() {
            Tok::At(place) => {
                let place: f32 = *place;
                self.pos += 1;
                Some(place)
            }
            _ => None,
        };
        let mut args = args.into_iter();
        let (Some(color), Some(amount), None) = (args.next(), args.next(), args.next()) else {
            self.error("G0007", SHAPE.to_string());
            return AstValue::Color { rgba: [0, 0, 0, 0xFF], opacity: None, pos: place };
        };
        let amount: Option<f32> = match amount.folded() {
            Some(amount) if (0.0..=1.0).contains(&amount) => Some(amount),
            Some(amount) => {
                self.error("G0007", format!("`alpha(…, {amount})` — an alpha is 0..1 (`alpha(black, 0.5)`)"));
                None
            }
            None => {
                self.error("G0007", format!("{SHAPE}; the alpha is a written number"));
                None
            }
        };
        match color {
            AstValue::Ident { word, opacity: None, pos: None } => AstValue::Ident { word, opacity: amount, pos: place },
            AstValue::Ref { name, opacity: None, pos: None } => AstValue::Ref { name, opacity: amount, pos: place },
            AstValue::Color { rgba, opacity: None, pos: None } => AstValue::Color { rgba, opacity: amount, pos: place },
            _ => {
                self.error("G0007", SHAPE.to_string());
                AstValue::Color { rgba: [0, 0, 0, 0xFF], opacity: None, pos: place }
            }
        }
    }

    fn value(&mut self) -> Option<AstValue> {
        let v = self.sum()?;
        if *self.peek() == Tok::DotDot {
            self.pos += 1;
            let end = self.sum()?;
            return Some(AstValue::Range(Box::new(v), Box::new(end)));
        }
        Some(v)
    }

    /// A value, or a calculation of values with `+` and `-` between
    /// them: `40 + 150 * $item.index`.
    fn sum(&mut self) -> Option<AstValue> {
        let mut left: AstValue = self.product()?;
        loop {
            let op: MathOp = match self.peek() {
                Tok::Plus => MathOp::Add,
                Tok::Minus => MathOp::Subtract,
                // `$a -1`: the lexer read the minus as the number's own.
                // After a value it subtracts.
                Tok::Num { value, .. } if value.is_sign_negative() => {
                    let at: usize = self.pos;
                    if let Tok::Num { value, .. } = &mut self.tokens[at].tok {
                        *value = -*value;
                    }
                    let right: AstValue = self.product()?;
                    left = AstValue::Math { op: MathOp::Subtract, left: Box::new(left), right: Box::new(right) };
                    continue;
                }
                _ => return Some(left),
            };
            self.pos += 1;
            let right: AstValue = self.product()?;
            left = AstValue::Math { op, left: Box::new(left), right: Box::new(right) };
        }
    }

    /// A value, or values with `*` and `/` between them.
    fn product(&mut self) -> Option<AstValue> {
        let mut left: AstValue = self.signed()?;
        loop {
            let op: MathOp = match self.peek() {
                Tok::Star => MathOp::Multiply,
                Tok::Slash => MathOp::Divide,
                _ => return Some(left),
            };
            self.pos += 1;
            let right: AstValue = self.signed()?;
            left = AstValue::Math { op, left: Box::new(left), right: Box::new(right) };
        }
    }

    /// A value, one with a minus before it (`-$item.index`), or a
    /// calculation in parentheses.
    fn signed(&mut self) -> Option<AstValue> {
        match self.peek() {
            Tok::Minus => {
                self.pos += 1;
                Some(AstValue::Negated(Box::new(self.signed()?)))
            }
            Tok::LParen => {
                self.pos += 1;
                let inside: AstValue = self.sum()?;
                if *self.peek() == Tok::RParen {
                    self.pos += 1;
                } else {
                    self.error("G0019", "missing `)` after a calculation".to_string());
                }
                Some(inside)
            }
            _ => self.value_one(),
        }
    }

    fn value_one(&mut self) -> Option<AstValue> {
        let line = self.line();
        let t = self.next();
        Some(match t {
            Tok::Ident { word, opacity, pos } => {
                if word == "true" {
                    AstValue::Bool(true)
                } else if word == "false" {
                    AstValue::Bool(false)
                } else if *self.peek() == Tok::LParen {
                    self.call(word)
                } else {
                    AstValue::Ident { word, opacity, pos }
                }
            }
            Tok::Index { word, index } => AstValue::Index { word, index },
            Tok::Num { value, unit } => AstValue::Num { value, unit },
            Tok::Size { w, h } => AstValue::Size { w, h },
            Tok::Color { rgba, opacity, pos } => AstValue::Color { rgba, opacity, pos },
            Tok::Str { text, key } => AstValue::Str { text, key, line },
            Tok::Rich { text, key } => AstValue::Rich { text, key, line },
            Tok::Ref { name, opacity, pos } => AstValue::Ref { name, opacity, pos },
            Tok::LBracket => {
                let mut items = Vec::new();
                loop {
                    self.skip_newlines();
                    match self.peek() {
                        Tok::RBracket => {
                            self.pos += 1;
                            break;
                        }
                        Tok::Comma => self.pos += 1,
                        Tok::Eof => {
                            self.error("G0020", "missing `]`".to_string());
                            break;
                        }
                        _ => match self.value() {
                            Some(v) => items.push(v),
                            None => break,
                        },
                    }
                }
                AstValue::List(items)
            }
            other => {
                self.diags.push(Diagnostic::error("G0021", line, format!("expected a value, found {}", describe(&other))));
                self.recover();
                return None;
            }
        })
    }
}

/// Words that are values, never node names, in a positional slot
/// (`gap fill`, `transition any`, `Check true`). `fill`/`hug` are
/// contextual: after a control type they are a plain name (`Rectangle
/// fill 26x26`). A `transition` line names nothing — its first word is
/// the from-endpoint (`transition wide -> any`).
fn is_value_word(type_word: &str, word: &str) -> bool {
    matches!(word, "any" | "base" | "true" | "false") || (type_word == "gap" && matches!(word, "fill" | "hug")) || type_word == "transition"
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Ident { word, .. } => format!("`{word}`"),
        Tok::Index { word, index } => format!("`{word}[{index}]`"),
        Tok::Style(s) => format!("`.{s}`"),
        Tok::Ref { name, .. } => format!("`${name}`"),
        Tok::Str { text, .. } => format!("\"{text}\""),
        Tok::Rich { text, .. } => format!("rich\"{text}\""),
        Tok::Num { value, .. } => format!("`{value}`"),
        Tok::Size { .. } => "a size".to_string(),
        Tok::Color { .. } => "a color".to_string(),
        Tok::Arrow => "`->`".to_string(),
        Tok::DotDot => "`..`".to_string(),
        Tok::Plus => "`+`".to_string(),
        Tok::Minus => "`-`".to_string(),
        Tok::Star => "`*`".to_string(),
        Tok::Slash => "`/`".to_string(),
        Tok::At(place) => format!("`@{place}`"),
        Tok::Comma => "`,`".to_string(),
        Tok::Eq => "`=`".to_string(),
        Tok::LBrace => "`{`".to_string(),
        Tok::RBrace => "`}`".to_string(),
        Tok::LBracket => "`[`".to_string(),
        Tok::RBracket => "`]`".to_string(),
        Tok::LParen => "`(`".to_string(),
        Tok::RParen => "`)`".to_string(),
        Tok::Newline => "end of line".to_string(),
        Tok::Eof => "end of file".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(src: &str) -> Document {
        let mut diags = Vec::new();
        let d = parse(src, &mut diags);
        assert!(diags.is_empty(), "{diags:?}");
        d
    }

    fn first(d: &Document) -> &AstNode {
        match &d.items[0] {
            AstItem::Node(n) => n,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn spec_example_parses_to_the_expected_shape() {
        let d = doc(r#"
// styles/theme.gogo
$accent        = #E51400FF
theme dark {
    $accent = #FF6B4AFF   // active via set_theme_variant("dark")
}
style ToolButton min_height=36, tap_pulse=true
widget LabeledSlider $label="", $min=0, $max=100, $value=0 {
    Column spacing=4 {
        Label text=$label
        Slider min=$min, max=$max, value=$value
    }
}
Panel visibility=gone, halign=center, valign=bottom, margin_bottom=72 {
    Column spacing=8, min_width=240 {
        LabeledSlider sizeSlider label="Size"/size, min=1, max=300, value=80
        Layers preview size=220x110
    }
}
"#);
        assert_eq!(d.items.len(), 5);
        assert!(matches!(&d.items[0], AstItem::Assign { key, dollar: true, .. } if key == "accent"));
        let theme = match &d.items[1] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(theme.type_word, "theme");
        assert_eq!(theme.name.as_deref(), Some("dark"));
        assert_eq!(theme.children.len(), 1);
        let widget = match &d.items[3] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(widget.params.len(), 4);
        let panel = match &d.items[4] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(panel.type_word, "Panel");
        assert_eq!(panel.name, None);
        assert_eq!(panel.props.len(), 4);
        let column = match &panel.children[0] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        let slider = match &column.children[0] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(slider.name.as_deref(), Some("sizeSlider"));
        assert!(matches!(&slider.props[0].value, AstValue::Str { text, key: Some(k), .. } if text == "Size" && k == "size"), "{:?}", slider.props[0].value);
        let preview = match &column.children[1] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(preview.props[0].value, AstValue::Size { w: Some(220.0), h: Some(110.0) });
    }

    #[test]
    fn members_in_canonical_order_and_line_continuation() {
        let d = doc("Button okButton .ToolButton halign=center, text=\"OK\",\n    min_width=120, on:activate=save { Label x text=\"a\" }\n");
        let b = first(&d);
        assert_eq!(b.name.as_deref(), Some("okButton"));
        assert_eq!(b.styles, vec!["ToolButton"]);
        assert_eq!(b.props.len(), 4);
        assert_eq!(b.props[3].key, "on:activate");
        assert_eq!(b.children.len(), 1);
    }

    #[test]
    fn structure_words_and_transitions() {
        let d = doc("Column {\n gap 12\n gap fill\n transition any -> held duration=0.1, easing=cubic_out\n when held background=#FFFFFF22\n}\n");
        let c = first(&d);
        assert_eq!(c.children.len(), 4);
        let gap = match &c.children[0] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(gap.args[0], AstValue::Num { value: 12.0, unit: String::new() });
        let gapfill = match &c.children[1] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(gapfill.args[0].as_ident(), Some("fill"));
        let tr = match &c.children[2] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(tr.args[0].as_ident(), Some("any"));
        assert_eq!(tr.arrows, vec!["held"]);
        let when = match &c.children[3] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(when.name.as_deref(), Some("held"));
    }

    #[test]
    fn when_block_assignments_and_lists() {
        let d = doc("when wide {\n toolbar.width = 300\n}\nGrid cols=[hug, fill(2), 60] {\n row { Label a; skip }\n}\n");
        let w = first(&d);
        assert!(matches!(&w.children[0], AstItem::Assign { key, dollar: false, .. } if key == "toolbar.width"));
        let g = match &d.items[1] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        match &g.props[0].value {
            AstValue::List(items) => {
                assert_eq!(items.len(), 3);
                assert!(matches!(&items[1], AstValue::Call { name, args } if name == "fill" && args.len() == 1));
            }
            other => panic!("{other:?}"),
        }
        let row = match &g.children[0] {
            AstItem::Node(n) => n,
            _ => panic!(),
        };
        assert_eq!(row.children.len(), 2);
    }

    /// The words the parser treats specially are all in `KEYWORDS`, the
    /// list the compiler refuses as widget names.
    #[test]
    fn the_parsers_words_are_keywords() {
        let own = FLAGS.iter().chain(LIST_HEADS).chain(&["any", "base", "true", "false", "fill", "hug", "as", "by", "in", "and", "then", "group", "each", "play", "interactive", "repeat", "slot", "behavior", "when", "transition", "gap"]);
        for word in own {
            assert!(KEYWORDS.contains(word), "`{word}` is read by the parser and is not in KEYWORDS");
        }
        for (i, word) in KEYWORDS.iter().enumerate() {
            assert!(!KEYWORDS[..i].contains(word), "`{word}` is in KEYWORDS twice");
        }
    }

    #[test]
    fn duplicate_prop_and_bad_char_are_errors() {
        let mut diags = Vec::new();
        parse("Label a text=\"x\", text=\"y\"\nLabel b min-width=3\n", &mut diags);
        assert!(diags.iter().any(|d| d.code == "G0018"));
        assert!(diags.iter().any(|d| d.code == "G0001"), "{diags:?}");
    }
}
