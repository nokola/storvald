//! Recipe "How do I turn a page in and out, as on Windows Phone?": the
//! lab (`ui/transitions_page.gogo`). A bar on the left picks one of the
//! effects of `ui/turnstile.gogo`; the pages of a small phone open
//! in the box on the right, each by the effect picked.

use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA as Color, PageTransitionName};
use turbodot::{PageDirection, PageTransitionTuning};
use turbodot::prelude::*;

use crate::AppState;
use crate::ui::transitions_page::{Handler, NAMES};
use crate::ui::turnstile::PageTransition as Block;
use crate::ui::{lab_accent_page, lab_conversation_page, lab_long_list_page, lab_messages_page, lab_people_page, lab_person_page, lab_photo_page, lab_photos_page, lab_read_me_page, lab_settings_page, lab_start_page, turned_page};

/// One of the effects: a tab of the bar's list.
pub use crate::ui::transitions_page::EffectTab as Effect;

const EFFECTS: [Effect; 13] = [Effect::Turnstile, Effect::Feather, Effect::Continuum, Effect::Ripple, Effect::Swivel, Effect::Tiles, Effect::Zipper, Effect::Domino, Effect::Flap, Effect::Burst, Effect::Revolve, Effect::Blinds, Effect::Louvers];

/// The effect's name, as `turnstile.gogo` writes its block.
pub fn name_of(effect: Effect) -> &'static str {
    block_of(effect).name()
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color([r, g, b, 255])
}

/// The colors a person picks the accent from, with their names.
const ACCENTS: [(&str, Color); 8] = [
    ("blue", rgb(0x1B, 0xA1, 0xE2)),
    ("red", rgb(0xE5, 0x14, 0x00)),
    ("green", rgb(0x60, 0xA9, 0x17)),
    ("amber", rgb(0xF0, 0xA3, 0x0A)),
    ("violet", rgb(0xAA, 0x00, 0xFF)),
    ("teal", rgb(0x00, 0xAB, 0xA9)),
    ("pink", rgb(0xD8, 0x00, 0x73)),
    ("brown", rgb(0x82, 0x5A, 0x2C)),
];

/// Each person's name and what they last said about themselves.
const PEOPLE: [(&str, &str); 8] = [
    ("Anna", "at the lake until Sunday"),
    ("Boris", "new phone, same number"),
    ("Clara", "reading"),
    ("David", "looking for a flat"),
    ("Elena", "back in town"),
    ("Felix", "at work"),
    ("Greta", "on the train"),
    ("Hugo", "asleep"),
];

/// Each conversation: who it is with, and its last line.
const THREADS: [(&str, &str); 5] = [("Anna", "See you at seven."), ("Clara", "I found your book."), ("Felix", "Call me when you can."), ("Greta", "The train is late again."), ("Hugo", "Good night.")];

const PHOTOS: i64 = 12;

/// The color that stands for photo `at`: a dusk, from orange to deep
/// blue.
fn photo_color(at: i64) -> Color {
    let late: f32 = at as f32 / (PHOTOS - 1) as f32;
    let mix = |from: f32, to: f32| -> u8 { (from + (to - from) * late) as u8 };
    rgb(mix(240.0, 40.0), mix(140.0, 30.0), mix(60.0, 120.0))
}

/// The colors of the start page's tiles that keep one, whatever the
/// accent: the page such a tile opens shows a block in it.
const ME: Color = rgb(0xA2, 0x00, 0x25);
const WEATHER: Color = rgb(0x00, 0xAB, 0xA9);
const MUSIC: Color = rgb(0xFA, 0x68, 0x00);
const STORE: Color = rgb(0x60, 0xA9, 0x17);
const MAPS: Color = rgb(0x00, 0x50, 0xEF);
const GAMES: Color = rgb(0x00, 0x8A, 0x00);

/// What the lab's pages share. Every page reaches it as `host.app.lab`.
pub struct Lab {
    /// The effect every page of the stage comes and goes by.
    pub effect: Effect,
    /// True while each page that opens comes by another effect.
    pub is_shuffled: bool,
    /// What the next shuffled effect is worked out from.
    shuffled: u32,
    /// The color of the start page's tiles.
    pub accent: Color,
    /// How fast the effects play, as the "Speed" slider has it: 1 as
    /// written. Kept here for when "Page transitions" is turned on again.
    speed: f32,
    /// How far the camera is from the pages, in widths of the stage, as
    /// the "depth" slider has it.
    depth: f32,
    /// Has the page on top of the stage take the effect picked
    /// (`play_picked`), for "Replay" and a press on an effect. Each stage
    /// page puts it here as it shows: the lab's own page does not know
    /// which type is on top.
    play_picked_on_top: Option<PlayOnTop>,
}

/// Called by the lab's own page, with its own host.
type PlayOnTop = Box<dyn Fn(&mut Host<AppState>)>;

/// How much slower an effect plays while Shift is held: a fifth of the
/// "Speed" slider's speed.
const SHIFT_SPEED: f32 = 0.2;

impl Default for Lab {
    fn default() -> Lab {
        Lab { effect: Effect::Feather, is_shuffled: false, shuffled: 1, accent: ACCENTS[0].1, speed: 1.0, depth: 1.6, play_picked_on_top: None }
    }
}

impl Lab {
    /// Picks another effect than the one picked, as dice would.
    fn shuffle(&mut self) {
        self.shuffled = self.shuffled.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let others: Vec<Effect> = EFFECTS.into_iter().filter(|effect| *effect != self.effect).collect();
        self.effect = others[(self.shuffled >> 16) as usize % others.len()];
    }
}

/// The block of `turnstile.gogo` that is an effect of the bar's list.
///
/// One enum for every page of the stage: each of them uses that file, and
/// the build writes the file's blocks once, as `ui::turnstile`.
fn block_of(effect: Effect) -> Block {
    match effect {
        Effect::Turnstile => Block::Turnstile,
        Effect::Feather => Block::Feather,
        Effect::Continuum => Block::Continuum,
        Effect::Ripple => Block::Ripple,
        Effect::Swivel => Block::Swivel,
        Effect::Tiles => Block::Tiles,
        Effect::Zipper => Block::Zipper,
        Effect::Domino => Block::Domino,
        Effect::Flap => Block::Flap,
        Effect::Burst => Block::Burst,
        Effect::Revolve => Block::Revolve,
        Effect::Blinds => Block::Blinds,
        Effect::Louvers => Block::Louvers,
    }
}

/// The page that runs comes and goes by the effect picked, from now on.
/// A stage page calls it before each of its moves: in `loaded` for how
/// it comes in, in `back` for how it leaves.
///
/// With Shift held now, the move plays at a fifth of the slider's speed:
/// each press is asked again, so the next move is fast once Shift is up.
fn play_picked(host: &mut Host<AppState>) {
    host.ui.set_page_transition(block_of(host.app.lab.effect));
    let was: MotionSettings = host.nav.motion_settings();
    if was.page_transitions != MotionSetting::Off {
        let slower: f32 = if host.device.mods().shift { SHIFT_SPEED } else { 1.0 };
        host.nav.set_motion_settings(MotionSettings { page_transitions: MotionSetting::AtSpeed(host.app.lab.speed * slower), ..was });
    }
}

/// A stage page `P` shows, on its open and when the page over it left:
/// it comes back by the effect picked, and the lab's bar on top says
/// where the person is.
fn stage_page_shows<P: 'static>(host: &mut Host<AppState>, path: &str) {
    play_picked(host);
    top_of_stage_is::<P>(host, true);
    host.with_parent_page::<TransitionsPage>(|_, host| {
        host.ui.set_text(NAMES.path, path);
        place_camera(host);
    });
}

/// Puts the camera of every effect `depth` widths of the stage from the
/// pages, and no nearer than 600 epx: what the "depth" slider says. Run
/// by the lab's own page.
///
/// An effect's `field_of_view=` is measured on its page's longer side:
/// the degrees that put the camera that far from it.
fn place_camera(host: &mut Host<AppState>) {
    let Some(stage) = host.ui.layout().map(|layout| layout.rect(NAMES.stage)) else { return };
    if stage.w.0 <= 0.0 || stage.h.0 <= 0.0 {
        return;
    }
    let far: f32 = (host.app.lab.depth * stage.w.0).max(600.0);
    let degrees: f32 = 2.0 * (stage.h.0.max(stage.w.0) / 2.0 / far).atan().to_degrees();
    let was: PageTransitionTuning = host.nav.page_transition_tuning();
    host.nav.set_page_transition_tuning(PageTransitionTuning { field_of_view_deg: Some(degrees), ..was });
}

/// A page of type `P` is on top of the stage from now on: "Replay" has
/// that page take the effect picked. `has_page_under`: false on the
/// start page, where "back" and "home" have nowhere to go and are
/// disabled.
fn top_of_stage_is<P: 'static>(host: &mut Host<AppState>, has_page_under: bool) {
    host.app.lab.play_picked_on_top = Some(Box::new(|host| {
        host.with_child_page::<P>(NAMES.stage, |_, host| play_picked(host));
    }));
    host.with_parent_page::<TransitionsPage>(|_, host| {
        for button in [NAMES.back, NAMES.back_round, NAMES.home] {
            host.ui.runtime.set_prop(button, prop::DISABLED, !has_page_under);
        }
    });
}

/// The page on top of the stage plays the effect picked again where it
/// stands: it leaves, then comes in, and no other page shows. With
/// "Shuffle effects" on, another effect is picked first. Run by the
/// lab's own page.
fn replay(host: &mut Host<AppState>) {
    if host.app.lab.is_shuffled {
        host.app.lab.shuffle();
        show_effect(host);
    }
    // Taken out for the call: the call needs the whole host.
    if let Some(play_picked_on_top) = host.app.lab.play_picked_on_top.take() {
        play_picked_on_top(host);
        host.app.lab.play_picked_on_top = Some(play_picked_on_top);
    }
    host.nav.replay_page_transition_inside(NAMES.stage, PageDirection::Forward);
}

/// A stage page is about to open another: with "Shuffle effects" on,
/// another effect is picked first, and both pages move by it.
fn stage_page_opens(host: &mut Host<AppState>) {
    if host.app.lab.is_shuffled {
        host.app.lab.shuffle();
        host.with_parent_page::<TransitionsPage>(|_, host| show_effect(host));
    }
    play_picked(host);
}

/// The lab's bar shows the effect picked: in its list and on top.
fn show_effect(host: &mut Host<AppState>) {
    let effect: Effect = host.app.lab.effect;
    host.ui.pick_tab(NAMES.effect_tabs, &effect);
    host.ui.set_text(NAMES.now, &name_of(effect).to_uppercase());
}

/// The lab: the bar, and the box its pages open in.
pub struct TransitionsPage;

