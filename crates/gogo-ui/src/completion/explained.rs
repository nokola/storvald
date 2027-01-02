//! One sentence for each word of gogo's that the list offers: what a person
//! reads under the list while they go through it. `it` is the box whose line
//! is typed.
//!
//! Short on purpose, a line or two: a word's card (`docs/cards`) has the rest.

/// What a word of gogo's is where it stands: `selected` is a property and a
/// state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordSort {
    /// The first word of a line: a kind, or a word such as `when`.
    Line,
    Property,
    /// `activate` of `on:activate=`.
    Event,
    /// A word of an anim's step, of a `transition` and of a `key`.
    Step,
    /// What a `when` and a `transition` go by.
    State,
    /// A part of a Markdown text, in a `text_theme`.
    Part,
}

impl WordSort {
    pub const ALL: [WordSort; 6] = [WordSort::Line, WordSort::Property, WordSort::Event, WordSort::Step, WordSort::State, WordSort::Part];

    /// The words of this sort.
    fn words(self) -> &'static [&'static str] {
        match self {
            WordSort::Line => LINES,
            WordSort::Property => PROPERTIES,
            WordSort::Event => EVENTS,
            WordSort::Step => STEPS,
            WordSort::State => STATES,
            WordSort::Part => PARTS,
        }
    }
}

/// A word of gogo's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GogoWord {
    pub sort: WordSort,
    pub word: &'static str,
}

impl GogoWord {
    /// Every word that the list under the caret offers.
    pub fn every() -> impl Iterator<Item = GogoWord> {
        WordSort::ALL.into_iter().flat_map(|sort| sort.words().iter().map(move |word| GogoWord { sort, word }))
    }

    /// `word` as `sort`; `None` for one that gogo has not.
    pub fn find(sort: WordSort, word: &str) -> Option<GogoWord> {
        sort.words().iter().find(|own| **own == word).map(|word| GogoWord { sort, word })
    }

    /// What it does, in one sentence.
    pub fn explained(self) -> &'static str {
        explained(self.sort, self.word)
    }
}

/// `property clip_text`: how a page of its docs is found.
impl std::fmt::Display for GogoWord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sort: &str = match self.sort {
            WordSort::Line => "line",
            WordSort::Property => "property",
            WordSort::Event => "event",
            WordSort::Step => "step",
            WordSort::State => "state",
            WordSort::Part => "part",
        };
        write!(f, "{sort} {}", self.word)
    }
}

/// What `word` does, as one sentence; `""` for a word that is none of
/// gogo's own: a widget's signal.
pub(super) fn explained(sort: WordSort, word: &str) -> &'static str {
    match sort {
        WordSort::Line => line(word),
        WordSort::Property => property(word),
        WordSort::Event => event(word),
        WordSort::Step => step(word),
        WordSort::State => state(word),
        WordSort::Part => text_part(word),
    }
}

/// The words of one sort, each with its sentence: as a list, and as a function
/// from the word to the sentence, which the list under the caret asks for each
/// row of it.
macro_rules! words {
    ($list:ident, $sentence:ident: $($($word:literal)|+ => $says:literal,)*) => {
        const $list: &[&str] = &[$($($word,)+)*];

        fn $sentence(word: &str) -> &'static str {
            match word {
                $($($word)|+ => $says,)*
                _ => "",
            }
        }
    };
}

