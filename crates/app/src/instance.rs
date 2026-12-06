//! One running copy per user, and handing the files of a later start to it (feature 025,
//! `contracts/instance-protocol.md`, research R2, R3, R5).
//!
//! The copy that locks `<data dir>/instance.lock` is the running copy: it listens on a local socket
//! (a named pipe on Windows, a socket file on Unix) and queues the requests of later starts; the
//! application drains the queue on its tick. A later start is a second start: it sends its files
//! as one line of JSON, waits for the answer and ends. The system releases the lock when a process
//! ends, also after a crash.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{ListenerNonblockingMode, ListenerOptions, Name, Stream};

/// The longest request line, in bytes (the newline not counted).
const MAX_REQUEST_BYTES: usize = 1 << 20;
/// The most paths in one request.
const MAX_PATHS: usize = 1000;
/// The most requests waiting for the application.
const MAX_QUEUED: usize = 64;
/// How long the running copy waits for the request of one connection.
const SERVER_READ: Duration = Duration::from_secs(2);
/// How long a second start keeps trying to connect.
const CLIENT_CONNECT: Duration = Duration::from_secs(5);
/// How long a second start waits for the answer.
const CLIENT_ANSWER: Duration = Duration::from_secs(5);
/// The pause between two tries (connect, lock) and between two polls of the listener.
const STEP: Duration = Duration::from_millis(50);

/// The moment `wait` from now (now itself in the impossible case that it does not fit).
fn deadline_after(wait: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(wait).unwrap_or(now)
}

/// Where the lock and the socket are.
#[derive(Debug, Clone)]
pub struct InstanceConfig {
    /// The per-user data folder that holds `instance.lock` (the folder of the tabs).
    pub data_dir: PathBuf,
    /// Windows: the name of the pipe; Unix: the path of the socket file.
    pub socket: OsString,
}

impl InstanceConfig {
    /// The folder and socket of the current user.
    #[must_use]
    pub fn for_user() -> Self {
        let tabs_dir = la_host::ShellConfig::for_user().tabs_dir;
        let data_dir = tabs_dir
            .parent()
            .map_or_else(|| tabs_dir.clone(), Path::to_path_buf);
        let socket = default_socket(&data_dir);
        InstanceConfig { data_dir, socket }
    }

    fn lock_path(&self) -> PathBuf {
        self.data_dir.join("instance.lock")
    }

    fn name(&self) -> std::io::Result<Name<'_>> {
        socket_name(&self.socket)
    }
}

#[cfg(windows)]
fn default_socket(data_dir: &Path) -> OsString {
    OsString::from(format!("logic-analyzer-{:016x}", fnv1a_utf16(data_dir)))
}

#[cfg(not(windows))]
fn default_socket(data_dir: &Path) -> OsString {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|v| !v.is_empty()) {
        Some(runtime) => PathBuf::from(runtime)
            .join("logic-analyzer.sock")
            .into_os_string(),
        None => data_dir.join("logic-analyzer.sock").into_os_string(),
    }
}

#[cfg(windows)]
fn socket_name(socket: &OsString) -> std::io::Result<Name<'_>> {
    use interprocess::local_socket::GenericNamespaced;
    socket.as_os_str().to_ns_name::<GenericNamespaced>()
}

#[cfg(not(windows))]
fn socket_name(socket: &OsString) -> std::io::Result<Name<'_>> {
    use interprocess::local_socket::GenericFilePath;
    socket.as_os_str().to_fs_name::<GenericFilePath>()
}

/// The FNV-1a 64-bit hash of the path as UTF-16 code units (each as two little-endian bytes): it
/// makes the machine-wide pipe name differ per user folder.
#[cfg_attr(not(windows), allow(dead_code))]
fn fnv1a_utf16(path: &Path) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in path.to_string_lossy().encode_utf16() {
        for byte in unit.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    hash
}

/// Who this start is.
#[derive(Debug)]
pub enum Instance {
    /// The copy that runs the window.
    Running(Running),
    /// Another copy runs: hand the files over.
    Second(Second),
}

