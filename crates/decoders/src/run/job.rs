//! The chunk loop: cutting the capture into bounded chunks and driving a decoder through them
//! (research R6). This is the synchronous core; the supervised worker around it is built on top.

use std::sync::atomic::{AtomicBool, Ordering};

use la_core::Error;
use la_storage::{DerivedSnapshot, Snapshot};

use super::{DerivedSource, End, Run, Sink};
use crate::descriptor::Descriptor;
use crate::error;
use crate::input::{Chunk, ItemChunk, SignalReader, SnapshotSource};
use crate::model::Bounds;
use crate::setup::{InstanceId, Setup};
use crate::stack::ItemInput;
use crate::store::Full;

/// The default most edges in one chunk.
pub const DEFAULT_CHUNK_EDGES: usize = 65_536;
/// The default longest span of positions in one chunk.
pub const DEFAULT_CHUNK_SPAN: u64 = 1 << 22;

/// How big a chunk may be, so that one call of a decoder takes milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkLimits {
    /// The most edges (of all assigned channels together) in a chunk, at least 1.
    pub max_edges: usize,
    /// The longest span of positions in a chunk, at least 1.
    pub max_span: u64,
}

impl Default for ChunkLimits {
    fn default() -> Self {
        Self {
            max_edges: DEFAULT_CHUNK_EDGES,
            max_span: DEFAULT_CHUNK_SPAN,
        }
    }
}

/// How an [`Pass::advance`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Advance {
    /// Everything of the snapshot has been processed.
    CaughtUp,
    /// The cancel flag was seen at a chunk boundary.
    Cancelled,
    /// A limit was reached; the decoder was told to return.
    Limit(Full),
}

/// How a whole pass ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The capture is closed and all of it was processed.
    Complete,
    /// Cancelled (or the capture stopped growing and the caller gave up waiting).
    Cancelled,
    /// A limit was reached; what was found is kept, incomplete.
    Limit(Full),
}

/// One pass of a decoder over a capture.
pub struct Pass {
    run: Box<dyn Run>,
    descriptor: &'static Descriptor,
    setup: Setup,
    sink: Sink,
    position: u64,
    chunks: u64,
    /// The coverage reported so far; it never goes back.
    reported: u64,
    /// The instances whose channels the setup reads, with what they publish (decoder API 2.0).
    sources: Vec<(InstanceId, DerivedSource)>,
    /// Where the channels this instance publishes go.
    output: Option<DerivedSource>,
}

impl Pass {
    /// A pass at position 0.
    #[must_use]
    pub fn new(
        descriptor: &'static Descriptor,
        setup: Setup,
        run: Box<dyn Run>,
        mut sink: Sink,
    ) -> Self {
        sink.set_virtual_channels(
            u8::try_from(descriptor.published(&setup).len()).unwrap_or(u8::MAX),
        );
        sink.set_targets(setup.channels.values().copied());
        Self {
            run,
            descriptor,
            setup,
            sink,
            position: 0,
            chunks: 0,
            reported: 0,
            sources: Vec::new(),
            output: None,
        }
    }

    /// Reads the channels of other instances from these sources: a chunk never goes beyond the
    /// watermark of any of them, and the pass ends whole only when they all ended whole.
    #[must_use]
    pub fn with_sources(mut self, sources: Vec<(InstanceId, DerivedSource)>) -> Self {
        self.sources = sources;
        self
    }

    /// Publishes the channels of this instance to `output` after every chunk.
    #[must_use]
    pub fn with_output(mut self, output: DerivedSource) -> Self {
        self.output = Some(output);
        self
    }

    /// Publishes the channels of this instance to its output, if it has one.
    pub fn publish_channels(&mut self) {
        if let Some(snapshot) = self.sink.publish_channels() {
            if let Some(output) = &self.output {
                output.publish(snapshot);
            }
        }
    }

    /// Ends the channels of this instance (whole or not) and publishes them.
    pub fn end_channels(&mut self, whole: bool) {
        self.sink.end_channels(whole);
        self.publish_channels();
    }