words! {
    LINES, line:
    "View" => "The page: every box is in it.",
    "Panel" => "A box with a background, a border and round corners.",
    "Column" => "Boxes one below the other.",
    "Row" => "Boxes side by side.",
    "Flow" => "Boxes side by side that go on in the next row, as words do.",
    "Layers" => "Boxes over each other, each where its line says.",
    "Scroll" => "Scrolls the box in it.",
    "Grid" => "Boxes in rows and columns that line up.",
    "Tiles" => "Tiles one or more units wide, packed into rows.",
    "Label" => "Words to read.",
    "Run" => "How a few words of a Label's text look.",
    "Document" => "A long text: a Markdown file, code, a log. It can be typed in.",
    "CodeLines" => "Where the lines of a block of code go, in a `template CodeBlock`.",
    "Button" => "Does something when it is pressed.",
    "Image" => "A picture.",
    "Rectangle" => "One flat color.",
    "Circle" => "A disc or a ring.",
    "Arc" => "A part of a ring.",
    "Gradient" => "Colors that run into each other.",
    "Surface" => "A box that the program's code draws.",
    "Popup" => "Opens beside its box, over the whole page.",
    "Menu" => "What a right click on its box opens.",
    "MenuItem" => "One line of a Menu.",
    "Splitter" => "The bar between two boxes: a drag gives one of them more room.",
    "Divider" => "A line between two boxes.",
    "ProgressBar" => "How much of something is done, as a thin bar.",
    "FindBar" => "A field that finds words in a Document, for Ctrl+F.",
    "Dock" => "Panes that the person moves, resizes and stacks as tabs.",
    "Pane" => "One pane of a Dock, with its tab.",
    "PaneTabs" => "Where the tabs of a pane's window sit in its title bar.",
    "Toolbar" => "A row of tools: buttons, switches, choices.",
    "TitleBar" => "The row that is the window's title bar. Its free room moves the window.",
    "WindowButton" => "A button that minimizes, maximizes or closes the window.",
    "AdBanner" => "Where an ad shows.",
    "ChildPage" => "Another page, in a box of this one.",
    "Slider" => "Picks a number with a drag.",
    "Input" => "A field to type in.",
    "Check" => "A box to tick: on or off.",
    "Toggle" => "A switch: on or off.",
    "OnOffSwitch" => "A switch with \"On\" and \"Off\" in it.",
    "Radio" => "One of the answers in a `choice` or a DropDown.",
    "choice" => "Radios of which one is picked.",
    "DropDown" => "Shows the Radio that is picked. A press opens the list of all.",
    "List" => "Rows to pick from.",
    "ListItem" => "One row of a List.",
    "Tabs" => "Tabs of which one is picked.",
    "Tab" => "One tab of a Tabs.",
    "Tree" => "Rows that open and close, as folders do.",
    "TreeItem" => "One row of a Tree.",
    "repeat" => "A copy of what is in it for each item that the code gives.",
    "gap" => "Room at this one place.",
    "row" => "One row of a Grid.",
    "skip" => "A cell of a Grid with nothing in it.",
    "slot" => "Where the boxes go that a page puts into the widget.",
    "seat" => "A place that another box can move to.",
    "empty" => "Shows while there are no rows.",
    "uses" => "Takes the theme, styles, widgets and anims of another file.",
    "theme" => "Names for colors and sizes, and how each kind looks.",
    "style" => "A look with a name, for any line to take.",
    "widget" => "A part to use again, with parameters of its own.",
    "page" => "What this page has beside its View: signals, a page behind it.",
    "anim" => "A movement with a name, which an event plays.",
    "page_transition" => "How a page comes onto the screen and leaves it, with a name.",
    "forward_enter" => "How the page comes in when it opens.",
    "forward_exit" => "How the page goes when another page opens over it.",
    "back_exit" => "How the page goes at Back.",
    "back_enter" => "How the page comes back when the page over it leaves.",
    "each" => "Moves each of the page's items by itself, one after another.",
    "arrangement" => "A name for another way the page stands: a drawer open.",
    "when" => "What changes while something is so: pressed, picked, a narrow screen.",
    "transition" => "How long a change takes, and how it moves.",
    "text_theme" => "How each part of a Markdown text looks.",
    "atlas" => "One picture file that holds many pictures.",
    "allow" => "`allow untranslated` keeps the file's texts as they are in every language.",
    "backdrop" => "Shows another page behind this one.",
    "signal" => "What it tells the page that uses it.",
    "slice" => "One picture out of the atlas, with a name.",
    "code" => "The Rust struct behind each of these widgets.",
    "state" => "A state of its own, which the code turns on and off.",
    "state_builtin" => "The states gogo keeps for it, such as `hovered` and `held`.",
    "keys" => "The keys it hears while it has the keyboard.",
    "behavior" => "What a press, a drag and a key do to it: those of a button, a slider.",
    "layout" => "How what is in it stands: below each other, side by side, in tiles.",
    "template" => "What each row looks like, written once.",
    "then" => "Starts when the step before it ends.",
    "and" => "Starts together with the step before it.",
    "key" => "The value at one moment of the movement.",
}

