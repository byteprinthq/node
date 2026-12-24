//! What takes the space: every folder and file directly below a path with everything in it, and the biggest files.
use crate::{
    few::Few,
    jobs::Job,
    beneath::{Next, Seen, Twice, Volume, clean},
    problem::{Result, problem},
    search::patterns,
};
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    time::{Duration, Instant},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    #[serde(default)]
    folder: String,
    /// How many of the biggest files to name.
    #[serde(default = "most_files")]
    biggest: usize,
    #[serde(default = "most_seconds")]
    seconds: u64,
    /// What the egg hides, and what else the caller does not want to count. It appears in no number.
    #[serde(default)]
    hidden: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
}

fn most_files() -> usize {
    20
}
fn most_seconds() -> u64 {
    30
}

#[derive(Debug, Default, Serialize)]
pub struct Entry {
    name: String,
    folder: bool,
    size: u64,
    files: u64,
    modified: i64,
}

const MOST_ENTRIES: usize = 2000;

/// Bigger is more, and of two with the same size the one with the earlier name.
struct Ranked(Entry);

impl Ord for Ranked {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.size.cmp(&other.0.size).then_with(|| other.0.name.cmp(&self.0.name))
    }
}

impl PartialOrd for Ranked {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Ranked {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Ranked {}

#[derive(Debug, Serialize)]
pub struct Answer {
    folder: String,
    size: u64,
    /// Biggest first, 2000 at most.
    entries: Vec<Entry>,
    more: bool,
    biggest: Vec<(String, u64)>,
    seen: Seen,
    /// The time was over before everything was counted.
    early: bool,
}

pub fn sizes(job: &Job, volume: &Volume, question: &Question) -> Result<Answer> {
    let folder = clean(&question.folder)?;
    let (hidden, except) = (patterns(&question.hidden)?, patterns(&question.except)?);
    // As if it were not there.
    if !folder.is_empty() && [&hidden, &except].iter().any(|out| out.matched_path_or_any_parents(&folder, true).is_ignore()) {
        return Err(problem("not_found", "There is no such file."));
    }
    let mut left_out = Seen::default();
    let until = Instant::now() + Duration::from_secs(question.seconds.clamp(1, 50));
    let most = question.biggest.min(200);
    // There may be millions of them. The walk is through with one before it comes to the next, so only the biggest stay.
    let (mut entries, mut entry, mut left) = (BinaryHeap::<Reverse<Ranked>>::new(), None::<Entry>, false);
    let mut keep = |entry: Option<Entry>| {
        entries.extend(entry.map(|entry| Reverse(Ranked(entry))));
        if entries.len() > MOST_ENTRIES {
            entries.pop();
            left = true;
        }
    };
    let mut biggest: BinaryHeap<Reverse<(u64, String)>> = BinaryHeap::new();
    let (mut twice, mut size, mut early) = (Twice::default(), 0, false);
    let start = if folder.is_empty() { 0 } else { folder.len() + 1 };
    let mut stopped = Ok(());
    let mut seen = volume.walk(&folder, &mut |found| {
        stopped = job.go_on();
        if stopped.is_err() {
            return Next::Stop;
        }
        if Instant::now() > until {
            early = true;
            return Next::Stop;
        }
        if [&hidden, &except].iter().any(|out| out.matched(found.path, found.is_folder()).is_ignore()) {
            *(if found.is_folder() { &mut left_out.folders } else { &mut left_out.files }) += 1;
            return Next::Skip;
        }
        let below = &found.path[start..];
        let top = below.split('/').next().unwrap_or(below);
        if entry.as_ref().is_none_or(|entry| entry.name != top) {
            keep(entry.replace(Entry { name: top.to_owned(), folder: found.is_folder(), modified: found.stat.st_mtime, ..Entry::default() }));
        }
        if found.is_file() && twice.first(&found.stat) && let Some(entry) = &mut entry {
            let bytes = found.size();
            size += bytes;
            entry.size += bytes;
            entry.files += 1;
            if biggest.len() < most || biggest.peek().is_some_and(|Reverse((least, _))| bytes > *least) {
                biggest.push(Reverse((bytes, found.path.to_owned())));
                if biggest.len() > most {
                    biggest.pop();
                }
            }
        }
        Next::Go
    })?;
    stopped?;
    keep(entry);
    seen.files -= left_out.files;
    seen.folders -= left_out.folders;
    let mut few = Few::new(MOST_ENTRIES);
    for Reverse(Ranked(entry)) in entries.into_sorted_vec() {
        let bytes = entry.name.len();
        few.add(entry, bytes);
    }
    let (more, entries) = (left || few.more > 0, few.items);
    let biggest = biggest.into_sorted_vec().into_iter().map(|Reverse((size, path))| (path, size)).collect();
    Ok(Answer { folder, size, entries, more, biggest, seen, early })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_up() {
        const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join(SERVER);
        std::fs::create_dir_all(root.join("world/region")).unwrap();
        std::fs::create_dir_all(root.join("empty")).unwrap();
        std::fs::write(root.join("world/region/a"), [0; 1000]).unwrap();
        std::fs::write(root.join("world/b"), [0; 20]).unwrap();
        std::fs::write(root.join("c"), [0; 300]).unwrap();
        std::fs::hard_link(root.join("c"), root.join("d")).unwrap();
        std::os::unix::fs::symlink("/usr", root.join("usr")).unwrap();
        let volume = Volume::open(base.path(), SERVER).unwrap();
        let ask = |question| sizes(&Job::for_tests(), &volume, &serde_json::from_value(question).unwrap());
        let answer = ask(serde_json::json!({ "biggest": 2 })).unwrap();
        assert_eq!(answer.size, 1320);
        assert_eq!(answer.size, volume.used().unwrap(), "the same as the limit counts");
        let list: Vec<_> = answer.entries.iter().map(|entry| (entry.name.as_str(), entry.size, entry.files, entry.folder)).collect();
        assert_eq!(list, [("world", 1020, 2, true), ("c", 300, 1, false), ("d", 0, 0, false), ("empty", 0, 0, true), ("usr", 0, 0, false)]);
        assert_eq!(answer.biggest, [("world/region/a".to_owned(), 1000), ("c".to_owned(), 300)]);
        assert_eq!(ask(serde_json::json!({ "folder": "world" })).unwrap().entries[0].name, "region");
        // Hidden files are in no number, and neither is what lies in a hidden folder.
        let hidden = |folder: &str| ask(serde_json::json!({ "folder": folder, "hidden": ["/world/region", "c"], "except": ["/empty"] }));
        let answer = hidden("").unwrap();
        let list: Vec<_> = answer.entries.iter().map(|entry| (entry.name.as_str(), entry.size, entry.files)).collect();
        assert_eq!(list, [("d", 300, 1), ("world", 20, 1), ("usr", 0, 0)]);
        assert_eq!((answer.size, answer.seen.files, answer.seen.folders), (320, 3, 1));
        assert_eq!(answer.biggest, [("d".to_owned(), 300), ("world/b".to_owned(), 20)]);
        assert!(["world/region", "empty"].iter().all(|folder| hidden(folder).unwrap_err().code == "not_found"));
        assert!(ask(serde_json::json!({ "folder": "world/region", "hidden": ["/world/"] })).is_err());
        assert!(ask(serde_json::json!({ "folder": "usr" })).is_err() && ask(serde_json::json!({ "folder": "../x" })).is_err());
    }
}
