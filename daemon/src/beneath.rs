//! The files of one server, and nothing else. Every path is opened by the kernel from the folder of the server
//! (`openat2`), and the kernel refuses `..`, links and other disks on the way. Nothing is checked first and opened
//! later, so a server that swaps a folder for a link in the meantime gains nothing.
use crate::{
    auth::is_uuid,
    problem::{Problem, Result, problem},
};
use rustix::{
    fd::{AsFd, BorrowedFd, OwnedFd},
    fs::{self, Access, AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, ResolveFlags, Stat, Timespec, Timestamps},
    io::Errno,
};
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::Write,
    os::unix::ffi::OsStrExt,
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

/// Folders inside folders inside folders. Deeper ones are left out.
const DEEPEST: usize = 100;

const STRICT: ResolveFlags = ResolveFlags::BENEATH.union(ResolveFlags::NO_SYMLINKS).union(ResolveFlags::NO_MAGICLINKS).union(ResolveFlags::NO_XDEV);

/// Refused while writing: what is there belongs to somebody else. Wings makes the folder of a new server as root and hands
/// it over at the first start.
fn not_ours(error: Errno) -> Problem {
    match error {
        Errno::ACCESS | Errno::PERM => problem("not_ours", "This belongs to another user of the machine. Wings hands it over when the server starts."),
        other => other.into(),
    }
}

/// `openat2` with all the rules. The kernel answers EAGAIN when something was renamed in that moment.
fn open(at: BorrowedFd<'_>, path: &str, flags: OFlags, mode: Mode) -> Result<OwnedFd, Errno> {
    let mut tries = 0;
    loop {
        match fs::openat2(at, path, flags | OFlags::CLOEXEC | OFlags::NOFOLLOW, mode, STRICT) {
            Err(Errno::AGAIN | Errno::INTR) if tries < 50 => tries += 1,
            other => return other,
        }
    }
}

/// Nothing here is safe without `openat2`, so without it the program does not even start.
pub fn check(folder: &Path) -> Result<()> {
    let folder_there = fs::open(folder, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty()).map_err(|error| problem("config", format!("{}: {error}", folder.display())))?;
    match open(folder_there.as_fd(), ".", OFlags::PATH | OFlags::DIRECTORY, Mode::empty()) {
        Ok(_) => Ok(()),
        Err(error) => Err(problem("config", format!("The kernel or the service unit does not allow openat2 ({error}). It needs Linux 5.6, and no RestrictSUIDSGID in the unit."))),
    }
}

/// A path as a person or another machine gives it, as names joined by `/`. Empty is the folder of the server itself.
pub fn clean(path: &str) -> Result<String> {
    let mut names = Vec::new();
    for name in path.split('/') {
        match name {
            "" | "." => {}
            ".." => return Err(problem("path", "A path may not lead upwards.")),
            name if name.len() > 255 || name.contains('\0') => return Err(problem("path", "This is not a usable name.")),
            name => names.push(name),
        }
    }
    let path = names.join("/");
    if path.len() > 3800 || names.len() > DEEPEST { Err(problem("path", "This path is too long.")) } else { Ok(path) }
}

pub fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") }
}

fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

pub struct Volume {
    root: OwnedFd,
}

/// Something that was found on a walk.
pub struct Found<'a> {
    folder: BorrowedFd<'a>,
    pub name: &'a str,
    /// From the folder of the server.
    pub path: &'a str,
    pub stat: Stat,
}

#[derive(PartialEq, Eq)]
pub enum Next {
    Go,
    /// Not into this folder.
    Skip,
    Stop,
}

impl Found<'_> {
    pub fn is_folder(&self) -> bool {
        FileType::from_raw_mode(self.stat.st_mode) == FileType::Directory
    }

    pub fn is_file(&self) -> bool {
        FileType::from_raw_mode(self.stat.st_mode) == FileType::RegularFile
    }

    pub fn size(&self) -> u64 {
        u64::try_from(self.stat.st_size).unwrap_or(0)
    }

    pub fn open(&self) -> Result<File> {
        regular(open(self.folder, self.name, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty())?)
    }
}

