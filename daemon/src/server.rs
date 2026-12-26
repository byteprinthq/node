//! The door: TLS, then the token, then the body, then the work. One address per action, POST only.
use crate::{
    auth::{Claims, Gate, is_uuid},
    beneath::Volume,
    config::{Config, JOBS},
    jobs::{Job, Jobs},
    now,
    outside::Outside,
    problem::{Problem, Result, problem},
    motd::{self, Doors},
    places::{Kind, Places},
    proxy::{self, Proxy},
    backup, fetch, pieces, sandbox, scan, search, sizes, tls,
    waiting::{Seat, Waiting},
};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited, StreamBody, combinators::BoxBody};
use hyper::{Method, Request, Response, body::Frame, body::Incoming, header, service::service_fn};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
};

type Body = BoxBody<Bytes, Infallible>;

/// Signed questions at the same time.
const MOST_SIGNED: usize = 128;
/// TLS, the question and its token have to be there by then.
const UNTIL_TOKEN: Duration = Duration::from_secs(5);
const BIGGEST_BODY: usize = 1024 * 1024;

pub struct Node {
    pub config: Config,
    pub gate: Gate,
    pub jobs: Arc<Jobs>,
    pub outside: Outside,
    /// Questions that are answered at once and so are not jobs.
    places: Arc<Places>,
    meter: Arc<pieces::Meter>,
    joining: Arc<pieces::Busy>,
    signed: Arc<Semaphore>,
    proxy: Proxy,
    doors: Doors,
    started: u64,
}

/// One connection: a seat among the strangers first, and with a good token a place among the signed ones.
struct Visit(Mutex<Place>);

