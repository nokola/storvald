//! `cargo turbodot release`: the folder a program's new versions come from
//! (`turbodot::updates`), to upload to any web server. And `release-key`: the
//! key it is signed with.
//!
//! The folder has a zip for each system with the program alone in it,
//! `latest.version.txt` with the build's number, the signed list `latest.jsonl`
//! and the changelog. They name each other by their names alone, so the folder
//! can be anywhere.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

/// The variable that holds the key in place of `--key`: a server that makes
/// releases keeps it there.
const KEY_VARIABLE: &str = "TURBODOT_RELEASE_KEY";

/// The words around a key in its file, as `openssl` writes them.
const KEY_STARTS: &str = "-----BEGIN PRIVATE KEY-----";
const KEY_ENDS: &str = "-----END PRIVATE KEY-----";

/// How long the program may take to say that it starts.
const LONGEST_CHECK: Duration = Duration::from_secs(60);

/// What `cargo turbodot release` is asked for.
#[derive(Debug, PartialEq)]
pub struct ReleaseOptions {
    /// The key's file. `None`: the key is in `KEY_VARIABLE`.
    pub key: Option<PathBuf>,
    pub build: u64,
    pub out: PathBuf,
    /// The programs, each with its system: `windows-x64=moon-lander.exe`. One
    /// with none is for this system.
    pub programs: Vec<(Option<String>, PathBuf)>,
    pub package: Option<String>,
    pub manifest_path: Option<PathBuf>,
}

impl ReleaseOptions {
    /// Reads the words after `release`.
    ///
    /// Returns what is asked for, or a message naming what is wrong.
    pub fn parse<'a>(mut words: impl Iterator<Item = &'a String>) -> Result<ReleaseOptions, String> {
        let (mut key, mut build, mut out, mut package, mut manifest_path) = (None, None, None, None, None);
        let mut programs: Vec<(Option<String>, PathBuf)> = Vec::new();
        while let Some(word) = words.next() {
            let mut value = |name: &str| words.next().cloned().ok_or_else(|| format!("`{name}` needs a value"));
            match word.as_str() {
                "--key" => key = Some(PathBuf::from(value("--key")?)),
                "--build" => {
                    let text: String = value("--build")?;
                    build = Some(text.parse::<u64>().map_err(|_| format!("`--build {text}`: not a whole number"))?);
                }
                "--out" => out = Some(PathBuf::from(value("--out")?)),
                "-p" | "--package" => package = Some(value("--package")?),
                "--manifest-path" => manifest_path = Some(PathBuf::from(value("--manifest-path")?)),
                option if option.starts_with('-') => return Err(format!("unknown option `{option}`: `release` takes --key, --build, --out, -p and --manifest-path")),
                program => programs.push(match program.split_once('=') {
                    Some((system, file)) => (Some(system.to_string()), PathBuf::from(file)),
                    None => (None, PathBuf::from(program)),
                }),
            }
        }
        if programs.is_empty() {
            return Err("no program: `cargo turbodot release --build 12 --out dist target/release/<program>`".to_string());
        }
        Ok(ReleaseOptions { key, build: build.ok_or("no number: `--build 12`, one more than the last release's")?, out: out.ok_or("no folder: `--out dist`")?, programs, package, manifest_path })
    }
}

/// Makes a key in the file `file`, which must not be there.
///
/// Returns its public half, as a program writes it.
pub fn make_key(file: &Path) -> Result<String, String> {
    let key: Ed25519KeyPair = Ed25519KeyPair::generate().map_err(|_| "no key could be made")?;
    let bytes = key.to_pkcs8v1().map_err(|_| "the key could not be written")?;
    let mut new = std::fs::OpenOptions::new();
    new.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        new.mode(0o600);
    }
    new.open(file).and_then(|mut file| writeln!(file, "{KEY_STARTS}\n{}\n{KEY_ENDS}", BASE64.encode(bytes.as_ref()))).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(public_half(&key))
}

/// The public half of `key`, as a program writes it: `[0x3d, 0x40, …]`.
fn public_half(key: &Ed25519KeyPair) -> String {
    let bytes: Vec<String> = key.public_key().as_ref().iter().map(|byte| format!("{byte:#04x}")).collect();
    format!("[{}]", bytes.join(", "))
}

