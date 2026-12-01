# Data Model: Sample Point Marks

## Setting: `show_sample_marks`

| Where | Type | Default | Notes |
|-------|------|---------|-------|
| `Settings` (settings file) | bool | `false` | `#[serde(default)]`; no format-version change |
| `State` (running app) | bool | from settings at start | changed only by `SetShowSampleMarks` |

State change: `false ⇄ true` by the menu entry; the setting is saved at every change.

## Computed: the sample marks of a frame

Input: a `FramePlan` (window `start`/`length`, `pixels`, per-channel `segments`, `capture_length`) and the
width of the signal area in logical pixels.

Output: for each channel of the plan, a list of **mark positions** in plan columns (`f64`, ascending). Empty
for every channel when the layer is hidden.

Rules (each is a test):

1. Hidden unless `area_width_px / window.length ≥ MIN_SPACING` where `MIN_SPACING = 4 × DOT_DIAMETER = 12 × SIGNAL_WIDTH = 19.2`
   (inclusive); also hidden for `window.length == 0` or `pixels == 0`.
2. For a visible layer, a mark exists for sample *i* with `start ≤ i < min(start + length, capture_length)`
   when the column of *i* is in a `Level` or `Edge` segment of the channel and *i* is not an edge sample.
3. Edge sample of an `Edge { x, .. }` segment: the sample index nearest to `start + x ×
   length / pixels`.
4. The first visible sample is an edge sample if `ChannelPlan::edge_at_start` is set (the level at
   `start` differs from the level of the sample before it; added to the plan, host API 2.6).
5. Nothing in `Dense`, `Gap` or `Beyond` columns.
6. Mark position of sample *i*: `(i − start) × pixels / length`, so the UI multiplies by its pixel scale.

No entity is stored. The plan type gains one flag, `ChannelPlan::edge_at_start`; captures, sessions and exports are unchanged.
