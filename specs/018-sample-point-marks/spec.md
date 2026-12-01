# Feature Specification: Sample Point Marks

**Feature Branch**: `018-sample-point-marks`

**Created**: 2026-12-01

**Status**: Draft

**Input**: User description: "Measurement marks: in the View menu add a checkbox to show the sample marks. When it is on, draw dots on the graphs at the places where measurements were taken. A dot has a diameter of 2 signal line widths. Dots are not drawn at signal transitions (it is clear there where the measurement was). Dots are not drawn if the average distance between dots is less than 4 dot diameters — globally: either all dots are drawn or none, never some drawn and some skipped."

## Overview

A capture is a series of measurements (samples) taken at a regular rate, but the signal is drawn as
a continuous line, so the user cannot see *when* the instrument actually looked at the signal. This
matters when the user zooms in to judge setup times, glitches between two samples, or whether a short
pulse was caught at all.

This feature adds an optional layer of **sample marks**: small dots on the signal lines, one at each
place where a measurement was taken. The layer is switched with a checkbox in the **View** menu and is
off by default. Marks stay out of the way: they are skipped at signal transitions, where the position
of the measurement is already obvious, and the whole layer disappears when the view is zoomed out so far
that the dots would crowd into a smear.

Out of scope: changing how signals, decoder lanes or markers are drawn when the layer is off; marking
points on decoder lanes; letting the user choose the colour, size or density threshold of the dots;
exporting the marks.

## Clarifications

### Session 2026-12-01

- Q: How wide is the dot? → A: Three line widths in diameter (it was two); the dot radius is 1.5 line widths.
- Q: Does the density limit change with the dot? → A: It was tied to the diameter (four diameters), so with the dot of three line widths it became twelve line widths between neighbouring samples, and then the next answer lowered it; the rule is tied to the diameter, not to a fixed number of pixels.
- Q: How close may the dots be before they are all hidden? → A: Three dot diameters (it was four): nine line widths between neighbouring samples.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See where the measurements were taken (Priority: P1)

A user opens a capture, zooms in on a stretch of a signal and switches on **Show sample marks** in the
View menu. On every digital signal in view, a dot appears on the line at each measurement place, evenly
spaced along the signal. Switching the checkbox off removes them.

**Why this priority**: it is the whole feature — the user sees the real sampling grid over the signal.

**Independent Test**: open a capture (or the virtual device), zoom until samples are several pixels
apart, tick the checkbox, and check that dots appear at the sample places and vanish when unticked.

**Acceptance Scenarios**:

1. **Given** a capture zoomed in so that samples are far apart, **When** the user ticks *Show sample
   marks*, **Then** each digital signal shows a dot on its line at every sample place.
2. **Given** the checkbox is on, **When** the user unticks it, **Then** all dots disappear and the signals
   are drawn exactly as they are with the feature absent.
3. **Given** a fresh installation, **When** the View menu is opened, **Then** the checkbox is present and
   unticked.

---

### User Story 2 - Dots do not clutter transitions (Priority: P2)

With the marks on, at a place where the signal changes level (a rising or falling edge), no dot is drawn.
The dots lie only on the flat parts of the signal, so edges stay clean and readable.

**Why this priority**: the edge shows where the measurement happened by itself; a dot there only hides
the edge. It is a refinement over the basic layer.

**Independent Test**: zoom in on a signal with a few edges, tick the checkbox, and check that no dot sits
on an edge while the flat parts between edges still carry dots.

**Acceptance Scenarios**:

1. **Given** a signal whose level at sample *n* is high and at sample *n − 1* is low, **When** the marks
   are on, **Then** sample *n* (where the edge is drawn) has no dot, and the other samples, including
   *n − 1*, do.
2. **Given** a signal that is constant over the visible range, **When** the marks are on, **Then** every
   sample place carries a dot.

---

### User Story 3 - Marks vanish when they would crowd (Priority: P2)

When the user zooms out so that dots would be closer than three dot diameters apart on average, **no**
dots are drawn at all, on any signal, even if the checkbox is ticked. When the user zooms back in past
that limit, **all** dots return. At no zoom level are some dots drawn and others skipped.

**Why this priority**: crowded dots turn the line into a thick smudge and cost time to draw; the
all-or-nothing rule keeps the picture honest and predictable.

**Independent Test**: tick the checkbox and zoom out in steps; there is one zoom step at which every dot
disappears at once, and zooming in by one step brings every dot back.

**Acceptance Scenarios**:

1. **Given** the marks are on and the average distance between dots is at least three dot diameters,
   **When** the view is drawn, **Then** every eligible dot is drawn.
2. **Given** the marks are on and the average distance between dots is below three dot diameters,
   **When** the view is drawn, **Then** no dot is drawn, on any signal.
