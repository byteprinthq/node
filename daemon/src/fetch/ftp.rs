//! Files over FTP, plain or with TLS. The other side may name any address for the second connection; we go back to the one
//! that was checked, and only take the port from it.
use super::{Far, Item, Kind, Space, Tools};
use crate::{
    client::{cryptography, trusted},
    few::cut,
    jobs::Job,
    problem::{Problem, Result, problem},
};
use rustls::{
    ClientConfig, DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    client::WebPkiServerVerifier,
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{BufRead, BufReader, Read},
    net::{Shutdown, SocketAddr, TcpStream},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, UNIX_EPOCH},
};
use suppaftp::{
    FtpError, RustlsConnector, RustlsFtpStream, Status, TlsConnector, TransferStream,
    list::{File, ListParser, PosixPexQuery},
    types::FileType,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    host: String,
    #[serde(default = "port")]
    port: u16,
    user: String,
    #[serde(default)]
    password: String,
    /// `none` sends the password readable for everybody on the way. `explicit` is the usual one, `implicit` port 990.
    #[serde(default)]
    tls: Security,
    /// The SHA-256 of a certificate that nobody vouches for, as the person confirmed it.
    #[serde(default)]
    certificate: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Security {
    None,
    #[default]
    Explicit,
    Implicit,
}

fn port() -> u16 {
    21
}

/// Certificates as usual, or exactly the one the person confirmed.
#[derive(Debug)]
struct Pinned {
    usual: Arc<WebPkiServerVerifier>,
    provider: Arc<CryptoProvider>,
    expected: Option<String>,
    unknown: Arc<Mutex<Option<String>>>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(&self, end: &CertificateDer<'_>, between: &[CertificateDer<'_>], name: &ServerName<'_>, ocsp: &[u8], now: UnixTime) -> std::result::Result<ServerCertVerified, rustls::Error> {
        self.usual.verify_server_cert(end, between, name, ocsp, now).or_else(|error| {
            let sum = ring::digest::digest(&ring::digest::SHA256, end);
            let sum = sum.as_ref().iter().map(|byte| format!("{byte:02x}")).collect::<String>();
            if self.expected.as_ref() == Some(&sum) {
                return Ok(ServerCertVerified::assertion());
            }
            *self.unknown.lock().unwrap_or_else(PoisonError::into_inner) = Some(sum);
            Err(error)
        })
    }

    fn verify_tls12_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, certificate, signature, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], certificate: &CertificateDer<'_>, signature: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, certificate, signature, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

pub struct Ftp {
    ftp: RustlsFtpStream,
    /// MLSD says exactly what a file is. Old servers only have LIST, which is meant for people.
    exact: bool,
    /// Whether LIST knows `-a`. Without it many servers keep quiet about names that begin with a dot. Not known before the first try.
    all: Option<bool>,
    watch: Watch,
}

/// A line of a listing. Paths have 4096 bytes at most on Linux.
const LONGEST_LINE: usize = 8 * 1024;

/// Every read waits for the other machine, and one that sends a byte now and then keeps it waiting for ever. When the job is
/// over the connections are ended from here.
struct Watch {
    job: Arc<Job>,
    open: Arc<Mutex<[Option<TcpStream>; 2]>>,
    task: tokio::task::JoinHandle<()>,
}

