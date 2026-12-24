//! Downloads the files of a release, and hands out none that the release's
//! maker did not sign.

use std::time::Duration;

use super::release::{Published, PublishedFile};
use super::unzip::only_file;
use crate::Release;

/// The largest list and program a download takes: more is a mistake.
const LONGEST_LIST: u64 = 4 * 1024 * 1024;
const LONGEST_PROGRAM: u64 = 512 * 1024 * 1024;

/// How long a web server may take to be found, and then to begin its answer,
/// while a person waits for it.
const ANSWERS_WITHIN: Duration = Duration::from_secs(30);

/// Downloads `url` with `client`, `limit` bytes at most.
///
/// Needed with one client for a whole look, so its downloads share
/// connections: `ureq::get` makes a client of its own for each.
///
/// Returns its bytes; or why not, with no network too.
pub(super) fn download(client: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut answer = client.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    answer.body_mut().with_config().limit(limit).read_to_vec().map_err(|e| format!("{url}: {e}"))
}

impl Release {
    /// Where its file `name` is.
    pub(super) fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.address.trim_end_matches('/'))
    }

    /// Downloads the release's list, and checks that its maker signed it.
    ///
    /// Needed by a program that gets something of its release at the moment the
    /// person wants it, with no look for updates (`UpdateCheck`) before.
    ///
    /// Returns what the release holds; or why that is not known, with no
    /// network too.
    ///
    /// WARNING: waits for the network: call it on a thread.
    pub fn download_list(&self) -> Result<Published, String> {
        self.list(&client())
    }

    /// Downloads the zip `file` of the release, one that its list names, checks
    /// its size and its SHA-256, and takes the one file in it out.
    ///
    /// Returns that file's bytes; or why it did not come.
    ///
    /// WARNING: waits for the network: call it on a thread.
    pub fn download_program(&self, file: &PublishedFile) -> Result<Vec<u8>, String> {
        self.program(&client(), file)
    }

    pub(super) fn list(&self, client: &ureq::Agent) -> Result<Published, String> {
        Published::read_signed(&download(client, &self.file("latest.jsonl"), LONGEST_LIST)?, &self.public_key)
    }

    pub(super) fn program(&self, client: &ureq::Agent, file: &PublishedFile) -> Result<Vec<u8>, String> {
        let zip: Vec<u8> = download(client, &self.file(&file.name), LONGEST_PROGRAM)?;
        file.check(&zip)?;
        only_file(&zip, LONGEST_PROGRAM)
    }
}

fn client() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(ANSWERS_WITHIN)).timeout_recv_response(Some(ANSWERS_WITHIN)).build().into()
}
