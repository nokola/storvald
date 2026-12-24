//! Load groups: pictures a program loads together when a page asks for
//! them, and frees together, as a game does a level's art.
//!
//! - `assets.toml` puts a picture in a group (`load_group = "forest"`),
//!   and the build names each group in Rust (`ui::load_groups::FOREST`).
//! - A page asks with `host.assets.load_group(load_groups::FOREST)`: the
//!   group's pictures are decoded on a thread, and each frame uploads
//!   them for a few ms, one at least, so art that lands holds no frame.
//!   The page hears `Page::group_loaded` once each one is on the GPU, and
//!   reads `host.assets.group_progress` for a loading bar meanwhile.
//! - `host.assets.unload_group` frees each of the group's pictures no
//!   live page shows; the others when the page that shows them is freed.
//! - A page that shows a picture of a group no page asked for gets it as
//!   its `loading` says: decoded in that frame (`eager`), or on a thread,
//!   a frame or more late (`lazy`). The log says so.
//!
//! A picture made of outlines (an SVG) is ready at once: its pixels are
//! made at the size a page shows it.
//!
//! The pictures of every group are inside the program's file, as all its
//! pictures are: the system reads a group's bytes when it is decoded, and
//! never before.

use gogo_ui::{ImageKey, Images};

use crate::pages::{ImageTable, PageId};

/// One load group of a program's pictures: the ones whose `assets.toml`
/// setting `load_group` names it. The build names each in `load_groups`, its
/// name in capitals (`load_groups::FOREST`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LoadGroup(u16);

impl LoadGroup {
    /// The group at `index` of a build's `PictureLoads::groups`: what the
    /// build's `load_groups` names are made of.
    pub const fn from_index(index: u16) -> LoadGroup {
        LoadGroup(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// How a picture of `assets/` loads, for one whose `assets.toml` says
/// `loading = "lazy"` or names a `load_group`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureLoad {
    /// When a page that shows it before it is loaded gets its pixels:
    /// `Eager`, decoded in that frame; `Lazy`, on a thread, a frame or
    /// more late, as one every Image line marks `loading=lazy`.
    pub loading: gogo_ui::prop::Loading,
    /// The group it also loads with, when a page asks for the group.
    pub load_group: Option<LoadGroup>,
}

/// What a build's `assets.toml` files say of when pictures load (the
/// build's `PICTURE_LOADS`): `Built::loads`.
#[derive(Clone, Copy, Debug)]
pub struct PictureLoads {
    /// `res://` path and load of each picture that is lazy or in a
    /// group.
    pub pictures: &'static [(&'static str, PictureLoad)],
    /// Each group's name as `assets.toml` writes it, by `LoadGroup`.
    pub groups: &'static [&'static str],
}

impl PictureLoads {
    /// A build with no `assets.toml`: every picture loads at its first
    /// show.
    pub const NONE: PictureLoads = PictureLoads { pictures: &[], groups: &[] };
}

/// How much of a load group is on the GPU: `host.assets.group_progress`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupProgress {
    /// Pictures of the group ready to show.
    pub loaded: usize,
    /// Pictures of the group.
    pub total: usize,
}

impl GroupProgress {
    pub fn is_loaded(self) -> bool {
        self.loaded >= self.total
    }

    /// From 0 to 1, for a loading bar. A group of no picture is 1.
    pub fn fraction(self) -> f32 {
        if self.total == 0 { 1.0 } else { self.loaded as f32 / self.total as f32 }
    }
}

/// Where a load group is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupState {
    /// No page asked for it since the program started or since it was
    /// unloaded: its pictures load as their `loading` says at their first
    /// show, and are freed with the last page that shows them.
    NotAsked,
    /// Asked for, and a picture of it is not on the GPU yet.
    Loading,
    Loaded,
}

/// One group, with its pictures and the pages that wait to hear it is
/// loaded.
#[derive(Debug)]
struct Group {
    /// For the log, which GPU frames write.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    name: &'static str,
    members: Vec<ImageKey>,
    state: GroupState,
    waiting: Vec<PageId>,
}

