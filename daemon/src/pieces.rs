//! Large files in pieces: some bytes out of one (`read`), and one put together from the pieces somebody uploaded through Wings (`join`).
use crate::{
    beneath::{Room, Volume, clean, join as below},
    config::Limits,
    jobs::Job,
    problem::{Result, problem},
    search::patterns,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::digest;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{Read, Seek, SeekFrom, Write},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Bytes of one answer.
const PIECE: u64 = 4 * 1024 * 1024;
/// Bytes that may be read in a minute, of one server and of all together. Who wants a whole file downloads it.
const MINUTE_ONE: u64 = 512 * 1024 * 1024;
const MINUTE_ALL: u64 = 2 * 1024 * 1024 * 1024;

const MOST_PIECES: usize = 20_000;
/// Here lie the pieces, each upload in a folder of its own that carries its id. Nothing outside of it is ever taken for a piece.
const PLACE: &str = ".files-uploads";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    path: String,
    /// Below zero it is counted from the end.
    offset: i64,
    length: u64,
    #[serde(default)]
    hidden: Vec<String>,
}

/// What was read in this minute.
#[derive(Default)]
pub struct Meter(Mutex<HashMap<String, (Instant, u64)>>);

impl Meter {
    fn take(&self, server: &str, bytes: u64) -> Result<()> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|_, (since, _)| since.elapsed() < Duration::from_secs(60));
        let used = |name: &str| all.get(name).map_or(0, |(_, used)| *used);
        if used(server) + bytes > MINUTE_ONE || used("") + bytes > MINUTE_ALL {
            return Err(problem("busy", "So much was read in this minute that the rest has to wait."));
        }
        for name in [server, ""] {
            all.entry(name.to_owned()).or_insert((Instant::now(), 0)).1 += bytes;
        }
        Ok(())
    }
}

fn is_hidden(path: &str, hidden: &[String]) -> Result<bool> {
    Ok(patterns(hidden)?.matched_path_or_any_parents(path, false).is_ignore())
}

pub fn read(volume: &Volume, meter: &Meter, server: &str, question: &Question) -> Result<Value> {
    let path = clean(&question.path)?;
    if question.length == 0 || question.length > PIECE {
        return Err(problem("question", "Between one byte and 4 MB at a time."));
    }
    // As if it were not there.
    if path.is_empty() || is_hidden(&path, &question.hidden)? {
        return Err(problem("not_found", "There is no such file."));
    }
    let mut file = volume.read(&path)?;
    let about = file.metadata()?;
    let size = about.len();
    let from = if question.offset < 0 { size.saturating_sub(question.offset.unsigned_abs()) } else { size.min(question.offset.unsigned_abs()) };
    // Not more than there is now, or a file that grows would never end.
    let length = question.length.min(size - from);
    meter.take(server, length)?;
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    file.take(length).read_to_end(&mut bytes)?;
    let modified = about.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |time| time.as_secs());
    Ok(json!({ "size": size, "from": from, "modified": modified, "data": STANDARD.encode(&bytes) }))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Piece {
    name: String,
    size: u64,
    /// SHA-256 as hex, of the bytes the person's own computer sent.
    sum: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Order {
    /// The id of the upload.
    upload: String,
    pieces: Vec<Piece>,
    target: String,
    /// Whether a file that is there may be replaced.
    #[serde(default)]
    replace: bool,
    #[serde(default)]
    modified: Option<i64>,
    #[serde(default)]
    hidden: Vec<String>,
    /// MB the server may have, 0 is no limit.
    disk: u64,
}

/// What is being put together right now. A second one for the same file or from the same pieces has to wait for its own turn.
#[derive(Default)]
pub struct Busy(Mutex<BTreeSet<String>>);

struct Hold<'b>(&'b Busy, [String; 2]);

impl Busy {
    fn hold(&self, names: [String; 2]) -> Result<Hold<'_>> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if names.iter().any(|name| all.contains(name)) {
            return Err(problem("busy", "This file is being put together right now."));
        }
        all.extend(names.iter().cloned());
        Ok(Hold(self, names))
    }
}