impl Page<AppState> for TransitionsPage {
    const PAGE: &'static BuiltPage = &crate::ui::transitions_page::PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_value(NAMES.shuffle.root, if host.app.lab.is_shuffled { 1.0 } else { 0.0 });
        host.ui.set_value(NAMES.motion.root, if host.nav.motion_settings().page_transitions != MotionSetting::Off { 1.0 } else { 0.0 });
        show_effect(host);
        // The stage's first page. A page it opens lands in the same
        // box, over it: the box says `open_pages_inside=true`.
        host.nav.show_child_page(NAMES.stage, "start", || StartPage);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // The page on top plays it at once, as a person who picks
            // an effect wants to see it.
            Handler::EffectPicked(effect) => {
                host.app.lab.effect = effect;
                show_effect(host);
                replay(host);
            }
            Handler::Shuffle(is_shuffled) => host.app.lab.is_shuffled = is_shuffled,
            // For the whole program: while off no page moves as it
            // comes and goes, and one fades only where its transition
            // writes `opacity`. Other anims are left as they are.
            Handler::Motion(is_played) => {
                let was: MotionSettings = host.nav.motion_settings();
                let speed: f32 = host.app.lab.speed;
                host.nav.set_motion_settings(MotionSettings { page_transitions: if is_played { MotionSetting::AtSpeed(speed) } else { MotionSetting::Off }, ..was });
            }
            // Every effect plays at this speed, the lab's own or not:
            // half takes twice the time. Other anims are left as they
            // are.
            Handler::SpeedChanged(speed) => {
                let was: MotionSettings = host.nav.motion_settings();
                if was.page_transitions != MotionSetting::Off {
                    host.nav.set_motion_settings(MotionSettings { page_transitions: MotionSetting::AtSpeed(speed), ..was });
                }
                host.app.lab.speed = speed;
                host.ui.set_text(NAMES.speed_word, &format!("{speed:.2}\u{d7}"));
            }
            // On top of each effect's `stagger_by=`: at 2 its items start
            // twice as far apart, at 0 all at once.
            Handler::StaggerChanged(stagger_scale) => {
                let was: PageTransitionTuning = host.nav.page_transition_tuning();
                host.nav.set_page_transition_tuning(PageTransitionTuning { stagger_scale, ..was });
                host.ui.set_text(NAMES.stagger_word, &format!("\u{d7}{stagger_scale:.1}"));
            }
            // In place of each effect's `field_of_view=`.
            Handler::DepthChanged(depth) => {
                host.app.lab.depth = depth;
                place_camera(host);
                host.ui.set_text(NAMES.depth_word, &format!("{depth:.1} \u{d7} width"));
            }
            Handler::Replay => replay(host),
            // As the back key: the page opened last in the stage leaves.
            Handler::Back | Handler::BackRound => host.nav.back(),
            // The pages opened over the start page leave, the topmost as
            // back has it leave.
            Handler::Home => host.nav.back_to_first(NAMES.stage),
        }
    }
}

/// The stage's first page: tiles.
pub struct StartPage;

impl Page<AppState> for StartPage {
    const PAGE: &'static BuiltPage = &lab_start_page::PAGE;
    type Handler = lab_start_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        const TILES: lab_start_page::Names = lab_start_page::NAMES;
        // The accent may have changed on the page that left.
        for tile in [TILES.people, TILES.messages, TILES.calendar, TILES.accent_color] {
            host.ui.runtime.set_prop(tile, prop::BACKGROUND, host.app.lab.accent);
        }
        play_picked(host);
        top_of_stage_is::<StartPage>(host, false);
        host.with_parent_page::<TransitionsPage>(|_, host| {
            host.ui.set_text(NAMES.path, "start");
            place_camera(host);
        });
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        use lab_start_page::Handler as Tile;
        stage_page_opens(host);
        match event.handler {
            Tile::People => host.nav.go(PeoplePage),
            Tile::Messages => host.nav.go(MessagesPage),
            Tile::Photos => host.nav.go(PhotosPage),
            Tile::Settings => host.nav.go(SettingsPage),
            Tile::LongList => host.nav.go(LongListPage),
            Tile::ReadMe => host.nav.go(ReadMePage),
            Tile::AccentColor => host.nav.go(AccentPage),
            Tile::Me => host.nav.go(TurnedPage { name: "me", color: ME }),
            Tile::Weather => host.nav.go(TurnedPage { name: "weather", color: WEATHER }),
            Tile::Calendar => host.nav.go(TurnedPage { name: "calendar", color: host.app.lab.accent }),
            Tile::Music => host.nav.go(TurnedPage { name: "music", color: MUSIC }),
            Tile::Store => host.nav.go(TurnedPage { name: "store", color: STORE }),
            Tile::Maps => host.nav.go(TurnedPage { name: "maps", color: MAPS }),
            Tile::Games => host.nav.go(TurnedPage { name: "games", color: GAMES }),
        }
    }
}

/// What a tile with no page of its own opens: a block in the tile's
/// color, and boxes.
pub struct TurnedPage {
    pub name: &'static str,
    color: Color,
}

impl Page<AppState> for TurnedPage {
    const PAGE: &'static BuiltPage = &turned_page::PAGE;
    type Handler = turned_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(turned_page::NAMES.title, self.name);
        host.ui.runtime.set_prop(turned_page::NAMES.block, prop::BACKGROUND, self.color);
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, &format!("start > {}", self.name));
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A row a person.
pub struct PeoplePage;

impl Page<AppState> for PeoplePage {
    const PAGE: &'static BuiltPage = &lab_people_page::PAGE;
    type Handler = lab_people_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = PEOPLE
            .iter()
            .enumerate()
            .map(|(at, (name, status))| {
                Item::Record(vec![
                    ("name".to_string(), ItemValue::Str(name.to_string())),
                    ("initial".to_string(), ItemValue::Str(name[..1].to_string())),
                    ("status".to_string(), ItemValue::Str(status.to_string())),
                    ("color".to_string(), ItemValue::Color(ACCENTS[at % ACCENTS.len()].1)),
                ])
            })
            .collect();
        host.ui.set_items(lab_people_page::NAMES.people, &rows).expect("each person once");
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > people");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {
            // The handler of a `repeat` row carries which row it is.
            lab_people_page::Handler::PersonOpened(at) => {
                stage_page_opens(host);
                host.nav.go(PersonPage { at });
            }
        }
    }
}

/// One person: `PEOPLE[at]`.
pub struct PersonPage {
    pub at: usize,
}

impl Page<AppState> for PersonPage {
    const PAGE: &'static BuiltPage = &lab_person_page::PAGE;
    type Handler = lab_person_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        const PERSON: lab_person_page::Names = lab_person_page::NAMES;
        let (name, status): (&str, &str) = PEOPLE[self.at];
        host.ui.set_text(PERSON.name, name);
        host.ui.set_text(PERSON.status, status);
        host.ui.set_text(PERSON.initial, &name[..1]);
        // The same color as the row's small picture, which flies here.
        host.ui.runtime.set_prop(PERSON.avatar, prop::BACKGROUND, ACCENTS[self.at % ACCENTS.len()].1);
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        let at: usize = self.at;
        stage_page_shows::<Self>(host, &format!("start > people > {}", PEOPLE[at].0));
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        use lab_person_page::Handler as Row;
        // Rows that open nothing: each leans under a press.
        match event.handler {
            Row::Call | Row::Text | Row::Mail | Row::Wall => {}
        }
    }
}

/// A row a conversation.
pub struct MessagesPage;

impl Page<AppState> for MessagesPage {
    const PAGE: &'static BuiltPage = &lab_messages_page::PAGE;
    type Handler = lab_messages_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = THREADS.iter().map(|(name, last)| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string())), ("last".to_string(), ItemValue::Str(last.to_string()))])).collect();
        host.ui.set_items(lab_messages_page::NAMES.threads, &rows).expect("each name once");
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > messages");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {
            lab_messages_page::Handler::ThreadOpened(at) => {
                stage_page_opens(host);
                host.nav.go(ConversationPage { name: THREADS[at].0 });
            }
        }
    }
}

/// The conversation with `name`: the row's name flies to its title.
pub struct ConversationPage {
    pub name: &'static str,
}

impl Page<AppState> for ConversationPage {
    const PAGE: &'static BuiltPage = &lab_conversation_page::PAGE;
    type Handler = lab_conversation_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(lab_conversation_page::NAMES.title, self.name);
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        let name: &'static str = self.name;
        stage_page_shows::<Self>(host, &format!("start > messages > {name}"));
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {
            // Typing: the field keeps the text.
            lab_conversation_page::Handler::Draft => {}
        }
    }
}

/// A grid of photos.
pub struct PhotosPage;

impl Page<AppState> for PhotosPage {
    const PAGE: &'static BuiltPage = &lab_photos_page::PAGE;
    type Handler = lab_photos_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let photos: Vec<Item> = (0..PHOTOS).map(|at| Item::Record(vec![("at".to_string(), ItemValue::Int(at)), ("color".to_string(), ItemValue::Color(photo_color(at)))])).collect();
        host.ui.set_items(lab_photos_page::NAMES.photos, &photos).expect("each photo once");
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > photos");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {
            lab_photos_page::Handler::PhotoOpened(at) => {
                // The pressed photo flies, not the one a flip of the
                // photo page named for the way back (`show_photo`).
                if let Some(pressed) = host.ui.rows(lab_photos_page::NAMES.photos).get(at) {
                    host.ui.set_page_shared_item(*pressed);
                }
                stage_page_opens(host);
                host.nav.go(PhotoPage { at: at as i64 });
            }
        }
    }
}

/// One photo, big.
pub struct PhotoPage {
    /// Which photo shows: 0 for the first of the grid.
    pub at: i64,
}

impl PhotoPage {
    fn show_photo(&self, host: &mut Host<AppState>) {
        host.ui.runtime.set_prop(lab_photo_page::NAMES.picture, prop::BACKGROUND, photo_color(self.at));
        host.ui.set_text(lab_photo_page::NAMES.title, &format!("dusk {}", self.at + 1));
        let at: i64 = self.at;
        top_of_stage_is::<PhotoPage>(host, true);
        // Back flies to this photo's place in the grid, whichever
        // photo the page was opened with.
        host.with_page::<PhotosPage>(|_, host| {
            if let Some(shown) = host.ui.rows(lab_photos_page::NAMES.photos).get(at as usize) {
                host.ui.set_page_shared_item(*shown);
            }
        });
        host.with_parent_page::<TransitionsPage>(|_, host| host.ui.set_text(NAMES.path, &format!("start > photos > dusk {}", at + 1)));
    }
}

impl Page<AppState> for PhotoPage {
    const PAGE: &'static BuiltPage = &lab_photo_page::PAGE;
    type Handler = lab_photo_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        play_picked(host);
        self.show_photo(host);
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        // Another photo on the same page: no page opens. The page
        // plays the effect where it stands, forward for the next photo
        // and back for the one before, and swaps the photo while it is
        // out of sight (`out_for_replay`).
        let (at, direction): (i64, PageDirection) = match event.handler {
            lab_photo_page::Handler::Previous => ((self.at + PHOTOS - 1) % PHOTOS, PageDirection::Back),
            lab_photo_page::Handler::Next => ((self.at + 1) % PHOTOS, PageDirection::Forward),
        };
        self.at = at;
        stage_page_opens(host);
        host.nav.replay_page_transition(direction);
    }

    fn out_for_replay(&mut self, host: &mut Host<AppState>) {
        self.show_photo(host);
    }
}

/// Rows, two of which open a page.
pub struct SettingsPage;