enum Place {
    Stranger(#[allow(dead_code)] Seat),
    Signed(#[allow(dead_code)] OwnedSemaphorePermit),
}

impl Visit {
    fn is_signed(&self) -> bool {
        matches!(*self.0.lock().unwrap_or_else(PoisonError::into_inner), Place::Signed(_))
    }

    fn sign(&self, node: &Node) -> Result<()> {
        let turn = node.signed.clone().try_acquire_owned().map_err(|_| problem("busy", "Too many questions at the same time."))?;
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Place::Signed(turn);
        Ok(())
    }
}

/// Seconds a question may take that asks another machine. Search and sizes say themselves when they have to end.
const QUICK: u64 = 60;
/// Backups: the panel waits 58 seconds, and should hear that it took too long.
const STORAGE: u64 = 55;
/// Moving files away copies them, at most as many bytes as `away_mb`.
const MOVING: u64 = 600;

/// Stops the work when nobody waits for the answer any more: a connection that ends takes this with it.
struct Caller(Arc<Job>);

impl Drop for Caller {
    fn drop(&mut self) {
        self.0.stop();
    }
}

enum Answer {
    Json(Value),
    /// One JSON object per line, sent as they come.
    Lines(mpsc::Receiver<Bytes>),
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T> {
    serde_json::from_slice(body).map_err(|error| problem("question", error.to_string()))
}

impl Node {
    pub async fn new(config: Config, key: Vec<u8>, identity: Arc<tls::Identity>) -> Result<Arc<Self>> {
        let jobs = Jobs::open(config.state.join("jobs"), config.limits.jobs, config.limits.job_hours)?;
        let gate = Gate::new(&config.node, key, now());
        let outside = Outside::new(config.private_networks.clone(), config.own_names.clone());
        let proxy = Proxy::open(config.proxy.clone(), config.own_names.clone(), &config.state);
        let asker = motd::Asker::new(config.panel.clone(), config.node.clone(), identity);
        let doors = Doors::open(&config.state, config.motd_ports().filter(|_| !config.off.iter().any(|off| off == "motd")), asker).await;
        let node = Arc::new(Self { gate, jobs, outside, places: Arc::default(), meter: Arc::default(), joining: Arc::default(), signed: Arc::new(Semaphore::new(MOST_SIGNED)), proxy, doors, started: now(), config });
        let tidy = node.clone();
        tokio::spawn(async move {
            tidy.proxy.load_all().await;
            loop {
                tokio::time::sleep(Duration::from_secs(3600)).await;
                // A disk that is not mounted must not look like servers that are gone.
                if std::fs::read_dir(&tidy.config.volumes).is_ok_and(|mut all| all.next().is_some()) {
                    tidy.proxy.tidy(&tidy.config.volumes).await;
                    tidy.doors.tidy(&tidy.config.volumes).await;
                    let node = tidy.clone();
                    let _ = tokio::task::spawn_blocking(move || scan::tidy(&node.config.state, &node.config.volumes)).await;
                }
            }
        });
        Ok(node)
    }

    fn info(&self, away: &Value, motd_used: usize) -> Value {
        let on = |job: &str| !self.config.off.iter().any(|off| off == job);
        let boxed = sandbox::works();
        let mut can = json!({});
        for job in JOBS {
            let there = match job {
                "backup" => boxed && backup::program().is_some(),
                "proxy" => self.proxy.is_there(),
                "motd" => self.doors.is_there(),
                _ => true,
            };
            can[job] = json!(on(job) && there);
        }
        // Parts that came later, so that the panel can tell an older program.
        can["sizes_hidden"] = json!(on("sizes"));
        can["scan_expect"] = json!(on("scan"));
        can["scan_prove"] = json!(on("scan"));
        can["backup_exact"] = can["backup"].clone();
        can["backup_try"] = can["backup"].clone();
        json!({
            "version": env!("CARGO_PKG_VERSION"),
            "api": 1,
            "arch": std::env::consts::ARCH,
            "time": now(),
            "started": self.started,
            "exchanged": crate::own::exchanged(),
            "can": can,
            "off": self.config.off,
            "proxy": self.proxy.offers(),
            "sandbox": boxed,
            "git": boxed && fetch::git::program().is_some(),
            "jobs": self.jobs.active(),
            "limits": self.config.limits,
            "server_ports": self.config.server_ports,
            "motd_ports": self.config.motd_ports(),
            "motd_used": motd_used,
            "away": away,
        })
    }

    fn tools(&self) -> fetch::Tools {
        fetch::Tools { outside: self.outside.clone(), handle: tokio::runtime::Handle::current(), limits: self.config.limits.clone(), work: self.config.state.join("work") }
    }

    /// For one server. Its folder is only needed to save and to bring back: backups outlive their server.
    fn own_restic(&self, claims: &Claims, files: bool) -> Result<backup::Restic> {
        if files {
            self.volume(claims)?;
        }
        self.restic_for(server(claims)?)
    }

    /// `server` is empty for questions about a whole place.
    fn restic_for(&self, server: &str) -> Result<backup::Restic> {
        if !server.is_empty() && !is_uuid(server) {
            return Err(problem("not_found", "This server is not on this node."));
        }
        let server = server.to_owned();
        let config = &self.config;
        Ok(backup::Restic { tools: self.tools(), files: config.volumes.join(&server), server, backups: config.backups.clone(), state: config.state.clone() })
    }

    /// Work that is answered at once: in a place of its kind, with an end, and only while somebody waits for it.
    async fn quick(&self, kind: Kind, claims: &Claims, seconds: u64, work: impl FnOnce(&Arc<Job>) -> Result<Value> + Send + 'static) -> Result<Value> {
        let job = Job::quick(seconds);
        let _caller = Caller(job.clone());
        let turn = self.places.enter(kind, claims.srv.as_deref().unwrap_or(""), &job).await?;
        let answer = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            work(&job)
        });
        answer.await.map_err(|_| problem("inside", "The program made a mistake."))?
    }

    async fn restic<T: Send + 'static>(&self, restic: backup::Restic, claims: &Claims, question: T, work: fn(&backup::Restic, &Arc<Job>, &T) -> Result<Value>) -> Result<Value> {
        self.quick(Kind::Backups, claims, STORAGE, move |job| work(&restic, job, &question)).await
    }

    fn start(&self, kind: &str, claims: &Claims, work: impl FnOnce(&Arc<Job>) -> Result<Value> + Send + 'static) -> Result<Value> {
        Ok(json!({ "job": self.jobs.start(kind, Some(server(claims)?), work)? }))
    }

    /// The files of the server the token names. Never one the body names.
    fn volume(&self, claims: &Claims) -> Result<Volume> {
        Volume::open(&self.config.volumes, server(claims)?)
    }

