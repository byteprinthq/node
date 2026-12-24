//! Text and file names over all files of a server. Hits go out one by one, as they are found.
use crate::{
    jobs::Job,
    beneath::{Found, Next, Seen, Volume, clean},
    problem::{Result, problem},
};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkMatch};
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc,
    },
    time::{Duration, Instant},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    text: String,
    #[serde(default)]
    look_in: LookIn,
    /// `text` is a regular expression. Otherwise it is taken letter by letter.
    #[serde(default)]
    pattern: bool,
    #[serde(default)]
    same_case: bool,
    #[serde(default)]
    whole_words: bool,
    /// Only below this folder.
    #[serde(default)]
    folder: String,
    /// Only files like these (`*.yml`), and none like those.
    #[serde(default)]
    only: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    #[serde(default = "most_hits")]
    hits: u64,
    #[serde(default = "most_per_file")]
    per_file: u64,
    #[serde(default = "most_seconds")]
    seconds: u64,
    /// What the egg hides from people.
    #[serde(default)]
    hidden: Vec<String>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum LookIn {
    Names,
    Text,
    #[default]
    Both,
}

fn most_hits() -> u64 {
    500
}
fn most_per_file() -> u64 {
    50
}
fn most_seconds() -> u64 {
    20
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(untagged)]
pub enum Line {
    Name {
        path: String,
        folder: bool,
        size: u64,
        modified: i64,
    },
    Text {
        path: String,
        line: u64,
        /// The line, or the part of a long one around the hit.
        text: String,
        /// Where the first hit is in `text`, in characters.
        from: usize,
        to: usize,
    },
    End {
        end: End,
    },
}

#[derive(Debug, Serialize, PartialEq)]
pub struct End {
    hits: u64,
    files: u64,
    /// Binary, too big or not readable.
    left_out: u64,
    /// Why it ended early: `hits`, `time`, or nothing.
    early: Option<&'static str>,
}

/// Patterns like the ones in a .gitignore.
pub fn patterns(lines: &[String]) -> Result<Gitignore> {
    if lines.len() > 1000 || lines.iter().any(|line| line.len() > 1000) {
        return Err(problem("pattern", "Too many patterns."));
    }
    let mut builder = GitignoreBuilder::new("");
    for line in lines {
        // Wings leaves out lines it cannot read, too.
        let _ = builder.add_line(None, line);
    }
    builder.build().map_err(|error| problem("pattern", error.to_string()))
}

fn names(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    if patterns.len() > 50 || patterns.iter().any(|pattern| pattern.len() > 200) {
        return Err(problem("pattern", "Too many patterns."));
    }
    let mut set = GlobSetBuilder::new();
    for pattern in patterns {
        // A pattern without a slash is about the name, wherever the file is.
        let whole = if pattern.contains('/') { pattern.trim_start_matches('/').to_owned() } else { format!("**/{pattern}") };
        set.add(GlobBuilder::new(&whole).case_insensitive(true).literal_separator(true).build().map_err(|error| problem("pattern", error.to_string()))?);
    }
    set.build().map(Some).map_err(|error| problem("pattern", error.to_string()))
}

impl Question {
    fn matcher(&self) -> Result<RegexMatcher> {
        if self.text.is_empty() || self.text.len() > 1000 || self.text.contains(['\n', '\0']) {
            return Err(problem("pattern", "Type what to look for, one line at most."));
        }
        let mut builder = RegexMatcherBuilder::new();
        builder.case_insensitive(!self.same_case).word(self.whole_words).fixed_strings(!self.pattern).line_terminator(Some(b'\n')).size_limit(2 << 20).dfa_size_limit(4 << 20);
        builder.build(&self.text).map_err(|error| problem("pattern", error.to_string()))
    }
}

struct Hits<'a> {
    path: &'a str,
    matcher: &'a RegexMatcher,
    left: u64,
    count: &'a AtomicU64,
    most: u64,
    until: Instant,
    send: &'a dyn Fn(Line) -> bool,
    stop: &'a AtomicBool,
    binary: bool,
}

impl Sink for Hits<'_> {
    type Error = std::io::Error;

    fn matched(&mut self, _: &Searcher, hit: &SinkMatch<'_>) -> std::io::Result<bool> {
        use grep_matcher::Matcher;
        let bytes = hit.bytes();
        let (mut start, mut end) = (0, 0);
        if let Ok(Some(found)) = self.matcher.find(bytes) {
            (start, end) = (found.start(), found.end());
        }
        let (text, from, to) = cut(bytes, start, end);
        if self.count.fetch_add(1, Relaxed) >= self.most {
            self.count.fetch_sub(1, Relaxed);
            self.stop.store(true, Relaxed);
            return Ok(false);
        }
        if !(self.send)(Line::Text { path: self.path.to_owned(), line: hit.line_number().unwrap_or(0), text, from, to }) {
            self.stop.store(true, Relaxed);
        }
        self.left -= 1;
        Ok(self.left > 0 && !self.stop.load(Relaxed) && Instant::now() < self.until)
    }

    fn binary_data(&mut self, _: &Searcher, _: u64) -> std::io::Result<bool> {
        self.binary = true;
        Ok(false)
    }
}

