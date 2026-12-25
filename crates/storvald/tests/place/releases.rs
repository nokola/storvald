//! Releases on the test's own PC, served as GitHub serves them.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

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
