//! An answer in Minecraft's server list while a server is off.
//!
//! The port of the server itself is never touched: Docker takes it when Wings starts the container, and Wings also starts
//! servers without asking anybody (after a crash, or from the console). Whoever sits on that port makes such a start fail.
//! So this is a door of its own, on a port the owner of the machine set aside: while the server runs it hands every
//! connection through, and while it does not it answers by itself.
use crate::{
    auth::is_uuid,
    client,
    outside::{is_this_machine, neighbours},
    problem::{Result, problem},
    proxy::save,
    waiting::Waiting,
    tls::Identity,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt, ReadBuf},
    net::{TcpListener, TcpStream},
    sync::{Mutex, Semaphore},
    task::JoinHandle,
};

const AT_ONCE: usize = 1024;
/// Besides those, each door has a few of its own, so that nobody can close all of them by filling one.
const OWN: usize = 16;
/// Who has not said yet what they want sits here, for all doors together. When it is full, who sat there longest goes: the
/// game says it at once.
const SILENT: usize = 512;
const UNTIL_WISH: Duration = Duration::from_secs(3);
/// From one address (or a /64), over all doors. A house or a school may share one.
const PER_ADDRESS: usize = 40;
/// The game says something every few seconds, in both directions.
const IDLE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 180 });

/// What a closed door says.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Answer {
    /// What the server list shows. Colours as usual with the section sign.
    #[serde(default)]
    text: String,
    /// The whole answer for the list instead of `text`.
    #[serde(default)]
    about: Option<About>,
    /// What somebody reads who tries to join: text, or a text component of the game.
    #[serde(default)]
    refusal: Value,
    /// A PNG of 64 by 64, in base64.
    #[serde(default)]
    icon: Option<String>,
    /// Everything else is a mistake of the caller.
    #[serde(flatten, skip_serializing)]
    unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct About {
    /// A text component of the game.
    description: Value,
    #[serde(default)]
    version: Option<Version>,
    #[serde(default)]
    players: Players,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Version {
    name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Players {
    online: u32,
    max: u32,
    sample: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Door {
    /// The port people connect to, one of those set aside.
    port: u16,
    /// Where the server listens on this machine.
    pub address: IpAddr,
    pub to: u16,
    #[serde(flatten)]
    answer: Answer,
    /// Ask the panel for a fresh answer while the server is off.
    #[serde(default)]
    ask: bool,
    /// Tell the server the real address of a player (PROXY protocol). It has to be switched on there, too.
    #[serde(default)]
    real_address: bool,
    /// Who may join, when only some may. Nobody else is worth a question to the panel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    names: Option<Vec<String>>,
    /// What everybody else reads who tries, like `refusal`. Without it: `refusal`.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    stranger: Value,
}

/// Names of one door.
const MOST_NAMES: usize = 5000;

fn is_name(name: &[u8]) -> bool {
    (1..=16).contains(&name.len()) && name.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remove {
    port: u16,
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    server: String,
    door: Door,
}

struct Open {
    entry: Entry,
    task: JoinHandle<()>,
}

pub struct Doors {
    path: PathBuf,
    /// First and last port that were set aside.
    ports: Option<(u16, u16)>,
    open: Mutex<BTreeMap<u16, Open>>,
    turns: Arc<Semaphore>,
    silent: Arc<Waiting>,
    guests: Arc<Guests>,
    asker: Arc<Asker>,
}

/// How many connections each address has.
#[derive(Default)]
struct Guests(std::sync::Mutex<HashMap<IpAddr, usize>>);

struct Guest(Arc<Guests>, IpAddr);

impl Guests {
    fn enter(self: &Arc<Self>, from: IpAddr) -> Option<Guest> {
        let from = neighbours(from.to_canonical());
        let mut all = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = all.entry(from).or_default();
        if *count >= PER_ADDRESS {
            return None;
        }
        *count += 1;
        Some(Guest(self.clone(), from))
    }
}

impl Drop for Guest {
    fn drop(&mut self) {
        let mut all = self.0.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(count) = all.get_mut(&self.1) {
            *count -= 1;
            if *count == 0 {
                all.remove(&self.1);
            }
        }
    }
}

impl Answer {
    fn check(&self) -> Result<()> {
        let wrong = |text: &str| Err(problem("question", text));
        if let Some(name) = self.unknown.keys().next() {
            return wrong(&format!("There is no {name}."));
        }
        if self.text.chars().count() > 300 || (self.text.is_empty() && self.about.is_none()) {
            return wrong("The text has 1 to 300 characters.");
        }
        let component = |value: &Value| value.is_object() && value.to_string().len() <= 8192;
        let refusal = match &self.refusal {
            Value::Null => true,
            Value::String(text) => text.chars().count() <= 300,
            other => component(other),
        };
        if !refusal {
            return wrong("The refusal is a text of 300 characters at most, or a text component of 8 KB at most.");
        }
        if let Some(about) = &self.about {
            let short = |text: &String| text.chars().count() <= 100;
            if !component(&about.description) || !about.version.iter().all(|version| short(&version.name)) || about.players.sample.len() > 12 || !about.players.sample.iter().all(short) {
                return wrong("The description is a text component of 8 KB at most, with 12 lines of 100 characters at most.");
            }
            if about.players.online > i32::MAX.cast_unsigned() || about.players.max > i32::MAX.cast_unsigned() {
                return wrong("So many players do not fit.");
            }
        }
        if let Some(icon) = &self.icon {
            let picture = STANDARD.decode(icon).ok().filter(|bytes| bytes.len() <= 16 * 1024);
            // Signature, then the first part of a PNG, which holds its size.
            let fits = picture.is_some_and(|bytes| bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.get(12..24) == Some(b"IHDR\0\0\0\x40\0\0\0\x40"));
            if !fits {
                return Err(problem("icon", "The picture has to be a PNG of 64 by 64, 16 KB at most."));
            }
        }
        // The game takes 32767 characters.
        if self.list(i32::MAX).to_string().len() > 32_000 {
            return wrong("The whole answer has more than 32000 bytes.");
        }
        Ok(())
    }

    /// `protocol` is the version of whoever asks, so that nobody is told to update.
    fn list(&self, protocol: i32) -> Value {
        let mut whole = match &self.about {
            None => json!({ "version": { "name": "", "protocol": protocol }, "players": { "max": 0, "online": 0 }, "description": { "text": self.text } }),
            Some(about) => {
                let sample: Vec<Value> = about.players.sample.iter().map(|line| json!({ "name": line, "id": "00000000-0000-0000-0000-000000000000" })).collect();
                // The game shows the name of a version only when its number is another one.
                let version = about.version.as_ref().map_or_else(|| json!({ "name": "", "protocol": protocol }), |version| json!({ "name": version.name, "protocol": -1 }));
                json!({ "version": version, "players": { "max": about.players.max, "online": about.players.online, "sample": sample }, "description": about.description })
            }
        };
        if let Some(icon) = &self.icon {
            whole["favicon"] = json!(format!("data:image/png;base64,{icon}"));
        }
        whole
    }

    /// One packet of the old kind: FF, how many signs, and the text in UTF-16. It knows no components.
    fn old_list(&self, short: bool) -> Vec<u8> {
        fn plain(value: &Value, into: &mut String) {
            match value {
                Value::String(text) => into.push_str(text),
                Value::Array(parts) => parts.iter().for_each(|part| plain(part, into)),
                Value::Object(all) => [all.get("text"), all.get("extra")].into_iter().flatten().for_each(|part| plain(part, into)),
                _ => {}
            }
        }
        let mut text = String::new();
        plain(&self.about.as_ref().map_or_else(|| json!(self.text), |about| about.description.clone()), &mut text);
        let text: String = text.replace(['\n', '\0'], " ").chars().take(200).collect();
        let (online, max) = self.about.as_ref().map_or((0, 0), |about| (about.players.online, about.players.max));
        // The number 127 is no version of the game, so it shows the name instead of a wrong promise.
        let version = self.about.as_ref().and_then(|about| about.version.as_ref()).map_or("", |version| &version.name).replace('\0', " ");
        let whole = if short { format!("{}\u{a7}{online}\u{a7}{max}", text.replace('\u{a7}', "")) } else { format!("\u{a7}1\0127\0{version}\0{text}\0{online}\0{max}") };
        let signs: Vec<u16> = whole.encode_utf16().collect();
        let mut bytes = vec![0xff];
        bytes.extend(u16::try_from(signs.len()).unwrap_or(0).to_be_bytes());
        bytes.extend(signs.iter().flat_map(|sign| sign.to_be_bytes()));
        bytes
    }

    fn refusal(&self) -> Value {
        match (&self.refusal, &self.about) {
            (Value::String(text), _) if !text.is_empty() => json!({ "text": text }),
            (component @ Value::Object(_), _) => component.clone(),
            (_, Some(about)) => about.description.clone(),
            _ => json!({ "text": self.text }),
        }
    }
}

/// How fresh an answer of the panel stays, and how long nobody asks again after a failure.
const FRESH: Duration = Duration::from_secs(10);

/// Asks the panel. How often, each door limits by itself: people who search the internet for servers knock at every door all day.
pub struct Asker {
    panel: String,
    node: String,
    identity: Arc<Identity>,
}

/// What one door has asked lately because of people who want to join. Only for this door, so no other one waits for it.
#[derive(Default)]
struct Joins {
    /// When this second began, and how many questions it had.
    second: Option<(Instant, u32)>,
    addresses: HashMap<IpAddr, Instant>,
    names: HashMap<String, Instant>,
}

const JOINS_A_SECOND: u32 = 3;
const REST_OF_ADDRESS: Duration = Duration::from_secs(10);
/// Short: anybody can write any name, also the one of a friend.
const REST_OF_NAME: Duration = Duration::from_secs(2);

impl Joins {
    /// Who asked too often waits alone. Only what is really asked counts for the door.
    fn may(&mut self, name: &str, address: IpAddr) -> bool {
        let (now, name, address) = (Instant::now(), name.to_ascii_lowercase(), neighbours(address));
        self.addresses.retain(|_, last| now.duration_since(*last) < REST_OF_ADDRESS);
        self.names.retain(|_, last| now.duration_since(*last) < REST_OF_NAME);
        if self.addresses.contains_key(&address) || self.names.contains_key(&name) {
            return false;
        }
        let (since, count) = self.second.filter(|(since, _)| now.duration_since(*since) < Duration::from_secs(1)).unwrap_or((now, 0));
        if count >= JOINS_A_SECOND {
            return false;
        }
        self.second = Some((since, count + 1));
        self.addresses.insert(address, now);
        self.names.insert(name, now);
        true
    }
}

impl Asker {
    pub fn new(panel: String, node: String, identity: Arc<Identity>) -> Self {
        Self { panel, node, identity }
    }

    /// None: the panel has nothing of its own to say. The question is signed with the key the panel knows from the pairing.
    async fn ask(&self, entry: &Entry, join: Option<(&str, IpAddr)>) -> Result<Option<Answer>> {
        #[derive(Deserialize)]
        struct Said {
            answer: Option<Answer>,
        }
        let question = json!({
            "node": self.node, "server": entry.server, "port": entry.door.port,
            "kind": if join.is_some() { "join" } else { "list" }, "name": join.map(|(name, _)| name), "address": join.map(|(_, address)| address),
        });
        // A panel under load can take seconds. Who is joining waits that long: the panel starts the server for them all the same,
        // and "it is off" would be the wrong thing to read then. The server list does not wait.
        let limit = Duration::from_secs(if join.is_some() { 10 } else { 2 });
        let (status, answer) = client::ask_panel(&self.panel, &self.identity, "door", question, limit).await?;
        if status != 200 {
            return Err(problem("panel", format!("The panel answered {status}.")));
        }
        let said: Said = serde_json::from_slice(&answer).map_err(|error| problem("panel", error.to_string()))?;
        said.answer.iter().try_for_each(Answer::check)?;
        Ok(said.answer)
    }
}

/// What stands behind an open port.
struct Behind {
    entry: Entry,
    asker: Arc<Asker>,
    /// The last word of the panel; nothing in it means the stored answer.
    last: Mutex<Option<(Instant, Option<Answer>)>>,
    asking: Mutex<()>,
    joins: std::sync::Mutex<Joins>,
    /// `names` of the door in small letters.
    names: Option<HashSet<String>>,
}

impl Behind {
    fn new(entry: Entry, asker: Arc<Asker>) -> Self {
        let names = entry.door.names.as_ref().map(|names| names.iter().map(|name| name.to_ascii_lowercase()).collect());
        Self { entry, asker, last: Mutex::default(), asking: Mutex::default(), joins: std::sync::Mutex::default(), names }
    }

    /// The last answer while it is fresh, else the stored one.
    async fn known(&self) -> (bool, Answer) {
        let last = self.last.lock().await.clone().filter(|(when, _)| when.elapsed() < FRESH);
        (last.is_some(), last.and_then(|(_, answer)| answer).unwrap_or_else(|| self.entry.door.answer.clone()))
    }

    async fn ask(&self, join: Option<(&str, IpAddr)>) -> Option<Answer> {
        self.asker.ask(&self.entry, join).await.unwrap_or_else(|problem| {
            eprintln!("motd {}: {problem}", self.entry.door.port);
            None
        })
    }

    async fn for_list(&self) -> Answer {
        if self.entry.door.ask
            && !self.known().await.0
            && let Ok(_one) = self.asking.try_lock()
        {
            let answer = self.ask(None).await;
            *self.last.lock().await = Some((Instant::now(), answer));
        }
        self.known().await.1
    }

    /// What somebody reads who tries to join. An answer of the panel to that is for this one person: it may hold the name, so
    /// it is never kept or shown to anybody else.
    async fn for_join(&self, name: Option<&str>, from: IpAddr) -> Value {
        if self.names.as_ref().is_some_and(|names| !name.is_some_and(|name| names.contains(&name.to_ascii_lowercase()))) {
            let door = &self.entry.door;
            return Answer { refusal: if door.stranger.is_null() { door.answer.refusal.clone() } else { door.stranger.clone() }, ..door.answer.clone() }.refusal();
        }
        if let Some(name) = name
            && self.entry.door.ask
            && self.joins.lock().unwrap_or_else(std::sync::PoisonError::into_inner).may(name, from)
            && let Some(answer) = self.ask(Some((name, from))).await
        {
            return answer.refusal();
        }
        self.known().await.1.refusal()
    }
}

impl Doors {
    pub async fn open(state: &Path, ports: Option<(u16, u16)>, asker: Asker) -> Self {
        let doors = Self { path: state.join("motd.json"), ports, open: Mutex::default(), turns: Arc::new(Semaphore::new(AT_ONCE)), silent: Waiting::new(SILENT, PER_ADDRESS), guests: Arc::default(), asker: Arc::new(asker) };
        let old: Vec<Value> = std::fs::read(&doors.path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        for entry in old {
            // One that cannot be read must not take the others with it.
            let entry: Entry = match serde_json::from_value(entry) {
                Ok(entry) => entry,
                Err(error) => {
                    eprintln!("motd: one entry of motd.json is left out: {error}");
                    continue;
                }
            };
            let port = entry.door.port;
            match doors.listen(entry).await {
                Ok(open) => drop(doors.open.lock().await.insert(port, open)),
                Err(problem) => eprintln!("motd {port}: {problem}"),
            }
        }
        doors
    }

    pub fn is_there(&self) -> bool {
        self.ports.is_some()
    }

    /// How many of the ports set aside are in use.
    pub async fn used(&self) -> usize {
        self.open.lock().await.len()
    }

    async fn listen(&self, entry: Entry) -> Result<Open> {
        let port = entry.door.port;
        if self.ports.is_none() {
            return Err(problem("port_kept", "The owner of the machine set no ports aside for this.").exactly("no_ports"));
        }
        if !self.ports.is_some_and(|(first, last)| (first..=last).contains(&port)) {
            return Err(problem("port_kept", "This port was not set aside for this."));
        }
        // Both kinds of addresses where the machine has both.
        let listener = match TcpListener::bind(("::", port)).await {
            Ok(listener) => listener,
            Err(_) => TcpListener::bind(("0.0.0.0", port)).await.map_err(|_| problem("port_taken", "Something else is already on this port."))?,
        };
        let (door, turns) = (Arc::new(Behind::new(entry.clone(), self.asker.clone())), self.turns.clone());
        let (guests, silent, own) = (self.guests.clone(), self.silent.clone(), Arc::new(Semaphore::new(OWN)));
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, from)) = listener.accept().await else {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                };
                let (door, guests, own, turns, seat) = (door.clone(), guests.clone(), own.clone(), turns.clone(), silent.enter(from.ip()));
                tokio::spawn(async move {
                    let (seat, mut told) = seat;
                    let _ = stream.set_nodelay(true);
                    let mut heard = Heard { stream, said: Vec::new() };
                    let wish = tokio::select! {
                        wish = tokio::time::timeout(UNTIL_WISH, wish(&mut heard)) => wish,
                        _ = &mut told => return,
                    };
                    let Ok(Ok(wish)) = wish else { return };
                    drop(seat);
                    let Some(_guest) = guests.enter(from.ip()) else { return };
                    let Ok(_turn) = own.try_acquire_owned().or_else(|_| turns.try_acquire_owned()) else { return };
                    let _ = serve(heard, wish, from, &door).await;
                });
            }
        });
        Ok(Open { entry, task })
    }

    fn save(&self, open: &BTreeMap<u16, Open>) -> Result<()> {
        save(&self.path, &open.values().map(|open| &open.entry).collect::<Vec<_>>())
    }

    pub async fn set(&self, server: &str, door: Door) -> Result<Value> {
        door.answer.check()?;
        Answer { refusal: door.stranger.clone(), ..door.answer.clone() }.check()?;
        if door.names.as_ref().is_some_and(|names| names.len() > MOST_NAMES || !names.iter().all(|name| is_name(name.as_bytes()))) {
            return Err(problem("question", "`names` are at most 5000 names of players, of letters, digits and _."));
        }
        if door.to < 1024 || door.to == door.port || !is_this_machine(door.address) {
            return Err(problem("port_kept", "This may not lead there."));
        }
        let mut open = self.open.lock().await;
        if let Some(old) = open.get(&door.port) {
            if old.entry.server != server {
                return Err(problem("port_taken", "This port belongs to another server."));
            }
            // The listener has to let go before the new one can take the port. Connections that run stay.
            old.task.abort();
            while !old.task.is_finished() {
                tokio::task::yield_now().await;
            }
        }
        let port = door.port;
        open.remove(&port);
        let new = self.listen(Entry { server: server.to_owned(), door }).await?;
        open.insert(port, new);
        self.save(&open)?;
        Ok(json!({ "port": port }))
    }

    pub async fn remove(&self, server: &str, wanted: &Remove) -> Result<Value> {
        let mut open = self.open.lock().await;
        if open.get(&wanted.port).is_none_or(|open| open.entry.server != server) {
            return Err(problem("not_found", "This server has no such port."));
        }
        if let Some(old) = open.remove(&wanted.port) {
            old.task.abort();
        }
        self.save(&open)?;
        Ok(json!({}))
    }

    pub async fn list(&self, server: &str) -> Value {
        let open = self.open.lock().await;
        let mine: Vec<&Door> = open.values().filter(|open| open.entry.server == server).map(|open| &open.entry.door).collect();
        let taken: Vec<u16> = open.keys().copied().collect();
        let free = self.ports.and_then(|(first, last)| (first..=last).find(|port| !taken.contains(port)));
        json!({ "doors": mine, "ports": self.ports, "free": free, "options": ["names", "stranger", "old_list"] })
    }

    pub async fn tidy(&self, volumes: &Path) {
        let mut open = self.open.lock().await;
        let before = open.len();
        open.retain(|_, open| {
            let there = is_uuid(&open.entry.server) && volumes.join(&open.entry.server).exists();
            if !there {
                open.task.abort();
            }
            there
        });
        if open.len() < before {
            let _ = self.save(&open);
        }
    }
}

