//! Names with certificates in front of ports of servers. A Caddy of our own does the work, as another user, without any way
//! to the files. It hears only on a socket this program may open, and always gets its whole configuration at once.
use crate::{
    auth::is_uuid,
    client,
    config::ProxyConfig,
    few::few,
    outside::{MOST_ADDRESSES, is_this_machine},
    problem::{Result, problem},
};
use hyper::StatusCode;
use rustls::{
    ClientConfig, DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const MOST: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    server: String,
    address: IpAddr,
    port: u16,
    #[serde(flatten)]
    options: Options,
}

/// What a name may have besides a port.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Options {
    /// Who may see the page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<Password>,
    /// Another name of the same server, where this one only sends people to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    /// Added to every answer.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    headers: BTreeMap<String, String>,
    /// Which extension made it, as it calls itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    /// Shown while nothing listens on the port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    silent: Option<Pages>,
    /// Shown always: the server is not asked at all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    closed: Option<Pages>,
}

/// One page of HTML in some languages.
type Pages = BTreeMap<String, String>;

/// All pages and headers of all names together, in bytes: Caddy holds them in memory.
const MOST_PAGES: usize = 16 * 1024 * 1024;

/// Answers with the page in the language the browser names first, or else in English.
fn show(pages: &Pages, status: u16) -> Value {
    let mut routes: Vec<Value> = Vec::new();
    for (language, page) in pages {
        let mut route = json!({ "terminal": true, "handle": [{ "handler": "static_response", "status_code": status, "body": page, "headers": {
            "Content-Type": ["text/html; charset=utf-8"], "Cache-Control": ["no-store"], "Retry-After": [if status == 503 { "600" } else { "30" }],
        } }] });
        if language == "en" {
            routes.push(route);
        } else {
            route["match"] = json!([{ "header_regexp": { "Accept-Language": { "pattern": format!("(?i)^ *{language}([-,; ]|$)") } } }]);
            routes.insert(0, route);
        }
    }
    json!({ "handler": "subroute", "routes": routes })
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Password {
    user: String,
    /// bcrypt. The password itself never comes here.
    hash: String,
}

/// The hash stays out of every log.
impl std::fmt::Debug for Options {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "to {:?}, {} headers, password {}, silent {}, closed {}", self.to, self.headers.len(), self.password.is_some(), self.silent.is_some(), self.closed.is_some())
    }
}

/// Belong to the connection or to the web server itself.
const KEPT_HEADERS: [&str; 12] = ["connection", "content-encoding", "content-length", "content-range", "content-type", "date", "keep-alive", "location", "trailer", "transfer-encoding", "upgrade", "www-authenticate"];

impl Options {
    fn bytes(&self) -> usize {
        let of = |all: &BTreeMap<String, String>| all.iter().map(|(key, value)| key.len() + value.len()).sum::<usize>();
        of(&self.headers) + [&self.silent, &self.closed].into_iter().flatten().map(of).sum::<usize>()
    }