words! {
    PROPERTIES, property:
    "text" => "The words it shows.",
    "background" => "The color behind what is in it.",
    "color" => "Its color.",
    "color.a" => "How solid its color is: 0 is clear, 1 solid.",
    "font_size" => "How big its letters are.",
    "spacing" => "The room between the boxes in it.",
    "corner_radius" => "How round its corners are.",
    "corner_radius_top_left" => "How round its top left corner is.",
    "corner_radius_top_right" => "How round its top right corner is.",
    "corner_radius_bottom_right" => "How round its bottom right corner is.",
    "corner_radius_bottom_left" => "How round its bottom left corner is.",
    "repeat" => "What follows the last color: the same colors again, or backwards.",
    "from" => "Where it starts: a point of a Gradient, the angle of an Arc.",
    "to" => "The point where the Gradient ends.",
    "sweep" => "How far round the Arc goes, in degrees.",
    "thickness" => "How thick its line is.",
    "reveal_x" => "How much of its width shows: 0 is none, 1 all.",
    "reveal_y" => "How much of its height shows: 0 is none, 1 all.",
    "border_thickness" => "How thick its border is.",
    "border_color" => "The color of its border.",
    "outline_thickness" => "How thick the line inside its edge is. The line takes no room.",
    "outline_color" => "The color of the line inside its edge.",
    "border_dash" => "Makes its border dashes: how long a dash is, and the room after it.",
    "dash" => "Makes its line dashes: how long a dash is, and the room after it.",
    "opacity" => "0: it can't be seen. 1: nothing shows through it.",
    "brightness" => "0: the box and the boxes in it are drawn black. 1: as written.",
    "visibility" => "Whether it shows. `gone` takes no room, `space_only` keeps its room empty.",
    "disabled" => "`true`: it can't be used, and looks so.",
    "source" => "The file of the picture.",
    "value" => "What it starts with: a number, or the name of a Radio.",
    "placeholder_text" => "The words in the field while it is empty.",
    "max_length" => "How many letters fit in the field.",
    "min" => "The smallest number it goes to.",
    "max" => "The largest number it goes to.",
    "cols" => "Its columns: how many, or how wide each is.",
    "cells" => "`natural`: each tile is as wide as what is in it.",
    "areas" => "Its cells by their names, one text for each row.",
    "page" => "The file of the page it shows.",
    "row_height" => "How high each row is. A List then makes only the rows in view.",
    "col_span" => "How many columns it takes.",
    "row_span" => "How many rows it takes.",
    "fit" => "How the picture fills a box of another shape.",
    "window" => "The part of the picture that shows, in its own pixels.",
    "sampling" => "`pixel`: hard pixels where the picture is drawn large.",
    "horizontal_alignment" => "Where its words are from left to right.",
    "vertical_alignment" => "Where its words are from top to bottom.",
    "wrap" => "`true`: a long text goes on in the next line.",
    "allow" => "Which ways it scrolls.",
    "bars" => "When its scroll bars show.",
    "scrollbar_side" => "The side its scroll bar is at.",
    "toggle" => "`true`: a press turns it on, the next one off.",
    "selected" => "`true`: it starts on, or picked.",
    "fill" => "How its colors run: along a line, from the middle out, around.",
    "stops" => "Its colors, one after the other.",
    "angle" => "Which way its colors run, in degrees.",
    "aspect" => "Its width divided by its height: 1 is a square. The other side follows.",
    "font" => "The font of its words.",
    "font_color" => "The color of its words.",
    "selection_color" => "The color behind the words that are selected.",
    "disabled_opacity" => "How faint a box is that can't be used.",
    "clip_text" => "Where a text that is too long is cut.",
    "overflow" => "Where the tools go that don't fit.",
    "action" => "What a press does to the window.",
    "is_playing" => "`true`: the picture's own motion plays while the Image shows.",
    "can_drag" => "`false`: the pane's tab stays where the file has it.",
    "can_drag_pane_to_new_window" => "`true`: a pane dragged out of the Dock opens in a window of its own.",
    "show_under_system_title_bar_macos_linux" => "`false`: no bar on macOS and Linux, where the system draws the title bar.",
    "text_fit" => "`stretch`: its one letter fills the box.",
    "text_flip" => "Shows that one letter as in a mirror.",
    "clip_contents" => "`true`: what reaches past its edge is cut off.",
    "span" => "How many units wide the tile is.",
    "full_row" => "`true`: the tile takes the whole row.",
    "loading" => "`lazy`: the page shows first, and the picture when it is ready.",
    "release" => "`unused`: frees the picture's memory while no page shows it.",
    "touch_target" => "`off`: it is small on purpose.",
    "tap_pulse" => "`true`: it swings a little when it is tapped.",
    "letter_spacing" => "Room after each letter of a Label, in epx. Under zero: nearer.",
    "press_tilt" => "`true`: while pressed, the box leans away under the finger.",
    "autorepeat_after_sec" => "How many seconds a press lasts before it repeats.",
    "autorepeat_per_sec" => "How many times a second it repeats while it is held.",
    "autorepeat_speed_up_sec" => "How many seconds it takes to repeat at full speed.",
    "accessibility_name" => "What a screen reader says for it.",
    "keyboard_target" => "`off`: Tab and the arrow keys pass it by.",
    "select" => "How many of its rows can be picked.",
    "orientation" => "`vertical`: its boxes go down, then on in the next column.",
    "step" => "Its numbers go up by this much.",
    "automatic" => "Which part of it follows the value.",
    "seat" => "The `seat` it moves to while this is so.",
    "overlay" => "`true`: it lies over its parent and takes no room there.",
    "interactive" => "`true`: it takes the mouse and the finger. `false`: they go through it.",
    "scale" => "How large it is drawn: 1 is its own size.",
    "zoom" => "Makes it and all in it larger, and lays it out again: 1 is the size as written.",
    "page_transition" => "The `page_transition` its page comes and goes by. On the page's View.",
    "page_item" => "`true`: a `page_transition` moves it by itself, as one item.",
    "page_shared_as" => "A label. A box with the same label on the next page flies to it.",
    "scale.x" => "How wide it is drawn: 1 is its own width.",
    "scale.y" => "How high it is drawn: 1 is its own height.",
    "translate.x" => "How far right of its place it is drawn. The boxes beside it stay.",
    "translate.y" => "How far below its place it is drawn. The boxes beside it stay.",
    "rotate" => "How far it is turned, in degrees.",
    "pivot" => "The point of it that stays in place as it turns and grows.",
    "width" => "How wide it is.",
    "height" => "How high it is.",
    "min_width" => "How wide it is at least.",
    "min_height" => "How high it is at least.",
    "max_width" => "How wide it is at most.",
    "max_height" => "How high it is at most.",
    "halign" => "Where it is from left to right.",
    "valign" => "Where it is from top to bottom.",
    "margin_left" => "The room at its left.",
    "margin_top" => "The room above it.",
    "margin_right" => "The room at its right.",
    "margin_bottom" => "The room below it.",
    "margin" => "The room around it.",
    "padding_left" => "The room inside it, at its left edge.",
    "padding_top" => "The room inside it, at its top edge.",
    "padding_right" => "The room inside it, at its right edge.",
    "padding_bottom" => "The room inside it, at its bottom edge.",
    "padding" => "The room between its edge and what is in it.",
    "size" => "How wide and how high it is: `40x20`.",
    "min_size" => "How wide and how high it is at least: `40x20`.",
    "draw" => "How the code draws it: one picture, commands, or the graphics card.",
    "depth" => "`true`: what is nearer hides what is farther.",
    "capture_mouse" => "`true`: hides the mouse, and this box alone hears it.",
    "mouse_buttons" => "`any`: it hears every button of the mouse.",
    "font_weight" => "How heavy its letters are: `light`, `regular`, `bold`, or a number.",
    "italic" => "`true`: its words are italic.",
    "underline" => "`true`: a line is under its words.",
    "side" => "The side of its box where it opens.",
    "align" => "Where along that side it opens.",
    "url" => "The address that a press on its words opens.",
    "text_theme" => "The `text_theme` that says how its Markdown looks.",
    "indent" => "How far a row moves in for each level.",
    "bullet" => "The sign before an item of a list.",
    "header_background" => "The color behind the first row of a table.",
    "touch_margin" => "How far around it a press still hits it.",
    "touch_margin_left" => "How far left of it a press still hits it.",
    "touch_margin_top" => "How far above it a press still hits it.",
    "touch_margin_right" => "How far right of it a press still hits it.",
    "touch_margin_bottom" => "How far below it a press still hits it.",
    "layout" => "How the List lays out its rows while this is so.",
    "level" => "How deep the row is in the Tree, from 0.",
    "leaf" => "`true`: the row doesn't open, as a file among folders.",
    "type" => "Which `template` the row takes.",
    "line_numbers" => "`true`: each line shows its number.",
    "editable" => "`true`: the text can be typed in.",
    "scroll_past_end" => "`true`: it scrolls on until its last line is at the top.",
    "open_pages_inside" => "`true`: a page opened from the page in the box opens in the box.",
    "highlight_color" => "The color behind the words that the code marks.",
    "caret_line_color" => "The color behind the line the caret is on.",
    "unused_keys_to" => "The List that Up and Down go to while the field is typed in.",
    "multiline" => "`true`: the field takes many lines.",
    "commit_on_enter" => "`true`: Enter sends the text, Shift+Enter starts a line.",
    "keys" => "The keys that do the same: `F2`.",
    "for" => "The kind of box it is for.",
}

