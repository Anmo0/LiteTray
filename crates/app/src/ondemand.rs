//! A worker thread that exists only while it has work, for errands that come a few times a day:
//! the thread is started by the first command and ends by itself after a quiet while.

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long a worker waits for more before it goes.
const QUIET: Duration = Duration::from_secs(5);

struct Inner<C> {
    name: &'static str,
    /// To the running worker, if there is one.
    slot: Mutex<Option<Sender<C>>>,
    serve: Box<dyn Fn(C, &Receiver<C>) + Send + Sync>,
}

pub struct OnDemand<C>(Arc<Inner<C>>);

impl<C: Send + 'static> OnDemand<C> {
    /// `serve` gets a command, and the receiver to take the ones that came right after it.
    pub fn new(name: &'static str, serve: impl Fn(C, &Receiver<C>) + Send + Sync + 'static) -> Self {
        Self(Arc::new(Inner { name, slot: Mutex::new(None), serve: Box::new(serve) }))
    }

    pub fn send(&self, c: C) {
        let mut slot = self.0.slot.lock().unwrap();
        let c = match slot.as_ref() {
            Some(tx) => match tx.send(c) {
                Ok(()) => return,
                // It ended without a goodbye (it can't: a panic ends the app).
                Err(e) => e.0,
            },
            None => c,
        };
        let (tx, rx) = channel();
        let _ = tx.send(c);
        let me = self.0.clone();
        if std::thread::Builder::new().name(self.0.name.into()).spawn(move || me.run(rx)).is_ok() {
            *slot = Some(tx);
        }
    }
}

impl<C> Inner<C> {
    fn run(&self, rx: Receiver<C>) {
        loop {
            while let Ok(c) = rx.recv_timeout(QUIET) {
                (self.serve)(c, &rx);
            }
            // Nothing can be sent while the slot is held, so no command is lost on the way out.
            let mut slot = self.slot.lock().unwrap();
            match rx.try_recv() {
                Ok(c) => {
                    drop(slot);
                    (self.serve)(c, &rx);
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
                    *slot = None;
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_served_in_order_by_one_thread() {
        let (tx, rx) = channel();
        let tx = Mutex::new(tx);
        let w = OnDemand::new("test", move |c: u32, more| {
            std::thread::sleep(Duration::from_millis(20));
            let mut all = vec![c];
            all.extend(more.try_iter());
            tx.lock().unwrap().send((all, std::thread::current().id())).unwrap();
        });
        for i in 0..4 {
            w.send(i);
        }
        let (mut got, mut ids) = (Vec::new(), Vec::new());
        while got.len() < 4 {
            let (v, id) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            got.extend(v);
            ids.push(id);
        }
        assert_eq!(got, [0, 1, 2, 3]);
        ids.dedup();
        assert_eq!(ids.len(), 1);
        assert!(w.0.slot.lock().unwrap().is_some());
    }
}
