//! A test that waits for a program can wait for ever. With `let _limit = limit::start();`, the tests stop
//! after some minutes, and say which one it was.

use std::io::Write;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// Many times what the slowest one needs on a slow computer.
const SECONDS: u64 = 480;

pub struct Limit(#[allow(dead_code)] Sender<()>); // the end of the test drops it, and the other side hears that
pub fn start() -> Limit {
    let (test, hears) = channel();
    let name = std::thread::current().name().unwrap_or("?").to_string();
    std::thread::spawn(move || {
        if hears.recv_timeout(Duration::from_secs(SECONDS)) == Err(RecvTimeoutError::Timeout) {
            // not eprintln: the tests would keep it for the end, that never comes
            let _ = writeln!(std::io::stderr(), "\ntest {name} ... FAILED: it still waits after {SECONDS} seconds");
            std::process::exit(101);
        }
    });
    Limit(test)
}