/// Only real files: a pipe would keep us waiting, a device is nothing for us.
fn regular(fd: OwnedFd) -> Result<File> {
    match FileType::from_raw_mode(fs::fstat(&fd)?.st_mode) {
        FileType::RegularFile => Ok(File::from(fd)),
        FileType::Directory => Err(problem("not_file", "This is a folder.")),
        _ => Err(problem("not_file", "This is not an ordinary file.")),
    }
}

/// How much was seen and how much could not be read.
#[derive(Default, Debug, Clone, Copy, serde::Serialize)]
pub struct Seen {
    pub files: u64,
    pub folders: u64,
    /// Could not be opened, or too deep.
    pub unread: u64,
}

impl Volume {
    /// The folder of a server. `volumes` itself is the owner's setting and may be a link.
    pub fn open(volumes: &Path, server: &str) -> Result<Self> {
        if !is_uuid(server) {
            return Err(problem("not_found", "This server is not on this node."));
        }
        let all = fs::open(volumes, OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())?;
        let rules = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
        match fs::openat2(&all, server, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty(), rules) {
            Ok(root) => Ok(Self { root }),
            Err(Errno::NOENT) => Err(problem("not_found", "This server is not on this node.")),
            Err(error) => Err(error.into()),
        }
    }

    /// A folder of our own, such as a fresh copy of a repository. Its contents are no more trusted than a server's.
    pub fn plain(folder: &Path) -> Result<Self> {
        Ok(Self { root: fs::open(folder, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC, Mode::empty())? })
    }

    fn folder(&self, path: &str) -> Result<OwnedFd> {
        let path = if path.is_empty() { "." } else { path };
        Ok(open(self.root.as_fd(), path, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())?)
    }

    pub fn read(&self, path: &str) -> Result<File> {
        regular(open(self.root.as_fd(), &clean(path)?, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty())?)
    }

    pub fn stat(&self, path: &str) -> Result<Stat> {
        let path = clean(path)?;
        let (folder, name) = split(&path);
        let folder = self.folder(folder)?;
        Ok(if name.is_empty() { fs::fstat(&folder)? } else { fs::statat(&folder, name, AtFlags::SYMLINK_NOFOLLOW)? })
    }