words! {
    EVENTS, event:
    "activate" => "When it is pressed: a click, a tap, Enter.",
    "double_click" => "When it is clicked twice.",
    "change" => "When it has a new value: after a drag, a pick, or Enter.",
    "edit" => "At each letter typed, and at each step of a drag.",
    "press" => "When a press on it starts.",
    "release" => "When that press ends.",
    "autorepeat" => "Again and again while it is held.",
    "close" => "When the person closes a tab.",
    "reorder" => "When the person drags a tab to another place.",
    "drag_out" => "When the person drags a tab out of the strip, or a row out of its place.",
    "pane_from_outside" => "When the person lets go of a pane of another page over the Dock.",
    "reselect" => "When the person presses the tab that is picked already.",
    "open" => "When it opens, or a row of it does.",
    "run_activate" => "When a link in its text is pressed.",
    "task_toggle" => "When a task in its text is ticked.",
    "select" => "When other words are selected.",
    "key" => "When a key is pressed while it has the keyboard.",
    "pointer" => "At each move of a press on it.",
    "pointer_multi" => "At each move of every finger on it.",
    "hover" => "When the mouse moves over it.",
    "wheel" => "When the mouse wheel turns over it.",
    "zoom" => "When the person zooms over it: Ctrl and the wheel, or two fingers on a touchpad.",
    "show" => "When it comes into the page.",
    "hide" => "When it leaves the page.",
}