/// Keeps what a client said, so that it can be handed on to the server as it was.
struct Heard {
    stream: TcpStream,
    said: Vec<u8>,
}

impl AsyncRead for Heard {
    fn poll_read(mut self: Pin<&mut Self>, context: &mut Context<'_>, into: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let before = into.filled().len();
        let end = Pin::new(&mut self.stream).poll_read(context, into);
        self.said.extend_from_slice(&into.filled()[before..]);
        end
    }
}

/// What somebody wants who comes to a door.
#[derive(Debug, PartialEq, Eq)]
enum Wish {
    List { version: i32 },
    Join { name: Option<String> },
    /// The list as the game asked before 1.7, and many programs still do: FE, or FE 01.
    OldList { short: bool },
    /// Not what the game says today. Only for the server, if it is there.
    Other,
}

async fn wish(heard: &mut Heard) -> std::io::Result<Wish> {
    let end = async {
        let mut start = vec![heard.read_u8().await?];
        if start[0] == 0xfe {
            // A greeting of 254 bytes begins with FE 01, too, but goes on with a zero right away.
            for _ in 0..2 {
                match tokio::time::timeout(Duration::from_millis(300), heard.read_u8()).await {
                    Ok(Ok(byte)) => start.push(byte),
                    _ => break,
                }
            }
            if !matches!(start[..], [_, _, 0]) {
                return Ok(Wish::OldList { short: start.len() == 1 });
            }
        }
        let greeting = packet(&mut start.as_slice().chain(&mut *heard)).await?;
        let mut rest = greeting.as_slice();
        if number(&mut rest).await? != 0 {
            return Err(bad());
        }
        let version = number(&mut rest).await?;
        let host = usize::try_from(number(&mut rest).await?).map_err(|_| bad())?;
        rest = rest.get(host.saturating_add(2)..).ok_or_else(bad)?;
        let wants = number(&mut rest).await?;
        let next = packet(heard).await?;
        match wants {
            1 => Ok(Wish::List { version }),
            2 | 3 => Ok(Wish::Join { name: player(&next).await }),
            _ => Err(bad()),
        }
    };
    match end.await {
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => Ok(Wish::Other),
        other => other,
    }
}

