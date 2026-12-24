//! Connections that have not shown a token of the panel yet. Anybody can open these, so there are only a few seats, for a few
//! seconds, and who comes last gets one: the oldest goes. Signed questions leave at once and have places of their own.
use crate::outside::neighbours;
use std::{
    collections::VecDeque,
    net::IpAddr,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};
use tokio::sync::oneshot;

pub struct Waiting {
    seats: usize,
    per_address: usize,
    guests: Mutex<(u64, VecDeque<Guest>)>,
}

struct Guest {
    id: u64,
    from: IpAddr,
    out: oneshot::Sender<()>,
}

/// Given back when this goes.
pub struct Seat {
    room: Arc<Waiting>,
    id: u64,
}

impl Waiting {
    pub fn new(seats: usize, per_address: usize) -> Arc<Self> {
        Arc::new(Self { seats, per_address, guests: Mutex::default() })
    }

    /// The receiver hears `Ok` when somebody else needs the seat.
    pub fn enter(self: &Arc<Self>, from: IpAddr) -> (Seat, oneshot::Receiver<()>) {
        let from = neighbours(from.to_canonical());
        let (out, told) = oneshot::channel();
        let mut guard = self.lock();
        let (next, guests) = &mut *guard;
        let same = guests.iter().filter(|guest| guest.from == from).count();
        let oldest = if same >= self.per_address { guests.iter().position(|guest| guest.from == from) } else { (guests.len() >= self.seats).then_some(0) };
        if let Some(guest) = oldest.and_then(|at| guests.remove(at)) {
            let _ = guest.out.send(());
        }
        *next += 1;
        let id = *next;
        guests.push_back(Guest { id, from, out });
        (Seat { room: self.clone(), id }, told)
    }

    fn lock(&self) -> MutexGuard<'_, (u64, VecDeque<Guest>)> {
        self.guests.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.room.lock().1.retain(|guest| guest.id != self.id);
    }
}