/// Takes the lock: the running copy, or a second start when another copy holds it.
///
/// # Errors
/// The folder or the lock file cannot be created, or the socket cannot be listened on.
pub fn acquire(config: InstanceConfig) -> std::io::Result<Instance> {
    std::fs::create_dir_all(&config.data_dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(config.lock_path())?;
    match file.try_lock() {
        Ok(()) => Ok(Instance::Running(Running::start(config, file)?)),
        Err(TryLockError::WouldBlock) => Ok(Instance::Second(Second { config })),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

/// What the running copy shares with its listener.
#[derive(Debug, Default)]
struct Shared {
    queue: Mutex<VecDeque<Vec<PathBuf>>>,
    closing: AtomicBool,
    stop: AtomicBool,
}

/// The running copy: holds the lock and listens until it is dropped.
#[derive(Debug)]
pub struct Running {
    shared: Arc<Shared>,
    listener: Option<JoinHandle<()>>,
    _lock: File,
}

impl Running {
    fn start(config: InstanceConfig, lock: File) -> std::io::Result<Self> {
        #[cfg(not(windows))]
        {
            // The lock is ours, so a socket file left by a copy that crashed is stale.
            let stale = PathBuf::from(&config.socket);
            if stale.exists() {
                tracing::info!("removing a stale socket file of a previous run");
                let _ = std::fs::remove_file(&stale);
            }
        }
        let listener = ListenerOptions::new()
            .name(config.name()?)
            .nonblocking(ListenerNonblockingMode::Both)
            .create_sync()?;
        let shared = Arc::new(Shared::default());
        let thread_shared = Arc::clone(&shared);
        let handle = std::thread::Builder::new()
            .name("instance-listener".into())
            .spawn(move || listen(&listener, &thread_shared))?;
        tracing::info!("this is the running copy; listening for later starts");
        Ok(Running {
            shared,
            listener: Some(handle),
            _lock: lock,
        })
    }

    /// The requests that arrived since the last call, oldest first (each a list of absolute paths;
    /// an empty list asks only to bring the window to the front).
    pub fn take_requests(&self) -> Vec<Vec<PathBuf>> {
        match self.shared.queue.lock() {
            Ok(mut queue) => queue.drain(..).collect(),
            Err(poisoned) => poisoned.into_inner().drain(..).collect(),
        }
    }

    /// From now on later starts are told that this copy is closing.
    pub fn set_closing(&self) {
        self.shared.closing.store(true, Ordering::Release);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(handle) = self.listener.take() {
            let _ = handle.join();
        }
    }
}

fn listen(listener: &interprocess::local_socket::Listener, shared: &Arc<Shared>) {
    while !shared.stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok(stream) => {
                let shared = Arc::clone(shared);
                let spawned = std::thread::Builder::new()
                    .name("instance-connection".into())
                    .spawn(move || serve(stream, &shared));
                if let Err(error) = spawned {
                    tracing::warn!(%error, "could not serve a later start");
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => std::thread::sleep(STEP),
            Err(error) => {
                tracing::warn!(%error, "accepting a later start failed");
                std::thread::sleep(STEP);
            }
        }
    }
}

/// Reads one request (bounded in size and time), queues it and answers.
fn serve(mut stream: Stream, shared: &Shared) {
    let line = match read_line(&mut stream, MAX_REQUEST_BYTES, SERVER_READ) {
        Ok(line) => line,
        Err(LineError::TooLong) => {
            tracing::warn!("a later start sent a request that is too long");
            answer(&mut stream, &error_answer("too long"));
            return;
        }
        Err(LineError::Io(error)) => {
            tracing::warn!(%error, "a later start sent no complete request");
            return;
        }
    };
    if shared.closing.load(Ordering::Acquire) {
        tracing::info!("a later start was told that this copy is closing");
        answer(&mut stream, r#"{"status":"closing"}"#);
        return;
    }
    let paths = match parse_request(&line) {
        Ok(paths) => paths,
        Err(reason) => {
            tracing::warn!(reason, "a request of a later start was refused");
            answer(&mut stream, &error_answer(reason));
            return;
        }
    };
    let queued = {
        let mut queue = match shared.queue.lock() {
            Ok(queue) => queue,
            Err(poisoned) => poisoned.into_inner(),
        };
        if queue.len() >= MAX_QUEUED {
            false
        } else {
            queue.push_back(paths.clone());
            true
        }
    };
    if queued {
        tracing::info!(files = paths.len(), "a later start handed over its files");
        answer(&mut stream, r#"{"status":"ok"}"#);
    } else {
        tracing::warn!("the queue of later starts is full: a request was refused");
        answer(&mut stream, &error_answer("queue full"));
    }
}

fn error_answer(reason: &str) -> String {
    serde_json::json!({ "status": "error", "reason": reason }).to_string()
}

/// Writes the answer line, tolerating a stream in nonblocking mode.
fn answer(stream: &mut Stream, text: &str) {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(b'\n');
    let deadline = deadline_after(SERVER_READ);
    let mut written = 0;
    while let Some(rest) = bytes.get(written..).filter(|r| !r.is_empty()) {
        match stream.write(rest) {
            Ok(n) if n > 0 => written = written.saturating_add(n),
            // A pipe in nonblocking mode may take nothing while its buffer is full.
            Ok(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(_) => return,
            Err(error) if error.kind() == ErrorKind::WouldBlock && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => {
                tracing::warn!(%error, "answering a later start failed");
                return;
            }
        }
    }
    let _ = stream.flush();
}

#[derive(Debug)]
enum LineError {
    TooLong,
    Io(std::io::Error),
}

/// Reads up to the first newline: at most `max` bytes, within `limit` (works for blocking and
/// nonblocking streams).
fn read_line(stream: &mut impl Read, max: usize, limit: Duration) -> Result<String, LineError> {
    let deadline = deadline_after(limit);
    let mut line: Vec<u8> = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => {
                return Err(LineError::Io(std::io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "the connection ended before a newline",
                )));
            }
            Ok(n) => {
                let got = chunk.get(..n).unwrap_or_default();
                if let Some(end) = got.iter().position(|b| *b == b'\n') {
                    line.extend_from_slice(got.get(..end).unwrap_or_default());
                    if line.len() > max {
                        return Err(LineError::TooLong);
                    }
                    return String::from_utf8(line).map_err(|_| {
                        LineError::Io(std::io::Error::new(
                            ErrorKind::InvalidData,
                            "the line is not UTF-8",
                        ))
                    });
                }
                line.extend_from_slice(got);
                if line.len() > max {
                    return Err(LineError::TooLong);
                }
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(LineError::Io(std::io::Error::new(
                        ErrorKind::TimedOut,
                        "no request in time",
                    )));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => return Err(LineError::Io(error)),
        }
    }
}

/// The paths of a request line, or why it is refused.
fn parse_request(line: &str) -> Result<Vec<PathBuf>, &'static str> {
    let value: serde_json::Value = serde_json::from_str(line).map_err(|_| "not JSON")?;
    if value.get("v").and_then(serde_json::Value::as_u64) != Some(1) {
        return Err("unknown version");
    }
    let mut paths = Vec::new();
    let texts = value
        .get("paths")
        .and_then(serde_json::Value::as_array)
        .ok_or("no paths")?;
    for text in texts {
        let text = text.as_str().ok_or("a path is not text")?;
        paths.push(PathBuf::from(text));
    }
    if let Some(raw) = value.get("paths_bytes") {
        let raw = raw.as_array().ok_or("paths_bytes is not a list")?;
        for bytes in raw {
            paths.push(path_from_bytes(bytes)?);
        }
    }
    if paths.len() > MAX_PATHS {
        return Err("too many paths");
    }
    if paths.iter().any(|p| !p.is_absolute()) {
        return Err("a relative path");
    }
    Ok(paths)
}

#[cfg(unix)]
fn path_from_bytes(value: &serde_json::Value) -> Result<PathBuf, &'static str> {
    use std::os::unix::ffi::OsStringExt;
    let list = value.as_array().ok_or("a path of bytes is not a list")?;
    let mut bytes = Vec::with_capacity(list.len());
    for item in list {
        let byte = item
            .as_u64()
            .and_then(|b| u8::try_from(b).ok())
            .ok_or("not a byte")?;
        bytes.push(byte);
    }
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}

#[cfg(not(unix))]
fn path_from_bytes(_value: &serde_json::Value) -> Result<PathBuf, &'static str> {
    Err("paths_bytes is for Unix only")
}

/// The request line for `paths` (paths that are not UTF-8 go into `paths_bytes`, Unix only).
fn request_line(paths: &[PathBuf]) -> String {
    let mut texts = Vec::new();
    let mut raw: Vec<Vec<u8>> = Vec::new();
    for path in paths {
        match path.to_str() {
            Some(text) => texts.push(text.to_owned()),
            None => raw.push(path_bytes(path)),
        }
    }
    let mut value = serde_json::json!({ "v": 1, "paths": texts });
    if !raw.is_empty()
        && let Some(object) = value.as_object_mut()
    {
        object.insert("paths_bytes".into(), serde_json::json!(raw));
    }
    value.to_string()
}

#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
fn path_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

/// A start while another copy runs.
#[derive(Debug)]
pub struct Second {
    config: InstanceConfig,
}

/// What the running copy said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandOver {
    /// The files are queued; this start may end.
    Taken,
    /// The running copy is closing; wait for the lock and run.
    Closing,
}