/// Reads a key as `make_key` and `openssl genpkey -algorithm ed25519` write it.
fn read_key(text: &str) -> Result<Ed25519KeyPair, String> {
    let inner: String = text.trim().strip_prefix(KEY_STARTS).and_then(|text| text.strip_suffix(KEY_ENDS)).ok_or("the key is no private key in PEM")?.split_whitespace().collect();
    let bytes: Vec<u8> = BASE64.decode(inner).map_err(|e| format!("the key cannot be read: {e}"))?;
    Ed25519KeyPair::from_pkcs8_maybe_unchecked(&bytes).map_err(|_| "the key is no ed25519 key".to_string())
}

/// What the release says of the program.
struct Program {
    /// What its file is called, with no ending.
    name: String,
    version: String,
    /// Where its changelog is looked for: its package's folder, then the
    /// workspace's.
    folders: Vec<PathBuf>,
}

impl Program {
    /// Finds it in what `cargo metadata` printed: of `package` when given, else
    /// the one of the workspace that builds a program called `stem`, else the
    /// only one that builds a program.
    fn find(metadata: &Value, package: Option<&str>, stem: &str) -> Result<Program, String> {
        let programs_of = |package: &Value| -> Vec<String> { package["targets"].as_array().into_iter().flatten().filter(|target| target["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin"))).filter_map(|target| target["name"].as_str().map(str::to_string)).collect() };
        let all: Vec<(&Value, Vec<String>)> = metadata["packages"].as_array().into_iter().flatten().map(|package| (package, programs_of(package))).filter(|(_, programs)| !programs.is_empty()).collect();
        let chosen = match package {
            Some(name) => all.iter().find(|(package, _)| package["name"] == name).ok_or_else(|| format!("no package `{name}` here builds a program"))?,
            None => all.iter().find(|(_, programs)| programs.iter().any(|program| program == stem)).or(if all.len() == 1 { all.first() } else { None }).ok_or("which package is it? `-p <name>`")?,
        };
        let (package, programs) = chosen;
        let manifest: PathBuf = PathBuf::from(package["manifest_path"].as_str().unwrap_or_default());
        let folders: Vec<PathBuf> = manifest.parent().map(Path::to_path_buf).into_iter().chain(metadata["workspace_root"].as_str().map(PathBuf::from)).collect();
        Ok(Program { name: programs.iter().find(|program| *program == stem).unwrap_or(&programs[0]).clone(), version: package["version"].as_str().unwrap_or_default().to_string(), folders })
    }

    /// Its `CHANGELOG.md`, which must say something under `## <version>`.
    /// `None`: it has none.
    fn changelog(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(file) = self.folders.iter().map(|folder| folder.join("CHANGELOG.md")).find(|file| file.is_file()) else { return Ok(None) };
        let text: String = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let heading: String = format!("## {}", self.version);
        let mut under = text.lines().skip_while(|line| *line != heading).skip(1).take_while(|line| !line.starts_with("## "));
        if !under.any(|line| !line.trim().is_empty()) {
            return Err(format!("{} says nothing under \"{heading}\", the version in Cargo.toml", file.display()));
        }
        Ok(Some(text.into_bytes()))
    }
}

/// This system, as a release names its program (`turbodot::updates`).
fn this_system() -> String {
    let processor: &str = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    format!("{}-{processor}", std::env::consts::OS)
}

