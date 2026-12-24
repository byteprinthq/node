//! Backups with restic: encrypted, only what changed, to a folder of the machine, S3 or SFTP. Several servers may share one
//! place; every backup carries the id of its server, and a server only ever gets at its own.
//!
//! restic runs in a box: the files of the one server, the place for the backups, and the way out through the gateway.
use crate::{
    auth::is_uuid,
    few::{Few, cut, few},
    beneath::{Next, Volume, clean, join, private_folder},
    child::{self, End, Line},
    fetch::{Tools, sftp::Login},
    gateway::{Gateway, not_this_machine},
    jobs::Job,
    problem::{Problem, Result, problem},
    sandbox::Limits,
    search::patterns,
};
use hyper::Uri;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
enum Store {
    /// A folder below `backups` of the machine.
    Local { name: String },
    /// `https://s3.example.com/bucket/folder`
    S3 {
        address: String,
        #[serde(default)]
        region: String,
        key: String,
        secret: String,
        /// The bucket as part of the path and not of the name. Most services other than Amazon want this.
        #[serde(default)]
        in_path: bool,
    },
    Sftp { login: Login, folder: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    store: Store,
    /// Everything is encrypted with it. Who loses it loses the backups.
    password: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    place: Place,
    /// Backups of another server at this place, such as one that is gone. Whether the person may, the panel decides.
    #[serde(default)]
    from: Option<String>,
}

/// About a place itself and no server.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Whole {
    place: Place,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Compare {
    place: Place,
    ids: [String; 2],
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default = "fifty")]
    seconds: u64,
}

fn fifty() -> u64 {
    50
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pack {
    place: Place,
    id: String,
    /// A file, or a folder that becomes a zip file. Nothing: everything.
    #[serde(default)]
    path: String,
    /// The new file in the server.
    to: String,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    hidden: Vec<String>,
    disk: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    place: Place,
    id: String,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default = "fifty")]
    seconds: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    place: Place,
    /// Lines like in a .gitignore (.pteroignore).
    #[serde(default)]
    ignored: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Restore {
    place: Place,
    id: String,
    /// Files and folders in the backup. Nothing: everything.
    #[serde(default)]
    paths: Vec<String>,
    /// Also delete what is not in the backup. Only for everything.
    #[serde(default)]
    exact: bool,
    /// A folder of the server everything goes into. Nothing: back to where it was.
    #[serde(default)]
    to: String,
    #[serde(default)]
    overwrite: Overwrite,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    hidden: Vec<String>,
    /// A backup of how the server is now. What would be lost and is not in it stops the work before anything is changed.
    #[serde(default)]
    guard: Option<Guard>,
    /// Read every file again after it was written and compare it with the backup.
    #[serde(default)]
    verify: bool,
    disk: u64,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Guard {
    place: Place,
    id: String,
    /// The `sum` of an earlier `not_held`: exactly these files may be lost, a person said so.
    #[serde(default)]
    let_go: Option<String>,
    /// Folders of the extension itself, which are nobody's loss.
    #[serde(default)]
    own: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Overwrite {
    #[default]
    Always,
    Newer,
    Never,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields, default)]
struct Keep {
    last: u32,
    hourly: u32,
    daily: u32,
    weekly: u32,
    monthly: u32,
    yearly: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Forget {
    place: Place,
    #[serde(default)]
    ids: Vec<String>,
    #[serde(default)]
    keep: Option<Keep>,
}

/// Tags of backups that are there already.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tag {
    place: Place,
    ids: Vec<String>,
    #[serde(default)]
    add: Vec<String>,
    #[serde(default)]
    remove: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    place: Place,
    /// How much of the data is read again, in percent. 0 looks at the structure only.
    #[serde(default)]
    read: u8,
}

/// Login of the other machine and the way there, for `byteprint-node sftp-pipe`.
#[derive(Serialize, Deserialize)]
struct Pipe {
    login: Login,
    gateway: u16,
    password: String,
    /// Where it leaves the reason when it fails.
    reason: PathBuf,
}

pub fn program() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok()?.with_file_name("restic");
    [beside, "/usr/local/bin/restic".into(), "/usr/bin/restic".into()].into_iter().find(|path| path.is_file())
}

/// What restic needs for one server.
pub struct Restic {
    pub tools: Tools,
    pub server: String,
    /// The folder of the server.
    pub files: PathBuf,
    pub backups: PathBuf,
    pub state: PathBuf,
}

impl Place {
    fn check(&self) -> Result<()> {
        if self.password.len() < 8 || self.password.contains(['\n', '\0']) {
            return Err(problem("question", "The password has to have at least 8 characters."));
        }
        let text = |text: &str| text.len() <= 1000 && !text.contains(|c: char| c.is_control());
        match &self.store {
            Store::Local { name } if name.is_empty() || name.len() > 100 || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') => {
                Err(problem("question", "The name of the place has other characters than a-z, 0-9 and -."))
            }
            Store::Local { .. } => Ok(()),
            Store::S3 { address, region, key, secret, .. } => {
                let uri: Uri = address.parse().map_err(|_| problem("address", "This is not a complete address."))?;
                let (host, _) = crate::client::parts(&uri)?;
                not_this_machine(&host)?;
                if !matches!(uri.scheme_str(), Some("https" | "http")) || uri.path().len() < 2 || uri.query().is_some() || ![region, key, secret].iter().all(|word| text(word)) {
                    return Err(problem("address", "The address needs https and the name of the bucket."));
                }
                Ok(())
            }
            Store::Sftp { login, folder } => {
                not_this_machine(&login.host)?;
                login.key.as_deref().map(crate::fetch::sftp::read_key).transpose()?;
                if folder.is_empty() || !text(folder) { Err(problem("path", "Name the folder for the backups on the other machine.")) } else { Ok(()) }
            }
        }
    }
}

fn is_id(id: &str) -> Result<&str> {
    if (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(id) } else { Err(problem("not_found", "There is no such backup.")) }
}

/// How many paths a result names. How many there are is told besides.
const MOST_NAMED: usize = 5000;
/// So many bytes of names with line breaks go to restic as arguments; Linux has a limit for those.
const MOST_ODD: usize = 100_000;

/// All other names, which go to it in a file. It holds them in memory, too.
const MOST_LINES: usize = 16 * 1024 * 1024;
/// What restic answers to a short question. It writes about 700 bytes for each backup, all of them in one line.
const MOST_ANSWER: usize = 16 * 1024 * 1024;
/// Files of a backup that can be compared with others, 40 bytes each. One more would double what their table needs.
const MOST_PRINTS: usize = 1_800_000;

/// One path as a pattern of restic that means exactly this path. In a line of a file restic puts variables in and cuts off
/// spaces at the ends; a name with a line break cannot stand there at all and is given as an argument.
fn exactly(path: &str, line: bool) -> String {
    let mut pattern = String::with_capacity(path.len() + 8);
    for c in path.chars() {
        match c {
            '*' | '?' | '[' | '\\' => pattern.extend(['\\', c]),
            '$' if line => pattern.push_str("$$"),
            c if c.is_whitespace() || c.is_control() => pattern.extend(['[', c, ']']),
            c => pattern.push(c),
        }
    }
    pattern
}

/// Paths for restic: most of them in a file, the few with a line break in their names as arguments.
#[derive(Default)]
struct Patterns {
    lines: Vec<String>,
    odd: Vec<String>,
    odd_bytes: usize,
    line_bytes: usize,
}

impl Patterns {
    /// Is there still a place for it?
    fn add(&mut self, path: &str) -> bool {
        if !path.contains('\n') {
            self.line_bytes += path.len() + 32;
            let fits = self.line_bytes <= MOST_LINES;
            if fits {
                self.lines.push(exactly(path, true));
            }
            return fits;
        }
        self.odd_bytes += path.len();
        let fits = self.odd_bytes <= MOST_ODD;
        if fits {
            self.odd.push(exactly(path, false));
        }
        fits
    }
}

fn good_tag(tag: &String) -> bool {
    (1..=100).contains(&tag.len()) && !tag.contains(|c: char| c.is_control() || c == ',') && tag.trim() == tag
}