words! {
    STEPS, step:
    "from" => "The value it starts at.",
    "to" => "The value it goes to.",
    "duration" => "How many seconds it takes.",
    "easing" => "How it speeds up and slows down.",
    "delay" => "How many seconds it waits first.",
    "offset" => "How many seconds later it starts. Below 0: earlier.",
    "after" => "The group whose end it waits for.",
    "autoreverse" => "`true`: it goes back again.",
    "order" => "Which item starts first.",
    "stagger_by" => "How many seconds each item starts after the one before it.",
    "stagger_max_total" => "The longest the last item waits, in seconds, however many items.",
    "pivot_page" => "The point of the page its items turn about: `0x0.5` is the left edge.",
    "pivot_item" => "The point of its own box each item turns about: `0.5x1` is the bottom edge.",
    "pivot_depth" => "How far behind the page its items' point is, in widths of the page: `0.5` turns a page as a face of a cube.",
    "pressed_item" => "`last`: when the page leaves, the item the person pressed goes after every other one. `in_order`, as with no word: at its place in the order.",
    "back_side" => "`hidden`: an item the camera sees from behind is not drawn. `shown`, as with no word: it is drawn as a mirror image.",
    "every_other_item" => "`mirrored`: the second item, the fourth and so on play the mirror image, left to right.",
    "field_of_view" => "How wide the camera sees a box that turns, in degrees: 57 when not written.",
    "duration_each" => "How many seconds each step takes that says no `duration`.",
    "wait_for_completion" => "`true`: the other page comes in once this one is gone.",
    "anim" => "An anim that plays with the change.",
    "t" => "The moment, in seconds.",
    "v" => "The value at that moment.",
    "jump" => "`true`: the value is there at once.",
    "exponent" | "power" => "How strong the `easing` is.",
    "amplitude" => "How far `back` goes past the end.",
    "bounces" => "How many times it bounces.",
    "bounciness" => "How fast the bounces get smaller.",
    "oscillations" => "How many times it swings.",
    "springiness" => "How fast the swings get smaller.",
    "bounce" => "How far `spring` goes past its end, from 0.05 to 0.95.",
}

