//! Files over SSH. The key of the other machine is shown to the person first and has to be named to go on.
use super::{Far, Item, Kind, Space, Tools, far_join};
use crate::{
    few::cut,
    jobs::Job,
    problem::{Problem, Result, problem},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use russh::{
    client::{self, Handle as Session, KeyboardInteractiveAuthResponse},
    keys::{HashAlg, PrivateKey, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key, ssh_key::Kdf},
};
use russh_sftp::{client::RawSftpSession, protocol::{FileAttributes, OpenFlags, StatusCode}};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::VecDeque,
    io::Read,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::{net::TcpStream, runtime::Handle, task::JoinHandle};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub host: String,
    #[serde(default = "port")]
    pub port: u16,
    pub user: String,
    #[serde(default)]
    pub password: Option<String>,
    /// A private key, with its passphrase if it has one: see `read_key`.
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
    /// `SHA256:…`, as the person confirmed it.
    #[serde(default)]
    pub host_key: Option<String>,
}

fn port() -> u16 {
    22
}

pub struct Guard {
    expected: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Guard {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> std::result::Result<bool, russh::Error> {
        let key = match key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key.fingerprint(HashAlg::Sha256),
            PublicKeyOrCertificate::Certificate(certificate) => certificate.public_key().fingerprint(HashAlg::Sha256),
        };
        let key = key.to_string();
        let fits = self.expected.as_ref() == Some(&key);
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(key);
        Ok(fits)
    }
}

/// A key with a password says itself how much work it takes to try one, up to days. ssh-keygen says 24, careful people a few hundred.
const MOST_ROUNDS: u32 = 1000;

/// The kinds that are read. None of them asks for work but the first, and that one says before how much.
const KINDS: [&str; 4] = ["OPENSSH PRIVATE KEY", "RSA PRIVATE KEY", "EC PRIVATE KEY", "PRIVATE KEY"];

/// Reads a key; one with a passphrase is still locked then. The library reads more kinds than these, and those of PuTTY name
/// the memory they want. So it never gets to see the text itself, only the one block found in it, written anew.
pub fn read_key(text: &str) -> Result<PrivateKey> {
    let unfit = || problem("key", "This private key cannot be used here. Save it once more in the format of OpenSSH: ssh-keygen -p -f <file>");
    let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if text.starts_with("PuTTY-User-Key-File-") {
        return Err(problem("key", "This is a key of PuTTY. Open it in PuTTYgen and save it with Conversions, Export OpenSSH key.").exactly("putty_key"));
    }
    if text.len() > 16 * 1024 {
        return Err(unfit());
    }
    let mut lines = text.lines().map(str::trim);
    let kind = lines.next().and_then(|line| line.strip_prefix("-----BEGIN ")?.strip_suffix("-----"));
    let kind = kind.filter(|kind| KINDS.contains(kind)).ok_or_else(unfit)?;
    if lines.next_back() != Some(&format!("-----END {kind}-----")) {
        return Err(unfit());
    }
    let body: String = lines.collect();
    let bytes = STANDARD.decode(&body).map_err(|_| unfit())?;
    let key = if kind == KINDS[0] {
        PrivateKey::from_bytes(&bytes).map_err(|_| unfit())?
    } else {
        decode_secret_key(&format!("-----BEGIN {kind}-----\n{body}\n-----END {kind}-----\n"), None).map_err(|_| unfit())?
    };
    match key.kdf() {
        Kdf::Bcrypt { rounds, .. } if *rounds > MOST_ROUNDS => Err(unfit()),
        _ => Ok(key),
    }
}