/// Makes the folder `options.out` of what `metadata` (`cargo metadata`) and the
/// options say.
///
/// Returns the files in it.
pub fn make(options: &ReleaseOptions, metadata: &Value) -> Result<Vec<PathBuf>, String> {
    let key: String = match &options.key {
        Some(file) => std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?,
        None => std::env::var(KEY_VARIABLE).map_err(|_| format!("no key: `--key <file>`, or its text in {KEY_VARIABLE}. `cargo turbodot release-key <file>` makes one"))?,
    };
    let key: Ed25519KeyPair = read_key(&key)?;
    let stem: String = options.programs[0].1.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let program: Program = Program::find(metadata, options.package.as_deref(), &stem)?;
    let changelog: Option<Vec<u8>> = program.changelog()?;

    let mut programs: serde_json::Map<String, Value> = serde_json::Map::new();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (system, file) in &options.programs {
        // As cargo is told it, on every system.
        let file: PathBuf = if !file.is_file() && file.extension().is_none() { file.with_extension("exe") } else { file.clone() };
        let bytes: Vec<u8> = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let system: String = system.clone().unwrap_or_else(this_system);
        if system == this_system() {
            check_starts(&file).map_err(|why| format!("{}: {why}", file.display()))?;
        }
        let name: String = if system.starts_with("windows") { format!("{}.exe", program.name) } else { program.name.clone() };
        let zip: Vec<u8> = zip_of(&name, &bytes)?;
        let zip_name: String = format!("{}-{system}.zip", program.name);
        if programs.insert(system.clone(), entry(&zip_name, &zip)).is_some() {
            return Err(format!("two programs for {system}"));
        }
        files.push((zip_name, zip));
    }
    let mut list: Value = json!({ "version": program.version, "build": options.build, "programs": programs });
    if let Some(changelog) = changelog {
        let mut changes: Value = entry("CHANGELOG.md", &changelog);
        changes["section"] = json!(program.version);
        list["changes"] = changes;
        files.push(("CHANGELOG.md".to_string(), changelog));
    }
    let said: String = format!("{list}\n");
    let signature: String = key.sign(said.as_bytes()).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    files.push(("latest.jsonl".to_string(), format!("{said}{{\"signature\":\"{signature}\"}}\n").into_bytes()));
    // Last, here and in what the person reads: a program that finds the number
    // finds the rest.
    files.push(("latest.version.txt".to_string(), format!("program: {}\n", options.build).into_bytes()));

    std::fs::create_dir_all(&options.out).map_err(|e| format!("{}: {e}", options.out.display()))?;
    files.into_iter().map(|(name, bytes)| {
        let file: PathBuf = options.out.join(name);
        std::fs::write(&file, bytes).map(|()| file.clone()).map_err(|e| format!("{}: {e}", file.display()))
    }).collect()
}

/// What the list says of the file `name`.
fn entry(name: &str, bytes: &[u8]) -> Value {
    let sum: String = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    json!({ "name": name, "size": bytes.len(), "sha256": sum })
}