    async fn act(self: &Arc<Self>, action: &str, claims: &Claims, body: &[u8]) -> Result<Answer> {
        let kind = action.split('/').next().unwrap_or(action);
        if self.config.off.iter().any(|off| off == kind) {
            return Err(problem("switched_off", "The owner of the machine has switched this off."));
        }
        Ok(Answer::Json(match action {
            "info" => {
                let (state, days) = (self.config.state.clone(), self.config.limits.away_days);
                let away = tokio::task::spawn_blocking(move || scan::about_away(&state, days)).await.unwrap_or_default();
                self.proxy.look().await;
                self.info(&away, self.doors.used().await)
            }
            "search" => {
                let question: search::Question = read(body)?;
                let (volume, most, job) = (self.volume(claims)?, self.config.limits.read_mb, Job::quick(QUICK + 15));
                let turn = self.places.enter(Kind::Files, server(claims)?, &job).await?;
                let (send, lines) = mpsc::channel::<Bytes>(256);
                let runtime = tokio::runtime::Handle::current();
                tokio::task::spawn_blocking(move || {
                    let _turn = turn;
                    // Whoever asked may have gone, or may not read any further.
                    let tell = |bytes: Bytes| runtime.block_on(job.during(async { send.send(bytes).await.map_err(|_| problem("stopped", "Nobody listens.")) })).is_ok();
                    if let Err(problem) = search::search(&job, &volume, &question, most, &|hit| !send.is_closed() && tell(line(&hit))) {
                        tell(line(&json!({ "problem": problem.json() })));
                    }
                });
                return Ok(Answer::Lines(lines));
            }
            "sizes" => {
                let question: sizes::Question = read(body)?;
                let volume = self.volume(claims)?;
                self.quick(Kind::Files, claims, QUICK, move |job| Ok(json!(sizes::sizes(job, &volume, &question)?))).await?
            }
            "fetch/look" => {
                let question: fetch::Look = read(body)?;
                let tools = self.tools();
                self.quick(Kind::Outside, claims, QUICK, move |job| fetch::look(job, &question, &tools)).await?
            }
            "fetch" => {
                let order: fetch::Order = read(body)?;
                fetch::check(&order)?;
                let (volume, tools) = (self.volume(claims)?, self.tools());
                self.start("fetch", claims, move |job| fetch::fetch(job, &volume, &order, &tools))?
            }
            "backup/list" => self.restic(self.own_restic(claims, false)?, claims, read::<backup::List>(body)?, |restic, job, question| restic.list(job, question)).await?,
            "backup/compare" => self.restic(self.own_restic(claims, false)?, claims, read::<backup::Compare>(body)?, |restic, job, question| restic.compare(job, question)).await?,
            "backup/test" => self.restic(self.restic_for("")?, claims, read::<backup::Whole>(body)?, |restic, job, question| restic.test(job, question)).await?,
            "backup/hosts" => self.restic(self.restic_for("")?, claims, read::<backup::Whole>(body)?, |restic, job, question| restic.hosts(job, question)).await?,
            "backup/try" => {
                whole_node(claims)?;
                let (restic, question) = (self.restic_for("")?, read::<backup::Whole>(body)?);
                json!({ "job": self.jobs.start(action, None, move |job| restic.first_look(job, &question))? })
            }
            "backup/ready" => {
                let restic = self.own_restic(claims, true)?;
                self.quick(Kind::Away, claims, QUICK, move |_| restic.ready()).await?
            },
            "backup/files" => self.restic(self.own_restic(claims, false)?, claims, read::<backup::Files>(body)?, |restic, job, question| restic.files(job, question)).await?,
            "backup" | "backup/restore" | "backup/pack" | "backup/forget" | "backup/tag" | "backup/check" => {
                let restic = self.own_restic(claims, matches!(action, "backup" | "backup/restore" | "backup/pack"))?;
                match action {
                    "backup" => {
                        let question: backup::Create = read(body)?;
                        self.start(action, claims, move |job| restic.create(job, &question))?
                    }
                    "backup/restore" => {
                        let question: backup::Restore = read(body)?;
                        self.start(action, claims, move |job| restic.restore(job, &question))?
                    }
                    "backup/pack" => {
                        let question: backup::Pack = read(body)?;
                        self.start(action, claims, move |job| restic.pack(job, &question))?
                    }
                    "backup/forget" => {
                        let question: backup::Forget = read(body)?;
                        self.start(action, claims, move |job| restic.forget(job, &question))?
                    }
                    "backup/tag" => {
                        let question: backup::Tag = read(body)?;
                        self.start(action, claims, move |job| restic.tag(job, &question))?
                    }
                    _ => {
                        let question: backup::Check = read(body)?;
                        self.start(action, claims, move |job| restic.check(job, &question))?
                    }
                }
            }
            "read" => {
                let question: pieces::Question = read(body)?;
                let (volume, meter, name) = (self.volume(claims)?, self.meter.clone(), server(claims)?.to_owned());
                self.quick(Kind::Files, claims, 20, move |_| pieces::read(&volume, &meter, &name, &question)).await?
            }
            "join" => {
                let order: pieces::Order = read(body)?;
                pieces::check(&order)?;
                let (volume, busy, name, limits) = (self.volume(claims)?, self.joining.clone(), server(claims)?.to_owned(), self.config.limits.clone());
                self.start("join", claims, move |job| pieces::join(job, &volume, &busy, &name, &order, &limits))?
            }
            "proxy" => self.proxy.list(server(claims)?).await?,
            "proxy/set" => {
                let mut wanted: proxy::Set = read(body)?;
                self.config.may_lead_to(wanted.port)?;
                wanted.address = self.config.place(wanted.address);
                self.proxy.set(server(claims)?, &wanted).await?
            },
            "proxy/all" => whole_node(claims).map(|()| self.proxy.all())?.await,
            "proxy/remove" => self.proxy.remove(server(claims)?, &read(body)?).await?,
            "motd" => self.doors.list(server(claims)?).await,
            "motd/set" => {
                let mut door: motd::Door = read(body)?;
                self.config.may_lead_to(door.to)?;
                door.address = self.config.place(door.address);
                self.doors.set(server(claims)?, door).await?
            },
            "motd/remove" => self.doors.remove(server(claims)?, &read(body)?).await?,
            "scan" => {
                let order: scan::Order = read(body)?;
                let (volume, limits, clamd) = (self.volume(claims)?, self.config.limits.clone(), self.config.clamd.clone());
                self.start("scan", claims, move |job| scan::scan(job, &volume, &order, &limits, &clamd))?
            }
            "scan/clear" => {
                whole_node(claims)?;
                let (state, days) = (self.config.state.clone(), self.config.limits.away_days);
                tokio::task::spawn_blocking(move || scan::clear(&state, days)).await.map_err(|_| problem("inside", "The program made a mistake."))?
            }
            "scan/away" | "scan/kept" | "scan/back" | "scan/delete" => {
                let (volume, limits) = (self.volume(claims)?, self.config.limits.clone());
                let away = scan::Away::of(&self.config.state, server(claims)?);
                let (action, body) = (action.to_owned(), body.to_vec());
                self.quick(Kind::Away, claims, MOVING, move |job| match action.as_str() {
                        "scan/away" => away.put(job, &volume, &read(&body)?, &limits),
                        "scan/back" => away.back(&volume, &read(&body)?, &limits),
                        "scan/delete" => scan::delete(&away, &read(&body)?),
                        _ => Ok(away.list()),
                }).await?
            }
            "jobs" => json!({ "jobs": self.jobs.list(claims.srv.as_deref()) }),
            "job" => json!(self.jobs.whole(&*self.jobs.find(&read::<Id>(body)?.id, claims.srv.as_deref())?)),
            "job/stop" => {
                let job = self.jobs.find(&read::<Id>(body)?.id, claims.srv.as_deref())?;
                job.stop();
                json!(job.state())
            }
            _ => return Err(problem("not_found", "This program does not know this action. Is it older than the extension?")),
        }))
    }