words! {
    STATES, state:
    "hovered" => "While the mouse is over it.",
    "held" => "While it is pressed.",
    "focused" => "While it has the keyboard.",
    "focus_within" => "While it, or a box in it, has the keyboard.",
    "selected" => "While it is on, or picked.",
    "disabled" => "While it can't be used.",
    "opened" => "While the row is open.",
    "leaf" => "For a row that doesn't open.",
    "menu_opened" => "While its menu is open.",
    "maximized" => "While the window is as large as its screen.",
    "base" => "With no arrangement.",
    "any" => "Every state.",
    "screen.portrait" => "While the window is higher than it is wide.",
    "screen.landscape" => "While the window is wider than it is high.",
    "screen.portraitSmall" => "On a phone, held upright.",
    "screen.portraitMedium" => "On a small tablet, held upright.",
    "screen.portraitLarge" => "On a tablet, held upright.",
    "screen.landscapeSmall" => "On a phone, held sideways.",
    "screen.lotsOfSpace" => "On a large screen, held either way.",
}

words! {
    PARTS, text_part:
    "h1" => "A heading: `# Title`.",
    "h2" => "A heading: `## Title`.",
    "h3" => "A heading: `### Title`.",
    "h4" => "A heading: `#### Title`.",
    "h5" => "A heading: `##### Title`.",
    "h6" => "A heading: `###### Title`.",
    "code" => "Code among the words.",
    "link" => "A link.",
    "quote" => "The words of a quote: `> words`.",
    "code_block" => "Lines of code.",
    "quote_bar" => "The bar at the left of a quote.",
    "rule" => "The line that `---` makes.",
    "list" => "The items of a list.",
    "picture" => "A picture.",
    "table" => "A table.",
    "task" => "A task to tick: `- [ ] words`.",
}

#[cfg(test)]
mod tests {
    use super::{WordSort, explained};
    use crate::own_widgets::OWN_WIDGETS;
    use crate::page::{KIND_WORDS, SCREEN_CLASSES, SCREEN_ORIENTATIONS, TextPart, WORDS};

    /// Red when a new kind, property or part of a text has no sentence, or one
    /// too long to read in passing.
    #[test]
    fn every_word_has_one_short_sentence() {
        let kinds = KIND_WORDS.iter().map(|(word, _)| *word).chain(OWN_WIDGETS.iter().map(|own| own.name)).map(|word| (WordSort::Line, word.to_string()));
        let properties = WORDS.iter().map(|(word, _)| (WordSort::Property, word.to_string()));
        let screens = SCREEN_CLASSES.iter().chain(SCREEN_ORIENTATIONS).map(|word| (WordSort::State, format!("screen.{word}")));
        let parts = TextPart::ALL.iter().filter(|part| **part != TextPart::Text).map(|part| (WordSort::Part, part.word().to_string()));
        for (sort, word) in kinds.chain(properties).chain(screens).chain(parts) {
            let sentence: &str = explained(sort, &word);
            assert!(sentence.ends_with(['.', '`']) && sentence.len() <= 85, "{sort:?} `{word}`: {sentence:?}, {} letters", sentence.len());
        }
    }
}
