"""Reads the recording of a drag and says how far the picture is behind the pointer.

    python scripts/frame-trace/analyze.py DIR

DIR holds what `run.py` wrote: `screen.mkv` (the recording, with the pointer drawn as a lime bar), `frames.csv` (a
line for every drawing of the signal view, from the application), `labels.txt` (the drags in the order they were made)
and `geometry.txt`.

Nothing here depends on the clock of the computer: every frame of the video shows the pointer (the lime bar), the
number of the drawing (a strip of squares at the top left of the view) and, while the view is dragged, a magenta line at
the place of the sample that was grabbed. So for every frame the program knows where the pointer is and where the
picture says the grabbed point is.

For every drag it reports:

  lag px      the distance between the pointer and the grabbed point, after taking away the distance at the press:
              0 is a picture that follows the pointer; the median, the 95th percentile and the largest are given
  delay ms    how long the picture takes to arrive at where the pointer was: the shift in time that makes the line of
              the picture fit the path of the pointer best (the pointer's own path is read from the same video)
  shown       the drawings the video showed over the drawings the application made between the first and the last it
              showed: the others were made and never seen
  draw ms     how long the application itself spent on those drawings (its own note, joined by the number)
  cadence ms  the time between two different drawings reaching the screen: median and 95th percentile

Needs only the standard library and `ffmpeg` on the PATH.
"""

import csv
import subprocess
import sys
from pathlib import Path

ROWS = 3  # rows of the picture read at the strip
POINTER_ROWS = 3  # rows read at the height of the pointer
SYNC_BITS = 16


def percentile(values, q):
    if not values:
        return float("nan")
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(round((len(ordered) - 1) * q)))]


def bright(row: bytes, x: int) -> bool:
    i = x * 3
    return row[i] > 150 and row[i + 1] > 150 and row[i + 2] > 150


def dark(row: bytes, x: int) -> bool:
    i = x * 3
    return row[i] < 100 and row[i + 1] < 100 and row[i + 2] < 100


def magenta(row: bytes, x: int) -> bool:
    i = x * 3
    return row[i] > 170 and row[i + 1] < 110 and row[i + 2] > 170


def lime(row: bytes, x: int) -> bool:
    i = x * 3
    return row[i] < 90 and row[i + 1] > 190 and row[i + 2] < 90


