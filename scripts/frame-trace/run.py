"""Records a drag of the signal view on generated data at several zooms and speeds, then analyses it.

    python scripts/frame-trace/run.py [--exe PATH] [--out DIR] [--fps 60] [--present-mode mailbox]
                                      [--vsync] [--zooms 2,6,10,14] [--speeds 100,400,1600]
    python scripts/frame-trace/run.py --restore-cursors

What it does (Windows only; needs `ffmpeg` on the PATH):
  1. builds the release application into `target/frame-trace` (its own folder) and starts it with `LA_FRAME_TRACE`
     (a line in a file for every drawing of the signal view, the frame number as a strip of squares and the
     grabbed sample as a magenta line over the view) and `LA_TRACE_CAPTURE` (a capture of the simulated device,
     started at once);
  2. puts the window at the top left, replaces the shapes of the mouse pointer by a thin lime bar (so that it
     can be found in the video; they are put back at the end) and starts a screen recording of the window;
  3. for every zoom (the number of times `+` is pressed after "fit all") and every speed (pixels a second) drags
     the view with the real mouse (SetCursorPos and the button), 300 pixels left and back;
  4. stops, and runs `analyze.py` on the recording.

The computer must be left alone while it runs: the script moves the mouse and shows the application on top.
If the script dies and the pointer stays a lime bar, run it with `--restore-cursors`.
"""

import argparse
import atexit
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import winio

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
DRAG_DISTANCE = 300
STEP_SECONDS = 0.004


def build(exe: Path) -> None:
    """Builds the release application into `target/frame-trace` (its own folder: a running application of
    the user's does not lock it)."""
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target" / "frame-trace"))
    subprocess.run(["cargo", "build", "--release", "-p", "la-app"], cwd=ROOT, env=env, check=True)
    if not exe.exists():
        sys.exit(f"{exe} was not built")


