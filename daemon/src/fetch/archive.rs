//! An archive from a web address: zip, tar and tar.gz. It is unpacked entry by entry through the same narrow door as
//! everything else, so neither `../` nor links nor devices in it do anything.
use super::{Tools, Writer, usable};
use crate::{
    beneath::Room,
    client,
    jobs::{Job, random_id},
    problem::{Problem, Result, problem},
    zips,
};
use futures_util::StreamExt;
use http_body_util::BodyStream;
use hyper::header;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    time::Duration,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    address: String,
}

/// Something that grows two hundredfold is not an archive but an attack.
const GROWS: u64 = 200;
/// Of a zip file: the names of its files and everything else in the list of them. All of it has to be in memory.
const LIST: u64 = 48 << 20;
/// Lists bigger than this one at a time.
const USUAL_LIST: u64 = 8 << 20;
static BIG: std::sync::Mutex<()> = std::sync::Mutex::new(());
const ALWAYS_FINE: u64 = if cfg!(test) { 16 << 20 } else { 1 << 30 };

impl Address {
    pub async fn look(&self, tools: &Tools) -> Result<Value> {
        let answer = client::get(&tools.outside, &self.address, &[(header::RANGE, "bytes=0-600".into())]).await?;
        let size = answer.headers().get(header::CONTENT_RANGE).and_then(|range| range.to_str().ok()).and_then(|range| range.rsplit('/').next()).and_then(|size| size.parse::<u64>().ok());
        let size = size.or_else(|| answer.headers().get(header::CONTENT_LENGTH).filter(|_| answer.status() == 200).and_then(|size| size.to_str().ok()).and_then(|size| size.parse().ok()));
        if !answer.status().is_success() {
            return Err(problem("not_found", format!("The address answers {}.", answer.status().as_u16())));
        }
        let mut start = Vec::new();
        let mut body = BodyStream::new(answer.into_body());
        while start.len() < 512 {
            match tokio::time::timeout(Duration::from_secs(20), body.next()).await {
                Ok(Some(Ok(frame))) => start.extend_from_slice(frame.data_ref().map_or(&[][..], |data| data.as_ref())),
                _ => break,
            }
        }
        let format = format(&start).ok_or_else(not_an_archive)?;
        Ok(json!({ "format": format, "size": size }))
    }

    /// Into a file of ours that has no name, so nothing is left whatever happens.
    pub fn download<'a>(&self, job: &Job, room: &'a Room, tools: &Tools) -> Result<Download<'a>> {
        job.step("download");
        let most = tools.limits.archive_mb * 1024 * 1024;
        let path = tools.work.join(random_id());
        let mut file = File::options().read(true).write(true).create_new(true).open(&path)?;
        std::fs::remove_file(&path)?;
        let taken = Taken { room, bytes: std::cell::Cell::new(0) };
        tools.handle.block_on(job.during(async {
            let answer = client::get(&tools.outside, &self.address, &[]).await?;
            if !answer.status().is_success() {
                return Err(problem("not_found", format!("The address answers {}.", answer.status().as_u16())));
            }
            let size = answer.headers().get(header::CONTENT_LENGTH).and_then(|size| size.to_str().ok()).and_then(|size| size.parse::<u64>().ok());
            if size.is_some_and(|size| size > most) {
                return Err(too_big());
            }
            job.tell(|state| state.total = size);
            let mut body = BodyStream::new(answer.into_body());
            let mut bytes = 0u64;
            while let Some(frame) = tokio::time::timeout(Duration::from_secs(60), body.next()).await.map_err(|_| problem("too_slow", "No answer in time."))? {
                job.go_on()?;
                let frame = frame.map_err(|error| problem("no_connection", error.to_string()))?;
                let Some(data) = frame.data_ref() else { continue };
                bytes += data.len() as u64;
                if bytes > most {
                    return Err(too_big());
                }
                taken.more(data.len() as u64)?;
                file.write_all(data)?;
                job.tell(|state| state.done = bytes);
            }
            if size.is_some_and(|size| size != bytes) {
                return Err(problem("no_connection", "The download ended too early."));
            }
            Ok(())
        }))?;
        Ok(Download { file, taken })
    }
}

