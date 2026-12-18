//! The channels one instance publishes, handed to the instances that read them
//! (`specs/027-virtual-channels`, research R7).

use std::sync::{Arc, Mutex, PoisonError};

use la_storage::DerivedSnapshot;

/// The latest published state of the channels of one instance. Cheap to clone; every clone sees
/// what the publishing pass last published.
#[derive(Debug, Clone, Default)]
pub struct DerivedSource {
    latest: Arc<Mutex<Option<DerivedSnapshot>>>,
}

impl DerivedSource {
    /// A source that has published nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// What was last published; `None` before the first publication.
    #[must_use]
    pub fn latest(&self) -> Option<DerivedSnapshot> {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Publishes a new state.
    pub fn publish(&self, snapshot: DerivedSnapshot) {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) = Some(snapshot);
    }
}
