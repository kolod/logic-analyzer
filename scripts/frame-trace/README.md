# Frame trace: how far behind the pointer is the picture?

The application's own timers measure the work it does for a frame, not what happens after that (the graphics card,
the presentation, the display). This tool measures what the user sees: it records the screen while the mouse drags
the signal view over generated data, and reads the video.

```text
python scripts/frame-trace/run.py                    # builds, records, analyses (Windows, ffmpeg on the PATH)
python scripts/frame-trace/run.py --present-mode mailbox   # the same with ICED_PRESENT_MODE=mailbox
python scripts/frame-trace/run.py --vsync                  # the same with LA_VSYNC=1
python scripts/frame-trace/run.py --zooms 6,12 --speeds 200,800
python scripts/frame-trace/run.py --env LA_AA=0            # any environment variable for the application
python scripts/frame-trace/compare.py                      # the same drags in several ways of drawing, side by side
python scripts/frame-trace/run.py --analyze-only           # read the last recording again
python scripts/frame-trace/run.py --restore-cursors        # if a run died and the pointer is still a lime bar
```

**Leave the computer alone while it runs** (a minute or two): the script moves the mouse and puts the application on
top. It builds the release application into `target/frame-trace` (it does not touch `target/release`, so the
application you are running stays usable) and writes everything into `target/frame-trace-out`.

## What it does

- Starts the application with `LA_TRACE_CAPTURE=channels:rate:length:seed` (a capture of the simulated device,
  made at once) and `LA_FRAME_TRACE=file` (see below).
- For every zoom (`--zooms`: how many times `+` is pressed after "fit all"; each press doubles the zoom, 0 is the whole
  capture, which cannot be dragged) and every speed (`--speeds`, pixels a second) drags the view 300 pixels left and
  back with the real mouse.
- Replaces the pointer shapes of the system by a thin lime bar while it records (and puts them back at the end), so the
  pointer can be found in every frame of the video.

## What the application draws with `LA_FRAME_TRACE=<file>`

- At the top left of the signal view, the number of the drawing as a strip of squares (a white and a black square, then
  sixteen bits) and as text.
- While the view is dragged, a magenta line at the place of the sample that was grabbed.
- A line in the file for every drawing: its number, when it began and ended, where the pointer and the grabbed sample
  were, the window.

## What it reports (`summary.txt`, `lag.csv`)

| column | meaning |
|--------|---------|
| `lag px` | the distance between the pointer and the grabbed point in the picture, after taking away the distance at the press; 0 follows the pointer exactly. Median, 95th percentile, largest |
| `delay ms` | the time shift that makes the picture's line fit the pointer's path best: how long the picture takes to arrive at where the pointer was |
| `fit px` | how well that shift fits (the root of the mean squared distance) |
| `shown` | the drawings the video showed over the drawings made between the first and the last it showed (the video can show 60 or fewer a second; the rest were never seen, by it or by you) |
| `draw ms` | the application's own time for those drawings |
| `cadence` | the time between two different drawings reaching the screen |

Nothing depends on the clock of the computer: the pointer, the number of the drawing and the grabbed point are all read
from the same video frame. The video has the resolution of its frame rate (`--fps`, 60 by default): at 400 pixels a
second one frame of it is about 7 pixels, so smaller values are noise.

The recording is of the application's window only, and it is made by the screen grabber of Windows, which can itself
lag a little; compare runs made the same way (for example `--present-mode mailbox` against the default), not single numbers.
