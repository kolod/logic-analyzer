# Contract: host interface of the sample marks

## Command

`Command::SetShowSampleMarks(bool)` — log name `set_show_sample_marks`.

- Sets `State.show_sample_marks` and `Settings.show_sample_marks`, saves the settings, and reports
  `Changes::SETTINGS` plus the flag that makes the signal view redraw.
- Idempotent; never fails for the user (a failed save is reported like any settings-save failure, and the
  state still changes for the session).

## Function

```text
sample_marks(plan: &FramePlan, area_width_px: f32) -> Vec<Vec<f64>>
```

- One vector per channel of `plan.channels`, in the same order; each holds ascending positions in plan
  columns.
- All vectors are empty when the layer is hidden by the spacing rule (see data-model.md rule 1).
- Total: never panics, for any plan including `NoCapture`, `Empty` and `CannotDraw`.
- Cost: O(D) for D marks returned, plus O(segments) once; independent of the capture length.

The constants `SIGNAL_WIDTH` (1.6, stroke of a waveform), `DOT_DIAMETER` (3 × `SIGNAL_WIDTH`) and `MIN_SPACING` (4 × `DOT_DIAMETER` = 12 × `SIGNAL_WIDTH`) are shared
by the function and the drawing.

## Menu

Entry `["menu-view", "menu-view-sample-marks"]`, no accelerator, enabled always. Its label carries a tick
when `State.show_sample_marks` is true. Message key in en, de, fr, es, ja, uk.

## Settings file

`"show_sample_marks": false` — optional; absent means `false`.