3. **Given** the view is zoomed out past the limit, **When** the checkbox is still ticked, **Then** it
   stays ticked (the layer is only hidden, not switched off) and the dots reappear on zooming in.

---

### Edge Cases

- The view contains fewer than two samples, or none: no dots are drawn and nothing breaks.
- A signal has a transition at every sample (a fast toggling signal): all of its dots are skipped by the
  transition rule, yet the other signals keep theirs; the distance rule is decided once for the whole
  view, not per signal.
- Several visible signals have the same sample places: the rule that decides *whether* to draw is the
  same for all of them.
- The user changes the line width of signals: the dot diameter and the distance limit follow the new
  width.
- The view is scrolled or zoomed while the marks are on: dots follow the signals and the decision to
  show or hide them is re-taken on every change of zoom.
- Analog or decoder rows are shown together with digital signals: only digital signal lines carry dots;
  other rows are unchanged.
- The marks are on during a live capture: dots follow the data as it arrives and do not slow the display
  noticeably.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The View menu MUST contain a checkbox, labelled *Show sample marks*, that switches the layer
  of sample marks on and off. Its label MUST be translated into every language the application ships
  with.
- **FR-002**: The checkbox MUST be unticked by default, and its state MUST be remembered between
  sessions together with the other view settings.
- **FR-003**: When the layer is on and not hidden by FR-007, the system MUST draw a filled dot on the line
  of every visible digital signal at each place where a measurement was taken.
- **FR-004**: The dot diameter MUST be three times the width of the signal line. The dot MUST be centred on the
  signal line and have the colour of that signal.
- **FR-005**: The system MUST NOT draw a dot at a sample at which the signal changes level, that is,
  where the level differs from the level at the previous sample: such a sample is the one at which the
  edge is drawn, so the edge already shows where the measurement was. The sample just before an edge
  lies on the flat part and does carry a dot.
- **FR-006**: Dots MUST be drawn at the true sample places of the capture, i.e. at the time instants at
  which the instrument measured, not at positions interpolated by the display.
- **FR-007**: The system MUST NOT draw any dot when the average distance between neighbouring sample
  places in the current view is less than three dot diameters (nine signal line widths). The decision
  MUST be taken once per drawn view and apply to every signal in it: either all dots that FR-003 and
  FR-005 allow are drawn, or none.
- **FR-008**: When the dots are hidden by FR-007, the checkbox MUST stay ticked, and the dots MUST appear
  again as soon as the view is zoomed in past the limit.
- **FR-009**: With the layer off or hidden, the picture MUST be identical to the one drawn without this
  feature.
- **FR-010**: Drawing the layer MUST NOT change the cost class of drawing the visible signals: its cost
  grows with the number of dots that are actually drawn (bounded by the view width divided by the
  distance limit), never with the size of the capture or of the view in samples.
- **FR-011**: The layer MUST be a display option only: it MUST NOT alter capture data, saved files,
  exports or the behaviour of decoders and markers.

### Key Entities

- **Sample mark**: a dot standing for one measurement of one digital signal; has a place in time, the
  signal it belongs to, and is either drawn or skipped by the transition rule.
- **Sample marks setting**: the on/off choice in the View menu, stored with the view settings.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A user can switch the marks on from the View menu in one click and see dots on a zoomed-in
  signal immediately, without any other setup.
- **SC-002**: At every zoom level, either all permitted dots are shown or none are; in a test that steps
  through the whole zoom range, no step shows a partial set.
- **SC-003**: No dot is ever drawn on a signal edge: in a test with signals of known edges, 100% of the
  edge samples are free of dots and 100% of the flat-part samples have one when the dots are shown.
- **SC-004**: With the layer on and zoomed out past the limit, the frame time of the display is within 5%
  of the layer being off, and with the layer visible on a view full of dots it stays smooth enough for
  panning and zooming without perceptible lag.
- **SC-005**: With the layer off, the drawn signals are unchanged from the previous version (no visible
  difference in a side-by-side comparison of the same capture).

## Assumptions

- Dots are drawn on digital signal lines only; decoder lanes, analog rows and marker lines do not
  carry them.
- The "measurement places" are the instants of the capture's samples; for captures stored as transitions
  only, they are reconstructed from the capture's sample rate.
- The average distance of FR-007 is taken over the sample places in the visible range; for a capture at a
  uniform rate it equals the distance of two neighbouring samples on screen.
- The dot has the same colour as the signal line; the colour and the size are not user-adjustable in this
  version.
- The setting is global to the application, not stored per capture file.
- A measurement is taken at the instant a sample begins, and the edge of a signal is drawn at the
  instant of the first sample with the new level; so "at a transition" means that sample.
- A sample at the first visible place is judged against the sample before it even when that one lies just
  outside the view, so dots do not flicker at the view edge.
