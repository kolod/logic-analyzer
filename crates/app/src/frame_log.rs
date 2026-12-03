//! Frame-time statistics, switched on with `LA_FRAME_STATS=1`.
//!
//! The time to build a frame plan and the time to draw the cached layer are recorded and every
//! five seconds the count, median, 95th percentile and maximum are written to the log (never
//! signal data). The statistics are how the budget of spec SC-002 is checked in the running
//! application. `LA_FRAME_TRACE=<file>` also writes a line for every drawing of the signal view to that file
//! (the frame number, when it began and ended, where the pointer and the grabbed sample were) and draws the
//! frame number as a strip of squares and the place of the grabbed sample as a line over the view, so that a
//! video of the screen can be compared with the log (`scripts/frame-trace`). While the view is dragged, `drag_age`, `drag_behind` and `drag_offset` tell how far the
//! picture is behind the pointer (what the timing of our own stages does not show).

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// How often the statistics are written.
const REPORT_EVERY: Duration = Duration::from_secs(5);

struct Stats {
    plan: Vec<u64>,
    draw: Vec<u64>,
    overlay: Vec<u64>,
    view: Vec<u64>,
    update_tick: Vec<u64>,
    update_other: Vec<u64>,
    interval: Vec<u64>,
    /// While the view is dragged: how old, at the start of a drawing, the pointer move was that the picture shows.
    drag_age: Vec<u64>,
    /// While the view is dragged: how far the picture is behind the newest pointer move.
    drag_behind: Vec<u64>,
    /// While the view is dragged: the distance in pixels between the pointer and the place of the grabbed sample.
    drag_offset: Vec<u64>,
    /// When the pointer last moved during a drag, the move the pending pan was made from, and the move the
    /// picture shows.
    latest_move: Option<Instant>,
    queued_move: Option<Instant>,
    applied_move: Option<Instant>,
    last_frame: Option<Instant>,
    last_report: Instant,
}

fn stats() -> Option<&'static Mutex<Stats>> {
    static STATS: OnceLock<Option<Mutex<Stats>>> = OnceLock::new();
    STATS
        .get_or_init(|| {
            std::env::var("LA_FRAME_STATS")
                .is_ok_and(|v| v == "1")
                .then(|| {
                    Mutex::new(Stats {
                        plan: Vec::new(),
                        draw: Vec::new(),
                        overlay: Vec::new(),
                        view: Vec::new(),
                        update_tick: Vec::new(),
                        update_other: Vec::new(),
                        interval: Vec::new(),
                        drag_age: Vec::new(),
                        drag_behind: Vec::new(),
                        drag_offset: Vec::new(),
                        latest_move: None,
                        queued_move: None,
                        applied_move: None,
                        last_frame: None,
                        last_report: Instant::now(),
                    })
                })
        })
        .as_ref()
}

/// Which stage of a frame was timed.
#[derive(Debug, Clone, Copy)]
pub enum Stage {
    /// Building the frame plan.
    Plan,
    /// Drawing the cached layer of the signal view.
    Draw,
    /// The whole drawing of the signal view, the cached layer and the pointer's overlay.
    Overlay,
    /// Building the widget tree (`view`).
    View,
    /// Handling a timer tick.
    UpdateTick,
    /// Handling any other message.
    UpdateOther,
}

fn percentile(sorted: &[u64], numerator: usize) -> u64 {
    let index = sorted.len().saturating_sub(1).saturating_mul(numerator) / 100;
    sorted.get(index).copied().unwrap_or(0)
}

fn summarize(name: &str, values: &mut Vec<u64>) {
    if values.is_empty() {
        return;
    }
    values.sort_unstable();
    tracing::info!(
        target: "la_app",
        stage = name,
        count = values.len(),
        p50_us = percentile(values, 50),
        p95_us = percentile(values, 95),
        max_us = values.last().copied().unwrap_or(0),
        "frame statistics"
    );
    values.clear();
}

fn summarize_pixels(name: &str, values: &mut Vec<u64>) {
    if values.is_empty() {
        return;
    }
    values.sort_unstable();
    tracing::info!(
        target: "la_app",
        stage = name,
        count = values.len(),
        p50_px = percentile(values, 50),
        p95_px = percentile(values, 95),
        max_px = values.last().copied().unwrap_or(0),
        "frame statistics"
    );
    values.clear();
}

/// Records the time of one stage (does nothing unless `LA_FRAME_STATS=1`).
pub fn record(stage: Stage, elapsed: Duration) {
    let Some(stats) = stats() else {
        return;
    };
    let mut stats = la_diagnostics::lock_recover(stats);
    let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
    match stage {
        Stage::Plan => stats.plan.push(micros),
        Stage::Draw => stats.draw.push(micros),
        Stage::Overlay => stats.overlay.push(micros),
        Stage::View => stats.view.push(micros),
        Stage::UpdateTick => stats.update_tick.push(micros),
        Stage::UpdateOther => stats.update_other.push(micros),
    }
    if stats.last_report.elapsed() >= REPORT_EVERY {
        stats.last_report = Instant::now();
        summarize("plan", &mut stats.plan);
        summarize("draw", &mut stats.draw);
        summarize("overlay", &mut stats.overlay);
        summarize("view", &mut stats.view);
        summarize("update_tick", &mut stats.update_tick);
        summarize("update_other", &mut stats.update_other);
        summarize("interval", &mut stats.interval);
        summarize("drag_age", &mut stats.drag_age);
        summarize("drag_behind", &mut stats.drag_behind);
        summarize_pixels("drag_offset", &mut stats.drag_offset);
    }
}