fn bad() -> std::io::Error {
    std::io::ErrorKind::InvalidData.into()
}

/// The name in the first packet of a login. Nobody has proven anything with it.
async fn player(login: &[u8]) -> Option<String> {
    let mut rest = login;
    let (0, length) = (number(&mut rest).await.ok()?, usize::try_from(number(&mut rest).await.ok()?).ok()?) else { return None };
    let name = rest.get(..length).filter(|name| is_name(name))?;
    String::from_utf8(name.to_vec()).ok()
}

async fn serve(heard: Heard, wish: Wish, from: SocketAddr, door: &Behind) -> std::io::Result<()> {
    let Heard { mut stream, said } = heard;
    let from = SocketAddr::new(from.ip().to_canonical(), from.port());
    if through(&mut stream, from, &said, &wish, &door.entry.door).await? {
        return Ok(());
    }
    tokio::time::timeout(Duration::from_secs(14), answer(&mut stream, from.ip(), &wish, door)).await?
}

/// Hands a connection to the server. False when nobody is there: Docker may hold the port open long before the game listens,
/// and then ends the connection without a word.
async fn through(stream: &mut TcpStream, from: SocketAddr, said: &[u8], wish: &Wish, door: &Door) -> std::io::Result<bool> {
    let Ok(Ok(mut server)) = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect((door.address, door.to))).await else { return Ok(false) };
    let _ = server.set_nodelay(true);
    // With nobody on the port, the system may give this connection the very same port as its own end, and it reaches itself.
    if server.local_addr()? == server.peer_addr()? {
        return Ok(false);
    }
    let mut first = Vec::with_capacity(said.len() + 108);
    if door.real_address {
        let to = stream.local_addr()?;
        let to = SocketAddr::new(to.ip().to_canonical(), to.port());
        let kind = if from.is_ipv4() { "TCP4" } else { "TCP6" };
        first.extend(format!("PROXY {kind} {} {} {} {}\r\n", from.ip(), to.ip(), from.port(), to.port()).into_bytes());
    }
    first.extend_from_slice(said);
    if server.write_all(&first).await.is_err() {
        return Ok(false);
    }
    let mut bytes = vec![0; 8 * 1024];
    // Silence after a try to join may be a slow login; after a question for the list it is not.
    let patience = Duration::from_secs(if matches!(wish, Wish::List { .. } | Wish::OldList { .. }) { 3 } else { 30 });
    let Ok(Ok(length @ 1..)) = tokio::time::timeout(patience, server.read(&mut bytes)).await else { return Ok(false) };
    stream.write_all(&bytes[..length]).await?;
    drop(bytes);
    both_ways(stream, &mut server).await?;
    Ok(true)
}

