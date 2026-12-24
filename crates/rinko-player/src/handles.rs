//! What the programs that this one starts must not get.
//!
//! Needed on Windows, where a started program gets a copy of many of the
//! handles this one has. A connection or a pipe ends for its other side when
//! the last program that has it is gone: with a server started in between,
//! minutes after this program.

use std::io;
use std::net::TcpStream;

/// Another handle to `connection`, for another thread.
///
/// Needed in place of `TcpStream::try_clone`, whose handle a started program
/// gets too.
pub fn second_handle(connection: &TcpStream) -> io::Result<TcpStream> {
    let second: TcpStream = connection.try_clone()?;
    #[cfg(windows)]
    keep(std::os::windows::io::AsRawSocket::as_raw_socket(&second) as _);
    Ok(second)
}

/// Has a started program that gets an input and an output of its own not get
/// this one's beside them. `Stdio::inherit` still hands them on.
pub fn keep_own_pipes() {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        [io::stdin().as_raw_handle(), io::stdout().as_raw_handle(), io::stderr().as_raw_handle()].into_iter().for_each(|handle| keep(handle as _));
    }
}

/// Has no started program get `handle`, which is open.
#[cfg(windows)]
fn keep(handle: windows_sys::Win32::Foundation::HANDLE) {
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    // SAFETY: it changes nothing but who gets the handle. An error: it is no
    // handle, as the output of a program with none.
    unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, 0) };
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::io::Read;
    use std::net::{Ipv4Addr, TcpListener};
    use std::process::{Child, Command, Stdio};
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use super::*;

    /// Held by a test while it runs: `second_handle` keeps a handle a moment
    /// after it is made, and a program that another test starts in that moment
    /// has it.
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    /// A program that does nothing for longer than a test waits.
    fn sleeps() -> Command {
        let mut sleeps: Command = if cfg!(windows) { Command::new("ping") } else { Command::new("sleep") };
        sleeps.args(if cfg!(windows) { &["-n", "10", "127.0.0.1"][..] } else { &["9"] }).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        sleeps
    }

    /// Red when the other side of a connection waits for the end of a program
    /// that this one started, and that knows nothing of it.
    #[test]
    fn a_started_program_gets_no_connection() {
        let _alone = ONE_AT_A_TIME.lock();
        let listener: TcpListener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let connection: TcpStream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut other_side, _) = listener.accept().unwrap();
        let second: TcpStream = second_handle(&connection).unwrap();
        let mut started: Child = sleeps().spawn().unwrap();
        drop((connection, second));
        other_side.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let end: io::Result<usize> = other_side.read(&mut [0]);
        started.kill().unwrap();
        started.wait().unwrap();
        assert!(matches!(end, Ok(0)), "{end:?}");
    }

    /// Red when who reads the output of a program waits for the end of another
    /// that it started, and that writes nothing there.
    #[test]
    fn a_started_program_gets_no_pipe() {
        /// Set in the program whose output is read: this test again.
        const STARTS_ONE: &str = "RINKO_TEST_STARTS_ONE";
        if env::var_os(STARTS_ONE).is_some() {
            keep_own_pipes();
            #[expect(clippy::zombie_processes, reason = "it outlives this one")]
            sleeps().spawn().unwrap();
            return;
        }
        let _alone = ONE_AT_A_TIME.lock();
        let this: Child = Command::new(env::current_exe().unwrap()).args(["--exact", "handles::tests::a_started_program_gets_no_pipe"]).env(STARTS_ONE, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (ended, end) = mpsc::channel();
        std::thread::spawn(move || ended.send(this.wait_with_output()));
        let output = end.recv_timeout(Duration::from_secs(5)).expect("its output ends with it").unwrap();
        assert!(output.status.success(), "{output:?}");
    }
}