/// How many backups each server has, and the newest of them. Hosts that are no servers are left out.
/// Callers take what is not in a list of backups for gone, so it is whole or there is none.
fn whole(all: Vec<Value>) -> Result<Vec<Value>> {
    let all = few(all, usize::MAX);
    if all.more > 0 { Err(problem("too_many", "There are more backups at this place than the machine can list.")) } else { Ok(all.items) }
}

fn by_host(all: &[Snapshot]) -> Vec<Value> {
    let mut hosts = std::collections::BTreeMap::<&str, (u64, &Snapshot)>::new();
    for backup in all.iter().filter(|backup| is_uuid(&backup.hostname)) {
        let (count, newest) = hosts.entry(&backup.hostname).or_insert((0, backup));
        *count += 1;
        if backup.time > newest.time {
            *newest = backup;
        }
    }
    hosts.into_iter().map(|(host, (count, newest))| json!({ "server": host, "backups": count, "time": newest.time, "tags": newest.tags.clone().unwrap_or_default() })).collect()
}

/// Our own folders at this machine are only read while restic writes into a server (see `command`), so it cannot leave a lock
/// there. This stands for it: many may read a place, and whoever deletes in it is alone.
struct Hold(String);

static HELD: Mutex<BTreeMap<String, i32>> = Mutex::new(BTreeMap::new());

const ALONE: i32 = -1;