    async fn answer(self: Arc<Self>, request: Request<Incoming>, visit: &Visit) -> Response<Body> {
        let started = std::time::Instant::now();
        let action = request.uri().path().strip_prefix("/v1/").unwrap_or("").to_owned();
        let (claims, answer) = match self.checked(request, &action, visit).await {
            Ok((claims, body)) => {
                let answer = self.act(&action, &claims, &body).await;
                (Some(claims), answer)
            }
            Err(problem) => (None, Err(problem)),
        };
        // Looking after a job happens every other second and is not worth a line.
        if answer.is_err() || !["job", "info", "read"].contains(&action.as_str()) {
            let name = |field: Option<&Option<String>>| field.and_then(|field| field.as_deref()).unwrap_or("-").to_owned();
            let action = if claims.is_some() { &action } else { "?" };
            let end = answer.as_ref().err().map_or("fine", |problem| problem.code);
            eprintln!("{action} server={} person={} {end} {}ms", name(claims.as_ref().map(|c| &c.srv)), name(claims.as_ref().map(|c| &c.usr)), started.elapsed().as_millis());
        }
        match answer {
            Ok(Answer::Json(value)) => respond(200, &value),
            Ok(Answer::Lines(lines)) => {
                let stream = futures_util::stream::unfold(lines, |mut lines| async move { lines.recv().await.map(|line| (Ok(Frame::data(line)), lines)) });
                Response::builder().header(header::CONTENT_TYPE, "application/x-ndjson").body(BodyExt::boxed(StreamBody::new(stream))).expect("a fixed header")
            }
            Err(problem) => respond(problem.status(), &json!({ "problem": problem.json() })),
        }
    }