/// The load groups of a program's pictures, and the group of each
/// picture: a column of `ImageTable`.
///
/// Empty in a program whose build has no group: nothing is allocated and
/// each call is one compare.
#[derive(Debug, Default)]
pub(crate) struct Groups {
    groups: Vec<Group>,
    /// By key index. Shorter than the table: the pictures past its end
    /// are in no group.
    group_of: Vec<Option<LoadGroup>>,
    /// Pages that asked for a group that is loaded now, with the group:
    /// each hears `Page::group_loaded` at the next frame.
    to_tell: Vec<(PageId, LoadGroup)>,
    /// A group was unloaded: the next GPU frame frees its pictures no
    /// live page shows.
    is_release_due: bool,
    /// A group was asked for: the next GPU frame sends its pictures to
    /// the decode thread.
    is_request_due: bool,
}

// Several of these are for GPU frames alone: with no cargo feature
// `gpu`, a group is loaded once asked.
#[cfg_attr(not(feature = "gpu"), allow(dead_code))]
impl Groups {
    /// The groups `loads` names, over the table's `keys`. Marks in
    /// `is_lazy`, by key index, each picture whose `loading` is `Lazy`.
    ///
    /// A path of `loads` that is no key of `keys` is left out: no page
    /// and no Rust name shows that picture.
    pub(crate) fn new(keys: &Images, loads: &PictureLoads, is_lazy: &mut [bool]) -> Groups {
        if loads.pictures.is_empty() {
            return Groups::default();
        }
        let mut groups: Groups = Groups { groups: loads.groups.iter().map(|name| Group { name, members: Vec::new(), state: GroupState::NotAsked, waiting: Vec::new() }).collect(), ..Groups::default() };
        for (path, load) in loads.pictures {
            let Some(key) = keys.get(path) else { continue };
            if load.loading == gogo_ui::prop::Loading::Lazy
                && let Some(lazy) = is_lazy.get_mut(key.index())
            {
                *lazy = true;
            }
            let Some(group) = load.load_group else { continue };
            let Some(of) = groups.groups.get_mut(group.index()) else { continue };
            of.members.push(key);
            if groups.group_of.len() <= key.index() {
                groups.group_of.resize(key.index() + 1, None);
            }
            groups.group_of[key.index()] = Some(group);
        }
        groups
    }

    pub(crate) fn group_of(&self, key: ImageKey) -> Option<LoadGroup> {
        self.group_of.get(key.index()).copied().flatten()
    }

    /// True for a picture of a group no page asked for: it is freed with
    /// the last page that shows it, and the log says when one shows.
    pub(crate) fn is_of_group_not_asked(&self, key: ImageKey) -> bool {
        self.group_of(key).is_some_and(|group| self.groups[group.index()].state == GroupState::NotAsked)
    }