/// Hands on what both say until one has gone, or nothing moved for a while.
async fn both_ways(one: &mut TcpStream, two: &mut TcpStream) -> std::io::Result<()> {
    let moved = std::sync::Mutex::new(Instant::now());
    let now = || *moved.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Instant::now();
    let hand_on = async |mut from: tokio::net::tcp::ReadHalf<'_>, mut to: tokio::net::tcp::WriteHalf<'_>| {
        let mut bytes = vec![0; 8 * 1024];
        loop {
            let length = from.read(&mut bytes).await?;
            now();
            if length == 0 {
                return to.shutdown().await;
            }
            to.write_all(&bytes[..length]).await?;
            now();
        }
    };
    let ((one_in, one_out), (two_in, two_out)) = (one.split(), two.split());
    let rest = async {
        loop {
            let still = moved.lock().unwrap_or_else(std::sync::PoisonError::into_inner).elapsed();
            if still >= IDLE {
                return;
            }
            tokio::time::sleep(IDLE.saturating_sub(still)).await;
        }
    };
    tokio::select! {
        end = async { tokio::try_join!(hand_on(one_in, two_out), hand_on(two_in, one_out)) } => end.map(drop),
        () = rest => Ok(()),
    }
}

async fn number(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<i32> {
    let mut value = 0u32;
    for at in 0..5 {
        let byte = stream.read_u8().await?;
        value |= u32::from(byte & 0x7f) << (7 * at);
        if byte & 0x80 == 0 {
            return Ok(value.cast_signed());
        }
    }
    Err(std::io::ErrorKind::InvalidData.into())
}

fn put_number(into: &mut Vec<u8>, value: i32) {
    let mut value = value.cast_unsigned();
    while value > 0x7f {
        into.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    into.push(value as u8);
}

/// One packet, 4 KB at most: nothing a client says here is longer.
async fn packet(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<Vec<u8>> {
    let length = usize::try_from(number(stream).await?).ok().filter(|length| (1..=4096).contains(length));
    let mut bytes = vec![0; length.ok_or(std::io::ErrorKind::InvalidData)?];
    stream.read_exact(&mut bytes).await?;
    Ok(bytes)
}

async fn send(stream: &mut TcpStream, id: i32, text: &[u8], with_length: bool) -> std::io::Result<()> {
    let mut inside = Vec::with_capacity(text.len() + 8);
    put_number(&mut inside, id);
    if with_length {
        put_number(&mut inside, i32::try_from(text.len()).unwrap_or(0));
    }
    inside.extend_from_slice(text);
    let mut whole = Vec::with_capacity(inside.len() + 5);
    put_number(&mut whole, i32::try_from(inside.len()).unwrap_or(0));
    whole.extend_from_slice(&inside);
    stream.write_all(&whole).await
}

/// Minecraft's protocol as far as a door needs it: the answer for the server list, or a refusal.
async fn answer(stream: &mut TcpStream, from: IpAddr, wish: &Wish, door: &Behind) -> std::io::Result<()> {
    match wish {
        Wish::Other => Err(bad()),
        Wish::OldList { short } => {
            stream.write_all(&door.for_list().await.old_list(*short)).await?;
            stream.shutdown().await
        }
        Wish::Join { name } => {
            let refusal = door.for_join(name.as_deref(), from).await;
            send(stream, 0, refusal.to_string().as_bytes(), true).await
        }
        Wish::List { version } => {
            let answer = door.for_list().await;
            send(stream, 0, answer.list(*version).to_string().as_bytes(), true).await?;
            // The same eight bytes back: that is how the time there and back is measured.
            let ping = packet(stream).await?;
            if ping.len() == 9 && ping[0] == 1 { send(stream, 1, &ping[1..], false).await } else { Err(bad()) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";

    fn door(port: u16, to: u16) -> Door {
        Door { port, address: [127, 0, 0, 1].into(), to, answer: Answer { text: "Back at eight".into(), ..Answer::default() }, ask: false, real_address: true, names: None, stranger: Value::Null }
    }

    async fn free() -> u16 {
        TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port()
    }

    fn asker(panel: &str, state: &Path) -> Asker {
        Asker::new(panel.into(), ONE.into(), Arc::new(Identity::open_or_make(state).unwrap()))
    }

    /// A panel that gives these answers, one after the other, and tells what it was asked.
    async fn panel(answers: Vec<&'static str>) -> (String, tokio::sync::mpsc::UnboundedReceiver<Value>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (tell, told) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            for answer in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                let (mut bytes, mut part) = (Vec::new(), [0; 4096]);
                let body = loop {
                    let read = stream.read(&mut part).await.unwrap();
                    bytes.extend_from_slice(&part[..read]);
                    if let Some(body) = bytes.windows(4).position(|end| end == b"\r\n\r\n").and_then(|at| serde_json::from_slice::<Value>(&bytes[at + 4..]).ok()) {
                        break body;
                    }
                };
                tell.send(serde_json::from_slice(&STANDARD.decode(body["question"].as_str().unwrap()).unwrap()).unwrap()).unwrap();
                stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes()).await.unwrap();
            }
        });
        (address, told)
    }

    #[tokio::test]
    async fn the_panel_is_asked_but_not_often() {
        let folder = tempfile::tempdir().unwrap();
        let (address, mut told) = panel(vec![r#"{"answer":{"about":{"description":{"text":"Starting"},"version":{"name":"Soon"},"players":{"max":5,"sample":["a line"]}},"refusal":{"text":"One minute"}}}"#, r#"{"answer":{"text":"","more":1}}"#]).await;
        let behind = |port| Behind::new(Entry { server: ONE.into(), door: Door { ask: true, ..door(port, 2) } }, Arc::new(asker(&address, folder.path())));
        let (one, two) = (behind(1), behind(2));
        for _ in 0..3 {
            let list = one.for_list().await.list(770);
            assert_eq!((list["description"]["text"].as_str(), list["version"]["protocol"].as_i64(), list["players"]["sample"][0]["name"].as_str()), (Some("Starting"), Some(-1), Some("a line")));
        }
        let asked = told.recv().await.unwrap();
        assert_eq!((asked["kind"].as_str(), asked["port"].as_u64(), asked["name"].is_null()), (Some("list"), Some(1), true));
        assert_eq!(one.for_join(None, [10, 0, 0, 1].into()).await["text"], "One minute");
        // Rubbish of the panel: the stored answer counts.
        assert_eq!(two.for_join(Some("Alice"), [10, 0, 0, 1].into()).await["text"], "Back at eight");
        let asked = told.recv().await.unwrap();
        assert_eq!((asked["kind"].as_str(), asked["name"].as_str(), asked["address"].as_str()), (Some("join"), Some("Alice"), Some("10.0.0.1")));
        // The panel is gone and would fail, but nobody asks again so soon.
        assert_eq!(two.for_join(Some("Alice"), [10, 0, 0, 2].into()).await["text"], "Back at eight");
        assert!(told.recv().await.is_none(), "nobody asked a third time");
    }

    #[tokio::test]
    async fn a_slow_panel_still_greets_the_one_who_joins() {
        let folder = tempfile::tempdir().unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut part = [0; 4096];
            let _ = stream.read(&mut part).await.unwrap();
            tokio::time::sleep(Duration::from_secs(6)).await;
            let answer = r#"{"answer":{"text":"Starting","refusal":"Good timing"}}"#;
            stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).as_bytes()).await.unwrap();
        });
        let one = Behind::new(Entry { server: ONE.into(), door: Door { ask: true, ..door(1, 2) } }, Arc::new(asker(&address, folder.path())));
        assert_eq!(one.for_join(Some("Alice"), [10, 0, 0, 1].into()).await["text"], "Good timing");
    }

    #[test]
    fn limits_of_questions() {
        let at = |n: u8| IpAddr::from([10, 0, 0, n]);
        let mut joins = Joins::default();
        assert!(joins.may("Alice", "2001:db8::1".parse().unwrap()));
        assert!(!joins.may("Bob", "2001:db8::2".parse().unwrap()), "the same /64");
        assert!(!joins.may("aLICE", at(1)), "the same name");
        assert!(joins.may("Bob", at(1)) && joins.may("Carol", at(2)), "others do not wait for them");
        assert!(!joins.may("Dave", at(3)), "three in a second for one door");
        assert!(Joins::default().may("Dave", at(3)), "and no other door notices");
    }

    /// A stranger comes with a rude name. Nobody else may see what the panel says about it, in the list or when joining.
    #[tokio::test]
    async fn an_answer_to_one_person_is_for_nobody_else() {
        let folder = tempfile::tempdir().unwrap();
        let (address, mut told) = panel(vec![r#"{"answer":{"text":"for Rude","refusal":"Rude is not invited"}}"#, r#"{"answer":{"text":"x","refusal":"Welcome Friend, one minute"}}"#, r#"{"answer":{"text":"Asleep"}}"#]).await;
        let one = Behind::new(Entry { server: ONE.into(), door: Door { ask: true, ..door(1, 2) } }, Arc::new(asker(&address, folder.path())));
        assert_eq!(one.for_join(Some("Rude"), [10, 0, 0, 1].into()).await["text"], "Rude is not invited");
        assert_eq!(one.for_join(Some("Friend"), [10, 0, 0, 2].into()).await["text"], "Welcome Friend, one minute", "asked at once, also right after a stranger");
        assert_eq!(one.for_list().await.list(1)["description"]["text"], "Asleep");
        assert_eq!(one.for_join(Some("Rude"), [10, 0, 0, 1].into()).await["text"], "Asleep", "too soon: what everybody may read");
        let kinds: Vec<String> = [told.recv().await, told.recv().await, told.recv().await].map(|asked| asked.unwrap()["kind"].as_str().unwrap().into()).into();
        assert_eq!(kinds, ["join", "join", "list"]);
    }

    #[tokio::test]
    async fn names_that_are_allowed() {
        let folder = tempfile::tempdir().unwrap();
        let (address, mut told) = panel(vec![r#"{"answer":{"text":"x","refusal":"One minute"}}"#]).await;
        let old: Door = serde_json::from_value(json!({ "port": 1, "address": "127.0.0.1", "to": 2000, "text": "Off", "ask": true })).unwrap();
        assert!(old.names.is_none() && old.answer.check().is_ok(), "the older form");
        let new = json!({ "port": 1, "address": "127.0.0.1", "to": 2000, "text": "Off", "ask": true, "names": ["Friend"], "stranger": "Not for you" });
        let one = Behind::new(Entry { server: ONE.into(), door: serde_json::from_value(new).unwrap() }, Arc::new(asker(&address, folder.path())));
        for n in 0..50 {
            assert_eq!(one.for_join(Some(&format!("Rude{n}")), [10, 0, 1, n].into()).await["text"], "Not for you");
        }
        assert_eq!(one.for_join(None, [10, 0, 0, 3].into()).await["text"], "Not for you");
        assert_eq!(one.for_join(Some("friend"), [10, 0, 0, 4].into()).await["text"], "One minute", "strangers took nothing away");
        assert_eq!(told.recv().await.unwrap()["name"], "friend");
        assert!(told.recv().await.is_none());
    }

    #[tokio::test]
    async fn the_list_of_old_versions() {
        let folder = tempfile::tempdir().unwrap();
        let (port, to) = (free().await, free().await);
        let doors = Doors::open(folder.path(), Some((port, port)), asker("http://127.0.0.1:9", folder.path())).await;
        doors.set(ONE, Door { real_address: false, ..door(port, to) }).await.unwrap();
        let ask = async |question: &[u8]| {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
            stream.write_all(question).await.unwrap();
            let mut bytes = Vec::new();
            stream.read_to_end(&mut bytes).await.unwrap();
            bytes
        };
        let read = |bytes: &[u8]| {
            let signs: Vec<u16> = bytes[3..].chunks(2).map(|two| u16::from_be_bytes([two[0], two[1]])).collect();
            assert_eq!((bytes[0], usize::from(u16::from_be_bytes([bytes[1], bytes[2]]))), (0xff, signs.len()));
            String::from_utf16(&signs).unwrap()
        };
        assert_eq!(read(&ask(&[0xfe, 1]).await), "\u{a7}1\x00127\0\0Back at eight\x000\x000");
        assert_eq!(read(&ask(&[0xfe, 1, 0xfa, 0, 11]).await), "\u{a7}1\x00127\0\0Back at eight\x000\x000");
        assert_eq!(read(&ask(&[0xfe]).await), "Back at eight\u{a7}0\u{a7}0");
        // While the server is there it answers by itself, and gets every byte.
        let server = TcpListener::bind(("127.0.0.1", to)).await.unwrap();
        let there = tokio::spawn(async move {
            let (mut stream, _) = server.accept().await.unwrap();
            let mut bytes = [0; 2];
            stream.read_exact(&mut bytes).await.unwrap();
            stream.write_all(b"its own").await.unwrap();
            bytes
        });
        assert_eq!(ask(&[0xfe, 1]).await, b"its own");
        assert_eq!(there.await.unwrap(), [0xfe, 1]);
        // A greeting of 254 bytes begins the same way.
        let mut long = vec![0xfe, 1, 0, 0x81, 6, 0xf6, 1];
        long.extend([b'a'; 246]);
        long.extend([0x63, 0xdd, 1]);
        long.extend([1, 0]);
        assert_eq!(long.len() - 2, 254 + 2);
        let (mut one, listener) = { let listener = TcpListener::bind("127.0.0.1:0").await.unwrap(); (TcpStream::connect(listener.local_addr().unwrap()).await.unwrap(), listener) };
        one.write_all(&long).await.unwrap();
        let mut heard = Heard { stream: listener.accept().await.unwrap().0, said: Vec::new() };
        assert_eq!(wish(&mut heard).await.unwrap(), Wish::List { version: 769 });
        assert_eq!(heard.said, long);
    }

    #[test]
    fn answers() {
        let check = |answer: Value| serde_json::from_value::<Answer>(answer).map_err(|error| error.to_string()).and_then(|answer| answer.check().map_err(|problem| problem.text));
        assert!(check(json!({ "about": { "description": { "text": "a" } } })).is_ok());
        for bad in [
            json!({}),
            json!({ "text": "a", "txet": "b" }),
            json!({ "text": "a", "refusal": ["b"] }),
            json!({ "about": { "description": "a" } }),
            json!({ "about": { "description": { "text": "a".repeat(9000) } } }),
            json!({ "about": { "description": { "text": "a" }, "players": { "sample": vec!["a"; 13] } } }),
            json!({ "about": { "description": { "text": "a" }, "players": { "max": -1 } } }),
        ] {
            assert!(check(bad.clone()).is_err(), "{bad}");
        }
    }

    #[tokio::test]
    async fn names_of_players() {
        assert_eq!(player(b"\x00\x05Alice\x01\x02").await.as_deref(), Some("Alice"));
        for bad in [&b"\x00\x05Al ce"[..], b"\x00\x00", b"\x00\x20Alice", b"\x01\x05Alice", b"\x00\x11aaaaaaaaaaaaaaaaa", b""] {
            assert_eq!(player(bad).await, None);
        }
    }

    async fn greet(port: u16, state: u8) -> TcpStream {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        let mut hello = vec![0];
        put_number(&mut hello, 770);
        hello.extend(b"\x09localhost\x63\xdd");
        hello.push(state);
        // Then the question for the list, or the start of a login.
        let next: &[u8] = if state == 1 { &[1, 0] } else { b"\x07\x00\x05Alice" };
        stream.write_all(&[&[hello.len() as u8], hello.as_slice(), next].concat()).await.unwrap();
        stream
    }

    #[tokio::test]
    async fn answers_while_off_and_steps_aside() {
        let folder = tempfile::tempdir().unwrap();
        let (port, to) = (free().await, free().await);
        let doors = Doors::open(folder.path(), Some((port, port)), asker("http://127.0.0.1:9", folder.path())).await;
        doors.set(ONE, door(port, to)).await.unwrap();

        let mut stream = greet(port, 1).await;
        let answer = packet(&mut stream).await.unwrap();
        let about: Value = serde_json::from_slice(&answer[2 + usize::from(answer.len() > 130)..]).unwrap_or_else(|_| serde_json::from_slice(&answer[2..]).unwrap());
        assert_eq!((about["description"]["text"].as_str(), about["version"]["protocol"].as_i64()), (Some("Back at eight"), Some(770)));
        stream.write_all(&[9, 1, 1, 2, 3, 4, 5, 6, 7, 8]).await.unwrap();
        assert_eq!(packet(&mut stream).await.unwrap(), [1, 1, 2, 3, 4, 5, 6, 7, 8]);

        let mut stream = greet(port, 2).await;
        assert!(String::from_utf8_lossy(&packet(&mut stream).await.unwrap()).contains("Back at eight"));

        // The server starts: its own port is free for it, and the door hands through.
        let server = TcpListener::bind(("127.0.0.1", to)).await.expect("nobody sits on the port of the server");
        let mut stream = greet(port, 1).await;
        let (mut inside, _) = server.accept().await.unwrap();
        let mut start = vec![0; 200];
        let read = inside.read(&mut start).await.unwrap();
        assert!(String::from_utf8_lossy(&start[..read]).starts_with("PROXY TCP4 127.0.0.1 127.0.0.1 "));
        inside.write_all(b"from the server").await.unwrap();
        let read = stream.read(&mut start).await.unwrap();
        assert_eq!(&start[..read], b"from the server");

        // Docker holds the port, the game does not listen yet: as if closed.
        for state in [1, 2] {
            let mut stream = greet(port, state).await;
            drop(server.accept().await.unwrap());
            assert!(String::from_utf8_lossy(&packet(&mut stream).await.unwrap()).contains("Back at eight"));
        }

        assert_eq!(doors.set("other", door(port, to)).await.unwrap_err().code, "port_taken");
        assert_eq!(doors.set(ONE, door(port + 1, to)).await.unwrap_err().code, "port_kept");
        doors.set(ONE, door(port, to)).await.expect("changing it");
        // Rubbish ends the connection and nothing else.
        drop(server);
        let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        stream.write_all(&[0xff; 64]).await.unwrap();
        assert_eq!(stream.read(&mut start).await.unwrap_or(0), 0);
        doors.remove(ONE, &Remove { port }).await.unwrap();
        assert!(doors.open.lock().await.is_empty());
    }

    #[test]
    fn pictures() {
        let with = |bytes: &[u8]| Answer { icon: Some(STANDARD.encode(bytes)), ..door(1, 2).answer }.check();
        assert!(with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x40\0\0\0\x40rest").is_ok());
        assert_eq!(with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x80\0\0\0\x40rest").unwrap_err().code, "icon");
        assert!(with(b"<svg>").is_err());
    }

    /// One address each would fill every place that all doors share.
    #[tokio::test]
    async fn who_says_nothing_keeps_nobody_out() {
        let folder = tempfile::tempdir().unwrap();
        let port = free().await;
        let doors = Doors::open(folder.path(), Some((port, port)), asker("http://127.0.0.1:9", folder.path())).await;
        doors.set("438a9b95-a9b8-44fb-ae8b-c85800a4b0d0", door(port, free().await)).await.unwrap();
        let mut silent = Vec::new();
        for n in 0..SILENT + 100 {
            let socket = tokio::net::TcpSocket::new_v4().unwrap();
            socket.bind(SocketAddr::from(([127, 0, 1, (n / 30) as u8 + 1], 0))).unwrap();
            silent.push(socket.connect(SocketAddr::from(([127, 0, 0, 1], port))).await.unwrap());
        }
        let mut one = greet(port, 1).await;
        assert!(tokio::time::timeout(Duration::from_secs(2), packet(&mut one)).await.unwrap().is_ok());
        // Other doors have places of their own when all shared ones are taken.
        let _all = doors.turns.clone().acquire_many_owned(AT_ONCE as u32).await.unwrap();
        assert!(packet(&mut greet(port, 1).await).await.is_ok());
        tokio::time::sleep(UNTIL_WISH + Duration::from_millis(500)).await;
        let mut byte = [0];
        assert!(silent.iter().all(|one| one.try_read(&mut byte).is_ok_and(|bytes| bytes == 0)), "and they do not stay");
    }

    #[tokio::test]
    async fn guests_who_stay() {
        // Nobody gets more than their share, and what goes gives it back.
        let guests = Arc::new(Guests::default());
        let mut all: Vec<Guest> = (0..PER_ADDRESS).map(|n| guests.enter(format!("2001:db8::{n}").parse().unwrap()).unwrap()).collect();
        assert!(guests.enter("2001:db8::ffff".parse().unwrap()).is_none() && guests.enter([192, 0, 2, 1].into()).is_some());
        all.pop();
        assert!(guests.enter("2001:db8::ffff".parse().unwrap()).is_some());
        drop(all);
        assert!(guests.0.lock().unwrap().is_empty());
        // Handed on both ways, and over when both are silent.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let pair = async || {
            let (one, two) = tokio::join!(TcpStream::connect(listener.local_addr().unwrap()), listener.accept());
            (one.unwrap(), two.unwrap().0)
        };
        let ((mut player, mut a), (mut b, mut server)) = (pair().await, pair().await);
        let run = tokio::spawn(async move { both_ways(&mut a, &mut b).await });
        let mut bytes = [0; 4];
        for _ in 0..4 {
            player.write_all(b"ping").await.unwrap();
            server.read_exact(&mut bytes).await.unwrap();
            server.write_all(b"pong").await.unwrap();
            player.read_exact(&mut bytes).await.unwrap();
            tokio::time::sleep(IDLE / 3).await;
        }
        assert!(!run.is_finished(), "whoever talks may stay");
        tokio::time::timeout(IDLE * 2, run).await.unwrap().unwrap().unwrap();
        assert_eq!(player.read(&mut bytes).await.unwrap(), 0);
    }
}