    /// Makes the folder and the ones above it that are missing.
    pub fn make_folder(&self, path: &str) -> Result<OwnedFd> {
        let path = clean(path)?;
        let mut here = self.folder("")?;
        for name in path.split('/').filter(|name| !name.is_empty()) {
            match fs::mkdirat(&here, name, Mode::from_raw_mode(0o755)) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(error) => return Err(not_ours(error)),
            }
            here = open(here.as_fd(), name, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty())?;
        }
        Ok(here)
    }

    /// Could something be made at this path? Asked before long work, of the nearest folder that is there.
    pub fn may_write(&self, path: &str) -> Result<()> {
        let path = clean(path)?;
        let mut path = path.as_str();
        loop {
            match self.folder(path) {
                Ok(folder) => return fs::accessat(&folder, ".", Access::WRITE_OK | Access::EXEC_OK, AtFlags::empty()).map_err(not_ours),
                Err(problem) if problem.code == "not_found" && !path.is_empty() => path = split(path).0,
                Err(problem) => return Err(problem),
            }
        }
    }

    /// A new file beside its later place. Nothing is ever written into a file that is there: a file with a second name
    /// (a hard link) would change at both places. `go_on` keeps what an earlier try left of a file with this time.
    pub fn write<'q>(&self, path: &str, room: &'q Room, go_on: Option<i64>) -> Result<NewFile<'q>> {
        let path = clean(path)?;
        let (folder, name) = split(&path);
        if name.is_empty() {
            return Err(problem("path", "A file needs a name."));
        }
        let folder = self.make_folder(folder)?;
        let part = part_name(name);
        let flags = OFlags::WRONLY | OFlags::NONBLOCK;
        let mode = Mode::from_raw_mode(0o644);
        let mut file = None;
        if go_on.is_some()
            && let Ok(fd) = open(folder.as_fd(), &part, flags | OFlags::APPEND, Mode::empty()) {
            let stat = fs::fstat(&fd)?;
            if FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile && stat.st_nlink == 1 && go_on == Some(stat.st_mtime) {
                file = Some((File::from(fd), u64::try_from(stat.st_size).unwrap_or(0)));
            }
        }
        let (file, size) = match file {
            Some(found) => found,
            None => {
                if let Ok(stat) = fs::statat(&folder, &part, AtFlags::SYMLINK_NOFOLLOW) {
                    fs::unlinkat(&folder, &part, AtFlags::empty()).map_err(not_ours)?;
                    room.give_back(u64::try_from(stat.st_size).unwrap_or(0));
                }
                (File::from(open(folder.as_fd(), &part, flags | OFlags::CREATE | OFlags::EXCL, mode).map_err(not_ours)?), 0)
            }
        };
        Ok(NewFile { folder, name: name.to_owned(), part, file, size, room, kept: false })
    }

    /// Bytes an earlier try left of this file.
    pub fn half(&self, path: &str) -> u64 {
        let (folder, name) = split(path);
        self.stat(&join(folder, &part_name(name))).map_or(0, |stat| u64::try_from(stat.st_size).unwrap_or(0))
    }

    /// Gives a file a name in its folder that nobody has yet.
    pub fn rename_new(&self, path: &str, name: &str) -> Result<()> {
        let (folder, before) = split(path);
        let folder = self.folder(folder)?;
        regular(open(folder.as_fd(), before, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty())?)?;
        fs::renameat_with(&folder, before, &folder, name, RenameFlags::NOREPLACE).map_err(not_ours)
    }

    /// Only an empty one.
    pub fn remove_folder(&self, path: &str) -> Result<()> {
        let path = clean(path)?;
        let (folder, name) = split(&path);
        fs::unlinkat(self.folder(folder)?, name, AtFlags::REMOVEDIR).map_err(not_ours)
    }

    pub fn remove_file(&self, path: &str) -> Result<()> {
        let path = clean(path)?;
        let (folder, name) = split(&path);
        fs::unlinkat(self.folder(folder)?, name, AtFlags::empty()).map_err(not_ours)
    }

    /// Goes through everything below a folder, names in order, without following links.
    pub fn walk(&self, from: &str, each: &mut dyn FnMut(&Found<'_>) -> Next) -> Result<Seen> {
        let from = clean(from)?;
        let mut seen = Seen::default();
        walk(&self.folder(&from)?, &from, 0, NAMES, &mut seen, each)?;
        Ok(seen)
    }

    /// Bytes in use, counted as Wings counts them: a file with several names counts once.
    pub fn used(&self) -> Result<u64> {
        let mut twice = Twice::default();
        let mut used = 0;
        self.walk("", &mut |found| {
            if found.is_file() && twice.first(&found.stat) {
                used += found.size();
            }
            Next::Go
        })?;
        Ok(used)
    }

    /// Bytes free on the disk below.
    pub fn free_on_disk(&self) -> Result<u64> {
        free_at(&self.root)
    }
}

pub fn part_name(name: &str) -> String {
    // Names may have 255 bytes. A cut has to fall between two letters.
    let mut end = name.len().min(230);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    format!(".{}.byteprint-part", &name[..end])
}

/// Files with several names that were counted before.
#[derive(Default)]
pub struct Twice(HashSet<u64>);

impl Twice {
    pub fn first(&mut self, stat: &Stat) -> bool {
        // All of them are on the same disk: a walk does not go to another one.
        stat.st_nlink < 2 || self.0.len() > 1_000_000 || self.0.insert(stat.st_ino)
    }
}

