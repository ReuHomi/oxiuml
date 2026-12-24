//! One GUI per user, with a bounded, authenticated localhost handoff.

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const TOKEN_BYTES: usize = 32;
const MAX_PACKET: usize = 256 * 1024;
const MAX_PATHS: usize = 256;
const TIMEOUT: Duration = Duration::from_millis(500);

#[derive(serde::Deserialize, serde::Serialize)]
struct Endpoint {
    port: u16,
    token: [u8; TOKEN_BYTES],
}

pub(super) struct Primary {
    // Held for the life of the GUI. OS unlocks automatically after a crash.
    _lock: File,
    stop: Arc<AtomicBool>,
    pub incoming: mpsc::Receiver<Vec<PathBuf>>,
}

impl Drop for Primary {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(super) fn launch(config: &Path, paths: &[PathBuf]) -> io::Result<Option<Primary>> {
    fs::create_dir_all(config)?;
    let dir = config.join("instance");
    private_directory(&dir)?;
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir.join("owner.lock"))?;
    let record = dir.join("endpoint.json");
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match lock.try_lock() {
            Ok(()) => return start_primary(lock, &record).map(Some),
            Err(TryLockError::WouldBlock) => {
                let result = read_endpoint(&record).and_then(|endpoint| forward(&endpoint, paths));
                if result.is_ok() || Instant::now() >= deadline {
                    return result.map(|()| None);
                }
                thread::sleep(Duration::from_millis(35));
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
    }
}

pub(super) fn private_directory(path: &Path) -> io::Result<()> {
    // On Windows this child inherits the ACL of the user's OS configuration directory.
    #[cfg(not(unix))]
    let builder = fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder
    };
    match builder.create(path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
    }
    Ok(())
}

fn start_primary(lock: File, record: &Path) -> io::Result<Primary> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let mut token = [0; TOKEN_BYTES];
    getrandom::fill(&mut token).map_err(|err| io::Error::other(err.to_string()))?;
    let endpoint = Endpoint {
        port: listener.local_addr()?.port(),
        token,
    };
    let data = serde_json::to_vec(&endpoint)?;
    // The private directory protects the token, not the mode of this file.
    crate::storage::replace(record, &data)?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let (sender, incoming) = mpsc::sync_channel(32);
    thread::Builder::new()
        .name("oxiuml-instance".into())
        .spawn(move || {
            while !stopping.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        // Only acknowledge requests actually queued for the window.
                        if let Ok(paths) = receive(&mut stream, &token)
                            && sender.try_send(paths).is_ok()
                        {
                            let _ = stream.write_all(b"+");
                        }
                    }
                    // Nothing is waiting, or one connection failed. Keep the listener:
                    // while the lock is held, no other process can open files.
                    Err(_) => thread::sleep(Duration::from_millis(25)),
                }
            }
        })?;
    Ok(Primary {
        _lock: lock,
        stop,
        incoming,
    })
}

fn read_endpoint(path: &Path) -> io::Result<Endpoint> {
    let mut data = Vec::new();
    File::open(path)?.take(1024).read_to_end(&mut data)?;
    serde_json::from_slice(&data).map_err(Into::into)
}

fn forward(endpoint: &Endpoint, paths: &[PathBuf]) -> io::Result<()> {
    let payload = serde_json::to_vec(paths)?;
    if payload.len() > MAX_PACKET || paths.len() > MAX_PATHS {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    let len = u32::try_from(payload.len()).map_err(io::Error::other)?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    let mut stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    stream.set_read_timeout(Some(TIMEOUT))?;
    stream.write_all(&endpoint.token)?;
    stream.write_all(&len.to_be_bytes())?;
    stream.write_all(&payload)?;
    let mut ack = [0];
    stream.read_exact(&mut ack)?;
    if ack != *b"+" {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(())
}

fn receive(stream: &mut TcpStream, token: &[u8; TOKEN_BYTES]) -> io::Result<Vec<PathBuf>> {
    let deadline = Instant::now() + TIMEOUT;
    // Windows and macOS pass on the listener's nonblocking mode, which ignores the timeouts.
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(TIMEOUT))?;
    let mut header = [0; TOKEN_BYTES];
    read_until(stream, deadline, &mut header)?;
    if &header != token {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    let mut length = [0; 4];
    read_until(stream, deadline, &mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_PACKET {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let mut data = vec![0; length];
    read_until(stream, deadline, &mut data)?;
    let paths: Vec<PathBuf> = serde_json::from_slice(&data)?;
    if paths.len() > MAX_PATHS || paths.iter().any(|path| !path.is_absolute()) {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(paths)
}

fn read_until(stream: &mut TcpStream, deadline: Instant, mut bytes: &mut [u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        let time = deadline.saturating_duration_since(Instant::now());
        if time.is_zero() {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        stream.set_read_timeout(Some(time))?;
        let count = stream.read(bytes)?;
        if count == 0 {
            return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
        }
        bytes = &mut bytes[count..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_launch_forwards_absolute_paths_and_lock_resets_on_exit() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let primary = launch(temp.path(), &[])?.unwrap();
        let paths = [
            temp.path().join("그림 1.MMD"),
            temp.path().join("second.mmd"),
        ];
        assert!(launch(temp.path(), &paths)?.is_none());
        assert_eq!(primary.incoming.recv_timeout(TIMEOUT).unwrap(), paths);
        drop(primary);
        assert!(launch(temp.path(), &[])?.is_some());
        Ok(())
    }

    #[test]
    fn malformed_or_unauthenticated_packets_do_not_enqueue() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let primary = launch(temp.path(), &[])?.unwrap();
        let mut endpoint = read_endpoint(&temp.path().join("instance/endpoint.json"))?;
        let valid_token = endpoint.token;
        endpoint.token[0] ^= 1;
        assert!(forward(&endpoint, &[]).is_err());
        endpoint.token = valid_token;
        assert!(forward(&endpoint, &[PathBuf::from("relative.mmd")]).is_err());
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, endpoint.port))?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.write_all(&valid_token)?;
        stream.write_all(&u32::MAX.to_be_bytes())?;
        assert!(!matches!(stream.read(&mut [0]), Ok(1)));
        assert!(primary.incoming.try_recv().is_err());
        Ok(())
    }

    #[test]
    fn ox21_handoff_waits_for_data_on_an_inherited_nonblocking_socket() -> io::Result<()> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let mut client = TcpStream::connect(listener.local_addr()?)?;
        let (mut stream, _) = listener.accept()?;
        // An accepted socket inherits this mode on Windows and macOS, but not on Linux.
        stream.set_nonblocking(true)?;
        let token = [7; TOKEN_BYTES];
        let sender = thread::spawn(move || -> io::Result<()> {
            thread::sleep(Duration::from_millis(50));
            client.write_all(&token)?;
            client.write_all(&2u32.to_be_bytes())?;
            client.write_all(b"[]")
        });
        assert_eq!(receive(&mut stream, &token)?, [] as [PathBuf; 0]);
        sender.join().unwrap()
    }
}