/// An archive that was fetched. The file goes when this goes, and its space on the disk is free only after that.
pub struct Download<'a> {
    // In this order: closed first, given back second.
    pub file: File,
    #[allow(dead_code)]
    taken: Taken<'a>,
}

/// Space on the disk below the servers that something else than a server needs for a while.
struct Taken<'a> {
    room: &'a Room,
    bytes: std::cell::Cell<u64>,
}

impl Taken<'_> {
    fn more(&self, bytes: u64) -> Result<()> {
        self.room.take_disk(bytes)?;
        self.bytes.set(self.bytes.get() + bytes);
        Ok(())
    }
}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        self.room.give_back_disk(self.bytes.get());
    }
}

fn too_big() -> Problem {
    problem("too_big", "This archive is bigger than the machine allows.")
}

fn not_an_archive() -> Problem {
    problem("no_archive", "This is not a zip, tar or tar.gz file.")
}

fn format(start: &[u8]) -> Option<&'static str> {
    match start {
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => Some("zip"),
        [0x1f, 0x8b, ..] => Some("tar.gz"),
        _ if start.get(257..262) == Some(b"ustar") => Some("tar"),
        _ => None,
    }
}

pub fn unpack(file: &File, writer: &mut Writer<'_>) -> Result<()> {
    let mut file = file.try_clone()?;
    file.seek(SeekFrom::Start(0))?;
    let mut start = Vec::new();
    Read::by_ref(&mut file).take(512).read_to_end(&mut start)?;
    file.seek(SeekFrom::Start(0))?;
    let size = file.metadata()?.len();
    writer.job.tell(|state| {
        state.step = "unpacking".into();
        state.done = 0;
        state.total = None;
    });
    let most = size.saturating_mul(GROWS).max(ALWAYS_FINE);
    match format(&start) {
        Some("zip") => zip(file, writer, most),
        Some("tar.gz") => {
            let open = |file: &File| -> Result<Capped<_>> {
                let mut file = file.try_clone()?;
                file.seek(SeekFrom::Start(0))?;
                Ok(Capped { job: writer.job, inner: flate2::read::MultiGzDecoder::new(std::io::BufReader::new(file)), left: most.saturating_mul(2) })
            };
            let skip = if writer.unwraps() { tar_top(open(&file)?, writer)? } else { None };
            tar(open(&file)?, writer, most, skip.as_deref())
        }
        Some("tar") => {
            let from = |file: File| Capped { job: writer.job, inner: file, left: u64::MAX };
            let skip = if writer.unwraps() { tar_top(from(file.try_clone()?), writer)? } else { None };
            file.seek(SeekFrom::Start(0))?;
            tar(from(file), writer, most, skip.as_deref())
        }
        _ => Err(not_an_archive()),
    }
}

/// Reads up to a point and then says the archive is a trap.
struct Capped<'a, R> {
    job: &'a Job,
    inner: R,
    left: u64,
}

impl<R: Read> Read for Capped<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        // A stop is felt also where nothing is written, such as in a long part that is left out.
        self.job.go_on()?;
        let read = self.inner.read(into)?;
        self.left = self.left.checked_sub(read as u64).ok_or_else(bomb)?;
        Ok(read)
    }
}

fn bomb() -> Problem {
    problem("bomb", "This archive grows out of all proportion. It was not unpacked any further.")
}

/// The one folder everything lies in, if there is one. The names are not kept for that: there may be any number of them, of
/// any length.
#[derive(Default)]
struct Top(Option<String>);