impl Watch {
    fn new(job: &Arc<Job>, tools: &Tools) -> Self {
        let (own, open) = (job.clone(), Arc::new(Mutex::new([None, None])));
        let all = open.clone();
        let task = tools.handle.spawn(async move {
            while own.go_on().is_ok() {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            end(&all);
        });
        Self { job: job.clone(), open, task }
    }

    /// Why something failed: the job is over, or the other machine.
    fn why(&self, problem: Problem) -> Problem {
        self.job.go_on().err().unwrap_or(problem)
    }
}

/// `place`: 0 for the questions, 1 for the files.
fn watched(open: &Mutex<[Option<TcpStream>; 2]>, place: usize, stream: &TcpStream) -> std::io::Result<()> {
    let twin = stream.try_clone()?;
    open.lock().unwrap_or_else(PoisonError::into_inner)[place] = Some(twin);
    Ok(())
}

fn end(open: &Mutex<[Option<TcpStream>; 2]>) {
    for stream in open.lock().unwrap_or_else(PoisonError::into_inner).iter().flatten() {
        let _ = stream.shutdown(Shutdown::Both);
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn told(error: FtpError) -> Problem {
    match error {
        FtpError::UnexpectedResponse(answer) => match answer.status {
            Status::NotLoggedIn | Status::InvalidCredentials => problem("sign_in", "The other machine did not accept the name or password."),
            Status::FileUnavailable => problem("not_found", "This is not there on the other machine, or may not be read."),
            _ => problem("no_connection", format!("The other machine answered {}.", answer.status.code())),
        },
        FtpError::ConnectionError(error) => problem("no_connection", error.to_string()),
        other => problem("no_connection", other.to_string()),
    }
}

impl Ftp {
    pub fn connect(login: &Login, tools: &Tools, job: &Arc<Job>) -> Result<Self> {
        let watch = Watch::new(job, tools);
        Self::sign_in(login, tools, &watch).map_err(|problem| watch.why(problem)).map(|(ftp, exact)| Self { ftp, exact, all: None, watch })
    }

    fn sign_in(login: &Login, tools: &Tools, watch: &Watch) -> Result<(RustlsFtpStream, bool)> {
        let quick = Duration::from_secs(30);
        let stream = tools.handle.block_on(watch.job.during(tools.outside.connect(&login.host, login.port)))?.into_std()?;
        watched(&watch.open, 0, &stream)?;
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(quick))?;
        stream.set_write_timeout(Some(quick))?;
        let peer = stream.peer_addr()?.ip();

        let unknown = Arc::new(Mutex::new(None));
        let secured = |error: FtpError| match unknown.lock().unwrap_or_else(PoisonError::into_inner).take() {
            Some(sum) => problem("certificate_unknown", "Nobody vouches for the certificate of this machine.").with(json!({ "certificate": sum })),
            None => told(error),
        };
        let connector = || -> Result<RustlsConnector> {
            let provider = cryptography();
            let roots = Arc::new(rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() });
            let usual = WebPkiServerVerifier::builder_with_provider(roots, provider.clone()).build().map_err(|error| problem("inside", error.to_string()))?;
            let mut config: ClientConfig = trusted();
            config.dangerous().set_certificate_verifier(Arc::new(Pinned { usual, provider, expected: login.certificate.clone(), unknown: unknown.clone() }));
            Ok(Arc::new(config).into())
        };
        let host = login.host.trim_start_matches('[').trim_end_matches(']');
        let ftp = match login.tls {
            Security::None => RustlsFtpStream::connect_with_stream(stream).map_err(told)?,
            Security::Explicit => RustlsFtpStream::connect_with_stream(stream).map_err(told)?.into_secure(connector()?, host).map_err(secured)?,
            Security::Implicit => RustlsFtpStream::connect_secure_implicit_with_stream(stream, connector()?, host).map_err(secured)?,
        };
        let open = watch.open.clone();
        let mut ftp = ftp.passive_stream_builder(move |asked| {
            let stream = TcpStream::connect_timeout(&SocketAddr::new(peer, asked.port()), Duration::from_secs(15)).map_err(FtpError::ConnectionError)?;
            stream.set_read_timeout(Some(quick)).map_err(FtpError::ConnectionError)?;
            watched(&open, 1, &stream).map_err(FtpError::ConnectionError)?;
            Ok(stream)
        });
        if peer.is_ipv6() {
            ftp.set_mode(suppaftp::Mode::ExtendedPassive);
        }
        if login.user.contains(['\r', '\n']) || login.password.contains(['\r', '\n']) {
            return Err(problem("sign_in", "Name and password may not have more than one line."));
        }
        ftp.login(login.user.as_str(), login.password.as_str()).map_err(|error| match told(error) {
            Problem { code: "not_found", .. } => problem("sign_in", "The other machine did not accept the name or password."),
            other => other,
        })?;
        ftp.transfer_type(FileType::Binary).map_err(told)?;
        let exact = ftp.feat().is_ok_and(|features| features.keys().any(|name| name.eq_ignore_ascii_case("MLST")));
        Ok((ftp, exact))
    }

    /// Reads a listing line by line, for as long as there is room for more.
    fn lines(&mut self, command: String, room: &mut Space, each: &mut dyn FnMut(&str) -> Option<Item>) -> Result<Vec<Item>> {
        let (_, stream) = self.ftp.custom_data_command(command, &[Status::AboutToSend, Status::AlreadyOpen]).map_err(told)?;
        let mut stream = BufReader::new(stream);
        let mut read = || {
            let (mut items, mut line) = (Vec::new(), Vec::new());
            loop {
                room.in_time()?;
                let piece = stream.fill_buf().map_err(|error| problem("no_connection", error.to_string()))?;
                let end = piece.iter().position(|byte| *byte == b'\n');
                let length = end.unwrap_or(piece.len());
                line.extend_from_slice(&piece[..length]);
                let over = piece.is_empty();
                stream.consume(length + usize::from(end.is_some()));
                if line.len() > LONGEST_LINE {
                    return Err(problem("too_many", "The other machine names a file with more signs than a name can have."));
                }
                if end.is_some() || over {
                    // Lines that say nothing count, too: they may come without end.
                    match each(String::from_utf8_lossy(&line).trim_end_matches('\r')) {
                        Some(item) => room.add(&mut items, Item { name: cut(&item.name, 300).to_owned(), ..item })?,
                        None => room.take(line.len() + 16)?,
                    }
                    line.clear();
                }
                if over {
                    return Ok(items);
                }
            }
        };
        match read() {
            Ok(items) => stream.into_inner().finish().map_err(told).map(|()| items),
            Err(problem) => {
                // It would otherwise wait for the last word of the other machine.
                end(&self.watch.open);
                Err(problem)
            }
        }
    }
}

fn item(file: &File) -> Item {
    let kind = if file.is_directory() { Kind::Folder } else if file.is_file() { Kind::File } else { Kind::Other };
    let modified = file.modified().duration_since(UNIX_EPOCH).ok().and_then(|time| i64::try_from(time.as_secs()).ok()).filter(|time| *time > 0);
    Item { name: file.name().to_owned(), kind, size: file.size() as u64, modified, executable: false }
}

/// A line break in a path would be a second command.
fn one_line(path: &str) -> Result<&str> {
    if path.contains(['\r', '\n']) { Err(problem("path", "This is not a usable name.")) } else { Ok(path) }
}

impl Ftp {
    fn listing(&mut self, folder: &str, room: &mut Space) -> Result<Vec<Item>> {
        let folder = Some(one_line(folder)?).filter(|folder| !folder.is_empty());
        if self.exact {
            let own = |line: &str| {
                let facts = line.to_ascii_lowercase();
                facts.contains("type=cdir;") || facts.contains("type=pdir;")
            };
            let command = folder.map_or_else(|| "MLSD".to_owned(), |folder| format!("MLSD {folder}"));
            return self.lines(command, room, &mut |line| ListParser::parse_mlsd(line).ok().filter(|_| !own(line)).map(|file| item(&file)));
        }
        // LIST takes spaces for options on many servers, so go there and ask for "here".
        let before = self.ftp.pwd().map_err(told)?;
        if let Some(folder) = folder {
            self.ftp.cwd(folder).map_err(told)?;
        }
        let items = self.named(room)?;
        if folder.is_some() {
            self.ftp.cwd(before).map_err(told)?;
        }
        Ok(items)
    }