/// Bytes for the names of all folders a walk is in at the same moment.
const NAMES: usize = if cfg!(test) { 64 * 1024 } else { 32 * 1024 * 1024 };

/// A folder may have millions of files. Their names are read in parts, and each part in order. `room` is for this folder and
/// all below it: a quarter each, so that a hundred folders in each other also have some.
fn walk(folder: &OwnedFd, path: &str, depth: usize, room: usize, seen: &mut Seen, each: &mut dyn FnMut(&Found<'_>) -> Next) -> Result<Next> {
    let part = (room / 4).max(16 * 1024);
    let mut entries = Dir::read_from(folder)?;
    let mut over = false;
    while !over {
        let (mut names, mut left) = (Vec::new(), part);
        while left > 0 {
            match entries.next() {
                None => {
                    over = true;
                    break;
                }
                Some(Err(_)) => {
                    seen.unread += 1;
                    over = true;
                    break;
                }
                Some(Ok(entry)) => match entry.file_name().to_str() {
                    Ok("." | "..") => {}
                    Ok(name) => {
                        names.push(name.to_owned());
                        left = left.saturating_sub(name.len() + 48);
                    }
                    // A name that is not text cannot be sent to the panel.
                    Err(_) => seen.unread += 1,
                },
            }
        }
        names.sort_unstable();
        for name in &names {
            let path = join(path, name);
            let Ok(stat) = fs::statat(folder, name.as_str(), AtFlags::SYMLINK_NOFOLLOW) else { continue };
            let found = Found { folder: folder.as_fd(), name, path: &path, stat };
            let is_folder = found.is_folder();
            if is_folder {
                seen.folders += 1;
            } else {
                seen.files += 1;
            }
            match each(&found) {
                Next::Stop => return Ok(Next::Stop),
                Next::Go if is_folder => {
                    if depth + 1 >= DEEPEST {
                        seen.unread += 1;
                        continue;
                    }
                    match open(folder.as_fd(), name, OFlags::RDONLY | OFlags::DIRECTORY, Mode::empty()) {
                        Ok(inner) => {
                            if walk(&inner, &path, depth + 1, room - room / 4, seen, each)? == Next::Stop {
                                return Ok(Next::Stop);
                            }
                        }
                        Err(Errno::NOENT) => {}
                        Err(_) => seen.unread += 1,
                    }
                }
                _ => {}
            }
        }
    }
    Ok(Next::Go)
}

/// What is free on one disk of the machine. All jobs take from the same number, and it is measured again every second,
/// because the servers write, too.
struct Disk(Mutex<(Instant, u64)>);

static DISKS: Mutex<BTreeMap<u64, Arc<Disk>>> = Mutex::new(BTreeMap::new());

fn free_at(place: &OwnedFd) -> Result<u64> {
    let disk = fs::fstatvfs(place)?;
    Ok(disk.f_bavail.saturating_mul(disk.f_frsize))
}

impl Disk {
    fn of(place: &OwnedFd) -> Result<Arc<Self>> {
        let (device, free) = (fs::fstat(place)?.st_dev, free_at(place)?);
        let mut all = DISKS.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(all.entry(device).or_insert_with(|| Arc::new(Self(Mutex::new((Instant::now(), free))))).clone())
    }

    fn change<T>(&self, place: &OwnedFd, change: impl FnOnce(&mut u64) -> T) -> T {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if state.0.elapsed() > Duration::from_secs(1) && let Ok(free) = free_at(place) {
            *state = (Instant::now(), free);
        }
        change(&mut state.1)
    }
}

/// What a server may still use. Shared by everything one job writes.
pub struct Room {
    /// Bytes, or nothing for no limit.
    limit: Option<u64>,
    used: AtomicU64,
    /// Bytes that stay free on the disk.
    keep: u64,
    disk: Arc<Disk>,
    place: OwnedFd,
}

impl Room {
    pub fn measure(volume: &Volume, limit_mb: u64, keep_free_mb: u64) -> Result<Self> {
        let limit = (limit_mb > 0).then(|| limit_mb.saturating_mul(1024 * 1024));
        let used = if limit.is_some() { volume.used()? } else { 0 };
        Ok(Self { limit, used: AtomicU64::new(used), keep: keep_free_mb.saturating_mul(1024 * 1024), disk: Disk::of(&volume.root)?, place: volume.root.try_clone()? })
    }

    fn left_on_disk(&self) -> u64 {
        self.disk.change(&self.place, |free| free.saturating_sub(self.keep))
    }

    pub fn left(&self) -> u64 {
        let disk = self.left_on_disk();
        self.limit.map_or(disk, |limit| limit.saturating_sub(self.used.load(Relaxed)).min(disk))
    }

    /// Known before the first byte: would this many fit?
    pub fn fits(&self, bytes: u64) -> Result<()> {
        if bytes <= self.left() {
            Ok(())
        } else if bytes > self.left_on_disk() {
            Err(problem("disk_full", "The disk of the machine is nearly full."))
        } else {
            Err(problem("no_room", "The server has less disk space left than these files need."))
        }
    }

    pub fn take(&self, bytes: u64) -> Result<()> {
        let used = self.used.fetch_add(bytes, Relaxed) + bytes;
        if self.limit.is_some_and(|limit| used > limit) {
            self.used.fetch_sub(bytes, Relaxed);
            return Err(problem("no_room", "The server has no disk space left."));
        }
        self.take_disk(bytes).inspect_err(|_| {
            self.used.fetch_sub(bytes, Relaxed);
        })
    }

    /// Space on the disk below that does not count for the server.
    pub fn take_disk(&self, bytes: u64) -> Result<()> {
        self.disk.change(&self.place, |free| {
            let enough = free.checked_sub(bytes).is_some_and(|left| left >= self.keep);
            *free = if enough { *free - bytes } else { *free };
            if enough { Ok(()) } else { Err(problem("disk_full", "The disk of the machine is nearly full.")) }
        })
    }

    pub fn give_back_disk(&self, bytes: u64) {
        self.disk.change(&self.place, |free| *free = free.saturating_add(bytes));
    }

    pub fn give_back(&self, bytes: u64) {
        let _ = self.used.fetch_update(Relaxed, Relaxed, |used| Some(used.saturating_sub(bytes)));
        self.give_back_disk(bytes);
    }
}

pub struct NewFile<'q> {
    folder: OwnedFd,
    name: String,
    part: String,
    file: File,
    size: u64,
    room: &'q Room,
    kept: bool,
}

