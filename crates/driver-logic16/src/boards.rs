//! The table of boards, their states and the descriptors the provider lists.
//!
//! The table is a plain value behind one lock; nothing here does I/O. A scan reads the bus first
//! (without the lock) and then calls [`Table::reconcile`] with what it saw; a preparation worker
//! reports its result with [`Table::finish`].
//!
//! Every board the driver sees at a position where it has not prepared one in this run is
//! prepared, whatever it reports (research R8: on Windows the strings may be stale, so they cannot
//! tell which firmware runs). A board is in one of three states while it is in the table:
//!
//! - `Preparing`: a worker loads the firmware and checks the answer. The board stays listed (with
//!   the same identity) while it is off the bus during the renumeration.
//! - `Ready`: prepared in this run and still on the bus at the address it came back with; it can be
//!   opened. A board that leaves the bus, or shows up at another address (it was unplugged and
//!   plugged in again between two scans), is prepared again.
//! - `Failed`: the preparation failed. The board stays listed while it is on the bus, and for
//!   [`FAILED_LISTING`] after the moment it failed if it left the bus. `open` hands the error over
//!   once; after that the next scan prepares the board again.

use std::collections::BTreeMap;
use std::time::Duration;

use la_core::Error;
use la_devices::error as device_error;
use la_devices::{Capabilities, DeviceDescriptor, DeviceId, SampleRates};

use crate::protocol::{CHANNELS, FAILED_LISTING, MAX_RATES, SAMPLE_RATES};
use crate::usb::{BoardKey, UsbInfo};

/// The name of the board in the device list (a proper name, not translated).
pub(crate) const NAME: &str = "mcupro Logic16 clone";

/// What the board can do: 16 channels, the exact rates of the protocol with the channel limit, no
/// trigger, no memory (it streams).
pub(crate) fn capabilities() -> Capabilities {
    Capabilities {
        channels: CHANNELS,
        sample_rates: SampleRates::List(SAMPLE_RATES.to_vec()),
        triggers: Vec::new(),
        buffer_depth: None,
        trigger_limits: la_devices::TriggerLimits::NONE,
        pre_post: Vec::new(),
        buffer_depths: Vec::new(),
        bursts: None,
        max_rates: MAX_RATES.to_vec(),
        actions: Vec::new(),
        chainable: false,
    }
}

/// Where a board is in its life.
#[derive(Debug)]
pub(crate) enum State {
    /// Prepared in this run; `address` is where it came back on the bus.
    Ready { address: u8 },
    /// A worker is loading the firmware.
    Preparing,
    /// The preparation failed; `error` is waiting to be handed over by `open`.
    Failed { error: Option<Error> },
}

#[derive(Debug)]
pub(crate) struct Board {
    pub(crate) state: State,
    /// When the state last changed (the provider's timer).
    pub(crate) since: Duration,
}

/// The boards the provider knows, by position on the bus.
#[derive(Debug, Default)]
pub(crate) struct Table {
    boards: BTreeMap<BoardKey, Board>,
}

impl Table {
    /// Brings the table in line with the bus and returns the boards that need a preparation
    /// worker now (the caller starts one for each).
    ///
    /// Devices that are not boards of this driver are ignored. A board that is gone is dropped,
    /// except one that is being prepared (it is off the bus on purpose) and one that failed
    /// recently.
    pub(crate) fn reconcile(&mut self, seen: &[UsbInfo], now: Duration) -> Vec<BoardKey> {
        let mut to_prepare = Vec::new();
        let mut present = Vec::new();
        for info in seen.iter().filter(|info| info.is_logic16()) {
            present.push(info.key.clone());
            let prepare = match self.boards.get(&info.key).map(|board| &board.state) {
                // The worker finishes its own board; a failure waits for `open`.
                Some(State::Preparing | State::Failed { error: Some(_) }) => false,
                Some(State::Ready { address }) => *address != info.address,
                // New here, or its failure was handed over: prepare it (again).
                None | Some(State::Failed { error: None }) => true,
            };
            if prepare {
                tracing::info!(
                    target: "la_driver_logic16",
                    board = %info.key,
                    address = info.address,
                    manufacturer = info.manufacturer.as_deref().unwrap_or(""),
                    product = info.product.as_deref().unwrap_or(""),
                    driver = info.driver.as_deref().unwrap_or(""),
                    "a board to prepare was found"
                );
                to_prepare.push(info.key.clone());
                self.boards.insert(
                    info.key.clone(),
                    Board {
                        state: State::Preparing,
                        since: now,
                    },
                );
            }
        }
        self.boards.retain(|key, board| {
            present.contains(key)
                || match board.state {
                    State::Ready { .. } => false,
                    State::Preparing => true,
                    State::Failed { .. } => now.saturating_sub(board.since) < FAILED_LISTING,
                }
        });
        to_prepare
    }