impl Second {
    /// Sends `paths` (absolute) to the running copy and waits for its answer.
    ///
    /// # Errors
    /// No running copy listens within 5 s, it does not answer within 5 s, or it refuses (the text
    /// says why, for the log).
    pub fn hand_over(&self, paths: &[PathBuf]) -> Result<HandOver, String> {
        allow_foreground();
        let mut stream = self.connect()?;
        let mut line = request_line(paths);
        line.push('\n');
        stream
            .write_all(line.as_bytes())
            .and_then(|()| stream.flush())
            .map_err(|e| format!("sending the request failed: {e}"))?;
        // The sync stream has no timeout of its own: the answer is read by a helper thread.
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("instance-answer".into())
            .spawn(move || {
                let _ = sender.send(read_line(&mut stream, 4096, CLIENT_ANSWER));
            })
            .map_err(|e| format!("cannot wait for the answer: {e}"))?;
        let answer = match receiver.recv_timeout(CLIENT_ANSWER) {
            Ok(Ok(answer)) => answer,
            Ok(Err(error)) => return Err(format!("no answer: {error:?}")),
            Err(_) => return Err("no answer in time".into()),
        };
        let value: serde_json::Value = serde_json::from_str(&answer)
            .map_err(|_| format!("an answer that is not JSON: {answer}"))?;
        match value.get("status").and_then(serde_json::Value::as_str) {
            Some("ok") => Ok(HandOver::Taken),
            Some("closing") => Ok(HandOver::Closing),
            _ => Err(format!("refused: {answer}")),
        }
    }