    /// The name `assets.toml` gives `group`, for the log.
    pub(crate) fn name(&self, group: LoadGroup) -> &'static str {
        self.groups.get(group.index()).map_or("?", |of| of.name)
    }

    /// Takes whether a group was unloaded since the last call.
    pub(crate) fn take_release_due(&mut self) -> bool {
        std::mem::take(&mut self.is_release_due)
    }

    /// Takes whether a group was asked for since the last call.
    pub(crate) fn take_request_due(&mut self) -> bool {
        std::mem::take(&mut self.is_request_due)
    }

    /// Adds the pictures of each group that loads to `wanted`.
    pub(crate) fn loading_pictures(&self, wanted: &mut Vec<ImageKey>) {
        for group in self.groups.iter().filter(|group| group.state == GroupState::Loading) {
            wanted.extend_from_slice(&group.members);
        }
    }

    /// True while a group loads, or a page waits to hear one did.
    pub(crate) fn is_loading(&self) -> bool {
        !self.to_tell.is_empty() || self.groups.iter().any(|group| group.state == GroupState::Loading)
    }

    /// True while a picture of a loading group may be uploaded: whether
    /// `key` is of one.
    pub(crate) fn is_of_loading_group(&self, key: ImageKey) -> bool {
        self.group_of(key).is_some_and(|group| self.groups[group.index()].state == GroupState::Loading)
    }

    /// True when a page waits to hear a group is loaded: `take_to_tell`
    /// has some.
    pub(crate) fn has_to_tell(&self) -> bool {
        !self.to_tell.is_empty()
    }

    /// Takes the pages to tell, oldest first.
    pub(crate) fn take_to_tell(&mut self) -> Vec<(PageId, LoadGroup)> {
        std::mem::take(&mut self.to_tell)
    }

    /// Takes `fresh`, the groups of a new build of the program that runs. A
    /// group that was asked for still is, by its name, and loads what it has
    /// more of now. The pages that wait for it still hear it.
    #[cfg(feature = "live")]
    pub(crate) fn take_build(&mut self, fresh: Groups) {
        let before: Groups = std::mem::replace(self, fresh);
        let place_of = |group: &Group| -> Option<usize> { self.groups.iter().position(|is| is.name == group.name) };
        let places: Vec<Option<usize>> = before.groups.iter().map(place_of).collect();
        self.is_release_due = before.is_release_due;
        self.to_tell = before.to_tell.into_iter().filter_map(|(page, group)| Some((page, LoadGroup(places[group.index()]? as u16)))).collect();
        for (had, place) in before.groups.into_iter().zip(places) {
            if let Some(place) = place && had.state != GroupState::NotAsked {
                self.groups[place].state = GroupState::Loading;
                self.groups[place].waiting = had.waiting;
                self.is_request_due = true;
            }
        }
    }

    /// A renderer was made new: a loaded group loads again, its pictures
    /// being off the GPU. No page hears it.
    pub(crate) fn forget_uploads(&mut self) {
        for group in &mut self.groups {
            if group.state == GroupState::Loaded {
                group.state = GroupState::Loading;
                self.is_request_due = true;
            }
        }
    }
}

/// What pages asked of load groups since a frame last carried them out
/// (`ImageTable::carry_out_group_asks`).
///
/// Needed because a page asks while it may hold the pictures to read
/// (`Page::before_draw`): the table changes at the frame's start.
#[derive(Debug, Default)]
pub(crate) struct GroupAsks {
    to_take: Vec<GroupAsk>,
}