/// Signs in. Also used by the pipe restic talks through.
pub async fn sign_in(login: &Login, stream: TcpStream) -> Result<Session<Guard>> {
    let key = login.key.as_deref().map(read_key).transpose()?;
    let seen = Arc::new(Mutex::new(None));
    let guard = Guard { expected: login.host_key.clone(), seen: seen.clone() };
    let config = client::Config { inactivity_timeout: Some(Duration::from_secs(120)), keepalive_interval: Some(Duration::from_secs(20)), ..client::Config::default() };
    let connected = tokio::time::timeout(Duration::from_secs(20), client::connect_stream(Arc::new(config), stream, guard)).await;
    let connected = connected.map_err(|_| problem("too_slow", "No answer in time."))?;
    let mut session = connected.map_err(|error| {
        let seen = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match (seen, &login.host_key) {
            (Some(key), None) => problem("host_unknown", "Nobody has confirmed the key of this machine yet.").with(json!({ "host_key": key })),
            (Some(key), Some(expected)) if key != *expected => problem("host_changed", "This machine has another key than the confirmed one.").with(json!({ "host_key": key })),
            _ => problem("no_connection", error.to_string()),
        }
    })?;
    let refused = || problem("sign_in", "The other machine did not accept the name, password or key.");
    let failed = |error: russh::Error| problem("no_connection", error.to_string());
    let done = tokio::time::timeout(Duration::from_secs(40), async {
        if let Some(mut key) = key {
            if key.is_encrypted() {
                key = key.decrypt(login.passphrase.as_deref().unwrap_or("")).map_err(|_| problem("key", "This private key cannot be read. Is the passphrase right?"))?;
            }
            let hash = session.best_supported_rsa_hash().await.map_err(failed)?.flatten();
            return Ok(session.authenticate_publickey(&login.user, PrivateKeyWithHashAlg::new(Arc::new(key), hash)).await.map_err(failed)?.success());
        }
        let password = login.password.as_deref().ok_or_else(refused)?;
        if session.authenticate_password(&login.user, password).await.map_err(failed)?.success() {
            return Ok(true);
        }
        // Some machines only take a password as an answer to a question.
        let mut answer = session.authenticate_keyboard_interactive_start(&login.user, None).await.map_err(failed)?;
        for _ in 0..4 {
            match answer {
                KeyboardInteractiveAuthResponse::Success => return Ok(true),
                KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
                KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                    let answers = prompts.iter().map(|_| password.to_owned()).collect();
                    answer = session.authenticate_keyboard_interactive_respond(answers).await.map_err(failed)?;
                }
            }
        }
        Ok::<bool, Problem>(false)
    });
    if done.await.map_err(|_| problem("too_slow", "No answer in time."))?? { Ok(session) } else { Err(refused()) }
}

pub struct Sftp {
    files: Arc<RawSftpSession>,
    handle: Handle,
    // The connection lives as long as this does.
    job: Arc<Job>,
    _session: Session<Guard>,
}

fn told(error: russh_sftp::client::error::Error) -> Problem {
    use russh_sftp::client::error::Error;
    match error {
        Error::Status(status) => match status.status_code {
            StatusCode::NoSuchFile => problem("not_found", "This is not there on the other machine."),
            StatusCode::PermissionDenied => problem("no_access", "The other machine does not allow this."),
            _ => problem("no_connection", status.error_message),
        },
        Error::Timeout => problem("too_slow", "No answer in time."),
        other => problem("no_connection", other.to_string()),
    }
}

fn is_end(error: &russh_sftp::client::error::Error) -> bool {
    matches!(error, russh_sftp::client::error::Error::Status(status) if status.status_code == StatusCode::Eof)
}

impl Sftp {
    pub fn connect(login: &Login, tools: &Tools, job: &Arc<Job>) -> Result<Self> {
        tools.handle.block_on(job.during(async {
            let session = sign_in(login, tools.outside.connect(&login.host, login.port).await?).await?;
            let failed = |error: russh::Error| problem("no_connection", error.to_string());
            let channel = session.channel_open_session().await.map_err(failed)?;
            channel.request_subsystem(true, "sftp").await.map_err(|_| problem("no_sftp", "This machine has SSH, but no SFTP."))?;
            let files = RawSftpSession::new(channel.into_stream());
            files.set_timeout(30);
            files.init().await.map_err(|_| problem("no_sftp", "This machine has SSH, but no SFTP."))?;
            Ok(Self { files: Arc::new(files), handle: tools.handle.clone(), job: job.clone(), _session: session })
        }))
    }
}

fn item(name: String, about: &FileAttributes) -> Item {
    let kind = about.file_type();
    let kind = if kind.is_dir() { Kind::Folder } else if kind.is_file() { Kind::File } else { Kind::Other };
    Item { name, kind, size: about.size.unwrap_or(0), modified: about.mtime.map(i64::from), executable: about.permissions.unwrap_or(0) & 0o100 != 0 }
}

