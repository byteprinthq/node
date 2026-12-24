//! Brings files from elsewhere into a server. Where they come from is a `Far`: something with folders and files.
//! Starting the same fetch again goes on where the last one stopped: what is there already, with the same size and time, is
//! left alone, and half a file is continued.
use crate::{
    beneath::{Next, Room, Volume, clean, join},
    config::Limits,
    few::few,
    jobs::Job,
    outside::Outside,
    problem::{Problem, Result, problem},
    search::patterns,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::runtime::Handle;

mod archive;
mod ftp;
pub mod git;
pub mod sftp;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod traps;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Source {
    Sftp(sftp::Login),
    Ftp(ftp::Login),
    Archive(archive::Address),
    Git(git::Address),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    source: Source,
    #[serde(default)]
    folder: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    source: Source,
    /// The folder there whose contents are brought.
    #[serde(default)]
    folder: String,
    /// Only these names in it. Nothing: all.
    #[serde(default)]
    names: Vec<String>,
    /// The folder of the server they go into.
    #[serde(default)]
    to: String,
    #[serde(default)]
    replace: Replace,
    /// Writes nothing and only says what is different here.
    #[serde(default)]
    compare: bool,
    /// If everything lies in one folder, leave that folder out (archives often look so).
    #[serde(default)]
    unwrap: bool,
    /// What the egg hides from people is not written either.
    #[serde(default)]
    hidden: Vec<String>,
    /// Disk space of the server in MB, 0 for no limit.
    disk: u64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Replace {
    #[default]
    Always,
    /// A file that is there stays as it is.
    Never,
    /// A file that is there stays, unless the other one was changed later. If that is not known, it stays.
    Newer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Folder,
    File,
    /// Links to folders, pipes and the like.
    Other,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub size: u64,
    pub modified: Option<i64>,
    #[serde(skip)]
    pub executable: bool,
}

pub trait Far {
    fn list(&mut self, folder: &str, room: &mut Space) -> Result<Vec<Item>>;
    fn open(&mut self, path: &str, from: u64) -> Result<Box<dyn Read + '_>>;
}

/// Bytes for the names another machine tells, of a whole fetch and of one look.
const LISTED: usize = if cfg!(test) { 512 * 1024 } else { 96 * 1024 * 1024 };
const LOOKED: usize = if cfg!(test) { 512 * 1024 } else { 16 * 1024 * 1024 };
/// One folder has to be told by then.
const TOLD: Duration = Duration::from_secs(600);

/// The other machine says how many names there are, and how long they are. So there is an end to it here.
pub struct Space {
    left: usize,
    until: Instant,
}

impl Space {
    fn new(left: usize) -> Self {
        Self { left, until: Instant::now() + TOLD }
    }

    fn take(&mut self, bytes: usize) -> Result<()> {
        self.left = self.left.checked_sub(bytes).ok_or_else(|| problem("too_many", "The other machine names more files than this one can hold at once. Bring them folder by folder."))?;
        self.in_time()
    }

    fn in_time(&self) -> Result<()> {
        if Instant::now() > self.until { Err(problem("too_slow", "The other machine did not come to the end of a folder.")) } else { Ok(()) }
    }

    /// Every item needs this much besides its name.
    fn add(&mut self, items: &mut Vec<Item>, item: Item) -> Result<()> {
        self.take(item.name.len() + 128)?;
        items.push(item);
        Ok(())
    }
}

/// What the parts need to do their work.
#[derive(Clone)]
pub struct Tools {
    pub outside: Outside,
    pub handle: Handle,
    pub limits: Limits,
    /// Our own folder for things on their way.
    pub work: PathBuf,
}

/// A name another machine told us, before it becomes a name here.
fn usable(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && name.len() <= 255 && !name.contains(['/', '\0'])
}

fn far(source: &Source, tools: &Tools, job: &Arc<Job>) -> Result<Box<dyn Far>> {
    Ok(match source {
        Source::Sftp(login) => Box::new(sftp::Sftp::connect(login, tools, job)?),
        Source::Ftp(login) => Box::new(ftp::Ftp::connect(login, tools, job)?),
        Source::Archive(_) | Source::Git(_) => return Err(problem("question", "This is fetched as a whole.")),
    })
}

/// What a person sees before choosing: folders and files, or branches.
pub fn look(job: &Arc<Job>, question: &Look, tools: &Tools) -> Result<Value> {
    match &question.source {
        Source::Archive(address) => tools.handle.block_on(job.during(address.look(tools))),
        Source::Git(address) => address.look(tools, job),
        source => {
            let mut items = far(source, tools, job)?.list(&question.folder, &mut Space::new(LOOKED))?;
            items.retain(|item| usable(&item.name));
            items.sort_by(|a, b| (a.kind != Kind::Folder).cmp(&(b.kind != Kind::Folder)).then_with(|| a.name.cmp(&b.name)));
            let all = items.len() as u64;
            items.truncate(5000);
            let items = few(items.iter().map(|item| json!(item)).collect(), 5000).items;
            Ok(json!({ "more": all > items.len() as u64, "all": all, "items": items }))
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    files: u64,
    bytes: u64,
    /// There already, unchanged.
    same: u64,
    /// There already and not to be replaced.
    kept: u64,
    /// Links, names that cannot be used, and what the egg hides.
    left_out: u64,
    failed: u64,
    /// The first ones that failed: path and code.
    problems: Vec<(String, &'static str)>,
}

/// The answer of `compare`.
#[derive(Debug, Default, Serialize)]
pub struct Compared {
    /// Everything there.
    files: u64,
    bytes: u64,
    same: u64,
    missing: u64,
    missing_bytes: u64,
    different: u64,
    /// Of the different ones: here changed later than there.
    newer_here: u64,
    /// Of the different ones: there changed later than here. `newer` brings exactly these.
    newer_there: u64,
    /// Of the different ones: another size.
    other_size: u64,
    /// As big as here, but the other machine does not tell the time.
    time_unknown: u64,
    left_out: u64,
    /// The first ones: path and `missing`, `size`, `time` or `kind` (a folder or link is in its place).
    differ: Vec<(String, &'static str)>,
}

/// What was asked for. A folder is written down once, and not again for every file in it.
#[derive(Default)]
struct Listed {
    /// How it is called there and here. The first one is where everything goes.
    folders: Vec<(String, String)>,
    wanted: Vec<(usize, Item)>,
}

impl Listed {
    fn paths(&self, folder: usize, item: &Item) -> (String, String) {
        let (far, here) = &self.folders[folder];
        (far_join(far, &item.name), join(here, &item.name))
    }
}

pub fn check(order: &Order) -> Result<()> {
    clean(&order.to)?;
    patterns(&order.hidden)?;
    if order.names.iter().any(|name| !usable(name)) {
        return Err(problem("path", "This is not a usable name."));
    }
    match &order.source {
        Source::Archive(_) | Source::Git(_) if order.compare => Err(problem("question", "Only SFTP and FTP can be compared.")),
        Source::Git(address) => address.check(),
        _ => Ok(()),
    }
}

pub fn fetch(job: &Arc<Job>, volume: &Volume, order: &Order, tools: &Tools) -> Result<Value> {
    job.step("measuring");
    if order.compare {
        // Nothing is written, so the disk does not matter.
        let room = Room::measure(volume, 0, 0)?;
        let mut writer = Writer::new(job, volume, &room, order, tools.limits.files)?;
        return Ok(json!(writer.compare(far(&order.source, tools, job)?.as_mut())?));
    }
    volume.may_write(&order.to)?;
    let room = Room::measure(volume, order.disk, tools.limits.keep_free_mb)?;
    let mut writer = Writer::new(job, volume, &room, order, tools.limits.files)?;
    match &order.source {
        Source::Archive(address) => {
            let download = address.download(job, &room, tools)?;
            archive::unpack(&download.file, &mut writer)?;
        }
        Source::Git(address) => {
            let folder = address.clone_into_work(job, &room, tools)?;
            writer.copy(Box::new(Inside(Volume::plain(&folder.path().join("files"))?)), &mut || Err(problem("failed", "The copy is gone.")))?;
        }
        source => writer.copy(far(source, tools, job)?, &mut || far(source, tools, job))?,
    }
    Ok(json!(writer.report))
}

/// A folder of our own as a source.
struct Inside(Volume);

impl Far for Inside {
    fn list(&mut self, folder: &str, room: &mut Space) -> Result<Vec<Item>> {
        let (mut items, mut end) = (Vec::new(), Ok(()));
        self.0.walk(folder, &mut |found| {
            if found.path != ".git" {
                let kind = if found.is_folder() { Kind::Folder } else if found.is_file() { Kind::File } else { Kind::Other };
                end = room.add(&mut items, Item { name: found.name.to_owned(), kind, size: found.size(), modified: None, executable: found.stat.st_mode & 0o100 != 0 });
            }
            if end.is_err() { Next::Stop } else { Next::Skip }
        })?;
        end?;
        Ok(items)
    }

    fn open(&mut self, path: &str, from: u64) -> Result<Box<dyn Read + '_>> {
        use std::io::{Seek, SeekFrom};
        let mut file = self.0.read(path)?;
        file.seek(SeekFrom::Start(from))?;
        Ok(Box::new(file))
    }
}

pub struct Writer<'a> {
    job: &'a Job,
    volume: &'a Volume,
    room: &'a Room,
    order: &'a Order,
    hidden: ignore::gitignore::Gitignore,
    to: String,
    most: u64,
    seen: u64,
    report: Report,
}

impl<'a> Writer<'a> {
    fn new(job: &'a Job, volume: &'a Volume, room: &'a Room, order: &'a Order, most: u64) -> Result<Self> {
        Ok(Self { job, volume, room, order, hidden: patterns(&order.hidden)?, to: clean(&order.to)?, most, seen: 0, report: Report::default() })
    }
}

impl Writer<'_> {
    fn is_hidden(&self, path: &str, folder: bool) -> bool {
        self.hidden.matched_path_or_any_parents(path, folder).is_ignore()
    }

    fn count(&mut self) -> Result<()> {
        self.seen += 1;
        if self.seen > self.most { Err(problem("too_many", "More files than the machine allows in one go.")) } else { Ok(()) }
    }

    /// The folders and files of a `Far` that were asked for. Writes nothing.
    fn list(&mut self, far: &mut dyn Far) -> Result<Listed> {
        self.job.step("listing");
        let mut room = Space::new(LISTED);
        let mut next = |far: &mut dyn Far, folder: &str| {
            room.until = Instant::now() + TOLD;
            far.list(folder, &mut room)
        };
        let mut folder = self.order.folder.clone();
        let mut items = next(far, &folder)?;
        if self.order.unwrap && self.order.names.is_empty() && let [only] = items.as_slice() && only.kind == Kind::Folder && usable(&only.name) {
            folder = far_join(&folder, &only.name);
            items = next(far, &folder)?;
        }
        if !self.order.names.is_empty() {
            items.retain(|item| self.order.names.contains(&item.name));
            if items.is_empty() {
                return Err(problem("not_found", "None of these is there."));
            }
        }
        let mut listed = Listed { folders: vec![(folder, self.to.clone())], wanted: Vec::new() };
        // Only the paths of folders are written down for later, never the contents of more than one.
        let (mut at, mut paths) = (0, 0);
        loop {
            for item in items {
                self.job.go_on()?;
                self.count()?;
                let (there, path) = listed.paths(at, &item);
                if !usable(&item.name) || item.kind == Kind::Other || clean(&path).is_err() || self.is_hidden(&path, item.kind == Kind::Folder) {
                    self.report.left_out += 1;
                } else if item.kind == Kind::Folder {
                    paths += there.len() + path.len();
                    if paths > LISTED {
                        return Err(problem("too_many", "The other machine names more folders than this one can hold at once."));
                    }
                    listed.folders.push((there, path));
                } else {
                    listed.wanted.push((at, item));
                }
            }
            self.job.tell(|state| {
                state.files = listed.wanted.len() as u64;
                state.now.clone_from(&listed.folders[at].1);
            });
            at += 1;
            let Some((folder, _)) = listed.folders.get(at) else { return Ok(listed) };
            items = next(far, folder)?;
        }
    }

    fn compare(&mut self, far: &mut dyn Far) -> Result<Compared> {
        let listed = self.list(far)?;
        self.job.step("comparing");
        let mut end = Compared { files: listed.wanted.len() as u64, left_out: self.report.left_out, ..Compared::default() };
        for (folder, item) in &listed.wanted {
            self.job.go_on()?;
            end.bytes = end.bytes.saturating_add(item.size);
            let here = listed.paths(*folder, item).1;
            let code = match self.volume.stat(&here) {
                Err(_) => {
                    end.missing += 1;
                    end.missing_bytes = end.missing_bytes.saturating_add(item.size);
                    "missing"
                }
                Ok(stat) if !is_file(&stat) => {
                    end.different += 1;
                    "kind"
                }
                Ok(stat) => {
                    let size = u64::try_from(stat.st_size) == Ok(item.size);
                    match item.modified {
                        None if size => {
                            end.time_unknown += 1;
                            continue;
                        }
                        Some(time) if size && time == stat.st_mtime => {
                            end.same += 1;
                            continue;
                        }
                        time => {
                            end.different += 1;
                            end.other_size += u64::from(!size);
                            end.newer_here += u64::from(time.is_some_and(|time| stat.st_mtime > time));
                            end.newer_there += u64::from(time.is_some_and(|time| stat.st_mtime < time));
                        }
                    }
                    if size { "time" } else { "size" }
                }
            };
            if end.differ.len() < 100 {
                end.differ.push((here, code));
            }
        }
        Ok(end)
    }

    /// Bytes that will be there more than now, so that a copy that cannot fit does not begin.
    fn needed(&self, listed: &Listed) -> u64 {
        let (mut new, mut old) = (0u64, 0u64);
        for (folder, item) in &listed.wanted {
            let here = listed.paths(*folder, item).1;
            let there = self.volume.stat(&here).ok();
            if there.as_ref().is_some_and(|stat| self.decide(stat, item.size, item.modified) != Decision::Bring) {
                continue;
            }
            new = new.saturating_add(item.size);
            old += self.volume.half(&here) + there.map_or(0, |stat| if is_file(&stat) && stat.st_nlink == 1 { u64::try_from(stat.st_size).unwrap_or(0) } else { 0 });
        }
        new.saturating_sub(old)
    }

    /// Everything of a `Far`: first a list, so that the size is known, then file by file.
    fn copy(&mut self, mut far: Box<dyn Far + '_>, connect: &mut dyn FnMut() -> Result<Box<dyn Far>>) -> Result<()> {
        let listed = self.list(far.as_mut())?;
        self.room.fits(self.needed(&listed))?;
        for (_, folder) in listed.folders.iter().skip(1) {
            self.job.go_on()?;
            match self.volume.make_folder(folder) {
                Err(problem) if matches!(problem.code, "not_folder" | "link" | "path" | "not_ours") => self.fail(folder, problem.code),
                other => drop(other?),
            }
        }
        let bytes = listed.wanted.iter().fold(0u64, |all, (_, item)| all.saturating_add(item.size));
        self.job.tell(|state| {
            state.step = "files".into();
            state.files = 0;
            state.total = Some(bytes);
        });

        let mut lost = 0;
        for (folder, item) in &listed.wanted {
            let (there, here) = listed.paths(*folder, item);
            while let Err(problem) = self.one(far.as_mut(), &there, &here, item) {
                if matches!(problem.code, "not_found" | "no_access" | "not_ours" | "not_file" | "not_folder" | "link" | "path" | "exists") {
                    self.fail(&here, problem.code);
                    break;
                }
                if matches!(problem.code, "stopped" | "no_room" | "disk_full") {
                    return Err(problem);
                }
                // The connection broke. A few new ones, later and later.
                loop {
                    lost += 1;
                    if lost > 4 {
                        return Err(problem);
                    }
                    self.pause(lost * lost * 2)?;
                    if let Ok(new) = connect() {
                        far = new;
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn pause(&self, seconds: u64) -> Result<()> {
        for _ in 0..seconds * 5 {
            self.job.go_on()?;
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    fn fail(&mut self, path: &str, code: &'static str) {
        self.report.failed += 1;
        if self.report.problems.len() < 100 {
            self.report.problems.push((path.to_owned(), code));
        }
    }

    fn one(&mut self, far: &mut dyn Far, path: &str, here: &str, item: &Item) -> Result<()> {
        self.job.go_on()?;
        let before = self.job.state().done;
        self.job.tell(|state| {
            here.clone_into(&mut state.now);
            state.files += 1;
        });
        let there = self.there(here, item.size, item.modified);
        if there {
            self.job.tell(|state| state.done = state.done.saturating_add(item.size));
            return Ok(());
        }
        let mut file = self.volume.write(here, self.room, item.modified)?;
        if file.size() > item.size {
            file.start_over()?;
        }
        let end = far.open(path, file.size()).and_then(|mut reader| {
            self.job.tell(|state| state.done += file.size());
            pour(self.job, reader.as_mut(), &mut file)
        });
        match end {
            Ok(bytes) => {
                file.done(item.modified, item.executable)?;
                self.report.files += 1;
                self.report.bytes += bytes;
                Ok(())
            }
            Err(problem) => {
                self.job.tell(|state| {
                    state.done = before;
                    state.files -= 1;
                });
                // What has arrived is the start of the next try.
                if matches!(problem.code, "not_found" | "no_access" | "no_room" | "disk_full") { drop(file) } else { file.leave(item.modified) }
                Err(problem)
            }
        }
    }

    /// Is the file here already, or not to be replaced?
    fn there(&mut self, path: &str, size: u64, modified: Option<i64>) -> bool {
        let Ok(stat) = self.volume.stat(path) else { return false };
        let decision = self.decide(&stat, size, modified);
        self.report.same += u64::from(decision == Decision::Same);
        self.report.kept += u64::from(decision == Decision::Keep);
        decision != Decision::Bring
    }

    fn decide(&self, stat: &rustix::fs::Stat, size: u64, modified: Option<i64>) -> Decision {
        match self.order.replace {
            Replace::Never => Decision::Keep,
            _ if is_file(stat) && u64::try_from(stat.st_size) == Ok(size) && modified == Some(stat.st_mtime) => Decision::Same,
            Replace::Newer if modified.is_none_or(|time| time <= stat.st_mtime) => Decision::Keep,
            _ => Decision::Bring,
        }
    }

    /// One entry of an archive. `path` is what the archive says.
    pub fn entry(&mut self, path: &str, content: Option<&mut dyn Read>, size: u64, modified: Option<i64>, executable: bool) -> Result<()> {
        self.job.go_on()?;
        self.count()?;
        let Ok(path) = clean(path) else {
            self.report.left_out += 1;
            return Ok(());
        };
        let first = path.split('/').next().unwrap_or("");
        if path.is_empty() {
            return Ok(());
        }
        let here = join(&self.to, &path);
        if self.is_hidden(&here, content.is_none()) || !(self.order.names.is_empty() || self.order.names.iter().any(|name| name == first)) {
            self.report.left_out += u64::from(content.is_some());
            return Ok(());
        }
        let Some(content) = content else {
            return match self.volume.make_folder(&here) {
                Err(problem) if matches!(problem.code, "not_folder" | "link" | "path" | "not_ours") => {
                    self.fail(&here, problem.code);
                    Ok(())
                }
                other => other.map(|_| ()),
            };
        };
        self.job.tell(|state| {
            state.now.clone_from(&here);
            state.files += 1;
        });
        if self.there(&here, size, modified) {
            return Ok(());
        }
        let end = self.volume.write(&here, self.room, None).and_then(|mut file| {
            let bytes = pour(self.job, content, &mut file)?;
            file.done(modified, executable)?;
            Ok(bytes)
        });
        match end {
            Ok(bytes) => {
                self.report.files += 1;
                self.report.bytes += bytes;
                Ok(())
            }
            Err(problem) if matches!(problem.code, "not_folder" | "link" | "path" | "not_file" | "no_access" | "not_ours") => {
                self.fail(&here, problem.code);
                Ok(())
            }
            Err(problem) => Err(problem),
        }
    }

    pub fn left_out(&mut self) -> Result<()> {
        self.count()?;
        self.report.left_out += 1;
        Ok(())
    }

    pub fn bytes(&self) -> u64 {
        self.job.state().done
    }

    pub fn unwraps(&self) -> bool {
        self.order.unwrap
    }
}

/// What happens with a file that is here already.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Same,
    Keep,
    Bring,
}

fn is_file(stat: &rustix::fs::Stat) -> bool {
    rustix::fs::FileType::from_raw_mode(stat.st_mode) == rustix::fs::FileType::RegularFile
}

fn far_join(folder: &str, name: &str) -> String {
    if folder.is_empty() || folder.ends_with('/') { format!("{folder}{name}") } else { format!("{folder}/{name}") }
}

/// Copies with progress. A stop is felt within one piece.
pub fn pour(job: &Job, from: &mut (impl Read + ?Sized), to: &mut impl Write) -> Result<u64> {
    let mut piece = vec![0u8; 128 * 1024];
    let mut bytes = 0u64;
    loop {
        job.go_on()?;
        let read = match from.read(&mut piece) {
            Ok(0) => return Ok(bytes),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(Problem::from(error)),
        };
        to.write_all(&piece[..read])?;
        bytes += read as u64;
        job.tell(|state| state.done += read as u64);
    }
}
