//! A repository over https. git runs in a box: it sees nothing but its own empty folder, runs no hooks, and reaches the
//! outside only through our gateway. What it brings is then copied like files from anywhere else.
use super::Tools;
use crate::{
    beneath::{Next, Room, Volume},
    child::{self, Line},
    client::NAME,
    gateway::{Gateway, not_this_machine},
    jobs::{Job, random_id},
    problem::{Problem, Result, problem},
    sandbox::Limits,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use hyper::Uri;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    address: String,
    /// A branch or tag. Nothing: what the repository calls its main one.
    #[serde(default)]
    branch: Option<String>,
    #[serde(default)]
    user: Option<String>,
    /// A password or token.
    #[serde(default)]
    password: Option<String>,
}

pub fn program() -> Option<PathBuf> {
    ["/usr/bin/git", "/bin/git", "/usr/local/bin/git"].iter().map(PathBuf::from).find(|path| path.is_file())
}

/// A folder of ours that goes when nobody needs it any more.
pub struct Work(PathBuf);

impl Work {
    pub fn new(tools: &Tools) -> Result<Self> {
        let path = tools.work.join(random_id());
        std::fs::create_dir(&path)?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Address {
    pub fn check(&self) -> Result<()> {
        let wrong = || problem("address", "This is not a complete https address.");
        let uri: Uri = self.address.parse().map_err(|_| wrong())?;
        let host = uri.host().filter(|_| uri.scheme_str() == Some("https") && uri.authority().is_some_and(|a| !a.as_str().contains('@')));
        not_this_machine(host.ok_or_else(wrong)?)?;
        let bad = |branch: &String| branch.is_empty() || branch.len() > 250 || branch.starts_with('-') || branch.contains("..") || branch.contains(|c: char| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c));
        if self.branch.as_ref().is_some_and(bad) {
            return Err(problem("branch", "This is not a name of a branch or tag."));
        }
        Ok(())
    }

    /// git with nothing of the machine's own settings, in a box with one folder.
    fn command(&self, folder: &Path, gateway: &Gateway) -> Result<Command> {
        let git = program().ok_or_else(|| problem("no_git", "git is not installed on the node."))?;
        let mut limits = Limits::basics();
        limits.write.push(folder.to_owned());
        limits.connect = Some(vec![gateway.port]);
        // How much it needs is up to the repository. This is plenty for real ones.
        limits.memory_mb = Some(512);
        let mut command = limits.command(&git)?;
        let mut settings = vec![
            ("core.hooksPath".to_owned(), "/dev/null".to_owned()),
            ("core.fsmonitor".into(), "false".into()),
            ("protocol.allow".into(), "never".into()),
            ("protocol.https.allow".into(), "always".into()),
            ("http.followRedirects".into(), "initial".into()),
            ("http.proxy".into(), gateway.address()),
            ("http.userAgent".into(), format!("git/{NAME}")),
            ("http.lowSpeedLimit".into(), "100".into()),
            ("http.lowSpeedTime".into(), "60".into()),
            ("credential.helper".into(), String::new()),
            ("submodule.recurse".into(), "false".into()),
            ("gc.auto".into(), "0".into()),
            ("maintenance.auto".into(), "false".into()),
            ("pack.threads".into(), "2".into()),
            ("core.bigFileThreshold".into(), "16m".into()),
            ("core.deltaBaseCacheLimit".into(), "32m".into()),
            ("index.threads".into(), "2".into()),
        ];
        if let Some(password) = &self.password {
            let user = self.user.as_deref().filter(|user| !user.is_empty()).unwrap_or("git");
            // Only for this address, and in the environment, where other people of the machine cannot read it.
            settings.push((format!("http.{}.extraHeader", self.address), format!("Authorization: Basic {}", STANDARD.encode(format!("{user}:{password}")))));
        }
        command.env("HOME", folder).env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_TERMINAL_PROMPT", "0").env("GIT_CONFIG_COUNT", settings.len().to_string());
        for (at, (name, value)) in settings.iter().enumerate() {
            command.env(format!("GIT_CONFIG_KEY_{at}"), name).env(format!("GIT_CONFIG_VALUE_{at}"), value);
        }
        command.current_dir(folder);
        Ok(command)
    }

    /// Branches and tags.
    pub fn look(&self, tools: &Tools, job: &Job) -> Result<Value> {
        self.check()?;
        let gateway = tools.handle.block_on(Gateway::open(tools.outside.clone()))?;
        let folder = Work::new(tools)?;
        let (mut main, mut branches, mut tags) = (None, Vec::new(), Vec::new());
        let mut command = self.command(folder.path(), &gateway)?;
        let end = child::run(command.args(["ls-remote", "--symref", "--", &self.address]), Some(job), Some(Duration::from_secs(40)), &mut |line| {
            let Some(Line::Out(line)) = line else { return Ok(()) };
            if let Some(name) = line.strip_prefix("ref: refs/heads/").and_then(|rest| rest.strip_suffix("\tHEAD")) {
                main = Some(name.to_owned());
            } else if let Some((_, name)) = line.split_once('\t') {
                if let Some(name) = name.strip_prefix("refs/heads/") && name.len() <= 250 && branches.len() < 5000 {
                    branches.push(name.to_owned());
                } else if let Some(name) = name.strip_prefix("refs/tags/") && !name.ends_with("^{}") && name.len() <= 250 && tags.len() < 5000 {
                    tags.push(name.to_owned());
                }
            }
            Ok(())
        })?;
        if end.code != Some(0) {
            return Err(told(&end.complaint));
        }
        Ok(json!({ "main": main, "branches": branches, "tags": tags }))
    }

    pub fn clone_into_work(&self, job: &Job, room: &Room, tools: &Tools) -> Result<Work> {
        self.check()?;
        job.step("download");
        let gateway = tools.handle.block_on(Gateway::open(tools.outside.clone()))?;
        let folder = Work::new(tools)?;
        // The size is not known before. It is watched, and what does not fit into the server is ended.
        let most = room.left().min(tools.limits.archive_mb * 1024 * 1024);
        let mut command = self.command(folder.path(), &gateway)?;
        let volume = Volume::plain(folder.path())?;
        let keep = tools.limits.keep_free_mb.saturating_mul(1024 * 1024);
        let mut before = volume.free_on_disk()?;
        command.args(["clone", "--progress", "--depth", "1", "--single-branch", "--no-tags", "--template="]);
        if let Some(branch) = &self.branch {
            command.args(["--branch", branch]);
        }
        let mut looked = Instant::now();
        let end = child::run(command.args(["--", &self.address, "copy"]), Some(job), None, &mut |line| {
            if let Some(Line::Complaint(line)) = line && let Some((step, rest)) = line.split_once(':') {
                let percent = rest.trim_start().split('%').next().and_then(|percent| percent.trim().parse::<u64>().ok());
                if let Some(percent) = percent.filter(|_| step.ends_with("Receiving objects")) {
                    job.tell(|state| (state.done, state.total) = (percent, Some(100)));
                }
            }
            if looked.elapsed() > Duration::from_millis(300) {
                // What came since the last look may come twice until the next one.
                let free = volume.free_on_disk()?;
                if free < keep.saturating_add(before.saturating_sub(free) * 2) {
                    return Err(problem("disk_full", "The disk of the machine is nearly full."));
                }
                before = free;
                if size(folder.path())? > most.saturating_mul(2) {
                    return Err(problem("no_room", "The repository is bigger than the space that is left."));
                }
                looked = Instant::now();
            }
            Ok(())
        })?;
        if end.code != Some(0) {
            return Err(told(&end.complaint));
        }
        job.tell(|state| (state.done, state.total) = (0, None));
        std::fs::rename(folder.path().join("copy"), folder.path().join("files"))?;
        Ok(folder)
    }
}

fn size(folder: &Path) -> Result<u64> {
    let mut all = 0;
    Volume::plain(folder)?.walk("", &mut |found| {
        all += if found.is_file() { found.size() } else { 0 };
        Next::Go
    })?;
    Ok(all)
}

/// git speaks English here (LC_ALL=C), and only to people. The usual endings get a code, the rest goes along as it is.
fn told(complaint: &str) -> Problem {
    let has = |words: &[&str]| words.iter().any(|word| complaint.contains(word));
    if has(&["response 403 from proxy", "CONNECT tunnel failed, response 403", "code 403 from proxy"]) {
        problem("address_private", "This address leads into a private network, to this machine, or nowhere.")
    } else if has(&["Authentication failed", "could not read Username", "could not read Password", "error: 401", "error: 403"]) {
        problem("sign_in", "The repository wants a name and a password or token.")
    } else if has(&["Remote branch", "not found in upstream"]) {
        problem("branch", "There is no such branch or tag.")
    } else if has(&["not found", "error: 404", "does not appear to be a git repository"]) {
        problem("not_found", "There is no repository at this address.")
    } else if has(&["No space left"]) {
        problem("disk_full", "The disk of the machine is full.")
    } else {
        let last = complaint.lines().rfind(|line| line.contains("fatal")).or_else(|| complaint.lines().last()).unwrap_or("git ended without a word.");
        problem("no_connection", last)
    }
}
