//! What a screen reader asks of a control (`AccessAsk`), done as a key or a
//! click does it: the same events, heard by the same handlers.

use super::menu::is_in_open_menu;
use super::{Cx, DeadZone, EventKind, EventList, Input, Key, KeyAction, Mods, Tool, b_value_of, change_value, changed, event_action, input_text, is_out_of_sight, live_behavior, snap_step, value_of};
use crate::SourceByte;
use crate::access::{AccessAsk, AccessCaret, AccessPoint, ReadAt};
use crate::frame::Frame;
use crate::layout::{RectEpx, TextMeasure};
use crate::page::{Kind, NodeId, Page, Value};
use crate::prop;
use crate::rich::Tap;
use crate::runtime::{LEAF, OPENED, Resolved, Runtime};

impl Input {
    /// Where a screen reader is: the item of the open Menu that Enter takes,
    /// else what has the keyboard, the link in a text included.
    ///
    /// Needed apart from `focused`: a Menu's keys leave the focus where it was.
    pub fn read_at(&self, rt: &Runtime) -> Option<ReadAt> {
        let at = |node: NodeId| ReadAt { node, link: None };
        rt.menu_current().map(at).or_else(|| match rt.focused_link() {
            // A `Run` is a node of its own.
            Some((_, Tap::Run(run))) => Some(at(run)),
            Some((text, Tap::Link(link))) => Some(ReadAt { node: text, link: Some(link) }),
            _ => self.focused().map(at),
        })
    }

    /// Does what a reader asks of `node`, by the frame `f`. One that is
    /// disabled, or shows no more, does nothing.
    ///
    /// Needed apart from a click at the node's place: another box may lie over
    /// it, and a row out of view has no place in the window.
    ///
    /// Returns the events, as `key` does.
    pub fn carry_out_ask(&mut self, page: &mut Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, node: NodeId, ask: &AccessAsk) -> EventList {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let mut events: EventList = EventList::new();
        self.follow_runtime(page, rt);
        if is_out_of_sight(page, res, node) || rt.disabled(page, node) {
            return events;
        }
        // The list of a DropDown closes as a click beside it closes it.
        let is_in_menu: bool = is_in_open_menu(page, rt, node);
        if rt.is_menu_open() && !is_in_menu && *ask != AccessAsk::Show {
            let was_its_own: bool = page.drop_down(node).is_some_and(|info| rt.menu_place().is_some_and(|(menu, _)| menu == info.list));
            rt.close_menu();
            if was_its_own {
                return events;
            }
        }
        let kind: Kind = page.nodes[node].kind;
        let behavior: Option<u32> = page.behaviors.iter().position(|behavior| behavior.root == node).map(|at| at as u32);
        match ask {
            AccessAsk::Press if is_in_menu => {
                if page.nodes[node].is_menu_line() {
                    self.pick_menu_item(page, rt, node, &mut events);
                }
            }
            // Words in a Label: no key presses them, so `activate_focused`
            // knows them not.
            AccessAsk::Press if kind == Kind::Run => self.press_link(page, rt, node, Tap::Run(node), &mut events),
            AccessAsk::Press => {
                self.grant_by_ask(page, rt, res, rects, node, &mut events);
                match behavior {
                    Some(at) => self.act_on_behavior(page, rt, res, rects, at, KeyAction::Activate, &mut events),
                    None => self.activate_focused(page, rt, res, rects, node, &mut events),
                }
            }
            AccessAsk::Focus if is_in_menu => {
                if page.nodes[node].is_menu_line() {
                    rt.set_menu_item(node);
                }
            }
            AccessAsk::Focus if kind == Kind::Run => self.focus_on_link(page, rt, res, rects, node, Tap::Run(node), &mut events),
            AccessAsk::Focus => self.grant_by_ask(page, rt, res, rects, node, &mut events),
            AccessAsk::StepUp | AccessAsk::StepDown => {
                self.grant_by_ask(page, rt, res, rects, node, &mut events);
                let is_up: bool = *ask == AccessAsk::StepUp;
                let runs_down: bool = kind == Kind::Splitter && !crate::splitter::is_sideways(page, res, node);
                let key: Key = match (is_up, runs_down) {
                    (true, false) => Key::Right,
                    (false, false) => Key::Left,
                    (true, true) => Key::Down,
                    (false, true) => Key::Up,
                };
                // A box the keyboard does not go to has no step.
                if self.focused() == Some(node) {
                    events.extend(self.key(page, rt, f, measure, key, Mods::NONE));
                }
            }
            AccessAsk::SetNumber(number) => self.set_number(page, rt, res, rects, node, behavior, *number, &mut events),
            AccessAsk::SetText(text) => {
                if kind == Kind::Input {
                    self.grant_by_ask(page, rt, res, rects, node, &mut events);
                    let end: usize = text.chars().count();
                    events.extend(self.ime_replace(page, rt, text, end, end));
                }
            }
            AccessAsk::Type(text) => {
                self.grant_by_ask(page, rt, res, rects, node, &mut events);
                if self.focused() == Some(node) {
                    events.extend(self.paste(page, rt, text));
                }
            }
            AccessAsk::Select(caret) => {
                self.grant_by_ask(page, rt, res, rects, node, &mut events);
                self.select_by_ask(page, rt, node, caret);
            }
            AccessAsk::PressLink(link) => self.press_link(page, rt, node, Tap::Link(*link), &mut events),
            AccessAsk::FocusLink(link) => self.focus_on_link(page, rt, res, rects, node, Tap::Link(*link), &mut events),
            AccessAsk::Open | AccessAsk::Close => {
                let is_open: bool = *ask == AccessAsk::Open;
                if let Some(info) = page.drop_down(node).filter(|_| is_open) {
                    self.grant_by_ask(page, rt, res, rects, node, &mut events);
                    rt.open_drop_down(page, info, rects);
                } else if kind == Kind::TreeItem && !rt.has(node, LEAF) && rt.has(node, OPENED) != is_open {
                    self.grant_by_ask(page, rt, res, rects, node, &mut events);
                    events.extend(self.key(page, rt, f, measure, if is_open { Key::Right } else { Key::Left }, Mods::NONE));
                }
            }
            AccessAsk::Show => self.scroll_into_view(page, rt, res, rects, node),
            AccessAsk::OpenMenu => {
                self.grant_by_ask(page, rt, res, rects, node, &mut events);
                events.extend(self.key(page, rt, f, measure, Key::Menu, Mods::NONE));
            }
        }
        events
    }

