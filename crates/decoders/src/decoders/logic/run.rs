//! The pass: the formulas evaluated at each edge of the input lines (`contracts/logic-decoder.md`, run).

use crate::input::{Chunk, SignalReader};
use crate::run::{DecodeError, End, Run, Sink};
use crate::setup::Setup;

/// The state of a pass. It does nothing until the formulas are compiled and run (T017, T018).
pub(super) struct Logic;

impl Logic {
    pub(super) fn new(setup: &Setup) -> Self {
        let _ = setup;
        Self
    }
}

impl Run for Logic {
    fn process(
        &mut self,
        chunk: &Chunk,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let _ = (chunk, reader, sink);
        Ok(())
    }

    fn finish(
        &mut self,
        end: End,
        reader: &SignalReader,
        sink: &mut Sink,
    ) -> Result<(), DecodeError> {
        let _ = (end, reader, sink);
        Ok(())
    }
}