def find_strip(path: Path):
    """The row of the picture in the middle of the strip of squares (it is at the top left of the signal view,
    under the menu) and the side of a square, from a frame a second into the video."""
    top = 160
    raw = subprocess.run(
        ["ffmpeg", "-loglevel", "error", "-ss", "1", "-i", str(path), "-frames:v", "1",
         "-vf", f"crop=64:{top}:0:0", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"],
        stdout=subprocess.PIPE, check=True,
    ).stdout
    if len(raw) < 64 * top * 3:
        return None
    for y in range(top):
        row = raw[y * 64 * 3:(y + 1) * 64 * 3]
        if bright(row, 0) and bright(row, 1):
            n = 0
            while n < 40 and bright(row, n):
                n += 1
            if 3 <= n <= 30 and dark(row, n + 1):
                above = raw[(y - 1) * 64 * 3:y * 64 * 3] if y else b""
                if not above or not bright(above, 0):
                    return y + n // 2, n
    return None


def read_video(path: Path, width: int, strip_row: int, pointer_row: int):
    """For every frame of the video: its time (seconds from its first frame) and, as RGB bytes, `ROWS` rows from the
    strip followed by `POINTER_ROWS` rows at the height of the pointer."""
    graph = (
        f"split[a][b];[a]crop={width}:{ROWS}:0:{strip_row - 1}[top];"
        f"[b]crop={width}:{POINTER_ROWS}:0:{pointer_row - 1}[mid];[top][mid]vstack,showinfo"
    )
    command = ["ffmpeg", "-loglevel", "error", "-i", str(path), "-vf", graph, "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
    size = width * (ROWS + POINTER_ROWS) * 3
    rows = []
    while True:
        chunk = process.stdout.read(size)
        if len(chunk) < size:
            break
        rows.append(chunk)
    process.wait()
    # The times of the frames, from the container (the filter graph above keeps one frame for each).
    probe = subprocess.run(
        ["ffprobe", "-v", "error", "-select_streams", "v", "-show_entries", "frame=pts_time", "-of", "csv=p=0", str(path)],
        stdout=subprocess.PIPE, check=True,
    ).stdout.decode().split()
    times = [float(v.strip(",")) for v in probe if v.strip(",")]
    if len(times) != len(rows):
        print(f"note: {len(rows)} frames but {len(times)} times; the extra are dropped, the missing estimated")
    while len(times) < len(rows):
        times.append((times[-1] if times else 0.0) + 1.0 / 60.0)
    return times[: len(rows)], rows


def centre_of(row: bytes, width: int, start: int, test):
    """The middle of the first group of neighbouring pixels that pass `test`, from the pixel `start`."""
    xs = [x for x in range(start, width) if test(row, x)]
    if not xs:
        return None
    group = [xs[0]]
    for x in xs[1:]:
        if x - group[-1] <= 2:
            group.append(x)
        else:
            break
    return (group[0] + group[-1]) / 2


def decode(chunk: bytes, width: int, cell: int):
    """What a frame shows: the number of the drawing, the x of the line of the grabbed point and the x of the pointer
    (each None when it is not there)."""
    row = chunk[width * 3: width * 6]
    pointer_row = chunk[width * 3 * (ROWS + 1): width * 3 * (ROWS + 2)]
    pointer = centre_of(pointer_row, width, 0, lime)
    centre = cell // 2
    if not (bright(row, centre) and dark(row, cell + centre)):
        return None, None, pointer
    number = 0
    for bit in range(SYNC_BITS):
        x = cell * (2 + bit) + centre
        if bright(row, x):
            number |= 1 << (SYNC_BITS - 1 - bit)
        elif not dark(row, x):
            return None, None, pointer
    ghost = centre_of(row, width, cell * (2 + SYNC_BITS) + 2, magenta)
    return number, ghost, pointer


def load_frames(path: Path):
    frames = {}
    with open(path, newline="") as f:
        for row in csv.DictReader(f):
            frames[int(row["frame"])] = (int(row["end_us"]) - int(row["start_us"])) / 1000.0
    return frames


def runs(flags, minimum):
    """The (first, last) index of every run of True of at least `minimum` frames."""
    found = []
    start = None
    for i, flag in enumerate(list(flags) + [False]):
        if flag and start is None:
            start = i
        elif not flag and start is not None:
            if i - start >= minimum:
                found.append((start, i - 1))
            start = None
    return found


def interpolate(times, values, t):
    """The value at time t of the path made of straight lines between the samples."""
    if t <= times[0]:
        return values[0]
    if t >= times[-1]:
        return values[-1]
    lo, hi = 0, len(times) - 1
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if times[mid] <= t:
            lo = mid
        else:
            hi = mid
    span = times[hi] - times[lo]
    return values[lo] + (values[hi] - values[lo]) * ((t - times[lo]) / span if span else 0.0)


def best_delay(times, pointer, ghost):
    """The delay in seconds (0 to 0.5) at which the pointer's path, shifted later by it, is nearest to the picture's
    line: the picture is the pointer's past. The distance at the first frame is taken away from both."""
    best = (float("inf"), 0.0)
    p0, g0 = pointer[0], ghost[0]
    for step in range(0, 501, 2):
        delay = step / 1000.0
        error = 0.0
        count = 0
        for t, g in zip(times, ghost):
            if t - delay < times[0]:
                continue
            p = interpolate(times, pointer, t - delay)
            error += ((g - g0) - (p - p0)) ** 2
            count += 1
        if count and error / count < best[0]:
            best = (error / count, delay)
    return best[1], best[0] ** 0.5


def main():
    folder = Path(sys.argv[1])
    fields = (folder / "geometry.txt").read_text().split()
    width, height, fps, pointer_row = (int(v) for v in fields[:4])
    labels = (folder / "labels.txt").read_text().split()
    app_draw = load_frames(folder / "frames.csv")
    print("reading the video ...")
    strip = find_strip(folder / "screen.mkv")
    if strip is None:
        sys.exit("the strip with the frame number was not found in the video (is the window in view?)")
    strip_row, cell = strip
    times, rows = read_video(folder / "screen.mkv", width, strip_row, pointer_row)
    if not rows:
        sys.exit("the video has no frames")
    decoded = [decode(chunk, width, cell) for chunk in rows]
    dragging = [g is not None and p is not None for _, g, p in decoded]
    found = runs(dragging, 10)
    print(f"{len(rows)} frames, {len(found)} drags found, {len(labels)} expected")
    if len(found) != len(labels):
        print("note: the drags were matched to the labels in order; the numbers differ, so some may be missed")

    header = (
        f"{'drag':<18}{'frames':>7}{'lag px p50':>11}{'p95':>7}{'max':>7}{'delay ms':>10}{'fit px':>8}"
        f"{'shown':>11}{'draw ms p50':>12}{'p95':>6}{'cadence p50':>12}{'p95':>6}"
    )
    lines = [header]
    details = []
    for (first, last), label in zip(found, labels):
        idx = list(range(first, last + 1))
        t = [times[i] for i in idx]
        pointer = [decoded[i][2] for i in idx]
        ghost = [decoded[i][1] for i in idx]
        lag0 = ghost[0] - pointer[0]
        lag = [(g - p) - lag0 for g, p in zip(ghost, pointer)]
        absolute = [abs(v) for v in lag]
        delay, fit = best_delay(t, pointer, ghost)
        numbers = [decoded[i][0] for i in idx if decoded[i][0] is not None]
        distinct = sorted(set(numbers))
        made = (distinct[-1] - distinct[0] + 1) if distinct else 0
        draw = [app_draw[n] for n in distinct if n in app_draw]
        arrivals = []
        seen = set()
        for i in idx:
            n = decoded[i][0]
            if n is not None and n not in seen:
                seen.add(n)
                arrivals.append(times[i])
        cadence = [(b - a) * 1000.0 for a, b in zip(arrivals, arrivals[1:])]
        lines.append(
            f"{label:<18}{len(idx):>7}{percentile(absolute, .5):>11.1f}{percentile(absolute, .95):>7.1f}"
            f"{max(absolute):>7.1f}{delay * 1000:>10.0f}{fit:>8.1f}"
            f"{len(distinct):>6}/{made:<4}{percentile(draw, .5):>12.2f}{percentile(draw, .95):>6.2f}"
            f"{percentile(cadence, .5):>12.1f}{percentile(cadence, .95):>6.1f}"
        )
        for ti, g, p, v in zip(t, ghost, pointer, lag):
            details.append((label, f"{ti:.4f}", f"{g:.1f}", f"{p:.1f}", f"{v:.1f}"))
    summary = "\n".join(lines)
    print(summary)
    (folder / "summary.txt").write_text(summary + "\n")
    with open(folder / "lag.csv", "w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["drag", "video_time_s", "ghost_x", "pointer_x", "lag_px"])
        writer.writerows(details)
    print(f"\nwritten: {folder / 'summary.txt'}, {folder / 'lag.csv'}")


if __name__ == "__main__":
    main()