    async fn checked(&self, request: Request<Incoming>, action: &str, visit: &Visit) -> Result<(Claims, Bytes)> {
        if request.method() != Method::POST {
            return Err(problem("not_signed", "Only signed questions of the panel are answered here."));
        }
        let token = request.headers().get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()).and_then(|value| value.strip_prefix("Bearer ")).unwrap_or("").to_owned();
        let claims = self.gate.check(&token, action, now())?;
        visit.sign(self)?;
        let body = tokio::time::timeout(Duration::from_secs(20), Limited::new(request.into_body(), BIGGEST_BODY).collect()).await;
        let body = body.map_err(|_| problem("too_slow", "The question took too long."))?.map_err(|_| problem("question", "The question is too big."))?.to_bytes();
        self.gate.take(&claims, &body, now())?;
        Ok((claims, body))
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Id {
    id: String,
}

pub fn server(claims: &Claims) -> Result<&str> {
    claims.srv.as_deref().ok_or_else(|| problem("question", "This is about a server, but none is named."))
}

/// About all servers of this node, so nobody asks it for one of them.
fn whole_node(claims: &Claims) -> Result<()> {
    if claims.srv.is_none() { Ok(()) } else { Err(problem("question", "This is about the whole node and not about a server.")) }
}

/// One JSON object as a line of its own.
fn line(value: &impl Serialize) -> Bytes {
    let mut text = serde_json::to_vec(value).unwrap_or_default();
    text.push(b'\n');
    text.into()
}

fn respond(status: u16, value: &Value) -> Response<Body> {
    let body = Full::new(Bytes::from(value.to_string())).boxed();
    Response::builder().status(status).header(header::CONTENT_TYPE, "application/json").body(body).expect("a fixed header")
}

/// Answers until `stop` is done, then lets running answers end.
pub async fn serve(node: Arc<Node>, identity: &tls::Identity, listener: TcpListener, stop: impl Future<Output = ()>) -> Result<(), Problem> {
    let tls = tokio_rustls::TlsAcceptor::from(identity.server()?);
    let waiting = Waiting::new(64, 16);
    tokio::pin!(stop);
    loop {
        let (stream, from) = tokio::select! {
            () = &mut stop => break,
            next = listener.accept() => match next {
                Ok(next) => next,
                Err(error) => {
                    eprintln!("connection: {error}");
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    continue;
                }
            },
        };
        if !node.config.only_from.is_empty() && !node.config.only_from.iter().any(|network| network.holds(from.ip())) {
            continue;
        }
        let (seat, mut told) = waiting.enter(from.ip());
        let (tls, node, visit) = (tls.clone(), node.clone(), Arc::new(Visit(Mutex::new(Place::Stranger(seat)))));
        tokio::spawn(async move {
            let _ = stream.set_nodelay(true);
            let seen = visit.clone();
            let work = async move {
                let Ok(stream) = tls.accept(stream).await else { return };
                let service = service_fn(move |request| {
                    let (node, visit) = (node.clone(), visit.clone());
                    async move { Ok::<_, Infallible>(node.answer(request, &visit).await) }
                });
                let mut http = hyper::server::conn::http1::Builder::new();
                // One question for each connection, so nobody stays after it.
                http.timer(TokioTimer::new()).header_read_timeout(UNTIL_TOKEN).max_buf_size(32 * 1024).keep_alive(false);
                let _ = http.serve_connection(TokioIo::new(stream), service).await;
            };
            tokio::pin!(work);
            tokio::select! {
                () = &mut work => return,
                Ok(()) = &mut told => return,
                () = tokio::time::sleep(UNTIL_TOKEN) => {}
            }
            if seen.is_signed() {
                work.await;
            }
        });
    }
    node.jobs.stop_all();
    let _ = tokio::time::timeout(Duration::from_secs(8), async {
        while node.jobs.active() > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{auth::tests::{pair, sign}, client, proxy::any};
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use ring::signature::KeyPair;
    use tokio::net::{TcpSocket, TcpStream};

    const NODE: &str = "0b0a0a0a-1111-4222-8333-444455556666";

    /// The program itself on a free port, with folders of its own.
    async fn program(folder: &std::path::Path) -> std::net::SocketAddr {
        let volumes = folder.join("volumes");
        std::fs::create_dir_all(&volumes).unwrap();
        let config = format!("panel = \"https://p.example\"\nnode = \"{NODE}\"\npanel_key = \"x\"\nvolumes = {volumes:?}\nstate = {:?}\nbackups = {:?}\n", folder.join("state"), folder.join("backups"));
        let identity = Arc::new({ crate::beneath::private_folder(&folder.join("state")).unwrap(); tls::Identity::open_or_make(&folder.join("state")).unwrap() });
        let node = Node::new(toml::from_str(&config).unwrap(), pair().public_key().as_ref().to_vec(), identity.clone()).await.unwrap();
        let listener = TcpListener::bind("0.0.0.0:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { serve(node, &identity, listener, std::future::pending()).await });
        ([127, 0, 0, 1], port).into()
    }

    async fn ask(to: std::net::SocketAddr, token: &str) -> Result<u16> {
        let end = async {
            let stream = TcpStream::connect(to).await?;
            let stream = tokio_rustls::TlsConnector::from(Arc::new(any(client::trusted()))).connect(client::server_name("byteprint-node")?, stream).await?;
            let request = Request::post("/v1/info").header("host", "x").header("authorization", format!("Bearer {token}")).body(Full::new(Bytes::from("{}"))).unwrap();
            Ok(client::send(stream, request).await?.status().as_u16())
        };
        tokio::time::timeout(Duration::from_secs(10), end).await.map_err(|_| problem("too_slow", ""))?
    }

    fn token() -> String {
        let sum = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, b"{}"));
        sign(&pair(), br#"{"alg":"EdDSA","typ":"JWT"}"#, &json!({ "aud": NODE, "scope": "byteprint-node/1", "iat": now(), "exp": now() + 30, "jti": crate::jobs::random_id(), "act": "info", "sum": sum }))
    }

    /// Many strangers sit there and say nothing, from many addresses. The panel gets through all the same.
    #[tokio::test(flavor = "multi_thread")]
    async fn silent_strangers() {
        let folder = tempfile::tempdir().unwrap();
        let to = program(folder.path()).await;
        assert_eq!(ask(to, &token()).await.unwrap(), 200);
        assert_eq!(ask(to, "").await.unwrap(), 401);
        let mut strangers = Vec::new();
        for n in 0..400u32 {
            let socket = TcpSocket::new_v4().unwrap();
            socket.bind(([127, 0, 1, (n % 200 + 1) as u8], 0).into()).unwrap();
            strangers.push(socket.connect(to).await.unwrap());
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        let (mut kept, mut byte) = (0, [0; 1]);
        for stranger in &strangers {
            kept += usize::from(stranger.try_read(&mut byte).is_err_and(|error| error.kind() == std::io::ErrorKind::WouldBlock));
        }
        assert!(kept <= 64, "{kept} strangers are kept");
        for _ in 0..5 {
            assert_eq!(ask(to, &token()).await.unwrap(), 200, "with {kept} strangers");
        }
        tokio::time::sleep(UNTIL_TOKEN + Duration::from_millis(500)).await;
        assert!(strangers.iter().all(|stranger| stranger.try_read(&mut byte).is_ok_and(|bytes| bytes == 0)), "nobody stays without a token");
    }
}
