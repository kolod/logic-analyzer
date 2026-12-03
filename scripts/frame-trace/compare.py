"""Runs the same drags in several ways of drawing and puts the results side by side.

    python scripts/frame-trace/compare.py [--zooms 6,12] [--speeds 400,1600] [--modes default,mailbox,...]

For each mode `run.py` is run with the same drags (the computer must be left alone, as for `run.py`) and the
`lag px` (median and 95th percentile) and the `delay ms` of every drag are collected into one table, written to
`target/frame-trace-compare.txt` as well. The modes:

  default    as the application starts (on Windows that is now `mailbox`; `fifo` is what it used to behave like)
  vsync      LA_VSYNC=1
  mailbox    ICED_PRESENT_MODE=mailbox
  immediate  ICED_PRESENT_MODE=immediate
  fifo       ICED_PRESENT_MODE=fifo
  noaa       LA_AA=0 (no smoothing of edges)
"""

import argparse
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent

MODES = {
    "default": [],
    "vsync": ["--vsync"],
    "mailbox": ["--present-mode", "mailbox"],
    "immediate": ["--present-mode", "immediate"],
    "fifo": ["--present-mode", "fifo"],
    "noaa": ["--env", "LA_AA=0"],
}


def read_summary(path: Path):
    rows = {}
    for line in path.read_text().splitlines()[1:]:
        parts = line.split()
        if len(parts) < 7:
            continue
        # drag, frames, lag p50, p95, max, delay ms, fit
        rows[parts[0]] = (float(parts[2]), float(parts[3]), float(parts[5]))
    return rows


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--zooms", default="6,12")
    parser.add_argument("--speeds", default="400,1600")
    parser.add_argument("--modes", default=",".join(MODES))
    args = parser.parse_args()
    modes = [m for m in args.modes.split(",") if m]
    results = {}
    for index, mode in enumerate(modes):
        if mode not in MODES:
            sys.exit(f"unknown mode {mode}; one of {', '.join(MODES)}")
        out = ROOT / "target" / "frame-trace-compare" / mode
        command = [
            sys.executable, str(HERE / "run.py"), "--out", str(out), "--zooms", args.zooms, "--speeds", args.speeds,
            *MODES[mode],
        ]
        if index:
            command.append("--no-build")
        print(f"=== {mode}")
        subprocess.run(command, check=True)
        results[mode] = read_summary(out / "summary.txt")
    drags = list(next(iter(results.values())))
    lines = ["lag px p50 / p95 / delay ms for every drag and mode", f"{'drag':<18}" + "".join(f"{m:>22}" for m in modes)]
    for drag in drags:
        cells = []
        for mode in modes:
            row = results[mode].get(drag)
            cells.append(f"{row[0]:>6.0f} /{row[1]:>5.0f} /{row[2]:>5.0f}" if row else f"{'-':>22}")
        lines.append(f"{drag:<18}" + "".join(f"{c:>22}" for c in cells))
    text = "\n".join(lines)
    print("\n" + text)
    (ROOT / "target" / "frame-trace-compare.txt").write_text(text + "\n")


if __name__ == "__main__":
    main()
