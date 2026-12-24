//! Opens zip files of strangers. What one says about itself is read into memory before anything else, and it may say
//! anything: that is looked at first, and what goes on being read has an end.
use crate::problem::{Problem, Result, problem};
use std::{
    io::{Error, Read, Result as Io, Seek, SeekFrom},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};
use zip::{
    ZipArchive,
    read::{ArchiveOffset, Config},
    result::ZipError,
};

/// The end of a zip file and the longest comment behind it.
const TAIL: u64 = 22 + 20 + 65536;

/// Counts what is read until the list of files is there.
pub struct Counted<R> {
    inner: R,
    left: Arc<AtomicU64>,
}

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, into: &mut [u8]) -> Io<usize> {
        let read = self.inner.read(into)?;
        self.left.fetch_update(Relaxed, Relaxed, |left| left.checked_sub(read as u64)).map_err(|_| Error::from(too_many()))?;
        Ok(read)
    }
}

impl<R: Seek> Seek for Counted<R> {
    fn seek(&mut self, to: SeekFrom) -> Io<u64> {
        self.inner.seek(to)
    }
}

fn too_many() -> Problem {
    problem("too_many", "This archive has more files, or longer names, than the machine allows.")
}

fn failed(error: ZipError) -> Problem {
    match error {
        ZipError::Io(error) => error.into(),
        other => problem("broken", other.to_string()),
    }
}

/// `files` in it at most, and `bytes` for their names and everything else in the list of them.
pub fn open<R: Read + Seek>(mut from: R, files: u64, bytes: u64) -> Result<ZipArchive<Counted<R>>> {
    let offset = check_end(&mut from, files)?;
    let left = Arc::new(AtomicU64::new(bytes + 2 * TAIL));
    let archive = ZipArchive::with_config(Config { archive_offset: offset }, Counted { inner: from, left: left.clone() }).map_err(failed)?;
    // From here on it is read file by file.
    left.store(u64::MAX, Relaxed);
    Ok(archive)
}

/// How many files does it say it has? Room for so many is made before the first one is read.
fn check_end(from: &mut (impl Read + Seek), files: u64) -> Result<ArchiveOffset> {
    let size = from.seek(SeekFrom::End(0))?;
    from.seek(SeekFrom::Start(size.saturating_sub(TAIL)))?;
    let mut tail = Vec::new();
    Read::by_ref(from).take(TAIL).read_to_end(&mut tail)?;
    let number = |bytes: &[u8], at: usize, length: usize| bytes.get(at..at + length).map(|bytes| bytes.iter().rev().fold(0u64, |all, byte| all << 8 | u64::from(*byte)));
    let mut offset = ArchiveOffset::Detect;
    for at in 0..tail.len() {
        let here = &tail[at..];
        if here.starts_with(b"PK\x05\x06") && [8, 10].iter().any(|at| number(here, *at, 2).is_some_and(|count| count > files)) {
            return Err(too_many());
        }
        // The bigger kind has its numbers elsewhere. Then only the very place it names counts.
        if here.starts_with(b"PK\x06\x07") {
            let mut end = Vec::new();
            from.seek(SeekFrom::Start(number(here, 8, 8).unwrap_or(0)))?;
            Read::by_ref(from).take(56).read_to_end(&mut end)?;
            if !end.starts_with(b"PK\x06\x06") {
                return Err(problem("broken", "The end of this archive leads nowhere."));
            }
            if [24, 32].iter().any(|at| number(&end, *at, 8).is_none_or(|count| count > files)) {
                return Err(too_many());
            }
            offset = ArchiveOffset::Known(0);
        }
    }
    from.seek(SeekFrom::Start(0))?;
    Ok(offset)
}

#[cfg(test)]
pub mod tests {
    use std::io::{Cursor, Write};

    /// An archive with empty files of these names.
    pub fn named(names: impl Iterator<Item = String>) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in names {
            zip.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            zip.write_all(b"x").unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn what_it_says_about_itself() {
        let open = |bytes: &[u8], files, room| super::open(Cursor::new(bytes.to_vec()), files, room).map(|archive| archive.len()).map_err(|problem| problem.code);
        let fine = named((0..20).map(|n| format!("{n}")));
        assert_eq!(open(&fine, 20, 10_000), Ok(20));
        assert_eq!(open(&fine, 19, 10_000), Err("too_many"));
        assert_eq!(open(&named((0..20).map(|n| format!("{n}{}", "a".repeat(60_000)))), 100, 500_000), Err("too_many"), "long names");
        assert_eq!(open(&named((0..70_000).map(|n| format!("{n}"))), 100_000, 8 << 20), Ok(70_000), "the bigger kind");
        // It says it has 60000 files: room for them would be made before the first one is looked at.
        let mut liar = fine.clone();
        let end = liar.len() - 22;
        liar[end + 8..end + 12].copy_from_slice(&[0x60, 0xea, 0x60, 0xea]);
        assert_eq!(open(&liar, 50_000, 10_000), Err("too_many"));
        // The same with the bigger kind, which has room for a number of 64 bits.
        let mut liar = named((0..70_000).map(|n| format!("{n}")));
        let at = liar.windows(4).rposition(|four| four == b"PK\x06\x06").unwrap();
        liar[at + 24..at + 40].copy_from_slice(&[0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(open(&liar, 500_000, 8 << 20), Err("too_many"));
        assert_eq!(open(b"PK\x03\x04 and nothing else", 10, 10), Err("broken"));
    }
}
