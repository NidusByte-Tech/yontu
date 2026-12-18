from pathlib import Path
import subprocess
import tempfile
import os

base = Path("target/YONTU-dev").resolve()
suffix = ".exe" if os.name == "nt" else ""
ff = base / "bin" / ("ffmpeg" + suffix)
cli = base / ("yontu" + suffix)

def run(*args):
    return subprocess.check_output(args)

def hashes(path):
    data = run(ff, "-v", "error", "-i", path, "-map", "0", "-c", "copy", "-f", "streamhash", "-hash", "sha256", "-")
    return [line for line in data.splitlines() if line.startswith((b"0,", b"1,"))]

with tempfile.TemporaryDirectory() as d:
    source = Path(d) / "örnek & test.mkv"
    run(ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=320x180:d=2", "-f", "lavfi", "-i", "sine=d=2", "-c:v", "libx264", "-c:a", "aac", source)
    original = source.read_bytes()
    run(cli, "convert", source, "--copy-only")
    out = source.parent / "YONTU" / "örnek & test.mp4"
    before = out.read_bytes()
    assert len(hashes(source)) == 2 and hashes(source) == hashes(out)
    run(cli, "compress", source, "--profile", "balanced")
    assert original == source.read_bytes() and before == out.read_bytes()
    for p in (out, out.with_name("örnek & test (1).mp4")):
        run(ff, "-v", "error", "-xerror", "-i", p, "-f", "null", "-")
    print("PASS", len(original), len(before), p.stat().st_size)