    /// The keyboard goes to `node`, when it is one the keyboard goes to.
    fn grant_by_ask(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], node: NodeId, events: &mut EventList) {
        if rt.takes_keys(page, node) && self.focused() != Some(node) {
            self.grant(page, rt, res, rects, Some(node), true, events);
        }
    }

    /// The caret of the field `node` to where `caret` says, by the lines of its
    /// whole text.
    fn select_by_ask(&mut self, page: &Page, rt: &mut Runtime, node: NodeId, caret: &AccessCaret) {
        if page.nodes[node].kind == Kind::Document {
            let Some(view) = page.documents.iter().find(|view| view.node == node) else { return };
            let place = |at: AccessPoint| SourceByte(view.sources.line_start(at.line).0 + at.byte);
            let (from, to): (SourceByte, SourceByte) = (place(caret.anchor), place(caret.head));
            rt.select_places(node, if to < from { to..from } else { from..to });
        } else if self.focused() == Some(node) {
            let text: &str = input_text(page, rt, node);
            let letter = |at: AccessPoint| -> usize {
                let line: usize = text.split_inclusive('\n').take(at.line).map(str::len).sum();
                text.char_indices().take_while(|(byte, _)| *byte < line + at.byte).count()
            };
            let (from, to): (usize, usize) = (letter(caret.anchor), letter(caret.head));
            self.select_letters(page, rt, from.min(to)..from.max(to));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn act_on_behavior(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], at: u32, action: KeyAction, events: &mut EventList) {
        let behavior = live_behavior(page, res, at);
        if let Some(of) = self.registry.find(page.str(behavior.name)) {
            self.run_key_action(page, rt, res, rects, &behavior, of, action, events);
        }
    }

    /// Puts a slider at `number`, and reports it as a step of a key does.
    #[allow(clippy::too_many_arguments)]
    fn set_number(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], node: NodeId, behavior: Option<u32>, number: f32, events: &mut EventList) {
        let (was, now, change): (f32, f32, Value) = match behavior {
            Some(at) => {
                let behavior = live_behavior(page, res, at);
                let was: f32 = b_value_of(rt, res, page, &behavior);
                let mut cx: Cx = Cx::new(page, rects, &behavior, was, rt.dead_zone(DeadZone::Drag, Tool::Finger));
                cx.set_value(number);
                let now: f32 = self.land_behavior_write(page, rt, events, &behavior, was, &cx, false);
                (was, if changed(&behavior, was, now) { now } else { was }, change_value(&behavior, now))
            }
            None if page.nodes[node].kind == Kind::Slider => {
                let was: f32 = value_of(rt, res, page, node);
                let now: f32 = snap_step(page, res, node, number);
                rt.set_prop(node, prop::VALUE, now);
                (was, now, Value::VNum(now))
            }
            None => return,
        };
        if now != was {
            self.push_event(page, rt, events, node, EventKind::Change(change), event_action(page, node, "change"));
        }
    }
}