impl Hold {
    fn on(name: &str, alone: bool, job: &Job) -> Result<Self> {
        let until = Instant::now() + Duration::from_secs(600);
        loop {
            {
                let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
                let count = held.entry(name.to_owned()).or_default();
                if *count == 0 || (*count > 0 && !alone) {
                    *count = if alone { ALONE } else { *count + 1 };
                    return Ok(Self(name.to_owned()));
                }
            }
            job.go_on()?;
            if Instant::now() > until {
                return Err(problem("store_busy", "Somebody else is working on these backups."));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        match held.get_mut(&self.0) {
            Some(count) if *count > 1 => *count -= 1,
            _ => drop(held.remove(&self.0)),
        }
    }
}

/// A folder that goes with this.
struct Temporary(PathBuf);

impl Temporary {
    fn new(tools: &Tools) -> Result<Self> {
        let path = tools.work.join(crate::jobs::random_id());
        private_folder(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Running<'a> {
    restic: &'a Restic,
    /// Of this one job. Lists for restic and what it writes in between.
    temporary: Temporary,
    place: &'a Place,
    gateway: Option<Gateway>,
    /// The server whose backups this is about.
    host: &'a str,
    job: Arc<Job>,
    /// When the caller stops waiting, for all steps of a question together.
    until: Instant,
}

impl Restic {
    fn at<'a>(&'a self, job: &Arc<Job>, place: &'a Place, from: Option<&'a String>) -> Result<Running<'a>> {
        place.check()?;
        let host = from.map_or(self.server.as_str(), String::as_str);
        if from.is_some() && !is_uuid(host) {
            return Err(problem("question", "`from` is the id of a server."));
        }
        let gateway = match place.store {
            Store::Local { .. } => None,
            _ => Some(self.tools.handle.block_on(Gateway::open(self.tools.outside.clone()))?),
        };
        Ok(Running { restic: self, temporary: Temporary::new(&self.tools)?, place, gateway, host, job: job.clone(), until: Instant::now() + Duration::from_secs(50) })
    }

    pub fn list(&self, job: &Arc<Job>, question: &List) -> Result<Value> {
        let at = self.at(job, &question.place, question.from.as_ref())?;
        match at.snapshots() {
            Ok(all) => {
                Ok(json!({ "backups": whole(all)? }))
            }
            // Nothing was ever saved here: that is an empty list.
            Err(problem) if problem.code == "no_store" => Ok(json!({ "backups": [] })),
            Err(problem) => Err(problem),
        }
    }

    /// Can this place be read and written? Makes it if there is nothing yet.
    pub fn test(&self, job: &Arc<Job>, question: &Whole) -> Result<Value> {
        let at = self.at(job, &question.place, None)?;
        let made = at.prepare()?;
        // This takes a lock, which is a file written there and deleted again.
        at.ask(&["snapshots", "--json", "--latest", "1", "--retry-lock", "5s"], &[0])?;
        Ok(json!({ "made": made }))
    }

    /// The same as a job, for places that are far away: and which servers have backups there.
    pub fn first_look(&self, job: &Arc<Job>, question: &Whole) -> Result<Value> {
        job.step("checking");
        let mut end = self.test(job, question)?;
        end["servers"] = self.hosts(job, question)?["servers"].take();
        Ok(end)
    }

    /// May files be written into this server at all? Wings hands its folder over at the first start.
    pub fn ready(&self) -> Result<Value> {
        match Volume::plain(&self.files)?.may_write("") {
            Ok(()) => Ok(json!({ "ready": true })),
            Err(problem) if problem.code == "not_ours" => Ok(json!({ "ready": false })),
            Err(problem) => Err(problem),
        }
    }

    /// Every server with backups at this place.
    pub fn hosts(&self, job: &Arc<Job>, question: &Whole) -> Result<Value> {
        let at = self.at(job, &question.place, None)?;
        let text = match at.ask(&["snapshots", "--json", "--no-lock"], &[0]) {
            Err(problem) if problem.code == "no_store" => return Ok(json!({ "servers": [] })),
            other => other?,
        };
        Ok(json!({ "servers": whole(by_host(&read_snapshots(&text)?))? }))
    }

    /// What changed from one backup to another.
    pub fn compare(&self, job: &Arc<Job>, question: &Compare) -> Result<Value> {
        let mut at = self.at(job, &question.place, question.from.as_ref())?;
        at.until = until(question.seconds);
        let [first, second] = &question.ids;
        at.own(&[is_id(first)?, is_id(second)?])?;
        let hidden = patterns(&question.hidden)?;
        let (mut changes, mut added, mut removed, mut changed) = (Few::new(2000), 0u64, 0u64, 0u64);
        let mut command = at.command(&["diff", "--json", "--no-lock", first, second], See::Nothing)?;
        let end = child::run(&mut command, Some(job), Some(at.left()), &mut |line| {
            let Some(Line::Out(line)) = line else { return Ok(()) };
            let Ok(change) = serde_json::from_str::<Value>(line) else { return Ok(()) };
            let (Some(path), Some(how)) = (change["path"].as_str(), change["modifier"].as_str()) else { return Ok(()) };
            let inner = path.trim_matches('/');
            if inner.is_empty() || hidden.matched_path_or_any_parents(inner, path.ends_with('/')).is_ignore() {
                return Ok(());
            }
            let (count, word) = match how.as_bytes().first() {
                Some(b'+') => (&mut added, "added"),
                Some(b'-') => (&mut removed, "removed"),
                _ => (&mut changed, "changed"),
            };
            *count += 1;
            changes.add(json!([path.trim_start_matches('/'), word]), path.len());
            Ok(())
        })?;
        at.fine(&end, &[0])?;
        let more = changes.more > 0;
        Ok(json!({ "changes": changes.items, "added": added, "removed": removed, "changed": changed, "more": more }))
    }

    /// A file or folder of a backup as one new file in the server, to be downloaded.
    pub fn pack(&self, job: &Arc<Job>, question: &Pack) -> Result<Value> {
        let (path, to) = (clean(&question.path)?, clean(&question.to)?);
        let volume = Volume::plain(&self.files)?;
        if to.is_empty() || volume.stat(&to).is_ok() {
            return Err(problem("exists", "Name a file that is not there yet."));
        }
        volume.may_write(to.rsplit_once('/').map_or("", |(folder, _)| folder))?;
        let at = self.at(job, &question.place, question.from.as_ref())?;
        job.step("preparing");
        at.own(&[is_id(&question.id)?])?;
        let kind = at.look_through(job, &question.id, &[path.as_str()], &question.hidden)?;
        let (folder, name) = to.rsplit_once('/').unwrap_or(("", &to));
        volume.make_folder(folder)?;
        let part = join(folder, &format!(".{}.byteprint-pack", crate::jobs::random_id()));
        let target = self.files.join(&part).to_string_lossy().into_owned();

        job.step("packing");
        let _hold = at.hold(false, job)?;
        let from = format!("/{path}");
        let mut room = Pace::new((question.disk > 0).then(|| question.disk.saturating_mul(1024 * 1024)));
        let mut watch = || {
            job.tell(|state| state.done = volume.stat(&part).map_or(0, |stat| u64::try_from(stat.st_size).unwrap_or(0)));
            room.look(self, &volume)
        };
        let end = at.command(&["dump", "--archive", "zip", "--target", &target, &question.id, &from], See::Write);
        let end = end.and_then(|command| at.follow(job, command, &mut |_| {}, &mut watch)).and_then(|end| at.fine(&end, &[0])).and_then(|()| {
            Pace::new((question.disk > 0).then(|| question.disk.saturating_mul(1024 * 1024))).look(self, &volume)?;
            let size = volume.stat(&part)?.st_size;
            volume.rename_new(&part, name)?;
            Ok(size)
        });
        let size = end.inspect_err(|_| {
            let _ = volume.remove_file(&part);
        })?;
        Ok(json!({ "file": to, "size": size, "kind": if kind == "file" { "file" } else { "zip" } }))
    }

    pub fn files(&self, job: &Arc<Job>, question: &Files) -> Result<Value> {
        let mut at = self.at(job, &question.place, question.from.as_ref())?;
        at.until = until(question.seconds);
        at.own(&[is_id(&question.id)?])?;
        let folder = format!("/{}", clean(&question.folder)?);
        let hidden = patterns(&question.hidden)?;
        let mut items = Few::new(5000);
        let mut command = at.command(&["ls", "--json", "--no-lock", &question.id, &folder], See::Nothing)?;
        let end = child::run(&mut command, Some(job), Some(at.left()), &mut |line| {
            let Some(Line::Out(line)) = line else { return Ok(()) };
            let Ok(node) = serde_json::from_str::<Value>(line) else { return Ok(()) };
            let (Some(path), Some(kind)) = (node["path"].as_str(), node["type"].as_str()) else { return Ok(()) };
            // Only what lies directly in the folder.
            let inside = path.strip_prefix(folder.trim_end_matches('/')).and_then(|rest| rest.strip_prefix('/')).filter(|rest| !rest.is_empty() && !rest.contains('/'));
            let Some(name) = inside else { return Ok(()) };
            if hidden.matched_path_or_any_parents(path.trim_start_matches('/'), kind == "dir").is_ignore() {
                return Ok(());
            }
            let kind = match kind { "dir" => "folder", "file" => "file", _ => "other" };
            items.add(json!({ "name": name, "kind": kind, "size": node["size"].as_u64().unwrap_or(0), "modified": node["mtime"] }), name.len());
            Ok(())
        })?;
        at.fine(&end, &[0])?;
        let (more, all, mut items) = (items.more > 0, items.count(), items.items);
        items.sort_by_key(|item| (item["kind"] != "folder", item["name"].as_str().unwrap_or("").to_owned()));
        Ok(json!({ "items": items, "more": more, "all": all }))
    }

    pub fn create(&self, job: &Arc<Job>, question: &Create) -> Result<Value> {
        if question.tags.len() > 10 || !question.tags.iter().all(good_tag) {
            return Err(problem("question", "At most 10 tags without commas."));
        }
        let at = self.at(job, &question.place, None)?;
        job.step("preparing");
        at.prepare()?;
        let left = self.left_out(job, &question.ignored)?;
        let ignored = Listed::new(&at.temporary, left.patterns.lines.into_iter())?;

        job.step("saving");
        let mut arguments = vec!["backup", "--json", "--host", &self.server, "--group-by", "host", "--one-file-system", "--retry-lock", "10m"];
        for half in &HALF {
            arguments.extend(["--exclude", half]);
        }
        let list = ignored.path().to_string_lossy().into_owned();
        arguments.extend(["--exclude-file", &list]);
        for path in &left.patterns.odd {
            arguments.extend(["--exclude", path]);
        }
        for tag in &question.tags {
            arguments.extend(["--tag", tag]);
        }
        arguments.push(".");
        let (mut summary, mut unread) = (Value::Null, Few::new(MOST_NAMED));
        let here = Volume::plain(&self.backups)?;
        let end = at.follow(job, at.command(&arguments, See::Read)?, &mut |message| match message["message_type"].as_str() {
            Some("summary") => summary = message.clone(),
            Some("error") => {
                let path = message["item"].as_str().unwrap_or("");
                let path = path.strip_prefix(&*self.files.to_string_lossy()).unwrap_or(path).trim_start_matches('/');
                unread.add(path.to_owned(), path.len());
            }
            _ => {}
        }, &mut || self.disk_is_fine(&here))?;
        // 3: saved, but some files could not be read. That is a backup with holes, and the panel has to say so.
        at.fine(&end, &[0, 3])?;
        let id = summary["snapshot_id"].as_str().ok_or_else(|| problem("store", "restic ended without a backup."))?;
        // The last words of restic are counted beside the work and are too low when that took only a moment. What it wrote down is right.
        let about = at.own(&[is_id(id)?])?.remove(0);
        Ok(json!({
            "id": id,
            "files": about["files"], "size": about["size"], "added": about["added"],
            "new": summary["files_new"], "changed": summary["files_changed"], "space": at.space(),
            // restic may end with 3 without having named a file.
            "complete": end.code == Some(0) && unread.count() == 0, "unread_count": unread.count().max(u64::from(end.code == Some(3))),
            "unread": unread.items, "left_out": left.paths.items, "left_out_count": left.paths.count(), "kept_in": left.kept_in.items, "kept_in_count": left.kept_in.count(),
        }))
    }

    pub fn restore(&self, job: &Arc<Job>, question: &Restore) -> Result<Value> {
        let paths = question.paths.iter().map(|path| clean(path)).collect::<Result<Vec<_>>>()?;
        if paths.len() > 1000 || paths.iter().any(String::is_empty) || (question.exact && !paths.is_empty()) {
            return Err(problem("question", "Name at most 1000 files or folders, and `exact` only without them."));
        }
        let to = clean(&question.to)?;
        if question.exact && !to.is_empty() {
            return Err(problem("question", "`exact` works only where the files were."));
        }
        let mut includes = Patterns::default();
        if !paths.iter().all(|path| includes.add(&format!("/{path}"))) {
            return Err(problem("question", "Too many names with line breaks at once."));
        }
        let volume = Volume::plain(&self.files)?;
        volume.may_write(&to)?;
        for path in &paths {
            volume.may_write(path.rsplit_once('/').map_or("", |(folder, _)| folder))?;
        }
        let at = self.at(job, &question.place, question.from.as_ref())?;
        job.step("preparing");
        at.unlock()?;
        let own = at.own(&[is_id(&question.id)?])?;
        let _hold = at.hold(false, job)?;
        let limit = (question.disk > 0).then(|| question.disk.saturating_mul(1024 * 1024));
        if paths.is_empty() && let (Some(limit), Some(size)) = (limit, own[0]["size"].as_u64()) && size > limit {
            return Err(problem("no_room", "The backup is bigger than the disk space of the server."));
        }

        let hidden = patterns(&question.hidden)?;
        if paths.iter().any(|path| hidden.matched_path_or_any_parents(path, true).is_ignore()) {
            return Err(problem("hidden", "The egg hides this."));
        }
        if !to.is_empty() || question.from.is_some() {
            // In another folder a hidden file might no longer be hidden, and those of another server are nobody's business.
            let all: Vec<&str> = if paths.is_empty() { vec![""] } else { paths.iter().map(String::as_str).collect() };
            at.look_through(job, &question.id, &all, &question.hidden)?;
        }
        if let Some(guard) = &question.guard {
            job.step("comparing");
            self.guard(job, question, guard, &at, &paths, &to, &volume)?;
        }
        volume.make_folder(&to)?;

        job.step("restoring");
        let listed = Listed::new(&at.temporary, includes.lines.into_iter())?;
        let (target, list) = (self.files.join(&to).to_string_lossy().into_owned(), listed.path().to_string_lossy().into_owned());
        let mut arguments = vec!["restore", "--json", "--target", &target];
        if !paths.is_empty() {
            arguments.extend(["--include-file", &list]);
            for path in &includes.odd {
                arguments.extend(["--include", path]);
            }
        }
        if question.verify {
            arguments.push("--verify");
        }
        if question.exact {
            arguments.push("--delete");
        }
        match question.overwrite {
            Overwrite::Always => {}
            Overwrite::Newer => arguments.extend(["--overwrite", "if-newer"]),
            Overwrite::Never => arguments.extend(["--overwrite", "never"]),
        }
        arguments.push(&question.id);
        let mut summary = Value::Null;
        let mut room = Pace::new(limit);
        let mut watch = || room.look(self, &volume);
        let each = &mut |message: &Value| {
            if message["message_type"] == "summary" {
                summary = message.clone();
            }
        };
        let end = at.follow(job, at.command(&arguments, See::Write)?, each, &mut watch)?;
        at.fine(&end, &[0])?;
        Pace::new(limit).look(self, &volume)?;
        let number = |name: &str| summary[name].as_u64().unwrap_or(0);
        Ok(json!({ "files": number("files_restored"), "size": number("bytes_restored"), "same": number("files_skipped"), "deleted": number("files_deleted") }))
    }

    pub fn forget(&self, job: &Arc<Job>, question: &Forget) -> Result<Value> {
        let at = self.at(job, &question.place, None)?;
        job.step("preparing");
        at.unlock()?;
        let mut arguments = vec!["forget".to_owned(), "--json".into(), "--prune".into(), "--retry-lock".into(), "10m".into()];
        match (&question.keep, question.ids.as_slice()) {
            (Some(keep), []) => {
                let rules = [("last", keep.last), ("hourly", keep.hourly), ("daily", keep.daily), ("weekly", keep.weekly), ("monthly", keep.monthly), ("yearly", keep.yearly)];
                if rules.iter().all(|(_, count)| *count == 0) {
                    return Err(problem("question", "These rules would keep nothing."));
                }
                arguments.extend(["--host".into(), self.server.clone(), "--group-by".into(), "host".into()]);
                for (name, count) in rules.iter().filter(|(_, count)| *count > 0) {
                    arguments.extend([format!("--keep-{name}"), count.to_string()]);
                }
            }
            (None, [_, ..]) => {
                let ids = question.ids.iter().map(|id| is_id(id)).collect::<Result<Vec<_>>>()?;
                at.own(&ids)?;
                arguments.extend(question.ids.iter().cloned());
            }
            _ => return Err(problem("question", "Either ids or keep.")),
        }
        let _hold = at.hold(true, job)?;
        let before = at.snapshots()?;
        job.step("forgetting");
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let end = at.follow(job, at.command(&arguments, See::Nothing)?, &mut |_| {}, &mut || Ok(()))?;
        at.fine(&end, &[0])?;
        let left = at.snapshots()?;
        let gone: Vec<&Value> = before.iter().map(|backup| &backup["id"]).filter(|id| !left.iter().any(|backup| backup["id"] == **id)).collect();
        let space = if left.is_empty() { json!(0) } else { at.space() };
        Ok(json!({ "gone": gone, "left": left.len(), "space": space }))
    }

    /// restic writes such a backup anew, so it has another id afterwards.
    pub fn tag(&self, job: &Arc<Job>, question: &Tag) -> Result<Value> {
        if question.ids.is_empty() || question.ids.len() > 200 || question.add.len() + question.remove.len() == 0 || !question.add.iter().chain(&question.remove).all(good_tag) {
            return Err(problem("question", "Name backups, and tags without commas."));
        }
        let at = self.at(job, &question.place, None)?;
        job.step("preparing");
        at.unlock()?;
        let ids: Vec<String> = at.own(&question.ids.iter().map(|id| is_id(id)).collect::<Result<Vec<_>>>()?)?.iter().filter_map(|one| one["id"].as_str().map(str::to_owned)).collect();
        let _hold = at.hold(true, job)?;
        let mut arguments = vec!["tag", "--json", "--retry-lock", "10m"];
        for tag in &question.add {
            arguments.extend(["--add", tag]);
        }
        for tag in &question.remove {
            arguments.extend(["--remove", tag]);
        }
        arguments.extend(ids.iter().map(String::as_str));
        let mut new = serde_json::Map::new();
        let end = at.follow(job, at.command(&arguments, See::Nothing)?, &mut |message| {
            if let (Some(old), Some(now)) = (message["old_snapshot_id"].as_str(), message["new_snapshot_id"].as_str()) {
                new.insert(old.to_owned(), json!(now));
            }
        }, &mut || Ok(()))?;
        at.fine(&end, &[0])?;
        Ok(json!({ "ids": new }))
    }

    pub fn check(&self, job: &Arc<Job>, question: &Check) -> Result<Value> {
        let at = self.at(job, &question.place, None)?;
        job.step("checking");
        at.unlock()?;
        let part = format!("--read-data-subset={}%", question.read.min(100));
        let mut arguments = vec!["check", "--json", "--retry-lock", "10m"];
        if question.read > 0 {
            arguments.push(&part);
        }
        let mut errors = 0;
        let end = at.follow(job, at.command(&arguments, See::Nothing)?, &mut |message| {
            if message["message_type"] == "summary" {
                errors = message["num_errors"].as_u64().unwrap_or(0);
            }
        }, &mut || Ok(()))?;
        if errors > 0 {
            return Err(problem("damaged", at.clean(&last_words(&end.complaint))));
        }
        at.fine(&end, &[0])?;
        Ok(json!({ "read": question.read.min(100) }))
    }

    /// Everything that is not to be saved, as patterns that mean exactly these paths: restic reads lines of a .gitignore a
    /// little differently from Wings and git.
    fn left_out(&self, job: &Job, lines: &[String]) -> Result<LeftOut> {
        let ignored = patterns(lines)?;
        let mut left = LeftOut { patterns: Patterns::default(), paths: Few::new(MOST_NAMED), kept_in: Few::new(MOST_NAMED) };
        let mut stopped = Ok(());
        Volume::plain(&self.files)?.walk("", &mut |found| {
            stopped = job.go_on();
            if stopped.is_err() {
                return Next::Stop;
            }
            let why = if ignored.matched(found.path, found.is_folder()).is_ignore() {
                "ignored"
            } else if HALF.iter().any(|half| found.path.ends_with(&half[1..])) {
                "part"
            } else {
                return Next::Go;
            };
            // Rather one file too many than a neighbour that is missing.
            if !left.patterns.add(&format!("{}/{}", self.files.display(), found.path)) {
                left.kept_in.add(found.path.to_owned(), found.path.len());
                return Next::Go;
            }
            left.paths.add((found.path.to_owned(), why), found.path.len());
            Next::Skip
        })?;
        stopped?;
        Ok(left)
    }

    /// What would be lost: files that a restore deletes or writes over, and that the backup of now does not hold as they are.
    #[expect(clippy::too_many_arguments, reason = "one step of `restore`, with what that has already")]
    fn guard(&self, job: &Arc<Job>, question: &Restore, guard: &Guard, at: &Running<'_>, paths: &[String], to: &str, volume: &Volume) -> Result<()> {
        let below = |path: &str, top: &str| path == top || path.strip_prefix(top).is_some_and(|rest| rest.starts_with('/'));
        let inside = |path: &str| paths.is_empty() || paths.iter().any(|one| below(path, one) || below(one, path));
        let coming = at.prints(job, &question.id, &inside)?;
        let safe = self.at(job, &guard.place, None)?;
        safe.own(&[is_id(&guard.id)?])?;
        let held = safe.prints(job, &guard.id, &|_| true)?;
        let hidden = patterns(&question.hidden)?;

        let (mut files, mut secret) = (Few::new(500), 0u64);
        let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
        let mut stopped = Ok(());
        let seen = volume.walk("", &mut |found| {
            stopped = job.go_on();
            if stopped.is_err() {
                return Next::Stop;
            }
            if guard.own.iter().any(|own| found.path == own) {
                return Next::Skip;
            }
            let is = Print::of(&found.stat);
            let Some(place) = (if to.is_empty() { Some(found.path) } else { found.path.strip_prefix(to).and_then(|rest| rest.strip_prefix('/')) }) else {
                return Next::Go;
            };
            // Folders are lost with what is in them.
            if is.kind == Kind::Folder && find(&coming, place).is_none_or(|new| new.kind == Kind::Folder) {
                return Next::Go;
            }
            let lost = match find(&coming, place) {
                Some(new) if *new == is => false,
                Some(_) if question.overwrite == Overwrite::Never => false,
                Some(new) if question.overwrite == Overwrite::Newer && new.kind == is.kind => new.time > is.time,
                Some(_) => true,
                // A file is coming where this one's folder is.
                None => question.exact || place.match_indices('/').any(|(end, _)| find(&coming, &place[..end]).is_some_and(|new| new.kind != Kind::Folder)),
            };
            if lost && is.kind != Kind::Folder && find(&held, found.path) != Some(&is) {
                sum.update(found.path.as_bytes());
                sum.update(b"\0");
                if hidden.matched_path_or_any_parents(found.path, false).is_ignore() {
                    secret += 1;
                } else {
                    files.add(found.path.to_owned(), found.path.len());
                }
            }
            Next::Go
        })?;
        stopped?;
        // What cannot be looked at cannot be promised either.
        let count = files.count() + secret;
        let unseen = if question.exact { seen.unread } else { 0 };
        if count == 0 && unseen == 0 {
            return Ok(());
        }
        sum.update(&unseen.to_le_bytes());
        let sum: String = sum.finish().as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
        if guard.let_go.as_ref() == Some(&sum) {
            return Ok(());
        }
        Err(problem("not_held", "Files would be lost that the backup of now does not hold.").with(json!({ "files": files.items, "count": count, "hidden": secret, "unseen": unseen, "sum": sum })))
    }

    fn disk_is_fine(&self, on: &Volume) -> Result<()> {
        if on.free_on_disk()? < self.tools.limits.keep_free_mb * 1024 * 1024 { Err(problem("disk_full", "The disk of the machine is nearly full.")) } else { Ok(()) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Folder,
    File,
    Link,
    Other,
}

/// The files of a backup. Paths may have thousands of signs, so a sum stands for each: with SHA-256 nobody finds two paths
/// with the same first half.
type Prints = HashMap<[u8; 16], Print>;

fn short(path: &str) -> [u8; 16] {
    *ring::digest::digest(&ring::digest::SHA256, path.as_bytes()).as_ref().first_chunk().expect("it has 32 bytes")
}

fn find<'a>(all: &'a Prints, path: &str) -> Option<&'a Print> {
    all.get(&short(path))
}

/// What a file is known by, as restic does it: when size and time are the same, it is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Print {
    kind: Kind,
    size: u64,
    /// Nanoseconds; nearly three hundred years before and after 1970 fit. Of a folder nothing but its kind counts.
    time: i64,
}

impl Print {
    fn of(stat: &rustix::fs::Stat) -> Self {
        use rustix::fs::FileType;
        let kind = match FileType::from_raw_mode(stat.st_mode) {
            FileType::Directory => return Self { kind: Kind::Folder, size: 0, time: 0 },
            FileType::RegularFile => Kind::File,
            FileType::Symlink => Kind::Link,
            _ => Kind::Other,
        };
        let size = if kind == Kind::File { u64::try_from(stat.st_size).unwrap_or(0) } else { 0 };
        #[allow(clippy::unnecessary_cast, clippy::useless_conversion)]
        Self { kind, size, time: near(i128::from(stat.st_mtime) * 1_000_000_000 + stat.st_mtime_nsec as i128) }
    }