/// The pointer moved while the view is being dragged (does nothing unless `LA_FRAME_STATS=1`).
pub fn pointer_moved() {
    if let Some(stats) = stats() {
        la_diagnostics::lock_recover(stats).latest_move = Some(Instant::now());
    }
}

/// A move of the drag was kept for the next frame: it is the newest move so far.
pub fn pan_queued() {
    if let Some(stats) = stats() {
        let mut stats = la_diagnostics::lock_recover(stats);
        stats.queued_move = stats.latest_move;
    }
}

/// The kept move was applied: the picture of the next frames shows it.
pub fn pan_applied() {
    if let Some(stats) = stats() {
        let mut stats = la_diagnostics::lock_recover(stats);
        stats.applied_move = stats.queued_move;
    }
}

/// The view was drawn while it is dragged: records how old the move it shows is, how far that is behind the
/// newest move, and how many pixels the grabbed sample is from the pointer.
pub fn drag_drawn(offset_pixels: Option<f32>) {
    let Some(stats) = stats() else {
        return;
    };
    let mut stats = la_diagnostics::lock_recover(stats);
    let now = Instant::now();
    let (Some(applied), Some(latest)) = (stats.applied_move, stats.latest_move) else {
        return;
    };
    let micros = |d: Duration| u64::try_from(d.as_micros()).unwrap_or(u64::MAX);
    let age = micros(now.saturating_duration_since(applied));
    let behind = micros(latest.saturating_duration_since(applied));
    stats.drag_age.push(age);
    stats.drag_behind.push(behind);
    if let Some(pixels) = offset_pixels {
        stats.drag_offset.push(pixels.abs().round() as u64);
    }
}

/// Marks the start of a drawing of the signal view: records the time since the last one.
pub fn frame_started() {
    let Some(stats) = stats() else {
        return;
    };
    let mut stats = la_diagnostics::lock_recover(stats);
    let now = Instant::now();
    if let Some(last) = stats.last_frame.replace(now) {
        let micros = u64::try_from(now.duration_since(last).as_micros()).unwrap_or(u64::MAX);
        stats.interval.push(micros);
    }
}

/// One drawing of the signal view, for `LA_FRAME_TRACE`.
#[derive(Debug, Clone, Copy)]
pub struct TraceRow {
    /// The number of the drawing.
    pub frame: u64,
    /// When it began and when it ended, in microseconds since the Unix epoch.
    pub start_us: u64,
    /// When it ended.
    pub end_us: u64,
    /// The pointer's x in the view, in logical pixels (-1 when it is outside).
    pub pointer_x: f32,
    /// The x of the sample grabbed by the drag in this picture (-1 when nothing is dragged).
    pub grabbed_x: f32,
    /// The first visible sample.
    pub window_start: u64,
    /// The visible samples.
    pub window_length: u64,
    /// Whether the view is being dragged.
    pub panning: bool,
}

struct Trace {
    file: std::io::LineWriter<std::fs::File>,
    frame: u64,
}

fn trace() -> Option<&'static Mutex<Trace>> {
    static TRACE: OnceLock<Option<Mutex<Trace>>> = OnceLock::new();
    TRACE
        .get_or_init(|| {
            let path = std::env::var_os("LA_FRAME_TRACE")?;
            let file = std::fs::File::create(path).ok()?;
            let mut file = std::io::LineWriter::new(file);
            std::io::Write::write_all(
                &mut file,
                b"frame,start_us,end_us,pointer_x,grabbed_x,window_start,window_length,panning\n",
            )
            .ok()?;
            Some(Mutex::new(Trace { file, frame: 0 }))
        })
        .as_ref()
}

/// Microseconds since the Unix epoch.
fn epoch_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_micros()).unwrap_or(u64::MAX))
}

/// A drawing begins: its number and its start (does nothing unless `LA_FRAME_TRACE` names a file).
#[must_use]
pub fn trace_frame_started() -> Option<(u64, u64)> {
    let trace = trace()?;
    let mut trace = la_diagnostics::lock_recover(trace);
    trace.frame = trace.frame.saturating_add(1);
    Some((trace.frame, epoch_us()))
}

/// The time now in microseconds since the Unix epoch, when tracing.
#[must_use]
pub fn trace_now() -> u64 {
    epoch_us()
}

/// Writes the line of a drawing.
pub fn trace_row(row: &TraceRow) {
    let Some(trace) = trace() else {
        return;
    };
    let mut trace = la_diagnostics::lock_recover(trace);
    let line = format!(
        "{},{},{},{:.2},{:.2},{},{},{}\n",
        row.frame,
        row.start_us,
        row.end_us,
        row.pointer_x,
        row.grabbed_x,
        row.window_start,
        row.window_length,
        u8::from(row.panning)
    );
    let _ = std::io::Write::write_all(&mut trace.file, line.as_bytes());
}
