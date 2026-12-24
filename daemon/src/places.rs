//! Questions that are answered at once have places: a few for each kind, and for one server not more than two of them. So
//! whoever asks slow machines outside takes nothing away from questions about files here, and nobody takes everything.
use crate::{
    jobs::Job,
    problem::{Problem, Result, problem},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::Notify;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Search and sizes: they read this machine's disk.
    Files,
    /// Files that were moved away, and whether a folder can be written.
    Away,
    /// Another machine is asked what it has.
    Outside,
    /// Backups, wherever they are.
    Backups,
}

impl Kind {
    fn places(self) -> usize {
        match self {
            Self::Files | Self::Backups => 4,
            Self::Away => 3,
            // These only wait.
            Self::Outside => 8,
        }
    }
}

const PER_SERVER: usize = 2;
/// So many more may wait for a moment. A page asks for a few things at once.
const WAITING: usize = 6;
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 8 });

#[derive(Default)]
pub struct Places {
    taken: Mutex<HashMap<(Kind, String), Count>>,
    freed: Notify,
}

#[derive(Default, Clone, Copy)]
struct Count {
    inside: usize,
    waiting: usize,
}

/// Given back when this goes.
pub struct Turn {
    places: Arc<Places>,
    kind: Kind,
    server: String,
    waits: bool,
}

fn busy() -> Problem {
    problem("busy", "Too many questions at the same time.")
}

impl Places {
    fn change<T>(&self, kind: Kind, server: &str, change: impl FnOnce(&mut Count, usize) -> T) -> T {
        let mut taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let inside = taken.iter().filter(|((other, _), _)| *other == kind).map(|(_, count)| count.inside).sum();
        let key = (kind, server.to_owned());
        let count = taken.entry(key.clone()).or_default();
        let end = change(count, inside);
        if count.inside + count.waiting == 0 {
            taken.remove(&key);
        }
        end
    }

    /// `server` is empty for questions about the whole node.
    pub async fn enter(self: &Arc<Self>, kind: Kind, server: &str, job: &Job) -> Result<Turn> {
        self.change(kind, server, |count, _| {
            let fits = count.waiting < WAITING;
            count.waiting += usize::from(fits);
            if fits { Ok(()) } else { Err(busy()) }
        })?;
        let mut turn = Turn { places: self.clone(), kind, server: server.to_owned(), waits: true };
        let place = async {
            loop {
                let freed = self.freed.notified();
                tokio::pin!(freed);
                // Before the look, so that nothing that happens after it is missed.
                freed.as_mut().enable();
                let mine = self.change(kind, server, |count, inside| {
                    let fits = count.inside < PER_SERVER && inside < kind.places();
                    if fits {
                        count.inside += 1;
                        count.waiting -= 1;
                    }
                    fits
                });
                if mine {
                    return Ok(());
                }
                freed.await;
            }
        };
        tokio::time::timeout(PATIENCE, job.during(place)).await.map_err(|_| busy())??;
        turn.waits = false;
        Ok(turn)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.places.change(self.kind, &self.server, |count, _| {
            let number = if self.waits { &mut count.waiting } else { &mut count.inside };
            *number = number.saturating_sub(1);
        });
        self.places.freed.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nobody_takes_everything() {
        let (places, job) = (Arc::new(Places::default()), Job::for_tests());
        let enter = |kind, server: &'static str| {
            let (places, job) = (places.clone(), job.clone());
            async move { places.enter(kind, server, &job).await }
        };
        let mut held = Vec::new();
        for server in ["a", "a", "b", "b", "c", "c", "d", "d"] {
            held.push(enter(Kind::Outside, server).await.unwrap());
        }
        assert_eq!(enter(Kind::Outside, "e").await.err().unwrap().code, "busy", "all places outside are taken");
        let here = [enter(Kind::Files, "a").await.unwrap(), enter(Kind::Files, "a").await.unwrap()];
        assert_eq!(enter(Kind::Files, "a").await.err().unwrap().code, "busy", "two for one server");
        drop(enter(Kind::Files, "b").await.unwrap());
        // Somebody who waits gets the place that becomes free.
        let next = tokio::spawn(enter(Kind::Files, "a"));
        tokio::time::sleep(Duration::from_millis(100)).await;
        drop(here);
        next.await.unwrap().unwrap();
        // And not more than a few wait.
        let waiting: Vec<_> = (0..WAITING).map(|_| tokio::spawn(enter(Kind::Outside, "a"))).collect();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let started = std::time::Instant::now();
        assert!(enter(Kind::Outside, "a").await.is_err() && started.elapsed() < Duration::from_millis(500));
        for one in waiting {
            assert!(one.await.unwrap().is_err());
        }
        drop(held);
        assert!(places.taken.lock().unwrap().is_empty(), "nothing is left over");
    }
}
