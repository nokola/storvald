//! What a release says of itself, in two files beside its programs:
//! `latest.version.txt`, the newest numbers, and `latest.jsonl`, the signed
//! list. A release is a folder on the web; the files name each other by their
//! names alone, so any web server can hold it, and a release of GitHub's is
//! one.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::Release;

impl Release {
    /// Where its file `name` is.
    pub(super) fn file(&self, name: &str) -> String {
        format!("{}/{name}", self.address.trim_end_matches('/'))
    }
}

/// The newest numbers of a release, as `latest.version.txt` says them:
/// `program: 428`, and a line for each part it carries besides
/// (`ReleasePart`).
///
/// Needed so a look downloads next to nothing while nothing is newer, however
/// much the list holds. They are not signed: they only say whether the list is
/// worth a download, and nothing is taken but from the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Newest(BTreeMap<String, u64>);

impl Newest {
    /// Reads `text`. A line that is no name and number is passed over: a later
    /// release may say more.
    ///
    /// Returns that it has no number for the program: it is another page.
    pub(super) fn read(text: &[u8]) -> Result<Newest, String> {
        let numbers: BTreeMap<String, u64> = String::from_utf8_lossy(text).lines().filter_map(|line| line.split_once(':')).filter_map(|(name, number)| Some((name.trim().to_string(), number.trim().parse().ok()?))).collect();
        if numbers.contains_key(PROGRAM) { Ok(Newest(numbers)) } else { Err("latest.version.txt has no number for the program".to_string()) }
    }

    /// The number of the newest program.
    pub(super) fn build(&self) -> u64 {
        self.0[PROGRAM]
    }

    /// The newest version of the part `name`. `None`: the release has none.
    pub(super) fn part(&self, name: &str) -> Option<u64> {
        self.0.get(name).copied()
    }
}

/// What `latest.version.txt` calls the program.
const PROGRAM: &str = "program";

/// What `latest.jsonl` says: its first line, and the parts in the lines below
/// it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Published {
    pub version: String,
    pub build: u64,
    /// The zip of the program for each system (`this_system`), the program
    /// alone in it.
    pub programs: BTreeMap<String, PublishedFile>,
    /// What changed in it. `None`: a release that does not say.
    pub changes: Option<PublishedChanges>,
    /// What it carries besides the program, by name (`ReleasePart`).
    #[serde(skip)]
    pub parts: BTreeMap<String, serde_json::Value>,
}

/// The release's changelog, and the heading its version stands under.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PublishedChanges {
    pub section: String,
    #[serde(flatten)]
    pub file: PublishedFile,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PublishedFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

/// A line at the end of `latest.jsonl`: a signature, in hex, over every byte
/// above the first such line.
#[derive(Deserialize)]
struct SignatureLine {
    signature: String,
}

impl Published {
    /// Reads the list `latest.jsonl`, when one of the signatures at its end is
    /// the one of `public_key`'s key over all that stands above them.
    ///
    /// More than one signature stands there while the key changes: a program
    /// knows the old key or the new one.
    ///
    /// Returns what it says; or why it is not taken.
    pub fn read_signed(list: &[u8], public_key: &[u8; 32]) -> Result<Published, String> {
        use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
        // JSON has no line end inside a text, so this is the start of a line.
        const SIGNATURE: &[u8] = b"\n{\"signature\":";
        let signed: usize = 1 + list.windows(SIGNATURE.len()).position(|part| part == SIGNATURE).ok_or("latest.jsonl has no signature")?;
        let (said, signatures): (&[u8], &[u8]) = list.split_at(signed);
        let is_makers = |line: &[u8]| {
            let signature: Option<Vec<u8>> = serde_json::from_slice(line).ok().and_then(|line: SignatureLine| of_hex(&line.signature));
            signature.is_some_and(|signature| UnparsedPublicKey::new(&ED25519, public_key).verify(said, &signature).is_ok())
        };
        if !signatures.split(|&byte| byte == b'\n').any(is_makers) {
            return Err("latest.jsonl is signed with another key".to_string());
        }
        let wrong = |e: serde_json::Error| format!("latest.jsonl: {e}");
        let mut lines = said.split(|&byte| byte == b'\n').filter(|line| !line.is_empty());
        let mut published: Published = serde_json::from_slice(lines.next().unwrap_or_default()).map_err(wrong)?;
        for line in lines {
            published.parts.extend(serde_json::from_slice::<BTreeMap<String, serde_json::Value>>(line).map_err(wrong)?);
        }
        Ok(published)
    }
}

/// The bytes `text` writes in hex, two letters each. `None`: it does not.
fn of_hex(text: &str) -> Option<Vec<u8>> {
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(text.get(at..at + 2)?, 16).ok()).collect()
}

/// The SHA-256 of `bytes`, as hex.
fn sha256_of(bytes: &[u8]) -> String {
    aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect()
}

impl PublishedFile {
    /// Checks that `bytes` are this file: its size and its SHA-256.
    ///
    /// Returns why not.
    pub(super) fn check(&self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() as u64 != self.size {
            return Err(format!("{} came with {} bytes, not {}", self.name, bytes.len(), self.size));
        }
        if sha256_of(bytes) != self.sha256 {
            return Err(format!("{} is not the one the list names", self.name));
        }
        Ok(())
    }
}