impl GroupAsks {
    pub(crate) fn is_empty(&self) -> bool {
        self.to_take.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GroupAsk {
    /// `Assets::load_group`, with the page that asked: `None` for
    /// program's state.
    Load(LoadGroup, Option<PageId>),
    Unload(LoadGroup),
}

impl ImageTable {
    /// Carries out what pages asked of load groups, in the order they
    /// asked.
    pub(crate) fn carry_out_group_asks(&mut self, asks: &mut GroupAsks) {
        for ask in asks.to_take.drain(..) {
            match ask {
                GroupAsk::Load(group, asker) => self.load_group(group, asker),
                GroupAsk::Unload(group) => self.unload_group(group),
            }
        }
    }

    /// Asks for `group`: its pictures are decoded on a thread and uploaded
    /// a few at a frame. `asker` hears `Page::group_loaded` once each one
    /// is ready, also when it is already: at the next frame.
    ///
    /// Gotcha: a group of another build is no group here, and nothing
    /// happens.
    pub(crate) fn load_group(&mut self, group: LoadGroup, asker: Option<PageId>) {
        let groups: &mut Groups = &mut self.groups;
        let Some(of) = groups.groups.get_mut(group.index()) else {
            debug_assert!(false, "load group {} is not of this program's build: it has {}", group.index(), groups.groups.len());
            return;
        };
        if let Some(asker) = asker
            && !of.waiting.contains(&asker)
        {
            of.waiting.push(asker);
        }
        if of.state == GroupState::NotAsked {
            of.state = GroupState::Loading;
            groups.is_request_due = true;
            #[cfg(feature = "gpu")]
            log::info!("TURBODOT_PICTURE load group {} asked for: {} pictures", of.name, of.members.len());
        }
        self.tell_loaded_groups();
    }

    /// Unloads `group`: each of its pictures no live page shows leaves the
    /// GPU at the next frame, the others with the last page that shows
    /// them. A page that waited for it to load hears nothing.
    pub(crate) fn unload_group(&mut self, group: LoadGroup) {
        let groups: &mut Groups = &mut self.groups;
        let Some(of) = groups.groups.get_mut(group.index()) else { return };
        if of.state == GroupState::NotAsked {
            return;
        }
        of.state = GroupState::NotAsked;
        of.waiting.clear();
        groups.is_release_due = true;
    }

    /// How much of `group` is ready to show.
    pub(crate) fn group_progress(&self, group: LoadGroup) -> GroupProgress {
        let Some(of) = self.groups.groups.get(group.index()) else { return GroupProgress { loaded: 0, total: 0 } };
        let loaded: usize = of.members.iter().filter(|key| self.is_ready(**key)).count();
        GroupProgress { loaded, total: of.members.len() }
    }

    /// Marks each loading group whose pictures are all ready as loaded,
    /// and queues the pages that wait for it (`Groups::take_to_tell`).
    /// Call it after a frame's uploads.
    pub(crate) fn tell_loaded_groups(&mut self) {
        for i in 0..self.groups.groups.len() {
            let of: &Group = &self.groups.groups[i];
            let is_loading: bool = of.state == GroupState::Loading;
            let is_heard: bool = of.state == GroupState::Loaded && !of.waiting.is_empty();
            if !(is_loading || is_heard) || !of.members.iter().all(|key| self.is_ready(*key)) {
                continue;
            }
            let of: &mut Group = &mut self.groups.groups[i];
            #[cfg(feature = "gpu")]
            if is_loading {
                log::info!("TURBODOT_PICTURE load group {} loaded: {} pictures", of.name, of.members.len());
            }
            of.state = GroupState::Loaded;
            let group: LoadGroup = LoadGroup(i as u16);
            for asker in of.waiting.drain(..) {
                self.groups.to_tell.push((asker, group));
            }
        }
    }
}

/// A program's load groups, as a page reaches them: `host.assets`.
///
/// Needed so a game loads a level's art ahead, behind a loading screen,
/// and frees it when the level ends: without groups, each picture is
/// decoded in the frame that first shows it, and a level full of them
/// holds its first frame.
pub struct Assets<'a> {
    pub(crate) images: &'a ImageTable,
    pub(crate) asks: &'a mut GroupAsks,
    /// The page whose function runs: it hears `Page::group_loaded`.
    /// `None` for program's state.
    pub(crate) asker: Option<PageId>,
}

impl Assets<'_> {
    /// Loads each picture of `group` on a thread, from the next frame,
    /// then onto the GPU a few at a frame. This page hears
    /// `Page::group_loaded` once each one is ready, also when it was
    /// already.
    pub fn load_group(&mut self, group: LoadGroup) {
        self.asks.to_take.push(GroupAsk::Load(group, self.asker));
    }

    /// Frees each picture of `group` no live page shows, at the next
    /// frame, and the others with the last page that shows them. A page
    /// that shows one later gets it as its `loading` says.
    pub fn unload_group(&mut self, group: LoadGroup) {
        self.asks.to_take.push(GroupAsk::Unload(group));
    }

