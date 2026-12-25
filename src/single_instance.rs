//! Keeps a single GUI instance per user.
//!
//! The first instance holds an exclusive file lock, which the OS releases when the
//! process ends, even after a crash. Later launches ask it over loopback TCP to show
//! its window and then exit.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

const LOCK_FILE: &str = "instance.lock";
const PORT_FILE: &str = "instance.port";
const SHOW_REQUEST: &[u8] = b"gree-remote-app:show\n";
const SHOW_REPLY: &[u8] = b"ok\n";
const IO_TIMEOUT: Duration = Duration::from_secs(1);
const NOTIFY_DEADLINE: Duration = Duration::from_secs(2);
const NOTIFY_RETRY_DELAY: Duration = Duration::from_millis(100);

pub enum Startup {
    Primary(PrimaryInstance),
    AlreadyRunning,
}

pub struct PrimaryInstance {
    lock: File,
    listener: TcpListener,
}

/// Claims the single-instance lock stored in `dir`.
pub fn acquire(dir: &Path) -> io::Result<Startup> {
    fs::create_dir_all(dir)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Ok(Startup::AlreadyRunning),
        Err(TryLockError::Error(e)) => return Err(e),
    }

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    // The lock file itself is unreadable by other processes on Windows while locked.
    fs::write(
        dir.join(PORT_FILE),
        listener.local_addr()?.port().to_string(),
    )?;
    Ok(Startup::Primary(PrimaryInstance { lock, listener }))
}

impl PrimaryInstance {
    /// Calls `on_show` for each later launch, for the rest of the process lifetime.
    pub fn serve(self, on_show: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let _lock = self.lock;
            for stream in self.listener.incoming() {
                match stream {
                    Ok(stream) => {
                        let _ = handle_request(stream, &on_show);
                    }
                    // Avoid spinning if accept keeps failing (e.g. out of descriptors).
                    Err(_) => thread::sleep(NOTIFY_RETRY_DELAY),
                }
            }
        });
    }
}

fn handle_request(mut stream: TcpStream, on_show: &impl Fn()) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let mut request = [0; SHOW_REQUEST.len()];
    stream.read_exact(&mut request)?;
    if request == SHOW_REQUEST {
        on_show();
        stream.write_all(SHOW_REPLY)?;
    }
    Ok(())
}

/// Asks the running instance to show its window. Retries because that instance may
/// still be starting, in which case the port file can be missing or stale. No attempt
/// starts after `NOTIFY_DEADLINE`, so an unresponsive instance cannot stall the launch.
pub fn notify_running(dir: &Path) -> io::Result<()> {
    let deadline = Instant::now() + NOTIFY_DEADLINE;
    loop {
        let result = request_show(dir);
        if result.is_ok() || Instant::now() + NOTIFY_RETRY_DELAY >= deadline {
            return result;
        }
        thread::sleep(NOTIFY_RETRY_DELAY);
    }
}

fn request_show(dir: &Path) -> io::Result<()> {
    let port = fs::read_to_string(dir.join(PORT_FILE))?
        .trim()
        .parse::<u16>()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&addr, IO_TIMEOUT)?;
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    stream.write_all(SHOW_REQUEST)?;
    let mut reply = [0; SHOW_REPLY.len()];
    stream.read_exact(&mut reply)?;
    if reply == SHOW_REPLY {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected reply from the running instance",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::mpsc;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("gree-remote-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn primary(dir: &Path) -> PrimaryInstance {
        match acquire(dir).unwrap() {
            Startup::Primary(instance) => instance,
            Startup::AlreadyRunning => panic!("expected to be the primary instance"),
        }
    }

    #[test]
    fn second_launch_is_rejected_and_shows_the_first() {
        let dir = TempDir::new("second");
        let (tx, rx) = mpsc::channel();
        primary(&dir.0).serve(move || tx.send(()).unwrap());

        assert!(matches!(acquire(&dir.0).unwrap(), Startup::AlreadyRunning));
        notify_running(&dir.0).unwrap();
        rx.recv_timeout(IO_TIMEOUT).unwrap();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn lock_is_released_and_stale_port_is_replaced() {
        let dir = TempDir::new("released");
        drop(primary(&dir.0));
        fs::write(dir.0.join(PORT_FILE), "stale").unwrap();

        let (tx, rx) = mpsc::channel();
        primary(&dir.0).serve(move || tx.send(()).unwrap());
        notify_running(&dir.0).unwrap();
        rx.recv_timeout(IO_TIMEOUT).unwrap();
    }

    #[test]
    fn notify_gives_up_soon_when_the_running_instance_hangs() {
        let dir = TempDir::new("hung");
        // Accepts connections through the backlog but never replies.
        let _hung = primary(&dir.0);

        let start = Instant::now();
        assert!(notify_running(&dir.0).is_err());
        assert!(start.elapsed() < NOTIFY_DEADLINE + IO_TIMEOUT * 2);
    }

    #[test]
    fn unrelated_connections_do_not_show_the_window() {
        let dir = TempDir::new("unrelated");
        let instance = primary(&dir.0);
        let addr = instance.listener.local_addr().unwrap();
        let (tx, rx) = mpsc::channel();
        instance.serve(move || tx.send(()).unwrap());

        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        // Requests are served in order, so exactly one signal means the first was ignored.
        notify_running(&dir.0).unwrap();
        rx.recv_timeout(IO_TIMEOUT).unwrap();
        assert!(rx.try_recv().is_err());
    }
}