def drag(labels, x0: int, y0: int, label: str, speed: float) -> None:
    """Presses at (x0, y0), moves left DRAG_DISTANCE pixels and back at `speed` pixels a second, releases."""
    labels.append(label)
    winio.move_to(x0, y0)
    time.sleep(0.4)
    winio.button(True)
    time.sleep(0.3)
    duration = DRAG_DISTANCE / speed
    for leg in (-1, 1):
        start = time.perf_counter()
        while True:
            fraction = (time.perf_counter() - start) / duration
            if fraction >= 1.0:
                break
            winio.move_to(round(x0 - DRAG_DISTANCE * (fraction if leg < 0 else 1 - fraction)), y0)
            time.sleep(STEP_SECONDS)
        winio.move_to(x0 - DRAG_DISTANCE if leg < 0 else x0, y0)
    time.sleep(0.3)
    winio.button(False)
    time.sleep(0.6)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--exe", type=Path, default=ROOT / "target" / "frame-trace" / "release" / "logic-analyzer.exe")
    parser.add_argument("--out", type=Path, default=ROOT / "target" / "frame-trace-out")
    parser.add_argument("--fps", type=int, default=60, help="frames a second of the recording")
    parser.add_argument("--present-mode", default="", help="ICED_PRESENT_MODE: vsync, no_vsync, immediate, fifo, mailbox ...")
    parser.add_argument("--vsync", action="store_true", help="LA_VSYNC=1")
    parser.add_argument("--zooms", default="2,6,10,14", help="presses of + after fit-all (each doubles the zoom), one scenario for each; 0 shows the whole capture, which cannot be dragged")
    parser.add_argument("--speeds", default="100,400,1600", help="pointer speeds in pixels a second")
    parser.add_argument("--capture", default="8:1000000:30000000:7", help="channels:rate_hz:length:seed of the generated data")
    parser.add_argument("--env", action="append", default=[], metavar="NAME=VALUE", help="an environment variable for the application (repeatable), e.g. LA_AA=0")
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--no-analyze", action="store_true")
    parser.add_argument("--analyze-only", action="store_true", help="analyse what --out already holds")
    parser.add_argument("--restore-cursors", action="store_true", help="put the pointer shapes back and stop")
    args = parser.parse_args()
    if args.restore_cursors:
        winio.setup()
        winio.restore_pointer()
        print("the pointer shapes of the system were put back")
        return
    out: Path = args.out
    if args.analyze_only:
        subprocess.run([sys.executable, str(HERE / "analyze.py"), str(out)], check=True)
        return
    if not shutil.which("ffmpeg"):
        sys.exit("ffmpeg is not on the PATH")
    if not args.no_build:
        build(args.exe)
    out.mkdir(parents=True, exist_ok=True)
    video = out / "screen.mkv"
    frames_csv = out / "frames.csv"
    for stale in (video, frames_csv):
        stale.unlink(missing_ok=True)

    winio.setup()
    env = dict(os.environ, LA_FRAME_TRACE=str(frames_csv), LA_TRACE_CAPTURE=args.capture, LA_FRAME_STATS="1")
    if args.present_mode:
        env["ICED_PRESENT_MODE"] = args.present_mode
    if args.vsync:
        env["LA_VSYNC"] = "1"
    for pair in args.env:
        name, _, value = pair.partition("=")
        env[name] = value
    app = subprocess.Popen([str(args.exe)], env=env)
    recorder = None
    labels: list[str] = []
    geometry = ""
    atexit.register(winio.restore_pointer)
    try:
        hwnd = winio.find_window(app.pid, "Logic Analyzer")
        winio.place(hwnd, 0, 0, 1296, 780)
        time.sleep(6.0)  # the generated capture is made and drawn
        winio.key(0x30, control=True)  # fit all
        time.sleep(1.0)
        cx, cy, cw, ch = winio.client_rect(hwnd)
        cw -= cw % 2
        ch -= ch % 2
        x0 = cx + cw // 2 + 150
        y0 = cy + ch // 2
        print(f"client area {cw}x{ch} at {cx},{cy}")
        winio.use_marker_pointer(str(out))
        geometry = f"{cw} {ch} {args.fps} {y0 - cy}\n"
        recorder = subprocess.Popen(
            [
                "ffmpeg", "-y", "-loglevel", "error", "-f", "gdigrab", "-framerate", str(args.fps),
                "-draw_mouse", "1", "-offset_x", str(cx), "-offset_y", str(cy), "-video_size", f"{cw}x{ch}",
                "-use_wallclock_as_timestamps", "1", "-i", "desktop", "-fps_mode", "passthrough",
                "-c:v", "libx264", "-preset", "ultrafast", "-crf", "10", "-pix_fmt", "yuv444p", str(video),
            ],
            stdin=subprocess.PIPE,
        )
        time.sleep(1.5)
        for zoom in (int(z) for z in args.zooms.split(",")):
            winio.key(0x30, control=True)
            time.sleep(0.5)
            for _ in range(zoom):
                winio.key(winio.VK_ADD)
                time.sleep(0.25)
            time.sleep(0.5)
            for speed in (float(s) for s in args.speeds.split(",")):
                label = f"zoom{zoom}-speed{int(speed)}"
                print("dragging", label)
                drag(labels, x0, y0, label, speed)
        time.sleep(0.5)
    finally:
        if recorder is not None:
            try:
                recorder.stdin.write(b"q")
                recorder.stdin.flush()
            except OSError:
                pass
            recorder.wait(timeout=60)
        winio.button(False)
        winio.restore_pointer()
        try:
            winio.close(winio.find_window(app.pid, "Logic Analyzer", timeout=1))
            app.wait(timeout=5)
        except Exception:
            app.kill()

    (out / "labels.txt").write_text("\n".join(labels) + "\n")
    (out / "geometry.txt").write_text(geometry)
    print("recorded to", out)
    if not args.no_analyze:
        subprocess.run([sys.executable, str(HERE / "analyze.py"), str(out)], check=True)


if __name__ == "__main__":
    main()