    fn from(kind: &str, size: u64, time: &str) -> Self {
        let kind = match kind {
            "dir" => return Self { kind: Kind::Folder, size: 0, time: 0 },
            "file" => Kind::File,
            "symlink" => Kind::Link,
            _ => Kind::Other,
        };
        Self { kind, size: if kind == Kind::File { size } else { 0 }, time: nanoseconds(time).map_or(i64::MIN, near) }
    }
}

fn near(time: i128) -> i64 {
    i64::try_from(time).unwrap_or(if time < 0 { i64::MIN + 1 } else { i64::MAX })
}

/// "2020-02-02T02:02:02.123456789+01:00" since 1970.
fn nanoseconds(text: &str) -> Option<i128> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let seconds = number(11, 13)? * 3600 + number(14, 16)? * 60 + number(17, 19)?;
    let rest = text.get(19..)?;
    let end = rest.find(['Z', '+', '-'])?;
    let part = rest[..end].trim_start_matches('.');
    let nanos = if part.is_empty() { 0 } else { format!("{part:0<9}").get(..9)?.parse::<i64>().ok()? };
    let zone = &rest[end..];
    let shift = if zone == "Z" { 0 } else { (zone.get(1..3)?.parse::<i64>().ok()? * 60 + zone.get(4..6)?.parse::<i64>().ok()?) * if zone.starts_with('-') { -60 } else { 60 } };
    // Days of the calendar, counted from March so that the extra day of a year is its last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = y.div_euclid(400) * 146_097 + (y.rem_euclid(400) * 365 + y.rem_euclid(400) / 4 - y.rem_euclid(400) / 100) + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(i128::from(days * 86_400 + seconds - shift) * 1_000_000_000 + i128::from(nanos))
}

