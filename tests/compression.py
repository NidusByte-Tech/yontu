"""Test profiles, strict size and cancellation against the staged executable."""
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time

base = Path(os.getenv("YONTU_BIN", "target/YONTU-dev")).resolve()
suffix = ".exe" if os.name == "nt" else ""
ff = base / "bin" / ("ffmpeg" + suffix)
cli = base / ("yontu" + suffix)

with tempfile.TemporaryDirectory() as tmp:
    src = Path(tmp) / "örnek.mkv"
    subprocess.check_call([ff, "-v", "error", "-f", "lavfi", "-i",
                           "testsrc2=s=480x270:r=25:d=8", "-f", "lavfi", "-i", "sine=d=8",
                           "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac", src])
    original = src.read_bytes()
    cmd = [cli, "compress", src]
    sizes = []
    for profile in ("quality", "balanced", "small"):
        dest = Path(tmp) / profile
        subprocess.check_call(cmd + ["--profile", profile, "--out-dir", dest])
        sizes.append((dest / "örnek.mp4").stat().st_size)
    assert sizes[0] > sizes[1] > sizes[2], sizes
    subprocess.check_call(cmd + ["--target-mb", "1", "--strict-max"])
    output = src.parent / "YONTU" / "örnek.mp4"
    before = output.read_bytes()
    assert 0 < len(before) <= 1_000_000
    print("profiles", sizes, "strict", len(before), flush=True)
    assert subprocess.run(cmd + ["--target-mb", "1", "--profile", "quality"],
                          capture_output=True).returncode == 2
    flags = subprocess.CREATE_NEW_PROCESS_GROUP if os.name == "nt" else 0
    with subprocess.Popen(cmd + ["--target-mb", "1"], creationflags=flags) as proc:
        for _ in range(500):
            if list(output.parent.glob(".yontu-*/stats*")):
                break
            assert proc.poll() is None
            time.sleep(0.01)
        else:
            raise AssertionError("No first pass log")
        proc.send_signal(signal.CTRL_BREAK_EVENT if os.name == "nt" else signal.SIGINT)
        assert proc.wait(timeout=10) == 130
    assert src.read_bytes() == original and output.read_bytes() == before
    assert list(output.parent.iterdir()) == [output]
    print("PASS cancellation and cleanup")