impl Page<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &lab_settings_page::PAGE;
    type Handler = lab_settings_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > settings");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        use lab_settings_page::Handler as Row;
        match event.handler {
            Row::AccentColor => {
                stage_page_opens(host);
                host.nav.go(AccentPage);
            }
            Row::ReadMe => {
                stage_page_opens(host);
                host.nav.go(ReadMePage);
            }
            // Rows that open nothing: each leans under a press, as a
            // row of a phone's settings does.
            Row::Theme | Row::Lock | Row::Sounds | Row::Wifi | Row::Battery => {}
        }
    }
}

/// The colors to pick the accent from. A pick goes back.
pub struct AccentPage;

impl Page<AppState> for AccentPage {
    const PAGE: &'static BuiltPage = &lab_accent_page::PAGE;
    type Handler = lab_accent_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let colors: Vec<Item> = ACCENTS.iter().map(|(name, color)| Item::Record(vec![("name".to_string(), ItemValue::Str(name.to_string())), ("color".to_string(), ItemValue::Color(*color))])).collect();
        host.ui.set_items(lab_accent_page::NAMES.colors, &colors).expect("each color once");
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > settings > accent color");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {
            lab_accent_page::Handler::AccentPicked(at) => {
                host.app.lab.accent = ACCENTS[at].1;
                // The start page shows the new color when it comes back.
                host.nav.back();
            }
        }
    }
}

/// 120 rows.
pub struct LongListPage;

impl Page<AppState> for LongListPage {
    const PAGE: &'static BuiltPage = &lab_long_list_page::PAGE;
    type Handler = lab_long_list_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = (1..=120).map(|at| Item::Record(vec![("at".to_string(), ItemValue::Int(at)), ("number".to_string(), ItemValue::Str(format!("{at:03}"))), ("title".to_string(), ItemValue::Str(format!("row {at}")))])).collect();
        host.ui.set_items(lab_long_list_page::NAMES.rows, &rows).expect("each row once");
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > long list");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A few lines about the lab.
pub struct ReadMePage;

impl Page<AppState> for ReadMePage {
    const PAGE: &'static BuiltPage = &lab_read_me_page::PAGE;
    type Handler = lab_read_me_page::Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        play_picked(host);
    }

    fn show(&mut self, host: &mut Host<AppState>) {
        stage_page_shows::<Self>(host, "start > read me");
    }

    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        play_picked(host);
        Back::Leave
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

#[cfg(test)]
mod tests {
    use turbodot::Program;
    use turbodot::gogo::{Draw, NodeId};

    use super::*;

    /// A window on a desk: the bar on the left, the stage beside it.
    const SIZE: SizeEpx = SizeEpx::new(1500.0, 1100.0);

    fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
        program.frame(SIZE, dt)
    }

    /// Frames until no page is on its way: a turn of many items takes
    /// longer than a slide, and the "Speed" slider makes it longer still.
    fn let_the_turn_end(program: &mut Program<AppState>) {
        frames_of_the_turn(program);
    }