    fn connect(&self) -> Result<Stream, String> {
        let deadline = deadline_after(CLIENT_CONNECT);
        loop {
            let name = self
                .config
                .name()
                .map_err(|e| format!("the socket name is not valid: {e}"))?;
            match Stream::connect(name) {
                Ok(stream) => return Ok(stream),
                Err(error) if Instant::now() < deadline => {
                    tracing::debug!(%error, "the running copy does not listen yet");
                    std::thread::sleep(STEP);
                }
                Err(error) => return Err(format!("cannot reach the running copy: {error}")),
            }
        }
    }

    /// Waits until the running copy has ended and takes its place (after a `closing` answer).
    ///
    /// # Errors
    /// The lock is still held after `timeout`, or listening fails.
    pub fn wait_for_lock(self, timeout: Duration) -> Result<Running, String> {
        let deadline = deadline_after(timeout);
        loop {
            match acquire(self.config.clone()) {
                Ok(Instance::Running(running)) => return Ok(running),
                Ok(Instance::Second(_)) if Instant::now() < deadline => std::thread::sleep(STEP),
                Ok(Instance::Second(_)) => {
                    return Err("the running copy did not end in time".into());
                }
                Err(error) => return Err(format!("cannot take the lock: {error}")),
            }
        }
    }
}

