//! Releases on the test's own PC, served as GitHub serves them.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use storvald::update::Releases;
use turbodot::updates::this_system;

/// Serves files on this PC: `file_of` gives the one at a path
/// (`/nokola/storvald/releases/download/stable/latest.jsonl`).
///
/// Returns the server's address.
pub fn serve(file_of: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static) -> String {
    let listener: TcpListener = TcpListener::bind(("127.0.0.1", 0)).expect("a place to listen");
    let address: String = format!("http://127.0.0.1:{}", listener.local_addr().expect("its address").port());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().filter_map(Result::ok) {
            let mut lines = BufReader::new(stream.try_clone().expect("a stream")).lines().map_while(Result::ok);
            let request: String = lines.next().unwrap_or_default();
            lines.take_while(|line| !line.is_empty()).for_each(drop);
            let file: Option<Vec<u8>> = file_of(request.split(' ').nth(1).unwrap_or_default());
            let status: &str = if file.is_some() { "200 OK" } else { "404 Not Found" };
            let file: Vec<u8> = file.unwrap_or_default();
            // An error: who asked is gone.
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", file.len()).and_then(|()| stream.write_all(&file));
        }
    });
    address
}

/// Releases with a Rinko, all the same whatever they are called.
pub struct RinkoReleases {
    key: Ed25519KeyPair,
    now: Arc<Mutex<Served>>,
}

#[derive(Default)]
struct Served {
    list: Vec<u8>,
    newest: Vec<u8>,
    zip: Vec<u8>,
    is_zip_held: bool,
    /// The paths asked for, from the release's name on.
    asked: Vec<String>,
}

impl RinkoReleases {
    /// Serves them. Returns them, and where Storvald finds them.
    pub fn start() -> (RinkoReleases, Releases) {
        let key: Ed25519KeyPair = Ed25519KeyPair::generate().expect("a key");
        let now: Arc<Mutex<Served>> = Arc::default();
        let of_server: Arc<Mutex<Served>> = now.clone();
        let address: String = serve(move |path| {
            let (_, asked): (&str, &str) = path.split_once("/releases/download/")?;
            of_server.lock().unwrap().asked.push(asked.to_string());
            let is_zip: bool = asked.ends_with(".zip");
            while is_zip && of_server.lock().unwrap().is_zip_held {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let now = of_server.lock().unwrap();
            let file: &Vec<u8> = match asked.split_once('/')?.1 {
                "latest.version.txt" => &now.newest,
                "latest.jsonl" => &now.list,
                _ => &now.zip,
            };
            (!file.is_empty()).then(|| file.clone())
        });
        let public_key: [u8; 32] = key.public_key().as_ref().try_into().expect("32 bytes");
        (RinkoReleases { key, now }, Releases { repository: format!("{address}/nokola/storvald"), public_key })
    }

    /// Publishes `program` as version `version` of Rinko, as
    /// `scripts/publish-rinko.sh` does.
    pub fn publish(&self, version: u64, program: &[u8]) {
        let zip: Vec<u8> = zipped(program);
        let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let entry = serde_json::json!({ "name": format!("rinko-{version}-{}.zip", this_system()), "size": zip.len(), "sha256": hex(digest(&SHA256, &zip).as_ref()) });
        // The Storvald in it is newer than any a person built.
        let programs = serde_json::json!({ "version": "0.7.0", "build": 7, "commit": "ab", "programs": { this_system(): entry } });
        let said: String = format!("{programs}\n{}\n", serde_json::json!({ "rinko": { "version": version, "programs": { this_system(): entry } } }));
        let signature: String = hex(self.key.sign(said.as_bytes()).as_ref());
        let mut now = self.now.lock().unwrap();
        now.list = format!("{said}{{\"signature\":\"{signature}\"}}\n").into_bytes();
        now.newest = format!("program: 7\nrinko: {version}\n").into_bytes();
        now.zip = zip;
    }

    /// Has a download of the zip wait until it is let go.
    pub fn hold_zip(&self, is_held: bool) {
        self.now.lock().unwrap().is_zip_held = is_held;
    }

    /// Changes one byte of the zip that is served.
    pub fn change_zip(&self) {
        *self.now.lock().unwrap().zip.last_mut().expect("a zip") ^= 1;
    }

    /// The files asked for since the last call: `stable/latest.jsonl`.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.now.lock().unwrap().asked)
    }
}

/// A zip with `file` alone in it, of which it says no more than an update
/// reads (`turbodot::updates`).
fn zipped(file: &[u8]) -> Vec<u8> {
    let mut packed = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    let packed: Vec<u8> = packed.write_all(file).and_then(|()| packed.finish()).expect("memory");
    let size = |bytes: &[u8]| u32::try_from(bytes.len()).expect("a small file").to_le_bytes();
    const DEFLATED: [u8; 2] = [8, 0];
    const NAME: &[u8] = b"rinko";
    let name_length: [u8; 2] = [NAME.len() as u8, 0];
    // Version, flags, packing, time and date, sum, sizes, lengths of the names.
    let about: Vec<u8> = [&[20, 0, 0, 0][..], &DEFLATED, &[0; 8], &size(&packed), &size(file), &name_length, &[0; 2]].concat();
    let local: Vec<u8> = [b"PK\x03\x04", &about[..], NAME, &packed].concat();
    let entry: Vec<u8> = [b"PK\x01\x02\x14\0", &about[..], &[0; 14], NAME].concat();
    let end: Vec<u8> = [b"PK\x05\x06", &[0; 4][..], &[1, 0, 1, 0], &size(&entry), &size(&local), &[0; 2]].concat();
    [local, entry, end].concat()
}
