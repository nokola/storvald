//! The models Claude Code offers, as it said last, and what the person picked
//! for one session.
//!
//! Needed because a chat at rest runs no `claude`: its list of models opens at
//! once, and its line says how full its memory was, from what is kept here
//! (docs/todo-claude.md/CL71).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::agent::Model;
use crate::settings::write_whole;

/// The file of the models, in Storvald's data folder.
const FILE_NAME: &str = "claude-models.json";

/// The file of a session's pick, in its folder.
const PICKED_FILE_NAME: &str = "model.json";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Known {
    models: Vec<Model>,
    /// How many tokens a chat's memory holds, by the model's own name
    /// (`Model::model`).
    rooms: BTreeMap<String, u64>,
}

/// What every chat knows of the models. One for the program: a chat that runs
/// tells it, the others read it.
#[derive(Debug)]
pub struct KnownModels {
    /// `None`: kept nowhere, as in a test.
    file: Option<PathBuf>,
    /// `None` until something asks: a start of Storvald does not read it.
    known: Mutex<Option<Known>>,
}

impl KnownModels {
    pub fn new(data_folder: Option<&Path>) -> KnownModels {
        KnownModels { file: data_folder.map(|folder| folder.join(FILE_NAME)), known: Mutex::default() }
    }

    fn known(&self) -> MutexGuard<'_, Option<Known>> {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.is_none() {
            *known = Some(self.file.as_deref().map(read).unwrap_or_default());
        }
        known
    }

    /// Changes what is known, and writes it when it is news.
    fn change(&self, change: impl FnOnce(&mut Known)) {
        let mut known = self.known();
        let Some(known) = known.as_mut() else { return };
        let before: Known = known.clone();
        change(known);
        if *known != before
            && let Some(file) = &self.file
        {
            // Claude Code says it again at its next start.
            let _ = write_whole(file, known);
        }
    }

    /// Takes the models Claude Code offers now.
    pub fn take(&self, models: Vec<Model>) {
        self.change(|known| known.models = models);
    }

    /// Takes how many tokens the memory of a chat with `model` holds.
    pub fn take_room(&self, model: &str, room: u64) {
        self.change(|known| _ = known.rooms.insert(model.to_string(), room));
    }

    /// The models it offered last; none while no chat ran on this PC yet.
    pub fn all(&self) -> Vec<Model> {
        self.known().as_ref().map(|known| known.models.clone()).unwrap_or_default()
    }

    /// The one that is asked for by `id`.
    pub fn by_id(&self, id: &str) -> Option<Model> {
        self.known().as_ref()?.models.iter().find(|model| model.id == id).cloned()
    }

    /// How many tokens the memory of a chat with `model` holds.
    pub fn room_of(&self, model: &str) -> Option<u64> {
        self.known().as_ref()?.rooms.get(model).copied()
    }
}

/// What `file` holds; nothing of one that is not there or cannot be read.
fn read<T: Default + for<'de> Deserialize<'de>>(file: &Path) -> T {
    std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// What the person picked for the answers in one session, in the session's
/// folder. Each start of its `claude` gets it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Picked {
    /// The model's id (`Model::id`). `None`: Claude Code's own choice.
    pub model: Option<String>,
    /// How hard it thinks (`Model::efforts`).
    pub effort: Option<String>,
}

impl Picked {
    /// The pick of the session whose folder is `session`.
    pub fn read(session: &Path) -> Picked {
        read(&session.join(PICKED_FILE_NAME))
    }

    /// Returns why it could not be written, in the OS's words.
    pub fn write(&self, session: &Path) -> Result<(), String> {
        write_whole(&session.join(PICKED_FILE_NAME), self)
    }

    /// The words that tell `claude`.
    pub fn args(self) -> Vec<String> {
        [("--model", self.model), ("--effort", self.effort)].into_iter().filter_map(|(word, picked)| Some([word.to_string(), picked?])).flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a chat at rest forgets the models at the next start of
    /// Storvald, or a file somebody broke stops one.
    #[test]
    fn what_claude_offered_is_there_at_the_next_start() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_models_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let opus = Model { id: "opus".to_string(), model: "claude-opus-5-6".to_string(), efforts: vec!["low".to_string(), "high".to_string()], is_older: false };
        let known = KnownModels::new(Some(&folder));
        assert_eq!((known.all(), known.room_of("claude-opus-5-6")), (Vec::new(), None));
        known.take(vec![opus.clone()]);
        known.take_room("claude-opus-5-6", 600_000);
        let again = KnownModels::new(Some(&folder));
        assert_eq!((again.by_id("opus"), again.by_id("haiku"), again.room_of("claude-opus-5-6")), (Some(opus), None, Some(600_000)));
        std::fs::write(folder.join(FILE_NAME), "{ torn").expect("written");
        assert_eq!(KnownModels::new(Some(&folder)).all(), Vec::new());

        assert_eq!(Picked::read(&folder).args(), [""; 0]);
        let picked = Picked { model: Some("haiku".to_string()), effort: None };
        picked.write(&folder).expect("written");
        assert_eq!(Picked::read(&folder).args(), ["--model", "haiku"]);
        assert_eq!(Picked { effort: Some("max".to_string()), ..picked }.args(), ["--model", "haiku", "--effort", "max"]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