/// A line of a megabyte is no use on a screen: 60 characters before the hit, 240 in all.
fn cut(line: &[u8], start: usize, end: usize) -> (String, usize, usize) {
    let clear = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace(['\r', '\n'], "").replace('\t', " ");
    let before: Vec<char> = clear(&line[start.saturating_sub(400)..start]).chars().collect();
    let before: String = before[before.len().saturating_sub(60)..].iter().collect();
    let hit: String = clear(&line[start..end.min(start + 1000)]).chars().take(180).collect();
    let after: String = clear(&line[end..line.len().min(end + 1000)]).chars().take(240usize.saturating_sub(before.chars().count() + hit.chars().count())).collect();
    let from = before.chars().count();
    let to = from + hit.chars().count();
    (before + &hit + &after, from, to)
}

/// `send` says whether anybody still listens.
pub fn search(job: &Job, volume: &Volume, question: &Question, read_mb: u64, send: &(dyn Fn(Line) -> bool + Sync)) -> Result<()> {
    let matcher = question.matcher()?;
    let (only, except, hidden) = (names(&question.only)?, names(&question.except)?, patterns(&question.hidden)?);
    let folder = clean(&question.folder)?;
    let most = question.hits.clamp(1, 5000);
    let until = Instant::now() + Duration::from_secs(question.seconds.clamp(1, 50));
    let biggest = read_mb.saturating_mul(1024 * 1024);
    let (count, files, left_out) = (AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0));
    let stop = AtomicBool::new(false);
    let threads = std::thread::available_parallelism().map_or(2, usize::from).div_ceil(2).clamp(1, 4);
    let (work, queue) = mpsc::sync_channel::<(File, String)>(threads * 4);
    let queue = Mutex::new(queue);

    let seen: Result<Seen> = std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let _ = rustix::process::nice(5);
                let mut searcher = SearcherBuilder::new().line_number(true).binary_detection(BinaryDetection::quit(0)).heap_limit(Some(8 << 20)).build();
                loop {
                    let next = queue.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((file, path)) = next else { break };
                    // The queue is emptied also after the end, or the walk would wait for ever.
                    if stop.load(Relaxed) || Instant::now() > until {
                        continue;
                    }
                    files.fetch_add(1, Relaxed);
                    let mut hits = Hits { path: &path, matcher: &matcher, left: question.per_file.clamp(1, 1000), count: &count, most, until, send: &send, stop: &stop, binary: false };
                    if searcher.search_file(&matcher, &file, &mut hits).is_err() || hits.binary {
                        left_out.fetch_add(1, Relaxed);
                    }
                }
            });
        }
        let seen = volume.walk(&folder, &mut |found: &Found<'_>| {
            // Whoever asked has gone.
            if job.go_on().is_err() {
                stop.store(true, Relaxed);
            }
            if stop.load(Relaxed) || Instant::now() > until {
                return Next::Stop;
            }
            let is_folder = found.is_folder();
            if hidden.matched_path_or_any_parents(found.path, is_folder).is_ignore() {
                return Next::Skip;
            }
            let fits = |set: &Option<GlobSet>| set.as_ref().is_some_and(|set| set.is_match(found.path));
            if fits(&except) {
                return Next::Skip;
            }
            let wanted = only.is_none() || (!is_folder && fits(&only));
            if wanted && question.look_in != LookIn::Text && grep_matcher::Matcher::is_match(&matcher, found.name.as_bytes()).unwrap_or(false) {
                if count.fetch_add(1, Relaxed) >= most {
                    count.fetch_sub(1, Relaxed);
                    stop.store(true, Relaxed);
                    return Next::Stop;
                }
                if !send(Line::Name { path: found.path.to_owned(), folder: is_folder, size: if is_folder { 0 } else { found.size() }, modified: found.stat.st_mtime }) {
                    stop.store(true, Relaxed);
                }
            }
            if wanted && question.look_in != LookIn::Names && found.is_file() {
                if found.size() > biggest {
                    left_out.fetch_add(1, Relaxed);
                } else if found.size() > 0 {
                    match found.open() {
                        Ok(file) => {
                            let _ = work.send((file, found.path.to_owned()));
                        }
                        Err(_) => {
                            left_out.fetch_add(1, Relaxed);
                        }
                    }
                }
            }
            Next::Go
        });
        drop(work);
        seen
    });
    let seen = seen?;
    let early = if stop.load(Relaxed) && count.load(Relaxed) >= most { Some("hits") } else { (Instant::now() > until).then_some("time") };
    send(Line::End { end: End { hits: count.load(Relaxed), files: files.load(Relaxed), left_out: left_out.load(Relaxed) + seen.unread, early } });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";

    fn ask(files: &[(&str, &[u8])], question: serde_json::Value) -> Result<(Vec<Line>, End)> {
        let base = tempfile::tempdir().unwrap();
        for (path, bytes) in files {
            let path = base.path().join(SERVER).join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let volume = Volume::open(base.path(), SERVER)?;
        let lines = Mutex::new(Vec::new());
        let question: Question = serde_json::from_value(question).unwrap();
        search(&Job::for_tests(), &volume, &question, 1, &|line| {
            lines.lock().unwrap().push(line);
            true
        })?;
        let mut lines = lines.into_inner().unwrap();
        let Some(Line::End { end }) = lines.pop() else { panic!("no end") };
        lines.sort_by_key(|line| format!("{line:?}"));
        Ok((lines, end))
    }

    const FILES: &[(&str, &[u8])] = &[
        ("server.properties", b"motd=Hello World\r\nport=25565\n"),
        ("plugins/Hello/config.yml", "ä: hello\nb: nothing\nc: (HELLO)\n".as_bytes()),
        ("world/region.mca", b"hello\0hello"),
        ("secret/keys.txt", b"hello"),
    ];

    #[test]
    fn text_and_names() {
        let (lines, end) = ask(FILES, serde_json::json!({ "text": "hello", "hidden": ["secret/"] })).unwrap();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines.contains(&Line::Text { path: "server.properties".into(), line: 1, text: "motd=Hello World".into(), from: 5, to: 10 }));
        assert!(lines.contains(&Line::Text { path: "plugins/Hello/config.yml".into(), line: 1, text: "ä: hello".into(), from: 3, to: 8 }), "characters, not bytes");
        assert!(lines.iter().any(|line| matches!(line, Line::Name { path, folder: true, .. } if path == "plugins/Hello")));
        assert!(!format!("{lines:?}").contains("secret") && !format!("{lines:?}").contains("region"));
        assert_eq!((end.hits, end.left_out, end.early), (4, 1, None));
    }

    #[test]
    fn choices() {
        let hits = |question| ask(FILES, question).unwrap().1.hits;
        assert_eq!(hits(serde_json::json!({ "text": "(HELLO)", "same_case": true })), 1, "letter by letter");
        assert_eq!(hits(serde_json::json!({ "text": "^port=\\d+", "pattern": true })), 1);
        assert_eq!(hits(serde_json::json!({ "text": "hello", "look_in": "names" })), 1);
        assert_eq!(hits(serde_json::json!({ "text": "hello", "look_in": "text", "only": ["*.yml"] })), 2);
        assert_eq!(hits(serde_json::json!({ "text": "hello", "look_in": "text", "except": ["plugins/**", "secret"] })), 1);
        assert_eq!(hits(serde_json::json!({ "text": "hello", "look_in": "text", "folder": "/plugins/" })), 2);
        assert_eq!(hits(serde_json::json!({ "text": "hell", "whole_words": true, "look_in": "text" })), 0);
        let (_, end) = ask(FILES, serde_json::json!({ "text": "hello", "hits": 2 })).unwrap();
        assert_eq!((end.hits, end.early), (2, Some("hits")));
    }

    #[test]
    fn refused() {
        for wrong in [serde_json::json!({ "text": "" }), serde_json::json!({ "text": "(", "pattern": true }), serde_json::json!({ "text": "x{1000000}", "pattern": true }), serde_json::json!({ "text": "x", "only": ["[" ] }), serde_json::json!({ "text": "x", "folder": "../x" })] {
            assert!(ask(FILES, wrong.clone()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn long_lines_and_long_files() {
        let mut long = vec![b'x'; 900_000];
        long.extend_from_slice(b"needle");
        long.extend(vec![b'y'; 1000]);
        let big = vec![b'n'; 2 << 20];
        let (lines, end) = ask(&[("long.txt", &long), ("big.txt", &big)], serde_json::json!({ "text": "needle", "look_in": "text" })).unwrap();
        assert!(matches!(&lines[0], Line::Text { text, from: 60, to: 66, .. } if text.len() == 240 && &text[60..66] == "needle"));
        assert_eq!((lines.len(), end.left_out), (1, 1), "a file over the limit is left out and counted");
        // Slow patterns stay fast: the time grows with the text only.
        let start = Instant::now();
        ask(&[("a.txt", &vec![b'a'; 500_000])], serde_json::json!({ "text": "(a+)+$b", "pattern": true })).unwrap();
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