/// What `changelog` says from the heading `## <section>` on: that version,
/// and the ones before it. `None`: it has no such heading.
pub(super) fn changes_from(changelog: &str, section: &str) -> Option<String> {
    let heading: String = format!("## {section}");
    let lines: Vec<&str> = changelog.lines().skip_while(|line| *line != heading).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// This system, as a release names its program: `windows-x64`, `linux-x64`,
/// `macos-arm64`.
pub fn this_system() -> String {
    let processor: &str = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{}-{processor}", std::env::consts::OS)
}

#[cfg(test)]
pub(super) mod tests {
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};

    use super::*;

    /// A maker's key, new for each test.
    pub(in crate::updates) struct Key(Ed25519KeyPair);

    impl Key {
        pub(in crate::updates) fn new() -> Key {
            Key(Ed25519KeyPair::generate().expect("a key"))
        }

        pub(in crate::updates) fn public(&self) -> [u8; 32] {
            self.0.public_key().as_ref().try_into().expect("32 bytes")
        }

        /// `said` with its signature under it.
        pub(in crate::updates) fn sign(&self, said: &str) -> Vec<u8> {
            let hex: String = self.0.sign(said.as_bytes()).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
            format!("{said}{{\"signature\":\"{hex}\"}}\n").into_bytes()
        }
    }

    /// `bytes` as the list names them, in a file called `name`.
    pub(in crate::updates) fn entry(name: &str, bytes: &[u8]) -> String {
        format!("{{\"name\":\"{name}\",\"size\":{},\"sha256\":\"{}\"}}", bytes.len(), sha256_of(bytes))
    }

    const SAID: &str = "{\"version\":\"0.6.0\",\"build\":7,\"commit\":\"ab\",\"programs\":{\"windows-x64\":{\"name\":\"moon-windows-x64.zip\",\"size\":9,\"sha256\":\"00\"}}}\n{\"later\":1}\n{\"levels\":{\"version\":3,\"names\":[\"short\"]}}\n";

    /// Red when a list signed with another key, with none, or changed after it
    /// was signed, is taken; when what stands below its signature is read; or
    /// when a line of a later release stops the ones below it.
    #[test]
    fn only_a_list_signed_with_the_makers_key_is_taken() {
        let (makers, anothers): (Key, Key) = (Key::new(), Key::new());
        let list: Vec<u8> = makers.sign(SAID);
        let read = |list: &[u8]| Published::read_signed(list, &makers.public());
        let published: Published = read(&list).expect("signed with the maker's key");
        assert_eq!((published.build, published.programs["windows-x64"].name.as_str(), published.changes.is_none()), (7, "moon-windows-x64.zip", true));
        assert_eq!(published.parts["levels"]["version"], 3, "below a line this program does not know");

        let changed = |from: &str, to: &str| String::from_utf8(list.clone()).unwrap().replacen(from, to, 1).into_bytes();
        assert!(read(&changed("\"build\":7", "\"build\":9")).is_err(), "a build's number changed");
        assert!(read(&changed("short", "Short")).is_err(), "a part changed");
        assert!(read(SAID.as_bytes()).is_err(), "no signature");
        assert!(read(&anothers.sign(SAID)).is_err(), "another key's");
        let both: Vec<u8> = [&anothers.sign(SAID)[..], &list[SAID.len()..]].concat();
        assert_eq!(read(&both).as_ref(), Ok(&published), "another key's and the maker's, while the key changes");
        assert_eq!(read(&[&list[..], b"{\"levels\":{\"version\":9}}\n"].concat()), Ok(published), "a line nobody signed");
    }

    /// Red when a number is read under another's name, or a page that is not
    /// the numbers is taken for them.
    #[test]
    fn the_newest_numbers_are_read_by_their_names() {
        let newest: Newest = Newest::read(b"later: 1.2\nlevels: 17\r\nprogram: 428").expect("the numbers");
        assert_eq!((newest.build(), newest.part("levels"), newest.part("later")), (428, Some(17), None));
        assert!(Newest::read(b"levels: 17\n").is_err());
        assert!(Newest::read(b"<html>not found</html>").is_err());
    }

    #[test]
    fn a_file_is_checked_by_its_size_and_its_sum() {
        let zip: &[u8] = b"a program";
        let file = |size: u64, sha256: &str| PublishedFile { name: "moon-windows-x64.zip".to_string(), size, sha256: sha256.to_string() };
        // `printf 'a program' | sha256sum`
        let sum: String = sha256_of(zip);
        assert_eq!(sum, "d69ea8cda2433733c1ce02de65da8f48e6a3dbba6bb18876a2062908e54ef7cb");
        assert!(file(9, &sum).check(zip).is_ok());
        assert!(file(10, &sum).check(zip).is_err());
        assert!(file(9, &"0".repeat(64)).check(zip).is_err());
    }

    /// Red when a person who presses "What changed" reads of a version that is
    /// not in the release, or of none.
    #[test]
    fn the_changes_start_at_the_releases_version() {
        let changelog: &str = "# Changelog\r\n\r\n## 0.7.0\r\n\r\n- Later.\r\n\r\n## 0.6.0\r\n\r\n- Now.\r\n\r\n## 0.5.0\r\n\r\n- Before.\r\n";
        assert_eq!(changes_from(changelog, "0.6.0").as_deref(), Some("## 0.6.0\n\n- Now.\n\n## 0.5.0\n\n- Before."));
        assert_eq!(changes_from(changelog, "0.6"), None);
    }

    #[test]
    fn a_releases_files_lie_in_its_folder() {
        let at = |address: &str| Release { address: address.to_string(), public_key: [0; 32], build: 1 }.file("latest.jsonl");
        assert_eq!(at("https://example.com/moon"), "https://example.com/moon/latest.jsonl");
        assert_eq!(at("https://example.com/moon/"), "https://example.com/moon/latest.jsonl");
    }
}