impl Top {
    /// False: there is no such folder, and the other names do not matter any more.
    fn see(&mut self, name: &str) -> bool {
        let first = name.trim_start_matches("./").split_once('/').map(|(first, _)| first).filter(|first| usable(first));
        match (first, &self.0) {
            (Some(first), Some(top)) if top == first => true,
            (Some(first), None) => {
                self.0 = Some(first.to_owned());
                true
            }
            _ => {
                self.0 = None;
                false
            }
        }
    }

    fn skip(self) -> Option<String> {
        self.0.map(|top| format!("{top}/"))
    }
}

fn without<'a>(name: &'a str, skip: Option<&str>) -> &'a str {
    skip.and_then(|skip| name.trim_start_matches("./").strip_prefix(skip)).unwrap_or(name)
}

fn zip(file: File, writer: &mut Writer<'_>, most: u64) -> Result<()> {
    let failed = |error: zip::result::ZipError| match error {
        zip::result::ZipError::Io(error) => Problem::from(error),
        other => problem("broken", other.to_string()),
    };
    let open = |file: File, bytes| zips::open(std::io::BufReader::new(file), writer.most, bytes);
    let mut big = None;
    let mut archive = match open(file.try_clone()?, USUAL_LIST) {
        Err(problem) if problem.code == "too_many" => {
            // Several of these at once would be too much for the memory of the program.
            big = Some(loop {
                writer.job.go_on()?;
                match BIG.try_lock() {
                    Ok(turn) => break turn,
                    Err(std::sync::TryLockError::Poisoned(turn)) => break turn.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(200)),
                }
            });
            open(file, LIST)?
        }
        other => other?,
    };
    let _big = big;
    let mut top = Top::default();
    // Some programs on Windows write backslashes.
    let skip = if writer.unwraps() && archive.file_names().all(|name| top.see(&name.unwrap_or_default().replace('\\', "/"))) { top.skip() } else { None };
    for at in 0..archive.len() {
        let mut entry = match archive.by_index(at) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::UnsupportedArchive(_) | zip::result::ZipError::InvalidPassword) => {
                writer.left_out()?;
                continue;
            }
            Err(error) => return Err(failed(error)),
        };
        let name = entry.name().map_err(failed)?.replace('\\', "/");
        let name = without(&name, skip.as_deref()).to_owned();
        let mode = entry.unix_mode().unwrap_or(0);
        if entry.is_symlink() || !matches!(mode & 0o170_000, 0 | 0o100_000 | 0o040_000) {
            writer.left_out()?;
            continue;
        }
        let modified = entry.last_modified().and_then(|time| seconds(i64::from(time.year()), i64::from(time.month()), i64::from(time.day()), i64::from(time.hour()), i64::from(time.minute()), i64::from(time.second())));
        let size = entry.size();
        if entry.is_dir() {
            writer.entry(&name, None, 0, None, false)?;
        } else {
            let left = most.saturating_sub(writer.bytes());
            let mut capped = Capped { job: writer.job, inner: &mut entry, left };
            writer.entry(&name, Some(&mut capped), size, modified, mode & 0o100 != 0)?;
        }
    }
    Ok(())
}

