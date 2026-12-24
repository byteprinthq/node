//! Runs git and restic: line by line, with a stop that is felt at once, and nothing left running.
use crate::{
    jobs::Job,
    problem::{Result, problem},
};
use rustix::process::{Pid, Signal, kill_process_group};
use std::{
    collections::VecDeque,
    io::Read,
    process::{Child, Command, Stdio},
    sync::mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    time::{Duration, Instant},
};

/// A line of output. restic writes a path of 4096 bytes with up to six signs for each.
const LONGEST_LINE: usize = 256 * 1024;
/// Lines that wait to be read.
const WAITING: usize = 32;

pub struct End {
    pub code: Option<i32>,
    /// The last lines it complained with.
    pub complaint: String,
}

/// Everything it started goes with it, also when we end in the middle.
struct Group(Child);

impl Drop for Group {
    fn drop(&mut self) {
        if let Some(group) = i32::try_from(self.0.id()).ok().and_then(Pid::from_raw) {
            let _ = kill_process_group(group, Signal::KILL);
        }
        let _ = self.0.wait();
    }
}

pub enum Line {
    Out(String),
    Complaint(String),
    /// More than fits in a line. Half of one would be read as if it were nothing.
    TooLong,
}

fn lines(mut from: impl Read + Send + 'static, send: SyncSender<Line>, longest: usize, wrap: fn(String) -> Line) {
    std::thread::spawn(move || {
        let (mut line, mut piece) = (Vec::new(), [0u8; 16 * 1024]);
        while let Ok(read @ 1..) = from.read(&mut piece) {
            for byte in &piece[..read] {
                // git draws its progress over the same line again and again.
                if matches!(byte, b'\n' | b'\r') {
                    if !line.is_empty() && send.send(wrap(String::from_utf8_lossy(&line).into_owned())).is_err() {
                        return;
                    }
                    line.clear();
                } else if line.len() < longest {
                    line.push(*byte);
                } else if matches!(wrap(String::new()), Line::Out(_)) {
                    let _ = send.send(Line::TooLong);
                    return;
                }
            }
        }
        if !line.is_empty() {
            let _ = send.send(wrap(String::from_utf8_lossy(&line).into_owned()));
        }
    });
}

/// `each` sees the lines; an error from it, a stop of the job or the end of `longest` ends the program.
pub fn run(command: &mut Command, job: Option<&Job>, longest: Option<Duration>, each: &mut dyn FnMut(Option<&Line>) -> Result<()>) -> Result<End> {
    run_with(command, job, longest, LONGEST_LINE, each)
}

/// For programs that put a whole list into one line of at most `line` bytes.
pub fn run_with(command: &mut Command, job: Option<&Job>, longest: Option<Duration>, line: usize, each: &mut dyn FnMut(Option<&Line>) -> Result<()>) -> Result<End> {
    let mut group = Group(command.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?);
    let (send, receive) = sync_channel(if line > LONGEST_LINE { 1 } else { WAITING });
    if let (Some(out), Some(err)) = (group.0.stdout.take(), group.0.stderr.take()) {
        lines(out, send.clone(), line, Line::Out);
        lines(err, send, LONGEST_LINE, Line::Complaint);
    }
    let started = Instant::now();
    let mut complaints = VecDeque::new();
    loop {
        if let Some(job) = job {
            job.go_on()?;
        }
        if longest.is_some_and(|longest| started.elapsed() > longest) {
            return Err(problem("too_slow", "No answer in time."));
        }
        match receive.recv_timeout(Duration::from_millis(300)) {
            Ok(Line::TooLong) => return Err(problem("too_many", "There is more in this list than the machine allows.")),
            Ok(line) => {
                each(Some(&line))?;
                if let Line::Complaint(text) = line {
                    if complaints.len() == 20 {
                        complaints.pop_front();
                    }
                    complaints.push_back(text.chars().take(500).collect::<String>());
                }
            }
            Err(RecvTimeoutError::Timeout) => each(None)?,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let code = group.0.wait()?.code();
    Ok(End { code, complaint: complaints.into_iter().collect::<Vec<_>>().join("\n") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::CommandExt;

    #[test]
    fn lines_ends_and_stops() {
        let mut seen = Vec::new();
        let end = run(Command::new("sh").args(["-c", "echo one; printf 'two\\rthree'; echo bad >&2; exit 3"]).process_group(0), None, None, &mut |line| {
            if let Some(Line::Out(text)) = line {
                seen.push(text.clone());
            }
            Ok(())
        })
        .unwrap();
        assert_eq!((end.code, end.complaint.as_str()), (Some(3), "bad"));
        assert_eq!(seen, ["one", "two", "three"]);
        let long = |size: usize| run_with(Command::new("sh").args(["-c", "head -c 300000 /dev/zero | tr '\\0' a; echo"]).process_group(0), None, None, size, &mut |_| Ok(())).map(|end| end.code).map_err(|problem| problem.code);
        assert_eq!((long(300_000), long(200_000)), (Ok(Some(0)), Err("too_many")), "never half a line");
        let started = Instant::now();
        let slow = run(Command::new("sh").args(["-c", "sleep 30 & sleep 30"]).process_group(0), None, Some(Duration::from_millis(400)), &mut |_| Ok(()));
        assert_eq!(slow.err().unwrap().code, "too_slow");
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