/// Is there still room? The disk can be asked at any time, but to know what a server uses all of its files have to be
/// counted, so that takes a tenth of the time at most.
struct Pace {
    limit: Option<u64>,
    next: Instant,
}

impl Pace {
    fn new(limit: Option<u64>) -> Self {
        Self { limit, next: Instant::now() }
    }

    fn look(&mut self, restic: &Restic, volume: &Volume) -> Result<()> {
        let start = Instant::now();
        if let Some(limit) = self.limit && start >= self.next {
            if volume.used()? > limit {
                return Err(problem("no_room", "The server has no disk space left."));
            }
            self.next = Instant::now() + start.elapsed() * 10;
        }
        restic.disk_is_fine(volume)
    }
}

/// Files of ours that are not finished yet. They come and go while restic reads.
const HALF: [&str; 2] = ["*.byteprint-part", "*.byteprint-pack"];

/// What a backup does not hold on purpose.
struct LeftOut {
    patterns: Patterns,
    /// A folder counts once, with everything in it.
    paths: Few<(String, &'static str)>,
    /// Should have been left out, but there are too many of them.
    kept_in: Few<String>,
}

/// Lines for restic in a file of ours that goes when it was read.
struct Listed(PathBuf);

impl Listed {
    fn new(temporary: &Temporary, lines: impl Iterator<Item = String>) -> Result<Self> {
        let listed = Self(temporary.0.join(crate::jobs::random_id()));
        let mut file = std::io::BufWriter::new(std::fs::File::create_new(&listed.0)?);
        for line in lines {
            writeln!(file, "{line}")?;
        }
        file.flush()?;
        Ok(listed)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Listed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// May restic see the files of the server?
#[derive(PartialEq, Eq, Clone, Copy)]
enum See {
    Nothing,
    Read,
    Write,
}

impl Running<'_> {
    /// Keeps others from deleting what is read here. Places elsewhere have locks of restic for that.
    fn hold(&self, alone: bool, job: &Job) -> Result<Option<Hold>> {
        match &self.place.store {
            Store::Local { name } => Hold::on(name, alone, job).map(Some),
            _ => Ok(None),
        }
    }

    /// While restic writes into a server, the server can swap a folder for a link at any moment. The box keeps every way out
    /// shut: nothing else on the machine can be written then, neither the backups nor what other jobs use.
    fn command(&self, arguments: &[&str], see: See) -> Result<Command> {
        let restic = self.restic;
        let program = program().ok_or_else(|| problem("not_there", "restic is not installed on the node."))?;
        let own = std::env::current_exe()?;
        let (cache, temporary) = (restic.state.join("restic"), self.temporary.0.clone());
        private_folder(&cache)?;
        let mut limits = Limits::basics();
        limits.run.extend([program.clone(), own.clone()]);
        limits.write.push(temporary.clone());
        if see != See::Write {
            limits.write.push(cache.clone());
        }
        match see {
            See::Nothing => {}
            See::Read => limits.read.push(restic.files.clone()),
            See::Write => limits.write.push(restic.files.clone()),
        }
        // Nothing but the gateway, and without one nothing at all.
        limits.connect = Some(self.gateway.iter().map(|gateway| gateway.port).collect());

        let mut more: Vec<(&str, String)> = Vec::new();
        let mut options = Vec::new();
        let place = match &self.place.store {
            Store::Local { name } => {
                let folder = restic.backups.join(name);
                private_folder(&folder)?;
                if see == See::Write { &mut limits.read } else { &mut limits.write }.push(folder.clone());
                folder.to_string_lossy().into_owned()
            }
            Store::S3 { address, region, key, secret, in_path } => {
                more.extend([("AWS_ACCESS_KEY_ID", key.clone()), ("AWS_SECRET_ACCESS_KEY", secret.clone())]);
                if !region.is_empty() {
                    more.push(("AWS_DEFAULT_REGION", region.clone()));
                }
                if *in_path {
                    options.extend(["-o".to_owned(), "s3.bucket-lookup=path".to_owned()]);
                }
                format!("s3:{address}")
            }
            Store::Sftp { login, folder } => {
                let gateway = self.gateway.as_ref().ok_or_else(|| problem("inside", "No gateway."))?;
                let pipe = Pipe { login: login.clone(), gateway: gateway.port, password: gateway.password().to_owned(), reason: temporary.join(REASON) };
                let _ = std::fs::remove_file(&pipe.reason);
                more.push(("BYTEPRINT_PIPE", serde_json::to_string(&pipe).unwrap_or_default()));
                options.extend(["-o".to_owned(), format!("sftp.command='{}' sftp-pipe", own.display())]);
                format!("sftp:there:{folder}")
            }
        };
        if let Some(gateway) = &self.gateway {
            more.extend([("HTTPS_PROXY", gateway.address()), ("HTTP_PROXY", gateway.address())]);
        }
        let mut command = limits.command(&program)?;
        if see == See::Write {
            command.arg("--no-cache");
            if matches!(self.place.store, Store::Local { .. }) {
                command.arg("--no-lock");
            } else {
                command.args(["--retry-lock", "10m"]);
            }
        }
        command.args(options).args(arguments).envs(more);
        command.env("RESTIC_REPOSITORY", place).env("RESTIC_PASSWORD", &self.place.password).env("RESTIC_CACHE_DIR", cache).env("RESTIC_PROGRESS_FPS", "1");
        command.env("HOME", &temporary).env("TMPDIR", &temporary).env("GOMAXPROCS", "2").env("GOGC", "50");
        command.current_dir(if see == See::Read { &restic.files } else { &temporary });
        Ok(command)
    }

    /// Runs with progress. `each` gets every message, `watch` is called every other second.
    fn follow(&self, job: &Job, mut command: Command, each: &mut dyn FnMut(&Value), watch: &mut dyn FnMut() -> Result<()>) -> Result<End> {
        let mut looked = Instant::now();
        let end = child::run(&mut command, Some(job), None, &mut |line| {
            if let Some(Line::Out(line) | Line::Complaint(line)) = line && let Ok(message) = serde_json::from_str::<Value>(line) {
                if message["message_type"] == "status" {
                    let number = |names: [&str; 2]| names.iter().find_map(|name| message[*name].as_u64()).unwrap_or(0);
                    job.tell(|state| {
                        state.done = number(["bytes_done", "bytes_restored"]);
                        state.total = message["total_bytes"].as_u64();
                        state.files = number(["files_done", "files_restored"]);
                        state.now = cut(message["current_files"][0].as_str().unwrap_or(""), 4096).to_owned();
                    });
                }
                each(&message);
            }
            if looked.elapsed() > Duration::from_secs(2) {
                self.may_go_on()?;
                watch()?;
                looked = Instant::now();
            }
            Ok(())
        })?;
        job.tell(|state| (state.done, state.total, state.files) = (0, None, 0));
        Ok(end)
    }

    /// restic tries again for a long time what will never work.
    fn may_go_on(&self) -> Result<()> {
        if self.gateway.as_ref().is_some_and(Gateway::refused) { Err(problem("address_private", "This address leads into a private network or to this machine.")) } else { Ok(()) }
    }

    fn left(&self) -> Duration {
        self.until.saturating_duration_since(Instant::now())
    }

    /// A short question without progress. In a job it may take longer: a storage far away needs seconds for every word.
    fn ask(&self, arguments: &[&str], fine: &[i32]) -> Result<String> {
        let longest = if self.job.is_question() { self.left() } else { Duration::from_secs(300) };
        let (mut out, mut reason) = (String::new(), None);
        let end = child::run_with(&mut self.command(arguments, See::Nothing)?, Some(&self.job), Some(longest), MOST_ANSWER, &mut |line| {
            self.may_go_on()?;
            if let Some(problem) = self.gateway.as_ref().and_then(|gateway| gateway.trouble(Duration::from_secs(10))) {
                return Err(problem);
            }
            if let Some(Line::Complaint(line)) = line && let Some(why) = why_again(line) {
                if refuses_keys(why) {
                    return Err(self.store(why));
                }
                reason = Some(why.to_owned());
            }
            if let Some(Line::Out(line)) = line {
                if out.len() + line.len() > MOST_ANSWER {
                    return Err(problem("too_many", "There are more backups at this place than the machine can list."));
                }
                out.push_str(line);
                out.push('\n');
            }
            Ok(())
        });
        let end = end.map_err(|error| match reason {
            // It did answer, but never with what was asked for.
            Some(why) if error.code == "too_slow" && !is_slow(&why) => self.store(&why),
            _ => error,
        })?;
        self.fine(&end, fine)?;
        Ok(out)
    }

    fn fine(&self, end: &End, codes: &[i32]) -> Result<()> {
        match end.code {
            Some(code) if codes.contains(&code) => Ok(()),
            _ if self.may_go_on().is_err() => self.may_go_on(),
            Some(10) => Err(problem("no_store", "There are no backups at this place yet.")),
            Some(11) => Err(problem("store_busy", "Somebody else is working on these backups.")),
            Some(12) => Err(problem("wrong_key", "The password does not fit the backups at this place.")),
            _ if end.complaint.contains("No space left") => Err(problem("disk_full", "The disk is full.")),
            // What the way out saw, the pipe to the other machine said, or restic itself.
            _ => Err(self.gateway.as_ref().and_then(|gateway| gateway.trouble(Duration::ZERO)).or_else(|| self.piped()).unwrap_or_else(|| self.store(&last_words(&end.complaint)))),
        }
    }

    /// The reason `sftp-pipe` left.
    fn piped(&self) -> Option<Problem> {
        reason(&std::fs::read(self.temporary.0.join(REASON)).ok()?)
    }

    /// The place itself does not do it. If the keys are the reason, it says so.
    fn store(&self, why: &str) -> Problem {
        let problem = problem("store", self.clean(why));
        if matches!(self.place.store, Store::S3 { .. }) && refuses_keys(why) { problem.exactly("store_keys") } else { problem }
    }

    /// Without anything secret, and not too long.
    fn clean(&self, text: &str) -> String {
        let mut text = text.to_owned();
        let mut secrets = vec![self.place.password.clone()];
        if let Store::S3 { key, secret, .. } = &self.place.store {
            secrets.extend([key.clone(), secret.clone()]);
        }
        secrets.extend(self.gateway.as_ref().map(|gateway| gateway.password().to_owned()));
        for secret in secrets.iter().filter(|secret| !secret.is_empty()) {
            text = text.replace(secret, "***");
        }
        text.chars().take(300).collect()
    }

    /// Makes the place if nothing was ever saved there, and takes away locks that a crash left.
    fn prepare(&self) -> Result<bool> {
        match self.ask(&["cat", "config", "--json", "--no-lock"], &[0]) {
            Err(problem) if problem.code == "no_store" => self.ask(&["init", "--json"], &[0]).map(|_| true),
            Err(problem) => Err(problem),
            Ok(_) => self.unlock().map(|()| false),
        }
    }

    /// Only locks whose program is gone; others stay.
    fn unlock(&self) -> Result<()> {
        self.ask(&["unlock", "--json"], &[0]).map(|_| ())
    }

    /// Bytes the backups of this server need at this place, what they share counted once. Nothing if that takes too long.
    fn space(&self) -> Value {
        let text = self.ask(&["stats", "--json", "--no-lock", "--mode", "raw-data", "--host", self.host], &[0]).unwrap_or_default();
        text.lines().find_map(|line| serde_json::from_str::<Value>(line).ok()).map_or(Value::Null, |stats| stats["total_size"].clone())
    }

    /// Kind, size and time of everything in a backup.
    fn prints(&self, job: &Job, id: &str, wanted: &dyn Fn(&str) -> bool) -> Result<Prints> {
        let mut all = HashMap::new();
        let end = child::run(&mut self.command(&["ls", "--json", "--no-lock", "--recursive", id, "/"], See::Nothing)?, Some(job), None, &mut |line| {
            self.may_go_on()?;
            let Some(Line::Out(line)) = line else { return Ok(()) };
            let Ok(node) = serde_json::from_str::<Value>(line) else { return Ok(()) };
            let (Some(path), Some(kind)) = (node["path"].as_str(), node["type"].as_str()) else { return Ok(()) };
            let path = path.trim_start_matches('/');
            if !path.is_empty() && wanted(path) {
                if all.len() >= MOST_PRINTS {
                    return Err(problem("too_many", "This backup has more files than can be compared. Nothing was changed."));
                }
                all.insert(short(path), Print::from(kind, node["size"].as_u64().unwrap_or(0), node["mtime"].as_str().unwrap_or("")));
            }
            Ok(())
        })?;
        self.fine(&end, &[0])?;
        Ok(all)
    }

    /// Goes through these paths of a backup before they are put somewhere else: is each of them there, and nothing in them
    /// hidden by the egg? Says what the last one is.
    fn look_through(&self, job: &Job, id: &str, paths: &[&str], hidden: &[String]) -> Result<&'static str> {
        let hidden = patterns(hidden)?;
        let mut kind = "folder";
        for path in paths {
            let whole = format!("/{path}");
            let (mut found, mut secret) = (path.is_empty(), false);
            let mut arguments = vec!["ls", "--json", "--no-lock"];
            if !hidden.is_empty() {
                arguments.push("--recursive");
            }
            arguments.extend([id, whole.as_str()]);
            let end = child::run(&mut self.command(&arguments, See::Nothing)?, Some(job), None, &mut |line| {
                self.may_go_on()?;
                let Some(Line::Out(line)) = line else { return Ok(()) };
                let Ok(node) = serde_json::from_str::<Value>(line) else { return Ok(()) };
                let (Some(there), Some(is)) = (node["path"].as_str(), node["type"].as_str()) else { return Ok(()) };
                if there == whole {
                    found = true;
                    kind = if is == "file" { "file" } else { "folder" };
                }
                let inside = path.is_empty() || there == whole || there.strip_prefix(&whole).is_some_and(|rest| rest.starts_with('/'));
                secret |= inside && hidden.matched_path_or_any_parents(there.trim_start_matches('/'), is == "dir").is_ignore();
                Ok(())
            })?;
            self.fine(&end, &[0])?;
            if secret {
                return Err(problem("hidden", "This holds files the egg hides."));
            }
            if !found {
                return Err(problem("not_found", "This is not in the backup."));
            }
        }
        Ok(kind)
    }