    /// What each source has published so far (`None` before its first publication).
    fn source_states(&self) -> Vec<(InstanceId, Option<DerivedSnapshot>)> {
        self.sources
            .iter()
            .map(|(id, source)| (*id, source.latest()))
            .collect()
    }

    /// The reader of the setup over `snapshot` and the published `states` of the sources.
    fn reader(
        &self,
        snapshot: &Snapshot,
        states: &[(InstanceId, Option<DerivedSnapshot>)],
    ) -> SignalReader {
        SignalReader::from_setup(snapshot.clone(), self.descriptor, &self.setup, &|id| {
            states
                .iter()
                .find(|(i, _)| *i == id)
                .and_then(|(_, s)| s.clone())
        })
    }

    /// Everything before this position has been processed.
    #[must_use]
    pub fn position(&self) -> u64 {
        self.position
    }

    /// How many chunks have been processed.
    #[must_use]
    pub fn chunks(&self) -> u64 {
        self.chunks
    }

    /// The output.
    #[must_use]
    pub fn sink(&mut self) -> &mut Sink {
        &mut self.sink
    }

    /// Consumes the pass into its output.
    #[must_use]
    pub fn into_sink(self) -> Sink {
        self.sink
    }

    /// The end of the chunk that starts at the current position: at most `max_span` positions and
    /// at most `max_edges` edges, and not beyond the snapshot.
    fn chunk_end(&self, reader: &SignalReader, limits: &ChunkLimits, available: u64) -> u64 {
        let max_edges = limits.max_edges.max(1);
        let ceiling = self
            .position
            .saturating_add(limits.max_span.max(1))
            .min(available);
        // The edge after the allowed number starts the next chunk.
        match reader.edges(self.position, ceiling).nth(max_edges) {
            Some(edge) if edge.position > self.position => edge.position,
            Some(_) => self.position.saturating_add(1).min(ceiling),
            None => ceiling,
        }
    }

    /// Processes the snapshot chunk by chunk until it is exhausted, a cancel is seen or a limit is
    /// reached. `on_chunk` is told the position reached after every chunk and may read the sink (to publish
    /// results).
    ///
    /// # Errors
    ///
    /// `decoder.failed` if the decoder returned an error (what it stored before is kept).
    pub fn advance(
        &mut self,
        snapshot: &Snapshot,
        limits: &ChunkLimits,
        cancel: &AtomicBool,
        on_chunk: &mut dyn FnMut(u64, &mut Sink),
    ) -> Result<Advance, Error> {
        let states = self.source_states();
        let reader = self.reader(snapshot, &states);
        let available = available(snapshot, &states);
        self.sink.set_bounds(Bounds {
            length: snapshot.length(),
            channels: snapshot.channels(),
        });
        loop {
            if cancel.load(Ordering::Acquire) {
                return Ok(Advance::Cancelled);
            }
            if self.position >= available {
                return Ok(Advance::CaughtUp);
            }
            let end = self.chunk_end(&reader, limits, available);
            let chunk = Chunk {
                start: self.position,
                end,
                capture_length: snapshot.length(),
                gaps: reader.gaps_in(self.position, end),
            };
            self.sink.set_window(self.position.max(self.reported), end);
            let result = self.run.process(&chunk, &reader, &mut self.sink);
            if let Some(full) = self.sink.full() {
                self.sink.set_coverage(self.reported, true);
                return Ok(Advance::Limit(full));
            }
            if let Err(e) = result {
                self.sink.set_coverage(self.reported, true);
                tracing::warn!(decoder = self.descriptor.id, "a decoder returned an error");
                return Err(error::failed(format!(
                    "decoder `{}` failed at position {}: {}",
                    self.descriptor.id, self.position, e.detail
                )));
            }
            self.position = end;
            self.chunks = self.chunks.saturating_add(1);
            // A decoder that holds work back says how far its output is final; coverage never
            // exceeds the chunk and never goes back (decoder API 1.1).
            let covered = self
                .run
                .final_through()
                .map_or(end, |through| through.min(end))
                .max(self.reported);
            self.reported = covered;
            self.sink.set_coverage(covered, false);
            self.publish_channels();
            on_chunk(self.position, &mut self.sink);
        }
    }