    /// The result of a preparation worker: the address the board came back at, or the error.
    /// Ignored if the board is not being prepared (it was dropped meanwhile).
    pub(crate) fn finish(&mut self, key: &BoardKey, result: Result<u8, Error>, now: Duration) {
        let Some(board) = self.boards.get_mut(key) else {
            return;
        };
        if !matches!(board.state, State::Preparing) {
            return;
        }
        board.state = match result {
            Ok(address) => State::Ready { address },
            Err(error) => {
                tracing::warn!(
                    target: "la_driver_logic16",
                    board = %key,
                    code = error.code(),
                    detail = error.detail(),
                    "the preparation of the board failed"
                );
                State::Failed { error: Some(error) }
            }
        };
        board.since = now;
        tracing::info!(
            target: "la_driver_logic16",
            board = %key,
            state = state_name(&board.state),
            "the state of the board changed"
        );
    }

    /// A ready board did not answer when it was opened: the next scan prepares it again.
    pub(crate) fn forget_ready(&mut self, key: &BoardKey, now: Duration) {
        if let Some(board) = self.boards.get_mut(key) {
            if matches!(board.state, State::Ready { .. }) {
                board.state = State::Failed { error: None };
                board.since = now;
            }
        }
    }

    /// Whether any board is known.
    pub(crate) fn is_empty(&self) -> bool {
        self.boards.is_empty()
    }

    /// What `open` of `id` may do: the key and descriptor of a ready board, or the typed result
    /// of every other state (a failure is handed over once).
    pub(crate) fn take_open(
        &mut self,
        id: &DeviceId,
    ) -> Result<(BoardKey, DeviceDescriptor), Error> {
        let Some(key) = self.key_of(id) else {
            return Err(device_error::not_found(id.as_str()));
        };
        let descriptor = self
            .descriptors()
            .into_iter()
            .find(|descriptor| descriptor.id == *id)
            .ok_or_else(|| device_error::not_found(id.as_str()))?;
        match self.boards.get_mut(&key).map(|board| &mut board.state) {
            Some(State::Ready { .. }) => Ok((key, descriptor)),
            Some(State::Failed { error }) => {
                Err(error.take().unwrap_or_else(crate::error::preparing))
            }
            Some(State::Preparing) => Err(crate::error::preparing()),
            None => Err(device_error::not_found(id.as_str())),
        }
    }

    /// The key whose identity is `id`, if any: the identity is compared as a whole.
    fn key_of(&self, id: &DeviceId) -> Option<BoardKey> {
        self.boards
            .keys()
            .find(|key| key.device_id() == *id)
            .cloned()
    }

    /// The descriptors of the known boards, in the order of their keys. When there are several
    /// boards the names carry a number (1, 2, ...) in that order; a single board has none.
    pub(crate) fn descriptors(&self) -> Vec<DeviceDescriptor> {
        let several = self.boards.len() > 1;
        self.boards
            .keys()
            .enumerate()
            .map(|(index, key)| DeviceDescriptor {
                id: key.device_id(),
                name: if several {
                    format!("{NAME} ({})", index.saturating_add(1))
                } else {
                    NAME.to_owned()
                },
                simulated: false,
                capabilities: capabilities(),
            })
            .collect()
    }
}

fn state_name(state: &State) -> &'static str {
    match state {
        State::Ready { .. } => "ready",
        State::Preparing => "preparing",
        State::Failed { .. } => "failed",
    }
}
