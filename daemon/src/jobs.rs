//! Long work: at most a few at a time, with progress, a way to stop, and a note on disk of how it ended.
use crate::{
    now,
    problem::{Problem, Result, problem},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::{
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

const KEPT_SECONDS: u64 = 7 * 24 * 3600;
const MOST_WAITING: usize = 50;
/// Ended jobs of one server that are remembered. The oldest go first.
const MOST_ENDED: usize = 50;
/// Results bigger than this stay on the disk and are read when somebody asks for this very job.
const SMALL: usize = 8 * 1024;
/// A job that runs longer than this makes room for another one beside it.
const SLOW: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Waiting,
    Running,
    Done,
    Failed,
    Stopped,
    /// The program or the machine stopped in the middle.
    Interrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub id: String,
    pub kind: String,
    pub server: Option<String>,
    pub status: Status,
    /// What it is doing, as a word the panel translates.
    #[serde(default)]
    pub step: String,
    /// Bytes, or whatever `total` counts.
    #[serde(default)]
    pub done: u64,
    #[serde(default)]
    pub total: Option<u64>,
    #[serde(default)]
    pub files: u64,
    #[serde(default)]
    pub now: String,
    pub started: u64,
    #[serde(default)]
    pub ended: Option<u64>,
    #[serde(default)]
    pub result: Option<Value>,
    #[serde(default)]
    pub problem: Option<Value>,
    /// In a list: this job has a result, but it is too big for one. Ask for the job itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub big: bool,
}

pub struct Job {
    state: Mutex<State>,
    stop: AtomicBool,
    until: Mutex<Option<Instant>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn new(kind: &str, server: Option<&str>) -> Self {
        Self {
            id: random_id(),
            kind: kind.to_owned(),
            server: server.map(str::to_owned),
            status: Status::Waiting,
            step: String::new(),
            done: 0,
            total: None,
            files: 0,
            now: String::new(),
            started: now(),
            ended: None,
            result: None,
            problem: None,
            big: false,
        }
    }

    /// Without a result that needs much room. It is in the note on the disk.
    fn light(mut self) -> Self {
        if self.result.as_ref().is_some_and(|result| result.to_string().len() > SMALL) {
            self.result = None;
            self.big = true;
        }
        self
    }
}

impl Job {
    /// Called often by everything that takes long.
    pub fn go_on(&self) -> Result<()> {
        if self.stop.load(Relaxed) {
            return Err(problem("stopped", "Stopped."));
        }
        if lock(&self.until).is_some_and(|until| Instant::now() > until) {
            return Err(problem("too_slow", "This took longer than the machine allows."));
        }
        Ok(())
    }

    /// A question that is answered at once. It ends by itself, and its owner stops it when nobody waits for the answer.
    pub fn quick(seconds: u64) -> Arc<Self> {
        let state = State::new("question", None);
        Arc::new(Self { state: Mutex::new(state), stop: AtomicBool::new(false), until: Mutex::new(Some(Instant::now() + Duration::from_secs(seconds))) })
    }

    /// Does somebody wait for the answer right now?
    pub fn is_question(&self) -> bool {
        lock(&self.state).kind == "question"
    }

    /// Waits for somebody else, but not after a stop or the end of the time.
    pub async fn during<T>(&self, work: impl Future<Output = Result<T>>) -> Result<T> {
        let over = async {
            loop {
                if let Err(problem) = self.go_on() {
                    return problem;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        };
        tokio::select! {
            end = work => end,
            problem = over => Err(problem),
        }
    }

    pub fn tell(&self, change: impl FnOnce(&mut State)) {
        change(&mut lock(&self.state));
    }

    pub fn step(&self, step: &str) {
        self.tell(|state| step.clone_into(&mut state.step));
    }

    pub fn state(&self) -> State {
        lock(&self.state).clone()
    }

    #[cfg(test)]
    pub fn for_tests() -> Arc<Self> {
        Self::quick(600)
    }

    pub fn stop(&self) {
        self.stop.store(true, Relaxed);
    }
}

pub struct Jobs {
    /// Nothing new starts: the program is about to be replaced.
    closed: AtomicBool,
    folder: PathBuf,
    all: Mutex<HashMap<String, Arc<Job>>>,
    at_once: usize,
    places: Mutex<Places>,
    freed: Condvar,
    longest: Duration,
}

/// Who runs and who waits. A slow machine far away holds up a fetch for hours, so fetches have places of their own, and a job
/// that has become slow no longer keeps others waiting, until there are twice as many as usual.
#[derive(Default)]
struct Places {
    running: Vec<(Turn, Instant)>,
    /// In the order they came.
    waiting: Vec<Turn>,
}

#[derive(Clone)]
struct Turn {
    id: String,
    server: Option<String>,
    fetch: bool,
}

impl Places {
    /// The next one is of the server that has the least running now, and of those the one that came first.
    fn may_start(&self, id: &str, at_once: usize, now: Instant) -> bool {
        let Some(me) = self.waiting.iter().find(|turn| turn.id == id) else { return false };
        let beside = || self.running.iter().filter(|(turn, _)| turn.fetch == me.fetch);
        let quick = beside().filter(|(_, since)| now.duration_since(*since) < SLOW).count();
        if quick >= at_once || beside().count() >= at_once * 2 {
            return false;
        }
        let has = |server: &Option<String>| self.running.iter().filter(|(turn, _)| turn.server == *server).count();
        self.waiting.iter().filter(|turn| turn.fetch == me.fetch).min_by_key(|turn| has(&turn.server)).is_some_and(|next| next.id == id)
    }
}

pub fn random_id() -> String {
    use std::fmt::Write;
    let mut bytes = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes).expect("the system has random numbers");
    bytes.iter().fold(String::with_capacity(32), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

impl Jobs {
    pub fn open(folder: PathBuf, at_once: usize, hours: u64) -> Result<Arc<Self>> {
        crate::beneath::private_folder(&folder)?;
        let mut all = HashMap::new();
        for entry in std::fs::read_dir(&folder)?.flatten() {
            let state: Option<State> = std::fs::read(entry.path()).ok().and_then(|text| serde_json::from_slice(&text).ok());
            match state {
                Some(mut state) if state.started + KEPT_SECONDS > now() => {
                    if matches!(state.status, Status::Waiting | Status::Running) {
                        state.status = Status::Interrupted;
                        state.ended = Some(now());
                    }
                    let (id, state) = (state.id.clone(), state.light());
                    all.insert(id, Arc::new(Job { state: Mutex::new(state), stop: AtomicBool::new(true), until: Mutex::new(None) }));
                }
                _ => {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
        Ok(Arc::new(Self { closed: AtomicBool::new(false), folder, all: Mutex::new(all), at_once, places: Mutex::default(), freed: Condvar::new(), longest: Duration::from_secs(hours * 3600) }))
    }

    fn note(&self, job: &Job) {
        let state = job.state();
        let path = self.folder.join(format!("{}.json", state.id));
        let part = path.with_extension("part");
        let text = serde_json::to_vec(&state).unwrap_or_default();
        if let Err(error) = std::fs::write(&part, text).and_then(|()| std::fs::rename(&part, &path)) {
            eprintln!("job {}: could not be noted: {error}", state.id);
        }
    }

    /// Starts work on a thread of its own. One job of a kind per server, and `backup/restore` is of the kind `backup`.
    pub fn start(self: &Arc<Self>, kind: &str, server: Option<&str>, work: impl FnOnce(&Arc<Job>) -> Result<Value> + Send + 'static) -> Result<String> {
        let mut all = lock(&self.all);
        if self.closed.load(Relaxed) {
            return Err(problem("updating", "The program is being updated. Try again in a moment."));
        }
        if crate::own::exchanged() {
            return Err(problem("exchanged", "The file of this program was written over while it runs. Restart it: systemctl restart byteprint-node."));
        }
        let old = now().saturating_sub(KEPT_SECONDS);
        let mut ended: Vec<(u64, String)> = all.values().map(|job| job.state()).filter(|state| state.server.as_deref() == server).filter_map(|state| Some((state.ended?, state.id))).collect();
        ended.sort_unstable_by(|a, b| b.cmp(a));
        let too_many: Vec<String> = ended.into_iter().skip(MOST_ENDED).map(|(_, id)| id).collect();
        all.retain(|id, job| {
            let keep = job.state().ended.is_none_or(|ended| ended > old && !too_many.contains(id));
            if !keep {
                let _ = std::fs::remove_file(self.folder.join(format!("{id}.json")));
            }
            keep
        });
        let active: Vec<State> = all.values().map(|job| job.state()).filter(|state| state.ended.is_none()).collect();
        let first = |kind: &str| kind.split('/').next().unwrap_or("").to_owned();
        if active.iter().any(|state| first(&state.kind) == first(kind) && state.server.as_deref() == server) {
            return Err(problem("busy", "The same is already running for this server."));
        }
        if active.len() >= MOST_WAITING {
            return Err(problem("busy", "Too much is waiting on this node."));
        }
        let state = State::new(kind, server);
        let id = state.id.clone();
        let job = Arc::new(Job { state: Mutex::new(state), stop: AtomicBool::new(false), until: Mutex::new(None) });
        all.insert(id.clone(), job.clone());
        drop(all);
        self.note(&job);
        lock(&self.places).waiting.push(Turn { id: id.clone(), server: server.map(str::to_owned), fetch: matches!(kind, "fetch" | "backup/try") });
        let (jobs, own) = (self.clone(), id.clone());
        if let Err(error) = std::thread::Builder::new().name(format!("job {kind}")).spawn(move || jobs.run(&own, &job, work)) {
            lock(&self.places).waiting.retain(|turn| turn.id != id);
            lock(&self.all).remove(&id);
            return Err(error.into());
        }
        Ok(id)
    }

    fn run(&self, id: &str, job: &Arc<Job>, work: impl FnOnce(&Arc<Job>) -> Result<Value>) {
        let mut places = lock(&self.places);
        while job.go_on().is_ok() && !places.may_start(id, self.at_once, Instant::now()) {
            places = self.freed.wait_timeout(places, Duration::from_millis(500)).unwrap_or_else(PoisonError::into_inner).0;
        }
        if let Some(at) = places.waiting.iter().position(|turn| turn.id == id) {
            let turn = places.waiting.remove(at);
            places.running.push((turn, Instant::now()));
        }
        drop(places);
        self.freed.notify_all();
        let end = job.go_on().and_then(|()| {
            *lock(&job.until) = Some(Instant::now() + self.longest);
            job.tell(|state| state.status = Status::Running);
            self.note(job);
            let _ = rustix::process::nice(5);
            catch_unwind(AssertUnwindSafe(|| work(job))).unwrap_or_else(|_| Err(problem("inside", "The program made a mistake. Its log says more.")))
        });
        lock(&self.places).running.retain(|(turn, _)| turn.id != id);
        self.freed.notify_all();
        job.tell(|state| {
            state.ended = Some(now());
            state.now.clear();
            match end {
                Ok(result) => {
                    state.status = Status::Done;
                    state.result = Some(result);
                }
                Err(Problem { code: "stopped", .. }) => state.status = Status::Stopped,
                Err(problem) => {
                    state.status = Status::Failed;
                    state.problem = Some(problem.json());
                }
            }
        });
        let state = job.state();
        eprintln!("job {} {} {} {:?}{}", state.id, state.kind, state.server.as_deref().unwrap_or("-"), state.status, state.problem.map(|p| format!(" {}", p["code"])).unwrap_or_default());
        self.note(job);
        let light = job.state().light();
        job.tell(|state| *state = light);
    }

    /// The state with its result, wherever that is.
    pub fn whole(&self, job: &Job) -> State {
        let state = job.state();
        if !state.big {
            return state;
        }
        std::fs::read(self.folder.join(format!("{}.json", state.id))).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or(state)
    }

    /// For an update: what was begun runs to its end, nothing new begins, and then this comes back.
    pub async fn finish(&self) {
        // Under the lock, so nothing slips in between.
        {
            let _all = lock(&self.all);
            self.closed.store(true, Relaxed);
        }
        while self.active() > 0 {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// A job of this server (or of none). Others are not even named.
    pub fn find(&self, id: &str, server: Option<&str>) -> Result<Arc<Job>> {
        let job = lock(&self.all).get(id).cloned().ok_or_else(|| problem("not_found", "There is no such job."))?;
        if job.state().server.as_deref() == server { Ok(job) } else { Err(problem("not_found", "There is no such job.")) }
    }

    pub fn list(&self, server: Option<&str>) -> Vec<State> {
        let mut list: Vec<State> = lock(&self.all).values().map(|job| job.state()).filter(|state| server.is_none() || state.server.as_deref() == server).collect();
        list.sort_by(|a, b| b.started.cmp(&a.started).then(a.id.cmp(&b.id)));
        list.truncate(200);
        list
    }

    pub fn stop_all(&self) {
        for job in lock(&self.all).values() {
            job.stop();
        }
    }

    pub fn active(&self) -> usize {
        lock(&self.all).values().filter(|job| job.state().ended.is_none()).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Option<&str> = Some("438a9b95-a9b8-44fb-ae8b-c85800a4b0d0");
    const B: Option<&str> = Some("538a9b95-a9b8-44fb-ae8b-c85800a4b0d0");

    fn wait(jobs: &Jobs, id: &str, server: Option<&str>) -> State {
        for _ in 0..500 {
            let state = jobs.find(id, server).unwrap().state();
            if state.ended.is_some() {
                return state;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("never ended");
    }

    #[test]
    fn results_do_not_pile_up() {
        let folder = tempfile::tempdir().unwrap();
        let jobs = Jobs::open(folder.path().join("jobs"), 1, 1).unwrap();
        let big = "x".repeat(SMALL * 2);
        for _ in 0..MOST_ENDED + 5 {
            let big = big.clone();
            let id = jobs.start("scan", A, move |_| Ok(Value::String(big))).unwrap();
            wait(&jobs, &id, A);
            while jobs.find(&id, A).unwrap().state().result.is_some() {
                std::thread::sleep(Duration::from_millis(1));
            }
            let job = jobs.find(&id, A).unwrap();
            assert!(job.state().big && jobs.whole(&job).result == Some(Value::String("x".repeat(SMALL * 2))));
        }
        assert!(jobs.list(A).len() <= MOST_ENDED + 1);
        let again = Jobs::open(folder.path().join("jobs"), 1, 1).unwrap();
        assert!(again.list(A).iter().all(|state| state.result.is_none() && state.big), "also after a start");
        assert!(serde_json::to_vec(&jobs.list(A)).unwrap().len() < 100_000);
    }

    #[tokio::test]
    async fn waiting_ends_with_the_job() {
        let job = Job::quick(600);
        let other = job.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            other.stop();
        });
        assert_eq!(job.during(std::future::pending::<Result<()>>()).await.unwrap_err().code, "stopped");
        assert_eq!(Job::quick(0).during(std::future::pending::<Result<()>>()).await.unwrap_err().code, "too_slow");
        assert_eq!(Job::quick(9).during(async { Ok(5) }).await.unwrap(), 5);
    }

    fn until_stopped(job: &Arc<Job>) -> Result<Value> {
        loop {
            job.go_on()?;
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn who_is_next() {
        let start = Instant::now();
        let turn = |id: &str, server: &str, fetch| Turn { id: id.into(), server: Some(server.into()), fetch };
        let mut places = Places { running: vec![(turn("1", "a", false), start), (turn("2", "a", false), start)], waiting: vec![turn("3", "a", false), turn("4", "b", false), turn("5", "a", true)] };
        let next = |places: &Places, now| ["3", "4", "5"].into_iter().filter(|id| places.may_start(id, 2, now)).collect::<Vec<_>>();
        assert_eq!(next(&places, start), ["5"], "fetches have places of their own");
        assert_eq!(next(&places, start + SLOW), ["4", "5"], "slow ones make room, and b has nothing yet");
        places.running.extend([(turn("6", "c", false), start), (turn("7", "c", false), start)]);
        assert_eq!(next(&places, start + SLOW), ["5"], "but not for ever more");
        places.running.truncate(1);
        assert_eq!(next(&places, start), ["4", "5"]);
        places.waiting.remove(1);
        assert_eq!(next(&places, start), ["3", "5"]);
    }

    #[tokio::test]
    async fn an_update_waits() {
        let folder = tempfile::tempdir().unwrap();
        let jobs = Jobs::open(folder.path().join("jobs"), 1, 1).unwrap();
        let slow = |_: &Arc<Job>| {
            std::thread::sleep(Duration::from_millis(600));
            Ok(Value::Null)
        };
        // One that runs and one that waits: both were promised.
        let ids = ["one", "two"].map(|server| jobs.start("backup", Some(server), slow).unwrap());
        let finish = jobs.finish();
        tokio::pin!(finish);
        assert!(tokio::time::timeout(Duration::from_millis(100), &mut finish).await.is_err());
        assert_eq!(jobs.start("backup", Some("three"), slow).unwrap_err().code, "updating");
        finish.await;
        for (id, server) in ids.iter().zip(["one", "two"]) {
            assert_eq!(jobs.find(id, Some(server)).unwrap().state().status, Status::Done);
        }
    }

    #[test]
    fn a_life() {
        let folder = tempfile::tempdir().unwrap();
        let jobs = Jobs::open(folder.path().join("jobs"), 1, 1).unwrap();
        let first = jobs.start("fetch", A, until_stopped).unwrap();
        assert_eq!(jobs.start("fetch", A, until_stopped).unwrap_err().code, "busy");
        // Each has a thread of its own, so the second could be quicker to the only place.
        while jobs.find(&first, A).unwrap().state().status == Status::Waiting {
            std::thread::sleep(Duration::from_millis(5));
        }
        let second = jobs.start("fetch", B, |_| Ok(serde_json::json!(5))).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(jobs.find(&second, B).unwrap().state().status, Status::Waiting, "one at a time");
        assert_eq!(jobs.find(&first, B).err().unwrap().code, "not_found", "somebody else's");
        assert_eq!(jobs.find(&first, None).err().unwrap().code, "not_found");
        jobs.find(&first, A).unwrap().stop();
        assert_eq!(wait(&jobs, &first, A).status, Status::Stopped);
        assert_eq!(wait(&jobs, &second, B).result, Some(serde_json::json!(5)));
        let broken = jobs.start("scan", A, |_| panic!("on purpose")).unwrap();
        assert_eq!(wait(&jobs, &broken, A).problem.unwrap()["code"], "inside");
        assert_eq!((jobs.list(A).len(), jobs.list(None).len()), (2, 3));
        // Still running when the machine goes down.
        let last = jobs.start("backup", A, until_stopped).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let again = Jobs::open(folder.path().join("jobs"), 1, 1).unwrap();
        assert_eq!(again.find(&last, A).unwrap().state().status, Status::Interrupted);
        assert_eq!(again.find(&first, A).unwrap().state().status, Status::Stopped);
        jobs.stop_all();
    }
}