    /// Whether more is final now than the pass has processed (a source grew meanwhile).
    fn behind(&self, snapshot: &Snapshot) -> bool {
        self.position < available(snapshot, &self.source_states())
    }

    /// How the sources stand: `Some(true)` when every one ended whole, `Some(false)` when one
    /// ended cut or failed, `None` while one is still running (or there are none: `Some(true)`).
    fn sources_ended(&self) -> Option<bool> {
        let mut all = Some(true);
        for (_, state) in self.source_states() {
            match state.and_then(|s| s.ended()) {
                Some(false) => return Some(false),
                Some(true) => {}
                None => all = None,
            }
        }
        all
    }

    /// Tells the decoder the pass is over so that it can flush what is pending.
    ///
    /// # Errors
    ///
    /// `decoder.failed` if the decoder returned an error.
    pub fn finish(&mut self, snapshot: &Snapshot, end: End) -> Result<(), Error> {
        let states = self.source_states();
        let reader = self.reader(snapshot, &states);
        self.sink.set_bounds(Bounds {
            length: snapshot.length(),
            channels: snapshot.channels(),
        });
        self.sink
            .set_window(self.position.max(self.reported), snapshot.length());
        let result = self.run.finish(end, &reader, &mut self.sink);
        // A pass that ended whole has drained everything it held back; a cut one covers what it
        // had reported.
        let cut = end == End::Cut || self.sink.full().is_some();
        if !cut {
            self.reported = self.reported.max(self.position);
        }
        self.sink.set_coverage(self.reported, cut);
        self.end_channels(!cut);
        if self.sink.full().is_some() {
            // The limit was already reached: a flush that cannot be stored is not a failure.
            return Ok(());
        }
        result.map_err(|e| {
            error::failed(format!(
                "decoder `{}` failed when finishing: {}",
                self.descriptor.id, e.detail
            ))
        })
    }
}

/// What is final: nothing beyond the capture or the watermark of a source.
fn available(snapshot: &Snapshot, states: &[(InstanceId, Option<DerivedSnapshot>)]) -> u64 {
    states.iter().fold(snapshot.length(), |a, (_, s)| {
        a.min(s.as_ref().map_or(0, DerivedSnapshot::watermark))
    })
}

/// The most items handed to an upper decoder in one chunk.
const ITEMS_PER_CHUNK: usize = 4_096;