/// Lets the running copy bring its window to the front (Windows gives the foreground only to a
/// process the foreground process allows; a second start was started in the foreground).
#[cfg(windows)]
fn allow_foreground() {
    #[allow(
        unsafe_code,
        reason = "one call into user32 that takes a number and touches no memory of ours"
    )]
    mod user32 {
        #[link(name = "user32")]
        unsafe extern "system" {
            pub fn AllowSetForegroundWindow(process_id: u32) -> i32;
        }

        /// Any process may take the foreground once.
        pub fn allow_any() -> bool {
            const ASFW_ANY: u32 = u32::MAX;
            // SAFETY: `AllowSetForegroundWindow` takes a process id by value and returns a BOOL; it reads and writes
            // no memory of this process. `ASFW_ANY` is a documented value.
            unsafe { AllowSetForegroundWindow(ASFW_ANY) != 0 }
        }
    }
    if !user32::allow_any() {
        tracing::debug!("AllowSetForegroundWindow was refused");
    }
}

#[cfg(not(windows))]
fn allow_foreground() {}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]
mod tests {
    use super::*;

    /// A data folder and a socket of one test, removed at the end.
    struct Place {
        config: InstanceConfig,
    }

    impl Place {
        fn new(name: &str) -> Self {
            let data_dir =
                std::env::temp_dir().join(format!("la-instance-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&data_dir);
            std::fs::create_dir_all(&data_dir).unwrap();
            #[cfg(windows)]
            let socket =
                OsString::from(format!("logic-analyzer-test-{name}-{}", std::process::id()));
            #[cfg(not(windows))]
            let socket = data_dir.join("test.sock").into_os_string();
            Place {
                config: InstanceConfig { data_dir, socket },
            }
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.config.data_dir);
        }
    }

    fn running(place: &Place) -> Running {
        match acquire(place.config.clone()).unwrap() {
            Instance::Running(running) => running,
            Instance::Second(_) => panic!("expected the running copy"),
        }
    }

    fn second(place: &Place) -> Second {
        match acquire(place.config.clone()).unwrap() {
            Instance::Second(second) => second,
            Instance::Running(_) => panic!("expected a second start"),
        }
    }