/// Starts `program` as every program out there does before it takes it
/// (`turbodot::updates::SELF_CHECK`).
///
/// Needed here, for its maker: nobody would take it, and nobody would say so.
fn check_starts(program: &Path) -> Result<(), String> {
    const NO_ANSWER: &str = "it does not answer `self-check`: is it built with TurboDot's feature `updates`, and does it hand that word on to `turbodot::start`?";
    let program: PathBuf = std::path::absolute(program).map_err(|e| e.to_string())?;
    let mut child: Child = Command::new(program).arg("self-check").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let began: Instant = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if began.elapsed() > LONGEST_CHECK {
            let _ = child.kill();
            return Err(NO_ANSWER.to_string());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if output.status.success() && String::from_utf8_lossy(&output.stdout).trim_end().ends_with(" starts") {
        return Ok(());
    }
    let trouble: String = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(if trouble.is_empty() { NO_ANSWER.to_string() } else { format!("it does not start: {trouble}") })
}

/// A zip with the file `name` alone in it, which has `bytes` and may be run:
/// deflated, and marked as made on Unix, so `unzip` and macOS read that right.
fn zip_of(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let too_large = || format!("{name} is too large for a zip");
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    let mut packer = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    let packed: Vec<u8> = packer.write_all(bytes).and_then(|()| packer.finish()).map_err(|e| format!("{name}: {e}"))?;
    let (size, packed_size): (u32, u32) = (u32::try_from(bytes.len()).map_err(|_| too_large())?, u32::try_from(packed.len()).map_err(|_| too_large())?);
    let name_size: u16 = u16::try_from(name.len()).map_err(|_| too_large())?;
    // Version 2.0, no flags, deflated, no time (January 1, 1980).
    let facts: Vec<u8> = [&20u16.to_le_bytes()[..], &0u16.to_le_bytes(), &8u16.to_le_bytes(), &0u16.to_le_bytes(), &0x21u16.to_le_bytes(), &crc.sum().to_le_bytes(), &packed_size.to_le_bytes(), &size.to_le_bytes(), &name_size.to_le_bytes(), &0u16.to_le_bytes()].concat();
    let local: Vec<u8> = [b"PK\x03\x04", &facts[..], name.as_bytes(), &packed].concat();
    let may_run: u32 = 0o100755 << 16;
    let listed: Vec<u8> = [b"PK\x01\x02", &[20, 3][..], &facts, &[0; 6], &may_run.to_le_bytes(), &0u32.to_le_bytes(), name.as_bytes()].concat();
    let starts: u32 = u32::try_from(local.len()).map_err(|_| too_large())?;
    let end: Vec<u8> = [b"PK\x05\x06", &[0; 4][..], &1u16.to_le_bytes(), &1u16.to_le_bytes(), &(listed.len() as u32).to_le_bytes(), &starts.to_le_bytes(), &[0; 2]].concat();
    Ok([local, listed, end].concat())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use turbodot::updates::{ProgramFile, Published, UpdateCheck};
    use turbodot::{NewVersion, Release, Waker};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_release_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A workspace with one program, as `cargo metadata` says it.
    fn metadata(folder: &Path) -> Value {
        json!({ "workspace_root": folder, "packages": [
            { "name": "moon-art", "version": "9.0.0", "manifest_path": folder.join("art/Cargo.toml"), "targets": [{ "kind": ["lib"], "name": "moon_art" }] },
            { "name": "moon-lander", "version": "0.7.0", "manifest_path": folder.join("game/Cargo.toml"), "targets": [{ "kind": ["lib"], "name": "moon_lander" }, { "kind": ["bin"], "name": "moon-lander" }] },
        ] })
    }

    fn public_of(printed: &str) -> [u8; 32] {
        let bytes: Vec<u8> = printed.trim_matches(['[', ']']).split(", ").map(|byte| u8::from_str_radix(byte.trim_start_matches("0x"), 16).expect("a byte")).collect();
        bytes.try_into().expect("32 bytes")
    }

    /// Red when a program out there does not take what the tool makes: it is
    /// read here by the code that reads it there, from a web server on this PC.
    #[test]
    fn a_program_takes_the_release_that_is_made() {
        /// What waits beside the program: its bytes.
        #[derive(Default)]
        struct Waits(Mutex<Vec<u8>>);
        impl ProgramFile for Waits {
            fn prepare(&self, program: &Path) -> Result<(), String> {
                *self.0.lock().unwrap() = std::fs::read(program).map_err(|e| e.to_string())?;
                Ok(())
            }
            fn swap_in(&self) -> Result<(), String> {
                Ok(())
            }
            fn has_version_before(&self) -> bool {
                false
            }
            fn go_back(&self) -> Result<(), String> {
                Ok(())
            }
        }
        let folder: PathBuf = folder("made");
        let key_file: PathBuf = folder.join("key.pem");
        let public_key: [u8; 32] = public_of(&make_key(&key_file).expect("a key"));
        assert!(make_key(&key_file).is_err(), "a key is never written over");
        std::fs::write(folder.join("CHANGELOG.md"), "# Changelog\n\n## 0.7.0\n\n- A moon.\n").unwrap();
        // Programs of other systems are not started. This one's stands under
        // the name of its own.
        let bytes: Vec<u8> = (0..200_000u32).map(|at| (at / 7) as u8).collect();
        std::fs::write(folder.join("moon-lander-mac"), &bytes).unwrap();
        let other: &str = if this_system() == "macos-arm64" { "linux-x64" } else { "macos-arm64" };
        let options = ReleaseOptions { key: Some(key_file), build: 12, out: folder.join("dist"), programs: vec![(Some(other.to_string()), folder.join("moon-lander-mac"))], package: None, manifest_path: None };
        let files: Vec<PathBuf> = make(&options, &metadata(&folder)).expect("a release");
        let names: Vec<String> = files.iter().map(|file| file.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, [format!("moon-lander-{other}.zip"), "CHANGELOG.md".to_string(), "latest.jsonl".to_string(), "latest.version.txt".to_string()]);

        let list: Vec<u8> = std::fs::read(folder.join("dist/latest.jsonl")).unwrap();
        let published: Published = Published::read_signed(&list, &public_key).expect("signed with the key");
        assert_eq!((published.version.as_str(), published.build, published.programs[other].name.as_str()), ("0.7.0", 12, names[0].as_str()));

        // The same list for this system, signed again: a program finds it.
        let key: Ed25519KeyPair = read_key(&std::fs::read_to_string(folder.join("key.pem")).unwrap()).expect("the key");
        let said: String = String::from_utf8(list).unwrap().lines().next().unwrap().replace(&format!("\"{other}\":"), &format!("\"{}\":", this_system())) + "\n";
        let signature: String = key.sign(said.as_bytes()).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        std::fs::write(folder.join("dist/latest.jsonl"), format!("{said}{{\"signature\":\"{signature}\"}}\n")).unwrap();
        let waits: Arc<Waits> = Arc::default();
        let release = Release { address: serve(folder.join("dist")), public_key, build: 11 };
        let check: Arc<UpdateCheck> = UpdateCheck::start(release, &folder, Vec::new(), waits.clone(), true, Waker::for_test(|| {}));
        let began: Instant = Instant::now();
        while check.ready().is_none() {
            assert!(began.elapsed() < Duration::from_secs(20), "it never waits");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(check.ready(), Some(NewVersion { version: "0.7.0".to_string(), build: 12, changes: Some("## 0.7.0\n\n- A moon.".to_string()) }));
        assert!(*waits.0.lock().unwrap() == bytes, "the program's own bytes");
        assert_eq!(this_system(), turbodot::updates::this_system());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Serves the files of `folder` on this PC.
    fn serve(folder: PathBuf) -> String {
        use std::io::{BufRead, BufReader};
        let listener: std::net::TcpListener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
        let address: String = format!("http://127.0.0.1:{}", listener.local_addr().expect("its address").port());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().filter_map(Result::ok) {
                let mut lines = BufReader::new(stream.try_clone().expect("a stream")).lines().map_while(Result::ok);
                let request: String = lines.next().unwrap_or_default();
                lines.take_while(|line| !line.is_empty()).for_each(drop);
                let name: &str = request.split(' ').nth(1).unwrap_or_default().trim_start_matches('/');
                let file: Vec<u8> = std::fs::read(folder.join(name)).expect("a file of the release");
                let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", file.len()).and_then(|()| stream.write_all(&file));
            }
        });
        address
    }

    /// Red when a mistake makes a release that no program takes, or one whose
    /// "What changed" is empty.
    #[test]
    fn a_mistake_makes_no_release() {
        let folder: PathBuf = folder("mistakes");
        make_key(&folder.join("key.pem")).expect("a key");
        let other: String = if this_system() == "macos-arm64" { "linux-x64".to_string() } else { "macos-arm64".to_string() };
        std::fs::write(folder.join("moon-lander"), "a program").unwrap();
        let made = |system: Option<String>, key: &str, package: Option<&str>| make(&ReleaseOptions { key: Some(folder.join(key)), build: 1, out: folder.join("dist"), programs: vec![(system, folder.join("moon-lander"))], package: package.map(str::to_string), manifest_path: None }, &metadata(&folder));
        assert!(made(Some(other.clone()), "key.pem", None).is_ok(), "no changelog: no \"What changed\"");
        std::fs::write(folder.join("CHANGELOG.md"), "## 0.6.0\n\n- The first.\n").unwrap();
        let why = |made: Result<Vec<PathBuf>, String>| made.expect_err("a mistake");
        assert!(why(made(Some(other.clone()), "key.pem", None)).contains("## 0.7.0"));
        std::fs::write(folder.join("CHANGELOG.md"), "## 0.7.0\n\n- A moon.\n").unwrap();
        assert!(why(made(Some(other.clone()), "none.pem", None)).contains("none.pem"));
        assert!(why(made(Some(other.clone()), "CHANGELOG.md", None)).contains("no private key"));
        assert!(why(made(Some(other), "key.pem", Some("moon-art"))).contains("moon-art"));
        // No program at all: it cannot say that it starts.
        assert!(made(None, "key.pem", None).is_err());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_program_is_named_with_its_system_or_without() {
        let parse = |line: &str| ReleaseOptions::parse(line.split(' ').map(str::to_string).collect::<Vec<_>>().iter());
        let options: ReleaseOptions = parse("--key k.pem --build 12 --out dist target/release/moon linux-x64=moon-linux").expect("all is there");
        assert_eq!((options.build, options.programs), (12, vec![(None, PathBuf::from("target/release/moon")), (Some("linux-x64".to_string()), PathBuf::from("moon-linux"))]));
        for wrong in ["--build 12 --out dist", "--out dist moon", "--build 12 moon", "--build twelve --out dist moon", "--bild 12 moon"] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }
}
