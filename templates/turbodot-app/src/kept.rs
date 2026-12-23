//! What the program keeps between runs, in `kept.json`.

use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "kept.json";

/// `default`: a file of an older version, which lacks what is new, is read too.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// How often the button was pressed.
    pub presses: u32,
}

impl Kept {
    /// A first start, and a file that cannot be read, give the defaults.
    pub fn read(folder: &Path) -> Kept {
        std::fs::read(folder.join(FILE_NAME)).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    /// Whole or not at all: a power cut leaves the file of before.
    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        turbodot::write_whole(&folder.join(FILE_NAME), serde_json::to_vec_pretty(self)?)
    }
}