impl NewFile<'_> {
    /// Bytes that are there from an earlier try.
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn start_over(&mut self) -> Result<()> {
        self.file.set_len(0)?;
        self.room.give_back(self.size);
        self.size = 0;
        Ok(())
    }

    /// Puts the file in its place, over the old one if there is one.
    pub fn done(mut self, modified: Option<i64>, executable: bool) -> Result<()> {
        if executable {
            fs::fchmod(&self.file, Mode::from_raw_mode(0o755))?;
        }
        self.set_time(modified)?;
        if !self.is_ours() {
            return Err(problem("changed", "Somebody else took the place of this file while it was written."));
        }
        let before = fs::statat(&self.folder, &self.name, AtFlags::SYMLINK_NOFOLLOW).ok();
        if before.as_ref().is_some_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::Directory) {
            return Err(problem("not_file", "A folder with this name is in the way."));
        }
        fs::renameat_with(&self.folder, &self.part, &self.folder, &self.name, RenameFlags::empty()).map_err(not_ours)?;
        self.kept = true;
        if let Some(stat) = before.filter(|stat| stat.st_nlink == 1) {
            self.room.give_back(u64::try_from(stat.st_size).unwrap_or(0));
        }
        Ok(())
    }

    /// Whether the name of the part still leads to the file that is written here. Two long names can have the same part, and the server can put
    /// something else there.
    fn is_ours(&self) -> bool {
        match (fs::fstat(&self.file), fs::statat(&self.folder, &self.part, AtFlags::SYMLINK_NOFOLLOW)) {
            (Ok(mine), Ok(there)) => (mine.st_dev, mine.st_ino) == (there.st_dev, there.st_ino),
            _ => false,
        }
    }

    /// Leaves the part for a later try. Its time says which file it is a part of.
    pub fn leave(mut self, modified: Option<i64>) {
        self.kept = modified.is_some() && self.set_time(modified).is_ok();
    }

    fn set_time(&self, modified: Option<i64>) -> Result<()> {
        if let Some(seconds) = modified {
            let time = Timespec { tv_sec: seconds, tv_nsec: 0 };
            fs::futimens(&self.file, &Timestamps { last_access: time, last_modification: time })?;
        }
        Ok(())
    }
}