    /// The backups of this server, newest first.
    fn snapshots(&self) -> Result<Vec<Value>> {
        let text = self.ask(&["snapshots", "--json", "--no-lock", "--host", self.host], &[0])?;
        let mut all: Vec<Value> = read_snapshots(&text)?.into_iter().filter(|backup| backup.hostname == self.host).map(|backup| {
            let about = backup.summary.unwrap_or_default();
            json!({
                "id": backup.id, "time": backup.time, "tags": backup.tags.unwrap_or_default(),
                "files": about.total_files_processed, "size": about.total_bytes_processed, "added": about.data_added_packed,
            })
        }).collect();
        all.sort_by(|a, b| b["time"].as_str().cmp(&a["time"].as_str()));
        Ok(all)
    }

    /// These backups, but only if they are of this server.
    fn own(&self, ids: &[&str]) -> Result<Vec<Value>> {
        let all = self.snapshots()?;
        let find = |id: &&str| all.iter().find(|backup| backup["id"].as_str().is_some_and(|whole| whole.starts_with(*id))).cloned();
        ids.iter().map(|id| find(id).ok_or_else(|| problem("not_found", "There is no such backup."))).collect()
    }
}

/// The part of restic's answer that is used here. The rest, such as every path of every backup, is not kept.
#[derive(Debug, Deserialize)]
struct Snapshot {
    id: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    summary: Option<Summary>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Summary {
    total_files_processed: Option<u64>,
    total_bytes_processed: Option<u64>,
    data_added_packed: Option<u64>,
}

fn read_snapshots(text: &str) -> Result<Vec<Snapshot>> {
    // Never an empty list because of an answer that could not be read: that would look as if nothing had ever been saved.
    let line = text.lines().find(|line| line.starts_with('[') || line.trim() == "null").ok_or_else(|| problem("store", "restic did not list the backups."))?;
    Ok(serde_json::from_str::<Option<Vec<Snapshot>>>(line).map_err(|error| problem("store", format!("The list of restic cannot be read: {error}")))?.unwrap_or_default())
}

/// restic tries again after most errors, and says why.
fn why_again(line: &str) -> Option<&str> {
    line.split_once(" returned error, retrying after ")?.1.split_once(": ").map(|(_, why)| why.trim())
}

/// Words of S3 that no second try will change.
fn refuses_keys(why: &str) -> bool {
    let why = why.to_ascii_lowercase();
    ["signature we calculated does not match", "signaturedoesnotmatch", "access key id you provided does not exist", "invalidaccesskeyid", "access denied", "accessdenied"].iter().any(|words| why.contains(words))
}

fn is_slow(why: &str) -> bool {
    // A storage that gives up on us in the middle of an answer is one that is too slow, too.
    ["timeout", "timed out", "deadline exceeded", "closed by foreign host", "connection reset", "EOF"].iter().any(|words| why.contains(words))
}

fn until(seconds: u64) -> Instant {
    Instant::now() + Duration::from_secs(seconds.clamp(5, 50))
}

/// The sentence restic ended with. Its last lines often only ask whether something is there, and name the address.
fn last_words(complaint: &str) -> String {
    let read = |line: &str| serde_json::from_str::<Value>(line).ok().and_then(|line| line["message"].as_str().or_else(|| line["error"]["message"].as_str()).map(str::to_owned));
    let told = complaint.lines().rev().find_map(read).unwrap_or_else(|| complaint.to_owned());
    let says = |line: &&str| !line.is_empty() && !line.starts_with("Is there a repository at") && !["s3:", "sftp:", "/"].iter().any(|place| line.starts_with(place));
    let mut lines = told.lines().map(str::trim).filter(says);
    let last = lines.clone().find(|line| line.starts_with("Fatal:")).or_else(|| lines.next_back());
    let last = last.map(|line| why_again(line).unwrap_or(line)).or_else(|| complaint.lines().rev().find_map(why_again));
    last.unwrap_or("restic was ended from outside, or said nothing.").to_owned()
}

/// A file, not a line for restic to pass on: restic often ends before it has read that line.
const REASON: &str = "pipe-reason";

fn reason(text: &[u8]) -> Option<Problem> {
    let told: Value = serde_json::from_slice(text).ok()?;
    let code = ["host_unknown", "host_changed", "sign_in", "key", "no_sftp", "no_connection", "too_slow", "address_private"].into_iter().find(|code| told["code"] == *code)?;
    let problem = problem(code, told["text"].as_str().unwrap_or(""));
    Some(if told["more"].is_object() { problem.with(told["more"].clone()) } else { problem })
}

/// `byteprint-node sftp-pipe`: restic speaks SFTP with us over its input and output, and we carry it to the other machine
/// over a connection with a confirmed key.
pub async fn pipe() -> Result<()> {
    let wrong = || problem("inside", "sftp-pipe is started by restic only.");
    let pipe: Pipe = std::env::var("BYTEPRINT_PIPE").ok().and_then(|text| serde_json::from_str(&text).ok()).ok_or_else(wrong)?;
    let end = carry(&pipe).await;
    if let Err(problem) = &end {
        std::fs::write(&pipe.reason, problem.json().to_string())?;
    }
    end
}

async fn carry(pipe: &Pipe) -> Result<()> {
    let stream = crate::gateway::through(pipe.gateway, &pipe.password, &pipe.login.host, pipe.login.port).await?;
    let session = crate::fetch::sftp::sign_in(&pipe.login, stream).await?;
    let failed = |error: russh::Error| problem("no_connection", error.to_string());
    let channel = session.channel_open_session().await.map_err(failed)?;
    channel.request_subsystem(true, "sftp").await.map_err(|_| problem("no_sftp", "This machine has SSH, but no SFTP."))?;
    let (mut from, mut to) = tokio::io::split(channel.into_stream());
    let (mut input, mut output) = (tokio::io::stdin(), tokio::io::stdout());
    // Either end closing ends it.
    tokio::select! {
        end = tokio::io::copy(&mut input, &mut to) => end?,
        end = tokio::io::copy(&mut from, &mut output) => end?,
    };
    tokio::io::AsyncWriteExt::flush(&mut output).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_restic_says_about_a_place() {
        let again = |why: &str| format!("Stat(<config/>) returned error, retrying after 748ms: {why}");
        let keys = "Stat: The request signature we calculated does not match the signature you provided. Check your key and signing method.";
        let closed = "Stat: Get \"http://a:9000/box\": dial tcp 1.2.3.4:9000: connect: connection refused";
        assert_eq!((why_again(&again(keys)), why_again(&again(closed)), why_again("created new cache")), (Some(keys), Some(closed), None));
        assert!(refuses_keys(keys) && refuses_keys("Stat: Access Denied.") && refuses_keys("The Access Key Id you provided does not exist in our records.") && !refuses_keys(closed) && !refuses_keys("Get \"http://a\": Forbidden"));
        let slow = ["net/http: timeout awaiting response headers", "Get \"http://a/b/?location=\": Connection closed by foreign host http://a/b/?location=. Retry again.", "Stat: Get \"http://a\": EOF", "unexpected EOF", "read tcp 1.2.3.4:5: read: connection reset by peer"];
        assert!(slow.into_iter().all(is_slow) && !is_slow(keys) && !is_slow(closed));
        let end = json!({ "message_type": "exit_error", "code": 1, "message": format!("Fatal: unable to open config file: {closed}\nIs there a repository at the following location?\ns3:http://a:9000/box") }).to_string();
        assert_eq!(last_words(&format!("{}\n{end}", again(keys))), format!("Fatal: unable to open config file: {closed}"));
        assert_eq!(last_words("Fatal: no\nIs there a repository at the following location?\ns3:http://a"), "Fatal: no");
        assert_eq!(last_words(&format!("{}\nIs there a repository at the following location?\ns3:http://a", again(keys))), keys);
        assert!(last_words("").starts_with("restic was ended"));
    }

    #[test]
    fn patterns_mean_exactly_one_path() {
        assert_eq!(exactly("/a/b.txt", true), "/a/b.txt");
        assert_eq!(exactly("/a*[1]?/\\ $HOME\t", true), "/a\\*\\[1]\\?/\\\\[ ]$$HOME[\t]");
        assert_eq!(exactly("/$a\n", false), "/$a[\n]");
        let mut patterns = Patterns::default();
        assert!(patterns.add("/a\nb") && patterns.add("/a\tb"));
        assert_eq!((patterns.lines, patterns.odd), (vec!["/a[\t]b".to_owned()], vec!["/a[\n]b".to_owned()]));
        let mut full = Patterns::default();
        assert!(full.add(&format!("/{}\n", "a".repeat(MOST_ODD - 10))) && !full.add("/another\n") && full.add("/usual"));
    }

    #[test]
    fn a_long_list_is_read_whole_or_not_at_all() {
        let one = json!({ "id": "a".repeat(64), "hostname": "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0", "time": "2026-01-02", "paths": ["/x".repeat(300)], "tags": null });
        let text = json!(vec![one; 3000]).to_string();
        assert!(text.len() > 1024 * 1024);
        // restic writes all of them into one line.
        let mut echo = Command::new("cat");
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), &text).unwrap();
        let mut out = String::new();
        child::run_with(echo.arg(file.path()), None, None, MOST_ANSWER, &mut |line| {
            if let Some(Line::Out(line)) = line {
                out.push_str(line);
            }
            Ok(())
        }).unwrap();
        assert_eq!(by_host(&read_snapshots(&out).unwrap())[0]["backups"], 3000);
        assert_eq!(read_snapshots(&text[..1024 * 1024]).unwrap_err().code, "store");
        assert_eq!((read_snapshots("null\n").unwrap().len(), read_snapshots("[]").unwrap().len(), read_snapshots("").is_err()), (0, 0, true));
    }