async fn list_folder(files: &RawSftpSession, folder: &str, room: &mut Space) -> Result<Vec<Item>> {
    let open = files.opendir(folder).await.map_err(told)?.handle;
    let mut items = Vec::new();
    let read = async {
        loop {
            // An answer may be without any name, and the next one, too.
            room.take(16)?;
            match files.readdir(open.clone()).await {
                Ok(names) => {
                    for file in names.files {
                        let name = cut(&file.filename.to_string(), 300).to_owned();
                        if name == "." || name == ".." {
                            continue;
                        }
                        // A link to a file counts as that file. Links to folders could go round in circles.
                        let mut found = item(name, &file.attrs);
                        if file.attrs.file_type().is_symlink() && let Ok(about) = files.stat(far_join(folder, &found.name)).await && about.attrs.file_type().is_file() {
                            found = item(found.name, &about.attrs);
                        }
                        room.add(&mut items, found)?;
                    }
                }
                Err(error) if is_end(&error) => return Ok(()),
                Err(error) => return Err(told(error)),
            }
        }
    }
    .await;
    // Also after an error: the other machine lets only so many be open at once, often 1024.
    let _ = files.close(open).await;
    read.map(|()| items)
}

fn open_file(files: &Arc<RawSftpSession>, handle: &Handle, job: &Arc<Job>, path: &str, from: u64) -> Result<Box<dyn Read>> {
    let asked = async { files.open(path, OpenFlags::READ, FileAttributes::empty()).await.map_err(told) };
    let open = handle.block_on(job.during(asked))?.handle;
    Ok(Box::new(Reader { files: files.clone(), job: job.clone(), handle: handle.clone(), open, asked: VecDeque::new(), next: from, at: from, piece: Vec::new(), used: 0, end: false }))
}

impl Far for Sftp {
    fn list(&mut self, folder: &str, room: &mut Space) -> Result<Vec<Item>> {
        let folder = if folder.is_empty() { "." } else { folder };
        self.handle.block_on(self.job.during(list_folder(&self.files, folder, room)))
    }

    fn open(&mut self, path: &str, from: u64) -> Result<Box<dyn Read + '_>> {
        open_file(&self.files, &self.handle, &self.job, path, from)
    }
}

/// Asks for many pieces at once: one at a time would wait for the way there and back each time.
/// A piece that was asked for and is on its way.
type Piece = JoinHandle<std::result::Result<Vec<u8>, russh_sftp::client::error::Error>>;

struct Reader<H: Clone + Into<russh_sftp::protocol::SftpHandle> + Send + 'static> {
    files: Arc<RawSftpSession>,
    job: Arc<Job>,
    handle: Handle,
    open: H,
    asked: VecDeque<(u64, Piece)>,
    next: u64,
    at: u64,
    piece: Vec<u8>,
    used: usize,
    end: bool,
}

const PIECE: u32 = 32 * 1024;
const AT_ONCE: usize = 32;

impl<H: Clone + Into<russh_sftp::protocol::SftpHandle> + Send + 'static> Reader<H> {
    fn more(&mut self) -> Result<()> {
        let _inside = self.handle.enter();
        while self.asked.len() < AT_ONCE {
            let (files, open, at) = (self.files.clone(), self.open.clone(), self.next);
            self.asked.push_back((at, tokio::spawn(async move { files.read(open, at, PIECE).await.map(|data| data.data) })));
            self.next += u64::from(PIECE);
        }
        let Some((at, answer)) = self.asked.pop_front() else { return Ok(()) };
        let answer = self.job.during(async { answer.await.map_err(|_| problem("inside", "A read was lost.")) });
        match self.handle.block_on(answer)? {
            Ok(bytes) if bytes.is_empty() => self.end = true,
            Ok(bytes) if bytes.len() > PIECE as usize => return Err(problem("no_connection", "The other machine sent more than it was asked for.")),
            Ok(bytes) => {
                self.at = at + bytes.len() as u64;
                // Less than asked for: what was asked after it does not fit any more.
                if bytes.len() < PIECE as usize {
                    self.forget();
                    self.next = self.at;
                }
                (self.piece, self.used) = (bytes, 0);
            }
            Err(error) if is_end(&error) => self.end = true,
            Err(error) => return Err(told(error)),
        }
        Ok(())
    }
}