    /// What is in the folder it is in.
    fn named(&mut self, room: &mut Space) -> Result<Vec<Item>> {
        let dots = std::cell::Cell::new(false);
        let mut each = |line: &str| {
            let file = ListParser::parse_posix(line).or_else(|_| ListParser::parse_dos(line)).ok()?;
            dots.set(dots.get() || file.name() == ".");
            let real = !matches!(file.name(), "." | "..");
            real.then(|| Item { executable: file.is_file() && file.can_execute(PosixPexQuery::Owner), modified: None, ..item(&file) })
        };
        let mut hidden = Vec::new();
        if self.all != Some(false) {
            match self.lines("LIST -a".to_owned(), room, &mut each) {
                Ok(items) => hidden = items,
                Err(problem) if matches!(problem.code, "too_many" | "too_slow") => return Err(problem),
                // It may take `-a` for a name.
                Err(_) => self.watch.job.go_on()?,
            }
            if dots.get() {
                self.all = Some(true);
                return Ok(hidden);
            }
        }
        let items = self.lines("LIST".to_owned(), room, &mut each)?;
        if hidden.len() > items.len() {
            return Ok(hidden);
        }
        // Remembered only after a folder that says something.
        if !items.is_empty() {
            self.all = Some(false);
        }
        Ok(items)
    }

    fn start(&mut self, path: &str, from: u64) -> Result<TransferStream<<RustlsConnector as TlsConnector>::Stream>> {
        let from = usize::try_from(from).map_err(|_| problem("too_big", "Too big."))?;
        self.ftp.resume_transfer(from).map_err(told)?;
        self.ftp.retr_as_stream(one_line(path)?).map_err(told)
    }
}

impl Far for Ftp {
    fn list(&mut self, folder: &str, room: &mut Space) -> Result<Vec<Item>> {
        self.listing(folder, room).map_err(|problem| self.watch.why(problem))
    }

    fn open(&mut self, path: &str, from: u64) -> Result<Box<dyn Read + '_>> {
        let stream = self.start(path, from).map_err(|problem| self.watch.why(problem))?;
        Ok(Box::new(Transfer { stream: Some(stream), watch: &self.watch }))
    }
}

/// The end of the bytes is only the end of the file when the server says so afterwards.
struct Transfer<'a> {
    stream: Option<TransferStream<<RustlsConnector as TlsConnector>::Stream>>,
    watch: &'a Watch,
}

impl Read for Transfer<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let Some(stream) = &mut self.stream else { return Ok(0) };
        let read = stream.read(into).map_err(|error| self.watch.why(problem("no_connection", error.to_string())))?;
        if read == 0 && let Some(stream) = self.stream.take() {
            stream.finish().map_err(|error| self.watch.why(told(error)))?;
        }
        Ok(read)
    }
}