    #[test]
    fn what_is_left_out_has_an_end() {
        let mut patterns = Patterns::default();
        let name = format!("/{}", "a".repeat(4000));
        let fit = (0..10_000).filter(|_| patterns.add(&name)).count();
        assert!((4000..4200).contains(&fit) && patterns.lines.len() == fit, "{fit}");
        assert_eq!(size_of::<([u8; 16], Print)>(), 40);
    }

    #[test]
    fn times() {
        assert_eq!(nanoseconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(nanoseconds("2020-02-02T02:02:02.5+01:00"), Some(1_580_605_322_500_000_000));
        assert_eq!(nanoseconds("2024-02-29T23:59:59.000000001-05:30"), Some(1_709_270_999_000_000_001));
        assert_eq!(nanoseconds("1969-12-31T23:59:59Z"), Some(-1_000_000_000));
        assert_eq!(nanoseconds("yesterday"), None);
    }

    #[test]
    fn places() {
        let place = |store: Value| serde_json::from_value::<Place>(json!({ "store": store, "password": "long enough" })).map_err(|e| e.to_string()).and_then(|place| place.check().map_err(|e| e.code.to_owned()));
        assert_eq!(place(json!({ "kind": "local", "name": "main" })), Ok(()));
        for name in ["", "../x", "a/b", "A", "."] {
            assert!(place(json!({ "kind": "local", "name": name })).is_err(), "{name}");
        }
        let s3 = |address: &str| place(json!({ "kind": "s3", "address": address, "key": "k", "secret": "s" }));
        assert_eq!(s3("https://s3.example.com/bucket/folder"), Ok(()));
        for address in ["https://s3.example.com/", "https://127.0.0.1/b", "file:///b", "https://a:b@s3.example.com/b", "https://s3.example.com/b?x=1"] {
            assert!(s3(address).is_err(), "{address}");
        }
        let one = |host: &str, time: &str| serde_json::from_value(json!({ "id": "x", "hostname": host, "time": time, "tags": [time] })).unwrap();
        let (a, b) = ("438a9b95-a9b8-44fb-ae8b-c85800a4b0d0", "dac5beee-30e4-44f6-8ff3-689f195a7906");
        let hosts = by_host(&[one(a, "2026-01-02"), one(b, "2026-01-01"), one(a, "2026-01-03"), one("laptop", "2026-01-04")]);
        assert_eq!(hosts, [json!({ "server": a, "backups": 2, "time": "2026-01-03", "tags": ["2026-01-03"] }), json!({ "server": b, "backups": 1, "time": "2026-01-01", "tags": ["2026-01-01"] })]);
        assert!(is_id("--host").is_err() && is_id("latest").is_err() && is_id("0123abcd").is_ok());
    }
}
