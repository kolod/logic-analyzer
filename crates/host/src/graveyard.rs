//! Values that are expensive to drop are dropped on a background thread, not on the thread of the
//! interface.
//!
//! The results of a decoder pass can hold hundreds of thousands of annotations, each with its own
//! text. When newer results replace them, the old ones are often the last owner of all that memory,
//! and freeing it took up to 130 ms of one poll on a slow board, where a poll is meant to stay well under
//! 100 ms (`decoder_i2c::ten_million_samples_decode_without_holding_the_interface`). [`ResultsMap`] keeps the results of the instances and hands every value it replaces
//! or removes to one long-lived thread that only drops what it receives.

use std::collections::BTreeMap;
use std::sync::mpsc::{Sender, channel};

use la_decoders::run::Results;

/// One thread that drops what is sent to it. Started on the first value; if the thread cannot be
/// started, or has gone, the value is dropped where it is (slower, but never lost or leaked).
#[derive(Debug)]
pub(crate) struct Graveyard<T: Send + 'static> {
    sender: Option<Sender<T>>,
    started: bool,
}

impl<T: Send + 'static> Default for Graveyard<T> {
    fn default() -> Self {
        Self {
            sender: None,
            started: false,
        }
    }
}

impl<T: Send + 'static> Graveyard<T> {
    /// Drops `value` on the background thread.
    pub(crate) fn bury(&mut self, value: T) {
        if !self.started {
            self.started = true;
            let (sender, receiver) = channel::<T>();
            let spawned = std::thread::Builder::new()
                .name("la-host-drop".into())
                .spawn(move || {
                    // Ends when the sender is dropped, that is, with the shell.
                    for value in receiver {
                        drop(value);
                    }
                });
            if spawned.is_ok() {
                self.sender = Some(sender);
            } else {
                tracing::warn!(target: "la_host", "the drop thread could not be started");
            }
        }
        if let Some(sender) = &self.sender {
            if let Err(returned) = sender.send(value) {
                self.sender = None;
                drop(returned.0);
            }
        } else {
            drop(value);
        }
    }
}

/// The results of the decoder instances by id. What it replaces or removes is dropped on the
/// background thread.
#[derive(Debug, Default)]
pub(crate) struct ResultsMap {
    map: BTreeMap<u32, Results>,
    graveyard: Graveyard<Results>,
}

impl ResultsMap {
    pub(crate) fn get(&self, id: &u32) -> Option<&Results> {
        self.map.get(id)
    }

    pub(crate) fn contains_key(&self, id: &u32) -> bool {
        self.map.contains_key(id)
    }

    pub(crate) fn insert(&mut self, id: u32, results: Results) {
        if let Some(old) = self.map.insert(id, results) {
            self.graveyard.bury(old);
        }
    }

    pub(crate) fn remove(&mut self, id: &u32) {
        if let Some(old) = self.map.remove(id) {
            self.graveyard.bury(old);
        }
    }

    pub(crate) fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        let gone: Vec<u32> = self.map.keys().copied().filter(|id| !keep(*id)).collect();
        for id in gone {
            self.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::Graveyard;

    struct Counted(Arc<AtomicUsize>, std::thread::ThreadId);

    impl Drop for Counted {
        fn drop(&mut self) {
            // Dropped somewhere other than the thread that buried it.
            if std::thread::current().id() != self.1 {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    #[test]
    fn buried_values_are_dropped_on_another_thread() {
        let dropped = Arc::new(AtomicUsize::new(0));
        let mut graveyard = Graveyard::default();
        for _ in 0..3 {
            graveyard.bury(Counted(Arc::clone(&dropped), std::thread::current().id()));
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while dropped.load(Ordering::SeqCst) < 3 {
            assert!(Instant::now() < deadline, "not dropped in time");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