impl Drop for NewFile<'_> {
    fn drop(&mut self) {
        if !self.kept && self.is_ours() && fs::unlinkat(&self.folder, &self.part, AtFlags::empty()).is_ok() {
            self.room.give_back(self.size);
        }
    }
}

impl Write for NewFile<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.room.take(bytes.len() as u64)?;
        match self.file.write(bytes) {
            Ok(written) => {
                self.room.give_back((bytes.len() - written) as u64);
                self.size += written as u64;
                Ok(written)
            }
            Err(error) => {
                self.room.give_back(bytes.len() as u64);
                Err(error)
            }
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

/// Makes a folder only this program may open.
pub fn private_folder(path: &Path) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path)?;
    debug_assert!(!path.as_os_str().as_bytes().is_empty());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        os::unix::fs::{MetadataExt, symlink},
        sync::atomic::AtomicBool,
    };

    const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";

    struct Place {
        base: tempfile::TempDir,
    }

    impl Place {
        fn new() -> Self {
            let base = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(base.path().join("volumes").join(SERVER).join("plugins")).unwrap();
            std::fs::create_dir_all(base.path().join("volumes/other")).unwrap();
            std::fs::write(base.path().join("secret"), "of the owner").unwrap();
            std::fs::write(base.path().join("volumes/other/secret"), "of somebody else").unwrap();
            Self { base }
        }
        fn at(&self, path: &str) -> std::path::PathBuf {
            self.base.path().join("volumes").join(SERVER).join(path)
        }
        fn volume(&self) -> Volume {
            Volume::open(&self.base.path().join("volumes"), SERVER).unwrap()
        }
    }

    fn room(volume: &Volume, mb: u64) -> Room {
        Room::measure(volume, mb, 0).unwrap()
    }

    #[test]
    fn paths() {
        assert_eq!(clean("/a//./b/").unwrap(), "a/b");
        assert_eq!(clean("").unwrap(), "");
        for wrong in ["..", "a/../../b", "a/..", "/../x", "a\0b", &"x".repeat(256), &"a/".repeat(200)] {
            assert_eq!(clean(wrong).unwrap_err().code, "path", "{wrong:?}");
        }
        assert_eq!(clean("...").unwrap(), "...");
        assert_eq!(clean("C:\\x").unwrap(), "C:\\x", "a name like any other on Linux");
        assert!(part_name(&"ä".repeat(127)).len() <= 255);
    }

    #[test]
    fn servers_are_uuids() {
        let place = Place::new();
        for wrong in ["other", "..", "", "../volumes", "438a9b95-a9b8-44fb-ae8b-c85800a4b0d1"] {
            assert_eq!(Volume::open(&place.base.path().join("volumes"), wrong).err().unwrap().code, "not_found", "{wrong}");
        }
        // The folder of the server itself swapped for a link.
        let linked = "538a9b95-a9b8-44fb-ae8b-c85800a4b0d0";
        symlink(place.base.path(), place.base.path().join("volumes").join(linked)).unwrap();
        assert_eq!(Volume::open(&place.base.path().join("volumes"), linked).err().unwrap().code, "link");
    }

    #[test]
    fn links_are_not_followed() {
        let place = Place::new();
        symlink("../../secret", place.at("file")).unwrap();
        symlink("/etc", place.at("folder")).unwrap();
        symlink("plugins", place.at("inside")).unwrap();
        symlink("/proc/self/root", place.at("magic")).unwrap();
        let volume = place.volume();
        let room = room(&volume, 0);
        for path in ["file", "folder/passwd", "folder", "inside/x", "magic/etc/passwd"] {
            assert_eq!(volume.read(path).unwrap_err().code, "link", "{path}");
        }
        for path in ["folder/new", "inside/new", "magic/tmp/new"] {
            // A link in the place of a folder is "not a folder" for the kernel.
            assert_eq!(volume.write(path, &room, None).err().unwrap().code, "not_folder", "{path}");
        }
        let mut paths = Vec::new();
        volume.walk("", &mut |found| {
            paths.push(found.path.to_owned());
            Next::Go
        }).unwrap();
        assert_eq!(paths, ["file", "folder", "inside", "magic", "plugins"], "links are seen, not entered");
        // Writing over a link replaces the link, not what it points to.
        let mut new = volume.write("file", &room, None).unwrap();
        new.write_all(b"mine").unwrap();
        new.done(None, false).unwrap();
        assert_eq!(std::fs::read_to_string(place.base.path().join("secret")).unwrap(), "of the owner");
        assert_eq!(std::fs::read_to_string(place.at("file")).unwrap(), "mine");
        // The part of a file as a link somebody laid out before.
        symlink(place.base.path().join("secret"), place.at(".trap.byteprint-part")).unwrap();
        for go_on in [Some(0), None] {
            let mut new = volume.write("trap", &room, go_on).unwrap();
            new.write_all(b"mine").unwrap();
            drop(new);
        }
        assert_eq!(std::fs::read_to_string(place.base.path().join("secret")).unwrap(), "of the owner");
    }

    #[test]
    fn hard_links_pipes_and_devices() {
        let place = Place::new();
        std::fs::write(place.at("one"), "old").unwrap();
        std::fs::hard_link(place.at("one"), place.at("two")).unwrap();
        std::fs::hard_link(place.at("one"), place.at(".three.byteprint-part")).unwrap();
        rustix::fs::mknodat(rustix::fs::CWD, place.at("pipe"), FileType::Fifo, Mode::from_raw_mode(0o600), 0).unwrap();
        let _socket = std::os::unix::net::UnixListener::bind(place.at("socket")).unwrap();
        let volume = place.volume();
        assert_eq!(volume.used().unwrap(), 3, "three names, one file");
        let room = room(&volume, 0);
        for (name, go_on) in [("two", None), ("three", Some(std::fs::metadata(place.at("one")).unwrap().mtime()))] {
            let mut new = volume.write(name, &room, go_on).unwrap();
            assert_eq!(new.size(), 0);
            new.write_all(b"new").unwrap();
            new.done(Some(1_000_000_000), false).unwrap();
        }
        assert_eq!(std::fs::read_to_string(place.at("one")).unwrap(), "old", "the other name is untouched");
        // Would block for ever if it were opened like a file.
        assert_eq!(volume.read("pipe").unwrap_err().code, "not_file");
        assert!(volume.read("socket").is_err());
        assert_eq!(volume.read("plugins").unwrap_err().code, "not_file");
        assert_eq!(volume.stat("three").unwrap().st_mtime, 1_000_000_000);
    }

    /// A server that swaps a folder for a link to the outside as fast as it can, while we read and write.
    #[test]
    fn swapped_while_running() {
        let place = Arc::new(Place::new());
        let outside = place.base.path().join("outside");
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(outside.join("bait"), "outside").unwrap();
        std::fs::create_dir(place.at("real")).unwrap();
        std::fs::write(place.at("real/bait"), "inside").unwrap();
        symlink(&outside, place.at("link")).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let swapper = {
            let (place, stop) = (place.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut times = 0u64;
                while !stop.load(Relaxed) {
                    rustix::fs::renameat_with(rustix::fs::CWD, place.at("real"), rustix::fs::CWD, place.at("link"), RenameFlags::EXCHANGE).unwrap();
                    times += 1;
                }
                times
            })
        };
        let volume = place.volume();
        let room = room(&volume, 0);
        let (mut good, mut refused) = (0, 0);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < until {
            match volume.read("real/bait") {
                Ok(mut file) => {
                    let mut text = String::new();
                    file.read_to_string(&mut text).unwrap();
                    assert_eq!(text, "inside");
                    good += 1;
                }
                Err(_) => refused += 1,
            }
            if let Ok(mut new) = volume.write("real/written", &room, None) {
                new.write_all(b"x").unwrap();
                let _ = new.done(None, false);
            }
            volume.walk("", &mut |found| {
                if found.name == "bait" && let Ok(mut file) = found.open() {
                    let mut text = String::new();
                    file.read_to_string(&mut text).unwrap();
                    assert_eq!(text, "inside");
                }
                Next::Go
            }).unwrap();
        }
        stop.store(true, Relaxed);
        let swaps = swapper.join().unwrap();
        assert!(!outside.join("written").exists() && std::fs::read_dir(&outside).unwrap().count() == 1, "nothing was written outside");
        assert!(good > 100 && refused > 100 && swaps > 1000, "the race really took place: {good} good, {refused} refused, {swaps} swaps");
    }

    #[test]
    fn one_disk_for_all_jobs() {
        let place = Place::new();
        let volume = place.volume();
        // 200 MB more than has to stay free: enough for one of two jobs, not for both.
        let keep = volume.free_on_disk().unwrap() / 1024 / 1024 - 200;
        let (one, two) = (Room::measure(&volume, 0, keep).unwrap(), Room::measure(&volume, 0, keep).unwrap());
        one.take_disk(150 << 20).unwrap();
        assert_eq!(two.fits(150 << 20).unwrap_err().code, "disk_full");
        assert_eq!(two.take(150 << 20).unwrap_err().code, "disk_full");
        one.give_back_disk(150 << 20);
        two.take(150 << 20).unwrap();
        two.give_back(150 << 20);
    }

    #[test]
    fn room_is_kept() {
        let place = Place::new();
        std::fs::write(place.at("old"), vec![0; 700 * 1024]).unwrap();
        let volume = place.volume();
        let room = room(&volume, 1);
        let mut new = volume.write("new", &room, None).unwrap();
        let error = new.write_all(&vec![1; 400 * 1024]).unwrap_err();
        assert_eq!(crate::problem::Problem::from(error).code, "no_room");
        drop(new);
        assert!(!place.at(".new.byteprint-part").exists(), "a part nobody wants is gone");
        // The old file counts until the new one is in its place.
        let mut new = volume.write("old", &room, None).unwrap();
        new.write_all(&vec![1; 300 * 1024]).unwrap();
        new.done(None, false).unwrap();
        assert_eq!(room.left(), 724 * 1024);
        assert_eq!(volume.used().unwrap(), 300 * 1024);
        // Going on where an earlier try stopped.
        let mut new = volume.write("later", &room, None).unwrap();
        new.write_all(b"first ").unwrap();
        new.leave(Some(5));
        assert_eq!(volume.write("other", &room, Some(5)).unwrap().size(), 0);
        let mut new = volume.write("later", &room, Some(5)).unwrap();
        assert_eq!(new.size(), 6);
        new.write_all(b"second").unwrap();
        new.done(None, true).unwrap();
        assert_eq!(std::fs::read_to_string(place.at("later")).unwrap(), "first second");
        assert!(matches!(Room::measure(&volume, 0, u64::MAX / 2_000_000).unwrap().take(1), Err(problem) if problem.code == "disk_full"));
    }
}