    /// The lab, with its start page at rest.
    fn lab() -> Program<AppState> {
        let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), TransitionsPage).expect("the pages can be shown");
        frame(&mut program, 0.0);
        let_the_turn_end(&mut program);
        program
    }

    /// A tap on `node` of the page the stage shows on top, where the
    /// window has it.
    fn tap_in_stage(program: &mut Program<AppState>, node: NodeId, t: f64) {
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let at: PointEpx = ui.to_window(ui.layout().expect("laid out").rect(node).center());
        program.touch(Phase::Down, at, t);
        program.touch(Phase::Up, at, t + 0.05);
    }

    /// Row `at` of `repeat` on the page the stage shows on top.
    fn row_in_stage(program: &Program<AppState>, repeat: impl turbodot::gogo::RepeatName, at: usize) -> NodeId {
        program.child_page_ui(NAMES.stage).expect("the stage shows a page").rows(repeat)[at]
    }

    /// How many boxes of the live page `P` are drawn turned in 3D.
    fn turned_boxes<P: 'static>(program: &mut Program<AppState>) -> usize {
        let mut count: usize = 0;
        program.with_page::<P>(|_, host| count = host.ui.draws.iter().filter(|draw| matches!(draw, Draw::TurnPush { .. })).count());
        count
    }

    /// What the live page `P` draws above every page: a shared item that
    /// is held or flies.
    fn drawn_above<P: 'static>(program: &mut Program<AppState>) -> Vec<Draw> {
        let mut above: Vec<Draw> = Vec::new();
        program.with_page::<P>(|_, host| above = host.ui.top_draws.clone());
        above
    }

    /// Where anims have `node` of the live page `P`: how far down, how
    /// large, how solid.
    fn pose<P: 'static>(program: &mut Program<AppState>, node: NodeId) -> (f32, f32, f32) {
        let mut pose: (f32, f32, f32) = (0.0, 1.0, 1.0);
        program.with_page::<P>(|_, host| {
            let motion = &host.ui.runtime.motion[node];
            pose = (motion.translate.y.0, motion.scale[0], motion.opacity);
        });
        pose
    }

    /// Frames until the page `P` is drawn.
    fn until_drawn<P: 'static>(program: &mut Program<AppState>) {
        for _ in 0..300 {
            if program.is_drawn::<P>() {
                return;
            }
            frame(program, 1.0 / 60.0);
        }
        panic!("the page is not drawn after five seconds");
    }

    /// The lab at rest on its people page, with `continuum` picked.
    fn lab_on_people() -> Program<AppState> {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.continuum, 1.0);
        frame(&mut program, 0.016);
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 2.0);
        let_the_turn_end(&mut program);
        program
    }

    /// A tile of the stage that is held leans away under the finger, as a
    /// tile of Windows Phone does, and lies flat again once let go.
    ///
    /// Red when a held tile is drawn flat: the lean is the tile's answer
    /// to a press, before the page turns.
    #[test]
    fn a_held_tile_of_the_stage_leans() {
        let mut program: Program<AppState> = lab();
        let tile: NodeId = lab_start_page::NAMES.weather;
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let rect = ui.layout().expect("laid out").rect(tile);
        // Near the tile's right edge, a third of the way down.
        let at: PointEpx = ui.to_window(PointEpx { x: rect.x + rect.w * 0.9, y: rect.y + rect.h * 0.33 });
        program.touch(Phase::Down, at, 1.0);
        frame(&mut program, 0.016);
        frame(&mut program, 0.016);
        let mut lean: (f32, f32, f32) = (0.0, 0.0, 1.0);
        program.with_page::<StartPage>(|_, host| lean = host.ui.runtime.press_tilt_of(tile));
        assert!(lean.1 > 1.0 && lean.2 < 1.0, "the tile leans about its upright axis and is smaller: {lean:?}");
        assert_eq!(turned_boxes::<StartPage>(&mut program), 1, "the held tile is drawn turned");
        program.touch(Phase::Cancel, at, 1.5);
        for _ in 0..30 {
            frame(&mut program, 0.016);
        }
        assert_eq!(turned_boxes::<StartPage>(&mut program), 0, "let go, the tile is flat again");
    }

    /// What the lab's `ui/turnstile.gogo` says before gogo's own blocks.
    const TURNSTILE_HEADER: &str = "// The page transitions of Windows Phone, each a `page_transition` block.\n\
//\n\
// A copy of gogo's own (`crates/gogo-ui/src/own_page_transitions/`),\n\
// made by the test `the_labs_blocks_are_gogos_own`: change the files\n\
// there, then run that test with TOUR_WRITE_TURNSTILE=1.\n\
//\n\
// A page takes one of gogo's own with one word, `page_transition=feather`\n\
// on its View, and no `uses`. The lab uses this copy instead: its code\n\
// picks among all thirteen while it runs, and a page is built with only\n\
// the block its View names. The boxes that move by themselves say\n\
// `page_item=true`; a page that marks none moves as one piece.\n\
//\n\
// Each exit says `wait_for_completion=true`: the page that comes in\n\
// starts once the one that goes is gone, as on the phone.\n\
//\n\
// The curves: `expo_in` leaves, slow for most of its time and then\n\
// away at once; `expo_out` arrives, there almost at once and then\n\
// settling. A box that leaves stays solid until\n\
// the last frames of its turn, and one that comes is solid from its\n\
// first: the turn is what a person sees, not a fade.\n\
";

    /// The lab's `ui/turnstile.gogo` is gogo's own thirteen blocks, word
    /// for word, under the lab's own lines of comment
    /// (`TURNSTILE_HEADER`).
    ///
    /// Needed because the lab's code picks among all of them while it
    /// runs, so its pages use a file that has them all; a repair of one
    /// of gogo's own must reach that file.
    #[test]
    fn the_labs_blocks_are_gogos_own() {
        use turbodot::gogo::own_page_transitions::OWN_PAGE_TRANSITIONS;
        let mut made: String = TURNSTILE_HEADER.to_string();
        for own in OWN_PAGE_TRANSITIONS {
            made.push('\n');
            made.push_str(&own.text.replace("\r\n", "\n"));
        }
        let file: std::path::PathBuf = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/turnstile.gogo");
        if std::env::var_os("TOUR_WRITE_TURNSTILE").is_some() {
            std::fs::write(&file, &made).expect("written");
        }
        assert!(std::fs::read_to_string(&file).is_ok_and(|copy| copy.replace("\r\n", "\n") == made), "ui/turnstile.gogo is older than gogo's own page transitions: run this test with TOUR_WRITE_TURNSTILE=1");
    }

    /// A tile under the mouse has a pale line inside its edge, and no
    /// tile has one while the mouse is elsewhere. The line takes no room:
    /// all else on the page is drawn as before.
    ///
    /// Red when the mouse shows no line, or the line pushes the tile's
    /// content in, as a border would.
    #[test]
    fn a_tile_under_the_mouse_has_a_line_inside_its_edge() {
        let mut program: Program<AppState> = lab();
        let tile: NodeId = lab_start_page::NAMES.weather;
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let rect = ui.layout().expect("laid out").rect(tile);
        let at: PointEpx = ui.to_window(PointEpx { x: rect.x + rect.w * 0.5, y: rect.y + rect.h * 0.5 });
        let pale: Color = Color([0xFF, 0xFF, 0xFF, 77]);
        let lines = |program: &mut Program<AppState>| -> Vec<(Epx, Epx, Epx)> {
            let mut lines: Vec<(Epx, Epx, Epx)> = Vec::new();
            program.with_page::<StartPage>(|_, host| lines = host.ui.draws.iter().filter_map(|draw| match draw { Draw::Quad { rect, border, border_color, .. } if *border_color == pale => Some((rect.w, rect.h, *border)), _ => None }).collect());
            lines
        };
        assert!(lines(&mut program).is_empty(), "no line while the mouse is elsewhere");
        let mut at_rest: Vec<Draw> = Vec::new();
        program.with_page::<StartPage>(|_, host| at_rest = host.ui.draws.clone());
        program.mouse_moved(at, 1.0, Mods::default());
        frame(&mut program, 0.016);
        assert_eq!(lines(&mut program), [(rect.w, rect.h, Epx(3.0))], "one line, the tile's size, 3 thick");
        let mut under_mouse: Vec<Draw> = Vec::new();
        program.with_page::<StartPage>(|_, host| under_mouse = host.ui.draws.clone());
        under_mouse.retain(|draw| !matches!(draw, Draw::Quad { border_color, .. } if *border_color == pale));
        assert!(under_mouse == at_rest, "all else on the page is drawn as before");
    }

    /// A page opened in the stage plays the whole transition, as one that
    /// covers the window does: the page under it turns away first, the new
    /// one shows once that is over, and Back does the same the other way.
    ///
    /// Red when the page that waits is drawn while the other one turns
    /// away (it stood at rest over it), or when the page under plays no
    /// exit.
    #[test]
    fn a_page_opened_in_the_stage_waits_for_the_page_under_it() {
        let mut program: Program<AppState> = lab();
        assert!(program.child_page::<StartPage>(NAMES.stage).is_some());
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 1.0);
        frame(&mut program, 0.1);
        assert!(program.is_drawn::<StartPage>() && !program.is_drawn::<PeoplePage>(), "the start page goes first");
        assert!(turned_boxes::<StartPage>(&mut program) > 0, "its tiles turn away");
        // What reaches the screen: nothing of the page that waits.
        let mut waiting: Vec<Draw> = Vec::new();
        program.with_page::<PeoplePage>(|_, host| waiting = host.ui.draws.clone());
        assert!(waiting.is_empty() || !program.lists_for_renderer().contains(&waiting), "the page that waits is not handed to the renderer");
        assert!(program.lists_for_renderer().iter().flatten().all(|draw| !matches!(draw, Draw::Text { .. }) || !format!("{draw:?}").contains("Anna")), "no row of the people page is drawn yet");
        until_drawn::<PeoplePage>(&mut program);
        frame(&mut program, 0.05);
        assert!(turned_boxes::<PeoplePage>(&mut program) > 0, "then the rows of the people page turn in");
        let_the_turn_end(&mut program);
        assert!(program.child_page::<PeoplePage>(NAMES.stage).is_some() && !program.is_drawn::<StartPage>(), "the start page rests under it, not drawn");
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > people"));

        // Back, by the lab's own button: the same the other way.
        program.tap(NAMES.back, 2.0);
        frame(&mut program, 0.1);
        assert!(program.is_drawn::<PeoplePage>() && !program.is_drawn::<StartPage>(), "the people page goes first");
        assert!(turned_boxes::<PeoplePage>(&mut program) > 0);
        let_the_turn_end(&mut program);
        assert!(program.child_page::<StartPage>(NAMES.stage).is_some() && program.page::<TransitionsPage>().is_some());
        assert_eq!((turned_boxes::<StartPage>(&mut program), program.ui().text_of(NAMES.path)), (0, Some("start")));

        // The person goes on while two pages still move: both are in
        // place at once, and the next move starts.
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 3.0);
        frame(&mut program, 0.1);
        program.tap(NAMES.back, 3.2);
        frame(&mut program, 0.016);
        assert!(program.is_drawn::<SettingsPage>() && !program.is_drawn::<StartPage>(), "the open is over: the settings page leaves now, and the start page waits for it");
        assert!(program.page::<TransitionsPage>().is_some(), "the lab itself stays");
        let_the_turn_end(&mut program);
        assert!(program.child_page::<StartPage>(NAMES.stage).is_some());

        // Home, from two pages deep: the start page again.
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 4.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_settings_page::NAMES.accent_color, 5.0);
        let_the_turn_end(&mut program);
        assert!(program.child_page::<AccentPage>(NAMES.stage).is_some());
        program.tap(NAMES.home, 6.0);
        let_the_turn_end(&mut program);
        assert!(program.child_page::<StartPage>(NAMES.stage).is_some());
        assert_eq!(program.live_page_count(), 2, "the lab and its start page: the pages between are freed");
    }

    /// The stage says `clip_contents=true`: what a page of it draws is cut
    /// at the stage's sides, also the picture that flies above the pages.
    ///
    /// Red when a box does not cut its pages: a title that turns in 3D is
    /// drawn over the bar on top of the stage.
    #[test]
    fn the_stage_cuts_a_page_that_turns() {
        let mut program: Program<AppState> = lab_on_people();
        let stage: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.stage);
        let is_cut = |list: &Vec<Draw>| -> bool { list.first() == Some(&Draw::ClipPush(stage)) && list.last() == Some(&Draw::ClipPop) };
        let clara: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 2);
        tap_in_stage(&mut program, clara, 3.0);
        frame(&mut program, 0.2);
        let lists: Vec<Vec<Draw>> = program.lists_for_renderer();
        let turning: Vec<&Vec<Draw>> = lists.iter().filter(|list| list.iter().any(|draw| matches!(draw, Draw::TurnPush { .. }))).collect();
        assert!(!turning.is_empty() && turning.iter().all(|list| is_cut(list)), "the rows that turn away are cut at the stage's sides");
        let held: Vec<Draw> = drawn_above::<PeoplePage>(&mut program);
        assert!(lists.iter().any(|list| is_cut(list) && list[1..list.len() - 1] == held[..]), "and so is the picture held above the pages");
        // The lab's own page is in no box: nothing cuts it.
        assert!(!is_cut(&lists[0]));
    }

    /// A page in a box turns with the box: each list of a page in the
    /// stage reaches the renderer inside the turn of the stage's frame,
    /// the one the lab's own page draws that frame under.
    ///
    /// Red when a child page takes its box's place and fade only: the
    /// frame turns and the page in it stays upright.
    #[test]
    fn a_page_in_a_box_that_turns_is_turned_with_it() {
        let mut program: Program<AppState> = lab_on_people();
        let is_a_turn = |draw: &Draw| -> bool { matches!(draw, Draw::RotatePush { .. }) };
        assert!(!program.lists_for_renderer().iter().flatten().any(is_a_turn), "at rest nothing turns");
        assert!(program.with_page::<TransitionsPage>(|_, host| host.ui.runtime.set_prop(NAMES.stage_frame, prop::ROTATE, 20.0)));
        frame(&mut program, 0.016);
        let lists: Vec<Vec<Draw>> = program.lists_for_renderer();
        let frames_turn: Draw = lists[0].iter().copied().find(is_a_turn).expect("the lab's page turns the stage's frame");
        let in_stage: Vec<&Vec<Draw>> = lists.iter().skip(1).filter(|list| list.iter().any(|draw| matches!(draw, Draw::Text { .. }))).collect();
        assert!(!in_stage.is_empty(), "the people page is drawn: {} lists", lists.len());
        for list in in_stage {
            assert_eq!((list.first(), list.last()), (Some(&frames_turn), Some(&Draw::RotatePop)), "a list of the page in the stage is inside the frame's turn");
        }
    }

    /// `continuum`: the picture of the row that was pressed stays lit
    /// while the other rows turn away. Then it flies to the big picture
    /// of the page that opens, which carries the same `page_shared_as=`
    /// label, and fades as that one grows out of it: the two fly side by
    /// side. Both reach the renderer. Back does the same the other way.
    ///
    /// Red when the picture turns away with the rest, when what a page
    /// draws above every page is not handed to the renderer (the picture
    /// showed on neither page while it flew), or when one of the two
    /// flies a frame behind the other (two boxes showed).
    #[test]
    fn the_pressed_picture_flies_to_the_next_page() {
        let mut program: Program<AppState> = lab_on_people();
        assert!(drawn_above::<PeoplePage>(&mut program).is_empty(), "at rest nothing is above the page");
        let clara: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 2);
        let big: NodeId = lab_person_page::NAMES.avatar;

        // Forward: the rows turn away, the picture stays.
        tap_in_stage(&mut program, clara, 3.0);
        frame(&mut program, 0.2);
        assert!(program.is_drawn::<PeoplePage>() && !program.is_drawn::<PersonPage>(), "the people page goes first");
        let held: Vec<Draw> = drawn_above::<PeoplePage>(&mut program);
        assert!(!held.is_empty() && !held.iter().any(|draw| matches!(draw, Draw::TurnPush { .. })), "the pressed picture is drawn above its page, not turned");
        assert!(program.lists_for_renderer().iter().any(|list| list.len() == held.len() + 2 && list[1..=held.len()] == held[..]), "and reaches the renderer, cut at the stage's sides");
        // The row's own picture: the one box its page holds above the rest.
        let mut lifted: Vec<NodeId> = Vec::new();
        program.with_page::<PeoplePage>(|_, host| lifted = host.ui.runtime.page_shared_lifted().to_vec());
        let [small] = lifted[..] else { panic!("one picture is held: {lifted:?}") };
        assert_eq!(pose::<PeoplePage>(&mut program, small), (0.0, 1.0, 1.0), "where it was, lit");

        // The person's page shows: both pictures fly, side by side.
        until_drawn::<PersonPage>(&mut program);
        for _ in 0..4 {
            frame(&mut program, 1.0 / 60.0);
        }
        let (comes, leaves): ((f32, f32, f32), (f32, f32, f32)) = (pose::<PersonPage>(&mut program, big), pose::<PeoplePage>(&mut program, small));
        assert!(comes.1 < 1.0 && leaves.1 > 1.0, "one grows out of the other: {comes:?} {leaves:?}");
        // The big picture is 150 wide, the small one 60.
        assert!((comes.1 * 150.0 - leaves.1 * 60.0).abs() < 0.01, "as large as each other: {comes:?} {leaves:?}");
        assert!(leaves.2 == 1.0 && comes.2 < 0.5, "early in the flight the one that leaves is solid still: {comes:?} {leaves:?}");
        let lists: Vec<Vec<Draw>> = program.lists_for_renderer();
        let is_listed = |above: Vec<Draw>| -> bool { lists.iter().any(|list| list.len() == above.len() + 2 && list[1..=above.len()] == above[..]) };
        assert!(is_listed(drawn_above::<PersonPage>(&mut program)) && is_listed(drawn_above::<PeoplePage>(&mut program)), "both reach the renderer");
        let_the_turn_end(&mut program);
        assert_eq!(pose::<PersonPage>(&mut program, big), (0.0, 1.0, 1.0), "the big picture is in place, solid");
        assert!(drawn_above::<PersonPage>(&mut program).is_empty() && !program.is_drawn::<PeoplePage>(), "a box of its page again, over the people page at rest");
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > people > Clara"));

        // Back: the big picture stays lit, then flies to the row's.
        assert!(program.back());
        frame(&mut program, 0.2);
        assert!(program.is_drawn::<PersonPage>() && !drawn_above::<PersonPage>(&mut program).is_empty(), "the big picture stays lit while its page turns away");
        until_drawn::<PeoplePage>(&mut program);
        for _ in 0..4 {
            frame(&mut program, 1.0 / 60.0);
        }
        assert!(program.is_drawn::<PersonPage>(), "the page that leaves lives until its picture has flown");
        let (comes, leaves): ((f32, f32, f32), (f32, f32, f32)) = (pose::<PeoplePage>(&mut program, small), pose::<PersonPage>(&mut program, big));
        assert!((comes.1 * 60.0 - leaves.1 * 150.0).abs() < 0.01 && leaves.2 == 1.0 && comes.2 < 0.5, "side by side again, the one that leaves solid still: {comes:?} {leaves:?}");
        let_the_turn_end(&mut program);
        assert!(program.child_page::<PeoplePage>(NAMES.stage).is_some() && !program.is_drawn::<PersonPage>(), "then it is gone");
        assert_eq!(pose::<PeoplePage>(&mut program, small), (0.0, 1.0, 1.0));
        assert!(drawn_above::<PeoplePage>(&mut program).is_empty());
    }

    /// Each of the nine effects whose exits wait turns the page that
    /// leaves and then the one that comes, on the way in and on the way
    /// back. With page
    /// transitions off no box turns, and no page waits for the other.
    ///
    /// Red when a page of the stage does not know a block the bar names,
    /// or when a pick in the bar does not reach the pages.
    #[test]
    fn each_effect_turns_the_pages_of_the_stage() {
        let mut program: Program<AppState> = lab();
        assert_eq!(program.ui().picked_tab(NAMES.effect_tabs), Some(Effect::Feather));
        for (tab, effect) in [NAMES.turnstile, NAMES.feather, NAMES.continuum, NAMES.ripple, NAMES.swivel, NAMES.tiles, NAMES.zipper, NAMES.domino, NAMES.flap].into_iter().zip(EFFECTS) {
            let name: &str = name_of(effect);
            program.tap(tab, 1.0);
            frame(&mut program, 0.016);
            assert_eq!((program.app().lab.effect, program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (effect, Some(name)));
            tap_in_stage(&mut program, lab_start_page::NAMES.settings, 2.0);
            frame(&mut program, 0.1);
            assert!(turned_boxes::<StartPage>(&mut program) > 0 && !program.is_drawn::<SettingsPage>(), "{name}: the start page turns away first");
            until_drawn::<SettingsPage>(&mut program);
            frame(&mut program, 0.05);
            assert!(turned_boxes::<SettingsPage>(&mut program) > 0, "{name}: the settings page turns in");
            let_the_turn_end(&mut program);
            assert_eq!(turned_boxes::<SettingsPage>(&mut program), 0, "{name}: in place, flat");
            assert!(program.back());
            frame(&mut program, 0.1);
            assert!(turned_boxes::<SettingsPage>(&mut program) > 0 && !program.is_drawn::<StartPage>(), "{name}: the settings page turns away first");
            until_drawn::<StartPage>(&mut program);
            frame(&mut program, 0.05);
            assert!(turned_boxes::<StartPage>(&mut program) > 0, "{name}: the start page turns back in");
            let_the_turn_end(&mut program);
            assert!(program.child_page::<StartPage>(NAMES.stage).is_some());
        }

        // Page transitions off, with `tiles`: its items fade as the block
        // writes it, all at once. No box turns and no page waits.
        program.tap(NAMES.tiles, 3.0);
        program.tap(NAMES.motion.root, 3.5);
        frame(&mut program, 0.016);
        assert_eq!(program.motion_settings().page_transitions, MotionSetting::Off);
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 4.0);
        frame(&mut program, 0.01);
        assert!(program.is_drawn::<SettingsPage>() && program.is_page_arriving_or_leaving(), "the page that opens is drawn at once, on its way in");
        assert_eq!((turned_boxes::<StartPage>(&mut program), turned_boxes::<SettingsPage>(&mut program)), (0, 0), "no box turns");
        frame(&mut program, 0.05);
        assert!(!program.is_page_arriving_or_leaving(), "over after the 0.03 s that `tiles` fades an item in");
    }

    /// What the live page `P` draws.
    fn draws_of<P: 'static>(program: &mut Program<AppState>) -> Vec<Draw> {
        let mut draws: Vec<Draw> = Vec::new();
        program.with_page::<P>(|_, host| draws = host.ui.draws.clone());
        draws
    }

    /// `revolve` turns the page that leaves and the one that comes at
    /// the same time, about a point behind them: two faces of a cube.
    ///
    /// Red when one page waits for the other, or the pages turn about
    /// their own middle, where the camera is.
    #[test]
    fn revolve_turns_both_pages_at_once_about_a_point_behind_them() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.revolve, 1.0);
        frame(&mut program, 0.016);
        assert_eq!((program.app().lab.effect, program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (Effect::Revolve, Some("revolve")));
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 2.0);
        // Half of the 0.82 s: each face is an eighth of a turn from the
        // front.
        frame(&mut program, 0.41);
        assert!(program.is_drawn::<SettingsPage>(), "the page that comes is on screen with the one that leaves");
        for (page, draws) in [("start", draws_of::<StartPage>(&mut program)), ("settings", draws_of::<SettingsPage>(&mut program))] {
            let turn = draws.iter().find_map(|draw| if let Draw::TurnPush { hinge_x, eye_x, .. } = draw { Some((*hinge_x, *eye_x)) } else { None });
            let Some((hinge_x, eye_x)) = turn else { panic!("the {page} page does not turn") };
            assert!((hinge_x - eye_x).abs() > Epx(5.0), "the {page} page turns about a point behind it, so its middle goes to the side: {hinge_x:?} {eye_x:?}");
        }
        let_the_turn_end(&mut program);
        assert_eq!(turned_boxes::<SettingsPage>(&mut program), 0, "in place, flat");
    }

    /// `burst` blows the items of the page that leaves toward the person
    /// and away from the press, and brings those of the page that comes
    /// from far away, with no turn.
    ///
    /// Red when the items of the page that comes are drawn in place from
    /// the first frame.
    #[test]
    fn burst_blows_the_items_away_and_brings_the_next_ones_from_far() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.burst, 1.0);
        frame(&mut program, 0.016);
        assert_eq!((program.app().lab.effect, program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (Effect::Burst, Some("burst")));
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 2.0);
        frame(&mut program, 0.1);
        assert!(turned_boxes::<StartPage>(&mut program) > 0 && !program.is_drawn::<SettingsPage>(), "the start page's items tip away first");
        until_drawn::<SettingsPage>(&mut program);
        frame(&mut program, 0.05);
        let far: Vec<Draw> = draws_of::<SettingsPage>(&mut program);
        assert_eq!(turned_boxes::<SettingsPage>(&mut program), 0, "the items that come do not turn");
        let_the_turn_end(&mut program);
        assert_ne!(far, draws_of::<SettingsPage>(&mut program), "the items came from somewhere else than their places");
        assert!(program.back());
        frame(&mut program, 0.1);
        assert!(!program.is_drawn::<StartPage>(), "the settings page goes away first");
        until_drawn::<StartPage>(&mut program);
        frame(&mut program, 0.05);
        assert!(turned_boxes::<StartPage>(&mut program) > 0, "the start page's items tip back in");
        let_the_turn_end(&mut program);
        assert_eq!(turned_boxes::<StartPage>(&mut program), 0, "in place, flat");
    }

    /// `ripple` starts each item of the page that leaves later the
    /// further its middle is from the press: 0.0006 s for each epx. The
    /// pressed tile leaves last, 0.06 s after the furthest one
    /// (`pressed_item=last`).
    ///
    /// Red when the items start one after another by their place in an
    /// order, each the same time after the one before, or when the
    /// pressed tile leaves first.
    #[test]
    fn ripple_starts_each_item_by_its_distance_from_the_press() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.ripple, 1.0);
        frame(&mut program, 0.016);
        assert_eq!((program.app().lab.effect, program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (Effect::Ripple, Some("ripple")));
        let names = lab_start_page::NAMES;
        // Every item of the start page, `settings` the fifth.
        const PRESSED: usize = 4;
        let items: [NodeId; 16] = [names.title, names.people, names.messages, names.photos, names.settings, names.long_list, names.read_me, names.music, names.maps, names.games, names.app_title, names.me, names.weather, names.calendar, names.accent_color, names.store];
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let middles: Vec<PointEpx> = items.iter().map(|item| ui.layout().expect("laid out").rect(*item).center()).collect();
        tap_in_stage(&mut program, items[PRESSED], 2.0);
        const FRAME_S: f32 = 1.0 / 120.0;
        let mut started_s: [Option<f32>; 16] = [None; 16];
        for frames in 0..120 {
            frame(&mut program, FRAME_S);
            program.with_page::<StartPage>(|_, host| {
                for (at, item) in items.iter().enumerate() {
                    if started_s[at].is_none() && host.ui.runtime.motion[*item].rotate_y != 0.0 {
                        started_s[at] = Some(frames as f32 * FRAME_S);
                    }
                }
            });
        }
        let started_s: Vec<f32> = started_s.iter().map(|started| started.expect("every item turns within a second")).collect();
        let far = |at: usize| -> f32 { (middles[at].x.0 - middles[PRESSED].x.0).hypot(middles[at].y.0 - middles[PRESSED].y.0) };
        // The seconds an epx: 0.0006 as written, and less on a page
        // whose furthest item would wait longer than the block's
        // `stagger_max_total=0.48`. Read off the two of these items
        // that are furthest apart.
        let others = || (0..items.len()).filter(|at| *at != PRESSED);
        let (nearest, furthest): (usize, usize) = (others().min_by(|a, b| far(*a).total_cmp(&far(*b))).expect("items"), others().max_by(|a, b| far(*a).total_cmp(&far(*b))).expect("items"));
        let sec_an_epx: f32 = (started_s[furthest] - started_s[nearest]) / (far(furthest) - far(nearest));
        assert!(sec_an_epx > 0.0003 && sec_an_epx < 0.00062, "{sec_an_epx} s an epx");
        // Each of the others: later by what it is further away.
        for at in others() {
            let after_s: f32 = started_s[at] - started_s[nearest];
            assert!((after_s - sec_an_epx * (far(at) - far(nearest))).abs() < 0.015, "item {at}, {} epx from the press, started {after_s} s after the nearest, which is {} away", far(at), far(nearest));
        }
        let last_other_s: f32 = (0..items.len()).filter(|at| *at != PRESSED).map(|at| started_s[at]).fold(0.0, f32::max);
        assert!((started_s[PRESSED] - last_other_s - 0.06).abs() < 0.015, "the pressed tile started {} s after the last of the others", started_s[PRESSED] - last_other_s);
    }

    /// How many strips of its picture the live page `P` is drawn as.
    fn strips_of<P: 'static>(program: &mut Program<AppState>) -> usize {
        let mut strips: usize = 0;
        program.with_page::<P>(|_, host| strips = if host.ui.is_drawn_as_strips { host.ui.strip_draws.iter().filter(|draw| matches!(draw, Draw::Image { .. })).count() } else { 0 });
        strips
    }

    /// `blinds` and `louvers` play with no renderer too: the pages are
    /// then drawn as they are, and the turn ends when its strips would.
    ///
    /// Red when a page waits for a picture that nobody makes.
    #[test]
    fn the_strip_effects_end_without_a_renderer() {
        let mut program: Program<AppState> = lab();
        for (tab, effect, name) in [(NAMES.blinds, Effect::Blinds, "blinds"), (NAMES.louvers, Effect::Louvers, "louvers")] {
            program.tap(tab, 1.0);
            frame(&mut program, 0.016);
            assert_eq!((program.app().lab.effect, program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (effect, Some(name)));
            tap_in_stage(&mut program, lab_start_page::NAMES.settings, 2.0);
            frame(&mut program, 0.1);
            assert!(program.is_drawn::<SettingsPage>() && program.is_page_arriving_or_leaving(), "{name}: both pages are on screen as the strips turn");
            assert_eq!((strips_of::<StartPage>(&mut program), strips_of::<SettingsPage>(&mut program)), (0, 0), "{name}: no picture, no strips");
            let_the_turn_end(&mut program);
            assert!(!program.is_page_arriving_or_leaving(), "{name}");
            assert!(program.back());
            let_the_turn_end(&mut program);
            assert!(program.child_page::<StartPage>(NAMES.stage).is_some(), "{name}");
        }
    }

    /// `blinds` shows the page that leaves as eight strips of a picture
    /// of it, and the page that comes the same. In the first instant the
    /// strips have not turned, and the stage looks as the page did.
    /// Once the page that comes is in place it is drawn as it is.
    ///
    /// Red when the strips show the wrong part of the picture, or the
    /// picture is of the wrong place: the stage is a box in the window,
    /// not the window.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn blinds_shows_a_page_as_strips_of_its_picture() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.blinds, 1.0);
        frame(&mut program, 0.016);
        let whole = gpu.draw_program(&mut program).expect("the page is drawn");
        let stage: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.stage);
        // The page's title, which no press changes: the tile pressed
        // below shows its pressed look in the picture.
        let title: RectEpx = { let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page"); let rect: RectEpx = ui.layout().expect("laid out").rect(lab_start_page::NAMES.title); RectEpx { x: ui.to_window(PointEpx { x: rect.x, y: rect.y }).x, y: ui.to_window(PointEpx { x: rect.x, y: rect.y }).y, ..rect } };
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 2.0);
        frame(&mut program, 0.001);
        let cut = gpu.draw_program(&mut program).expect("the page is drawn");
        assert_eq!(strips_of::<StartPage>(&mut program), 8);
        let (mut same, mut lit): (usize, usize) = (0, 0);
        for y in title.y.0 as u32..(title.y + title.h).0 as u32 {
            for x in title.x.0 as u32..(title.x + title.w).0 as u32 {
                let (before, after): ([u8; 4], [u8; 4]) = (whole.at(x, y), cut.at(x, y));
                same += usize::from(before.iter().zip(after).all(|(before, after)| before.abs_diff(after) < 16));
                lit += usize::from(after[0] > 120);
            }
        }
        let all: usize = (title.w.0 as usize) * (title.h.0 as usize);
        assert!(same * 100 >= all * 97, "the title is where it was: {same} of {all} pixels");
        assert!(lit > 40, "and its letters are in the picture: {lit} light pixels");
        assert!(title.x >= stage.x && title.y >= stage.y, "{title:?} {stage:?}");
        // Half way: the strips of the page that comes turn in.
        for _ in 0..24 {
            frame(&mut program, 1.0 / 60.0);
        }
        gpu.draw_program(&mut program).expect("the page is drawn");
        let coming: usize = strips_of::<SettingsPage>(&mut program);
        assert!((1..=8).contains(&coming), "the page that comes is strips too, those that are due: {coming}");
        let_the_turn_end(&mut program);
        gpu.draw_program(&mut program).expect("the page is drawn");
        assert_eq!(strips_of::<SettingsPage>(&mut program), 0, "in place, the page is drawn as it is");
    }

    /// A page in a box is in the strips of the page around it: when the
    /// lab's own page leaves by `blinds`, the tiles of the page its
    /// stage shows are in the lab page's picture. In the first instant
    /// the strips have not turned, and a tile looks as it did.
    ///
    /// Red when the picture is of the lab's own boxes alone: the stage
    /// is empty in the strips.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_page_in_a_box_is_in_the_strips_of_the_page_around_it() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = lab();
        // The page that opens comes by `blinds` too: it waits its turn,
        // and does not cover the strips of the page that leaves. The
        // pick plays on the start page at once: the picture is taken
        // when that is over.
        program.tap(NAMES.blinds, 1.0);
        let_the_turn_end(&mut program);
        let whole = gpu.draw_program(&mut program).expect("the page is drawn");
        let tile: RectEpx = { let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page"); let rect: RectEpx = ui.layout().expect("laid out").rect(lab_start_page::NAMES.messages); let corner: PointEpx = ui.to_window(PointEpx { x: rect.x, y: rect.y }); RectEpx { x: corner.x, y: corner.y, ..rect } };
        assert!(program.with_page::<TransitionsPage>(|_, host| host.ui.set_page_transition(Block::Blinds)));
        program.go(TurnedPage { color: Color::opaque(0x202020), name: "over" });
        frame(&mut program, 0.001);
        let cut = gpu.draw_program(&mut program).expect("the page is drawn");
        assert_eq!(strips_of::<TransitionsPage>(&mut program), 8, "the lab's own page leaves as strips");
        let (mut same, all): (usize, usize) = (0, (tile.w.0 as usize) * (tile.h.0 as usize));
        for y in tile.y.0 as u32..(tile.y + tile.h).0 as u32 {
            for x in tile.x.0 as u32..(tile.x + tile.w).0 as u32 {
                same += usize::from(whole.at(x, y).iter().zip(cut.at(x, y)).all(|(before, after)| before.abs_diff(after) < 16));
            }
        }
        assert!(whole.at(tile.x.0 as u32 + 4, tile.y.0 as u32 + 4)[2] > 150, "the tile is of the lab's blue: {:?}", whole.at(tile.x.0 as u32 + 4, tile.y.0 as u32 + 4));
        assert!(same * 100 >= all * 97, "the tile of the page in the stage is in the strips, where it was: {same} of {all} pixels");
    }

    /// With "Shuffle effects" on, each page that opens comes by another
    /// effect than the one before, and the bar shows which.
    #[test]
    fn shuffle_picks_another_effect_for_each_page_that_opens() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.shuffle.root, 1.0);
        frame(&mut program, 0.016);
        assert!(program.app().lab.is_shuffled);
        tap_in_stage(&mut program, lab_start_page::NAMES.messages, 2.0);
        let first: Effect = program.app().lab.effect;
        assert_ne!(first, Effect::Feather);
        frame(&mut program, 0.016);
        assert_eq!((program.ui().picked_tab(NAMES.effect_tabs), program.ui().text_of(NAMES.now).map(str::to_lowercase).as_deref()), (Some(first), Some(name_of(first))), "the bar shows the effect");
        let_the_turn_end(&mut program);
        let thread: NodeId = row_in_stage(&program, lab_messages_page::NAMES.threads, 0);
        tap_in_stage(&mut program, thread, 3.0);
        assert_ne!(program.app().lab.effect, first);
        let_the_turn_end(&mut program);
        assert_eq!(program.child_page::<ConversationPage>(NAMES.stage).map(|page| page.name), Some("Anna"));
    }

    /// A drag of `slider` of the lab's bar from its middle past one of
    /// its ends, the right one with `is_to_max`: the slider takes its
    /// `max=`, or its `min=`.
    fn slide_to_end(program: &mut Program<AppState>, slider: NodeId, is_to_max: bool, t: f64) {
        let rect: RectEpx = program.ui().layout().expect("laid out").rect(slider);
        let middle: PointEpx = rect.center();
        let past_the_end: PointEpx = PointEpx::new(if is_to_max { (rect.x + rect.w).0 + 50.0 } else { rect.x.0 - 50.0 }, middle.y.0);
        program.touch(Phase::Down, middle, t);
        program.touch(Phase::Move, past_the_end, t + 0.05);
        program.touch(Phase::Up, past_the_end, t + 0.1);
        frame(program, 0.0);
    }

    /// How many frames of a sixtieth of a second pass until no page is on
    /// its way.
    fn frames_of_the_turn(program: &mut Program<AppState>) -> usize {
        for frames in 1..2000 {
            frame(program, 1.0 / 60.0);
            if !program.is_page_arriving_or_leaving() {
                return frames;
            }
        }
        panic!("a page is still on its way after half a minute");
    }

    /// The "Speed" slider plays every effect faster or slower: at its
    /// left end, 0.1, a page takes ten times as long to open. "Page
    /// transitions" off and on again keeps the speed.
    ///
    /// Red when the slider's number does not reach the clock the slots
    /// play by.
    #[test]
    fn the_speed_slider_plays_every_effect_slower() {
        let mut program: Program<AppState> = lab();
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 1.0);
        let as_written: usize = frames_of_the_turn(&mut program);
        assert!(program.back());
        let_the_turn_end(&mut program);

        slide_to_end(&mut program, NAMES.speed.root, false, 2.0);
        assert_eq!(program.motion_settings().page_transitions, MotionSetting::AtSpeed(0.1));
        assert_eq!(program.ui().text_of(NAMES.speed_word), Some("0.10\u{d7}"));
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 3.0);
        let at_a_tenth: usize = frames_of_the_turn(&mut program);
        assert!((as_written * 10).abs_diff(at_a_tenth) <= 12, "{at_a_tenth} frames at a tenth of the speed, {as_written} as written");

        program.tap(NAMES.motion.root, 4.0);
        frame(&mut program, 0.016);
        assert_eq!(program.motion_settings().page_transitions, MotionSetting::Off);
        program.tap(NAMES.motion.root, 4.5);
        frame(&mut program, 0.016);
        assert_eq!(program.motion_settings().page_transitions, MotionSetting::AtSpeed(0.1));
    }

    /// How anims have the first and the last row of the people page.
    fn first_and_last_row(program: &mut Program<AppState>) -> (String, String) {
        let (first, last): (NodeId, NodeId) = (row_in_stage(program, lab_people_page::NAMES.people, 0), row_in_stage(program, lab_people_page::NAMES.people, PEOPLE.len() - 1));
        let mut rows: (String, String) = (String::new(), String::new());
        program.with_page::<PeoplePage>(|_, host| rows = (format!("{:?}", host.ui.runtime.motion[first]), format!("{:?}", host.ui.runtime.motion[last])));
        rows
    }

    /// The "Stagger" slider turns how far apart the items of a page
    /// start: at 0 every row of the people page turns in at once, and as
    /// written the last row is behind the first.
    ///
    /// Red when the slider's number does not reach the effects.
    #[test]
    fn the_stagger_slider_starts_every_item_at_once() {
        let mut program: Program<AppState> = lab();
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 1.0);
        until_drawn::<PeoplePage>(&mut program);
        frame(&mut program, 0.1);
        let (first, last): (String, String) = first_and_last_row(&mut program);
        assert_ne!(first, last, "as written, the last row starts later");
        let_the_turn_end(&mut program);
        assert!(program.back());
        let_the_turn_end(&mut program);

        slide_to_end(&mut program, NAMES.stagger.root, false, 2.0);
        assert_eq!(program.page_transition_tuning().stagger_scale, 0.0);
        assert_eq!(program.ui().text_of(NAMES.stagger_word), Some("\u{d7}0.0"));
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 3.0);
        until_drawn::<PeoplePage>(&mut program);
        frame(&mut program, 0.1);
        let (first, last): (String, String) = first_and_last_row(&mut program);
        assert_eq!(first, last, "with no stagger every row is as far along");
    }

    /// How far the camera is from the first box of the start page that
    /// turns.
    fn camera_distance(program: &mut Program<AppState>) -> f32 {
        let mut focal: Option<f32> = None;
        program.with_page::<StartPage>(|_, host| {
            focal = host.ui.draws.iter().find_map(|draw| match draw {
                Draw::TurnPush { focal, .. } => Some(focal.0),
                _ => None,
            })
        });
        focal.expect("a box of the start page turns")
    }

    /// The "depth" slider puts the camera further from the pages, in
    /// widths of the stage: at its right end, 4 widths, a box that turns
    /// is seen from two and a half times as far as at 1.6.
    ///
    /// Red when the slider's number does not reach the boxes that turn.
    #[test]
    fn the_depth_slider_moves_the_camera() {
        let mut program: Program<AppState> = lab();
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 1.0);
        frame(&mut program, 0.1);
        let as_written: f32 = camera_distance(&mut program);
        let stage: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.stage);
        assert!((as_written - 1.6 * stage.w.0).abs() < 1.0, "the camera is {as_written} from a stage {} wide", stage.w.0);
        let_the_turn_end(&mut program);
        assert!(program.back());
        let_the_turn_end(&mut program);

        slide_to_end(&mut program, NAMES.depth.root, true, 2.0);
        assert_eq!(program.ui().text_of(NAMES.depth_word), Some("4.0 \u{d7} width"));
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 3.0);
        frame(&mut program, 0.1);
        let far: f32 = camera_distance(&mut program);
        assert!((far / as_written - 2.5).abs() < 0.01, "{far} at 4 widths, {as_written} at 1.6");
    }

    /// "Replay" plays the effect again on the page on top, where it
    /// stands: the page turns away, then turns in, and no other page
    /// shows or opens. On the start page too, which no page is under. A
    /// press on an effect of the list plays that effect the same way.
    ///
    /// Red when "Replay" opens a page or shows the page under, when the
    /// page does not come in again, and when a picked effect waits for
    /// the next open.
    #[test]
    fn replay_plays_the_page_on_top_again_where_it_stands() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.replay, 1.0);
        frame(&mut program, 0.1);
        assert!(turned_boxes::<StartPage>(&mut program) > 0, "the start page turns away");
        // Its exit and its enter, one after the other: longer than the
        // page's open alone.
        let of_a_replay: usize = frames_of_the_turn(&mut program);
        assert_eq!(turned_boxes::<StartPage>(&mut program), 0, "and stands as before");
        assert_eq!(program.live_page_count(), 2, "no page opens");

        tap_in_stage(&mut program, lab_start_page::NAMES.people, 2.0);
        let of_an_open: usize = frames_of_the_turn(&mut program);
        let anna: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 0);
        tap_in_stage(&mut program, anna, 3.0);
        let_the_turn_end(&mut program);

        program.tap(NAMES.replay, 4.0);
        frame(&mut program, 0.1);
        assert!(turned_boxes::<PersonPage>(&mut program) > 0, "the person's page turns away");
        assert!(!program.is_drawn::<PeoplePage>(), "the page under it stays out of sight");
        let of_this_replay: usize = frames_of_the_turn(&mut program);
        assert!(of_a_replay > of_an_open / 2 && of_this_replay > 20, "an exit and an enter: {of_a_replay} and {of_this_replay} frames, an open {of_an_open}");
        assert_eq!(program.child_page::<PersonPage>(NAMES.stage).map(|page| page.at), Some(0));
        assert_eq!(program.live_page_count(), 4, "the lab, the start page, the people page and the person's page");
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > people > Anna"));
        assert!(program.back());
        let_the_turn_end(&mut program);
        assert!(program.child_page::<PeoplePage>(NAMES.stage).is_some());

        // An effect of the list plays as it is picked.
        program.tap(NAMES.swivel, 6.0);
        frame(&mut program, 0.1);
        assert_eq!(program.app().lab.effect, Effect::Swivel);
        assert!(turned_boxes::<PeoplePage>(&mut program) > 0, "the people page plays the effect picked");
        let_the_turn_end(&mut program);
        assert_eq!(program.live_page_count(), 3);
    }

    /// With `continuum`, a tile that opens an app's page is held and
    /// flies to that page's block: the "weather" tile, which stood with
    /// no `page_shared_as=` and turned away with the others.
    ///
    /// Red when the pressed tile carries no label the next page has.
    #[test]
    fn a_tile_that_opens_an_apps_page_flies_to_its_block() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.continuum, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_start_page::NAMES.weather, 2.0);
        frame(&mut program, 0.1);
        let mut lifted: Vec<NodeId> = Vec::new();
        program.with_page::<StartPage>(|_, host| lifted = host.ui.runtime.page_shared_lifted().to_vec());
        assert_eq!(lifted, [lab_start_page::NAMES.weather], "the pressed tile is held for its flight");
        let_the_turn_end(&mut program);
        assert!(program.child_page::<TurnedPage>(NAMES.stage).is_some());
    }

    /// With `continuum`, the people tile flies to the first person's
    /// picture: the page that opens has a picture of that label in each
    /// row, none of them pressed and none flown before, and the first on
    /// screen takes the flight.
    ///
    /// Red when several boxes of one label leave the flight with no
    /// target: the pressed tile is held, then turns away.
    #[test]
    fn a_tile_that_opens_a_list_flies_to_its_first_row() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.continuum, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 2.0);
        frame(&mut program, 0.1);
        let mut lifted: Vec<NodeId> = Vec::new();
        program.with_page::<StartPage>(|_, host| lifted = host.ui.runtime.page_shared_lifted().to_vec());
        assert_eq!(lifted, [lab_start_page::NAMES.people], "the pressed tile is held for its flight");
        until_drawn::<PeoplePage>(&mut program);
        for _ in 0..4 {
            frame(&mut program, 1.0 / 60.0);
        }
        let mut flying: Vec<NodeId> = Vec::new();
        program.with_page::<PeoplePage>(|_, host| flying = host.ui.runtime.page_shared_lifted().to_vec());
        let [picture] = flying[..] else { panic!("one picture of the people page flies: {flying:?}") };
        let anna: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 0);
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let layout = ui.layout().expect("laid out");
        assert!(layout.rect(anna).contains(layout.rect(picture).center()), "it is the first row's");
        let_the_turn_end(&mut program);
        assert!(drawn_above::<PeoplePage>(&mut program).is_empty(), "at rest nothing is above the page");
    }

    /// How far anims have turned `node` of the live page `P` about its
    /// upright axis, in degrees.
    fn turn_of<P: 'static>(program: &mut Program<AppState>, node: NodeId) -> f32 {
        let mut turn: f32 = 0.0;
        program.with_page::<P>(|_, host| turn = host.ui.runtime.motion[node].rotate_y);
        turn
    }

    /// On Back a wave that starts where the person pressed starts where
    /// the page that leaves was opened from: with `ripple`, the settings
    /// tile is the first of the start page to turn back in, though Back
    /// was pressed on the bar's button, at the far side of the window.
    ///
    /// Red when the wave starts at the back button: the tiles nearest
    /// to the bar come first.
    #[test]
    fn a_wave_on_back_starts_where_the_page_was_opened_from() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.ripple, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_start_page::NAMES.maps, 2.0);
        let_the_turn_end(&mut program);
        program.tap(NAMES.back, 3.0);
        until_drawn::<StartPage>(&mut program);
        frame(&mut program, 0.12);
        let (opened_from, far): (f32, f32) = (turn_of::<StartPage>(&mut program, lab_start_page::NAMES.maps), turn_of::<StartPage>(&mut program, lab_start_page::NAMES.people));
        assert!(opened_from.abs() < far.abs() && far.abs() > 60.0, "the tile the page was opened from is ahead of the far one: {opened_from} against {far}");
        let_the_turn_end(&mut program);
    }

    /// On Back, with `continuum`, the row that holds the picture about
    /// to fly leaves after every other row, as the pressed row does on
    /// the way in: no item of the page was pressed.
    ///
    /// Red when that row leaves at its place in the order, the first.
    #[test]
    fn on_back_the_row_that_holds_the_flying_picture_leaves_last() {
        let mut program: Program<AppState> = lab_on_people();
        let (anna, boris): (NodeId, NodeId) = (row_in_stage(&program, lab_people_page::NAMES.people, 0), row_in_stage(&program, lab_people_page::NAMES.people, 1));
        assert!(program.back());
        frame(&mut program, 0.15);
        let (holds, next): (f32, f32) = (turn_of::<PeoplePage>(&mut program, anna), turn_of::<PeoplePage>(&mut program, boris));
        assert!(holds == 0.0 && next != 0.0, "the first row, whose picture flies to the tile, has not started: {holds}; the second has: {next}");
        let_the_turn_end(&mut program);
        assert!(program.child_page::<StartPage>(NAMES.stage).is_some());
    }

    /// A photo of the grid and the big photo are of close shapes, not
    /// the same one: the small one is stretched on its way, each side by
    /// itself, and the two cover each other all the way. Neither is
    /// scaled the same across as down.
    ///
    /// Red when a box that flies keeps one scale: one of the two then
    /// sticks out past the other on two sides.
    #[test]
    fn a_flying_photo_is_stretched_onto_the_shape_it_lands_on() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.continuum, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_start_page::NAMES.photos, 2.0);
        let_the_turn_end(&mut program);
        let small: NodeId = row_in_stage(&program, lab_photos_page::NAMES.photos, 2);
        let small_box: RectEpx = program.child_page_ui(NAMES.stage).expect("the stage shows a page").layout().expect("laid out").rect(small);
        tap_in_stage(&mut program, small, 3.0);
        until_drawn::<PhotoPage>(&mut program);
        for _ in 0..4 {
            frame(&mut program, 1.0 / 60.0);
        }
        let big: NodeId = lab_photo_page::NAMES.picture;
        let big_box: RectEpx = program.child_page_ui(NAMES.stage).expect("the stage shows a page").layout().expect("laid out").rect(big);
        let (mut comes, mut leaves): ([f32; 2], [f32; 2]) = ([1.0; 2], [1.0; 2]);
        program.with_page::<PhotoPage>(|_, host| comes = host.ui.runtime.motion[big].scale);
        program.with_page::<PhotosPage>(|_, host| leaves = host.ui.runtime.motion[small].scale);
        assert!((comes[0] - comes[1]).abs() > 0.01, "the two shapes differ, so the sides are scaled each by itself: {comes:?}");
        let (wide, tall): (f32, f32) = (comes[0] * big_box.w.0 - leaves[0] * small_box.w.0, comes[1] * big_box.h.0 - leaves[1] * small_box.h.0);
        assert!(wide.abs() < 0.5 && tall.abs() < 0.5, "as wide and as tall as each other on the way: {wide} {tall}");
        let_the_turn_end(&mut program);
    }

    /// "next" on the photo page plays the effect where the page stands
    /// and swaps the photo while the page is out of sight; "previous"
    /// plays it the way Back does. Back then flies to the place of the
    /// photo that shows, not of the one the page was opened with.
    ///
    /// Red when the photo swaps at the press, when the page does not
    /// turn, and when Back flies to the first photo.
    #[test]
    fn a_flip_of_the_photo_plays_the_effect_and_back_flies_to_that_photo() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.continuum, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_start_page::NAMES.photos, 2.0);
        let_the_turn_end(&mut program);
        let first: NodeId = row_in_stage(&program, lab_photos_page::NAMES.photos, 0);
        let third: NodeId = row_in_stage(&program, lab_photos_page::NAMES.photos, 2);
        tap_in_stage(&mut program, first, 3.0);
        let_the_turn_end(&mut program);
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > photos > dusk 1"));

        tap_in_stage(&mut program, lab_photo_page::NAMES.next, 4.0);
        frame(&mut program, 0.1);
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > photos > dusk 1"), "the photo stays while its page leaves");
        assert!(turned_boxes::<PhotoPage>(&mut program) > 0 && !program.is_drawn::<PhotosPage>(), "the page turns away where it stands");
        let_the_turn_end(&mut program);
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > photos > dusk 2"), "swapped while out of sight");
        assert_eq!(program.live_page_count(), 4, "no page opened");

        tap_in_stage(&mut program, lab_photo_page::NAMES.next, 5.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_photo_page::NAMES.next, 6.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_photo_page::NAMES.previous, 7.0);
        frame(&mut program, 0.1);
        // `continuum` leaves forward by a turn to 80 degrees, back by
        // one to -48.
        assert!(turn_of::<PhotoPage>(&mut program, lab_photo_page::NAMES.title) < 0.0, "previous plays the back slots");
        let_the_turn_end(&mut program);
        assert_eq!(program.ui().text_of(NAMES.path), Some("start > photos > dusk 3"));

        assert!(program.back());
        frame(&mut program, 0.1);
        let mut lifted: Vec<NodeId> = Vec::new();
        program.with_page::<PhotosPage>(|_, host| lifted = host.ui.runtime.page_shared_lifted().to_vec());
        assert!(!lifted.contains(&first), "not the photo the page was opened with: {lifted:?}");
        until_drawn::<PhotosPage>(&mut program);
        for _ in 0..4 {
            frame(&mut program, 1.0 / 60.0);
        }
        program.with_page::<PhotosPage>(|_, host| lifted = host.ui.runtime.page_shared_lifted().to_vec());
        assert_eq!(lifted, [third], "the third photo's place takes the flight");
        let_the_turn_end(&mut program);
    }

    /// With Shift held, a move plays at a fifth of the slider's speed;
    /// the next move with Shift up is fast again.
    ///
    /// Red when Shift does not reach the clock the slots play by, or
    /// stays on it.
    #[test]
    fn shift_held_plays_a_move_slowly() {
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.replay, 1.0);
        let fast: usize = frames_of_the_turn(&mut program);
        program.set_mods(turbodot::gogo::Mods::SHIFT);
        program.tap(NAMES.replay, 2.0);
        let slow: usize = frames_of_the_turn(&mut program);
        assert!((fast * 5).abs_diff(slow) <= 12, "{slow} frames with Shift held, {fast} without");
        program.set_mods(turbodot::gogo::Mods::NONE);
        program.tap(NAMES.replay, 3.0);
        let fast_again: usize = frames_of_the_turn(&mut program);
        assert!(fast.abs_diff(fast_again) <= 2, "{fast_again} frames with Shift up again, {fast} before");
    }

    /// A press on a color of the accent page makes it the color the lab
    /// keeps, and goes back to the settings page.
    #[test]
    fn an_accent_pick_goes_back() {
        let mut program: Program<AppState> = lab();
        tap_in_stage(&mut program, lab_start_page::NAMES.settings, 1.0);
        let_the_turn_end(&mut program);
        tap_in_stage(&mut program, lab_settings_page::NAMES.accent_color, 2.0);
        let_the_turn_end(&mut program);
        let red: NodeId = row_in_stage(&program, lab_accent_page::NAMES.colors, 1);
        tap_in_stage(&mut program, red, 3.0);
        let_the_turn_end(&mut program);
        assert!(program.child_page::<SettingsPage>(NAMES.stage).is_some());
        assert_eq!(program.app().lab.accent, ACCENTS[1].1);
    }

    /// The picture that flies from the people page to a person's page is
    /// on screen while it flies: the window's pixels at its middle have
    /// its color.
    ///
    /// Red when what a page draws above every page does not reach the
    /// screen: the stage is empty there.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn the_flying_picture_is_on_screen() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = lab_on_people();
        let clara: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 2);
        tap_in_stage(&mut program, clara, 3.0);
        until_drawn::<PersonPage>(&mut program);
        for _ in 0..6 {
            frame(&mut program, 1.0 / 60.0);
        }
        // The big picture's middle, where its flight has it now.
        let big: NodeId = lab_person_page::NAMES.avatar;
        let mut flown: (f32, f32) = (0.0, 0.0);
        program.with_page::<PersonPage>(|_, host| {
            let motion = &host.ui.runtime.motion[big];
            flown = (motion.translate.x.0, motion.translate.y.0);
        });
        assert!(flown.1 > 20.0, "still far from its place: {flown:?}");
        let ui: &PageUi = program.child_page_ui(NAMES.stage).expect("the stage shows a page");
        let middle: PointEpx = ui.to_window(ui.layout().expect("laid out").rect(big).center());
        let (x, y): (u32, u32) = ((middle.x.0 + flown.0) as u32, (middle.y.0 + flown.1) as u32);
        // A little beside the middle: the letter is there.
        let [red, green, blue, _] = gpu.draw_program(&mut program).expect("the page is drawn").at(x - 10, y - 10);
        // Clara's green, a little darker: one picture fades in as the
        // other fades out, and the two do not add up to a solid one.
        assert!(green > 100 && green > red + 30 && blue < 60, "Clara's green at {x}, {y}: {red} {green} {blue}");
    }

    /// The stage cuts a page that turns at its own top side: the pixels
    /// of the bar above the stage stay the bar's, while the rows just
    /// under that side show the page's photos, which come in turned
    /// toward the person and stand taller than the stage then.
    ///
    /// Red when the cut turns with the box it cuts: a turning page is
    /// drawn over the bar on top.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_turned_page_stays_under_the_bar_on_top() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let mut program: Program<AppState> = lab();
        program.tap(NAMES.turnstile, 1.0);
        frame(&mut program, 0.016);
        // The camera as near as the slider has it: the page's far side
        // comes well past the stage's top.
        slide_to_end(&mut program, NAMES.depth.root, false, 2.0);
        tap_in_stage(&mut program, lab_start_page::NAMES.photos, 3.0);
        until_drawn::<PhotosPage>(&mut program);
        frame(&mut program, 1.0 / 60.0);
        let stage: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.stage);
        let picture = gpu.draw_program(&mut program).expect("the page is drawn");
        let (left, top): (u32, u32) = (stage.x.0 as u32, stage.y.0 as u32);
        // How many pixels of rows `rows`, over the page's right half,
        // differ from the color at the row's left end, where the page
        // is hinged and draws nothing.
        let drawn_in = |rows: std::ops::Range<u32>| -> usize { rows.flat_map(|y| (left + 500..left + 1000).map(move |x| (x, y))).filter(|(x, y)| picture.at(*x, *y) != picture.at(left + 5, *y)).count() };
        assert!(drawn_in(top + 2..top + 20) > 20, "the page's photos show just under the stage's top side");
        assert_eq!(drawn_in(top - 8..top), 0, "and none over the bar above it");
    }

    /// Leaves pictures of the lab at `target/pictures/lab_*.png`, for a
    /// look by eye: the start page, then a walk to a person and back
    /// with `continuum`, frame by frame, and three pages deep with
    /// `turnstile`.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn pictures_of_the_lab() {
        let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
        let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
        std::fs::create_dir_all(pictures).expect("a folder for the pictures");
        let save = |program: &mut Program<AppState>, name: &str| {
            gpu.draw_program(program).expect("the page is drawn").save_png(&std::path::Path::new(pictures).join(format!("lab_{name}.png"))).expect("the picture is saved");
        };
        // Some frames of a move, a tenth of a second apart, then its end.
        let film = |program: &mut Program<AppState>, name: &str, frames: usize| {
            for at in 0..frames {
                for _ in 0..6 {
                    frame(program, 1.0 / 60.0);
                }
                save(program, &format!("{name}_{at}"));
            }
            let_the_turn_end(program);
            save(program, &format!("{name}_end"));
        };
        let mut program: Program<AppState> = lab();
        save(&mut program, "start");

        program.tap(NAMES.continuum, 1.0);
        frame(&mut program, 0.016);
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 2.0);
        film(&mut program, "people", 8);
        let anna: NodeId = row_in_stage(&program, lab_people_page::NAMES.people, 2);
        tap_in_stage(&mut program, anna, 3.0);
        film(&mut program, "person", 9);
        assert!(program.back());
        film(&mut program, "person_back", 9);
        program.tap(NAMES.home, 4.0);
        film(&mut program, "home", 3);

        program.tap(NAMES.turnstile, 5.0);
        frame(&mut program, 0.016);
        tap_in_stage(&mut program, lab_start_page::NAMES.messages, 6.0);
        film(&mut program, "messages", 6);
        let thread: NodeId = row_in_stage(&program, lab_messages_page::NAMES.threads, 1);
        tap_in_stage(&mut program, thread, 7.0);
        film(&mut program, "conversation", 6);
        assert!(program.back());
        film(&mut program, "conversation_back", 6);
        program.tap(NAMES.home, 8.0);
        let_the_turn_end(&mut program);

        for (tile, name) in [(lab_start_page::NAMES.photos, "photos"), (lab_start_page::NAMES.settings, "settings"), (lab_start_page::NAMES.long_list, "long_list"), (lab_start_page::NAMES.read_me, "read_me"), (lab_start_page::NAMES.games, "games")] {
            tap_in_stage(&mut program, tile, 9.0);
            film(&mut program, name, 0);
            program.tap(NAMES.home, 10.0);
            let_the_turn_end(&mut program);
        }

        // `burst` from a press on a tile, and back; `revolve` and the
        // two that cut the page into strips the same.
        for (tab, name) in [(NAMES.burst, "burst"), (NAMES.revolve, "revolve"), (NAMES.blinds, "blinds"), (NAMES.louvers, "louvers")] {
            program.tap(tab, 10.2);
            frame(&mut program, 0.016);
            tap_in_stage(&mut program, lab_start_page::NAMES.people, 10.4);
            film(&mut program, name, 10);
            assert!(program.back());
            film(&mut program, &format!("{name}_back"), 10);
        }

        // The three sliders: a near camera, items far apart, a third of
        // the speed. Then "Replay" on the people page.
        slide_to_end(&mut program, NAMES.depth.root, false, 11.0);
        slide_to_end(&mut program, NAMES.stagger.root, true, 12.0);
        let speed: RectEpx = program.ui().layout().expect("laid out").rect(NAMES.speed.root);
        let slow: PointEpx = PointEpx::new((speed.x + speed.w * 0.25).0, speed.center().y.0);
        program.touch(Phase::Down, slow, 13.0);
        program.touch(Phase::Up, slow, 13.05);
        program.tap(NAMES.feather, 14.0);
        frame(&mut program, 0.016);
        tap_in_stage(&mut program, lab_start_page::NAMES.people, 15.0);
        film(&mut program, "tuned", 14);
        program.tap(NAMES.replay, 16.0);
        film(&mut program, "replay", 14);
    }
}