/// Seconds since 1970 of a date without a zone, as zip files hold them (taken as UTC).
pub fn seconds(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64) -> Option<i64> {
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (y, m) = if month <= 2 { (year - 1, month + 9) } else { (year, month - 3) };
    let era = y / 400;
    let of_era = y - era * 400;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

/// Names and long names, entry by entry. The crate would read a "long name" of ten gigabytes into memory, so the special
/// entries are read here, up to a sensible length. False from `each`: that was enough.
fn tar_entries<R: Read>(from: R, job: &Job, each: &mut dyn FnMut(&str, &tar::Header, &mut dyn Read) -> Result<bool>) -> Result<()> {
    let broken = |error: std::io::Error| if error.get_ref().is_some_and(|inner| inner.is::<Problem>()) { Problem::from(error) } else { problem("broken", error.to_string()) };
    let mut archive = tar::Archive::new(from);
    let mut long: Option<String> = None;
    for entry in archive.entries().map_err(broken)?.raw(true) {
        // Also for the special ones: an archive may have nothing else.
        job.go_on()?;
        let mut entry = entry.map_err(broken)?;
        let kind = entry.header().entry_type();
        if kind.is_gnu_longname() || kind.is_pax_local_extensions() {
            let mut text = Vec::new();
            Read::by_ref(&mut entry).take(64 * 1024).read_to_end(&mut text).map_err(broken)?;
            let name = if kind.is_gnu_longname() { Some(String::from_utf8_lossy(&text).trim_end_matches('\0').to_owned()) } else { pax_path(&text) };
            long = name.or(long);
            continue;
        }
        if kind.is_gnu_longlink() || kind.is_pax_global_extensions() {
            continue;
        }
        let header = entry.header().clone();
        let name = long.take().unwrap_or_else(|| String::from_utf8_lossy(&header.path_bytes()).into_owned());
        if !each(&name, &header, &mut entry)? {
            break;
        }
    }
    Ok(())
}

/// `30 path=some/long/name\n`: the length counts the whole record.
fn pax_path(mut text: &[u8]) -> Option<String> {
    let mut path = None;
    while let Some(space) = text.iter().position(|byte| *byte == b' ') {
        let length: usize = std::str::from_utf8(&text[..space]).ok()?.parse().ok()?;
        let record = text.get(space + 1..length.checked_sub(1)?)?;
        if let Some(value) = record.strip_prefix(b"path=") {
            path = Some(String::from_utf8_lossy(value).into_owned());
        }
        text = &text[length..];
    }
    path
}

fn tar_top<R: Read>(from: R, writer: &Writer<'_>) -> Result<Option<String>> {
    let (mut top, mut files) = (Top::default(), 0);
    tar_entries(from, writer.job, &mut |name, header, _| {
        files += 1;
        if files > writer.most {
            return Err(problem("too_many", "More files than the machine allows in one go."));
        }
        let counts = header.entry_type().is_file() || header.entry_type().is_dir() && !matches!(name, "." | "./");
        Ok(!counts || top.see(name))
    })?;
    Ok(top.skip())
}

fn tar<R: Read>(from: R, writer: &mut Writer<'_>, most: u64, skip: Option<&str>) -> Result<()> {
    let job = writer.job;
    tar_entries(from, job, &mut |name, header, content| {
        let name = without(name, skip);
        let kind = header.entry_type();
        let modified = header.mtime().ok().and_then(|time| i64::try_from(time).ok());
        if kind.is_dir() {
            writer.entry(name, None, 0, None, false)?;
        } else if kind.is_file() || kind.is_contiguous() {
            let size = header.size().unwrap_or(0);
            if writer.bytes().saturating_add(size) > most {
                return Err(bomb());
            }
            writer.entry(name, Some(content), size, modified, header.mode().unwrap_or(0) & 0o100 != 0)?;
        } else {
            writer.left_out()?;
        }
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beneath::Volume;

    #[test]
    fn the_space_is_free_after_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let volume = Volume::plain(folder.path()).unwrap();
        let keep = volume.free_on_disk().unwrap() / 1024 / 1024 - 200;
        let room = Room::measure(&volume, 0, keep).unwrap();
        let taken = Taken { room: &room, bytes: std::cell::Cell::new(0) };
        taken.more(150 << 20).unwrap();
        let download = Download { file: tempfile::tempfile().unwrap(), taken };
        let _ = unpack(&download.file, &mut Writer::new(&Job::for_tests(), &volume, &room, &serde_json::from_value(json!({ "source": { "kind": "archive", "address": "https://a.example/x" }, "disk": 0 })).unwrap(), 10).unwrap());
        assert_eq!(room.fits(150 << 20).unwrap_err().code, "disk_full", "the file is still there");
        drop(download);
        room.fits(150 << 20).unwrap();
    }
}
