//! What can go wrong, as a short code the panel has words for, and a sentence for the log.
use std::{fmt, io};

#[derive(Debug, Clone)]
pub struct Problem {
    pub code: &'static str,
    pub text: String,
    /// Something the panel needs to go on, such as the fingerprint of an unknown machine.
    pub more: Option<serde_json::Value>,
}

pub type Result<T, E = Problem> = std::result::Result<T, E>;

pub fn problem(code: &'static str, text: impl Into<String>) -> Problem {
    Problem { code, text: text.into(), more: None }
}

impl Problem {
    pub fn with(mut self, more: serde_json::Value) -> Self {
        self.more = Some(more);
        self
    }

    /// A finer code. A panel older than it reads `code` and has words for that.
    pub fn exactly(self, code: &str) -> Self {
        self.with(serde_json::json!({ "why": code }))
    }

    pub fn status(&self) -> u16 {
        match self.code {
            "not_signed" => 401,
            "switched_off" => 403,
            "not_found" => 404,
            "busy" => 429,
            "inside" => 500,
            _ => 422,
        }
    }

    pub fn json(&self) -> serde_json::Value {
        let mut answer = serde_json::json!({ "code": self.code, "text": self.text });
        if let Some(more) = &self.more {
            answer["more"] = more.clone();
        }
        answer
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.text)
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        use rustix::io::Errno;
        // A problem that travelled through a reader or writer comes out as it went in.
        if let Some(inner) = error.get_ref().and_then(|inner| inner.downcast_ref::<Problem>()) {
            return inner.clone();
        }
        match Errno::from_io_error(&error) {
            Some(Errno::NOENT) => problem("not_found", "There is no such file."),
            Some(Errno::LOOP | Errno::XDEV) => problem("link", "A link is in the way. Links are not followed."),
            Some(Errno::ACCESS | Errno::PERM) => problem("no_access", "The program may not open this file."),
            Some(Errno::NOSPC | Errno::DQUOT) => problem("disk_full", "The disk of the machine is full."),
            Some(Errno::NOTDIR) => problem("not_folder", "This is not a folder."),
            Some(Errno::ISDIR) => problem("not_file", "This is a folder."),
            Some(Errno::EXIST) => problem("exists", "This name is taken."),
            _ => match error.kind() {
                io::ErrorKind::TimedOut => problem("too_slow", "No answer in time."),
                _ => problem("failed", error.to_string()),
            },
        }
    }
}

impl From<rustix::io::Errno> for Problem {
    fn from(error: rustix::io::Errno) -> Self {
        io::Error::from(error).into()
    }
}

impl std::error::Error for Problem {}

impl From<Problem> for io::Error {
    fn from(problem: Problem) -> Self {
        io::Error::other(problem)
    }
}