    fn absolute(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    /// Sends a raw line and returns the answer line.
    fn raw(place: &Place, line: &[u8]) -> String {
        let mut stream = Stream::connect(place.config.name().unwrap()).unwrap();
        stream.write_all(line).unwrap();
        stream.flush().unwrap();
        read_line(&mut stream, 4096, Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn the_first_start_runs_and_a_later_one_is_a_second_start() {
        let place = Place::new("first");
        let _running = running(&place);
        let _second = second(&place);
    }

    #[test]
    fn handed_over_files_arrive_in_the_queue_in_order() {
        let place = Place::new("hand-over");
        let running = running(&place);
        let paths = vec![absolute("a.lasession"), absolute("Ж b.lasession")];
        assert_eq!(second(&place).hand_over(&paths), Ok(HandOver::Taken));
        assert_eq!(running.take_requests(), vec![paths]);
        assert!(running.take_requests().is_empty());
    }

    #[test]
    fn a_start_without_files_arrives_as_an_empty_request() {
        let place = Place::new("empty");
        let running = running(&place);
        assert_eq!(second(&place).hand_over(&[]), Ok(HandOver::Taken));
        assert_eq!(running.take_requests(), vec![Vec::<PathBuf>::new()]);
    }

    #[test]
    fn a_closing_copy_says_so_and_queues_nothing() {
        let place = Place::new("closing");
        let running = running(&place);
        running.set_closing();
        assert_eq!(
            second(&place).hand_over(&[absolute("a")]),
            Ok(HandOver::Closing)
        );
        assert!(running.take_requests().is_empty());
    }

    #[test]
    fn bad_requests_are_refused_and_not_queued() {
        let place = Place::new("bad");
        let running = running(&place);
        let relative = serde_json::json!({ "v": 1, "paths": ["relative.lasession"] }).to_string();
        let too_many: Vec<String> = (0..=MAX_PATHS)
            .map(|i| absolute(&format!("{i}")).to_string_lossy().into_owned())
            .collect();
        let too_many = serde_json::json!({ "v": 1, "paths": too_many }).to_string();
        for line in [
            r#"{"v":2,"paths":[]}"#.to_owned(),
            "not json".to_owned(),
            relative,
            too_many,
        ] {
            let answer = raw(&place, format!("{line}\n").as_bytes());
            assert!(
                answer.contains(r#""status":"error""#),
                "{line:.40}: {answer}"
            );
        }
        assert!(running.take_requests().is_empty());
    }

    #[test]
    fn a_line_longer_than_the_limit_is_too_long() {
        let mut long = vec![b'x'; 2 << 20];
        long.push(b'\n');
        let result = read_line(
            &mut std::io::Cursor::new(long),
            MAX_REQUEST_BYTES,
            Duration::from_secs(1),
        );
        assert!(matches!(result, Err(LineError::TooLong)), "{result:?}");
        let mut exact = vec![b'y'; 10];
        exact.push(b'\n');
        assert_eq!(
            read_line(&mut std::io::Cursor::new(exact), 10, Duration::from_secs(1)).unwrap(),
            "y".repeat(10)
        );
    }

    #[test]
    fn a_client_that_writes_nothing_does_not_block_the_next() {
        let place = Place::new("silent");
        let running = running(&place);
        let _silent = Stream::connect(place.config.name().unwrap()).unwrap();
        assert_eq!(
            second(&place).hand_over(&[absolute("a")]),
            Ok(HandOver::Taken)
        );
        assert_eq!(running.take_requests().len(), 1);
    }

    #[test]
    fn the_lock_is_free_again_after_the_running_copy_ends() {
        let place = Place::new("again");
        drop(running(&place));
        let running = running(&place);
        assert_eq!(second(&place).hand_over(&[]), Ok(HandOver::Taken));
        assert_eq!(running.take_requests().len(), 1);
    }

    #[test]
    fn a_second_start_takes_over_after_the_running_copy_ends() {
        let place = Place::new("take-over");
        let first = running(&place);
        let waiting = second(&place);
        let ender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(first);
        });
        let next = waiting.wait_for_lock(Duration::from_secs(10)).unwrap();
        ender.join().unwrap();
        drop(next);
    }

    #[test]
    fn nobody_listening_is_an_error_not_a_hang() {
        let place = Place::new("nobody");
        // The lock is held by a file of our own, but nothing listens.
        std::fs::create_dir_all(&place.config.data_dir).unwrap();
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(place.config.lock_path())
            .unwrap();
        file.try_lock().unwrap();
        let started = Instant::now();
        assert!(second(&place).hand_over(&[]).is_err());
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[cfg(unix)]
    #[test]
    fn a_stale_socket_file_is_replaced() {
        let place = Place::new("stale");
        std::fs::write(&place.config.socket, b"").unwrap();
        let running = running(&place);
        assert_eq!(second(&place).hand_over(&[]), Ok(HandOver::Taken));
        assert_eq!(running.take_requests().len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_utf8_goes_through_as_bytes() {
        use std::os::unix::ffi::OsStringExt;
        let place = Place::new("bytes");
        let running = running(&place);
        let odd = std::env::temp_dir().join(OsString::from_vec(vec![b'a', 0xff, b'b']));
        let plain = absolute("plain");
        assert_eq!(
            second(&place).hand_over(&[odd.clone(), plain.clone()]),
            Ok(HandOver::Taken)
        );
        // `paths_bytes` come after `paths`.
        assert_eq!(running.take_requests(), vec![vec![plain, odd]]);
    }

    #[test]
    fn the_pipe_name_depends_on_the_folder() {
        assert_ne!(
            fnv1a_utf16(Path::new("C:/Users/a")),
            fnv1a_utf16(Path::new("C:/Users/b"))
        );
        // The FNV-1a offset basis for nothing.
        assert_eq!(fnv1a_utf16(Path::new("")), 0xcbf2_9ce4_8422_2325);
    }
}