/// Runs the pass of a decoder that reads the items of the decoder below it.
///
/// Items come in chunks: those whose end is at or below the watermark of the lower pass. The lower
/// pass that is still running is waited for (`wait`); when it ends whole, this pass ends whole; when
/// it ends cut or failed, this pass keeps what it made and marks it incomplete (it does not fail).
/// `capture` gives the snapshots annotations are checked against.
///
/// # Errors
///
/// `decoder.failed` if the decoder returned an error.
pub fn run_item_pass(
    pass: &mut Pass,
    input: &mut ItemInput,
    capture: &dyn SnapshotSource,
    cancel: &AtomicBool,
    wait: &mut dyn FnMut() -> bool,
    on_chunk: &mut dyn FnMut(u64, &mut Sink),
) -> Result<Outcome, Error> {
    loop {
        let snapshot = capture.snapshot();
        if cancel.load(Ordering::Acquire) {
            pass.finish(&snapshot, End::Cut)?;
            return Ok(Outcome::Cancelled);
        }
        let read = input.read(ITEMS_PER_CHUNK);
        if !read.items.is_empty() || read.covered > pass.position {
            pass.sink.set_bounds(Bounds {
                length: snapshot.length(),
                channels: snapshot.channels(),
            });
            let gaps = snapshot
                .gaps()
                .iter()
                .filter(|g| g.start >= pass.position && g.start < read.covered)
                .copied()
                .collect();
            let chunk = ItemChunk {
                items: read.items,
                from: read.from,
                covered: read.covered,
                sample_rate_hz: snapshot.sample_rate_hz(),
                gaps,
            };
            pass.sink.set_window(pass.reported, chunk.covered);
            let result = pass.run.process_items(&chunk, &mut pass.sink);
            if let Some(full) = pass.sink.full() {
                pass.sink.set_coverage(pass.position, true);
                pass.finish(&snapshot, End::Cut)?;
                return Ok(Outcome::Limit(full));
            }
            if let Err(e) = result {
                pass.sink.set_coverage(pass.position, true);
                return Err(error::failed(format!(
                    "decoder `{}` failed at position {}: {}",
                    pass.descriptor.id, pass.position, e.detail
                )));
            }
            pass.position = pass.position.max(chunk.covered);
            pass.chunks = pass.chunks.saturating_add(1);
            // A decoder that holds work back says how far its output is final (decoder API 1.1).
            let covered = pass
                .run
                .final_through()
                .map_or(pass.position, |through| through.min(pass.position))
                .max(pass.reported);
            pass.reported = covered;
            pass.sink.set_coverage(covered, false);
            pass.publish_channels();
            on_chunk(pass.position, &mut pass.sink);
            continue;
        }
        match read.ended {
            Some(complete) => {
                pass.finish(&snapshot, if complete { End::Complete } else { End::Cut })?;
                if !complete {
                    let position = pass.position;
                    pass.sink.set_coverage(position, true);
                }
                return Ok(Outcome::Complete);
            }
            None => {
                if !wait() {
                    pass.finish(&snapshot, End::Cut)?;
                    return Ok(Outcome::Cancelled);
                }
            }
        }
    }
}

/// Runs a pass to its end over a capture that may still be growing.
///
/// A new snapshot is taken every round, so growth is followed. When the pass has caught up with a
/// capture that is not closed, `wait` is called; it returns `false` to stop waiting (the pass is
/// then cut). `on_chunk` is told the position reached after every chunk and may read the sink (to publish
/// results).
///
/// # Errors
///
/// `decoder.failed` if the decoder returned an error.
pub fn run_pass(
    pass: &mut Pass,
    capture: &dyn SnapshotSource,
    limits: &ChunkLimits,
    cancel: &AtomicBool,
    wait: &mut dyn FnMut() -> bool,
    on_chunk: &mut dyn FnMut(u64, &mut Sink),
) -> Result<Outcome, Error> {
    loop {
        let snapshot = capture.snapshot();
        match pass.advance(&snapshot, limits, cancel, on_chunk)? {
            Advance::Cancelled => {
                pass.finish(&snapshot, End::Cut)?;
                return Ok(Outcome::Cancelled);
            }
            Advance::Limit(full) => {
                pass.finish(&snapshot, End::Cut)?;
                return Ok(Outcome::Limit(full));
            }
            Advance::CaughtUp => {
                // How the sources ended is read before what they made available: a source that
                // ended meanwhile may have published more, which is read first.
                let ended = pass.sources_ended();
                if pass.behind(&snapshot) {
                    continue;
                }
                match ended {
                    // A source stopped early: the results end at its watermark, incomplete.
                    Some(false) => {
                        pass.sink.set_incomplete_reason(error::SOURCE_INCOMPLETE);
                        pass.finish(&snapshot, End::Cut)?;
                        return Ok(Outcome::Complete);
                    }
                    Some(true) if snapshot.status().closed => {
                        pass.finish(&snapshot, End::Complete)?;
                        return Ok(Outcome::Complete);
                    }
                    _ => {}
                }
                if !wait() {
                    pass.finish(&snapshot, End::Cut)?;
                    return Ok(Outcome::Cancelled);
                }
            }
        }
    }
}