impl<H: Clone + Into<russh_sftp::protocol::SftpHandle> + Send + 'static> Reader<H> {
    fn forget(&mut self) {
        for (_, asked) in self.asked.drain(..) {
            asked.abort();
        }
    }
}

impl<H: Clone + Into<russh_sftp::protocol::SftpHandle> + Send + 'static> Read for Reader<H> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        while self.used == self.piece.len() && !self.end {
            self.more()?;
        }
        let bytes = into.len().min(self.piece.len() - self.used);
        into[..bytes].copy_from_slice(&self.piece[self.used..self.used + bytes]);
        self.used += bytes;
        Ok(bytes)
    }
}

impl<H: Clone + Into<russh_sftp::protocol::SftpHandle> + Send + 'static> Drop for Reader<H> {
    /// The file is closed over there as well. The other machine lets only so many be open at once, often 1024, and then opens no more.
    fn drop(&mut self) {
        self.forget();
        let (files, open) = (self.files.clone(), self.open.clone());
        self.handle.spawn(async move { files.close(open).await });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use russh_sftp::{protocol::{Data, Handle as Opened, Name, SftpHandle, SftpString, Status}, server};
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

    /// A machine that lets three files or folders be open at once. Folders end with an error of their own.
    struct Few(Arc<AtomicUsize>);

    impl Few {
        fn one_more(&self, id: u32) -> std::result::Result<Opened, StatusCode> {
            if self.0.fetch_add(1, SeqCst) >= 3 { return Err(StatusCode::Failure) }
            Ok(Opened { id, handle: SftpHandle::from("x") })
        }
    }

    impl server::Handler for Few {
        type Error = StatusCode;
        fn unimplemented(&self) -> StatusCode {
            StatusCode::OpUnsupported
        }
        async fn open(&mut self, id: u32, _: SftpString, _: OpenFlags, _: FileAttributes) -> std::result::Result<Opened, StatusCode> {
            self.one_more(id)
        }
        async fn opendir(&mut self, id: u32, _: SftpString) -> std::result::Result<Opened, StatusCode> {
            self.one_more(id)
        }
        async fn readdir(&mut self, _: u32, _: SftpHandle) -> std::result::Result<Name, StatusCode> {
            Err(StatusCode::PermissionDenied)
        }
        async fn close(&mut self, id: u32, _: SftpHandle) -> std::result::Result<Status, StatusCode> {
            self.0.fetch_sub(1, SeqCst);
            Ok(Status { id, status_code: StatusCode::Ok, error_message: String::new(), language_tag: String::new() })
        }
        async fn read(&mut self, id: u32, _: SftpHandle, offset: u64, _: u32) -> std::result::Result<Data, StatusCode> {
            if offset > 0 { return Err(StatusCode::Eof) }
            Ok(Data { id, data: b"hello".to_vec() })
        }
    }

    #[test]
    fn everything_that_was_opened_is_closed() {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let (open, job) = (Arc::new(AtomicUsize::new(0)), Job::for_tests());
        let files = runtime.block_on(async {
            let (here, there) = tokio::io::duplex(1 << 20);
            server::run(there, Few(open.clone())).await;
            let files = RawSftpSession::new(here);
            files.init().await.unwrap();
            Arc::new(files)
        });
        for round in 0..50 {
            let mut text = String::new();
            // Read to the end, or let go before anything was read.
            let mut one = open_file(&files, runtime.handle(), &job, "a", 0).unwrap_or_else(|problem| panic!("file {round}: {}", problem.code));
            if round % 2 == 0 {
                one.read_to_string(&mut text).unwrap();
                assert_eq!(text, "hello");
            }
            drop(one);
            // A folder that cannot be read is closed as well.
            assert_eq!(runtime.block_on(list_folder(&files, "b", &mut Space::new(4096))).err().map(|problem| problem.code), Some("no_access"), "folder {round}");
        }
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(open.load(SeqCst), 0);
    }
}