    /// How many of `group`'s pictures are ready to show, of how many.
    pub fn group_progress(&self, group: LoadGroup) -> GroupProgress {
        self.images.group_progress(group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::PictureFile;

    use gogo_ui::prop::Loading;

    const LOADS: PictureLoads = PictureLoads {
        pictures: &[
            ("res://assets/sky.png", PictureLoad { loading: Loading::Lazy, load_group: None }),
            ("res://assets/forest/tree.png", PictureLoad { loading: Loading::Eager, load_group: Some(LoadGroup(0)) }),
            ("res://assets/forest/bush.png", PictureLoad { loading: Loading::Lazy, load_group: Some(LoadGroup(0)) }),
            ("res://assets/gone.png", PictureLoad { loading: Loading::Lazy, load_group: None }),
        ],
        groups: &["forest"],
    };

    fn table() -> (ImageTable, [ImageKey; 4]) {
        let names: [&str; 4] = ["res://assets/start.png", "res://assets/sky.png", "res://assets/forest/tree.png", "res://assets/forest/bush.png"];
        let keys: Images = Images::from_names(names);
        let at: [ImageKey; 4] = names.map(|name| keys.get(name).expect("the key"));
        let file: PictureFile = PictureFile::Built(b"bytes");
        let mut table: ImageTable = ImageTable::new(keys, vec![Some(file); 4], vec![false; 4], vec![None; 4]);
        table.set_loads(&LOADS);
        (table, at)
    }

    /// `assets.toml`'s `loading = "lazy"` makes a picture load late, in a
    /// group or not; a group's picture is in its group's list; asking for
    /// the group changes no picture's `loading`.
    #[test]
    fn a_picture_loads_as_its_assets_toml_says() {
        let (mut table, [eager, sky, tree, bush]) = table();
        assert_eq!([eager, sky, tree, bush].map(|key| table.is_lazy(key)), [false, true, false, true]);
        assert_eq!(table.groups.group_of(tree), Some(LoadGroup(0)));
        assert_eq!(table.groups.group_of(eager), None);
        assert!(table.groups.is_of_group_not_asked(tree));
        table.load_group(LoadGroup(0), None);
        assert_eq!([tree, bush].map(|key| table.is_lazy(key)), [false, true], "its own `loading`, asked for or not");
        assert!(!table.groups.is_of_group_not_asked(tree));
        let mut wanted: Vec<ImageKey> = Vec::new();
        table.groups.loading_pictures(&mut wanted);
        assert_eq!(wanted, [tree, bush]);
    }

    /// A page that asks hears the group loaded once each of its pictures
    /// is ready, and once only; a page that asks for a loaded group hears
    /// it too; an unloaded group's pictures load late again.
    #[test]
    fn a_page_hears_its_group_loaded_once_each_picture_is_ready() {
        let (mut table, [_, _, tree, bush]) = table();
        let forest: LoadGroup = LoadGroup(0);
        let (page, other): (PageId, PageId) = (PageId::from_index(3), PageId::from_index(4));
        table.load_group(forest, Some(page));
        assert!(table.groups.take_request_due(), "the decode thread is asked at the next GPU frame");
        assert_eq!(table.group_progress(forest), GroupProgress { loaded: 0, total: 2 });
        assert!(table.groups.is_loading());
        let _ = table.take_pending(tree);
        table.tell_loaded_groups();
        assert_eq!(table.group_progress(forest).fraction(), 0.5);
        assert!(table.groups.take_to_tell().is_empty(), "one of two");
        let _ = table.take_pending(bush);
        table.tell_loaded_groups();
        assert_eq!(table.groups.take_to_tell(), [(page, forest)]);
        table.tell_loaded_groups();
        assert!(table.groups.take_to_tell().is_empty() && !table.groups.is_loading(), "told once");

        table.load_group(forest, Some(other));
        assert_eq!(table.groups.take_to_tell(), [(other, forest)], "already loaded: told at the next frame");

        table.unload_group(forest);
        assert!(table.groups.take_release_due() && table.can_release(tree), "freed with the last page that shows it");
    }

    /// A build with no `assets.toml` has no group: nothing is allocated.
    #[test]
    fn a_build_with_no_group_allocates_nothing() {
        let groups: Groups = Groups::new(&Images::from_names(["res://assets/a.png"]), &PictureLoads::NONE, &mut [false]);
        assert_eq!((groups.groups.capacity(), groups.group_of.capacity()), (0, 0));
        assert!(!groups.is_loading());
    }
}
