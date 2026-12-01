# Research: Sample Point Marks

## R1. Where is a sample "taken", and what is a transition sample?

- **Decision**: a sample *i* is taken at the instant where its cell begins, i.e. at x(i) = (i − start) ·
  columns-per-sample; the signal is drawn as held from there to x(i+1). An edge of the waveform is drawn at
  the boundary of the first cell with the new level. So the sample "at a transition" is the one whose
  level differs from sample *i − 1*; the sample before the edge is on the flat part.
- **Rationale**: this is how `Segment::Edge { x }` is placed by the plan builder (the exact transition
  position), so the dot that is skipped is exactly the one that would sit on the vertical stroke. It matches
  the user's reasoning ("at the transition it is clear where the measurement was"). The spec's first draft
  said "differs from previous or next"; that would also skip the last sample before an edge, which has no
  reason to be hidden, so FR-005 was corrected in the spec.
- **Alternatives**: samples measured at the cell centre (dots would never touch an edge, making the rule
  meaningless); skipping both neighbours of an edge (hides information, see above).

## R2. How to find the dots without touching the capture

- **Decision**: derive them from the `ChannelPlan` the view already has: for every column covered by a
  `Level` or `Edge` segment, the sample indices in it follow from the window (`start`, `length`) and the
  plan width (`pixels`). The samples at edges are the `Edge` segments' positions, rounded to the nearest
  sample index. Columns in `Dense`, `Gap` and `Beyond` segments get no dots.
- **Rationale**: no second pass over storage, so the layer cannot change the O(log N + W…) cost class
  (Constitution VIII), and it can be unit-tested with hand-built plans. Because the layer is only shown
  when samples are ≥ 14.4 px apart (R3), a column holds at most one sample and at most one edge, so a
  `Level` run never hides an edge inside it.
- **Alternatives**: ask the snapshot for the level at every sample (a storage lookup per dot, extra
  coupling of the UI to storage); extend `Segment` with sample indices (changes the plan type used by
  decoders and benches for no gain).

## R3. The all-or-nothing rule

- **Decision**: the capture is sampled at one rate, so the average distance between neighbouring samples is
  the same everywhere: `area_width_px / window.length`. The layer is shown iff that distance ≥ 4 × dot
  diameter = 3 × 3 × signal line width = 9 × 1.6 = 14.4 logical px (the dot was two line widths and the limit four diameters, 12.8 px, until the clarifications of 2026-12-01). The test is made once per frame, before any
  channel is looked at.
- **Rationale**: directly from FR-007; a single scalar comparison, so it cannot yield "some dots drawn and
  some skipped" at any zoom level and it costs nothing when zoomed out. The boundary is inclusive
  (distance equal to the limit shows the dots), covered by a test at the exact value.
- **Alternatives**: a per-channel or per-segment test (can produce partial pictures, forbidden by the
  spec); a measured average over drawn dots (circular: dots are skipped at edges, which would change the
  average).

## R4. Dot size and colour

- **Decision**: the waveform stroke width becomes a named constant `SIGNAL_WIDTH = 1.6`; the dot is a filled
  circle of radius `DOT_DIAMETER / 2` (diameter 3 × width) centred on the line at the level of its sample, in the
  channel's colour, drawn after the waveform so it is on top.
- **Rationale**: spec FR-004; one constant ties stroke, dot and threshold together so a future change of
  line width follows through (edge case in the spec). The canvas already works in logical pixels, so the
  UI scale is handled by the toolkit.
- **Alternatives**: a darker/lighter dot colour (more contrast on the line but needs per-theme work and
  was not asked for).

## R5. Setting and command

- **Decision**: `Settings.show_sample_marks: bool` (default `false`), `State.show_sample_marks`, and
  `Command::SetShowSampleMarks(bool)` handled like `SetSaveDecoderResults`: update state and settings,
  `persist_settings`, report a change that makes the view redraw. The menu entry is an `Action`
  (`ToggleSampleMarks`) like `ToggleSnap`, so the app can compute the new value from the current state.
- **Rationale**: the same path as the existing switches; no new mechanism. `snap_markers` shows a trap to
  avoid: `SetSnap` changes state but does not save the setting, so the new command must call
  `persist_settings`, and a test covers it.
- **Alternatives**: store it per session file (rejected: it is a display preference, spec assumption).

## R6. Tick in the menu

- **Decision**: the menu has no checked entries yet; the entry label gets a leading "✓ " (and a blank of
  the same width when off) for entries that report a checked state. The tick is a symbol, not translated.
- **Rationale**: smallest change that gives a checkbox look inside the existing text-button menu.
- **Alternatives**: a real checkbox widget in the menu column (more layout work, different look from the
  other entries).

## R7. Menu entry has no shortcut

- **Decision**: no accelerator; enabled always (the setting makes sense before a capture exists).
- **Rationale**: not asked for; avoids a clash with existing keys. Can be added later in the table.
