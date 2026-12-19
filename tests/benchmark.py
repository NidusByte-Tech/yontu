"""Release benchmark. Requires psutil. See tests/PERFORMANCE.md."""
import argparse
import os
from contextlib import suppress
import json
import platform
import re
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import psutil
from acceptance import cli, create, digest, ext, ff, root, run

clock = time.perf_counter
parser = argparse.ArgumentParser()
parser.add_argument("report", type=Path)
parser.add_argument("--desktop", choices=["cold", "warm"])
parser.add_argument("--queue", type=Path)
parser.add_argument("--repeat", type=int, default=3)
parser.add_argument("--gpu-memory", action="store_true",
                    help="Sample NVIDIA device-wide usage separately (includes other apps)")
args = parser.parse_args()
if args.repeat < 1 or args.desktop and args.queue:
    parser.error("Use a positive repeat count and select one benchmark")
if args.gpu_memory and not shutil.which("nvidia-smi"):
    parser.error("GPU sampling requires nvidia-smi")
report = dict(os=platform.platform(), cpu=platform.processor(), threads=psutil.cpu_count(),
              ram=psutil.virtual_memory().total, rss_unit="bytes", sample_ms=25,
              cli_sha256=digest(cli), ffmpeg=run(ff, "-version").decode().splitlines()[0],
              samples=[])
if shutil.which("nvidia-smi"):
    gpu = subprocess.run(["nvidia-smi", "--query-gpu=name,driver_version", "--format=csv"],
                         capture_output=True, timeout=10)
    if gpu.returncode == 0:
        report["gpu"] = gpu.stdout.decode(errors="replace")


def save(row):
    report["samples"].append(row)
    args.report.write_text(json.dumps(report, indent=2), encoding="utf8")
    print(row["case"], row.get("seconds"), row.get("tree_peak"), flush=True)


def measure(case, command, tmp):
    peaks = [0, 0, 0]
    memory = []
    start = clock()
    with psutil.Popen(command, stdout=subprocess.DEVNULL) as p:
        while p.poll() is None:
            with suppress(psutil.NoSuchProcess, psutil.ZombieProcess):
                own = p.memory_info().rss
                children = p.children(recursive=True)
                encoders = [q for q in children if q.name().lower() == ff.name.lower()]
                if case == "queue":
                    assert len(encoders) <= 1
                    memory.append(own)
                encoder = sum(q.memory_info().rss for q in encoders) if command[0] != ff else own
                tree = own + sum(q.memory_info().rss for q in children)
                peaks = list(map(max, peaks, [own, encoder, tree]))
            try:
                p.wait(timeout=.025)
            except psutil.TimeoutExpired:
                pass
        assert p.returncode == 0, command
    row = dict(case=case, command=[str(x).replace(str(tmp), "<fixture>") for x in command], seconds=clock()-start,
               main_peak=peaks[0], ffmpeg_peak=peaks[1], tree_peak=peaks[2])
    if memory:
        row["queue_rss"] = memory
    return row


def desktop():
    exe = root / ("yontu-desktop" + ext)
    report["desktop_sha256"] = digest(exe)
    report["renderer_override"] = os.getenv("YONTU_RENDERER")
    # One cold sample per fresh boot. Never flush OS caches.
    count = 1 if args.desktop == "cold" else 5
    for i in range(count):
        with tempfile.TemporaryDirectory() as folder:
            marker = Path(folder) / "ready"
            start = clock()
            with psutil.Popen([exe], env=dict(os.environ, YONTU_BENCH_READY=str(marker))) as app:
                try:
                    while not marker.exists():
                        if app.poll() is not None or clock()-start > 30:
                            raise RuntimeError("No second desktop render pass")
                        time.sleep(.002)
                    row = dict(case=args.desktop, seconds=clock()-start)
                    if i == count-1 and count == 5:
                        app.cpu_percent()
                        samples = []
                        for _ in range(12):
                            if app.poll() is not None:
                                raise RuntimeError("Window closed during idle measurement")
                            time.sleep(5)
                            samples.append(app.memory_info().rss)
                        row.update(cpu_percent=app.cpu_percent(), rss=samples[-1], rss_5s=samples)
                        with suppress(psutil.AccessDenied):
                            row["uss"] = getattr(app.memory_full_info(), "uss", None)
                        if platform.system() == "Darwin" and shutil.which("vmmap"):
                            # Keep the OS footprint separate from RSS. Some CI hosts deny task access.
                            with suppress(OSError, subprocess.TimeoutExpired):
                                vm = subprocess.run(["vmmap", "-summary", str(app.pid)],
                                                    capture_output=True, timeout=10)
                                match = re.search(rb"Physical footprint:\s+([\d.]+[KMGT]?)", vm.stdout)
                                if vm.returncode == 0 and match:
                                    row["macos_footprint"] = match[1].decode()
                    save(row)
                finally:
                    if app.is_running():
                        app.terminate()
    report["median_seconds"] = statistics.median(x["seconds"] for x in report["samples"])
    print("DESKTOP", report["renderer_override"], platform.machine(),
          report["median_seconds"], row.get("rss"), row.get("uss"), row.get("cpu_percent"),
          row.get("macos_footprint"))


def video(tmp):
    for size, rate, duration in [("320x180", 24, 1), ("1920x1080", 30, 3),
                                 ("1920x1080", 60, 3), ("3840x2160", 30, 3)]:
        label = f"{size}@{rate}"
        src = tmp / (size + "-" + str(rate) + ".mkv")
        create(src, f"testsrc2=s={size}:r={rate}:d={duration}")
        for i in range(args.repeat if size == "320x180" else 1):
            for direct in ([True, False] if i % 2 == 0 else [False, True]):
                folder = tmp / f"{i}-{direct}"
                folder.mkdir(exist_ok=True)
                out = folder / src.with_suffix(".mp4").name
                command = ([ff, "-v", "error", "-i", src, "-map", "0:v:0", "-c:v", "libx264",
                            "-fps_mode", "passthrough", "-pix_fmt", "yuv420p", "-preset", "medium",
                            "-crf", "23", out] if direct else
                           [cli, "compress", src, "--decoder", "cpu", "--out-dir", folder])
                row = measure(label, command, tmp)
                result = subprocess.run([ff, "-i", src, "-i", out, "-lavfi", "ssim",
                                         "-f", "null", "-"], capture_output=True, check=True)
                row.update(direct=direct, fps=rate*duration/row["seconds"], size=out.stat().st_size,
                           ssim=float(re.findall(rb"All:([0-9.]+)", result.stderr)[-1]))
                save(row)


def benchmark(folder):
    tmp = Path(folder)
    if args.desktop:
        desktop()
    elif args.queue:
        src = Path(folder) / "queue.mkv"
        create(src, "testsrc2=s=160x90:r=10:d=0.5")
        save(measure("queue", [args.queue.resolve(), src], tmp))
    else:
        video(Path(folder))


with tempfile.TemporaryDirectory() as folder:
    if args.gpu_memory:
        with args.report.with_suffix(".gpu.csv").open("w") as log:
            with subprocess.Popen(["nvidia-smi", "--query-gpu=timestamp,index,memory.used",
                                   "--format=csv", "-lms", "250"], stdout=log) as gpu:
                try:
                    benchmark(folder)
                finally:
                    gpu.terminate()
            if log.tell() == 0:
                raise RuntimeError("GPU memory sampling unavailable")
    else:
        benchmark(folder)
args.report.write_text(json.dumps(report, indent=2), encoding="utf8")