impl Drop for Hold<'_> {
    fn drop(&mut self) {
        let mut all = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        for name in &self.1 {
            all.remove(name);
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Checked before the job is made, so that a wrong order is answered at once.
fn checked(order: &Order) -> Result<(String, u64)> {
    let wrong = |text: &str| Err(problem("question", text));
    if !crate::auth::is_uuid(&order.upload) {
        return wrong("This is no upload.");
    }
    if order.pieces.is_empty() || order.pieces.len() > MOST_PIECES {
        return wrong("Between one piece and 20000.");
    }
    let mut names = BTreeMap::new();
    let mut size = 0u64;
    for piece in &order.pieces {
        // Names of our own making: digits, and nothing that could lead elsewhere.
        if piece.name.is_empty() || piece.name.len() > 8 || !piece.name.bytes().all(|byte| byte.is_ascii_digit()) || names.insert(&piece.name, ()).is_some() {
            return wrong("The pieces are named by numbers, each once.");
        }
        if piece.sum.len() != 64 || !piece.sum.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
            return wrong("Each piece needs its SHA-256.");
        }
        size = size.checked_add(piece.size).ok_or_else(|| problem("question", "This is more than there can be."))?;
    }
    let target = clean(&order.target)?;
    if target.is_empty() || target.split('/').next() == Some(PLACE) {
        return Err(problem("path", "A file needs a name of its own."));
    }
    if is_hidden(&target, &order.hidden)? {
        return Err(problem("hidden", "The egg hides this file."));
    }
    Ok((target, size))
}

pub fn check(order: &Order) -> Result<()> {
    checked(order).map(|_| ())
}

pub fn join(job: &Job, volume: &Volume, busy: &Busy, server: &str, order: &Order, limits: &Limits) -> Result<Value> {
    let (target, size) = checked(order)?;
    let folder = below(PLACE, &order.upload);
    let _hold = busy.hold([format!("{server}/{target}"), format!("{server}/{folder}")])?;
    let there = || volume.stat(&target).is_ok();
    if !order.replace && there() {
        return Err(problem("exists", "There is a file with this name."));
    }
    // All of them there and of the right size, before the first byte is written.
    for piece in &order.pieces {
        let found = volume.stat(&below(&folder, &piece.name))?;
        if u64::try_from(found.st_size).ok() != Some(piece.size) {
            return Err(problem("changed", "A piece is not what was uploaded."));
        }
    }
    let room = Room::measure(volume, order.disk, limits.keep_free_mb)?;
    room.fits(size)?;
    job.tell(|state| {
        state.step = "join".into();
        state.total = Some(size);
        state.now.clone_from(&target);
    });
    let mut file = volume.write(&target, &room, None)?;
    let mut buffer = vec![0; 1024 * 1024];
    for piece in &order.pieces {
        // The server can change its files at any time. So the sum is taken from the very bytes that are written.
        let mut from = volume.read(&below(&folder, &piece.name))?.take(piece.size + 1);
        let mut sum = digest::Context::new(&digest::SHA256);
        let mut left = piece.size;
        loop {
            job.go_on()?;
            let read = from.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            left = left.checked_sub(read as u64).ok_or_else(|| problem("changed", "A piece is not what was uploaded."))?;
            sum.update(&buffer[..read]);
            file.write_all(&buffer[..read])?;
            job.tell(|state| state.done += read as u64);
        }
        if left > 0 || hex(sum.finish().as_ref()) != piece.sum {
            return Err(problem("changed", "A piece is not what was uploaded."));
        }
    }
    file.flush()?;
    if !order.replace && there() {
        return Err(problem("exists", "There is a file with this name."));
    }
    file.done(order.modified, false)?;
    // The file stands. A piece that cannot be removed is no failure of it; the panel removes the folder later once more.
    for piece in &order.pieces {
        let _ = volume.remove_file(&below(&folder, &piece.name));
    }
    let _ = volume.remove_folder(&folder);
    let _ = volume.remove_folder(PLACE);
    Ok(json!({ "path": target, "size": size }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::Arc;

    const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";
    const UPLOAD: &str = "11111111-2222-3333-4444-555555555555";

    struct Place(tempfile::TempDir);

    impl Place {
        fn new() -> Self {
            let base = tempfile::tempdir().unwrap();
            std::fs::create_dir_all(base.path().join("volumes").join(SERVER).join(PLACE).join(UPLOAD)).unwrap();
            std::fs::write(base.path().join("secret"), "of the owner").unwrap();
            Self(base)
        }
        fn at(&self, path: &str) -> std::path::PathBuf {
            self.0.path().join("volumes").join(SERVER).join(path)
        }
        fn volume(&self) -> Volume {
            Volume::open(&self.0.path().join("volumes"), SERVER).unwrap()
        }
        fn piece(&self, name: &str, bytes: &[u8]) -> Value {
            std::fs::write(self.at(&format!("{PLACE}/{UPLOAD}/{name}")), bytes).unwrap();
            json!({ "name": name, "size": bytes.len(), "sum": hex(digest::digest(&digest::SHA256, bytes).as_ref()) })
        }
        fn join(&self, order: Value) -> Result<Value> {
            let limits = Limits { keep_free_mb: 0, ..Limits::default() };
            join(&Job::for_tests(), &self.volume(), &Busy::default(), SERVER, &serde_json::from_value(order).map_err(|error| problem("question", error.to_string()))?, &limits)
        }
        fn read(&self, path: &str, offset: i64, length: u64) -> Result<(u64, u64, Vec<u8>)> {
            let question = Question { path: path.into(), offset, length, hidden: vec!["private/".into(), "*.key".into()] };
            let answer = read(&self.volume(), &Meter::default(), SERVER, &question)?;
            Ok((answer["size"].as_u64().unwrap(), answer["from"].as_u64().unwrap(), STANDARD.decode(answer["data"].as_str().unwrap()).unwrap()))
        }
    }

    fn order(pieces: &[Value]) -> Value {
        json!({ "upload": UPLOAD, "pieces": pieces, "target": "world/big.zip", "disk": 0 })
    }

    #[test]
    fn reads_what_is_asked() {
        let place = Place::new();
        std::fs::write(place.at("log.txt"), "0123456789").unwrap();
        assert_eq!(place.read("log.txt", 2, 3).unwrap(), (10, 2, b"234".to_vec()));
        assert_eq!(place.read("/log.txt", -4, 100).unwrap(), (10, 6, b"6789".to_vec()));
        assert_eq!(place.read("log.txt", -4, 2).unwrap(), (10, 6, b"67".to_vec()));
        for (offset, from) in [(10, 10), (i64::MAX, 10), (-10, 0), (-11, 0), (i64::MIN, 0)] {
            assert_eq!(place.read("log.txt", offset, PIECE).unwrap().1, from, "{offset}");
        }
        for (offset, length) in [(0, 0), (0, PIECE + 1), (0, u64::MAX)] {
            assert_eq!(place.read("log.txt", offset, length).unwrap_err().code, "question");
        }
    }

    #[test]
    fn reads_nothing_else() {
        let place = Place::new();
        std::fs::create_dir_all(place.at("private")).unwrap();
        std::fs::write(place.at("private/a"), "x").unwrap();
        std::fs::write(place.at("server.key"), "x").unwrap();
        symlink(place.0.path(), place.at("out")).unwrap();
        symlink("../../secret", place.at("link")).unwrap();
        symlink("/dev/zero", place.at("zero")).unwrap();
        rustix::fs::mkfifoat(rustix::fs::CWD, place.at("pipe"), rustix::fs::Mode::from_raw_mode(0o644)).unwrap();
        for (path, code) in [
            ("private/a", "not_found"), ("server.key", "not_found"), ("", "not_found"), ("missing", "not_found"),
            ("../../secret", "path"), ("a/../b", "path"), ("a\0b", "path"),
            ("out/secret", "link"), ("link", "link"), ("zero", "link"), ("pipe", "not_file"), (PLACE, "not_file"),
        ] {
            assert_eq!(place.read(path, 0, 10).unwrap_err().code, code, "{path}");
        }
    }

    #[test]
    fn so_much_in_a_minute() {
        let meter = Meter::default();
        for _ in 0..MINUTE_ONE / PIECE {
            meter.take("a", PIECE).unwrap();
        }
        assert_eq!(meter.take("a", 1).unwrap_err().code, "busy");
        for server in ["b", "c", "d"] {
            for _ in 0..MINUTE_ONE / PIECE {
                meter.take(server, PIECE).unwrap();
            }
        }
        assert_eq!(meter.take("e", 1).unwrap_err().code, "busy", "all together");
    }

    #[test]
    fn puts_together() {
        let place = Place::new();
        let pieces = [place.piece("00001", b"hello "), place.piece("00000", b""), place.piece("00002", b"world")];
        let mut wanted = order(&pieces);
        wanted["modified"] = json!(1_700_000_000);
        assert_eq!(place.join(wanted.clone()).unwrap(), json!({ "path": "world/big.zip", "size": 11 }));
        assert_eq!(std::fs::read(place.at("world/big.zip")).unwrap(), b"hello world");
        assert_eq!(std::fs::metadata(place.at("world/big.zip")).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs(), 1_700_000_000);
        assert!(!place.at(PLACE).exists(), "nothing stays behind");
        assert_eq!(std::fs::read_dir(place.at("world")).unwrap().count(), 1);
        assert_eq!(place.join(wanted).unwrap_err().code, "exists");
    }

    #[test]
    fn replaces_only_when_told() {
        let place = Place::new();
        std::fs::create_dir(place.at("world")).unwrap();
        std::fs::write(place.at("world/big.zip"), "old").unwrap();
        std::fs::hard_link(place.at("world/big.zip"), place.at("second name")).unwrap();
        let mut wanted = order(&[place.piece("0", b"new")]);
        assert_eq!(place.join(wanted.clone()).unwrap_err().code, "exists");
        assert_eq!(std::fs::read(place.at("world/big.zip")).unwrap(), b"old");
        wanted["replace"] = json!(true);
        place.join(wanted).unwrap();
        assert_eq!(std::fs::read(place.at("world/big.zip")).unwrap(), b"new");
        assert_eq!(std::fs::read(place.at("second name")).unwrap(), b"old", "never written into a file that is there");
    }

    #[test]
    fn takes_no_other_pieces() {
        let place = Place::new();
        let good = place.piece("0", b"good");
        let secret = hex(digest::digest(&digest::SHA256, b"of the owner").as_ref());
        std::fs::write(place.at("mine"), "good").unwrap();
        for (name, code) in [("../../mine", "question"), ("/etc/passwd", "question"), ("a", "question"), ("", "question"), ("123456789", "question"), ("7", "not_found")] {
            assert_eq!(place.join(order(&[json!({ "name": name, "size": 4, "sum": good["sum"] })])).unwrap_err().code, code, "{name}");
        }
        assert_eq!(place.join(order(&[good.clone(), good.clone()])).unwrap_err().code, "question", "one twice");
        assert_eq!(place.join(order(&[])).unwrap_err().code, "question");
        assert_eq!(place.join(order(&[json!({ "name": "0", "size": u64::MAX, "sum": good["sum"] }), json!({ "name": "1", "size": 9, "sum": good["sum"] })])).unwrap_err().code, "question");
        // Swapped for something else after it was uploaded.
        symlink(place.0.path().join("secret"), place.at(&format!("{PLACE}/{UPLOAD}/1"))).unwrap();
        assert!(["changed", "link"].contains(&place.join(order(&[json!({ "name": "1", "size": 12, "sum": secret })])).unwrap_err().code));
        rustix::fs::mkfifoat(rustix::fs::CWD, place.at(&format!("{PLACE}/{UPLOAD}/2")), rustix::fs::Mode::from_raw_mode(0o644)).unwrap();
        assert_eq!(place.join(order(&[json!({ "name": "2", "size": 0, "sum": good["sum"] })])).unwrap_err().code, "not_file");
        std::fs::write(place.at(&format!("{PLACE}/{UPLOAD}/0")), "evil").unwrap();
        assert_eq!(place.join(order(std::slice::from_ref(&good))).unwrap_err().code, "changed", "the same size, other bytes");
        std::fs::write(place.at(&format!("{PLACE}/{UPLOAD}/0")), "longer than before").unwrap();
        assert_eq!(place.join(order(&[good])).unwrap_err().code, "changed");
        // The folder of the pieces is a link to elsewhere.
        std::fs::rename(place.at(PLACE), place.at("away")).unwrap();
        symlink(place.0.path(), place.at(PLACE)).unwrap();
        assert_eq!(place.join(order(&[place_piece(b"x")])).unwrap_err().code, "link");
        assert!(!place.at("world/big.zip").exists());
        assert!(!place.at("world").exists() || std::fs::read_dir(place.at("world")).unwrap().count() == 0, "no half file stays");
    }

    fn place_piece(bytes: &[u8]) -> Value {
        json!({ "name": "0", "size": bytes.len(), "sum": hex(digest::digest(&digest::SHA256, bytes).as_ref()) })
    }

    #[test]
    fn goes_nowhere_else() {
        let place = Place::new();
        let piece = place.piece("0", b"x");
        symlink(place.0.path(), place.at("out")).unwrap();
        for (target, code) in [("../big", "path"), ("a/../../b", "path"), ("", "path"), (".files-uploads/x", "path"), ("out/new", "link"), ("private/x", "hidden"), ("a.key", "hidden")] {
            let mut wanted = order(std::slice::from_ref(&piece));
            wanted["target"] = json!(target);
            wanted["hidden"] = json!(["private/", "*.key"]);
            let found = place.join(wanted).unwrap_err().code;
            assert!(found == code || (target == "out/new" && found == "not_folder"), "{target}: {found}");
        }
        assert!(!place.0.path().join("new").exists());
        let mut wanted = order(std::slice::from_ref(&piece));
        wanted["upload"] = json!("../../../..");
        assert_eq!(place.join(wanted).unwrap_err().code, "question");
        std::fs::create_dir_all(place.at("world/big.zip")).unwrap();
        let mut wanted = order(&[piece]);
        wanted["replace"] = json!(true);
        assert_eq!(place.join(wanted).unwrap_err().code, "not_file");
        assert!(place.at(&format!("{PLACE}/{UPLOAD}/0")).exists(), "the pieces stay for another try");
    }

    #[test]
    fn keeps_to_the_disk_of_the_server() {
        let place = Place::new();
        let mut wanted = order(&[place.piece("0", &vec![7; 700 * 1024])]);
        wanted["disk"] = json!(1);
        assert_eq!(place.join(wanted.clone()).unwrap_err().code, "no_room");
        assert!(!place.at("world/big.zip").exists());
        wanted["disk"] = json!(2);
        place.join(wanted).unwrap();
    }

    #[test]
    fn long_names_never_mix() {
        // Both have the same name while they are written.
        let place = Place::new();
        let (one, two) = (format!("{}1", "x".repeat(240)), format!("{}2", "x".repeat(240)));
        let volume = place.volume();
        let room = Room::measure(&volume, 0, 0).unwrap();
        let mut first = volume.write(&one, &room, None).unwrap();
        first.write_all(b"first").unwrap();
        let mut second = volume.write(&two, &room, None).unwrap();
        second.write_all(b"sec").unwrap();
        assert_eq!(first.done(None, false).unwrap_err().code, "changed");
        second.write_all(b"ond").unwrap();
        second.done(None, false).unwrap();
        assert!(!place.at(&one).exists());
        assert_eq!(std::fs::read(place.at(&two)).unwrap(), b"second");
        // The server puts a link where the file is written.
        let mut third = volume.write("third", &room, None).unwrap();
        third.write_all(b"x").unwrap();
        let part = place.at(&crate::beneath::part_name("third"));
        std::fs::remove_file(&part).unwrap();
        symlink("/etc/passwd", &part).unwrap();
        assert_eq!(third.done(None, false).unwrap_err().code, "changed");
        assert!(!place.at("third").exists());
    }

    #[test]
    fn two_at_once() {
        let busy = Arc::new(Busy::default());
        let one = busy.hold(["s/a".into(), "s/.files/1".into()]).unwrap();
        assert_eq!(busy.hold(["s/a".into(), "s/.files/2".into()]).err().unwrap().code, "busy", "the same file");
        assert_eq!(busy.hold(["s/b".into(), "s/.files/1".into()]).err().unwrap().code, "busy", "the same pieces");
        drop(busy.hold(["t/a".into(), "t/.files/1".into()]).unwrap());
        drop(one);
        drop(busy.hold(["s/a".into(), "s/.files/1".into()]).unwrap());
        assert!(busy.0.lock().unwrap().is_empty());
        // For real: many at the same time, and the file is always a whole one.
        let place = Arc::new(Place::new());
        let pieces: Vec<Value> = (0..4).map(|n| place.piece(&n.to_string(), &vec![n; 300_000])).collect();
        let done: Vec<_> = (0..6)
            .map(|_| {
                let (place, pieces, busy) = (place.clone(), pieces.clone(), busy.clone());
                std::thread::spawn(move || {
                    let order: Order = serde_json::from_value(order(&pieces)).unwrap();
                    join(&Job::for_tests(), &place.volume(), &busy, SERVER, &order, &Limits { keep_free_mb: 0, ..Limits::default() }).is_ok()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|one| one.join().unwrap())
            .collect();
        assert_eq!(done.iter().filter(|fine| **fine).count(), 1);
        assert_eq!(std::fs::metadata(place.at("world/big.zip")).unwrap().len(), 1_200_000);
    }
}