    /// Caddy replaces what stands in { }, also with secrets of its surroundings, so nothing may hold these.
    fn check(&mut self) -> Result<()> {
        let plain = |text: &str, most: usize| text.len() <= most && text.bytes().all(|b| (b' '..=b'~').contains(&b) && b != b'{' && b != b'}');
        if let Some(password) = &self.password {
            let user = !password.user.is_empty() && plain(&password.user, 100) && !password.user.contains(':');
            // The cost is paid on this machine for every wrong try, so it has a limit.
            let hash = password.hash.as_bytes();
            let good = hash.len() == 60 && hash.starts_with(b"$2") && b"aby".contains(&hash[2]) && hash[3] == b'$' && hash[6] == b'$'
                && password.hash.get(4..6).and_then(|cost| cost.parse::<u8>().ok()).is_some_and(|cost| (4..=12).contains(&cost))
                && hash[7..].iter().all(|b| b.is_ascii_alphanumeric() || b"./".contains(b));
            if !user || !good {
                return Err(problem("question", "`password` is a user without a colon, and a bcrypt hash with a cost of 12 at most."));
            }
        }
        if self.by.as_ref().is_some_and(|by| !(1..=40).contains(&by.len()) || !by.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')) {
            return Err(problem("question", "`by` is a word of a-z, 0-9 and -, with 40 letters at most."));
        }
        if let Some(to) = &mut self.to {
            *to = usable(to)?;
        }
        let text = |text: &str| (1..=8192).contains(&text.len()) && !text.contains(['{', '}']) && !text.chars().any(|c| c.is_control() && !"\n\r\t".contains(c));
        let word = |word: &str| (2..=3).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase());
        if [&self.silent, &self.closed].into_iter().flatten().any(|pages| pages.len() > 10 || !pages.contains_key("en") || !pages.iter().all(|(language, page)| word(language) && text(page))) {
            return Err(problem("question", "`silent` and `closed` are at most 10 pages of 8 KB, by language in two or three letters, with one for `en`, and without { }."));
        }
        let name = |name: &str| (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !KEPT_HEADERS.contains(&name.to_ascii_lowercase().as_str());
        if self.headers.len() > 20 || !self.headers.iter().all(|(key, value)| name(key) && plain(value, 2000)) {
            return Err(problem("question", "At most 20 headers, of letters, digits and hyphens, without { } in them. Some belong to the web server."));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    name: String,
    /// Where the server listens on this machine.
    pub address: IpAddr,
    pub port: u16,
    #[serde(default)]
    options: Options,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    name: String,
}

pub struct Proxy {
    config: ProxyConfig,
    own_names: Vec<String>,
    path: PathBuf,
    names: Mutex<BTreeMap<String, Entry>>,
    /// Ports for names that another program holds, and when that was looked at.
    held: std::sync::Mutex<(Option<Instant>, Vec<u16>)>,
}

/// A name of a machine as the internet knows it: letters, digits and hyphens in at least two parts.
fn usable(name: &str) -> Result<String> {
    let name = name.trim().trim_end_matches('.').to_ascii_lowercase();
    let part = |part: &str| (1..=63).contains(&part.len()) && !part.starts_with('-') && !part.ends_with('-') && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    if name.len() > 253 || !name.contains('.') || !name.split('.').all(part) || name.parse::<IpAddr>().is_ok() || name.rsplit('.').next().is_some_and(|last| last.bytes().all(|b| b.is_ascii_digit())) {
        return Err(problem("name", "This is not a complete name."));
    }
    Ok(name)
}

/// Written beside and moved over, so a crash leaves the old or the new one. Only for the program itself to read.
pub fn save(path: &Path, value: &impl Serialize) -> Result<()> {
    use std::{io::Write, os::unix::fs::OpenOptionsExt};
    let part = path.with_extension("part");
    let _ = std::fs::remove_file(&part);
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&part)?.write_all(&serde_json::to_vec_pretty(value).unwrap_or_default())?;
    Ok(std::fs::rename(&part, path)?)
}

impl Proxy {
    pub fn open(config: ProxyConfig, own_names: Vec<String>, state: &Path) -> Self {
        let path = state.join("proxy.json");
        let all: BTreeMap<String, Value> = std::fs::read(&path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        // One that cannot be read must not take the others with it.
        let names = all.into_iter().filter_map(|(name, entry)| serde_json::from_value(entry).inspect_err(|error| eprintln!("proxy: {name} is left out: {error}")).ok().map(|entry| (name, entry))).collect();
        Self { config, own_names, path, names: Mutex::new(names), held: Default::default() }
    }

    pub fn is_there(&self) -> bool {
        self.config.socket.exists()
    }

    /// For the panel: what this version can do, and how it is set up.
    pub fn offers(&self) -> Value {
        json!({ "certificates": self.config.certificates, "http_port": self.config.http_port, "https_port": self.config.https_port, "options": ["password", "to", "headers", "by", "all", "silent", "closed"], "names_per_server": self.config.names_per_server, "taken": self.held.lock().map(|held| held.1.iter().map(|port| json!({ "port": port })).collect::<Vec<_>>()).unwrap_or_default() })
    }

    /// Which ports for names another program holds: our own Caddy tries to take each one, and says when it cannot. Nothing is
    /// connected to, so no firewall and no other program's log is in it, and what our Caddy holds already is never "another".
    /// Only while no name is switched on: then Caddy holds them for the names. Which program it is, the node cannot know.
    pub async fn look(&self) {
        if !self.is_there() {
            return;
        }
        // Kept until the end, so that no name arrives in between.
        let names = self.names.lock().await;
        let before = self.held.lock().map(|held| held.clone()).unwrap_or_default();
        let mut held = Vec::new();
        if names.is_empty() {
            // A minute for "free". Sooner for "held": somebody may be at it, to stop that program.
            if before.0.is_some_and(|at| at.elapsed() < Duration::from_secs(if before.1.is_empty() { 60 } else { 10 })) {
                return;
            }
            for port in [self.config.http_port, self.config.https_port] {
                let mut only = self.whole(&names);
                only["apps"] = json!({ "http": { "servers": { "look": { "listen": [format!(":{port}")], "automatic_https": { "disable": true } } } } });
                // Any other trouble (no right to the port, no Caddy) is not another program.
                // No answer in time is not "held".
                let tried = tokio::time::timeout(Duration::from_secs(2), self.post(&only)).await;
                if tried.is_ok_and(|answer| answer.is_err_and(|problem| problem.text.contains("address already in use"))) {
                    held.push(port);
                }
            }
            // And back to holding nothing.
            match tokio::time::timeout(Duration::from_secs(2), self.load(&names)).await {
                Ok(Err(problem)) => eprintln!("proxy: {problem}"),
                Err(_) => eprintln!("proxy: Caddy does not answer"),
                Ok(Ok(())) => {}
            }
        }
        if let Ok(mut kept) = self.held.lock() {
            *kept = (names.is_empty().then(Instant::now), held);
        }
    }

    fn whole(&self, names: &BTreeMap<String, Entry>) -> Value {
        let mut whole = json!({ "admin": { "listen": format!("unix/{}|0660", self.config.socket.display()) } });
        // Without names it holds no port, so another web server on this machine is not in its way.
        if names.is_empty() {
            return whole;
        }
        let set = |headers: &BTreeMap<String, String>| headers.iter().map(|(key, value)| (key.clone(), json!([value]))).collect::<serde_json::Map<_, _>>();
        let routes: Vec<Value> = names
            .iter()
            .map(|(name, entry)| {
                let (options, mut handle) = (&entry.options, Vec::new());
                if !options.headers.is_empty() {
                    // Deferred: over what the page itself says.
                    handle.push(json!({ "handler": "headers", "response": { "set": set(&options.headers), "deferred": true } }));
                }
                if let Some(pages) = &options.closed {
                    handle.push(show(pages, 503));
                } else if let Some(to) = &options.to {
                    handle.push(json!({ "handler": "static_response", "status_code": 308, "headers": { "Location": [format!("https://{to}{{http.request.uri}}")] } }));
                } else {
                    let mut page = json!({ "handler": "reverse_proxy", "upstreams": [{ "dial": SocketAddr::new(entry.address, entry.port).to_string() }] });
                    if let Some(password) = &options.password {
                        handle.push(json!({ "handler": "authentication", "providers": { "http_basic": {
                            "accounts": [{ "username": password.user, "password": password.hash }], "hash": { "algorithm": "bcrypt" }, "hash_cache": {}, "realm": name,
                        } } }));
                        // The server behind it does not learn the password.
                        page["headers"] = json!({ "request": { "delete": ["Authorization"] } });
                    }
                    handle.push(page);
                }
                json!({ "match": [{ "host": [name] }], "handle": handle, "terminal": true })
            })
            .collect();
        // Only what this Caddy could not get. What the server itself answers, also a 502, stays as it is.
        let errors: Vec<Value> = names
            .iter()
            .filter_map(|(name, entry)| Some((name, entry.options.silent.as_ref()?, &entry.options.headers)))
            .map(|(name, pages, headers)| json!({ "terminal": true, "match": [{ "host": [name], "expression": "{http.error.status_code} in [502, 503, 504]" }], "handle": [{ "handler": "headers", "response": { "set": set(headers) } }, show(pages, 502)] }))
            .collect();
        whole["apps"] = json!({
            "http": { "http_port": self.config.http_port, "https_port": self.config.https_port, "servers": { "names": { "listen": [format!(":{}", self.config.https_port)], "routes": routes } } },
        });
        if !errors.is_empty() {
            whole["apps"]["http"]["servers"]["names"]["errors"] = json!({ "routes": errors });
        }
        if self.config.certificates == "internal" {
            whole["apps"]["tls"] = json!({ "automation": { "policies": [{ "issuers": [{ "module": "internal" }] }] } });
            whole["apps"]["pki"] = json!({ "certificate_authorities": { "local": { "install_trust": false } } });
        } else if !self.config.email.is_empty() {
            whole["apps"]["tls"] = json!({ "automation": { "policies": [{ "issuers": [{ "module": "acme", "email": self.config.email }] }] } });
        }
        whole
    }

    async fn load(&self, names: &BTreeMap<String, Entry>) -> Result<()> {
        self.post(&self.whole(names)).await
    }

    async fn post(&self, config: &Value) -> Result<()> {
        let stream = tokio::net::UnixStream::connect(&self.config.socket).await.map_err(|error| problem("not_there", format!("Caddy: {error}")))?;
        let answer = client::send(stream, client::local("/load", serde_json::to_vec(config).unwrap_or_default())?).await?;
        let status = answer.status();
        let body = client::small_body(answer, 64 * 1024).await?;
        if status == StatusCode::OK {
            return Ok(());
        }
        let text = serde_json::from_slice::<Value>(&body).ok().and_then(|body| body["error"].as_str().map(str::to_owned)).unwrap_or_else(|| status.to_string());
        Err(problem("proxy", text.rsplit(": ").take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(": ")))
    }

    /// After a start: Caddy may have been away, or its configuration.
    pub async fn load_all(&self) {
        if self.is_there()
            && let Err(problem) = self.load(&*self.names.lock().await).await
        {
            eprintln!("proxy: {problem}");
        }
    }

    /// Names of the panel and this machine, the ones above them, and what the owner said about others.
    fn is_kept(&self, name: &str) -> bool {
        let is = |other: &str| other.eq_ignore_ascii_case(name);
        let below = |name: &str, above: &str| name.len() > above.len() && name.to_ascii_lowercase().ends_with(&format!(".{}", above.to_ascii_lowercase()));
        let allowed = &self.config.allowed_names;
        let named = allowed.iter().any(|other| is(other));
        let mut kept = self.config.kept_names.iter().chain(&self.own_names);
        kept.any(|kept| is(kept) || (below(kept, name) && !named)) || !(allowed.is_empty() || named || allowed.iter().filter_map(|other| other.strip_prefix("*.")).any(|above| below(name, above)))
    }

    pub async fn set(&self, server: &str, wanted: &Set) -> Result<Value> {
        let name = usable(&wanted.name)?;
        if self.is_kept(&name) {
            return Err(problem("name_kept", "This name is kept by the owner of the machine."));
        }
        // Only to this machine: with any other address this would be a door into the owner's network.
        if wanted.port < 1024 || self.config.kept_ports.contains(&wanted.port) || !is_this_machine(wanted.address) {
            return Err(problem("port_kept", "A name may not lead there."));
        }
        let mut options = wanted.options.clone();
        options.check()?;
        let mut names = self.names.lock().await;
        if names.get(&name).is_some_and(|entry| entry.server != server) {
            return Err(problem("name_taken", "This name belongs to another server."));
        }
        if names.iter().filter(|(other, entry)| entry.server == server && **other != name).count() >= self.config.names_per_server {
            return Err(problem("names_many", "This server has as many names as this machine allows."));
        }
        if let Some(to) = &options.to {
            // One step only, so nobody is sent in circles.
            if *to == name || names.get(to).is_none_or(|entry| entry.server != server || entry.options.to.is_some()) {
                return Err(problem("not_found", "`to` is another name of this server that leads to a port."));
            }
            free(&names, &name)?;
        }
        let mut new = names.clone();
        new.insert(name.clone(), Entry { server: server.to_owned(), address: wanted.address, port: wanted.port, options });
        if new.len() > MOST {
            return Err(problem("too_many", "Too many names on this node."));
        }
        if new.values().map(|entry| entry.options.bytes()).sum::<usize>() > MOST_PAGES {
            return Err(problem("too_big", "The pages of all names on this node are too big together."));
        }
        // Only what Caddy took is kept.
        self.load(&new).await?;
        save(&self.path, &new)?;
        *names = new;
        Ok(json!({ "name": name }))
    }

    pub async fn remove(&self, server: &str, wanted: &Remove) -> Result<Value> {
        let name = wanted.name.trim().to_ascii_lowercase();
        let mut names = self.names.lock().await;
        if names.get(&name).is_none_or(|entry| entry.server != server) {
            return Err(problem("not_found", "This server has no such name."));
        }
        free(&names, &name)?;
        let mut new = names.clone();
        new.remove(&name);
        self.load(&new).await?;
        save(&self.path, &new)?;
        *names = new;
        Ok(json!({}))
    }

    /// Every name on this machine and whose it is, also of servers that are gone. Whether they work is not looked at.
    pub async fn all(&self) -> Value {
        let names = self.names.lock().await;
        let one = |(name, entry): (&String, &Entry)| json!({
            "name": name, "server": entry.server, "address": entry.address, "port": entry.port,
            "to": entry.options.to, "password": entry.options.password.is_some(), "headers": entry.options.headers, "by": entry.options.by,
            "silent": entry.options.silent.is_some(), "closed": entry.options.closed.is_some(),
        });
        let all = few(names.iter().map(one).collect(), MOST);
        json!({ "names": all.items, "more": all.more })
    }

    /// The names of a server, whether they work with a certificate now, and where the internet says they lead.
    pub async fn list(&self, server: &str) -> Result<Value> {
        let mine: Vec<(String, Entry)> = self.names.lock().await.iter().filter(|(_, entry)| entry.server == server).map(|(name, entry)| (name.clone(), entry.clone())).collect();
        let asked = mine.into_iter().take(50).map(|(name, entry)| async move {
            let (shown, leads) = tokio::join!(self.shown(&name), tokio::time::timeout(Duration::from_secs(3), tokio::net::lookup_host((name.as_str(), 443))));
            let leads: Vec<IpAddr> = leads.ok().and_then(std::result::Result::ok).map(|all| all.take(MOST_ADDRESSES).map(|address| address.ip()).collect()).unwrap_or_default();
            let (until, issuer) = shown.clone().flatten().unzip();
            json!({
                "name": name, "address": entry.address, "port": entry.port, "ready": shown.is_some(), "leads_to": leads, "until": until, "issuer": issuer,
                "to": entry.options.to, "password": entry.options.password.is_some(), "headers": entry.options.headers, "by": entry.options.by,
            "silent": entry.options.silent.is_some(), "closed": entry.options.closed.is_some(),
            })
        });
        Ok(json!({ "names": futures_util::future::join_all(asked).await }))
    }

    /// Does Caddy show a certificate for this name that browsers accept (or, with `internal`, any)? Then until when, and whose.
    async fn shown(&self, name: &str) -> Option<Option<(i64, String)>> {
        let mut tls = client::trusted();
        if self.config.certificates == "internal" {
            tls = any(tls);
        }
        let shake = async {
            let stream = tokio::net::TcpStream::connect(("127.0.0.1", self.config.https_port)).await.ok()?;
            tokio_rustls::TlsConnector::from(Arc::new(tls)).connect(client::server_name(name).ok()?, stream).await.ok()
        };
        let stream = tokio::time::timeout(Duration::from_secs(3), shake).await.ok()??;
        Some(stream.get_ref().1.peer_certificates().and_then(<[_]>::first).and_then(|bytes| about(bytes)))
    }

    /// Names of servers that are gone from this node.
    pub async fn tidy(&self, volumes: &Path) {
        let mut names = self.names.lock().await;
        let mut new = names.clone();
        new.retain(|_, entry| is_uuid(&entry.server) && volumes.join(&entry.server).exists());
        if new.len() < names.len() && self.load(&new).await.is_ok() && save(&self.path, &new).is_ok() {
            *names = new;
        }
    }
}

/// The socket that listens on this port, out of the tables of Linux, on whatever address: any of them is in the way.
/// Somebody is sent to this name by another one.
fn free(names: &BTreeMap<String, Entry>, name: &str) -> Result<()> {
    match names.iter().find(|(_, entry)| entry.options.to.as_deref() == Some(name)) {
        Some((other, _)) => Err(problem("name_used", other.clone())),
        None => Ok(()),
    }
}

/// The end of a certificate and who made it.
fn about(bytes: &[u8]) -> Option<(i64, String)> {
    let (_, certificate) = x509_parser::parse_x509_certificate(bytes).ok()?;
    let issuer = certificate.issuer();
    let name = [issuer.iter_organization().next(), issuer.iter_common_name().next()].into_iter().flatten().filter_map(|part| part.as_str().ok()).collect::<Vec<_>>().join(" ");
    Some((certificate.validity().not_after.timestamp(), name.chars().take(200).collect()))
}

/// Only to see whether something answers with a certificate for a name on this very machine. Nothing is sent.
pub fn any(mut config: ClientConfig) -> ClientConfig {
    #[derive(Debug)]
    struct Any;
    impl ServerCertVerifier for Any {
        fn verify_server_cert(&self, _: &CertificateDer<'_>, _: &[CertificateDer<'_>], _: &ServerName<'_>, _: &[u8], _: UnixTime) -> std::result::Result<ServerCertVerified, rustls::Error> {
            Ok(ServerCertVerified::assertion())
        }
        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
            Ok(HandshakeSignatureValid::assertion())
        }
        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![SignatureScheme::ECDSA_NISTP256_SHA256, SignatureScheme::ECDSA_NISTP384_SHA384, SignatureScheme::ED25519, SignatureScheme::RSA_PSS_SHA256]
        }
    }
    config.dangerous().set_certificate_verifier(Arc::new(Any));
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Caddy that cannot take 443 and may not take 80, and keeps what it was told.
    fn caddy(socket: PathBuf) -> std::sync::Arc<std::sync::Mutex<Vec<String>>> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let told = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let kept = told.clone();
        let listener = tokio::net::UnixListener::bind(socket).unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let (mut read, mut part) = (Vec::new(), [0; 4096]);
                while let Ok(n @ 1..) = stream.read(&mut part).await {
                    read.extend_from_slice(&part[..n]);
                    // The configuration is one JSON value: whole when it parses.
                    let body = read.windows(4).position(|end| end == b"\r\n\r\n").map(|at| &read[at + 4..]);
                    if body.is_some_and(|body| serde_json::from_slice::<Value>(body).is_ok()) {
                        break;
                    }
                }
                let said = String::from_utf8_lossy(&read).into_owned();
                let why = if said.contains(r#"[":443"]"#) { Some("listening on :443: listen tcp :443: bind: address already in use") } else if said.contains(r#"[":80"]"#) { Some("listen tcp :80: bind: permission denied") } else { None };
                kept.lock().unwrap().push(said);
                let (status, body) = why.map_or(("200 OK", String::new()), |why| ("400 Bad Request", json!({ "error": why }).to_string()));
                let _ = stream.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
            }
        });
        told
    }

    #[tokio::test]
    async fn ports_somebody_else_holds() {
        let folder = tempfile::tempdir().unwrap();
        let config = ProxyConfig { http_port: 80, https_port: 443, socket: folder.path().join("admin.sock"), ..ProxyConfig::default() };
        let told = caddy(config.socket.clone());
        let proxy = Proxy::open(config, vec![], folder.path());
        proxy.look().await;
        // Only what is in use counts, not what may not be taken.
        assert_eq!(proxy.offers()["taken"], json!([{ "port": 443 }]));
        // Two tries, and back to a configuration that holds nothing.
        assert_eq!(told.lock().unwrap().len(), 3);
        assert!(!told.lock().unwrap()[2].contains("apps"));
        // Asked again at once: no third look into anybody's log.
        proxy.look().await;
        assert_eq!(told.lock().unwrap().len(), 3);
        // With a name switched on the web server holds the ports itself: that is nothing to report.
        proxy.names.try_lock().unwrap().insert("a.example.com".into(), Entry { server: "one".into(), address: [127, 0, 0, 1].into(), port: 8100, options: Options::default() });
        proxy.look().await;
        assert_eq!(proxy.offers()["taken"], json!([]));
        assert_eq!(told.lock().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn no_answer_is_not_held() {
        let folder = tempfile::tempdir().unwrap();
        let config = ProxyConfig { socket: folder.path().join("admin.sock"), ..ProxyConfig::default() };
        // Takes the question and never answers.
        let _silent = tokio::net::UnixListener::bind(&config.socket).unwrap();
        let proxy = Proxy::open(config, vec![], folder.path());
        let started = Instant::now();
        proxy.look().await;
        assert_eq!(proxy.offers()["taken"], json!([]));
        assert!(started.elapsed() < Duration::from_secs(8));
    }

    #[test]
    fn names() {
        for good in ["map.example.com", "MAP.Example.com.", "xn--mnchen-3ya.example", "a-b.c1"] {
            assert!(usable(good).is_ok(), "{good}");
        }
        for bad in ["", "localhost", "*.example.com", "a..b", "-a.example", "a.example/x", "a.example:80", "10.0.0.1", "{env.HOME}.example", "a b.example", "1.2.3.4.5"] {
            assert!(usable(bad).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn who_may_lead_where() {
        let folder = tempfile::tempdir().unwrap();
        let config = ProxyConfig { kept_names: vec!["panel.example.com".into()], kept_ports: vec![8080], socket: folder.path().join("no"), ..ProxyConfig::default() };
        let proxy = Proxy::open(config, vec!["node.example.com".into()], folder.path());
        proxy.names.lock().await.insert("a.example.com".into(), Entry { server: "one".into(), address: [127, 0, 0, 1].into(), port: 8100, options: Options::default() });
        let set = |name: &str, address: [u8; 4], port| Set { name: name.into(), address: address.into(), port, options: Options::default() };
        for (wanted, code) in [
            (set("Panel.example.com", [127, 0, 0, 1], 8100), "name_kept"),
            (set("node.example.com", [127, 0, 0, 1], 8100), "name_kept"),
            // Above the panel: whoever has that name could speak for it.
            (set("example.com", [127, 0, 0, 1], 8100), "name_kept"),
            (set("b.example.com", [127, 0, 0, 1], 8080), "port_kept"),
            (set("b.example.com", [127, 0, 0, 1], 22), "port_kept"),
            (set("b.example.com", [169, 254, 169, 254], 8100), "port_kept"),
            (set("a.example.com", [127, 0, 0, 1], 8100), "name_taken"),
            (set("b.example.com", [127, 0, 0, 1], 8100), "not_there"),
        ] {
            assert_eq!(proxy.set("two", &wanted).await.unwrap_err().code, code, "{wanted:?}");
        }
        assert_eq!(proxy.remove("two", &Remove { name: "a.example.com".into() }).await.unwrap_err().code, "not_found");
        assert_eq!(proxy.names.lock().await.len(), 1, "nothing is kept that Caddy did not take");
        assert!(proxy.whole(&BTreeMap::new())["apps"].is_null());
        let kept = |allowed: &[&str], name: &str| Proxy::open(ProxyConfig { allowed_names: allowed.iter().map(ToString::to_string).collect(), kept_names: vec!["panel.example.com".into()], ..ProxyConfig::default() }, vec![], folder.path()).is_kept(name);
        assert!(!kept(&[], "play.example.com") && !kept(&[], "map.panel.example.com") && !kept(&[], "ample.com") && kept(&[], "example.com"));
        assert!(!kept(&["*.games.example"], "a.games.example") && !kept(&["*.games.example"], "a.b.games.example"));
        assert!(kept(&["*.games.example"], "games.example") && kept(&["*.games.example"], "evilgames.example") && kept(&["*.games.example"], "a.example.net"));
        assert!(!kept(&["example.com"], "example.com") && kept(&["panel.example.com"], "panel.example.com") && kept(&["*.example.com"], "panel.example.com"));
    }

    #[tokio::test]
    async fn so_many_and_by_whom() {
        let folder = tempfile::tempdir().unwrap();
        let config = ProxyConfig { names_per_server: 1, socket: folder.path().join("no"), ..ProxyConfig::default() };
        let proxy = Proxy::open(config, vec![], folder.path());
        let by = |by: Option<&str>| Options { by: by.map(Into::into), ..Options::default() };
        proxy.names.lock().await.insert("a.example".into(), Entry { server: "one".into(), address: [127, 0, 0, 1].into(), port: 8100, options: by(Some("proxy")) });
        let set = |name: &str| Set { name: name.into(), address: [127, 0, 0, 1].into(), port: 8100, options: by(None) };
        assert_eq!(proxy.set("one", &set("b.example")).await.unwrap_err().code, "names_many");
        assert_eq!(proxy.set("one", &set("a.example")).await.unwrap_err().code, "not_there", "its own one may change");
        assert_eq!(proxy.set("two", &set("b.example")).await.unwrap_err().code, "not_there");
        let all = proxy.all().await;
        assert_eq!((&all["names"][0]["server"], &all["names"][0]["by"]), (&json!("one"), &json!("proxy")));
        assert!(by(Some("proxy-2")).check().is_ok() && by(Some("A")).check().is_err() && by(Some("")).check().is_err());
    }

    #[test]
    fn options() {
        let hash = format!("$2y$10${}", "a".repeat(53));
        let check = |options: Value| serde_json::from_value::<Options>(options).map_err(|error| error.to_string()).and_then(|mut options| options.check().map(|()| options).map_err(|problem| problem.text));
        let good = check(json!({ "password": { "user": "map", "hash": hash }, "headers": { "X-Frame-Options": "SAMEORIGIN" } })).unwrap();
        assert!(!format!("{good:?}").contains("$2y"));
        for bad in [
            json!({ "password": { "user": "a:b", "hash": hash } }),
            json!({ "password": { "user": "{env.HOME}", "hash": hash } }),
            json!({ "password": { "user": "a", "hash": "plain" } }),
            json!({ "password": { "user": "a", "hash": hash.replace("$10$", "$31$") } }),
            json!({ "password": { "user": "a", "hash": hash.replace("aa", "{}") } }),
            json!({ "headers": { "X-Key": "{env.HOME}" } }),
            json!({ "headers": { "X-Key": "a\r\nSet-Cookie: b" } }),
            json!({ "headers": { "X Key": "a" } }),
            json!({ "headers": { "Transfer-Encoding": "a" } }),
            json!({ "to": "a.example/{env.HOME}" }),
            json!({ "silent": { "en": "{env.HOME}" } }),
            json!({ "silent": { "de": "no English" } }),
            json!({ "closed": { "en": "a", "a|b": "a" } }),
            json!({ "closed": { "en": "a".repeat(8193) } }),
        ] {
            assert!(check(bad.clone()).is_err(), "{bad}");
        }
        let closed = check(json!({ "closed": { "ar": "مغلق", "en": "closed\n" }, "silent": { "en": "off" } })).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let whole = Proxy::open(ProxyConfig::default(), vec![], folder.path()).whole(&BTreeMap::from([("a.example".into(), Entry { server: "one".into(), address: [127, 0, 0, 1].into(), port: 8100, options: closed })]));
        let server = &whole["apps"]["http"]["servers"]["names"];
        assert!(!server.to_string().contains("reverse_proxy"), "the server is never asked");
        assert_eq!(server["routes"][0]["handle"][0]["routes"][1]["handle"][0]["body"], "closed\n", "English comes last");
        assert_eq!(server["errors"]["routes"][0]["handle"][1]["routes"][0]["handle"][0]["status_code"], 502);
        assert!(check(json!({ "headers": (0..21).map(|n| (format!("X-{n}"), json!("a"))).collect::<serde_json::Map<_, _>>() })).is_err());
    }

    #[tokio::test]
    async fn names_that_lead_to_names() {
        let folder = tempfile::tempdir().unwrap();
        let proxy = Proxy::open(ProxyConfig { socket: folder.path().join("no"), ..ProxyConfig::default() }, vec![], folder.path());
        let entry = |server: &str, to: Option<&str>| Entry { server: server.into(), address: [127, 0, 0, 1].into(), port: 8100, options: Options { to: to.map(Into::into), ..Options::default() } };
        proxy.names.lock().await.extend([("a.example".into(), entry("one", None)), ("www.a.example".into(), entry("one", Some("a.example"))), ("b.example".into(), entry("two", None))]);
        let set = |name: &str, to: &str| Set { name: name.into(), address: [127, 0, 0, 1].into(), port: 8100, options: Options { to: Some(to.into()), ..Options::default() } };
        for (name, to, code) in [
            ("c.example", "C.example", "not_found"),
            ("c.example", "b.example", "not_found"),
            ("c.example", "www.a.example", "not_found"),
            ("c.example", "elsewhere.example", "not_found"),
            ("a.example", "b.example", "not_found"),
            ("c.example", "a.example", "not_there"),
        ] {
            assert_eq!(proxy.set("one", &set(name, to)).await.unwrap_err().code, code, "{name} to {to}");
        }
        assert_eq!(proxy.remove("one", &Remove { name: "a.example".into() }).await.unwrap_err().code, "name_used");
        let kept = serde_json::to_value(entry("one", None)).unwrap();
        assert_eq!(kept, json!({ "server": "one", "address": "127.0.0.1", "port": 8100 }), "an old file still fits");
        assert_eq!(serde_json::from_value::<Entry>(kept).unwrap(), entry("one", None));
        let whole = proxy.whole(&*proxy.names.lock().await).to_string();
        assert!(whole.contains("https://a.example{http.request.uri}"));
    }
}
